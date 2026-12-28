//! Pass by value what a function only reads through a pointer.
//!
//! Where a parameter holds an address, and all that the function does with it
//! is to read one scalar there, the calls pass the scalar. No pointer reaches
//! the caller's object then, so it can live in a register, and a constant is
//! one for the passes that follow. An argument that the function does not read
//! is not formed at all.
//!
//! Every call has to be in sight, as for [`super::ipa_const_param`]. The read
//! moves from the function to its calls under two conditions:
//!
//! - It gives the same value there: nothing on a way from the entry to the read
//!   writes the scalar, or the parameter is `restrict`. An object that is read
//!   through such a parameter is modified through it alone (C17 6.7.3.1p4), and
//!   this one is not.
//! - It can be made there: the function makes it on each path, ahead of anything
//!   that can end the path, or the address at each call is that of an object
//!   which holds the scalar, by what is passed or by the rules of the source
//!   language ([`FunctionSsa::param_objects`]).
//!
//! A function that passes the address on, to itself or to another, passes the
//! value on, if that one takes the value too.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use super::byteload::resolve_base_offset;
use super::const_global_fold::{ConstData, fold_loads};
use super::constfold;
use super::sroa::{self, ParamUse, for_each_param_use, param_addresses};
use crate::badc_codegen::ArgPlacement;
use crate::badc_codegen::ir::{BinOp, BlockId, FunctionSsa, Inst, LoadKind, ValueId};
use crate::badc_codegen::program::Program;
use crate::badc_codegen::ssa::alias::Alias;
use crate::badc_codegen::ssa::emit_common::param_placements_common;
use crate::badc_codegen::ssa::mem2reg::{self, successors};
use crate::badc_codegen::ssa::pool;
use crate::badc_codegen::ssa::tape::{self, At, Insertion};
use crate::badc_codegen::target::Target;

/// A parameter: the position of its function in the unit, and its own.
type Param = (usize, usize);

/// A scalar at an address: its offset from there, and the form of the read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Scalar {
    off: i64,
    kind: LoadKind,
    /// The least alignment that a read states, as [`Inst::Load`] has it.
    align: u8,
}

impl Scalar {
    fn width(self) -> i64 {
        i64::from(self.kind.bytes())
    }

    fn is_fp(self) -> bool {
        matches!(self.kind, LoadKind::F32 | LoadKind::F64)
    }

    /// The scalar that two reads have in common, if they read the same one.
    fn joined(self, other: Self) -> Option<Self> {
        let align = match (self.align, other.align) {
            (0, a) | (a, 0) => a,
            (a, b) => a.min(b),
        };
        (self.off == other.off && self.kind == other.kind).then_some(Self { align, ..self })
    }
}

/// A call that takes an address for a parameter, moved by `off`.
struct Handed {
    call: ValueId,
    to: Param,
    off: i64,
}

/// What a function does with the address in a parameter.
#[derive(Default)]
struct Pointer {
    /// The one scalar that is read, here or where the address goes.
    scalar: Option<Scalar>,
    reads: Vec<ValueId>,
    handed: Vec<Handed>,
}

type Pointers = BTreeMap<Param, Pointer>;

/// The functions whose calls are all in sight, by entry, and the calls of each
/// function by position: that of the caller, and the instruction.
struct Calls {
    callees: BTreeMap<usize, usize>,
    sites: Vec<Vec<(usize, ValueId)>>,
}

impl Calls {
    fn of(funcs: &[FunctionSsa], escaping: &BTreeSet<usize>) -> Self {
        let mut callees: BTreeMap<usize, usize> = (funcs.iter().enumerate())
            .filter(|(_, f)| {
                f.is_internal
                    && f.n_params > 0
                    && !f.is_variadic
                    && !f.is_naked
                    && !f.has_seh()
                    && !f.has_returns_twice_call
                    && f.sve_pcs.is_none()
                    && !escaping.contains(&f.ent_pc)
            })
            .map(|(g, f)| (f.ent_pc, g))
            .collect();
        let mut sites = alloc::vec![Vec::new(); funcs.len()];
        for (h, f) in funcs.iter().enumerate() {
            for v in f.blocks.iter().flat_map(|b| b.inst_range.clone()) {
                let inst = &f.insts[v as usize];
                let Some(call) = inst.call_operands() else {
                    continue;
                };
                // The callee of one takes over the caller's own arguments.
                if call.must_tail {
                    callees.remove(&f.ent_pc);
                }
                let Inst::Call { target_pc, .. } = inst else {
                    continue;
                };
                let Some(&g) = callees.get(target_pc) else {
                    continue;
                };
                let as_declared = call.args.len() == funcs[g].n_params
                    && call.fixed_args == call.args.len()
                    && !call.callee_variadic
                    && !call.must_tail
                    && !call.pack
                    && !f.has_seh();
                if as_declared {
                    sites[g].push((h, v));
                } else {
                    callees.remove(target_pc);
                }
            }
        }
        callees.retain(|_, &mut g| !sites[g].is_empty());
        Calls { callees, sites }
    }
}

/// The parameters that hold an address of which at most one scalar is read, and
/// the integer ones that are not read.
fn pointers(funcs: &[FunctionSsa], calls: &Calls) -> Pointers {
    let mut out = Pointers::new();
    for &g in calls.callees.values() {
        let func = &funcs[g];
        let mut found: Vec<Option<Pointer>> = (0..func.n_params.min(64))
            .map(|p| (!func.param_fp_mask.has(p)).then(Pointer::default))
            .collect();
        if func.result_param {
            found[0] = None;
        }
        for &(h, v) in &calls.sites[g] {
            let call = funcs[h].insts[v as usize].call_operands();
            let aggs = call.iter().flat_map(|c| c.arg_aggs.iter().enumerate());
            for (p, _) in aggs.filter(|(_, agg)| agg.is_some()) {
                found.get_mut(p).and_then(Option::take);
            }
        }
        for_each_param_use(func, |p, u| {
            let Some(slot) = found.get_mut(p) else { return };
            if !(slot.as_mut()).is_some_and(|ptr| add_use(ptr, func, &calls.callees, u)) {
                *slot = None;
            }
        });
        let entry = &func.blocks[0].inst_range;
        for (v, inst) in func.insts.iter().enumerate() {
            if let Inst::ParamRef { idx, kind } = *inst
                && let Some(slot) = found.get_mut(idx as usize)
            {
                let address =
                    kind == LoadKind::I64 || func.short_addresses && kind == LoadKind::U32;
                slot.take_if(|ptr| {
                    let used = !ptr.reads.is_empty() || !ptr.handed.is_empty();
                    used && !(address && entry.contains(&(v as ValueId)))
                });
            }
        }
        let kept = found.into_iter().enumerate();
        out.extend(kept.filter_map(|(p, ptr)| Some(((g, p), ptr?))));
    }
    out
}

/// Adds a use to `ptr`; `false` for one that needs the address.
fn add_use(
    ptr: &mut Pointer,
    func: &FunctionSsa,
    callees: &BTreeMap<usize, usize>,
    u: ParamUse,
) -> bool {
    match u {
        ParamUse::Access {
            at,
            write: false,
            off,
            ..
        } => {
            let Inst::Load {
                kind,
                volatile: false,
                align,
                pc_rel: false,
                ..
            } = func.insts[at as usize]
            else {
                return false;
            };
            let scalar = Scalar { off, kind, align };
            ptr.reads.push(at);
            ptr.scalar = match ptr.scalar {
                None => Some(scalar),
                Some(s) => s.joined(scalar),
            };
            ptr.scalar.is_some() && (scalar.is_fp() || kind.int_bytes().is_some())
        }
        ParamUse::Argument {
            at,
            callee,
            arg,
            off,
        } => {
            let handed = callees.get(&callee).map(|&g| Handed {
                call: at,
                to: (g, arg),
                off,
            });
            let is_in_sight = handed.is_some();
            ptr.handed.extend(handed);
            is_in_sight
        }
        _ => false,
    }
}

/// Gives each parameter whose address goes to other functions the scalar that
/// they read, and drops those whose address is needed somewhere.
fn settle(ptrs: &mut Pointers) {
    let joined = |ptrs: &Pointers, ptr: &Pointer| -> Option<Option<Scalar>> {
        let mut scalar = ptr.scalar;
        for h in &ptr.handed {
            let there = ptrs.get(&h.to)?.scalar.map(|s| Scalar {
                off: s.off.wrapping_add(h.off),
                ..s
            });
            scalar = match (scalar, there) {
                (Some(a), Some(b)) => Some(a.joined(b)?),
                (a, b) => a.or(b),
            };
        }
        Some(scalar)
    };
    loop {
        let news: Vec<(Param, Option<Option<Scalar>>)> = (ptrs.iter())
            .map(|(&p, ptr)| (p, joined(ptrs, ptr)))
            .filter(|(p, new)| *new != Some(ptrs[p].scalar))
            .collect();
        if news.is_empty() {
            return;
        }
        for (p, new) in news {
            match (new, ptrs.get_mut(&p)) {
                (Some(scalar), Some(ptr)) => ptr.scalar = scalar,
                _ => drop(ptrs.remove(&p)),
            }
        }
    }
}

/// The blocks that control can go to from block `b`.
fn next(func: &FunctionSsa, b: BlockId) -> Vec<BlockId> {
    let end = &func.blocks[b as usize].terminator;
    successors(end, &func.computed_goto_targets, &func.jump_tables)
}

/// Whether scalar `s` at parameter `p` of `func` is at each use of `ptr` what
/// it is at the entry.
fn is_unchanged(
    func: &FunctionSsa,
    p: usize,
    ptr: &Pointer,
    s: Scalar,
    objects: &[(i64, i64)],
) -> bool {
    if func.restrict_params >> p & 1 != 0 {
        return true;
    }
    let is_param = |i: &Inst| matches!(i, Inst::ParamRef { idx, .. } if *idx as usize == p);
    let Some(address) = func.insts.iter().position(is_param) else {
        return false;
    };
    let mut alias = Alias::new(func, objects);
    let scalar = alias.slice(func, address as ValueId, s.off, s.width() as u64, 0, false);
    let is_use = |v: ValueId| ptr.reads.contains(&v) || ptr.handed.iter().any(|h| h.call == v);
    let mut work: Vec<BlockId> = Vec::new();
    for (b, block) in func.blocks.iter().enumerate() {
        let mut written = false;
        for v in block.inst_range.clone() {
            if written && is_use(v) {
                return false;
            }
            // These change the frame alone, which the address is not part of.
            if matches!(
                func.insts[v as usize],
                Inst::AllocaInit(_) | Inst::LifetimeEnd(_)
            ) {
                continue;
            }
            let effect = alias.effect(func, v, b as BlockId);
            written |= !alias.effect_disjoint(func, &scalar, &effect);
        }
        if written {
            work.extend(next(func, b as BlockId));
        }
    }
    let mut after = alloc::vec![false; func.blocks.len()];
    while let Some(b) = work.pop() {
        if !core::mem::replace(&mut after[b as usize], true) {
            if func.blocks[b as usize].inst_range.clone().any(is_use) {
                return false;
            }
            work.extend(next(func, b));
        }
    }
    true
}

/// Whether each path from the entry of `func` comes to one of `reads`, with
/// nothing ahead of it that may not go on to the next instruction.
fn always_reads(func: &FunctionSsa, reads: &[ValueId]) -> bool {
    let goes_on = |inst: &Inst| {
        func.is_pure(inst)
            || matches!(
                inst,
                Inst::Phi { .. }
                    | Inst::ParamRef { .. }
                    | Inst::AllocaInit(_)
                    | Inst::LifetimeEnd(_)
                    | Inst::StoreIndexed { .. }
                    | Inst::Mcpy { .. }
                    | Inst::Mzero { .. }
                    | Inst::Store {
                        volatile: false,
                        ..
                    }
                    | Inst::StoreLocal {
                        volatile: false,
                        ..
                    }
            )
    };
    #[derive(Clone, Copy)]
    enum Seen {
        No,
        /// On the path that is being followed.
        Open,
        Done,
    }
    let mut seen = alloc::vec![Seen::No; func.blocks.len()];
    let mut work: Vec<(BlockId, bool)> = alloc::vec![(0, false)];
    while let Some((b, left)) = work.pop() {
        match (left, seen[b as usize]) {
            (true, _) => {
                seen[b as usize] = Seen::Done;
                continue;
            }
            (_, Seen::Done) => continue,
            // A loop that may never end has no read.
            (_, Seen::Open) => return false,
            (_, Seen::No) => {}
        }
        let mut insts = func.blocks[b as usize].inst_range.clone();
        match insts.find(|v| reads.contains(v) || !goes_on(&func.insts[*v as usize])) {
            Some(v) if reads.contains(&v) => {
                seen[b as usize] = Seen::Done;
                continue;
            }
            Some(_) => return false,
            None => {}
        }
        let next = next(func, b);
        if next.is_empty() {
            return false;
        }
        seen[b as usize] = Seen::Open;
        work.push((b, true));
        work.extend(next.into_iter().map(|s| (s, false)));
    }
    true
}

/// The parameters whose scalar is read whenever the function is called, by it
/// or by one that it calls.
fn always_read(funcs: &[FunctionSsa], ptrs: &Pointers) -> BTreeSet<Param> {
    let mut always: BTreeSet<Param> = BTreeSet::new();
    let mut new: Option<Vec<Param>> = None;
    while new.as_ref().is_none_or(|n| !n.is_empty()) {
        let found = ptrs.iter().filter(|(p, ptr)| {
            let is_new = |h: &Handed| new.as_ref().is_some_and(|n| n.contains(&h.to));
            if always.contains(p) || new.is_some() && !ptr.handed.iter().any(is_new) {
                return false;
            }
            let there = ptr.handed.iter().filter(|h| always.contains(&h.to));
            let mut reads = ptr.reads.clone();
            reads.extend(there.map(|h| h.call));
            !reads.is_empty() && always_reads(&funcs[p.0], &reads)
        });
        let found: Vec<Param> = found.map(|(&p, _)| p).collect();
        always.extend(found.iter().copied());
        new = Some(found);
    }
    always
}

/// Whether address `v` of `func` is that of an object which holds `s`.
fn is_in_object(func: &FunctionSsa, v: ValueId, s: Scalar, data: &ConstData<'_>) -> bool {
    let (base, off) = resolve_base_offset(func, v, s.off as i32);
    let end = off.saturating_add(s.width());
    match func.insts.get(base as usize) {
        Some(&Inst::LocalAddr(slot)) => {
            let region = func.over_aligned.iter().find(|m| m.slot == slot);
            let mut cells = func.multi_cell_slots.iter().copied();
            let object = cells.find(|&(b, n)| b <= slot && slot < b + n);
            let (from, to) = match (region, object) {
                (Some(m), _) => (0, m.size),
                (None, Some((b, n))) => ((b - slot) * 8, (b + n - slot) * 8),
                (None, None) => (0, 8),
            };
            from <= off && end <= to
        }
        Some(&Inst::ImmData(k)) => {
            off >= 0
                && !func.extern_imm_data_refs.iter().any(|&(i, _)| i == base)
                && data.remaining(k).is_some_and(|left| end <= left)
        }
        _ => false,
    }
}

/// Drops the parameters whose scalar some call may not read.
fn drop_unsafe(funcs: &[FunctionSsa], calls: &Calls, ptrs: &mut Pointers, data: &ConstData<'_>) {
    let always = always_read(funcs, ptrs);
    // The parameter of the caller that an argument comes from.
    let from: BTreeMap<(usize, ValueId, Param), usize> = (ptrs.iter())
        .flat_map(|(&(h, q), ptr)| ptr.handed.iter().map(move |a| ((h, a.call, a.to), q)))
        .collect();
    loop {
        let is_safe = |to: Param, s: Scalar| {
            calls.sites[to.0].iter().all(|&(h, v)| {
                let has_it = |&q: &usize| ptrs.contains_key(&(h, q));
                from.get(&(h, v, to)).is_some_and(has_it)
                    || (funcs[h].insts[v as usize].call_operands())
                        .is_some_and(|c| is_in_object(&funcs[h], c.args[to.1], s, data))
            })
        };
        let is_promised = |p: Param, s: Scalar| {
            let size = funcs[p.0].param_objects.get(p.1).copied().unwrap_or(0);
            s.off >= 0 && s.off.saturating_add(s.width()) as u64 <= size
        };
        let kept = |p: &Param, ptr: &Pointer| {
            let is_there = |s| is_promised(*p, s) || is_safe(*p, s);
            always.contains(p) || ptr.scalar.is_none_or(is_there)
        };
        let gone: Vec<Param> = (ptrs.iter().filter(|(p, ptr)| !kept(p, ptr)))
            .map(|(&p, _)| p)
            .collect();
        if gone.is_empty() {
            return;
        }
        ptrs.retain(|p, _| !gone.contains(p));
        settle(ptrs);
    }
}

/// The form in which a parameter of `kind` is read at the entry, and the mask
/// for one that arrives with its upper bits unspecified.
fn entry_form(kind: LoadKind, target: Target) -> (LoadKind, Option<i64>) {
    match kind {
        LoadKind::U32 if target.is_wasm() => (kind, None),
        LoadKind::U8 | LoadKind::U16 | LoadKind::U32 => {
            (LoadKind::I64, Some((1i64 << (8 * kind.bytes())) - 1))
        }
        _ => (kind, None),
    }
}

fn declare(func: &mut FunctionSsa, p: usize, s: Scalar) {
    if s.is_fp() {
        func.param_fp_mask.set(p);
    }
    func.param_widths.set(p, u32::from(s.kind.bytes()));
}

/// Drops the floating-point scalars of a function that would push a parameter
/// out of the registers that its body reads it in.
fn drop_unplaced(funcs: &mut [FunctionSsa], ptrs: &mut Pointers, target: Target) {
    let mut fp: BTreeMap<usize, Vec<(usize, Scalar)>> = BTreeMap::new();
    for (&(g, p), ptr) in ptrs.iter() {
        if let Some(s) = ptr.scalar.filter(|s| s.is_fp()) {
            fp.entry(g).or_default().push((p, s));
        }
    }
    for (g, params) in fp {
        let func = &mut funcs[g];
        let before = (func.param_fp_mask.clone(), func.param_widths);
        for &(p, s) in &params {
            declare(func, p, s);
        }
        let places = param_placements_common(func, target.abi_for(func.conv));
        let fits = func.insts.iter().all(|inst| match *inst {
            Inst::ParamRef { idx, .. } => matches!(
                places.get(idx as usize),
                Some(ArgPlacement::IntReg(_) | ArgPlacement::FpReg(_))
            ),
            _ => true,
        });
        (func.param_fp_mask, func.param_widths) = before;
        if func.general_regs_only || !fits && !target.is_wasm() {
            for (p, _) in params {
                ptrs.remove(&(g, p));
            }
        }
    }
}

/// An argument that changes.
struct Argument {
    call: ValueId,
    arg: usize,
    /// What the callee reads there. Without it, the argument is a zero.
    scalar: Option<Scalar>,
    /// The parameter of the caller that holds the scalar already.
    own: Option<usize>,
}

/// Rewrites one function: `own` are its parameters that take a scalar, `args`
/// the arguments of its calls that change.
fn rewrite(func: &mut FunctionSsa, own: &[(usize, Scalar)], args: &[Argument], target: Target) {
    // The reads, with the position in `own`, and the addresses that go.
    let mut reads: Vec<(ValueId, usize)> = Vec::new();
    let mut entry: Vec<Option<ValueId>> = alloc::vec![None; own.len()];
    let mut gone: Vec<ValueId> = Vec::new();
    let bases = param_addresses(func);
    let own_at = |v: ValueId| {
        let (p, _) = (*bases.get(v as usize)?)?;
        own.iter().position(|o| o.0 as i64 == p)
    };
    for (v, inst) in func.insts.iter().enumerate() {
        let v = v as ValueId;
        match (inst, own_at(v)) {
            (Inst::ParamRef { .. }, Some(k)) => _ = entry[k].get_or_insert(v),
            (_, Some(_)) => gone.push(v),
            (Inst::Load { addr, .. }, None) => reads.extend(own_at(*addr).map(|k| (v, k))),
            _ => {}
        }
    }
    let mut ins: Vec<Insertion> = Vec::new();
    let mut insert = |at, inst, is_f32| {
        ins.push(Insertion {
            at,
            inst,
            is_f32,
            copy_of: None,
        });
        ins.len() - 1
    };
    let extended: Vec<Option<usize>> = (own.iter().zip(&entry))
        .map(|(&(_, s), &v)| {
            let (lhs, rhs_imm) = (v?, entry_form(s.kind, target).1?);
            let op = BinOp::And;
            Some(insert(
                At::After(lhs),
                Inst::BinopI { op, lhs, rhs_imm },
                false,
            ))
        })
        .collect();
    let formed: Vec<Option<usize>> = (args.iter())
        .map(|a| {
            let call = func.insts[a.call as usize].call_operands()?;
            let inst = match a.scalar {
                _ if a.own.is_some() => return None,
                None => Inst::Imm(0),
                Some(s) => Inst::Load {
                    addr: call.args[a.arg],
                    disp: s.off as i32,
                    kind: s.kind,
                    volatile: false,
                    align: s.align,
                    pc_rel: false,
                },
            };
            let is_f32 = a.scalar.is_some_and(|s| s.kind == LoadKind::F32);
            Some(insert(At::Before(a.call), inst, is_f32))
        })
        .collect();
    let new = tape::insert(func, &ins);
    // The value of each parameter in `own`.
    let values: Vec<Option<ValueId>> = (entry.iter().zip(&extended))
        .map(|(v, e)| e.map(|i| new.ids[i]).or(v.map(|v| new.remap[v as usize])))
        .collect();

    for (a, formed) in args.iter().zip(formed) {
        let held = |q| values[own.iter().position(|o| o.0 == q)?];
        let value = formed.map(|i| new.ids[i]).or(a.own.and_then(held));
        let call = func.insts[new.remap[a.call as usize] as usize].call_operands_mut();
        let (Some(value), Some(call)) = (value, call) else {
            continue;
        };
        call.args[a.arg] = value;
        if let Some(s) = a.scalar {
            let bit = 1u64 << a.arg;
            call.low_word_args &= !bit;
            if s.is_fp() {
                call.fp_arg_mask.set(a.arg);
            } else if s.width() <= 4 {
                call.low_word_args |= bit;
            }
            call.arg_widths.set(a.arg, u32::from(s.kind.bytes()));
        }
    }
    for &(p, s) in own {
        declare(func, p, s);
        func.restrict_params &= !(1u64 << p);
        if let Some(size) = func.param_objects.get_mut(p) {
            *size = 0;
        }
        let (kind, _) = entry_form(s.kind, target);
        for v in 0..func.insts.len() {
            if matches!(func.insts[v], Inst::ParamRef { idx, .. } if idx as usize == p) {
                let idx = p as u32;
                func.insts[v] = Inst::ParamRef { idx, kind };
                if kind == LoadKind::F32 {
                    let marks = func.f32_values.len().max(func.insts.len());
                    func.f32_values.resize(marks, false);
                    func.f32_values[v] = true;
                }
            }
        }
    }
    let to: BTreeMap<ValueId, ValueId> = (reads.iter())
        .filter_map(|&(v, k)| Some((new.remap[v as usize], values[k]?)))
        .collect();
    if !to.is_empty() {
        func.map_operands(|v| to.get(&v).copied().unwrap_or(v));
    }
    let addresses = gone.iter().map(|&v| new.remap[v as usize]);
    for v in to.keys().copied().chain(addresses) {
        func.insts[v as usize] = Inst::Undef;
    }
}

/// Changes the parameters and their calls, and gives for each function that
/// changes the frame slots that hold no variable any more, by its entry. An
/// object that only the calls needed is split within `budget`, so that what is
/// stored to it reaches them as a value.
pub(crate) fn run(
    funcs: &mut [FunctionSsa],
    escaping: &BTreeSet<usize>,
    program: &Program,
    objects: &[(i64, i64)],
    target: Target,
    budget: sroa::Budget,
) -> Vec<(usize, Vec<i64>)> {
    let calls = Calls::of(funcs, escaping);
    let mut ptrs = pointers(funcs, &calls);
    settle(&mut ptrs);
    ptrs.retain(|&(g, p), ptr| {
        (ptr.scalar).is_none_or(|s| {
            i32::try_from(s.off).is_ok() && is_unchanged(&funcs[g], p, ptr, s, objects)
        })
    });
    drop_unplaced(funcs, &mut ptrs, target);
    settle(&mut ptrs);
    if ptrs.is_empty() {
        return Vec::new();
    }
    let data = ConstData::build(program);
    drop_unsafe(funcs, &calls, &mut ptrs, &data);

    let mut args: BTreeMap<usize, Vec<Argument>> = BTreeMap::new();
    let mut own: BTreeMap<(usize, ValueId, Param), usize> = BTreeMap::new();
    for (&(h, q), ptr) in ptrs.iter().filter(|(_, ptr)| ptr.scalar.is_some()) {
        own.extend(ptr.handed.iter().map(|a| ((h, a.call, a.to), q)));
    }
    for (&to, ptr) in &ptrs {
        for &(h, call) in &calls.sites[to.0] {
            let operands = funcs[h].insts[call as usize].call_operands();
            let is_constant = operands
                .is_some_and(|c| matches!(funcs[h].insts[c.args[to.1] as usize], Inst::Imm(_)));
            if ptr.scalar.is_some() || !is_constant {
                args.entry(h).or_default().push(Argument {
                    call,
                    arg: to.1,
                    scalar: ptr.scalar,
                    own: ptr.scalar.and(own.get(&(h, call, to)).copied()),
                });
            }
        }
    }
    let mut changed: Vec<Changed<'_>> = (funcs.iter_mut().enumerate())
        .map(|(h, func)| Changed {
            func,
            params: ptrs
                .range((h, 0)..(h + 1, 0))
                .map(|(&(_, p), ptr)| (p, ptr.scalar))
                .collect(),
            args: args.remove(&h).unwrap_or_default(),
        })
        .filter(|c| !c.params.is_empty() || !c.args.is_empty())
        .collect();
    let freed = pool::map_mut(&mut changed, |c| {
        (c.func.ent_pc, c.rewrite(&data, target, budget))
    });
    freed.into_iter().filter(|(_, s)| !s.is_empty()).collect()
}

/// A function that changes: its parameters that go or become scalars, and the
/// arguments of its calls that do.
struct Changed<'a> {
    func: &'a mut FunctionSsa,
    params: Vec<(usize, Option<Scalar>)>,
    args: Vec<Argument>,
}

impl Changed<'_> {
    /// Rewrites the function, and returns the frame slots that hold no
    /// variable any more.
    fn rewrite(&mut self, data: &ConstData<'_>, target: Target, budget: sroa::Budget) -> Vec<i64> {
        let (func, args) = (&mut *self.func, &self.args);
        let mut slots: Vec<i64> = self.params.iter().map(|&(p, _)| p as i64 + 2).collect();
        let own: Vec<(usize, Scalar)> = (self.params.iter())
            .filter_map(|&(p, scalar)| Some((p, scalar?)))
            .collect();
        if own.is_empty() && args.is_empty() {
            return slots;
        }
        // What a call takes the address of now, and no longer will.
        let is_passed = |is: fn(&Inst) -> bool| {
            args.iter().any(|a| {
                let call = func.insts[a.call as usize].call_operands();
                call.is_some_and(|c| {
                    let (base, _) = resolve_base_offset(func, c.args[a.arg], 0);
                    is(&func.insts[base as usize])
                })
            })
        };
        let frees_objects = is_passed(|i| matches!(i, Inst::LocalAddr(_)));
        let reads_data = is_passed(|i| matches!(i, Inst::ImmData(_)));
        rewrite(func, &own, args, target);
        if frees_objects || reads_data {
            constfold::run_one(func);
            if frees_objects {
                slots.extend(sroa::run(func, budget, &Default::default()));
                slots.extend(mem2reg::run(func));
            }
            // An object can be a copy of the data, too.
            fold_loads(func, data);
            constfold::run_one(func);
        }
        slots
    }
}

#[cfg(test)]
mod tests;
