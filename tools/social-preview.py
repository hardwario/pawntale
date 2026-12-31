#!/usr/bin/env -S uv run --script
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# /// script
# requires-python = ">=3.12"
# dependencies = ["pillow==12.0.0"]
# ///
"""Makes docs/images/social-preview.png again, the picture that others see when somebody shares a link to the project. Needs
target/debug/pawntale and rsvg-convert.

The website takes it from there. On GitHub, somebody has to upload it by hand: Settings, General, Social preview.
"""
import io, os, pathlib, shutil, subprocess
from PIL import Image, ImageDraw, ImageFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
WORK = ROOT / "target/social"
WIDTH, HEIGHT = 1280, 640
NAVY, GOLD, WHITE, MUTED = (20, 33, 58), (255, 194, 71), (244, 247, 251), (158, 178, 211)
# The part of the scene, in dots of the big picture: where it begins and how much smaller it gets.
LEFT, TOP, SCALE = -210, 110, 0.63


def font(file, size, **axes):
    f = ImageFont.truetype(ROOT / "assets/fonts" / file, size)
    names = {"Weight": "wght", "Optical Size": "opsz", "Width": "wdth"}
    f.set_variation_by_axes([axes.get(names.get(a["name"].decode(), ""), a["default"]) for a in f.get_variation_axes()])
    return f


shutil.rmtree(WORK, ignore_errors=True)
(WORK / "data").mkdir(parents=True)
(WORK / "data/settings.json").write_text('{"language":"English","asked":true}')
env = os.environ | {"PAWNTALE_DATA": str(WORK / "data"), "PAWNTALE_ASSETS": str(ROOT / "assets"), "PAWNTALE_SCALE": "2", "RUST_LOG": "error"}
script = ROOT / "tests/readme/social.txt"
subprocess.run([ROOT / "target/debug/pawntale", "--stage", script, WORK], check=True, env=env, stdout=subprocess.DEVNULL)
shot = Image.open(WORK / "social.png").convert("RGB")
shot = shot.resize((round(shot.width * SCALE), round(shot.height * SCALE)), Image.LANCZOS)

picture = Image.new("RGB", (WIDTH, HEIGHT), NAVY)
picture.paste(shot, (round(-LEFT * SCALE), round(-TOP * SCALE)))
# The night at the left, where the words are.
shade = Image.new("L", (WIDTH, 1))
for x in range(WIDTH):
    t = min(1, max(0, (x - 470) / 230))
    shade.putpixel((x, 0), round(255 * (1 - t * t * (3 - 2 * t))))
picture.paste(NAVY, (0, 0), shade.resize((WIDTH, HEIGHT)))

icon = subprocess.run(["rsvg-convert", "-h", "118", ROOT / "packaging/icons/icon.svg"], check=True, capture_output=True).stdout
icon = Image.open(io.BytesIO(icon)).convert("RGBA")
picture.paste(icon, (55, 88), icon)
draw = ImageDraw.Draw(picture)
for y, text, color, f in (
    (304, "Pawntale", GOLD, font("Bricolage-var.ttf", 108, wght=800, opsz=96)),
    (395, "The chess game", WHITE, font("Figtree-var.ttf", 42, wght=400)),
    (443, "that comes alive", WHITE, font("Figtree-var.ttf", 42, wght=400)),
    (514, "Free and open source", MUTED, font("Figtree-var.ttf", 26, wght=400)),
    (545, "Windows · macOS · Linux", MUTED, font("Figtree-var.ttf", 26, wght=400)),
):
    draw.text((64 - draw.textbbox((0, 0), text, font=f, anchor="ls")[0], y), text, font=f, fill=color, anchor="ls")
picture.save(ROOT / "docs/images/social-preview.png", optimize=True)
