#!/usr/bin/env -S uv run --script
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# /// script
# requires-python = ">=3.12"
# dependencies = ["fonttools[woff]", "markdown", "segno"]
# ///
"""Builds the website into target/site/out. The numbers of the newest release come from GitHub.

First run site/films.py for the films, and site/extras.sh for the music and the pictures of the analysis.
"""
import array
import datetime
import hashlib
import html
import io
import json
import pathlib
import re
import shutil
import subprocess
import wave

import markdown
import segno
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

SITE = pathlib.Path(__file__).resolve().parent
ROOT = SITE.parent
MEDIA = ROOT / "target/site/media"
OUT = ROOT / "target/site/out"
NAMES = ["pawn", "knight", "bishop", "rook", "queen", "king"]
FIRST_ROW = ["rook", "knight", "bishop", "queen", "king", "bishop", "knight", "rook"]
BLUE = "".join(f"M{x} {y}h1v1h-1z" for y in range(8) for x in range(8) if (x + y) % 2)
# From the top layer to the bottom one: name, address, and the package whose version Cargo.lock knows.
PARTS = [
    ("egui", "https://www.egui.rs", "egui"),
    ("Bevy", "https://bevy.org", "bevy"),
    ("shakmaty", "https://github.com/niklasf/shakmaty", "shakmaty"),
    ("iroh", "https://www.iroh.computer", "iroh"),
    ("Stockfish", "https://stockfishchess.org", None),
    ("Rust", "https://www.rust-lang.org", None),
]
# Our own sign for a download. Apple and Microsoft do not allow their logos there without a contract.
SAVE = "M10.4 2.5h3.2v8.7h4.6L12 17.8l-6.2-6.6h4.6zM4 19h16v2.8H4z"
GITHUB = (  # The mark of GitHub, for links to GitHub.
    "M8 0c4.42 0 8 3.58 8 8a8.013 8.013 0 0 1-5.45 7.59c-.4.08-.55-.17-.55-.38 0-.27.01-1.13.01-2.2 0-.75-.25-1.23-.54-1.48 "
    "1.78-.2 3.65-.88 3.65-3.95 0-.88-.31-1.59-.82-2.15.08-.2.36-1.02-.08-2.12 0 0-.67-.22-2.2.82-.64-.18-1.32-.27-2-.27-.68 "
    "0-1.36.09-2 .27-1.53-1.03-2.2-.82-2.2-.82-.44 1.1-.16 1.92-.08 2.12-.51.56-.82 1.28-.82 2.15 0 3.06 1.86 3.75 3.64 "
    "3.95-.23.2-.44.55-.51 1.07-.46.21-1.61.55-2.33-.66-.15-.24-.6-.83-1.23-.82-.67.01-.27.38.01.53.34.19.73.9.82 1.13.16.45.68 "
    "1.31 2.69.94 0 .67.01 1.3.01 1.49 0 .21-.15.45-.55.38A7.995 7.995 0 0 1 0 8c0-4.42 3.58-8 8-8Z"
)
REPOSITORY = "https://github.com/hardwario/pawntale"
THANKS = [("Quaternius", "https://quaternius.com"), ("Kay Lousberg", "https://kaylousberg.com"), ("Lichess", "https://github.com/lichess-org/chess-openings"), ("Stockfish", "https://stockfishchess.org")]
LATIN = [*range(0x20, 0x7F), *range(0xA0, 0x180), 0x2013, 0x2014, 0x2018, 0x2019, 0x201A, 0x201C, 0x201D, 0x201E, 0x2026, 0x00D7]
FIRST = ("rook", "knight")

addresses: dict[str, str] = {}


def publish(name: str, data: bytes) -> str:
    """Saves a file under a name that changes with its contents, so that browsers may keep it for ever."""
    stem, _, ending = name.rpartition(".")
    folder = "films" if ending in ("mp4", "m4a") else "files"  # see worker.js
    path = f"/{folder}/{stem}.{hashlib.sha256(data).hexdigest()[:10]}.{ending}"
    (OUT / path[1:]).write_bytes(data)
    addresses[name] = path
    return path


def font(source: str, **limits) -> bytes:
    f = instancer.instantiateVariableFont(TTFont(ROOT / "assets/fonts" / source, recalcTimestamp=False), limits)
    # The licence of the fonts has to stay in the files.
    options = subset.Options(flavor="woff2", layout_features=["*"], name_IDs=["*"])
    s = subset.Subsetter(options)
    s.populate(unicodes=LATIN)
    s.subset(f)
    f.flavor = "woff2"
    out = io.BytesIO()
    f.save(out)
    return out.getvalue()


def symbols() -> str:
    """The pieces, drawn as in the game."""
    code = (ROOT / "crates/pawntale-app/src/pieces.rs").read_text()
    base = re.search(r'const BASE: &str = "([^"]+)"', code)[1]
    shapes = dict(re.findall(r'Role::(\w+) => \{?\s*"(M[^"]+)"', code))
    assert len(shapes) == 6
    return "".join(
        f'<symbol id="{n}" viewBox="0 0 100 100"><path stroke-linejoin="round" d="{shapes[n.title()]}{base}"/></symbol>' for n in NAMES
    ) + f'<symbol id="github" viewBox="0 0 16 16"><path d="{GITHUB}"/></symbol><symbol id="save" viewBox="0 0 24 24"><path d="{SAVE}"/></symbol>'


def position(black_below: bool = False) -> str:
    """The first position, eight units wide. page.js moves the pieces."""
    pieces = []
    for y, row in enumerate([FIRST_ROW, ["pawn"] * 8, *[[]] * 4, ["pawn"] * 8, FIRST_ROW]):
        for x, piece in enumerate(row):
            px, py = (7 - x, 7 - y) if black_below else (x, y)
            pieces.append(f'<use href="#{piece}" x="{px}" y="{py}" width="1" height="1" class="{"b" if y < 4 else "w"}" data-on="{"abcdefgh"[x]}{8 - y}"/>')
    marks = '<rect class="from" width="1" height="1"/><rect class="to" width="1" height="1"/>'
    return f'<path class="pale" d="M0 0h8v8H0z"/><path class="blue" d="{BLUE}"/>{marks}{"".join(pieces)}'


def try_board() -> str:
    """Six by five squares with a knight and a queen. page.js does the rest."""
    blue = "".join(f"M{x} {y}h1v1h-1z" for y in range(5) for x in range(6) if (x + y) % 2)
    return (
        f'<svg viewBox="0 0 6 5"><path class="pale" d="M0 0h6v5H0z"/><path class="blue" d="{blue}"/><g id="try-goals"></g>'
        '<use id="try-queen" class="b" href="#queen" width="1" height="1" x="2" y="1"/><use id="try-knight" class="w" href="#knight" width="1" height="1" x="1" y="3"/>'
        '<rect id="try-frame" x=".06" y=".06" width=".88" height=".88" rx=".08"/></svg>'
    )


def keycap(name: str) -> str:
    if name == "arrows":
        shapes = ("M2 5l5.6-3.6v7.2z", "M5 2l3.6 5.6H1.4z", "M5 8L1.4 2.4h7.2z", "M8 5L2.4 8.6V1.4z")
        return "".join(f'<kbd><svg viewBox="0 0 10 10" aria-hidden="true"><path d="{s}"/></svg></kbd>' for s in shapes)
    return f"<kbd>{name}</kbd>"


def about(t: dict, known: dict) -> str:
    """The same facts for search engines (https://schema.org)."""
    home = "https://pawntale.org" + t["home"]
    company = {"@type": "Organization", "@id": "https://www.hardwario.com/#organization", "name": "HARDWARIO a.s.", "url": "https://www.hardwario.com/"}
    game = {
        "@type": ["VideoGame", "SoftwareApplication"],
        "@id": "https://pawntale.org/#game",
        "name": "Pawntale",
        "alternateName": t["short_title"],
        "url": home,
        "description": t["description"],
        "image": "https://pawntale.org" + addresses["social.png"],
        "screenshot": f"https://pawntale.org{addresses[f'analysis-{t["lang"]}.webp']}",
        "applicationCategory": "GameApplication",
        "applicationSubCategory": "Chess",
        "genre": ["Chess", "Board game", "Strategy"],
        "gamePlatform": ["Windows", "macOS", "Linux"],
        "operatingSystem": "Windows 10, Windows 11, macOS 11, Linux",
        "playMode": ["SinglePlayer", "MultiPlayer"],
        "numberOfPlayers": {"@type": "QuantitativeValue", "minValue": 1, "maxValue": 2},
        "featureList": [t["peers_more"], t["beside_more"], t["house_more"], t["world_more"], t["theatre_more"], t["keys_more"], *t["children_list"], *t["serious_list"]],
        "softwareVersion": known["version"],
        "datePublished": known["date"],
        "downloadUrl": f"https://pawntale.org{t['home']}#download",
        "releaseNotes": f"{REPOSITORY}/releases/latest",
        "isAccessibleForFree": True,
        "offers": {"@type": "Offer", "price": "0", "priceCurrency": "EUR"},
        "inLanguage": ["en", "cs"],
        "license": "https://www.gnu.org/licenses/gpl-3.0.html",
        "sameAs": [REPOSITORY],
        "author": {"@id": company["@id"]},
        "publisher": {"@id": company["@id"]},
    }
    film = {
        "@type": "VideoObject",
        "name": t["short_title"],
        "description": t["hero_picture"],
        "thumbnailUrl": "https://pawntale.org" + addresses["hero.webp"],
        "contentUrl": "https://pawntale.org" + addresses["hero.mp4"],
        "uploadDate": "2026-12-27T09:00:00+01:00",
        "duration": "PT16S",
    }
    trailer = {
        "@type": "VideoObject",
        "name": f"Pawntale: {t['trailer']}",
        "description": t["trailer_picture"],
        "thumbnailUrl": "https://pawntale.org" + addresses["trailer.webp"],
        "contentUrl": "https://pawntale.org" + addresses[f"trailer-{t['lang']}.mp4"],
        "uploadDate": "2026-12-29T15:00:00+01:00",
        "duration": "PT1M22S",
        "inLanguage": t["lang"],
    }
    code = {"@type": "SoftwareSourceCode", "name": "Pawntale", "codeRepository": REPOSITORY, "programmingLanguage": "Rust", "license": game["license"], "targetProduct": {"@id": game["@id"]}}
    site = {"@type": "WebSite", "@id": "https://pawntale.org/#site", "name": "Pawntale", "url": "https://pawntale.org/", "inLanguage": ["en", "cs"], "publisher": {"@id": company["@id"]}}
    faq = {"@type": "FAQPage", "@id": home + "#faq", "inLanguage": t["lang"], "mainEntity": [{"@type": "Question", "name": q, "acceptedAnswer": {"@type": "Answer", "text": a}} for q, a in t["faq_list"]]}
    return json.dumps({"@context": "https://schema.org", "@graph": [game, company, site, film, trailer, code, faq]}, ensure_ascii=False).replace("</", "<\\/")


def listed(items) -> str:
    return "\n".join(f"- {item}" for item in items)


def own_lines() -> int:
    """How long our own code is, to the nearest thousand, without comments and empty lines."""
    code = (line.strip() for f in ROOT.glob("crates/*/src/**/*.rs") for line in f.read_text().splitlines())
    return round(sum(bool(line) and not line.startswith("//") for line in code), -3)


def for_assistants(t: dict, known: dict) -> str:
    """llms.txt: the page as plain text, for AI assistants (https://llmstxt.org)."""
    files = [("Windows 10 and 11, installer", "windows"), ("macOS 11 or newer, disk image", "mac"), ("Debian, Ubuntu, Linux Mint on Intel and AMD, .deb", "deb"), ("Other Linux on Intel and AMD, AppImage", "appimage"), ("Debian and Ubuntu on ARM, .deb", "deb_arm"), ("Other Linux on ARM, AppImage", "appimage_arm")]
    questions = "\n\n".join(f"### {q}\n\n{a}" for q, a in t["faq_list"])
    return f"""# Pawntale

> {t["description"]}

Version {known["version"]}, published on {known["date"]}. Free software under the GNU GPL, version 3 or later. Made by [HARDWARIO](https://www.hardwario.com/). In English and Czech. The trailer takes 82 seconds, [in English](https://pawntale.org{addresses["trailer-en.mp4"]}) or [in Czech](https://pawntale.org{addresses["trailer-cs.mp4"]}).

## Ways to play

{listed(f"{t[k]}: {t[f'{k}_more'].removesuffix(' Try the slider.')}" for k in ("beside", "house", "world", "computer"))}

## Peer to peer

{t["peers_more"]}

{listed(f"{a}: {b}" for a, b in t["peer_facts"])}

## Features

- {t["theatre_more"]}
- {t["cinema"]}: {t["cinema_more"]}
- {t["keys_more"]}
- {t["music"]}: {t["music_more"].split(". ")[0]}.
{listed(f"For children: {x}" for x in t["children_list"])}
{listed(f"For serious players: {x}" for x in t["serious_list"])}

## Download

{listed(f"[{n}]({known[f'{k}_url']}), {known[f'{k}_size']}" for n, k in files)}

## Questions and answers

{questions}

## Made with

{listed(f"[{n}]({a}): {x.replace('{lines}', f'{own_lines():,}')}" for (n, a, _), x in zip(PARTS, t["tech_layers"]))}

## Links

- [Website in English](https://pawntale.org/), [in Czech](https://pawntale.org/cs/)
- [Privacy](https://pawntale.org{t["privacy_home"]})
- [Source code]({REPOSITORY}), [what is new]({REPOSITORY}/blob/main/CHANGELOG.md), [report a problem]({REPOSITORY}/issues)
"""


def layers() -> str:
    """The game as six layers, each eight squares wide."""
    glass = '<path class="glass" d="M0 0h8v8H0z"/>'
    grid = f'<path class="grid" d="{"".join(f"M{i} 0V8M0 {i}H8" for i in range(1, 8))}"/>'
    hops = "".join(f'<circle class="gold" cx="{x + 0.5}" cy="{y + 0.5}" r=".2"/>' for x, y in [(1, 2), (1, 4), (2, 1), (2, 5), (4, 1), (4, 5), (5, 2), (5, 4)])
    twigs, nodes = [], []
    for i in range(3):
        a = 1.5 + 2.5 * i
        twigs.append(f"M.9 4L3.4 {a}" + "".join(f"M3.4 {a}L6.9 {a - 0.75 + 0.75 * k}" for k in range(3)))
        nodes += [(3.4, a), *[(6.9, a - 0.75 + 0.75 * k) for k in range(3)]]
    art = [
        f'{glass}<rect class="raised" x=".5" y=".5" width="4.6" height=".9" rx=".2"/><rect class="raised" x="5.5" y=".5" width="2" height="4.6" rx=".2"/>'
        '<rect class="fill" x="5.8" y="5.5" width="1.7" height=".8" rx=".2"/><rect class="line" x="5.8" y="1" width="1.4" height=".5" rx=".1"/>'
        '<rect class="line" x="5.8" y="1.9" width="1.1" height=".5" rx=".1"/><rect class="line" x="5.8" y="2.8" width="1.4" height=".5" rx=".1"/>'
        '<rect class="raised" x=".5" y="6.6" width="4.6" height=".9" rx=".2"/><text x=".8" y="7.28">10:00</text><text x=".8" y="1.18">9:41</text>',
        position(),
        f'{glass}{grid}<use href="#knight" x="3" y="3" width="1" height="1" class="w"/>{hops}',
        f'{glass}<path class="arc" d="M1.4 6.6Q1.4 1.4 6.6 1.4"/><circle class="gold" cx="1.4" cy="6.6" r=".55"/><circle class="gold" cx="6.6" cy="1.4" r=".55"/>',
        f'{glass}<path class="grid twig" d="{"".join(twigs)}"/><path class="arc" d="M.9 4L3.4 4L6.9 3.25"/><circle class="gold" cx=".9" cy="4" r=".32"/>'
        + "".join(f'<circle class="{"gold" if (x, y) in [(3.4, 4.0), (6.9, 3.25)] else "node"}" cx="{x}" cy="{y}" r=".2"/>' for x, y in nodes),
        '<path class="base" d="M0 0h8v8H0z"/><text class="big" x=".5" y="7.45">Rust</text>',
    ]
    return "".join(f'<svg class="layer" viewBox="0 0 8 8">{a}</svg>' for a in art)


def made_of(t: dict) -> str:
    lock = (ROOT / "Cargo.lock").read_text()
    count = f"{own_lines():,}".replace(",", "\u00a0" if t["lang"] == "cs" else ",")
    stockfish = re.search(r"Stockfish (\d+)", t["computer_more"])[1]
    out = []
    for (name, address, package), text in zip(PARTS, t["tech_layers"]):
        version = re.search(rf'name = "{package}"\nversion = "(\d+\.\d+)', lock)[1] if package else {"Stockfish": stockfish}.get(name, "")
        out.append(
            f'<li><h3><a href="{address}" target="_blank" rel="noopener">{name}</a> <small>{version}</small></h3>'
            f"<p>{html.escape(text.replace('{lines}', count))}</p></li>"
        )
    return "".join(out)


def heard(bars: int = 120) -> str:
    """How loud the music is, as bars."""
    with wave.open(str(MEDIA / "music.wav")) as w:
        samples = array.array("h", w.readframes(w.getnframes()))
    size = len(samples) // bars
    loud = [(sum(s * s for s in samples[i * size : (i + 1) * size : 7]) / (size / 7)) ** 0.5 for i in range(bars)]
    top = max(loud)
    rects = (
        f'<rect x="{i * 10 + 2}" y="{50 - h:.1f}" width="6" height="{2 * h:.1f}" rx="3"/>'
        for i, h in enumerate(4 + 44 * (v / top) ** 1.4 for v in loud)
    )
    return f'<svg viewBox="0 0 {bars * 10} 100" preserveAspectRatio="none" aria-hidden="true">{"".join(rects)}</svg>'


def release() -> dict[str, str]:
    out = subprocess.run(["gh", "api", "repos/hardwario/pawntale/releases/latest"], capture_output=True, text=True, check=True)
    r = json.loads(out.stdout)
    sizes = {a["name"]: f"{round(a['size'] / 1e6)}\u00a0MB" for a in r["assets"]}
    files = {
        "mac": "Pawntale-macOS.dmg",
        "windows": "Pawntale-Windows-Setup.exe",
        "deb": "Pawntale-Linux-amd64.deb",
        "appimage": "Pawntale-Linux-x86_64.AppImage",
        "deb_arm": "Pawntale-Linux-arm64.deb",
        "appimage_arm": "Pawntale-Linux-aarch64.AppImage",
    }
    known = {"version": r["tag_name"].removeprefix("v"), "date": r["published_at"][:10]}
    for key, file in files.items():
        known[f"{key}_size"] = sizes[file]
        # Always the newest release, also if nobody builds this page again.
        known[f"{key}_url"] = f"https://github.com/hardwario/pawntale/releases/latest/download/{file}"
    return known


def thanked(t: dict) -> str:
    return "".join(f'<li><a href="{address}" target="_blank" rel="noopener">{name}</a> {html.escape(what)}</li>' for (name, address), what in zip(THANKS, t["thanks_list"]))


def fill(template: str, words: dict, raw: dict) -> str:
    def value(m: re.Match) -> str:
        key = m[1]
        if key[0] == "#":
            return raw[key[1:]]
        if key[0] == "*":
            return words[key[1:]]
        return html.escape(words[key])

    template = re.sub(r"(?<=\{@)([\w-]+)\{lang\}", lambda m: m[1] + words["lang"], template)
    template = re.sub(r"\{@([\w.-]+)\}", lambda m: addresses[m[1]], template)
    out = re.sub(r"\{([#*]?\w+)\}", value, template)
    if words["lang"] == "cs":  # No line ends with a single letter.
        out = re.sub(r"(?<=[\s>(])([kosuvzaiKOSUVZAI]) (?=\w)", "\\1\u00a0", out)
    return out


def privacy(t: dict, other: dict, end: str) -> str:
    """The privacy notice, with the end of the front page."""
    text = markdown.markdown((SITE / f"privacy.{t['lang']}.md").read_text(), extensions=["tables"], output_format="html")
    # Cloudflare would replace the address and add a script of its own.
    text = re.sub(r'<a href="mailto:.*?</a>', r"<!--email_off-->\g<0><!--/email_off-->", text)
    text = text.replace('<a href="https://', '<a target="_blank" rel="noopener" href="https://')
    # On a phone, the cells stand below each other and need the names of their columns.
    names = re.findall(r"<th>(.*?)</th>", text)
    cells = iter(range(text.count("<td>")))
    text = re.sub("<td>", lambda _: f'<td data-name="{names[next(cells) % len(names)]}">', text)
    words = {k: v for k, v in t.items() if isinstance(v, str)} | {"other_home": other["privacy_home"]}
    return fill((SITE / "privacy.html").read_text().replace("{#last}", end), words, {"text": text, "thanks_items": thanked(t)})


def page(template: str, t: dict, known: dict) -> str:
    sizes = {k.removesuffix("_size"): v for k, v in known.items() if k.endswith("_size")}

    def takes(a: str, v: str) -> str:
        return f"{t['pieces'][NAMES.index(a)]} {t['takes']} {t['victims'][NAMES.index(v)]}!"

    pairs = [(a, v) for a in NAMES for v in NAMES[:5]]
    films = {
        "films": {f"{a}-takes-{v}": [addresses[f"{a}-takes-{v}.webp"], addresses[f"{a}-takes-{v}.mp4"]] for a, v in pairs},
        "captions": {f"{a}-takes-{v}": takes(a, v) for a, v in pairs},
    }

    def strip(name: str, pieces: list[str], first: str) -> str:
        return "".join(
            f'<label><input type="radio" name="{name}" value="{p}"{" checked" if p == first else ""}>'
            f'<svg aria-hidden="true"><use href="#{p}"/></svg><span class="sr">{t["pieces"][NAMES.index(p)]}</span></label>'
            for p in pieces
        )

    chat = [("mine", t["chat"][0]), ("", t["chat"][1]), ("mine", t["chat"][2]), ("emoji", "🎉")]
    items = lambda key: "".join(f"<li>{html.escape(x)}</li>" for x in t[key])
    raw = {
        "symbols": symbols(),
        "films": html.escape(json.dumps(films, ensure_ascii=False, separators=(",", ":"))),
        "attackers": strip("hero", NAMES, FIRST[0]),
        "prey": strip("victim", NAMES[:5], FIRST[1]),
        "flags": "".join(f'<label><input type="radio" name="army" value="{x}"{" checked" if not i else ""}>{html.escape(name)}</label>' for i, (x, name, _) in enumerate(t["army_list"])),
        "parade": "".join(
            f'<figure data-army="{x}"><img src="{addresses[f"army-{x}.webp"]}" alt="{html.escape(name + ": " + t["army_picture"])}" width="1600" height="576" loading="lazy">'
            f"<figcaption>{html.escape(what)}</figcaption></figure>"
            for x, name, what in t["army_list"]
        ),
        "level_names": html.escape(json.dumps(t["levels"], ensure_ascii=False)),
        "opponents": '<svg><use href="#knight"/></svg>',
        "children_items": items("children_list"),
        "serious_items": items("serious_list"),
        "chat_items": "".join(f'<span class="{c}">{html.escape(x)}</span>' for c, x in chat),
        "wave": heard(),
        "board_white": f'<svg viewBox="0 0 8 8">{position()}</svg>',
        "board_black": f'<svg viewBox="0 0 8 8">{position(black_below=True)}</svg>',
        "peer_facts": "".join(f"<div><dt>{html.escape(a)}</dt><dd>{html.escape(b)}</dd></div>" for a, b in t["peer_facts"]),
        "layers": layers(),
        "keys_list": "".join(f"<div><dt>{''.join(keycap(k) for k in keys.split())}</dt><dd>{html.escape(what)}</dd></div>" for keys, what in t["keys_list"]),
        "try_texts": html.escape(json.dumps({k[4:]: v for k, v in t.items() if k.startswith("try_") and k != "try_board"}, ensure_ascii=False)),
        "try_board_picture": try_board(),
        "faq_items": "".join(f"<details><summary><h3>{html.escape(q)}</h3></summary><p>{html.escape(a)}</p></details>" for q, a in t["faq_list"]),
        "parts": made_of(t),
        "thanks_items": thanked(t),
        "data": about(t, known),
    }
    words = {k: v for k, v in t.items() if isinstance(v, str)} | known
    words |= {"first_caption": takes(*FIRST), "third_level": t["levels"][2]}
    for key in ("for_mac", "for_windows", "for_linux", "for_linux_arm"):
        words[key] = words[key].format(**sizes)
    words["news"] = words["news"].format(version=known["version"])
    return fill(template, words, raw)


def once(pairs: list[tuple[str, object]]) -> dict[str, object]:
    """A text with the same name as another one would replace it without a word."""
    names = [name for name, _ in pairs]
    twice = {name for name in names if names.count(name) > 1}
    if twice:
        raise SystemExit(f"twice in texts.json: {', '.join(sorted(twice))}")
    return dict(pairs)


def main() -> None:
    shutil.rmtree(OUT, ignore_errors=True)
    (OUT / "files").mkdir(parents=True)
    (OUT / "films").mkdir()
    (OUT / "cs").mkdir()
    publish("bricolage.woff2", font("Bricolage-var.ttf", opsz=96, wght=800, wdth=100))
    publish("figtree.woff2", font("Figtree-var.ttf", wght=(400, 800)))
    for file in sorted([*MEDIA.glob("*.mp4"), *MEDIA.glob("*.webp"), MEDIA / "music.m4a"]):
        publish(file.name, file.read_bytes())
    publish("icon.svg", (ROOT / "packaging/icons/icon.svg").read_bytes())
    publish("icon.png", (ROOT / "packaging/icons/256.png").read_bytes())
    publish("social.png", (ROOT / "docs/images/social-preview.png").read_bytes())
    publish("hardwario-logo-white.svg", (ROOT / "assets/sponsor/hardwario-logo-white.svg").read_bytes())
    code = io.BytesIO()
    segno.make("https://pawntale.org", error="m").save(code, kind="svg", border=3, light="#ffffff", dark="#14213a", xmldecl=False, scale=10)
    publish("code.svg", code.getvalue())
    publish("system.js", (SITE / "system.js").read_bytes())
    publish("page.js", (SITE / "page.js").read_bytes())
    style = re.sub(r"\{@([\w.-]+)\}", lambda m: addresses[m[1]], (SITE / "style.css").read_text())
    publish("style.css", style.encode())

    known = release()
    texts = json.loads((SITE / "texts.json").read_text(), object_pairs_hook=once)
    assert texts["en"].keys() == texts["cs"].keys()
    template = (SITE / "page.html").read_text()
    (OUT / "index.html").write_text(page(template, texts["en"], known))
    (OUT / "cs/index.html").write_text(page(template, texts["cs"], known))
    end = re.search(r'  <div class="last">.*?\n  </div>', template, re.S)[0]
    for t, other in ((texts["en"], texts["cs"]), (texts["cs"], texts["en"])):
        folder = OUT / t["privacy_home"].strip("/")
        folder.mkdir()
        (folder / "index.html").write_text(privacy(t, other, end))
    lost = re.sub(r"\{@([\w.-]+)\}", lambda m: addresses[m[1]], (SITE / "404.html").read_text())
    (OUT / "404.html").write_text(lost)
    shutil.copy(SITE / "_headers", OUT / "_headers")
    (OUT / "robots.txt").write_text("User-agent: *\nAllow: /\nSitemap: https://pawntale.org/sitemap.xml\n")
    today = datetime.date.today().isoformat()
    urls = ""
    for key in ("home", "privacy_home"):
        en, cs = texts["en"][key], texts["cs"][key]
        others = "".join(f'<xhtml:link rel="alternate" hreflang="{l}" href="https://pawntale.org{p}"/>' for l, p in (("en", en), ("cs", cs), ("x-default", en)))
        urls += "".join(f"<url><loc>https://pawntale.org{p}</loc><lastmod>{today}</lastmod>{others}</url>" for p in (en, cs))
    (OUT / "sitemap.xml").write_text(
        '<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" '
        f'xmlns:xhtml="http://www.w3.org/1999/xhtml">{urls}</urlset>'
    )
    (OUT / "llms.txt").write_text(for_assistants(texts["en"], known))
    size = sum(f.stat().st_size for f in OUT.rglob("*") if f.is_file())
    print(f"Version {known['version']}, {size / 1e6:.1f} MB in {OUT}")


if __name__ == "__main__":
    main()
