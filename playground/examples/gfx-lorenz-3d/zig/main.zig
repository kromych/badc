const pg = @import("playground");

const MAX_PTS: usize = 1200;
var px: [MAX_PTS]f32 = undefined;
var py: [MAX_PTS]f32 = undefined;
var pz: [MAX_PTS]f32 = undefined;
var pspd: [MAX_PTS]f32 = undefined;
var segs: [MAX_PTS * 2]pg.Vert3D = undefined;
var pt_count: usize = 0;
var lx: f32 = 0.1;
var ly: f32 = 0.0;
var lz: f32 = 0.0;

fn resetLorenz() void {
    lx = 0.1;
    ly = 0.0;
    lz = 0.0;
    pt_count = 0;
}

fn stepLorenz(dt: f32, s: f32, r: f32, b: f32) void {
    const dx = s * (ly - lx);
    const dy = lx * (r - lz) - ly;
    const dz = lx * ly - b * lz;
    lx += dx * dt;
    ly += dy * dt;
    lz += dz * dt;
    const spd = @sqrt(dx * dx + dy * dy + dz * dz);
    if (pt_count < MAX_PTS) {
        px[pt_count] = lx;
        py[pt_count] = ly;
        pz[pt_count] = lz - 25.0;
        pspd[pt_count] = spd;
        pt_count += 1;
    } else {
        for (1..MAX_PTS) |i| {
            px[i - 1] = px[i];
            py[i - 1] = py[i];
            pz[i - 1] = pz[i];
            pspd[i - 1] = pspd[i];
        }
        px[MAX_PTS - 1] = lx;
        py[MAX_PTS - 1] = ly;
        pz[MAX_PTS - 1] = lz - 25.0;
        pspd[MAX_PTS - 1] = spd;
    }
}

pub fn main() void {
    _ = pg.init(640, 480, "3D Lorenz Strange Attractor (Zig)");
    resetLorenz();
    for (0..350) |_| stepLorenz(0.005, 10.0, 28.0, 2.6667);

    var yaw: f32 = 0.6;
    var pitch: f32 = 0.35;
    var dist: f32 = 78.0;
    const model = pg.mat4Identity();

    while (pg.frame()) {
        const sigma = pg.pg_slider_f("sigma", "sigma", 4.0, 20.0, 10.0, 0.2);
        const rho = pg.pg_slider_f("rho", "rho", 10.0, 45.0, 28.0, 0.5);
        const beta = pg.pg_slider_f("beta", "beta", 0.5, 5.0, 2.67, 0.05);
        const orbit = pg.pg_checkbox("orbit", "Auto-Orbit", 1);
        const cmap = pg.pg_select("cmap", "Palette", "Viridis,Plasma,Inferno,Turbo,Coolwarm,Gray", pg.CMAP_TURBO);
        if (pg.pg_button("reset", "Reset") != 0) resetLorenz();

        var mx: f32 = 0;
        var my: f32 = 0;
        var dx: f32 = 0;
        var dy: f32 = 0;
        var wheel: f32 = 0;
        var mb: u32 = 0;
        pg.pg_mouse(&mx, &my, &mb);
        pg.pg_mouse_delta(&dx, &dy, &wheel);
        if ((mb & pg.MOUSE_LEFT) != 0) {
            yaw += dx * 0.008;
            pitch += dy * 0.008;
            if (pitch > 1.45) pitch = 1.45;
            if (pitch < -1.45) pitch = -1.45;
        } else if (orbit != 0) {
            yaw += pg.pg_dt() * 0.45;
        }
        dist -= wheel * 4.0;
        if (dist < 28.0) dist = 28.0;
        if (dist > 140.0) dist = 140.0;

        for (0..8) |_| stepLorenz(0.004, sigma, rho, beta);

        pg.clear(pg.rgb(10, 13, 20));
        const cx = dist * @cos(pitch) * @cos(yaw);
        const cy = dist * @sin(pitch);
        const cz = dist * @cos(pitch) * @sin(yaw);
        const view = pg.mat4LookAt(cx, cy, cz, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0);
        const proj = pg.mat4Perspective(0.9, 640.0 / 480.0, 0.5, 400.0);

        pg.pg_3d_begin(&view, &proj);
        pg.pg_3d_state(pg.D3_DEPTH_TEST | pg.D3_DEPTH_WRITE);
        pg.pg_3d_material(pg.rgb(255, 255, 255), 0.0, 1.0, 0);

        if (pt_count >= 2) {
            const nsegs = pt_count - 1;
            for (0..nsegs) |i| {
                const c0 = pg.colormap(pspd[i] / 260.0, cmap);
                const c1 = pg.colormap(pspd[i + 1] / 260.0, cmap);
                segs[i * 2] = .{ .x = px[i], .y = pz[i], .z = py[i], .nx = 0, .ny = 1, .nz = 0, .u = 0, .v = 0, .color = c0 };
                segs[i * 2 + 1] = .{ .x = px[i + 1], .y = pz[i + 1], .z = py[i + 1], .nx = 0, .ny = 1, .nz = 0, .u = 0, .v = 0, .color = c1 };
            }
            pg.pg_draw_verts_3d(&segs, @intCast(nsegs * 2), &model, pg.PRIM_LINES);
        }
        pg.pg_3d_end();

        pg.rect(10.0, 10.0, 390.0, 24.0, pg.rgba(10, 14, 22, 195));
        pg.text(18.0, 15.0, 13.0, pg.rgb(235, 240, 250), "Lorenz 3D (Zig) | drag to orbit, scroll to zoom");
    }
}
