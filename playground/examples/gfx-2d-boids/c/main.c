/* Interactive 2D flocking boids with separation, alignment, cohesion,
   mouse attract/repel, and HSV velocity-heading coloration. */
#include <playground.h>
#include <math.h>
#include <stdio.h>

enum { N = 90 };

static float bx[N], by[N], bvx[N], bvy[N];

static uint32_t rng_state = 2463534242u;
static float frand(void) {
    uint32_t x = rng_state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    rng_state = x;
    return (float)(x & 0xFFFFu) / 65536.0f;
}

static void scatter_boids(void) {
    for (int i = 0; i < N; i++) {
        bx[i] = 40.0f + frand() * 560.0f;
        by[i] = 40.0f + frand() * 400.0f;
        float a = frand() * 6.283185f;
        bvx[i] = cosf(a) * 110.0f;
        bvy[i] = sinf(a) * 110.0f;
    }
}

int main(void) {
    pg_init(640, 480, "2D Flocking Boids");
    scatter_boids();

    while (pg_frame()) {
        float sep_w = pg_slider_f("sep", "Separation", 0.0f, 3.0f, 1.4f, 0.1f);
        float coh_w = pg_slider_f("coh", "Cohesion", 0.0f, 3.0f, 1.0f, 0.1f);
        float max_spd = pg_slider_f("spd", "Max Speed", 60.0f, 260.0f, 155.0f, 5.0f);
        if (pg_button("scatter", "Scatter")) scatter_boids();

        float mx = 0.0f, my = 0.0f;
        uint32_t mb = 0;
        pg_mouse(&mx, &my, &mb);
        float dt = pg_dt();
        if (dt <= 0.0f || dt > 0.05f) dt = 1.0f / 60.0f;

        for (int i = 0; i < N; i++) {
            float sx = 0.0f, sy = 0.0f, ax = 0.0f, ay = 0.0f, cx = 0.0f, cy = 0.0f;
            int cnt = 0;
            for (int j = 0; j < N; j++) {
                if (i == j) continue;
                float dx = bx[j] - bx[i];
                float dy = by[j] - by[i];
                float d2 = dx * dx + dy * dy;
                if (d2 < 2600.0f && d2 > 1.0f) {
                    if (d2 < 480.0f) {
                        float inv = 1.0f / sqrtf(d2);
                        sx -= dx * inv;
                        sy -= dy * inv;
                    }
                    ax += bvx[j];
                    ay += bvy[j];
                    cx += bx[j];
                    cy += by[j];
                    cnt++;
                }
            }
            if (cnt > 0) {
                float invc = 1.0f / (float)cnt;
                bvx[i] += ((ax * invc - bvx[i]) * 1.4f + (cx * invc - bx[i]) * (0.9f * coh_w) + sx * (55.0f * sep_w)) * dt;
                bvy[i] += ((ay * invc - bvy[i]) * 1.4f + (cy * invc - by[i]) * (0.9f * coh_w) + sy * (55.0f * sep_w)) * dt;
            }
            if (mb & (PG_MOUSE_LEFT | PG_MOUSE_RIGHT)) {
                float dir = (mb & PG_MOUSE_RIGHT) ? -1.0f : 1.0f;
                float dx = mx - bx[i], dy = my - by[i];
                float d = sqrtf(dx * dx + dy * dy) + 1.0f;
                if (d < 220.0f) {
                    bvx[i] += dir * (dx / d) * 260.0f * dt;
                    bvy[i] += dir * (dy / d) * 260.0f * dt;
                }
            }
            float spd = sqrtf(bvx[i] * bvx[i] + bvy[i] * bvy[i]);
            if (spd > max_spd) {
                bvx[i] *= max_spd / spd;
                bvy[i] *= max_spd / spd;
            } else if (spd < 45.0f && spd > 0.1f) {
                bvx[i] *= 45.0f / spd;
                bvy[i] *= 45.0f / spd;
            }
        }

        pg_clear(PG_RGB(11, 15, 24));
        if (mb & (PG_MOUSE_LEFT | PG_MOUSE_RIGHT)) {
            uint32_t rc = (mb & PG_MOUSE_RIGHT) ? PG_RGBA(255, 100, 100, 120) : PG_RGBA(90, 210, 255, 120);
            pg_circle_stroke(mx, my, 24.0f, 2.0f, rc);
        }

        for (int i = 0; i < N; i++) {
            bx[i] += bvx[i] * dt;
            by[i] += bvy[i] * dt;
            if (bx[i] < 0.0f) bx[i] += 640.0f;
            if (bx[i] >= 640.0f) bx[i] -= 640.0f;
            if (by[i] < 0.0f) by[i] += 480.0f;
            if (by[i] >= 480.0f) by[i] -= 480.0f;

            float ang = atan2f(bvy[i], bvx[i]);
            float ca = cosf(ang), sa = sinf(ang);
            float x0 = bx[i] + ca * 9.0f, y0 = by[i] + sa * 9.0f;
            float x1 = bx[i] - ca * 6.0f - sa * 4.5f, y1 = by[i] - sa * 6.0f + ca * 4.5f;
            float x2 = bx[i] - ca * 6.0f + sa * 4.5f, y2 = by[i] - sa * 6.0f - ca * 4.5f;
            float hue = (ang + 3.14159f) / 6.283185f;
            pg_tri(x0, y0, x1, y1, x2, y2, pg_hsv(hue, 0.78f, 0.95f, 1.0f));
        }

        pg_rect(10.0f, 10.0f, 415.0f, 24.0f, PG_RGBA(10, 14, 22, 195));
        pg_text(18.0f, 15.0f, 13.0f, PG_RGB(235, 240, 250), "2D Boids | left-click attract, right-click repel");
    }
    return 0;
}
