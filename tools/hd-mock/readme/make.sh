#!/bin/sh
# Makes the README picture's media (ShotsTest.readmePictures, served under /readme/ by hd-mock, which pads each to a
# believable size): a photo of an evening sky, a short fractal video and a song with its cover, all drawn by Homebrew's
# ffmpeg, so nothing comes from the internet or shows a person. Committed; ffmpeg is only needed again to change them.
set -eu
cd "$(dirname "$0")"
ff() { ffmpeg -hide_banner -loglevel error -y "$@"; }
ff -f lavfi -i "gradients=s=640x480:c0=0x1d2b64:c1=0xf8b26a:c2=0xe0605e:x0=320:y0=0:x1=320:y1=480:nb_colors=3" \
    -frames:v 1 -q:v 4 photo.jpg
ff -f lavfi -i "mandelbrot=size=320x180:rate=25" -t 3 -c:v libx264 -profile:v high -b:v 200k -pix_fmt yuv420p \
    -x264-params log-level=none -movflags +faststart video.mp4
ff -f lavfi -i "gradients=s=300x300:c0=0x3a1c71:c1=0xd76d77:c2=0xffaf7b:nb_colors=3:type=radial" -frames:v 1 -q:v 4 cover.jpg
ff -f lavfi -i "sine=frequency=330:sample_rate=44100" -i cover.jpg -t 4 -map 0:a -map 1:v -c:a libmp3lame -b:a 64k \
    -c:v copy -id3v2_version 3 -metadata title="Lo-fi Beats Vol. 3" -metadata:s:v comment="Cover (front)" -disposition:v attached_pic song.mp3
rm cover.jpg
