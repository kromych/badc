/* Interactive 2D acoustic wave equation PDE solver with scientific colormaps,
   mouse ripple injection, live controls, colorbar, and energy time-series plot. */
#include <playground.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

enum { GW = 128, GH = 96, HIST = 120 };

static float u_prev[GH][GW];
static float u_curr[GH][GW];
static float u_next[GH][GW];
static uint32_t pixels[GH * GW];
static float energy_hist[HIST];
static int hist_len = 0;

static void drop_ripple(int cx, int cy, float amp) {
    for (int y = cy - 6; y <= cy + 6; y++) {
        if (y <= 1 || y >= GH - 2) continue;
        for (int x = cx - 6; x <= cx + 6; x++) {
            if (x <= 1 || x >= GW - 2) continue;
            float dx = (float)(x - cx);
            float dy = (float)(y - cy);
            float g = amp * expf(-(dx * dx + dy * dy) / 7.5f);
            u_curr[y][x] += g;
            u_prev[y][x] += g * 0.92f;
        }
    }
}

static void reset_field(void) {
    memset(u_prev, 0, sizeof(u_prev));
    memset(u_curr, 0, sizeof(u_curr));
    memset(u_next, 0, sizeof(u_next));
    hist_len = 0;
    drop_ripple(GW / 3, GH / 2, 1.35f);
    drop_ripple(2 * GW / 3, GH / 2, -1.35f);
}

int main(void) {
    pg_init(640, 480, "2D Wave Equation PDE");
    reset_field();

    int frame = 0;
    while (pg_frame()) {
        float c = pg_slider_f("speed", "Wave c", 0.10f, 0.65f, 0.44f, 0.01f);
        float damp = pg_slider_f("damp", "Damping", 0.960f, 0.999f, 0.992f, 0.001f);
        int cmap = pg_select("cmap", "Colormap", "Viridis,Plasma,Inferno,Turbo,Coolwarm,Gray", PG_CMAP_COOLWARM);
        int show_plot = pg_checkbox("plot", "Energy Plot", 1);
        if (pg_button("drop", "Drop Wave")) {
            int rx = 20 + ((frame * 37) % (GW - 40));
            int ry = 18 + ((frame * 53) % (GH - 36));
            drop_ripple(rx, ry, 1.4f);
        }
        if (pg_button("reset", "Reset")) {
            reset_field();
        }

        float mx = 0.0f, my = 0.0f;
        uint32_t mb = 0;
        pg_mouse(&mx, &my, &mb);
        if (mb & PG_MOUSE_LEFT) {
            int gx = (int)(mx * (float)GW / 640.0f);
            int gy = (int)(my * (float)GH / 480.0f);
            drop_ripple(gx, gy, 0.85f);
        }

        float c2 = c * c;
        float energy = 0.0f;
        for (int step = 0; step < 2; step++) {
            energy = 0.0f;
            for (int y = 1; y < GH - 1; y++) {
                for (int x = 1; x < GW - 1; x++) {
                    float lap = u_curr[y][x - 1] + u_curr[y][x + 1]
                              + u_curr[y - 1][x] + u_curr[y + 1][x]
                              - 4.0f * u_curr[y][x];
                    float v = (2.0f * u_curr[y][x] - u_prev[y][x] + c2 * lap) * damp;
                    u_next[y][x] = v;
                    float du = v - u_curr[y][x];
                    energy += du * du + 0.25f * v * v;
                }
            }
            memcpy(u_prev, u_curr, sizeof(u_prev));
            memcpy(u_curr, u_next, sizeof(u_curr));
        }

        if (hist_len < HIST) {
            energy_hist[hist_len++] = energy;
        } else {
            memmove(energy_hist, energy_hist + 1, (HIST - 1) * sizeof(float));
            energy_hist[HIST - 1] = energy;
        }

        for (int y = 0; y < GH; y++) {
            for (int x = 0; x < GW; x++) {
                float t = 0.5f + u_curr[y][x] * 0.75f;
                pixels[y * GW + x] = pg_colormap_pixel(t, cmap);
            }
        }

        pg_clear(PG_RGB(12, 16, 24));
        pg_blit_ex(pixels, GW, GH, 0, PG_PIXFMT_RGBA8, 0.0f, 0.0f, 640.0f, 480.0f, PG_FILTER_LINEAR);
        pg_plot_colorbar(606.0f, 46.0f, 16.0f, 180.0f, cmap, -0.7f, 0.7f, PG_RGB(220, 225, 235));

        if (show_plot && hist_len >= 2) {
            float emax = 1.0f;
            for (int i = 0; i < hist_len; i++) {
                if (energy_hist[i] > emax) emax = energy_hist[i];
            }
            pg_rect(14.0f, 342.0f, 248.0f, 128.0f, PG_RGBA(10, 14, 22, 210));
            pg_plot_axes(24.0f, 362.0f, 224.0f, 88.0f, 0.0f, (float)HIST, 0.0f, emax, "Field Energy",
                         PG_RGBA(120, 140, 175, 70), PG_RGB(160, 180, 210), PG_RGB(220, 230, 245));
            pg_plot_series(24.0f, 362.0f, 224.0f, 88.0f, NULL, energy_hist, hist_len,
                           0.0f, (float)HIST, 0.0f, emax, 2.0f, PG_RGB(90, 220, 255));
        }

        char hud[96];
        snprintf(hud, sizeof(hud), "2D Wave PDE | click canvas to inject ripples | E=%.1f", energy);
        pg_rect(10.0f, 10.0f, 460.0f, 24.0f, PG_RGBA(10, 14, 22, 190));
        pg_text(18.0f, 15.0f, 13.0f, PG_RGB(235, 240, 250), hud);
        frame++;
    }
    return 0;
}
