# video-corr

This is a command-line tool for computing correlation curves from videos. It
reads video by running [ffmpeg](https://en.wikipedia.org/wiki/FFmpeg) as a
subprocess, and can therefore read practically any video file format.

The basic task this tool performs is to take the first (or nth) frame of a
video, and compute the Pearson correlation coefficient between that frame and
every other frame. Each frame therefore has two associated values - a timestamp,
and a correlation value. These are written out in plain ASCII, one pair per
line, space-separated.

## Usage

Available options can be shown with `-h` or `--help`:

```
Usage: video-corr [OPTIONS] <VIDEO> [OUT]

Arguments:
  <VIDEO>
  [OUT]

Options:
  -n, --nth-frame <NTH_FRAME>  [default: 0]
  -m, --mask <MASK>
  -h, --help                   Print help
```

If no `OUT` path is specified, results are printed to stdout.

The `-n` option specifies the reference frame which every other frame will be
compared with to compute correlation values.

The `-m` option takes in a mask image, PNG format and the same size as the
video. It will be converted to greyscale. Correlations will be evaluated only
for the pixels within a frame which correspond to values above 0 in the mask.

## Building

Clone this repo, and build it with
[Cargo](https://doc.rust-lang.org/cargo/index.html), preferably on release
mode.
