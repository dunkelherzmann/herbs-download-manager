#!/bin/sh
# Makes clip.mp4, the in-app browser tests' video file (6 s, 160x90, its index first as players want it), with
# Homebrew's ffmpeg. It's committed, so the tests run anywhere; ffmpeg is only needed again to change it.
set -eu
cd "$(dirname "$0")"
ffmpeg -hide_banner -loglevel error -y -f lavfi -i testsrc2=size=160x90:rate=25 -f lavfi -i sine=frequency=440:sample_rate=44100 \
    -t 6 -c:v libx264 -profile:v high -b:v 120k -x264-params log-level=none -c:a aac -b:a 32k -movflags +faststart clip.mp4
