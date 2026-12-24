/* Headless doomgeneric backend: no window, no sound, no input, a simulated clock.
 *
 * Options (DOOM ignores parameters it does not know):
 *   -hl-frames N      exit after N frames (default 3000)
 *   -hl-out FILE      one line per frame: index, FNV-1a hash of the frame, game
 *                     state (default hashes.txt)
 *   -hl-ppm A,B,...   also write frame_<index>.ppm for these frame indices
 *
 * The clock counts 1/35 ms units and advances one tic per drawn frame and by the
 * requested amount per sleep, so the times the game reads depend only on the
 * sequence of calls it makes. */

#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "d_loop.h"
#include "doomgeneric.h"
#include "doomstat.h"

extern int demosequence;

#define FRAME_PIXELS (DOOMGENERIC_RESX * DOOMGENERIC_RESY)
#define MAX_PPM 64

static uint64_t clock_units = 1000u * 35u;
static long frame_index;
static long frame_limit = 3000;
static const char *hash_path = "hashes.txt";
static long ppm_frames[MAX_PPM];
static int ppm_count;
static FILE *hash_file;

static uint64_t hash_frame(const uint32_t *px)
{
    uint64_t h = 0xcbf29ce484222325ull;
    for (long i = 0; i < FRAME_PIXELS; i++) {
        h ^= px[i];
        h *= 0x100000001b3ull;
    }
    return h;
}

static void write_ppm(long index, const uint32_t *px)
{
    char name[64];
    snprintf(name, sizeof name, "frame_%05ld.ppm", index);
    FILE *f = fopen(name, "wb");
    if (!f) {
        perror(name);
        exit(2);
    }
    fprintf(f, "P6\n%d %d\n255\n", DOOMGENERIC_RESX, DOOMGENERIC_RESY);
    for (long i = 0; i < FRAME_PIXELS; i++) {
        unsigned char rgb[3] = {(unsigned char)(px[i] >> 16), (unsigned char)(px[i] >> 8),
                                (unsigned char)px[i]};
        fwrite(rgb, 1, 3, f);
    }
    fclose(f);
}

void DG_Init(void)
{
    memset(DG_ScreenBuffer, 0, FRAME_PIXELS * sizeof(uint32_t));
    hash_file = fopen(hash_path, "w");
    if (!hash_file) {
        perror(hash_path);
        exit(2);
    }
}

void DG_DrawFrame(void)
{
    const uint32_t *px = (const uint32_t *)DG_ScreenBuffer;
    fprintf(hash_file, "%ld %016" PRIx64 " gs=%d demo=%d seq=%d e%dm%d tic=%d\n", frame_index,
            hash_frame(px), (int)gamestate, (int)demoplayback, demosequence, gameepisode,
            gamemap, gametic);
    for (int i = 0; i < ppm_count; i++)
        if (ppm_frames[i] == frame_index)
            write_ppm(frame_index, px);
    clock_units += 1000;
    if (++frame_index >= frame_limit) {
        fclose(hash_file);
        fflush(stdout);
        exit(0);
    }
}

void DG_SleepMs(uint32_t ms)
{
    clock_units += (uint64_t)ms * 35u;
}

uint32_t DG_GetTicksMs(void)
{
    return (uint32_t)((clock_units + 34u) / 35u);
}

int DG_GetKey(int *pressed, unsigned char *key)
{
    (void)pressed;
    (void)key;
    return 0;
}

void DG_SetWindowTitle(const char *title)
{
    (void)title;
}

int main(int argc, char **argv)
{
    for (int i = 1; i + 1 < argc; i++) {
        if (!strcmp(argv[i], "-hl-frames")) {
            frame_limit = strtol(argv[i + 1], NULL, 10);
        } else if (!strcmp(argv[i], "-hl-out")) {
            hash_path = argv[i + 1];
        } else if (!strcmp(argv[i], "-hl-ppm")) {
            char *p = argv[i + 1];
            while (*p && ppm_count < MAX_PPM) {
                ppm_frames[ppm_count++] = strtol(p, &p, 10);
                if (*p == ',')
                    p++;
            }
        }
    }
    doomgeneric_Create(argc, argv);
    for (;;)
        doomgeneric_Tick();
}
