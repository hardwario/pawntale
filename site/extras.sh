#!/usr/bin/env bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# The music and the pictures of the analysis for the website, made by the game itself, and the pictures of all characters.
# The results go to target/site/media. Needs ffmpeg, ImageMagick, WebP, PAWNTALE_ENGINE=<path to Stockfish>, and everything
# that tools/characters needs.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${PAWNTALE_ENGINE:?where is Stockfish?}"
media=$PWD/target/site/media
mkdir -p "$media"
# About 32 LUFS below full scale, calm but audible. In the game it is quieter still.
cargo test --locked -q -p pawntale-app -- --ignored a_file_for_listening >/dev/null
ffmpeg -y -loglevel error -i target/sounds/music.wav -t 60 -af "volume=-9dB,afade=t=in:d=2,afade=t=out:st=57:d=3" "$media/music.wav"
ffmpeg -y -loglevel error -i "$media/music.wav" -c:a aac -b:a 128k -movflags +faststart "$media/music.m4a"
export PAWNTALE_ASSETS=$PWD/assets RUST_LOG=error
end=$PWD/target/site/work/end
rm -rf "$end"; mkdir -p "$end/data"
echo '{"asked":true}' >"$end/data/settings.json"
PAWNTALE_DATA=$end/data target/debug/pawntale --stage site/films/end.stage "$end" >"$end/log.txt" 2>&1 & last=$!
take() { # <language of the game> <short name>
    local out=$PWD/target/site/work/analysis-$2
    rm -rf "$out"; mkdir -p "$out/data"
    echo "{\"language\":\"$1\",\"asked\":true}" >"$out/data/settings.json"
    PAWNTALE_DATA=$out/data target/debug/pawntale --stage site/films/analysis.stage "$out" >"$out/log.txt" 2>&1
    cwebp -quiet -q 84 -m 6 -resize 1280 0 "$out/analysis.png" -o "$media/analysis-$2.webp"
}
take English en & first=$!
take Czech cs
wait "$first" "$last"
cwebp -quiet -q 82 -m 6 "$end/end.png" -o "$media/end.webp"
for set in knights samurai vikings robots legends; do
    blender -b --factory-startup --python tools/characters/lineup.py -- target/site/work/armies "$set" >/dev/null
    cwebp -quiet -q 84 -m 6 -resize 1600 0 "target/site/work/armies/$set.png" -o "$media/army-$set.webp"
done
