#!/bin/bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Installs the relay on a server with Debian, or brings it up to date.
# Usage: relay/setup.sh <login, such as root@relay.pawntale.org> <email address for the certificate>
set -euo pipefail
cd "$(dirname "$0")"
server=${1:?the login} contact=${2:?the email address for the certificate}

# The same version as the game uses, see Cargo.lock
version=1.7.0
file=iroh-relay-v$version-x86_64-unknown-linux-gnu.tar.gz
sum=15e01332b48af012904863495af7ba096ca5d44cc2972ec33228b86b298d2a0a

sed "s/CONTACT/$contact/" relay.toml | ssh "$server" 'cat > /etc/pawntale-relay.toml'
for unit in pawntale-relay.service pawntale-check.service pawntale-check.timer; do
    ssh "$server" "cat > /etc/systemd/system/$unit" < "$unit"
done
ssh "$server" 'install -D -m 644 /dev/stdin /etc/systemd/journald.conf.d/pawntale.conf' < journal.conf
ssh "$server" bash -s -- "$version" "$file" "$sum" <<'SERVER'
set -euo pipefail
new=$(mktemp -d)
trap 'rm -rf "$new"' EXIT
curl -sSfL -o "$new/$2" "https://github.com/n0-computer/iroh/releases/download/v$1/$2"
echo "$3  $new/$2" | sha256sum -c --quiet
tar -xzf "$new/$2" -C "$new" --no-same-owner
install -D -m 755 "$new/iroh-relay" /opt/pawntale-relay/iroh-relay
systemctl daemon-reload
systemctl restart systemd-journald
systemctl enable --quiet pawntale-relay
systemctl restart pawntale-relay
sleep 3
systemctl is-active pawntale-relay
if [ -f /etc/pawntale-check ]; then
    systemctl enable --quiet --now pawntale-check.timer
else
    echo "Nobody watches this server yet, see README.md"
fi
journalctl -u pawntale-relay -n 5 --no-pager -o cat
SERVER
