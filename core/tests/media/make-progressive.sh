#!/bin/sh
# Makes the whole video files (progressive MP4, not a stream) in progressive/ with ffmpeg (Homebrew's, on the Mac), for
# saving a whole file as MKV or as its sound (the format choice). They're committed, so the tests run anywhere; ffmpeg
# is only needed again to change them. Six seconds each, 160x90, H.264 with B-frames.
set -eu
cd "$(dirname "$0")"
SRC="-f lavfi -i testsrc2=size=160x90:rate=25 -f lavfi -i sine=frequency=440:sample_rate=44100 -t 6"
V264="-c:v libx264 -profile:v high -bf 2 -g 25 -b:v 60k -x264-params log-level=none"
Q="-hide_banner -loglevel error -y -fflags +bitexact"
rm -rf progressive && mkdir progressive
# Its index (moov) first, as a site serves a video to play while it loads; AAC sound.
ffmpeg $Q $SRC $V264 -c:a aac -b:a 32k -movflags +faststart progressive/h264-aac.mp4
# Its index last, as a camera or a plain encode writes it.
ffmpeg $Q $SRC $V264 -c:a aac -b:a 32k progressive/moov-last.mp4
# MP3 sound inside the MP4.
ffmpeg $Q $SRC $V264 -c:a libmp3lame -b:a 32k progressive/h264-mp3.mp4
