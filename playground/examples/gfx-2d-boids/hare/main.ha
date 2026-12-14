use playground;

@symbol("sqrt") fn c_sqrt(x: f64) f64;
@symbol("cos") fn c_cos(x: f64) f64;
@symbol("sin") fn c_sin(x: f64) f64;
@symbol("atan2") fn c_atan2(y: f64, x: f64) f64;

def N: size = 80;
let bx: [N]f32 = [0.0...];
let by: [N]f32 = [0.0...];
let bvx: [N]f32 = [0.0...];
let bvy: [N]f32 = [0.0...];
let rng_state: u32 = 2463534242u32;

fn cstr(s: str) *const u8 = *(&s: **const u8);

fn frand() f32 = {
	let x = rng_state;
	x ^= x << 13;
	x ^= x >> 17;
	x ^= x << 5;
	rng_state = x;
	return (x & 0xFFFFu32): f32 / 65536.0f32;
};

fn scatter_boids() void = {
	for (let i: size = 0; i < N; i += 1) {
		bx[i] = 40.0f32 + frand() * 560.0f32;
		by[i] = 40.0f32 + frand() * 400.0f32;
		const a = frand(): f64 * 6.283185;
		bvx[i] = c_cos(a): f32 * 110.0f32;
		bvy[i] = c_sin(a): f32 * 110.0f32;
	};
};

export fn main() void = {
	playground::init(640, 480, cstr("2D Flocking Boids (Hare)\0"));
	scatter_boids();

	for (playground::frame() != 0) {
		const sep_w = playground::slider_f(cstr("sep\0"), cstr("Separation\0"), 0.0f32, 3.0f32, 1.4f32, 0.1f32);
		const coh_w = playground::slider_f(cstr("coh\0"), cstr("Cohesion\0"), 0.0f32, 3.0f32, 1.0f32, 0.1f32);
		const max_spd = playground::slider_f(cstr("spd\0"), cstr("Max Speed\0"), 60.0f32, 260.0f32, 155.0f32, 5.0f32);
		if (playground::button(cstr("scatter\0"), cstr("Scatter\0")) != 0) scatter_boids();

		let mx: f32 = 0.0f32;
		let my: f32 = 0.0f32;
		let mb: u32 = 0;
		playground::mouse(&mx, &my, &mb);
		let dt = playground::dt();
		if (dt <= 0.0f32 || dt > 0.05f32) dt = 0.01667f32;

		for (let i: size = 0; i < N; i += 1) {
			let sx = 0.0f32; let sy = 0.0f32;
			let ax = 0.0f32; let ay = 0.0f32;
			let cx = 0.0f32; let cy = 0.0f32;
			let cnt: i32 = 0;
			for (let j: size = 0; j < N; j += 1) {
				if (i == j) continue;
				const dx = bx[j] - bx[i];
				const dy = by[j] - by[i];
				const d2 = dx * dx + dy * dy;
				if (d2 < 2600.0f32 && d2 > 1.0f32) {
					if (d2 < 480.0f32) {
						const inv = 1.0f32 / c_sqrt(d2: f64): f32;
						sx -= dx * inv; sy -= dy * inv;
					};
					ax += bvx[j]; ay += bvy[j];
					cx += bx[j]; cy += by[j];
					cnt += 1;
				};
			};
			if (cnt > 0) {
				const invc = 1.0f32 / (cnt: f32);
				bvx[i] += ((ax * invc - bvx[i]) * 1.4f32 + (cx * invc - bx[i]) * (0.9f32 * coh_w) + sx * (55.0f32 * sep_w)) * dt;
				bvy[i] += ((ay * invc - bvy[i]) * 1.4f32 + (cy * invc - by[i]) * (0.9f32 * coh_w) + sy * (55.0f32 * sep_w)) * dt;
			};
			const spd = c_sqrt((bvx[i] * bvx[i] + bvy[i] * bvy[i]): f64): f32;
			if (spd > max_spd) {
				bvx[i] *= max_spd / spd;
				bvy[i] *= max_spd / spd;
			};
		};

		playground::clear(0x0B0F18FFu32);
		for (let i: size = 0; i < N; i += 1) {
			bx[i] += bvx[i] * dt;
			by[i] += bvy[i] * dt;
			if (bx[i] < 0.0f32) bx[i] += 640.0f32;
			if (bx[i] >= 640.0f32) bx[i] -= 640.0f32;
			if (by[i] < 0.0f32) by[i] += 480.0f32;
			if (by[i] >= 480.0f32) by[i] -= 480.0f32;
			const ang = c_atan2(bvy[i]: f64, bvx[i]: f64);
			const ca = c_cos(ang): f32;
			const sa = c_sin(ang): f32;
			playground::tri(
				bx[i] + ca * 9.0f32, by[i] + sa * 9.0f32,
				bx[i] - ca * 6.0f32 - sa * 4.5f32, by[i] - sa * 6.0f32 + ca * 4.5f32,
				bx[i] - ca * 6.0f32 + sa * 4.5f32, by[i] - sa * 6.0f32 - ca * 4.5f32,
				0x5CD6FFFFu32,
			);
		};
		playground::rect(10.0f32, 10.0f32, 340.0f32, 24.0f32, 0x0A0E16C0u32);
		playground::text(18.0f32, 15.0f32, 13.0f32, 0xEBF0FAFFu32, cstr("2D Boids (Hare) | tune sliders below\0"));
	};
};
