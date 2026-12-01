#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
#
# Provenance gate for hl-esp32p4:
#   * runs p4-psx-hal's own gate (no console-SDK / decompiled code in the HAL),
#   * rejects console-SDK headers, PSY-Z include/decomp paths and SDK-only
#     identifiers in this repository's own sources (main/, components/, rust/),
#   * runs hl-psx's source-only inventory check on the submodule.
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
hal=${P4HAL_PATH:-"$root/../p4-psx-hal"}
failed=0

bash "$hal/tools/check-provenance.sh" "$hal" || failed=1

include_re='#[[:space:]]*include[[:space:]]*[<"]([^">]*/)?(psyz/include|decomp/|libgpu\.h|libgte\.h|libspu\.h|libsnd\.h|libetc\.h|libcd\.h|libapi\.h|psyz\.h|libspu_private\.h)'
api_re='\b(POLY_FT4|POLY_GT4|DISPENV|DRAWENV|SVECTOR|RotTransPers|SpuInit|SsVabOpen|CdInit|_spu_RXX|INCLUDE_ASM)\b'
while IFS= read -r -d '' f; do
    if grep -nE "$include_re|$api_re" "$f" >/dev/null; then
        grep -nE "$include_re|$api_re" "$f" | sed "s|^|$f: |" >&2
        failed=1
    fi
done < <(find "$root/main" "$root/components" "$root/rust" -path "$root/rust/target" -prune -o \
           -type f \( -name '*.c' -o -name '*.h' -o -name '*.rs' -o -name '*.S' \) -print0)

if [[ -x "$root/third_party/hl-psx/scripts/check-source-only.sh" ]]; then
    # Upstream's own inventory: reported, but not fatal here, because the
    # submodule's state is upstream's to fix (this repo never edits it).
    if ! (cd "$root/third_party/hl-psx" && ./scripts/check-source-only.sh); then
        echo "warning: hl-psx submodule fails its own check-source-only.sh (upstream)" >&2
    fi
fi

if ((failed)); then
    echo "hl-esp32p4 source check FAILED" >&2
    exit 1
fi
echo "hl-esp32p4 source check OK"
