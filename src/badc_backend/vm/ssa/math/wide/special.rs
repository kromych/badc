//! The error and gamma functions of C17 7.12.8.
use super::real::{Real, int, pi};

pub(super) fn erf(x: &Real, complement: bool) -> Real {
    let a = x.abs();
    let square = a.square();
    let root = pi().sqrt();
    let unit = int(1);
    if a.sub(&int(5)).negative() {
        let mut term = a.clone();
        let mut sum = term.clone();
        for k in 1..=256 {
            term = term.mul(&square).div(&int(-k));
            if term.exponent() < sum.exponent() - 280 {
                break;
            }
            sum = sum.add(&term.div(&int(2 * k + 1)));
        }
        let value = sum.shift(1).div(&root);
        let value = if x.negative() { value.neg() } else { value };
        return if complement { unit.sub(&value) } else { value };
    }
    // Laplace's continued fraction computes the small tail directly.
    let mut d = a.clone();
    for k in (1..=256).rev() {
        d = a.add(&int(k).shift(-1).div(&d));
    }
    let tail = square.neg().exp().div(&root.mul(&d));
    match (complement, x.negative()) {
        (true, false) => tail,
        (true, true) => int(2).sub(&tail),
        (false, false) => unit.sub(&tail),
        (false, true) => tail.sub(&unit),
    }
}

// B_2k / (2k (2k-1)) in Stirling's expansion of ln Gamma.
const COEFFICIENTS: &[(i128, i128)] = &[
    (1, 12),
    (-1, 360),
    (1, 1260),
    (-1, 1680),
    (1, 1188),
    (-691, 360360),
    (1, 156),
    (-3617, 122400),
    (43867, 244188),
    (-174611, 125400),
    (77683, 5796),
    (-236364091, 1506960),
    (657931, 300),
    (-3392780147, 93960),
    (1723168255201, 2492028),
    (-7709321041217, 505920),
    (151628697551, 396),
    (-26315271553053477373, 2418179400),
    (154210205991661, 444),
    (-261082718496449122051, 21106800),
    (1520097643918070802691, 3109932),
    (-2530297234481911294093, 118680),
    (25932657025822267968607, 25380),
    (-5609403368997817686249127547, 104700960),
    (19802288209643185928499101, 6468),
];

fn log_gamma(mut x: Real) -> Real {
    let unit = int(1);
    let mut product = int(1);
    while x.exponent() < 7 {
        product = product.mul(&x);
        x = x.add(&unit);
    }
    let inv = unit.div(&x);
    let square = inv.square();
    let mut t = int(0);
    for &(n, d) in COEFFICIENTS.iter().rev() {
        t = t.mul(&square).add(&int(n).div(&int(d)));
    }
    let main = x.sub(&unit.shift(-1)).mul(&x.ln()).sub(&x);
    main.add(&pi().shift(1).ln().shift(-1))
        .add(&t.mul(&inv))
        .sub(&product.ln())
}

pub(super) fn gamma(x: &Real, log: bool) -> Real {
    let (value, negative) = if x.negative() {
        // Gamma(x) Gamma(1-x) = pi / sin(pi*x).
        let (q, r) = x.mul(&pi()).quadrant();
        let (s, c) = r.sin_cos();
        let sin = match q {
            0 => s,
            1 => c,
            2 => s.neg(),
            _ => c.neg(),
        };
        let g = pi()
            .ln()
            .sub(&sin.abs().ln())
            .sub(&log_gamma(int(1).sub(x)));
        (g, sin.negative())
    } else {
        (log_gamma(x.clone()), false)
    };
    if log {
        value
    } else if negative {
        value.exp().neg()
    } else {
        value.exp()
    }
}
