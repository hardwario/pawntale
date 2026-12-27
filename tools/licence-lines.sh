#!/usr/bin/env bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Checks that every source file says under which licence it is.
set -euo pipefail
cd "$(dirname "$0")/.."
missing=$(git ls-files '*.rs' '*.py' '*.sh' '*.ps1' '*.nsh' '*.js' '*.css' '*.yml' | xargs grep -L "SPDX-License-Identifier: GPL-3.0-or-later" || true)
if [ -n "$missing" ]; then printf 'No licence line (see CONTRIBUTING.md):\n%s\n' "$missing"; exit 1; fi
echo "Licence lines: OK"
