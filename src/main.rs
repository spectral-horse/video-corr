mod video_reader;

use video_reader::{VideoProbe, VideoReader};
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::exit;
use std::fs::File;
use clap::Parser;
use image::ImageReader;
use indicatif::{ProgressBar, ProgressStyle};



#[derive(Parser)]
struct Args {
    video: PathBuf,
    out: Option<PathBuf>,

    #[arg(short, long, default_value_t = 0)]
    nth_frame: usize,

    #[arg(short, long)]
    mask: Option<PathBuf>
}

fn main() {
    let args = Args::parse();

    let video_probe = match VideoProbe::new(&args.video) {
        Ok(probe) => probe,
        Err(e) => {
            eprintln!("Error while probing video: {e}");
            exit(1)
        }
    };

    let fps = video_probe.fps;
    let frame_size = video_probe.width*video_probe.height;
    let n_frames = video_probe.n_frames_approx;

    let mask = match args.mask {
        None => vec![true; frame_size],
        Some(path) => {
            let reader = match ImageReader::open(path) {
                Ok(reader) => reader,
                Err(e) => {
                    eprintln!("Error opening mask image: {e}");
                    exit(1);
                }
            };

            let decoded = match reader.decode() {
                Ok(decoded) => decoded,
                Err(e) => {
                    eprintln!("Error decoding mask image: {e}");
                    exit(1);
                }
            };

            if decoded.width() != video_probe.width as u32
            || decoded.height() != video_probe.height as u32 {
                eprintln!("Mask dimensions do not match video");
                exit(1);
            }
            
            decoded.into_luma8()
                .into_vec()
                .into_iter()
                .map(|p| p > 0)
                .collect::<Vec<bool>>()
        }
    };

    let reader = match video_probe.open_reader() {
        Ok(reader) => reader,
        Err(e) => {
            eprintln!("Error opening video for reading: {e}");
            exit(1)
        }
    };

    let progress = ProgressBar::new(n_frames as u64);
    let progress_style = ProgressStyle::default_bar()
        .template("[{elapsed_precise}] [{bar:40.cyan/blue}] {msg} ({percent}%)")
        .unwrap()
        .progress_chars("#>-");

    progress.set_style(progress_style);

    let corrs = match process(reader, &mask, args.nth_frame, progress) {
        Ok(corrs) => corrs,
        Err(e) => {
            eprintln!("Error occurred while reading video: {e}");
            exit(1);
        }
    };

    let mut out_file = args.out.map(|path| {
        File::create(path).unwrap_or_else(|e| {
            eprintln!("Error occurred opening output file: {e}");
            exit(1);
        })
    });

    for (i, corr) in corrs.into_iter().enumerate() {
        let t = i as f32/fps;

        if let Some(ref mut f) = out_file {
            if let Err(e) = writeln!(f, "{t} {corr}") {
                eprintln!("Error occurred writing to output file: {e}");
                exit(1);
            }
        }
        else { println!("{t} {corr}"); }
    }
}

fn process(
    reader: VideoReader, mask: &[bool], ref_idx: usize, progress: ProgressBar
)-> io::Result<Vec<f32>> {
    let n_frames = progress.length().unwrap();
    let (frame_tx, frame_rx) = flume::unbounded::<Vec<u8>>();
    let mut it = reader.enumerate();

    progress.set_length((ref_idx+1) as u64);
    progress.set_message("Seeking to reference");

    let ref_frame = loop {
        let (i, frame) = it.next()
            .ok_or(io::Error::new(
                io::ErrorKind::Other,
                format!("not enough frames for reference index {ref_idx}")
            ))?;

        let frame = frame?;
        let frame_copy = (i == ref_idx).then(|| frame.clone());

        frame_tx.send(frame).expect("couldn't send frame");
        progress.inc(1);

        if let Some(frame) = frame_copy { break frame; }
    };

    progress.set_position(0);
    progress.set_length(n_frames);
    progress.set_message("Processing");

    let mask = mask.to_vec();
    let handle = std::thread::spawn(move || {
        let corrs = frame_rx.iter()
            .inspect(|_| progress.inc(1))
            .map(|frame| corr_coeff(&ref_frame, &frame, &mask))
            .collect::<Vec<f32>>();

        progress.abandon();

        corrs
    });

    for (_, frame) in it {
        frame_tx.send(frame?).expect("couldn't send frame");
    }

    drop(frame_tx);

    Ok(handle.join().expect("couldn't join processing thread"))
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
