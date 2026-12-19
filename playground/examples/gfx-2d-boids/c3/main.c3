module boids;
import playground;
import std::math;

const int N = 80;
float[N] bx;
float[N] by;
float[N] bvx;
float[N] bvy;
uint rng_state = 2463534242;

fn float frand() {
    uint x = rng_state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    rng_state = x;
    return (float)(x & 0xFFFF) / 65536.0f;
}

fn void scatter_boids() {
    for (int i = 0; i < N; i++) {
        bx[i] = 40.0f + frand() * 560.0f;
        by[i] = 40.0f + frand() * 400.0f;
        double a = (double)frand() * 6.283185;
        bvx[i] = (float)math::cos(a) * 110.0f;
        bvy[i] = (float)math::sin(a) * 110.0f;
    }
}

fn int main() {
    playground::init(640, 480, "2D Flocking Boids (C3)");
    scatter_boids();

    while (playground::frame() != 0) {
        float sep_w = playground::slider_f("sep", "Separation", 0.0f, 3.0f, 1.4f, 0.1f);
        float coh_w = playground::slider_f("coh", "Cohesion", 0.0f, 3.0f, 1.0f, 0.1f);
        float max_spd = playground::slider_f("spd", "Max Speed", 60.0f, 260.0f, 155.0f, 5.0f);
        if (playground::button("scatter", "Scatter") != 0) scatter_boids();

        float dt = playground::dt();
        if (dt <= 0.0f || dt > 0.05f) dt = 1.0f / 60.0f;

        for (int i = 0; i < N; i++) {
            float sx = 0.0f; float sy = 0.0f;
            float ax = 0.0f; float ay = 0.0f;
            float cx = 0.0f; float cy = 0.0f;
            int cnt = 0;
            for (int j = 0; j < N; j++) {
                if (i == j) continue;
                float dx = bx[j] - bx[i];
                float dy = by[j] - by[i];
                float d2 = dx * dx + dy * dy;
                if (d2 < 2600.0f && d2 > 1.0f) {
                    if (d2 < 480.0f) {
                        float inv = 1.0f / (float)math::sqrt((double)d2);
                        sx -= dx * inv; sy -= dy * inv;
                    }
                    ax += bvx[j]; ay += bvy[j];
                    cx += bx[j]; cy += by[j];
                    cnt++;
                }
            }
            if (cnt > 0) {
                float invc = 1.0f / (float)cnt;
                bvx[i] += ((ax * invc - bvx[i]) * 1.4f + (cx * invc - bx[i]) * (0.9f * coh_w) + sx * (55.0f * sep_w)) * dt;
                bvy[i] += ((ay * invc - bvy[i]) * 1.4f + (cy * invc - by[i]) * (0.9f * coh_w) + sy * (55.0f * sep_w)) * dt;
            }
            float spd = (float)math::sqrt((double)(bvx[i] * bvx[i] + bvy[i] * bvy[i]));
            if (spd > max_spd) {
                bvx[i] *= max_spd / spd;
                bvy[i] *= max_spd / spd;
            }
        }

        playground::clear(playground::rgb(11, 15, 24));
        for (int i = 0; i < N; i++) {
            bx[i] += bvx[i] * dt;
            by[i] += bvy[i] * dt;
            if (bx[i] < 0.0f) bx[i] += 640.0f;
            if (bx[i] >= 640.0f) bx[i] -= 640.0f;
            if (by[i] < 0.0f) by[i] += 480.0f;
            if (by[i] >= 480.0f) by[i] -= 480.0f;
            float spd = (float)math::sqrt((double)(bvx[i] * bvx[i] + bvy[i] * bvy[i])) + 0.001f;
            float ca = bvx[i] / spd;
            float sa = bvy[i] / spd;
            uint color = playground::colormap((float)i / (float)N, playground::CMAP_TURBO);
            playground::tri(
                bx[i] + ca * 9.0f, by[i] + sa * 9.0f,
                bx[i] - ca * 6.0f - sa * 4.5f, by[i] - sa * 6.0f + ca * 4.5f,
                bx[i] - ca * 6.0f + sa * 4.5f, by[i] - sa * 6.0f - ca * 4.5f,
                color
            );
        }
        playground::rect(10.0f, 10.0f, 340.0f, 24.0f, playground::rgba(10, 14, 22, 195));
        playground::text(18.0f, 15.0f, 13.0f, playground::rgb(235, 240, 250), "2D Boids (C3) | tune sliders below");
    }
    return 0;
}
