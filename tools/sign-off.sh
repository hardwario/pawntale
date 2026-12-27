#!/usr/bin/env bash
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Checks that the author of every commit has signed it off (see CONTRIBUTING.md).
#   tools/sign-off.sh                all commits
#   tools/sign-off.sh main..HEAD     only these
set -euo pipefail
range=${1:-HEAD}
if ! git rev-parse -q --verify HEAD >/dev/null; then echo "Sign-off: no commits yet"; exit; fi

commits=$(git rev-list --no-merges "$range")
missing=0
for commit in $commits; do
    author=$(git show -s --format='%an <%ae>' "$commit")
    signed=$(git show -s --format='%(trailers:key=Signed-off-by,valueonly)' "$commit")
    if ! grep -Fxq -- "$author" <<<"$signed"; then
        git show -s --format="Not signed off by $author: %h %s" "$commit"
        missing=1
    fi
done
if [ $missing = 1 ]; then echo "Sign a commit with: git commit --amend --signoff"; exit 1; fi
echo "Sign-off: OK"
