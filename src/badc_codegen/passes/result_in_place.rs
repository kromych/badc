//! Results in memory of the caller.
//!
//! A function whose result does not fit registers gets the address of
//! memory for it, in x8 (AAPCS64 6.9) or as its first argument (System V
//! AMD64 3.2.3, the Microsoft x64 convention). Its caller lets it reach
//! that memory in no other way, and it may write there at any time. The
//! walkers build the result in objects of the frame, which each return
//! copies there.
//!
//! [`make_copies`] turns the copy of a return through x8 into an
//! instruction, so the passes over memory see it as they do one through a
//! parameter. [`run`] follows scalar replacement: the caller's memory
//! takes the place of a returned object, and the copies go. A call whose
//! own result is the object hands the address on. Another object that is
//! returned elsewhere can still be copied there.

use alloc::vec;
use alloc::vec::Vec;

use super::owned_params::relocate;
use crate::badc_codegen::abi_classify::fp_member_layout;
use crate::badc_codegen::ir::{BinOp, Block, FunctionSsa, Inst, LoadKind, Terminator, ValueId};
use crate::badc_codegen::ssa::operands::accessed;
use crate::badc_codegen::ssa::slot_coalesce::shares_storage;
use crate::badc_codegen::ssa::tape::{self, At, Insertion};

/// Argument cell of the first parameter.
const FIRST_PARAM: i64 = 2;

fn insertion(at: At, inst: Inst) -> Insertion {
    Insertion {
        at,
        inst,
        is_f32: false,
        copy_of: None,
    }
}

/// The place ahead of all code.
fn at_entry(func: &FunctionSsa) -> At {
    let entry = &func.blocks[0].inst_range;
    match entry.is_empty() {
        true => At::Empty(0),
        false => At::Before(entry.start),
    }
}

/// Take the address of the caller's memory at the entry, and copy the
/// result of each return through x8 there, which the return then hands
/// over.
pub(crate) fn make_copies(func: &mut FunctionSsa) {
    if func.result_param && !func.is_variadic {
        take_parameter(func);
    }
    let (slot, Some(ai)) = (func.indirect_result_slot, func.ret_agg) else {
        return;
    };
    // A required tail call puts its result there itself.
    let is_tail_call =
        |v: ValueId| (func.insts[v as usize].call_operands()).is_some_and(|c| c.must_tail);
    let returns: Vec<(usize, ValueId)> = (func.blocks.iter().enumerate())
        .filter_map(|(b, block)| match block.terminator {
            Terminator::Return(Some(v)) if !is_tail_call(v) => Some((b, v)),
            _ => None,
        })
        .collect();
    if slot == 0 || returns.is_empty() {
        return;
    }
    let desc = &func.agg_descs[ai as usize];
    let (size, align) = (i64::from(desc.size), desc.align);
    let n = func.insts.len() as ValueId;
    let address = Inst::LoadLocal {
        off: slot,
        disp: 0,
        kind: LoadKind::I64,
        volatile: false,
    };
    let mut ins = vec![insertion(at_entry(func), address)];
    for &(b, v) in &returns {
        // The markers that end the lifetimes of the frame come last.
        let range = func.blocks[b].inst_range.clone();
        let is_marker = |i: &ValueId| func.insts[*i as usize].is_lifetime_marker();
        let last = range.clone().rev().find(|i| *i == v || !is_marker(i));
        let at = match last {
            Some(i) => At::After(i),
            None if range.is_empty() => At::Empty(b as u32),
            None => At::Before(range.start),
        };
        let src = match func.insts[v as usize] {
            Inst::LocalAddr(s) => {
                ins.push(insertion(at, Inst::LocalAddr(s)));
                n + ins.len() as ValueId - 1
            }
            _ => v,
        };
        let copy = Inst::Mcpy {
            dst: n,
            src,
            size,
            align,
        };
        ins.push(insertion(at, copy));
    }
    let address = tape::insert(func, &ins).ids[0];
    for (b, _) in returns {
        func.blocks[b].terminator = Terminator::Return(Some(address));
    }
}

/// Read the parameter with the address once instead of from its cell at each
/// return.
fn take_parameter(func: &mut FunctionSsa) {
    let kind = func.insts.iter().find_map(|i| match *i {
        Inst::LoadLocal {
            off: FIRST_PARAM,
            disp: 0,
            kind,
            volatile: false,
        } => Some(kind),
        _ => None,
    });
    let is_written = func.insts.iter().any(|i| {
        matches!(
            i,
            Inst::StoreLocal {
                off: FIRST_PARAM,
                ..
            } | Inst::LocalAddr(FIRST_PARAM)
        )
    });
    let Some(kind) = kind.filter(|_| !is_written) else {
        return;
    };
    let parameter = insertion(at_entry(func), Inst::ParamRef { idx: 0, kind });
    let address = tape::insert(func, &[parameter]).ids[0];
    let is_read: Vec<bool> = (func.insts.iter())
        .map(|i| {
            matches!(
                i,
                Inst::LoadLocal {
                    off: FIRST_PARAM,
                    ..
                }
            )
        })
        .collect();
    func.map_operands(|v| match is_read.get(v as usize) {
        Some(true) => address,
        _ => v,
    });
    for (v, _) in is_read.iter().enumerate().filter(|(_, r)| **r) {
        func.blank(v);
    }
}

/// Whether `v` is the address of the caller's memory for the result.
pub(crate) fn is_result_address(func: &FunctionSsa, v: ValueId) -> bool {
    match func.insts.get(v as usize) {
        Some(&Inst::LoadLocal {
            off,
            disp: 0,
            kind: LoadKind::I64 | LoadKind::U32,
            ..
        }) => match func.result_param {
            true => off == FIRST_PARAM,
            false => off < 0 && off == func.indirect_result_slot,
        },
        Some(Inst::ParamRef { idx: 0, .. }) => func.result_param,
        Some(&Inst::Copy { value, .. }) => is_result_address(func, value),
        _ => false,
    }
}

/// An object that returns copy to the caller's memory.
struct Returned {
    base: i64,
    size: i64,
    align: u32,
    copies: Vec<ValueId>,
    /// Its address in the caller's memory, from the entry block.
    address: ValueId,
}

impl Returned {
    fn cells(&self) -> i64 {
        (self.size + 7) / 8
    }

    fn holds(&self, slot: i64) -> bool {
        (self.base..self.base + self.cells()).contains(&slot)
    }
}

/// Whether `inst` computes a value without memory, or names a slot.
fn is_silent(inst: &Inst) -> bool {
    matches!(
        inst,
        Inst::Imm(_)
            | Inst::ImmData(_)
            | Inst::ImmCode(_)
            | Inst::LocalAddr(_)
            | Inst::ParamRef { .. }
            | Inst::LoadLocal { .. }
            | Inst::Binop { .. }
            | Inst::BinopI { .. }
            | Inst::Copy { .. }
            | Inst::Extend { .. }
            | Inst::LifetimeEnd(_)
            | Inst::AllocaInit(_)
    )
}

/// The objects that returns copy, those that more returns copy first.
fn returned(func: &FunctionSsa) -> Vec<Returned> {
    let mut found: Vec<Returned> = Vec::new();
    let mut entry = func.blocks[0].inst_range.clone();
    let Some(address) = entry.find(|&i| is_result_address(func, i)) else {
        return found;
    };
    for block in &func.blocks {
        // A return of nothing hands over no object (C17 6.9.1p12).
        let Terminator::Return(Some(v)) = block.terminator else {
            continue;
        };
        if !is_result_address(func, v) {
            return Vec::new();
        }
        // An object that is built there already has no copy.
        let mut before = block.inst_range.clone().rev();
        let Some(copy) = before.find(|&i| !is_silent(&func.insts[i as usize])) else {
            continue;
        };
        let Inst::Mcpy {
            dst,
            src,
            size,
            align,
        } = func.insts[copy as usize]
        else {
            continue;
        };
        let Inst::LocalAddr(base) = func.insts[src as usize] else {
            continue;
        };
        if !is_result_address(func, dst) {
            continue;
        }
        let same = |r: &&mut Returned| (r.base, r.size, r.align) == (base, size, align);
        match found.iter_mut().find(same) {
            Some(r) => r.copies.push(copy),
            None => found.push(Returned {
                base,
                size,
                align,
                copies: vec![copy],
                address,
            }),
        }
    }
    found.sort_by_key(|r| core::cmp::Reverse(r.copies.len()));
    found
}

/// The slot and the offset that an address names.
fn base_of(func: &FunctionSsa, v: ValueId) -> Option<(i64, i64)> {
    match *func.insts.get(v as usize)? {
        Inst::LocalAddr(s) => Some((s, 0)),
        Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm,
        } => base_of(func, lhs).map(|(s, o)| (s, o.wrapping_add(rhs_imm))),
        Inst::Copy { value, .. } => base_of(func, value),
        _ => None,
    }
}

/// Whether `v` is an address in the caller's memory for the result.
fn is_in_result(func: &FunctionSsa, v: ValueId) -> bool {
    match func.insts.get(v as usize) {
        Some(&Inst::BinopI {
            op: BinOp::Add,
            lhs,
            ..
        }) => is_in_result(func, lhs),
        _ => is_result_address(func, v),
    }
}

/// Whether the storage of the object is ordinary and its accesses stay inside
/// its bytes, behind the address.
fn is_plain(func: &FunctionSsa, r: &Returned) -> bool {
    let cells = r.cells();
    let recorded = (func.multi_cell_slots.iter()).any(|&(b, c)| b == r.base && c == cells);
    let is_whole = r.base < 0 && (recorded || cells == 1);
    let holds = |s: &i64| r.holds(*s);
    if !is_whole
        || !shares_storage(func)
        || func.has_seh()
        || func.param_local_slots.iter().any(holds)
        || func.vector_objects.iter().any(holds)
        || func.over_aligned.iter().any(|m| r.holds(m.slot))
        || r.holds(func.indirect_result_slot)
    {
        return false;
    }
    let names = |v: ValueId| base_of(func, v).filter(|&(s, _)| r.holds(s));
    let ends_inside = |addr: ValueId, disp: i64, width: i64| {
        names(addr).is_none_or(|(s, o)| {
            let at = accessed(o, (s - r.base) * 8 + disp, width);
            at.is_some_and(|at| at.end <= r.size)
        })
    };
    let entry = &func.blocks[0].inst_range;
    let is_early = |i: ValueId| entry.contains(&i) && i < r.address;
    let blocks = func.blocks.iter();
    let mut insts = blocks.flat_map(|b| b.inst_range.clone());
    insts.all(|i| match func.insts[i as usize] {
        Inst::LocalAddr(s) if r.holds(s) => !is_early(i),
        Inst::AllocaInit(s) => !r.holds(s),
        Inst::LoadLocal { off, volatile, .. } if r.holds(off) => !is_early(i) && !volatile,
        Inst::StoreLocal {
            off,
            disp,
            kind,
            volatile,
            ..
        } if r.holds(off) => {
            let end = (off - r.base) * 8 + i64::from(disp) + i64::from(kind.bytes());
            !is_early(i) && !volatile && end <= r.size
        }
        Inst::Load { addr, volatile, .. } => !volatile || names(addr).is_none(),
        Inst::Store {
            addr,
            disp,
            kind,
            volatile,
            ..
        } => {
            (!volatile || names(addr).is_none())
                && ends_inside(addr, i64::from(disp), i64::from(kind.object_bytes()))
        }
        Inst::Mcpy { dst, size, .. } | Inst::Mzero { dst, size, .. } => ends_inside(dst, 0, size),
        // A memory operand can name its slot without the address.
        Inst::InlineAsm { ref args, .. } => !args.iter().any(|&a| names(a).is_some()),
        ref inst => inst.call_operands().is_none_or(|call| match call.ret_agg {
            Some(ai) if r.holds(call.ret_slot_local) => {
                let desc = &func.agg_descs[ai as usize];
                let in_memory = desc.size > 16 && fp_member_layout(desc, true).is_none();
                in_memory && call.ret_slot_local == r.base && func.indirect_result_slot != 0
            }
            _ => true,
        }),
    })
}

/// Whether `inst` does more with an address that `is_it` accepts than to
/// access memory there or to form another address.
fn lets_out(inst: &Inst, is_it: impl Fn(ValueId) -> bool) -> bool {
    match *inst {
        Inst::Load { .. } | Inst::Mcpy { .. } | Inst::Mzero { .. } | Inst::Copy { .. } => false,
        Inst::BinopI { op: BinOp::Add, .. } => false,
        Inst::Store { value, .. } => is_it(value),
        _ => {
            let mut found = false;
            inst.for_each_operand(|v| found |= is_it(v));
            found
        }
    }
}

/// The only block whose instructions name the object.
fn home(func: &FunctionSsa, r: &Returned) -> Option<usize> {
    let names = |i: ValueId| match func.insts[i as usize] {
        Inst::LocalAddr(s) => r.holds(s),
        Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } => r.holds(off),
        ref inst => (inst.call_operands()).is_some_and(|c| r.holds(c.ret_slot_local)),
    };
    let blocks = func.blocks.iter().enumerate();
    let mut named = blocks.filter(|(_, b)| b.inst_range.clone().any(names));
    let first = named.next()?.0;
    named.next().is_none().then_some(first)
}

/// Whether the object can be in the caller's memory. What else is written
/// there is another result, of a block that returns.
fn can_move(func: &FunctionSsa, r: &Returned) -> bool {
    if !is_plain(func, r) {
        return false;
    }
    let is_object = |v| base_of(func, v).is_some_and(|(s, _)| r.holds(s));
    let is_result = |v| is_in_result(func, v);
    let is_private = !func.insts.iter().any(|i| lets_out(i, is_object));
    let home = home(func, r);
    func.blocks.iter().enumerate().all(|(b, block)| {
        let mut insts = block.inst_range.clone();
        match home {
            // The object does not live there.
            Some(h) if h != b => insts.all(|i| !lets_out(&func.insts[i as usize], is_result)),
            _ => leaves_alone(func, r, block, is_private),
        }
    })
}

/// Whether the block leaves the object alone where it writes another result:
/// from the first write on nothing can read the object, which only its own
/// accesses do if it `is_private`.
fn leaves_alone(func: &FunctionSsa, r: &Returned, block: &Block, is_private: bool) -> bool {
    let returns = matches!(block.terminator, Terminator::Return(Some(_)));
    let is_result = |v| is_in_result(func, v);
    let own = func.indirect_result_slot;
    let mut is_written = false;
    for i in block.inst_range.clone() {
        let inst = &func.insts[i as usize];
        if r.copies.contains(&i) {
            continue;
        }
        if lets_out(inst, is_result) {
            return false;
        }
        let hands_on = (inst.call_operands()).is_some_and(|c| own < 0 && c.ret_slot_local == own);
        let (writes, is_fine) = match *inst {
            Inst::Store { addr, .. } => (is_result(addr), true),
            Inst::Mzero { dst, .. } => (is_result(dst), true),
            // The first write can copy any object, a later one those that are
            // certainly another.
            Inst::Mcpy { dst, src, .. } => {
                let is_other = base_of(func, src).is_some_and(|(s, _)| !r.holds(s));
                (is_result(dst), !is_result(src) && (!is_written || is_other))
            }
            Inst::Load { addr, .. } => (false, !is_result(addr)),
            _ => (hands_on, !hands_on || is_private && !is_written),
        };
        let is_quiet = match inst {
            Inst::LoadLocal { off, .. } => !r.holds(*off),
            _ => is_silent(inst),
        };
        if !is_fine || writes && !returns || is_written && !writes && !is_quiet {
            return false;
        }
        is_written |= writes;
    }
    true
}

/// Build the results of `func` in the caller's memory, where that can be
/// done; the frame slots left unused.
pub(crate) fn run(func: &mut FunctionSsa) -> Vec<i64> {
    if !func.result_param && func.indirect_result_slot == 0 {
        return Vec::new();
    }
    let mut freed = Vec::new();
    loop {
        let before = freed.len();
        for r in returned(func) {
            if can_move(func, &r) {
                place(func, &r);
                freed.extend(r.base..r.base + r.cells());
            }
        }
        // An object that was copied to one of these is now copied to the
        // caller's memory.
        if freed.len() == before {
            return freed;
        }
    }
}

/// Put `r` into the caller's memory.
fn place(func: &mut FunctionSsa, r: &Returned) {
    for &copy in &r.copies {
        func.blank(copy as usize);
    }
    let own = func.indirect_result_slot;
    for inst in func.insts.iter_mut() {
        if let Some(call) = inst.call_operands_mut()
            && r.holds(call.ret_slot_local)
        {
            // Without a slot, the address is an argument.
            call.ret_slot_local = if call.ret_agg.is_some() { own } else { 0 };
        }
    }
    let align = if r.align < 8 { r.align as u8 } else { 0 };
    relocate(func, (r.base, r.cells()), align, r.address);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Target;

    const DECLS: &str = "struct Big { long long a[8]; };\n\
        void fill(struct Big *);\n\
        struct Big make(long);\n\
        int setjmp(long *);\n";

    /// The function `f` of `src` for `target` after the passes for its
    /// result, and the slots that [`run`] freed.
    fn run_on(target: Target, src: &str) -> (FunctionSsa, Vec<i64>) {
        let src = alloc::format!("{DECLS}{src} int main(void) {{ return 0; }}");
        let program = (crate::Compiler::with_target(src, target).compile()).expect("compile");
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true);
        let mut funcs = funcs.expect("ssa").into_iter();
        let mut f = funcs.find(|f| f.name == "f").expect("the function");
        crate::badc_codegen::ssa::mem2reg::run(&mut f);
        make_copies(&mut f);
        super::super::copy_elide::run(core::slice::from_mut(&mut f), false);
        let freed = run(&mut f);
        (f, freed)
    }

    const TARGETS: [Target; 3] = [Target::LinuxAarch64, Target::LinuxX64, Target::WindowsX64];

    fn copies(f: &FunctionSsa) -> usize {
        let is_copy = |i: &&Inst| matches!(i, Inst::Mcpy { .. });
        f.insts.iter().filter(is_copy).count()
    }

    /// The object that all returns copy is the caller's memory, also if its
    /// address goes to other functions.
    #[test]
    fn one_returned_object_is_in_the_memory_of_the_caller() {
        for target in TARGETS {
            for src in [
                "struct Big f(long n) { struct Big r; for (int i = 0; i < 8; i++) r.a[i] = n; return r; }",
                "struct Big f(long n) { struct Big r; fill(&r); if (n) return r; r.a[1] = 2; return r; }",
            ] {
                let (f, freed) = run_on(target, src);
                assert_eq!((freed.len(), copies(&f)), (8, 0), "{target:?} {src}");
                let named = |i: &Inst| matches!(i, Inst::LocalAddr(s) if freed.contains(s));
                assert!(!f.insts.iter().any(named), "{target:?} {src}");
            }
        }
    }

    /// An object that is copied to the returned one follows it.
    #[test]
    fn a_copy_of_a_returned_object_is_there_too() {
        for target in TARGETS {
            let src = "struct Big f(long n) { struct Big s, r; fill(&s); s.a[1] = n; r = s; \
                return r; }";
            let (f, freed) = run_on(target, src);
            assert_eq!((freed.len(), copies(&f)), (16, 0), "{target:?}");
        }
    }

    /// An object with volatile accesses and one that a second return of a
    /// call could see keep their copies.
    #[test]
    fn other_returned_objects_stay_in_the_frame() {
        for target in TARGETS {
            for src in [
                "struct Big f(long n) { volatile struct Big r; r.a[0] = n; r.a[1] = n; return *(struct Big *)&r; }",
                "struct Big f(long n) { struct Big r; long env[64]; fill(&r); if (setjmp(env)) r.a[0] = n; return r; }",
            ] {
                let (f, freed) = run_on(target, src);
                assert!(freed.is_empty() && copies(&f) > 0, "{target:?} {src}");
            }
        }
    }

    /// A result that is built in its block goes there too, as long as
    /// nothing reads the object after its first write.
    #[test]
    fn a_second_result_can_be_built_there() {
        for target in TARGETS {
            let src = "struct Big f(long n) { struct Big r; fill(&r); \
                if (n) { long x = r.a[0], y = r.a[1]; return (struct Big){{ n, x, y }}; } \
                r.a[2] = 1; return r; }";
            let (f, freed) = run_on(target, src);
            assert_eq!((freed.len(), copies(&f)), (8, 0), "{target:?}");
        }
    }

    /// One of two returned objects is there, and the other one is copied.
    #[test]
    fn one_of_two_returned_objects_is_built_there() {
        for target in TARGETS {
            let src = "struct Big f(long n) { struct Big r, s; fill(&r); fill(&s); \
                if (n) return r; return s; }";
            let (f, freed) = run_on(target, src);
            assert_eq!((freed.len(), copies(&f)), (8, 1), "{target:?}");
        }
    }

    /// Each of two calls builds its result there, as neither result lives
    /// beyond its block.
    #[test]
    fn results_of_calls_in_two_returns_go_there() {
        let src = "struct Big f(long n) { if (n) return make(n); fill(0); return make(2); }";
        // Where the address is an argument, it is like one that gets out.
        for (target, expected) in [(Target::LinuxAarch64, (16, 0)), (Target::LinuxX64, (8, 1))] {
            let (f, freed) = run_on(target, src);
            assert_eq!((freed.len(), copies(&f)), expected, "{target:?}");
        }
    }

    /// Another function builds its result where that of this one goes.
    #[test]
    fn a_call_hands_the_address_of_the_result_on() {
        for src in [
            "struct Big f(long n) { struct Big r = make(n); r.a[1] = 2; return r; }",
            "struct Big f(long n) { return make(n); }",
        ] {
            let (f, freed) = run_on(Target::LinuxAarch64, src);
            assert_eq!((freed.len(), copies(&f)), (8, 0), "{src}");
            let call = f.insts.iter().find_map(Inst::call_operands);
            let slot = call.map(|c| c.ret_slot_local);
            assert_eq!(slot, Some(f.indirect_result_slot), "{src}");
        }
    }
}
