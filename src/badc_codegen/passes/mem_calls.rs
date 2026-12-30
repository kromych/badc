//! Calls of the C library that copy, fill, or compare a few bytes.
//!
//! The frontends expand such a call when its size is a constant in the source. Where only
//! inlining makes it one, this pass puts loads and stores in place of the call, within the same
//! limits. A program without the reserved meaning of the names (C17 7.1.3; `-ffreestanding`,
//! `-fno-builtin`) keeps its calls.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::badc_codegen::ir::{
    BinOp, FunctionSsa, Inst, LoadKind, MAX_MEM_FILL_ACCESSES, StoreKind, Terminator, ValueId,
};
use crate::badc_codegen::library_fns::{LibraryCalls, LibraryFn};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::program::Program;
use crate::badc_codegen::ssa::tape::{self, At, Insertion};

/// The most bytes of a block copy or a block fill with zeros.
const MAX_BLOCK: i64 = 256;
/// The most values that are in registers between the loads and the stores of a move.
const MAX_MOVE_ACCESSES: usize = 8;
/// The most loads from each of two blocks in place of a test whether they are equal.
const MAX_COMPARE_ACCESSES: usize = 4;

pub(crate) fn run(funcs: &mut [FunctionSsa], program: &Program) {
    let library = LibraryCalls::of(program);
    if !library.is_empty() || program.target.is_wasm() {
        crate::badc_codegen::ssa::pool::for_each_mut(funcs, |f| run_one(f, &library));
    }
}

/// The most loads or stores that take the place of a block copy or fill on WebAssembly.
const MAX_BLOCK_ACCESSES: usize = 8;

/// Puts loads and stores in place of the block copies and fills of a few bytes. For WebAssembly,
/// whose instructions for them check the bounds of the blocks and often call into the engine.
pub(crate) fn expand_blocks(func: &mut FunctionSsa) {
    let mut plan = Plan {
        first: func.insts.len() as ValueId,
        ins: Vec::new(),
    };
    let mut expanded: Vec<ValueId> = Vec::new();
    for v in func.blocks.iter().flat_map(|b| b.inst_range.clone()) {
        let (dst, src, size, align) = match func.insts[v as usize] {
            Inst::Mcpy {
                dst,
                src,
                size,
                align,
            } => (dst, Some(src), size, align),
            Inst::Mzero { dst, size, align } => (dst, None, size, align),
            _ => continue,
        };
        let accesses = overlapping(size);
        if accesses.is_empty() || accesses.len() > MAX_BLOCK_ACCESSES {
            continue;
        }
        let at = At::Before(v);
        for (disp, width) in accesses {
            let align = misalignment(align, disp, width);
            let value = match src {
                Some(src) => plan.push(at, load((src, disp), width, align)),
                None => plan.push(at, Inst::Imm(0)),
            };
            plan.push(at, store((dst, disp), width, align, value));
        }
        expanded.push(v);
    }
    if expanded.is_empty() {
        return;
    }
    let rewrite = tape::insert(func, &plan.ins);
    for v in expanded {
        func.blank(rewrite.remap[v as usize] as usize);
    }
}

/// The offsets and widths of accesses that cover `size` bytes. An odd rest is covered with some
/// of the bytes before it.
fn overlapping(size: i64) -> Vec<(i32, u32)> {
    let (mut at, mut out) = (0, Vec::new());
    while at < size && out.len() <= MAX_BLOCK_ACCESSES {
        let left = size - at;
        let covers = |w: &i64| *w >= left && *w <= size;
        let width = match [4, 8].into_iter().find(covers) {
            Some(width) if left < 8 && left.count_ones() > 1 => {
                at = size - width;
                width
            }
            _ => [8, 4, 2, 1].into_iter().find(|w| *w <= left).unwrap_or(1),
        };
        out.push((at as i32, width as u32));
        at += width;
    }
    out
}

/// Puts the bulk memory instructions of WebAssembly in place of the calls that are left.
pub(crate) fn to_bulk_memory(funcs: &mut [FunctionSsa], program: &Program) {
    let library = LibraryCalls::of(program);
    if library.is_empty() {
        return;
    }
    for func in funcs {
        let mut results: Vec<(ValueId, ValueId)> = Vec::new();
        for v in func.blocks.iter().flat_map(|b| b.inst_range.clone()) {
            if let Some((callee, &[to, ..])) = library.get(func, &func.insts[v as usize])
                && callee.fills_memory()
            {
                results.push((v, to));
            }
        }
        results.sort_unstable();
        for &(v, _) in &results {
            let Some((callee, args)) = library.get(func, &func.insts[v as usize]) else {
                continue;
            };
            let kind = match callee {
                LibraryFn::Memset => Intrinsic::WasmMemoryFill,
                _ => Intrinsic::WasmMemoryCopy,
            };
            let (kind, args) = (kind as i64, args.to_vec());
            func.blank(v as usize);
            func.insts[v as usize] = Inst::Intrinsic { kind, args };
        }
        // The functions return their first argument, which can be such a result.
        func.map_operands(|mut v| {
            while let Ok(i) = results.binary_search_by_key(&v, |&(call, _)| call) {
                v = results[i].1;
            }
            v
        });
    }
}

/// The library function that a bulk memory instruction does the work of.
fn bulk_memory(inst: &Inst) -> Option<(LibraryFn, &[ValueId])> {
    let Inst::Intrinsic { kind, args } = inst else {
        return None;
    };
    match Intrinsic::from_i64(*kind)? {
        Intrinsic::WasmMemoryCopy => Some((LibraryFn::Memmove, args)),
        Intrinsic::WasmMemoryFill => Some((LibraryFn::Memset, args)),
        _ => None,
    }
}

fn run_one(func: &mut FunctionSsa, library: &LibraryCalls) {
    compare_words(func, library);
    let mut expanded: Vec<(ValueId, ValueId)> = Vec::new();
    let mut plan = Plan {
        first: func.insts.len() as ValueId,
        ins: Vec::new(),
    };
    for v in func.blocks.iter().flat_map(|b| b.inst_range.clone()) {
        let inst = &func.insts[v as usize];
        let called = library.get(func, inst).or_else(|| bulk_memory(inst));
        let Some((callee, &[dst, from, size])) = called else {
            continue;
        };
        let Inst::Imm(size) = func.insts[size as usize] else {
            continue;
        };
        if !callee.fills_memory() {
            continue;
        }
        if plan.expand(func, At::Before(v), callee, dst, from, size) {
            expanded.push((v, dst));
        }
    }
    if expanded.is_empty() {
        return;
    }
    expanded.sort_unstable();
    let rewrite = tape::insert(func, &plan.ins);
    // The functions return their first argument.
    let result = |v: ValueId| {
        let mut v = v;
        while let Ok(i) =
            expanded.binary_search_by_key(&v, |&(call, _)| rewrite.remap[call as usize])
        {
            v = rewrite.remap[expanded[i].1 as usize];
        }
        v
    };
    for inst in &mut func.insts {
        inst.for_each_operand_mut(|v| *v = result(*v));
    }
    for block in &mut func.blocks {
        block.terminator.for_each_operand_mut(|v| *v = result(*v));
    }
    for &(call, _) in &expanded {
        func.blank(rewrite.remap[call as usize] as usize);
    }
    super::invokes::run_one(func);
}

/// Compares words in place of the calls that compare a few bytes, if nothing asks for more than
/// whether they are equal. No bytes are equal in any case.
fn compare_words(func: &mut FunctionSsa, library: &LibraryCalls) {
    let mut calls: BTreeMap<ValueId, [ValueId; 2]> = BTreeMap::new();
    let mut sizes: Vec<(ValueId, i64)> = Vec::new();
    for v in func.blocks.iter().flat_map(|b| b.inst_range.clone()) {
        if let Some((LibraryFn::Memcmp | LibraryFn::Bcmp, &[a, b, size])) =
            library.get(func, &func.insts[v as usize])
            && let Inst::Imm(size) = func.insts[size as usize]
            && size >= 0
            && overlapping(size).len() <= MAX_COMPARE_ACCESSES
        {
            calls.insert(v, [a, b]);
            sizes.push((v, size));
        }
    }
    if calls.is_empty() {
        return;
    }
    let ordered = asked_for_order(func, calls.keys().copied());
    sizes.retain(|(call, size)| *size == 0 || !ordered.contains(call));
    let mut plan = Plan {
        first: func.insts.len() as ValueId,
        ins: Vec::new(),
    };
    let results: Vec<(ValueId, usize)> = (sizes.iter())
        .map(|&(call, size)| {
            plan.differ(func, At::Before(call), calls[&call], size);
            (call, plan.ins.len() - 1)
        })
        .collect();
    if results.is_empty() {
        return;
    }
    let rewrite = tape::insert(func, &plan.ins);
    let results: BTreeMap<ValueId, ValueId> = (results.iter())
        .map(|&(call, result)| (rewrite.remap[call as usize], rewrite.ids[result]))
        .collect();
    func.map_operands(|v| results.get(&v).copied().unwrap_or(v));
    for &call in results.keys() {
        func.blank(call as usize);
    }
    super::invokes::run_one(func);
}

/// Those of `calls` whose result is used for more than to test whether it is zero.
fn asked_for_order(func: &FunctionSsa, calls: impl Iterator<Item = ValueId>) -> BTreeSet<ValueId> {
    // An `int` that is zero stays so when it is extended, and one that is not does, too.
    let mut results: BTreeMap<ValueId, ValueId> = calls.map(|v| (v, v)).collect();
    let insts = || func.blocks.iter().flat_map(|b| b.inst_range.clone());
    loop {
        let known = results.len();
        for v in insts() {
            if let Inst::Extend { value, .. } = func.insts[v as usize]
                && let Some(&call) = results.get(&value)
            {
                results.insert(v, call);
            }
        }
        if results.len() == known {
            break;
        }
    }
    let mut ordered = BTreeSet::new();
    let mut note = |v: ValueId| ordered.extend(results.get(&v));
    for v in insts() {
        match &func.insts[v as usize] {
            Inst::Extend { .. }
            | Inst::BinopI {
                op: BinOp::Eq | BinOp::Ne,
                rhs_imm: 0,
                ..
            } => {}
            inst => inst.for_each_operand(&mut note),
        }
    }
    for block in &func.blocks {
        match block.terminator {
            Terminator::Bz { .. } | Terminator::Bnz { .. } => {}
            terminator => terminator.for_each_operand(&mut note),
        }
    }
    ordered
}

/// The instructions in place of the calls.
struct Plan {
    /// The number of the first of them.
    first: ValueId,
    ins: Vec<Insertion>,
}

impl Plan {
    fn push(&mut self, at: At, inst: Inst) -> ValueId {
        self.ins.push(Insertion {
            at,
            inst,
            is_f32: false,
            copy_of: None,
        });
        self.first + self.ins.len() as ValueId - 1
    }

    /// Whether the blocks of `size` bytes at two addresses differ. The last instruction has the
    /// answer.
    fn differ(&mut self, func: &FunctionSsa, at: At, blocks: [ValueId; 2], size: i64) {
        let mut all = None;
        let accesses = overlapping(size);
        for &(disp, width) in &accesses {
            let [lhs, rhs] = blocks.map(|from| {
                let align = bound(func, (from, disp), width);
                self.push(at, load((from, disp), width, align))
            });
            let op = if accesses.len() == 1 {
                BinOp::Ne
            } else {
                BinOp::Xor
            };
            let bits = self.push(at, Inst::Binop { op, lhs, rhs });
            all = Some(match all {
                None => bits,
                Some(lhs) => self.push(
                    at,
                    Inst::Binop {
                        op: BinOp::Or,
                        lhs,
                        rhs: bits,
                    },
                ),
            });
        }
        match all {
            None => {
                self.push(at, Inst::Imm(0));
            }
            Some(lhs) if accesses.len() > 1 => {
                self.push(
                    at,
                    Inst::BinopI {
                        op: BinOp::Ne,
                        lhs,
                        rhs_imm: 0,
                    },
                );
            }
            Some(_) => {}
        }
    }

    /// Puts the call before `at` in instructions, unless it is too large for that. `from` is the
    /// address of the source or the byte of a fill.
    fn expand(
        &mut self,
        func: &FunctionSsa,
        at: At,
        callee: LibraryFn,
        dst: ValueId,
        from: ValueId,
        size: i64,
    ) -> bool {
        if size == 0 {
            return true;
        }
        let pieces = pieces(size);
        if callee == LibraryFn::Memset {
            let Inst::Imm(byte) = func.insts[from as usize] else {
                return false;
            };
            if byte as u8 == 0 && pieces.len() > 1 && size <= MAX_BLOCK {
                let align = alignment(func, dst);
                self.push(at, Inst::Mzero { dst, size, align });
                return true;
            }
            if size < 0 || pieces.len() as i64 > MAX_MEM_FILL_ACCESSES {
                return false;
            }
            let bytes = i64::from_ne_bytes([byte as u8; 8]);
            for (disp, width) in pieces {
                let value = match width {
                    8 => bytes,
                    _ => bytes & ((1 << (8 * width)) - 1),
                };
                let value = self.push(at, Inst::Imm(value));
                let align = bound(func, (dst, disp), width);
                self.push(at, store((dst, disp), width, align, value));
            }
            return true;
        }
        if callee == LibraryFn::Memcpy && pieces.len() > 1 {
            if !(0..=MAX_BLOCK).contains(&size) {
                return false;
            }
            let align = alignment(func, dst).min(alignment(func, from));
            let src = from;
            self.push(
                at,
                Inst::Mcpy {
                    dst,
                    src,
                    size,
                    align,
                },
            );
            return true;
        }
        if size < 0 || pieces.len() > MAX_MOVE_ACCESSES {
            return false;
        }
        // All of the source is read before a part of the destination is written.
        let read = |&(disp, width): &(i32, u32)| {
            let align = bound(func, (from, disp), width);
            self.push(at, load((from, disp), width, align))
        };
        let values: Vec<ValueId> = pieces.iter().map(read).collect();
        for ((disp, width), value) in pieces.into_iter().zip(values) {
            let align = bound(func, (dst, disp), width);
            self.push(at, store((dst, disp), width, align, value));
        }
        true
    }
}

fn load((addr, disp): (ValueId, i32), width: u32, align: u8) -> Inst {
    Inst::Load {
        addr,
        disp,
        kind: match width {
            1 => LoadKind::U8,
            2 => LoadKind::U16,
            4 => LoadKind::U32,
            _ => LoadKind::I64,
        },
        volatile: false,
        align,
        pc_rel: false,
    }
}

fn store((addr, disp): (ValueId, i32), width: u32, align: u8, value: ValueId) -> Inst {
    Inst::Store {
        addr,
        disp,
        value,
        kind: match width {
            1 => StoreKind::I8,
            2 => StoreKind::I16,
            4 => StoreKind::I32,
            _ => StoreKind::I64,
        },
        volatile: false,
        align,
        pc_rel: false,
    }
}

/// The offsets and the widths of the accesses for `size` bytes, the widest first.
fn pieces(size: i64) -> Vec<(i32, u32)> {
    let (mut at, mut out) = (0, Vec::new());
    while at < size && out.len() <= MAX_BLOCK as usize {
        let width = [8, 4, 2, 1].into_iter().find(|w| *w <= size - at);
        let width = width.unwrap_or(1);
        out.push((at as i32, width as u32));
        at += width;
    }
    out
}

/// The alignment that the address `v` has: that of the frame slots, or none that is known.
fn alignment(func: &FunctionSsa, v: ValueId) -> u32 {
    let (mut v, mut disp) = (v, 0);
    loop {
        match func.insts[v as usize] {
            Inst::LocalAddr(_) => return 1 << (disp | 8i64).trailing_zeros(),
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            } => (v, disp) = (lhs, disp.wrapping_add(rhs_imm)),
            _ => return 1,
        }
    }
}

/// The `align` of an access of `width` bytes: 0 if the address has the alignment of the width.
fn bound(func: &FunctionSsa, (addr, disp): (ValueId, i32), width: u32) -> u8 {
    misalignment(alignment(func, addr), disp, width)
}

/// [`bound`], `disp` bytes from an address that has the alignment `of`.
fn misalignment(of: u32, disp: i32, width: u32) -> u8 {
    let align = 1 << (disp | of as i32).trailing_zeros();
    if align >= width { 0 } else { align as u8 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::FpMask;
    use crate::badc_codegen::ssa::build::SsaBuilder;
    use crate::badc_codegen::ssa::verify;

    /// Calls the function 0 with a constant size and returns its result.
    fn calls(from: impl Fn(&mut SsaBuilder) -> ValueId, size: i64) -> FunctionSsa {
        let mut b = SsaBuilder::hand_built(1, 2, false);
        let dst = b.param_ref(0, LoadKind::I64);
        let from = from(&mut b);
        let size = b.imm(size);
        let call = b.call_ext(0, alloc::vec![dst, from, size], FpMask::EMPTY, false);
        b.return_(call);
        b.finish()
    }

    fn after(mut f: FunctionSsa, kind: LibraryFn) -> Vec<Inst> {
        run_one(&mut f, &LibraryCalls::binding(0, kind));
        verify::check(&f).unwrap();
        let ids = f.blocks.iter().flat_map(|b| b.inst_range.clone());
        ids.map(|v| f.insts[v as usize].clone()).collect()
    }

    fn count(insts: &[Inst], is_it: impl Fn(&Inst) -> bool) -> usize {
        insts.iter().filter(|i| is_it(i)).count()
    }

    #[test]
    fn a_copy_of_one_word_is_a_load_and_a_store() {
        let source = |b: &mut SsaBuilder| b.param_ref(1, LoadKind::I64);
        for kind in [LibraryFn::Memcpy, LibraryFn::Memmove] {
            let insts = after(calls(source, 4), kind);
            assert_eq!(count(&insts, |i| matches!(i, Inst::CallExt { .. })), 0);
            let is_load = |i: &Inst| {
                matches!(
                    i,
                    Inst::Load {
                        kind: LoadKind::U32,
                        align: 1,
                        ..
                    }
                )
            };
            assert_eq!(count(&insts, is_load), 1);
            let is_store = |i: &Inst| {
                matches!(
                    i,
                    Inst::Store {
                        kind: StoreKind::I32,
                        ..
                    }
                )
            };
            assert_eq!(count(&insts, is_store), 1);
        }
    }

    /// A test whether a few bytes are equal compares words. The call stays if its sign is asked
    /// for, too, or if it compares more.
    #[test]
    fn a_short_test_for_equality_compares_words() {
        let compared = |size: i64, asks_order: bool| {
            let mut b = SsaBuilder::hand_built(1, 2, false);
            let [lhs, rhs] = [0, 1].map(|i| b.param_ref(i, LoadKind::I64));
            let n = b.imm(size);
            let args = alloc::vec![lhs, rhs, n];
            let call = b.call_ext(0, args, FpMask::EMPTY, false);
            let order = b.extend(call, LoadKind::I32);
            let mut result = b.binop_imm(BinOp::Eq, order, 0);
            if asks_order {
                let is_less = b.binop_imm(BinOp::Lt, order, 0);
                result = b.binop(BinOp::Add, result, is_less);
            }
            b.return_(result);
            let insts = after(b.finish(), LibraryFn::Memcmp);
            let calls = count(&insts, |i| matches!(i, Inst::CallExt { .. }));
            (calls, count(&insts, |i| matches!(i, Inst::Load { .. })))
        };
        let loads = [
            (1, 2),
            (2, 2),
            (3, 4),
            (4, 2),
            (7, 4),
            (8, 2),
            (16, 4),
            (31, 8),
        ];
        for (size, loads) in loads {
            assert_eq!(compared(size, false), (0, loads), "{size} bytes");
            assert_eq!(compared(size, true), (1, 0), "{size} bytes");
        }
        assert_eq!(compared(33, false), (1, 0));
        assert_eq!(compared(0, true), (0, 0));
        assert_eq!(compared(-1, false), (1, 0));
    }

    /// Every byte is covered, by accesses that lie in the block: one that
    /// takes some twice instead of two for an odd rest.
    #[test]
    fn short_blocks_take_few_accesses() {
        for size in 0..=80 {
            let accesses = overlapping(size);
            let bytes = |&(at, width): &(i32, u32)| i64::from(at)..i64::from(at) + i64::from(width);
            let covered: alloc::collections::BTreeSet<i64> =
                accesses.iter().flat_map(bytes).collect();
            if accesses.len() <= MAX_BLOCK_ACCESSES {
                assert!(covered.into_iter().eq(0..size), "{size}: {accesses:?}");
            }
        }
        let widths = |size| overlapping(size).iter().map(|a| a.1).collect::<Vec<u32>>();
        assert_eq!(widths(3), [2, 1]);
        assert_eq!(widths(7), [4, 4]);
        assert_eq!(widths(13), [8, 8]);
        assert_eq!(widths(33), [8, 8, 8, 8, 1]);
        assert_eq!(widths(64).len(), MAX_BLOCK_ACCESSES);
        assert!(widths(65).len() > MAX_BLOCK_ACCESSES);
    }

    /// Each load is stored before the next one, and the accesses state the
    /// alignment that the block has.
    #[test]
    fn a_short_copy_and_a_fill_are_loads_and_stores() {
        let expanded = |size| {
            let mut b = SsaBuilder::hand_built(1, 2, false);
            let dst = b.param_ref(0, LoadKind::I64);
            let src = b.param_ref(1, LoadKind::I64);
            b.mcpy(dst, src, size, 4);
            b.mzero(src, size, 8);
            b.return_(dst);
            let mut f = b.finish();
            expand_blocks(&mut f);
            verify::check(&f).unwrap();
            let ids = f.blocks.iter().flat_map(|b| b.inst_range.clone());
            let insts = ids.map(|v| f.insts[v as usize].clone());
            insts.collect::<Vec<Inst>>()
        };
        let is_block = |i: &Inst| matches!(i, Inst::Mcpy { .. } | Inst::Mzero { .. });
        let insts = expanded(20);
        assert_eq!(count(&insts, is_block), 0);
        let accesses: Vec<(i32, u8, bool)> = (insts.iter())
            .filter_map(|i| match *i {
                Inst::Load { disp, align, .. } => Some((disp, align, true)),
                Inst::Store { disp, align, .. } => Some((disp, align, false)),
                _ => None,
            })
            .collect();
        let copied = [(0, 4), (8, 4), (16, 0)];
        let copied = copied.map(|(at, align)| [(at, align, true), (at, align, false)]);
        let filled = [(0, 0, false), (8, 0, false), (16, 0, false)];
        assert_eq!(accesses, [copied.as_flattened(), &filled].concat());
        assert_eq!(count(&expanded(65), is_block), 2);
    }

    /// A bulk memory instruction of a constant size is a call like the others.
    #[test]
    fn a_bulk_move_of_a_few_bytes_reads_before_it_writes() {
        let mut b = SsaBuilder::hand_built(1, 2, false);
        let dst = b.param_ref(0, LoadKind::I64);
        let src = b.param_ref(1, LoadKind::I64);
        let size = b.imm(12);
        let copy = Intrinsic::WasmMemoryCopy as i64;
        let moved = b.intrinsic(copy, alloc::vec![dst, src, size]);
        b.return_(moved);
        let insts = after(b.finish(), LibraryFn::Memcpy);
        let order: Vec<bool> = (insts.iter())
            .filter_map(|i| match i {
                Inst::Load { .. } => Some(true),
                Inst::Store { .. } => Some(false),
                _ => None,
            })
            .collect();
        assert_eq!(order, [true, true, false, false]);
        assert_eq!(count(&insts, |i| matches!(i, Inst::Intrinsic { .. })), 0);
    }

    #[test]
    fn a_move_reads_everything_before_it_writes() {
        let source = |b: &mut SsaBuilder| b.param_ref(1, LoadKind::I64);
        let insts = after(calls(source, 15), LibraryFn::Memmove);
        let is_store = |i: &Inst| matches!(i, Inst::Store { .. });
        let first = insts.iter().position(is_store).unwrap();
        assert_eq!(
            count(&insts[..first], |i| matches!(i, Inst::Load { .. })),
            4
        );
        assert_eq!(count(&insts[first..], is_store), 4);
    }

    #[test]
    fn large_and_unknown_sizes_stay_calls() {
        let source = |b: &mut SsaBuilder| b.param_ref(1, LoadKind::I64);
        let is_call = |i: &Inst| matches!(i, Inst::CallExt { .. });
        for (kind, size) in [
            (LibraryFn::Memcpy, 257),
            (LibraryFn::Memmove, 65),
            (LibraryFn::Memcpy, -1),
        ] {
            assert_eq!(
                count(&after(calls(source, size), kind), is_call),
                1,
                "{kind:?} {size}"
            );
        }
        // The byte of a fill has to be known.
        assert_eq!(
            count(&after(calls(source, 8), LibraryFn::Memset), is_call),
            1
        );
    }

    #[test]
    fn a_fill_repeats_its_byte() {
        let insts = after(calls(|b| b.imm(0x1ab), 6), LibraryFn::Memset);
        let bytes: Vec<i64> = insts
            .iter()
            .filter_map(|i| match i {
                Inst::Imm(n) if *n > 0x1ab => Some(*n),
                _ => None,
            })
            .collect();
        assert_eq!(bytes, [0xabab_abab, 0xabab]);
        let zeros = after(calls(|b| b.imm(0), 64), LibraryFn::Memset);
        assert_eq!(
            count(&zeros, |i| matches!(i, Inst::Mzero { size: 64, .. })),
            1
        );
    }
}
