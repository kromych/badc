//! Integer comparisons decided by a dominating branch condition.
//!
//! Every other `-O` fold reads an operand that is already an immediate.
//! A comparison whose answer follows from the condition guarding the
//! block it sits in has no immediate anywhere, so it stayed a runtime
//! test and the arm it selects stayed live -- including an arm holding a
//! build-time-assert call the source expects to be unreachable.
//!
//! Two ranges bound each value. [`def_ranges`] is what the definition
//! alone says, iterated to a settled table so a phi is
//! bounded by the hull of what reaches it -- which is how a loop-carried
//! state variable is bounded by the states it can hold, and under the
//! [`iv`] facts ([`Ranges::compute_assuming`]) a counter's phi by its type.
//! On top of that a
//! range per expression is carried down the dominator tree: entering a
//! block whose only predecessor ends in a conditional branch, the
//! condition's comparison holds (or its negation does) on every path in,
//! so the compared expression's range narrows for that subtree. Where
//! the condition reaches the compared value through a step that
//! preserves the comparison -- a mask that clears no bit the operand can
//! hold, an exclusive-or or constant offset under an equality -- the
//! comparison is rewritten onto that value and the bound recorded there
//! too, along with the comparison's own answer and its negation. Of two
//! values without a bound the walk keeps the [`Order`]. A
//! comparison the ranges settle, or one a dominating branch already
//! answered, is rewritten to that answer, which is what the branch
//! folder and the unreachable-block prune in
//! [`super::simplify_branches`] consume.
//!
//! Ranges are keyed by expression rather than by value id, so a
//! re-materialized operand -- the same extension of the same value
//! emitted in two blocks -- reads the fact recorded for the other. The
//! key covers only pure arithmetic; a load or a call is opaque, so
//! nothing is carried across a write to memory. A store is the one
//! write that also establishes something: a later read of the location
//! it wrote produces the value it stored, so the stored value's bounds
//! become the reading's, which is how a local whose address escaped --
//! and which therefore keeps its frame slot -- is still bounded by what
//! the body last assigned to it.
//!
//! `run_one` takes an entry range per parameter, which
//! [`super::ipa_const_param`] derives from the call sites of a function
//! only this translation unit can reach. `Inst::ParamRef` is the
//! parameter's entry value, so that range bounds every read of it.

use crate::hash::HashMap;
use alloc::vec::Vec;

use crate::badc_codegen::ssa::mem2reg::SuccGraph;

use crate::badc_codegen::ir::{
    BinOp, BitCountOp, BlockId, FpCastKind, FunctionSsa, Inst, LoadKind, StoreKind, Terminator,
    ValueId,
};

pub(crate) mod iv;

/// Inclusive bounds on a value's 64-bit register contents, read as a
/// signed integer. `i128` so intersection and the +-1 steps below cannot
/// overflow at the extremes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Range {
    lo: i128,
    hi: i128,
}

pub(crate) const UNIVERSE: Range = Range {
    lo: i64::MIN as i128,
    hi: i64::MAX as i128,
};

impl Range {
    pub(crate) fn exact(v: i64) -> Self {
        Range {
            lo: v as i128,
            hi: v as i128,
        }
    }

    pub(crate) fn from_bounds(lo: i128, hi: i128) -> Self {
        Range { lo, hi }
    }

    pub(crate) fn meet(self, other: Range) -> Range {
        Range {
            lo: self.lo.max(other.lo),
            hi: self.hi.min(other.hi),
        }
    }

    /// Smallest range containing both. Used to join what the separate
    /// call sites of one function pass for a parameter.
    pub(crate) fn hull(self, other: Range) -> Range {
        Range {
            lo: self.lo.min(other.lo),
            hi: self.hi.max(other.hi),
        }
    }

    pub(crate) fn is_universe(self) -> bool {
        self == UNIVERSE
    }

    pub(crate) fn bounds(self) -> (i128, i128) {
        (self.lo, self.hi)
    }

    /// Widening: an endpoint that moved outward goes to the first bound
    /// beyond it of the 8-, 16- and 32-bit ranges and the register's, so
    /// the result fits every width the hull fits, and an endpoint takes
    /// each bound at most once.
    fn widen(self, other: Range) -> Range {
        const LO: [i128; 5] = [0, -0x80, -0x8000, -0x8000_0000, i64::MIN as i128];
        const HI: [i128; 8] = [
            -1,
            0x7f,
            0xff,
            0x7fff,
            0xffff,
            0x7fff_ffff,
            0xffff_ffff,
            i64::MAX as i128,
        ];
        let hull = self.hull(other);
        Range {
            lo: match hull.lo < self.lo {
                true => LO.into_iter().find(|&b| b <= hull.lo).unwrap_or(hull.lo),
                false => self.lo,
            },
            hi: match hull.hi > self.hi {
                true => HI.into_iter().find(|&b| b >= hull.hi).unwrap_or(hull.hi),
                false => self.hi,
            },
        }
    }

    /// Whether an extension from `kind` is the identity on the range.
    pub(crate) fn fits(self, kind: LoadKind) -> bool {
        extend_range(kind).is_some_and(|w| w.contains(self))
    }

    pub(crate) fn high_word_clear(self) -> bool {
        self.lo >= 0 && self.hi <= 0xffff_ffff
    }

    /// Whether `x & k == x` for every `x` in the range.
    pub(crate) fn kept_by_mask(self, k: i64) -> bool {
        self.non_negative() && (k as i128) & low_mask_above(self.hi) == low_mask_above(self.hi)
    }

    pub(crate) fn contains(self, other: Range) -> bool {
        self.lo <= other.lo && other.hi <= self.hi
    }

    /// True when every value in the range is non-negative, so the
    /// unsigned reading of the register equals the signed one.
    fn non_negative(self) -> bool {
        self.lo >= 0
    }
}

/// Inclusive bounds on a value read as an unsigned integer. One from below
/// alone leaves the sign bit open, so it has no [`Range`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Unsigned {
    lo: u64,
    hi: u64,
}

/// What [`Facts`] holds of an expression.
trait Bounds: Copy + PartialEq {
    const ALL: Self;
    fn meet(self, other: Self) -> Self;
}

impl Bounds for Range {
    const ALL: Range = UNIVERSE;
    fn meet(self, other: Range) -> Range {
        Range::meet(self, other)
    }
}

impl Bounds for Unsigned {
    const ALL: Unsigned = Unsigned {
        lo: 0,
        hi: u64::MAX,
    };
    fn meet(self, other: Unsigned) -> Unsigned {
        Unsigned {
            lo: self.lo.max(other.lo),
            hi: self.hi.min(other.hi),
        }
    }
}

impl Unsigned {
    fn exact(k: i64) -> Self {
        Unsigned {
            lo: k as u64,
            hi: k as u64,
        }
    }

    /// The same values as `r`, if they are all on one side of zero.
    fn of(r: Range) -> Self {
        let (Ok(lo), Ok(hi)) = (i64::try_from(r.lo), i64::try_from(r.hi)) else {
            return Self::ALL;
        };
        match (lo < 0) == (hi < 0) {
            true => Unsigned {
                lo: lo as u64,
                hi: hi as u64,
            },
            false => Self::ALL,
        }
    }

    /// The values plus `k`, if that wraps for none of them.
    fn moved(self, k: i64) -> Option<Self> {
        Some(Unsigned {
            lo: self.lo.checked_add_signed(k)?,
            hi: self.hi.checked_add_signed(k)?,
        })
    }

    /// Both sides of a comparison that holds.
    fn ordered(self, op: BinOp, other: Self) -> Option<(Self, Self)> {
        let below = |hi| Unsigned { lo: 0, hi };
        let above = |lo| Unsigned { lo, hi: u64::MAX };
        let without = |a: Self, b: Self| match b.lo == b.hi {
            true if a.lo == b.lo => above(a.lo.saturating_add(1)),
            true if a.hi == b.lo => below(a.hi.saturating_sub(1)),
            _ => Self::ALL,
        };
        let (l, r) = match op {
            BinOp::Ult => (
                below(other.hi.checked_sub(1)?),
                above(self.lo.checked_add(1)?),
            ),
            BinOp::Ule => (below(other.hi), above(self.lo)),
            BinOp::Ugt | BinOp::Uge => {
                let (r, l) = other.ordered(swapped(op), self)?;
                return Some((l, r));
            }
            BinOp::Eq => (other, self),
            BinOp::Ne => (without(self, other), without(other, self)),
            _ => return None,
        };
        Some((self.meet(l), other.meet(r)))
    }

    /// Whether a comparison holds for all values of both.
    fn decide(self, op: BinOp, other: Self) -> Option<bool> {
        let (below, not_above) = (self.hi < other.lo, self.hi <= other.lo);
        let (above, not_below) = (self.lo > other.hi, self.lo >= other.hi);
        let is_one = self.lo == self.hi && self == other;
        let answer = |yes: bool, no: bool| (yes || no).then_some(yes);
        match op {
            BinOp::Ult => answer(below, not_below),
            BinOp::Ule => answer(not_above, above),
            BinOp::Ugt => answer(above, not_above),
            BinOp::Uge => answer(not_below, below),
            BinOp::Eq => answer(is_one, below || above),
            BinOp::Ne => answer(below || above, is_one),
            _ => None,
        }
    }
}

/// The outcomes that comparing two integers can have, as bits of
/// [`Order::accepted`]: read as signed ones, and as unsigned. Equal values are
/// so in both.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Order {
    signed: u8,
    unsigned: u8,
}

impl Bounds for Order {
    const ALL: Order = Order::ANY;
    fn meet(self, other: Order) -> Order {
        Order::meet(self, other)
    }
}

impl Order {
    pub(super) const ANY: Order = Order {
        signed: 7,
        unsigned: 7,
    };
    pub(super) const EQUAL: Order = Order {
        signed: 2,
        unsigned: 2,
    };

    /// The outcomes that `op` accepts -- 1 for less, 2 for equal, 4 for greater
    /// -- and whether it reads unsigned values; a test for equality has no
    /// order. One of the three holds for any two integers, so `op` fails for
    /// the others. Floating-point values, which may be unordered, are compared
    /// by operations of their own.
    fn accepted(op: BinOp) -> Option<(u8, Option<bool>)> {
        Some(match op {
            BinOp::Eq => (2, None),
            BinOp::Ne => (5, None),
            BinOp::Lt => (1, Some(false)),
            BinOp::Le => (3, Some(false)),
            BinOp::Gt => (4, Some(false)),
            BinOp::Ge => (6, Some(false)),
            BinOp::Ult => (1, Some(true)),
            BinOp::Ule => (3, Some(true)),
            BinOp::Ugt => (4, Some(true)),
            BinOp::Uge => (6, Some(true)),
            _ => return None,
        })
    }

    /// What is left where `op` holds, or where it does not.
    pub(super) fn of(op: BinOp, holds: bool) -> Option<Order> {
        let (accepted, order) = Self::accepted(op)?;
        let some = if holds { accepted } else { accepted ^ 7 };
        let (signed, unsigned) = match order {
            None => (some, some),
            Some(false) => (some, 7),
            Some(true) => (7, some),
        };
        Some(Order { signed, unsigned }.settled())
    }

    fn settled(self) -> Order {
        let is_equal = self.signed == 2 || self.unsigned == 2;
        let may_be_equal = self.signed & self.unsigned & 2;
        let of = |some: u8| {
            if is_equal {
                some & 2
            } else {
                some & 5 | may_be_equal
            }
        };
        Order {
            signed: of(self.signed),
            unsigned: of(self.unsigned),
        }
    }

    pub(super) fn meet(self, other: Order) -> Order {
        Order {
            signed: self.signed & other.signed,
            unsigned: self.unsigned & other.unsigned,
        }
        .settled()
    }

    /// The same of the two values in the other order.
    pub(super) fn swapped(self) -> Order {
        let of = |some: u8| (some & 1) << 2 | some & 2 | some >> 2;
        Order {
            signed: of(self.signed),
            unsigned: of(self.unsigned),
        }
    }

    /// Whether `op` holds, if that is the same for all of them.
    pub(super) fn decide(self, op: BinOp) -> Option<bool> {
        let (accepted, order) = Self::accepted(op)?;
        let some = match order {
            Some(true) => self.unsigned,
            _ => self.signed,
        };
        match some & accepted {
            _ if some == 0 => None,
            0 => Some(false),
            both => (both == some).then_some(true),
        }
    }
}

/// Expression identity: `(tag, a, b, imm)`. Two instructions with the
/// same key compute the same value wherever both are in scope, because
/// their operands are SSA values. Pure integer arithmetic and
/// non-volatile loads get a structural key over canonical operand ids;
/// everything else keys on its own canonical id. A load key names the
/// value memory held at the read, so facts under one are only sound
/// until something writes memory; the walk in [`run_one`] wipes them at
/// every potential write and at every join.
type Key = (u8, u32, u32, i64);

fn opaque_key(v: ValueId) -> Key {
    (0, v, 0, 0)
}

fn is_load_key(k: Key) -> bool {
    (5..=7).contains(&k.0)
}

/// The operand reading of a comparison. A comparison `narrow` marked
/// reads the low word of each operand, sign-extended under a signed or
/// equality operator and zero-extended under an unsigned one; after
/// `drop_redundant_extend` its operand can be a value whose register
/// holds other bits above bit 31, so what the comparison bounds is the
/// extension and not the value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Width {
    Full,
    Sext32,
    Zext32,
}

fn width_of(func: &FunctionSsa, cmp: ValueId, op: BinOp) -> Width {
    if !super::narrow::is_cmp32(&func.cmp32, cmp) {
        Width::Full
    } else if comparison(op) == Some(true) {
        Width::Zext32
    } else {
        Width::Sext32
    }
}

/// Opcode field of a comparison's key: a 32-bit comparison is a
/// different function of its operands than the 64-bit one.
fn cmp_code(op: BinOp, narrow: bool) -> u32 {
    binop_code(op) | if narrow { 1 << 16 } else { 0 }
}

/// Canonical id per value, and the first instruction of each key: the
/// first instruction computing the same pure expression. Address chains
/// re-materialized per block (`LocalAddr` + constant offset, the same
/// field read twice) collapse onto one identity, which is what lets a
/// branch fact recorded for one read reach the other.
struct Numbering {
    canon: Vec<ValueId>,
    first: HashMap<Key, ValueId>,
}

impl Numbering {
    fn of(&self, v: ValueId) -> ValueId {
        self.canon.get(v as usize).copied().unwrap_or(v)
    }

    /// The canonical id of `Extend { v, I32 }` (signed) or
    /// `v & 0xffff_ffff`, when the function computes it.
    fn extension_of(&self, v: ValueId, signed: bool) -> Option<ValueId> {
        let key = match signed {
            true => (8, self.of(v), load_kind_code(LoadKind::I32), 0),
            false => (9, self.of(v), cmp_code(BinOp::And, false), 0xffff_ffff),
        };
        self.first.get(&key).copied()
    }
}

fn value_numbers(func: &FunctionSsa) -> Numbering {
    let insts = func.insts.as_slice();
    let mut canon: Vec<ValueId> = (0..insts.len() as ValueId).collect();
    let mut table: HashMap<Key, ValueId> = HashMap::default();
    for i in 0..insts.len() {
        let c = |v: ValueId| canon.get(v as usize).copied().unwrap_or(v);
        // A 32-bit compare or division is another function of its operands.
        let narrow = super::narrow::is_cmp32(&func.cmp32, i as ValueId)
            || super::narrow::is_narrow_div(func, i as ValueId);
        // Address-materialization immediates (`ImmData`, `ImmCode`,
        // `ImmExtCode`, `TlsAddr`) stay on their own ids: their operand
        // is a placeholder a per-instruction fixup resolves, so equal
        // operands can name different symbols.
        let key: Key = match &insts[i] {
            Inst::Imm(k) => (1, 0, 0, *k),
            Inst::LocalAddr(off) => (5, 0, 0, *off),
            Inst::ParamRef { idx, kind } => (7, (*idx), load_kind_code(*kind), 0),
            Inst::Extend { value, kind, .. } if !matches!(kind, LoadKind::F32 | LoadKind::F64) => {
                (8, c(*value), load_kind_code(*kind), 0)
            }
            Inst::BinopI { op, lhs, rhs_imm } if is_pure_int(*op) => {
                (9, c(*lhs), cmp_code(*op, narrow), *rhs_imm)
            }
            Inst::Binop { op, lhs, rhs } if is_pure_int(*op) => {
                (10, c(*lhs), c(*rhs), cmp_code(*op, narrow).into())
            }
            _ => continue,
        };
        match table.get(&key) {
            Some(&first) => canon[i] = first,
            None => {
                table.insert(key, i as ValueId);
            }
        }
    }
    Numbering {
        canon,
        first: table,
    }
}

/// Key for a value read as an operand. A load keys on its own id: the
/// value is whatever memory held when the load ran, which no expression
/// over the current memory state describes once something has written
/// in between.
fn key_of(func: &FunctionSsa, canon: &[ValueId], v: ValueId) -> Key {
    let c = |x: ValueId| canon.get(x as usize).copied().unwrap_or(x);
    let narrow = super::narrow::is_cmp32(&func.cmp32, v) || super::narrow::is_narrow_div(func, v);
    match func.insts.get(v as usize) {
        Some(Inst::Imm(k)) => (1, 0, 0, *k),
        Some(Inst::Extend { value, kind, .. }) => (2, c(*value), load_kind_code(*kind), 0),
        Some(Inst::BinopI { op, lhs, rhs_imm }) if is_pure_int(*op) => {
            (3, c(*lhs), cmp_code(*op, narrow), *rhs_imm)
        }
        Some(Inst::Binop { op, lhs, rhs }) if is_pure_int(*op) => {
            (4, c(*lhs), c(*rhs), cmp_code(*op, narrow).into())
        }
        _ => opaque_key(c(v)),
    }
}

/// The key of the [`Order`] of two values that a comparison reads at one width,
/// and whether it is that of `b` and `a`.
fn pair_key(canon: &[ValueId], a: ValueId, b: ValueId, narrow: bool) -> (Key, bool) {
    let of = |v: ValueId| canon.get(v as usize).copied().unwrap_or(v);
    let (a, b) = (of(a), of(b));
    ((11, a.min(b), a.max(b), narrow.into()), a > b)
}

/// The part of an indexed load's key past its base and index.
fn indexed_key(ext: crate::badc_codegen::ir::IndexExt, scale: u8, kind: LoadKind) -> i64 {
    ((ext as i64) << 16) | ((scale as i64) << 8) | load_kind_code(kind) as i64
}

/// Positional key for what a load of this shape produces from the
/// current memory state. Sound to read or write only at a walk point
/// where the described load's execution is not separated from the
/// point by a potential memory write; [`run_one`] wipes these keys at
/// every such write and every join.
fn load_expr_key(insts: &[Inst], canon: &[ValueId], v: ValueId) -> Option<Key> {
    let c = |x: ValueId| canon.get(x as usize).copied().unwrap_or(x);
    match insts.get(v as usize) {
        Some(Inst::Load {
            addr,
            disp,
            kind,
            volatile: false,
            ..
        }) => Some((5, c(*addr), load_kind_code(*kind), *disp as i64)),
        Some(Inst::LoadLocal {
            off,
            disp,
            kind,
            volatile: false,
        }) => Some((6, *disp as u32, load_kind_code(*kind), *off)),
        Some(Inst::LoadIndexed {
            base,
            index,
            index_ext,
            scale,
            kind,
            ..
        }) => Some((
            7,
            c(*base),
            c(*index),
            indexed_key(*index_ext, *scale, *kind),
        )),
        _ => None,
    }
}

/// The integer load kinds that read back exactly the bytes a store of
/// `kind` wrote. A float store leaves no integer reading.
fn load_kinds_of_store(kind: StoreKind) -> &'static [LoadKind] {
    match kind {
        StoreKind::I8 => &[LoadKind::I8, LoadKind::U8],
        StoreKind::I16 => &[LoadKind::I16, LoadKind::U16],
        StoreKind::I32 => &[LoadKind::I32, LoadKind::U32],
        StoreKind::I64 => &[LoadKind::I64],
        StoreKind::F32
        | StoreKind::F64
        | StoreKind::F80
        | StoreKind::F128
        | StoreKind::V128
        | StoreKind::V256
        | StoreKind::V512 => &[],
    }
}

/// What a store establishes about a later load of the location it
/// wrote: `(load key, range)` per load kind that reads the store back
/// unchanged.
///
/// The store writes the low bytes of its value and the load extends
/// them again, so the round trip is the identity exactly when the
/// value's range already lies inside the window the load's own kind
/// produces (C99 6.3.1.3 -- a value representable in the accessed type
/// converts to itself). Outside that window the bytes still round trip,
/// but the extension changes the value, and the load's own width range
/// already says everything then.
///
/// A volatile store is excluded: the object may change between the
/// write and the read by means outside the abstract machine (C99
/// 6.7.3p6), so what was written does not bound what is read.
fn stored_facts(
    canon: &[ValueId],
    inst: &Inst,
    mut range_of: impl FnMut(ValueId) -> Range,
) -> Vec<(Key, Range)> {
    let c = |x: ValueId| canon.get(x as usize).copied().unwrap_or(x);
    let (kinds, value, key_for): (_, _, &dyn Fn(LoadKind) -> Key) = match inst {
        Inst::Store {
            addr,
            disp,
            value,
            kind,
            volatile: false,
            ..
        } => (load_kinds_of_store(*kind), *value, &|k| {
            (5, c(*addr), load_kind_code(k), *disp as i64)
        }),
        Inst::StoreLocal {
            off,
            disp,
            value,
            kind,
            volatile: false,
            ..
        } => (load_kinds_of_store(*kind), *value, &|k| {
            (6, *disp as u32, load_kind_code(k), *off)
        }),
        Inst::StoreIndexed {
            base,
            index,
            index_ext,
            scale,
            value,
            kind,
            ..
        } => (load_kinds_of_store(*kind), *value, &|k| {
            (7, c(*base), c(*index), indexed_key(*index_ext, *scale, k))
        }),
        _ => return Vec::new(),
    };
    if kinds.is_empty() {
        return Vec::new();
    }
    let r = range_of(value);
    if r.is_universe() {
        return Vec::new();
    }
    kinds
        .iter()
        .filter(|&&k| extend_range(k).is_none_or(|w| w.contains(r)))
        .map(|&k| (key_for(k), r))
        .collect()
}

fn load_kind_code(k: LoadKind) -> u32 {
    match k {
        LoadKind::I64 => 0,
        LoadKind::U8 => 1,
        LoadKind::I8 => 2,
        LoadKind::I32 => 3,
        LoadKind::U32 => 4,
        LoadKind::I16 => 5,
        LoadKind::U16 => 6,
        LoadKind::F32 => 7,
        LoadKind::F64 => 8,
        LoadKind::F80 => 9,
        LoadKind::F128 => 10,
        LoadKind::V128 => 11,
        LoadKind::V256 => 12,
        LoadKind::V512 => 13,
        LoadKind::SveVector => 14,
        LoadKind::SvePredicate => 15,
    }
}

fn binop_code(op: BinOp) -> u32 {
    op as u32
}

/// Integer operators whose result is a function of the operand values
/// alone. The floating-point opcodes are excluded: their results are
/// not integers and the ranges here would not describe them.
fn is_pure_int(op: BinOp) -> bool {
    !crate::badc_codegen::ir::is_fp_op(op)
}

/// Integer comparison operators, with whether they read their operands
/// as unsigned.
pub(crate) fn comparison(op: BinOp) -> Option<bool> {
    Some(match op {
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => false,
        BinOp::Ult | BinOp::Ugt | BinOp::Ule | BinOp::Uge => true,
        _ => return None,
    })
}

/// The comparison that is false exactly where `op` is true. Both read
/// a total order, so the negation is the complementary operator.
fn negate(op: BinOp) -> Option<BinOp> {
    Some(match op {
        BinOp::Eq => BinOp::Ne,
        BinOp::Ne => BinOp::Eq,
        BinOp::Lt => BinOp::Ge,
        BinOp::Ge => BinOp::Lt,
        BinOp::Gt => BinOp::Le,
        BinOp::Le => BinOp::Gt,
        BinOp::Ult => BinOp::Uge,
        BinOp::Uge => BinOp::Ult,
        BinOp::Ugt => BinOp::Ule,
        BinOp::Ule => BinOp::Ugt,
        _ => return None,
    })
}

/// Key of the expression `lhs op imm`, as [`key_of`] gives it for an
/// instruction computing that comparison at the same width.
fn cmp_key(canon: &[ValueId], lhs: ValueId, op: BinOp, imm: i64, narrow: bool) -> Key {
    let c = canon.get(lhs as usize).copied().unwrap_or(lhs);
    (3, c, cmp_code(op, narrow), imm)
}

/// Bounds an extension's result takes from the width it reads.
pub(crate) fn extend_range(kind: LoadKind) -> Option<Range> {
    Some(match kind {
        LoadKind::I64 => return None,
        LoadKind::U8 => Range { lo: 0, hi: 0xff },
        LoadKind::I8 => Range {
            lo: -0x80,
            hi: 0x7f,
        },
        LoadKind::U16 => Range { lo: 0, hi: 0xffff },
        LoadKind::I16 => Range {
            lo: -0x8000,
            hi: 0x7fff,
        },
        LoadKind::U32 => Range {
            lo: 0,
            hi: 0xffff_ffff,
        },
        LoadKind::I32 => Range {
            lo: i32::MIN as i128,
            hi: i32::MAX as i128,
        },
        LoadKind::F32
        | LoadKind::F64
        | LoadKind::F80
        | LoadKind::F128
        | LoadKind::V128
        | LoadKind::V256
        | LoadKind::V512
        | LoadKind::SveVector
        | LoadKind::SvePredicate => {
            return None;
        }
    })
}

/// Scoped fact map: bounds per expression key, with an undo log so the
/// dominator-tree walk can drop a subtree's facts on the way back up.
struct Facts<B> {
    live: HashMap<Key, B>,
    undo: Vec<(Key, Option<B>)>,
    /// Every load key holding a bound, possibly repeated and possibly
    /// stale, so a wipe visits the bounded load facts rather than the map.
    bounded_loads: Vec<Key>,
    /// Keys the wipes have visited. The scaling test reads it.
    wipe_visits: usize,
}

impl<B> Default for Facts<B> {
    fn default() -> Self {
        Facts {
            live: HashMap::default(),
            undo: Vec::new(),
            bounded_loads: Vec::new(),
            wipe_visits: 0,
        }
    }
}

impl<B: Bounds> Facts<B> {
    fn get(&self, key: Key) -> B {
        self.live.get(&key).copied().unwrap_or(B::ALL)
    }

    fn set(&mut self, key: Key, r: B) {
        if self.get(key) == r {
            return;
        }
        let prev = self.live.insert(key, r);
        self.undo.push((key, prev));
        self.note_bound(key, r);
    }

    fn note_bound(&mut self, key: Key, r: B) {
        if is_load_key(key) && r != B::ALL {
            self.bounded_loads.push(key);
        }
    }

    /// Narrow `key` and report whether the result is empty, which means
    /// the block cannot be entered under this fact.
    fn narrow(&mut self, key: Key, r: B) {
        let merged = self.get(key).meet(r);
        self.set(key, merged);
    }

    fn mark(&self) -> usize {
        self.undo.len()
    }

    fn rewind(&mut self, mark: usize) {
        while self.undo.len() > mark {
            let (key, prev) = self.undo.pop().expect("mark is a prior length");
            match prev {
                Some(r) => {
                    self.live.insert(key, r);
                    self.note_bound(key, r);
                }
                None => {
                    self.live.remove(&key);
                }
            }
        }
    }

    /// Drop every load-keyed fact (undo-logged): memory may have
    /// changed, so what a read produced no longer bounds what the same
    /// read produces next.
    fn wipe_loads(&mut self) {
        let stale = core::mem::take(&mut self.bounded_loads);
        self.wipe_visits += stale.len();
        for key in stale {
            if self.get(key) != B::ALL {
                self.set(key, B::ALL);
            }
        }
    }
}

/// Answer a comparison from its operand ranges, or `None` when the
/// ranges overlap enough to leave it open.
pub(crate) fn decide(op: BinOp, a: Range, b: Range) -> Option<bool> {
    let unsigned = comparison(op)?;
    if unsigned && !(a.non_negative() && b.non_negative()) {
        return None;
    }
    let lt = a.hi < b.lo;
    let gt = a.lo > b.hi;
    let eq = a.lo == a.hi && b.lo == b.hi && a.lo == b.lo;
    Some(match op {
        BinOp::Eq => {
            if eq {
                true
            } else if lt || gt {
                false
            } else {
                return None;
            }
        }
        BinOp::Ne => {
            if eq {
                false
            } else if lt || gt {
                true
            } else {
                return None;
            }
        }
        BinOp::Lt | BinOp::Ult => {
            if lt {
                true
            } else if a.lo >= b.hi {
                false
            } else {
                return None;
            }
        }
        BinOp::Le | BinOp::Ule => {
            if a.hi <= b.lo {
                true
            } else if gt {
                false
            } else {
                return None;
            }
        }
        BinOp::Gt | BinOp::Ugt => {
            if gt {
                true
            } else if a.hi <= b.lo {
                false
            } else {
                return None;
            }
        }
        _ => {
            if a.lo >= b.hi {
                true
            } else if lt {
                false
            } else {
                return None;
            }
        }
    })
}

/// The range `x` takes when `op(x, k)` has the given truth value for
/// some `k` in `k`. Narrowing an inequality is exact; a disequality only
/// moves an endpoint, which is what an enumerated state excluded by a
/// loop condition needs, and only against a single `k`.
fn implied(op: BinOp, k: Range, holds: bool, current: Range) -> Option<Range> {
    let unsigned = comparison(op)?;
    if unsigned && !(current.non_negative() && k.non_negative()) {
        // An unsigned bound below a non-negative k still pins the sign
        // bit clear, so it is the signed interval [0, k) whatever the
        // current range says.
        if k.non_negative() {
            return match (op, holds) {
                (BinOp::Ult, true) | (BinOp::Uge, false) => Some(Range {
                    lo: 0,
                    hi: k.hi - 1,
                }),
                (BinOp::Ule, true) | (BinOp::Ugt, false) => Some(Range { lo: 0, hi: k.hi }),
                _ => None,
            };
        }
        return None;
    }
    let (lo, hi) = (current.lo, current.hi);
    Some(match (op, holds) {
        (BinOp::Eq, true) | (BinOp::Ne, false) => k,
        (BinOp::Eq, false) | (BinOp::Ne, true) if k.lo == k.hi => Range {
            lo: if lo == k.lo { lo + 1 } else { lo },
            hi: if hi == k.lo { hi - 1 } else { hi },
        },
        (BinOp::Eq | BinOp::Ne, _) => return None,
        (BinOp::Lt | BinOp::Ult, true) | (BinOp::Ge | BinOp::Uge, false) => {
            Range { lo, hi: k.hi - 1 }
        }
        (BinOp::Lt | BinOp::Ult, false) | (BinOp::Ge | BinOp::Uge, true) => Range { lo: k.lo, hi },
        (BinOp::Le | BinOp::Ule, true) | (BinOp::Gt | BinOp::Ugt, false) => Range { lo, hi: k.hi },
        _ => Range { lo: k.lo + 1, hi },
    })
}

/// `b op' a` for the comparison `a op b`.
fn swapped(op: BinOp) -> BinOp {
    match op {
        BinOp::Lt => BinOp::Gt,
        BinOp::Gt => BinOp::Lt,
        BinOp::Le => BinOp::Ge,
        BinOp::Ge => BinOp::Le,
        BinOp::Ult => BinOp::Ugt,
        BinOp::Ugt => BinOp::Ult,
        BinOp::Ule => BinOp::Uge,
        BinOp::Uge => BinOp::Ule,
        other => other,
    }
}

/// Interval addition / subtraction on the 64-bit register reading.
/// A bound that leaves the representable range means the operation can
/// wrap, and a wrapped interval says nothing.
fn arith(a: Range, b: Range, sub: bool) -> Range {
    let (lo, hi) = if sub {
        (a.lo - b.hi, a.hi - b.lo)
    } else {
        (a.lo + b.lo, a.hi + b.hi)
    };
    if lo < i64::MIN as i128 || hi > i64::MAX as i128 {
        return UNIVERSE;
    }
    Range { lo, hi }
}

/// Smallest `2^k - 1` that is at least `x`, for `x` in `0 ..= i64::MAX`:
/// the bound a bitwise combination of values below it cannot exceed,
/// since no operand has a bit set above the mask.
fn low_mask_above(x: i128) -> i128 {
    let mut m: i128 = 0;
    while m < x {
        m = m * 2 + 1;
    }
    m
}

/// Whether `k` is `2^n - 1`, so `x & k` clears exactly the bits above
/// bit `n - 1`.
fn is_low_mask(k: i64) -> bool {
    k > 0 && k & k.wrapping_add(1) == 0
}

/// Bounds a bitwise `or` / `xor`. Of two non-negative ranges, the result
/// has no bit set above the highest either operand can hold, and `or` is
/// at least each operand. Otherwise both lie in `-(m + 1) ..= m` for some
/// `m = 2^n - 1`, so both are sign-extended from bit `n`, and so is the
/// result.
fn bitwise(a: Range, b: Range, or: bool) -> Range {
    if !(a.non_negative() && b.non_negative()) {
        let m = low_mask_above(a.hi.max(b.hi).max(-a.lo - 1).max(-b.lo - 1));
        return Range { lo: -m - 1, hi: m };
    }
    Range {
        lo: if or { a.lo.max(b.lo) } else { 0 },
        hi: low_mask_above(a.hi.max(b.hi)),
    }
}

/// Bounds a shift by a constant. A shift count outside `0 ..= 63` is not
/// defined by C99 6.5.7p3, so it carries no bounds.
pub(crate) fn shift(a: Range, by: i64, op: BinOp) -> Range {
    if !(0..64).contains(&by) {
        return UNIVERSE;
    }
    let by = by as u32;
    let r = match op {
        BinOp::Shl => Range {
            lo: a.lo << by,
            hi: a.hi << by,
        },
        // Arithmetic right shift is monotone over the whole range.
        BinOp::Shr => Range {
            lo: a.lo >> by,
            hi: a.hi >> by,
        },
        // The logical shift of a negative value is a large positive one,
        // so only the width bound holds unless the operand is known
        // non-negative.
        _ if !a.non_negative() => Range {
            lo: 0,
            hi: (u64::MAX >> by) as i128,
        },
        _ => Range {
            lo: a.lo >> by,
            hi: a.hi >> by,
        },
    };
    if r.lo < i64::MIN as i128 || r.hi > i64::MAX as i128 {
        return UNIVERSE;
    }
    r
}

/// Largest magnitude in the range.
fn magnitude(r: Range) -> i128 {
    r.lo.abs().max(r.hi.abs())
}

/// `r` when it lies in the register's signed range. A bound outside it
/// means the operation can wrap, and a wrapped interval says nothing.
fn representable(r: Range) -> Range {
    if UNIVERSE.contains(r) { r } else { UNIVERSE }
}

/// Bounds `a / d`, C99 6.5.5p6. The truncating quotient is monotone in
/// each operand while the divisor keeps its sign, so the corners bound it;
/// across zero only `|a / d| <= |a|` holds, which the quotient 0 of an
/// aarch64 divide by zero satisfies too. `i64::MIN / -1` leaves the range.
/// The unsigned form reads a negative register as a value of 2^63 and up.
fn quotient(a: Range, d: Range, unsigned: bool) -> Range {
    if unsigned {
        return match (a.non_negative(), d.lo > 0) {
            (true, true) => Range {
                lo: a.lo / d.hi,
                hi: a.hi / d.lo,
            },
            (true, false) => Range { lo: 0, hi: a.hi },
            (false, true) if d.lo > 1 => Range {
                lo: 0,
                hi: u64::MAX as i128 / d.lo,
            },
            _ => UNIVERSE,
        };
    }
    if d.lo <= 0 && d.hi >= 0 {
        let m = magnitude(a);
        return representable(Range { lo: -m, hi: m });
    }
    let corners = [a.lo / d.lo, a.lo / d.hi, a.hi / d.lo, a.hi / d.hi];
    representable(Range {
        lo: corners.into_iter().min().unwrap_or(UNIVERSE.lo),
        hi: corners.into_iter().max().unwrap_or(UNIVERSE.hi),
    })
}

/// Bounds `a % d`, C99 6.5.5p6: the result has the dividend's sign and at
/// most its magnitude -- an aarch64 remainder by zero is the dividend --
/// and stays below a divisor that cannot be zero. The unsigned form reads
/// a negative register as a value of 2^63 and up, which neither bound
/// describes.
fn remainder(a: Range, d: Range, unsigned: bool) -> Range {
    if unsigned {
        let below = (d.lo > 0).then_some(d.hi - 1);
        return match (a.non_negative(), below) {
            (true, Some(m)) => Range {
                lo: 0,
                hi: a.hi.min(m),
            },
            (true, None) => Range { lo: 0, hi: a.hi },
            (false, Some(m)) => Range { lo: 0, hi: m },
            (false, None) => UNIVERSE,
        };
    }
    let by_dividend = Range {
        lo: a.lo.min(0),
        hi: a.hi.max(0),
    };
    if d.lo <= 0 && d.hi >= 0 {
        return by_dividend;
    }
    let m = magnitude(d) - 1;
    by_dividend.meet(Range { lo: -m, hi: m })
}

/// The unsigned operator computing what the signed division `op` does
/// over a non-negative dividend and a positive divisor (C99 6.5.5p6).
/// [`run_one`] rewrites a division by a power of two that way where the
/// facts in scope bound the dividend, a guard included: the unsigned
/// form is a shift or a mask at any operand width, and the signed one
/// biases the dividend first. The rewrite holds wherever the result is
/// read, every reader being dominated by the instruction and so by the
/// guard, whatever the dividend holds elsewhere.
fn unsigned_form(op: BinOp) -> Option<BinOp> {
    match op {
        BinOp::Div => Some(BinOp::Divu),
        BinOp::Mod => Some(BinOp::Modu),
        _ => None,
    }
}

/// Bounds of a division or remainder `op` over operand ranges.
fn divmod(op: BinOp, a: Range, d: Range) -> Range {
    // An empty operand range marks code no path reaches; its bounds are
    // not ordered, and a divisor bound can be zero on the side that
    // excludes it.
    if a.lo > a.hi || d.lo > d.hi {
        return UNIVERSE;
    }
    match op {
        BinOp::Div => quotient(a, d, false),
        BinOp::Divu => quotient(a, d, true),
        BinOp::Mod => remainder(a, d, false),
        _ => remainder(a, d, true),
    }
}

/// Bounds of the register-operand integer operation `op` over `a` and `b`,
/// including constant-count shifts.
pub(crate) fn range_binop(op: BinOp, a: Range, b: Range) -> Range {
    match op {
        BinOp::Shl | BinOp::Shr | BinOp::Shru if b.lo == b.hi => {
            i64::try_from(b.lo).map_or(UNIVERSE, |by| shift(a, by, op))
        }
        _ => binop(op, a, b),
    }
}

/// Bounds of two's-complement negation over `a`.
pub(crate) fn range_neg(a: Range) -> Range {
    arith(Range::exact(0), a, true)
}

/// Bounds of the register-operand integer operation `op` over `a` and `b`.
fn binop(op: BinOp, a: Range, b: Range) -> Range {
    match op {
        _ if comparison(op).is_some() => Range { lo: 0, hi: 1 },
        BinOp::And => match (a.non_negative(), b.non_negative()) {
            (true, true) => Range {
                lo: 0,
                hi: a.hi.min(b.hi),
            },
            (true, false) => Range { lo: 0, hi: a.hi },
            (false, true) => Range { lo: 0, hi: b.hi },
            _ => UNIVERSE,
        },
        BinOp::Add => arith(a, b, false),
        BinOp::Sub => arith(a, b, true),
        BinOp::Mul => product(a, b),
        BinOp::Or | BinOp::Xor => bitwise(a, b, matches!(op, BinOp::Or)),
        BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu => divmod(op, a, b),
        _ => UNIVERSE,
    }
}

/// The product of two ranges: the extremes are among the corners' products,
/// unbounded where one wraps 64 bits.
fn product(a: Range, b: Range) -> Range {
    let c = [a.lo * b.lo, a.lo * b.hi, a.hi * b.lo, a.hi * b.hi];
    let (lo, hi) = (
        c.into_iter().min().unwrap_or(0),
        c.into_iter().max().unwrap_or(0),
    );
    if lo < i64::MIN as i128 || hi > i64::MAX as i128 {
        return UNIVERSE;
    }
    Range { lo, hi }
}

/// Forward bounds for an instruction, given its operands' ranges and
/// the entry range of each parameter.
fn eval(inst: &Inst, params: &[Range], mut range_of: impl FnMut(ValueId) -> Range) -> Range {
    match inst {
        Inst::Imm(k) => Range::exact(*k),
        // A floating-point widening produces no integer, so it carries
        // no bounds; `I64` is the identity.
        Inst::Extend {
            kind: LoadKind::F32 | LoadKind::F64,
            ..
        } => UNIVERSE,
        Inst::Extend { value, kind, .. } => {
            let src = range_of(*value);
            match extend_range(*kind) {
                // The extension is the identity on a value that already
                // fits the accessed width.
                Some(w) if w.contains(src) => src,
                Some(w) => w,
                None => src,
            }
        }
        // The reversed bytes are zero-extended from the operation width.
        Inst::Bswap { width, .. } => match width {
            2 => Range { lo: 0, hi: 0xffff },
            4 => Range {
                lo: 0,
                hi: 0xffff_ffff,
            },
            _ => UNIVERSE,
        },
        // Wrapping: the negation of the type minimum is itself, which
        // `arith` reports as unbounded rather than as a positive value.
        Inst::Neg(value) => arith(Range::exact(0), range_of(*value), true),
        Inst::BitCount { width, .. } => Range {
            lo: 0,
            hi: 8 * i128::from(*width),
        },
        Inst::BinopI { op, lhs, rhs_imm } => match op {
            _ if comparison(*op).is_some() => Range { lo: 0, hi: 1 },
            // A mask by a non-negative immediate bounds the result by
            // the mask, and never makes it negative. The masked operand
            // bounds it too only when it is itself non-negative: masking
            // a negative value yields a large positive one.
            BinOp::And if *rhs_imm >= 0 => {
                let l = range_of(*lhs);
                Range {
                    lo: 0,
                    hi: if l.non_negative() {
                        (*rhs_imm as i128).min(l.hi)
                    } else {
                        *rhs_imm as i128
                    },
                }
            }
            // A mask clearing bits of a non-negative value keeps it in
            // `0 ..= value`.
            BinOp::And => binop(BinOp::And, range_of(*lhs), Range::exact(*rhs_imm)),
            BinOp::Add => arith(range_of(*lhs), Range::exact(*rhs_imm), false),
            BinOp::Sub => arith(range_of(*lhs), Range::exact(*rhs_imm), true),
            BinOp::Mul => product(range_of(*lhs), Range::exact(*rhs_imm)),
            BinOp::Or | BinOp::Xor => bitwise(
                range_of(*lhs),
                Range::exact(*rhs_imm),
                matches!(op, BinOp::Or),
            ),
            BinOp::Shl | BinOp::Shr | BinOp::Shru => shift(range_of(*lhs), *rhs_imm, *op),
            BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu => {
                divmod(*op, range_of(*lhs), Range::exact(*rhs_imm))
            }
            _ => UNIVERSE,
        },
        Inst::Binop { op, lhs, rhs } => binop(*op, range_of(*lhs), range_of(*rhs)),
        // The `Binop` over the range of the shift it contracts.
        Inst::ShiftOp {
            op,
            lhs,
            rhs,
            shift: sh,
            amount,
        } => {
            let shifted = shift(range_of(*rhs), i64::from(*amount), *sh);
            binop(*op, range_of(*lhs), shifted)
        }
        // A `width`-bit field, whatever its operand holds.
        Inst::BitField { width, signed, .. } => {
            let span = 1i128 << width;
            if *signed {
                Range {
                    lo: -(span / 2),
                    hi: span / 2 - 1,
                }
            } else {
                Range {
                    lo: 0,
                    hi: span - 1,
                }
            }
        }
        // A width-limited read cannot produce a value outside the width
        // it extends from, nor can a narrow atomic load or the prior
        // contents a compare-exchange zero-extends.
        Inst::Load { kind, .. } | Inst::LoadLocal { kind, .. } | Inst::LoadIndexed { kind, .. } => {
            extend_range(*kind).unwrap_or(UNIVERSE)
        }
        // So is an SVE reduction into a narrow lane, and an x86 row's flag,
        // sign mask, or narrow lane.
        Inst::SimdVal { op, .. } => match crate::badc_codegen::simd::int_bits(*op) {
            Some(bits) => Range {
                lo: 0,
                hi: (1i128 << bits) - 1,
            },
            None => crate::badc_codegen::simd::sve_narrow_result(*op)
                .and_then(extend_range)
                .unwrap_or(UNIVERSE),
        },
        // A 16-byte exchange yields whether it matched.
        Inst::AtomicCas16 { .. } => extend_range(LoadKind::U8).unwrap_or(UNIVERSE),
        Inst::AtomicLoad { width, .. } | Inst::AtomicCas { width, .. } => {
            let kind = match width {
                1 => LoadKind::U8,
                2 => LoadKind::U16,
                4 => LoadKind::U32,
                _ => LoadKind::I64,
            };
            extend_range(kind).unwrap_or(UNIVERSE)
        }
        // A floating parameter's value is not an integer, so an
        // interprocedural bound does not describe it.
        Inst::ParamRef {
            kind: LoadKind::F32 | LoadKind::F64,
            ..
        } => UNIVERSE,
        // Plus, for an integer parameter, whatever every call site
        // agrees the argument is bounded by. A narrow parameter reads
        // its own width out of the incoming register, so the caller's
        // range describes the parameter only when that read cannot
        // change a value inside it -- an argument range wider than the
        // parameter says nothing about what the parameter becomes.
        Inst::ParamRef { idx, kind } => {
            let w = extend_range(*kind).unwrap_or(UNIVERSE);
            match params.get(*idx as usize) {
                Some(r) if w.contains(*r) => *r,
                _ => w,
            }
        }
        // A flag output is its condition, set and zero-extended.
        Inst::InlineAsm { asm, .. } => match asm.operands.iter().find(|o| o.value && o.is_output) {
            Some(o)
                if matches!(
                    o.constraint,
                    crate::badc_codegen::ir::AsmConstraint::Flags(_)
                ) =>
            {
                Range { lo: 0, hi: 1 }
            }
            _ => UNIVERSE,
        },
        Inst::AsmOut { kind, .. } => extend_range(*kind).unwrap_or(UNIVERSE),
        _ => UNIVERSE,
    }
}

/// Bounds an argument expression carries with no dominating facts in
/// scope: the instruction's own shape only, over unbounded operands.
pub(crate) fn arg_range(insts: &[Inst], v: ValueId) -> Range {
    match insts.get(v as usize) {
        Some(inst) => eval(inst, &[], |_| UNIVERSE),
        None => UNIVERSE,
    }
}

/// A comparison a branch settled, as a bound on one of its operands.
#[derive(Clone, Copy)]
struct Bound {
    op: BinOp,
    /// The other operand's range.
    k: Range,
    holds: bool,
    width: Width,
}

impl Bound {
    /// `r` met with what the bound says about a value of range `r`. A
    /// 32-bit comparison bounds the value only where the value equals
    /// the extension the comparison read, which `r` has to show.
    fn narrow(self, r: Range) -> Range {
        let reads_value = match self.width {
            Width::Full => true,
            Width::Sext32 => r.fits(LoadKind::I32),
            Width::Zext32 => r.high_word_clear(),
        };
        match implied(self.op, self.k, self.holds, r) {
            Some(b) if reads_value => r.meet(b),
            _ => r,
        }
    }

    /// Whether this bound excludes zero in its own comparison width.
    fn excludes_zero(self) -> bool {
        let eff = if self.holds {
            self.op
        } else {
            match self.op {
                BinOp::Eq => BinOp::Ne,
                BinOp::Ne => BinOp::Eq,
                BinOp::Lt => BinOp::Ge,
                BinOp::Le => BinOp::Gt,
                BinOp::Gt => BinOp::Le,
                BinOp::Ge => BinOp::Lt,
                BinOp::Ult => BinOp::Uge,
                BinOp::Ule => BinOp::Ugt,
                BinOp::Ugt => BinOp::Ule,
                BinOp::Uge => BinOp::Ult,
                _ => return false,
            }
        };
        let (lo, hi) = self.k.bounds();
        match eff {
            BinOp::Eq => lo > 0 || hi < 0,
            BinOp::Ne => lo == 0 && hi == 0,
            BinOp::Gt => lo >= 0,
            BinOp::Ge => lo >= 1,
            BinOp::Lt => hi <= 0,
            BinOp::Le => hi <= -1,
            BinOp::Ugt => true,
            BinOp::Uge => lo >= 1 || hi < 0,
            _ => false,
        }
    }
}

/// The range a comparison reads for an operand of range `r`.
fn read_at(width: Width, r: Range) -> Range {
    let word = match width {
        Width::Full => return r,
        Width::Sext32 => extend_range(LoadKind::I32),
        Width::Zext32 => extend_range(LoadKind::U32),
    }
    .unwrap_or(UNIVERSE);
    if word.contains(r) { r } else { word }
}

/// The definitions read for the range of a compared value: a sum with a
/// constant, and the extension under it.
const SHAPE_DEPTH: usize = 2;

/// The range that the definition of `v` gives it, together with those of its
/// operands, `depth` definitions deep.
fn shape_range(func: &FunctionSsa, params: &[Range], v: ValueId, depth: usize) -> Range {
    match func.insts.get(v as usize) {
        Some(inst) if depth > 0 => eval(inst, params, |o| shape_range(func, params, o, depth - 1)),
        _ => UNIVERSE,
    }
}

/// What the branch on `cond` says about values on the edge where `cond`
/// is non-zero (`holds`) or zero: `emit(canonical value, bound)`. The
/// other operand enters with the range its own shape gives, so a bound
/// depends on nothing the range iteration moves.
fn edge_bounds(
    func: &FunctionSsa,
    numbers: &Numbering,
    params: &[Range],
    cond: ValueId,
    holds: bool,
    low_word: bool,
    mut emit: impl FnMut(ValueId, Bound),
) {
    let zero_test = Bound {
        op: BinOp::Ne,
        k: Range::exact(0),
        holds,
        width: if low_word { Width::Zext32 } else { Width::Full },
    };
    emit(numbers.of(cond), zero_test);
    let shape = |v: ValueId| shape_range(func, params, v, SHAPE_DEPTH);
    let (op, lhs, rhs) = match func.insts.get(cond as usize) {
        Some(Inst::BinopI { op, lhs, rhs_imm }) if comparison(*op).is_some() => {
            (*op, *lhs, Err(*rhs_imm))
        }
        Some(Inst::Binop { op, lhs, rhs }) if comparison(*op).is_some() => (*op, *lhs, Ok(*rhs)),
        _ => return,
    };
    let width = width_of(func, cond, op);
    let mut side = |v: ValueId, op: BinOp, other: Range| {
        let bound = Bound {
            op,
            k: read_at(width, other),
            holds,
            width,
        };
        emit(numbers.of(v), bound);
        let full = Bound {
            width: Width::Full,
            ..bound
        };
        // The extension the comparison read, where the function computes
        // it, and the value under an extension the comparison reads whole.
        match (width, func.insts.get(v as usize)) {
            (Width::Full, Some(Inst::Extend { value, kind, .. })) if *kind == LoadKind::I32 => {
                let under = Bound {
                    width: Width::Sext32,
                    ..bound
                };
                emit(numbers.of(*value), under);
            }
            (Width::Full, _) => {}
            (w, _) => {
                if let Some(e) = numbers.extension_of(v, w == Width::Sext32) {
                    emit(e, full);
                }
            }
        }
    };
    match rhs {
        Err(imm) => side(lhs, op, Range::exact(imm)),
        Ok(rhs) => {
            side(lhs, op, shape(rhs));
            side(rhs, swapped(op), shape(lhs));
        }
    }
}

/// The branch bounds in force per block, for the range of a value as a
/// reader in that block sees it.
struct Guards {
    /// Per canonical value, its index into `lists`, or `NO_GUARDS`.
    at: Vec<u32>,
    /// `(block the bound holds from, bound)` lists. A bound holds in every
    /// block that block dominates.
    lists: Vec<Vec<(BlockId, Bound)>>,
    /// Dominator-tree entry / exit stamps; `u32::MAX` off the tree.
    tin: Vec<u32>,
    tout: Vec<u32>,
}

/// Bounds kept per value; the ones past it are not applied.
const MAX_GUARDS: usize = 16;

const NO_GUARDS: u32 = u32::MAX;

/// `(cond, holds)` of the conditional edge `pred -> succ`.
fn edge_condition(func: &FunctionSsa, pred: BlockId, succ: BlockId) -> Option<(ValueId, bool)> {
    match func.blocks.get(pred as usize)?.terminator {
        Terminator::Bz {
            cond,
            target,
            fall_through,
        } if target != fall_through => Some((cond, target != succ)),
        Terminator::Bnz {
            cond,
            target,
            fall_through,
        } if target != fall_through => Some((cond, target == succ)),
        _ => None,
    }
}

/// The predecessor over whose edge alone `b` is entered. The entry block
/// is entered at the function's start as well.
fn sole_pred(graph: &SuccGraph, b: BlockId) -> Option<BlockId> {
    match graph.preds_of(b) {
        &[p] if b != 0 => Some(p as BlockId),
        _ => None,
    }
}

/// Dominator-tree entry / exit stamps per block, `u32::MAX` off the tree:
/// `a` dominates `b` exactly when `tin[a] <= tin[b] && tout[b] <= tout[a]`.
fn dom_stamps(idom: &[BlockId]) -> (Vec<u32>, Vec<u32>) {
    let n = idom.len();
    let mut children: Vec<Vec<BlockId>> = alloc::vec![Vec::new(); n];
    for (b, &d) in idom.iter().enumerate().take(n).skip(1) {
        if d != BlockId::MAX && (d as usize) != b {
            children[d as usize].push(b as BlockId);
        }
    }
    let (mut tin, mut tout) = (alloc::vec![u32::MAX; n], alloc::vec![0u32; n]);
    let mut clock = 0u32;
    let mut stack: Vec<(BlockId, bool)> = Vec::new();
    if n > 0 {
        stack.push((0, false));
    }
    while let Some((b, done)) = stack.pop() {
        if done {
            tout[b as usize] = clock;
            continue;
        }
        tin[b as usize] = clock;
        clock += 1;
        stack.push((b, true));
        stack.extend(children[b as usize].iter().map(|&c| (c, false)));
    }
    (tin, tout)
}

impl Guards {
    fn new(
        func: &FunctionSsa,
        (graph, idom): (&SuccGraph, &[BlockId]),
        numbers: &Numbering,
        params: &[Range],
    ) -> Self {
        let n = func.blocks.len();
        let (tin, tout) = dom_stamps(idom);
        let mut at: Vec<u32> = Vec::new();
        let mut lists: Vec<Vec<(BlockId, Bound)>> = Vec::new();
        for b in 0..n as BlockId {
            let Some(p) = sole_pred(graph, b) else {
                continue;
            };
            if tin[b as usize] == u32::MAX {
                continue;
            }
            let Some((cond, holds)) = edge_condition(func, p, b) else {
                continue;
            };
            let low_word = func
                .low_word_tests
                .get(p as usize)
                .copied()
                .unwrap_or(false);
            edge_bounds(func, numbers, params, cond, holds, low_word, |v, bound| {
                if at.len() <= v as usize {
                    at.resize(func.insts.len().max(v as usize + 1), NO_GUARDS);
                }
                if at[v as usize] == NO_GUARDS {
                    at[v as usize] = lists.len() as u32;
                    lists.push(Vec::new());
                }
                let list = &mut lists[at[v as usize] as usize];
                if list.len() < MAX_GUARDS {
                    list.push((b, bound));
                }
            });
        }
        Guards {
            at,
            lists,
            tin,
            tout,
        }
    }

    fn list(&self, c: ValueId) -> Option<&[(BlockId, Bound)]> {
        let i = *self.at.get(c as usize)?;
        self.lists.get(i as usize).map(Vec::as_slice)
    }

    /// `r`, the range of canonical value `c`, as a reader in block `b`
    /// sees it.
    fn narrow(&self, b: BlockId, c: ValueId, mut r: Range) -> Range {
        let Some(list) = self.list(c) else {
            return r;
        };
        let (Some(&at), Some(&until)) = (self.tin.get(b as usize), self.tout.get(b as usize))
        else {
            return r;
        };
        for &(from, bound) in list {
            if self.tin[from as usize] <= at && until <= self.tout[from as usize] {
                r = bound.narrow(r);
            }
        }
        r
    }

    /// Whether a dominating guard proves canonical value `c` is non-zero at
    /// `width` bytes (4 = low 32 bits, 8 = full 64 bits).
    fn proves_nonzero(&self, b: BlockId, c: ValueId, width: u8, def_range: Range) -> bool {
        let Some(list) = self.list(c) else {
            return false;
        };
        let (Some(&at), Some(&until)) = (self.tin.get(b as usize), self.tout.get(b as usize))
        else {
            return false;
        };
        list.iter().any(|&(from, bound)| {
            self.tin[from as usize] <= at
                && until <= self.tout[from as usize]
                && bound.excludes_zero()
                && (width == 8
                    || bound.width != Width::Full
                    || def_range.fits(LoadKind::I32)
                    || def_range.high_word_clear())
        })
    }
}

/// Value ranges of a function: per definition, and per reader position.
pub(crate) struct Ranges {
    def: Vec<Range>,
    numbers: Numbering,
    guards: Guards,
}

impl Ranges {
    pub(crate) fn compute(func: &FunctionSsa, params: &[Range]) -> Self {
        Self::compute_assuming(func, params, &[])
    }

    /// Whether these are the definition ranges `func` has as it stands,
    /// for the debug checks of a pass that carries ranges across a step.
    pub(crate) fn describe(&self, func: &FunctionSsa) -> bool {
        self.def == Self::compute(func, &[]).def
    }

    /// [`Self::compute`] with each value `assumed` names fitting its kind
    /// over operands that fit it: bounds of a defined execution only.
    pub(crate) fn compute_assuming(
        func: &FunctionSsa,
        params: &[Range],
        assumed: &[Option<LoadKind>],
    ) -> Self {
        let graph = SuccGraph::current(func);
        let idom = crate::badc_codegen::ssa::mem2reg::dominators(func);
        Self::compute_over(func, (&graph, &idom), params, assumed)
    }

    /// [`Self::compute_assuming`] over the function's successor graph and
    /// dominator tree.
    fn compute_over(
        func: &FunctionSsa,
        cfg: (&SuccGraph, &[BlockId]),
        params: &[Range],
        assumed: &[Option<LoadKind>],
    ) -> Self {
        let numbers = value_numbers(func);
        let guards = Guards::new(func, cfg, &numbers, params);
        let def = settle(func, cfg.0, params, &numbers, &guards, assumed);
        Ranges {
            def,
            numbers,
            guards,
        }
    }

    /// Bounds `v`'s definition carries wherever it is live.
    pub(crate) fn def(&self, v: ValueId) -> Range {
        self.def.get(v as usize).copied().unwrap_or(UNIVERSE)
    }

    /// Bounds on `v` where an instruction of block `b` reads it: its
    /// definition's, met with the branch bounds in force in `b`.
    pub(crate) fn at(&self, b: BlockId, v: ValueId) -> Range {
        self.guards.narrow(b, self.numbers.of(v), self.def(v))
    }

    pub(crate) fn into_def(self) -> Vec<Range> {
        self.def
    }
}

/// Changes a phi takes at their exact size before it is widened.
const EXACT_STEPS: u8 = 2;
/// Changes any other value takes before it is widened. Its changes follow
/// those of the phis it depends on; widening it earlier would step over
/// the branch bound its rule applies.
const EXACT_STEPS_OFF_PHI: u8 = 48;

/// Bounds a value's definition carries wherever it is live: see
/// [`Ranges::def`].
pub(crate) fn def_ranges(func: &FunctionSsa, params: &[Range]) -> Vec<Range> {
    Ranges::compute(func, params).into_def()
}

/// Producer depth [`known_set_bits`] walks.
const SET_BITS_DEPTH: u32 = 4;

/// Bits of `v` that are 1 in every execution. Zero where nothing is
/// known, which is the safe answer: a caller may only conclude from the
/// bits the mask does set. An `or` contributes both sides' bits, a left
/// shift by a constant moves them, and a constant states its own.
fn known_set_bits(func: &FunctionSsa, v: ValueId, depth: u32) -> u64 {
    if depth == 0 {
        return 0;
    }
    match func.insts.get(v as usize) {
        Some(Inst::Imm(k)) => *k as u64,
        Some(Inst::BinopI {
            op: BinOp::Or,
            lhs,
            rhs_imm,
        }) => known_set_bits(func, *lhs, depth - 1) | *rhs_imm as u64,
        Some(Inst::Binop {
            op: BinOp::Or,
            lhs,
            rhs,
        }) => known_set_bits(func, *lhs, depth - 1) | known_set_bits(func, *rhs, depth - 1),
        Some(Inst::BinopI {
            op: BinOp::Shl,
            lhs,
            rhs_imm,
        }) if (0..64).contains(rhs_imm) => known_set_bits(func, *lhs, depth - 1) << *rhs_imm,
        Some(Inst::Copy { value, .. }) => known_set_bits(func, *value, depth - 1),
        _ => 0,
    }
}

/// Per-value table: true at an `Inst::BitCount` whose leading- or
/// trailing-zero count reads an operand that cannot be zero in the low
/// `width` bytes, where the count reads it. A lowering that guards the
/// undefined zero case (x86-64's `cmovz` of the width) drops the guard
/// there. Empty -- read as all-false -- when the function has no such
/// count, so a function without one pays no range analysis.
pub(crate) fn counts_over_nonzero(func: &FunctionSsa) -> Vec<bool> {
    let guarded = |i: &Inst| {
        matches!(
            i,
            Inst::BitCount {
                op: BitCountOp::Clz | BitCountOp::Ctz,
                ..
            }
        )
    };
    if !func.insts.iter().any(guarded) {
        return Vec::new();
    }
    let ranges = Ranges::compute(func, &[]);
    let mut block_of = alloc::vec![BlockId::MAX; func.insts.len()];
    for (b, block) in func.blocks.iter().enumerate() {
        for idx in block.inst_range.clone() {
            if let Some(slot) = block_of.get_mut(idx as usize) {
                *slot = b as BlockId;
            }
        }
    }
    func.insts
        .iter()
        .enumerate()
        .map(|(i, inst)| {
            let Inst::BitCount {
                op: BitCountOp::Clz | BitCountOp::Ctz,
                value,
                width,
            } = inst
            else {
                return false;
            };
            let b = block_of[i];
            if b == BlockId::MAX {
                return false;
            }
            let mask = if *width == 8 {
                u64::MAX
            } else {
                u32::MAX as u64
            };
            if known_set_bits(func, *value, SET_BITS_DEPTH) & mask != 0 {
                return true;
            }
            let (lo, hi) = ranges.at(b, *value).bounds();
            let by_range = if *width == 8 {
                // Every value in the range is non-zero.
                lo > 0 || hi < 0
            } else {
                // The count reads the low word, so the range must also
                // exclude the multiples of 2^32 whose low word is zero.
                (lo >= 1 && hi <= 0xffff_ffff) || (hi <= -1 && lo >= -(1i128 << 31))
            };
            if by_range
                || ranges.guards.proves_nonzero(
                    b,
                    ranges.numbers.of(*value),
                    *width,
                    ranges.def(*value),
                )
            {
                return true;
            }
            if *width == 4 {
                let inner = match func.insts.get(*value as usize) {
                    Some(Inst::Extend {
                        value: src,
                        kind: LoadKind::I32 | LoadKind::U32,
                        ..
                    }) => Some(*src),
                    Some(Inst::BinopI {
                        op: BinOp::And,
                        lhs,
                        rhs_imm: 0xffff_ffff,
                    }) => Some(*lhs),
                    _ => None,
                };
                if let Some(src) = inner
                    && ranges
                        .guards
                        .proves_nonzero(b, ranges.numbers.of(src), 4, ranges.def(src))
                {
                    return true;
                }
            }
            false
        })
        .collect()
}

/// The definition ranges: a phi takes the hull of what reaches it over
/// each edge, every other value what its rule produces from its operands
/// as its block reads them. The table grows from empty until every entry
/// contains what its rule produces from the table. A sweep in reverse
/// postorder visits each value, then each change queues its readers; the
/// widening bounds the changes per value, so the work is linear in edges.
///
/// An operand is read with the branch bounds in force in the reading
/// block. They hold for the value the operand has there: its definition
/// dominates the branch, the branch's edge is the only way into the
/// blocks it dominates, and re-executing the definition leaves them.
fn settle(
    func: &FunctionSsa,
    graph: &SuccGraph,
    params: &[Range],
    numbers: &Numbering,
    guards: &Guards,
    assumed: &[Option<LoadKind>],
) -> Vec<Range> {
    use alloc::collections::BinaryHeap;
    use core::cmp::Reverse;
    let n = func.insts.len();
    let order = visit_order(func, graph);
    let mut pos = alloc::vec![0u32; n];
    for (i, &v) in order.iter().enumerate() {
        pos[v as usize] = i as u32;
    }
    let mut block_of = alloc::vec![BlockId::MAX; n];
    for (b, blk) in func.blocks.iter().enumerate() {
        for v in blk.inst_range.clone() {
            if let Some(slot) = block_of.get_mut(v as usize) {
                *slot = b as BlockId;
            }
        }
    }
    let cx = Rules {
        func,
        params,
        numbers,
        guards,
        block_of: &block_of,
        assumed,
    };
    let (starts, readers) = reader_table(func);
    let mut cur: Vec<Option<Range>> = alloc::vec![None; n];
    let mut steps = alloc::vec![0u8; n];
    let mut queued = alloc::vec![false; n];
    let mut queue: BinaryHeap<Reverse<u32>> = BinaryHeap::new();
    let mut sweep = 0..order.len() as u32;
    while let Some(p) = sweep.next().or_else(|| queue.pop().map(|Reverse(p)| p)) {
        let v = order[p as usize] as usize;
        queued[v] = false;
        let Some(next) = cx.rule(&cur, v) else {
            continue;
        };
        let grown = match cur[v] {
            None => next,
            Some(old) if old.contains(next) => continue,
            Some(old) => {
                steps[v] = steps[v].saturating_add(1);
                let exact = match func.insts[v] {
                    Inst::Phi { .. } => EXACT_STEPS,
                    _ => EXACT_STEPS_OFF_PHI,
                };
                match steps[v] > exact {
                    true => old.widen(next),
                    false => old.hull(next),
                }
            }
        };
        cur[v] = Some(grown);
        // A reader the sweep has not reached yet is visited by it.
        for &r in &readers[starts[v] as usize..starts[v + 1] as usize] {
            let r = r as usize;
            if pos[r] < sweep.start && !core::mem::replace(&mut queued[r], true) {
                queue.push(Reverse(pos[r]));
            }
        }
    }
    // A value no definition reached stays unbounded rather than empty:
    // the iteration's own reach is not a statement about the program.
    cur.into_iter().map(|r| r.unwrap_or(UNIVERSE)).collect()
}

/// What [`settle`]'s rules read besides the table.
struct Rules<'a> {
    func: &'a FunctionSsa,
    params: &'a [Range],
    numbers: &'a Numbering,
    guards: &'a Guards,
    block_of: &'a [BlockId],
    assumed: &'a [Option<LoadKind>],
}

impl Rules<'_> {
    /// What `v`'s definition produces from `cur`; `None` until it reads an
    /// entry, and while a branch bound excludes every value of one.
    fn rule(&self, cur: &[Option<Range>], v: usize) -> Option<Range> {
        let b = self.block_of[v];
        let seen = |at: BlockId, o: ValueId| -> Option<Range> {
            let r = cur.get(o as usize).copied().flatten()?;
            let r = self.guards.narrow(at, self.numbers.of(o), r);
            (r.lo <= r.hi).then_some(r)
        };
        match &self.func.insts[v] {
            // A floating phi merges no integers.
            Inst::Phi {
                kind: LoadKind::F32 | LoadKind::F64,
                ..
            }
            | Inst::Select {
                kind: LoadKind::F32 | LoadKind::F64,
                ..
            } => Some(UNIVERSE),
            // A select is one of its arms: their hull.
            Inst::Select { a, b: other, .. } => Some(seen(b, *a)?.hull(seen(b, *other)?)),
            // An incoming value is read at the end of its predecessor,
            // under that block's bounds and the edge's own condition.
            Inst::Phi { incoming, .. } => incoming
                .iter()
                .filter_map(|&(pred, s)| {
                    let mut r = seen(pred, s)?;
                    if let Some((cond, holds)) = edge_condition(self.func, pred, b) {
                        let c = self.numbers.of(s);
                        let low_word = self
                            .func
                            .low_word_tests
                            .get(pred as usize)
                            .copied()
                            .unwrap_or(false);
                        edge_bounds(
                            self.func,
                            self.numbers,
                            self.params,
                            cond,
                            holds,
                            low_word,
                            |on, bound| {
                                if on == c {
                                    r = bound.narrow(r);
                                }
                            },
                        );
                    }
                    (r.lo <= r.hi).then_some(r)
                })
                .reduce(Range::hull),
            inst => {
                let mut unreached = false;
                let mut operands = assumed_imm(inst);
                // A 32-bit division reads extended low words, zero-extends.
                let low_word = match inst {
                    Inst::Binop { op, .. } | Inst::BinopI { op, .. }
                        if super::narrow::is_narrow_div(self.func, v as ValueId) =>
                    {
                        extend_range(match op {
                            BinOp::Div | BinOp::Mod => LoadKind::I32,
                            _ => LoadKind::U32,
                        })
                    }
                    _ => None,
                };
                let r = eval(inst, self.params, |o| {
                    let r = seen(b, o).unwrap_or_else(|| {
                        unreached = true;
                        UNIVERSE
                    });
                    operands = operands.hull(r);
                    match low_word {
                        Some(w) if !w.contains(r) => w,
                        _ => r,
                    }
                });
                let r = match low_word {
                    Some(_) if r.lo < 0 => UNIVERSE,
                    _ => r,
                };
                // A split remainder lies within its divisor (C99 6.5.5p6) where
                // the quotient register holds the whole quotient.
                let r = match split_remainder(self.func, v as ValueId) {
                    Some((op, q, n, d)) => match (seen(b, n), seen(b, d)) {
                        (Some(a), Some(m))
                            if !super::narrow::is_div32(&self.func.div32, q)
                                || op == BinOp::Modu
                                    && a.high_word_clear()
                                    && m.high_word_clear() =>
                        {
                            let k = r.meet(divmod(op, a, m));
                            if k.lo <= k.hi { k } else { r }
                        }
                        _ => r,
                    },
                    None => r,
                };
                let r = match self
                    .assumed
                    .get(v)
                    .copied()
                    .flatten()
                    .and_then(extend_range)
                {
                    // The register of a negative 32-bit quotient is
                    // zero-extended and holds no value of its type.
                    Some(w) if w.contains(operands) && low_word.is_none() => {
                        let m = r.meet(w);
                        if m.lo <= m.hi { m } else { w }
                    }
                    _ => r,
                };
                // A branch that read an earlier instance of this
                // expression bounds this one too.
                let r = self.guards.narrow(b, self.numbers.of(v as ValueId), r);
                (!unreached && r.lo <= r.hi).then_some(r)
            }
        }
    }
}

/// `(remainder op, quotient, dividend, divisor)` when `v` is the remainder
/// `n - (n / d) * d` the SSA builder splits, `d` folded to an immediate or not.
fn split_remainder(func: &FunctionSsa, v: ValueId) -> Option<(BinOp, ValueId, ValueId, ValueId)> {
    let Inst::Binop {
        op: BinOp::Sub,
        lhs: n,
        rhs: t,
    } = *func.insts.get(v as usize)?
    else {
        return None;
    };
    let (x, y) = match *func.insts.get(t as usize)? {
        Inst::Binop {
            op: BinOp::Mul,
            lhs,
            rhs,
        } => (lhs, Ok(rhs)),
        Inst::BinopI {
            op: BinOp::Mul,
            lhs,
            rhs_imm,
        } => (lhs, Err(rhs_imm)),
        _ => return None,
    };
    let quotient = |q: ValueId, by: Result<ValueId, i64>| match *func.insts.get(q as usize)? {
        Inst::Binop { op, lhs, rhs: d }
            if lhs == n
                && match by {
                    Ok(m) => m == d,
                    Err(k) => matches!(func.insts.get(d as usize), Some(&Inst::Imm(c)) if c == k),
                } =>
        {
            Some((crate::badc_codegen::ir::remainder_op(op)?, q, n, d))
        }
        _ => None,
    };
    quotient(x, y).or_else(|| y.ok().and_then(|m| quotient(m, Ok(x))))
}

/// The immediate operand of `inst`, zero for an instruction without one.
fn assumed_imm(inst: &Inst) -> Range {
    match inst {
        Inst::BinopI { rhs_imm, .. } => Range::exact(*rhs_imm),
        _ => Range::exact(0),
    }
}

/// Every value once: reachable blocks in reverse postorder, then the rest.
fn visit_order(func: &FunctionSsa, graph: &SuccGraph) -> Vec<ValueId> {
    let n = func.insts.len();
    let mut blocks = graph.postorder();
    blocks.reverse();
    let mut reached = alloc::vec![false; func.blocks.len()];
    for &b in &blocks {
        reached[b as usize] = true;
    }
    blocks.extend((0..func.blocks.len() as BlockId).filter(|&b| !reached[b as usize]));
    let mut seen = alloc::vec![false; n];
    let mut order: Vec<ValueId> = Vec::with_capacity(n);
    for b in blocks {
        for v in func.blocks[b as usize].inst_range.clone() {
            if (v as usize) < n && !core::mem::replace(&mut seen[v as usize], true) {
                order.push(v);
            }
        }
    }
    order.extend((0..n as ValueId).filter(|&v| !seen[v as usize]));
    order
}

/// The instructions reading `v` as an operand: `readers[starts[v]..starts[v + 1]]`.
fn reader_table(func: &FunctionSsa) -> (Vec<u32>, Vec<ValueId>) {
    let n = func.insts.len();
    // A split remainder's rule reads its divisor besides its operands.
    let divisors: Vec<(ValueId, ValueId)> = (0..n as ValueId)
        .filter_map(|v| split_remainder(func, v).map(|(_, _, _, d)| (v, d)))
        .collect();
    let mut starts = alloc::vec![0u32; n + 1];
    let mut count = |o: ValueId| {
        if (o as usize) < n {
            starts[o as usize + 1] += 1;
        }
    };
    for inst in &func.insts {
        inst.for_each_operand(&mut count);
    }
    divisors.iter().for_each(|&(_, d)| count(d));
    for i in 0..n {
        starts[i + 1] += starts[i];
    }
    let mut fill = starts.clone();
    let mut readers = alloc::vec![0; starts[n] as usize];
    let mut add = |o: ValueId, i: ValueId| {
        if (o as usize) < n {
            readers[fill[o as usize] as usize] = i;
            fill[o as usize] += 1;
        }
    };
    for (i, inst) in func.insts.iter().enumerate() {
        inst.for_each_operand(|o| add(o, i as ValueId));
    }
    divisors.iter().for_each(|&(v, d)| add(d, v));
    (starts, readers)
}

/// Rewrite `lhs op k` into an equivalent comparison on the value `lhs`
/// was built from, so a branch on a masked or offset expression also
/// bounds that value. Each step preserves the comparison's truth for
/// every operand value; `None` where it would not.
fn peel(insts: &[Inst], def: &[Range], op: BinOp, lhs: ValueId, k: i64) -> Option<(ValueId, i64)> {
    let (inner, step, c) = match insts.get(lhs as usize)? {
        Inst::BinopI { op, lhs, rhs_imm } => (*lhs, *op, *rhs_imm),
        _ => return None,
    };
    let equality = matches!(op, BinOp::Eq | BinOp::Ne);
    match step {
        // A mask that clears no bit the operand can hold is the
        // identity, so every comparison on the mask is one on the
        // operand.
        BinOp::And
            if is_low_mask(c)
                && Range {
                    lo: 0,
                    hi: c as i128,
                }
                .contains(*def.get(inner as usize).unwrap_or(&UNIVERSE)) =>
        {
            Some((inner, k))
        }
        // Exclusive-or and a constant offset are bijections on the
        // register, so an equality against the result is an equality
        // against the unique operand producing it. Neither preserves
        // order, so only equalities peel; both wrap, and so does the
        // preimage.
        BinOp::Xor if equality => Some((inner, k ^ c)),
        BinOp::Add if equality => Some((inner, k.wrapping_sub(c))),
        BinOp::Sub if equality => Some((inner, k.wrapping_add(c))),
        _ => None,
    }
}

/// Tables the walk consults but does not change while an edge's facts
/// are applied.
#[derive(Clone, Copy)]
struct Tables<'a> {
    numbers: &'a Numbering,
    def: &'a [Range],
    load_epoch: &'a [u64],
    params: &'a [Range],
}

/// Facts the edge from `pred` into its single successor carries: the
/// branch condition's own value, and the range its comparison implies
/// for the compared expressions and for what they were built from.
fn apply_edge(
    func: &FunctionSsa,
    tables: &Tables<'_>,
    facts: &mut Facts<Range>,
    epoch: u64,
    pred: BlockId,
    holds: bool,
) {
    let Tables {
        numbers,
        def,
        load_epoch,
        params,
    } = *tables;
    let canon = numbers.canon.as_slice();
    let cond = match func.blocks[pred as usize].terminator {
        Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. } => cond,
        _ => return,
    };
    let insts = func.insts.as_slice();
    // The branch tests the condition against zero, so the taken edge
    // says only that it is not zero -- `if (x & 4)` reaches its body
    // with the value 4, not 1. A comparison bounds both of its operands,
    // at the width it reads them.
    // `c` is an expression's first instance on the tape, whose definition
    // range can carry a guard of its own block; each reader meets the
    // fact with its own instance's range instead.
    let low_word = func
        .low_word_tests
        .get(pred as usize)
        .copied()
        .unwrap_or(false);
    edge_bounds(func, numbers, params, cond, holds, low_word, |c, bound| {
        let key = key_of(func, canon, c);
        let r = bound.narrow(facts.get(key));
        facts.set(key, r);
    });
    // A condition that is itself a comparison against one value settles
    // that comparison and bounds what its operand was built from. Any
    // other condition is the zero test the branch performs, so it peels
    // as `cond != 0` -- the shape a branch-cond fold leaves after
    // rewriting `Bz(x != 0)` to `Bz(x)`.
    let (op, lhs, rhs_range) = match insts.get(cond as usize) {
        Some(Inst::BinopI { op, lhs, rhs_imm }) if comparison(*op).is_some() => {
            (*op, *lhs, Range::exact(*rhs_imm))
        }
        Some(Inst::Binop { op, lhs, rhs }) if comparison(*op).is_some() => {
            let r = held(facts, def, key_of(func, canon, *rhs), *rhs);
            if r.lo != r.hi {
                return;
            }
            (*op, *lhs, r)
        }
        Some(_) => (BinOp::Ne, cond, Range::exact(0)),
        None => return,
    };
    let Ok(mut k) = i64::try_from(rhs_range.lo) else {
        return;
    };
    let narrow = width_of(func, cond, op) != Width::Full;
    let mut lhs = lhs;
    // Walk down the expression the comparison was built from, recording
    // the bound each rewriting implies. The chain is finite (each step
    // moves to an operand) and bounded here against a cyclic tape.
    for _ in 0..insts.len().min(8) {
        // The comparison itself is settled on this edge, and so is its
        // negation. An expression recomputing either in the dominated
        // subtree reads the answer, which is what decides a test the
        // operands' bounds leave open -- a disequality against a value
        // with no bound on either side of it.
        for (op, v) in [(Some(op), holds), (negate(op), !holds)] {
            if let Some(op) = op.filter(|op| comparison(*op).is_some()) {
                facts.narrow(cmp_key(canon, lhs, op, k, narrow), Range::exact(v as i64));
            }
        }
        // The steps below rewrite a comparison of the whole register.
        if narrow {
            break;
        }
        let key = key_of(func, canon, lhs);
        if let Some(r) = implied(op, Range::exact(k), holds, held(facts, def, key, lhs)) {
            facts.narrow(key, r);
            // The compared value is what memory held when the load ran,
            // so the bound describes a later load of the same expression
            // only while nothing can have written in between.
            if load_epoch.get(lhs as usize) == Some(&epoch)
                && let Some(ek) = load_expr_key(insts, canon, lhs)
            {
                facts.narrow(ek, r);
            }
        }
        match peel(insts, def, op, lhs, k) {
            Some((inner, next)) => (lhs, k) = (inner, next),
            None => break,
        }
    }
}

/// Records the order of two values that the edge from `pred` implies, where the
/// branch tests a comparison of the two or what is made of its result.
fn apply_pair(
    func: &FunctionSsa,
    tables: &Tables<'_>,
    pairs: &mut Facts<Order>,
    pred: BlockId,
    mut holds: bool,
) {
    let (Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. }) =
        func.blocks[pred as usize].terminator
    else {
        return;
    };
    let mut v = cond;
    for _ in 0..8 {
        (v, holds) = match func.insts.get(v as usize) {
            Some(&Inst::Binop { op, lhs, rhs }) => {
                if let Some(order) = Order::of(op, holds) {
                    let narrow = width_of(func, v, op) != Width::Full;
                    let (key, is_swapped) = pair_key(&tables.numbers.canon, lhs, rhs, narrow);
                    pairs.narrow(key, if is_swapped { order.swapped() } else { order });
                }
                return;
            }
            Some(&Inst::BinopI {
                op: op @ (BinOp::Eq | BinOp::Ne),
                lhs,
                rhs_imm: 0,
            }) if width_of(func, v, op) == Width::Full => (lhs, holds == (op == BinOp::Ne)),
            Some(_) => match peel(&func.insts, tables.def, BinOp::Ne, v, 0) {
                Some((inner, 0)) => (inner, holds),
                _ => return,
            },
            None => return,
        };
    }
}

/// The unsigned order that the edge from `pred` implies: the lesser of two
/// values is below the greatest that the other can be, and the greater above
/// the least.
fn apply_order(
    func: &FunctionSsa,
    tables: &Tables<'_>,
    facts: &Facts<Range>,
    orders: &mut Facts<Unsigned>,
    epoch: u64,
    pred: BlockId,
    holds: bool,
) {
    let canon = tables.numbers.canon.as_slice();
    let insts = func.insts.as_slice();
    let (Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. }) =
        func.blocks[pred as usize].terminator
    else {
        return;
    };
    let (op, lhs, rhs) = match insts.get(cond as usize) {
        Some(&Inst::BinopI { op, lhs, rhs_imm }) if comparison(op).is_some() => {
            (op, lhs, Err(rhs_imm))
        }
        Some(&Inst::Binop { op, lhs, rhs }) if comparison(op).is_some() => (op, lhs, Ok(rhs)),
        // A test of the low word finds a zero there, not in the whole.
        Some(_) if holds || func.low_word_tests.get(pred as usize) != Some(&true) => {
            (BinOp::Ne, cond, Err(0))
        }
        _ => return,
    };
    if lhs != cond && width_of(func, cond, op) != Width::Full {
        return;
    }
    let Some(op) = (if holds { Some(op) } else { negate(op) }) else {
        return;
    };
    let of = |v: ValueId| unsigned_at(facts, orders, tables.def, key_of(func, canon, v), v);
    let (l, r) = (of(lhs), rhs.map_or_else(Unsigned::exact, of));
    let Some((l, r)) = l.ordered(op, r) else {
        return;
    };
    for (v, u) in [(Ok(lhs), l), (rhs, r)] {
        let Ok(v) = v else { continue };
        orders.narrow(key_of(func, canon, v), u);
        if tables.load_epoch.get(v as usize) == Some(&epoch)
            && let Some(ek) = load_expr_key(insts, canon, v)
        {
            orders.narrow(ek, u);
        }
    }
}

/// What is known about `v`, read as unsigned, at this walk position.
fn unsigned_at(
    facts: &Facts<Range>,
    orders: &Facts<Unsigned>,
    def: &[Range],
    key: Key,
    v: ValueId,
) -> Unsigned {
    Unsigned::of(held(facts, def, key, v)).meet(orders.get(key))
}

/// What is known about `v` at this walk position: the dominating facts
/// recorded for its expression, met with what its definition alone says.
fn held(facts: &Facts<Range>, def: &[Range], key: Key, v: ValueId) -> Range {
    facts
        .get(key)
        .meet(*def.get(v as usize).unwrap_or(&UNIVERSE))
}

/// Rewrite every comparison the dominating conditions settle. `params`
/// is the entry range of each declared parameter, empty when none is
/// known. Returns whether the function changed, so the caller's fixed
/// point can re-run the branch fold and the prune on the result. A body
/// the fold left unchanged under the same `params` is not walked again.
pub(crate) fn run_one(func: &mut FunctionSsa, params: &[Range]) -> bool {
    use crate::badc_codegen::ssa::settled::{Step, unless_settled};
    unless_settled(func, Step::ValueRange(params), |f| fold(f, params))
}

/// The ranges of both operands of each integer operation `wanted` names,
/// where it runs: under the conditions that dominate it, and with what is
/// known of the memory that an operand was loaded from.
pub(crate) fn operands_where_read(
    func: &FunctionSsa,
    wanted: &dyn Fn(ValueId) -> bool,
) -> HashMap<ValueId, [Range; 2]> {
    let mut found = HashMap::default();
    survey(func, &[], &mut |v, at| {
        if let Inst::Binop { lhs, rhs, .. } = func.insts[v as usize]
            && wanted(v)
        {
            found.insert(v, [at(lhs), at(rhs)]);
        }
    });
    found
}

/// What the walk over the dominator tree finds to rewrite.
#[derive(Default)]
struct Rewrites {
    folded: Vec<(u32, i64)>,
    /// Divisions [`unsigned_form`] applies to.
    unsigned: Vec<ValueId>,
    /// Conversions of an unsigned value below 2^63, for which the signed
    /// conversion, one instruction on every target, gives the same.
    signed: Vec<ValueId>,
    /// Zero-test terminators the walk's facts settle: (block, cond is
    /// non-zero). Applied after the walk so the CFG the tables describe
    /// stays fixed while facts flow.
    branch_folds: Vec<(BlockId, bool)>,
}

/// Visits every instruction with what is known of the values where it runs.
type Visit<'a> = dyn FnMut(ValueId, &dyn Fn(ValueId) -> Range) + 'a;

fn survey(func: &FunctionSsa, params: &[Range], visit: &mut Visit<'_>) -> Rewrites {
    let n = func.blocks.len();
    if n == 0 {
        return Rewrites::default();
    }
    let graph = SuccGraph::current(func);
    let idom = crate::badc_codegen::ssa::mem2reg::dominators(func);
    let ranges = Ranges::compute_over(func, (&graph, &idom), params, &[]);
    let (numbers, def) = (ranges.numbers, ranges.def);
    let canon = numbers.canon.as_slice();
    // Dominator-tree children, so the walk visits each block once with
    // its dominators' facts in scope.
    let mut children: Vec<Vec<BlockId>> = alloc::vec![Vec::new(); n];
    for (b, &d) in idom.iter().enumerate().take(n).skip(1) {
        if d != BlockId::MAX && (d as usize) != b {
            children[d as usize].push(b as BlockId);
        }
    }
    let mut facts: Facts<Range> = Facts::default();
    let mut orders: Facts<Unsigned> = Facts::default();
    let mut pairs: Facts<Order> = Facts::default();
    let Rewrites {
        mut folded,
        mut unsigned,
        mut signed,
        mut branch_folds,
    } = Rewrites::default();
    // Walk-position memory epoch: bumped at every potential write. A
    // load's recorded epoch says whether its value still equals what a
    // load of the same expression would produce here.
    let mut epoch: u64 = 1;
    let mut load_epoch: Vec<u64> = alloc::vec![0; func.insts.len()];
    // Explicit stack: `Enter(b)` walks the block, `Leave(mark, epoch)`
    // drops the facts its subtree contributed and restores the walk
    // position's epoch. The epoch is path state like the facts: a
    // sibling subtree's writes are not on this path, and SSA dominance
    // keeps its values out of this path's operands, so the numeric
    // reuse after a rewind is unobservable.
    enum Step {
        Enter(BlockId),
        Leave([usize; 3], u64),
    }
    let mut stack = alloc::vec![Step::Enter(0)];
    while let Some(step) = stack.pop() {
        let b = match step {
            Step::Leave([mark, order_mark, pair_mark], at) => {
                facts.rewind(mark);
                orders.rewind(order_mark);
                pairs.rewind(pair_mark);
                epoch = at;
                continue;
            }
            Step::Enter(b) => b,
        };
        let marks = [facts.mark(), orders.mark(), pairs.mark()];
        stack.push(Step::Leave(marks, epoch));
        // A block reached from one predecessor carries that edge's
        // condition; with more than one predecessor the paths disagree,
        // and a joined-over path may have written the memory a load
        // fact describes.
        if let Some(p) = sole_pred(&graph, b) {
            let holds = match func.blocks[p as usize].terminator {
                Terminator::Bz {
                    target,
                    fall_through,
                    ..
                } if target != fall_through => Some(target != b),
                Terminator::Bnz {
                    target,
                    fall_through,
                    ..
                } if target != fall_through => Some(target == b),
                _ => None,
            };
            if let Some(holds) = holds {
                let tables = Tables {
                    numbers: &numbers,
                    def: &def,
                    load_epoch: &load_epoch,
                    params,
                };
                apply_pair(func, &tables, &mut pairs, p, holds);
                apply_order(func, &tables, &facts, &mut orders, epoch, p, holds);
                apply_edge(func, &tables, &mut facts, epoch, p, holds);
            }
        } else {
            facts.wipe_loads();
            orders.wipe_loads();
            epoch += 1;
        }
        let range = func.blocks[b as usize].inst_range.clone();
        for pc in range.start..range.end {
            let inst = &func.insts[pc as usize];
            if Inst::may_write_memory(inst) {
                // What a store puts in memory bounds a later read of
                // the same location. Read the value's range before the
                // wipe -- it may itself rest on a load fact -- and
                // record the reading afterwards, so the store's own
                // invalidation does not drop what it just established.
                let established = {
                    stored_facts(canon, inst, |v| {
                        held(&facts, &def, key_of(func, canon, v), v)
                    })
                };
                facts.wipe_loads();
                orders.wipe_loads();
                epoch += 1;
                for (k, r) in established {
                    facts.set(k, r);
                }
            }
            let insts = func.insts.as_slice();
            let at = |v: ValueId| held(&facts, &def, key_of(func, canon, v), v);
            visit(pc, &at);
            let key = key_of(func, canon, pc);
            let ekey = load_expr_key(insts, canon, pc);
            let mut r = eval(inst, params, at).meet(held(&facts, &def, key, pc));
            // At the load itself the positional fact is current, so the
            // value it produces meets it, and the value read here is
            // what the expression produces until the next write.
            if let Some(ek) = ekey {
                r = r.meet(facts.get(ek));
                load_epoch[pc as usize] = epoch;
            }
            // A comparison reads its operands at its own width.
            let decided = match inst {
                Inst::BinopI { op, lhs, rhs_imm } => {
                    let w = width_of(func, pc, *op);
                    decide(*op, read_at(w, at(*lhs)), Range::exact(*rhs_imm))
                }
                Inst::Binop { op, lhs, rhs } => {
                    let w = width_of(func, pc, *op);
                    decide(*op, read_at(w, at(*lhs)), read_at(w, at(*rhs)))
                }
                _ => None,
            };
            let order = |v: ValueId| unsigned_at(&facts, &orders, &def, key_of(func, canon, v), v);
            let decided = decided.or_else(|| match *inst {
                Inst::BinopI { op, lhs, rhs_imm } if width_of(func, pc, op) == Width::Full => {
                    order(lhs).decide(op, Unsigned::exact(rhs_imm))
                }
                Inst::Binop { op, lhs, rhs } if width_of(func, pc, op) == Width::Full => {
                    order(lhs).decide(op, order(rhs))
                }
                _ => None,
            });
            let decided = decided.or_else(|| match *inst {
                Inst::Binop { op, lhs, rhs } if comparison(op).is_some() => {
                    let narrow = width_of(func, pc, op) != Width::Full;
                    let (key, is_swapped) = pair_key(canon, lhs, rhs, narrow);
                    let order = pairs.get(key);
                    (if is_swapped { order.swapped() } else { order }).decide(op)
                }
                _ => None,
            });
            // A constant moves the bounds of what it is added to. Those of a
            // result that is not negative are its range.
            let moved = match *inst {
                _ if r.non_negative() => None,
                Inst::BinopI { op, lhs, rhs_imm } => match op {
                    BinOp::Add => order(lhs).moved(rhs_imm),
                    BinOp::Sub => rhs_imm.checked_neg().and_then(|k| order(lhs).moved(k)),
                    _ => None,
                },
                _ => ekey.map(|ek| orders.get(ek)),
            };
            if let Some(u) = moved.filter(|&u| u != Unsigned::ALL) {
                orders.narrow(key, u);
            }
            if let Inst::BinopI { op, lhs, .. } | Inst::Binop { op, lhs, .. } = inst
                && let Some(d) = match inst {
                    Inst::BinopI { rhs_imm, .. } => Some(Range::exact(*rhs_imm)),
                    Inst::Binop { rhs, .. } => Some(at(*rhs)),
                    _ => None,
                }
                && unsigned_form(*op).is_some()
                && d.lo == d.hi
                && d.lo > 0
                && (d.lo as u128).is_power_of_two()
                && at(*lhs).non_negative()
            {
                unsigned.push(pc);
            }
            if let Inst::FpCast {
                kind: FpCastKind::UIntToFp,
                value,
            } = inst
                && at(*value).non_negative()
            {
                signed.push(pc);
            }
            // Either the operands' bounds answer the comparison, or the
            // bounds on the expression itself have closed to one value
            // -- which is how a dominating branch's own answer reaches a
            // repetition of it. Only a pure integer operation is
            // rewritten: its result is a function of its operands, so
            // replacing it with that value drops nothing else.
            let point = || match r.lo == r.hi
                && matches!(
                    inst,
                    Inst::BinopI { op, .. } | Inst::Binop { op, .. } if is_pure_int(*op)
                ) {
                true => i64::try_from(r.lo).ok(),
                false => None,
            };
            let r = match decided.map(|v| v as i64).or_else(point) {
                Some(v) => {
                    folded.push((pc, v));
                    Range::exact(v)
                }
                None => r,
            };
            // What its definition says of a value holds without a fact.
            if r != def[pc as usize] {
                facts.set(key, r);
                if let Some(ek) = ekey {
                    facts.set(ek, r);
                }
            }
        }
        // The facts at the block's end also settle its own zero-test
        // terminator when they pin the condition's value. The pin is
        // path-local, so no instruction rewrite can carry it; folding
        // the branch here is the terminator's form of the comparison
        // rewrite above.
        if let Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. } =
            func.blocks[b as usize].terminator
            && cond != crate::badc_codegen::ir::NO_VALUE
        {
            let r = held(&facts, &def, key_of(func, canon, cond), cond);
            if let Some(nz) = decide(BinOp::Ne, r, Range::exact(0)) {
                branch_folds.push((b as BlockId, nz));
            }
        }
        for &c in &children[b as usize] {
            stack.push(Step::Enter(c));
        }
    }
    Rewrites {
        folded,
        unsigned,
        signed,
        branch_folds,
    }
}

fn fold(func: &mut FunctionSsa, params: &[Range]) -> bool {
    let Rewrites {
        folded,
        unsigned,
        signed,
        branch_folds,
    } = survey(func, params, &mut |_, _| {});
    for &(pc, v) in &folded {
        func.insts[pc as usize] = Inst::Imm(v);
    }
    for &pc in &unsigned {
        if let Inst::BinopI { op, .. } | Inst::Binop { op, .. } = &mut func.insts[pc as usize]
            && let Some(u) = unsigned_form(*op)
        {
            *op = u;
        }
    }
    for &pc in &signed {
        if let Inst::FpCast { kind, .. } = &mut func.insts[pc as usize] {
            *kind = FpCastKind::IntToFp;
        }
    }
    // Apply the deferred terminator folds and drop each removed edge's
    // phi incomings so the successor reflects its real predecessors.
    let mut removed: Vec<(BlockId, BlockId)> = Vec::new();
    for &(b, nonzero) in &branch_folds {
        let (taken, not_taken) = match func.blocks[b as usize].terminator {
            Terminator::Bz {
                target,
                fall_through,
                ..
            } => {
                if nonzero {
                    (fall_through, target)
                } else {
                    (target, fall_through)
                }
            }
            Terminator::Bnz {
                target,
                fall_through,
                ..
            } => {
                if nonzero {
                    (target, fall_through)
                } else {
                    (fall_through, target)
                }
            }
            _ => continue,
        };
        func.blocks[b as usize].terminator = Terminator::Jmp(taken);
        if not_taken != taken {
            removed.push((b, not_taken));
        }
    }
    for (from, to) in removed {
        let Some(block) = func.blocks.get(to as usize) else {
            continue;
        };
        for i in block.inst_range.clone() {
            if let Inst::Phi { incoming, .. } = &mut func.insts[i as usize] {
                incoming.retain(|&(pred, _)| pred != from);
            }
        }
    }
    !folded.is_empty() || !branch_folds.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `x <u y` says that `x` is not the greatest value and `y` not zero,
    /// where it holds and nowhere else.
    #[test]
    fn an_unsigned_order_excludes_the_ends() {
        use crate::badc_codegen::ir::Block;
        let param = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        };
        let binop_i = |op, lhs, rhs_imm| Inst::BinopI { op, lhs, rhs_imm };
        let block = |inst_range, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range,
            terminator,
        };
        let tests = || {
            [
                binop_i(BinOp::Eq, 0, -1),
                binop_i(BinOp::Ne, 1, 0),
                binop_i(BinOp::Eq, 1, -1),
                binop_i(BinOp::Ne, 0, 0),
            ]
        };
        // The first two tests are decided where v0 < v1, the others where
        // v1 < v0. A signed order decides none.
        for (op, expected) in [
            (BinOp::Ult, vec![3, 4]),
            (BinOp::Uge, vec![7, 8]),
            (BinOp::Ugt, vec![5, 6]),
            (BinOp::Ule, vec![9, 10]),
            (BinOp::Lt, vec![]),
        ] {
            let mut insts = vec![param(0), param(1), Inst::Binop { op, lhs: 0, rhs: 1 }];
            insts.extend(tests());
            insts.extend(tests());
            let mut f = FunctionSsa {
                inst_src: vec![Default::default(); insts.len()],
                insts: insts.into(),
                blocks: vec![
                    block(
                        0..3,
                        Terminator::Bnz {
                            cond: 2,
                            target: 1,
                            fall_through: 2,
                        },
                    ),
                    block(3..7, Terminator::Return(Some(3))),
                    block(7..11, Terminator::Return(Some(7))),
                ]
                .into(),
                ..Default::default()
            };
            run_one(&mut f, &[]);
            let folded: Vec<usize> = (3..11)
                .filter(|&v| matches!(f.insts[v], Inst::Imm(_)))
                .collect();
            assert_eq!(folded, expected, "{op:?}");
        }
    }

    /// An unsigned bound from below decides the later tests for less, also
    /// of the value less a constant, unless that can wrap.
    #[test]
    fn an_unsigned_bound_from_below_decides_later_tests() {
        use crate::badc_codegen::ir::Block;
        let binop_i = |op, lhs, rhs_imm| Inst::BinopI { op, lhs, rhs_imm };
        let block = |inst_range, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range,
            terminator,
        };
        let insts = vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            binop_i(BinOp::Uge, 0, 4),
            binop_i(BinOp::Ult, 0, 1),
            binop_i(BinOp::Ne, 0, 3),
            binop_i(BinOp::Ugt, 0, 4),
            binop_i(BinOp::Sub, 0, 1),
            binop_i(BinOp::Uge, 5, 3),
            binop_i(BinOp::Uge, 5, 4),
            binop_i(BinOp::Sub, 0, 5),
            binop_i(BinOp::Uge, 8, 1),
            binop_i(BinOp::Lt, 0, 1),
        ];
        let mut f = FunctionSsa {
            inst_src: vec![Default::default(); insts.len()],
            insts: insts.into(),
            blocks: vec![
                block(
                    0..2,
                    Terminator::Bz {
                        cond: 1,
                        target: 2,
                        fall_through: 1,
                    },
                ),
                block(2..11, Terminator::Return(Some(2))),
                block(11..11, Terminator::Return(None)),
            ]
            .into(),
            ..Default::default()
        };
        run_one(&mut f, &[]);
        let folded: Vec<(usize, i64)> = (f.insts.iter().enumerate())
            .filter_map(|(v, i)| match i {
                Inst::Imm(k) => Some((v, *k)),
                _ => None,
            })
            .collect();
        assert_eq!(folded, [(2, 0), (3, 1), (6, 1)]);
    }

    /// An unsigned value whose top bit is known to be clear, by its
    /// definition or by a branch ahead, converts as a signed one.
    #[test]
    fn an_unsigned_value_below_the_sign_bit_converts_as_signed() {
        use crate::badc_codegen::ir::Block;
        let to_fp = |value| Inst::FpCast {
            kind: FpCastKind::UIntToFp,
            value,
        };
        let binop_i = |op, lhs, rhs_imm| Inst::BinopI { op, lhs, rhs_imm };
        let block = |inst_range, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range,
            terminator,
        };
        let insts = vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            binop_i(BinOp::Shru, 0, 1),
            to_fp(1),
            to_fp(0),
            binop_i(BinOp::Ult, 0, 1000),
            to_fp(0),
            to_fp(0),
        ];
        let mut f = FunctionSsa {
            inst_src: vec![Default::default(); insts.len()],
            insts: insts.into(),
            blocks: vec![
                block(
                    0..5,
                    Terminator::Bnz {
                        cond: 4,
                        target: 1,
                        fall_through: 2,
                    },
                ),
                block(5..6, Terminator::Return(Some(5))),
                block(6..7, Terminator::Return(Some(6))),
            ]
            .into(),
            ..Default::default()
        };
        run_one(&mut f, &[]);
        let kinds: Vec<_> = (f.insts.iter())
            .filter_map(|i| match i {
                Inst::FpCast { kind, .. } => Some(*kind == FpCastKind::IntToFp),
                _ => None,
            })
            .collect();
        assert_eq!(kinds, [true, false, true, false]);
    }

    /// A narrow read is bounded by its width wherever it reads: a frame
    /// object's field past the slot's base, and an indexed element.
    #[test]
    fn a_narrow_read_is_bounded_at_any_displacement() {
        use crate::badc_codegen::ir::{Block, IndexExt};
        let insts = vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::LoadLocal {
                off: -2,
                disp: 12,
                kind: LoadKind::U32,
                volatile: false,
            },
            Inst::LoadIndexed {
                base: 0,
                index: 0,
                index_ext: IndexExt::None,
                scale: 2,
                disp: 0,
                kind: LoadKind::I16,
                abs_base: false,
            },
        ];
        let f = FunctionSsa {
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); 3],
            f32_values: vec![false; 3].into(),
            insts: insts.into(),
            blocks: vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..3,
                terminator: Terminator::Return(Some(1)),
            }]
            .into(),
            ..FunctionSsa::default()
        };
        let r = def_ranges(&f, &[]);
        assert!(
            r[1] == Range {
                lo: 0,
                hi: 0xffff_ffff
            }
        );
        assert!(
            r[2] == Range {
                lo: -0x8000,
                hi: 0x7fff
            }
        );
    }

    /// A product's bounds are its corners' extremes, whatever the signs,
    /// and unbounded where a corner leaves 64 bits.
    #[test]
    fn a_product_is_bounded_by_its_corners() {
        let r = |lo: i128, hi: i128| Range { lo, hi };
        assert_eq!(product(r(0, 255), r(0, 255)), r(0, 65025));
        assert_eq!(product(r(-3, 2), r(4, 5)), r(-15, 10));
        assert_eq!(product(r(-3, -2), r(-5, 4)), r(-12, 15));
        assert_eq!(product(r(0, 1 << 33), r(0, 1 << 33)), UNIVERSE);
    }
    use crate::badc_codegen::ir::{Block, Terminator};
    use alloc::vec;

    fn fresh(insts: Vec<Inst>, n_params: usize) -> FunctionSsa {
        let n = insts.len();
        FunctionSsa {
            n_params,
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); n],
            f32_values: vec![false; n].into(),
            insts: insts.into(),
            blocks: vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n as u32,
                terminator: Terminator::Return(None),
            }]
            .into(),
            ..FunctionSsa::default()
        }
    }

    /// A fold that changes nothing is held as settled for the body, its
    /// marks and the parameter ranges it read; a change to any of them
    /// walks the body again.
    #[test]
    fn a_settled_body_is_walked_again_only_once_it_changes() {
        let mut f = fresh(vec![Inst::Imm(1), Inst::Imm(2)], 0);
        let settled = |f: &FunctionSsa, params: &[Range]| {
            let step = crate::badc_codegen::ssa::settled::Step::ValueRange(params);
            f.settled.holds(step, f.body_key())
        };
        assert!(!run_one(&mut f, &[]));
        assert!(settled(&f, &[]));
        assert!(!run_one(&mut f, &[]));
        assert!(!settled(&f, &[Range::exact(0)]));
        f.cmp32 = vec![false, true].into();
        assert!(!settled(&f, &[]));
        assert!(!run_one(&mut f, &[]));
        f.insts[1] = Inst::Imm(3);
        assert!(!settled(&f, &[]));
    }

    /// `p >= 0` for a parameter read at a narrower width than the
    /// register the caller filled. The read is what produces the
    /// parameter's value, so a caller range reaching outside the read
    /// width says nothing: the entry value of an `I32` parameter whose
    /// argument was `0x80000000` is `INT_MIN`, not `0x80000000`.
    #[test]
    fn narrow_parameter_declines_a_range_wider_than_its_read() {
        let insts = |kind| {
            alloc::vec![
                Inst::ParamRef { idx: 0, kind },
                Inst::BinopI {
                    op: BinOp::Ge,
                    lhs: 0,
                    rhs_imm: 0,
                },
            ]
        };
        let wide = Range {
            lo: 0,
            hi: 0xffff_ffff,
        };
        let mut f = fresh(insts(LoadKind::I32), 1);
        assert!(
            !run_one(&mut f, &[wide]),
            "a range wider than the parameter's read width must not decide the comparison"
        );
        // The same range on a parameter read at full width does decide
        // it, and so does a range the narrow read leaves untouched.
        let mut f = fresh(insts(LoadKind::I64), 1);
        assert!(run_one(&mut f, &[wide]));
        assert!(matches!(f.insts[1], Inst::Imm(1)));
        let mut f = fresh(insts(LoadKind::I32), 1);
        assert!(run_one(&mut f, &[Range { lo: 0, hi: 1000 }]));
        assert!(matches!(f.insts[1], Inst::Imm(1)));
    }

    /// A dominating unsigned guard on a loaded field bounds what a
    /// re-materialized load of the same field produces (a macro that
    /// expands its argument twice reads the field once for the guard and
    /// once for the value), and a store in between ends the fact.
    #[test]
    fn guarded_field_reload_carries_the_bound_until_a_store() {
        use crate::badc_codegen::ir::StoreKind;
        // b0: a = LocalAddr(-1); x = Load[a+8]; c = x >=u 100; Bz c -> b2 else b1
        // b1: return
        // b2: a' = LocalAddr(-1); [store a'+8 when poisoned]
        //     y = Load[a'+8]; y >= 0; return
        let build = |poison: bool| {
            let mut insts = alloc::vec![
                Inst::LocalAddr(-1),
                Inst::Load {
                    addr: 0,
                    disp: 8,
                    kind: LoadKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::BinopI {
                    op: BinOp::Uge,
                    lhs: 1,
                    rhs_imm: 100,
                },
                Inst::LocalAddr(-1),
            ];
            if poison {
                // The stored value is the address itself, which carries
                // no bounds: the reload is then decided by the store's
                // invalidation alone, which is what this pins. A store
                // of a bounded value establishes its own fact and is
                // covered by `stored_value_bounds_a_later_reload`.
                insts.push(Inst::Store {
                    addr: 3,
                    disp: 8,
                    value: 3,
                    kind: StoreKind::I64,
                    volatile: false,
                    align: 0,
                    pc_rel: false,
                });
            }
            let load = insts.len() as u32;
            insts.push(Inst::Load {
                addr: 3,
                disp: 8,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            });
            insts.push(Inst::BinopI {
                op: BinOp::Ge,
                lhs: load,
                rhs_imm: 0,
            });
            let n = insts.len() as u32;
            let block = |range: core::ops::Range<u32>, t: Terminator| Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: range,
                terminator: t,
            };
            FunctionSsa {
                inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); n as usize],
                f32_values: vec![false; n as usize].into(),
                insts: insts.into(),
                blocks: vec![
                    block(
                        0..3,
                        Terminator::Bz {
                            cond: 2,
                            target: 2,
                            fall_through: 1,
                        },
                    ),
                    block(3..3, Terminator::Return(None)),
                    block(3..n, Terminator::Return(Some(n - 1))),
                ]
                .into(),
                ..FunctionSsa::default()
            }
        };
        let mut clean = build(false);
        assert!(run_one(&mut clean, &[]), "the guarded reload must fold");
        assert!(
            matches!(clean.insts[5], Inst::Imm(1)),
            "x <u 100 pins the reload to [0, 99], so y >= 0 is 1"
        );
        let mut poisoned = build(true);
        run_one(&mut poisoned, &[]);
        assert!(
            matches!(poisoned.insts[6], Inst::BinopI { .. }),
            "a store between the guard and the reload must end the fact"
        );
    }

    /// What a store writes bounds a later read of the location, at the
    /// load kinds that give the value back unchanged. A narrower read
    /// converts the value (C99 6.3.1.3), so it takes no bound from a
    /// source range that does not fit the width it reads.
    #[test]
    fn stored_value_bounds_a_later_reload() {
        use crate::badc_codegen::ir::StoreKind;
        // a = LocalAddr(-1); p = ParamRef(0); v = p & 0x1ff;
        // store[a+8] = v (I64 or I8); y = load[a+8] (matching kind);
        // y >= 0
        let build = |kind: StoreKind, load_kind: LoadKind| {
            let insts = alloc::vec![
                Inst::LocalAddr(-1),
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::BinopI {
                    op: BinOp::And,
                    lhs: 1,
                    rhs_imm: 0x1ff,
                },
                Inst::Store {
                    addr: 0,
                    disp: 8,
                    value: 2,
                    kind,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::Load {
                    addr: 0,
                    disp: 8,
                    kind: load_kind,
                    volatile: false,
                    align: 0,
                    pc_rel: false
                },
                Inst::BinopI {
                    op: BinOp::Ge,
                    lhs: 4,
                    rhs_imm: 0,
                },
            ];
            fresh(insts, 1)
        };
        // Full width: the read gives the value back, so [0, 511] holds.
        let mut wide = build(StoreKind::I64, LoadKind::I64);
        run_one(&mut wide, &[]);
        assert!(
            matches!(wide.insts[5], Inst::Imm(1)),
            "an I64 reload of an I64 store takes the stored bound"
        );
        // A byte store of a value that does not fit a byte: the read
        // sign-extends different bits, so the stored bound says nothing.
        let mut narrow = build(StoreKind::I8, LoadKind::I8);
        run_one(&mut narrow, &[]);
        assert!(
            matches!(narrow.insts[5], Inst::BinopI { .. }),
            "a signed byte reload of a [0, 511] store takes no bound"
        );
    }

    /// A branch fact about a load taken before an intervening write
    /// describes that value, not the expression: a fresh load of the
    /// same slot after the write must not inherit the bound (inlined
    /// asm helpers reuse one output slot, so the shape is common).
    #[test]
    fn stale_load_fact_does_not_reach_a_fresh_load() {
        use crate::badc_codegen::ir::StoreKind;
        let insts = alloc::vec![
            Inst::LocalAddr(-1),
            Inst::Load {
                addr: 0,
                disp: 8,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            // The write separating the load from the branch that
            // tests it.
            Inst::Store {
                addr: 0,
                disp: 8,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::BinopI {
                op: BinOp::Uge,
                lhs: 1,
                rhs_imm: 100,
            },
            Inst::LocalAddr(-1),
            Inst::Load {
                addr: 4,
                disp: 8,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
            Inst::BinopI {
                op: BinOp::Ge,
                lhs: 5,
                rhs_imm: 0,
            },
        ];
        let n = insts.len() as u32;
        let block = |range: core::ops::Range<u32>, t: Terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator: t,
        };
        let mut f = FunctionSsa {
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); n as usize],
            f32_values: vec![false; n as usize].into(),
            insts: insts.into(),
            blocks: vec![
                block(
                    0..4,
                    Terminator::Bz {
                        cond: 3,
                        target: 2,
                        fall_through: 1,
                    },
                ),
                block(4..4, Terminator::Return(None)),
                block(4..n, Terminator::Return(Some(n - 1))),
            ]
            .into(),
            ..FunctionSsa::default()
        };
        run_one(&mut f, &[]);
        assert!(
            matches!(f.insts[6], Inst::BinopI { .. }),
            "the bound belongs to the pre-store value, not the reload"
        );
    }

    /// A floating parameter's entry value is not an integer, so an
    /// integer bound must not reach it.
    #[test]
    fn floating_parameter_takes_no_interprocedural_range() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::F64,
                },
                Inst::BinopI {
                    op: BinOp::Ge,
                    lhs: 0,
                    rhs_imm: 0,
                },
            ],
            1,
        );
        assert!(!run_one(&mut f, &[Range { lo: 0, hi: 1000 }]));
    }

    /// A loop-carried state variable takes the hull of what reaches its
    /// phi, so the loop's own exit test excludes the state the body's
    /// dispatch has an arm for. Without the merged bounds the exit test
    /// is a disequality against an unbounded value and settles nothing.
    ///
    /// b0: v0 = 2                                  -> b1
    /// b1: v1 = phi(b0: v0, b3: v4); v2 = v1 != 0  Bnz v2 -> b2 else b4
    /// b2: v3 = (v1 == 0)   -- the arm to decide   -> b3
    /// b3: v4 = 1                                  -> b1
    #[test]
    fn loop_state_phi_bounds_the_dispatch() {
        let insts = alloc::vec![
            Inst::Imm(2), // v0
            Inst::Phi {
                incoming: alloc::vec![(0, 0), (3, 4)],
                kind: LoadKind::I64,
            }, // v1
            Inst::BinopI {
                op: BinOp::Ne,
                lhs: 1,
                rhs_imm: 0,
            }, // v2
            Inst::BinopI {
                op: BinOp::Eq,
                lhs: 1,
                rhs_imm: 0,
            }, // v3
            Inst::Imm(1), // v4
        ];
        let block = |range: core::ops::Range<u32>, t: Terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator: t,
        };
        let mut f = FunctionSsa {
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); 5],
            f32_values: vec![false; 5].into(),
            insts: insts.into(),
            blocks: vec![
                block(0..1, Terminator::Jmp(1)),
                block(
                    1..3,
                    Terminator::Bnz {
                        cond: 2,
                        target: 2,
                        fall_through: 4,
                    },
                ),
                block(3..4, Terminator::Jmp(3)),
                block(4..5, Terminator::Jmp(1)),
                block(5..5, Terminator::Return(None)),
            ]
            .into(),
            ..FunctionSsa::default()
        };
        assert!(run_one(&mut f, &[]), "the state's bounds must decide it");
        assert!(
            matches!(f.insts[3], Inst::Imm(0)),
            "the state is in [1, 2] on the body edge, so `== 0` is 0: {:?}",
            f.insts[3]
        );
    }

    /// A loop-carried value whose rule moves its bound one step per pass
    /// settles: `v = phi(0, (v + 1) & 0xff)` widens to the byte the mask
    /// keeps it in, so it is known non-negative and inside the byte.
    ///
    /// b0: v0 = 0                -> b1
    /// b1: v1 = phi(v0, v3)
    ///     v2 = v1 + 1
    ///     v3 = v2 & 0xff
    ///     v4 = (v1 >= 0)        -> b1
    #[test]
    fn a_widened_loop_value_settles_inside_its_mask() {
        let insts = alloc::vec![
            Inst::Imm(0),
            Inst::Phi {
                incoming: alloc::vec![(0, 0), (1, 3)],
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 1,
                rhs_imm: 1,
            },
            Inst::BinopI {
                op: BinOp::And,
                lhs: 2,
                rhs_imm: 0xff,
            },
            Inst::BinopI {
                op: BinOp::Ge,
                lhs: 1,
                rhs_imm: 0,
            },
        ];
        let block = |range: core::ops::Range<u32>, t: Terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator: t,
        };
        let mut f = FunctionSsa {
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); 5],
            f32_values: vec![false; 5].into(),
            insts: insts.into(),
            blocks: vec![
                block(0..1, Terminator::Jmp(1)),
                block(1..5, Terminator::Jmp(1)),
            ]
            .into(),
            ..FunctionSsa::default()
        };
        assert!(def_ranges(&f, &[])[1] == Range { lo: 0, hi: 0xff });
        assert!(
            run_one(&mut f, &[]),
            "the iteration must settle with bounds"
        );
        assert!(
            matches!(f.insts[4], Inst::Imm(1)),
            "the widened lower endpoint still proves it non-negative: {:?}",
            f.insts[4]
        );
    }

    /// An unbounded counter settles; its extension keeps its own bound.
    /// b0: v0 = 0                                          -> b1
    /// b1: v1 = phi(v0, v3); v2 = sext32(v1); v3 = v2 + 1  -> b1
    #[test]
    fn a_widened_counter_settles_and_its_extension_keeps_its_bound() {
        let insts = alloc::vec![
            Inst::Imm(0),
            Inst::Phi {
                incoming: alloc::vec![(0, 0), (1, 3)],
                kind: LoadKind::I64,
            },
            Inst::Extend {
                value: 1,
                kind: LoadKind::I32,
                nsw: false,
            },
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 2,
                rhs_imm: 1,
            },
        ];
        let block = |range: core::ops::Range<u32>| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator: Terminator::Jmp(1),
        };
        let f = FunctionSsa {
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); 4],
            f32_values: vec![false; 4].into(),
            insts: insts.into(),
            blocks: vec![block(0..1), block(1..4)].into(),
            ..FunctionSsa::default()
        };
        let def = def_ranges(&f, &[]);
        let int = Range {
            lo: i32::MIN as i128,
            hi: i32::MAX as i128,
        };
        assert!(def[2] == int);
        assert!(
            def[1]
                == Range {
                    lo: int.lo,
                    hi: u32::MAX as i128
                }
        );
    }

    /// The digit loop `while (n > 0) { digit = n % 10; ...; n = n / 10; }`:
    /// b0: v0 = param(I32)                                    -> b1
    /// b1: v1 = phi(v0, v4); v2 = sext32(v1); v3 = v2 % 10;
    ///     v4 = v2 / 10                                       -> b1
    /// The remainder lies in (-10, 10), so an `int` extension of it is
    /// the identity, and the quotient of an `int` by 10 is an `int`.
    #[test]
    fn remainder_and_quotient_by_a_constant_bound_the_digit_loop() {
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I32,
            },
            Inst::Phi {
                incoming: alloc::vec![(0, 0), (1, 4)],
                kind: LoadKind::I64,
            },
            Inst::Extend {
                value: 1,
                kind: LoadKind::I32,
                nsw: false,
            },
            Inst::BinopI {
                op: BinOp::Mod,
                lhs: 2,
                rhs_imm: 10,
            },
            Inst::BinopI {
                op: BinOp::Div,
                lhs: 2,
                rhs_imm: 10,
            },
        ];
        let block = |range: core::ops::Range<u32>| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator: Terminator::Jmp(1),
        };
        let f = FunctionSsa {
            n_params: 1,
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); 5],
            f32_values: vec![false; 5].into(),
            insts: insts.into(),
            blocks: vec![block(0..1), block(1..5)].into(),
            ..FunctionSsa::default()
        };
        let def = def_ranges(&f, &[]);
        assert!(def[3] == Range { lo: -9, hi: 9 });
        assert!(def[3].fits(LoadKind::I32) && def[3].fits(LoadKind::I8));
        let tenth = Range {
            lo: i32::MIN as i128 / 10,
            hi: i32::MAX as i128 / 10,
        };
        assert!(def[4] == tenth);
        // The phi is the hull of the parameter and the quotient.
        assert!(def[1].fits(LoadKind::I32));
    }

    /// A signed division by a power of two whose dividend the guard keeps
    /// non-negative becomes the unsigned one, in the guarded arm only and
    /// for that divisor shape only.
    /// b0: v0 = param(I32); v1 = v0 >= 0; bz v1 -> b2
    /// b1: v2 = v0 / 8; v3 = v0 % 8; v4 = v0 / 10; v5 = v0 / -8
    /// b2: v6 = v0 / 8
    #[test]
    fn guarded_division_by_a_power_of_two_becomes_unsigned() {
        let div = |op, rhs_imm| Inst::BinopI {
            op,
            lhs: 0,
            rhs_imm,
        };
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I32,
            },
            Inst::BinopI {
                op: BinOp::Ge,
                lhs: 0,
                rhs_imm: 0,
            },
            div(BinOp::Div, 8),
            div(BinOp::Mod, 8),
            div(BinOp::Div, 10),
            div(BinOp::Div, -8),
            div(BinOp::Div, 8),
        ];
        let block = |range: core::ops::Range<u32>, t: Terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator: t,
        };
        let mut f = FunctionSsa {
            n_params: 1,
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); 7],
            f32_values: vec![false; 7].into(),
            insts: insts.into(),
            blocks: vec![
                block(
                    0..2,
                    Terminator::Bz {
                        cond: 1,
                        target: 2,
                        fall_through: 1,
                    },
                ),
                block(2..6, Terminator::Return(Some(2))),
                block(6..7, Terminator::Return(Some(6))),
            ]
            .into(),
            ..FunctionSsa::default()
        };
        run_one(&mut f, &[]);
        let op = |v: usize| match f.insts[v] {
            Inst::BinopI { op, .. } => op,
            ref other => panic!("{other:?}"),
        };
        assert_eq!(
            [op(2), op(3), op(4), op(5), op(6)],
            [BinOp::Divu, BinOp::Modu, BinOp::Div, BinOp::Div, BinOp::Div]
        );
    }

    /// `quotient` and `remainder` over the operand ranges that decide
    /// their rules, each beside the case it must not cover.
    #[test]
    fn division_bounds_hold_at_the_edges_of_their_rules() {
        let r = |lo: i128, hi: i128| Range { lo, hi };
        let exact = |k: i64| Range::exact(k);
        let (min, max) = (i64::MIN as i128, i64::MAX as i128);
        // Signed quotient: the corners, with either divisor sign.
        assert!(quotient(r(-7, 100), exact(10), false) == r(0, 10));
        assert!(quotient(r(-70, 100), exact(-10), false) == r(-10, 7));
        assert!(quotient(r(10, 20), r(2, 5), false) == r(2, 10));
        assert!(quotient(r(-20, -10), r(-5, -2), false) == r(2, 10));
        // `i64::MIN / -1` leaves the register; next to it, it does not.
        assert!(quotient(r(min, 0), exact(-1), false) == UNIVERSE);
        assert!(quotient(r(min + 1, 0), exact(-1), false) == r(0, max));
        assert!(quotient(r(min, 0), r(-2, -1), false) == UNIVERSE);
        // A divisor range holding zero bounds by the dividend only.
        assert!(quotient(r(-5, 9), r(-3, 3), false) == r(-9, 9));
        assert!(quotient(r(-5, 9), exact(0), false) == r(-9, 9));
        assert!(quotient(UNIVERSE, r(-3, 3), false) == UNIVERSE);
        // Unsigned quotient. A register that can be negative reads as
        // 2^63 and up: only a divisor above 1 brings it back in range.
        assert!(quotient(r(10, 100), r(2, 5), true) == r(2, 50));
        assert!(quotient(r(10, 100), r(-1, 5), true) == r(0, 100));
        assert!(quotient(r(-1, 100), exact(2), true) == r(0, max));
        assert!(quotient(r(-1, 100), exact(1), true) == UNIVERSE);
        assert!(quotient(r(-1, 100), r(-4, 4), true) == UNIVERSE);
        // Signed remainder: the dividend's sign and magnitude, and below
        // the divisor's magnitude when the divisor cannot be zero.
        assert!(remainder(r(-100, 100), exact(10), false) == r(-9, 9));
        assert!(remainder(r(0, 100), exact(-10), false) == r(0, 9));
        assert!(remainder(r(-100, -1), exact(10), false) == r(-9, 0));
        assert!(remainder(r(-3, 4), exact(10), false) == r(-3, 4));
        assert!(remainder(UNIVERSE, exact(i64::MIN), false) == r(-max, max));
        assert!(remainder(r(-100, 100), r(-10, 10), false) == r(-100, 100));
        assert!(remainder(r(-100, 100), exact(0), false) == r(-100, 100));
        assert!(remainder(r(5, 100), r(3, 7), false) == r(0, 6));
        // Unsigned remainder.
        assert!(remainder(r(0, 100), exact(10), true) == r(0, 9));
        assert!(remainder(r(0, 5), exact(10), true) == r(0, 5));
        assert!(remainder(r(-100, 100), exact(10), true) == r(0, 9));
        assert!(remainder(r(0, 100), exact(-10), true) == r(0, 100));
        assert!(remainder(r(0, 100), exact(0), true) == r(0, 100));
        assert!(remainder(r(-1, 100), exact(-10), true) == UNIVERSE);
        assert!(remainder(r(-1, 100), r(0, 10), true) == UNIVERSE);
    }

    /// Each bound against the operation itself, over every pair of a small
    /// operand grid: the evaluator's result lies inside the range computed
    /// from the exact operand ranges and from intervals around them.
    #[test]
    fn division_bounds_contain_every_evaluated_result() {
        use crate::badc_codegen::ir::eval::apply_binop;
        let grid: [i64; 15] = [
            i64::MIN,
            i64::MIN + 1,
            -(1 << 32),
            i32::MIN as i64,
            -11,
            -2,
            -1,
            0,
            1,
            2,
            11,
            i32::MAX as i64,
            1 << 32,
            i64::MAX - 1,
            i64::MAX,
        ];
        let holds = |got: Range, v: i64| got.lo <= v as i128 && v as i128 <= got.hi;
        for op in [BinOp::Div, BinOp::Divu, BinOp::Mod, BinOp::Modu] {
            for (i, &a) in grid.iter().enumerate() {
                for (j, &d) in grid.iter().enumerate() {
                    // A trapping pair has no result to bound.
                    let Ok(v) = apply_binop(op, a, d) else {
                        continue;
                    };
                    let exact = divmod(op, Range::exact(a), Range::exact(d));
                    assert!(holds(exact, v), "{op:?} {a} {d}: {v}");
                    let wide = |k: usize| Range {
                        lo: grid[k.saturating_sub(1)] as i128,
                        hi: grid[(k + 1).min(grid.len() - 1)] as i128,
                    };
                    assert!(holds(divmod(op, wide(i), wide(j)), v), "{op:?} {a} {d}");
                }
            }
        }
    }

    const INT: Range = Range {
        lo: i32::MIN as i128,
        hi: i32::MAX as i128,
    };

    /// A counted loop, the counter read through its renormalization:
    ///
    /// b0: v0 = init; v1 = bound                         -> b1
    /// b1: v2 = phi(b0: v0, b2: v6); v3 = sext32(v2);
    ///     v4 = v3 `cmp` v1                               Bnz v4 -> b2 else b3
    /// b2: v5 = sext32(v2); v6 = v5 + `step`              -> b1
    /// b3: return
    ///
    /// With `raw` the comparison reads `v2` itself and is marked 32-bit,
    /// the shape `drop_redundant_extend` leaves.
    fn counted(init: Inst, bound: Inst, cmp: BinOp, step: Inst, raw: bool) -> FunctionSsa {
        let ext = Inst::Extend {
            value: 2,
            kind: LoadKind::I32,
            nsw: false,
        };
        let insts = vec![
            init,
            bound,
            Inst::Phi {
                incoming: vec![(0, 0), (2, 6)],
                kind: LoadKind::I64,
            },
            ext.clone(),
            Inst::Binop {
                op: cmp,
                lhs: if raw { 2 } else { 3 },
                rhs: 1,
            },
            ext,
            step,
        ];
        let block = |range: core::ops::Range<u32>, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator,
        };
        let mut cmp32 = vec![false; insts.len()];
        cmp32[4] = raw;
        FunctionSsa {
            n_params: 2,
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
            f32_values: vec![false; insts.len()].into(),
            cmp32: cmp32.into(),
            div32: Vec::new().into(),
            insts: insts.into(),
            blocks: vec![
                block(0..2, Terminator::Jmp(1)),
                block(
                    2..5,
                    Terminator::Bnz {
                        cond: 4,
                        target: 2,
                        fall_through: 3,
                    },
                ),
                block(5..7, Terminator::Jmp(1)),
                block(7..7, Terminator::Return(None)),
            ]
            .into(),
            ..FunctionSsa::default()
        }
    }

    fn step_by(k: i64) -> Inst {
        Inst::BinopI {
            op: BinOp::Add,
            lhs: 5,
            rhs_imm: k,
        }
    }

    fn int_param(idx: u32) -> Inst {
        Inst::ParamRef {
            idx,
            kind: LoadKind::I32,
        }
    }

    /// `for (i = 0; i < 1000; i++)`: the bound reaches the increment
    /// through the guard, so the counter settles and its extension in
    /// the body is the identity. The same holds against an `int` bound:
    /// `i < n` leaves room for `i + 1`.
    #[test]
    fn a_guarded_counter_settles_inside_its_bound() {
        for raw in [false, true] {
            let f = counted(Inst::Imm(0), Inst::Imm(1000), BinOp::Lt, step_by(1), raw);
            let r = Ranges::compute(&f, &[]);
            assert!(
                Range { lo: 0, hi: 0x7fff }.contains(r.def(2)),
                "raw={raw}: {:?}",
                (r.def(2).lo, r.def(2).hi)
            );
            assert!(r.at(2, 2).hi == 999 && r.at(2, 2).lo == 0, "raw={raw}");
            assert!(r.at(3, 2).lo >= 1000, "raw={raw}: the exit edge");
            let f = counted(Inst::Imm(0), int_param(0), BinOp::Lt, step_by(1), raw);
            let r = Ranges::compute(&f, &[]);
            assert!(INT.contains(r.def(2)) && r.def(2).lo == 0, "raw={raw}");
            assert!(r.at(2, 2).hi == INT.hi - 1, "raw={raw}");
        }
    }

    /// A decreasing counter under `i >= 0` stays inside `int`.
    #[test]
    fn a_guarded_decreasing_counter_settles() {
        let f = counted(Inst::Imm(999), Inst::Imm(0), BinOp::Ge, step_by(-1), false);
        let r = Ranges::compute(&f, &[]);
        assert!(INT.contains(r.def(2)) && r.def(2).hi == 999);
        assert!(r.at(2, 2).lo == 0 && r.def(6).lo == -1);
    }

    /// Bounds that do not keep `i + step` inside `int`: a disequality,
    /// `i <= n` against an `int` (n can be INT_MAX), a step that is not
    /// a constant, and a guard that bounds the other side (`i > 0` with
    /// an increment). The counter's extension is then not the identity.
    #[test]
    fn a_counter_that_can_leave_int_is_not_bounded() {
        let var_step = Inst::Binop {
            op: BinOp::Add,
            lhs: 5,
            rhs: 1,
        };
        let cases = [
            (Inst::Imm(0), Inst::Imm(1000), BinOp::Ne, step_by(1)),
            (Inst::Imm(0), int_param(0), BinOp::Le, step_by(1)),
            (Inst::Imm(0), int_param(0), BinOp::Lt, var_step),
            (int_param(1), Inst::Imm(0), BinOp::Gt, step_by(1)),
            (int_param(1), Inst::Imm(0), BinOp::Lt, step_by(-1)),
        ];
        for (init, bound, cmp, step) in cases {
            for raw in [false, true] {
                let f = counted(init.clone(), bound.clone(), cmp, step.clone(), raw);
                let r = Ranges::compute(&f, &[]);
                assert!(!r.def(2).fits(LoadKind::I32), "{cmp:?} {step:?} raw={raw}");
                assert!(
                    !r.at(2, 2).fits(LoadKind::I32),
                    "{cmp:?} {step:?} raw={raw}"
                );
            }
        }
    }

    /// A 32-bit comparison of a value whose upper half is unknown bounds
    /// the extension it read, not the value: with the counter entering
    /// from a 64-bit load, `v2` stays unbounded in the body and its
    /// extension there is below the bound.
    #[test]
    fn a_narrow_comparison_bounds_the_extension_it_read() {
        let wide = Inst::Load {
            addr: 1,
            disp: 0,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        };
        let f = counted(wide.clone(), Inst::Imm(1000), BinOp::Lt, step_by(1), true);
        let r = Ranges::compute(&f, &[]);
        assert!(r.at(2, 2).is_universe(), "the value itself");
        assert!(r.def(5).hi == 999 && r.def(5).lo == INT.lo, "its extension");
        assert!(r.def(3) == INT, "the instance ahead of the branch");
        // Read at 64 bits the same comparison bounds the value.
        let mut f = counted(wide, Inst::Imm(1000), BinOp::Lt, step_by(1), true);
        f.cmp32 = Vec::new().into();
        assert!(Ranges::compute(&f, &[]).at(2, 2).hi == 999);
    }

    /// A bound holds in the blocks its edge dominates: not at the join
    /// behind the guarded block, and not for another value.
    ///
    /// b0: v0 = p0; v1 = p1; v2 = v0 < 100   Bnz v2 -> b1 else b2
    /// b1: v3 = v0 + 1; v4 = v1 + 1         -> b2
    /// b2: v5 = v0 + 1                      return
    #[test]
    fn a_bound_ends_with_the_blocks_its_edge_dominates() {
        let add1 = |lhs| Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm: 1,
        };
        let insts = vec![
            int_param(0),
            int_param(1),
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 0,
                rhs_imm: 100,
            },
            add1(0),
            add1(1),
            add1(0),
        ];
        let block = |range: core::ops::Range<u32>, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator,
        };
        let f = FunctionSsa {
            n_params: 2,
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); 6],
            f32_values: vec![false; 6].into(),
            insts: insts.into(),
            blocks: vec![
                block(
                    0..3,
                    Terminator::Bnz {
                        cond: 2,
                        target: 1,
                        fall_through: 2,
                    },
                ),
                block(3..5, Terminator::Jmp(2)),
                block(5..6, Terminator::Return(None)),
            ]
            .into(),
            ..FunctionSsa::default()
        };
        let r = Ranges::compute(&f, &[]);
        assert!(r.def(3).hi == 100, "under the guard");
        assert!(r.def(4).hi == INT.hi + 1, "the guard is on the other value");
        // `v5` has the expression of `v3` and is read outside the guard:
        // the two share no range.
        assert!(r.def(5).hi == INT.hi + 1, "behind the join");
        assert!(r.at(2, 0) == INT && r.at(1, 0).hi == 99);
    }

    /// Two back edges, both from blocks under the loop guard. With the
    /// second increment a constant the counter settles; with a parameter
    /// it can leave `int`.
    ///
    /// b0: v0 = 0; v1 = p0; v2 = p1                        -> b1
    /// b1: v3 = phi(b0: v0, b2: v6, b3: v7); v4 = sext32(v3)
    ///     v5 = v4 < 1000                                  Bnz v5 -> b2 else b4
    /// b2: v6 = v4 + 1                                     Bnz v1 -> b1 else b3
    /// b3: v7 = v4 + step                                  -> b1
    #[test]
    fn a_second_back_edge_is_read_under_its_own_bounds() {
        let build = |step: Inst| {
            let insts = vec![
                Inst::Imm(0),
                int_param(0),
                int_param(1),
                Inst::Phi {
                    incoming: vec![(0, 0), (2, 6), (3, 7)],
                    kind: LoadKind::I64,
                },
                Inst::Extend {
                    value: 3,
                    kind: LoadKind::I32,
                    nsw: false,
                },
                Inst::BinopI {
                    op: BinOp::Lt,
                    lhs: 4,
                    rhs_imm: 1000,
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 4,
                    rhs_imm: 1,
                },
                step,
            ];
            let block = |range: core::ops::Range<u32>, terminator| Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: range,
                terminator,
            };
            let branch = |cond, target, fall_through| Terminator::Bnz {
                cond,
                target,
                fall_through,
            };
            FunctionSsa {
                n_params: 2,
                inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); 8],
                f32_values: vec![false; 8].into(),
                insts: insts.into(),
                blocks: vec![
                    block(0..3, Terminator::Jmp(1)),
                    block(3..6, branch(5, 2, 4)),
                    block(6..7, branch(1, 1, 3)),
                    block(7..8, Terminator::Jmp(1)),
                    block(8..8, Terminator::Return(None)),
                ]
                .into(),
                ..FunctionSsa::default()
            }
        };
        let f = build(Inst::BinopI {
            op: BinOp::Add,
            lhs: 4,
            rhs_imm: 2,
        });
        let r = Ranges::compute(&f, &[]);
        assert!(r.def(3).lo == 0 && r.def(3).fits(LoadKind::I32));
        assert!(r.def(7).hi == 1001);
        let f = build(Inst::Binop {
            op: BinOp::Add,
            lhs: 4,
            rhs: 2,
        });
        assert!(!Ranges::compute(&f, &[]).def(3).fits(LoadKind::I32));
    }

    /// The bounds a definition carries must not depend on the order the
    /// iteration reached it: a phi whose incoming values are all
    /// unbounded stays unbounded, and its consumers decide nothing.
    #[test]
    fn phi_of_unbounded_values_decides_nothing() {
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64,
                },
                Inst::Phi {
                    incoming: alloc::vec![(0, 0), (0, 1)],
                    kind: LoadKind::I64,
                },
                Inst::BinopI {
                    op: BinOp::Ge,
                    lhs: 2,
                    rhs_imm: 0,
                },
            ],
            2,
        );
        assert!(!run_one(&mut f, &[]));
    }

    /// Operands sign-extended from one bit combine into a value
    /// sign-extended from it.
    #[test]
    fn bitwise_of_signed_ranges_stays_sign_extended() {
        let r = |lo: i128, hi: i128| Range { lo, hi };
        assert_eq!(bitwise(r(-128, 5), r(-3, 100), false), r(-128, 127));
        assert_eq!(bitwise(r(-1, 0), r(0, 1), true), r(-2, 1));
        assert!(bitwise(r(i64::MIN as i128, 0), r(0, 1), false).is_universe());
    }

    /// Bitwise and shift bounds. Each is checked through a comparison
    /// the bounds settle and one they must leave open.
    #[test]
    fn bitwise_and_shift_bounds() {
        let decides = |inst: Inst, cmp: BinOp, k: i64| {
            let mut f = fresh(
                alloc::vec![
                    Inst::ParamRef {
                        idx: 0,
                        kind: LoadKind::U8,
                    },
                    inst,
                    Inst::BinopI {
                        op: cmp,
                        lhs: 1,
                        rhs_imm: k,
                    },
                ],
                1,
            );
            run_one(&mut f, &[]).then(|| match f.insts[2] {
                Inst::Imm(v) => v,
                _ => -1,
            })
        };
        // A U8 parameter is in [0, 255]; xor by 3 stays under the next
        // mask up, and or by 3 is at least 3.
        let xor = |k| Inst::BinopI {
            op: BinOp::Xor,
            lhs: 0,
            rhs_imm: k,
        };
        assert_eq!(decides(xor(3), BinOp::Le, 255), Some(1));
        assert_eq!(decides(xor(3), BinOp::Le, 100), None);
        assert_eq!(
            decides(
                Inst::BinopI {
                    op: BinOp::Or,
                    lhs: 0,
                    rhs_imm: 3,
                },
                BinOp::Ge,
                3
            ),
            Some(1)
        );
        // A mask clearing bits keeps a non-negative value at most itself,
        // whatever the mask's sign bit.
        let and = |k| Inst::BinopI {
            op: BinOp::And,
            lhs: 0,
            rhs_imm: k,
        };
        assert_eq!(decides(and(!0xf0), BinOp::Le, 255), Some(1));
        assert_eq!(decides(and(!0xf0), BinOp::Ge, 0), Some(1));
        assert_eq!(decides(and(!0xf0), BinOp::Le, 100), None);
        // Shifts move both endpoints; a shift left out of the register
        // is not modeled and settles nothing.
        let shl = |k| Inst::BinopI {
            op: BinOp::Shl,
            lhs: 0,
            rhs_imm: k,
        };
        assert_eq!(decides(shl(4), BinOp::Le, 255 * 16), Some(1));
        assert_eq!(decides(shl(62), BinOp::Ge, 0), None);
        assert_eq!(
            decides(
                Inst::BinopI {
                    op: BinOp::Shru,
                    lhs: 0,
                    rhs_imm: 4,
                },
                BinOp::Le,
                15
            ),
            Some(1)
        );
        // A remainder by a constant is bounded by it, with the dividend's
        // sign; an I8 parameter reaches below zero, so the signed form
        // does not prove the result non-negative.
        assert_eq!(
            decides(
                Inst::BinopI {
                    op: BinOp::Mod,
                    lhs: 0,
                    rhs_imm: 10,
                },
                BinOp::Le,
                9
            ),
            Some(1)
        );
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I8,
                },
                Inst::BinopI {
                    op: BinOp::Mod,
                    lhs: 0,
                    rhs_imm: 10,
                },
                Inst::BinopI {
                    op: BinOp::Ge,
                    lhs: 1,
                    rhs_imm: 0,
                },
            ],
            1,
        );
        assert!(!run_one(&mut f, &[]), "a negative dividend is not excluded");
        // An unsigned remainder reads a negative immediate as a divisor
        // above 2^63, which `|k|` does not describe: `x %u 2^63` on a
        // dividend up to 2^63 - 1 is the dividend itself, above the
        // `|k| - 1` the signed reading would give.
        let mut f = fresh(
            alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::BinopI {
                    op: BinOp::Ge,
                    lhs: 0,
                    rhs_imm: 0,
                },
                Inst::BinopI {
                    op: BinOp::Modu,
                    lhs: 0,
                    rhs_imm: i64::MIN,
                },
                Inst::BinopI {
                    op: BinOp::Le,
                    lhs: 2,
                    rhs_imm: i64::MAX - 1,
                },
            ],
            1,
        );
        run_one(&mut f, &[]);
        assert!(
            matches!(f.insts[3], Inst::BinopI { .. }),
            "a divisor above 2^63 bounds nothing: {:?}",
            f.insts[3]
        );
    }

    /// A comparison of two values decides another of the same two exactly if
    /// that one has a single answer for all values that take the branch.
    #[test]
    fn a_comparison_of_two_values_decides_the_others_of_the_two() {
        use BinOp::*;
        const OPS: [BinOp; 10] = [Eq, Ne, Lt, Le, Gt, Ge, Ult, Ule, Ugt, Uge];
        // Signed and unsigned order agree, disagree, and are of equal values.
        const VALUES: [(i64, i64); 5] = [(1, 2), (2, 1), (-1, 1), (1, -1), (3, 3)];
        let param = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        };
        let tested = |op, lhs, rhs| Inst::Binop { op, lhs, rhs };
        let block = |inst_range, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range,
            terminator,
        };
        // How the branch reads the first comparison: itself, masked, or inverted.
        for (first, second, is_swapped, form) in OPS.iter().flat_map(|&a| {
            (OPS.iter()).flat_map(move |&b| (0..6).map(move |k| (a, b, k & 1 == 1, k / 2)))
        }) {
            let (l, r) = if is_swapped { (1, 0) } else { (0, 1) };
            let made = match form {
                2 => Inst::BinopI {
                    op: Eq,
                    lhs: 2,
                    rhs_imm: 0,
                },
                _ => Inst::BinopI {
                    op: And,
                    lhs: 2,
                    rhs_imm: 255,
                },
            };
            let cond = if form == 0 { 2 } else { 3 };
            let insts = vec![param(0), param(1), tested(first, 0, 1), made];
            let insts = [insts, vec![tested(second, l, r); 2]].concat();
            let mut f = fresh(insts, 2);
            f.blocks = vec![
                block(
                    0..4,
                    Terminator::Bnz {
                        cond,
                        target: 1,
                        fall_through: 2,
                    },
                ),
                block(4..5, Terminator::Return(Some(4))),
                block(5..6, Terminator::Return(Some(5))),
            ]
            .into();
            run_one(&mut f, &[]);
            let holds =
                |op, (a, b): (i64, i64)| super::super::narrow::fold_at_width(op, a, b, false);
            for (v, is_taken) in [(4, true), (5, false)] {
                let mut answers: Vec<Option<i64>> = (VALUES.iter())
                    .filter(|&&at| (holds(first, at) == Some(1)) == (is_taken != (form == 2)))
                    .map(|&(a, b)| holds(second, if is_swapped { (b, a) } else { (a, b) }))
                    .collect();
                answers.dedup();
                let decided = match f.insts[v] {
                    Inst::Imm(k) => Some(k),
                    _ => None,
                };
                let wanted = if let [one] = answers[..] { one } else { None };
                assert_eq!(
                    decided, wanted,
                    "{first:?} {second:?} {is_swapped} {form} {v}"
                );
            }
        }
    }

    /// Two tests of one pair leave less than either, and one of another width
    /// says nothing.
    #[test]
    fn tests_of_one_pair_add_up() {
        let build = |ops: [BinOp; 3], is_narrow: bool| {
            let param = |idx| Inst::ParamRef {
                idx,
                kind: LoadKind::I64,
            };
            let compared = ops.map(|op| Inst::Binop { op, lhs: 0, rhs: 1 });
            let mut f = fresh([vec![param(0), param(1)], compared.to_vec()].concat(), 2);
            let block = |inst_range, terminator| Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range,
                terminator,
            };
            let on = |cond, target| Terminator::Bnz {
                cond,
                target,
                fall_through: 3,
            };
            f.blocks = vec![
                block(0..3, on(2, 1)),
                block(3..4, on(3, 2)),
                block(4..5, Terminator::Return(Some(4))),
                block(5..5, Terminator::Return(None)),
            ]
            .into();
            if is_narrow {
                f.cmp32 = vec![false, false, false, false, true].into();
            }
            run_one(&mut f, &[]);
            matches!(f.insts[4], Inst::Imm(1))
        };
        assert!(build([BinOp::Ule, BinOp::Ne, BinOp::Ult], false));
        assert!(build([BinOp::Le, BinOp::Ge, BinOp::Eq], false));
        assert!(!build([BinOp::Ule, BinOp::Ne, BinOp::Lt], false));
        assert!(!build([BinOp::Ule, BinOp::Ne, BinOp::Ult], true));
    }

    /// A branch on a masked or offset expression bounds the value it was
    /// built from, and only where the rewriting preserves the
    /// comparison: a mask that can clear a bit the operand holds, and an
    /// ordering through a non-monotone step, do not peel.
    #[test]
    fn branch_facts_reach_through_invertible_steps() {
        // b0: x = param & 0xff; y = x ^ 2; c = (y != 0); Bnz c -> b1
        // b1: eq = (x == 2)   -- decided false by the dominating branch
        let build = |mask: i64, cmp: BinOp| {
            let insts = alloc::vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::U8,
                },
                Inst::BinopI {
                    op: BinOp::And,
                    lhs: 0,
                    rhs_imm: mask,
                },
                Inst::BinopI {
                    op: BinOp::Xor,
                    lhs: 1,
                    rhs_imm: 2,
                },
                Inst::BinopI {
                    op: BinOp::Ne,
                    lhs: 2,
                    rhs_imm: 0,
                },
                Inst::BinopI {
                    op: cmp,
                    lhs: 1,
                    rhs_imm: 2,
                },
            ];
            let block = |range: core::ops::Range<u32>, t: Terminator| Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: range,
                terminator: t,
            };
            FunctionSsa {
                n_params: 1,
                inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); 5],
                f32_values: vec![false; 5].into(),
                insts: insts.into(),
                blocks: vec![
                    block(
                        0..4,
                        Terminator::Bnz {
                            cond: 3,
                            target: 1,
                            fall_through: 2,
                        },
                    ),
                    block(4..5, Terminator::Return(Some(4))),
                    block(4..4, Terminator::Return(None)),
                ]
                .into(),
                ..FunctionSsa::default()
            }
        };
        let mut f = build(0xff, BinOp::Eq);
        assert!(run_one(&mut f, &[]));
        assert!(
            matches!(f.insts[4], Inst::Imm(0)),
            "(x ^ 2) != 0 is x != 2: {:?}",
            f.insts[4]
        );
        // The same chain compared for order: the exclusive-or does not
        // preserve it, so nothing peels through and x <= 2 stays open.
        let mut f = build(0xff, BinOp::Le);
        run_one(&mut f, &[]);
        assert!(
            matches!(f.insts[4], Inst::BinopI { .. }),
            "an ordering must not peel through a non-monotone step"
        );
    }

    /// A mask peels only where it clears no bit its operand can hold.
    /// The operand here is unbounded, so `x & 0xff` is not `x`: the
    /// masked value being zero says nothing about `x`.
    ///
    /// b0: y = x & 0xff; Bnz y -> b1 else b2
    /// b2: eq = (x == 0)   -- must stay a runtime test
    #[test]
    fn a_mask_that_is_not_the_identity_does_not_peel() {
        let insts = alloc::vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::And,
                lhs: 0,
                rhs_imm: 0xff,
            },
            Inst::BinopI {
                op: BinOp::Eq,
                lhs: 0,
                rhs_imm: 0,
            },
        ];
        let block = |range: core::ops::Range<u32>, t: Terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator: t,
        };
        let mut f = FunctionSsa {
            n_params: 1,
            inst_src: vec![crate::badc_codegen::ir::InstSrc::default(); 3],
            f32_values: vec![false; 3].into(),
            insts: insts.into(),
            blocks: vec![
                block(
                    0..2,
                    Terminator::Bnz {
                        cond: 1,
                        target: 1,
                        fall_through: 2,
                    },
                ),
                block(2..2, Terminator::Return(None)),
                block(2..3, Terminator::Return(Some(2))),
            ]
            .into(),
            ..FunctionSsa::default()
        };
        run_one(&mut f, &[]);
        assert!(
            matches!(f.insts[2], Inst::BinopI { .. }),
            "x & 0xff == 0 does not decide x == 0: {:?}",
            f.insts[2]
        );
    }

    /// A wipe visits the load facts holding a bound, not the map: over N
    /// bounded loads each followed by a write the visits stay linear, and
    /// a rewind past a wipe makes the restored bounds wipeable again.
    #[test]
    fn a_wipe_visits_only_the_bounded_load_facts() {
        const N: u32 = 4096;
        let bound = Range { lo: 0, hi: 255 };
        let load = |i: u32| -> Key { (5, i, 0, 0) };
        let mut facts: Facts<Range> = Facts::default();
        for i in 0..N {
            facts.set(opaque_key(i), bound);
            facts.set(load(i), bound);
            facts.wipe_loads();
            assert!(facts.get(load(i)).is_universe());
            assert!(
                facts.get(opaque_key(i)) == bound,
                "only load facts are wiped"
            );
        }
        assert!(
            facts.wipe_visits <= 2 * N as usize,
            "{} visits for {N} loads",
            facts.wipe_visits
        );

        let mark = facts.mark();
        facts.set(load(0), bound);
        let inner = facts.mark();
        facts.wipe_loads();
        facts.rewind(inner);
        assert!(facts.get(load(0)) == bound, "the rewind restores the bound");
        facts.wipe_loads();
        assert!(
            facts.get(load(0)).is_universe(),
            "and the bound is wiped again"
        );
        facts.rewind(mark);
    }

    /// Contradictory guards leave a divisor with an empty range, whose
    /// upper bound can be zero while the lower one is positive.
    #[test]
    fn a_division_under_contradictory_guards_bounds_nothing() {
        let empty = Range { lo: 6, hi: 0 };
        let a = Range { lo: 0, hi: 100 };
        for op in [BinOp::Div, BinOp::Divu, BinOp::Mod, BinOp::Modu] {
            assert!(divmod(op, a, empty).is_universe(), "{op:?}");
            assert!(divmod(op, empty, Range::exact(3)).is_universe(), "{op:?}");
        }
    }

    /// A conditional back edge into the entry block bounds nothing there:
    /// the entry is also entered at the function's start.
    ///
    /// b0: v0 = param; v1 = v0 < 5          Bnz v1 -> b1 else b2
    /// b1: v2 = 1                           return v2
    /// b2:                                  Bz v1 -> b0 else b3
    /// b3: return
    #[test]
    fn a_back_edge_into_the_entry_bounds_nothing_there() {
        let insts = vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 0,
                rhs_imm: 5,
            },
            Inst::Imm(1),
        ];
        let block = |range: core::ops::Range<u32>, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator,
        };
        let mut f = fresh(insts, 1);
        f.blocks = vec![
            block(
                0..2,
                Terminator::Bnz {
                    cond: 1,
                    target: 1,
                    fall_through: 2,
                },
            ),
            block(2..3, Terminator::Return(Some(2))),
            block(
                3..3,
                Terminator::Bz {
                    cond: 1,
                    target: 0,
                    fall_through: 3,
                },
            ),
            block(3..3, Terminator::Return(None)),
        ]
        .into();
        assert!(Ranges::compute(&f, &[]).at(0, 0).is_universe());
        // b2 is entered with `v1 == 0`, so its branch folds; b0's stays.
        run_one(&mut f, &[]);
        assert!(matches!(f.insts[1], Inst::BinopI { op: BinOp::Lt, .. }));
        assert!(matches!(f.blocks[0].terminator, Terminator::Bnz { .. }));
        assert!(matches!(f.blocks[2].terminator, Terminator::Jmp(0)));
    }
    /// Two instances of one expression, the first on the tape inside the
    /// arm its guard pins to 3. The guard holds there only: the other
    /// instance, read on the `>= 2` edge above that arm, is 2 or 3.
    ///
    /// b0: v0 = param                        Jmp b1
    /// b3: v1 = sext32(v0)                   return v1   (entered when v2 == 3)
    /// b1: v2 = sext32(v0); v3 = v2 < 2      Bnz v3 -> b2 else b4
    /// b4: v4 = v2 < 3                       Bnz v4 -> b2 else b5
    /// b5: v5 = v2 == 3                      Bnz v5 -> b3 else b2
    /// b2: return
    #[test]
    fn a_guard_on_one_instance_bounds_no_other() {
        let sext = Inst::Extend {
            value: 0,
            kind: LoadKind::I32,
            nsw: false,
        };
        let insts = vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            sext.clone(),
            sext,
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 2,
                rhs_imm: 2,
            },
            Inst::BinopI {
                op: BinOp::Lt,
                lhs: 2,
                rhs_imm: 3,
            },
            Inst::BinopI {
                op: BinOp::Eq,
                lhs: 2,
                rhs_imm: 3,
            },
        ];
        let block = |range: core::ops::Range<u32>, terminator| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator,
        };
        let branch = |cond, target, fall_through| Terminator::Bnz {
            cond,
            target,
            fall_through,
        };
        let mut f = fresh(insts, 1);
        f.blocks = vec![
            block(0..1, Terminator::Jmp(1)),
            block(2..4, branch(3, 2, 4)),
            block(6..6, Terminator::Return(None)),
            block(1..2, Terminator::Return(Some(1))),
            block(4..5, branch(4, 2, 5)),
            block(5..6, branch(5, 3, 2)),
        ]
        .into();
        run_one(&mut f, &[]);
        assert!(
            matches!(f.insts[4], Inst::BinopI { op: BinOp::Lt, .. }),
            "v2 < 3 decided on the >= 2 edge: {:?}",
            f.insts[4]
        );
    }

    /// A split remainder is bounded by its divisor but over a signed 32-bit
    /// quotient, whose register is zero-extended.
    /// v0 = param(I32); v1 = param; v2 = v1 & 15; v3 = v0 & 0xffff;
    /// v4 = v2 + 1; v5 = n op v4; v6 = v5 * v4; v7 = n - v6, over a dividend n
    #[test]
    fn a_split_remainder_is_bounded_by_its_divisor() {
        let bound = |op, n: ValueId, div32: bool| {
            let mut f = fresh(
                vec![
                    Inst::ParamRef {
                        idx: 0,
                        kind: LoadKind::I32,
                    },
                    Inst::ParamRef {
                        idx: 1,
                        kind: LoadKind::I64,
                    },
                    Inst::BinopI {
                        op: BinOp::And,
                        lhs: 1,
                        rhs_imm: 15,
                    },
                    Inst::BinopI {
                        op: BinOp::And,
                        lhs: 0,
                        rhs_imm: 0xffff,
                    },
                    Inst::BinopI {
                        op: BinOp::Add,
                        lhs: 2,
                        rhs_imm: 1,
                    },
                    Inst::Binop { op, lhs: n, rhs: 4 },
                    Inst::Binop {
                        op: BinOp::Mul,
                        lhs: 5,
                        rhs: 4,
                    },
                    Inst::Binop {
                        op: BinOp::Sub,
                        lhs: n,
                        rhs: 6,
                    },
                ],
                2,
            );
            f.div32 = vec![false; f.insts.len()].into();
            f.div32[5] = div32;
            def_ranges(&f, &[])[7]
        };
        assert!(bound(BinOp::Div, 0, false) == Range { lo: -15, hi: 15 });
        assert!(bound(BinOp::Divu, 3, false) == Range { lo: 0, hi: 15 });
        assert!(bound(BinOp::Divu, 3, true) == Range { lo: 0, hi: 15 });
        assert!(!bound(BinOp::Div, 0, true).fits(LoadKind::I32));
        assert!(!bound(BinOp::Divu, 1, true).fits(LoadKind::U32));
    }

    /// A divisor that grows around a loop revisits the split remainder.
    /// b0: v0 = param; v1 = 1
    /// b1: v2 = phi(v1, v3); v3 = v2 + 1; v4 = v0 / v2; v5 = v4 * v2;
    ///     v6 = v0 - v5                                         -> b1
    #[test]
    fn a_split_remainder_follows_a_growing_divisor() {
        let insts = vec![
            Inst::ParamRef {
                idx: 0,
                kind: LoadKind::I64,
            },
            Inst::Imm(1),
            Inst::Phi {
                incoming: vec![(0, 1), (1, 3)],
                kind: LoadKind::I64,
            },
            Inst::BinopI {
                op: BinOp::Add,
                lhs: 2,
                rhs_imm: 1,
            },
            Inst::Binop {
                op: BinOp::Div,
                lhs: 0,
                rhs: 2,
            },
            Inst::Binop {
                op: BinOp::Mul,
                lhs: 4,
                rhs: 2,
            },
            Inst::Binop {
                op: BinOp::Sub,
                lhs: 0,
                rhs: 5,
            },
        ];
        let block = |range: core::ops::Range<u32>| Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator: Terminator::Jmp(1),
        };
        let mut f = fresh(insts, 1);
        f.blocks = vec![block(0..2), block(2..7)].into();
        // 11 % 6 and -11 % 6.
        let r = def_ranges(&f, &[])[6];
        assert!(r.contains(Range { lo: -5, hi: 5 }), "{r:?}");
    }

    /// A marked quotient fits `int` over operands that do. In the 32-bit form
    /// a negative one is zero-extended, so its register holds no such value.
    #[test]
    fn a_narrow_quotient_is_not_assumed_to_be_extended() {
        let int = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I32,
        };
        let quotient = Inst::Binop {
            op: BinOp::Div,
            lhs: 0,
            rhs: 1,
        };
        let mut f = fresh(vec![int(0), int(1), quotient], 2);
        let assumed = [None, None, Some(LoadKind::I32)];
        let fits = |f: &FunctionSsa| {
            let ranges = Ranges::compute_assuming(f, &[], &assumed);
            ranges.def(2).fits(LoadKind::I32)
        };
        assert!(fits(&f));
        f.div32 = vec![false, false, true].into();
        assert!(!fits(&f));
    }

    /// A 32-bit division of operands whose registers lie above 2^32 bounds
    /// the quotient by its width alone.
    /// v1 = v0 >> 31 in [0, 2^33); v4 = (v2 & 7) + 2^32; v5 = v1 /u v4
    #[test]
    fn a_narrow_division_reads_its_operands_low_words() {
        let mut f = fresh(
            vec![
                Inst::ParamRef {
                    idx: 0,
                    kind: LoadKind::I64,
                },
                Inst::BinopI {
                    op: BinOp::Shru,
                    lhs: 0,
                    rhs_imm: 31,
                },
                Inst::ParamRef {
                    idx: 1,
                    kind: LoadKind::I64,
                },
                Inst::BinopI {
                    op: BinOp::And,
                    lhs: 2,
                    rhs_imm: 7,
                },
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: 3,
                    rhs_imm: 1 << 32,
                },
                Inst::Binop {
                    op: BinOp::Divu,
                    lhs: 1,
                    rhs: 4,
                },
            ],
            2,
        );
        f.div32 = vec![false, false, false, false, false, true].into();
        // 0xffffffff / 1 for v0 = 0xffffffff << 31, v2 = 1.
        let q = def_ranges(&f, &[])[5];
        assert!(
            q.contains(Range {
                lo: 0,
                hi: 0xffff_ffff
            }),
            "{q:?}"
        );
    }
}
