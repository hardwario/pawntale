# Website

The page at [pawntale.org](https://pawntale.org), in English and Czech. It recognizes the visitor's system and offers the right download with one click. There are no cookies, no tracking and nothing from other servers. The films, the music and the pictures are made by the game itself, so they are not in the repository.

```
cargo build -p pawntale-app
site/films.py                                    # 39 films, only those that are missing
PAWNTALE_ENGINE=<path to Stockfish> site/extras.sh   # music, analysis, end of a game
site/build.py                                    # puts everything into target/site/out
site/check.py                                    # tests it in Chrome; also: webkit, firefox
site/publish.sh                                  # builds, tests and publishes it, and tells the search engines
```

The **trailer** is cut by hand, so no script makes it. Its five files have to be in `target/site/media`: `trailer-en.mp4` and `trailer-cs.mp4`, `trailer-small-en.mp4` and `trailer-small-cs.mp4` for small screens, and the still picture `trailer.webp`. If they are lost, take them from the published page: their addresses there are the same names with some letters added.

Needed: [uv](https://docs.astral.sh/uv/), ffmpeg, ImageMagick, the WebP tools, `gh`, and access to the Cloudflare account of HARDWARIO.

**After a release,** run `site/publish.sh`. The download links always lead to the newest version, but its number and the sizes of the files are written into the page.

| File | Contents |
|---|---|
| `texts.json` | All words in both languages. The names of pieces, levels and phrases are those of the game |
| `page.html`, `style.css`, `page.js` | The page. `{name}` is a text, `{@file}` the address of a file, `{#name}` something that `build.py` makes |
| `privacy.en.md`, `privacy.cs.md`, `privacy.html` | The privacy notice. Change its date when you change what it says. HARDWARIO has to approve the words |
| `system.js` | Recognizes the system before the first picture. `check.py` tries it with 14 browsers |
| `worker.js` | Sends parts of films. Safari needs that, and Cloudflare does not do it for plain files |
| `films/` | What the game does in front of the camera |

For search engines and AI assistants, `build.py` writes the facts of the page as [schema.org](https://schema.org) data, a sitemap with both languages, and `llms.txt`, which is the page as plain text. All of it comes from `texts.json`, so it cannot say anything else than the page does.

Three settings are in the Cloudflare zone and not here: always use HTTPS, a redirect from `www.pawntale.org`, and no Network Error Logging, so that browsers send no reports to Cloudflare.

A browser on a device that saves power may refuse to start films by itself. The page then shows still pictures and a button to play.
