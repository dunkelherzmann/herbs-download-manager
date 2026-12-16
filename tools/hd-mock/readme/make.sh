#!/bin/sh
# Makes the README picture's media (ShotsTest.readmePictures, served under /readme/ by hd-mock, which pads each to a
# believable size): two photos (an evening sky, a hillside), a short dusk video and a song with a record on its cover, all drawn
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
# Dusk: the sun sinking towards the sea over three seconds, the sky darkening with it.
ff -f lavfi -i "color=s=320x180:r=25:d=3" -vf "format=rgb24,geq=\
r='if(gt(Y,118),if(lt(abs(X-160),26-(Y-118)/3),200,28),if(lt(hypot(X-160,Y-58-18*T),22),255,250-Y*0.7-T*25))':\
g='if(gt(Y,118),if(lt(abs(X-160),26-(Y-118)/3),130,42),if(lt(hypot(X-160,Y-58-18*T),22),205,150-Y*0.5-T*15))':\
b='if(gt(Y,118),if(lt(abs(X-160),26-(Y-118)/3),90,78),if(lt(hypot(X-160,Y-58-18*T),22),130,120+Y*0.2-T*10))'" \
    -c:v libx264 -profile:v high -b:v 200k -pix_fmt yuv420p -x264-params log-level=none -movflags +faststart video.mp4
# The song's cover: a record with its grooves and a coloured label on a warm background.
ff -f lavfi -i "color=s=300x300:d=1" -vf "format=rgb24,geq=\
r='st(0,hypot(X-150,Y-150));if(lt(ld(0),5),250,if(lt(ld(0),38),236,if(lt(ld(0),128),if(lt(mod(ld(0),6),1),64,22),242)))':\
g='st(0,hypot(X-150,Y-150));if(lt(ld(0),5),250,if(lt(ld(0),38),112,if(lt(ld(0),128),if(lt(mod(ld(0),6),1),64,22),178)))':\
b='st(0,hypot(X-150,Y-150));if(lt(ld(0),5),250,if(lt(ld(0),38),86,if(lt(ld(0),128),if(lt(mod(ld(0),6),1),70,26),120)))'" \
    -frames:v 1 -q:v 4 cover.jpg
ff -f lavfi -i "sine=frequency=330:sample_rate=44100" -i cover.jpg -t 4 -map 0:a -map 1:v -c:a libmp3lame -b:a 64k \
    -c:v copy -id3v2_version 3 -metadata title="Lo-fi Beats Vol. 3" -metadata:s:v comment="Cover (front)" -disposition:v attached_pic song.mp3
rm cover.jpg
