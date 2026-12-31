#!/usr/bin/env -S uv run --script
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# /// script
# requires-python = ">=3.12"
# dependencies = ["pillow==12.0.0"]
# ///
"""Makes the pictures of the Windows installer. Needs target/debug/pawntale and rsvg-convert.

NSIS wants bitmaps of 164 x 314 and 150 x 57 dots. The small ones have exactly this size. The others have three times as many
dots, for screens with small dots, and Windows makes them smaller by leaving out every second dot or so (look.nsh).
"""
import io, os, pathlib, shutil, subprocess
from PIL import Image, ImageChops, ImageDraw, ImageFont

HERE = pathlib.Path(__file__).parent
ROOT = HERE.parent.parent
WORK = ROOT / "target/installer"
SCALE = 3
LOGO = ROOT / "assets/sponsor/hardwario-logo-white.svg"
NAVY, GOLD, INK, WHITE = (20, 33, 58), (255, 194, 71), (20, 33, 58), (255, 255, 255)
MADE = {"English": "Made by", "Czech": "Vytvořilo"}


def font(file, size, **axes):
    f = ImageFont.truetype(ROOT / "assets/fonts" / file, round(size * SCALE))
    names = {"Weight": "wght", "Optical Size": "opsz", "Width": "wdth"}
    f.set_variation_by_axes([axes.get(names.get(a["name"].decode(), ""), a["default"]) for a in f.get_variation_axes()])
    return f


def drawing(file, height):
    png = subprocess.run(["rsvg-convert", "-h", str(round(height * SCALE)), file], check=True, capture_output=True).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA")


def write(picture, at, text, f, color):
    """The left edge and the base line of the letters are at this point."""
    d = ImageDraw.Draw(picture)
    x, y = at[0] * SCALE, at[1] * SCALE
    d.text((x - d.textbbox((0, 0), text, font=f, anchor="ls")[0], y), text, font=f, fill=color, anchor="ls")


def save(picture, name):
    picture.resize((picture.width // SCALE, picture.height // SCALE), Image.LANCZOS).save(HERE / f"{name}-small.bmp")
    # Every dot becomes the average of four, so that no edge gets ragged when Windows leaves out some of them.
    w, h = picture.size
    wide = Image.new("RGB", (w + 1, h + 1))
    wide.paste(picture, (1, 1)), wide.paste(picture, (0, 0))
    row = ImageChops.blend(wide.crop((0, 0, w, h + 1)), wide.crop((1, 0, w + 1, h + 1)), 0.5)
    ImageChops.blend(row.crop((0, 0, w, h)), row.crop((0, 1, w, h + 1)), 0.5).save(HERE / f"{name}.bmp")


def scene():
    if WORK.exists():
        shutil.rmtree(WORK)
    (WORK / "data").mkdir(parents=True)
    (WORK / "data/settings.json").write_text('{"asked":true}')
    env = os.environ | {"PAWNTALE_DATA": str(WORK / "data"), "PAWNTALE_ASSETS": str(ROOT / "assets"), "RUST_LOG": "error"}
    subprocess.run([ROOT / "target/debug/pawntale", "--stage", HERE / "picture.stage", WORK], check=True, env=env, stdout=subprocess.DEVNULL)
    return Image.open(WORK / "picture.png").convert("RGB")


def side(shot):
    w, h = 164 * SCALE, 314 * SCALE
    left, top, width = 455, 0, 1240
    p = shot.crop((left, top, left + width, top + round(width * h / w))).resize((w, h), Image.LANCZOS)
    # Dark at the top and at the bottom, where the words are.
    shade = Image.new("L", (1, h))
    for y in range(h):
        t = y / h
        above, below = max(0, 1 - t / 0.30), min(1, max(0, (t - 0.60) / 0.20))
        shade.putpixel((0, y), round(255 * max(above * 0.9, 0.97 * below * below * (3 - 2 * below))))
    p.paste(NAVY, (0, 0), shade.resize((w, h)))
    write(p, (15, 43), "Pawntale", font("Bricolage-var.ttf", 30, wght=800, opsz=96), GOLD)
    return p


shot = scene()
for language, words in MADE.items():
    p = side(shot)
    if LOGO.exists():  # Changed versions of the game have to delete it, see NOTICE.md.
        write(p, (15, 264), words, font("Figtree-var.ttf", 12, wght=500), (214, 224, 240))
        logo = drawing(LOGO, 25)
        p.paste(logo, (15 * SCALE, 273 * SCALE), logo)
    save(p, f"side-{language}")

head = Image.new("RGB", (150 * SCALE, 57 * SCALE), WHITE)
icon = drawing(ROOT / "packaging/icons/icon.svg", 46)
head.paste(icon, (4 * SCALE, 5 * SCALE), icon)
write(head, (51, 36), "Pawntale", font("Bricolage-var.ttf", 21, wght=800, opsz=96), INK)
save(head, "head")
