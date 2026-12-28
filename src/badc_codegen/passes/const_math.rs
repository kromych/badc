//! Calls of functions of `<math.h>` with constant arguments.

use crate::badc_codegen::ir::{FunctionSsa, Inst, ValueId};
use crate::badc_codegen::library_fns::{LibraryCalls, LibraryFn, MathFn};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::passes::invokes;
use crate::badc_codegen::program::Program;
use crate::math::wide;

/// Puts its value, the nearest one of its type, in place of each such call. A call stays if it can set
/// `errno` or raise an exception other than that for an inexact result (C17 7.12.1), and where the
/// program has access to the floating-point environment (C17 7.6.1).
pub(crate) fn run(funcs: &mut [FunctionSsa], program: &Program) {
    let library = LibraryCalls::of(program);
    if !library.is_empty() {
        crate::badc_codegen::ssa::pool::for_each_mut(funcs, |f| run_one(f, &library));
    }
}

fn run_one(func: &mut FunctionSsa, library: &LibraryCalls) {
    if func.fenv_access {
        return;
    }
    let mut changed = false;
    for v in 0..func.insts.len() {
        let inst = &func.insts[v];
        if let Some((LibraryFn::Math(callee), args)) = library.get(func, inst)
            && !invokes::cleans_up(inst)
            && let Some(bits) = value_of(func, callee, args)
        {
            func.insts[v] = Inst::Imm(bits);
            changed = true;
        }
    }
    if changed {
        super::constfold::run_one(func);
    }
}

/// The bits of the value that `callee` gives for `args`, if they are constants.
fn value_of(func: &FunctionSsa, callee: MathFn, args: &[ValueId]) -> Option<i64> {
    let number = |mut v: ValueId| {
        if let Inst::Intrinsic { kind, args } = &func.insts[v as usize]
            && Intrinsic::is_builtin_arg(*kind)
        {
            v = args[0];
        }
        match func.insts[v as usize] {
            Inst::Imm(bits) if callee.is_f32 => Some(f64::from(f32::from_bits(bits as u32))),
            Inst::Imm(bits) => Some(f64::from_bits(bits as u64)),
            _ => None,
        }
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
