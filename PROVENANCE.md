# hl-esp32p4 provenance

Audit date: 2026-12-01. Engineering record, not legal advice.

| Path | Licence | Origin |
|---|---|---|
| `main/main.c` | GPL-2.0-or-later | New. Bring-up and a self test written against `p4hal.h`. |
| `components/hl_psx_rust/` | GPL-2.0-or-later | New build glue. |
| `rust/p4hal-sys/` | MPL-2.0 | New. Declarations mirroring `p4-psx-hal/include/p4hal.h`. |
| `rust/p4-mmio/` | MPL-2.0 | New. Decodes the console's documented I/O map (nocash PSX-SPX) into HAL calls. |
| `rust/psoxide-p4/patches/` | GPL-2.0-or-later | New `target_arch = "riscv32"` branches added to PSoXide `psx-io` and `psx-gte`. |
| `sdkconfig.defaults`, `partitions.csv` | GPL-2.0-or-later | Adapted from the author's esp_mgs project for the same board. |
| `third_party/hl-psx` | GPL-2.0-or-later | Submodule, unmodified. |
| `LICENSE` | — | GPL-2.0 text, copied from hl-psx. |

External dependency `p4-psx-hal` (MPL-2.0) documents its own provenance; in
short, it contains **no PSY-Q-derived code**: the rasteriser is the author's
own psyz_p4 work (plus MPL-licensed PSY-Z platform code), and the GTE and SPU
were written anew from public hardware documentation instead of being moved
from PSY-Z's `libgte.c` / `psyz_spu.c`, which depend on unlicensed SDK headers
and decompiled library code.

`tools/check-source.sh` rejects console-SDK headers and identifiers in this
repository and runs both the HAL gate and hl-psx's `check-source-only.sh`.
