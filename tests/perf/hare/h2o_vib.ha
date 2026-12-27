@symbol("sqrt") fn sqrt(x: f64) f64;
@symbol("fabs") fn fabs(x: f64) f64;
@symbol("sin") fn sin(x: f64) f64;
@symbol("cos") fn cos(x: f64) f64;

def N1: int = 10;
def N2: int = 10;
def N3: int = 10;
def NDVR: int = N1 * N2 * N3;
def NLANCZOS: int = 90;

// H2O harmonic frequencies (cm^-1).
def W1: f64 = 3832.17;
def W2: f64 = 1648.47;
def W3: f64 = 3942.53;

// Cubic and quartic anharmonic force constants (cm^-1, C2v symmetry:
// only even powers of q3 appear; values from Hoy-Mills-Strey / H2O force field).
def PHI_111: f64 = -309.5;
def PHI_112: f64 = 36.0;
def PHI_122: f64 = 155.0;
def PHI_222: f64 = -62.0;
def PHI_133: f64 = -922.0;
def PHI_233: f64 = 142.0;

def PHI_1111: f64 = 35.0;
def PHI_2222: f64 = 12.0;
def PHI_3333: f64 = 38.0;
def PHI_1122: f64 = -22.0;
def PHI_1133: f64 = 95.0;
def PHI_2233: f64 = -24.0;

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
		if (off < 1e-24) break;
		for (let p = 0; p < n; p += 1) {
			for (let q = p + 1; q < n; q += 1) {
				const apq = A[p * n + q];
				if (fabs(apq) < 1e-15) continue;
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

// Build 1D Gauss-Hermite DVR grid points `q[0..n]` and kinetic matrix `T[n*n]`
// for H_0 = (omega/2) * (-d^2/dq^2 + q^2), where T = U^T * T_ho * U.
fn build_ho_dvr(n: int, omega: f64, q_pts: *[N1]f64, T_dvr: *[N1 * N1]f64) void = {
	let Q: [N1 * N1]f64 = [0.0...];
	let U: [N1 * N1]f64 = [0.0...];
	// Position operator in the 1D harmonic-oscillator FBR: <m|q|m+1> = sqrt((m+1)/2).
	for (let m = 0; m < n - 1; m += 1) {
		const v = sqrt(0.5 * (m + 1): f64);
		Q[m * n + (m + 1)] = v;
		Q[(m + 1) * n + m] = v;
	};
	jacobi_sym(n, &Q: *[*]f64, q_pts: *[*]f64, &U: *[*]f64);

	// T_fbr[m, k] = (omega/2) * (<m|-d^2/dq^2|k>)
	//             = (omega/2) * ((m + 0.5) d_{m,k} - 0.5 sqrt((m+1)(m+2)) d_{m+2,k} - ...)
	let T_fbr: [N1 * N1]f64 = [0.0...];
	let tmp: [N1 * N1]f64 = [0.0...];
	for (let m = 0; m < n; m += 1) {
		T_fbr[m * n + m] = 0.5 * omega * (m: f64 + 0.5);
		if (m + 2 < n) {
			const off = -0.25 * omega * sqrt(((m + 1) * (m + 2)): f64);
			T_fbr[m * n + (m + 2)] = off;
			T_fbr[(m + 2) * n + m] = off;
		};
	};
	// T_dvr = U^T * T_fbr * U
	for (let i = 0; i < n; i += 1) {
		for (let j = 0; j < n; j += 1) {
			let s = 0.0;
			for (let k = 0; k < n; k += 1) s += T_fbr[i * n + k] * U[k * n + j];
			tmp[i * n + j] = s;
		};
	};
	for (let i = 0; i < n; i += 1) {
		for (let j = 0; j < n; j += 1) {
			let s = 0.0;
			for (let k = 0; k < n; k += 1) s += U[k * n + i] * tmp[k * n + j];
			T_dvr[i * n + j] = s;
		};
	};
};

let T1: [N1 * N1]f64 = [0.0...];
let T2: [N2 * N2]f64 = [0.0...];
let T3: [N3 * N3]f64 = [0.0...];
let q1_pts: [N1]f64 = [0.0...];
let q2_pts: [N2]f64 = [0.0...];
let q3_pts: [N3]f64 = [0.0...];
let V_grid: [NDVR]f64 = [0.0...];
let lanczos_Q: [NLANCZOS][NDVR]f64 = [[0.0...]...];
let tridiag: [NLANCZOS * NLANCZOS]f64 = [0.0...];
let tri_vec: [NLANCZOS * NLANCZOS]f64 = [0.0...];
let tri_eval: [NLANCZOS]f64 = [0.0...];

fn build_potential(w1_shift: f64) void = {
	for (let i = 0; i < N1; i += 1) {
		const q1 = q1_pts[i];
		const q1_2 = q1 * q1, q1_3 = q1_2 * q1, q1_4 = q1_2 * q1_2;
		for (let j = 0; j < N2; j += 1) {
			const q2 = q2_pts[j];
			const q2_2 = q2 * q2, q2_3 = q2_2 * q2, q2_4 = q2_2 * q2_2;
			for (let k = 0; k < N3; k += 1) {
				const q3 = q3_pts[k];
				const q3_2 = q3 * q3, q3_4 = q3_2 * q3_2;

				const v_harm = 0.5 * ((W1 + w1_shift) * q1_2 + W2 * q2_2 + W3 * q3_2);
				const v_cub = (PHI_111 / 6.0) * q1_3
					+ 0.5 * PHI_112 * q1_2 * q2
					+ 0.5 * PHI_122 * q1 * q2_2
					+ (PHI_222 / 6.0) * q2_3
					+ 0.5 * PHI_133 * q1 * q3_2
					+ 0.5 * PHI_233 * q2 * q3_2;
				const v_quar = (PHI_1111 / 24.0) * q1_4
					+ (PHI_2222 / 24.0) * q2_4
					+ (PHI_3333 / 24.0) * q3_4
					+ 0.25 * PHI_1122 * q1_2 * q2_2
					+ 0.25 * PHI_1133 * q1_2 * q3_2
					+ 0.25 * PHI_2233 * q2_2 * q3_2;
				// Gentle wall outside the physical region to keep the
				// truncated quartic expansion strictly bounded below.
				const r2 = q1_2 + q2_2 + q3_2;
				const v_wall = 0.08 * r2 * r2;
				V_grid[(i * N2 + j) * N3 + k] = v_harm + v_cub + v_quar + v_wall;
			};
		};
	};
};

// Matrix-free 3D DVR Hamiltonian application: out = H * in.
fn apply_H(input: *[NDVR]f64, out: *[NDVR]f64) void = {
	// Diagonal potential contribution.
	for (let idx = 0; idx < NDVR; idx += 1) {
		out[idx] = V_grid[idx] * input[idx];
	};
	// Mode 1 kinetic contraction: sum_ip T1[i, ip] * input[ip, j, k]
	for (let i = 0; i < N1; i += 1) {
		for (let ip = 0; ip < N1; ip += 1) {
			const t = T1[i * N1 + ip];
			const src = &input[ip * (N2 * N3)]: *[*]f64;
			const dst = &out[i * (N2 * N3)]: *[*]f64;
			for (let jk = 0; jk < N2 * N3; jk += 1) {
				dst[jk] += t * src[jk];
			};
		};
	};
	// Mode 2 kinetic contraction: sum_jp T2[j, jp] * input[i, jp, k]
	for (let i = 0; i < N1; i += 1) {
		for (let j = 0; j < N2; j += 1) {
			const dst = &out[(i * N2 + j) * N3]: *[*]f64;
			for (let jp = 0; jp < N2; jp += 1) {
				const t = T2[j * N2 + jp];
				const src = &input[(i * N2 + jp) * N3]: *[*]f64;
				for (let k = 0; k < N3; k += 1) {
					dst[k] += t * src[k];
				};
			};
		};
	};
	// Mode 3 kinetic contraction: sum_kp T3[k, kp] * input[i, j, kp]
	for (let ij = 0; ij < N1 * N2; ij += 1) {
		const src = &input[ij * N3]: *[*]f64;
		const dst = &out[ij * N3]: *[*]f64;
		for (let k = 0; k < N3; k += 1) {
			let s = 0.0;
			const row = &T3[k * N3]: *[*]f64;
			for (let kp = 0; kp < N3; kp += 1) {
				s += row[kp] * src[kp];
			};
			dst[k] += s;
		};
	};
};

fn solve_lanczos(levels: *[6]f64) void = {
	// Deterministic non-symmetric seed vector spanning all C2v irreps.
	let norm2 = 0.0;
	for (let i = 0; i < NDVR; i += 1) {
		const v = sin(0.37 * (i + 1): f64) + 0.5 * cos(0.71 * (i + 1): f64);
		lanczos_Q[0][i] = v;
		norm2 += v * v;
	};
	const inv_n = 1.0 / sqrt(norm2);
	for (let i = 0; i < NDVR; i += 1) lanczos_Q[0][i] *= inv_n;

	let alpha: [NLANCZOS]f64 = [0.0...];
	let beta: [NLANCZOS]f64 = [0.0...];
	let w: [NDVR]f64 = [0.0...];

	for (let m = 0; m < NLANCZOS; m += 1) {
		apply_H(&lanczos_Q[m], &w);
		let a = 0.0;
		for (let i = 0; i < NDVR; i += 1) a += lanczos_Q[m][i] * w[i];
		alpha[m] = a;

		// Full two-pass Gram-Schmidt reorthogonalization for machine-precision Ritz values.
		for (let pass = 0; pass < 2; pass += 1) {
			for (let j = 0; j <= m; j += 1) {
				let dot = 0.0;
				const qj = &lanczos_Q[j];
				for (let i = 0; i < NDVR; i += 1) dot += qj[i] * w[i];
				for (let i = 0; i < NDVR; i += 1) w[i] -= dot * qj[i];
			};
		};

		let b2 = 0.0;
		for (let i = 0; i < NDVR; i += 1) b2 += w[i] * w[i];
		const b = sqrt(b2);
		beta[m] = b;
		if (m + 1 < NLANCZOS) {
			const inv_b = if (b > 1e-14) 1.0 / b else 0.0;
			for (let i = 0; i < NDVR; i += 1) lanczos_Q[m + 1][i] = w[i] * inv_b;
		};
	};

	for (let i = 0; i < NLANCZOS * NLANCZOS; i += 1) tridiag[i] = 0.0;
	for (let m = 0; m < NLANCZOS; m += 1) {
		tridiag[m * NLANCZOS + m] = alpha[m];
		if (m + 1 < NLANCZOS) {
			tridiag[m * NLANCZOS + (m + 1)] = beta[m];
			tridiag[(m + 1) * NLANCZOS + m] = beta[m];
		};
	};
	jacobi_sym(NLANCZOS, &tridiag: *[*]f64, &tri_eval: *[*]f64, &tri_vec: *[*]f64);
	for (let k = 0; k < 6; k += 1) levels[k] = tri_eval[k];
};

export fn bench(n: int) f64 = {
	build_ho_dvr(N1, W1, &q1_pts, &T1);
	build_ho_dvr(N2, W2, &q2_pts, &T2);
	build_ho_dvr(N3, W3, &q3_pts, &T3);
	build_potential(0.0);

	let levels: [6]f64 = [0.0...];
	let checksum = 0.0;
	for (let r = 0; r < n; r += 1) {
		solve_lanczos(&levels);
		checksum += levels[0] + levels[1] + levels[3] + levels[4];
	};

	const zpe = levels[0];
	const nu2 = levels[1] - zpe;
	const nu2_2 = levels[2] - zpe;
	const nu1 = levels[3] - zpe;
	const nu3 = levels[4] - zpe;
	if (zpe < 4400.0 || zpe > 4900.0 || nu2 < 1450.0 || nu2 > 1750.0 ||
		nu2_2 <= nu2 || nu1 <= nu2_2 || nu3 <= nu1 ||
		nu1 < 3400.0 || nu1 > 3950.0 || nu3 < 3500.0 || nu3 > 4050.0 ||
		checksum <= 0.0) return -1.0;
	return zpe + nu2 + nu2_2 + nu1 + nu3;
};
