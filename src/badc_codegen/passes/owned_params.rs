//! An aggregate the caller passes as the address of a copy the callee owns
//! (AAPCS64 B.4, the Microsoft x64 convention) is copied again on entry
//! into the parameter's slot group, which the body addresses. When the
//! body never writes the group, or where the copy could not be promoted to
//! registers anyway -- its address escapes, or it takes more registers than
//! there are -- the body uses the caller's copy: each access to the group
//! goes through the address the argument holds, and the entry copy goes. A
//! smaller group written only through its own accesses keeps the copy,
//! which scalar replacement promotes.

use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, FunctionSsa, Inst, LoadKind, OwnedParam, ValueId};

/// Use the caller's copy for each qualifying parameter of `func`, where
/// `usable` counts the integer registers a value can have; the frame slots
/// left unused.
pub(crate) fn run(func: &mut FunctionSsa, usable: usize) -> Vec<i64> {
    let params = core::mem::take(&mut func.owned_params);
    let mut freed = Vec::new();
    for p in params {
        match entry_copy(func, &p) {
            Some((copy, addr)) if in_place(func, &p, copy, usable) => {
                func.blank(copy as usize);
                relocate(func, (p.base, p.cells), p.align, addr);
                freed.extend(p.base..p.base + p.cells);
            }
            _ => func.owned_params.push(p),
        }
    }
    freed
}

fn in_group(p: &OwnedParam, slot: i64) -> bool {
    (p.base..p.base + p.cells).contains(&slot)
}

/// The entry block's copy of `p` and the address it reads, which is the
/// argument or what its cell holds.
fn entry_copy(func: &FunctionSsa, p: &OwnedParam) -> Option<(ValueId, ValueId)> {
    let entry = func.blocks.first()?.inst_range.clone();
    entry
        .into_iter()
        .find_map(|v| match func.insts[v as usize] {
            Inst::Mcpy { dst, src, .. }
                if matches!(func.insts[dst as usize], Inst::LocalAddr(b) if b == p.base)
                    && match func.insts[src as usize] {
                        Inst::LoadLocal {
                            off, disp, kind, ..
                        } => (off, disp, kind) == (p.cell, 0, LoadKind::I64),
                        Inst::ParamRef { idx, .. } => 2 + i64::from(idx) == p.cell,
                        _ => false,
                    } =>
            {
                Some((v, src))
            }
            _ => None,
        })
}

/// Whether the body may use the caller's copy: every access to the group
/// follows the entry copy, and the group is never written or stays in
/// memory.
fn in_place(func: &FunctionSsa, p: &OwnedParam, copy: ValueId, usable: usize) -> bool {
    let dst = copy_dst(func, copy);
    let slot_of = |inst: &Inst| match *inst {
        Inst::LocalAddr(s) | Inst::LoadLocal { off: s, .. } | Inst::StoreLocal { off: s, .. } => {
            Some(s)
        }
        _ => None,
    };
    let early = (0..copy)
        .any(|v| v != dst && slot_of(&func.insts[v as usize]).is_some_and(|s| in_group(p, s)));
    if early {
        return false;
    }
    if p.cells > usable as i64 {
        return true;
    }
    // Addresses into the group: its slots' and offsets from them, each
    // listed on the tape ahead of its readers. A phi of one escapes.
    let mut addr = vec![false; func.insts.len()];
    for (v, inst) in func.insts.iter().enumerate() {
        let is_addr = |x: ValueId| addr[x as usize];
        addr[v] = match *inst {
            Inst::LocalAddr(s) => in_group(p, s) && v as ValueId != dst,
            Inst::BinopI {
                op: BinOp::Add | BinOp::Sub,
                lhs,
                ..
            } => is_addr(lhs),
            Inst::Binop {
                op: BinOp::Add,
                lhs,
                rhs,
            } => is_addr(lhs) || is_addr(rhs),
            Inst::Copy { value, .. } => is_addr(value),
            _ => false,
        };
    }
    let is_addr = |x: ValueId| addr.get(x as usize).copied().unwrap_or(false);
    let (mut written, mut escapes) = (false, false);
    for (v, inst) in func.insts.iter().enumerate() {
        match *inst {
            _ if v as ValueId == copy || addr[v] => {}
            Inst::StoreLocal { off, .. } => written |= in_group(p, off),
            Inst::LocalAddr(_) | Inst::LoadLocal { .. } | Inst::Load { .. } => {}
            Inst::LoadIndexed { index, .. } => escapes |= is_addr(index),
            Inst::Store { addr: a, value, .. } => {
                written |= is_addr(a);
                escapes |= is_addr(value);
            }
            Inst::StoreIndexed {
                base, index, value, ..
            } => {
                written |= is_addr(base);
                escapes |= is_addr(index) || is_addr(value);
            }
            Inst::Mcpy { dst, .. } | Inst::Mzero { dst, .. } => written |= is_addr(dst),
            _ => inst.for_each_operand(|o| escapes |= is_addr(o)),
        }
    }
    for block in &func.blocks {
        block.terminator.for_each_operand(|o| escapes |= is_addr(o));
    }
    escapes || !written
}

/// The `LocalAddr` the entry copy writes through.
fn copy_dst(func: &FunctionSsa, copy: ValueId) -> ValueId {
    match func.insts[copy as usize] {
        Inst::Mcpy { dst, .. } => dst,
        _ => crate::badc_codegen::ir::NO_VALUE,
    }
}

/// Point every access to the `cells` slots from `base` at the memory at
/// `addr`, as accesses with the [`Inst::Load`] alignment `align`. The
/// object's own address is `addr` itself, and its slots have no lifetime
/// any more.
pub(super) fn relocate(
    func: &mut FunctionSsa,
    (base, cells): (i64, i64),
    align: u8,
    addr: ValueId,
) {
    let holds = |s: i64| (base..base + cells).contains(&s);
    let disp_of = |s: i64, d: i32| ((s - base) * 8) as i32 + d;
    let mut is_base = vec![false; func.insts.len()];
    for (v, is_base) in is_base.iter_mut().enumerate() {
        let new = match func.insts[v] {
            Inst::LocalAddr(s) if s == base => {
                *is_base = true;
                Inst::Imm(0)
            }
            Inst::LocalAddr(s) if holds(s) => Inst::BinopI {
                op: BinOp::Add,
                lhs: addr,
                rhs_imm: (s - base) * 8,
            },
            Inst::LoadLocal {
                off,
                disp,
                kind,
                volatile,
            } if holds(off) => Inst::Load {
                addr,
                disp: disp_of(off, disp),
                kind,
                volatile,
                align,
                pc_rel: false,
            },
            Inst::StoreLocal {
                off,
                disp,
                value,
                kind,
                volatile,
                ..
            } if holds(off) => Inst::Store {
                addr,
                disp: disp_of(off, disp),
                value,
                kind,
                volatile,
                align,
                pc_rel: false,
            },
            Inst::LifetimeEnd(s) if holds(s) => Inst::Imm(0),
            _ => continue,
        };
        func.insts[v] = new;
    }
    let is_base = |v: ValueId| is_base.get(v as usize).copied().unwrap_or(false);
    func.map_operands(|v| if is_base(v) { addr } else { v });
}
