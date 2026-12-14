const pg = @import("playground");

const N: usize = 80;
var bx: [N]f32 = undefined;
var by: [N]f32 = undefined;
var bvx: [N]f32 = undefined;
var bvy: [N]f32 = undefined;
var rng: u32 = 2463534242;

fn frand() f32 {
    var x = rng;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    rng = x;
    return @as(f32, @floatFromInt(x & 0xFFFF)) / 65536.0;
}

fn scatter() void {
    for (0..N) |i| {
        bx[i] = 40.0 + frand() * 560.0;
        by[i] = 40.0 + frand() * 400.0;
        const a = frand() * 6.283185;
        bvx[i] = @cos(a) * 110.0;
        bvy[i] = @sin(a) * 110.0;
    }
}

pub fn main() void {
    _ = pg.init(640, 480, "2D Flocking Boids (Zig)");
    scatter();

    while (pg.frame()) {
        const sep_w = pg.pg_slider_f("sep", "Separation", 0.0, 3.0, 1.4, 0.1);
        const coh_w = pg.pg_slider_f("coh", "Cohesion", 0.0, 3.0, 1.0, 0.1);
        const max_spd = pg.pg_slider_f("spd", "Max Speed", 60.0, 260.0, 155.0, 5.0);
        if (pg.pg_button("scatter", "Scatter") != 0) scatter();

        var dt = pg.pg_dt();
        if (dt <= 0.0 or dt > 0.05) dt = 1.0 / 60.0;

        for (0..N) |i| {
            var sx: f32 = 0; var sy: f32 = 0;
            var ax: f32 = 0; var ay: f32 = 0;
            var cx: f32 = 0; var cy: f32 = 0;
            var cnt: i32 = 0;
            for (0..N) |j| {
                if (i == j) continue;
                const dx = bx[j] - bx[i];
                const dy = by[j] - by[i];
                const d2 = dx * dx + dy * dy;
                if (d2 < 2600.0 and d2 > 1.0) {
                    if (d2 < 480.0) {
                        const inv = 1.0 / @sqrt(d2);
                        sx -= dx * inv; sy -= dy * inv;
                    }
                    ax += bvx[j]; ay += bvy[j];
                    cx += bx[j]; cy += by[j];
                    cnt += 1;
                }
            }
            if (cnt > 0) {
                const invc = 1.0 / @as(f32, @floatFromInt(cnt));
                bvx[i] += ((ax * invc - bvx[i]) * 1.4 + (cx * invc - bx[i]) * (0.9 * coh_w) + sx * (55.0 * sep_w)) * dt;
                bvy[i] += ((ay * invc - bvy[i]) * 1.4 + (cy * invc - by[i]) * (0.9 * coh_w) + sy * (55.0 * sep_w)) * dt;
            }
            const spd = @sqrt(bvx[i] * bvx[i] + bvy[i] * bvy[i]);
            if (spd > max_spd) {
                bvx[i] *= max_spd / spd;
                bvy[i] *= max_spd / spd;
            }
        }

        pg.clear(pg.rgb(11, 15, 24));
        for (0..N) |i| {
            bx[i] += bvx[i] * dt;
            by[i] += bvy[i] * dt;
            if (bx[i] < 0.0) bx[i] += 640.0;
            if (bx[i] >= 640.0) bx[i] -= 640.0;
            if (by[i] < 0.0) by[i] += 480.0;
            if (by[i] >= 480.0) by[i] -= 480.0;
            const spd = @sqrt(bvx[i] * bvx[i] + bvy[i] * bvy[i]) + 0.001;
            const ca = bvx[i] / spd;
            const sa = bvy[i] / spd;
            const color = pg.colormap(@as(f32, @floatFromInt(i)) / @as(f32, N), pg.CMAP_TURBO);
            pg.tri(
                bx[i] + ca * 9.0, by[i] + sa * 9.0,
                bx[i] - ca * 6.0 - sa * 4.5, by[i] - sa * 6.0 + ca * 4.5,
                bx[i] - ca * 6.0 + sa * 4.5, by[i] - sa * 6.0 - ca * 4.5,
                color,
            );
        }
        pg.rect(10.0, 10.0, 340.0, 24.0, pg.rgba(10, 14, 22, 195));
        pg.text(18.0, 15.0, 13.0, pg.rgb(235, 240, 250), "2D Boids (Zig) | tune sliders below");
    }
}
