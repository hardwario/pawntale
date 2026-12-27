#!/bin/sh
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Knows only two settings and quits when it hears of any other, or of a value that it does not allow.
while read -r line; do
    case $line in
        uci) printf 'id name Strict\noption name MultiPV type spin default 1 min 1 max 4\noption name hash type spin default 1 min 1 max 8\nuciok\n' ;;
        isready) echo readyok ;;
        "setoption name MultiPV value 4" | "setoption name hash value 8") ;;
        setoption*) exit 1 ;;
        go*) echo "info string ready"; echo "bestmove e2e4 ponder e7e5" ;;
    esac
done
