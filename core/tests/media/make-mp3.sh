#!/bin/sh
# Makes the sounds in mp3/ that the MP3 converter's tests read (core/tests/mp3.rs). They're committed, so the tests
# run anywhere; ffmpeg (Homebrew's, on the Mac) is only needed again to change them. youtube.m4a is real YouTube
# sound, AAC-LC at 128 kb/s, cut without re-encoding: 20 seconds of Big Buck Bunny (© Blender Foundation, CC BY 3.0),
# fetched once with `yt-dlp -f 140 https://www.youtube.com/watch?v=aqz-KE-bpKQ` and passed in as $1.
set -eu
cd "$(dirname "$0")"
Q="-hide_banner -loglevel error -y"
SINE="-f lavfi -i sine=frequency=440:sample_rate=44100 -t 2"
mkdir -p mp3
if [ $# -gt 0 ]; then ffmpeg $Q -ss 60 -t 20 -i "$1" -c copy -map_metadata -1 mp3/youtube.m4a; fi
ffmpeg $Q $SINE -ac 1 -c:a aac -b:a 48k mp3/mono.m4a
ffmpeg $Q -f lavfi -i "sine=f=440:r=48000" -f lavfi -i "sine=f=550:r=48000" -f lavfi -i "sine=f=660:r=48000" \
    -f lavfi -i "sine=f=60:r=48000" -f lavfi -i "sine=f=770:r=48000" -f lavfi -i "sine=f=880:r=48000" \
    -filter_complex "[0][1][2][3][4][5]join=inputs=6:channel_layout=5.1[a]" -map "[a]" -t 2 -c:a aac -b:a 192k mp3/surround.m4a
ffmpeg $Q -f lavfi -i sine=frequency=440:sample_rate=96000 -t 2 -c:a aac -b:a 64k mp3/96k.m4a
# HE-AAC (SBR): only AudioToolbox, the Mac's own encoder, makes it.
ffmpeg $Q $SINE -ac 2 -c:a aac_at -profile:a 4 -b:a 32k mp3/he-aac.m4a
ffmpeg $Q $SINE -c:a libopus -b:a 48k mp3/opus.webm
ffmpeg $Q $SINE -c:a libmp3lame -b:a 64k mp3/already.mp3
ffmpeg $Q $SINE -ac 2 -c:a alac mp3/alac.m4a
