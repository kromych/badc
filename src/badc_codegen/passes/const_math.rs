//! Calls of functions of `<math.h>`, and of `abs`, that need no library.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, FpCastKind, FunctionSsa, Inst, LoadKind, ValueId};
use crate::badc_codegen::library_fns::{LibraryCalls, LibraryFn, MathFn};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::passes::invokes;
use crate::badc_codegen::program::Program;
use crate::badc_codegen::ssa::tape::{self, At, Insertion};
use crate::math::wide;

/// Puts its value, the nearest one of its type, in place of each such call with constant arguments,
/// and the instruction in place of `fabs` and of a `sqrt` of a number that is not less than zero. A
/// call stays if it can set `errno` or raise an exception other than that for an inexact result (C17
/// 7.12.1), and where the program has access to the floating-point environment (C17 7.6.1).
pub(crate) fn run(funcs: &mut [FunctionSsa], program: &Program) {
    let library = LibraryCalls::of(program);
    if !library.is_empty() {
        crate::badc_codegen::ssa::pool::for_each_mut(funcs, |f| run_one(f, &library));
    }
}

fn run_one(func: &mut FunctionSsa, library: &LibraryCalls) {
    select_absolute_values(func, library);
    if func.fenv_access {
        return;
    }
    let mut changed = false;
    for v in 0..func.insts.len() {
        let inst = &func.insts[v];
        if let Some((LibraryFn::Math(callee), args)) = library.get(func, inst)
            && !invokes::cleans_up(inst)
            && let Some(new) = instruction(func, callee, args)
                .or_else(|| value_of(func, callee, args).map(Inst::Imm))
        {
            func.insts[v] = new;
            changed = true;
        }
    }
    if changed {
        super::constfold::run_one(func);
    }
}

/// Puts `x < 0 ? -x : x` in place of each call of `abs` (C17 7.22.6.1).
fn select_absolute_values(func: &mut FunctionSsa, library: &LibraryCalls) {
    let mut ins: Vec<Insertion> = Vec::new();
    let mut calls: Vec<ValueId> = Vec::new();
    for call in func.blocks.iter().flat_map(|b| b.inst_range.clone()) {
        let inst = &func.insts[call as usize];
        let Some((LibraryFn::Abs, &[arg])) = library.get(func, inst) else {
            continue;
        };
        if invokes::cleans_up(inst) {
            continue;
        }
        let first = (func.insts.len() + ins.len()) as ValueId;
        let extend = |value| Inst::Extend {
            value,
            kind: LoadKind::I32,
            nsw: false,
        };
        let is_negative = Inst::BinopI {
            op: BinOp::Lt,
            lhs: first,
            rhs_imm: 0,
        };
        let select = Inst::Select {
            cond: first + 1,
            a: first + 2,
            b: first,
            kind: LoadKind::I64,
        };
        let arg = argument(func, arg);
        let insts = [
            extend(arg),
            is_negative,
            Inst::Neg(first),
            select,
            extend(first + 3),
        ];
        ins.extend(insts.map(|inst| Insertion {
            at: At::Before(call),
            inst,
            is_f32: false,
            copy_of: None,
        }));
        calls.push(call);
    }
    if calls.is_empty() {
        return;
    }
    let rewrite = tape::insert(func, &ins);
    let results: BTreeMap<ValueId, ValueId> = (calls.iter().zip(rewrite.ids.chunks(5)))
        .map(|(&call, ids)| (rewrite.remap[call as usize], ids[4]))
        .collect();
    func.map_operands(|v| results.get(&v).copied().unwrap_or(v));
    for &call in results.keys() {
        func.blank(call as usize);
    }
}

/// The instruction that does what `callee` does with `args`.
fn instruction(func: &FunctionSsa, callee: MathFn, args: &[ValueId]) -> Option<Inst> {
    let &[arg] = args else { return None };
    let arg = argument(func, arg);
    let kind = match (callee.base, callee.is_f32) {
        ("fabs", false) => Intrinsic::Fabs,
        ("fabs", true) => Intrinsic::Fabsf,
        ("sqrt", is_f32) if !may_be_below_zero(func, arg, is_f32, &mut Vec::new()) => {
            match is_f32 {
                false => Intrinsic::Sqrt,
                true => Intrinsic::Sqrtf,
            }
        }
        _ => return None,
    };
    let args = alloc::vec![arg];
    let kind = kind as i64;
    Some(Inst::Intrinsic { kind, args })
}

/// The value of an argument, which the `__builtin_` spelling of a name has in an instruction.
fn argument(func: &FunctionSsa, v: ValueId) -> ValueId {
    match &func.insts[v as usize] {
        Inst::Intrinsic { kind, args } if Intrinsic::is_builtin_arg(*kind) => args[0],
        _ => v,
    }
}

/// The most values that [`may_be_below_zero`] looks at.
const MAX_SEEN: usize = 32;

/// Whether the number `v` may be less than zero, which neither a NaN nor -0.0 is. A value of a loop
/// that is found again, among `seen`, is not if the others of its cycle are not.
fn may_be_below_zero(
    func: &FunctionSsa,
    v: ValueId,
    is_f32: bool,
    seen: &mut Vec<ValueId>,
) -> bool {
    if seen.contains(&v) {
        return false;
    }
    if seen.len() == MAX_SEEN {
        return true;
    }
    seen.push(v);
    let mut may = |v| may_be_below_zero(func, v, is_f32, seen);
    match &func.insts[v as usize] {
        Inst::Imm(bits) if is_f32 => f32::from_bits(*bits as u32) < 0.0,
        Inst::Imm(bits) => f64::from_bits(*bits as u64) < 0.0,
        Inst::Binop { op, lhs, rhs } => match op {
            BinOp::Fmul | BinOp::FmulContractible => lhs != rhs && (may(*lhs) || may(*rhs)),
            BinOp::Fadd => may(*lhs) || may(*rhs),
            _ => true,
        },
        Inst::Select { a, b, .. } => may(*a) || may(*b),
        Inst::Phi { incoming, .. } => incoming.iter().any(|&(_, v)| may(v)),
        Inst::FpCast { kind, value } => match kind {
            FpCastKind::F32ToF64 => may_be_below_zero(func, *value, true, seen),
            FpCastKind::F64ToF32 => may_be_below_zero(func, *value, false, seen),
            kind => *kind != FpCastKind::UIntToFp,
        },
        Inst::Intrinsic { kind, .. } => {
            use Intrinsic::{Fabs, Fabsf, Sqrt, Sqrtf};
            !matches!(
                Intrinsic::from_i64(*kind),
                Some(Fabs | Fabsf | Sqrt | Sqrtf)
            )
        }
        _ => true,
    }
}

/// The bits of the value that `callee` gives for `args`, if they are constants.
fn value_of(func: &FunctionSsa, callee: MathFn, args: &[ValueId]) -> Option<i64> {
    let number = |v: ValueId| match func.insts[argument(func, v) as usize] {
        Inst::Imm(bits) if callee.is_f32 => Some(f64::from(f32::from_bits(bits as u32))),
        Inst::Imm(bits) => Some(f64::from_bits(bits as u64)),
        _ => None,
    };
    let (x, y) = match *args {
        [x] => (number(x)?, 0.0),
        [x, y] => (number(x)?, number(y)?),
        _ => return None,
    };
    let value = wide::constant(callee.base, x, y, callee.is_f32)?;
    Some(match callee.is_f32 {
        true => i64::from((value as f32).to_bits()),
        false => value.to_bits() as i64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{ArgWidths, FpMask};
    use crate::badc_codegen::ssa::build::SsaBuilder;
    use alloc::vec::Vec;

    /// What is left of a call of `name` with constants, whose value the function returns.
    fn call_of(name: &str, args: &[i64], fenv_access: bool) -> Inst {
        let mut b = SsaBuilder::hand_built(1, 0, false);
        let args: Vec<ValueId> = args.iter().map(|&k| b.imm(k)).collect();
        let mut mask = FpMask::EMPTY;
        (0..args.len()).for_each(|i| mask.set(i));
        let is_f32 = name.ends_with('f');
        let mut widths = ArgWidths::default();
        (0..args.len()).for_each(|i| widths.set(i, if is_f32 { 4 } else { 8 }));
        let call = b.call_ext(0, args, mask, true);
        b.set_call_arg_widths(call, widths);
        b.return_(call);
        let mut func = b.finish();
        func.fenv_access = fenv_access;
        left_of(func, call, name)
    }

    /// What the pass leaves of `call`, which names `name`.
    fn left_of(mut func: FunctionSsa, call: ValueId, name: &str) -> Inst {
        let callee = LibraryFn::ALL.iter().find(|f| f.name() == name).unwrap();
        run_one(&mut func, &LibraryCalls::binding(0, *callee));
        func.insts[call as usize].clone()
    }

    #[test]
    fn a_function_of_that_name_with_another_type_is_called() {
        let number = 3.0f64.to_bits() as i64;
        for (name, args, float_args, returns_float, width) in [
            ("pow", 2, 0, false, 4),
            ("exp", 1, 1, false, 8),
            ("log", 1, 0, true, 8),
            ("cos", 2, 2, true, 8),
            ("cos", 1, 1, true, 4),
            ("cosf", 1, 1, true, 8),
        ] {
            let mut b = SsaBuilder::hand_built(1, 0, false);
            let values = (0..args).map(|_| b.imm(number)).collect();
            let (mut mask, mut widths) = (FpMask::EMPTY, ArgWidths::default());
            (0..float_args).for_each(|i| mask.set(i));
            (0..args).for_each(|i| widths.set(i, width));
            let call = b.call_ext(0, values, mask, returns_float);
            b.set_call_arg_widths(call, widths);
            b.return_(call);
            let left = left_of(b.finish(), call, name);
            assert!(matches!(left, Inst::CallExt { .. }), "{name}: {left:?}");
        }
    }

    #[test]
    fn abs_is_a_select_of_an_int() {
        for (width, is_called) in [(4, false), (8, true)] {
            let mut b = SsaBuilder::hand_built(1, 1, false);
            let arg = b.param_ref(0, LoadKind::I32);
            let call = b.call_ext(0, alloc::vec![arg], FpMask::EMPTY, false);
            let mut widths = ArgWidths::default();
            widths.set(0, width);
            b.set_call_arg_widths(call, widths);
            b.return_(call);
            let mut func = b.finish();
            run_one(&mut func, &LibraryCalls::binding(0, LibraryFn::Abs));
            let has = |is: fn(&Inst) -> bool| func.insts.iter().any(is);
            assert_eq!(has(|i| matches!(i, Inst::CallExt { .. })), is_called);
            assert_eq!(has(|i| matches!(i, Inst::Select { .. })), !is_called);
        }
    }

    #[test]
    fn a_call_with_constant_arguments_is_its_value() {
        let of = |x: f64| x.to_bits() as i64;
        let narrow = |x: f32| i64::from(x.to_bits());
        let is = |inst: Inst, bits| matches!(inst, Inst::Imm(k) if k == bits);
        assert!(is(call_of("pow", &[of(3.0), of(4.0)], false), of(81.0)));
        assert!(is(call_of("cos", &[of(0.0)], false), of(1.0)));
        assert!(is(
            call_of("powf", &[narrow(0.5), narrow(-2.0)], false),
            narrow(4.0)
        ));
        // An error, and access to the rounding mode and the exceptions.
        for call in [
            call_of("log", &[of(-1.0)], false),
            call_of("pow", &[of(3.0), of(4.0)], true),
            call_of("strlen", &[8], false),
        ] {
            assert!(matches!(call, Inst::CallExt { .. }), "{call:?}");
        }
    }
}
