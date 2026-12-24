//! `-mno-sse` / `-mgeneral-regs-only` withhold the floating-point and
//! SIMD registers. A `float` or `double` loaded only to be stored moves
//! through a general register as an integer of its width; any other
//! floating-point value a function computes or passes, a `long double` in
//! memory included, is refused, as gcc's `-mgeneral-regs-only` refuses it.

use crate::badc_codegen::abi_classify::{
    AggClass, FlatField, RegClass, ScalarKind, classify_aggregate,
};
use crate::badc_codegen::ir::{FunctionSsa, Inst, LoadKind, NO_VALUE, StoreKind, ValueId};
use crate::badc_codegen::ssa::operands::compute_use_counts;
use crate::badc_codegen::ssa::reg_alloc::produces_fp_result;
use alloc::vec::Vec;

/// The store kind copying a floating-point load, and the integer kinds.
fn copy_kinds(kind: LoadKind) -> Option<(StoreKind, LoadKind, StoreKind)> {
    match kind {
        LoadKind::F64 => Some((StoreKind::F64, LoadKind::I64, StoreKind::I64)),
        LoadKind::F32 => Some((StoreKind::F32, LoadKind::U32, StoreKind::I32)),
        _ => None,
    }
}

/// The value a store writes, its kind, and whether `v` forms its address.
fn stored(inst: &Inst, v: ValueId) -> Option<(ValueId, StoreKind, bool)> {
    match *inst {
        Inst::Store {
            addr, value, kind, ..
        } => Some((value, kind, addr == v)),
        Inst::StoreLocal { value, kind, .. } => Some((value, kind, false)),
        Inst::StoreIndexed {
            base,
            index,
            value,
            kind,
            ..
        } => Some((value, kind, base == v || index == v)),
        _ => None,
    }
}

/// Whether `func` or a call in it passes a `long double` or a register FP part.
fn fp_register_aggregate(func: &FunctionSsa, target: crate::badc_codegen::target::Target) -> bool {
    let in_fp = |agg: Option<u32>, abi, is_return| {
        agg.is_some_and(|i| {
            let desc = &func.agg_descs[i as usize];
            let wide = |f: &FlatField| matches!(f.kind, ScalarKind::F80 | ScalarKind::F128);
            desc.fields.iter().any(wide)
                || match classify_aggregate(desc, abi, is_return) {
                    AggClass::Regs(classes) => (classes.iter())
                        .any(|c| !matches!(c, RegClass::Integer | RegClass::NoClass)),
                    AggClass::Scalable { .. } => true,
                    AggClass::ByRef | AggClass::ByStack | AggClass::ReturnIndirect => false,
                }
        })
    };
    let own = target.abi_for(func.conv);
    in_fp(func.ret_agg, own, true)
        || func.param_aggs.iter().any(|&a| in_fp(a, own, false))
        || func.insts.iter().any(|inst| match inst {
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                let abi = target.abi_for(inst.call_conv().unwrap_or_default());
                in_fp(call.ret_agg, abi, true)
                    || call.arg_aggs.iter().any(|&a| in_fp(a, abi, false))
            }
            _ => false,
        })
}

/// Move `func`'s floating-point copies through general registers; an
/// error when a floating-point value is left that the function computes.
pub(crate) fn run(
    func: &mut FunctionSsa,
    target: crate::badc_codegen::target::Target,
) -> Result<(), ()> {
    if fp_register_aggregate(func, target) {
        return Err(());
    }
    let uses = compute_use_counts(func);
    // Per load: the store kind copying it, while every read is such a store.
    let mut copy: Vec<_> = func
        .insts
        .iter()
        .map(|inst| match inst {
            Inst::Load { kind, .. }
            | Inst::LoadLocal { kind, .. }
            | Inst::LoadIndexed { kind, .. } => copy_kinds(*kind),
            _ => None,
        })
        .collect();
    for (j, inst) in func.insts.iter().enumerate() {
        inst.for_each_operand(|v| {
            if let Some(slot) = copy.get_mut(v as usize)
                && let Some((want, _, _)) = *slot
                && !matches!(stored(inst, v), Some((value, kind, false))
                    if value == v && kind == want && uses[j] == 0)
            {
                *slot = None;
            }
        });
    }
    for block in &func.blocks {
        block.terminator.for_each_operand(|v| {
            if let Some(slot) = copy.get_mut(v as usize) {
                *slot = None;
            }
        });
    }
    for j in 0..func.insts.len() {
        if let Some((_, load, _)) = copy[j] {
            if let Inst::Load { kind, .. }
            | Inst::LoadLocal { kind, .. }
            | Inst::LoadIndexed { kind, .. } = &mut func.insts[j]
            {
                *kind = load;
            }
        } else if let Some((src, _, _)) = stored(&func.insts[j], NO_VALUE)
            && let Some(Some((_, _, store))) = copy.get(src as usize)
            && let Inst::Store { kind, .. }
            | Inst::StoreLocal { kind, .. }
            | Inst::StoreIndexed { kind, .. } = &mut func.insts[j]
        {
            *kind = *store;
        }
    }
    let live = |i: usize| uses[i] > 0 || !func.is_pure(&func.insts[i]);
    if (0..func.insts.len()).any(|i| produces_fp_result(&func.insts[i]) && live(i)) {
        return Err(());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_code_keeps_its_body_revision() {
        let mut f = FunctionSsa {
            insts: alloc::vec![Inst::Imm(7)].into(),
            ..Default::default()
        };
        let key = f.body_key();
        run(&mut f, crate::badc_codegen::Target::LinuxAarch64).unwrap();
        assert!(key == f.body_key());
    }
}
