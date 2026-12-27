#!/bin/bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Signs the Mac app, lets Apple check it (notarization) and packs it into a disk image. Without this, macOS refuses to open
# a downloaded app.
# Usage: packaging/sign-mac.sh <folder with Pawntale.zip and official-mac> <folder for the disk image>
#   APPLE_CERTIFICATE           the "Developer ID Application" certificate with its key (.p12) in base64
#   APPLE_CERTIFICATE_PASSWORD  its password
#   APPLE_API_KEY_P8            the content of the key for App Store Connect (.p8)
#   APPLE_API_KEY, APPLE_API_ISSUER   the names of that key. They are not secret
set -euo pipefail
cd "$(dirname "$0")/.."
from=$(cd "$1" && pwd); mkdir -p "$2"; to=$(cd "$2" && pwd)
umask 077
work=$(mktemp -d); keychain=$work/signing.keychain-db
keychains=()
while read -r line; do keychains+=("$(sed 's/^ *"//; s/"$//' <<<"$line")"); done < <(security list-keychains -d user)
finish() {
    security list-keychains -d user -s "${keychains[@]}"
    security delete-keychain "$keychain" 2>/dev/null || true
    rm -rf "$work"
}
trap finish EXIT

# The certificate gets a keychain of its own that lasts as long as this script.
password=$(openssl rand -hex 24)
printf '%s' "$APPLE_CERTIFICATE" | base64 --decode >"$work/certificate.p12"
security create-keychain -p "$password" "$keychain"
security set-keychain-settings -lut 21600 "$keychain"
security unlock-keychain -p "$password" "$keychain"
security import "$work/certificate.p12" -k "$keychain" -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign >/dev/null
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$keychain" >/dev/null
security list-keychains -d user -s "$keychain" "${keychains[@]}"
rm "$work/certificate.p12"
printf '%s\n' "$APPLE_API_KEY_P8" >"$work/AuthKey.p8"
unset APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_API_KEY_P8 password
identity=$(security find-identity -v -p codesigning "$keychain" | grep -o '"Developer ID Application: [^"]*"' | head -n 1 | tr -d '"')
[ -n "$identity" ] || { echo "there is no Developer ID Application certificate" >&2; exit 1; }
echo "Signing as $identity"

apple=(--key "$work/AuthKey.p8" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER")
# Waits for Apple. Anything but "Accepted" shows Apple's reasons and fails.
notarize() {
    local result id status
    result=$(xcrun notarytool submit "$1" "${apple[@]}" --wait --timeout 30m --output-format json)
    id=$(plutil -extract id raw - <<<"$result"); status=$(plutil -extract status raw - <<<"$result")
    echo "$(basename "$1"): $status ($id)"
    [ "$status" = Accepted ] || { xcrun notarytool log "$id" "${apple[@]}"; exit 1; }
}

umask 022 # From here on, everybody may read the files.
mkdir "$work/image"; app=$work/image/Pawntale.app
ditto -x -k "$from/Pawntale.zip" "$work/image"
engine=$app/Contents/MacOS/pawntale-stockfish
chmod 755 "$from/official-mac" # GitHub's artifacts forget who may run a file.
# What is inside comes first. Stockfish is not ours, but Apple accepts no program in an app without our signature.
python3 packaging/mac_engine.py sign "$from/official-mac" "$engine" "$identity"
codesign --force --options runtime --timestamp --sign "$identity" "$app"
codesign --verify --strict --deep --verbose=2 "$app"
python3 packaging/mac_engine.py check "$from/official-mac" "$engine"
ditto -c -k --keepParent "$app" "$work/app.zip"
notarize "$work/app.zip"
xcrun stapler staple -q "$app" # Now the app opens without an internet connection too.

image=$to/Pawntale-macOS.dmg
ln -s /Applications "$work/image/Applications"
[ -x "$engine" ]
hdiutil create -quiet -volname Pawntale -srcfolder "$work/image" -fs HFS+ -format UDZO -ov "$image"
codesign --force --timestamp --sign "$identity" "$image"
notarize "$image"
xcrun stapler staple -q "$image"

xcrun stapler validate "$app"; xcrun stapler validate "$image"
spctl --assess --type execute --verbose=2 "$app"
spctl --assess --type open --context context:primary-signature --verbose=2 "$image"
