@symbol("sqrt") fn sqrt(x: f64) f64;
@symbol("fabs") fn fabs(x: f64) f64;
@symbol("sin") fn sin(x: f64) f64;
@symbol("cos") fn cos(x: f64) f64;
@symbol("pow") fn pow(x: f64, y: f64) f64;
@symbol("exp") fn exp(x: f64) f64;
@symbol("erf") fn erf(x: f64) f64;

def PI: f64 = 3.1415926535897932384626433832795;
def ANG_TO_BOHR: f64 = 1.8897261254578281;
def HA_TO_EV: f64 = 27.211386245988;

def NAO: int = 13;
def NOCC: int = 5;
def NVIRT: int = NAO - NOCC;
def NCIS: int = NOCC * NVIRT;
def MAX_PRIM: int = 6;

type cgto = struct {
	cx: f64, cy: f64, cz: f64,
	lx: int, ly: int, lz: int,
	nprim: int,
	alpha: [MAX_PRIM]f64,
	coef: [MAX_PRIM]f64,
};

fn double_fact(n: int) f64 = {
	let r = 1.0;
	for (let k = n; k > 1; k -= 2) r *= k: f64;
	return r;
};

fn prim_norm(a: f64, lx: int, ly: int, lz: int) f64 = {
	const p = pow(2.0 * a / PI, 0.75);
	const num = pow(4.0 * a, 0.5 * (lx + ly + lz): f64);
	const den = sqrt(double_fact(2 * lx - 1) * double_fact(2 * ly - 1) * double_fact(2 * lz - 1));
	return p * num / den;
};

fn init_cgto(g: *cgto, cx: f64, cy: f64, cz: f64, lx: int, ly: int, lz: int, nprim: int,
	alpha: *[*]f64, coef: *[*]f64) void = {
	g.cx = cx;
	g.cy = cy;
	g.cz = cz;
	g.lx = lx;
	g.ly = ly;
	g.lz = lz;
	g.nprim = nprim;
	for (let i = 0; i < nprim; i += 1) {
		g.alpha[i] = alpha[i];
		g.coef[i] = coef[i] * prim_norm(alpha[i], lx, ly, lz);
	};
};

// Standard Hehre-Ditchfield-Pople 6-31G basis for O and H.
fn build_h2o_631g(r_bohr: f64, theta_rad: f64, nuc_pos: *[3][3]f64,
	nuc_q: *[3]f64, basis: *[NAO]cgto) void = {
	const o1s_a: [6]f64 = [
		5484.671660, 825.2349460, 188.0469580,
		52.96450000, 16.89757040, 5.799635340
	];
	const o1s_c: [6]f64 = [
		0.001831074430, 0.01395017220, 0.06844507810,
		0.2327143360,   0.4701928980,  0.3585208530
	];
	const o2sp_a: [3]f64 = [15.53961625, 3.599933586, 1.013761750];
	const o2s_c: [3]f64 = [-0.1107775495, -0.1480262627, 1.130767015];
	const o2p_c: [3]f64 = [0.07087426823, 0.3397528391, 0.7271585773];
	const o3sp_a: [1]f64 = [0.2700058226];
	const unit_c: [1]f64 = [1.0];

	const h1s_a: [3]f64 = [18.73113696, 2.825394365, 0.6401216923];
	const h1s_c: [3]f64 = [0.03349460434, 0.2347269535, 0.8137573261];
	const h2s_a: [1]f64 = [0.1612777588];

	const hy = r_bohr * sin(0.5 * theta_rad);
	const hz = r_bohr * cos(0.5 * theta_rad);

	nuc_pos[0][0] = 0.0; nuc_pos[0][1] = 0.0; nuc_pos[0][2] = 0.0; nuc_q[0] = 8.0;
	nuc_pos[1][0] = 0.0; nuc_pos[1][1] =  hy; nuc_pos[1][2] =  hz; nuc_q[1] = 1.0;
	nuc_pos[2][0] = 0.0; nuc_pos[2][1] = -hy; nuc_pos[2][2] =  hz; nuc_q[2] = 1.0;

	// Oxygen: 1s, 2s, 2px, 2py, 2pz, 2s', 2px', 2py', 2pz'
	init_cgto(&basis[0], 0.0, 0.0, 0.0, 0, 0, 0, 6, &o1s_a: *[*]f64, &o1s_c: *[*]f64);
	init_cgto(&basis[1], 0.0, 0.0, 0.0, 0, 0, 0, 3, &o2sp_a: *[*]f64, &o2s_c: *[*]f64);
	init_cgto(&basis[2], 0.0, 0.0, 0.0, 1, 0, 0, 3, &o2sp_a: *[*]f64, &o2p_c: *[*]f64);
	init_cgto(&basis[3], 0.0, 0.0, 0.0, 0, 1, 0, 3, &o2sp_a: *[*]f64, &o2p_c: *[*]f64);
	init_cgto(&basis[4], 0.0, 0.0, 0.0, 0, 0, 1, 3, &o2sp_a: *[*]f64, &o2p_c: *[*]f64);
	init_cgto(&basis[5], 0.0, 0.0, 0.0, 0, 0, 0, 1, &o3sp_a: *[*]f64, &unit_c: *[*]f64);
	init_cgto(&basis[6], 0.0, 0.0, 0.0, 1, 0, 0, 1, &o3sp_a: *[*]f64, &unit_c: *[*]f64);
	init_cgto(&basis[7], 0.0, 0.0, 0.0, 0, 1, 0, 1, &o3sp_a: *[*]f64, &unit_c: *[*]f64);
	init_cgto(&basis[8], 0.0, 0.0, 0.0, 0, 0, 1, 1, &o3sp_a: *[*]f64, &unit_c: *[*]f64);
	// H1 and H2: 1s, 1s'
	init_cgto(&basis[9], 0.0,  hy, hz, 0, 0, 0, 3, &h1s_a: *[*]f64, &h1s_c: *[*]f64);
	init_cgto(&basis[10], 0.0,  hy, hz, 0, 0, 0, 1, &h2s_a: *[*]f64, &unit_c: *[*]f64);
	init_cgto(&basis[11], 0.0, -hy, hz, 0, 0, 0, 3, &h1s_a: *[*]f64, &h1s_c: *[*]f64);
	init_cgto(&basis[12], 0.0, -hy, hz, 0, 0, 0, 1, &h2s_a: *[*]f64, &unit_c: *[*]f64);
};

// Boys function F_0(T)..F_mmax(T) for mmax <= 4.
fn boys_eval(mmax: int, T: f64, F: *[5]f64) void = {
	if (T < 1e-7) {
		for (let m = 0; m <= mmax; m += 1) {
			F[m] = 1.0 / (2 * m + 1): f64 - T / (2 * m + 3): f64
				+ 0.5 * T * T / (2 * m + 5): f64;
		};
		return;
	};
	const exp_mT = exp(-T);
	if (T > 25.0) {
		const inv2T = 0.5 / T;
		F[0] = 0.5 * sqrt(PI / T) * erf(sqrt(T));
		for (let m = 0; m < mmax; m += 1) {
			F[m + 1] = ((2 * m + 1): f64 * F[m] - exp_mT) * inv2T;
		};
		return;
	};
	// Downward recursion from converged series at m = mmax + 12.
	const mtop = mmax + 12;
	let term = 1.0 / (2 * mtop + 1): f64;
	let sum = term;
	for (let k = 1; k < 40; k += 1) {
		term *= (2.0 * T) / (2 * mtop + 2 * k + 1): f64;
		sum += term;
		if (term < 1e-16 * sum) break;
	};
	let fm = exp_mT * sum;
	for (let m = mtop; m > 0; m -= 1) {
		if (m <= mmax) F[m] = fm;
		fm = (2.0 * T * fm + exp_mT) / (2 * m - 1): f64;
	};
	F[0] = fm;
};

// 1D McMurchie-Davidson Hermite expansion E[t] for i, j in {0, 1, 2, 3}.
fn hermite_e(i: int, j: int, t: int, Qx: f64, a: f64, b: f64) f64 = {
	if (t < 0 || t > i + j) return 0.0;
	const p = a + b;
	const q = a * b / p;
	if (i == 0 && j == 0) {
		return exp(-q * Qx * Qx);
	};
	if (j == 0) {
		return (1.0 / (2.0 * p)) * hermite_e(i - 1, 0, t - 1, Qx, a, b)
			- (q * Qx / a) * hermite_e(i - 1, 0, t, Qx, a, b)
			+ (t + 1): f64 * hermite_e(i - 1, 0, t + 1, Qx, a, b);
	};
	return (1.0 / (2.0 * p)) * hermite_e(i, j - 1, t - 1, Qx, a, b)
		+ (q * Qx / b) * hermite_e(i, j - 1, t, Qx, a, b)
		+ (t + 1): f64 * hermite_e(i, j - 1, t + 1, Qx, a, b);
};

// Hermite Coulomb integral R_{t,u,v}^n(p, PCx, PCy, PCz) for t+u+v+n <= 4.
fn hermite_r(t: int, u: int, v: int, n: int, p: f64,
	PCx: f64, PCy: f64, PCz: f64, F: *[5]f64) f64 = {
	if (t == 0 && u == 0 && v == 0) {
		let scale = 1.0;
		for (let k = 0; k < n; k += 1) scale *= -2.0 * p;
		return scale * F[n];
	};
	if (t > 0) {
		let r = PCx * hermite_r(t - 1, u, v, n + 1, p, PCx, PCy, PCz, F);
		if (t > 1) r += (t - 1): f64 * hermite_r(t - 2, u, v, n + 1, p, PCx, PCy, PCz, F);
		return r;
	};
	if (u > 0) {
		let r = PCy * hermite_r(0, u - 1, v, n + 1, p, PCx, PCy, PCz, F);
		if (u > 1) r += (u - 1): f64 * hermite_r(0, u - 2, v, n + 1, p, PCx, PCy, PCz, F);
		return r;
	};
	let r = PCz * hermite_r(0, 0, v - 1, n + 1, p, PCx, PCy, PCz, F);
	if (v > 1) r += (v - 1): f64 * hermite_r(0, 0, v - 2, n + 1, p, PCx, PCy, PCz, F);
	return r;
};

fn prim_overlap(a: f64, ax: f64, ay: f64, az: f64, la: int, ma: int, na: int,
	b: f64, bx: f64, by: f64, bz: f64, lb: int, mb: int, nb: int) f64 = {
	const p = a + b;
	const sx = hermite_e(la, lb, 0, ax - bx, a, b);
	const sy = hermite_e(ma, mb, 0, ay - by, a, b);
	const sz = hermite_e(na, nb, 0, az - bz, a, b);
	return pow(PI / p, 1.5) * sx * sy * sz;
};

fn prim_kinetic(a: f64, ax: f64, ay: f64, az: f64, la: int, ma: int, na: int,
	b: f64, bx: f64, by: f64, bz: f64, lb: int, mb: int, nb: int) f64 = {
	const t0 = b * (2 * (lb + mb + nb) + 3): f64
		* prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb, mb, nb);
	const t1 = -2.0 * b * b * (
		prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb + 2, mb, nb) +
		prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb, mb + 2, nb) +
		prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb, mb, nb + 2));
	let t2 = 0.0;
	if (lb >= 2) t2 += (lb * (lb - 1)): f64
		* prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb - 2, mb, nb);
	if (mb >= 2) t2 += (mb * (mb - 1)): f64
		* prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb, mb - 2, nb);
	if (nb >= 2) t2 += (nb * (nb - 1)): f64
		* prim_overlap(a, ax, ay, az, la, ma, na, b, bx, by, bz, lb, mb, nb - 2);
	return t0 + t1 - 0.5 * t2;
};

fn prim_nuc(a: f64, ax: f64, ay: f64, az: f64, la: int, ma: int, na: int,
	b: f64, bx: f64, by: f64, bz: f64, lb: int, mb: int, nb: int,
	cx: f64, cy: f64, cz: f64) f64 = {
	const p = a + b;
	const px = (a * ax + b * bx) / p;
	const py = (a * ay + b * by) / p;
	const pz = (a * az + b * bz) / p;
	const PCx = px - cx, PCy = py - cy, PCz = pz - cz;
	const T = p * (PCx * PCx + PCy * PCy + PCz * PCz);
	const mmax = la + lb + ma + mb + na + nb;
	let F: [5]f64 = [0.0...];
	boys_eval(mmax, T, &F);

	let ex: [3]f64 = [0.0...];
	let ey: [3]f64 = [0.0...];
	let ez: [3]f64 = [0.0...];
	for (let t = 0; t <= la + lb; t += 1) ex[t] = hermite_e(la, lb, t, ax - bx, a, b);
	for (let u = 0; u <= ma + mb; u += 1) ey[u] = hermite_e(ma, mb, u, ay - by, a, b);
	for (let v = 0; v <= na + nb; v += 1) ez[v] = hermite_e(na, nb, v, az - bz, a, b);

	let val = 0.0;
	for (let t = 0; t <= la + lb; t += 1) {
		for (let u = 0; u <= ma + mb; u += 1) {
			for (let v = 0; v <= na + nb; v += 1) {
				val += ex[t] * ey[u] * ez[v]
					* hermite_r(t, u, v, 0, p, PCx, PCy, PCz, &F);
			};
		};
	};
	return (2.0 * PI / p) * val;
};

fn prim_eri(ga: *cgto, ia: int, gb: *cgto, ib: int,
	gc: *cgto, ic: int, gd: *cgto, id: int) f64 = {
	const a = ga.alpha[ia], b = gb.alpha[ib];
	const c = gc.alpha[ic], d = gd.alpha[id];
	const p = a + b, q = c + d;
	const alpha = p * q / (p + q);

	const px = (a * ga.cx + b * gb.cx) / p;
	const py = (a * ga.cy + b * gb.cy) / p;
	const pz = (a * ga.cz + b * gb.cz) / p;
	const qx = (c * gc.cx + d * gd.cx) / q;
	const qy = (c * gc.cy + d * gd.cy) / q;
	const qz = (c * gc.cz + d * gd.cz) / q;
	const PQx = px - qx, PQy = py - qy, PQz = pz - qz;
	const T = alpha * (PQx * PQx + PQy * PQy + PQz * PQz);

	const la = ga.lx, ma = ga.ly, na = ga.lz;
	const lb = gb.lx, mb = gb.ly, nb = gb.lz;
	const lc = gc.lx, mc = gc.ly, nc = gc.lz;
	const ld = gd.lx, md = gd.ly, nd = gd.lz;
	const tmax = la + lb, umax = ma + mb, vmax = na + nb;
	const tau_max = lc + ld, nu_max = mc + md, phi_max = nc + nd;
	const mmax = tmax + umax + vmax + tau_max + nu_max + phi_max;

	let F: [5]f64 = [0.0...];
	boys_eval(mmax, T, &F);

	let ex1: [3]f64 = [0.0...];
	let ey1: [3]f64 = [0.0...];
	let ez1: [3]f64 = [0.0...];
	let ex2: [3]f64 = [0.0...];
	let ey2: [3]f64 = [0.0...];
	let ez2: [3]f64 = [0.0...];
	for (let t = 0; t <= tmax; t += 1) ex1[t] = hermite_e(la, lb, t, ga.cx - gb.cx, a, b);
	for (let u = 0; u <= umax; u += 1) ey1[u] = hermite_e(ma, mb, u, ga.cy - gb.cy, a, b);
	for (let v = 0; v <= vmax; v += 1) ez1[v] = hermite_e(na, nb, v, ga.cz - gb.cz, a, b);
	for (let t = 0; t <= tau_max; t += 1) ex2[t] = hermite_e(lc, ld, t, gc.cx - gd.cx, c, d);
	for (let u = 0; u <= nu_max; u += 1)  ey2[u] = hermite_e(mc, md, u, gc.cy - gd.cy, c, d);
	for (let v = 0; v <= phi_max; v += 1) ez2[v] = hermite_e(nc, nd, v, gc.cz - gd.cz, c, d);

	let val = 0.0;
	for (let t = 0; t <= tmax; t += 1) {
		for (let u = 0; u <= umax; u += 1) {
			for (let v = 0; v <= vmax; v += 1) {
				const e1 = ex1[t] * ey1[u] * ez1[v];
				if (e1 == 0.0) continue;
				for (let tau = 0; tau <= tau_max; tau += 1) {
					for (let nu = 0; nu <= nu_max; nu += 1) {
						for (let phi = 0; phi <= phi_max; phi += 1) {
							const e2 = ex2[tau] * ey2[nu] * ez2[phi];
							if (e2 == 0.0) continue;
							const sign = if (((tau + nu + phi) & 1) != 0) -1.0 else 1.0;
							val += sign * e1 * e2
								* hermite_r(t + tau, u + nu, v + phi, 0,
									alpha, PQx, PQy, PQz, &F);
						};
					};
				};
			};
		};
	};
	return (2.0 * pow(PI, 2.5) / (p * q * sqrt(p + q))) * val;
};

fn contracted_eri(a: *cgto, b: *cgto, c: *cgto, d: *cgto) f64 = {
	let sum = 0.0;
	for (let ia = 0; ia < a.nprim; ia += 1) {
		const ca = a.coef[ia];
		for (let ib = 0; ib < b.nprim; ib += 1) {
			const cab = ca * b.coef[ib];
			for (let ic = 0; ic < c.nprim; ic += 1) {
				const cabc = cab * c.coef[ic];
				for (let id = 0; id < d.nprim; id += 1) {
					sum += cabc * d.coef[id] * prim_eri(a, ia, b, ib, c, ic, d, id);
				};
			};
		};
	};
	return sum;
};

// Cyclic Jacobi symmetric eigensolver (ascending eigenvalues).
fn jacobi_sym(n: int, A: *[*]f64, evals: *[*]f64, evecs: *[*]f64) void = {
	for (let i = 0; i < n; i += 1) {
		for (let j = 0; j < n; j += 1) {
			evecs[i * n + j] = if (i == j) 1.0 else 0.0;
		};
	};
	for (let sweep = 0; sweep < 60; sweep += 1) {
		let off = 0.0;
		for (let p = 0; p < n; p += 1) {
			for (let q = p + 1; q < n; q += 1) {
				const apq = A[p * n + q];
				off += apq * apq;
			};
		};
		if (off < 1e-28) break;
		for (let p = 0; p < n; p += 1) {
			for (let q = p + 1; q < n; q += 1) {
				const apq = A[p * n + q];
				if (fabs(apq) < 1e-16) continue;
				const app = A[p * n + p];
				const aqq = A[q * n + q];
				const tau = (aqq - app) / (2.0 * apq);
				const t = if (tau >= 0.0)
					1.0 / (tau + sqrt(1.0 + tau * tau))
					else -1.0 / (-tau + sqrt(1.0 + tau * tau));
				const c = 1.0 / sqrt(1.0 + t * t);
				const s = t * c;
				A[p * n + p] = app - t * apq;
				A[q * n + q] = aqq + t * apq;
				A[p * n + q] = 0.0;
				A[q * n + p] = 0.0;
				for (let r = 0; r < n; r += 1) {
					if (r != p && r != q) {
						const arp = A[r * n + p];
						const arq = A[r * n + q];
						A[r * n + p] = c * arp - s * arq;
						A[p * n + r] = A[r * n + p];
						A[r * n + q] = s * arp + c * arq;
						A[q * n + r] = A[r * n + q];
					};
					const vrp = evecs[r * n + p];
					const vrq = evecs[r * n + q];
					evecs[r * n + p] = c * vrp - s * vrq;
					evecs[r * n + q] = s * vrp + c * vrq;
				};
			};
		};
	};
	for (let i = 0; i < n; i += 1) evals[i] = A[i * n + i];
	for (let i = 0; i < n; i += 1) {
		let best = i;
		for (let j = i + 1; j < n; j += 1) {
			if (evals[j] < evals[best]) best = j;
		};
		if (best != i) {
			const tmp = evals[i];
			evals[i] = evals[best];
			evals[best] = tmp;
			for (let r = 0; r < n; r += 1) {
				const tv = evecs[r * n + i];
				evecs[r * n + i] = evecs[r * n + best];
				evecs[r * n + best] = tv;
			};
		};
	};
};

let eri_ao: [NAO][NAO][NAO][NAO]f64 = [[[[0.0...]...]...]...];
let eri_mo: [NAO][NAO][NAO][NAO]f64 = [[[[0.0...]...]...]...];
let tmp1: [NAO][NAO][NAO][NAO]f64 = [[[[0.0...]...]...]...];
let tmp2: [NAO][NAO][NAO][NAO]f64 = [[[[0.0...]...]...]...];
let cis_mat: [NCIS * NCIS]f64 = [0.0...];
let cis_vec: [NCIS * NCIS]f64 = [0.0...];
let cis_eval: [NCIS]f64 = [0.0...];

type result = struct {
	e_rhf: f64,
	e_mp2: f64,
	cis_e1_ev: f64,
	cis_e2_ev: f64,
};

fn solve_h2o(r_bohr: f64, theta_rad: f64) result = {
	let nuc_pos: [3][3]f64 = [[0.0...]...];
	let nuc_q: [3]f64 = [0.0...];
	let basis: [NAO]cgto = [cgto { ... }...];
	build_h2o_631g(r_bohr, theta_rad, &nuc_pos, &nuc_q, &basis);

	let e_nuc = 0.0;
	for (let a = 0; a < 3; a += 1) {
		for (let b = a + 1; b < 3; b += 1) {
			const dx = nuc_pos[a][0] - nuc_pos[b][0];
			const dy = nuc_pos[a][1] - nuc_pos[b][1];
			const dz = nuc_pos[a][2] - nuc_pos[b][2];
			e_nuc += nuc_q[a] * nuc_q[b] / sqrt(dx * dx + dy * dy + dz * dz);
		};
	};

	let S: [NAO * NAO]f64 = [0.0...];
	let Hcore: [NAO * NAO]f64 = [0.0...];
	for (let i = 0; i < NAO; i += 1) {
		for (let j = i; j < NAO; j += 1) {
			let sij = 0.0, tij = 0.0, vij = 0.0;
			for (let ia = 0; ia < basis[i].nprim; ia += 1) {
				for (let ib = 0; ib < basis[j].nprim; ib += 1) {
					const cc = basis[i].coef[ia] * basis[j].coef[ib];
					sij += cc * prim_overlap(
						basis[i].alpha[ia], basis[i].cx, basis[i].cy, basis[i].cz,
						basis[i].lx, basis[i].ly, basis[i].lz,
						basis[j].alpha[ib], basis[j].cx, basis[j].cy, basis[j].cz,
						basis[j].lx, basis[j].ly, basis[j].lz);
					tij += cc * prim_kinetic(
						basis[i].alpha[ia], basis[i].cx, basis[i].cy, basis[i].cz,
						basis[i].lx, basis[i].ly, basis[i].lz,
						basis[j].alpha[ib], basis[j].cx, basis[j].cy, basis[j].cz,
						basis[j].lx, basis[j].ly, basis[j].lz);
					for (let a = 0; a < 3; a += 1) {
						vij -= nuc_q[a] * cc * prim_nuc(
							basis[i].alpha[ia], basis[i].cx, basis[i].cy, basis[i].cz,
							basis[i].lx, basis[i].ly, basis[i].lz,
							basis[j].alpha[ib], basis[j].cx, basis[j].cy, basis[j].cz,
							basis[j].lx, basis[j].ly, basis[j].lz,
							nuc_pos[a][0], nuc_pos[a][1], nuc_pos[a][2]);
					};
				};
			};
			S[i * NAO + j] = sij;
			S[j * NAO + i] = sij;
			Hcore[i * NAO + j] = tij + vij;
			Hcore[j * NAO + i] = tij + vij;
		};
	};

	// 8-fold symmetric ERI evaluation.
	for (let i = 0; i < NAO; i += 1) {
		for (let j = 0; j <= i; j += 1) {
			const ij = i * (i + 1) / 2 + j;
			for (let k = 0; k < NAO; k += 1) {
				for (let l = 0; l <= k; l += 1) {
					const kl = k * (k + 1) / 2 + l;
					if (ij < kl) continue;
					const v = contracted_eri(&basis[i], &basis[j], &basis[k], &basis[l]);
					eri_ao[i][j][k][l] = v; eri_ao[j][i][k][l] = v;
					eri_ao[i][j][l][k] = v; eri_ao[j][i][l][k] = v;
					eri_ao[k][l][i][j] = v; eri_ao[l][k][i][j] = v;
					eri_ao[k][l][j][i] = v; eri_ao[l][k][j][i] = v;
				};
			};
		};
	};

	// Symmetric orthogonalizer X = S^{-1/2}.
	let Swork = S;
	let Seval: [NAO]f64 = [0.0...];
	let Svec: [NAO * NAO]f64 = [0.0...];
	let X: [NAO * NAO]f64 = [0.0...];
	jacobi_sym(NAO, &Swork: *[*]f64, &Seval: *[*]f64, &Svec: *[*]f64);
	for (let i = 0; i < NAO; i += 1) {
		for (let j = 0; j < NAO; j += 1) {
			let s = 0.0;
			for (let k = 0; k < NAO; k += 1) {
				s += Svec[i * NAO + k] * (1.0 / sqrt(Seval[k])) * Svec[j * NAO + k];
			};
			X[i * NAO + j] = s;
		};
	};

	// RHF SCF loop.
	let D: [NAO * NAO]f64 = [0.0...];
	let F: [NAO * NAO]f64 = [0.0...];
	let Fp: [NAO * NAO]f64 = [0.0...];
	let Tmat: [NAO * NAO]f64 = [0.0...];
	let C: [NAO * NAO]f64 = [0.0...];
	let Cp: [NAO * NAO]f64 = [0.0...];
	let eps: [NAO]f64 = [0.0...];
	let e_elec = 0.0, e_prev = 0.0;

	for (let iter = 0; iter < 80; iter += 1) {
		for (let i = 0; i < NAO; i += 1) {
			for (let j = 0; j < NAO; j += 1) {
				let g = 0.0;
				for (let k = 0; k < NAO; k += 1) {
					for (let l = 0; l < NAO; l += 1) {
						g += D[k * NAO + l] * (2.0 * eri_ao[i][j][k][l] - eri_ao[i][k][j][l]);
					};
				};
				F[i * NAO + j] = Hcore[i * NAO + j] + g;
			};
		};
		e_elec = 0.0;
		for (let i = 0; i < NAO; i += 1) {
			for (let j = 0; j < NAO; j += 1) {
				e_elec += D[i * NAO + j] * (Hcore[i * NAO + j] + F[i * NAO + j]);
			};
		};
		// Fp = X^T * F * X
		for (let i = 0; i < NAO; i += 1) {
			for (let j = 0; j < NAO; j += 1) {
				let s = 0.0;
				for (let k = 0; k < NAO; k += 1) s += F[i * NAO + k] * X[k * NAO + j];
				Tmat[i * NAO + j] = s;
			};
		};
		for (let i = 0; i < NAO; i += 1) {
			for (let j = 0; j < NAO; j += 1) {
				let s = 0.0;
				for (let k = 0; k < NAO; k += 1) s += X[k * NAO + i] * Tmat[k * NAO + j];
				Fp[i * NAO + j] = s;
			};
		};
		jacobi_sym(NAO, &Fp: *[*]f64, &eps: *[*]f64, &Cp: *[*]f64);
		// C = X * Cp
		for (let i = 0; i < NAO; i += 1) {
			for (let j = 0; j < NAO; j += 1) {
				let s = 0.0;
				for (let k = 0; k < NAO; k += 1) s += X[i * NAO + k] * Cp[k * NAO + j];
				C[i * NAO + j] = s;
			};
		};
		let max_dd = 0.0;
		for (let i = 0; i < NAO; i += 1) {
			for (let j = 0; j < NAO; j += 1) {
				let dnew = 0.0;
				for (let m = 0; m < NOCC; m += 1) dnew += C[i * NAO + m] * C[j * NAO + m];
				const diff = fabs(dnew - D[i * NAO + j]);
				if (diff > max_dd) max_dd = diff;
				D[i * NAO + j] = dnew;
			};
		};
		if (iter > 0 && fabs(e_elec - e_prev) < 1e-12 && max_dd < 1e-10) break;
		e_prev = e_elec;
	};

	// Four-quarter O(N^5) AO to MO ERI transformation.
	for (let p = 0; p < NAO; p += 1)
		for (let j = 0; j < NAO; j += 1)
			for (let k = 0; k < NAO; k += 1)
				for (let l = 0; l < NAO; l += 1) {
					let s = 0.0;
					for (let i = 0; i < NAO; i += 1) s += C[i * NAO + p] * eri_ao[i][j][k][l];
					tmp1[p][j][k][l] = s;
				};
	for (let p = 0; p < NAO; p += 1)
		for (let q = 0; q < NAO; q += 1)
			for (let k = 0; k < NAO; k += 1)
				for (let l = 0; l < NAO; l += 1) {
					let s = 0.0;
					for (let j = 0; j < NAO; j += 1) s += C[j * NAO + q] * tmp1[p][j][k][l];
					tmp2[p][q][k][l] = s;
				};
	for (let p = 0; p < NAO; p += 1)
		for (let q = 0; q < NAO; q += 1)
			for (let r = 0; r < NAO; r += 1)
				for (let l = 0; l < NAO; l += 1) {
					let s = 0.0;
					for (let k = 0; k < NAO; k += 1) s += C[k * NAO + r] * tmp2[p][q][k][l];
					tmp1[p][q][r][l] = s;
				};
	for (let p = 0; p < NAO; p += 1)
		for (let q = 0; q < NAO; q += 1)
			for (let r = 0; r < NAO; r += 1)
				for (let s = 0; s < NAO; s += 1) {
					let sum = 0.0;
					for (let l = 0; l < NAO; l += 1) sum += C[l * NAO + s] * tmp1[p][q][r][l];
					eri_mo[p][q][r][s] = sum;
				};

	// Closed-shell MP2 correlation energy.
	let e_mp2 = 0.0;
	for (let i = 0; i < NOCC; i += 1) {
		for (let j = 0; j < NOCC; j += 1) {
			for (let a = NOCC; a < NAO; a += 1) {
				for (let b = NOCC; b < NAO; b += 1) {
					const iajb = eri_mo[i][a][j][b];
					const ibja = eri_mo[i][b][j][a];
					e_mp2 += iajb * (2.0 * iajb - ibja) / (eps[i] + eps[j] - eps[a] - eps[b]);
				};
			};
		};
	};

	// Singlet CIS Hamiltonian (40x40): A_{ia,jb} = (eps_a - eps_i) d_ij d_ab + 2(ia|jb) - (ij|ab).
	for (let i = 0; i < NOCC; i += 1) {
		for (let a = 0; a < NVIRT; a += 1) {
			const row = i * NVIRT + a;
			for (let j = 0; j < NOCC; j += 1) {
				for (let b = 0; b < NVIRT; b += 1) {
					const col = j * NVIRT + b;
					let val = 2.0 * eri_mo[i][a + NOCC][j][b + NOCC]
							- eri_mo[i][j][a + NOCC][b + NOCC];
					if (i == j && a == b) val += eps[a + NOCC] - eps[i];
					cis_mat[row * NCIS + col] = val;
				};
			};
		};
	};
	jacobi_sym(NCIS, &cis_mat: *[*]f64, &cis_eval: *[*]f64, &cis_vec: *[*]f64);

	return result {
		e_rhf = e_elec + e_nuc,
		e_mp2 = e_mp2,
		cis_e1_ev = cis_eval[0] * HA_TO_EV,
		cis_e2_ev = cis_eval[1] * HA_TO_EV,
	};
};

export fn bench(n: int) f64 = {
	const r_eq = 0.9572 * ANG_TO_BOHR;
	const theta_eq = 104.52 * (PI / 180.0);
	let eq = result { ... }, scan_sum = 0.0;
	for (let s = 0; s < n; s += 1) {
		const m = solve_h2o(r_eq + 0.02 * s: f64, theta_eq);
		if (s == 0) eq = m;
		scan_sum += m.e_rhf + m.e_mp2;
	};
	if (fabs(eq.e_rhf + 75.9839) > 0.005 ||
		fabs(eq.e_mp2 + 0.134) > 0.015 ||
		eq.cis_e1_ev < 7.0 || eq.cis_e1_ev > 11.5 ||
		eq.cis_e2_ev <= eq.cis_e1_ev || scan_sum >= 0.0) return -1.0;
	return eq.e_rhf + eq.e_mp2 + eq.cis_e1_ev + eq.cis_e2_ev;
};
