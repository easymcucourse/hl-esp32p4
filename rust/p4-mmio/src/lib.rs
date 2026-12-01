// SPDX-License-Identifier: MPL-2.0
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
//! PlayStation MMIO bridge for ESP32-P4.
//!
//! PSoXide funnels every hardware register access through
//! `psx_io::{read,write}_u{8,16,32}`. On `riscv32` those call into this crate,
//! which decodes the console's physical register map (nocash PSX-SPX
//! "Memory Map" / "I/O Map") and forwards to `p4-psx-hal`:
//!
//! | range                  | device            | backend                          |
//! |------------------------|-------------------|----------------------------------|
//! | 1F801040..1F80104F     | SIO0 (pads)       | digital-pad protocol emulation   |
//! | 1F801070 / 1F801074    | I_STAT / I_MASK   | latched here, vblank from HAL    |
//! | 1F801080..1F8010FF     | DMA channels      | GPU (2), SPU (4), OTC (6)        |
//! | 1F801100..1F80112F     | root counters     | derived from `p4hal_time_us`     |
//! | 1F801810 / 1F801814    | GP0/GPUREAD, GP1/GPUSTAT | `p4hal_gpu_*`             |
//! | 1F801C00..1F801FFF     | SPU               | `p4hal_spu_*`                    |
//!
//! Status: phase P1 scaffold. It compiles against the C header contract but
//! has not been run on hardware yet; the CD-ROM controller (1F801800..3) is
//! left to the higher-level `psx-io::cd` patch and reads as "no disc".

#![no_std]

use core::cell::UnsafeCell;
use p4hal_sys as hal;

const PHYS_MASK: u32 = 0x1FFF_FFFF;

// ---- shared state (single game thread) -------------------------------------

struct State {
    i_stat: u32,
    i_mask: u32,
    last_vblank: u32,
    dma: [[u32; 3]; 7], // MADR, BCR, CHCR
    dpcr: u32,
    dicr: u32,
    timer_mode: [u32; 3],
    timer_target: [u32; 3],
    timer_base_us: [u64; 3],
    sio: Sio,
}

struct Global(UnsafeCell<State>);
// SAFETY: the PSX programming model has one CPU; the bridge is only called
// from the game task. The vblank callback touches nothing here (it is
// observed by polling `p4hal_vblank_count`).
unsafe impl Sync for Global {}

static STATE: Global = Global(UnsafeCell::new(State {
    i_stat: 0,
    i_mask: 0,
    last_vblank: 0,
    dma: [[0; 3]; 7],
    dpcr: 0x0765_4321,
    dicr: 0,
    timer_mode: [0; 3],
    timer_target: [0; 3],
    timer_base_us: [0; 3],
    sio: Sio::new(),
}));

#[inline(always)]
fn st() -> &'static mut State {
    // SAFETY: see `unsafe impl Sync for Global`.
    unsafe { &mut *STATE.0.get() }
}

const IRQ_VBLANK: u32 = 1 << 0;
const IRQ_GPU: u32 = 1 << 1;
const IRQ_DMA: u32 = 1 << 3;
const IRQ_SIO: u32 = 1 << 7;

/// Fold newly elapsed vblanks into I_STAT.
fn poll_irqs(s: &mut State) {
    // SAFETY: plain FFI getter.
    let vb = unsafe { hal::p4hal_vblank_count() };
    if vb != s.last_vblank {
        s.last_vblank = vb;
        s.i_stat |= IRQ_VBLANK;
    }
}

// ---- SIO0: digital pad protocol ------------------------------------------------

struct Sio {
    rx: [u8; 8],
    rx_len: u8,
    rx_pos: u8,
    step: u8,
    port: u8,
    selected: bool,
    ctrl: u16,
    mode: u16,
    baud: u16,
    buttons: u16,
}

impl Sio {
    const fn new() -> Self {
        Sio {
            rx: [0xFF; 8],
            rx_len: 0,
            rx_pos: 0,
            step: 0,
            port: 0,
            selected: false,
            ctrl: 0,
            mode: 0,
            baud: 0,
            buttons: 0xFFFF,
        }
    }

    /// One byte exchange with the selected device: 01h 42h 00h -> FFh 41h 5Ah lo hi.
    fn exchange(&mut self, tx: u8) -> (u8, bool) {
        let (rx, more) = match self.step {
            0 if tx == 0x01 => (0xFF, true),
            1 if tx == 0x42 => {
                // SAFETY: plain FFI getter.
                self.buttons = unsafe { hal::p4hal_pad_buttons(self.port as i32) };
                let present = self.buttons != 0xFFFF || self.port == 0;
                if present { (0x41, true) } else { (0xFF, false) }
            }
            2 => (0x5A, true),
            3 => (self.buttons as u8, true),
            4 => ((self.buttons >> 8) as u8, false),
            _ => (0xFF, false),
        };
        self.step = if more { self.step + 1 } else { 0 };
        (rx, more)
    }
}

fn sio_write(s: &mut State, off: u32, v: u32) {
    let sio = &mut s.sio;
    match off {
        0x0 => {
            if sio.selected {
                let (rx, ack) = sio.exchange(v as u8);
                if (sio.rx_len as usize) < sio.rx.len() {
                    sio.rx[sio.rx_len as usize] = rx;
                    sio.rx_len += 1;
                }
                if ack && sio.ctrl & (1 << 12) != 0 {
                    s.i_stat |= IRQ_SIO; // /ACK interrupt
                }
            } else {
                sio.rx[0] = 0xFF;
                sio.rx_len = 1;
                sio.rx_pos = 0;
            }
        }
        0x8 => sio.mode = v as u16,
        0xA => {
            sio.ctrl = v as u16;
            sio.port = ((v >> 13) & 1) as u8;
            let sel = v & 0x2 != 0;
            if !sel || v & 0x40 != 0 {
                // deselect or reset: drop the transaction
                sio.step = 0;
                sio.rx_len = 0;
                sio.rx_pos = 0;
            }
            sio.selected = sel;
        }
        0xE => sio.baud = v as u16,
        _ => {}
    }
}

fn sio_read(s: &mut State, off: u32) -> u32 {
    let sio = &mut s.sio;
    match off {
        0x0 => {
            if sio.rx_pos < sio.rx_len {
                let b = sio.rx[sio.rx_pos as usize];
                sio.rx_pos += 1;
                if sio.rx_pos == sio.rx_len {
                    sio.rx_pos = 0;
                    sio.rx_len = 0;
                }
                b as u32
            } else {
                0xFF
            }
        }
        0x4 => {
            // bit0 TX ready, bit1 RX not empty, bit2 TX finished
            let mut st = 0b101;
            if sio.rx_len > sio.rx_pos {
                st |= 0b10;
            }
            st
        }
        0x8 => sio.mode as u32,
        0xA => sio.ctrl as u32,
        0xE => sio.baud as u32,
        _ => 0,
    }
}

// ---- DMA -------------------------------------------------------------------------

fn dma_kick(s: &mut State, ch: usize) {
    let [madr, bcr, chcr] = s.dma[ch];
    if chcr & (1 << 24) == 0 {
        return;
    }
    let sync = (chcr >> 9) & 3;
    let words = match sync {
        0 => {
            let n = bcr & 0xFFFF;
            if n == 0 { 0x10000 } else { n }
        }
        1 => (bcr & 0xFFFF) * (bcr >> 16),
        _ => 0,
    } as usize;
    let to_device = chcr & 1 != 0;

    // SAFETY: on riscv32 the SDK stores native pointers in MADR; the caller
    // owns the buffers for the duration of the (synchronous) transfer.
    unsafe {
        match ch {
            2 if sync == 2 => {
                hal::p4hal_gpu_dma_chain(madr & 0x00FF_FFFF, (madr & 0xFF00_0000) as usize)
            }
            2 if to_device => hal::p4hal_gpu_dma_block(madr as *const u32, words),
            2 => {
                let p = madr as *mut u32;
                for i in 0..words {
                    p.add(i).write(hal::p4hal_gpu_read());
                }
            }
            4 if to_device => hal::p4hal_spu_dma_write(madr as *const _, words * 4),
            4 => hal::p4hal_spu_dma_read(madr as *mut _, words * 4),
            6 => {
                // OTC: reverse-linked empty ordering table ending at FFFFFFh.
                let p = madr as *mut u32;
                let n = words;
                for i in 0..n {
                    let e = p.sub(i);
                    let v = if i + 1 == n {
                        0x00FF_FFFF
                    } else {
                        (e as u32).wrapping_sub(4) & 0x00FF_FFFF
                    };
                    e.write(v);
                }
            }
            _ => {}
        }
    }
    s.dma[ch][2] &= !((1 << 24) | (1 << 28));
    // DICR: per-channel flag + master flag when enabled.
    let en = (s.dicr >> 16) & 0x7F;
    if en & (1 << ch) != 0 {
        s.dicr |= 1 << (24 + ch);
        if s.dicr & (1 << 23) != 0 {
            s.dicr |= 1 << 31;
            s.i_stat |= IRQ_DMA;
        }
    }
}

// ---- root counters ----------------------------------------------------------------

/// Counter rates in Hz: dot clock (320 px mode), hblank (NTSC), sysclock and /8.
fn timer_value(s: &State, n: usize) -> u32 {
    // SAFETY: plain FFI getter.
    let now = unsafe { hal::p4hal_time_us() };
    let dt = now.wrapping_sub(s.timer_base_us[n]);
    let src = (s.timer_mode[n] >> 8) & 3;
    let hz: u64 = match (n, src) {
        (0, 1) | (0, 3) => 6_771_000,
        (1, 1) | (1, 3) => 15_734,
        (2, 2) | (2, 3) => 33_868_800 / 8,
        _ => 33_868_800,
    };
    let ticks = dt * hz / 1_000_000;
    let target = s.timer_target[n] & 0xFFFF;
    let reset_at_target = s.timer_mode[n] & (1 << 3) != 0 && target != 0;
    (if reset_at_target { ticks % (target as u64 + 1) } else { ticks & 0xFFFF }) as u32
}

// ---- public accessors (called by the patched psx-io) ---------------------------

/// 32-bit register read.
pub fn read_u32(addr: u32) -> u32 {
    let a = addr & PHYS_MASK;
    let s = st();
    poll_irqs(s);
    // SAFETY: plain FFI calls into the HAL.
    unsafe {
        match a {
            0x1F80_1810 => hal::p4hal_gpu_read(),
            0x1F80_1814 => hal::p4hal_gpu_status(),
            0x1F80_1070 => s.i_stat,
            0x1F80_1074 => s.i_mask,
            0x1F80_10F0 => s.dpcr,
            0x1F80_10F4 => s.dicr,
            0x1F80_1080..=0x1F80_10EF => {
                let ch = ((a - 0x1F80_1080) >> 4) as usize;
                s.dma[ch][((a >> 2) & 3) as usize % 3]
            }
            0x1F80_1100..=0x1F80_112F => {
                let n = ((a - 0x1F80_1100) >> 4) as usize;
                match a & 0xF {
                    0x0 => timer_value(s, n),
                    0x4 => s.timer_mode[n],
                    _ => s.timer_target[n],
                }
            }
            0x1F80_1C00..=0x1F80_1FFF => {
                let off = a - 0x1F80_1C00;
                hal::p4hal_spu_read(off) as u32 | (hal::p4hal_spu_read(off + 2) as u32) << 16
            }
            0x1F80_1040..=0x1F80_104F => sio_read(s, a - 0x1F80_1040),
            _ => 0,
        }
    }
}

/// 32-bit register write.
pub fn write_u32(addr: u32, v: u32) {
    let a = addr & PHYS_MASK;
    let s = st();
    // SAFETY: plain FFI calls into the HAL.
    unsafe {
        match a {
            0x1F80_1810 => hal::p4hal_gpu_gp0(v),
            0x1F80_1814 => hal::p4hal_gpu_gp1(v),
            0x1F80_1070 => s.i_stat &= v, // write 0 to acknowledge
            0x1F80_1074 => s.i_mask = v & 0x7FF,
            0x1F80_10F0 => s.dpcr = v,
            0x1F80_10F4 => {
                // bits 24..30 are write-1-to-clear
                let keep = s.dicr & 0x7F00_0000 & !v;
                s.dicr = (v & 0x00FF_803F) | keep;
                if s.dicr & 0x7F00_0000 == 0 {
                    s.dicr &= !(1 << 31);
                }
            }
            0x1F80_1080..=0x1F80_10EF => {
                let ch = ((a - 0x1F80_1080) >> 4) as usize;
                let reg = ((a >> 2) & 3) as usize;
                if reg < 3 {
                    s.dma[ch][reg] = v;
                    if reg == 2 {
                        dma_kick(s, ch);
                    }
                }
            }
            0x1F80_1100..=0x1F80_112F => {
                let n = ((a - 0x1F80_1100) >> 4) as usize;
                match a & 0xF {
                    0x0 => s.timer_base_us[n] = hal::p4hal_time_us(),
                    0x4 => {
                        s.timer_mode[n] = v & 0x3FF;
                        s.timer_base_us[n] = hal::p4hal_time_us();
                    }
                    _ => s.timer_target[n] = v & 0xFFFF,
                }
            }
            0x1F80_1C00..=0x1F80_1FFF => {
                let off = a - 0x1F80_1C00;
                hal::p4hal_spu_write(off, v as u16);
                hal::p4hal_spu_write(off + 2, (v >> 16) as u16);
            }
            0x1F80_1040..=0x1F80_104F => sio_write(s, a - 0x1F80_1040, v),
            _ => {}
        }
    }
}

/// 16-bit register read.
pub fn read_u16(addr: u32) -> u16 {
    let a = addr & PHYS_MASK;
    match a {
        // SAFETY: plain FFI call.
        0x1F80_1C00..=0x1F80_1FFF => unsafe { hal::p4hal_spu_read(a - 0x1F80_1C00) },
        _ => (read_u32(a & !3) >> ((a & 2) * 8)) as u16,
    }
}

/// 16-bit register write.
pub fn write_u16(addr: u32, v: u16) {
    let a = addr & PHYS_MASK;
    match a {
        // SAFETY: plain FFI call.
        0x1F80_1C00..=0x1F80_1FFF => unsafe { hal::p4hal_spu_write(a - 0x1F80_1C00, v) },
        0x1F80_1040..=0x1F80_104F | 0x1F80_1070 | 0x1F80_1074 | 0x1F80_1100..=0x1F80_112F => {
            write_u32(a, v as u32)
        }
        _ => {}
    }
}

/// 8-bit register read.
pub fn read_u8(addr: u32) -> u8 {
    let a = addr & PHYS_MASK;
    match a {
        0x1F80_1040 => sio_read(st(), 0) as u8,
        0x1F80_1800..=0x1F80_1803 => 0x18, // CD: no command busy, param FIFO empty
        _ => (read_u32(a & !3) >> ((a & 3) * 8)) as u8,
    }
}

/// 8-bit register write.
pub fn write_u8(addr: u32, v: u8) {
    let a = addr & PHYS_MASK;
    if a == 0x1F80_1040 {
        sio_write(st(), 0, v as u32);
    }
    // CD controller writes are handled by the psx-io::cd patch, not here.
}
