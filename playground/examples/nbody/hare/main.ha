// N-body: the Sun and the four outer planets in heliocentric units (AU,
// years, solar masses scaled by 4*pi^2), advanced by a symplectic Euler
// step of dt = 0.01 once the Sun's velocity cancels the system's momentum.
// The total energy is printed before and after; the integrator keeps it
// to the decimals shown. Hare's standard library is not bundled: sqrt
// and putchar come from the C library.
@symbol("putchar") fn putchar(c: int) int;
@symbol("sqrt") fn sqrt(x: f64) f64;

def STEPS: int = 20000;
def PI: f64 = 3.141592653589793;
def SOLAR_MASS: f64 = 4.0 * PI * PI;
def DAYS_PER_YEAR: f64 = 365.24;

type body = struct {
	x: f64, y: f64, z: f64,
	vx: f64, vy: f64, vz: f64,
	mass: f64,
};

let bodies: [5]body = [
	body { mass = SOLAR_MASS, ... },
	body {
		x = 4.84143144246472090e+00, y = -1.16032004402742839e+00, z = -1.03622044471123109e-01,
		vx = 1.66007664274403694e-03 * DAYS_PER_YEAR, vy = 7.69901118419740425e-03 * DAYS_PER_YEAR,
		vz = -6.90460016972063023e-05 * DAYS_PER_YEAR, mass = 9.54791938424326609e-04 * SOLAR_MASS,
	},
	body {
		x = 8.34336671824457987e+00, y = 4.12479856412430479e+00, z = -4.03523417114321381e-01,
		vx = -2.76742510726862411e-03 * DAYS_PER_YEAR, vy = 4.99852801234917238e-03 * DAYS_PER_YEAR,
		vz = 2.30417297573763929e-05 * DAYS_PER_YEAR, mass = 2.85885980666130812e-04 * SOLAR_MASS,
	},
	body {
		x = 1.28943695621391310e+01, y = -1.51111514016986312e+01, z = -2.23307578892655734e-01,
		vx = 2.96460137564761618e-03 * DAYS_PER_YEAR, vy = 2.37847173959480950e-03 * DAYS_PER_YEAR,
		vz = -2.96589568540237556e-05 * DAYS_PER_YEAR, mass = 4.36624404335156298e-05 * SOLAR_MASS,
	},
	body {
		x = 1.53796971148509165e+01, y = -2.59193146099879641e+01, z = 1.79258772950371181e-01,
		vx = 2.68067772490389322e-03 * DAYS_PER_YEAR, vy = 1.62824170038242295e-03 * DAYS_PER_YEAR,
		vz = -9.51592254519715870e-05 * DAYS_PER_YEAR, mass = 5.15138902046611451e-05 * SOLAR_MASS,
	},
];

fn print(s: str) void = {
	const b = *(&s: *[]u8);
	for (let i = 0z; i < len(b); i += 1) {
		putchar(b[i]: int);
	};
};

fn printu(n: u64) void = {
	if (n >= 10) printu(n / 10);
	putchar('0': int + (n % 10): int);
};

// x with nine decimals, rounded to the nearest last digit.
fn print_fixed9(x: f64) void = {
	if (x < 0.0) {
		print("-");
		x = -x;
	};
	const v = (x * 1.0e9 + 0.5): u64;
	printu(v / 1000000000);
	print(".");
	let frac = v % 1000000000;
	for (let scale = 100000000u64; scale > 0; scale /= 10) {
		putchar('0': int + (frac / scale): int);
		frac %= scale;
	};
};

fn offset_momentum() void = {
	let px = 0.0, py = 0.0, pz = 0.0;
	for (let i = 0z; i < len(bodies); i += 1) {
		px += bodies[i].vx * bodies[i].mass;
		py += bodies[i].vy * bodies[i].mass;
		pz += bodies[i].vz * bodies[i].mass;
	};
	bodies[0].vx = -px / SOLAR_MASS;
	bodies[0].vy = -py / SOLAR_MASS;
	bodies[0].vz = -pz / SOLAR_MASS;
};

fn energy() f64 = {
	let e = 0.0;
	for (let i = 0z; i < len(bodies); i += 1) {
		const b = &bodies[i];
		e += 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy + b.vz * b.vz);
		for (let j = i + 1; j < len(bodies); j += 1) {
			const dx = b.x - bodies[j].x;
			const dy = b.y - bodies[j].y;
			const dz = b.z - bodies[j].z;
			e -= b.mass * bodies[j].mass / sqrt(dx * dx + dy * dy + dz * dz);
		};
	};
	return e;
};

fn advance(dt: f64) void = {
	for (let i = 0z; i < len(bodies); i += 1) {
		const bi = &bodies[i];
		for (let j = i + 1; j < len(bodies); j += 1) {
			const bj = &bodies[j];
			const dx = bi.x - bj.x;
			const dy = bi.y - bj.y;
			const dz = bi.z - bj.z;
			const d2 = dx * dx + dy * dy + dz * dz;
			const mag = dt / (d2 * sqrt(d2));
			const mi = bi.mass * mag;
			const mj = bj.mass * mag;
			bi.vx -= dx * mj;
			bi.vy -= dy * mj;
			bi.vz -= dz * mj;
			bj.vx += dx * mi;
			bj.vy += dy * mi;
			bj.vz += dz * mi;
		};
	};
	for (let i = 0z; i < len(bodies); i += 1) {
		bodies[i].x += dt * bodies[i].vx;
		bodies[i].y += dt * bodies[i].vy;
		bodies[i].z += dt * bodies[i].vz;
	};
};

export fn main() void = {
	offset_momentum();
	print("energy before: ");
	print_fixed9(energy());
	print("\n");
	for (let s = 0; s < STEPS; s += 1) advance(0.01);
	print("energy after ");
	printu(STEPS: u64);
	print(" steps: ");
	print_fixed9(energy());
	print("\n");
};
