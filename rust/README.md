# Rust side of hl-esp32p4

| crate / dir | licence | role |
|---|---|---|
| `p4hal-sys` | MPL-2.0 | `extern "C"` declarations for `p4-psx-hal/include/p4hal.h` |
| `p4-mmio` | MPL-2.0 | Decodes PlayStation I/O addresses (GPU, SPU, DMA, timers, IRQ, SIO0 pads) into HAL calls |
| `psoxide-p4/patches` | GPL-2.0-or-later | Adds `target_arch = "riscv32"` branches to PSoXide `psx-io` (MMIO choke point) and `psx-gte` (COP2) |

How it fits together:

```
hl-psx game ──> PSoXide crates ──> psx_io::{read,write}_u{8,16,32} ──riscv32──> p4-mmio ──> p4hal_*
                               └─> psx_gte::{read,write}_{data,control}, cofun ──riscv32──> p4hal_gte_*
```

Still to do (see ../docs/DESIGN.md §5): `psx-rt` entry/IRQ/scratchpad,
`psx-io::cd` at command level (`p4hal_cd_read`, `p4hal_cd_xa_start`),
`psx-core` program switching and statically linked overlays, the 2 MiB RAM
budget gates. None of the Rust code has been compiled yet.
