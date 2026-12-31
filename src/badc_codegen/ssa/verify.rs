//! Structural checks of a function's SSA after each pipeline pass, in
//! debug builds and under `--verify-ssa`. Block ranges lie within the
//! tape and share no instruction, and an empty block starts where no other
//! block continues. Branches name blocks and operands name instructions:
//! the operand walks leave out the positions that may be empty (a `void`
//! return, an asm statement's value output), so the no-value placeholder
//! in any operand they visit is a read of nothing.
//! In a block the entry reaches, phis come first and take one value per
//! predecessor, defined at the end of that predecessor; every other read
//! is of a value defined earlier in the block or in a dominating block.
//! That rule also keeps the instructions of an emptied block, which the
//! passes leave in the tape, unread. Once critical edges are split, no
//! reachable block with more than one successor feeds a phi. An SVE value
//! is read only by a reader of its register file, and the 32-bit marks stand
//! only on the forms that read them (`narrow::check_marks`). A call's
//! `parts` are the operands of its `AggParts` arguments. The returns of a
//! function all have a value or none has, except where the value is an
//! aggregate's address. A block with a cleanup ends in a call, whose value
//! the cleanup does not read. An operand reads
//! a value of the register file its position takes. A required tail call
//! is what its block returns. A slot in use has storage.

use crate::badc_codegen::ir::CallOperands;
use alloc::format;
use alloc::string::String;

use super::super::ir::{BlockId, FunctionSsa, Inst, LoadKind, NO_VALUE, Terminator, ValueId};
use super::super::passes::split_crit_edges::unsplit_edges;
use super::mem2reg::{DomOrder, SuccGraph, dominators_of};

const NO_BLOCK: BlockId = BlockId::MAX;

/// Check every function `pass` left; panic naming the pass, the function
/// and the first violation.
pub(crate) fn after_pass(funcs: &[FunctionSsa], pass: &str) {
    for f in funcs {
        if let Err(e) = check(f)
            .and_then(|()| super::operands::check_held_use_counts(f))
            .and_then(|()| super::mem2reg::check_held_cfg(f))
        {
            panic!("ICE: SSA check after `{pass}`: `{}`: {e}", f.name);
        }
    }
}

/// The first violation of the SSA rules in `f`.
pub(crate) fn check(f: &FunctionSsa) -> Result<(), String> {
    let n = f.insts.len();
    let block_of = holders(f)?;
    let nb = f.blocks.len();
    let outside = |t: &BlockId| *t as usize >= nb;
    if let Some(t) = f.computed_goto_targets.iter().find(|t| outside(t)) {
        return Err(format!("a computed goto reaches block {t} of {nb}"));
    }
    for (b, blk) in f.blocks.iter().enumerate() {
        let bad_target = match blk.terminator {
            Terminator::Jmp(t) => outside(&t).then_some(t),
            Terminator::Bz {
                target,
                fall_through,
                ..
            }
            | Terminator::Bnz {
                target,
                fall_through,
                ..
            } => [target, fall_through].into_iter().find(|t| outside(t)),
            Terminator::Invoke { normal, cleanup } => {
                [normal, cleanup].into_iter().find(|t| outside(t))
            }
            Terminator::JumpTable { table, .. } | Terminator::AsmGoto { table } => {
                let Some(targets) = f.jump_tables.get(table as usize) else {
                    return Err(format!(
                        "block {b} names jump table {table} of {}",
                        f.jump_tables.len()
                    ));
                };
                targets.iter().copied().find(|t| outside(t))
            }
            _ => None,
        };
        if let Some(t) = bad_target {
            return Err(format!("block {b} branches to block {t} of {nb}"));
        }
        let mut bad = None;
        let mut out_of_range = |v: ValueId| {
            if v != NO_VALUE && v as usize >= n && bad.is_none() {
                bad = Some(v);
            }
        };
        for pc in blk.inst_range.clone() {
            f.insts[pc as usize].for_each_operand(&mut out_of_range);
        }
        blk.terminator.for_each_operand(&mut out_of_range);
        if let Some(v) = bad {
            return Err(format!("block {b} reads v{v} of a {n}-instruction tape"));
        }
    }
    let returns = |has_value: bool| {
        let is_it = |t: &Terminator| matches!(t, Terminator::Return(v) if v.is_some() == has_value);
        f.blocks.iter().position(|b| is_it(&b.terminator))
    };
    if let (None, Some(some), Some(none)) = (f.ret_agg, returns(true), returns(false)) {
        return Err(format!(
            "block {some} returns a value and block {none} returns none"
        ));
    }
    let graph = SuccGraph::new(f);
    let idom = dominators_of(&graph);
    let dom = DomOrder::build(&idom);
    // Where `v` is not available to a read in block `b` ahead of `pc`
    // (the block's end for `None`).
    let unavailable = |v: ValueId, b: BlockId, pc: Option<u32>| -> Option<String> {
        let db = block_of[v as usize];
        if db == NO_BLOCK {
            Some(format!("v{v}, which no block holds"))
        } else if db == b {
            pc.filter(|&pc| v >= pc)
                .map(|_| format!("v{v}, defined later in block {b}"))
        } else if !dom.dominates(db, b, &idom) {
            Some(format!(
                "v{v} of block {db}, which does not dominate block {b}"
            ))
        } else {
            None
        }
    };
    for (b, blk) in f.blocks.iter().enumerate() {
        if idom[b] == NO_BLOCK {
            continue;
        }
        let b = b as BlockId;
        let mut past_phis = false;
        for pc in blk.inst_range.clone() {
            let inst = &f.insts[pc as usize];
            let Inst::Phi { incoming, .. } = inst else {
                past_phis = true;
                let mut first = None;
                inst.for_each_operand(|v| {
                    if first.is_none() {
                        first = match v {
                            NO_VALUE => Some(String::from("no value")),
                            _ => unavailable(v, b, Some(pc)),
                        };
                    }
                });
                if let Some(e) = first {
                    return Err(format!("v{pc} reads {e}"));
                }
                continue;
            };
            if past_phis {
                return Err(format!(
                    "phi v{pc} follows another instruction of block {b}"
                ));
            }
            let preds = graph.preds_of(b);
            for &(p, v) in incoming {
                if !preds.contains(&p) {
                    return Err(format!(
                        "phi v{pc} takes a value from block {p}, no predecessor of block {b}"
                    ));
                }
                if idom[p as usize] == NO_BLOCK {
                    continue;
                }
                if v == NO_VALUE {
                    return Err(format!(
                        "phi v{pc} takes no value over the edge from block {p}"
                    ));
                }
                if let Some(e) = unavailable(v, p, None) {
                    return Err(format!("phi v{pc} takes over the edge from block {p} {e}"));
                }
            }
            if let Some(p) = preds
                .iter()
                .find(|&&p| idom[p as usize] != NO_BLOCK && !incoming.iter().any(|&(q, _)| q == p))
            {
                return Err(format!(
                    "phi v{pc} takes no value from block {p}, a predecessor of block {b}"
                ));
            }
        }
        let mut first = None;
        blk.terminator.for_each_operand(|v| {
            if first.is_none() {
                first = match v {
                    NO_VALUE => Some(String::from("no value")),
                    _ => unavailable(v, b, None),
                };
            }
        });
        if let Some(e) = first {
            return Err(format!("block {b} ends reading {e}"));
        }
    }
    if f.edges_split
        && let Some((p, s)) = unsplit_edges(f).find(|&(p, _)| idom[p as usize] != NO_BLOCK)
    {
        return Err(format!(
            "block {p} branches more than one way and feeds a phi of block {s}"
        ));
    }
    invokes(f, &graph)?;
    call_parts(f)?;
    must_tail_calls(f)?;
    sve_files(f)?;
    scalar_files(f)?;
    slots(f)?;
    crate::badc_codegen::passes::narrow::check_marks(f)
}

/// A slot in use is one of the frame's cells or a member of the over-aligned
/// region.
fn slots(f: &FunctionSsa) -> Result<(), String> {
    let placed = |s: i64| -s <= f.locals || f.over_aligned.iter().any(|m| m.slot == s);
    let used = f.slots_in_use(&super::operands::compute_use_counts(f));
    match used.into_iter().find(|&s| !placed(s)) {
        Some(s) if f.synthetic_base >= 0 => Err(format!(
            "slot {s} is in use and outside of a frame of {} cells",
            f.locals
        )),
        _ => Ok(()),
    }
}

/// A block with a cleanup ends in the call that has it, which no other call does, and nothing
/// reads the value of the call where it has not returned.
fn invokes(f: &FunctionSsa, graph: &SuccGraph) -> Result<(), String> {
    use super::super::passes::invokes::{cleans_up, last_call};
    for (b, blk) in f.blocks.iter().enumerate() {
        let has_cleanup = matches!(blk.terminator, Terminator::Invoke { .. });
        let last = last_call(f, blk).filter(|_| has_cleanup);
        let mut marked = blk
            .inst_range
            .clone()
            .filter(|&v| cleans_up(&f.insts[v as usize]));
        if let Some(v) = marked.find(|&v| Some(v) != last) {
            return Err(format!("block {b} does not end in v{v} with its cleanup"));
        }
        let Terminator::Invoke { cleanup, .. } = blk.terminator else {
            continue;
        };
        let Some(call) = last else {
            return Err(format!(
                "block {b} has a cleanup and does not end in a call"
            ));
        };
        let results = call..blk.inst_range.end;
        // The blocks that the cleanup leads to without another run of the call.
        let mut reached = alloc::vec![cleanup];
        let mut seen = alloc::vec![false; f.blocks.len()];
        (seen[b], seen[cleanup as usize]) = (true, true);
        let mut next = 0;
        while let Some(&c) = reached.get(next) {
            next += 1;
            for &s in graph.of(c) {
                if !core::mem::replace(&mut seen[s as usize], true) {
                    reached.push(s);
                }
            }
        }
        for c in reached {
            let blk = &f.blocks[c as usize];
            let mut reads = false;
            for pc in blk.inst_range.clone() {
                match &f.insts[pc as usize] {
                    Inst::Phi { incoming, .. } => {
                        let without = |p: BlockId| match p as usize == b {
                            true => c == cleanup,
                            false => seen[p as usize],
                        };
                        reads |= incoming
                            .iter()
                            .any(|&(p, v)| results.contains(&v) && without(p));
                    }
                    inst => inst.for_each_operand(|v| reads |= results.contains(&v)),
                }
            }
            blk.terminator
                .for_each_operand(|v| reads |= results.contains(&v));
            if reads {
                return Err(format!(
                    "block {c} reads v{call}, the value of a call that a panic has left"
                ));
            }
        }
    }
    Ok(())
}

/// A call names in `parts` the operands of the `AggParts` among its
/// arguments, which its marshalling reads, in argument order.
fn call_parts(f: &FunctionSsa) -> Result<(), String> {
    for (v, inst) in f.insts.iter().enumerate() {
        let (Inst::Call { call, .. }
        | Inst::CallIndirect { call, .. }
        | Inst::CallExt { call, .. }) = inst
        else {
            continue;
        };
        if !call.bundled_parts(&f.insts).eq(call.parts.iter().copied()) {
            let read: alloc::vec::Vec<ValueId> = call.bundled_parts(&f.insts).collect();
            return Err(format!(
                "call v{v} names parts {:?} where its AggParts read {read:?}",
                call.parts
            ));
        }
    }
    Ok(())
}

/// An SVE vector is read as the value an `SveStoreZ` stores, by a vector
/// phi or by an FP copy, which is one itself; a predicate as the value an
/// `SveStoreP` stores or by a predicate phi. Those operands read nothing
/// else. A call's argument and an SVE-PCS function's result may be
/// either; a parameter or a call result carries the kind it arrives as.
/// An SVE row and a governed load or store read a predicate and vectors
/// where their shapes place them; no other instruction carries an SVE
/// kind.
fn sve_files(f: &FunctionSsa) -> Result<(), String> {
    use crate::badc_codegen::op::Intrinsic as I;
    let mut kind: alloc::vec::Vec<Option<LoadKind>> = f.insts.iter().map(Inst::sve_kind).collect();
    if kind.iter().all(Option::is_none) {
        return Ok(());
    }
    let mut changed = true;
    while changed {
        changed = false;
        for (v, inst) in f.insts.iter().enumerate() {
            if let Inst::Copy { value, .. } = inst
                && kind[v].is_none()
                && let Some(&Some(k)) = kind.get(*value as usize)
            {
                kind[v] = Some(k);
                changed = true;
            }
        }
    }
    let of = |v: ValueId| kind.get(v as usize).copied().flatten();
    for (pc, inst) in f.insts.iter().enumerate() {
        let mut bad = None;
        let mut expect = |v: ValueId, want: Option<LoadKind>| {
            let undef = matches!(f.insts.get(v as usize), Some(Inst::Undef)) && want.is_some();
            if v != NO_VALUE && of(v) != want && !undef && bad.is_none() {
                bad = Some(v);
            }
        };
        match inst {
            Inst::Phi { incoming, kind } => {
                let want = kind.is_sve().then_some(*kind);
                incoming.iter().for_each(|&(_, v)| expect(v, want));
            }
            Inst::Copy { value, is_fp } => {
                if of(*value).is_some_and(|k| k == LoadKind::SvePredicate || !is_fp) {
                    bad = Some(*value);
                }
            }
            Inst::Intrinsic { kind, args } => {
                let stored = match I::from_i64(*kind) {
                    Some(I::SveStoreZ) => Some(LoadKind::SveVector),
                    Some(I::SveStoreP) => Some(LoadKind::SvePredicate),
                    _ => None,
                };
                let governed = I::from_i64(*kind).is_some_and(|i| i.sve_lanes().is_some());
                for (k, &a) in args.iter().enumerate() {
                    let want = match k {
                        0 if governed => Some(LoadKind::SvePredicate),
                        2 if governed => Some(LoadKind::SveVector),
                        _ => stored.filter(|_| k == 1),
                    };
                    expect(a, want);
                }
            }
            Inst::SimdVal { op, args, .. } if crate::badc_codegen::simd::sve_row(*op) => {
                let row_kinds = sve_row_operands(*op);
                for (k, &a) in args.iter().enumerate() {
                    expect(a, row_kinds.get(k).copied().flatten());
                }
            }
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                let CallOperands { args, .. } = &**call;
                for &a in args {
                    expect(a, of(a));
                }
                if let Inst::CallIndirect { target, .. } = inst {
                    expect(*target, None);
                }
            }
            Inst::Load { kind, .. }
            | Inst::LoadLocal { kind, .. }
            | Inst::LoadIndexed { kind, .. }
            | Inst::SegLoad { kind, .. }
            | Inst::ParamPart { kind, .. }
            | Inst::AsmOut { kind, .. }
            | Inst::Select { kind, .. }
            | Inst::VecExtract { kind, .. }
                if kind.is_sve() =>
            {
                return Err(format!("v{pc} carries an SVE kind"));
            }
            _ => inst.for_each_operand(|v| expect(v, None)),
        }
        if let Some(v) = bad {
            return Err(format!("v{pc} reads v{v} outside its register file"));
        }
    }
    for (b, blk) in f.blocks.iter().enumerate() {
        let mut bad = None;
        let result = matches!(blk.terminator, Terminator::Return(_)) && f.sve_pcs.is_some();
        blk.terminator.for_each_operand(|v| {
            if of(v).is_some() && !result {
                bad = Some(v);
            }
        });
        if let Some(v) = bad {
            return Err(format!("block {b} ends reading SVE value v{v}"));
        }
    }
    Ok(())
}

/// Each operand reads a value of the register file its position takes
/// ([`super::reg_alloc::operand_files`]): an integer position no FP value,
/// an FP one no integer value but an `Imm`, a constant's bit pattern.
/// `Undef` is either.
fn scalar_files(f: &FunctionSsa) -> Result<(), String> {
    use super::reg_alloc::{OperandFile, ResultKind, operand_files, result_kind};
    for (pc, inst) in f.insts.iter().enumerate() {
        let mut bad = None;
        operand_files(f, inst, &mut |v, file| {
            let Some(def) = f.insts.get(v as usize) else {
                return;
            };
            let ok = match file {
                OperandFile::Int => result_kind(def) != ResultKind::Fp,
                OperandFile::Fp => {
                    result_kind(def) != ResultKind::Int || matches!(def, Inst::Imm(_))
                }
                OperandFile::Either { .. } => true,
            };
            if !ok && !matches!(def, Inst::Undef) && bad.is_none() {
                bad = Some((v, file));
            }
        });
        if let Some((v, file)) = bad {
            let file = match file {
                OperandFile::Fp => "an FP",
                _ => "an integer",
            };
            let (reader, def) = (inst.variant_name(), f.insts[v as usize].variant_name());
            return Err(format!(
                "v{pc} {reader} reads v{v} {def} where it takes {file} value"
            ));
        }
    }
    Ok(())
}

/// A call the language requires as a tail call is followed by lifetime
/// markers alone and the `Return` of its value, or of nothing in a function
/// returning nothing; one returning an aggregate delivers it as this
/// function's result. Neither function is variadic.
fn must_tail_calls(f: &FunctionSsa) -> Result<(), String> {
    for blk in f.blocks.iter() {
        for v in blk.inst_range.clone() {
            let Some(call) = f.insts[v as usize].call_operands().filter(|c| c.must_tail) else {
                continue;
            };
            let aggregate = call.ret_agg.is_some() || call.ret_slot_local != 0;
            let returned = match blk.terminator {
                Terminator::Return(r) => r == Some(v) || (r.is_none() && !aggregate),
                _ => false,
            };
            let last =
                (v + 1..blk.inst_range.end).all(|p| f.insts[p as usize].is_lifetime_marker());
            if !returned || !last {
                return Err(format!(
                    "required tail call v{v} is not what its block returns"
                ));
            }
            if call.callee_variadic || f.is_variadic {
                return Err(format!(
                    "required tail call v{v} is in or to a variadic function"
                ));
            }
        }
    }
    Ok(())
}

/// The SVE kind of each operand of SVE row `op`, by its shape.
fn sve_row_operands(op: u32) -> alloc::vec::Vec<Option<LoadKind>> {
    use crate::badc_codegen::simd::{Form, SvePred, SveShape};
    let (p, z) = (Some(LoadKind::SvePredicate), Some(LoadKind::SveVector));
    match crate::badc_codegen::simd::get(op).form {
        Form::Sve(f) => match f.shape {
            SveShape::Binary(_)
            | SveShape::Unary(SvePred::Merge)
            | SveShape::Compare
            | SveShape::Select => alloc::vec![p, z, z],
            SveShape::Unary(_) => alloc::vec![p, z],
            SveShape::Ternary(..) => alloc::vec![p, z, z, z],
            SveShape::Permute | SveShape::Extract | SveShape::Lanewise => alloc::vec![z, z],
            SveShape::Reinterpret | SveShape::Reverse => alloc::vec![z],
            SveShape::DupLane => alloc::vec![z, None],
            SveShape::PredSelect | SveShape::PredLogic => alloc::vec![p, p, p],
            SveShape::PredNot | SveShape::Test(_) | SveShape::PredPermute => alloc::vec![p, p],
            SveShape::PredReverse => alloc::vec![p],
            SveShape::PFalse => alloc::vec::Vec::new(),
            SveShape::Reduce => alloc::vec![p, z],
            SveShape::Load => alloc::vec![p, None],
            SveShape::Store => alloc::vec![p, None, z],
            SveShape::Dup
            | SveShape::Index
            | SveShape::While { .. }
            | SveShape::PTrue
            | SveShape::Count => {
                alloc::vec![None, None]
            }
        },
        _ => alloc::vec::Vec::new(),
    }
}

/// The block holding each instruction, `NO_BLOCK` for none, once the
/// ranges pass their own rules.
fn holders(f: &FunctionSsa) -> Result<alloc::vec::Vec<BlockId>, String> {
    let n = f.insts.len();
    let mut block_of = alloc::vec![NO_BLOCK; n];
    for (b, blk) in f.blocks.iter().enumerate() {
        let r = &blk.inst_range;
        if r.start > r.end || r.end as usize > n {
            return Err(format!("block {b} holds {r:?} of a {n}-instruction tape"));
        }
        for v in r.clone() {
            let holder = &mut block_of[v as usize];
            if *holder != NO_BLOCK {
                return Err(format!("blocks {} and {b} both hold v{v}", *holder));
            }
            *holder = b as BlockId;
        }
    }
    for (b, blk) in f.blocks.iter().enumerate() {
        let at = blk.inst_range.start as usize;
        if blk.inst_range.is_empty()
            && at > 0
            && at < n
            && block_of[at] != NO_BLOCK
            && block_of[at] == block_of[at - 1]
        {
            return Err(format!(
                "empty block {b} starts at v{at}, inside block {}",
                block_of[at]
            ));
        }
    }
    Ok(block_of)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, LoadKind};

    fn func(insts: alloc::vec::Vec<Inst>, blocks: alloc::vec::Vec<Block>) -> FunctionSsa {
        let n = insts.len();
        FunctionSsa {
            name: "f".into(),
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); n],
            f32_values: alloc::vec![false; n].into(),
            insts: insts.into(),
            blocks: blocks.into(),
            ..Default::default()
        }
    }

    fn block(range: core::ops::Range<u32>, terminator: Terminator) -> Block {
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator,
        }
    }

    fn add(lhs: ValueId, rhs: ValueId) -> Inst {
        Inst::Binop {
            op: crate::badc_codegen::ir::BinOp::Add,
            lhs,
            rhs,
        }
    }

    fn phi(incoming: alloc::vec::Vec<(BlockId, ValueId)>) -> Inst {
        Inst::Phi {
            incoming,
            kind: LoadKind::I64,
        }
    }

    fn fails(f: &FunctionSsa, what: &str) {
        let e = check(f).expect_err(what);
        assert!(e.contains(what), "{e}");
    }

    /// Branch on v0 to block 1 or 2, both of which join in block 3.
    fn diamond(join: alloc::vec::Vec<Inst>) -> FunctionSsa {
        let mut insts = alloc::vec![Inst::Imm(1), Inst::Imm(2), Inst::Imm(3)];
        let n = insts.len() as u32 + join.len() as u32;
        insts.extend(join);
        func(
            insts,
            alloc::vec![
                block(
                    0..1,
                    Terminator::Bz {
                        cond: 0,
                        target: 2,
                        fall_through: 1,
                    }
                ),
                block(1..2, Terminator::Jmp(3)),
                block(2..3, Terminator::Jmp(3)),
                block(3..n, Terminator::Return(Some(n - 1))),
            ],
        )
    }

    #[test]
    fn a_well_formed_diamond_passes() {
        let f = diamond(alloc::vec![phi(alloc::vec![(1, 1), (2, 2)]), add(3, 0)]);
        assert_eq!(check(&f), Ok(()));
    }

    /// Block 0 branches to block 1 or straight to block 2, whose phi names
    /// it: the edge 0 -> 2 is critical, which only split edges rule out.
    #[test]
    fn a_branch_feeding_a_phi_fails_once_edges_are_split() {
        let mut f = func(
            alloc::vec![Inst::Imm(1), Inst::Imm(2), phi(alloc::vec![(0, 0), (1, 1)])],
            alloc::vec![
                block(
                    0..1,
                    Terminator::Bz {
                        cond: 0,
                        target: 2,
                        fall_through: 1,
                    }
                ),
                block(1..2, Terminator::Jmp(2)),
                block(2..3, Terminator::Return(Some(2))),
            ],
        );
        assert_eq!(check(&f), Ok(()));
        f.edges_split = true;
        fails(
            &f,
            "block 0 branches more than one way and feeds a phi of block 2",
        );
    }

    #[test]
    fn a_read_ahead_of_its_definition_fails() {
        let f = func(
            alloc::vec![add(1, 1), Inst::Imm(4)],
            alloc::vec![block(0..2, Terminator::Return(Some(0)))],
        );
        fails(&f, "v0 reads v1, defined later in block 0");
    }

    /// The call writes its result to slot -3, and nothing reads the address
    /// of slot -4.
    #[test]
    fn a_slot_in_use_outside_of_the_frame_fails() {
        let call = Inst::Call {
            target_pc: 0,
            call: CallOperands {
                ret_slot_local: -3,
                ..Default::default()
            }
            .into(),
        };
        let insts = alloc::vec![Inst::LocalAddr(-4), call];
        let mut f = func(insts, alloc::vec![block(0..2, Terminator::Return(None))]);
        f.locals = 2;
        fails(&f, "slot -3 is in use and outside of a frame of 2 cells");
        f.over_aligned = alloc::vec![crate::badc_codegen::ir::RegionMember {
            slot: -3,
            off: 0,
            align: 32,
            size: 64,
        }]
        .into();
        assert_eq!(check(&f), Ok(()));
    }

    /// `v0, v1; AggParts(v0, v1); call(parts: v1, v0)`.
    #[test]
    fn a_call_naming_other_parts_than_its_aggregate_fails() {
        let call = Inst::Call {
            target_pc: 0,
            call: CallOperands {
                args: alloc::vec![2],
                parts: alloc::vec![1, 0],
                ..Default::default()
            }
            .into(),
        };
        let parts = Inst::AggParts {
            desc: 0,
            parts: alloc::vec![0, 1],
            fp_mask: 0,
        };
        let insts = alloc::vec![Inst::Imm(1), Inst::Imm(2), parts, call];
        let f = func(insts, alloc::vec![block(0..4, Terminator::Return(None))]);
        fails(
            &f,
            "call v3 names parts [1, 0] where its AggParts read [0, 1]",
        );
    }

    #[test]
    fn a_read_from_a_block_that_does_not_dominate_fails() {
        let f = diamond(alloc::vec![add(1, 0)]);
        fails(&f, "v1 of block 1, which does not dominate block 3");
    }

    #[test]
    fn a_read_of_an_instruction_no_block_holds_fails() {
        let f = func(
            alloc::vec![Inst::Imm(4), add(0, 0)],
            alloc::vec![block(1..2, Terminator::Return(Some(1)))],
        );
        fails(&f, "v0, which no block holds");
    }

    #[test]
    fn an_operand_that_is_no_value_fails() {
        let f = func(
            alloc::vec![Inst::Imm(4), add(0, NO_VALUE)],
            alloc::vec![block(0..2, Terminator::Return(Some(1)))],
        );
        fails(&f, "v1 reads no value");
        let f = func(
            alloc::vec![Inst::Imm(4)],
            alloc::vec![
                block(
                    0..1,
                    Terminator::Bz {
                        cond: NO_VALUE,
                        target: 1,
                        fall_through: 1,
                    }
                ),
                block(1..1, Terminator::Return(Some(0))),
            ],
        );
        fails(&f, "block 0 ends reading no value");
        let f = diamond(alloc::vec![phi(alloc::vec![(1, NO_VALUE), (2, 2)])]);
        fails(&f, "phi v3 takes no value over the edge from block 1");
    }

    /// A `void` return and a block's exit value are the positions that
    /// may be empty.
    #[test]
    fn a_void_return_and_an_empty_exit_value_pass() {
        let f = func(
            alloc::vec![Inst::Imm(4)],
            alloc::vec![block(0..1, Terminator::Return(None))],
        );
        assert_eq!(check(&f), Ok(()));
    }

    #[test]
    fn a_function_that_returns_a_value_from_one_block_only_fails() {
        let blocks = alloc::vec![
            block(0..1, Terminator::Return(Some(0))),
            block(1..1, Terminator::Return(None)),
        ];
        let f = func(alloc::vec![Inst::Imm(4)], blocks);
        fails(&f, "block 0 returns a value and block 1 returns none");
    }

    #[test]
    fn a_phi_from_a_block_that_is_no_predecessor_fails() {
        let f = diamond(alloc::vec![phi(alloc::vec![(1, 1), (0, 0)])]);
        fails(&f, "takes a value from block 0, no predecessor of block 3");
    }

    #[test]
    fn a_phi_missing_a_predecessor_fails() {
        let f = diamond(alloc::vec![phi(alloc::vec![(1, 1)])]);
        fails(&f, "takes no value from block 2");
    }

    #[test]
    fn a_phi_value_undefined_at_its_edge_fails() {
        let f = diamond(alloc::vec![phi(alloc::vec![(1, 2), (2, 2)])]);
        fails(&f, "over the edge from block 1 v2 of block 2");
    }

    #[test]
    fn a_phi_after_another_instruction_fails() {
        let f = diamond(alloc::vec![add(0, 0), phi(alloc::vec![(1, 1), (2, 2)])]);
        fails(&f, "phi v4 follows another instruction of block 3");
    }

    #[test]
    fn overlapping_ranges_fail() {
        let f = func(
            alloc::vec![Inst::Imm(1), Inst::Imm(2)],
            alloc::vec![
                block(0..2, Terminator::Jmp(1)),
                block(1..2, Terminator::Return(Some(1))),
            ],
        );
        fails(&f, "blocks 0 and 1 both hold v1");
    }

    #[test]
    fn an_empty_block_inside_another_fails() {
        let f = func(
            alloc::vec![Inst::Imm(1), Inst::Imm(2)],
            alloc::vec![
                block(0..2, Terminator::Jmp(1)),
                block(1..1, Terminator::Return(None)),
            ],
        );
        fails(&f, "empty block 1 starts at v1, inside block 0");
    }

    #[test]
    fn a_range_past_the_tape_fails() {
        let f = func(
            alloc::vec![Inst::Imm(1)],
            alloc::vec![block(0..2, Terminator::Return(Some(0)))],
        );
        fails(&f, "block 0 holds 0..2 of a 1-instruction tape");
    }

    #[test]
    fn a_branch_past_the_last_block_fails() {
        let f = func(
            alloc::vec![Inst::Imm(1)],
            alloc::vec![block(0..1, Terminator::Jmp(5))],
        );
        fails(&f, "block 0 branches to block 5 of 1");
    }

    #[test]
    #[should_panic(expected = "SSA check after `some::pass`: `f`: v0 reads v1")]
    fn a_failed_check_names_the_pass_and_the_function() {
        let f = func(
            alloc::vec![add(1, 1), Inst::Imm(4)],
            alloc::vec![block(0..2, Terminator::Return(Some(0)))],
        );
        after_pass(&[f], "some::pass");
    }

    fn tail_call(void: bool) -> Inst {
        Inst::CallIndirect {
            target: 0,
            call: alloc::boxed::Box::new(CallOperands {
                must_tail: true,
                ret_slot_local: if void { 0 } else { -2 },
                ..Default::default()
            }),
        }
    }

    /// A required tail call is the value its block returns, with only
    /// lifetime markers after it, or ends a block returning nothing; an
    /// aggregate one is returned.
    #[test]
    fn a_required_tail_call_is_what_its_block_returns() {
        let one = |insts, ret| FunctionSsa {
            locals: 2,
            ..func(insts, alloc::vec![block(0..3, Terminator::Return(ret))])
        };
        let lifetime = Inst::LifetimeEnd(-1);
        let ok = one(
            alloc::vec![Inst::Imm(1), tail_call(false), lifetime.clone()],
            Some(1),
        );
        assert_eq!(check(&ok), Ok(()));
        let void = one(alloc::vec![Inst::Imm(1), tail_call(true), lifetime], None);
        assert_eq!(check(&void), Ok(()));
        let what = "is not what its block returns";
        fails(
            &one(
                alloc::vec![Inst::Imm(1), tail_call(false), Inst::Imm(2)],
                Some(1),
            ),
            what,
        );
        fails(
            &one(
                alloc::vec![Inst::Imm(1), tail_call(false), add(1, 0)],
                Some(2),
            ),
            what,
        );
        fails(
            &one(
                alloc::vec![Inst::Imm(1), tail_call(false), Inst::Imm(2)],
                None,
            ),
            what,
        );
        let mut variadic = ok.clone();
        variadic.is_variadic = true;
        fails(&variadic, "variadic");
        let mut twice = ok;
        twice.has_returns_twice_call = true;
        assert_eq!(check(&twice), Ok(()));
    }

    fn load(kind: LoadKind) -> Inst {
        Inst::Load {
            addr: 0,
            disp: 0,
            kind,
            volatile: false,
            align: 8,
            pc_rel: false,
        }
    }

    #[test]
    fn an_fp_load_read_as_an_integer_operand_fails() {
        let f = func(
            alloc::vec![Inst::Imm(64), load(LoadKind::F64), add(1, 0)],
            alloc::vec![block(0..3, Terminator::Return(Some(2)))],
        );
        fails(&f, "v2 Binop reads v1 Load where it takes an integer value");
        let f = func(
            alloc::vec![Inst::Imm(64), load(LoadKind::I64), add(1, 0)],
            alloc::vec![block(0..3, Terminator::Return(Some(2)))],
        );
        check(&f).expect("an integer load");
        let fadd = Inst::Binop {
            op: crate::badc_codegen::ir::BinOp::Fadd,
            lhs: 0,
            rhs: 0,
        };
        let f = func(
            alloc::vec![Inst::Imm(64), fadd],
            alloc::vec![block(0..2, Terminator::Return(Some(1)))],
        );
        check(&f).expect("a constant's bits in an FP position");
    }

    #[test]
    fn a_call_argument_outside_its_fp_mask_file_fails() {
        let call = |mask: u64| Inst::Call {
            target_pc: 0,
            call: alloc::boxed::Box::new(CallOperands {
                args: alloc::vec![1],
                fixed_args: 1,
                fp_arg_mask: crate::badc_codegen::ir::FpMask::from_bits(mask),
                ..Default::default()
            }),
        };
        let f = func(
            alloc::vec![Inst::Imm(64), load(LoadKind::F64), call(0)],
            alloc::vec![block(0..3, Terminator::Return(Some(2)))],
        );
        fails(&f, "v2 Call reads v1 Load where it takes an integer value");
        let f = func(
            alloc::vec![Inst::Imm(64), load(LoadKind::F64), call(1)],
            alloc::vec![block(0..3, Terminator::Return(Some(2)))],
        );
        check(&f).expect("an FP argument");
    }

    /// The pipeline's output passes the checks on both architectures
    /// when a release build asks for them.
    #[cfg(all(feature = "headers", feature = "optimizer"))]
    #[test]
    fn the_optimized_pipeline_passes_under_the_flag() {
        let src = "struct P { long a, b; };\n\
            static long get(struct P *p, int i) { return i & 1 ? p->a : p->b; }\n\
            long run(long n) { struct P p[1] = {{ n, 2 }}; long s = 0;\n\
            for (int i = 0; i < n; i++) { switch (i % 3) { case 0: s += get(p, i); break;\n\
            case 1: s -= i; break; default: if (s > 9) goto out; } }\n\
            out: return s; }\n";
        for &target in crate::badc_codegen::test_targets::ELF_TARGETS {
            let opts = crate::CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true);
            let program = crate::Compiler::with_options(String::from(src), target, opts)
                .compile()
                .expect("compile");
            let native = crate::NativeOptions {
                output_kind: crate::OutputKind::Relocatable,
                ..crate::NativeOptions::new()
                    .with_optimize()
                    .with_verify_ssa()
            };
            crate::badc_codegen::lower_for(&program, target, native).expect("lower");
        }
    }
}
