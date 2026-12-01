// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * hl-esp32p4: Half-Life (hl-psx) on ESP32-P4 / WT9932P4-TINY.
 *
 *   display : 7" MIPI DSI EK79007 1024x600 (PSX window -> PPA scale)
 *   storage : SDMMC slot 1, disc image at /sdcard/HLPSX/hl-psx.cue
 *   audio   : I2S DAC, 16-bit stereo 44.1 kHz fed by the p4-psx-hal SPU
 *   input   : USB HS host HID keyboard, M5 ATOM Matrix DualShock 4 bridge
 *
 * With CONFIG_HLP4_RUST_GAME the Rust game (hl-psx built for riscv32 on
 * the patched PSoXide SDK) runs on Core 0.  Without it, the firmware runs a
 * hardware-layer self test that exercises GP0, the GTE and the SPU.
 */
#include <math.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>

#include "sdkconfig.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "esp_heap_caps.h"
#include "esp_log.h"
#include "esp_system.h"

#include "p4hal.h"

static const char* TAG = "hl_esp32p4";

#define HLPSX_DIR  P4HAL_SD_MOUNT_POINT "/HLPSX"
#define HLPSX_CUE  HLPSX_DIR "/hl-psx.cue"
#define HLPSX_CARD HLPSX_DIR "/card1.mcd"

#if CONFIG_HLP4_RUST_GAME
/* Exported by the Rust staticlib (rust/hl-p4). Never returns. */
extern void hlp4_game_main(void);
#endif

static bool file_exists(const char* path) {
    struct stat st;
    return stat(path, &st) == 0;
}

/* ---- hardware-layer self test --------------------------------------------- */

static inline uint32_t xy(int x, int y) {
    return ((uint32_t)(uint16_t)y << 16) | (uint16_t)x;
}

static void gp0(uint32_t w) { p4hal_gpu_gp0(w); }

/* Spinning Gouraud cube through the GTE (RTPT + NCLIP + AVSZ3-style sort). */
static void selftest_frame(int frame, int buf) {
    static const int16_t v[8][3] = {
        {-100, -100, -100}, {100, -100, -100}, {100, 100, -100}, {-100, 100, -100},
        {-100, -100, 100},  {100, -100, 100},  {100, 100, 100},  {-100, 100, 100},
    };
    static const uint8_t face[6][4] = {
        {0, 1, 3, 2}, {5, 4, 6, 7}, {4, 0, 7, 3}, {1, 5, 2, 6}, {4, 5, 0, 1}, {3, 2, 7, 6},
    };
    static const uint32_t col[6] = {0x0000FF, 0x00FF00, 0xFF0000,
                                    0x00FFFF, 0xFF00FF, 0xFFFF00};
    int y0 = buf ? 256 : 0;

    gp0(0xE3000000 | ((uint32_t)y0 << 10));
    gp0(0xE4000000 | ((uint32_t)(y0 + 239) << 10) | 319);
    gp0(0xE5000000 | ((uint32_t)y0 << 11));
    gp0(0x02201008);                                 /* clear: dark blue */
    gp0(xy(0, y0));
    gp0(xy(320, 240));

    /* rotation about Y and X in 4.12 fixed point */
    float a = frame * 0.03f, b = frame * 0.021f;
    int16_t ca = (int16_t)(cosf(a) * 4096), sa = (int16_t)(sinf(a) * 4096);
    int16_t cb = (int16_t)(cosf(b) * 4096), sb = (int16_t)(sinf(b) * 4096);
    int16_t m[3][3] = {
        {ca, 0, sa},
        {(int16_t)((sb * sa) >> 12), cb, (int16_t)(-(sb * ca) >> 12)},
        {(int16_t)(-(cb * sa) >> 12), sb, (int16_t)((cb * ca) >> 12)},
    };
    p4hal_gte_ctc2(0, (uint16_t)m[0][0] | ((uint32_t)(uint16_t)m[0][1] << 16));
    p4hal_gte_ctc2(1, (uint16_t)m[0][2] | ((uint32_t)(uint16_t)m[1][0] << 16));
    p4hal_gte_ctc2(2, (uint16_t)m[1][1] | ((uint32_t)(uint16_t)m[1][2] << 16));
    p4hal_gte_ctc2(3, (uint16_t)m[2][0] | ((uint32_t)(uint16_t)m[2][1] << 16));
    p4hal_gte_ctc2(4, (uint16_t)m[2][2]);
    p4hal_gte_ctc2(5, 0);
    p4hal_gte_ctc2(6, 0);
    p4hal_gte_ctc2(7, 450);
    p4hal_gte_ctc2(24, 160u << 16);
    p4hal_gte_ctc2(25, 120u << 16);
    p4hal_gte_ctc2(26, 300);

    for (int f = 0; f < 6; f++) {
        uint32_t sxy[4];
        for (int k = 0; k < 4; k++) {
            const int16_t* p = v[face[f][k]];
            p4hal_gte_mtc2(0, xy(p[0], p[1]));
            p4hal_gte_mtc2(1, (uint32_t)(uint16_t)p[2]);
            p4hal_gte_cmd((1u << 19) | 0x01);        /* RTPS sf=1 */
            sxy[k] = p4hal_gte_mfc2(14);
        }
        p4hal_gte_mtc2(12, sxy[0]);
        p4hal_gte_mtc2(13, sxy[1]);
        p4hal_gte_mtc2(14, sxy[2]);
        p4hal_gte_cmd(0x06);                          /* NCLIP */
        if ((int32_t)p4hal_gte_mfc2(24) <= 0) continue;
        gp0(0x38000000 | col[f]);                     /* Gouraud quad */
        gp0(sxy[0]);
        gp0(0x00404040); gp0(sxy[1]);
        gp0(0x00404040); gp0(sxy[2]);
        gp0(col[f] >> 1); gp0(sxy[3]);
    }
    p4hal_gpu_gp1(0x05000000 | ((uint32_t)y0 << 10));  /* show this buffer */
}

/* A short tone: two looping ADPCM blocks (shift 0, filter 0), one positive
 * and one negative, played through voice 0 with a quick release. */
static void selftest_audio(void) {
    uint8_t blocks[32];
    memset(blocks, 0, sizeof(blocks));
    for (int i = 2; i < 16; i++) blocks[i] = 0x77;      /* + half */
    for (int i = 18; i < 32; i++) blocks[i] = 0x99;     /* - half */
    blocks[1] = 0x04;                                    /* loop start */
    blocks[17] = 0x03;                                   /* loop end + repeat */
    p4hal_spu_write(0x1A6, 0x1000 >> 3);
    p4hal_spu_dma_write(blocks, sizeof(blocks));
    p4hal_spu_write(0x00, 0x1000);
    p4hal_spu_write(0x02, 0x1000);
    p4hal_spu_write(0x04, 0x0800);                       /* ~790 Hz */
    p4hal_spu_write(0x06, 0x1000 >> 3);
    p4hal_spu_write(0x08, 0x8F0F);
    p4hal_spu_write(0x0A, 0x0010);
    p4hal_spu_write(0x180, 0x3FFF);
    p4hal_spu_write(0x182, 0x3FFF);
    p4hal_spu_write(0x1AA, 0xC000);
    p4hal_spu_write(0x188, 0x0001);
}

static void run_selftest(void) {
    ESP_LOGI(TAG, "running p4-psx-hal self test (no Rust game linked)");
    p4hal_gpu_gp1(0x00000000);
    p4hal_gpu_gp1(0x08000001);                           /* 320x240 NTSC */
    p4hal_gpu_gp1(0x03000000);                           /* display on */
    selftest_audio();

    int frame = 0;
    int64_t t0 = (int64_t)p4hal_time_us();
    for (;;) {
        selftest_frame(frame, frame & 1);
        p4hal_gpu_present();
        p4hal_vsync_wait();
        frame++;
        if (frame == 30) p4hal_spu_write(0x18C, 0x0001); /* key off */
        if ((frame % 120) == 0) {
            int64_t t1 = (int64_t)p4hal_time_us();
            float fps = 120.0f * 1e6f / (float)(t1 - t0);
            p4hal_display_set_fps(fps);
            ESP_LOGI(TAG, "self test %.1f fps, pad %04x", fps,
                     p4hal_pad_buttons(0));
            t0 = t1;
        }
    }
}

void app_main(void) {
    ESP_LOGI(TAG, "hl-esp32p4: free PSRAM %u, internal %u",
             (unsigned)heap_caps_get_free_size(MALLOC_CAP_SPIRAM),
             (unsigned)heap_caps_get_free_size(MALLOC_CAP_INTERNAL));

    if (p4hal_init(NULL) != 0) {
        ESP_LOGE(TAG, "p4hal_init failed");
        for (;;) vTaskDelay(portMAX_DELAY);
    }

    bool have_disc = file_exists(HLPSX_CUE) && p4hal_cd_open(HLPSX_CUE) == 0;
    if (have_disc) {
        p4hal_mc_open(0, HLPSX_CARD);
    } else {
        p4hal_display_message(
            "hl-esp32p4",
            "No disc image. Build it on a PC with `cargo hl-build build` from "
            "your own Half-Life install and copy dist/hl-psx.cue + .bin to "
            "/sdcard/HLPSX/.");
    }

#if CONFIG_HLP4_RUST_GAME
    if (have_disc) {
        hlp4_game_main();
    }
#endif
    run_selftest();
}
