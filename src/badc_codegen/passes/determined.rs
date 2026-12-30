//! Functions whose arguments determine what a call of them gives.
//!
//! A run of such a function that returns has done nothing else, and another run with
//! the same arguments does the same. So where one of two equal calls has returned, the
//! other need not be made. A trap, a panic, the end of the program, and a loop without
//! end do not count: the first call has taken none of these ways.
//!
//! In the blocks that lead to a return, the function reads and writes only its own
//! frame, reads data that nothing writes, and calls only functions of this kind. For
//! functions that call each other this is assumed until something speaks against it,
//! which holds as a run that returns has made a finite number of calls.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::badc_codegen::ir::{BlockId, FunctionSsa, Inst, Terminator, ValueId};
use crate::badc_codegen::program::Program;
use crate::badc_codegen::ssa::mem2reg::SuccGraph;

/// The functions of a unit that are certain to be the ones that run, by their entry
/// and by the symbols that calls name them with.
#[derive(Default)]
pub(crate) struct Definitions {
    interposable: BTreeSet<usize>,
    entry_of: BTreeMap<u32, usize>,
}

impl Definitions {
    pub(crate) fn of(program: &Program) -> Self {
        let interposable = (program.symbols.iter())
            .filter(|s| program.interposable_refs && s.is_interposable_definition())
            .map(|s| s.val as usize)
            .collect();
        let entry_of = (program.symbols.iter().enumerate())
            .filter(|(_, s)| s.defined_here && s.is_fun_entity() && !s.is_weak && !s.is_alias)
            .map(|(i, s)| (i as u32, s.val as usize))
            .collect();
        Definitions {
            interposable,
            entry_of,
        }
    }

    pub(crate) fn is_final(&self, func: &FunctionSsa) -> bool {
        !func.is_weak && !func.is_naked && !self.interposable.contains(&func.ent_pc)
    }

    /// The direct calls of `func` whose result is one scalar, each with the entry of
    /// its callee. A call that names its callee by a symbol reaches that definition.
    pub(crate) fn scalar_calls(&self, func: &FunctionSsa) -> Vec<(ValueId, usize)> {
        let named: BTreeMap<u32, u32> = func.extern_call_refs.iter().copied().collect();
        let mut calls: Vec<(ValueId, usize)> = Vec::new();
        for block in &func.blocks {
            // Whether the last of `calls` is the last call of the block so far.
            let mut is_last = false;
            for v in block.inst_range.clone() {
                match &func.insts[v as usize] {
                    // It reads the result registers of the call before it.
                    Inst::RetPart { .. } if is_last => {
                        calls.pop();
                        is_last = false;
                    }
                    Inst::Call { target_pc, call } => {
                        let entry = match named.get(&v) {
                            Some(symbol) => self.entry_of.get(symbol).copied(),
                            None => Some(*target_pc),
                        };
                        let is_scalar = call.ret_agg.is_none()
                            && call.ret_slot_local == 0
                            && call.parts.is_empty();
                        let found = entry.filter(|_| is_scalar);
                        calls.extend(found.map(|entry| (v, entry)));
                        is_last = found.is_some();
                    }
                    _ => {}
                }
            }
        }
        calls
    }
}

/// The calls whose value their arguments determine.
#[derive(Default)]
pub(crate) struct Determined {
    definitions: Definitions,
    entries: BTreeSet<usize>,
}

impl Determined {
    /// The marks of the functions that one function calls at two places. Others make
    /// no equal calls, and are left out.
    pub(crate) fn of(funcs: &[FunctionSsa], program: &Program) -> Self {
        let calls_twice = |f: &&FunctionSsa| {
            let mut seen = BTreeSet::new();
            let is_second =
                |i: &Inst| matches!(i, Inst::Call { target_pc, .. } if !seen.insert(*target_pc));
            f.insts.iter().any(is_second)
        };
        let callers: Vec<&FunctionSsa> = funcs.iter().filter(calls_twice).collect();
        if callers.is_empty() {
            return Self::default();
        }
        let definitions = Definitions::of(program);
        let mut wanted: Vec<usize> = Vec::new();
        for f in callers {
            let mut seen = BTreeSet::new();
            let calls = definitions.scalar_calls(f).into_iter().map(|c| c.1);
            wanted.extend(calls.filter(|&entry| !seen.insert(entry)));
        }
        let constant = super::const_global_fold::constant_ranges(program);
        let of_entry: BTreeMap<usize, &FunctionSsa> = funcs.iter().map(|f| (f.ent_pc, f)).collect();
        // The calls of each function that nothing has spoken against so far, or `None`.
        let mut found: BTreeMap<usize, Option<Vec<usize>>> = BTreeMap::new();
        while let Some(entry) = wanted.pop() {
            if found.contains_key(&entry) {
                continue;
            }
            let func = of_entry.get(&entry).filter(|f| definitions.is_final(f));
            let calls = func.and_then(|f| calls_if_quiet(f, &definitions, &constant));
            wanted.extend(calls.iter().flatten());
            found.insert(entry, calls);
        }
        let mut open: BTreeMap<usize, Vec<usize>> = (found.into_iter())
            .filter_map(|(entry, calls)| Some((entry, calls?)))
            .collect();
        loop {
            let refuted: Vec<usize> = (open.iter())
                .filter(|(_, calls)| calls.iter().any(|entry| !open.contains_key(entry)))
                .map(|(&entry, _)| entry)
                .collect();
            if refuted.is_empty() {
                break;
            }
            for entry in refuted {
                open.remove(&entry);
            }
        }
        Determined {
            definitions,
            entries: open.into_keys().collect(),
        }
    }

    /// The calls of `func` whose arguments determine the value, and the entries of
    /// their callees.
    pub(crate) fn calls(&self, func: &FunctionSsa) -> Vec<(ValueId, usize)> {
        let may_be = |i: &Inst| matches!(i, Inst::Call { target_pc, .. } if self.entries.contains(target_pc));
        if self.entries.is_empty()
            || func.extern_call_refs.is_empty() && !func.insts.iter().any(may_be)
        {
            return Vec::new();
        }
        let mut calls = self.definitions.scalar_calls(func);
        calls.retain(|&(v, entry)| self.entries.contains(&entry) && is_plain(func, v));
        calls
    }
}

/// Whether all that the call `v` passes is in its scalar arguments.
fn is_plain(func: &FunctionSsa, v: ValueId) -> bool {
    let call = func.insts[v as usize].call_operands();
    call.is_some_and(|c| {
        !c.callee_variadic
            && !c.must_tail
            && !c.pack
            && c.fixed_args == c.args.len()
            && c.arg_aggs.iter().all(Option::is_none)
    })
}

/// The entries of the functions that `func` calls, if the runs that return do nothing
/// but these calls and what stays inside of the function.
fn calls_if_quiet(
    func: &FunctionSsa,
    definitions: &Definitions,
    constant: &[(i64, i64)],
) -> Option<Vec<usize>> {
    if func.has_seh() || func.has_returns_twice_call || func.ret_agg.is_some() {
        return None;
    }
    let mut returns: Option<Vec<bool>> = None;
    let mut calls: Vec<ValueId> = Vec::new();
    for (b, block) in func.blocks.iter().enumerate() {
        let made = calls.len();
        let goes_on = matches!(
            block.terminator,
            Terminator::Jmp(_)
                | Terminator::Bz { .. }
                | Terminator::Bnz { .. }
                | Terminator::Return(_)
                | Terminator::JumpTable { .. }
        );
        let is_quiet = goes_on
            && (block.inst_range.clone()).all(|v| {
                let is_call = matches!(func.insts[v as usize], Inst::Call { .. });
                calls.extend(is_call.then_some(v));
                is_quiet(func, v, constant)
            });
        if is_quiet && calls.len() == made {
            continue;
        }
        // What it does counts if a way leads from here to a return.
        let is_return = matches!(block.terminator, Terminator::Return(_));
        if b != 0 && !is_return && !returns.get_or_insert_with(|| blocks_that_return(func))[b] {
            calls.truncate(made);
        } else if !is_quiet {
            return None;
        }
    }
    if calls.is_empty() {
        return Some(Vec::new());
    }
    let known: BTreeMap<ValueId, usize> = definitions.scalar_calls(func).into_iter().collect();
    calls.iter().map(|v| known.get(v).copied()).collect()
}

/// Whether `v` computes a value from others, reads or writes the frame of `func`, reads
/// one of the `constant` ranges of the data, or is a call.
fn is_quiet(func: &FunctionSsa, v: ValueId, constant: &[(i64, i64)]) -> bool {
    let inst = &func.insts[v as usize];
    let base = |addr: ValueId| {
        let (base, _) = super::byteload::resolve_base_offset(func, addr, 0);
        (base, func.insts.get(base as usize))
    };
    let is_own = |addr| matches!(base(addr).1, Some(Inst::LocalAddr(_)));
    let is_constant = |addr| match base(addr) {
        (v, Some(&Inst::ImmData(at))) => {
            let is_foreign = func.extern_imm_data_refs.iter().any(|r| r.0 == v);
            !is_foreign && constant.iter().any(|&(lo, hi)| (lo..hi).contains(&at))
        }
        _ => false,
    };
    let is_readable = |addr| is_own(addr) || is_constant(addr);
    match *inst {
        Inst::Phi { .. }
        | Inst::ParamRef { .. }
        | Inst::AllocaInit(0)
        | Inst::LifetimeEnd(_)
        | Inst::LoadLocal {
            volatile: false, ..
        }
        | Inst::StoreLocal {
            volatile: false, ..
        } => true,
        Inst::Load {
            addr,
            volatile: false,
            ..
        } => is_readable(addr),
        Inst::LoadIndexed { base, .. } => is_readable(base),
        Inst::Store {
            addr,
            volatile: false,
            ..
        } => is_own(addr),
        Inst::StoreIndexed { base, .. } => is_own(base),
        Inst::Mzero { dst, .. } => is_own(dst),
        Inst::Mcpy { dst, src, .. } => is_own(dst) && is_readable(src),
        Inst::SegLoad { .. } | Inst::ParentLocalAddr { .. } | Inst::RetPart { .. } => false,
        Inst::Call { .. } => is_plain(func, v),
        _ => func.is_pure(inst),
    }
}

/// Per block, whether a way leads from it to a return.
fn blocks_that_return(func: &FunctionSsa) -> Vec<bool> {
    let preds = SuccGraph::current(func).preds();
    let mut returns = alloc::vec![false; func.blocks.len()];
    let is_return =
        |&b: &BlockId| matches!(func.blocks[b as usize].terminator, Terminator::Return(_));
    let mut work: Vec<BlockId> = (0..func.blocks.len() as BlockId)
        .filter(is_return)
        .collect();
    while let Some(b) = work.pop() {
        if !core::mem::replace(&mut returns[b as usize], true) {
            work.extend(&preds[b as usize]);
        }
    }
    returns
}
