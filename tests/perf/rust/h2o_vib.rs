//! Vibrational levels of water on a product grid by the Lanczos method.

mod jacobi;

use std::ffi::c_int;
use std::hint::black_box;

use jacobi::Square;

const N: usize = 10;
const SIZE: usize = N * N * N;
const STEPS: usize = 90;

// The harmonic frequencies in 1/cm.
const W1: f64 = 3832.17;
const W2: f64 = 1648.47;
const W3: f64 = 3942.53;

type Points = [f64; N];
type Matrix = Square<N>;
type Grid = [f64; SIZE];

/// The points of the Gauss-Hermite grid for a frequency, and the kinetic energy on them.
fn build_dvr(omega: f64) -> (Points, Matrix) {
    let mut q = [[0.0; N]; N];
    for m in 0..N - 1 {
        let element = (0.5 * (m + 1) as f64).sqrt();
        q[m][m + 1] = element;
        q[m + 1][m] = element;
    }
    let mut u = [[0.0; N]; N];
    let points = jacobi::solve(&mut q, &mut u, 1e-24, 1e-15);

    let mut t = [[0.0; N]; N];
    for m in 0..N {
        t[m][m] = 0.5 * omega * (m as f64 + 0.5);
        if m + 2 < N {
            let off = -0.25 * omega * (((m + 1) * (m + 2)) as f64).sqrt();
            t[m][m + 2] = off;
            t[m + 2][m] = off;
        }
    }
    // The transpose of u, times t, times u.
    let mut tmp = [[0.0; N]; N];
    let mut kinetic = [[0.0; N]; N];
    for i in 0..N {
        for j in 0..N {
            tmp[i][j] = (0..N).map(|k| t[i][k] * u[k][j]).sum();
        }
    }
    for i in 0..N {
        for j in 0..N {
            kinetic[i][j] = (0..N).map(|k| u[k][i] * tmp[k][j]).sum();
        }
    }
    (points, kinetic)
}

fn potential(shift: f64, x: f64, y: f64, z: f64) -> f64 {
    let (x2, y2, z2) = (x * x, y * y, z * z);
    let (x3, y3) = (x2 * x, y2 * y);
    let (x4, y4, z4) = (x2 * x2, y2 * y2, z2 * z2);
    let harmonic = 0.5 * ((W1 + shift) * x2 + W2 * y2 + W3 * z2);
    let cubic = (-309.5 / 6.0) * x3
        + 0.5 * 36.0 * x2 * y
        + 0.5 * 155.0 * x * y2
        + (-62.0 / 6.0) * y3
        + 0.5 * -922.0 * x * z2
        + 0.5 * 142.0 * y * z2;
    let quartic = (35.0 / 24.0) * x4
        + (12.0 / 24.0) * y4
        + (38.0 / 24.0) * z4
        + 0.25 * -22.0 * x2 * y2
        + 0.25 * 95.0 * x2 * z2
        + 0.25 * -24.0 * y2 * z2;
    // Keeps the truncated expansion bounded below.
    let r2 = x2 + y2 + z2;
    harmonic + cubic + quartic + 0.08 * r2 * r2
}

struct Hamiltonian {
    t1: Matrix,
    t2: Matrix,
    t3: Matrix,
    potential: Grid,
}

fn dot(x: &[f64], y: &[f64]) -> f64 {
    x.iter().zip(y).map(|(a, b)| a * b).sum()
}

/// Adds `a` times `x` to `y`.
fn add_scaled(y: &mut [f64], a: f64, x: &[f64]) {
    for (sum, value) in y.iter_mut().zip(x) {
        *sum += a * value;
    }
}

impl Hamiltonian {
    fn new(shift: f64) -> Self {
        let (x, t1) = build_dvr(W1 + shift);
        let (y, t2) = build_dvr(W2);
        let (z, t3) = build_dvr(W3);
        let mut grid = [0.0; SIZE];
        for (index, value) in grid.iter_mut().enumerate() {
            let (i, j, k) = (index / (N * N), index / N % N, index % N);
            *value = potential(shift, x[i], y[j], z[k]);
        }
        Hamiltonian {
            t1,
            t2,
            t3,
            potential: grid,
        }
    }

    fn apply(&self, input: &Grid, out: &mut Grid) {
        for ((value, v), x) in out.iter_mut().zip(&self.potential).zip(input) {
            *value = v * x;
        }
        for (plane, row) in out.chunks_exact_mut(N * N).zip(&self.t1) {
            for (source, &t) in input.chunks_exact(N * N).zip(row) {
                add_scaled(plane, t, source);
            }
        }
        for (plane, sources) in out.chunks_exact_mut(N * N).zip(input.chunks_exact(N * N)) {
            for (line, row) in plane.chunks_exact_mut(N).zip(&self.t2) {
                for (source, &t) in sources.chunks_exact(N).zip(row) {
                    add_scaled(line, t, source);
                }
            }
        }
        for (line, source) in out.chunks_exact_mut(N).zip(input.chunks_exact(N)) {
            for (value, row) in line.iter_mut().zip(&self.t3) {
                *value += dot(row, source);
            }
        }
    }
}

/// The work space of the Lanczos iteration.
struct Lanczos {
    basis: Vec<Grid>,
    tridiagonal: Box<Square<STEPS>>,
    vectors: Box<Square<STEPS>>,
}

impl Lanczos {
    fn new() -> Self {
        Lanczos {
            basis: vec![[0.0; SIZE]; STEPS],
            tridiagonal: Box::new([[0.0; STEPS]; STEPS]),
            vectors: Box::new([[0.0; STEPS]; STEPS]),
        }
    }

    fn levels(&mut self, hamiltonian: &Hamiltonian) -> [f64; STEPS] {
        let start = &mut self.basis[0];
        for (i, value) in start.iter_mut().enumerate() {
            let x = (i + 1) as f64;
            *value = (0.37 * x).sin() + 0.5 * (0.71 * x).cos();
        }
        let scale = 1.0 / dot(start, start).sqrt();
        for value in start {
            *value *= scale;
        }

        for row in self.tridiagonal.iter_mut() {
            row.fill(0.0);
        }
        let mut w = [0.0; SIZE];
        for m in 0..STEPS {
            hamiltonian.apply(&self.basis[m], &mut w);
            self.tridiagonal[m][m] = dot(&self.basis[m], &w);
            // Two passes of Gram-Schmidt orthogonalization.
            for _ in 0..2 {
                for q in &self.basis[..=m] {
                    let overlap = dot(q, &w);
                    add_scaled(&mut w, -overlap, q);
                }
            }
            let norm = dot(&w, &w).sqrt();
            if m + 1 < STEPS {
                self.tridiagonal[m][m + 1] = norm;
                self.tridiagonal[m + 1][m] = norm;
                let scale = if norm > 1e-14 { 1.0 / norm } else { 0.0 };
                for (next, value) in self.basis[m + 1].iter_mut().zip(&w) {
                    *next = value * scale;
                }
            }
        }
        jacobi::solve(&mut self.tridiagonal, &mut self.vectors, 1e-24, 1e-15)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(reps: c_int) -> f64 {
    let hamiltonian = Hamiltonian::new(black_box(0.0));
    let mut lanczos = Lanczos::new();
    let mut levels = [0.0; STEPS];
    let mut checksum = 0.0;
    for _ in 0..reps {
        levels = lanczos.levels(&hamiltonian);
        checksum += levels[0] + levels[1] + levels[3] + levels[4];
    }
    let zero_point = levels[0];
    let [bend, overtone, symmetric, antisymmetric] =
        [levels[1], levels[2], levels[3], levels[4]].map(|level| level - zero_point);
    let plausible = (4400.0..=4900.0).contains(&zero_point)
        && (1450.0..=1750.0).contains(&bend)
        && bend < overtone
        && overtone < symmetric
        && symmetric < antisymmetric
        && (3400.0..=3950.0).contains(&symmetric)
        && (3500.0..=4050.0).contains(&antisymmetric)
        && checksum > 0.0;
    if plausible {
        zero_point + bend + overtone + symmetric + antisymmetric
    } else {
        -1.0
    }
}
