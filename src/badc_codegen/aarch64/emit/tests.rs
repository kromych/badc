mod asm_scratch_tests {
    use super::super::super::ir::{AsmBlock, AsmConstraint, AsmOperand, AsmSeg};
    use super::*;

    /// `asm(template :: "r"(0))`, or with `mem` the operand `"m"`.
    fn asm_func(template: &str, mem: bool) -> FunctionSsa {
        let asm = AsmBlock {
            template: template.as_bytes().to_vec(),
            operands: alloc::vec![AsmOperand {
                constraint: if mem {
                    AsmConstraint::Mem
                } else {
                    AsmConstraint::Reg
                },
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
            clobber_regs: 0,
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
    /// d8-d15 are AAPCS64 callee-saved and reach the mask like any other
    /// SIMD register.
    #[test]
    fn only_the_preserved_clobbers_are_saved() {
        let asm = AsmBlock {
            template: b"nop".to_vec(),
            operands: alloc::vec![],
            clobber_regs: (1 << 0) | (1 << 1) | (1 << 20),
            clobber_fp_regs: (1 << 0) | (1 << 8),
            late_clobbers: (0, 0),
            clobber_memory: true,
            basic: false,
            volatile: true,
        };
        let fixed = crate::badc_codegen::FixedRegs::NONE;
        let free = asm_save_masks(&asm, &[], fixed, (0, 0)).unwrap();
        assert_eq!(free, (0, 0), "a free clobber set saves nothing");
        let held = asm_save_masks(&asm, &[], fixed, (1 << 20, 1 << 8)).unwrap();
        assert_eq!(held, (1 << 20, 1 << 8), "the mask's registers are saved");
    }

    /// A no-op template reserves no frame scratch; the same statement
    /// with one instruction and a memory operand reserves its save and
    /// capture slots, and one whose register operand binds to its value's
    /// own register reserves none.
    #[test]
    fn noop_template_needs_no_scratch() {
        let bytes = |t: &str, mem: bool| {
            let func = asm_func(t, mem);
            let alloc = crate::badc_codegen::ssa::reg_alloc::allocate(
                &func,
                crate::badc_codegen::target::Target::LinuxAarch64,
                crate::badc_codegen::FixedRegs::NONE,
            );
            asm_scratch_bytes(&func, &alloc, crate::badc_codegen::FixedRegs::NONE)
        };
        assert_eq!(bytes("", true), 0);
        assert_eq!(bytes("// note ;", true), 0);
        assert!(bytes("nop", true) > 0);
        assert_eq!(bytes("nop", false), 0);
    }
}

use super::*;
use crate::Compiler;
use crate::badc_codegen::asm::AsmSectionSink;
use crate::badc_codegen::asm::GNU_A64;

const ELF: crate::badc_codegen::target::BinaryFormat =
    crate::badc_codegen::target::BinaryFormat::Elf;

/// File-scope section instructions referencing symbols: same-section
/// branches, `adr`, and the literal `ldr` fold with no relocation; `adrp` /
/// `:lo12:` / `bl ext` keep theirs.
#[test]
fn file_scope_a64_symbol_relocs_assemble() {
    use crate::badc_codegen::asm::extract_file_scope_asm_sections;
    use crate::badc_codegen::asm::materialize_asm_sections;
    use crate::badc_codegen::asm::{AsmRelocKind, AsmSectionTarget};
    let text = ".pushsection .t,\"ax\"\nf1:\n1:\ncbz x0, 2f\nb 1b\n2:\nb.eq 1b\n\
                tbz x0, #3, 1b\nadr x1, 2b\nldr x2, 2b\nadrp x3, ext_obj\n\
                add x3, x3, :lo12:ext_obj\nldr x4, [x3, :lo12:ext_obj]\n\
                ldrb w5, [x3, :lo12:ext_obj]\nbl ext_func\nret\n.popsection\n";
    let mut blocks = extract_file_scope_asm_sections(text, GNU_A64).unwrap();
    encode_a64_file_asm_section_code(&mut blocks, ELF).unwrap();
    let mut sink = AsmSectionSink::default();
    materialize_asm_sections(
        &blocks,
        &crate::badc_codegen::asm::AsmOperandResolver::NONE,
        &|_| None,
        &|_| None,
        true,
        &mut sink,
    )
    .unwrap();
    // The word at each instruction.
    let want_words: [u32; 12] = [
        0xb4000040, // cbz x0, 2f (+8)
        0x17ffffff, // b 1b (-4)
        0x54ffffc0, // b.eq 1b (-8)
        0x361fffa0, // tbz x0,#3,1b (-12)
        0x10ffffc1, // adr x1, 2b (-8)
        0x58ffffa2, // ldr x2, 2b (-12)
        0x90000003, // adrp x3, ext_obj
        0x91000063, // add x3, x3, :lo12:ext_obj
        0xf9400064, // ldr x4, [x3, :lo12:ext_obj]
        0x39400065, // ldrb w5, [x3, :lo12:ext_obj]
        0x94000000, // bl ext_func
        0xd65f03c0, // ret
    ];
    let bytes: Vec<u8> = want_words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let sec = sink
        .sections()
        .iter()
        .find(|s| s.name == ".t")
        .expect("`.t` emitted");
    assert_eq!(sec.bytes, bytes);
    let kinds: Vec<(u32, AsmRelocKind, &str)> = sec
        .relocs
        .iter()
        .map(|r| {
            let AsmSectionTarget::Symbol(n) = &r.target else {
                panic!("symbol target expected, got {:?}", r.target)
            };
            (r.offset, r.kind, n.as_str())
        })
        .collect();
    assert_eq!(
        kinds,
        vec![
            (24, AsmRelocKind::A64AdrpPage21, "ext_obj"),
            (28, AsmRelocKind::A64AddLo12, "ext_obj"),
            (32, AsmRelocKind::A64LdstLo12(8), "ext_obj"),
            (36, AsmRelocKind::A64LdstLo12(1), "ext_obj"),
            (40, AsmRelocKind::A64Branch26 { link: true }, "ext_func"),
        ]
    );
}

/// The SIMD forms the crypto and CRC units need: the bit-select group,
/// shift-and-insert by immediate across every arrangement, the SHA1 / SHA512
/// updates, register-pair load/store in the s / d / q views with all three
/// addressing modes, and the `mov` aliases of the element insert / duplicate
/// / extract forms.
#[test]
fn file_scope_a64_simd_assemble() {
    use crate::badc_codegen::asm::extract_file_scope_asm_sections;
    use crate::badc_codegen::asm::materialize_asm_sections;
    let text = ".pushsection .t,\"ax\"\n\
                bsl v1.16b, v2.16b, v3.16b\n\
                bit v1.16b, v2.16b, v3.16b\n\
                bif v2.16b, v7.16b, v22.16b\n\
                bsl v1.8b, v2.8b, v3.8b\n\
                bif v5.8b, v6.8b, v11.8b\n\
                sri v1.4s, v17.4s, #20\n\
                sri v1.4s, v17.4s, #1\n\
                sri v1.4s, v4.4s, #32\n\
                sri v3.8b, v17.8b, #1\n\
                sri v3.8b, v17.8b, #8\n\
                sri v3.8h, v17.8h, #16\n\
                sri v3.2d, v17.2d, #64\n\
                sri v3.2d, v17.2d, #1\n\
                sri v3.16b, v17.16b, #3\n\
                sha1su0 v0.4s, v1.4s, v2.4s\n\
                sha1su1 v0.4s, v3.4s\n\
                sha512h q3, q6, v7.2d\n\
                sha512h2 q3, q1, v0.2d\n\
                sha512su0 v0.2d, v1.2d\n\
                sha512su1 v0.2d, v2.2d, v5.2d\n\
                ldp q0, q1, [x2]\n\
                ldp q0, q1, [x2, #16]\n\
                ldp q11, q12, [x3], #0x20\n\
                ldp q16, q17, [x4, #-128]!\n\
                ldp q18, q19, [x5, #-96]\n\
                stp q0, q1, [x2]\n\
                stp q6, q7, [sp, #32]\n\
                stp q11, q12, [x3], #0x20\n\
                stp q16, q17, [x4, #-128]!\n\
                ldp s0, s1, [x2, #8]\n\
                ldp d0, d1, [x2, #16]\n\
                stp d2, d3, [x2, #-16]!\n\
                sli v1.4s, v17.4s, #20\n\
                sli v3.8b, v17.8b, #0\n\
                sli v3.2d, v17.2d, #63\n\
                sri v1.2s, v2.2s, #12\n\
                sri v1.4h, v2.4h, #5\n\
                mov d19, v0.d[1]\n\
                mov s3, v7.s[2]\n\
                mov v17.d[1], v19.d[0]\n\
                mov v2.h[2], v5.h[0]\n\
                mov v2.b[15], v5.b[3]\n\
                mov v2.s[1], v5.s[3]\n\
                ins v17.d[1], v19.d[0]\n\
                dup d19, v0.d[1]\n\
                mov v3.d[0], x5\n\
                mov x5, v3.d[1]\n\
                mov w5, v3.s[2]\n\
                .popsection\n";
    let mut blocks = extract_file_scope_asm_sections(text, GNU_A64).unwrap();
    encode_a64_file_asm_section_code(&mut blocks, ELF).unwrap();
    let mut sink = AsmSectionSink::default();
    materialize_asm_sections(
        &blocks,
        &crate::badc_codegen::asm::AsmOperandResolver::NONE,
        &|_| None,
        &|_| None,
        true,
        &mut sink,
    )
    .unwrap();
    let want_words: [u32; 48] = [
        0x6e631c41, // bsl v1.16b, v2.16b, v3.16b
        0x6ea31c41, // bit v1.16b, v2.16b, v3.16b
        0x6ef61ce2, // bif v2.16b, v7.16b, v22.16b
        0x2e631c41, // bsl v1.8b, v2.8b, v3.8b
        0x2eeb1cc5, // bif v5.8b, v6.8b, v11.8b
        0x6f2c4621, // sri v1.4s, v17.4s, #20
        0x6f3f4621, // sri v1.4s, v17.4s, #1
        0x6f204481, // sri v1.4s, v4.4s, #32
        0x2f0f4623, // sri v3.8b, v17.8b, #1
        0x2f084623, // sri v3.8b, v17.8b, #8
        0x6f104623, // sri v3.8h, v17.8h, #16
        0x6f404623, // sri v3.2d, v17.2d, #64
        0x6f7f4623, // sri v3.2d, v17.2d, #1
        0x6f0d4623, // sri v3.16b, v17.16b, #3
        0x5e023020, // sha1su0 v0.4s, v1.4s, v2.4s
        0x5e281860, // sha1su1 v0.4s, v3.4s
        0xce6780c3, // sha512h q3, q6, v7.2d
        0xce608423, // sha512h2 q3, q1, v0.2d
        0xcec08020, // sha512su0 v0.2d, v1.2d
        0xce658840, // sha512su1 v0.2d, v2.2d, v5.2d
        0xad400440, // ldp q0, q1, [x2]
        0xad408440, // ldp q0, q1, [x2, #16]
        0xacc1306b, // ldp q11, q12, [x3], #0x20
        0xadfc4490, // ldp q16, q17, [x4, #-128]!
        0xad7d4cb2, // ldp q18, q19, [x5, #-96]
        0xad000440, // stp q0, q1, [x2]
        0xad011fe6, // stp q6, q7, [sp, #32]
        0xac81306b, // stp q11, q12, [x3], #0x20
        0xadbc4490, // stp q16, q17, [x4, #-128]!
        0x2d410440, // ldp s0, s1, [x2, #8]
        0x6d410440, // ldp d0, d1, [x2, #16]
        0x6dbf0c42, // stp d2, d3, [x2, #-16]!
        0x6f345621, // sli v1.4s, v17.4s, #20
        0x2f085623, // sli v3.8b, v17.8b, #0
        0x6f7f5623, // sli v3.2d, v17.2d, #63
        0x2f344441, // sri v1.2s, v2.2s, #12
        0x2f1b4441, // sri v1.4h, v2.4h, #5
        0x5e180413, // mov d19, v0.d[1]
        0x5e1404e3, // mov s3, v7.s[2]
        0x6e180671, // mov v17.d[1], v19.d[0]
        0x6e0a04a2, // mov v2.h[2], v5.h[0]
        0x6e1f1ca2, // mov v2.b[15], v5.b[3]
        0x6e0c64a2, // mov v2.s[1], v5.s[3]
        0x6e180671, // ins v17.d[1], v19.d[0]
        0x5e180413, // dup d19, v0.d[1]
        0x4e081ca3, // mov v3.d[0], x5
        0x4e183c65, // mov x5, v3.d[1]
        0x0e143c65, // mov w5, v3.s[2]
    ];
    let bytes: Vec<u8> = want_words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let sec = sink
        .sections()
        .iter()
        .find(|s| s.name == ".t")
        .expect("`.t` emitted");
    assert_eq!(sec.bytes, bytes);
}

/// Lane broadcast to a vector, the SIMD bit reverse, and `uxtw`. The
/// broadcast shares the scalar form's imm5 but takes Q from the
/// arrangement; `rbit` is byte arrangements only; `uxtw` is the 32-bit
/// `orr`, whose W-register write does the widening.
#[test]
fn file_scope_a64_dup_rbit_uxtw_assemble() {
    use crate::badc_codegen::asm::extract_file_scope_asm_sections;
    use crate::badc_codegen::asm::materialize_asm_sections;
    let text = ".pushsection .t,\"ax\"\n\
                dup v12.4s, v14.s[0]\n\
                dup v0.4s, v0.s[3]\n\
                dup v31.2s, v31.s[1]\n\
                dup v1.8h, v2.h[7]\n\
                dup v1.4h, v2.h[3]\n\
                dup v3.16b, v4.b[15]\n\
                dup v3.8b, v4.b[0]\n\
                dup v5.2d, v6.d[1]\n\
                rbit v16.16b, v0.16b\n\
                rbit v0.8b, v1.8b\n\
                rbit v31.16b, v31.16b\n\
                uxtw x5, w5\n\
                uxtw x0, w1\n\
                .popsection\n";
    let mut blocks = extract_file_scope_asm_sections(text, GNU_A64).unwrap();
    encode_a64_file_asm_section_code(&mut blocks, ELF).unwrap();
    let mut sink = AsmSectionSink::default();
    materialize_asm_sections(
        &blocks,
        &crate::badc_codegen::asm::AsmOperandResolver::NONE,
        &|_| None,
        &|_| None,
        true,
        &mut sink,
    )
    .unwrap();
    let want_words: [u32; 13] = [
        0x4e0405cc, // dup v12.4s, v14.s[0]
        0x4e1c0400, // dup v0.4s, v0.s[3]
        0x0e0c07ff, // dup v31.2s, v31.s[1]
        0x4e1e0441, // dup v1.8h, v2.h[7]
        0x0e0e0441, // dup v1.4h, v2.h[3]
        0x4e1f0483, // dup v3.16b, v4.b[15]
        0x0e010483, // dup v3.8b, v4.b[0]
        0x4e1804c5, // dup v5.2d, v6.d[1]
        0x6e605810, // rbit v16.16b, v0.16b
        0x2e605820, // rbit v0.8b, v1.8b
        0x6e605bff, // rbit v31.16b, v31.16b
        0x2a0503e5, // uxtw x5, w5
        0x2a0103e0, // uxtw x0, w1
    ];
    let bytes: Vec<u8> = want_words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let sec = sink
        .sections()
        .iter()
        .find(|s| s.name == ".t")
        .expect("`.t` emitted");
    assert_eq!(sec.bytes, bytes);
}

/// A relocation specifier may carry an optional `#` and a constant
/// addend: `add x1, x2, #:lo12:sym` is 0x91000041 with ADD_ABS_LO12_NC, and
/// the addend rides the relocation rather than the immediate field.
#[test]
fn file_scope_a64_hash_lo12_assembles() {
    use crate::badc_codegen::asm::extract_file_scope_asm_sections;
    use crate::badc_codegen::asm::materialize_asm_sections;
    use crate::badc_codegen::asm::{AsmRelocKind, AsmSectionTarget};
    let text = ".pushsection .t,\"ax\"\n\
                add x1, x2, #:lo12:sym\n\
                add x1, x2, :lo12:sym\n\
                add sp, x0, #:lo12:sym2 + 4096\n\
                ldr x4, [x3, #:lo12:sym]\n.popsection\n";
    let mut blocks = extract_file_scope_asm_sections(text, GNU_A64).unwrap();
    encode_a64_file_asm_section_code(&mut blocks, ELF).unwrap();
    let mut sink = AsmSectionSink::default();
    materialize_asm_sections(
        &blocks,
        &crate::badc_codegen::asm::AsmOperandResolver::NONE,
        &|_| None,
        &|_| None,
        true,
        &mut sink,
    )
    .unwrap();
    let want_words: [u32; 4] = [0x91000041, 0x91000041, 0x9100001f, 0xf9400064];
    let bytes: Vec<u8> = want_words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let sec = sink
        .sections()
        .iter()
        .find(|s| s.name == ".t")
        .expect("`.t` emitted");
    assert_eq!(sec.bytes, bytes);
    let kinds: Vec<(u32, AsmRelocKind, &str, i64)> = sec
        .relocs
        .iter()
        .map(|r| {
            let AsmSectionTarget::Symbol(n) = &r.target else {
                panic!("symbol target expected, got {:?}", r.target)
            };
            (r.offset, r.kind, n.as_str(), r.addend)
        })
        .collect();
    assert_eq!(
        kinds,
        vec![
            (0, AsmRelocKind::A64AddLo12, "sym", 0),
            (4, AsmRelocKind::A64AddLo12, "sym", 0),
            (8, AsmRelocKind::A64AddLo12, "sym2", 4096),
            (12, AsmRelocKind::A64LdstLo12(8), "sym", 0),
        ]
    );
}

/// Materialize one file-scope section and return the sink, for the
/// `:abs_g` cases below.
fn materialize_one_section(text: &str) -> Result<AsmSectionSink, alloc::string::String> {
    materialize_one_section_for(text, ELF)
}

/// The same for an object of `format`.
fn materialize_one_section_for(
    text: &str,
    format: crate::badc_codegen::target::BinaryFormat,
) -> Result<AsmSectionSink, alloc::string::String> {
    use crate::badc_codegen::asm::extract_file_scope_asm_sections;
    use crate::badc_codegen::asm::materialize_asm_sections;
    let mut blocks = extract_file_scope_asm_sections(text, GNU_A64).unwrap();
    encode_a64_file_asm_section_code(&mut blocks, format)?;
    let mut sink = AsmSectionSink::default();
    materialize_asm_sections(
        &blocks,
        &crate::badc_codegen::asm::AsmOperandResolver::NONE,
        &|_| None,
        &|_| None,
        true,
        &mut sink,
    )?;
    Ok(sink)
}

/// A bare section name is that section's start, so a `.set` over a
/// section-local difference folds and the `:abs_g` halves resolve at
/// assembly with no relocation. The value is negative, so the signed
/// group's `movz` becomes a `movn` over the complement.
#[test]
fn file_scope_a64_abs_g_over_section_symbol_assembles() {
    let text = ".pushsection .entry.tramp.text,\"ax\"\n\
                tramp_start:\n\
                nop\n\
                nop\n\
                tramp_exit:\n\
                nop\n\
                .popsection\n\
                .pushsection .t,\"ax\"\n\
                .set .Lalias, 0x1000 + tramp_exit - .entry.tramp.text\n\
                movz x5, :abs_g2_s:.Lalias\n\
                movk x5, :abs_g1_nc:.Lalias\n\
                movk x5, :abs_g0_nc:.Lalias\n\
                .set .Lneg, -0xc0d000 + tramp_exit - .entry.tramp.text\n\
                movz x6, :abs_g2_s:.Lneg\n\
                movk x6, :abs_g1_nc:.Lneg\n\
                movk x6, :abs_g0_nc:.Lneg\n\
                .popsection\n";
    let sink = materialize_one_section(text).unwrap();
    let want_words: [u32; 6] = [
        0xd2c00005, // movz x5, #0x0, lsl #32
        0xf2a00005, // movk x5, #0x0, lsl #16
        0xf2820105, // movk x5, #0x1008
        0x92c00006, // movn x6, #0x0, lsl #32   (0x1008 - 0xc0d000 < 0)
        0xf2bfe7e6, // movk x6, #0xff3f, lsl #16
        0xf2860106, // movk x6, #0x3008
    ];
    let bytes: Vec<u8> = want_words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let sec = sink
        .sections()
        .iter()
        .find(|s| s.name == ".t")
        .expect("`.t` emitted");
    assert_eq!(sec.bytes, bytes);
    assert!(
        sec.relocs.is_empty(),
        "a folded `:abs_g` keeps no relocation: {:?}",
        sec.relocs
    );
}

/// A `:abs_g` value that does not fold relocates, one relocation per
/// half, against the named symbol. The placeholder words carry the
/// group's shift and a zero immediate.
#[test]
fn file_scope_a64_abs_g_over_undefined_symbol_relocates() {
    let text = ".pushsection .t,\"ax\"\n\
                .globl ext_sym\n\
                movz x5, :abs_g2_s:ext_sym\n\
                movk x5, :abs_g1_nc:ext_sym\n\
                movk x5, :abs_g0_nc:ext_sym\n\
                movz x6, :abs_g3:ext_sym\n\
                movz x7, :abs_g0:ext_sym\n\
                .popsection\n";
    use crate::badc_codegen::asm::AsmRelocKind;
    let sink = materialize_one_section(text).unwrap();
    let want_words: [u32; 5] = [
        0xd2c00005, // movz x5, #0x0, lsl #32
        0xf2a00005, // movk x5, #0x0, lsl #16
        0xf2800005, // movk x5, #0x0
        0xd2e00006, // movz x6, #0x0, lsl #48
        0xd2800007, // movz x7, #0x0
    ];
    let bytes: Vec<u8> = want_words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let sec = sink
        .sections()
        .iter()
        .find(|s| s.name == ".t")
        .expect("`.t` emitted");
    assert_eq!(sec.bytes, bytes);
    let got: Vec<(u32, AsmRelocKind)> = sec.relocs.iter().map(|r| (r.offset, r.kind)).collect();
    assert_eq!(
        got,
        vec![
            (
                0,
                AsmRelocKind::A64MovwAbs {
                    group: 2,
                    signed: true,
                    check: Some(48)
                }
            ),
            (
                4,
                AsmRelocKind::A64MovwAbs {
                    group: 1,
                    signed: false,
                    check: None
                }
            ),
            (
                8,
                AsmRelocKind::A64MovwAbs {
                    group: 0,
                    signed: false,
                    check: None
                }
            ),
            (
                12,
                AsmRelocKind::A64MovwAbs {
                    group: 3,
                    signed: false,
                    check: None
                }
            ),
            (
                16,
                AsmRelocKind::A64MovwAbs {
                    group: 0,
                    signed: false,
                    check: Some(16)
                }
            ),
        ]
    );
}

/// The checked groups reject a folded value outside the width the
/// specifier names, and the no-check groups truncate: `:abs_g0_s:` admits
/// [-0x8000, 0x8000), `:abs_g0:` admits [0, 0x10000).
#[test]
fn file_scope_a64_abs_g_range_assembles() {
    let one = |insn: &str| {
        materialize_one_section(&alloc::format!(
            ".pushsection .t,\"ax\"\n{insn}\n.popsection\n"
        ))
        .map(|s| {
            let sec = s
                .sections()
                .iter()
                .find(|s| s.name == ".t")
                .expect("`.t` emitted");
            u32::from_le_bytes(sec.bytes[..4].try_into().unwrap())
        })
    };
    // Signed group: the last value in range each way, and the first out.
    assert_eq!(one("movz x5, :abs_g0_s:0x7fff").unwrap(), 0xd28fffe5);
    assert_eq!(one("movz x5, :abs_g0_s:-0x8000").unwrap(), 0x928fffe5);
    assert!(
        one("movz x5, :abs_g0_s:0x8000")
            .unwrap_err()
            .contains("signed value out of range")
    );
    assert!(
        one("movz x5, :abs_g0_s:-0x8001")
            .unwrap_err()
            .contains("signed value out of range")
    );
    // The `_s` groups reach the top of a 48-bit signed value.
    assert_eq!(
        one("movz x5, :abs_g2_s:0x7fffffffffff").unwrap(),
        0xd2cfffe5
    );
    assert!(
        one("movz x5, :abs_g2_s:0x800000000000")
            .unwrap_err()
            .contains("signed value out of range")
    );
    // Unsigned checked group: no negative value, and no value past 2^16.
    assert_eq!(one("movz x5, :abs_g0:0xffff").unwrap(), 0xd29fffe5);
    assert!(
        one("movz x5, :abs_g0:0x10000")
            .unwrap_err()
            .contains("unsigned value out of range")
    );
    assert!(
        one("movz x5, :abs_g0:-1")
            .unwrap_err()
            .contains("unsigned value out of range")
    );
    // No-check groups truncate rather than reject, and keep `movz`
    // for a negative value -- only the signed groups take `movn`.
    assert_eq!(one("movz x5, :abs_g0_nc:0x10000").unwrap(), 0xd2800005);
    assert_eq!(one("movz x5, :abs_g0_nc:-1").unwrap(), 0xd29fffe5);
    assert_eq!(one("movz x5, :abs_g1_nc:0x123456789").unwrap(), 0xd2a468a5);
    assert_eq!(one("movz x5, :abs_g3:-1").unwrap(), 0xd2ffffe5);
}

/// A 32-bit destination clears the operand size bit and admits only
/// the two groups that fit its width, the rest rejected for a `w`
/// register.
#[test]
fn file_scope_a64_abs_g_32bit_register_assembles() {
    let one = |insn: &str| {
        materialize_one_section(&alloc::format!(
            ".pushsection .t,\"ax\"\n{insn}\n.popsection\n"
        ))
        .map(|s| {
            let sec = s
                .sections()
                .iter()
                .find(|s| s.name == ".t")
                .expect("`.t` emitted");
            u32::from_le_bytes(sec.bytes[..4].try_into().unwrap())
        })
    };
    assert_eq!(one("movz w6, :abs_g0_nc:0x5a827999").unwrap(), 0x528f3326);
    assert_eq!(one("movz w6, :abs_g1_nc:0x5a827999").unwrap(), 0x52ab5046);
    assert_eq!(one("movk w6, :abs_g0_nc:0x5a827999").unwrap(), 0x728f3326);
    assert_eq!(one("movk w6, :abs_g1_nc:0x5a827999").unwrap(), 0x72ab5046);
    // A negative signed group takes `movn` at either width.
    assert_eq!(one("movz w6, :abs_g0_s:-0x1234").unwrap(), 0x12824666);
    assert_eq!(one("movz x6, :abs_g0_s:-0x1234").unwrap(), 0x92824666);
    // Groups past the register's width have no encoding.
    for bad in ["movz w6, :abs_g2_nc:0x1", "movz w6, :abs_g3:0x1"] {
        assert!(
            one(bad)
                .unwrap_err()
                .contains("is not allowed for a 32-bit register"),
            "{bad}: {:?}",
            one(bad)
        );
    }
}

/// `_s` applies only to `movz` (a `movk` has no `movn` form to carry a
/// negative value), and there is no `:abs_g3_s:` / `:abs_g3_nc:` /
/// `:abs_g0_s_nc:` spelling.
#[test]
fn file_scope_a64_abs_g_rejects_invalid_operands() {
    let one = |insn: &str| {
        materialize_one_section(&alloc::format!(
            ".pushsection .t,\"ax\"\n{insn}\n.popsection\n"
        ))
        .err()
        .unwrap_or_default()
    };
    assert!(one("movk x5, :abs_g0_s:sym").contains("not allowed on `movk`"));
    for bad in [
        "movz x5, :abs_g3_s:sym",
        "movz x5, :abs_g3_nc:sym",
        "movz x5, :abs_g0_s_nc:sym",
        "movz x5, :abs_g4:sym",
    ] {
        assert!(
            one(bad).contains("unknown relocation modifier"),
            "{bad}: {}",
            one(bad)
        );
    }
    assert!(one("add x5, x5, :abs_g0:sym").contains("outside `movz` or `movk`"));
}

/// The AAELF64 thread-local operators, with and without `#`, take a zero
/// immediate and the relocation the operator names at the instruction:
/// words and relocations as GNU as writes them. A high-12 `add` carries its
/// `lsl #12`, a `movz` / `movk` its group, and `.tlsdesccall` marks the
/// call that follows.
#[test]
fn file_scope_a64_tls_operators_relocate() {
    use crate::badc_codegen::asm::AsmRelocKind;
    use crate::badc_codegen::elf_reloc_types as rt;
    let text = ".pushsection .t,\"ax\"\n\
                add x9, x8, :tprel_hi12:tv\n\
                add x9, x9, :tprel_lo12_nc:tv\n\
                add x9, x9, #:tprel_lo12:tv\n\
                ldr w0, [x9, #:tprel_lo12_nc:tv]\n\
                movz x0, #:tprel_g1:tv\n\
                movk x0, #:tprel_g0_nc:tv\n\
                adrp x0, :gottprel:tv\n\
                ldr x0, [x0, :gottprel_lo12:tv]\n\
                adrp x0, :tlsdesc:tv\n\
                ldr x1, [x0, :tlsdesc_lo12:tv]\n\
                add x0, x0, :tlsdesc_lo12:tv\n\
                .tlsdesccall tv\n\
                blr x1\n\
                add x0, x0, :dtprel_hi12:tv\n\
                movz w0, #:tprel_g0:tv\n\
                adrp x0, :tlsgd:tv\n\
                add x0, x0, :tlsgd_lo12:tv\n\
                .popsection\n";
    let sink = materialize_one_section(text).unwrap();
    let want: [(u32, u32); 16] = [
        (0x91400109, rt::R_AARCH64_TLSLE_ADD_TPREL_HI12),
        (0x91000129, rt::R_AARCH64_TLSLE_ADD_TPREL_LO12_NC),
        (0x91000129, rt::R_AARCH64_TLSLE_ADD_TPREL_LO12),
        (0xb9400120, rt::R_AARCH64_TLSLE_LDST32_TPREL_LO12_NC),
        (0xd2a00000, rt::R_AARCH64_TLSLE_MOVW_TPREL_G1),
        (0xf2800000, rt::R_AARCH64_TLSLE_MOVW_TPREL_G0_NC),
        (0x90000000, rt::R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21),
        (0xf9400000, rt::R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC),
        (0x90000000, rt::R_AARCH64_TLSDESC_ADR_PAGE21),
        (0xf9400001, rt::R_AARCH64_TLSDESC_LD64_LO12),
        (0x91000000, rt::R_AARCH64_TLSDESC_ADD_LO12),
        (0xd63f0020, rt::R_AARCH64_TLSDESC_CALL),
        (0x91400000, rt::R_AARCH64_TLSLD_ADD_DTPREL_HI12),
        (0x52800000, rt::R_AARCH64_TLSLE_MOVW_TPREL_G0),
        (0x90000000, rt::R_AARCH64_TLSGD_ADR_PAGE21),
        (0x91000000, rt::R_AARCH64_TLSGD_ADD_LO12_NC),
    ];
    let sec = (sink.sections().iter())
        .find(|s| s.name == ".t")
        .expect("`.t` emitted");
    let bytes: Vec<u8> = want.iter().flat_map(|w| w.0.to_le_bytes()).collect();
    assert_eq!(sec.bytes, bytes);
    let got: Vec<(u32, AsmRelocKind)> = sec.relocs.iter().map(|r| (r.offset, r.kind)).collect();
    let want: Vec<(u32, AsmRelocKind)> = (want.iter().enumerate())
        .map(|(i, w)| (4 * i as u32, AsmRelocKind::Explicit(w.1)))
        .collect();
    assert_eq!(got, want);
}

/// A relocated `add` takes the shift its operator implies written out, as
/// gcc writes `#:tprel_hi12:v, lsl #12`, and X or W registers, SP among
/// them; the words and relocations are clang's.
#[test]
fn file_scope_a64_relocated_add_forms() {
    use crate::badc_codegen::asm::AsmRelocKind as K;
    use crate::badc_codegen::elf_reloc_types as rt;
    let text = ".pushsection .t,\"ax\"\n\
                add x0, x0, #:tprel_hi12:v, lsl #12\n\
                add x1, x1, #:tprel_lo12_nc:v\n\
                add x2, x2, #:tprel_lo12_nc:v, lsl #0\n\
                add x3, x3, :dtprel_hi12:v, lsl #12\n\
                add w1, w1, #:tprel_hi12:v, lsl #12\n\
                add w1, w1, #:tprel_lo12_nc:v\n\
                add sp, x2, #:lo12:v\n\
                add w3, wsp, #:lo12:v, lsl #0\n\
                add x4, sp, #:dtprel_lo12:v\n\
                .popsection\n";
    let sink = materialize_one_section(text).unwrap();
    let want: [(u32, K); 9] = [
        (0x91400000, K::Explicit(rt::R_AARCH64_TLSLE_ADD_TPREL_HI12)),
        (
            0x91000021,
            K::Explicit(rt::R_AARCH64_TLSLE_ADD_TPREL_LO12_NC),
        ),
        (
            0x91000042,
            K::Explicit(rt::R_AARCH64_TLSLE_ADD_TPREL_LO12_NC),
        ),
        (0x91400063, K::Explicit(rt::R_AARCH64_TLSLD_ADD_DTPREL_HI12)),
        (0x11400021, K::Explicit(rt::R_AARCH64_TLSLE_ADD_TPREL_HI12)),
        (
            0x11000021,
            K::Explicit(rt::R_AARCH64_TLSLE_ADD_TPREL_LO12_NC),
        ),
        (0x9100005f, K::A64AddLo12),
        (0x110003e3, K::A64AddLo12),
        (0x910003e4, K::Explicit(rt::R_AARCH64_TLSLD_ADD_DTPREL_LO12)),
    ];
    let sec = (sink.sections().iter())
        .find(|s| s.name == ".t")
        .expect("`.t` emitted");
    let bytes: Vec<u8> = want.iter().flat_map(|w| w.0.to_le_bytes()).collect();
    assert_eq!(sec.bytes, bytes);
    let got: Vec<(u32, K)> = sec.relocs.iter().map(|r| (r.offset, r.kind)).collect();
    let want: Vec<(u32, K)> = (want.iter().enumerate())
        .map(|(i, w)| (4 * i as u32, w.1))
        .collect();
    assert_eq!(got, want);
}

/// A thread-local operator takes only the instructions AAELF64 gives it a
/// relocation for, and none for a Mach-O or COFF object, which reach
/// thread-local storage through sequences of their own.
#[test]
fn file_scope_a64_tls_operators_reject_other_sites() {
    let one = |insn: &str, format| {
        materialize_one_section_for(
            &alloc::format!(".pushsection .t,\"ax\"\n{insn}\n.popsection\n"),
            format,
        )
        .err()
        .unwrap_or_default()
    };
    for bad in [
        "ldr w0, [x9, :tprel_hi12:tv]",
        "ldr w0, [x9, :tprel_lo12:tv]",
        "movk x0, #:tprel_g1:tv",
        "add x0, w0, :tprel_lo12_nc:tv",
        "add x0, xzr, :tprel_lo12_nc:tv",
        "adrp x0, :tprel_hi12:tv",
        "ldr w1, [x0, :tlsdesc_lo12:tv]",
        "sub x0, x0, :tprel_lo12_nc:tv",
    ] {
        let e = one(bad, ELF);
        assert!(e.contains("thread-local operator"), "{bad}: {e}");
    }
    // clang and GNU as take the other shift too, ignoring it for a high-12
    // operator and moving a low-12 one's bits out of place.
    for bad in [
        "add x0, x0, #:tprel_hi12:tv, lsl #0",
        "add x0, x0, #:tprel_lo12_nc:tv, lsl #12",
        "add x0, x0, #:lo12:s, lsl #12",
    ] {
        let e = one(bad, ELF);
        assert!(
            e.contains("takes `lsl #12` and a low-12 one no shift"),
            "{bad}: {e}"
        );
    }
    use crate::badc_codegen::target::BinaryFormat;
    for format in [BinaryFormat::MachO, BinaryFormat::Pe] {
        for insn in ["add x0, x0, :tprel_lo12_nc:tv", ".tlsdesccall tv\nblr x1"] {
            let e = one(insn, format);
            assert!(e.contains("needs an ELF target"), "{insn}: {e}");
        }
    }
}

/// The `#` on an immediate or a memory offset is optional for a label
/// difference as for an integer, so `[sp, 1b - vs]` takes the offset
/// `#(1b - vs)` names and `add x0, x0, 1b - vs` the immediate; a register
/// in the offset's place is still an index.
#[test]
fn file_scope_a64_label_difference_needs_no_hash() {
    let text = |hash: &str| {
        alloc::format!(
            ".pushsection .t,\"ax\"\nvs:\nnop\nnop\n1:\n\
             prfm plil1strm, [sp, {hash}1b - vs]\n\
             ldr x0, [x30, {hash}1b - vs]\n\
             ldr x1, [x2, x3]\n\
             add x0, x0, {hash}1b - vs\n\
             sub x0, x0, {hash}vs - 1b\n.popsection\n"
        )
    };
    // As clang and GNU as assemble them.
    let words: [u32; 7] = [
        0xd503201f, // nop
        0xd503201f, // nop
        0xf98007e9, // prfm plil1strm, [sp, #8]
        0xf94007c0, // ldr  x0, [x30, #8]
        0xf8636841, // ldr  x1, [x2, x3]
        0x91002000, // add  x0, x0, #8
        0x91002000, // add  x0, x0, #8
    ];
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    for hash in ["", "#"] {
        let sink = materialize_one_section(&text(hash)).unwrap();
        let sec = (sink.sections().iter())
            .find(|s| s.name == ".t")
            .expect("`.t` emitted");
        assert_eq!(sec.bytes, bytes, "`{hash}`");
    }
}

/// An immediate or a memory offset written as a label difference is an
/// absolute value the section layout supplies, and on A64 the value
/// selects the encoding: `prfm` takes the scaled form only for a
/// multiple of the access size and `prfum` otherwise, `ldr` likewise
/// becomes `ldur`, and `mov` of a negative value becomes `movn`. None
/// takes a relocation.
#[test]
fn file_scope_a64_label_difference_operand_assembles() {
    let text = ".pushsection .t,\"ax\"\n\
                vs:\n\
                nop\n\
                1:\n\
                prfm plil1strm, [x30, #(1b - vs)]\n\
                add x30, x30, #(1b - vs + 4)\n\
                ldr x0, [x30, #(1b - vs)]\n\
                mov x0, #(2f - 1b)\n\
                mov x1, #(vs - 2f)\n\
                prfm plil1strm, [x30, #(2f - vs)]\n\
                prfum plil1strm, [x30, #4]\n\
                sub sp, sp, #(2f - vs)\n\
                prfm plil1strm, [x30, #(2f - vs + 4)]\n\
                2:\n\
                nop\n\
                .popsection\n";
    let sink = materialize_one_section(text).unwrap();
    let want_words: [u32; 11] = [
        0xd503201f, // nop
        0xf88043c9, // prfum plil1strm, [x30, #4]
        0x910023de, // add   x30, x30, #0x8
        0xf84043c0, // ldur  x0, [x30, #4]
        0xd2800480, // mov   x0, #0x24
        0x928004e1, // mov   x1, #-0x28
        0xf98017c9, // prfm  plil1strm, [x30, #40]
        0xf88043c9, // prfum plil1strm, [x30, #4]
        0xd100a3ff, // sub   sp, sp, #0x28
        0xf882c3c9, // prfum plil1strm, [x30, #44]
        0xd503201f, // nop
    ];
    let bytes: Vec<u8> = want_words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let sec = sink
        .sections()
        .iter()
        .find(|s| s.name == ".t")
        .expect("`.t` emitted");
    assert_eq!(sec.bytes, bytes);
    assert!(
        sec.relocs.is_empty(),
        "a folded operand keeps no relocation: {:?}",
        sec.relocs
    );
}

/// An operand expression must reduce to an absolute value: an undefined
/// symbol or a difference across sections has no relocation to carry it.
#[test]
fn file_scope_a64_operand_expression_rejects_invalid_operands() {
    let one = |body: &str| {
        materialize_one_section(&alloc::format!(
            ".pushsection .t,\"ax\"\nvs:\nnop\n{body}\n.popsection\n"
        ))
        .err()
        .unwrap_or_default()
    };
    for bad in [
        "add x0, x0, #(ext_sym - vs)",
        "ldr x0, [x1, #(ext_sym - vs)]",
    ] {
        assert!(
            one(bad).contains("is not an absolute value in an instruction operand"),
            "{bad}: {}",
            one(bad)
        );
    }
}

/// The location counter in an instruction operand is the offset the
/// instruction itself is placed at, and the fold precedes encoding, so
/// the value still selects the form: `ldr` becomes `ldur` for an offset
/// that is not a multiple of the access size, `prfm` stays scaled for one
/// that is, and `mov` of a negative value becomes `movn`. None takes a
/// relocation. Each section carries its own counter.
#[test]
fn file_scope_a64_location_counter_operand_assembles() {
    let text = ".pushsection .t,\"ax\"\n\
                1:\n\
                nop\n\
                ldr x0, [x30, #(. - 1b)]\n\
                add x0, x0, #(. - 1b)\n\
                add x1, x1, #(2f - .)\n\
                nop\n\
                2:\n\
                prfm plil1strm, [x30, #(. - 1b)]\n\
                mov x7, #(1b - .)\n\
                .set k, . - 1b\n\
                add x4, x4, #k\n\
                prfm plil1strm, [x30, #(. - 1b)]\n\
                .popsection\n\
                .pushsection .u,\"ax\"\n\
                3:\n\
                nop\n\
                add x8, x8, #(. - 3b)\n\
                .popsection\n";
    let sink = materialize_one_section(text).unwrap();
    let want_t: [u32; 9] = [
        0xd503201f, // nop
        0xf84043c0, // ldur  x0, [x30, #4]
        0x91002000, // add   x0, x0, #0x8
        0x91002021, // add   x1, x1, #0x8
        0xd503201f, // nop
        0xf88143c9, // prfum plil1strm, [x30, #20]
        0x928002e7, // mov   x7, #-0x18
        0x91007084, // add   x4, x4, #0x1c
        0xf98013c9, // prfm  plil1strm, [x30, #32]
    ];
    let want_u: [u32; 2] = [
        0xd503201f, // nop
        0x91001108, // add   x8, x8, #0x4
    ];
    for (name, want) in [(".t", &want_t[..]), (".u", &want_u[..])] {
        let bytes: Vec<u8> = want.iter().flat_map(|w| w.to_le_bytes()).collect();
        let sec = sink
            .sections()
            .iter()
            .find(|s| s.name == name)
            .expect("section");
        assert_eq!(sec.bytes, bytes, "{name}");
        assert!(sec.relocs.is_empty(), "{name}: {:?}", sec.relocs);
    }
}

/// A `.rept` whose count is a label difference defers to the section
/// layer with its body held once, so a statement inside it stands at one
/// offset per repetition and the counter has no single value. A label
/// difference there is still constant and folds.
#[test]
fn file_scope_a64_location_counter_in_a_deferred_rept_is_rejected() {
    let body = |op: &str| {
        alloc::format!(
            ".pushsection .t,\"ax\"\n1:\nnop\nnop\n2:\nnop\n\
             .rept (2b - 1b) / 4\n{op}\n.endr\n.popsection\n"
        )
    };
    let err = materialize_one_section(&body("add x0, x0, #(. - 1b)"))
        .err()
        .unwrap_or_default();
    assert!(
        err.contains("location counter `.` is not available here"),
        "{err}"
    );
    let sink = materialize_one_section(&body("add x0, x0, #(2b - 1b)")).unwrap();
    let want: [u32; 5] = [
        0xd503201f, 0xd503201f, 0xd503201f, //
        0x91002000, // add x0, x0, #0x8
        0x91002000,
    ];
    let bytes: Vec<u8> = want.iter().flat_map(|w| w.to_le_bytes()).collect();
    let sec = sink
        .sections()
        .iter()
        .find(|s| s.name == ".t")
        .expect("`.t` emitted");
    assert_eq!(sec.bytes, bytes);
}

/// The add/sub immediate field is unsigned, so a negative immediate
/// encodes as the opposite operation on the negated value, `lsl #12`
/// included. The scalar 64-bit `add` / `sub` and `sha1h` are covered here
/// too.
#[test]
fn file_scope_a64_negative_addsub_imm_assembles() {
    use crate::badc_codegen::asm::extract_file_scope_asm_sections;
    use crate::badc_codegen::asm::materialize_asm_sections;
    let text = ".pushsection .t,\"ax\"\n\
                cmp w4, #48 - (4 << 4)\n\
                cmp x0, #-16\n\
                cmn x0, #16\n\
                add x1, x2, #-16\n\
                sub x1, x2, #-16\n\
                adds x1, x2, #-16\n\
                subs x1, x2, #-16\n\
                cmp w4, #-4096\n\
                add x1, x2, #-4096\n\
                sha1h s14, s12\n\
                add d7, d7, d16\n\
                sub d7, d7, d16\n\
                .popsection\n";
    let mut blocks = extract_file_scope_asm_sections(text, GNU_A64).unwrap();
    encode_a64_file_asm_section_code(&mut blocks, ELF).unwrap();
    let mut sink = AsmSectionSink::default();
    materialize_asm_sections(
        &blocks,
        &crate::badc_codegen::asm::AsmOperandResolver::NONE,
        &|_| None,
        &|_| None,
        true,
        &mut sink,
    )
    .unwrap();
    let want_words: [u32; 12] = [
        0x3100409f, // cmp w4, #48 - (4 << 4)
        0xb100401f, // cmp x0, #-16
        0xb100401f, // cmn x0, #16
        0xd1004041, // add x1, x2, #-16
        0x91004041, // sub x1, x2, #-16
        0xf1004041, // adds x1, x2, #-16
        0xb1004041, // subs x1, x2, #-16
        0x3140049f, // cmp w4, #-4096
        0xd1400441, // add x1, x2, #-4096
        0x5e28098e, // sha1h s14, s12
        0x5ef084e7, // add d7, d7, d16
        0x7ef084e7, // sub d7, d7, d16
    ];
    let bytes: Vec<u8> = want_words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let sec = sink
        .sections()
        .iter()
        .find(|s| s.name == ".t")
        .expect("`.t` emitted");
    assert_eq!(sec.bytes, bytes);
}

/// The memory copy / set family (FEAT_MOPS). The cases cover both operand
/// shapes, all three stages, and the read/write option suffixes, with the
/// registers varied so the destination / size / source fields are each
/// pinned.
#[test]
fn file_scope_a64_mops_assemble() {
    use crate::badc_codegen::asm::extract_file_scope_asm_sections;
    use crate::badc_codegen::asm::materialize_asm_sections;
    let text = ".pushsection .t,\"ax\"\n\
                cpyfp [x1]!, [x2]!, x3!\n\
                cpyfprt [x4]!, [x8]!, x16!\n\
                cpyfpwn [x5]!, [x10]!, x20!\n\
                cpyfptn [x30]!, [x29]!, x28!\n\
                cpyp [x0]!, [x1]!, x2!\n\
                cpym [x1]!, [x2]!, x3!\n\
                cpye [x4]!, [x8]!, x16!\n\
                cpypwn [x5]!, [x10]!, x20!\n\
                cpyfprtwn [x30]!, [x29]!, x28!\n\
                setp [x0]!, x1!, x2\n\
                setpt [x1]!, x2!, x3\n\
                setpn [x4]!, x8!, x16\n\
                setptn [x5]!, x10!, x20\n\
                setm [x30]!, x29!, x28\n\
                sete [x0]!, x1!, x2\n\
                seten [x1]!, x2!, x3\n\
                setpn [x0]!, x1!, xzr\n.popsection\n";
    let mut blocks = extract_file_scope_asm_sections(text, GNU_A64).unwrap();
    encode_a64_file_asm_section_code(&mut blocks, ELF).unwrap();
    let mut sink = AsmSectionSink::default();
    materialize_asm_sections(
        &blocks,
        &crate::badc_codegen::asm::AsmOperandResolver::NONE,
        &|_| None,
        &|_| None,
        true,
        &mut sink,
    )
    .unwrap();
    let want_words: [u32; 17] = [
        0x19020461, // cpyfp [x1]!, [x2]!, x3!
        0x19082604, // cpyfprt [x4]!, [x8]!, x16!
        0x190a4685, // cpyfpwn [x5]!, [x10]!, x20!
        0x191df79e, // cpyfptn [x30]!, [x29]!, x28!
        0x1d010440, // cpyp [x0]!, [x1]!, x2!
        0x1d420461, // cpym [x1]!, [x2]!, x3!
        0x1d880604, // cpye [x4]!, [x8]!, x16!
        0x1d0a4685, // cpypwn [x5]!, [x10]!, x20!
        0x191d679e, // cpyfprtwn [x30]!, [x29]!, x28!
        0x19c20420, // setp [x0]!, x1!, x2
        0x19c31441, // setpt [x1]!, x2!, x3
        0x19d02504, // setpn [x4]!, x8!, x16
        0x19d43545, // setptn [x5]!, x10!, x20
        0x19dc47be, // setm [x30]!, x29!, x28
        0x19c28420, // sete [x0]!, x1!, x2
        0x19c3a441, // seten [x1]!, x2!, x3
        0x19df2420, // setpn [x0]!, x1!, xzr
    ];
    let bytes: Vec<u8> = want_words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let sec = sink
        .sections()
        .iter()
        .find(|s| s.name == ".t")
        .expect("`.t` emitted");
    assert_eq!(sec.bytes, bytes);
}

/// A replacement sequence at file scope: `.subsection 1` holds the
/// replacement, `.previous` returns, the `.org` pair equalizes the
/// lengths, and a `.rept` count over labels of the main subsection
/// resolves at layout. The main stream comes first, the subsection-1
/// content after it.
#[test]
fn file_scope_a64_subsection_org_rept_assemble() {
    use crate::badc_codegen::asm::AsmComments;
    use crate::badc_codegen::asm::extract_file_scope_asm_sections;
    use crate::badc_codegen::asm::{materialize_asm_sections, prepare_file_asm_text};
    let text = ".text\nf:\n661:\nnop\nnop\n662:\n.subsection 1\n663:\nmov x1, #2\nmov x2, #3\n\
                664:\n.previous\n.org . - (664b-663b) + (662b-661b)\n\
                .org . - (662b-661b) + (664b-663b)\n\
                661:\nnop\n662:\n.subsection 1\n663:\n.rept (662b-661b) / 4\nnop\n.endr\n664:\n\
                .previous\n.org . - (664b-663b) + (662b-661b)\n\
                .org . - (662b-661b) + (664b-663b)\nret\n";
    let text = prepare_file_asm_text(text, AsmComments::A64)
        .checked()
        .unwrap();
    let mut blocks = extract_file_scope_asm_sections(&text, GNU_A64).unwrap();
    encode_a64_file_asm_section_code(&mut blocks, ELF).unwrap();
    let mut sink = AsmSectionSink::default();
    materialize_asm_sections(
        &blocks,
        &crate::badc_codegen::asm::AsmOperandResolver::NONE,
        &|_| None,
        &|_| None,
        true,
        &mut sink,
    )
    .unwrap();
    let want: Vec<u8> = [
        0xd503201fu32, // nop (661 first instance)
        0xd503201f,    // nop
        0xd503201f,    // nop (second instance)
        0xd65f03c0,    // ret
        0xd2800041,    // mov x1, #2 (subsection 1)
        0xd2800062,    // mov x2, #3
        0xd503201f,    // rept'd nop
    ]
    .iter()
    .flat_map(|w| w.to_le_bytes())
    .collect();
    assert_eq!(sink.section(0).bytes, want);
}

/// Materialize one file-scope asm text and return the named section.
fn a64_file_asm_section(text: &str, name: &str) -> crate::badc_codegen::asm::AsmSection {
    a64_file_asm_sink(text)
        .sections()
        .iter()
        .find(|s| s.name == name)
        .expect("section emitted")
        .clone()
}

/// Expand, extract, encode and materialize one file-scope asm text.
fn a64_file_asm_sink_result(text: &str) -> Result<AsmSectionSink, alloc::string::String> {
    use crate::badc_codegen::asm::AsmComments;
    use crate::badc_codegen::asm::extract_file_scope_asm_sections;
    use crate::badc_codegen::asm::{materialize_asm_sections, prepare_file_asm_text};
    let text = prepare_file_asm_text(text, AsmComments::A64).checked()?;
    let mut blocks = extract_file_scope_asm_sections(&text, GNU_A64)?;
    encode_a64_file_asm_section_code(&mut blocks, ELF)?;
    let mut sink = AsmSectionSink::default();
    materialize_asm_sections(
        &blocks,
        &crate::badc_codegen::asm::AsmOperandResolver::NONE,
        &|_| None,
        &|_| None,
        true,
        &mut sink,
    )?;
    Ok(sink)
}

fn a64_file_asm_sink(text: &str) -> AsmSectionSink {
    a64_file_asm_sink_result(text).expect("materializes")
}

/// A `.if` over a label difference guarding a `.error` is valued after
/// layout: the branches emit no bytes, so the layout cannot depend on the
/// outcome. Covers both label spellings an exception vector table can use
/// -- numeric labels through macro parameters, and `\@`-unique labels --
/// and an `.else` arm.
#[test]
fn file_scope_a64_deferred_if_assembles() {
    let text = ".macro check_preamble_length start, end\n\
                .if ((\\end-\\start) != (2 * 4))\n\
                .error \"vector preamble length mismatch\"\n\
                .endif\n.endm\n\
                .macro valid_vect target\n.align 4\n661:\nnop\n\
                stp x0, x1, [sp, #-16]!\n662:\nb \\target\n\
                check_preamble_length 661b, 662b\n.endm\n\
                .macro sized_vect\n.align 4\n.L__vect_start\\@:\n\
                mrs x0, esr_el2\nret\n.L__vect_end\\@:\n\
                .if ((.L__vect_end\\@ - .L__vect_start\\@) > 0x10)\n\
                .error \"vector larger than its entry\"\n.endif\n\
                .if ((.L__vect_end\\@ - .L__vect_start\\@) > 0x4)\n.else\n\
                .error \"vector shorter than one instruction\"\n.endif\n.endm\n\
                .text\n.globl v\nv:\nvalid_vect el1_sync\nvalid_vect el1_irq\n\
                sized_vect\nsized_vect\nel1_sync:\nel1_irq:\nret\n";
    let want: Vec<u8> = [
        0xd503201fu32, // nop
        0xa9bf07e0,    // stp x0, x1, [sp, #-16]!
        0x1400000c,    // b el1_sync
        0xd503201f,    // .align 4 padding
        0xd503201f,    // nop
        0xa9bf07e0,    // stp x0, x1, [sp, #-16]!
        0x14000008,    // b el1_irq
        0xd503201f,    // .align 4 padding
        0xd53c5200,    // mrs x0, esr_el2
        0xd65f03c0,    // ret
        0xd503201f,    // .align 4 padding
        0xd503201f,
        0xd53c5200, // mrs x0, esr_el2
        0xd65f03c0, // ret
        0xd65f03c0, // ret
    ]
    .iter()
    .flat_map(|w| w.to_le_bytes())
    .collect();
    let sec = a64_file_asm_section(text, ".text");
    assert_eq!(sec.bytes, want);
    assert_eq!(sec.align, 16);
}

/// The same guard reports when the region it measures is the wrong size,
/// with the `.error`'s own message.
#[test]
fn file_scope_a64_deferred_if_reports_a_failed_guard() {
    let text = ".macro check_preamble_length start, end\n\
                .if ((\\end-\\start) != (2 * 4))\n\
                .error \"vector preamble length mismatch\"\n\
                .endif\n.endm\n\
                .text\nv:\n661:\nnop\nnop\nnop\n662:\n\
                check_preamble_length 661b, 662b\n";
    let err = a64_file_asm_sink_result(text).expect_err("guard reports");
    assert!(
        err.contains("`.error` vector preamble length mismatch"),
        "{err}"
    );
}

/// A branch, `adr`, `adrp` or `:lo12:` operand is an expression over
/// symbols, not only a symbol with a constant addend: a label difference
/// in the addend folds against the layout and the symbol keeps the
/// relocation, as a branch to one slot of a vector table is written.
#[test]
fn file_scope_a64_operand_symbol_expressions_assemble() {
    let text = ".text\n1:\nnop\nnop\n2:\nb vector_base + (2b - 1b + (2 * 4))\n\
                adr x0, sym + (2b - 1b)\nadrp x1, sym + (2b - 1b)\n\
                add x1, x1, :lo12:(sym + (2b - 1b))\ncbz x2, sym + (2b - 1b)\n";
    let sec = a64_file_asm_section(text, ".text");
    let want: Vec<u8> = [
        0xd503201fu32, // nop
        0xd503201f,    // nop
        0x14000000,    // b vector_base + 16
        0x10000000,    // adr x0, sym + 8
        0x90000001,    // adrp x1, sym + 8
        0x91000021,    // add x1, x1, :lo12:sym + 8
        0xb4000002,    // cbz x2, sym + 8
    ]
    .iter()
    .flat_map(|w| w.to_le_bytes())
    .collect();
    assert_eq!(sec.bytes, want);
    let relocs: Vec<_> = sec
        .relocs
        .iter()
        .map(|r| (r.offset, alloc::format!("{:?}", r.target), r.addend))
        .collect();
    let at = |n: &str| alloc::format!("Symbol(\"{n}\")");
    assert_eq!(
        relocs,
        [
            (8, at("vector_base"), 16),
            (12, at("sym"), 8),
            (16, at("sym"), 8),
            (20, at("sym"), 8),
            (24, at("sym"), 8),
        ]
    );
}

/// A `.rept` count and a `.fill` count are expressions over the layout,
/// the location counter included.
#[test]
fn file_scope_a64_counts_over_the_layout_assemble() {
    let text = ".text\na:\nnop\nnop\nb:\n.rept (b - a) / 4\nnop\n.endr\n\
                .fill b + 20 - ., 1, 0xcc\n";
    let sec = a64_file_asm_section(text, ".text");
    let mut want: Vec<u8> = alloc::vec![];
    for _ in 0..4 {
        want.extend_from_slice(&0xd503201fu32.to_le_bytes());
    }
    want.extend_from_slice(&[0xcc; 12]);
    assert_eq!(sec.bytes, want);
}

/// A deferred condition the layout still cannot value is reported rather
/// than guessed: a difference of labels in two sections is no distance.
#[test]
fn file_scope_a64_deferred_if_rejects_a_cross_section_difference() {
    let text = ".text\na:\nnop\n.section .other,\"ax\",@progbits\nb:\nnop\n.text\n\
                .if ((b - a) != 4)\n.error \"mismatch\"\n.endif\n";
    let err = a64_file_asm_sink_result(text).expect_err("condition is not constant");
    assert!(err.contains("non-constant `.if` condition"), "{err}");
}

/// `ldr Rt, =value` deposits the value in the section's literal pool:
/// `.ltorg` flushes what has accumulated, identical requests share an
/// entry, the entries land in width-ascending groups each aligned to its
/// own width, a symbol entry takes an `R_AARCH64_ABS64`, and what no
/// `.ltorg` flushed is deposited at the end of the section.
#[test]
fn file_scope_a64_literal_pool_assembles() {
    use crate::badc_codegen::asm::{AsmRelocKind, AsmSectionTarget};
    let text = ".text\n.globl f\nf:\n\
                ldr x0, =some_sym\n\
                ldr w1, =0x12345678\n\
                ldr x2, =some_sym\n\
                ldr x3, =0x1122334455667788\n\
                ldr w4, =0x12345678\n\
                ldr x5, =other_sym + 8\n\
                .ltorg\nret\n.globl g\ng:\nldr x6, =tail_sym\nret\n";
    let sec = a64_file_asm_section(text, ".text");
    let want: Vec<u8> = [
        0x58000100u32, // ldr x0, 20   (some_sym)
        0x180000a1,    // ldr w1, 18   (0x12345678)
        0x580000c2,    // ldr x2, 20   (shares the some_sym entry)
        0x580000e3,    // ldr x3, 28
        0x18000044,    // ldr w4, 18   (shares the 0x12345678 entry)
        0x580000e5,    // ldr x5, 30
        0x12345678,    // pool: the 4-byte group first
        0x00000000,    // padding to the 8-byte group
        0x00000000,    // some_sym (ABS64)
        0x00000000,
        0x55667788, // 0x1122334455667788
        0x11223344,
        0x00000000, // other_sym + 8 (ABS64)
        0x00000000,
        0xd65f03c0, // ret
        0x58000066, // ldr x6, 48
        0xd65f03c0, // ret
        0x00000000, // end-of-section pool: padding
        0x00000000, // tail_sym (ABS64)
        0x00000000,
    ]
    .iter()
    .flat_map(|w| w.to_le_bytes())
    .collect();
    assert_eq!(sec.bytes, want);
    assert_eq!(sec.align, 8);
    let relocs: Vec<_> = sec
        .relocs
        .iter()
        .map(|r| {
            (
                r.offset,
                r.width,
                r.kind,
                r.pcrel,
                r.target.clone(),
                r.addend,
            )
        })
        .collect();
    let sym = |n: &str| AsmSectionTarget::Symbol(alloc::string::String::from(n));
    assert_eq!(
        relocs,
        alloc::vec![
            (0x20, 8, AsmRelocKind::Data, false, sym("some_sym"), 0),
            (0x30, 8, AsmRelocKind::Data, false, sym("other_sym"), 8),
            (0x48, 8, AsmRelocKind::Data, false, sym("tail_sym"), 0),
        ]
    );
}

/// A pool entry is shared by width and value, not by register class: the
/// `d`/`x` and `s`/`w` requests of one value take one entry each, and a
/// symbol addend distinguishes entries.
#[test]
fn file_scope_a64_literal_pool_widths_assemble() {
    let text = ".text\n.globl h\nh:\n\
                ldr d2, =0x1111111122222222\n\
                ldr x3, =0x1111111122222222\n\
                ldr s4, =0x33445566\n\
                ldr w5, =0x33445566\n\
                .ltorg\n.globl i\ni:\n\
                ldr x6, =sym_c\nldr x7, =sym_c+0\nldr x8, =sym_c+4\n\
                .ltorg\n.globl j\nj:\n.ltorg\nnop\n";
    let sec = a64_file_asm_section(text, ".text");
    let want: Vec<u8> = [
        0x5c0000c2u32, // ldr d2, 14
        0x580000a3,    // ldr x3, 14 (shares the d2 entry)
        0x1c000044,    // ldr s4, 10
        0x18000025,    // ldr w5, 10 (shares the s4 entry)
        0x33445566,    // pool: 4-byte group
        0x00000000,    // padding to the 8-byte group
        0x22222222,    // 0x1111111122222222
        0x11111111,
        0x58000086, // ldr x6, 30
        0x58000067, // ldr x7, 30 (shares the sym_c entry)
        0x58000088, // ldr x8, 38
        0x00000000, // padding
        0x00000000, // sym_c (ABS64)
        0x00000000,
        0x00000000, // sym_c + 4 (ABS64)
        0x00000000,
        0xd503201f, // nop; the empty `.ltorg` deposits nothing
    ]
    .iter()
    .flat_map(|w| w.to_le_bytes())
    .collect();
    assert_eq!(sec.bytes, want);
    let relocs: Vec<_> = sec.relocs.iter().map(|r| (r.offset, r.addend)).collect();
    assert_eq!(relocs, alloc::vec![(0x30, 0), (0x38, 4)]);
}

/// A pool of one width raises the section's alignment to that width and
/// pads to it: the 4-, 8- and 16-byte cases take alignment 4, 8 and 16,
/// and a `q` entry zero-extends its 64-bit value.
#[test]
fn file_scope_a64_literal_pool_alignment_assembles() {
    for (reg, value, align, want) in [
        (
            "w0",
            "0x11223344",
            4u32,
            alloc::vec![0x18000020u32, 0x11223344],
        ),
        (
            "x0",
            "0x1122334455667788",
            8,
            alloc::vec![0x58000040, 0x00000000, 0x55667788, 0x11223344],
        ),
        (
            "q0",
            "0x1122334455667788",
            16,
            alloc::vec![
                0x9c000080, 0x00000000, 0x00000000, 0x00000000, 0x55667788, 0x11223344, 0x00000000,
                0x00000000,
            ],
        ),
    ] {
        let text = alloc::format!(".section .p,\"ax\",@progbits\nldr {reg}, ={value}\n.ltorg\n");
        let sec = a64_file_asm_section(&text, ".p");
        let bytes: Vec<u8> = want.iter().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(sec.bytes, bytes, "{reg}");
        assert_eq!(sec.align, align, "{reg}");
    }
}

/// Every LDR (literal) destination view encodes with the same-section
/// target folded into the 19-bit displacement.
#[test]
fn file_scope_a64_ldr_literal_views_assemble() {
    let text = ".section .lit,\"ax\",@progbits\nlit0:\n.word 1\n\
                ldr w0, lit0\nldr x1, lit0\nldr s2, lit0\nldr d3, lit0\n\
                ldr q4, lit0\nldrsw x5, lit0\n";
    let sec = a64_file_asm_section(text, ".lit");
    let want: Vec<u8> = [
        0x00000001u32, // .word 1
        0x18ffffe0,    // ldr w0, lit0
        0x58ffffc1,    // ldr x1, lit0
        0x1cffffa2,    // ldr s2, lit0
        0x5cffff83,    // ldr d3, lit0
        0x9cffff64,    // ldr q4, lit0
        0x98ffff45,    // ldrsw x5, lit0
    ]
    .iter()
    .flat_map(|w| w.to_le_bytes())
    .collect();
    assert_eq!(sec.bytes, want);
    assert!(sec.relocs.is_empty(), "same-section literal needs no reloc");
}

fn lift_and_alloc(src: &str, target: Target) -> (crate::badc_codegen::ir::FunctionSsa, Allocation) {
    let program = Compiler::new(src.into()).compile().expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("produce_ssa_funcs");
    let main = funcs.into_iter().next().expect("at least one function");
    let alloc =
        super::super::ssa::reg_alloc::allocate(&main, target, crate::badc_codegen::FixedRegs::NONE);
    (main, alloc)
}

/// A `return 42;` function emits a small, well-formed
/// aarch64 sequence: prologue, materialize 42, mov to x0,
/// epilogue, ret. The exact length isn't load-bearing here
/// -- the test exists to lock in that the thin slice
/// completes without falling back.
#[test]
fn emit_return_42() {
    let (func, alloc) = lift_and_alloc("int main(void) { return 42; }", Target::MacOSAarch64);
    let mut code = crate::badc_codegen::ssa::code_buf::CodeBuf::default();
    let mut fx = Vec::new();
    let mut plt = Vec::new();
    let mut data_fx = Vec::new();
    let mut pf_fx = Vec::new();
    let imps = super::super::ResolvedImports::default();
    let mut tls_idx = Vec::new();
    let mut user_data_refs: Vec<super::super::UserExternDataRef> = Vec::new();
    let extern_data_names: alloc::collections::BTreeMap<u32, alloc::string::String> =
        alloc::collections::BTreeMap::new();
    let extern_tls_names: alloc::collections::BTreeMap<u32, crate::badc_codegen::TlsSymbolRef> =
        alloc::collections::BTreeMap::new();
    let mut tlv_fx = Vec::new();
    let mut tlv_desc = Vec::new();
    let mut pc_to_native = alloc::vec![usize::MAX; func.end_pc + 1];
    let mut ssa_line_rows = super::super::ssa::emit_common::LineRows::default();
    let mut prologue_native: alloc::collections::BTreeMap<usize, usize> =
        alloc::collections::BTreeMap::new();
    let mut elf_tpoff = Vec::new();
    let mut asm_sections = AsmSectionSink::default();
    let mut asm_extern_call_sites = Vec::new();
    let mut asm_sym_fixups = Vec::new();
    let mut text_align: usize = 16;
    let mut label_relocs = Vec::new();
    let mut text_data_ranges = Vec::new();
    let ok = {
        let mut cx = super::super::ssa::emit_common::EmitCtx {
            code: &mut code,
            plt_call_fixups: &mut plt,
            data_fixups: &mut data_fx,
            user_extern_data_refs: &mut user_data_refs,
            pending_func_fixups: &mut pf_fx,
            tls_index_fixups: &mut tls_idx,
            elf_tpoff_fixups: &mut elf_tpoff,
            ssa_line_rows: &mut ssa_line_rows,
            pc_to_native: &mut pc_to_native,
            prologue_native: &mut prologue_native,
            asm_sections: &mut asm_sections,
            asm_extern_call_sites: &mut asm_extern_call_sites,
            asm_sym_fixups: &mut asm_sym_fixups,
            text_align: &mut text_align,
            label_relocs: &mut label_relocs,
            text_data_ranges: &mut text_data_ranges,
            local_shift_bytes: &mut alloc::collections::BTreeMap::new(),
            frame_stack: &mut alloc::collections::BTreeMap::new(),
            asm_warnings: &mut alloc::vec::Vec::new(),
            param_frame_offsets: &mut alloc::collections::BTreeMap::new(),
            region_frame_offsets: &mut alloc::collections::BTreeMap::new(),
            mcount_sites: &mut alloc::vec::Vec::new(),
            early_returns: &mut alloc::vec::Vec::new(),
            seh_rows: &mut alloc::vec::Vec::new(),
            a64_unwind: &mut alloc::vec::Vec::new(),
            funclet_frames: &mut alloc::collections::BTreeMap::new(),
        };
        emit_function(
            &func,
            &alloc,
            Target::MacOSAarch64,
            &mut cx,
            &mut fx,
            &extern_data_names,
            &extern_tls_names,
            8,
            &imps,
            &mut tlv_fx,
            &mut tlv_desc,
            &alloc::collections::BTreeMap::new(),
            &Default::default(),
            &[],
            &mut Vec::new(),
            &mut Vec::new(),
            &mut None,
            false,
            false,
            &mut super::super::RodataBuild::default(),
            false,
            super::super::Hardening::NONE,
            super::super::StackProtect::OFF,
            super::super::FunctionEntry::default(),
            super::super::FixedRegs::NONE,
            false,
            true,
            &alloc::collections::BTreeMap::new(),
            false,
        )
    };
    assert!(
        ok.is_ok(),
        "expected SSA emit to handle a single-return function; got fallback"
    );
    assert!(!code.is_empty(), "emit produced no bytes");
    // Every aarch64 instruction is 4 bytes -- a non-multiple
    // of 4 means we encoded a wrong-width op.
    assert_eq!(code.len() % 4, 0, "code length must be 4-aligned");
    // Last instruction must be `ret x30` (0xd65f03c0).
    let tail = &code[code.len() - 4..];
    assert_eq!(
        u32::from_le_bytes([tail[0], tail[1], tail[2], tail[3]]),
        0xd65f03c0,
        "function must end with `ret`",
    );
}

/// A copy into the place its source holds emits nothing, a spill slot
/// included.
#[test]
fn a_copy_into_its_source_s_place_emits_nothing() {
    let target = Target::LinuxAarch64;
    let program = Compiler::with_target(
        "long f(long a, long b){ return a + b; } int main(void){ return 0; }".into(),
        target,
    )
    .compile()
    .expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa");
    let func = funcs.into_iter().find(|f| f.name == "f").expect("f");
    let v = (func.insts.iter())
        .position(|i| matches!(i, crate::badc_codegen::ir::Inst::Binop { .. }))
        .expect("the addition") as u32;
    let mut alloc =
        super::super::ssa::reg_alloc::allocate(&func, target, crate::badc_codegen::FixedRegs::NONE);
    alloc.spill_count = alloc.spill_count.max(1);
    for place in [Place::Spill(0), Place::IntReg(19)] {
        alloc.places[v as usize] = place;
        let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
        let mut code = CodeBuf::default();
        super::arith::emit_copy(
            &mut code,
            place,
            v,
            false,
            &alloc,
            frame,
            &ScratchPool::new(),
        )
        .expect("copy");
        assert!(code.is_empty(), "{place:?}: {code:02x?}");
    }
}

/// An indexed store `a[i] = v` needs three registers: base, index,
/// and value. AArch64 has two scratch registers, so when all three
/// spill, base and index take both and the value would otherwise
/// reuse the base register. Forcing all three operands to spill must
/// precompute the address (`add xN, base, index, lsl #shift`) and
/// store from a register distinct from the base.
#[test]
fn store_indexed_spilled_operands_precompute_address() {
    let target = Target::MacOSAarch64;
    // Compile for the target, not the host: `long` is 64-bit on the
    // aarch64 target but 32-bit on a Windows host, which would change
    // the element scale and drop the StoreIndexed.
    let program = Compiler::with_target(
        "void store_at(long *a, int i, long v){ a[i] = v; } int main(void){ return 0; }".into(),
        target,
    )
    .compile()
    .expect("compile");
    let mut funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
            .expect("ssa");
    // StoreIndexed is produced by the index fold, which the lowering
    // runs after `produce_ssa_funcs`.
    crate::badc_codegen::passes::index_fold::run(&mut funcs);
    let func = funcs
        .into_iter()
        .find(|f| {
            f.insts
                .iter()
                .any(|i| matches!(i, crate::badc_codegen::ir::Inst::StoreIndexed { .. }))
        })
        .expect("a function with a StoreIndexed");
    let (base, index, value, scale, kind) = func
        .insts
        .iter()
        .find_map(|i| match i {
            crate::badc_codegen::ir::Inst::StoreIndexed {
                base,
                index,
                scale,
                value,
                kind,
                ..
            } => Some((*base, *index, *value, *scale, *kind)),
            _ => None,
        })
        .expect("StoreIndexed operands");
    let mut alloc =
        super::super::ssa::reg_alloc::allocate(&func, target, crate::badc_codegen::FixedRegs::NONE);
    alloc.places[base as usize] = Place::Spill(0);
    alloc.places[index as usize] = Place::Spill(1);
    alloc.places[value as usize] = Place::Spill(2);
    // The frame must reserve the three slots the test forces, or the
    // spill-offset computation underflows.
    alloc.spill_count = alloc.spill_count.max(3);
    let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
    let scratch = ScratchPool::new();
    let mut code = CodeBuf::default();
    let ok = emit_store_indexed(
        &mut code,
        0,
        Place::None,
        base,
        (index, IndexExt::None),
        scale,
        value,
        kind,
        &func,
        &alloc,
        frame,
        &scratch,
    );
    assert!(ok.is_ok(), "emit_store_indexed bailed");
    let words: Vec<u32> = code
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    // The precomputed address: `add x16, x16, x17, lsl #3` for an
    // 8-byte element.
    let add_word: u32 = 0x8B11_0E10;
    assert!(
        words.contains(&add_word),
        "expected a precomputed-address add; got {words:08x?}",
    );
    // No store may use one register as both base and value.
    for &w in &words {
        let op = w >> 22;
        let is_str = op == 0x3E0 || op == 0x2E0 || op == 0x3E4 || op == 0x2E4;
        if is_str {
            let rt = w & 0x1f;
            let rn = (w >> 5) & 0x1f;
            assert_ne!(rt, rn, "store reuses base x{rn} as the value register");
        }
    }
}

/// The function of `src` that holds an indexed access after the index
/// fold, that access, and the function's allocation with `spill_count`
/// raised to cover the slots a test pins.
fn indexed_access(
    src: &str,
    target: Target,
) -> (
    FunctionSsa,
    crate::badc_codegen::ir::Inst,
    super::super::ssa::reg_alloc::Allocation,
) {
    use crate::badc_codegen::ir::Inst;
    let program = Compiler::with_target(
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
    let mut alloc =
        super::super::ssa::reg_alloc::allocate(&func, target, crate::badc_codegen::FixedRegs::NONE);
    alloc.spill_count = alloc.spill_count.max(3);
    (func, access, alloc)
}

/// The function of `src` holding a copy, the copy's id and the allocation.
fn copy_of(src: &str, target: Target) -> (FunctionSsa, u32, Allocation) {
    use crate::badc_codegen::ir::Inst;
    let program = Compiler::with_target(
        alloc::format!("{src} int main(void){{ return 0; }}"),
        target,
    )
    .compile()
    .expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa");
    let is_copy = |i: &Inst| matches!(i, Inst::Mcpy { .. });
    let func = funcs
        .into_iter()
        .find(|f| f.insts.iter().any(is_copy))
        .expect("a function with a copy");
    let v = func.insts.iter().position(is_copy).expect("the copy") as u32;
    let mut alloc =
        super::super::ssa::reg_alloc::allocate(&func, target, crate::badc_codegen::FixedRegs::NONE);
    alloc.spill_count = alloc.spill_count.max(2);
    (func, v, alloc)
}

/// A copy takes its temporaries among the registers free at its site: the
/// encoder scratch while the bases sit in value registers, the first bank
/// register the record leaves free when a base's reload takes a scratch,
/// one word at a time when only a scratch is free, and a save only when
/// every candidate holds a live value. Under strict alignment a 4-aligned
/// object moves in word pairs. Encodings are clang's.
#[test]
fn copy_temporaries_are_free_at_the_site() {
    use crate::badc_codegen::ir::Inst;
    let target = Target::LinuxAarch64;
    let (func, v, mut alloc) = copy_of(
        "typedef struct { long v, tag; } Value; void copy(Value *d, const Value *s) { *d = *s; }",
        target,
    );
    let Inst::Mcpy { dst, src, .. } = func.insts[v as usize] else {
        panic!("{:?}", func.insts[v as usize])
    };
    let scratch = ScratchPool::new();
    let emit = |alloc: &Allocation, size: i64, align: u32, strict: bool| {
        let frame = compute_frame(&func, alloc, target.abi(), target, 0);
        let mut code = CodeBuf::default();
        emit_mcpy(
            &mut code,
            v,
            Place::None,
            dst,
            src,
            size,
            align,
            strict,
            alloc,
            frame,
            &scratch,
        )
        .expect("emit_mcpy");
        words_of(&code)
    };
    alloc.implicit_live = alloc::vec![0; func.insts.len()];
    alloc.places[dst as usize] = Place::IntReg(1);
    alloc.places[src as usize] = Place::IntReg(2);
    // ldp x16, x17, [x2]; stp x16, x17, [x1]
    assert_eq!(emit(&alloc, 16, 8, false), [0xA940_4450, 0xA900_4430]);
    // ldp w16, w17, [x2]; stp w16, w17, [x1]; ldr w16, [x2, #8]; str w16, [x1, #8]
    assert_eq!(
        emit(&alloc, 12, 4, true),
        [0x2940_4450, 0x2900_4430, 0xB940_0850, 0xB900_0830]
    );
    // The destination reloads into x16: ldp x17, x9, [x2]; stp x17, x9, [x16]
    alloc.places[dst as usize] = Place::Spill(0);
    let ws = emit(&alloc, 16, 8, false);
    assert_eq!(&ws[ws.len() - 2..], &[0xA940_2451, 0xA900_2611]);
    // Every bank register held: ldr x17, [x2]; str x17, [x16]; ... at #8
    alloc.implicit_live[v as usize] = 0xFFFF;
    let ws = emit(&alloc, 16, 8, false);
    assert_eq!(
        &ws[ws.len() - 4..],
        &[0xF940_0051, 0xF900_0211, 0xF940_0451, 0xF900_0611]
    );
    // Both bases reloaded and every bank register held: x9 is saved around
    // the copy: str x9, [sp, #-16]!; ldr x9, [x17]; str x9, [x16]; ...; ldr x9, [sp], #16
    alloc.places[src as usize] = Place::Spill(1);
    let ws = emit(&alloc, 16, 8, false);
    assert_eq!(
        &ws[ws.len() - 6..],
        &[
            0xF81F_0FE9,
            0xF940_0229,
            0xF900_0209,
            0xF940_0629,
            0xF900_0609,
            0xF841_07E9
        ]
    );
}

fn words_of(code: &[u8]) -> Vec<u32> {
    code.as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect()
}

/// A one-byte element takes the register-offset forms without a shift,
/// and the spilled-operand store precomputes `base + index` unshifted.
#[test]
fn byte_indexed_access_is_unscaled() {
    use crate::badc_codegen::ir::Inst;
    let target = Target::LinuxAarch64;
    let scratch = ScratchPool::new();
    for (src, want) in [
        (
            "int get(signed char *a, long i){ return a[i]; }",
            0x38A2_6820u32, // ldrsb x0, [x1, x2]
        ),
        (
            "int get(unsigned char *a, long i){ return a[i]; }",
            0x3862_6820, // ldrb w0, [x1, x2]
        ),
    ] {
        let (func, access, mut alloc) = indexed_access(src, target);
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
        alloc.places[base as usize] = Place::IntReg(1);
        alloc.places[index as usize] = Place::IntReg(2);
        let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
        let mut code = CodeBuf::default();
        emit_load_indexed(
            &mut code,
            Place::IntReg(0),
            base,
            (index, IndexExt::None),
            scale,
            kind,
            false,
            &alloc,
            frame,
            &scratch,
        )
        .expect("emit_load_indexed");
        assert_eq!(words_of(&code), [want], "{src}");
    }

    let (func, access, mut alloc) =
        indexed_access("void put(char *a, long i, char v){ a[i] = v; }", target);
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
    let mut store = |places: [Place; 3]| {
        alloc.places[base as usize] = places[0];
        alloc.places[index as usize] = places[1];
        alloc.places[value as usize] = places[2];
        let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
        let mut code = CodeBuf::default();
        emit_store_indexed(
            &mut code,
            0,
            Place::None,
            base,
            (index, IndexExt::None),
            scale,
            value,
            kind,
            &func,
            &alloc,
            frame,
            &scratch,
        )
        .expect("emit_store_indexed");
        words_of(&code)
    };
    // strb w3, [x1, x2]
    assert_eq!(
        store([Place::IntReg(1), Place::IntReg(2), Place::IntReg(3)]),
        [0x3822_6823]
    );
    let spilled = store([Place::Spill(0), Place::Spill(1), Place::Spill(2)]);
    // add x16, x16, x17 ; ... ; strb w17, [x16]
    assert!(spilled.contains(&0x8B11_0210), "{spilled:08x?}");
    assert_eq!(spilled.last(), Some(&0x3900_0211), "{spilled:08x?}");
}

/// A word index widens inside the access at every element size, and the
/// spilled-operand store widens it in the precomputed address.
#[test]
fn word_index_widens_in_the_access() {
    use crate::badc_codegen::ir::Inst;
    let target = Target::LinuxAarch64;
    let scratch = ScratchPool::new();
    // Loads into x0 from `[x1, w2, <ext> #s]`.
    for (ty, ext, want) in [
        ("signed char", IndexExt::Sxtw, 0x38A2_C820u32),
        ("unsigned char", IndexExt::Uxtw, 0x3862_4820),
        ("short", IndexExt::Sxtw, 0x78A2_D820),
        ("unsigned short", IndexExt::Uxtw, 0x7862_5820),
        ("int", IndexExt::Sxtw, 0xB8A2_D820),
        ("unsigned", IndexExt::Uxtw, 0xB862_5820),
        ("long", IndexExt::Sxtw, 0xF862_D820),
        ("long", IndexExt::Uxtw, 0xF862_5820),
    ] {
        let src = alloc::format!("long get({ty} *a, long i){{ return a[i]; }}");
        let (func, access, mut alloc) = indexed_access(&src, target);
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
        alloc.places[base as usize] = Place::IntReg(1);
        alloc.places[index as usize] = Place::IntReg(2);
        let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
        let mut code = CodeBuf::default();
        emit_load_indexed(
            &mut code,
            Place::IntReg(0),
            base,
            (index, ext),
            scale,
            kind,
            false,
            &alloc,
            frame,
            &scratch,
        )
        .expect("emit_load_indexed");
        assert_eq!(words_of(&code), [want], "{ty} {ext:?}");
    }
    // Stores of x3 to `[x1, w2, <ext> #s]`, then with all three operands
    // spilled: `add x16, x16, w17, <ext> #s` ahead of a store to `[x16]`.
    for (ty, ext, want, want_add) in [
        ("char", IndexExt::Sxtw, 0x3822_C823u32, 0x8B31_C210u32),
        ("short", IndexExt::Uxtw, 0x7822_5823, 0x8B31_4610),
        ("int", IndexExt::Sxtw, 0xB822_D823, 0x8B31_CA10),
        ("long", IndexExt::Uxtw, 0xF822_5823, 0x8B31_4E10),
    ] {
        let src = alloc::format!("void put({ty} *a, long i, {ty} v){{ a[i] = v; }}");
        let (func, access, mut alloc) = indexed_access(&src, target);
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
        let mut store = |places: [Place; 3]| {
            alloc.places[base as usize] = places[0];
            alloc.places[index as usize] = places[1];
            alloc.places[value as usize] = places[2];
            let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
            let mut code = CodeBuf::default();
            emit_store_indexed(
                &mut code,
                0,
                Place::None,
                base,
                (index, ext),
                scale,
                value,
                kind,
                &func,
                &alloc,
                frame,
                &scratch,
            )
            .expect("emit_store_indexed");
            words_of(&code)
        };
        assert_eq!(
            store([Place::IntReg(1), Place::IntReg(2), Place::IntReg(3)]),
            [want],
            "{ty} {ext:?}"
        );
        let spilled = store([Place::Spill(0), Place::Spill(1), Place::Spill(2)]);
        assert!(spilled.contains(&want_add), "{ty} {ext:?}: {spilled:08x?}");
        // No register-offset store is left to read the unwidened index.
        assert!(
            spilled.iter().all(|w| w & 0x3B20_0C00 != 0x3820_0800),
            "{ty} {ext:?}: {spilled:08x?}"
        );
    }
}

/// An FP store whose address and value spill past the 9-bit reach below fp
/// in a dynamic-sp frame: the value's reload must not build its slot
/// address in x16, which holds the store's address.
#[test]
fn fp_store_keeps_its_spilled_address_across_the_value_reload() {
    use crate::badc_codegen::ir::StoreKind;
    let target = Target::LinuxAarch64;
    for (ty, want) in [("double", StoreKind::F64), ("float", StoreKind::F32)] {
        let src = alloc::format!(
            "void put({ty} *p, {ty} v, int n) {{ char vla[n]; char big[512]; \
             big[0] = vla[0] = 1; *p = v; }} int main(void) {{ return 0; }}"
        );
        let program = Compiler::with_target(src, target)
            .compile()
            .expect("compile");
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let (func, addr, disp, value) = funcs
            .into_iter()
            .find_map(|f| {
                let found = f.insts.iter().find_map(|i| match *i {
                    Inst::Store {
                        addr,
                        disp,
                        value,
                        kind,
                        ..
                    } if kind == want => Some((addr, disp, value)),
                    _ => None,
                });
                found.map(|(a, d, v)| (f, a, d, v))
            })
            .expect("a function with the FP store");
        let mut alloc = super::super::ssa::reg_alloc::allocate(
            &func,
            target,
            crate::badc_codegen::FixedRegs::NONE,
        );
        alloc.places[addr as usize] = Place::Spill(0);
        alloc.places[value as usize] = Place::Spill(1);
        alloc.spill_count = alloc.spill_count.max(2);
        let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
        assert!(frame.dynamic_sp, "{ty}: the VLA moves sp");
        let mut code = CodeBuf::default();
        let kind = want;
        emit_store(
            &mut code,
            0,
            Place::None,
            addr,
            disp,
            value,
            kind,
            &func,
            &alloc,
            frame,
            &ScratchPool::new(),
            None,
            &mut None,
        )
        .expect("emit_store");
        let words: Vec<u32> = code
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect();
        let store = *words.last().expect("words");
        // STR S / D, scaled or unscaled offset.
        let simd_store =
            (store & 0x3F40_0000) == 0x3D00_0000 || (store & 0x3F60_0C00) == 0x3C00_0000;
        assert!(simd_store, "{ty}: ends in the FP store: {words:08x?}");
        let base = store >> 5 & 31;
        // The last definition of the base must be the address reload.
        let x_load = |w: u32| (w & 0xFFC0_0000) == 0xF940_0000 || (w & 0xFFE0_0C00) == 0xF840_0000;
        let defines = |w: u32| {
            (w & 31) == base
                && (x_load(w)
                    || matches!(
                        w & 0xFF80_0000,
                        0x9100_0000 | 0xD100_0000 | 0xD280_0000 | 0xF280_0000
                    )
                    || matches!(
                        w & 0xFF20_0000,
                        0x8B00_0000 | 0xCB00_0000 | 0x8B20_0000 | 0xCB20_0000
                    ))
        };
        let last = words[..words.len() - 1]
            .iter()
            .rev()
            .find(|&&w| defines(w))
            .expect("the base is defined");
        assert!(
            x_load(*last),
            "{ty}: x{base} rebuilt after the address reload: {words:08x?}"
        );
    }
}

/// Spilled past the 9-bit reach below fp in a dynamic-sp frame that keeps no
/// other base, the address of a load or store and the loaded value go to and
/// from their slots through x16 as the access itself does. The reported
/// offset is the access, which takes the low 12 bits of a page-only address.
#[test]
fn a_load_or_store_reports_its_access_among_reloads_and_spills() {
    let target = Target::LinuxAarch64;
    let src = "long g; long swap(long v, int n) { char vla[n]; char big[512]; \
               big[0] = vla[0] = 1; long old = g; g = v; return old; } \
               int main(void) { return 0; }";
    let program = Compiler::with_target(String::from(src), target)
        .compile()
        .expect("compile");
    let func = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa")
        .into_iter()
        .find(|f| f.name == "swap")
        .expect("the function");
    let mut alloc =
        super::super::ssa::reg_alloc::allocate(&func, target, crate::badc_codegen::FixedRegs::NONE);
    let mut seen = 0;
    for (v, inst) in func.insts.iter().enumerate() {
        let (addr, value) = match *inst {
            Inst::Load { addr, .. } => (addr, v as u32),
            Inst::Store { addr, value, .. } => (addr, value),
            _ => continue,
        };
        if !matches!(func.insts[addr as usize], Inst::ImmData(_)) {
            continue;
        }
        seen += 1;
        alloc.places[addr as usize] = Place::Spill(60);
        alloc.places[value as usize] = Place::Spill(61);
        alloc.spill_count = 62;
        let mut frame = compute_frame(&func, &alloc, target.abi(), target, 0);
        assert!(frame.dynamic_sp, "the VLA moves sp");
        frame.local_base = false;
        let (mut code, scratch) = (CodeBuf::default(), ScratchPool::new());
        let (at, want) = match *inst {
            Inst::Load { disp, kind, .. } => {
                let dst = Place::Spill(61);
                let at = emit_load(
                    &mut code, dst, addr, disp, kind, false, &alloc, frame, &scratch, None,
                    &mut None,
                );
                (at, enc_ldr_imm(Reg::X17, Reg(16), 0))
            }
            Inst::Store { disp, kind, .. } => {
                let at = emit_store(
                    &mut code,
                    v as u32,
                    Place::None,
                    addr,
                    disp,
                    value,
                    kind,
                    &func,
                    &alloc,
                    frame,
                    &scratch,
                    None,
                    &mut None,
                );
                (at, enc_str_imm(Reg::X17, Reg(16), 0))
            }
            _ => unreachable!(),
        };
        let at = at.expect("emitted").expect("one access");
        let words: Vec<u32> = (code.as_chunks::<4>().0.iter())
            .map(|c| u32::from_le_bytes(*c))
            .collect();
        assert_eq!(words[at / 4], want.word, "{inst:?}: {words:08x?}");
        let through_x16 = |w: &&u32| **w & 0xFFBF_FFE0 == 0xF900_0200;
        assert!(
            words.iter().filter(through_x16).count() > 1,
            "{inst:?}: {words:08x?}"
        );
    }
    assert_eq!(seen, 2);
}

/// The contracted multiply-accumulate over `c - a*b`, with the
/// operand places the test forces. Returns the emitted words.
fn emit_spilled_mul_add(dst: Place) -> Vec<u32> {
    try_emit_spilled_mul_add(dst).expect("emit_mul_add bailed")
}

/// [`emit_spilled_mul_add`] returning the emit's own verdict.
fn try_emit_spilled_mul_add(dst: Place) -> Result<Vec<u32>, Unsupported> {
    let target = Target::MacOSAarch64;
    let program = Compiler::with_target(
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
    let mut alloc =
        super::super::ssa::reg_alloc::allocate(&func, target, crate::badc_codegen::FixedRegs::NONE);
    for (i, operand) in [a, b, c].into_iter().enumerate() {
        alloc.places[operand as usize] = Place::Spill(i as u32);
    }
    alloc.places[v as usize] = dst;
    alloc.spill_count = alloc.spill_count.max(4);
    let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
    let scratch = ScratchPool::new();
    let mut code = CodeBuf::default();
    emit_mul_add(&mut code, dst, a, b, c, true, &alloc, frame, &scratch)?;
    Ok(code
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}

/// A result the integer form cannot hold is refused with the form and the
/// operand named, so the diagnostic is that text rather than a generic one.
#[test]
fn mul_add_fp_result_names_the_refused_form() {
    let e = try_emit_spilled_mul_add(Place::FpReg(0)).expect_err("an FP result has no MulAdd");
    assert_eq!(e.reason(), "MulAdd: dst not int reg / spill");
}

/// Three spilled operands and a register result: the reloads take
/// the two scratch registers and the result's own, and the fused
/// `msub` reads three distinct registers.
#[test]
fn mul_add_spilled_operands_use_three_registers() {
    let words = emit_spilled_mul_add(Place::IntReg(5));
    let msub = words
        .iter()
        .copied()
        .find(|w| w & 0xFFE0_8000 == 0x9B00_8000)
        .expect("an MSUB word");
    let (rm, ra, rn) = ((msub >> 16) & 0x1f, (msub >> 10) & 0x1f, (msub >> 5) & 0x1f);
    assert_eq!(msub & 0x1f, 5, "result register");
    assert!(
        rn != rm && rn != ra && rm != ra,
        "reloads collided: {words:08x?}",
    );
}

/// A spilled result leaves no third register, so the same node
/// falls back to the `mul` / `sub` pair, and the subtract reads the
/// addend rather than the product as its left operand.
#[test]
fn mul_add_spilled_result_falls_back_to_mul_sub() {
    let words = emit_spilled_mul_add(Place::Spill(3));
    assert!(
        !words.iter().any(|w| w & 0xFFE0_8000 == 0x9B00_8000),
        "no MSUB is encodable here: {words:08x?}",
    );
    let mul = words
        .iter()
        .copied()
        .find(|w| w & 0xFFE0_FC00 == 0x9B00_7C00)
        .expect("a MUL word");
    let product = mul & 0x1f;
    let sub = words
        .iter()
        .copied()
        .find(|w| w & 0xFFE0_FC00 == 0xCB00_0000)
        .expect("a SUB word");
    assert_eq!((sub >> 16) & 0x1f, product, "subtracts the product");
    assert_ne!((sub >> 5) & 0x1f, product, "the addend is the left operand");
}

/// `a | (b << 16)` folded into one shifted-register `orr`, with both
/// operands spilled and the result placed at `dst`. Returns the words.
fn try_emit_spilled_shift_op(dst: Place) -> Result<Vec<u32>, Unsupported> {
    let target = Target::MacOSAarch64;
    let program = Compiler::with_target(
        "long long f(long long a, long long b){ return a | (b << 16); } \
         int main(void){ return 0; }"
            .into(),
        target,
    )
    .compile()
    .expect("compile");
    let mut funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
            .expect("ssa");
    crate::badc_codegen::passes::shifted_operand::run(&mut funcs);
    let (func, v, op, lhs, rhs, shift, amount) = funcs
        .into_iter()
        .find_map(|f| {
            let found = f.insts.iter().enumerate().find_map(|(v, i)| match *i {
                Inst::ShiftOp {
                    op,
                    lhs,
                    rhs,
                    shift,
                    amount,
                } => Some((
                    v as crate::badc_codegen::ir::ValueId,
                    op,
                    lhs,
                    rhs,
                    shift,
                    amount,
                )),
                _ => None,
            })?;
            Some((f, found.0, found.1, found.2, found.3, found.4, found.5))
        })
        .expect("a function with a ShiftOp");
    let mut alloc =
        super::super::ssa::reg_alloc::allocate(&func, target, crate::badc_codegen::FixedRegs::NONE);
    alloc.places[lhs as usize] = Place::Spill(0);
    alloc.places[rhs as usize] = Place::Spill(1);
    alloc.places[v as usize] = dst;
    alloc.spill_count = alloc.spill_count.max(3);
    let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
    let scratch = ScratchPool::new();
    let mut code = CodeBuf::default();
    emit_shift_op(
        &mut code, v, op, lhs, rhs, shift, amount, &alloc, frame, &scratch,
    )?;
    Ok(code
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}

/// The 64-bit `orr` (shifted register) word among `words`, as `(rd, rn,
/// rm, shift type, amount)`.
fn shifted_orr(words: &[u32]) -> (u32, u32, u32, u32, u32) {
    let w = words
        .iter()
        .copied()
        .find(|w| w & 0xFF20_0000 == 0xAA00_0000)
        .expect("an ORR (shifted register) word");
    (
        w & 0x1f,
        (w >> 5) & 0x1f,
        (w >> 16) & 0x1f,
        (w >> 22) & 3,
        (w >> 10) & 0x3f,
    )
}

/// Two spilled operands reload into two scratch registers, and the `orr`
/// shifts the second by 16 into the result register.
#[test]
fn shift_op_spilled_operands_reload_into_two_registers() {
    let words = try_emit_spilled_shift_op(Place::IntReg(5)).expect("emit_shift_op bailed");
    let (rd, rn, rm, kind, amount) = shifted_orr(&words);
    assert_eq!((rd, kind, amount), (5, 0, 16), "{words:08x?}");
    assert_ne!(rn, rm, "reloads collided: {words:08x?}");
}

/// A spilled result is computed in a scratch register and stored back.
#[test]
fn shift_op_spilled_result_is_stored() {
    let words = try_emit_spilled_shift_op(Place::Spill(2)).expect("emit_shift_op bailed");
    let (rd, ..) = shifted_orr(&words);
    let at = words
        .iter()
        .position(|w| w & 0xFF20_0000 == 0xAA00_0000)
        .unwrap();
    let last = *words.last().unwrap();
    assert!(at + 1 < words.len(), "no store after the orr: {words:08x?}");
    assert_eq!(
        last & 0x1f,
        rd,
        "the store writes the orr's result: {words:08x?}"
    );
}

/// A result the integer form cannot hold is refused with the form named.
#[test]
fn shift_op_fp_result_names_the_refused_form() {
    let e = try_emit_spilled_shift_op(Place::FpReg(0)).expect_err("an FP result has no ShiftOp");
    assert_eq!(e.reason(), "ShiftOp: dst not int reg / spill");
}

/// `(x << 20) >> 40` folded into one `sbfx`, with its operand spilled and
/// the result placed at `dst`. Returns the words.
fn try_emit_spilled_bit_field(dst: Place) -> Result<Vec<u32>, Unsupported> {
    let target = Target::MacOSAarch64;
    let program = Compiler::with_target(
        "long long f(long long x){ return (x << 20) >> 40; } int main(void){ return 0; }".into(),
        target,
    )
    .compile()
    .expect("compile");
    let mut funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
            .expect("ssa");
    crate::badc_codegen::passes::bit_field::run(&mut funcs);
    let (func, v, value, lsb, width, signed) = funcs
        .into_iter()
        .find_map(|f| {
            let found = f.insts.iter().enumerate().find_map(|(v, i)| match *i {
                Inst::BitField {
                    value,
                    lsb,
                    width,
                    signed,
                } => Some((
                    v as crate::badc_codegen::ir::ValueId,
                    value,
                    lsb,
                    width,
                    signed,
                )),
                _ => None,
            })?;
            Some((f, found.0, found.1, found.2, found.3, found.4))
        })
        .expect("a function with a BitField");
    let mut alloc =
        super::super::ssa::reg_alloc::allocate(&func, target, crate::badc_codegen::FixedRegs::NONE);
    alloc.places[value as usize] = Place::Spill(0);
    alloc.places[v as usize] = dst;
    alloc.spill_count = alloc.spill_count.max(2);
    let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
    let scratch = ScratchPool::new();
    let mut code = CodeBuf::default();
    emit_bit_field(
        &mut code, dst, value, lsb, width, signed, &alloc, frame, &scratch,
    )?;
    Ok(code
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}

/// A spilled operand reloads into a scratch, the `sbfx` takes bits 20..44
/// into the result register, and a spilled result is stored after it.
#[test]
fn bit_field_spilled_operand_and_result() {
    // 64-bit SBFM with immr = 20, imms = 43.
    let is_sbfx = |w: u32| w & 0xFFFF_FC00 == 0x9354_AC00;
    let words = try_emit_spilled_bit_field(Place::IntReg(5)).expect("emit_bit_field bailed");
    let at = words.iter().position(|&w| is_sbfx(w)).expect("an sbfx");
    assert!(at > 0, "no reload ahead of the sbfx: {words:08x?}");
    assert_eq!(words[at] & 0x1f, 5, "{words:08x?}");
    let words = try_emit_spilled_bit_field(Place::Spill(1)).expect("emit_bit_field bailed");
    let at = words.iter().position(|&w| is_sbfx(w)).expect("an sbfx");
    assert!(
        at + 1 < words.len(),
        "no store after the sbfx: {words:08x?}"
    );
    assert_eq!(
        words[words.len() - 1] & 0x1f,
        words[at] & 0x1f,
        "{words:08x?}"
    );
    let e = try_emit_spilled_bit_field(Place::FpReg(0)).expect_err("an FP result has no field");
    assert_eq!(e.reason(), "BitField: dst not int reg / spill");
}

/// The first function of `src` holding an instruction `pick` accepts, its
/// allocation over the full pool, and that instruction's value.
fn func_with(
    src: &str,
    target: Target,
    pick: impl Fn(&Inst) -> bool,
) -> (FunctionSsa, Allocation, crate::badc_codegen::ir::ValueId) {
    let program = Compiler::with_target(src.into(), target)
        .compile()
        .expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa");
    let func = funcs
        .into_iter()
        .find(|f| f.insts.iter().any(&pick))
        .expect("a function with the instruction");
    let v = func.insts.iter().position(&pick).expect("the instruction");
    let alloc =
        super::super::ssa::reg_alloc::allocate(&func, target, crate::badc_codegen::FixedRegs::NONE);
    (func, alloc, v as crate::badc_codegen::ir::ValueId)
}

fn le_words(code: &[u8]) -> Vec<u32> {
    code.as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect()
}

/// `a % b` with the places the test forces on (result, dividend, divisor):
/// whether the frame saves x19, and the emitted words.
fn emit_forced_modulo(places: [Place; 3]) -> (bool, Vec<u32>) {
    let target = Target::LinuxAarch64;
    let (func, mut alloc, v) = func_with(
        "long f(long a, long b){ return a % b; } int main(void){ return 0; }",
        target,
        |i| matches!(i, Inst::Binop { op: BinOp::Mod, .. }),
    );
    let Inst::Binop { lhs, rhs, .. } = func.insts[v as usize] else {
        unreachable!()
    };
    for (value, place) in [v, lhs, rhs].into_iter().zip(places) {
        alloc.places[value as usize] = place;
    }
    alloc.spill_count = alloc.spill_count.max(3);
    let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
    let mut code = CodeBuf::default();
    emit_binop(
        &mut code,
        BinOp::Mod,
        v,
        places[0],
        lhs,
        rhs,
        &func,
        &alloc,
        frame,
        &ScratchPool::new(),
    )
    .expect("emit_binop");
    (frame.uses_x19, le_words(&code))
}

/// The quotient register of the `sdiv` in `words`.
fn sdiv_rd(words: &[u32]) -> u32 {
    words
        .iter()
        .find(|&&w| w & 0xFFE0_FC00 == 0x9AC0_0C00)
        .expect("an SDIV word")
        & 31
}

/// The words `src`'s first division emits, its mark set by the test.
fn div_words(src: &str, narrow: bool) -> Vec<u32> {
    let target = Target::LinuxAarch64;
    let (mut func, alloc, v) = func_with(src, target, |i| {
        matches!(
            i,
            Inst::Binop {
                op: BinOp::Div | BinOp::Divu,
                ..
            }
        )
    });
    let Inst::Binop { op, lhs, rhs, .. } = func.insts[v as usize] else {
        unreachable!()
    };
    func.div32.resize(v as usize + 1, false);
    func.div32[v as usize] = narrow;
    let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
    let mut code = CodeBuf::default();
    emit_binop(
        &mut code,
        op,
        v,
        place_of(&alloc, v),
        lhs,
        rhs,
        &func,
        &alloc,
        frame,
        &ScratchPool::new(),
    )
    .expect("emit_binop");
    le_words(&code)
}

/// A division of 32-bit operands issues `sdiv` / `udiv` on the W
/// registers (SF clear; the quotient lands zero-extended in the X
/// register); a 64-bit operand keeps the X form.
#[test]
fn division_of_32_bit_operands_takes_the_w_register_form() {
    let narrow = div_words(
        "int f(int a, int b){ return a / b; } int main(void){ return 0; }",
        true,
    );
    assert!(
        narrow.iter().any(|&w| w & 0xFFE0_FC00 == 0x1AC0_0C00),
        "{narrow:08x?}"
    );
    let wide = div_words(
        "long f(long a, long b){ return a / b; } int main(void){ return 0; }",
        false,
    );
    assert!(
        wide.iter().any(|&w| w & 0xFFE0_FC00 == 0x9AC0_0C00),
        "{wide:08x?}"
    );
    let unarrow = div_words(
        "unsigned f(unsigned a, unsigned b){ return a / b; } int main(void){ return 0; }",
        true,
    );
    assert!(
        unarrow.iter().any(|&w| w & 0xFFE0_FC00 == 0x1AC0_0800),
        "{unarrow:08x?}"
    );
}

/// A modulo whose dividend, divisor and result all spill leaves neither
/// scratch free for the quotient: it takes x19, and the frame saves it.
#[test]
fn modulo_with_every_place_spilled_takes_x19_and_the_frame_saves_it() {
    let (saves, words) = emit_forced_modulo([Place::Spill(2), Place::Spill(0), Place::Spill(1)]);
    assert_eq!(sdiv_rd(&words), 19, "{words:08x?}");
    assert!(saves, "x19 is written, so the frame saves it");
}

/// One free register among the three is the quotient: no x19, no save.
#[test]
fn modulo_with_a_register_place_leaves_x19_alone() {
    for places in [
        [Place::IntReg(5), Place::Spill(0), Place::Spill(1)],
        [Place::Spill(2), Place::IntReg(1), Place::Spill(1)],
        [Place::Spill(2), Place::Spill(0), Place::IntReg(2)],
    ] {
        let (saves, words) = emit_forced_modulo(places);
        assert_ne!(sdiv_rd(&words), 19, "{places:?}: {words:08x?}");
        assert!(!saves, "{places:?}: x19 is not written");
    }
}

/// The frame decision and the lowering read one allocation; a lowering that
/// reaches x19 in a frame computed without the save is refused.
#[test]
#[should_panic(expected = "x19 taken in a frame that does not save it")]
fn x19_taken_without_its_save_is_refused() {
    let target = Target::LinuxAarch64;
    let (func, mut alloc, v) = func_with(
        "long f(long a, long b){ return a % b; } int main(void){ return 0; }",
        target,
        |i| matches!(i, Inst::Binop { op: BinOp::Mod, .. }),
    );
    let Inst::Binop { lhs, rhs, .. } = func.insts[v as usize] else {
        unreachable!()
    };
    alloc.places[lhs as usize] = Place::Spill(0);
    alloc.places[rhs as usize] = Place::Spill(1);
    alloc.places[v as usize] = Place::IntReg(5);
    alloc.spill_count = alloc.spill_count.max(3);
    let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
    assert!(!frame.uses_x19);
    alloc.places[v as usize] = Place::Spill(2);
    let mut code = CodeBuf::default();
    let _ = emit_binop(
        &mut code,
        BinOp::Mod,
        v,
        Place::Spill(2),
        lhs,
        rhs,
        &func,
        &alloc,
        frame,
        &ScratchPool::new(),
    );
}

const VA_ARG_SRC: &str = "#include <stdarg.h>\n\
    long f(int n, ...){ va_list ap; va_start(ap, n); long r = va_arg(ap, long); \
    va_end(ap); return r + n; }\n\
    int main(void){ return 0; }";

/// `va_arg` with the places the test forces on (cursor address, result):
/// the function, its allocation and the intrinsic's value.
fn forced_va_arg(
    target: Target,
    ap_place: Place,
    dst: Place,
) -> (FunctionSsa, Allocation, crate::badc_codegen::ir::ValueId) {
    let is_va_arg = |i: &Inst| matches!(i, Inst::Intrinsic { kind, .. } if *kind == crate::badc_codegen::op::Intrinsic::VaArg as i64);
    let (func, mut alloc, v) = func_with(VA_ARG_SRC, target, is_va_arg);
    let Inst::Intrinsic { args, .. } = &func.insts[v as usize] else {
        unreachable!()
    };
    alloc.places[args[0] as usize] = ap_place;
    alloc.places[v as usize] = dst;
    alloc.spill_count = alloc.spill_count.max(2);
    (func, alloc, v)
}

/// The cursor `va_arg` with a spilled cursor address and a spilled result
/// holds both scratches, so the advance takes x19 and the frame saves it; a
/// register result frees one.
#[cfg(feature = "headers")]
#[test]
fn cursor_va_arg_takes_x19_only_with_both_places_spilled() {
    let target = Target::MacOSAarch64;
    for (dst, takes) in [(Place::Spill(1), true), (Place::IntReg(5), false)] {
        let (func, alloc, v) = forced_va_arg(target, Place::Spill(0), dst);
        let Inst::Intrinsic { args, .. } = &func.insts[v as usize] else {
            unreachable!()
        };
        let frame = compute_frame(&func, &alloc, target.abi(), target, 0);
        assert_eq!(frame.uses_x19, takes, "{dst:?}");
        let mut code = CodeBuf::default();
        emit_va_arg_cursor(
            &mut code,
            &func,
            args,
            dst,
            &alloc,
            frame,
            &ScratchPool::new(),
        )
        .expect("emit_va_arg_cursor");
        let words = le_words(&code);
        // `add x19, xn, #imm`, the cursor advance.
        let advances_x19 = words.iter().any(|&w| w & 0xFFC0_001F == 0x9100_0013);
        assert_eq!(advances_x19, takes, "{dst:?}: {words:08x?}");
    }
}

/// The AAPCS64 `va_list` lowering takes no third scratch, whatever spills.
#[cfg(feature = "headers")]
#[test]
fn aapcs64_va_arg_leaves_x19_alone() {
    let target = Target::LinuxAarch64;
    let (func, alloc, _) = forced_va_arg(target, Place::Spill(0), Place::Spill(1));
    assert!(!compute_frame(&func, &alloc, target.abi(), target, 0).uses_x19);
}

/// `return 1 + 2;` exercises the Binop + BinopI handlers
/// (the walker emits `Imm 1; Psh; Imm 2; Add` plus the
/// int-promotion shl/shr; the walker's BinopI imm-fold may
/// rewrite the Add into BinopI directly).
#[test]
fn emit_return_one_plus_two() {
    let (func, alloc) = lift_and_alloc("int main(void) { return 1 + 2; }", Target::MacOSAarch64);
    let mut code = crate::badc_codegen::ssa::code_buf::CodeBuf::default();
    let mut fx = Vec::new();
    let mut plt = Vec::new();
    let mut data_fx = Vec::new();
    let mut pf_fx = Vec::new();
    let imps = super::super::ResolvedImports::default();
    let mut tls_idx = Vec::new();
    let mut user_data_refs: Vec<super::super::UserExternDataRef> = Vec::new();
    let extern_data_names: alloc::collections::BTreeMap<u32, alloc::string::String> =
        alloc::collections::BTreeMap::new();
    let extern_tls_names: alloc::collections::BTreeMap<u32, crate::badc_codegen::TlsSymbolRef> =
        alloc::collections::BTreeMap::new();
    let mut tlv_fx = Vec::new();
    let mut tlv_desc = Vec::new();
    let mut pc_to_native = alloc::vec![usize::MAX; func.end_pc + 1];
    let mut ssa_line_rows = super::super::ssa::emit_common::LineRows::default();
    let mut prologue_native: alloc::collections::BTreeMap<usize, usize> =
        alloc::collections::BTreeMap::new();
    let mut elf_tpoff = Vec::new();
    let mut asm_sections = AsmSectionSink::default();
    let mut asm_extern_call_sites = Vec::new();
    let mut asm_sym_fixups = Vec::new();
    let mut text_align: usize = 16;
    let mut label_relocs = Vec::new();
    let mut text_data_ranges = Vec::new();
    let ok = {
        let mut cx = super::super::ssa::emit_common::EmitCtx {
            code: &mut code,
            plt_call_fixups: &mut plt,
            data_fixups: &mut data_fx,
            user_extern_data_refs: &mut user_data_refs,
            pending_func_fixups: &mut pf_fx,
            tls_index_fixups: &mut tls_idx,
            elf_tpoff_fixups: &mut elf_tpoff,
            ssa_line_rows: &mut ssa_line_rows,
            pc_to_native: &mut pc_to_native,
            prologue_native: &mut prologue_native,
            asm_sections: &mut asm_sections,
            asm_extern_call_sites: &mut asm_extern_call_sites,
            asm_sym_fixups: &mut asm_sym_fixups,
            text_align: &mut text_align,
            label_relocs: &mut label_relocs,
            text_data_ranges: &mut text_data_ranges,
            local_shift_bytes: &mut alloc::collections::BTreeMap::new(),
            frame_stack: &mut alloc::collections::BTreeMap::new(),
            asm_warnings: &mut alloc::vec::Vec::new(),
            param_frame_offsets: &mut alloc::collections::BTreeMap::new(),
            region_frame_offsets: &mut alloc::collections::BTreeMap::new(),
            mcount_sites: &mut alloc::vec::Vec::new(),
            early_returns: &mut alloc::vec::Vec::new(),
            seh_rows: &mut alloc::vec::Vec::new(),
            a64_unwind: &mut alloc::vec::Vec::new(),
            funclet_frames: &mut alloc::collections::BTreeMap::new(),
        };
        emit_function(
            &func,
            &alloc,
            Target::MacOSAarch64,
            &mut cx,
            &mut fx,
            &extern_data_names,
            &extern_tls_names,
            8,
            &imps,
            &mut tlv_fx,
            &mut tlv_desc,
            &alloc::collections::BTreeMap::new(),
            &Default::default(),
            &[],
            &mut Vec::new(),
            &mut Vec::new(),
            &mut None,
            false,
            false,
            &mut super::super::RodataBuild::default(),
            false,
            super::super::Hardening::NONE,
            super::super::StackProtect::OFF,
            super::super::FunctionEntry::default(),
            super::super::FixedRegs::NONE,
            false,
            true,
            &alloc::collections::BTreeMap::new(),
            false,
        )
    };
    assert!(ok.is_ok(), "binop handler should cover Add + Shl + Shr");
    assert_eq!(code.len() % 4, 0);
}

/// `if (x > 0) return 1; else return 0;` exercises the
/// comparison binop path (cmp + cset), the branch terminator
/// path (CBZ + fixup), and the multi-block walk.
#[test]
fn emit_if_else_returns() {
    let (func, alloc) = lift_and_alloc(
        "int test(int x) { if (x > 0) return 1; else return 0; } \
         int main(void) { return test(5); }",
        Target::MacOSAarch64,
    );
    // The first function is `test`; the walker order is
    // declaration order, but `Inst::Call` for main isn't in
    // the thin slice yet, so we only check that `test` emits
    // cleanly. main will fall back.
    let mut code = crate::badc_codegen::ssa::code_buf::CodeBuf::default();
    let mut fx = Vec::new();
    let mut plt = Vec::new();
    let mut data_fx = Vec::new();
    let mut pf_fx = Vec::new();
    let imps = super::super::ResolvedImports::default();
    let mut tls_idx = Vec::new();
    let mut user_data_refs: Vec<super::super::UserExternDataRef> = Vec::new();
    let extern_data_names: alloc::collections::BTreeMap<u32, alloc::string::String> =
        alloc::collections::BTreeMap::new();
    let extern_tls_names: alloc::collections::BTreeMap<u32, crate::badc_codegen::TlsSymbolRef> =
        alloc::collections::BTreeMap::new();
    let mut tlv_fx = Vec::new();
    let mut tlv_desc = Vec::new();
    let mut pc_to_native = alloc::vec![usize::MAX; func.end_pc + 1];
    let mut ssa_line_rows = super::super::ssa::emit_common::LineRows::default();
    let mut prologue_native: alloc::collections::BTreeMap<usize, usize> =
        alloc::collections::BTreeMap::new();
    let mut elf_tpoff = Vec::new();
    let mut asm_sections = AsmSectionSink::default();
    let mut asm_extern_call_sites = Vec::new();
    let mut asm_sym_fixups = Vec::new();
    let mut text_align: usize = 16;
    let mut label_relocs = Vec::new();
    let mut text_data_ranges = Vec::new();
    let ok = {
        let mut cx = super::super::ssa::emit_common::EmitCtx {
            code: &mut code,
            plt_call_fixups: &mut plt,
            data_fixups: &mut data_fx,
            user_extern_data_refs: &mut user_data_refs,
            pending_func_fixups: &mut pf_fx,
            tls_index_fixups: &mut tls_idx,
            elf_tpoff_fixups: &mut elf_tpoff,
            ssa_line_rows: &mut ssa_line_rows,
            pc_to_native: &mut pc_to_native,
            prologue_native: &mut prologue_native,
            asm_sections: &mut asm_sections,
            asm_extern_call_sites: &mut asm_extern_call_sites,
            asm_sym_fixups: &mut asm_sym_fixups,
            text_align: &mut text_align,
            label_relocs: &mut label_relocs,
            text_data_ranges: &mut text_data_ranges,
            local_shift_bytes: &mut alloc::collections::BTreeMap::new(),
            frame_stack: &mut alloc::collections::BTreeMap::new(),
            asm_warnings: &mut alloc::vec::Vec::new(),
            param_frame_offsets: &mut alloc::collections::BTreeMap::new(),
            region_frame_offsets: &mut alloc::collections::BTreeMap::new(),
            mcount_sites: &mut alloc::vec::Vec::new(),
            early_returns: &mut alloc::vec::Vec::new(),
            seh_rows: &mut alloc::vec::Vec::new(),
            a64_unwind: &mut alloc::vec::Vec::new(),
            funclet_frames: &mut alloc::collections::BTreeMap::new(),
        };
        emit_function(
            &func,
            &alloc,
            Target::MacOSAarch64,
            &mut cx,
            &mut fx,
            &extern_data_names,
            &extern_tls_names,
            8,
            &imps,
            &mut tlv_fx,
            &mut tlv_desc,
            &alloc::collections::BTreeMap::new(),
            &Default::default(),
            &[],
            &mut Vec::new(),
            &mut Vec::new(),
            &mut None,
            false,
            false,
            &mut super::super::RodataBuild::default(),
            false,
            super::super::Hardening::NONE,
            super::super::StackProtect::OFF,
            super::super::FunctionEntry::default(),
            super::super::FixedRegs::NONE,
            false,
            true,
            &alloc::collections::BTreeMap::new(),
            false,
        )
    };
    assert!(
        ok.is_ok(),
        "`test` should emit via the thin slice (cmp + cset + cbz + ldr params)"
    );
}
