//! Power, cube root and hypotenuse of `double` arguments.
//! Ported from the libm crate 0.2.16; the notices are in `src/badc_codegen/math/LICENSE`.

use super::{
    fabs, first_nan, fma, get_high_word, scalbn, sqrt, with_set_high_word, with_set_low_word,
};

const SIGN: u64 = 1 << 63;
const FRAC: u64 = (1 << 52) - 1;

const BP: [f64; 2] = [1.0, 1.5];
const DP_H: [f64; 2] = [0.0, 5.84962487220764160156e-01];
const DP_L: [f64; 2] = [0.0, 1.35003920212974897128e-08];
const TWO53: f64 = 9007199254740992.0;
const HUGE: f64 = 1.0e300;
const TINY: f64 = 1.0e-300;

const L1: f64 = 5.99999999999994648725e-01;
const L2: f64 = 4.28571428578550184252e-01;
const L3: f64 = 3.33333329818377432918e-01;
const L4: f64 = 2.72728123808534006489e-01;
const L5: f64 = 2.30660745775561754067e-01;
const L6: f64 = 2.06975017800338417784e-01;
const P1: f64 = 1.66666666666666019037e-01;
const P2: f64 = -2.77777777770155933842e-03;
const P3: f64 = 6.61375632143793436117e-05;
const P4: f64 = -1.65339022054652515390e-06;
const P5: f64 = 4.13813679705723846039e-08;
const LG2: f64 = 6.93147180559945286227e-01;
const LG2_H: f64 = 6.93147182464599609375e-01;
const LG2_L: f64 = -1.90465429995776804525e-09;
const OVT: f64 = 8.0085662595372944372e-017;
const CP: f64 = 9.61796693925975554329e-01;
const CP_H: f64 = 9.61796700954437255859e-01;
const CP_L: f64 = -7.02846165095275826516e-09;
const IVLN2: f64 = 1.44269504088896338700e+00;
const IVLN2_H: f64 = 1.44269502162933349609e+00;
const IVLN2_L: f64 = 1.92596299112661746887e-08;

pub fn pow(x: f64, y: f64) -> f64 {
    let t1: f64;

    let (hx, lx): (i32, u32) = ((x.to_bits() >> 32) as i32, x.to_bits() as u32);
    let (hy, ly): (i32, u32) = ((y.to_bits() >> 32) as i32, y.to_bits() as u32);

    let mut ix: i32 = hx & 0x7fffffff_i32;
    let iy: i32 = hy & 0x7fffffff_i32;

    if ((iy as u32) | ly) == 0 {
        return 1.0;
    }

    if hx == 0x3ff00000 && lx == 0 {
        return 1.0;
    }

    if ix > 0x7ff00000
        || (ix == 0x7ff00000 && lx != 0)
        || iy > 0x7ff00000
        || (iy == 0x7ff00000 && ly != 0)
    {
        return first_nan(x, y);
    }

    let mut yisint: i32 = 0;
    let mut k: i32;
    let mut j: i32;
    if hx < 0 {
        if iy >= 0x43400000 {
            yisint = 2;
        } else if iy >= 0x3ff00000 {
            k = (iy >> 20) - 0x3ff;

            if k > 20 {
                j = (ly >> (52 - k)) as i32;

                if (j << (52 - k)) == (ly as i32) {
                    yisint = 2 - (j & 1);
                }
            } else if ly == 0 {
                j = iy >> (20 - k);

                if (j << (20 - k)) == iy {
                    yisint = 2 - (j & 1);
                }
            }
        }
    }

    if ly == 0 {
        if iy == 0x7ff00000 {
            return if ((ix - 0x3ff00000) | (lx as i32)) == 0 {
                1.0
            } else if ix >= 0x3ff00000 {
                if hy >= 0 { y } else { 0.0 }
            } else {
                if hy >= 0 { 0.0 } else { -y }
            };
        }

        if iy == 0x3ff00000 {
            return if hy >= 0 { x } else { 1.0 / x };
        }

        if hy == 0x40000000 {
            return x * x;
        }

        if hy == 0x3fe00000 && hx >= 0 {
            return sqrt(x);
        }
    }

    let mut ax: f64 = fabs(x);
    if lx == 0 && (ix == 0x7ff00000 || ix == 0 || ix == 0x3ff00000) {
        let mut z: f64 = ax;

        if hy < 0 {
            z = 1.0 / z;
        }

        if hx < 0 {
            if ((ix - 0x3ff00000) | yisint) == 0 {
                z = (z - z) / (z - z);
            } else if yisint == 1 {
                z = -z;
            }
        }

        return z;
    }

    let mut s: f64 = 1.0;
    if hx < 0 {
        if yisint == 0 {
            return (x - x) / (x - x);
        }

        if yisint == 1 {
            s = -1.0;
        }
    }

    let t2: f64 = if iy > 0x41e00000 {
        if iy > 0x43f00000 {
            if ix <= 0x3fefffff {
                return if hy < 0 { HUGE * HUGE } else { TINY * TINY };
            }

            if ix >= 0x3ff00000 {
                return if hy > 0 { HUGE * HUGE } else { TINY * TINY };
            }
        }

        if ix < 0x3fefffff {
            return if hy < 0 {
                s * HUGE * HUGE
            } else {
                s * TINY * TINY
            };
        }
        if ix > 0x3ff00000 {
            return if hy > 0 {
                s * HUGE * HUGE
            } else {
                s * TINY * TINY
            };
        }

        let t: f64 = ax - 1.0;
        let w: f64 = (t * t) * (0.5 - t * (0.3333333333333333333333 - t * 0.25));
        let u: f64 = IVLN2_H * t;
        let v: f64 = t * IVLN2_L - w * IVLN2;
        t1 = with_set_low_word(u + v, 0);
        v - (t1 - u)
    } else {
        let mut n: i32 = 0;

        if ix < 0x00100000 {
            ax *= TWO53;
            n -= 53;
            ix = get_high_word(ax) as i32;
        }

        n += (ix >> 20) - 0x3ff;
        j = ix & 0x000fffff;

        let k: i32;
        ix = j | 0x3ff00000;
        if j <= 0x3988E {
            k = 0;
        } else if j < 0xBB67A {
            k = 1;
        } else {
            k = 0;
            n += 1;
            ix -= 0x00100000;
        }
        ax = with_set_high_word(ax, ix as u32);

        let u: f64 = ax - BP[k as usize];
        let v: f64 = 1.0 / (ax + BP[k as usize]);
        let ss: f64 = u * v;
        let s_h = with_set_low_word(ss, 0);

        let t_h: f64 = with_set_high_word(
            0.0,
            ((ix as u32 >> 1) | 0x20000000) + 0x00080000 + ((k as u32) << 18),
        );
        let t_l: f64 = ax - (t_h - BP[k as usize]);
        let s_l: f64 = v * ((u - s_h * t_h) - s_h * t_l);

        let s2: f64 = ss * ss;
        let mut r: f64 = s2 * s2 * (L1 + s2 * (L2 + s2 * (L3 + s2 * (L4 + s2 * (L5 + s2 * L6)))));
        r += s_l * (s_h + ss);
        let s2: f64 = s_h * s_h;
        let t_h: f64 = with_set_low_word(3.0 + s2 + r, 0);
        let t_l: f64 = r - ((t_h - 3.0) - s2);

        let u: f64 = s_h * t_h;
        let v: f64 = s_l * t_h + t_l * ss;

        let p_h: f64 = with_set_low_word(u + v, 0);
        let p_l = v - (p_h - u);
        let z_h: f64 = CP_H * p_h;
        let z_l: f64 = CP_L * p_h + p_l * CP + DP_L[k as usize];

        let t: f64 = n as f64;
        t1 = with_set_low_word(((z_h + z_l) + DP_H[k as usize]) + t, 0);
        z_l - (((t1 - t) - DP_H[k as usize]) - z_h)
    };

    let y1: f64 = with_set_low_word(y, 0);
    let p_l: f64 = (y - y1) * t1 + y * t2;
    let mut p_h: f64 = y1 * t1;
    let z: f64 = p_l + p_h;
    let mut j: i32 = (z.to_bits() >> 32) as i32;
    let i: i32 = z.to_bits() as i32;

    if j >= 0x40900000 {
        if (j - 0x40900000) | i != 0 {
            return s * HUGE * HUGE;
        }

        if p_l + OVT > z - p_h {
            return s * HUGE * HUGE;
        }
    } else if (j & 0x7fffffff) >= 0x4090cc00 {
        if (((j as u32) - 0xc090cc00) | (i as u32)) != 0 {
            return s * TINY * TINY;
        }

        if p_l <= z - p_h {
            return s * TINY * TINY;
        }
    }

    let i: i32 = j & 0x7fffffff_i32;
    k = (i >> 20) - 0x3ff;
    let mut n: i32 = 0;

    if i > 0x3fe00000 {
        n = j + (0x00100000 >> (k + 1));
        k = ((n & 0x7fffffff) >> 20) - 0x3ff;
        let t: f64 = with_set_high_word(0.0, (n & !(0x000fffff >> k)) as u32);
        n = ((n & 0x000fffff) | 0x00100000) >> (20 - k);
        if j < 0 {
            n = -n;
        }
        p_h -= t;
    }

    let t: f64 = with_set_low_word(p_l + p_h, 0);
    let u: f64 = t * LG2_H;
    let v: f64 = (p_l - (t - p_h)) * LG2 + t * LG2_L;
    let mut z: f64 = u + v;
    let w: f64 = v - (z - u);
    let t: f64 = z * z;
    let t1: f64 = z - t * (P1 + t * (P2 + t * (P3 + t * (P4 + t * P5))));
    let r: f64 = (z * t1) / (t1 - 2.0) - (w + z * w);
    z = 1.0 - (r - z);
    j = get_high_word(z) as i32;
    j += n << 20;

    if (j >> 20) <= 0 {
        z = scalbn(z, n);
    } else {
        z = with_set_high_word(z, j as u32);
    }

    s * z
}

/// The cube root, rounded to nearest.
pub fn cbrt(x: f64) -> f64 {
    const ESCALE: [f64; 3] = [
        1.0,
        f64::from_bits(0x3ff428a2f98d728b),
        f64::from_bits(0x3ff965fea53d6e3d),
    ];
    const C: [f64; 4] = [
        f64::from_bits(0x3fe1b0babccfef9c),
        f64::from_bits(0x3fe2c9a3e94d1da5),
        f64::from_bits(0xbfc4dc30b1a1ddba),
        f64::from_bits(0x3f97a8d3e4ec9b07),
    ];
    let u0 = f64::from_bits(0x3fd5555555555555);
    let u1 = f64::from_bits(0x3fcc71c71c71c71c);
    let rsc = [1.0, -1.0, 0.5, -0.5, 0.25, -0.25];
    let off = f64::from_bits(0x3ca0000000000000);
    let hx: u64 = x.to_bits();
    let mut mant: u64 = hx & FRAC;
    let sign: u64 = hx >> 63;
    let mut e: u32 = (hx >> 52) as u32 & 0x7ff;
    if ((e + 1) & 0x7ff) < 2 {
        let ix: u64 = hx & !SIGN;
        if e == 0x7ff || ix == 0 {
            return x + x;
        }
        let nz = ix.leading_zeros() - 11;
        mant <<= nz;
        mant &= FRAC;
        e = e.wrapping_sub(nz - 1);
    }
    e = e.wrapping_add(3072);
    let cvt1: u64 = mant | (0x3ffu64 << 52);
    let mut cvt5: u64 = cvt1;
    let et: u32 = e / 3;
    let it: u32 = e % 3;
    cvt5 += u64::from(it) << 52;
    cvt5 |= sign << 63;
    let zz: f64 = f64::from_bits(cvt5);
    let mut isc: u64 = ESCALE[it as usize].to_bits();
    isc |= sign << 63;
    let cvt2: u64 = isc;
    let z: f64 = f64::from_bits(cvt1);
    let r: f64 = 1.0 / z;
    let rr: f64 = r * rsc[((it as usize) << 1) | sign as usize];
    let z2: f64 = z * z;
    let c0: f64 = C[0] + z * C[1];
    let c2: f64 = C[2] + z * C[3];
    let mut y: f64 = c0 + z2 * c2;
    let mut y2: f64 = y * y;
    let mut h: f64 = y2 * (y * r) - 1.0;
    y -= (h * y) * (u0 - u1 * h);
    y *= f64::from_bits(cvt2);
    y2 = y * y;
    let mut y2l: f64 = fma(y, y, -y2);
    let mut y3: f64 = y2 * y;
    let mut y3l: f64 = fma(y, y2, -y3) + y * y2l;
    h = ((y3 - zz) + y3l) * rr;
    let mut dy: f64 = h * (y * u0);
    let mut y1: f64 = y - dy;
    dy = (y - y1) - dy;
    let mut ady: f64 = dy.abs();
    let mut ady0: f64 = (ady - off).abs();
    let mut ady1: f64 = (ady - (f64::EPSILON + off)).abs();
    let (tiny75, tiny98) = (
        f64::from_bits(0x3b40000000000000),
        f64::from_bits(0x39d0000000000000),
    );
    if ady0 < tiny75 || ady1 < tiny75 {
        y2 = y1 * y1;
        y2l = fma(y1, y1, -y2);
        y3 = y2 * y1;
        y3l = fma(y1, y2, -y3) + y1 * y2l;
        h = ((y3 - zz) + y3l) * rr;
        dy = h * (y1 * u0);
        y = y1 - dy;
        dy = (y1 - y) - dy;
        y1 = y;
        ady = dy.abs();
        ady0 = (ady - off).abs();
        ady1 = (ady - (f64::EPSILON + off)).abs();
        if ady0 < tiny98 || ady1 < tiny98 {
            let azz: f64 = zz.abs();
            if azz == f64::from_bits(0x4009b78223aa307c) {
                y1 = f64::from_bits(0x3ff79d15d0e8d59c).copysign(zz);
            }
            if azz == f64::from_bits(0x401a202bfc89ddff) {
                y1 = f64::from_bits(0x3ffde87aa837820f).copysign(zz);
            }
        }
    }
    let mut cvt3: u64 = y1.to_bits();
    cvt3 = cvt3.wrapping_add(((et.wrapping_sub(342).wrapping_sub(1023)) as u64) << 52);
    let m0: u64 = cvt3 << 30;
    let m1 = m0 >> 63;
    if (m0 ^ m1) <= (1u64 << 30) {
        let mut cvt4: u64 = y1.to_bits();
        cvt4 = (cvt4 + (164 << 15)) & 0xffffffffffff0000u64;
        if ((f64::from_bits(cvt4) - y1) - dy).abs() < f64::from_bits(0x3c30000000000000)
            || (zz).abs() == 1.0
        {
            cvt3 = (cvt3 + (1u64 << 15)) & 0xffffffffffff0000u64;
        }
    }
    f64::from_bits(cvt3)
}

const SPLIT: f64 = 134217728. + 1.;

/// `x * x` exactly, as a head and a tail.
fn sq(x: f64) -> (f64, f64) {
    let xc: f64 = x * SPLIT;
    let xh: f64 = x - xc + xc;
    let xl: f64 = x - xh;
    let hi = x * x;
    let lo = xh * xh - hi + 2. * xh * xl + xl * xl;
    (hi, lo)
}

pub fn hypot(mut x: f64, mut y: f64) -> f64 {
    if x.is_nan() && y.is_nan() {
        return first_nan(fabs(x), y);
    }
    let x1p700 = f64::from_bits(0x6bb0000000000000);
    let x1p_700 = f64::from_bits(0x1430000000000000);

    let mut uxi = x.to_bits();
    let mut uyi = y.to_bits();
    let uti;

    let mut z: f64;

    uxi &= -1i64 as u64 >> 1;
    uyi &= -1i64 as u64 >> 1;
    if uxi < uyi {
        uti = uxi;
        uxi = uyi;
        uyi = uti;
    }

    let ex: i64 = (uxi >> 52) as i64;
    let ey: i64 = (uyi >> 52) as i64;
    x = f64::from_bits(uxi);
    y = f64::from_bits(uyi);

    if ey == 0x7ff {
        return y;
    }
    if ex == 0x7ff || uyi == 0 {
        return x;
    }

    if ex - ey > 64 {
        return x + y;
    }

    z = 1.;
    if ex > 0x3ff + 510 {
        z = x1p700;
        x *= x1p_700;
        y *= x1p_700;
    } else if ey < 0x3ff - 450 {
        z = x1p_700;
        x *= x1p700;
        y *= x1p700;
    }
    let (hx, lx) = sq(x);
    let (hy, ly) = sq(y);
    z * sqrt(ly + lx + hy + hx)
}
