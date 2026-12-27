#!/bin/sh
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Starts well and quits as soon as it should think.
while read -r line; do
    case $line in
        uci) echo uciok ;;
        isready) echo readyok ;;
        go*) exit 1 ;;
    esac
done
