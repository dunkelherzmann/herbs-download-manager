#!/bin/sh
# Makes the README picture's media (ShotsTest.readmePictures, served under /readme/ by hd-mock, which pads each to a
# believable size): two photos (an evening sky, a hillside), a short dusk video and a song with its cover, all drawn
# by Homebrew's ffmpeg, so nothing comes from the internet or shows a person. Committed; ffmpeg is only needed again to change them.
set -eu
cd "$(dirname "$0")"
ff() { ffmpeg -hide_banner -loglevel error -y "$@"; }
ff -f lavfi -i "gradients=s=640x480:c0=0x1d2b64:c1=0xf8b26a:c2=0xe0605e:x0=320:y0=0:x1=320:y1=480:nb_colors=3" \
    -frames:v 1 -q:v 4 photo.jpg
ff -f lavfi -i "gradients=s=640x480:c0=0x0f2027:c1=0x7aa6c2:c2=0x9fd3a8:x0=0:y0=480:x1=640:y1=0:nb_colors=3,drawbox=y=330:h=150:color=0x1e3d2f:t=fill" \
    -frames:v 1 -q:v 4 photo2.jpg
ff -f lavfi -i "gradients=s=320x180:rate=25:c0=0x0f2027:c1=0x2c5364:c2=0xf2994a:nb_colors=3:speed=0.02" -t 3 -c:v libx264 -profile:v high -b:v 200k -pix_fmt yuv420p \
    -x264-params log-level=none -movflags +faststart video.mp4
ff -f lavfi -i "gradients=s=300x300:c0=0x3a1c71:c1=0xd76d77:c2=0xffaf7b:nb_colors=3:type=radial" -frames:v 1 -q:v 4 cover.jpg
ff -f lavfi -i "sine=frequency=330:sample_rate=44100" -i cover.jpg -t 4 -map 0:a -map 1:v -c:a libmp3lame -b:a 64k \
    -c:v copy -id3v2_version 3 -metadata title="Lo-fi Beats Vol. 3" -metadata:s:v comment="Cover (front)" -disposition:v attached_pic song.mp3
rm cover.jpg
