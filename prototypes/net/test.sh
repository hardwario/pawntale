#!/bin/bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Runs all network scenarios in parallel. Needs an internet connection for "inet" and "relay".
cd "$(dirname "$0")" && cargo build -q || exit 1
O=$(mktemp -d); B=target/debug/net
run(){ log=$1; shift; perl -e 'alarm 50; exec @ARGV' "$B" "$@" --auto >"$O/$log" 2>&1 </dev/null; echo "exit $?" >>"$O/$log"; }
cargo test -q >"$O/unit" 2>&1 &
run lan_a nearby --name Ema &
(sleep 1; run lan_b nearby --name Jonas --invite Ema) &
run cheat_a nearby --name Klára &
(sleep 1; run cheat_b nearby --name Cheater --invite Klára --cheat) &
online(){ n=$1; shift; run "${n}_a" host --name "Host" "$@" &
  for _ in $(seq 60); do T=$(sed -n 's/^INVITATION //p' "$O/${n}_a" 2>/dev/null); [ -n "$T" ] && break; sleep .5; done
  run "${n}_b" join "$T" --name "Guest" "$@"; wait; }
online inet &
online relay --relay-only &
wait
bad=0; want(){ if grep -q "$2" "$O/$1"; then echo "ok    $1: $2"; else echo "FAIL  $1: $2"; bad=1; fi; }
want unit "test result: ok"
for f in lan_a lan_b inet_a inet_b relay_a relay_b; do want $f "checkmate true"; want $f "exit 0"; done
want lan_b 'found "Ema"'; want lan_a "Jonas: Hodně štěstí!"
want cheat_a "REFUSED: illegal move a1a8"
grep -hE "found|online after|connected after|playing|slowest|moves in|wrong" "$O"/{lan_b,inet_a,inet_b,relay_a,relay_b}
grep -hq "time looks wrong" "$O"/* && { echo "FAIL  a time claim was doubted"; bad=1; }
echo "logs: $O"; exit $bad
