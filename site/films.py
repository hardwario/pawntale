#!/usr/bin/env python3
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Films the game for the website: site/films.py [name ...]. The results go to target/site/media.

Needs ffmpeg and `cargo build -p pawntale-app`. Without names, it makes only what is missing.
"""
import concurrent.futures as futures
import os
import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
WORK = ROOT / "target/site/work"
MEDIA = ROOT / "target/site/media"
NIGHT = "0x14213A"

# Who captures from where on e5: the square, the row of the position, and the move.
ATTACKERS = {
    "pawn": ("d4", "Pd", "dxe5"),
    "knight": ("c4", "N", "Nxe5"),
    "bishop": ("c3", "B", "Bxe5"),
    "rook": ("b5", "R", "Rxe5"),
    "queen": ("b2", "Q", "Qxe5"),
    "king": ("d4", "K", "Kxe5"),
}
VICTIMS = {"pawn": "p", "knight": "n", "bishop": "b", "rook": "r", "queen": "q"}


def position(attacker: str, victim: str) -> str:
    board = {"g8": "k", "f7": "p", "g7": "p", "h7": "p", "f2": "P", "g2": "P", "h2": "P", "e5": VICTIMS[victim]}
    square, piece, _ = ATTACKERS[attacker]
    if attacker == "queen":
        board["b2"] = "Q"
    if attacker != "king":
        board["g1"] = "K"
    board[square] = piece[0]
    rows = []
    for rank in range(8, 0, -1):
        row, empty = "", 0
        for file in "abcdefgh":
            piece_here = board.get(f"{file}{rank}")
            if piece_here is None:
                empty += 1
                continue
            row, empty = row + (str(empty) if empty else "") + piece_here, 0
        rows.append(row + (str(empty) if empty else ""))
    return "/".join(rows) + " w - - 0 1"


def pair_script(name: str, folder: pathlib.Path) -> str:
    attacker, victim = name.split("-takes-")
    move = ATTACKERS[attacker][2]
    game = folder / "game.pgn"
    game.write_text(f'[Event "Film"]\n[SetUp "1"]\n[FEN "{position(attacker, victim)}"]\n[Result "*"]\n\n1. {move} *\n')
    # The film ends when the pieces stand still again.
    return f"""size 1280 720
wait 10
drop {game}
wait 10
actors
click "Scenes"
settle
bare 40 10 1200 700
wait 10
film film
wait 6
key ArrowRight
wait 5
settle
wait 8
cut
"""


def film(name: str) -> str:
    folder = WORK / name
    shutil.rmtree(folder, ignore_errors=True)
    (folder / "data").mkdir(parents=True)
    (folder / "data/settings.json").write_text('{"language":"English","asked":true}')
    script = folder / "script.txt"
    own = ROOT / f"site/films/{name}.txt"
    script.write_text(own.read_text() if own.exists() else pair_script(name, folder))
    env = os.environ | {
        "PAWNTALE_ASSETS": str(ROOT / "assets"),
        "PAWNTALE_DATA": str(folder / "data"),
        "PAWNTALE_SCALE": "2",
        "RUST_LOG": "error",
    }
    run = [ROOT / "target/debug/pawntale", "--stage", script, folder]
    done = subprocess.run(run, env=env, capture_output=True, text=True, cwd=ROOT)
    if done.returncode:
        raise SystemExit(f"{name} failed:\n{done.stdout[-1500:]}{done.stderr[-1500:]}")
    pictures = len(list(folder.glob("film-*.png")))
    encode(name, folder, pictures)
    shutil.rmtree(folder)
    return f"{name}: {pictures / 30:.1f} s, " + ", ".join(
        f"{f.name} {f.stat().st_size // 1024} kB" for f in sorted(MEDIA.glob(f"{name}.*"))
    )


def encode(name: str, folder: pathlib.Path, pictures: int) -> None:
    MEDIA.mkdir(parents=True, exist_ok=True)
    cinema = name.startswith("cinema")
    size = "800:800" if cinema else {"hero": "1920:1080", "hero-tall": "900:1200", "turning": "720:720"}.get(name, "1280:720")
    # The camera comes closest in a wide picture, and the fight is in its middle.
    # The bishop stands far away from the storm that he calls.
    left = 90 if name == "cinema-storm" else 0
    cut = f"crop=ih:ih:(iw-ih)/2-{left}*ih/800," if cinema else ""
    looks = f"{cut}scale={size}:flags=lanczos"
    if name.startswith("hero") or cinema:
        # It begins and ends in the night, so nobody sees where the loop is.
        looks += f",fade=t=in:st=0:d=0.5:color={NIGHT},fade=t=out:st={pictures / 30 - 0.6:.2f}:d=0.6:color={NIGHT}"
    source = ["ffmpeg", "-y", "-loglevel", "error", "-framerate", "30", "-i", folder / "film-%04d.png"]
    colours = ["-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"]
    convert = looks + ",scale=out_color_matrix=bt709:out_range=tv"
    h264 = ["-c:v", "libx264", "-preset", "veryslow", "-crf", "25", "-movflags", "+faststart", "-an"]
    subprocess.run([*source, "-vf", convert, *colours, *h264, MEDIA / f"{name}.mp4"], check=True)
    # The picture that stands there until the film runs. For the first film, a moment of the fight.
    moment = {"hero": 120, "hero-tall": 120, "cinema-storm": 78, "cinema-ice": 88, "cinema-abyss": 78, "cinema-stone": 88, "cinema-whirl": 66, "cinema-star": 66}.get(name, 1)
    still = folder / f"film-{moment:04d}.png"
    middle = ["-gravity", "center", "-crop", f"1600x1600-{2 * left}+0", "+repage"] if cinema else []
    subprocess.run(["magick", still, *middle, "-resize", size.replace(":", "x"), folder / "still.png"], check=True)
    subprocess.run(["cwebp", "-quiet", "-q", "82", "-m", "6", folder / "still.png", "-o", MEDIA / f"{name}.webp"], check=True)


def main() -> None:
    pairs = [f"{a}-takes-{v}" for a in ATTACKERS for v in VICTIMS]
    every = [*(p.stem for p in sorted((ROOT / "site/films").glob("*.txt"))), *pairs]
    names = sys.argv[1:] or [n for n in every if not (MEDIA / f"{n}.webp").exists()]
    with futures.ThreadPoolExecutor(int(os.environ.get("JOBS", "4"))) as pool:
        for line in pool.map(film, names):
            print(line, flush=True)


if __name__ == "__main__":
    main()
