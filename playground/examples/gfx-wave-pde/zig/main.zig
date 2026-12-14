const pg = @import("playground");

const GW: usize = 128;
const GH: usize = 96;

var u_prev: [GH][GW]f32 = undefined;
var u_curr: [GH][GW]f32 = undefined;
var u_next: [GH][GW]f32 = undefined;
var pixels: [GH * GW]u32 = undefined;

fn dropRipple(cx: i32, cy: i32, amp: f32) void {
    var y: i32 = cy - 6;
    while (y <= cy + 6) : (y += 1) {
        if (y <= 1 or y >= @as(i32, GH) - 2) continue;
        var x: i32 = cx - 6;
        while (x <= cx + 6) : (x += 1) {
            if (x <= 1 or x >= @as(i32, GW) - 2) continue;
            const dx: f32 = @floatFromInt(x - cx);
            const dy: f32 = @floatFromInt(y - cy);
            const g = amp * @exp(-(dx * dx + dy * dy) / 7.5);
            const uy: usize = @intCast(y);
            const ux: usize = @intCast(x);
            u_curr[uy][ux] += g;
            u_prev[uy][ux] += g * 0.92;
        }
    }
}

fn resetField() void {
    for (0..GH) |y| {
        for (0..GW) |x| {
            u_prev[y][x] = 0.0;
            u_curr[y][x] = 0.0;
            u_next[y][x] = 0.0;
        }
    }
    dropRipple(@intCast(GW / 3), @intCast(GH / 2), 1.35);
    dropRipple(@intCast(2 * GW / 3), @intCast(GH / 2), -1.35);
}

pub fn main() void {
    _ = pg.init(640, 480, "2D Wave Equation PDE (Zig)");
    resetField();

    var frame: i32 = 0;
    while (pg.frame()) {
        const c = pg.pg_slider_f("speed", "Wave c", 0.10, 0.65, 0.44, 0.01);
        const damp = pg.pg_slider_f("damp", "Damping", 0.960, 0.999, 0.992, 0.001);
        const cmap = pg.pg_select("cmap", "Colormap", "Viridis,Plasma,Inferno,Turbo,Coolwarm,Gray", pg.CMAP_COOLWARM);
        if (pg.pg_button("drop", "Drop Wave") != 0) {
            const rx = 20 + @mod(frame * 37, @as(i32, GW) - 40);
            const ry = 18 + @mod(frame * 53, @as(i32, GH) - 36);
            dropRipple(rx, ry, 1.4);
        }
        if (pg.pg_button("reset", "Reset") != 0) resetField();

        var mx: f32 = 0;
        var my: f32 = 0;
        var mb: u32 = 0;
        pg.pg_mouse(&mx, &my, &mb);
        if ((mb & pg.MOUSE_LEFT) != 0) {
            const gx: i32 = @intFromFloat(mx * @as(f32, GW) / 640.0);
            const gy: i32 = @intFromFloat(my * @as(f32, GH) / 480.0);
            dropRipple(gx, gy, 0.85);
        }

        const c2 = c * c;
        for (0..2) |_| {
            for (1..GH - 1) |y| {
                for (1..GW - 1) |x| {
                    const lap = u_curr[y][x - 1] + u_curr[y][x + 1] +
                        u_curr[y - 1][x] + u_curr[y + 1][x] - 4.0 * u_curr[y][x];
                    u_next[y][x] = (2.0 * u_curr[y][x] - u_prev[y][x] + c2 * lap) * damp;
                }
            }
            for (0..GH) |y| {
                for (0..GW) |x| {
                    u_prev[y][x] = u_curr[y][x];
                    u_curr[y][x] = u_next[y][x];
                }
            }
        }

        for (0..GH) |y| {
            for (0..GW) |x| {
                const t = 0.5 + u_curr[y][x] * 0.75;
                pixels[y * GW + x] = pg.packRgba(pg.colormap(t, cmap));
            }
        }

        pg.clear(pg.rgb(12, 16, 24));
        pg.pg_blit_ex(&pixels[0], GW, GH, 0, pg.PIXFMT_RGBA8, 0.0, 0.0, 640.0, 480.0, pg.FILTER_LINEAR);
        pg.rect(10.0, 10.0, 360.0, 24.0, pg.rgba(10, 14, 22, 190));
        pg.text(18.0, 15.0, 13.0, pg.rgb(235, 240, 250), "2D Wave PDE (Zig) | click to inject ripples");
        frame += 1;
    }
}
