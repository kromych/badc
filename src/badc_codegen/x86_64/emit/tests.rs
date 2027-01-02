use super::*;

#[cfg(test)]
mod asm_scratch_tests {
    use super::super::super::ir::{AsmBlock, AsmConstraint, AsmOperand, AsmSeg};
    use super::*;

    fn asm_func(template: &str, clobber_regs: u32) -> FunctionSsa {
        let asm = AsmBlock {
            template: template.as_bytes().to_vec(),
            operands: alloc::vec![AsmOperand {
                constraint: AsmConstraint::Reg,
                is_output: false,
                is_rw: false,
                width: 8,
                seg: AsmSeg::None,
                static_arg: false,
                value: false,
                volatile_object: false,
                early_clobber: false,
                regs: 0,
            }],
            clobber_regs,
            clobber_fp_regs: 0,
            late_clobbers: (0, 0),
            clobber_memory: true,
            basic: false,
            volatile: true,
        };
        FunctionSsa {
            insts: alloc::vec![
                Inst::Imm(0),
                Inst::InlineAsm {
                    asm: alloc::boxed::Box::new(asm),
                    args: alloc::vec![0],
                },
            ]
            .into(),
            ..Default::default()
        }
    }

    /// A clobber list the allocator kept free costs no save / restore
    /// pair; one whose registers the preserve mask names keeps them.
    #[test]
    fn only_the_preserved_clobbers_are_saved() {
        let mut asm = AsmBlock {
            template: b"nop".to_vec(),
            operands: alloc::vec![],
            // rax, rcx, rdx, rsi, rdi, r8, r9: the System V caller-saved
            // set less the writer's own r10 / r11.
            clobber_regs: (1 << 0)
                | (1 << 1)
                | (1 << 2)
                | (1 << 6)
                | (1 << 7)
                | (1 << 8)
                | (1 << 9),
            clobber_fp_regs: 0,
            late_clobbers: (0, 0),
            clobber_memory: true,
            basic: false,
            volatile: true,
        };
        let fixed = crate::badc_codegen::FixedRegs::NONE;
        let free = asm_save_masks_and_stage(&asm, &[], fixed, (0, 0)).unwrap();
        assert_eq!(free.0, 0, "a free clobber set saves nothing");
        let held = asm_save_masks_and_stage(&asm, &[], fixed, (1 << 2, 0)).unwrap();
        assert_eq!(held.0, 1 << 2, "a clobber the mask names is saved");
        // An operand register is written by the input loads and is
        // preserved on the same terms as a clobber.
        asm.operands = alloc::vec![AsmOperand {
            constraint: AsmConstraint::Reg,
            is_output: false,
            is_rw: false,
            width: 8,
            seg: AsmSeg::None,
            static_arg: false,
            value: false,
            volatile_object: false,
            early_clobber: false,
            regs: 0,
        }];
        let op = asm_save_masks_and_stage(&asm, &[Some(3)], fixed, (0, 0)).unwrap();
        assert_eq!(op.0, 0);
        let op_held = asm_save_masks_and_stage(&asm, &[Some(3)], fixed, (1 << 3, 0)).unwrap();
        assert_eq!(op_held.0, 1 << 3);
    }

    /// The frame scratch holds only saves: none for an operand or a no-op
    /// template, a slot for a clobbered frame pointer.
    #[test]
    fn scratch_holds_the_saves_alone() {
        let bytes = |t: &str, clobbers: u32| {
            let func = asm_func(t, clobbers);
            let alloc = crate::badc_codegen::ssa::reg_alloc::allocate(
                &func,
                crate::badc_codegen::target::Target::LinuxX64,
                crate::badc_codegen::FixedRegs::NONE,
            );
            asm_scratch_bytes(
                &func,
                &alloc,
                crate::badc_codegen::FixedRegs::NONE,
                crate::badc_codegen::target::Target::LinuxX64,
            )
        };
        assert_eq!(bytes("", 0), 0);
        assert_eq!(bytes("/* note */ ;", 0), 0);
        assert_eq!(bytes("nop", 0), 0);
        assert_eq!(bytes("nop", 1 << 5), 16);
        assert_eq!(bytes("", 1 << 5), 0);
    }

    /// The address of a frame object that a vector instruction reads as part
    /// of its memory operand is in a register, though the access that forms
    /// the operand emits nothing and the other one indexes the frame.
    #[test]
    fn a_vector_memory_operand_reads_the_address_of_a_frame_object() {
        use crate::badc_codegen::ir::{Block, IndexExt, LoadKind, StoreKind, VecLane};
        let param = |idx| Inst::ParamRef {
            idx,
            kind: LoadKind::I64,
        };
        let insts = alloc::vec![
            param(0),
            param(1),
            Inst::LocalAddr(-8),
            Inst::LoadIndexed {
                base: 2,
                index: 1,
                index_ext: IndexExt::None,
                scale: 8,
                disp: 0,
                kind: LoadKind::I64,
                abs_base: false,
            },
            Inst::VecSplat {
                value: 3,
                kind: StoreKind::I64,
                bytes: 16,
            },
            Inst::Binop {
                op: BinOp::Add,
                lhs: 2,
                rhs: 1,
            },
            Inst::Load {
                addr: 5,
                disp: 0,
                kind: LoadKind::V128,
                volatile: false,
                align: 0,
                pc_rel: false,
            },
            Inst::VecBinop {
                op: BinOp::Xor,
                lane: VecLane::I64,
                bytes: 16,
                lhs: 4,
                rhs: 6,
            },
            Inst::Store {
                addr: 0,
                disp: 0,
                value: 7,
                kind: StoreKind::V128,
                volatile: false,
                align: 8,
                pc_rel: false,
            },
        ];
        let n = insts.len() as u32;
        let func = FunctionSsa {
            n_params: 2,
            locals: 8,
            multi_cell_slots: alloc::vec![(-8, 8)],
            inst_src: alloc::vec![Default::default(); n as usize],
            f32_values: alloc::vec![false; n as usize].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(None),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        };
        let alloc = crate::badc_codegen::ssa::reg_alloc::allocate(
            &func,
            crate::badc_codegen::target::Target::LinuxX64,
            crate::badc_codegen::FixedRegs::NONE,
        );
        let memory = &alloc.selection.vector_memory[&7];
        assert!(memory.address().eq([2, 1]));
        assert_eq!((alloc.use_counts[5], alloc.use_counts[6]), (0, 0));
        assert!(!super::super::function::frame_bases_only(&func, &alloc)[2]);
    }

    /// A statement of `r` inputs and value outputs binds its operands to
    /// their values' registers and reserves its clobbers and the scratch its
    /// loads may take: r10 and r11, or its whole need where the coloring
    /// leaves too few free. Its inputs avoid both; a `=` output the clobbers
    /// and, under the whole need, the inputs' share; a `+` output both and its
    /// input the scratch. A fixed, early-clobber or memory operand, a second
    /// read-write output, or a clobbered frame register keeps the staged
    /// lowering, whose operand registers the site writes.
    #[test]
    fn register_operands_bind_to_their_values() {
        let target = crate::badc_codegen::target::Target::LinuxX64;
        let fixed = crate::badc_codegen::FixedRegs::NONE;
        let operand = |constraint: AsmConstraint, is_output: bool| AsmOperand {
            constraint,
            is_output,
            is_rw: false,
            width: 8,
            seg: AsmSeg::None,
            static_arg: false,
            value: is_output,
            volatile_object: false,
            early_clobber: false,
            regs: 0,
        };
        let statement = |operands: alloc::vec::Vec<AsmOperand>, clobber_regs: u32| {
            let n = operands.len();
            let asm = AsmBlock {
                template: b"nop".to_vec(),
                operands,
                clobber_regs,
                clobber_fp_regs: 0,
                late_clobbers: (0, 0),
                clobber_memory: false,
                basic: false,
                volatile: true,
            };
            let parts: alloc::vec::Vec<u8> = (0..n as u8)
                .filter(|&i| asm.operands[i as usize].is_output)
                .skip(1)
                .collect();
            let mut insts: alloc::vec::Vec<Inst> = (0..n as i64).map(Inst::Imm).collect();
            insts.push(Inst::InlineAsm {
                asm: alloc::boxed::Box::new(asm),
                args: (0..n as u32).collect(),
            });
            insts.extend(parts.into_iter().map(|op| Inst::AsmOut {
                op,
                kind: crate::badc_codegen::ir::LoadKind::I64,
            }));
            FunctionSsa {
                insts: insts.into(),
                ..Default::default()
            }
        };
        let site = |func: &FunctionSsa| {
            func.insts
                .iter()
                .position(|i| matches!(i, Inst::InlineAsm { .. }))
                .unwrap()
        };
        let reserved = |func: &FunctionSsa, full: bool| {
            let Inst::InlineAsm { asm, args } = &func.insts[site(func)] else {
                unreachable!()
            };
            (
                asm_binds_directly(func, asm, args, fixed, target),
                asm_site_write_masks(func, asm, args, fixed, target, full),
            )
        };
        let masks = |func: &FunctionSsa| reserved(func, false);
        let reg = |out: bool| operand(AsmConstraint::Reg, out);
        let two_in = alloc::vec![reg(true), reg(false), reg(false)];
        assert_eq!(
            masks(&statement(two_in.clone(), 0)),
            (true, ((1 << 10) | (1 << 11), 0))
        );
        let three_in = alloc::vec![reg(true), reg(false), reg(false), reg(false)];
        // The site reserves only its floor scratch (r10 and r11); the
        // scratch a register-less operand would take is decided once the
        // allocation is known, so nothing beyond the floor is reserved
        // up front.
        assert_eq!(
            masks(&statement(three_in.clone(), 0)),
            (true, ((1 << 10) | (1 << 11), 0))
        );
        // r10 and r11 clobbered: the floor moves to the next two of
        // BOUND_SCRATCH, r9 and r8.
        let r10_r11 = (1 << 10) | (1 << 11);
        let floor = (1 << 9) | (1 << 8);
        assert_eq!(
            masks(&statement(three_in.clone(), r10_r11)),
            (true, (r10_r11 | floor, 0))
        );
        let avoid_with = |func: &FunctionSsa, full: bool| {
            let site = site(func);
            let Inst::InlineAsm { asm, args } = &func.insts[site] else {
                unreachable!()
            };
            asm_site_bound_values(func, asm, args, site as u32, fixed, target, full)
        };
        let avoid = |func: &FunctionSsa| avoid_with(func, false);
        let all = r10_r11 | floor;
        assert_eq!(
            avoid(&statement(three_in.clone(), r10_r11)),
            [(1, all, 0), (2, all, 0), (3, all, 0), (4, r10_r11, 0)]
        );
        // The whole need, three registers here; the `=` output avoids the
        // inputs' share too.
        let need = all | (1 << 2);
        assert_eq!(
            reserved(&statement(three_in.clone(), r10_r11), true),
            (true, (need, 0))
        );
        assert_eq!(
            avoid_with(&statement(three_in.clone(), r10_r11), true),
            [(1, need, 0), (2, need, 0), (3, need, 0), (4, need, 0)]
        );
        let mut rw = alloc::vec![reg(true), reg(false)];
        rw[0].is_rw = true;
        assert_eq!(
            avoid(&statement(rw.clone(), 1)),
            [(0, r10_r11, 0), (1, 1 | r10_r11, 0), (2, 1 | r10_r11, 0)]
        );
        // Two `=` outputs: a scratch each; the `AsmOut` avoids the clobbers.
        let two_out = alloc::vec![reg(true), reg(true), reg(false)];
        assert_eq!(
            masks(&statement(two_out.clone(), 1)),
            (true, (1 | r10_r11, 0))
        );
        assert_eq!(
            avoid(&statement(two_out.clone(), 1)),
            [(2, 1 | r10_r11, 0), (3, 1, 0), (4, 1, 0)]
        );
        // A whole need of two: the input's r10, which the outputs avoid.
        let r10 = 1 << 10;
        assert_eq!(
            avoid_with(&statement(two_out, 1), true),
            [(2, 1 | r10_r11, 0), (3, 1 | r10, 0), (4, 1 | r10, 0)]
        );
        let mut two_rw = alloc::vec![reg(true), reg(true)];
        two_rw[0].is_rw = true;
        two_rw[1].is_rw = true;
        assert!(!masks(&statement(two_rw, 0)).0);
        // Two `x` inputs bind; a third would need the FMA scratch, which a
        // Win64 prologue saves only around a fused multiply-add.
        let x = || AsmOperand {
            width: 16,
            value: true,
            ..operand(AsmConstraint::Fp, false)
        };
        assert!(masks(&statement(alloc::vec![x(), x()], 0)).0);
        assert!(!masks(&statement(alloc::vec![x(), x(), x()], 0)).0);
        // rsp / rbp clobbered, a fixed register, an early-clobber output
        // and a memory operand stage.
        assert!(!masks(&statement(two_in.clone(), 1 << 5)).0);
        assert!(!masks(&statement(two_in.clone(), 1 << 4)).0);
        let mut fixed_in = two_in.clone();
        fixed_in[1].constraint = AsmConstraint::Fixed(0);
        assert!(!masks(&statement(fixed_in, 0)).0);
        let mut early = two_in.clone();
        early[0].early_clobber = true;
        assert!(!masks(&statement(early, 0)).0);
        let mut mem = two_in.clone();
        mem[2].constraint = AsmConstraint::Mem;
        let (bound, (gpr, _)) = masks(&statement(mem, 0));
        assert!(!bound);
        assert_ne!(gpr & 1, 0, "the staged lowering's first operand is rax");
    }

    /// A bound statement's inputs without a register load into the scratch
    /// no value live across it holds: three spilled inputs take r10, r11
    /// and r9 while r8, rdx, rcx and rax hold live values, and find no third
    /// once r9 does too -- the shortfall the allocator answers with the
    /// statement's whole need. An input in a register binds there.
    #[test]
    fn bound_inputs_load_into_the_scratch_live_values_leave_free() {
        let target = crate::badc_codegen::target::Target::LinuxX64;
        let operand = |is_output: bool| AsmOperand {
            constraint: AsmConstraint::Reg,
            is_output,
            is_rw: false,
            width: 8,
            seg: AsmSeg::None,
            static_arg: false,
            value: is_output,
            volatile_object: false,
            early_clobber: false,
            regs: 0,
        };
        let asm = AsmBlock {
            template: b"nop".to_vec(),
            operands: alloc::vec![
                operand(true),
                operand(false),
                operand(false),
                operand(false)
            ],
            clobber_regs: 0,
            clobber_fp_regs: 0,
            late_clobbers: (0, 0),
            clobber_memory: false,
            basic: false,
            volatile: true,
        };
        let args = alloc::vec![0, 1, 2, 3];
        let mut insts: alloc::vec::Vec<Inst> = (0..4).map(Inst::Imm).collect();
        insts.push(Inst::InlineAsm {
            asm: alloc::boxed::Box::new(asm.clone()),
            args: args.clone(),
        });
        let func = FunctionSsa {
            insts: insts.into(),
            ..Default::default()
        };
        let output = Place::IntReg(Reg::RSI.0);
        let mut places = alloc::vec![
            Place::None,
            Place::Spill(0),
            Place::Spill(1),
            Place::Spill(2),
            output
        ];
        let plan = |places: &[Place], live: u32| {
            let fixed = crate::badc_codegen::FixedRegs::NONE;
            plan_bound_operands(
                &func,
                &asm,
                &args,
                places,
                &[(0, output)],
                live,
                fixed,
                target,
            )
        };
        let live = (1 << 8) | (1 << 2) | (1 << 1) | 1;
        let bound = plan(&places, live).expect("r10, r11 and r9 are free");
        assert_eq!(bound.loads, [(1, 10), (2, 11), (3, 9)]);
        assert_eq!(
            bound.op_reg,
            [Some(Reg::RSI.0), Some(10), Some(11), Some(9)]
        );
        assert!(plan(&places, live | (1 << 9)).is_none());
        places[3] = Place::IntReg(9);
        let bound = plan(&places, live | (1 << 9)).expect("two loads");
        assert_eq!(bound.loads, [(1, 10), (2, 11)]);
        assert_eq!(bound.op_reg[3], Some(9));
    }
}

#[cfg(test)]
mod scratch_picker_tests {
    use super::*;

    #[test]
    fn pick_returns_some_when_no_operands() {
        // rd = rdi (outside the pool) and no operands: the helper
        // returns the first preference (rax) per the
        // CALLER_SAVED_INT_SCRATCHES ordering [0, 1, 2, 8, 9].
        assert_eq!(
            pick_caller_saved_scratch(Reg(7), &[], crate::badc_codegen::FixedRegs::NONE),
            Some(Reg(0))
        );
    }

    #[test]
    fn pick_skips_rd() {
        // rd = rax forces the helper past the first preference;
        // the next entry (rcx) wins.
        assert_eq!(
            pick_caller_saved_scratch(Reg(0), &[], crate::badc_codegen::FixedRegs::NONE),
            Some(Reg(1))
        );
    }

    #[test]
    fn pick_skips_operand_regs() {
        // rd = rax, operands hold rcx (1) -> rdx (2) wins.
        assert_eq!(
            pick_caller_saved_scratch(Reg(0), &[Reg(1)], crate::badc_codegen::FixedRegs::NONE),
            Some(Reg(2))
        );
    }

    #[test]
    fn pick_returns_none_when_pool_exhausted() {
        // The candidate pool is CALLER_SAVED_INT_SCRATCHES = [0, 1, 2,
        // 8, 9]. Excluding all five via rd + 4 operands forces the
        // fallthrough. The helper must return None so callers bail
        // rather than fall through to a callee-saved or reserved
        // scratch register.
        let rd = Reg(0);
        let operands = [Reg(1), Reg(2), Reg(8), Reg(9)];
        assert_eq!(
            pick_caller_saved_scratch(rd, &operands, crate::badc_codegen::FixedRegs::NONE),
            None
        );
    }

    #[test]
    fn pick_returns_none_when_every_candidate_in_operands() {
        // rd is outside the pool entirely (rdi = 7); every entry of
        // CALLER_SAVED_INT_SCRATCHES is in the operand list. Helper
        // must return None.
        let rd = Reg(7);
        let operands = [Reg(0), Reg(1), Reg(2), Reg(8), Reg(9)];
        assert_eq!(
            pick_caller_saved_scratch(rd, &operands, crate::badc_codegen::FixedRegs::NONE),
            None
        );
    }
}

#[cfg(test)]
mod mul_add_tests {
    use super::*;
    use alloc::vec::Vec;

    /// `(dst, src)` of the sole `imul r64, r/m64` (REX.W 0F AF /r).
    fn imul_regs(code: &[u8]) -> (u8, u8) {
        for i in 0..code.len().saturating_sub(3) {
            if code[i] & 0xF8 == 0x48 && code[i + 1] == 0x0f && code[i + 2] == 0xaf {
                return rex_modrm(code[i], code[i + 3]);
            }
        }
        panic!("no imul in {code:02x?}");
    }

    /// `(src, dst)` of an ALU `r/m64, r64` form (REX.W <op> /r), which
    /// is how the pair's `add` (01) and `sub` (29) encode.
    fn alu_regs(code: &[u8], opcode: u8) -> (u8, u8) {
        for i in 0..code.len().saturating_sub(2) {
            if code[i] & 0xF8 == 0x48 && code[i + 1] == opcode && code[i + 2] >= 0xc0 {
                return rex_modrm(code[i], code[i + 2]);
            }
        }
        panic!("no {opcode:02x} form in {code:02x?}");
    }

    /// ModR/M register-direct fields widened by the REX prefix, as
    /// `(reg, rm)`.
    fn rex_modrm(rex: u8, modrm: u8) -> (u8, u8) {
        (
            ((modrm >> 3) & 7) | ((rex >> 2) & 1) << 3,
            (modrm & 7) | ((rex & 1) << 3),
        )
    }

    /// Lower one `MulAdd` with the places the caller pins. `a_dies`
    /// makes this instruction the last reader of `a`; `b` always
    /// outlives it.
    fn lower(
        neg_product: bool,
        dst: Place,
        pa: Place,
        pb: Place,
        pc: Place,
        a_dies: bool,
    ) -> Vec<u8> {
        let target = Target::LinuxX64;
        let program = crate::Compiler::with_target(
            "long long f(long long a, long long b, long long c){ return c - a*b; } \
             int main(void){ return 0; }"
                .into(),
            target,
        )
        .compile()
        .expect("compile");
        let mut funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        crate::badc_codegen::passes::mul_add::run(&mut funcs);
        let func = funcs
            .into_iter()
            .find(|f| {
                f.insts
                    .iter()
                    .any(|i| matches!(i, crate::badc_codegen::ir::Inst::MulAdd { .. }))
            })
            .expect("a function with a MulAdd");
        let (v, a, b, c) = func
            .insts
            .iter()
            .enumerate()
            .find_map(|(v, i)| match i {
                crate::badc_codegen::ir::Inst::MulAdd { a, b, c, .. } => {
                    Some((v as crate::badc_codegen::ir::ValueId, *a, *b, *c))
                }
                _ => None,
            })
            .expect("MulAdd operands");
        let mut alloc = super::super::ssa::reg_alloc::allocate(
            &func,
            target,
            crate::badc_codegen::FixedRegs::NONE,
        );
        alloc.places[a as usize] = pa;
        alloc.places[b as usize] = pb;
        alloc.places[c as usize] = pc;
        alloc.places[v as usize] = dst;
        alloc.last_use[a as usize] = if a_dies { v } else { v + 1 };
        alloc.last_use[b as usize] = v + 1;
        alloc.spill_count = alloc.spill_count.max(4);
        let frame = compute_frame(&func, &alloc, target.abi(), target);
        let mut code = CodeBuf::default();
        assert!(
            emit_mul_add(&mut code, dst, v, a, b, c, neg_product, &alloc, frame).is_ok(),
            "emit_mul_add bailed",
        );
        code.into_bytes()
    }

    /// `c + a*b` with the addend outside the destination multiplies
    /// straight into the destination: no staging through the fixed
    /// scratch, and the add reads the addend's own register.
    #[test]
    fn add_form_multiplies_into_the_destination() {
        let code = lower(
            false,
            Place::IntReg(3),
            Place::IntReg(0),
            Place::IntReg(1),
            Place::IntReg(2),
            false,
        );
        assert_eq!(imul_regs(&code).0, 3, "product lands in rd: {code:02x?}");
        assert_eq!(alu_regs(&code, 0x01), (2, 3), "add rd, c: {code:02x?}");
    }

    /// `c - a*b` keeps the destination for the addend, so the product
    /// takes a multiplicand's own register when this instruction is
    /// that value's last reader.
    #[test]
    fn sub_form_reuses_a_dying_multiplicand() {
        let dst = Place::IntReg(3);
        let code = lower(
            true,
            dst,
            Place::IntReg(0),
            Place::IntReg(1),
            Place::IntReg(2),
            true,
        );
        let (product, _) = imul_regs(&code);
        assert_eq!(product, 0, "product reuses the dying operand: {code:02x?}");
        assert_eq!(
            alu_regs(&code, 0x29),
            (0, 3),
            "sub rd, product: {code:02x?}"
        );
    }

    /// With both multiplicands live past the instruction the product
    /// has to go to the fixed scratch, which no allocator value uses.
    #[test]
    fn sub_form_falls_back_to_the_fixed_scratch() {
        let code = lower(
            true,
            Place::IntReg(3),
            Place::IntReg(0),
            Place::IntReg(1),
            Place::IntReg(2),
            false,
        );
        let (product, _) = imul_regs(&code);
        assert_eq!(product, Reg::R11.0, "product in r11: {code:02x?}");
        assert_eq!(alu_regs(&code, 0x29), (Reg::R11.0, 3), "sub rd, r11");
    }

    /// The add form with a spilled destination multiplies into the
    /// scratch the destination borrows, so the spilled addend must
    /// reload somewhere else or the product is lost.
    #[test]
    fn add_form_spilled_destination_keeps_the_product() {
        let code = lower(
            false,
            Place::Spill(3),
            Place::Spill(0),
            Place::Spill(1),
            Place::Spill(2),
            false,
        );
        let (product, _) = imul_regs(&code);
        let (addend, dst) = alu_regs(&code, 0x01);
        assert_eq!(product, dst, "the product is the add's destination");
        assert_ne!(addend, product, "the addend reload spared the product");
    }

    /// A spilled destination routes through the other fixed scratch
    /// and stores; the product still avoids the addend's register.
    #[test]
    fn spilled_destination_stores_the_result() {
        let code = lower(
            true,
            Place::Spill(3),
            Place::Spill(0),
            Place::Spill(1),
            Place::Spill(2),
            false,
        );
        let (product, _) = imul_regs(&code);
        assert_eq!(product, Reg::R11.0, "product in r11: {code:02x?}");
        assert_eq!(
            alu_regs(&code, 0x29),
            (Reg::R11.0, Reg::R10.0),
            "sub r10, r11: {code:02x?}",
        );
    }
}

#[cfg(test)]
mod fma_tests {
    use super::*;
    use alloc::vec::Vec;

    /// Lower `a * b + c` with `[a, b, c]` and the destination pinned.
    fn lower(ops: [Place; 3], dst: Place, dying: [bool; 3]) -> (Vec<u8>, Frame) {
        let target = Target::LinuxX64;
        let program = crate::Compiler::with_target(
            "double f(double a, double b, double c){ return a*b + c; } \
             int main(void){ return 0; }"
                .into(),
            target,
        )
        .compile()
        .expect("compile");
        let mut funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        crate::badc_codegen::passes::fma::run(&mut funcs, false);
        let func = funcs.into_iter().find(|f| f.name == "f").expect("f");
        let (v, a, b, c) = func
            .insts
            .iter()
            .enumerate()
            .find_map(|(v, i)| match i {
                crate::badc_codegen::ir::Inst::Fma { a, b, c, .. } => {
                    Some((v as crate::badc_codegen::ir::ValueId, *a, *b, *c))
                }
                _ => None,
            })
            .expect("an Fma");
        let mut alloc = super::super::ssa::reg_alloc::allocate(
            &func,
            target,
            crate::badc_codegen::FixedRegs::NONE,
        );
        for ((x, p), d) in [a, b, c].into_iter().zip(ops).zip(dying) {
            alloc.places[x as usize] = p;
            alloc.last_use[x as usize] = if d { v } else { v + 1 };
        }
        alloc.places[v as usize] = dst;
        alloc.spill_count = alloc.spill_count.max(4);
        alloc.prepare_emit(&func, target);
        let frame = compute_frame(&func, &alloc, target.abi(), target);
        let mut code = CodeBuf::default();
        assert!(
            emit_fma(
                &mut code,
                dst,
                v,
                a,
                b,
                c,
                (false, false),
                None,
                &func,
                &alloc,
                frame,
            )
            .is_ok(),
            "emit_fma bailed"
        );
        (code.into_bytes(), frame)
    }

    /// `a` dying in a register, `b` and `c` spilled: one spill loads into the
    /// destination, where overwriting `a` costs a copy and a load.
    #[test]
    fn a_spill_loads_into_the_destination_when_the_others_cannot_both_stay() {
        let (code, frame) = lower(
            [Place::FpReg(1), Place::Spill(0), Place::Spill(1)],
            Place::FpReg(0),
            [true, false, false],
        );
        let (base, b_off) = spill_slot_addr(frame, 0);
        let (_, c_off) = spill_slot_addr(frame, 1);
        let cheapest = [
            (c_off, super::super::simd::SMnem::Vfmadd231sd, b_off),
            (b_off, super::super::simd::SMnem::Vfmadd213sd, c_off),
        ]
        .map(|(load, op, mem)| {
            let mut want = CodeBuf::default();
            emit_movsd_xmm_mem(&mut want, Reg(0), base, load);
            emit_vex_fma_mem(&mut want, op, Reg(0), Reg(1), Mem::at(base, mem));
            want.into_bytes()
        });
        assert!(cheapest.contains(&code), "{code:02x?}");
    }

    /// 231 with `a` spilled and `b` in a general register.
    #[test]
    fn a_spilled_multiplicand_takes_the_memory_slot() {
        let (code, frame) = lower(
            [Place::Spill(0), Place::IntReg(1), Place::FpReg(0)],
            Place::FpReg(0),
            [false, false, true],
        );
        let s0 = Reg(frame.fp_scratch[0]);
        let mut want = CodeBuf::default();
        emit_movq_xmm_r(&mut want, s0, Reg(1));
        let (base, a_off) = spill_slot_addr(frame, 0);
        emit_vex_fma_mem(
            &mut want,
            super::super::simd::SMnem::Vfmadd231sd,
            Reg(0),
            s0,
            Mem::at(base, a_off),
        );
        assert_eq!(*code, *want, "movq b, then vfmadd231sd [a]");
    }

    /// An operand in the destination's register is the overwritten one.
    #[test]
    fn the_operand_in_the_destination_stays_overwritten() {
        let (code, frame) = lower(
            [Place::FpReg(0), Place::IntReg(1), Place::Spill(1)],
            Place::FpReg(0),
            [true, false, false],
        );
        let s0 = Reg(frame.fp_scratch[0]);
        let mut want = CodeBuf::default();
        emit_movq_xmm_r(&mut want, s0, Reg(1));
        let (base, c_off) = spill_slot_addr(frame, 1);
        emit_vex_fma_mem(
            &mut want,
            super::super::simd::SMnem::Vfmadd213sd,
            Reg(0),
            s0,
            Mem::at(base, c_off),
        );
        assert_eq!(*code, *want, "movq b, then vfmadd213sd [c]");
    }
}

#[cfg(test)]
mod indexed_tests {
    use super::*;
    use crate::badc_codegen::ir::Inst;

    /// The function of `src` that holds an indexed access after the
    /// index fold, that access, and the function's allocation with room
    /// for the slots a test pins.
    fn indexed_access(src: &str) -> (FunctionSsa, Inst, Allocation) {
        let target = Target::LinuxX64;
        let program = crate::Compiler::with_target(
            alloc::format!("{src} int main(void){{ return 0; }}"),
            target,
        )
        .compile()
        .expect("compile");
        let mut funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        crate::badc_codegen::passes::index_fold::run(&mut funcs);
        let indexed = |i: &Inst| matches!(i, Inst::LoadIndexed { .. } | Inst::StoreIndexed { .. });
        let func = funcs
            .into_iter()
            .find(|f| f.insts.iter().any(indexed))
            .expect("a function with an indexed access");
        let access = func.insts.iter().find(|i| indexed(i)).unwrap().clone();
        let mut alloc = super::super::ssa::reg_alloc::allocate(
            &func,
            target,
            crate::badc_codegen::FixedRegs::NONE,
        );
        alloc.spill_count = alloc.spill_count.max(3);
        (func, access, alloc)
    }

    /// A one-byte element is addressed `[base + index]`: the sign- and
    /// zero-extending loads, the store, and the spilled-operand store
    /// through `lea r10, [r10 + r11]`.
    #[test]
    fn byte_indexed_access_is_unscaled() {
        let target = Target::LinuxX64;
        for (src, want) in [
            (
                "int get(signed char *a, long i){ return a[i]; }",
                // movsx rax, byte [rdi + rsi]
                alloc::vec![0x48u8, 0x0F, 0xBE, 0x04, 0x37],
            ),
            (
                "int get(unsigned char *a, long i){ return a[i]; }",
                // movzx rax, byte [rdi + rsi]
                alloc::vec![0x48, 0x0F, 0xB6, 0x04, 0x37],
            ),
        ] {
            let (func, access, mut alloc) = indexed_access(src);
            let Inst::LoadIndexed {
                base,
                index,
                scale,
                kind,
                ..
            } = access
            else {
                panic!("{access:?}")
            };
            assert_eq!(scale, 1);
            alloc.places[base as usize] = Place::IntReg(Reg::RDI.0);
            alloc.places[index as usize] = Place::IntReg(Reg::RSI.0);
            let frame = compute_frame(&func, &alloc, target.abi(), target);
            let mut code = CodeBuf::default();
            let dst = Place::IntReg(Reg::RAX.0);
            let lsl = (index, IndexExt::None);
            emit_load_indexed(
                &mut code,
                dst,
                base,
                lsl,
                (scale, 0),
                kind,
                (true, false),
                &alloc,
                frame,
                None,
            )
            .expect("emit_load_indexed");
            assert_eq!(*code, want, "{src}");
            // No SIB form widens its index: a marked access is refused.
            for ext in [IndexExt::Sxtw, IndexExt::Uxtw] {
                let marked = (index, ext);
                assert!(
                    emit_load_indexed(
                        &mut code,
                        dst,
                        base,
                        marked,
                        (scale, 0),
                        kind,
                        (true, false),
                        &alloc,
                        frame,
                        None
                    )
                    .is_err()
                );
            }
        }

        let (func, access, mut alloc) =
            indexed_access("void put(char *a, long i, char v){ a[i] = v; }");
        let Inst::StoreIndexed {
            base,
            index,
            scale,
            value,
            kind,
            ..
        } = access
        else {
            panic!("{access:?}")
        };
        assert_eq!(scale, 1);
        let mut store_as = |places: [Place; 3], ext: IndexExt| {
            alloc.places[base as usize] = places[0];
            alloc.places[index as usize] = places[1];
            alloc.places[value as usize] = places[2];
            let frame = compute_frame(&func, &alloc, target.abi(), target);
            let mut code = CodeBuf::default();
            emit_store_indexed(
                &mut code,
                Place::None,
                base,
                (index, ext),
                (scale, 0),
                value,
                kind,
                &func,
                &alloc,
                frame,
                None,
            )
            .map(|()| code.into_bytes())
        };
        let mut store =
            |places: [Place; 3]| store_as(places, IndexExt::None).expect("emit_store_indexed");
        // mov [rdi + rsi], dl
        let reg = |r: Reg| Place::IntReg(r.0);
        assert_eq!(
            store([reg(Reg::RDI), reg(Reg::RSI), reg(Reg::RDX)]),
            [0x88, 0x14, 0x37]
        );
        let spilled = store([Place::Spill(0), Place::Spill(1), Place::Spill(2)]);
        // lea r10, [r10 + r11] ; ... ; mov [r10], r11b
        let lea = [0x4F, 0x8D, 0x14, 0x1A];
        assert!(
            spilled.windows(lea.len()).any(|w| w == lea),
            "{spilled:02x?}"
        );
        assert!(spilled.ends_with(&[0x45, 0x88, 0x1A]), "{spilled:02x?}");
        let regs = [reg(Reg::RDI), reg(Reg::RSI), reg(Reg::RDX)];
        assert!(store_as(regs, IndexExt::Sxtw).is_err());
    }
}

#[cfg(test)]
mod two_address_tests {
    use super::*;
    use crate::badc_codegen::ir::{BinOp, Inst};
    use alloc::vec::Vec;

    /// The `-O0` function of `src` holding a `Binop` of `op`, that inst,
    /// and the function's allocation with room for one pinned slot.
    fn binop_of(src: &str, op: BinOp) -> (FunctionSsa, u32, Allocation) {
        let target = Target::LinuxX64;
        let program = crate::Compiler::with_target(
            alloc::format!("{src} int main(void){{ return 0; }}"),
            target,
        )
        .compile()
        .expect("compile");
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        for func in funcs {
            let at = func
                .insts
                .iter()
                .position(|i| matches!(i, Inst::Binop { op: o, .. } if *o == op));
            if let Some(v) = at {
                let mut alloc = super::super::ssa::reg_alloc::allocate(
                    &func,
                    target,
                    crate::badc_codegen::FixedRegs::NONE,
                );
                alloc.spill_count = alloc.spill_count.max(1);
                return (func, v as u32, alloc);
            }
        }
        panic!("no {op:?} in {src}")
    }

    /// A value and the immediate update of it that share a spill slot are
    /// one `add qword [slot], imm`; in two slots the update loads, adds and
    /// stores.
    #[test]
    fn an_update_in_its_own_slot_is_one_instruction() {
        let target = Target::LinuxX64;
        let program = crate::Compiler::with_target(
            "long f(long a){ return a + 3; } int main(void){ return 0; }".to_string(),
            target,
        )
        .compile()
        .expect("compile");
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let (func, v) = (funcs.into_iter())
            .find_map(|f| {
                let at = f.insts.iter().position(|i| {
                    matches!(
                        i,
                        Inst::BinopI {
                            op: BinOp::Add,
                            rhs_imm: 3,
                            ..
                        }
                    )
                })?;
                Some((f, at as u32))
            })
            .expect("the addition");
        let Inst::BinopI { lhs, .. } = func.insts[v as usize] else {
            unreachable!()
        };
        let emit = |lhs_at: u32, dst_at: u32| {
            let mut alloc = super::super::ssa::reg_alloc::allocate(
                &func,
                target,
                crate::badc_codegen::FixedRegs::NONE,
            );
            alloc.spill_count = alloc.spill_count.max(2);
            alloc.places[lhs as usize] = Place::Spill(lhs_at);
            alloc.places[v as usize] = Place::Spill(dst_at);
            let frame = compute_frame(&func, &alloc, target.abi(), target);
            let mut code = CodeBuf::default();
            let dst = Place::Spill(dst_at);
            emit_binop_imm(&mut code, BinOp::Add, v, dst, lhs, 3, &func, &alloc, frame)
                .expect("emit");
            code.into_bytes()
        };
        let same = emit(0, 0);
        // REX.W 83 /0 with a memory operand, imm8 3, and nothing else.
        assert!(
            same.len() <= 8
                && same[..2] == [0x48, 0x83]
                && same[2] >> 6 != 3
                && (same[2] >> 3) & 7 == 0
                && same.last() == Some(&3),
            "{same:02x?}"
        );
        let apart = emit(1, 0);
        assert!(apart.len() > same.len() + 4, "{apart:02x?}");
    }

    /// A difference placed in its subtrahend's register negates it in
    /// place and adds the minuend: `neg rax; add rax, rsi`. When the
    /// minuend is in the same register or spilled, the subtrahend
    /// is copied to r10 first and `sub rax, r10` computes the difference.
    #[test]
    fn subtract_into_the_subtrahend_register() {
        let target = Target::LinuxX64;
        let reg = |r: Reg| Place::IntReg(r.0);
        let emit = |src: &str, lhs_at: Place, rhs_at: Place| {
            let (func, v, mut alloc) = binop_of(src, BinOp::Sub);
            let Inst::Binop { lhs, rhs, .. } = func.insts[v as usize] else {
                panic!("{:?}", func.insts[v as usize])
            };
            alloc.places[lhs as usize] = lhs_at;
            alloc.places[rhs as usize] = rhs_at;
            let frame = compute_frame(&func, &alloc, target.abi(), target);
            let mut code = CodeBuf::default();
            let dst = reg(Reg::RAX);
            emit_binop(
                &mut code,
                BinOp::Sub,
                v,
                dst,
                lhs,
                rhs,
                &func,
                &alloc,
                frame,
            )
            .expect("emit_binop");
            code.into_bytes()
        };
        let two = "long f(long a, long b){ return a - b; }";
        assert_eq!(
            emit(two, reg(Reg::RSI), reg(Reg::RAX)),
            [0x48, 0xF7, 0xD8, 0x48, 0x01, 0xF0]
        );
        assert_eq!(
            emit(two, reg(Reg::RAX), reg(Reg::RAX)),
            [0x49, 0x89, 0xC2, 0x4C, 0x29, 0xD0]
        );
        let spilled = emit(two, Place::Spill(0), reg(Reg::RAX));
        assert!(spilled.starts_with(&[0x49, 0x89, 0xC2]), "{spilled:02x?}");
        assert!(spilled.ends_with(&[0x4C, 0x29, 0xD0]), "{spilled:02x?}");
    }

    /// A shift by a register count reads the count where it sits: no move
    /// into cl and no rcx save, whatever rcx holds, and no copy of a count
    /// that shares the destination register.
    #[test]
    fn shift_takes_the_vex_form_whatever_holds_rcx() {
        let target = Target::LinuxX64;
        let reg = |r: Reg| Place::IntReg(r.0);
        let (func, v, mut alloc) = binop_of("long f(long a, long c){ return a << c; }", BinOp::Shl);
        let Inst::Binop { lhs, rhs, .. } = func.insts[v as usize] else {
            panic!("{:?}", func.insts[v as usize])
        };
        for p in alloc.places.iter_mut() {
            if *p == reg(Reg::RCX) {
                *p = Place::None;
            }
        }
        alloc.places[lhs as usize] = reg(Reg::RDI);
        alloc.places[rhs as usize] = reg(Reg::RSI);
        let emit = |alloc: &Allocation, dst: Reg| {
            let frame = compute_frame(&func, alloc, target.abi(), target);
            let mut code = CodeBuf::default();
            emit_binop(
                &mut code,
                BinOp::Shl,
                v,
                reg(dst),
                lhs,
                rhs,
                &func,
                alloc,
                frame,
            )
            .expect("emit_binop");
            code.into_bytes()
        };
        // shlx rax, rdi, rsi: the count rides rsi, so nothing stages
        // into cl or saves rcx whatever holds it.
        let shifted = [0xC4, 0xE2, 0xC9, 0xF7, 0xC7];
        alloc.implicit_live = alloc::vec![0; func.insts.len()];
        assert_eq!(emit(&alloc, Reg::RAX), shifted);
        alloc.implicit_live[v as usize] = 1 << Reg::RCX.0;
        assert_eq!(emit(&alloc, Reg::RAX), shifted);
        alloc.implicit_live.clear();
        assert_eq!(emit(&alloc, Reg::RAX), shifted);
        let other = (0..func.insts.len() as u32).find(|&i| i != lhs && i != rhs && i != v);
        alloc.places[other.expect("another value") as usize] = reg(Reg::RCX);
        assert_eq!(emit(&alloc, Reg::RAX), shifted);
        // The destination may be rcx itself: the VEX form reads both
        // operands before writing.
        assert_eq!(emit(&alloc, Reg::RCX), [0xC4, 0xE2, 0xC9, 0xF7, 0xCF]);
        // shlx rax, rdi, rax: a count in the destination is read in place.
        alloc.places[rhs as usize] = reg(Reg::RAX);
        assert_eq!(emit(&alloc, Reg::RAX), [0xC4, 0xE2, 0xF9, 0xF7, 0xC7]);
    }

    #[test]
    fn rotate_stages_its_count_into_cl() {
        let target = Target::LinuxX64;
        let reg = |r: Reg| Place::IntReg(r.0);
        let (func, v, mut alloc) = binop_of("long f(long a, long c){ return a << c; }", BinOp::Shl);
        // Reuse the shape: a rotate has no BMI2 register-count form, so
        // the count moves into cl and a live rcx is saved.
        let Inst::Binop { lhs, rhs, .. } = func.insts[v as usize] else {
            panic!("{:?}", func.insts[v as usize])
        };
        for p in alloc.places.iter_mut() {
            if *p == reg(Reg::RCX) {
                *p = Place::None;
            }
        }
        alloc.places[lhs as usize] = reg(Reg::RDI);
        alloc.places[rhs as usize] = reg(Reg::RSI);
        let emit = |alloc: &Allocation| {
            let frame = compute_frame(&func, alloc, target.abi(), target);
            let mut code = CodeBuf::default();
            emit_binop(
                &mut code,
                BinOp::Ror,
                v,
                reg(Reg::RAX),
                lhs,
                rhs,
                &func,
                alloc,
                frame,
            )
            .expect("emit_binop");
            code.into_bytes()
        };
        // mov rax, rdi; [push rcx;] mov rcx, rsi; ror rax, cl; [pop rcx]
        let bare = [0x48, 0x89, 0xF8, 0x48, 0x89, 0xF1, 0x48, 0xD3, 0xC8];
        let saved = [
            0x48, 0x89, 0xF8, 0x51, 0x48, 0x89, 0xF1, 0x48, 0xD3, 0xC8, 0x59,
        ];
        alloc.implicit_live = alloc::vec![0; func.insts.len()];
        assert_eq!(emit(&alloc), bare);
        alloc.implicit_live[v as usize] = 1 << Reg::RCX.0;
        assert_eq!(emit(&alloc), saved);
    }

    /// The function of `src` holding a copy, the copy's id and the allocation.
    fn copy_of(src: &str) -> (FunctionSsa, u32, Allocation) {
        inst_of(src, |i| matches!(i, Inst::Mcpy { .. }))
    }

    /// The function of `src` holding an instruction `is` accepts, that
    /// instruction's id and an allocation of the function.
    fn inst_of(src: &str, is: fn(&Inst) -> bool) -> (FunctionSsa, u32, Allocation) {
        let target = Target::LinuxX64;
        let program = crate::Compiler::with_target(
            alloc::format!("{src} int main(void){{ return 0; }}"),
            target,
        )
        .compile()
        .expect("compile");
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let func = funcs
            .into_iter()
            .find(|f| f.insts.iter().any(is))
            .expect("a function with the instruction");
        let v = func.insts.iter().position(is).expect("the instruction") as u32;
        let mut alloc = super::super::ssa::reg_alloc::allocate(
            &func,
            target,
            crate::badc_codegen::FixedRegs::NONE,
        );
        alloc.spill_count = alloc.spill_count.max(2);
        (func, v, alloc)
    }

    /// In a body holding 256-bit values a copy moves 32-byte units through
    /// the ymm and a 16-byte rest through its xmm, all VEX-encoded: a
    /// legacy SSE access between 256-bit ones carries their upper halves.
    /// Encodings are clang's.
    #[test]
    fn a_wide_body_copies_with_vex_moves() {
        let target = Target::LinuxX64;
        let (func, v, mut alloc) = copy_of(
            "typedef struct { long v[6]; } Value; void copy(Value *d, const Value *s) { *d = *s; }",
        );
        let Inst::Mcpy { dst, src, .. } = func.insts[v as usize] else {
            panic!("{:?}", func.insts[v as usize])
        };
        alloc.places[dst as usize] = Place::IntReg(Reg::RDI.0);
        alloc.places[src as usize] = Place::IntReg(Reg::RSI.0);
        let mut frame = compute_frame(&func, &alloc, target.abi(), target);
        frame.wide_regs = true;
        let mut code = CodeBuf::default();
        code.vex = true;
        emit_mcpy(
            &mut code,
            v,
            Place::None,
            dst,
            src,
            48,
            8,
            Some(14),
            false,
            &alloc,
            frame,
            target.abi(),
        )
        .expect("emit_mcpy");
        let want = [
            0xc5, 0x7c, 0x10, 0x36, // vmovups (%rsi), %ymm14
            0xc5, 0x7c, 0x11, 0x37, // vmovups %ymm14, (%rdi)
            0xc5, 0x78, 0x10, 0x76, 0x20, // vmovups 0x20(%rsi), %xmm14
            0xc5, 0x78, 0x11, 0x77, 0x20, // vmovups %xmm14, 0x20(%rdi)
        ];
        assert_eq!(*code, want, "{code:02x?}");
    }

    /// In a body holding 256-bit values a zero fill clears the register by
    /// the 128-bit xor and stores it as a copy moves, VEX-encoded.
    /// Encodings are clang's.
    #[test]
    fn a_wide_body_zero_fills_with_vex_moves() {
        let target = Target::LinuxX64;
        let (func, v, mut alloc) = inst_of(
            "typedef struct { long v[6]; } Value; void zero(Value *d) { *d = (Value){0}; }",
            |i| matches!(i, Inst::Mzero { .. }),
        );
        let Inst::Mzero { dst, .. } = func.insts[v as usize] else {
            panic!("{:?}", func.insts[v as usize])
        };
        alloc.places[dst as usize] = Place::IntReg(Reg::RDI.0);
        let mut frame = compute_frame(&func, &alloc, target.abi(), target);
        frame.wide_regs = true;
        let mut code = CodeBuf::default();
        code.vex = true;
        emit_mzero(&mut code, dst, 48, 8, Some(14), false, &alloc, frame).expect("emit_mzero");
        let want = [
            0xc4, 0x41, 0x08, 0x57, 0xf6, // vxorps %xmm14, %xmm14, %xmm14
            0xc5, 0x7c, 0x11, 0x37, // vmovups %ymm14, (%rdi)
            0xc5, 0x78, 0x11, 0x77, 0x20, // vmovups %xmm14, 0x20(%rdi)
        ];
        assert_eq!(*code, want, "{code:02x?}");
    }

    /// A copy moves 16 bytes through the xmm the zero fill uses and takes
    /// a general register only for the units below that: the writer's
    /// scratch while the bases sit in value registers, the first bank
    /// register the record leaves free when both reloads take the scratch,
    /// and a push / pop only when every candidate holds a live value.
    /// Encodings are clang's.
    #[test]
    fn copy_temporaries_are_free_at_the_site() {
        let target = Target::LinuxX64;
        let (func, v, mut alloc) = copy_of(
            "typedef struct { long v, tag; } Value; void copy(Value *d, const Value *s) { *d = *s; }",
        );
        let Inst::Mcpy { dst, src, .. } = func.insts[v as usize] else {
            panic!("{:?}", func.insts[v as usize])
        };
        let reg = |r: Reg| Place::IntReg(r.0);
        let emit = |alloc: &Allocation, xmm: Option<u8>| {
            let frame = compute_frame(&func, alloc, target.abi(), target);
            let mut code = CodeBuf::default();
            emit_mcpy(
                &mut code,
                v,
                Place::None,
                dst,
                src,
                16,
                8,
                xmm,
                false,
                alloc,
                frame,
                target.abi(),
            )
            .expect("emit_mcpy");
            code.into_bytes()
        };
        alloc.implicit_live = alloc::vec![0; func.insts.len()];
        alloc.places[dst as usize] = reg(Reg::RDI);
        alloc.places[src as usize] = reg(Reg::RSI);
        // movups xmm14, [rsi]; movups [rdi], xmm14
        assert_eq!(
            emit(&alloc, Some(14)),
            [0x44, 0x0F, 0x10, 0x36, 0x44, 0x0F, 0x11, 0x37]
        );
        // mov r10, [rsi]; mov [rdi], r10; mov r10, [rsi + 8]; mov [rdi + 8], r10
        let through_r10 = [
            0x4C, 0x8B, 0x16, 0x4C, 0x89, 0x17, 0x4C, 0x8B, 0x56, 0x08, 0x4C, 0x89, 0x57, 0x08,
        ];
        assert_eq!(emit(&alloc, None), through_r10);
        alloc.places[dst as usize] = Place::Spill(0);
        alloc.places[src as usize] = Place::Spill(1);
        // mov rax, [r11]; mov [r10], rax; mov rax, [r11 + 8]; mov [r10 + 8], rax
        let through_rax = [
            0x49, 0x8B, 0x03, 0x49, 0x89, 0x02, 0x49, 0x8B, 0x43, 0x08, 0x49, 0x89, 0x42, 0x08,
        ];
        assert!(emit(&alloc, None).ends_with(&through_rax));
        alloc.implicit_live[v as usize] = 0xFFFF;
        let code = emit(&alloc, None);
        let mut saved = alloc::vec![0x50];
        saved.extend(through_rax);
        saved.push(0x58);
        assert!(code.ends_with(&saved), "{code:02x?}");
        // movups xmm14, [r11]; movups [r10], xmm14: no general register, no save.
        assert!(
            emit(&alloc, Some(14)).ends_with(&[0x45, 0x0F, 0x10, 0x33, 0x45, 0x0F, 0x11, 0x32])
        );
    }

    /// A copy into the place its source holds emits nothing, a spill slot
    /// included.
    #[test]
    fn a_copy_into_its_source_s_place_emits_nothing() {
        let target = Target::LinuxX64;
        let (func, v, mut alloc) = binop_of("long f(long a, long b) { return a + b; }", BinOp::Add);
        for place in [Place::Spill(0), Place::IntReg(Reg::RBX.0)] {
            alloc.places[v as usize] = place;
            let frame = compute_frame(&func, &alloc, target.abi(), target);
            let mut code = CodeBuf::default();
            super::super::arith::emit_copy(&mut code, place, v, false, &alloc, frame)
                .expect("copy");
            assert!(code.is_empty(), "{place:?}: {code:02x?}");
        }
    }

    /// A spilled Windows x64 TLS address is formed in r11: r10 holds the TLS
    /// array the index selects from, so the index cannot load into it.
    #[test]
    fn a_spilled_windows_tls_address_keeps_the_index_off_r10() {
        let target = Target::WindowsX64;
        let (func, v, mut alloc) = binop_of("long f(long a, long b) { return a + b; }", BinOp::Add);
        alloc.places[v as usize] = Place::Spill(0);
        let frame = compute_frame(&func, &alloc, target.abi(), target);
        let mut code = CodeBuf::default();
        super::super::mem::emit_tls_addr(
            &mut code,
            Place::Spill(0),
            0x20,
            v,
            (target, false),
            &mut Vec::new(),
            &mut Vec::new(),
            &Default::default(),
            0,
            frame,
        )
        .expect("TlsAddr");
        // `mov r10, gs:[0x58]` is 9 bytes; then the index load, REX.R
        // selecting r8..r15.
        let (rex, modrm) = (code[9], code[11]);
        let index = ((modrm >> 3) & 7) | ((rex & 4) << 1);
        assert_ne!(index, 10, "{code:02x?}");
    }

    /// A division saves rax / rdx exactly for the values the allocation
    /// records live in them across it, never over its own result; without
    /// a record, any value placed there counts. Encodings are clang's.
    #[test]
    fn division_saves_as_the_allocation_records() {
        let target = Target::LinuxX64;
        let reg = |r: Reg| Place::IntReg(r.0);
        let lower = |src: &str, op: BinOp| {
            let (func, v, mut alloc) = binop_of(src, op);
            let Inst::Binop { lhs, rhs, .. } = func.insts[v as usize] else {
                panic!("{:?}", func.insts[v as usize])
            };
            for p in alloc.places.iter_mut() {
                if *p == reg(Reg::RAX) || *p == reg(Reg::RDX) {
                    *p = Place::None;
                }
            }
            alloc.places[lhs as usize] = reg(Reg::RDI);
            alloc.places[rhs as usize] = reg(Reg::RSI);
            (func, v, alloc)
        };
        let emit = |func: &FunctionSsa, v: u32, alloc: &Allocation, op: BinOp, dst: Reg| {
            let Inst::Binop { lhs, rhs, .. } = func.insts[v as usize] else {
                panic!("{:?}", func.insts[v as usize])
            };
            let frame = compute_frame(func, alloc, target.abi(), target);
            let mut code = CodeBuf::default();
            emit_binop(&mut code, op, v, reg(dst), lhs, rhs, func, alloc, frame)
                .expect("emit_binop");
            code.into_bytes()
        };
        let (rax, rdx) = (1u32 << Reg::RAX.0, 1u32 << Reg::RDX.0);
        // mov rax, rdi; cqo; idiv rsi
        let divide = [0x48, 0x89, 0xF8, 0x48, 0x99, 0x48, 0xF7, 0xFE];
        let with = |pre: &[u8], post: &[u8], tail: &[u8]| {
            let mut w = pre.to_vec();
            w.extend(divide);
            w.extend(tail);
            w.extend(post);
            w
        };
        let quot = [0x48, 0x89, 0xC1]; // mov rcx, rax

        let (func, v, mut alloc) = lower("long f(long a, long b){ return a / b; }", BinOp::Div);
        let n = func.insts.len();
        for (record, pre, post) in [
            (0, &[][..], &[][..]),
            (rdx, &[0x52], &[0x5A]),
            (rax | rdx, &[0x50, 0x52], &[0x5A, 0x58]),
        ] {
            alloc.implicit_live = alloc::vec![0; n];
            alloc.implicit_live[v as usize] = record;
            assert_eq!(
                emit(&func, v, &alloc, BinOp::Div, Reg::RCX),
                with(pre, post, &quot)
            );
        }
        // The quotient's own register is never restored over it.
        assert_eq!(
            emit(&func, v, &alloc, BinOp::Div, Reg::RAX),
            with(&[0x52], &[0x5A], &[])
        );
        alloc.implicit_live.clear();
        assert_eq!(
            emit(&func, v, &alloc, BinOp::Div, Reg::RCX),
            with(&[], &[], &quot)
        );
        let other = (0..n as u32).find(|&i| i != v && alloc.places[i as usize] == Place::None);
        alloc.places[other.expect("another value") as usize] = reg(Reg::RDX);
        assert_eq!(
            emit(&func, v, &alloc, BinOp::Div, Reg::RCX),
            with(&[0x52], &[0x5A], &quot)
        );

        // The remainder is read from rdx; an unsigned divide zeroes rdx.
        let (func, v, mut alloc) = lower("long f(long a, long b){ return a % b; }", BinOp::Mod);
        alloc.implicit_live = alloc::vec![0; func.insts.len()];
        assert_eq!(
            emit(&func, v, &alloc, BinOp::Mod, Reg::RCX),
            with(&[], &[], &[0x48, 0x89, 0xD1])
        );
        let src = "unsigned long f(unsigned long a, unsigned long b){ return a / b; }";
        let (func, v, mut alloc) = lower(src, BinOp::Divu);
        alloc.implicit_live = alloc::vec![0; func.insts.len()];
        let divu = [
            0x48, 0x89, 0xF8, 0x31, 0xD2, 0x48, 0xF7, 0xF6, 0x48, 0x89, 0xC1,
        ];
        assert_eq!(emit(&func, v, &alloc, BinOp::Divu, Reg::RCX), divu);
    }

    /// `hi:lo` reaches rdx:rax as one parallel move, a divisor there moves
    /// aside, and rax / rdx live across the divide are saved. Encodings are
    /// llvm-mc's, but for the exchange's `87 /r` form.
    #[test]
    fn udiv128_moves_its_dividend_into_rdx_rax() {
        let target = Target::LinuxX64;
        let reg = |r: Reg| Place::IntReg(r.0);
        let src = "unsigned long long f(unsigned long long hi, unsigned long long lo,\n\
                   unsigned long long d) {\n\
                   return (unsigned long long)((((unsigned __int128)hi << 64) | lo) / d);\n\
                   }";
        let program = crate::Compiler::with_target(
            alloc::format!("{src} int main(void){{ return 0; }}"),
            target,
        )
        .compile()
        .expect("compile");
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let (func, v) = funcs
            .into_iter()
            .find_map(|f| {
                let at = f
                    .insts
                    .iter()
                    .position(|i| matches!(i, Inst::Udiv128 { .. }))?;
                Some((f, at as u32))
            })
            .expect("a 128-by-64 division");
        let Inst::Udiv128 { hi, lo, divisor } = func.insts[v as usize] else {
            unreachable!()
        };
        let mut alloc = super::super::ssa::reg_alloc::allocate(
            &func,
            target,
            crate::badc_codegen::FixedRegs::NONE,
        );
        for p in alloc.places.iter_mut() {
            if *p == reg(Reg::RAX) || *p == reg(Reg::RDX) {
                *p = Place::None;
            }
        }
        alloc.implicit_live = alloc::vec![0; func.insts.len()];
        let emit = |alloc: &Allocation, h: Reg, l: Reg, d: Reg| {
            let mut alloc = alloc.clone();
            alloc.places[hi as usize] = reg(h);
            alloc.places[lo as usize] = reg(l);
            alloc.places[divisor as usize] = reg(d);
            let frame = compute_frame(&func, &alloc, target.abi(), target);
            let mut code = CodeBuf::default();
            emit_udiv128(&mut code, v, reg(Reg::R8), hi, lo, divisor, &alloc, frame)
                .expect("emit_udiv128");
            code.into_bytes()
        };
        let div_rcx: &[u8] = &[0x48, 0xF7, 0xF1];
        let div_r11: &[u8] = &[0x49, 0xF7, 0xF3];
        let mov_r8_rax: &[u8] = &[0x49, 0x89, 0xC0];
        let mov_rdx_rdi: &[u8] = &[0x48, 0x89, 0xFA];
        let mov_rax_rsi: &[u8] = &[0x48, 0x89, 0xF0];
        let mov_rax_rdx: &[u8] = &[0x48, 0x89, 0xD0];
        let mov_r11_rax: &[u8] = &[0x49, 0x89, 0xC3];
        let xchg_rax_rdx: &[u8] = &[0x48, 0x92];
        let (push_rax_rdx, pop_rdx_rax): (&[u8], &[u8]) = (&[0x50, 0x52], &[0x5A, 0x58]);
        let cases = [
            (
                Reg::RDI,
                Reg::RSI,
                Reg::RCX,
                [mov_rdx_rdi, mov_rax_rsi, div_rcx].concat(),
            ),
            (
                Reg::RAX,
                Reg::RDX,
                Reg::RCX,
                [xchg_rax_rdx, div_rcx].concat(),
            ),
            (
                Reg::RDI,
                Reg::RDX,
                Reg::RCX,
                [mov_rax_rdx, mov_rdx_rdi, div_rcx].concat(),
            ),
            (
                Reg::RDI,
                Reg::RSI,
                Reg::RAX,
                [mov_r11_rax, mov_rdx_rdi, mov_rax_rsi, div_r11].concat(),
            ),
        ];
        for (h, l, d, body) in cases {
            assert_eq!(
                emit(&alloc, h, l, d),
                [&body[..], mov_r8_rax].concat(),
                "{h:?} {l:?} {d:?}"
            );
        }
        alloc.implicit_live[v as usize] = (1 << Reg::RAX.0) | (1 << Reg::RDX.0);
        let saved = [
            push_rax_rdx,
            mov_rdx_rdi,
            mov_rax_rsi,
            div_rcx,
            mov_r8_rax,
            pop_rdx_rax,
        ];
        assert_eq!(emit(&alloc, Reg::RDI, Reg::RSI, Reg::RCX), saved.concat());
    }
}

#[cfg(test)]
mod imm_store_tests {
    use super::*;
    use crate::badc_codegen::ir::Inst;
    use alloc::vec::Vec;

    /// The function of `src` after the index fold, the first store its
    /// allocation writes from the instruction, and that allocation with
    /// room for the slots a test pins.
    fn marked_store(src: &str) -> (FunctionSsa, u32, Allocation) {
        marked_store_for(src, false)
    }

    /// [`marked_store`] with `-mstrict-align` or without it.
    fn marked_store_for(src: &str, strict_align: bool) -> (FunctionSsa, u32, Allocation) {
        let target = Target::LinuxX64;
        let program = crate::Compiler::with_target(
            alloc::format!("{src} int main(void){{ return 0; }}"),
            target,
        )
        .compile()
        .expect("compile");
        let options = crate::badc_codegen::ssa::bodies::BodyOptions {
            target,
            optimize: false,
            jump_tables: true,
            strict_align,
        };
        let mut funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs_with(&program, options)
            .expect("ssa");
        crate::badc_codegen::passes::index_fold::run(&mut funcs);
        for func in funcs {
            let mut alloc = super::super::ssa::reg_alloc::allocate(
                &func,
                target,
                crate::badc_codegen::FixedRegs::NONE,
            );
            if let Some(v) = alloc.folded.imm_store.iter().position(|&m| m) {
                alloc.spill_count = alloc.spill_count.max(2);
                return (func, v as u32, alloc);
            }
        }
        panic!("no store takes an immediate: {src}")
    }

    fn emit(func: &FunctionSsa, v: u32, alloc: &Allocation, abi: Abi) -> Vec<u8> {
        let frame = compute_frame(func, alloc, abi, Target::LinuxX64);
        let mut code = CodeBuf::default();
        emit_store_of_imm(&mut code, &func.insts[v as usize], func, alloc, frame, abi)
            .expect("emit_store_of_imm");
        code.into_bytes()
    }

    /// Spilled operands reload into r10 and r11, which the immediate
    /// leaves free: `mov dword [r10 + r11 * 4], 42`, `mov qword [r10], 7`.
    #[test]
    fn constant_store_through_spilled_operands() {
        let abi = Target::LinuxX64.abi();
        let (func, v, mut alloc) = marked_store("void put(int *a, long i){ a[i] = 42; }");
        let Inst::StoreIndexed { base, index, .. } = func.insts[v as usize] else {
            panic!("{:?}", func.insts[v as usize])
        };
        alloc.places[base as usize] = Place::Spill(0);
        alloc.places[index as usize] = Place::Spill(1);
        let code = emit(&func, v, &alloc, abi);
        let want = [0x43, 0xC7, 0x04, 0x9A, 0x2A, 0x00, 0x00, 0x00];
        assert!(code.ends_with(&want), "{code:02x?}");

        let (func, v, mut alloc) = marked_store("void put(long *p){ *p = 7; }");
        let Inst::Store { addr, .. } = func.insts[v as usize] else {
            panic!("{:?}", func.insts[v as usize])
        };
        alloc.places[addr as usize] = Place::Spill(0);
        let code = emit(&func, v, &alloc, abi);
        let want = [0x49, 0xC7, 0x02, 0x07, 0x00, 0x00, 0x00];
        assert!(code.ends_with(&want), "{code:02x?}");
    }

    /// Under strict alignment a packed quadword at offset 1 splits into
    /// byte stores of the sign-extended constant, least significant
    /// first, with no borrowed register; without it the store is one
    /// `mov qword` at that offset.
    #[test]
    fn packed_constant_store_splits_into_its_bytes() {
        let (func, v, mut alloc) = marked_store_for(
            "struct __attribute__((packed)) h { char t; long v; };\n\
             void put(struct h *p){ p->v = -3; }",
            true,
        );
        let Inst::Store { addr, disp: 1, .. } = func.insts[v as usize] else {
            panic!("{:?}", func.insts[v as usize])
        };
        alloc.places[addr as usize] = Place::IntReg(Reg::RDI.0);
        let mut abi = Target::LinuxX64.abi();
        assert_eq!(
            emit(&func, v, &alloc, abi),
            [0x48, 0xC7, 0x47, 0x01, 0xFD, 0xFF, 0xFF, 0xFF]
        );
        abi.strict_align = true;
        let mut want = alloc::vec![0xC6, 0x47, 0x01, 0xFD];
        for at in 2..9 {
            want.extend([0xC6, 0x47, at, 0xFF]);
        }
        assert_eq!(emit(&func, v, &alloc, abi), want);
    }
}

#[cfg(test)]
mod relax_branches_tests {
    use super::*;

    // jmp form: long_size 5; jcc form: long_size 6. Short form is 2
    // bytes; displacement is measured from the byte after the 2-byte
    // short instruction to the target offset.

    #[test]
    fn near_forward_branch_shortens() {
        // Single jmp at offset 0 to a block 100 bytes ahead: short rel
        // = 100 - 2 = 98, within i8.
        let short = relax_branches(&[(0, 5, 1, false)], &[0, 100], &[]);
        assert_eq!(short, vec![true]);
    }

    #[test]
    fn far_forward_branch_stays_long() {
        // Target 200 bytes ahead: short rel = 198, out of i8 range.
        let short = relax_branches(&[(0, 5, 1, false)], &[0, 200], &[]);
        assert_eq!(short, vec![false]);
    }

    #[test]
    fn backward_branch_shortens() {
        // jmp at offset 50 back to offset 0: short rel = 0 - 52 = -52.
        let short = relax_branches(&[(50, 5, 0, false)], &[0, 50], &[]);
        assert_eq!(short, vec![true]);
    }

    #[test]
    fn a_backward_branch_counts_the_padding_ahead_of_its_own_group() {
        // A jmp that opens its own group at offset 120, back to offset 0:
        // short rel -122 fits, but up to 10 bytes of padding ahead of the
        // jmp move it to -132.
        assert_eq!(
            relax_branches(&[(120, 5, 0, false)], &[0, 200], &[]),
            vec![true]
        );
        assert_eq!(
            relax_branches(&[(120, 5, 0, false)], &[0, 200], &[(120, 120, 10)]),
            vec![false]
        );
    }

    #[test]
    fn a_group_s_padding_counts_once_over_its_run() {
        // A group at 110 whose run starts at 40 takes up to 20 bytes
        // somewhere in 40..=110. A jump from 0 to 120 meets both ends and
        // takes it once: 118 + 20 = 138 is too far, though 118 + 10 fits.
        let short = |target, pads: &[(usize, usize, usize)]| {
            relax_branches(&[(0, 5, 1, false)], &[0, target], pads)[0]
        };
        assert!(!short(120, &[(40, 110, 20)]));
        assert!(short(120, &[(40, 110, 9)]));
        assert!(short(100, &[(40, 110, 20)]));
        // A span that starts past the group, or ends at the run's start,
        // takes none of it.
        assert!(relax_branches(&[(111, 5, 1, false)], &[0, 240], &[(40, 110, 20)])[0]);
        assert!(short(129, &[(129, 200, 30)]));
    }

    #[test]
    fn forward_boundary_127_shortens_128_does_not() {
        // Short instr ends at offset 2; target 129 -> rel 127 (fits),
        // target 130 -> rel 128 (does not).
        assert_eq!(
            relax_branches(&[(0, 5, 1, false)], &[0, 129], &[]),
            vec![true]
        );
        assert_eq!(
            relax_branches(&[(0, 5, 1, false)], &[0, 130], &[]),
            vec![false]
        );
    }

    #[test]
    fn cascade_inner_shortening_brings_outer_into_range() {
        // branch0 (offset 0) targets block 2 at 132; branch1 (offset 5)
        // targets block 1 at 10 and shortens first (rel 3), removing 3
        // bytes before branch0's target. branch0's short rel then
        // becomes 132 - 3 - 2 = 127 -> fits. A single all-long pass
        // (rel 130) would have missed branch0.
        let short = relax_branches(&[(0, 5, 2, false), (5, 5, 1, false)], &[0, 10, 132], &[]);
        assert_eq!(short, vec![true, true]);
        // One more byte of distance defeats the cascade for branch0.
        let short = relax_branches(&[(0, 5, 2, false), (5, 5, 1, false)], &[0, 10, 133], &[]);
        assert_eq!(short, vec![false, true]);
    }

    #[test]
    fn pinned_branch_keeps_the_long_form() {
        // An inline-asm template branch is emitted before relaxation runs, so
        // it stays long however close its target is.
        let short = relax_branches(&[(0, 5, 1, true)], &[0, 10], &[]);
        assert_eq!(short, vec![false]);
        // Its bytes still count for the branches around it.
        let short = relax_branches(&[(0, 5, 1, true), (5, 5, 2, false)], &[0, 10, 20], &[]);
        assert_eq!(short, vec![false, true]);
    }

    #[test]
    fn jcc_long_size_six_removes_four_bytes() {
        // A shortened jcc removes 4 bytes (6 -> 2). Two jccs whose
        // combined 8-byte saving brings a third into range.
        // block layout: b0@0, b1@4, b2@8, b3@140.
        // branch0@0 -> b3(140): all-long rel 138; after the two inner
        // jccs shorten (save 8), rel = 140 - 8 - 2 = 130 -> still out.
        let short = relax_branches(
            &[(0, 6, 3, false), (8, 6, 1, false), (16, 6, 2, false)],
            &[0, 4, 8, 140],
            &[],
        );
        assert!(short[1]);
        assert!(short[2]);
        assert!(!short[0]);
        // Pull the target in by 3 so the saving is enough: 134 - 8 - 2 = 124.
        let short = relax_branches(
            &[(0, 6, 3, false), (8, 6, 1, false), (16, 6, 2, false)],
            &[0, 4, 8, 134],
            &[],
        );
        assert!(short[0]);
    }
}

#[cfg(test)]
mod code_mode_tests {
    use alloc::vec::Vec;

    /// Bytes a file-scope asm stream assembles to, in section order.
    fn assemble(text: &str) -> Vec<u8> {
        assemble_relocs(text).0
    }

    /// One relocation as `(offset, width, signed, symbol, addend)`.
    type Reloc = (u32, u8, bool, alloc::string::String, i64);

    /// Bytes plus the relocations left after the sections materialize --
    /// what the object writer receives, so a reference the layout resolves
    /// is folded away here. Offsets are within the
    /// concatenated sections, in section order.
    fn assemble_relocs(text: &str) -> (Vec<u8>, Vec<Reloc>) {
        use crate::badc_codegen::asm::AsmComments;
        use crate::badc_codegen::asm::AsmSectionSink;
        use crate::badc_codegen::asm::AsmSectionTarget;
        use crate::badc_codegen::asm::{materialize_file_asm, prepare_file_asm_text};
        // The driver prepares the template (comment stripping, `.macro` and
        // equate expansion) before the section parse reads it.
        let text = prepare_file_asm_text(text, AsmComments::X86)
            .checked()
            .expect("prepares");
        let mut sink = AsmSectionSink::default();
        materialize_file_asm(
            &[text],
            crate::badc_codegen::asm::GNU_X64,
            AsmComments::X86,
            &|blocks| {
                super::encode_x86_file_asm_section_code(
                    blocks,
                    crate::badc_codegen::ElfClass::Elf64,
                )
                .map(drop)
            },
            &mut sink,
        )
        .expect("assembles");
        let (mut out, mut rs) = (Vec::new(), Vec::new());
        for s in sink.sections().iter() {
            for r in &s.relocs {
                let name = match &r.target {
                    AsmSectionTarget::Symbol(n) => n.clone(),
                    t => alloc::format!("{t:?}"),
                };
                rs.push((
                    r.offset + out.len() as u32,
                    r.width,
                    r.signed,
                    name,
                    r.addend,
                ));
            }
            out.extend_from_slice(&s.bytes);
        }
        (out, rs)
    }

    /// GNU as reads an operand without the blanks beside its punctuation.
    #[test]
    fn blanks_beside_operand_punctuation_do_not_count() {
        for (spaced, plain) in [
            ("leaq 0x1a8 (% rdi), % r8", "leaq 0x1a8(%rdi), %r8"),
            ("pushq\t%\trbx", "pushq %rbx"),
            ("jmp * % rax", "jmp *%rax"),
            ("call *8 ( % rax , % rcx , 4 )", "call *8(%rax,%rcx,4)"),
            ("movq % fs : 0, % rax", "movq %fs:0, %rax"),
            ("movq %fs:(% rax), % rcx", "movq %fs:(%rax), %rcx"),
            ("fxch % st ( 1 )", "fxch %st(1)"),
            ("addl $ - 5 , % ecx", "addl $-5, %ecx"),
            ("addl $(7 % 4), % eax", "addl $3, %eax"),
            (
                "rep stosb ; lock incl ( % rdi )",
                "rep stosb\nlock incl (%rdi)",
            ),
            (
                "vmovups % zmm1, % zmm2 { % k1 } { z }",
                "vmovups %zmm1, %zmm2{%k1}{z}",
            ),
            ("1: jmp 1b ; movb $' , %al", "1: jmp 1b\nmovb $32, %al"),
            (
                "movb $',, %al ; movb $'\\'', %cl; movb $'a , %dl",
                "movb $44, %al\nmovb $39, %cl\nmovb $97, %dl",
            ),
            (".long 7 % 4, 9 % (2 + 2)", ".long 3, 1"),
        ] {
            assert_eq!(assemble(spaced), assemble(plain), "{spaced}");
        }
    }

    /// Each x87 routine expanded in place of its call is the encoding of
    /// its text.
    #[test]
    fn x87_routine_sequences_encode_their_text() {
        use crate::badc_codegen::x86_64::x87_routines;
        let mut names = 0;
        for (name, pieces) in x87_routines::all() {
            let insns = || pieces.iter().flat_map(|p| p.iter());
            let text: alloc::string::String =
                insns().map(|(t, _)| alloc::format!("{t}\n")).collect();
            let bytes: Vec<u8> = insns().flat_map(|(_, b)| b.iter().copied()).collect();
            assert_eq!(assemble(&text), bytes, "{name}");
            assert!(x87_routines::body(name).is_some());
            names += 1;
        }
        assert_eq!(names, 19);
        assert!(x87_routines::body("__powixf2").is_none());
    }

    /// The diagnostic a stream the assembler rejects produces, from encoding
    /// or from the layout the sections materialize against.
    fn assemble_err(text: &str) -> alloc::string::String {
        use crate::badc_codegen::asm::AsmComments;
        use crate::badc_codegen::asm::AsmSectionSink;
        use crate::badc_codegen::asm::{materialize_file_asm, prepare_file_asm_text};
        let text = prepare_file_asm_text(text, AsmComments::X86)
            .checked()
            .expect("prepares");
        let mut sink = AsmSectionSink::default();
        materialize_file_asm(
            &[text],
            crate::badc_codegen::asm::GNU_X64,
            AsmComments::X86,
            &|blocks| {
                super::encode_x86_file_asm_section_code(
                    blocks,
                    crate::badc_codegen::ElfClass::Elf64,
                )
                .map(drop)
            },
            &mut sink,
        )
        .expect_err("rejected")
    }

    /// A label difference is an absolute value in an immediate and in a
    /// memory displacement. The field is fixed when the instruction is
    /// assembled, so a backward difference takes the narrow field and a
    /// forward one keeps the wide one.
    #[test]
    fn file_scope_x86_label_difference_operand_assembles() {
        let (bytes, relocs) = assemble_relocs(
            ".pushsection .t,\"ax\"\n\
             1:\n\
             nop\n\
             2:\n\
             subl $(2b - 1b), %ebp\n\
             subl $(4f - 3f), %ebp\n\
             movl (2b - 1b)(%rax), %ebx\n\
             movl (4f - 3f)(%rax), %ecx\n\
             3:\n\
             nop\n\
             4:\n\
             nop\n\
             .popsection\n",
        );
        assert_eq!(
            bytes,
            alloc::vec![
                0x90, // nop
                0x83, 0xed, 0x01, // subl $1, %ebp        imm8, backward
                0x81, 0xed, 0x01, 0x00, 0x00, 0x00, // subl $1, %ebp  imm32, forward
                0x8b, 0x58, 0x01, // movl 1(%rax), %ebx   disp8, backward
                0x8b, 0x88, 0x01, 0x00, 0x00, 0x00, // movl 1(%rax), %ecx  disp32, forward
                0x90, 0x90,
            ]
        );
        assert!(
            relocs.is_empty(),
            "a folded difference relocates: {relocs:?}"
        );
    }

    /// `vmovss` and `vmovsd` load and store a scalar; between two registers
    /// they take three operands. Bytes from clang's assembler.
    #[test]
    fn file_scope_x86_scalar_vex_moves() {
        let bytes = assemble(
            ".pushsection .t,\"ax\"\n\
             vmovss 8(%rsp), %xmm1\n\
             vmovsd %xmm2, (%rdi)\n\
             vmovss %xmm9, 4(%rax,%rcx,2)\n\
             vmovsd (%r8), %xmm0\n\
             vmovss %xmm15, (%r9,%r10)\n\
             .popsection\n",
        );
        #[rustfmt::skip]
        let want = [
            0xc5, 0xfa, 0x10, 0x4c, 0x24, 0x08,
            0xc5, 0xfb, 0x11, 0x17,
            0xc5, 0x7a, 0x11, 0x4c, 0x48, 0x04,
            0xc4, 0xc1, 0x7b, 0x10, 0x00,
            0xc4, 0x01, 0x7a, 0x11, 0x3c, 0x11,
        ];
        assert_eq!(bytes, want);
        let refused = assemble_err(".pushsection .t,\"ax\"\nvmovsd %xmm1, %xmm0\n.popsection\n");
        assert!(refused.contains("`vmovsd` takes ("), "{refused}");
    }

    /// A symbol or an integer written bare is a memory reference to `lea`
    /// as to any instruction but a branch. Bytes from clang's assembler.
    #[test]
    fn file_scope_x86_lea_of_a_bare_address() {
        let (bytes, relocs) = assemble_relocs(
            ".pushsection .t,\"ax\"\n\
             leaq target_cell, %rax\n\
             leal target_cell+8, %ecx\n\
             leaq 0x1234, %rdx\n\
             .popsection\n",
        );
        #[rustfmt::skip]
        let want = [
            0x48, 0x8d, 0x04, 0x25, 0, 0, 0, 0,
            0x8d, 0x0c, 0x25, 0, 0, 0, 0,
            0x48, 0x8d, 0x14, 0x25, 0x34, 0x12, 0, 0,
        ];
        assert_eq!(bytes, want);
        let sites: alloc::vec::Vec<(u32, &str, i64)> =
            relocs.iter().map(|r| (r.0, r.3.as_str(), r.4)).collect();
        assert_eq!(sites, [(4, "target_cell", 0), (11, "target_cell", 8)]);
    }

    /// The half-register moves copy a quadword between memory and half an
    /// XMM register; with a register source the opcodes are other
    /// instructions and the form is refused. Bytes from clang's assembler.
    #[test]
    fn file_scope_x86_half_register_moves() {
        let bytes = assemble(
            ".pushsection .t,\"ax\"\n\
             movlps %xmm0, (%rsp)\n\
             movlps 40(%rsp), %xmm9\n\
             movhps %xmm1, 8(%rax,%rcx,4)\n\
             movhps (%rdi), %xmm2\n\
             movlpd %xmm1, 112(%rsp)\n\
             movlpd (%r8), %xmm12\n\
             movhpd %xmm3, (%rsi)\n\
             .popsection\n",
        );
        #[rustfmt::skip]
        let want = [
            0x0f, 0x13, 0x04, 0x24,
            0x44, 0x0f, 0x12, 0x4c, 0x24, 0x28,
            0x0f, 0x17, 0x4c, 0x88, 0x08,
            0x0f, 0x16, 0x17,
            0x66, 0x0f, 0x13, 0x4c, 0x24, 0x70,
            0x66, 0x45, 0x0f, 0x12, 0x20,
            0x66, 0x0f, 0x17, 0x1e,
        ];
        assert_eq!(bytes, want);
        let refused = assemble_err(".pushsection .t,\"ax\"\nmovlps %xmm1, %xmm0\n.popsection\n");
        assert!(
            refused.contains("`movlps` takes (xmm, m64) or (m64, xmm)"),
            "{refused}"
        );
    }

    /// A branch through a `.set` alias takes the location of the name the
    /// chain ends at and the binding of the name written: a local alias of a
    /// global resolves in place, a global or weak one keeps its relocation at
    /// the long form's width, against its own name. A data field keeps the
    /// name written.
    #[test]
    fn file_scope_x86_branch_binds_as_the_alias_name_does() {
        let (bytes, relocs) = assemble_relocs(
            ".pushsection .t,\"ax\"\n\
             .globl gtgt\n\
             gtgt:\n\
             ret\n\
             .set la, gtgt\n\
             call la\n\
             jmp la\n\
             .globl ga\n\
             .set ga, gtgt\n\
             call ga\n\
             .weak wa\n\
             .set wa, gtgt\n\
             jmp wa\n\
             call gtgt\n\
             .popsection\n\
             .pushsection .d,\"a\"\n\
             .quad la\n\
             .popsection\n",
        );
        assert_eq!(
            bytes[..23],
            [
                0xc3, // ret
                0xe8, 0xfa, 0xff, 0xff, 0xff, // call la    local alias, in place
                0xeb, 0xf8, // jmp la     local alias, short in place
                0xe8, 0x00, 0x00, 0x00, 0x00, // call ga    global alias, relocated
                0xe9, 0x00, 0x00, 0x00, 0x00, // jmp wa     weak alias, long + relocated
                0xe8, 0x00, 0x00, 0x00, 0x00, // call gtgt
            ]
        );
        let sites: alloc::vec::Vec<(u32, &str, i64)> =
            relocs.iter().map(|r| (r.0, r.3.as_str(), r.4)).collect();
        assert_eq!(
            sites,
            [
                (9, "ga", -4),
                (14, "wa", -4),
                (19, "gtgt", -4),
                (23, "la", 0)
            ],
            "a rebindable alias names itself, in an instruction field and a data field"
        );
    }

    /// The two rules a `.set` alias answers to must agree: the binding the
    /// symbol table gives the name decides whether the link may rebind a
    /// reference to it, and a reference the link may rebind cannot reduce to a
    /// location of this unit. So where the chain ends at a name the link does
    /// not bind, a rebindable alias keeps its own relocation rather than the
    /// chain end, and a local one resolves in place.
    #[test]
    fn a_rebindable_alias_of_a_local_target_keeps_its_relocation() {
        let (_, relocs) = assemble_relocs(
            ".pushsection .t,\"ax\"\n\
             base:\n\
             ret\n\
             t:\n\
             ret\n\
             .set la, t\n\
             call la\n\
             .globl ga\n\
             .set ga, t\n\
             call ga\n\
             .weak wa\n\
             .set wa, t\n\
             call wa\n\
             .popsection\n",
        );
        let sites: alloc::vec::Vec<(&str, i64)> =
            relocs.iter().map(|r| (r.3.as_str(), r.4)).collect();
        assert_eq!(
            sites,
            [("ga", -4), ("wa", -4)],
            "a local alias resolves in place; a rebindable one names itself"
        );
    }

    /// `.org` reads its target against the final layout, so operator order
    /// does not decide whether the target reduces: every spelling is
    /// accepted with the same padding.
    #[test]
    fn file_scope_x86_org_target_folds_regardless_of_association() {
        for expr in [". + 662b-661b", ". + (662b-661b)", ". + 662b - 661b"] {
            let bytes = assemble(&alloc::format!(
                ".pushsection .t,\"ax\"\n\
                 661:\n\
                 nop\n\
                 nop\n\
                 662:\n\
                 .org {expr}\n\
                 ret\n\
                 .popsection\n"
            ));
            assert_eq!(bytes, alloc::vec![0x90, 0x90, 0x00, 0x00, 0xc3], "{expr}");
        }
    }

    /// `crc32` encodes `r32, r/m8|r/m16|r/m32` and `r64, r/m8|r/m64`: REX.W is
    /// the accumulator width, a register source names the source width, and the
    /// size suffix supplies it only for a memory source.
    #[test]
    fn crc32_operand_widths_assemble() {
        for (src, want) in [
            ("crc32 %al, %edi\n", &[0xf2, 0x0f, 0x38, 0xf0, 0xf8][..]),
            (
                "crc32 %al, %rdi\n",
                &[0xf2, 0x48, 0x0f, 0x38, 0xf0, 0xf8][..],
            ),
            (
                "crc32 %ax, %edi\n",
                &[0x66, 0xf2, 0x0f, 0x38, 0xf1, 0xf8][..],
            ),
            ("crc32 %eax, %edi\n", &[0xf2, 0x0f, 0x38, 0xf1, 0xf8][..]),
            // The 3-way crc32c combine step: a 64-bit register source with a
            // 64-bit accumulator, which the unsuffixed spelling names.
            (
                "crc32 %rax, %rdi\n",
                &[0xf2, 0x48, 0x0f, 0x38, 0xf1, 0xf8][..],
            ),
            (
                "crc32q %rax, %rdi\n",
                &[0xf2, 0x48, 0x0f, 0x38, 0xf1, 0xf8][..],
            ),
            (
                "crc32 %r15, %r8\n",
                &[0xf2, 0x4d, 0x0f, 0x38, 0xf1, 0xc7][..],
            ),
            (
                "crc32 %r15b, %r8d\n",
                &[0xf2, 0x45, 0x0f, 0x38, 0xf0, 0xc7][..],
            ),
            // spl/bpl/sil/dil as the byte source take a bare REX.
            (
                "crc32 %sil, %edi\n",
                &[0xf2, 0x40, 0x0f, 0x38, 0xf0, 0xfe][..],
            ),
            // A memory source takes its width from the suffix, or from the
            // accumulator when unsuffixed.
            ("crc32b (%rsi), %edi\n", &[0xf2, 0x0f, 0x38, 0xf0, 0x3e][..]),
            (
                "crc32b (%rsi), %rdi\n",
                &[0xf2, 0x48, 0x0f, 0x38, 0xf0, 0x3e][..],
            ),
            (
                "crc32w (%rsi), %edi\n",
                &[0x66, 0xf2, 0x0f, 0x38, 0xf1, 0x3e][..],
            ),
            ("crc32 (%rsi), %edi\n", &[0xf2, 0x0f, 0x38, 0xf1, 0x3e][..]),
            (
                "crc32 (%rsi), %rdi\n",
                &[0xf2, 0x48, 0x0f, 0x38, 0xf1, 0x3e][..],
            ),
            (
                "crc32q (%rsi,%rcx,2), %r9\n",
                &[0xf2, 0x4c, 0x0f, 0x38, 0xf1, 0x0c, 0x4e][..],
            ),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
        // Pairs the encoding has no room for, and a suffix contradicting the
        // source register: each is rejected.
        for src in [
            "crc32 %rax, %edi\n",
            "crc32 %eax, %rdi\n",
            "crc32 %ax, %rdi\n",
            "crc32l %eax, %rdi\n",
            "crc32q (%rsi), %edi\n",
            "crc32w (%rsi), %rdi\n",
            "crc32 %al, %di\n",
            "crc32 %al, %dil\n",
            "crc32 (%rsi), %di\n",
            "crc32b %eax, %edi\n",
            "crc32l %al, %edi\n",
        ] {
            assert!(assemble_err(src).contains("crc32"), "{src}");
        }
    }

    /// The SSE / AVX / opmask / BMI forms of the generated SIMD catalog: a
    /// memory width from the suffix (`cvtsi2sd` reads 32 bits unsuffixed),
    /// the VEX.vvvv and imm8[7:4] register fields, and one form of each shape
    /// the hand-written arms encoded. Bytes from clang's assembler.
    #[test]
    fn simd_catalog_forms_match_the_assembler() {
        for (src, want) in [
            ("haddps %xmm2, %xmm1\n", &[0xf2, 0x0f, 0x7c, 0xca][..]),
            (
                "vfmadd231sd %xmm3, %xmm2, %xmm1\n",
                &[0xc4, 0xe2, 0xe9, 0xb9, 0xcb][..],
            ),
            (
                "vcvtsi2sdq %rax, %xmm2, %xmm1\n",
                &[0xc4, 0xe1, 0xeb, 0x2a, 0xc8][..],
            ),
            (
                "vcvtsi2sdl (%rax), %xmm2, %xmm1\n",
                &[0xc5, 0xeb, 0x2a, 0x08][..],
            ),
            ("cvtsi2sd (%rax), %xmm1\n", &[0xf2, 0x0f, 0x2a, 0x08][..]),
            (
                "cvtsi2sdq (%rax), %xmm1\n",
                &[0xf2, 0x48, 0x0f, 0x2a, 0x08][..],
            ),
            (
                "vblendvps %xmm4, %xmm3, %xmm2, %xmm1\n",
                &[0xc4, 0xe3, 0x69, 0x4a, 0xcb, 0x40][..],
            ),
            (
                "pcmpistri $0x5a, %xmm2, %xmm1\n",
                &[0x66, 0x0f, 0x3a, 0x63, 0xca, 0x5a][..],
            ),
            (
                "vmaxsd (%r9,%r10,4), %xmm10, %xmm9\n",
                &[0xc4, 0x01, 0x2b, 0x5f, 0x0c, 0x91][..],
            ),
            (
                "movddup -8(%rbp), %xmm3\n",
                &[0xf2, 0x0f, 0x12, 0x5d, 0xf8][..],
            ),
            ("pxor %xmm9, %xmm10\n", &[0x66, 0x45, 0x0f, 0xef, 0xd1][..]),
            ("movdqa (%rax), %xmm1\n", &[0x66, 0x0f, 0x6f, 0x08][..]),
            ("addps %xmm3, %xmm4\n", &[0x0f, 0x58, 0xe3][..]),
            (
                "pshufd $0x1b, %xmm1, %xmm2\n",
                &[0x66, 0x0f, 0x70, 0xd1, 0x1b][..],
            ),
            ("psrld $3, %xmm5\n", &[0x66, 0x0f, 0x72, 0xd5, 0x03][..]),
            ("movmskps %xmm1, %eax\n", &[0x0f, 0x50, 0xc1][..]),
            (
                "cvttsd2si %xmm1, %rax\n",
                &[0xf2, 0x48, 0x0f, 0x2c, 0xc1][..],
            ),
            (
                "vaddps %ymm3, %ymm2, %ymm1\n",
                &[0xc5, 0xec, 0x58, 0xcb][..],
            ),
            (
                "vpxor %xmm11, %xmm10, %xmm9\n",
                &[0xc4, 0x41, 0x29, 0xef, 0xcb][..],
            ),
            ("vmovdqu (%rsi), %ymm0\n", &[0xc5, 0xfe, 0x6f, 0x06][..]),
            ("vmovd %xmm1, %eax\n", &[0xc5, 0xf9, 0x7e, 0xc8][..]),
            ("vmovq %rax, %xmm1\n", &[0xc4, 0xe1, 0xf9, 0x6e, 0xc8][..]),
            (
                "vpsrld $3, %ymm5, %ymm6\n",
                &[0xc5, 0xcd, 0x72, 0xd5, 0x03][..],
            ),
            (
                "vpslld %xmm2, %ymm3, %ymm4\n",
                &[0xc5, 0xe5, 0xf2, 0xe2][..],
            ),
            (
                "vpermilps $0x1b, %ymm1, %ymm2\n",
                &[0xc4, 0xe3, 0x7d, 0x04, 0xd1, 0x1b][..],
            ),
            (
                "vperm2f128 $0x21, %ymm3, %ymm2, %ymm1\n",
                &[0xc4, 0xe3, 0x6d, 0x06, 0xcb, 0x21][..],
            ),
            (
                "vpbroadcastd %xmm1, %ymm2\n",
                &[0xc4, 0xe2, 0x7d, 0x58, 0xd1][..],
            ),
            (
                "vpmovzxbw (%rax), %ymm3\n",
                &[0xc4, 0xe2, 0x7d, 0x30, 0x18][..],
            ),
            (
                "vextracti128 $1, %ymm1, %xmm2\n",
                &[0xc4, 0xe3, 0x7d, 0x39, 0xca, 0x01][..],
            ),
            (
                "vinserti128 $1, %xmm3, %ymm2, %ymm1\n",
                &[0xc4, 0xe3, 0x6d, 0x38, 0xcb, 0x01][..],
            ),
            (
                "vpinsrd $2, %eax, %xmm1, %xmm2\n",
                &[0xc4, 0xe3, 0x71, 0x22, 0xd0, 0x02][..],
            ),
            (
                "vpextrq $1, %xmm3, %rax\n",
                &[0xc4, 0xe3, 0xf9, 0x16, 0xd8, 0x01][..],
            ),
            (
                "vpblendvb %ymm4, %ymm3, %ymm2, %ymm1\n",
                &[0xc4, 0xe3, 0x6d, 0x4c, 0xcb, 0x40][..],
            ),
            ("vmovmskps %ymm1, %eax\n", &[0xc5, 0xfc, 0x50, 0xc1][..]),
            ("vcvtpd2psy (%rax), %xmm0\n", &[0xc5, 0xfd, 0x5a, 0x00][..]),
            ("kandw %k3, %k2, %k1\n", &[0xc5, 0xec, 0x41, 0xcb][..]),
            ("kmovw %k1, %eax\n", &[0xc5, 0xf8, 0x93, 0xc1][..]),
            ("kmovq (%rax), %k2\n", &[0xc4, 0xe1, 0xf8, 0x90, 0x10][..]),
            ("vzeroupper\n", &[0xc5, 0xf8, 0x77][..]),
            (
                "shlx %rcx, %rax, %rdx\n",
                &[0xc4, 0xe2, 0xf1, 0xf7, 0xd0][..],
            ),
            (
                "andn %ecx, %ebx, %eax\n",
                &[0xc4, 0xe2, 0x60, 0xf2, 0xc1][..],
            ),
            (
                "rorx $5, (%rdi), %r8\n",
                &[0xc4, 0x63, 0xfb, 0xf0, 0x07, 0x05][..],
            ),
            (
                "{vex} vpdpbusd %xmm3, %xmm2, %xmm1\n",
                &[0xc4, 0xe2, 0x69, 0x50, 0xcb][..],
            ),
            // `movd` with a 64-bit register is `movq`, and the MMX forms take
            // no SIMD prefix.
            ("movd %rax, %xmm0\n", &[0x66, 0x48, 0x0f, 0x6e, 0xc0][..]),
            ("movd %xmm9, %r10\n", &[0x66, 0x4d, 0x0f, 0x7e, 0xca][..]),
            ("movd %eax, %mm1\n", &[0x0f, 0x6e, 0xc8][..]),
            ("movd %mm1, (%rsi)\n", &[0x0f, 0x7e, 0x0e][..]),
            ("movd (%rax), %xmm1\n", &[0x66, 0x0f, 0x6e, 0x08][..]),
            ("movd %rcx, %mm2\n", &[0x48, 0x0f, 0x6e, 0xd1][..]),
            ("paddb %mm1, %mm0\n", &[0x0f, 0xfc, 0xc1][..]),
            ("pshufw $0x1b, %mm2, %mm3\n", &[0x0f, 0x70, 0xda, 0x1b][..]),
            ("cvtpi2ps (%rax), %xmm1\n", &[0x0f, 0x2a, 0x08][..]),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
        // A memory operand alone does not state a narrowing convert's vector
        // length, and a VEX form of an AVX-512 instruction needs `{vex}`.
        assert!(assemble_err("vcvtpd2ps (%rax), %xmm0\n").contains("vector length"));
        assert_eq!(assemble("vpdpbusd %xmm3, %xmm2, %xmm1\n")[0], 0x62);
    }

    /// An AT&T size suffix states the width of the registers in the
    /// instruction's general-register slots: one that none of them has is
    /// refused, while a fixed register slot (the `%cl` count, the `%dx` port)
    /// is not sized by it. Bytes from clang.
    #[test]
    fn a_size_suffix_names_the_registers_width() {
        for (src, want) in [
            ("movzbl %al, %ecx\n", &[0x0f, 0xb6, 0xc8][..]),
            ("shlw %cl, %ax\n", &[0x66, 0xd3, 0xe0][..]),
            ("outb %al, %dx\n", &[0xee][..]),
            ("addw %ax, %bx\n", &[0x66, 0x01, 0xc3][..]),
            ("movb %ah, %bl\n", &[0x88, 0xe3][..]),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
        for src in ["addw %al, %bl\n", "movl %ax, %bx\n", "outw %al, %dx\n"] {
            assert!(!assemble_err(src).is_empty(), "{src}");
        }
    }

    /// `.code16` / `.code32` / `.code64` select the encoding mode of the
    /// instructions that follow, and the state carries across a section switch
    /// as it does in the assembler's input stream.
    #[test]
    fn code_directives_select_the_encoding_mode() {
        assert_eq!(
            assemble(".code16\nmovl %eax, %ebx\nmov %ax, %bx\n"),
            [0x66, 0x89, 0xc3, 0x89, 0xc3]
        );
        assert_eq!(
            assemble(".code32\nmovl %eax, %ebx\nmov %ax, %bx\n"),
            [0x89, 0xc3, 0x66, 0x89, 0xc3]
        );
        assert_eq!(
            assemble("movl %eax, %ebx\nmov %ax, %bx\n"),
            [0x89, 0xc3, 0x66, 0x89, 0xc3]
        );
        // The mode switches mid-stream and carries into the next section.
        assert_eq!(
            assemble(".code16\npushw %si\n.code64\npush %rsi\n.code32\npush %esi\n"),
            [0x56, 0x56, 0x56]
        );
        assert_eq!(
            assemble(".code16\n.section \"a\",\"ax\"\nmovl %eax, %ebx\n"),
            [0x66, 0x89, 0xc3]
        );
    }

    /// The mode also selects the no-op forms alignment padding takes: a
    /// 32-bit no-op decodes to a shorter instruction under 16-bit addressing,
    /// leaving its tail bytes to run as whatever they decode to. A 7-byte gap
    /// in each mode.
    #[test]
    fn code_directives_select_the_alignment_nops() {
        assert_eq!(
            assemble(".code16\nnop\n.balign 8\nret\n.code64\n.balign 16\nret\n"),
            [
                0x90, 0x89, 0xf6, 0x2e, 0x8d, 0xb4, 0x00, 0x00, 0xc3, 0x0f, 0x1f, 0x80, 0x00, 0x00,
                0x00, 0x00, 0xc3
            ]
        );
    }

    /// A width class the instruction catalog spells out member by member
    /// still takes the operand-size prefix. `and`'s ModRM immediate group is
    /// written `r/m16, imm16` / `r/m32, imm32` / `r/m64, imms32` rather than
    /// `rv/mv, immv`, and `lea` reaches the catalog without its 16-bit
    /// destination row at all; a 32-bit member of either under `.code16` is
    /// what the x86 real-mode trampoline runs. A group with no 16-bit member
    /// is the `y` class, which REX.W alone selects and `66` does not reach.
    #[test]
    fn spelled_out_width_class_takes_the_operand_size_prefix() {
        for (src, want) in [
            (
                ".code16\nandl $0x000f00f0, %ecx\n",
                &[0x66, 0x81, 0xe1, 0xf0, 0x00, 0x0f, 0x00][..],
            ),
            (
                ".code16\nandl $0x0700a169, %edx\n",
                &[0x66, 0x81, 0xe2, 0x69, 0xa1, 0x00, 0x07][..],
            ),
            (
                ".code16\nandl $0x12345678, 4(%bx)\n",
                &[0x66, 0x81, 0x67, 0x04, 0x78, 0x56, 0x34, 0x12][..],
            ),
            (
                ".code16\nandw $0x1234, %cx\n",
                &[0x81, 0xe1, 0x34, 0x12][..],
            ),
            (
                ".code16\nandw $0x1234, 4(%bx)\n",
                &[0x81, 0x67, 0x04, 0x34, 0x12][..],
            ),
            (".code16\nandl $0x7f, %ecx\n", &[0x66, 0x83, 0xe1, 0x7f][..]),
            (
                ".code16\nleal 4(%bx), %eax\n",
                &[0x66, 0x8d, 0x47, 0x04][..],
            ),
            (".code16\nleaw 4(%bx), %ax\n", &[0x8d, 0x47, 0x04][..]),
            (".code16\nptwrite %eax\n", &[0xf3, 0x0f, 0xae, 0xe0][..]),
            (
                ".code32\nandl $0x000f00f0, %ecx\n",
                &[0x81, 0xe1, 0xf0, 0x00, 0x0f, 0x00][..],
            ),
            (
                ".code32\nandw $0x1234, %cx\n",
                &[0x66, 0x81, 0xe1, 0x34, 0x12][..],
            ),
            (".code32\nleal 4(%ebx), %eax\n", &[0x8d, 0x43, 0x04][..]),
            (
                ".code32\nleaw 4(%ebx), %ax\n",
                &[0x66, 0x8d, 0x43, 0x04][..],
            ),
            (".code32\nptwrite %eax\n", &[0xf3, 0x0f, 0xae, 0xe0][..]),
            (
                "andq $0x000f00f0, %rcx\n",
                &[0x48, 0x81, 0xe1, 0xf0, 0x00, 0x0f, 0x00][..],
            ),
            (
                "andl $0x000f00f0, %ecx\n",
                &[0x81, 0xe1, 0xf0, 0x00, 0x0f, 0x00][..],
            ),
            ("leaw 4(%rbx), %ax\n", &[0x66, 0x8d, 0x43, 0x04][..]),
            ("leal 4(%rbx), %eax\n", &[0x8d, 0x43, 0x04][..]),
            ("leaq 4(%rbx), %rax\n", &[0x48, 0x8d, 0x43, 0x04][..]),
            ("ptwrite %eax\n", &[0xf3, 0x0f, 0xae, 0xe0][..]),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
    }

    /// The prefixes go in the order segment, address size, operand size,
    /// then repeat / lock, whatever the mode.
    #[test]
    fn prefix_order_assembles() {
        assert_eq!(assemble(".code16\nrep movsl\n"), [0x66, 0xf3, 0xa5]);
        assert_eq!(assemble(".code16\nrep movsw\n"), [0xf3, 0xa5]);
        assert_eq!(assemble(".code32\nrep movsw\n"), [0x66, 0xf3, 0xa5]);
        assert_eq!(assemble("rep movsw\n"), [0x66, 0xf3, 0xa5]);
        assert_eq!(assemble("rep movsq\n"), [0xf3, 0x48, 0xa5]);
        assert_eq!(
            assemble(".code16\nlock addl $1, (%bx)\n"),
            [0x66, 0xf0, 0x83, 0x07, 0x01]
        );
        assert_eq!(
            assemble("lock addw $1, (%rax)\n"),
            [0x66, 0xf0, 0x83, 0x00, 0x01]
        );
    }

    /// A near branch's displacement follows the operand size: 16-bit in a
    /// `.code16` stub unless the AT&T suffix names the other width.
    #[test]
    fn branch_displacement_width_follows_the_mode() {
        assert_eq!(assemble(".code16\ncall f\n"), [0xe8, 0, 0]);
        assert_eq!(assemble(".code16\ncalll f\n"), [0x66, 0xe8, 0, 0, 0, 0]);
        assert_eq!(assemble(".code16\njmp f\n"), [0xe9, 0, 0]);
        assert_eq!(assemble(".code16\njz f\n"), [0x0f, 0x84, 0, 0]);
        assert_eq!(assemble(".code32\ncall f\n"), [0xe8, 0, 0, 0, 0]);
        assert_eq!(assemble("call f\n"), [0xe8, 0, 0, 0, 0]);
    }

    /// The direct far branch `ljmp` / `lcall $seg, $off` is `ptr16:16` or
    /// `ptr16:32` (EA / 9A) with the offset first and the selector after it.
    /// The offset width is the mode default unless the AT&T suffix names the
    /// other one, which the 0x66 prefix then selects.
    #[test]
    fn direct_far_branch_assembles() {
        for (src, bytes) in [
            (
                ".code16\nljmp $0x1234, $0x5678\n",
                &[0xea, 0x78, 0x56, 0x34, 0x12][..],
            ),
            (
                ".code16\nljmpw $0x1234, $0x5678\n",
                &[0xea, 0x78, 0x56, 0x34, 0x12][..],
            ),
            (
                ".code16\nljmpl $0x1234, $0x12345678\n",
                &[0x66, 0xea, 0x78, 0x56, 0x34, 0x12, 0x34, 0x12][..],
            ),
            (
                ".code16\nlcall $0x1234, $0x5678\n",
                &[0x9a, 0x78, 0x56, 0x34, 0x12][..],
            ),
            (
                ".code16\nlcalll $0x1234, $0x12345678\n",
                &[0x66, 0x9a, 0x78, 0x56, 0x34, 0x12, 0x34, 0x12][..],
            ),
            (
                ".code32\nljmp $0x1234, $0x12345678\n",
                &[0xea, 0x78, 0x56, 0x34, 0x12, 0x34, 0x12][..],
            ),
            (
                ".code32\nljmpw $0x1234, $0x5678\n",
                &[0x66, 0xea, 0x78, 0x56, 0x34, 0x12][..],
            ),
            (
                ".code32\nljmpl $0x1234, $0x12345678\n",
                &[0xea, 0x78, 0x56, 0x34, 0x12, 0x34, 0x12][..],
            ),
            (
                ".code32\nlcall $0x1234, $0x12345678\n",
                &[0x9a, 0x78, 0x56, 0x34, 0x12, 0x34, 0x12][..],
            ),
            (
                ".code32\nlcallw $0x1234, $0x5678\n",
                &[0x66, 0x9a, 0x78, 0x56, 0x34, 0x12][..],
            ),
            // The offset fits the field signed or unsigned; the selector is
            // truncated to 16 bits.
            (
                ".code16\nljmpw $0xf000, $-1\n",
                &[0xea, 0xff, 0xff, 0x00, 0xf0][..],
            ),
            (
                ".code16\nljmpw $0x12345, $0x1234\n",
                &[0xea, 0x34, 0x12, 0x45, 0x23][..],
            ),
        ] {
            assert_eq!(assemble(src), bytes, "{src}");
        }
        // 64-bit mode has no direct far branch.
        for src in [
            "ljmp $1, $2\n",
            "ljmpl $1, $2\n",
            "lcall $1, $2\n",
            ".code64\nljmpw $1, $2\n",
        ] {
            assert!(assemble_err(src).contains("64-bit-mode"), "{src}");
        }
        // An offset wider than the field it would take has no encoding.
        assert!(
            assemble_err(".code16\nljmpw $0x1234, $0x12345\n").contains("does not fit"),
            "16-bit offset range"
        );
    }

    /// The indirect far branch's operand-size prefix follows the mode the
    /// same way: the AT&T suffix names the offset width, and 0x66 appears
    /// only where it differs from the mode default. The operands stay at the
    /// mode's default address size; the bespoke encoder does not yet model
    /// the other one. TODO 16-bit addressing and the 0x67 prefix in the
    /// bespoke encoder.
    #[test]
    fn indirect_far_branch_operand_size_assembles() {
        for (src, bytes) in [
            (".code32\nljmp *(%eax)\n", &[0xff, 0x28][..]),
            (".code32\nljmpw *(%eax)\n", &[0x66, 0xff, 0x28][..]),
            (".code32\nljmpl *(%eax)\n", &[0xff, 0x28][..]),
            (".code32\nlcall *(%eax)\n", &[0xff, 0x18][..]),
            (".code32\nlcallw *(%eax)\n", &[0x66, 0xff, 0x18][..]),
            ("ljmp *(%rax)\n", &[0xff, 0x28][..]),
            ("ljmpw *(%rax)\n", &[0x66, 0xff, 0x28][..]),
            ("ljmpl *(%rax)\n", &[0xff, 0x28][..]),
            ("lcall *(%rax)\n", &[0xff, 0x18][..]),
        ] {
            assert_eq!(assemble(src), bytes, "{src}");
        }
    }

    /// A near `jmp` / `call` through an absolute address: AT&T's `*` marks
    /// the operand as the memory holding the target, so a bare address after
    /// it is a displacement-only memory reference rather than the branch
    /// target itself. Long mode addresses it with a base-less SIB:
    /// `jmp *0x1234` is `ff 24 25 34 12 00 00`, `call *0x1234`
    /// `ff 14 25 34 12 00 00`, and `jmp *sym` the same with a signed 32-bit
    /// relocation in the displacement.
    #[test]
    fn near_indirect_branch_through_an_absolute_address_assembles() {
        for (src, bytes) in [
            ("jmp *0x1234\n", &[0xff, 0x24, 0x25, 0x34, 0x12, 0, 0][..]),
            ("call *0x1234\n", &[0xff, 0x14, 0x25, 0x34, 0x12, 0, 0][..]),
        ] {
            assert_eq!(assemble(src), bytes, "{src}");
        }
        // Without the marker the same name is the branch target itself.
        let (bytes, relocs) = assemble_relocs("jmp sym\n");
        assert_eq!(bytes, [0xe9, 0, 0, 0, 0]);
        assert_eq!(
            relocs,
            [(1, 4, false, alloc::string::String::from("sym"), -4)]
        );
        let (bytes, relocs) = assemble_relocs("jmp *sym\ncall *sym\n");
        assert_eq!(
            bytes,
            [0xff, 0x24, 0x25, 0, 0, 0, 0, 0xff, 0x14, 0x25, 0, 0, 0, 0]
        );
        assert_eq!(
            relocs,
            [
                (3, 4, true, alloc::string::String::from("sym"), 0),
                (10, 4, true, alloc::string::String::from("sym"), 0),
            ]
        );
    }

    /// A near indirect branch outside long mode: the reference carries no
    /// width of its own, so it takes the mode's default operand size, and the
    /// address size decides the r/m form and the `67` prefix. The same rule
    /// values a stack operand.
    #[test]
    fn a_near_indirect_branch_follows_the_mode_outside_long_mode() {
        #[rustfmt::skip]
        let cases: &[(&str, &[u8])] = &[
            (".code16\njmp *(%bx)\n",        &[0xff, 0x27]),
            (".code16\ncall *(%bx)\n",       &[0xff, 0x17]),
            (".code16\njmp *2(%bp,%si)\n",   &[0xff, 0x62, 0x02]),
            (".code16\npush (%bx)\n",        &[0xff, 0x37]),
            (".code16\njmp *0x1234\n",       &[0xff, 0x26, 0x34, 0x12]),
            (".code16\ncall *0x1234\n",      &[0xff, 0x16, 0x34, 0x12]),
            (".code32\njmp *(%bx)\n",        &[0x67, 0xff, 0x27]),
            (".code32\ncall *(%bx)\n",       &[0x67, 0xff, 0x17]),
            (".code32\npush (%eax)\n",       &[0xff, 0x30]),
            (".code32\njmp *0x1234\n",       &[0xff, 0x25, 0x34, 0x12, 0x00, 0x00]),
            (".code32\ncall *0x1234\n",      &[0xff, 0x15, 0x34, 0x12, 0x00, 0x00]),
            ("jmp *(%rax)\n",                &[0xff, 0x20]),
            ("push (%rax)\n",                &[0xff, 0x30]),
        ];
        for (src, want) in cases {
            assert_eq!(assemble(src), *want, "{src}");
        }
        // Long mode has no 16-bit addressing.
        assert!(assemble_err("jmp *(%bx)\n").contains("address size 2"));
    }

    /// A symbol in a direct far branch's offset relocates in that field,
    /// which the trailing selector keeps off the end of the encoding; a
    /// symbol in the selector relocates in its own 16-bit field.
    #[test]
    fn far_branch_symbol_immediate_assembles() {
        for (src, bytes, reloc) in [
            // ea <16 sym> 08 00
            (
                ".code16\nljmpw $8, $s\n",
                &[0xea, 0, 0, 0x08, 0][..],
                (1u32, 2u8, 0i64),
            ),
            // 66 ea <32 sym> 08 00
            (
                ".code16\nljmpl $8, $s\n",
                &[0x66, 0xea, 0, 0, 0, 0, 0x08, 0][..],
                (2, 4, 0),
            ),
            (
                ".code32\nljmpl $8, $s\n",
                &[0xea, 0, 0, 0, 0, 0x08, 0][..],
                (1, 4, 0),
            ),
            (
                ".code32\nljmpw $8, $s\n",
                &[0x66, 0xea, 0, 0, 0x08, 0][..],
                (2, 2, 0),
            ),
            (
                ".code32\nlcalll $8, $s\n",
                &[0x9a, 0, 0, 0, 0, 0x08, 0][..],
                (1, 4, 0),
            ),
            (
                ".code32\nljmpl $8, $s+4\n",
                &[0xea, 0, 0, 0, 0, 0x08, 0][..],
                (1, 4, 4),
            ),
            // A symbol selector takes the trailing 16-bit field instead.
            (
                ".code32\nljmpl $s, $0x1000\n",
                &[0xea, 0x00, 0x10, 0, 0, 0, 0][..],
                (5, 2, 0),
            ),
        ] {
            let (got, relocs) = assemble_relocs(src);
            assert_eq!(got, bytes, "{src}");
            let (off, width, addend) = reloc;
            assert_eq!(
                relocs,
                [(off, width, false, alloc::string::String::from("s"), addend)],
                "{src}"
            );
        }
    }

    /// A `$symbol` immediate relocates in whatever field the instruction's
    /// operand size gives it, not only `push`'s imm32. The field is
    /// sign-extended (`R_X86_64_32S`, `signed`) exactly when the form's
    /// immediate slot is the signed imm32 class.
    #[test]
    fn symbol_immediate_field_assembles() {
        for (src, bytes, reloc) in [
            // 48 c7 c0 <32S sym>
            (
                "movq $s, %rax\n",
                &[0x48, 0xc7, 0xc0, 0, 0, 0, 0][..],
                (3u32, 4u8, true, 0i64),
            ),
            // b8 <32 sym>: a 32-bit operand takes the zero-extended field.
            ("movl $s, %eax\n", &[0xb8, 0, 0, 0, 0][..], (1, 4, false, 0)),
            (
                "subq $s, %rsp\n",
                &[0x48, 0x81, 0xec, 0, 0, 0, 0][..],
                (3, 4, true, 0),
            ),
            (
                "addq $s+8, %rax\n",
                &[0x48, 0x05, 0, 0, 0, 0][..],
                (2, 4, true, 8),
            ),
            ("cmpl $s, %eax\n", &[0x3d, 0, 0, 0, 0][..], (1, 4, false, 0)),
            ("pushq $s\n", &[0x68, 0, 0, 0, 0][..], (1, 4, true, 0)),
            ("movb $s, %al\n", &[0xb0, 0][..], (1, 1, false, 0)),
            ("movw $s, %dx\n", &[0x66, 0xba, 0, 0][..], (2, 2, false, 0)),
            (
                "movabsq $s, %rcx\n",
                &[0x48, 0xb9, 0, 0, 0, 0, 0, 0, 0, 0][..],
                (2, 8, false, 0),
            ),
        ] {
            let (got, relocs) = assemble_relocs(src);
            assert_eq!(got, bytes, "{src}");
            let (off, width, signed, addend) = reloc;
            assert_eq!(
                relocs,
                [(off, width, signed, alloc::string::String::from("s"), addend)],
                "{src}"
            );
        }
    }

    /// The legacy high-byte registers are a distinct operand class: their
    /// ModRM field values 4..8 name `spl`/`bpl`/`sil`/`dil` under a REX
    /// prefix, so no encoding carrying one can reach them.
    #[test]
    fn high_byte_registers_assemble() {
        for (src, want) in [
            ("xchg %al, %ah\n", &[0x86u8, 0xc4][..]),
            ("xchg %ah, %al\n", &[0x86, 0xe0]),
            ("xchg %ah, %bh\n", &[0x86, 0xe7]),
            ("xchg %ah, %dl\n", &[0x86, 0xe2]),
            ("mov %ah, %bl\n", &[0x88, 0xe3]),
            ("mov %bl, %ah\n", &[0x88, 0xdc]),
            ("movb %ch, (%rax)\n", &[0x88, 0x28]),
            ("movb (%rax), %dh\n", &[0x8a, 0x30]),
            ("addb %bh, %ah\n", &[0x00, 0xfc]),
            ("cmpb $1, %ah\n", &[0x80, 0xfc, 0x01]),
            ("incb %ah\n", &[0xfe, 0xc4]),
            ("shrb $4, %ah\n", &[0xc0, 0xec, 0x04]),
            ("movzbl %ah, %ecx\n", &[0x0f, 0xb6, 0xcc]),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
        // A REX prefix and a high-byte register cannot appear together, so
        // no form of these encodes.
        for src in ["xchg %ah, %r8b\n", "mov %ah, %sil\n", "movzbq %ah, %rcx\n"] {
            let e = assemble_err(src);
            assert!(e.contains("rh4:1"), "{src}: {e}");
        }
    }

    /// Undefined-opcode and descriptor-table forms. A 64-bit `lsl` / `lar`
    /// destination takes the SDM's `REX.W + 0F 02 /r` / `REX.W + 0F 03 /r`
    /// row; the 32-bit form (`0f 03 c0`, `45 0f 03 ec`, `0f 03 03`, `0f 02 c0`
    /// for the four below) zero-extends to the same value. `ud2a` / `ud2b`
    /// spell `ud2` / `ud1`, and both `ud0` and `ud1` have an operandless form.
    #[test]
    fn undefined_opcode_and_descriptor_forms() {
        for (src, want) in [
            ("ud1 (%edx), %rdi\n", &[0x67u8, 0x48, 0x0f, 0xb9, 0x3a][..]),
            ("ud1 (%rdx), %rdi\n", &[0x48, 0x0f, 0xb9, 0x3a]),
            ("ud1 %eax, %ecx\n", &[0x0f, 0xb9, 0xc8]),
            ("ud1 %ax, %cx\n", &[0x66, 0x0f, 0xb9, 0xc8]),
            ("ud1\n", &[0x0f, 0xb9]),
            ("ud0\n", &[0x0f, 0xff]),
            ("ud0 %rax, %rcx\n", &[0x48, 0x0f, 0xff, 0xc8]),
            ("ud2\n", &[0x0f, 0x0b]),
            ("ud2a\n", &[0x0f, 0x0b]),
            ("ud2b\n", &[0x0f, 0xb9]),
            ("lsl %rax, %rax\n", &[0x48, 0x0f, 0x03, 0xc0]),
            ("lsl %ax, %ax\n", &[0x66, 0x0f, 0x03, 0xc0]),
            ("lsl %r12, %r13\n", &[0x4d, 0x0f, 0x03, 0xec]),
            ("lsl (%rbx), %rax\n", &[0x48, 0x0f, 0x03, 0x03]),
            ("lar %rax, %rax\n", &[0x48, 0x0f, 0x02, 0xc0]),
            ("verw %rax\n", &[0x0f, 0x00, 0xe8]),
            ("verw (%rax)\n", &[0x0f, 0x00, 0x28]),
            ("verw 8(%rbx)\n", &[0x0f, 0x00, 0x6b, 0x08]),
            ("verr (%rax)\n", &[0x0f, 0x00, 0x20]),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
    }

    /// The descriptor-table and machine-status ops against memory. The
    /// operand names a 16-bit field, so the memory forms carry no
    /// operand-size prefix whatever width the source wrote; a 32-bit register
    /// destination is the 16-bit encoding without the 0x66.
    #[test]
    fn descriptor_table_memory_forms_assemble() {
        for (src, want) in [
            ("sldt (%rax)\n", &[0x0fu8, 0x00, 0x00][..]),
            ("sldt (%r12)\n", &[0x41, 0x0f, 0x00, 0x04, 0x24]),
            ("sldt 8(%rbx)\n", &[0x0f, 0x00, 0x43, 0x08]),
            ("sldt %ax\n", &[0x66, 0x0f, 0x00, 0xc0]),
            ("sldt %eax\n", &[0x0f, 0x00, 0xc0]),
            ("str (%rax)\n", &[0x0f, 0x00, 0x08]),
            ("str %ax\n", &[0x66, 0x0f, 0x00, 0xc8]),
            ("lldt (%rax)\n", &[0x0f, 0x00, 0x10]),
            ("lldt (%r13)\n", &[0x41, 0x0f, 0x00, 0x55, 0x00]),
            ("lldt %ax\n", &[0x0f, 0x00, 0xd0]),
            ("ltr (%rax)\n", &[0x0f, 0x00, 0x18]),
            ("ltr %ax\n", &[0x0f, 0x00, 0xd8]),
            ("smsw (%rax)\n", &[0x0f, 0x01, 0x20]),
            ("smsw %ax\n", &[0x66, 0x0f, 0x01, 0xe0]),
            ("smsw %eax\n", &[0x0f, 0x01, 0xe0]),
            ("lmsw (%rax)\n", &[0x0f, 0x01, 0x30]),
            ("lmsw %ax\n", &[0x0f, 0x01, 0xf0]),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
    }

    /// Packed integer absolute value, VEX and legacy. VEX.L follows the
    /// destination; the source may be a register or memory.
    #[test]
    fn packed_absolute_value_assembles() {
        for (src, want) in [
            (
                "vpabsb %xmm13, %xmm13\n",
                &[0xc4u8, 0x42, 0x79, 0x1c, 0xed][..],
            ),
            ("vpabsb %ymm13, %ymm13\n", &[0xc4, 0x42, 0x7d, 0x1c, 0xed]),
            ("vpabsb %xmm0, %xmm15\n", &[0xc4, 0x62, 0x79, 0x1c, 0xf8]),
            ("vpabsw %xmm1, %xmm2\n", &[0xc4, 0xe2, 0x79, 0x1d, 0xd1]),
            ("vpabsd %xmm1, %xmm2\n", &[0xc4, 0xe2, 0x79, 0x1e, 0xd1]),
            ("vpabsd %ymm1, %ymm2\n", &[0xc4, 0xe2, 0x7d, 0x1e, 0xd1]),
            ("vpabsb (%rax), %xmm1\n", &[0xc4, 0xe2, 0x79, 0x1c, 0x08]),
            (
                "vpabsd (%r12), %ymm9\n",
                &[0xc4, 0x42, 0x7d, 0x1e, 0x0c, 0x24],
            ),
            (
                "pabsb %xmm13, %xmm13\n",
                &[0x66, 0x45, 0x0f, 0x38, 0x1c, 0xed],
            ),
            ("pabsw %xmm1, %xmm2\n", &[0x66, 0x0f, 0x38, 0x1d, 0xd1]),
            ("pabsd %xmm1, %xmm2\n", &[0x66, 0x0f, 0x38, 0x1e, 0xd1]),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
    }

    /// Packed shifts by a variable count. The count is `xmm/m128` at every
    /// destination width, so it takes ModRM.rm and VEX.L follows the
    /// destination and source; a ymm count has no encoding.
    #[test]
    fn variable_count_packed_shifts_assemble() {
        for (src, want) in [
            (
                "vpslld %xmm11, %xmm8, %xmm15\n",
                &[0xc4u8, 0x41, 0x39, 0xf2, 0xfb][..],
            ),
            ("vpsllw %xmm1, %xmm2, %xmm3\n", &[0xc5, 0xe9, 0xf1, 0xd9]),
            ("vpsllq %xmm1, %xmm2, %xmm3\n", &[0xc5, 0xe9, 0xf3, 0xd9]),
            ("vpsrlw %xmm1, %xmm2, %xmm3\n", &[0xc5, 0xe9, 0xd1, 0xd9]),
            ("vpsrld %xmm1, %xmm2, %xmm3\n", &[0xc5, 0xe9, 0xd2, 0xd9]),
            ("vpsrlq %xmm1, %xmm2, %xmm3\n", &[0xc5, 0xe9, 0xd3, 0xd9]),
            ("vpsraw %xmm1, %xmm2, %xmm3\n", &[0xc5, 0xe9, 0xe1, 0xd9]),
            ("vpsrad %xmm1, %xmm2, %xmm3\n", &[0xc5, 0xe9, 0xe2, 0xd9]),
            ("vpslld %xmm1, %ymm2, %ymm3\n", &[0xc5, 0xed, 0xf2, 0xd9]),
            ("vpsrld (%rax), %xmm2, %xmm3\n", &[0xc5, 0xe9, 0xd2, 0x18]),
            ("vpsrld (%rax), %ymm2, %ymm3\n", &[0xc5, 0xed, 0xd2, 0x18]),
            ("psrld %xmm1, %xmm2\n", &[0x66, 0x0f, 0xd2, 0xd1]),
            ("psllw %xmm1, %xmm9\n", &[0x66, 0x44, 0x0f, 0xf1, 0xc9]),
            ("psrlq %xmm9, %xmm10\n", &[0x66, 0x45, 0x0f, 0xd3, 0xd1]),
            ("psrld (%rax), %xmm2\n", &[0x66, 0x0f, 0xd2, 0x10]),
            // The immediate forms keep the destination in VEX.vvvv.
            ("vpslld $5, %xmm2, %xmm3\n", &[0xc5, 0xe1, 0x72, 0xf2, 0x05]),
            ("pslld $5, %xmm2\n", &[0x66, 0x0f, 0x72, 0xf2, 0x05]),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
        // A ymm count is not encodable, and the shifts without a
        // variable-count member keep requiring an immediate.
        for (src, want) in [
            ("vpslld %ymm1, %ymm2, %ymm3\n", "`vpslld` takes ("),
            ("vpslldq %xmm1, %xmm2, %xmm3\n", "`vpslldq` takes (imm8, "),
            ("pslldq %xmm1, %xmm2\n", "`pslldq` takes (imm8, xmm)"),
        ] {
            let e = assemble_err(src);
            assert!(e.contains(want), "{src}: {e}");
        }
    }

    /// `vmovd` / `vmovq` between an xmm lane and a general register or
    /// memory. VEX.W selects the width of a general-register transfer; the
    /// xmm and memory forms are W-ignored and take the two-byte VEX.
    #[test]
    fn vex_lane_moves_assemble() {
        for (src, want) in [
            ("vmovd %edi, %xmm0\n", &[0xc5u8, 0xf9, 0x6e, 0xc7][..]),
            ("vmovd %xmm0, %edi\n", &[0xc5, 0xf9, 0x7e, 0xc7]),
            ("vmovd (%rax), %xmm3\n", &[0xc5, 0xf9, 0x6e, 0x18]),
            ("vmovd %xmm5, (%rcx)\n", &[0xc5, 0xf9, 0x7e, 0x29]),
            ("vmovd %xmm11, %r9d\n", &[0xc4, 0x41, 0x79, 0x7e, 0xd9]),
            ("vmovd %r10d, %xmm12\n", &[0xc4, 0x41, 0x79, 0x6e, 0xe2]),
            ("vmovq %rdi, %xmm0\n", &[0xc4, 0xe1, 0xf9, 0x6e, 0xc7]),
            ("vmovq %xmm0, %rdi\n", &[0xc4, 0xe1, 0xf9, 0x7e, 0xc7]),
            ("vmovq %xmm0, %xmm1\n", &[0xc5, 0xfa, 0x7e, 0xc8]),
            ("vmovq (%rax), %xmm0\n", &[0xc5, 0xfa, 0x7e, 0x00]),
            ("vmovq %xmm0, (%rax)\n", &[0xc5, 0xf9, 0xd6, 0x00]),
            ("vmovq %r9, %xmm10\n", &[0xc4, 0x41, 0xf9, 0x6e, 0xd1]),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
    }

    /// A character constant is an expression leaf wherever a number is, with
    /// the C escapes plus the assembler's octal and hex forms.
    #[test]
    fn character_constants_assemble() {
        for (src, want) in [
            ("addb $('a' - '0' - 10), %al\n", &[0x04u8, 0x27][..]),
            ("movl $'A', %eax\n", &[0xb8, 0x41, 0x00, 0x00, 0x00]),
            ("movb $'\\n', %al\n", &[0xb0, 0x0a]),
            ("movb $'\\'', %al\n", &[0xb0, 0x27]),
            ("movb $'\\\\', %al\n", &[0xb0, 0x5c]),
            ("movb $'\\x41', %al\n", &[0xb0, 0x41]),
            ("movb $'\\101', %al\n", &[0xb0, 0x41]),
            (".byte 'x'\n", &[0x78]),
            (".byte 'a', 'b'\n", &[0x61, 0x62]),
            (".long 'a' + 1\n", &[0x62, 0x00, 0x00, 0x00]),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
    }

    /// The encoding mode is assembler state over the linear input, not a
    /// property of a section: a `.code64` written in one section is still in
    /// effect when the stream returns to an earlier one: the `lea` below
    /// encodes 64-bit (`48 8d 3d`), not 32-bit.
    #[test]
    fn code_mode_carries_across_section_switches() {
        let (bytes, relocs) = assemble_relocs(
            ".code32\n.text\nnop\n.section \".head.text\",\"ax\"\n.code32\nnop\n\
             .code64\nnop\n.text\nleaq _bss(%rip), %rdi\n",
        );
        assert_eq!(
            bytes,
            [0x90, 0x48, 0x8d, 0x3d, 0, 0, 0, 0, 0x90, 0x90],
            "{bytes:x?}"
        );
        assert_eq!(
            relocs,
            [(4, 4, false, alloc::string::String::from("_bss"), -4)]
        );
    }

    /// Which same-section references keep a relocation, measured against GNU
    /// as 2.46.1. A local name resolves in place; a global or weak one keeps
    /// the relocation so the link binds the definition that wins. The relaxed
    /// jump is the one exception: `jmp` / `jcc` to a same-section target
    /// resolves unless the symbol is weak.
    #[test]
    fn same_section_binding_decides_the_relocation() {
        let defs = ".text\n.Lloc:\nret\n.globl glob\nglob:\nret\n.weak wk\nwk:\nret\n";
        let relocs_of = |body: &str| assemble_relocs(&alloc::format!("{defs}{body}")).1;
        let names = |body: &str| -> alloc::vec::Vec<alloc::string::String> {
            relocs_of(body).into_iter().map(|r| r.3).collect()
        };
        // A local target resolves in place, whatever the form.
        assert!(names("call .Lloc\n").is_empty());
        assert!(names("jmp .Lloc\n").is_empty());
        assert!(names("lea .Lloc(%rip), %rax\n").is_empty());
        // A call or an address-of naming a global or weak symbol relocates.
        assert_eq!(names("call glob\n"), ["glob"]);
        assert_eq!(names("call wk\n"), ["wk"]);
        assert_eq!(names("lea glob(%rip), %rax\n"), ["glob"]);
        // A relaxed jump binds a same-section global in place: the branch
        // relaxes and no relocation survives. A weak target keeps both the
        // long form and its relocation.
        assert!(names("jmp glob\n").is_empty());
        assert!(names("je glob\n").is_empty());
        assert_eq!(names("jmp wk\n"), ["wk"]);
        assert_eq!(names("je wk\n"), ["wk"]);
        // A difference of two symbols folds whatever the binding:
        // `.long glob - .` deposits a constant.
        assert!(names(".long glob - .\n").is_empty());
        assert!(names(".long wk - .\n").is_empty());
    }

    /// `. = expr` moves the location counter, as `.org` does, so a table of
    /// fixed-stride entries can place each entry by it.
    #[test]
    fn location_counter_assignment_places_like_org() {
        assert_eq!(
            assemble("base:\n.byte 1\n. = base + 4\n.byte 2\n"),
            [1, 0, 0, 0, 2]
        );
        assert_eq!(
            assemble("base:\n.byte 1\n.set ., base + 4\n.byte 2\n"),
            [1, 0, 0, 0, 2]
        );
        // Moving backwards is rejected.
        assert!(
            assemble_err("base:\n.byte 1, 2, 3\n. = base + 1\n").contains("backwards"),
            "a backward move must be diagnosed"
        );
    }

    /// The count- and rcx-conditional branches take a rel8 field only. A
    /// same-section target resolves to the byte displacement with no
    /// relocation.
    #[test]
    fn short_branches_assemble() {
        assert_eq!(
            assemble("1:\nnop\nloop 1b\n"),
            [0x90, 0xe2, 0xfd],
            "loop backward"
        );
        assert_eq!(assemble(".Lx:\nnop\nloop .Lx\n"), [0x90, 0xe2, 0xfd]);
        assert_eq!(assemble(".Lx:\nnop\njrcxz .Lx\n"), [0x90, 0xe3, 0xfd]);
        assert_eq!(assemble(".Lx:\nnop\nloope .Lx\n"), [0x90, 0xe1, 0xfd]);
        assert_eq!(assemble(".Lx:\nnop\nloopne .Lx\n"), [0x90, 0xe0, 0xfd]);
        assert_eq!(assemble(".Lx:\nnop\nloopz .Lx\n"), [0x90, 0xe1, 0xfd]);
        assert_eq!(assemble(".Lx:\nnop\nloopnz .Lx\n"), [0x90, 0xe0, 0xfd]);
    }

    /// The counter an `E3` branch name spells is the address size, so the
    /// name off the mode's default takes the `67` prefix and a width the
    /// mode cannot address is rejected.
    #[test]
    fn e3_branch_takes_the_address_size_of_its_counter() {
        assert_eq!(assemble("x: jecxz x\n"), [0x67, 0xe3, 0xfd]);
        assert_eq!(assemble(".code32\nx: jecxz x\n"), [0xe3, 0xfe]);
        assert_eq!(assemble(".code32\nx: jcxz x\n"), [0x67, 0xe3, 0xfd]);
        assert_eq!(assemble(".code16\nx: jcxz x\n"), [0xe3, 0xfe]);
        assert_eq!(assemble(".code16\nx: jecxz x\n"), [0x67, 0xe3, 0xfd]);
        assert!(assemble_err("x: jcxz x\n").contains("64-bit mode"));
        assert!(assemble_err(".code32\nx: jrcxz x\n").contains("32-bit mode"));
        assert!(assemble_err(".code16\nx: jrcxz x\n").contains("16-bit mode"));
        // No wider form exists: a target out of rel8 range is an error, not
        // a relaxation.
        assert!(
            assemble_err("x: .skip 200, 0x90\njecxz x\n").contains("out of range"),
            "an out-of-range rel8 target must be diagnosed"
        );
    }

    /// A `.code16` stub's symbol immediate takes the 16-bit field, and the
    /// constant term folds into the relocation addend.
    #[test]
    fn symbol_immediate_in_code16_assembles() {
        let (bytes, relocs) = assemble_relocs(".code16\nmovw $_end+3, %cx\n");
        assert_eq!(bytes, [0xb9, 0, 0]);
        assert_eq!(
            relocs,
            [(1, 2, false, alloc::string::String::from("_end"), 3)]
        );
    }

    /// A `.set` / `=` assignment to a register is a register equate:
    /// every later use of the name assembles as that register. `$name` splits
    /// at the AT&T immediate sigil, so a constant equate resolves there too.
    #[test]
    fn register_and_constant_equates_resolve_in_operands() {
        assert_eq!(
            assemble(".set IN_KEY, %rdx\nmovdqu (IN_KEY), %xmm0\n"),
            [0xf3, 0x0f, 0x6f, 0x02]
        );
        assert_eq!(
            assemble("CRC = %edi\nmovd CRC, %xmm0\n"),
            [0x66, 0x0f, 0x6e, 0xc7]
        );
        // An equate whose value is another equate takes its register.
        assert_eq!(
            assemble("A = %rdx\nB = A\nmov (%r9), B\n"),
            [0x49, 0x8b, 0x11]
        );
        // `_A`/`_B`/`K` fold to 32; `$K` is the sigil plus the name.
        assert_eq!(
            assemble("_A = 8\n_B = _A + 8\nK = _B + 16\nsubq $K, %rsp\n"),
            [0x48, 0x83, 0xec, 0x20]
        );
    }

    /// The SSSE3 / SSE4.1 / AES / SHA / carry-less families sit on the 0F38 and
    /// 0F3A maps, whose escape byte and operand direction the two-operand and
    /// immediate SSE shapes now carry. The extract forms write their r/m
    /// operand, so their vector operand is the ModRM.reg one.
    #[test]
    fn sse_map38_and_map3a_forms_assemble() {
        for (src, want) in [
            ("pshufb %xmm7, %xmm2\n", &[0x66, 0x0f, 0x38, 0x00, 0xd7][..]),
            (
                "pshufb 16(%rdi), %xmm10\n",
                &[0x66, 0x44, 0x0f, 0x38, 0x00, 0x57, 0x10][..],
            ),
            ("punpcklqdq %xmm2, %xmm1\n", &[0x66, 0x0f, 0x6c, 0xca][..]),
            ("punpckhqdq %xmm2, %xmm1\n", &[0x66, 0x0f, 0x6d, 0xca][..]),
            (
                "pclmulqdq $0x00, %xmm1, %xmm0\n",
                &[0x66, 0x0f, 0x3a, 0x44, 0xc1, 0x00][..],
            ),
            (
                "pclmulqdq $0x11, %xmm9, %xmm10\n",
                &[0x66, 0x45, 0x0f, 0x3a, 0x44, 0xd1, 0x11][..],
            ),
            (
                "palignr $8, %xmm1, %xmm2\n",
                &[0x66, 0x0f, 0x3a, 0x0f, 0xd1, 0x08][..],
            ),
            (
                "pinsrd $3, 16(%rdi), %xmm1\n",
                &[0x66, 0x0f, 0x3a, 0x22, 0x4f, 0x10, 0x03][..],
            ),
            (
                "pinsrq $1, %rax, %xmm5\n",
                &[0x66, 0x48, 0x0f, 0x3a, 0x22, 0xe8, 0x01][..],
            ),
            // The extract's destination is the r/m: `%eax` sits there, `%xmm1`
            // in ModRM.reg.
            (
                "pextrd $3, %xmm1, %eax\n",
                &[0x66, 0x0f, 0x3a, 0x16, 0xc8, 0x03][..],
            ),
            (
                "pextrd $2, %xmm9, 8(%rsi)\n",
                &[0x66, 0x44, 0x0f, 0x3a, 0x16, 0x4e, 0x08, 0x02][..],
            ),
            (
                "pmovzxdq %xmm1, %xmm2\n",
                &[0x66, 0x0f, 0x38, 0x35, 0xd1][..],
            ),
            ("aesenc %xmm1, %xmm0\n", &[0x66, 0x0f, 0x38, 0xdc, 0xc1][..]),
            (
                "aesenclast %xmm9, %xmm10\n",
                &[0x66, 0x45, 0x0f, 0x38, 0xdd, 0xd1][..],
            ),
            // The SHA extensions take no mandatory prefix.
            ("sha1nexte %xmm1, %xmm0\n", &[0x0f, 0x38, 0xc8, 0xc1][..]),
            ("sha256rnds2 %xmm1, %xmm0\n", &[0x0f, 0x38, 0xcb, 0xc1][..]),
            (
                "sha1rnds4 $3, %xmm1, %xmm0\n",
                &[0x0f, 0x3a, 0xcc, 0xc1, 0x03][..],
            ),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
    }

    /// The AVX counterparts: the 0F38 three-operand set, the packed shifts
    /// (destination in VEX.vvvv), the 0F3A lane ops, the lane extracts (whose
    /// `L` follows the wide ModRM.reg source), and the operandless upper-lane
    /// clears.
    #[test]
    fn vex_map38_shift_and_lane_forms_assemble() {
        for (src, want) in [
            (
                "vpshufb %xmm13, %xmm4, %xmm4\n",
                &[0xc4, 0xc2, 0x59, 0x00, 0xe5][..],
            ),
            (
                "vpshufb %ymm13, %ymm0, %ymm0\n",
                &[0xc4, 0xc2, 0x7d, 0x00, 0xc5][..],
            ),
            (
                "vpslld $2, %xmm1, %xmm2\n",
                &[0xc5, 0xe9, 0x72, 0xf1, 0x02][..],
            ),
            (
                "vpsrld $30, %ymm1, %ymm2\n",
                &[0xc5, 0xed, 0x72, 0xd1, 0x1e][..],
            ),
            (
                "vpslldq $8, %xmm0, %xmm1\n",
                &[0xc5, 0xf1, 0x73, 0xf8, 0x08][..],
            ),
            (
                "vpsrldq $4, %xmm11, %xmm12\n",
                &[0xc4, 0xc1, 0x19, 0x73, 0xdb, 0x04][..],
            ),
            (
                "vpclmulqdq $0x01, %xmm0, %xmm1, %xmm14\n",
                &[0xc4, 0x63, 0x71, 0x44, 0xf0, 0x01][..],
            ),
            (
                "vperm2i128 $0x20, %ymm2, %ymm1, %ymm0\n",
                &[0xc4, 0xe3, 0x75, 0x46, 0xc2, 0x20][..],
            ),
            (
                "vinserti128 $1, %xmm2, %ymm1, %ymm0\n",
                &[0xc4, 0xe3, 0x75, 0x38, 0xc2, 0x01][..],
            ),
            (
                "vextracti128 $1, %ymm0, %xmm1\n",
                &[0xc4, 0xe3, 0x7d, 0x39, 0xc1, 0x01][..],
            ),
            (
                "vextracti128 $1, %ymm10, 16(%rdi)\n",
                &[0xc4, 0x63, 0x7d, 0x39, 0x57, 0x10, 0x01][..],
            ),
            ("vzeroupper\n", &[0xc5, 0xf8, 0x77][..]),
            ("vzeroall\n", &[0xc5, 0xfc, 0x77][..]),
            (
                "vaesenc %xmm1, %xmm2, %xmm3\n",
                &[0xc4, 0xe2, 0x69, 0xdc, 0xd9][..],
            ),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
    }

    /// A label outside a branch is an operand like any other: `Nf(%%rip)` is
    /// the label's address, `$Nf` its address as an immediate, and a bare `Nf`
    /// the absolute address the boot stubs patch through. The whole stream's
    /// bytes and relocations are checked.
    #[test]
    fn label_operands_assemble() {
        let (bytes, relocs) = assemble_relocs(concat!(
            ".code16\n",
            "cmpb %al, 3f\n",
            "movb %al, 3f\n",
            "addw %bx, 3f\n",
            "3:\n",
            "int $0x10\n",
            ".code32\n",
            "addl %ebx, 2f\n",
            "2:\n",
            ".code64\n",
            "leaq 1f(%rip), %rbp\n",
            "movl 1f(%rip), %eax\n",
            "pushq $1f\n",
            "1:\n",
        ));
        #[rustfmt::skip]
        let want: &[u8] = &[
            0x38, 0x06, 0, 0,                   // cmpb %al, 3f
            0xa2, 0, 0,                         // movb %al, 3f (the moffs form)
            0x01, 0x1e, 0, 0,                   // addw %bx, 3f
            0xcd, 0x10,                         // 3: int $0x10
            0x01, 0x1d, 0, 0, 0, 0,             // addl %ebx, 2f
            // The two RIP-relative references reach a label of this section,
            // so the distance is resolved in place and no relocation is left.
            0x48, 0x8d, 0x2d, 11, 0, 0, 0,      // leaq 1f(%rip), %rbp
            0x8b, 0x05, 5, 0, 0, 0,             // movl 1f(%rip), %eax
            0x68, 0, 0, 0, 0,                   // pushq $1f
        ];
        assert_eq!(bytes, want);
        // A numeric label's relocations name the per-instance symbol the
        // materializer gives its definition.
        let at = |name: &str| alloc::string::String::from(name);
        assert_eq!(
            relocs,
            [
                // The `.code16` address fields are 16 bits wide.
                (2, 2, false, at(".Lc5_asmsec_0_3"), 0),
                (5, 2, false, at(".Lc5_asmsec_0_3"), 0),
                (9, 2, false, at(".Lc5_asmsec_0_3"), 0),
                // A 32-bit address size takes the zero-extended flavor.
                (15, 4, false, at(".Lc5_asmsec_0_2"), 0),
                (33, 4, true, at(".Lc5_asmsec_0_1"), 0),
            ]
        );
    }

    /// AT&T spells an absolute memory reference without the `$` an immediate
    /// carries, so a bare symbol is an address. Its disp32 is sign-extended
    /// into a 64-bit address (`R_X86_64_32S`) and is the whole address under a
    /// narrower address size.
    #[test]
    fn absolute_symbol_memory_operands_assemble() {
        for (src, bytes, reloc) in [
            (
                "lock btsl $0, tr_lock\n",
                &[0xf0, 0x0f, 0xba, 0x2c, 0x25, 0, 0, 0, 0, 0][..],
                (5u32, 4u8, true, "tr_lock", 0i64),
            ),
            (
                "movl sym, %eax\n",
                &[0x8b, 0x04, 0x25, 0, 0, 0, 0][..],
                (3, 4, true, "sym", 0),
            ),
            // The immediate trails the displacement field.
            (
                "testb $0x80, loadflags\n",
                &[0xf6, 0x04, 0x25, 0, 0, 0, 0, 0x80][..],
                (3, 4, true, "loadflags", 0),
            ),
            (
                ".code16\nlgdtl %cs:wakeup_gdt\n",
                &[0x2e, 0x66, 0x0f, 0x01, 0x16, 0, 0][..],
                (5, 2, false, "wakeup_gdt", 0),
            ),
            (
                ".code16\nmovw sym, %dx\n",
                &[0x8b, 0x16, 0, 0][..],
                (2, 2, false, "sym", 0),
            ),
        ] {
            let (got, relocs) = assemble_relocs(src);
            assert_eq!(got, bytes, "{src}");
            let (off, width, signed, name, addend) = reloc;
            assert_eq!(
                relocs,
                [(
                    off,
                    width,
                    signed,
                    alloc::string::String::from(name),
                    addend
                )],
                "{src}"
            );
        }
    }

    /// Long mode's `mov` between the accumulator and an absolute address takes
    /// the `A0`..`A3` moffs forms with a 64-bit address: always for `movabs`,
    /// and for a plain `mov` whose address a sign-extended disp32 cannot hold,
    /// as GNU as selects. A symbolic `movabs` address takes a 64-bit absolute
    /// relocation. Outside long mode an address up to 32 bits is the field.
    #[test]
    fn accumulator_moffs_forms_assemble() {
        #[rustfmt::skip]
        let cases: &[(&str, &[u8])] = &[
            ("movabs 0x1234, %al\n", &[0xa0, 0x34, 0x12, 0, 0, 0, 0, 0, 0]),
            ("movabsw 0x1234, %ax\n", &[0x66, 0xa1, 0x34, 0x12, 0, 0, 0, 0, 0, 0]),
            ("movabsq %rax, 0x1234\n", &[0x48, 0xa3, 0x34, 0x12, 0, 0, 0, 0, 0, 0]),
            ("movabsb %al, 0x1234\n", &[0xa2, 0x34, 0x12, 0, 0, 0, 0, 0, 0]),
            ("mov 0x123456789, %eax\n", &[0xa1, 0x89, 0x67, 0x45, 0x23, 0x01, 0, 0, 0]),
            ("mov 0x80000000, %eax\n", &[0xa1, 0, 0, 0, 0x80, 0, 0, 0, 0]),
            // An address a disp32 holds keeps the ModRM form.
            ("mov 0x1234, %eax\n", &[0x8b, 0x04, 0x25, 0x34, 0x12, 0, 0]),
            (".code32\nmov 0xfee00000, %eax\n", &[0xa1, 0, 0, 0xe0, 0xfe]),
            (".code32\nmovl %ebx, 0xfee000f0\n", &[0x89, 0x1d, 0xf0, 0, 0xe0, 0xfe]),
        ];
        for &(src, bytes) in cases {
            assert_eq!(assemble(src), bytes, "{src}");
        }
        assert_eq!(
            assemble_relocs("movabs sym+8, %eax\n"),
            (
                alloc::vec![0xa1, 0, 0, 0, 0, 0, 0, 0, 0],
                alloc::vec![(1, 8, false, alloc::string::String::from("sym"), 8)]
            )
        );
    }

    /// EVEX embedded rounding puts the mode in EVEX.L'L with EVEX.b set, and
    /// `{sae}` sets EVEX.b with L'L clear; a VSIB address takes a vector index,
    /// whose fifth bit EVEX.V' carries, and a gather or scatter's disp8 scales
    /// by its element. The bytes are GNU as 2.47's.
    #[test]
    fn rounding_controls_and_vsib_addresses_assemble() {
        #[rustfmt::skip]
        let cases: &[(&str, &[u8])] = &[
            ("vfmadd213pd {rn-sae}, %zmm1, %zmm2, %zmm3", &[0x62, 0xf2, 0xed, 0x18, 0xa8, 0xd9]),
            ("vfmadd213pd {rz-sae}, %zmm1, %zmm2, %zmm3", &[0x62, 0xf2, 0xed, 0x78, 0xa8, 0xd9]),
            ("vaddsd {ru-sae}, %xmm1, %xmm2, %xmm3", &[0x62, 0xf1, 0xef, 0x58, 0x58, 0xd9]),
            ("vaddpd {rd-sae}, %zmm1, %zmm2, %zmm3{%k1}", &[0x62, 0xf1, 0xed, 0x39, 0x58, 0xd9]),
            ("vcmppd $0, {sae}, %zmm1, %zmm2, %k1", &[0x62, 0xf1, 0xed, 0x18, 0xc2, 0xc9, 0x00]),
            ("vmaxps {sae}, %zmm1, %zmm2, %zmm3{%k2}{z}", &[0x62, 0xf1, 0x6c, 0x9a, 0x5f, 0xd9]),
            ("vcvtsi2sd %rax, {rd-sae}, %xmm1, %xmm2", &[0x62, 0xf1, 0xf7, 0x38, 0x2a, 0xd0]),
            ("vcvttsd2si {sae}, %xmm1, %eax", &[0x62, 0xf1, 0x7f, 0x18, 0x2c, 0xc1]),
            ("vgatherdps %ymm1, (%rax,%ymm2,4), %ymm3", &[0xc4, 0xe2, 0x75, 0x92, 0x1c, 0x90]),
            ("vgatherdpd %ymm1, (%rax,%xmm2,8), %ymm3", &[0xc4, 0xe2, 0xf5, 0x92, 0x1c, 0xd0]),
            ("vgatherdps 8(%rax,%zmm2,4), %zmm3{%k1}", &[0x62, 0xf2, 0x7d, 0x49, 0x92, 0x5c, 0x90, 0x02]),
            ("vpgatherqq 0x100(%r8,%zmm18,8), %zmm25{%k3}", &[0x62, 0x42, 0xfd, 0x43, 0x91, 0x4c, 0xd0, 0x20]),
            ("vscatterdps %zmm1, (%rax,%zmm2,4){%k1}", &[0x62, 0xf2, 0x7d, 0x49, 0xa2, 0x0c, 0x90]),
            ("vpscatterqd %ymm17, -64(%rsp,%zmm9,2){%k7}", &[0x62, 0xa2, 0x7d, 0x4f, 0xa1, 0x4c, 0x4c, 0xf0]),
            ("vpgatherdd (%rax,%xmm2), %xmm3{%k1}", &[0x62, 0xf2, 0x7d, 0x09, 0x90, 0x1c, 0x10]),
            (".intel_syntax noprefix\nvaddpd zmm3, zmm2, zmm1, {rn-sae}", &[0x62, 0xf1, 0xed, 0x18, 0x58, 0xd9]),
        ];
        for &(src, bytes) in cases {
            assert_eq!(assemble(&alloc::format!("{src}\n")), bytes, "{src}");
        }
    }

    /// The Intel names of the far transfers and the string operations, with
    /// the bytes GNU as gives them. `far ptr`, `fword ptr`, and `tbyte ptr`
    /// make a branch far; `movsd` is the vector move only with a vector
    /// register.
    #[test]
    fn intel_far_transfers_and_double_word_strings_assemble() {
        #[rustfmt::skip]
        let cases: &[(&str, &[u8])] = &[
            ("retf", &[0xcb]),
            ("retfq", &[0x48, 0xcb]),
            ("retfd", &[0xcb]),
            ("retfw", &[0x66, 0xcb]),
            ("retf 8", &[0xca, 0x08, 0x00]),
            ("retfq 8", &[0x48, 0xca, 0x08, 0x00]),
            ("retn", &[0xc3]),
            ("retn 8", &[0xc2, 0x08, 0x00]),
            ("jmp fword ptr [rax]", &[0xff, 0x28]),
            ("jmp far ptr [rax]", &[0xff, 0x28]),
            ("jmp tbyte ptr [rax]", &[0x48, 0xff, 0x28]),
            ("call fword ptr [r8 + 8]", &[0x41, 0xff, 0x58, 0x08]),
            ("jmp qword ptr [rax]", &[0xff, 0x20]),
            ("call qword ptr [rax]", &[0xff, 0x10]),
            ("movsd", &[0xa5]),
            ("rep movsd", &[0xf3, 0xa5]),
            ("cmpsd", &[0xa7]),
            ("repe cmpsd", &[0xf3, 0xa7]),
            ("rep stosd", &[0xf3, 0xab]),
            ("lodsd", &[0xad]),
            ("repne scasd", &[0xf2, 0xaf]),
            ("insd", &[0x6d]),
            ("outsd", &[0x6f]),
            ("movsd xmm0, qword ptr [rax]", &[0xf2, 0x0f, 0x10, 0x00]),
            ("cmpsd xmm0, xmm1, 2", &[0xf2, 0x0f, 0xc2, 0xc1, 0x02]),
            ("data16 lgdt [rax]", &[0x66, 0x0f, 0x01, 0x10]),
        ];
        for &(src, bytes) in cases {
            let text = alloc::format!(".intel_syntax noprefix\n{src}\n");
            assert_eq!(assemble(&text), bytes, "{src}");
        }
    }

    /// `{vex}` asks for the VEX form of a name that means the EVEX one
    /// without it, in both syntaxes. The bytes are clang's.
    #[test]
    fn a_pseudo_prefix_selects_the_vex_form() {
        #[rustfmt::skip]
        let cases: &[(&str, &[u8])] = &[
            ("{vex} vpdpbusd %ymm2, %ymm1, %ymm0", &[0xc4, 0xe2, 0x75, 0x50, 0xc2]),
            (".intel_syntax noprefix\n{vex} vpdpbusd ymm0, ymm1, ymm2", &[0xc4, 0xe2, 0x75, 0x50, 0xc2]),
            (".intel_syntax noprefix\nvpdpbusd ymm0, ymm1, ymm2", &[0x62, 0xf2, 0x75, 0x28, 0x50, 0xc2]),
            (".intel_syntax noprefix\n{vex} vpmadd52luq xmm3, xmm4, xmm5", &[0xc4, 0xe2, 0xd9, 0xb4, 0xdd]),
            (".intel_syntax noprefix\n{vex} vcvtneps2bf16 xmm1, ymm2", &[0xc4, 0xe2, 0x7e, 0x72, 0xca]),
        ];
        for &(src, bytes) in cases {
            assert_eq!(assemble(&alloc::format!("{src}\n")), bytes, "{src}");
        }
    }

    /// GNU as refuses these: a rounding control on a form without it, on a
    /// packed form under 512 bits, or with a memory operand; a gather with no
    /// mask or a zeroing one; a vector index outside a gather or scatter.
    #[test]
    fn misplaced_rounding_controls_and_vsib_addresses_are_refused() {
        use crate::badc_codegen::asm::AsmComments;
        use crate::badc_codegen::asm::{
            AsmSectionSink, materialize_file_asm, prepare_file_asm_text,
        };
        for src in [
            "vaddpd {sae}, %zmm1, %zmm2, %zmm3\n",
            "vaddpd {rn-sae}, %ymm1, %ymm2, %ymm3\n",
            "vaddpd {rn-sae}, (%rax), %zmm2, %zmm3\n",
            "vcmppd $0, {rn-sae}, %zmm1, %zmm2, %k1\n",
            "vgatherdps 8(%rax,%zmm2,4), %zmm3\n",
            "vgatherdps (%rax,%zmm2,4), %zmm3{%k1}{z}\n",
            "vmovaps (%rax,%ymm2,4), %ymm3\n",
        ] {
            let text = prepare_file_asm_text(src, AsmComments::X86)
                .checked()
                .expect("prepares");
            let r = materialize_file_asm(
                &[text],
                crate::badc_codegen::asm::GNU_X64,
                AsmComments::X86,
                &|blocks| {
                    super::encode_x86_file_asm_section_code(
                        blocks,
                        crate::badc_codegen::ElfClass::Elf64,
                    )
                    .map(drop)
                },
                &mut AsmSectionSink::default(),
            );
            assert!(r.is_err(), "{src}");
        }
    }

    /// A 64-bit address has no ModRM form, and outside long mode an address
    /// is at most 32 bits.
    #[test]
    fn wide_absolute_addresses_are_refused_outside_the_moffs_forms() {
        use crate::badc_codegen::asm::AsmComments;
        use crate::badc_codegen::asm::{
            AsmSectionSink, materialize_file_asm, prepare_file_asm_text,
        };
        for (src, want) in [
            (
                "movabs 0x1234, %ebx\n",
                "only of `mov` and `movabs` with the accumulator",
            ),
            (
                "mov 0x123456789, %ebx\n",
                "only of `mov` and `movabs` with the accumulator",
            ),
            (".code32\nmov 0x123456789, %eax\n", "is wider than 32 bits"),
        ] {
            let text = prepare_file_asm_text(src, AsmComments::X86)
                .checked()
                .expect("prepares");
            let err = materialize_file_asm(
                &[text],
                crate::badc_codegen::asm::GNU_X64,
                AsmComments::X86,
                &|blocks| {
                    super::encode_x86_file_asm_section_code(
                        blocks,
                        crate::badc_codegen::ElfClass::Elf64,
                    )
                    .map(drop)
                },
                &mut AsmSectionSink::default(),
            )
            .expect_err(src);
            assert!(alloc::format!("{err:?}").contains(want), "{src}: {err:?}");
        }
    }

    /// An operand's displacement or immediate is an expression over symbols,
    /// not only a symbol name: a difference of two labels of the section folds
    /// into the field, what keeps a symbol relocates against it with the rest
    /// as the addend, and the addend is not confined to the field's width. The
    /// displacement and the immediate relocate independently, so one
    /// instruction may carry both.
    #[test]
    fn operand_symbol_expressions_assemble() {
        let at = |name: &str| alloc::string::String::from(name);
        // A symbol less a constant wider than the field: the addend rides the
        // relocation, so it is not truncated to the imm32 it lands in.
        assert_eq!(
            assemble_relocs("addq $(init_top_pgt - 0xffffffff80000000), %rax\n"),
            (
                alloc::vec![0x48, 0x05, 0, 0, 0, 0],
                alloc::vec![(2, 4, true, at("init_top_pgt"), 0x8000_0000)]
            )
        );
        // Two labels of one section: the difference folds and no relocation
        // is left. The field stays the wide one the encoding picked, as GNU
        // as leaves it for a difference it cannot value while encoding.
        assert_eq!(
            assemble_relocs(
                "start:\naddq $(target - start), %r8\nnop\n\
                 target:\nnop\n"
            ),
            (
                alloc::vec![0x49, 0x81, 0xc0, 0x08, 0, 0, 0, 0x90, 0x90],
                alloc::vec![]
            )
        );
        // A far branch's offset is such a difference.
        assert_eq!(
            assemble_relocs(
                ".code32\ntrampoline_32bit_src:\nljmpl $(2*8), $(.Lret - trampoline_32bit_src)\n\
                 nop\n.Lret:\nnop\n"
            ),
            (
                alloc::vec![0xea, 0x08, 0, 0, 0, 0x10, 0, 0x90, 0x90],
                alloc::vec![]
            )
        );
        // A symbol displacement and a symbol immediate in one instruction:
        // x86 relocates the two fields independently.
        assert_eq!(
            assemble_relocs("movq $.Lresume_point, saved_rip(%rip)\n.Lresume_point:\nnop\n"),
            (
                alloc::vec![0x48, 0xc7, 0x05, 0, 0, 0, 0, 0, 0, 0, 0, 0x90],
                alloc::vec![
                    (3, 4, false, at("saved_rip"), -8),
                    (7, 4, true, at(".Lresume_point"), 0),
                ]
            )
        );
        // A memory displacement over a symbol less a label of this section:
        // the label folds into the addend and the symbol keeps the
        // relocation.
        assert_eq!(
            assemble_relocs(".code32\n1:\nleal (efi32_boot_args - 1b)(%ecx), %ebx\n"),
            (
                alloc::vec![0x8d, 0x99, 0, 0, 0, 0],
                alloc::vec![(2, 4, false, at("efi32_boot_args"), 2)]
            )
        );
        // An expression in each of the other displacement forms.
        for (src, bytes, reloc) in [
            (
                "movq (tab + 8)(,%rcx,4), %rbx\n",
                &[0x48, 0x8b, 0x1c, 0x8d, 0, 0, 0, 0][..],
                (4u32, 4u8, true, "tab", 8i64),
            ),
            (
                "movq (tab + 8)(%rbx), %rcx\n",
                &[0x48, 0x8b, 0x8b, 0, 0, 0, 0][..],
                (3, 4, true, "tab", 8),
            ),
            (
                ".code32\nmovl (tab + 4 * 3), %eax\n",
                &[0xa1, 0, 0, 0, 0][..],
                (1, 4, false, "tab", 12),
            ),
            // The AT&T indirect marker leaves the operand form unchanged.
            (
                "jmpq *tr_start(%rip)\n",
                &[0xff, 0x25, 0, 0, 0, 0][..],
                (2, 4, false, "tr_start", -4),
            ),
            // A macro pasting `(% rip)` after a symbol leaves whitespace inside
            // the reference.
            (
                "movl pred_cmd (% rip), %eax\n",
                &[0x8b, 0x05, 0, 0, 0, 0][..],
                (2, 4, false, "pred_cmd", -4),
            ),
        ] {
            let (got, relocs) = assemble_relocs(src);
            assert_eq!(got, bytes, "{src}");
            let (off, width, signed, name, addend) = reloc;
            assert_eq!(relocs, [(off, width, signed, at(name), addend)], "{src}");
        }
        // An expression the layout cannot value names itself in the
        // diagnostic rather than encoding a wrong field.
        assert!(
            assemble_err("addq $(a - b), %r8\n").contains("subtracts an undefined symbol"),
            "undefined difference"
        );
    }

    /// A `.fill` count is an expression over the layout, the location counter
    /// included, so a table entry pads itself to a fixed stride.
    #[test]
    fn fill_count_over_location_counter_assembles() {
        assert_eq!(
            assemble("base:\nnop\n.fill base + 4 - ., 1, 0xcc\nnop\n"),
            [0x90, 0xcc, 0xcc, 0xcc, 0x90]
        );
    }

    /// A scaled index addresses memory in the hand-written SSE / VEX shapes as
    /// it does in the catalog: the SIB byte with REX.X / VEX.X carrying the
    /// index's high bit.
    #[test]
    fn scaled_index_memory_operands_assemble() {
        for (src, want) in [
            (
                "crc32q (%rsi,%rcx), %r8\n",
                &[0xf2, 0x4c, 0x0f, 0x38, 0xf1, 0x04, 0x0e][..],
            ),
            (
                "movd (%rsi,%rax,4), %xmm4\n",
                &[0x66, 0x0f, 0x6e, 0x24, 0x86][..],
            ),
            (
                "movdqu -16(%rsi,%rdx), %xmm2\n",
                &[0xf3, 0x0f, 0x6f, 0x54, 0x16, 0xf0][..],
            ),
            (
                "movdqu %xmm7, 16(%rsp,%rbx,8)\n",
                &[0xf3, 0x0f, 0x7f, 0x7c, 0xdc, 0x10][..],
            ),
            // A high index sets VEX.X, which forces the 3-byte form.
            (
                "vpaddd (%rsi,%r13,4), %ymm4, %ymm9\n",
                &[0xc4, 0x21, 0x5d, 0xfe, 0x0c, 0xae][..],
            ),
            (
                "pshufb (%r8,%r9,2), %xmm3\n",
                &[0x66, 0x43, 0x0f, 0x38, 0x00, 0x1c, 0x48][..],
            ),
            // No base register: SIB.base = 101 with a disp32.
            (
                "movd (,%rax,4), %xmm4\n",
                &[0x66, 0x0f, 0x6e, 0x24, 0x85, 0, 0, 0, 0][..],
            ),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
    }

    /// The BMI / BMI2 set encodes with VEX but names no vector register:
    /// VEX.W follows the operand width and VEX.L is zero. The shift-like ops
    /// hold their count in VEX.vvvv, so their AT&T sources are the other way
    /// round from `andn` and friends.
    #[test]
    fn vex_general_register_forms_assemble() {
        for (src, want) in [
            (
                "rorx $2, %esi, %esi\n",
                &[0xc4, 0xe3, 0x7b, 0xf0, 0xf6, 0x02][..],
            ),
            (
                "rorx $25, %edx, %r13d\n",
                &[0xc4, 0x63, 0x7b, 0xf0, 0xea, 0x19][..],
            ),
            // A quadword operand sets VEX.W.
            (
                "rorx $7, %rax, %rbx\n",
                &[0xc4, 0xe3, 0xfb, 0xf0, 0xd8, 0x07][..],
            ),
            (
                "rorx $3, 8(%rdi), %ecx\n",
                &[0xc4, 0xe3, 0x7b, 0xf0, 0x4f, 0x08, 0x03][..],
            ),
            (
                "andn %eax, %ebx, %ecx\n",
                &[0xc4, 0xe2, 0x60, 0xf2, 0xc8][..],
            ),
            (
                "andn %rax, %rbx, %rcx\n",
                &[0xc4, 0xe2, 0xe0, 0xf2, 0xc8][..],
            ),
            (
                "bzhi %eax, %ebx, %ecx\n",
                &[0xc4, 0xe2, 0x78, 0xf5, 0xcb][..],
            ),
            (
                "sarx %ecx, %eax, %edx\n",
                &[0xc4, 0xe2, 0x72, 0xf7, 0xd0][..],
            ),
            (
                "shlx %ecx, %eax, %edx\n",
                &[0xc4, 0xe2, 0x71, 0xf7, 0xd0][..],
            ),
            (
                "shrx %rcx, %rax, %rdx\n",
                &[0xc4, 0xe2, 0xf3, 0xf7, 0xd0][..],
            ),
            (
                "sarx %ecx, (%rdi,%rsi,4), %edx\n",
                &[0xc4, 0xe2, 0x72, 0xf7, 0x14, 0xb7][..],
            ),
        ] {
            assert_eq!(assemble(src), want, "{src}");
        }
    }

    /// Bespoke-path memory forms (x87, mxcsr, cmpxchg16b, the MMX / SSE
    /// quadword moves, segment moves, crc32, and the indirect far branches)
    /// follow the address size: a 16-bit address takes the 16-bit r/m
    /// numbering and a non-default one the `67` prefix, ahead of any
    /// operand-size or mandatory prefix.
    #[test]
    fn bespoke_memory_forms_follow_the_address_size() {
        #[rustfmt::skip]
        let cases: &[(&str, &[u8])] = &[
            (".code16\nljmp *(%bx)\n",           &[0xff, 0x2f]),
            (".code16\nljmpw *(%bx)\n",          &[0xff, 0x2f]),
            (".code16\nlcall *8(%bp,%si)\n",     &[0xff, 0x5a, 0x08]),
            (".code16\nlcalll *(%bx)\n",         &[0x66, 0xff, 0x1f]),
            (".code16\nljmpl *(%eax)\n",         &[0x67, 0x66, 0xff, 0x28]),
            (".code16\nfnstsw (%bx)\n",          &[0xdd, 0x3f]),
            (".code16\nfnstsw 2(%bx,%si)\n",     &[0xdd, 0x78, 0x02]),
            (".code16\nfnstcw -2(%bp)\n",        &[0xd9, 0x7e, 0xfe]),
            (".code16\nfldl (%si)\n",            &[0xdd, 0x04]),
            (".code16\nfstpl 6(%di)\n",          &[0xdd, 0x5d, 0x06]),
            (".code16\nfistpl -4(%bp,%di)\n",    &[0xdb, 0x5b, 0xfc]),
            (".code16\nldmxcsr (%bx,%si)\n",     &[0x0f, 0xae, 0x10]),
            (".code16\nstmxcsr (%bp)\n",         &[0x0f, 0xae, 0x5e, 0x00]),
            (".code32\nfnstsw (%bx)\n",          &[0x67, 0xdd, 0x3f]),
            (".code32\nlcall *8(%bp,%si)\n",     &[0x67, 0xff, 0x5a, 0x08]),
            (".code32\nljmp *(%bx)\n",           &[0x67, 0xff, 0x2f]),
            ("fnstsw (%eax)\n",                  &[0x67, 0xdd, 0x38]),
            ("ldmxcsr (%ebx)\n",                 &[0x67, 0x0f, 0xae, 0x13]),
            ("cmpxchg16b (%ebx)\n",              &[0x67, 0x48, 0x0f, 0xc7, 0x0b]),
            ("movq (%ebx), %mm0\n",              &[0x67, 0x0f, 0x6f, 0x03]),
            ("movq %xmm3, (%edi)\n",             &[0x67, 0x66, 0x0f, 0xd6, 0x1f]),
            ("movq (%ecx), %xmm2\n",             &[0x67, 0xf3, 0x0f, 0x7e, 0x11]),
            ("mov %ds, (%eax)\n",                &[0x67, 0x8c, 0x18]),
            ("mov (%eax), %ds\n",                &[0x67, 0x8e, 0x18]),
            ("crc32w (%ebx), %ecx\n",            &[0x67, 0x66, 0xf2, 0x0f, 0x38, 0xf1, 0x0b]),
        ];
        for (src, want) in cases {
            assert_eq!(assemble(src), *want, "{src}");
        }
        // The 16-bit r/m forms carry no scale and only bx / bp with si / di.
        assert!(assemble_err(".code16\nfnstsw (%bx,%bp)\n").contains("bx / bp with si / di"));
        assert!(assemble_err(".code16\nfnstsw (%bx,%si,2)\n").contains("no scale"));
    }

    /// `mov` between a segment register and a GPR moves 16 bits: 8C writes
    /// and zero-extends, 8E reads. 8E's operand size is the opcode's rather
    /// than the register's, so only an 8C with a 16-bit destination takes the
    /// `66` prefix; a 64-bit register operand takes the REX.W row the SDM
    /// gives both directions, and a memory operand is `m16` in either row and
    /// takes neither prefix. Neither row has a byte operand, and an AT&T size
    /// suffix names the operand as written.
    #[test]
    fn segment_register_move_operand_widths() {
        #[rustfmt::skip]
        let cases: &[(&str, &[u8])] = &[
            ("mov %ds, %rax\n",      &[0x48, 0x8c, 0xd8]),
            ("mov %rax, %ds\n",      &[0x48, 0x8e, 0xd8]),
            ("mov %ds, %eax\n",      &[0x8c, 0xd8]),
            ("mov %eax, %ds\n",      &[0x8e, 0xd8]),
            ("mov %ds, %ax\n",       &[0x66, 0x8c, 0xd8]),
            ("mov %ax, %ds\n",       &[0x8e, 0xd8]),
            ("mov %fs, %r8\n",       &[0x49, 0x8c, 0xe0]),
            ("mov %fs, %r8d\n",      &[0x41, 0x8c, 0xe0]),
            ("mov %fs, %r8w\n",      &[0x66, 0x41, 0x8c, 0xe0]),
            ("mov %r8, %fs\n",       &[0x49, 0x8e, 0xe0]),
            ("mov %r8w, %fs\n",      &[0x41, 0x8e, 0xe0]),
            ("mov %gs, %rbx\n",      &[0x48, 0x8c, 0xeb]),
            ("mov %rbx, %gs\n",      &[0x48, 0x8e, 0xeb]),
            ("mov %ds, (%rax)\n",    &[0x8c, 0x18]),
            ("mov (%rax), %ds\n",    &[0x8e, 0x18]),
            ("mov %ds, (%r9)\n",     &[0x41, 0x8c, 0x19]),
            ("movw %ds, %ax\n",      &[0x66, 0x8c, 0xd8]),
            ("movl %ds, %eax\n",     &[0x8c, 0xd8]),
            ("movq %ds, %rax\n",     &[0x48, 0x8c, 0xd8]),
            ("movw %ax, %ds\n",      &[0x8e, 0xd8]),
            ("movl %eax, %ds\n",     &[0x8e, 0xd8]),
            ("movq %rax, %ds\n",     &[0x48, 0x8e, 0xd8]),
            ("movw %ds, (%rax)\n",   &[0x8c, 0x18]),
            ("movw (%rax), %ds\n",   &[0x8e, 0x18]),
            // The suffix names the register in every mode; only the `66`
            // prefix moves with the mode's default operand size.
            (".code16\nmovw %ds, %ax\n",    &[0x8c, 0xd8]),
            (".code16\nmovl %ds, %eax\n",   &[0x66, 0x8c, 0xd8]),
            (".code16\nmovl %eax, %ds\n",   &[0x8e, 0xd8]),
            (".code16\nmovw %ds, (%bx)\n",  &[0x8c, 0x1f]),
            (".code32\nmovw %ds, %ax\n",    &[0x66, 0x8c, 0xd8]),
            (".code32\nmovl %ds, %eax\n",   &[0x8c, 0xd8]),
            (".code32\nmovw %ax, %ds\n",    &[0x8e, 0xd8]),
            (".code32\nmovw %ds, (%eax)\n", &[0x8c, 0x18]),
        ];
        for (src, want) in cases {
            assert_eq!(assemble(src), *want, "{src}");
        }
        // Neither row has a byte operand, and the size suffix names the
        // operand as written: the register's own width, or the memory form's
        // 16 bits, so all of these are rejected.
        for src in [
            "mov %ds, %al\n",
            "mov %al, %ds\n",
            ".code16\nmov %ds, %al\n",
        ] {
            assert!(assemble_err(src).contains("byte register"), "{src}");
        }
        for src in [
            "movb %ds, %ax\n",
            "movw %ds, %eax\n",
            "movl %ds, %rax\n",
            "movl %ax, %ds\n",
            "movq %eax, %ds\n",
            "movl %ds, (%rax)\n",
            "movq (%rax), %ds\n",
            ".code16\nmovl %ds, %ax\n",
            ".code16\nmovl %ds, (%bx)\n",
            ".code32\nmovw %ds, %eax\n",
            ".code32\nmovw %eax, %ds\n",
        ] {
            assert!(assemble_err(src).contains("size suffix"), "{src}");
        }
    }

    /// `mov` to and from a control or debug register: `0F 20` / `0F 21` read
    /// one, `0F 22` / `0F 23` write one, over a single register row per mode
    /// -- `r64` in 64-bit mode, `r32` in the other two -- and no memory row.
    /// The width is the row's rather than the mode's, so `.code16` takes no
    /// `66`.
    #[test]
    fn control_debug_register_move_operand_widths() {
        #[rustfmt::skip]
        let cases: &[(&str, &[u8])] = &[
            ("mov %cr0, %rax\n",            &[0x0f, 0x20, 0xc0]),
            ("movq %cr0, %rax\n",           &[0x0f, 0x20, 0xc0]),
            ("mov %rax, %cr0\n",            &[0x0f, 0x22, 0xc0]),
            ("mov %cr3, %r9\n",             &[0x41, 0x0f, 0x20, 0xd9]),
            ("mov %cr8, %rax\n",            &[0x44, 0x0f, 0x20, 0xc0]),
            ("mov %dr7, %rax\n",            &[0x0f, 0x21, 0xf8]),
            ("movq %rax, %dr0\n",           &[0x0f, 0x23, 0xc0]),
            (".code32\nmov %cr0, %eax\n",   &[0x0f, 0x20, 0xc0]),
            (".code32\nmovl %cr0, %eax\n",  &[0x0f, 0x20, 0xc0]),
            (".code32\nmovl %eax, %cr0\n",  &[0x0f, 0x22, 0xc0]),
            (".code32\nmovl %cr4, %eax\n",  &[0x0f, 0x20, 0xe0]),
            (".code32\nmovl %dr7, %eax\n",  &[0x0f, 0x21, 0xf8]),
            (".code16\nmov %cr0, %eax\n",   &[0x0f, 0x20, 0xc0]),
            (".code16\nmovl %cr0, %eax\n",  &[0x0f, 0x20, 0xc0]),
            (".code16\nmovl %eax, %cr0\n",  &[0x0f, 0x22, 0xc0]),
        ];
        for (src, want) in cases {
            assert_eq!(assemble(src), *want, "{src}");
        }
        // Only the mode's own row width is spelled, in either direction, and
        // no row takes memory, so all of these are rejected.
        for src in [
            "mov %cr0, %al\n",
            "mov %cr0, %ax\n",
            "mov %cr0, %eax\n",
            "mov %eax, %cr0\n",
            "mov %dr7, %eax\n",
            "movb %al, %cr0\n",
            ".code32\nmov %cr0, %al\n",
            ".code32\nmov %cr0, %ax\n",
            ".code32\nmov %ax, %cr0\n",
            ".code16\nmov %cr0, %ax\n",
        ] {
            assert!(assemble_err(src).contains("register in this mode"), "{src}");
        }
        for src in [
            "movl %cr0, %rax\n",
            "movw %cr0, %rax\n",
            "movl %rax, %cr0\n",
            "movb %dr0, %rax\n",
            ".code32\nmovw %cr0, %eax\n",
            ".code32\nmovq %eax, %cr0\n",
            ".code16\nmovw %cr0, %eax\n",
        ] {
            assert!(assemble_err(src).contains("size suffix"), "{src}");
        }
        for src in [
            "mov %cr0, (%rax)\n",
            "mov (%rax), %cr0\n",
            ".code32\nmov %dr0, (%eax)\n",
        ] {
            assert!(assemble_err(src).contains("no memory operand"), "{src}");
        }
    }

    /// An explicit size suffix on `push` / `pop` selects the stack operand
    /// size in every mode: the `66` prefix when it is not the mode default,
    /// the immediate field width, and the shortest immediate form. Long mode
    /// has no 32-bit stack operand and the other modes no 64-bit one.
    #[test]
    fn push_pop_suffix_selects_the_stack_operand_size() {
        #[rustfmt::skip]
        let cases: &[(&str, &[u8])] = &[
            ("pushw (%rax)\n",           &[0x66, 0xff, 0x30]),
            ("popw (%rax)\n",            &[0x66, 0x8f, 0x00]),
            (".code16\npushl $0\n",      &[0x66, 0x6a, 0x00]),
            (".code16\npushw $0\n",      &[0x6a, 0x00]),
            (".code32\npushw $0\n",      &[0x66, 0x6a, 0x00]),
            ("pushw $0\n",               &[0x66, 0x6a, 0x00]),
            ("pushq $0\n",               &[0x6a, 0x00]),
            ("pushw $-129\n",            &[0x66, 0x68, 0x7f, 0xff]),
            (".code16\npushw $0x1234\n", &[0x68, 0x34, 0x12]),
            (".code16\npush $0x1234\n",  &[0x68, 0x34, 0x12]),
            (".code16\npushl $0x12345\n", &[0x66, 0x68, 0x45, 0x23, 0x01, 0x00]),
            (".code16\npushw (%bx)\n",   &[0xff, 0x37]),
            (".code16\npushl (%bx)\n",   &[0x66, 0xff, 0x37]),
            (".code16\npopl (%bx)\n",    &[0x66, 0x8f, 0x07]),
            (".code32\npushw (%eax)\n",  &[0x66, 0xff, 0x30]),
            (".code16\npushw %ax\n",     &[0x50]),
            (".code16\npushl %eax\n",    &[0x66, 0x50]),
            (".code16\npopl %eax\n",     &[0x66, 0x58]),
            ("pushw %ax\n",              &[0x66, 0x50]),
            ("popw %ax\n",               &[0x66, 0x58]),
        ];
        for (src, want) in cases {
            assert_eq!(assemble(src), *want, "{src}");
        }
        for src in [
            "pushl $0\n",
            ".code16\npushq $0\n",
            ".code32\npushq $0\n",
            ".code16\npushq %rax\n",
        ] {
            assert!(assemble_err(src).contains("not encodable"), "{src}");
        }
    }

    /// A `push` symbol immediate's field is the spelled operand size wide,
    /// so its relocation is too.
    #[test]
    fn push_symbol_immediate_field_follows_the_operand_size() {
        let s = alloc::string::String::from("s");
        let (bytes, relocs) = assemble_relocs(".code16\npushw $s\n");
        assert_eq!(bytes, [0x68, 0, 0]);
        assert_eq!(relocs, [(1, 2, false, s.clone(), 0)]);
        let (bytes, relocs) = assemble_relocs(".code16\npushl $s\n");
        assert_eq!(bytes, [0x66, 0x68, 0, 0, 0, 0]);
        assert_eq!(relocs, [(2, 4, false, s.clone(), 0)]);
        let (bytes, relocs) = assemble_relocs("pushw $s\n");
        assert_eq!(bytes, [0x66, 0x68, 0, 0]);
        assert_eq!(relocs, [(2, 2, false, s, 0)]);
    }
}
