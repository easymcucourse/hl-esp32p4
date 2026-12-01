# SPDX-License-Identifier: GPL-2.0-or-later
#
# Builds the hl-psx game for the ESP32-P4 as a Rust static library and links
# it into the firmware.  See docs/DESIGN.md section 4 and rust/README.md.

idf_component_register(REQUIRES p4-psx-hal)

if(NOT CONFIG_HLP4_RUST_GAME)
    return()
endif()

set(HLP4_ROOT "${CMAKE_CURRENT_LIST_DIR}/../..")
set(HLP4_GAME_DIR "${HLP4_ROOT}/third_party/hl-psx/game")
set(HLP4_TARGET riscv32imafc-unknown-none-elf)
# game/.cargo/config.toml sets target-dir = "target" (relative to game/)
set(HLP4_LIB "${HLP4_GAME_DIR}/target/${HLP4_TARGET}/release/libhl_psx.a")

find_program(HLP4_CARGO_EXE ${CONFIG_HLP4_CARGO})
if(NOT HLP4_CARGO_EXE)
    message(FATAL_ERROR "CONFIG_HLP4_RUST_GAME=y but '${CONFIG_HLP4_CARGO}' was not found. "
                        "Install rustup (nightly + rust-src) or disable the option.")
endif()

# The game is a no_main bin crate; rustc's --crate-type override turns it into
# a static library exporting the patched psx-rt entry (hlp4_game_main).
# --target on the command line overrides the mipsel default in game/.cargo.
add_custom_command(
    OUTPUT "${HLP4_LIB}"
    COMMAND bash "${HLP4_ROOT}/tools/apply-psoxide-patches.sh"
    COMMAND ${CMAKE_COMMAND} -E env P4HAL_INCLUDE=${P4HAL_PATH}/include
            ${HLP4_CARGO_EXE} rustc --release --target ${HLP4_TARGET}
            -Zbuild-std=core,alloc -Zbuild-std-features=compiler-builtins-mem
            --bin hl-psx -- --crate-type=staticlib
    WORKING_DIRECTORY "${HLP4_GAME_DIR}"
    USES_TERMINAL
    COMMENT "cargo: building hl-psx for ${HLP4_TARGET}")
add_custom_target(hlp4_cargo ALL DEPENDS "${HLP4_LIB}")

add_prebuilt_library(hlp4_game "${HLP4_LIB}" PRIV_REQUIRES p4-psx-hal)
add_dependencies(hlp4_game hlp4_cargo)
target_link_libraries(${COMPONENT_LIB} INTERFACE hlp4_game)
