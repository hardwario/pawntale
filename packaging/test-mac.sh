#!/bin/bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Copies the app out of the disk image like a user would, then checks it and plays with it on both kinds of processor.
# Usage: packaging/test-mac.sh <dmg> <empty folder>
set -euo pipefail
project=$(cd "$(dirname "$0")/.." && pwd)
dmg=$1; mkdir -p "$2"; to=$(cd "$2" && pwd)
at=$(mktemp -d "$to/image.XXXX")
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$at" "$dmg"
ls "$at"; cp -R "$at/Pawntale.app" "$to/"; hdiutil detach -quiet "$at"; rmdir "$at"
app=$to/Pawntale.app; run=$app/Contents/MacOS/pawntale
lipo -info "$run"
codesign --verify --deep --strict "$app" && echo "signature is whole"
spctl --assess --type execute -vv "$app" 2>&1 | head -3 || true
cd / # nothing may be found just because we stand in the project folder
one() {
    arch "-$1" "$run" --check
    printf '#!/bin/sh\nexec arch -%s "%s" "$@"\n' "$1" "$run" >"$to/$1.sh"
    chmod +x "$to/$1.sh"
    PAWNTALE_BIN=$to/$1.sh PAWNTALE_PICTURES=$to/$1 "$project/tools/check-ui.sh" first-look dialogs finale
}
one arm64; one x86_64

# A double click, once to start the app and once while it runs.
mkdir -p "$to/click"; cp "$project/tests/files/opera.pgn" "$to/click/first.pgn"; cp "$project/tests/files/opera.pgn" "$to/click/druhá hra.pgn"
click() { # the second time, macOS notes that the app already runs
    open -g -a "$app" --env RUST_LOG=pawntale=info --env "PAWNTALE_DATA=$to/click" --stdout "$to/click/log.txt" --stderr "$to/click/errors.txt" "$to/click/$1"
}
opened() { grep -ac "opening .*\.pgn" "$to/click/errors.txt" || true; }
wait_for() { for _ in $(seq 60); do [ "$(opened)" = "$1" ] && return; sleep 0.5; done; }
click first.pgn; wait_for 1; click "druhá hra.pgn"; wait_for 2
pid=$(pgrep -f "$run$"); kill "$pid" # if there are two copies, this fails
[ "$(opened)" = 2 ] || { echo "a double click opened $(opened) of 2 files, see $to/click/errors.txt" >&2; exit 1; }
echo "opens files by a double click"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -u "$app"
