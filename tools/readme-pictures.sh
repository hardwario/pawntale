#!/usr/bin/env bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Makes the pictures of the README in docs/images again, with the scripts from tests/readme.
# Needs ImageMagick and WebP (brew install imagemagick webp), and PAWNTALE_ENGINE=<path to Stockfish>.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${PAWNTALE_ENGINE:?where is Stockfish?}"
cargo build --locked -p pawntale-app
export PAWNTALE_ASSETS=$PWD/assets RUST_LOG=error
out=$PWD/target/readme
rm -rf "$out"
scripts=()
for name in film boards analysis chat-ema chat-jonas; do
    mkdir -p "$out/$name/data"
    echo '{"language":"English","asked":true}' >"$out/$name/data/settings.json"
    PAWNTALE_DATA=$out/$name/data target/debug/pawntale --stage "tests/readme/$name.txt" "$out/$name" >"$out/$name/log.txt" 2>&1 &
    scripts+=("$!:$name")
done
failed=0
for one in "${scripts[@]}"; do wait "${one%%:*}" || { echo "${one#*:} failed, see $out/${one#*:}/log.txt" >&2; failed=1; }; done
[ "$failed" = 0 ]

mkdir -p docs/images
for picture in boards/board-3d boards/board-2d analysis/analysis chat-ema/chat; do
    cwebp -quiet -q 86 -m 6 "$out/$picture.png" -o "docs/images/$(basename "$picture").webp"
done
# Every second picture, without the panel at the side. The board alone tells the story.
mkdir "$out/small"
find "$out/film" -name 'film-*.png' | sort | awk 'NR >= 30 && NR <= 400 && NR % 2 == 0' |
    xargs -P 8 -I{} sh -c 'magick "$1" -crop 1720x1336+0+104 +repage -filter Lanczos -resize 800x "$2/$(basename "$1")"' _ {} "$out/small"
img2webp -loop 0 -lossy -q 70 -m 4 -d 50 "$out"/small/*.png -o docs/images/checkmate.webp >/dev/null
# The cinema: the still pictures of three films for the website.
site/films.py cinema-storm cinema-ice cinema-whirl
magick target/site/media/cinema-{storm,ice,whirl}.webp +append "$out/cinema.png"
cwebp -quiet -q 84 -m 6 -resize 1800 0 "$out/cinema.png" -o docs/images/cinema.webp
# The four new armies. This needs what tools/characters needs.
for set in samurai vikings robots legends; do
    blender -b --factory-startup --python tools/characters/lineup.py -- "$out/sets" "$set" >/dev/null
done
magick \( "$out"/sets/{samurai,vikings}.png -resize 900x +append \) \( "$out"/sets/{robots,legends}.png -resize 900x +append \) -append "$out/sets.png"
cwebp -quiet -q 84 -m 6 "$out/sets.png" -o docs/images/sets.webp
ls -l docs/images
