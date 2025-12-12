use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, exit};
use std::time::Instant;
use clap::{Parser, Subcommand};
use image::ImageReader;



#[derive(Parser)]
struct Args {
    #[command(subcommand)]
    mode: CorrelationMode,

    #[arg(short, long, global = true)]
    mask: Option<PathBuf>
}

#[derive(Subcommand)]
enum CorrelationMode {
    Nth { n: usize, video: PathBuf },
    Adjacent { video: PathBuf }
}

struct Video {
    data: Vec<u8>,
    width: usize,
    height: usize,
    fps: f32
}

fn main() {
    let args = Args::parse();

    eprintln!("Reading video...");

    let video_path = match args.mode {
        CorrelationMode::Nth { ref video, .. } => video,
        CorrelationMode::Adjacent { ref video } => video
    };

    let Video { data, width, height, fps } = match read_video(video_path) {
        Ok(info) => info,
        Err(VideoError::Io(e)) => {
            eprintln!("I/O error:\n{e}");
            exit(1);
        }
        Err(VideoError::Ffprobe(s)) => {
            eprintln!("Error returned from ffprobe:\n{s}");
            exit(1);
        }
        Err(VideoError::Ffmpeg(s)) => {
            eprintln!("Error returned from ffmpeg:\n{s}");
            exit(1);
        }
    };

    let n_frames = data.len()/(width*height);
    let frame_size = width*height;

    let mask = match args.mask {
        None => vec![true; frame_size],
        Some(path) => {
            ImageReader::open(path)
                .expect("failed to open mask image")
                .decode()
                .expect("failed to decode mask image")
                .into_luma8()
                .into_vec()
                .into_iter()
                .map(|p| p > 0)
                .collect::<Vec<bool>>()
        }
    };

    eprintln!("Correlating {n_frames} frames");

    let inst = Instant::now();

    let corrs: Vec<f32> = match args.mode {
        CorrelationMode::Nth { n, .. } => {
            let frame_n = &data[n*frame_size..(n+1)*frame_size];

            data.chunks(frame_size)
                .map(|frame| corr_coeff(frame_n, frame, &mask))
                .collect()
        }
        CorrelationMode::Adjacent { .. } => {
            (0..n_frames-1)
                .map(|i| {
                    let frame0 = &data[frame_size*i..frame_size*(i+1)];
                    let frame1 = &data[frame_size*(i+1)..frame_size*(i+2)];

                    corr_coeff(frame0, frame1, &mask)
                })
                .collect()
        }
    };

    eprintln!("Correlated in {} s", inst.elapsed().as_secs_f32());

    for (i, corr) in corrs.into_iter().enumerate() {
        let t = i as f32/fps;

        println!("{t} {corr}");
    }
}

fn corr_coeff(xs: &[u8], ys: &[u8], mask: &[bool]) -> f32 {
    let (sx, sy, sxx, syy, sxy) = xs.iter()
        .zip(ys)
        .zip(mask)
        .filter_map(|(xy, m)| m.then_some(xy))
        .fold((0., 0., 0., 0., 0.), |(sx, sy, sxx, syy, sxy), (&x, &y)| {
            let (x, y) = (x as f32, y as f32);

            (sx+x, sy+y, sxx+x*x, syy+y*y, sxy+x*y)
        });

    let n = mask.iter().fold(0, |acc, &m| acc+m as u32) as f32;
    let var_x = sxx-sx*sx/n;
    let var_y = syy-sy*sy/n;
    let covar_xy = sxy-sx*sy/n;

    (covar_xy/(var_x*var_y).sqrt()).min(1.).max(-1.)
}

enum VideoError {
    Io(io::Error),   // I/O error occurred while running process
    Ffprobe(String), // Ffprobe terminated with an error
    Ffmpeg(String)   // Ffmpeg terminated with an error
}

fn read_video<P: AsRef<Path>>(path: P) -> Result<Video, VideoError> {
    let output = Command::new("ffprobe")
        .arg("-i").arg(path.as_ref())
        .args(["-v", "error"])
        .args(["-select_streams", "v:0"])
        .args(["-show_entries", "stream=width,height,avg_frame_rate"])
        .args(["-output_format", "csv=p=0"])
        .output()
        .map_err(|e| VideoError::Io(e))?;

    if !output.status.success() {
        let msg = String::from_utf8_lossy(&output.stderr).into_owned();

        return Err(VideoError::Ffprobe(msg));
    }

    let text = str::from_utf8(&output.stdout).unwrap();
    let parts: Vec<&str> = text.trim().split(&[',', '/']).collect();
    let width: usize = parts[0].parse().unwrap();
    let height: usize = parts[1].parse().unwrap();
    let fps_numerator: f32 = parts[2].parse().unwrap();
    let fps_denominator: f32 = parts[3].parse().unwrap();
    let fps = fps_numerator/fps_denominator;

    let output = Command::new("ffmpeg")
        .arg("-i").arg(path.as_ref())
        .args(["-v", "error"])
        .args(["-f", "rawvideo"])
        .args(["-pix_fmt", "gray"])
        .arg("-")
        .output()
        .map_err(|e| VideoError::Io(e))?;

    if !output.status.success() {
        let msg = String::from_utf8_lossy(&output.stderr).into_owned();

        return Err(VideoError::Ffmpeg(msg));
    }

    let data = output.stdout;

    Ok(Video { data, width, height, fps })
}
