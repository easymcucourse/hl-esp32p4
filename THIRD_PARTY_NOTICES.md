# Third-party notices

## hl-psx

Half-Life for the PlayStation, Copyright (C) 2025-2026 Emanuele Bonura and
contributors, GPL-2.0-or-later. Included as the git submodule
`third_party/hl-psx`; its own `LICENSING.md`, `PROVENANCE.md` and
`THIRD_PARTY_NOTICES.md` (Valve SDK, Quake, PSoXide, Xash3D FWGS notes) apply.

Source: <https://github.com/easymcucourse/hl-psx> (upstream
<https://github.com/EBonura/hl-psx>).

## PSoXide

GPL-2.0-or-later. Fetched by hl-psx's builder at the revision pinned in
`third_party/hl-psx/components.lock.json`; not vendored here. The files in
`rust/psoxide-p4/patches/` modify PSoXide sources and are distributed under
the same licence.

Source: <https://github.com/EBonura/PSoXide>

## p4-psx-hal

ESP32-P4 hardware layer used by this port. MPL-2.0, combined with this
GPL-2.0-or-later work under MPL-2.0 section 3.3. Contains no PSY-Q headers,
no PSY-Q-derived code and no decompiled Sony library code; this is enforced by
`tools/check-provenance.sh` in that repository. `rust/p4hal-sys` and
`rust/p4-mmio` in this repository are MPL-2.0 on the same terms.

## Espressif

ESP-IDF and the `espressif/esp_lcd_ek79007` and `espressif/usb_host_hid`
components are Apache-2.0, fetched by the ESP-IDF component manager.

## Valve / Sony

Half-Life is a trademark of Valve Corporation. PlayStation is a trademark of
Sony Interactive Entertainment Inc. This is an unofficial project, not
affiliated with or endorsed by either. No Valve assets, Sony SDK components,
BIOS or system-area data are included.
