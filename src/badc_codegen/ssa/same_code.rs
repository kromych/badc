//! Functions of a unit that are the same code.

use alloc::vec::Vec;
use core::hash::{Hash, Hasher};

use crate::badc_codegen::ir::{FunctionSsa, Inst, ScopeHandler, SehScope};
use crate::hash::{FxHasher, HashMap};

/// Calls `f` with the entry of each function that the code names.
pub fn for_each_callee(func: &FunctionSsa, mut f: impl FnMut(usize)) {
    for inst in func.insts.iter() {
        match inst {
            Inst::Call { target_pc: pc, .. } | Inst::ImmCode(pc) => f(*pc),
            _ => {}
        }
    }
    func.seh_scopes
        .iter()
        .filter_map(|s| s.handler.funclet())
        .for_each(f);
}

/// The same with entries that can be changed.
pub fn for_each_callee_mut(func: &mut FunctionSsa, mut f: impl FnMut(&mut usize)) {
    for inst in func.insts.iter_mut() {
        match inst {
            Inst::Call { target_pc: pc, .. } | Inst::ImmCode(pc) => f(pc),
            _ => {}
        }
    }
    for scope in &mut func.seh_scopes {
        match &mut scope.handler {
            ScopeHandler::ExecuteHandler => {}
            ScopeHandler::Filter(pc) | ScopeHandler::Finally(pc) => f(pc),
        }
    }
}

/// The class of each function: functions with the same number are the same code, if those that
/// they name have the same numbers. `may_merge` leaves out functions, and gives a number that
/// tells apart functions that are different whatever their code is.
///
/// All functions with the same instructions begin in one class. A class is divided as long as
/// its functions name others of different classes, so that functions that call each other in the
/// same way stay together.
pub fn classes(
    funcs: &[FunctionSsa],
    may_merge: impl Fn(&FunctionSsa) -> Option<usize>,
) -> Vec<u32> {
    let mut numbers: HashMap<(u64, u64), u32> = HashMap::default();
    let mut callees = Vec::with_capacity(funcs.len());
    let mut classes = Vec::with_capacity(funcs.len());
    let mut alone = 0;
    for func in funcs {
        let key = match may_merge(func) {
            Some(kind) => (digest(func), kind as u64),
            None => {
                alone += 1;
                (alone, u64::MAX)
            }
        };
        let next = numbers.len() as u32;
        classes.push(*numbers.entry(key).or_insert(next));
        let mut named = Vec::new();
        for_each_callee(func, |pc| named.push(pc));
        callees.push(named);
    }
    let at: HashMap<usize, u32> = funcs.iter().map(|f| f.ent_pc).zip(0..).collect();
    let mut count = numbers.len();
    loop {
        let mut numbers: HashMap<(u32, u64), u32> = HashMap::default();
        let class_of = |pc: &usize| match at.get(pc) {
            Some(&i) => (true, classes[i as usize] as usize),
            None => (false, *pc),
        };
        let divided: Vec<u32> = (classes.iter().zip(&callees))
            .map(|(&class, callees)| {
                let mut hasher = FxHasher::default();
                callees.iter().for_each(|pc| class_of(pc).hash(&mut hasher));
                let next = numbers.len() as u32;
                *numbers.entry((class, hasher.finish())).or_insert(next)
            })
            .collect();
        classes = divided;
        if numbers.len() == count {
            break;
        }
        count = numbers.len();
    }
    // The numbers come from hashes.
    let mut first: HashMap<u32, usize> = HashMap::default();
    let is_right = |i: usize| {
        let one = *first.entry(classes[i]).or_insert(i);
        let same = |a: usize, b: usize| match (at.get(&a), at.get(&b)) {
            (Some(&a), Some(&b)) => classes[a as usize] == classes[b as usize],
            _ => a == b,
        };
        one == i || is_same(&funcs[one], &funcs[i], same)
    };
    match (0..funcs.len()).all(is_right) {
        true => classes,
        false => (0..funcs.len() as u32).collect(),
    }
}

/// The parts of a function that make up its code, without its name and place, and without what is
/// computed from the others.
macro_rules! code {
    ($func:expr) => {{
        let FunctionSsa {
            name: _,
            ent_pc: _,
            end_pc: _,
            use_counts: _,
            settled: _,
            cfg: _,
            insts: _,
            seh_scopes: _,
            blocks,
            inst_src,
            locals,
            n_params,
            is_variadic,
            is_inline,
            is_always_inline,
            is_noinline,
            is_naked,
            on_frames,
            is_noreturn,
            conv,
            general_regs_only,
            tls_dynamic,
            is_weak,
            is_internal,
            section,
            patchable_entry,
            type_hash,
            no_instrument,
            no_stack_protector,
            const_params,
            restrict_params,
            param_objects,
            extern_call_refs,
            extern_imm_code_refs,
            extern_imm_data_refs,
            extern_tls_refs,
            f32_values,
            cmp32,
            div32,
            low_word_tests,
            param_fp_mask,
            param_widths,
            extra_param_widths,
            agg_descs,
            param_aggs,
            param_local_slots,
            ret_agg,
            sve_pcs,
            ret_is_fp,
            ret_type_tag,
            ret_low_word,
            short_addresses,
            indirect_result_slot,
            result_param,
            computed_goto_targets,
            label_data_relocs,
            jump_tables,
            synthetic_base,
            multi_cell_slots,
            array_slots,
            vector_objects,
            owned_params,
            unshared,
            over_aligned,
            frame_align,
            realign_region_bytes,
            has_returns_twice_call,
            did_unroll,
            ssp,
            did_inline,
            frees_rbp,
            edges_split,
            fenv_access,
            block_seh,
            predicted,
            funclet_slots,
        } = $func;
        (
            (
                &blocks[..],
                inst_src,
                locals,
                n_params,
                is_variadic,
                is_inline,
                is_always_inline,
            ),
            (
                is_noinline,
                is_naked,
                on_frames,
                is_noreturn,
                conv,
                general_regs_only,
                tls_dynamic,
            ),
            (
                is_weak,
                is_internal,
                section,
                patchable_entry,
                type_hash,
                no_instrument,
            ),
            (
                no_stack_protector,
                const_params,
                restrict_params,
                param_objects,
                extern_call_refs,
            ),
            (
                extern_imm_code_refs,
                extern_imm_data_refs,
                extern_tls_refs,
                &f32_values[..],
            ),
            (
                &cmp32[..],
                &div32[..],
                low_word_tests,
                param_fp_mask,
                param_widths,
            ),
            (
                extra_param_widths,
                agg_descs,
                param_aggs,
                param_local_slots,
                ret_agg,
                sve_pcs,
            ),
            (
                ret_is_fp,
                ret_type_tag,
                ret_low_word,
                short_addresses,
                indirect_result_slot,
                result_param,
            ),
            (
                &computed_goto_targets[..],
                label_data_relocs,
                &jump_tables[..],
                synthetic_base,
            ),
            (
                (
                    multi_cell_slots,
                    array_slots,
                    vector_objects,
                    owned_params,
                    unshared,
                ),
                (
                    over_aligned,
                    frame_align,
                    realign_region_bytes,
                    has_returns_twice_call,
                ),
                (
                    did_unroll,
                    ssp,
                    did_inline,
                    frees_rbp,
                    edges_split,
                    fenv_access,
                ),
                (block_seh, predicted, funclet_slots),
            ),
        )
    }};
}

/// A number for the code of a function, whichever functions it names.
fn digest(func: &FunctionSsa) -> u64 {
    let mut hasher = FxHasher::default();
    code!(func).hash(&mut hasher);
    for inst in func.insts.iter() {
        match inst {
            Inst::Call { call, .. } => (0, call).hash(&mut hasher),
            Inst::ImmCode(_) => 1.hash(&mut hasher),
            inst => (2, inst).hash(&mut hasher),
        }
    }
    let parent = |s: &SehScope| (s.parent, s.target, core::mem::discriminant(&s.handler));
    func.seh_scopes
        .iter()
        .map(parent)
        .for_each(|s| s.hash(&mut hasher));
    hasher.finish()
}

/// Whether two functions are the same code. `same` tells it for those that they name.
fn is_same(a: &FunctionSsa, b: &FunctionSsa, same: impl Fn(usize, usize) -> bool) -> bool {
    let is_same_inst = |(a, b): (&Inst, &Inst)| match (a, b) {
        (
            Inst::Call {
                target_pc: a,
                call: x,
            },
            Inst::Call {
                target_pc: b,
                call: y,
            },
        ) => same(*a, *b) && x == y,
        (Inst::ImmCode(a), Inst::ImmCode(b)) => same(*a, *b),
        (a, b) => a == b,
    };
    let is_same_scope = |(a, b): (&SehScope, &SehScope)| {
        let handlers = match (a.handler, b.handler) {
            (ScopeHandler::Filter(a), ScopeHandler::Filter(b))
            | (ScopeHandler::Finally(a), ScopeHandler::Finally(b)) => same(a, b),
            (a, b) => a == b,
        };
        handlers && (a.parent, a.target) == (b.parent, b.target)
    };
    code!(a) == code!(b)
        && a.insts.len() == b.insts.len()
        && a.insts.iter().zip(b.insts.iter()).all(is_same_inst)
        && a.seh_scopes.len() == b.seh_scopes.len()
        && a.seh_scopes.iter().zip(&b.seh_scopes).all(is_same_scope)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{CallOperands, ValueId};
    use alloc::boxed::Box;
    use alloc::vec;

    fn call(target_pc: usize, args: Vec<ValueId>) -> Inst {
        let call = CallOperands {
            args,
            ..Default::default()
        };
        Inst::Call {
            target_pc,
            call: Box::new(call),
        }
    }

    fn unit(code: Vec<Vec<Inst>>) -> Vec<FunctionSsa> {
        let function = |(i, insts): (usize, Vec<Inst>)| FunctionSsa {
            ent_pc: 10 * i,
            insts: insts.into(),
            ..Default::default()
        };
        code.into_iter().enumerate().map(function).collect()
    }

    /// The functions of each class with more than one, by position.
    fn groups(classes: &[u32]) -> Vec<Vec<usize>> {
        let of = |c: u32| (0..classes.len()).filter(move |&i| classes[i] == c);
        let firsts = (0..classes.len()).filter(|&i| !classes[..i].contains(&classes[i]));
        (firsts.map(|i| of(classes[i]).collect()))
            .filter(|g: &Vec<usize>| g.len() > 1)
            .collect()
    }

    #[test]
    fn functions_are_the_same_if_those_that_they_call_are() {
        let funcs = unit(vec![
            vec![Inst::Imm(1)],
            vec![Inst::Imm(1)],
            vec![Inst::Imm(2)],
            // Calls of these, and of functions that are not in the unit.
            vec![call(0, vec![])],
            vec![call(10, vec![])],
            vec![call(20, vec![])],
            vec![call(7, vec![])],
            vec![call(7, vec![])],
            vec![call(8, vec![])],
            // Each of the first two calls itself, and the next two each other.
            vec![call(90, vec![])],
            vec![call(100, vec![])],
            vec![call(120, vec![])],
            vec![call(110, vec![])],
            // An address is no call, and a call with an argument is another one.
            vec![Inst::ImmCode(0)],
            vec![Inst::ImmCode(10)],
            vec![Inst::Imm(1), call(0, vec![0])],
        ]);
        let expected = [
            vec![0, 1],
            vec![3, 4],
            vec![6, 7],
            vec![9, 10, 11, 12],
            vec![13, 14],
        ];
        assert_eq!(groups(&classes(&funcs, |_| Some(0))), expected);
    }

    #[test]
    fn functions_that_are_kept_apart_keep_their_callers_apart() {
        let funcs = unit(vec![
            vec![Inst::Imm(1)],
            vec![Inst::Imm(1)],
            vec![Inst::Imm(1)],
            vec![call(0, vec![])],
            vec![call(10, vec![])],
            vec![call(20, vec![])],
        ]);
        let kinds = |kinds: [Option<usize>; 6]| groups(&classes(&funcs, |f| kinds[f.ent_pc / 10]));
        let one = Some(0);
        assert_eq!(
            kinds([None, one, one, one, one, one]),
            [vec![1, 2], vec![4, 5]]
        );
        assert_eq!(
            kinds([one, one, Some(1), one, one, one]),
            [vec![0, 1], vec![3, 4]]
        );
        assert_eq!(kinds([one, one, one, None, None, one]), [vec![0, 1, 2]]);
    }
}
