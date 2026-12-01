// SPDX-License-Identifier: MPL-2.0
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
//! Raw bindings to `p4-psx-hal` (`include/p4hal.h`).
//!
//! Hand-written to mirror the C header one to one; keep the two in sync.
//! Everything is `unsafe extern "C"`; safe wrappers belong in the crates
//! that consume these (e.g. `p4-mmio`).

#![no_std]
#![allow(non_camel_case_types)]

use core::ffi::{c_char, c_int, c_uint, c_void};

pub const P4HAL_VRAM_W: u32 = 1024;
pub const P4HAL_VRAM_H: u32 = 512;
pub const P4HAL_SPU_RAM_BYTES: u32 = 512 * 1024;
pub const P4HAL_SPU_RATE_HZ: u32 = 44_100;
pub const P4HAL_MC_FRAMES: u32 = 1024;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct p4hal_display_window_t {
    pub x: c_int,
    pub y: c_int,
    pub w: c_int,
    pub h: c_int,
    pub enabled: bool,
    pub rgb24: bool,
    pub pal: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct p4hal_pad_t {
    pub buttons: u16,
    pub rx: u8,
    pub ry: u8,
    pub lx: u8,
    pub ly: u8,
    pub connected: bool,
    pub analog: bool,
}

pub type p4hal_vblank_cb_t = Option<unsafe extern "C" fn(user: *mut c_void)>;
pub type p4hal_spu_irq_cb_t = Option<unsafe extern "C" fn(user: *mut c_void)>;

unsafe extern "C" {
    // system
    pub fn p4hal_time_us() -> u64;
    pub fn p4hal_vblank_count() -> u32;
    pub fn p4hal_vsync_wait();
    pub fn p4hal_set_vblank_callback(cb: p4hal_vblank_cb_t, user: *mut c_void);

    // GPU
    pub fn p4hal_gpu_gp0(word: u32);
    pub fn p4hal_gpu_gp0_block(words: *const u32, n: usize);
    pub fn p4hal_gpu_gp1(word: u32);
    pub fn p4hal_gpu_read() -> u32;
    pub fn p4hal_gpu_status() -> u32;
    pub fn p4hal_gpu_dma_chain(head24: u32, base: usize);
    pub fn p4hal_gpu_dma_block(words: *const u32, n: usize);
    pub fn p4hal_gpu_flush();
    pub fn p4hal_gpu_vram() -> *mut u16;
    pub fn p4hal_gpu_display_window(out: *mut p4hal_display_window_t);
    pub fn p4hal_gpu_present();

    // GTE
    pub fn p4hal_gte_mfc2(reg: c_uint) -> u32;
    pub fn p4hal_gte_mtc2(reg: c_uint, value: u32);
    pub fn p4hal_gte_cfc2(reg: c_uint) -> u32;
    pub fn p4hal_gte_ctc2(reg: c_uint, value: u32);
    pub fn p4hal_gte_cmd(cmd: u32);
    pub fn p4hal_gte_save(regs: *mut u32);
    pub fn p4hal_gte_load(regs: *const u32);
    pub fn p4hal_gte_reset();

    // SPU
    pub fn p4hal_spu_reset();
    pub fn p4hal_spu_write(offset: c_uint, value: u16);
    pub fn p4hal_spu_read(offset: c_uint) -> u16;
    pub fn p4hal_spu_dma_write(src: *const c_void, bytes: usize);
    pub fn p4hal_spu_dma_read(dst: *mut c_void, bytes: usize);
    pub fn p4hal_spu_set_irq_callback(cb: p4hal_spu_irq_cb_t, user: *mut c_void);

    // CD image
    pub fn p4hal_cd_open(path: *const c_char) -> c_int;
    pub fn p4hal_cd_is_open() -> bool;
    pub fn p4hal_cd_sector_count() -> u32;
    pub fn p4hal_cd_read(lba: u32, dst: *mut c_void, count: u32, raw2352: bool) -> c_int;
    pub fn p4hal_cd_xa_start(lba: u32, file: u8, channel: u8) -> c_int;
    pub fn p4hal_cd_xa_stop();
    pub fn p4hal_cd_xa_playing() -> bool;

    // pads & memory cards
    pub fn p4hal_pad_buttons(port: c_int) -> u16;
    pub fn p4hal_pad_read(port: c_int, out: *mut p4hal_pad_t) -> bool;
    pub fn p4hal_mc_read_frame(slot: c_int, frame: c_uint, out: *mut u8) -> c_int;
    pub fn p4hal_mc_write_frame(slot: c_int, frame: c_uint, data: *const u8) -> c_int;
    pub fn p4hal_mc_flush(slot: c_int) -> c_int;

    // board
    pub fn p4hal_display_message(title: *const c_char, body: *const c_char);
    pub fn p4hal_display_set_fps(fps: f32);
}
