#!/usr/bin/env python3
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Collects the licences of everything by others that is inside our program, into target/licences/LIBRARIES.txt. Most of them
ask for that. Every package gets the same file, for all systems together.
"""
import collections
import json
import os
import pathlib
import re
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "target/licences/LIBRARIES.txt"
TARGETS = ["aarch64-apple-darwin", "x86_64-apple-darwin", "aarch64-unknown-linux-gnu", "x86_64-unknown-linux-gnu", "x86_64-pc-windows-gnu"]
APPIMAGE = """The AppImage begins with a small program of the AppImage project that opens the file: https://github.com/AppImage. It is
under the MIT licence (above) and contains libfuse (GNU LGPL 2.1, above), squashfuse (BSD) and compression libraries. Their
source code is at https://github.com/AppImage/type2-runtime and https://github.com/AppImage/AppImageKit."""
# The names under which libraries keep their licences, and those of the fonts inside egui.
NAMES = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense|ofl|ufl|.*licen[cs]e|hack-regular)([-_.].*)?", re.I)
NOT = {".rs", ".toml", ".html", ".ttf", ".py", ".json", ".sh", ".yml", ".yaml"}
MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom
the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE,
ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""


def libraries(target: str) -> dict[str, dict]:
    """Everything that `pawntale` is built from on this system, except for tests and build scripts."""
    out = subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target], cwd=ROOT, capture_output=True, text=True, check=True)
    data = json.loads(out.stdout)
    packages = {p["id"]: p for p in data["packages"]}
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    todo = [i for i, p in packages.items() if p["name"] == "pawntale-app"]
    seen = set(todo)
    while todo:
        for d in nodes[todo.pop()]["deps"]:
            if d["pkg"] not in seen and any(k["kind"] is None for k in d["dep_kinds"]):
                seen.add(d["pkg"])
                todo.append(d["pkg"])
    return {i: packages[i] for i in seen if packages[i]["source"]}


def texts(folder: pathlib.Path) -> list[str]:
    files = [f for pattern in ("*", "*/*") for f in sorted(folder.glob(pattern)) if f.is_file() and NAMES.fullmatch(f.name) and f.suffix not in NOT]
    files += [f for d in ("LICENSES", "licenses") if (folder / d).is_dir() for f in sorted((folder / d).iterdir()) if f.is_file()]
    return [f.read_text(errors="replace").replace("\r", "").strip() for f in dict.fromkeys(files)]


def main() -> None:
    found = {i: p for t in TARGETS for i, p in libraries(t).items()}
    who = collections.defaultdict(list)
    first = {}
    bare = []
    for p in sorted(found.values(), key=lambda p: (p["name"], p["version"])):
        name = f"{p['name']} {p['version']}"
        assert p["license"] or p["license_file"], f"{name} has no licence"
        mine = {re.sub(r"\W+", " ", t).lower(): t for t in texts(pathlib.Path(p["manifest_path"]).parent)}
        for key, text in mine.items():
            who[key].append(name)
            first.setdefault(key, text)
        if not mine:
            bare.append(f"{name}: {p['license']}. {', '.join(p['authors']) or p['repository'] or ''}")
    line = "=" * 100
    parts = [
        "LIBRARIES IN PAWNTALE AND THEIR LICENCES\n\n"
        f"Pawntale contains {len(found)} libraries written by others, some of them only on one system, and the standard library of Rust.\n"
        "Every one of them is at https://crates.io, with its source code. Each licence stands here once, below the names of the\n"
        "libraries that come with it. Where a library offers a choice, Pawntale uses it under a licence that fits the GNU GPL, version 3."
    ]
    parts += [f"{', '.join(who[k])}\n{line}\n\n{first[k]}" for k in sorted(who, key=lambda k: (-len(who[k]), who[k]))]
    if bare:
        parts.append("These libraries come without a text. The common texts of their licences are above, and this is the one of MIT:\n" + line + "\n\n" + "\n".join(bare) + "\n\n" + MIT)
    parts.append(f"The standard library of Rust\n{line}\n\nCopyright (c) The Rust Project Contributors. Under the Apache License, Version 2.0, or the MIT licence (above),\nas you choose. Details: https://github.com/rust-lang/rust/blob/master/COPYRIGHT")
    parts.append(f"Linux, AppImage\n{line}\n\n{APPIMAGE}")
    parts.append(f"Windows\n{line}\n\n{(ROOT / 'packaging/mingw-w64-runtime.txt').read_text().strip()}")
    assert "GNU LESSER GENERAL PUBLIC LICENSE\n                       Version 2.1" in "".join(parts)
    # Several packages can be built at the same time, and nobody may read half of it.
    OUT.parent.mkdir(parents=True, exist_ok=True)
    part = OUT.with_suffix(f".{os.getpid()}")
    part.write_text(("\n\n\n" + line + "\n").join(parts) + "\n", encoding="utf-8")
    part.replace(OUT)
    print(f"{len(found)} libraries, {len(first)} texts, {len(bare)} without one, {OUT.stat().st_size // 1024} KB in {OUT}")


if __name__ == "__main__":
    main()
