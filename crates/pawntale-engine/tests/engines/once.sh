#!/bin/sh
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Answers once and quits.
while read -r line; do
    case $line in
        uci) echo uciok ;;
        isready) echo readyok ;;
        go*) echo "bestmove e2e4"; sleep 0.1; exit 1 ;;
    esac
done
