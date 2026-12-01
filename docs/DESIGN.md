# hl-esp32p4 设计方案

把 [hl-psx](https://github.com/easymcucourse/hl-psx)（Half-Life PS1 版，Rust，PSoXide SDK，GPL-2.0-or-later）
移植到 ESP32-P4（WT9932P4-TINY），硬件层复用从 `psyz_p4` 剥离出来的干净 HAL
`p4-psx-hal`（MPL-2.0）。

> 本文是工程判断，不是法律意见。

## 1. 三个仓库与授权边界

```
                ┌─────────────────────────────────────────────┐
                │ p4-psx-hal   (MPL-2.0, 只含自己写的代码)      │
                │   include/p4hal.h   纯 C 接口，无 PSY-Q 头     │
                │   gpu/  GP0/GP1 原始指令字光栅化 + PIE + 2D-DMA│
                │   gte/  寄存器级软件 GTE (COP2 语义)           │
                │   spu/  寄存器级 SPU：ADPCM/ADSR/高斯插值/混音 │
                │   io/   MIPI-DSI+PPA 显示、SD、I2S、USB/DS4 手柄│
                │         CD 镜像(BIN/ISO)读扇区 + XA 解码、存档卡 │
                │   tools/check-provenance.sh  (CI 闸门)        │
                └───────────────▲───────────────▲─────────────┘
                                │ C ABI         │ C ABI
        ┌───────────────────────┴──┐     ┌──────┴──────────────────────────┐
        │ psyz_p4 分支 (MPL)         │     │ hl-esp32p4 (本仓库, GPL-2.0+)    │
        │ platform/esp32p4/          │     │ rust/p4hal-sys  FFI 绑定         │
        │  PSY-Q 结构体 → p4hal_*     │     │ rust/psoxide-p4 SDK riscv32 后端 │
        │ (MGS / Net Yaroze 系)      │     │ third_party/hl-psx (submodule)  │
        └───────────────────────────┘     │ main/ ESP-IDF 启动、任务、闸门     │
                                          └─────────────────────────────────┘
```

| 组件 | 协议 | 能否引用 PSY-Q 头 / decomp | 说明 |
|---|---|---|---|
| `p4-psx-hal` | MPL-2.0 | **禁止**（脚本强制） | 可被 MPL 的 PSY-Z 直接使用，也可按 MPL §3.3 并入 GPL 的 hl-psx |
| `psyz_p4` 适配层 | MPL-2.0 | 可以（它本来就在 PSY-Z 里） | 只做 `RECT/DISPENV/POLY_*` → `p4hal_*` 的转换 |
| `hl-esp32p4` | GPL-2.0-or-later | **禁止** | 链接 hl-psx 和 PSoXide（GPL），HAL 以 MPL 文件身份并入 |

要点：

* HAL 绝不能用 GPL，否则 PSY-Z（MPL）一侧无法再用它。
* HAL 源文件**不**加 "Incompatible With Secondary Licenses" 标注，保证 MPL §3.3 生效。
* MPL 是文件级 copyleft：改了 HAL 的文件，修改后的文件仍须以 MPL 公开源码。

## 2. 从 psyz_p4 剥离到 HAL 的规则

审计结果（`psyz_p4` @ `3faa8af`）：

| psyz_p4 源 | 原协议 | 依赖的无授权部分 | 处理方式 |
|---|---|---|---|
| `platform/esp32p4/psyz_p4_gpu.c` | MPL | `<libgpu.h>`(RECT, DISPENV, u_long)、`draw.h`(ParamDrawTexpageMode) | **保留光栅化算法**，换成 HAL 自有类型；入口从 `Draw_PushPrim` 改为 GP0 指令流解析器；保留 PSY-Z 上游 `soft_raster.inc.c` 的 MPL 署名 |
| `platform/esp32p4/psyz_p4_dma2d.[ch]` | MPL | 无 | 改名迁移 |
| `platform/esp32p4/psyz_p4_pie.[Sh]` | MPL | 无 | 改名迁移 |
| `platform/esp32p4/psyz_p4_plat.c` | MPL | `<psyz.h>`、`psyz/log.h` | 不迁移（属于 PSY-Z 适配层） |
| `psyz/psyz_spu.c` | MPL | `decomp/src/libspu/libspu_private.h`（Sony 库反编译） | **不挪代码**。按 PSX-SPX 的 SPU 寄存器语义重写 |
| `psyz/libspu.c`, `libsnd.c`, `libcd.c` | MPL | 反编译头 | 不迁移 |
| `psyz/libgte*.c` | MPL | `<libgte.h>`（PSY-Q API 形状：RotTransPers 等） | 不迁移。HAL 实现的是 **COP2 寄存器 + 命令字** 语义，而不是 PSY-Q 函数 |
| `psyz/spu_gauss.h` | 公有领域数学 | 无 | 不复制表格，HAL 在初始化时用公式现场生成 |
| `esp_mgs/components/mgs_board` | 自有代码 | 无 | 改名为 `io/p4hal_*`，去掉 MGS 专有命名 |

自动闸门：`p4-psx-hal/tools/check-provenance.sh`（参考 hl-psx 的 `check-source-only.sh`）：

1. 任何文件出现 `psyz/include`、`decomp/`、`libgpu.h`、`libgte.h`、`libspu.h`、`libetc.h`、`libcd.h`、`libsnd.h`、`libapi.h`、`psyz.h`、`kernel.h` 等引用 → 失败；
2. 任何 PSY-Q 标志性标识符（`POLY_FT4`、`DISPENV`、`DRAWENV`、`SpuInit`、`RotTransPers`、`_spu_RXX` …）→ 失败；
3. 任何 `.c/.h/.S` 缺 `SPDX-License-Identifier: MPL-2.0` → 失败；
4. 出现 "Incompatible With Secondary Licenses" → 失败。

HAL 的 CMake 在配置阶段就会调用它（`P4HAL_PROVENANCE_CHECK`，默认开），所以违规代码连构建都过不去。

## 3. HAL C 接口（`p4hal.h` 摘要）

全部用公开硬件文档（nocash PSX-SPX）里的寄存器/指令字语义，不出现任何 PSY-Q 类型。

```c
/* GPU：直接吃 GP0/GP1 原始字 */
void     p4hal_gpu_gp0(uint32_t word);                       /* 单字写 FIFO */
void     p4hal_gpu_gp0_block(const uint32_t *w, size_t n);   /* 一段包 */
void     p4hal_gpu_gp1(uint32_t word);
uint32_t p4hal_gpu_read(void);                               /* GPUREAD */
uint32_t p4hal_gpu_status(void);                             /* GPUSTAT */
void     p4hal_gpu_dma_chain(uint32_t head24, uintptr_t base); /* OT 链表 DMA2 */
void     p4hal_gpu_flush(void);
void     p4hal_gpu_present(void);                            /* 按 GP1(05/08) 显示区送屏 */

/* GTE：COP2 */
uint32_t p4hal_gte_mfc2(unsigned reg);  void p4hal_gte_mtc2(unsigned reg, uint32_t v);
uint32_t p4hal_gte_cfc2(unsigned reg);  void p4hal_gte_ctc2(unsigned reg, uint32_t v);
void     p4hal_gte_cmd(uint32_t cop2_imm25);                 /* RTPS/RTPT/NCLIP/MVMVA/... */

/* SPU：0x1F801C00 起 512 字节寄存器块 + 512 KiB SPU RAM */
void     p4hal_spu_write(unsigned off, uint16_t v); uint16_t p4hal_spu_read(unsigned off);
void     p4hal_spu_dma_write(const void *src, size_t bytes);
void     p4hal_spu_render(int16_t *stereo, int frames);      /* 44.1 kHz 拉模式 */
void     p4hal_spu_cd_push(const int16_t *stereo, int frames, int rate_hz);

/* IO */
uint16_t p4hal_pad_buttons(int port);                        /* PSX active-low */
int      p4hal_cd_open(const char *cue_or_bin_or_iso);
int      p4hal_cd_read(uint32_t lba, void *dst, uint32_t count, int raw2352);
int      p4hal_cd_xa_start(uint32_t lba, uint8_t file, uint8_t channel);
uint32_t p4hal_vblank_count(void);  void p4hal_vsync_wait(void);  uint64_t p4hal_time_us(void);
```

OT 链表 DMA 的地址问题：PS1 链表节点头是 `len<<24 | next24`。P4 的指针是
`0x4FFxxxxx`(HP SRAM) 或 `0x48xxxxxx`(PSRAM)，高字节放不进 24 位，所以 Rust 侧
把 OT 和包池放在同一个 16 MiB 窗口里，调用时传 `base`，HAL 用 `base | next24`
还原指针，结束标记仍是 `0xFFFFFF`。

## 4. hl-psx 侧怎么接（`rust/`）

关键事实：PSoXide SDK 的每个硬件入口都已经是
`#[cfg(target_arch = "mips")] asm!(...)` / `#[cfg(not(target_arch = "mips"))] host 路径`
的二分结构（`psx-gte/src/regs.rs`、`psx-io/src/gpu.rs`、`dma.rs`、`irq.rs`、`iso.rs` …），
host 路径原本给编辑器/模拟器用。P4 移植就是在这些点上再加第三支：

```rust
#[cfg(target_arch = "riscv32")]
unsafe { p4hal_sys::p4hal_gte_mtc2(IDX, value) }
```

做法：

1. `rust/p4hal-sys`：`p4hal.h` 的 `extern "C"` 绑定（MPL-2.0，跟 HAL 同协议，纯声明）。
2. `rust/psoxide-p4/`：针对 PSoXide pinned revision `270dabca7b91` 的补丁集
   （`patches/*.patch`，GPL），通过 hl-psx 的 `.psoxide` 水合目录打上，然后
   `Cargo.toml` 里 `[patch]` 指过去。需要改的 crate：

   | crate | riscv32 后端 |
   |---|---|
   | `psx-gte` | `regs.rs` 四个宏 → `p4hal_gte_{mfc2,mtc2,cfc2,ctc2}`；`ops.rs` → `p4hal_gte_cmd` |
   | `psx-io::gpu` / `dma` | `write_command` → `p4hal_gpu_gp0`；OT DMA → `p4hal_gpu_dma_chain`；GPUSTAT → `p4hal_gpu_status` |
   | `psx-spu` | 寄存器写 → `p4hal_spu_write`；SPU DMA → `p4hal_spu_dma_write` |
   | `psx-io::cd`, `iso`, `psx-cdstream` | 扇区读 → `p4hal_cd_read`；XA 播放 → `p4hal_cd_xa_start` |
   | `psx-pad` | 控制口轮询 → `p4hal_pad_buttons` |
   | `psx-mc` | 存档帧 → `p4hal_mc_{read,write}_frame`（SD 上的 `.mcd`） |
   | `psx-rt` | entry/IRQ/vblank → FreeRTOS 任务 + `p4hal_vsync_wait`；scratchpad(0x1F800000) → 1 KiB DRAM 数组 |
   | `psx-math` / `psx-engine` / `psx-goldsrc` 内联 MIPS 汇编 | 走已有的非 mips 纯 Rust 路径 |

3. 编译：目标 `riscv32imafc-unknown-none-elf`，`-Zbuild-std=core`，
   `cargo rustc --bin hl-psx -- --crate-type=staticlib` 产出 `libhl_psx.a`，
   ESP-IDF 组件 `components/hl_psx_rust` 用 `add_prebuilt_library` 链进固件，
   `main.c` 在 Core 0 上建任务调用 `hlp4_game_main()`。
4. 数据：仍用原版 `cargo hl-build build` 在 PC 上从自己的 Half-Life 安装生成
   `dist/hl-psx.bin/.cue`，拷到 SD 卡 `/sdcard/HLPSX/`。HAL 的 CD 层直接读这个镜像，
   游戏逻辑完全不用动——跟在模拟器里跑一样。生成数据仍然只留在本地，不分发。

## 5. 已知难点（需要分阶段解决）

| 难点 | 原因 | 方案 |
|---|---|---|
| 覆盖层/程序切换 | hl-psx 用 `psx-core` 常驻核心在固定地址加载 `MENU.OVL`、从 intro 切到 `HLGAME.EXE`，这些是 MIPS 机器码 | P4 版把菜单覆盖层静态链接进同一个镜像，`psx-core` 的 program switch 改成函数调用；intro 播片走 `psx-fmv` 的纯 Rust 解码 |
| 链接脚本与内存布局 | 游戏按 2 MiB 主内存精打细算（`ram-budget`、`.bss` 区域检查） | riscv32 下关掉 RAM 闸门，主内存整体放 PSRAM，热数据用 `link_section` 放 HP SRAM |
| 内联 MIPS 汇编 | SDK/引擎约 100 处 `asm!`，game 自身 2 处 | 大部分已有 `not(mips)` 分支；剩余逐个补 riscv32 分支 |
| GTE 性能 | 每帧数千次 RTPT | HAL GTE 用 32×32→64 整数 + 精确 UNR 除法，热路径放 IRAM；之后可加 FPU 快速路径 |
| 时序 | 原版 20 fps 模拟 / vblank 驱动 | `p4hal_vsync_wait` 由 esp_timer 产生 60 Hz 节拍，显示由 Core 1 送屏 |
| 构建环境 | 需要 rustup nightly + `rust-src` | `components/hl_psx_rust` 检测不到 cargo 时只构建 HAL 自检固件 |

## 6. 分阶段计划

| 阶段 | 内容 | 验收 |
|---|---|---|
| P0（本次） | HAL 从 psyz_p4 剥离 + 新写 GTE/SPU + 闸门脚本 + 宿主单测；ESP-IDF 工程脚手架（配置照搬 esp_mgs），HAL 自检固件 | `idf.py build` 通过；宿主 GTE/SPU/GPU 单测通过；`check-provenance.sh` 通过 |
| P1 | `p4hal-sys` + `psx-gte`/`psx-io::gpu`/`psx-spu` 补丁，跑 PSoXide 自带的 SDK 示例（立方体/精灵） | 板上出图、出声 |
| P2 | CD/ISO/XA、手柄、存档卡、`psx-rt` 入口；覆盖层静态化 | hl-psx 主菜单 |
| P3 | 进图、PVS、性能（双核光栅化、PIE、2D-DMA 纹理缓存） | Hazard Course 稳定 20 fps |
| P4 | 发布：hl-psx 分支的 `THIRD_PARTY_NOTICES` / `PROVENANCE` 登记 HAL 的 MPL-2.0，写明"不含任何 PSY-Q 衍生代码"，再联系作者 | 上游评审 |

## 7. 发布时要登记的内容（给 hl-psx 上游）

`THIRD_PARTY_NOTICES.md` 增加：

```
## p4-psx-hal
ESP32-P4 hardware layer used by the hl-esp32p4 port. MPL-2.0, combined with
this GPL-2.0-or-later work under MPL-2.0 section 3.3. Contains no PSY-Q
headers, no PSY-Q-derived code and no decompiled Sony library code; this is
enforced by tools/check-provenance.sh in that repository.
```

`PROVENANCE.md` 增加 HAL 的来源：PSY-Z `platform/`（MPL-2.0）中作者自己写的
ESP32-P4 后端 + 按 PSX-SPX 新写的 GTE/SPU + esp_mgs 的板级代码。
