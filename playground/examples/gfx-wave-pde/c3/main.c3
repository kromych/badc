module wave_pde;
import playground;
import std::math;

const int GW = 128;
const int GH = 96;

float[GW][GH] u_prev;
float[GW][GH] u_curr;
float[GW][GH] u_next;
uint[GW * GH] pixels;

fn void drop_ripple(int cx, int cy, float amp) {
    for (int y = cy - 6; y <= cy + 6; y++) {
        if (y <= 1 || y >= GH - 2) continue;
        for (int x = cx - 6; x <= cx + 6; x++) {
            if (x <= 1 || x >= GW - 2) continue;
            float dx = (float)(x - cx);
            float dy = (float)(y - cy);
            float g = amp * (float)math::exp((double)(-(dx * dx + dy * dy) / 7.5f));
            u_curr[y][x] += g;
            u_prev[y][x] += g * 0.92f;
        }
    }
}

fn void reset_field() {
    for (int y = 0; y < GH; y++) {
        for (int x = 0; x < GW; x++) {
            u_prev[y][x] = 0.0f;
            u_curr[y][x] = 0.0f;
            u_next[y][x] = 0.0f;
        }
    }
    drop_ripple(GW / 3, GH / 2, 1.35f);
    drop_ripple(2 * GW / 3, GH / 2, -1.35f);
}

fn int main() {
    playground::init(640, 480, "2D Wave Equation PDE (C3)");
    reset_field();

    int frame = 0;
    while (playground::frame() != 0) {
        float c = playground::slider_f("speed", "Wave c", 0.10f, 0.65f, 0.44f, 0.01f);
        float damp = playground::slider_f("damp", "Damping", 0.960f, 0.999f, 0.992f, 0.001f);
        int cmap = playground::select("cmap", "Colormap", "Viridis,Plasma,Inferno,Turbo,Coolwarm,Gray", playground::CMAP_COOLWARM);
        if (playground::button("drop", "Drop Wave") != 0) {
            drop_ripple(20 + ((frame * 37) % (GW - 40)), 18 + ((frame * 53) % (GH - 36)), 1.4f);
        }
        if (playground::button("reset", "Reset") != 0) reset_field();

        float mx = 0.0f;
        float my = 0.0f;
        uint mb = 0;
        playground::mouse(&mx, &my, &mb);
        if ((mb & playground::MOUSE_LEFT) != 0) {
            drop_ripple((int)(mx * (float)GW / 640.0f), (int)(my * (float)GH / 480.0f), 0.85f);
        }

        float c2 = c * c;
        for (int step = 0; step < 2; step++) {
            for (int y = 1; y < GH - 1; y++) {
                for (int x = 1; x < GW - 1; x++) {
                    float lap = u_curr[y][x - 1] + u_curr[y][x + 1]
                              + u_curr[y - 1][x] + u_curr[y + 1][x] - 4.0f * u_curr[y][x];
                    u_next[y][x] = (2.0f * u_curr[y][x] - u_prev[y][x] + c2 * lap) * damp;
                }
            }
            for (int y = 0; y < GH; y++) {
                for (int x = 0; x < GW; x++) {
                    u_prev[y][x] = u_curr[y][x];
                    u_curr[y][x] = u_next[y][x];
                }
            }
        }

        for (int y = 0; y < GH; y++) {
            for (int x = 0; x < GW; x++) {
                float t = 0.5f + u_curr[y][x] * 0.75f;
                pixels[y * GW + x] = playground::pack_rgba(playground::colormap(t, cmap));
            }
        }

        playground::clear(playground::rgb(12, 16, 24));
        playground::blit_ex(&pixels[0], GW, GH, 0, playground::PIXFMT_RGBA8, 0.0f, 0.0f, 640.0f, 480.0f, playground::FILTER_LINEAR);
        playground::rect(10.0f, 10.0f, 360.0f, 24.0f, playground::rgba(10, 14, 22, 190));
        playground::text(18.0f, 15.0f, 13.0f, playground::rgb(235, 240, 250), "2D Wave PDE (C3) | click to inject ripples");
        frame++;
    }
    return 0;
}
