#!/bin/sh
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Fetches the official Stockfish programs, checks them, and lays them out for the packager.
# Stockfish is GPL-3.0: every package also gets its licence and the source code of exactly this version.
set -eu
cd "$(dirname "$0")/.."
version=sf_19
out=target/engine
mkdir -p "$out/download" "$out/stockfish"

get() { # <file> <sha256> <name of the program inside> <target> [ending]
    file="$out/download/$1"
    [ -f "$file" ] || { curl -sSfL -o "$file.part" "https://github.com/official-stockfish/Stockfish/releases/download/$version/$1"; mv "$file.part" "$file"; }
    echo "$2  $file" | shasum -a 256 -c - >/dev/null || { echo "$file is not the published file" >&2; exit 1; }
    case "$1" in
        *.zip) unzip -p "$file" "stockfish/$3" ;;
        *) tar -xOzf "$file" "stockfish/$3" ;;
    esac >"$out/pawntale-stockfish-$4${5:-}"
    chmod 755 "$out/pawntale-stockfish-$4${5:-}"
}
case "${1:-all}" in mac | all)
    get stockfish-macos-universal.tar.gz a1f0e3bcc5a6927a11fe6fc8e54a779754645f3c2bae2cf13420fd1957adaa77 stockfish-macos-universal universal-apple-darwin ;;
esac
case "${1:-all}" in linux | all)
    get stockfish-linux-x86-64-universal.tar.gz 9defc0d4e55d49c65a6d042f3e571a39fcea499ade6dbe741b53b8c65e03611f stockfish-linux-x86-64-universal x86_64-unknown-linux-gnu
    get stockfish-linux-arm64-universal.tar.gz fe26cfd1d9db4c8af3d21e24d9ff34cacb31c1f940085a7583da11796f2bac01 stockfish-linux-arm64-universal aarch64-unknown-linux-gnu ;;
esac
case "${1:-all}" in windows | all)
    get stockfish-windows-x86-64-universal.zip 3c8bf1f9ea66a09350a40df4f632288285ac206d99f33ab5842c408fc30b48a7 stockfish-windows-x86-64-universal.exe x86_64-pc-windows-gnu .exe ;;
esac
# The archives for all systems carry the same source code. Any one of them will do.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for any in "$out"/download/stockfish-*[pz]; do break; done # not one that is still being downloaded
case "$any" in *.zip) unzip -q "$any" -d "$work" ;; *) tar -xzf "$any" -C "$work" ;; esac
rm -rf "$work"/stockfish/wiki "$work"/stockfish/stockfish-*-universal*
cp "$work/stockfish/Copying.txt" "$work/stockfish/AUTHORS" "$out/stockfish/"
# Written under another name first, because builds for several systems may run at the same time.
tar -cJf "$work/source.tar.xz" -C "$work" stockfish
mv "$work/source.tar.xz" "$out/stockfish/stockfish-$version-source.tar.xz"
