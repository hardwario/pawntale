#!/bin/bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Builds packages into target/packages. Usage: packaging/build.sh mac | linux-arm | linux-intel | windows
# mac needs `cargo install cargo-packager --version 0.11.8 --locked`; the others only need Docker.
set -euo pipefail
cd "$(dirname "$0")/.."
packager=${CARGO_PACKAGER:-cargo-packager}
jobs=${JOBS:-8}
mkdir -p target/packages
python3 packaging/licences.py

inside() { # <target> <formats> <folder with .pc files> [commands before] [commands after]
    mkdir -p target/unsigned/windows
    docker image inspect pawntale-build:2 >/dev/null 2>&1 || docker build -t pawntale-build:2 - <packaging/Dockerfile
    # The project is read-only in there. Everything that is built lives in Docker volumes. The whole cargo folder is
    # shared, with its lock files, so that several builds can run at the same time. The packager's tools are not shared: it
    # gives the files for both processors the same name.
    docker run --rm -v "$PWD:/project:ro" -v "$PWD/target/packages:/out" -v "$PWD/target/unsigned/windows:/unsigned" -w /project \
        -v pawntale-cargo-home:/cargo-home -e CARGO_HOME=/cargo-home -v "pawntale-target-$1:/build" -v "pawntale-tools-$1:/root/.cache" \
        -e CARGO_TARGET_DIR=/build -e PKG_CONFIG_ALLOW_CROSS=1 -e "PKG_CONFIG_LIBDIR=/usr/lib/$3/pkgconfig:/usr/share/pkgconfig" \
        -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
        pawntale-build:2 sh -euc "
            cargo build --locked -p pawntale-app --profile dist --target $1 -j $jobs
            ${4:-}
            rm -rf /build/packages
            cd crates/pawntale-app # it searches everything below for its settings
            cargo packager -p pawntale-app --profile dist --target $1 --formats $2 --out-dir /build/packages
            ${5:-}
            find /build/packages -maxdepth 1 -type f -exec cp {} /out/ \;"
}

# Two tools that the packager would download itself, corrected before it uses them:
# - AppRun starts the app inside an AppImage. The packager saves it so that only its owner may run it.
# - Apple's emulator refuses Intel programs with the AppImage mark in their header. Not needed on an Intel computer.
appimage_tools() { # <processor>
    cat <<END
        tools=/root/.cache/.cargo-packager/AppImage; mkdir -p \$tools; from=https://github.com
        [ -f \$tools/AppRun-$1 ] || curl -sSfL -o \$tools/AppRun-$1 \$from/tauri-apps/binary-releases/releases/download/apprun-old/AppRun-$1
        plugin=\$tools/linuxdeploy-plugin-appimage.AppImage
        [ -f \$plugin ] || curl -sSfL -o \$plugin \$from/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/continuous/linuxdeploy-plugin-appimage-$1.AppImage
        dd if=/dev/zero bs=1 count=3 seek=8 conv=notrunc of=\$plugin status=none
        chmod 755 \$tools/AppRun-$1 \$plugin
END
}

# The menu of Linux Mint looks for the icon before the system knows its name, and then shows a gear until the next login. So
# the .deb package names the file. The AppImage cannot do that, and both are made from the same linux.desktop.
icon_file_in_deb() {
    cat <<'END'
        for deb in /build/packages/*.deb; do
            rm -rf /tmp/deb; dpkg-deb -R "$deb" /tmp/deb
            sed -i 's|^Icon=\(.*\)|Icon=/usr/share/icons/hicolor/256x256/apps/\1.png|' /tmp/deb/usr/share/applications/pawntale.desktop
            (cd /tmp/deb && find usr -type f -exec md5sum {} + >DEBIAN/md5sums)
            dpkg-deb --root-owner-group -Zgzip -b /tmp/deb "$deb"
        done
END
}

case "${1:?which system?}" in
    mac)
        packaging/engine.sh mac
        engine=target/engine/pawntale-stockfish-universal-apple-darwin
        mv "$engine" target/engine/official-mac
        python3 packaging/mac_engine.py sign target/engine/official-mac "$engine" "${SIGN_AS:--}"
        export MACOSX_DEPLOYMENT_TARGET=11.0 CI=true # CI=true: do not open Finder windows
        cargo build --locked -p pawntale-app --profile dist --target aarch64-apple-darwin --target x86_64-apple-darwin -j "$jobs"
        universal=target/universal-apple-darwin/dist
        mkdir -p $universal
        lipo -create -output $universal/pawntale target/{aarch64,x86_64}-apple-darwin/dist/pawntale
        out=$PWD/$universal/packages
        # It searches everything below for its settings, so it starts in a small folder.
        (cd crates/pawntale-app && "$packager" packager -p pawntale-app --profile dist --target universal-apple-darwin --formats app,dmg --out-dir "$out")
        # The packager signs everything once more, so look at the result.
        python3 packaging/mac_engine.py check target/engine/official-mac "$universal/packages/Pawntale.app/Contents/MacOS/pawntale-stockfish"
        cp $universal/packages/*.dmg target/packages/
        # For packaging/sign-mac.sh. A zip file made by ditto keeps everything that belongs to an app.
        mkdir -p target/unsigned/mac
        ditto -c -k --keepParent $universal/packages/Pawntale.app target/unsigned/mac/Pawntale.zip
        cp target/engine/official-mac target/unsigned/mac/ ;;
    linux-arm)
        packaging/engine.sh linux
        inside aarch64-unknown-linux-gnu deb,appimage aarch64-linux-gnu "$(appimage_tools aarch64)" "$(icon_file_in_deb)" ;;
    linux-intel)
        packaging/engine.sh linux
        inside x86_64-unknown-linux-gnu deb,appimage x86_64-linux-gnu "$(appimage_tools x86_64)" "$(icon_file_in_deb)" ;;
    windows)
        packaging/engine.sh windows
        rm -rf target/unsigned/windows; mkdir -p target/unsigned/windows
        # Takes the installer apart, so that its programs can be signed, and puts it together again to prove that this works.
        inside x86_64-pc-windows-gnu nsis none "" "
            python3 /project/packaging/windows_parts.py /build/packages/.cargo-packager/nsis/x64/installer.nsi /tmp/parts
            cd /tmp/parts
            makensis -V2 '-DUNINSTALLERSIGNCOMMAND=cp %1 uninstall.exe' installer.nsi
            makensis -V2 '-DUNINSTALLERSIGNCOMMAND=cp uninstall.exe %1' installer.nsi
            mv nsis-output.exe /build/packages/*-setup.exe
            rm uninstall.exe
            cp -r /tmp/parts/. /unsigned/" ;;
    *) echo "unknown system: $1" >&2; exit 1 ;;
esac
# Names without a version, so that a link to the newest release never changes.
for f in target/packages/*_*; do
    case "$f" in
        *_universal.dmg) name=macOS.dmg ;;
        *-setup.exe) name=Windows-Setup.exe ;;
        *.deb | *.AppImage) name=${f#*_} name=Linux-${name#*_} ;; # after the version: amd64.deb, x86_64.AppImage and so on
        *) continue ;;
    esac
    mv -f "$f" "target/packages/Pawntale-$name"
done
ls -l target/packages
