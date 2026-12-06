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
# A plain tone at a high AAC rate (about 235 kb/s), for which LAME's V0 alone would spend only about 80 kb/s.
ffmpeg $Q $SINE -ac 2 -c:a aac -b:a 256k mp3/256k.m4a
ffmpeg $Q -f lavfi -i "sine=f=440:r=48000" -f lavfi -i "sine=f=550:r=48000" -f lavfi -i "sine=f=660:r=48000" \
    -f lavfi -i "sine=f=60:r=48000" -f lavfi -i "sine=f=770:r=48000" -f lavfi -i "sine=f=880:r=48000" \
    -filter_complex "[0][1][2][3][4][5]join=inputs=6:channel_layout=5.1[a]" -map "[a]" -t 2 -c:a aac -b:a 192k mp3/surround.m4a
ffmpeg $Q -f lavfi -i sine=frequency=440:sample_rate=96000 -t 2 -c:a aac -b:a 64k mp3/96k.m4a
# HE-AAC (SBR): only AudioToolbox, the Mac's own encoder, makes it.
ffmpeg $Q $SINE -ac 2 -c:a aac_at -profile:a 4 -b:a 32k mp3/he-aac.m4a
# With a 12 kHz tone, which only SBR's upper half carries: HE-AAC v1, its AudioSpecificConfig then rewritten from the
# backward-compatible form AudioToolbox writes (object type 2 with an SBR sync extension, 13 90 56 e5 a0) to the
# explicit one Facebook's reels use (object type 5 first: 22.05 kHz core, two channels, 44.1 kHz out, then type 2;
# 2b 92 08 00 00, the same length); the sound itself is the same in both. And HE-AAC v2 (SBR and PS).
HIGH="-f lavfi -i sine=frequency=440:sample_rate=44100 -f lavfi -i sine=frequency=12000:sample_rate=44100 -filter_complex amix=inputs=2 -t 2"
ffmpeg $Q $HIGH -ac 2 -c:a aac_at -profile:a 4 -b:a 48k mp3/explicit-sbr.m4a
python3 -I -c 'import sys; p = sys.argv[1]; d = open(p, "rb").read(); old = bytes.fromhex("139056e5a0")
assert d.count(old) == 1; open(p, "wb").write(d.replace(old, bytes.fromhex("2b92080000")))' mp3/explicit-sbr.m4a
ffmpeg $Q $HIGH -ac 2 -c:a aac_at -profile:a 28 -b:a 32k mp3/he-aac-v2.m4a
# Bare ADTS, as a stream's AAC can come: 2 s of the YouTube sound, and the HE-AAC v1 and v2 above, whose ADTS headers
# say only their 22.05 kHz core, mono for v2 (SBR and PS are found in the sound itself).
ffmpeg $Q -t 2 -i mp3/youtube.m4a -c copy -f adts mp3/adts.aac
ffmpeg $Q -i mp3/explicit-sbr.m4a -c copy -f adts mp3/he-aac.aac
ffmpeg $Q -i mp3/he-aac-v2.m4a -c copy -f adts mp3/he-aac-v2.aac
# A video with its picture in front of its sound, as a reel's MP4 has them: mono.m4a's sound, copied.
ffmpeg $Q -f lavfi -i testsrc=size=64x64:rate=10:duration=2 -i mp3/mono.m4a -map 0:v -map 1:a -c:v libx264 -pix_fmt yuv420p \
    -c:a copy -map_metadata -1 mp3/with-video.mp4
ffmpeg $Q $SINE -c:a libopus -b:a 48k mp3/opus.webm
ffmpeg $Q $SINE -c:a libmp3lame -b:a 64k mp3/already.mp3
ffmpeg $Q $SINE -ac 2 -c:a alac mp3/alac.m4a
