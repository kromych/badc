//! Inline-asm operand tests: constraint classification (exercised
//! directly so the rules hold for every target regardless of the host)
//! and the template / operand diagnostics.

use crate::badc_codegen::ir::AsmConstraint;

/// A `call` to a numeric local label of the same x86_64 asm block is the
/// rel32 near call to it, backward and forward: `E8 F5 FF FF FF` back over
/// `movl $7, %eax; ret`, and `E8 02 00 00 00` forward over a two-byte
/// `jmp`. The fixture runs it in the x86_64 tables.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn a_call_to_a_local_label_is_a_rel32_near_call() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let src = super::load_fixture("inline_asm_x64_call_local_label.c");
    for target in [Target::LinuxX64, Target::WindowsX64] {
        let copts = CompileOptions {
            no_entry_point: true,
            ..Default::default()
        };
        let program = Compiler::with_options(src.clone(), target, copts)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let obj = crate::emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        for call in [
            [0xE8, 0xF5, 0xFF, 0xFF, 0xFF],
            [0xE8, 0x02, 0x00, 0x00, 0x00],
        ] {
            assert!(obj.windows(5).any(|w| w == call), "{target:?}: {call:02x?}");
        }
    }
}

/// A constant operand printed with `%c` or `%P`, as GCC prints it, is a
/// based memory operand's displacement, alone or in an expression; an
/// operand with no constant there is an error.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn a_constant_operand_displaces_a_based_memory_operand() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let emit = |src: &str| {
        let copts = CompileOptions {
            no_entry_point: true,
            ..Default::default()
        };
        let program = Compiler::with_options(String::from(src), Target::LinuxX64, copts)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        crate::emit_native_with_options(&program, Target::LinuxX64, opts).map_err(|e| e.to_string())
    };
    let obj = emit(
        "int f(int x) { int r; __asm__(\"leal %c1(%%rdi), %%eax\" : \"=a\"(r) : \"i\"(4), \"D\"(x)); return r; }\n\
         int g(int x) { int r; __asm__(\"leal %P1(%%rdi), %%eax\" : \"=a\"(r) : \"i\"(-8), \"D\"(x)); return r; }\n\
         int h(int x) { int r; __asm__(\"leal 4+%c1(%%rdi,%%rdi,2), %%eax\" : \"=a\"(r) : \"i\"(3), \"D\"(x)); return r; }\n\
         int k(int x) { int r; __asm__(\"leal %c[k](%%rdi), %%eax\" : \"=a\"(r) : [k] \"i\"(100), \"D\"(x)); return r; }\n",
    )
    .expect("emit");
    for lea in [
        &[0x8D, 0x47, 0x04][..],
        &[0x8D, 0x47, 0xF8],
        &[0x8D, 0x44, 0x7F, 0x07],
        &[0x8D, 0x47, 0x64],
    ] {
        assert!(obj.windows(lea.len()).any(|w| w == lea), "{lea:02x?}");
    }
    let err = emit(
        "int f(int x, int y) { int r; __asm__(\"leal %c2(%%rdi), %%eax\" : \"=a\"(r) : \"D\"(x), \"r\"(y)); return r; }\n",
    )
    .expect_err("a register operand has no constant");
    assert!(err.contains("operand %2 is not a constant"), "{err}");
}

/// `loop` and its relatives have only the rel8 form: a local label past the
/// byte's reach, or an `asm goto` label, is refused rather than encoded.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn a_rel8_only_branch_is_refused_past_its_reach() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let emit = |src: &str| {
        let copts = CompileOptions {
            no_entry_point: true,
            ..Default::default()
        };
        let program = Compiler::with_options(String::from(src), Target::LinuxX64, copts)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        crate::emit_native_with_options(&program, Target::LinuxX64, opts).map_err(|e| e.to_string())
    };
    let near =
        "void f(long n) { __asm__ volatile(\"1: .skip 126, 0x90\\n\\tloop 1b\" : \"+c\"(n)); }";
    let obj = emit(near).expect("in reach");
    assert!(
        obj.windows(2).any(|w| w == [0xE2, 0x80]),
        "loop back over 128 bytes"
    );
    let far = near.replace("126", "127");
    let err = emit(&far).expect_err("past rel8");
    assert!(
        err.contains("inline asm: `loop` target out of rel8 reach"),
        "{err}"
    );
    let goto = "void g(long n) { __asm__ goto(\"jrcxz %l[out]\" : : \"c\"(n) : : out); out:; }";
    let err = emit(goto).expect_err("asm goto");
    assert!(err.contains("`jrcxz` has only a rel8 form"), "{err}");
}

/// `.extern` declares a symbol undefined names already are, so GNU as
/// accepts and ignores it (GNU as manual, ".extern"), in a function's asm
/// statement as at file scope; the statement's instructions still assemble.
#[cfg(all(feature = "native-emit", feature = "assembler"))]
#[test]
fn an_extern_directive_in_a_function_asm_statement_is_accepted() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let src = "void f(void) { __asm__ volatile(\".extern ext_a\\n\\tnop\\n\\t.extern ext_b, ext_c\"); }\n\
               __asm__(\".extern ext_d\");\n";
    for (target, nop) in [
        (Target::LinuxX64, &[0x90u8][..]),
        (Target::LinuxAarch64, &[0x1F, 0x20, 0x03, 0xD5][..]),
    ] {
        if !super::native_target_enabled(target) {
            continue;
        }
        let copts = CompileOptions {
            no_entry_point: true,
            ..Default::default()
        };
        let program = Compiler::with_options(String::from(src), target, copts)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let obj = crate::emit_native_with_options(&program, target, opts).expect("emit");
        assert!(obj.windows(nop.len()).any(|w| w == nop), "{target:?}");
    }
}

/// Classify an output constraint for an x86_64 target.
/// A basic asm statement's template reaches the assembler unsubstituted
/// (GCC manual, "Basic Asm"), so its `%k1` is the opmask register; in
/// extended asm the register is `%%k1` and `%k0` is operand 0's 32-bit form.
/// Both encode `kmovq %rax, %k1` as clang does.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn a_basic_asm_template_is_not_substituted() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let src = "void f(void) { __asm__ volatile(\"kmovq %rax,%k1\"); }\n\
               void g(int x) { __asm__ volatile(\"kmovq %%rax,%%k1\" :: \"r\"(x)); }\n";
    let copts = CompileOptions {
        no_entry_point: true,
        ..Default::default()
    };
    let program = Compiler::with_options(String::from(src), Target::LinuxX64, copts)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let obj = crate::emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let kmovq = [0xC4, 0xE1, 0xFB, 0x92, 0xC8];
    assert_eq!(obj.windows(5).filter(|w| *w == kmovq).count(), 2);
}

fn out(cstr: &str) -> Option<(AsmConstraint, bool)> {
    crate::badc_codegen::asm::parse_asm_constraint(cstr, true, 0, true)
}

/// Classify an input constraint for an x86_64 target. One output is
/// already parsed, so `"0"` resolves.
fn inp(cstr: &str) -> Option<(AsmConstraint, bool)> {
    crate::badc_codegen::asm::parse_asm_constraint(cstr, false, 1, true)
}

/// `X` is any operand, settled once the function is built; AArch64's `S` is
/// a symbolic address, an input only, and the x86 class letters name no
/// AArch64 register.
#[test]
fn x_and_aarch64_s_constraints_classify() {
    use crate::badc_codegen::asm::parse_asm_constraint;
    for x86 in [true, false] {
        assert_eq!(
            parse_asm_constraint("X", false, 0, x86),
            Some((AsmConstraint::Any, false))
        );
    }
    assert_eq!(
        parse_asm_constraint("S", false, 0, false),
        Some((AsmConstraint::Imm, false))
    );
    assert_eq!(parse_asm_constraint("=S", true, 0, false), None);
    assert_eq!(inp("S"), Some((AsmConstraint::Fixed(6), false)));
    for letter in ["a", "b", "c", "d", "D"] {
        assert_eq!(
            parse_asm_constraint(letter, false, 0, false),
            None,
            "{letter}"
        );
    }
}

#[test]
fn register_alternative_wins_over_memory() {
    // A constraint offering both a register and memory takes the
    // register, in output position as well as input.
    for c in ["=rm", "=qm", "=gm", "=mr", "+rm"] {
        assert_eq!(
            out(c).map(|(k, _)| k),
            Some(AsmConstraint::Reg),
            "output `{c}` should take the register alternative"
        );
    }
    for c in ["rm", "qm", "mr"] {
        assert_eq!(
            inp(c).map(|(k, _)| k),
            Some(AsmConstraint::Reg),
            "input `{c}` should take the register alternative"
        );
    }
}

#[test]
fn register_or_immediate_alternatives_keep_the_immediate_arm() {
    // An input offering a general register and an immediate is decided at
    // the operand: a constant prints as the immediate, anything else takes
    // a register. `g` carries the immediate arm: any register, memory or
    // immediate integer.
    for c in ["g", "ri", "rn", "gi", "rmi"] {
        assert_eq!(
            inp(c).map(|(k, _)| k),
            Some(AsmConstraint::RegOrImm {
                reg: None,
                imm: 'i'
            }),
            "input `{c}` should keep the immediate arm"
        );
    }
    // A specific register alongside the immediate keeps the register.
    assert_eq!(
        inp("ci").map(|(k, _)| k),
        Some(AsmConstraint::RegOrImm {
            reg: Some(1),
            imm: 'i'
        })
    );
    // An output is never an immediate.
    assert_eq!(out("=g").map(|(k, _)| k), Some(AsmConstraint::Reg));
    assert_eq!(out("+ri").map(|(k, _)| k), Some(AsmConstraint::Reg));
    assert_eq!(out("=ai").map(|(k, _)| k), Some(AsmConstraint::Fixed(0)));
}

#[test]
fn memory_only_constraint_stays_memory() {
    // With no register alternative there is nothing to prefer.
    for c in ["=m", "+m"] {
        assert_eq!(out(c).map(|(k, _)| k), Some(AsmConstraint::Mem), "{c}");
    }
    assert_eq!(inp("m").map(|(k, _)| k), Some(AsmConstraint::Mem));
}

/// A matching constraint is its whole decimal number: `10` ties the input
/// to output 10 of 11, and an index past the last output is diagnosed.
#[cfg(feature = "inline-asm")]
#[test]
fn a_matching_constraint_is_its_whole_number() {
    let input = |c: &str| crate::badc_codegen::asm::parse_asm_constraint(c, false, 11, true);
    assert_eq!(input("10"), Some((AsmConstraint::Match(10), false)));
    assert_eq!(input("1"), Some((AsmConstraint::Match(1), false)));
    assert_eq!(input("11"), None);
    let src = "int main(void) { long a = 0, b = 1; \
               __asm__ volatile(\"\" : \"+r\"(a) : \"12\"(b)); return (int)a; }";
    let err = crate::Compiler::with_options(
        src.to_string(),
        crate::Target::LinuxX64,
        crate::CompileOptions::default(),
    )
    .compile()
    .err()
    .map(|e| e.to_string())
    .unwrap_or_default();
    assert!(
        err.contains("matching constraint `12` names no output: the last is 0"),
        "{err}"
    );
}

#[test]
fn read_write_flag_tracks_the_plus_modifier() {
    assert_eq!(out("=rm"), Some((AsmConstraint::Reg, false)));
    assert_eq!(out("+rm"), Some((AsmConstraint::Reg, true)));
    assert_eq!(out("+m"), Some((AsmConstraint::Mem, true)));
}

/// A statement over a register operand and an operand bound to a register
/// variable, then a bound output operand.
fn sp_block(template: &str) -> crate::badc_codegen::ir::AsmBlock {
    use crate::badc_codegen::ir::{AsmBlock, AsmOperand, AsmSeg};
    AsmBlock {
        template: template.as_bytes().to_vec(),
        operands: [
            (AsmConstraint::Reg, false),
            (AsmConstraint::Bound(4), false),
            (AsmConstraint::Bound(4), true),
        ]
        .iter()
        .map(|&(constraint, is_output)| AsmOperand {
            constraint,
            is_output,
            is_rw: false,
            width: 8,
            seg: AsmSeg::None,
            static_arg: false,
            value: false,
            volatile_object: false,
            early_clobber: false,
            fp_regs: 0,
        })
        .collect(),
        clobber_regs: 0,
        clobber_fp_regs: 0,
        late_clobbers: (0, 0),
        clobber_memory: true,
        basic: false,
        volatile: true,
    }
}

/// A statement references the stack pointer through its text or through
/// a `%N` naming a bound operand; a bound operand the template never names
/// (a `"+r"` stack-pointer variable that only orders the statement) is out
/// of the template's reach.
#[test]
fn a_bound_operand_names_the_stack_pointer_only_when_the_template_names_it() {
    for (template, names, sp) in [
        ("call *%0", false, false),
        ("mov %1, %0", true, true),
        ("mov %P1, %0", true, true),
        ("mov %%rsp, %0", false, true),
        ("jmp %l1", false, false),
        ("add $1, %%rax # %%1", false, false),
        ("mov %0, %0", false, false),
    ] {
        let b = sp_block(template);
        assert_eq!(b.names_operand(1), names, "{template}");
        assert_eq!(b.references_sp(), sp, "{template}");
    }
}

/// A stack-pointer name a directive keeps from every instruction -- a
/// register list a repetition compares by name, an expression -- is no
/// reference; one a repetition substitutes into an instruction, or one an
/// instruction names, is.
#[test]
fn a_directive_naming_the_stack_pointer_keeps_it_from_the_instructions() {
    for (template, sp) in [
        (
            ".irp rs,rax,rsp\n.ifc %0, %%\\rs\n.long 1\n.endif\n.endr",
            false,
        ),
        (
            "1: movl %k0,%%ds\n.pushsection __ex_table\n.irp rs,esp,ebp\n.set n, 1\n.endr\n.popsection",
            false,
        ),
        (".set slot, rsp", false),
        (".irp rs,rsp\nmov %%\\rs, %0\n.endr", true),
        (".irp rs,rsp\n.irp n,1\npush %%\\rs\n.endr\n.endr", true),
        (".irp rs,rsp\n.irp n,1\n.endr\n.endr\npush %%rax", false),
        (".long 0; mov %%rsp, %0", true),
        ("lbl: mov %%rsp, %0", true),
    ] {
        assert_eq!(sp_block(template).references_sp(), sp, "{template}");
    }
}

/// A memory operand based on sp leaves it in place unless AArch64 writes the
/// base back, and so does sp as a source operand, a compared or pushed one,
/// or a mention in a comment or a directive; sp as the destination, an
/// exchanged operand, or a named bound output operand may move it. Comments
/// are each target's assembler's, labels may be glued to the mnemonic, and
/// mnemonics and register names match without regard to case.
#[test]
fn a_template_may_move_the_stack_pointer_only_by_writing_it() {
    let x86 = [
        ("lock addl $0,-4(%%rsp)", false),
        ("mov 8( %%rsp ), %0", false),
        ("mov rax, [rsp + 8]", false),
        ("mov [rsp + 8], rax", false),
        ("mov %0, %%rsp", true),
        ("lea 8(%%rsp), %%rsp", true),
        ("mov %%rsp, %0", false),
        ("mov rax, rsp", false),
        ("mov rsp, rax", true),
        ("addq $8, %%rsp", true),
        ("movb $0, %%spl", true),
        ("pushq %%rsp\n\tpopq %0", false),
        ("popq %%rsp", true),
        ("cmpq %0, %%rsp", false),
        ("lock xchgq %%rsp, %0", true),
        ("1:xchgq %%rsp, %0", true),
        (".Lsw%=:movq %0, %%rsp", true),
        ("MOVQ %%RSP, %0", false),
        ("movq %0, %%RSP", true),
        ("XCHGQ %%rsp, %0", true),
        ("XADDQ %%rsp, %0", true),
        ("mulxq %0, %%rsp, %0", true),
        ("nop # %%rsp", false),
        ("nop // %%rsp", false),
        ("movq %%rsp, %0 # movq %0, %%rsp", false),
        ("/* # */ movq %0, %%rsp", true),
        ("movq %0, %%rsp # /* ; */", true),
        (".cfi_def_cfa_register %%rsp", false),
        ("mov %1, %0", false),
        ("mov %0, %2", true),
        ("call *%0", false),
    ];
    let a64 = [
        ("ldr %0, [sp, #8]\n\tldr %0, [ sp ]", false),
        ("str %0, [sp, #-16]!", true),
        ("ldr %0, [sp], #16", true),
        ("mov sp, %0", true),
        ("mov %0, sp", false),
        ("add %0, sp, #16", false),
        ("add sp, sp, #16", true),
        ("1: sub sp, sp, %0", true),
        ("1:mov sp, %0", true),
        (".Lsw%=:mov sp, %0", true),
        ("cmp sp, %0", false),
        ("MOV SP, %0", true),
        ("ADD sp, sp, #16", true),
        ("MOV %0, SP", false),
        ("CMP SP, %0", false),
        ("nop // sp", false),
        ("# sp\n\tmov %0, %0", false),
        ("mov %0, sp // mov sp, %0", false),
        ("/* // */ mov sp, %0", true),
        ("mov %1, %0", false),
        ("mov %0, %2", true),
    ];
    for (target, cases) in [
        (crate::Target::LinuxX64, &x86[..]),
        (crate::Target::LinuxAarch64, &a64[..]),
    ] {
        for &(template, moves) in cases {
            assert_eq!(
                sp_block(template).may_move_sp(target),
                moves,
                "{target:?}: {template}"
            );
        }
    }
}

#[test]
fn specific_register_letters_still_pin() {
    // A class letter with no general-register alternative pins the
    // register; adding `r` makes it a multi-alternative that the
    // register path serves instead.
    assert_eq!(out("=a").map(|(k, _)| k), Some(AsmConstraint::Fixed(0)));
    assert_eq!(out("=D").map(|(k, _)| k), Some(AsmConstraint::Fixed(7)));
    assert_eq!(out("=ra").map(|(k, _)| k), Some(AsmConstraint::Reg));
}

#[test]
fn flag_output_conditions_map_to_their_nibbles() {
    let cases = [
        ("=@cco", 0x0u8),
        ("=@ccno", 0x1),
        ("=@ccc", 0x2),
        ("=@ccb", 0x2),
        ("=@ccnae", 0x2),
        ("=@ccnc", 0x3),
        ("=@ccae", 0x3),
        ("=@cce", 0x4),
        ("=@ccz", 0x4),
        ("=@ccne", 0x5),
        ("=@ccnz", 0x5),
        ("=@ccbe", 0x6),
        ("=@cca", 0x7),
        ("=@ccs", 0x8),
        ("=@ccns", 0x9),
        ("=@ccp", 0xA),
        ("=@ccnp", 0xB),
        ("=@ccl", 0xC),
        ("=@ccge", 0xD),
        ("=@ccle", 0xE),
        ("=@ccg", 0xF),
    ];
    for (c, nibble) in cases {
        assert_eq!(
            out(c).map(|(k, _)| k),
            Some(AsmConstraint::Flags(nibble)),
            "{c}"
        );
    }
}

#[test]
fn flag_output_is_rejected_where_it_has_no_meaning() {
    // Input position, read-write, an unknown condition, and any other
    // `@` form are all refused rather than read as class letters --
    // `=@ccc` must never be mistaken for the `c` (rcx) register class.
    assert_eq!(inp("@ccc"), None);
    assert_eq!(out("+@ccc"), None);
    assert_eq!(out("=@ccqq"), None);
    assert_eq!(out("=@foo"), None);
    // AArch64 spells its conditions differently and has no `setcc`
    // materialization here, so the form is not accepted for it.
    assert_eq!(
        crate::badc_codegen::asm::parse_asm_constraint("=@ccc", true, 0, false),
        None
    );
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn template_operand_reference_past_the_operand_list_is_diagnosed() {
    use crate::{NativeOptions, Target};
    // `%N` beyond the last operand indexes the operand list out of
    // bounds in both the native emitter and the interpreter; it must be
    // reported, not panic.
    let program = super::compile_str(
        "int main(void){ long x = 0; __asm__(\"testq %2, %2\" : : \"r\"(x) : \"cc\"); return 0; }",
    );
    let err = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::LinuxX64,
        NativeOptions::default(),
    )
    .expect_err("`%2` names no operand");
    let msg = alloc::format!("{err}");
    assert!(msg.contains("`%2` names no operand"), "{msg}");
}

/// A `:got:` operand names a GOT slot, which a COFF object has neither a
/// GOT nor a relocation for: windows-arm64 refuses it with a diagnostic, as
/// clang does, and linux-aarch64 takes it.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn a_got_operand_is_refused_for_coff() {
    use crate::{NativeOptions, Target};
    let src = "long cell;\nint main(void) {\n    long *p;\n    __asm__(\"adrp %x0, :got:cell\\n\\tldr %x0, [%x0, #:got_lo12:cell]\" : \"=r\"(p));\n    return p == &cell ? 0 : 1;\n}\n";
    for (target, refused) in [
        (Target::WindowsAarch64, true),
        (Target::LinuxAarch64, false),
    ] {
        let program =
            crate::Compiler::with_options(super::with_prelude(src), target, Default::default())
                .compile()
                .expect("compile");
        let emitted = crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            target,
            NativeOptions::default(),
        );
        match (emitted, refused) {
            (Err(e), true) => assert!(alloc::format!("{e}").contains("COFF"), "{target:?}: {e}"),
            (Ok(_), false) => {}
            (r, _) => panic!("{target:?}: {:?}", r.map(|_| ())),
        }
    }
}

/// A multibyte character continues a symbol name, as GNU as reads it: `1+`
/// and such a name is an addend on an undefined symbol, while a term that
/// starts with a digit is no name and is diagnosed with its text whole.
#[cfg(feature = "assembler")]
#[test]
fn a_multibyte_character_in_an_expression_continues_a_symbol_name() {
    use crate::{Compiler, Target};
    let src = |term: &str| {
        alloc::format!("__asm__(\".data\\n.quad 1+{term}\\n\");\nint main(void) {{ return 0; }}\n")
    };
    let name = "\u{e9}\u{20ac}\u{20ac}\u{20ac}\u{20ac}";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        Compiler::with_target(src(name), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let err = Compiler::with_target(src(&alloc::format!("2{name}")), target)
            .compile()
            .expect_err("a term starting with a digit is no name");
        let msg = alloc::format!("{err}");
        assert!(
            msg.contains(&alloc::format!("`2{name}`")),
            "{target:?}: {msg}"
        );
    }
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
#[test]
fn backend_asm_diagnostics_carry_the_error_prefix() {
    use crate::{NativeOptions, Target};
    // A diagnostic that does not identify itself as an error leaves a
    // log consumer to attribute it to whatever severity came before.
    // Every backend-recorded inline-asm failure goes out through one
    // site per target, so check both.
    for (target, arch) in [
        (Target::LinuxX64, "x86_64"),
        (Target::LinuxAarch64, "aarch64"),
    ] {
        if !super::native_target_enabled(target) {
            continue;
        }
        let program =
            super::compile_str("int main(void){ __asm__ volatile(\"frobnicate\"); return 0; }");
        let err = crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            target,
            NativeOptions::default(),
        )
        .expect_err("`frobnicate` is not an instruction");
        let msg = alloc::format!("{err}");
        assert!(msg.starts_with("error: "), "{arch}: {msg}");
        assert!(msg.contains("frobnicate"), "{arch}: {msg}");
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn adjacent_constraint_literals_concatenate() {
    // C99 5.1.1.2 phase 6. A constraint may be split across adjacent
    // string literals, as macro-built constraints commonly are.
    let src = "int main(void) { long s = 1, b = 2; unsigned char cf; \
               __asm__(\"addq %3, %0\" : \"=\" \"r\"(s), \"=@cc\" \"c\"(cf) \
               : \"0\"(s), \"r\"(b) : \"cc\"); return s == 3 ? 0 : 1; }";
    let prog = crate::Compiler::with_options(
        src.to_string(),
        crate::Target::LinuxX64,
        crate::CompileOptions::default(),
    )
    .compile();
    assert!(
        prog.is_ok(),
        "split constraint literals should concatenate: {:?}",
        prog.err()
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn split_constraint_reaching_an_unknown_letter_is_still_rejected() {
    // Concatenation must not swallow a bad constraint: the pieces are
    // joined and then classified as a whole.
    let src = "int main(void) { int s; __asm__(\"nop\" : \"=\" \"?\"(s)); return s; }";
    let err = crate::Compiler::with_options(
        src.to_string(),
        crate::Target::LinuxX64,
        crate::CompileOptions::default(),
    )
    .compile()
    .err()
    .map(|e| e.to_string())
    .unwrap_or_default();
    assert!(
        err.contains("unsupported constraint `=?`"),
        "expected the joined constraint in the diagnostic, got {err:?}"
    );
}

#[test]
fn flag_output_macro_is_advertised_only_where_implemented() {
    // The macro must not claim a feature the target cannot lower:
    // `=@cc` is x86_64-only, and it is a GNU extension.
    let probe = "#if defined(__GCC_ASM_FLAG_OUTPUTS__)\nyes\n#else\nno\n#endif\n";
    let check = |target: crate::Target, gnu: bool| -> bool {
        let mut pp = crate::c5::preprocessor::Preprocessor::new("", target, "0");
        if gnu {
            pp.enable_gnu(false, true);
        }
        pp.process(probe).unwrap_or_default().contains("yes")
    };
    assert!(check(crate::Target::LinuxX64, true));
    assert!(!check(crate::Target::LinuxAarch64, true));
    assert!(!check(crate::Target::LinuxX64, false));
}

#[test]
fn address_constraint_takes_a_register() {
    // `p` takes its operand as an address held in a general register, on
    // either target; unlike `m` it forces no addressing mode.
    for is_x86 in [true, false] {
        assert_eq!(
            crate::badc_codegen::asm::parse_asm_constraint("p", false, 0, is_x86).map(|(k, _)| k),
            Some(AsmConstraint::Reg),
            "is_x86={is_x86}"
        );
    }
    // The aarch64 `U`-prefixed memory classes spell their own multi-letter
    // names and keep reaching the memory path.
    assert_eq!(
        crate::badc_codegen::asm::parse_asm_constraint("Ump", false, 0, false).map(|(k, _)| k),
        Some(AsmConstraint::Mem),
    );
}

#[test]
fn aarch64_q_memory_constraint_covers_the_offsettable_forms() {
    // The MMIO write accessors use `"Qo"`: the base-register (`Q`) class
    // broadened by the offsettable (`o`) one. badc renders every form as
    // `[xN]`, so `Q`, `Qo` and `Qm`, with any output/read-write prefix, all
    // classify as the base-register memory operand.
    for c in ["Q", "Qo", "Qm", "=Q", "+Qo"] {
        assert_eq!(
            crate::badc_codegen::asm::parse_asm_constraint(c, false, 0, false).map(|(k, _)| k),
            Some(AsmConstraint::MemBase),
            "`{c}` on aarch64"
        );
    }
    // The x86 `Q` is the legacy high-byte register class, not memory; the
    // `Qo` spelling has no x86 meaning and stays unrecognized.
    assert_eq!(
        crate::badc_codegen::asm::parse_asm_constraint("Qo", false, 0, true).map(|(k, _)| k),
        None,
    );
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_qo_operand_stores_through_a_base_register() {
    use crate::{NativeOptions, Target};
    // `%1` is the `"Qo"` memory operand; the store must address it as
    // `[xN]` with a zero offset -- `strb Wt, [Xn]` (0x39000000, imm12 = 0),
    // byte-identical to clang for `*ptr`.
    let src = "typedef unsigned char u8; \
        void wb(u8 v, volatile void *a){ volatile u8 *p = a; \
        __asm__ volatile(\"strb %w0, %1\" : : \"rZ\"(v), \"Qo\"(*p)); } \
        int main(void){ return 0; }";
    let program = crate::Compiler::with_options(
        src.to_string(),
        Target::LinuxAarch64,
        crate::CompileOptions::default(),
    )
    .compile()
    .expect("compile");
    let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::LinuxAarch64,
        NativeOptions::default(),
    )
    .expect("emit");
    let found = bytes.windows(4).any(|w| {
        let word = u32::from_le_bytes([w[0], w[1], w[2], w[3]]);
        word & 0xFFC0_0000 == 0x3900_0000 && (word >> 10) & 0xFFF == 0
    });
    assert!(found, "expected `strb Wt, [Xn]` with a zero offset");
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_seg_qualified_memory_operand_rides_a_segment_prefix() {
    use crate::{NativeOptions, Target};
    // A `__seg_gs` / `__seg_fs`-qualified `"+m"` operand emits a segment
    // override on the accessing instruction (GNU C named address spaces): the
    // `incq %[v]` reaches `%gs:`/`%fs:`-relative memory. gcc encodes the read
    // path `65 48 ff ..` (gs) / `64 48 ff ..` (fs); the prefix is the only
    // delta from the unqualified operand. An `incq` through memory is
    // `REX.W ff /0`, so scan for the override byte followed by a REX and the
    // `ff` opcode -- register-choice independent.
    let emit = |seg: &str| -> alloc::vec::Vec<u8> {
        let src = alloc::format!(
            "extern unsigned long pv; \
             void bump(void){{ __asm__ volatile(\"incq %[v]\" \
             : [v] \"+m\" (*(unsigned long {seg} *)(__UINTPTR_TYPE__)&pv)); }} \
             int main(void){{ return 0; }}"
        );
        let program =
            crate::Compiler::with_options(src, Target::LinuxX64, crate::CompileOptions::default())
                .compile()
                .expect("compile");
        crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            Target::LinuxX64,
            NativeOptions::default(),
        )
        .expect("emit")
    };
    let inc_prefixed = |bytes: &[u8], pfx: u8| -> bool {
        bytes
            .windows(3)
            .any(|w| w[0] == pfx && (0x48..=0x4f).contains(&w[1]) && w[2] == 0xff)
    };
    let gs = emit("__seg_gs");
    let fs = emit("__seg_fs");
    let plain = emit(""); // negative control: no qualifier, no override.
    assert!(
        inc_prefixed(&gs, 0x65),
        "`__seg_gs` operand must ride a %gs (0x65) prefix"
    );
    assert!(
        inc_prefixed(&fs, 0x64),
        "`__seg_fs` operand must ride a %fs (0x64) prefix"
    );
    assert!(
        !inc_prefixed(&plain, 0x65) && !inc_prefixed(&plain, 0x64),
        "an unqualified operand must carry no segment override"
    );
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_function_body_asm_takes_the_address_size_prefix() {
    use crate::{NativeOptions, Target};
    // A 32-bit base or index in a function-body template addresses 32 bits and
    // takes the `67` prefix, as it does in file-scope and `.s` asm.
    let src = "void f(void){ __asm__ volatile(\
               \"movl 2(%%eax), %%ebx\\n\\t\"\
               \"movl (%%eax,%%ecx,4), %%ebx\\n\\t\"\
               \"movl (,%%ecx,4), %%ebx\\n\\t\"\
               \"movl 2(%%r8d), %%ebx\\n\\t\"\
               \"movw 2(%%eax), %%bx\\n\\t\"\
               \"movq 2(%%eax), %%rbx\\n\\t\"\
               \"movl 2(%%rax), %%ebx\" \
               ::: \"memory\", \"rbx\", \"rcx\"); } \
               int main(void){ return 0; }";
    let image = crate::Compiler::with_options(
        alloc::string::String::from(src),
        Target::LinuxX64,
        crate::CompileOptions::default(),
    )
    .compile()
    .and_then(|p| {
        crate::badc_backend::object::emit_native_single_tu_for_test(
            &p,
            Target::LinuxX64,
            NativeOptions::default(),
        )
    })
    .expect("emit");
    let want: &[u8] = &[
        0x67, 0x8B, 0x58, 0x02, // movl 2(%eax), %ebx
        0x67, 0x8B, 0x1C, 0x88, // movl (%eax,%ecx,4), %ebx
        0x67, 0x8B, 0x1C, 0x8D, 0x00, 0x00, 0x00, 0x00, // movl (,%ecx,4), %ebx
        0x67, 0x41, 0x8B, 0x58, 0x02, // movl 2(%r8d), %ebx
        0x67, 0x66, 0x8B, 0x58, 0x02, // movw 2(%eax), %bx
        0x67, 0x48, 0x8B, 0x58, 0x02, // movq 2(%eax), %rbx
        0x8B, 0x58, 0x02, // movl 2(%rax), %ebx -- mode default, no prefix
    ];
    assert!(
        image.windows(want.len()).any(|w| w == want),
        "function-body asm must encode a 32-bit base with the `67` prefix"
    );
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_c_operand_memory_reference_is_never_an_immediate() {
    use crate::{NativeOptions, Target};
    // A bare `%c` / `%P` operand is a memory reference in AT&T syntax. Taking
    // it for an immediate turns the percpu load `movq %%gs:%c1, %0` into
    // `movq $imm, %reg` under a stray segment prefix -- the same value the
    // template asked to dereference, silently. Whatever the emitter does with
    // these shapes, it must never encode the immediate form: `c7 /0` (mov
    // imm32 to r/m) and `b8+r` (mov imm to reg) are the two spellings.
    let emit = |body: &str| -> Option<alloc::vec::Vec<u8>> {
        let src = alloc::format!(
            "long g; long f(void){{ long v; {body} return v; }} int main(void){{ return 0; }}"
        );
        let program =
            crate::Compiler::with_options(src, Target::LinuxX64, crate::CompileOptions::default())
                .compile()
                .expect("compile");
        crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            Target::LinuxX64,
            NativeOptions::default(),
        )
        .ok()
    };
    // The displacements are distinctive so the scan cannot collide with an
    // unrelated constant load elsewhere in the image.
    let cases = [
        (
            "__asm__ volatile(\"movq %%gs:%c1, %0\" : \"=r\"(v) : \"i\"(0x1234));",
            0x1234u32,
        ),
        (
            "__asm__ volatile(\"movq %%fs:%c1, %0\" : \"=r\"(v) : \"i\"(0x5678));",
            0x5678,
        ),
        (
            "__asm__ volatile(\"movq %c1, %0\" : \"=r\"(v) : \"i\"(0x2468));",
            0x2468,
        ),
    ];
    for (body, disp) in cases {
        let Some(bytes) = emit(body) else { continue };
        // `REX.W c7 /0 imm32` (mov imm32 to r/m) carrying the displacement as
        // its immediate: the shape the miscompile produced.
        let imm_move = bytes.windows(8).any(|w| {
            (0x48..=0x4f).contains(&w[0])
                && w[1] == 0xC7
                && w[2] & 0xF8 == 0xC0
                && u32::from_le_bytes([w[3], w[4], w[5], w[6]]) == disp
        });
        assert!(!imm_move, "`{body}` must not encode as an immediate move");
    }
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_c_operand_memory_reference_encodings_match_the_assembler() {
    use crate::{NativeOptions, Target};
    // The absolute no-base form: mod=00 rm=100 with SIB 0x25 (base=101,
    // index=100) and a disp32, under the instruction's segment override.
    // Byte sequences taken from `clang -target x86_64-linux-gnu -c`.
    let emit = |body: &str| -> alloc::vec::Vec<u8> {
        let src = alloc::format!(
            "long f(void){{ long v = 0; unsigned w = 0; {body} return v + w; }} \
             int main(void){{ return 0; }}"
        );
        let program =
            crate::Compiler::with_options(src, Target::LinuxX64, crate::CompileOptions::default())
                .compile()
                .expect("compile");
        crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            Target::LinuxX64,
            NativeOptions::default(),
        )
        .expect("emit")
    };
    let cases: &[(&str, &[u8])] = &[
        // movq %gs:0x10, %rax
        (
            "__asm__ volatile(\"movq %%gs:%c1, %0\" : \"=r\"(v) : \"i\"(16));",
            &[0x65, 0x48, 0x8B, 0x04, 0x25, 0x10, 0x00, 0x00, 0x00],
        ),
        // movq %fs:0x28, %rax
        (
            "__asm__ volatile(\"movq %%fs:%c1, %0\" : \"=r\"(v) : \"i\"(40));",
            &[0x64, 0x48, 0x8B, 0x04, 0x25, 0x28, 0x00, 0x00, 0x00],
        ),
        // movq 0x10, %rax -- no override, still a memory reference
        (
            "__asm__ volatile(\"movq %c1, %0\" : \"=r\"(v) : \"i\"(16));",
            &[0x48, 0x8B, 0x04, 0x25, 0x10, 0x00, 0x00, 0x00],
        ),
        // movq %r10, %gs:0x18 -- the constant loads into the operand scratch
        (
            "__asm__ volatile(\"movq %0, %%gs:%c1\" : : \"r\"(v), \"i\"(24) : \"memory\");",
            &[0x65, 0x4C, 0x89, 0x14, 0x25, 0x18, 0x00, 0x00, 0x00],
        ),
        // movl %gs:0x10, %eax -- the access width follows the suffix
        (
            "__asm__ volatile(\"movl %%gs:%c1, %0\" : \"=r\"(w) : \"i\"(16));",
            &[0x65, 0x8B, 0x04, 0x25, 0x10, 0x00, 0x00, 0x00],
        ),
        // incq %gs:0x30 -- read-modify-write through the override
        (
            "__asm__ volatile(\"incq %%gs:%c0\" : : \"i\"(48) : \"memory\", \"cc\");",
            &[0x65, 0x48, 0xFF, 0x04, 0x25, 0x30, 0x00, 0x00, 0x00],
        ),
    ];
    for (body, want) in cases {
        let bytes = emit(body);
        assert!(
            bytes.windows(want.len()).any(|w| w == *want),
            "`{body}` did not encode as {want:02x?}"
        );
    }
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_unencodable_c_memory_operand_is_diagnosed() {
    use crate::{NativeOptions, Target};
    // A displacement that is neither a compile-time constant nor a link-time
    // address, and one that does not fit the disp32 field, have no encoding.
    // Both must be reported rather than truncated or approximated.
    let cases = [
        (
            "long f(long x){ long v; __asm__ volatile(\"movq %%gs:%c1, %0\" \
             : \"=r\"(v) : \"r\"(x)); return v; } int main(void){ return 0; }",
            "not a constant or address",
        ),
        (
            "long f(void){ long v; __asm__ volatile(\"movq %%gs:%c1, %0\" \
             : \"=r\"(v) : \"i\"(0x100000000L)); return v; } int main(void){ return 0; }",
            "displacement out of range",
        ),
    ];
    for (src, want) in cases {
        let program = super::compile_str(src);
        let err = crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            Target::LinuxX64,
            NativeOptions::default(),
        )
        .expect_err("the operand has no encoding");
        let msg = alloc::format!("{err}");
        assert!(msg.contains(want), "expected `{want}`, got {msg}");
    }
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_p_names_a_memory_operand_reference_and_c_is_refused() {
    use crate::{NativeOptions, Target};
    // `%P` on an `m` operand prints its reference in the function body and
    // in a pushed section, where a replacement sequence may put
    // `prefetchw %P1`; `%c` there is refused. A relocatable object keeps
    // the pushed section's bytes.
    let emit = |body: &str| {
        let src = alloc::format!(
            "void f(const char *x, unsigned *s, unsigned v) {{ {body} }} \
             int main(void) {{ return 0; }}"
        );
        let opts = NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            ..NativeOptions::default()
        };
        crate::badc_backend::object::emit_native_single_tu_for_test(
            &super::compile_str(&src),
            Target::LinuxX64,
            opts,
        )
    };
    for insns in [
        "prefetchw %P0\\n\\tclflush %P0\\n\\txchgl %1, %P2",
        ".pushsection .altinstr_replacement, \\\"ax\\\"\\n\\tprefetchw %P0\\n\\t\\
         clflush %P0\\n\\txchgl %1, %P2\\n.popsection",
    ] {
        let body = alloc::format!(
            "__asm__ volatile(\"{insns}\" : \"+m\"(*(volatile char *)x), \"+r\"(v), \"+m\"(*s));"
        );
        let bytes = emit(&body).unwrap_or_else(|e| panic!("`{insns}`: {e}"));
        // prefetchw (%reg): 0F 0D /1, mod 00.
        let prefetchw = bytes
            .windows(3)
            .any(|w| w[..2] == [0x0F, 0x0D] && w[2] & 0xF8 == 0x08);
        assert!(prefetchw, "`{insns}`: no prefetchw through a register");
    }
    let err = emit("__asm__ volatile(\"prefetchw %c0\" : : \"m\"(*x));")
        .expect_err("`%c` on a memory operand");
    let msg = alloc::format!("{err}");
    assert!(msg.contains("names a memory operand"), "{msg}");
}

#[test]
fn x86_range_immediate_constraints_are_immediates() {
    // The x86 range-restricted immediate letters classify as immediates,
    // like `i` / `n`; the value restriction is applied at the operand,
    // where the constant is known.
    for c in ["I", "J", "K", "L", "M", "N", "O"] {
        assert_eq!(
            inp(c).map(|(k, _)| k),
            Some(AsmConstraint::Imm),
            "`{c}` should classify as an immediate"
        );
    }
    // x86 leaves `P` undefined within the machine-dependent `I`..`P`
    // band, so it stays unrecognized.
    assert_eq!(inp("P").map(|(k, _)| k), None);
    // A register alternative alongside the letter lifts the value
    // restriction: a constant outside the range is loaded into the
    // register, one inside prints as the immediate.
    for (c, imm) in [
        ("Ir", 'I'),
        ("rI", 'I'),
        ("Jr", 'J'),
        ("Kr", 'K'),
        ("Nr", 'N'),
    ] {
        assert_eq!(
            inp(c).map(|(k, _)| k),
            Some(AsmConstraint::RegOrImm { reg: None, imm }),
            "`{c}` should keep both alternatives"
        );
    }
    // aarch64 gives `I`..`N` its own immediate meanings (different ranges,
    // checked in the aarch64 tests below); it does not take the x86 ones. `O`
    // is not modeled on aarch64, so it stays unrecognized there.
    for c in ["I", "J", "K", "L", "M", "N"] {
        assert_eq!(
            crate::badc_codegen::asm::parse_asm_constraint(c, false, 0, false).map(|(k, _)| k),
            Some(AsmConstraint::Imm),
            "`{c}` should be an aarch64 immediate"
        );
    }
    assert_eq!(
        crate::badc_codegen::asm::parse_asm_constraint("O", false, 0, false).map(|(k, _)| k),
        None,
        "`O` is not modeled on aarch64"
    );
    // The x86 memory and fixed-register paths keep their classification.
    assert_eq!(inp("m").map(|(k, _)| k), Some(AsmConstraint::Mem));
    assert_eq!(inp("D").map(|(k, _)| k), Some(AsmConstraint::Fixed(7)));
}

#[test]
fn x86_immediate_constraint_ranges() {
    // The accepted-value sets for the x86 range-restricted immediate
    // letters, each checked at and just past its bounds. The values
    // match GCC's "Machine Constraints" (i386 family) and were confirmed
    // against gcc 16 and clang 22.
    let cases: &[(char, &[i64], &[i64])] = &[
        // 32-bit shift counts.
        ('I', &[0, 1, 31], &[-1, 32]),
        // 64-bit shift counts.
        ('J', &[0, 1, 63], &[-1, 64]),
        // A signed 8-bit value.
        ('K', &[-128, -1, 0, 127], &[-129, 128]),
        // The zero-extending and-masks.
        ('L', &[0xFF, 0xFFFF, 0xFFFF_FFFF], &[0, 1, 0xFE, 0xFFFE]),
        // `lea` scale-factor shift counts.
        ('M', &[0, 1, 3], &[-1, 4]),
        // An unsigned 8-bit value.
        ('N', &[0, 1, 255], &[-1, 256]),
        // 128-bit shift counts.
        ('O', &[0, 1, 127], &[-1, 128]),
    ];
    for &(letter, accept, reject) in cases {
        for &v in accept {
            assert!(
                crate::badc_codegen::asm::x86_imm_constraint_accepts(letter, v),
                "`{letter}` should accept {v}"
            );
        }
        for &v in reject {
            assert!(
                !crate::badc_codegen::asm::x86_imm_constraint_accepts(letter, v),
                "`{letter}` should reject {v}"
            );
        }
    }
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_immediate_constraint_operand_encodes_as_an_immediate() {
    use crate::{NativeOptions, Target};
    // A bit-set whose bit number arrives through the range-restricted
    // `I`: the operand must reach the instruction as an immediate byte,
    // not a register. The expected encoding is `lock; btsl $8, (reg)` --
    // `f0 0f ba /5 08` -- which clang emits for the same source; only the
    // ModRM base register is allocation-dependent, so the check spans the
    // lock prefix, opcode and immediate around it.
    let src = "unsigned f(int *p) { char c; \
         __asm__ volatile(\"lock; btsl %[val], %[var]\\n\\tsetc %[cc]\" \
         : [var] \"+m\"(*p), [cc] \"=qm\"(c) : [val] \"I\"(8) : \"memory\"); \
         return (unsigned)c; } int main(void) { return 0; }";
    let program = crate::Compiler::with_options(
        src.to_string(),
        Target::LinuxX64,
        crate::CompileOptions::default(),
    )
    .compile()
    .expect("compile");
    let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::LinuxX64,
        NativeOptions::default(),
    )
    .expect("emit");
    let found = bytes.windows(5).any(|w| {
        w[0] == 0xF0 && w[1] == 0x0F && w[2] == 0xBA && (w[3] >> 3) & 7 == 5 && w[4] == 0x08
    });
    assert!(found, "expected `lock btsl $8` with an immediate operand");
}

#[cfg(feature = "inline-asm")]
#[test]
fn x86_immediate_constraint_out_of_range_is_diagnosed() {
    // An out-of-range literal has no register alternative to fall back
    // on, so it cannot be satisfied.
    let err = |body: &str| -> alloc::string::String {
        let src =
            alloc::format!("void f(int n){{ (void)n; {body} }} int main(void){{ return 0; }}");
        crate::Compiler::with_options(
            src,
            crate::Target::LinuxX64,
            crate::CompileOptions::default(),
        )
        .compile()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default()
    };
    let e = err("__asm__ volatile(\"# %0\" :: \"I\"(32));");
    assert!(
        e.contains("value 32 out of range for constraint `I`"),
        "{e}"
    );
    let e = err("__asm__ volatile(\"# %0\" :: \"N\"(256));");
    assert!(
        e.contains("value 256 out of range for constraint `N`"),
        "{e}"
    );
    // A non-constant operand cannot satisfy an immediate-only constraint.
    let e = err("__asm__ volatile(\"# %0\" :: \"I\"(n));");
    assert!(e.contains("requires an integer constant"), "{e}");
    // A register alternative lifts the restriction.
    assert_eq!(err("__asm__ volatile(\"# %0\" :: \"Ir\"(n));"), "");
    // x86 leaves `P` undefined in the machine-dependent band.
    let e = err("__asm__ volatile(\"# %0\" :: \"P\"(0));");
    assert!(e.contains("unsupported constraint `P`"), "{e}");
}

/// Emit `src` for x86_64 and return the image bytes.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
fn x64_image(src: &str, optimize: bool) -> alloc::vec::Vec<u8> {
    use crate::{NativeOptions, Target};
    let program = crate::Compiler::with_options(
        src.to_string(),
        Target::LinuxX64,
        crate::CompileOptions::default().with_optimize(optimize),
    )
    .compile()
    .expect("compile");
    crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::LinuxX64,
        NativeOptions {
            optimize,
            ..NativeOptions::default()
        },
    )
    .expect("emit")
}

/// True when `bytes` holds `want`, comparing the ModRM byte at `modrm`'s
/// position under its mask only: an operand's register is
/// allocation-dependent, so the r/m field (mask `0xF8`), the reg field
/// (`0xC7`) or both (`0xC0`) are left free.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
fn has_encoding(bytes: &[u8], want: &[u8], modrm: Option<(usize, u8)>) -> bool {
    bytes.windows(want.len()).any(|w| {
        w.iter()
            .zip(want)
            .enumerate()
            .all(|(i, (&b, &x))| match modrm {
                Some((at, mask)) if at == i => b & mask == x,
                _ => b == x,
            })
    })
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_size_suffix_modifier_prints_the_operand_width() {
    // `%zN` prints the AT&T size suffix of operand N into the mnemonic:
    // `b` / `w` / `l` / `q` for a 1 / 2 / 4 / 8-byte operand, a memory
    // operand taking the width of the object it names. Byte sequences
    // from `llvm-mc -show-encoding`; the register / base field is
    // allocation-dependent.
    let emit = |ty: &str, body: &str| -> alloc::vec::Vec<u8> {
        let src = alloc::format!(
            "{ty} f({ty} v, {ty} *p) {{ {body} return v + *p; }} int main(void) {{ return 0; }}"
        );
        x64_image(&src, false)
    };
    let reg = "__asm__(\"shr%z0 $3, %0\" : \"+r\"(v));";
    let mem = "__asm__(\"shr%z0 $3, %0\" : \"+m\"(*p));";
    let cases: &[(&str, &str, &[u8], usize)] = &[
        ("unsigned char", reg, &[0xC0, 0xE8, 0x03], 1),
        ("unsigned short", reg, &[0x66, 0xC1, 0xE8, 0x03], 2),
        ("unsigned", reg, &[0xC1, 0xE8, 0x03], 1),
        ("unsigned long", reg, &[0x48, 0xC1, 0xE8, 0x03], 2),
        ("unsigned char", mem, &[0xC0, 0x28, 0x03], 1),
        ("unsigned short", mem, &[0x66, 0xC1, 0x28, 0x03], 2),
        ("unsigned", mem, &[0xC1, 0x28, 0x03], 1),
        ("unsigned long", mem, &[0x48, 0xC1, 0x28, 0x03], 2),
    ];
    for &(ty, body, want, modrm_at) in cases {
        let bytes = emit(ty, body);
        assert!(
            has_encoding(&bytes, want, Some((modrm_at, 0xF8))),
            "`{ty}`: `{body}` did not encode as {want:02x?}"
        );
    }
    // A carry chain: a byte object in memory, a pointer in rdx, and a
    // 64-bit register operand -- `shrb (%r)`, `inc %rdx`, `rcrq %r`.
    let src = "unsigned long f(unsigned char *acks, unsigned long extracted) { \
         __asm__(\" shr%z1 %1\\n inc %0\\n rcr%z2 %2\\n\" \
         : \"+d\"(acks), \"+m\"(*(acks)), \"+rm\"(extracted)); \
         return extracted; } int main(void) { return 0; }";
    let bytes = x64_image(src, false);
    assert!(
        has_encoding(&bytes, &[0xD0, 0x28], Some((1, 0xF8))),
        "shrb (%r)"
    );
    assert!(has_encoding(&bytes, &[0x48, 0xFF, 0xC2], None), "inc %rdx");
    assert!(
        has_encoding(&bytes, &[0x48, 0xD1, 0xD8], Some((2, 0xF8))),
        "rcrq %r"
    );
    // A reference past the operand list is diagnosed.
    let src = "int f(int v) { __asm__(\"shr%z3 $1, %0\" : \"+r\"(v)); return v; } \
         int main(void) { return 0; }";
    let program = crate::Compiler::with_options(
        src.to_string(),
        crate::Target::LinuxX64,
        crate::CompileOptions::default(),
    )
    .compile()
    .expect("compile");
    let err = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        crate::Target::LinuxX64,
        crate::NativeOptions::default(),
    )
    .expect_err("`%z3` names no operand");
    let msg = alloc::format!("{err}");
    assert!(msg.contains("`%z3` names no operand"), "{msg}");
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_constant_operand_prints_into_the_mnemonic() {
    // `cmpxchg%c5b` with operand 5 the constant 16 is `cmpxchg16b`, the
    // double-width compare-exchange: `lock cmpxchg16b (%r)` is
    // `f0 48 0f c7 /1`.
    let src = "int cas2(unsigned long *p, unsigned long o1, unsigned long o2, \
         unsigned long n1, unsigned long n2) { _Bool ret; \
         __asm__ volatile(\"lock cmpxchg%c5b %1\" \
         : \"=@cce\"(ret), \"+m\"(p[0]), \"+m\"(p[1]), \"+a\"(o1), \"+d\"(o2) \
         : \"i\"(2 * sizeof(long)), \"b\"(n1), \"c\"(n2)); return ret; } \
         int main(void) { return 0; }";
    let bytes = x64_image(src, false);
    // REX.W, and REX.B where the address register is r8-r15.
    assert!(
        [0x48, 0x49].iter().any(|&rex| has_encoding(
            &bytes,
            &[0xF0, rex, 0x0F, 0xC7, 0x08],
            Some((4, 0xF8))
        )),
        "lock cmpxchg16b (%r)"
    );
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_high_byte_modifier_names_the_legacy_high_register() {
    // `%hN` names the high byte of operand N's register: `movb %dh, %al`
    // is `88 f0`. Only rax / rcx / rdx / rbx have one; an operand held
    // elsewhere is diagnosed rather than misnamed.
    let src = "unsigned f(unsigned v) { unsigned r; \
         __asm__(\"movb %h1, %b0\" : \"=a\"(r) : \"d\"(v)); return r; } \
         int main(void) { return 0; }";
    let bytes = x64_image(src, false);
    assert!(has_encoding(&bytes, &[0x88, 0xF0], None), "movb %dh, %al");
    let src = "unsigned f(unsigned v) { unsigned r; \
         __asm__(\"movb %h1, %b0\" : \"=a\"(r) : \"S\"(v)); return r; } \
         int main(void) { return 0; }";
    let program = crate::Compiler::with_options(
        src.to_string(),
        crate::Target::LinuxX64,
        crate::CompileOptions::default(),
    )
    .compile()
    .expect("compile");
    let err = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        crate::Target::LinuxX64,
        crate::NativeOptions::default(),
    )
    .expect_err("rsi has no high byte");
    let msg = alloc::format!("{err}");
    assert!(
        msg.contains("`%h1` needs its operand in rax, rcx, rdx or rbx"),
        "{msg}"
    );
}

/// Statements whose operands bind directly but lack a register more often
/// than the two scratch registers a site reserves ahead of the allocation
/// cover -- constants and a static address while the argument registers
/// hold live parameters, inputs reaching the statement from spill slots --
/// emit under both x86-64 conventions at `-O0` and `-O`: where the coloring
/// leaves too few scratch registers free, the allocator reserves each such
/// statement's whole need. Under System V the store's third scratch is
/// r9, which the sixth parameter leaves.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_bound_operands_past_the_reserved_scratch_emit() {
    use crate::{NativeOptions, Target};
    let src = include_str!("../../../tests/fixtures/c/inline_asm_x64_bound_scratch_pressure.c");
    for target in [Target::LinuxX64, Target::WindowsX64] {
        for &optimize in super::optimization_levels() {
            let program = crate::Compiler::with_options(
                src.to_string(),
                target,
                crate::CompileOptions::default().with_optimize(optimize),
            )
            .compile()
            .expect("compile");
            let options = NativeOptions {
                optimize,
                ..NativeOptions::default()
            };
            crate::badc_backend::object::emit_native_single_tu_for_test(&program, target, options)
                .unwrap_or_else(|e| panic!("{target:?}, optimize {optimize}: {e}"));
        }
    }
    #[cfg(feature = "optimizer")]
    {
        // movq %r10, (%r11,%r9,8)
        let store = [0x4F, 0x89, 0x14, 0xCB];
        assert!(has_encoding(&x64_image(src, true), &store, None));
    }
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_register_or_immediate_operand_takes_a_constant_as_the_immediate() {
    // A constant under a constraint with an immediate arm prints as the
    // immediate; a value the arm does not admit -- a non-constant, or a
    // constant outside a range letter -- takes the register. `rm` has
    // no immediate arm and keeps the register for a constant. Byte
    // sequences from `llvm-mc -show-encoding`.
    let emit = |body: &str| -> alloc::vec::Vec<u8> {
        let src =
            alloc::format!("long f(long v) {{ {body} return v; }} int main(void) {{ return 0; }}");
        x64_image(&src, false)
    };
    type Case<'a> = (&'a str, &'a [u8], Option<(usize, u8)>);
    let cases: &[Case] = &[
        // movl $0x80000040, %r8d
        (
            "__asm__ volatile(\"movl %0, %%r8d\" : : \"g\"(0x80000040UL) : \"r8\");",
            &[0x41, 0xB8, 0x40, 0x00, 0x00, 0x80],
            None,
        ),
        // movl $-7, %r8d
        (
            "__asm__ volatile(\"movl %0, %%r8d\" : : \"g\"(-7) : \"r8\");",
            &[0x41, 0xB8, 0xF9, 0xFF, 0xFF, 0xFF],
            None,
        ),
        // movq $11, %r8
        (
            "__asm__ volatile(\"movq %0, %%r8\" : : \"ci\"(11L) : \"r8\");",
            &[0x49, 0xC7, 0xC0, 0x0B, 0x00, 0x00, 0x00],
            None,
        ),
        // movq %rcx, %r8: `ci` with a non-constant keeps rcx
        (
            "__asm__ volatile(\"movq %0, %%r8\" : : \"ci\"(v) : \"r8\");",
            &[0x49, 0x89, 0xC8],
            None,
        ),
        // movq %r, %r8: `ri` with a non-constant; movq %r10, %r8: `rm` with a
        // constant, loaded into the operand scratch
        (
            "__asm__ volatile(\"movq %0, %%r8\" : : \"ri\"(v) : \"r8\");",
            &[0x49, 0x89, 0xC0],
            Some((2, 0xC7)),
        ),
        (
            "__asm__ volatile(\"movq %0, %%r8\" : : \"rm\"(9L) : \"r8\");",
            &[0x4D, 0x89, 0xD0],
            None,
        ),
        // addq $3, %r: 3 is within `I`
        (
            "__asm__(\"add %1, %0\" : \"+r\"(v) : \"rI\"(3));",
            &[0x48, 0x83, 0xC0, 0x03],
            Some((2, 0xF8)),
        ),
        // addq %r, %r: 40 is outside `I`, so it is loaded
        (
            "__asm__(\"add %1, %0\" : \"+r\"(v) : \"rI\"(40L));",
            &[0x48, 0x01, 0xC0],
            Some((2, 0xC0)),
        ),
    ];
    for &(body, want, modrm) in cases {
        let bytes = emit(body);
        assert!(
            has_encoding(&bytes, want, modrm),
            "`{body}` did not encode as {want:02x?}"
        );
    }
    // The `rm` constant must not have become an immediate move.
    let bytes = emit("__asm__ volatile(\"movq %0, %%r8\" : : \"rm\"(9L) : \"r8\");");
    assert!(
        !has_encoding(&bytes, &[0x49, 0xC7, 0xC0, 0x09, 0x00, 0x00, 0x00], None),
        "`rm` has no immediate arm"
    );
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(
    feature = "native-emit",
    feature = "inline-asm",
    feature = "optimizer",
    badc_x86_64
))]
#[test]
fn x86_register_or_immediate_operand_folds_an_inlined_constant() {
    // The constant reaches the operand through an inlined parameter, so
    // it is known only after the optimization passes: `-O` on a hypercall
    // wrapper prints `movl $0x80000040, %r8d`.
    let src = "static inline long hcall(unsigned long id) { long r; \
         __asm__ volatile(\"movl %1, %%r8d\\n\\tvmcall\" : \"=a\"(r) : \"g\"(id) \
         : \"r8\", \"memory\"); return r; } \
         long f(void) { return hcall(0x80000040UL); } int main(void) { return 0; }";
    let bytes = x64_image(src, true);
    assert!(
        has_encoding(
            &bytes,
            &[0x41, 0xB8, 0x40, 0x00, 0x00, 0x80, 0x0F, 0x01, 0xC1],
            None
        ),
        "movl $0x80000040, %r8d; vmcall"
    );
}

#[test]
fn aarch64_immediate_constraints_classify_and_combine() {
    let a64 = |c: &str| {
        crate::badc_codegen::asm::parse_asm_constraint(c, false, 0, false).map(|(k, _)| k)
    };
    // Bare I..N are pure immediates; the value restriction is applied at the
    // operand, where the constant is known.
    for c in ["I", "J", "K", "L", "M", "N"] {
        assert_eq!(a64(c), Some(AsmConstraint::Imm), "`{c}` on aarch64");
    }
    // A register alternative alongside the letter lifts the value
    // restriction: a constant outside the range is loaded into the
    // register, one inside prints as the immediate.
    for (c, imm) in [("rI", 'I'), ("Ir", 'I'), ("rL", 'L'), ("Nr", 'N')] {
        assert_eq!(
            a64(c),
            Some(AsmConstraint::RegOrImm { reg: None, imm }),
            "`{c}` on aarch64"
        );
    }
    // A multi-letter `U` / `D` / `v` class embeds these letters without being
    // an immediate and must not be misread as one.
    for c in ["UsM", "vsN", "DL"] {
        assert_ne!(
            a64(c),
            Some(AsmConstraint::Imm),
            "`{c}` must not be read as an immediate"
        );
    }
}

#[test]
fn aarch64_immediate_constraint_ranges() {
    // Accept / reject sets confirmed against gcc 16 and clang 22 on aarch64.
    let cases: &[(char, &[i64], &[i64])] = &[
        // 12-bit unsigned, optionally shifted left by 12 (add/sub operand).
        (
            'I',
            &[0, 1, 0xFFF, 0x1000, 0xFFF000, 0x401],
            &[0x1001, 0xFFF001, 0x1000000, -1],
        ),
        // The negation of an `I` value (sub operand).
        (
            'J',
            &[0, -1, -0xFFF, -0x1000, -0xFFF000],
            &[-0x1001, 1, -0xFFF001],
        ),
        // 32-bit logical bitmask (and/orr/eor).
        (
            'K',
            &[1, 0xF, 0xFFFF, 0x8000_0001, 0x5555_5555, 0xFFFF_FFFE],
            &[0, 5, 0xFFFF_FFFF, -1],
        ),
        // 64-bit logical bitmask.
        (
            'L',
            &[1, 0xFFFF_FFFF, 0x5555_5555_5555_5555, 0xFFFF, i64::MIN + 1],
            &[0, -1],
        ),
        // 32-bit move immediate (movz / movn / bitmask).
        (
            'M',
            &[
                0,
                1,
                0xFFFF,
                0xFFFF_0000,
                0x1234,
                0xFFFF_FFFF,
                0xFFFF_FF00,
                0x1_0001,
            ],
            &[0x1234_5678],
        ),
        // 64-bit move immediate.
        (
            'N',
            &[0, 0xFFFF, 0x1_0000_0001, -0x1_0000],
            &[0x1234_5678_1234_5678],
        ),
    ];
    for &(letter, accept, reject) in cases {
        for &v in accept {
            assert!(
                crate::badc_codegen::asm::aarch64_imm_constraint_accepts(letter, v),
                "`{letter}` should accept {v:#x}"
            );
        }
        for &v in reject {
            assert!(
                !crate::badc_codegen::asm::aarch64_imm_constraint_accepts(letter, v),
                "`{letter}` should reject {v:#x}"
            );
        }
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn aarch64_immediate_constraint_out_of_range_is_diagnosed() {
    // An out-of-range literal has no register alternative to fall back on, so
    // it cannot be satisfied; the values match what gcc 16 and clang 22 reject.
    let err = |body: &str| -> alloc::string::String {
        let src =
            alloc::format!("void f(int n){{ (void)n; {body} }} int main(void){{ return 0; }}");
        crate::Compiler::with_options(
            src,
            crate::Target::LinuxAarch64,
            crate::CompileOptions::default(),
        )
        .compile()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default()
    };
    // 0x1001 is neither a 12-bit value nor a shifted one.
    let e = err("__asm__ volatile(\"add x0, x0, %0\" :: \"I\"(0x1001));");
    assert!(
        e.contains("value 4097 out of range for constraint `I`"),
        "{e}"
    );
    // The all-ones 32-bit mask is not a logical immediate.
    let e = err("__asm__ volatile(\"and w0, w0, %w0\" :: \"K\"(0xffffffff));");
    assert!(e.contains("out of range for constraint `K`"), "{e}");
    // A non-constant operand cannot satisfy an immediate-only constraint.
    let e = err("__asm__ volatile(\"add x0, x0, %0\" :: \"I\"(n));");
    assert!(e.contains("requires an integer constant"), "{e}");
    // A register alternative lifts the restriction.
    assert_eq!(
        err("__asm__ volatile(\"add x0, x0, %0\" :: \"Ir\"(n));"),
        ""
    );
    // `O` is not modeled on aarch64.
    let e = err("__asm__ volatile(\"# %0\" :: \"O\"(0));");
    assert!(e.contains("unsupported constraint `O`"), "{e}");
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_brk_immediate_operand_encodes_as_an_immediate() {
    use crate::{NativeOptions, Target};
    // A breakpoint site `asm("brk %0" :: "I"(imm))`: the `I` operand
    // reaches `brk` as an immediate, encoding `brk #0x401` (0xD4208020).
    let src = "void f(void){ __asm__ (\"brk %0\" :: \"I\"(0x401)); } \
        int main(void){ return 0; }";
    let program = crate::Compiler::with_options(
        src.to_string(),
        Target::LinuxAarch64,
        crate::CompileOptions::default(),
    )
    .compile()
    .expect("compile");
    let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::LinuxAarch64,
        NativeOptions::default(),
    )
    .expect("emit");
    let found = bytes
        .windows(4)
        .any(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) == 0xD420_8020);
    assert!(found, "expected `brk #0x401` (0xD4208020)");
}

/// The AArch64 `w` constraint class: a float broadcast's `dup` reads a
/// scalar `w` input in its `s` or `d` view; `x` and `y` operands take
/// v0-v15 and v0-v7; a bare `%N` of a `w` operand names `vN`, which no
/// scalar instruction takes; and a `w` operand is a scalar of up to 8 bytes
/// or an 8- or 16-byte vector.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_w_operands_take_gccs_widths_views_and_classes() {
    use crate::{NativeOptions, Target};
    let emit = |src: &str, t: Target| {
        let program = crate::Compiler::with_target(src.to_string(), t)
            .compile()
            .unwrap_or_else(|e| panic!("{t:?}: {e}"));
        crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            t,
            NativeOptions::default(),
        )
    };
    let words = |bytes: &[u8]| -> alloc::vec::Vec<u32> {
        let (w, _) = bytes.as_chunks::<4>();
        w.iter().map(|w| u32::from_le_bytes(*w)).collect()
    };
    let dup = "#include <arm_neon.h>\n\
               float32x4_t q(float x) { float32x4_t r;\n\
               __asm__(\"dup %0.4s, %1.s[0]\" : \"=w\"(r) : \"w\"(x)); return r; }\n\
               float32x2_t d(float x) { float32x2_t r;\n\
               __asm__(\"dup %0.2s, %1.s[0]\" : \"=w\"(r) : \"w\"(x)); return r; }\n\
               float64x2_t q2(double x) { float64x2_t r;\n\
               __asm__(\"dup %0.2d, %1.d[0]\" : \"=w\"(r) : \"w\"(x)); return r; }\n\
               int main(void) { return 0; }\n";
    let xy = "#include <arm_neon.h>\n\
              float f(float a, float b) { float r;\n\
              __asm__(\"fadd %s0, %s1, %s2\" : \"=x\"(r) : \"x\"(a), \"y\"(b)); return r; }\n\
              int main(void) { return 0; }\n";
    for t in [Target::LinuxAarch64, Target::WindowsAarch64] {
        let code = words(&emit(dup, t).expect("emit"));
        // dup Vd.4s / .2s, Vn.s[0] and dup Vd.2d, Vn.d[0], any registers.
        for (mask, bits) in [
            (0xffff_fc00u32, 0x4e04_0400u32),
            (0xffff_fc00, 0x0e04_0400),
            (0xffff_fc00, 0x4e08_0400),
        ] {
            assert!(code.iter().any(|w| w & mask == bits), "{t:?}: {bits:08x}");
        }
        let code = words(&emit(xy, t).expect("emit"));
        let fadd = code
            .iter()
            .find(|&&w| w & 0xffe0_fc00 == 0x1e20_2800)
            .expect("fadd s");
        let (d, n, m) = (fadd & 31, (fadd >> 5) & 31, (fadd >> 16) & 31);
        assert!(d < 16 && n < 16 && m < 8, "{t:?}: {fadd:08x}");
    }
    let natural = "double f(double a) { double r;\n\
                   __asm__(\"fneg %0, %1\" : \"=w\"(r) : \"w\"(a)); return r; }\n\
                   int main(void) { return 0; }\n";
    let err = emit(natural, Target::LinuxAarch64).expect_err("a bare `%0` of a `w` operand");
    assert!(err.to_string().contains("names `v"), "{err}");
    let wide = "struct three { char c[3]; };\n\
                void f(struct three t) { __asm__(\"\" :: \"w\"(t)); }\n\
                int main(void) { return 0; }\n";
    let err = crate::Compiler::with_target(wide.to_string(), Target::LinuxAarch64)
        .compile()
        .expect_err("a 3-byte struct in `w`");
    assert!(
        err.to_string()
            .contains("scalar of up to 8 bytes or an 8- or 16-byte vector"),
        "{err}"
    );
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_bare_immediate_operand_encodes_like_gcc() {
    use crate::{NativeOptions, Target};
    // The `#` on an immediate is optional: a trap written
    // `brk 0x800` and a semihosting call written `hlt 0xf000` carry no
    // `#`. They must encode identically to the `#`-prefixed form:
    // brk #0x800 -> 0xD4210000, hlt #0xf000 -> 0xD45E0000.
    let src = "void f(void){ __asm__ volatile(\"brk 0x800\"); \
        __asm__ volatile(\"hlt 0xf000\"); } int main(void){ return 0; }";
    let program = crate::Compiler::with_options(
        src.to_string(),
        Target::LinuxAarch64,
        crate::CompileOptions::default(),
    )
    .compile()
    .expect("compile");
    let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::LinuxAarch64,
        NativeOptions::default(),
    )
    .expect("emit");
    let has = |word: u32| {
        bytes
            .windows(4)
            .any(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) == word)
    };
    assert!(has(0xD421_0000), "expected `brk 0x800` (0xD4210000)");
    assert!(has(0xD45E_0000), "expected `hlt 0xf000` (0xD45E0000)");
}

/// `#%N` is the optional `#` before an `i` operand's constant:
/// `ushr v1.8h, v2.8h, #3` is 0x6F1D0441 and `ext v1.16b, v2.16b, v3.16b,
/// #4` is 0x6E032041.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_hash_before_an_immediate_operand_encodes_its_value() {
    use crate::{NativeOptions, Target};
    let src = "void f(void){ __asm__ volatile(\"ushr v1.8h, v2.8h, #%0\" :: \"i\"(3)); \
        __asm__ volatile(\"ext v1.16b, v2.16b, v3.16b, #%c0\" :: \"i\"(2 * sizeof(short))); } \
        int main(void){ return 0; }";
    let program = crate::Compiler::with_target(src.to_string(), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::LinuxAarch64,
        NativeOptions::default(),
    )
    .expect("emit");
    let has = |word: u32| {
        bytes
            .windows(4)
            .any(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) == word)
    };
    assert!(has(0x6F1D_0441), "expected `ushr v1.8h, v2.8h, #3`");
    assert!(
        has(0x6E03_2041),
        "expected `ext v1.16b, v2.16b, v3.16b, #4`"
    );
}

#[test]
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
fn fixed_register_input_output_pair_is_accepted() {
    use crate::{NativeOptions, Target};
    // An input and an output pinned to the same register are a tied
    // pair: the register carries the input value in and the output
    // value out (it is how call-style instructions with fixed argument
    // registers are wrapped).
    let emit = |src: &str, target: Target| {
        let program = crate::Compiler::with_options(
            src.to_string(),
            target,
            crate::CompileOptions::default(),
        )
        .compile()
        .expect("compile");
        crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            target,
            NativeOptions::default(),
        )
        .expect("emit");
    };
    #[cfg(badc_aarch64)]
    emit(
        "long f(long v) { register long in asm(\"x0\") = v; \
         register long out asm(\"x0\"); \
         __asm__ volatile(\"add x0, x0, #1\" : \"=r\"(out) : \"r\"(in)); \
         return out; } int main(void) { return 0; }",
        Target::LinuxAarch64,
    );
    #[cfg(badc_x86_64)]
    emit(
        "long f(long v) { register long in asm(\"rax\") = v; \
         register long out asm(\"rax\"); \
         __asm__ volatile(\"addq $1, %%rax\" : \"=r\"(out) : \"r\"(in)); \
         return out; } int main(void) { return 0; }",
        Target::LinuxX64,
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn two_inputs_on_one_fixed_register_are_accepted() {
    // Two inputs pinned to one register both read it; the form is
    // accepted (only the same-value use is meaningful).
    for (target, body) in [
        (
            crate::Target::LinuxAarch64,
            "register long a asm(\"x1\") = v; register long b asm(\"x1\") = v; \
             long out; __asm__(\"add %0, %1, %2\" : \"=r\"(out) : \"r\"(a), \"r\"(b));",
        ),
        (
            crate::Target::LinuxX64,
            "register long a asm(\"rcx\") = v; register long b asm(\"rcx\") = v; \
             long out; __asm__(\"leaq (%1,%2), %0\" : \"=r\"(out) : \"r\"(a), \"r\"(b));",
        ),
    ] {
        let src = alloc::format!(
            "long f(long v) {{ {body} return out; }} int main(void) {{ return 0; }}"
        );
        crate::Compiler::with_options(src, target, crate::CompileOptions::default())
            .compile()
            .expect("compile");
    }
}

/// Compile one source to a relocatable object and parse it, so a test can
/// assert on the symbol table the writers emit.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
fn asm_obj(src: &str, target: crate::Target) -> crate::badc_backend::linker::relocatable::EtRel {
    let bytes = asm_emit(src, target, false).expect("emit");
    crate::badc_backend::linker::relocatable::parse_et_rel(&bytes, "a.o").expect("parse")
}

/// The relocatable object for `src`, or the emit error; `-O` when `optimize`.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
fn asm_emit(
    src: &str,
    target: crate::Target,
    optimize: bool,
) -> Result<alloc::vec::Vec<u8>, alloc::string::String> {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    let copts = CompileOptions {
        no_entry_point: true,
        ..Default::default()
    };
    let program = crate::Compiler::with_options(src.to_string(), target, copts)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        optimize,
        ..Default::default()
    };
    emit_native_with_options(&program, target, opts).map_err(|e| e.to_string())
}

/// The COFF form of `.section` on a PE target: the flag letters name the
/// section's characteristics, `discard` makes a COMDAT section keyed by its
/// symbol, and `associative` keeps a section with that symbol's, so both
/// join the symbol's `GRP_COMDAT` group. A selection that checks the
/// duplicates, which a group cannot carry, and the COFF form on an ELF
/// target are refused.
#[cfg(all(feature = "native-emit", feature = "assembler", badc_x86_64))]
#[test]
fn the_coff_section_form_names_flags_and_comdat_groups() {
    use crate::badc_backend::linker::object::{Elf64Ehdr, Elf64Shdr, read_struct};
    use crate::badc_backend::object::elf_abi::{
        SHF_ALLOC, SHF_EXECINSTR, SHF_GROUP, SHF_WRITE, SHT_GROUP, SHT_NOBITS,
    };
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};
    let emit = |src: &str, target: Target| -> Result<Vec<u8>, String> {
        let copts = CompileOptions::default().with_no_entry_point(true);
        let program = crate::Compiler::assemble(src, target, copts).map_err(|e| e.to_string())?;
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        emit_native_with_options(&program, target, opts).map_err(|e| e.to_string())
    };
    let src = ".section .text$f,\"xr\",discard,f\n.globl f\nf:\nret\n\
               .section .CRT$XCU,\"dr\",associative,f\n.p2align 3\n.quad f\n\
               .section .data$w,\"dw\"\n.long 1\n\
               .section .bss$z,\"b\"\n.zero 8\n\
               .section .drectve,\"yn\"\n.ascii \" /DEFAULTLIB:x\"\n";
    let o = emit(src, Target::WindowsX64).expect("emit");
    let ehdr: Elf64Ehdr = read_struct(&o, 0).unwrap();
    let shdrs: Vec<Elf64Shdr> = (0..ehdr.e_shnum as usize)
        .map(|i| read_struct(&o, ehdr.e_shoff as usize + i * 64).unwrap())
        .collect();
    let shstr = shdrs[ehdr.e_shstrndx as usize].sh_offset as usize;
    let name = |s: &Elf64Shdr| {
        let at = shstr + s.sh_name as usize;
        let end = at + o[at..].iter().position(|&b| b == 0).unwrap();
        String::from(core::str::from_utf8(&o[at..end]).unwrap())
    };
    let section = |want: &str| shdrs.iter().find(|s| name(s) == want).expect(want);
    let attrs = |want: &str| {
        let s = section(want);
        (
            s.sh_flags & (SHF_ALLOC | SHF_WRITE | SHF_EXECINSTR | SHF_GROUP),
            s.sh_type == SHT_NOBITS,
        )
    };
    assert_eq!(
        attrs(".text$f"),
        (SHF_ALLOC | SHF_EXECINSTR | SHF_GROUP, false)
    );
    assert_eq!(attrs(".CRT$XCU"), (SHF_ALLOC | SHF_GROUP, false));
    assert_eq!(attrs(".data$w"), (SHF_ALLOC | SHF_WRITE, false));
    assert_eq!(attrs(".bss$z"), (SHF_ALLOC | SHF_WRITE, true));
    assert_eq!(attrs(".drectve"), (0, false));
    let groups: Vec<&Elf64Shdr> = shdrs.iter().filter(|s| s.sh_type == SHT_GROUP).collect();
    assert_eq!(groups.len(), 1);
    let words: Vec<u32> = (o[groups[0].sh_offset as usize..][..groups[0].sh_size as usize]
        .chunks(4))
    .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
    .collect();
    let members: Vec<String> = words[1..]
        .iter()
        .map(|&m| name(&shdrs[m as usize]))
        .collect();
    assert_eq!(
        (words[0], members),
        (
            1,
            vec![".text$f".into(), ".CRT$XCU".into(), ".rela.CRT$XCU".into()]
        )
    );
    let err = emit(
        ".section .text$g,\"xr\",one_only,g\ng:\nret\n",
        Target::WindowsX64,
    )
    .expect_err("one_only");
    assert!(err.contains("COMDAT selection `one_only`"), "{err}");
    let err = emit(
        ".section .text$g,\"ax\",discard,g\ng:\nret\n",
        Target::LinuxX64,
    )
    .expect_err("ELF target");
    assert!(err.contains("COMDAT selection `discard`"), "{err}");
}

/// An assembled `G` section joins the group its argument names (System V
/// gABI, "Section Groups"): one `SHT_GROUP` section per group ahead of its
/// members, linked to `.symtab`, `GRP_COMDAT` under `comdat`; each member
/// and its `.rela` flagged `SHF_GROUP` and listed; the signature the unit's
/// symbol of the group's name or, without one, a local `STT_NOTYPE` defined
/// in the group section.
#[cfg(all(feature = "native-emit", feature = "assembler", badc_x86_64))]
#[test]
fn a_g_section_joins_its_section_group() {
    use crate::badc_backend::linker::object::{Elf64Ehdr, Elf64Shdr, Elf64Sym, read_struct};
    use crate::badc_backend::object::elf_abi::{SHF_GROUP, SHT_GROUP, SHT_SYMTAB};
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    let src = ".section .bss.u,\"awG\",@nobits,u,comdat\n.weak u\nu:\n.zero 4\n\
               .section .text.t,\"axG\",@progbits,t,comdat\n.globl t\nt:\ncall ext\nret\n\
               .section .rodata.g,\"aG\",@progbits,grp\n.long 1\n\
               .section .text.t,\"axG\",@progbits,t2\n.globl t2\nt2:\nret\n";
    let copts = CompileOptions::default().with_no_entry_point(true);
    let program = crate::Compiler::assemble(src, crate::Target::LinuxX64, copts).expect("assemble");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let o = emit_native_with_options(&program, crate::Target::LinuxX64, opts).expect("emit");
    let ehdr: Elf64Ehdr = read_struct(&o, 0).unwrap();
    let shdrs: Vec<Elf64Shdr> = (0..ehdr.e_shnum as usize)
        .map(|i| read_struct(&o, ehdr.e_shoff as usize + i * 64).unwrap())
        .collect();
    let cstr = |at: usize| {
        let end = at + o[at..].iter().position(|&b| b == 0).unwrap();
        core::str::from_utf8(&o[at..end]).unwrap()
    };
    let shstr = shdrs[ehdr.e_shstrndx as usize].sh_offset as usize;
    let sec_name = |i: usize| cstr(shstr + shdrs[i].sh_name as usize);
    let symtab = shdrs.iter().position(|s| s.sh_type == SHT_SYMTAB).unwrap();
    let strtab = shdrs[shdrs[symtab].sh_link as usize].sh_offset as usize;
    let sym = |i: u32| -> Elf64Sym {
        read_struct(&o, shdrs[symtab].sh_offset as usize + i as usize * 24).unwrap()
    };
    let (mut rows, mut firsts) = (Vec::new(), Vec::new());
    for (gi, g) in shdrs
        .iter()
        .enumerate()
        .filter(|(_, s)| s.sh_type == SHT_GROUP)
    {
        assert_eq!((g.sh_link as usize, g.sh_entsize), (symtab, 4));
        let words: Vec<u32> = (o[g.sh_offset as usize..][..g.sh_size as usize].chunks(4))
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .collect();
        let members: Vec<usize> = words[1..].iter().map(|&m| m as usize).collect();
        assert!(
            members.iter().all(|&m| m > gi),
            "a group precedes its members"
        );
        assert!(members.iter().all(|&m| shdrs[m].sh_flags & SHF_GROUP != 0));
        let signature = sym(g.sh_info);
        let (bind, kind) = (signature.st_info >> 4, signature.st_info & 0xf);
        let in_group = signature.st_shndx as usize == gi;
        let names: Vec<&str> = members.iter().map(|&m| sec_name(m)).collect();
        firsts.push(members[0]);
        rows.push((
            cstr(strtab + signature.st_name as usize),
            words[0],
            names,
            bind,
            kind,
            in_group,
        ));
    }
    assert_eq!(
        rows,
        [
            ("u", 1, vec![".bss.u"], 2, 0, false),
            ("t", 1, vec![".text.t", ".rela.text.t"], 1, 0, false),
            ("grp", 0, vec![".rodata.g"], 0, 0, true),
            ("t2", 0, vec![".text.t"], 1, 0, false),
        ]
    );
    assert_ne!(firsts[1], firsts[3], "each group has its own `.text.t`");
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
#[test]
fn inline_asm_global_directive_declares_an_undefined_symbol() {
    use crate::badc_backend::linker::relocatable::EtSymRef;
    use crate::badc_backend::object::elf_abi::{STB_GLOBAL, STT_NOTYPE};
    // A `.global` in the instruction stream of an ordinary extended asm,
    // naming a symbol the unit does not define, gives one undefined
    // STB_GLOBAL STT_NOTYPE entry, value 0, size 0.
    let src = "int f(int x) { __asm__ volatile(\".global __SCK__xen_hypercall\\n\\t\" \
               \"nop\" : \"+r\"(x) :: \"memory\"); return x; } \
               int main(void) { return f(0); }";
    for &target in super::ELF_TARGETS {
        let o = asm_obj(src, target);
        let s = o
            .symbols
            .iter()
            .find(|s| s.name == "__SCK__xen_hypercall")
            .unwrap_or_else(|| panic!("{target:?}: `.global` declared no symbol"));
        assert_eq!(s.binding, STB_GLOBAL, "{target:?}");
        assert_eq!(s.kind, STT_NOTYPE, "{target:?}");
        assert!(matches!(s.sec, EtSymRef::Undef), "{target:?}");
        assert_eq!((s.value, s.size), (0, 0), "{target:?}");
    }
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_function_body_symbol_operands_relocate() {
    use crate::badc_backend::linker::relocatable::EtSymRef;
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_ADR_PREL_LO21, R_AARCH64_ADR_PREL_PG_HI21,
        R_AARCH64_LDST8_ABS_LO12_NC, R_AARCH64_LDST32_ABS_LO12_NC, R_AARCH64_MOVW_UABS_G0_NC,
        R_AARCH64_MOVW_UABS_G1,
    };
    // Each admitted operand shape, one instruction per site: `adrp`, the
    // sized `:lo12:` load/store immediates, the `add :lo12:` form, a
    // symbol addend, `movz`/`movk` `:abs_gN:`, and `adr` of a function.
    // A static resolves section-relative, an external-linkage or undefined
    // name keeps its own symbol.
    let src = "static int s_arr[4] = {1, 2, 3, 4};\n\
               int g_obj;\n\
               extern int e_obj;\n\
               __attribute__((used)) static int helper(void) { return 7; }\n\
               long f(void) {\n\
                 long a, b, c, d, e, g;\n\
                 __asm__(\"adrp %x0, s_arr\" : \"=r\"(a));\n\
                 __asm__(\"ldr %w0, [%x0, :lo12:s_arr + 8]\" : \"=r\"(b));\n\
                 __asm__(\"add %x0, %x0, :lo12:s_arr\" : \"=r\"(c));\n\
                 __asm__(\"movz %x0, :abs_g1:e_obj\\n\\tmovk %x0, :abs_g0_nc:e_obj\" : \"=r\"(d));\n\
                 __asm__(\"ldrb %w0, [%x0, :lo12:g_obj]\" : \"=r\"(e));\n\
                 __asm__(\"adr %x0, helper\" : \"=r\"(g));\n\
                 return a + b + c + d + e + g;\n\
               }\n";
    let o = asm_obj(src, crate::Target::LinuxAarch64);
    let text_idx = o
        .sections
        .iter()
        .position(|s| s.name == ".text")
        .expect(".text");
    let data_idx = o
        .sections
        .iter()
        .position(|s| s.name == ".data")
        .expect(".data");
    let s_arr = o
        .symbols
        .iter()
        .find(|s| s.name == "s_arr")
        .expect("local `s_arr` symbol")
        .value as i64;
    // (rtype, target name or owning section, addend) per row, in site order.
    let rows: alloc::vec::Vec<(u32, alloc::string::String, i64)> = o.sections[text_idx]
        .relocs
        .iter()
        .map(|r| {
            let sym = &o.symbols[r.sym as usize];
            let who = if sym.name.is_empty() {
                match sym.sec {
                    EtSymRef::Section(i) => o.sections[i].name.clone(),
                    _ => alloc::string::String::new(),
                }
            } else {
                sym.name.clone()
            };
            (r.rtype, who, r.addend)
        })
        .collect();
    let data = o.sections[data_idx].name.clone();
    let expect = [
        (R_AARCH64_ADR_PREL_PG_HI21, data.as_str(), s_arr),
        (R_AARCH64_LDST32_ABS_LO12_NC, data.as_str(), s_arr + 8),
        (R_AARCH64_ADD_ABS_LO12_NC, data.as_str(), s_arr),
        (R_AARCH64_MOVW_UABS_G1, "e_obj", 0),
        (R_AARCH64_MOVW_UABS_G0_NC, "e_obj", 0),
        (R_AARCH64_LDST8_ABS_LO12_NC, "g_obj", 0),
        (R_AARCH64_ADR_PREL_LO21, "helper", 0),
    ];
    assert_eq!(rows.len(), expect.len(), "rows: {rows:?}");
    for (row, want) in rows.iter().zip(expect.iter()) {
        assert_eq!((row.0, row.1.as_str(), row.2), *want, "rows: {rows:?}");
    }
    // The undefined extern keeps a symbol entry; the defined global its own.
    assert!(
        o.symbols
            .iter()
            .any(|s| s.name == "e_obj" && matches!(s.sec, EtSymRef::Undef))
    );
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_64_riprel_const_operand_takes_any_address_constant() {
    use crate::badc_backend::linker::relocatable::EtSymRef;
    use crate::badc_codegen::elf_reloc_types::R_X86_64_PC32;
    // `leaq %c[p](%%rip), %reg` names its `i`-class operand under `%c`.
    // The operand is a C99 6.6p9 address constant --
    // the address of a function or of a static-storage object, reached
    // through casts between object-pointer and integer types of the same
    // width. Each site assembles as `leaq <symbol>(%rip), %reg`: a same-unit
    // definition resolves section-relative, a cross-TU name keeps its own
    // symbol.
    let src = "extern int e_fn(void);\n\
               __attribute__((used)) static int s_fn(void) { return 1; }\n\
               static struct { char pad[16]; int v; } obj;\n\
               #define REL(x) ({ void *p_;\\\n\
                 __asm__(\"leaq %c1(%%rip), %0\" : \"=r\"(p_) : \"i\"((void *)(x)));\\\n\
                 p_; })\n\
               void *a(void) { return REL((unsigned long)&s_fn); }\n\
               void *b(void) { return REL((unsigned long)e_fn); }\n\
               void *c(void) { return REL((unsigned long)&obj.v); }\n";
    let o = asm_obj(src, crate::Target::LinuxX64);
    let text_idx = o
        .sections
        .iter()
        .position(|s| s.name == ".text")
        .expect(".text");
    let bss_idx = o
        .sections
        .iter()
        .position(|s| s.name == ".bss")
        .expect(".bss");
    let obj_off = o
        .symbols
        .iter()
        .find(|s| s.name == "obj")
        .expect("local `obj` symbol")
        .value as i64;
    // The `leaq` sites carry a `%c` operand each; every other row in
    // `.text` belongs to the operand's own value materialization.
    let rows: alloc::vec::Vec<(u32, alloc::string::String, i64)> = o.sections[text_idx]
        .relocs
        .iter()
        .map(|r| {
            let sym = &o.symbols[r.sym as usize];
            let who = if sym.name.is_empty() {
                match sym.sec {
                    EtSymRef::Section(i) => o.sections[i].name.clone(),
                    _ => alloc::string::String::new(),
                }
            } else {
                sym.name.clone()
            };
            (r.rtype, who, r.addend)
        })
        .collect();
    let text = o.sections[text_idx].name.clone();
    let bss = o.sections[bss_idx].name.clone();
    for want in [
        (R_X86_64_PC32, text.as_str(), -4),
        (R_X86_64_PC32, "e_fn", -4),
        (R_X86_64_PC32, bss.as_str(), obj_off + 16 - 4),
    ] {
        assert!(
            rows.iter()
                .any(|r| (r.0, r.1.as_str(), r.2) == (want.0, want.1, want.2)),
            "missing {want:?} in {rows:?}"
        );
    }
    // A cast that narrows drops the high half, so the value is no
    // longer the address and the operand is refused.
    let narrowed = "static int obj;\n\
                    void *a(void) { void *p;\n\
                      __asm__(\"leaq %c1(%%rip), %0\" : \"=r\"(p) : \"i\"((void *)(unsigned)&obj));\n\
                      return p; }\n";
    let copts = crate::CompileOptions {
        no_entry_point: true,
        ..Default::default()
    };
    let program =
        crate::Compiler::with_options(narrowed.to_string(), crate::Target::LinuxX64, copts)
            .compile()
            .expect("compile");
    let opts = crate::NativeOptions {
        output_kind: crate::OutputKind::Relocatable,
        ..Default::default()
    };
    let err = crate::emit_native_with_options(&program, crate::Target::LinuxX64, opts)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("not a constant or address"), "{err}");
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_symbol_operand_layout_expression_is_refused() {
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    // A label-difference addend has no value before a section layout;
    // the function-body path refuses it rather than encode a wrong one.
    let src = "static int s;\n\
               long f(void) { long v;\n\
                 __asm__(\"1:\\n\\t2:\\n\\tadrp %x0, s + (2b - 1b)\" : \"=r\"(v));\n\
                 return v; }\n";
    let copts = crate::CompileOptions {
        no_entry_point: true,
        ..Default::default()
    };
    let program =
        crate::Compiler::with_options(src.to_string(), crate::Target::LinuxAarch64, copts)
            .compile()
            .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let err = emit_native_with_options(&program, crate::Target::LinuxAarch64, opts)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("needs a section layout"), "{err}");
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn inline_asm_global_directive_binds_a_code_stream_label() {
    use crate::badc_backend::linker::relocatable::EtSymRef;
    use crate::badc_backend::object::elf_abi::{STB_GLOBAL, STT_NOTYPE};
    // `.global` naming a label the same template defines:
    //     .global my_alias
    //     my_alias:
    //     nop
    // gives `my_alias` STB_GLOBAL STT_NOTYPE in `.text`; without the
    // directive the label is STB_LOCAL. TODO named code-stream labels on
    // AArch64, whose template parser admits numeric labels only.
    let src = |dir: &str| {
        alloc::format!(
            "void f(void) {{ __asm__ volatile(\"{dir}my_alias:\\n\\tnop\"); }} \
             int main(void) {{ f(); return 0; }}"
        )
    };
    let o = asm_obj(&src(".global my_alias\\n\\t"), crate::Target::LinuxX64);
    let s = o
        .symbols
        .iter()
        .find(|s| s.name == "my_alias")
        .expect("`my_alias` missing");
    assert_eq!(s.binding, STB_GLOBAL);
    assert_eq!(s.kind, STT_NOTYPE);
    assert!(matches!(s.sec, EtSymRef::Section(_)));
    let plain = asm_obj(&src(""), crate::Target::LinuxX64);
    assert_eq!(
        plain
            .symbols
            .iter()
            .find(|s| s.name == "my_alias")
            .expect("`my_alias` missing")
            .binding,
        0,
        "an undeclared label stays STB_LOCAL"
    );
    // `.type` and `.size` reach the same label:
    //     .global my_fn / .type my_fn, @function / .size my_fn, 3 / my_fn:
    // gives STT_FUNC STB_GLOBAL, value 0 in `.text`, size 3.
    use crate::badc_backend::object::elf_abi::STT_FUNC;
    let typed = asm_obj(
        "void f(void) { __asm__ volatile(\".global my_fn\\n\\t\" \
         \".type my_fn, @function\\n\\t.size my_fn, 3\\n\\t\" \
         \"my_fn:\\n\\tnop\\n\\tnop\\n\\tnop\"); } \
         int main(void) { f(); return 0; }",
        crate::Target::LinuxX64,
    );
    let t = typed
        .symbols
        .iter()
        .find(|s| s.name == "my_fn")
        .expect("`my_fn` missing");
    assert_eq!((t.binding, t.kind, t.size), (STB_GLOBAL, STT_FUNC, 3));
    // A `.size` over the location counter needs a section's layout, which
    // the code stream does not have; the diagnostic says so.
    let program = crate::Compiler::with_options(
        "void f(void) { __asm__ volatile(\".size my_fn, .-my_fn\\n\\tmy_fn:\\n\\tnop\"); } \
         int main(void) { f(); return 0; }"
            .to_string(),
        crate::Target::LinuxX64,
        crate::CompileOptions::default(),
    )
    .compile()
    .expect("compile");
    let e = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        crate::Target::LinuxX64,
        crate::NativeOptions::default(),
    )
    .err()
    .map(|e| e.to_string())
    .unwrap_or_default();
    assert!(
        e.contains("outside a section needs a constant size"),
        "expected the location-counter diagnostic, got {e:?}"
    );
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_branch_to_a_weak_template_label_keeps_its_relocation() {
    use crate::badc_backend::object::elf_abi::STB_WEAK;
    use crate::badc_codegen::elf_reloc_types::R_X86_64_PLT32;
    // A weak definition never satisfies a branch in place: the link may
    // bind another one. The stream this template pastes keeps `e9 00000000`
    // / `0f 85 00000000` with `R_X86_64_PLT32 wk - 4` on each field; a
    // `.globl`-declared target resolves against its definition here with no
    // relocation, as the section path resolves it.
    // The `if` gives the function a relaxable branch of its own, so the
    // body re-emit re-records the rows instead of duplicating them.
    let src = "void f(int x) { if (x) { __asm__ volatile(\
               \"jmp wk\\n\\tjne wk\\n\\t.weak wk\\nwk:\\n\\tnop\" :: \"r\"(x) : \"cc\"); } }\n\
               void g(void) { __asm__ volatile(\"jmp gl\\n\\t.globl gl\\ngl:\\n\\tnop\"); }\n\
               int main(void) { return 0; }";
    let o = asm_obj(src, crate::Target::LinuxX64);
    let text = o
        .sections
        .iter()
        .find(|s| s.name == ".text")
        .expect(".text");
    let mut wk: alloc::vec::Vec<_> = text
        .relocs
        .iter()
        .filter(|r| o.symbols[r.sym as usize].name == "wk")
        .collect();
    wk.sort_by_key(|r| r.offset);
    assert_eq!(wk.len(), 2, "one row per branch: {:?}", text.relocs);
    for r in &wk {
        assert_eq!((r.rtype, r.addend), (R_X86_64_PLT32, -4));
        let at = r.offset as usize;
        assert_eq!(&text.bytes[at..at + 4], [0, 0, 0, 0], "field is the link's");
    }
    assert_eq!(text.bytes[wk[0].offset as usize - 1], 0xe9, "rel32 jmp");
    assert_eq!(
        &text.bytes[wk[1].offset as usize - 2..wk[1].offset as usize],
        [0x0f, 0x85],
        "rel32 jne"
    );
    assert!(
        !text
            .relocs
            .iter()
            .any(|r| o.symbols[r.sym as usize].name == "gl"),
        "a global definition satisfies the branch in place"
    );
    let s = o.symbols.iter().find(|s| s.name == "wk").expect("wk");
    assert_eq!(s.binding, STB_WEAK, "the definition stays weak");
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x86_template_stream_branches_relax_to_rel8() {
    let text_of = |src: &str| {
        let o = asm_obj(src, crate::Target::LinuxX64);
        let t = o
            .sections
            .iter()
            .find(|s| s.name == ".text")
            .expect(".text");
        assert!(t.relocs.is_empty(), "in-stream targets resolve in place");
        t.bytes.clone()
    };
    // The stream this template pastes settles the in-reach pair on the rel8
    // forms -- `eb 01` over the nop, `75 fc` back over the `inc` -- and holds
    // the branch whose 130-byte `.skip` pushes the target out of the byte's
    // reach on `e9 82 00 00 00`.
    let t = text_of(
        "void f(void) { __asm__ volatile(\
         \"jmp 1f\\n\\tnop\\n1:\\n\\tinc %eax\\n\\tjne 1b\\n\\t\" \
         \"jmp 2f\\n\\t.skip 130\\n2:\\n\\tnop\" ::: \"eax\", \"cc\"); }\n\
         int main(void) { return 0; }",
    );
    let seq = [
        0xeb, 0x01, 0x90, 0xff, 0xc0, 0x75, 0xfc, 0xe9, 0x82, 0x00, 0x00, 0x00,
    ];
    assert!(
        t.windows(seq.len()).any(|w| w == seq),
        "expected the relaxed pair and the held long form in {t:x?}"
    );
    // Lengthening cascades: the first branch reaches only while the second
    // stays short, so one round lengthens the second and the next round the
    // first. The stream settles on both long forms, `e9 81 00 00 00` then
    // `e9 80 00 00 00`.
    let t = text_of(
        "void g(void) { __asm__ volatile(\
         \"jmp 2f\\n\\tjmp 3f\\n\\t.skip 124\\n2:\\n\\t.skip 4\\n3:\\n\\tnop\"); }\n\
         int main(void) { return 0; }",
    );
    let seq = [0xe9, 0x81, 0, 0, 0, 0xe9, 0x80, 0, 0, 0];
    assert!(
        t.windows(seq.len()).any(|w| w == seq),
        "expected both long forms in {t:x?}"
    );
    // The byte's exact reach: a 127-byte gap still takes `eb 7f`.
    let t = text_of(
        "void h(void) { __asm__ volatile(\"jmp 1f\\n\\t.skip 127\\n1:\\n\\tnop\"); }\n\
         int main(void) { return 0; }",
    );
    assert!(
        t.windows(2).any(|w| w == [0xeb, 0x7f]),
        "expected `eb 7f` in {t:x?}"
    );
}

// Emits a native image, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "assembler"))]
#[test]
fn file_scope_size_reaches_a_label_of_an_earlier_statement() {
    use crate::badc_backend::linker::relocatable::EtSymRef;
    use crate::badc_backend::object::elf_abi::{STB_LOCAL, STT_OBJECT};
    // A set label defined in one `asm()` and sized with `. - name` in
    // another, after a third has appended to it. The three statements emit
    // `.BTF_ids` = 00 00 00 00 00 00 00 00 d2 04 00 00 and one STB_LOCAL
    // STT_OBJECT symbol of size 12 at offset 0 of it.
    let src = "asm(\".pushsection .BTF_ids,\\\"a\\\"\\n\"\
                   \".local __BTF_ID__set8__my_ids\\n\"\
                   \".type  __BTF_ID__set8__my_ids, @object\\n\"\
                   \"__BTF_ID__set8__my_ids:\\n\"\
                   \".zero 8\\n\"\
                   \".popsection\\n\");\
               asm(\".pushsection .BTF_ids,\\\"a\\\"\\n\"\
                   \".long 1234\\n\"\
                   \".popsection\\n\");\
               asm(\".pushsection .BTF_ids,\\\"a\\\"\\n\"\
                   \".size __BTF_ID__set8__my_ids, .-__BTF_ID__set8__my_ids\\n\"\
                   \".popsection\\n\");\
               int main(void) { return 0; }";
    for &target in super::ELF_TARGETS {
        let o = asm_obj(src, target);
        let sec = o
            .sections
            .iter()
            .position(|s| s.name == ".BTF_ids")
            .unwrap_or_else(|| panic!("{target:?}: no `.BTF_ids`"));
        assert_eq!(
            o.sections[sec].bytes,
            [0, 0, 0, 0, 0, 0, 0, 0, 0xd2, 0x04, 0, 0],
            "{target:?}"
        );
        let s = o
            .symbols
            .iter()
            .find(|s| s.name == "__BTF_ID__set8__my_ids")
            .unwrap_or_else(|| panic!("{target:?}: set label missing"));
        assert_eq!((s.binding, s.kind), (STB_LOCAL, STT_OBJECT), "{target:?}");
        assert_eq!((s.value, s.size), (0, 12), "{target:?}");
        assert!(
            matches!(s.sec, EtSymRef::Section(i) if i == sec),
            "{target:?}"
        );
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn two_outputs_on_one_fixed_register_are_rejected() {
    // Two outputs cannot both leave a value in one register; the
    // register-variable form and the class-letter form are rejected
    // alike.
    let err = |src: &str, target: crate::Target| -> alloc::string::String {
        crate::Compiler::with_options(src.to_string(), target, crate::CompileOptions::default())
            .compile()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };
    for (target, src) in [
        (
            crate::Target::LinuxAarch64,
            "long f(void) { register long a asm(\"x0\"); register long b asm(\"x0\"); \
             __asm__(\"mov x0, #7\" : \"=r\"(a), \"=r\"(b)); return a + b; } \
             int main(void) { return 0; }",
        ),
        (
            crate::Target::LinuxX64,
            "long f(void) { register long a asm(\"rax\"); register long b asm(\"rax\"); \
             __asm__(\"movq $7, %%rax\" : \"=r\"(a), \"=r\"(b)); return a + b; } \
             int main(void) { return 0; }",
        ),
        (
            crate::Target::LinuxX64,
            "long f(void) { long a, b; \
             __asm__(\"movq $7, %%rax\" : \"=a\"(a), \"=a\"(b)); return a + b; } \
             int main(void) { return 0; }",
        ),
    ] {
        let e = err(src, target);
        assert!(
            e.contains("two outputs bound to one fixed register"),
            "expected the duplicate-output diagnostic, got {e:?}"
        );
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn operand_wider_than_a_general_register_is_diagnosed() {
    // A 16-byte integer bound to a single-register constraint needs a
    // register pair (gcc 16 allocates an even/odd pair on aarch64 and
    // renders `%N` as its low register), which no constraint here models;
    // one register would carry only part of the value, in either
    // direction. TODO: allocate a register pair instead of rejecting.
    let err = |target: crate::Target, body: &str| -> alloc::string::String {
        let src = alloc::format!(
            "int main(void){{ unsigned __int128 v = 5; (void)v; {body} return 0; }}"
        );
        crate::Compiler::with_options(src, target, crate::CompileOptions::default())
            .compile()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };
    for target in [crate::Target::LinuxX64, crate::Target::LinuxAarch64] {
        for body in [
            "__asm__(\"# %0\" :: \"r\"(v));",
            "__asm__(\"# %0\" : \"=r\"(v));",
            "__asm__(\"# %0\" : \"+r\"(v));",
        ] {
            let e = err(target, body);
            assert!(
                e.contains("16-byte operand") && e.contains("exceeds a general register"),
                "{target:?} {body}: {e:?}"
            );
        }
    }
    // The specific-register letters bind one register just the same.
    for body in [
        "__asm__(\"# %0\" :: \"a\"(v));",
        "__asm__(\"# %0\" :: \"A\"(v));",
        "__asm__(\"# %0\" : \"=d\"(v));",
    ] {
        let e = err(crate::Target::LinuxX64, body);
        assert!(
            e.contains("16-byte operand") && e.contains("exceeds a general register"),
            "{body}: {e:?}"
        );
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn wide_operand_memory_and_split_spellings_stay_accepted() {
    // The workable spellings for a 16-byte value: the object through a
    // memory operand (its address), and the halves through 8-byte
    // register operands via a union.
    let src = "typedef union { unsigned __int128 v; \
                    struct { unsigned long long lo, hi; } s; } u128u; \
        int main(void) { u128u u; u.v = 5; unsigned long long r; \
            __asm__(\"# %0 %1 %2\" : \"=r\"(r) : \"r\"(u.s.lo), \"r\"(u.s.hi)); \
            __asm__(\"# %0\" :: \"m\"(u.v)); \
            return (int)r & 0; }";
    for target in [crate::Target::LinuxX64, crate::Target::LinuxAarch64] {
        crate::Compiler::with_options(src.to_string(), target, crate::CompileOptions::default())
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
    }
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_named_label_in_a_code_stream_defines_a_symbol() {
    use crate::badc_backend::linker::object::NativeSymSection;
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    // A named label in an asm code stream defines a symbol of the unit: a
    // `.text` NOTYPE symbol at the label's offset, local unless a
    // directive on the name rebinds it. A `.L`-prefixed name is
    // assembler-local and reaches no symbol table.
    let src = "\
        void f(void) { __asm__ volatile(\"plain:\\n\\tnop\\n\\t.Lhidden:\\n\\tnop\"); }\n\
        void g(void) { __asm__ volatile(\".globl gl\\n\\tgl:\\n\\tnop\"); }\n\
        void h(void) { __asm__ volatile(\".weak wk\\n\\twk:\\n\\tnop\"); }\n\
        void i(void) { __asm__ volatile(\".globl fx\\n\\t.type fx,%function\\n\\tfx:\\n\\tnop\"); }\n";
    let program = crate::Compiler::with_options(
        src.to_string(),
        Target::LinuxAarch64,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let sym = |n: &str| obj.symbols.iter().find(|s| s.name == n);
    // (binding, type): STB_LOCAL / GLOBAL / WEAK, STT_NOTYPE / FUNC.
    for (name, bind, kind) in [
        ("plain", 0u8, 0u8),
        ("gl", 1, 0),
        ("wk", 2, 0),
        ("fx", 1, 2),
    ] {
        let s = sym(name).unwrap_or_else(|| panic!("`{name}` must be defined"));
        assert_eq!(s.binding, bind, "`{name}` binding");
        assert_eq!(s.kind, kind, "`{name}` type");
        assert!(
            matches!(s.section, NativeSymSection::Text),
            "`{name}` must be defined in `.text`: {:?}",
            s.section
        );
    }
    assert!(
        sym(".Lhidden").is_none(),
        "a `.L`-prefixed label is assembler-local and defines no symbol"
    );
    assert_eq!(
        sym("plain").unwrap().value,
        sym("f").expect("f").value,
        "`plain:` stands at the offset it was written at"
    );
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_branch_to_a_named_label_resolves_in_the_code_stream() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    // A branch whose target the same template defines resolves to a
    // displacement and carries no relocation; `b` back one word encodes
    // 0x17FFFFFF.
    let src = "void f(void) { __asm__ volatile(\"lp:\\n\\tnop\\n\\tb lp\"); }\n";
    let program = crate::Compiler::with_options(
        src.to_string(),
        Target::LinuxAarch64,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let lp = obj.symbols.iter().find(|s| s.name == "lp").expect("lp");
    let at = lp.value as usize + 4;
    let word = u32::from_le_bytes([
        obj.text[at],
        obj.text[at + 1],
        obj.text[at + 2],
        obj.text[at + 3],
    ]);
    assert_eq!(word, 0x17FF_FFFF, "`b lp` must encode the in-stream branch");
    assert!(
        !obj.text_relocs.iter().any(|r| r.offset == at as u64),
        "a branch to a template label carries no relocation"
    );
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
#[test]
fn a_duplicate_named_label_in_a_code_stream_is_rejected() {
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    // A second definition of a name is an error, within one template and
    // across the unit's templates alike; both targets must agree.
    for &target in super::ELF_TARGETS {
        for src in [
            "void f(void) { __asm__ volatile(\"dup:\\n\\tnop\\n\\tdup:\\n\\tnop\"); }\n",
            "void f(void) { __asm__ volatile(\"dup:\\n\\tnop\"); \
                __asm__ volatile(\"dup:\\n\\tnop\"); }\n",
        ] {
            let program = crate::Compiler::with_options(
                src.to_string(),
                target,
                crate::CompileOptions::default().with_no_entry_point(true),
            )
            .compile()
            .expect("compile");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..Default::default()
            };
            let e = emit_native_with_options(&program, target, opts)
                .err()
                .unwrap_or_else(|| panic!("{target:?}: a duplicate definition must be rejected"));
            assert!(
                alloc::format!("{e}").contains("`dup` is already defined"),
                "{target:?}: {e}"
            );
        }
    }
}

/// The bytes and relocations of one section of a compiled object.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
fn asm_section(
    src: &str,
    name: &str,
) -> (
    alloc::vec::Vec<u8>,
    alloc::vec::Vec<(u64, u32, alloc::string::String)>,
) {
    let o = asm_obj(src, crate::Target::LinuxAarch64);
    let s = o
        .sections
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("section `{name}` emitted"));
    let relocs = s
        .relocs
        .iter()
        .map(|r| (r.offset, r.rtype, o.symbols[r.sym as usize].name.clone()))
        .collect();
    (s.bytes.clone(), relocs)
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "assembler", badc_aarch64))]
#[test]
fn aarch64_pushsection_assembles_instructions_in_both_positions() {
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_CALL26,
    };
    // A pushed executable section holding instructions, at file scope and in a
    // function body. The statements emit 24 bytes -- `nop`, `mov x0, x1`,
    // `b 1b` resolved in place, `bl other`, `adrp x2, g`,
    // `add x2, x2, :lo12:g` -- with three relocations at 0x0c, 0x10 and 0x14.
    let body = ".pushsection .text.alt,\\\"ax\\\"\\n\
                1:\\n\\tnop\\n\\tmov x0, x1\\n\\tb 1b\\n\\tbl other\\n\
                \\tadrp x2, g\\n\\tadd x2, x2, :lo12:g\\n\\t.popsection";
    let want: alloc::vec::Vec<u8> = [
        0xd503201fu32, // nop
        0xaa0103e0,    // mov x0, x1
        0x17fffffe,    // b 1b
        0x94000000,    // bl other
        0x90000002,    // adrp x2, g
        0x91000042,    // add x2, x2, :lo12:g
    ]
    .iter()
    .flat_map(|w| w.to_le_bytes())
    .collect();
    let want_relocs = [
        (0x0cu64, R_AARCH64_CALL26, "other"),
        (0x10, R_AARCH64_ADR_PREL_PG_HI21, "g"),
        (0x14, R_AARCH64_ADD_ABS_LO12_NC, "g"),
    ];
    for src in [
        alloc::format!("extern void other(void);\nint g;\n__asm__(\"{body}\");\n"),
        alloc::format!(
            "extern void other(void);\nint g;\n\
             void probe(void) {{ __asm__ volatile(\"{body}\"); }}\n"
        ),
    ] {
        let (bytes, relocs) = asm_section(&src, ".text.alt");
        assert_eq!(bytes, want, "{src}");
        let got: alloc::vec::Vec<_> = relocs
            .iter()
            .map(|(o, t, n)| (*o, *t, n.as_str()))
            .collect();
        assert_eq!(got, want_relocs, "{src}");
    }
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_pushsection_reads_the_enclosing_template_operands() {
    // A pushed section inside a function body resolves the template's
    // operands: `%c0` takes the constant, and `%0` takes the register the
    // enclosing stream was given, so the same statement encodes identically
    // in both places.
    let src = "void probe(long v) { __asm__ volatile(\
               \"mov x9, %0\\n\\t.pushsection .text.alt,\\\"ax\\\"\\n\
               \\tmov x9, %0\\n\\tmov x0, %c1\\n\\t.popsection\" :: \"r\"(v), \"i\"(7)); }\n";
    let (alt, _) = asm_section(src, ".text.alt");
    let (text, _) = asm_section(src, ".text");
    // `movz x0, #7`, the encoding of `mov x0, 7`.
    assert_eq!(&alt[4..8], &0xd28000e0u32.to_le_bytes());
    assert!(
        text.windows(4).any(|w| w == &alt[..4]),
        "the section instruction must use the operand's register"
    );
}

/// Relocation target name: the symbol's own name, or the target section's
/// for an STT_SECTION entry.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
fn reloc_target_name(
    o: &crate::badc_backend::linker::relocatable::EtRel,
    sym: u32,
) -> alloc::string::String {
    let s = &o.symbols[sym as usize];
    if s.name.is_empty()
        && let crate::badc_backend::linker::relocatable::EtSymRef::Section(ci) = s.sec
    {
        return o.sections[ci].name.clone();
    }
    s.name.clone()
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_template_symbol_branches_type_bl_call26_and_b_jump26() {
    use crate::badc_codegen::elf_reloc_types::{R_AARCH64_CALL26, R_AARCH64_JUMP26};
    // The imm26 field's relocation follows the instruction (AAELF64): `bl`
    // takes CALL26, a plain `b` JUMP26. The branch to the template's own
    // named label resolves without a reloc.
    let src = "extern void helper(void);\nextern void other(void);\n\
               void probe(void) { __asm__ volatile(\
               \"bl helper\\n\\tb other\\n\\tb past\\npast:\\n\\tnop\" ::: \"x30\"); }\n";
    let (_, relocs) = asm_section(src, ".text");
    let branches: alloc::vec::Vec<(u32, &str)> = relocs
        .iter()
        .filter(|(_, t, _)| matches!(*t, R_AARCH64_CALL26 | R_AARCH64_JUMP26))
        .map(|(_, t, n)| (*t, n.as_str()))
        .collect();
    assert_eq!(
        branches,
        [(R_AARCH64_CALL26, "helper"), (R_AARCH64_JUMP26, "other")]
    );
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_goto_branch_in_a_pushed_section_reaches_the_label_block() {
    use crate::badc_codegen::elf_reloc_types::{R_AARCH64_CONDBR19, R_AARCH64_JUMP26};
    // A pushed executable section on A64 that branches to an `asm goto`
    // label (`b %l[out]`). The section holds one
    // `b` word with a zero displacement and a JUMP26 into `.text`; the main
    // stream reaches the section through its own conditional.
    let src = "int probe(int x)\n\
               {\n\
                   __asm__ goto(\".pushsection .text.cold,\\\"ax\\\"\\n\"\n\
                                \"cold:\\n\\tb %l[out]\\n\\t\"\n\
                                \".popsection\\n\\t\"\n\
                                \"cbz %w0, cold\"\n\
                                :: \"r\"(x) :: out);\n\
                   return 1;\n\
               out:\n\
                   return 0;\n\
               }\n";
    let o = asm_obj(src, crate::Target::LinuxAarch64);
    let cold = o
        .sections
        .iter()
        .find(|s| s.name == ".text.cold")
        .expect(".text.cold emitted");
    assert_eq!(cold.bytes, 0x14000000u32.to_le_bytes(), "`b 0` placeholder");
    let text_len = o
        .sections
        .iter()
        .find(|s| s.name == ".text")
        .map(|s| s.bytes.len() as i64)
        .unwrap();
    let [r] = cold.relocs.as_slice() else {
        panic!("one branch reloc, got {:?}", cold.relocs);
    };
    assert_eq!(
        (r.rtype, reloc_target_name(&o, r.sym).as_str()),
        (R_AARCH64_JUMP26, ".text")
    );
    assert!(
        (0..text_len).contains(&r.addend),
        "the branch lands in the function's text, got addend {}",
        r.addend
    );
    let text = o.sections.iter().find(|s| s.name == ".text").unwrap();
    assert!(
        text.relocs
            .iter()
            .any(|r| r.rtype == R_AARCH64_CONDBR19 && reloc_target_name(&o, r.sym) == ".text.cold"),
        "the conditional relocates into the pushed section"
    );
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_numeric_branch_into_a_pushed_section_relocates_to_it() {
    use crate::badc_codegen::elf_reloc_types::{R_AARCH64_CONDBR19, R_AARCH64_JUMP26};
    // A numeric forward reference whose definition sits in the statement's
    // pushed section (the `jmp 6f` fixup shape). The two sit in different
    // object sections, so each branch relocates against the
    // section with the label's offset as addend.
    let src = "void probe(long x)\n\
               {\n\
                   __asm__ volatile(\"b 1f\\n\\tcbz %0, 1f\\n\\t\"\n\
                                    \".pushsection .text.fix,\\\"ax\\\"\\n\"\n\
                                    \"\\tnop\\n1:\\tret\\n\\t\"\n\
                                    \".popsection\" :: \"r\"(x));\n\
               }\n";
    let o = asm_obj(src, crate::Target::LinuxAarch64);
    let text = o.sections.iter().find(|s| s.name == ".text").unwrap();
    let hits: alloc::vec::Vec<(u32, i64)> = text
        .relocs
        .iter()
        .filter(|r| reloc_target_name(&o, r.sym) == ".text.fix")
        .map(|r| (r.rtype, r.addend))
        .collect();
    assert_eq!(hits, [(R_AARCH64_JUMP26, 4), (R_AARCH64_CONDBR19, 4)]);
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_function_body_layout_directives_assemble() {
    // `.balign` / `.skip` / `.org` in the main instruction stream. The
    // statements in a `.text` body emit 44 bytes: the `.balign 16` pads with
    // three NOP words, the `.skip` deposits eight zeros, the instruction after
    // them is already word-aligned, and the `.org` pads to twelve bytes past
    // the label.
    let src = "__attribute__((naked)) void probe(void);\n\
               __attribute__((naked)) void probe(void) { __asm__ volatile(\
               \"nop\\n\\t.balign 16\\n\\tnop\\n\\t.skip 8\\n\
               2:\\n\\tnop\\n\\t.org 2b + 12\\n\\tnop\"); }\n";
    let mut want: alloc::vec::Vec<u8> = alloc::vec::Vec::new();
    for _ in 0..5 {
        want.extend_from_slice(&0xd503201fu32.to_le_bytes());
    }
    want.resize(28, 0);
    want.extend_from_slice(&0xd503201fu32.to_le_bytes());
    want.resize(40, 0);
    want.extend_from_slice(&0xd503201fu32.to_le_bytes());
    let (bytes, _) = asm_section(src, ".text");
    assert_eq!(bytes, want);
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_alignment_fill_max_skip_and_zero_assemble() {
    // An explicit fill byte, a max skip that drops the alignment, a sub-word
    // gap after data, and a zero alignment, which reads as one: 28 bytes.
    let src = "__attribute__((naked)) void probe(void);\n\
               __attribute__((naked)) void probe(void) { __asm__ volatile(\
               \"nop\\n\\t.balign 16, 0\\n\\tnop\\n\\t.balign 16, , 2\\n\
               \\t.byte 7\\n\\t.balign 8\\n\\t.align 0\\n\\t.balign 0\\n\\tnop\"); }\n";
    let mut want: alloc::vec::Vec<u8> = 0xd503201fu32.to_le_bytes().to_vec();
    want.resize(16, 0);
    want.extend_from_slice(&0xd503201fu32.to_le_bytes());
    want.push(7);
    want.resize(24, 0);
    want.extend_from_slice(&0xd503201fu32.to_le_bytes());
    let (bytes, _) = asm_section(src, ".text");
    assert_eq!(bytes, want);
}

/// The alignment item a template parser makes of `tmpl`, or `None` when the
/// parse rejects it or reads it as something other than a layout directive.
fn stream_align_item(
    tmpl: &str,
    aarch64: bool,
) -> Option<crate::badc_codegen::asm::AsmSectionItem> {
    let b = tmpl.as_bytes();
    if aarch64 {
        crate::badc_codegen::aarch64::asm::parse_template(b)
            .ok()?
            .first()?
            .layout
            .clone()
    } else {
        crate::badc_codegen::x86_64::asm::parse_template(b)
            .ok()?
            .first()?
            .layout
            .clone()
    }
}

#[test]
fn alignment_directive_family_reads_one_grammar_everywhere() {
    // The section engine, the x86-64 template parser and the AArch64 template
    // parser have to admit the same alignment directives and read the same
    // item out of them; a form one accepts and another rejects, or reads
    // differently, is the defect the shared parse exists to rule out.
    use crate::badc_codegen::asm::parse_stream_layout_item;
    let ok = [
        ".balign 16",
        ".balign 16, 0xff",
        ".balign 16, 0xff, 3",
        ".balign 0",
        ".balign 2b-1b",
        ".balign (2b-1b)*2",
        ".balignw 16, 0x1234",
        ".balignl 16, 0x12345678",
        ".balignw 16",
        ".balignl 16",
        ".p2align 4",
        ".p2align 4,,7",
        ".p2align 4, 0x90, 7",
        ".p2align 2b-1b",
        ".p2alignw 4, 0x1234",
        ".p2alignl 4, 0x12345678",
        ".p2align 13",
        ".p2align 16, 0x0",
        ".p2align 31",
        ".balign 65536",
        ".align 0",
        ".align 2b-1b",
    ];
    // `.align` has no `w` / `l` spelling, rejects a non-power-of-two
    // byte count and an out-of-range exponent, and takes at most three
    // operands. A count past the section-offset width has no layout either.
    let bad = [
        ".alignw 8",
        ".alignl 8",
        ".balign 3",
        ".balignl 3",
        ".p2align 32",
        ".p2alignl 32",
        ".balign 16, 0xff, 3, 4",
        ".balign 2b -",
        ".balign 8589934592",
    ];
    for t in ok.iter().chain(bad.iter()) {
        let (tok, rest) = t.split_once(' ').unwrap_or((t, ""));
        let want_ok = ok.contains(t);
        for (aarch64, arch) in [(false, "x86_64"), (true, "aarch64")] {
            let sec = match parse_stream_layout_item(tok, rest.trim(), aarch64) {
                Some(Ok(item)) => Some(item),
                _ => None,
            };
            assert_eq!(sec.is_some(), want_ok, "section engine `{t}` ({arch})");
            assert_eq!(
                stream_align_item(t, aarch64),
                sec,
                "template vs section engine `{t}` ({arch})"
            );
        }
    }
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "assembler", badc_aarch64))]
#[test]
fn alignment_fill_width_family_assembles() {
    // `.balignw` / `.balignl` / `.p2alignw` / `.p2alignl` repeat a 2- or
    // 4-byte little-endian fill over the gap, truncating a wider value; with
    // no fill they pad like the unsuffixed spelling.
    let sec = |body: &str| {
        let src = alloc::format!("__asm__(\".section .t,\\\"a\\\"\\n\" \"{body}\");\n");
        asm_section(&src, ".t").0
    };
    let cases: &[(&str, &[u8])] = &[
        (
            ".byte 0x11,0x22,0x33,0x44\\n .balignl 16, 0x12345678\\n .byte 0xbb\\n",
            &[
                0x11, 0x22, 0x33, 0x44, 0x78, 0x56, 0x34, 0x12, 0x78, 0x56, 0x34, 0x12, 0x78, 0x56,
                0x34, 0x12, 0xbb,
            ],
        ),
        (
            ".byte 0x11,0x22\\n .balignw 8, 0x1234\\n .byte 0xbb\\n",
            &[0x11, 0x22, 0x34, 0x12, 0x34, 0x12, 0x34, 0x12, 0xbb],
        ),
        (
            ".byte 0x11,0x22,0x33,0x44\\n .p2alignw 4, 0x1234\\n .byte 0xbb\\n",
            &[
                0x11, 0x22, 0x33, 0x44, 0x34, 0x12, 0x34, 0x12, 0x34, 0x12, 0x34, 0x12, 0x34, 0x12,
                0x34, 0x12, 0xbb,
            ],
        ),
        // A fill wider than the unit keeps the low bytes.
        (
            ".byte 0x11,0x22,0x33,0x44\\n .balignl 8, 0x123456789\\n .byte 0xbb\\n",
            &[0x11, 0x22, 0x33, 0x44, 0x89, 0x67, 0x45, 0x23, 0xbb],
        ),
        (
            ".byte 0x11,0x22,0x33,0x44\\n .balignw 8, 0x12345\\n .byte 0xbb\\n",
            &[0x11, 0x22, 0x33, 0x44, 0x45, 0x23, 0x45, 0x23, 0xbb],
        ),
        // No fill operand: the section default, as for `.balign` itself.
        (
            ".byte 0x11,0x22,0x33,0x44\\n .balignl 8\\n .byte 0xbb\\n",
            &[0x11, 0x22, 0x33, 0x44, 0, 0, 0, 0, 0xbb],
        ),
        // A max skip drops the padding, so the gap width never comes up.
        (
            ".byte 0x11,0x22,0x33\\n .balignl 16, 0x12345678, 2\\n .byte 0xbb\\n",
            &[0x11, 0x22, 0x33, 0xbb],
        ),
    ];
    for (body, want) in cases {
        assert_eq!(&sec(body)[..], *want, "`{body}`");
    }
}

#[cfg(feature = "assembler")]
#[test]
fn alignment_fill_width_rejects_a_partial_unit() {
    // The padding must be a whole number of fill units.
    for (d, w) in [(".balignl 16, 0x12345678", 4), (".p2alignw 4, 0x1234", 2)] {
        let src = alloc::format!(
            "__asm__(\".section .t,\\\"a\\\"\\n\" \" .byte 0x11\\n {d}\\n .byte 0xbb\\n\");\n"
        );
        let e = alloc::format!(
            "{:?}",
            crate::Compiler::with_target(src, crate::Target::LinuxAarch64)
                .compile()
                .err()
        );
        assert!(e.contains(&alloc::format!("not a multiple of {w}")), "{e}");
    }
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "assembler", badc_aarch64))]
#[test]
fn alignment_over_a_label_difference_assembles() {
    // A backward label difference is a constant where the directive stands,
    // so it is an alignment operand like any other. The padding is the
    // section's default fill, which is the AArch64 NOP only for a gap of whole
    // instructions.
    let sec = |body: &str, flags: &str| {
        let src = alloc::format!("__asm__(\".section .t,\\\"{flags}\\\"\\n\" \"{body}\");\n");
        asm_section(&src, ".t").0
    };
    let head = " 1: .byte 0x11,0x22,0x33,0x44\\n 2:\\n .byte 0xaa\\n";
    let cases: &[(&str, &str, &[u8])] = &[
        // `2b-1b` is 4: three bytes of padding to the next multiple.
        (
            ".balign 2b-1b",
            "a",
            &[0x11, 0x22, 0x33, 0x44, 0xaa, 0, 0, 0, 0xbb],
        ),
        (
            ".balign (2b-1b)",
            "a",
            &[0x11, 0x22, 0x33, 0x44, 0xaa, 0, 0, 0, 0xbb],
        ),
        // The expression is the whole expression grammar, not just a difference.
        (
            ".balign (2b-1b)*2",
            "a",
            &[0x11, 0x22, 0x33, 0x44, 0xaa, 0, 0, 0, 0xbb],
        ),
        (
            ".balign 2b-1b, 0x55",
            "a",
            &[0x11, 0x22, 0x33, 0x44, 0xaa, 0x55, 0x55, 0x55, 0xbb],
        ),
        // `.p2align 4` is a 16-byte boundary: eleven bytes of padding, whose
        // whole instructions are NOPs in an executable section.
        (
            ".p2align 2b-1b",
            "ax",
            &[
                0x11, 0x22, 0x33, 0x44, 0xaa, 0, 0, 0, 0x1f, 0x20, 0x03, 0xd5, 0x1f, 0x20, 0x03,
                0xd5, 0xbb,
            ],
        ),
        // `.align`'s operand is an exponent on AArch64, so this is 16 too.
        (
            ".align 2b-1b",
            "ax",
            &[
                0x11, 0x22, 0x33, 0x44, 0xaa, 0, 0, 0, 0x1f, 0x20, 0x03, 0xd5, 0x1f, 0x20, 0x03,
                0xd5, 0xbb,
            ],
        ),
    ];
    for (d, flags, want) in cases {
        let body = alloc::format!("{head} {d}\\n .byte 0xbb\\n");
        assert_eq!(&sec(&body, flags)[..], *want, "`{d}`");
    }
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "assembler", badc_aarch64))]
#[test]
fn alignment_over_labels_settles_after_a_deferred_fill_count() {
    // A first measuring round takes an unresolved `.skip` count as zero
    // length, which moves the offsets an alignment operand reads. Here that
    // makes `8b-7b` three in the first round and four in the second, so the
    // operand's range is judged only once the layout has settled.
    let src = "__asm__(\".section .t,\\\"a\\\"\\n\"\n\
               \" 7: .byte 0x11,0x22,0x33\\n .skip 4f-3f\\n 8:\\n\"\n\
               \" .byte 0xaa\\n .balign 8b-7b\\n .byte 0xbb\\n\"\n\
               \" 3: .byte 0x99\\n 4:\\n\");\n";
    assert_eq!(
        asm_section(src, ".t").0,
        [0x11, 0x22, 0x33, 0, 0xaa, 0, 0, 0, 0xbb, 0x99]
    );
}

#[cfg(feature = "assembler")]
#[test]
fn alignment_over_a_forward_label_difference_is_rejected() {
    // An alignment operand reduces where the directive stands, so a
    // definition placed after it has no value there and the directive is an
    // error rather than a layout the assembler iterates towards.
    for d in [".balign 4f-3f", ".p2align 4f-3f", ".align 4f-3f"] {
        let src = alloc::format!(
            "__asm__(\".section .t,\\\"a\\\"\\n\" \" .byte 0xaa\\n {d}\\n\
             \\n .byte 0xbb\\n 3: .byte 0,0,0,0\\n 4:\\n\");\n"
        );
        let e = alloc::format!(
            "{:?}",
            crate::Compiler::with_target(src, crate::Target::LinuxAarch64)
                .compile()
                .err()
        );
        assert!(e.contains("is not constant where it stands"), "`{d}`: {e}");
    }
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", feature = "optimizer"))]
#[test]
fn i_operand_constant_local_folds_across_a_call() {
    // A macro evaluates its format arguments, a call among them, between
    // the definition of a constant `int __flags` and the asm that lays
    // `%c[fl]` into a table section. The parser hands `__flags` the slot
    // of a variable whose scope has closed; where that one was an asm output
    // (an accessor's `__ptr`), the slot is address-taken, mem2reg
    // leaves `__flags` in memory, and the operand reaches the asm as a load
    // with the call between it and its store. gcc folds the field to 0x913.
    let src = r#"
struct trap_entry { int addr; int fmt; short line; short flags; };
int probe(unsigned long long *);
void report(const char *, ...);
unsigned long long phys(unsigned long);
extern int obj;
int f(void)
{
	unsigned long long base = phys((unsigned long)({ unsigned long q;
		__asm__("" : "=r"(q) : "0"(&obj)); (int *)(q + 8); }));
	unsigned long long msr;
	{
		int flags = (1 << 1) | (9 << 8) | (1 << 0) | (1 << 4);
		report("%llx", probe(&msr) ? 0xdeadbeefULL : msr);
		__asm__ volatile("1:\n.pushsection __bug_table,\"aw\"\n"
			"2:\t.long 1b - .\n\t.long %c[fmt] - .\n\t.short %c[line]\n\t.short %c[fl]\n"
			"\t.org 2b + %c[size]\n.popsection\n"
			: : [fmt] "i" ("f.c"), [line] "i" (87), [fl] "i" (flags),
			    [size] "i" (sizeof(struct trap_entry)));
	}
	return (int)base;
}
"#;
    for &target in super::ELF_TARGETS {
        let bytes = asm_emit(src, target, true).unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let o =
            crate::badc_backend::linker::relocatable::parse_et_rel(&bytes, "a.o").expect("parse");
        let sec = o
            .sections
            .iter()
            .find(|s| s.name == "__bug_table")
            .expect("__bug_table");
        assert_eq!(
            &sec.bytes[8..12],
            &[87, 0, 0x13, 0x09],
            "{target:?}: line, flags"
        );
    }
}

// Emits a relocatable object, so it needs `native-emit`.
/// Two fixed-register inputs arriving in each other's register: the moves
/// into the operand registers form a cycle, broken through the stage
/// (r10), with no frame slot in between.
#[cfg(all(
    feature = "native-emit",
    feature = "inline-asm",
    feature = "optimizer",
    badc_x86_64
))]
#[test]
fn x64_fixed_register_inputs_swap_through_the_stage() {
    let src = "unsigned long f(unsigned long a, unsigned long b)\n\
               { unsigned long r;\n\
                 __asm__(\"mov %%rsi, %0; add %%rdi, %0\" : \"=r\"(r) : \"S\"(a), \"D\"(b));\n\
                 return r; }\n";
    // The cycle forms only while the inputs sit in their incoming registers: pin the
    // full pool so the pressure knobs (BADC_MAX_GPR / BADC_MAX_FPR) do not move them.
    let bytes = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
        usize::MAX,
        usize::MAX,
        || asm_emit(src, crate::Target::LinuxX64, true),
    )
    .expect("emit");
    let o = crate::badc_backend::linker::relocatable::parse_et_rel(&bytes, "a.o").expect("parse");
    let text = o
        .sections
        .iter()
        .find(|s| s.name == ".text")
        .expect(".text");
    // mov %rsi, %r10 ; mov %rdi, %rsi ; mov %r10, %rdi
    let seq = [0x49, 0x89, 0xf2, 0x48, 0x89, 0xfe, 0x4c, 0x89, 0xd7];
    assert!(
        text.bytes.windows(seq.len()).any(|w| w == seq),
        "{:02x?}",
        text.bytes
    );
}

/// A memory operand naming a link-time object is a RIP-relative reference
/// with no register behind it, so the statement stages nothing and the
/// function keeps no frame: the reference is the first instruction of the
/// text. Its disp32 field would sit two bytes in, ahead of the anchor the
/// relocation records use, so the instruction takes an empty REX prefix;
/// the addend is the byte offset less the field and the immediate after it.
#[cfg(all(
    feature = "native-emit",
    feature = "inline-asm",
    feature = "optimizer",
    badc_x86_64
))]
#[test]
fn x64_memory_operand_of_a_global_needs_no_register_and_no_frame() {
    use crate::badc_codegen::elf_reloc_types::R_X86_64_PC32;
    let src = "struct cpuinfo { int pad[11]; unsigned int cap[24]; };\n\
               extern struct cpuinfo boot_cpu_data;\n\
               int probe(void)\n\
               {\n\
                 __asm__ goto(\"testb $1, %[cap]\\n jnz %l[yes]\\n jmp %l[no]\"\n\
                   : : [cap] \"m\"(((const char *)boot_cpu_data.cap)[25]) : : yes, no);\n\
               yes: return 1;\n\
               no: return 0;\n\
               }\n";
    let bytes = asm_emit(src, crate::Target::LinuxX64, true).expect("emit");
    let o = crate::badc_backend::linker::relocatable::parse_et_rel(&bytes, "a.o").expect("parse");
    let text = o
        .sections
        .iter()
        .find(|s| s.name == ".text")
        .expect(".text");
    assert_eq!(&text.bytes[..3], &[0x40, 0xf6, 0x05], "{:02x?}", text.bytes);
    assert_eq!(text.bytes[7], 0x01);
    let r = text
        .relocs
        .iter()
        .find(|r| o.symbols[r.sym as usize].name == "boot_cpu_data")
        .expect("a relocation against the object");
    assert_eq!(
        (r.rtype, r.offset, r.addend),
        (R_X86_64_PC32, 3, 44 + 25 - 4 - 1)
    );
}

#[cfg(all(
    feature = "native-emit",
    feature = "inline-asm",
    feature = "optimizer",
    badc_x86_64
))]
#[test]
fn x86_inlined_parameter_feeds_immediate_and_address_operands() {
    use crate::badc_codegen::elf_reloc_types::R_X86_64_PC32;
    // An always-inline function whose parameter feeds every `i` operand: an
    // immediate (`%[bitnum]`) and, under `%a`, the address of a byte of a
    // global (`%a[cap_byte]`). The site expands to
    //     testb $8, boot_cpu_data+17(%rip)
    // encoded as `f6 05 <rel32> 08` with `R_X86_64_PC32 boot_cpu_data+0xc` (the
    // immediate follows the displacement), under `-mcmodel=kernel` and
    // without, and `%a` of an integer constant as the absolute address
    // `testb $1, 4660` (`f6 04 25 34 12 00 00 01`). The same instruction
    // in the statement's own stream encodes the same way.
    let src = r#"
typedef unsigned short u16;
struct cpu_caps { int words[24]; };
extern struct cpu_caps boot_cpu_data;
static __inline__ __attribute__((__always_inline__)) _Bool has(u16 bit)
{
	__asm__ goto("testb %[bitnum], %a[cap_byte]\n"
		"jmp 6f\n"
		".pushsection .altinstr_aux,\"ax\"\n"
		"6:\n"
		" testb %[bitnum], %a[cap_byte]\n"
		" testb $1, %a[abs]\n"
		" jnz %l[t_yes]\n"
		" jmp %l[t_no]\n"
		".popsection\n"
		: : [bitnum] "i" (1 << (bit & 7)),
		    [cap_byte] "i" (&((const char *)boot_cpu_data.words)[bit >> 3]),
		    [abs] "i" (0x1234)
		: : t_yes, t_no);
t_yes:
	return 1;
t_no:
	return 0;
}
int a(void) { return has(4 * 32 + 11); }
"#;
    let bytes = asm_emit(src, crate::Target::LinuxX64, true).expect("emit");
    let o = crate::badc_backend::linker::relocatable::parse_et_rel(&bytes, "a.o").expect("parse");
    let pc32_to_cap = |sec: &crate::badc_backend::linker::relocatable::EtSection| {
        sec.relocs
            .iter()
            .find(|r| r.rtype == R_X86_64_PC32 && o.symbols[r.sym as usize].name == "boot_cpu_data")
            .map(|r| (r.offset, r.addend))
    };
    let aux = o
        .sections
        .iter()
        .find(|s| s.name == ".altinstr_aux")
        .expect(".altinstr_aux");
    assert_eq!(&aux.bytes[..2], &[0xf6, 0x05], "testb imm8, disp32(%rip)");
    assert_eq!(aux.bytes[6], 0x08, "immediate 1 << (139 & 7)");
    assert_eq!(pc32_to_cap(aux), Some((2, 12)), "byte 17 of boot_cpu_data");
    assert_eq!(
        &aux.bytes[7..15],
        &[0xf6, 0x04, 0x25, 0x34, 0x12, 0x00, 0x00, 0x01],
        "`%a` of an integer constant is the absolute address"
    );
    let text = o
        .sections
        .iter()
        .find(|s| s.name == ".text")
        .expect(".text");
    let (off, addend) = pc32_to_cap(text).expect("the main-stream site");
    assert_eq!(addend, 12);
    let at = off as usize - 2;
    assert_eq!(&text.bytes[at..at + 2], &[0xf6, 0x05]);
    assert_eq!(text.bytes[at + 6], 0x08);
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", feature = "optimizer"))]
#[test]
fn i_operand_that_is_not_constant_names_its_form() {
    // An `i` operand the optimizer cannot fold is refused; the diagnostic
    // says what the operand is, not only what it is not.
    let section = |v: &str| {
        alloc::format!(
            "int g(void); int f(int n) {{ __asm__ volatile(\".pushsection .rodata.x,\\\"a\\\"\\n\
             .long %c0\\n.popsection\" : : \"i\"({v})); return 0; }}"
        )
    };
    let x86_mem = |v: &str| {
        alloc::format!(
            "int g(void); int f(int n) {{ __asm__ volatile(\"movl %c0, %%eax\" : : \"i\"({v}) : \
             \"eax\"); return 0; }}"
        )
    };
    let x86_addr = |v: &str| {
        alloc::format!(
            "int g(void); int f(int n) {{ __asm__ volatile(\"testb $1, %a0\" : : \"i\"({v})); \
             return 0; }}"
        )
    };
    let x86_aux = |v: &str| {
        alloc::format!(
            "int g(void); int f(int n) {{ __asm__ volatile(\".pushsection .altinstr_aux,\\\"ax\\\"\\n\
             testb %0, (%%rax)\\n.popsection\" : : \"i\"({v})); return 0; }}"
        )
    };
    let a64_imm = |v: &str| {
        alloc::format!(
            "int g(void); int f(int n) {{ __asm__ volatile(\"mov x0, %0\" : : \"i\"({v}) : \"x0\"); \
             return 0; }}"
        )
    };
    let x64 = crate::Target::LinuxX64;
    let a64 = crate::Target::LinuxAarch64;
    let cases = [
        (
            section("n"),
            x64,
            "value `%c0` is neither a constant nor a link-time address: the operand is a function parameter",
        ),
        (
            section("g()"),
            a64,
            "value `%c0` is neither a constant nor a link-time address: the operand is a call result",
        ),
        (
            x86_mem("g()"),
            x64,
            "`%c`/`%P` memory operand `%0` is not a constant or address: the operand is a call result",
        ),
        (
            x86_addr("g()"),
            x64,
            "memory base `%0` is not a register, a constant or a link-time address: the operand is a call result",
        ),
        (
            x86_aux("n"),
            x64,
            "operand `%0` is not a register or constant: the operand is a function parameter",
        ),
        (
            a64_imm("g()"),
            a64,
            "non-constant immediate operand `%0`: the operand is a call result",
        ),
        (
            a64_imm("n * g() + n"),
            a64,
            "non-constant immediate operand `%0`: the operand is an arithmetic result",
        ),
    ];
    for (src, target, want) in cases {
        if !super::native_target_enabled(target) {
            continue;
        }
        let err = asm_emit(&src, target, true).err().unwrap_or_default();
        assert!(err.contains(want), "{target:?}: {src}\n{err}");
    }
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x64_asm_goto_section_field_reaches_the_statement_s_exit() {
    // An exception-table entry for `1b` naming `%l[fault]` publishes the
    // label's address in a data field the template never branches to. The
    // published address has to be the statement's exit trampoline, or a
    // fault at `1b` resumes at the label with the statement's exit work
    // undone -- rbp holding what the template left there for a statement
    // that preserves it, the output's home holding its old value for a
    // read whose fault skips the output.
    use crate::badc_codegen::elf_reloc_types::{R_X86_64_PC32, R_X86_64_PLT32};
    let src = |body: &str, ops: &str| {
        alloc::format!(
            "void spurious(void);\n\
             long probe(int *p)\n\
             {{\n\
                 long x = 0;\n\
                 __asm__ goto(\"1:\\t{body}\\n\\t\"\n\
                              \".pushsection .extab,\\\"a\\\"\\n\\t\"\n\
                              \".long (1b) - .\\n\\t\"\n\
                              \".long (%l[fault]) - .\\n\\t\"\n\
                              \".popsection\"\n\
                              {ops} : fault);\n\
                 return x;\n\
             fault:\n\
                 spurious();\n\
                 return -1;\n\
             }}\n"
        )
    };
    // The exit sequence opens with the frame-pointer reload
    // (`mov disp(%rsp), %rbp`: a statement that writes rbp is anchored at
    // rsp) for a statement that preserves rbp, and with the store-back to
    // the output's frame slot (`mov %rax, disp(%rbp)`) for one with a
    // register output.
    for (body, ops, opcode, modrm) in [
        (
            "testq %[ptr], %[ptr]",
            ": : [ptr] \"r\"(p) : \"rbp\", \"cc\"",
            [0x48u8, 0x8b],
            0x2Cu8,
        ),
        (
            "movl (%[ptr]), %k[val]",
            ": [val] \"=r\"(x) : [ptr] \"r\"(p) :",
            [0x48u8, 0x89],
            0x05u8,
        ),
    ] {
        let o = asm_obj(&src(body, ops), crate::Target::LinuxX64);
        let text = o
            .sections
            .iter()
            .find(|s| s.name == ".text")
            .expect(".text emitted");
        let extab = o
            .sections
            .iter()
            .find(|s| s.name == ".extab")
            .expect(".extab emitted");
        let [site, fault] = extab.relocs.as_slice() else {
            panic!("{ops}: two `.long` fields, got {:?}", extab.relocs);
        };
        for r in [site, fault] {
            assert_eq!(
                (r.rtype, reloc_target_name(&o, r.sym).as_str()),
                (R_X86_64_PC32, ".text"),
                "{ops}: each field relocates PC-relative against .text"
            );
        }
        let at = fault.addend as usize;
        let m = text.bytes[at + 2];
        assert_eq!(
            ([text.bytes[at], text.bytes[at + 1]], m & 0x3F),
            (opcode, modrm),
            "{ops}: the field names the exit sequence, not the label block: {:02x?}",
            text.bytes.get(at..at + 8),
        );
        // Past that reload -- its ModRM, a SIB byte for an rsp base, and
        // the displacement -- the trampoline jumps to the label's block,
        // which is the block that calls `spurious`.
        let sib = usize::from(m & 7 == 4);
        let disp = match m >> 6 {
            0 => 0,
            1 => 1,
            _ => 4,
        };
        let from = at + 3 + sib + disp;
        let j = (from..from + 32)
            .find(|&j| matches!(text.bytes.get(j), Some(0xEB | 0xE9)))
            .unwrap_or_else(|| panic!("{ops}: no jump closes the trampoline at {at:#x}"));
        let dest = if text.bytes[j] == 0xEB {
            (j as i64 + 2 + i64::from(text.bytes[j + 1] as i8)) as usize
        } else {
            let rel = i32::from_le_bytes(text.bytes[j + 1..j + 5].try_into().unwrap());
            (j as i64 + 5 + i64::from(rel)) as usize
        };
        assert!(
            text.relocs.iter().any(|r| r.offset as usize == dest + 1
                && r.rtype == R_X86_64_PLT32
                && reloc_target_name(&o, r.sym) == "spurious"),
            "{ops}: the trampoline jumps to the `fault` block, reached {dest:#x}"
        );
    }
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
#[test]
fn a_naked_function_s_asm_preserves_nothing() {
    // A naked function has no prologue, no epilogue and no frame, and the
    // compiler emits nothing around the statement that reads a register. A
    // save at the site would address storage that does not exist -- through
    // the caller's frame pointer on x86_64, an sp carve under the body's own
    // return on aarch64 -- so the body is exactly the template.
    for (target, src, want) in [
        (
            crate::Target::LinuxX64,
            "__attribute__((naked)) void probe(void)\n\
             { __asm__ volatile(\"movq $0, %%rbx\\n\\tretq\" ::: \"rbx\"); }\n",
            &[0x48u8, 0xc7, 0xc3, 0x00, 0x00, 0x00, 0x00, 0xc3][..],
        ),
        (
            crate::Target::LinuxAarch64,
            "__attribute__((naked)) void probe(void)\n\
             { __asm__ volatile(\"mov x19, #0\\n\\tret\" ::: \"x19\"); }\n",
            &[0x13, 0x00, 0x80, 0xd2, 0xc0, 0x03, 0x5f, 0xd6][..],
        ),
    ] {
        if !super::native_target_enabled(target) {
            continue;
        }
        let o = asm_obj(src, target);
        let text = o
            .sections
            .iter()
            .find(|s| s.name == ".text")
            .expect(".text emitted");
        assert_eq!(
            text.bytes, want,
            "{target:?}: the naked body is not the template alone",
        );
    }
}

/// The `.text` bytes of `src` compiled for `target`; `-O` when `optimize`.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
fn asm_text(src: &str, target: crate::Target, optimize: bool) -> alloc::vec::Vec<u8> {
    let bytes = asm_emit(src, target, optimize).expect("emit");
    let o = crate::badc_backend::linker::relocatable::parse_et_rel(&bytes, "a.o").expect("parse");
    o.sections
        .into_iter()
        .find(|s| s.name == ".text")
        .expect(".text emitted")
        .bytes
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(
    feature = "native-emit",
    feature = "inline-asm",
    feature = "optimizer",
    badc_x86_64
))]
#[test]
fn x64_frame_pointer_clobber_stages_through_the_stack_pointer() {
    // The site saves rbp around a template that writes it. Its slots are
    // frame storage addressed through rbp, which the template destroys,
    // so such a statement is anchored at rsp instead: a static frame keeps
    // rsp at rbp - frame_bytes for the whole body. The save, the template
    // and the restore are adjacent and name one rsp-relative slot.
    let src = "int h(int);\n\
               int f(int v)\n\
               {\n\
                   int r = h(v);\n\
                   __asm__ volatile(\"xorq %%rbp, %%rbp\" : : : \"rbp\");\n\
                   return r + h(v);\n\
               }\n";
    let text = asm_text(src, crate::Target::LinuxX64, true);
    let at = text
        .windows(3)
        .position(|w| w == [0x48, 0x31, 0xed])
        .expect("the template");
    let disp = text[at - 1];
    assert_eq!(
        text[at - 5..at + 8],
        [
            0x48, 0x89, 0x6c, 0x24, disp, // mov %rbp, disp8(%rsp)
            0x48, 0x31, 0xed, // xor %rbp, %rbp
            0x48, 0x8b, 0x6c, 0x24, disp, // mov disp8(%rsp), %rbp
        ],
        "{:02x?}",
        &text[at - 5..at + 8]
    );
}

/// Bytes allocated in the prologue of the function `text` opens with: either
/// `push %rbp; mov %rsp, %rbp` followed by `sub $imm, %rsp` and callee-saved
/// pushes, or an omit-frame-pointer prologue of callee-saved pushes and
/// `sub $imm, %rsp`.
#[cfg(all(
    feature = "native-emit",
    feature = "inline-asm",
    feature = "optimizer",
    badc_x86_64
))]
fn x64_frame_bytes(text: &[u8]) -> i32 {
    let mut at = if text.starts_with(&[0x55, 0x48, 0x89, 0xe5]) {
        4
    } else {
        0
    };
    let mut frame = 0i32;
    let take_pushes = |at: &mut usize, frame: &mut i32| loop {
        match text[*at..] {
            // push %rbx / %rbp / %rsi / %rdi
            [0x53 | 0x55 | 0x56 | 0x57, ..] => *at += 1,
            // push %r12 .. %r15
            [0x41, 0x54..=0x57, ..] => *at += 2,
            _ => return,
        }
        *frame += 8;
    };
    take_pushes(&mut at, &mut frame);
    match text[at..] {
        [0x48, 0x83, 0xec, imm8, ..] => {
            frame += i32::from(imm8);
            at += 4;
        }
        [0x48, 0x81, 0xec, a, b, c, d, ..] => {
            frame += i32::from_le_bytes([a, b, c, d]);
            at += 7;
        }
        _ => {}
    }
    take_pushes(&mut at, &mut frame);
    frame
}

/// Two objects whose lifetimes do not overlap share storage beside an asm
/// statement whose directives compare register names, `rsp` among them, as
/// they do beside a `nop`; an instruction reading the stack pointer keeps
/// each object in storage of its own.
#[cfg(all(
    feature = "native-emit",
    feature = "inline-asm",
    feature = "optimizer",
    badc_x86_64
))]
#[test]
fn x64_a_register_list_in_a_directive_leaves_slot_sharing_alone() {
    let frame = |template: &str| {
        let src = alloc::format!(
            "void use(char *);\n\
             void f(void)\n\
             {{\n\
                 {{ char a[64]; use(a); }}\n\
                 {{ char b[64]; use(b); }}\n\
                 __asm__ volatile(\"{template}\" : : \"r\"(0) : \"r11\");\n\
             }}\n"
        );
        x64_frame_bytes(&asm_text(&src, crate::Target::LinuxX64, true))
    };
    let shared = frame("nop");
    assert_eq!(
        frame(".irp rs,rax,rsp\\n.ifc %0,%%\\\\rs\\n.set n, 1\\n.endif\\n.endr"),
        shared
    );
    assert!(frame("movq %%rsp, %%r11") > shared);
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(
    feature = "native-emit",
    feature = "inline-asm",
    feature = "optimizer",
    badc_x86_64
))]
#[test]
fn x64_frame_pointer_clobber_stores_an_output_through_the_stack_pointer() {
    crate::badc_codegen::ssa::reg_alloc::with_default_registers(|| {
        // A register output into an object that stays in memory, here a
        // volatile one, is stored back after the template, which wrote rbp,
        // and before the restore, so the object's slot is addressed through
        // rsp like the saves: `mov %rax, d(%rsp)` names the byte the function
        // later reads as `d - frame_bytes(%rbp)`.
        let src = "int h(int);\n\
                   long f(int v)\n\
                   {\n\
                       int r = h(v);\n\
                       volatile long x;\n\
                       __asm__ volatile(\"xorq %%rbp, %%rbp\\n\\tmovq $7, %0\" : \"=r\"(x) : : \"rbp\");\n\
                       return r + h(v) + x;\n\
                   }\n";
        let text = asm_text(src, crate::Target::LinuxX64, true);
        let frame = x64_frame_bytes(&text);
        let at = text
            .windows(3)
            .position(|w| w == [0x48, 0x31, 0xed])
            .expect("the template");
        let (save, store) = (text[at - 1], text[at + 14]);
        assert_eq!(
            text[at + 3..at + 20],
            [
                0x48, 0xc7, 0xc0, 7, 0, 0, 0, // mov $7, %rax
                0x48, 0x89, 0x44, 0x24, store, // mov %rax, disp8(%rsp)
                0x48, 0x8b, 0x6c, 0x24, save, // mov disp8(%rsp), %rbp
            ],
            "{:02x?}",
            &text[at..at + 20]
        );
        let disp = (i32::from(store) - frame) as u8;
        assert!(
            text[at + 20..]
                .windows(4)
                .any(|w| w[..2] == [0x48, 0x8b] && w[2] & 0xc7 == 0x45 && w[3] == disp),
            "no rbp-relative read of the output's slot: {:02x?}",
            &text[at..]
        );
    })
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(
    feature = "native-emit",
    feature = "inline-asm",
    feature = "optimizer",
    badc_x86_64
))]
#[test]
fn x64_frame_pointer_clobber_spills_a_value_output_through_the_stack_pointer() {
    // An output into an ordinary local is the statement's value. Over two
    // callee-saved registers it spills, the three values live across the
    // second call being one too many, and its spill store follows the
    // template, which wrote rbp, ahead of the restore, through rsp.
    let src = "int h(int);\n\
               long f(int v)\n\
               {\n\
                   int r = h(v);\n\
                   long x;\n\
                   __asm__ volatile(\"xorq %%rbp, %%rbp\\n\\tmovq $7, %0\" : \"=r\"(x) : : \"rbp\");\n\
                   return r + h(v) + x;\n\
               }\n";
    let text = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(2, 2, || {
        asm_text(src, crate::Target::LinuxX64, true)
    });
    let at = text
        .windows(3)
        .position(|w| w == [0x48, 0x31, 0xed])
        .expect("the template");
    let (save, store) = (text[at - 1], text[at + 14]);
    assert_eq!(
        text[at + 3..at + 20],
        [
            0x48, 0xc7, 0xc0, 7, 0, 0, 0, // mov $7, %rax
            0x48, 0x89, 0x44, 0x24, store, // mov %rax, disp8(%rsp)
            0x48, 0x8b, 0x6c, 0x24, save, // mov disp8(%rsp), %rbp
        ],
        "{:02x?}",
        &text[at..at + 20]
    );
    // A REX.W instruction with a `disp8(%rsp)` operand at the store's slot.
    assert!(
        text[at + 20..]
            .windows(5)
            .any(|w| w[0] & 0xf8 == 0x48 && w[2] & 0xc7 == 0x44 && w[3..] == [0x24, store]),
        "no rsp-relative read of the spill slot: {:02x?}",
        &text[at..]
    );
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", feature = "optimizer"))]
#[test]
fn frame_pointer_clobber_is_refused_where_the_frame_is_dynamic() {
    // With a variable-length array the frame is addressed through the
    // frame pointer alone, so a template that writes it leaves the
    // statement's slots no anchor: the statement is refused, as it is
    // wherever the frame pointer is required.
    for (target, template, reg) in [
        (crate::Target::LinuxX64, "xorq %%rbp, %%rbp", "rbp"),
        (crate::Target::LinuxAarch64, "mov x29, #0", "x29"),
    ] {
        if !super::native_target_enabled(target) {
            continue;
        }
        let src = alloc::format!(
            "int h(char *);\n\
             int f(int n)\n\
             {{\n\
                 char buf[n];\n\
                 int r = h(buf);\n\
                 __asm__ volatile(\"{template}\" : : : \"{reg}\");\n\
                 return r + h(buf);\n\
             }}\n"
        );
        let err = asm_emit(&src, target, true).err().unwrap_or_default();
        assert!(
            err.contains(&alloc::format!("{reg} cannot be used here")),
            "{target:?}: {err}"
        );
    }
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
#[test]
fn a_naked_function_s_operands_take_registers_and_no_frame() {
    // With no frame, a register operand is loaded where the template reads
    // it, a static's memory operand is its RIP-relative address (x86_64) or
    // x16 holding it (aarch64), and a register output is stored after the
    // template. Moving rsp or writing rbp moves no frame.
    for (target, body, want) in [
        (
            crate::Target::LinuxX64,
            "__asm__ volatile(\"movl %0, %%eax\\n\\tretq\" : : \"r\"(g) : \"eax\");",
            // movslq g(%rip), %rcx; movl %ecx, %eax; retq
            alloc::vec![0x48, 0x63, 0x0d, 0, 0, 0, 0, 0x89, 0xc8, 0xc3],
        ),
        (
            crate::Target::LinuxX64,
            "__asm__ volatile(\"movl %0, %%eax\\n\\tretq\" : : \"m\"(g) : \"eax\");",
            // movl g(%rip), %eax; retq
            alloc::vec![0x40, 0x8b, 0x05, 0, 0, 0, 0, 0xc3],
        ),
        (
            crate::Target::LinuxX64,
            "__asm__ volatile(\"movl %%eax, %0\" : \"=r\"(g)); __asm__(\"retq\");",
            // movl %eax, %eax; leaq g(%rip), %r10; movl %eax, (%r10); retq
            alloc::vec![
                0x89, 0xc0, 0x4c, 0x8d, 0x15, 0, 0, 0, 0, 0x41, 0x89, 0x02, 0xc3
            ],
        ),
        (
            crate::Target::LinuxX64,
            "__asm__ volatile(\"movq %0, %%rsp\" : : \"m\"(q));\n\
             __asm__ volatile(\"movq %0, %%rbp\\n\\tretq\" : : \"r\"(q) : \"rbp\");",
            // movq q(%rip), %rsp; movq q(%rip), %rax; movq %rax, %rbp; retq
            alloc::vec![
                0x48, 0x8b, 0x25, 0, 0, 0, 0, 0x48, 0x8b, 0x05, 0, 0, 0, 0, 0x48, 0x89, 0xc5, 0xc3,
            ],
        ),
        (
            crate::Target::LinuxAarch64,
            "__asm__ volatile(\"ldr w0, %0\\n\\tret\" : : \"m\"(g) : \"x0\");",
            // adrp x16, g; add x16, x16, :lo12:g; ldr w0, [x16]; ret
            [0x9000_0010, 0x9100_0210, 0xb940_0200, 0xd65f_03c0]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect(),
        ),
        (
            crate::Target::LinuxAarch64,
            "__asm__ volatile(\"mov w0, %w0\\n\\tret\" : : \"r\"(g) : \"x0\");",
            // adrp x0, g; ldrsw x1, [x0, :lo12:g]; mov w0, w1; ret
            [0x9000_0000, 0xb980_0001, 0x2a01_03e0, 0xd65f_03c0]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect(),
        ),
    ] {
        if !super::native_target_enabled(target) {
            continue;
        }
        let src = alloc::format!(
            "int g; long q;\n__attribute__((naked)) void probe(void)\n{{ {body} }}\n"
        );
        let text = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || asm_text(&src, target, false),
        );
        assert_eq!(text, want, "{target:?}: {body}");
    }
    for (target, src, want) in [
        (
            crate::Target::LinuxX64,
            "__attribute__((naked)) void probe(void)\n\
             { __asm__ volatile(\"movl %0, %%eax\\n\\tretq\" : : \"i\"(12) : \"eax\"); }\n",
            &[0xb8u8, 12, 0, 0, 0, 0xc3][..],
        ),
        (
            crate::Target::LinuxX64,
            "register unsigned long csp asm(\"rsp\");\n\
             __attribute__((naked)) void probe(void)\n\
             { __asm__ volatile(\"movq %0, %%rax\\n\\tretq\" : : \"r\"(csp)); }\n",
            &[0x48, 0x89, 0xe0, 0xc3][..],
        ),
        (
            crate::Target::LinuxAarch64,
            "__attribute__((naked)) void probe(void)\n\
             { __asm__ volatile(\"mov w0, %0\\n\\tret\" : : \"i\"(12) : \"x0\"); }\n",
            &[0x80, 0x01, 0x80, 0x52, 0xc0, 0x03, 0x5f, 0xd6][..],
        ),
    ] {
        if !super::native_target_enabled(target) {
            continue;
        }
        assert_eq!(
            asm_text(src, target, false),
            want,
            "{target:?}: the naked body carries staging",
        );
    }
}

/// `(offset, type, symbol or section, addend)` of each `.text` relocation.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
fn text_relocs(
    o: &crate::badc_backend::linker::relocatable::EtRel,
) -> alloc::vec::Vec<(u64, u32, alloc::string::String, i64)> {
    use crate::badc_backend::linker::relocatable::EtSymRef;
    let text = o
        .sections
        .iter()
        .find(|s| s.name == ".text")
        .expect(".text");
    text.relocs
        .iter()
        .map(|r| {
            let sym = &o.symbols[r.sym as usize];
            let name = match sym.sec {
                EtSymRef::Section(i) if sym.name.is_empty() => o.sections[i].name.clone(),
                _ => sym.name.clone(),
            };
            (r.offset, r.rtype, name, r.addend)
        })
        .collect()
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn a_naked_function_computes_its_operands_without_a_frame() {
    // gcc supports only basic asm in a naked function; clang 21 -O2 compiles
    // this with no frame, each `m` operand RIP-relative and each register
    // operand loaded from its object into a caller-saved register. So here,
    // with nothing saved or restored around a statement.
    use crate::badc_codegen::elf_reloc_types::R_X86_64_PC32;
    let src = "typedef unsigned int u32; typedef unsigned long u64;\n\
               struct ctxt { u64 rsp; unsigned short ss; u64 cr0, pat, cs;\n\
                 struct { unsigned short l; u64 a; } __attribute__((packed)) gdtr; } ctx;\n\
               u64 handle;\n\
               __attribute__((naked)) void entry(void)\n\
               {\n\
                 asm volatile(\"lgdt %0\" : : \"m\"(ctx.gdtr));\n\
                 asm volatile(\"movw %0, %%ss\\n\\tmovq %1, %%rsp\" :: \"m\"(ctx.ss), \"m\"(ctx.rsp));\n\
                 asm volatile(\"wrmsr\" :: \"c\"(0x277), \"a\"((u32)ctx.pat),\n\
                              \"d\"((u32)(ctx.pat >> 32)) : \"memory\");\n\
                 asm volatile(\"movq %0, %%cr0\" : : \"r\"(ctx.cr0));\n\
                 asm volatile(\"pushq %q0\\n\\tpushq %q1\\n\\tlretq\" :: \"r\"(ctx.cs), \"r\"(handle));\n\
               }\n";
    let obj = |optimize| {
        let bytes = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || asm_emit(src, crate::Target::LinuxX64, optimize),
        )
        .expect("emit");
        crate::badc_backend::linker::relocatable::parse_et_rel(&bytes, "a.o").expect("parse")
    };
    let rip = |off: u64, at: i64| {
        (
            off,
            R_X86_64_PC32,
            alloc::string::String::from(".bss"),
            at - 4,
        )
    };
    if cfg!(feature = "optimizer") {
        let o = obj(true);
        let text = &o
            .sections
            .iter()
            .find(|s| s.name == ".text")
            .expect(".text")
            .bytes;
        #[rustfmt::skip]
        let want: &[u8] = &[
            0x0f, 0x01, 0x15, 0, 0, 0, 0, // lgdtq ctx+40(%rip)
            0x8e, 0x15, 0, 0, 0, 0, // movw ctx+8(%rip), %ss
            0x48, 0x8b, 0x25, 0, 0, 0, 0, // movq ctx(%rip), %rsp
            0x48, 0x8b, 0x15, 0, 0, 0, 0, // movq ctx+24(%rip), %rdx
            0x89, 0xd0, // movl %edx, %eax
            0x48, 0xc1, 0xea, 0x20, // shrq $32, %rdx
            0xb9, 0x77, 0x02, 0, 0, // movl $0x277, %ecx
            0x0f, 0x30, // wrmsr
            0x48, 0x8b, 0x05, 0, 0, 0, 0, // movq ctx+16(%rip), %rax
            0x0f, 0x22, 0xc0, // movq %rax, %cr0
            0x48, 0x8b, 0x05, 0, 0, 0, 0, // movq ctx+32(%rip), %rax
            0x48, 0x8b, 0x0d, 0, 0, 0, 0, // movq handle(%rip), %rcx
            0x50, 0x51, 0x48, 0xcb, // pushq %rax; pushq %rcx; lretq
        ];
        assert_eq!(text.as_slice(), want, "{text:02x?}");
        assert_eq!(
            text_relocs(&o),
            [
                rip(3, 40),
                rip(9, 8),
                rip(16, 0),
                rip(23, 24),
                rip(43, 16),
                rip(53, 32),
                rip(60, 56)
            ]
        );
    }
    // -O0 takes the same RIP-relative memory operands and no frame either.
    let o = obj(false);
    let text = &o
        .sections
        .iter()
        .find(|s| s.name == ".text")
        .expect(".text")
        .bytes;
    assert_ne!(text[0], 0x55, "a prologue: {text:02x?}");
    assert!(text.ends_with(&[0x50, 0x51, 0x48, 0xcb]), "{text:02x?}");
    let relocs = text_relocs(&o);
    for (bytes, at) in [
        (&[0x0f, 0x01, 0x15][..], 40),
        (&[0x8e, 0x15], 8),
        (&[0x48, 0x8b, 0x25], 0),
    ] {
        let site = text
            .windows(bytes.len())
            .position(|w| w == bytes)
            .expect("site");
        assert!(
            relocs.contains(&rip((site + bytes.len()) as u64, at)),
            "{bytes:02x?} at {site}: {relocs:?}"
        );
    }
    assert!(
        text.windows(7)
            .any(|w| w == [0xb9, 0x77, 0x02, 0, 0, 0x0f, 0x30])
    );
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn aarch64_naked_function_binds_register_and_memory_operands() {
    // The `r` operand is loaded into a register the clobbers spare, the
    // `m` operand is the static's address formed in x16, and no frame.
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_LDST64_ABS_LO12_NC,
    };
    let src = "int g; long h;\n\
               __attribute__((naked)) void entry(void)\n\
               { asm volatile(\"ldr w0, %0\\n\\tmov x1, %1\\n\\tret\" :: \"m\"(g), \"r\"(h) : \"x0\", \"x1\"); }\n";
    for &optimize in super::optimization_levels() {
        let bytes = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || asm_emit(src, crate::Target::LinuxAarch64, optimize),
        )
        .expect("emit");
        let o =
            crate::badc_backend::linker::relocatable::parse_et_rel(&bytes, "a.o").expect("parse");
        let text = &o
            .sections
            .iter()
            .find(|s| s.name == ".text")
            .expect(".text")
            .bytes;
        let want: alloc::vec::Vec<u8> = [
            0x9000_0000, // adrp x0, h
            0xf940_0002, // ldr x2, [x0, :lo12:h]
            0x9000_0010, // adrp x16, g
            0x9100_0210, // add x16, x16, :lo12:g
            0xb940_0200, // ldr w0, [x16]
            0xaa02_03e1, // mov x1, x2
            0xd65f_03c0, // ret
        ]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
        assert_eq!(*text, want, "-O{}: {text:02x?}", optimize as u8);
        let bss = |off, rtype, at| (off, rtype, alloc::string::String::from(".bss"), at);
        assert_eq!(
            text_relocs(&o),
            [
                bss(0, R_AARCH64_ADR_PREL_PG_HI21, 8),
                bss(4, R_AARCH64_LDST64_ABS_LO12_NC, 8),
                bss(8, R_AARCH64_ADR_PREL_PG_HI21, 0),
                bss(12, R_AARCH64_ADD_ABS_LO12_NC, 0),
            ]
        );
    }
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
#[test]
fn a_naked_function_s_templates_are_assembled_as_written() {
    // A template lowered elsewhere as an intrinsic (`lgdt %0`, the spin-loop
    // hint, the aarch64 barriers) is assembled as written.
    for (target, src, want) in [
        (
            crate::Target::LinuxX64,
            "long g;\n__attribute__((naked)) void entry(void)\n\
             { asm volatile(\"lgdt %0\" :: \"m\"(g)); asm volatile(\"pause\"); asm(\"retq\"); }\n",
            // lgdtq g(%rip); pause; retq
            alloc::vec![0x0f, 0x01, 0x15, 0, 0, 0, 0, 0xf3, 0x90, 0xc3],
        ),
        (
            crate::Target::LinuxAarch64,
            "__attribute__((naked)) void entry(void)\n\
             { asm volatile(\"isb\"); asm volatile(\"dsb ish\"); asm volatile(\"ret\"); }\n",
            [0xd503_3fdf_u32, 0xd503_3b9f, 0xd65f_03c0]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect(),
        ),
    ] {
        if !super::native_target_enabled(target) {
            continue;
        }
        assert_eq!(asm_text(src, target, false), want, "{target:?}");
    }
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
#[test]
fn a_naked_function_refuses_what_needs_a_frame() {
    // An operand computation that calls, reaches an automatic object or spills.
    let call = "int h(void);\n__attribute__((naked)) void entry(void)\n\
                { asm volatile(\"\" :: \"r\"(({ h(); }))); }\n";
    let object = "struct s { long a, b; };\n__attribute__((naked)) void entry(void)\n\
                  { asm volatile(\"\" :: \"m\"((struct s){1, 2})); }\n";
    let spill = "long a, b, c;\n__attribute__((naked)) void entry(void)\n\
                 { asm volatile(\"\" :: \"r\"(a + 1), \"r\"(b + 1), \"r\"(c + 1)); }\n";
    for &target in super::ELF_TARGETS {
        for (src, why, pool) in [
            (call, "no frame to make a call from", usize::MAX),
            (object, "no frame for an automatic object", usize::MAX),
            (spill, "no frame to spill a value to", 2),
        ] {
            let err =
                crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(pool, pool, || {
                    asm_emit(src, target, false)
                })
                .err()
                .unwrap_or_default();
            assert!(err.contains(why), "{target:?}: {err}");
        }
    }
    if !super::native_target_enabled(crate::Target::LinuxAarch64) {
        return;
    }
    // aarch64 stages a register output to an object, which needs a frame.
    let output = "int g;\n__attribute__((naked)) void entry(void)\n\
                  { asm volatile(\"mov %w0, w1\" : \"=r\"(g)); asm(\"ret\"); }\n";
    let err = asm_emit(output, crate::Target::LinuxAarch64, false)
        .err()
        .unwrap_or_default();
    assert!(
        err.contains("a naked function has no frame to stage an operand"),
        "{err}"
    );
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
#[test]
fn a_naked_function_s_statements_are_emitted_or_refused() {
    crate::badc_codegen::ssa::reg_alloc::with_default_registers(|| {
        // A statement needing no storage is emitted; one that calls, needs an
        // automatic object or reads a parameter no prologue homes is refused.
        let naked = |body: &str| {
            alloc::format!(
                "int g; void h(void);\n__attribute__((naked)) void f(int a) {{ {body} }}\n"
            )
        };
        for (body, why) in [
            ("h(); asm(\"ret\");", "no frame to make a call from"),
            (
                "int x = g; asm(\"\" :: \"r\"(&x));",
                "no frame for an automatic object",
            ),
            (
                "int v[a]; asm(\"ret\");",
                "no frame for an automatic object",
            ),
            (
                "asm(\"ret\" :: \"r\"(a));",
                "no prologue to read a parameter in",
            ),
        ] {
            for &target in super::ELF_TARGETS {
                let err = asm_emit(&naked(body), target, false)
                    .err()
                    .unwrap_or_default();
                assert!(err.contains(why), "{target:?}: {body}: {err}");
            }
        }
        // An object whose address is not taken lives in a register.
        for &target in super::ELF_TARGETS {
            let body = "int x = g ? g : 1; asm(\"\" :: \"r\"(x)); asm(\"ret\");";
            let res = asm_emit(&naked(body), target, false);
            assert!(res.is_ok(), "{target:?}: {body}: {res:?}");
        }
        #[cfg(badc_x86_64)]
        for (body, want) in [
            ("(void) a; ; asm(\"ret\");", &[0xc3u8][..]),
            // movl $1, g(%rip); retq
            (
                "g = 1; asm(\"ret\");",
                &[0xc7, 0x05, 0, 0, 0, 0, 1, 0, 0, 0, 0xc3],
            ),
        ] {
            assert_eq!(
                asm_text(&naked(body), crate::Target::LinuxX64, false),
                want,
                "{body}"
            );
        }
        // Its asm reads the parameters and returns the value.
        let src = "__attribute__((naked)) int f(int a) { asm(\"movl %edi, %eax; ret\"); }\n\
                   int main(void) { return 0; }\n";
        let warnings = super::compile_str_bare_with_diags(src, &["all", "extra"]).warnings;
        assert!(warnings.is_empty(), "{warnings:?}");
    })
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
#[test]
fn a_naked_function_s_parameters_take_no_entry_copy() {
    // No prologue copies or narrows a parameter, and the end of the body
    // synthesizes no return value: the body is the template alone.
    let src = "struct big { long a[6]; };\n\
               __attribute__((naked)) struct big f(struct big s, float x, long double y, int n)\n\
               { asm(\"ret\"); }\n";
    #[cfg(badc_x86_64)]
    assert_eq!(asm_text(src, crate::Target::LinuxX64, false), [0xc3]);
    #[cfg(badc_aarch64)]
    assert_eq!(
        asm_text(src, crate::Target::LinuxAarch64, false),
        0xd65f_03c0_u32.to_le_bytes()
    );
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x64_constant_immediate_operand_takes_no_capture_slot() {
    // An immediate that folds to a constant is printed into the text and
    // has no runtime storage, so it takes no capture slot and reserves no
    // frame: the function stays a full leaf.
    let src = "void f(void) { __asm__ volatile(\"addl %0, %%eax\" : : \"i\"(12) : \"eax\"); }\n";
    for &optimize in super::optimization_levels() {
        let text = asm_text(src, crate::Target::LinuxX64, optimize);
        assert_ne!(
            text[0], 0x55,
            "-O{}: a prologue: {text:02x?}",
            optimize as u8
        );
        assert!(
            has_encoding(&text, &[0x83, 0xc0, 0x0c], None),
            "-O{}: the template: {text:02x?}",
            optimize as u8
        );
    }
}

// Emits a relocatable object, so it needs `native-emit`.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_x86_64))]
#[test]
fn x64_framed_asm_goto_branch_and_section_field_share_the_trampoline() {
    // The patch-site contract with exit work pending: a runtime
    // patcher reads the label address from the pushed section and rewrites
    // the template's own branch to it, so the two must name one address --
    // the trampoline the output's store-back sits on, not the label block.
    let src = "int probe(int b)\n\
               {\n\
                   int o = 0;\n\
                   __asm__ goto(\"1:\\tjmp %l[l_yes]\\n\"\n\
                                \".pushsection .jt,\\\"aw\\\"\\n\"\n\
                                \".balign 8\\n\"\n\
                                \".long 1b - .\\n\"\n\
                                \".long %l[l_yes] - .\\n\"\n\
                                \".popsection\\n\"\n\
                                : \"=r\"(o) : \"r\"(b) : : l_yes);\n\
                   return o;\n\
               l_yes:\n\
                   return 1;\n\
               }\n";
    let o = asm_obj(src, crate::Target::LinuxX64);
    let text = o
        .sections
        .iter()
        .find(|s| s.name == ".text")
        .expect(".text emitted");
    let jt = o
        .sections
        .iter()
        .find(|s| s.name == ".jt")
        .expect(".jt emitted");
    let [site, label] = jt.relocs.as_slice() else {
        panic!("two `.long` fields, got {:?}", jt.relocs);
    };
    let at = site.addend as usize;
    assert_eq!(text.bytes[at], 0xE9, "`1b` holds the 5-byte jmp");
    let rel = i32::from_le_bytes(text.bytes[at + 1..at + 5].try_into().unwrap());
    assert_eq!(
        at as i64 + 5 + i64::from(rel),
        label.addend,
        "the template branch and the section field name different addresses"
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_operands_are_separated_by_commas() {
    // The operand sections are separated by `:` and may be empty; the
    // operands of a section by one `,`. The statement form, its `divq`
    // form and the 128-bit atomic forms share the rule.
    let compile = |body: &str| {
        let src = alloc::format!(
            "typedef unsigned long long U64;\n\
             U64 f(U64 *p, U64 cmp, U64 xchg, U64 n0, U64 n1, U64 d) {{\n\
                 U64 old, q, r;\n\
                 {body};\n\
                 return old + q + r;\n\
             }}\n\
             int main(void) {{ return 0; }}"
        );
        crate::Compiler::with_options(
            src,
            crate::Target::LinuxX64,
            crate::CompileOptions::default(),
        )
        .compile()
    };
    let cas = |outputs: &str| {
        alloc::format!(
            "__asm__ __volatile__(\"lock \\n\\t cmpxchgq %2, %1 \\n\\t\" \
             : {outputs} : \"q\"(xchg), \"0\"(cmp) : \"memory\", \"cc\")"
        )
    };
    let divq = |outputs: &str| {
        alloc::format!("__asm__(\"divq %4\" : {outputs} : \"0\"(n0), \"1\"(n1), \"rm\"(d))")
    };
    for (body, needle) in [
        (
            cas("\"=a\"(old) \"+m\"(*p)"),
            "inline asm: expected `,`, `:` or `)` after operand (got `\"`)",
        ),
        (
            cas("\"=a\"(old), \"+m\"(*p),"),
            "inline asm: operand expected (got `:`)",
        ),
        (
            cas(", \"=a\"(old), \"+m\"(*p)"),
            "inline asm: operand expected (got `,`)",
        ),
        (
            cas("\"=a\"(old),, \"+m\"(*p)"),
            "inline asm: operand expected (got `,`)",
        ),
        (
            divq("\"=a\"(q) \"=d\"(r)"),
            "inline asm: expected `,`, `:` or `)` after operand (got `\"`)",
        ),
        (
            divq("\"=a\"(q), \"=d\"(r),"),
            "inline asm: operand expected (got `:`)",
        ),
    ] {
        let err = compile(&body).expect_err("a malformed operand list");
        let msg = err.to_string();
        assert!(
            msg.contains(needle) && msg.contains("[B5001]"),
            "{body}: {msg}"
        );
    }
    for body in [
        cas("\"=a\"(old), \"+m\"(*p)"),
        divq("\"=a\"(q), \"=d\"(r)"),
        "__asm__ __volatile__(\"xadd %0, %1\" : \"+a\"(old), \"+m\"(*p) : : \"memory\", \"cc\")"
            .to_string(),
    ] {
        compile(&body).unwrap_or_else(|e| panic!("{body}: {e}"));
    }
}

/// The clobber masks of the one asm statement in `src`, compiled for
/// `target`, or the compile error.
fn clobber_masks(src: &str, target: crate::Target) -> Result<(u32, u32), String> {
    let program = crate::Compiler::with_target(src.to_string(), target)
        .compile()
        .map_err(|e| e.to_string())?;
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa");
    let masks = funcs
        .iter()
        .flat_map(|f| f.insts.iter())
        .find_map(|i| match i {
            crate::badc_codegen::ir::Inst::InlineAsm { asm, .. } => {
                Some((asm.clobber_regs, asm.clobber_fp_regs))
            }
            _ => None,
        });
    Ok(masks.expect("an asm statement"))
}

/// A clobber name resolves to the registers it is part of: the x86 high
/// bytes to rax, rcx, rdx and rbx, a `ymm` or `zmm` name to its XMM
/// register, an SVE `z` name to its SIMD register, `fp`, `lr` and gcc's `rN`
/// to x registers, after one `%` or `#`. A decimal number names gcc's
/// register of that number and clang's, which differ past x86-64's eighth
/// and AArch64's 31st. Names of registers the allocator never assigns
/// clobber nothing; a name both refuse is refused, and so is one only one of
/// them takes that badc never accepted.
#[cfg(feature = "inline-asm")]
#[test]
fn clobber_names_resolve_to_their_registers() {
    use crate::Target;
    let asm = |list: &str| {
        alloc::format!("int main(void) {{ __asm__ volatile(\"\" ::: {list}); return 0; }}")
    };
    let q = |names: &[&str]| {
        names
            .iter()
            .map(|n| alloc::format!("\"{n}\""))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let x = |r: u32| 1u32 << r;
    for (target, names, gp, fp) in [
        (Target::LinuxX64, &["ah"][..], x(0), 0),
        (Target::LinuxX64, &["ch", "dh"], x(1) | x(2), 0),
        (Target::LinuxX64, &["%bh", "#rsi"], x(3) | x(6), 0),
        (
            Target::LinuxX64,
            &["ymm5", "zmm7", "xmm9", "#xmm3"],
            0,
            x(5) | x(7) | x(9) | x(3),
        ),
        (
            Target::LinuxX64,
            &[
                "flags", "fpsr", "dirflag", "argp", "frame", "st", "st(1)", "st(7)", "mm2", "k1",
            ],
            0,
            0,
        ),
        (
            Target::LinuxX64,
            &["cr8", "dr6", "%cc", "%memory", "cc"],
            0,
            0,
        ),
        (Target::LinuxX64, &["1", "6", "036"], x(2) | x(5) | x(8), 0),
        (Target::LinuxX64, &["38"], x(10) | x(8), 0),
        (Target::LinuxX64, &["22", "44"], x(14), x(2) | x(0) | x(8)),
        (Target::LinuxX64, &["8", "15", "010"], 0, 0),
        (
            Target::LinuxAarch64,
            &["fp", "lr", "w3", "r5", "#x0", "%x1"],
            x(29) | x(30) | x(3) | x(5) | x(0) | x(1),
            0,
        ),
        (
            Target::LinuxAarch64,
            &["z5", "q6", "d7", "#v3"],
            0,
            x(5) | x(6) | x(7) | x(3),
        ),
        (
            Target::LinuxAarch64,
            &["p3", "pn3", "ffr", "za", "zt0", "fpmr"],
            0,
            0,
        ),
        (Target::LinuxAarch64, &["5", "31"], x(5) | x(31), 0),
        (Target::LinuxAarch64, &["32"], x(0), x(0)),
        (
            Target::LinuxAarch64,
            &["63", "64", "94"],
            x(31),
            x(31) | x(0) | x(30),
        ),
        (Target::LinuxAarch64, &["010"], x(10) | x(8), 0),
    ] {
        let list = q(names);
        assert_eq!(
            clobber_masks(&asm(&list), target),
            Ok((gp, fp)),
            "{target:?} {list}"
        );
    }
    for (target, name) in [
        (Target::LinuxX64, "foo"),
        (Target::LinuxX64, "eh"),
        (Target::LinuxX64, "xmm32"),
        (Target::LinuxX64, "xmm05"),
        (Target::LinuxX64, "RAX"),
        (Target::LinuxX64, "st(0)"),
        (Target::LinuxX64, "cr15"),
        (Target::LinuxX64, "db0"),
        (Target::LinuxX64, "db7"),
        (Target::LinuxX64, "es"),
        (Target::LinuxX64, "gs"),
        (Target::LinuxX64, "%%rax"),
        (Target::LinuxX64, ""),
        (Target::LinuxX64, "#cc"),
        (Target::LinuxX64, "#memory"),
        (Target::LinuxX64, "r16"),
        (Target::LinuxX64, "bnd0"),
        (Target::LinuxX64, "tmm0"),
        (Target::LinuxX64, "9"),
        (Target::LinuxX64, "52"),
        (Target::LinuxX64, "08"),
        (Target::LinuxX64, "0x3"),
        (Target::LinuxAarch64, "x31"),
        (Target::LinuxAarch64, "w31"),
        (Target::LinuxAarch64, "r31"),
        (Target::LinuxAarch64, "x05"),
        (Target::LinuxAarch64, "z32"),
        (Target::LinuxAarch64, "p16"),
        (Target::LinuxAarch64, "rax"),
        (Target::LinuxAarch64, "xzr"),
        (Target::LinuxAarch64, "wzr"),
        (Target::LinuxAarch64, "%%x0"),
        (Target::LinuxAarch64, ""),
        (Target::LinuxAarch64, "vg"),
        (Target::LinuxAarch64, "ffrt"),
        (Target::LinuxAarch64, "sfp"),
        (Target::LinuxAarch64, "ap"),
        (Target::LinuxAarch64, "sme_state"),
        (Target::LinuxAarch64, "95"),
        (Target::LinuxAarch64, "08"),
    ] {
        let err = clobber_masks(&asm(&alloc::format!("\"{name}\"")), target)
            .expect_err("an unknown clobber");
        assert!(
            err.contains(&alloc::format!(
                "unknown register name `{name}` in the clobber list"
            )),
            "{target:?} {name}: {err}"
        );
    }
}

/// A statement that lists sp as clobbered, under any spelling naming it, has
/// no sp save or restore around its template, and the frame follows a move the
/// template makes without naming sp, in a full leaf too.
#[cfg(all(feature = "native-emit", feature = "inline-asm"))]
#[test]
fn a_declared_stack_pointer_clobber_moves_sp_and_the_frame_follows() {
    const MOV_RAX_TO_RSP: [u8; 3] = [0x48, 0x89, 0xC4];
    const RSP_TO_FRAME: [u8; 3] = [0x48, 0x89, 0x65];
    const FRAME_TO_RSP: [u8; 3] = [0x48, 0x8B, 0x65];
    const LEAVE_RET: [u8; 2] = [0xC9, 0xC3];
    const MOV_SP_X29: u32 = 0x9100_03BF;
    let text = |template: &str, name: &str, target: crate::Target, optimize: bool, tail: &str| {
        let src = alloc::format!(
            "extern void use(void *);\n\
             void f(void *p) {{ __asm__ volatile(\"{template}\" : : \"r\"(p) : \"{name}\"); {tail} }}\n"
        );
        let bytes = asm_emit(&src, target, optimize).expect("emit");
        let o =
            crate::badc_backend::linker::relocatable::parse_et_rel(&bytes, "a.o").expect("parse");
        let s = o
            .sections
            .iter()
            .find(|s| s.name == ".text")
            .expect(".text");
        s.bytes.clone()
    };
    if super::native_target_enabled(crate::Target::LinuxX64) {
        for name in ["rsp", "%esp", "#sp", "7"] {
            let x64 = text(
                "mov %0, %%rsp",
                name,
                crate::Target::LinuxX64,
                false,
                "use(p);",
            );
            assert!(
                x64.windows(3).any(|w| w == MOV_RAX_TO_RSP),
                "{name}: the template"
            );
            assert!(
                !x64.windows(3)
                    .any(|w| w == RSP_TO_FRAME || w == FRAME_TO_RSP),
                "{name}: an rsp save or restore around the template: {x64:02x?}"
            );
            for (optimize, tail) in [(true, "use(p);"), (false, ""), (true, "")] {
                if optimize && !cfg!(feature = "optimizer") {
                    continue;
                }
                let pushes = text("pushq $0x77", name, crate::Target::LinuxX64, optimize, tail);
                // `leave` restores rsp from the frame, then a return or the jump
                // of a tail call.
                let jumps =
                    pushes.len() > 6 && pushes[pushes.len() - 6..pushes.len() - 4] == [0xC9, 0xE9];
                assert!(
                    pushes.ends_with(&LEAVE_RET) || jumps,
                    "{name} {tail:?}: the return: {pushes:02x?}"
                );
            }
        }
    }
    if !super::native_target_enabled(crate::Target::LinuxAarch64) {
        return;
    }
    let sets_sp = |w: u32| w & 0xFFFF_FC1F == 0x9100_001F;
    // The `bl`, or the `b` a tail call ends the function with.
    let call_at = |w: &[u32]| {
        w.iter()
            .position(|&w| w & 0xFC00_0000 == 0x9400_0000)
            .or_else(|| w.iter().rposition(|&w| w & 0xFC00_0000 == 0x1400_0000))
            .expect("bl or b")
    };
    // `31` is sp to both compilers, `63` and the octal `077` clang's sp.
    for name in ["sp", "#wsp", "31", "63", "077"] {
        let words = |template, optimize, tail| {
            let a64 = text(template, name, crate::Target::LinuxAarch64, optimize, tail);
            let words = a64
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| u32::from_le_bytes(*c));
            words.collect::<alloc::vec::Vec<u32>>()
        };
        let moves = words("mov sp, %0", false, "use(p);");
        // A tail call's epilogue restores sp from x29 ahead of its `b`.
        assert_eq!(
            moves[..call_at(&moves)]
                .iter()
                .filter(|&&w| sets_sp(w) && w != MOV_SP_X29)
                .count(),
            1,
            "{name}: only the template writes sp ahead of the call: {moves:08x?}"
        );
        if cfg!(feature = "optimizer") {
            let nop = words("nop", true, "use(p);");
            assert!(nop.contains(&MOV_SP_X29), "{name}: the return: {nop:08x?}");
        }
        for &optimize in super::optimization_levels() {
            let leaf = words("sub sp, sp, #16", optimize, "");
            assert!(
                leaf.contains(&MOV_SP_X29),
                "{name}: the leaf's return: {leaf:08x?}"
            );
        }
    }
}

/// A single-file image applies no relocation operator, which only the link
/// does: the thread-local operators of an asm operand are refused as such,
/// not as an undefined reference to the variable the unit defines.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn a_single_file_image_refuses_a_thread_local_operator() {
    use crate::{Compiler, NativeOptions, Target};
    let src = "__thread int tv;\n\
               int *f(void) {\n\
                   int *r;\n\
                   __asm__(\"mrs %0, tpidr_el0\\n\\tadd %0, %0, #:tprel_hi12:tv, lsl #12\"\n\
                           : \"=r\"(r));\n\
                   return r;\n\
               }\n\
               int main(void) { return f() != 0; }\n";
    let p = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .unwrap();
    let err = crate::emit_native_with_options(&p, Target::LinuxAarch64, NativeOptions::default())
        .expect_err("the single image resolves no `:tprel_hi12:`");
    let msg = alloc::format!("{err}");
    assert!(msg.contains("relocation operator on `tv`"), "{msg}");
}

#[cfg(all(
    feature = "native-emit",
    feature = "inline-asm",
    feature = "optimizer",
    badc_x86_64
))]
#[test]
fn x64_flag_output_fuses_into_branch_and_select() {
    let branch_src = "\
        void slow(unsigned long *);\n\
        void f(unsigned long *p, unsigned long want) {\n\
            unsigned long old = 0;\n\
            _Bool ok;\n\
            __asm__ volatile(\"lock cmpxchgq %3, %1\"\n\
                             : \"=@ccz\"(ok), \"+m\"(*p), \"+a\"(old)\n\
                             : \"r\"(want)\n\
                             : \"memory\");\n\
            if (!ok) slow(p);\n\
        }\n";
    let text = asm_text(branch_src, crate::Target::LinuxX64, true);
    assert!(
        !text
            .windows(2)
            .any(|w| w == [0x0f, 0x94] || w == [0x0f, 0x95]),
        "flag output should fuse into jcc without setz/setnz: {:02x?}",
        text
    );
    let select_src = "\
        long g(unsigned long *p, unsigned long old, unsigned long nw, long a, long b) {\n\
            _Bool ok;\n\
            __asm__ volatile(\"lock cmpxchgq %3, %1\"\n\
                             : \"=@ccz\"(ok), \"+m\"(*p), \"+a\"(old)\n\
                             : \"r\"(nw)\n\
                             : \"memory\");\n\
            return ok ? a : b;\n\
        }\n";
    let sel_text = asm_text(select_src, crate::Target::LinuxX64, true);
    assert!(
        !sel_text
            .windows(2)
            .any(|w| w == [0x0f, 0x94] || w == [0x0f, 0x95]),
        "flag output should fuse into cmov without setz/setnz: {:02x?}",
        sel_text
    );
}

#[cfg(all(
    feature = "native-emit",
    feature = "inline-asm",
    feature = "optimizer",
    badc_x86_64
))]
#[test]
fn x64_omit_fp_allows_safe_inline_asm() {
    let src = "\
        void sink(long);\n\
        void f(long x) {\n\
            __asm__ volatile(\"\" ::: \"memory\");\n\
            sink(x);\n\
            sink(x + 1);\n\
        }\n";
    let text = asm_text(src, crate::Target::LinuxX64, true);
    assert!(
        !text.starts_with(&[0x55, 0x48, 0x89, 0xe5]),
        "safe inline asm should not force push rbp; mov rsp, rbp: {:02x?}",
        &text[..text.len().min(16)]
    );
}

/// The Apple syntax writes the arrangement on the mnemonic and the vector
/// registers bare; LLVM matches a bare register to the `qN` a form takes in a
/// 128-bit arrangement. `mov` takes any arrangement. The words are clang's.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn a64_asm_takes_the_arrangement_on_the_mnemonic() {
    for (insn, word) in [
        ("add.4s v0, v1, v2", 0x4ea2_8420u32),
        ("eor.16b v3, v4, v5", 0x6e25_1c83),
        ("sha256h.4s v0, v1, v2", 0x5e02_4020),
        ("sha256h.4s q0, q1, v2", 0x5e02_4020),
        ("sha256h2.4s v0, v1, v2", 0x5e02_5020),
        ("sha256su0.4s v0, v1", 0x5e28_2820),
        ("sha256su1.4s v0, v1, v2", 0x5e02_6020),
        ("mov.4s v0, v1", 0x4ea1_1c20),
        ("mov.2s v0, v1", 0x0ea1_1c20),
        ("mov v0.2d, v1.2d", 0x4ea1_1c20),
    ] {
        let src = alloc::format!("void f(void) {{ __asm__ volatile(\"{insn}\"); }}\n");
        let text = asm_text(&src, crate::Target::LinuxAarch64, false);
        assert!(
            text.chunks(4).any(|w| w == word.to_le_bytes()),
            "`{insn}` is not {word:#010x}"
        );
    }
    let src = "void f(void) { __asm__ volatile(\"add v0, v1, v2\"); }\n";
    let err = asm_emit(src, crate::Target::LinuxAarch64, false).expect_err("a bare vN");
    assert!(err.contains("takes an arrangement"), "{err}");
}

/// Nine `x` operands take v0..v8; v8 is callee-saved (AAPCS64), so the
/// prologue saves d8 once an operand takes it.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn a64_asm_simd_operands_past_v7_save_the_callee_saved_half() {
    let src = "typedef unsigned v4 __attribute__((vector_size(16)));\n\
               v4 f(v4 t, v4 tx, v4 z, v4 m) {\n\
                   v4 r, a, b, c, d;\n\
                   __asm__(\"add %0.4s, %6.4s, %7.4s\" : \"=&x\"(r), \"=&x\"(a), \"=&x\"(b),\n\
                           \"=&x\"(c), \"=&x\"(d) : \"N\"(3), \"x\"(t), \"x\"(tx), \"x\"(z), \"x\"(m));\n\
                   return r + a + b + c + d;\n\
               }\n";
    // `str d8` (any index form), `str d8, [Xn, #imm]`, or `stp` naming d8.
    let saves_d8 = |w: u32| {
        (w & 0xFFE0_001F) == 0xFC00_0008
            || (w & 0xFFC0_001F) == 0xFD00_0008
            || ((w & 0xFE40_0000) == 0x6C00_0000 && (w & 0x1F == 8 || (w >> 10) & 0x1F == 8))
    };
    for &optimize in super::optimization_levels() {
        let text = asm_text(src, crate::Target::LinuxAarch64, optimize);
        let words = text
            .chunks(4)
            .map(|c| u32::from_le_bytes(c.try_into().unwrap()));
        assert!(
            words.clone().any(saves_d8),
            "optimize={optimize}: d8 is not saved"
        );
    }
}

/// A symbol operand in an instruction that takes none is refused with the
/// target named once.
#[cfg(all(feature = "native-emit", feature = "inline-asm", badc_aarch64))]
#[test]
fn a64_asm_symbol_operand_error_names_the_target_once() {
    let src = "void f(void) { __asm__ volatile(\"add x0, x1, foo\"); }\n";
    let err = asm_emit(src, crate::Target::LinuxAarch64, false).expect_err("a symbol operand");
    assert!(err.contains("aarch64 inline asm: a label target"), "{err}");
    assert!(!err.contains("aarch64 aarch64"), "{err}");
}
