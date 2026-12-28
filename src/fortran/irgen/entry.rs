//! The procedures of a subprogram with ENTRY statements (F2018 15.6.2.6) forward their
//! arguments to its master, which does all the work of the call.

use alloc::collections::BTreeMap;
use alloc::string::String;

use crate::Target;
use crate::badc_codegen::ir::{StoreKind, ValueId};
use crate::badc_codegen::ssa::build::SsaBuilder;

use crate::fortran::hir::*;
use crate::fortran::parser::entry::SELECTOR;

use super::expr::{CallArgBuf, call_direct};
use super::{
    ModuleIrGen, ProcAbi, RetAbi, configure_builder_ret_abi, load_store_for_scalar_on,
    unpack_abi_params,
};

/// For each user dummy of `proc` by name: its parameter, its ABI word, and the word of
/// its hidden length.
fn dummy_words<'p>(
    proc: &'p HirProc,
    abi: &ProcAbi,
) -> BTreeMap<&'p str, (usize, usize, Option<usize>)> {
    let names: BTreeMap<usize, &str> = (proc.locals.iter())
        .filter_map(|l| match l.storage {
            LocalStorage::Param { param_index } => Some((param_index, l.name.as_str())),
            _ => None,
        })
        .collect();
    let user = proc
        .params
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.is_alt_return);
    (user.zip(&abi.user_param_slots))
        .filter_map(|((i, _), &word)| {
            let len = (abi.char_len_slots.iter())
                .find(|(p, _)| *p == i)
                .map(|(_, w)| *w);
            Some((*names.get(&i)?, (i, word, len)))
        })
        .collect()
}

/// Lower thunk `pid`: call `master` with `selector` and the thunk's dummies at the
/// positions of the master's dummies of the same names, absent ones null, and return
/// the master's result as the thunk's. Every argument and result word is forwarded as
/// is, so the master alone does what a call does on entry and on return.
pub(crate) fn lower_entry_thunk(
    m: &mut ModuleIrGen<'_>,
    pid: ProcId,
    master: ProcId,
    selector: u32,
) {
    let hir = m.hir;
    let (proc, mproc) = (&hir.procs[pid.0 as usize], &hir.procs[master.0 as usize]);
    let (abi, mabi) = (m.proc_abis[&pid].clone(), m.proc_abis[&master].clone());
    let (target, ptr) = (m.target, m.ptr_size());
    let ent_pc = m.proc_pcs[&pid];
    let mut b = m.builder(ent_pc, abi.slots.len());
    if let Some(src) = super::stmt::src_at(m, proc.source_file, proc.span) {
        b.set_src(src);
    }
    b.set_name(proc.link_name.clone());
    b.set_param_widths(abi.widths);
    if !abi.extra_widths.is_empty() {
        b.set_extra_param_widths(abi.extra_widths.clone());
    }
    for (i, s) in abi.slots.iter().enumerate() {
        if s.is_fp {
            b.mark_param_fp(i);
        }
    }
    configure_builder_ret_abi(&mut b, &abi.ret, target, false);
    let (incoming, _) = unpack_abi_params(
        &mut b,
        &abi.slots,
        &abi.aggs,
        &abi.fp_mask,
        abi.widths,
        target,
    );

    let mut buf = CallArgBuf::new(ptr);
    let mut ret_slot = None;
    match &mabi.ret {
        RetAbi::CharHidden => {
            buf.push(incoming[0], false, ptr);
            buf.push(incoming[1], false, 8);
        }
        RetAbi::HiddenPtr if !abi.ret.takes_out_ptr() => {
            let base = proc.ret_type.base;
            let size = hir.types.base_size_of(base).max(1) as i64;
            let s = b.alloc_synthetic_struct(size, hir.types.base_align_of(base).max(1) as i64);
            ret_slot = Some(s);
            buf.push(b.local_addr(s), false, ptr);
        }
        RetAbi::ComplexOutPtr { .. } | RetAbi::HiddenPtr => {
            buf.push(incoming[0], false, ptr);
        }
        RetAbi::ComplexRegs { kind, .. } => {
            let k = i64::from(*kind);
            ret_slot = Some(b.alloc_synthetic_struct(2 * k, k));
        }
        _ => {}
    }
    let own = dummy_words(proc, &abi);
    let theirs = dummy_words(mproc, &mabi);
    let by_word: BTreeMap<usize, (&str, usize)> = (theirs.iter())
        .map(|(name, &(i, word, _))| (word, (*name, i)))
        .collect();
    for &word in &mabi.user_param_slots {
        let slot = &mabi.slots[word];
        let Some(&(name, i)) = by_word.get(&word) else {
            buf.push(b.imm(0), slot.is_fp, slot.bytes);
            continue;
        };
        let v = if name == SELECTOR {
            b.imm(i64::from(selector))
        } else if let Some(&(ti, tword, _)) = own.get(name) {
            let (tp, p) = (&proc.params[ti], &mproc.params[i]);
            let by_value = |p: &HirParam| param_passed_by_value(&p.ty, p.is_value, p.is_optional);
            if by_value(tp) && !by_value(p) {
                spill(&mut b, incoming[tword], tp, target)
            } else {
                incoming[tword]
            }
        } else {
            b.imm(0)
        };
        buf.push(v, slot.is_fp, slot.bytes);
    }
    for &(i, _) in &mabi.char_len_slots {
        let len = (theirs.iter().find(|(_, t)| t.0 == i))
            .and_then(|(name, _)| own.get(name)?.2)
            .map_or_else(|| b.imm(0), |w| incoming[w]);
        buf.push(len, false, 8);
    }
    let res = call_direct(
        &mut b,
        m.proc_pcs[&master],
        buf,
        &mabi.ret,
        ret_slot,
        target,
    );
    forward_result(
        &mut b, res, ret_slot, &abi.ret, &mabi.ret, &incoming, target,
    );
    b.close_dead_blocks();
    b.place_region_members();
    let mut func = b.finish();
    func.end_pc = ent_pc + 1;
    m.ssa_funcs.push(func);
}

/// The address of a copy of the by-value argument `v`, for a master dummy that is
/// optional and so passed by reference.
fn spill(b: &mut SsaBuilder, v: ValueId, p: &HirParam, target: Target) -> ValueId {
    let (_, sk, _, _, bytes) = load_store_for_scalar_on(p.ty.base, target);
    let s = b.alloc_synthetic_struct(i64::from(bytes).max(8), 8);
    let addr = b.local_addr(s);
    b.store(addr, v, sk);
    addr
}

/// Return the master's result `res` as the thunk's. A master whose results differ in
/// type returns their storage as a 64-bit integer, which the thunk reads in its type.
fn forward_result(
    b: &mut SsaBuilder,
    res: ValueId,
    ret_slot: Option<i64>,
    ret: &RetAbi,
    master_ret: &RetAbi,
    incoming: &[ValueId],
    target: Target,
) {
    let windows_out = matches!(target, Target::PeX64(_));
    let bits = |b: &mut SsaBuilder| {
        let s = b.alloc_synthetic_struct(16, 8);
        let addr = b.local_addr(s);
        b.store(addr, res, StoreKind::I64);
        addr
    };
    match (ret, master_ret) {
        (RetAbi::Scalar(bt), master_ret) => {
            let (lk, _, _, is_f32, _) = load_store_for_scalar_on(*bt, target);
            let v = if matches!(master_ret, RetAbi::Scalar(m) if m == bt) {
                res
            } else {
                let addr = bits(b);
                b.load(addr, lk)
            };
            let v = if is_f32 { b.mark_f32(v) } else { v };
            b.return_(v);
        }
        (RetAbi::ComplexRegs { .. }, RetAbi::Scalar(_)) => {
            let addr = bits(b);
            b.return_(addr);
        }
        (RetAbi::ComplexRegs { .. }, _) => {
            let addr = match ret_slot {
                Some(s) => b.local_addr(s),
                None => b.imm(0),
            };
            b.return_(addr);
        }
        (RetAbi::ComplexOutPtr { .. }, master_ret) => {
            if matches!(master_ret, RetAbi::Scalar(_)) {
                b.store(incoming[0], res, StoreKind::I64);
            }
            if windows_out {
                b.return_(incoming[0]);
            } else {
                b.return_none();
            }
        }
        (RetAbi::CStruct { .. }, _) if ret.takes_out_ptr() => b.return_(incoming[0]),
        (RetAbi::CStruct { .. }, _) => {
            let addr = match ret_slot {
                Some(s) => b.local_addr(s),
                None => b.imm(0),
            };
            b.return_(addr);
        }
        (RetAbi::AltReturnI32, _) => b.return_(res),
        (RetAbi::Void | RetAbi::CharHidden | RetAbi::HiddenPtr, _) => b.return_none(),
    }
}

/// Each ENTRY has its own name. The shared body takes the original
/// subprogram's name from the thunk with selector zero.
pub(crate) fn debug_names(hir: &HirProgram) -> BTreeMap<String, String> {
    let mut names = BTreeMap::new();
    for p in &hir.procs {
        if p.is_external_only || matches!(p.entry, Some(HirEntry::Master)) || p.name.is_empty() {
            continue;
        }
        if p.link_name != p.name {
            names.insert(p.link_name.clone(), p.name.clone());
        }
        if let Some(HirEntry::Thunk {
            master,
            selector: 0,
        }) = p.entry
        {
            names.insert(
                hir.procs[master.0 as usize].link_name.clone(),
                p.name.clone(),
            );
        }
    }
    names
}
