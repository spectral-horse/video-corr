mod video_reader;

use video_reader::{VideoProbe, VideoReader};
use std::io;
use std::path::PathBuf;
use std::process::exit;
use std::time::Instant;
use clap::Parser;
use image::ImageReader;



#[derive(Parser)]
struct Args {
    video: PathBuf,

    #[arg(short, long)]
    nth_frame: usize,

    #[arg(short, long)]
    mask: Option<PathBuf>
}

fn main() {
    let args = Args::parse();

    eprintln!("Reading video...");

    let video_probe = match VideoProbe::new(&args.video) {
        Ok(probe) => probe,
        Err(e) => {
            eprintln!("Error while probing video: {e}");
            exit(1)
        }
    };

    let fps = video_probe.fps;
    let frame_size = video_probe.width*video_probe.height;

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

    let reader = match video_probe.open_reader() {
        Ok(reader) => reader,
        Err(e) => {
            eprintln!("Error opening video for reading: {e:?}");
            exit(1)
        }
    };

    let inst = Instant::now();
    let corrs = match process(reader, &mask, args.nth_frame) {
        Ok(corrs) => corrs,
        Err(e) => {
            eprintln!("Error occurred while reading video: {e}");
            exit(1);
        }
    };

    for (i, corr) in corrs.into_iter().enumerate() {
        let t = i as f32/fps;

        println!("{t} {corr}");
    }

    eprintln!("Processed video in {} s", inst.elapsed().as_secs_f32());
}

fn process(reader: VideoReader, mask: &[bool], ref_idx: usize)
-> io::Result<Vec<f32>> {
    let (frame_tx, frame_rx) = flume::unbounded::<Vec<u8>>();
    let mut it = reader.enumerate();

    let ref_frame = loop {
        let (i, frame) = it.next()
            .ok_or(io::Error::new(io::ErrorKind::Other, "not enough frames"))?;

        let frame = frame?;
        let frame_copy = (i == ref_idx).then(|| frame.clone());

        frame_tx.send(frame).expect("couldn't send frame");

        if let Some(frame) = frame_copy { break frame; }
    };

    let mask = mask.to_vec();
    let handle = std::thread::spawn(move || {
        frame_rx.iter()
            .map(|frame| corr_coeff(&ref_frame, &frame, &mask))
            .collect::<Vec<f32>>()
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
