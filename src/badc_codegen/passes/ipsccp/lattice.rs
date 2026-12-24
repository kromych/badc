//! Integer, range, known-bits, and address value lattice for IPSCCP.
//!
//! Forms a reduced product of inclusive signed intervals (`value_range::Range`)
//! and 64-bit bitwise known-zero/known-one masks (`KnownBits`), ordered:
//! `Top > {Int(k), Addr(a)} > Bounded(Range, KnownBits) > Bottom`.

use super::super::const_global_fold::AddrConst;
use super::super::value_range::{Range, UNIVERSE, comparison, decide, extend_range, range_binop};
use crate::badc_codegen::ir::{BinOp, LoadKind};

/// Maximum `Range -> Range` widenings on one lattice cell before widening to
/// `Bottom`, guaranteeing strictly finite lattice height on loop phis.
pub(super) const MAX_RANGE_WIDENS: u8 = 2;

/// Bitwise abstract domain: bit `i` set in `zero` means bit `i` is proven 0;
/// bit `i` set in `one` means bit `i` is proven 1. Invariant: `zero & one == 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct KnownBits {
    pub zero: u64,
    pub one: u64,
}

impl KnownBits {
    pub const UNKNOWN: Self = Self { zero: 0, one: 0 };

    pub fn exact(v: i64) -> Self {
        let u = v as u64;
        Self { zero: !u, one: u }
    }

    pub fn join(self, other: Self) -> Self {
        Self {
            zero: self.zero & other.zero,
            one: self.one & other.one,
        }
    }

    pub fn as_const(self) -> Option<i64> {
        ((self.zero | self.one) == u64::MAX).then_some(self.one as i64)
    }

    pub fn is_nonzero(self) -> bool {
        self.one != 0
    }

    pub fn is_unknown(self) -> bool {
        self.zero == 0 && self.one == 0
    }

    pub fn known_ne(self, other: Self) -> bool {
        (self.zero & other.one) != 0 || (self.one & other.zero) != 0
    }

    pub fn bit_and(self, other: Self) -> Self {
        Self {
            zero: self.zero | other.zero,
            one: self.one & other.one,
        }
    }

    pub fn bit_or(self, other: Self) -> Self {
        Self {
            zero: self.zero & other.zero,
            one: self.one | other.one,
        }
    }

    pub fn bit_xor(self, other: Self) -> Self {
        Self {
            zero: (self.zero & other.zero) | (self.one & other.one),
            one: (self.zero & other.one) | (self.one & other.zero),
        }
    }

    pub fn shl_const(self, k: u32) -> Self {
        if k == 0 {
            return self;
        }
        Self {
            zero: (self.zero << k) | ((1u64 << k) - 1),
            one: self.one << k,
        }
    }

    pub fn shru_const(self, k: u32) -> Self {
        if k == 0 {
            return self;
        }
        Self {
            zero: (self.zero >> k) | (!0u64 << (64 - k)),
            one: self.one >> k,
        }
    }

    pub fn shr_const(self, k: u32) -> Self {
        if k == 0 {
            return self;
        }
        Self {
            zero: ((self.zero as i64) >> k) as u64,
            one: ((self.one as i64) >> k) as u64,
        }
    }

    pub fn extend_kind(self, kind: LoadKind) -> Self {
        match kind {
            LoadKind::U8 => Self {
                zero: self.zero | !0xFFu64,
                one: self.one & 0xFFu64,
            },
            LoadKind::U16 => Self {
                zero: self.zero | !0xFFFFu64,
                one: self.one & 0xFFFFu64,
            },
            LoadKind::U32 => Self {
                zero: self.zero | !0xFFFF_FFFFu64,
                one: self.one & 0xFFFF_FFFFu64,
            },
            LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => {
                let bits = match kind {
                    LoadKind::I8 => 8u32,
                    LoadKind::I16 => 16u32,
                    _ => 32u32,
                };
                let mask = (1u64 << bits) - 1;
                let sign = 1u64 << (bits - 1);
                let high = !mask;
                if (self.zero & sign) != 0 {
                    Self {
                        zero: (self.zero & mask) | high,
                        one: self.one & mask,
                    }
                } else if (self.one & sign) != 0 {
                    Self {
                        zero: self.zero & mask,
                        one: (self.one & mask) | high,
                    }
                } else {
                    Self {
                        zero: self.zero & mask,
                        one: self.one & mask,
                    }
                }
            }
            _ => self,
        }
    }
}

/// Integer and address value lattice:
/// `Top > {Int(k), Addr(a)} > Bounded(Range, KnownBits) > Bottom`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LatVal {
    Top,
    Int(i64),
    Addr(AddrConst),
    Bounded(Range, KnownBits),
    Bottom,
}

impl LatVal {
    pub fn from_product(r: Range, mut kb: KnownBits) -> Self {
        let (lo, hi) = r.bounds();
        if lo == hi {
            return LatVal::Int(lo as i64);
        }
        if lo >= 0 {
            let hi_u = hi as u64;
            let mask = if hi_u == 0 {
                0
            } else {
                u64::MAX >> hi_u.leading_zeros()
            };
            let extra_zero = !mask;
            if (kb.one & extra_zero) == 0 {
                kb.zero |= extra_zero;
            }
        }
        if let Some(k) = kb.as_const() {
            return LatVal::Int(k);
        }
        if r.is_universe() && kb.is_unknown() {
            LatVal::Bottom
        } else {
            LatVal::Bounded(r, kb)
        }
    }

    pub fn range(self) -> Range {
        match self {
            LatVal::Int(k) => Range::exact(k),
            LatVal::Bounded(r, _) => r,
            LatVal::Top | LatVal::Addr(_) | LatVal::Bottom => UNIVERSE,
        }
    }

    pub fn known_bits(self) -> KnownBits {
        match self {
            LatVal::Int(k) => KnownBits::exact(k),
            LatVal::Bounded(_, kb) => kb,
            LatVal::Top | LatVal::Addr(_) | LatVal::Bottom => KnownBits::UNKNOWN,
        }
    }

    pub fn is_definitely_nonzero(self) -> bool {
        match self {
            LatVal::Int(k) => k != 0,
            LatVal::Addr(_) => true,
            LatVal::Bounded(r, kb) => {
                let (lo, hi) = r.bounds();
                lo > 0 || hi < 0 || kb.is_nonzero()
            }
            LatVal::Top | LatVal::Bottom => false,
        }
    }

    pub fn join(self, other: LatVal, widens: &mut u8) -> LatVal {
        match (self, other) {
            (LatVal::Top, x) | (x, LatVal::Top) => x,
            (LatVal::Bottom, _) | (_, LatVal::Bottom) => LatVal::Bottom,
            (LatVal::Addr(a), LatVal::Addr(b)) if a == b => LatVal::Addr(a),
            (LatVal::Addr(_), _) | (_, LatVal::Addr(_)) => LatVal::Bottom,
            (LatVal::Int(a), LatVal::Int(b)) if a == b => LatVal::Int(a),
            (LatVal::Int(a), LatVal::Int(b)) => {
                let r = Range::exact(a).hull(Range::exact(b));
                let kb = KnownBits::exact(a).join(KnownBits::exact(b));
                Self::from_product(r, kb)
            }
            (LatVal::Bounded(r, kb), LatVal::Int(a)) | (LatVal::Int(a), LatVal::Bounded(r, kb)) => {
                let merged_kb = kb.join(KnownBits::exact(a));
                let merged_r = r.hull(Range::exact(a));
                let final_r = if merged_r == r {
                    r
                } else if merged_r.is_universe() || *widens >= MAX_RANGE_WIDENS {
                    UNIVERSE
                } else {
                    *widens += 1;
                    merged_r
                };
                Self::from_product(final_r, merged_kb)
            }
            (LatVal::Bounded(ra, kba), LatVal::Bounded(rb, kbb)) => {
                let merged_kb = kba.join(kbb);
                let merged_r = ra.hull(rb);
                let final_r = if merged_r == ra {
                    ra
                } else if merged_r.is_universe() || *widens >= MAX_RANGE_WIDENS {
                    UNIVERSE
                } else {
                    *widens += 1;
                    merged_r
                };
                Self::from_product(final_r, merged_kb)
            }
        }
    }

    pub fn as_range(self) -> Option<Range> {
        match self {
            LatVal::Int(k) => Some(Range::exact(k)),
            LatVal::Bounded(r, _) if !r.is_universe() => Some(r),
            _ => None,
        }
    }
}

/// Narrow `r` to what a 32-bit comparison reads out of an operand register.
fn narrow_cmp_range(op: BinOp, r: Range, narrow: bool) -> Range {
    if !narrow {
        return r;
    }
    let kind = if comparison(op) == Some(true) {
        LoadKind::U32
    } else {
        LoadKind::I32
    };
    let w = extend_range(kind).unwrap_or(UNIVERSE);
    if w.contains(r) { r } else { w }
}

/// Bitwise transfer function for shift/logic ops returning updated `KnownBits`.
pub(super) fn eval_known_bits_shift(op: BinOp, lk: KnownBits, by: i64) -> KnownBits {
    if !(0..64).contains(&by) {
        return KnownBits::UNKNOWN;
    }
    let k = by as u32;
    match op {
        BinOp::Shl => lk.shl_const(k),
        BinOp::Shru => lk.shru_const(k),
        BinOp::Shr => lk.shr_const(k),
        _ => KnownBits::UNKNOWN,
    }
}

fn eval_known_bits_op(op: BinOp, lk: KnownBits, rhs: LatVal) -> KnownBits {
    let rk = rhs.known_bits();
    match op {
        BinOp::And => lk.bit_and(rk),
        BinOp::Or => lk.bit_or(rk),
        BinOp::Xor => lk.bit_xor(rk),
        BinOp::Shl | BinOp::Shru | BinOp::Shr => match rhs {
            LatVal::Int(k) => eval_known_bits_shift(op, lk, k),
            _ => KnownBits::UNKNOWN,
        },
        _ => KnownBits::UNKNOWN,
    }
}

/// Combined reduced-product transfer function for a pure integer binary op.
pub(super) fn eval_binop(op: BinOp, lhs: LatVal, rhs: LatVal, narrow_cmp32: bool) -> LatVal {
    if comparison(op).is_some() {
        let lr = narrow_cmp_range(op, lhs.range(), narrow_cmp32);
        let rr = narrow_cmp_range(op, rhs.range(), narrow_cmp32);
        if let Some(ans) = decide(op, lr, rr) {
            return LatVal::Int(i64::from(ans));
        }
        if matches!(op, BinOp::Eq | BinOp::Ne) {
            let mut lk = lhs.known_bits();
            let mut rk = rhs.known_bits();
            if narrow_cmp32 {
                lk.zero &= 0xFFFF_FFFF;
                lk.one &= 0xFFFF_FFFF;
                rk.zero &= 0xFFFF_FFFF;
                rk.one &= 0xFFFF_FFFF;
            }
            if lk.known_ne(rk) {
                return LatVal::Int(i64::from(op == BinOp::Ne));
            }
        }
        return LatVal::from_product(Range::from_bounds(0, 1), KnownBits::UNKNOWN);
    }
    let r = range_binop(op, lhs.range(), rhs.range());
    let kb = eval_known_bits_op(op, lhs.known_bits(), rhs);
    LatVal::from_product(r, kb)
}

#[cfg(test)]
fn eval_known_bits_binop(op: BinOp, lhs: LatVal, rhs: LatVal) -> Option<LatVal> {
    let kb = eval_known_bits_op(op, lhs.known_bits(), rhs);
    match op {
        BinOp::Eq => lhs
            .known_bits()
            .known_ne(rhs.known_bits())
            .then_some(LatVal::Int(0)),
        BinOp::Ne => lhs
            .known_bits()
            .known_ne(rhs.known_bits())
            .then_some(LatVal::Int(1)),
        _ => (!kb.is_unknown()).then(|| LatVal::from_product(UNIVERSE, kb)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_bits_reduced_product_laws() {
        let mut w = 0;
        let a = LatVal::Int(4);
        let b = LatVal::Int(6);
        let j = a.join(b, &mut w);
        assert_eq!(j.join(j, &mut w), j); // idempotent
        assert_eq!(a.join(b, &mut w), b.join(a, &mut w)); // commutative
        assert!(j.is_definitely_nonzero());
        // Low bit is 0 in both 4 and 6 -> `(j & 1) == 0`.
        let masked = eval_known_bits_binop(BinOp::And, j, LatVal::Int(1));
        assert_eq!(masked, Some(LatVal::Int(0)));
        // Bit 2 is 1 in both 4 and 6 -> `(j & 4) == 4`.
        let bit2 = eval_known_bits_binop(BinOp::And, j, LatVal::Int(4));
        assert_eq!(bit2, Some(LatVal::Int(4)));
    }

    /// A cell's range widens at most twice; the third widening drops it to
    /// `Bottom`, which bounds the updates of a loop-carried cell.
    #[test]
    fn a_range_cell_falls_to_bottom_on_its_third_widening() {
        let mut widens = 0;
        let mut cell = LatVal::Int(-1).join(LatVal::Int(0), &mut widens);
        for k in 1..=2 {
            cell = cell.join(LatVal::Int(k), &mut widens);
            assert_eq!(cell.as_range(), Some(Range::from_bounds(-1, i128::from(k))));
        }
        assert_eq!(cell.join(LatVal::Int(3), &mut widens), LatVal::Bottom);
    }
}
