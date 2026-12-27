#!/usr/bin/env bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Builds the website, tests it, publishes it, tests the published page and tells the search engines that it has changed.
set -euo pipefail
cd "$(dirname "$0")"
# For https://www.indexnow.org (Bing and others, which some AI assistants use). Not a secret: the website shows it, which
# proves that the message comes from us. Google finds the page by itself, or with its Search Console.
key=0c8979bf7f2fe261a9d1006c773e24dc
pages="index.html cs/index.html privacy/index.html cs/soukromi/index.html"
if grep -n -e "\[date\]" -e "\[datum\]" privacy.*.md; then
    echo "The privacy notice needs the day from which it is valid"
    exit 1
fi
./build.py
printf %s "$key" >"../target/site/out/$key.txt"
./check.py
export WRANGLER_HIDE_BANNER=true WRANGLER_SEND_METRICS=false
# For some seconds, some places in the world have the new version and others the old one, so a page could ask for a file that
# is not there. That is why it takes two steps: first the old pages with the old and the new files, then the new pages.
site=https://pawntale.org both=../target/site/both
rm -rf $both
cp -R ../target/site/out $both
for page in $pages; do curl -fsS "$site/${page%index.html}" -o "$both/$page" || echo "$page is new"; done
for file in $(cd $both && cat $pages | grep -oE '/(files|films)/[A-Za-z0-9.-]+' | sort -u); do
    [ -f "$both$file" ] || curl -fsS "$site$file" -o "$both$file" || echo "the old page has no $file"
done
npx --yes wrangler deploy --assets $both
sleep 15
for page in $pages; do cp "../target/site/out/$page" "$both/$page"; done
npx --yes wrangler deploy --assets $both
sleep 15
./check.py --address $site
curl -sS -o /dev/null -w "The search engines answer %{http_code}\n" https://api.indexnow.org/indexnow -H "Content-Type: application/json; charset=utf-8" \
    -d "{\"host\":\"pawntale.org\",\"key\":\"$key\",\"urlList\":[\"https://pawntale.org/\",\"https://pawntale.org/cs/\",\"https://pawntale.org/privacy/\",\"https://pawntale.org/cs/soukromi/\"]}"
