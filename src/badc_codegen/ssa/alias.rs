//! Memory disambiguation: whether two accesses can touch a common byte.
//!
//! An address is an affine form `c + sum(k * x)` modulo 2^64 over terms: a
//! file-scope object's base, a frame slot's base, or a value the form does
//! not see through. A data image offset is relative to its object only:
//! the object writers keep an object whole but move objects apart.
//! Accesses of `wa` and `wb` bytes meet iff the difference of their forms
//! lies in `[1 - wa, wb - 1]` modulo 2^64; shared terms cancel, and what
//! remains is `c` modulo the coefficients' gcd. Unbounded terms keep only
//! the residue modulo the gcd's power-of-two part. With every term bounded
//! where its access executes ([`value_range`]: an induction variable by its
//! type under C17 6.5p5 and by the loop test that guards the access), the
//! exact residue is checked against each wrap of the window. A value both
//! forms name must hold one value at both accesses, which the caller
//! ensures. An instruction's effect on memory is unknown unless listed.

use crate::badc_codegen::ir::{
    BinOp, BlockId, FunctionSsa, IndexExt, Inst, LoadKind, NO_VALUE, Terminator, ValueId,
};
use crate::badc_codegen::passes::value_range::{self, Ranges};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

/// Terms a form keeps, past which an address is one opaque term, and
/// definitions it looks through.
const MAX_TERMS: usize = 4;
const MAX_DEPTH: u32 = 8;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Term {
    /// The base of the file-scope object whose data image offset this is.
    Object(i64),
    /// A data image offset in no object [`data_objects`] lists.
    DataAt(i64),
    /// The address of frame slot `off`.
    Slot(i64),
    /// A value the form does not see through.
    Value(ValueId),
    /// The low word of a value, sign-extended (`true`) or zero-extended,
    /// as an AArch64 indexed access reads its index.
    Ext(ValueId, bool),
}

/// The bytes of the object that each call passes the address of for `v`, a
/// parameter of `func`.
fn param_object(func: &FunctionSsa, v: ValueId) -> Option<i64> {
    let Some(&Inst::ParamRef { idx, .. }) = func.insts.get(v as usize) else {
        return None;
    };
    let size = *func.param_objects.get(idx as usize)?;
    i64::try_from(size).ok().filter(|&size| size > 0)
}

/// `c + sum(k * x)` modulo 2^64; terms sorted, coefficients non-zero.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Form {
    c: i64,
    terms: Vec<(Term, i64)>,
}

impl Form {
    fn constant(c: i64) -> Self {
        Form {
            c,
            terms: Vec::new(),
        }
    }

    fn term(t: Term) -> Self {
        Form {
            c: 0,
            terms: alloc::vec![(t, 1)],
        }
    }

    fn offset(mut self, k: i64) -> Self {
        self.c = self.c.wrapping_add(k);
        self
    }

    fn scale(mut self, k: i64) -> Self {
        self.c = self.c.wrapping_mul(k);
        for t in &mut self.terms {
            t.1 = t.1.wrapping_mul(k);
        }
        self.terms.retain(|t| t.1 != 0);
        self
    }

    fn plus(&self, other: &Form) -> Form {
        let mut terms = self.terms.clone();
        for &(t, k) in &other.terms {
            match terms.binary_search_by(|e| e.0.cmp(&t)) {
                Ok(i) => terms[i].1 = terms[i].1.wrapping_add(k),
                Err(i) => terms.insert(i, (t, k)),
            }
        }
        terms.retain(|t| t.1 != 0);
        Form {
            c: self.c.wrapping_add(other.c),
            terms,
        }
    }
}

/// The bytes one access covers, and the block it executes in, where the
/// bounds on its terms are read.
#[derive(Clone, Debug)]
pub(crate) struct Access {
    form: Form,
    width: u64,
    block: BlockId,
    base_addr: Option<ValueId>,
    is_write: bool,
}

impl Access {
    pub(crate) fn in_frame(&self, func: &FunctionSsa) -> Option<bool> {
        frame_or_data(func, &self.form)
    }

    /// The terms of the address, without its constant. Two accesses of
    /// equal terms are apart or not by their constants and widths alone.
    pub(crate) fn terms(&self) -> &[(Term, i64)] {
        &self.form.terms
    }

    /// The constant of the address.
    pub(crate) fn constant(&self) -> i64 {
        self.form.c
    }

    pub(crate) fn width(&self) -> u64 {
        self.width
    }
}

impl Access {
    /// The same bytes read from `block`, a dominator its terms are
    /// defined above.
    pub(crate) fn at(mut self, block: BlockId) -> Self {
        self.block = block;
        self
    }
}

pub(crate) enum Effect {
    None,
    Write(Access),
    Call(ValueId, BlockId),
    Unknown,
}

const MAX_PARAM_RANGES: usize = 16;
const MAX_SUMMARY_OBJECTS: usize = 16;
const MAX_ROOTS: usize = 8;

/// Byte offsets a callee may write relative to one pointer parameter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum ParamWrite {
    #[default]
    None,
    /// Sorted, merged non-empty `[lo, hi)` byte intervals relative to the
    /// parameter's pointer value.
    Ranges(Vec<(i64, i64)>),
    Any,
}

impl ParamWrite {
    fn add_range(&mut self, lo: i64, hi: i64) -> bool {
        if lo >= hi {
            return false;
        }
        match self {
            ParamWrite::Any => false,
            ParamWrite::None => {
                *self = ParamWrite::Ranges(alloc::vec![(lo, hi)]);
                true
            }
            ParamWrite::Ranges(rs) => {
                let before = rs.clone();
                rs.push((lo, hi));
                rs.sort_unstable();
                let mut merged: Vec<(i64, i64)> = Vec::with_capacity(rs.len());
                for (a, b) in rs.drain(..) {
                    if let Some(last) = merged.last_mut()
                        && a <= last.1
                    {
                        last.1 = last.1.max(b);
                    } else {
                        merged.push((a, b));
                    }
                }
                if merged.len() > MAX_PARAM_RANGES {
                    *self = ParamWrite::Any;
                    true
                } else {
                    let changed = merged != before;
                    *rs = merged;
                    changed
                }
            }
        }
    }

    fn set_any(&mut self) -> bool {
        if matches!(self, ParamWrite::Any) {
            false
        } else {
            *self = ParamWrite::Any;
            true
        }
    }
}

/// Bottom-up memory write summary for one callee.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct WriteSummary {
    pub(crate) any_mem: bool,
    pub(crate) param_writes: Vec<ParamWrite>,
    pub(crate) objects: Vec<i64>,
    pub(crate) extern_globals: bool,
}

impl WriteSummary {
    fn is_read_only(&self) -> bool {
        !self.any_mem
            && !self.extern_globals
            && self.objects.is_empty()
            && self
                .param_writes
                .iter()
                .all(|p| matches!(p, ParamWrite::None))
    }

    fn mark_any(&mut self) -> bool {
        if self.any_mem {
            false
        } else {
            self.any_mem = true;
            true
        }
    }

    fn add_object(&mut self, start: i64) -> bool {
        if self.any_mem {
            return false;
        }
        match self.objects.binary_search(&start) {
            Ok(_) => false,
            Err(pos) => {
                if self.objects.len() >= MAX_SUMMARY_OBJECTS {
                    self.any_mem = true;
                } else {
                    self.objects.insert(pos, start);
                }
                true
            }
        }
    }

    fn param_slot(&mut self, idx: usize) -> Option<&mut ParamWrite> {
        if idx >= 64 {
            return None;
        }
        if self.param_writes.len() <= idx {
            self.param_writes.resize(idx + 1, ParamWrite::None);
        }
        Some(&mut self.param_writes[idx])
    }

    fn add_param_range(&mut self, idx: usize, lo: i64, hi: i64) -> bool {
        if self.any_mem {
            return false;
        }
        match self.param_slot(idx) {
            Some(slot) => slot.add_range(lo, hi),
            None => self.mark_any(),
        }
    }

    fn set_param_any(&mut self, idx: usize) -> bool {
        if self.any_mem {
            return false;
        }
        match self.param_slot(idx) {
            Some(slot) => slot.set_any(),
            None => self.mark_any(),
        }
    }
}

/// Unit-wide per-callee write summaries resolved across direct calls and
/// known C17 library calls.
#[derive(Clone, Debug, Default)]
pub(crate) struct CallSummaries {
    by_entry: BTreeMap<usize, WriteSummary>,
    entry_of: BTreeMap<u32, usize>,
    ext: BTreeMap<i64, WriteSummary>,
    /// External bindings (`memcpy`/`memmove`/`memset`) whose arg 0 write
    /// covers `[0, arg2)` when arg 2 is a positive constant.
    ext_sized_arg0: BTreeSet<i64>,
}

/// How far an address is from a value that it is formed from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Distance {
    Bytes(i64),
    /// Not one number of bytes.
    Any,
}

impl Distance {
    fn plus(self, k: Option<i64>) -> Self {
        match (self, k) {
            (Distance::Bytes(d), Some(k)) => {
                d.checked_add(k).map_or(Distance::Any, Distance::Bytes)
            }
            _ => Distance::Any,
        }
    }

    fn or(self, other: Self) -> Self {
        if self == other { self } else { Distance::Any }
    }
}

/// The phis that lead to an address, each with its distance on all the ways met
/// so far: where a loop steps the address, on that of the next iteration as
/// well. A distance only goes from one number of bytes to any, so that a phi is
/// followed at most twice. Each cycle of values goes through a phi, and other
/// values are followed on each way to them.
#[derive(Default)]
struct FollowedPhis(BTreeMap<ValueId, Distance>);

impl FollowedPhis {
    /// The distance at which `phi`, met at `d`, is to be followed; `None` if that
    /// has been done.
    fn meet(&mut self, phi: ValueId, d: Distance) -> Option<Distance> {
        let old = self.0.get(&phi).copied();
        let all = old.map_or(d, |old| old.or(d));
        self.0.insert(phi, all);
        (old != Some(all)).then_some(all)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AddrRoot {
    OwnFrame,
    Param(usize, Distance),
    Object(i64),
    ExternGlobal,
    Unknown,
}

fn object_start(objects: &[(i64, i64)], k: i64) -> Option<i64> {
    let i = objects.partition_point(|o| o.0 <= k);
    (i > 0)
        .then(|| objects[i - 1])
        .filter(|o| k < o.1)
        .map(|o| o.0)
}

/// Trace `v` backward through address arithmetic, copies, phis, and selects
/// (never through loads) to its base roots.
fn trace_addr_roots(
    func: &FunctionSsa,
    bound: &[bool],
    objects: &[(i64, i64)],
    v: ValueId,
    variable_off: bool,
) -> Vec<AddrRoot> {
    let mut roots: Vec<AddrRoot> = Vec::new();
    let start = match variable_off {
        true => Distance::Any,
        false => Distance::Bytes(0),
    };
    let mut work: Vec<(ValueId, Distance, u8)> = alloc::vec![(v, start, 0)];
    let mut phis = FollowedPhis::default();
    let mut steps = 0;
    let push_root = |roots: &mut Vec<AddrRoot>, r: AddrRoot| -> bool {
        if r == AddrRoot::Unknown || roots.len() >= MAX_ROOTS {
            roots.clear();
            roots.push(AddrRoot::Unknown);
            return false;
        }
        if !roots.contains(&r) {
            roots.push(r);
        }
        true
    };
    while let Some((cur, off, depth)) = work.pop() {
        steps += 1;
        if depth > 12 || steps > 64 {
            return alloc::vec![AddrRoot::Unknown];
        }
        match func.insts.get(cur as usize) {
            Some(&Inst::LocalAddr(_)) => {
                if !push_root(&mut roots, AddrRoot::OwnFrame) {
                    return roots;
                }
            }
            Some(&Inst::ParamRef { idx, .. }) => {
                if !push_root(&mut roots, AddrRoot::Param(idx as usize, off)) {
                    return roots;
                }
            }
            Some(&Inst::ImmData(k)) => {
                let r = if bound.get(cur as usize).copied().unwrap_or(false) {
                    AddrRoot::ExternGlobal
                } else if let Some(start) = object_start(objects, k) {
                    AddrRoot::Object(start)
                } else {
                    AddrRoot::Unknown
                };
                if !push_root(&mut roots, r) {
                    return roots;
                }
            }
            Some(&Inst::Copy {
                value,
                is_fp: false,
            })
            | Some(&Inst::Extend {
                value, nsw: true, ..
            }) => {
                work.push((value, off, depth + 1));
            }
            Some(&Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            }) => {
                work.push((lhs, off.plus(Some(rhs_imm)), depth + 1));
            }
            Some(&Inst::BinopI {
                op: BinOp::Sub,
                lhs,
                rhs_imm,
            }) => {
                work.push((lhs, off.plus(rhs_imm.checked_neg()), depth + 1));
            }
            Some(&Inst::Binop {
                op: BinOp::Add,
                lhs,
                rhs,
            }) => {
                if looks_like_ptr_base(func, lhs) && is_definite_int(func, rhs, 4) {
                    work.push((lhs, Distance::Any, depth + 1));
                } else if looks_like_ptr_base(func, rhs) && is_definite_int(func, lhs, 4) {
                    work.push((rhs, Distance::Any, depth + 1));
                } else {
                    return alloc::vec![AddrRoot::Unknown];
                }
            }
            Some(&Inst::Binop {
                op: BinOp::Sub,
                lhs,
                rhs,
            }) => {
                if looks_like_ptr_base(func, lhs) && is_definite_int(func, rhs, 4) {
                    work.push((lhs, Distance::Any, depth + 1));
                } else {
                    return alloc::vec![AddrRoot::Unknown];
                }
            }
            Some(&Inst::ShiftOp {
                op: BinOp::Add | BinOp::Sub,
                lhs,
                shift: BinOp::Shl,
                amount,
                ..
            }) if amount > 0 && amount < 64 => {
                work.push((lhs, Distance::Any, depth + 1));
            }
            Some(&Inst::Select { a, b, .. }) => {
                work.push((a, off, depth + 1));
                work.push((b, off, depth + 1));
            }
            Some(Inst::Phi { incoming, .. }) => {
                if incoming.is_empty() || incoming.len() > 8 {
                    return alloc::vec![AddrRoot::Unknown];
                }
                let Some(off) = phis.meet(cur, off) else {
                    continue;
                };
                for &(_, inc) in incoming {
                    if inc == NO_VALUE {
                        return alloc::vec![AddrRoot::Unknown];
                    }
                    work.push((inc, off, depth + 1));
                }
            }
            _ => return alloc::vec![AddrRoot::Unknown],
        }
    }
    if roots.is_empty() {
        roots.push(AddrRoot::Unknown);
    }
    roots
}

fn is_definite_int(func: &FunctionSsa, v: ValueId, depth: u32) -> bool {
    if depth == 0 {
        return false;
    }
    match func.insts.get(v as usize) {
        Some(
            Inst::Imm(_)
            | Inst::Extend { .. }
            | Inst::Neg(_)
            | Inst::BitCount { .. }
            | Inst::Bswap { .. }
            | Inst::BitField { .. },
        ) => true,
        Some(Inst::Binop { op, .. } | Inst::BinopI { op, .. })
            if matches!(
                op,
                BinOp::Mul
                    | BinOp::Mulh
                    | BinOp::Mulhu
                    | BinOp::Div
                    | BinOp::Mod
                    | BinOp::Divu
                    | BinOp::Modu
                    | BinOp::Shl
                    | BinOp::Shr
                    | BinOp::Shru
                    | BinOp::Ror
                    | BinOp::Ror32
                    | BinOp::And
                    | BinOp::Or
                    | BinOp::Xor
                    | BinOp::Eq
                    | BinOp::Ne
                    | BinOp::Lt
                    | BinOp::Le
                    | BinOp::Gt
                    | BinOp::Ge
                    | BinOp::Ult
                    | BinOp::Ule
                    | BinOp::Ugt
                    | BinOp::Uge
            ) =>
        {
            true
        }
        Some(&Inst::BinopI {
            op: BinOp::Add | BinOp::Sub,
            lhs,
            ..
        }) => is_definite_int(func, lhs, depth - 1),
        Some(&Inst::Binop {
            op: BinOp::Add | BinOp::Sub,
            lhs,
            rhs,
        }) => is_definite_int(func, lhs, depth - 1) && is_definite_int(func, rhs, depth - 1),
        Some(&Inst::Copy {
            value,
            is_fp: false,
        }) => is_definite_int(func, value, depth - 1),
        Some(
            Inst::Load { kind, .. }
            | Inst::LoadLocal { kind, .. }
            | Inst::LoadIndexed { kind, .. }
            | Inst::ParamRef { kind, .. },
        ) => !matches!(kind, LoadKind::I64 | LoadKind::U32),
        _ => false,
    }
}

/// The term of an address that the others, integers, are added to: an object,
/// or what a parameter points to. A pointer-sized unknown must not be treated as
/// an index.
fn base_term(func: &FunctionSsa, form: &Form) -> Option<Term> {
    let is_induction = |v: ValueId| {
        let Inst::Phi { incoming, .. } = &func.insts[v as usize] else {
            return false;
        };
        let seed =
            |&(_, x): &(BlockId, ValueId)| matches!(func.insts.get(x as usize), Some(Inst::Imm(_)));
        let step = |&(_, x): &(BlockId, ValueId)| {
            matches!(func.insts.get(x as usize),
                Some(Inst::BinopI { op: BinOp::Add | BinOp::Sub, lhs, .. }) if *lhs == v)
        };
        incoming.len() == 2 && incoming.iter().any(seed) && incoming.iter().any(step)
    };
    let mut base = None;
    for &(t, k) in &form.terms {
        match t {
            Term::Ext(..) => continue,
            Term::Value(v) if is_induction(v) || is_definite_int(func, v, 4) => continue,
            Term::Value(v) if !matches!(func.insts[v as usize], Inst::ParamRef { .. }) => {
                return None;
            }
            _ => {}
        }
        if k != 1 || base.replace(t).is_some() {
            return None;
        }
    }
    base
}

/// A stack allocation and an object in the data image cannot be the
/// same array.
fn frame_or_data(func: &FunctionSsa, form: &Form) -> Option<bool> {
    match base_term(func, form)? {
        Term::Slot(_) => Some(true),
        Term::Object(_) | Term::DataAt(_) => Some(false),
        Term::Value(_) | Term::Ext(..) => None,
    }
}

fn sole_object_root(func: &FunctionSsa, form: &Form) -> (Option<i64>, Option<i64>) {
    let mut slot = None;
    let mut obj = None;
    for &(t, k) in &form.terms {
        match t {
            Term::Slot(s) => {
                if k != 1 || slot.is_some() || obj.is_some() {
                    return (None, None);
                }
                slot = Some(s);
            }
            Term::Object(o) => {
                if k != 1 || slot.is_some() || obj.is_some() {
                    return (None, None);
                }
                obj = Some(o);
            }
            Term::DataAt(_) => return (None, None),
            Term::Ext(_, _) => {}
            Term::Value(v) => {
                if !is_definite_int(func, v, 4) {
                    return (None, None);
                }
            }
        }
    }
    (slot, obj)
}

/// The storage an address is in, as far as its form tells.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Storage {
    /// The local object whose first cell this is.
    Local(i64),
    Argument,
    /// What a parameter points to.
    Passed,
    Data,
    Unknown,
}

impl Storage {
    /// Whether no byte is in both. An address stays in the object it is
    /// computed from (C17 6.5.6p8), and gcc documents the same for arithmetic
    /// on one that was converted to an integer. Of two objects in the data
    /// image this is not assumed: programs walk from one to the next where
    /// they share a section. A local object does not exist yet when the
    /// parameters get their values, so none of them points to it.
    pub(crate) fn is_apart(self, other: Self) -> bool {
        use Storage::{Argument, Data, Local, Passed};
        match (self, other) {
            (Local(a), Local(b)) => a != b,
            (Local(_) | Argument, Data) | (Data, Local(_) | Argument) => true,
            (Local(_), Passed) | (Passed, Local(_)) => true,
            _ => false,
        }
    }
}

/// The cells of the local objects of more than one, as spans in order. Those
/// that share storage, as objects do whose lifetimes exclude each other, are
/// one span; members of the over-aligned region, by the slots that name them.
fn local_spans(func: &FunctionSsa) -> Vec<(i64, i64)> {
    let end = |&(base, cells): &(i64, i64)| (base, base.saturating_add(cells));
    let mut spans: Vec<(i64, i64)> = func.multi_cell_slots.iter().map(end).collect();
    let mut region: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
    for m in &func.over_aligned {
        let named = region.entry(m.off).or_insert((m.slot, m.slot + 1));
        *named = (named.0.min(m.slot), named.1.max(m.slot + 1));
    }
    spans.extend(region.into_values());
    spans.sort_unstable();
    spans.dedup_by(|next, last| {
        let shares = next.0 < last.1;
        if shares {
            last.1 = last.1.max(next.1);
        }
        shares
    });
    spans
}

fn looks_like_ptr_base(func: &FunctionSsa, v: ValueId) -> bool {
    let mut cur = v;
    for _ in 0..6 {
        match func.insts.get(cur as usize) {
            Some(Inst::LocalAddr(_) | Inst::ParamRef { .. } | Inst::ImmData(_)) => return true,
            Some(&Inst::Copy {
                value,
                is_fp: false,
            })
            | Some(&Inst::BinopI {
                op: BinOp::Add | BinOp::Sub,
                lhs: value,
                ..
            }) => cur = value,
            Some(Inst::Phi { incoming, .. }) => {
                return incoming.iter().any(|&(_, inc)| {
                    matches!(
                        func.insts.get(inc as usize),
                        Some(Inst::LocalAddr(_) | Inst::ParamRef { .. } | Inst::ImmData(_))
                    )
                });
            }
            _ => return false,
        }
    }
    false
}

fn known_ext_summary(name: &str) -> Option<(WriteSummary, bool)> {
    match name {
        "strlen" | "strnlen" | "memcmp" | "strcmp" | "strncmp" | "strchr" | "strrchr"
        | "memchr" | "strstr" | "strspn" | "strcspn" | "strpbrk" | "abs" | "labs" | "llabs"
        | "isdigit" | "isalpha" | "isalnum" | "isspace" | "isupper" | "islower" | "isxdigit"
        | "isprint" | "iscntrl" | "ispunct" | "isgraph" | "isblank" | "tolower" | "toupper"
        | "bcmp" => Some((WriteSummary::default(), false)),
        "memcpy" | "memmove" | "memset" => {
            let mut s = WriteSummary::default();
            s.set_param_any(0);
            Some((s, true))
        }
        "strcpy" | "strncpy" => {
            let mut s = WriteSummary::default();
            s.set_param_any(0);
            Some((s, false))
        }
        _ => None,
    }
}

impl CallSummaries {
    pub(crate) fn empty() -> Self {
        Self::default()
    }

    /// Compute bottom-up write summaries across `funcs` and known hosted C17
    /// external bindings.
    pub(crate) fn compute(
        funcs: &[FunctionSsa],
        program: &crate::badc_codegen::program::Program,
        objects: &[(i64, i64)],
    ) -> Self {
        let interposable: BTreeSet<usize> = (program.symbols.iter())
            .filter(|s| program.interposable_refs && s.is_interposable_definition())
            .map(|s| s.val as usize)
            .collect();
        let entry_of: BTreeMap<u32, usize> = (program.symbols.iter().enumerate())
            .filter(|(_, s)| {
                s.defined_here
                    && s.is_fun_entity()
                    && !s.is_weak
                    && !s.is_alias
                    && !(program.interposable_refs && s.is_interposable_definition())
            })
            .map(|(i, s)| (i as u32, s.val as usize))
            .collect();
        let mut ext: BTreeMap<i64, WriteSummary> = BTreeMap::new();
        let mut ext_sized_arg0: BTreeSet<i64> = BTreeSet::new();
        if !program.freestanding {
            let mut idx: i64 = 0;
            for spec in &program.dylibs {
                for b in &spec.bindings {
                    if let Some((sum, sized)) = known_ext_summary(&b.local_name) {
                        ext.insert(idx, sum);
                        if sized {
                            ext_sized_arg0.insert(idx);
                        }
                    }
                    idx += 1;
                }
            }
        }

        Self::compute_with(funcs, objects, interposable, entry_of, ext, ext_sized_arg0)
    }

    #[cfg(test)]
    fn compute_unit(funcs: &[FunctionSsa], objects: &[(i64, i64)]) -> Self {
        Self::compute_with(
            funcs,
            objects,
            BTreeSet::new(),
            BTreeMap::new(),
            BTreeMap::new(),
            BTreeSet::new(),
        )
    }

    fn compute_with(
        funcs: &[FunctionSsa],
        objects: &[(i64, i64)],
        interposable: BTreeSet<usize>,
        entry_of: BTreeMap<u32, usize>,
        ext: BTreeMap<i64, WriteSummary>,
        ext_sized_arg0: BTreeSet<i64>,
    ) -> Self {
        let eligible_idx: BTreeMap<usize, usize> = funcs
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                !f.is_weak
                    && !f.is_naked
                    && !f.is_variadic
                    && !f.has_seh()
                    && !f.has_returns_twice_call
                    && f.ret_agg.is_none()
                    && !interposable.contains(&f.ent_pc)
            })
            .map(|(i, f)| (f.ent_pc, i))
            .collect();

        let mut summaries: Vec<WriteSummary> = alloc::vec![WriteSummary::default(); funcs.len()];
        for (i, f) in funcs.iter().enumerate() {
            if !eligible_idx.contains_key(&f.ent_pc) {
                summaries[i].any_mem = true;
            }
        }

        struct CallEdge {
            caller: usize,
            callee: usize,
            arg_roots: Vec<Vec<AddrRoot>>,
        }
        let mut edges: Vec<CallEdge> = Vec::new();

        for (fi, func) in funcs.iter().enumerate() {
            if summaries[fi].any_mem {
                continue;
            }
            let mut bound = alloc::vec![false; func.insts.len()];
            for &(v, _) in &func.extern_imm_data_refs {
                if let Some(b) = bound.get_mut(v as usize) {
                    *b = true;
                }
            }
            let call_sym: BTreeMap<u32, u32> = func.extern_call_refs.iter().copied().collect();
            let sum = &mut summaries[fi];

            let apply_write =
                |sum: &mut WriteSummary, roots: &[AddrRoot], disp: i64, width: Option<i64>| {
                    for &r in roots {
                        match r {
                            AddrRoot::OwnFrame => {}
                            AddrRoot::Param(idx, Distance::Bytes(off)) => {
                                if let Some(w) = width
                                    && w > 0
                                    && let Some(lo) = off.checked_add(disp)
                                    && let Some(hi) = lo.checked_add(w)
                                {
                                    sum.add_param_range(idx, lo, hi);
                                } else {
                                    sum.set_param_any(idx);
                                }
                            }
                            AddrRoot::Param(idx, Distance::Any) => {
                                sum.set_param_any(idx);
                            }
                            AddrRoot::Object(start) => {
                                sum.add_object(start);
                            }
                            AddrRoot::ExternGlobal => {
                                sum.extern_globals = true;
                            }
                            AddrRoot::Unknown => {
                                sum.any_mem = true;
                            }
                        }
                    }
                };

            for (v, inst) in func.insts.iter().enumerate() {
                if sum.any_mem {
                    break;
                }
                match inst {
                    Inst::Store {
                        addr,
                        disp,
                        kind,
                        volatile: false,
                        ..
                    } => {
                        let roots = trace_addr_roots(func, &bound, objects, *addr, false);
                        apply_write(sum, &roots, i64::from(*disp), Some(i64::from(kind.bytes())));
                    }
                    Inst::StoreIndexed {
                        base,
                        index,
                        index_ext,
                        scale,
                        abs_base: false,
                        ..
                    } if *scale > 1
                        || *index_ext != IndexExt::None
                        || is_definite_int(func, *index, 4) =>
                    {
                        let roots = trace_addr_roots(func, &bound, objects, *base, true);
                        apply_write(sum, &roots, 0, None);
                    }
                    Inst::Mcpy { dst, size, .. } | Inst::Mzero { dst, size, .. } => {
                        let roots = trace_addr_roots(func, &bound, objects, *dst, false);
                        apply_write(sum, &roots, 0, (*size > 0).then_some(*size));
                    }
                    Inst::StoreLocal {
                        volatile: false, ..
                    }
                    | Inst::Load {
                        volatile: false, ..
                    }
                    | Inst::LoadLocal {
                        volatile: false, ..
                    }
                    | Inst::LoadIndexed { .. }
                    | Inst::SegLoad {
                        volatile: false, ..
                    }
                    | Inst::Imm(_)
                    | Inst::Undef
                    | Inst::ImmData(_)
                    | Inst::ImmCode(_)
                    | Inst::ImmExtCode(_)
                    | Inst::BlockAddr(_)
                    | Inst::LocalAddr(_)
                    | Inst::TlsAddr(_)
                    | Inst::ParentLocalAddr { .. }
                    | Inst::Binop { .. }
                    | Inst::BinopI { .. }
                    | Inst::Neg(_)
                    | Inst::Fneg(_)
                    | Inst::Fma { .. }
                    | Inst::MulAdd { .. }
                    | Inst::ShiftOp { .. }
                    | Inst::BitField { .. }
                    | Inst::Udiv128 { .. }
                    | Inst::Extend { .. }
                    | Inst::Bswap { .. }
                    | Inst::BitCount { .. }
                    | Inst::Copy { .. }
                    | Inst::FpCast { .. }
                    | Inst::ParamRef { .. }
                    | Inst::ParamPart { .. }
                    | Inst::RetPart { .. }
                    | Inst::AggParts { .. }
                    | Inst::AsmOut { .. }
                    | Inst::SimdVal { .. }
                    | Inst::VecBinop { .. }
                    | Inst::VecInsert { .. }
                    | Inst::VecSplat { .. }
                    | Inst::VecConst { .. }
                    | Inst::VecExtract { .. }
                    | Inst::Select { .. }
                    | Inst::Phi { .. }
                    | Inst::AllocaInit(0)
                    | Inst::LifetimeEnd(_) => {}
                    inst if inst.is_fp_unary() => {}
                    Inst::InlineAsm { asm, .. } if asm.is_pure_value() => {}
                    Inst::Call {
                        target_pc, call, ..
                    } => {
                        let target_entry = match call_sym.get(&(v as u32)) {
                            Some(sym) => entry_of.get(sym).copied(),
                            None => Some(*target_pc),
                        };
                        let Some(callee_idx) =
                            target_entry.and_then(|e| eligible_idx.get(&e).copied())
                        else {
                            sum.any_mem = true;
                            continue;
                        };
                        let arg_roots: Vec<Vec<AddrRoot>> = call
                            .args
                            .iter()
                            .map(|&a| trace_addr_roots(func, &bound, objects, a, false))
                            .collect();
                        edges.push(CallEdge {
                            caller: fi,
                            callee: callee_idx,
                            arg_roots,
                        });
                    }
                    Inst::CallExt { binding_idx, call } => {
                        let Some(esum) = ext.get(binding_idx) else {
                            sum.any_mem = true;
                            continue;
                        };
                        if esum.any_mem {
                            sum.any_mem = true;
                            continue;
                        }
                        if ext_sized_arg0.contains(binding_idx)
                            && let Some(&dst) = call.args.first()
                            && let Some(&len_v) = call.args.get(2)
                        {
                            let roots = trace_addr_roots(func, &bound, objects, dst, false);
                            let len = match func.insts.get(len_v as usize) {
                                Some(&Inst::Imm(n)) if n > 0 => Some(n),
                                _ => None,
                            };
                            apply_write(sum, &roots, 0, len);
                            continue;
                        }
                        for (p, pw) in esum.param_writes.iter().enumerate() {
                            if matches!(pw, ParamWrite::None) {
                                continue;
                            }
                            let Some(&arg) = call.args.get(p) else {
                                sum.any_mem = true;
                                break;
                            };
                            let roots = trace_addr_roots(func, &bound, objects, arg, false);
                            apply_write(sum, &roots, 0, None);
                        }
                    }
                    _ => {
                        sum.any_mem = true;
                    }
                }
            }
        }

        // Monotonic fixed-point propagation over intra-unit call edges,
        // skipping edges whose callee summary did not change in the prior round.
        let mut dirty = alloc::vec![true; funcs.len()];
        let mut next_dirty = alloc::vec![false; funcs.len()];
        for round in 0..64 {
            let mut changed = false;
            next_dirty.fill(false);
            for e in &edges {
                if !dirty[e.callee] || summaries[e.caller].any_mem {
                    continue;
                }
                let mut edge_changed = false;
                let self_callee;
                let (caller, callee): (&mut WriteSummary, &WriteSummary) = if e.caller == e.callee {
                    self_callee = summaries[e.callee].clone();
                    (&mut summaries[e.caller], &self_callee)
                } else if e.caller < e.callee {
                    let (left, right) = summaries.split_at_mut(e.callee);
                    (&mut left[e.caller], &right[0])
                } else {
                    let (left, right) = summaries.split_at_mut(e.caller);
                    (&mut right[0], &left[e.callee])
                };
                if callee.any_mem {
                    edge_changed |= caller.mark_any();
                } else {
                    if callee.extern_globals && !caller.extern_globals {
                        caller.extern_globals = true;
                        edge_changed = true;
                    }
                    for &obj in &callee.objects {
                        edge_changed |= caller.add_object(obj);
                    }
                    for (p, pw) in callee.param_writes.iter().enumerate() {
                        if matches!(pw, ParamWrite::None) {
                            continue;
                        }
                        let Some(roots) = e.arg_roots.get(p) else {
                            edge_changed |= caller.mark_any();
                            continue;
                        };
                        for &r in roots {
                            match r {
                                AddrRoot::OwnFrame => {}
                                AddrRoot::Param(q, Distance::Bytes(delta)) => match pw {
                                    ParamWrite::None => {}
                                    ParamWrite::Any => {
                                        edge_changed |= caller.set_param_any(q);
                                    }
                                    ParamWrite::Ranges(rs) => {
                                        for &(lo, hi) in rs {
                                            if let (Some(nlo), Some(nhi)) =
                                                (delta.checked_add(lo), delta.checked_add(hi))
                                            {
                                                edge_changed |= caller.add_param_range(q, nlo, nhi);
                                            } else {
                                                edge_changed |= caller.set_param_any(q);
                                            }
                                        }
                                    }
                                },
                                AddrRoot::Param(q, Distance::Any) => {
                                    edge_changed |= caller.set_param_any(q);
                                }
                                AddrRoot::Object(start) => {
                                    edge_changed |= caller.add_object(start);
                                }
                                AddrRoot::ExternGlobal => {
                                    if !caller.extern_globals {
                                        caller.extern_globals = true;
                                        edge_changed = true;
                                    }
                                }
                                AddrRoot::Unknown => {
                                    edge_changed |= caller.mark_any();
                                }
                            }
                        }
                    }
                }
                if edge_changed {
                    changed = true;
                    next_dirty[e.caller] = true;
                }
            }
            if !changed {
                break;
            }
            core::mem::swap(&mut dirty, &mut next_dirty);
            if round == 63 {
                for e in &edges {
                    summaries[e.caller].any_mem = true;
                }
            }
        }

        let mut by_entry = BTreeMap::new();
        for (i, f) in funcs.iter().enumerate() {
            if eligible_idx.contains_key(&f.ent_pc) {
                by_entry.insert(f.ent_pc, core::mem::take(&mut summaries[i]));
            }
        }
        CallSummaries {
            by_entry,
            entry_of,
            ext,
            ext_sized_arg0,
        }
    }

    pub(crate) fn for_call(&self, target_pc: usize, sym: Option<u32>) -> Option<&WriteSummary> {
        let entry = match sym {
            Some(s) => self.entry_of.get(&s).copied()?,
            None => target_pc,
        };
        self.by_entry.get(&entry)
    }

    pub(crate) fn for_ext(&self, binding_idx: i64) -> Option<&WriteSummary> {
        self.ext.get(&binding_idx)
    }

    pub(crate) fn is_ext_sized_arg0(&self, binding_idx: i64) -> bool {
        self.ext_sized_arg0.contains(&binding_idx)
    }
}

/// What the displacement of an access counts from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Base {
    Address(ValueId),
    Slot(i64),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SweepRel {
    Disjoint,
    SameObjectDiff(i128),
    Unknown,
}

/// The `[start, end)` data image spans of the unit's defined file-scope
/// objects, sorted: each lies whole in one section of every output.
pub(crate) fn data_objects(program: &crate::badc_codegen::program::Program) -> Vec<(i64, i64)> {
    use crate::badc_codegen::symbol::SymbolClass;
    let len = program.image_len() as i64;
    let mut out: Vec<(i64, i64)> = (program.symbols.iter())
        .filter(|s| {
            s.class == SymbolClass::Glo as i64
                && s.defined_here
                && !s.is_thread_local
                && (0..len).contains(&s.val)
        })
        .filter_map(|s| {
            let size = crate::badc_codegen::layout::data_object_extent(s)?.copy as i64;
            Some((s.val, s.val.checked_add(size)?.min(len)))
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The disambiguation queries over one function.
pub(crate) struct Alias<'o> {
    /// [`data_objects`] of the unit.
    objects: &'o [(i64, i64)],
    /// Per value: an `ImmData` another unit's symbol resolves, whose
    /// offset is not a position in this image.
    bound: Vec<bool>,
    restrict_sets: Vec<(u32, Vec<bool>)>,
    ranges: Option<Ranges>,
    dom: Option<(Vec<BlockId>, Vec<BlockId>)>,
    summaries: Option<&'o CallSummaries>,
    call_syms: BTreeMap<u32, u32>,
    private_slots: Option<BTreeSet<i64>>,
    /// [`local_spans`] of the function.
    locals: Vec<(i64, i64)>,
}

impl<'o> Alias<'o> {
    pub(crate) fn new(func: &FunctionSsa, objects: &'o [(i64, i64)]) -> Self {
        Self::build(func, objects, None)
    }

    pub(crate) fn with_summaries(
        func: &FunctionSsa,
        objects: &'o [(i64, i64)],
        summaries: &'o CallSummaries,
    ) -> Self {
        Self::build(func, objects, Some(summaries))
    }

    fn build(
        func: &FunctionSsa,
        objects: &'o [(i64, i64)],
        summaries: Option<&'o CallSummaries>,
    ) -> Self {
        let mut bound = alloc::vec![false; func.insts.len()];
        for &(v, _) in &func.extern_imm_data_refs {
            if let Some(b) = bound.get_mut(v as usize) {
                *b = true;
            }
        }
        let call_syms = if summaries.is_some() {
            func.extern_call_refs.iter().copied().collect()
        } else {
            BTreeMap::new()
        };
        let restrict_sets = build_restrict_sets(func);
        Alias {
            objects,
            bound,
            restrict_sets,
            ranges: None,
            dom: None,
            summaries,
            call_syms,
            private_slots: None,
            locals: local_spans(func),
        }
    }

    /// The first cell of the local object that slot `off` is in.
    pub(crate) fn local_of(&self, off: i64) -> i64 {
        let i = self.locals.partition_point(|s| s.0 <= off);
        let span = self.locals[..i].last().filter(|s| off < s.1);
        span.map_or(off, |s| s.0)
    }

    pub(crate) fn storage_of_slot(&self, off: i64) -> Storage {
        if off < 0 {
            Storage::Local(self.local_of(off))
        } else {
            Storage::Argument
        }
    }

    fn storage_of(&self, func: &FunctionSsa, form: &Form) -> Storage {
        match base_term(func, form) {
            Some(Term::Slot(off)) => self.storage_of_slot(off),
            Some(Term::Object(_) | Term::DataAt(_)) => Storage::Data,
            Some(Term::Value(_)) => Storage::Passed,
            Some(Term::Ext(..)) | None => Storage::Unknown,
        }
    }

    /// The storage that `access` is in.
    pub(crate) fn storage(&self, func: &FunctionSsa, access: &Access) -> Storage {
        self.storage_of(func, &access.form)
    }

    /// The object holding data image offset `k`.
    fn object_of(&self, k: i64) -> Option<(i64, i64)> {
        let i = self.objects.partition_point(|o| o.0 <= k);
        (i > 0).then(|| self.objects[i - 1]).filter(|o| k < o.1)
    }

    fn form(&self, func: &FunctionSsa, v: ValueId, depth: u32) -> Form {
        let atom = Form::term(Term::Value(v));
        if depth == 0 {
            return atom;
        }
        let sub = |x: ValueId| self.form(func, x, depth - 1);
        let f = match func.insts.get(v as usize) {
            Some(&Inst::ImmData(k)) if !self.bound[v as usize] => match self.object_of(k) {
                Some((start, _)) => Form::term(Term::Object(start)).offset(k - start),
                None => Form::term(Term::DataAt(k)),
            },
            Some(&Inst::Imm(k)) => Form::constant(k),
            Some(&Inst::LocalAddr(off)) => Form::term(Term::Slot(off)),
            Some(&Inst::Copy {
                value,
                is_fp: false,
            }) => sub(value),
            // In a defined execution the value fits (C17 6.5p5).
            Some(&Inst::Extend {
                value, nsw: true, ..
            }) => sub(value),
            Some(&Inst::BinopI { op, lhs, rhs_imm }) => match op {
                BinOp::Add => sub(lhs).offset(rhs_imm),
                BinOp::Sub => sub(lhs).offset(rhs_imm.wrapping_neg()),
                BinOp::Mul => sub(lhs).scale(rhs_imm),
                BinOp::Shl if (0..64).contains(&rhs_imm) => sub(lhs).scale(1i64 << rhs_imm),
                _ => return atom,
            },
            Some(&Inst::Binop { op, lhs, rhs }) => match op {
                BinOp::Add => sub(lhs).plus(&sub(rhs)),
                BinOp::Sub => sub(lhs).plus(&sub(rhs).scale(-1)),
                BinOp::Mul => match product(sub(lhs), sub(rhs)) {
                    Some(f) => f,
                    None => return atom,
                },
                _ => return atom,
            },
            Some(&Inst::MulAdd {
                a,
                b,
                c,
                neg_product,
            }) => match product(sub(a), sub(b)) {
                Some(p) => sub(c).plus(&p.scale(if neg_product { -1 } else { 1 })),
                None => return atom,
            },
            Some(&Inst::ShiftOp {
                op,
                lhs,
                rhs,
                shift: BinOp::Shl,
                amount,
            }) if amount < 64 => {
                let r = sub(rhs).scale(1i64 << amount);
                match op {
                    BinOp::Add => sub(lhs).plus(&r),
                    BinOp::Sub => sub(lhs).plus(&r.scale(-1)),
                    _ => return atom,
                }
            }
            _ => return atom,
        };
        if f.terms.len() <= MAX_TERMS { f } else { atom }
    }

    /// The bytes instruction `v` of `block` reads or writes: a
    /// non-volatile load or store, through a pointer or of a frame slot.
    pub(crate) fn access(&self, func: &FunctionSsa, v: ValueId, block: BlockId) -> Option<Access> {
        let (form, width, base_addr, is_write) = match *func.insts.get(v as usize)? {
            Inst::Load {
                addr,
                disp,
                kind,
                volatile: false,
                ..
            } => (
                self.form(func, addr, MAX_DEPTH).offset(disp as i64),
                kind.bytes(),
                Some(addr),
                false,
            ),
            Inst::Store {
                addr,
                disp,
                kind,
                volatile: false,
                ..
            } => (
                self.form(func, addr, MAX_DEPTH).offset(disp as i64),
                kind.bytes(),
                Some(addr),
                true,
            ),
            Inst::LoadIndexed {
                base,
                index,
                index_ext,
                scale,
                disp,
                kind,
                ..
            } => (
                self.indexed(func, base, index, index_ext, scale)
                    .offset(disp as i64),
                kind.bytes(),
                Some(base),
                false,
            ),
            Inst::StoreIndexed {
                base,
                index,
                index_ext,
                scale,
                disp,
                kind,
                ..
            } => (
                self.indexed(func, base, index, index_ext, scale)
                    .offset(disp as i64),
                kind.bytes(),
                Some(base),
                true,
            ),
            Inst::LoadLocal {
                off,
                disp,
                kind,
                volatile: false,
            } => (
                Form::term(Term::Slot(off)).offset(disp as i64),
                kind.bytes(),
                None,
                false,
            ),
            Inst::StoreLocal {
                off,
                disp,
                kind,
                volatile: false,
                ..
            } => (
                Form::term(Term::Slot(off)).offset(disp as i64),
                kind.bytes(),
                None,
                true,
            ),
            _ => return None,
        };
        (width != 0).then_some(Access {
            form,
            width: width as u64,
            block,
            base_addr,
            is_write,
        })
    }

    /// The `width` bytes starting at `addr + disp`, read or written in `block`.
    pub(crate) fn slice(
        &self,
        func: &FunctionSsa,
        addr: ValueId,
        disp: i64,
        width: u64,
        block: BlockId,
        is_write: bool,
    ) -> Access {
        Access {
            form: self.form(func, addr, MAX_DEPTH).offset(disp),
            width,
            block,
            base_addr: Some(addr),
            is_write,
        }
    }

    /// The `width` bytes starting at frame slot `off` + `disp`, read in `block`.
    pub(crate) fn slot_slice(&self, off: i64, disp: i64, width: u64, block: BlockId) -> Access {
        Access {
            form: Form::term(Term::Slot(off)).offset(disp),
            width,
            block,
            base_addr: None,
            is_write: false,
        }
    }

    /// `base + index * scale`, the index read as `index_ext` says.
    fn indexed(
        &self,
        func: &FunctionSsa,
        base: ValueId,
        index: ValueId,
        index_ext: IndexExt,
        scale: u8,
    ) -> Form {
        let index = match index_ext {
            IndexExt::None => self.form(func, index, MAX_DEPTH - 1),
            IndexExt::Sxtw => Form::term(Term::Ext(index, true)),
            IndexExt::Uxtw => Form::term(Term::Ext(index, false)),
        };
        self.form(func, base, MAX_DEPTH - 1)
            .plus(&index.scale(scale as i64))
    }

    /// What instruction `v` of `block` does to memory.
    pub(crate) fn effect(&self, func: &FunctionSsa, v: ValueId, block: BlockId) -> Effect {
        let Some(inst) = func.insts.get(v as usize) else {
            return Effect::Unknown;
        };
        match inst {
            Inst::Store {
                volatile: false, ..
            }
            | Inst::StoreLocal {
                volatile: false, ..
            }
            | Inst::StoreIndexed { .. } => self
                .access(func, v, block)
                .map_or(Effect::Unknown, Effect::Write),
            Inst::Load {
                volatile: false, ..
            }
            | Inst::LoadLocal {
                volatile: false, ..
            }
            | Inst::LoadIndexed { .. }
            | Inst::SegLoad {
                volatile: false, ..
            }
            | Inst::Imm(_)
            | Inst::Undef
            | Inst::ImmData(_)
            | Inst::ImmCode(_)
            | Inst::ImmExtCode(_)
            | Inst::BlockAddr(_)
            | Inst::LocalAddr(_)
            | Inst::TlsAddr(_)
            | Inst::ParentLocalAddr { .. }
            | Inst::Binop { .. }
            | Inst::BinopI { .. }
            | Inst::Neg(_)
            | Inst::Fneg(_)
            | Inst::Fma { .. }
            | Inst::MulAdd { .. }
            | Inst::ShiftOp { .. }
            | Inst::BitField { .. }
            | Inst::Udiv128 { .. }
            | Inst::Extend { .. }
            | Inst::Bswap { .. }
            | Inst::BitCount { .. }
            | Inst::Copy { .. }
            | Inst::FpCast { .. }
            | Inst::ParamRef { .. }
            | Inst::ParamPart { .. }
            | Inst::SimdVal { .. }
            | Inst::VecBinop { .. }
            | Inst::VecInsert { .. }
            | Inst::VecSplat { .. }
            | Inst::VecConst { .. }
            | Inst::VecExtract { .. }
            | Inst::Select { .. }
            | Inst::Phi { .. } => Effect::None,
            // No library fallback, no `errno`.
            inst if inst.is_fp_unary() => Effect::None,
            Inst::InlineAsm { asm, .. } if asm.is_pure_value() => Effect::None,
            Inst::Call {
                target_pc, call, ..
            } => {
                if call.ret_agg.is_none()
                    && let Some(sums) = self.summaries
                    && let Some(sum) = sums.for_call(*target_pc, self.call_syms.get(&v).copied())
                    && !sum.any_mem
                {
                    if sum.is_read_only() && call.ret_slot_local == 0 {
                        Effect::None
                    } else {
                        Effect::Call(v, block)
                    }
                } else {
                    Effect::Unknown
                }
            }
            Inst::CallExt { binding_idx, call } => {
                if call.ret_agg.is_none()
                    && let Some(sums) = self.summaries
                    && let Some(sum) = sums.for_ext(*binding_idx)
                    && !sum.any_mem
                {
                    if sum.is_read_only() && call.ret_slot_local == 0 {
                        Effect::None
                    } else {
                        Effect::Call(v, block)
                    }
                } else {
                    Effect::Unknown
                }
            }
            _ => Effect::Unknown,
        }
    }

    /// Whether `access` cannot touch any byte written by `eff`.
    pub(crate) fn effect_disjoint(
        &mut self,
        func: &FunctionSsa,
        access: &Access,
        eff: &Effect,
    ) -> bool {
        match eff {
            Effect::None => true,
            Effect::Write(w) => self.disjoint(func, access, w),
            Effect::Call(site, call_block) => {
                !self.call_may_clobber(func, *site, *call_block, access)
            }
            Effect::Unknown => false,
        }
    }

    /// Whether a call at `site` in `call_block` with a bounded write summary
    /// may overwrite any byte of `access`.
    pub(crate) fn call_may_clobber(
        &mut self,
        func: &FunctionSsa,
        site: ValueId,
        call_block: BlockId,
        access: &Access,
    ) -> bool {
        let Some(sums) = self.summaries else {
            return true;
        };
        let (sum, call, sized_arg0) = match func.insts.get(site as usize) {
            Some(Inst::Call {
                target_pc, call, ..
            }) => {
                let Some(s) = sums.for_call(*target_pc, self.call_syms.get(&site).copied()) else {
                    return true;
                };
                (s, call.as_ref(), false)
            }
            Some(Inst::CallExt { binding_idx, call }) => {
                let Some(s) = sums.for_ext(*binding_idx) else {
                    return true;
                };
                (s, call.as_ref(), sums.is_ext_sized_arg0(*binding_idx))
            }
            _ => return true,
        };
        if sum.any_mem || call.ret_agg.is_some() {
            return true;
        }
        let (acc_slot, acc_obj) = sole_object_root(func, &access.form);
        if call.ret_slot_local != 0 {
            let disjoint_ret = acc_obj.is_some()
                || acc_slot.is_some_and(|s| {
                    s < 0 && self.local_of(s) != self.local_of(call.ret_slot_local)
                });
            if !disjoint_ret {
                return true;
            }
        }
        // A non-escaped scalar frame slot cannot be reached through any
        // pointer or global written by a callee.
        if let Some(s) = acc_slot {
            let private = self.private_slots.get_or_insert_with(|| {
                let mut slots = super::mem2reg::address_free_slots(func);
                if !slots.is_empty() {
                    for &(base, cells) in &func.multi_cell_slots {
                        for off in base..base.saturating_add(cells) {
                            slots.remove(&off);
                        }
                    }
                }
                slots
            });
            if private.contains(&s) {
                return false;
            }
        }
        if sum.extern_globals && acc_slot.is_none() && acc_obj.is_none() {
            return true;
        }
        if !sum.objects.is_empty() {
            if let Some(o) = acc_obj {
                if sum.objects.binary_search(&o).is_ok() {
                    return true;
                }
            } else if acc_slot.is_none() {
                return true;
            }
        }
        let sum_owned = sum.clone();
        for (p, pw) in sum_owned.param_writes.iter().enumerate() {
            if matches!(pw, ParamWrite::None) {
                continue;
            }
            let Some(&arg) = call.args.get(p) else {
                return true;
            };
            if sized_arg0
                && p == 0
                && let Some(&len_v) = call.args.get(2)
                && let Some(&Inst::Imm(n)) = func.insts.get(len_v as usize)
                && n > 0
            {
                let w = Access {
                    form: self.form(func, arg, MAX_DEPTH),
                    width: n as u64,
                    block: call_block,
                    base_addr: Some(arg),
                    is_write: true,
                };
                if !self.disjoint(func, access, &w)
                    && !self.arg_root_disjoint(func, arg, acc_slot, acc_obj)
                {
                    return true;
                }
                continue;
            }
            match pw {
                ParamWrite::None => {}
                ParamWrite::Ranges(rs) => {
                    if self.arg_root_disjoint(func, arg, acc_slot, acc_obj) {
                        continue;
                    }
                    for &(lo, hi) in rs {
                        let w = Access {
                            form: self.form(func, arg, MAX_DEPTH).offset(lo),
                            width: (hi - lo) as u64,
                            block: call_block,
                            base_addr: Some(arg),
                            is_write: true,
                        };
                        if !self.disjoint(func, access, &w) {
                            return true;
                        }
                    }
                }
                ParamWrite::Any => {
                    if self.arg_root_disjoint(func, arg, acc_slot, acc_obj) {
                        continue;
                    }
                    let probe = Access {
                        form: self.form(func, arg, MAX_DEPTH),
                        width: 1,
                        block: call_block,
                        base_addr: Some(arg),
                        is_write: true,
                    };
                    let restrict_apart = !self.restrict_sets.is_empty()
                        && (self.is_restrict_apart(func, access, &probe)
                            || self.is_restrict_apart(func, &probe, access));
                    if !restrict_apart {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// True when every base root of pointer `arg` is a distinct storage object
    /// from `(acc_slot, acc_obj)`.
    fn arg_root_disjoint(
        &self,
        func: &FunctionSsa,
        arg: ValueId,
        acc_slot: Option<i64>,
        acc_obj: Option<i64>,
    ) -> bool {
        if acc_slot.is_none() && acc_obj.is_none() {
            return false;
        }
        let arg_form = self.form(func, arg, MAX_DEPTH);
        let (arg_slot, arg_obj) = sole_object_root(func, &arg_form);
        match (arg_slot, arg_obj) {
            (Some(s), None) => {
                acc_obj.is_some()
                    || acc_slot
                        .is_some_and(|a| s < 0 && a < 0 && self.local_of(a) != self.local_of(s))
            }
            (None, Some(o)) => acc_slot.is_some() || acc_obj.is_some_and(|a| a != o),
            _ => false,
        }
    }

    /// Bounds on `t` where an instruction of `block` reads it.
    fn bounds(&mut self, func: &FunctionSsa, block: BlockId, t: Term) -> (i128, i128) {
        let (v, ext) = match t {
            Term::Value(v) => (v, None),
            Term::Ext(v, signed) => (v, Some(signed)),
            _ => return value_range::UNIVERSE.bounds(),
        };
        let ranges = self.ranges.get_or_insert_with(|| {
            Ranges::compute_assuming(func, &[], &value_range::iv::assumptions(func))
        });
        let r = ranges.at(block, v).bounds();
        // The extension is the identity on a range its word holds.
        let word = match ext {
            None => return r,
            Some(true) => (i32::MIN as i128, i32::MAX as i128),
            Some(false) => (0, u32::MAX as i128),
        };
        if word.0 <= r.0 && r.1 <= word.1 {
            r
        } else {
            word
        }
    }

    /// Whether `a` and `b` touch no common byte (C17 6.7.3.1p4 applies to
    /// `restrict` parameters only when at least one access modifies its object).
    pub(crate) fn disjoint(&mut self, func: &FunctionSsa, a: &Access, b: &Access) -> bool {
        if (a.is_write || b.is_write)
            && !self.restrict_sets.is_empty()
            && (self.is_restrict_apart(func, a, b) || self.is_restrict_apart(func, b, a))
        {
            return true;
        }
        if (self.storage_of(func, &a.form)).is_apart(self.storage_of(func, &b.form)) {
            return true;
        }
        let diff = a.form.plus(&b.form.clone().scale(-1));
        let lo = 1 - a.width as i128;
        let hi = b.width as i128 - 1;
        let g = (diff.terms.iter()).fold(0u128, |g, t| gcd(g, t.1.unsigned_abs() as u128));
        if !residue_meets(diff.c, g.isolate_lowest_one(), lo, hi) {
            return true;
        }
        // A base term has no bound, nor has a sum it is part of. A pointer
        // -- a full-width value read from memory, a parameter or a call's
        // result -- is taken as unbounded too, sparing the range analysis:
        // only a branch on the pointer itself could bound it.
        let pointer = |v: ValueId| {
            matches!(
                func.insts.get(v as usize),
                Some(
                    Inst::Load {
                        kind: LoadKind::I64,
                        ..
                    } | Inst::LoadLocal {
                        kind: LoadKind::I64,
                        ..
                    } | Inst::LoadIndexed {
                        kind: LoadKind::I64,
                        ..
                    } | Inst::ParamRef {
                        kind: LoadKind::I64,
                        ..
                    } | Inst::Call { .. }
                        | Inst::CallExt { .. }
                        | Inst::CallIndirect { .. }
                )
            )
        };
        let unbounded = |t: &(Term, i64)| match t.0 {
            Term::Value(v) => t.1.unsigned_abs() == 1 && pointer(v),
            Term::Ext(..) => false,
            _ => true,
        };
        if g == 0 || diff.terms.iter().any(unbounded) {
            return false;
        }
        // A term of either side is read where that side executes; one both
        // name holds one value, inside both bounds.
        let term_bounds: Vec<(i128, i128)> = (diff.terms.iter())
            .map(|&(t, _)| {
                let in_a = a.form.terms.iter().any(|e| e.0 == t);
                let in_b = b.form.terms.iter().any(|e| e.0 == t);
                let mut r = value_range::UNIVERSE.bounds();
                if in_a {
                    r = meet(r, self.bounds(func, a.block, t));
                }
                if in_b {
                    r = meet(r, self.bounds(func, b.block, t));
                }
                r
            })
            .collect();
        if term_bounds.iter().any(|r| r.0 > r.1) {
            return true;
        }
        let mut paired = alloc::vec![false; diff.terms.len()];
        let mut span: Vec<(i64, (i128, i128))> = Vec::with_capacity(diff.terms.len());
        for p in 0..diff.terms.len() {
            if paired[p] {
                continue;
            }
            let (tp, kp) = diff.terms[p];
            let mut merged = false;
            if let Some(neg_kp) = kp.checked_neg() {
                for q in (p + 1)..diff.terms.len() {
                    if paired[q] || diff.terms[q].1 != neg_kp {
                        continue;
                    }
                    let tq = diff.terms[q].0;
                    if let Some(rel) =
                        self.iv_rel_diff(func, a, b, (tp, term_bounds[p]), (tq, term_bounds[q]))
                    {
                        paired[p] = true;
                        paired[q] = true;
                        span.push((kp, rel));
                        merged = true;
                        break;
                    }
                }
            }
            if !merged {
                span.push((kp, term_bounds[p]));
            }
        }
        !bounded_meets(diff.c, g, &span, lo, hi)
    }

    /// Lazily compute `(idom, block_of)` for relational IV dominance checks.
    fn dom_info(&mut self, func: &FunctionSsa) -> (&[BlockId], &[BlockId]) {
        let (idom, bof) = self.dom.get_or_insert_with(|| {
            let idom = crate::badc_codegen::ssa::mem2reg::dominators(func);
            let mut bof = alloc::vec![BlockId::MAX; func.insts.len()];
            for (b, blk) in func.blocks.iter().enumerate() {
                for v in blk.inst_range.clone() {
                    bof[v as usize] = b as BlockId;
                }
            }
            (idom.to_vec(), bof)
        });
        (idom, bof)
    }

    /// Bounds on `val(tp) - val(tq)` when one term is a non-wrapping monotonic
    /// loop induction variable initialized at a constant offset from the other.
    fn iv_rel_diff(
        &mut self,
        func: &FunctionSsa,
        a: &Access,
        b: &Access,
        (tp, rp): (Term, (i128, i128)),
        (tq, rq): (Term, (i128, i128)),
    ) -> Option<(i128, i128)> {
        let term_val = |t: Term| match t {
            Term::Value(v) | Term::Ext(v, _) => Some(v),
            _ => None,
        };
        let (vp, vq) = (term_val(tp)?, term_val(tq)?);
        if vp == vq {
            return None;
        }
        let block_for = |t: Term| -> Option<BlockId> {
            let in_a = a.form.terms.iter().any(|e| e.0 == t);
            let in_b = b.form.terms.iter().any(|e| e.0 == t);
            match (in_a, in_b) {
                (true, false) => Some(a.block),
                (false, true) => Some(b.block),
                (true, true) if a.block == b.block => Some(a.block),
                _ => None,
            }
        };
        let (bp, bq) = (block_for(tp)?, block_for(tq)?);
        if let Some(d) = self.ordered_iv_diff(func, (vp, tp, bp, rp), (vq, tq, bq, rq)) {
            return Some(d);
        }
        let (lo, hi) = self.ordered_iv_diff(func, (vq, tq, bq, rq), (vp, tp, bp, rp))?;
        Some((-hi, -lo))
    }

    /// Bounds on `v_iv - v_base` when `v_iv` is a 2-input loop-header `Phi`
    /// starting at `v_base + c` and stepping monotonically by `step` without
    /// wrapping, with `v_base` invariant in `v_iv`'s loop.
    fn ordered_iv_diff(
        &mut self,
        func: &FunctionSsa,
        (v_iv, t_iv, b_iv, r_iv): (ValueId, Term, BlockId, (i128, i128)),
        (v_base, t_base, b_base, r_base): (ValueId, Term, BlockId, (i128, i128)),
    ) -> Option<(i128, i128)> {
        let Inst::Phi { incoming, .. } = func.insts.get(v_iv as usize)? else {
            return None;
        };
        if incoming.len() != 2 {
            return None;
        }
        let dominates = |idom: &[BlockId], mut a: BlockId, mut b: BlockId| -> bool {
            let _ = &mut a;
            loop {
                if b == a {
                    return true;
                }
                if b == 0 {
                    return false;
                }
                let up = idom.get(b as usize).copied().unwrap_or(BlockId::MAX);
                if up == BlockId::MAX || up == b {
                    return false;
                }
                b = up;
            }
        };
        let (h, p_back, init, next) = {
            let (idom, bof) = self.dom_info(func);
            let h = *bof.get(v_iv as usize)?;
            let b_def_base = *bof.get(v_base as usize)?;
            if h == BlockId::MAX
                || b_def_base == BlockId::MAX
                || b_def_base == h
                || !dominates(idom, b_def_base, h)
                || !dominates(idom, h, b_iv)
            {
                return None;
            }
            let (p0, v0) = incoming[0];
            let (p1, v1) = incoming[1];
            match (dominates(idom, h, p0), dominates(idom, h, p1)) {
                (false, true) => (h, p1, v0, v1),
                (true, false) => (h, p0, v1, v0),
                _ => return None,
            }
        };
        let _ = h;
        let peel = |mut v: ValueId| -> ValueId {
            for _ in 0..MAX_DEPTH {
                match func.insts.get(v as usize) {
                    Some(&Inst::Copy {
                        value,
                        is_fp: false,
                    })
                    | Some(&Inst::Extend {
                        value, nsw: true, ..
                    }) => v = value,
                    _ => break,
                }
            }
            v
        };
        let step: i128 = match *func.insts.get(peel(next) as usize)? {
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            } if peel(lhs) == v_iv => i128::from(rhs_imm),
            Inst::BinopI {
                op: BinOp::Sub,
                lhs,
                rhs_imm,
            } if peel(lhs) == v_iv => -i128::from(rhs_imm),
            _ => return None,
        };
        if step == 0 {
            return None;
        }
        let c: i128 = match *func.insts.get(peel(init) as usize)? {
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            } if peel(lhs) == v_base => i128::from(rhs_imm),
            Inst::BinopI {
                op: BinOp::Sub,
                lhs,
                rhs_imm,
            } if peel(lhs) == v_base => -i128::from(rhs_imm),
            _ => return None,
        };
        if c == 0 || (step > 0) != (c > 0) {
            return None;
        }
        // If either term is an extension, verify the underlying value has
        // identical bounds (no wrap/truncation inside the extension width).
        if matches!(t_iv, Term::Ext(..)) && self.bounds(func, b_iv, Term::Value(v_iv)) != r_iv {
            return None;
        }
        if matches!(t_base, Term::Ext(..))
            && self.bounds(func, b_base, Term::Value(v_base)) != r_base
        {
            return None;
        }
        let r_back = self.bounds(func, p_back, Term::Value(v_iv));
        if step > 0 {
            if r_base.0 < i64::MIN as i128
                || r_base.1 > i64::MAX as i128 - c
                || r_back.0 < i64::MIN as i128
                || r_back.1 > i64::MAX as i128 - step
            {
                return None;
            }
            let hi = r_iv.1 - r_base.0;
            (c <= hi).then_some((c, hi))
        } else {
            if r_base.1 > i64::MAX as i128
                || r_base.0 < i64::MIN as i128 - c
                || r_back.1 > i64::MAX as i128
                || r_back.0 < i64::MIN as i128 - step
            {
                return None;
            }
            let lo = r_iv.0 - r_base.1;
            (lo <= c).then_some((lo, c))
        }
    }

    /// Whether every byte `a` covers lies in the object its base names, for
    /// every value its terms take where it executes: a file-scope object, or
    /// the one that each call passes for a parameter
    /// ([`FunctionSsa::param_objects`]).
    pub(crate) fn in_object(&mut self, func: &FunctionSsa, a: &Access) -> bool {
        let mut span: Vec<(i64, (i128, i128))> = Vec::new();
        let mut size = None;
        for &(t, k) in &a.form.terms {
            let object = match t {
                Term::Object(start) => (self.object_of(start)).map(|(start, end)| end - start),
                Term::Value(v) => param_object(func, v),
                _ => None,
            };
            match t {
                _ if k == 1 && size.is_none() && object.is_some() => size = object,
                Term::Value(_) | Term::Ext(..) => span.push((k, self.bounds(func, a.block, t))),
                _ => return false,
            }
        }
        let (Some(size), Some((lo, hi))) = (size, sum_bounds(a.form.c, &span)) else {
            return false;
        };
        lo >= 0 && hi + a.width as i128 <= i128::from(size)
    }

    pub(crate) fn sweep_rel(
        &self,
        func: &FunctionSsa,
        (ba, disp_a, block_a, write_a): (Base, i64, BlockId, bool),
        (bb, disp_b, block_b, write_b): (Base, i64, BlockId, bool),
    ) -> SweepRel {
        let peel = |base: Base, disp: i64| -> (Base, i128) {
            let mut off = i128::from(disp);
            let Base::Address(mut v) = base else {
                return (base, off);
            };
            for _ in 0..MAX_DEPTH {
                match func.insts.get(v as usize) {
                    Some(&Inst::Copy {
                        value,
                        is_fp: false,
                    }) => v = value,
                    Some(&Inst::BinopI {
                        op: BinOp::Add,
                        lhs,
                        rhs_imm,
                    }) => {
                        off += i128::from(rhs_imm);
                        v = lhs;
                    }
                    Some(&Inst::BinopI {
                        op: BinOp::Sub,
                        lhs,
                        rhs_imm,
                    }) => {
                        off -= i128::from(rhs_imm);
                        v = lhs;
                    }
                    Some(&Inst::LocalAddr(slot)) => return (Base::Slot(slot), off),
                    _ => break,
                }
            }
            (Base::Address(v), off)
        };
        let (ra, oa) = peel(ba, disp_a);
        let (rb, ob) = peel(bb, disp_b);
        if ra == rb {
            return SweepRel::SameObjectDiff(ob - oa);
        }
        let data = |v: ValueId| match func.insts.get(v as usize) {
            Some(&Inst::ImmData(k)) => Some(k),
            _ => None,
        };
        let bound = |v: ValueId| self.bound.get(v as usize).copied().unwrap_or(true);
        match (ra, rb) {
            (Base::Slot(sa), Base::Slot(sb)) if self.local_of(sa) == self.local_of(sb) => {
                return SweepRel::Unknown;
            }
            (Base::Slot(_), Base::Slot(_)) => return SweepRel::Disjoint,
            (Base::Slot(_), Base::Address(v)) | (Base::Address(v), Base::Slot(_)) => {
                if data(v).is_some() {
                    return SweepRel::Disjoint;
                }
            }
            (Base::Address(va), Base::Address(vb)) => {
                if let (Some(ka), Some(kb)) = (data(va), data(vb))
                    && !bound(va)
                    && !bound(vb)
                    && let (Some(obj_a), Some(obj_b)) = (self.object_of(ka), self.object_of(kb))
                {
                    return if obj_a != obj_b {
                        SweepRel::Disjoint
                    } else {
                        SweepRel::SameObjectDiff((i128::from(kb) + ob) - (i128::from(ka) + oa))
                    };
                }
            }
        }
        if (write_a || write_b) && !self.restrict_sets.is_empty() {
            let slice = |base, disp, block, is_write| match base {
                Base::Address(v) => self.slice(func, v, disp, 1, block, is_write),
                Base::Slot(slot) => self.slot_slice(slot, disp, 1, block),
            };
            let sa = slice(ba, disp_a, block_a, write_a);
            let sb = slice(bb, disp_b, block_b, write_b);
            if self.is_restrict_apart(func, &sa, &sb) || self.is_restrict_apart(func, &sb, &sa) {
                return SweepRel::Disjoint;
            }
        }
        SweepRel::Unknown
    }

    /// Whether `r`'s base address lies in an address-only `restrict` parameter
    /// closure `S_p` (C17 6.7.3.1p3-4) while `other` has an independent base
    /// and no term in `S_p`.
    fn is_restrict_apart(&self, func: &FunctionSsa, r: &Access, other: &Access) -> bool {
        let Some(r_addr) = r.base_addr else {
            return false;
        };
        let Some(&(p_idx, ref in_s)) = self
            .restrict_sets
            .iter()
            .find(|(_, s)| s.get(r_addr as usize).copied().unwrap_or(false))
        else {
            return false;
        };
        if other
            .base_addr
            .is_some_and(|oa| in_s.get(oa as usize).copied().unwrap_or(false))
        {
            return false;
        }
        let is_ptr_val = |v: ValueId| {
            matches!(
                func.insts.get(v as usize),
                Some(
                    Inst::Load {
                        kind: LoadKind::I64,
                        ..
                    } | Inst::LoadLocal {
                        kind: LoadKind::I64,
                        ..
                    } | Inst::LoadIndexed {
                        kind: LoadKind::I64,
                        ..
                    } | Inst::ParamRef {
                        kind: LoadKind::I64,
                        ..
                    } | Inst::Call { .. }
                        | Inst::CallExt { .. }
                        | Inst::CallIndirect { .. }
                )
            )
        };
        let in_other_restrict = |v: ValueId| {
            self.restrict_sets.iter().any(|&(q_idx, ref sq)| {
                q_idx != p_idx && sq.get(v as usize).copied().unwrap_or(false)
            })
        };
        let mut has_other_base = false;
        for &(t, k) in &other.form.terms {
            match t {
                Term::Object(_) | Term::DataAt(_) | Term::Slot(_) => {
                    if k != 1 || has_other_base {
                        return false;
                    }
                    has_other_base = true;
                }
                Term::Value(v) if is_ptr_val(v) || in_other_restrict(v) => {
                    if in_s.get(v as usize).copied().unwrap_or(false) || k != 1 || has_other_base {
                        return false;
                    }
                    let valid_base = match func.insts.get(v as usize) {
                        Some(&Inst::ParamRef {
                            idx,
                            kind: LoadKind::I64,
                        }) => idx != p_idx,
                        _ => in_other_restrict(v),
                    };
                    if !valid_base {
                        return false;
                    }
                    has_other_base = true;
                }
                Term::Value(u) | Term::Ext(u, _) => {
                    if in_s.get(u as usize).copied().unwrap_or(false) {
                        return false;
                    }
                }
            }
        }
        has_other_base
    }
}

/// For each `restrict`-qualified pointer parameter `p` whose derived values in
/// `func` never escape, compare, or cancel (every value derived from `p` has
/// the runtime form `p + delta` and feeds only memory address operands), build
/// the boolean membership mask of `p`'s address-only closure `S_p`.
fn build_restrict_sets(func: &FunctionSsa) -> Vec<(u32, Vec<bool>)> {
    let mut mask = func.restrict_params;
    if mask == 0 {
        return Vec::new();
    }
    let n = func.insts.len();
    let mut out = Vec::new();
    while mask != 0 {
        let p_idx = mask.trailing_zeros();
        mask &= mask - 1;
        let mut in_s = alloc::vec![false; n];
        let mut any_seed = false;
        for (v, inst) in func.insts.iter().enumerate() {
            if matches!(
                *inst,
                Inst::ParamRef {
                    idx,
                    kind: LoadKind::I64,
                } if idx == p_idx
            ) {
                in_s[v] = true;
                any_seed = true;
            }
        }
        if !any_seed {
            continue;
        }
        loop {
            let mut changed = false;
            for (u, inst) in func.insts.iter().enumerate() {
                if in_s[u]
                    || matches!(
                        inst,
                        Inst::Load { .. }
                            | Inst::LoadIndexed { .. }
                            | Inst::Store { .. }
                            | Inst::StoreIndexed { .. }
                    )
                {
                    continue;
                }
                let mut touches = false;
                inst.for_each_operand(|op| {
                    if op != NO_VALUE && in_s.get(op as usize).copied().unwrap_or(false) {
                        touches = true;
                    }
                });
                if touches {
                    in_s[u] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        let is_s = |v: ValueId| v != NO_VALUE && in_s.get(v as usize).copied().unwrap_or(false);
        let mut valid = true;
        for (u, inst) in func.insts.iter().enumerate() {
            let ok = if in_s[u] {
                match *inst {
                    Inst::ParamRef {
                        idx,
                        kind: LoadKind::I64,
                    } => idx == p_idx,
                    Inst::Copy {
                        value,
                        is_fp: false,
                    } => is_s(value),
                    Inst::BinopI {
                        op: BinOp::Add | BinOp::Sub,
                        lhs,
                        ..
                    } => is_s(lhs),
                    Inst::Binop {
                        op: BinOp::Add,
                        lhs,
                        rhs,
                    } => is_s(lhs) ^ is_s(rhs),
                    Inst::Binop {
                        op: BinOp::Sub,
                        lhs,
                        rhs,
                    } => is_s(lhs) && !is_s(rhs),
                    Inst::ShiftOp {
                        op: BinOp::Add | BinOp::Sub,
                        lhs,
                        rhs,
                        shift: BinOp::Shl,
                        ..
                    } => is_s(lhs) && !is_s(rhs),
                    Inst::MulAdd { a, b, c, .. } => is_s(c) && !is_s(a) && !is_s(b),
                    Inst::Phi {
                        ref incoming,
                        kind: LoadKind::I64,
                    } => !incoming.is_empty() && incoming.iter().all(|&(_, inc)| is_s(inc)),
                    _ => false,
                }
            } else {
                match *inst {
                    Inst::Load { .. } => true,
                    Inst::Store { value, .. } => !is_s(value),
                    Inst::LoadIndexed { index, .. } => !is_s(index),
                    Inst::StoreIndexed { index, value, .. } => !is_s(index) && !is_s(value),
                    _ => true,
                }
            };
            if !ok {
                valid = false;
                break;
            }
        }
        if valid {
            for blk in &func.blocks {
                let mut term_bad = false;
                if !matches!(blk.terminator, Terminator::Return(_)) {
                    blk.terminator.for_each_operand(|op| {
                        if is_s(op) {
                            term_bad = true;
                        }
                    });
                }
                if term_bad {
                    valid = false;
                    break;
                }
            }
        }
        if valid {
            out.push((p_idx, in_s));
        }
    }
    out
}

/// The product of two forms one of which is a constant.
fn product(a: Form, b: Form) -> Option<Form> {
    match (a.terms.is_empty(), b.terms.is_empty()) {
        (true, _) => Some(b.scale(a.c)),
        (_, true) => Some(a.scale(b.c)),
        _ => None,
    }
}

fn meet(a: (i128, i128), b: (i128, i128)) -> (i128, i128) {
    (a.0.max(b.0), a.1.min(b.1))
}

fn gcd(a: u128, b: u128) -> u128 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Bounds on `c + sum(k * x)`, each `x` within its bounds, or `None` past
/// what `i128` holds.
fn sum_bounds(c: i64, span: &[(i64, (i128, i128))]) -> Option<(i128, i128)> {
    let (mut lo, mut hi) = (c as i128, c as i128);
    for &(k, (xl, xh)) in span {
        let (p, q) = ((k as i128).checked_mul(xl)?, (k as i128).checked_mul(xh)?);
        lo = lo.checked_add(p.min(q))?;
        hi = hi.checked_add(p.max(q))?;
    }
    Some((lo, hi))
}

/// Whether some `t` in `[lo, hi]` is `c` modulo `m`, a power of two up to
/// 2^64; `m == 0` stands for 2^64, the register's own modulus.
fn residue_meets(c: i64, m: u128, lo: i128, hi: i128) -> bool {
    let m = if m == 0 { 1i128 << 64 } else { m as i128 };
    let t = lo + (c as i128 - lo).rem_euclid(m);
    t <= hi
}

/// Whether `e = c + sum(k * x)`, each `x` within its bounds, can lie in
/// `[lo, hi]` modulo 2^64. `e` is `c` modulo `g`, the coefficients' gcd;
/// a span of 2^64 or more says no more than [`residue_meets`] does.
fn bounded_meets(c: i64, g: u128, span: &[(i64, (i128, i128))], lo: i128, hi: i128) -> bool {
    const WRAP: i128 = 1 << 64;
    let Some((elo, ehi)) = sum_bounds(c, span).filter(|&(l, h)| h - l < WRAP) else {
        return true;
    };
    let g = g as i128;
    let first = (elo - hi).div_euclid(WRAP);
    let last = (ehi - lo).div_euclid(WRAP) + 1;
    (first..=last).any(|m| {
        let s_lo = elo.max(lo + m * WRAP);
        let s_hi = ehi.min(hi + m * WRAP);
        s_lo <= s_hi && s_lo + (c as i128 - s_lo).rem_euclid(g) <= s_hi
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{AsmBlock, Block, LoadKind, MemOrder, StoreKind, Terminator};
    use crate::badc_codegen::op::Intrinsic;

    fn func(insts: Vec<Inst>) -> FunctionSsa {
        let n = insts.len() as u32;
        FunctionSsa {
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n as usize],
            f32_values: alloc::vec![false; n as usize].into(),
            insts: insts.into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(Some(0)),
            }]
            .into(),
            ..Default::default()
        }
    }

    fn param(idx: u32) -> Inst {
        Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        }
    }

    fn load(addr: ValueId, disp: i32) -> Inst {
        Inst::Load {
            addr,
            disp,
            kind: LoadKind::I64,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }

    fn store(addr: ValueId, disp: i32, kind: StoreKind) -> Inst {
        Inst::Store {
            addr,
            disp,
            value: 0,
            kind,
            volatile: false,
            align: 0,
            pc_rel: false,
        }
    }

    fn binop_i(op: BinOp, lhs: ValueId, rhs_imm: i64) -> Inst {
        Inst::BinopI { op, lhs, rhs_imm }
    }

    fn add(lhs: ValueId, rhs: ValueId) -> Inst {
        Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        }
    }

    fn apart(f: &FunctionSsa, a: ValueId, b: ValueId) -> bool {
        let mut q = Alias::new(f, &[]);
        let (x, y) = (q.access(f, a, 0).unwrap(), q.access(f, b, 0).unwrap());
        q.disjoint(f, &x, &y) && q.disjoint(f, &y, &x)
    }

    #[test]
    fn a_dynamic_stack_subscript_is_disjoint_from_static_storage() {
        let f = func(alloc::vec![
            Inst::LocalAddr(-8),
            Inst::ImmData(80),
            param(0),
            binop_i(BinOp::And, 2, 7),
            add(0, 3),
            add(1, 3),
            add(1, 2),
            load(4, 0),
            load(5, 0),
            load(6, 0),
        ]);
        assert!(apart(&f, 7, 8));
        assert!(!apart(&f, 7, 9));
    }

    /// One base compares offsets; two unrelated bases may always meet.
    #[test]
    fn one_base_compares_offsets_and_two_bases_meet() {
        let f = func(alloc::vec![
            param(0),
            param(1),
            load(0, 0),
            store(0, 8, StoreKind::I64),
            store(0, 4, StoreKind::I32),
            store(1, 64, StoreKind::I64),
            binop_i(BinOp::Add, 0, 16),
            load(6, -8),
        ]);
        assert!(apart(&f, 2, 3));
        assert!(!apart(&f, 2, 4));
        assert!(!apart(&f, 2, 5));
        assert!(!apart(&f, 7, 3));
        assert!(apart(&f, 7, 4));
    }

    /// Unbounded rows of 64 bytes keep fields apart, of 56 bytes do not.
    #[test]
    fn a_power_of_two_stride_needs_no_bounds_and_another_stride_does() {
        let rows = |op: BinOp, k: i64| {
            func(alloc::vec![
                param(0),
                param(1),
                param(2),
                binop_i(op, 1, k),
                add(0, 3),
                binop_i(op, 2, k),
                add(0, 5),
                load(4, 0),
                store(6, 24, StoreKind::I64),
                store(6, 4, StoreKind::I32),
            ])
        };
        let f = rows(BinOp::Shl, 6);
        assert!(apart(&f, 7, 8));
        assert!(!apart(&f, 7, 9));
        let f = rows(BinOp::Mul, 56);
        assert!(!apart(&f, 7, 8));
    }

    /// Bounded rows of 56 bytes keep fields apart, not the next row's.
    #[test]
    fn bounded_rows_of_another_stride_keep_fields_apart() {
        let f = func(alloc::vec![
            param(0),
            param(1),
            param(2),
            binop_i(BinOp::And, 1, 7),
            binop_i(BinOp::And, 2, 7),
            binop_i(BinOp::Mul, 3, 56),
            add(0, 5),
            binop_i(BinOp::Mul, 4, 56),
            add(0, 7),
            load(6, 0),
            store(8, 24, StoreKind::I64),
            store(8, 56, StoreKind::I64),
        ]);
        assert!(apart(&f, 9, 10));
        assert!(!apart(&f, 9, 11));
    }

    /// An indexed store covers what its index, as the access reads it, reaches.
    #[test]
    fn an_indexed_store_covers_what_its_index_reaches() {
        let indexed = |index, index_ext| Inst::StoreIndexed {
            base: 0,
            index,
            index_ext,
            scale: 4,
            disp: 0,
            value: 0,
            kind: StoreKind::I32,
            abs_base: false,
        };
        let f = func(alloc::vec![
            param(0),
            param(1),
            binop_i(BinOp::And, 1, 7),
            load(0, 64),
            indexed(2, IndexExt::Sxtw),
            indexed(2, IndexExt::None),
            indexed(1, IndexExt::Uxtw),
            load(0, 28),
        ]);
        assert!(apart(&f, 3, 4));
        assert!(apart(&f, 3, 5));
        assert!(!apart(&f, 3, 6));
        assert!(!apart(&f, 7, 4));
        let q = Alias::new(&f, &[]);
        assert!(matches!(q.effect(&f, 4, 0), Effect::Write(_)));
    }

    /// A marked extension is the identity; an unmarked one is opaque.
    #[test]
    fn a_marked_extension_keeps_an_even_index_even() {
        let even = |nsw| {
            func(alloc::vec![
                param(0),
                param(1),
                binop_i(BinOp::Shl, 1, 1),
                Inst::Extend {
                    value: 2,
                    kind: LoadKind::I32,
                    nsw,
                },
                binop_i(BinOp::Shl, 3, 3),
                add(0, 4),
                store(5, 0, StoreKind::I64),
                load(0, 8),
            ])
        };
        assert!(apart(&even(true), 6, 7));
        assert!(!apart(&even(false), 6, 7));
    }

    /// A difference past the signed range wraps onto the window.
    #[test]
    fn a_difference_wraps_onto_the_window() {
        let k = i64::MAX;
        assert!(bounded_meets(k, k as u128, &[(k, (1, 1))], -7, 7));
        assert!(!bounded_meets(0, 16, &[(16, (-4, 4))], 4, 11));
        assert!(!residue_meets(-8, 16, -7, 7));
        assert!(residue_meets(-8, 8, -7, 7));
    }

    /// The object holds the access's last byte for every index value.
    #[test]
    fn an_access_in_its_object_holds_its_width() {
        let f = func(alloc::vec![
            Inst::ImmData(80),
            param(0),
            binop_i(BinOp::And, 1, 3),
            binop_i(BinOp::Mul, 2, 56),
            add(0, 3),
            load(4, 8),
            binop_i(BinOp::Mul, 1, 56),
            add(0, 6),
            load(7, 8),
        ]);
        let fits = |end: i64, v: ValueId| {
            let objects = [(0, 80), (80, end)];
            let mut q = Alias::new(&f, &objects);
            let a = q.access(&f, v, 0).unwrap();
            q.in_object(&f, &a)
        };
        assert!(fits(80 + 3 * 56 + 16, 5));
        assert!(!fits(80 + 3 * 56 + 15, 5));
        assert!(!fits(i64::MAX, 8));
        let mut q = Alias::new(&f, &[]);
        let a = q.access(&f, 5, 0).unwrap();
        assert!(!q.in_object(&f, &a));
    }

    /// A local object is not what a parameter points to. A sum of two
    /// parameters may have either as its pointer, and one that is read from
    /// memory may point anywhere.
    #[test]
    fn a_parameter_points_to_no_local_object() {
        let f = func(alloc::vec![
            param(0),
            param(1),
            Inst::LocalAddr(-4),
            store(2, 8, StoreKind::I64),
            load(0, 8),
            add(0, 1),
            load(5, 0),
            load(4, 0),
            Inst::LocalAddr(2),
            store(8, 0, StoreKind::I64),
        ]);
        assert!(apart(&f, 3, 4));
        assert!(!apart(&f, 3, 6) && !apart(&f, 3, 7) && !apart(&f, 9, 4));
    }

    /// An address with subscripts stays in its local object. Objects that
    /// share cells may meet, as may members of the over-aligned region that
    /// share bytes of it, and so may a local object and one behind a pointer
    /// from memory.
    #[test]
    fn two_local_objects_are_apart_unless_they_share_storage() {
        let mut f = func(alloc::vec![
            param(0),
            binop_i(BinOp::And, 0, 7),
            binop_i(BinOp::Shl, 1, 3),
            Inst::LocalAddr(-8),
            Inst::LocalAddr(-4),
            Inst::LocalAddr(-3),
            add(3, 2),
            add(4, 2),
            store(6, 0, StoreKind::I64),
            load(7, 0),
            load(5, 0),
            load(0, 0),
            load(11, 0),
        ]);
        f.multi_cell_slots = alloc::vec![(-8, 4), (-4, 4)];
        assert!(apart(&f, 8, 9));
        assert!(apart(&f, 8, 10));
        assert!(!apart(&f, 8, 12));
        let q = Alias::new(&f, &[]);
        let of = |v| q.storage(&f, &q.access(&f, v, 0).unwrap());
        assert_eq!([9, 10].map(of), [Storage::Local(-4); 2]);
        f.multi_cell_slots = alloc::vec![(-8, 6), (-4, 4)];
        assert!(!apart(&f, 8, 9));
        // The slots of members of the region name bytes that they do not hold.
        f.multi_cell_slots.clear();
        let member = |slot, off| crate::badc_codegen::ir::RegionMember {
            slot,
            off,
            align: 64,
            size: 64,
        };
        f.over_aligned = alloc::vec![member(-8, 0), member(-4, 64)].into();
        assert!(apart(&f, 8, 9));
        f.over_aligned = alloc::vec![member(-8, 0), member(-4, 0)].into();
        assert!(!apart(&f, 8, 9));
    }

    /// Offsets compare within one object; two objects may always meet.
    #[test]
    fn data_offsets_compare_within_one_object_only() {
        let f = func(alloc::vec![
            Inst::ImmData(80),
            Inst::ImmData(104),
            Inst::ImmData(200),
            load(0, 0),
            store(1, 0, StoreKind::I64),
            store(1, -24, StoreKind::I64),
            store(2, 0, StoreKind::I64),
        ]);
        let objects = [(80, 136), (136, 300)];
        let mut q = Alias::new(&f, &objects);
        let x = q.access(&f, 3, 0).unwrap();
        let w: Vec<Access> = (4..7).map(|v| q.access(&f, v, 0).unwrap()).collect();
        assert!(q.disjoint(&f, &x, &w[0]));
        assert!(!q.disjoint(&f, &x, &w[1]));
        assert!(!q.disjoint(&f, &x, &w[2]));
    }

    /// Volatile, atomic, fence, setjmp, asm, block and unlisted intrinsic
    /// effects are unknown; one-instruction floating intrinsics are none.
    #[test]
    fn effects_are_unknown_unless_listed() {
        let intrinsic = |k: Intrinsic| Inst::Intrinsic {
            kind: k as i64,
            args: alloc::vec![0],
        };
        let asm = |clobber_memory| Inst::InlineAsm {
            asm: alloc::boxed::Box::new(AsmBlock {
                template: Vec::new(),
                operands: Vec::new(),
                clobber_regs: 0,
                clobber_fp_regs: 0,
                late_clobbers: (0, 0),
                clobber_memory,
                basic: false,
                volatile: true,
            }),
            args: Vec::new(),
        };
        let unknown = alloc::vec![
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: true,
                align: 0,
                pc_rel: false,
            },
            Inst::Store {
                addr: 0,
                disp: 0,
                value: 0,
                kind: StoreKind::I64,
                volatile: true,
                align: 0,
                pc_rel: false,
            },
            Inst::SegLoad {
                addr: 0,
                kind: LoadKind::I64,
                volatile: true,
                seg: crate::badc_codegen::ir::AsmSeg::Gs,
                pc_rel: false,
            },
            Inst::AtomicLoad {
                addr: 0,
                width: 8,
                order: MemOrder::Relaxed,
            },
            Inst::AtomicStore {
                addr: 0,
                value: 0,
                width: 8,
                order: MemOrder::Relaxed,
            },
            intrinsic(Intrinsic::AtomicThreadFence),
            intrinsic(Intrinsic::AtomicSignalFence),
            intrinsic(Intrinsic::AtomicAcquireFence),
            intrinsic(Intrinsic::AtomicReleaseFence),
            intrinsic(Intrinsic::SetjmpAArch64),
            intrinsic(Intrinsic::LongjmpAArch64),
            intrinsic(Intrinsic::Popcount),
            intrinsic(Intrinsic::CpuRelax),
            asm(false),
            asm(true),
            Inst::Mzero {
                dst: 0,
                size: 8,
                align: 8,
            },
            Inst::Mcpy {
                dst: 0,
                src: 0,
                size: 8,
                align: 8,
            },
            Inst::LifetimeEnd(-2),
            Inst::AllocaInit(0),
        ];
        let none = [
            Intrinsic::Sqrt,
            Intrinsic::Sqrtf,
            Intrinsic::Fabs,
            Intrinsic::Fabsf,
            Intrinsic::Floor,
            Intrinsic::Floorf,
            Intrinsic::Ceil,
            Intrinsic::Ceilf,
            Intrinsic::Trunc,
            Intrinsic::Truncf,
        ];
        let n_unknown = unknown.len() as ValueId;
        let mut insts = alloc::vec![param(0)];
        insts.extend(unknown);
        insts.extend(none.iter().map(|&k| intrinsic(k)));
        insts.push(load(0, 0));
        insts.push(Inst::SegLoad {
            addr: 0,
            kind: LoadKind::I64,
            volatile: false,
            seg: crate::badc_codegen::ir::AsmSeg::Gs,
            pc_rel: false,
        });
        let f = func(insts);
        let q = Alias::new(&f, &[]);
        for v in 1..=n_unknown {
            assert!(
                matches!(q.effect(&f, v, 0), Effect::Unknown),
                "{:?}",
                f.insts[v as usize]
            );
        }
        for v in n_unknown + 1..f.insts.len() as ValueId {
            assert!(
                matches!(q.effect(&f, v, 0), Effect::None),
                "{:?}",
                f.insts[v as usize]
            );
        }
    }

    /// A `restrict`-qualified pointer parameter is disjoint from another
    /// parameter, a file-scope object, and a frame slot, provided the other
    /// address's index terms do not depend on the `restrict` parameter.
    #[test]
    fn restrict_pointer_parameters_disambiguate_independent_bases() {
        let mut f = func(alloc::vec![
            param(0), // 0: a (restrict)
            param(1), // 1: b
            Inst::ParamRef {
                // 2: i
                idx: 2,
                kind: LoadKind::I32,
            },
            binop_i(BinOp::Shl, 2, 3), // 3: i * 8
            add(0, 3),                 // 4: a + i*8
            add(1, 3),                 // 5: b + i*8
            Inst::Store {
                // 6: a[i] = i
                addr: 4,
                disp: 0,
                value: 2,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
            load(5, 0),          // 7: b[i]
            Inst::ImmData(80),   // 8: &glob
            load(8, 0),          // 9: glob
            Inst::LocalAddr(-2), // 10: &slot
            load(10, 0),         // 11: slot
            // Derived expression `b + (a - b)` DOES depend on `a`:
            Inst::Binop {
                // 12: a - b
                op: BinOp::Sub,
                lhs: 0,
                rhs: 1,
            },
            add(1, 12),  // 13: b + (a - b)
            load(13, 0), // 14: *(b + (a - b))
        ]);
        // Without `restrict`, `a[i]` and `b[i]` may alias.
        assert!(!apart(&f, 6, 7));
        // Mark parameter 0 (`a`) as `restrict`.
        f.restrict_params = 1 << 0;
        assert!(apart(&f, 6, 7));
        assert!(apart(&f, 6, 9));
        assert!(apart(&f, 6, 11));
        assert!(!apart(&f, 6, 14));
        // C17 6.7.3.1p4: two read-only accesses may alias even under `restrict`.
        assert!(!apart(&f, 7, 14));

        // If `p` is compared (`p == q`) or canceled (`b - p`), `p` is not
        // address-only, so `restrict` disambiguation declines conservatively.
        let mut f_cmp = func(alloc::vec![
            param(0), // 0: p (restrict)
            param(1), // 1: q
            Inst::Binop {
                op: BinOp::Eq,
                lhs: 0,
                rhs: 1,
            },
            store(0, 0, StoreKind::I64), // 3: *p = ...
            load(1, 0),                  // 4: *q
        ]);
        f_cmp.restrict_params = 1 << 0;
        assert!(!apart(&f_cmp, 3, 4));

        let mut f_cancel = func(alloc::vec![
            param(0), // 0: p (restrict)
            param(1), // 1: g
            Inst::Binop {
                op: BinOp::Sub,
                lhs: 1,
                rhs: 0,
            }, // 2: g - p
            add(0, 2), // 3: p + (g - p)
            store(1, 0, StoreKind::I64), // 4: *g = ...
            store(3, 0, StoreKind::I64), // 5: *(p + (g - p)) = ...
        ]);
        f_cancel.restrict_params = 1 << 0;
        assert!(!apart(&f_cancel, 4, 5));
    }

    #[test]
    fn triangular_loop_iv_pair_is_disjoint() {
        // for (int i = 0; i < 5; i++)
        //   for (int j = i + 1; j < 5; j++)
        //     b[i].f vs b[j].f  (stride 56, same field offset 24)
        let f = FunctionSsa {
            blocks: alloc::vec![
                Block {
                    start_pc: 0,
                    inst_range: 0..2,
                    terminator: Terminator::Jmp(1),
                    term_src: Default::default(),
                },
                Block {
                    start_pc: 1,
                    inst_range: 2..5,
                    terminator: Terminator::Bnz {
                        cond: 4,
                        target: 2,
                        fall_through: 3,
                    },
                    term_src: Default::default(),
                },
                Block {
                    start_pc: 2,
                    inst_range: 5..12,
                    terminator: Terminator::Bnz {
                        cond: 11,
                        target: 2,
                        fall_through: 3,
                    },
                    term_src: Default::default(),
                },
                Block {
                    start_pc: 3,
                    inst_range: 12..14,
                    terminator: Terminator::Bnz {
                        cond: 13,
                        target: 1,
                        fall_through: 4,
                    },
                    term_src: Default::default(),
                },
                Block {
                    start_pc: 4,
                    inst_range: 14..14,
                    terminator: Terminator::Return(None),
                    term_src: Default::default(),
                },
            ]
            .into(),
            insts: alloc::vec![
                param(0),     // 0: b
                Inst::Imm(0), // 1: 0
                Inst::Phi {
                    // 2: i
                    incoming: alloc::vec![(0, 1), (3, 12)],
                    kind: LoadKind::I64,
                },
                binop_i(BinOp::Add, 2, 1), // 3: j0 = i + 1
                binop_i(BinOp::Lt, 3, 5),  // 4: j0 < 5
                Inst::Phi {
                    // 5: j
                    incoming: alloc::vec![(1, 3), (2, 10)],
                    kind: LoadKind::I64,
                },
                binop_i(BinOp::Mul, 2, 56), // 6: i * 56
                add(0, 6),                  // 7: &b[i]
                binop_i(BinOp::Mul, 5, 56), // 8: j * 56
                add(0, 8),                  // 9: &b[j]
                binop_i(BinOp::Add, 5, 1),  // 10: j + 1
                binop_i(BinOp::Lt, 10, 5),  // 11: j + 1 < 5
                binop_i(BinOp::Add, 2, 1),  // 12: i + 1
                binop_i(BinOp::Lt, 12, 5),  // 13: i + 1 < 5
            ]
            .into(),
            inst_src: alloc::vec![Default::default(); 14],
            f32_values: alloc::vec![false; 14].into(),
            ..FunctionSsa::default()
        };
        let mut alias = Alias::new(&f, &[]);
        let ai = alias.slice(&f, 7, 24, 8, 2, true);
        let aj = alias.slice(&f, 9, 24, 8, 2, true);
        assert!(alias.disjoint(&f, &ai, &aj));
    }

    /// A store through a phi writes at the distance of each way to the phi, and
    /// at any where a loop steps the address.
    #[test]
    fn a_summary_covers_each_iteration_that_steps_a_pointer() {
        let phi = |of: &[ValueId]| Inst::Phi {
            incoming: (0..).zip(of.iter().copied()).collect(),
            kind: LoadKind::I64,
        };
        let by = |lhs, k: i64| binop_i(BinOp::Add, lhs, k);
        let ranges = |of: &[(i64, i64)]| ParamWrite::Ranges(of.to_vec());
        for (what, insts, at, written) in [
            // Phi 1 starts at the parameter, and its next value is 2.
            ("up", vec![phi(&[0, 2]), by(1, 4)], 1, ParamWrite::Any),
            ("down", vec![phi(&[0, 2]), by(1, -4)], 1, ParamWrite::Any),
            (
                "by a subtraction",
                vec![phi(&[0, 2]), binop_i(BinOp::Sub, 1, 4)],
                2,
                ParamWrite::Any,
            ),
            // Phi 1 is the outer loop's and phi 2 the inner one's.
            (
                "in the inner loop",
                vec![phi(&[0, 2]), phi(&[1, 3]), by(2, 4)],
                2,
                ParamWrite::Any,
            ),
            (
                "around the inner loop",
                vec![phi(&[0, 4]), phi(&[1, 2]), by(2, 8), by(1, 4)],
                3,
                ParamWrite::Any,
            ),
            // The loop swaps two pointers, and steps one of them or none.
            (
                "from one phi to the other",
                vec![by(0, 16), phi(&[0, 3]), phi(&[1, 4]), by(2, 4)],
                3,
                ParamWrite::Any,
            ),
            (
                "none, swapped",
                vec![by(0, 16), phi(&[0, 3]), phi(&[1, 2])],
                2,
                ranges(&[(0, 4), (16, 20)]),
            ),
            (
                "none, one of two",
                vec![by(0, 8), phi(&[0, 1])],
                2,
                ranges(&[(0, 4), (8, 12)]),
            ),
            (
                "none, the same",
                vec![phi(&[0, 2]), by(1, 0)],
                2,
                ranges(&[(0, 4)]),
            ),
        ] {
            let mut insts = [vec![param(0)], insts].concat();
            insts.push(store(at, 0, StoreKind::I32));
            let mut callee = func(insts);
            (callee.ent_pc, callee.n_params) = (10, 1);
            // The same through a call, 32 bytes on.
            let mut through = func(vec![
                param(0),
                by(0, 32),
                Inst::Call {
                    target_pc: 10,
                    call: alloc::boxed::Box::new(crate::badc_codegen::ir::CallOperands {
                        args: vec![1],
                        fixed_args: 1,
                        ..Default::default()
                    }),
                },
            ]);
            (through.ent_pc, through.n_params) = (20, 1);
            let sums = CallSummaries::compute_unit(&[callee, through], &[]);
            let moved = match &written {
                ParamWrite::Ranges(of) => {
                    ranges(&of.iter().map(|r| (r.0 + 32, r.1 + 32)).collect::<Vec<_>>())
                }
                any => any.clone(),
            };
            for (entry, written) in [(10, written), (20, moved)] {
                let sum = sums.for_call(entry, None).unwrap();
                assert!(!sum.any_mem, "{what}");
                assert_eq!(sum.param_writes, [written], "{what}, {entry}");
            }
        }
    }

    #[test]
    fn call_summaries_track_disjoint_fields_transitivity_and_pointer_chasing() {
        use crate::badc_codegen::ir::CallOperands;
        let call_op = |args: Vec<ValueId>| -> alloc::boxed::Box<CallOperands> {
            let n = args.len();
            alloc::boxed::Box::new(CallOperands {
                args,
                fixed_args: n,
                callee_variadic: false,
                fp_return: false,
                fp_arg_mask: Default::default(),
                low_word_args: 0,
                arg_widths: Default::default(),
                callee_conv: crate::badc_codegen::target::CallConv::Target,
                arg_aggs: Default::default(),
                ret_agg: None,
                ret_slot_local: 0,
                parts: Vec::new(),
                pack: false,
                extra_arg_widths: Default::default(),
                ret_type_tag: None,
                must_tail: false,
                on_panic: Default::default(),
                cells_around: 0,
            })
        };
        let mut f_ro = func(alloc::vec![
            param(0),
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
        ]);
        f_ro.ent_pc = 10;
        f_ro.n_params = 1;
        let mut f_w8 = func(alloc::vec![
            param(0),
            Inst::Imm(7),
            Inst::Store {
                addr: 0,
                disp: 8,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
        ]);
        f_w8.ent_pc = 20;
        f_w8.n_params = 1;
        let mut f_trans = func(alloc::vec![
            param(0),
            binop_i(BinOp::Add, 0, 8),
            Inst::Call {
                target_pc: 20,
                call: call_op(alloc::vec![1]),
            },
        ]);
        f_trans.ent_pc = 30;
        f_trans.n_params = 1;
        let mut f_chase = func(alloc::vec![
            param(0),
            Inst::ImmData(0),
            Inst::Load {
                addr: 1,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
            add(2, 0),
            Inst::Imm(1),
            Inst::Store {
                addr: 3,
                disp: 0,
                value: 4,
                kind: StoreKind::I8,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
        ]);
        f_chase.ent_pc = 40;
        f_chase.n_params = 1;
        let mut caller = func(alloc::vec![
            param(0),
            Inst::Call {
                target_pc: 10,
                call: call_op(alloc::vec![0]),
            },
            Inst::Call {
                target_pc: 20,
                call: call_op(alloc::vec![0]),
            },
            Inst::Call {
                target_pc: 30,
                call: call_op(alloc::vec![0]),
            },
            Inst::Call {
                target_pc: 40,
                call: call_op(alloc::vec![0]),
            },
            Inst::Load {
                addr: 0,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
            Inst::Load {
                addr: 0,
                disp: 8,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
            Inst::Load {
                addr: 0,
                disp: 16,
                kind: LoadKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
        ]);
        caller.ent_pc = 50;
        caller.n_params = 1;

        let funcs = [f_ro, f_w8, f_trans, f_chase, caller];
        let sums = CallSummaries::compute_unit(&funcs, &[(0, 8)]);
        assert!(sums.for_call(10, None).unwrap().is_read_only());
        assert!(sums.for_call(40, None).unwrap().any_mem);

        let caller = &funcs[4];
        let mut alias = Alias::with_summaries(caller, &[(0, 8)], &sums);
        assert!(matches!(alias.effect(caller, 1, 0), Effect::None));
        assert!(matches!(alias.effect(caller, 2, 0), Effect::Call(2, 0)));
        assert!(matches!(alias.effect(caller, 3, 0), Effect::Call(3, 0)));
        assert!(matches!(alias.effect(caller, 4, 0), Effect::Unknown));

        let acc0 = alias.access(caller, 5, 0).unwrap();
        let acc8 = alias.access(caller, 6, 0).unwrap();
        let acc16 = alias.access(caller, 7, 0).unwrap();
        let e2 = alias.effect(caller, 2, 0);
        let e3 = alias.effect(caller, 3, 0);
        assert!(alias.effect_disjoint(caller, &acc0, &e2));
        assert!(!alias.effect_disjoint(caller, &acc8, &e2));
        assert!(alias.effect_disjoint(caller, &acc0, &e3));
        assert!(alias.effect_disjoint(caller, &acc8, &e3));
        assert!(!alias.effect_disjoint(caller, &acc16, &e3));
    }
}
