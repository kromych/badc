//! Integer, range, known-bits, and address value lattice for IPSCCP.
//!
//! Forms a reduced product of inclusive signed intervals (`value_range::Range`)
//! and 64-bit bitwise known-zero/known-one masks (`KnownBits`), ordered:
//! `Top > {Int(k), Addr(a)} > Bounded(Range, KnownBits) > Bottom`.

use super::super::const_global_fold::AddrConst;
use super::super::value_range::{Range, UNIVERSE};
use crate::c5::ir::{BinOp, LoadKind};

/// Maximum `Range -> Range` widenings on one lattice cell before widening to
/// `Bottom`, guaranteeing strictly finite lattice height on loop phis.
pub(super) const MAX_RANGE_WIDENS: u8 = 4;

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
    pub fn from_product(r: Range, kb: KnownBits) -> Self {
        if let Some(k) = kb.as_const() {
            return LatVal::Int(k);
        }
        let (lo, hi) = r.bounds();
        if lo == hi {
            return LatVal::Int(lo as i64);
        }
        if r.is_universe() && kb.is_unknown() {
            LatVal::Bottom
        } else {
            LatVal::Bounded(r, kb)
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

/// Evaluate a comparison when at least one operand is a `Range` and the
/// result is settled for every value in the range(s).
pub(super) fn eval_range_compare(op: BinOp, lhs: LatVal, rhs: LatVal) -> Option<LatVal> {
    let (lr, rr) = (lhs.as_range()?, rhs.as_range()?);
    let (llo, lhi) = lr.bounds();
    let (rlo, rhi) = rr.bounds();
    let ans = match op {
        BinOp::Eq => (lhi < rlo || rhi < llo).then_some(0),
        BinOp::Ne => (lhi < rlo || rhi < llo).then_some(1),
        BinOp::Lt => {
            if lhi < rlo {
                Some(1)
            } else if llo >= rhi {
                Some(0)
            } else {
                None
            }
        }
        BinOp::Le => {
            if lhi <= rlo {
                Some(1)
            } else if llo > rhi {
                Some(0)
            } else {
                None
            }
        }
        BinOp::Gt => {
            if llo > rhi {
                Some(1)
            } else if lhi <= rlo {
                Some(0)
            } else {
                None
            }
        }
        BinOp::Ge => {
            if llo >= rhi {
                Some(1)
            } else if lhi < rlo {
                Some(0)
            } else {
                None
            }
        }
        _ => None,
    };
    ans.map(LatVal::Int)
}

/// Bitwise transfer function over `KnownBits`. Collapses to `LatVal::Int`
/// whenever all 64 bits become known (e.g. `(x << 3) & 7 == 0`).
pub(super) fn eval_known_bits_binop(op: BinOp, lhs: LatVal, rhs: LatVal) -> Option<LatVal> {
    let lk = lhs.known_bits();
    let rk = rhs.known_bits();
    match op {
        BinOp::And => {
            let kb = lk.bit_and(rk);
            (!kb.is_unknown()).then(|| LatVal::from_product(UNIVERSE, kb))
        }
        BinOp::Or => {
            let kb = lk.bit_or(rk);
            (!kb.is_unknown()).then(|| LatVal::from_product(UNIVERSE, kb))
        }
        BinOp::Xor => {
            let kb = lk.bit_xor(rk);
            (!kb.is_unknown()).then(|| LatVal::from_product(UNIVERSE, kb))
        }
        BinOp::Shl => {
            let LatVal::Int(k) = rhs else {
                return None;
            };
            if !(0..64).contains(&k) {
                return None;
            }
            let kb = lk.shl_const(k as u32);
            (!kb.is_unknown()).then(|| LatVal::from_product(UNIVERSE, kb))
        }
        BinOp::Shru => {
            let LatVal::Int(k) = rhs else {
                return None;
            };
            if !(0..64).contains(&k) {
                return None;
            }
            let kb = lk.shru_const(k as u32);
            (!kb.is_unknown()).then(|| LatVal::from_product(UNIVERSE, kb))
        }
        BinOp::Shr => {
            let LatVal::Int(k) = rhs else {
                return None;
            };
            if !(0..64).contains(&k) {
                return None;
            }
            let kb = lk.shr_const(k as u32);
            (!kb.is_unknown()).then(|| LatVal::from_product(UNIVERSE, kb))
        }
        BinOp::Eq => lk.known_ne(rk).then_some(LatVal::Int(0)),
        BinOp::Ne => lk.known_ne(rk).then_some(LatVal::Int(1)),
        _ => None,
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
}
