#!/usr/bin/env bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Uses the app like a person would, with the scripts from tests/. Pictures and logs go to target/ui.
#
#   tools/check-ui.sh                      everything that needs no internet and no Stockfish
#   tools/check-ui.sh dialogs pairs/nearby only these
#
# PAWNTALE_LANGUAGE=Czech runs it in Czech. PAWNTALE_ENGINE=<path> says where Stockfish is, for the scripts in
# tests/engine. PAWNTALE_BIN=<path> tests an installed copy, and PAWNTALE_PICTURES=<folder> is for the results.
# PAWNTALE_PATIENCE=6 waits six times longer than usual, for computers without a graphics card.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ -z "${PAWNTALE_BIN:-}" ]; then
    cargo build --locked -p pawntale-app
    PAWNTALE_BIN=$PWD/target/debug/pawntale
    export PAWNTALE_ASSETS=$PWD/assets
fi
export PAWNTALE_BIN PAWNTALE_ENGINE=${PAWNTALE_ENGINE:-/no/engine} RUST_LOG=${RUST_LOG:-error}
language=${PAWNTALE_LANGUAGE:-English}
out=${PAWNTALE_PICTURES:-$PWD/target/ui}/$language
jobs=${JOBS:-3}

# One script with data of its own. Prints a line when it is done.
run() {
    local name=$1 folder=$out/$1 start=$SECONDS code=0
    rm -rf "$folder"
    mkdir -p "$folder/data"
    # Everybody but the script for it has answered the first question.
    local asked=true
    [ "$name" != ui/first-start ] || asked=false
    echo "{\"language\":\"$language\",\"asked\":$asked}" >"$folder/data/settings.json"
    PAWNTALE_DATA=$folder/data "$PAWNTALE_BIN" --stage "tests/$name.txt" "$folder" >"$folder/log.txt" 2>&1 &
    local app=$!
    # A script that hangs must not stop the others.
    ( sleep "${LIMIT:-150}"; kill "$app" 2>/dev/null ) >/dev/null 2>&1 &
    local guard=$!
    disown "$guard"
    wait "$app" || code=$?
    kill "$guard" 2>/dev/null || true
    if [ "$code" = 0 ]; then
        echo "ok      $name ($((SECONDS - start)) s)"
    else
        echo "FAILED  $name, see $folder/log.txt and failed.png"
        [ "$code" != 143 ] || echo "        It was stopped after ${LIMIT:-150} seconds (LIMIT)."
        grep -a -E "FAILED|panicked" -A2 "$folder/log.txt" | cut -c1-600 || true
        return 1
    fi
}

names=("$@")
if [ ${#names[@]} = 0 ]; then
    for f in tests/ui/*.txt; do names+=("ui/$(basename "$f" .txt)"); done
    names+=(pairs/nearby)
fi

failed=0
running=()
finish() { for p in "${running[@]:-}"; do [ -z "$p" ] || wait "$p" || failed=1; done; running=(); }
for name in "${names[@]}"; do
    [[ $name == */* ]] || name=ui/$name
    if [[ $name == pairs/* ]]; then
        # Two copies that play with each other, and nobody else who could disturb them.
        finish
        # An invitation from the last time does not work any more.
        rm -f "$out/pairs/invitation.txt"
        for f in tests/"$name"-*.txt; do run "pairs/$(basename "$f" .txt)" & running+=($!); done
        finish
        continue
    fi
    [ ${#running[@]} -lt "$jobs" ] || finish
    run "$name" & running+=($!)
done
finish
[ "$failed" = 0 ] && echo "All UI tests passed. The pictures are in $out"
exit "$failed"
