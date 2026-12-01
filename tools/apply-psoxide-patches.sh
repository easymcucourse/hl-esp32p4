#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
#
# Apply the ESP32-P4 backend patches to the PSoXide sources that hl-psx
# hydrates into third_party/hl-psx/.psoxide (run `cargo hl-build` once first,
# or hydrate it with the hl-psx builder's --psoxide option).
#
# The patches target PSoXide revision 270dabca7b91 (hl-psx components.lock.json).
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
psoxide="$root/third_party/hl-psx/.psoxide"
patches="$root/rust/psoxide-p4/patches"

if [[ ! -d "$psoxide/sdk/crates" ]]; then
    echo "PSoXide sources not hydrated at $psoxide" >&2
    echo "run 'cargo hl-build build' in third_party/hl-psx first" >&2
    exit 1
fi

expected=$(sed -n 's/.*"revision": "\([0-9a-f]*\)".*/\1/p' \
    "$root/third_party/hl-psx/components.lock.json" | head -1)
if [[ "$expected" != 270dabca7b91* ]]; then
    echo "warning: hl-psx pins PSoXide $expected; patches were made for 270dabca7b91" >&2
fi

for p in "$patches"/*.patch; do
    if git -C "$psoxide" apply --reverse --check "$p" 2>/dev/null; then
        echo "already applied: $(basename "$p")"
    else
        git -C "$psoxide" apply --whitespace=nowarn "$p"
        echo "applied: $(basename "$p")"
    fi
done
