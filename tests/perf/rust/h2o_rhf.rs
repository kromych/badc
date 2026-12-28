//! Hartree-Fock, MP2, and CIS energies of water in the 6-31G basis.

mod jacobi;

use std::array;
use std::f64::consts::PI;
use std::ffi::c_int;
use std::hint::black_box;

use jacobi::Square;

unsafe extern "C" {
    safe fn erf(x: f64) -> f64;
}

const BOHR_PER_ANGSTROM: f64 = 1.8897261254578281;
const EV_PER_HARTREE: f64 = 27.211386245988;
const NAO: usize = 13;
const NOCC: usize = 5;
const NVIRT: usize = NAO - NOCC;
const NCIS: usize = NOCC * NVIRT;
const CHARGES: [f64; 3] = [8.0, 1.0, 1.0];

type Position = [f64; 3];
/// The angular momentum along each axis.
type Powers = [i32; 3];
type Matrix = Square<NAO>;
/// The two-electron integrals (ij|kl).
type Tensor = Vec<[[[f64; NAO]; NAO]; NAO]>;

fn norm2(delta: &Position) -> f64 {
    delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]
}

#[derive(Clone, Copy)]
struct Primitive {
    exponent: f64,
    coefficient: f64,
}

/// A contracted Cartesian Gaussian.
struct Shell {
    center: Position,
    powers: Powers,
    primitives: Vec<Primitive>,
}

impl Shell {
    fn new(center: Position, powers: Powers, table: &[(f64, f64)]) -> Self {
        let primitives = table
            .iter()
            .map(|&(exponent, coefficient)| Primitive {
                exponent,
                coefficient: coefficient * normalization(exponent, powers),
            })
            .collect();
        Shell {
            center,
            powers,
            primitives,
        }
    }
}

fn normalization(exponent: f64, powers: Powers) -> f64 {
    // (2l - 1)!!
    let double_factorial = |l: i32| (1..=l).map(|k| f64::from(2 * k - 1)).product::<f64>();
    let denominator: f64 = powers.map(double_factorial).iter().product();
    let order: i32 = powers.iter().sum();
    (2.0 * exponent / PI).powf(0.75) * (4.0 * exponent).powf(0.5 * f64::from(order))
        / denominator.sqrt()
}

fn basis_631g(positions: &[Position; 3]) -> Vec<Shell> {
    const O1S: [(f64, f64); 6] = [
        (5484.671660, 0.001831074430),
        (825.2349460, 0.01395017220),
        (188.0469580, 0.06844507810),
        (52.96450000, 0.2327143360),
        (16.89757040, 0.4701928980),
        (5.799635340, 0.3585208530),
    ];
    const O2S: [(f64, f64); 3] = [
        (15.53961625, -0.1107775495),
        (3.599933586, -0.1480262627),
        (1.013761750, 1.130767015),
    ];
    const O2P: [(f64, f64); 3] = [
        (15.53961625, 0.07087426823),
        (3.599933586, 0.3397528391),
        (1.013761750, 0.7271585773),
    ];
    const O3SP: [(f64, f64); 1] = [(0.2700058226, 1.0)];
    const H1S: [(f64, f64); 3] = [
        (18.73113696, 0.03349460434),
        (2.825394365, 0.2347269535),
        (0.6401216923, 0.8137573261),
    ];
    const H2S: [(f64, f64); 1] = [(0.1612777588, 1.0)];
    const S: Powers = [0, 0, 0];
    const P: [Powers; 3] = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];

    let [oxygen, ref hydrogens @ ..] = *positions;
    let mut basis = vec![Shell::new(oxygen, S, &O1S), Shell::new(oxygen, S, &O2S)];
    basis.extend(P.map(|p| Shell::new(oxygen, p, &O2P)));
    basis.push(Shell::new(oxygen, S, &O3SP));
    basis.extend(P.map(|p| Shell::new(oxygen, p, &O3SP)));
    for &hydrogen in hydrogens {
        basis.push(Shell::new(hydrogen, S, &H1S));
        basis.push(Shell::new(hydrogen, S, &H2S));
    }
    basis
}

/// The Boys functions of order 0 to `max`, at most 4.
fn boys(max: usize, t: f64) -> [f64; 5] {
    let mut f = [0.0; 5];
    if t < 1e-7 {
        for (m, value) in f[..=max].iter_mut().enumerate() {
            let odd = |k: usize| (2 * m + k) as f64;
            *value = 1.0 / odd(1) - t / odd(3) + 0.5 * t * t / odd(5);
        }
        return f;
    }
    let exp_minus_t = (-t).exp();
    if t > 25.0 {
        let scale = 0.5 / t;
        f[0] = 0.5 * (PI / t).sqrt() * erf(t.sqrt());
        for m in 0..max {
            f[m + 1] = ((2 * m + 1) as f64 * f[m] - exp_minus_t) * scale;
        }
        return f;
    }
    // Downward recursion from a converged series.
    let top = max + 12;
    let mut term = 1.0 / (2 * top + 1) as f64;
    let mut sum = term;
    for k in 1..40 {
        term *= (2.0 * t) / (2 * top + 2 * k + 1) as f64;
        sum += term;
        if term < 1e-16 * sum {
            break;
        }
    }
    let mut value = exp_minus_t * sum;
    for m in (1..=top).rev() {
        if m <= max {
            f[m] = value;
        }
        value = (2.0 * t * value + exp_minus_t) / (2 * m - 1) as f64;
    }
    f[0] = value;
    f
}

/// The McMurchie-Davidson expansion of a product of two Gaussians in Hermite functions.
fn hermite_e(i: i32, j: i32, t: i32, x: f64, a: f64, b: f64) -> f64 {
    if t < 0 || t > i + j {
        return 0.0;
    }
    let p = a + b;
    let q = a * b / p;
    if i == 0 && j == 0 {
        return (-q * x * x).exp();
    }
    if j == 0 {
        return (1.0 / (2.0 * p)) * hermite_e(i - 1, 0, t - 1, x, a, b)
            - (q * x / a) * hermite_e(i - 1, 0, t, x, a, b)
            + f64::from(t + 1) * hermite_e(i - 1, 0, t + 1, x, a, b);
    }
    (1.0 / (2.0 * p)) * hermite_e(i, j - 1, t - 1, x, a, b)
        + (q * x / b) * hermite_e(i, j - 1, t, x, a, b)
        + f64::from(t + 1) * hermite_e(i, j - 1, t + 1, x, a, b)
}

/// The Hermite Coulomb integral of order `n`.
fn hermite_r([t, u, v]: [usize; 3], n: usize, p: f64, delta: &Position, boys: &[f64; 5]) -> f64 {
    if t == 0 && u == 0 && v == 0 {
        let mut scale = 1.0;
        for _ in 0..n {
            scale *= -2.0 * p;
        }
        return scale * boys[n];
    }
    // The recursion lowers the first axis that is not zero.
    if t > 0 {
        let mut r = delta[0] * hermite_r([t - 1, u, v], n + 1, p, delta, boys);
        if t > 1 {
            r += (t - 1) as f64 * hermite_r([t - 2, u, v], n + 1, p, delta, boys);
        }
        return r;
    }
    if u > 0 {
        let mut r = delta[1] * hermite_r([0, u - 1, v], n + 1, p, delta, boys);
        if u > 1 {
            r += (u - 1) as f64 * hermite_r([0, u - 2, v], n + 1, p, delta, boys);
        }
        return r;
    }
    let mut r = delta[2] * hermite_r([0, 0, v - 1], n + 1, p, delta, boys);
    if v > 1 {
        r += (v - 1) as f64 * hermite_r([0, 0, v - 2], n + 1, p, delta, boys);
    }
    r
}

/// Two shells with the exponents of one primitive of each.
struct Pair<'a> {
    first: &'a Shell,
    second: &'a Shell,
    a: f64,
    b: f64,
}

impl Pair<'_> {
    fn exponent(&self) -> f64 {
        self.a + self.b
    }

    fn center(&self) -> Position {
        array::from_fn(|axis| {
            (self.a * self.first.center[axis] + self.b * self.second.center[axis]) / self.exponent()
        })
    }

    fn hermite_e(&self, axis: usize, second_power: i32, t: i32) -> f64 {
        let distance = self.first.center[axis] - self.second.center[axis];
        hermite_e(
            self.first.powers[axis],
            second_power,
            t,
            distance,
            self.a,
            self.b,
        )
    }

    fn overlap(&self, powers: Powers) -> f64 {
        let mut product = (PI / self.exponent()).powf(1.5);
        for (axis, &power) in powers.iter().enumerate() {
            product *= self.hermite_e(axis, power, 0);
        }
        product
    }

    fn kinetic(&self) -> f64 {
        let powers = self.second.powers;
        let b = self.b;
        let order: i32 = powers.iter().sum();
        let same = b * f64::from(2 * order + 3) * self.overlap(powers);
        let (mut raised, mut lowered) = (0.0, 0.0);
        for (axis, &power) in powers.iter().enumerate() {
            let mut other = powers;
            other[axis] = power + 2;
            raised += self.overlap(other);
            if power >= 2 {
                other[axis] = power - 2;
                lowered += f64::from(power * (power - 1)) * self.overlap(other);
            }
        }
        same - 2.0 * b * b * raised - 0.5 * lowered
    }

    fn nuclear(&self, nucleus: &Position) -> f64 {
        let p = self.exponent();
        let center = self.center();
        let delta = array::from_fn(|axis| center[axis] - nucleus[axis]);
        let expansion = Expansion::new(self);
        let boys = boys(expansion.order(), p * norm2(&delta));
        let mut sum = 0.0;
        for (t, et) in expansion.along(0).iter().enumerate() {
            for (u, eu) in expansion.along(1).iter().enumerate() {
                for (v, ev) in expansion.along(2).iter().enumerate() {
                    sum += et * eu * ev * hermite_r([t, u, v], 0, p, &delta, &boys);
                }
            }
        }
        2.0 * PI / p * sum
    }
}

/// The Hermite expansion of a pair along each axis.
struct Expansion {
    max: [usize; 3],
    values: [[f64; 3]; 3],
}

impl Expansion {
    fn new(pair: &Pair) -> Self {
        let mut expansion = Expansion {
            max: [0; 3],
            values: [[0.0; 3]; 3],
        };
        for axis in 0..3 {
            let power = pair.second.powers[axis];
            let max = (pair.first.powers[axis] + power) as usize;
            expansion.max[axis] = max;
            for (t, value) in expansion.values[axis][..=max].iter_mut().enumerate() {
                *value = pair.hermite_e(axis, power, t as i32);
            }
        }
        expansion
    }

    fn order(&self) -> usize {
        self.max.iter().sum()
    }

    fn along(&self, axis: usize) -> &[f64] {
        &self.values[axis][..=self.max[axis]]
    }
}

fn primitive_repulsion(ab: &Pair, cd: &Pair) -> f64 {
    let (p, q) = (ab.exponent(), cd.exponent());
    let alpha = p * q / (p + q);
    let (from, to) = (ab.center(), cd.center());
    let delta = array::from_fn(|axis| from[axis] - to[axis]);
    let (bra, ket) = (Expansion::new(ab), Expansion::new(cd));
    let boys = boys(bra.order() + ket.order(), alpha * norm2(&delta));
    let mut sum = 0.0;
    for (t, et) in bra.along(0).iter().enumerate() {
        for (u, eu) in bra.along(1).iter().enumerate() {
            for (v, ev) in bra.along(2).iter().enumerate() {
                let e1 = et * eu * ev;
                if e1 == 0.0 {
                    continue;
                }
                for (tau, et) in ket.along(0).iter().enumerate() {
                    for (nu, eu) in ket.along(1).iter().enumerate() {
                        for (phi, ev) in ket.along(2).iter().enumerate() {
                            let e2 = et * eu * ev;
                            if e2 == 0.0 {
                                continue;
                            }
                            let sign = if (tau + nu + phi) % 2 == 0 { 1.0 } else { -1.0 };
                            let order = [t + tau, u + nu, v + phi];
                            sum += sign * e1 * e2 * hermite_r(order, 0, alpha, &delta, &boys);
                        }
                    }
                }
            }
        }
    }
    2.0 * PI.powf(2.5) / (p * q * (p + q).sqrt()) * sum
}

fn repulsion(first: &Shell, second: &Shell, third: &Shell, fourth: &Shell) -> f64 {
    let mut sum = 0.0;
    for a in &first.primitives {
        for b in &second.primitives {
            let cab = a.coefficient * b.coefficient;
            let ab = Pair {
                first,
                second,
                a: a.exponent,
                b: b.exponent,
            };
            for c in &third.primitives {
                let cabc = cab * c.coefficient;
                for d in &fourth.primitives {
                    let cd = Pair {
                        first: third,
                        second: fourth,
                        a: c.exponent,
                        b: d.exponent,
                    };
                    sum += cabc * d.coefficient * primitive_repulsion(&ab, &cd);
                }
            }
        }
    }
    sum
}

/// The overlap matrix, and the kinetic and nuclear energy.
fn one_electron(basis: &[Shell], positions: &[Position; 3]) -> (Matrix, Matrix) {
    let mut overlap = [[0.0; NAO]; NAO];
    let mut core = [[0.0; NAO]; NAO];
    for (i, first) in basis.iter().enumerate() {
        for (j, second) in basis.iter().enumerate().skip(i) {
            let (mut s, mut t, mut v) = (0.0, 0.0, 0.0);
            for a in &first.primitives {
                for b in &second.primitives {
                    let pair = Pair {
                        first,
                        second,
                        a: a.exponent,
                        b: b.exponent,
                    };
                    let scale = a.coefficient * b.coefficient;
                    s += scale * pair.overlap(second.powers);
                    t += scale * pair.kinetic();
                    for (charge, nucleus) in CHARGES.iter().zip(positions) {
                        v -= charge * scale * pair.nuclear(nucleus);
                    }
                }
            }
            overlap[i][j] = s;
            overlap[j][i] = s;
            core[i][j] = t + v;
            core[j][i] = t + v;
        }
    }
    (overlap, core)
}

fn two_electron(basis: &[Shell]) -> Tensor {
    let mut eri = vec![[[[0.0; NAO]; NAO]; NAO]; NAO];
    for i in 0..NAO {
        for j in 0..=i {
            let ij = i * (i + 1) / 2 + j;
            for k in 0..NAO {
                for l in 0..=k {
                    if ij < k * (k + 1) / 2 + l {
                        continue;
                    }
                    let value = repulsion(&basis[i], &basis[j], &basis[k], &basis[l]);
                    for (a, b) in [(i, j), (j, i)] {
                        for (c, d) in [(k, l), (l, k)] {
                            eri[a][b][c][d] = value;
                            eri[c][d][a][b] = value;
                        }
                    }
                }
            }
        }
    }
    eri
}

fn matrix(element: impl Fn(usize, usize) -> f64) -> Matrix {
    array::from_fn(|i| array::from_fn(|j| element(i, j)))
}

/// The inverse square root of the overlap matrix.
fn orthogonalizer(mut overlap: Matrix) -> Matrix {
    let mut vectors = [[0.0; NAO]; NAO];
    let values = jacobi::solve(&mut overlap, &mut vectors, 1e-28, 1e-16);
    matrix(|i, j| {
        (0..NAO)
            .map(|k| vectors[i][k] * (1.0 / values[k].sqrt()) * vectors[j][k])
            .sum()
    })
}

struct Orbitals {
    coefficients: Matrix,
    energies: [f64; NAO],
}

/// Solves the Roothaan-Hall equations; returns the electronic energy as well.
fn self_consistent_field(eri: &Tensor, core: &Matrix, x: &Matrix) -> (f64, Orbitals) {
    let mut density = [[0.0; NAO]; NAO];
    let mut previous = 0.0;
    let mut iteration = 0;
    loop {
        let fock = matrix(|i, j| {
            let mut g = 0.0;
            for k in 0..NAO {
                for l in 0..NAO {
                    g += density[k][l] * (2.0 * eri[i][j][k][l] - eri[i][k][j][l]);
                }
            }
            core[i][j] + g
        });
        let mut energy = 0.0;
        for i in 0..NAO {
            for j in 0..NAO {
                energy += density[i][j] * (core[i][j] + fock[i][j]);
            }
        }
        let tmp = matrix(|i, j| (0..NAO).map(|k| fock[i][k] * x[k][j]).sum());
        let mut transformed = matrix(|i, j| (0..NAO).map(|k| x[k][i] * tmp[k][j]).sum());
        let mut vectors = [[0.0; NAO]; NAO];
        let energies = jacobi::solve(&mut transformed, &mut vectors, 1e-28, 1e-16);
        let coefficients = matrix(|i, j| (0..NAO).map(|k| x[i][k] * vectors[k][j]).sum());

        let mut max_diff = 0.0;
        for i in 0..NAO {
            for j in 0..NAO {
                let new = (0..NOCC)
                    .map(|m| coefficients[i][m] * coefficients[j][m])
                    .sum();
                let diff = f64::abs(new - density[i][j]);
                if diff > max_diff {
                    max_diff = diff;
                }
                density[i][j] = new;
            }
        }
        let converged = iteration > 0 && (energy - previous).abs() < 1e-12 && max_diff < 1e-10;
        iteration += 1;
        if converged || iteration == 80 {
            return (
                energy,
                Orbitals {
                    coefficients,
                    energies,
                },
            );
        }
        previous = energy;
    }
}

fn tensor(element: impl Fn(usize, usize, usize, usize) -> f64) -> Tensor {
    let mut result = vec![[[[0.0; NAO]; NAO]; NAO]; NAO];
    for (p, cube) in result.iter_mut().enumerate() {
        for (q, square) in cube.iter_mut().enumerate() {
            for (r, row) in square.iter_mut().enumerate() {
                for (s, value) in row.iter_mut().enumerate() {
                    *value = element(p, q, r, s);
                }
            }
        }
    }
    result
}

/// Transforms one index at a time from atomic to molecular orbitals.
fn transform(eri: &Tensor, c: &Matrix) -> Tensor {
    let first = tensor(|p, j, k, l| (0..NAO).map(|i| c[i][p] * eri[i][j][k][l]).sum());
    let second = tensor(|p, q, k, l| (0..NAO).map(|j| c[j][q] * first[p][j][k][l]).sum());
    let third = tensor(|p, q, r, l| (0..NAO).map(|k| c[k][r] * second[p][q][k][l]).sum());
    tensor(|p, q, r, s| (0..NAO).map(|l| c[l][s] * third[p][q][r][l]).sum())
}

/// The closed-shell MP2 correlation energy.
fn correlation(eri: &Tensor, e: &[f64; NAO]) -> f64 {
    let mut energy = 0.0;
    for i in 0..NOCC {
        for j in 0..NOCC {
            for a in NOCC..NAO {
                for b in NOCC..NAO {
                    let direct = eri[i][a][j][b];
                    let exchange = eri[i][b][j][a];
                    energy += direct * (2.0 * direct - exchange) / (e[i] + e[j] - e[a] - e[b]);
                }
            }
        }
    }
    energy
}

/// The energies of the singlet single excitations.
fn singlet_excitations(eri: &Tensor, e: &[f64; NAO]) -> [f64; NCIS] {
    let mut hamiltonian = [[0.0; NCIS]; NCIS];
    for (row, line) in hamiltonian.iter_mut().enumerate() {
        let (i, a) = (row / NVIRT, NOCC + row % NVIRT);
        for (column, value) in line.iter_mut().enumerate() {
            let (j, b) = (column / NVIRT, NOCC + column % NVIRT);
            *value = 2.0 * eri[i][a][j][b] - eri[i][j][a][b];
            if row == column {
                *value += e[a] - e[i];
            }
        }
    }
    let mut vectors = [[0.0; NCIS]; NCIS];
    jacobi::solve(&mut hamiltonian, &mut vectors, 1e-28, 1e-16)
}

struct Energies {
    hartree_fock: f64,
    correlation: f64,
    /// The two lowest excitations in eV.
    excitations: [f64; 2],
}

fn solve(distance: f64, angle: f64) -> Energies {
    let (y, z) = (
        distance * (0.5 * angle).sin(),
        distance * (0.5 * angle).cos(),
    );
    let positions = [[0.0; 3], [0.0, y, z], [0.0, -y, z]];
    let mut nuclear = 0.0;
    for a in 0..3 {
        for b in a + 1..3 {
            let delta = array::from_fn(|axis| positions[a][axis] - positions[b][axis]);
            nuclear += CHARGES[a] * CHARGES[b] / norm2(&delta).sqrt();
        }
    }
    let basis = basis_631g(&positions);
    let (overlap, core) = one_electron(&basis, &positions);
    let eri = two_electron(&basis);
    let x = orthogonalizer(overlap);
    let (electronic, orbitals) = self_consistent_field(&eri, &core, &x);
    let molecular = transform(&eri, &orbitals.coefficients);
    let excitations = singlet_excitations(&molecular, &orbitals.energies);
    Energies {
        hartree_fock: electronic + nuclear,
        correlation: correlation(&molecular, &orbitals.energies),
        excitations: [
            excitations[0] * EV_PER_HARTREE,
            excitations[1] * EV_PER_HARTREE,
        ],
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(scans: c_int) -> f64 {
    let distance = (0.9572 + black_box(0.0)) * BOHR_PER_ANGSTROM;
    let angle = 104.52 * (PI / 180.0);
    let results: Vec<Energies> = (0..scans)
        .map(|scan| solve(distance + 0.02 * f64::from(scan), angle))
        .collect();
    let sum: f64 = results.iter().map(|r| r.hartree_fock + r.correlation).sum();
    let Some(Energies {
        hartree_fock,
        correlation,
        excitations: [first, second],
    }) = results.first()
    else {
        return -1.0;
    };
    let plausible = sum < 0.0
        && (hartree_fock + 75.9839).abs() <= 0.005
        && (correlation + 0.134).abs() <= 0.015
        && (7.0..=11.5).contains(first)
        && first < second;
    if plausible {
        hartree_fock + correlation + first + second
    } else {
        -1.0
    }
}
