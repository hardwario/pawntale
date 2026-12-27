#!/bin/bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Unpacks the Windows installer and runs the self-check from the unpacked files under Wine. This finds missing files,
# missing libraries and wrong paths. Three things need a real Windows:
# - Installing and removing: the installer is a 32-bit program, which cannot run in this container on a Mac.
# - Stockfish: on a Mac with an Apple processor the check ends with "rosetta error". Stockfish 19 for Windows crashes
#   Apple's emulator, also when it is started alone.
# - Graphics: Wine only imitates DirectX 12, and its virtual screen lacks details that the window library insists on.
# Usage: packaging/test-windows.sh <setup.exe>
set -euo pipefail
[ -f "$1" ] || { echo "there is no package $1" >&2; exit 1; } # Docker would create a folder instead
file=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
docker image inspect pawntale-wine:1 >/dev/null 2>&1 || docker build --platform linux/amd64 -t pawntale-wine:1 - <"$(dirname "$0")/Dockerfile.wine"
docker run --rm --init --platform linux/amd64 -v "$file:/setup.exe:ro" pawntale-wine:1 xvfb-run -a -s "-screen 0 1280x800x24" sh -euc '
    wineboot -i >/dev/null 2>&1; wineserver -w
    app=$WINEPREFIX/drive_c/Pawntale
    7z x -y -o"$app" /setup.exe >/dev/null
    cd "$app"; du -sh . | cut -f1; find . -type f | sort; cd /
    # Wine loses the exit code when the emulator crashes, so ask for it inside.
    printf "@\"C:\\\\Pawntale\\\\pawntale.exe\" --check\r\n@echo The check ended with %%errorlevel%%.\r\n" >"$WINEPREFIX/drive_c/check.bat"
    timeout 200 wine cmd /c "C:\\check.bat" 2>&1 | tee /tmp/log
    grep -q "ended with 0\." /tmp/log'
