# SPDX-License-Identifier: GPL-2.0-or-later
idf_component_register(
    SRCS "main.c"
    INCLUDE_DIRS "."
    REQUIRES p4-psx-hal hl_psx_rust
    PRIV_REQUIRES esp_system esp_psram esp_hw_support
)
