//! The registers of inline assembly, whose names and rules depend on the target.

use super::*;
use crate::badc_codegen::Target;

const X86: Target = Target::LinuxX64;
const ARM: Target = Target::LinuxAarch64;

/// The first error for a function with the assembly that `args` describes.
fn error_of(target: Target, args: &str) -> String {
    let src =
        format!("#![crate_type = \"lib\"]\npub fn f() {{ unsafe {{ core::arch::asm!({args}) }} }}");
    let options = CompileOptions::default().with_target(target);
    let result = compile_source_with_options(&src, &options);
    result.err().map(|e| e.to_string()).unwrap_or_default()
}

fn check(cases: &'static [(Target, &'static str, &'static str)]) {
    with_large_stack(move || {
        for &(target, args, message) in cases {
            let error = error_of(target, args);
            match message {
                "" => assert_eq!(error, "", "{args}"),
                _ => assert!(error.contains(message), "{args}: {error}"),
            }
        }
    });
}

#[test]
fn some_registers_have_no_operands() {
    check(&[
        (
            X86,
            "\"\", in(\"rsp\") 1u64",
            "invalid register `rsp`: the stack pointer cannot",
        ),
        (
            X86,
            "\"\", in(\"bp\") 1u16",
            "invalid register `bp`: the frame pointer cannot",
        ),
        (
            X86,
            "\"\", in(\"eip\") 1u32",
            "invalid register `eip`: the instruction pointer",
        ),
        (
            X86,
            "\"\", in(\"ah\") 1u8",
            "cannot use register `ah`: high byte registers cannot",
        ),
        (
            X86,
            "\"\", in(\"ebx\") 1u32",
            "cannot use register `ebx`: rbx is reserved",
        ),
        (
            X86,
            "\"\", in(\"x0\") 1u64",
            "invalid register `x0`: unknown register",
        ),
        (
            X86,
            "\"{}\", in(vreg) 1u64",
            "invalid register class `vreg`: unknown register class",
        ),
        (
            X86,
            "\"\", in(\"st(0)\") 1u64",
            "register class `x87_reg` can only be used as a clobber",
        ),
        (
            X86,
            "\"\", in(\"k0\") 1u16",
            "register class `kreg0` can only be used as a clobber",
        ),
        (
            X86,
            "\"{}\", out(tmm_reg) _",
            "register class `tmm_reg` can only be used as a clobber",
        ),
        (
            ARM,
            "\"\", in(\"wsp\") 1u32",
            "invalid register `wsp`: the stack pointer cannot",
        ),
        (
            ARM,
            "\"\", in(\"x29\") 1u64",
            "invalid register `x29`: the frame pointer cannot",
        ),
        (
            ARM,
            "\"\", in(\"xzr\") 1u64",
            "invalid register `xzr`: the zero register cannot",
        ),
        (
            ARM,
            "\"\", in(\"w19\") 1u32",
            "invalid register `w19`: x19 is reserved",
        ),
        (ARM, "\"\", in(\"x18\") 1u64", ""),
        (
            Target::MacOSAarch64,
            "\"\", in(\"x18\") 1u64",
            "cannot use register `x18`: x18 is a",
        ),
        (
            Target::WindowsAarch64,
            "\"\", in(\"w18\") 1u32",
            "cannot use register `w18`: x18 is a",
        ),
        (
            ARM,
            "\"\", in(\"p1\") 1u64",
            "register class `preg` can only be used as a clobber",
        ),
    ]);
}

/// Two operands have different registers, unless one is read before the other is written.
#[test]
fn a_register_has_one_value_at_a_time() {
    check(&[
        (
            X86,
            "\"\", in(\"eax\") 1, in(\"al\") 1u8",
            "register `al` conflicts with register `eax`",
        ),
        (
            X86,
            "\"\", in(\"eax\") 1, out(\"rax\") _",
            "register `rax` conflicts with register `eax`",
        ),
        (X86, "\"\", in(\"eax\") 1, lateout(\"rax\") _", ""),
        (
            X86,
            "\"\", inout(\"eax\") 1 => _, in(\"ax\") 1u16",
            "register `ax` conflicts",
        ),
        (
            X86,
            "\"\", lateout(\"eax\") _, lateout(\"ax\") _",
            "register `ax` conflicts",
        ),
        (
            X86,
            "\"\", out(\"ymm1\") _, out(\"xmm1\") _",
            "register `xmm1` conflicts with",
        ),
        (
            X86,
            "\"\", out(\"st(1)\") _, out(\"mm1\") _, out(\"k1\") _, out(\"xmm1\") _",
            "",
        ),
        (
            ARM,
            "\"\", in(\"x30\") 1u64, in(\"lr\") 1u64",
            "register `lr` conflicts with register",
        ),
        (
            ARM,
            "\"\", in(\"s2\") 1f32, lateout(\"q2\") _, out(\"x2\") _, out(\"p2\") _",
            "",
        ),
        (
            ARM,
            "\"\", in(\"s2\") 1f32, out(\"d2\") _",
            "register `d2` conflicts with register `s2`",
        ),
    ]);
}

#[test]
fn a_class_holds_certain_types() {
    const OTHER: &str = "cannot be used with this register class";
    check(&[
        (X86, "\"{}\", in(reg) 1u8", OTHER),
        (X86, "\"{}\", in(reg_byte) 1u8", ""),
        (X86, "\"{}\", in(reg_byte) 1u16", OTHER),
        (X86, "\"{}\", in(reg) 1u128", OTHER),
        (X86, "\"{}\", in(xmm_reg) 1u128", ""),
        (X86, "\"{}\", in(xmm_reg) 1u16", OTHER),
        (
            X86,
            "\"{}\", in(zmm_reg) 1f64",
            "register class `zmm_reg` requires the `avx512f`",
        ),
        (
            X86,
            "\"{}\", in(kreg) 1u16",
            "register class `kreg` requires at least one of",
        ),
        (ARM, "\"{}\", in(reg) 1u8", ""),
        (ARM, "\"{}\", in(reg) 1u128", OTHER),
        (ARM, "\"{}\", in(vreg) 1u128", OTHER),
        (ARM, "\"{}\", in(vreg_low16) 1f32", ""),
    ]);
}

#[test]
fn a_modifier_belongs_to_a_class() {
    const OTHER: &str = "for this register class";
    check(&[
        (X86, "\"{:h}\", in(reg) 1u16", OTHER),
        (X86, "\"{:h}\", in(reg_abcd) 1u16", ""),
        (X86, "\"{:w}\", in(reg) 1u16", OTHER),
        (X86, "\"{:e}\", in(xmm_reg) 1f32", OTHER),
        (ARM, "\"{:w} {:x}\", in(reg) 1u32, in(reg) 1u64", ""),
        (ARM, "\"{:e}\", in(reg) 1u32", OTHER),
        (ARM, "\"{:s}\", in(reg) 1u32", OTHER),
        (ARM, "\"{:s}\", in(vreg) 1f32", ""),
    ]);
}

/// The rules for the arguments, which are the same for all targets.
#[test]
fn the_arguments_of_assembly_fit_together() {
    check(&[
        (ARM, "", "requires at least a template string argument"),
        (
            ARM,
            "options(nomem)",
            "asm template must be a string literal",
        ),
        (ARM, "in(reg) 1", "expected expression, found keyword `in`"),
        (
            ARM,
            "\"{\"",
            "invalid asm template string: expected `}` but string was terminated",
        ),
        (
            ARM,
            "\"}\"",
            "invalid asm template string: unmatched `}` found",
        ),
        (
            ARM,
            "\"{0 0}\", in(reg) 1",
            "invalid asm template string: expected `}`, found `0`",
        ),
        (
            ARM,
            "\"{r#a}\", a = in(reg) 1",
            "raw identifiers are not supported",
        ),
        (
            ARM,
            "\"{} {1}\", in(reg) 1",
            "invalid reference to argument at index 1",
        ),
        (
            ARM,
            "\"{0}\", a = in(reg) 1",
            "invalid reference to argument at index 0",
        ),
        (
            ARM,
            "\"{a}\", a = in(reg) 1, a = in(reg) 1",
            "duplicate argument named `a`",
        ),
        (
            ARM,
            "\"\", a = in(\"x0\") 1",
            "explicit register arguments cannot have names",
        ),
        (
            ARM,
            "\"{a} {}\", a = in(reg) 1, in(reg) 1",
            "positional arguments cannot follow",
        ),
        (
            ARM,
            "\"{:ab}\", in(reg) 1",
            "asm template modifier must be a single character",
        ),
        (
            ARM,
            "\"{:x}\", const 1",
            "asm template modifiers are not allowed for `const`",
        ),
        (
            ARM,
            "\"{:x}\", sym f",
            "asm template modifiers are not allowed for `sym`",
        ),
        (ARM, "\"\", in(reg) 1", "argument never used"),
        (ARM, "\"\", a = in(reg) 1", "named argument never used"),
        (
            ARM,
            "\"{}\", in(reg) 1, options(raw)",
            "argument never used",
        ),
        (
            ARM,
            "\"\", in(reg) 1, a = const 1",
            "multiple unused asm arguments",
        ),
        (
            ARM,
            "\"\", options(nomem, readonly)",
            "options are mutually exclusive",
        ),
        (
            ARM,
            "\"\", options(pure, nomem, noreturn)",
            "options are mutually exclusive",
        ),
        (
            ARM,
            "\"\", options(pure)",
            "must be combined with either `nomem` or `readonly`",
        ),
        (
            ARM,
            "\"{}\", out(reg) _, options(pure, nomem)",
            "must have at least one output",
        ),
        (
            ARM,
            "\"\", out(\"x0\") _, options(noreturn)",
            "asm outputs are not allowed with",
        ),
        (
            ARM,
            "\"\", options(may_unwind)",
            "the `may_unwind` option is unstable",
        ),
        (
            ARM,
            "\"{}\", out(reg) _, clobber_abi(\"C\")",
            "must specify explicit registers",
        ),
        (
            ARM,
            "\"{{}} {}\", in(reg) 1, in(\"x0\") 1, clobber_abi(\"C\")",
            "",
        ),
    ]);
}

/// The outputs have no values in a block that the code jumps to.
#[test]
fn a_label_and_an_output() {
    const SRC: &str = "#![crate_type = \"lib\"]\npub fn f() -> u64 { let r: u64; unsafe { \
                       core::arch::asm!(\"{} {}\", out(reg) r, label {}) }; r }";
    let result = compile_source_with_options(SRC, &CompileOptions::default().with_target(ARM));
    let error = result.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(
        error.contains("using both label and output operands"),
        "{error}"
    );
}
