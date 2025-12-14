mod video_reader;

use video_reader::VideoProbe;
use std::path::PathBuf;
use std::process::exit;
use clap::Parser;
use image::ImageReader;
use flume::{Sender, Receiver};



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

    let fps = video_probe.fps();
    let (width, height) = video_probe.frame_size();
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

    let mut reader = match video_probe.open_reader() {
        Ok(reader) => reader,
        Err(e) => {
            eprintln!("Error opening video for reading: {e:?}");
            exit(1)
        }
    };

    let mut i = 0;
    let mut ref_frame = None;
    let mut handles = None;
    let (frame_tx, frame_rx) = flume::unbounded::<(usize, Vec<u8>)>();
    let (corr_tx, corr_rx) = flume::unbounded::<(usize, f32)>();

    let consumer_handle = std::thread::spawn(move || {
        let mut corrs = vec![];

        for (i, corr) in corr_rx.iter() {
            if i >= corrs.len() {
                corrs.resize(i+1, 0.);
            }

            corrs[i] = corr;
        }

        corrs
    });

    while let Some(frame) = reader.next_frame() {
        match frame {
            Err(e) => {
                eprintln!("Error reading video: {e:?}");
                exit(1);
            }
            Ok(frame) => {
                if ref_frame == None && i == args.nth_frame {
                    ref_frame = Some(frame.clone());
                    handles = Some(spawn_threads(
                        8, ref_frame.as_ref().unwrap(), &mask,
                        frame_rx.clone(), corr_tx.clone()
                    ));
                }

                frame_tx.send((i, frame)).expect("couldn't send frame");

                i += 1;
            }
        }
    }

    drop(corr_tx);
    drop(frame_tx);

    if let Some(handles) = handles {
        for handle in handles {
            handle.join().expect("couldn't join processing thread");
        }
    }
    else {
        eprintln!("Frame index {} not reached", args.nth_frame);
        exit(1);
    }

    let corrs = consumer_handle.join().expect("couldn't join consumer thread");

    for (i, corr) in corrs.into_iter().enumerate() {
        let t = i as f32/fps;

        println!("{t} {corr}");
    }
}

fn spawn_threads(
    n: usize, ref_frame: &[u8], mask: &[bool],
    frame_rx: Receiver<(usize, Vec<u8>)>, corr_tx: Sender<(usize, f32)>
) -> Vec<std::thread::JoinHandle<()>> {
    (0..n)
        .map(|_| {
            let frame_rx = frame_rx.clone();
            let corr_tx = corr_tx.clone();
            let ref_frame = ref_frame.to_vec();
            let mask = mask.to_vec();

            std::thread::spawn(move || {
                for (i, frame) in frame_rx.iter() {
                    let corr = corr_coeff(&ref_frame, &frame, &mask);

                    corr_tx.send((i, corr)).expect("couldn't send correlation");
                }
            })
        })
        .collect()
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
