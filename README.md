# hl-esp32p4

Half-Life for the PlayStation ([hl-psx](https://github.com/easymcucourse/hl-psx),
Rust, PSoXide SDK) ported to the ESP32-P4 (WT9932P4-TINY: 7" MIPI-DSI panel,
SDMMC, I2S DAC, USB host), on top of the MPL-2.0 hardware layer
[`p4-psx-hal`](../p4-psx-hal).

Design, licensing boundaries and the phase plan: **[docs/DESIGN.md](docs/DESIGN.md)**.

> Source only, bring your own assets. Like hl-psx itself, this repository
> contains no Valve or Sony material; the disc image is built locally from
> your own Half-Life installation and must not be redistributed.

## Status

| Phase | State |
|---|---|
| P0: HAL split from psyz_p4, new GTE/SPU, provenance gate, ESP-IDF project, self-test firmware | done — builds; HAL host tests pass |
| P1: PSoXide riscv32 backends (`psx-io` MMIO bridge, `psx-gte`), SDK samples on the board | patches written and apply cleanly to PSoXide `270dabca`; **not compiled yet** (no Rust toolchain on the build machine) |
| P2: CD controller, `psx-rt` entry, overlays linked statically | not started |
| P3: performance (20 fps Hazard Course) | not started |

## Layout

```
main/                     app_main: HAL bring-up, disc detection, game or self test
components/hl_psx_rust/   CMake glue that builds the Rust game as a static library
rust/p4hal-sys/           FFI bindings to p4hal.h            (MPL-2.0)
rust/p4-mmio/             PSX register map -> p4hal calls    (MPL-2.0)
rust/psoxide-p4/patches/  riscv32 backends for PSoXide crates (GPL-2.0-or-later)
third_party/hl-psx/       git submodule
tools/                    apply-psoxide-patches.sh, check-source.sh
docs/DESIGN.md            design document
```

## Build the firmware (self-test mode)

Needs ESP-IDF 5.5.x and a sibling checkout of `p4-psx-hal`
(or `-DP4HAL_PATH=...`).

```powershell
idf.py set-target esp32p4
```

```powershell
idf.py build flash monitor
```

Without a disc image the firmware runs a hardware-layer self test: a GTE-
transformed Gouraud cube drawn through GP0 commands, double-buffered with
GP1(05h), plus an SPU tone.

## Build with the game (P1+, untested)

1. Install rustup with the nightly toolchain hl-psx pins, plus `rust-src`.
2. In `third_party/hl-psx`, run `cargo hl-build build --half-life "<your Half-Life>"`.
   This hydrates `.psoxide/` and produces `dist/hl-psx.cue` + `.bin`.
3. `bash tools/apply-psoxide-patches.sh`
4. Copy `dist/hl-psx.cue` and `dist/hl-psx.bin` to the SD card as `/HLPSX/`.
5. `idf.py menuconfig` → *hl-psx (Rust game)* → enable, then `idf.py build flash`.

## Provenance gate

```bash
bash tools/check-source.sh
```

Runs the HAL's gate, rejects console-SDK headers/identifiers in this
repository, and runs hl-psx's own `check-source-only.sh` on the submodule.

## Licence

GPL-2.0-or-later (see [LICENSE](LICENSE)), because the firmware links hl-psx
and PSoXide. `rust/p4hal-sys`, `rust/p4-mmio` and the external `p4-psx-hal`
are MPL-2.0 and are combined under MPL-2.0 §3.3. See
[PROVENANCE.md](PROVENANCE.md) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
