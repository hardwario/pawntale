#!/bin/sh
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Starts well and says nothing any more as soon as it should think.
while read -r line; do
    case $line in
        uci) echo uciok ;;
        isready) echo readyok ;;
        go*) exec sleep 30 ;;
    esac
done
