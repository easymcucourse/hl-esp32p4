# SPDX-License-Identifier: GPL-2.0-or-later
# Half-Life (hl-psx) on ESP32-P4 / WT9932P4-TINY via p4-psx-hal.
cmake_minimum_required(VERSION 3.16)

# p4-psx-hal (MPL-2.0) lives in its own repository; default to a sibling
# checkout, override with -DP4HAL_PATH=... or the P4HAL_PATH environment variable.
if(NOT DEFINED P4HAL_PATH)
    if(DEFINED ENV{P4HAL_PATH})
        set(P4HAL_PATH "$ENV{P4HAL_PATH}")
    else()
        set(P4HAL_PATH "${CMAKE_CURRENT_LIST_DIR}/../p4-psx-hal")
    endif()
endif()
if(NOT EXISTS "${P4HAL_PATH}/include/p4hal.h")
    message(FATAL_ERROR "p4-psx-hal not found at ${P4HAL_PATH} (set P4HAL_PATH)")
endif()
set(EXTRA_COMPONENT_DIRS "${P4HAL_PATH}")

include($ENV{IDF_PATH}/tools/cmake/project.cmake)
project(hl_esp32p4)
