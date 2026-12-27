#!/usr/bin/env bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Everything that must pass before a change is accepted.
set -euo pipefail
cd "$(dirname "$0")/.."
if ! cargo deny --version >/dev/null 2>&1; then
    echo "Please install the licence check first: cargo install cargo-deny --version 0.22.3 --locked"; exit 1
fi
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
# Some rules in deny.toml are for libraries that only the prototypes use so far.
cargo deny --locked check -A license-exception-not-encountered -A unused-wrapper
tools/licence-lines.sh
tools/sign-off.sh
