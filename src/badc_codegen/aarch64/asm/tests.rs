use super::*;

/// The codegen's pattern-side immediate and the assembler's decimal
/// parser agree on every one of the 256 values.
#[test]
fn fp_imm_parser_agrees_with_the_expansion() {
    for imm8 in 0..=u8::MAX {
        let bits = super::super::encode::vfp_expand_imm(imm8, false);
        let text = alloc::format!("{}", f64::from_bits(bits));
        assert_eq!(parse_fp_imm(&text), Some(imm8), "{text}");
    }
}

/// The AAPCS64 register aliases: `ip0`/`ip1` are x16/x17, `fp` x29 and
/// `lr` x30, each the 64-bit register.
#[test]
fn procedure_call_register_aliases_parse() {
    let insns = parse_template(b"stp fp, lr, [sp, #-48]!\n\tadd ip0, ip1, #4").unwrap();
    let reg = |num| AsmOpndA64::Reg {
        num,
        is64: true,
        sp: false,
    };
    assert_eq!(insns[0].operands[..2], [reg(29), reg(30)]);
    assert_eq!(insns[1].operands[..2], [reg(16), reg(17)]);
}

/// A dot product's element is written as its group, four bytes or two
/// halfwords, and is a word element.
#[test]
fn dot_product_group_elements_parse_as_words() {
    let insns =
        parse_template(b"sdot v0.4s, v1.16b, v2.4b[1]\n\tbfdot v3.2s, v4.4h, v5.2h[3]").unwrap();
    let elem = |num, index| AsmOpndA64::VecElem {
        num,
        size: 2,
        index,
    };
    assert_eq!(insns[0].operands[2], elem(2, 1));
    assert_eq!(insns[1].operands[2], elem(5, 3));
    assert!(parse_template(b"sdot v0.4s, v1.16b, v2.4b[4]").is_err());
    let insns = parse_template(b"sdot %0.4s, %1.16b, %2.4b[1]").unwrap();
    let elem = AsmOpndA64::RefVecElem {
        idx: 2,
        size: 2,
        index: Lane::At(1),
    };
    assert_eq!(insns[0].operands[2], elem);
    assert!(parse_template(b"sdot %0.4s, %1.16b, %2.4b[4]").is_err());
}

#[test]
fn parse_location_counter_targets() {
    // `.` alone and with a signed byte offset, decimal or hex.
    for (t, off) in [
        (&b"b ."[..], 0),
        (b"bl . + 4", 4),
        (b"b .+8", 8),
        (b"b . - 4", -4),
        (b"b . + 0x10", 16),
    ] {
        let insns = parse_template(t).unwrap();
        assert_eq!(insns[0].operands, [AsmOpndA64::Here(off)], "{t:?}");
    }
    // A dotted name is an ordinary symbol, not the location
    // counter: it parses as a symbol branch.
    let insns = parse_template(b"b .foo").unwrap();
    assert_eq!(insns[0].sym_target.as_deref(), Some(".foo"));
    // A bare `ret` defaults to the link register.
    let insns = parse_template(b"ret").unwrap();
    assert_eq!(
        insns[0].operands,
        [AsmOpndA64::Reg {
            num: 30,
            is64: true,
            sp: false
        }]
    );
}

#[test]
fn parse_data_processing() {
    let insns = parse_template(b"add %0, %1, %2").unwrap();
    assert_eq!(insns.len(), 1);
    assert_eq!(insns[0].mnemonic, "add");
    assert_eq!(
        insns[0].operands,
        [
            AsmOpndA64::Ref { idx: 0, is64: None },
            AsmOpndA64::Ref { idx: 1, is64: None },
            AsmOpndA64::Ref { idx: 2, is64: None },
        ]
    );
}

#[test]
fn parse_vector_operand_views() {
    // `%N.T`, `%qN`, and the one-register list `{%N.T}`; the
    // `.arch_extension` directive carries no code and is skipped.
    let insns =
        parse_template(b".arch_extension sha3\neor3 %0.16b, %1.16b, %2.16b, %3.16b").unwrap();
    assert_eq!(insns.len(), 1);
    assert_eq!(insns[0].mnemonic, "eor3");
    assert_eq!(
        insns[0].operands,
        [
            AsmOpndA64::RefVec {
                idx: 0,
                size: 0,
                q: true
            },
            AsmOpndA64::RefVec {
                idx: 1,
                size: 0,
                q: true
            },
            AsmOpndA64::RefVec {
                idx: 2,
                size: 0,
                q: true
            },
            AsmOpndA64::RefVec {
                idx: 3,
                size: 0,
                q: true
            },
        ]
    );
    let insns = parse_template(b"ldr %q0, [%1]; tbl %0.16b, {%1.16b}, %2.8b").unwrap();
    assert_eq!(insns[0].operands[0], AsmOpndA64::RefQ(0));
    assert_eq!(
        insns[1].operands[1],
        AsmOpndA64::RefVecList {
            idx: 1,
            size: 0,
            q: true
        }
    );
    assert_eq!(
        insns[1].operands[2],
        AsmOpndA64::RefVec {
            idx: 2,
            size: 0,
            q: false
        }
    );
}

#[test]
fn clobber_names_and_avoidance() {
    use crate::badc_codegen::ir::{AsmConstraint as C, AsmOperand};
    // GP names resolve to (false, num); the SIMD/FP views to (true, num).
    assert_eq!(clobber_reg_name("x2"), Some((false, 2)));
    assert_eq!(clobber_reg_name("w9"), Some((false, 9)));
    assert_eq!(clobber_reg_name("d1"), Some((true, 1)));
    assert_eq!(clobber_reg_name("q3"), Some((true, 3)));
    assert_eq!(clobber_reg_name("v5"), Some((true, 5)));
    assert_eq!(clobber_reg_name("h7"), Some((true, 7)));
    assert_eq!(clobber_reg_name("cc"), None);
    let op = |constraint| AsmOperand {
        constraint,
        is_output: false,
        is_rw: false,
        width: 8,
        seg: crate::badc_codegen::ir::AsmSeg::None,
        static_arg: false,
        value: false,
        volatile_object: false,
        early_clobber: false,
        fp_regs: 0,
    };
    // With x0 and x2 clobbered, three GP operands take x1, x3, x4.
    let gp = [op(C::Reg), op(C::Reg), op(C::Reg)];
    let a = assign_operand_regs(&gp, (1 << 0) | (1 << 2), 0, (0, 0), 0xffff, &|_| None).unwrap();
    assert_eq!(a, [Some(1), Some(3), Some(4)]);
    // Every caller-saved register clobbered: the callee-saved ones serve.
    let caller_saved = 0x4003_ffff;
    let a = assign_operand_regs(&gp, caller_saved, 0, (0, 0), 0xffff, &|_| None).unwrap();
    assert_eq!(a, [Some(20), Some(21), Some(22)]);
    assert!(assign_operand_regs(&gp, 0x7fff_ffff, 0, (0, 0), 0xffff, &|_| None).is_err());
    // An FP (d0) clobber pushes a `w` operand off d0 onto d1.
    let a = assign_operand_regs(&[op(C::Fp)], 0, 1 << 0, (0, 0), 0xffff, &|_| None).unwrap();
    assert_eq!(a, [Some(1)]);
    // No clobbers: the base assignment is unchanged.
    assert_eq!(
        assign_operand_regs(&gp, 0, 0, (0, 0), 0xffff, &|_| None).unwrap(),
        [Some(0), Some(1), Some(2)]
    );
}

#[test]
fn parse_regs_imms_shifts() {
    let insns = parse_template(b"movz x3, #0x1234, lsl #16; mov %w0, wzr").unwrap();
    assert_eq!(insns.len(), 2);
    assert_eq!(insns[0].mnemonic, "movz");
    assert_eq!(
        insns[0].operands,
        [
            AsmOpndA64::Reg {
                num: 3,
                is64: true,
                sp: false
            },
            AsmOpndA64::Imm(0x1234),
            AsmOpndA64::Lsl(16),
        ]
    );
    assert_eq!(
        insns[1].operands,
        [
            AsmOpndA64::Ref {
                idx: 0,
                is64: Some(false)
            },
            AsmOpndA64::Reg {
                num: 31,
                is64: false,
                sp: false,
            },
        ]
    );
}

#[test]
fn parse_stack_pointer_and_operand_groups() {
    // `sp` and `xzr` share register 31 and differ only by spelling.
    let insns = parse_template(b"add x0, sp, x1; add x0, xzr, x1").unwrap();
    assert_eq!(
        insns[0].operands[1],
        AsmOpndA64::Reg {
            num: 31,
            is64: true,
            sp: true,
        }
    );
    assert_eq!(
        insns[1].operands[1],
        AsmOpndA64::Reg {
            num: 31,
            is64: true,
            sp: false,
        }
    );
    // Trailing shift and extend groups are operands of their own.
    let insns =
        parse_template(b"add x0, x1, x2, lsr #3; add x0, sp, w1, uxtw #2; add x0, x1, x2, lsl #4")
            .unwrap();
    assert_eq!(
        insns[0].operands[3],
        AsmOpndA64::Shift { kind: 1, amount: 3 }
    );
    assert_eq!(
        insns[1].operands[3],
        AsmOpndA64::Extend {
            option: 0b010,
            amount: 2
        }
    );
    assert_eq!(insns[2].operands[3], AsmOpndA64::Lsl(4));
    // An index register is never the stack pointer.
    assert!(parse_template(b"ldr x0, [x1, sp]").is_err());
}

#[test]
fn bare_immediate_operand() {
    // An immediate may omit the `#`; a bare integer literal parses
    // to the same operand as the `#`-prefixed form.
    let insns = parse_template(b"brk 0x800; hlt 0xf000; brk #0x800").unwrap();
    assert_eq!(insns[0].operands, [AsmOpndA64::Imm(0x800)]);
    assert_eq!(insns[1].operands, [AsmOpndA64::Imm(0xf000)]);
    assert_eq!(insns[2].operands, insns[0].operands);
    // A trailing `b`/`f` is still a local-label reference, not an integer.
    let insns = parse_template(b"b 1f").unwrap();
    assert_eq!(
        insns[0].operands,
        [AsmOpndA64::Label {
            num: 1,
            forward: true
        }]
    );
}

#[test]
fn immediate_literal_radices() {
    // The radix rules: a leading `0` with more digits is octal, `0x`
    // hex, `0b` binary, and a `u`/`l` suffix is dropped.
    let insns =
        parse_template(b"brk #010; brk #10; brk #0x10; brk #0b101; brk #0; brk #10L").unwrap();
    let imm = |i: usize| insns[i].operands[0].clone();
    assert_eq!(imm(0), AsmOpndA64::Imm(8));
    assert_eq!(imm(1), AsmOpndA64::Imm(10));
    assert_eq!(imm(2), AsmOpndA64::Imm(16));
    assert_eq!(imm(3), AsmOpndA64::Imm(5));
    assert_eq!(imm(4), AsmOpndA64::Imm(0));
    assert_eq!(imm(5), AsmOpndA64::Imm(10));
    // Signs and constant expressions still fold.
    let insns = parse_template(b"movz x0, #(1 << 4); brk #-010 + 010").unwrap();
    assert_eq!(insns[0].operands[1], AsmOpndA64::Imm(16));
    assert_eq!(insns[1].operands[0], AsmOpndA64::Imm(0));
}

#[test]
fn hash_before_an_operand_reference_is_the_reference() {
    let insns =
        parse_template(b"ushr %0.8h, %1.8h, #%2; ext %0.16b, %1.16b, %2.16b, #%c3").unwrap();
    assert_eq!(insns[0].operands[2], AsmOpndA64::Ref { idx: 2, is64: None });
    assert_eq!(insns[1].operands[3], AsmOpndA64::RefConst(3));
    assert!(parse_template(b"ushr %0.8h, %1.8h, #%2.8h").is_err());
}

#[test]
fn barrier_encodings() {
    // Every dmb/dsb domain option, isb, and clrex encode to their
    // constant words. Expected words from
    // `clang --target=aarch64-unknown-linux-gnu`.
    #[rustfmt::skip]
    let cases: &[(&[u8], u32)] = &[
        (b"dmb sy",    0xd5033fbf), (b"dmb ish",   0xd5033bbf),
        (b"dmb ishld", 0xd50339bf), (b"dmb ishst", 0xd5033abf),
        (b"dmb osh",   0xd50333bf), (b"dmb oshld", 0xd50331bf),
        (b"dmb oshst", 0xd50332bf), (b"dmb nsh",   0xd50337bf),
        (b"dmb nshld", 0xd50335bf), (b"dmb nshst", 0xd50336bf),
        (b"dmb ld",    0xd5033dbf), (b"dmb st",    0xd5033ebf),
        (b"dmb",       0xd5033fbf),
        (b"dsb sy",    0xd5033f9f), (b"dsb ish",   0xd5033b9f),
        (b"dsb ishst", 0xd5033a9f), (b"dsb ld",    0xd5033d9f),
        (b"dsb st",    0xd5033e9f),
        (b"isb",       0xd5033fdf), (b"isb sy",    0xd5033fdf),
        (b"clrex",     0xd5033f5f), (b"clrex #7",  0xd503375f),
    ];
    for (tmpl, want) in cases {
        let insns = parse_template(tmpl).unwrap();
        assert_eq!(insns.len(), 1);
        assert_eq!(
            insns[0].bytes,
            want.to_le_bytes(),
            "template {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
    // An unknown option and an isb domain option are rejected.
    assert!(parse_template(b"dmb full").is_err());
    assert!(parse_template(b"isb ish").is_err());
}

#[test]
fn bti_targets_and_xpaclri_are_hints() {
    // Each word from `clang --target=aarch64-unknown-linux-gnu`. A bti
    // target is a keyword, not a branch label.
    #[rustfmt::skip]
    let cases: &[(&[u8], u32)] = &[
        (b"bti", 0xd503241f), (b"bti c", 0xd503245f), (b"bti j", 0xd503249f),
        (b"bti jc", 0xd50324df), (b"xpaclri", 0xd50320ff),
    ];
    for (tmpl, want) in cases {
        let insns = parse_template(tmpl).unwrap();
        assert_eq!(insns.len(), 1);
        assert_eq!(insns[0].bytes, want.to_le_bytes());
    }
    assert!(parse_template(b"bti x").is_err());
}

#[test]
fn parse_layout_directives_in_stream() {
    use crate::badc_codegen::asm::AsmSectionItem as I;
    use crate::badc_codegen::asm::{AlignFill, AlignSpec};
    // `.align` takes a power-of-two exponent on AArch64, and the `w` / `l`
    // spellings widen the fill unit without changing that convention; the
    // fill family and `.org` carry their operands to the emitter
    // unevaluated.
    let align = |n: u32, fill, max| I::Align {
        spec: AlignSpec::Bytes(n),
        fill,
        max,
        nops: crate::badc_codegen::asm::AlignNops::A64,
    };
    let fill = |value: u32, width: u8| Some(AlignFill { value, width });
    let cases: &[(&[u8], I)] = &[
        (b".balign 16", align(16, None, None)),
        (b".balign 16, 0xff, 3", align(16, fill(0xff, 1), Some(3))),
        (b".align 4", align(16, None, None)),
        (b".p2align 3", align(8, None, None)),
        (
            b".p2alignl 3, 0x12345678",
            align(8, fill(0x12345678, 4), None),
        ),
        (
            b".balignw 16, 0x1234, 3",
            align(16, fill(0x1234, 2), Some(3)),
        ),
        // A zero alignment is an alignment of one.
        (b".align 0", align(1, None, None)),
        (b".balign 0", align(1, None, None)),
        (
            b".skip 8",
            I::Fill {
                count: String::from("8"),
                unit: 1,
                value: 0,
            },
        ),
        (
            b".fill 3, 4, 9",
            I::Fill {
                count: String::from("3"),
                unit: 4,
                value: 9,
            },
        ),
        (b".org 16", I::Org(16, 0)),
        (
            b".org 1b + 4, 0xcc",
            I::OrgLabel {
                label: String::from("1b"),
                addend: String::from("4"),
                fill: 0xcc,
            },
        ),
    ];
    for (tmpl, want) in cases {
        let insns = parse_template(tmpl).unwrap();
        assert_eq!(insns.len(), 1);
        assert_eq!(
            insns[0].layout.as_ref(),
            Some(want),
            "template {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
    // An operand over labels is kept for the emitter to settle where the
    // directive stands.
    let insns = parse_template(b"nop\n\t1:\n\t.align 1b-.").unwrap();
    assert!(matches!(
        insns.last().unwrap().layout,
        Some(I::Align {
            spec: AlignSpec::Expr { pow2: true, .. },
            ..
        })
    ));
    assert!(parse_template(b".balign 3").is_err());
    // `.alignw` / `.alignl` are not AArch64 directives: neither parses
    // as layout, and the encoder rejects the mnemonic.
    for tmpl in [b".alignl 8".as_slice(), b".alignw 8".as_slice()] {
        assert!(parse_template(tmpl).unwrap()[0].layout.is_none());
    }
}

#[test]
fn parse_raw_piece_in_stream() {
    // A data directive of constants keeps its keyword, which classifies
    // its bytes as data; a bare machine-byte run carries none and stays
    // code.
    let insns = parse_template(b".byte 0x1f, 0x20, 0x03, 0xd5; add %0, %0, %1").unwrap();
    assert_eq!(insns.len(), 2);
    assert_eq!(insns[0].bytes, [0x1f, 0x20, 0x03, 0xd5]);
    assert_eq!(insns[0].mnemonic, ".byte");
    assert_eq!(insns[1].mnemonic, "add");
    let raw = parse_template(b"1f 20 03 d5").unwrap();
    assert_eq!(raw.len(), 1);
    assert!(raw[0].mnemonic.is_empty());
}

#[test]
fn parse_mov_stack_pointer_rewrite() {
    // `mov Rd, sp` / `mov sp, Rn` become `add ..., #0`; a register move
    // stays `mov`. The rewritten operand keeps the `sp` spelling, which is
    // what makes the encoder read register 31 as the stack pointer.
    let insns = parse_template(b"mov x0, sp; mov sp, x1; mov x2, x3").unwrap();
    assert_eq!(insns[0].mnemonic, "add");
    assert_eq!(
        insns[0].operands,
        [
            AsmOpndA64::Reg {
                num: 0,
                is64: true,
                sp: false
            },
            AsmOpndA64::Reg {
                num: 31,
                is64: true,
                sp: true,
            },
            AsmOpndA64::Imm(0),
        ]
    );
    assert_eq!(insns[1].mnemonic, "add");
    assert_eq!(
        insns[1].operands[0],
        AsmOpndA64::Reg {
            num: 31,
            is64: true,
            sp: true,
        }
    );
    assert_eq!(insns[2].mnemonic, "mov"); // register move kept for the encoder
}

#[test]
fn parse_sve_and_sme_state_operands() {
    // The SVE vector and predicate registers, a vector-length-scaled
    // address, and an SME ZA array vector, `MUL VL` spelled in either
    // case.
    let insns = parse_template(
        b"str z31, [%0, #31, MUL VL]; ldr p15, [x1, #-256, mul vl]; \
          pfalse p0.b; ldr za[%w1, #0], [%2]; str ZA[w15, 15], [sp, 15, mul vl]",
    )
    .unwrap();
    let ops: Vec<_> = insns.iter().map(|i| i.operands.clone()).collect();
    assert_eq!(
        ops[0],
        [
            AsmOpndA64::ZReg {
                num: 31,
                size: None
            },
            AsmOpndA64::MemVl {
                base: MemBase::Ref(0),
                off: 31
            },
        ]
    );
    assert_eq!(
        ops[1],
        [
            AsmOpndA64::PReg {
                num: 15,
                size: None
            },
            AsmOpndA64::MemVl {
                base: MemBase::Reg(1),
                off: -256
            },
        ]
    );
    assert_eq!(
        ops[2],
        [AsmOpndA64::PReg {
            num: 0,
            size: Some(0)
        }]
    );
    assert_eq!(
        ops[3][0],
        AsmOpndA64::ZaVec {
            select: MemBase::Ref(1),
            off: 0
        }
    );
    assert_eq!(
        ops[4],
        [
            AsmOpndA64::ZaVec {
                select: MemBase::Reg(15),
                off: 15
            },
            AsmOpndA64::MemVl {
                base: MemBase::Reg(31),
                off: 15
            },
        ]
    );
    assert_eq!(
        parse_operand("z5.d"),
        Ok(AsmOpndA64::ZReg {
            num: 5,
            size: Some(3)
        })
    );
    // A third address part other than `mul vl`, a writeback on one, and a
    // 64-bit select register are errors.
    assert!(parse_operand("[x0, #3, mul]").is_err());
    assert!(parse_operand("[x0, #3, mul vl]!").is_err());
    assert!(parse_operand("za[x12, #0]").is_err());
    assert!(!matches!(parse_operand("p16"), Ok(AsmOpndA64::PReg { .. })));
    // A governing predicate's qualifier, and the quadword element of Z.
    assert_eq!(
        parse_operand("p7/M"),
        Ok(AsmOpndA64::PRegQ {
            num: 7,
            merge: true
        })
    );
    assert_eq!(
        parse_operand("p0/z"),
        Ok(AsmOpndA64::PRegQ {
            num: 0,
            merge: false
        })
    );
    assert!(!matches!(
        parse_operand("p0.b/z"),
        Ok(AsmOpndA64::PRegQ { .. })
    ));
    assert_eq!(
        parse_operand("z1.q"),
        Ok(AsmOpndA64::ZReg {
            num: 1,
            size: Some(4)
        })
    );
    assert!(!matches!(
        parse_operand("p1.q"),
        Ok(AsmOpndA64::PReg { .. })
    ));
    assert_eq!(
        parse_operand("z3.s[2]"),
        Ok(AsmOpndA64::ZElem {
            num: 3,
            size: 2,
            index: 2
        })
    );
    // The vector-base and vector-index addresses of the gathers.
    assert_eq!(
        parse_operand("[z3.s, #4]"),
        Ok(AsmOpndA64::ZMem {
            base: 3,
            size: 2,
            off: 4
        })
    );
    assert_eq!(
        parse_operand("[x1, z2.d, SXTW #3]"),
        Ok(AsmOpndA64::ZMemReg {
            base: 1,
            index: 2,
            size: 3,
            ext: 3,
            amount: Some(3)
        })
    );
    assert!(parse_operand("[z3.s, x1]").is_err());
    assert!(parse_operand("[x1, z2.d, ror #3]").is_err());
}

#[test]
fn an_immediate_offset_ends_the_address() {
    // No form takes a part after an immediate offset (llvm-mc: "invalid
    // operand for instruction"), so the address is an error rather than
    // its bare base.
    assert!(parse_operand("[x0, #8, lsl #2]").is_err());
    assert!(parse_operand("[%1, 8, uxtw]").is_err());
    assert!(parse_template(b"ldr %0, [%1, #8, lsl #2]").is_err());
}

#[test]
fn parse_memory_operands() {
    // A memory operand keeps its internal comma out of the operand split.
    let insns = parse_template(b"ldr %0, [%1, #8]; str x3, [x4]").unwrap();
    assert_eq!(insns[0].mnemonic, "ldr");
    assert_eq!(
        insns[0].operands,
        [
            AsmOpndA64::Ref { idx: 0, is64: None },
            AsmOpndA64::Mem {
                base: MemBase::Ref(1),
                off: 8,
                pre: false,
            },
        ]
    );
    assert_eq!(
        insns[1].operands,
        [
            AsmOpndA64::Reg {
                num: 3,
                is64: true,
                sp: false
            },
            AsmOpndA64::Mem {
                base: MemBase::Reg(4),
                off: 0,
                pre: false,
            },
        ]
    );
    // A negative offset feeds the signed imm9 forms (ldur/ldtr/sttr).
    let insns = parse_template(b"ldtr w0, [x1, #-4]").unwrap();
    assert_eq!(
        insns[0].operands[1],
        AsmOpndA64::Mem {
            base: MemBase::Reg(1),
            off: -4,
            pre: false,
        }
    );
    // A pre-index writeback `[base, #off]!`.
    let insns = parse_template(b"stp x0, x1, [sp, #-16]!").unwrap();
    assert_eq!(
        insns[0].operands[2],
        AsmOpndA64::Mem {
            base: MemBase::Reg(31),
            off: -16,
            pre: true,
        }
    );
}

#[test]
fn parse_register_offset_operands() {
    // `[Xn, Rm]` is a register offset; a bare 64-bit index is LSL/UXTX #0.
    let insns = parse_template(b"ldr x0, [x1, x2]").unwrap();
    assert_eq!(
        insns[0].operands[1],
        AsmOpndA64::MemReg {
            base: MemBase::Reg(1),
            index: MemBase::Reg(2),
            option: 0b011,
            shift: None,
        }
    );
    // A scaling shift and a 32-bit index with a sign/zero extend.
    let insns = parse_template(b"ldr x0, [x1, x2, lsl #3]; ldr x0, [x1, w2, sxtw]").unwrap();
    assert_eq!(
        insns[0].operands[1],
        AsmOpndA64::MemReg {
            base: MemBase::Reg(1),
            index: MemBase::Reg(2),
            option: 0b011,
            shift: Some(3),
        }
    );
    assert!(matches!(
        insns[1].operands[1],
        AsmOpndA64::MemReg { option: 0b110, .. }
    ));
    // A bare 32-bit index is ambiguous without an extend; the extend must
    // match the index width; and the writeback form does not apply.
    assert!(parse_template(b"ldr x0, [x1, w2]").is_err());
    assert!(parse_template(b"ldr x0, [x1, x2, uxtw]").is_err());
    assert!(parse_template(b"ldr x0, [x1, x2]!").is_err());
}

#[test]
fn parse_sysreg_operands() {
    // CTR_EL0 field 0xD801 (op0=3 sets bit 15), cross-checked against the
    // pattern-matched encoding elsewhere; `s3_3_c14_c0_2` names CNTVCT_EL0.
    assert_eq!(sysreg_field("ctr_el0"), Some(0xD801));
    assert_eq!(sysreg_field("s3_3_c0_c0_1"), Some(0xD801)); // == ctr_el0
    assert_eq!(sysreg_field("s3_3_c14_c0_2"), Some(0xDF02)); // cntvct_el0
    // Generic-timer registers (verified byte-identical to the assembler).
    assert_eq!(sysreg_field("cntv_ctl_el0"), Some(0xDF19));
    assert_eq!(sysreg_field("cntv_tval_el0"), Some(0xDF18));
    assert_eq!(sysreg_field("cntvct_el0"), Some(0xDF02));
    assert_eq!(sysreg_field("cntp_ctl_el0"), Some(0xDF11));
    assert_eq!(sysreg_field("tpidr_el1"), Some(0xC684)); // per-CPU pointer
    assert_eq!(sysreg_field("fpcr"), Some(0xDA20));
    assert_eq!(sysreg_field("tpidrro_el0"), Some(0xDE83));
    assert_eq!(sysreg_field("ttbr0_el1"), Some(0xC100));
    // Register names are case-insensitive.
    assert_eq!(sysreg_field("CurrentEL"), sysreg_field("currentel"));
    assert_eq!(sysreg_field("CNTV_CTL_EL0"), Some(0xDF19));
    assert_eq!(sysreg_field("not_a_reg"), None);
    let insns = parse_template(b"mrs %0, ctr_el0; msr nzcv, %1").unwrap();
    assert_eq!(insns[0].mnemonic, "mrs");
    assert_eq!(
        insns[0].operands,
        [
            AsmOpndA64::Ref { idx: 0, is64: None },
            AsmOpndA64::SysReg(0xD801)
        ]
    );
    assert_eq!(insns[1].mnemonic, "msr");
    assert!(matches!(insns[1].operands[0], AsmOpndA64::SysReg(_)));
}

#[test]
fn parse_sysreg_el_transition_names() {
    // Thread/EL-transition and EL1/EL2 control registers named directly
    // rather than by the generic `sN_N_cN_cN_N` spelling. Every field is
    // byte-verified: `mrs x0, NAME` assembled by clang equals the word our
    // encoder builds from the field. midr_el1 is the regression guard.
    assert_eq!(sysreg_field("midr_el1"), Some(0xC000));
    for (name, field) in [
        ("sp_el0", 0xC208),
        ("sp_el1", 0xE208),
        ("sp_el2", 0xF208),
        ("elr_el2", 0xE201),
        ("elr_el3", 0xF201),
        ("spsr_el2", 0xE200),
        ("spsr_el3", 0xF200),
        ("tpidr_el2", 0xE682),
        ("vbar_el2", 0xE600),
        ("vbar_el3", 0xF600),
        ("cpacr_el1", 0xC082),
        ("sctlr_el2", 0xE080),
        ("hcr_el2", 0xE088),
        ("cptr_el2", 0xE08A),
        ("tcr_el2", 0xE102),
        ("ttbr0_el2", 0xE100),
        ("mair_el2", 0xE510),
        ("esr_el2", 0xE290),
        ("far_el2", 0xE300),
    ] {
        assert_eq!(sysreg_field(name), Some(field), "{name}");
        // Case-insensitive, and the named form equals its generic spelling.
        assert_eq!(sysreg_field(&name.to_ascii_uppercase()), Some(field));
    }
    // The generic spelling s3_0_c4_c1_0 names the same register as sp_el0.
    assert_eq!(sysreg_field("s3_0_c4_c1_0"), sysreg_field("sp_el0"));
    let insns = parse_template(b"mrs %0, sp_el0").unwrap();
    assert_eq!(insns[0].operands[1], AsmOpndA64::SysReg(0xC208));
}

#[test]
fn parse_prefetch() {
    // `prfm <prfop>, [Xn{, #off}]`: the prfop name resolves to its 5-bit
    // code in the Rt slot, the memory operand parses as for a load.
    assert_eq!(prfop_code("pldl1keep"), Some(0));
    assert_eq!(prfop_code("pstl2strm"), Some(19));
    assert_eq!(prfop_code("plil1keep"), Some(8));
    assert_eq!(prfop_code("notaprfop"), None);
    let insns = parse_template(b"prfm pldl1keep, [%0]; prfm pstl2strm, [x1, #16]").unwrap();
    assert_eq!(insns[0].mnemonic, "prfm");
    assert_eq!(insns[0].operands[0], AsmOpndA64::Imm(0));
    assert!(matches!(insns[0].operands[1], AsmOpndA64::Mem { .. }));
    assert_eq!(insns[1].operands[0], AsmOpndA64::Imm(19));
    // A bare `%N` reference names the base-register form `[xN]`, as `%aN`
    // does; the LL/SC atomics spell their `+Q` operand this way.
    let bare = parse_template(b"prfm pstl1strm, %2").unwrap();
    assert_eq!(
        bare[0].operands[1],
        AsmOpndA64::Mem {
            base: MemBase::Ref(2),
            off: 0,
            pre: false,
        }
    );
    // A bad prefetch op and a register (non-memory) operand are rejected.
    assert!(parse_template(b"prfm bogus, [x0]").is_err());
    assert!(parse_template(b"prfm pldl1keep, x0").is_err());
}

/// The `#` before an immediate is optional in A64 syntax, and gcc leaves
/// it out; a value `fmov` cannot hold stays refused.
#[test]
fn an_immediate_reads_without_its_hash() {
    for (bare, hashed) in [
        ("fmov d0, 1.0e+0", "fmov d0, #1.0"),
        ("fmov s1, 2.5e-1", "fmov s1, #0.25"),
        ("fmov d3, -1.25e+1", "fmov d3, #-12.5"),
        ("fmov d4, 1.0e+1", "fmov d4, #10.0"),
        ("fmov d2, #3.0e+0", "fmov d2, #3.0"),
        ("ldr x0, [x1, x2, lsl 3]", "ldr x0, [x1, x2, lsl #3]"),
        ("ldr w0, [x1, w2, sxtw 2]", "ldr w0, [x1, w2, sxtw #2]"),
    ] {
        let (bare, hashed) = (
            parse_template(bare.as_bytes()).expect(bare),
            parse_template(hashed.as_bytes()).expect(hashed),
        );
        assert_eq!(bare[0].operands, hashed[0].operands);
    }
    assert_eq!(parse_fp_imm("1.0e+0"), parse_fp_imm("1.0"));
    assert_eq!(parse_fp_imm("3.1e+1"), parse_fp_imm("31.0"));
    assert_eq!(parse_fp_imm("1.25e-1"), parse_fp_imm("0.125"));
    for text in ["1.0e+2", "1.1", "1.0e", "e+1"] {
        assert_eq!(parse_fp_imm(text), None, "{text}");
    }
}

/// The operand a label goes in takes no register: a name there is a
/// symbol whatever it spells.
#[test]
fn a_name_in_a_label_operand_is_a_symbol_whatever_it_spells() {
    let sym = |name: &str| AsmOpndA64::Sym {
        expr: String::from(name),
        spec: SymSpec::Addr,
    };
    for (text, at, name) in [
        ("adrp x9, p3", 1, "p3"),
        ("adr x0, d0", 1, "d0"),
        ("cbz x1, v2", 1, "v2"),
        ("cbnz w1, x2", 1, "x2"),
        ("tbz w3, #1, x30", 2, "x30"),
        ("b.eq s4", 0, "s4"),
        ("bne sp", 0, "sp"),
        ("ldr x2, z3", 1, "z3"),
        ("adrp x9, s+12", 1, "s+12"),
        ("adr x1, w0 - 4", 1, "w0 - 4"),
    ] {
        let insns = parse_template(text.as_bytes()).expect(text);
        assert_eq!(insns[0].operands[at], sym(name), "{text}");
        if at > 0 {
            assert!(
                matches!(insns[0].operands[0], AsmOpndA64::Reg { .. }),
                "{text}"
            );
        }
    }
    for (text, name) in [("bl w1", "w1"), ("b x7", "x7")] {
        let insns = parse_template(text.as_bytes()).expect(text);
        assert_eq!(insns[0].sym_target.as_deref(), Some(name), "{text}");
    }
    let insns = parse_template(b"add x0, x1, x2\n\tblr x7").unwrap();
    assert!(
        insns
            .iter()
            .flat_map(|i| &i.operands)
            .all(|o| matches!(o, AsmOpndA64::Reg { .. }))
    );
}

#[test]
fn parse_fp_registers() {
    // `d0`..`d31` / `s0`..`s31` are SIMD/FP registers, distinct from the GP
    // file and from `sp`. fmov bridges the two files.
    assert_eq!(parse_vreg("d5"), Some((5, true)));
    assert_eq!(parse_vreg("s31"), Some((31, false)));
    assert_eq!(parse_vreg("d32"), None); // out of range
    assert_eq!(parse_vreg("sp"), None); // stack pointer, not S-reg
    // `q0`..`q31` are the 128-bit views, used by vector load/store.
    assert_eq!(parse_qreg("q0"), Some(0));
    assert_eq!(parse_qreg("q31"), Some(31));
    assert_eq!(parse_qreg("q32"), None); // out of range
    assert_eq!(parse_qreg("d0"), None); // a D-register, not a Q one
    // `b0`/`h0` are the byte/half scalar-SIMD views (reduction destinations).
    assert_eq!(parse_vscalar("b0"), Some((0, 0)));
    assert_eq!(parse_vscalar("h31"), Some((31, 1)));
    assert_eq!(parse_vscalar("s0"), None); // an S-register (VReg), not b/h
    assert_eq!(parse_vscalar("b32"), None); // out of range
    // Representable FP immediates decode to their 8-bit VFP value exactly.
    assert_eq!(parse_fp_imm("1.0"), Some(0x70));
    assert_eq!(parse_fp_imm("2.0"), Some(0x00));
    assert_eq!(parse_fp_imm("0.5"), Some(0x60));
    assert_eq!(parse_fp_imm("-1.0"), Some(0xF0));
    assert_eq!(parse_fp_imm("1.5"), Some(0x78));
    assert_eq!(parse_fp_imm("31.0"), Some(0x3F));
    assert_eq!(parse_fp_imm("-2.0"), Some(0x80));
    assert_eq!(parse_fp_imm("0.0"), None); // its own fcmp marker, not fpimm
    assert_eq!(parse_fp_imm("0.1"), None); // not a dyadic fpimm value
    assert_eq!(parse_fp_imm("100.0"), None); // out of range
    // The FP operand view modifiers `%dN` / `%sN` ride the is64 flag (d = 64,
    // s = 32) like the GP `%xN` / `%wN`; the emitter resolves it per file.
    let refs = parse_template(b"fmov %d0, %s1").unwrap();
    assert_eq!(
        refs[0].operands,
        [
            AsmOpndA64::Ref {
                idx: 0,
                is64: Some(true)
            },
            AsmOpndA64::Ref {
                idx: 1,
                is64: Some(false)
            },
        ]
    );
    let insns = parse_template(b"fmov x0, d1; fmov s2, w3").unwrap();
    assert_eq!(
        insns[0].operands,
        [
            AsmOpndA64::Reg {
                num: 0,
                is64: true,
                sp: false
            },
            AsmOpndA64::VReg { num: 1, is_d: true },
        ]
    );
    assert_eq!(
        insns[1].operands,
        [
            AsmOpndA64::VReg {
                num: 2,
                is_d: false
            },
            AsmOpndA64::Reg {
                num: 3,
                is64: false,
                sp: false,
            },
        ]
    );
}

#[test]
fn parse_vector_registers() {
    // `vN.T` arrangement views: size = element-size log2, q = 128-bit.
    assert_eq!(parse_vec_reg("v0.4s"), Some((0, 2, true)));
    assert_eq!(parse_vec_reg("v31.8b"), Some((31, 0, false)));
    assert_eq!(parse_vec_reg("v3.2d"), Some((3, 3, true)));
    assert_eq!(parse_vec_reg("v0.3s"), None); // not an arrangement
    assert_eq!(parse_vec_reg("v32.4s"), None); // out of range
    assert_eq!(parse_vec_reg("d0"), None); // scalar view, not a vector one
    let insns = parse_template(b"add v0.4s, v1.4s, v2.4s").unwrap();
    assert_eq!(
        insns[0].operands,
        [
            AsmOpndA64::VecReg {
                num: 0,
                size: 2,
                q: true
            },
            AsmOpndA64::VecReg {
                num: 1,
                size: 2,
                q: true
            },
            AsmOpndA64::VecReg {
                num: 2,
                size: 2,
                q: true
            },
        ]
    );
}

#[test]
fn parse_vector_elements() {
    // `vN.T[index]` single-element views: size = element-size log2, index the
    // lane, checked against the lane count (16 >> size).
    assert_eq!(parse_vec_elem("v0.s[3]"), Some((0, 2, 3)));
    assert_eq!(parse_vec_elem("v31.b[15]"), Some((31, 0, 15)));
    assert_eq!(parse_vec_elem("v3.d[1]"), Some((3, 3, 1)));
    assert_eq!(parse_vec_elem("v0.s[4]"), None); // lane out of range (4 words)
    assert_eq!(parse_vec_elem("v0.d[2]"), None); // lane out of range (2 dwords)
    assert_eq!(parse_vec_elem("v0.4s"), None); // arrangement, not an element
    assert_eq!(parse_vec_elem("v0.q[0]"), None); // no q element
    let insns = parse_template(b"ins v0.s[1], w2").unwrap();
    assert_eq!(
        insns[0].operands,
        [
            AsmOpndA64::VecElem {
                num: 0,
                size: 2,
                index: 1
            },
            AsmOpndA64::Reg {
                num: 2,
                is64: false,
                sp: false,
            },
        ]
    );
}

#[test]
fn parse_vector_lists() {
    // `{v0.T, ..}` lists: consecutive registers of one arrangement. The
    // comma form and the `v0.T-vN.T` range form are equivalent.
    assert_eq!(parse_vec_list("{v0.4s}"), Some((0, 1, 2, true)));
    assert_eq!(parse_vec_list("{v0.4s, v1.4s}"), Some((0, 2, 2, true)));
    assert_eq!(parse_vec_list("{v0.16b-v3.16b}"), Some((0, 4, 0, true)));
    assert_eq!(parse_vec_list("{v30.2d, v31.2d}"), Some((30, 2, 3, true)));
    assert_eq!(parse_vec_list("{v31.8b-v1.8b}"), Some((31, 3, 0, false))); // wraps
    assert_eq!(parse_vec_list("{v0.4s, v2.4s}"), None); // not consecutive
    assert_eq!(parse_vec_list("{v0.4s, v1.8b}"), None); // arrangements differ
    assert_eq!(parse_vec_list("{v0.4s, v1.4s, v2.4s, v3.4s, v4.4s}"), None); // > 4
    let insns = parse_template(b"ld1 {v0.4s, v1.4s}, [x2]").unwrap();
    assert_eq!(
        insns[0].operands[0],
        AsmOpndA64::VecList {
            first: 0,
            count: 2,
            size: 2,
            q: true
        }
    );
    // The lane form `{vN.T, ..}[i]`: the members name an element size, not
    // an arrangement, and the lane rides outside the braces. Both the comma
    // and the range spelling reach the same list.
    assert_eq!(parse_vec_list_lane("{v0.s}[2]"), Some((0, 1, 2, 2)));
    assert_eq!(parse_vec_list_lane("{v5.b}[15]"), Some((5, 1, 0, 15)));
    assert_eq!(
        parse_vec_list_lane("{v19.s, v20.s, v21.s, v22.s}[0]"),
        Some((19, 4, 2, 0))
    );
    assert_eq!(parse_vec_list_lane("{v0.s-v3.s}[1]"), Some((0, 4, 2, 1)));
    assert_eq!(
        parse_vec_list_lane("{v30.h,v31.h,v0.h}[7]"),
        Some((30, 3, 1, 7))
    ); // wraps
    assert_eq!(parse_vec_list_lane("{v31.d-v0.d}[1]"), Some((31, 2, 3, 1))); // wraps
    assert_eq!(parse_vec_list_lane("{v0.d}[2]"), None); // lane out of range
    assert_eq!(parse_vec_list_lane("{v0.4s}"), None); // an arrangement list
    assert_eq!(parse_vec_list_lane("{v0.4s}[1]"), None); // arrangement, not element
    assert_eq!(parse_vec_list_lane("{v0.s, v2.s}[0]"), None); // not consecutive
    assert_eq!(parse_vec_list_lane("{v0.s, v1.h}[0]"), None); // sizes differ
    assert_eq!(
        parse_vec_list_lane("{v0.b, v1.b, v2.b, v3.b, v4.b}[0]"),
        None
    ); // > 4
    let insns = parse_template(b"ld1 {v3.s}[2], [x2]").unwrap();
    assert_eq!(
        insns[0].operands[0],
        AsmOpndA64::VecListLane {
            first: 3,
            count: 1,
            size: 2,
            index: 2
        }
    );
    let insns = parse_template(b"st4 {v19.s,v20.s,v21.s,v22.s}[0],[x0],#16").unwrap();
    assert_eq!(
        insns[0].operands[0],
        AsmOpndA64::VecListLane {
            first: 19,
            count: 4,
            size: 2,
            index: 0
        }
    );
    assert_eq!(insns[0].operands[2], AsmOpndA64::Imm(16));
    // `{%N.T}[i]` is the same list with the register named by an operand
    // reference; a bare `%N.T[i]` stays the umov/ins element view.
    let insns = parse_template(b"st1 {%0.d}[1], [%1]; umov %w2, %0.s[3]").unwrap();
    assert_eq!(
        insns[0].operands[0],
        AsmOpndA64::RefVecListLane {
            idx: 0,
            size: 3,
            index: Lane::At(1)
        }
    );
    assert_eq!(
        insns[1].operands[1],
        AsmOpndA64::RefVecElem {
            idx: 0,
            size: 2,
            index: Lane::At(3)
        }
    );
    // The lane may be an operand reference, bounded at emit time.
    let insns = parse_template(b"ld1 {%0.h}[%2], [%1]; dup %0.4s, %1.s[%c3]").unwrap();
    assert_eq!(
        insns[0].operands[0],
        AsmOpndA64::RefVecListLane {
            idx: 0,
            size: 1,
            index: Lane::Operand(2)
        }
    );
    assert_eq!(
        insns[1].operands[1],
        AsmOpndA64::RefVecElem {
            idx: 1,
            size: 2,
            index: Lane::Operand(3)
        }
    );
    assert!(parse_template(b"umov %w0, %1.s[4]").is_err());
}

#[test]
fn parse_msr_pstate_immediate() {
    // `msr <pstate>, #imm` is a constant instruction. A trailing `msr nzcv,
    // %0` stays a register move.
    let insns =
        parse_template(b"msr daifset, #15; msr daifclr, #2; msr spsel, #1; msr nzcv, %0").unwrap();
    let word = |i: usize| u32::from_le_bytes(insns[i].bytes.as_slice().try_into().unwrap());
    assert_eq!(word(0), 0xD503_4FDF); // msr daifset, #15
    assert_eq!(word(1), 0xD503_42FF); // msr daifclr, #2
    assert_eq!(word(2), 0xD500_41BF); // msr spsel, #1
    assert_eq!(insns[3].mnemonic, "msr"); // register move kept for the encoder
    assert!(matches!(insns[3].operands[0], AsmOpndA64::SysReg(_)));
    // A PSTATE field with a register operand is rejected.
    assert!(parse_template(b"msr daifset, x0").is_err());
    // The immediate must fit in four bits.
    assert!(parse_template(b"msr daifset, #16").is_err());
}

#[test]
fn parse_sys_op_operands() {
    // `dc`/`ic`/`tlbi` name an op (resolved to its base word) and take an
    // optional register, explicit or an operand reference.
    let insns = parse_template(b"dc cvac, x0; tlbi vmalle1; dc civac, %0").unwrap();
    assert_eq!(insns[0].mnemonic, "dc");
    assert_eq!(insns[0].operands[0], AsmOpndA64::SysOp(0xD50B_7A20));
    assert_eq!(
        insns[0].operands[1],
        AsmOpndA64::Reg {
            num: 0,
            is64: true,
            sp: false
        }
    );
    assert_eq!(insns[1].operands, [AsmOpndA64::SysOp(0xD508_8700)]); // no register
    assert_eq!(insns[2].operands[0], AsmOpndA64::SysOp(0xD50B_7E20));
    assert!(matches!(
        insns[2].operands[1],
        AsmOpndA64::Ref { idx: 0, .. }
    ));
    // An unknown op and an over-long operand list are rejected.
    assert!(parse_template(b"dc frobnicate, x0").is_err());
    assert!(parse_template(b"tlbi vae1, x0, x1").is_err());
}

#[test]
fn sysreg_named_and_indexed_families() {
    // Fields whose `mrs x0, NAME`/`mrs x1, NAME`/`mrs x2, NAME` words,
    // assembled by clang, equal `0xD5200000 | field<<5 | Rt`.
    for (name, field) in [
        ("clidr_el1", 0xC801),        // mrs x0 -> 0xD5390020
        ("mdscr_el1", 0x8012),        // mrs x1 -> 0xD5300241
        ("id_aa64mmfr1_el1", 0xC039), // mrs x2 -> 0xD5380722
        ("osdlr_el1", 0x809C),        // mrs x0 -> 0xD5301380
        ("pmccntr_el0", 0xDCE8),      // mrs x1 -> 0xD53B9D01
        ("oslar_el1", 0x8084),        // msr x0 -> 0xD5101080
        ("id_aa64dfr0_el1", 0xC028),  // mrs x0 -> 0xD5380500
        ("pmccfiltr_el0", 0xDF7F),    // mrs x0 -> 0xD53BEFE0
        ("pmceid0_el0", 0xDCE6),      // mrs x0 -> 0xD53B9CC0
        ("pmceid1_el0", 0xDCE7),      // mrs x0 -> 0xD53B9CE0
        ("pmcntenclr_el0", 0xDCE2),   // mrs x0 -> 0xD53B9C40
        ("pmcntenset_el0", 0xDCE1),   // mrs x0 -> 0xD53B9C20
        ("pmcr_el0", 0xDCE0),         // mrs x0 -> 0xD53B9C00
        ("pmintenclr_el1", 0xC4F2),   // mrs x0 -> 0xD5389E40
        ("pmintenset_el1", 0xC4F1),   // mrs x0 -> 0xD5389E20
        ("pmovsclr_el0", 0xDCE3),     // mrs x0 -> 0xD53B9C60
        ("pmselr_el0", 0xDCE5),       // mrs x0 -> 0xD53B9CA0
        ("pmuserenr_el0", 0xDCF0),    // mrs x0 -> 0xD53B9E00
        // Debug breakpoint/watchpoint families, index in CRm (0 and 15).
        ("dbgbvr0_el1", 0x8004),
        ("dbgbvr15_el1", 0x807C),
        ("dbgbcr0_el1", 0x8005),
        ("dbgbcr15_el1", 0x807D),
        ("dbgwvr0_el1", 0x8006),
        ("dbgwcr15_el1", 0x807F),
        // Performance-monitor counters, index split CRm/op2 (0 and 30).
        ("pmevcntr0_el0", 0xDF40),
        ("pmevcntr30_el0", 0xDF5E),
        ("pmevtyper0_el0", 0xDF60),
        ("pmevtyper30_el0", 0xDF7E),
    ] {
        assert_eq!(sysreg_field(name), Some(field), "{name}");
        assert_eq!(sysreg_field(&name.to_ascii_uppercase()), Some(field));
    }
    // Out-of-range indices are not registers.
    assert_eq!(sysreg_field("dbgbvr16_el1"), None);
    assert_eq!(sysreg_field("pmevcntr31_el0"), None);
    // The generic S-form reaches op0 0/1 (mrs x0, s0_3_c1_c0_1 -> 0xD5231020).
    assert_eq!(sysreg_field("s0_3_c1_c0_1"), Some(0x1881));
    assert_eq!(sysreg_field("S0_3_C1_C0_1"), Some(0x1881));
}

#[test]
fn sysreg_and_sysop_tables_cover_the_architecture() {
    // Rows the generated tables add over the earlier hand-written set,
    // each at its encoding
    // (`mrs x0, NAME` = 0xD5200000 | field<<5, and a `sys` alias word =
    // 0xD5080000 | op1<<16 | CRn<<12 | CRm<<8 | op2<<5).
    for (name, field) in [
        ("id_aa64mmfr0_el1", 0xC038u16), // mrs x0 -> 0xD5380700
        ("spsel", 0xC210),               // mrs x1 -> 0xD5384201
        ("mdccint_el1", 0x8010),         // mrs x2 -> 0xD5300202
        ("cntvoff_el2", 0xE703),         // msr    <- 0xD51CE063
        ("vtcr_el2", 0xE10A),            // msr    <- 0xD51C2144
        ("spsr_und", 0xE21A),            // mrs x5 -> 0xD53C4345
        ("fpexc32_el2", 0xE298),         // mrs x6 -> 0xD53C5306
        ("vmpidr_el2", 0xE005),          // mrs x7 -> 0xD53C00A7
        ("dbgauthstatus_el1", 0x83F6),   // mrs x8 -> 0xD5307EC8
    ] {
        assert_eq!(sysreg_field(name), Some(field), "{name}");
        assert_eq!(
            sysreg_field(&name.to_ascii_uppercase()),
            Some(field),
            "{name}"
        );
    }
    // The TLBI range operations and the newer address-translation ops,
    // whose CRm is not the 8 the earlier `at` path assumed.
    for (mnem, op, word) in [
        ("tlbi", "rvale1is", 0xD50882A0u32), // tlbi rvale1is, x0
        ("tlbi", "rvae1is", 0xD5088220),
        ("tlbi", "vae2is", 0xD50C8320),
        ("at", "s1e1a", 0xD5087940),
        ("dc", "cigdvac", 0xD50B7EA0),
        ("ic", "ivau", 0xD50B7520),
    ] {
        assert_eq!(sysop_base(mnem, op), Some(word), "{mnem} {op}");
        assert_eq!(
            sysop_base(mnem, &op.to_ascii_uppercase()),
            Some(word),
            "{mnem} {op}"
        );
    }
    assert_eq!(sysop_base("tlbi", "not_an_op"), None);
    // A name that is both a PSTATE field and a system register takes the
    // immediate encoding only for the immediate form: `msr SPSel, #0` is
    // 0xD500409F, `msr SPSel, x0` is 0xD5184200.
    let insns = parse_template(b"msr spsel, #0; msr spsel, x0").unwrap();
    assert_eq!(insns[0].bytes, 0xD500_40BFu32.to_le_bytes());
    assert_eq!(insns[1].mnemonic, "msr");
    assert_eq!(insns[1].operands[0], AsmOpndA64::SysReg(0xC210));
}

#[test]
fn generated_name_tables_are_sorted() {
    // The lookups binary-search these; the generator emits them sorted.
    use super::super::sysreg_a64_table as t;
    for (what, rows) in [
        ("SYSREGS", t::SYSREGS),
        ("DC_OPS", t::DC_OPS),
        ("IC_OPS", t::IC_OPS),
        ("AT_OPS", t::AT_OPS),
        ("TLBI_OPS", t::TLBI_OPS),
    ] {
        assert!(
            rows.windows(2).all(|w| w[0].0 < w[1].0),
            "{what} not sorted"
        );
        assert!(
            rows.iter().all(|&(n, _)| n
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')),
            "{what} holds a name the case-insensitive lookup cannot match"
        );
    }
}

#[test]
fn shift_and_immediate_accept_the_alternate_spellings() {
    // `#` is optional on a shift amount, and an immediate is a
    // constant expression, not just a literal.
    let insns = parse_template(b"add x0, x0, #0, lsl 12; add x1, x1, #(1 << 16)").unwrap();
    assert_eq!(insns[0].operands[3], AsmOpndA64::Lsl(12));
    assert_eq!(insns[1].operands[2], AsmOpndA64::Imm(1 << 16));
    let insns = parse_template(b"eor x0, x1, x2, ror 16; lsr x3, x4, 5").unwrap();
    assert_eq!(
        insns[0].operands[3],
        AsmOpndA64::Shift {
            kind: 3,
            amount: 16
        }
    );
    assert_eq!(insns[1].operands[2], AsmOpndA64::Imm(5));
    // A non-constant shift is still rejected.
    assert!(parse_template(b"add x0, x0, #0, lsl foo").is_err());
}

#[test]
fn parse_at_and_sys_operands() {
    // `at <op>, Xt` and the generic `sys #op1, cN, cM, #op2{, Xt}` build the
    // same base word (Rt folded by the encoder).
    // `at s1e1r, x0` -> 0xD5087800; `sys #3, c7, c10, #1, x0` -> 0xD50B7A20.
    let insns =
        parse_template(b"at s1e1r, %0; at s1e3r, x1; sys #3, c7, c10, #1, %0; sys 0, c7, c6, 1")
            .unwrap();
    assert_eq!(insns[0].mnemonic, "at");
    assert_eq!(insns[0].operands[0], AsmOpndA64::SysOp(0xD508_7800));
    assert!(matches!(
        insns[0].operands[1],
        AsmOpndA64::Ref { idx: 0, .. }
    ));
    assert_eq!(insns[1].operands[0], AsmOpndA64::SysOp(0xD50E_7800));
    assert_eq!(insns[2].mnemonic, "sys");
    assert_eq!(insns[2].operands[0], AsmOpndA64::SysOp(0xD50B_7A20));
    assert!(matches!(
        insns[2].operands[1],
        AsmOpndA64::Ref { idx: 0, .. }
    ));
    // Bare (no `#`) immediates accepted; a missing register leaves op only.
    assert_eq!(insns[3].operands, [AsmOpndA64::SysOp(0xD508_7620)]);
    // Malformed operands are rejected.
    assert!(parse_template(b"at bogus, x0").is_err());
    assert!(parse_template(b"sys #3, x7, c10, #1").is_err());
    assert!(parse_template(b"sys #3, c7, c10").is_err());
}

#[test]
fn parse_conditional_aliases() {
    // cinc/cinv/cneg Xd, Xn, cond expand to csinc/csinv/csneg Xd, Xn, Xn,
    // invert(cond) -- the same source register twice, the condition inverted.
    let insns = parse_template(b"cinc x0, x1, eq; cinv x2, x3, lt; cneg x4, x5, ne").unwrap();
    assert_eq!(insns[0].mnemonic, "csinc");
    assert_eq!(
        insns[0].operands,
        [
            AsmOpndA64::Reg {
                num: 0,
                is64: true,
                sp: false
            },
            AsmOpndA64::Reg {
                num: 1,
                is64: true,
                sp: false
            },
            AsmOpndA64::Reg {
                num: 1,
                is64: true,
                sp: false
            },
            AsmOpndA64::Cond(1), // ne == invert(eq)
        ]
    );
    assert_eq!(insns[1].mnemonic, "csinv");
    assert!(matches!(insns[1].operands[3], AsmOpndA64::Cond(10))); // ge == invert(lt)
    assert_eq!(insns[2].mnemonic, "csneg");
    assert!(matches!(insns[2].operands[3], AsmOpndA64::Cond(0))); // eq == invert(ne)
    // al/nv have no inverse.
    assert!(parse_template(b"cinc x0, x1, al").is_err());
}

#[test]
fn mnemonics_registers_and_keywords_read_in_either_case() {
    // Mnemonics, register names, arrangements, lane letters and shift /
    // extend keywords read in either case.
    let parsed = |t: &str| {
        (parse_template(t.as_bytes()).unwrap().into_iter())
            .map(|i| (i.mnemonic, i.operands))
            .collect::<Vec<_>>()
    };
    for (upper, lower) in [
        ("MOV X0, X1", "mov x0, x1"),
        ("rev64 v16.4S, v16.4S", "rev64 v16.4s, v16.4s"),
        ("MOV V0.16B, v17.16b", "mov v0.16b, v17.16b"),
        ("ld1 {V0.16B-V3.16B}, [X0]", "ld1 {v0.16b-v3.16b}, [x0]"),
        ("ins V0.S[1], W1", "ins v0.s[1], w1"),
        ("ld1 {v0.S}[1], [x0]", "ld1 {v0.s}[1], [x0]"),
        ("ldr w0, [x1, W2, UXTW #2]", "ldr w0, [x1, w2, uxtw #2]"),
        ("add x0, x1, X2, LSL #3", "add x0, x1, x2, lsl #3"),
        ("fadd S0, S1, S2", "fadd s0, s1, s2"),
        ("LDR Q0, [SP]", "ldr q0, [sp]"),
    ] {
        assert_eq!(parsed(upper), parsed(lower), "{upper}");
    }
    // A symbol spelled from a keyword or a register name keeps its own.
    for name in ["Lsl_tab", "Uxtw4", "X0_base"] {
        let insns = parse_template(format!("adrp x0, {name}").as_bytes()).unwrap();
        assert!(
            matches!(&insns[0].operands[1], AsmOpndA64::Sym { expr, .. } if expr == name),
            "{name}: {:?}",
            insns[0].operands[1]
        );
    }
}

#[test]
fn parse_condition_operand() {
    assert_eq!(cond_code("lt"), Some(11));
    assert_eq!(cond_code("hs"), Some(2)); // alias of cs
    assert_eq!(cond_code("NE"), Some(1));
    assert_eq!(cond_code("xyz"), None);
    let insns = parse_template(b"csel %0, %1, %2, ne").unwrap();
    assert_eq!(insns[0].mnemonic, "csel");
    assert_eq!(insns[0].operands[3], AsmOpndA64::Cond(1));
}

#[test]
fn parse_local_labels() {
    // A definition alone, one prefixing an instruction, and both reference
    // directions.
    let insns = parse_template(b"1:\n\tsub %0, %0, #1\n2: cbnz %0, 1b\n\tb 2f").unwrap();
    assert_eq!(insns[0].label_def, Some(1));
    assert_eq!(insns[1].mnemonic, "sub");
    assert_eq!(insns[2].label_def, Some(2));
    assert_eq!(insns[3].mnemonic, "cbnz");
    assert_eq!(
        insns[3].operands[1],
        AsmOpndA64::Label {
            num: 1,
            forward: false
        }
    );
    assert_eq!(insns[4].mnemonic, "b");
    assert_eq!(
        insns[4].operands[0],
        AsmOpndA64::Label {
            num: 2,
            forward: true
        }
    );
}

#[test]
fn parse_named_labels() {
    use crate::badc_codegen::asm::NAMED_LABEL_BASE;
    // A name interns in definition order; a branch to one resolves to the
    // template label, not to a symbol. Two definitions may share a line,
    // and a spelling that collides with a mnemonic is still a label.
    let insns = parse_template(b"lp: nop\n\tb lp\n\ta: nop: nop\n\tcbz %0, nop").unwrap();
    assert_eq!(insns[0].label_def, Some(NAMED_LABEL_BASE));
    assert_eq!(insns[1].mnemonic, "nop");
    assert_eq!(insns[2].mnemonic, "b");
    assert_eq!(insns[2].sym_target, None);
    assert_eq!(
        insns[2].operands[0],
        AsmOpndA64::Label {
            num: NAMED_LABEL_BASE,
            forward: false
        }
    );
    assert_eq!(insns[3].label_def, Some(NAMED_LABEL_BASE + 1));
    assert_eq!(insns[4].label_def, Some(NAMED_LABEL_BASE + 2));
    assert_eq!(
        insns[6].operands[1],
        AsmOpndA64::Label {
            num: NAMED_LABEL_BASE + 2,
            forward: false
        }
    );
    // A name the template does not define stays a symbol branch.
    let insns = parse_template(b"b schedule").unwrap();
    assert_eq!(insns[0].sym_target.as_deref(), Some("schedule"));
}

#[test]
fn parse_rejects_a_duplicate_named_label() {
    // A second definition of a name is an error; a numeric local may
    // repeat, and each reference binds by direction.
    let err = parse_template(b"dup:\n\tnop\n\tdup:\n\tnop").unwrap_err();
    assert!(err.contains("`dup` is already defined"), "{err}");
    parse_template(b"1:\n\tnop\n\t1:\n\tb 1b").unwrap();
}

#[test]
fn parse_goto_label_reference() {
    let insns = parse_template(b"cbnz %w0, %l1").unwrap();
    assert_eq!(insns[0].mnemonic, "cbnz");
    assert_eq!(insns[0].operands[1], AsmOpndA64::GotoLabel(1));
}

#[test]
fn assign_mem_base_operands() {
    use crate::badc_codegen::ir::{AsmConstraint as C, AsmOperand};
    let op = |constraint, is_output, is_rw| AsmOperand {
        constraint,
        is_output,
        is_rw,
        width: 4,
        seg: crate::badc_codegen::ir::AsmSeg::None,
        static_arg: false,
        value: false,
        volatile_object: false,
        early_clobber: false,
        fp_regs: 0,
    };
    // The LL/SC operand shape `=&r, =&r, +Q, r`: the `Q` operand takes a
    // pool register for its address, like `m`.
    let ops = [
        op(C::Reg, true, false),
        op(C::Reg, true, false),
        op(C::MemBase, true, true),
        op(C::Reg, false, false),
    ];
    assert_eq!(
        assign_operand_regs(&ops, 0, 0, (0, 0), 0xffff, &|_| None).unwrap(),
        [Some(0), Some(1), Some(2), Some(3)]
    );
}

#[test]
fn assign_honors_fixed_registers() {
    use crate::badc_codegen::ir::{AsmConstraint, AsmOperand};
    let op = |constraint, is_output| AsmOperand {
        constraint,
        is_output,
        is_rw: false,
        width: 8,
        seg: crate::badc_codegen::ir::AsmSeg::None,
        static_arg: false,
        value: false,
        volatile_object: false,
        early_clobber: false,
        fp_regs: 0,
    };
    // A register-asm operand keeps its register; the pool operand
    // avoids it.
    let ops = [
        op(AsmConstraint::Fixed(9), false),
        op(AsmConstraint::Reg, false),
    ];
    let assigned = assign_operand_regs(&ops, 0, 0, (0, 0), 0xffff, &|_| None).unwrap();
    assert_eq!(assigned[0], Some(9));
    assert_ne!(assigned[1], Some(9));
    // An output and an input pinned to one register share it: the
    // register carries the input value in and the output value out.
    let pair = [
        op(AsmConstraint::Fixed(0), true),
        op(AsmConstraint::Fixed(0), false),
    ];
    assert_eq!(
        assign_operand_regs(&pair, 0, 0, (0, 0), 0xffff, &|_| None).unwrap(),
        [Some(0), Some(0)]
    );
    // x16/x17 (emit scratch) and beyond are rejected.
    let hi = [op(AsmConstraint::Fixed(16), false)];
    assert!(assign_operand_regs(&hi, 0, 0, (0, 0), 0xffff, &|_| None).is_err());
}

/// SIMD operands take v0..v15, `y` within v0..v7 and `x` within v0..v15,
/// the narrower classes first; a clobbered register is skipped.
#[test]
fn assign_simd_operands_honor_their_class() {
    use crate::badc_codegen::ir::{AsmConstraint, AsmOperand};
    let op = |fp_regs| AsmOperand {
        constraint: AsmConstraint::Fp,
        is_output: false,
        is_rw: false,
        width: 16,
        seg: crate::badc_codegen::ir::AsmSeg::None,
        static_arg: false,
        value: false,
        volatile_object: false,
        early_clobber: false,
        fp_regs,
    };
    let nine = [op(0xffff); 9];
    let got = assign_operand_regs(&nine, 0, 0, (0, 0), 0xffff, &|_| None).unwrap();
    assert_eq!(got, (0..9).map(Some).collect::<Vec<_>>());
    let mut mixed = [op(0); 9];
    mixed[8] = op(0xff);
    let got = assign_operand_regs(&mixed, 0, 0xfe, (0, 0), 0xffff, &|_| None).unwrap();
    assert_eq!(got[8], Some(0));
    assert_eq!(got[0], Some(8));
    assert!(assign_operand_regs(&[op(0); 17], 0, 0, (0, 0), 0xffff, &|_| None).is_err());
    assert!(assign_operand_regs(&[op(0xff); 9], 0, 0, (0, 0), 0xffff, &|_| None).is_err());
    let mut named = [op(0); 3];
    named[2] = op(1 << 3);
    let got = assign_operand_regs(&named, 0, 0, (0, 0), 0xffff, &|_| None).unwrap();
    assert_eq!(got, [Some(0), Some(1), Some(3)]);
    assert!(assign_operand_regs(&named, 0, 1 << 3, (0, 0), 0xffff, &|_| None).is_err());
}

/// The registers of an ABI are overwritten when the inputs were read.
#[test]
fn an_input_can_have_a_register_that_is_overwritten_late() {
    use crate::badc_codegen::ir::{AsmConstraint as C, AsmOperand};
    let op = |constraint, is_output, fp_regs| AsmOperand {
        constraint,
        is_output,
        is_rw: false,
        width: 8,
        seg: crate::badc_codegen::ir::AsmSeg::None,
        static_arg: false,
        value: false,
        volatile_object: false,
        early_clobber: false,
        fp_regs,
    };
    let assign = |ops: &[AsmOperand], late| {
        assign_operand_regs(ops, 0x4003_ffff, u32::MAX, late, 0xffff, &|_| None)
    };
    let all = (0x4003_ffff, u32::MAX);
    let vectors = [
        op(C::Fp, false, 0),
        op(C::Fp, false, 1 << 15),
        op(C::Fp, false, 0xff),
    ];
    assert_eq!(
        assign(&vectors, all).unwrap(),
        [Some(14), Some(15), Some(7)]
    );
    assert!(assign(&vectors, (0, 0)).is_err());
    assert!(assign(&[op(C::Fp, true, 0)], all).is_err());
    // Those that keep their values come first, and an operand has a named one for itself.
    let mut ten = [op(C::Reg, false, 0); 11];
    ten[10] = op(C::Fixed(15), false, 0);
    let got = assign(&ten, all).unwrap();
    assert_eq!(got[..9], (20..29).map(Some).collect::<Vec<_>>());
    assert_eq!(got[9..], [Some(14), Some(15)]);
}
