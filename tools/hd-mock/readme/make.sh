#!/bin/sh
# Makes the README picture's media (ShotsTest.readmePictures, served under /readme/ by hd-mock, which pads each to a
# believable size): two photos (an evening sky, a hillside), a short dusk video and a song with its cover, all drawn
# by Homebrew's ffmpeg, so nothing comes from the internet or shows a person. Committed; ffmpeg is only needed again to change them.
set -eu
cd "$(dirname "$0")"
ff() { ffmpeg -hide_banner -loglevel error -y "$@"; }
# A sun setting over the sea, and a hillside under a morning sky.
ff -f lavfi -i "gradients=s=640x480:c0=0x1d2b64:c1=0xf8b26a:c2=0xe0605e:x0=320:y0=0:x1=320:y1=360:nb_colors=3" \
    -f lavfi -i "color=c=0xffd27f:s=120x120,format=rgba,geq=r=255:g=214:b=140:a='if(lt(hypot(X-60,Y-60),58),255,0)'" \
    -filter_complex "[0][1]overlay=260:250,drawbox=y=340:h=140:color=0x22304f:t=fill,drawbox=y=352:h=3:x=230:w=180:color=0xf3a35f:t=fill" \
    -frames:v 1 -q:v 4 photo.jpg
ff -f lavfi -i "gradients=s=640x480:c0=0x9fd3f0:c1=0xe8f4fb:x0=0:y0=0:x1=0:y1=300:nb_colors=2" \
    -vf "geq=r='if(gt(Y,300+40*sin(X/90)),40+Y/12,r(X,Y))':g='if(gt(Y,300+40*sin(X/90)),90+Y/10,g(X,Y))':b='if(gt(Y,300+40*sin(X/90)),50,b(X,Y))'" \
    -frames:v 1 -q:v 4 photo2.jpg
ff -f lavfi -i "gradients=s=320x180:rate=25:c0=0x0f2027:c1=0x2c5364:c2=0xf2994a:nb_colors=3:speed=0.02" -t 3 -c:v libx264 -profile:v high -b:v 200k -pix_fmt yuv420p \
    -x264-params log-level=none -movflags +faststart video.mp4
ff -f lavfi -i "gradients=s=300x300:c0=0x3a1c71:c1=0xd76d77:c2=0xffaf7b:nb_colors=3:type=radial" -frames:v 1 -q:v 4 cover.jpg
ff -f lavfi -i "sine=frequency=330:sample_rate=44100" -i cover.jpg -t 4 -map 0:a -map 1:v -c:a libmp3lame -b:a 64k \
    -c:v copy -id3v2_version 3 -metadata title="Lo-fi Beats Vol. 3" -metadata:s:v comment="Cover (front)" -disposition:v attached_pic song.mp3
rm cover.jpg
