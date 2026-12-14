module lorenz_3d;
import playground;
import std::math;

const int MAX_PTS = 1200;
float[MAX_PTS] px;
float[MAX_PTS] py;
float[MAX_PTS] pz;
float[MAX_PTS] pspd;
PgVert3D[MAX_PTS * 2] segs;
int pt_count = 0;
float lx = 0.1f;
float ly = 0.0f;
float lz = 0.0f;

fn void reset_lorenz() {
    lx = 0.1f; ly = 0.0f; lz = 0.0f; pt_count = 0;
}

fn void step_lorenz(float dt, float s, float r, float b) {
    float dx = s * (ly - lx);
    float dy = lx * (r - lz) - ly;
    float dz = lx * ly - b * lz;
    lx += dx * dt;
    ly += dy * dt;
    lz += dz * dt;
    float spd = (float)math::sqrt((double)(dx * dx + dy * dy + dz * dz));
    if (pt_count < MAX_PTS) {
        px[pt_count] = lx; py[pt_count] = ly; pz[pt_count] = lz - 25.0f; pspd[pt_count] = spd;
        pt_count++;
    } else {
        for (int i = 1; i < MAX_PTS; i++) {
            px[i - 1] = px[i]; py[i - 1] = py[i]; pz[i - 1] = pz[i]; pspd[i - 1] = pspd[i];
        }
        px[MAX_PTS - 1] = lx; py[MAX_PTS - 1] = ly; pz[MAX_PTS - 1] = lz - 25.0f; pspd[MAX_PTS - 1] = spd;
    }
}

fn int main() {
    playground::init(640, 480, "3D Lorenz Strange Attractor (C3)");
    reset_lorenz();
    for (int i = 0; i < 350; i++) step_lorenz(0.005f, 10.0f, 28.0f, 2.6667f);

    float yaw = 0.6f;
    float pitch = 0.35f;
    float dist = 78.0f;
    float[16] model;
    float[16] view;
    float[16] proj;
    playground::mat4_identity(&model[0]);

    while (playground::frame() != 0) {
        float sigma = playground::slider_f("sigma", "sigma", 4.0f, 20.0f, 10.0f, 0.2f);
        float rho = playground::slider_f("rho", "rho", 10.0f, 45.0f, 28.0f, 0.5f);
        float beta = playground::slider_f("beta", "beta", 0.5f, 5.0f, 2.67f, 0.05f);
        int orbit = playground::checkbox("orbit", "Auto-Orbit", 1);
        int cmap = playground::select("cmap", "Palette", "Viridis,Plasma,Inferno,Turbo,Coolwarm,Gray", playground::CMAP_TURBO);
        if (playground::button("reset", "Reset") != 0) reset_lorenz();

        float mx = 0.0f; float my = 0.0f; float dx = 0.0f; float dy = 0.0f; float wheel = 0.0f;
        uint mb = 0;
        playground::mouse(&mx, &my, &mb);
        playground::mouse_delta(&dx, &dy, &wheel);
        if ((mb & playground::MOUSE_LEFT) != 0) {
            yaw += dx * 0.008f;
            pitch += dy * 0.008f;
            if (pitch > 1.45f) pitch = 1.45f;
            if (pitch < -1.45f) pitch = -1.45f;
        } else if (orbit != 0) {
            yaw += playground::dt() * 0.45f;
        }
        dist -= wheel * 4.0f;
        if (dist < 28.0f) dist = 28.0f;
        if (dist > 140.0f) dist = 140.0f;

        for (int i = 0; i < 8; i++) step_lorenz(0.004f, sigma, rho, beta);

        playground::clear(playground::rgb(10, 13, 20));
        float cx = dist * (float)math::cos((double)pitch) * (float)math::cos((double)yaw);
        float cy = dist * (float)math::sin((double)pitch);
        float cz = dist * (float)math::cos((double)pitch) * (float)math::sin((double)yaw);
        playground::mat4_look_at(&view[0], cx, cy, cz, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f, 0.0f);
        playground::mat4_perspective(&proj[0], 0.9f, 640.0f / 480.0f, 0.5f, 400.0f);

        playground::begin_3d(&view[0], &proj[0]);
        playground::state_3d(playground::D3_DEPTH_TEST | playground::D3_DEPTH_WRITE);
        playground::material_3d(playground::rgb(255, 255, 255), 0.0f, 1.0f, 0);
        if (pt_count >= 2) {
            int nsegs = pt_count - 1;
            for (int i = 0; i < nsegs; i++) {
                uint c0 = playground::colormap(pspd[i] / 260.0f, cmap);
                uint c1 = playground::colormap(pspd[i + 1] / 260.0f, cmap);
                segs[i * 2] = { px[i], pz[i], py[i], 0.0f, 1.0f, 0.0f, 0.0f, 0.0f, c0 };
                segs[i * 2 + 1] = { px[i + 1], pz[i + 1], py[i + 1], 0.0f, 1.0f, 0.0f, 0.0f, 0.0f, c1 };
            }
            playground::draw_verts_3d(&segs[0], nsegs * 2, &model[0], playground::PRIM_LINES);
        }
        playground::end_3d();

        playground::rect(10.0f, 10.0f, 390.0f, 24.0f, playground::rgba(10, 14, 22, 195));
        playground::text(18.0f, 15.0f, 13.0f, playground::rgb(235, 240, 250), "Lorenz 3D (C3) | drag to orbit, scroll to zoom");
    }
    return 0;
}
