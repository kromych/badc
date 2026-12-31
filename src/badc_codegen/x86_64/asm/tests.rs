use super::*;

fn enc(m: Mnemonic, suffix: Option<AsmRegSize>, ops: &[Concrete]) -> Vec<u8> {
    let mut c = Vec::new();
    encode(&mut c, 8, m, suffix, ops).unwrap();
    c
}

fn raw(tmpl: &[u8]) -> Vec<u8> {
    // Concatenate the bytes of every piece; `;`-separated hex bytes parse
    // as one raw-byte piece each.
    let mut out = Vec::new();
    for i in parse_template(tmpl).unwrap() {
        assert_eq!(i.mnemonic, Mnemonic::RawBytes);
        out.extend_from_slice(&i.bytes);
    }
    out
}

/// Parse a template of explicit-operand instructions (no `%N` refs),
/// resolve them the way the emitter does (memory width from the suffix,
/// else a GP register operand, else the default width of an unsized
/// operand), and encode. For templates whose expected bytes are byte-verified against
/// clang.
pub(super) fn asm_bytes(tmpl: &[u8]) -> Vec<u8> {
    mode_asm_bytes(super::super::table::Mode::Bits64, tmpl).unwrap()
}

/// As [`asm_bytes`], encoded in `mode`, returning the encode error.
pub(super) fn mode_asm_bytes(
    mode: super::super::table::Mode,
    tmpl: &[u8],
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for insn in parse_template(tmpl).unwrap() {
        let mem_size = insn.suffix.or_else(|| {
            insn.operands.iter().find_map(|o| match *o {
                AsmOpnd::HighReg(_) => Some(AsmRegSize::Byte),
                AsmOpnd::Reg { reg, size } if reg < 16 => Some(size),
                _ => None,
            })
        });
        let default_size = table_name(insn.mnemonic)
            .and_then(|name| super::super::table::unsized_memory_width(name, mode))
            .map_or(
                AsmRegSize::from_width(mode.stack_opsize()),
                AsmRegSize::from_width,
            );
        let reg_of = |b: AsmMemBase| match b {
            AsmMemBase::Reg { num, .. } => num,
            AsmMemBase::Ref { .. } | AsmMemBase::VectorRef { .. } => {
                panic!("explicit-register template expected")
            }
        };
        let ops: Vec<Concrete> = insn
            .operands
            .iter()
            .map(|o| match *o {
                AsmOpnd::Reg { reg, size } => Ok(Concrete::Reg { reg, size }),
                AsmOpnd::Imm(v) => Ok(Concrete::Imm(v)),
                AsmOpnd::Mem {
                    base,
                    index,
                    scale,
                    disp,
                } => Ok(Concrete::Mem {
                    base: reg_of(base),
                    index: index.map(reg_of),
                    scale,
                    disp,
                    size: mem_size.unwrap_or(default_size),
                }),
                AsmOpnd::AbsMem { disp, .. } => {
                    abs_operand(mode, insn.mnemonic, disp, mem_size.unwrap_or(default_size))
                }
                other => panic!("unexpected operand {other:?}"),
            })
            .collect::<Result<_, _>>()?;
        let at = out.len();
        if let Some(seg) = insn.seg {
            out.push(seg);
        }
        encode_in(
            &mut out,
            mode,
            addr_size(&insn, mode),
            insn.mnemonic,
            insn.suffix,
            &ops,
        )?;
        if let Some(rex) = insn.rex {
            splice_rex(&mut out, at, rex).unwrap();
        }
    }
    Ok(out)
}

/// One operandless template encoded in `mode`, for the forms whose width
/// the mnemonic spells and the mode's default decides.
fn nullary_bytes(mode: super::super::table::Mode, tmpl: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for insn in parse_template(tmpl).unwrap() {
        let ops: Vec<Concrete> = insn
            .operands
            .iter()
            .map(|o| match *o {
                AsmOpnd::Reg { reg, size } => Concrete::Reg { reg, size },
                other => panic!("unexpected operand {other:?}"),
            })
            .collect();
        encode_in(
            &mut out,
            mode,
            mode.addrsize(),
            insn.mnemonic,
            insn.suffix,
            &ops,
        )
        .unwrap();
    }
    out
}

/// The forms whose operand size the mnemonic spells and the mode's default
/// decides: the flag and general-register stack pushes, the interrupt and
/// far returns, and the segment-register pushes.
#[test]
fn mode_dependent_nullary_forms_assemble() {
    use super::super::table::Mode::{Bits16, Bits32, Bits64};
    #[rustfmt::skip]
    let cases: &[(super::super::table::Mode, &[u8], &[u8])] = &[
        (Bits16, b"pushf",       &[0x9C]),
        (Bits16, b"pushfw",      &[0x9C]),
        (Bits16, b"pushfl",      &[0x66, 0x9C]),
        (Bits16, b"popf",        &[0x9D]),
        (Bits16, b"popfl",       &[0x66, 0x9D]),
        (Bits16, b"pusha",       &[0x60]),
        (Bits16, b"pushal",      &[0x66, 0x60]),
        (Bits16, b"popal",       &[0x66, 0x61]),
        (Bits16, b"iret",        &[0xCF]),
        (Bits16, b"iretw",       &[0xCF]),
        (Bits16, b"iretl",       &[0x66, 0xCF]),
        (Bits16, b"lret",        &[0xCB]),
        (Bits16, b"lretl",       &[0x66, 0xCB]),
        (Bits16, b"pushw %%ds",  &[0x1E]),
        (Bits16, b"popw %%ds",   &[0x1F]),
        (Bits16, b"popw %%es",   &[0x07]),
        (Bits16, b"pushw %%fs",  &[0x0F, 0xA0]),
        (Bits32, b"pushf",       &[0x9C]),
        (Bits32, b"pushfl",      &[0x9C]),
        (Bits32, b"pushfw",      &[0x66, 0x9C]),
        (Bits32, b"pushal",      &[0x60]),
        (Bits32, b"iret",        &[0xCF]),
        (Bits32, b"iretw",       &[0x66, 0xCF]),
        (Bits32, b"lret",        &[0xCB]),
        (Bits32, b"lretw",       &[0x66, 0xCB]),
        (Bits64, b"pushf",       &[0x9C]),
        (Bits64, b"pushfq",      &[0x9C]),
        (Bits64, b"pushfw",      &[0x66, 0x9C]),
        (Bits64, b"iret",        &[0xCF]),
        (Bits64, b"iretq",       &[0x48, 0xCF]),
        (Bits64, b"iretw",       &[0x66, 0xCF]),
        (Bits64, b"lretq",       &[0x48, 0xCB]),
        (Bits64, b"pushw %%fs",  &[0x66, 0x0F, 0xA0]),
        (Bits64, b"pushq %%fs",  &[0x0F, 0xA0]),
        (Bits32, b"pushw %%fs",  &[0x66, 0x0F, 0xA0]),
        (Bits32, b"pushl %%fs",  &[0x0F, 0xA0]),
        (Bits32, b"pushw %%ds",  &[0x66, 0x1E]),
        (Bits32, b"pushl %%ds",  &[0x1E]),
        (Bits16, b"retf",        &[0xCB]),
        (Bits16, b"retfl",       &[0x66, 0xCB]),
        (Bits64, b"retf",        &[0xCB]),
        (Bits64, b"retfq",       &[0x48, 0xCB]),
        (Bits16, b"data32",      &[0x66]),
        (Bits16, b"addr32",      &[0x67]),
        (Bits32, b"data16",      &[0x66]),
        (Bits32, b"addr16",      &[0x67]),
        (Bits64, b"data16",      &[0x66]),
        (Bits64, b"addr32",      &[0x67]),
    ];
    for (mode, tmpl, want) in cases {
        let got = nullary_bytes(*mode, tmpl);
        assert_eq!(
            got.as_slice(),
            *want,
            "{mode:?} {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
    // `push %ds` has no long-mode encoding, and `pop %cs` none at all.
    let ds = [Concrete::Reg {
        reg: SEG_BASE + 3,
        size: AsmRegSize::Word,
    }];
    let cs = [Concrete::Reg {
        reg: SEG_BASE + 1,
        size: AsmRegSize::Word,
    }];
    let mut out = Vec::new();
    assert!(
        encode_in(
            &mut out,
            super::super::table::Mode::Bits64,
            8,
            Mnemonic::Table("push"),
            Some(AsmRegSize::Word),
            &ds
        )
        .is_err()
    );
    assert!(
        encode_in(
            &mut out,
            super::super::table::Mode::Bits16,
            2,
            Mnemonic::Table("pop"),
            Some(AsmRegSize::Word),
            &cs
        )
        .is_err()
    );
}

/// The stack-adjusting returns (`ret $imm` C2 iw, `lret` / `retf` `$imm`
/// CA iw) and the bespoke single-memory-operand forms over an absolute
/// address.
/// `xlat` reads the byte at rBX + AL (SDM, XLAT). Its operand, when
/// written, is that table: the base register's width is the address
/// size and its segment the override, as for a string primitive.
#[test]
fn xlat_takes_its_table_as_an_operand() {
    use super::super::table::Mode::{Bits16, Bits32, Bits64};
    let cases: &[(super::super::table::Mode, &[u8], &[u8])] = &[
        (Bits64, b"xlat", &[0xD7]),
        (Bits64, b"xlatb", &[0xD7]),
        (Bits64, b"xlat (%%rbx)", &[0xD7]),
        (Bits64, b"xlatb (%%ebx)", &[0x67, 0xD7]),
        (Bits64, b"xlat %%ds:(%%rbx)", &[0x3E, 0xD7]),
        (Bits64, b"xlat %%es:(%%rbx)", &[0x26, 0xD7]),
        (Bits32, b"xlat (%%ebx)", &[0xD7]),
        (Bits32, b"xlat (%%bx)", &[0x67, 0xD7]),
        (Bits16, b"xlat (%%bx)", &[0xD7]),
        (Bits16, b"xlat %%cs:(%%ebx)", &[0x2E, 0x67, 0xD7]),
    ];
    for (mode, tmpl, want) in cases {
        let got = mode_asm_bytes(*mode, tmpl).unwrap();
        let text = core::str::from_utf8(tmpl).unwrap();
        assert_eq!(got.as_slice(), *want, "{mode:?} {text}");
    }
}

#[test]
fn ret_imm_and_absolute_memory_forms_assemble() {
    use super::super::table::Mode::{Bits16, Bits32, Bits64};
    #[rustfmt::skip]
    let cases: &[(super::super::table::Mode, &[u8], &[u8])] = &[
        (Bits64, b"ret $8",            &[0xC2, 0x08, 0x00]),
        (Bits64, b"retw $8",           &[0x66, 0xC2, 0x08, 0x00]),
        (Bits64, b"retq $8",           &[0xC2, 0x08, 0x00]),
        (Bits64, b"ret $-2",           &[0xC2, 0xFE, 0xFF]),
        (Bits64, b"ret $65535",        &[0xC2, 0xFF, 0xFF]),
        (Bits64, b"lret $8",           &[0xCA, 0x08, 0x00]),
        (Bits64, b"lretw $8",          &[0x66, 0xCA, 0x08, 0x00]),
        (Bits64, b"lretl $8",          &[0xCA, 0x08, 0x00]),
        (Bits64, b"lretq $8",          &[0x48, 0xCA, 0x08, 0x00]),
        (Bits64, b"retf $8",           &[0xCA, 0x08, 0x00]),
        (Bits16, b"ret $2",            &[0xC2, 0x02, 0x00]),
        (Bits16, b"retl $2",           &[0x66, 0xC2, 0x02, 0x00]),
        (Bits16, b"lret $2",           &[0xCA, 0x02, 0x00]),
        (Bits16, b"lretw $2",          &[0xCA, 0x02, 0x00]),
        (Bits16, b"lretl $2",          &[0x66, 0xCA, 0x02, 0x00]),
        (Bits32, b"ret $2",            &[0xC2, 0x02, 0x00]),
        (Bits32, b"retw $2",           &[0x66, 0xC2, 0x02, 0x00]),
        (Bits32, b"lret $2",           &[0xCA, 0x02, 0x00]),
        (Bits32, b"lretw $2",          &[0x66, 0xCA, 0x02, 0x00]),
        (Bits16, b"ljmp *0x1234",      &[0xFF, 0x2E, 0x34, 0x12]),
        (Bits16, b"ljmpw *0x1234",     &[0xFF, 0x2E, 0x34, 0x12]),
        (Bits16, b"ljmpl *0x1234",     &[0x66, 0xFF, 0x2E, 0x34, 0x12]),
        (Bits16, b"lcall *0x1234",     &[0xFF, 0x1E, 0x34, 0x12]),
        (Bits32, b"ljmp *0x1234",      &[0xFF, 0x2D, 0x34, 0x12, 0x00, 0x00]),
        (Bits64, b"ljmp *0x1234",      &[0xFF, 0x2C, 0x25, 0x34, 0x12, 0x00, 0x00]),
        (Bits64, b"lcall *0x1234",     &[0xFF, 0x1C, 0x25, 0x34, 0x12, 0x00, 0x00]),
        (Bits16, b"fnstcw 0x469",      &[0xD9, 0x3E, 0x69, 0x04]),
        (Bits16, b"fnstsw 0x469",      &[0xDD, 0x3E, 0x69, 0x04]),
        (Bits16, b"fldl 0x1234",       &[0xDD, 0x06, 0x34, 0x12]),
        (Bits32, b"fnstcw 0x469",      &[0xD9, 0x3D, 0x69, 0x04, 0x00, 0x00]),
        (Bits32, b"ldmxcsr 0x1234",    &[0x0F, 0xAE, 0x15, 0x34, 0x12, 0x00, 0x00]),
        (Bits64, b"fnstcw 0x469",      &[0xD9, 0x3C, 0x25, 0x69, 0x04, 0x00, 0x00]),
        (Bits64, b"fldl 0x1234",       &[0xDD, 0x04, 0x25, 0x34, 0x12, 0x00, 0x00]),
        (Bits64, b"fstpl 0x1234",      &[0xDD, 0x1C, 0x25, 0x34, 0x12, 0x00, 0x00]),
        (Bits64, b"ldmxcsr 0x1234",    &[0x0F, 0xAE, 0x14, 0x25, 0x34, 0x12, 0x00, 0x00]),
        (Bits64, b"stmxcsr 0x1234",    &[0x0F, 0xAE, 0x1C, 0x25, 0x34, 0x12, 0x00, 0x00]),
        (Bits64, b"cmpxchg16b 0x1234", &[0x48, 0x0F, 0xC7, 0x0C, 0x25, 0x34, 0x12, 0x00, 0x00]),
        (Bits64, b"invpcid 0x1234, %%rax",
                 &[0x66, 0x0F, 0x38, 0x82, 0x04, 0x25, 0x34, 0x12, 0x00, 0x00]),
    ];
    for (mode, tmpl, want) in cases {
        let got = mode_asm_bytes(*mode, tmpl).unwrap();
        assert_eq!(
            got.as_slice(),
            *want,
            "{mode:?} {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
    // The 16-bit immediate field bounds the value;
    // the other sized-nullary forms take no operands at all.
    for (mode, tmpl) in [
        (Bits64, b"ret $65536".as_slice()),
        (Bits64, b"lret $65536"),
        (Bits64, b"iret $8"),
        (Bits64, b"pushf $8"),
    ] {
        assert!(mode_asm_bytes(mode, tmpl).is_err(), "{tmpl:?}");
    }
}

/// The WAITPKG and SVM system forms. `umonitor` takes its address in a
/// register whose width is the address size, so the mode's other width
/// takes 0x67 ahead of the F3; `skinit` and the VMCB ops take their
/// implicit register spelled or not.
#[test]
fn waitpkg_and_svm_forms_assemble() {
    use super::super::table::Mode::{Bits16, Bits32, Bits64};
    #[rustfmt::skip]
    let cases: &[(super::super::table::Mode, &[u8], &[u8])] = &[
        (Bits64, b"umonitor %%rax",  &[0xF3, 0x0F, 0xAE, 0xF0]),
        (Bits64, b"umonitor %%eax",  &[0x67, 0xF3, 0x0F, 0xAE, 0xF0]),
        (Bits64, b"umonitor %%r10",  &[0xF3, 0x41, 0x0F, 0xAE, 0xF2]),
        (Bits64, b"umonitor %%r10d", &[0x67, 0xF3, 0x41, 0x0F, 0xAE, 0xF2]),
        (Bits32, b"umonitor %%eax",  &[0xF3, 0x0F, 0xAE, 0xF0]),
        (Bits32, b"umonitor %%ax",   &[0x67, 0xF3, 0x0F, 0xAE, 0xF0]),
        (Bits16, b"umonitor %%ax",   &[0xF3, 0x0F, 0xAE, 0xF0]),
        (Bits16, b"umonitor %%eax",  &[0x67, 0xF3, 0x0F, 0xAE, 0xF0]),
        (Bits64, b"skinit",          &[0x0F, 0x01, 0xDE]),
        (Bits64, b"skinit %%eax",    &[0x0F, 0x01, 0xDE]),
        (Bits32, b"skinit %%eax",    &[0x0F, 0x01, 0xDE]),
        (Bits64, b"umwait %%r9d",    &[0xF2, 0x41, 0x0F, 0xAE, 0xF1]),
        (Bits64, b"tpause %%ecx",    &[0x66, 0x0F, 0xAE, 0xF1]),
        (Bits64, b"invlpga %%rax, %%ecx", &[0x0F, 0x01, 0xDF]),
        (Bits64, b"vmrun %%rax",     &[0x0F, 0x01, 0xD8]),
        (Bits64, b"vmload %%rax",    &[0x0F, 0x01, 0xDA]),
        (Bits64, b"vmsave %%rax",    &[0x0F, 0x01, 0xDB]),
        (Bits64, b"stgi",            &[0x0F, 0x01, 0xDC]),
        (Bits64, b"clgi",            &[0x0F, 0x01, 0xDD]),
    ];
    for (mode, tmpl, want) in cases {
        let got = mode_asm_bytes(*mode, tmpl).unwrap();
        assert_eq!(
            got.as_slice(),
            *want,
            "{mode:?} {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
    // Long mode has no 16-bit addressing, and a 64-bit address needs
    // long mode.
    for (mode, tmpl) in [
        (Bits64, b"umonitor %%ax".as_slice()),
        (Bits32, b"umonitor %%rax"),
        (Bits64, b"umonitor %%xmm0"),
    ] {
        assert!(mode_asm_bytes(mode, tmpl).is_err(), "{tmpl:?}");
    }
}

/// `umwait` and `tpause` take their implicit `edx:eax` deadline spelled
/// after the register, encoded as the one-operand form, in both modes.
/// The register is any 32-bit GPR, and the deadline only `%edx, %eax`.
/// llvm-mc 22.1.8 refuses the three-operand spelling.
#[test]
fn waitpkg_deadline_operands_assemble() {
    use super::super::table::Mode::{Bits32, Bits64};
    for (insn, prefix) in [("umwait", 0xF2u8), ("tpause", 0x66)] {
        #[rustfmt::skip]
        let cases: &[(super::super::table::Mode, &str, &[u8])] = &[
            (Bits64, "%%ecx", &[prefix, 0x0F, 0xAE, 0xF1]),
            (Bits64, "%%ecx, %%edx, %%eax", &[prefix, 0x0F, 0xAE, 0xF1]),
            (Bits64, "%%r9d, %%edx, %%eax", &[prefix, 0x41, 0x0F, 0xAE, 0xF1]),
            (Bits64, "%%r15d, %%edx, %%eax", &[prefix, 0x41, 0x0F, 0xAE, 0xF7]),
            (Bits64, "%%edx, %%edx, %%eax", &[prefix, 0x0F, 0xAE, 0xF2]),
            (Bits64, "%%eax, %%edx, %%eax", &[prefix, 0x0F, 0xAE, 0xF0]),
            (Bits32, "%%ecx", &[prefix, 0x0F, 0xAE, 0xF1]),
            (Bits32, "%%ecx, %%edx, %%eax", &[prefix, 0x0F, 0xAE, 0xF1]),
            (Bits32, "%%edx, %%edx, %%eax", &[prefix, 0x0F, 0xAE, 0xF2]),
        ];
        for (mode, ops, want) in cases {
            let tmpl = alloc::format!("{insn} {ops}");
            let got = mode_asm_bytes(*mode, tmpl.as_bytes()).unwrap();
            assert_eq!(got.as_slice(), *want, "{mode:?} {tmpl}");
        }
        // A 64- or 16-bit register, a deadline in other registers, at
        // another width or in the other order, two operands, and in
        // 32-bit mode a register only long mode has.
        #[rustfmt::skip]
        let refused: &[(super::super::table::Mode, &str)] = &[
            (Bits64, "%%rcx"), (Bits64, "%%cx"), (Bits64, "%%r9"),
            (Bits64, "%%rcx, %%edx, %%eax"), (Bits64, "%%cx, %%edx, %%eax"),
            (Bits64, "%%ecx, %%rdx, %%rax"), (Bits64, "%%rcx, %%rdx, %%rax"),
            (Bits64, "%%ecx, %%dx, %%ax"), (Bits64, "%%ecx, %%eax, %%edx"),
            (Bits64, "%%ecx, %%edx, %%ebx"), (Bits64, "%%ecx, %%ebx, %%eax"),
            (Bits64, "%%ecx, %%edx"), (Bits64, "%%ecx, %%eax"),
            (Bits32, "%%r9d"), (Bits32, "%%cx"), (Bits32, "%%r9d, %%edx, %%eax"),
            (Bits32, "%%ecx, %%rdx, %%rax"), (Bits32, "%%ecx, %%eax, %%edx"),
        ];
        for (mode, ops) in refused {
            let tmpl = alloc::format!("{insn} {ops}");
            assert!(
                mode_asm_bytes(*mode, tmpl.as_bytes()).is_err(),
                "{mode:?} {tmpl}"
            );
        }
    }
}

#[test]
fn explicit_memory_operands() {
    // Every addressing shape: disp0 / disp8 / disp32, negative
    // displacements, and the rbp/r13 (no mod=00 form) and rsp/r12 (SIB)
    // corners. Expected bytes from `clang --target=x86_64-unknown-linux-gnu`.
    #[rustfmt::skip]
    let cases: &[(&[u8], &[u8])] = &[
        (b"mov %%rbx, (%%rdx)",      &[0x48, 0x89, 0x1a]),
        (b"mov %%rbp, 8(%%rdx)",     &[0x48, 0x89, 0x6a, 0x08]),
        (b"mov %%r12, 16(%%rdx)",    &[0x4c, 0x89, 0x62, 0x10]),
        (b"mov %%rsp, 24(%%rdx)",    &[0x48, 0x89, 0x62, 0x18]),
        (b"movq (%%rax), %%rbx",     &[0x48, 0x8b, 0x18]),
        (b"movq 72(%%rax), %%rsi",   &[0x48, 0x8b, 0x70, 0x48]),
        (b"mov %%rax, (%%rsp)",      &[0x48, 0x89, 0x04, 0x24]),
        (b"mov %%rax, 8(%%rsp)",     &[0x48, 0x89, 0x44, 0x24, 0x08]),
        (b"mov %%rax, (%%rbp)",      &[0x48, 0x89, 0x45, 0x00]),
        (b"mov %%rax, -16(%%rbp)",   &[0x48, 0x89, 0x45, 0xf0]),
        (b"mov %%rax, (%%r12)",      &[0x49, 0x89, 0x04, 0x24]),
        (b"mov %%rax, 8(%%r12)",     &[0x49, 0x89, 0x44, 0x24, 0x08]),
        (b"mov %%rax, (%%r13)",      &[0x49, 0x89, 0x45, 0x00]),
        (b"mov %%rax, -8(%%r13)",    &[0x49, 0x89, 0x45, 0xf8]),
        (b"mov %%rax, 127(%%rdx)",   &[0x48, 0x89, 0x42, 0x7f]),
        (b"mov %%rax, 128(%%rdx)",   &[0x48, 0x89, 0x82, 0x80, 0x00, 0x00, 0x00]),
        (b"mov %%rax, -128(%%rdx)",  &[0x48, 0x89, 0x42, 0x80]),
        (b"mov %%rax, -129(%%rdx)",  &[0x48, 0x89, 0x82, 0x7f, 0xff, 0xff, 0xff]),
        (b"mov %%rax, 4096(%%r15)",  &[0x49, 0x89, 0x87, 0x00, 0x10, 0x00, 0x00]),
        (b"movl %%ebx, 4(%%rdx)",    &[0x89, 0x5a, 0x04]),
        (b"movw %%ax, 2(%%rdx)",     &[0x66, 0x89, 0x42, 0x02]),
        (b"movb %%al, 1(%%rdx)",     &[0x88, 0x42, 0x01]),
        (b"movb %%al, 1(%%r13)",     &[0x41, 0x88, 0x45, 0x01]),
        (b"addq $7, 16(%%rdx)",      &[0x48, 0x83, 0x42, 0x10, 0x07]),
        (b"incq (%%r13)",            &[0x49, 0xff, 0x45, 0x00]),
        // Indirect branches through a register.
        (b"jmp *%%rdx",              &[0xff, 0xe2]),
        (b"jmp *%%r9",               &[0x41, 0xff, 0xe1]),
        (b"call *%%rax",             &[0xff, 0xd0]),
        // SSE moves / ops with a displaced memory operand (the bespoke
        // encode arms, not the table).
        (b"movdqa %%xmm1, 16(%%rdx)", &[0x66, 0x0f, 0x7f, 0x4a, 0x10]),
        (b"movdqa 32(%%rsp), %%xmm2", &[0x66, 0x0f, 0x6f, 0x54, 0x24, 0x20]),
        (b"movups %%xmm3, -16(%%rbp)", &[0x0f, 0x11, 0x5d, 0xf0]),
        (b"paddd 8(%%rcx), %%xmm5",  &[0x66, 0x0f, 0xfe, 0x69, 0x08]),
    ];
    for (tmpl, want) in cases {
        assert_eq!(
            asm_bytes(tmpl),
            *want,
            "template {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

#[test]
fn byte_word_imm_to_memory_alu() {
    // The 80 / 66 81 / 66 83 /digit immediate-to-memory family plus
    // mov (C6 / 66 C7) and test (F6 / 66 F7), with the access width
    // taken from the AT&T suffix or a register operand. Expected bytes
    // from `clang --target=x86_64-unknown-linux-gnu`.
    #[rustfmt::skip]
    let cases: &[(&[u8], &[u8])] = &[
        (b"addb $0x11, 16(%%rdx)",   &[0x80, 0x42, 0x10, 0x11]),
        (b"orb $0x22, (%%rdx)",      &[0x80, 0x0a, 0x22]),
        (b"adcb $0x33, (%%rdx)",     &[0x80, 0x12, 0x33]),
        (b"sbbb $0x44, (%%rdx)",     &[0x80, 0x1a, 0x44]),
        (b"andb $0x55, (%%rdx)",     &[0x80, 0x22, 0x55]),
        (b"subb $0x66, (%%rdx)",     &[0x80, 0x2a, 0x66]),
        (b"xorb $0x80, (%%rdx)",     &[0x80, 0x32, 0x80]),
        (b"cmpb $0x77, (%%rdx)",     &[0x80, 0x3a, 0x77]),
        (b"movb $0x42, (%%rdx)",     &[0xc6, 0x02, 0x42]),
        (b"testb $0x01, (%%rdx)",    &[0xf6, 0x02, 0x01]),
        (b"addw $0x1111, 16(%%rdx)", &[0x66, 0x81, 0x42, 0x10, 0x11, 0x11]),
        (b"orw $0x2222, (%%rdx)",    &[0x66, 0x81, 0x0a, 0x22, 0x22]),
        (b"adcw $0x3333, (%%rdx)",   &[0x66, 0x81, 0x12, 0x33, 0x33]),
        (b"sbbw $0x4444, (%%rdx)",   &[0x66, 0x81, 0x1a, 0x44, 0x44]),
        (b"andw $0x5555, (%%rdx)",   &[0x66, 0x81, 0x22, 0x55, 0x55]),
        (b"subw $0x6666, (%%rdx)",   &[0x66, 0x81, 0x2a, 0x66, 0x66]),
        (b"xorw $0x8000, (%%rdx)",   &[0x66, 0x81, 0x32, 0x00, 0x80]),
        (b"cmpw $0x7777, (%%rdx)",   &[0x66, 0x81, 0x3a, 0x77, 0x77]),
        (b"movw $0x4242, (%%rdx)",   &[0x66, 0xc7, 0x02, 0x42, 0x42]),
        (b"testw $0x0101, (%%rdx)",  &[0x66, 0xf7, 0x02, 0x01, 0x01]),
        // A small word immediate takes the 83 imms8 short form.
        (b"addw $8, (%%rdx)",        &[0x66, 0x83, 0x02, 0x08]),
        // REX.B bases (r13 forces disp8=0, r12 forces a SIB).
        (b"xorb $0x80, (%%r13)",     &[0x41, 0x80, 0x75, 0x00, 0x80]),
        (b"xorw $0x8000, 3(%%r12)",  &[0x66, 0x41, 0x81, 0x74, 0x24, 0x03, 0x00, 0x80]),
        // No suffix: a register operand fixes the access width.
        (b"xor %%bl, (%%rdx)",       &[0x30, 0x1a]),
        (b"xor %%cx, (%%rdx)",       &[0x66, 0x31, 0x0a]),
        // The same width selection drives the unary and shift groups.
        (b"notb (%%rdx)",            &[0xf6, 0x12]),
        (b"negb (%%rdx)",            &[0xf6, 0x1a]),
        (b"incb (%%rdx)",            &[0xfe, 0x02]),
        (b"decb (%%rdx)",            &[0xfe, 0x0a]),
        (b"shlb $3, (%%rdx)",        &[0xc0, 0x22, 0x03]),
        (b"shrw $3, (%%rdx)",        &[0x66, 0xc1, 0x2a, 0x03]),
        (b"notw (%%rdx)",            &[0x66, 0xf7, 0x12]),
        (b"incw (%%rdx)",            &[0x66, 0xff, 0x02]),
    ];
    for (tmpl, want) in cases {
        assert_eq!(
            asm_bytes(tmpl),
            *want,
            "template {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

#[test]
fn segment_and_sib_operands() {
    // Segment-override and scaled-index forms vs clang
    // (`clang --target=x86_64-unknown-linux-gnu`).
    #[rustfmt::skip]
    let cases: &[(&[u8], &[u8])] = &[
        // %%gs:disp absolute (mod=00 rm=100, SIB 0x25, disp32), the
        // seg prefix first (before 66 / REX).
        (b"movq %%gs:0x28, %%rax", &[0x65, 0x48, 0x8b, 0x04, 0x25, 0x28, 0x00, 0x00, 0x00]),
        (b"movl %%gs:0x10, %%ecx", &[0x65, 0x8b, 0x0c, 0x25, 0x10, 0x00, 0x00, 0x00]),
        (b"movq %%rbx, %%gs:0x28", &[0x65, 0x48, 0x89, 0x1c, 0x25, 0x28, 0x00, 0x00, 0x00]),
        (b"movq %%fs:0x0, %%r9",   &[0x64, 0x4c, 0x8b, 0x0c, 0x25, 0x00, 0x00, 0x00, 0x00]),
        (b"addq $1, %%gs:0x30",
         &[0x65, 0x48, 0x83, 0x04, 0x25, 0x30, 0x00, 0x00, 0x00, 0x01]),
        (b"movw %%gs:0x40, %%dx",  &[0x65, 0x66, 0x8b, 0x14, 0x25, 0x40, 0x00, 0x00, 0x00]),
        (b"movb %%gs:0x5, %%al",   &[0x65, 0x8a, 0x04, 0x25, 0x05, 0x00, 0x00, 0x00]),
        (b"movq %%gs:0x28, %%r12", &[0x65, 0x4c, 0x8b, 0x24, 0x25, 0x28, 0x00, 0x00, 0x00]),
        // Segment prefix on a based reference.
        (b"movq %%gs:8(%%rdx), %%rax", &[0x65, 0x48, 0x8b, 0x42, 0x08]),
        // SIB forms `disp(%%base, %%index, scale)` / `(%%base, %%index)`.
        (b"movq (%%rax,%%rbx,4), %%rcx",    &[0x48, 0x8b, 0x0c, 0x98]),
        (b"movq 8(%%rax,%%rbx,8), %%rcx",   &[0x48, 0x8b, 0x4c, 0xd8, 0x08]),
        (b"movl -4(%%r8,%%r9,2), %%edx",    &[0x43, 0x8b, 0x54, 0x48, 0xfc]),
        (b"movq (%%rax,%%rbx), %%rcx",      &[0x48, 0x8b, 0x0c, 0x18]),
        (b"leaq (%%rax,%%rbx,4), %%rcx",    &[0x48, 0x8d, 0x0c, 0x98]),
        (b"movq %%rcx, 16(%%rsp,%%rdx)",    &[0x48, 0x89, 0x4c, 0x14, 0x10]),
        (b"movb %%cl, 3(%%rbp,%%rdi,2)",    &[0x88, 0x4c, 0x7d, 0x03]),
    ];
    for (tmpl, want) in cases {
        assert_eq!(
            asm_bytes(tmpl),
            *want,
            "template {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

#[test]
fn const_modifier_refs() {
    // `%cN` / `%PN` parse to bare-constant operand references.
    let insns = parse_template(b"lea %P0, %%rax").unwrap();
    assert_eq!(
        insns[0].operands[0],
        AsmOpnd::RefConst {
            idx: 0,
            symbolic: true
        }
    );
    // A data directive referencing an operand defers to emit time,
    // carrying the directive width.
    let insns = parse_template(b".long %c0").unwrap();
    assert_eq!(insns[0].mnemonic, Mnemonic::Data(4));
    assert_eq!(
        insns[0].operands[0],
        AsmOpnd::RefConst {
            idx: 0,
            symbolic: false
        }
    );
    let insns = parse_template(b".quad %c1, 7").unwrap();
    assert_eq!(insns[0].mnemonic, Mnemonic::Data(8));
    assert_eq!(insns[0].operands[1], AsmOpnd::Imm(7));
    // A constant-only directive stays on the raw-byte path.
    let insns = parse_template(b".long 42").unwrap();
    assert_eq!(insns[0].mnemonic, Mnemonic::RawBytes);
}

/// `nop` with an operand is the multi-byte NOP at the operand's width.
#[test]
fn nop_with_an_operand_is_the_multi_byte_form() {
    assert_eq!(asm_bytes(b"nop"), [0x90]);
    assert_eq!(
        asm_bytes(b"nopw (%%rax,%%rax)"),
        [0x66, 0x0F, 0x1F, 0x04, 0x00]
    );
    assert_eq!(asm_bytes(b"nopl (%%rax)"), [0x0F, 0x1F, 0x00]);
    assert_eq!(
        asm_bytes(b"nopl 8(%%rax,%%rax,1)"),
        [0x0F, 0x1F, 0x44, 0x00, 0x08]
    );
    assert_eq!(asm_bytes(b"nopw %%ax"), [0x66, 0x0F, 0x1F, 0xC0]);
    assert_eq!(
        asm_bytes(b"nopq 8(%%rsp)"),
        [0x48, 0x0F, 0x1F, 0x44, 0x24, 0x08]
    );
}

#[test]
fn uniq_escape_and_labels() {
    // `%=` gets one number per parse, shared across the template; the
    // label definition and the `lea LABEL(%rip)` reference intern to the
    // same named-label id.
    let insns =
        parse_template(b"lea LJMPRET%=(%%rip), %%rcx\n\tmov %%rbx, (%%rdx)\n\tLJMPRET%=:\n\t")
            .unwrap();
    let AsmOpnd::LabelAddr { num, .. } = insns[0].operands[0] else {
        panic!("lea operand should be a label address");
    };
    assert!(num >= NAMED_LABEL_BASE);
    assert_eq!(insns[2].label_def, Some(num));
    // `.cfi_*` directives parse to nothing.
    let insns = parse_template(b".cfi_def_cfa %%rdx, 0\n\t.cfi_offset %%rbx, 0\n\tnop").unwrap();
    assert_eq!(insns.len(), 1);
    assert_eq!(insns[0].mnemonic, Mnemonic::Nop);
    // A jump to a named label parses as a label operand, not a symbol.
    let insns = parse_template(b"jmp done%=\n\tnop\n\tdone%=:").unwrap();
    assert!(insns[0].sym_exprs.is_empty());
    assert!(matches!(insns[0].operands[0], AsmOpnd::Label { .. }));
    // Numeric-label addresses take a direction suffix.
    let insns = parse_template(b"1:\n\tlea 1b(%%rip), %%rax").unwrap();
    assert!(matches!(
        insns[1].operands[0],
        AsmOpnd::LabelAddr {
            num: 1,
            forward: false
        }
    ));
}

#[test]
fn rip_relative_numeric_displacement() {
    // `disp(%%rip)` with a literal displacement is a self-relative address
    // (`lea 0(%%rip), %0`, the current address), distinct from the
    // `LABEL(%%rip)` label-address form. Zero, decimal, and hex
    // displacements parse; a bare `Nb`/`Nf` before `(%%rip)` stays a
    // numeric-label address.
    let insns = parse_template(b"lea 0(%%rip), %0").unwrap();
    assert_eq!(insns[0].operands[0], AsmOpnd::RipRel { disp: 0 });
    let insns = parse_template(b"movl 16(%%rip), %%eax").unwrap();
    assert_eq!(insns[0].operands[0], AsmOpnd::RipRel { disp: 16 });
    let insns = parse_template(b"lea 0x20(%%rip), %%rax").unwrap();
    assert_eq!(insns[0].operands[0], AsmOpnd::RipRel { disp: 0x20 });
    let insns = parse_template(b"1:\n\tlea 1b(%%rip), %%rax").unwrap();
    assert!(matches!(
        insns[1].operands[0],
        AsmOpnd::LabelAddr { num: 1, .. }
    ));
}

#[test]
fn port_dx_parenthesized() {
    // `(%dx)` names the variable I/O port, the same operand as bare
    // `%dx`; both `%%` and the basic-asm single-`%` spellings parse.
    // Encodings are the fixed EC..EF family (66-prefixed at word width).
    let dx = AsmOpnd::Reg {
        reg: 2,
        size: AsmRegSize::Word,
    };
    let insns = parse_template(b"inb (%%dx), %%al").unwrap();
    assert_eq!(insns[0].operands[0], dx);
    let insns = parse_template(b"outl %%eax, (%dx)").unwrap();
    assert_eq!(insns[0].operands[1], dx);
    let port = Concrete::Reg {
        reg: 2,
        size: AsmRegSize::Word,
    };
    let al = Concrete::Reg {
        reg: 0,
        size: AsmRegSize::Byte,
    };
    assert_eq!(
        enc(Mnemonic::In, Some(AsmRegSize::Byte), &[port, al]),
        [0xEC]
    );
    let ax = Concrete::Reg {
        reg: 0,
        size: AsmRegSize::Word,
    };
    assert_eq!(
        enc(Mnemonic::Out, Some(AsmRegSize::Word), &[ax, port]),
        [0x66, 0xEF]
    );
    // A suffix contradicting the accumulator is refused.
    assert!(
        encode(
            &mut Vec::new(),
            8,
            Mnemonic::Out,
            Some(AsmRegSize::Word),
            &[al, port]
        )
        .is_err()
    );
}

#[test]
fn const_modifier_riprel() {
    // `%cN(%%rip)` / `%PN(%%rip)`: the displacement is an `i`-class
    // operand substituted bare (no `$`), resolved at emit time.
    let insns = parse_template(b"movl %c1(%%rip), %0").unwrap();
    assert_eq!(
        insns[0].operands[0],
        AsmOpnd::RipRelRef {
            idx: 1,
            symbolic: false
        }
    );
    let insns = parse_template(b"movq %P2(%%rip), %%rax").unwrap();
    assert_eq!(
        insns[0].operands[0],
        AsmOpnd::RipRelRef {
            idx: 2,
            symbolic: true
        }
    );
}

#[test]
fn no_base_scaled_index() {
    // `disp(,%index,scale)`: SIB with no base (base=101, mod=00, disp32).
    // An r8+ index sets REX.X; a symbol displacement parses only with the
    // name carried on the instruction for the emitter's relocation.
    let insns = parse_template(b"movq 8(,%1,8), %0").unwrap();
    assert_eq!(
        insns[0].operands[0],
        AsmOpnd::IndexMem {
            index: AsmMemBase::Ref {
                operand: 1,
                is_long: false,
            },
            scale: 8,
            disp: 8,
            sym: None
        }
    );
    let insns = parse_template(b"movq tab(,%%rcx,4), %%rbx").unwrap();
    assert_eq!(insns[0].sym_exprs, ["tab"]);
    assert_eq!(
        insns[0].operands[0],
        AsmOpnd::IndexMem {
            index: AsmMemBase::Reg {
                num: 1,
                size: AsmRegSize::Quad
            },
            scale: 4,
            disp: 0,
            sym: Some(0)
        }
    );
    // movq (,%r9,4), %rax -- REX.X extends the index register.
    let ops = [
        Concrete::IndexMem {
            index: 9,
            scale: 4,
            disp: 0,
            size: AsmRegSize::Quad,
        },
        Concrete::Reg {
            reg: 0,
            size: AsmRegSize::Quad,
        },
    ];
    assert_eq!(
        enc(Mnemonic::Mov, Some(AsmRegSize::Quad), &ops),
        [0x4A, 0x8B, 0x04, 0x8D, 0, 0, 0, 0]
    );
}

/// A compare spelled with its predicate is the compare with that immediate
/// first; `cmpsd` and `cmpss` themselves name none.
#[test]
fn a_compare_spelled_with_its_predicate_takes_that_immediate() {
    for (text, compare, predicate) in [
        ("cmpeqss %xmm1, %xmm2", "cmpss", 0),
        ("cmpltpd %xmm3, %xmm4", "cmppd", 1),
        ("cmplesd %xmm1, %xmm0", "cmpsd", 2),
        ("cmpunordps %xmm1, %xmm9", "cmpps", 3),
        ("cmpneqsd %xmm1, %xmm0", "cmpsd", 4),
        ("cmpnltps %xmm1, %xmm0", "cmpps", 5),
        ("cmpnless %xmm11, %xmm0", "cmpss", 6),
        ("cmpordsd %xmm1, %xmm0", "cmpsd", 7),
    ] {
        let spelled = parse_template(text.as_bytes()).expect(text);
        let (_, operands) = text.split_once(' ').unwrap();
        let plain = format!("{compare} ${predicate}, {operands}");
        let plain = parse_template(plain.as_bytes()).expect(text);
        assert_eq!(spelled[0].mnemonic, plain[0].mnemonic, "{text}");
        assert_eq!(spelled[0].operands, plain[0].operands, "{text}");
        assert_eq!(spelled[0].operands[0], AsmOpnd::Imm(predicate), "{text}");
    }
    let spelled = |name| compare_predicate(name).map(|(compare, p)| format!("{compare} {p}"));
    for name in [
        "cmpsd",
        "cmpxchg",
        "cmpeq_oqps",
        "cmpgeps",
        "vcmpps",
        "vpcmpud",
        "vpcmpeqd",
    ] {
        assert_eq!(spelled(name), None, "{name}");
    }
    for (name, compare) in [
        ("vcmpeqph", "vcmpph 0"),
        ("vcmpneq_uqss", "vcmpss 4"),
        ("vcmpeq_uqpd", "vcmppd 8"),
        ("vcmpgesd", "vcmpsd 13"),
        ("vcmpeq_osss", "vcmpss 16"),
        ("vcmptrue_uspd", "vcmppd 31"),
        ("vpcmpequb", "vpcmpub 0"),
        ("vpcmpltd", "vpcmpd 1"),
        ("vpcmpnleuq", "vpcmpuq 6"),
    ] {
        assert_eq!(spelled(name).as_deref(), Some(compare), "{name}");
    }
}

/// A register is written with `%`, so a direct branch target that
/// spells one is a symbol; the indirect forms keep their register.
#[test]
fn a_branch_target_that_spells_a_register_is_a_symbol() {
    for (text, name) in [
        ("call dl", "dl"),
        ("jmp rax", "rax"),
        ("je cl", "cl"),
        ("callq r8", "r8"),
    ] {
        let insns = parse_template(text.as_bytes()).expect(text);
        assert_eq!(insns[0].sym_exprs, [name], "{text}");
        assert!(insns[0].operands.is_empty(), "{text}");
    }
    for text in ["call *%rax", "jmp *%r8"] {
        let insns = parse_template(text.as_bytes()).expect(text);
        assert!(insns[0].sym_exprs.is_empty(), "{text}");
        assert!(
            matches!(insns[0].operands[0], AsmOpnd::Reg { .. }),
            "{text}"
        );
    }
}

#[test]
fn symbol_riprel_displacement() {
    // `sym(%rip)` / `(sym + disp)(%rip)`: a RIP-relative reference to a
    // link-time symbol, the name on the instruction, the folded constant
    // in the operand; a segment override rides the instruction.
    let insns = parse_template(b"sarq $5, %%gs:(percpu_obj + 16)(%%rip)").unwrap();
    assert_eq!(insns[0].seg, Some(0x65));
    assert_eq!(insns[0].sym_exprs, ["(percpu_obj + 16)"]);
    assert_eq!(insns[0].operands[0], AsmOpnd::Imm(5));
    assert_eq!(insns[0].operands[1], AsmOpnd::SymRipRel { expr: 0 });
    // The single-`%` basic-asm spelling and the unparenthesized form.
    let insns = parse_template(b"movq obj+8(%rip), %rax").unwrap();
    assert_eq!(insns[0].sym_exprs, ["obj+8"]);
    assert_eq!(insns[0].operands[0], AsmOpnd::SymRipRel { expr: 0 });
    let insns = parse_template(b"leaq (obj - 8)(%%rip), %%rdx").unwrap();
    assert_eq!(insns[0].sym_exprs, ["(obj - 8)"]);
    assert_eq!(insns[0].operands[0], AsmOpnd::SymRipRel { expr: 0 });
    // A template-local label keeps the label-address form; a literal
    // displacement keeps the relocation-free form.
    let insns = parse_template(b"lbl:\n\tleaq lbl(%%rip), %%rax").unwrap();
    assert!(matches!(insns[1].operands[0], AsmOpnd::LabelAddr { .. }));
    let insns = parse_template(b"movq 8(%%rip), %%rax").unwrap();
    assert_eq!(insns[0].operands[0], AsmOpnd::RipRel { disp: 8 });
}

#[test]
fn align_directives() {
    // `.align` / `.balign` take a byte count on x86; `.p2align` an
    // exponent. Fill and max-skip operands carry through, and the `w` /
    // `l` spellings widen the fill unit without changing the alignment
    // operand's convention.
    use crate::badc_codegen::asm::AsmSectionItem;
    use crate::badc_codegen::asm::{AlignFill, AlignSpec};
    let align = |n: u32, fill, max| {
        Some(AsmSectionItem::Align {
            spec: AlignSpec::Bytes(n),
            fill,
            max,
            nops: crate::badc_codegen::asm::AlignNops::X86,
        })
    };
    let fill = |value: u32, width: u8| Some(AlignFill { value, width });
    let cases: &[(&[u8], Option<AsmSectionItem>)] = &[
        (b".align 8", align(8, None, None)),
        (b".p2align 4,,7", align(16, None, Some(7))),
        (b".balign 16, 0x90", align(16, fill(0x90, 1), None)),
        (
            b".p2alignl 4, 0x12345678",
            align(16, fill(0x12345678, 4), None),
        ),
        (
            b".balignw 16, 0x1234, 3",
            align(16, fill(0x1234, 2), Some(3)),
        ),
        // A zero count is an alignment of one, which moves nothing.
        (b".align 0", align(1, None, None)),
        (b".balign 0", align(1, None, None)),
    ];
    for (tmpl, want) in cases {
        let insns = parse_template(tmpl).unwrap();
        assert_eq!(
            &insns[0].layout,
            want,
            "template {}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
    // An operand over labels is kept for the emitter to settle where the
    // directive stands.
    let insns = parse_template(b"nop\n\t1:\n\t.balign 1b-.").unwrap();
    assert!(matches!(
        insns.last().unwrap().layout,
        Some(AsmSectionItem::Align {
            spec: AlignSpec::Expr { pow2: false, .. },
            ..
        })
    ));
    // A non-power-of-two byte count is rejected, and `.alignw` /
    // `.alignl` are not directives.
    for t in [
        b".align 3".as_slice(),
        b".alignl 8".as_slice(),
        b".alignw 8".as_slice(),
    ] {
        assert!(
            parse_template(t).is_err(),
            "{}",
            core::str::from_utf8(t).unwrap()
        );
    }
}

#[test]
fn raw_byte_templates() {
    // Bare hex-byte run: each token is one byte (read as hex, so `90` is
    // 0x90). `;` and whitespace both separate.
    assert_eq!(raw(b"CC; C3; 90"), [0xCC, 0xC3, 0x90]);
    assert_eq!(raw(b"cc c3 90"), [0xCC, 0xC3, 0x90]);
    // `.byte` / `.word` / `.long` / `.quad` directives, little-endian at
    // the directive width; C-style integer constants.
    assert_eq!(raw(b".byte 0x48, 0x89, 0xd8"), [0x48, 0x89, 0xd8]);
    assert_eq!(raw(b".word 0x1234"), [0x34, 0x12]);
    assert_eq!(raw(b".long 0xdeadbeef"), [0xef, 0xbe, 0xad, 0xde]);
    assert_eq!(raw(b".byte 144"), [0x90]); // decimal in the directive form
    // A run of hex bytes and a mnemonic can share one template.
    let mixed = parse_template(b".byte 0x90; nop").unwrap();
    assert_eq!(mixed.len(), 2);
    assert_eq!(mixed[0].mnemonic, Mnemonic::RawBytes);
    assert_eq!(mixed[1].mnemonic, Mnemonic::Nop);
    // A single alphabetic token stays a mnemonic, not a raw byte.
    assert_eq!(parse_template(b"nop").unwrap()[0].mnemonic, Mnemonic::Nop);
}

#[test]
fn sse41_dot_insert_minpos_and_sad_ops() {
    let by_name = |name: &'static str, ops: &[Concrete]| {
        let m = mnemonic_by_name(name).unwrap_or(Mnemonic::Table(name));
        let mut code = Vec::new();
        encode(&mut code, 8, m, None, ops).expect(name);
        code
    };
    let xmm = |n: u8| Concrete::Reg {
        reg: XMM_BASE + n,
        size: AsmRegSize::Quad,
    };
    let ymm = |n: u8| Concrete::Reg {
        reg: YMM_BASE + n,
        size: AsmRegSize::Quad,
    };
    let i = Concrete::Imm;
    let cases: [(&'static str, Vec<Concrete>, &[u8]); 10] = [
        (
            "dpps",
            vec![i(0xf1), xmm(1), xmm(0)],
            &[0x66, 0x0F, 0x3A, 0x40, 0xC1, 0xF1],
        ),
        (
            "dppd",
            vec![i(0x31), xmm(9), xmm(8)],
            &[0x66, 0x45, 0x0F, 0x3A, 0x41, 0xC1, 0x31],
        ),
        (
            "insertps",
            vec![i(0x5a), xmm(1), xmm(0)],
            &[0x66, 0x0F, 0x3A, 0x21, 0xC1, 0x5A],
        ),
        (
            "phminposuw",
            vec![xmm(1), xmm(0)],
            &[0x66, 0x0F, 0x38, 0x41, 0xC1],
        ),
        (
            "mpsadbw",
            vec![i(5), xmm(1), xmm(0)],
            &[0x66, 0x0F, 0x3A, 0x42, 0xC1, 0x05],
        ),
        (
            "vdpps",
            vec![i(0xf1), ymm(2), ymm(1), ymm(0)],
            &[0xC4, 0xE3, 0x75, 0x40, 0xC2, 0xF1],
        ),
        (
            "vdppd",
            vec![i(0x31), xmm(2), xmm(1), xmm(0)],
            &[0xC4, 0xE3, 0x71, 0x41, 0xC2, 0x31],
        ),
        (
            "vinsertps",
            vec![i(0x5a), xmm(2), xmm(1), xmm(0)],
            &[0xC4, 0xE3, 0x71, 0x21, 0xC2, 0x5A],
        ),
        (
            "vmpsadbw",
            vec![i(5), xmm(10), xmm(9), xmm(8)],
            &[0xC4, 0x43, 0x31, 0x42, 0xC2, 0x05],
        ),
        (
            "dpps",
            vec![i(0x7f), xmm(3), xmm(2)],
            &[0x66, 0x0F, 0x3A, 0x40, 0xD3, 0x7F],
        ),
    ];
    for (name, ops, want) in cases {
        assert_eq!(by_name(name, &ops), want, "{name}");
    }
}

#[test]
fn movq_xmm_forms() {
    let xmm = |n: u8| Concrete::Reg {
        reg: XMM_BASE + n,
        size: AsmRegSize::Quad,
    };
    let gp = |n: u8| Concrete::Reg {
        reg: n,
        size: AsmRegSize::Quad,
    };
    let mem = |base: u8| Concrete::Mem {
        base,
        index: None,
        scale: 1,
        disp: 0,
        size: AsmRegSize::Quad,
    };
    let mov = |ops: &[Concrete]| enc(Mnemonic::Mov, None, ops);
    // GP64<->xmm: 66 REX.W 0F 6E/7E.
    assert_eq!(mov(&[gp(0), xmm(0)]), [0x66, 0x48, 0x0F, 0x6E, 0xC0]); // movq %rax,%xmm0
    assert_eq!(mov(&[xmm(0), gp(0)]), [0x66, 0x48, 0x0F, 0x7E, 0xC0]); // movq %xmm0,%rax
    assert_eq!(mov(&[gp(9), xmm(3)]), [0x66, 0x49, 0x0F, 0x6E, 0xD9]); // movq %r9,%xmm3
    // xmm<->xmm and mem->xmm load: F3 0F 7E; xmm->mem store: 66 0F D6.
    assert_eq!(mov(&[xmm(0), xmm(1)]), [0xF3, 0x0F, 0x7E, 0xC8]); // movq %xmm0,%xmm1
    assert_eq!(mov(&[mem(0), xmm(0)]), [0xF3, 0x0F, 0x7E, 0x00]); // movq (%rax),%xmm0
    assert_eq!(mov(&[xmm(0), mem(0)]), [0x66, 0x0F, 0xD6, 0x00]); // movq %xmm0,(%rax)
    assert_eq!(mov(&[xmm(9), xmm(10)]), [0xF3, 0x45, 0x0F, 0x7E, 0xD1]); // high xmm
    // A plain GP move (no xmm) still encodes normally.
    assert_eq!(mov(&[gp(0), gp(3)]), [0x48, 0x89, 0xC3]); // movq %rax,%rbx
}

#[test]
fn movq_mmx_forms() {
    // mm<->mem (0F 7F / 6F), mm<->mm (0F 6F), GP64<->mm (REX.W 0F 6E/7E),
    // and the WAIT prefix byte.
    assert_eq!(asm_bytes(b"movq %%mm0, (%%rdi)"), [0x0F, 0x7F, 0x07]);
    assert_eq!(asm_bytes(b"movq (%%rdi), %%mm1"), [0x0F, 0x6F, 0x0F]);
    assert_eq!(asm_bytes(b"movq %%mm2, %%mm3"), [0x0F, 0x6F, 0xDA]);
    assert_eq!(asm_bytes(b"movq %%mm4, %%rax"), [0x48, 0x0F, 0x7E, 0xE0]);
    assert_eq!(asm_bytes(b"movq %%rax, %%mm5"), [0x48, 0x0F, 0x6E, 0xE8]);
    assert_eq!(
        asm_bytes(b"movq %%mm0, 8(%%r10)"),
        [0x41, 0x0F, 0x7F, 0x42, 0x08]
    );
    assert_eq!(asm_bytes(b"fwait"), [0x9B]);
    assert_eq!(asm_bytes(b"fninit"), [0xDB, 0xE3]);
}

#[test]
fn movq_rejects_operands_its_rows_do_not_name() {
    // The r/m64 row of the xmm and mm quadword moves names a 64-bit
    // general register: not a control, debug or segment register, not
    // a register of another class, and not a narrower spelling.
    let rejected: &[&[u8]] = &[
        b"movq %%cr0, %%xmm0",
        b"movq %%xmm0, %%cr0",
        b"movq %%ds, %%xmm0",
        b"movq %%dr7, %%xmm3",
        b"movq %%mm0, %%xmm0",
        b"movq %%xmm0, %%mm0",
        b"movq %%st, %%xmm0",
        b"movq %%ymm1, %%xmm0",
        b"movq %%eax, %%xmm0",
        b"movq %%xmm0, %%eax",
        b"movq $1, %%xmm0",
        b"movq %%cr0, %%mm0",
        b"movq %%es, %%mm0",
        b"movq %%st, %%mm0",
        b"movq %%eax, %%mm0",
        b"movq %%mm0, %%eax",
    ];
    for tmpl in rejected {
        let text = core::str::from_utf8(tmpl).unwrap();
        let e = mode_asm_bytes(super::super::table::Mode::Bits64, tmpl).expect_err(text);
        assert!(e.contains("`movq` takes ("), "{text}: {e}");
    }
}

#[test]
fn x87_and_invept_forms() {
    // fnclex (DB E2), fdivl m64 (DC /6), and invept r64, m128
    // (66 0F 38 80 /r).
    assert_eq!(asm_bytes(b"fnclex"), [0xDB, 0xE2]);
    assert_eq!(asm_bytes(b"fdivl (%%rax)"), [0xDC, 0x30]);
    assert_eq!(asm_bytes(b"fdivl 8(%%rbx)"), [0xDC, 0x73, 0x08]);
    assert_eq!(
        asm_bytes(b"invept (%%rdi), %%rax"),
        [0x66, 0x0F, 0x38, 0x80, 0x07]
    );
}

#[test]
fn port_io_variable_form() {
    // `in`/`out` DX-port form with the accumulator left to the AT&T
    // suffix; word takes the 0x66 prefix. A port I/O with no port, an
    // accumulator other than AL / AX / EAX, and an immediate port past a
    // byte are refused.
    let dx = Concrete::Reg {
        reg: 2,
        size: AsmRegSize::Word,
    };
    assert_eq!(enc(Mnemonic::In, Some(AsmRegSize::Byte), &[dx]), [0xEC]);
    assert_eq!(
        enc(Mnemonic::In, Some(AsmRegSize::Word), &[dx]),
        [0x66, 0xED]
    );
    assert_eq!(enc(Mnemonic::In, Some(AsmRegSize::Long), &[dx]), [0xED]);
    assert_eq!(enc(Mnemonic::Out, Some(AsmRegSize::Byte), &[dx]), [0xEE]);
    assert_eq!(
        enc(Mnemonic::Out, Some(AsmRegSize::Word), &[dx]),
        [0x66, 0xEF]
    );
    assert_eq!(enc(Mnemonic::Out, Some(AsmRegSize::Long), &[dx]), [0xEF]);
    let ebx = Concrete::Reg {
        reg: 3,
        size: AsmRegSize::Long,
    };
    let al = Concrete::Reg {
        reg: 0,
        size: AsmRegSize::Byte,
    };
    for (m, sfx, ops) in [
        (Mnemonic::In, Some(AsmRegSize::Byte), &[][..]),
        (Mnemonic::In, None, &[dx, ebx][..]),
        (
            Mnemonic::In,
            Some(AsmRegSize::Byte),
            &[Concrete::Imm(0x300), al][..],
        ),
    ] {
        assert!(
            encode(&mut Vec::new(), 8, m, sfx, ops).is_err(),
            "{m:?} {ops:?}"
        );
    }
}

#[test]
fn catalog_passthrough() {
    let q = AsmRegSize::Quad;
    let rax = Concrete::Reg { reg: 0, size: q };
    let rbx = Concrete::Reg { reg: 3, size: q };
    // A non-bespoke catalog mnemonic parses to Mnemonic::Table, stripping
    // an AT&T size suffix; an unknown token stays unresolved.
    assert_eq!(split_mnemonic("cmp"), Some((Mnemonic::Table("cmp"), None)));
    assert_eq!(
        split_mnemonic("negq"),
        Some((Mnemonic::Table("neg"), Some(q)))
    );
    assert_eq!(split_mnemonic("bogusxyz"), None);
    // Encodings match the assembler (the table is the same core the
    // differential sweep checks): neg/not (F7 /3,/2), and AT&T
    // `op src, dst` transposed to Intel for cmp (39 /r) and adc (11 /r).
    assert_eq!(
        enc(Mnemonic::Table("neg"), None, &[rax]),
        [0x48, 0xF7, 0xD8]
    );
    assert_eq!(
        enc(Mnemonic::Table("not"), None, &[rax]),
        [0x48, 0xF7, 0xD0]
    );
    assert_eq!(
        enc(Mnemonic::Table("cmp"), None, &[rbx, rax]),
        [0x48, 0x39, 0xD8]
    );
    assert_eq!(
        enc(Mnemonic::Table("adc"), None, &[rbx, rax]),
        [0x48, 0x11, 0xD8]
    );
    // A rotate takes its count after the destination; `rol $1` selects the
    // D1 /0 rotate-by-one short form, `rol $4` the C1 /0 immediate form.
    assert_eq!(
        enc(Mnemonic::Table("rol"), None, &[Concrete::Imm(1), rax]),
        [0x48, 0xD1, 0xC0]
    );
    assert_eq!(
        enc(Mnemonic::Table("rol"), None, &[Concrete::Imm(4), rax]),
        [0x48, 0xC1, 0xC0, 0x04]
    );
}

/// Long mode has neither `pusha` / `popa` nor a 32-bit flag push or
/// pop, and a 64-bit operand size needs REX, which only long mode has.
#[test]
fn sized_nullary_forms_follow_the_mode() {
    use super::super::table::Mode;
    let in_mode = |mode: Mode, name: &str| {
        let (m, suffix) = split_mnemonic(name).unwrap();
        let mut c = Vec::new();
        encode_in(&mut c, mode, mode.addrsize(), m, suffix, &[]).map(|()| c)
    };
    for name in ["pushfl", "popfl", "pusha", "popa", "pushaw", "popal"] {
        assert!(in_mode(Mode::Bits64, name).is_err(), "{name}");
    }
    assert_eq!(in_mode(Mode::Bits64, "pushfw"), Ok(vec![0x66, 0x9C]));
    assert_eq!(in_mode(Mode::Bits64, "iretq"), Ok(vec![0x48, 0xCF]));
    assert_eq!(in_mode(Mode::Bits64, "lretl"), Ok(vec![0xCB]));
    assert_eq!(in_mode(Mode::Bits32, "pushfl"), Ok(vec![0x9C]));
    assert_eq!(in_mode(Mode::Bits32, "pusha"), Ok(vec![0x60]));
    assert_eq!(in_mode(Mode::Bits16, "pushal"), Ok(vec![0x66, 0x60]));
    let e = in_mode(Mode::Bits32, "pushfq").unwrap_err();
    assert!(
        e.contains("needs a REX prefix") && !e.contains("SizedNullary"),
        "{e}"
    );
}

#[test]
fn system_ops_encoding() {
    assert_eq!(enc(Mnemonic::Pause, None, &[]), [0xF3, 0x90]);
    assert_eq!(
        enc(
            Mnemonic::SizedNullary {
                opcode: 0x9C,
                opw: Some(8),
                stack: true
            },
            None,
            &[]
        ),
        [0x9C]
    );
    assert_eq!(enc(Mnemonic::Int, None, &[Concrete::Imm(3)]), [0xCC]);
    assert_eq!(
        enc(Mnemonic::Int, None, &[Concrete::Imm(0x20)]),
        [0xCD, 0x20]
    );
    // pop rax = 0x58; pop r8 = REX.B 0x58.
    let rax = Concrete::Reg {
        reg: 0,
        size: AsmRegSize::Quad,
    };
    let r8 = Concrete::Reg {
        reg: 8,
        size: AsmRegSize::Quad,
    };
    assert_eq!(enc(Mnemonic::Table("pop"), None, &[rax]), [0x58]);
    assert_eq!(enc(Mnemonic::Table("pop"), None, &[r8]), [0x41, 0x58]);
}

/// Unsuffixed `pushf` / `popf` take the 64-bit operand size, and the AT&T
/// word-suffixed push / pop of a register take the operand-size prefix.
/// Bytes match gcc and clang for the same templates.
#[test]
fn flag_and_word_push_pop_encoding() {
    assert_eq!(asm_bytes(b"pushf"), [0x9C]);
    assert_eq!(asm_bytes(b"popf"), [0x9D]);
    assert_eq!(asm_bytes(b"pushfq"), [0x9C]);
    assert_eq!(asm_bytes(b"popfq"), [0x9D]);
    assert_eq!(asm_bytes(b"pushfw"), [0x66, 0x9C]);
    assert_eq!(asm_bytes(b"popfw"), [0x66, 0x9D]);
    // `pushw %ax` is `push` at word width; the Intel-syntax catalog
    // entry named `pushw` covers only the imm16 row, which still encodes.
    assert_eq!(asm_bytes(b"pushw %%ax"), [0x66, 0x50]);
    assert_eq!(asm_bytes(b"popw %%ax"), [0x66, 0x58]);
    assert_eq!(asm_bytes(b"pushw %%cx"), [0x66, 0x51]);
    assert_eq!(asm_bytes(b"pushw $0x1234"), [0x66, 0x68, 0x34, 0x12]);
    assert_eq!(asm_bytes(b"push %%rax"), [0x50]);
    assert_eq!(asm_bytes(b"pop %%rax"), [0x58]);
}

#[test]
fn port_io_mnemonic_parse() {
    // AT&T `inb`/`inw`/`inl`, `outb`/... split to (In/Out, size).
    assert_eq!(
        split_mnemonic("inb"),
        Some((Mnemonic::In, Some(AsmRegSize::Byte)))
    );
    assert_eq!(
        split_mnemonic("inl"),
        Some((Mnemonic::In, Some(AsmRegSize::Long)))
    );
    assert_eq!(
        split_mnemonic("outb"),
        Some((Mnemonic::Out, Some(AsmRegSize::Byte)))
    );
    assert_eq!(split_mnemonic("in"), Some((Mnemonic::In, None)));
}

#[test]
fn assign_fp_operands_to_xmm() {
    use crate::badc_codegen::ir::{AsmConstraint as C, AsmOperand};
    let op = |constraint| AsmOperand {
        constraint,
        is_output: false,
        is_rw: false,
        width: 16,
        seg: crate::badc_codegen::ir::AsmSeg::None,
        static_arg: false,
        value: false,
        volatile_object: false,
        early_clobber: false,
        regs: 0,
    };
    // `x` operands take xmm0, xmm1, ... from a file independent of the GPRs,
    // so a mixed GP + xmm operand list assigns each from its own pool.
    let ops = [op(C::Reg), op(C::Fp), op(C::Reg), op(C::Fp)];
    let t = crate::badc_codegen::target::Target::LinuxX64;
    let a = assign_operand_regs(&ops, 0, 0, (0, 0), &|_| None, &|_| false, t).unwrap();
    assert_eq!(a, [Some(0), Some(0), Some(1), Some(1)]); // rax, xmm0, rcx, xmm1
    // An xmm named in the clobber list is skipped: xmm0 clobbered pushes the
    // first `x` operand onto xmm1.
    let a = assign_operand_regs(
        &[op(C::Fp), op(C::Fp)],
        0,
        1 << 0,
        (0, 0),
        &|_| None,
        &|_| false,
        t,
    )
    .unwrap();
    assert_eq!(a, [Some(1), Some(2)]);
}

#[test]
fn clobbered_gp_registers_are_excluded_from_the_operand_pool() {
    use crate::badc_codegen::ir::{AsmConstraint as C, AsmOperand};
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
        regs: 0,
    };
    // SysV pool order is rax(0) rcx(1) rdx(2) rsi(6) rdi(7) r8(8) r9(9)
    // r10(10) r11(11) rbx(3) r12(12) r13(13) r14(14) r15(15). With
    // rax/rbx/rcx/rdx clobbered, three `r` operands skip them and land on
    // rsi/rdi/r8 rather than reusing a clobbered register.
    let clob = (1 << 0) | (1 << 3) | (1 << 1) | (1 << 2);
    let gp = [op(C::Reg), op(C::Reg), op(C::Reg)];
    let t = crate::badc_codegen::target::Target::LinuxX64;
    let a = assign_operand_regs(&gp, clob, 0, (0, 0), &|_| None, &|_| false, t).unwrap();
    assert_eq!(a, [Some(6), Some(7), Some(8)]);
    // An asm that calls out clobbers the caller-saved bank
    // (rax rcx rdx rsi rdi r8 r9); its `r` operands then take r10 / r11,
    // and the callee-saved registers rbx r12 / r13 beyond them, which the
    // emitter saves and restores around the block.
    let caller_saved = [0u8, 1, 2, 6, 7, 8, 9]
        .iter()
        .fold(0u32, |m, &r| m | (1 << r));
    let five = [op(C::Reg), op(C::Reg), op(C::Reg), op(C::Reg), op(C::Reg)];
    let a = assign_operand_regs(&five, caller_saved, 0, (0, 0), &|_| None, &|_| false, t).unwrap();
    assert_eq!(a, [Some(10), Some(11), Some(3), Some(12), Some(13)]);
    // A clobber list covering every pool register leaves nothing to assign;
    // reject rather than reuse a clobbered register.
    let all = [0u8, 1, 2, 3, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]
        .iter()
        .fold(0u32, |m, &r| m | (1 << r));
    assert!(assign_operand_regs(&[op(C::Reg)], all, 0, (0, 0), &|_| None, &|_| false, t).is_err());
    // Win64: rsi and rdi are callee-saved, so the caller-saved set
    // rax rcx rdx r8 r9 r10 r11 comes first and rsi / rdi join the
    // callee-saved bank behind rbx.
    let t = crate::badc_codegen::target::Target::WindowsX64;
    let a = assign_operand_regs(&gp, 0, 0, (0, 0), &|_| None, &|_| false, t).unwrap();
    assert_eq!(a, [Some(0), Some(1), Some(2)]);
    let all = [0u8, 1, 2, 8, 9, 10, 11]
        .iter()
        .fold(0u32, |m, &r| m | (1 << r));
    let a = assign_operand_regs(&gp, all, 0, (0, 0), &|_| None, &|_| false, t).unwrap();
    assert_eq!(a, [Some(3), Some(6), Some(7)]);
}

#[test]
fn register_or_immediate_operands_take_a_register_only_without_a_constant() {
    use crate::badc_codegen::ir::{AsmConstraint as C, AsmOperand, AsmSeg};
    let op = |constraint: C| AsmOperand {
        constraint,
        is_output: false,
        is_rw: false,
        width: 8,
        seg: AsmSeg::None,
        static_arg: false,
        value: false,
        volatile_object: false,
        early_clobber: false,
        regs: 0,
    };
    let any = C::RegOrImm {
        reg: None,
        imm: 'i',
    };
    let rcx = C::RegOrImm {
        reg: Some(1),
        imm: 'i',
    };
    let shift = C::RegOrImm {
        reg: None,
        imm: 'I',
    };
    let ops = [op(any), op(rcx), op(shift), op(shift), op(C::Reg)];
    // Every value a constant: operands 0..2 are immediates, 3 is outside
    // the `I` range and is loaded, 4 is a register operand.
    let consts = [Some(5), Some(7), Some(3), Some(40), Some(0)];
    let t = crate::badc_codegen::target::Target::LinuxX64;
    let a = assign_operand_regs(&ops, 0, 0, (0, 0), &|i| consts[i], &|_| false, t).unwrap();
    assert_eq!(a, [None, None, None, Some(0), Some(1)]);
    // No constants: the named register and the pool.
    let a = assign_operand_regs(&ops, 0, 0, (0, 0), &|_| None, &|_| false, t).unwrap();
    assert_eq!(a, [Some(0), Some(1), Some(2), Some(6), Some(7)]);
}

/// A link-time memory operand takes no register; a computed address does.
#[test]
fn direct_memory_operands_take_no_register() {
    use crate::badc_codegen::ir::{AsmConstraint as C, AsmOperand, AsmSeg};
    let op = |constraint: C| AsmOperand {
        constraint,
        is_output: false,
        is_rw: false,
        width: 8,
        seg: AsmSeg::None,
        static_arg: false,
        value: false,
        volatile_object: false,
        early_clobber: false,
        regs: 0,
    };
    let ops = [op(C::Mem), op(C::Mem), op(C::Reg)];
    let t = crate::badc_codegen::target::Target::LinuxX64;
    let a = assign_operand_regs(&ops, 0, 0, (0, 0), &|_| None, &|i| i == 0, t).unwrap();
    assert_eq!(a, [None, Some(0), Some(1)]);
}

/// A VEX form's operands must carry the widths the form defines: the
/// operands sharing the vector length have to agree, and the ones fixed
/// at 128 bits -- the lane inserts' and extracts' r/m operand, the
/// broadcasts' and packed extends' source, the variable shifts' count --
/// have to be xmm. Every row below is refused, and every row of
/// `vex_mixed_widths_that_are_legal` accepted.
#[test]
fn vex_operand_widths_must_agree() {
    let bits64 = super::super::table::Mode::Bits64;
    #[rustfmt::skip]
    let differ: &[&[u8]] = &[
        b"vpalignr $1, %%xmm1, %%ymm2, %%xmm3",
        b"vpaddb %%xmm1, %%ymm2, %%ymm3",
        b"vpaddb %%ymm1, %%xmm2, %%xmm3",
        b"vshufps $1, %%ymm1, %%xmm2, %%xmm3",
        b"vpblendvb %%xmm4, %%xmm1, %%ymm2, %%ymm3",
        b"vpshufd $1, %%ymm1, %%xmm3",
        b"vsqrtps %%ymm1, %%xmm3",
        b"vpsllw $1, %%ymm1, %%xmm3",
        b"vgf2p8affineqb $1, %%xmm1, %%ymm2, %%xmm3",
        b"vgf2p8mulb %%xmm1, %%ymm2, %%ymm3",
        b"vblendvps %%ymm4, %%xmm1, %%xmm2, %%xmm3",
        b"vcmpps $1, %%ymm1, %%ymm2, %%xmm3",
        b"vperm2f128 $1, %%ymm1, %%ymm2, %%xmm3",
        b"vpclmulqdq $1, %%xmm1, %%ymm2, %%ymm3",
        b"vpsllvd %%xmm1, %%ymm2, %%ymm3",
        b"vaesenc %%xmm1, %%ymm2, %%ymm3",
        b"vpermilps $1, %%ymm1, %%xmm2",
        b"vpsrldq $1, %%ymm1, %%xmm2",
        b"vmovaps %%xmm1, %%ymm2",
        b"vmovdqu %%ymm1, %%xmm2",
        b"vmovddup %%xmm1, %%ymm2",
        b"vpabsb %%xmm1, %%ymm2",
        b"vptest %%xmm1, %%ymm2",
        b"vaddps (%%rax), %%ymm1, %%xmm0",
    ];
    for tmpl in differ {
        let text = core::str::from_utf8(tmpl).unwrap();
        let e = mode_asm_bytes(bits64, tmpl).expect_err(text);
        assert!(e.contains(" takes ("), "{text}: {e}");
    }
    // The operands a form fixes at 128 bits, given as ymm.
    #[rustfmt::skip]
    let too_wide: &[&[u8]] = &[
        b"vinserti128 $1, %%ymm1, %%ymm2, %%ymm3",
        b"vinsertf128 $1, %%ymm1, %%ymm2, %%ymm3",
        b"vextracti128 $1, %%ymm2, %%ymm3",
        b"vextractf128 $1, %%ymm2, %%ymm3",
        b"vcvtps2pd %%ymm1, %%ymm2",
        b"vcvtdq2pd %%ymm1, %%ymm2",
        b"vpmovzxbw %%ymm1, %%ymm2",
        b"vpmovsxwd %%ymm1, %%ymm2",
        b"vbroadcastss %%ymm1, %%ymm2",
        b"vpbroadcastd %%ymm1, %%ymm2",
        b"vpsllw %%ymm1, %%ymm2, %%ymm3",
        b"vpsrad %%ymm1, %%ymm2, %%ymm3",
    ];
    for tmpl in too_wide {
        let text = core::str::from_utf8(tmpl).unwrap();
        let e = mode_asm_bytes(bits64, tmpl).expect_err(text);
        assert!(e.contains(" takes ("), "{text}: {e}");
    }
    // The message names the forms the operands miss.
    assert_eq!(
        mode_asm_bytes(bits64, b"vpaddb %%xmm1, %%ymm2, %%ymm3").unwrap_err(),
        "inline asm: `vpaddb` takes (xmm/m128, xmm, xmm) or (ymm/m256, ymm, ymm)"
    );
    assert_eq!(
        mode_asm_bytes(bits64, b"vpmovzxbw %%ymm1, %%ymm2").unwrap_err(),
        "inline asm: `vpmovzxbw` takes (xmm/m64, xmm) or (xmm/m128, ymm)"
    );
}

/// The forms whose operands are legitimately of two widths: the 128-bit
/// lane inserts and extracts, the widening conversions, the packed
/// extends, the broadcasts and the variable-count shifts, whose count is
/// xmm/m128 at every destination width.
#[test]
fn vex_mixed_widths_that_are_legal() {
    #[rustfmt::skip]
    let cases: &[(&[u8], &[u8])] = &[
        (b"vinserti128 $1, %%xmm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x38, 0xD9, 0x01]),
        (b"vinsertf128 $1, %%xmm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x18, 0xD9, 0x01]),
        (b"vinserti128 $1, (%%rax), %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x38, 0x18, 0x01]),
        (b"vextracti128 $1, %%ymm2, %%xmm3", &[0xC4, 0xE3, 0x7D, 0x39, 0xD3, 0x01]),
        (b"vextractf128 $1, %%ymm2, %%xmm3", &[0xC4, 0xE3, 0x7D, 0x19, 0xD3, 0x01]),
        (b"vextracti128 $1, %%ymm2, (%%rax)", &[0xC4, 0xE3, 0x7D, 0x39, 0x10, 0x01]),
        (b"vcvtps2pd %%xmm1, %%ymm2", &[0xC5, 0xFC, 0x5A, 0xD1]),
        (b"vcvtps2pd %%xmm1, %%xmm2", &[0xC5, 0xF8, 0x5A, 0xD1]),
        (b"vcvtdq2pd %%xmm1, %%ymm2", &[0xC5, 0xFE, 0xE6, 0xD1]),
        (b"vpmovzxbw %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x30, 0xD1]),
        (b"vpmovzxbw %%xmm1, %%xmm2", &[0xC4, 0xE2, 0x79, 0x30, 0xD1]),
        (b"vpmovsxwd %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x23, 0xD1]),
        (b"vbroadcastss %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x18, 0xD1]),
        (b"vbroadcastsd %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x19, 0xD1]),
        (b"vpbroadcastd %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x58, 0xD1]),
        (b"vpbroadcastq %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x59, 0xD1]),
        (b"vpsllw %%xmm1, %%ymm2, %%ymm3", &[0xC5, 0xED, 0xF1, 0xD9]),
        (b"vpsllw %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xE9, 0xF1, 0xD9]),
        (b"vpsrad %%xmm1, %%ymm2, %%ymm3", &[0xC5, 0xED, 0xE2, 0xD9]),
        (b"vaddss %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEA, 0x58, 0xD9]),
        (b"vpblendvb %%ymm4, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x4C, 0xD9, 0x40]),
        (b"vmovntdqa (%%rax), %%ymm2", &[0xC4, 0xE2, 0x7D, 0x2A, 0x10]),
        (b"vbroadcasti128 (%%rax), %%ymm2", &[0xC4, 0xE2, 0x7D, 0x5A, 0x10]),
    ];
    for (tmpl, want) in cases {
        assert_eq!(
            asm_bytes(tmpl),
            *want,
            "{}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// The narrowing converts take their source's width as VEX.L or
/// EVEX.L'L: a register's own, a memory operand's from the AT&T `x` /
/// `y` / `z` suffix, which an unsuffixed memory source lacks.
#[test]
fn narrowing_converts_take_the_sources_width() {
    #[rustfmt::skip]
    let cases: &[(&[u8], &[u8])] = &[
        (b"vcvtpd2psx (%%rax), %%xmm0", &[0xC5, 0xF9, 0x5A, 0x00]),
        (b"vcvtpd2psy (%%rax), %%xmm0", &[0xC5, 0xFD, 0x5A, 0x00]),
        (b"vcvtpd2dqx (%%rax), %%xmm0", &[0xC5, 0xFB, 0xE6, 0x00]),
        (b"vcvtpd2dqy (%%rax), %%xmm0", &[0xC5, 0xFF, 0xE6, 0x00]),
        (b"vcvttpd2dqx (%%rax), %%xmm0", &[0xC5, 0xF9, 0xE6, 0x00]),
        (b"vcvttpd2dqy (%%rax), %%xmm0", &[0xC5, 0xFD, 0xE6, 0x00]),
        (b"vcvtpd2ps %%xmm1, %%xmm0", &[0xC5, 0xF9, 0x5A, 0xC1]),
        (b"vcvtpd2psy %%ymm1, %%xmm0", &[0xC5, 0xFD, 0x5A, 0xC1]),
        (b"vcvtpd2dq %%ymm2, %%xmm1", &[0xC5, 0xFF, 0xE6, 0xCA]),
        (b"vcvtpd2dqy 16(%%r9,%%r10,4), %%xmm11", &[0xC4, 0x01, 0x7F, 0xE6, 0x5C, 0x91, 0x10]),
        (b"vcvttpd2dq %%ymm12, %%xmm9", &[0xC4, 0x41, 0x7D, 0xE6, 0xCC]),
        (b"vcvtqq2psx (%%rax), %%xmm0", &[0x62, 0xF1, 0xFC, 0x08, 0x5B, 0x00]),
        (b"vcvtqq2psy (%%rax), %%xmm0", &[0x62, 0xF1, 0xFC, 0x28, 0x5B, 0x00]),
        (b"vcvtpd2udqx (%%rax), %%xmm0", &[0x62, 0xF1, 0xFC, 0x08, 0x79, 0x00]),
        (b"vcvtuqq2psy (%%rax), %%xmm0", &[0x62, 0xF1, 0xFF, 0x28, 0x7A, 0x00]),
        (b"vcvtpd2phz (%%rax), %%xmm0", &[0x62, 0xF5, 0xFD, 0x48, 0x5A, 0x00]),
        (b"vcvtneps2bf16x (%%rax), %%xmm0", &[0x62, 0xF2, 0x7E, 0x08, 0x72, 0x00]),
    ];
    for (tmpl, want) in cases {
        assert_eq!(
            asm_bytes(tmpl),
            *want,
            "{}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
    let bits64 = super::super::table::Mode::Bits64;
    for (tmpl, why) in [
        (&b"vcvtpd2ps (%%rax), %%xmm0"[..], "needs its vector length"),
        (b"vcvtqq2ps (%%rax), %%xmm0", "needs its vector length"),
        (b"vcvtpd2psx %%ymm1, %%xmm0", "`vcvtpd2psx` takes ("),
        (b"vcvtpd2ps %%ymm1, %%ymm0", "`vcvtpd2ps` takes ("),
    ] {
        let err = mode_asm_bytes(bits64, tmpl).unwrap_err();
        assert!(
            err.contains(why),
            "{}: {err}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// A VEX form encodes only at a vector length it has a member at: the
/// scalar ops at 128 bits, the ops that cross the 128-bit lanes or read
/// one lane at 256. Every row below is refused.
#[test]
fn vex_forms_refuse_absent_vector_lengths() {
    let bits64 = super::super::table::Mode::Bits64;
    #[rustfmt::skip]
    let no_256: &[&[u8]] = &[
        b"vaddss %%ymm1, %%ymm2, %%ymm3",
        b"vsubss %%ymm1, %%ymm2, %%ymm3",
        b"vmulss %%ymm1, %%ymm2, %%ymm3",
        b"vdivss %%ymm1, %%ymm2, %%ymm3",
        b"vaddsd %%ymm1, %%ymm2, %%ymm3",
        b"vsubsd %%ymm1, %%ymm2, %%ymm3",
        b"vmulsd %%ymm1, %%ymm2, %%ymm3",
        b"vdivsd %%ymm1, %%ymm2, %%ymm3",
        b"vaddss (%%rax), %%ymm2, %%ymm3",
        b"vcmpss $1, %%ymm1, %%ymm2, %%ymm3",
        b"vcmpsd $1, %%ymm1, %%ymm2, %%ymm3",
        b"vcmpss $1, (%%rax), %%ymm2, %%ymm3",
    ];
    for tmpl in no_256 {
        let text = core::str::from_utf8(tmpl).unwrap();
        let e = mode_asm_bytes(bits64, tmpl).expect_err(text);
        assert!(e.contains(" takes ("), "{text}: {e}");
    }
    #[rustfmt::skip]
    let no_128: &[&[u8]] = &[
        b"vpermd %%xmm1, %%xmm2, %%xmm3",
        b"vpermps %%xmm1, %%xmm2, %%xmm3",
        b"vpermd (%%rax), %%xmm2, %%xmm3",
        b"vpermq $1, %%xmm1, %%xmm2",
        b"vpermpd $1, %%xmm1, %%xmm2",
        b"vpermq $1, (%%rax), %%xmm2",
        b"vperm2f128 $1, %%xmm1, %%xmm2, %%xmm3",
        b"vperm2i128 $1, %%xmm1, %%xmm2, %%xmm3",
        b"vperm2f128 $1, (%%rax), %%xmm2, %%xmm3",
        b"vinsertf128 $1, %%xmm1, %%xmm2, %%xmm3",
        b"vinserti128 $1, %%xmm1, %%xmm2, %%xmm3",
        b"vinsertf128 $1, (%%rax), %%xmm2, %%xmm3",
        b"vextractf128 $1, %%xmm2, %%xmm3",
        b"vextracti128 $1, %%xmm2, %%xmm3",
        b"vextractf128 $1, %%xmm2, (%%rax)",
        b"vbroadcastsd %%xmm1, %%xmm2",
        b"vbroadcastsd (%%rax), %%xmm2",
        b"vbroadcastf128 (%%rax), %%xmm2",
        b"vbroadcasti128 (%%rax), %%xmm2",
    ];
    for tmpl in no_128 {
        let text = core::str::from_utf8(tmpl).unwrap();
        let e = mode_asm_bytes(bits64, tmpl).expect_err(text);
        assert!(e.contains(" takes ("), "{text}: {e}");
    }
    // The message names the mnemonic and the forms it has.
    assert_eq!(
        mode_asm_bytes(bits64, b"vperm2f128 $1, %%xmm1, %%xmm2, %%xmm3").unwrap_err(),
        "inline asm: `vperm2f128` takes (imm8, ymm/m256, ymm, ymm)"
    );
    assert_eq!(
        mode_asm_bytes(bits64, b"vcmpss $1, %%ymm1, %%ymm2, %%ymm3").unwrap_err(),
        "inline asm: `vcmpss` takes (imm8, xmm/m32, xmm, xmm)"
    );
}

/// Every vector length the forms above do have, and the forms that keep
/// both members at either length.
#[test]
fn vex_form_vector_lengths_that_are_legal() {
    #[rustfmt::skip]
    let cases: &[(&[u8], &[u8])] = &[
        (b"vaddss %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEA, 0x58, 0xD9]),
        (b"vsubss %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEA, 0x5C, 0xD9]),
        (b"vmulss %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEA, 0x59, 0xD9]),
        (b"vdivss %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEA, 0x5E, 0xD9]),
        (b"vaddsd %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEB, 0x58, 0xD9]),
        (b"vsubsd %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEB, 0x5C, 0xD9]),
        (b"vmulsd %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEB, 0x59, 0xD9]),
        (b"vdivsd %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEB, 0x5E, 0xD9]),
        (b"vaddss (%%rax), %%xmm2, %%xmm3", &[0xC5, 0xEA, 0x58, 0x18]),
        (b"vcmpss $1, %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEA, 0xC2, 0xD9, 0x01]),
        (b"vcmpsd $1, %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xEB, 0xC2, 0xD9, 0x01]),
        (b"vcmpss $1, (%%rax), %%xmm2, %%xmm3", &[0xC5, 0xEA, 0xC2, 0x18, 0x01]),
        (b"vpermd %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE2, 0x6D, 0x36, 0xD9]),
        (b"vpermps %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE2, 0x6D, 0x16, 0xD9]),
        (b"vpermd (%%rax), %%ymm2, %%ymm3", &[0xC4, 0xE2, 0x6D, 0x36, 0x18]),
        (b"vpermq $1, %%ymm1, %%ymm2", &[0xC4, 0xE3, 0xFD, 0x00, 0xD1, 0x01]),
        (b"vpermpd $1, %%ymm1, %%ymm2", &[0xC4, 0xE3, 0xFD, 0x01, 0xD1, 0x01]),
        (b"vpermq $1, (%%rax), %%ymm2", &[0xC4, 0xE3, 0xFD, 0x00, 0x10, 0x01]),
        (b"vperm2f128 $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x06, 0xD9, 0x01]),
        (b"vperm2i128 $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x46, 0xD9, 0x01]),
        (b"vperm2f128 $1, (%%rax), %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x06, 0x18, 0x01]),
        (b"vinsertf128 $1, %%xmm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x18, 0xD9, 0x01]),
        (b"vinserti128 $1, %%xmm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x38, 0xD9, 0x01]),
        (b"vinsertf128 $1, (%%rax), %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x18, 0x18, 0x01]),
        (b"vextractf128 $1, %%ymm2, %%xmm3", &[0xC4, 0xE3, 0x7D, 0x19, 0xD3, 0x01]),
        (b"vextracti128 $1, %%ymm2, %%xmm3", &[0xC4, 0xE3, 0x7D, 0x39, 0xD3, 0x01]),
        (b"vextractf128 $1, %%ymm2, (%%rax)", &[0xC4, 0xE3, 0x7D, 0x19, 0x10, 0x01]),
        (b"vbroadcastsd %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x19, 0xD1]),
        (b"vbroadcastsd (%%rax), %%ymm2", &[0xC4, 0xE2, 0x7D, 0x19, 0x10]),
        (b"vbroadcastf128 (%%rax), %%ymm2", &[0xC4, 0xE2, 0x7D, 0x1A, 0x10]),
        (b"vbroadcasti128 (%%rax), %%ymm2", &[0xC4, 0xE2, 0x7D, 0x5A, 0x10]),
        (b"vpblendd $1, %%xmm1, %%xmm2, %%xmm3", &[0xC4, 0xE3, 0x69, 0x02, 0xD9, 0x01]),
        (b"vpblendd $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x02, 0xD9, 0x01]),
        (b"vpblendw $1, %%xmm1, %%xmm2, %%xmm3", &[0xC4, 0xE3, 0x69, 0x0E, 0xD9, 0x01]),
        (b"vpblendw $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x0E, 0xD9, 0x01]),
        (b"vpclmulqdq $1, %%xmm1, %%xmm2, %%xmm3", &[0xC4, 0xE3, 0x69, 0x44, 0xD9, 0x01]),
        (b"vpclmulqdq $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x44, 0xD9, 0x01]),
        (b"vaesenc %%xmm1, %%xmm2, %%xmm3", &[0xC4, 0xE2, 0x69, 0xDC, 0xD9]),
        (b"vaesenc %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE2, 0x6D, 0xDC, 0xD9]),
        (b"vmovddup %%xmm1, %%xmm2", &[0xC5, 0xFB, 0x12, 0xD1]),
        (b"vmovddup %%ymm1, %%ymm2", &[0xC5, 0xFF, 0x12, 0xD1]),
        (b"vpermilps $1, %%xmm1, %%xmm2", &[0xC4, 0xE3, 0x79, 0x04, 0xD1, 0x01]),
        (b"vpermilps $1, %%ymm1, %%ymm2", &[0xC4, 0xE3, 0x7D, 0x04, 0xD1, 0x01]),
        (b"vbroadcastss %%xmm1, %%xmm2", &[0xC4, 0xE2, 0x79, 0x18, 0xD1]),
        (b"vbroadcastss %%xmm1, %%ymm2", &[0xC4, 0xE2, 0x7D, 0x18, 0xD1]),
        (b"vcmpps $1, %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xE8, 0xC2, 0xD9, 0x01]),
        (b"vcmpps $1, %%ymm1, %%ymm2, %%ymm3", &[0xC5, 0xEC, 0xC2, 0xD9, 0x01]),
        (b"vpalignr $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0x6D, 0x0F, 0xD9, 0x01]),
        (b"vgf2p8affineqb $1, %%ymm1, %%ymm2, %%ymm3", &[0xC4, 0xE3, 0xED, 0xCE, 0xD9, 0x01]),
    ];
    for (tmpl, want) in cases {
        assert_eq!(
            asm_bytes(tmpl),
            *want,
            "{}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// SSE and AVX integer rows: the packed compares, `ptest`, the widening
/// and high multiplies, the non-temporal load and the word element pair.
#[test]
fn sse_and_avx_integer_rows() {
    #[rustfmt::skip]
    let cases: &[(&[u8], &[u8])] = &[
        (b"pcmpgtb %%xmm1, %%xmm0", &[0x66, 0x0F, 0x64, 0xC1]),
        (b"pcmpgtb 16(%%rsi), %%xmm9", &[0x66, 0x44, 0x0F, 0x64, 0x4E, 0x10]),
        (b"pcmpgtw %%xmm3, %%xmm12", &[0x66, 0x44, 0x0F, 0x65, 0xE3]),
        (b"ptest %%xmm0, %%xmm4", &[0x66, 0x0F, 0x38, 0x17, 0xE0]),
        (b"ptest (%%rdi), %%xmm11", &[0x66, 0x44, 0x0F, 0x38, 0x17, 0x1F]),
        (b"vpcmpgtb %%xmm11, %%xmm12, %%xmm13", &[0xC4, 0x41, 0x19, 0x64, 0xEB]),
        (b"vpcmpgtb %%ymm11, %%ymm12, %%ymm13", &[0xC4, 0x41, 0x1D, 0x64, 0xEB]),
        (b"vpcmpgtw %%xmm1, %%xmm2, %%xmm3", &[0xC5, 0xE9, 0x65, 0xD9]),
        (b"vpcmpeqb %%ymm0, %%ymm1, %%ymm2", &[0xC5, 0xF5, 0x74, 0xD0]),
        (b"vpcmpeqw %%xmm0, %%xmm1, %%xmm2", &[0xC5, 0xF1, 0x75, 0xD0]),
        (b"vpmuludq %%ymm12, %%ymm8, %%ymm8", &[0xC4, 0x41, 0x3D, 0xF4, 0xC4]),
        (b"vpmuludq %%xmm5, %%xmm14, %%xmm10", &[0xC5, 0x09, 0xF4, 0xD5]),
        (b"vpmulhw %%xmm5, %%xmm14, %%xmm10", &[0xC5, 0x09, 0xE5, 0xD5]),
        (b"vptest %%xmm1, %%xmm0", &[0xC4, 0xE2, 0x79, 0x17, 0xC1]),
        (b"vptest %%ymm1, %%ymm0", &[0xC4, 0xE2, 0x7D, 0x17, 0xC1]),
        (b"vptest (%%rax), %%ymm3", &[0xC4, 0xE2, 0x7D, 0x17, 0x18]),
        (b"vmovntdqa (%%rsi), %%ymm0", &[0xC4, 0xE2, 0x7D, 0x2A, 0x06]),
        (b"vmovntdqa 32(%%rdi), %%xmm3", &[0xC4, 0xE2, 0x79, 0x2A, 0x5F, 0x20]),
        (b"vmovntdqa (%%r11), %%ymm12", &[0xC4, 0x42, 0x7D, 0x2A, 0x23]),
        // The word element pair takes the 0F map, with the general
        // register in ModRM.reg for the extract and in r/m for the insert.
        (b"pextrw $3, %%xmm0, %%eax", &[0x66, 0x0F, 0xC5, 0xC0, 0x03]),
        (b"pextrw $7, %%xmm9, %%r10d", &[0x66, 0x45, 0x0F, 0xC5, 0xD1, 0x07]),
        (b"pinsrw $2, %%eax, %%xmm3", &[0x66, 0x0F, 0xC4, 0xD8, 0x02]),
        (b"pinsrw $5, %%r11d, %%xmm12", &[0x66, 0x45, 0x0F, 0xC4, 0xE3, 0x05]),
    ];
    for (tmpl, want) in cases {
        assert_eq!(
            asm_bytes(tmpl),
            *want,
            "{}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// GFNI outside AVX-512: the legacy-SSE forms (128-bit, xmm0..15) and the
/// VEX ones (128/256-bit). The affine transforms operate on qword
/// elements, which VEX spells as W=1 and the legacy encoding leaves
/// implicit; the field multiply operates on bytes and takes W=0.
#[test]
fn gfni_ops() {
    #[rustfmt::skip]
    let cases: &[(&[u8], &[u8])] = &[
        (b"gf2p8affineqb $0x2c, %%xmm4, %%xmm5", &[0x66, 0x0F, 0x3A, 0xCE, 0xEC, 0x2C]),
        (b"gf2p8affineqb $0x00, %%xmm12, %%xmm3",
         &[0x66, 0x41, 0x0F, 0x3A, 0xCE, 0xDC, 0x00]),
        (b"gf2p8affineinvqb $0xe2, %%xmm2, %%xmm13",
         &[0x66, 0x44, 0x0F, 0x3A, 0xCF, 0xEA, 0xE2]),
        (b"gf2p8affineinvqb $0x63, %%xmm11, %%xmm14",
         &[0x66, 0x45, 0x0F, 0x3A, 0xCF, 0xF3, 0x63]),
        (b"gf2p8affineqb $0x5a, 64(%%rdi), %%xmm7",
         &[0x66, 0x0F, 0x3A, 0xCE, 0x7F, 0x40, 0x5A]),
        (b"gf2p8affineqb $0x5a, 8(%%rax,%%r13,4), %%xmm9",
         &[0x66, 0x46, 0x0F, 0x3A, 0xCE, 0x4C, 0xA8, 0x08, 0x5A]),
        (b"gf2p8affineinvqb $0xff, (%%r12), %%xmm0",
         &[0x66, 0x41, 0x0F, 0x3A, 0xCF, 0x04, 0x24, 0xFF]),
        (b"gf2p8mulb %%xmm1, %%xmm0", &[0x66, 0x0F, 0x38, 0xCF, 0xC1]),
        (b"gf2p8mulb %%xmm9, %%xmm10", &[0x66, 0x45, 0x0F, 0x38, 0xCF, 0xD1]),
        (b"gf2p8mulb 32(%%r12), %%xmm3", &[0x66, 0x41, 0x0F, 0x38, 0xCF, 0x5C, 0x24, 0x20]),
        (b"gf2p8mulb (%%rbp,%%rsi,8), %%xmm15",
         &[0x66, 0x44, 0x0F, 0x38, 0xCF, 0x7C, 0xF5, 0x00]),
        (b"vgf2p8affineqb $0x2c, %%xmm4, %%xmm15, %%xmm15",
         &[0xC4, 0x63, 0x81, 0xCE, 0xFC, 0x2C]),
        (b"vgf2p8affineinvqb $0x00, %%xmm2, %%xmm15, %%xmm15",
         &[0xC4, 0x63, 0x81, 0xCF, 0xFA, 0x00]),
        (b"vgf2p8affineqb $0x05, %%xmm1, %%xmm14, %%xmm14",
         &[0xC4, 0x63, 0x89, 0xCE, 0xF1, 0x05]),
        (b"vgf2p8affineqb $0x2c, %%ymm4, %%ymm15, %%ymm15",
         &[0xC4, 0x63, 0x85, 0xCE, 0xFC, 0x2C]),
        (b"vgf2p8affineinvqb $0xe2, %%ymm0, %%ymm13, %%ymm13",
         &[0xC4, 0x63, 0x95, 0xCF, 0xE8, 0xE2]),
        (b"vgf2p8affineqb $0x5a, 48(%%rdx), %%ymm1, %%ymm10",
         &[0xC4, 0x63, 0xF5, 0xCE, 0x52, 0x30, 0x5A]),
        (b"vgf2p8affineinvqb $0x5a, 8(%%r14,%%r13,4), %%xmm0, %%xmm15",
         &[0xC4, 0x03, 0xF9, 0xCF, 0x7C, 0xAE, 0x08, 0x5A]),
        (b"vgf2p8mulb %%xmm1, %%xmm2, %%xmm3", &[0xC4, 0xE2, 0x69, 0xCF, 0xD9]),
        (b"vgf2p8mulb %%xmm11, %%xmm12, %%xmm13", &[0xC4, 0x42, 0x19, 0xCF, 0xEB]),
        (b"vgf2p8mulb %%ymm11, %%ymm12, %%ymm13", &[0xC4, 0x42, 0x1D, 0xCF, 0xEB]),
        (b"vgf2p8mulb (%%rax), %%ymm0, %%ymm15", &[0xC4, 0x62, 0x7D, 0xCF, 0x38]),
        (b"vgf2p8mulb 64(%%r12,%%rbx,2), %%ymm8, %%ymm9",
         &[0xC4, 0x42, 0x3D, 0xCF, 0x4C, 0x5C, 0x40]),
    ];
    for (tmpl, want) in cases {
        assert_eq!(
            asm_bytes(tmpl),
            *want,
            "{}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// The sign-mask extracts: the general register is ModRM.reg and the
/// vector r/m, so a high general register sets REX.R and a high vector
/// REX.B. Bytes from `llvm-mc --triple=x86_64 --show-encoding`.
#[test]
fn sign_mask_rows() {
    #[rustfmt::skip]
    let cases: &[(&[u8], &[u8])] = &[
        (b"pmovmskb %%xmm0, %%eax", &[0x66, 0x0F, 0xD7, 0xC0]),
        (b"pmovmskb %%xmm14, %%r11d", &[0x66, 0x45, 0x0F, 0xD7, 0xDE]),
        (b"movmskps %%xmm3, %%ecx", &[0x0F, 0x50, 0xCB]),
        (b"movmskpd %%xmm9, %%r8d", &[0x66, 0x45, 0x0F, 0x50, 0xC1]),
    ];
    for (tmpl, want) in cases {
        assert_eq!(
            asm_bytes(tmpl),
            *want,
            "{}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// The conversions between the integer and floating forms, register and
/// memory sources, 32- and 64-bit integers, and the float-width and
/// packed ones. A memory integer without a suffix is 32 bits.
#[test]
fn scalar_and_packed_conversion_rows() {
    #[rustfmt::skip]
    let cases: &[(&[u8], &[u8])] = &[
        (b"cvttsd2si %xmm1, %eax", &[0xF2, 0x0F, 0x2C, 0xC1]),
        (b"cvttsd2si %xmm9, %r10", &[0xF2, 0x4D, 0x0F, 0x2C, 0xD1]),
        (b"cvttsd2siq %xmm2, %rax", &[0xF2, 0x48, 0x0F, 0x2C, 0xC2]),
        (b"cvttsd2si (%rdi), %ecx", &[0xF2, 0x0F, 0x2C, 0x0F]),
        (b"cvttsd2si 8(%rdi), %r11", &[0xF2, 0x4C, 0x0F, 0x2C, 0x5F, 0x08]),
        (b"cvttss2si %xmm3, %edx", &[0xF3, 0x0F, 0x2C, 0xD3]),
        (b"cvttss2si (%rsi), %r12", &[0xF3, 0x4C, 0x0F, 0x2C, 0x26]),
        (b"cvtsd2si %xmm15, %esi", &[0xF2, 0x41, 0x0F, 0x2D, 0xF7]),
        (b"cvtsd2si (%rdi,%rcx,8), %rdi", &[0xF2, 0x48, 0x0F, 0x2D, 0x3C, 0xCF]),
        (b"cvtss2si %xmm4, %r13d", &[0xF3, 0x44, 0x0F, 0x2D, 0xEC]),
        (b"cvtss2si 4(%rsi), %rbx", &[0xF3, 0x48, 0x0F, 0x2D, 0x5E, 0x04]),
        (b"cvtsi2sd %eax, %xmm0", &[0xF2, 0x0F, 0x2A, 0xC0]),
        (b"cvtsi2sd %r9, %xmm10", &[0xF2, 0x4D, 0x0F, 0x2A, 0xD1]),
        (b"cvtsi2sdl (%rdx), %xmm1", &[0xF2, 0x0F, 0x2A, 0x0A]),
        (b"cvtsi2sdq (%rcx), %xmm11", &[0xF2, 0x4C, 0x0F, 0x2A, 0x19]),
        (b"cvtsi2ss %ecx, %xmm2", &[0xF3, 0x0F, 0x2A, 0xD1]),
        (b"cvtsi2ssq %rdx, %xmm3", &[0xF3, 0x48, 0x0F, 0x2A, 0xDA]),
        (b"cvtsi2ssl 4(%rdx), %xmm12", &[0xF3, 0x44, 0x0F, 0x2A, 0x62, 0x04]),
        (b"cvtsi2sd (%rax), %xmm0", &[0xF2, 0x0F, 0x2A, 0x00]),
        (b"cvtsd2ss %xmm1, %xmm2", &[0xF2, 0x0F, 0x5A, 0xD1]),
        (b"cvtss2sd (%rsi), %xmm13", &[0xF3, 0x44, 0x0F, 0x5A, 0x2E]),
        (b"cvtpd2ps %xmm3, %xmm4", &[0x66, 0x0F, 0x5A, 0xE3]),
        (b"cvtps2pd %xmm5, %xmm14", &[0x44, 0x0F, 0x5A, 0xF5]),
        (b"cvtdq2pd (%rdi), %xmm6", &[0xF3, 0x0F, 0xE6, 0x37]),
        (b"cvtpd2dq %xmm7, %xmm8", &[0xF2, 0x44, 0x0F, 0xE6, 0xC7]),
        (b"cvttpd2dq %xmm9, %xmm10", &[0x66, 0x45, 0x0F, 0xE6, 0xD1]),
    ];
    for &(src, want) in cases {
        assert_eq!(asm_bytes(src), want, "{}", String::from_utf8_lossy(src));
    }
    for bad in [
        &b"cvttsd2sil %xmm0, %rax"[..],
        b"cvtsi2sd %ax, %xmm0",
        b"cvttsd2si %xmm0, %xmm1",
    ] {
        let got = mode_asm_bytes(super::super::table::Mode::Bits64, bad);
        assert!(got.is_err(), "{}", String::from_utf8_lossy(bad));
    }
}

/// The rows the instruction-set database omits or spells with an explicit
/// ModRM byte: SGX's leaf dispatch (`encls`, `enclu`, `enclv`) and the
/// shadow-stack stores.
#[test]
fn sgx_and_shadow_stack_rows() {
    #[rustfmt::skip]
    let cases: &[(&[u8], &[u8])] = &[
        (b"encls", &[0x0F, 0x01, 0xCF]),
        (b"enclu", &[0x0F, 0x01, 0xD7]),
        (b"enclv", &[0x0F, 0x01, 0xC0]),
        (b"wrssd %%eax, (%%rdi)", &[0x0F, 0x38, 0xF6, 0x07]),
        (b"wrssq %%rax, 8(%%rdi)", &[0x48, 0x0F, 0x38, 0xF6, 0x47, 0x08]),
        (b"wrussd %%r10d, (%%rbx)", &[0x66, 0x44, 0x0F, 0x38, 0xF5, 0x13]),
        (b"aadd %%eax, (%%rdi)", &[0x0F, 0x38, 0xFC, 0x07]),
        (b"aand %%rax, (%%rdi)", &[0x66, 0x48, 0x0F, 0x38, 0xFC, 0x07]),
        (b"movrs (%%rsi), %%rax", &[0x48, 0x0F, 0x38, 0x8B, 0x06]),
    ];
    for (tmpl, want) in cases {
        assert_eq!(
            asm_bytes(tmpl),
            *want,
            "{}",
            core::str::from_utf8(tmpl).unwrap()
        );
    }
}

/// Mnemonics match without regard to case. A token that is not
/// a mnemonic in either case stays unresolved.
#[test]
fn mnemonic_case_is_folded() {
    assert_eq!(asm_bytes(b"NOP"), [0x90]);
    assert_eq!(asm_bytes(b"RET"), [0xC3]);
    assert_eq!(asm_bytes(b"MOVQ %%rax, %%rbx"), [0x48, 0x89, 0xC3]);
    assert_eq!(
        asm_bytes(b"PTEST %%xmm1, %%xmm0"),
        [0x66, 0x0F, 0x38, 0x17, 0xC1]
    );
    // A direct branch to a symbol keeps that shape through the fold.
    let insns = parse_template(b"CALL .Ldo_rebalance").unwrap();
    assert_eq!(insns.len(), 1);
    assert_eq!(insns[0].sym_exprs, [String::from(".Ldo_rebalance")]);
    assert!(parse_template(b"ANNOTATE type=2").is_err());
}

/// `mov %seg, r/m16` (8C) and `mov r/m16, %seg` (8E). A memory operand is
/// 16-bit by opcode, so it takes no operand-size prefix and no REX.W; a
/// 32-bit base adds the address-size prefix, and an 8C register
/// destination keeps the width its name spells, a 64-bit one taking the
/// REX.W row (see `segment_register_move_spellings`). 8E takes no
/// operand-size prefix.
#[test]
fn segment_register_moves() {
    let sreg = |n: u8| Concrete::Reg {
        reg: SEG_BASE + n,
        size: AsmRegSize::Word,
    };
    let gp = |reg: u8, size: AsmRegSize| Concrete::Reg { reg, size };
    let mem = |base: u8, index: Option<u8>, scale: u8, disp: i32| Concrete::Mem {
        base,
        index,
        scale,
        disp,
        size: AsmRegSize::Word,
    };
    let e = |addr: u8, ops: &[Concrete]| {
        let mut c = Vec::new();
        encode_in(
            &mut c,
            super::super::table::Mode::Bits64,
            addr,
            Mnemonic::Mov,
            Some(AsmRegSize::Word),
            ops,
        )
        .unwrap();
        c
    };
    // movw %cs, 4(%eax) / 4(%rax): the 32-bit base takes 0x67.
    assert_eq!(
        e(4, &[sreg(1), mem(0, None, 1, 4)]),
        [0x67, 0x8C, 0x48, 0x04]
    );
    assert_eq!(e(8, &[sreg(1), mem(0, None, 1, 4)]), [0x8C, 0x48, 0x04]);
    // movw %ds, 8(%r12,%rbx,4): a high base takes REX.B, not REX.W.
    assert_eq!(
        e(8, &[sreg(3), mem(12, Some(3), 4, 8)]),
        [0x41, 0x8C, 0x5C, 0x9C, 0x08]
    );
    // movw 4(%rax), %ds loads the selector.
    assert_eq!(e(8, &[mem(0, None, 1, 4), sreg(3)]), [0x8E, 0x58, 0x04]);
    // The register forms: the 8C destination width alone selects 0x66.
    let mov = |ops: &[Concrete]| enc(Mnemonic::Mov, None, ops);
    assert_eq!(mov(&[sreg(3), gp(0, AsmRegSize::Word)]), [0x66, 0x8C, 0xD8]);
    assert_eq!(mov(&[sreg(1), gp(0, AsmRegSize::Long)]), [0x8C, 0xC8]);
    // mov %ds, %rax / mov %rax, %ds: the REX.W row.
    assert_eq!(mov(&[sreg(3), gp(0, AsmRegSize::Quad)]), [0x48, 0x8C, 0xD8]);
    assert_eq!(mov(&[gp(0, AsmRegSize::Quad), sreg(3)]), [0x48, 0x8E, 0xD8]);
    // mov %ax, %ds / mov %eax, %ds: 8E reads 16 bits whatever the name.
    assert_eq!(mov(&[gp(0, AsmRegSize::Word), sreg(3)]), [0x8E, 0xD8]);
    assert_eq!(mov(&[gp(0, AsmRegSize::Long), sreg(3)]), [0x8E, 0xD8]);
    // A high GPR takes REX.B in both directions; %r8w keeps 8C's 0x66.
    assert_eq!(mov(&[sreg(4), gp(8, AsmRegSize::Quad)]), [0x49, 0x8C, 0xE0]);
    assert_eq!(mov(&[sreg(4), gp(8, AsmRegSize::Long)]), [0x41, 0x8C, 0xE0]);
    assert_eq!(
        mov(&[sreg(4), gp(8, AsmRegSize::Word)]),
        [0x66, 0x41, 0x8C, 0xE0]
    );
    assert_eq!(mov(&[gp(8, AsmRegSize::Quad), sreg(4)]), [0x49, 0x8E, 0xE0]);
    assert_eq!(mov(&[gp(8, AsmRegSize::Word), sreg(4)]), [0x41, 0x8E, 0xE0]);
}

/// A 32-bit base or index takes the `67` address-size prefix in 64-bit
/// mode, ahead of the operand-size prefix and REX.
#[test]
fn address_size_prefix_follows_the_base_register_width() {
    let forms: &[(&[u8], &[u8])] = &[
        (b"movl 2(%eax), %ebx", &[0x67, 0x8B, 0x58, 0x02]),
        (b"movl (%eax), %ebx", &[0x67, 0x8B, 0x18]),
        (b"movl (%eax,%ecx,4), %ebx", &[0x67, 0x8B, 0x1C, 0x88]),
        (
            b"movl 8(%eax,%ecx,8), %ebx",
            &[0x67, 0x8B, 0x5C, 0xC8, 0x08],
        ),
        (b"movl 2(%r8d), %ebx", &[0x67, 0x41, 0x8B, 0x58, 0x02]),
        (b"movl (%r8d,%r9d,2), %ebx", &[0x67, 0x43, 0x8B, 0x1C, 0x48]),
        (b"movl 2(%esp), %ebx", &[0x67, 0x8B, 0x5C, 0x24, 0x02]),
        (b"movl 2(%ebp), %ebx", &[0x67, 0x8B, 0x5D, 0x02]),
        (b"movq 2(%eax), %rbx", &[0x67, 0x48, 0x8B, 0x58, 0x02]),
        (b"movw 2(%eax), %bx", &[0x67, 0x66, 0x8B, 0x58, 0x02]),
        (b"movb 2(%eax), %bl", &[0x67, 0x8A, 0x58, 0x02]),
        (b"leal 4(%eax), %ebx", &[0x67, 0x8D, 0x58, 0x04]),
        (b"addl $1, 2(%eax)", &[0x67, 0x83, 0x40, 0x02, 0x01]),
        (b"movl %ebx, 2(%eax)", &[0x67, 0x89, 0x58, 0x02]),
        (b"movl %gs:2(%eax), %ebx", &[0x65, 0x67, 0x8B, 0x58, 0x02]),
        // A 64-bit base is the mode default and takes no prefix.
        (b"movl 2(%rax), %ebx", &[0x8B, 0x58, 0x02]),
        (b"movl (%rax,%rcx,4), %ebx", &[0x8B, 0x1C, 0x88]),
    ];
    for (text, want) in forms {
        assert_eq!(
            asm_bytes(text),
            *want,
            "{}",
            core::str::from_utf8(text).unwrap()
        );
    }
}

/// The registers of an ABI are overwritten when the inputs were read.
#[test]
fn an_input_can_have_a_register_that_is_overwritten_late() {
    use crate::badc_codegen::ir::{AsmConstraint as C, AsmOperand};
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
        regs: 0,
    };
    let t = crate::badc_codegen::target::Target::LinuxX64;
    let assign = |ops: &[AsmOperand], late| {
        assign_operand_regs(ops, 0x0fc7, 0xffff, late, &|_| None, &|_| false, t)
    };
    let all = (0x0fc7, 0xffff);
    assert_eq!(
        assign(&[op(C::Fp, false); 2], all).unwrap(),
        [Some(15), Some(14)]
    );
    assert!(assign(&[op(C::Fp, false)], (0, 0)).is_err());
    assert!(assign(&[op(C::Fp, true)], all).is_err());
    // rbx and r12 to r15 keep their values, and an operand has a named one for itself.
    let mut seven = [op(C::Reg, false); 7];
    seven[6] = op(C::Fixed(11), false);
    let got = assign(&seven, all).unwrap();
    assert_eq!(got, [3, 12, 13, 14, 15, 10, 11].map(Some));
}

/// `Q` is one of the registers whose second byte has a name.
#[test]
fn an_operand_can_need_a_register_with_a_named_second_byte() {
    use crate::badc_codegen::asm::{X86_ABCD, asm_register_mask, parse_asm_constraint};
    use crate::badc_codegen::ir::{AsmConstraint as C, AsmOperand};
    use crate::badc_codegen::target::Target;
    let t = Target::LinuxX64;
    let of = |cstr: &str| {
        let (constraint, _) = parse_asm_constraint(cstr, cstr.starts_with('='), 0, true).unwrap();
        (constraint, asm_register_mask(t, constraint, cstr))
    };
    assert_eq!(of("Q"), (C::Reg, X86_ABCD));
    assert_eq!(of("=&Q"), (C::Reg, X86_ABCD));
    assert_eq!(of("Qm"), (C::Reg, X86_ABCD));
    assert_eq!(
        of("Qi"),
        (
            C::RegOrImm {
                reg: None,
                imm: 'i'
            },
            X86_ABCD
        )
    );
    assert_eq!(of("Qr"), (C::Reg, 0));
    assert_eq!(of("q"), (C::Reg, 0));
    let op = |constraint, regs| AsmOperand {
        constraint,
        is_output: false,
        is_rw: false,
        width: 4,
        seg: crate::badc_codegen::ir::AsmSeg::None,
        static_arg: false,
        value: false,
        volatile_object: false,
        early_clobber: false,
        regs,
    };
    let assign = |ops: &[AsmOperand], clobbered| {
        assign_operand_regs(ops, clobbered, 0, (0, 0), &|_| None, &|_| false, t)
    };
    // It chooses first, and any other operand takes what is left.
    let ops = [
        op(C::Reg, 0),
        op(C::Fixed(0), 0),
        op(C::Reg, X86_ABCD),
        op(C::Reg, 0),
    ];
    let got = assign(&ops, 0).unwrap();
    assert_eq!(got, [2, 0, 1, 6].map(Some));
    assert_eq!(assign(&ops[2..3], 0b0111).unwrap(), [Some(3)]);
    assert!(assign(&ops[2..3], 0b1111).is_err());
}
