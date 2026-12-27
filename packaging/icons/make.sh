#!/bin/bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Makes the icon files from icon.svg and small.svg. Needs rsvg-convert and ImageMagick, and a Mac for icon.icns.
set -euo pipefail
cd "$(dirname "$0")"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
draw() { [ "$1" -le 32 ] && from=small.svg || from=icon.svg; rsvg-convert -w "$1" -h "$1" "$from" -o "$2"; }
for s in 32 128 256 512; do draw $s $s.png; done
for s in 16 24 32 48 64 128 256; do draw $s "$work/$s.png"; done
magick "$work"/{16,24,32,48,64,128,256}.png icon.ico
if command -v iconutil >/dev/null; then
    set="$work/icon.iconset"; mkdir "$set"
    for s in 16 32 128 256 512; do
        draw $s "$set/icon_${s}x$s.png"; draw $((s * 2)) "$set/icon_${s}x$s@2x.png"
    done
    iconutil -c icns -o icon.icns "$set"
fi
