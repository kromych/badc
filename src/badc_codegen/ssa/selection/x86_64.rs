//! Integer condition encodings and inline assembly flag outputs.
use crate::badc_codegen::ir::{BinOp, FunctionSsa, Inst, LoadKind, ValueId};

/// An integer load whose zero test is a compare of its memory operand:
/// one access of the load's own width, which a volatile load, one split
/// under a proven alignment, a segment load and a widening index rule out.
pub(super) fn zero_testable_load(inst: &Inst) -> bool {
    let kind = match inst {
        Inst::Load {
            kind,
            volatile: false,
            align: 0,
            ..
        }
        | Inst::LoadLocal {
            kind,
            volatile: false,
            ..
        }
        | Inst::LoadIndexed {
            kind,
            index_ext: crate::badc_codegen::ir::IndexExt::None,
            ..
        }
        | Inst::SegLoad {
            kind,
            volatile: false,
            ..
        } => *kind,
        _ => return false,
    };
    !matches!(
        kind,
        LoadKind::F32
            | LoadKind::F64
            | LoadKind::F80
            | LoadKind::F128
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
    )
}

/// If `v` is an x86-64 `=@cc*` inline-asm flag output whose statement has no
/// non-value register store-backs that could clobber flags on exit, return its
/// condition-code nibble.
pub(crate) fn asm_flag_output_nibble(func: &FunctionSsa, v: ValueId) -> Option<u8> {
    use crate::badc_codegen::ir::AsmConstraint;
    let (site, op_idx) = match func.insts.get(v as usize)? {
        Inst::InlineAsm { asm, .. } => {
            let first = asm.operands.iter().position(|o| o.value && o.is_output)?;
            (v, first)
        }
        Inst::AsmOut { op, .. } => {
            let mut s = v.checked_sub(1)?;
            loop {
                match func.insts.get(s as usize)? {
                    Inst::InlineAsm { .. } => break (s, *op as usize),
                    Inst::AsmOut { .. } => s = s.checked_sub(1)?,
                    _ => return None,
                }
            }
        }
        _ => return None,
    };
    let Inst::InlineAsm { asm, .. } = func.insts.get(site as usize)? else {
        return None;
    };
    let AsmConstraint::Flags(nibble) = asm.operands.get(op_idx)?.constraint else {
        return None;
    };
    let has_mem_storeback = asm.operands.iter().any(|o| {
        o.is_output
            && !o.value
            && !matches!(
                o.constraint,
                AsmConstraint::Mem | AsmConstraint::MemBase | AsmConstraint::Bound(_)
            )
    });
    if has_mem_storeback {
        return None;
    }
    Some(nibble)
}

/// Whether x86-64 tests the fused mask `imm` with `bt`: its one bit is
/// out of every `test` immediate's reach.
pub(crate) fn x86_mask_takes_bt(imm: i64) -> bool {
    !(0..=u32::MAX as i64).contains(&imm) && i32::try_from(imm).is_err()
}

/// The flag source whose condition can feed a branch or select.
pub(crate) enum Condition {
    Compare(BinOp),
    Mask {
        carry: bool,
    },
    Zero,
    /// The condition code that an instruction leaves its result in.
    Code(u8),
}

/// A memory comparison reads the original load width. A consumer testing
/// just the low word cannot use the flags from a full quadword test.
pub(crate) fn condition(func: &FunctionSsa, v: ValueId, low_word: bool) -> Option<Condition> {
    let inst = func.insts.get(v as usize)?;
    match *inst {
        Inst::BinopI {
            op: BinOp::And,
            rhs_imm,
            ..
        } if super::branch_mask_fuses(rhs_imm, low_word, true) => Some(Condition::Mask {
            carry: x86_mask_takes_bt(rhs_imm),
        }),
        Inst::Binop { op, .. } | Inst::BinopI { op, .. }
            if crate::badc_codegen::ir::is_comparison_op(op) =>
        {
            Some(Condition::Compare(op))
        }
        Inst::InlineAsm { .. } | Inst::AsmOut { .. } => {
            asm_flag_output_nibble(func, v).map(Condition::Code)
        }
        Inst::SimdVal { op, .. } => {
            crate::badc_codegen::simd::flag_condition(op).map(Condition::Code)
        }
        Inst::Load { kind, .. }
        | Inst::LoadLocal { kind, .. }
        | Inst::LoadIndexed { kind, .. }
        | Inst::SegLoad { kind, .. }
            if !(low_word && kind == LoadKind::I64) && zero_testable_load(inst) =>
        {
            Some(Condition::Zero)
        }
        _ => None,
    }
}

/// One comparison supplies CF to the only select reading it. Adding
/// CF uses adc r,0. Adding its complement uses sbb r,-1.
#[derive(Clone, Copy, Debug)]
pub struct CarryIncrement {
    pub base: ValueId,
    pub on_set: bool,
    pub threshold: i64,
}

pub(super) fn carry_increment(
    func: &FunctionSsa,
    counts: &mut [u32],
    places: &[super::Place],
    sel: ValueId,
) -> Option<CarryIncrement> {
    let Inst::Select {
        cond,
        a,
        b,
        kind: LoadKind::I64,
    } = func.insts[sel as usize]
    else {
        return None;
    };
    let Inst::BinopI { op, rhs_imm, .. } = func.insts[cond as usize] else {
        return None;
    };
    let (less, next) = match op {
        BinOp::Ult => (true, false),
        BinOp::Uge => (false, false),
        BinOp::Ule => (true, true),
        BinOp::Ugt => (false, true),
        _ => return None,
    };
    let threshold = if !next {
        rhs_imm
    } else if crate::badc_codegen::passes::narrow::is_cmp32(&func.cmp32, cond) {
        (rhs_imm as u32).checked_add(1)? as i32 as i64
    } else {
        // Keep sign-extended imm32 encodability, including folded loads.
        let t = (rhs_imm as u64).checked_add(1)? as i64;
        i32::try_from(t).ok()?;
        t
    };
    for (inc, base) in [(a, b), (b, a)] {
        if counts[inc as usize] == 1
            && counts[base as usize] >= 2
            && places[base as usize] == places[sel as usize]
            && matches!(places[sel as usize], super::Place::IntReg(_))
            && matches!(func.insts[inc as usize], Inst::BinopI {
                op: BinOp::Add, lhs, rhs_imm: 1
            } if lhs == base)
        {
            counts[inc as usize] = 0;
            counts[base as usize] -= 1;
            return Some(CarryIncrement {
                base,
                on_set: less == (inc == a),
                threshold,
            });
        }
    }
    None
}

/// A load folded into a VEX instruction after coloring.
/// Neither address formation nor the consuming instruction needs scratch.
#[derive(Clone, Copy, Debug)]
pub struct VectorMemory {
    /// The values that form the address, and their registers.
    pub base: (ValueId, u8),
    pub index: Option<(ValueId, u8)>,
    pub disp: i32,
    pub input: u8,
    pub dst: u8,
    pub bytes: u8,
}

impl VectorMemory {
    /// The values whose registers the instruction reads for the address, in
    /// place of the loaded value: the load and its address emit nothing.
    pub fn address(&self) -> impl Iterator<Item = ValueId> {
        core::iter::once(self.base)
            .chain(self.index)
            .map(|(v, _)| v)
    }
}

/// A vectorized column update can load the next column before computing
/// the first product. Delay the read only across ordinary vector reads,
/// arithmetic and address adds that leave the registers of the address intact.
/// No store, volatile access, spill or implicit register write may intervene.
fn can_delay_load(
    func: &FunctionSsa,
    places: &[super::Place],
    between: core::ops::Range<ValueId>,
    address: &[u8],
) -> bool {
    use super::Place::{FpReg, IntReg};
    let reg = |v: ValueId| places[v as usize];
    for pc in between {
        match func.insts[pc as usize] {
            Inst::Binop {
                op: BinOp::Add,
                lhs,
                rhs,
            } if matches!(reg(lhs), IntReg(_))
                && matches!(reg(rhs), IntReg(_))
                && matches!(reg(pc), IntReg(r) if !address.contains(&r)) => {}
            Inst::Load {
                addr,
                kind: LoadKind::V128 | LoadKind::V256,
                volatile: false,
                pc_rel: false,
                ..
            } if matches!(reg(addr), IntReg(_)) && matches!(reg(pc), FpReg(_)) => {}
            Inst::VecBinop {
                op: BinOp::Fmul | BinOp::Fadd | BinOp::Fsub,
                lhs,
                rhs,
                ..
            } if matches!(reg(lhs), FpReg(_))
                && matches!(reg(rhs), FpReg(_))
                && matches!(reg(pc), FpReg(_)) => {}
            _ => return false,
        }
    }
    true
}

/// The operand of `v` that its instruction reads from memory: the second, or
/// the first where the operation commutes.
pub(super) fn vector_memory(
    func: &FunctionSsa,
    first: ValueId,
    v: ValueId,
    counts: &mut [u32],
    places: &[super::Place],
    strict: bool,
) -> Option<VectorMemory> {
    use super::Place::FpReg;
    if v == first || counts[v as usize] == 0 || func.fenv_access {
        return None;
    }
    let FpReg(dst) = places[v as usize] else {
        return None;
    };
    let (a, b, bytes, commutes) = match &func.insts[v as usize] {
        &Inst::VecBinop {
            op,
            lhs,
            rhs,
            bytes,
            ..
        } => {
            let commutes = matches!(
                op,
                BinOp::Add
                    | BinOp::Mul
                    | BinOp::And
                    | BinOp::Or
                    | BinOp::Xor
                    | BinOp::Fadd
                    | BinOp::Fmul
            );
            (lhs, rhs, bytes, commutes)
        }
        Inst::SimdVal {
            op,
            args,
            imm: None,
        } => {
            let row = crate::badc_codegen::simd::get(*op);
            let &[acc, x, y] = args.as_slice() else {
                return None;
            };
            if !matches!(row.mnem, "vfmadd231pd" | "vfmadd231ps")
                || places[acc as usize] != FpReg(dst)
            {
                return None;
            }
            (x, y, row.bytes, true)
        }
        _ => return None,
    };
    let mut fold = |input, load| {
        let at = (first, v, dst, bytes);
        vector_load(func, at, (input, load), counts, places, strict)
    };
    match fold(a, b) {
        None if commutes => fold(b, a),
        folded => folded,
    }
}

/// `load` as the memory operand of `v`, which takes `input` and has its
/// result in register `dst`.
fn vector_load(
    func: &FunctionSsa,
    (first, v, dst, bytes): (ValueId, ValueId, u8, u8),
    (input, load): (ValueId, ValueId),
    counts: &mut [u32],
    places: &[super::Place],
    strict: bool,
) -> Option<VectorMemory> {
    use super::Place::{FpReg, IntReg};
    if load < first
        || load >= v
        || v - load > 8
        || counts[load as usize] != 1
        || !matches!(bytes, 16 | 32)
    {
        return None;
    }
    let FpReg(input) = places[input as usize] else {
        return None;
    };
    let Inst::Load {
        addr,
        kind,
        disp,
        volatile: false,
        align,
        pc_rel: false,
    } = func.insts[load as usize]
    else {
        return None;
    };
    if !matches!(kind, LoadKind::V128 | LoadKind::V256)
        || kind.bytes() != bytes
        || (strict && align != 0 && align < bytes)
    {
        return None;
    }
    let IntReg(at) = places[addr as usize] else {
        return None;
    };
    let mut base = (addr, at);
    let mut index = None;
    // A single-use add of two allocated registers is a SIB address.
    // If the load is not adjacent to the consumer, prove the registers
    // survive the gap before suppressing either definition.
    if load > first
        && addr == load - 1
        && counts[addr as usize] == 1
        && let Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        } = func.insts[addr as usize]
        && let (IntReg(a), IntReg(b)) = (places[lhs as usize], places[rhs as usize])
        && b != 4
    {
        if !can_delay_load(func, places, load + 1..v, &[a, b]) {
            return None;
        }
        base = (lhs, a);
        index = Some((rhs, b));
        counts[addr as usize] = 0;
    } else if !can_delay_load(func, places, load + 1..v, &[at]) {
        return None;
    }
    counts[load as usize] = 0;
    Some(VectorMemory {
        base,
        index,
        disp,
        input,
        dst,
        bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::super::Place;
    use super::*;

    #[test]
    fn vector_memory_respects_boundaries_alignment_and_shared_uses() {
        use crate::badc_codegen::ir::VecLane;
        let mut f = FunctionSsa {
            insts: alloc::vec![
                Inst::Imm(0),
                Inst::Imm(0),
                Inst::Imm(0),
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: 0,
                    rhs: 1
                },
                Inst::Load {
                    addr: 3,
                    kind: LoadKind::V256,
                    align: 8,
                    disp: 16,
                    volatile: false,
                    pc_rel: false
                },
                Inst::VecBinop {
                    op: BinOp::Fadd,
                    lane: VecLane::F64,
                    bytes: 32,
                    lhs: 2,
                    rhs: 4
                },
            ]
            .into(),
            ..Default::default()
        };
        let places = [
            Place::IntReg(7),
            Place::IntReg(1),
            Place::FpReg(1),
            Place::IntReg(0),
            Place::FpReg(2),
            Place::FpReg(1),
        ];
        let fold = |f: &FunctionSsa, first, uses: &mut [u32], strict| {
            vector_memory(f, first, 5, uses, &places, strict)
        };
        let mut counts = [1; 6];
        let m = fold(&f, 0, &mut counts, false).unwrap();
        assert_eq!((m.base, m.index, m.disp), ((0, 7), Some((1, 1)), 16));
        assert!(m.address().eq([0, 1]));
        assert_eq!(&counts[3..5], &[0, 0]);
        assert!(fold(&f, 0, &mut [1; 6], true).is_none());
        assert!(fold(&f, 5, &mut [1; 6], false).is_none());
        assert!(fold(&f, 0, &mut [1, 1, 1, 1, 2, 1], false).is_none());
        let m = fold(&f, 0, &mut [1, 1, 1, 2, 1, 1], false).unwrap();
        assert_eq!((m.base, m.index), ((3, 0), None));
        // The first operand of a sum, not of a difference.
        for (of, folds) in [(BinOp::Fadd, true), (BinOp::Fsub, false)] {
            let mut f = f.clone();
            if let Inst::VecBinop { op, lhs, rhs, .. } = &mut f.insts[5] {
                (*op, *lhs, *rhs) = (of, 4, 2);
            }
            let m = fold(&f, 0, &mut [1; 6], false);
            assert_eq!(m.map(|m| (m.base, m.input)), folds.then_some(((0, 7), 1)));
        }
        if let Inst::Load { volatile, .. } = &mut f.insts[4] {
            *volatile = true;
        }
        assert!(fold(&f, 0, &mut [1; 6], false).is_none());

        if let Inst::Load { volatile, .. } = &mut f.insts[4] {
            *volatile = false;
        }
        let mut locations = places.to_vec();
        locations.insert(5, Place::IntReg(3));
        f.insts.insert(
            5,
            Inst::Binop {
                op: BinOp::Add,
                lhs: 0,
                rhs: 1,
            },
        );
        let mut uses = [1; 7];
        assert!(vector_memory(&f, 0, 6, &mut uses, &locations, false).is_some());
        assert_eq!(&uses[3..5], &[0, 0]);
        // The sum stays in its register for another reader, which the add
        // between leaves alone or not.
        let shared = |locations: &[Place]| {
            vector_memory(&f, 0, 6, &mut [1, 1, 1, 2, 1, 1, 1], locations, false)
        };
        let m = shared(&locations).unwrap();
        assert_eq!((m.base, m.index), ((3, 0), None));
        locations[5] = Place::IntReg(0);
        assert!(shared(&locations).is_none());
        // If the intermediate add overwrites either SIB input, the load
        // must stay where it was. A failed fold must leave both uses intact.
        for p in [Place::IntReg(1), Place::IntReg(7), Place::Spill(0)] {
            locations[5] = p;
            let mut uses = [1; 7];
            assert!(vector_memory(&f, 0, 6, &mut uses, &locations, false).is_none());
            assert_eq!(uses, [1; 7]);
        }
        locations[5] = Place::None;
        f.insts[5] = Inst::Store {
            addr: 0,
            disp: 0,
            value: 2,
            kind: crate::badc_codegen::ir::StoreKind::V256,
            volatile: false,
            align: 8,
            pc_rel: false,
        };
        assert!(vector_memory(&f, 0, 6, &mut [1; 7], &locations, false).is_none());
    }

    #[test]
    fn carry_thresholds_and_reversed_arms() {
        for word in [false, true] {
            for reversed in [false, true] {
                for op in [BinOp::Ult, BinOp::Ule, BinOp::Ugt, BinOp::Uge] {
                    for k in [0, 1, 0x7fffffff, 0xffff_fffe, 0xffff_ffff, -1] {
                        let (a, b) = if reversed { (0, 1) } else { (1, 0) };
                        let f = FunctionSsa {
                            insts: alloc::vec![
                                Inst::Imm(17),
                                Inst::BinopI {
                                    op: BinOp::Add,
                                    lhs: 0,
                                    rhs_imm: 1
                                },
                                Inst::BinopI {
                                    op,
                                    lhs: 0,
                                    rhs_imm: k
                                },
                                Inst::Select {
                                    cond: 2,
                                    a,
                                    b,
                                    kind: LoadKind::I64
                                }
                            ]
                            .into(),
                            cmp32: alloc::vec![false, false, word, false].into(),
                            ..Default::default()
                        };
                        let mut counts = [3, 1, 1, 1];
                        let fold = carry_increment(&f, &mut counts, &[Place::IntReg(1); 4], 3);
                        let bits = |x: i64| if word { x as u32 as u64 } else { x as u64 };
                        let Some(fold) = fold else {
                            assert!(matches!(op, BinOp::Ugt | BinOp::Ule));
                            assert!(bits(k) == bits(-1) || !word && i32::try_from(k + 1).is_err());
                            continue;
                        };
                        assert_eq!(counts, [2, 0, 1, 1]);
                        for x in [0, k - 1, k, k + 1, -1].map(bits) {
                            let take = match op {
                                BinOp::Ult => x < bits(k),
                                BinOp::Ule => x <= bits(k),
                                BinOp::Ugt => x > bits(k),
                                _ => x >= bits(k),
                            };
                            assert_eq!((x < bits(fold.threshold)) == fold.on_set, take != reversed);
                        }
                    }
                }
            }
        }
    }
}
