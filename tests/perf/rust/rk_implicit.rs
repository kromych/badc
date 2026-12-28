//! A Kepler orbit integrated by the classical Runge-Kutta method and by the implicit
//! four-stage Gauss-Legendre method.

use std::array;
use std::f64::consts::TAU;
use std::ffi::c_int;
use std::hint::black_box;

/// The position x, y and the velocity.
type State = [f64; 4];

const GL4_B: [f64; 4] = [
    1.73927422568726925e-01,
    3.26072577431273047e-01,
    3.26072577431273047e-01,
    1.73927422568726925e-01,
];

const GL4_A: [[f64; 4]; 4] = [
    [
        8.69637112843634624e-02,
        -2.66041800849987943e-02,
        1.26274626894047250e-02,
        -3.55514968579568333e-03,
    ],
    [
        1.88118117499868065e-01,
        1.63036288715636524e-01,
        -2.78804286024708949e-02,
        6.73550059453815585e-03,
    ],
    [
        1.67191921974188779e-01,
        3.53953006033743967e-01,
        1.63036288715636524e-01,
        -1.41906949311411436e-02,
    ],
    [
        1.77482572254522603e-01,
        3.13445114741868369e-01,
        3.52676757516271866e-01,
        8.69637112843634624e-02,
    ],
];

fn kepler(&[x, y, vx, vy]: &State) -> State {
    let r2 = x * x + y * y;
    let inv_r3 = 1.0 / (r2 * r2.sqrt());
    [vx, vy, -x * inv_r3, -y * inv_r3]
}

fn rk4_step(s: &State, h: f64) -> State {
    let toward = |k: &State, h: f64| -> State { array::from_fn(|d| s[d] + h * k[d]) };
    let k1 = kepler(s);
    let k2 = kepler(&toward(&k1, 0.5 * h));
    let k3 = kepler(&toward(&k2, 0.5 * h));
    let k4 = kepler(&toward(&k3, h));
    array::from_fn(|d| s[d] + h / 6.0 * (k1[d] + 2.0 * k2[d] + 2.0 * k3[d] + k4[d]))
}

fn weighted(weights: &[f64; 4], k: &[State; 4], d: usize) -> f64 {
    weights[0] * k[0][d] + weights[1] * k[1][d] + weights[2] * k[2][d] + weights[3] * k[3][d]
}

fn rk8_step(s: &State, h: f64) -> State {
    let mut k = [kepler(s); 4];
    // Fixed-point iteration over the four coupled stages.
    for _ in 0..32 {
        let mut max_diff = 0.0;
        for (i, weights) in GL4_A.iter().enumerate() {
            let stage = array::from_fn(|d| s[d] + h * weighted(weights, &k, d));
            let next = kepler(&stage);
            for (new, old) in next.iter().zip(&k[i]) {
                let diff = (new - old).abs();
                if diff > max_diff {
                    max_diff = diff;
                }
            }
            k[i] = next;
        }
        if max_diff < 1e-14 {
            break;
        }
    }
    array::from_fn(|d| s[d] + h * weighted(&GL4_B, &k, d))
}

fn energy(&[x, y, vx, vy]: &State) -> f64 {
    0.5 * (vx * vx + vy * vy) - 1.0 / (x * x + y * y).sqrt()
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(orbits: c_int) -> f64 {
    let start = [black_box(0.4), 0.0, 0.0, 2.0];
    let distance = |s: &State| (s[0] - start[0]).hypot(s[1]);
    let s4 = (0..orbits * 2000).fold(start, |s, _| rk4_step(&s, TAU / 2000.0));
    let s8 = (0..orbits * 200).fold(start, |s, _| rk8_step(&s, TAU / 200.0));
    let momentum = s8[0] * s8[3] - s8[1] * s8[2];
    let accurate = distance(&s4) <= 1e-3
        && (energy(&s4) + 0.5).abs() <= 1e-6
        && distance(&s8) <= 1e-8
        && (energy(&s8) + 0.5).abs() <= 1e-12
        && (momentum - 0.8).abs() <= 1e-12;
    if accurate {
        distance(&s4) + distance(&s8)
    } else {
        -1.0
    }
}
