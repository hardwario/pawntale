#!/bin/bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Installs a package in a clean Linux container, runs the self-check and plays with it, without a graphics card.
# PICTURE_SECONDS limits the time for each script (600), 0 leaves them out. SCRIPTS chooses them. An Intel package is slow on an Apple processor.
# Usage: packaging/test-linux.sh <image> <package file> <folder for pictures> [platform]
set -euo pipefail
[ -f "$2" ] || { echo "there is no package $2" >&2; exit 1; } # Docker would create a folder instead
project=$(cd "$(dirname "$0")/.." && pwd)
image=$1 file=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
mkdir -p "$3"; out=$(cd "$3" && pwd)
docker run --rm ${4:+--platform "$4"} -v "$file:/package/$(basename "$file"):ro" -v "$out:/pictures" -v "$project/tests:/project/tests:ro" -v "$project/tools:/project/tools:ro" -e "SCRIPTS=${SCRIPTS:-}" -e APPIMAGE_EXTRACT_AND_RUN=1 -e NO_CLEANUP=1 -e "PICTURE_SECONDS=${PICTURE_SECONDS:-600}" "$image" sh -euc '
    export DEBIAN_FRONTEND=noninteractive
    . /etc/os-release
    set -- /package/*
    # A normal user without any rights, like at home.
    mkdir -p /home/player /tmp/run; chown 1000:1000 /home/player /tmp/run /pictures; chmod 700 /tmp/run
    player() { setpriv --reuid=1000 --regid=1000 --clear-groups env HOME=/home/player XDG_RUNTIME_DIR=/tmp/run "$@"; }
    case $1 in
    *.deb)
        apt-get update -qq
        apt-get install -y -qq --no-install-recommends /package/*.deb >/tmp/install.log 2>&1 || { tail -20 /tmp/install.log; exit 1; }
        app=pawntale
        [ -s /usr/lib/pawntale/licenses/LIBRARIES.txt ] && echo "the licences are there"
        echo "$PRETTY_NAME: installed $(dpkg-query -W -f "\${Package} \${Version}, \${Installed-Size} kB" pawntale)"
        player pawntale --check
        apt-get install -y -qq --no-install-recommends xvfb xauth shared-mime-info desktop-file-utils libglib2.0-bin >/dev/null 2>&1
        desktop-file-validate /usr/share/applications/pawntale.desktop
        [ -s "$(sed -n "s/^Icon=//p" /usr/share/applications/pawntale.desktop)" ] && echo "the menu finds the icon"
        echo "{}" >/tmp/a.pawntale; gio info -a standard::content-type /tmp/a.pawntale | tail -1
        update-desktop-database; gio mime application/x-pawntale | grep -q "Default.*pawntale.desktop" && echo "opens files by a double click" ;;
    *)
        cp /package/*.AppImage /tmp/app; chmod 755 /tmp/app; app=/tmp/app
        echo "$PRETTY_NAME: running the AppImage"
        # Apple'"'"'s emulator refuses files with the AppImage mark. Remove it from this copy only.
        $app --appimage-version >/dev/null 2>&1 || { echo "without its mark, because it does not start here with it"; dd if=/dev/zero bs=1 count=3 seek=8 conv=notrunc of=$app status=none; }
        if command -v dnf >/dev/null; then dnf install -y -q xorg-x11-server-Xvfb xorg-x11-xauth mesa-vulkan-drivers vulkan-loader libxkbcommon-x11 libXcursor libXi libXrandr alsa-lib >/dev/null 2>&1; fi
        player $app --check ;;
    esac
    [ "$PICTURE_SECONDS" != 0 ] || exit 0
    player env PAWNTALE_BIN=$(command -v $app) PAWNTALE_PICTURES=/pictures LIMIT=$PICTURE_SECONDS JOBS=1 xvfb-run -a -s "-screen 0 1280x800x24" bash /project/tools/check-ui.sh ${SCRIPTS:-first-look dialogs finale} && code=0 || code=$?
    case $1 in *.deb) apt-get remove -y -qq pawntale >/dev/null 2>&1; [ ! -e /usr/lib/pawntale ] && [ ! -e /usr/bin/pawntale-stockfish ] && echo "removed without leftovers" ;; esac
    exit $code'
