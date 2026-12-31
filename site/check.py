#!/usr/bin/env -S uv run --script
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# /// script
# requires-python = ">=3.11"
# dependencies = ["playwright"]
# ///
"""Tests the website that site/build.py made: detection of the system, layout from 320 to 2560 pixels, films, slider,
music and downloads. Uses the installed Chrome. For the other engines: uv run --with playwright playwright install webkit firefox

    site/check.py [chrome|webkit|firefox] [--pictures <folder>] [--address https://pawntale.org]
"""
import argparse
import functools
import http.server
import io
import json
import pathlib
import re
import threading

from playwright.sync_api import sync_playwright

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "target/site/out"
MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/"
SAFARI = "605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15"
CHROME = "537.36 (KHTML, like Gecko) Chrome/140.0.0.0"
# name: (user agent, platform, touch points, platform and processor of userAgentData, expected system)
BROWSERS = {
    "Chrome on Windows": (f"Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/{CHROME} Safari/537.36", "Win32", 0, "Windows", "windows"),
    "Edge on a Windows tablet": (f"Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/{CHROME} Safari/537.36 Edg/140", "Win32", 10, "Windows", "windows"),
    "Firefox on Windows": ("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0", "Win32", 0, None, "windows"),
    "Safari on a Mac": (MAC + SAFARI, "MacIntel", 0, None, "mac"),
    "Chrome on a Mac": (f"{MAC}{CHROME} Safari/537.36", "MacIntel", 0, "macOS", "mac"),
    "iPad": (MAC + SAFARI, "MacIntel", 5, None, "phone"),
    "iPhone": ("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Version/18.0 Mobile/15E148 Safari/604.1", "iPhone", 5, None, "phone"),
    "Android phone": (f"Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/{CHROME} Mobile Safari/537.36", "Linux armv81", 5, "Android", "phone"),
    "Android tablet": (f"Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/{CHROME} Safari/537.36", "Linux armv81", 5, "Android", "phone"),
    "Firefox on Linux": ("Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0", "Linux x86_64", 0, None, "linux"),
    "Chrome on Linux": (f"Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/{CHROME} Safari/537.36", "Linux x86_64", 0, "Linux:x86", "linux"),
    "Chrome on Linux on ARM": (f"Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/{CHROME} Safari/537.36", "Linux x86_64", 0, "Linux:arm", "linux-arm"),
    "Firefox on Linux on ARM": ("Mozilla/5.0 (X11; Linux aarch64; rv:140.0) Gecko/20100101 Firefox/140.0", "Linux aarch64", 0, None, "linux-arm"),
    "Chromebook": (f"Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/{CHROME} Safari/537.36", "Linux x86_64", 0, "Chrome OS", "other"),
}
DETECT = """async ([code, userAgent, platform, maxTouchPoints, data]) => {
  const [name, architecture] = (data || '').split(':');
  const userAgentData = data ? { platform: name, getHighEntropyValues: async () => ({ architecture }) } : undefined;
  const root = { dataset: {} };
  new Function('navigator', 'document', code)({ userAgent, platform, maxTouchPoints, userAgentData }, { documentElement: root });
  await new Promise((done) => setTimeout(done, 20));
  return root.dataset.system;
}"""
# Anything wider than the page, and text that does not fit its square, card or button.
MISFITS = """() => {
  const wrong = [];
  const width = document.documentElement.clientWidth;
  if (document.documentElement.scrollWidth > width) wrong.push('the page scrolls sideways');
  for (const e of document.querySelectorAll('.square, .card, .go, .caption, .systems a, .mini, .parts li, .peer p, .star, .pad button, .about dl div, .faq summary, h1, h2, h3')) {
    if (!e.offsetParent) continue;
    if (e.scrollHeight > e.clientHeight + 4 && e.matches('.square')) wrong.push('too high: ' + e.innerText.slice(0, 30));
    const r = e.getBoundingClientRect();
    if (e.scrollWidth > e.clientWidth + 2 || (e.matches('h1, h2, h3, .go') && (r.left < -1 || r.right > width + 1))) wrong.push('too wide: ' + e.innerText.slice(0, 30));
  }
  return wrong;
}"""

wrong: list[str] = []


def expect(good: bool, what: str) -> None:
    print("ok   " if good else "WRONG", what)
    if not good:
        wrong.append(what)


class Server(http.server.SimpleHTTPRequestHandler):
    """Serves the folder as Cloudflare does: with our rules for security, and with parts of files, which Safari needs for films."""

    rules = re.findall(r"^  ([\w-]+): (.+)$", (ROOT / "site/_headers").read_text().split("\n\n")[0], re.M)

    def end_headers(self):
        for name, value in self.rules:
            if name != "Strict-Transport-Security":
                self.send_header(name, value)
        super().end_headers()

    def log_message(self, *_):
        pass

    def send_head(self):
        part = re.fullmatch(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
        file = pathlib.Path(self.translate_path(self.path))
        if not part or not file.is_file():
            return super().send_head()
        data = file.read_bytes()
        start, end = int(part[1]), min(int(part[2] or len(data) - 1), len(data) - 1)
        self.send_response(206)
        self.send_header("Content-Type", self.guess_type(str(file)))
        self.send_header("Content-Range", f"bytes {start}-{end}/{len(data)}")
        self.send_header("Content-Length", str(end - start + 1))
        self.end_headers()
        return io.BytesIO(data[start : end + 1])

    def copyfile(self, source, outputfile):
        try:
            super().copyfile(source, outputfile)
        except ConnectionError:
            pass  # The browser has heard enough.


def main() -> None:
    args = argparse.ArgumentParser()
    args.add_argument("engine", nargs="?", default="chrome", choices=["chrome", "webkit", "firefox"])
    args.add_argument("--pictures", type=pathlib.Path)
    args.add_argument("--address")
    args = args.parse_args()
    address = args.address
    if not address:
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Server, directory=OUT))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        address = f"http://127.0.0.1:{server.server_port}"

    with sync_playwright() as p:
        browser = p.chromium.launch(channel="chrome") if args.engine == "chrome" else getattr(p, args.engine).launch()
        page = browser.new_page(viewport={"width": 1280, "height": 800})
        problems: list[str] = []
        page.on("console", lambda m: m.type in ("error", "warning") and problems.append(m.text))
        page.on("pageerror", lambda e: problems.append(str(e)))
        page.on("response", lambda r: r.status >= 400 and problems.append(f"{r.status} {r.url}"))

        code = (ROOT / "site/system.js").read_text()
        for name, (*browser_says, system) in BROWSERS.items():
            got = page.evaluate(DETECT, [code, *browser_says])
            expect(got == system, f"{name}: {got}")

        for path in ("/", "/cs/"):
            page.goto(address + path)
            facts = json.loads(page.locator('script[type="application/ld+json"]').text_content())["@graph"]
            one = {f"{name} is there once": page.locator(name).count() == 1 for name in ("h1", "title", "link[rel=canonical]", "meta[name=description]")}
            expect(len(facts) == 7 and all(one.values()), f"{path} tells search engines what it is")
            small, large = page.eval_on_selector("#premiere", "(e) => [e.getAttribute('src'), e.dataset.large]")
            lang = page.locator("html").get_attribute("lang")
            expect(f"/trailer-small-{lang}" in small and f"/trailer-{lang}" in large, f"{path} has the trailer in its language")
            expect(all(i.get_attribute("alt") is not None for i in page.locator("img").all()), "every picture has a description")
            page.evaluate("document.fonts.ready")
            misfits = []
            for width in (320, 360, 390, 640, 641, 768, 896, 1024, 1151, 1152, 1280, 1440, 1920, 2560):
                page.set_viewport_size({"width": width, "height": 800})
                misfits += [f"{width}: {m}" for m in page.evaluate(MISFITS)]
            expect(not misfits, f"{path} fits every width {misfits or ''}")
        for path, other in (("/", "/privacy/"), ("/cs/", "/cs/soukromi/")):
            page.set_viewport_size({"width": 1280, "height": 800})
            page.goto(address + path)
            page.locator(f'footer a[href="{other}"]').click()
            page.wait_for_url(address + other)
            expect(page.locator("h1").count() == 1 and page.locator("h2").count() >= 9 and page.locator("tbody tr").count() == 2, f"{other} says what happens with data")
            inside = {a.get_attribute("href").split("#")[0] for a in page.locator('a[href^="/"]').all()}
            expect(len(inside) >= 3 and all(page.request.get(address + a).ok for a in inside), f"its links work {sorted(inside)}")
            misfits = []
            for width in (320, 390, 640, 768, 769, 1024, 1440, 2560):
                page.set_viewport_size({"width": width, "height": 800})
                misfits += [f"{width}: {m}" for m in page.evaluate(MISFITS)]
            expect(not misfits, f"it fits every width {misfits or ''}")
            if args.pictures:
                args.pictures.mkdir(parents=True, exist_ok=True)
                for width in (390, 1440):
                    page.set_viewport_size({"width": width, "height": 900})
                    page.screenshot(path=args.pictures / f"{args.engine}-privacy{path.replace('/', '-')}{width}.png", full_page=True)
        page.set_viewport_size({"width": 1280, "height": 800})

        page.goto(address + "/")
        moving = "(e) => new Promise((done) => { const t = e.currentTime; setTimeout(() => done(e.currentTime !== t && !e.paused), 700); })"
        page.wait_for_timeout(1500)
        if page.locator("#pause.still").count():
            print("     (this device saves power, so the browser wants a click before it plays a film)")
            page.click("#pause")
        page.wait_for_selector("#hero.on", state="attached", timeout=8000)
        expect(page.eval_on_selector("#hero", moving), "the film at the top plays")
        page.click("#pause")
        expect(page.eval_on_selector("#hero", "(e) => e.paused"), "it can be stopped")
        film = page.eval_on_selector("#hero", "(e) => e.currentSrc")
        part = page.request.get(film, headers={"Range": "bytes=100-199"})
        expect(part.status == 206 and len(part.body()) == 100, "Safari can ask for a part of a film")
        page.locator("#premiere").scroll_into_view_if_needed()
        expect(page.eval_on_selector("#premiere", "(e) => e.paused && !e.controls && e.networkState !== 2"), "the trailer waits and loads nothing")
        page.click("#begin")
        page.wait_for_function("() => document.querySelector('#premiere').currentTime > 0.5", timeout=8000)
        expect(page.eval_on_selector("#premiere", "(e) => !e.muted && e.controls && Math.abs(e.duration - 82) < 0.1") and page.locator("#begin").is_hidden(), "the trailer plays with sound")
        page.eval_on_selector("#premiere", "(e) => { e.currentTime = 40; }")
        page.wait_for_function("() => { const e = document.querySelector('#premiere'); return !e.seeking && e.currentTime > 40.2; }", timeout=8000)
        expect(True, "somebody can jump in it")
        page.eval_on_selector("#premiere", "(e) => { e.currentTime = e.duration - 0.2; }")
        page.locator("#begin").wait_for(timeout=8000)
        expect(page.eval_on_selector("#premiere", "(e) => !e.controls && e.paused"), "it can be played again")
        page.locator("#theatre").scroll_into_view_if_needed()
        page.locator('input[name="hero"][value="queen"]').check(force=True)
        page.locator('input[name="victim"][value="bishop"]').check(force=True)
        page.wait_for_timeout(600)
        expect(page.inner_text("#caption") == "Queen takes bishop!", page.inner_text("#caption"))
        expect("queen-takes-bishop" in page.eval_on_selector("#scene", "(e) => e.currentSrc"), "the chosen capture is loaded")
        page.locator("#scene").scroll_into_view_if_needed()
        expect(page.eval_on_selector("#scene", moving), "and it plays")
        page.locator("#armies").scroll_into_view_if_needed()
        page.locator('input[name="army"][value="robots"]').check(force=True)
        page.wait_for_timeout(600)
        shown = "() => [...document.querySelectorAll('.parade figure')].filter((e) => getComputedStyle(e).visibility === 'visible' && e.querySelector('img').naturalWidth).map((e) => e.dataset.army)"
        expect(page.evaluate(shown) == ["robots"], "the chosen army is shown")
        page.locator(".reel").scroll_into_view_if_needed()
        page.locator(".act.on").wait_for(timeout=8000)
        running = "() => [...document.querySelectorAll('.act video')].map((v) => !v.paused)"
        expect(page.evaluate(running) == [True] + [False] * 5, "the cinema begins with its first film")
        page.locator(".act button").nth(5).click()
        page.locator(".act:nth-child(6).on").wait_for(timeout=8000)
        expect(page.evaluate(running) == [False] * 5 + [True], "a title starts its film, and never more than one runs")
        page.eval_on_selector(".act:nth-child(6) video", "(e) => { e.currentTime = e.duration - 0.2; }")
        page.locator(".act:not(:nth-child(6)).on").wait_for(timeout=8000)
        now = page.evaluate(running)
        seen = "(e) => { const r = e.getBoundingClientRect(); return r.bottom > 0 && r.top < innerHeight; }"
        expect(sum(now) == 1 and page.locator(".act").nth(now.index(True)).evaluate(seen), "the next film follows, one that can be seen")
        page.locator(".act.on button").click()
        page.wait_for_timeout(300)
        expect(page.evaluate(running) == [False] * 6, "a second click stops the cinema")
        page.focus("#level")
        for _ in range(7):
            page.keyboard.press("ArrowRight")
        expect(page.inner_text("#level-number") == "10" and page.inner_text("#level-name") == "Full strength", "the slider reaches the last level")
        page.click("#music")
        page.wait_for_timeout(1500)
        expect(page.inner_text("#music") == "Stop the music" and page.locator(".wave .past").count() > 0, "the music plays")
        page.click("#music")
        page.wait_for_timeout(200)
        expect(page.inner_text("#music") == "Play the music", "the music stops")

        page.locator("#link").scroll_into_view_if_needed()
        page.locator('.peer use[data-on="e4"]').nth(1).wait_for(state="attached", timeout=8000)
        expect(True, "a move travels to the other board")
        page.focus("#try-board")
        for name in ("Enter", "ArrowUp", "ArrowUp", "ArrowRight", "Enter"):
            page.keyboard.press(name)
        expect(page.inner_text("#try-text").startswith("Knight takes queen!"), "the queen can be taken with the keyboard")
        page.locator("#faq summary").nth(1).click()
        expect(page.locator("#faq details[open] p").is_visible(), "a question opens")
        stars = page.locator(".star")
        expect(stars.count() == 2 and all(a.get_attribute("href") == "https://github.com/hardwario/pawntale" for a in stars.all()), "the stars lead to GitHub")
        page.locator("#parts li").nth(3).hover()
        expect(page.locator(".layer.on").count() == 1 and page.locator(".parts li.on h3").inner_text().startswith("iroh"), "pointing at a part shows its layer")
        away = page.locator('a[href^="https://www.hardwario.com"]')
        expect(away.count() == 3 and all(a.get_attribute("target") == "_blank" for a in away.all()), "HARDWARIO opens in a new tab")

        for system in ("mac", "linux", "linux-arm", "windows"):
            page.evaluate("(s) => { document.documentElement.dataset.system = s; }", system)
            drawn = page.locator(".go:visible svg").evaluate_all("(all) => all.map((e) => [e.firstElementChild.getAttribute('href'), e.querySelector('use').getBBox().width > 15 && e.closest('.go').getClientRects()[0].height < 85])")
            expect(drawn == [["#save", True]], f"one button to download for {system} {drawn}")
        expect(all("04998511" in page.request.get(address + x).text() for x in ("/", "/cs/", "/privacy/", "/cs/soukromi/")), "every page says who we are, as the law asks (§ 435 of the Czech Civil Code)")
        asked = []
        page.route("https://github.com/**", lambda r: (asked.append(r.request.url), r.fulfill(headers={"content-disposition": "attachment; filename=game"}, body="game")))
        page.locator('.go[data-for="windows"]').click()
        page.wait_for_timeout(500)
        expect(any(u.endswith("Pawntale-Windows-Setup.exe") for u in asked), "one click downloads the installer")
        expect(page.locator('[data-step="windows"]').is_visible(), "the next step is shown")

        still = browser.new_context(reduced_motion="reduce").new_page()
        still.goto(address + "/cs/")
        still.wait_for_timeout(800)
        still.locator(".reel").scroll_into_view_if_needed()
        still.wait_for_timeout(500)
        expect(all(still.eval_on_selector_all("#hero, .act video", "(all) => all.map((e) => e.paused)")), "nothing moves for people who do not want it")
        plain = browser.new_context(java_script_enabled=False).new_page()
        plain.goto(address + "/")
        expect(plain.locator('.go[data-for="other"]').is_visible(), "the download can be reached without JavaScript")
        problems = [x for x in problems if "github.com" not in x and "ERR_FAILED" not in x]
        expect(not problems, f"no errors {problems or ''}")

        if args.pictures:
            args.pictures.mkdir(parents=True, exist_ok=True)
            for path, width, height in (("/", 1440, 900), ("/cs/", 1920, 1080), ("/", 820, 1180), ("/cs/", 390, 844)):
                page.set_viewport_size({"width": width, "height": height})
                page.goto(address + path)
                page.wait_for_timeout(900)
                total, y, n = page.evaluate("document.documentElement.scrollHeight"), 0, 0
                while True:
                    page.screenshot(path=args.pictures / f"{args.engine}-{width}-{n:02}.png")
                    if y >= total - height:
                        break
                    y, n = min(y + height * 9 // 10, total - height), n + 1
                    page.evaluate(f"scrollTo({{ top: {y}, behavior: 'instant' }})")
                    page.wait_for_timeout(1100)
        browser.close()
    print(f"{len(wrong)} wrong")
    raise SystemExit(bool(wrong))


if __name__ == "__main__":
    main()
