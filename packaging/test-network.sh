#!/bin/bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Two computers without internet find each other and play: tests/pairs/nearby between two containers.
#   cable   a network that leads nowhere, like a cable between two laptops
#   vpn     the same, while all other traffic goes into a VPN
# Usage: packaging/test-network.sh <deb package for this processor> <folder for pictures>
set -euo pipefail
[ -f "$1" ] || { echo "there is no package $1" >&2; exit 1; }
project=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$2"; out=$(cd "$2" && pwd)
work=$(mktemp -d)
clean() { docker network rm pawntale-cable pawntale-vpn; docker image rm pawntale-network; rm -rf "$work"; }
trap 'clean >/dev/null 2>&1' EXIT
cp "$1" "$work/pawntale.deb"
cat >"$work/Dockerfile" <<'END'
FROM debian:13
COPY pawntale.deb /pawntale.deb
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends /pawntale.deb xvfb xauth iproute2 >/dev/null && useradd -m -u 1000 player
END
docker build -q -t pawntale-network "$work" >/dev/null

play() { # <cable|vpn> <ema|jonas> <number of the computer>
    local to=$out/$1-$2 code=0
    mkdir -p "$to"; chmod 777 "$to"
    docker run --rm --cap-add NET_ADMIN --network "pawntale-$1" -v "$project/tests:/tests:ro" -v "$to:/pictures" -e RUST_LOG=error pawntale-network sh -euc "
        ip route del default
        if [ $1 = vpn ]; then ip link add vpn0 type dummy; ip addr add 10.99.0.$3/24 dev vpn0; ip link set vpn0 up; ip route add default dev vpn0; fi
        mkdir /tmp/data; echo '{\"language\":\"English\",\"asked\":true}' >/tmp/data/settings.json; chown -R player /tmp/data
        setpriv --reuid=1000 --regid=1000 --clear-groups env HOME=/home/player PAWNTALE_DATA=/tmp/data \
            xvfb-run -a -s '-screen 0 1280x800x24' timeout ${LIMIT:-300} pawntale --stage /tests/pairs/nearby-$2.txt /pictures >/pictures/log.txt 2>&1" || code=$?
    if [ $code = 0 ]; then echo "ok      $1, $2"; else echo "FAILED  $1, $2, see $to/log.txt"; fi
    return $code
}
failed=0 running=()
for kind in cable vpn; do
    docker network create "pawntale-$kind" >/dev/null
    play $kind ema 1 & running+=($!)
    play $kind jonas 2 & running+=($!)
done
for p in "${running[@]}"; do wait "$p" || failed=1; done
exit $failed
