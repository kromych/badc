/* Interactive 3D Lorenz chaotic strange attractor with RK4 integration,
   orbit camera, live sigma/rho/beta controls, and Turbo speed colormap. */
#include <playground.h>
#include <math.h>
#include <stdio.h>

enum { MAX_PTS = 1800 };

static float px[MAX_PTS], py[MAX_PTS], pz[MAX_PTS], pspd[MAX_PTS];
static PgVert3D segs[MAX_PTS * 2];
static int pt_count = 0;
static float lx = 0.1f, ly = 0.0f, lz = 0.0f;

static void reset_lorenz(void) {
    lx = 0.1f;
    ly = 0.0f;
    lz = 0.0f;
    pt_count = 0;
}

static void lorenz_deriv(float x, float y, float z, float s, float r, float b,
                         float *dx, float *dy, float *dz) {
    *dx = s * (y - x);
    *dy = x * (r - z) - y;
    *dz = x * y - b * z;
}

static void step_rk4(float dt, float s, float r, float b) {
    float k1x, k1y, k1z, k2x, k2y, k2z, k3x, k3y, k3z, k4x, k4y, k4z;
    lorenz_deriv(lx, ly, lz, s, r, b, &k1x, &k1y, &k1z);
    lorenz_deriv(lx + 0.5f * dt * k1x, ly + 0.5f * dt * k1y, lz + 0.5f * dt * k1z, s, r, b, &k2x, &k2y, &k2z);
    lorenz_deriv(lx + 0.5f * dt * k2x, ly + 0.5f * dt * k2y, lz + 0.5f * dt * k2z, s, r, b, &k3x, &k3y, &k3z);
    lorenz_deriv(lx + dt * k3x, ly + dt * k3y, lz + dt * k3z, s, r, b, &k4x, &k4y, &k4z);
    lx += (dt / 6.0f) * (k1x + 2.0f * k2x + 2.0f * k3x + k4x);
    ly += (dt / 6.0f) * (k1y + 2.0f * k2y + 2.0f * k3y + k4y);
    lz += (dt / 6.0f) * (k1z + 2.0f * k2z + 2.0f * k3z + k4z);
    float spd = sqrtf(k1x * k1x + k1y * k1y + k1z * k1z);
    if (pt_count < MAX_PTS) {
        px[pt_count] = lx;
        py[pt_count] = ly;
        pz[pt_count] = lz - 25.0f;
        pspd[pt_count] = spd;
        pt_count++;
    } else {
        for (int i = 1; i < MAX_PTS; i++) {
            px[i - 1] = px[i];
            py[i - 1] = py[i];
            pz[i - 1] = pz[i];
            pspd[i - 1] = pspd[i];
        }
        px[MAX_PTS - 1] = lx;
        py[MAX_PTS - 1] = ly;
        pz[MAX_PTS - 1] = lz - 25.0f;
        pspd[MAX_PTS - 1] = spd;
    }
}

int main(void) {
    pg_init(640, 480, "3D Lorenz Strange Attractor");
    reset_lorenz();
    for (int i = 0; i < 400; i++) step_rk4(0.006f, 10.0f, 28.0f, 2.6667f);

    float yaw = 0.6f, pitch = 0.35f, dist = 78.0f;
    float model[16], view[16], proj[16];
    pg_mat4_identity(model);

    while (pg_frame()) {
        float sigma = pg_slider_f("sigma", "sigma", 4.0f, 20.0f, 10.0f, 0.2f);
        float rho = pg_slider_f("rho", "rho", 10.0f, 45.0f, 28.0f, 0.5f);
        float beta = pg_slider_f("beta", "beta", 0.5f, 5.0f, 2.67f, 0.05f);
        int orbit = pg_checkbox("orbit", "Auto-Orbit", 1);
        int cmap = pg_select("cmap", "Palette", "Viridis,Plasma,Inferno,Turbo,Coolwarm,Gray", PG_CMAP_TURBO);
        if (pg_button("reset", "Reset")) reset_lorenz();

        float mx = 0.0f, my = 0.0f, dx = 0.0f, dy = 0.0f, wheel = 0.0f;
        uint32_t mb = 0;
        pg_mouse(&mx, &my, &mb);
        pg_mouse_delta(&dx, &dy, &wheel);
        if (mb & PG_MOUSE_LEFT) {
            yaw += dx * 0.008f;
            pitch += dy * 0.008f;
            if (pitch > 1.45f) pitch = 1.45f;
            if (pitch < -1.45f) pitch = -1.45f;
        } else if (orbit) {
            yaw += pg_dt() * 0.45f;
        }
        dist -= wheel * 4.0f;
        if (dist < 28.0f) dist = 28.0f;
        if (dist > 140.0f) dist = 140.0f;

        for (int i = 0; i < 8; i++) step_rk4(0.005f, sigma, rho, beta);

        pg_clear(PG_RGB(10, 13, 20));
        float cx = dist * cosf(pitch) * cosf(yaw);
        float cy = dist * sinf(pitch);
        float cz = dist * cosf(pitch) * sinf(yaw);
        pg_mat4_look_at(view, cx, cy, cz, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f, 0.0f);
        pg_mat4_perspective(proj, 0.9f, 640.0f / 480.0f, 0.5f, 400.0f);

        pg_3d_begin(view, proj);
        pg_3d_state(PG_3D_DEPTH_TEST | PG_3D_DEPTH_WRITE);
        pg_3d_material(PG_RGB(255, 255, 255), 0.0f, 1.0f, 0);

        /* Coordinate axes */
        PgVert3D axes[6] = {
            {-28, 0, 0, 0, 1, 0, 0, 0, PG_RGB(180, 60, 60)}, {28, 0, 0, 0, 1, 0, 0, 0, PG_RGB(180, 60, 60)},
            {0, -28, 0, 0, 1, 0, 0, 0, PG_RGB(60, 180, 90)}, {0, 28, 0, 0, 1, 0, 0, 0, PG_RGB(60, 180, 90)},
            {0, 0, -28, 0, 1, 0, 0, 0, PG_RGB(70, 120, 220)}, {0, 0, 28, 0, 1, 0, 0, 0, PG_RGB(70, 120, 220)},
        };
        pg_draw_verts_3d(axes, 6, model, PG_PRIM_LINES);

        /* Trajectory segments colored by phase-space speed */
        if (pt_count >= 2) {
            int nsegs = pt_count - 1;
            for (int i = 0; i < nsegs; i++) {
                uint32_t c0 = pg_colormap(pspd[i] / 260.0f, cmap);
                uint32_t c1 = pg_colormap(pspd[i + 1] / 260.0f, cmap);
                segs[i * 2] = (PgVert3D){ px[i], pz[i], py[i], 0, 1, 0, 0, 0, c0 };
                segs[i * 2 + 1] = (PgVert3D){ px[i + 1], pz[i + 1], py[i + 1], 0, 1, 0, 0, 0, c1 };
            }
            pg_draw_verts_3d(segs, nsegs * 2, model, PG_PRIM_LINES);
        }
        pg_3d_end();

        pg_plot_colorbar(606.0f, 48.0f, 16.0f, 160.0f, cmap, 0.0f, 260.0f, PG_RGB(220, 225, 235));
        char hud[96];
        snprintf(hud, sizeof(hud), "Lorenz 3D | drag to orbit, scroll to zoom | s=%.1f r=%.1f b=%.2f", sigma, rho, beta);
        pg_rect(10.0f, 10.0f, 520.0f, 24.0f, PG_RGBA(10, 14, 22, 195));
        pg_text(18.0f, 15.0f, 13.0f, PG_RGB(235, 240, 250), hud);
    }
    return 0;
}
