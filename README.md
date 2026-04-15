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

## Example

I have a video called `speckle.mp4` which contains a time-varying pattern inside
a circle. I've also made a mask image which is zero (black) outside the circle,
called `mask.png`. I run the following command:

```sh
video-corr speckle.mp4 corrs.txt -m mask.png
```

This creates the file `corrs.txt` whose contents looks like this, with the first
column being time in seconds and the second being correlation.

```
0 1
0.021476572 0.9995411
0.042953145 0.9995259
0.064429715 0.99950933
0.08590629 0.99953175
...
```

This can be read and graphed by your favourite software, e.g.
[numpy](https://numpy.org/)+[matplotlib](https://matplotlib.org/) or
[gnuplot](http://www.gnuplot.info/) to produce a plot like the one below.

<table width="100%">
  <tr>
    <td align="center">Input video</td>
    <td align="center">Mask (optional)</td>
    <td align="center">Output correlations</td>
  </tr>
  <tr>
    <td width="30%"><img src="images/speckle.gif"/></td>
    <td width="30%"><img src="images/mask.png"/></td>
    <td width="30%"><img src="images/graph.png"/></td>
  </tr>
</table>

(To make the gif small, the video has been sped up and its framerate has been
lowered)

## Building

Clone this repo, and build it with
[Cargo](https://doc.rust-lang.org/cargo/index.html), preferably on release
mode. You need `ffmpeg` to be installed to use this.
