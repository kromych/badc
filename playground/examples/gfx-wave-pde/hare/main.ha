use playground;

@symbol("exp") fn c_exp(x: f64) f64;

def GW: size = 128;
def GH: size = 96;

let u_prev: [GH][GW]f32 = [[0.0... ]...];
let u_curr: [GH][GW]f32 = [[0.0... ]...];
let u_next: [GH][GW]f32 = [[0.0... ]...];
let pixels: [GH * GW]u32 = [0...];

fn cstr(s: str) *const u8 = *(&s: **const u8);

fn pack_rgb(r: i32, g: i32, b: i32) u32 = {
	const rr = (if (r < 0) 0 else if (r > 255) 255 else r): u32;
	const gg = (if (g < 0) 0 else if (g > 255) 255 else g): u32;
	const bb = (if (b < 0) 0 else if (b > 255) 255 else b): u32;
	return 0xFF000000u32 | (bb << 16) | (gg << 8) | rr;
};

fn coolwarm_px(t: f32) u32 = {
	const u = if (t < 0.0) 0.0f32 else if (t > 1.0) 1.0f32 else t;
	if (u < 0.5) {
		const f = u * 2.0f32;
		return pack_rgb((59.0f32 + 162.0f32 * f): i32, (76.0f32 + 145.0f32 * f): i32, (192.0f32 + 29.0f32 * f): i32);
	};
	const f = (u - 0.5f32) * 2.0f32;
	return pack_rgb((221.0f32 - 41.0f32 * f): i32, (221.0f32 - 217.0f32 * f): i32, (221.0f32 - 183.0f32 * f): i32);
};

fn drop_ripple(cx: i32, cy: i32, amp: f32) void = {
	for (let y = cy - 6; y <= cy + 6; y += 1) {
		if (y <= 1 || y >= (GH: i32) - 2) continue;
		for (let x = cx - 6; x <= cx + 6; x += 1) {
			if (x <= 1 || x >= (GW: i32) - 2) continue;
			const dx = (x - cx): f64;
			const dy = (y - cy): f64;
			const g = (amp: f64 * c_exp(-(dx * dx + dy * dy) / 7.5)): f32;
			u_curr[y: size][x: size] += g;
			u_prev[y: size][x: size] += g * 0.92f32;
		};
	};
};

fn reset_field() void = {
	for (let y: size = 0; y < GH; y += 1) {
		for (let x: size = 0; x < GW; x += 1) {
			u_prev[y][x] = 0.0f32;
			u_curr[y][x] = 0.0f32;
			u_next[y][x] = 0.0f32;
		};
	};
	drop_ripple((GW / 3): i32, (GH / 2): i32, 1.35f32);
	drop_ripple((2 * GW / 3): i32, (GH / 2): i32, -1.35f32);
};

export fn main() void = {
	playground::init(640, 480, cstr("2D Wave Equation PDE (Hare)\0"));
	reset_field();

	let frame: i32 = 0;
	for (playground::frame() != 0) {
		const c = playground::slider_f(cstr("speed\0"), cstr("Wave c\0"), 0.10f32, 0.65f32, 0.44f32, 0.01f32);
		const damp = playground::slider_f(cstr("damp\0"), cstr("Damping\0"), 0.960f32, 0.999f32, 0.992f32, 0.001f32);
		if (playground::button(cstr("drop\0"), cstr("Drop Wave\0")) != 0) {
			drop_ripple(20 + ((frame * 37) % ((GW: i32) - 40)), 18 + ((frame * 53) % ((GH: i32) - 36)), 1.4f32);
		};
		if (playground::button(cstr("reset\0"), cstr("Reset\0")) != 0) {
			reset_field();
		};

		let mx: f32 = 0.0f32;
		let my: f32 = 0.0f32;
		let mb: u32 = 0;
		playground::mouse(&mx, &my, &mb);
		if ((mb & playground::MOUSE_LEFT) != 0) {
			drop_ripple((mx * (GW: f32) / 640.0f32): i32, (my * (GH: f32) / 480.0f32): i32, 0.85f32);
		};

		const c2 = c * c;
		for (let step = 0; step < 2; step += 1) {
			for (let y: size = 1; y < GH - 1; y += 1) {
				for (let x: size = 1; x < GW - 1; x += 1) {
					const lap = u_curr[y][x - 1] + u_curr[y][x + 1]
						+ u_curr[y - 1][x] + u_curr[y + 1][x] - 4.0f32 * u_curr[y][x];
					u_next[y][x] = (2.0f32 * u_curr[y][x] - u_prev[y][x] + c2 * lap) * damp;
				};
			};
			for (let y: size = 0; y < GH; y += 1) {
				for (let x: size = 0; x < GW; x += 1) {
					u_prev[y][x] = u_curr[y][x];
					u_curr[y][x] = u_next[y][x];
				};
			};
		};

		for (let y: size = 0; y < GH; y += 1) {
			for (let x: size = 0; x < GW; x += 1) {
				pixels[y * GW + x] = coolwarm_px(0.5f32 + u_curr[y][x] * 0.75f32);
			};
		};

		playground::clear(0x0C1018FFu32);
		playground::blit_ex(&pixels[0]: *const opaque, GW: i32, GH: i32, 0, playground::PIXFMT_RGBA8, 0.0f32, 0.0f32, 640.0f32, 480.0f32, playground::FILTER_LINEAR);
		playground::rect(10.0f32, 10.0f32, 370.0f32, 24.0f32, 0x0A0E16BEu32);
		playground::text(18.0f32, 15.0f32, 13.0f32, 0xEBF0FAFFu32, cstr("2D Wave PDE (Hare) | click to inject ripples\0"));
		frame += 1;
	};
};
