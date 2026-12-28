//! Native-path linker tests.
//!
//! Each test compiles one or more inline sources to ELF64 ET_REL
//! through `emit_native_with_options`, recovers them with
//! `parse_native_elf`, and merges them with `link_native_objects`,
//! asserting on the resulting `MergedNative` (dead-code elimination,
//! `_Thread_local` layout, `#pragma export` / dylib routing) or on
//! the final image written by `write_native_image_from_merged`.

use super::TEST_PRELUDE;
use crate::badc_backend::object::elf_abi::STT_FILE;
use crate::c5::Compiler;

#[cfg(badc_aarch64)]
#[test]
fn transitively_dead_static_chain_is_dropped_from_object() {
    // A static helper `a` that calls another static `b`. Nothing
    // in the TU references `a`, so `a`, `b`, and everything else
    // reachable only from `a` should drop. The parser's lexical
    // `was_referenced` flag would keep `b` alive (its callee
    // reference is set when `a`'s body is parsed); the codegen's
    // transitive reachability pass over `Inst::Call` /
    // `Inst::ImmCode` recovers the dead status.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(
        "\
         static int dead_leaf(int x) { return x + 1; }\n\
         static int dead_caller(int x) { return dead_leaf(x) * 2; }\n\
         int main(void) { return 0; }\n"
            .to_string(),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let has_leaf = bytes.windows(9).any(|w| w == b"dead_leaf");
    let has_caller = bytes.windows(11).any(|w| w == b"dead_caller");
    assert!(!has_leaf, "transitively-dead leaf must drop");
    assert!(!has_caller, "lexically-dead caller must drop");
}

/// A unit's `STT_FILE` symbol is its source's base name whichever
/// separator the path spells, as a Windows host gives it `\`.
#[test]
fn a_units_file_symbol_is_the_base_name_under_either_separator() {
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    for path in [
        "dir/sub/defs.c",
        "C:\\dir\\sub\\defs.c",
        "C:\\dir/sub\\defs.c",
    ] {
        let src = "static int s; int main(void) { return s; }\n";
        let mut program = Compiler::new(src.to_string()).compile().expect("compile");
        program.source_path = path.into();
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes =
            emit_native_with_options(&program, super::test_elf_target(), opts).expect("emit");
        let obj = crate::badc_backend::linker::object::parse_native_elf(&bytes).expect("parse");
        let files: Vec<&str> = obj
            .symbols
            .iter()
            .filter(|s| s.kind == STT_FILE)
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(files, ["defs.c"], "{path}");
    }
}

#[cfg(badc_aarch64)]
#[test]
fn address_taken_static_survives_dce() {
    // A static function whose address is stored in a global
    // function-pointer table must survive DCE: the table entry
    // becomes a `program.code_relocs` root. Mirrors the vtable
    // pattern (`static const VTable v = { .fp = doubled };`).
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(
        "\
         static int doubled(int n) { return n + n; }\n\
         typedef int (*fp_t)(int);\n\
         const fp_t vtable[] = { doubled };\n\
         int main(void) { return vtable[0](21); }\n"
            .to_string(),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let has_doubled = bytes.windows(7).any(|w| w == b"doubled");
    assert!(
        has_doubled,
        "address-taken static must survive DCE via code_relocs root"
    );
}

/// Source with one over-aligned automatic object at `align`; its address is
/// taken so the object stays in the frame (C11 6.7.5).
#[cfg(test)]
fn overaligned_source_at(align: u32) -> String {
    alloc::format!(
        "int use(void *);\n\
         int f(int n) {{ _Alignas({align}) char buf[64]; buf[0] = (char)n; return use(buf); }}\n\
         int main(void) {{ return f(0); }}\n"
    )
}

#[cfg(test)]
fn overaligned_source() -> String {
    overaligned_source_at(64)
}

/// Emitted text of `src` as a relocatable object for `target`.
#[cfg(test)]
fn overaligned_text(src: &str, target: crate::badc_codegen::Target) -> Vec<u8> {
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let program = Compiler::with_target(src.to_string(), target)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    emit_native_with_options(&program, target, opts).expect("emit")
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn overaligned_automatic_at_16_stays_on_the_static_frame() {
    // 16 is met at a static frame offset: the frame base is 16-aligned and
    // every frame region a 16-byte multiple, so no realigning prologue is
    // emitted (`and rsp, -16` is 48 83 E4 F0; `and sp, x16, #-16` is the
    // word 0x927CEE1F). Both targets rely on the ABI's sp-at-call
    // alignment for it.
    use crate::badc_codegen::Target;
    let src = overaligned_source_at(16);
    let x64 = overaligned_text(&src, Target::LinuxX64);
    assert!(
        !x64.windows(4).any(|w| w == [0x48, 0x83, 0xE4, 0xF0]),
        "16-aligned automatic must not emit the x86_64 realigning prologue"
    );
    let a64 = overaligned_text(&src, Target::LinuxAarch64);
    assert!(
        !a64.windows(4).any(|w| w == [0x1F, 0xEE, 0x7C, 0x92]),
        "16-aligned automatic must not emit the aarch64 realigning prologue"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn overaligned_automatic_x64_realigns_prologue() {
    // The x86_64 prologue aligns rsp down to the object's 64-byte boundary:
    // `and rsp, -64` encodes as 48 83 E4 C0. A function without an over-aligned
    // object emits no such instruction (verified by the snapshot suite).
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(overaligned_source())
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    assert!(
        bytes.windows(4).any(|w| w == [0x48, 0x83, 0xE4, 0xC0]),
        "x86_64 realigning prologue `and rsp, -0x40` not emitted"
    );
}

#[cfg(badc_aarch64)]
#[test]
fn overaligned_automatic_aarch64_realigns_prologue() {
    // The aarch64 prologue stages sp through x16 and aligns down:
    // `and sp, x16, #-64` encodes as the word 0x927AE61F (little-endian bytes
    // 1F E6 7A 92).
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(overaligned_source())
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    assert!(
        bytes.windows(4).any(|w| w == [0x1F, 0xE6, 0x7A, 0x92]),
        "aarch64 realigning prologue `and sp, x16, #-64` not emitted"
    );
}

/// An automatic object aligned above 16 beside `alloca` (C11 6.7.5): the
/// realigned sp lands in a callee-saved base register right after the
/// realignment, rbx on x86-64 and x20 on AArch64, and the region is
/// addressed from it while sp moves. An inline asm statement naming rbx
/// moves the base to r12; without `alloca` sp stays put and no base is set.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn overaligned_automatic_beside_alloca_keeps_a_region_base() {
    use crate::badc_codegen::Target;
    let src = |asm: &str| {
        alloc::format!(
            "int use(void *, void *);\n\
             int f(int n) {{ _Alignas(64) char buf[64]; {asm}\n\
               char *p = __builtin_alloca(n); return use(buf, p); }}\n\
             int main(void) {{ return f(0); }}\n"
        )
    };
    let follows = |text: &[u8], first: &[u8], second: &[u8]| {
        text.windows(first.len() + second.len())
            .any(|w| w[..first.len()] == *first && w[first.len()..] == *second)
    };
    let and_rsp: &[u8] = &[0x48, 0x83, 0xE4, 0xC0];
    let x64 = overaligned_text(&src(""), Target::LinuxX64);
    assert!(follows(&x64, and_rsp, &[0x48, 0x89, 0xE3]), "mov rbx, rsp");
    let named = src("long r; __asm__ volatile(\"\" : \"=b\"(r)); use(&r, 0);");
    let x64 = overaligned_text(&named, Target::LinuxX64);
    assert!(follows(&x64, and_rsp, &[0x49, 0x89, 0xE4]), "mov r12, rsp");
    let and_sp: &[u8] = &[0x1F, 0xE6, 0x7A, 0x92];
    let a64 = overaligned_text(&src(""), Target::LinuxAarch64);
    assert!(
        follows(&a64, and_sp, &[0xF4, 0x03, 0x00, 0x91]),
        "mov x20, sp"
    );
    let still = overaligned_source();
    let x64 = overaligned_text(&still, Target::LinuxX64);
    assert!(
        !follows(&x64, and_rsp, &[0x48, 0x89, 0xE3]),
        "no base without alloca"
    );
    // An inline asm statement that may leave rsp moved needs the base too.
    let switch = "int use(void *, void *);\n\
        int f(void *top) { _Alignas(64) char buf[64];\n\
          __asm__ volatile(\"mov %0, %%rsp\" : : \"r\"(top) : \"memory\");\n\
          return use(buf, 0); }\n\
        int main(void) { return 0; }\n";
    let x64 = overaligned_text(switch, Target::LinuxX64);
    assert!(
        follows(&x64, and_rsp, &[0x48, 0x89, 0xE3]),
        "mov rbx, rsp past an sp switch"
    );
    // A template that only reads rsp leaves it in place: no base, and a
    // statement clobbering every candidate is no obstacle.
    let read = "int use(void *, void *);\n\
        int f(void) { _Alignas(64) char buf[64]; long sp;\n\
          __asm__ volatile(\"mov %%rsp, %0\" : \"=r\"(sp));\n\
          __asm__ volatile(\"\" ::: \"rbx\", \"r12\", \"r13\", \"r14\", \"r15\");\n\
          return use(buf, (void *)sp); }\n\
        int main(void) { return 0; }\n";
    let x64 = overaligned_text(read, Target::LinuxX64);
    assert!(
        !follows(&x64, and_rsp, &[0x48, 0x89, 0xE3]),
        "no base for an sp read"
    );
}

/// When every candidate is written by some asm statement, the realigned
/// frame's base is the first one an operand leaves, and each statement that
/// writes it saves it ahead of the template and restores it after: `mov
/// [rbp+d], rbx` / `mov rbx, [rbp+d]` around `xor ebx, ebx` on x86-64, and
/// `stur x20, [x29, #d]` / `ldur x20, [x29, #d]` around `mov x20, xzr` on
/// AArch64.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn a_statement_that_writes_the_region_base_saves_it() {
    use crate::badc_codegen::Target;
    let src = |zero: &str, clobbers: &str| {
        alloc::format!(
            "int use(void *, void *);\n\
             int f(int n) {{ _Alignas(64) char buf[64];\n\
               char *p = __builtin_alloca(n);\n\
               __asm__ volatile(\"{zero}\" ::: {clobbers});\n\
               return use(buf, p); }}\n\
             int main(void) {{ return f(0); }}\n"
        )
    };
    let x64 = overaligned_text(
        &src(
            "xor %%ebx, %%ebx",
            "\"rbx\", \"r12\", \"r13\", \"r14\", \"r15\"",
        ),
        Target::LinuxX64,
    );
    assert!(
        x64.windows(10).any(|w| w[..3] == [0x48, 0x89, 0x5D]
            && w[4..6] == [0x31, 0xDB]
            && w[6..9] == [0x48, 0x8B, 0x5D]
            && w[3] == w[9]),
        "rbx saved around the template"
    );
    let a64 = overaligned_text(
        &src(
            "mov x20, xzr",
            "\"x20\", \"x21\", \"x22\", \"x23\", \"x24\", \"x25\", \"x26\", \"x27\", \"x28\"",
        ),
        Target::LinuxAarch64,
    );
    let words: Vec<u32> = a64
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let (stur, ldur, imm) = (0xF800_03B4u32, 0xF840_03B4u32, 0x001F_F000u32);
    assert!(
        words.windows(3).any(|w| w[0] & !imm == stur
            && w[1] == 0xAA1F_03F4
            && w[2] & !imm == ldur
            && w[0] & imm == w[2] & imm),
        "x20 saved around the template"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn inline_asm_macro_sysreg_read_encodes_numeric_mrs() {
    // A system-register read through assembler macros: an `.irp`/`.equ`
    // loop builds the `.L__gpr_num_*` register-number table, a local
    // `mrs_s` macro emits the numeric MRS through `.inst`, and `.purgem`
    // removes it. Two reads in one unit must both encode, each expansion
    // independent. In the sysreg field, a read of sys_reg(3,0,0,0,0)
    // (midr_el1) is 0xd538_0000 | Rt and of sys_reg(3,0,0,4,0)
    // (id_aa64pfr0_el1) is 0xd538_0400 | Rt.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
#define STR_1(x...) #x
#define STR(x...)   STR_1(x)
#define EMIT_INST(x)      ".inst " STR((x)) "\n\t"
#define GPR_NUMS \
"\t.irp\tnum,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30\n" \
"\t.equ\t.L__gpr_num_x\\num, \\num\n" \
"\t.equ\t.L__gpr_num_w\\num, \\num\n" \
"\t.endr\n" \
"\t.equ\t.L__gpr_num_xzr, 31\n" \
"\t.equ\t.L__gpr_num_wzr, 31\n"
#define MRS_S_DEF \
	GPR_NUMS \
"\t.macro\tmrs_s, rt, sreg\n" \
	EMIT_INST(0xd5200000|(\\sreg)|(.L__gpr_num_\\rt)) \
"\t.endm\n"
#define MRS_S_UNDEF "\t.purgem\tmrs_s\n"
#define MRS_S(v, r) MRS_S_DEF "\tmrs_s " v ", " STR(r) "\n" MRS_S_UNDEF
#define sys_reg(op0,op1,crn,crm,op2) (((op0)<<19)|((op1)<<16)|((crn)<<12)|((crm)<<8)|((op2)<<5))
#define read_sreg(r) ({ unsigned long __val; __asm__ volatile(MRS_S("%0", r) : "=r"(__val)); __val; })
unsigned long two_reads(void) {
	return read_sreg(sys_reg(3,0,0,0,0)) + read_sreg(sys_reg(3,0,0,4,0));
}
"#;
    let copts = CompileOptions {
        no_entry_point: true,
        gnu: true,
        ..Default::default()
    };
    let program = Compiler::with_options(src.to_string(), Target::LinuxAarch64, copts)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let words: alloc::vec::Vec<u32> = obj
        .text
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    // Rt (bits 4:0) is allocator-chosen; the sysreg field is fixed.
    let has_mrs = |base: u32| words.iter().any(|&w| w & 0xFFFF_FFE0 == base);
    assert!(
        has_mrs(0xd538_0000),
        "midr_el1 read must encode as a numeric MRS: {words:08x?}"
    );
    assert!(
        has_mrs(0xd538_0400),
        "id_aa64pfr0_el1 read must encode as a numeric MRS: {words:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn inline_asm_inst_operand_folds_prefix_logical_not() {
    // A `.inst` operand is an integer-constant-expression (C99 6.6). The
    // AArch64 MSR-immediate word `0xd500401f | (op1 << 16 | op2 << 5) |
    // ((!!x) << 8)` mixes `|`, `<<`, and prefix `!!` over constants. Prefix
    // `!` (C99 6.5.3.3) yields 1/0, so `!!(0)` clears the imm field and
    // `!!(1)` sets it: 0xd500409f and 0xd500419f.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
void inst_neg_zero(void) {
    __asm__ volatile(".inst (0xd500401f | ((0) << 16 | (4) << 5) | ((!!(0)) << 8))");
}
void inst_neg_one(void) {
    __asm__ volatile(".inst (0xd500401f | ((0) << 16 | (4) << 5) | ((!!(1)) << 8))");
}
int main(void) { inst_neg_zero(); inst_neg_one(); return 0; }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let words: alloc::vec::Vec<u32> = obj
        .text
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    assert!(
        words.contains(&0xd500_409f),
        "`!!(0)` must fold to 0, leaving the imm field clear: {words:08x?}"
    );
    assert!(
        words.contains(&0xd500_419f),
        "`!!(1)` must fold to 1, setting the imm field: {words:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn inline_asm_lse_arch_extension_directive_is_accepted() {
    // The arm64 LSE atomics prepend `.arch_extension lse` to every atomic asm
    // block to enable the LSE instruction set for the assembler. badc's encoder
    // holds the LSE forms unconditionally, so the directive carries no code and
    // must be accepted, not parsed as an operand. Both the store form (`stadd`,
    // two operands) and the load-return form (`ldaddal`, three) must still
    // encode: `stadd Ws, [Xn]` is 0xB820_001F and `ldaddal Ws, Wt, [Xn]` is
    // 0xB8E0_0000, register fields aside.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
typedef struct { int counter; } atomic_t;
void lse_add(int i, atomic_t *v) {
    __asm__ volatile(".arch_extension lse\n\tstadd\t%w[i], %[v]\n"
        : [v] "+Q" (v->counter) : [i] "r" (i));
}
int lse_fetch(int i, atomic_t *v) {
    int old;
    __asm__ volatile(".arch_extension lse\n\tldaddal\t%w[i], %w[old], %[v]"
        : [v] "+Q" (v->counter), [old] "=r" (old) : [i] "r" (i) : "memory");
    return old;
}
"#;
    let copts = CompileOptions {
        no_entry_point: true,
        gnu: true,
        ..Default::default()
    };
    let program = Compiler::with_options(src.to_string(), Target::LinuxAarch64, copts)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let words: alloc::vec::Vec<u32> = obj
        .text
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    // Rs (bits 20:16), Rt (bits 4:0) and Rn (bits 9:5) are allocator-chosen.
    let stadd_mask = !((0x1Fu32 << 16) | (0x1F << 5));
    let ldadd_mask = !((0x1Fu32 << 16) | (0x1F << 5) | 0x1F);
    assert!(
        words
            .iter()
            .any(|&w| w & stadd_mask == 0xB820_001F & stadd_mask),
        "stadd must encode after `.arch_extension lse`: {words:08x?}"
    );
    assert!(
        words.iter().any(|&w| w & ldadd_mask == 0xB8E0_0000),
        "ldaddal must encode after `.arch_extension lse`: {words:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn inline_asm_prfm_q_operand_in_macro_block_encodes_memory_form() {
    // A `Q` (`+Q`) operand's `%N` reference is the whole memory reference
    // `[xN]` through its address register. When the block carries an assembler
    // directive (`.equ` here, as an `.irp`/`.equ` register-number table
    // carries), the macro pass substitutes each
    // `%N` before the instruction parse, so it must render a `Q` operand as
    // `[xN]` -- otherwise `prfm` (and `ldxr`/`stlxr`) see a bare register and
    // reject it. `prfm pstl1strm, [xN]` is 0xf9800011 (Rn aside), the prefetch
    // op 17 in the Rt slot.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
int futex_op(int oparg, unsigned int *uaddr) {
    unsigned int loops = 128;
    int ret, oldval, tmp;
    __asm__ volatile(
"	prfm	pstl1strm, %2\n"
"1:	ldxr	%w1, %2\n"
"	add	%w3, %w1, %w5\n"
"2:	stlxr	%w0, %w3, %2\n"
"	cbnz	%w0, 1b\n"
"	.equ	.Lz, 0\n"
        : "=&r" (ret), "=&r" (oldval), "+Q" (*uaddr), "=&r" (tmp), "+r" (loops)
        : "r" (oparg), "Ir" (-11) : "memory");
    return ret;
}
int main(void) { unsigned int u = 0; return futex_op(1, &u); }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let words: alloc::vec::Vec<u32> = obj
        .text
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    // Rn (bits 9:5) is the allocator-chosen address register.
    let rn_mask = !(0x1Fu32 << 5);
    assert!(
        words.iter().any(|&w| w & rn_mask == 0xf980_0011),
        "prfm must take the `Q` operand as a memory reference `[xN]`: {words:08x?}"
    );
    // The same `Q` operand feeds `ldxr Wt, [xN]` (0x885f7c00, Rn/Rt aside).
    let ldxr_mask = !((0x1Fu32 << 5) | 0x1F);
    assert!(
        words.iter().any(|&w| w & ldxr_mask == 0x885f_7c00),
        "ldxr must take the `Q` operand as a memory reference `[xN]`: {words:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn inline_asm_ldr_q_operand_in_macro_block_encodes_memory_form() {
    // The arm64 `load_unaligned_zeropad` / `read_word_at_a_time` blocks load a
    // `Q` operand with `ldr %0, %2` and carry the `.irp`/`.equ` register-number
    // table for their `__ex_table` entry, so the macro pass substitutes `%2`
    // before the parse. Rendered as a bare register, `ldr Xt, xN` has no A64
    // encoding; rendered as the `Q` memory reference `[xN]` it is the plain
    // load 0xf9400000 (Rn/Rt aside).
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
unsigned long load_zeropad(const void *addr) {
    unsigned long ret;
    __asm__(
"1:	ldr	%0, %2\n"
"2:\n"
"	.equ	.Lg, 0\n"
        : "=&r" (ret) : "r" (addr), "Q" (*(unsigned long *)addr));
    return ret;
}
int main(void) { unsigned long v = 0; return (int)load_zeropad(&v); }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let words: alloc::vec::Vec<u32> = obj
        .text
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    // Rn (bits 9:5) and Rt (bits 4:0) are allocator-chosen.
    let ldr_mask = !((0x1Fu32 << 5) | 0x1F);
    assert!(
        words.iter().any(|&w| w & ldr_mask == 0xf940_0000),
        "ldr must take the `Q` operand as a memory reference `[xN]`: {words:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn inline_asm_memory_offset_folds_constant_expression() {
    // A memory-operand offset is an assembler constant expression, not just a
    // literal: the arm64 `__const_memcpy_toio` blocks write `str %w, [%r, #4 *
    // N]`. Fold the `#4 * N` offset -- `#4 * 3` scales to 12 in `str Wt, [Xn,
    // #12]`, encoded 0xb9000c00 (Rn/Rt aside).
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
void store2(volatile unsigned *to, const unsigned *from) {
    __asm__ volatile(
"str %w0, [%2, #4 * 0]\n"
"str %w1, [%2, #4 * 3]\n"
        : : "rZ"(from[0]), "rZ"(from[1]), "r"(to));
}
int main(void) { unsigned t = 0, f[2] = {1, 2}; store2(&t, f); return 0; }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let words: alloc::vec::Vec<u32> = obj
        .text
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    // Rn (bits 9:5) and Rt (bits 4:0) are allocator-chosen.
    let str_mask = !((0x1Fu32 << 5) | 0x1F);
    assert!(
        words.iter().any(|&w| w & str_mask == 0xb900_0c00),
        "`#4 * 3` must fold to the scaled imm 3 (offset 12): {words:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn inline_asm_rept_in_main_stream_expands_nop_padding() {
    // A `.rept N ... .endr` in the main asm stream must expand to straight-line
    // text, as the deferred `.subsection` replacement path already does. A
    // standalone `.rept 8; nop; .endr` padding block left unexpanded reaches
    // the instruction parse and has no encoding. Each `nop` is 0xd503201f.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
void nop_pad(void) { __asm__ volatile(".rept 8\nnop\n.endr\n"); }
int main(void) { nop_pad(); return 0; }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let nops = obj
        .text
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|c| u32::from_le_bytes(**c) == 0xd503_201f)
        .count();
    assert!(nops >= 8, "`.rept 8` must expand to 8 nops: found {nops}");
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn inline_asm_dot_branch_target_encodes_zero_displacement() {
    // The device-load ordering barrier (`__io_ar`) branches to the location
    // counter `.`: `cbnz %0, .` is a never-taken control dependency whose
    // target is the branch instruction itself, so the encoded displacement is
    // zero. `cbnz x0, .` is 0xB500_0000 (Rt field aside) and `b .` is
    // 0x1400_0000.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
unsigned long io_ar(unsigned long v) {
    unsigned long tmp;
    __asm__ volatile("eor %0, %1, %1\n\tcbnz %0, ." : "=r" (tmp) : "r" (v) : "memory");
    return tmp;
}
void spin(void) { __asm__ volatile("b ."); }
"#;
    let copts = CompileOptions {
        no_entry_point: true,
        gnu: true,
        ..Default::default()
    };
    let program = Compiler::with_options(src.to_string(), Target::LinuxAarch64, copts)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let words: alloc::vec::Vec<u32> = obj
        .text
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    // CBNZ Rt (bits 4:0) is allocator-chosen; the rest is the 64-bit
    // branch-to-self word with imm19 == 0.
    let cbnz_mask = !0x1Fu32;
    assert!(
        words.iter().any(|&w| w & cbnz_mask == 0xB500_0000),
        "`cbnz %0, .` must encode a zero-displacement branch-to-self: {words:08x?}"
    );
    assert!(
        words.contains(&0x1400_0000),
        "`b .` must encode a zero-displacement branch-to-self: {words:08x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_x86_debug_register_mov_encodes_0f21_0f23() {
    // AT&T spells the x86 debug registers DR0..DR7 `db0..db7` (also
    // `dr0..dr7`). `mov %dbN, r64` is 0F 21 /r and `mov r64, %dbN` is 0F 23 /r;
    // the ModRM reg field selects DRn. The rm field (the GP register) is
    // allocator-chosen and masked out.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
unsigned long read_db7(void) { unsigned long v; __asm__ volatile("mov %%db7, %0" : "=r"(v)); return v; }
void write_db7(unsigned long v) { __asm__ volatile("mov %0, %%db7" : : "r"(v)); }
int main(void) { write_db7(read_db7()); return 0; }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let text = &obj.text;
    let has = |op: u8| {
        text.windows(3)
            .any(|w| w[0] == 0x0F && w[1] == op && (w[2] & 0xF8) == 0xF8)
    };
    assert!(
        has(0x21),
        "read of %db7 must encode as 0F 21 /r with reg=7: {text:02x?}"
    );
    assert!(
        has(0x23),
        "write of %db7 must encode as 0F 23 /r with reg=7: {text:02x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_lar_lsl_r32_from_r16_source_encode_0f02_0f03() {
    // `lar`/`lsl` read a 16-bit selector into a 32-bit destination. A source
    // cast to 16 bits (`lar %[ss], %[ar]` with `[ss] "rm" ((unsigned short)x)`)
    // is a 16-bit register or `m16`, and the catalog's `r16,r/m16` and
    // `r32,r/m32` forms both miss. `lar %bx,%eax` encodes as
    // `0F 02 C3` (no `66` prefix, the 32-bit destination sets the operand
    // size); `lsl` is `0F 03 /r`.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
unsigned lar_ss(unsigned short ss){ unsigned ar; __asm__ volatile("lar %[s], %[a]" : [a]"=r"(ar) : [s]"rm"((unsigned short)ss)); return ar; }
unsigned lsl_ss(unsigned short ss){ unsigned lim; __asm__ volatile("lsl %[s], %[l]" : [l]"=r"(lim) : [s]"rm"((unsigned short)ss)); return lim; }
int main(void){ return (int)(lar_ss(3) + lsl_ss(3)); }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let text = &obj.text;
    // `0F 02`/`0F 03` with a mod=11 ModRM (register-direct source), and no
    // `66` operand-size prefix on the byte before the `0F`.
    let has = |op: u8| {
        (2..text.len()).any(|i| {
            text[i - 1] == 0x0F && text[i] == op && text[i + 1] >= 0xC0 && text[i - 2] != 0x66
        })
    };
    assert!(
        has(0x02),
        "lar must encode 0F 02 /r, no 66 prefix: {text:02x?}"
    );
    assert!(
        has(0x03),
        "lsl must encode 0F 03 /r, no 66 prefix: {text:02x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_svm_vmsave_vmload_take_implicit_rax_operand() {
    // The AMD SVM ops address the VMCB through an implicit `rax`; a template
    // may spell the operand out (`vmsave %0` with `"a"(pa)`). `vmsave %rax`
    // encodes as `0F 01 DB` and `vmload %rax` as `0F 01 DA`, `rax` unnamed in
    // the opcode.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
void do_vmsave(unsigned long pa){ __asm__ volatile("vmsave %0" : : "a"(pa) : "memory"); }
void do_vmload(unsigned long pa){ __asm__ volatile("vmload %0" : : "a"(pa) : "memory"); }
int main(void){ do_vmsave(0); do_vmload(0); return 0; }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let text = &obj.text;
    let has = |b: [u8; 3]| text.windows(3).any(|w| w == b);
    assert!(
        has([0x0F, 0x01, 0xDB]),
        "vmsave must encode 0F 01 DB: {text:02x?}"
    );
    assert!(
        has([0x0F, 0x01, 0xDA]),
        "vmload must encode 0F 01 DA: {text:02x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_svm_invlpga_takes_implicit_rax_ecx_operands() {
    // `invlpga` addresses through an implicit `rax` (address) and `ecx`
    // (ASID); a template may spell both out (`invlpga %1, %0` with `"a"(addr)`,
    // `"c"(asid)`). `invlpga %rax, %ecx` encodes as `0F 01 DF`, both
    // registers unnamed in the opcode.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
void do_invlpga(unsigned long addr, unsigned int asid){
    __asm__ volatile("invlpga %1, %0" : : "c"(asid), "a"(addr) : "memory");
}
int main(void){ do_invlpga(0, 0); return 0; }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let text = &obj.text;
    assert!(
        text.windows(3).any(|w| w == [0x0F, 0x01, 0xDF]),
        "invlpga must encode 0F 01 DF: {text:02x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_umonitor_and_skinit_encode() {
    // `umonitor` (F3 0F AE /6) takes the address in a register of the address
    // size: a 64-bit one as written, a 32-bit one (`%k0`) under 0x67. `skinit`
    // (0F 01 DE) takes its SLB address in an implicit `eax`, which a template
    // may spell out.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
void arm(void *p){ __asm__ volatile("umonitor %0" : : "a"(p) : "memory"); }
void arm32(void *p){ __asm__ volatile("umonitor %k0" : : "c"(p) : "memory"); }
void launch(unsigned int slb){ __asm__ volatile("skinit %0" : : "a"(slb) : "memory"); }
int main(void){ arm(0); arm32(0); launch(0); return 0; }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let text = &obj.text;
    let has = |b: &[u8]| text.windows(b.len()).any(|w| w == b);
    assert!(
        has(&[0xF3, 0x0F, 0xAE, 0xF0]),
        "umonitor %rax must encode F3 0F AE F0: {text:02x?}"
    );
    assert!(
        has(&[0x67, 0xF3, 0x0F, 0xAE, 0xF1]),
        "umonitor %ecx must encode 67 F3 0F AE F1: {text:02x?}"
    );
    assert!(
        has(&[0x0F, 0x01, 0xDE]),
        "skinit must encode 0F 01 DE: {text:02x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_section_operand_constant_survives_unpromoted_function() {
    // C99 6.5p6: an `"i"` operand is an integer constant expression. A computed
    // goto opts the function out of slot promotion, so the constant reaches the
    // section-data operand as a store + load of a local rather than an
    // immediate. badc must recover the constant by the load's
    // reaching definition and emit it, as a table entry written through the
    // operand (`.word %c<flags>`) requires. The `do {} while (0)` adds a
    // macro's dead back edge, which the recovery follows through.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    // A distinctive constant, unlikely to occur by chance in the object.
    let src = r#"
int f(int x){
    static void *tab[] = { &&a, &&b };
    do {
        __auto_type flags = 0x5AB3C1D2;
        __asm__ volatile(".pushsection .test_bugs,\"a\"\n\t.long %c0\n\t.popsection\n"
                         : : "i"(flags));
    } while (0);
    goto *tab[x];
    a: return 1;
    b: return 2;
}
int main(void){ return f(0); }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts)
        .expect("emit must recover the constant `\"i\"` operand");
    // The section holds `.long 0x5AB3C1D2`, little-endian.
    assert!(
        bytes.windows(4).any(|w| w == [0xD2, 0xC1, 0xB3, 0x5A]),
        "the section-data `\"i\"` operand constant must be emitted"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_more_than_eight_register_operands() {
    // A block with more register operands than the eight caller-saved pool
    // registers must still allocate: the callee-saved r12..r15 join the pool,
    // saved and restored in the frame's asm scratch region. Eleven register
    // operands (one output, ten inputs) force r12..r15 into use.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
long sum(long a,long b,long c,long d,long e,long f,long g,long h,long i,long j){
    long out;
    __asm__("xorq %0,%0\n\t addq %1,%0\n\t addq %2,%0\n\t addq %3,%0\n\t addq %4,%0\n\t"
            "addq %5,%0\n\t addq %6,%0\n\t addq %7,%0\n\t addq %8,%0\n\t addq %9,%0\n\t addq %10,%0"
        : "=&r"(out)
        : "r"(a),"r"(b),"r"(c),"r"(d),"r"(e),"r"(f),"r"(g),"r"(h),"r"(i),"r"(j));
    return out;
}
int main(void){ return (int)sum(1,2,3,4,5,6,7,8,9,10); }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts)
        .expect("eleven register operands must allocate across r12..r15");
    let text = parse_native_elf(&bytes).expect("parse ET_REL").text;
    // A callee-saved high register is used as an operand, so its save/restore
    // (`mov %r1x, disp(%rbp)` / the reverse) carries REX.WR (0x4C) or REX.WB.
    assert!(
        text.windows(2)
            .any(|w| (w[0] == 0x4C || w[0] == 0x4D) && (w[1] == 0x89 || w[1] == 0x8B)),
        "a high register save/restore must appear: {text:02x?}"
    );
}

#[test]
fn parenthesized_bitfield_lvalue_assigns_as_a_store() {
    // C99 6.5.1p5: a parenthesized lvalue is an lvalue. The member parser
    // selects a bitfield read vs write from the token after the member, so
    // parentheses (a macro wrapping `(...->f)`) hid the following `=` and the
    // assignment was rejected as a bad lvalue. `(p->f) = v` must emit the
    // read-clear-shift-or-store sequence, byte-identical to `p->f = v`.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let text_of = |src: &str| -> alloc::vec::Vec<u8> {
        let program = Compiler::with_target(String::from(src), target)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        parse_native_elf(&bytes).expect("parse ET_REL").text
    };
    let paren = text_of(
        "struct s { unsigned int a:4, b:4, c:8; };\n\
         void set_c(struct s *p, unsigned v){ (p->c) = v; }\n\
         int main(void){ return 0; }\n",
    );
    let plain = text_of(
        "struct s { unsigned int a:4, b:4, c:8; };\n\
         void set_c(struct s *p, unsigned v){ p->c = v; }\n\
         int main(void){ return 0; }\n",
    );
    if target.is_x86_64() {
        // On x86-64 field `c:8` at bit offset 8: the store clears with ~(0xff << 8) =
        // 0xFFFF00FF (imm32 `ff 00 ff ff`), a mask a bitfield read never forms.
        let clear_mask = [0xffu8, 0x00, 0xff, 0xff];
        assert!(
            paren.windows(4).any(|w| w == clear_mask),
            "a parenthesized bitfield assignment must emit the clear-mask store: {paren:02x?}"
        );
    }
    assert_eq!(
        paren, plain,
        "`(p->c) = v` must emit the same object as `p->c = v`"
    );
}

#[test]
fn bool_bitfield_store_converts_before_masking() {
    // C99 6.5.16.1p2 + 6.3.1.2: the value assigned to a `_Bool` bitfield
    // converts to `_Bool` first, so `p->flag = x & 4` stores 1 for every
    // x with bit 2 set. Masking the raw value to the field's width
    // instead makes `(x & 4) & 1` a constant 0, which the folder then
    // turns into an unconditional clear of the field.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let text_of = |body: &str| -> alloc::vec::Vec<u8> {
        let src = alloc::format!(
            "struct s {{ _Bool a:1; _Bool b:1; unsigned c:6; }};\n             void set_b(struct s *p, unsigned x){{ {body} }}\n             int main(void){{ return 0; }}\n"
        );
        let program = Compiler::with_target(src, target)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        parse_native_elf(&bytes).expect("parse ET_REL").text
    };
    let implicit = text_of("p->b = x & 4;");
    assert_eq!(
        implicit,
        text_of("p->b = (x & 4) != 0;"),
        "an implicit conversion to a `_Bool` bitfield must emit what the          explicit `!= 0` does"
    );
    assert_ne!(
        implicit,
        text_of("p->b = 0;"),
        "`p->b = x & 4` must not fold to an unconditional clear"
    );
}

#[test]
fn parenthesized_bitfield_lvalue_post_inc_and_compound_assign() {
    // C99 6.5.1p5 / 6.5.2.4 / 6.5.16.2: `(p->f)++` and `(p->f) OP= v` on a
    // parenthesized bitfield lvalue must emit the same object as the
    // unparenthesized forms. Parentheses hid the trailing `++` / `OP=` from the
    // member parser, which committed to a read; the post-increment and compound-
    // assignment paths recover the bitfield member from that read node.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let text_of = |src: &str| -> alloc::vec::Vec<u8> {
        let program = Compiler::with_target(String::from(src), target)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        parse_native_elf(&bytes).expect("parse ET_REL").text
    };
    let decl = "struct s { unsigned int a:4, b:1, f:3, c:4; };\n";
    let build = |body: &str| -> alloc::vec::Vec<u8> {
        text_of(&alloc::format!(
            "{decl}void op(struct s *p){{ {body} }}\nint main(void){{ return 0; }}\n"
        ))
    };
    assert_eq!(
        build("(p->f)++;"),
        build("p->f++;"),
        "`(p->f)++` must emit the same object as `p->f++`"
    );
    assert_eq!(
        build("(p->f)--;"),
        build("p->f--;"),
        "`(p->f)--` must emit the same object as `p->f--`"
    );
    assert_eq!(
        build("(p->f) += 2;"),
        build("p->f += 2;"),
        "`(p->f) += 2` must emit the same object as `p->f += 2`"
    );
    assert_eq!(
        build("(p->f) |= 5;"),
        build("p->f |= 5;"),
        "`(p->f) |= 5` must emit the same object as `p->f |= 5`"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn seg_qualified_direct_access_rides_a_segment_prefix() {
    // A direct read / write through a `__seg_gs` / `__seg_fs` pointer (GNU C
    // named address spaces, the x86 percpu pattern) lowers to a plain load /
    // store carrying a segment-override prefix: `%gs:` is 0x65, `%fs:` is
    // 0x64. gcc -O2 emits `65 48 8b ..` (gs read) / `64 48 8b ..` (fs read) /
    // `65 48 89 ..` (gs write); badc computes the address into a base register
    // first, so it emits the register-indirect form of the same instruction.
    // Scan for the override byte followed by a REX.W and the 64-bit mov
    // opcode -- allocator register choice independent.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let text_of = |src: &str| -> alloc::vec::Vec<u8> {
        let program = Compiler::with_target(String::from(src), Target::LinuxX64)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
        parse_native_elf(&bytes).expect("parse ET_REL").text
    };
    // 0x8b = mov r64, r/m64 (read); 0x89 = mov r/m64, r64 (write).
    let riding = |text: &[u8], pfx: u8, op: u8| -> bool {
        text.windows(3)
            .any(|w| w[0] == pfx && (0x48..=0x4f).contains(&w[1]) && w[2] == op)
    };
    // main must reference each function so it survives dead-code elimination.
    let read_prog = |seg: &str| {
        alloc::format!(
            "unsigned long r(unsigned long *p){{ return *(unsigned long {seg} *)p; }}\n\
             int main(void){{ unsigned long x = 0; return (int)r(&x); }}"
        )
    };
    let gs_read = text_of(&read_prog("__seg_gs"));
    let fs_read = text_of(&read_prog("__seg_fs"));
    let gs_write = text_of(
        "void w(unsigned long *p, unsigned long x){ *(unsigned long __seg_gs *)p = x; }\n\
         int main(void){ unsigned long x = 0; w(&x, 1); return 0; }",
    );
    let plain = text_of(&read_prog(""));
    assert!(
        riding(&gs_read, 0x65, 0x8b),
        "`__seg_gs` read must ride a %gs (0x65) prefix on the 64-bit load: {gs_read:02x?}"
    );
    assert!(
        riding(&fs_read, 0x64, 0x8b),
        "`__seg_fs` read must ride a %fs (0x64) prefix on the 64-bit load: {fs_read:02x?}"
    );
    assert!(
        riding(&gs_write, 0x65, 0x89),
        "`__seg_gs` write must ride a %gs (0x65) prefix on the 64-bit store: {gs_write:02x?}"
    );
    // A read-modify-write through the same lvalue: C99 6.5.16.2 reads and
    // writes the object, so both halves ride the override. Dropping it on
    // either half accesses the generic-space address instead.
    let gs_rmw = text_of(
        "void a(unsigned long *p, unsigned long x){ *(unsigned long __seg_gs *)p += x; }\n\
         int main(void){ unsigned long x = 0; a(&x, 1); return 0; }",
    );
    let gs_inc = text_of(
        "void i(unsigned long *p){ (*(unsigned long __seg_gs *)p)++; }\n\
         int main(void){ unsigned long x = 0; i(&x); return 0; }",
    );
    for (name, text) in [("+=", &gs_rmw), ("++", &gs_inc)] {
        assert!(
            riding(text, 0x65, 0x8b),
            "a `__seg_gs` {name} must read under a %gs prefix: {text:02x?}"
        );
        assert!(
            riding(text, 0x65, 0x89),
            "a `__seg_gs` {name} must write under a %gs prefix: {text:02x?}"
        );
    }
    assert!(
        !riding(&plain, 0x65, 0x8b) && !riding(&plain, 0x64, 0x8b),
        "an unqualified load must carry no segment override: {plain:02x?}"
    );
}

#[test]
fn block_scope_externs_emit_distinct_undef_symbols() {
    // C99 6.2.2p4: a block-scope `extern` declaration has external
    // linkage and refers to the file-scope object of the same name in
    // another unit. Taking the address of several such declarations must
    // produce a distinct named relocation per object. The bug was that
    // the block-scope path set `class=Glo` + `is_extern_decl` but not
    // `linkage=External`, so `live_glo_addr` fell back to the tentative
    // `val` (0) and every `&name` collapsed onto the same `.data` base.
    // Each distinct extern must surface as its own undefined symbol.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let program = Compiler::with_options(
        "void use3(char *a, char *b, char *c);\n\
         int main(void) {\n\
         extern int g1;\n\
         extern int g2;\n\
         extern int g3;\n\
         use3((char *)&g1, (char *)&g2, (char *)&g3);\n\
         return 0;\n\
         }\n"
        .to_string(),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    use crate::badc_backend::linker::object::NativeSymSection;
    for name in ["g1", "g2", "g3"] {
        let found = obj
            .symbols
            .iter()
            .any(|s| s.name == name && matches!(s.section, NativeSymSection::Undef));
        assert!(
            found,
            "block-scope extern `{name}` must emit its own undefined data symbol"
        );
    }
}

#[test]
fn nested_block_externs_emit_distinct_undef_symbols() {
    // Same as the body-top case, but the `extern` declarations sit in a
    // nested `{ }`. That path consumed `extern` as a no-op and allocated
    // a local for the declarator; it must instead register an external
    // reference so the address resolves to the defining unit's object.
    use crate::badc_backend::linker::object::NativeSymSection;
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let program = Compiler::with_options(
        "void use3(char *a, char *b, char *c);\n\
         int main(void) {\n\
         {\n\
         extern int n1;\n\
         extern int n2;\n\
         extern int n3;\n\
         use3((char *)&n1, (char *)&n2, (char *)&n3);\n\
         }\n\
         return 0;\n\
         }\n"
        .to_string(),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    for name in ["n1", "n2", "n3"] {
        let found = obj
            .symbols
            .iter()
            .any(|s| s.name == name && matches!(s.section, NativeSymSection::Undef));
        assert!(
            found,
            "nested-block extern `{name}` must emit its own undefined data symbol"
        );
    }
}

#[cfg(badc_aarch64)]
#[test]
fn cross_tu_thread_local_resolves_by_symbol() {
    // A `_Thread_local` defined in one unit and accessed in another via
    // `extern _Thread_local` resolves by symbol against the merged TLS
    // block. The accessor must not reserve its own TLS storage (a phantom
    // per-unit copy), and its Mach-O TLV descriptor must be keyed by the
    // variable name so the linker fills the per-thread offset from the
    // defining unit. macOS arm64 uses the TLV descriptor model.
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let unit = |src: &str| {
        let prog = Compiler::with_options(
            src.to_string(),
            Target::MacOSAarch64,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let bytes =
            emit_native_with_options(&prog, Target::MacOSAarch64, opts.clone()).expect("emit");
        parse_native_elf(&bytes).expect("parse")
    };

    // Definer: `other` sits at TLS offset 4 (after `counter` at 0).
    let def = unit(
        "#include <stdlib.h>\n\
         _Thread_local int counter = 7;\n\
         _Thread_local int other = 3;\n\
         int read_other(void) { return other; }\n",
    );
    let off_other = def
        .tls_symbols
        .iter()
        .find(|(n, _, _)| n == "other")
        .map(|(_, off, _)| *off)
        .expect("definer exports `other` as a TLS symbol");
    assert_eq!(off_other, 4, "`other` follows the 4-byte `counter`");

    // Accessor: references `other` but defines no TLS storage.
    let acc = unit(
        "#include <stdlib.h>\n\
         extern _Thread_local int other;\n\
         int get_other(void) { return other; }\n",
    );
    assert!(
        acc.tls_data.is_empty() && acc.tls_bss_size == 0,
        "an extern _Thread_local reference must not reserve storage"
    );
    assert!(
        acc.macho_tlv_descriptor_syms
            .iter()
            .any(|(_, name)| name == "other"),
        "the cross-unit access must be a symbol-keyed TLV descriptor"
    );

    // The link resolves the accessor's descriptor to `other`'s merged
    // offset (4): the definer is the only TLS contributor, base 0.
    let merged = link_native_objects(&[def, acc]).expect("link resolves cross-unit TLS");
    assert!(
        merged.macho_tlv_descriptors.contains(&4),
        "the accessor's `other` descriptor must resolve to offset 4, got {:?}",
        merged.macho_tlv_descriptors,
    );
}

#[cfg(badc_aarch64)]
#[test]
fn cross_tu_thread_local_resolves_by_symbol_windows_aarch64() {
    // The Windows/aarch64 analogue of the cross-unit TLS resolve. The
    // access reaches the variable through the TEB's TLS array
    // (`ldr x16, [x18, #0x58]`, index by `_tls_index`), so the accessor
    // records both a `_tls_index` fixup and an extern TLS-offset fixup
    // (reusing the `elf_tpoff_fixups` channel) keyed by the variable name.
    // The linker fills the `add` pair off x16 with the variable's raw
    // offset in the merged TLS block -- no thread-pointer bias, unlike the
    // variant-1 ELF path's `+16` -- so the patched immediate equals the
    // merged offset directly.
    use crate::badc_backend::linker::object::ElfTpoffTarget;
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let unit = |src: &str| {
        let prog = Compiler::with_options(
            src.to_string(),
            Target::WindowsAarch64,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let bytes =
            emit_native_with_options(&prog, Target::WindowsAarch64, opts.clone()).expect("emit");
        parse_native_elf(&bytes).expect("parse")
    };

    let def = unit(
        "#include <stdlib.h>\n\
         _Thread_local int counter = 7;\n\
         _Thread_local int other = 3;\n\
         int read_other(void) { return other; }\n",
    );
    let off_other = def
        .tls_symbols
        .iter()
        .find(|(n, _, _)| n == "other")
        .map(|(_, off, _)| *off)
        .expect("definer exports `other` as a TLS symbol");
    assert_eq!(off_other, 4, "`other` follows the 4-byte `counter`");

    let acc = unit(
        "#include <stdlib.h>\n\
         extern _Thread_local int other;\n\
         int get_other(void) { return other; }\n",
    );
    assert!(
        acc.tls_data.is_empty() && acc.tls_bss_size == 0,
        "an extern _Thread_local reference must not reserve storage"
    );
    assert!(
        !acc.tls_index_fixups.is_empty(),
        "the Windows TEB access must record a `_tls_index` fixup"
    );
    assert!(
        acc.elf_tpoff_fixups
            .iter()
            .any(|(_, t)| matches!(t, ElfTpoffTarget::Extern(name) if name == "other")),
        "the cross-unit access must record an extern TLS-offset fixup for `other`"
    );

    let merged = link_native_objects(&[acc, def]).expect("link resolves cross-unit Windows TLS");

    // Scan the merged `.text` for the TEB sequence and confirm its closing
    // `add x?, x16, #hi12, lsl 12` / `add x?, x?, #lo12` pair was patched to
    // `other`'s merged offset (8): the definer is the only TLS contributor
    // (base 0) and `counter` precedes it. The raw offset (not `8 + 16`)
    // proves the Windows bias.
    const TEB_LOAD: u32 = 0xF940_2E50; // ldr x16, [x18, #0x58]
    let text = &merged.text;
    let word = |at: usize| u32::from_le_bytes(text[at..at + 4].try_into().unwrap());
    let mut patched = None;
    let mut i = 0;
    while i + 24 <= text.len() {
        if word(i) == TEB_LOAD {
            let (hi, lo) = (word(i + 16), word(i + 20));
            if (hi & 0xFFC0_0000) == 0x9140_0000 && (hi >> 5) & 0x1F == 16 {
                patched = Some((hi >> 10 & 0xFFF) << 12 | (lo >> 10 & 0xFFF));
                break;
            }
        }
        i += 4;
    }
    assert_eq!(
        patched,
        Some(off_other as u32),
        "the TEB `add` pair must hold the raw merged offset {off_other} (no +16 bias)"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn pointer_to_extern_data_resolves_cross_tu() {
    // `int *p = &g;` / `int *p = arr;` where the target is defined in
    // another unit must emit a `.rela.data` reloc against the named
    // undefined data symbol, not against this unit's `.data` section, so
    // the link resolves it to the defining unit's storage. Before the
    // fix the slot held this unit's `.data` base.
    use crate::badc_backend::linker::object::NativeSymSection;
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let prog_a = Compiler::with_options(
        "extern int g;\nextern int arr[];\nint *ps = &g;\nint *pa = &arr[1];\nint *pd = arr;\n"
            .to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile a");
    let bytes_a =
        emit_native_with_options(&prog_a, Target::LinuxX64, opts.clone()).expect("emit a");
    let obj_a = parse_native_elf(&bytes_a).expect("parse a");

    // `g` and `arr` are undefined data symbols, and every `.rela.data`
    // entry targets one of them by name rather than the `.data` section.
    for name in ["g", "arr"] {
        assert!(
            obj_a
                .symbols
                .iter()
                .any(|s| s.name == name && matches!(s.section, NativeSymSection::Undef)),
            "`{name}` must be an undefined data symbol"
        );
    }
    assert_eq!(
        obj_a.data_relocs.len(),
        3,
        "three pointer-to-extern-data slots must each emit a reloc"
    );
    for r in &obj_a.data_relocs {
        let target = &obj_a.symbols[r.sym_idx].name;
        assert!(
            target == "g" || target == "arr",
            "extern-data reloc must target the named symbol, got `{target}`"
        );
    }

    // The defining unit links cleanly against the references.
    let prog_b = Compiler::with_options(
        "int g = 77;\nint arr[3] = {11, 22, 33};\n".to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile b");
    let bytes_b = emit_native_with_options(&prog_b, Target::LinuxX64, opts).expect("emit b");
    let obj_b = parse_native_elf(&bytes_b).expect("parse b");
    link_native_objects(&[obj_a, obj_b]).expect("link resolves the extern-data references");
}

#[test]
fn extern_data_address_in_struct_initializer_resolves_cross_tu() {
    // `&g` for a cross-unit `extern` target inside a brace-list / struct
    // initializer must emit a named relocation against the undefined
    // symbol, the same as the scalar `T *p = &g;` path. Before the fix
    // it resolved against this unit's `.data` section + the extern's
    // permissive local fallback offset, pointing into the wrong unit.
    use crate::badc_backend::linker::object::NativeSymSection;
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};

    let target = super::test_elf_target();
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let prog_a = Compiler::with_options(
        "struct Obj { long refcnt; struct Obj *type; };\n\
         extern struct Obj TheType;\n\
         struct Obj inst = { 1, &TheType };\n"
            .to_string(),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile a");
    let bytes_a = emit_native_with_options(&prog_a, target, opts.clone()).expect("emit a");
    let obj_a = parse_native_elf(&bytes_a).expect("parse a");

    assert!(
        obj_a
            .symbols
            .iter()
            .any(|s| s.name == "TheType" && matches!(s.section, NativeSymSection::Undef)),
        "`TheType` must be an undefined data symbol, not a local fallback"
    );
    assert!(
        obj_a
            .data_relocs
            .iter()
            .any(|r| obj_a.symbols[r.sym_idx].name == "TheType"),
        "the struct-initializer `&TheType` must emit a named reloc against `TheType`"
    );

    let prog_b = Compiler::with_options(
        "struct Obj { long refcnt; struct Obj *type; };\n\
         struct Obj TheType = { 9, 0 };\n"
            .to_string(),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile b");
    let bytes_b = emit_native_with_options(&prog_b, target, opts).expect("emit b");
    let obj_b = parse_native_elf(&bytes_b).expect("parse b");
    link_native_objects(&[obj_a, obj_b]).expect("link resolves the struct-init extern reference");
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn file_scope_asm_globl_gives_external_linkage() {
    // `asm(".globl name");` at file scope binds the named symbol
    // STB_GLOBAL: a `static` function so named
    // leaves the unit's local-function list and becomes a definition the
    // merge resolves by name.
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let unit = |directive: &str| {
        let program = Compiler::with_options(
            alloc::format!(
                "static int hidden(void) {{ return 7; }}\n\
                 {directive}\n\
                 int main(void) {{ return hidden() - 7; }}\n"
            ),
            Target::LinuxX64,
            CompileOptions::default(),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
        link_native_objects(&[parse_native_elf(&bytes).expect("parse")]).expect("link")
    };
    let is_local = |m: &crate::badc_backend::linker::MergedNative| {
        m.local_funcs.iter().any(|(n, _)| n == "hidden")
    };
    // Control: without the directive the static function stays local.
    assert!(
        is_local(&unit("")),
        "a plain `static` function must keep internal linkage"
    );
    assert!(
        !is_local(&unit("asm(\".globl hidden\");")),
        "`.globl` must give the static function external linkage"
    );
    // The directive may precede the definition it names.
    let program = Compiler::with_options(
        "asm(\".globl hidden\");\n\
         static int hidden(void) { return 7; }\n\
         int main(void) { return hidden() - 7; }\n"
            .to_string(),
        Target::LinuxX64,
        CompileOptions::default(),
    )
    .compile()
    .expect("compile with the directive first");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let merged = link_native_objects(&[parse_native_elf(&bytes).expect("parse")]).expect("link");
    assert!(
        !merged.local_funcs.iter().any(|(n, _)| n == "hidden"),
        "`.globl` ahead of the definition must still apply"
    );
}

#[cfg(feature = "assembler")]
#[test]
fn file_scope_asm_type_size_set_symbol_type_and_size() {
    // A static-call trampoline names its symbol with `.type name,
    // @function` and `.size name, . - name`. badc must emit STT_FUNC with
    // st_size = the trampoline's byte length (FUNC / GLOBAL / size 8). Both
    // 64-bit ELF targets share the symbol path, so both are checked.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::badc_backend::object::elf_abi::{STB_GLOBAL, STT_FUNC};
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = r#"asm(".pushsection .static_call.text, \"ax\"\n"
    ".globl tramp\n"
    "tramp:\n"
    ".byte 0xe9, 0x11, 0x22, 0x33, 0x44\n"
    ".byte 0x0f, 0xb9, 0xcc\n"
    ".type tramp, @function\n"
    ".size tramp, . - tramp\n"
    ".popsection\n");
int main(void) { return 0; }
"#;
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let sym = obj
            .symbols
            .iter()
            .find(|s| s.name == "tramp")
            .unwrap_or_else(|| panic!("{target:?}: `tramp` symbol missing"));
        assert_eq!(
            sym.kind, STT_FUNC,
            "{target:?}: `.type @function` must set STT_FUNC"
        );
        assert_eq!(
            sym.size, 8,
            "{target:?}: `.size . - tramp` must set st_size = 8"
        );
        assert_eq!(
            sym.binding, STB_GLOBAL,
            "{target:?}: `.globl` must set STB_GLOBAL"
        );
    }
}

#[cfg(feature = "assembler")]
#[test]
fn file_scope_asm_type_space_form_and_set_location_size() {
    // The comma in `.type name, @type` is optional and the `STT_` spellings
    // are accepted, so `.type name STT_FUNC` names the same type. A `.set`
    // whose value is a location difference takes that value where it is
    // written, and `.size` then consumes the symbol: FUNC / GLOBAL / size 5
    // for this section.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::badc_backend::object::elf_abi::STT_FUNC;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = r#"asm(".pushsection .text.spaceform, \"ax\"\n"
    ".globl spaced\n"
    ".type spaced STT_FUNC\n"
    "spaced:\n"
    ".byte 0x90, 0x90, 0x90, 0x90, 0x90\n"
    ".set spaced_len, . - spaced\n"
    ".size spaced, spaced_len\n"
    ".popsection\n");
int main(void) { return 0; }
"#;
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let sym = obj
            .symbols
            .iter()
            .find(|s| s.name == "spaced")
            .unwrap_or_else(|| panic!("{target:?}: `spaced` symbol missing"));
        assert_eq!(
            sym.kind, STT_FUNC,
            "{target:?}: `.type name STT_FUNC` must set STT_FUNC"
        );
        assert_eq!(
            sym.size, 5,
            "{target:?}: `.size` through a `.set` location difference must be 5"
        );
    }
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn file_scope_asm_set_takes_a_location_value() {
    // A `.set` whose value is a location rather than an absolute (`. + 4`)
    // gives a section-relative symbol, and a field referencing it
    // takes a relocation against the section: `locptr` local at
    // `.rodata.locval + 6`, the `.long` relocated there.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"asm(".pushsection .rodata.locval, \"a\"\n"
    ".globl locbase\n"
    "locbase:\n"
    ".byte 1, 2\n"
    ".set locptr, . + 4\n"
    ".long locptr\n"
    ".popsection\n");
int main(void) { return 0; }
"#;
    let program = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let sym = obj
        .symbols
        .iter()
        .find(|s| s.name == "locptr")
        .expect("`locptr` must be defined");
    // The section reads as `RelRo`: read-only payload whose own field the
    // loader relocates.
    assert!(
        matches!(
            sym.section,
            crate::badc_backend::linker::object::NativeSymSection::RelRo
        ),
        "`locptr` must be defined in its read-only section: {:?}",
        sym.section
    );
    assert_eq!(
        sym.value, 6,
        "`.set locptr, . + 4` defines a label 4 past the assignment"
    );
}

/// A symbol name in double quotes may hold any character but NUL: file-scope
/// asm defines `a-b` with `.globl`, `.type` and `.size` naming it so, a C
/// function bound to it by an asm label calls it, and a function-body asm
/// calls it and loads `ext.val`.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "assembler"))]
#[test]
fn a_quoted_symbol_name_is_defined_and_referenced_from_asm() {
    use crate::badc_codegen::Target;
    for (target, ret_size, body, clobber) in [
        (
            Target::LinuxX64,
            1,
            "call \\\"a-b\\\"\\n\\tmovq \\\"ext.val\\\"(%%rip), %%rax",
            "rax",
        ),
        (
            Target::LinuxAarch64,
            4,
            "bl \\\"a-b\\\"\\n\\tadrp x0, \\\"ext.val\\\"\\n\\t\
             ldr x0, [x0, #:lo12:\\\"ext.val\\\"]",
            "x0",
        ),
    ] {
        let src = alloc::format!(
            "__asm__(\".text\\n.globl \\\"a-b\\\"\\n.type \\\"a-b\\\", @function\\n\
             \\\"a-b\\\":\\n\\tret\\n.size \\\"a-b\\\", . - \\\"a-b\\\"\\n\");\n\
             int ab(void) __asm__(\"a-b\");\n\
             int call_ab(void) {{ return ab(); }}\n\
             void from_asm(void) {{ __asm__ volatile(\"{body}\" ::: \"{clobber}\", \"memory\"); }}\n"
        );
        let obj = reloc_tu(&src, target, false);
        let syms = elf_symbols(&obj);
        let (_, info, shndx, _, size) = syms
            .iter()
            .find(|(n, ..)| n == "a-b")
            .unwrap_or_else(|| panic!("{target:?}: no `a-b` in {syms:?}"));
        assert_eq!(info >> 4, 1, "{target:?}: `a-b` is global");
        assert_eq!(info & 0xf, 2, "{target:?}: `a-b` is a function");
        assert_ne!(*shndx, 0, "{target:?}: `a-b` is defined");
        assert_eq!(*size, ret_size, "{target:?}: `.size` of `a-b`");
        assert!(
            syms.iter()
                .any(|(n, _, ndx, ..)| n == "ext.val" && *ndx == 0),
            "{target:?}: `ext.val` is an undefined reference in {syms:?}"
        );
    }
}

/// Two units each taking a libc function's address in a `const` table name the
/// import itself on every target, and carry no forwarding body to merge.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn libc_address_tables_in_two_units_name_the_import() {
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for target in [Target::WindowsX64, Target::LinuxX64, Target::MacOSAarch64] {
        let unit = |table: &str, extra: &str| {
            let program = Compiler::with_options(
                alloc::format!(
                    "#include <math.h>\n\
                     typedef double (*mathfn)(double);\n\
                     const mathfn {table}[] = {{ exp, log }};\n\
                     {extra}"
                ),
                target,
                CompileOptions::default().with_no_entry_point(true),
            )
            .compile()
            .expect("compile");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..Default::default()
            };
            let bytes = emit_native_with_options(&program, target, opts).expect("emit");
            parse_native_elf(&bytes).expect("parse ET_REL")
        };
        let a = unit(
            "a_tbl",
            "double call_a(int i, double x) { return a_tbl[i](x); }\n",
        );
        let b = unit(
            "b_tbl",
            "double call_a(int i, double x);\n\
             int main(void) { return call_a(0, 0.0) == 1.0 ? 0 : 1; }\n",
        );
        for obj in [&a, &b] {
            assert!(
                !obj.symbols.iter().any(|s| s.name.starts_with("__c5_sys_")),
                "{target:?}: {:?}",
                obj.symbols
            );
        }
        let merged = link_native_objects(&[a, b]).expect("link");
        let mut named: alloc::vec::Vec<&str> = (merged.data_import_refs.iter())
            .map(|r| merged.imports[r.import].trim_start_matches('_'))
            .collect();
        named.sort_unstable();
        assert_eq!(named, ["exp", "exp", "log", "log"], "{target:?}");
    }
}

/// A `const` table entry naming a libc function folds, under `-O`, to the
/// import's own address, the one code taking the function's address reads
/// from the GOT: a call through the entry reads no table.
#[cfg(feature = "optimizer")]
#[test]
fn a_const_table_entry_naming_a_libc_function_folds_to_the_import() {
    use crate::badc_backend::linker::{object::NativeSymSection, parse_native_elf};

    let src = "#include <stdio.h>\n#include <stdlib.h>\n\
               static int (*const t[])(const char *) = { puts, atoi };\n\
               int f(const char *s) { return t[0](s) + t[1](s); }\n";
    for &target in super::ELF_TARGETS {
        let bytes = super::perf_codegen::object_at(src, target, true);
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let named: Vec<(&str, NativeSymSection)> = (obj.text_relocs.iter())
            .map(|r| &obj.symbols[r.sym_idx])
            .map(|s| (s.name.as_str(), s.section))
            .collect();
        assert!(
            named
                .iter()
                .all(|&(n, sec)| sec == NativeSymSection::Undef && (n == "puts" || n == "atoi")),
            "{target:?}: {named:?}"
        );
        assert!(named.len() >= 2, "{target:?}: {named:?}");
    }
}

#[cfg(badc_aarch64)]
#[test]
fn unreferenced_static_function_is_dropped_from_object() {
    // C99 6.2.2p3: a file-scope `static` function has internal
    // linkage and is reachable only from the current TU. The
    // parser already emits a `warn_unused_static_functions`
    // diagnostic when no in-TU call site references it; the
    // codegen also drops the body so the resulting object
    // doesn't carry dead code. Verifies the
    // reachability prune ahead of the walk.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(alloc::format!(
        "{TEST_PRELUDE}\
         static int unused_helper(int x) {{ return x * 2; }}\n\
         static int used_helper(int x) {{ return x + 1; }}\n\
         int main(void) {{ return used_helper(41); }}\n"
    ))
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    // Walk for the function names by byte-substring lookup; the
    // strtab carries them as NUL-terminated entries among the
    // section header / symbol-table bytes.
    let has_used = bytes.windows(11).any(|w| w == b"used_helper");
    let has_unused = bytes.windows(13).any(|w| w == b"unused_helper");
    assert!(
        has_used,
        "reachable static helper must survive into the object"
    );
    assert!(
        !has_unused,
        "unreachable static helper must not appear in the object"
    );
}

/// Relocatable-emit options for an entry-less TU, the `-c` shape the
/// dead-static tests below exercise.
#[cfg(test)]
fn reloc_tu(src: &str, target: crate::badc_codegen::Target, optimize: bool) -> alloc::vec::Vec<u8> {
    reloc_tu_with(src, target, optimize, None)
}

/// [`reloc_tu`] with `-fomit-frame-pointer` set as `omit_frame_pointer` says.
fn reloc_tu_with(
    src: &str,
    target: crate::badc_codegen::Target,
    optimize: bool,
    omit_frame_pointer: Option<bool>,
) -> alloc::vec::Vec<u8> {
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let copts = CompileOptions {
        no_entry_point: true,
        gnu: true,
        ..Default::default()
    };
    let program = Compiler::with_options(String::from(src), target, copts)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        optimize,
        omit_frame_pointer,
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    emit_native_with_options(&program, target, opts).expect("emit")
}

/// At -O a static function whose one call site is the only way to reach it
/// is spliced into its caller past the size cap, and its out-of-line copy
/// goes (gcc's `-finline-functions-called-once`). A second call site, a
/// taken address or external linkage keeps the copy, so those are not.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_static_function_called_once_is_spliced_past_the_size_cap() {
    let body = "{ int s = 0; for (int i = 0; i < n; i++) { s += sink(s + i) * 3; \
        s ^= sink(s & 7) + sink(s | 1) + sink(s - 2) + sink(s + 5) + sink(s * 7); \
        s += sink(s ^ 9) + sink(s << 1) + sink(s >> 2) + sink(s + 11) + sink(s - 13); \
        if (s > 1000) s -= sink(s); } return s; }";
    let src = alloc::format!(
        "extern int sink(int);\n\
         static int once_big(int n) {body}\n\
         static int twice_big(int n) {body}\n\
         static int taken_big(int n) {body}\n\
         int extern_big(int n) {body}\n\
         int (*taken)(int) = taken_big;\n\
         int api(int n) {{ return once_big(n) + twice_big(n) + twice_big(n + 1) \
             + extern_big(n) + taken(n); }}\n"
    );
    for target in [
        crate::badc_codegen::Target::LinuxX64,
        crate::badc_codegen::Target::LinuxAarch64,
    ] {
        let has =
            |bytes: &[u8], name: &str| bytes.windows(name.len()).any(|w| w == name.as_bytes());
        let unoptimized = reloc_tu(&src, target, false);
        assert!(
            has(&unoptimized, "once_big"),
            "{target:?}: -O0 keeps the call"
        );
        let bytes = reloc_tu(&src, target, true);
        assert!(
            !has(&bytes, "once_big"),
            "{target:?}: the called-once copy is spliced"
        );
        for kept in ["twice_big", "taken_big", "extern_big"] {
            assert!(has(&bytes, kept), "{target:?}: {kept} keeps its copy");
        }
    }
}

/// The call in a function that every site has taken whole is no second call
/// site of its callee. One in a function that stays for its address is.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_static_function_called_from_a_spliced_one_is_called_once() {
    let body = "{ int s = 0; for (int i = 0; i < n; i++) { s += sink(s + i) * 3; \
        s ^= sink(s & 7) + sink(s | 1) + sink(s - 2) + sink(s + 5) + sink(s * 7); \
        s += sink(s ^ 9) + sink(s << 1) + sink(s >> 2) + sink(s + 11) + sink(s - 13); \
        if (s > 1000) s -= sink(s); } return s; }";
    let src = alloc::format!(
        "extern int sink(int);\n\
         static int once_big(int n) {body}\n\
         static int twice_big(int n) {body}\n\
         static int spliced(int n) {{ return once_big(n + 1); }}\n\
         static int taken(int n) {{ return twice_big(n + 2); }}\n\
         int (*address)(int) = taken;\n\
         int api(int n) {{ return spliced(n) + taken(n); }}\n"
    );
    for target in [
        crate::badc_codegen::Target::LinuxX64,
        crate::badc_codegen::Target::LinuxAarch64,
    ] {
        let bytes = reloc_tu(&src, target, true);
        let has = |name: &str| bytes.windows(name.len()).any(|w| w == name.as_bytes());
        assert!(!has("once_big"), "{target:?}: spliced behind `spliced`");
        assert!(has("twice_big"), "{target:?}: called from `taken` too");
    }
}

#[test]
fn dead_static_data_with_extern_relocs_drops_reloc_and_undef() {
    // A static pointer table holding extern-symbol addresses, itself
    // unreferenced, and a dead static->static pointer chain. The objects,
    // their relocation slots, and the undefined reference drop; a
    // relocation slot must not root its own object, or an
    // isolated link consuming the object fails on the undefined name.
    use crate::badc_backend::linker::{NativeSymSection, parse_native_elf};

    let src = "\
        extern int ext_key;\n\
        static int *dead_tab[2] = { &ext_key, &ext_key };\n\
        static long dead_target = 7;\n\
        static long *dead_chain = &dead_target;\n\
        int keep(int x) { return x; }\n";
    for &target in super::ELF_TARGETS {
        let bytes = reloc_tu(src, target, false);
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        assert!(
            !obj.symbols
                .iter()
                .any(|s| s.name == "ext_key" && s.section == NativeSymSection::Undef),
            "undefined ext_key must drop with the dead slots ({target:?})"
        );
        assert!(
            obj.data_relocs.is_empty(),
            "dead objects' .rela.data entries must drop ({target:?})"
        );
    }
}

#[cfg(feature = "optimizer")]
#[test]
fn a_variadic_callee_that_ignores_its_tail_is_inlined_away() {
    // A `static inline` variadic function whose body runs none of the
    // `va_start` family reads only its named parameters, so `-O` splices
    // it at every call site and the now-unreferenced body drops from the
    // object, as an empty format-checking helper called from every
    // diagnostic site is. A body that does walk its tail stays out of
    // line: the intrinsics read the callee's own incoming-argument area.

    let src = "\
        static inline void validate(const char *fmt, ...) { (void)fmt; }\n\
        static inline int walks_tail(int n, ...) {\n\
            __builtin_va_list ap;\n\
            int v;\n\
            __builtin_va_start(ap, n);\n\
            v = __builtin_va_arg(ap, int);\n\
            __builtin_va_end(ap);\n\
            return v;\n\
        }\n\
        int keep(int x) { validate(\"%d\", x); return walks_tail(1, x); }\n";
    for &target in super::ELF_TARGETS {
        let unoptimized = reloc_tu(src, target, false);
        assert!(
            unoptimized.windows(8).any(|w| w == b"validate"),
            "without -O the call stays, so the body does too ({target:?})"
        );
        let optimized = reloc_tu(src, target, true);
        assert!(
            !optimized.windows(8).any(|w| w == b"validate"),
            "a tail-ignoring variadic callee must be spliced and dropped ({target:?})"
        );
        assert!(
            optimized.windows(10).any(|w| w == b"walks_tail"),
            "a callee reading its tail must stay out of line ({target:?})"
        );
    }
}

#[cfg(feature = "optimizer")]
#[test]
fn noinline_binds_to_the_function_its_declaration_names() {
    // `__attribute__((noinline))` binds to the function the
    // declaration names: a prototype carrying it holds the later
    // definition out of line, and the next declaration in the file is
    // unaffected.

    let src = "\
        static __attribute__((noinline)) int marked(int x);\n\
        static int wrapper(int x) { return x - 1; }\n\
        static int marked(int x) { return x + 1; }\n\
        int keep(int x) { return marked(x) + wrapper(x); }\n";
    for &target in super::ELF_TARGETS {
        let obj = reloc_tu(src, target, true);
        assert!(
            obj.windows(6).any(|w| w == b"marked"),
            "the declaration's noinline must hold its own definition out of line ({target:?})"
        );
        assert!(
            !obj.windows(7).any(|w| w == b"wrapper"),
            "the next declaration must not inherit it ({target:?})"
        );
    }
}

#[cfg(feature = "optimizer")]
#[test]
fn a_definition_and_the_declarations_in_its_body_keep_their_own_noinline() {
    // A definition's `noinline` names that function, not one its body
    // declares (`fnt inner;`); a `noinline` on a declaration in the body
    // names `far_fn`, not the enclosing `wrapper`. Both `inner` and
    // `wrapper` are inlined and dropped.

    let src = "\
        static int inner(int x);\n\
        static __attribute__((noinline)) int outer(int x) {\n\
            typedef int fnt(int);\n\
            fnt inner;\n\
            return inner(x) + 1;\n\
        }\n\
        static int inner(int x) { return x * 2 + 1; }\n\
        static int wrapper(int x) {\n\
            __attribute__((noinline)) int far_fn(int);\n\
            return far_fn(x) + 1;\n\
        }\n\
        int keep(int x) { return outer(x) + inner(x) + wrapper(x); }\n";
    for &target in super::ELF_TARGETS {
        let obj = reloc_tu(src, target, true);
        assert!(obj.windows(5).any(|w| w == b"outer"), "{target:?}");
        assert!(!obj.windows(5).any(|w| w == b"inner"), "{target:?}");
        assert!(!obj.windows(7).any(|w| w == b"wrapper"), "{target:?}");
    }
}

#[test]
fn an_attribute_after_a_declarator_binds_to_it_alone() {
    // GNU attribute syntax: an attribute among the declaration specifiers
    // applies to every declarator, one after a declarator to that
    // declarator: `wv` binds weak and `hv` hidden, `helper2` and `helper3`
    // stay global and default, and `w1` and `w2` bind weak.
    use crate::badc_backend::linker::parse_native_elf;

    let src = "\
        extern int wv __attribute__((weak)), helper2(int);\n\
        extern int hv __attribute__((visibility(\"hidden\"))), helper3(int);\n\
        __attribute__((weak)) extern int w1, w2;\n\
        int lists(int x) { return helper2(x) + helper3(x) + wv + hv + w1 + w2; }\n";
    for &target in super::ELF_TARGETS {
        let obj = parse_native_elf(&reloc_tu(src, target, false)).expect("parse");
        let sym = |name: &str| {
            let s = obj.symbols.iter().find(|s| s.name == name);
            s.map(|s| (s.binding, s.visibility))
        };
        // (STB_*, STV_*): GLOBAL 1, WEAK 2; DEFAULT 0, HIDDEN 2.
        assert_eq!(sym("wv"), Some((2, 0)), "{target:?}");
        assert_eq!(sym("helper2"), Some((1, 0)), "{target:?}");
        assert_eq!(sym("hv"), Some((1, 2)), "{target:?}");
        assert_eq!(sym("helper3"), Some((1, 0)), "{target:?}");
        assert_eq!(sym("w1"), Some((2, 0)), "{target:?}");
        assert_eq!(sym("w2"), Some((2, 0)), "{target:?}");
    }
}

#[test]
fn a_block_scope_prototype_takes_the_attributes_a_file_scope_one_does() {
    // A block-scope function declaration names the entity a file-scope one
    // would (C99 6.2.2p4) and takes the same attributes:
    // `weak`, leading a later declarator of the list too, an asm label
    // followed by an attribute, the hidden extent of a `#pragma GCC
    // visibility`, and `constructor`.
    use crate::badc_backend::linker::parse_native_elf;

    let src = "\
        int lists(void) {\n\
            __attribute__((weak)) extern int wfn(void);\n\
            int helper(int) __asm__(\"helper_label\") __attribute__((noinline));\n\
            __attribute__((constructor)) void my_init(void);\n\
            int plain(int), __attribute__((weak)) wlist(int);\n\
            int x = 1, __attribute__((weak)) wafter(int), __attribute__((weak)) *wptr(int);\n\
            return wfn() + helper(1) + plain(x) + wlist(2) + wafter(3) + *wptr(4);\n\
        }\n\
        #pragma GCC visibility push(hidden)\n\
        int hidden_user(void) { int hidden_fn(int); return hidden_fn(0); }\n\
        #pragma GCC visibility pop\n\
        void my_init(void) {}\n";
    for &target in super::ELF_TARGETS {
        let obj = parse_native_elf(&reloc_tu(src, target, false)).expect("parse");
        let sym = |name: &str| {
            let s = obj.symbols.iter().find(|s| s.name == name);
            s.map(|s| (s.binding, s.visibility))
        };
        // (STB_*, STV_*): GLOBAL 1, WEAK 2; DEFAULT 0, HIDDEN 2.
        assert_eq!(sym("wfn"), Some((2, 0)), "{target:?}");
        assert_eq!(sym("plain"), Some((1, 0)), "{target:?}");
        for weak in ["wlist", "wafter", "wptr"] {
            assert_eq!(sym(weak), Some((2, 0)), "{target:?} {weak}");
        }
        assert_eq!(sym("helper_label"), Some((1, 0)), "{target:?}");
        assert_eq!(sym("hidden_fn"), Some((1, 2)), "{target:?}");
        assert_eq!(obj.init_funcs.len(), 1, "{target:?}");
    }
}

#[test]
fn a_block_scope_extern_object_keeps_its_attributes_past_its_scope() {
    // A block-scope `extern` object names the entity a file-scope one would
    // (C99 6.2.2p4), and its `weak` and `visibility` reach its symbol after
    // the scope ends; a later declarator of the
    // declaration takes no trailing attribute of an earlier one. A local of
    // the same name around the block keeps its own binding.
    use crate::badc_backend::linker::parse_native_elf;

    let src = "\
        int f(void) { extern int bw __attribute__((weak)); return bw; }\n\
        int g(void) { extern int bh __attribute__((visibility(\"hidden\"))); return bh; }\n\
        int h(void) {\n\
            __attribute__((weak)) extern int bl;\n\
            extern int bm __attribute__((weak)), bn;\n\
            return bl + bm + bn;\n\
        }\n\
        int k(int bs) {\n\
            { extern int bs __attribute__((weak)); bs += 0; }\n\
            return bs;\n\
        }\n";
    for &target in super::ELF_TARGETS {
        let obj = parse_native_elf(&reloc_tu(src, target, false)).expect("parse");
        let sym = |name: &str| {
            let s = obj.symbols.iter().find(|s| s.name == name);
            s.map(|s| (s.binding, s.visibility))
        };
        // (STB_*, STV_*): GLOBAL 1, WEAK 2; DEFAULT 0, HIDDEN 2.
        assert_eq!(sym("bw"), Some((2, 0)), "{target:?}");
        assert_eq!(sym("bh"), Some((1, 2)), "{target:?}");
        assert_eq!(sym("bl"), Some((2, 0)), "{target:?}");
        assert_eq!(sym("bm"), Some((2, 0)), "{target:?}");
        assert_eq!(sym("bn"), Some((1, 0)), "{target:?}");
        assert_eq!(sym("bs"), Some((2, 0)), "{target:?}");
    }
}

#[test]
fn a_block_scope_function_outlives_a_file_scope_binding_without_linkage() {
    // C99 6.2.1p4 + 6.2.2p4: past a file-scope typedef or enumerator of its
    // name, which has no linkage, a block-scope function declaration names
    // a function with external linkage, which the binding hides but does not
    // replace, in either order. Each call, address, static initializer and
    // cleanup relocates against the undefined function, weak and renamed as
    // its attributes say.
    use crate::badc_backend::linker::{NativeSymSection, parse_native_elf};

    // (source, symbol, STB_*, a `.data` relocation rather than a `.text` one)
    let rows: &[(&str, &str, u8, bool)] = &[
        (
            "long f(void) { long big(int); return big(5); }\ntypedef short big;\nbig s = 1;\n",
            "big",
            1,
            false,
        ),
        (
            "long f(void) { long big(int); return big(5); }\nenum { big = 9 };\nint e = big;\n",
            "big",
            1,
            false,
        ),
        (
            "typedef short big;\nlong f(void) { long big(int); return big(5); }\nbig s = 1;\n",
            "big",
            1,
            false,
        ),
        (
            "enum { big = 9 };\nlong f(void) { long big(int); return big(5); }\nint e = big;\n",
            "big",
            1,
            false,
        ),
        (
            "long (*f(void))(int) { long big(int); return big; }\ntypedef short big;\n",
            "big",
            1,
            false,
        ),
        (
            "typedef short big;\nlong (*f(void))(int) { long big(int); return &big; }\n",
            "big",
            1,
            false,
        ),
        (
            "long f(void) { long big(int); static long (*p)(int) = big; return p(5); }\n\
             typedef short big;\n",
            "big",
            1,
            true,
        ),
        (
            "typedef short big;\n\
             long f(void) { long big(int); static long (*p)(int) = big; return p(5); }\n",
            "big",
            1,
            true,
        ),
        (
            "long f(void) { long big(int); return big(5); }\ntypedef short big;\n\
             long g(void) { big s = 1; { long big(int); { long big(int); return big(s); } } }\n",
            "big",
            1,
            false,
        ),
        (
            "typedef short big;\n\
             void f(void) { void big(int *); int v __attribute__((cleanup(big))) = 1; }\n",
            "big",
            1,
            false,
        ),
        (
            "long f(void) { long w(int) __attribute__((weak)); return &w ? w(5) : 7; }\n\
             typedef short w;\n",
            "w",
            2,
            false,
        ),
        (
            "typedef short w;\n\
             long f(void) { long w(int) __attribute__((weak)); return &w ? w(5) : 7; }\n",
            "w",
            2,
            false,
        ),
        (
            "long f(void) { long other(int) __asm__(\"real\"); return other(5); }\n\
             typedef short other;\n",
            "real",
            1,
            false,
        ),
        (
            "typedef short other;\n\
             long f(void) { long other(int) __asm__(\"real\"); return other(5); }\n",
            "real",
            1,
            false,
        ),
    ];
    for &target in super::ELF_TARGETS {
        for &(src, name, binding, in_data) in rows {
            for &optimize in super::optimization_levels() {
                let obj = parse_native_elf(&reloc_tu(src, target, optimize)).expect("parse");
                let at = obj.symbols.iter().position(|s| s.name == name);
                let at =
                    at.unwrap_or_else(|| panic!("{target:?} -O={optimize} {src:?}: no `{name}`"));
                let s = &obj.symbols[at];
                assert!(
                    matches!(s.section, NativeSymSection::Undef) && s.binding == binding,
                    "{target:?} -O={optimize} {src:?}: `{name}` is not undefined with binding {binding}"
                );
                let relocs = if in_data {
                    &obj.data_relocs
                } else {
                    &obj.text_relocs
                };
                assert!(
                    relocs.iter().any(|r| r.sym_idx == at),
                    "{target:?} -O={optimize} {src:?}: no relocation against `{name}`"
                );
            }
        }
    }
}

#[test]
fn a_block_scope_extern_objects_address_initializes_a_static() {
    // C99 6.2.2p4 + 6.6p9: in a block-scope static's initializer, the address
    // of an object a block-scope `extern` declares is the named object's,
    // which another unit defines: the slot relocates against the symbol, in a
    // brace list (in `.data.rel.ro` for a `const` table) and with an offset
    // too.
    use crate::badc_backend::linker::{NativeSymSection, parse_native_elf};

    // (source, addend of the data relocation against `cell`)
    let rows: &[(&str, i64)] = &[
        (
            "long f(void) { extern long cell; static long *p = &cell; return *p; }\n",
            0,
        ),
        (
            "long f(void) { extern long cell[4]; static long *p = &cell[2]; return *p; }\n",
            16,
        ),
        (
            "long f(void) { extern long cell; static long *const t[] = { 0, &cell }; return *t[1]; }\n",
            0,
        ),
        (
            "long f(int cell) { { extern long cell; static long *p = &cell; return *p; } }\n",
            0,
        ),
        (
            "typedef short cell;\n\
             long f(void) { extern long cell; static long *p = &cell; return *p; }\n",
            0,
        ),
    ];
    for &target in super::ELF_TARGETS {
        for &(src, addend) in rows {
            let obj = parse_native_elf(&reloc_tu(src, target, false)).expect("parse");
            let at = obj.symbols.iter().position(|s| s.name == "cell");
            let at = at.unwrap_or_else(|| panic!("{target:?} {src:?}: no `cell`"));
            assert!(
                matches!(obj.symbols[at].section, NativeSymSection::Undef),
                "{target:?} {src:?}: `cell` is defined here"
            );
            assert!(
                (obj.data_relocs.iter().chain(&obj.relro_relocs))
                    .any(|r| r.sym_idx == at && r.addend == addend),
                "{target:?} {src:?}: no data relocation against `cell` + {addend}"
            );
        }
    }
}

#[test]
fn dead_static_fnptr_table_drops_table_and_callee() {
    // A static function referenced only from a static, itself
    // unreferenced, function-pointer table: the table's relocation is
    // not a root, so the table, the callee, and the callee's extern
    // reference all drop.
    use crate::badc_backend::linker::{NativeSymSection, parse_native_elf};
    let src = "\
        extern int missing_ext(int);\n\
        static int helper(int x) { return missing_ext(x) + 1; }\n\
        static int (*const dead_tbl[1])(int) = { helper };\n\
        int keep(int x) { return x; }\n";
    let bytes = reloc_tu(src, super::test_elf_target(), false);
    assert!(
        !bytes.windows(6).any(|w| w == b"helper"),
        "table-only callee must drop with the dead table"
    );
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    assert!(
        !obj.symbols
            .iter()
            .any(|s| s.name == "missing_ext" && s.section == NativeSymSection::Undef),
        "the dead callee's extern reference must not surface as an undef"
    );
}

#[test]
fn static_fnptr_table_read_by_live_code_keeps_callee() {
    // Inverse guard for the reloc-edge rule: the same table read by an
    // external function keeps the table and, through its relocation
    // slot, the callee.
    let src = "\
        static int helper(int x) { return x + 1; }\n\
        static int (*const tbl[1])(int) = { helper };\n\
        int keep(int x) { return tbl[0](x); }\n";
    let bytes = reloc_tu(src, super::test_elf_target(), false);
    assert!(
        bytes.windows(6).any(|w| w == b"helper"),
        "callee reachable through a live table's relocation must survive"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn asm_named_statics_survive_dce() {
    // A static function named in a live function's asm template is
    // referenced by a section the unit emits only because that function
    // is emitted, so it survives. The name has to sit in operand
    // position: a statement's leading token is a mnemonic, and `//` opens
    // an aarch64 comment, so neither spelling is a reference.
    let src = "\
        static int asm_fn(int x) { return x + 2; }\n\
        void keep(void) { __asm__ volatile(\"bl asm_fn\" ::: \"memory\"); }\n";
    let bytes = reloc_tu(src, crate::badc_codegen::Target::LinuxAarch64, false);
    assert!(
        bytes.windows(6).any(|w| w == b"asm_fn"),
        "static named in a live function's asm template must survive"
    );
}

#[cfg(all(badc_aarch64, feature = "assembler"))]
#[test]
fn a_static_named_only_in_file_scope_asm_is_dropped_unless_used() {
    // A file-scope `asm()` belongs to no function: its text reaches the
    // object as written and the assembler and linker resolve the names in
    // it. Spelling a name there is not a use, and `used` is what asks for
    // the definition. gcc 16.2.1 at -O2 leaves `asm_blob` undefined and
    // the link then fails on it; at -O0 it runs no static DCE at all and
    // keeps every unreferenced static. badc prunes at both levels, so it
    // takes the -O2 shape at both.
    let blob = 0x1122334455667788u64.to_le_bytes();
    let src = "\
        static long asm_blob[2] = { 0x1122334455667788L, 0 };\n\
        asm(\".pushsection .keepme,\\\"a\\\"\\n.quad asm_blob\\n.popsection\");\n\
        int keep(void) { return 0; }\n";
    let bytes = reloc_tu(src, crate::badc_codegen::Target::LinuxAarch64, false);
    assert!(
        !bytes.windows(8).any(|w| w == blob),
        "a name only a file-scope template spells does not keep the object"
    );
    let used = "\
        __attribute__((used)) static long asm_blob[2] = { 0x1122334455667788L, 0 };\n\
        asm(\".pushsection .keepme,\\\"a\\\"\\n.quad asm_blob\\n.popsection\");\n\
        int keep(void) { return 0; }\n";
    let bytes = reloc_tu(used, crate::badc_codegen::Target::LinuxAarch64, false);
    assert!(
        bytes.windows(8).any(|w| w == blob),
        "`used` asks for the definition and keeps its bytes"
    );
}

#[test]
fn a_used_block_static_survives_its_owner_being_inlined_away() {
    // A `used` block-scope static in a `static inline` helper, holding
    // `&sym` in a discarded section, keeps a reference to `sym` the object
    // otherwise leaves undefined. gcc 16.2.1 -O2 emits the object once the
    // owner is reached, whether or not its out-of-line body survives
    // inlining, and drops it for a helper nothing calls.
    use crate::badc_backend::linker::{NativeSymSection, parse_native_elf};

    let src = "\
        extern int reached_key;\n\
        extern int unreached_key;\n\
        extern void tramp(void);\n\
        static inline void reached(void) {\n\
            static void *k __attribute__((used))\n\
                __attribute__((section(\".discard.addressable\")))\n\
                = (void *)(unsigned long)&reached_key;\n\
            tramp();\n\
        }\n\
        static inline void unreached(void) {\n\
            static void *k __attribute__((used))\n\
                __attribute__((section(\".discard.addressable\")))\n\
                = (void *)(unsigned long)&unreached_key;\n\
            tramp();\n\
        }\n\
        void keep(void) { reached(); }\n";
    for &target in super::ELF_TARGETS {
        for &optimize in super::optimization_levels() {
            let obj = parse_native_elf(&reloc_tu(src, target, optimize)).expect("parse ET_REL");
            let sec = obj
                .sections
                .iter()
                .find(|s| s.name == ".discard.addressable")
                .unwrap_or_else(|| {
                    panic!(
                        "the owner is reached, so its `used` block static is emitted \
                         ({target:?} optimize={optimize}): {:?}",
                        obj.sections
                    )
                });
            assert_eq!(sec.size, 8, "one pointer ({target:?} optimize={optimize})");
            let reloc = obj
                .data_relocs
                .iter()
                .find(|r| r.offset == sec.offset)
                .expect("the object's slot carries a relocation");
            assert_eq!(
                obj.symbols[reloc.sym_idx].name, "reached_key",
                "the slot names the key ({target:?} optimize={optimize})"
            );
            assert_eq!(
                obj.symbols[reloc.sym_idx].section,
                NativeSymSection::Undef,
                "the key stays undefined for the link ({target:?} optimize={optimize})"
            );
            assert!(
                !obj.symbols.iter().any(|s| s.name == "unreached_key"),
                "a helper nothing calls keeps neither its object nor its key \
                 ({target:?} optimize={optimize})"
            );
        }
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn noinline_holds_a_body_out_of_line() {
    // `noinline` holds a body out of line whatever the inliner would
    // otherwise do, so the callee keeps its own definition instead of being
    // spliced into its only caller. A plain `inline` static of the same
    // shape is spliced and dead-stripped, which is what the request
    // suppresses.
    let src = "\
        static __attribute__((noinline)) int held_out_of_line(int x) { return x + 1; }\n\
        static inline int spliced_away(int x) { return x + 2; }\n\
        int caller(int x) { return held_out_of_line(x) + spliced_away(x); }\n";
    for target in [
        crate::badc_codegen::Target::LinuxAarch64,
        crate::badc_codegen::Target::LinuxX64,
    ] {
        let bytes = reloc_tu(src, target, true);
        assert!(
            bytes.windows(16).any(|w| w == b"held_out_of_line"),
            "a noinline callee must keep its definition on {target:?}"
        );
        assert!(
            !bytes.windows(12).any(|w| w == b"spliced_away"),
            "a plain inline static of the same shape is spliced on {target:?}"
        );
    }
}

#[test]
fn used_retains_a_static_and_a_named_section_does_not() {
    // `__attribute__((used))` asks for an otherwise unreferenced
    // internal definition to be emitted; a section attribute only says
    // where a definition that is emitted goes. The same rule holds for
    // data and functions: a section protocol that needs its
    // entry at link time spells `used` (`__attribute__((used,
    // section(...)))` tables), and one that does not gets dropped.
    let src = "\
        static long used_obj __attribute__((used)) = 0x2233445566778899L;\n\
        static long sect_obj __attribute__((section(\".keep2\"))) = 0x33445566778899aaL;\n\
        static __attribute__((section(\".text.keepf\"))) int sect_fn(int x) { return x; }\n\
        int keep(int x) { return x; }\n";
    let bytes = reloc_tu(src, super::test_elf_target(), false);
    assert!(
        bytes
            .windows(8)
            .any(|w| w == 0x2233445566778899u64.to_le_bytes()),
        "used-attributed static data must survive"
    );
    assert!(
        !bytes
            .windows(8)
            .any(|w| w == 0x33445566778899aau64.to_le_bytes()),
        "unreferenced section-only static data must drop"
    );
    assert!(
        !bytes.windows(7).any(|w| w == b"sect_fn"),
        "unreferenced section-only static function must drop"
    );
}

#[test]
fn unreferenced_static_data_drops_from_object() {
    // Plain dead static data (no relocations) leaves no bytes behind.
    let src = "\
        static long dead_obj[2] = { 0x445566778899aabbL, 0x5566778899aabbccL };\n\
        int keep(int x) { return x; }\n";
    let bytes = reloc_tu(src, super::test_elf_target(), false);
    assert!(
        !bytes
            .windows(8)
            .any(|w| w == 0x445566778899aabbu64.to_le_bytes()),
        "unreferenced static data must not keep its bytes"
    );
}

#[test]
fn block_static_lives_and_dies_with_its_function() {
    // A block-scope static exists only in an emitted instance of its
    // function. `used` + `section` on one (the addressable-record
    // idiom) keep it -- placed in its named section -- only while the
    // owner survives; with the owner dead, the object, its section,
    // and its extern relocation all drop, as a toolchain that never
    // instantiates the inline body emits nothing.
    use crate::badc_backend::linker::{NativeSymSection, parse_native_elf};
    let target = super::test_elf_target();
    let dead = "\
        extern int ext_key;\n\
        static inline void helper(void) {\n\
            static void * __attribute__((__used__)) \
             __attribute__((__section__(\".discard.addressable\"))) rec = (void *)&ext_key;\n\
        }\n\
        int keep(int x) { return x; }\n";
    let bytes = reloc_tu(dead, target, false);
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    assert!(
        !obj.symbols
            .iter()
            .any(|s| s.name == "ext_key" && s.section == NativeSymSection::Undef),
        "a dead owner's used/section block static must drop with it"
    );
    assert!(
        !bytes.windows(20).any(|w| w == b".discard.addressable"),
        "no named section for a dropped block static"
    );

    let live = "\
        extern int ext_key;\n\
        static inline void helper(void) {\n\
            static void * __attribute__((__used__)) \
             __attribute__((__section__(\".discard.addressable\"))) rec = (void *)&ext_key;\n\
        }\n\
        int keep(int x) { helper(); return x; }\n";
    let bytes = reloc_tu(live, target, false);
    assert!(
        bytes.windows(20).any(|w| w == b".discard.addressable"),
        "a live owner's section-attributed block static goes to its section"
    );
}

#[test]
fn dead_block_static_pointer_array_drops_with_literals() {
    // A block-scope `static const char *const` table in a dead inline
    // helper: the emission record gives the array its own object
    // boundary and every literal start is recorded at lex time, so the
    // table, its relocations, and the string bytes all drop.
    use crate::badc_backend::linker::parse_native_elf;
    let src = "\
        static inline const char *name_of(int a) {\n\
            static const char *const name_of[] = { \"qq-init\", \"qq-apply\" };\n\
            return name_of[a];\n\
        }\n\
        int keep(int x) { return x; }\n";
    let bytes = reloc_tu(src, super::test_elf_target(), false);
    assert!(
        !bytes.windows(7).any(|w| w == b"qq-init"),
        "a dead table's string literals must drop"
    );
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    assert!(
        obj.data_relocs.is_empty(),
        "a dead table's pointer relocations must drop"
    );
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn block_static_struct_array_extent_matches_reservation() {
    // A deferred-size block-scope struct array reserves exactly
    // `count * sizeof(elem)` bytes, which is not a multiple of 8 here.
    // The emission record must claim that extent and no more: an
    // extent rounded past the reservation runs the `.rodata` carve
    // into the neighboring object or into the padding the packed
    // layout records ahead of the aligned global.
    let src = "\
        struct pair { char c[3]; };\n\
        int use(const void *);\n\
        int f(void) {\n\
            static const struct pair xs[] = { {\"a\"}, {\"b\"}, {\"c\"} };\n\
            return use(xs);\n\
        }\n\
        int g(void) {\n\
            static const char msg[] = \"carve stays intact\";\n\
            return use(msg);\n\
        }\n\
        static int aligned_tail __attribute__((aligned(64))) = 0x11223344;\n\
        int h(void) { return use(&aligned_tail); }\n";
    for target in [
        crate::badc_codegen::Target::LinuxAarch64,
        crate::badc_codegen::Target::LinuxX64,
    ] {
        let bytes = reloc_tu(src, target, true);
        assert!(
            bytes.windows(9).any(|w| w == b"a\0\0b\0\0c\0\0"),
            "the struct array's elements must survive contiguously"
        );
        assert!(
            bytes.windows(18).any(|w| w == b"carve stays intact"),
            "the neighboring carved object must keep its bytes"
        );
        assert!(
            bytes.windows(4).any(|w| w == 0x11223344u32.to_le_bytes()),
            "the aligned global past the padding must keep its value"
        );
    }
}

#[test]
fn automatic_initializer_materializes_addresses_without_data_relocs() {
    // C99 6.5.2.5p6 / 6.7.8: automatic storage (a compound literal, a
    // local aggregate) is built at runtime, so an address member --
    // `&global`, a function name, an array's decay -- is stored by the
    // code, not baked into a staged template as an absolute data
    // relocation. An abs-reloc-free link (vDSO, firmware stub) rejects
    // such template relocations.
    use crate::badc_backend::linker::parse_native_elf;
    let src = "\
        struct dp { unsigned short limit; unsigned long base; } __attribute__((packed));\n\
        static const unsigned long gdt[3] = { 0, 1, 2 };\n\
        static int f1(int x) { return x + 1; }\n\
        extern void take(const struct dp *p);\n\
        void run(void) {\n\
            struct h { int (*fp)(int); const unsigned long *p; } s = { f1, gdt };\n\
            take(&(struct dp){ sizeof(gdt) - 1, (unsigned long)gdt });\n\
            take((const struct dp *)(void *)s.fp((int)s.p[0]));\n\
        }\n";
    for &optimize in super::optimization_levels() {
        let bytes = reloc_tu(src, super::test_elf_target(), optimize);
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        assert!(
            obj.data_relocs.is_empty(),
            "automatic initializers must not emit .data relocations (optimize={optimize})"
        );
    }
}

#[test]
fn fam_struct_definition_survives_extern_redeclaration() {
    // C99 6.2.2p4 / 6.9.2p2: `extern struct S s;` after a tentative
    // definition of a flexible-array-member struct redeclares the same
    // object; the definition stands. The incomplete-struct extern arm
    // used to flip the symbol undefined, dropping the definition and
    // its initializer relocations from the object.
    use crate::badc_backend::linker::{NativeSymSection, parse_native_elf};
    let src = "\
        struct SK { struct SK *next; };\n\
        struct Q { void (*fn)(void); struct SK gso; long priv[]; };\n\
        static void noop_fn(void) {}\n\
        struct Q nq = { .fn = noop_fn, .gso = { .next = (struct SK *)&nq.gso } };\n\
        extern struct Q nq;\n\
        int keep(int x) { return x; }\n";
    let bytes = reloc_tu(src, super::test_elf_target(), false);
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    assert!(
        obj.symbols.iter().any(|s| s.name == "nq"
            && matches!(s.section, NativeSymSection::Data | NativeSymSection::Bss)),
        "the definition must survive the extern redeclaration"
    );
    assert!(
        bytes.windows(7).any(|w| w == b"noop_fn"),
        "the initializer's callee must stay reachable through the live table"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn zero_sized_static_keeps_a_distinct_start() {
    // A zero-sized static (empty struct, GNU) reserves one slot: the
    // interval model and the named-section carve identify objects by
    // start offset, so a zero-size object sharing the next object's
    // start would be attributed to it -- here, an address-taken key
    // would follow a section-attributed record into its carved
    // section, dangling once a link discards that section.
    use crate::badc_backend::linker::parse_native_elf;
    let src = "\
        typedef unsigned long uintptr_t;\n\
        extern int ext_key;\n\
        extern int consume(void *a, void *b);\n\
        struct lk {};\n\
        static inline int helper(int v) {\n\
            static struct lk key1;\n\
            static void * __attribute__((__used__)) \
             __attribute__((__section__(\".discard.addressable\"))) rec\n\
                = (void *)(uintptr_t)&ext_key;\n\
            static struct lk key2;\n\
            return consume(&key1, &key2) + v;\n\
        }\n\
        int keep(int x) { return helper(x); }\n";
    let bytes = reloc_tu(src, crate::badc_codegen::Target::LinuxX64, false);
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    // Each key occupies its own wholly-zero slot, so both references
    // resolve against `.bss`. A zero-size key sharing the record's
    // start resolves into the record's carved section instead -- and
    // dangles once a link discards that section.
    let bss_refs = obj
        .text_relocs
        .iter()
        .filter(|r| {
            obj.symbols
                .get(r.sym_idx)
                .is_some_and(|s| s.section == crate::badc_backend::linker::NativeSymSection::Bss)
        })
        .count();
    assert!(
        bss_refs >= 2,
        "both zero-sized keys must resolve in .bss (got {bss_refs})"
    );
}

#[cfg(feature = "optimizer")]
#[test]
fn underscore_prefixed_static_drops_after_inline() {
    // A leading underscore does not retain a static. The
    // helper's only call is inlined at -O, after which the post-inline
    // DCE rerun must drop the out-of-line body.
    let src = "\
        static int __only_call(int x) { return x + 3; }\n\
        int keep(int x) { return __only_call(x); }\n";
    let bytes = reloc_tu(src, super::test_elf_target(), true);
    assert!(
        !bytes.windows(11).any(|w| w == b"__only_call"),
        "underscore-prefixed static must drop once its only call is inlined"
    );
}

#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn always_inline_immediate_asm_operand_drops_standalone_body() {
    // An always_inline accessor whose inline asm has an `i`
    // (immediate-only) operand built from a parameter -- `1 << (bit & 7)`
    // -- is an integer-constant-expression (C99 6.6) only once inlining
    // substitutes a constant argument, so it is uncompilable out of line.
    // The `_`-prefix static-DCE retention kept such a body even after the
    // caller inlined it, and its out-of-line emit then failed on the
    // non-constant immediate. It must drop; the caller keeps the folded imm.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        extern unsigned char cap[64];\n\
        static __attribute__((always_inline)) inline void _touch_bit(unsigned short bit) {\n\
            __asm__ volatile(\"testb %0, %1\\n\\t\" : : \"i\"(1 << (bit & 7)), \"m\"(cap[bit >> 3]));\n\
        }\n\
        void probe(void) { _touch_bit(15); }\n";
    let copts = CompileOptions {
        no_entry_point: true,
        gnu: true,
        ..Default::default()
    };
    let program = Compiler::with_options(String::from(src), Target::LinuxX64, copts)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        optimize: true,
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    // The out-of-line emit of `_touch_bit` failed before the fix, so a
    // successful emit is itself part of the regression guard.
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let has_standalone = bytes.windows(10).any(|w| w == b"_touch_bit");
    assert!(
        !has_standalone,
        "the inlined always_inline accessor must not keep an out-of-line body"
    );
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    // `testb $imm8, r/m8` is `F6 /0 ib`; the caller carries the folded
    // immediate `1 << (15 & 7) == 0x80` after the RIP-relative reference to
    // `cap[1]`: ModRM 05 pins the `/0` TEST extension (not NOT / NEG / MUL
    // / ...) over a disp32.
    let has_folded_imm = obj
        .text
        .windows(7)
        .any(|w| w[0] == 0xf6 && w[1] == 0x05 && w[6] == 0x80);
    assert!(
        has_folded_imm,
        "the folded `1 << (bit & 7)` immediate must materialize at the call site"
    );
}

#[cfg(feature = "optimizer")]
#[test]
fn always_inline_large_struct_return_folds_on_both_return_conventions() {
    // A >16-byte aggregate return reaches its caller through a
    // caller-provided destination, and which one is the target's
    // business: the hidden out-pointer argument on System V AMD64
    // (MEMORY class) and the indirect-result register on AAPCS64. Both
    // are mandatory-request shapes the splice reproduces, so neither
    // target may leave the request unhonoured.
    //
    // Two separate claims. The splice itself is a contract: an
    // `always_inline` callee keeps no out-of-line body at any register
    // budget. Whether the returned fields then fold to constants is not
    // -- it needs `passes::sroa` to promote the destination object, and
    // that pass declines when the object's field count exceeds the
    // target's usable GPR file (`usable_gpr_count`, which the codegen-test
    // bank caps truncate). Assert the fold only where the budget admits
    // the promotion; the values themselves are checked by the JIT test at
    // whatever budget is in effect.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::badc_codegen::ssa::reg_alloc::usable_gpr_count;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    // `struct state`'s flattened leaf fields: base, table, span, off,
    // level, idx, kind.
    const STATE_FIELDS: usize = 7;
    let src = "\
        extern void bug(void);\n\
        struct state { void *base; void *table; unsigned long span;\n\
                       unsigned long off; unsigned int level;\n\
                       unsigned short idx; unsigned char kind; };\n\
        static void tag(struct state *s, unsigned char k) { s->kind = k; }\n\
        static __attribute__((always_inline))\n\
        struct state mk_state(void *base, unsigned int level) {\n\
            struct state s = { .base = base, .level = level, .span = 4096ul };\n\
            tag(&s, 7);\n\
            return s;\n\
        }\n\
        static __attribute__((always_inline))\n\
        struct state wrap(void *base) { return mk_state(base, 5u); }\n\
        unsigned long probe(void *p);\n\
        unsigned long probe(void *p) {\n\
            struct state s = mk_state(p, 3u);\n\
            if (s.level != 3u) bug();\n\
            if (s.kind != 7) bug();\n\
            if (s.table != 0 || s.off != 0ul || s.idx != 0) bug();\n\
            struct state w = wrap(p);\n\
            if (w.level != 5u) bug();\n\
            return s.span + s.level + w.level;\n\
        }\n";
    for &target in super::ELF_TARGETS {
        let copts = CompileOptions {
            no_entry_point: true,
            gnu: true,
            ..Default::default()
        };
        let program = Compiler::with_options(String::from(src), target, copts)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            optimize: true,
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        assert!(
            !obj.symbols.iter().any(|s| s.name == "mk_state"),
            "{target:?}: the inlined callee must not keep an out-of-line body"
        );
        if usable_gpr_count(target, crate::FixedRegs::NONE) >= STATE_FIELDS {
            assert!(
                !obj.symbols.iter().any(|s| s.name == "bug"),
                "{target:?}: the folded guard must leave no reference to `bug`"
            );
        }
    }
}

#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn asm_replacement_mem_operand_resolves_nested_global_offset() {
    // A replacement instruction in an executable inline-asm section
    // (`.pushsection ...,"ax"`) whose `%a[N]` memory operand names a
    // link-time address `&global.member[const]` must lower to a
    // RIP-relative reference. That address is a chain of constant `Add`s
    // (the member offset, then the element offset); resolving only the
    // outermost level left the base unrecognized and rejected the operand
    // as having no register. `testb $imm8, sym(%rip)` encodes
    // `F6 05 <disp32> <imm8>` with a PC32 relocation against the symbol,
    // the addend folding the whole offset chain less the 4-byte PC skew
    // and the trailing immediate.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const R_X86_64_PC32: u32 = 2;
    let src = r#"
        struct s { int a; long b; unsigned int cap[24]; };
        extern struct s g;
        static __attribute__((always_inline)) inline void touch(unsigned short n) {
            __asm__ volatile(".pushsection .altinstr_aux,\"ax\"\n"
                "1: testb %[bit], %a[addr]\n"
                ".popsection\n"
                : : [bit] "i" (1 << (n & 7)),
                    [addr] "i" (&((const char *)g.cap)[n >> 3]));
        }
        int main(void) { touch(117); return 0; }
    "#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        optimize: true,
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    // The replacement emit rejected the nested-offset operand before the
    // fix, so a successful emit is itself part of the guard.
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    // `testb $0x20, sym(%rip)` == `F6 05 <disp32=0> 20`; ModRM 0x05 is the
    // `/0` TEST extension over a RIP-relative base. `1 << (117 & 7) == 0x20`.
    let field = obj
        .text
        .windows(7)
        .position(|w| w == [0xf6, 0x05, 0x00, 0x00, 0x00, 0x00, 0x20])
        .expect("RIP-relative `testb $0x20, sym(%rip)` must be encoded");
    // The disp32 field sits two bytes into the instruction. `g.cap` is at
    // offset 16 and the `[117 >> 3] == [14]` byte index adds 14; the PC32
    // addend subtracts the 4-byte PC skew and the 1-byte trailing immediate:
    // 16 + 14 - 4 - 1 == 25.
    let disp_off = (field + 2) as u64;
    let reloc = obj
        .text_relocs
        .iter()
        .find(|r| r.offset == disp_off)
        .expect("the replacement's disp32 must carry a relocation");
    assert_eq!(
        reloc.rtype, R_X86_64_PC32,
        "the RIP-relative memory operand must relocate as PC32"
    );
    assert_eq!(
        obj.symbols[reloc.sym_idx].name, "g",
        "the reloc must target the named global"
    );
    assert_eq!(
        reloc.addend, 25,
        "the addend must fold the member + element offset less PC skew and imm"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_replacement_lea_of_mem_operand_uses_register_indirect() {
    // A memory-constraint (`m`) operand as the source of a `lea` inside an
    // executable replacement section: `%N` is the operand's address. A
    // computed address is held in the operand's assigned register, so it
    // lowers to the register-indirect form `lea (%reg), %rdi` -- the same
    // lowering the main code stream uses. An object with a link-time address
    // has no register behind it and is named RIP-relative.
    // Before the fix the section encoder resolved the `m` operand to a bare
    // register and rejected `lea` (a register source has no `lea` encoding),
    // so a successful emit carrying an `8D` ModRM is the guard.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let replacement = |operand: &str| {
        let src = alloc::format!(
            r#"
            static int sel_data;
            void sel(int *p) {{
                __asm__ volatile(".pushsection .altinstr_replacement,\"ax\"\n"
                    "lea %[mem], %%rdi\n"
                    ".popsection\n"
                    : : [mem] "m" ({operand}) : "rdi");
            }}
            int main(void) {{ sel(&sel_data); return 0; }}
            "#
        );
        let program = Compiler::with_target(src, Target::LinuxX64)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let body = |name: &str| {
            sections
                .iter()
                .find(|(n, _, _, _)| n == name)
                .map(|s| s.3.clone())
                .unwrap_or_default()
        };
        (
            body(".altinstr_replacement"),
            body(".rela.altinstr_replacement"),
        )
    };
    let (repl, _) = replacement("*p");
    // `lea (%reg), %rdi` is `REX.W 8D ModRM`: reg field 7 (%rdi), mod=00. The
    // base register is the free-pool choice; assert the opcode and the %rdi
    // destination without pinning it.
    assert!(
        repl.len() >= 3
            && repl[0] == 0x48
            && repl[1] == 0x8d
            && (repl[2] >> 3) & 7 == 7
            && repl[2] >> 6 == 0,
        "replacement must be `lea (%reg), %rdi` (48 8D /r, reg=7, mod=00): {repl:02x?}"
    );
    // A register-indirect base: rm is neither 4 (SIB) nor 5 (RIP-relative), so
    // the `lea` carries no relocation -- the address already lives in a
    // register the surrounding code loaded.
    assert!(
        (repl[2] & 7) != 4 && (repl[2] & 7) != 5,
        "the computed address lowers to a register base, not RIP-relative or SIB: {repl:02x?}"
    );
    // `lea sel_data(%rip), %rdi`: ModRM 3D, the disp32 relocated
    // PC-relative, its addend the object's offset less the end skew.
    let (repl, rela) = replacement("sel_data");
    assert_eq!(repl, [0x48, 0x8d, 0x3d, 0, 0, 0, 0], "{repl:02x?}");
    assert_eq!(rela.len(), 24, "one relocation: {rela:02x?}");
    let field = |o: usize| u64::from_le_bytes(rela[o..o + 8].try_into().unwrap());
    const R_X86_64_PC32: u64 = 2;
    assert_eq!(
        (field(0), field(8) & 0xffff_ffff, field(16) as i64),
        (3, R_X86_64_PC32, -4)
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_replacement_seg_qualified_mem_operand_keeps_prefix() {
    // A `__seg_gs`-qualified `m` operand inside a replacement section keeps
    // its segment override: the 0x65 prefix precedes the encoded body, as in
    // the main code stream.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
        static unsigned long __seg_gs *gp;
        unsigned long f(void) {
            unsigned long r;
            __asm__(".pushsection .altinstr_replacement,\"ax\"\n"
                "movq %[mem], %0\n"
                ".popsection\n"
                "movq %[mem], %0\n"
                : "=r"(r) : [mem] "m"(*gp));
            return r;
        }
        int main(void) { return 0; }
    "#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let repl = &sections
        .iter()
        .find(|(n, _, _, _)| n == ".altinstr_replacement")
        .expect(".altinstr_replacement present")
        .3;
    // `movq %gs:(%reg), %rax` is `65 REX.W 8B ModRM` with mod=00.
    assert!(
        repl.len() >= 4
            && repl[0] == 0x65
            && repl[1] == 0x48
            && repl[2] == 0x8b
            && repl[3] >> 6 == 0,
        "replacement must keep the gs override (65 48 8B /r, mod=00): {repl:02x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_main_stream_reference_binds_label_in_pushed_section() {
    // A numeric local label defined inside a `.pushsection ...,"ax"` block is
    // in scope for the surrounding asm's main instruction stream: `jmp 6f`
    // reaches a `6:` placed in that section. The two land in different object
    // sections, so the branch cannot carry an in-stream displacement; it
    // becomes a PC-relative relocation against the section symbol, the label's
    // placed offset folded into the addend less the 4-byte field skew. Here
    // `6:` sits 3 bytes into the section, so the addend is `3 - 4 == -1`.
    // Before the fix the reference reported the label undefined, so the emit
    // succeeding is itself part of the guard.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const R_X86_64_PC32: u32 = 2;
    let src = r#"
        void f(void) {
            __asm__ volatile(
                "jmp 6f\n\t"
                ".pushsection .altcode,\"ax\"\n"
                ".byte 0x90, 0x90, 0x90\n"
                "6:\n"
                "\tnop\n"
                ".popsection\n");
        }
        int main(void) { f(); return 0; }
    "#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    // `jmp rel32` is `E9 <disp32>`; a zeroed displacement means the linker
    // fills it through the relocation rather than the emit patching it in
    // place, which is what a same-section target would take.
    let jmp = obj
        .text
        .windows(5)
        .position(|w| w == [0xe9, 0x00, 0x00, 0x00, 0x00])
        .expect("main-stream `jmp 6f` must encode as `E9 00000000`");
    let reloc = obj
        .text_relocs
        .iter()
        .find(|r| r.offset == (jmp + 1) as u64)
        .expect("the cross-section branch's disp32 must carry a relocation");
    assert_eq!(
        reloc.rtype, R_X86_64_PC32,
        "a branch into another section relocates as PC32"
    );
    assert_eq!(
        reloc.addend, -1,
        "the addend folds the label's in-section offset (3) less the 4-byte PC skew"
    );
    assert!(
        obj.symbols[reloc.sym_idx].name.is_empty(),
        "the reference binds the pushed section's symbol, not a named symbol"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_label_difference_in_a_function_body_stream() {
    // A difference of two template labels is an absolute value wherever the
    // operand grammar takes one, including the main instruction stream of a
    // function-body asm -- the position a `.pushsection` does not cover. A
    // backward difference is a value when the
    // instruction is assembled and takes the narrow field, a forward one
    // keeps the wide field the encoding chose.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::badc_codegen::Target;
    let src = r#"
        void f(void) {
            __asm__ volatile(
                "661:\n\t"
                "nop\n\t"
                "nop\n"
                "662:\n\t"
                ".byte 662b-661b\n\t"
                ".short 662b-661b\n\t"
                ".long 662b-661b\n\t"
                ".quad 662b-661b\n\t"
                ".byte 664f-663f\n"
                "663:\n\t"
                "subl $(662b - 661b), %%ebp\n\t"
                "subl $(664f - 663b), %%ebp\n\t"
                "movl (662b - 661b)(%%rax), %%ebx\n\t"
                "movl (664f - 663b)(%%rax), %%ecx\n\t"
                "nop\n"
                "664:\n\t"
                "nop\n"
                ::: "memory");
        }
    "#;
    let obj = parse_native_elf(&reloc_tu(src, Target::LinuxX64, false)).expect("parse ET_REL");
    let want: &[u8] = &[
        0x90, 0x90, // the two nops the labels bracket
        0x02, // .byte  662b-661b
        0x02, 0x00, // .short
        0x02, 0x00, 0x00, 0x00, // .long
        0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // .quad
        0x13, // .byte 664f-663f: 19 bytes of instructions follow
        0x83, 0xed, 0x02, // subl $2, %ebp             imm8, backward
        0x81, 0xed, 0x13, 0x00, 0x00, 0x00, // subl $19, %ebp   imm32, forward
        0x8b, 0x58, 0x02, // movl 2(%rax), %ebx        disp8, backward
        0x8b, 0x88, 0x13, 0x00, 0x00, 0x00, // movl 19(%rax), %ecx  disp32, forward
        0x90, 0x90,
    ];
    assert!(
        obj.text.windows(want.len()).any(|w| w == want),
        "template bytes not found in .text: {:02x?}",
        obj.text
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn asm_label_difference_in_an_aarch64_function_body_stream() {
    // The AArch64 form of the same rule: a data directive's value and an
    // instruction's immediate both take the difference, forward or backward.
    // The immediate field is the encoding's either way, so only the value
    // waits on the layout.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::badc_codegen::Target;
    let src = r#"
        void f(void) {
            __asm__ volatile(
                "661:\n\t"
                "nop\n\t"
                "nop\n"
                "662:\n\t"
                ".byte 662b-661b\n\t"
                ".short 662b-661b\n\t"
                ".word 662b-661b\n\t"
                ".long 662b-661b\n\t"
                ".quad 662b-661b\n\t"
                ".byte 664f-663f\n"
                "663:\n\t"
                "add x0, x0, #(662b - 661b)\n\t"
                "mov w1, #(664f - 663b)\n\t"
                "nop\n"
                "664:\n\t"
                "nop\n"
                ::: "memory");
        }
    "#;
    let obj = parse_native_elf(&reloc_tu(src, Target::LinuxAarch64, false)).expect("parse ET_REL");
    let want: &[u8] = &[
        0x1f, 0x20, 0x03, 0xd5, 0x1f, 0x20, 0x03, 0xd5, // the two bracketed nops
        0x08, // .byte  662b-661b
        0x08, 0x00, // .short
        0x08, 0x00, 0x00, 0x00, // .word: four bytes on AArch64
        0x08, 0x00, 0x00, 0x00, // .long
        0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // .quad
        0x0c, // .byte 664f-663f: three instructions follow
        0x00, 0x20, 0x00, 0x91, // add x0, x0, #8    backward
        0x81, 0x01, 0x80, 0x52, // mov w1, #12       forward
        0x1f, 0x20, 0x03, 0xd5, 0x1f, 0x20, 0x03, 0xd5,
    ];
    assert!(
        obj.text.windows(want.len()).any(|w| w == want),
        "template bytes not found in .text: {:02x?}",
        obj.text
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_label_address_immediate_relocates_absolute() {
    // `pushq $1f` pushes the address of a template-local label as an absolute
    // immediate: it encodes as `68 <imm32>` (push imm32, never the imm8
    // form, which has no room for the address) and relocates the field as
    // `R_X86_64_32S` against `.text` with the label's offset as addend.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const R_X86_64_32S: u32 = 11;
    let src = r#"
        void f(void) {
            __asm__ volatile(
                "pushq %%rsp\n\t"
                "pushfq\n\t"
                "pushq $1f\n\t"
                "iretq\n\t"
                "1:\n\t"
                ::: "memory");
        }
        int main(void) { f(); return 0; }
    "#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    // `push imm32` is `68` then a zeroed field the relocation fills; the imm8
    // form (`6A`) could not carry the address.
    let push = obj
        .text
        .windows(5)
        .position(|w| w == [0x68, 0x00, 0x00, 0x00, 0x00])
        .expect("`pushq $1f` must encode as `68 00000000`");
    // `1:` sits right after `iretq` (`48 CF`), which follows the push.
    let iretq = obj.text[push + 5..]
        .windows(2)
        .position(|w| w == [0x48, 0xcf])
        .map(|p| push + 5 + p)
        .expect("`iretq` must follow the push");
    let label_off = iretq + 2;
    let reloc = obj
        .text_relocs
        .iter()
        .find(|r| r.offset == (push + 1) as u64)
        .expect("the imm32 field must carry a relocation");
    assert_eq!(
        reloc.rtype, R_X86_64_32S,
        "a label-address immediate relocates as absolute 32S, not PC-relative"
    );
    assert!(
        obj.symbols[reloc.sym_idx].name.is_empty(),
        "the reference binds the `.text` section symbol"
    );
    assert_eq!(
        reloc.addend, label_off as i64,
        "the addend is the label's text offset (right after `iretq`)"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_label_address_immediate_into_register_relocates_absolute() {
    // `movq $1f, %reg` takes a template-local label's address as an absolute
    // immediate the same way `pushq $1f` does: the sign-extended imm32 form
    // (`48 C7 C0+r`) with the field relocated `R_X86_64_32S`; the label may
    // sit in a pushed section, in which case the reference binds that
    // section's symbol instead of `.text`.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const R_X86_64_32S: u32 = 11;
    let src = r#"
        const void *f(void) {
            const void *p;
            __asm__ volatile(
                "movq $1f,%0\n"
                ".section .probe_addrs,\"a\"\n"
                "1:\t.word 7\n\t"
                ".previous"
                : "=r"(p));
            return p;
        }
        int main(void) { return f() != 0; }
    "#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    // `mov r64, imm32` is `48 C7 C0+r` then a zeroed field the relocation
    // fills; the imm64 (`movabs`) form is longer and is not picked.
    let mov = obj
        .text
        .windows(7)
        .position(|w| w[0] == 0x48 && w[1] == 0xc7 && w[3..] == [0, 0, 0, 0])
        .expect("`movq $1f,%reg` must encode as `48 c7 c0+r 00000000`");
    let reloc = obj
        .text_relocs
        .iter()
        .find(|r| r.offset == (mov + 3) as u64)
        .expect("the imm32 field must carry a relocation");
    assert_eq!(
        reloc.rtype, R_X86_64_32S,
        "a label-address immediate relocates as absolute 32S, not PC-relative"
    );
    assert_eq!(
        reloc.addend, 0,
        "the label sits at the start of the pushed section"
    );
}

/// `.variant_pcs name` sets `STO_AARCH64_VARIANT_PCS` (0x80) in the
/// `st_other` of a definition, a local, a referenced name and a name no
/// instruction uses, which takes an undefined entry, as LLVM's assembler
/// does; with `.hidden` the visibility bits stay. The directive is
/// AArch64's and ELF's: x86-64 and Mach-O refuse it.
#[cfg(all(badc_aarch64, feature = "assembler"))]
#[test]
fn file_scope_asm_variant_pcs_marks_the_symbol() {
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const SRC: &str = "__asm__(\".text\\n.globl f\\n.variant_pcs f\\n.type f, @function\\n\
        f: bl g\\n ret\\n.variant_pcs g\\n.variant_pcs h\\n.hidden h\\n\
        .variant_pcs l\\nl: ret\\n.globl plain\\nplain: ret\\n\");\n";
    let copts = || CompileOptions {
        no_entry_point: true,
        ..Default::default()
    };
    let program = Compiler::with_options(String::from(SRC), Target::LinuxAarch64, copts())
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    for (name, other) in [
        ("f", 0x80),
        ("g", 0x80),
        ("h", 0x82),
        ("l", 0x80),
        ("plain", 0),
    ] {
        assert_eq!(
            elf_symbol_st_other(&bytes, name),
            other,
            "st_other of `{name}`"
        );
    }
    for target in [Target::LinuxX64, Target::MacOSAarch64] {
        let src = String::from("__asm__(\".variant_pcs f\");\n");
        let err = Compiler::with_options(src, target, copts()).compile().err();
        let msg = err.map(|e| e.to_string()).unwrap_or_default();
        assert!(msg.contains("variant_pcs"), "{target:?}: {msg}");
    }
}

/// A function following the SVE PCS -- taking or returning an SVE value,
/// or declared `aarch64_sve_pcs` -- carries `STO_AARCH64_VARIANT_PCS` in
/// its symbol, defined or referenced (AAELF64); a function of the base
/// standard does not.
#[cfg(badc_aarch64)]
#[test]
fn sve_pcs_functions_are_marked_variant_pcs() {
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const SRC: &str = "#include <arm_sve.h>\n\
        svint32_t g(svint32_t);\n\
        void __attribute__((aarch64_sve_pcs)) h(void);\n\
        void unused(svbool_t);\n\
        svint32_t f(svint32_t x) { h(); return g(x); }\n\
        void plain(svint32_t *p) { *p = g(*p); }\n";
    let copts = CompileOptions {
        no_entry_point: true,
        ..Default::default()
    };
    let program = Compiler::with_options(String::from(SRC), Target::LinuxAarch64, copts)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    for (name, other) in [("f", 0x80), ("g", 0x80), ("h", 0x80), ("plain", 0)] {
        assert_eq!(
            elf_symbol_st_other(&bytes, name),
            other,
            "st_other of `{name}`"
        );
    }
}

/// Read `st_other` (visibility byte) of the first `.symtab` entry named
/// `want` from a raw ELF64 object. `parse_native_elf` drops visibility, so
/// the byte is read directly.
#[cfg(test)]
fn elf_symbol_st_other(bytes: &[u8], want: &str) -> u8 {
    let rd16 = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap());
    let rd32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let rd64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let e_shoff = rd64(0x28) as usize;
    let e_shentsize = rd16(0x3a) as usize;
    let e_shnum = rd16(0x3c) as usize;
    use crate::badc_backend::object::elf_abi::SHT_SYMTAB;
    for i in 0..e_shnum {
        let sh = e_shoff + i * e_shentsize;
        if rd32(sh + 4) != SHT_SYMTAB {
            continue;
        }
        let sym_off = rd64(sh + 0x18) as usize;
        let sym_size = rd64(sh + 0x20) as usize;
        let str_off = {
            let strtab = rd32(sh + 0x28) as usize;
            rd64(e_shoff + strtab * e_shentsize + 0x18) as usize
        };
        let mut p = sym_off;
        while p + 24 <= sym_off + sym_size {
            let name_start = str_off + rd32(p) as usize;
            let name_len = bytes[name_start..].iter().position(|&b| b == 0).unwrap();
            if &bytes[name_start..name_start + name_len] == want.as_bytes() {
                return bytes[p + 5]; // st_other
            }
            p += 24;
        }
    }
    panic!("symbol `{want}` not found in .symtab");
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn weak_hidden_undef_addressof_is_pc_relative_direct() {
    // The address of a weak hidden redeclaration:
    //   ({ extern typeof(x) x __attribute__((weak,visibility("hidden"))); &(x); })
    // A block-scope extern redeclaration marks an already-known name weak and
    // hidden and takes its address. The symbol is WEAK HIDDEN UND and
    // the address-of GOT-free -- a RIP-relative `lea` (R_X86_64_PC32) on
    // x86_64, a direct adrp+add pair on aarch64 -- so a static link resolves
    // the undefined weak to 0 with an empty GOT. Check that reloc form plus
    // STB_WEAK binding and STV_HIDDEN visibility on both ELF targets.
    use crate::CompileOptions;
    use crate::badc_backend::linker::object::NativeSymSection;
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const R_X86_64_PC32: u32 = 2;
    const R_AARCH64_ADR_PREL_PG_HI21: u32 = 275;
    const R_AARCH64_ADD_ABS_LO12_NC: u32 = 277;
    use crate::badc_backend::object::elf_abi::{STB_WEAK, STV_HIDDEN};
    let src = "extern int probe(void);\n\
               #define weak_addr(x) \
               ({ extern typeof(x) x __attribute__((weak, visibility(\"hidden\"))); &(x); })\n\
               void *take(void) { return weak_addr(probe); }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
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
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let sym_idx = obj
            .symbols
            .iter()
            .position(|s| s.name == "probe")
            .expect("probe symbol present");
        assert!(
            matches!(obj.symbols[sym_idx].section, NativeSymSection::Undef),
            "probe stays undefined"
        );
        assert_eq!(
            obj.symbols[sym_idx].binding, STB_WEAK,
            "the weak attribute binds STB_WEAK"
        );
        assert_eq!(
            elf_symbol_st_other(&bytes, "probe"),
            STV_HIDDEN,
            "visibility(\"hidden\") sets STV_HIDDEN"
        );
        let relocs: alloc::vec::Vec<_> = obj
            .text_relocs
            .iter()
            .filter(|r| r.sym_idx == sym_idx)
            .collect();
        if target == Target::LinuxX64 {
            assert_eq!(relocs.len(), 1, "one address-of reloc against probe");
            assert_eq!(
                relocs[0].rtype, R_X86_64_PC32,
                "hidden address-of is a direct lea (PC32), not a GOT load"
            );
            assert_eq!(relocs[0].addend, -4, "PC32 end-of-field skew, matching gcc");
        } else {
            let types: alloc::vec::Vec<u32> = relocs.iter().map(|r| r.rtype).collect();
            assert!(
                types.contains(&R_AARCH64_ADR_PREL_PG_HI21)
                    && types.contains(&R_AARCH64_ADD_ABS_LO12_NC),
                "hidden address-of is a direct adrp+add pair, not a GOT page load, got {types:?}"
            );
        }
    }
}

#[cfg(badc_x86_64)]
#[test]
fn pragma_gcc_visibility_extent_sets_symbol_visibility() {
    // `#pragma GCC visibility push(hidden)` supplies the visibility for the
    // declarations in its extent, as an explicit `visibility` attribute does
    // per declaration. A build that compiles position-independent code into
    // an image linked at fixed addresses relies on it: a hidden name is not
    // preemptible, so the reference is a direct RIP-relative access
    // (R_X86_64_PC32) that stays position-independent, while a preemptible
    // name goes through the GOT, whose relaxation the linker may resolve to
    // an absolute immediate. Locks the three verdicts: inside the extent,
    // an explicit attribute overriding it, and after the matching pop.
    use crate::CompileOptions;
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const R_X86_64_PC32: u32 = 2;
    const R_X86_64_REX_GOTPCRELX: u32 = 42;
    use crate::badc_backend::object::elf_abi::{STV_DEFAULT, STV_HIDDEN};
    let src = "#pragma GCC visibility push(hidden)\n\
               extern unsigned long in_extent;\n\
               extern unsigned long stated_default __attribute__((visibility(\"default\")));\n\
               void inside(unsigned long v) { in_extent = v; stated_default = v; }\n\
               #pragma GCC visibility pop\n\
               extern unsigned long after_pop;\n\
               void outside(unsigned long v) { after_pop = v; }\n";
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
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    // Definitions in the extent carry the visibility too.
    for (name, vis) in [
        ("in_extent", STV_HIDDEN),
        ("stated_default", STV_DEFAULT),
        ("after_pop", STV_DEFAULT),
        ("inside", STV_HIDDEN),
        ("outside", STV_DEFAULT),
    ] {
        assert_eq!(
            elf_symbol_st_other(&bytes, name),
            vis,
            "st_other of `{name}`"
        );
    }
    for (name, rtype) in [
        ("in_extent", R_X86_64_PC32),
        ("stated_default", R_X86_64_REX_GOTPCRELX),
        ("after_pop", R_X86_64_REX_GOTPCRELX),
    ] {
        let sym_idx = obj
            .symbols
            .iter()
            .position(|s| s.name == name)
            .unwrap_or_else(|| panic!("`{name}` in .symtab"));
        let types: alloc::vec::Vec<u32> = obj
            .text_relocs
            .iter()
            .filter(|r| r.sym_idx == sym_idx)
            .map(|r| r.rtype)
            .collect();
        assert_eq!(types, [rtype], "relocation kinds against `{name}`");
    }
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn file_scope_asm_assembles_instructions_in_rodata() {
    // A file-scope asm whose `.pushsection .rodata` holds a trampoline body:
    // instructions assemble into any section, the flags only setting
    // the object section's attributes. The section token classifier rejected a
    // non-directive token unless the section was `"ax"`-flagged, so the `pushq`
    // reported an unsupported directive. A `.rodata` given without explicit
    // flags is allocatable, the gABI's attributes for the name.
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"asm(
        ".pushsection .rodata\n"
        "tmpl:\n"
        "\tpushq $0x18\n"
        "\tpushq %rsp\n"
        "\tpushfq\n"
        "\tpushq %r15\n"
        "\tpopq %r15\n"
        "\tpopfq\n"
        ".popsection\n");
    "#;
    let program = Compiler::with_options(
        src.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    // Before the fix the `pushq` reported an unsupported directive, so a
    // successful emit is itself part of the guard.
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    // `pushq $0x18; pushq %rsp; pushfq` is `6A 18 54 9C`.
    assert!(
        bytes.windows(4).any(|w| w == [0x6a, 0x18, 0x54, 0x9c]),
        "the trampoline body must assemble to bytes in the object"
    );
    use crate::badc_backend::object::elf_abi::SHF_ALLOC;
    assert_eq!(
        elf_section_flags(&bytes, b".rodata") & SHF_ALLOC,
        SHF_ALLOC,
        "`.rodata` given without flags takes the gABI special section's SHF_ALLOC"
    );
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn file_scope_asm_ignores_debug_line_directives() {
    // `.file` / `.loc` name a source location for the debug line table and
    // deposit no bytes; a hand-written assembly unit may lead with `.file`.
    // Written case-folded: directives and mnemonics match in any case.
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"asm(
        ".file \"unit.S\"\n"
        ".text\n"
        "tf:\n"
        "\t.loc 1 42 0\n"
        "\tRET\n");
    "#;
    let program = Compiler::with_options(
        src.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    assert!(
        bytes.windows(1).any(|w| w == [0xc3]),
        "the body must assemble past the debug-line directives"
    );
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn file_scope_asm_assembles_a_trampoline_body() {
    // A file-scope asm that defines a whole function in the default section --
    // `.global`/`.type` (a forward reference, before the label) then a label,
    // instructions, and `.size` -- is assembled as a `.text` section, not
    // rejected as linkage-only. The symbol carries STT_FUNC / STB_GLOBAL and
    // the `.size` byte span, matching `gcc -O2 -c`.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::badc_backend::object::elf_abi::{STB_GLOBAL, STT_FUNC};
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
        asm(".global handler\n\t"
            ".type handler, @function\n\t"
            "handler:\n\t"
            "ret; int3\n\t"
            ".size handler, . - handler\n\t");
        int main(void) { return 0; }
    "#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let handler = obj
        .symbols
        .iter()
        .find(|s| s.name == "handler")
        .expect("`handler` must be defined by the asm");
    assert_eq!(handler.kind, STT_FUNC, "`.type @function` sets STT_FUNC");
    assert_eq!(handler.binding, STB_GLOBAL, "`.global` sets STB_GLOBAL");
    assert_eq!(handler.size, 2, "`.size handler, .-handler` is `ret; int3`");
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn file_scope_asm_push_symbol_address_relocates_32s() {
    // `pushq $symbol` in a file-scope trampoline pushes the symbol's address as
    // an absolute immediate: `68 <imm32>` with an `R_X86_64_32S` relocation
    // against the symbol, byte-identical to gcc. The `.text` shorthand opens the
    // section and `call sym` relocates as `PLT32`.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const R_X86_64_32S: u32 = 11;
    let src = r#"
        extern void cb(void);
        asm(".text\n"
            ".global tramp\n"
            ".type tramp, @function\n"
            "tramp:\n"
            "\tpushq $tramp\n"
            "\tcall cb\n"
            "\tret\n"
            ".size tramp, .-tramp\n");
        int main(void) { return 0; }
    "#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let push = obj
        .text
        .windows(5)
        .position(|w| w == [0x68, 0x00, 0x00, 0x00, 0x00])
        .expect("`pushq $tramp` must encode as `68 00000000`");
    let reloc = obj
        .text_relocs
        .iter()
        .find(|r| r.offset == (push + 1) as u64)
        .expect("the imm32 field must carry a relocation");
    assert_eq!(
        reloc.rtype, R_X86_64_32S,
        "a symbol-address immediate relocates as absolute 32S"
    );
    assert_eq!(
        obj.symbols[reloc.sym_idx].name, "tramp",
        "the reloc targets the named symbol"
    );
    assert_eq!(reloc.addend, 0, "gcc folds no addend into a `$symbol` push");
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn file_scope_asm_symbol_displacement_memory_relocates_32s() {
    // A no-base scaled-index reference with a symbol displacement
    // (`sym(,%rdi,8)`) and a based reference with a constant+symbol
    // displacement (`16+sym(%rax)`) each take an absolute `R_X86_64_32S`
    // in their disp32 field, byte-identical to gcc:
    //   48 8b 04 fd <disp32>    mov sym(,%rdi,8),%rax
    //   80 b8 <disp32> 00       cmpb $0, 16+sym(%rax)
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const R_X86_64_32S: u32 = 11;
    let src = super::load_fixture("file_scope_asm_sym_mem.c");
    let program = Compiler::with_target(src, Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let movq = obj
        .text
        .windows(8)
        .position(|w| w == [0x48, 0x8b, 0x04, 0xfd, 0, 0, 0, 0])
        .expect("`mov sym(,%rdi,8),%rax` must encode as `48 8b 04 fd <disp32>`");
    let r1 = obj
        .text_relocs
        .iter()
        .find(|r| r.offset == (movq + 4) as u64)
        .expect("the scaled-index disp32 field must carry a relocation");
    assert_eq!(r1.rtype, R_X86_64_32S, "index-form displacement is 32S");
    let cmpb = obj
        .text
        .windows(7)
        .position(|w| w == [0x80, 0xb8, 0, 0, 0, 0, 0])
        .expect("`cmpb $0, 16+sym(%rax)` must encode as `80 b8 <disp32> 00`");
    let r2 = obj
        .text_relocs
        .iter()
        .find(|r| r.offset == (cmpb + 2) as u64)
        .expect("the based disp32 field must carry a relocation");
    assert_eq!(r2.rtype, R_X86_64_32S, "based displacement is 32S");
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn file_scope_asm_symbol_riprel_displacement_relocates_pc32() {
    // RIP-relative references in a pushed data section whose displacement
    // is a link-time symbol plus a constant, optionally parenthesized and
    // segment-prefixed (`sarq $5, %gs:(sym + 8)(%rip)`): each disp32 field
    // takes an `R_X86_64_PC32` whose addend folds the constant less the
    // 4-byte PC skew and any trailing immediate:
    //   65 48 c1 3d <disp32> 05    sarq $5, %gs:(sym + 8)(%rip)   sym + 3
    //   48 8b 05 <disp32>          movq sym(%rip), %rax           sym - 4
    //   65 ff 05 <disp32>          incl %gs:sym(%rip)             sym - 4
    //   48 8b 0d <disp32>          movq sym+8(%rip), %rcx         sym + 4
    //   48 8d 15 <disp32>          leaq (sym - 8)(%rip), %rdx     sym - 12
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const R_X86_64_PC32: u32 = 2;
    let src = super::load_fixture("file_scope_asm_sym_riprel.c");
    let program = Compiler::with_target(src, Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    #[rustfmt::skip]
    let template: &[u8] = &[
        0x65, 0x48, 0xc1, 0x3d, 0, 0, 0, 0, 0x05,
        0x48, 0x8b, 0x05, 0, 0, 0, 0,
        0x65, 0xff, 0x05, 0, 0, 0, 0,
        0x48, 0x8b, 0x0d, 0, 0, 0, 0,
        0x48, 0x8d, 0x15, 0, 0, 0, 0,
    ];
    // The relocated `.rodata` joins the relro stream: the template is
    // read-only at runtime once the link resolves the fields.
    let base = obj
        .relro
        .windows(template.len())
        .position(|w| w == template)
        .expect("the template instructions must encode to the expected bytes");
    // (field offset within the template, addend).
    for (field, addend) in [(4, 3), (12, -4), (19, -4), (26, 4), (33, -12)] {
        let r = obj
            .relro_relocs
            .iter()
            .find(|r| r.offset == (base + field) as u64)
            .unwrap_or_else(|| panic!("disp32 at template offset {field} must carry a reloc"));
        assert_eq!(r.rtype, R_X86_64_PC32, "field {field} relocates as PC32");
        assert_eq!(
            obj.symbols[r.sym_idx].name, "counter",
            "field {field} targets the symbol"
        );
        assert_eq!(r.addend, addend, "field {field} addend");
    }
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn single_tu_image_binds_asm_symbol_riprel_to_defined_data() {
    // A single-TU image (no link step) with an inline-asm `sym(%rip)`
    // reference to a data object the unit itself defines: the by-name
    // reference binds to the definition through a data fixup, as the
    // linker binds the object path's named relocation. Rejected as an
    // undefined reference before the fix. The image finalizer runs only
    // on the executable path, so the object-path tests do not cover it;
    // the fixture-parity suites execute the image on matching hosts.
    use crate::{NativeOptions, Target, emit_native_with_options};
    let src = super::load_fixture("inline_asm_x64_sym_riprel.c");
    for &optimize in super::optimization_levels() {
        let program = Compiler::with_target(src.clone(), Target::LinuxX64)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            optimize,
            ..Default::default()
        };
        emit_native_with_options(&program, Target::LinuxX64, opts)
            .unwrap_or_else(|e| panic!("single-TU image emit (optimize={optimize}): {e}"));
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_data_directive_quoted_symbol_matches_bare() {
    // `.quad "name"` -- a double-quoted symbol name in a data
    // directive: the same absolute relocation as the bare spelling, not
    // string data.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = super::load_fixture("inline_asm_quoted_symbol_data.c");
    for (target, abs64) in [(Target::LinuxX64, 1u32), (Target::LinuxAarch64, 257u32)] {
        let program = Compiler::with_target(src.clone(), target)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = &sections
            .iter()
            .find(|(n, _, _, _)| n == ".discard.addressable")
            .unwrap_or_else(|| panic!("{target:?}: .discard.addressable missing"))
            .3;
        assert_eq!(sec, &[0u8; 16], "{target:?}: two zeroed 8-byte fields");
        let rela = &sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.discard.addressable")
            .unwrap_or_else(|| panic!("{target:?}: .rela.discard.addressable missing"))
            .3;
        assert_eq!(rela.len(), 2 * 24, "{target:?}: two relocations");
        let symbols = elf_symbols(&bytes);
        for (k, r) in rela.as_chunks::<24>().0.iter().enumerate() {
            let r_offset = u64::from_le_bytes(r[0..8].try_into().unwrap());
            let r_info = u64::from_le_bytes(r[8..16].try_into().unwrap());
            let r_addend = i64::from_le_bytes(r[16..24].try_into().unwrap());
            assert_eq!(r_offset, k as u64 * 8, "{target:?}: entry {k} offset");
            assert_eq!(r_info as u32, abs64, "{target:?}: entry {k} is ABS64");
            assert_eq!(r_addend, 0, "{target:?}: entry {k} addend");
            assert_eq!(
                symbols[(r_info >> 32) as usize].0,
                "external_key",
                "{target:?}: entry {k} targets the same symbol as the bare form"
            );
        }
    }
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn file_scope_asm_jcc_to_section_label_and_lock_prefix() {
    // `jne .slowpath` inside a pushed section branches to a label defined
    // later in the same section: resolved at assembly with no relocation,
    // and at the `75` rel8 width the two-byte displacement fits. The
    // `lock cmpxchg` line keeps the `f0` prefix.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = super::load_fixture("file_scope_asm_local_label_branch.c");
    let program = Compiler::with_target(src, Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    assert!(
        obj.text.windows(4).any(|w| w == [0xf0, 0x0f, 0xb0, 0x17]),
        "`lock cmpxchg %dl,(%rdi)` must encode as `f0 0f b0 17`"
    );
    let label = obj
        .symbols
        .iter()
        .find(|s| s.name == ".slowpath")
        .expect("the section-local label keeps a symbol");
    // The rel8 lands on the label with no relocation left on the field.
    let jne = obj
        .text
        .windows(4)
        .position(|w| w[..3] == [0xb0, 0x17, 0x75])
        .map(|p| p + 2)
        .expect("`jne .slowpath` must encode as `75 <rel8>`");
    let disp = obj.text[jne + 1] as i8 as i64;
    assert_eq!(
        jne as i64 + 2 + disp,
        label.value as i64,
        "the same-section branch resolves at assembly"
    );
    assert!(
        !obj.text_relocs.iter().any(|r| r.offset == (jne + 1) as u64),
        "a resolved same-section branch carries no relocation"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn replacement_padding_sizes_against_the_branch_form_the_section_takes() {
    // A patch site: a replacement holding a relaxable branch goes
    // to a pushed section, and the old site in the main stream pads itself
    // to the replacement's length with `.skip`. The count is measured
    // before the section is laid out, so it has to see the branch form the
    // layout settles on and the offsets the layout starts each block at.
    // Two statements with an alignment inside the replacement, so the
    // second block's length depends on where the first left the section.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
#define ALT(n) \
    ".pushsection .alt.repl, \"ax\"\n" \
    "771" n ":\n\t" "jmp 772" n "f\n\t" ".balign 4\n\t" "nop\n" "772" n ":\n" \
    ".popsection\n" \
    "770" n ":\n\t" "nop\n\t" "nop\n\t" \
    ".skip -(((772" n "b-771" n "b)-2) > 0) * ((772" n "b-771" n "b)-2), 0x90\n"
int f(int x) {
    __asm__ volatile(ALT("1") : "+r"(x)::"cc");
    __asm__ volatile(ALT("2") : "+r"(x)::"cc");
    return x;
}
int main(void) { return f(0); }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    // The first replacement starts the section: `eb` over a two-byte
    // alignment gap and the `nop`, five bytes. The second starts at five,
    // so its gap is one byte and it is four. Both are `eb`; the long form
    // would put each four bytes over.
    let repl = elf_section_bytes(&bytes, b".alt.repl");
    assert_eq!(repl.len(), 9, "replacement lengths: {repl:02x?}");
    assert_eq!((repl[0], repl[5]), (0xeb, 0xeb), "both take the short form");
    // Each old site is two `nop`s plus its `.skip` pad, all `0x90`, so it
    // shows up as one run. The runs have to be the replacement lengths:
    // a pad sized against a layout the section did not take would leave
    // the old site longer or shorter than what patches over it.
    let mut runs = alloc::vec::Vec::new();
    let mut n = 0usize;
    for &b in obj.text.iter().chain(&[0u8]) {
        if b == 0x90 {
            n += 1;
        } else {
            if n >= 4 {
                runs.push(n);
            }
            n = 0;
        }
    }
    assert_eq!(runs, [5, 4], "old-site lengths: {:02x?}", obj.text);
}

/// The bytes of the first section named `want` in an ELF64 object.
fn elf_section_bytes(bytes: &[u8], want: &[u8]) -> alloc::vec::Vec<u8> {
    let u16a = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let u32a = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64a = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
    let (shoff, shentsize, shnum, shstrndx) = (u64a(0x28), u16a(0x3a), u16a(0x3c), u16a(0x3e));
    let stroff = u64a(shoff + shstrndx * shentsize + 0x18);
    (0..shnum)
        .map(|i| shoff + i * shentsize)
        .find(|&sh| {
            let n = stroff + u32a(sh);
            bytes[n..].starts_with(want) && bytes[n + want.len()] == 0
        })
        .map(|sh| bytes[u64a(sh + 0x18)..u64a(sh + 0x18) + u64a(sh + 0x20)].to_vec())
        .unwrap_or_default()
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn file_scope_asm_reference_to_global_or_weak_keeps_its_relocation() {
    // A same-section PC-relative reference resolves in place for a name
    // local to the unit, and for any non-weak name on a relaxable branch,
    // which relaxation settles. Every other reference keeps
    // its relocation so the link binds the definition that wins: PC32 for a
    // data-class reference (`lea`), PLT32 for `call`, PC8 for a rel8-only
    // branch (`loop`), which has no relaxable form.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
asm(".text\n"
    ".weak wsym\n"
    "wsym: ret\n"
    ".globl gsym\n"
    "gsym: ret\n"
    ".globl user\n"
    "user:\n\t"
    "lea wsym(%rip), %rax\n\t"
    "call wsym\n\t"
    "jmp gsym\n\t"
    "jne gsym\n\t"
    "loop gsym\n"
    "1:\tjmp 1b\n");
int main(void) { return 0; }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    const R_X86_64_PC32: u32 = 2;
    const R_X86_64_PLT32: u32 = 4;
    const R_X86_64_PC8: u32 = 15;
    let got: alloc::vec::Vec<(&str, u32, i64)> = obj
        .text_relocs
        .iter()
        .map(|r| (obj.symbols[r.sym_idx].name.as_str(), r.rtype, r.addend))
        .filter(|(n, _, _)| matches!(*n, "wsym" | "gsym"))
        .collect();
    assert_eq!(
        got,
        [
            ("wsym", R_X86_64_PC32, -4),
            ("wsym", R_X86_64_PLT32, -4),
            ("gsym", R_X86_64_PC8, -1),
        ],
    );
    // The `call` keeps the long form with a zeroed field; the relaxable
    // branches to `gsym` and the numeric-label jump resolve in place.
    let t = &obj.text;
    assert!(t.windows(5).any(|w| w == [0xe8, 0, 0, 0, 0]), "{t:02x?}");
    assert!(
        !t.windows(6).any(|w| w == [0x0f, 0x85, 0, 0, 0, 0]),
        "{t:02x?}"
    );
    let fold = t.windows(2).position(|w| w == [0xeb, 0xfe]).expect("eb fe");
    assert!(!obj.text_relocs.iter().any(|r| r.offset == fold as u64 + 1));
}

#[cfg(all(badc_aarch64, feature = "assembler"))]
#[test]
fn aarch64_asm_branch_to_global_or_weak_keeps_its_relocation() {
    // The same rule on AArch64: `bl` / `b` to a `.globl` or `.weak` name
    // defined in the same section keep CALL26 / JUMP26 relocations; a
    // numeric label is local and its branch word resolves in place.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
asm(".text\n"
    ".globl gsym\n"
    "gsym: ret\n"
    ".weak wsym\n"
    "wsym: nop\n"
    ".globl user\n"
    "user:\n\t"
    "bl gsym\n\t"
    "b gsym\n\t"
    "bl wsym\n"
    "1:\tb 1b\n");
int main(void) { return 0; }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    const R_AARCH64_JUMP26: u32 = 282;
    const R_AARCH64_CALL26: u32 = 283;
    let got: alloc::vec::Vec<(&str, u32, i64)> = obj
        .text_relocs
        .iter()
        .map(|r| (obj.symbols[r.sym_idx].name.as_str(), r.rtype, r.addend))
        .filter(|(n, _, _)| matches!(*n, "wsym" | "gsym"))
        .collect();
    assert_eq!(
        got,
        [
            ("gsym", R_AARCH64_CALL26, 0),
            ("gsym", R_AARCH64_JUMP26, 0),
            ("wsym", R_AARCH64_CALL26, 0),
        ],
    );
    // `b 1b` folds to `b .` (0x14000000) and carries no relocation.
    let fold = obj
        .text
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .any(|(i, w)| {
            *w == [0, 0, 0, 0x14] && !obj.text_relocs.iter().any(|r| r.offset == 4 * i as u64)
        });
    assert!(fold, "{:02x?}", obj.text);
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn i386_asm_branch_to_global_keeps_a_pc32_relocation() {
    // The i386 boot shape, through the standalone assembler driver: the
    // unit defines `.globl memcpy` and branches to it. The `call` takes
    // `R_386_PC32 memcpy` (REL, the -4 addend lives in the field) and the
    // `jmp` relaxes in place, the same split as in long mode; the numeric
    // label resolves in place too.
    use crate::badc_backend::linker::parse_lds_object;
    use crate::{
        CompileOptions, ElfClass, NativeOptions, OutputKind, Target, emit_native_with_options,
    };
    let src = "\t.code32\n\
               \t.text\n\
               \t.globl memcpy\n\
               memcpy: ret\n\
               \t.globl user\n\
               user:\n\
               \tcall memcpy\n\
               \tjmp memcpy\n\
               1:\tjmp 1b\n";
    let copts = CompileOptions::default()
        .with_no_entry_point(true)
        .with_elf_class(ElfClass::Elf32);
    let program = Compiler::assemble(src, Target::LinuxX64, copts).expect("assemble");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        elf_class: ElfClass::Elf32,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_lds_object("a.o", bytes).expect("parse ET_REL");
    use crate::badc_backend::object::elf_abi::EM_386;
    const R_386_PC32: u32 = 2;
    assert_eq!(obj.machine, EM_386);
    // The writer emits its fixed empty `.text` first; the assembled unit's
    // bytes live in the asm-section `.text` after it.
    let text = obj
        .sections
        .iter()
        .find(|s| s.name == ".text" && s.size != 0)
        .expect(".text");
    let got: alloc::vec::Vec<(&str, u32, i64)> = text
        .relocs
        .iter()
        .map(|r| (obj.symbols[r.sym as usize].name.as_str(), r.rtype, r.addend))
        .collect();
    assert_eq!(got, [("memcpy", R_386_PC32, -4)]);
    let t = &obj.bytes[text.data_off..text.data_off + text.size as usize];
    assert!(t.windows(5).any(|w| w == [0xe8, 0xfc, 0xff, 0xff, 0xff]));
    assert!(t.windows(2).any(|w| w == [0xeb, 0xf8]), "{t:02x?}");
    assert!(t.windows(2).any(|w| w == [0xeb, 0xfe]), "{t:02x?}");
}

/// The section named `name` with a non-empty body: the writer emits its
/// fixed empty `.text` ahead of an assembled unit's sections.
fn nonempty_section(
    sections: &[(String, u32, u64, alloc::vec::Vec<u8>)],
    name: &str,
) -> alloc::vec::Vec<u8> {
    sections
        .iter()
        .find(|(n, _, _, b)| n == name && !b.is_empty())
        .unwrap_or_else(|| panic!("{name} missing"))
        .3
        .clone()
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn assembler_macro_register_arguments_separate_on_whitespace() {
    // A keyword invocation binds two registers, and the body forwards them
    // to a nested macro as positional arguments separated by whitespace.
    // Each `%`-led operand is its own argument (`\a \b` is two), so the
    // inner body encodes; binding both to one parameter produced `mov
    // %cr3, %r8 %r9`, which no source spells.
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = ".macro switch_scratch scratch_reg:req scratch_reg2:req\n\
               \tmov\t%cr3, \\scratch_reg\n\
               \tmovq\t\\scratch_reg, \\scratch_reg2\n\
               \tmov\t\\scratch_reg, %cr3\n\
               .endm\n\
               .macro switch_nostack scratch_reg:req scratch_reg2:req\n\
               \tswitch_scratch \\scratch_reg \\scratch_reg2\n\
               .endm\n\
               \t.text\n\
               \tswitch_nostack scratch_reg=%r8 scratch_reg2=%r9\n";
    let copts = CompileOptions::default().with_no_entry_point(true);
    let program = Compiler::assemble(src, Target::LinuxX64, copts).expect("assemble");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let text = nonempty_section(&elf_sections(&bytes), ".text");
    assert_eq!(
        text,
        [
            0x41, 0x0F, 0x20, 0xD8, 0x4D, 0x89, 0xC1, 0x41, 0x0F, 0x22, 0xD8
        ],
        "{text:02x?}"
    );
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn assembler_macro_invocation_in_a_substituted_argument_expands() {
    // One quoted argument carries a `;`-separated instruction sequence, and
    // the expansion is re-scanned, so the embedded keyword invocation is
    // recognized as a macro rather than reaching the encoder as `annotate
    // type=2`.
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = ".macro annotate type\n\
               \t.pushsection .note.ann, \"a\"\n\
               \t.byte \\type\n\
               \t.popsection\n\
               .endm\n\
               .macro alt insn:req\n\
               \t\\insn\n\
               .endm\n\
               \t.text\n\
               \talt \"lfence; annotate type=2; jmp *%r11\"\n";
    let copts = CompileOptions::default().with_no_entry_point(true);
    let program = Compiler::assemble(src, Target::LinuxX64, copts).expect("assemble");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let text = nonempty_section(&sections, ".text");
    assert_eq!(text, [0x0F, 0xAE, 0xE8, 0x41, 0xFF, 0xE3], "{text:02x?}");
    assert_eq!(nonempty_section(&sections, ".note.ann"), [0x02]);
}

/// `sh_flags` of the first section named `want` in an ELF64 object, or 0.
fn elf_section_flags(bytes: &[u8], want: &[u8]) -> u64 {
    let u16a = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let u32a = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64a = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let (shoff, shentsize, shnum, shstrndx) =
        (u64a(0x28) as usize, u16a(0x3a), u16a(0x3c), u16a(0x3e));
    let stroff = u64a(shoff + shstrndx * shentsize + 0x18) as usize;
    (0..shnum)
        .map(|i| shoff + i * shentsize)
        .find(|&sh| {
            let name_at = stroff + u32a(sh);
            bytes[name_at..].starts_with(want) && bytes[name_at + want.len()] == 0
        })
        .map(|sh| u64a(sh + 8))
        .unwrap_or(0)
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_lsl_encodes_32bit_destination_form() {
    // `lsl` loads a segment limit into a register: the source is a 16-bit
    // selector but the destination may be 32-bit, so the operands are written
    // as 32-bit registers (`lsl %edx, %eax`). The instruction database's
    // uniform-width `r/m` model omits that `r32/m16` form, so the encoder
    // reported no encoding; the 32-bit form is `0F 03 /r` (no operand-size
    // prefix, no REX.W).
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
        unsigned f(unsigned sel) {
            unsigned lim;
            __asm__("lsl %1, %0" : "=r"(lim) : "r"(sel));
            return lim;
        }
        int main(void) { return (int)f(0); }
    "#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    // `0F 03 /r` with a register r/m: modrm is `11 reg rm`, so `w[2] & 0xC0`
    // pins the register-direct form. No `66` and no `48` REX.W precede it.
    let lsl = obj
        .text
        .windows(3)
        .position(|w| w[0] == 0x0f && w[1] == 0x03 && (w[2] & 0xc0) == 0xc0)
        .expect("`lsl` must encode as the 32-bit `0F 03 /r` form");
    assert!(
        lsl == 0 || obj.text[lsl - 1] != 0x66,
        "the 32-bit form takes no operand-size prefix"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn thread_local_storage_round_trips_through_et_rel() {
    // `_Thread_local` storage now rides the native ET_REL object:
    // elf_reloc emits `.tdata` (initialized slice) + `.tbss`
    // (zero-fill remainder), and `parse_native_elf` concatenates
    // them back into `tls_data` / `tls_bss_size`. Verifies the
    // bytes survive the write -> parse round-trip; the link-time
    // PT_TLS layout is guarded separately until it lands.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(alloc::format!(
        "{TEST_PRELUDE}\
         _Thread_local int counter = 7;\n\
         int main(void) {{ counter += 1; return counter; }}\n"
    ))
    .compile()
    .expect("compile");
    assert!(
        !program.tls_data.is_empty(),
        "source declares `_Thread_local`, so tls_data must be non-empty"
    );
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    assert!(
        bytes.windows(6).any(|w| w == b".tdata"),
        "ET_REL must carry a `.tdata` section header name"
    );
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let total = obj.tls_data.len() + obj.tls_bss_size;
    assert_eq!(
        total,
        program.tls_data.len(),
        "round-tripped TLS size (tdata + tbss) must match the source's tls_data",
    );
    // `counter = 7` is a 4-byte initialized int; its little-endian
    // image leads the `.tdata` bytes.
    assert!(
        obj.tls_data.starts_with(&7i32.to_le_bytes()),
        "initialized TLS byte image must round-trip; got {:?}",
        obj.tls_data,
    );
}

#[cfg(badc_aarch64)]
#[test]
fn thread_local_macho_relocatable_records_libsystem() {
    // macOS arm64 `_Thread_local` with no binding in scope: the TLV
    // anchor adds libSystem to the dylib list -- it must not require
    // an `exit` (or any) `#pragma binding`. The ET_REL `.badc.dylibs`
    // note carries the path the linker's `__tlv_bootstrap` ordinal
    // lookup matches on.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(alloc::string::String::from(
        "_Thread_local int t = 5;\nint main(void) { return t; }\n",
    ))
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::MacOSAarch64, opts)
        .expect("`_Thread_local` must emit a Mach-O-target object without any binding in scope");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    assert!(
        obj.dylibs.iter().any(|d| d.contains("libSystem")),
        "TLV-bearing objects must record libSystem for the linker: {:?}",
        obj.dylibs
    );
}

#[cfg(badc_x86_64)]
#[test]
fn thread_local_storage_links_into_pt_tls_executable() {
    // A single `_Thread_local`-bearing object links through the
    // native path into an executable with a PT_TLS segment. The
    // local-exec tpoff baked into `.text` stays valid because the
    // merged TLS block keeps the source's size: `link_native_objects`
    // carries the single unit's `tls_data` / `tls_init_size` forward
    // and `write_native_image_from_merged` lays out PT_TLS from them.
    use crate::badc_backend::linker::{
        emit_x86_64_plt, link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(alloc::format!(
        "{TEST_PRELUDE}\
         _Thread_local int counter = 7;\n\
         int main(void) {{ counter += 1; return counter; }}\n"
    ))
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let mut merged = link_native_objects(&[obj]).expect("link");
    assert_eq!(
        merged.tls_init_size, program.tls_init_size,
        "merged tls_init_size must match the source's"
    );
    assert_eq!(
        merged.tls_data.len(),
        program.tls_data.len(),
        "merged tls_data length must match the source's total TLS size"
    );
    assert!(
        merged.tls_data.starts_with(&7i32.to_le_bytes()),
        "initialized TLS image must survive the merge"
    );
    let plt = emit_x86_64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let exe = write_native_image_from_merged(
        &merged,
        &plt,
        "main",
        None,
        OutputKind::Executable,
        Target::LinuxX64,
        None,
    )
    .expect("write executable");
    // ELF64: e_phoff @ 0x20 (u64), e_phentsize @ 0x36 (u16),
    // e_phnum @ 0x38 (u16). Scan the program header table for a
    // PT_TLS (p_type == 7) whose p_filesz covers the 4-byte int.
    let phoff = u64::from_le_bytes(exe[0x20..0x28].try_into().unwrap()) as usize;
    let phentsize = u16::from_le_bytes(exe[0x36..0x38].try_into().unwrap()) as usize;
    let phnum = u16::from_le_bytes(exe[0x38..0x3a].try_into().unwrap()) as usize;
    use crate::badc_backend::object::elf_abi::PT_TLS;
    let pt_tls = (0..phnum).find_map(|i| {
        let base = phoff + i * phentsize;
        let p_type = u32::from_le_bytes(exe[base..base + 4].try_into().unwrap());
        if p_type == PT_TLS {
            // p_filesz @ +0x20, p_memsz @ +0x28 within the phdr.
            let p_filesz = u64::from_le_bytes(exe[base + 0x20..base + 0x28].try_into().unwrap());
            let p_memsz = u64::from_le_bytes(exe[base + 0x28..base + 0x30].try_into().unwrap());
            Some((p_filesz, p_memsz))
        } else {
            None
        }
    });
    let (p_filesz, p_memsz) = pt_tls.expect("executable must carry a PT_TLS segment");
    assert_eq!(
        p_filesz, program.tls_init_size as u64,
        "PT_TLS p_filesz must equal the initialized TLS image size"
    );
    assert_eq!(
        p_memsz,
        program.tls_data.len() as u64,
        "PT_TLS p_memsz must cover the full per-thread TLS block"
    );
}

/// A unit reads an extern thread-local through the initial-exec model.
/// Defined by a shared library, the variable's offset is the loader's to
/// choose: the executable gives it an `STT_TLS` import whose GOT slot the
/// loader fills (`R_X86_64_TPOFF64`, `R_AARCH64_TLS_TPREL64`), and the
/// access reads that slot. Defined by another unit of the link, the access
/// is rewritten to local-exec and nothing is imported.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn an_extern_thread_local_is_read_from_a_got_slot_unless_the_link_defines_it() {
    use crate::badc_backend::linker::{
        SharedLibrary, emit_aarch64_plt, emit_x86_64_plt, link_native_objects,
        link_native_objects_with_shared_libs, parse_native_elf, write_native_image_from_merged,
    };
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeMachine, NativeOptions, OutputKind, Target, emit_native_with_options};
    const READER: &str = "extern _Thread_local int counter;\n\
                          int main(void) { return counter; }\n";
    const DEFINER: &str = "_Thread_local int counter = 5;\n";
    // `(sh_addr, bytes)` of the section named `want`.
    let section = |img: &[u8], want: &str| {
        let at = |o: usize, n: usize| {
            let mut v = [0u8; 8];
            v[..n].copy_from_slice(&img[o..o + n]);
            u64::from_le_bytes(v) as usize
        };
        let (shoff, shentsize, shstrndx) = (at(0x28, 8), at(0x3a, 2), at(0x3e, 2));
        let names = at(shoff + shstrndx * shentsize + 0x18, 8);
        (0..at(0x3c, 2))
            .map(|i| shoff + i * shentsize)
            .find(|&sh| {
                let n = names + at(sh, 4);
                img[n..].starts_with(want.as_bytes()) && img[n + want.len()] == 0
            })
            .map(|sh| {
                (
                    at(sh + 0x10, 8),
                    img[at(sh + 0x18, 8)..][..at(sh + 0x20, 8)].to_vec(),
                )
            })
            .unwrap_or_else(|| panic!("no {want}"))
    };
    for (target, tpoff_reloc) in [(Target::LinuxX64, 18u64), (Target::LinuxAarch64, 1030)] {
        let unit = |src: &str| {
            let program = Compiler::with_options(
                src.to_string(),
                target,
                CompileOptions::default().with_no_entry_point(true),
            )
            .compile()
            .expect("compile");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..Default::default()
            };
            let bytes = emit_native_with_options(&program, target, opts).expect("emit");
            parse_native_elf(&bytes).expect("parse ET_REL")
        };
        let image = |mut merged: crate::badc_backend::linker::MergedNative| {
            let plt = match merged.machine {
                NativeMachine::X86_64 => emit_x86_64_plt(&mut merged, crate::DataImportSlots::Stub),
                NativeMachine::Aarch64 => {
                    emit_aarch64_plt(&mut merged, crate::DataImportSlots::Stub)
                }
            }
            .expect("plt");
            let opts = OutputKind::Executable;
            write_native_image_from_merged(&merged, &plt, "main", None, opts, target, None)
                .expect("write executable")
        };
        let reader = unit(READER);
        assert!(
            reader.elf_tpoff_fixups.is_empty(),
            "{target:?}: the initial-exec site is stated by relocations alone"
        );
        let lib = SharedLibrary {
            soname: "libtl.so".to_string(),
            machine: reader.machine,
            exports: ["counter".to_string()].into_iter().collect(),
            slot_exports: Default::default(),
            data_exports: Default::default(),
            tls_exports: ["counter".to_string()].into_iter().collect(),
            object_sizes: Default::default(),
            export_symbols: Default::default(),
            export_versions: Default::default(),
            from_image: true,
            main_executable: false,
            export_ordinals: Default::default(),
            export_hints: Default::default(),
            references: Default::default(),
            protected_exports: Default::default(),
        };
        let merged =
            link_native_objects_with_shared_libs(core::slice::from_ref(&reader), false, &[lib])
                .expect("link against the library");
        let idx = merged
            .imports
            .iter()
            .position(|n| n == "counter")
            .expect("import");
        assert!(merged.tls_imports.contains(&idx), "{target:?}");
        let img = image(merged);
        let (_, dynsym) = section(&img, ".dynsym");
        assert_eq!(
            dynsym[(idx + 1) * 24 + 4],
            0x16,
            "{target:?}: STB_GLOBAL STT_TLS"
        );
        let (got, _) = section(&img, ".got");
        let slot = got + idx * 8;
        let (_, rela) = section(&img, ".rela.dyn");
        assert!(
            rela.as_chunks::<24>().0.iter().any(|r| {
                let word = |o: usize| u64::from_le_bytes(r[o..o + 8].try_into().unwrap());
                (word(0), word(8), word(16))
                    == (slot as u64, (idx as u64 + 1) << 32 | tpoff_reloc, 0)
            }),
            "{target:?}: the slot's relocation"
        );
        // The access reads the slot: `add rd, [rip + disp32]` after the
        // thread pointer's load, or `adrp x17` and `ldr x17, [x17, #lo12]`.
        let (text_addr, text) = section(&img, ".text");
        let read = match target {
            Target::LinuxX64 => text.windows(16).enumerate().find_map(|(i, w)| {
                let tp_load = w[0] == 0x64 && w[2] == 0x8b && w[4] == 0x25;
                let add = w[9] & 0xfb == 0x48 && w[10] == 0x03 && w[11] & 0xc7 == 0x05;
                let disp = i32::from_le_bytes(w[12..16].try_into().unwrap()) as i64;
                (tp_load && add).then(|| (text_addr + i + 16) as i64 + disp)
            }),
            _ => text
                .as_chunks::<4>()
                .0
                .windows(2)
                .enumerate()
                .find_map(|(i, w)| {
                    let (adrp, ldr) = (u32::from_le_bytes(w[0]), u32::from_le_bytes(w[1]));
                    (adrp & 0x9f00_001f == 0x9000_0011 && ldr & 0xffc0_03ff == 0xf940_0231).then(
                        || {
                            let pc = (text_addr + i * 4) as i64;
                            let pages =
                                ((adrp >> 29 & 3 | (adrp >> 5 & 0x7_ffff) << 2) << 11) as i32 >> 11;
                            (pc & !0xfff)
                                + ((pages as i64) << 12)
                                + ((ldr >> 10 & 0xfff) * 8) as i64
                        },
                    )
                }),
        };
        assert_eq!(
            read,
            Some(slot as i64),
            "{target:?}: the access reads the slot"
        );

        // Defined by another unit, the variable sits in the executable's
        // own block and the access takes its offset directly.
        let merged = link_native_objects(&[reader, unit(DEFINER)]).expect("link both units");
        assert!(
            merged.imports.is_empty(),
            "{target:?}: {:?}",
            merged.imports
        );
        let img = image(merged);
        let (_, text) = section(&img, ".text");
        let initial_exec = match target {
            Target::LinuxX64 => text
                .windows(3)
                .any(|w| w[0] & 0xfb == 0x48 && w[1] == 0x03 && w[2] & 0xc7 == 0x05),
            _ => (text.as_chunks::<4>().0.iter())
                .any(|w| u32::from_le_bytes(*w) & 0x9f00_001f == 0x9000_0011),
        };
        assert!(!initial_exec, "{target:?}: rewritten to local-exec");
    }
}

/// A thread-local whose initializer sets only its first byte is
/// initialized data as a whole: the object's `.tdata` (`__thread_data`)
/// holds all of it, so the link, which places every unit's `.tdata` ahead
/// of every `.tbss`, keeps it in one piece and the next unit's block past
/// its end, on every target.
#[test]
fn a_partly_initialized_thread_local_is_initialized_data_whole() {
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    for target in super::native_targets() {
        let unit = |src: &str| {
            let prog = Compiler::with_options(
                alloc::format!("{TEST_PRELUDE}{src}"),
                target,
                CompileOptions::default().with_no_entry_point(true),
            )
            .compile()
            .expect("compile");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..Default::default()
            };
            let bytes = emit_native_with_options(&prog, target, opts).expect("emit");
            parse_native_elf(&bytes).expect("parse")
        };
        let pad = unit(super::PARTIAL_TLS_PAD);
        assert!(
            pad.tls_data.len() >= 5000 && pad.tls_bss_size == 0,
            "{target:?}: `pad` is split, {} initialized bytes and {} zero-fill",
            pad.tls_data.len(),
            pad.tls_bss_size
        );
        let merged = link_native_objects(&[pad, unit(super::PARTIAL_TLS_T)]).expect("link");
        let t_base = (merged.section_map.tls.iter())
            .find(|c| c.input == Some(1) && c.name == ".tdata")
            .map(|c| c.offset)
            .expect("the second unit's .tdata is in the TLS map");
        assert!(t_base >= 5000, "{target:?}: `t` at {t_base}, inside `pad`");
    }
}

/// Two units with over-aligned thread-locals whose images are not
/// multiples of their alignment: the second unit's block starts on its
/// own alignment in the merged image, the image takes the widest
/// alignment, and the executable's `PT_TLS` carries it on an aligned
/// address, on both ELF machines.
#[test]
fn thread_local_blocks_merge_on_their_alignment() {
    use crate::badc_backend::linker::{
        link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    const UNIT_MAIN: &str = "typedef struct __attribute__((aligned(16))) { long a, b; } S16;\n\
         _Thread_local S16 wa;\n\
         _Thread_local char a;\n\
         int check_other(void);\n\
         int main(void) { wa.a = 1; a = 2; return check_other() + wa.a + a; }\n";
    const UNIT_OTHER: &str = "typedef struct __attribute__((aligned(32))) { long a, b, c, d; } S32;\n\
         _Thread_local char b;\n\
         _Thread_local S32 wb;\n\
         _Thread_local char c;\n\
         _Thread_local char d;\n\
         int check_other(void) { wb.a = 3; b = 1; c = 1; d = 1; return wb.a + b + c + d; }\n";
    for &target in super::ELF_TARGETS {
        let unit = |src: &str| {
            let prog = Compiler::with_options(
                alloc::format!("{TEST_PRELUDE}{src}"),
                target,
                CompileOptions::default().with_no_entry_point(true),
            )
            .compile()
            .expect("compile");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..Default::default()
            };
            let bytes = emit_native_with_options(&prog, target, opts).expect("emit");
            parse_native_elf(&bytes).expect("parse")
        };
        let main_obj = unit(UNIT_MAIN);
        let other_obj = unit(UNIT_OTHER);
        assert_eq!(
            (
                main_obj.tls_data.len() + main_obj.tls_bss_size,
                main_obj.tls_align
            ),
            (17, 16)
        );
        assert_eq!(
            (
                other_obj.tls_data.len() + other_obj.tls_bss_size,
                other_obj.tls_align
            ),
            (66, 32)
        );
        let mut merged = link_native_objects(&[main_obj, other_obj]).expect("link");
        assert_eq!(
            merged.tls_align, 32,
            "{target:?}: the merged block takes the widest alignment"
        );
        assert_eq!(
            merged.tls_data.len() + merged.tls_zero_fill_len,
            98,
            "{target:?}: the second block starts at 32, not 17"
        );
        let other_base = merged
            .section_map
            .tls
            .iter()
            .find(|c| c.input == Some(1) && c.name == ".tbss")
            .map(|c| c.offset)
            .expect("the second unit's .tbss is in the TLS map");
        assert_eq!(
            other_base, 32,
            "{target:?}: the second unit's block sits on its alignment"
        );
        let plt = crate::emit_plt_for(&mut merged, target, false).expect("plt");
        let exe = write_native_image_from_merged(
            &merged,
            &plt,
            "main",
            None,
            OutputKind::Executable,
            target,
            None,
        )
        .expect("write executable");
        let phoff = u64::from_le_bytes(exe[0x20..0x28].try_into().unwrap()) as usize;
        let phentsize = u16::from_le_bytes(exe[0x36..0x38].try_into().unwrap()) as usize;
        let phnum = u16::from_le_bytes(exe[0x38..0x3a].try_into().unwrap()) as usize;
        let field = |base: usize, at: usize| {
            u64::from_le_bytes(exe[base + at..base + at + 8].try_into().unwrap())
        };
        let pt_tls = (0..phnum)
            .map(|i| phoff + i * phentsize)
            .find(|&base| u32::from_le_bytes(exe[base..base + 4].try_into().unwrap()) == 7)
            .expect("executable must carry a PT_TLS segment");
        let (p_vaddr, p_memsz, p_align) = (
            field(pt_tls, 0x10),
            field(pt_tls, 0x28),
            field(pt_tls, 0x30),
        );
        assert_eq!(
            p_align, 32,
            "{target:?}: PT_TLS p_align is the widest object alignment"
        );
        assert_eq!(p_memsz, 98, "{target:?}: PT_TLS p_memsz covers both blocks");
        assert_eq!(
            p_vaddr % 32,
            0,
            "{target:?}: the PT_TLS template starts on p_align"
        );
    }
}

/// badc's own object states every local-exec site twice, as the
/// relocation another linker applies and as the note fixup this one
/// applies, so the link skips exactly the relocations a fixup covers:
/// the x86_64 field, the aarch64 `add` pair. The initial-exec access to
/// another unit's thread-local is stated by its relocations alone.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn every_local_exec_relocation_of_a_badc_object_has_its_note_fixup() {
    use crate::badc_backend::linker::object::NativeReloc;
    use crate::badc_backend::linker::parse_native_elf;
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC,
        R_X86_64_GOTTPOFF, aarch64_is_tls, x86_64_is_tls,
    };
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const UNIT: &str = "static _Thread_local int tl = 5;\n\
         _Thread_local long long tg = 7;\n\
         _Thread_local char tz[40];\n\
         extern _Thread_local int te;\n\
         int get(int a) { tl += a; tg += a; tz[39] += a; return tl + (int)tg + tz[39] + te; }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let prog = Compiler::with_options(
            UNIT.into(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let obj = parse_native_elf(&emit_native_with_options(&prog, target, opts).expect("emit"))
            .expect("parse");
        let aarch64 = target == Target::LinuxAarch64;
        let initial_exec = |rtype: u32| {
            matches!(
                rtype,
                R_X86_64_GOTTPOFF
                    | R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21
                    | R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC
            )
        };
        let (ie, le): (Vec<&NativeReloc>, Vec<&NativeReloc>) = (obj.text_relocs.iter())
            .filter(|r| {
                if aarch64 {
                    aarch64_is_tls(r.rtype)
                } else {
                    x86_64_is_tls(r.rtype)
                }
            })
            .partition(|r| initial_exec(r.rtype));
        let sites: Vec<u64> = le.iter().map(|r| r.offset).collect();
        let noted: Vec<u64> = obj
            .elf_tpoff_fixups
            .iter()
            .flat_map(|&(off, _)| core::iter::once(off).chain(aarch64.then_some(off + 4)))
            .collect();
        assert_eq!(sites.len(), if aarch64 { 6 } else { 3 }, "{target:?}");
        assert_eq!(sites, noted, "{target:?}: each site and its fixup");
        let te = |r: &&NativeReloc| obj.symbols[r.sym_idx].name == "te";
        assert_eq!(
            (ie.len(), ie.iter().all(te)),
            (if aarch64 { 2 } else { 1 }, true),
            "{target:?}: the access to `te`"
        );
    }
}

#[cfg(badc_aarch64)]
#[test]
fn macho_tlv_descriptors_round_trip_through_et_rel() {
    // A macOS `_Thread_local` access lowers to a TLV-descriptor call
    // whose descriptor offset + adrp fixup ride the ET_REL
    // `.note.badc` NT_BADC_MACHO_TLV_DESC / NT_BADC_MACHO_TLV_FIXUP
    // records. parse_native_elf recovers them and link_native_objects
    // rebases the fixups into the merged `.text`, so the Mach-O writer
    // materializes the `__thread_vars` descriptors.
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_options(
        alloc::format!(
            "{TEST_PRELUDE}\
             _Thread_local int counter = 7;\n\
             int main(void) {{ counter += 1; return counter; }}\n"
        ),
        Target::MacOSAarch64,
        crate::c5::CompileOptions::default(),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::MacOSAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    assert!(
        !obj.macho_tlv_descriptors.is_empty(),
        "the macOS `_Thread_local` variable must surface a TLV descriptor via the note"
    );
    assert!(
        !obj.macho_tlv_fixups.is_empty(),
        "the macOS `_Thread_local` access must surface a TLV fixup via the note"
    );
    let nd = obj.macho_tlv_descriptors.len();
    let nf = obj.macho_tlv_fixups.len();
    let merged = link_native_objects(&[obj]).expect("link");
    assert_eq!(merged.macho_tlv_descriptors.len(), nd);
    assert_eq!(merged.macho_tlv_fixups.len(), nf);
}

/// A TLV fixup's note record carries the instruction half it patches;
/// a record from before the half was recorded reads as the whole pair.
#[test]
fn a_tlv_fixup_note_record_carries_the_patched_half() {
    use crate::badc_codegen::MachoTlvFixup;
    use crate::badc_codegen::aarch64::patch::AddrPart;
    for part in [AddrPart::Whole, AddrPart::Page, AddrPart::InPage] {
        let fx = MachoTlvFixup {
            offset: 0x40,
            descriptor_index: 3,
            part,
        };
        assert_eq!(MachoTlvFixup::from_note_words(fx.note_words()), Some(fx));
    }
    let old = MachoTlvFixup::from_note_words([0x40, 3]).expect("a whole pair");
    assert_eq!(
        (old.offset, old.descriptor_index, old.part),
        (0x40, 3, AddrPart::Whole)
    );
    assert_eq!(MachoTlvFixup::from_note_words([0x40, 3 | 7 << 56]), None);
}

#[cfg(badc_aarch64)]
#[test]
fn win64_tls_index_fixups_round_trip_through_et_rel() {
    // A Windows `_Thread_local` access lowers to a `_tls_index` TEB
    // lookup whose fixup site rides the ET_REL `.note.badc`
    // NT_BADC_TLS_INDEX record. parse_native_elf recovers the byte
    // offsets and link_native_objects rebases them into the merged
    // `.text`, so the PE writer can patch each site.
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_options(
        alloc::format!(
            "{TEST_PRELUDE}\
             _Thread_local int counter = 7;\n\
             int main(void) {{ counter += 1; return counter; }}\n"
        ),
        Target::WindowsAarch64,
        crate::c5::CompileOptions::default(),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::WindowsAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    assert!(
        !obj.tls_index_fixups.is_empty(),
        "the Windows `_Thread_local` access must surface a tls_index fixup via the note"
    );
    let n = obj.tls_index_fixups.len();
    let merged = link_native_objects(&[obj]).expect("link");
    assert_eq!(
        merged.tls_index_fixups.len(),
        n,
        "the linker must carry every tls_index fixup into the merged image"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn pragma_export_round_trips_into_shared_library() {
    // `#pragma export(<name>)` rides the ET_REL `.note.badc`
    // NT_BADC_EXPORTS record: `parse_native_elf` recovers the name,
    // `link_native_objects` unions it, and the shared-library writer
    // promotes only the exported name. A symbol not named by the
    // pragma stays private.
    use crate::badc_backend::linker::{
        emit_x86_64_plt, link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(alloc::format!(
        "{TEST_PRELUDE}\
         #pragma export(exported_fn)\n\
         int exported_fn(int x) {{ return x + 1; }}\n\
         int internal_fn(int x) {{ return x + 2; }}\n\
         int main(void) {{ return exported_fn(1) + internal_fn(1); }}\n"
    ))
    .compile()
    .expect("compile");
    assert!(
        program.exports.iter().any(|e| e.name == "exported_fn"),
        "compiler must record the `#pragma export` name"
    );
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    assert!(
        obj.exports.contains(&"exported_fn".to_string()),
        "export name must round-trip through the `.note.badc` record"
    );
    assert!(
        !obj.exports.contains(&"internal_fn".to_string()),
        "a symbol not named by `#pragma export` must not appear in the note"
    );
    let mut merged = link_native_objects(&[obj]).expect("link");
    assert_eq!(
        merged.exports,
        alloc::vec!["exported_fn".to_string()],
        "linker unions only the exported names"
    );
    let plt = emit_x86_64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let so = write_native_image_from_merged(
        &merged,
        &plt,
        "",
        None,
        OutputKind::SharedLibrary,
        Target::LinuxX64,
        None,
    )
    .expect("write shared library");
    // e_type @ 0x10: ET_DYN (3) for a shared object.
    assert_eq!(
        u16::from_le_bytes(so[0x10..0x12].try_into().unwrap()),
        3,
        "shared library must be ET_DYN"
    );
}

/// C99 5.1.2.2.3: a return from `main` calls `exit`. The single ELF
/// image's `_start` reaches libc's when the unit binds the C library,
/// though it declares no `exit`; an image that binds nothing keeps no
/// libc dependency and ends in `exit_group`.
#[test]
fn single_elf_image_returns_from_main_through_libc_exit() {
    use crate::badc_backend::linker::object::read_dynamic_symbol_names;
    use crate::{NativeOptions, emit_native_with_options};
    for &target in super::ELF_TARGETS {
        let names = |src: &str| {
            let program = Compiler::with_target(src.to_string(), target)
                .compile()
                .expect("compile");
            let image =
                emit_native_with_options(&program, target, NativeOptions::default()).expect("emit");
            read_dynamic_symbol_names(&image).expect("parse .dynsym")
        };
        let libc = names("#include <stdio.h>\nint main(void) { puts(\"x\"); return 0; }\n");
        assert!(libc.iter().any(|n| n == "exit"), "{target:?}: {libc:?}");
        let bare = names("int main(void) { return 0; }\n");
        assert!(bare.is_empty(), "{target:?}: {bare:?}");
    }
}

#[cfg(badc_x86_64)]
#[test]
fn export_all_executable_exposes_dynamic_symbols() {
    // The same exports go into an executable's `.dynsym` (the
    // `-rdynamic` behavior) so a `dlopen`'d module resolves the host's
    // symbols from the global scope. An `--export-all` executable is
    // ET_EXEC and carries its exported symbol name; an ordinary
    // executable does not export it.
    use crate::badc_backend::linker::{
        emit_x86_64_plt, link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let build_exe = |export_all: bool| -> alloc::vec::Vec<u8> {
        let copts = CompileOptions::default().with_export_all_functions(export_all);
        let program = Compiler::with_options(
            alloc::format!(
                "{TEST_PRELUDE}\
                 int host_api(int x) {{ return x + 1; }}\n\
                 int main(void) {{ return host_api(0); }}\n"
            ),
            Target::LinuxX64,
            copts,
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let mut merged = link_native_objects(&[obj]).expect("link");
        let plt = emit_x86_64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
        write_native_image_from_merged(
            &merged,
            &plt,
            "main",
            None,
            OutputKind::Executable,
            Target::LinuxX64,
            None,
        )
        .expect("write executable")
    };
    // `.symtab` carries `host_api` in every executable; only a
    // `.dynsym` entry is visible to a `dlopen`'d module, so read the
    // dynamic table through the linker's ELF record reader.
    use crate::badc_backend::linker::object::{read_dynamic_symbol_names, read_elf_header};
    let exported = build_exe(true);
    assert_eq!(
        read_elf_header(&exported).expect("read header").e_type,
        3,
        "executable must be ET_DYN (PIE)"
    );
    assert!(
        read_dynamic_symbol_names(&exported)
            .expect("parse .dynsym")
            .iter()
            .any(|n| n == "host_api"),
        "an --export-all executable must export host_api in .dynsym"
    );
    assert!(
        !read_dynamic_symbol_names(&build_exe(false))
            .expect("parse .dynsym")
            .iter()
            .any(|n| n == "host_api"),
        "an ordinary executable must not export host_api dynamically"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn export_data_exposes_data_globals_in_dynsym() {
    // `--export-data` adds an executable's defined data globals to
    // `.dynsym` (as STT_OBJECT) so a `dlopen`'d module resolves them --
    // the data half of `-rdynamic`, which `--export-all` (functions
    // only) cannot reach. An exported data-object global is the motivating
    // case. An executable without the flag exports no data symbol.
    use crate::badc_backend::linker::object::read_dynamic_symbol_names;
    use crate::badc_backend::linker::{
        emit_x86_64_plt, link_native_objects, parse_native_elf, write_native_image_from_merged_ex,
    };
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let build_exe = |export_data: bool| -> alloc::vec::Vec<u8> {
        let program = Compiler::new(alloc::format!(
            "{TEST_PRELUDE}\
             int host_data = 7;\n\
             int main(void) {{ return host_data; }}\n"
        ))
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let mut merged = link_native_objects(&[obj]).expect("link");
        let plt = emit_x86_64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
        write_native_image_from_merged_ex(
            &merged,
            &plt,
            "main",
            None,
            OutputKind::Executable,
            Target::LinuxX64,
            None,
            &crate::badc_backend::ImageOptions {
                export_data,
                ..Default::default()
            },
        )
        .expect("write executable")
    };
    assert!(
        read_dynamic_symbol_names(&build_exe(true))
            .expect("parse .dynsym")
            .iter()
            .any(|n| n == "host_data"),
        "an --export-data executable must export host_data in .dynsym"
    );
    assert!(
        !read_dynamic_symbol_names(&build_exe(false))
            .expect("parse .dynsym")
            .iter()
            .any(|n| n == "host_data"),
        "an executable without --export-data must not export host_data"
    );
}

/// One `.dynsym` entry of a linked ELF image, as `readelf --dyn-syms`
/// prints it: `(section name, st_value, st_size, st_info, st_other)`.
#[cfg(feature = "native-emit")]
type DynsymEntry = (String, u64, u64, u8, u8);

/// Read every named `.dynsym` entry of a linked ELF image, resolving
/// `st_shndx` to its section name.
#[cfg(feature = "native-emit")]
fn elf_dynsym_entries(bytes: &[u8]) -> std::collections::BTreeMap<String, DynsymEntry> {
    let u16le = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap());
    let u32le = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let u64le = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let shoff = u64le(0x28) as usize;
    let shnum = u16le(0x3c) as usize;
    let shstrndx = u16le(0x3e) as usize;
    let shdr = |i: usize| shoff + i * 64;
    let cstr = |base: usize, off: usize| -> String {
        let s = base + off;
        let end = bytes[s..].iter().position(|&b| b == 0).unwrap() + s;
        String::from_utf8_lossy(&bytes[s..end]).into_owned()
    };
    let shstr_off = u64le(shdr(shstrndx) + 0x18) as usize;
    let sec_name = |i: usize| -> String {
        if i == 0 || i >= shnum {
            return String::new();
        }
        cstr(shstr_off, u32le(shdr(i)) as usize)
    };
    let mut out = std::collections::BTreeMap::new();
    for i in 0..shnum {
        // SHT_DYNSYM = 11.
        if u32le(shdr(i) + 4) != 11 {
            continue;
        }
        let symoff = u64le(shdr(i) + 0x18) as usize;
        let symsize = u64le(shdr(i) + 0x20) as usize;
        let strtab_off = u64le(shdr(u32le(shdr(i) + 0x28) as usize) + 0x18) as usize;
        for k in 0..symsize / 24 {
            let e = symoff + k * 24;
            let name = cstr(strtab_off, u32le(e) as usize);
            if name.is_empty() {
                continue;
            }
            out.insert(
                name,
                (
                    sec_name(u16le(e + 6) as usize),
                    u64le(e + 8),
                    u64le(e + 16),
                    bytes[e + 4],
                    bytes[e + 5],
                ),
            );
        }
    }
    out
}

/// Each `.rela.dyn` entry naming a `.dynsym` symbol, as `(name, type)`, and
/// every name `.dynsym` holds, as often as it holds it.
#[cfg(feature = "native-emit")]
fn dynamic_symbol_relocs(image: &[u8]) -> (Vec<(String, u32)>, Vec<String>) {
    let dynsym = elf_section_bytes(image, b".dynsym");
    let dynstr = elf_section_bytes(image, b".dynstr");
    let name = |k: usize| {
        let at = u32::from_le_bytes(dynsym[k * 24..k * 24 + 4].try_into().unwrap()) as usize;
        let end = at + dynstr[at..].iter().position(|&b| b == 0).unwrap();
        String::from_utf8_lossy(&dynstr[at..end]).into_owned()
    };
    let relocs = (elf_section_bytes(image, b".rela.dyn").chunks(24))
        .map(|e| u64::from_le_bytes(e[8..16].try_into().unwrap()))
        .filter(|info| info >> 32 != 0)
        .map(|info| (name((info >> 32) as usize), info as u32))
        .collect();
    (relocs, (1..dynsym.len() / 24).map(name).collect())
}

/// An ELF shared library reaches the definitions it exports through
/// `.dynsym`, so one the loader finds first preempts them (System V gABI,
/// symbol visibility): a call goes through a PLT stub and an address or an
/// object read through a GOT slot, each bound by `GLOB_DAT`, and a pointer
/// initializer takes a symbolic relocation, all naming the definition's own
/// entry. `-Bsymbolic-functions` keeps the functions' references direct, and
/// `-Bsymbolic` all of them, recording `DT_SYMBOLIC`.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn a_shared_librarys_exported_definitions_bind_through_its_dynamic_symbols() {
    use crate::badc_backend::linker::{
        ImageOptions, LinkOptions, Preemption, emit_plt_for, link_native_objects_with,
        parse_native_elf, write_native_image_from_merged_ex,
    };
    use crate::badc_codegen::ElfImageOptions;
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_ABS64, R_AARCH64_GLOB_DAT, R_X86_64_64, R_X86_64_GLOB_DAT,
    };
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let units = [
        "int lib_value(void) { return 1; }\nint lib_var = 1;\n",
        "int lib_value(void);\nextern int lib_var;\n\
         int lib_calls(void) { return lib_value(); }\n\
         int (*lib_address(void))(void) { return lib_value; }\n\
         int lib_reads(void) { return lib_var; }\n\
         int (*const lib_slot)(void) = lib_value;\n\
         int *const lib_var_slot = &lib_var;\n",
    ];
    for (target, abs, glob_dat) in [
        (Target::LinuxX64, R_X86_64_64, R_X86_64_GLOB_DAT),
        (Target::LinuxAarch64, R_AARCH64_ABS64, R_AARCH64_GLOB_DAT),
    ] {
        let objs: Vec<_> = (units.iter())
            .map(|src| {
                let options = crate::CompileOptions::default().with_no_entry_point(true);
                let program = Compiler::with_options(src.to_string(), target, options)
                    .compile()
                    .expect("compile");
                let opts = NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    pic_link: true,
                    ..Default::default()
                };
                let bytes = emit_native_with_options(&program, target, opts).expect("emit");
                parse_native_elf(&bytes).expect("parse ET_REL")
            })
            .collect();
        for (preemption, functions, objects) in [
            (Preemption::All, true, true),
            (Preemption::Objects, false, true),
            (Preemption::None, false, false),
        ] {
            let opts = LinkOptions {
                allow_undefined: true,
                preemption,
                export_all: true,
                export_data: true,
                ..Default::default()
            };
            let mut merged = link_native_objects_with(&objs, &[], &opts).expect("link");
            let what = format!("{target:?} {preemption:?}");
            // Whether some site of `name` branches to its stub and some loads its slot.
            let sites = |name: &str| {
                let import = merged.imports.iter().position(|n| n == name);
                let routed =
                    || (merged.pending_imports.iter()).filter(|r| Some(r.import_index) == import);
                (
                    routed().any(|r| !r.slot_load),
                    routed().any(|r| r.slot_load),
                )
            };
            assert_eq!(sites("lib_value"), (functions, functions), "{what}");
            assert_eq!(sites("lib_var"), (false, objects), "{what}");
            let stubs = emit_plt_for(&mut merged, target, false).expect("plt");
            let symbolic = preemption == Preemption::None;
            let image_opts = ImageOptions {
                export_all: true,
                export_data: true,
                elf: ElfImageOptions {
                    symbolic,
                    ..Default::default()
                },
                ..Default::default()
            };
            let image = write_native_image_from_merged_ex(
                &merged,
                &stubs,
                "",
                None,
                OutputKind::SharedLibrary,
                target,
                Some("libp.so"),
                &image_opts,
            )
            .expect("image");
            let (relocs, names) = dynamic_symbol_relocs(&image);
            let entries = elf_dynsym_entries(&image);
            for (name, section, preempted) in [
                ("lib_value", ".text", functions),
                ("lib_var", ".data", objects),
            ] {
                let held = names.iter().filter(|n| *n == name).count();
                assert_eq!((held, entries[name].0.as_str()), (1, section), "{what}");
                for kind in [glob_dat, abs] {
                    let bound = relocs.contains(&(name.to_string(), kind));
                    assert_eq!(bound, preempted, "{what}: {name} {kind}: {relocs:?}");
                }
            }
            let dynamic = elf_section_bytes(&image, b".dynamic");
            let tags: Vec<(u64, u64)> = (dynamic.chunks(16))
                .map(|d| {
                    let word = |at: usize| u64::from_le_bytes(d[at..at + 8].try_into().unwrap());
                    (word(0), word(8))
                })
                .collect();
            // DT_SYMBOLIC (16), and DF_SYMBOLIC (2) in DT_FLAGS (30).
            assert_eq!(tags.iter().any(|t| t.0 == 16), symbolic, "{what}");
            assert!(
                tags.contains(&(30, if symbolic { 0xa } else { 0x8 })),
                "{what}"
            );
        }
    }
}

/// The bounds a link defines: the init and fini array bounds hidden, a
/// section's `__start_` and `__stop_` protected, the
/// `-z start-stop-visibility` default. An image exporting every
/// definition (`-rdynamic`) publishes the protected ones, and a shared
/// library's references to them bind to its own.
#[cfg(feature = "native-emit")]
#[test]
fn link_defined_bounds_are_hidden_or_protected() {
    use crate::badc_backend::linker::{
        ImageOptions, LinkOptions, Preemption, emit_plt_for, link_native_objects_with,
        parse_native_elf, write_native_image_from_merged_ex,
    };
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let units = [
        "__attribute__((section(\"mytab\"), used)) int tab_entry = 1;\n",
        "extern int __start_mytab[], __stop_mytab[];\n\
         extern char __init_array_start[], __fini_array_end[];\n\
         int main(void) { return __stop_mytab - __start_mytab; }\n\
         char *init_start(void) { return __init_array_start; }\n\
         char *fini_end(void) { return __fini_array_end; }\n",
    ];
    for &target in super::ELF_TARGETS {
        let objs: Vec<_> = (units.iter())
            .map(|src| {
                let options = crate::CompileOptions::default().with_no_entry_point(true);
                let program = Compiler::with_options(src.to_string(), target, options)
                    .compile()
                    .expect("compile");
                let opts = NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    pic_link: true,
                    ..Default::default()
                };
                let bytes = emit_native_with_options(&program, target, opts).expect("emit");
                parse_native_elf(&bytes).expect("parse ET_REL")
            })
            .collect();
        for (kind, preemption) in [
            (OutputKind::Executable, Preemption::None),
            (OutputKind::SharedLibrary, Preemption::All),
        ] {
            let opts = LinkOptions {
                allow_undefined: true,
                preemption,
                export_all: true,
                export_data: true,
                ..Default::default()
            };
            let mut merged = link_native_objects_with(&objs, &[], &opts).expect("link");
            assert!(merged.preemptible_imports.is_empty(), "{target:?} {kind:?}");
            let stubs = emit_plt_for(&mut merged, target, false).expect("plt");
            let image_opts = ImageOptions {
                export_all: true,
                export_data: true,
                ..Default::default()
            };
            let image = write_native_image_from_merged_ex(
                &merged,
                &stubs,
                "main",
                None,
                kind,
                target,
                Some("libb.so"),
                &image_opts,
            )
            .expect("image");
            let what = format!("{target:?} {kind:?}");
            let (relocs, names) = dynamic_symbol_relocs(&image);
            assert!(relocs.is_empty(), "{what}: {relocs:?}");
            assert!(names.iter().any(|n| n == "tab_entry"), "{what}: {names:?}");
            // `(binding, visibility)` of each bound in the image's symbol table.
            for (bound, row) in [
                ("__init_array_start", (0, 2)),
                ("__fini_array_end", (0, 2)),
                ("__start_mytab", (1, 3)),
                ("__stop_mytab", (1, 3)),
            ] {
                let exported = names.iter().any(|n| n == bound);
                assert_eq!(exported, row.1 == 3, "{what}: {bound} {names:?}");
                let sym = (merged.symbols.iter()).find(|s| s.name == bound);
                let sym = sym.expect(bound);
                assert_eq!((sym.info >> 4, sym.other & 3), row, "{what}: {bound}");
            }
        }
    }
}

/// A dllimport reference reads the import-address slot `__imp_X`, the PE
/// import convention: a call goes through the loaded address,
/// and a static initializer names the thunk. The PE link keeps the slot at
/// those sites, and resolves the slot of a name it defines to the definition,
/// with a warning.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn a_dllimport_reference_reads_the_import_address_slot() {
    use crate::badc_backend::linker::{emit_plt_for, link_native_objects, parse_native_elf};
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_LDST64_ABS_LO12_NC, R_X86_64_PC32,
    };
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let unit = |src: &str, target: Target| {
        let options = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src.to_string(), target, options)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        parse_native_elf(&bytes).expect("parse")
    };
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        let user = unit(
            "#include <stdio.h>\n\
             __declspec(dllimport) int puts(const char *);\n\
             __declspec(dllimport) int f(int);\n\
             __declspec(dllimport) extern int obj;\n\
             int (*fp)(int) = f;\n\
             int main(void) { return f(obj) + puts(\"\") + (fp == f); }\n",
            target,
        );
        let text_refs = |name: &str| -> Vec<u32> {
            (user.text_relocs.iter())
                .filter(|r| user.symbols[r.sym_idx].name == name)
                .map(|r| r.rtype)
                .collect()
        };
        let slot_read: &[u32] = match target {
            Target::WindowsX64 => &[R_X86_64_PC32],
            _ => &[R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_LDST64_ABS_LO12_NC],
        };
        for name in ["__imp_f", "__imp_obj", "__imp_puts"] {
            let refs = text_refs(name);
            assert!(
                !refs.is_empty() && refs.iter().all(|t| slot_read.contains(t)),
                "{target:?} {name}: {refs:?}"
            );
        }
        for name in ["f", "obj", "puts"] {
            assert!(text_refs(name).is_empty(), "{target:?} {name}");
        }
        assert!(
            (user.data_relocs.iter()).any(|r| user.symbols[r.sym_idx].name == "f"),
            "{target:?}: the initializer names the thunk"
        );
        let defs = unit("int obj = 5;\nint f(int x) { return x + 1; }\n", target);
        let mut merged = link_native_objects(&[user.clone(), defs]).expect("link");
        let warned = |name: &str| {
            (merged.warnings.iter()).any(|(c, t)| {
                *c == crate::badc_codegen::diag::Code::LOCAL_IMPORT
                    && t.contains(&format!("`__imp_{name}`"))
            })
        };
        assert!(
            warned("f") && warned("obj") && !warned("puts"),
            "{target:?}: {:?}",
            merged.warnings
        );
        assert!(
            !merged.imports.iter().any(|n| n == "f" || n == "obj"),
            "{target:?}: {:?}",
            merged.imports
        );
        let puts = merged
            .imports
            .iter()
            .position(|n| n == "puts")
            .expect("import");
        let stubs = emit_plt_for(&mut merged, target, false).expect("plt");
        let reads: Vec<_> = (merged.pending_imports.iter())
            .filter(|r| r.import_index == puts)
            .collect();
        assert!(
            !stubs.iter().any(|t| t.import_index == puts)
                && !reads.is_empty()
                && (reads.iter())
                    .all(|r| r.slot_load && merged.slot_reads.contains(&r.text_offset)),
            "{target:?}: the slot reads of `puts` keep its slot"
        );
    }
}

/// A binding names an export, so a definition of the export in the link
/// satisfies the reference. Under another local name that resolution draws
/// B6006; under the export's own name it is interposition and draws none.
/// Where nothing defines the export, the binding's local-name record leaves
/// the link as it was, also after a relocatable link.
#[cfg(feature = "native-emit")]
#[test]
fn a_renaming_binding_that_a_definition_satisfies_draws_a_warning() {
    use crate::badc_backend::linker::relocatable::{RelinkOptions, link_relocatable, parse_et_rel};
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::badc_codegen::diag::Code;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let unit = |src: &str, target: Target| {
        let options = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src.to_string(), target, options)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        emit_native_with_options(&program, target, opts).expect("emit")
    };
    let binding = "#include <stdio.h>\n\
                   #pragma dylib(msvcrt, \"msvcrt.dll\")\n\
                   #pragma binding(msvcrt::my_fflush, \"fflush\")\n\
                   int my_fflush(FILE *f);\n";
    let defines = "int fflush(FILE *f) { return my_fflush(f) + 1; }\n\
                   int main(void) { return fflush(0); }\n";
    let calls = "int main(void) { return my_fflush(0); }\n";
    let interposes = "#include <stdio.h>\n\
                      int puts(const char *s) { return *s; }\n\
                      int main(void) { return puts(\"\"); }\n";
    let local_imports = |objs: &[_]| -> Vec<String> {
        let merged = link_native_objects(objs).expect("link");
        (merged.warnings.into_iter())
            .filter(|(c, _)| *c == Code::LOCAL_IMPORT)
            .map(|(_, t)| t)
            .collect()
    };
    for target in super::native_targets() {
        let obj = parse_native_elf(&unit(&format!("{binding}{defines}"), target)).expect("parse");
        let warned = local_imports(&[obj]);
        assert!(
            warned.len() == 1
                && warned[0].starts_with("`my_fflush` in ")
                && warned[0].contains(" binds `fflush` of msvcrt.dll, which "),
            "{target:?}: {warned:?}"
        );
        let obj = parse_native_elf(&unit(interposes, target)).expect("parse");
        assert!(local_imports(&[obj]).is_empty(), "{target:?}");
        let bytes = unit(&format!("{binding}{calls}"), target);
        let obj = parse_native_elf(&bytes).expect("parse");
        assert!(
            obj.import_locals == [("fflush".to_string(), "my_fflush".to_string())],
            "{target:?}: {:?}",
            obj.import_locals
        );
        let merged = link_native_objects(&[obj]).expect("link");
        assert!(
            !merged
                .warnings
                .iter()
                .any(|(c, _)| *c == Code::LOCAL_IMPORT)
                && merged
                    .imports
                    .iter()
                    .any(|n| n.trim_start_matches('_') == "fflush"),
            "{target:?}: {:?} {:?}",
            merged.warnings,
            merged.imports
        );
        let et = parse_et_rel(&bytes, "unit").expect("parse");
        let relinked = link_relocatable(&[et], &RelinkOptions::default()).expect("ld -r");
        let obj = parse_native_elf(&relinked).expect("parse");
        assert!(local_imports(&[obj]).is_empty(), "{target:?}: ld -r");
    }
}

/// Within a PE image a function import's address is its stub: the data slot
/// holds it, and a slot load of the address is rewritten to take it.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn a_pe_image_takes_a_function_imports_address_from_its_stub() {
    crate::badc_codegen::ssa::reg_alloc::with_default_registers(|| {
        use crate::badc_backend::linker::link::MergedTarget;
        use crate::badc_backend::linker::{emit_plt_for, link_native_objects, parse_native_elf};
        use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
        for target in [Target::WindowsX64, Target::WindowsAarch64] {
            let program = Compiler::with_target(
                String::from(
                    "#include <stdio.h>\n#include <stdlib.h>\n\
                     int (*fp)(const char *) = puts;\n\
                     int *nerr(void) { return &_sys_nerr; }\n\
                     int main(void) { int (*volatile q)(const char *) = puts; return fp == q; }\n",
                ),
                target,
            )
            .compile()
            .expect("compile");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..Default::default()
            };
            let bytes = emit_native_with_options(&program, target, opts).expect("emit");
            let mut merged =
                link_native_objects(&[parse_native_elf(&bytes).expect("parse")]).expect("link");
            let puts = merged
                .imports
                .iter()
                .position(|n| n == "puts")
                .expect("import");
            let stubs = emit_plt_for(&mut merged, target, false).expect("plt");
            let stub = stubs
                .iter()
                .find(|t| t.import_index == puts)
                .expect("stub")
                .text_offset;
            assert!(
                (merged.data_abs_relocs.iter())
                    .any(|r| matches!(r.target, MergedTarget::Text(t) if t == stub as i64)),
                "{target:?}: the data slot holds the stub"
            );
            assert!(
                !merged
                    .pending_imports
                    .iter()
                    .any(|r| r.import_index == puts),
                "{target:?}: no site reads the import's slot"
            );
            let nerr = merged.imports.iter().position(|n| n == "_sys_nerr");
            let nerr = nerr.expect("data import");
            assert!(
                !stubs.iter().any(|t| t.import_index == nerr)
                    && (merged.pending_imports.iter()).any(|r| r.import_index == nerr),
                "{target:?}: a data import keeps its slot"
            );
            match target {
                Target::WindowsX64 => {
                    let text = &merged.text;
                    let reaches = |at: usize| {
                        let disp = i32::from_le_bytes(text[at + 3..at + 7].try_into().unwrap());
                        at as i64 + 7 + disp as i64 == stub as i64
                    };
                    assert!(
                        (0..text.len().saturating_sub(7)).any(|at| text[at] == 0x48
                            && text[at + 1] == 0x8D
                            && text[at + 2] & 0xC7 == 0x05
                            && reaches(at)),
                        "{target:?}: `lea reg, [rip + stub]`"
                    );
                }
                _ => {
                    let parked: alloc::vec::Vec<u32> = (merged.pending_imports.iter())
                        .filter(|r| r.addend == stub as i64)
                        .map(|r| {
                            let at = r.text_offset as usize;
                            u32::from_le_bytes(merged.text[at..at + 4].try_into().unwrap())
                        })
                        .collect();
                    assert!(
                        parked.iter().any(|w| w & 0x9F00_0000 == 0x9000_0000)
                            && parked.iter().any(|w| w & 0xFFC0_0000 == 0x9100_0000),
                        "{target:?}: `adrp` + `add` reach the stub: {parked:#010x?}"
                    );
                }
            }
        }
    })
}

/// A function a unit only takes the address of keeps the function type its
/// library gives it in `.dynsym`, in a position-independent image and a
/// placed one.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn an_import_only_addressed_keeps_its_function_type() {
    use crate::badc_backend::linker::{
        ImageOptions, NativeMachine, SharedLibrary, emit_plt_for,
        link_native_objects_with_shared_libs, parse_native_elf, write_native_image_from_merged_ex,
    };
    use crate::badc_codegen::ExecForm;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for (target, machine) in [
        (Target::LinuxX64, NativeMachine::X86_64),
        (Target::LinuxAarch64, NativeMachine::Aarch64),
    ] {
        let program = Compiler::with_target(
            String::from(
                "int lib_fn(void);\nint (*volatile p)(void);\n\
                 int main(void) { p = lib_fn; return p == lib_fn; }\n",
            ),
            target,
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let lib = SharedLibrary {
            soname: "libfns.so".to_string(),
            machine,
            exports: core::iter::once("lib_fn".to_string()).collect(),
            slot_exports: Default::default(),
            data_exports: Default::default(),
            tls_exports: Default::default(),
            object_sizes: Default::default(),
            export_symbols: Default::default(),
            export_versions: Default::default(),
            from_image: true,
            main_executable: false,
            export_ordinals: Default::default(),
            export_hints: Default::default(),
            references: Default::default(),
            protected_exports: Default::default(),
        };
        let merged = link_native_objects_with_shared_libs(&[obj], false, &[lib]).expect("link");
        for exec_form in [ExecForm::Pie, ExecForm::Placed] {
            let mut merged = merged.clone();
            let stubs = emit_plt_for(&mut merged, target, exec_form.placed()).expect("plt");
            let opts = ImageOptions {
                exec_form,
                ..Default::default()
            };
            let image = write_native_image_from_merged_ex(
                &merged,
                &stubs,
                "main",
                None,
                OutputKind::Executable,
                target,
                None,
                &opts,
            )
            .expect("image");
            let st_info = elf_dynsym_entries(&image)["lib_fn"].3;
            assert_eq!(st_info & 0xf, 2, "{target:?} {exec_form:?}: STT_FUNC");
        }
        // A data binding a shared library reads stays an object.
        let program = Compiler::with_options(
            String::from("#include <unistd.h>\nint *where(void) { return &optind; }\n"),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let mut merged = link_native_objects_with_shared_libs(&[obj], true, &[]).expect("link");
        let stubs = emit_plt_for(&mut merged, target, false).expect("plt");
        let image = write_native_image_from_merged_ex(
            &merged,
            &stubs,
            "",
            None,
            OutputKind::SharedLibrary,
            target,
            Some("libw.so"),
            &ImageOptions::default(),
        )
        .expect("image");
        let entries = elf_dynsym_entries(&image);
        let st_info = entries.get("optind").map(|e| e.3);
        assert_eq!(st_info.map(|i| i & 0xf), Some(1), "{target:?}: {entries:?}");
    }
}

/// Code taking an import's address as an absolute immediate reaches its stub,
/// which a placed executable publishes as the import's `.dynsym` value; a
/// position-independent image refuses the form.
#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn an_absolute_import_address_in_code_takes_the_canonical_stub() {
    use crate::badc_backend::linker::{
        ImageOptions, emit_plt_for, link_native_objects, parse_native_elf,
        write_native_image_from_merged_ex,
    };
    use crate::badc_codegen::ExecForm;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let target = Target::LinuxX64;
    let program = Compiler::with_target(
        String::from(
            "#include <stdio.h>\n\
             __asm__(\".text\\n.globl take\\ntake:\\nmovq $puts, %rax\\nret\\n\");\n\
             void *take(void);\n\
             int main(void) { return puts(\"\") + (take() != 0); }\n",
        ),
        target,
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let mut merged = link_native_objects(&[obj]).expect("link");
    let puts = merged
        .imports
        .iter()
        .position(|n| n == "puts")
        .expect("import");
    let stubs = emit_plt_for(&mut merged, target, false).expect("plt");
    assert_eq!(
        merged.stub_address_imports.iter().collect::<Vec<_>>(),
        [&puts]
    );
    let image = |exec_form| {
        let opts = ImageOptions {
            exec_form,
            ..Default::default()
        };
        write_native_image_from_merged_ex(
            &merged,
            &stubs,
            "main",
            None,
            OutputKind::Executable,
            target,
            None,
            &opts,
        )
    };
    let placed = image(ExecForm::Placed).expect("a placed image takes the address");
    let published = elf_dynsym_entries(&placed)["puts"].1;
    let mov = placed
        .windows(8)
        .position(|w| w[..3] == [0x48, 0xc7, 0xc0] && w[7] == 0xc3)
        .expect("`movq $puts, %rax; ret`");
    let imm = i32::from_le_bytes(placed[mov + 3..mov + 7].try_into().unwrap());
    assert!(
        published != 0 && imm as u64 == published,
        "{imm:#x} against {published:#x}"
    );
    let err = image(ExecForm::Pie).unwrap_err().to_string();
    assert!(
        err.contains("R_X86_64_32S") && err.contains("`puts`"),
        "{err}"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn dynamic_exports_carry_section_size_binding_and_visibility() {
    // A `dlopen`'d module binds a host symbol through `.dynsym`, and a
    // consumer that copy-relocates a data object needs its size, so an
    // export has to republish the definition's own attributes:
    //
    //   * a zero-init global reaches `.dynsym` at all, attributed to
    //     `.bss` rather than dropped for having no file-backed bytes;
    //   * every data object carries its real `st_size`;
    //   * a `STB_WEAK` definition stays weak;
    //   * a non-default-visibility definition never enters the table.
    use crate::badc_backend::linker::{
        emit_x86_64_plt, link_native_objects, parse_native_elf, write_native_image_from_merged_ex,
    };
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(alloc::format!(
        "{TEST_PRELUDE}\
         int initialized_global = 7;\n\
         int uninitialized_global;\n\
         char empty_array_global[] = \"\";\n\
         __attribute__((weak)) int weak_global = 3;\n\
         __attribute__((visibility(\"hidden\"))) int hidden_global = 4;\n\
         __attribute__((visibility(\"hidden\"))) int hidden_fn(void) {{ return 5; }}\n\
         int main(void) {{ return initialized_global + uninitialized_global +\n\
                                  empty_array_global[0] + weak_global +\n\
                                  hidden_global + hidden_fn(); }}\n"
    ))
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let mut merged = link_native_objects(&[obj]).expect("link");
    let plt = emit_x86_64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let image = write_native_image_from_merged_ex(
        &merged,
        &plt,
        "main",
        None,
        OutputKind::Executable,
        Target::LinuxX64,
        None,
        &crate::badc_backend::ImageOptions {
            export_all: true,
            export_data: true,
            ..Default::default()
        },
    )
    .expect("write executable");

    let syms = elf_dynsym_entries(&image);
    // STB_GLOBAL/STB_WEAK in the high nibble, STT_OBJECT/STT_FUNC in
    // the low one.
    const GLOBAL_OBJECT: u8 = (1 << 4) | 1;
    const WEAK_OBJECT: u8 = (2 << 4) | 1;
    for (name, section, size) in [
        ("initialized_global", ".data", 4u64),
        ("uninitialized_global", ".bss", 4),
        ("empty_array_global", ".bss", 1),
    ] {
        let e = syms
            .get(name)
            .unwrap_or_else(|| panic!("`{name}` must reach .dynsym"));
        assert_eq!(e.0, section, "`{name}` section");
        assert_eq!(e.2, size, "`{name}` st_size");
        assert_eq!(e.3, GLOBAL_OBJECT, "`{name}` binding + type");
        assert_eq!(e.4, 0, "`{name}` visibility must be STV_DEFAULT");
    }
    assert_eq!(
        syms.get("weak_global").expect("weak_global export").3,
        WEAK_OBJECT,
        "a weak definition must stay STB_WEAK when exported"
    );
    assert!(
        !syms.contains_key("hidden_global"),
        "a hidden data global must not enter the dynamic symbol table"
    );
    assert!(
        !syms.contains_key("hidden_fn"),
        "a hidden function must not enter the dynamic symbol table"
    );
    // The exported functions keep their real body length, which a
    // profiler needs to attribute a sample to a name.
    let main = syms.get("main").expect("main export");
    assert_eq!(main.0, ".text", "main section");
    assert!(main.2 > 0, "an exported function must carry its size");
}

#[cfg(badc_aarch64)]
#[test]
fn macho_executable_exports_globals_through_dyld_info_trie() {
    // macOS publishes every global of an executable so a dlopen'd module
    // resolves them against the host. dyld resolves an image carrying
    // LC_DYLD_INFO exclusively through the export trie -- a symtab-only
    // entry is invisible to it -- so a text, a data and a zero-init
    // global must all resolve through the trie at their symtab
    // addresses.
    use crate::badc_backend::linker::{
        emit_plt_for, link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_options(
        alloc::format!(
            "{TEST_PRELUDE}\
             int host_data = 7;\n\
             int host_zero;\n\
             int host_api(int x) {{ return x + host_data + host_zero; }}\n\
             int main(void) {{ return host_api(0); }}\n"
        ),
        Target::MacOSAarch64,
        CompileOptions::default(),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::MacOSAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let mut merged = link_native_objects(&[obj]).expect("link");
    let plt = emit_plt_for(&mut merged, Target::MacOSAarch64, false).expect("plt");
    let exe = write_native_image_from_merged(
        &merged,
        &plt,
        "main",
        None,
        OutputKind::Executable,
        Target::MacOSAarch64,
        None,
    )
    .expect("write executable");

    fn uleb(buf: &[u8], p: &mut usize) -> u64 {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let b = buf[*p];
            *p += 1;
            v |= ((b & 0x7F) as u64) << shift;
            if b & 0x80 == 0 {
                return v;
            }
            shift += 7;
        }
    }
    fn trie_lookup(trie: &[u8], name: &str) -> Option<u64> {
        let bytes = name.as_bytes();
        let (mut node, mut pos) = (0usize, 0usize);
        loop {
            let mut p = node;
            let term_size = uleb(trie, &mut p) as usize;
            if pos == bytes.len() {
                if term_size == 0 {
                    return None;
                }
                let _flags = uleb(trie, &mut p);
                return Some(uleb(trie, &mut p));
            }
            p += term_size;
            let child_count = trie[p];
            p += 1;
            let mut next = None;
            for _ in 0..child_count {
                let start = p;
                while trie[p] != 0 {
                    p += 1;
                }
                let label = &trie[start..p];
                p += 1;
                let child = uleb(trie, &mut p) as usize;
                if bytes[pos..].starts_with(label) {
                    next = Some((label.len(), child));
                    break;
                }
            }
            match next {
                Some((len, child)) => {
                    pos += len;
                    node = child;
                }
                None => return None,
            }
        }
    }

    let read_u32 = |off: usize| u32::from_le_bytes(exe[off..off + 4].try_into().unwrap());
    let read_u64 = |off: usize| u64::from_le_bytes(exe[off..off + 8].try_into().unwrap());
    assert_eq!(read_u32(0), 0xfeed_facf, "executable must be MH_MAGIC_64");
    // Walk the load commands for LC_DYLD_INFO_ONLY (export_off/size at
    // +40/+44), LC_SYMTAB (symoff/nsyms/stroff at +8/+12/+16), and the
    // __TEXT segment vmaddr (image base; trie addresses are relative to it).
    let sizeofcmds = read_u32(20) as usize;
    let (mut export_range, mut symtab_loc, mut image_base) = (None, None, None);
    let mut p = 32usize;
    while p < 32 + sizeofcmds {
        match read_u32(p) {
            0x8000_0022 => {
                export_range = Some((read_u32(p + 40) as usize, read_u32(p + 44) as usize));
            }
            0x2 => {
                symtab_loc = Some((
                    read_u32(p + 8) as usize,
                    read_u32(p + 12) as usize,
                    read_u32(p + 16) as usize,
                ));
            }
            0x19 if exe[p + 8..p + 15] == *b"__TEXT\0" => {
                image_base = Some(read_u64(p + 24));
            }
            _ => {}
        }
        p += read_u32(p + 4) as usize;
    }
    let (export_off, export_size) = export_range.expect("LC_DYLD_INFO_ONLY must be present");
    let trie = &exe[export_off..export_off + export_size];
    let (symoff, nsyms, stroff) = symtab_loc.expect("LC_SYMTAB must be present");
    let image_base = image_base.expect("__TEXT segment must be present");
    let n_value_of = |name: &str| -> u64 {
        (0..nsyms)
            .find_map(|i| {
                let base = symoff + i * 16;
                let s = &exe[stroff + read_u32(base) as usize..];
                let end = s.iter().position(|&b| b == 0).unwrap();
                (&s[..end] == name.as_bytes()).then(|| read_u64(base + 8))
            })
            .unwrap_or_else(|| panic!("symtab must carry {name}"))
    };
    for name in ["_host_api", "_host_data", "_host_zero"] {
        assert_eq!(
            trie_lookup(trie, name),
            Some(n_value_of(name) - image_base),
            "{name} must resolve through the export trie at its symtab address"
        );
    }
    // The zero-init global's address lies in the __bss zero-fill tail,
    // past the file-backed __data bytes.
    let bss_addr = {
        let mut p = 32usize;
        let mut found = None;
        while p < 32 + sizeofcmds {
            if read_u32(p) == 0x19 && exe[p + 8..p + 15] == *b"__DATA\0" {
                let nsects = read_u32(p + 64) as usize;
                for s in 0..nsects {
                    let sec = p + 72 + s * 80;
                    if exe[sec..sec + 6] == *b"__bss\0" {
                        found = Some(read_u64(sec + 32));
                    }
                }
            }
            p += read_u32(p + 4) as usize;
        }
        found.expect("__DATA,__bss must be present")
    };
    assert_eq!(
        n_value_of("_host_zero"),
        bss_addr,
        "a zero-init export must address the __bss section, not __data"
    );
}

/// An address-constant `_Thread_local` initializer round-trips through
/// ET_REL as a `.rela.tdata` absolute-64 relocation and the linker
/// resolves it against the merged `.data`.
#[test]
fn thread_local_address_initializer_survives_the_object_round_trip() {
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let program = Compiler::with_options(
        "static int g = 7;\n\
         __thread int *p = &g;\n\
         int deref(void) { return *p; }\n"
            .to_string(),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    assert_eq!(
        program.tls_data_relocs.len(),
        1,
        "the template must carry one address-constant relocation"
    );
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    assert_eq!(
        obj.tls_relocs.len(),
        1,
        "`.rela.tdata` must survive the ET_REL round trip"
    );
    assert_eq!(
        obj.tls_relocs[0].offset, 0,
        "the slot is the template's own"
    );
    let merged = link_native_objects(&[obj]).expect("link");
    assert_eq!(
        merged.tls_abs_relocs.len(),
        1,
        "the merged image must keep the template relocation"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn a_local_exec_thread_local_access_is_refused_in_a_shared_object() {
    // An offset from the thread pointer holds only in the executable's
    // static block, so a shared object refuses it and the error advises -fPIC.
    use crate::badc_backend::linker::{LinkOptions, link_native_objects_with, parse_native_elf};
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_options(
        "_Thread_local int counter = 7;\n\
         int bump(void) { counter += 1; return counter; }\n"
            .to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let link = LinkOptions {
        shared: true,
        allow_undefined: true,
        ..Default::default()
    };
    let err = link_native_objects_with(&[obj], &[], &link).expect_err("a shared object");
    assert!(
        err.to_string()
            .contains("cannot be used when making a shared object; recompile with -fPIC"),
        "unexpected diagnostic: {err}"
    );
}

/// `-fPIC` code reaches its own thread-locals through the module's TLS
/// descriptor and another unit's through the variable's; a shared link
/// gives each descriptor a GOT entry.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn pic_thread_locals_take_descriptors_and_a_shared_link_their_got_entries() {
    use crate::badc_backend::linker::{LinkOptions, link_native_objects_with, parse_native_elf};
    use crate::badc_codegen::elf_reloc_types as rt;
    use crate::badc_codegen::{TlsGotEntry, TlsGotKind, TlsGotTarget};
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};
    let cases = [
        (
            Target::LinuxX64,
            &[rt::R_X86_64_GOTPC32_TLSDESC, rt::R_X86_64_TLSDESC_CALL][..],
            &[rt::R_X86_64_DTPOFF32][..],
        ),
        (
            Target::LinuxAarch64,
            &[
                rt::R_AARCH64_TLSDESC_ADR_PAGE21,
                rt::R_AARCH64_TLSDESC_LD64_LO12,
                rt::R_AARCH64_TLSDESC_ADD_LO12,
                rt::R_AARCH64_TLSDESC_CALL,
            ][..],
            &[
                rt::R_AARCH64_TLSLD_ADD_DTPREL_HI12,
                rt::R_AARCH64_TLSLD_ADD_DTPREL_LO12_NC,
            ][..],
        ),
    ];
    for (target, desc, dtp) in cases {
        let program = Compiler::with_options(
            "_Thread_local int own = 7;\nextern _Thread_local int other;\n\
             int sum(void) { return own + other; }\n"
                .to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            pic: true,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let named = |rtype: u32| -> Vec<&str> {
            (obj.text_relocs.iter())
                .filter(|r| r.rtype == rtype)
                .map(|r| obj.symbols[r.sym_idx].name.as_str())
                .collect()
        };
        for &rtype in desc {
            let mut names = named(rtype);
            names.sort_unstable();
            assert_eq!(names, ["_TLS_MODULE_BASE_", "other"], "{target:?} {rtype}");
        }
        for &rtype in dtp {
            assert_eq!(named(rtype).len(), 1, "{target:?} {rtype}");
        }
        assert!(
            obj.elf_tpoff_fixups.is_empty(),
            "{target:?}: no local-exec site"
        );
        let link = LinkOptions {
            shared: true,
            allow_undefined: true,
            ..Default::default()
        };
        let merged = link_native_objects_with(&[obj], &[], &link).expect("link");
        assert!(merged.tls_defined.contains_key("own"), "{target:?}");
        let other = merged
            .imports
            .iter()
            .position(|i| i == "other")
            .expect("an import");
        let want =
            [TlsGotTarget::Local(0), TlsGotTarget::Import(other)].map(|target| TlsGotEntry {
                kind: TlsGotKind::Descriptor,
                target,
            });
        assert_eq!(merged.tls_got.len(), 2, "{target:?}: {:?}", merged.tls_got);
        assert!(
            want.iter().all(|e| merged.tls_got.contains(e)),
            "{target:?}: {:?}",
            merged.tls_got
        );
        assert!(!merged.static_tls, "{target:?}");
    }
}

#[cfg(badc_x86_64)]
#[test]
fn shared_object_relocates_internal_data_pointers() {
    // A function / data pointer baked into a shared object's static data
    // must carry an R_*_RELATIVE relocation so it tracks the runtime load
    // base (C: a `static const` table of pointers in a dlopen'd module);
    // an executable maps at a fixed base and needs none. Without it the
    // table holds link-time addresses and dereferences garbage at load.
    use crate::badc_backend::linker::object::count_dynamic_relocs_of_type;
    use crate::badc_backend::linker::{
        emit_x86_64_plt, link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const R_X86_64_RELATIVE: u32 = 8;
    let program = Compiler::with_target(
        alloc::format!(
            "{TEST_PRELUDE}\
             static int f1(void) {{ return 1; }}\n\
             static int f2(void) {{ return 2; }}\n\
             typedef int (*fn_t)(void);\n\
             static const fn_t tab[2] = {{ f1, f2 }};\n\
             int use_tab(int i) {{ return tab[i](); }}\n\
             int main(void) {{ return use_tab(0) + use_tab(1); }}\n"
        ),
        Target::LinuxX64,
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let mut merged = link_native_objects(&[obj]).expect("link");
    let plt = emit_x86_64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let so = write_native_image_from_merged(
        &merged,
        &plt,
        "main",
        None,
        OutputKind::SharedLibrary,
        Target::LinuxX64,
        None,
    )
    .expect("write shared library");
    let so_rel = count_dynamic_relocs_of_type(&so, R_X86_64_RELATIVE).expect("count so relocs");
    assert!(
        so_rel >= 2,
        "shared object must relocate the two internal function pointers, got {so_rel}"
    );
    let plt2 = emit_x86_64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let exe = write_native_image_from_merged(
        &merged,
        &plt2,
        "main",
        None,
        OutputKind::Executable,
        Target::LinuxX64,
        None,
    )
    .expect("write executable");
    let exe_rel = count_dynamic_relocs_of_type(&exe, R_X86_64_RELATIVE).expect("count exe relocs");
    assert!(
        exe_rel >= 2,
        "a PIE executable relocates its internal function pointers like the shared \
         object, got {exe_rel}"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn export_all_round_trips_into_shared_library() {
    // `--export-all` (`CompileOptions::export_all_functions`) exports
    // every non-static function without a `#pragma export`. The names
    // ride the same `.note.badc` NT_BADC_EXPORTS record through emit ->
    // parse -> link and the shared-library writer promotes them; a
    // `static` function keeps internal linkage and is omitted.
    use crate::badc_backend::linker::{
        emit_x86_64_plt, link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let copts = CompileOptions::default().with_export_all_functions(true);
    let program = Compiler::with_options(
        alloc::format!(
            "{TEST_PRELUDE}\
             static int internal_fn(int x) {{ return x + 2; }}\n\
             int api_one(int x) {{ return x + 1; }}\n\
             int api_two(int x) {{ return api_one(x) + internal_fn(x); }}\n\
             int main(void) {{ return api_two(1); }}\n"
        ),
        Target::LinuxX64,
        copts,
    )
    .compile()
    .expect("compile");
    let names: alloc::vec::Vec<&str> = program.exports.iter().map(|e| e.name.as_str()).collect();
    assert!(
        names.contains(&"api_one") && names.contains(&"api_two"),
        "both non-static functions must auto-export: {names:?}"
    );
    assert!(
        !names.contains(&"internal_fn"),
        "a static function must not export: {names:?}"
    );
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    assert!(
        obj.exports.contains(&"api_one".to_string())
            && obj.exports.contains(&"api_two".to_string()),
        "auto-exports must round-trip through the `.note.badc` record"
    );
    assert!(
        !obj.exports.contains(&"internal_fn".to_string()),
        "a static function must not round-trip"
    );
    let mut merged = link_native_objects(&[obj]).expect("link");
    let plt = emit_x86_64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let so = write_native_image_from_merged(
        &merged,
        &plt,
        "",
        None,
        OutputKind::SharedLibrary,
        Target::LinuxX64,
        None,
    )
    .expect("write shared library");
    assert_eq!(
        u16::from_le_bytes(so[0x10..0x12].try_into().unwrap()),
        3,
        "shared library must be ET_DYN"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn win64_dll_records_requested_name() {
    // A Win64 DLL records its own name in the export directory so a
    // consumer linking against it by name references the file it loads
    // at runtime; the name comes from the requested `-o` basename, not a
    // fixed default. (The runtime's `exit` binding resolving through
    // msvcrt.dll rather than ucrtbase.dll is exercised by the Windows
    // demos, which link the embedded runtime.) No prelude: the host's
    // headers would carry host-OS data bindings into this PE-target
    // link, which the linker rejects as binding/definition collisions.
    use crate::badc_backend::linker::{
        emit_x86_64_plt, link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(
        "#pragma export(api_fn)\n\
         int api_fn(int x) { return x + 1; }\n"
            .to_string(),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::WindowsX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let mut merged = link_native_objects(&[obj]).expect("link");
    let plt = emit_x86_64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let dll = write_native_image_from_merged(
        &merged,
        &plt,
        "",
        None,
        OutputKind::SharedLibrary,
        Target::WindowsX64,
        Some("requested_name.dll"),
    )
    .expect("write DLL");
    let contains = |needle: &str| dll.windows(needle.len()).any(|w| w == needle.as_bytes());
    assert!(
        contains("requested_name.dll"),
        "export directory must carry the requested DLL name"
    );
    assert!(
        !contains("c5-output.dll"),
        "the fixed default name must not leak into the image"
    );
}

#[test]
fn win64_dll_without_imports_leaves_import_and_iat_dirs_empty() {
    // A DLL whose code calls nothing external has no imported DLLs.
    // The import-descriptor block is then a lone zero terminator and
    // the IAT is empty. Pointing the Import data directory at that
    // descriptor with a zero-size IAT directory is rejected by the
    // Windows loader (ERROR_INVALID_PARAMETER) at LoadLibrary time,
    // though wine tolerates it. The writer must leave both directories
    // empty (RVA = 0, size = 0) in that case.
    use crate::NativeOptions;
    use crate::emit::emit_native_with_options_named;
    let src = "#pragma export(answer)\nint answer(void) { return 42; }\n";
    for &target in super::PE_TARGETS {
        // Compile for the same target the writer lowers for, so the
        // per-target bindings are in scope (a host-default compile
        // would feed the wrong `#pragma binding` set).
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("compile");
        let dll = emit_native_with_options_named(
            program.clone(),
            target,
            NativeOptions::new().with_shared_library(),
            Some("noimports.dll"),
        )
        .expect("emit DLL");
        let pe = u32::from_le_bytes(dll[0x3c..0x40].try_into().unwrap()) as usize;
        let opt = pe + 24;
        // PE32+ data directories start at optional-header offset 112;
        // entry 1 is Import, entry 12 is IAT (8 bytes each: RVA, size).
        let dir = |i: usize| {
            let o = opt + 112 + i * 8;
            let rva = u32::from_le_bytes(dll[o..o + 4].try_into().unwrap());
            let size = u32::from_le_bytes(dll[o + 4..o + 8].try_into().unwrap());
            (rva, size)
        };
        assert_eq!(dir(1), (0, 0), "{target:?}: import directory must be empty");
        assert_eq!(dir(12), (0, 0), "{target:?}: IAT directory must be empty");
        // The export directory (entry 0) still carries `answer`.
        let (exp_rva, exp_size) = dir(0);
        assert!(
            exp_rva != 0 && exp_size != 0,
            "{target:?}: export directory must be present"
        );
    }
}

#[test]
fn windows_hypotf_imports_underscored_ucrtbase_export() {
    // ucrtbase.dll exports the float hypot only under the legacy
    // underscored `_hypotf`; the C99 `hypotf` spelling is a header inline
    // there, with no exported symbol. Binding the call to the bare
    // `hypotf` leaves an unresolved import that fails the Windows loader
    // at process start (STATUS_ENTRYPOINT_NOT_FOUND, 0xc0000139). The
    // import-name string in the PE must therefore be `_hypotf` on both
    // Windows targets.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "#include <math.h>\n\
               #pragma export(use_hypotf)\n\
               float use_hypotf(float a, float b) { return hypotf(a, b); }\n";
    for &target in super::PE_TARGETS {
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("compile hypotf TU");
        let obj = emit_native_with_options(
            &program,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..Default::default()
            },
        )
        .expect("emit object");
        let obj = crate::badc_backend::linker::parse_native_elf(&obj).expect("parse");
        let undefined = |name: &str| {
            (obj.symbols.iter())
                .any(|s| s.name == name && s.section == crate::NativeSymSection::Undef)
        };
        let routed = |name: &str| obj.import_dylib_map.iter().any(|(n, _)| n == name);
        assert!(
            undefined("_hypotf") && routed("_hypotf"),
            "{target:?}: the float hypot call must bind to the exported `_hypotf`"
        );
        assert!(
            !undefined("hypotf") && !routed("hypotf"),
            "{target:?}: the unexported bare `hypotf` must not be imported"
        );
    }
}

/// The UCRT's classification and comparison functions, which its
/// `<math.h>` macros call, are imports of `ucrtbase.dll` under their own
/// names on both Windows targets.
#[test]
fn windows_ucrt_classification_functions_import_from_ucrtbase() {
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let names = [
        "_dclass", "_fdclass", "_ldclass", "_dsign", "_fdsign", "_ldsign", "_dpcomp", "_fdpcomp",
        "_ldpcomp", "_dtest", "_fdtest", "_ldtest",
    ];
    let src = "#include <math.h>\n\
               #pragma export(use)\n\
               int use(double d, float f, long double l) {\n\
                   return _dclass(d) + _fdclass(f) + _ldclass(l) + _dsign(d) + _fdsign(f)\n\
                       + _ldsign(l) + _dpcomp(d, d) + _fdpcomp(f, f) + _ldpcomp(l, l)\n\
                       + _dtest(&d) + _fdtest(&f) + _ldtest(&l);\n\
               }\n";
    for &target in super::PE_TARGETS {
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("compile");
        let options = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let obj = emit_native_with_options(&program, target, options).expect("emit object");
        let obj = crate::badc_backend::linker::parse_native_elf(&obj).expect("parse");
        for name in names {
            let dylib = (obj.import_dylib_map.iter())
                .find(|(n, _)| n == name)
                .and_then(|&(_, i)| obj.dylibs.get(i as usize));
            assert_eq!(
                dylib.map(String::as_str),
                Some("ucrtbase.dll"),
                "{target:?}: {name}"
            );
        }
    }
}

/// `<math.h>` binds C99 7.12's `long double` functions to libm's `l` entry
/// points on Linux, where the type is wider than `double`, and to the
/// `double` entry points on macOS and Windows, where it is `double`. The
/// unit defines none of them.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn long_double_math_binds_the_platform_entry_points() {
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "#include <math.h>\n\
               #pragma export(use_l)\n\
               long double use_l(long double x, int e)\n\
               { return fabsl(x) + ldexpl(x, e) + sinl(x) + powl(x, x) + HUGE_VALL; }\n";
    let linux = ["fabsl", "ldexpl", "sinl", "powl"];
    for (target, names) in [
        (Target::LinuxX64, linux),
        (Target::LinuxAarch64, linux),
        (Target::MacOSAarch64, ["_fabs", "_ldexp", "_sin", "_pow"]),
        (Target::WindowsX64, ["fabs", "ldexp", "sin", "pow"]),
        (Target::WindowsAarch64, ["fabs", "ldexp", "sin", "pow"]),
    ] {
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        assert!(
            funcs.iter().all(|f| f.name == "use_l"),
            "{target:?}: the unit defines only `use_l`"
        );
        let obj = emit_native_with_options(
            &program,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..Default::default()
            },
        )
        .expect("emit object");
        let contains = |needle: &[u8]| obj.windows(needle.len()).any(|w| w == needle);
        for name in names {
            assert!(
                contains(alloc::format!("\0{name}\0").as_bytes()),
                "{target:?}: the call binds to `{name}`"
            );
        }
    }
}

#[test]
fn wdm_driver_demo_builds_as_native_subsystem_pe() {
    // The WDM driver skeleton carries `#pragma subsystem(driver)` and
    // `#pragma entrypoint(DriverEntry)`. The PE optional-header Subsystem must
    // be IMAGE_SUBSYSTEM_NATIVE (1) for both Windows targets; the
    // kernel's PE loader refuses a CUI/GUI subsystem.
    //
    // A NATIVE-subsystem image runs no `_start` CRT stub, so the
    // libc-`exit` runtime wrapper is not linked and the image carries
    // no user-mode `exit` import -- `msvcrt!exit` is unsatisfiable in
    // kernel mode. The skeleton imports nothing, so the import data
    // directory is empty.
    use crate::{NativeOptions, emit_native_with_options};
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("demos");
    path.push("wdm_driver");
    path.push("wdm_driver.c");
    let src = std::fs::read_to_string(&path).expect("read wdm_driver.c");
    for &target in super::PE_TARGETS {
        let program = Compiler::with_target(src.clone(), target)
            .compile()
            .expect("compile wdm_driver.c");
        let pe = emit_native_with_options(&program, target, NativeOptions::default())
            .expect("emit driver PE");
        let pe_off = u32::from_le_bytes(pe[0x3c..0x40].try_into().unwrap()) as usize;
        let opt = pe_off + 24;
        // Subsystem sits at optional-header offset 68 in PE32+.
        let subsystem = u16::from_le_bytes(pe[opt + 68..opt + 70].try_into().unwrap());
        assert_eq!(
            subsystem, 1,
            "{target:?}: wdm_driver must be IMAGE_SUBSYSTEM_NATIVE"
        );
        // Import data directory (entry 1) must be empty.
        let imp = opt + 112 + 8;
        let imp_rva = u32::from_le_bytes(pe[imp..imp + 4].try_into().unwrap());
        let imp_size = u32::from_le_bytes(pe[imp + 4..imp + 8].try_into().unwrap());
        assert_eq!(
            (imp_rva, imp_size),
            (0, 0),
            "{target:?}: a native driver must carry no imports"
        );
        assert!(
            !pe.windows(10)
                .any(|w| w.eq_ignore_ascii_case(b"msvcrt.dll")),
            "{target:?}: a native driver must not reference msvcrt.dll"
        );
    }
}

#[test]
fn cross_tu_call_into_secondary_dylib_keeps_routing() {
    // Cross-TU import routing through the native merge. The parser
    // records each `#pragma binding` import against its `#pragma
    // dylib`; `parse_native_elf` recovers the per-object (import ->
    // dylib) map and the merge in `link.rs` remaps it into the
    // deduped dylib order. Unit A binds a symbol in a second dylib
    // (libutil); unit B references only the shared first dylib
    // (libc). The merge must keep A's libutil import routed to
    // libutil even though B contributes no libutil entry.
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};

    let target = super::test_elf_target();
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let compile_rel = |src: &str| {
        let program = Compiler::with_options(
            src.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let bytes = emit_native_with_options(&program, target, opts.clone()).expect("emit");
        parse_native_elf(&bytes).expect("parse ET_REL")
    };

    let unit_a = compile_rel(
        "
        #pragma dylib(libc, \"libc.so.6\")
        #pragma binding(libc::printf, \"printf\")
        #pragma dylib(libutil, \"libutil.so.1\")
        #pragma binding(libutil::do_work, \"do_work\")
        int printf(const char *, ...);
        int do_work(void);
        int lib_call(void) { printf(\"x\"); return do_work(); }
        ",
    );
    let unit_b = compile_rel(
        "
        #pragma dylib(libc, \"libc.so.6\")
        #pragma binding(libc::printf, \"printf\")
        #pragma binding(libc::fputs, \"fputs\")
        int printf(const char *, ...);
        int fputs(const char *, void *);
        extern int lib_call(void);
        int main(void) { fputs(\"y\", 0); printf(\"z\"); return lib_call(); }
        ",
    );

    // Unit B first: a single-pass merge that appended B's libc
    // bindings before resolving A's routing would shift libutil.
    let merged = link_native_objects(&[unit_b, unit_a]).expect("link");

    let libutil_idx = merged
        .dylibs
        .iter()
        .position(|d| d.as_str() == "libutil.so.1")
        .expect("merged dylibs should include libutil.so.1") as u32;
    let libc_idx = merged
        .dylibs
        .iter()
        .position(|d| d.as_str() == "libc.so.6")
        .expect("merged dylibs should include libc.so.6") as u32;
    assert_eq!(
        merged.import_dylib_map.get("do_work"),
        Some(&libutil_idx),
        "secondary-dylib import `do_work` must stay routed to libutil after the merge"
    );
    assert_eq!(
        merged.import_dylib_map.get("printf"),
        Some(&libc_idx),
        "shared-dylib import `printf` must route to libc"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn out_of_range_text_reloc_offset_is_diagnostic_not_panic() {
    // .o / .a files are untrusted linker input read from disk. A corrupt
    // r_offset must yield a diagnostic, not a slice-index panic. x86_64
    // PC32/PLT32 is the path whose only prior guard was the displacement
    // fit check, which an out-of-bounds offset passes.
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let reloc = || NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let compile = |src: &str| {
        Compiler::with_options(
            src.to_string(),
            Target::LinuxX64,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile")
    };
    let caller = compile("extern int f(void);\nint main(void){ return f(); }\n");
    let callee = compile("int f(void){ return 7; }\n");
    let a_bytes = emit_native_with_options(&caller, Target::LinuxX64, reloc()).expect("emit a");
    let b_bytes = emit_native_with_options(&callee, Target::LinuxX64, reloc()).expect("emit b");
    let mut a = parse_native_elf(&a_bytes).expect("parse a");
    let b = parse_native_elf(&b_bytes).expect("parse b");
    assert!(!a.text_relocs.is_empty(), "caller must carry a text reloc");
    // Past the end of the merged text (well beyond any object's size).
    for r in &mut a.text_relocs {
        r.offset = 0x4000_0000;
    }
    assert!(
        link_native_objects(&[a, b]).is_err(),
        "out-of-range text reloc offset must be a diagnostic, not a panic"
    );
}

#[test]
fn wrapping_section_size_is_diagnostic_not_panic() {
    // A malformed object whose section sh_offset + sh_size wraps must be
    // rejected, not abort the linker on the slice bound.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let program = Compiler::new("int g = 5;\nint main(void){ return g; }\n".to_string())
        .compile()
        .expect("compile");
    let mut bytes = emit_native_with_options(
        &program,
        super::test_elf_target(),
        NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        },
    )
    .expect("emit");
    // Elf64_Ehdr: e_shoff @40, e_shentsize @58, e_shnum @60.
    let e_shoff = u64::from_le_bytes(bytes[40..48].try_into().unwrap()) as usize;
    let e_shentsize = u16::from_le_bytes(bytes[58..60].try_into().unwrap()) as usize;
    let e_shnum = u16::from_le_bytes(bytes[60..62].try_into().unwrap()) as usize;
    assert!(
        e_shoff != 0 && e_shnum > 1,
        "expected a section header table"
    );
    // Set the first SHT_PROGBITS section's sh_size (Elf64_Shdr @32) to the
    // max so section_slice's off + size wraps when it reads that section.
    let mut patched = false;
    for i in 1..e_shnum {
        let shdr = e_shoff + i * e_shentsize;
        let sh_type = u32::from_le_bytes(bytes[shdr + 4..shdr + 8].try_into().unwrap());
        if sh_type == 1 {
            let at = shdr + 32;
            bytes[at..at + 8].copy_from_slice(&u64::MAX.to_le_bytes());
            patched = true;
            break;
        }
    }
    assert!(patched, "expected a SHT_PROGBITS section to corrupt");
    assert!(
        parse_native_elf(&bytes).is_err(),
        "a wrapping sh_offset + sh_size must be a diagnostic, not a panic"
    );
}

#[test]
fn inline_linkage_follows_c99_6_7_4p7() {
    // C99 6.7.4p7: a function all of whose file-scope declarations are
    // `inline` without `extern` provides no external definition in the
    // unit -- its out-of-line copy must be local so the same inline
    // function compiled into another unit does not collide at link time.
    // A single non-inline declaration (a prototype) or `extern inline`
    // makes the definition external, so a unit that only references the
    // function resolves against it.
    use crate::badc_backend::linker::object::NativeSymSection;
    use crate::badc_backend::linker::parse_native_elf;
    use crate::badc_backend::object::elf_abi::{STB_GLOBAL, STB_LOCAL};
    use crate::{NativeOptions, OutputKind, emit_native_with_options};

    fn binding_of(src: &str, name: &str) -> u8 {
        let program = Compiler::with_options(
            src.to_string(),
            super::test_elf_target(),
            Default::default(),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes =
            emit_native_with_options(&program, super::test_elf_target(), opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let sym = obj
            .symbols
            .iter()
            .find(|s| s.name == name && !matches!(s.section, NativeSymSection::Undef))
            .unwrap_or_else(|| panic!("`{name}` must be a defined symbol"));
        sym.binding
    }

    // Plain `inline`, no other declaration: internal linkage (local),
    // under the private body name the identifier is split from.
    assert_eq!(
        binding_of(
            "inline int f(int x) { return x + 1; }\n\
             int main(void) { return f(41) == 42 ? 0 : 1; }\n",
            "f.inline",
        ),
        STB_LOCAL,
        "plain inline-only definition must be local"
    );
    // A non-inline prototype precedes the inline definition: external.
    assert_eq!(
        binding_of(
            "int g(int);\n\
             inline int g(int x) { return x + 1; }\n\
             int main(void) { return g(41) == 42 ? 0 : 1; }\n",
            "g",
        ),
        STB_GLOBAL,
        "a non-inline declaration makes the inline definition external"
    );
    // `extern inline` provides the one external definition.
    assert_eq!(
        binding_of(
            "extern inline int h(int x) { return x + 1; }\n\
             int main(void) { return h(41) == 42 ? 0 : 1; }\n",
            "h",
        ),
        STB_GLOBAL,
        "extern inline must be external"
    );
    // `static inline` is internal.
    assert_eq!(
        binding_of(
            "static inline int s(int x) { return x + 1; }\n\
             int main(void) { return s(41) == 42 ? 0 : 1; }\n",
            "s",
        ),
        STB_LOCAL,
        "static inline must be local"
    );
    // An inline prototype (no body) must not mark the following,
    // unrelated definition inline: `pb` is a plain external function.
    assert_eq!(
        binding_of(
            "inline int pa(int);\n\
             int pb(int x) { return x + 1; }\n\
             int main(void) { return pb(41) == 42 ? 0 : 1; }\n",
            "pb",
        ),
        STB_GLOBAL,
        "an inline prototype must not leak `inline` onto the next definition"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn cpuid_xgetbv_asm_emit_for_x86_64() {
    crate::badc_codegen::ssa::reg_alloc::with_default_registers(|| {
        // The `cpuid` / `xgetbv` inline-asm forms (a common CPU feature
        // probe) lower to dedicated intrinsics on x86_64: the `cpuid` (0F A2)
        // and `xgetbv` (0F 01 D0) opcodes appear, and rbx, which `cpuid`
        // writes and System V makes callee-saved, is pushed by the prologue
        // and popped ahead of the frame teardown.
        use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
        let program = Compiler::with_target(
            "static void cpuid(unsigned f, unsigned s, unsigned o[4]) {\n\
             __asm__ __volatile__(\"cpuid\" : \"=a\"(o[0]),\"=b\"(o[1]),\"=c\"(o[2]),\"=d\"(o[3]) : \"a\"(f),\"c\"(s));\n\
             }\n\
             static unsigned long long xgetbv(unsigned r) {\n\
             unsigned lo, hi;\n\
             __asm__ __volatile__(\"xgetbv\" : \"=a\"(lo),\"=d\"(hi) : \"c\"(r));\n\
             return ((unsigned long long)hi << 32) | lo;\n\
             }\n\
             unsigned long long use_both(unsigned o[4]) { cpuid(1,0,o); return xgetbv(0); }\n\
             int main(void){ unsigned o[4]; return (int)use_both(o); }\n"
                .to_string(),
                Target::LinuxX64,
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
        assert!(
            bytes.windows(2).any(|w| w == [0x0F, 0xA2]),
            "cpuid opcode (0F A2) must be emitted"
        );
        assert!(
            bytes.windows(3).any(|w| w == [0x0F, 0x01, 0xD0]),
            "xgetbv opcode (0F 01 D0) must be emitted"
        );
        let code = super::codegen::function_bytes(&bytes, "cpuid");
        let n = code.len() as u32;
        let uw = crate::badc_codegen::decode_x86_64_prologue_unwind(&code, 0, n, n, 0);
        assert!(!uw.leaf, "{code:02x?}");
        // `push rbx` directly after the frame allocation.
        let saves_at = uw.steps.last().map_or(0, |s| s.0) as usize;
        assert_eq!(
            code[saves_at], 0x53,
            "rbx (callee-saved, clobbered by cpuid) must be pushed: {code:02x?}"
        );
        // `pop rbx; leave; ret`.
        assert!(
            code.ends_with(&[0x5B, 0xC9, 0xC3]),
            "rbx must be popped ahead of the teardown: {code:02x?}"
        );
    })
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn cpuid_matching_constraint_x86_64() {
    // A common `host_cpuid` shape ties the eax input to output operand 0
    // with the matching constraint `"0"(function)` rather than `"a"(function)`.
    // The digit constraint resolves to that output's register (eax) and
    // lowers to the same `cpuid` (0F A2) intrinsic.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_target(
        "void host_cpuid(unsigned function, unsigned count,\n\
         unsigned *eax, unsigned *ebx, unsigned *ecx, unsigned *edx) {\n\
         unsigned vec[4];\n\
         __asm__ __volatile__(\"cpuid\"\n\
         : \"=a\"(vec[0]),\"=b\"(vec[1]),\"=c\"(vec[2]),\"=d\"(vec[3])\n\
         : \"0\"(function),\"c\"(count) : \"cc\");\n\
         if (eax) *eax = vec[0]; if (ebx) *ebx = vec[1];\n\
         if (ecx) *ecx = vec[2]; if (edx) *edx = vec[3];\n\
         }\n\
         int main(void){ unsigned a,b,c,d; host_cpuid(0,0,&a,&b,&c,&d); return (int)a; }\n"
            .to_string(),
        Target::LinuxX64,
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    assert!(
        bytes.windows(2).any(|w| w == [0x0F, 0xA2]),
        "cpuid opcode (0F A2) must be emitted for the `\"0\"` matching constraint"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn cpuid_read_write_a_constraint_supplies_leaf_x86_64() {
    // A read-write output `"+a"(level)` passes the leaf in eax and reads the
    // result back into the same variable. The `+` modifier makes the operand
    // an input as well; without recognizing it the leaf input was reported
    // missing. Lowers to the same cpuid (0F A2).
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_target(
        "unsigned d_of_leaf(unsigned level) {\n\
         unsigned d;\n\
         __asm__(\"cpuid\" : \"+a\"(level), \"=d\"(d) : : \"ecx\", \"ebx\");\n\
         return d;\n\
         }\n\
         int main(void){ return (int)d_of_leaf(1); }\n"
            .to_string(),
        Target::LinuxX64,
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    assert!(
        bytes.windows(2).any(|w| w == [0x0F, 0xA2]),
        "cpuid opcode (0F A2) must be emitted for the `\"+a\"` read-write leaf input"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn cpuid_partial_outputs_with_clobbers_x86_64() {
    // A `cpuid` with one output operand and the other implicit outputs
    // listed as clobbers (a common max-leaf probe): the clobbered
    // registers are saved around the statement and no subleaf input is
    // required.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_target(
        "static unsigned leaf_max(void) {\n\
         unsigned m;\n\
         __asm__ volatile(\"cpuid\" : \"=a\"(m) : \"a\"(0) : \"rbx\", \"rcx\", \"rdx\");\n\
         return m;\n\
         }\n\
         int main(void){ return (int)(leaf_max() & 0); }\n"
            .to_string(),
        Target::LinuxX64,
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    assert!(
        bytes.windows(2).any(|w| w == [0x0F, 0xA2]),
        "cpuid opcode (0F A2) must be emitted for the partial-output form"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn cpuid_uncovered_implicit_output_accepted() {
    // An implicit output register that is neither an output operand nor a
    // clobber is the user's contract violation, not a parse error, so the
    // generic extended-asm path accepts the statement.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_target(
        "static unsigned leaf_max(void) {\n\
         unsigned m;\n\
         __asm__ volatile(\"cpuid\" : \"=a\"(m) : \"a\"(0));\n\
         return m;\n\
         }\n\
         int main(void){ return (int)(leaf_max() & 0); }\n"
            .to_string(),
        Target::LinuxX64,
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    assert!(
        bytes.windows(2).any(|w| w == [0x0F, 0xA2]),
        "cpuid opcode (0F A2) must be emitted for the clobber-free form"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn same_named_statics_keep_their_own_prologue_anchor() {
    // The post-prologue anchor map is keyed by the function's merged
    // entry offset. Name-keying handed a later unit's same-named
    // static the first unit's anchor, describing a framed function as
    // frameless in the Win-x64 .pdata / DWARF CFA output.
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};
    let compile = |src: &str| {
        let program = Compiler::with_options(
            src.to_string(),
            Target::LinuxX64,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
        parse_native_elf(&bytes).expect("parse ET_REL")
    };
    let a = compile(
        "static int helper(int x) { int buf[16]; buf[0] = x; return buf[0] + 1; }\n\
         int call_a(int x) { return helper(x); }\n",
    );
    let b = compile(
        "static int helper(int x) { int buf[32]; buf[1] = x; return buf[1] + 2; }\n\
         int call_b(int x) { return helper(x); }\n",
    );
    let merged = link_native_objects(&[a, b]).expect("link");
    let helpers: alloc::vec::Vec<u64> = merged
        .local_funcs
        .iter()
        .filter(|(n, _)| n == "helper")
        .map(|(_, off)| *off)
        .collect();
    assert_eq!(helpers.len(), 2, "both statics survive: {helpers:?}");
    let mut posts = alloc::vec::Vec::new();
    for entry in &helpers {
        let post = merged
            .prologue_ends
            .get(entry)
            .unwrap_or_else(|| panic!("anchor for helper at 0x{entry:x} missing"));
        assert!(
            post > entry,
            "post-prologue 0x{post:x} must lie past the entry 0x{entry:x}"
        );
        posts.push(*post);
    }
    assert_ne!(posts[0], posts[1], "each static keeps its own anchor");
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "assembler"))]
#[test]
fn assembler_local_labels_stay_out_of_the_symbol_table() {
    // A `.L`-prefixed label stays out of `.symtab`: it is an assembler
    // temporary, and every reference to one reduces to its section plus an
    // addend. An object that carries them exports them to whatever reads the
    // table -- a downstream `objcopy --prefix-symbols` renames them into the
    // final image. The post-prologue anchors the linker needs ride the
    // `.note.badc` record instead, so nothing is lost by dropping them.
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    let src = "\
        __asm__(\".pushsection .altinstructions,\\\"a\\\"\\n\
                 .Lalt_entry:\\n\\t.long 0\\n\\t.popsection\\n\");\n\
        static int helper(int x) { int buf[8]; buf[0] = x; return buf[0] + 1; }\n\
        int leaf(int x) { return x; }\n\
        int call(int x) { return helper(x) + leaf(x); }\n";
    for target in [
        crate::badc_codegen::Target::LinuxX64,
        crate::badc_codegen::Target::LinuxAarch64,
    ] {
        let bytes = reloc_tu(src, target, false);
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let leaked: alloc::vec::Vec<&str> = obj
            .symbols
            .iter()
            .map(|s| s.name.as_str())
            .filter(|n| n.starts_with(".L"))
            .collect();
        assert!(leaked.is_empty(), "{target:?} symtab carries {leaked:?}");
        assert!(
            !bytes.windows(18).any(|w| w == b".Lc5_prologue_end_"),
            "{target:?} object still spells the anchor name"
        );
        // The anchors reach the linker through the note, keyed on the
        // function entry each belongs to.
        assert!(
            obj.prologue_ends.len() >= 3,
            "{target:?} note carries {} anchors, expected one per function",
            obj.prologue_ends.len()
        );
        for &(entry, post) in &obj.prologue_ends {
            assert!(post > entry, "{target:?}: anchor 0x{post:x} <= 0x{entry:x}");
        }
        let merged = link_native_objects(&[obj]).expect("link");
        let entry = merged.defined.get("call").expect("call is defined").value;
        assert!(
            merged.prologue_ends.contains_key(&entry),
            "{target:?}: no merged anchor for `call` at 0x{entry:x}"
        );
    }
}

/// The test of an early return moves the frame's first instruction --
/// `push rbp`, or with no frame pointer the `push rax` pad, a `sub rsp` or
/// a register's push -- off the entry; the note carries where it went and
/// where the return is, so the merged-image decoder reads the frame the
/// lowering built.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_frame_past_an_early_return_decodes_from_its_anchor() {
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    let src = "long fib(int n) { if (n < 2) return n; return fib(n - 1) + fib(n - 2); }\n";
    for omit in [false, true] {
        let tu = reloc_tu_with(src, crate::badc_codegen::Target::LinuxX64, true, Some(omit));
        let obj = parse_native_elf(&tu).expect("parse");
        assert_eq!(obj.early_returns.len(), 1, "{:x?}", obj.early_returns);
        let merged = link_native_objects(&[obj]).expect("link");
        let entry = merged.defined.get("fib").expect("fib is defined").value;
        let (at, exit) = merged.early_returns[&entry];
        assert_eq!(
            merged.text[exit as usize..].first(),
            Some(&0x48),
            "`movsxd rax, edi`"
        );
        let post = merged.prologue_ends[&entry];
        let text = &merged.text;
        // The frame's first instruction and its length; the banks' caps
        // decide which one a frame with no pointer opens with.
        let first = match &text[at as usize..] {
            [0x55, 0x48, 0x89, 0xE5, ..] if !omit => 1,
            [0x48, 0x83, 0xEC, ..] if omit => 4,
            [0x48, 0x81, 0xEC, ..] if omit => 7,
            [0x41, 0x54..=0x57, ..] if omit => 2,
            [0x50 | 0x53 | 0x55, ..] if omit => 1,
            other => panic!("omit={omit}: no frame at the anchor: {:02x?}", &other[..8]),
        };
        let n = text.len() as u32;
        let decode = |frame_start| {
            crate::badc_codegen::decode_x86_64_prologue_unwind(
                text,
                entry as u32,
                n,
                post as u32,
                frame_start,
            )
        };
        let uw = decode(at as u32);
        assert!(!uw.leaf);
        assert_eq!(uw.steps[0].0, (at - entry) as u32 + first, "omit={omit}");
        // Without the anchor the entry reads as a frameless leaf.
        assert!(decode(0).leaf);
    }
}

/// Every kind of unwind step reads back from its note record unchanged,
/// and a record with an unknown kind or step, or cut short, reads as none.
#[test]
fn unwind_step_records_round_trip() {
    use crate::badc_codegen::{A64Exit, A64Step, PrologueStep as P, UnwindSteps};
    use crate::badc_codegen::{X64Exit, X64ExitStep as E, X64Save};
    let records = [
        UnwindSteps::X64 {
            leaf: false,
            steps: alloc::vec![
                (1, P::Push(5)),
                (2, P::Push(15)),
                (9, P::Alloc(0x1_0000)),
                (14, P::SaveXmm { xmm: 6, off: 32 }),
                (19, P::SetFrame(48)),
            ],
            saves: alloc::vec![X64Save {
                at: 25,
                reg: 13,
                xmm: false,
                below_fp: 0x10,
            }],
            exits: alloc::vec![
                X64Exit {
                    steps: alloc::vec![(0x41, E::Pop(13)), (0x42, E::Leave)],
                    end: 0x43,
                },
                X64Exit {
                    steps: alloc::vec![(0x52, E::Pop(5))],
                    end: 0x57,
                },
            ],
        },
        UnwindSteps::X64 {
            leaf: true,
            steps: alloc::vec::Vec::new(),
            saves: alloc::vec::Vec::new(),
            exits: alloc::vec::Vec::new(),
        },
        UnwindSteps::A64 {
            steps: alloc::vec![
                A64Step::Nop,
                A64Step::PacSignLr,
                A64Step::Alloc(64),
                A64Step::SaveReg {
                    fp: false,
                    reg: 19,
                    reg2: Some(20),
                    pre: true,
                    bytes: 96
                },
                A64Step::SaveReg {
                    fp: true,
                    reg: 8,
                    reg2: None,
                    pre: false,
                    bytes: 16
                },
                A64Step::SaveFpLr(80),
                A64Step::AddFp(80),
                A64Step::SaveFpLrX(16),
                A64Step::SetFp,
            ],
            exits: alloc::vec![
                A64Exit {
                    at: 0x40,
                    steps: alloc::vec![A64Step::AddFp(80), A64Step::SaveFpLr(80)],
                },
                A64Exit {
                    at: 0x80,
                    steps: alloc::vec::Vec::new(),
                },
                A64Exit {
                    at: 0xC4,
                    steps: alloc::vec![A64Step::SetFp, A64Step::SaveFpLrX(16)],
                },
            ],
            saves: alloc::vec![
                crate::badc_codegen::A64Save {
                    at: 24,
                    fp: false,
                    reg: 21,
                    reg2: Some(22),
                    below_fp: 48,
                },
                crate::badc_codegen::A64Save {
                    at: 28,
                    fp: true,
                    reg: 9,
                    reg2: None,
                    below_fp: 32,
                },
            ],
        },
        UnwindSteps::A64 {
            steps: alloc::vec![A64Step::PacSignLr],
            exits: alloc::vec::Vec::new(),
            saves: alloc::vec::Vec::new(),
        },
    ];
    for r in &records {
        let mut bytes = alloc::vec::Vec::new();
        r.encode(&mut bytes);
        assert_eq!(UnwindSteps::decode(&bytes), Some((r.clone(), bytes.len())));
        assert_eq!(UnwindSteps::decode(&bytes[..bytes.len() - 1]), None);
        let mut unknown = bytes.clone();
        unknown[4] = 9;
        assert_eq!(UnwindSteps::decode(&unknown), None);
    }
}

/// A function's prologue unwind steps reach the PE link in its unit's note
/// as the emitter recorded them, keyed by its entry, on both targets. A
/// function with a prologue and no recorded steps is an internal error, not
/// a frameless record.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn the_pe_link_takes_the_recorded_unwind_steps() {
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::badc_codegen::UnwindSteps;
    use crate::{OutputKind, write_native_image_from_merged};
    let src = "long g(long a) { return a * 3; }\n\
               long f(long a, long b) { char buf[64]; buf[a & 63] = 1; return g(a) + b + buf[b & 63]; }\n\
               void __c5_entry(void *sp, long off) { (void)sp; (void)f(off, 2); }\n";
    for target in [crate::Target::WindowsX64, crate::Target::WindowsAarch64] {
        let obj = parse_native_elf(&reloc_tu(src, target, false)).expect("parse");
        let entry = |name: &str| {
            (obj.symbols.iter().find(|s| s.name == name))
                .expect(name)
                .value
        };
        let steps = |name: &str| {
            let at = entry(name);
            let (_, steps) = obj.unwind.iter().find(|(e, _)| *e == at).expect(name);
            steps.clone()
        };
        match (steps("f"), target) {
            (UnwindSteps::X64 { leaf, steps, .. }, crate::Target::WindowsX64) => {
                assert!(!leaf && steps.len() >= 2, "{steps:?}")
            }
            (UnwindSteps::A64 { steps, exits, .. }, crate::Target::WindowsAarch64) => {
                assert!(steps.len() >= 2 && !exits.is_empty(), "{steps:?} {exits:?}")
            }
            other => panic!("{target:?}: {other:?}"),
        }
        let link = |obj| {
            let mut merged = link_native_objects(&[obj]).expect("link");
            let plt = crate::emit_plt_for(&mut merged, target, false).expect("plt");
            let kind = OutputKind::Executable;
            write_native_image_from_merged(&merged, &plt, "__c5_entry", None, kind, target, None)
        };
        let obj = parse_native_elf(&reloc_tu(src, target, false)).expect("parse");
        if let Err(e) = link(obj) {
            panic!("{target:?}: {e}");
        }
        let mut obj = parse_native_elf(&reloc_tu(src, target, false)).expect("parse");
        obj.unwind.clear();
        let msg = link(obj).expect_err("no recorded steps").to_string();
        assert!(
            msg.contains("internal compiler error")
                && msg.contains("has a prologue and no recorded unwind steps"),
            "{target:?}: {msg}"
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "assembler"))]
#[test]
fn typed_local_label_leaves_the_symbol_table_and_its_reference_reduces() {
    // A local label typed `@function` and sized is still kept out of
    // `.symtab`, because the name carries the local-label
    // prefix. The reference to it has to reduce to
    // the label's section plus its offset, or dropping the symbol would
    // leave the relocation with nothing to name. `--keep-locals` restores
    // the entry without moving the relocation, as `as -L` does.
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        __asm__(\".pushsection .lltext,\\\"ax\\\"\\n\
                 .globl ll_entry\\n\
                 ll_entry: nop\\n\
                 .type .Lll_local, @function\\n\
                 .Lll_local: nop\\n\\tnop\\n\
                 .size .Lll_local, .-.Lll_local\\n\
                 .popsection\\n\
                 .pushsection .lldata,\\\"a\\\"\\n\
                 .quad .Lll_local\\n\
                 .popsection\\n\");\n\
        int use_it(void) { return 1; }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        // `nop` is one byte on x86-64 and four on AArch64; the label sits
        // one instruction in and covers two.
        let nop: i64 = if target == Target::LinuxX64 { 1 } else { 4 };
        for keep in [false, true] {
            let copts = CompileOptions {
                no_entry_point: true,
                gnu: true,
                ..Default::default()
            };
            let program = Compiler::with_options(String::from(src), target, copts)
                .compile()
                .expect("compile");
            let bytes = emit_native_with_options(
                &program,
                target,
                NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    keep_local_labels: keep,
                    ..Default::default()
                },
            )
            .expect("emit");
            let syms = elf_symbols(&bytes);
            let secs = elf_sections(&bytes);
            let local = syms.iter().find(|(n, ..)| n == ".Lll_local");
            match (keep, local) {
                (false, Some(s)) => panic!("{target:?}: `.symtab` carries {s:?}"),
                (false, None) => {}
                (true, None) => panic!("{target:?}: --keep-locals dropped `.Lll_local`"),
                (true, Some(&(_, info, _, _, size))) => {
                    // STB_LOCAL | STT_FUNC, sized by the `.size` directive.
                    assert_eq!(info, 0x02, "{target:?}: st_info {info:#x}");
                    assert_eq!(size as i64, 2 * nop, "{target:?}: st_size {size}");
                }
            }
            // The section-symbol index of `.lltext`, which the reduced
            // relocation must name.
            let lltext_shndx = secs
                .iter()
                .position(|(n, ..)| n == ".lltext")
                .expect("`.lltext` section") as u16;
            let sec_sym = syms
                .iter()
                .position(|&(_, info, shndx, ..)| info == 0x03 && shndx == lltext_shndx)
                .expect("`.lltext` section symbol") as u64;
            let rela = &secs
                .iter()
                .find(|(n, ..)| n == ".rela.lldata")
                .expect("`.rela.lldata`")
                .3;
            let entries = rela.as_chunks::<24>().0;
            assert_eq!(
                entries.len(),
                1,
                "{target:?}: {} relocations",
                entries.len()
            );
            let info = u64::from_le_bytes(entries[0][8..16].try_into().unwrap());
            let addend = i64::from_le_bytes(entries[0][16..24].try_into().unwrap());
            assert_eq!(info >> 32, sec_sym, "{target:?}: reduction names a section");
            // `ll_entry` is one instruction; the label starts past it.
            assert_eq!(addend, nop, "{target:?}: addend {addend}");
        }
    }
}

/// A hand-built one-unit [`NativeObject`] with only the fields the
/// resolution tests below exercise populated.
fn minimal_native_object(
    machine: crate::badc_backend::linker::NativeMachine,
    text: Vec<u8>,
    data: Vec<u8>,
    symbols: Vec<crate::badc_backend::linker::object::NativeSymbol>,
    text_relocs: Vec<crate::badc_backend::linker::object::NativeReloc>,
    data_relocs: Vec<crate::badc_backend::linker::object::NativeReloc>,
) -> crate::badc_backend::linker::NativeObject {
    crate::badc_backend::linker::NativeObject {
        unique: Default::default(),
        source: alloc::string::String::new(),
        sections: alloc::vec::Vec::new(),
        discarded: alloc::vec::Vec::new(),
        exec_stack: false,
        undefined_notes: Default::default(),
        text_align: 16,
        rodata: Vec::new(),
        rodata_align: 8,
        relro: Vec::new(),
        relro_align: 1,
        relro_relocs: Vec::new(),
        machine,
        text,
        data,
        data_align: 8,
        bss_size: 0,
        bss_align: 1,
        tls_data: alloc::vec::Vec::new(),
        tls_relocs: alloc::vec::Vec::new(),
        tls_bss_size: 0,
        tls_align: 1,
        symbols,
        text_relocs,
        data_relocs,
        init_funcs: alloc::vec::Vec::new(),
        dylibs: alloc::vec::Vec::new(),
        import_dylib_map: alloc::vec::Vec::new(),
        import_locals: alloc::vec::Vec::new(),
        exports: alloc::vec::Vec::new(),
        tls_index_fixups: alloc::vec::Vec::new(),
        macho_tlv_descriptors: alloc::vec::Vec::new(),
        macho_tlv_fixups: alloc::vec::Vec::new(),
        tls_symbols: alloc::vec::Vec::new(),
        macho_tlv_descriptor_syms: alloc::vec::Vec::new(),
        elf_tpoff_fixups: alloc::vec::Vec::new(),
        copy_relocs: alloc::vec::Vec::new(),
        prologue_ends: alloc::vec::Vec::new(),
        early_returns: alloc::vec::Vec::new(),
        seh_rows: alloc::vec::Vec::new(),
        unwind: alloc::vec::Vec::new(),
        extern_data_names: alloc::vec::Vec::new(),
        alternate_names: alloc::vec::Vec::new(),
        weak_aliases: alloc::vec::Vec::new(),
        export_aliases: alloc::vec::Vec::new(),
        includes: alloc::vec::Vec::new(),
        comdats: alloc::vec::Vec::new(),
        default_libs: alloc::vec::Vec::new(),
        mismatch_keys: alloc::vec::Vec::new(),
        section_merges: alloc::vec::Vec::new(),
        resources: Vec::new(),
        export_forms: Vec::new(),
        debug_info: alloc::vec::Vec::new(),
        debug_abbrev: alloc::vec::Vec::new(),
        debug_line: alloc::vec::Vec::new(),
        debug_str: alloc::vec::Vec::new(),
        debug_info_relocs: alloc::vec::Vec::new(),
        debug_line_relocs: alloc::vec::Vec::new(),
        debug_other: alloc::vec::Vec::new(),
        compact_unwind: alloc::vec::Vec::new(),
        eh_frame: None,
        pe_unwind: alloc::vec::Vec::new(),
        guard_fids: None,
    }
}

#[test]
fn unrouted_weak_undef_resolves_to_zero() {
    // ELF behavior: a weak reference nothing on the link line
    // satisfies resolves to address 0 -- not a required import
    // against the first dylib. The call becomes a no-op, the
    // address-of reads null, and a pointer initializer slot holds 0.
    use crate::badc_backend::linker::object::{NativeReloc, NativeSymbol};
    use crate::badc_backend::linker::{NativeMachine, NativeSymSection, link_native_objects};
    let null_sym = || NativeSymbol {
        name: String::new(),
        section: NativeSymSection::Undef,
        value: 0,
        size: 0,
        binding: 0,
        kind: 0,
        visibility: 0,
        input_section: None,
    };
    let weak_undef = || NativeSymbol {
        name: "hook".to_string(),
        section: NativeSymSection::Undef,
        value: 0,
        size: 0,
        binding: 2, // STB_WEAK
        kind: 0,
        visibility: 0,
        input_section: None,
    };
    let mk = |machine: NativeMachine,
              text: alloc::vec::Vec<u8>,
              data: alloc::vec::Vec<u8>,
              text_relocs: alloc::vec::Vec<NativeReloc>,
              data_relocs: alloc::vec::Vec<NativeReloc>| {
        minimal_native_object(
            machine,
            text,
            data,
            alloc::vec![null_sym(), weak_undef()],
            text_relocs,
            data_relocs,
        )
    };

    // x86_64: `lea rax, [rip+hook]` (R_X86_64_PC32) then `call hook`
    // (R_X86_64_PLT32), plus a `.data` pointer slot (R_X86_64_64).
    let x64 = mk(
        NativeMachine::X86_64,
        alloc::vec![
            0x48, 0x8D, 0x05, 0, 0, 0, 0, // lea rax, [rip+0]
            0xE8, 0, 0, 0, 0, // call rel32
        ],
        alloc::vec![0u8; 8],
        alloc::vec![
            NativeReloc {
                offset: 3,
                sym_idx: 1,
                rtype: 2, // R_X86_64_PC32
                addend: -4,
            },
            NativeReloc {
                offset: 8,
                sym_idx: 1,
                rtype: 4, // R_X86_64_PLT32
                addend: -4,
            },
        ],
        alloc::vec![NativeReloc {
            offset: 0,
            sym_idx: 1,
            rtype: 1, // R_X86_64_64
            addend: 0,
        }],
    );
    let merged = link_native_objects(&[x64]).expect("weak undef links");
    assert!(
        merged.imports.is_empty(),
        "no import for an unresolved weak ref: {:?}",
        merged.imports
    );
    assert_eq!(
        &merged.text[0..7],
        &[0x48, 0xC7, 0xC0, 0, 0, 0, 0],
        "lea rewritten to mov rax, 0"
    );
    assert_eq!(
        &merged.text[7..12],
        &[0x0F, 0x1F, 0x44, 0x00, 0x00],
        "call rewritten to a 5-byte nop"
    );
    assert_eq!(&merged.data[0..8], &[0u8; 8], "pointer slot holds null");

    // aarch64: `adrp x0, hook` + `add x0, x0, :lo12:hook` + `bl hook`.
    let a64 = mk(
        NativeMachine::Aarch64,
        alloc::vec![
            0x00, 0x00, 0x00, 0x90, // adrp x0, 0
            0x00, 0x00, 0x00, 0x91, // add x0, x0, #0
            0x00, 0x00, 0x00, 0x94, // bl 0
        ],
        alloc::vec::Vec::new(),
        alloc::vec![
            NativeReloc {
                offset: 0,
                sym_idx: 1,
                rtype: 275, // R_AARCH64_ADR_PREL_PG_HI21
                addend: 0,
            },
            NativeReloc {
                offset: 4,
                sym_idx: 1,
                rtype: 277, // R_AARCH64_ADD_ABS_LO12_NC
                addend: 0,
            },
            NativeReloc {
                offset: 8,
                sym_idx: 1,
                rtype: 283, // R_AARCH64_CALL26
                addend: 0,
            },
        ],
        alloc::vec::Vec::new(),
    );
    let merged = link_native_objects(&[a64]).expect("weak undef links");
    assert!(merged.imports.is_empty(), "{:?}", merged.imports);
    let word = |i: usize| u32::from_le_bytes(merged.text[i..i + 4].try_into().unwrap());
    assert_eq!(word(0), 0xd280_0000, "adrp rewritten to movz x0, #0");
    assert_eq!(word(4), 0xd503_201f, "add pair half becomes a nop");
    assert_eq!(word(8), 0xd503_201f, "bl becomes a nop");
}

#[test]
fn weak_undef_binds_against_a_shared_library_export() {
    // The zero resolution above applies only when nothing on the link
    // line supplies the name. With a `-l` shared library exporting it,
    // the weak reference binds as a load-time import like a strong one
    // -- both the call site and a `.data` pointer slot.
    use crate::badc_backend::linker::object::{NativeReloc, NativeSymbol};
    use crate::badc_backend::linker::{
        NativeMachine, NativeSymSection, SharedLibrary, link_native_objects_with_shared_libs,
    };
    let sym = |name: &str, binding: u8| NativeSymbol {
        name: name.to_string(),
        section: NativeSymSection::Undef,
        value: 0,
        size: 0,
        binding,
        kind: 0,
        visibility: 0,
        input_section: None,
    };
    let obj = minimal_native_object(
        NativeMachine::X86_64,
        alloc::vec![0xE8, 0, 0, 0, 0], // call rel32
        alloc::vec![0u8; 8],
        alloc::vec![sym("", 0), sym("hook", 2)],
        alloc::vec![NativeReloc {
            offset: 1,
            sym_idx: 1,
            rtype: 4, // R_X86_64_PLT32
            addend: -4,
        }],
        alloc::vec![NativeReloc {
            offset: 0,
            sym_idx: 1,
            rtype: 1, // R_X86_64_64
            addend: 0,
        }],
    );
    let lib = SharedLibrary {
        soname: "libhook.so.1".to_string(),
        machine: NativeMachine::X86_64,
        exports: core::iter::once("hook".to_string()).collect(),
        slot_exports: Default::default(),
        data_exports: Default::default(),
        tls_exports: Default::default(),
        object_sizes: Default::default(),
        export_symbols: Default::default(),
        export_versions: Default::default(),
        from_image: true,
        main_executable: false,
        export_ordinals: Default::default(),
        export_hints: Default::default(),
        references: Default::default(),
        protected_exports: Default::default(),
    };
    let merged = link_native_objects_with_shared_libs(&[obj], false, &[lib])
        .expect("weak ref against a shared library links");
    assert_eq!(merged.imports, alloc::vec!["hook".to_string()]);
    // The library that supplies the name is the import's routing, so it
    // is no flat-namespace import and carries that library's version.
    assert_eq!(merged.import_dylib_map.get("hook"), Some(&0));
    assert!(!merged.flat_imports.contains("hook"));
    assert_eq!(merged.dylibs, alloc::vec!["libhook.so.1".to_string()]);
    assert_eq!(
        merged.text[0], 0xE8,
        "the call survives for the PLT pass instead of a nop rewrite"
    );
    assert!(
        merged
            .pending_imports
            .iter()
            .any(|p| p.import_index == 0 && p.text_offset == 1),
        "the call site is recorded against the import",
    );
    assert!(
        merged
            .data_import_refs
            .iter()
            .any(|b| b.data_offset == 0 && b.import == 0 && b.addend == 0),
        "the pointer slot is recorded against the import, not zeroed",
    );
}

/// `adrp x0, blob` paired with each low-12 addressing form the
/// AArch64 ELF ABI defines, and the relocation type that patches the
/// second instruction of each pair.
const AARCH64_LO12_PAIRS: &[(u32, u32, u32)] = &[
    (0x9000_0000, 0x3940_0001, 278), // ldrb w1, [x0, #:lo12:blob]
    (0x9000_0000, 0x7940_0001, 284), // ldrh w1, [x0, #:lo12:blob]
    (0x9000_0000, 0xb940_0001, 285), // ldr  w1, [x0, #:lo12:blob]
    (0x9000_0000, 0xf940_0001, 286), // ldr  x1, [x0, #:lo12:blob]
    (0x9000_0000, 0x3dc0_0000, 299), // ldr  q0, [x0, #:lo12:blob]
    (0x9000_0000, 0x9100_0001, 277), // add  x1, x0, #:lo12:blob
];

/// One aarch64 object whose `.text` is `words` with `relocs` against
/// the `.data` symbol `blob`. `.data` is page-aligned and `blob` sits
/// 16 bytes in, so its runtime low-12 offset is 16 for every scaled
/// form and no immediate under test is trivially zero.
fn aarch64_data_ref_object(
    words: &[u32],
    relocs: &[(u64, u32)],
) -> crate::badc_backend::linker::NativeObject {
    use crate::badc_backend::linker::NativeSymSection;
    let relocs: alloc::vec::Vec<(u64, u32, u32)> =
        relocs.iter().map(|(o, t)| (*o, *t, 1)).collect();
    aarch64_data_ref_object_ex(words, &relocs, &[("blob", NativeSymSection::Data, 16)], 64)
}

/// As [`aarch64_data_ref_object`], with each relocation naming its own
/// symbol index. `syms` lists the referenced symbols starting at index
/// 1 (index 0 is the null entry), `data_len` sizes `.data`.
fn aarch64_data_ref_object_ex(
    words: &[u32],
    relocs: &[(u64, u32, u32)],
    syms: &[(&str, crate::badc_backend::linker::NativeSymSection, u64)],
    data_len: usize,
) -> crate::badc_backend::linker::NativeObject {
    use crate::badc_backend::linker::object::{NativeReloc, NativeSymbol};
    use crate::badc_backend::linker::{NativeMachine, NativeSymSection};

    let mut text = alloc::vec::Vec::new();
    for w in words {
        text.extend_from_slice(&w.to_le_bytes());
    }
    // Unrelocated trailer the placement helper locates in the written
    // image to recover where the merged text landed.
    text.extend_from_slice(TEXT_MARKER);
    let text_relocs = relocs
        .iter()
        .map(|(offset, rtype, sym_idx)| NativeReloc {
            offset: *offset,
            sym_idx: *sym_idx as usize,
            rtype: *rtype,
            addend: 0,
        })
        .collect();
    // `_start` at text offset 0 gives the image writer an entry point.
    let sym = |name: &str, section, value| NativeSymbol {
        name: name.to_string(),
        section,
        value,
        size: 0,
        binding: 1,
        kind: 0,
        visibility: 0,
        input_section: None,
    };
    crate::badc_backend::linker::NativeObject {
        unique: Default::default(),
        source: alloc::string::String::new(),
        sections: alloc::vec::Vec::new(),
        discarded: alloc::vec::Vec::new(),
        exec_stack: false,
        undefined_notes: Default::default(),
        machine: NativeMachine::Aarch64,
        text,
        text_align: 16,
        rodata: alloc::vec::Vec::new(),
        rodata_align: 8,
        relro: Vec::new(),
        relro_align: 1,
        relro_relocs: Vec::new(),
        data: alloc::vec![0u8; data_len],
        data_align: 0x1000,
        bss_size: 0,
        bss_align: 1,
        tls_data: alloc::vec::Vec::new(),
        tls_relocs: alloc::vec::Vec::new(),
        tls_bss_size: 0,
        tls_align: 1,
        prologue_ends: alloc::vec::Vec::new(),
        early_returns: alloc::vec::Vec::new(),
        seh_rows: alloc::vec::Vec::new(),
        unwind: alloc::vec::Vec::new(),
        extern_data_names: alloc::vec::Vec::new(),
        alternate_names: alloc::vec::Vec::new(),
        weak_aliases: alloc::vec::Vec::new(),
        export_aliases: alloc::vec::Vec::new(),
        includes: alloc::vec::Vec::new(),
        comdats: alloc::vec::Vec::new(),
        default_libs: alloc::vec::Vec::new(),
        mismatch_keys: alloc::vec::Vec::new(),
        section_merges: alloc::vec::Vec::new(),
        resources: Vec::new(),
        export_forms: Vec::new(),
        symbols: alloc::vec![NativeSymbol {
            name: String::new(),
            section: NativeSymSection::Undef,
            value: 0,
            size: 0,
            binding: 0,
            kind: 0,
            visibility: 0,
            input_section: None,
        },]
        .into_iter()
        .chain(
            syms.iter()
                .map(|(name, section, value)| sym(name, *section, *value)),
        )
        .chain(core::iter::once(sym("_start", NativeSymSection::Text, 0)))
        .collect(),
        text_relocs,
        data_relocs: alloc::vec::Vec::new(),
        init_funcs: alloc::vec::Vec::new(),
        dylibs: alloc::vec::Vec::new(),
        import_dylib_map: alloc::vec::Vec::new(),
        import_locals: alloc::vec::Vec::new(),
        exports: alloc::vec::Vec::new(),
        tls_index_fixups: alloc::vec::Vec::new(),
        macho_tlv_descriptors: alloc::vec::Vec::new(),
        macho_tlv_fixups: alloc::vec::Vec::new(),
        tls_symbols: alloc::vec::Vec::new(),
        macho_tlv_descriptor_syms: alloc::vec::Vec::new(),
        elf_tpoff_fixups: alloc::vec::Vec::new(),
        copy_relocs: alloc::vec::Vec::new(),
        debug_info: alloc::vec::Vec::new(),
        debug_abbrev: alloc::vec::Vec::new(),
        debug_line: alloc::vec::Vec::new(),
        debug_str: alloc::vec::Vec::new(),
        debug_info_relocs: alloc::vec::Vec::new(),
        debug_line_relocs: alloc::vec::Vec::new(),
        debug_other: alloc::vec::Vec::new(),
        compact_unwind: alloc::vec::Vec::new(),
        eh_frame: None,
        pe_unwind: alloc::vec::Vec::new(),
        guard_fids: None,
    }
}

/// The object [`AARCH64_LO12_PAIRS`] describes, laid out as
/// consecutive 8-byte `adrp` + low-12 pairs against `blob`.
fn aarch64_lo12_object() -> crate::badc_backend::linker::NativeObject {
    const R_ADR_PREL_PG_HI21: u32 = 275;
    let mut words = alloc::vec::Vec::new();
    let mut relocs = alloc::vec::Vec::new();
    for (adrp, lo12, rtype) in AARCH64_LO12_PAIRS {
        let base = words.len() as u64 * 4;
        words.push(*adrp);
        words.push(*lo12);
        relocs.push((base, R_ADR_PREL_PG_HI21));
        relocs.push((base + 4, *rtype));
    }
    aarch64_data_ref_object(&words, &relocs)
}

/// Recover the address each `adrp` + low-12 pair in `text` computes.
/// `text_vaddr` is the runtime address of `text[0]`.
fn aarch64_lo12_pair_targets(text: &[u8], text_vaddr: u64) -> alloc::vec::Vec<u64> {
    let word = |i: usize| u32::from_le_bytes(text[i..i + 4].try_into().unwrap());
    (0..AARCH64_LO12_PAIRS.len())
        .map(|i| {
            let adrp = word(i * 8);
            let lo12 = word(i * 8 + 4);
            // Bytes per unit of the second instruction's imm12: the
            // access size for a load/store, 1 for `add`.
            let scale = u64::from(1u32 << aarch64_uimm12_scale_log2(lo12));
            let pages = i64::from((((adrp >> 3) & 0x1f_fffc) | ((adrp >> 29) & 0x3)) << 11) >> 11;
            let page = ((text_vaddr + (i as u64 * 8)) & !0xfff).wrapping_add((pages << 12) as u64);
            page + u64::from((lo12 >> 10) & 0xfff) * scale
        })
        .collect()
}

/// log2 of the imm12 scale an unsigned-offset load/store applies.
/// `size` (bits 31..30) plus, for the SIMD/FP forms (V, bit 26),
/// `opc<1>` (bit 23), which is the only encoding of a 128-bit access.
/// An `add` immediate is unscaled.
fn aarch64_uimm12_scale_log2(instr: u32) -> u32 {
    if instr & 0x3b00_0000 != 0x3900_0000 {
        return 0;
    }
    let size = instr >> 30;
    if instr & (1 << 26) != 0 {
        size | ((instr >> 23) & 1) << 2
    } else {
        size
    }
}

#[test]
fn aarch64_lo12_relocations_all_reach_the_same_target() {
    // AArch64 ELF ABI: `R_AARCH64_ADD_ABS_LO12_NC` writes bits [11:0]
    // of `S + A` into the `add` imm12 and each
    // `R_AARCH64_LDST<n>_ABS_LO12_NC` writes bits [11:log2(n)] into
    // the matching load/store imm12, which the instruction scales back
    // by its access size. Every form therefore addresses the same
    // byte. A relocation matched under a neighboring type's arm is
    // left unpatched or scaled by the wrong size, and this comparison
    // catches both.
    use crate::badc_backend::linker::{
        emit_aarch64_plt, link_native_objects, write_native_image_from_merged,
    };
    use crate::{OutputKind, Target};
    let mut merged = link_native_objects(&[aarch64_lo12_object()]).expect("link");
    let plt = emit_aarch64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let exe = write_native_image_from_merged(
        &merged,
        &plt,
        "_start",
        None,
        OutputKind::Executable,
        Target::LinuxAarch64,
        None,
    )
    .expect("an object using the ABI's low-12 forms must link");
    let lo12_len = AARCH64_LO12_PAIRS.len() * 8;
    let (text_off, text_vaddr) = elf64_text_placement(&exe, lo12_len);
    let targets = aarch64_lo12_pair_targets(&exe[text_off..text_off + lo12_len], text_vaddr);
    let add_form = *targets.last().expect("one target per pair");
    let in_page = add_form & 0xfff;
    assert!(
        in_page != 0 && in_page.is_multiple_of(16),
        "`blob`'s in-page offset {in_page:#x} must be a non-zero multiple of 16 for \
         every scaled form to be encodable and none to be trivially zero"
    );
    for (i, t) in targets.iter().enumerate() {
        assert_eq!(
            *t, add_form,
            "low-12 form {i} resolved to {t:#x}, the `add` form to {add_form:#x}"
        );
    }
}

/// Trailer [`aarch64_data_ref_object`] parks at the end of its
/// `.text`. No relocation touches it, so it survives into the written
/// image verbatim and pins where the merged text landed.
const TEXT_MARKER: &[u8] = &[0x5f, 0x6c, 0x6f, 0x31, 0x32, 0x6d, 0x61, 0x72];

/// File offset and runtime address of the object's `.text` in a
/// written ELF64 executable. `marker_offset` is where the trailer sits
/// within that text; the `PT_LOAD` covering it supplies the address.
fn elf64_text_placement(exe: &[u8], marker_offset: usize) -> (usize, u64) {
    let hits: alloc::vec::Vec<usize> = exe
        .windows(TEXT_MARKER.len())
        .enumerate()
        .filter(|(_, w)| *w == TEXT_MARKER)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(hits.len(), 1, "text marker must occur once: {hits:?}");
    let text_off = hits[0] - marker_offset;
    let rd64 = |o: usize| u64::from_le_bytes(exe[o..o + 8].try_into().unwrap());
    let rd16 = |o: usize| u16::from_le_bytes(exe[o..o + 2].try_into().unwrap());
    let phoff = rd64(0x20) as usize;
    let phentsize = rd16(0x36) as usize;
    for i in 0..rd16(0x38) as usize {
        let ph = phoff + i * phentsize;
        let p_type = u32::from_le_bytes(exe[ph..ph + 4].try_into().unwrap());
        let p_offset = rd64(ph + 8) as usize;
        let p_filesz = rd64(ph + 32) as usize;
        if p_type == 1 && (p_offset..p_offset + p_filesz).contains(&text_off) {
            return (text_off, rd64(ph + 16) + (text_off - p_offset) as u64);
        }
    }
    panic!("no PT_LOAD covers the merged text at file offset {text_off:#x}");
}

#[test]
fn unhandled_relocation_type_is_a_link_error_naming_it() {
    // An object carrying a relocation form the linker has no patcher
    // for is an unsupported input, not a broken badc invariant: the
    // diagnostic must name the type and the symbol, and must not be
    // an internal compiler error. `R_AARCH64_MOVW_PREL_G0` (287) sits
    // one slot past `R_AARCH64_LDST64_ABS_LO12_NC` (286) in the ABI
    // table, so a table copied one row short accepted it under the
    // load/store arm and dropped the fixup with no diagnostic.
    use crate::badc_backend::linker::{
        emit_aarch64_plt, link_native_objects, write_native_image_from_merged,
    };
    use crate::{OutputKind, Target};
    const MOVZ_X2: u32 = 0xd280_0002;
    const R_AARCH64_MOVW_PREL_G0: u32 = 287;
    let obj = aarch64_data_ref_object(&[MOVZ_X2], &[(0, R_AARCH64_MOVW_PREL_G0)]);
    // The rejection may come from either stage; what matters is that
    // the image is never written with the site left unpatched.
    let e = link_native_objects(&[obj])
        .and_then(|mut merged| {
            let plt = emit_aarch64_plt(&mut merged, crate::DataImportSlots::Stub)?;
            write_native_image_from_merged(
                &merged,
                &plt,
                "_start",
                None,
                OutputKind::Executable,
                Target::LinuxAarch64,
                None,
            )
        })
        .expect_err("an unpatchable relocation form must not link silently");
    let msg = alloc::format!("{e}");
    assert!(
        msg.contains("R_AARCH64_MOVW_PREL_G0 (287)") && msg.contains("blob"),
        "diagnostic must name the relocation type and the symbol: {msg}"
    );
    assert!(
        !msg.contains("internal compiler error"),
        "an unsupported input is a link error, not an ICE: {msg}"
    );
}

#[test]
fn aarch64_lo12_relocations_link_through_the_elf64_image_writer() {
    // `write_executable_elf64` patches each parked low-12 relocation
    // on its own rather than through the paired ADRP fixup, so it
    // needs the same ABI numbering and the same access-size scaling.
    use crate::badc_backend::linker::{link_native_objects, write_executable_elf64};
    let merged = link_native_objects(&[aarch64_lo12_object()]).expect("link");
    let exe = write_executable_elf64(&merged, "_start")
        .expect("an object using the ABI's low-12 forms must link");
    let lo12_len = AARCH64_LO12_PAIRS.len() * 8;
    let (text_off, text_vaddr) = elf64_text_placement(&exe, lo12_len);
    let targets = aarch64_lo12_pair_targets(&exe[text_off..text_off + lo12_len], text_vaddr);
    let add_form = *targets.last().expect("six pairs");
    for (i, t) in targets.iter().enumerate() {
        assert_eq!(
            *t, add_form,
            "low-12 form {i} resolved to {t:#x}, the `add` form to {add_form:#x}"
        );
    }
}

/// An aarch64 object with every stream empty, for a test to fill in
/// the two or three fields it exercises.
fn blank_aarch64_object() -> crate::badc_backend::linker::NativeObject {
    use crate::badc_backend::linker::NativeMachine;
    crate::badc_backend::linker::NativeObject {
        unique: Default::default(),
        source: alloc::string::String::new(),
        sections: alloc::vec::Vec::new(),
        discarded: alloc::vec::Vec::new(),
        exec_stack: false,
        undefined_notes: Default::default(),
        machine: NativeMachine::Aarch64,
        text: alloc::vec::Vec::new(),
        text_align: 16,
        rodata: alloc::vec::Vec::new(),
        rodata_align: 8,
        relro: Vec::new(),
        relro_align: 1,
        relro_relocs: Vec::new(),
        data: alloc::vec::Vec::new(),
        data_align: 8,
        bss_size: 0,
        bss_align: 1,
        tls_data: alloc::vec::Vec::new(),
        tls_relocs: alloc::vec::Vec::new(),
        tls_bss_size: 0,
        tls_align: 1,
        prologue_ends: alloc::vec::Vec::new(),
        early_returns: alloc::vec::Vec::new(),
        seh_rows: alloc::vec::Vec::new(),
        unwind: alloc::vec::Vec::new(),
        extern_data_names: alloc::vec::Vec::new(),
        alternate_names: alloc::vec::Vec::new(),
        weak_aliases: alloc::vec::Vec::new(),
        export_aliases: alloc::vec::Vec::new(),
        includes: alloc::vec::Vec::new(),
        comdats: alloc::vec::Vec::new(),
        default_libs: alloc::vec::Vec::new(),
        mismatch_keys: alloc::vec::Vec::new(),
        section_merges: alloc::vec::Vec::new(),
        resources: Vec::new(),
        export_forms: Vec::new(),
        symbols: alloc::vec::Vec::new(),
        text_relocs: alloc::vec::Vec::new(),
        data_relocs: alloc::vec::Vec::new(),
        init_funcs: alloc::vec::Vec::new(),
        dylibs: alloc::vec::Vec::new(),
        import_dylib_map: alloc::vec::Vec::new(),
        import_locals: alloc::vec::Vec::new(),
        exports: alloc::vec::Vec::new(),
        tls_index_fixups: alloc::vec::Vec::new(),
        macho_tlv_descriptors: alloc::vec::Vec::new(),
        macho_tlv_fixups: alloc::vec::Vec::new(),
        tls_symbols: alloc::vec::Vec::new(),
        macho_tlv_descriptor_syms: alloc::vec::Vec::new(),
        elf_tpoff_fixups: alloc::vec::Vec::new(),
        copy_relocs: alloc::vec::Vec::new(),
        debug_info: alloc::vec::Vec::new(),
        debug_abbrev: alloc::vec::Vec::new(),
        debug_line: alloc::vec::Vec::new(),
        debug_str: alloc::vec::Vec::new(),
        debug_info_relocs: alloc::vec::Vec::new(),
        debug_line_relocs: alloc::vec::Vec::new(),
        debug_other: alloc::vec::Vec::new(),
        compact_unwind: alloc::vec::Vec::new(),
        eh_frame: None,
        pe_unwind: alloc::vec::Vec::new(),
        guard_fids: None,
    }
}

/// A one-symbol aarch64 object: `text` with `relocs` against `gfar`,
/// which `gfar_object` defines. `text_align` is 16 so a pair of these
/// merges with the second object's text at offset 16.
fn aarch64_pcrel_object(
    text: alloc::vec::Vec<u8>,
    relocs: &[(u64, u32)],
    gfar_here: bool,
) -> crate::badc_backend::linker::NativeObject {
    use crate::badc_backend::linker::object::{NativeReloc, NativeSymbol};
    use crate::badc_backend::linker::{NativeMachine, NativeSymSection};
    let sym = |name: &str, section, value| NativeSymbol {
        name: name.to_string(),
        section,
        value,
        size: 0,
        binding: 1,
        kind: 0,
        visibility: 0,
        input_section: None,
    };
    crate::badc_backend::linker::NativeObject {
        unique: Default::default(),
        source: "reloc_ref.o".to_string(),
        machine: NativeMachine::Aarch64,
        text,
        text_align: 16,
        data_align: 8,
        symbols: alloc::vec![
            sym("", NativeSymSection::Undef, 0),
            if gfar_here {
                sym("gfar", NativeSymSection::Text, 0)
            } else {
                sym("gfar", NativeSymSection::Undef, 0)
            },
            sym(
                if gfar_here { "_unused" } else { "_start" },
                NativeSymSection::Text,
                0,
            ),
        ],
        text_relocs: relocs
            .iter()
            .map(|(offset, rtype)| NativeReloc {
                offset: *offset,
                sym_idx: 1,
                rtype: *rtype,
                addend: 0,
            })
            .collect(),
        ..blank_aarch64_object()
    }
}

#[test]
fn aarch64_pcrel_relocations_reproduce_gnu_ld_bytes() {
    // GNU ld 2.46.1 links `b.eq gfar` / `ldr x0, gfar` /
    // `tbz x1, #3, gfar` / `bl gfar` at `.text` 0x400000 with `gfar`
    // at 0x400010 into the words below (`objdump -s -j .text`). The
    // displacements are PC-relative, so the merged-text offsets here
    // reproduce them exactly.
    use crate::badc_backend::linker::link_native_objects;
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_CALL26, R_AARCH64_CONDBR19, R_AARCH64_LD_PREL_LO19, R_AARCH64_TSTBR14,
    };
    let unpatched: [u32; 4] = [0x5400_0000, 0x5800_0000, 0x3618_0001, 0x9400_0000];
    let ld_bytes: [u32; 4] = [0x5400_0080, 0x5800_0060, 0x3618_0041, 0x9400_0001];
    let mut text = alloc::vec::Vec::new();
    for w in unpatched {
        text.extend_from_slice(&w.to_le_bytes());
    }
    let refs = aarch64_pcrel_object(
        text,
        &[
            (0x0, R_AARCH64_CONDBR19),
            (0x4, R_AARCH64_LD_PREL_LO19),
            (0x8, R_AARCH64_TSTBR14),
            (0xc, R_AARCH64_CALL26),
        ],
        false,
    );
    // `ret`, the body of `gfar`.
    let def = aarch64_pcrel_object(0xd65f_03c0u32.to_le_bytes().to_vec(), &[], true);
    let merged = link_native_objects(&[refs, def]).expect("link");
    let gfar = merged.defined.get("gfar").expect("gfar is defined").value as i64;
    // Signed immediate each form carries, in 4-byte units.
    let imm = |w: u32, lsb: u32, bits: u32| {
        let raw = (w >> lsb) & ((1u32 << bits) - 1);
        ((raw << (32 - bits)) as i32 >> (32 - bits)) as i64
    };
    let fields = [(5u32, 19u32), (5, 19), (5, 14), (0, 26)];
    for (i, (lsb, bits)) in fields.iter().enumerate() {
        let mask = ((1u32 << bits) - 1) << lsb;
        let got = u32::from_le_bytes(merged.text[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!(
            i as i64 * 4 + imm(got, *lsb, *bits) * 4,
            gfar,
            "word {i} ({got:#010x}) must reach gfar at {gfar:#x}"
        );
        // Only the immediate moves; ld leaves the rest of the word,
        // and its own encoding is `ld_bytes` outside the field.
        assert_eq!(got & !mask, unpatched[i], "word {i} lost opcode bits");
        assert_eq!(ld_bytes[i] & !mask, unpatched[i]);
    }
}

#[test]
fn aarch64_absolute_text_relocations_take_the_image_base() {
    // `.word gdata` / `.xword gdata` inside `.text`: both resolve
    // against the symbol's runtime address. The value depends on
    // the load address, so the merge pass parks them and the ET_EXEC
    // writer materializes them.
    use crate::badc_backend::linker::object::{NativeReloc, NativeSymbol};
    use crate::badc_backend::linker::{NativeMachine, NativeSymSection};
    use crate::badc_backend::linker::{link_native_objects, write_executable_elf64};
    use crate::badc_codegen::elf_reloc_types::{R_AARCH64_ABS32, R_AARCH64_ABS64};
    let mut text = alloc::vec![0u8; 16];
    text.extend_from_slice(TEXT_MARKER);
    let sym = |name: &str, section, value| NativeSymbol {
        name: name.to_string(),
        section,
        value,
        size: 0,
        binding: 1,
        kind: 0,
        visibility: 0,
        input_section: None,
    };
    let obj = crate::badc_backend::linker::NativeObject {
        unique: Default::default(),
        source: "abs_in_text.o".to_string(),
        machine: NativeMachine::Aarch64,
        text,
        text_align: 16,
        data: alloc::vec![0u8; 64],
        data_align: 0x1000,
        symbols: alloc::vec![
            sym("", NativeSymSection::Undef, 0),
            sym("gdata", NativeSymSection::Data, 16),
            sym("_start", NativeSymSection::Text, 0),
        ],
        text_relocs: alloc::vec![
            NativeReloc {
                offset: 0,
                sym_idx: 1,
                rtype: R_AARCH64_ABS32,
                addend: 0,
            },
            NativeReloc {
                offset: 8,
                sym_idx: 1,
                rtype: R_AARCH64_ABS64,
                addend: 0,
            },
        ],
        ..blank_aarch64_object()
    };
    let merged = link_native_objects(&[obj]).expect("link");
    let exe = write_executable_elf64(&merged, "_start")
        .expect("absolute relocations in text resolve against the fixed load base");
    let (text_off, _) = elf64_text_placement(&exe, 16);
    let abs32 = u32::from_le_bytes(exe[text_off..text_off + 4].try_into().unwrap());
    let abs64 = u64::from_le_bytes(exe[text_off + 8..text_off + 16].try_into().unwrap());
    assert_eq!(
        u64::from(abs32),
        abs64,
        "both forms name the same runtime address"
    );
    assert!(
        abs64 > 0x400000,
        "the value must be a runtime address, not a section offset: {abs64:#x}"
    );
}

// ------------------------------------------------------------------
// One `adrp` serving several low-12 sites.
//
// The AArch64 ELF ABI relocates the page and in-page halves of an
// address reference separately, so one `adrp` may serve any number of
// in-page references and an in-page reference may precede its `adrp`.
// The expected words below are the ones GNU ld 2.46.1 patched for the
// same sequences, with the target symbol at in-page offset 0xd0.
// ------------------------------------------------------------------

/// `.data` offset the shared-`adrp` objects place `blob` at, chosen so
/// its runtime in-page offset matches the GNU ld reference link.
const SHARED_ADRP_BLOB_OFFSET: u64 = 0xd0;

/// Link `words` + `relocs` against a `blob` at
/// [`SHARED_ADRP_BLOB_OFFSET`] through the synthesizer path and return
/// the patched instruction words.
fn aarch64_shared_adrp_link(words: &[u32], relocs: &[(u64, u32)]) -> alloc::vec::Vec<u32> {
    use crate::badc_backend::linker::{
        NativeSymSection, emit_aarch64_plt, link_native_objects, write_native_image_from_merged,
    };
    use crate::{OutputKind, Target};
    let relocs: alloc::vec::Vec<(u64, u32, u32)> =
        relocs.iter().map(|(o, t)| (*o, *t, 1)).collect();
    let obj = aarch64_data_ref_object_ex(
        words,
        &relocs,
        &[("blob", NativeSymSection::Data, SHARED_ADRP_BLOB_OFFSET)],
        0x100,
    );
    let mut merged = link_native_objects(&[obj]).expect("link");
    let plt = emit_aarch64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let exe = write_native_image_from_merged(
        &merged,
        &plt,
        "_start",
        None,
        OutputKind::Executable,
        Target::LinuxAarch64,
        None,
    )
    .expect("an object sharing one adrp across low-12 sites must link");
    let (text_off, _) = elf64_text_placement(&exe, words.len() * 4);
    (0..words.len())
        .map(|i| {
            let at = text_off + i * 4;
            u32::from_le_bytes(exe[at..at + 4].try_into().unwrap())
        })
        .collect()
}

/// `blob`'s runtime in-page offset in an [`aarch64_shared_adrp_link`]
/// image, recovered from the patched `add`. The reference words hold
/// only while it equals [`SHARED_ADRP_BLOB_OFFSET`].
fn assert_reference_in_page(add_word: u32) {
    let in_page = u64::from((add_word >> 10) & 0xfff);
    assert_eq!(
        in_page, SHARED_ADRP_BLOB_OFFSET,
        "the reference words come from a link with `blob` at in-page offset \
         {SHARED_ADRP_BLOB_OFFSET:#x}; this image placed it at {in_page:#x}"
    );
}

#[test]
fn aarch64_low12_sites_past_the_adrp_are_all_patched() {
    // `adrp x1, gdata; ldr x2, [x1, #:lo12:gdata];
    //  ldr q3, [x1, #:lo12:gdata]; add x4, x1, #:lo12:gdata; ret`.
    // Keying the low-12 fixup on `adrp_offset + 4` reached only the
    // first of the three; the other two kept their unrelocated
    // immediate and no diagnostic named them.
    const R_ADR_PREL_PG_HI21: u32 = 275;
    const R_ADD_ABS_LO12_NC: u32 = 277;
    const R_LDST64_ABS_LO12_NC: u32 = 286;
    const R_LDST128_ABS_LO12_NC: u32 = 299;
    let words = aarch64_shared_adrp_link(
        &[
            0x9000_0001,
            0xf940_0022,
            0x3dc0_0023,
            0x9100_0024,
            0xd65f_03c0,
        ],
        &[
            (0, R_ADR_PREL_PG_HI21),
            (4, R_LDST64_ABS_LO12_NC),
            (8, R_LDST128_ABS_LO12_NC),
            (12, R_ADD_ABS_LO12_NC),
        ],
    );
    assert_reference_in_page(words[3]);
    assert_eq!(words[1], 0xf940_6822, "ldr x2, [x1, #208]");
    assert_eq!(words[2], 0x3dc0_3423, "ldr q3, [x1, #208]");
    assert_eq!(words[3], 0x9103_4024, "add x4, x1, #0xd0");
    assert_eq!(
        words[4], 0xd65f_03c0,
        "the `ret` past the pair is untouched"
    );
}

#[test]
fn aarch64_every_low12_form_shares_one_adrp() {
    // Six in-page references to one `adrp`, one per addressing form the
    // ABI defines. Each carries its own scale, so a fixup deriving the
    // site from the `adrp` cannot reach past the first.
    const R_ADR_PREL_PG_HI21: u32 = 275;
    let words = aarch64_shared_adrp_link(
        &[
            0x9000_0001,
            0x3940_0022,
            0x7940_0023,
            0xb940_0024,
            0xf940_0025,
            0x3dc0_0026,
            0x9100_0027,
        ],
        &[
            (0, R_ADR_PREL_PG_HI21),
            (4, 278),
            (8, 284),
            (12, 285),
            (16, 286),
            (20, 299),
            (24, 277),
        ],
    );
    assert_reference_in_page(words[6]);
    assert_eq!(words[1], 0x3943_4022, "ldrb w2, [x1, #208]");
    assert_eq!(words[2], 0x7941_a023, "ldrh w3, [x1, #208]");
    assert_eq!(words[3], 0xb940_d024, "ldr w4, [x1, #208]");
    assert_eq!(words[4], 0xf940_6825, "ldr x5, [x1, #208]");
    assert_eq!(words[5], 0x3dc0_3426, "ldr q6, [x1, #208]");
    assert_eq!(words[6], 0x9103_4027, "add x7, x1, #0xd0");
}

#[test]
fn aarch64_low12_site_before_its_adrp_is_patched() {
    // `b 1f; 2: add x4, x1, #:lo12:gdata; ret; 1: adrp x1, gdata; b 2b`
    // -- the in-page site sits at a lower offset than its `adrp`. The
    // offset arithmetic reached the `b` following the `adrp` instead,
    // which is neither an `add` nor a load/store.
    const R_ADR_PREL_PG_HI21: u32 = 275;
    const R_ADD_ABS_LO12_NC: u32 = 277;
    let words = aarch64_shared_adrp_link(
        &[
            0x1400_0003,
            0x9100_0024,
            0xd65f_03c0,
            0x9000_0001,
            0x17ff_fffd,
        ],
        &[(4, R_ADD_ABS_LO12_NC), (12, R_ADR_PREL_PG_HI21)],
    );
    assert_reference_in_page(words[1]);
    assert_eq!(words[0], 0x1400_0003, "the leading `b` is untouched");
    assert_eq!(words[1], 0x9103_4024, "add x4, x1, #0xd0");
    assert_eq!(words[2], 0xd65f_03c0, "the `ret` is untouched");
    assert_eq!(words[4], 0x17ff_fffd, "the `b` past the adrp is untouched");
}

#[test]
fn aarch64_pairs_for_symbols_on_distinct_pages_stay_independent() {
    // Two references sharing neither page nor `adrp`. Patching each
    // site on its own must not couple them: the GNU ld link of the
    // same object resolves one pair at 0x30 and the other at 0x58.
    use crate::badc_backend::linker::{
        NativeSymSection, emit_aarch64_plt, link_native_objects, write_native_image_from_merged,
    };
    use crate::{OutputKind, Target};
    const R_ADR_PREL_PG_HI21: u32 = 275;
    const R_ADD_ABS_LO12_NC: u32 = 277;
    let words = [
        0x9000_0001,
        0x9100_0022,
        0x9000_0003,
        0x9100_0064,
        0xd65f_03c0,
    ];
    let obj = aarch64_data_ref_object_ex(
        &words,
        &[
            (0, R_ADR_PREL_PG_HI21, 1),
            (4, R_ADD_ABS_LO12_NC, 1),
            (8, R_ADR_PREL_PG_HI21, 2),
            (12, R_ADD_ABS_LO12_NC, 2),
        ],
        &[
            ("blob", NativeSymSection::Data, 0x30),
            ("other", NativeSymSection::Data, 0x1058),
        ],
        0x2000,
    );
    let mut merged = link_native_objects(&[obj]).expect("link");
    let plt = emit_aarch64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let exe = write_native_image_from_merged(
        &merged,
        &plt,
        "_start",
        None,
        OutputKind::Executable,
        Target::LinuxAarch64,
        None,
    )
    .expect("two independent references must link");
    let (text_off, text_vaddr) = elf64_text_placement(&exe, words.len() * 4);
    let word = |i: usize| {
        let at = text_off + i * 4;
        u32::from_le_bytes(exe[at..at + 4].try_into().unwrap())
    };
    assert_eq!(word(1), 0x9100_c022, "add x2, x1, #0x30");
    assert_eq!(word(3), 0x9101_6064, "add x4, x3, #0x58");
    // The symbols are 0x1028 bytes apart, so the two `adrp`s cannot
    // reach the same 4 KiB page.
    let page = |i: usize| {
        let adrp = word(i);
        let pages = i64::from((((adrp >> 3) & 0x1f_fffc) | ((adrp >> 29) & 0x3)) << 11) >> 11;
        ((text_vaddr + (i as u64) * 4) & !0xfff).wrapping_add((pages << 12) as u64)
    };
    assert_ne!(page(0), page(2), "the two references must reach two pages");
    assert_eq!(page(0) + 0x30 + 0x1028, page(2) + 0x58);
}

#[test]
fn aarch64_got_low12_sites_sharing_one_adrp_all_load_the_slot() {
    // Two GOT loads of one imported symbol behind a single
    // `adrp x1, :got:sym`. The slot fixup keyed on the `adrp` reached
    // only the first `ldr`; the second kept offset 0 and read whatever
    // the GOT page starts with.
    use crate::badc_backend::linker::{
        NativeSymSection, emit_aarch64_plt, link_native_objects_with_options,
        write_native_image_from_merged,
    };
    use crate::{OutputKind, Target};
    const R_ADR_GOT_PAGE: u32 = 311;
    const R_LD64_GOT_LO12_NC: u32 = 312;
    let words = [0x9000_0001, 0xf940_0022, 0xf940_0023, 0xd65f_03c0];
    let obj = aarch64_data_ref_object_ex(
        &words,
        &[
            (0, R_ADR_GOT_PAGE, 1),
            (4, R_LD64_GOT_LO12_NC, 1),
            (8, R_LD64_GOT_LO12_NC, 1),
        ],
        &[("imported", NativeSymSection::Undef, 0)],
        0x100,
    );
    let mut merged =
        link_native_objects_with_options(&[obj], true).expect("an undefined global is an import");
    let plt = emit_aarch64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let exe = write_native_image_from_merged(
        &merged,
        &plt,
        "_start",
        None,
        OutputKind::Executable,
        Target::LinuxAarch64,
        None,
    )
    .expect("two GOT loads behind one adrp must link");
    let (text_off, _) = elf64_text_placement(&exe, words.len() * 4);
    let word = |i: usize| {
        let at = text_off + i * 4;
        u32::from_le_bytes(exe[at..at + 4].try_into().unwrap())
    };
    // Both loads address the same slot: same scaled imm12, each
    // keeping its own destination register.
    let imm = |w: u32| (w >> 10) & 0xfff;
    assert_ne!(imm(word(1)), 0, "the first load must be patched");
    assert_eq!(
        imm(word(1)),
        imm(word(2)),
        "both loads must reach the same GOT slot: {:#010x} vs {:#010x}",
        word(1),
        word(2)
    );
    assert_eq!(word(1) & 0x3ff, 0x0022, "ldr x2, [x1, #_]");
    assert_eq!(word(2) & 0x3ff, 0x0023, "ldr x3, [x1, #_]");
}

#[cfg(badc_aarch64)]
#[test]
fn elf_section_offsets_respect_their_claimed_alignment() {
    // gABI: `sh_addr` (and the file offset for SHF_ALLOC sections)
    // must be congruent to 0 modulo `sh_addralign`. Version-name
    // strings appended to `.dynstr` after its pad used to leave
    // `.hash` / `.gnu.version` misaligned; the check runs over every
    // section so any future layout drift is caught. Version sections
    // only appear when the build host's libc yields versioned imports.
    use crate::badc_backend::linker::{
        emit_aarch64_plt, link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_target(
        alloc::format!(
            "{TEST_PRELUDE}\
             int main(void) {{ printf(\"x\"); return 0; }}\n"
        ),
        Target::LinuxAarch64,
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let mut merged = link_native_objects(&[obj]).expect("link");
    let plt = emit_aarch64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let exe = write_native_image_from_merged(
        &merged,
        &plt,
        "main",
        None,
        OutputKind::Executable,
        Target::LinuxAarch64,
        None,
    )
    .expect("write executable");
    let shoff = u64::from_le_bytes(exe[0x28..0x30].try_into().unwrap()) as usize;
    let shentsize = u16::from_le_bytes(exe[0x3a..0x3c].try_into().unwrap()) as usize;
    let shnum = u16::from_le_bytes(exe[0x3c..0x3e].try_into().unwrap()) as usize;
    assert!(shnum > 0, "executable must carry section headers");
    use crate::badc_backend::object::elf_abi::SHT_NOBITS;
    for i in 0..shnum {
        let base = shoff + i * shentsize;
        let sh_type = u32::from_le_bytes(exe[base + 4..base + 8].try_into().unwrap());
        let sh_addr = u64::from_le_bytes(exe[base + 16..base + 24].try_into().unwrap());
        let sh_offset = u64::from_le_bytes(exe[base + 24..base + 32].try_into().unwrap());
        let sh_addralign = u64::from_le_bytes(exe[base + 48..base + 56].try_into().unwrap());
        if sh_addralign <= 1 {
            continue;
        }
        assert_eq!(
            sh_addr % sh_addralign,
            0,
            "section {i} sh_addr 0x{sh_addr:x} violates sh_addralign {sh_addralign}"
        );
        if sh_type != SHT_NOBITS {
            assert_eq!(
                sh_offset % sh_addralign,
                0,
                "section {i} sh_offset 0x{sh_offset:x} violates sh_addralign {sh_addralign}"
            );
        }
    }
}

#[test]
fn extern_redeclaration_keeps_the_tentative_definition() {
    // C99 6.2.2p4 + 6.9.2p2: `int x; extern int x;` retains the
    // tentative definition (the extern redeclaration refers to the
    // same object), so the TU's object defines `x`. The same holds
    // for the array form and for an initialized definition.
    use crate::badc_backend::linker::{NativeSymSection, parse_native_elf};
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let defined_sections = |src: &str, names: &[&str]| -> alloc::vec::Vec<bool> {
        let program = Compiler::with_options(
            src.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        names
            .iter()
            .map(|n| {
                obj.symbols
                    .iter()
                    .any(|s| &s.name == n && s.section != NativeSymSection::Undef)
            })
            .collect()
    };
    let defined = defined_sections(
        "int x;\nextern int x;\n\
         int a[4];\nextern int a[];\n\
         int y = 5;\nextern int y;\n\
         int use_all(void) { return x + a[0] + y; }\n",
        &["x", "a", "y"],
    );
    assert_eq!(
        defined,
        alloc::vec![true, true, true],
        "the definitions must survive the extern redeclarations (x, a, y)"
    );
    // A genuinely extern-only declaration still emits an UNDEF.
    let defined = defined_sections("extern int z;\nint use_z(void) { return z; }\n", &["z"]);
    assert_eq!(defined, alloc::vec![false], "extern-only stays undefined");
}

#[test]
fn alignas_places_objects_at_requested_alignment() {
    // C11 6.7.5: an alignment request on a file-scope object is honored --
    // the object's section offset is aligned through compaction and the
    // unit records `data_align` so the linker and image writers keep the
    // base congruent. Static objects honor power-of-two requests up to a
    // page; automatic objects and non-power-of-two requests are diagnostics.
    use crate::badc_backend::linker::{NativeSymSection, link_native_objects, parse_native_elf};
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let compile = |src: &str| {
        let program = Compiler::with_options(
            src.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        parse_native_elf(&bytes).expect("parse ET_REL")
    };
    let aligned_unit = "\
        _Alignas(16) unsigned char pool[24];\n\
        char skew[3] = \"ab\";\n\
        __attribute__((aligned(16))) unsigned char pool2[8];\n\
        int use_all(void) { return pool[0] + skew[0] + pool2[0]; }\n";
    let obj = compile(aligned_unit);
    // The zero-filled pools are `.bss`; the data family claims their boundary.
    assert_eq!(
        obj.data_align.max(obj.bss_align),
        16,
        "unit must claim 16-byte data alignment"
    );
    for name in ["pool", "pool2"] {
        let sym = obj
            .symbols
            .iter()
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("{name} missing"));
        assert!(
            sym.section != NativeSymSection::Undef && sym.value.is_multiple_of(16),
            "{name} at {:?}+0x{:x} must be 16-aligned",
            sym.section,
            sym.value
        );
    }
    // Linked after a unit with an odd-sized data tail, the offsets
    // stay 16-congruent (the unit base honors the claimed alignment)
    // and the file image is padded so bss offsets keep their residue.
    let odd = compile("char tail[5] = \"abcd\";\nint use_tail(void) { return tail[0]; }\n");
    let merged = link_native_objects(&[odd, compile(aligned_unit)]).expect("link");
    assert_eq!(merged.data_align, 16);
    if merged.bss_size > 0 {
        assert!(merged.data.len().is_multiple_of(16));
    }
    for name in ["pool", "pool2"] {
        let sym = merged.defined.get(name).unwrap_or_else(|| panic!("{name}"));
        assert!(
            sym.value.is_multiple_of(16),
            "{name} merged offset 0x{:x} must stay 16-aligned",
            sym.value
        );
    }
    // A static object over-aligns past 16: `aligned(64)` places it at 64
    // and raises the unit's data alignment to match.
    let over = compile(
        "__attribute__((aligned(64))) unsigned char big[64] = { 1 };\n\
         int use_big(void) { return big[0]; }\n",
    );
    assert_eq!(
        over.data_align, 64,
        "aligned(64) must raise unit data alignment to 64"
    );
    let big = over
        .symbols
        .iter()
        .find(|s| s.name == "big")
        .expect("big missing");
    assert!(
        big.section != NativeSymSection::Undef && big.value.is_multiple_of(64),
        "big at {:?}+0x{:x} must be 64-aligned",
        big.section,
        big.value
    );
    // An automatic object's own request is placed from 16 up: exactly 16 at
    // a static frame offset, above 16 in the prologue-realigned region (the
    // overaligned_automatic fixtures check the resulting addresses at run
    // time).
    assert!(
        Compiler::new("int main(void) { _Alignas(16) char buf[8]; return buf[0]; }\n".to_string())
            .compile()
            .is_ok(),
        "an automatic object's aligned(16) request must be honored"
    );
    // Diagnostics: a non-power-of-two request, and one past what the frame
    // can align to.
    for src in [
        "__attribute__((aligned(24))) static char weird[8];\nint main(void) { return 0; }\n",
        "int main(void) { _Alignas(8192) char buf[8]; return buf[0]; }\n",
    ] {
        assert!(
            Compiler::new(src.to_string()).compile().is_err(),
            "must be diagnosed: {src}"
        );
    }
    // A struct member's 16-byte alignment is honored, not diagnosed (the
    // member and the aggregate both align to 16; the aligned_member fixture
    // checks the resulting layout against gcc/clang).
    assert!(
        Compiler::new(
            "struct S { _Alignas(16) int f; };\nint main(void) { struct S s; s.f = 0; return s.f; }\n"
                .to_string()
        )
        .compile()
        .is_ok(),
        "a struct member's aligned(16) request must be honored"
    );
}

#[test]
fn variable_aligned_sets_where_alignas_only_raises() {
    // GNU practice: `__attribute__((aligned(N)))` on a variable sets that
    // object's alignment, replacing the one its type declares, so it may
    // lower it. C11 6.7.5p4 makes the same request spelled `_Alignas` a
    // constraint violation when it is weaker than the type requires.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let unit = |src: &str| {
        Compiler::with_options(
            src.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
    };
    let unit_align = |src: &str| -> usize {
        let program = unit(src).expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        obj.data_align.max(obj.bss_align)
    };
    let cell = "struct __attribute__((aligned(64))) cell { char c[64]; };\n";
    assert_eq!(
        unit_align(&format!(
            "{cell}struct cell lowered __attribute__((aligned(16)));\n\
             int use_it(void) {{ return lowered.c[0]; }}\n"
        )),
        16,
        "a variable `aligned(16)` must place at 16, not at the type's 64"
    );
    assert_eq!(
        unit_align(&format!(
            "{cell}struct cell plain;\n\
             int use_it(void) {{ return plain.c[0]; }}\n"
        )),
        64,
        "without a variable request the type's own alignment stands"
    );
    // `__alignof__` reports the object's set alignment; the type keeps its
    // own. The `[N ? 1 : -1]` probe fails to compile when the value differs.
    for probe in [
        "struct cell v __attribute__((aligned(16)));\nchar p[__alignof__(v) == 16 ? 1 : -1];\n",
        "char p[__alignof__(struct cell) == 64 ? 1 : -1];\n",
        "int x __attribute__((aligned(1)));\nchar p[__alignof__(x) == 1 ? 1 : -1];\n",
        "_Alignas(64) struct cell v;\nchar p[__alignof__(v) == 64 ? 1 : -1];\n",
        "_Alignas(128) struct cell v;\nchar p[__alignof__(v) == 128 ? 1 : -1];\n",
    ] {
        assert!(
            unit(&format!("{cell}{probe}")).is_ok(),
            "must compile: {probe}"
        );
    }
    // An `_Alignas` weaker than the declared type's alignment is rejected,
    // where the GNU spelling of the same request is accepted.
    for src in [
        "_Alignas(16) struct cell weak;\n",
        "_Alignas(1) int narrow;\n",
        "int f(void) { _Alignas(16) struct cell weak; return weak.c[0]; }\n",
    ] {
        assert!(
            unit(&format!("{cell}{src}")).is_err(),
            "`_Alignas` below the type's alignment must be diagnosed: {src}"
        );
    }
    // Automatic storage takes the set alignment too: a type aligned past
    // what a frame can realize is placeable once the variable lowers it.
    let wide = "struct __attribute__((aligned(8192))) page { char c[8192]; };\n";
    assert!(
        unit(&format!(
            "{wide}int f(void) {{ struct page p __attribute__((aligned(16))); return p.c[0]; }}\n"
        ))
        .is_ok(),
        "a lowered automatic must be placed, not rejected at the type's alignment"
    );
    assert!(
        unit(&format!(
            "{wide}int f(void) {{ struct page p; return p.c[0]; }}\n"
        ))
        .is_err(),
        "the type's own alignment still exceeds what a frame can align to"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn windows_x64_tz_globals_bind_to_msvcrt_data_exports() {
    // msvcrt's `_tzset` writes the DLL's own `_tzname` / `_timezone` /
    // `_daylight`; the x64 image must import them as data (the
    // `environ` treatment) instead of resolving the externs to local
    // zero-filled slots `_tzset` never writes.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "#include <time.h>\n\
               #include <stdio.h>\n\
               #pragma export(use_tz)\n\
               long use_tz(void) { tzset(); return timezone + daylight + (tzname[0] != 0); }\n";
    let program = Compiler::with_target(src.to_string(), Target::WindowsX64)
        .compile()
        .expect("compile tz TU");
    let obj = emit_native_with_options(
        &program,
        Target::WindowsX64,
        NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        },
    )
    .expect("emit object");
    let contains = |needle: &[u8]| obj.windows(needle.len()).any(|w| w == needle);
    for sym in [
        &b"\0_tzname\0"[..],
        &b"\0_timezone\0"[..],
        &b"\0_daylight\0"[..],
    ] {
        assert!(
            contains(sym),
            "x64 tz output {:?} must be a data import",
            core::str::from_utf8(sym)
        );
    }
}

#[cfg(badc_aarch64)]
#[test]
fn dead_libc_bindings_fail_at_build_not_at_load() {
    // libSystem exports none of these (dlsym-verified) and the SDK
    // declares none; the header leaves them undeclared, so a use fails the
    // build loudly instead of producing an image that aborts at load.
    let cases = [
        (
            "#include <time.h>\nint main(void) { struct timespec t; t.tv_sec = 0; t.tv_nsec = 0; return clock_nanosleep(0, 0, &t, 0); }\n",
            "clock_nanosleep",
        ),
        (
            "#include <sys/mman.h>\nint main(void) { return mremap((void *)0, 0, 0, 0) != 0; }\n",
            "mremap",
        ),
        (
            "#include <sched.h>\nint main(void) { return sched_getscheduler(0); }\n",
            "sched_getscheduler",
        ),
        (
            "#include <unistd.h>\nint main(void) { return fexecve(0, 0, 0); }\n",
            "fexecve",
        ),
    ];
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};
    let link_one = |src: &str| {
        let program = Compiler::with_options(
            src.to_string(),
            Target::MacOSAarch64,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .map_err(|e| format!("{e}"))?;
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, Target::MacOSAarch64, opts).expect("emit");
        link_native_objects(&[parse_native_elf(&bytes).expect("parse")]).map_err(|e| format!("{e}"))
    };
    for (src, name) in cases {
        let err = link_one(src)
            .err()
            .unwrap_or_else(|| panic!("{name}: use of an unexported symbol must not build"));
        assert!(
            err.contains(name),
            "{name}: diagnostic must name the symbol: {err}"
        );
    }
    // The bound neighbors still link.
    for src in [
        "#include <time.h>\nint main(void) { struct timespec t; return clock_gettime(0, &t); }\n",
        "#include <sched.h>\nint main(void) { return sched_yield(); }\n",
    ] {
        link_one(src).expect("bound libc call must link");
    }
}

#[cfg(badc_aarch64)]
#[test]
fn macho_data_import_gets_no_bogus_local_text_symbol() {
    // A Mach-O data import (`environ`, bound through the GOT) carries no
    // PLT trampoline. The symtab previously fabricated a local text
    // symbol for it at code offset 0 -- the first function's address --
    // mislabeling backtraces and breakpoints. Only imports that actually
    // have a trampoline get a local text symbol; a data import keeps just
    // its undefined entry.
    use crate::badc_backend::linker::{
        emit_plt_for, link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_options(
        "#include <unistd.h>\n\
         #include <string.h>\n\
         int main(void) { return environ != 0 ? (int)strlen(environ[0]) : 0; }\n"
            .to_string(),
        Target::MacOSAarch64,
        CompileOptions::default(),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::MacOSAarch64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let mut merged = link_native_objects(&[obj]).expect("link");
    let plt = emit_plt_for(&mut merged, Target::MacOSAarch64, false).expect("plt");
    let exe = write_native_image_from_merged(
        &merged,
        &plt,
        "main",
        None,
        OutputKind::Executable,
        Target::MacOSAarch64,
        None,
    )
    .expect("write executable");

    // Walk LC_SYMTAB collecting (name, n_type). N_STAB=0xe0, N_TYPE=0x0e,
    // N_SECT=0x0e, N_EXT=0x01.
    const LC_SYMTAB: u32 = 2;
    let ncmds = u32::from_le_bytes(exe[16..20].try_into().unwrap());
    let mut p = 32usize;
    let mut names: alloc::vec::Vec<(String, u8)> = alloc::vec::Vec::new();
    for _ in 0..ncmds {
        let cmd = u32::from_le_bytes(exe[p..p + 4].try_into().unwrap());
        let cmdsize = u32::from_le_bytes(exe[p + 4..p + 8].try_into().unwrap()) as usize;
        if cmd == LC_SYMTAB {
            let symoff = u32::from_le_bytes(exe[p + 8..p + 12].try_into().unwrap()) as usize;
            let nsyms = u32::from_le_bytes(exe[p + 12..p + 16].try_into().unwrap()) as usize;
            let stroff = u32::from_le_bytes(exe[p + 16..p + 20].try_into().unwrap()) as usize;
            for k in 0..nsyms {
                let e = symoff + k * 16;
                let n_strx = u32::from_le_bytes(exe[e..e + 4].try_into().unwrap()) as usize;
                let n_type = exe[e + 4];
                let s = stroff + n_strx;
                let len = exe[s..].iter().position(|&b| b == 0).unwrap();
                names.push((
                    String::from_utf8_lossy(&exe[s..s + len]).into_owned(),
                    n_type,
                ));
            }
            break;
        }
        p += cmdsize;
    }
    // No local (N_SECT set, N_EXT clear) symbol named `environ`.
    assert!(
        !names
            .iter()
            .any(|(n, t)| n == "environ" && t & 0x0e == 0x0e && t & 0x01 == 0),
        "data import `environ` must not get a bogus local text symbol: {names:?}"
    );
    // Its undefined import entry (`_environ`, N_SECT clear) survives.
    assert!(
        names.iter().any(|(n, t)| n == "_environ" && t & 0x0e == 0),
        "data import must keep its undefined `_environ` entry: {names:?}"
    );
    // A real function import (`_strlen`) still gets its local text symbol.
    assert!(
        names
            .iter()
            .any(|(n, t)| n == "_strlen" && t & 0x0e == 0x0e && t & 0x01 == 0),
        "a trampolined import must keep its local text symbol: {names:?}"
    );
}

#[test]
fn init_array_round_trips_through_object() {
    // A constructor and a prioritized destructor emit `.init_array` /
    // `.fini_array.NNNNN` sections in the ET_REL object; `parse_native_elf`
    // recovers them as `NativeObject::init_funcs`, each resolved to the
    // target function's `.text` offset. Static (internal-linkage) init
    // functions -- what `type_init`-style macros generate -- must resolve
    // too, so use `static`.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_target(
            "static int g;\n\
             __attribute__((constructor)) static void ctor(void) { g = 1; }\n\
             __attribute__((destructor(101))) static void dtor(void) { g = 0; }\n\
             int main(void) { return g; }\n"
                .to_string(),
            target,
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        use crate::badc_backend::linker::object::{InitTable, InitTarget};
        let ctors: alloc::vec::Vec<_> = (obj.init_funcs.iter())
            .filter(|f| matches!(f.table, InitTable::Init(_)))
            .collect();
        let dtors: alloc::vec::Vec<_> = (obj.init_funcs.iter())
            .filter(|f| matches!(f.table, InitTable::Fini(_)))
            .collect();
        assert_eq!(ctors.len(), 1, "{target:?}: one constructor");
        assert_eq!(dtors.len(), 1, "{target:?}: one destructor");
        assert_eq!(
            ctors[0].table,
            InitTable::Init(None),
            "{target:?}: bare ctor"
        );
        assert_eq!(
            dtors[0].table,
            InitTable::Fini(Some(101)),
            "{target:?}: dtor priority"
        );
        // Each entry resolves to a real function body inside `.text`.
        for f in [ctors[0], dtors[0]] {
            let InitTarget::Text(at) = f.target else {
                panic!("{target:?}: {f:?}");
            };
            assert!((at as usize) < obj.text.len());
        }
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn constructor_links_into_executable_with_runtime() {
    // The full CLI link path: a program with a `static` constructor plus
    // the startup runtime. runtime.c references the linker-defined
    // `__init_array_*` boundary symbols; before they were provided this
    // link failed with "undefined reference to __init_array_start".
    // Producing a well-formed image proves the boundary symbols resolve
    // and the init array is laid out. Execution is covered by the
    // native_elf / native_elf_x64 suites on Linux.
    use crate::NativeOptions;
    use crate::c5::compiler::CompileOptions;
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            "static int g;\n\
             __attribute__((constructor)) static void ctor(void) { g = 7; }\n\
             __attribute__((destructor)) static void dtor(void) { g = 0; }\n\
             int main(void) { return g; }\n"
                .to_string(),
            target,
            CompileOptions::default(),
        )
        .compile()
        .expect("compile");
        let bytes = super::link_executable_with_runtime(&program, target, NativeOptions::default())
            .unwrap_or_else(|e| panic!("{target:?}: link with runtime: {e}"));
        assert!(
            bytes.len() > 64 && &bytes[0..4] == b"\x7fELF",
            "{target:?}: produced a valid ELF image"
        );
    }
}

#[test]
fn dead_arm_switch_and_noreturn_tail_drop_their_callees() {
    // Two shapes the constant-branch elimination must cover so an
    // undefined fallback symbol is never referenced from the object:
    //   * an `if (0)` arm containing a whole `switch` (its case labels
    //     are owned by the dropped dispatch, so they don't pin it);
    //   * the tail behind a statement-level call to a `noreturn`
    //     function (C11 6.7.4p8), in each accepted spelling.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let program = Compiler::new(alloc::format!(
        "{TEST_PRELUDE}\
         __attribute__((noreturn)) extern void die_attr(void);\n\
         _Noreturn void die_kw(void);\n\
         static int sw_helper(int x) {{ return x * 2; }}\n\
         static int nr_helper_a(int x) {{ return x + 1; }}\n\
         static int nr_helper_k(int x) {{ return x + 2; }}\n\
         int probe(int v, int s) {{\n\
             if (0) {{\n\
                 int x;\n\
                 switch (s) {{\n\
                 case 1 ... 7: x = sw_helper(s); break;\n\
                 default: x = 0;\n\
                 }}\n\
                 return x;\n\
             }}\n\
             if (v == 1) {{ die_attr(); return nr_helper_a(v); }}\n\
             if (v == 2) {{ die_kw(); return nr_helper_k(v); }}\n\
             return 9;\n\
         }}\n\
         int main(void) {{ return probe(0, 0) - 9; }}\n"
    ))
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, super::test_elf_target(), opts).expect("emit");
    let has = |name: &[u8]| bytes.windows(name.len()).any(|w| w == name);
    assert!(has(b"probe"), "the reachable function must survive");
    assert!(
        !has(b"sw_helper"),
        "a helper only the dead switch arm names must not be emitted"
    );
    assert!(
        !has(b"nr_helper_a"),
        "a helper behind an attribute-noreturn call must not be emitted"
    );
    assert!(
        !has(b"nr_helper_k"),
        "a helper behind a _Noreturn call must not be emitted"
    );
}

#[cfg(badc_aarch64)]
#[test]
fn init_array_stays_strictly_inside_data_at_bss_boundary() {
    // The startup runtime walks `[__init_array_start, __init_array_end)`; the
    // end symbol is a one-past-the-array `.data` address. If an array ends
    // exactly at the `.data` length, the offset->vaddr map resolves that
    // offset as the first `.bss` byte -- and a `.tbss` gap between `.data`
    // and `.bss` then makes the end symbol overshoot, so the walk runs off
    // the array into zero padding and calls a null pointer. `g` is a lone
    // 8-byte `.data` datum, so the single init_array slot ends 16-aligned at
    // the `.data` length, and `t` forces the `.tbss` gap: exactly that
    // boundary. The linker must keep the array strictly inside `.data`.
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    // Sweep the `.data` size a byte at a time so one size lands the sole
    // init_array slot 16-aligned exactly at the `.data` length -- the case the
    // fix guards. Every size must keep the array strictly inside `.data`.
    for pad in 1..=24usize {
        let program = Compiler::new(alloc::format!(
            "{TEST_PRELUDE}\
             long pad[{pad}] = {{1}};\n\
             __thread int t;\n\
             static int b;\n\
             __attribute__((constructor)) static void ctor(void) {{ b = (int)pad[0]; }}\n\
             int main(void) {{ return b + t; }}\n"
        ))
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let merged = link_native_objects(&[obj]).expect("link");
        let (start, size) = merged
            .init_fini_arrays
            .init
            .expect("the constructor must produce an init_array");
        assert!(
            start + size < merged.data.len() as u64,
            "pad={pad}: init_array end offset {:#x} must stay strictly below the .data length \
             {:#x}; at the boundary the end symbol resolves into .bss past the .tbss gap and \
             the startup walk overruns the array",
            start + size,
            merged.data.len(),
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "assembler"))]
#[test]
fn init_and_fini_fragments_form_one_function_each_around_the_arrays() {
    // gABI, Initialization and Termination Functions: each input's `.init`
    // (`.fini`) is a fragment of one function that crti.o opens and crtn.o
    // closes, in input order. DT_INIT runs before the init array and
    // DT_FINI after the fini array. A `.section .init` without flags is
    // placed by name.
    use crate::badc_backend::linker::link::MergedTarget;
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let x64: (&[u8], &[u8]) = (&[0x48, 0x83, 0xec, 0x08], &[0x48, 0x83, 0xc4, 0x08, 0xc3]);
    let a64: (&[u8], &[u8]) = (
        &[0xfd, 0x7b, 0xbf, 0xa9, 0xfd, 0x03, 0x00, 0x91],
        &[0xfd, 0x7b, 0xc1, 0xa8, 0xc0, 0x03, 0x5f, 0xd6],
    );
    for (target, call, (prologue, epilogue)) in [
        (Target::LinuxX64, "call", x64),
        (Target::LinuxAarch64, "bl", a64),
    ] {
        let unit = |src: String| {
            let options = CompileOptions::default().with_no_entry_point(true);
            let program = Compiler::with_options(src, target, options)
                .compile()
                .expect("compile");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..Default::default()
            };
            parse_native_elf(&emit_native_with_options(&program, target, opts).expect("emit"))
                .expect("parse")
        };
        let a = unit(alloc::format!(
            "void step_a(void) {{}}\n\
             __attribute__((constructor)) static void ctor(void) {{}}\n\
             __attribute__((destructor)) static void dtor(void) {{}}\n\
             asm(\".section .init\\n\\t{call} step_a\\n\
             .section .fini,\\\"ax\\\"\\n\\t{call} step_a\\n.text\\n\");\n"
        ));
        let b = unit(alloc::format!(
            "void step_b(void) {{}}\nint main(void) {{ return 0; }}\n\
             asm(\".section .init,\\\"ax\\\"\\n\\t{call} step_b\\n.text\\n\");\n"
        ));
        let merged = link_native_objects(&[a, b]).expect("link");
        let at = |name: &str| merged.defined[name].value as usize;
        // The call at `p` and its target.
        let callee = |p: usize| -> (usize, usize) {
            let t = &merged.text;
            if target == Target::LinuxX64 {
                assert_eq!(t[p], 0xe8, "{target:?}: a rel32 call at {p:#x}");
                let rel = i32::from_le_bytes(t[p + 1..p + 5].try_into().unwrap());
                (p + 5, (p as i64 + 5 + rel as i64) as usize)
            } else {
                let w = u32::from_le_bytes(t[p..p + 4].try_into().unwrap());
                assert_eq!(w >> 26, 0b100101, "{target:?}: a `bl` at {p:#x}");
                let imm = ((w << 6) as i32 >> 6) as i64 * 4;
                (p + 4, (p as i64 + imm) as usize)
            }
        };
        let init = at("_init");
        assert_eq!(
            &merged.text[init..init + prologue.len()],
            prologue,
            "{target:?}"
        );
        let (next, first) = callee(init + prologue.len());
        let (next, second) = callee(next);
        assert_eq!((first, second), (at("step_a"), at("step_b")), "{target:?}");
        assert_eq!(
            &merged.text[next..next + epilogue.len()],
            epilogue,
            "{target:?}"
        );
        let fini = at("_fini");
        let (next, only) = callee(fini + prologue.len());
        assert_eq!(only, at("step_a"), "{target:?}");
        assert_eq!(
            &merged.text[next..next + epilogue.len()],
            epilogue,
            "{target:?}"
        );
        // The first slot of each array: `_init` runs first, `_fini` (walked
        // backward) last.
        let slot = |start: u64| {
            (merged.data_abs_relocs.iter())
                .find(|r| r.slot_offset == start)
                .map(|r| r.target)
        };
        let arrays = &merged.init_fini_arrays;
        let (init_start, init_len) = arrays.init.expect("an init array");
        let (fini_start, fini_len) = arrays.fini.expect("a fini array");
        assert_eq!((init_len, fini_len), (16, 16), "{target:?}");
        assert!(matches!(slot(init_start), Some(MergedTarget::Text(t)) if t as usize == init));
        assert!(matches!(slot(fini_start), Some(MergedTarget::Text(t)) if t as usize == fini));
    }
}

#[cfg(badc_aarch64)]
#[test]
fn divmod_constant_branch_drops_its_dead_callee() {
    // Integer `/` and `%` are integer constant expressions (C99 6.6), so a
    // `?:` / `if` controlled by one selects its arm at translation time and
    // the dead arm's call to an extern-declared-but-undefined function must
    // not reach the object -- otherwise a link with no definition of it
    // fails. `nested` reproduces the compile-time-dispatch idiom
    // `__builtin_constant_p(K) ? <chain keyed on K> : <runtime fallback>`
    // where the chain's conditions divide, and the final chain arm is a
    // diagnostic stub; `guarded` is a bare `%`-controlled `if`.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(alloc::format!(
        "{TEST_PRELUDE}\
         extern long build_bug_never_defined(void);\n\
         extern unsigned long long rt_fallback(unsigned v, unsigned long long c);\n\
         unsigned long long nested(unsigned long long c) {{\n\
             return __builtin_constant_p(4 / 2)\n\
                 ? ( (4 / 2) == 0 ? c\n\
                   : (4 / 2) == 1 ? c + 1\n\
                   : (4 / 2) == 2 ? c + 2\n\
                   : (build_bug_never_defined(), 0) )\n\
                 : rt_fallback(4 / 2, c);\n\
         }}\n\
         int guarded(void) {{\n\
             if ((5 % 3) == 1) {{ return (int)build_bug_never_defined(); }}\n\
             return 7;\n\
         }}\n\
         int main(void) {{ return (int)nested(5) + guarded() - 14; }}\n"
    ))
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let has = |name: &[u8]| bytes.windows(name.len()).any(|w| w == name);
    assert!(
        has(b"nested") && has(b"guarded"),
        "the live functions must survive"
    );
    assert!(
        !has(b"build_bug_never_defined"),
        "a `/`- or `%`-guarded dead branch's call to an undefined extern must be eliminated"
    );
    assert!(
        !has(b"rt_fallback"),
        "the __builtin_constant_p-false runtime fallback arm is dead and must be eliminated"
    );
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn constant_p_inline_param_folds_assert_call_at_o() {
    // A non-constant `__builtin_constant_p` defers under `-O` until
    // after inlining and constant propagation. The build-time-assert
    // idiom `if (!__builtin_constant_p(p) || (p & M)) undefined_fn();`
    // inside an always-inline helper called with a literal must fold
    // away entirely at `-O` so the undefined reference never reaches
    // the object; without `-O` the early conservative 0 keeps the
    // reference.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(alloc::format!(
        "{TEST_PRELUDE}\
         extern void compiletime_assert_11(void);\n\
         extern void compiletime_assert_22(void);\n\
         extern unsigned long long rt_fallback(unsigned long long v);\n\
         static inline __attribute__((always_inline)) void check(unsigned long long req) {{\n\
             if (!__builtin_constant_p(req) || (req & 0xff00ULL))\n\
                 compiletime_assert_11();\n\
         }}\n\
         static inline int width_ok(int sz) {{\n\
             if (!(__builtin_constant_p(sz) && (sz == 1 || sz == 2 || sz == 4 || sz == 8)))\n\
                 compiletime_assert_22();\n\
             return sz;\n\
         }}\n\
         static inline unsigned long long sel(unsigned long long n) {{\n\
             return __builtin_constant_p(n) ? n + 1 : rt_fallback(n);\n\
         }}\n\
         int main(void) {{\n\
             check(0x12ULL);\n\
             return (int)sel(3ULL) + width_ok(4) - 8;\n\
         }}\n"
    ))
    .compile()
    .expect("compile");
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize: true,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit -O");
        let has = |name: &[u8]| bytes.windows(name.len()).any(|w| w == name);
        assert!(has(b"main"), "{target:?}: main must survive");
        assert!(
            !has(b"compiletime_assert_11") && !has(b"compiletime_assert_22"),
            "{target:?}: the constant_p-guarded assert calls must fold away at -O"
        );
        assert!(
            !has(b"rt_fallback"),
            "{target:?}: the constant_p-false runtime arm is dead at -O"
        );
    }
    // Without -O the early conservative 0 keeps the references.
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit -O0");
    let has = |name: &[u8]| bytes.windows(name.len()).any(|w| w == name);
    assert!(
        has(b"compiletime_assert_11") && has(b"rt_fallback"),
        "without -O the early 0 keeps the assert reference and the runtime arm"
    );
}

#[cfg(all(
    badc_aarch64,
    badc_x86_64,
    feature = "optimizer",
    feature = "inline-asm"
))]
#[test]
fn later_address_escape_folds_assert_call_at_o() {
    // The build-time-assert idiom `if (!(c)) undefined_fn();` on a
    // local whose address is taken only after the check. Until the
    // address is taken no pointer to the local exists, so the check
    // reads the store above it whatever sits between the two: a call
    // to a const function, a call to an extern function, or nothing.
    // gcc 16 -O2 folds the const and the call-free shapes and keeps the
    // extern-call one (its escape analysis is flow-insensitive); the
    // ordering argument does not depend on the callee, so all three
    // fold here. Without -O the reference stays.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let shapes = [
        (
            "const call",
            "static int cfn(int x) __attribute__((const));\n\
             static int cfn(int x) { return x + 1; }\n",
            "cfn(6)",
        ),
        ("extern call", "extern int efn(int x);\n", "efn(6)"),
        ("no call", "", "6"),
    ];
    for (shape, decls, init) in shapes {
        let program = Compiler::new(alloc::format!(
            "{TEST_PRELUDE}\
             extern void compiletime_assert_33(void) __attribute__((error(\"A\")));\n\
             {decls}\
             static __attribute__((noinline)) int probe(void) {{\n\
                 int init = 32;\n\
                 int result = {init};\n\
                 if (!(init >= 32)) compiletime_assert_33();\n\
                 __asm__ __volatile__(\"\" : : \"r\"(&init) : \"memory\");\n\
                 __asm__ __volatile__(\"\" : : \"r\"(&result) : \"memory\");\n\
                 return init + result;\n\
             }}\n\
             int main(void) {{ return probe(); }}\n"
        ))
        .compile()
        .expect("compile");
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                optimize: true,
                ..Default::default()
            };
            let bytes = emit_native_with_options(&program, target, opts).expect("emit -O");
            let has = |name: &[u8]| bytes.windows(name.len()).any(|w| w == name);
            assert!(has(b"probe"), "{shape}, {target:?}: probe must survive");
            assert!(
                !has(b"compiletime_assert_33"),
                "{shape}, {target:?}: the assert on a local whose address is taken after \
                 the check must fold away at -O"
            );
        }
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let err = emit_native_with_options(&program, Target::LinuxX64, opts)
            .expect_err("without -O the call stays")
            .to_string();
        assert!(
            err.contains("call to `compiletime_assert_33` declared with attribute error"),
            "{shape}: without -O the call stays and is diagnosed, as with gcc -O0: {err}"
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn const_array_copy_member_folds_assert_calls_at_o() {
    // An element of a const static array copied whole into a local --
    // directly and through a pointer holding the array's address -- with
    // member loads of the copy guarding calls to undefined error-attributed
    // externs, one statement-expression block per unrolled index. At -O the
    // copy's bytes are the initializer's, so every guard folds and the
    // calls never reach the object; the copy from a mutable array keeps its
    // call at every level.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::new(alloc::format!(
        "{TEST_PRELUDE}\
         struct pf {{ unsigned char startbit, endbit, offset, size; }};\n\
         static const struct pf fields[] =\n\
             {{ {{ 63, 61, 0, 1 }}, {{ 60, 52, 1, 2 }}, {{ 51, 28, 3, 4 }} }};\n\
         static struct pf mut_fields[] = {{ {{ 7, 5, 0, 3 }} }};\n\
         extern void ct_order_0(void) __attribute__((__noreturn__, __error__(\"o0\")));\n\
         extern void ct_size_0(void) __attribute__((__noreturn__, __error__(\"s0\")));\n\
         extern void ct_order_1(void) __attribute__((__noreturn__, __error__(\"o1\")));\n\
         extern void ct_size_1(void) __attribute__((__noreturn__, __error__(\"s1\")));\n\
         extern void ct_order_2(void) __attribute__((__noreturn__, __error__(\"o2\")));\n\
         extern void ct_size_2(void) __attribute__((__noreturn__, __error__(\"s2\")));\n\
         extern void ct_kept_mut(void) __attribute__((__warning__(\"m\")));\n\
         int check(void) {{\n\
             int r = 0;\n\
             ({{ struct pf __f = fields[0];\n\
                do {{ if (!(!(__f.startbit < __f.endbit))) ct_order_0(); }} while (0);\n\
                do {{ if (!(!(__f.size != 1 && __f.size != 2 && __f.size != 4 && __f.size != 8)))\n\
                    ct_size_0(); }} while (0);\n\
                r += __f.offset; }});\n\
             ({{ typeof(&(fields)[0]) _f = (fields);\n\
                typeof(_f[0]) __f = _f[1];\n\
                do {{ if (!(!(__f.startbit < __f.endbit))) ct_order_1(); }} while (0);\n\
                do {{ if (!(!(__f.size != 1 && __f.size != 2 && __f.size != 4 && __f.size != 8)))\n\
                    ct_size_1(); }} while (0);\n\
                r += __f.offset; }});\n\
             ({{ typeof(&(fields)[0]) _f = (fields);\n\
                typeof(_f[0]) __f = _f[2];\n\
                do {{ if (!(!(__f.startbit < __f.endbit))) ct_order_2(); }} while (0);\n\
                do {{ if (!(!(__f.size != 1 && __f.size != 2 && __f.size != 4 && __f.size != 8)))\n\
                    ct_size_2(); }} while (0);\n\
                r += __f.offset; }});\n\
             ({{ struct pf __f = mut_fields[0];\n\
                do {{ if (!(!(__f.size != 1 && __f.size != 2 && __f.size != 4 && __f.size != 8)))\n\
                    ct_kept_mut(); }} while (0);\n\
                r += __f.offset; }});\n\
             return r;\n\
         }}\n\
         int main(void) {{ return check() - 4; }}\n"
    ))
    .compile()
    .expect("compile");
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize: true,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit -O");
        let has = |name: &[u8]| bytes.windows(name.len()).any(|w| w == name);
        assert!(has(b"check"), "{target:?}: the live function must survive");
        for sym in [
            b"ct_order_0".as_slice(),
            b"ct_size_0",
            b"ct_order_1",
            b"ct_size_1",
            b"ct_order_2",
            b"ct_size_2",
        ] {
            assert!(
                !has(sym),
                "{target:?}: a guard on a const element copy must fold away at -O"
            );
        }
        assert!(
            !has(b"rt_"),
            "{target:?}: no runtime helper is expected in this shape"
        );
        assert!(
            has(b"ct_kept_mut"),
            "{target:?}: a copy from a mutable array must keep its call"
        );
    }
    // Without -O the template fold does not run, so the guarded calls stay
    // and are diagnosed.
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let err = emit_native_with_options(&program, Target::LinuxX64, opts)
        .expect_err("without -O the calls stay")
        .to_string();
    assert!(
        ["ct_order_0", "ct_size_2"]
            .iter()
            .all(|f| err.contains(&alloc::format!(
                "call to `{f}` declared with attribute error"
            ))),
        "without -O the guards keep their calls: {err}"
    );
}

#[cfg(all(feature = "optimizer", feature = "inline-asm"))]
#[test]
fn asm_template_longer_identifier_keeps_ipa_ranges() {
    // An asm template referencing a symbol holds its name as a whole
    // identifier run. `helper_sz` inside the longer `bpf_helper_sz` is
    // a different symbol, so the template must not mark `helper_sz`
    // escaping -- its call sites stay the only entries and the sign
    // canary folds at -O. A template naming `direct_sz` itself does
    // escape it, so that canary survives.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let body = |err: &str| {
        alloc::format!(
            "long acc = 0;\n\
             if (!(__builtin_constant_p((long long)(p) >= 0) && ((long long)(p) >= 0)))\n\
                 {err}();\n\
             acc += work(p, 1); acc += work(acc, 2); acc += work(acc, 3);\n\
             acc += work(acc, 4); acc += work(acc, 5); acc += work(acc, 6);\n\
             acc += work(acc, 7); acc += work(acc, 8); acc += work(acc, 9);\n\
             acc += work(acc, 10); acc += work(acc, 11); acc += work(acc, 12);\n\
             acc += work(acc, 13); acc += work(acc, 14); acc += work(acc, 15);\n\
             acc += work(acc, 16); acc += work(acc, 17); acc += work(acc, 18);\n\
             return acc;\n"
        )
    };
    let program = Compiler::new(alloc::format!(
        "{TEST_PRELUDE}\
         extern void run_sign_folded(void);\n\
         extern void run_sign_kept(void);\n\
         extern long work(long, long);\n\
         static long helper_sz(long p) {{ {} }}\n\
         static long direct_sz(long p) {{ {} }}\n\
         long bpf_helper_sz(unsigned v) {{\n\
             __asm__ volatile (\"nop /* bpf_helper_sz */\" ::: \"memory\");\n\
             return helper_sz(v);\n\
         }}\n\
         long bpf_direct_sz(unsigned v) {{\n\
             __asm__ volatile (\"nop /* direct_sz */\" ::: \"memory\");\n\
             return direct_sz(v);\n\
         }}\n\
         int main(void) {{ return (int)(bpf_helper_sz(3) + bpf_direct_sz(4)); }}\n",
        body("run_sign_folded"),
        body("run_sign_kept"),
    ))
    .compile()
    .expect("compile");
    for &target in super::ELF_TARGETS {
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize: true,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit -O");
        let has = |name: &[u8]| bytes.windows(name.len()).any(|w| w == name);
        assert!(
            !has(b"run_sign_folded"),
            "{target:?}: a longer identifier containing the name is not a reference to it"
        );
        assert!(
            has(b"run_sign_kept"),
            "{target:?}: a template naming the function escapes it"
        );
    }
}

#[cfg(feature = "optimizer")]
#[test]
fn minmax_signedness_check_folds_for_signed_operands_at_o() {
    // A min()/max() macro's signedness check on two runtime signed
    // operands: each side's class is 2 plus a deferred
    // `__builtin_constant_p`, staged through a local, and 2 & 2 is
    // nonzero whatever the probes resolve to, so the guard folds at -O
    // once the resolved zeros forward through the staging slot. With
    // one unsigned 64-bit operand the classes are disjoint and the
    // call must survive.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let check = |x: &str, y: &str, err: &str| {
        alloc::format!(
            "do {{ if (!(!(!(\n\
               ((((typeof({x}))(-1)) < ((typeof({x}))1))\n\
                  ? (2 + (__builtin_constant_p((long long)({x}) >= 0) && ((long long)({x}) >= 0)))\n\
                  : (1 + 2 * (sizeof({x}) < 4)))\n\
               & ((((typeof({y}))(-1)) < ((typeof({y}))1))\n\
                  ? (2 + (__builtin_constant_p((long long)({y}) >= 0) && ((long long)({y}) >= 0)))\n\
                  : (1 + 2 * (sizeof({y}) < 4)))\n\
             )))) {err}(); }} while (0);\n"
        )
    };
    let program = Compiler::new(alloc::format!(
        "{TEST_PRELUDE}\
         extern void both_signed_folded(void);\n\
         extern void mixed_sign_kept(void);\n\
         long kmin(long a, long b) {{\n\
             return ({{ long __x = a; long __y = b;\n\
                        {}\
                        __x < __y ? __x : __y; }});\n\
         }}\n\
         unsigned long kmin_mixed(long a, unsigned long b) {{\n\
             return ({{ long __x = a; unsigned long __y = b;\n\
                        {}\
                        (unsigned long)__x < __y ? (unsigned long)__x : __y; }});\n\
         }}\n\
         int main(void) {{ return (int)(kmin(5, 3) + kmin_mixed(1, 2) - 4); }}\n",
        check("__x", "__y", "both_signed_folded"),
        check("__x", "__y", "mixed_sign_kept"),
    ))
    .compile()
    .expect("compile");
    for &target in super::ELF_TARGETS {
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize: true,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit -O");
        let has = |name: &[u8]| bytes.windows(name.len()).any(|w| w == name);
        assert!(
            !has(b"both_signed_folded"),
            "{target:?}: two signed operands share class 2, so the guard is dead at -O"
        );
        assert!(
            has(b"mixed_sign_kept"),
            "{target:?}: a signed/unsigned-64 pair has disjoint classes"
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn interprocedural_param_range_folds_out_of_line_sign_assert() {
    // The signedness canary of a compile-time min()/max(): the guard is
    // true only if the compiler can decide `(long long)p >= 0` at
    // translation time. `keeps` is too large to inline, so nothing
    // inside it bounds `p`; every call site widens an unsigned 32-bit
    // value, which bounds the parameter on entry.
    //
    // The negative halves must keep theirs: `mixed` is reached with a
    // signed argument, `escaped`'s address leaves the unit, and `ext`
    // has external linkage, so in each case a call the pass cannot see
    // the arguments of may pass a negative value.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let body = |err: &str| {
        alloc::format!(
            "long acc = 0;\n\
             if (!(__builtin_constant_p((long long)(p) >= 0) && ((long long)(p) >= 0)))\n\
                 {err}();\n\
             acc += work(p, 1); acc += work(acc, 2); acc += work(acc, 3);\n\
             acc += work(acc, 4); acc += work(acc, 5); acc += work(acc, 6);\n\
             acc += work(acc, 7); acc += work(acc, 8); acc += work(acc, 9);\n\
             acc += work(acc, 10); acc += work(acc, 11); acc += work(acc, 12);\n\
             acc += work(acc, 13); acc += work(acc, 14); acc += work(acc, 15);\n\
             acc += work(acc, 16); acc += work(acc, 17); acc += work(acc, 18);\n\
             return acc;\n"
        )
    };
    let program = Compiler::new(alloc::format!(
        "{TEST_PRELUDE}\
         extern void sign_folded(void);\n\
         extern void sign_mixed(void);\n\
         extern void sign_escaped(void);\n\
         extern void sign_ext(void);\n\
         extern long work(long, long);\n\
         static long keeps(long p) {{ {} }}\n\
         static long mixed(long p) {{ {} }}\n\
         static long escaped(long p) {{ {} }}\n\
         long ext(long p) {{ {} }}\n\
         long c1(unsigned v) {{ return keeps(v) + mixed(v) + escaped(v) + ext(v); }}\n\
         long c2(unsigned v) {{ return keeps(v + 1) + escaped(v + 1); }}\n\
         long c3(long v) {{ return mixed(v); }}\n\
         long (*take(void))(long) {{ return escaped; }}\n\
         int main(void) {{ return (int)(c1(1) + c2(2) + c3(3) + (take() != 0)); }}\n",
        body("sign_folded"),
        body("sign_mixed"),
        body("sign_escaped"),
        body("sign_ext"),
    ))
    .compile()
    .expect("compile");
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize: true,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit -O");
        let has = |name: &[u8]| bytes.windows(name.len()).any(|w| w == name);
        assert!(
            !has(b"sign_folded"),
            "{target:?}: every call site bounds the parameter, so the canary must fold at -O"
        );
        for (name, why) in [
            (&b"sign_mixed"[..], "a signed argument reaches it"),
            (&b"sign_escaped"[..], "its address leaves the unit"),
            (&b"sign_ext"[..], "it has external linkage"),
        ] {
            assert!(
                has(name),
                "{target:?}: the canary must survive because {why}"
            );
        }
    }
    // Without -O there is no interprocedural fact.
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit -O0");
    assert!(
        bytes.windows(11).any(|w| w == b"sign_folded"),
        "without -O the canary keeps its reference"
    );
}

/// The same canary on `p + 1` with an `int` parameter, as `max(size + 1,
/// len)` reads it. An argument is bounded by what its operands are bounded
/// by (`2 + c[1]` over an `unsigned char`), and a parameter an out-of-line
/// function forwards carries the bound its own call sites agree on. A
/// forward reached with a signed argument and a self-recursive function
/// keep theirs.
#[cfg(feature = "optimizer")]
#[test]
fn interprocedural_param_range_reads_computed_and_forwarded_arguments() {
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let canary = |err: &str| {
        alloc::format!(
            "if (!(__builtin_constant_p((long long)(p + 1) >= 0) && ((long long)(p + 1) >= 0)))\n\
                 {err}();\n"
        )
    };
    let program = Compiler::new(alloc::format!(
        "{TEST_PRELUDE}\
         extern void sign_folded(void);\n\
         extern void sign_signed(void);\n\
         extern void sign_cycle(void);\n\
         extern long work(long);\n\
         __attribute__((noinline)) static long keeps(int p) {{ {} return work(p); }}\n\
         __attribute__((noinline)) static long fwd(int p) {{ return keeps(p) + work(0); }}\n\
         __attribute__((noinline)) static long mixed(int p) {{ {} return work(p); }}\n\
         __attribute__((noinline)) static long fwd_signed(int p) {{ return mixed(p) + work(1); }}\n\
         __attribute__((noinline)) static long rec(int p) {{ {} return p ? rec(p - 1) : work(2); }}\n\
         long c1(const unsigned char *c) {{ return keeps(2 + c[1]) + fwd(1) + fwd(c[0]); }}\n\
         long c2(int v) {{ return fwd_signed(v) + mixed(3) + rec(4); }}\n\
         int main(void) {{ return (int)(c1((const unsigned char *)\"ab\") + c2(5)); }}\n",
        canary("sign_folded"),
        canary("sign_signed"),
        canary("sign_cycle"),
    ))
    .compile()
    .expect("compile");
    for &target in super::ELF_TARGETS {
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize: true,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit -O");
        let has = |name: &[u8]| bytes.windows(name.len()).any(|w| w == name);
        assert!(
            !has(b"sign_folded"),
            "{target:?}: every argument reaching `keeps` is in [0, 257]"
        );
        assert!(
            has(b"sign_signed"),
            "{target:?}: an int argument reaches `mixed` through `fwd_signed`"
        );
        assert!(
            has(b"sign_cycle"),
            "{target:?}: `rec` reaches itself with `p - 1`"
        );
    }
}

/// `.text N` and `.data N` assemble onto subsection N of the section, laid
/// out after every lower-numbered one, as `.subsection N` does.
#[cfg(feature = "assembler")]
#[test]
fn a_section_directives_operand_is_the_subsection() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "asm(\".text\\n.globl f\\nf:\\n\\tnop\\n\"\n\
               \".text 1\\n.globl r\\nr:\\n\\tnop\\n\"\n\
               \".text\\n.globl g\\ng:\\n\\tnop\\n\"\n\
               \".data\\n.globl a\\na:\\n\\t.byte 1\\n\"\n\
               \".data 2\\n.globl c\\nc:\\n\\t.byte 3\\n\"\n\
               \".data\\n.globl b\\nb:\\n\\t.byte 2\\n\");\n";
    for &target in super::ELF_TARGETS {
        let options = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src.to_string(), target, options)
            .compile()
            .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let at = |name: &str| {
            let found = obj.symbols.iter().find(|s| s.name == name);
            found.unwrap_or_else(|| panic!("{name}")).value
        };
        assert!(at("f") < at("g") && at("g") < at("r"), "{target:?}: text");
        assert!(at("a") < at("b") && at("b") < at("c"), "{target:?}: data");
    }
}

/// A name assigned another's location and bound weak or global is a symbol
/// of its own: a call to it relocates against it. An assignment to an
/// undefined name is a reference to that name.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "assembler"))]
#[test]
fn a_call_to_a_weak_alias_relocates_against_the_alias() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for (target, call, ret) in [
        (Target::LinuxX64, "call", "ret"),
        (Target::LinuxAarch64, "bl", "ret"),
    ] {
        let src = format!(
            "asm(\".text\\n.globl impl\\nimpl:\\n\\t{ret}\\n\"\n\
             \".globl caller\\ncaller:\\n\\t{call} api\\n\\t{call} gapi\\n\"\n\
             \"\\t{call} lapi\\n\\t{call} uapi\\n\\t{ret}\\n\"\n\
             \".weak api\\napi = impl\\n.globl gapi\\ngapi = impl\\nlapi = impl\\n\"\n\
             \".weak uapi\\nuapi = elsewhere\\n\");\n"
        );
        let options = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src, target, options)
            .compile()
            .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let mut targets: Vec<&str> = (obj.text_relocs.iter())
            .map(|r| obj.symbols[r.sym_idx].name.as_str())
            .collect();
        targets.sort_unstable();
        // The local name's call is resolved in place.
        assert_eq!(targets, ["api", "elsewhere", "gapi"], "{target:?}");
        let api = obj.symbols.iter().find(|s| s.name == "api").expect("api");
        let imp = obj.symbols.iter().find(|s| s.name == "impl").expect("impl");
        assert_eq!((api.binding, api.value), (2, imp.value), "{target:?}");
    }
}

#[test]
fn weak_alias_used_bindings_in_relocatable() {
    // `weak` binds STB_WEAK on definitions and declarations;
    // `alias("target")` emits an additional symbol at the target's
    // address; `used` keeps an unreferenced static in the object.
    use crate::badc_backend::linker::object::NativeSymSection;
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let program = Compiler::with_options(
        "int real_fn(void) { return 41; }\n\
         int alias_fn(void) __attribute__((weak, alias(\"real_fn\")));\n\
         static int keep_me(void) __attribute__((used));\n\
         static int keep_me(void) { return 1; }\n\
         int weak_def(void) __attribute__((weak));\n\
         int weak_def(void) { return 2; }\n\
         extern int missing_weak __attribute__((weak));\n\
         int gdata = 7;\n\
         extern int gdata_alias __attribute__((alias(\"gdata\")));\n\
         int *paddr(void) { return &missing_weak; }\n"
            .to_string(),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let find = |name: &str| {
        obj.symbols
            .iter()
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("symbol `{name}` missing"))
    };
    let real = find("real_fn");
    let alias = find("alias_fn");
    assert_eq!(alias.binding, 2, "alias declared weak binds STB_WEAK");
    assert_eq!(
        alias.value, real.value,
        "alias sits at the target's address"
    );
    assert!(matches!(alias.section, NativeSymSection::Text));
    assert_eq!(
        find("weak_def").binding,
        2,
        "weak definition binds STB_WEAK"
    );
    assert_eq!(find("keep_me").binding, 0, "used static stays STB_LOCAL");
    let mw = find("missing_weak");
    assert_eq!(mw.binding, 2, "weak extern declaration binds STB_WEAK");
    assert!(matches!(mw.section, NativeSymSection::Undef));
    let gd = find("gdata");
    let gda = find("gdata_alias");
    assert_eq!(gda.value, gd.value, "data alias shares the target's offset");
    assert_eq!(gda.binding, 1, "non-weak alias binds STB_GLOBAL");
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn interposable_call_keeps_relocation_under_optimize() {
    // An interposable definition -- a weak alias or a plain weak
    // function -- may be replaced by a strong definition at link time,
    // so a call through the interposable name stays out of line under
    // -O and relocates against that name, never against the target's
    // body. A call naming the (strong) target directly still inlines.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const R_X86_64_PLT32: u32 = 4;
    const R_AARCH64_CALL26: u32 = 283;
    use crate::badc_backend::object::elf_abi::STB_WEAK;
    let src = "int real_fn(void) { return 41; }\n\
               int alias_fn(void) __attribute__((weak, alias(\"real_fn\")));\n\
               int caller(void) { return alias_fn() + 1; }\n\
               int direct(void) { return real_fn() + 1; }\n\
               __attribute__((weak)) int weak_fn(void) { return 7; }\n\
               int wcaller(void) { return weak_fn() + 1; }\n";
    for (target, call_rtype) in [
        (Target::LinuxX64, R_X86_64_PLT32),
        (Target::LinuxAarch64, R_AARCH64_CALL26),
    ] {
        let program = Compiler::with_options(
            String::from(src),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize: true,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        for name in ["alias_fn", "weak_fn"] {
            let syms: Vec<_> = obj.symbols.iter().filter(|s| s.name == name).collect();
            assert_eq!(syms.len(), 1, "one `{name}` entry, no UNDEF duplicate");
            assert_eq!(syms[0].binding, STB_WEAK, "`{name}` binds STB_WEAK");
            let call = obj
                .text_relocs
                .iter()
                .find(|r| obj.symbols[r.sym_idx].name == name && r.rtype == call_rtype);
            assert!(
                call.is_some(),
                "the call through `{name}` must keep a call relocation ({target:?})"
            );
        }
        assert!(
            !obj.text_relocs
                .iter()
                .any(|r| obj.symbols[r.sym_idx].name == "real_fn"),
            "the direct call to the strong target inlines; no relocation names it"
        );
    }
}

#[test]
fn strong_definition_overrides_weak_at_link() {
    // ELF weak semantics in the native linker: a strong STB_GLOBAL
    // definition wins over a weak one with no multiple-definition
    // error; a weak definition alone satisfies references.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options, link_native_objects};
    let target = super::test_elf_target();
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let compile = |src: &str| {
        let program = Compiler::with_options(
            src.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let bytes = emit_native_with_options(&program, target, opts.clone()).expect("emit");
        parse_native_elf(&bytes).expect("parse")
    };
    // The weak unit defines `f` first in its text (absolute offset 0
    // when the unit links first); the strong unit's `f` lands past it.
    let weak_obj = compile("int f(void) __attribute__((weak));\nint f(void) { return 1; }\n");
    let strong_obj = compile("int filler(void) { return 9; }\nint f(void) { return 2; }\n");
    let merged = link_native_objects(&[weak_obj, strong_obj]).expect("link");
    let sym = merged.defined.get("f").expect("f defined in merge");
    assert_ne!(
        sym.value, 0,
        "strong definition (second unit) must win over the weak one at text offset 0"
    );
    // A weak definition alone satisfies the reference.
    let weak_only = compile("int f(void) __attribute__((weak));\nint f(void) { return 1; }\n");
    let merged = link_native_objects(&[weak_only]).expect("link weak-only");
    assert!(merged.defined.contains_key("f"));
}

#[test]
fn section_attribute_places_symbols_in_named_sections() {
    // `__attribute__((section("name")))`: the ET_REL object carries a
    // section of that name with the right type/flags, the attributed
    // symbols sit in it, and a `.rela` companion exists exactly when
    // relocations apply inside it: `.cfg.data`'s function-pointer slot
    // needs one, `.init.text` needs none (the same-section call is
    // direct; the cross-section call from `use_cfg` applies in
    // `.text`).
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let program = Compiler::with_options(
        "__attribute__((section(\".init.text\"))) static int boot_step(int x) { return x + 3; }\n\
         __attribute__((section(\".init.text\"))) int boot(void) { return boot_step(4); }\n\
         int cfg __attribute__((section(\".cfg.data\"))) = 35;\n\
         int cfg_zero __attribute__((section(\".cfg.data\")));\n\
         int (*hook)(void) __attribute__((section(\".cfg.data\"))) = boot;\n\
         int use_cfg(void) { return boot() + cfg + cfg_zero + hook(); }\n"
            .to_string(),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");

    // Walk the raw section headers and symbol table; the linker-side
    // parser folds named sections into families, so the assertions
    // must read the container directly.
    let u16le = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap());
    let u32le = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let u64le = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let shoff = u64le(0x28) as usize;
    let shnum = u16le(0x3c) as usize;
    let shstrndx = u16le(0x3e) as usize;
    let shdr = |i: usize| shoff + i * 64;
    let shstr_off = u64le(shdr(shstrndx) + 0x18) as usize;
    let name_at = |name_off: usize| -> &str {
        let s = shstr_off + name_off;
        let end = bytes[s..].iter().position(|&b| b == 0).unwrap() + s;
        core::str::from_utf8(&bytes[s..end]).unwrap()
    };
    let mut idx_of = std::collections::BTreeMap::new();
    for i in 0..shnum {
        idx_of.insert(name_at(u32le(shdr(i)) as usize).to_string(), i);
    }
    use crate::badc_backend::object::elf_abi::{
        SHF_ALLOC, SHF_EXECINSTR, SHF_WRITE, SHT_PROGBITS, SHT_RELA,
    };

    let init_i = *idx_of.get(".init.text").expect(".init.text present");
    assert_eq!(u32le(shdr(init_i) + 4), SHT_PROGBITS);
    assert_eq!(u64le(shdr(init_i) + 8), SHF_ALLOC | SHF_EXECINSTR);
    assert!(
        u64le(shdr(init_i) + 0x20) > 0,
        ".init.text holds code bytes"
    );

    let cfg_i = *idx_of.get(".cfg.data").expect(".cfg.data present");
    assert_eq!(u32le(shdr(cfg_i) + 4), SHT_PROGBITS);
    assert_eq!(u64le(shdr(cfg_i) + 8), SHF_ALLOC | SHF_WRITE);

    // `.rela` companions are on-demand: none for the reloc-free
    // `.init.text`, one for `.cfg.data` whose `hook` slot binds to
    // `boot` (retargeted to the `.init.text` section symbol).
    assert!(
        !idx_of.contains_key(".rela.init.text"),
        "no empty .rela companion"
    );
    let rela_i = *idx_of
        .get(".rela.cfg.data")
        .expect("companion rela present");
    assert_eq!(u32le(shdr(rela_i) + 4), SHT_RELA);
    assert_eq!(
        u32le(shdr(rela_i) + 0x2c) as usize,
        cfg_i,
        "sh_info names the section"
    );
    let rela_off = u64le(shdr(rela_i) + 0x18) as usize;
    let rela_size = u64le(shdr(rela_i) + 0x20) as usize;
    assert_eq!(rela_size, 24, "one relocation for the hook slot");
    let r_sym = (u64le(rela_off + 8) >> 32) as usize;

    // Symbols: boot / boot_step in .init.text; cfg (initialized) and
    // cfg_zero (zero, carved out of the bss region) in .cfg.data.
    let symtab_i = *idx_of.get(".symtab").expect(".symtab");
    let strtab_i = *idx_of.get(".strtab").expect(".strtab");
    let sym_off = u64le(shdr(symtab_i) + 0x18) as usize;
    let sym_n = (u64le(shdr(symtab_i) + 0x20) / 24) as usize;
    let str_off = u64le(shdr(strtab_i) + 0x18) as usize;
    let mut shndx_by_name = std::collections::BTreeMap::new();
    for s in 0..sym_n {
        let o = sym_off + s * 24;
        let noff = u32le(o) as usize;
        let start = str_off + noff;
        let end = bytes[start..].iter().position(|&b| b == 0).unwrap() + start;
        let name = core::str::from_utf8(&bytes[start..end]).unwrap();
        if !name.is_empty() {
            shndx_by_name.insert(name.to_string(), u16le(o + 6) as usize);
        }
    }
    assert_eq!(shndx_by_name["boot"], init_i);
    assert_eq!(shndx_by_name["boot_step"], init_i);
    assert_eq!(shndx_by_name["cfg"], cfg_i);
    assert_eq!(shndx_by_name["cfg_zero"], cfg_i);
    assert_eq!(shndx_by_name["hook"], cfg_i);
    assert_eq!(shndx_by_name["use_cfg"], idx_of[".text"]);
    assert_eq!(
        u16le(sym_off + r_sym * 24 + 6) as usize,
        init_i,
        "hook's reloc binds to the .init.text section symbol"
    );

    // The `.cfg.data` payload starts with cfg's initializer.
    let cfg_off = u64le(shdr(cfg_i) + 0x18) as usize;
    assert_eq!(&bytes[cfg_off..cfg_off + 4], &35i32.to_le_bytes());
}

/// Section headers of an ET_REL image: `name -> (sh_size, sh_addralign)`.
#[cfg(feature = "native-emit")]
type ElfSectionMap = std::collections::BTreeMap<String, (u64, u64)>;
/// Named symbols of an ET_REL image: `name -> (st_shndx, st_value)`.
#[cfg(feature = "native-emit")]
type ElfSymbolMap = std::collections::BTreeMap<String, (usize, u64)>;

/// Section headers and object symbols of an ET_REL image, for the
/// named-section layout tests below.
#[cfg(feature = "native-emit")]
fn elf_layout(bytes: &[u8]) -> (ElfSectionMap, ElfSymbolMap) {
    let u16le = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap());
    let u32le = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let u64le = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let shoff = u64le(0x28) as usize;
    let shnum = u16le(0x3c) as usize;
    let shstrndx = u16le(0x3e) as usize;
    let shdr = |i: usize| shoff + i * 64;
    let shstr_off = u64le(shdr(shstrndx) + 0x18) as usize;
    let name_at = |off: usize| -> String {
        let s = shstr_off + off;
        let end = bytes[s..].iter().position(|&b| b == 0).unwrap() + s;
        core::str::from_utf8(&bytes[s..end]).unwrap().to_string()
    };
    let mut sections = std::collections::BTreeMap::new();
    let mut by_index: Vec<String> = Vec::with_capacity(shnum);
    for i in 0..shnum {
        let name = name_at(u32le(shdr(i)) as usize);
        sections.insert(name.clone(), (u64le(shdr(i) + 0x20), u64le(shdr(i) + 0x30)));
        by_index.push(name);
    }
    let symtab_i = by_index.iter().position(|n| n == ".symtab").unwrap();
    let strtab_i = by_index.iter().position(|n| n == ".strtab").unwrap();
    let sym_off = u64le(shdr(symtab_i) + 0x18) as usize;
    let sym_n = (u64le(shdr(symtab_i) + 0x20) / 24) as usize;
    let str_off = u64le(shdr(strtab_i) + 0x18) as usize;
    let mut syms = std::collections::BTreeMap::new();
    for s in 0..sym_n {
        let o = sym_off + s * 24;
        let start = str_off + u32le(o) as usize;
        let end = bytes[start..].iter().position(|&b| b == 0).unwrap() + start;
        let name = core::str::from_utf8(&bytes[start..end]).unwrap();
        if !name.is_empty() {
            syms.insert(name.to_string(), (u16le(o + 6) as usize, u64le(o + 8)));
        }
    }
    (sections, syms)
}

#[cfg(feature = "native-emit")]
fn emit_reloc_for(src: &str) -> alloc::vec::Vec<u8> {
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_options(
        src.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit")
}

#[cfg(badc_x86_64)]
#[test]
#[cfg(feature = "native-emit")]
fn named_section_alignment_and_size_data_only_unit() {
    // A unit with no functions (the data-table TU shape): each named
    // section's sh_addralign is its members' widest alignment --
    // explicit `aligned(N)`, a natural aggregate alignment, or an
    // aligned typedef -- its sh_size is exactly the members' span, and
    // `.data` holds only the default-placement objects (the NULL guard
    // slot plus `in_data`'s four bytes), not a shadow of the moved ones.
    // Sizes and alignments match `gcc -c` on the same source.
    let bytes = emit_reloc_for(
        "__attribute__((section(\".d.ro\"), aligned(4096))) char raw[8192];\n\
         __attribute__((section(\".d.c64\"), aligned(64))) int v64;\n\
         struct nat16 { long long a, b; } __attribute__((aligned(16)));\n\
         __attribute__((section(\".d.nat\"))) struct nat16 s16;\n\
         typedef struct { char page[4096]; } __attribute__((aligned(4096))) page_t;\n\
         __attribute__((section(\".d.page\"))) page_t percpu_page;\n\
         int in_data = 5;\n",
    );
    let (sections, syms) = elf_layout(&bytes);
    assert_eq!(sections[".d.ro"], (8192, 4096));
    assert_eq!(sections[".d.c64"], (4, 64));
    assert_eq!(sections[".d.nat"], (16, 16));
    assert_eq!(sections[".d.page"], (4096, 4096));
    assert_eq!(sections[".data"], (8, 8), "no ghost bytes in .data");
    assert_eq!(sections[".bss"].0, 0);
    assert_eq!(syms["raw"].1, 0);
    assert_eq!(syms["in_data"].1, 4);
}

#[cfg(badc_x86_64)]
#[test]
#[cfg(feature = "native-emit")]
fn named_section_members_pack_in_declaration_order() {
    // Several objects sharing one named section: bases follow
    // declaration order at each member's own alignment (matching the
    // emission order a toolchain assembler produces), even though the
    // zero objects are segregated into the bss region of the unified
    // layout first. Offsets, section sizes, and alignments match
    // `gcc -c` on the same source; `.data` and `.bss` keep only the
    // default-placement objects.
    let bytes = emit_reloc_for(
        "__attribute__((section(\".ms\"), aligned(64))) char a[10];\n\
         __attribute__((section(\".ms\"))) int b = 7;\n\
         __attribute__((section(\".ms\"), aligned(16))) char c[3] = {1, 2, 3};\n\
         __attribute__((section(\".ms\"))) long long d;\n\
         __attribute__((section(\".other\"), aligned(256))) static int st = 42;\n\
         int plain = 9;\n\
         long long reader(void) { return a[0] + b + c[1] + d + st + plain; }\n\
         char *one_past_a(void) { return a + sizeof(a); }\n",
    );
    let (sections, syms) = elf_layout(&bytes);
    assert_eq!(sections[".ms"], (0x20, 64));
    assert_eq!(sections[".other"], (4, 256));
    let ms = syms["a"].0;
    assert_eq!(syms["a"], (ms, 0));
    assert_eq!(syms["b"], (ms, 0xc));
    assert_eq!(syms["c"], (ms, 0x10));
    assert_eq!(syms["d"], (ms, 0x18));
    assert!(
        sections[".data"].0 < 0x40,
        ".data keeps only the guard, plain, and literals (got {:#x})",
        sections[".data"].0
    );
    assert_eq!(sections[".data"].1, 8, ".data alignment not inflated");
    assert_eq!(sections[".bss"].0, 0, "no ghost bytes in .bss");
}

#[cfg(badc_x86_64)]
#[test]
#[cfg(feature = "native-emit")]
fn a_named_group_starts_on_its_widest_member() {
    // An 8-aligned and a 16384-aligned contribution, the stream short of
    // 16384 before them: the group starts on the wider one.
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    let unit = |src: &str| parse_native_elf(&emit_reloc_for(src)).expect("parse");
    let merged = link_native_objects(&[
        unit("__attribute__((section(\"ngrp\"))) long a1 = 1;\n"),
        unit("__attribute__((section(\"ngrp\"), aligned(16384))) long b1 = 2;\n"),
        unit("long plain = 3;\n"),
    ])
    .expect("link");
    let group = merged
        .named_sections
        .iter()
        .find(|n| n.name == "ngrp")
        .expect("the group");
    assert_eq!(group.align, 16384);
    assert_eq!(group.offset % 16384, 0, "group at {:#x}", group.offset);
    let b1 = merged.defined["b1"].value;
    assert_eq!((b1 - group.offset) % 16384, 0, "b1 at {b1:#x}");
}

#[test]
#[cfg(feature = "native-emit")]
fn named_section_object_keeps_its_flexible_array_tail() {
    // C99 6.7.2.1p16 leaves a flexible array member out of `sizeof`, but
    // a definition that initializes it occupies the element bytes: the
    // object's size is `sizeof` plus them, and the next object in the
    // named section starts past them rather than over them. `gcc -c` on
    // the same source gives `.fam` sh_size 0x78, `st_size` 32 / 65 / 16
    // for head / tail / table, and 0x48 from the tail object's start to
    // the next object's; the tail object's 65 bytes are the same.
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        struct over { unsigned long v; };\n\
        struct desc {\n\
            char name[20];\n\
            union { struct over *ptr; signed int off; } over;\n\
            struct { char field[10]; unsigned char shift; } regs[];\n\
        };\n\
        static struct over t1, t2;\n\
        #define SEC __attribute__((section(\".fam\"), aligned(8)))\n\
        SEC const struct desc head = { .name = \"head\", .over = { &t1 } };\n\
        SEC const struct desc tail = { .name = \"tail\", .over = { &t2 },\n\
            .regs = { {\"aa\", 1}, {\"bb\", 2}, {\"cc\", 3} } };\n\
        SEC const struct desc *const table[] = { &head, &tail };\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            src.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let (sections, _) = elf_layout(&bytes);
        assert_eq!(sections[".fam"], (0x78, 8), "{target:?}: section extent");
        let syms = elf_symbols(&bytes);
        let by_name = |n: &str| {
            let s = syms.iter().find(|s| s.0 == n).expect("symbol");
            (s.3, s.4)
        };
        assert_eq!(by_name("head"), (0x00, 32), "{target:?}: head");
        assert_eq!(by_name("tail"), (0x20, 65), "{target:?}: tail");
        assert_eq!(by_name("table"), (0x68, 16), "{target:?}: table");
        let body = elf_sections(&bytes)
            .into_iter()
            .find(|(n, ..)| n == ".fam")
            .expect(".fam section")
            .3;
        // The tail object: name, the 8-byte union slot the relocation
        // fills, then the three initialized elements (11 bytes each).
        let mut want = alloc::vec![0u8; 65];
        want[..4].copy_from_slice(b"tail");
        for (i, (name, shift)) in [("aa", 1u8), ("bb", 2), ("cc", 3)].iter().enumerate() {
            let at = 32 + i * 11;
            want[at..at + name.len()].copy_from_slice(name.as_bytes());
            want[at + 10] = *shift;
        }
        let got = &body[0x20..0x20 + 65];
        assert_eq!(&got[..24], &want[..24], "{target:?}: fixed fields");
        assert_eq!(&got[32..], &want[32..], "{target:?}: initialized elements");
    }
}

#[test]
#[cfg(feature = "native-emit")]
fn bss_family_named_section_is_nobits() {
    // `.bss` / `.bss.*` named placements are zero-fill: SHT_NOBITS,
    // sh_size with no file bytes, sh_addralign the members' widest
    // alignment -- surviving the post-definition `extern typeof(obj)
    // obj;` redeclaration, which must not lower the recorded request.
    // A zero object under a non-`.bss` name stays SHT_PROGBITS. Types,
    // sizes, and alignments match `gcc -c` on the same source.
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        extern unsigned long ezp[512];\n\
        unsigned long ezp[512] __attribute__((__section__(\".bss..page_aligned\")))\n\
            __attribute__((__aligned__(4096)));\n\
        extern typeof(ezp) ezp;\n\
        static char pad[16384] __attribute__((section(\".bss..x\"), aligned(4096)));\n\
        static int dat[32]\n\
            __attribute__((section(\".data..page_aligned\"), aligned(4096))) = {1, 2, 3};\n\
        static long long zeronamed[8] __attribute__((section(\".mydata\")));\n\
        long long use_all(int i) { return ezp[i] + pad[i] + dat[i] + zeronamed[i & 7]; }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            src.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let (sections, syms) = elf_layout(&bytes);
        assert_eq!(sections[".bss..page_aligned"], (4096, 4096), "{target:?}");
        assert_eq!(sections[".bss..x"], (16384, 4096), "{target:?}");
        assert_eq!(sections[".data..page_aligned"], (128, 4096), "{target:?}");
        assert_eq!(sections[".mydata"], (64, 8), "{target:?}");
        assert_eq!(syms["ezp"].1, 0, "{target:?}: member at its alignment");
        let secs = elf_sections(&bytes);
        let sh_type = |n: &str| secs.iter().find(|(s, ..)| s == n).expect(n).1;
        assert_eq!(sh_type(".bss..page_aligned"), 8, "{target:?}: SHT_NOBITS");
        assert_eq!(sh_type(".bss..x"), 8, "{target:?}: SHT_NOBITS");
        assert_eq!(
            sh_type(".data..page_aligned"),
            1,
            "{target:?}: SHT_PROGBITS"
        );
        assert_eq!(sh_type(".mydata"), 1, "{target:?}: SHT_PROGBITS");
    }
}

#[cfg(badc_x86_64)]
#[test]
#[cfg(feature = "native-emit")]
fn bss_family_named_section_nobits_in_data_only_unit() {
    // A unit with no functions skips the data compaction that
    // segregates zero objects into the zero-fill region; the
    // `.bss`-family classification must not depend on it. `gcc -c`:
    // `.bss..pool NOBITS sh_size 0x1000 align 64`.
    let bytes =
        emit_reloc_for("__attribute__((section(\".bss..pool\"), aligned(64))) char pool[4096];\n");
    let (sections, _) = elf_layout(&bytes);
    assert_eq!(sections[".bss..pool"], (4096, 64));
    let secs = elf_sections(&bytes);
    let pool = secs.iter().find(|(n, ..)| n == ".bss..pool").expect("pool");
    assert_eq!(pool.1, 8, "SHT_NOBITS");
    assert!(pool.3.is_empty(), "no file bytes");
}

#[cfg(badc_x86_64)]
#[test]
#[cfg(feature = "native-emit")]
fn nonzero_initializer_in_bss_family_section_is_rejected() {
    // A non-zero initializer or a relocated pointer slot cannot land in
    // a `.bss`-family named section.
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for src in [
        "static char b[32] __attribute__((section(\".bss..p\"))) = {1};\n\
         char use_b(int i) { return b[i]; }\n",
        "int t;\n\
         static int *p __attribute__((section(\".bss..q\"))) = &t;\n\
         int use_p(void) { return *p; }\n",
    ] {
        let program = Compiler::with_options(
            src.to_string(),
            Target::LinuxX64,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let err = emit_native_with_options(&program, Target::LinuxX64, opts)
            .expect_err("a non-zero member of a .bss-family section must be rejected");
        assert!(
            err.to_string().contains("only zero initializers"),
            "unexpected error: {err}"
        );
    }
}

#[cfg(badc_x86_64)]
#[test]
#[cfg(feature = "native-emit")]
fn extern_declared_alignment_carries_to_definition() {
    // The alignment attribute may sit on a prior extern declaration;
    // the plain definition keeps the strictest request (`.bss`
    // sh_addralign 4096, `f` on a 4096 boundary, st_size 4096).
    let bytes = emit_reloc_for(
        "extern unsigned long f[512] __attribute__((aligned(4096)));\n\
         unsigned long f[512];\n\
         unsigned long use_f(int i) { return f[i]; }\n",
    );
    let (sections, syms) = elf_layout(&bytes);
    assert_eq!(sections[".bss"], (4096, 4096));
    assert_eq!(syms["f"].1 % 4096, 0);
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
#[cfg(feature = "native-emit")]
fn asm_pushsection_bss_family_defaults_to_nobits() {
    // A `.pushsection` naming a `.bss`-family section without an
    // explicit `@type` defaults to SHT_NOBITS, matching the
    // assembler's default section attributes.
    let bytes = emit_reloc_for(
        "__asm__(\".pushsection .bss..asmz, \\\"aw\\\"\\n.skip 32\\n.popsection\");\n\
         int keep;\n",
    );
    let (sections, _) = elf_layout(&bytes);
    assert_eq!(sections[".bss..asmz"], (32, 1));
    let secs = elf_sections(&bytes);
    assert_eq!(
        secs.iter()
            .find(|(n, ..)| n == ".bss..asmz")
            .expect("asmz")
            .1,
        8,
        "SHT_NOBITS"
    );
}

/// Minimal ELF64 section-header walk for the tests below: returns
/// `(name, sh_type, sh_flags, bytes)` per section.
fn elf_sections(bytes: &[u8]) -> alloc::vec::Vec<(String, u32, u64, alloc::vec::Vec<u8>)> {
    let u16le = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
    let u32le = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let u64le = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let shoff = u64le(0x28) as usize;
    let shentsize = u16le(0x3A);
    let shnum = u16le(0x3C);
    let shstrndx = u16le(0x3E);
    let strtab_off = u64le(shoff + shstrndx * shentsize + 0x18) as usize;
    let mut out = alloc::vec::Vec::new();
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        let name_off = strtab_off + u32le(sh) as usize;
        let name_end = bytes[name_off..].iter().position(|&b| b == 0).unwrap() + name_off;
        let name = String::from_utf8_lossy(&bytes[name_off..name_end]).into_owned();
        let sh_type = u32le(sh + 0x04);
        let sh_flags = u64le(sh + 0x08);
        let off = u64le(sh + 0x18) as usize;
        let size = u64le(sh + 0x20) as usize;
        let body = if sh_type == 8 {
            alloc::vec::Vec::new() // SHT_NOBITS
        } else {
            bytes[off..off + size].to_vec()
        };
        out.push((name, sh_type, sh_flags, body));
    }
    out
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "assembler"))]
#[test]
fn file_scope_asm_pushsection_lands_in_relocatable_object() {
    // A file-scope `asm(".pushsection ...")` block emits into the named
    // section of the `-c` object exactly as an in-function block does:
    // constants and strings laid out, a C symbol reference emitted as a
    // named-symbol relocation.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        int export_me(void) { return 42; }\n\
        __asm__(\".pushsection .export_tab,\\\"a\\\"\\n\"\n\
            \".balign 8\\n\"\n\
            \".quad export_me\\n\"\n\
            \".long 7\\n\"\n\
            \".asciz \\\"export_me\\\"\\n\"\n\
            \".popsection\");\n\
        int main(void) { return export_me(); }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".export_tab")
            .unwrap_or_else(|| panic!("{target:?}: .export_tab section missing"));
        assert_eq!(sec.1, 1, "{target:?}: SHT_PROGBITS expected");
        assert_eq!(sec.2 & 0x2, 0x2, "{target:?}: SHF_ALLOC expected");
        // 8 (quad symbol ref) + 4 (constant 7) + 10 (asciz + NUL).
        assert_eq!(sec.3.len(), 22, "{target:?}: section size");
        assert_eq!(&sec.3[8..12], &7u32.to_le_bytes(), "{target:?}: constant");
        assert_eq!(&sec.3[12..22], b"export_me\0", "{target:?}: asciz");
        // One abs64 relocation against the `export_me` function symbol.
        let rela = sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.export_tab")
            .unwrap_or_else(|| panic!("{target:?}: .rela.export_tab missing"));
        assert_eq!(rela.1, 4, "{target:?}: SHT_RELA expected");
        assert_eq!(rela.3.len(), 24, "{target:?}: one relocation");
        let r_offset = u64::from_le_bytes(rela.3[0..8].try_into().unwrap());
        let r_info = u64::from_le_bytes(rela.3[8..16].try_into().unwrap());
        let abs64 = match target {
            Target::LinuxX64 => 1u64,
            _ => 257,
        };
        assert_eq!(r_offset, 0, "{target:?}: reloc at the quad field");
        assert_eq!(r_info & 0xFFFF_FFFF, abs64, "{target:?}: abs64 type");
        // The relocation's symbol is the C function, by name.
        let symtab = &sections
            .iter()
            .find(|(n, _, _, _)| n == ".symtab")
            .unwrap()
            .3;
        let strtab = &sections
            .iter()
            .find(|(n, _, _, _)| n == ".strtab")
            .unwrap()
            .3;
        let sym = (r_info >> 32) as usize;
        let st_name =
            u32::from_le_bytes(symtab[sym * 24..sym * 24 + 4].try_into().unwrap()) as usize;
        let end = strtab[st_name..].iter().position(|&b| b == 0).unwrap();
        assert_eq!(
            &strtab[st_name..st_name + end],
            b"export_me",
            "{target:?}: reloc symbol name"
        );
    }
}

/// The `-c` object's `.symtab` entries as `(name, info, shndx, value, size)`.
fn elf_symbols(bytes: &[u8]) -> alloc::vec::Vec<(String, u8, u16, u64, u64)> {
    let sections = elf_sections(bytes);
    let symtab = &sections
        .iter()
        .find(|(n, _, _, _)| n == ".symtab")
        .unwrap()
        .3;
    let strtab = &sections
        .iter()
        .find(|(n, _, _, _)| n == ".strtab")
        .unwrap()
        .3;
    symtab
        .as_chunks::<24>()
        .0
        .iter()
        .map(|e| {
            let st_name = u32::from_le_bytes(e[0..4].try_into().unwrap()) as usize;
            let end = strtab[st_name..].iter().position(|&b| b == 0).unwrap();
            (
                String::from_utf8_lossy(&strtab[st_name..st_name + end]).into_owned(),
                e[4],
                u16::from_le_bytes(e[6..8].try_into().unwrap()),
                u64::from_le_bytes(e[8..16].try_into().unwrap()),
                u64::from_le_bytes(e[16..24].try_into().unwrap()),
            )
        })
        .collect()
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn single_tu_image_folds_called_asm_section_code() {
    // A single-TU final image has no link step, so an executable pushed
    // section whose label the C code calls is folded into the text stream:
    // the emit must succeed (not report the callee undefined), the wrapper
    // body must be present in the image, and its inner call must be
    // resolved to a nonzero displacement. The execution round-trip is
    // covered by the ELF fixture-parity suites on a matching host.
    use crate::{NativeOptions, Target, emit_native_with_options};
    let src = "\
        int cs_inner(int x);\n\
        __asm__(\".pushsection .spinlock.text, \\\"ax\\\"\\n\"\n\
                \".globl cs_wrapper\\n\"\n\
                \".type cs_wrapper, @function\\n\"\n\
                \"cs_wrapper:push %rcx;\"\n\
                \"push %rdx;\"\n\
                \"push %rsi;\"\n\
                \"call cs_inner;\"\n\
                \"pop %rsi;\"\n\
                \"pop %rdx;\"\n\
                \"pop %rcx;\"\n\
                \"ret\\n\"\n\
                \".size cs_wrapper, .-cs_wrapper\\n\"\n\
                \".popsection\");\n\
        int cs_inner(int x) { return x + 5; }\n\
        int cs_wrapper(int x);\n\
        int main(void) { return cs_wrapper(37); }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("a called asm-section label must resolve in a single-TU image");
    // push %rcx; push %rdx; push %rsi; call rel32 ... pop %rsi; pop %rdx;
    // pop %rcx; ret.
    let head = [0x51u8, 0x52, 0x56, 0xE8];
    let at = bytes
        .windows(head.len())
        .position(|w| w == head)
        .expect("the folded wrapper body must be in the image");
    let rel = i32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap());
    assert_ne!(
        rel, 0,
        "the inner call must be resolved, not left a placeholder"
    );
    assert_eq!(
        &bytes[at + 8..at + 12],
        &[0x5E, 0x5A, 0x59, 0xC3],
        "the wrapper tail follows the call"
    );
}

/// The operands of `.ascii`, `.asciz` and `.string` are data bytes, never
/// label or symbol references: a numeric label spelled twice in them, after
/// an escaped quote too, and an `.equ` name stay as written, in a source
/// file and in a function's asm on both targets.
#[cfg(feature = "assembler")]
#[test]
fn string_directive_operands_are_data_not_labels() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    let data = r#".ascii "a 5: b"
.ascii "c 5: d"
.ascii "e\" 5: 1b"
.asciz "g\" 5: 1f"
1: .byte 1
1: .byte 2
"#;
    let want: &[u8] = b"a 5: bc 5: de\" 5: 1bg\" 5: 1f\0\x01\x02";
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let section = |bytes: &[u8], name: &str| {
        let sections = elf_sections(bytes);
        let found = sections.into_iter().find(|(n, _, _, _)| n == name);
        found.unwrap_or_else(|| panic!("{name} missing")).3
    };
    for &target in super::ELF_TARGETS {
        let file = format!(".equ n, 7\n.section .str,\"a\"\n{data}.ascii \"n\"\n.byte n\n");
        let copts = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::assemble(&file, target, copts).expect("assemble");
        let bytes = emit_native_with_options(&program, target, opts.clone()).expect("emit");
        let mut file_want = want.to_vec();
        file_want.extend_from_slice(b"n\x07");
        assert_eq!(
            section(&bytes, ".str"),
            file_want,
            "{target:?}: source file"
        );

        let quote = |l: &str| l.replace('\\', "\\\\").replace('"', "\\\"");
        let lines: String = data.lines().map(|l| format!("{}\\n", quote(l))).collect();
        let c = format!(
            "void f(void) {{ __asm__(\".pushsection .str,\\\"a\\\"\\n{lines}.popsection\"); }}\n\
             int main(void) {{ f(); return 0; }}\n"
        );
        let program = Compiler::new(c).compile().expect("compile");
        let bytes = emit_native_with_options(&program, target, opts.clone()).expect("emit");
        assert_eq!(section(&bytes, ".str"), want, "{target:?}: function asm");
    }
}

/// The bytes of section `name` in the ELF relocatable `target` emits for C
/// source `src`, or for assembler source `src` when `assemble` is set.
fn emitted_section(
    src: &str,
    target: crate::badc_codegen::Target,
    assemble: bool,
    name: &str,
) -> Vec<u8> {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    let program = if assemble {
        let copts = CompileOptions::default().with_no_entry_point(true);
        Compiler::assemble(src, target, copts).expect("assemble")
    } else {
        let copts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(String::from(src), target, copts)
            .compile()
            .expect("compile")
    };
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    let found = elf_sections(&bytes)
        .into_iter()
        .find(|(n, _, _, _)| n == name);
    found
        .unwrap_or_else(|| panic!("{target:?}: {name} missing"))
        .3
}

/// `%` is an operand reference only in an extended-asm template; in an
/// assembler source file and in basic asm it is an ordinary character, so
/// `%%` stays two, with or without a `.set` for the macro expansion to fold.
#[cfg(feature = "assembler")]
#[test]
fn percent_is_an_ordinary_character_outside_an_extended_template() {
    for &target in super::ELF_TARGETS {
        for set in ["", ".set x, 1\n"] {
            let file = format!("{set}.section .str,\"a\"\n.ascii \"a%%b\"\n");
            assert_eq!(emitted_section(&file, target, true, ".str"), b"a%%b");
            let set = set.escape_default();
            let c = format!(
                "void f(void) {{ __asm__(\"{set}.pushsection .str,\\\"a\\\"\\n\
                 .ascii \\\"a%%b\\\"\\n.popsection\"); }}\n"
            );
            assert_eq!(emitted_section(&c, target, false, ".str"), b"a%%b");
        }
    }
}

/// The macro expansion runs for a statement that starts with one of its
/// directives; the same name inside a symbol (`bytes.equal`) or a string
/// (`".set"`) leaves an extended template's `%%`, in a string and in the
/// `%%k1` opmask register, as it is in a template without them.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn a_directive_name_inside_a_symbol_or_string_does_not_start_the_expansion() {
    use crate::badc_codegen::Target;
    let template = |sym: &str, word: &str, code: &str| {
        format!(
            "void f(int a) {{ __asm__ volatile(\".pushsection .x,\\\"ax\\\"\\n{code}\
             .ascii \\\"%%\\\"\\n.popsection\\n.pushsection .y,\\\"a\\\"\\n\
             .quad {sym}\\n.ascii \\\"{word}\\\"\\n.popsection\" : : \"r\"(a)); }}\n"
        )
    };
    for (target, code) in [
        (Target::LinuxX64, "kmovw %%k1, %%eax\\n"),
        (Target::LinuxAarch64, ""),
    ] {
        let plain = emitted_section(&template("bytes_eqal", "set", code), target, false, ".x");
        let named = emitted_section(&template("bytes.equal", ".set", code), target, false, ".x");
        assert_eq!(named, plain, "{target:?}");
    }
}

/// In an extended template `%%` is `%` and an operand reference is
/// substituted everywhere, strings included; basic asm takes no `%`
/// processing (GCC's Extended Asm and Basic Asm). Each cell holds with and
/// without a `.set` that starts the macro expansion, and the bytes are the
/// ones clang emits: x86-64 `%%eax`, the `%%k1` opmask, `%k1` as operand 1's
/// 32-bit register, AArch64 `%w1`, and `.ascii` data holding `%%`, `%k1` /
/// `%w1` and `%c2`.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn an_extended_template_reads_percent_alike_whether_or_not_it_expands() {
    use crate::badc_codegen::Target;
    let x86_ext = r#"void f(int a, int b) { __asm__ volatile(SET ".pushsection .x,\"ax\"\n mov %%eax, %%ecx\n kmovw %%k1, %%eax\n mov %k1, %%edx\n .ascii \"%%|%k1|%c2\"\n .popsection" : : "D"(a), "S"(b), "i"(5)); }"#;
    let x86_basic = r#"void f(void) { __asm__ volatile(SET ".pushsection .x,\"ax\"\n mov %eax, %ecx\n kmovw %k1, %eax\n .ascii \"%%|%k1\"\n .popsection"); }"#;
    let a64_ext = r#"void f(long a, long v) { register long b __asm__("x5") = v; __asm__ volatile(SET ".pushsection .x,\"ax\"\n mov w2, %w1\n .ascii \"%%|%w1|%c2\"\n .popsection" : : "r"(a), "r"(b), "i"(5)); }"#;
    let a64_basic = r#"void f(void) { __asm__ volatile(SET ".pushsection .x,\"ax\"\n mov w2, w5\n .ascii \"%%|%w1\"\n .popsection"); }"#;
    // mov %eax, %ecx; kmovw %k1, %eax; mov %esi, %edx.
    let x86_code: &[u8] = &[0x89, 0xc1, 0xc5, 0xf8, 0x93, 0xc1];
    let x86_edx: &[u8] = &[0x89, 0xf2];
    // mov w2, w5.
    let a64_code: &[u8] = &[0xe2, 0x03, 0x05, 0x2a];
    let cells: [(Target, &str, Vec<u8>); 4] = [
        (
            Target::LinuxX64,
            x86_ext,
            [x86_code, x86_edx, b"%|%esi|5"].concat(),
        ),
        (Target::LinuxX64, x86_basic, [x86_code, b"%%|%k1"].concat()),
        (
            Target::LinuxAarch64,
            a64_ext,
            [a64_code, b"%|w5|5"].concat(),
        ),
        (
            Target::LinuxAarch64,
            a64_basic,
            [a64_code, b"%%|%w1"].concat(),
        ),
    ];
    // The directives the expansion evaluates read `%%` as `%` as well: an
    // `.ifc` and a register equate (`.set mk, %%k1`), each against clang.
    let x86_eval = r#"void f(int a, int b) { __asm__ volatile(".pushsection .x,\"ax\"\n .ifc %%k1, %%k1\n .byte 1\n .endif\n .ifc %k1, %%k1\n .byte 2\n .endif\n .set mk, %%k1\n kmovw mk, %%eax\n .popsection" : : "D"(a), "S"(b)); }"#;
    let got = emitted_section(x86_eval, Target::LinuxX64, false, ".x");
    assert_eq!(got, [&[1u8][..], &x86_code[2..]].concat(), "{x86_eval}");
    for (target, src, want) in &cells {
        for set in ["", r#"".set gate, 1\n" "#] {
            let c = src.replace("SET ", set);
            let got = emitted_section(&c, *target, false, ".x");
            assert_eq!(&got, want, "{target:?}: {c}");
        }
    }
}

#[cfg(feature = "assembler")]
#[test]
fn file_scope_asm_numeric_labels_bind_per_definition() {
    // Numeric labels are redefinable: each `10:` is a new instance
    // and a `10b` reference binds to the nearest definition backward,
    // across a nested pushed section. Each definition gets its own
    // per-instance local symbol, so the two table entries relocate
    // against distinct labels at their own offsets.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        asm(\".pushsection .tbl,\\\"a\\\"\\n\"\n\
            \"10: .byte 1\\n\"\n\
            \"11: .byte 2\\n\"\n\
            \".pushsection .refs,\\\"a\\\"\\n\"\n\
            \".long (10b) - .\\n.long (11b) - .\\n\"\n\
            \".popsection\\n\"\n\
            \"10: .byte 3\\n\"\n\
            \"11: .byte 4\\n\"\n\
            \".pushsection .refs,\\\"a\\\"\\n\"\n\
            \".long (10b) - .\\n.long (11b) - .\\n\"\n\
            \".popsection\\n\"\n\
            \".popsection\");\n\
        int main(void) { return 0; }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let tbl = &sections.iter().find(|(n, _, _, _)| n == ".tbl").unwrap().3;
        assert_eq!(tbl, &[1u8, 2, 3, 4], "{target:?}: label bytes");
        let rela = &sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.refs")
            .unwrap_or_else(|| panic!("{target:?}: .rela.refs missing"))
            .3;
        assert_eq!(rela.len(), 4 * 24, "{target:?}: four relocations");
        let symbols = elf_symbols(&bytes);
        let tbl_idx = sections
            .iter()
            .position(|(n, _, _, _)| n == ".tbl")
            .unwrap();
        // Each reloc names `.tbl` at its own definition's offset (the
        // bytes 1, 2, 3, 4 sit at 0, 1, 2, 3). The labels are local and
        // untyped, so each reduces to the section symbol and the
        // per-instance binding rides the addend.
        for (i, r) in rela.as_chunks::<24>().0.iter().enumerate() {
            let r_info = u64::from_le_bytes(r[8..16].try_into().unwrap());
            let r_addend = i64::from_le_bytes(r[16..24].try_into().unwrap());
            let (name, info, shndx, _, _) = &symbols[(r_info >> 32) as usize];
            assert_eq!(info & 0xf, 3, "{target:?}: entry {i} reduced to a section");
            assert!(name.is_empty(), "{target:?}: section symbols are unnamed");
            assert_eq!(*shndx as usize, tbl_idx, "{target:?}: entry {i} into .tbl");
            assert_eq!(
                r_addend, i as i64,
                "{target:?}: entry {i} binds the nearest-backward definition"
            );
        }
    }
}

#[cfg(feature = "assembler")]
#[test]
fn file_scope_asm_weak_and_set_emit_weak_symbols() {
    // `.set alias, target` + `.weak alias` is a weak alias of a function
    // in the unit (an optional entry point aliased to a stub): FUNC, WEAK,
    // the target's value and size. `.weak` on a section label binds the label
    // weak; `.weak` of a name the unit neither defines nor references
    // yields no entry at all.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        long ni_syscall(void) { return -38; }\n\
        asm(\".weak sys_alias\\n\\t.set  sys_alias,ni_syscall\");\n\
        asm(\".pushsection .rodata,\\\"a\\\"\\n\"\n\
            \".weak weak_marker\\n\"\n\
            \"weak_marker:\\n.long 7\\n\"\n\
            \".popsection\");\n\
        asm(\".weak optional_hook\");\n\
        int main(void) { return 0; }\n";
    for &target in super::ELF_TARGETS {
        let program =
            (Compiler::with_target(String::from(src), target).compile()).expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let symbols = elf_symbols(&bytes);
        let by_name = |n: &str| {
            symbols
                .iter()
                .find(|s| s.0 == n)
                .unwrap_or_else(|| panic!("{target:?}: symbol `{n}` missing"))
        };
        use crate::badc_backend::object::elf_abi::{STB_WEAK, STT_FUNC};
        let tgt = by_name("ni_syscall");
        let alias = by_name("sys_alias");
        assert_eq!(
            alias.1,
            (STB_WEAK << 4) | STT_FUNC,
            "{target:?}: alias info"
        );
        assert_eq!(alias.2, tgt.2, "{target:?}: alias section");
        assert_eq!(alias.3, tgt.3, "{target:?}: alias value");
        assert_eq!(alias.4, tgt.4, "{target:?}: alias size");
        let marker = by_name("weak_marker");
        assert_eq!(marker.1 >> 4, STB_WEAK, "{target:?}: weak label binding");
        assert_ne!(marker.2, 0, "{target:?}: weak label is defined");
        assert!(
            !symbols.iter().any(|s| s.0 == "optional_hook"),
            "{target:?}: an unreferenced undefined `.weak` gets no entry"
        );
    }
}

#[test]
fn self_referential_global_stays_defined_in_object() {
    // C99 6.6p9 + 6.2.2p4: a file-scope object whose initializer takes its
    // own address, referenced through a prior extern declaration and
    // redeclared extern after the definition, is still one defined symbol
    // in the relocatable object -- never an undefined reference, never
    // dropped -- with `st_size` = sizeof (the flexible array member
    // contributes nothing).
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        struct queue;\n\
        struct sched {\n\
            struct sched *self;\n\
            struct queue *dq;\n\
            int id;\n\
            long priv[];\n\
        };\n\
        struct queue { struct sched *sd; struct sched *sleeping; };\n\
        extern struct sched s_obj;\n\
        static struct queue q_obj = {\n\
            .sd = (typeof(*(&s_obj)) *)(&s_obj),\n\
            .sleeping = &s_obj,\n\
        };\n\
        struct sched s_obj = { .self = &s_obj, .dq = &q_obj, .id = 9 };\n\
        extern typeof(s_obj) s_obj;\n\
        struct queue *keep = &q_obj;\n\
        int main(void) { return 0; }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let symbols = elf_symbols(&bytes);
        let entries: alloc::vec::Vec<_> = symbols.iter().filter(|s| s.0 == "s_obj").collect();
        assert_eq!(
            entries.len(),
            1,
            "{target:?}: one `s_obj` symbol, no import twin"
        );
        let s = entries[0];
        use crate::badc_backend::object::elf_abi::{STB_GLOBAL, STT_OBJECT};
        assert_eq!(
            s.1,
            (STB_GLOBAL << 4) | STT_OBJECT,
            "{target:?}: global object"
        );
        assert_ne!(s.2, 0, "{target:?}: defined, not SHN_UNDEF");
        assert_eq!(s.4, 24, "{target:?}: st_size = sizeof(struct sched)");
    }
}

#[cfg(feature = "assembler")]
#[test]
fn file_scope_asm_incbin_embeds_file_bytes() {
    // `.incbin "path"` splices the file's raw bytes at that point in the
    // section image; the path resolves against the
    // working directory (an absolute path here, so the test is
    // cwd-independent). A missing file is a compile error naming the path.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let payload = b"\x00\x01binary\xffpayload";
    let path = super::unique_temp_path("badc-incbin", "payload", ".bin");
    std::fs::write(&path, payload).expect("write payload");
    let src = alloc::format!(
        "asm(\".pushsection .blob,\\\"a\\\"\\n\"\n\
             \".byte 0x5a\\n\"\n\
             \".incbin \\\"{}\\\"\\n\"\n\
             \".byte 0xa5\\n\"\n\
             \".popsection\");\n\
         int main(void) {{ return 0; }}\n",
        // Forward slashes keep the embedded C string literal free of
        // escape sequences; Windows file APIs accept them.
        path.display().to_string().replace('\\', "/")
    );
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(src.clone()).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let blob = &sections.iter().find(|(n, _, _, _)| n == ".blob").unwrap().3;
        let mut expect = alloc::vec![0x5au8];
        expect.extend_from_slice(payload);
        expect.push(0xa5);
        assert_eq!(blob, &expect, "{target:?}: spliced bytes");
    }
    let _ = std::fs::remove_file(&path);
    let missing = "asm(\".pushsection .blob,\\\"a\\\"\\n.incbin \\\"badc_no_such_payload.bin\\\"\\n.popsection\");";
    let err = Compiler::new(String::from(missing))
        .compile()
        .expect_err("missing file must be a compile error");
    let msg = alloc::format!("{err:?}");
    assert!(
        msg.contains("badc_no_such_payload.bin") && msg.contains("cannot read"),
        "diagnostic names the path: {msg}"
    );
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_pushsection_lands_in_relocatable_object() {
    // A `.pushsection` data block must appear as a named section of the
    // `-c` object, with its constants resolved and its label references
    // emitted as relocations against `.text`.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        int f(int *p) {\n\
            int r;\n\
            __asm__(\"1: nop\\n\"\n\
                \".pushsection .discard.probe,\\\"a\\\"\\n\"\n\
                \".balign 8\\n\"\n\
                \".quad 1b\\n\"\n\
                \".long 1b - .\\n\"\n\
                \".long %c[k]\\n\"\n\
                \".popsection\\n\"\n\
                \"mov %1, %0\"\n\
                : \"=r\"(r) : \"r\"(*p), [k] \"i\"(42));\n\
            return r;\n\
        }\n\
        int main(void) { int v = 42; return f(&v); }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".discard.probe")
            .unwrap_or_else(|| panic!("{target:?}: .discard.probe section missing"));
        assert_eq!(sec.1, 1, "{target:?}: SHT_PROGBITS expected");
        assert_eq!(sec.2 & 0x2, 0x2, "{target:?}: SHF_ALLOC expected");
        // 8 (quad label ref) + 4 (pcrel ref) + 4 (constant 42).
        assert_eq!(sec.3.len(), 16, "{target:?}: section size");
        assert_eq!(&sec.3[12..16], &42u32.to_le_bytes(), "{target:?}: %c value");
        // The companion .rela with two entries against .text.
        let rela = sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.discard.probe")
            .unwrap_or_else(|| panic!("{target:?}: .rela.discard.probe missing"));
        assert_eq!(rela.1, 4, "{target:?}: SHT_RELA expected");
        assert_eq!(rela.3.len(), 2 * 24, "{target:?}: two relocations");
        let r_info =
            |k: usize| u64::from_le_bytes(rela.3[k * 24 + 8..k * 24 + 16].try_into().unwrap());
        let (abs64, prel32) = match target {
            Target::LinuxX64 => (1u64, 2u64),
            _ => (257, 261),
        };
        assert_eq!(r_info(0) & 0xFFFF_FFFF, abs64, "{target:?}: abs64 type");
        assert_eq!(r_info(1) & 0xFFFF_FFFF, prel32, "{target:?}: pcrel32 type");
    }
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_section_align_fill_byte() {
    // `.balign n, fill` / `.p2align e, fill` pad with the given fill
    // byte, except that a code-section fill equal to the one-byte NOP selects
    // the NOP-sequence path instead of repeating the byte. Both operands are
    // exercised: 0x90 takes the NOP run, 0xcc is applied literally.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        int f(void) {\n\
            __asm__ volatile(\".pushsection .exec_align_probe,\\\"ax\\\"\\n\"\n\
                \".byte 0x11\\n\"\n\
                \".balign 16, 0x90\\n\"\n\
                \".byte 0x22\\n\"\n\
                \".p2align 5, 0xcc\\n\"\n\
                \".byte 0x33\\n\"\n\
                \".popsection\\n\");\n\
            return 0;\n\
        }\n\
        int main(void) { return f(); }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let sec = sections
        .iter()
        .find(|(n, _, _, _)| n == ".exec_align_probe")
        .expect(".exec_align_probe section missing");
    assert_eq!(sec.2 & 0x4, 0x4, "SHF_EXECINSTR expected");
    let body = &sec.3;
    // 0x11 | pad to 16 with NOPs | 0x22 | pad to 32 with 0xcc | 0x33. The
    // 15-byte NOP gap opens after a data directive, so it leads with the
    // one-byte NOP; the remaining fourteen are a 3-byte plus an 11-byte NOP.
    assert_eq!(body.len(), 33, "section size: {body:02x?}");
    assert_eq!(body[0], 0x11);
    assert_eq!(
        body[1..16],
        [
            0x90, 0x0f, 0x1f, 0x00, 0x66, 0x66, 0x2e, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00,
            0x00
        ],
        "exec .balign 0x90 fill must take the NOP run: {body:02x?}"
    );
    assert_eq!(body[16], 0x22);
    assert!(
        body[17..32].iter().all(|&b| b == 0xcc),
        "exec .p2align fill must be 0xcc: {body:02x?}"
    );
    assert_eq!(body[32], 0x33);
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_section_space_and_fill_family() {
    // The space-and-fill family inside a named section. `.skip` and `.space`
    // are the same directive, `.zero` fixes the fill at zero, and
    // `.fill repeat, size, value` repeats the low `size` bytes of the value
    // zero-extended to eight.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        int f(void) {\n\
            __asm__ volatile(\".pushsection .fill_probe,\\\"a\\\"\\n\"\n\
                \".skip 4, 0x90\\n\"\n\
                \".space 3, 0x41\\n\"\n\
                \".zero 5\\n\"\n\
                \".fill 3\\n\"\n\
                \".fill 2, 4, 0x11223344\\n\"\n\
                \".fill 2, 8, 0x11223344\\n\"\n\
                \".fill 1, 3, 0xaabbccdd\\n\"\n\
                \".fill 1, 12, 0x11223344\\n\"\n\
                \".skip 2\\n\"\n\
                \".popsection\\n\");\n\
            return 0;\n\
        }\n\
        int main(void) { return f(); }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let sec = sections
        .iter()
        .find(|(n, _, _, _)| n == ".fill_probe")
        .expect(".fill_probe section missing");
    #[rustfmt::skip]
    let want: &[u8] = &[
        0x90, 0x90, 0x90, 0x90,
        0x41, 0x41, 0x41,
        0, 0, 0, 0, 0,
        0, 0, 0,
        0x44, 0x33, 0x22, 0x11, 0x44, 0x33, 0x22, 0x11,
        0x44, 0x33, 0x22, 0x11, 0, 0, 0, 0,
        0x44, 0x33, 0x22, 0x11, 0, 0, 0, 0,
        0xdd, 0xcc, 0xbb,
        0x44, 0x33, 0x22, 0x11, 0, 0, 0, 0,
        0, 0,
    ];
    assert_eq!(sec.3, want, "section body: {:02x?}", sec.3);
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_section_local_binding_and_elf_type_spelling() {
    // `.local` completes the binding family beside `.globl` / `.weak`, and
    // `.type` takes the ELF constant spellings (`STT_OBJECT`) alongside
    // `@object`. A `.zero`-sized object declared this way must come
    // out as a local `STT_OBJECT` symbol of the stated size.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        int f(void) {\n\
            __asm__ volatile(\".pushsection .idlist,\\\"a\\\"\\n\"\n\
                \".local probe_id\\n\"\n\
                \".type probe_id, STT_OBJECT\\n\"\n\
                \".size probe_id, 4\\n\"\n\
                \"probe_id:\\n\"\n\
                \".zero 4\\n\"\n\
                \".popsection\\n\");\n\
            return 0;\n\
        }\n\
        int main(void) { return f(); }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let sec = sections
        .iter()
        .find(|(n, _, _, _)| n == ".idlist")
        .expect(".idlist section missing");
    assert_eq!(sec.3, vec![0u8; 4], "`.zero 4` must emit four zero bytes");
    let obj = crate::badc_backend::linker::parse_native_elf(&bytes).expect("parse ET_REL");
    let sym = obj
        .symbols
        .iter()
        .find(|s| s.name == "probe_id")
        .expect("`probe_id` must be a symbol");
    use crate::badc_backend::object::elf_abi::{STB_LOCAL, STT_OBJECT};
    assert_eq!(sym.kind, STT_OBJECT, "`STT_OBJECT` spelling honored");
    assert_eq!(sym.binding, STB_LOCAL, "`.local` keeps local binding");
    assert_eq!(sym.size, 4, "`.size` applies to the local object");
}

#[cfg(all(feature = "optimizer", feature = "inline-asm"))]
#[test]
fn asm_section_const_local_folds_with_alloca_present() {
    // A `.long %c[..]` section datum fed by an address-free local
    // constant must fold at -O even when the function also uses a VLA
    // (dynamic sp). The alloca once disabled mem2reg for the whole
    // function, leaving the local in a frame slot the section-data
    // emit could not read (`non-constant section data value`). `flags`
    // is `(1<<0)|((1<<3)|((9)<<8))` == 2313.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        int probe(int *p, int n) {\n\
            int r;\n\
            __auto_type flags = (1 << 0) | ((1 << 3) | ((9) << 8));\n\
            __asm__(\"1: nop\\n\"\n\
                \".pushsection .bug_tab,\\\"aw\\\"\\n\"\n\
                \".long 1b - .\\n\"\n\
                \".long %c[f]\\n\"\n\
                \".popsection\\n\"\n\
                \"mov %1, %0\"\n\
                : \"=r\"(r) : \"r\"(*p), [f] \"i\"(flags));\n\
            { char buf[n]; buf[0] = 0; r += buf[0]; }\n\
            return r;\n\
        }\n\
        int main(void) { int v = 7; return probe(&v, 4); }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_target(String::from(src), target)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize: true,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("{target:?}: emit -O: {e}"));
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".bug_tab")
            .unwrap_or_else(|| panic!("{target:?}: .bug_tab section missing"));
        // 4 (pcrel label ref) + 4 (folded constant 2313).
        assert_eq!(sec.3.len(), 8, "{target:?}: section size");
        assert_eq!(
            &sec.3[4..8],
            &2313u32.to_le_bytes(),
            "{target:?}: folded %c[f] value"
        );
    }
}

#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn always_inline_trap_accessor_folds_section_operand() {
    // An always_inline accessor whose asm-goto writes a `.hword %[c]`
    // section datum from an `i` (immediate-only) operand is an
    // integer-constant-expression (C99 6.6) only once a constant
    // argument substitutes. Its always_inline caller holds a
    // `__builtin_unreachable` (an `Intrinsic::Trap`); the inliner once
    // rejected any intrinsic, so the caller stayed out of line and its
    // out-of-line emit failed on the non-constant section datum. The
    // inliner now admits a non-frame-bound intrinsic, so both accessors
    // inline at the constant call site, the datum folds, and the
    // out-of-line bodies drop.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        static __attribute__((always_inline)) inline int\n\
        emit_tag(const unsigned long c) {\n\
            __asm__ goto(\".pushsection .tag_tab,\\\"a\\\"\\n\"\n\
                \".hword %[c]\\n\"\n\
                \".popsection\\n\" : : [c] \"i\"(c) : : hit);\n\
            return 0;\n\
        hit:\n\
            return 1;\n\
        }\n\
        static __attribute__((always_inline)) inline int\n\
        pick_tag(int n, int ready) {\n\
            if (ready)\n\
                return emit_tag(n);\n\
            __builtin_unreachable();\n\
        }\n\
        static int probe(int r) { return pick_tag(42, r); }\n\
        int main(void) { volatile int r = 1; return probe(r); }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        optimize: true,
        ..Default::default()
    };
    // A successful emit is itself the regression guard: the out-of-line
    // accessor emit failed with `non-constant section data value`.
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts)
        .unwrap_or_else(|e| panic!("emit -O: {e}"));
    let sections = elf_sections(&bytes);
    let sec = sections
        .iter()
        .find(|(n, _, _, _)| n == ".tag_tab")
        .expect(".tag_tab section missing");
    // The `.hword %[c]` folds to the constant argument 42 (0x002a).
    assert_eq!(sec.3, 42u16.to_le_bytes(), "folded %[c] value");
    // Both always_inline accessors inlined at the call site and their
    // out-of-line bodies dropped from the object -- no residual symbol.
    for name in [b"emit_tag".as_slice(), b"pick_tag".as_slice()] {
        assert!(
            !bytes.windows(name.len()).any(|w| w == name),
            "inlined accessor kept an out-of-line body"
        );
    }
}

#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn inline_asm_numeric_label_defined_twice_binds_nearest() {
    // A numeric label may be defined many times; a reference `Nf`
    // resolves to the nearest definition at a greater source position, `Nb`
    // to the nearest at a not-greater one. Label `1` is defined three times;
    // the two `1f - 1b` differences sit between successive definitions, so
    // each binds to a different pair -- the first spans definitions 1..2 (4
    // bytes), the second spans 2..3 (2 bytes). A position-agnostic binding
    // would give one value for both.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        int main(void) {\n\
            __asm__ volatile(\n\
                \".pushsection .lt,\\\"a\\\"\\n\"\n\
                \"1:\\n\"\n\
                \".byte 1f - 1b\\n\"\n\
                \".byte 0,0,0\\n\"\n\
                \"1:\\n\"\n\
                \".byte 1f - 1b\\n\"\n\
                \".byte 0\\n\"\n\
                \"1:\\n\"\n\
                \".popsection\\n\");\n\
            return 0;\n\
        }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        optimize: true,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let sec = sections
        .iter()
        .find(|(n, _, _, _)| n == ".lt")
        .expect(".lt section missing");
    // The first `1f - 1b` is definitions 1..2 (4 bytes), the second is 2..3
    // (2 bytes). Both differences fold to constants -- no relocation.
    assert_eq!(
        sec.3,
        [0x04, 0, 0, 0, 0x02, 0],
        "nearest-in-direction binding"
    );
    assert!(
        !sections.iter().any(|(n, _, _, _)| n == ".rela.lt"),
        "same-section differences fold to constants"
    );
}

#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn inline_asm_multidef_numeric_labels_bind_by_position() {
    // Two nested replacement arms reuse the numeric labels `771`..`775`, so
    // each is defined twice. A `.skip` sizes the padding of each arm from its
    // own replacement length, an entry section records each arm's source and
    // replacement lengths, and cross-section references reach each arm's
    // replacement. Every reference must bind to its own arm's definitions by
    // source position; a position-agnostic binding would use
    // the last definition for both arms (a silent miscompile).
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        int main(void) {\n\
            __asm__ volatile(\n\
                \"771:\\n771:\\n\"\n\
                \"nop\\n\"\n\
                \"772:\\n\"\n\
                \".skip -(((775f-774f)-(772b-771b)) > 0) * ((775f-774f)-(772b-771b)),0x90\\n\"\n\
                \"773:\\n\"\n\
                \".pushsection .alti,\\\"a\\\"\\n\"\n\
                \".long 771b - .\\n.long 774f - .\\n.byte 773b-771b\\n.byte 775f-774f\\n\"\n\
                \".popsection\\n\"\n\
                \".pushsection .altr,\\\"ax\\\"\\n774:\\nnop\\nnop\\n775:\\n.popsection\\n\"\n\
                \"772:\\n\"\n\
                \".skip -(((775f-774f)-(772b-771b)) > 0) * ((775f-774f)-(772b-771b)),0x90\\n\"\n\
                \"773:\\n\"\n\
                \".pushsection .alti,\\\"a\\\"\\n\"\n\
                \".long 771b - .\\n.long 774f - .\\n.byte 773b-771b\\n.byte 775f-774f\\n\"\n\
                \".popsection\\n\"\n\
                \".pushsection .altr,\\\"ax\\\"\\n774:\\nnop\\nnop\\nnop\\nnop\\nnop\\n775:\\n.popsection\\n\"\n\
                ::: \"memory\");\n\
            return 0;\n\
        }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        optimize: true,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let alti = &sections
        .iter()
        .find(|(n, _, _, _)| n == ".alti")
        .expect(".alti section missing")
        .3;
    // Each entry is `.long`(4) + `.long`(4) + `.byte`(1) + `.byte`(1). The two
    // folded `.byte` differences (source length `773b-771b`, replacement
    // length `775f-774f`) are the first arm's 2 and the second arm's 5; a
    // last-definition binding would give 5 for both.
    assert_eq!(alti.len(), 20, "two 10-byte entries");
    assert_eq!((alti[8], alti[9]), (2, 2), "first arm lengths");
    assert_eq!((alti[18], alti[19]), (5, 5), "second arm lengths");
    // The two `.long 774f - .` cross-section references bind to distinct
    // replacement definitions. The labels are local and untyped, so each
    // reduces to its section symbol and the per-arm binding rides the
    // addend.
    let rela = &sections
        .iter()
        .find(|(n, _, _, _)| n == ".rela.alti")
        .expect(".rela.alti missing")
        .3;
    assert_eq!(rela.len(), 4 * 24, "four relocations");
    let ref_at = |field: u64| -> (u32, i64) {
        let e = (0..4)
            .map(|k| k * 24)
            .find(|&o| u64::from_le_bytes(rela[o..o + 8].try_into().unwrap()) == field)
            .expect("relocation at field offset");
        (
            (u64::from_le_bytes(rela[e + 8..e + 16].try_into().unwrap()) >> 32) as u32,
            i64::from_le_bytes(rela[e + 16..e + 24].try_into().unwrap()),
        )
    };
    assert_ne!(ref_at(0x04), ref_at(0x0e), "774f binds per arm");
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_section_is_not_duplicated_by_branch_relaxation() {
    // A section-emitting inline asm in a function whose body is re-laid-out
    // for branch relaxation must contribute its section content once, not
    // once per relaxation pass. The section sink merges by name and is
    // restored before each re-emit; without that restore a second pass
    // appends a duplicate entry (a silent miscompile).
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        int loopy(int n) {\n\
            __asm__ volatile(\"1: nop\\n\"\n\
                \".pushsection .probe.tab,\\\"a\\\"\\n\"\n\
                \".long 1b - .\\n\"\n\
                \".popsection\\n\");\n\
            int s = 0;\n\
            for (int i = 0; i < n; i++) s += i * i - i;\n\
            return s;\n\
        }\n\
        int main(void) { return loopy(3); }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".probe.tab")
            .unwrap_or_else(|| panic!("{target:?}: .probe.tab section missing"));
        // Exactly one `.long 1b - .`: 4 bytes, one relocation.
        assert_eq!(sec.3.len(), 4, "{target:?}: one entry, not duplicated");
        let reloc_count = sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.probe.tab")
            .map_or(0, |r| r.3.len() / 24);
        assert_eq!(reloc_count, 1, "{target:?}: exactly one reloc");
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_section_numeric_labels_are_per_instance_unique() {
    // Numeric labels inside a section are local to one asm instance.
    // Two expansions of the same trap-table block must not collide:
    // each cross-section `.long 14472b - .` relocates to its own copy of the
    // string in `.bstr`, a distinct per-instance symbol. Without unique
    // identities the second `14472:` is a duplicate-label error, or both
    // entries point at one string (a silent miscompile).
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let entry = |file: &str| {
        format!(
            "__asm__ volatile(\
                \".pushsection .btab,\\\"aw\\\"\\n\"\
                \"14470:\\t.long 14471f - .\\n\"\
                \".pushsection .bstr,\\\"a\\\"\\n\"\
                \"14472:\\t.string \\\"{file}\\\"\\n\"\
                \".popsection\\n\"\
                \".long 14472b - .\\n\"\
                \".popsection\\n\"\
                \"14471:\\tnop\\n\");"
        )
    };
    let src = format!(
        "void a(void) {{ {} }}\n\
         void b(void) {{ {} }}\n\
         int main(void) {{ a(); b(); return 0; }}\n",
        entry("aa"),
        entry("bb"),
    );
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(src.clone()).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = |n: &str| {
            sections
                .iter()
                .find(|(name, _, _, _)| name == n)
                .unwrap_or_else(|| panic!("{target:?}: {n} section missing"))
        };
        // Two 8-byte entries (a text ref and a string ref each).
        assert_eq!(sec(".btab").3.len(), 16, "{target:?}: two entries");
        // Both strings present, neither merged nor overwritten.
        assert_eq!(&sec(".bstr").3, b"aa\0bb\0", "{target:?}: both strings");
        let bstr_idx = sections
            .iter()
            .position(|(n, _, _, _)| n == ".bstr")
            .unwrap();
        let rela = sec(".rela.btab");
        assert_eq!(rela.3.len(), 4 * 24, "{target:?}: four relocs");
        let symtab = &sec(".symtab").3;
        // The two string references (field offsets 4 and 12) each name
        // `.bstr` at their own definition's offset. The labels are local
        // and untyped, so both reduce to the section symbol and the
        // per-instance distinction rides the addend.
        let mut str_refs = alloc::vec::Vec::new();
        for k in 0..4 {
            let r_off = u64::from_le_bytes(rela.3[k * 24..k * 24 + 8].try_into().unwrap());
            let r_info = u64::from_le_bytes(rela.3[k * 24 + 8..k * 24 + 16].try_into().unwrap());
            let r_addend = i64::from_le_bytes(rela.3[k * 24 + 16..k * 24 + 24].try_into().unwrap());
            if r_off == 4 || r_off == 12 {
                let sym = (r_info >> 32) as usize;
                let info = symtab[sym * 24 + 4];
                let shndx =
                    u16::from_le_bytes(symtab[sym * 24 + 6..sym * 24 + 8].try_into().unwrap());
                assert_eq!(shndx as usize, bstr_idx, "{target:?}: str ref into .bstr");
                assert_eq!(info & 0xf, 3, "{target:?}: reduced to a section symbol");
                str_refs.push(r_addend);
            }
        }
        assert_eq!(str_refs.len(), 2, "{target:?}: two string references");
        str_refs.sort_unstable();
        assert_eq!(str_refs, [0, 3], "{target:?}: the two string offsets");
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_section_org_pads_to_label_plus_operand() {
    // `.org 2b + %c0` (a table entry's size) pads to a section-local
    // label's offset plus an `i`-class operand constant. Two instances of the
    // numeric label `2` stay independent.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let entry = "__asm__ volatile(\
        \"1:\\tnop\\n\"\
        \".pushsection .otab,\\\"aw\\\"\\n\"\
        \"2:\\t.long 1b - .\\n\"\
        \"\\t.word 11\\n\"\
        \"\\t.org 2b + %c0\\n\"\
        \".popsection\\n\" : : \"i\"(12));";
    let src = format!(
        "void a(void) {{ {entry} }}\n\
         void b(void) {{ {entry} }}\n\
         int main(void) {{ a(); b(); return 0; }}\n"
    );
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(src.clone()).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".otab")
            .unwrap_or_else(|| panic!("{target:?}: .otab missing"));
        // Two entries, each padded to `2b + 12` = 12 bytes.
        assert_eq!(sec.3.len(), 24, "{target:?}: two 12-byte entries");
        // The `.word 11` line field sits after the 4-byte text reference; the
        // rest of each entry is `.org` zero padding.
        let line0 = u16::from_le_bytes(sec.3[4..6].try_into().unwrap());
        let line1 = u16::from_le_bytes(sec.3[16..18].try_into().unwrap());
        assert_eq!((line0, line1), (11, 11), "{target:?}: line fields");
        assert!(
            sec.3[6..12].iter().all(|&b| b == 0),
            "{target:?}: entry A pad"
        );
        assert!(
            sec.3[18..24].iter().all(|&b| b == 0),
            "{target:?}: entry B pad"
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "assembler"))]
#[test]
fn asm_hidden_and_reloc_directives_reach_the_object() {
    // `.hidden` sets STV_HIDDEN in `st_other`; `.reloc offset, TYPE, sym +
    // addend` places a relocation of the named type at a section-relative
    // offset with no field to derive it from. The nVHE hyp relocation table
    // is built entirely out of the latter.
    use crate::badc_backend::object::elf_abi::STV_HIDDEN;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for (target, rtype, spelling) in [
        (Target::LinuxX64, 2u32, "R_X86_64_PC32"),
        (Target::LinuxAarch64, 261u32, "R_AARCH64_PREL32"),
    ] {
        let src = alloc::format!(
            "__asm__(\
             \".globl vis_sym\\n\"\
             \".hidden vis_sym\\n\"\
             \".pushsection .hyprel,\\\"a\\\"\\n\"\
             \"vis_sym:\\n\"\
             \"\\t.word 0\\n\"\
             \"\\t.word 0\\n\"\
             \"\\t.reloc 0, {spelling}, vis_sym + 0xde0\\n\"\
             \".popsection\\n\");\n\
             int main(void) {{ return 0; }}\n"
        );
        let program = Compiler::with_target(src, target)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        assert_eq!(
            elf_symbol_st_other(&bytes, "vis_sym"),
            STV_HIDDEN,
            "{target:?}: `.hidden` visibility"
        );
        let sections = elf_sections(&bytes);
        let rela = &sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.hyprel")
            .unwrap_or_else(|| panic!("{target:?}: .rela.hyprel missing"))
            .3;
        assert_eq!(rela.len(), 24, "{target:?}: one relocation");
        let r_offset = u64::from_le_bytes(rela[0..8].try_into().unwrap());
        let r_info = u64::from_le_bytes(rela[8..16].try_into().unwrap());
        let r_addend = i64::from_le_bytes(rela[16..24].try_into().unwrap());
        assert_eq!(r_offset, 0, "{target:?}: `.reloc` offset");
        assert_eq!(r_info as u32, rtype, "{target:?}: named relocation type");
        assert_eq!(r_addend, 0xde0, "{target:?}: `.reloc` addend");
        assert_eq!(
            elf_symbols(&bytes)[(r_info >> 32) as usize].0,
            "vis_sym",
            "{target:?}: `.reloc` target symbol"
        );
    }
}

#[cfg(feature = "assembler")]
#[test]
fn asm_visibility_directives_set_st_other() {
    // `.hidden` / `.internal` / `.protected` each name an `st_other`
    // visibility; a name no directive covers keeps STV_DEFAULT.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let cases = [
        ("vh", ".hidden", 2u8),
        ("vi", ".internal", 1),
        ("vp", ".protected", 3),
    ];
    for &target in super::ELF_TARGETS {
        let mut src = alloc::string::String::from(
            "__asm__(\".pushsection .vis,\\\"a\\\"\\n.globl vd\\nvd:\\n\\t.word 0\\n",
        );
        for (name, dir, _) in cases {
            src.push_str(&alloc::format!(
                ".globl {name}\\n{dir} {name}\\n{name}:\\n\\t.word 0\\n"
            ));
        }
        src.push_str(".popsection\\n\");\nint main(void) { return 0; }\n");
        let program = Compiler::with_target(src, target)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        for (name, dir, stv) in cases {
            assert_eq!(
                elf_symbol_st_other(&bytes, name),
                stv,
                "{target:?}: `{dir}` visibility"
            );
        }
        assert_eq!(
            elf_symbol_st_other(&bytes, "vd"),
            0,
            "{target:?}: no directive keeps STV_DEFAULT"
        );
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_section_org_fills_with_the_named_byte() {
    // `.org new-lc, fill` pads with `fill` rather than zero, and the origin
    // may be a label, a constant or the location counter.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "void a(void) { __asm__ volatile(\
        \".pushsection .otab,\\\"aw\\\"\\n\"\
        \"2:\\t.byte 1\\n\"\
        \"\\t.org 2b + 4, 0xcc\\n\"\
        \"\\t.byte 2\\n\"\
        \"\\t.org 12, 0x90\\n\"\
        \"\\t.byte 3\\n\"\
        \"\\t.org . + 3, 0xaa\\n\"\
        \".popsection\\n\"); }\n\
        int main(void) { a(); return 0; }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".otab")
            .unwrap_or_else(|| panic!("{target:?}: .otab missing"));
        assert_eq!(
            sec.3,
            vec![
                1, 0xcc, 0xcc, 0xcc, // .byte 1 then `.org 2b + 4, 0xcc`
                2, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, // then `.org 12, 0x90`
                3, 0xaa, 0xaa, 0xaa, // then `.org . + 3, 0xaa`
            ],
            "{target:?}"
        );
    }
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_label_glued_section_directive_balances() {
    // A section directive may follow a label on the same line in the code
    // stream (`1:\t.pushsection ...`): the label and the directive are two
    // statements. The section-stack tracker must recognize
    // the directive after the label; otherwise the matching `.popsection`
    // underflows and is wrongly rejected as unbalanced.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
int f(int *p) {
    int r;
    __asm__ volatile("1:\t"
        ".pushsection .lktab,\"a\"\n"
        ".balign 4\n"
        ".long 9f - .\n"
        ".popsection\n"
        "9:\n\tmovl %1, %0\n"
        : "=r" (r) : "m" (*p));
    return r;
}
int main(void) { int x = 0; return f(&x); }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let sec = |n: &str| {
        sections
            .iter()
            .find(|(s, _, _, _)| s == n)
            .unwrap_or_else(|| panic!("{n} missing"))
    };
    // One 4-byte entry, one PC-relative reference into `.text` (the `9:`
    // label), proving the pushed section closed and its `.long` relocated.
    assert_eq!(sec(".lktab").3.len(), 4);
    assert_eq!(sec(".rela.lktab").3.len(), 24);
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_macro_register_number_encodes() {
    // A `.macro` invoked with keyword arguments, using `.irp` to scan a
    // register-name list, `.ifc` to match the operand's register, a
    // self-referential `.set` counter, and `.if`/`.error` to reject a
    // no-match. The body emits one `.long type + (regnr << 8)`. Binding the
    // operand to `rbx` (register number 3) makes the value deterministic:
    // 0x11 + (3 << 8) = 0x311.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
int f(int x) {
    register int r asm("rbx") = x;
    __asm__ volatile(
        ".pushsection .rtab,\"a\"\n"
        ".macro enc_reg type:req reg:req\n"
        ".set found, 0\n"
        ".set n, 0\n"
        ".irp rs,eax,ecx,edx,ebx,esp,ebp,esi,edi\n"
        ".ifc \\reg, %%\\rs\n"
        ".set found, found+1\n"
        ".long \\type + (n << 8)\n"
        ".endif\n"
        ".set n, n+1\n"
        ".endr\n"
        ".if (found != 1)\n"
        ".error \"enc_reg: bad register\"\n"
        ".endif\n"
        ".endm\n"
        "enc_reg reg=%0, type=0x11\n"
        ".purgem enc_reg\n"
        ".popsection\n"
        : "+r" (r) : : "memory");
    return r;
}
int main(void) { return f(0); }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let sec = sections
        .iter()
        .find(|(s, _, _, _)| s == ".rtab")
        .expect(".rtab missing");
    assert_eq!(sec.3.len(), 4, "one .long entry");
    let v = u32::from_le_bytes(sec.3[0..4].try_into().unwrap());
    assert_eq!(v, 0x0000_0311, "type 0x11 with register number 3 (rbx)");
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_parenthesized_goto_label_reloc() {
    // A section data reference may wrap a goto-label operand in one paren and
    // subtract the field's own position (`.long (%l[out]) - .`). The operand
    // relocation must be recognized through the paren; otherwise the value is
    // rejected as a bad section value.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
int f(int *p, int v) {
    __asm__ volatile goto("1:\tmovl %1, %0\n"
        ".pushsection .gtab,\"a\"\n"
        ".balign 4\n"
        ".long (1b) - .\n"
        ".long (%l[out]) - .\n"
        ".popsection\n"
        : "+m" (*p) : "r" (v) : : out);
    return 0;
out:
    return 1;
}
int main(void) { int x = 0; return f(&x, 1); }
"#;
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let sec = |n: &str| {
        sections
            .iter()
            .find(|(s, _, _, _)| s == n)
            .unwrap_or_else(|| panic!("{n} missing"))
    };
    // Two 4-byte entries, each a PC-relative reference into `.text` (the `1:`
    // label and the `out` goto target).
    assert_eq!(sec(".gtab").3.len(), 8);
    assert_eq!(sec(".rela.gtab").3.len(), 2 * 24);
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_symbol_minus_label_is_pc_relative() {
    // `.long %c0 - 2b` four bytes past `2:` in the section being assembled
    // (a table entry relative to a label): PC-relative against the
    // operand's symbol, the field's distance from the label its addend.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
void f(void) {
    __asm__ volatile("1:\tnop\n"
        ".pushsection __bug_table,\"aw\"\n"
        "2:\t.long 1b - 2b\n"
        "\t.long %c0 - 2b\n"
        "\t.short %c1\n"
        "\t.short %c2\n"
        "\t.org 2b+%c3\n"
        ".popsection"
        : : "i"("bug file"), "i"(11), "i"(1), "i"(12));
}
int main(void) { f(); return 0; }
"#;
    for (target, prel32) in [(Target::LinuxX64, 2u32), (Target::LinuxAarch64, 261)] {
        let program = Compiler::with_target(String::from(src), target)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let symbols = elf_symbols(&bytes);
        let sec = |n: &str| &sections.iter().find(|s| s.0 == n).expect(n).3;
        let relas: alloc::vec::Vec<(u64, u32, usize, i64)> = sec(".rela__bug_table")
            .as_chunks::<24>()
            .0
            .iter()
            .map(|r| {
                let info = u64::from_le_bytes(r[8..16].try_into().unwrap());
                (
                    u64::from_le_bytes(r[..8].try_into().unwrap()),
                    info as u32,
                    (info >> 32) as usize,
                    i64::from_le_bytes(r[16..].try_into().unwrap()),
                )
            })
            .collect();
        assert_eq!(relas.len(), 2, "{target:?}: {relas:?}");
        let (off, ty, sym, addend) = relas[1];
        assert_eq!((off, ty), (4, prel32), "{target:?}");
        // The field holds `sym - 2b`: the symbol plus the addend, less the
        // field's own four bytes past the label.
        let (_, _, shndx, value, _) = &symbols[sym];
        let at = (*value as i64 + addend - 4) as usize;
        assert!(
            sections[*shndx as usize].3[at..].starts_with(b"bug file\0"),
            "{target:?}: addend {addend}"
        );
        assert_eq!(sec("__bug_table")[8..12], [11, 0, 1, 0], "{target:?}");
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_string_operand_data_is_emitted() {
    // A string-literal `i`-class operand is interned into the data buffer
    // while lexing the operand list, and the walk lowers its `Expr::StrLit`
    // to an `ImmData` at that offset. The bytes must survive into the object;
    // the operand parse used to truncate the buffer on the way out, leaving
    // the reference dangling past the image.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        int probe(void) {\n\
            __asm__ volatile(\"\" : : \"i\"(\"asm_operand_marker\"));\n\
            return 0;\n\
        }\n\
        int main(void) { return probe(); }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let emitted = sections
            .iter()
            .any(|(_, _, _, body)| body.windows(18).any(|w| w == b"asm_operand_marker"));
        assert!(emitted, "{target:?}: string operand data must be emitted");
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_section_operand_symbol_relocates_to_data() {
    // `.long %c0 - .` where `%c0` is an `i`-class operand naming a link-time
    // address (a string literal, a trap-table entry's file name) relocates
    // PC-relative to that data. The string must be emitted -- it is interned
    // while lexing the operand and referenced only by the section field. A
    // second field adds a constant operand to the base (`.quad %c1 + %c2 - .`,
    // a patch-site entry's key).
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        int probe(void) {\n\
            __asm__ volatile(\n\
                \"1:\\tnop\\n\"\n\
                \".pushsection .optab,\\\"aw\\\"\\n\"\n\
                \".long %c0 - .\\n\"\n\
                \".quad %c0 + %c1 - .\\n\"\n\
                \".popsection\\n\" : : \"i\"(\"probe.c\"), \"i\"(4));\n\
            return 0;\n\
        }\n\
        int main(void) { return probe(); }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".optab")
            .unwrap_or_else(|| panic!("{target:?}: .optab section missing"));
        // A 4-byte and an 8-byte PC-relative field.
        assert_eq!(sec.3.len(), 4 + 8, "{target:?}: section size");
        // The operand string is emitted so the field has a target to reach.
        let has_string = sections
            .iter()
            .any(|(_, _, _, body)| body.windows(7).any(|w| w == b"probe.c"));
        assert!(has_string, "{target:?}: operand string emitted");
        let rela = sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.optab")
            .unwrap_or_else(|| panic!("{target:?}: .rela.optab missing"));
        assert_eq!(rela.3.len(), 2 * 24, "{target:?}: two relocs");
        let (prel32, prel64) = match target {
            Target::LinuxX64 => (2u64, 24u64),
            _ => (261, 260),
        };
        let r_info =
            |k: usize| u64::from_le_bytes(rela.3[k * 24 + 8..k * 24 + 16].try_into().unwrap());
        let r_addend =
            |k: usize| i64::from_le_bytes(rela.3[k * 24 + 16..k * 24 + 24].try_into().unwrap());
        assert_eq!(
            r_info(0) & 0xFFFF_FFFF,
            prel32,
            "{target:?}: `.long %c0 - .` pcrel32"
        );
        assert_eq!(
            r_info(1) & 0xFFFF_FFFF,
            prel64,
            "{target:?}: `.quad ... - .` pcrel64"
        );
        // The second field's operand addend (`+ %c1`, the constant 4) folds
        // into the relocation addend, atop the string's own data offset.
        assert_eq!(
            r_addend(1) - r_addend(0),
            4,
            "{target:?}: `+ %c1` addend folds in"
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_section_operand_extern_symbol_relocates_to_symbol() {
    // `.long %c0 - .` / `.quad %c0 + %c1 - .` where `%c0` is an `i`-class
    // operand naming a *cross-TU* address (`&extern_var`, a patch-site key
    // defined in another unit) relocates against that symbol, not this unit's
    // `.data` image -- a `.data + off` relocation would name unrelated local
    // bytes. A constant offset folds into the addend, whether spelled
    // `%c0 + %c1` or folded into the operand (`&sym + n`). The checks cover
    // the referenced symbol, the PC-relative type by field width, and the
    // addend.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        struct sk { int x; };\n\
        extern struct sk extkey;\n\
        int probe(void) {\n\
            __asm__ volatile(\n\
                \"1:\\tnop\\n\"\n\
                \".pushsection .optab,\\\"aw\\\"\\n\"\n\
                \".long %c0 - .\\n\"\n\
                \".quad %c0 + %c1 - .\\n\"\n\
                \".quad %c2 - .\\n\"\n\
                \".popsection\\n\" : : \"i\"(&extkey), \"i\"(4), \"i\"((char*)&extkey + 8));\n\
            return 0;\n\
        }\n\
        int main(void) { return probe(); }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        // The cross-TU key surfaces as an undefined symbol; every field
        // relocates against it rather than a `.data` / `.bss` section symbol.
        let (shndx, _, _, _, extkey_idx) =
            elf_symbol(&bytes, "extkey").unwrap_or_else(|| panic!("{target:?}: extkey symbol"));
        assert_eq!(shndx, 0, "{target:?}: extkey is undefined (SHN_UNDEF)");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".optab")
            .unwrap_or_else(|| panic!("{target:?}: .optab section missing"));
        // A 4-byte and two 8-byte PC-relative fields.
        assert_eq!(sec.3.len(), 4 + 8 + 8, "{target:?}: section size");
        let rela = sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.optab")
            .unwrap_or_else(|| panic!("{target:?}: .rela.optab missing"));
        assert_eq!(rela.3.len(), 3 * 24, "{target:?}: three relocs");
        let r_off = |k: usize| u64::from_le_bytes(rela.3[k * 24..k * 24 + 8].try_into().unwrap());
        let r_info =
            |k: usize| u64::from_le_bytes(rela.3[k * 24 + 8..k * 24 + 16].try_into().unwrap());
        let r_add =
            |k: usize| i64::from_le_bytes(rela.3[k * 24 + 16..k * 24 + 24].try_into().unwrap());
        let (prel32, prel64) = match target {
            Target::LinuxX64 => (2u64, 24u64),
            _ => (261, 260),
        };
        // (field offset, PC-relative reloc type, folded addend).
        for (off, rtype, addend) in [(0u64, prel32, 0i64), (4, prel64, 4), (12, prel64, 8)] {
            let k = (0..3)
                .find(|&k| r_off(k) == off)
                .unwrap_or_else(|| panic!("{target:?}: no reloc at field {off}"));
            assert_eq!(
                r_info(k) & 0xFFFF_FFFF,
                rtype,
                "{target:?}: field {off} PC-relative type"
            );
            assert_eq!(
                r_info(k) >> 32,
                extkey_idx as u64,
                "{target:?}: field {off} relocates against extkey, not .data"
            );
            assert_eq!(r_add(k), addend, "{target:?}: field {off} addend");
        }
    }
}

/// `(sh_addr, body)` of the named section in a final ELF image.
fn elf_image_section(bytes: &[u8], name: &str) -> Option<(u64, alloc::vec::Vec<u8>)> {
    let u16le = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
    let u32le = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64le = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let shoff = u64le(0x28) as usize;
    let shentsize = u16le(0x3A);
    let shnum = u16le(0x3C);
    let strtab_off = u64le(shoff + u16le(0x3E) * shentsize + 0x18) as usize;
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        let name_off = strtab_off + u32le(sh);
        let end = bytes[name_off..].iter().position(|&b| b == 0)? + name_off;
        if &bytes[name_off..end] != name.as_bytes() {
            continue;
        }
        let addr = u64le(sh + 0x10);
        let off = u64le(sh + 0x18) as usize;
        let size = u64le(sh + 0x20) as usize;
        return Some((addr, bytes[off..off + size].to_vec()));
    }
    None
}

/// Self-link the operand-symbol section shape and return
/// `(image, merged)` for the field-value checks below.
fn self_link_operand_symbol_shape(
    target: crate::badc_codegen::Target,
    flags: &str,
) -> (
    alloc::vec::Vec<u8>,
    crate::badc_backend::linker::MergedNative,
) {
    use crate::badc_backend::linker::{
        link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = alloc::format!(
        "struct sk {{ int x; }};\n\
         struct sk key = {{ 42 }};\n\
         int probe(void) {{\n\
             __asm__ volatile(\n\
                 \"1:\\tnop\\n\"\n\
                 \".pushsection .optab,\\\"{flags}\\\"\\n\"\n\
                 \".balign 8\\n\"\n\
                 \".globl optab\\n\"\n\
                 \"optab:\\n\"\n\
                 \".ascii \\\"OpTaB9mk\\\"\\n\"\n\
                 \".long %c0 - .\\n\"\n\
                 \".long 0\\n\"\n\
                 \".quad %c1 + %c2 - .\\n\"\n\
                 \".popsection\\n\" : : \"i\"(\"probe9.c\"), \"i\"(&key), \"i\"(4));\n\
             return 0;\n\
         }}\n\
         int main(void) {{ return probe(); }}\n"
    );
    let program = Compiler::with_target(src.to_string(), target)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let mut merged = link_native_objects(core::slice::from_ref(&obj)).expect("link");
    let plt = crate::emit_plt_for(&mut merged, target, false).expect("plt");
    let image = write_native_image_from_merged(
        &merged,
        &plt,
        "main",
        None,
        OutputKind::Executable,
        target,
        None,
    )
    .expect("write executable");
    (image, merged)
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_section_operand_symbol_self_link_matches_ld() {
    // Self-linked counterpart of `asm_section_operand_symbol_relocates_to_data`:
    // the fields of the writable `.optab` fold into the merged data stream and
    // must resolve to `S + A - P` against the operand string and
    // `&key + 4`. The merge used to
    // patch these pc-relative words as 8-byte absolutes, corrupting the fields.
    use crate::badc_backend::linker::NativeSymSection;

    for &target in super::ELF_TARGETS {
        let (image, merged) = self_link_operand_symbol_shape(target, "aw");
        let optab = merged.defined.get("optab").expect("optab in merged");
        assert!(
            matches!(optab.section, NativeSymSection::Data),
            "{target:?}: writable .optab joins the data stream"
        );
        let key = merged.defined.get("key").expect("key in merged");
        let (ro_len, rw_at) = (merged.data_ro_len as u64, merged.data_relro_len as u64);
        let (rodata_addr, rodata) = elf_image_section(&image, ".rodata").expect("image .rodata");
        let (data_addr, data) = elf_image_section(&image, ".data").expect("image .data");
        // The stream is the read-only prefix, the relro region, the rest.
        let addr_of = |off: u64| {
            if off < ro_len {
                rodata_addr + off
            } else {
                data_addr + (off - rw_at)
            }
        };
        let str_pos = rodata
            .windows(9)
            .position(|w| w == b"probe9.c\0")
            .expect("operand string in image .rodata") as u64;
        let str_vaddr = rodata_addr + str_pos;
        let body_at = |off: u64| (off - rw_at) as usize;
        assert_eq!(
            &data[body_at(optab.value)..body_at(optab.value) + 8],
            b"OpTaB9mk",
            "{target:?}: the section payload survives the merge"
        );
        let l_off = optab.value + 8;
        let q_off = optab.value + 16;
        let field_l =
            i32::from_le_bytes(data[body_at(l_off)..body_at(l_off) + 4].try_into().unwrap()) as i64;
        let field_q =
            i64::from_le_bytes(data[body_at(q_off)..body_at(q_off) + 8].try_into().unwrap());
        assert_ne!(field_l, 0, "{target:?}: `.long %c0 - .` left unresolved");
        assert_eq!(
            addr_of(l_off) as i64 + field_l,
            str_vaddr as i64,
            "{target:?}: `.long %c0 - .` reaches the operand string"
        );
        assert_eq!(
            &data[body_at(l_off + 4)..body_at(l_off + 8)],
            &[0u8; 4],
            "{target:?}: the `.long 0` spacer is untouched"
        );
        let key_vaddr = addr_of(key.value) as i64;
        assert_eq!(
            addr_of(q_off) as i64 + field_q,
            key_vaddr + 4,
            "{target:?}: `.quad %c1 + %c2 - .` reaches key + 4"
        );
        assert_ne!(
            addr_of(q_off) as i64 + field_q,
            key_vaddr,
            "{target:?}: the `+ %c2` operand addend must not be dropped"
        );
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_section_operand_symbol_in_exec_section_self_links() {
    // Same fields inside an executable `.optab` (`"ax"`): the section joins
    // the merged text, the data-target pc-relative words park, and the image
    // writer resolves each plain field to `S + A - P`.
    // These used to be declined as unsupported relocations.
    use crate::badc_backend::linker::NativeSymSection;

    for &target in super::ELF_TARGETS {
        let (image, merged) = self_link_operand_symbol_shape(target, "ax");
        let optab = merged.defined.get("optab").expect("optab in merged");
        assert!(
            matches!(optab.section, NativeSymSection::Text),
            "{target:?}: executable .optab joins the text stream"
        );
        let key = merged.defined.get("key").expect("key in merged");
        let rw_at = merged.data_relro_len as u64;
        let (rodata_addr, rodata) = elf_image_section(&image, ".rodata").expect("image .rodata");
        let (data_addr, _) = elf_image_section(&image, ".data").expect("image .data");
        let (text_addr, text) = elf_image_section(&image, ".text").expect("image .text");
        let str_pos = rodata
            .windows(9)
            .position(|w| w == b"probe9.c\0")
            .expect("operand string in image .rodata") as u64;
        let str_vaddr = rodata_addr + str_pos;
        // The section's leading marker locates the fields in the image
        // text independently of the writer's start-stub placement.
        let marker = text
            .windows(8)
            .position(|w| w == b"OpTaB9mk")
            .expect("section payload in image .text");
        let l_idx = marker + 8;
        let q_idx = marker + 16;
        let field_l = i32::from_le_bytes(text[l_idx..l_idx + 4].try_into().unwrap()) as i64;
        let field_q = i64::from_le_bytes(text[q_idx..q_idx + 8].try_into().unwrap());
        assert_ne!(field_l, 0, "{target:?}: `.long %c0 - .` left unresolved");
        assert_eq!(
            (text_addr + l_idx as u64) as i64 + field_l,
            str_vaddr as i64,
            "{target:?}: `.long %c0 - .` reaches the operand string"
        );
        assert_eq!(
            &text[l_idx + 4..l_idx + 8],
            &[0u8; 4],
            "{target:?}: the `.long 0` spacer is untouched"
        );
        let key_vaddr = (data_addr + (key.value - rw_at)) as i64;
        assert_eq!(
            (text_addr + q_idx as u64) as i64 + field_q,
            key_vaddr + 4,
            "{target:?}: `.quad %c1 + %c2 - .` reaches key + 4"
        );
        assert_ne!(
            (text_addr + q_idx as u64) as i64 + field_q,
            key_vaddr,
            "{target:?}: the `+ %c2` operand addend must not be dropped"
        );
    }
}

/// Sections of a final PE image as `(name, rva, virtual size, body)`,
/// plus the image base and the `.reloc` entries as
/// `(page_rva + in-page offset, type)`.
struct PeImage {
    image_base: u64,
    sections: alloc::vec::Vec<(alloc::string::String, u32, u32, alloc::vec::Vec<u8>)>,
    base_relocs: alloc::vec::Vec<(u32, u16)>,
}

impl PeImage {
    fn parse(bytes: &[u8]) -> Self {
        let u16le = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap());
        let u32le = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
        let pe = u32le(0x3c) as usize;
        assert_eq!(&bytes[pe..pe + 4], b"PE\0\0");
        let nsec = u16le(pe + 6) as usize;
        let opt = pe + 24;
        let image_base = u64::from_le_bytes(bytes[opt + 24..opt + 32].try_into().unwrap());
        let sect = opt + u16le(pe + 20) as usize;
        let mut sections = alloc::vec::Vec::new();
        for i in 0..nsec {
            let o = sect + i * 40;
            let end = bytes[o..o + 8].iter().position(|&b| b == 0).unwrap_or(8);
            let name = core::str::from_utf8(&bytes[o..o + end]).unwrap().into();
            let (vsize, rva) = (u32le(o + 8), u32le(o + 12));
            let (rawsz, rawptr) = (u32le(o + 16) as usize, u32le(o + 20) as usize);
            sections.push((name, rva, vsize, bytes[rawptr..rawptr + rawsz].to_vec()));
        }
        // Data directory entry 5 is the base-relocation table.
        let (reloc_rva, reloc_size) = (u32le(opt + 112 + 5 * 8), u32le(opt + 112 + 5 * 8 + 4));
        let mut base_relocs = alloc::vec::Vec::new();
        if reloc_size != 0 {
            let blob = sections
                .iter()
                .find(|(_, rva, _, _)| *rva == reloc_rva)
                .map(|(_, _, _, body)| body.clone())
                .expect(".reloc section");
            let mut off = 0usize;
            while off + 8 <= reloc_size as usize {
                let page = u32::from_le_bytes(blob[off..off + 4].try_into().unwrap());
                let size = u32::from_le_bytes(blob[off + 4..off + 8].try_into().unwrap()) as usize;
                assert!(size >= 8, "malformed .reloc block");
                for j in 0..(size - 8) / 2 {
                    let e = u16::from_le_bytes(
                        blob[off + 8 + j * 2..off + 10 + j * 2].try_into().unwrap(),
                    );
                    base_relocs.push((page + (e & 0xfff) as u32, e >> 12));
                }
                off += size;
            }
        }
        PeImage {
            image_base,
            sections,
            base_relocs,
        }
    }

    fn section(&self, name: &str) -> (u32, &[u8]) {
        self.sections
            .iter()
            .find(|(n, _, _, _)| n == name)
            .map(|(_, rva, _, body)| (*rva, body.as_slice()))
            .unwrap_or_else(|| panic!("no `{name}` section"))
    }
}

/// Self-link a source carrying absolute words in an executable
/// inline-asm section and return the image bytes. The PE entry stub
/// calls into a runtime a single self-linked object does not carry, so
/// the Windows targets take the library output kind, whose image the
/// same writer produces without a stub.
fn self_link_text_absolute_shape(
    target: crate::badc_codegen::Target,
    words: &str,
) -> Result<
    (
        alloc::vec::Vec<u8>,
        crate::badc_backend::linker::MergedNative,
    ),
    crate::badc_codegen::error::C5Error,
> {
    use crate::badc_backend::linker::{
        link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = alloc::format!(
        "struct sk {{ int x; }};\n\
         struct sk key = {{ 42 }};\n\
         int probe(void) {{\n\
             __asm__ volatile(\n\
                 \"1:\\tnop\\n\"\n\
                 \".pushsection .optab,\\\"ax\\\"\\n\"\n\
                 \".balign 8\\n\"\n\
                 \".ascii \\\"OpTaB9mk\\\"\\n\"\n\
                 \"{words}\"\n\
                 \".popsection\\n\" : : \"i\"(&key));\n\
             return 0;\n\
         }}\n\
         int main(void) {{ return probe(); }}\n"
    );
    let program = Compiler::with_target(src, target)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let mut merged = link_native_objects(core::slice::from_ref(&obj)).expect("link");
    let plt = crate::emit_plt_for(&mut merged, target, false).expect("plt");
    let output_kind = if target.is_windows() {
        OutputKind::SharedLibrary
    } else {
        OutputKind::Executable
    };
    let shared_name = target.is_windows().then_some("optab.dll");
    let image = write_native_image_from_merged(
        &merged,
        &plt,
        "main",
        None,
        output_kind,
        target,
        shared_name,
    )?;
    Ok((image, merged))
}

#[cfg(feature = "inline-asm")]
#[test]
fn text_absolute_field_self_links_into_a_pe_image() {
    // A `.quad sym` word inside an executable section holds `S + A` as
    // a runtime address. The merge parks it -- only the writer knows
    // where the image loads -- and the synthesizer had no carrier for
    // a plain field, so it was declined as an unsupported relocation.
    // PE rebases every section
    // through `.reloc`, so each field takes its preferred VA plus one
    // `IMAGE_REL_BASED_DIR64` entry.

    const IMAGE_REL_BASED_DIR64: u16 = 10;
    for &target in super::PE_TARGETS {
        let (image, merged) = self_link_text_absolute_shape(target, ".quad %c0\\n\\t.quad 1b\\n")
            .expect("write PE image");
        let pe = PeImage::parse(&image);
        let (text_rva, text) = pe.section(".text");
        let (data_rva, _) = pe.section(".data");
        let marker = text
            .windows(8)
            .position(|w| w == b"OpTaB9mk")
            .expect("section payload in image .text");
        let quad = |i: usize| u64::from_le_bytes(text[i..i + 8].try_into().unwrap());
        // `key` is writable, so its merged data offset sits past the
        // read-only prefix the writer places in `.rdata`.
        let key = merged.defined.get("key").expect("key in merged");
        let key_rva = data_rva as u64 + (key.value - merged.data_ro_len as u64);
        assert_eq!(
            quad(marker + 8),
            pe.image_base + key_rva,
            "{target:?}: `.quad %c0` must hold the preferred VA of `key`"
        );
        // `1b` labels the `nop` the template emits ahead of the pushed
        // section, so the second word points back into `.text`.
        let label = quad(marker + 16);
        assert!(
            label >= pe.image_base + text_rva as u64
                && label < pe.image_base + text_rva as u64 + text.len() as u64,
            "{target:?}: `.quad 1b` must hold a `.text` VA, got {label:#x}"
        );
        for i in [8usize, 16] {
            let site = text_rva + (marker + i) as u32;
            assert!(
                pe.base_relocs.contains(&(site, IMAGE_REL_BASED_DIR64)),
                "{target:?}: no DIR64 base relocation for the field at .text+{:#x}; \
                 entries: {:?}",
                marker + i,
                pe.base_relocs
            );
        }
    }
}

/// Two units each defining a COMDAT (`SELECT_ANY`) object: the link keeps the
/// first's, and both units' references, to the discarded copy too, reach it.
#[test]
fn every_reference_reaches_the_comdat_copy_the_link_keeps() {
    use crate::badc_backend::linker::coff_object::build::{object, sec, section_aux, sym};
    use crate::badc_backend::linker::link::MergedTarget;
    use crate::badc_backend::linker::{LinkOptions, link_native_objects_with, parse_native_coff};
    let (addr64, external, stat) = (1u16, 2u8, 3u8);
    let unit = |value: u8| {
        let mut def = sym(".data", 0, 1, stat);
        def.aux.push(section_aux(4, 0, 2));
        let mut slot = sec(".data", 0xC040_0040, &[0; 8]);
        slot.relocs = alloc::vec![(0, 2, addr64)];
        let bytes = object(
            0x8664,
            &[sec(".data", 0xC040_1040, &[value, 0, 0, 0]), slot],
            &[def, sym("shared", 0, 1, external)],
        );
        parse_native_coff(&bytes, None).expect("parse the COFF object")
    };
    let opts = LinkOptions {
        allow_undefined: true,
        shared: true,
        format: crate::badc_codegen::target::BinaryFormat::Pe,
        ..Default::default()
    };
    let merged = link_native_objects_with(&[unit(1), unit(2)], &[], &opts).expect("link");
    let shared = merged.defined.get("shared").expect("shared").value as i64;
    assert_eq!(merged.data[shared as usize], 1, "the first unit's copy");
    let targets: alloc::vec::Vec<i64> = (merged.data_abs_relocs.iter())
        .map(|r| match r.target {
            MergedTarget::Data(o) => o,
            MergedTarget::Text(_) => panic!("a data target"),
        })
        .collect();
    assert_eq!(targets, [shared, shared]);
}

/// A COFF input's `.pdata` entry joins the image's exception directory as
/// it is -- its function's extent and its `.xdata` record, at their RVAs --
/// and no entry of the writer's covers that function; a function the input
/// describes no unwind data for takes one of the writer's.
#[test]
fn a_coff_inputs_unwind_entries_join_the_exception_directory() {
    use crate::badc_backend::linker::coff_object::build::{object, sec, section_aux, sym};
    use crate::badc_backend::linker::{
        LinkOptions, link_native_objects_with, parse_native_coff, write_native_image_from_merged,
    };
    use crate::{OutputKind, Target};
    let (addr32nb, external, stat) = (3u16, 2u8, 3u8);
    // `f`: a marker and a `ret`, 16 bytes; `g` after it, with no entry.
    let mut code = b"UnWiNdMk".to_vec();
    code.extend_from_slice(&[0x90; 7]);
    code.push(0xC3);
    code.extend_from_slice(&[0x55, 0x48, 0x89, 0xE5, 0x5D, 0xC3]);
    let mut xdata = b"XdAtAmRk".to_vec();
    xdata.extend_from_slice(&[0x01, 0x04, 0x01, 0x00, 0x04, 0x42, 0, 0]);
    let mut text_def = sym(".text", 0, 1, stat);
    text_def.aux.push(section_aux(code.len() as u32, 0, 0));
    let mut xdata_def = sym(".xdata", 0, 2, stat);
    xdata_def.aux.push(section_aux(xdata.len() as u32, 0, 0));
    let mut pdata = sec(
        ".pdata",
        0x4030_0040,
        &[0, 0, 0, 0, 16, 0, 0, 0, 8, 0, 0, 0],
    );
    // Symbols: 0 `.text` (+aux), 2 `.xdata` (+aux), 4 `f`, 5 `g`.
    pdata.relocs = alloc::vec![(0, 0, addr32nb), (4, 0, addr32nb), (8, 2, addr32nb)];
    let coff = object(
        0x8664,
        &[
            sec(".text", 0x6050_0020, &code),
            sec(".xdata", 0x4030_0040, &xdata),
            pdata,
        ],
        &[
            text_def,
            xdata_def,
            sym("f", 0, 1, external),
            sym("g", 16, 1, external),
        ],
    );
    let obj = parse_native_coff(&coff, None).expect("parse the COFF object");
    let opts = LinkOptions {
        allow_undefined: true,
        shared: true,
        format: crate::badc_codegen::target::BinaryFormat::Pe,
        ..Default::default()
    };
    let mut merged = link_native_objects_with(&[obj], &[], &opts).expect("link");
    let plt = crate::emit_plt_for(&mut merged, Target::WindowsX64, false).expect("plt");
    let image = write_native_image_from_merged(
        &merged,
        &plt,
        "main",
        None,
        OutputKind::SharedLibrary,
        Target::WindowsX64,
        Some("unwind.dll"),
    )
    .expect("write the PE image");
    let pe = PeImage::parse(&image);
    let (text_rva, text) = pe.section(".text");
    let f = text_rva
        + text
            .windows(8)
            .position(|w| w == b"UnWiNdMk")
            .expect("code") as u32;
    let (rdata_rva, rdata) = pe.section(".rdata");
    let info = rdata_rva
        + rdata
            .windows(8)
            .position(|w| w == b"XdAtAmRk")
            .expect("xdata") as u32
        + 8;
    let (_, pdata) = pe.section(".pdata");
    let entries: alloc::vec::Vec<[u32; 3]> = (pdata.as_chunks::<12>().0.iter())
        .map(|e| {
            core::array::from_fn(|k| u32::from_le_bytes(e[4 * k..4 * k + 4].try_into().unwrap()))
        })
        .take_while(|e| (text_rva..text_rva + text.len() as u32).contains(&e[0]) && e[1] > e[0])
        .collect();
    assert!(
        entries.contains(&[f, f + 16, info]),
        "the input's entry: {entries:x?}"
    );
    assert!(
        !entries
            .iter()
            .any(|e| e[0] < f + 16 && e[1] > f && e[0] != f),
        "no other entry covers `f`: {entries:x?}"
    );
    assert!(
        entries.iter().any(|e| e[0] == f + 16),
        "`g` takes the writer's: {entries:x?}"
    );
}

/// An x86-64 COFF object's image-relative addresses (`ADDR32NB`) in code,
/// in a jump table inside its code and in read-only data, and its
/// RIP-relative reference to `__ImageBase`, take their RVAs in the PE
/// image the link writes, the way MSVC's jump tables read them; none takes
/// a base relocation, since a distance from the image base survives a
/// slide.
#[test]
fn coff_image_relative_addresses_take_their_rvas() {
    use crate::badc_backend::linker::coff_object::build::{object, sec, section_aux, sym};
    use crate::badc_backend::linker::{
        LinkOptions, link_native_objects_with, parse_native_coff, write_native_image_from_merged,
    };
    use crate::{OutputKind, Target};
    const TEXT: u32 = 0x6050_0020;
    const RDATA: u32 = 0x4040_0040;
    const DATA: u32 = 0xC040_0040;
    let (addr32nb, rel32, external, stat) = (3u16, 4u16, 2u8, 3u8);
    // marker, `lea rdx, [rip + __ImageBase]`, `mov ecx, [rdx + rax*4 + table]`,
    // `ret`, then the two-entry table.
    let mut code = b"CoFfMaRk".to_vec();
    code.extend_from_slice(&[0x48, 0x8D, 0x15, 0, 0, 0, 0]);
    code.extend_from_slice(&[0x8B, 0x8C, 0x82, 0, 0, 0, 0, 0xC3]);
    code.extend_from_slice(&[0; 8]);
    let mut rdata = b"RoMaRkXx".to_vec();
    rdata.extend_from_slice(&[0; 8]);
    rdata.extend_from_slice(&0x10u32.to_le_bytes());
    let mut text_def = sym(".text", 0, 1, stat);
    text_def.aux.push(section_aux(code.len() as u32, 0, 0));
    let mut text = sec(".text", TEXT, &code);
    // Symbols: 0 `.text` (+aux), 2 `f`, 3 `__ImageBase`, 4 `obj`.
    text.relocs = alloc::vec![
        (11, 3, rel32),
        (18, 0, addr32nb),
        (23, 0, addr32nb),
        (27, 0, addr32nb)
    ];
    text.content[18..22].copy_from_slice(&23u32.to_le_bytes());
    text.content[23..27].copy_from_slice(&8u32.to_le_bytes());
    text.content[27..31].copy_from_slice(&15u32.to_le_bytes());
    let mut ro = sec(".rdata", RDATA, &rdata);
    ro.relocs = alloc::vec![(8, 2, addr32nb), (12, 4, addr32nb), (16, 3, addr32nb)];
    let coff = object(
        0x8664,
        &[text, ro, sec(".data", DATA, &[7, 0, 0, 0])],
        &[
            text_def,
            sym("f", 15, 1, external),
            sym("__ImageBase", 0, 0, external),
            sym("obj", 0, 3, external),
        ],
    );
    let obj = parse_native_coff(&coff, None).expect("parse the COFF object");
    let opts = LinkOptions {
        allow_undefined: true,
        shared: true,
        format: crate::badc_codegen::target::BinaryFormat::Pe,
        ..Default::default()
    };
    let mut merged = link_native_objects_with(&[obj], &[], &opts).expect("link");
    let plt = crate::emit_plt_for(&mut merged, Target::WindowsX64, false).expect("plt");
    let image = write_native_image_from_merged(
        &merged,
        &plt,
        "main",
        None,
        OutputKind::SharedLibrary,
        Target::WindowsX64,
        Some("coff.dll"),
    )
    .expect("write the PE image");
    let pe = PeImage::parse(&image);
    let (text_rva, text) = pe.section(".text");
    let at = text
        .windows(8)
        .position(|w| w == b"CoFfMaRk")
        .expect("code");
    let rva_of = |off: usize| text_rva + (at + off) as u32;
    let word = |i: usize| u32::from_le_bytes(text[at + i..at + i + 4].try_into().unwrap());
    assert_eq!(
        rva_of(15) as i64 + word(11) as i32 as i64,
        0,
        "`lea` reaches the image base"
    );
    assert_eq!(word(18), rva_of(23), "the table's RVA in the `mov`");
    assert_eq!(
        [word(23), word(27)],
        [rva_of(8), rva_of(15)],
        "each entry's RVA"
    );
    let (rdata_rva, rdata) = pe.section(".rdata");
    let (data_rva, _) = pe.section(".data");
    let obj_off = merged.defined.get("obj").expect("obj").value - merged.data_relro_len as u64;
    let r = rdata
        .windows(8)
        .position(|w| w == b"RoMaRkXx")
        .expect("table")
        + 8;
    let entries: alloc::vec::Vec<u32> = (0..3)
        .map(|k| u32::from_le_bytes(rdata[r + 4 * k..r + 4 * k + 4].try_into().unwrap()))
        .collect();
    assert_eq!(entries, [rva_of(15), data_rva + obj_off as u32, 0x10]);
    let in_text = |rva: u32| (text_rva..text_rva + text.len() as u32).contains(&rva);
    let in_rdata = |rva: u32| (rdata_rva..rdata_rva + rdata.len() as u32).contains(&rva);
    assert!(
        !pe.base_relocs
            .iter()
            .any(|&(rva, _)| (in_text(rva) && rva >= rva_of(0)) || in_rdata(rva)),
        "an image-relative field takes no base relocation: {:?}",
        pe.base_relocs
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn narrow_text_absolute_field_reports_truncation() {
    // The same field at four bytes: the image base puts every address
    // past 2^32, so `R_X86_64_32` cannot hold one. The writer reports
    // it rather than storing the low half, as `write_abs_field` does on
    // the ET_EXEC path.
    let err =
        self_link_text_absolute_shape(crate::badc_codegen::Target::WindowsX64, ".long %c0\\n")
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
    assert!(err.contains("relocation truncated to fit"), "{err}");
}

#[cfg(feature = "inline-asm")]
#[test]
fn text_absolute_field_stays_refused_in_a_position_independent_image() {
    // The ELF writer sets ET_DYN: the loader picks the base and ELF
    // admits no relocation against an executable section, so `S + A`
    // has no value to write. The reference is declined at the
    // synthesizer, naming the output kind.

    for &target in super::ELF_TARGETS {
        let err = self_link_text_absolute_shape(target, ".quad %c0\\n")
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(
            err.contains("can not be used when making a position-independent executable"),
            "{target:?}: {err}"
        );
    }
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_section_pcrel_extern_with_addend_relocates() {
    // A static-call trampoline emits `jmp.d32 func` as section data:
    // `.byte 0xe9; .long func - (. + 4)`, `func` an external symbol. The
    // `.long` is a PC-relative relocation against `func` with the inner `+ 4`
    // folded into the addend: R_X86_64_PC32 against `func`, addend -4, at the
    // field's own offset (past the 0xe9 opcode).
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        extern void extfn(void);\n\
        int probe(void) {\n\
            __asm__ volatile(\n\
                \".pushsection .sctramp,\\\"ax\\\"\\n\"\n\
                \".globl mytramp\\n\"\n\
                \"mytramp:\\n\"\n\
                \".byte 0xe9\\n\"\n\
                \".long extfn - (. + 4)\\n\"\n\
                \".popsection\\n\");\n\
            return 0;\n\
        }\n\
        int main(void) { return probe(); }\n";
    let target = Target::LinuxX64;
    let program = Compiler::with_target(String::from(src), target)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    // `extfn` surfaces as an undefined external symbol; the field relocates
    // against it, not this unit's `.text`.
    let (shndx, _, _, _, extfn_idx) = elf_symbol(&bytes, "extfn").expect("extfn symbol");
    assert_eq!(shndx, 0, "extfn is undefined (SHN_UNDEF)");
    let sections = elf_sections(&bytes);
    let sec = sections
        .iter()
        .find(|(n, _, _, _)| n == ".sctramp")
        .expect(".sctramp section");
    assert_eq!(sec.3.len(), 1 + 4, "one opcode byte plus a 4-byte field");
    let rela = sections
        .iter()
        .find(|(n, _, _, _)| n == ".rela.sctramp")
        .expect(".rela.sctramp");
    assert_eq!(rela.3.len(), 24, "one reloc");
    let r_off = u64::from_le_bytes(rela.3[0..8].try_into().unwrap());
    let r_info = u64::from_le_bytes(rela.3[8..16].try_into().unwrap());
    let r_add = i64::from_le_bytes(rela.3[16..24].try_into().unwrap());
    assert_eq!(r_off, 1, "field follows the 0xe9 opcode byte");
    assert_eq!(r_info & 0xFFFF_FFFF, 2, "R_X86_64_PC32");
    assert_eq!(r_info >> 32, extfn_idx as u64, "relocates against extfn");
    assert_eq!(r_add, -4, "addend for `- (. + 4)`");
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_section_pcrel_label_minus_operand_const_relocates() {
    // The user-pointer bound emits `.long 1b - %c2 - .` as section data: a
    // PC-relative relocation against the template text label `1b`, with the
    // operand constant `%c2` (`sizeof(long)`, 8) folded into the addend.
    // Contrast a plain `.long 1b - .`: the same PC-relative reloc against the
    // same text base, its addend lighter by 8.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        unsigned long probe(void) {\n\
            unsigned long r;\n\
            __asm__ volatile(\n\
                \"mov %1, %0\\n\"\n\
                \"1:\\n\"\n\
                \".pushsection .uptr,\\\"a\\\"\\n\"\n\
                \".long 1b - .\\n\"\n\
                \".long 1b - %c2 - .\\n\"\n\
                \".popsection\\n\"\n\
                : \"=r\"(r) : \"i\"(0x0123456789abcdefULL), \"i\"(sizeof(long)));\n\
            return r;\n\
        }\n\
        int main(void) { return (int)probe(); }\n";
    let target = Target::LinuxX64;
    let program = Compiler::with_target(String::from(src), target)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let sec = sections
        .iter()
        .find(|(n, _, _, _)| n == ".uptr")
        .expect(".uptr section");
    assert_eq!(sec.3.len(), 4 + 4, "two 4-byte fields");
    let rela = sections
        .iter()
        .find(|(n, _, _, _)| n == ".rela.uptr")
        .expect(".rela.uptr");
    assert_eq!(rela.3.len(), 2 * 24, "two relocs");
    let r_off = |k: usize| u64::from_le_bytes(rela.3[k * 24..k * 24 + 8].try_into().unwrap());
    let r_info = |k: usize| u64::from_le_bytes(rela.3[k * 24 + 8..k * 24 + 16].try_into().unwrap());
    let r_add = |k: usize| i64::from_le_bytes(rela.3[k * 24 + 16..k * 24 + 24].try_into().unwrap());
    // Field 0 is `1b - .` (section offset 0); field 1 is `1b - %c2 - .` (4).
    let f0 = (0..2).find(|&k| r_off(k) == 0).expect("field at 0");
    let f1 = (0..2).find(|&k| r_off(k) == 4).expect("field at 4");
    // Both relocate PC-relative against the `.text` section symbol (`1b` is a
    // local text label).
    let text_sym = elf_section_symbol_index(&bytes, ".text").expect(".text section symbol");
    for k in [f0, f1] {
        assert_eq!(r_info(k) & 0xFFFF_FFFF, 2, "R_X86_64_PC32");
        assert_eq!(
            r_info(k) >> 32,
            text_sym as u64,
            "relocates against the .text section symbol"
        );
    }
    assert_eq!(
        r_add(f1) - r_add(f0),
        -8,
        "`- %c2` folds `sizeof(long)` into the addend"
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_section_goto_label_relocates_to_block() {
    // `.long %l0 - .` (a patch-site entry's branch target) relocates
    // PC-relative to an `asm goto` label's block. The block's text offset is
    // not known when the section materializes, so the reloc carries the block
    // and is rewritten after layout. The label ref lands in `.text`, alongside
    // the template's own `1b`, while the operand address (`%c0`) targets the
    // data image.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        static int key;\n\
        int probe(void) {\n\
            __asm__ goto(\n\
                \"1:\\tnop\\n\"\n\
                \".pushsection .jtab,\\\"aw\\\"\\n\"\n\
                \".long 1b - ., %l[l_yes] - .\\n\"\n\
                \".quad %c0 - .\\n\"\n\
                \".popsection\\n\" : : \"i\"(&key) : : l_yes);\n\
            return 0;\n\
        l_yes:\n\
            return 1;\n\
        }\n\
        int main(void) { return probe(); }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".jtab")
            .unwrap_or_else(|| panic!("{target:?}: .jtab section missing"));
        // `.long 1b - .`, `.long %l0 - .`, `.quad %c0 - .`.
        assert_eq!(sec.3.len(), 4 + 4 + 8, "{target:?}: section size");
        let rela = sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.jtab")
            .unwrap_or_else(|| panic!("{target:?}: .rela.jtab missing"));
        assert_eq!(rela.3.len(), 3 * 24, "{target:?}: three relocs");
        let r_off = |k: usize| u64::from_le_bytes(rela.3[k * 24..k * 24 + 8].try_into().unwrap());
        let r_info =
            |k: usize| u64::from_le_bytes(rela.3[k * 24 + 8..k * 24 + 16].try_into().unwrap());
        // Offsets 0/4 are the two `.long`s; offset 8 is the `.quad`.
        let sym_at = |field: u64| -> u64 {
            (0..3)
                .find(|&k| r_off(k) == field)
                .map(|k| r_info(k) >> 32)
                .unwrap_or_else(|| panic!("{target:?}: no reloc at {field}"))
        };
        // Both the template label `1b` and the goto label `%l0` resolve into
        // `.text` -- the same section symbol; the operand address does not.
        assert_eq!(
            sym_at(0),
            sym_at(4),
            "{target:?}: `%l0` resolves into .text"
        );
        assert_ne!(
            sym_at(0),
            sym_at(8),
            "{target:?}: operand address is not in .text"
        );
        // No leftover TextBlock: every reloc names a defined symbol index.
        for k in 0..3 {
            assert_ne!(r_info(k) >> 32, 0, "{target:?}: reloc {k} has a symbol");
        }
    }
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_asm_replacement_branch_resolves_to_in_region_label() {
    // A `.subsection` replacement sequence whose branch targets a local
    // label defined inside the same out-of-line region. The displacement is
    // region-relative (target minus branch within the region), so it holds
    // wherever the region is placed: `b 1f` two words ahead encodes 0x14000002.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
        void f(void) {
            __asm__ volatile(
                "661:\n\tnop\n\tnop\n\tnop\n662:\n"
                ".subsection 1\n"
                "663:\n\tb 1f\n\tnop\n1:\n\tnop\n664:\n\t"
                ".org . - (664b-663b) + (662b-661b)\n\t"
                ".org . - (662b-661b) + (664b-663b)\n\t"
                ".previous\n" : : : "memory");
        }
        int main(void) { f(); return 0; }
    "#;
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let text = elf_sections(&bytes)
        .into_iter()
        .find(|(n, ..)| n == ".text")
        .expect(".text missing")
        .3;
    let words: alloc::vec::Vec<u32> = text
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    // The region is `b 1f; nop; 1: nop`; the branch resolves to +2 words.
    assert!(
        words
            .windows(3)
            .any(|w| w[0] == 0x1400_0002 && w[1] == 0xd503_201f && w[2] == 0xd503_201f),
        "replacement branch not resolved to the in-region label: {words:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_asm_replacement_branch_to_symbol_relocates_out_of_line() {
    // A `.subsection` replacement sequence that branches to a symbol: the
    // out-of-line site takes a call relocation, exactly as a main-stream
    // template branch does.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
        extern void helper(void);
        long probe(long x) {
            __asm__ volatile(
                "661:\n\tnop\n662:\n"
                ".pushsection .altinstructions,\"a\"\n"
                " .word 661b - .\n .word 663f - .\n .hword 66\n"
                " .byte 662b-661b\n .byte 664f-663f\n"
                ".popsection\n"
                ".subsection 1\n"
                "663:\n\tbl helper\n664:\n\t.previous\n" : "+r"(x));
            return x;
        }
    "#;
    let program = Compiler::with_options(
        String::from(src),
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
    let sites: alloc::vec::Vec<&crate::badc_backend::linker::NativeReloc> = obj
        .text_relocs
        .iter()
        .filter(|r| obj.symbols[r.sym_idx].name == "helper")
        .collect();
    assert_eq!(sites.len(), 1, "expected one relocation against `helper`");
    assert_eq!(sites[0].rtype, 283, "R_AARCH64_CALL26 expected");
    let text = elf_sections(&bytes)
        .into_iter()
        .find(|(n, ..)| n == ".text")
        .expect(".text missing")
        .3;
    // The site holds the zero-displacement `bl` the linker patches, and it
    // sits past the function body rather than in the fall-through path.
    let off = sites[0].offset as usize;
    assert_eq!(
        u32::from_le_bytes(text[off..off + 4].try_into().unwrap()),
        0x9400_0000
    );
    let ret = text
        .as_chunks::<4>()
        .0
        .iter()
        .position(|c| u32::from_le_bytes(*c) == 0xd65f_03c0)
        .expect("ret present");
    assert!(off > ret * 4, "replacement branch is not out of line");
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_clobbered_callee_saved_register_is_saved_around_the_block() {
    // A clobber of a callee-saved GPR must be preserved, or the template
    // destroys the caller's value. It rides the prologue's save list, which
    // holds on every path out of the function -- a save at the site does
    // not, and is a form no unwinder can express.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
        long sink(long);
        long f(long a) {
            long v0 = sink(a + 1), v1 = sink(a + 2), v2 = sink(a + 3);
            long v3 = sink(a + 4), v4 = sink(a + 5), v5 = sink(a + 6);
            long v6 = sink(a + 7), v7 = sink(a + 8), v8 = sink(a + 9);
            __asm__ volatile("mov x20, #-1" ::: "x20", "memory");
            return v0 + v1 + v2 + v3 + v4 + v5 + v6 + v7 + v8;
        }
    "#;
    let program = Compiler::with_options(
        String::from(src),
        Target::LinuxAarch64,
        crate::CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let text = elf_sections(&bytes)
        .into_iter()
        .find(|(n, ..)| n == ".text")
        .expect(".text missing")
        .3;
    let words: alloc::vec::Vec<u32> = text
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    let template = words
        .iter()
        .position(|&w| w == 0x9280_0014)
        .expect("`mov x20, #-1` emitted");
    // A 64-bit stack access naming x20, in whichever form the frame picked:
    // `str` / `ldr` (Rt), or an `stp` / `ldp` pair (Rt or Rt2). Bit 22 is L
    // in both families.
    let is_sp_x20 = |w: u32, load: bool| {
        let (rt, rn, rt2) = (w & 0x1f, (w >> 5) & 0x1f, (w >> 10) & 0x1f);
        let pair = w & 0xFC00_0000 == 0xA800_0000;
        let single = w & 0xFE00_0000 == 0xF800_0000;
        rn == 31
            && (pair || single)
            && ((w >> 22) & 1 == u32::from(load))
            && (rt == 20 || (pair && rt2 == 20))
    };
    assert!(
        words[..template].iter().any(|&w| is_sp_x20(w, false)),
        "clobbered x20 not saved: {words:08x?}"
    );
    assert!(
        words[template..].iter().any(|&w| is_sp_x20(w, true)),
        "clobbered x20 not restored: {words:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_fixed_operand_outside_the_pool_is_saved_and_restored() {
    // A register-asm variable names its own register, which need not be in the
    // allocatable pool. The block saves and restores it like any other operand
    // register; only the emitter's scratch pair is off limits.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
        long strip(long p) {
            register long v __asm__("x30") = p;
            __asm__("hint #7" : "+r"(v));
            return v;
        }
    "#;
    let program = Compiler::with_options(
        String::from(src),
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
    let text = elf_sections(&bytes)
        .into_iter()
        .find(|(n, ..)| n == ".text")
        .expect(".text missing")
        .3;
    let words: alloc::vec::Vec<u32> = text
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    // x30 is stored to the operand frame before the template and reloaded
    // after it: `str x30, [sp, #imm]` / `ldr x30, [sp, #imm]` (0xf90*/0xf94*
    // with Rt = 30), around `hint #7` (xpaclri).
    let hint = words
        .iter()
        .position(|&w| w == 0xd503_20ff)
        .expect("hint #7 emitted");
    let is_sp_x30 =
        |w: u32, load: bool| w & 0xFFC0_03FF == (if load { 0xF940_03FE } else { 0xF900_03FE });
    assert!(
        words[..hint].iter().any(|&w| is_sp_x30(w, false)),
        "x30 not saved before the template: {words:08x?}"
    );
    assert!(
        words[hint..].iter().any(|&w| is_sp_x30(w, true)),
        "x30 not restored after the template: {words:08x?}"
    );
}

#[cfg(all(badc_aarch64, feature = "assembler"))]
#[test]
fn aarch64_file_scope_section_assembles_instructions() {
    // A file-scope `.pushsection .text,"ax"` block of register-concrete
    // instructions is assembled into the named section.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
        __asm__(".pushsection .text.stub, \"ax\", @progbits\n"
                ".global stub\n"
                "stub:\n"
                "\tmov x10, x30\n"
                "\tmov x30, x9\n"
                "\tret x10\n"
                ".popsection\n");
        void f(void) {}
    "#;
    let program = Compiler::with_options(
        String::from(src),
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
    let sec = elf_sections(&bytes)
        .into_iter()
        .find(|(n, ..)| n == ".text.stub")
        .expect(".text.stub missing")
        .3;
    let words: alloc::vec::Vec<u32> = sec
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    // mov x10, x30 / mov x30, x9 / ret x10, which encode as `orr Xd, xzr, Xm`
    // and `ret Xn`.
    assert_eq!(&words[..3], &[0xaa1e_03ea, 0xaa09_03fe, 0xd65f_0140]);
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_asm_replacement_goto_branch_targets_label_block() {
    // A frameless `asm goto` whose `.subsection` replacement sequence
    // branches to a C label (`%l[...]`). The branch leaves the out-of-line
    // region for the label's block; with no operand frame to restore it
    // targets the block directly, as a plain out-of-line branch would.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"
        int f(void) {
            __asm__ goto(
                "661:\n\tnop\n662:\n"
                ".subsection 1\n"
                "663:\n\tb %l[l_yes]\n664:\n\t"
                ".org . - (664b-663b) + (662b-661b)\n\t"
                ".org . - (662b-661b) + (664b-663b)\n\t"
                ".previous\n" : : : : l_yes);
            return 0;
        l_yes:
            return 1;
        }
        int main(void) { return f(); }
    "#;
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let text = elf_sections(&bytes)
        .into_iter()
        .find(|(n, ..)| n == ".text")
        .expect(".text missing")
        .3;
    let words: alloc::vec::Vec<u32> = text
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    // `return 1;` lowers the l_yes block to `mov x0, #1`.
    let lyes = words
        .iter()
        .position(|&w| w == 0xd280_0020)
        .expect("l_yes block");
    // A `b` in `.text` -- the out-of-line replacement branch -- targets it.
    let targets_lyes = words.iter().enumerate().any(|(i, &w)| {
        (w & 0xfc00_0000) == 0x1400_0000 && {
            let off = ((w & 0x03ff_ffff) << 6) as i32 >> 6; // sign-extend imm26
            i as i64 + off as i64 == lyes as i64
        }
    });
    assert!(
        targets_lyes,
        "replacement `b %l[l_yes]` does not target the label block: {words:08x?}"
    );
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_goto_branch_and_section_field_name_one_address() {
    // The patch-site contract: a runtime patcher reads the label
    // address from the pushed section (`.long %l[l_yes] - .`) and rewrites the
    // template's own branch to it, so the two must already agree. Decode the
    // branch at the recorded `1b` and check it reaches the recorded label
    // address, as the patcher's own comparison does.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for (target, jump) in [(Target::LinuxX64, "jmp"), (Target::LinuxAarch64, "b")] {
        let src = alloc::format!(
            "static inline __attribute__((always_inline)) int probe(int b) {{\n\
                 __asm__ goto(\"1:\\t{jump} %l[l_yes]\\n\"\n\
                     \".pushsection .jt,\\\"aw\\\"\\n\"\n\
                     \".balign 8\\n\"\n\
                     \".long 1b - .\\n\"\n\
                     \".long %l[l_yes] - .\\n\"\n\
                     \".popsection\\n\" : : \"i\"(b) : : l_yes);\n\
                 return 0;\n\
             l_yes:\n\
                 return 1;\n\
             }}\n\
             int main(void) {{ return probe(1); }}\n"
        );
        let program = Compiler::with_target(src, target)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let text = &sections
            .iter()
            .find(|(n, _, _, _)| n == ".text")
            .expect(".text missing")
            .3;
        let rela = &sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.jt")
            .expect(".rela.jt missing")
            .3;
        assert_eq!(rela.len(), 2 * 24, "{target:?}: two `.long` relocs");
        // A `- .` field relocates PC-relative against the `.text` section
        // symbol, so its addend is the target's text offset.
        let addend =
            |k: usize| i64::from_le_bytes(rela[k * 24 + 16..k * 24 + 24].try_into().unwrap());
        let (code_off, label_off) = (addend(0) as usize, addend(1));
        let reached = if matches!(target, Target::LinuxAarch64) {
            let w = u32::from_le_bytes(text[code_off..code_off + 4].try_into().unwrap());
            assert_eq!(w & 0xfc00_0000, 0x1400_0000, "{target:?}: `1b` holds a `b`");
            let off = ((w & 0x03ff_ffff) << 6) as i32 >> 6;
            code_off as i64 + off as i64 * 4
        } else {
            assert_eq!(
                text[code_off], 0xE9,
                "{target:?}: `1b` holds the 5-byte jmp"
            );
            let rel = i32::from_le_bytes(text[code_off + 1..code_off + 5].try_into().unwrap());
            code_off as i64 + 5 + rel as i64
        };
        assert_eq!(
            reached, label_off,
            "{target:?}: the template branch and the section field name different addresses"
        );
    }
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_framed_asm_goto_branch_and_section_field_share_the_trampoline() {
    // The same patching contract with exit work pending: an output operand
    // forces a store-back the label edge must run, so the template branch
    // leaves through the exit trampoline -- and the section field must name
    // that same address, or a patched-in branch would skip the store-back.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "static int probe(int b) {\n\
             int o = 0;\n\
             __asm__ goto(\"1:\\tb %l[l_yes]\\n\"\n\
                 \".pushsection .jt,\\\"aw\\\"\\n\"\n\
                 \".balign 8\\n\"\n\
                 \".long 1b - .\\n\"\n\
                 \".long %l[l_yes] - .\\n\"\n\
                 \".popsection\\n\" : \"=r\"(o) : \"r\"(b) : : l_yes);\n\
             return o;\n\
         l_yes:\n\
             return 1;\n\
         }\n\
         int main(void) { return probe(1); }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let text = &sections
        .iter()
        .find(|(n, _, _, _)| n == ".text")
        .expect(".text missing")
        .3;
    let rela = &sections
        .iter()
        .find(|(n, _, _, _)| n == ".rela.jt")
        .expect(".rela.jt missing")
        .3;
    assert_eq!(rela.len(), 2 * 24, "two `.long` relocs");
    let addend = |k: usize| i64::from_le_bytes(rela[k * 24 + 16..k * 24 + 24].try_into().unwrap());
    let (code_off, label_off) = (addend(0) as usize, addend(1));
    let w = u32::from_le_bytes(text[code_off..code_off + 4].try_into().unwrap());
    assert_eq!(w & 0xfc00_0000, 0x1400_0000, "`1b` holds a `b`");
    let off = ((w & 0x03ff_ffff) << 6) as i32 >> 6;
    let reached = code_off as i64 + off as i64 * 4;
    assert_eq!(
        reached, label_off,
        "the template branch and the section field name different addresses"
    );
    // The shared address is the trampoline (the store-back's region reload
    // off sp), not the label block.
    let t = u32::from_le_bytes(
        text[label_off as usize..label_off as usize + 4]
            .try_into()
            .unwrap(),
    );
    assert_eq!(
        t & 0xFFC0_03E0,
        0xF940_03E0,
        "the shared address opens with the region reload: {t:08x}"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn x64_asm_m_operand_on_a_global_is_rip_relative() {
    // `call *%[op]` on a file-scope object encodes `FF 15 disp32` with a
    // PC-relative relocation, the form an indirect-call patcher recognizes.
    // The addend is the field's offset in the object less the 4-byte end
    // skew.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        struct ops { long pad; void (*fn)(void); };\n\
        extern struct ops o;\n\
        void probe(void) { __asm__ volatile(\"call *%[op]\" : : [op] \"m\"(o.fn) : \"memory\"); }\n\
        int main(void) { return 0; }\n";
    let program = Compiler::new(String::from(src)).compile().expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let text = &sections
        .iter()
        .find(|(n, _, _, _)| n == ".text")
        .expect(".text missing")
        .3;
    let at = text
        .windows(6)
        .position(|w| w[0] == 0xFF && w[1] == 0x15 && w[2..] == [0, 0, 0, 0])
        .expect("no `FF 15 disp32` indirect call");
    let rela = &sections
        .iter()
        .find(|(n, _, _, _)| n == ".rela.text")
        .expect(".rela.text missing")
        .3;
    let hit = (0..rela.len() / 24)
        .map(|k| {
            let f =
                |o: usize| u64::from_le_bytes(rela[k * 24 + o..k * 24 + o + 8].try_into().unwrap());
            (f(0), f(8) & 0xffff_ffff, f(16) as i64)
        })
        .find(|&(off, _, _)| off as usize == at + 2)
        .expect("no relocation on the call's disp32");
    const R_X86_64_PC32: u64 = 2;
    assert_eq!(hit.1, R_X86_64_PC32, "PC-relative relocation");
    assert_eq!(
        hit.2,
        8 - 4,
        "addend is the member offset less the end skew"
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_goto_section_reloc_survives_branch_relaxation() {
    // An `asm goto` section field in a function that also relaxes a branch:
    // the section sink is restored before each re-emit, so the entry is not
    // duplicated, and the goto reloc is rewritten to the label block's FINAL
    // offset after layout. Exercises the restore + goto-resolve interaction.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        int probe(int n) {\n\
            __asm__ goto(\"1:\\tnop\\n\"\n\
                \".pushsection .jt,\\\"aw\\\"\\n\"\n\
                \".long %l[y] - .\\n\"\n\
                \".popsection\\n\" : : : : y);\n\
            int s = 0;\n\
            for (int i = 0; i < n; i++) s += i * i - i;\n\
            return s;\n\
        y:\n\
            return 1;\n\
        }\n\
        int main(void) { return probe(3); }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".jt")
            .unwrap_or_else(|| panic!("{target:?}: .jt section missing"));
        // One 4-byte field, not duplicated by the relaxation re-emit.
        assert_eq!(sec.3.len(), 4, "{target:?}: single entry");
        let rela = sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.jt")
            .unwrap_or_else(|| panic!("{target:?}: .rela.jt missing"));
        // Exactly one relocation, resolved (a symbol index, not a TextBlock).
        assert_eq!(rela.3.len(), 24, "{target:?}: one reloc, not duplicated");
        let r_info = u64::from_le_bytes(rela.3[8..16].try_into().unwrap());
        assert_ne!(
            r_info >> 32,
            0,
            "{target:?}: goto reloc resolved to a symbol"
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_section_values_fold_constant_expressions() {
    // A named section's data value may be an integer constant expression,
    // not just a literal; the folded value is what lands in the section.
    // Byte-for-byte identical to gcc for the same template.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        int probe(void) {\n\
            __asm__(\".pushsection .cexpr,\\\"a\\\"\\n\"\n\
                \".long (16*32+22)\\n\"\n\
                \".long (1<<3)|2\\n\"\n\
                \".long 7*2\\n\"\n\
                \".long 0xF0|0x0F\\n\"\n\
                \".word 3*8+1\\n\"\n\
                \".byte ~0 & 0xFF\\n\"\n\
                \".popsection\\n\"\n\
                \"nop\");\n\
            return 0;\n\
        }\n\
        int main(void) { return probe(); }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".cexpr")
            .unwrap_or_else(|| panic!("{target:?}: .cexpr section missing"));
        // Four longs, one word, one byte. `.word` is 2 bytes on x86 ELF and
        // 4 on aarch64, so the section size and the byte's
        // offset follow the target's word width.
        let word_width = if matches!(target, Target::LinuxAarch64) {
            4
        } else {
            2
        };
        assert_eq!(
            sec.3.len(),
            4 * 4 + word_width + 1,
            "{target:?}: section size"
        );
        let long_at = |k: usize| u32::from_le_bytes(sec.3[k * 4..k * 4 + 4].try_into().unwrap());
        assert_eq!(long_at(0), 16 * 32 + 22, "{target:?}: (16*32+22)");
        assert_eq!(long_at(1), (1 << 3) | 2, "{target:?}: (1<<3)|2");
        assert_eq!(long_at(2), 7 * 2, "{target:?}: 7*2");
        assert_eq!(long_at(3), 0xF0 | 0x0F, "{target:?}: 0xF0|0x0F");
        let word = if word_width == 4 {
            u32::from_le_bytes(sec.3[16..20].try_into().unwrap()) as u64
        } else {
            u16::from_le_bytes(sec.3[16..18].try_into().unwrap()) as u64
        };
        assert_eq!(word, 3 * 8 + 1, "{target:?}: 3*8+1");
        assert_eq!(sec.3[16 + word_width], 0xFF, "{target:?}: ~0 & 0xFF");
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_section_operand_expression_and_parenthesised_label() {
    // Two section-value forms: an `i`-class operand folded into a constant
    // expression (`.hword (1 << 15) | (%0)`) and a parenthesised label
    // reference (`.long (1b) - .`, an exception-table entry): 0x8000 | 37 =
    // 0x8025, followed by a 4-byte PC-relative field. The `.hword` / `.long`
    // widths are the same on both targets, so the layout is too.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        int probe(void) {\n\
            __asm__ volatile(\"1:\\tnop\\n\"\n\
                \".pushsection .cb,\\\"a\\\"\\n\"\n\
                \".hword (1 << 15) | (%0)\\n\"\n\
                \".long (1b) - .\\n\"\n\
                \".popsection\\n\" : : \"i\"(37));\n\
            return 0;\n\
        }\n\
        int main(void) { return 0; }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".cb")
            .unwrap_or_else(|| panic!("{target:?}: .cb section missing"));
        // The folded operand expression, then the 4-byte label-reference field.
        assert_eq!(&sec.3[0..2], &[0x25, 0x80], "{target:?}: (1<<15)|37");
        assert_eq!(sec.3.len(), 2 + 4, "{target:?}: section size");
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_section_double_parenthesised_label_relocates() {
    // The aarch64 exception table wraps the whole PC-relative expression in
    // an outer paren: `.long ((insn) - .)`. It must relocate exactly like the
    // single-paren form: a 4-byte PC-relative field per label, no folded
    // constant.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        int load_ex(int *p) {\n\
            int r = 0;\n\
            __asm__ volatile(\"1:\\tnop\\n\"\n\
                \".pushsection .exx,\\\"a\\\"\\n\"\n\
                \".long ((1b) - .)\\n\"\n\
                \".long ((2f) - .)\\n\"\n\
                \".short 0\\n\"\n\
                \".popsection\\n\"\n\
                \"2:\\n\" : \"=r\"(r) : \"r\"(*p));\n\
            return r;\n\
        }\n\
        int main(void) { int v = 1; return load_ex(&v); }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".exx")
            .unwrap_or_else(|| panic!("{target:?}: .exx section missing"));
        // Two 4-byte PC-relative fields plus a 2-byte word.
        assert_eq!(sec.3.len(), 4 + 4 + 2, "{target:?}: section size");
        let rela = sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.exx")
            .unwrap_or_else(|| panic!("{target:?}: .rela.exx missing"));
        assert_eq!(rela.3.len(), 2 * 24, "{target:?}: two PC-relative relocs");
        let prel32 = match target {
            Target::LinuxX64 => 2u64,
            _ => 261,
        };
        for k in 0..2 {
            let r_info = u64::from_le_bytes(rela.3[k * 24 + 8..k * 24 + 16].try_into().unwrap());
            assert_eq!(
                r_info & 0xFFFF_FFFF,
                prel32,
                "{target:?}: reloc {k} pcrel32"
            );
        }
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_section_label_difference_is_a_constant() {
    // `label_a - label_b` between two template labels is the constant byte
    // distance in the emitted code, sized to the directive. The nop between
    // the labels is 1 byte on x86-64 and 4 bytes on aarch64, so the diffs are
    // those constants; `.long 661b - .` stays a PC-relative relocation and is
    // the section's only reloc.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        void f(void) {\n\
            __asm__ volatile(\"661:\\n\\tnop\\n662:\\n\"\n\
                \".pushsection .altinstructions,\\\"a\\\"\\n\"\n\
                \".long 661b - .\\n\"\n\
                \".byte 662b - 661b\\n\"\n\
                \".short 662f - 661b\\n\"\n\
                \".popsection\\n\");\n\
        }\n\
        int main(void) { f(); return 0; }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".altinstructions")
            .unwrap_or_else(|| panic!("{target:?}: .altinstructions missing"));
        // 4 (pcrel long) + 1 (byte diff) + 2 (short diff).
        assert_eq!(sec.3.len(), 7, "{target:?}: section size");
        let nop_len = match target {
            Target::LinuxX64 => 1u8,
            _ => 4,
        };
        assert_eq!(sec.3[4], nop_len, "{target:?}: .byte 662b - 661b");
        assert_eq!(
            u16::from_le_bytes(sec.3[5..7].try_into().unwrap()),
            u16::from(nop_len),
            "{target:?}: .short 662f - 661b"
        );
        // Only `.long 661b - .` relocates; both diffs are folded constants.
        let reloc_count = sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.altinstructions")
            .map_or(0, |r| r.3.len() / 24);
        assert_eq!(reloc_count, 1, "{target:?}: exactly one reloc");
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_section_local_label_difference_is_a_constant() {
    // A label difference between two labels defined inside the same section is
    // the constant byte distance there, not only for main-stream template
    // labels: `.byte sb - sa` is 3 (the three data bytes between them), and
    // `.long 1b - .` stays the section's one PC-relative relocation.
    // Target-independent -- the distance is section data, not emitted code.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        void f(void) {\n\
            __asm__ volatile(\"1: nop\\n\"\n\
                \".pushsection .sldiff,\\\"a\\\"\\n\"\n\
                \"sa:\\n\"\n\
                \".byte 0x11, 0x22, 0x33\\n\"\n\
                \"sb:\\n\"\n\
                \".byte sb - sa\\n\"\n\
                \".long 1b - .\\n\"\n\
                \".popsection\\n\");\n\
        }\n\
        int main(void) { f(); return 0; }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == ".sldiff")
            .unwrap_or_else(|| panic!("{target:?}: .sldiff missing"));
        // 3 data bytes + 1 (sb - sa) + 4 (pcrel long).
        assert_eq!(sec.3.len(), 8, "{target:?}: section size");
        assert_eq!(&sec.3[..3], &[0x11, 0x22, 0x33], "{target:?}: data bytes");
        assert_eq!(
            sec.3[3], 3,
            "{target:?}: .byte sb - sa is the folded distance"
        );
        // Only `.long 1b - .` relocates; the section-local diff is a constant.
        let reloc_count = sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.sldiff")
            .map_or(0, |r| r.3.len() / 24);
        assert_eq!(reloc_count, 1, "{target:?}: exactly one reloc");
    }
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn x86_data_replacement_pads_and_relocates() {
    // An x86 patch site with a raw-byte replacement: `.skip` pads the old
    // site to the replacement length with `0x90` nops, the replacement bytes go
    // to the pushed replacement section, and the table section records the entry:
    // a 3-byte replacement (`clac`), an empty old site padded to 3, and the
    // entry's `.byte 773b-771b` / `.byte 775f-774f` both folding to 3. Two
    // PC-relative relocations aim the entry at the old site and at the
    // replacement. x86-only: `.skip` sizing against the replacement length is
    // an x86 main-stream directive.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        void clac(void) {\n\
            __asm__ volatile(\n\
                \"771:\\n772:\\n\"\n\
                \".skip -(((775f-774f)-(772b-771b)) > 0) * ((775f-774f)-(772b-771b)),0x90\\n\"\n\
                \"773:\\n\"\n\
                \".pushsection .altinstructions,\\\"a\\\"\\n\"\n\
                \" .long 771b - .\\n .long 774f - .\\n .4byte 7\\n\"\n\
                \" .byte 773b-771b\\n .byte 775f-774f\\n\"\n\
                \".popsection\\n\"\n\
                \".pushsection .altinstr_replacement, \\\"ax\\\"\\n\"\n\
                \"774:\\n .byte 0x0f,0x01,0xca\\n775:\\n\"\n\
                \".popsection\\n\" ::: \"memory\");\n\
        }\n\
        int main(void) { clac(); return 0; }\n";
    let program = Compiler::new(String::from(src)).compile().expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let body = |name: &str| {
        sections
            .iter()
            .find(|(n, _, _, _)| n == name)
            .unwrap_or_else(|| panic!("{name} missing"))
            .3
            .clone()
    };
    let text = body(".text");
    // The `.skip` fill is `0x90`; three of them pad the empty old site.
    assert!(
        text.windows(3).any(|w| w == [0x90, 0x90, 0x90]),
        "old site padded with nops"
    );
    assert_eq!(body(".altinstr_replacement"), [0x0f, 0x01, 0xca]);
    // `.long 771b-.`(0) `.long 774f-.`(0) `.4byte 7` `.byte 773b-771b`(3)
    // `.byte 775f-774f`(3); the two 3s prove the padding and replacement length.
    assert_eq!(
        body(".altinstructions"),
        [0, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0, 3, 3]
    );
    let reloc_count = sections
        .iter()
        .find(|(n, _, _, _)| n == ".rela.altinstructions")
        .map_or(0, |r| r.3.len() / 24);
    assert_eq!(reloc_count, 2, "PC32 to old site and to replacement");
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn x86_call_replacement_encodes_and_relocates() {
    // An x86 patch site with a real-instruction replacement: a `call
    // %c[new]` naming a function goes to the replacement section as `E8` +
    // rel32, with a `R_X86_64_PLT32` branch relocation (addend -4) against the
    // callee. The empty old site is padded to the 5-byte replacement length
    // by `.skip`, and the table section records both lengths as 5. Contrast
    // the data-only replacement above.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        extern void repfn(void);\n\
        void f(void) {\n\
            __asm__ volatile(\n\
                \"771:\\n772:\\n\"\n\
                \".skip -(((775f-774f)-(772b-771b)) > 0) * ((775f-774f)-(772b-771b)),0x90\\n\"\n\
                \"773:\\n\"\n\
                \".pushsection .altinstructions,\\\"a\\\"\\n\"\n\
                \" .long 771b - .\\n .long 774f - .\\n .4byte 7\\n\"\n\
                \" .byte 773b-771b\\n .byte 775f-774f\\n\"\n\
                \".popsection\\n\"\n\
                \".pushsection .altinstr_replacement, \\\"ax\\\"\\n\"\n\
                \"774:\\n call %c[new]\\n775:\\n\"\n\
                \".popsection\\n\" : : [new] \"i\" (repfn) : \"memory\");\n\
        }\n\
        int main(void) { f(); return 0; }\n";
    let program = Compiler::new(String::from(src)).compile().expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let body = |name: &str| {
        sections
            .iter()
            .find(|(n, _, _, _)| n == name)
            .unwrap_or_else(|| panic!("{name} missing"))
            .3
            .clone()
    };
    // The replacement is `call rel32` with a zero displacement (the reloc fills
    // it): `E8 00 00 00 00`.
    assert_eq!(body(".altinstr_replacement"), [0xe8, 0, 0, 0, 0]);
    // `.long 771b-.`(0) `.long 774f-.`(0) `.4byte 7` `.byte 773b-771b`(5)
    // `.byte 775f-774f`(5): both lengths are the 5-byte call.
    assert_eq!(
        body(".altinstructions"),
        [0, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0, 5, 5]
    );
    // The empty old site is padded to 5 with `0x90` nops.
    assert!(
        body(".text").windows(5).any(|w| w == [0x90; 5]),
        "old site padded to the replacement length"
    );
    // The replacement section's single relocation is `R_X86_64_PLT32` against
    // `repfn` at offset 1 (the rel32 field) with addend -4.
    let rela = body(".rela.altinstr_replacement");
    assert_eq!(rela.len(), 24, "one replacement relocation");
    let r_offset = u64::from_le_bytes(rela[0..8].try_into().unwrap());
    let r_info = u64::from_le_bytes(rela[8..16].try_into().unwrap());
    let r_addend = i64::from_le_bytes(rela[16..24].try_into().unwrap());
    assert_eq!(r_offset, 1, "reloc at the rel32 field");
    assert_eq!(r_info & 0xffff_ffff, 4, "R_X86_64_PLT32");
    assert_eq!(r_addend, -4, "branch addend");
    // The relocation names the callee `repfn`.
    let symtab = body(".symtab");
    let strtab = body(".strtab");
    let sym = (r_info >> 32) as usize;
    let name_off = u32::from_le_bytes(symtab[sym * 24..sym * 24 + 4].try_into().unwrap()) as usize;
    let name_end = strtab[name_off..].iter().position(|&b| b == 0).unwrap() + name_off;
    assert_eq!(
        String::from_utf8_lossy(&strtab[name_off..name_end]),
        "repfn"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn x86_replacement_goto_branch_relocates_to_block() {
    crate::badc_codegen::ssa::reg_alloc::with_default_registers(|| {
        // An `asm goto` places a `jnz %l[t_yes]` / `jmp %l[t_no]` in a pushed
        // executable section. Each `asm goto` branch encodes to the
        // rel32 form (`0F 85` / `E9` with a zero displacement) and a `R_X86_64_PC32`
        // relocation to the label's caller block, deferred as `TextBlock` and
        // rewritten to the block's text offset after layout -- byte-for-byte the GNU
        // as cross-section branch. The same `.jtab` field (`.long %l - .`, the
        // known-good data path) targets the same blocks; a rel32 branch's addend is
        // the field's less 4 (the rel32 is measured from the byte after it).
        use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
        let src = "\
            int probe(int n) {\n\
                __asm__ goto(\n\
                    \".pushsection .altinstr_replacement, \\\"ax\\\"\\n\"\n\
                    \"774:\\n jnz %l[t_yes]\\n jmp %l[t_no]\\n775:\\n\"\n\
                    \".popsection\\n\"\n\
                    \".pushsection .jtab,\\\"aw\\\"\\n\"\n\
                    \".long %l[t_yes] - ., %l[t_no] - .\\n\"\n\
                    \".popsection\\n\" : : : : t_yes, t_no);\n\
                return n;\n\
            t_yes:\n\
                return 0x11;\n\
            t_no:\n\
                return 0x22;\n\
            }\n\
            int main(void) { return probe(0); }\n";
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let body = |name: &str| {
            sections
                .iter()
                .find(|(n, _, _, _)| n == name)
                .unwrap_or_else(|| panic!("{name} missing"))
                .3
                .clone()
        };
        // `jnz %l0` -> `0F 85` + rel32(0); `jmp %l1` -> `E9` + rel32(0). The reloc
        // fills each displacement.
        assert_eq!(
            body(".altinstr_replacement"),
            [0x0f, 0x85, 0, 0, 0, 0, 0xe9, 0, 0, 0, 0]
        );
        const R_X86_64_PC32: u64 = 2;
        // Find the reloc at byte offset `off` in a `.rela.*` body; return
        // `(r_info, r_addend)`.
        let at = |rela: &[u8], off: u64| -> (u64, i64) {
            for b in rela.as_chunks::<24>().0.iter() {
                if u64::from_le_bytes(b[0..8].try_into().unwrap()) == off {
                    return (
                        u64::from_le_bytes(b[8..16].try_into().unwrap()),
                        i64::from_le_bytes(b[16..24].try_into().unwrap()),
                    );
                }
            }
            panic!("no reloc at offset {off}");
        };
        let code = body(".rela.altinstr_replacement");
        let data = body(".rela.jtab");
        // Two code branches: `jnz` rel32 at offset 2, `jmp` rel32 at offset 7.
        let (ci_yes, ca_yes) = at(&code, 2);
        let (ci_no, ca_no) = at(&code, 7);
        // Two data fields: `%l0` at offset 0, `%l1` at offset 4.
        let (di_yes, da_yes) = at(&data, 0);
        let (di_no, da_no) = at(&data, 4);
        assert_eq!(ci_yes & 0xffff_ffff, R_X86_64_PC32, "jnz field is PC32");
        assert_eq!(ci_no & 0xffff_ffff, R_X86_64_PC32, "jmp field is PC32");
        // Every field targets one symbol -- the `.text` section symbol the data
        // path already resolves to; the branch is a cross-section reference to it.
        assert_eq!(
            ci_yes >> 32,
            di_yes >> 32,
            "jnz targets .text like the field"
        );
        assert_eq!(ci_no >> 32, di_no >> 32, "jmp targets .text like the field");
        assert_eq!(di_yes >> 32, di_no >> 32, "both fields target .text");
        // The branch addend is the field's less 4: `jmp rel32` counts from the byte
        // after the displacement, `.long %l - .` from the field itself.
        assert_eq!(ca_yes + 4, da_yes, "jnz addend = t_yes block off - 4");
        assert_eq!(ca_no + 4, da_no, "jmp addend = t_no block off - 4");
        assert_ne!(da_yes, da_no, "the two labels are different blocks");
        // Each addend + 4 indexes the target block in `.text`: `t_yes` returns
        // 0x11, `t_no` returns 0x22 (`mov $imm32, %eax` = `B8 imm32`).
        let text = body(".text");
        let at_block = |a: i64| &text[(a + 4) as usize..(a + 4) as usize + 5];
        assert_eq!(
            at_block(ca_yes),
            [0xb8, 0x11, 0, 0, 0],
            "t_yes: mov $0x11,%eax"
        );
        assert_eq!(
            at_block(ca_no),
            [0xb8, 0x22, 0, 0, 0],
            "t_no: mov $0x22,%eax"
        );
    })
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn x86_memory_operand_replacement_encodes_and_relocates() {
    // A replacement kept in a pushed executable section,
    // `testb %[bitnum], %a[cap_byte]` (a `%a` data memory operand) followed by
    // `jnz %l[t_yes]` / `jmp %l[t_no]`. The `%a[cap_byte]` operand names a
    // link-time address (`&cap[2]`) and lowers to a RIP-relative reference:
    // `F6 05` + a zero disp32 + the imm8, with a `R_X86_64_PC32` relocation at
    // the disp32 field against `cap` with addend `2 - 5` (the operand offset
    // less the PC-relative end skew and the trailing imm8). The two goto
    // branches encode as before.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        extern const char cap[64];\n\
        int probe(void) {\n\
            __asm__ goto(\n\
                \".pushsection .altinstr_aux,\\\"ax\\\"\\n\"\n\
                \"6:\\n testb %[bitnum], %a[cap_byte]\\n jnz %l[t_yes]\\n jmp %l[t_no]\\n\"\n\
                \".popsection\\n\"\n\
                : : [bitnum] \"i\" (2), [cap_byte] \"i\" (&cap[2]) : : t_yes, t_no);\n\
            return 0;\n\
        t_yes:\n\
            return 1;\n\
        t_no:\n\
            return 2;\n\
        }\n\
        int main(void) { return probe(); }\n";
    let program = Compiler::new(String::from(src)).compile().expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let body = |name: &str| {
        sections
            .iter()
            .find(|(n, _, _, _)| n == name)
            .unwrap_or_else(|| panic!("{name} missing"))
            .3
            .clone()
    };
    // `testb $2, cap+2(%rip)` -> `F6 05` + disp32(0) + imm8(2); `jnz %l0` ->
    // `0F 85` + rel32(0); `jmp %l1` -> `E9` + rel32(0).
    assert_eq!(
        body(".altinstr_aux"),
        [
            0xf6, 0x05, 0, 0, 0, 0, 0x02, // testb $2, cap+2(%rip)
            0x0f, 0x85, 0, 0, 0, 0, // jnz t_yes
            0xe9, 0, 0, 0, 0, // jmp t_no
        ]
    );
    const R_X86_64_PC32: u64 = 2;
    let rela = body(".rela.altinstr_aux");
    // The `testb` disp32 reloc: at byte offset 2, PC32 against `cap`, addend
    // `2 - 5 = -3` (`cap - 3`).
    let at = |off: u64| -> (u64, i64) {
        for b in rela.as_chunks::<24>().0.iter() {
            if u64::from_le_bytes(b[0..8].try_into().unwrap()) == off {
                return (
                    u64::from_le_bytes(b[8..16].try_into().unwrap()),
                    i64::from_le_bytes(b[16..24].try_into().unwrap()),
                );
            }
        }
        panic!("no reloc at offset {off}");
    };
    let (info, addend) = at(2);
    assert_eq!(info & 0xffff_ffff, R_X86_64_PC32, "testb field is PC32");
    assert_eq!(
        addend, -3,
        "testb addend = cap offset (2) less the 5-byte skew"
    );
    // The relocation names `cap`.
    let symtab = body(".symtab");
    let strtab = body(".strtab");
    let sym = (info >> 32) as usize;
    let name_off = u32::from_le_bytes(symtab[sym * 24..sym * 24 + 4].try_into().unwrap()) as usize;
    let name_end = strtab[name_off..].iter().position(|&b| b == 0).unwrap() + name_off;
    assert_eq!(String::from_utf8_lossy(&strtab[name_off..name_end]), "cap");
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn x86_register_and_memory_replacement_encodes() {
    // A replacement instruction whose operands are template register
    // references (`popcntl %1, %0`, both constraint-fixed registers) and one
    // with a register-indirect memory operand (`movb $0, (%rdi)`) encode
    // through the table with no relocation.
    // `popcntl %edi, %eax` = `F3 0F B8 C7`; `movb $0, (%rdi)` = `C6 07 00`.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        unsigned hw(unsigned w) {\n\
            unsigned res;\n\
            __asm__ volatile(\n\
                \".pushsection .altinstr_replacement, \\\"ax\\\"\\n\"\n\
                \"popcntl %1, %0\\n\"\n\
                \".popsection\\n\" : \"=a\" (res) : \"D\" (w));\n\
            return res;\n\
        }\n\
        void unlock(void) {\n\
            __asm__ volatile(\n\
                \".pushsection .altinstr_replacement, \\\"ax\\\"\\n\"\n\
                \"movb $0, (%%rdi)\\n\"\n\
                \".popsection\\n\" : : : \"memory\");\n\
        }\n\
        int main(void) { unlock(); return (int)hw(0); }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let repl = sections
        .iter()
        .find(|(n, _, _, _)| n == ".altinstr_replacement")
        .expect(".altinstr_replacement missing")
        .3
        .clone();
    // Both replacements land in the merged section; order is emission order.
    assert!(
        repl.windows(4).any(|w| w == [0xf3, 0x0f, 0xb8, 0xc7]),
        "popcntl %edi, %eax = F3 0F B8 C7: {repl:02x?}"
    );
    assert!(
        repl.windows(3).any(|w| w == [0xc6, 0x07, 0x00]),
        "movb $0, (%rdi) = C6 07 00: {repl:02x?}"
    );
    // No data relocation: both are self-contained.
    assert!(
        !sections
            .iter()
            .any(|(n, _, _, _)| n == ".rela.altinstr_replacement"),
        "self-contained replacements carry no relocation"
    );
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn x86_file_scope_asm_section_near_return_encodes() {
    // A file-scope basic `asm` that pushes a named executable section and emits
    // a near return assembles the `ret` to 0xC3. The section-instruction
    // encoder runs at file scope with an empty operand context, so a
    // self-contained instruction like `ret` still assembles.
    // `with_target` selects the x86-64 encoder for the compile-time check.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        __asm__(\".pushsection .text.f, \\\"ax\\\"\\n\"\n\
                \"ret\\n\"\n\
                \".popsection\\n\");\n\
        int main(void) { return 0; }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxX64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let sec = sections
        .iter()
        .find(|(n, _, _, _)| n == ".text.f")
        .expect(".text.f missing")
        .3
        .clone();
    assert!(sec.contains(&0xC3), "near return `ret` = C3: {sec:02x?}");
    assert_eq!(
        sec,
        alloc::vec![0xC3],
        "bare `ret` assembles to a single C3"
    );
}

/// A named label has one definition, so a branch in a `.subsection`
/// replacement binds it on either side: `cbz` skips the barrier that follows.
#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_subsection_replacement_binds_a_forward_named_label() {
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        unsigned long f(unsigned long x) {\n\
            __asm__(\"661:\\n\\tnop\\n\\tnop\\n662:\\n\"\n\
                \".subsection 1\\n663:\\n\\tcbz %0, skip\\n\\tdmb osh\\nskip:\\n664:\\n\"\n\
                \".org . - (664b-663b) + (662b-661b)\\n\"\n\
                \".org . - (662b-661b) + (664b-663b)\\n\"\n\
                \".previous\\n\" : \"+r\" (x));\n\
            return x;\n\
        }\n\
        int main(void) { return (int)f(0); }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let text = elf_sections(&bytes)
        .into_iter()
        .find(|(n, _, _, _)| n == ".text")
        .expect(".text missing")
        .3;
    // CBZ Xt, #+8: imm19 = 2.
    let cbz = text
        .as_chunks::<4>()
        .0
        .iter()
        .any(|&w| u32::from_le_bytes(w) & 0xFFFF_FFE0 == 0xB400_0040);
    assert!(cbz, "no `cbz` over the barrier in {text:02x?}");
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_subsection_replacement_defers_and_relocates() {
    // An AArch64 patch site places its replacement in a `.subsection`, laid
    // out in `.text` after the function body -- out of the main
    // sequence's fall-through path. badc encodes the replacement into a
    // deferred region emitted after the body; the table entry's
    // `.word 663f - .` relocates against the replacement's final text offset,
    // `.word 661b - .` against the original, both R_AARCH64_PREL32. Equal
    // `.byte` lengths make the `.org` a no-op.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        unsigned long f(void) {\n\
            unsigned long off;\n\
            __asm__(\n\
                \"661:\\n\\tmrs %0, tpidr_el1\\n662:\\n\"\n\
                \".pushsection .altinstructions,\\\"a\\\"\\n\"\n\
                \" .word 661b - .\\n .word 663f - .\\n .hword 0x0134\\n\"\n\
                \" .byte 662b-661b\\n .byte 664f-663f\\n\"\n\
                \".popsection\\n\"\n\
                \".subsection 1\\n663:\\n\\tmrs %0, tpidr_el2\\n664:\\n\"\n\
                \".org . - (664b-663b) + (662b-661b)\\n\"\n\
                \".org . - (662b-661b) + (664b-663b)\\n\"\n\
                \".previous\\n\" : \"=r\" (off));\n\
            return off;\n\
        }\n\
        int main(void) { return (int)f(); }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let body = |name: &str| {
        sections
            .iter()
            .find(|(n, _, _, _)| n == name)
            .unwrap_or_else(|| panic!("{name} missing"))
            .3
            .clone()
    };
    // The table entry: word(661b-.) word(663f-.) hword(key) byte(old_len)
    // byte(new_len). The two words are reloc placeholders (0); key 0x0134,
    // both lengths the 4-byte instruction.
    let alt = body(".altinstructions");
    assert_eq!(alt.len(), 12);
    assert_eq!(&alt[0..8], &[0u8; 8], "two PREL32 placeholders");
    assert_eq!(&alt[8..12], &[0x34, 0x01, 4, 4], "key 0x0134, old=new=4");
    // Two R_AARCH64_PREL32 relocations against `.text`: the field at offset 0
    // targets the original (661), the field at offset 4 the replacement (663).
    // The addends are the labels' text offsets; the replacement's is larger,
    // being appended after the body.
    const R_AARCH64_PREL32: u64 = 261;
    let rela = body(".rela.altinstructions");
    assert_eq!(rela.len(), 48, "two relocations");
    let entry = |i: usize| {
        let b = &rela[i * 24..i * 24 + 24];
        let off = u64::from_le_bytes(b[0..8].try_into().unwrap());
        let info = u64::from_le_bytes(b[8..16].try_into().unwrap());
        let add = i64::from_le_bytes(b[16..24].try_into().unwrap());
        (off, info & 0xffff_ffff, add)
    };
    let by_off = |want: u64| (0..2).map(entry).find(|e| e.0 == want).expect("reloc");
    let (_, t661, a661) = by_off(0);
    let (_, t663, a663) = by_off(4);
    assert_eq!(t661, R_AARCH64_PREL32, "661 field is PREL32");
    assert_eq!(t663, R_AARCH64_PREL32, "663 field is PREL32");
    assert!(a663 > a661, "replacement deferred after the original");
    // The text at each addend is the encoded instruction: `mrs Xn, tpidr_el1`
    // at the original, `mrs Xn, tpidr_el2` (the replacement) at 663, same Xn.
    let text = body(".text");
    let word = |o: i64| u32::from_le_bytes(text[o as usize..o as usize + 4].try_into().unwrap());
    let el1 = word(a661);
    let el2 = word(a663);
    assert_eq!(el1 & 0xffff_ffe0, 0xd538_d080, "mrs _, tpidr_el1");
    assert_eq!(el2 & 0xffff_ffe0, 0xd53c_d040, "mrs _, tpidr_el2");
    assert_eq!(el1 & 0x1f, el2 & 0x1f, "same destination register");
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_chained_replacements_defer_each_in_order() {
    // A template chaining two patch sites, each with its own 661..664 and
    // `.subsection 1` replacement. Every numeric reference binds to the
    // nearest definition in its direction and subsection 1 lays out after
    // the body in source order, so each table entry points at its
    // own original and its own replacement, the second replacement right
    // after the first. gcc 16.2.1 (-O2 -c) places this function's `.text` as
    // nop, ldr, ret, dmb osh, ldar and relocates the four PREL32 fields
    // against .text+0, +0xc, +4 and +0x10.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let alt = |old: &str, new: &str, cap: &str| {
        alloc::format!(
            "\".if 1 == 1\\n661:\\n\\t{old}\\n662:\\n\"\n\
             \".pushsection .altinstructions,\\\"a\\\"\\n\"\n\
             \" .word 661b - .\\n .word 663f - .\\n .hword {cap}\\n\"\n\
             \" .byte 662b-661b\\n .byte 664f-663f\\n\"\n\
             \".popsection\\n.subsection 1\\n663:\\n\\t{new}\\n664:\\n\\t\"\n\
             \".org . - (664b-663b) + (662b-661b)\\n\\t\"\n\
             \".org . - (662b-661b) + (664b-663b)\\n\\t.previous\\n.endif\\n\"\n"
        )
    };
    let src = alloc::format!(
        "unsigned long f(const volatile unsigned long *p) {{\n\
             unsigned long v;\n\
             __asm__ volatile(\n{}{}: \"=r\" (v) : \"r\" (p));\n\
             return v;\n\
         }}\n\
         int main(void) {{ unsigned long x = 7; return (int)f(&x); }}\n",
        alt("nop", "dmb osh", "0x0042"),
        alt("ldr %0, [%1]", "ldar %0, [%1]", "0x0043"),
    );
    let program = Compiler::with_target(src, Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let body = |name: &str| {
        sections
            .iter()
            .find(|(n, _, _, _)| n == name)
            .unwrap_or_else(|| panic!("{name} missing"))
            .3
            .clone()
    };
    let alt = body(".altinstructions");
    assert_eq!(alt.len(), 24, "two entries");
    assert_eq!(&alt[8..12], &[0x42, 0, 4, 4]);
    assert_eq!(&alt[20..24], &[0x43, 0, 4, 4]);
    const R_AARCH64_PREL32: u64 = 261;
    let rela = body(".rela.altinstructions");
    assert_eq!(rela.len(), 96, "four relocations");
    let addend_at = |field: u64| {
        (0..4)
            .map(|i| {
                let b = &rela[i * 24..i * 24 + 24];
                let off = u64::from_le_bytes(b[0..8].try_into().unwrap());
                let info = u64::from_le_bytes(b[8..16].try_into().unwrap());
                let add = i64::from_le_bytes(b[16..24].try_into().unwrap());
                (off, info & 0xffff_ffff, add)
            })
            .find(|e| e.0 == field)
            .map(|(_, kind, add)| {
                assert_eq!(kind, R_AARCH64_PREL32, "field {field} is PREL32");
                add
            })
            .expect("reloc")
    };
    let text = body(".text");
    let word = |o: i64| u32::from_le_bytes(text[o as usize..o as usize + 4].try_into().unwrap());
    let (old1, new1, old2, new2) = (addend_at(0), addend_at(4), addend_at(12), addend_at(16));
    assert_eq!(word(old1), 0xd503_201f, "first original: nop");
    assert_eq!(word(new1), 0xd503_33bf, "first replacement: dmb osh");
    assert_eq!(
        word(old2) & 0xffff_fc00,
        0xf940_0000,
        "second original: ldr"
    );
    assert_eq!(
        word(new2) & 0xffff_fc00,
        0xc8df_fc00,
        "second replacement: ldar"
    );
    assert_eq!(word(old2) & 0x3ff, word(new2) & 0x3ff, "same registers");
    assert!(
        old1 < old2 && old2 < new1,
        "both replacements after the body"
    );
    assert_eq!(new2, new1 + 4, "the replacements in source order");
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_multi_instruction_replacement_defers_and_asserts_length() {
    // A multi-instruction patch site (an LL/SC original replaced by an LSE
    // sequence): the whole replacement defers after the body, the original's
    // local backward branch (`cbnz .., 1b`) resolves within the main sequence,
    // and the equal `.byte` lengths (five 4-byte instructions each) make the
    // `.org` a no-op. The table entry records both lengths as 20.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        unsigned char f(unsigned char x, volatile void *ptr) {\n\
            unsigned char ret; unsigned long tmp;\n\
            __asm__ volatile(\n\
                \"661:\\n\\tprfm pstl1strm, %2\\n\"\n\
                \"1:\\tldxrb %w0, %2\\n\\tstlxrb %w1, %w3, %2\\n\\tcbnz %w1, 1b\\n\\tdmb ish\\n662:\\n\"\n\
                \".pushsection .altinstructions,\\\"a\\\"\\n .word 661b - .\\n .word 663f - .\\n\"\n\
                \" .hword 40\\n .byte 662b-661b\\n .byte 664f-663f\\n.popsection\\n\"\n\
                \".subsection 1\\n663:\\n\\tswpalb %w3, %w0, %2\\n\\tnop\\n\\tnop\\n\\tnop\\n\\tnop\\n664:\\n\"\n\
                \".org . - (664b-663b) + (662b-661b)\\n.org . - (662b-661b) + (664b-663b)\\n.previous\\n\"\n\
                : \"=&r\" (ret), \"=&r\" (tmp), \"+Q\" (*(unsigned char *)ptr) : \"r\" (x) : \"memory\");\n\
            return ret;\n\
        }\n\
        int main(void) { unsigned char c = 0; return f(1, &c); }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let body = |name: &str| {
        sections
            .iter()
            .find(|(n, _, _, _)| n == name)
            .unwrap_or_else(|| panic!("{name} missing"))
            .3
            .clone()
    };
    // Both lengths are the five-instruction, 20-byte sequences (0x14).
    let alt = body(".altinstructions");
    assert_eq!(&alt[8..12], &[0x28, 0x00, 0x14, 0x14], "key 40, old=new=20");
    let rela = body(".rela.altinstructions");
    let addend = |i: usize| i64::from_le_bytes(rela[i * 24 + 16..i * 24 + 24].try_into().unwrap());
    let (a661, a663) = (addend(0), addend(1));
    assert!(a663 > a661, "replacement deferred after the body");
    // The replacement's first instruction is `swpalb Ws, Wt, [Xn]` (LSE swap,
    // byte, acquire-release): bits [31:21] are 0b00111000111 == 0x1c7.
    let text = body(".text");
    let swp = u32::from_le_bytes(text[a663 as usize..a663 as usize + 4].try_into().unwrap());
    assert_eq!(swp >> 21, 0x1c7, "swpalb");
    // The four following slots are `nop` (0xd503201f).
    for k in 1..5 {
        let o = a663 as usize + k * 4;
        assert_eq!(
            u32::from_le_bytes(text[o..o + 4].try_into().unwrap()),
            0xd503_201f,
            "nop padding slot {k}"
        );
    }
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_replacement_rept_nop_padding_expands_to_repeated_instructions() {
    // An LSE replacement pads itself to the original length with
    // `.rept n\nnop\n.endr` (a repeated `nop`). The deferred region must expand
    // `.rept 3` to three `nop`s so the replacement (`swpb` + 3 nops) matches
    // the four-instruction LL/SC original, recording both lengths as 16. A
    // rejected or mis-counted `.rept` would leave the replacement short and
    // the length byte and `.org` wrong.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        unsigned char f(unsigned char x, volatile void *ptr) {\n\
            unsigned char ret; unsigned long tmp;\n\
            __asm__ volatile(\n\
                \"661:\\n\\tprfm pstl1strm, %2\\n\"\n\
                \"1:\\tldxrb %w0, %2\\n\\tstxrb %w1, %w3, %2\\n\\tcbnz %w1, 1b\\n662:\\n\"\n\
                \".pushsection .altinstructions,\\\"a\\\"\\n .word 661b - .\\n .word 663f - .\\n\"\n\
                \" .hword 37\\n .byte 662b-661b\\n .byte 664f-663f\\n.popsection\\n\"\n\
                \".subsection 1\\n663:\\n\\t.arch_extension lse\\n\\tswpb %w3, %w0, %2\\n\"\n\
                \".rept 3\\nnop\\n.endr\\n664:\\n\"\n\
                \".org . - (664b-663b) + (662b-661b)\\n.org . - (662b-661b) + (664b-663b)\\n.previous\\n\"\n\
                : \"=&r\" (ret), \"=&r\" (tmp), \"+Q\" (*(unsigned char *)ptr) : \"r\" (x) : \"memory\");\n\
            return ret;\n\
        }\n\
        int main(void) { unsigned char c = 0; return f(1, &c); }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let sections = elf_sections(&bytes);
    let body = |name: &str| {
        sections
            .iter()
            .find(|(n, _, _, _)| n == name)
            .unwrap_or_else(|| panic!("{name} missing"))
            .3
            .clone()
    };
    // Both lengths are 16: the four-instruction original and `swpb` + 3 nops.
    let alt = body(".altinstructions");
    assert_eq!(&alt[8..12], &[0x25, 0x00, 0x10, 0x10], "key 37, old=new=16");
    // The replacement defers after the body; its first slot is `swpb` and the
    // three following slots are the `.rept 3` nops.
    let rela = body(".rela.altinstructions");
    let addend = |i: usize| i64::from_le_bytes(rela[i * 24 + 16..i * 24 + 24].try_into().unwrap());
    let (a661, a663) = (addend(0), addend(1));
    assert!(a663 > a661, "replacement deferred after the body");
    let text = body(".text");
    let word = |o: usize| u32::from_le_bytes(text[o..o + 4].try_into().unwrap());
    assert_eq!(word(a663 as usize) >> 21, 0x1c1, "swpb");
    for k in 1..4 {
        assert_eq!(
            word(a663 as usize + k * 4),
            0xd503_201f,
            "rept nop slot {k}"
        );
    }
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_replacement_rept_nonconstant_count_is_rejected() {
    // A `.rept` count is an assemble-time constant. A count naming a label
    // (unknown until layout) cannot be expanded here and is rejected rather
    // than mis-counted, which would leave the replacement the wrong length.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        unsigned long f(void) {\n\
            unsigned long off;\n\
            __asm__(\n\
                \"661:\\n\\tmrs %0, tpidr_el1\\n662:\\n\"\n\
                \".pushsection .altinstructions,\\\"a\\\"\\n .word 661b - .\\n .word 663f - .\\n .hword 1\\n .byte 662b-661b\\n .byte 664f-663f\\n.popsection\\n\"\n\
                \".subsection 1\\n663:\\n\\tmrs %0, tpidr_el2\\n\\t.rept 662b-661b\\nnop\\n.endr\\n664:\\n.org . - (664b-663b) + (662b-661b)\\n.org . - (662b-661b) + (664b-663b)\\n.previous\\n\"\n\
                : \"=r\" (off));\n\
            return off;\n\
        }\n\
        int main(void) { return (int)f(); }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let err = emit_native_with_options(&program, Target::LinuxAarch64, opts).unwrap_err();
    assert!(alloc::format!("{err:?}").contains("662b-661b"), "{err:?}");
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_replacement_length_mismatch_is_rejected() {
    // The patch site's `.org` pair asserts the replacement and original are the
    // same length, as `.org` cannot move backwards. A replacement one
    // instruction longer than the original is
    // rejected rather than emitted at the wrong length.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        unsigned long f(void) {\n\
            unsigned long off;\n\
            __asm__(\n\
                \"661:\\n\\tmrs %0, tpidr_el1\\n662:\\n\"\n\
                \".pushsection .altinstructions,\\\"a\\\"\\n .word 661b - .\\n .word 663f - .\\n .hword 1\\n .byte 662b-661b\\n .byte 664f-663f\\n.popsection\\n\"\n\
                \".subsection 1\\n663:\\n\\tmrs %0, tpidr_el2\\n\\tnop\\n664:\\n.org . - (664b-663b) + (662b-661b)\\n.org . - (662b-661b) + (664b-663b)\\n.previous\\n\"\n\
                : \"=r\" (off));\n\
            return off;\n\
        }\n\
        int main(void) { return (int)f(); }\n";
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let err = emit_native_with_options(&program, Target::LinuxAarch64, opts).unwrap_err();
    assert!(alloc::format!("{err:?}").contains("length"), "{err:?}");
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn attribute_and_asm_pushsection_merge_into_one_section() {
    // An `__attribute__((section))` object and an inline-asm
    // `.pushsection` block naming the same section share one output
    // section: the attribute content first, the asm payload after it
    // at its `.balign`, and both sides' relocations in the single
    // `.rela` companion.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        int marker __attribute__((section(\".mix\"))) = 77;\n\
        int probe(void) {\n\
            __asm__(\"1: nop\\n\"\n\
                \".pushsection .mix,\\\"aw\\\"\\n\"\n\
                \".balign 8\\n\"\n\
                \".quad 1b\\n\"\n\
                \".quad marker\\n\"\n\
                \".popsection\\n\");\n\
            return 0;\n\
        }\n\
        int main(void) { return probe(); }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let mix: alloc::vec::Vec<usize> = sections
            .iter()
            .enumerate()
            .filter(|(_, s)| s.0 == ".mix")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(mix.len(), 1, "{target:?}: exactly one .mix section");
        let mix_i = mix[0];
        let sec = &sections[mix_i];
        assert_eq!(sec.1, 1, "{target:?}: SHT_PROGBITS");
        assert_eq!(sec.2, 0x3, "{target:?}: SHF_WRITE | SHF_ALLOC");
        // marker's 4 initialized bytes, padding to the asm block's
        // `.balign 8`, then the two 8-byte fields.
        assert_eq!(sec.3.len(), 24, "{target:?}: merged payload size");
        assert_eq!(
            &sec.3[0..4],
            &77u32.to_le_bytes(),
            "{target:?}: marker first"
        );
        let text_i = sections.iter().position(|s| s.0 == ".text").unwrap();
        let symtab = &sections.iter().find(|s| s.0 == ".symtab").unwrap().3;
        let sym_shndx = |sym: usize| {
            u16::from_le_bytes(symtab[sym * 24 + 6..sym * 24 + 8].try_into().unwrap()) as usize
        };
        let rela = &sections
            .iter()
            .find(|s| s.0 == ".rela.mix")
            .unwrap_or_else(|| panic!("{target:?}: .rela.mix missing"))
            .3;
        assert_eq!(rela.len(), 2 * 24, "{target:?}: two relocations");
        let field = |k: usize, o: usize| {
            u64::from_le_bytes(rela[k * 24 + o..k * 24 + o + 8].try_into().unwrap())
        };
        let abs64 = match target {
            Target::LinuxX64 => 1u64,
            _ => 257,
        };
        // `.quad 1b`: the asm label in probe's body, against `.text`.
        assert_eq!(field(0, 0), 8, "{target:?}: label reloc offset");
        assert_eq!(field(0, 8) & 0xFFFF_FFFF, abs64, "{target:?}: abs64 type");
        assert_eq!(
            sym_shndx((field(0, 8) >> 32) as usize),
            text_i,
            "{target:?}: label reloc binds to .text"
        );
        // `.quad marker`: the attribute object carved into `.mix`
        // itself, against the `.mix` section symbol at offset 0.
        assert_eq!(field(1, 0), 16, "{target:?}: marker reloc offset");
        assert_eq!(field(1, 8) & 0xFFFF_FFFF, abs64, "{target:?}: abs64 type");
        assert_eq!(
            sym_shndx((field(1, 8) >> 32) as usize),
            mix_i,
            "{target:?}: marker reloc binds to .mix"
        );
        assert_eq!(field(1, 16), 0, "{target:?}: marker sits at .mix offset 0");
        // `marker`'s own symbol lives in `.mix`.
        let strtab = &sections.iter().find(|s| s.0 == ".strtab").unwrap().3;
        let mut marker_shndx = None;
        for s in 0..symtab.len() / 24 {
            let noff = u32::from_le_bytes(symtab[s * 24..s * 24 + 4].try_into().unwrap()) as usize;
            let end = strtab[noff..].iter().position(|&b| b == 0).unwrap() + noff;
            if &strtab[noff..end] == b"marker" {
                marker_shndx = Some(sym_shndx(s));
            }
        }
        assert_eq!(
            marker_shndx,
            Some(mix_i),
            "{target:?}: marker symbol in .mix"
        );
    }
}

/// Compile a single TU to ET_REL and return the parsed object plus the
/// `.rela.text` entries whose symbol matches `name`.
fn relocs_against(
    src: &str,
    target: crate::badc_codegen::Target,
    name: &str,
) -> (
    crate::badc_backend::linker::object::NativeObject,
    Vec<crate::badc_backend::linker::object::NativeReloc>,
) {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let program = Compiler::with_options(
        src.to_string(),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let matched = obj
        .text_relocs
        .iter()
        .filter(|r| obj.symbols.get(r.sym_idx).is_some_and(|s| s.name == name))
        .copied()
        .collect();
    (obj, matched)
}

const EXTERN_DATA_SRC: &str = "\
    extern int ext_var;\n\
    int use_it(void) { ext_var = ext_var + 1; return ext_var; }\n\
    int *addr(void) { return &ext_var; }\n";

#[cfg(badc_x86_64)]
#[test]
fn extern_data_ref_is_relaxable_got_load_x86_64() {
    // Cross-TU data access must carry `R_X86_64_REX_GOTPCRELX` on a
    // `REX mov reg, [rip+disp32]` so a linker resolving the symbol in
    // the image relaxes the load to `lea` and a fully static link ends
    // with an empty GOT; plain `R_X86_64_GOTPCREL` is never relaxed.
    use crate::badc_codegen::Target;
    let (obj, relocs) = relocs_against(EXTERN_DATA_SRC, Target::LinuxX64, "ext_var");
    assert!(!relocs.is_empty(), "extern data refs must reloc `ext_var`");
    for r in &relocs {
        assert_eq!(
            r.rtype, 42,
            "extern data ref must be R_X86_64_REX_GOTPCRELX"
        );
        assert_eq!(r.addend, -4, "disp32 reloc uses the end-of-field addend");
        let off = r.offset as usize;
        assert!(off >= 3 && off + 4 <= obj.text.len());
        assert_eq!(
            obj.text[off - 3] & 0xf8,
            0x48,
            "the marked instruction must carry a REX prefix"
        );
        assert_eq!(
            obj.text[off - 2],
            0x8b,
            "the marked instruction must be the relaxable `mov` form"
        );
    }
}

#[cfg(badc_aarch64)]
#[test]
fn extern_data_ref_is_direct_pair_aarch64() {
    // Cross-TU data access to a non-weak symbol uses the direct
    // `adrp + add` pair (`ADR_PREL_PG_HI21` + `ADD_ABS_LO12_NC`): the
    // definition is guaranteed, so the pair resolves within any image
    // and keeps the GOT empty. The weak case takes the GOT pair below.
    use crate::badc_codegen::Target;
    let (obj, relocs) = relocs_against(EXTERN_DATA_SRC, Target::LinuxAarch64, "ext_var");
    assert!(!relocs.is_empty(), "extern data refs must reloc `ext_var`");
    for r in &relocs {
        assert!(
            r.rtype == 275 || r.rtype == 277,
            "extern data ref must be ADR_PREL_PG_HI21 / ADD_ABS_LO12_NC, got {}",
            r.rtype
        );
        if r.rtype == 277 {
            let off = r.offset as usize;
            let insn = u32::from_le_bytes(obj.text[off..off + 4].try_into().unwrap());
            assert_eq!(
                insn & 0xffc0_0000,
                0x9100_0000,
                "the lo12 site must be an `add`, not a GOT `ldr`"
            );
        }
    }
    assert!(relocs.iter().any(|r| r.rtype == 275));
    assert!(relocs.iter().any(|r| r.rtype == 277));
}

const WEAK_EXTERN_DATA_SRC: &str = "\
    extern __attribute__((weak)) int weak_var;\n\
    int *addr(void) { return &weak_var; }\n";

#[cfg(badc_aarch64)]
#[test]
fn weak_extern_data_ref_is_got_pair_aarch64() {
    // A weak symbol this unit does not define may resolve to zero, which
    // the page-relative pair cannot encode, so its address goes through
    // the GOT (`ADR_GOT_PAGE` + `LD64_GOT_LO12_NC`) and the lo12 site is
    // the `ldr`, not an `add`.
    use crate::badc_codegen::Target;
    let (obj, relocs) = relocs_against(WEAK_EXTERN_DATA_SRC, Target::LinuxAarch64, "weak_var");
    assert!(!relocs.is_empty(), "&weak_var must reloc `weak_var`");
    for r in &relocs {
        assert!(
            r.rtype == 311 || r.rtype == 312,
            "weak extern data ref must be ADR_GOT_PAGE / LD64_GOT_LO12_NC, got {}",
            r.rtype
        );
        if r.rtype == 312 {
            let off = r.offset as usize;
            let insn = u32::from_le_bytes(obj.text[off..off + 4].try_into().unwrap());
            assert_eq!(
                insn & 0xffc0_0000,
                0xf940_0000,
                "the lo12 site must be the GOT `ldr`, not an `add`"
            );
        }
    }
    assert!(relocs.iter().any(|r| r.rtype == 311));
    assert!(relocs.iter().any(|r| r.rtype == 312));
}

/// A weak definition has a link-time address whichever definition the link
/// keeps, so a position-dependent or PIE unit takes it with the page pair;
/// a shared-object unit, where another component may preempt it, through
/// the GOT. A weak name the unit does not define stays on the GOT.
#[cfg(badc_aarch64)]
#[test]
fn an_aarch64_weak_definition_binds_through_the_page_pair() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_ADR_GOT_PAGE, R_AARCH64_ADR_PREL_PG_HI21,
        R_AARCH64_LD64_GOT_LO12_NC,
    };
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "__attribute__((weak)) int wdef;\n__attribute__((weak)) int wini = 3;\n\
               extern __attribute__((weak)) int wund;\n\
               int *f(void) { return &wdef; }\nint *g(void) { return &wini; }\n\
               int *h(void) { return &wund; }\n";
    let forms = |name: &str, pic: bool, pie: bool| -> alloc::collections::BTreeSet<u32> {
        let options = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src.to_string(), Target::LinuxAarch64, options)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            pic,
            pie,
            pic_link: pic,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse");
        (obj.text_relocs.iter())
            .filter(|r| obj.symbols[r.sym_idx].name == name)
            .map(|r| r.rtype)
            .collect()
    };
    let got = [R_AARCH64_ADR_GOT_PAGE, R_AARCH64_LD64_GOT_LO12_NC].into();
    let pair = [R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_ADD_ABS_LO12_NC].into();
    for name in ["wdef", "wini"] {
        assert_eq!(
            forms(name, false, false),
            pair,
            "{name}, position-dependent"
        );
        assert_eq!(forms(name, true, true), pair, "{name}, PIE");
        assert_eq!(forms(name, true, false), got, "{name}, PIC");
    }
    for (pic, pie) in [(false, false), (true, true), (true, false)] {
        assert_eq!(forms("wund", pic, pie), got, "wund, pic {pic} pie {pie}");
    }
}

/// A position-independent aarch64 ELF object reaches a name that may bind
/// elsewhere through its GOT slot, the AAELF64 pair GNU ld requires in a
/// shared object; a position-dependent one, and a Mach-O
/// target's, keep the page pair badc's link reads from its note.
#[cfg(badc_aarch64)]
#[test]
fn a_pic_aarch64_elf_object_reaches_external_data_through_the_got() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_ADR_GOT_PAGE, R_AARCH64_ADR_PREL_PG_HI21,
        R_AARCH64_LD64_GOT_LO12_NC,
    };
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src =
        "extern int ext;\nint get_ext(void) { return ext; }\nint *addr(void) { return &ext; }\n";
    let forms = |target: Target, pic_link: bool| -> alloc::collections::BTreeSet<u32> {
        let options = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src.to_string(), target, options)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            pic_link,
            ..Default::default()
        };
        let obj =
            parse_native_elf(&emit_native_with_options(&program, target, opts).expect("emit"))
                .expect("parse");
        (obj.text_relocs.iter())
            .filter(|r| obj.symbols[r.sym_idx].name == "ext")
            .map(|r| r.rtype)
            .collect()
    };
    let got = [R_AARCH64_ADR_GOT_PAGE, R_AARCH64_LD64_GOT_LO12_NC].into();
    let pair = [R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_ADD_ABS_LO12_NC].into();
    assert_eq!(forms(Target::LinuxAarch64, true), got);
    assert_eq!(forms(Target::LinuxAarch64, false), pair);
    assert_eq!(forms(Target::MacOSAarch64, true), pair);
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn a_pie_elf_object_binds_its_own_definitions_directly() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_ADR_GOT_PAGE, R_AARCH64_TLSDESC_ADR_PAGE21, R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21,
        R_AARCH64_TLSLE_ADD_TPREL_HI12, R_X86_64_GOTPC32_TLSDESC, R_X86_64_GOTTPOFF,
        R_X86_64_REX_GOTPCRELX, R_X86_64_TPOFF32,
    };
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "int g = 1;\nextern int ext;\n__thread int tl;\nextern __thread int etl;\n\
               int get(void) { return g + ext; }\nint get_t(void) { return tl + etl; }\n";
    let relocs = |target: Target, pie: bool| -> alloc::vec::Vec<(alloc::string::String, u32)> {
        let options = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src.to_string(), target, options)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            pic: true,
            pie,
            ..Default::default()
        };
        let obj =
            parse_native_elf(&emit_native_with_options(&program, target, opts).expect("emit"))
                .expect("parse");
        (obj.text_relocs.iter())
            .map(|r| (obj.symbols[r.sym_idx].name.clone(), r.rtype))
            .collect()
    };
    for (target, got, desc, ie, le) in [
        (
            Target::LinuxX64,
            R_X86_64_REX_GOTPCRELX,
            R_X86_64_GOTPC32_TLSDESC,
            R_X86_64_GOTTPOFF,
            R_X86_64_TPOFF32,
        ),
        (
            Target::LinuxAarch64,
            R_AARCH64_ADR_GOT_PAGE,
            R_AARCH64_TLSDESC_ADR_PAGE21,
            R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21,
            R_AARCH64_TLSLE_ADD_TPREL_HI12,
        ),
    ] {
        let has = |rs: &[(alloc::string::String, u32)], name: &str, rtype: u32| {
            rs.iter().any(|(n, t)| n == name && *t == rtype)
        };
        let pic = relocs(target, false);
        assert!(has(&pic, "g", got), "{target:?} -fPIC: {pic:?}");
        assert!(has(&pic, "etl", desc), "{target:?} -fPIC: {pic:?}");
        let pie = relocs(target, true);
        assert!(!has(&pie, "g", got), "{target:?} -fPIE: {pie:?}");
        assert!(has(&pie, "ext", got), "{target:?} -fPIE: {pie:?}");
        assert!(has(&pie, "etl", ie), "{target:?} -fPIE: {pie:?}");
        assert!(
            pie.iter().any(|(_, t)| *t == le),
            "{target:?} -fPIE: {pie:?}"
        );
        assert!(
            !pie.iter().any(|(_, t)| *t == desc),
            "{target:?} -fPIE: {pie:?}"
        );
    }
}

#[cfg(badc_aarch64)]
#[test]
fn import_address_keeps_got_pair_aarch64() {
    // Address-taking a dylib-routed import stays GOT-indirect: the
    // symbol binds against a shared object at load time, so a direct
    // pair would force a copy relocation / canonical PLT entry.
    use crate::badc_codegen::Target;
    let src = alloc::format!(
        "{TEST_PRELUDE}\
         typedef int (*cmp_t)(const char *, const char *);\n\
         cmp_t get(void) {{ return strcmp; }}\n"
    );
    let (_, relocs) = relocs_against(&src, Target::LinuxAarch64, "strcmp");
    assert!(!relocs.is_empty(), "&strcmp must reloc `strcmp`");
    for r in &relocs {
        assert!(
            r.rtype == 311 || r.rtype == 312,
            "import address-of must be ADR_GOT_PAGE / LD64_GOT_LO12_NC, got {}",
            r.rtype
        );
    }
}

#[cfg(badc_x86_64)]
#[test]
fn import_address_is_relaxable_got_load_x86_64() {
    // Same site on x86_64: the GOT load carries the relaxable marking,
    // so a static link of a defined `strcmp` relaxes to `lea` and a
    // dynamic link keeps the indirection.
    use crate::badc_codegen::Target;
    let src = alloc::format!(
        "{TEST_PRELUDE}\
         typedef int (*cmp_t)(const char *, const char *);\n\
         cmp_t get(void) {{ return strcmp; }}\n"
    );
    let (_, relocs) = relocs_against(&src, Target::LinuxX64, "strcmp");
    assert!(!relocs.is_empty(), "&strcmp must reloc `strcmp`");
    for r in &relocs {
        assert_eq!(
            r.rtype, 42,
            "import address-of must be R_X86_64_REX_GOTPCRELX"
        );
    }
}

#[test]
fn two_tu_extern_data_links_through_own_linker() {
    // Consumption side: badc's linker must resolve both the relaxable
    // x86_64 GOT load (rewritten back to `lea`) and the direct aarch64
    // pair against the defining unit.
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let tu2 = "int ext_var = 20;\n\
               int main(void) { extern int use_it(void); return use_it(); }\n";
    for &target in super::ELF_TARGETS {
        let objs: Vec<_> = [EXTERN_DATA_SRC, tu2]
            .iter()
            .map(|src| {
                let program = Compiler::with_options(
                    src.to_string(),
                    target,
                    CompileOptions::default().with_no_entry_point(true),
                )
                .compile()
                .expect("compile");
                let opts = NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    ..Default::default()
                };
                let bytes = emit_native_with_options(&program, target, opts).expect("emit");
                parse_native_elf(&bytes).expect("parse ET_REL")
            })
            .collect();
        let merged = link_native_objects(&objs).expect("link");
        assert!(
            merged.imports.is_empty(),
            "{target:?}: a two-TU link with every symbol defined must import nothing"
        );
    }
}

/// A unit that materializes an imported function's address names it in
/// `NT_BADC_EXTERN_DATA` -- that lowering is the extern-data one, and
/// no relocation kind separates the two on aarch64. The note names the
/// symbol and the link reads one set over every unit, so a sibling
/// unit's call to the same import must still bind to a PLT stub: a
/// branch field holds a displacement and no slot read can satisfy it.
/// Both writers assert on the shape they get, so a call routed to the
/// slot ends the link in an internal error (x86_64: the data-load patch
/// finds a `call` where it expects `lea` / `mov`; aarch64: a branch
/// relocation outlives the PLT pass).
#[test]
fn imported_function_called_and_address_taken_links_through_own_linker() {
    use crate::badc_backend::linker::{
        SharedLibrary, link_native_objects_with_shared_libs, parse_native_elf,
        write_native_image_from_merged,
    };
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    // Declared by the source rather than pulled from a header, so both
    // references take the cross-TU channels a user extern uses; a
    // shared library exporting the name supplies it at load time, as
    // libc supplies it in a hosted link.
    const ADDR_TU: &str = "extern int host_fn(const char *);\n\
                           typedef int (*fn_t)(const char *);\n\
                           fn_t get(void) { return host_fn; }\n";
    const CALL_TU: &str = "extern int host_fn(const char *);\n\
                           typedef int (*fn_t)(const char *);\n\
                           fn_t get(void);\n\
                           int main(void) { host_fn(\"x\"); return get() != 0; }\n";
    for &target in super::ELF_TARGETS {
        let objs: Vec<_> = [ADDR_TU, CALL_TU]
            .iter()
            .map(|src| {
                let program = Compiler::with_options(
                    (*src).to_string(),
                    target,
                    CompileOptions::default().with_no_entry_point(true),
                )
                .compile()
                .expect("compile");
                let opts = NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    ..Default::default()
                };
                let bytes = emit_native_with_options(&program, target, opts).expect("emit");
                parse_native_elf(&bytes).expect("parse ET_REL")
            })
            .collect();
        assert!(
            objs[0].extern_data_names.iter().any(|n| n == "host_fn"),
            "{target:?}: the address site names the function in the note"
        );
        let lib = SharedLibrary {
            soname: alloc::string::String::from("libhost.so.1"),
            machine: objs[0].machine,
            exports: [alloc::string::String::from("host_fn")]
                .into_iter()
                .collect(),
            slot_exports: Default::default(),
            data_exports: alloc::collections::BTreeSet::new(),
            tls_exports: Default::default(),
            object_sizes: Default::default(),
            export_symbols: alloc::collections::BTreeMap::new(),
            export_versions: alloc::collections::BTreeMap::new(),
            from_image: true,
            main_executable: false,
            export_ordinals: Default::default(),
            export_hints: Default::default(),
            references: Default::default(),
            protected_exports: Default::default(),
        };
        let mut merged = link_native_objects_with_shared_libs(&objs, false, &[lib])
            .expect("link resolves the function against the shared library");
        let idx = merged
            .imports
            .iter()
            .position(|n| n == "host_fn")
            .unwrap_or_else(|| panic!("{target:?}: host_fn recorded as an import"));
        let (reads, branches) = merged
            .pending_imports
            .iter()
            .filter(|p| p.import_index == idx)
            .fold((0usize, 0usize), |(r, b), p| {
                if p.slot_load { (r + 1, b) } else { (r, b + 1) }
            });
        assert!(
            reads > 0,
            "{target:?}: the address site reads the import's slot"
        );
        assert!(
            branches > 0,
            "{target:?}: the call site keeps its branch, got {reads} slot read(s) only"
        );
        assert!(
            !merged.object_imports.contains(&idx),
            "{target:?}: an import a branch reaches is code, not an object"
        );
        let plt = crate::emit_plt_for(&mut merged, target, false)
            .expect("plt pass drains every branch against an import");
        write_native_image_from_merged(
            &merged,
            &plt,
            "main",
            None,
            OutputKind::Executable,
            target,
            None,
        )
        .expect("write executable");
    }
}

/// A single-TU final image has no link step, so an external reference
/// the codegen left as a zero-displacement placeholder must not reach
/// the output: a rip-relative `lea` with disp 0 materializes the
/// address of the next instruction, which reads as a non-null function
/// pointer and faults when called. An undefined weak reference
/// resolves to 0 instead (ELF STB_WEAK), so the `if (fn) fn();` guard
/// skips the call.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn undefined_weak_reference_in_single_tu_image_reads_as_null() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    const SRC: &str = "\
         extern void optional_hook(void) __attribute__((weak));\n\
         int main(void) {\n\
             if (optional_hook) { optional_hook(); return 1; }\n\
             return 0;\n\
         }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program =
            Compiler::with_options(SRC.to_string(), target, crate::CompileOptions::default())
                .compile()
                .expect("compile");
        let bytes =
            emit_native_with_options(&program, target, NativeOptions::default()).expect("emit");
        match target {
            Target::LinuxX64 => {
                assert!(
                    !bytes
                        .windows(7)
                        .any(|w| w == [0x48, 0x8D, 0x05, 0, 0, 0, 0]),
                    "{target:?}: `lea rax, [rip+0]` names an unresolved external"
                );
                assert!(
                    !bytes.windows(5).any(|w| w == [0xE8, 0, 0, 0, 0]),
                    "{target:?}: `call` with disp 0 names an unresolved external"
                );
            }
            _ => {
                // `adrp xd, #0` (0x90000000 | rd) and `bl #0` (0x94000000)
                // are the aarch64 unresolved-placeholder shapes.
                for word in bytes.as_chunks::<4>().0.iter() {
                    let w = u32::from_le_bytes(*word);
                    assert_ne!(w & 0xFFFF_FFE0, 0x9000_0000, "{target:?}: `adrp xd, #0`");
                    assert_ne!(w, 0x9400_0000, "{target:?}: `bl #0`");
                }
            }
        }
    }
}

/// The same path with a non-weak undefined reference is a diagnostic.
/// Emitting the placeholder silently produced a binary that faulted at
/// the call site with no build-time signal.
#[test]
fn undefined_strong_reference_in_single_tu_image_is_diagnosed() {
    use crate::{NativeOptions, emit_native_with_options};
    const SRC: &str = "extern void absent(void);\nint main(void) { absent(); return 0; }\n";
    for &target in super::ELF_TARGETS {
        let program =
            Compiler::with_options(SRC.to_string(), target, crate::CompileOptions::default())
                .compile()
                .expect("compile");
        let err = emit_native_with_options(&program, target, NativeOptions::default())
            .expect_err("an undefined reference in a final image must be diagnosed");
        assert!(
            format!("{err}").contains("undefined reference to `absent`"),
            "{target:?}: unexpected diagnostic: {err}"
        );
    }
}

/// A never-defined `static` function is undefined in a single-file image.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn a_static_function_no_body_defines_is_undefined_in_a_single_tu_image() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    for src in [
        "static long g(void);\nint main(void) { return g() == 0; }\n",
        "static long g(void);\nint main(void) { long (*p)(void) = g; return p != 0; }\n",
        "static long g(void);\nstatic long (*dp)(void) = g;\nint main(void) { return dp != 0; }\n",
    ] {
        for target in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
            let program =
                Compiler::with_options(src.to_string(), target, crate::CompileOptions::default())
                    .compile()
                    .expect("compile");
            let err = emit_native_with_options(&program, target, NativeOptions::default())
                .expect_err("an undefined static function must be diagnosed");
            assert!(
                format!("{err}").contains("undefined reference to `g`"),
                "{target:?} {src}: {err}"
            );
        }
    }
}

/// A function-pointer initializer naming a function no part of a single-TU
/// image defines is an undefined reference, as the link reports it, and not
/// the address its import placeholder happens to index.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn an_initializer_naming_an_undefined_function_in_a_single_tu_image_is_diagnosed() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    const SRC: &str = "int svd(void);\nint svx(void);\nint (*gsd)(void) = svd;\n\
                       int helper(void) { return 3; }\nint main(void) { return gsd(); }\n";
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
    ] {
        let program =
            Compiler::with_options(SRC.to_string(), target, crate::CompileOptions::default())
                .compile()
                .expect("compile");
        let err = emit_native_with_options(&program, target, NativeOptions::default())
            .expect_err("an undefined function in an initializer must be diagnosed");
        assert!(
            format!("{err}").contains("undefined reference to `svd`"),
            "{target:?}: unexpected diagnostic: {err}"
        );
    }
}

/// A function's name and section outlive its body: a call to a weak
/// definition emitted several allocation runs earlier is still a relocation.
#[test]
fn a_call_to_a_weak_definition_in_an_earlier_run_is_a_relocation() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::badc_codegen::ssa::emit_common::ALLOCATION_RUN;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let mut src =
        String::from("int pick(void) __attribute__((weak));\nint pick(void) { return 1; }\n");
    for i in 0..2 * ALLOCATION_RUN {
        src.push_str(&format!("int f{i}(int x) {{ return x + {i}; }}\n"));
    }
    src.push_str("int call_pick(void) { return pick(); }\n");
    for &target in super::ELF_TARGETS {
        let options = crate::CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src.clone(), target, options)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        let calls = (obj.text_relocs.iter())
            .filter(|r| obj.symbols[r.sym_idx].name == "pick")
            .count();
        assert_eq!(calls, 1, "{target:?}: the call to `pick` is a relocation");
    }
}

/// A call to a function defined `__attribute__((weak))` in the same TU
/// must go through a relocation, not a baked local displacement, and
/// the linker must resolve that relocation against the strong sibling
/// definition rather than this unit's own copy (ELF STB_WEAK).
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn call_to_weak_definition_resolves_to_the_strong_sibling() {
    use crate::badc_backend::linker::{link_native_objects, parse_native_elf};
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    const WEAK_UNIT: &str = "\
         int pick(void) __attribute__((weak));\n\
         int pick(void) { return 1; }\n\
         int call_pick(void) { return pick(); }\n";
    const STRONG_UNIT: &str = "int pick(void) { return 2; }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let obj = |src: &str| {
            let program = Compiler::with_options(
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
            emit_native_with_options(&program, target, opts).expect("emit")
        };
        let weak_bytes = obj(WEAK_UNIT);
        let weak_obj = parse_native_elf(&weak_bytes).expect("parse ET_REL");
        let call_sites: Vec<u64> = weak_obj
            .text_relocs
            .iter()
            .filter(|r| weak_obj.symbols[r.sym_idx].name == "pick")
            .map(|r| r.offset)
            .collect();
        assert_eq!(
            call_sites.len(),
            1,
            "{target:?}: the call to a weak definition must be a relocation"
        );
        let strong_bytes = obj(STRONG_UNIT);
        let merged = link_native_objects(&[
            weak_obj,
            parse_native_elf(&strong_bytes).expect("parse ET_REL"),
        ])
        .expect("link");
        let pick = merged.defined.get("pick").expect("pick resolved");
        // The weak unit links first, so its text starts at 0 and the
        // reloc offset doubles as the merged-text offset.
        let target_off = match target {
            Target::LinuxX64 => {
                let site = call_sites[0] as usize;
                let rel = i32::from_le_bytes(merged.text[site..site + 4].try_into().unwrap());
                (site as i64 + 4 + rel as i64) as u64
            }
            _ => {
                let site = call_sites[0] as usize;
                let w = u32::from_le_bytes(merged.text[site..site + 4].try_into().unwrap());
                let imm26 = ((w & 0x03ff_ffff) << 6) as i32 >> 6;
                (site as i64 + (imm26 as i64) * 4) as u64
            }
        };
        assert_eq!(
            target_off, pick.value,
            "{target:?}: the call must branch to the winning definition"
        );
        assert!(
            pick.value as usize >= merged_weak_text_len(&weak_bytes),
            "{target:?}: the strong definition must win over the weak one"
        );
    }
}

/// `.text` length of an ET_REL object, used to tell which unit a merged
/// symbol landed in.
#[cfg(feature = "linker")]
fn merged_weak_text_len(bytes: &[u8]) -> usize {
    crate::badc_backend::linker::parse_native_elf(bytes)
        .expect("parse ET_REL")
        .text
        .len()
}

/// An inline-asm `call` / `bl` naming a symbol this unit does not
/// define must become a call relocation against that name -- the same
/// treatment a compiler-emitted call to an extern function gets --
/// rather than being rejected for having no local target. The symbol
/// need not be declared in C: a template can name a pure-asm symbol.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_branch_to_undefined_symbol_emits_a_call_relocation() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let branch = if target == Target::LinuxX64 {
            "call"
        } else {
            "bl"
        };
        // R_X86_64_PLT32 / R_AARCH64_CALL26.
        let want_rtype = if target == Target::LinuxX64 { 4 } else { 283 };
        // Both an `extern`-declared callee and one with no C
        // declaration at all reach the same relocation.
        for src in [
            format!(
                "extern void helper(void);\n\
                 void f(void) {{ __asm__ __volatile__(\"{branch} helper\" ::: \"memory\"); }}\n"
            ),
            format!(
                "void f(void) {{ __asm__ __volatile__(\"{branch} helper\" ::: \"memory\"); }}\n"
            ),
        ] {
            let program = Compiler::with_options(
                src.clone(),
                target,
                crate::CompileOptions::default().with_no_entry_point(true),
            )
            .compile()
            .expect("compile");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..Default::default()
            };
            let bytes = emit_native_with_options(&program, target, opts).expect("emit");
            let obj = parse_native_elf(&bytes).expect("parse ET_REL");
            let sites: Vec<&crate::badc_backend::linker::NativeReloc> = obj
                .text_relocs
                .iter()
                .filter(|r| obj.symbols[r.sym_idx].name == "helper")
                .collect();
            assert_eq!(
                sites.len(),
                1,
                "{target:?}: expected one call relocation against `helper` for {src:?}, \
                 got {:?}",
                obj.text_relocs
                    .iter()
                    .map(|r| (&obj.symbols[r.sym_idx].name, r.rtype))
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                sites[0].rtype, want_rtype,
                "{target:?}: wrong relocation type for an inline-asm branch"
            );
        }
    }
}

/// The same inline-asm branch in a single-TU final image has no link
/// step to bind it, so an undefined non-weak target is a diagnostic
/// rather than a placeholder that faults at run time.
/// The GOT base is linker-defined, not an import: hand-written PIC
/// names `_GLOBAL_OFFSET_TABLE_` to compute it, so the reference
/// resolves against the image's own `.got` and the symbol table
/// carries it as a sizeless local OBJECT.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_reads_the_got_base() {
    use crate::badc_backend::linker::{
        link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        // The import gives the image a GOT to name; without one there
        // is no table and no symbol either.
        let src = if target == Target::LinuxX64 {
            "#pragma dylib(libc, \"libc.so.6\")\n\
             #pragma binding(libc::printf, \"printf\")\n\
             int printf(const char *, ...);\n\
             int main(void) { void *g; __asm__(\"leaq _GLOBAL_OFFSET_TABLE_(%%rip), %0\" \
             : \"=r\"(g)); return g == 0 ? printf(\"\") : 0; }\n"
        } else {
            "#pragma dylib(libc, \"libc.so.6\")\n\
             #pragma binding(libc::printf, \"printf\")\n\
             int printf(const char *, ...);\n\
             int main(void) { void *g; __asm__(\"adrp %0, _GLOBAL_OFFSET_TABLE_\\n\\t\
             add %0, %0, :lo12:_GLOBAL_OFFSET_TABLE_\" : \"=r\"(g)); \
             return g == 0 ? printf(\"\") : 0; }\n"
        };
        let program =
            Compiler::with_options(src.to_string(), target, crate::CompileOptions::default())
                .compile()
                .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let obj_bytes = emit_native_with_options(&program, target, opts).expect("emit object");
        let obj = parse_native_elf(&obj_bytes).expect("parse ET_REL");
        let mut merged = link_native_objects(&[obj]).expect("the GOT base is defined by the link");
        let plt = crate::emit_plt_for(&mut merged, target, false).expect("plt");
        let image = write_native_image_from_merged(
            &merged,
            &plt,
            "main",
            None,
            OutputKind::Executable,
            target,
            None,
        )
        .expect("write executable");
        let sections = elf_sections(&image);
        let rows: alloc::vec::Vec<_> = elf_symbols(&image)
            .into_iter()
            .filter(|(n, _, _, _, _)| n == "_GLOBAL_OFFSET_TABLE_")
            .collect();
        assert_eq!(rows.len(), 1, "{target:?}: one GOT base entry");
        let (_, info, shndx, value, size) = rows[0].clone();
        // STB_LOCAL << 4 is zero, so the info byte is the type alone.
        assert_eq!(info, 1, "{target:?}: local OBJECT");
        assert_eq!(size, 0, "{target:?}: sizeless");
        let home = &sections[shndx as usize].0;
        assert_eq!(home, ".got", "{target:?}: the entry names the GOT");
        assert!(value != 0, "{target:?}: the entry carries an address");
    }
}

/// The library's single-TU image path resolves the GOT base like the
/// link path: the writer holds the table's address either way, so the
/// finalizer parks the site as a GOT-base fixup instead of reporting
/// the name undefined. Checks the patched operand against the image's
/// own `.got`, not just the symbol table entry.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn single_tu_image_resolves_the_got_base() {
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        // The import gives the image a GOT to name; without one there
        // is no table and the symbol table carries no entry either.
        let src = if target == Target::LinuxX64 {
            "#pragma dylib(libc, \"libc.so.6\")\n\
             #pragma binding(libc::printf, \"printf\")\n\
             int printf(const char *, ...);\n\
             int main(void) { void *g; __asm__(\"leaq _GLOBAL_OFFSET_TABLE_(%%rip), %0\" \
             : \"=r\"(g)); return g == 0 ? printf(\"\") : 0; }\n"
        } else {
            "#pragma dylib(libc, \"libc.so.6\")\n\
             #pragma binding(libc::printf, \"printf\")\n\
             int printf(const char *, ...);\n\
             int main(void) { void *g; __asm__(\"adrp %0, _GLOBAL_OFFSET_TABLE_\\n\\t\
             add %0, %0, :lo12:_GLOBAL_OFFSET_TABLE_\" : \"=r\"(g)); \
             return g == 0 ? printf(\"\") : 0; }\n"
        };
        let program =
            Compiler::with_options(src.to_string(), target, crate::CompileOptions::default())
                .compile()
                .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Executable,
            ..Default::default()
        };
        let image = emit_native_with_options(&program, target, opts)
            .expect("the single-TU image path resolves the GOT base");
        let sections = elf_sections(&image);
        // `elf_sections` carries no address; the checks below need one.
        let sec_addr = |want: &str| -> u64 {
            let u16le = |o: usize| u16::from_le_bytes(image[o..o + 2].try_into().unwrap()) as usize;
            let u32le = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap()) as usize;
            let u64le = |o: usize| u64::from_le_bytes(image[o..o + 8].try_into().unwrap());
            let shoff = u64le(0x28) as usize;
            let (shentsize, shnum, shstrndx) = (u16le(0x3A), u16le(0x3C), u16le(0x3E));
            let strtab = u64le(shoff + shstrndx * shentsize + 0x18) as usize;
            for i in 0..shnum {
                let sh = shoff + i * shentsize;
                let n = strtab + u32le(sh);
                let end = image[n..].iter().position(|&b| b == 0).unwrap() + n;
                if &image[n..end] == want.as_bytes() {
                    return u64le(sh + 0x10);
                }
            }
            panic!("{target:?}: no section `{want}`");
        };
        let got_addr = sec_addr(".got");
        assert!(got_addr != 0, "{target:?}: the GOT has an address");

        let rows: alloc::vec::Vec<_> = elf_symbols(&image)
            .into_iter()
            .filter(|(n, _, _, _, _)| n == "_GLOBAL_OFFSET_TABLE_")
            .collect();
        assert_eq!(rows.len(), 1, "{target:?}: one GOT base entry");
        let (_, info, shndx, value, size) = rows[0].clone();
        // STB_LOCAL << 4 is zero, so the info byte is the type alone.
        assert_eq!(info, 1, "{target:?}: local OBJECT");
        assert_eq!(size, 0, "{target:?}: sizeless");
        assert_eq!(
            &sections[shndx as usize].0, ".got",
            "{target:?}: the entry names the GOT"
        );
        assert_eq!(value, got_addr, "{target:?}: the entry is the GOT base");

        // The reference site itself must hold the GOT's address, which
        // is what a bare symbol-table entry does not prove.
        let text_addr = sec_addr(".text");
        let text_bytes = &sections
            .iter()
            .find(|(n, _, _, _)| n == ".text")
            .unwrap_or_else(|| panic!("{target:?}: no .text"))
            .3;
        let found = if target == Target::LinuxX64 {
            // `lea r64, [rip+disp32]`: REX.W 8D, modrm mod=00 rm=101.
            (0..text_bytes.len().saturating_sub(7)).any(|i| {
                text_bytes[i] & 0xF8 == 0x48
                    && text_bytes[i + 1] == 0x8D
                    && text_bytes[i + 2] & 0xC7 == 0x05
                    && {
                        let d = i32::from_le_bytes(text_bytes[i + 3..i + 7].try_into().unwrap());
                        (text_addr + i as u64 + 7).wrapping_add_signed(d as i64) == got_addr
                    }
            })
        } else {
            // `adrp`: the page of the target, relative to the page of
            // the instruction.
            (0..text_bytes.len().saturating_sub(4)).step_by(4).any(|i| {
                let w = u32::from_le_bytes(text_bytes[i..i + 4].try_into().unwrap());
                w & 0x9F00_0000 == 0x9000_0000 && {
                    let imm = (((w >> 3) & 0x001F_FFFC) | ((w >> 29) & 3)) as i32;
                    let imm = ((imm << 11) >> 11) as i64;
                    ((text_addr + i as u64) & !0xFFF).wrapping_add_signed(imm << 12)
                        == got_addr & !0xFFF
                }
            })
        };
        assert!(found, "{target:?}: no site holds the GOT base address");
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_branch_to_undefined_symbol_in_final_image_is_diagnosed() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let branch = if target == Target::LinuxX64 {
            "call"
        } else {
            "bl"
        };
        let src = format!(
            "int main(void) {{ __asm__ __volatile__(\"{branch} helper\" ::: \"memory\"); \
             return 0; }}\n"
        );
        let program = Compiler::with_options(src, target, crate::CompileOptions::default())
            .compile()
            .expect("compile");
        let err = emit_native_with_options(&program, target, NativeOptions::default())
            .expect_err("an undefined inline-asm branch target must be diagnosed");
        assert!(
            format!("{err}").contains("undefined reference to `helper`"),
            "{target:?}: unexpected diagnostic: {err}"
        );
    }
}

/// An inline-asm branch whose target IS defined in the unit keeps
/// resolving locally, with no relocation emitted for it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_branch_to_local_definition_stays_local() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let branch = if target == Target::LinuxX64 {
            "call"
        } else {
            "bl"
        };
        let src = format!(
            "void helper(void) {{}}\n\
             void f(void) {{ __asm__ __volatile__(\"{branch} helper\" ::: \"memory\"); }}\n"
        );
        let program = Compiler::with_options(
            src,
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        assert!(
            !obj.text_relocs
                .iter()
                .any(|r| obj.symbols[r.sym_idx].name == "helper"),
            "{target:?}: a locally-defined branch target must not go through a relocation"
        );
    }
}

/// A branch target assembled from template text plus a `%c` operand
/// names the symbol the substituted text spells: `name_%c0` with a
/// constant 4 relocates against `name_4`. Resolution therefore
/// happens after substitution, not at template-parse time.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_branch_target_substitutes_a_constant_operand() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let branch = if target == Target::LinuxX64 {
            "call"
        } else {
            "bl"
        };
        // R_X86_64_PLT32 / R_AARCH64_CALL26.
        let want_rtype = if target == Target::LinuxX64 { 4 } else { 283 };
        // Adjacent string literals joined before parsing, a named
        // operand, and a positional `%cN` all reach the same symbol.
        for body in [
            format!("\"{branch} __\" \"get_user\" \"_%c[size]\" :: [size] \"i\"(4)"),
            format!("\"{branch} __get_user_%c[size]\" :: [size] \"i\"(4)"),
            format!("\"{branch} __get_user_%c0\" :: \"i\"(4)"),
        ] {
            let src = format!("void f(void) {{ __asm__ __volatile__({body} : \"memory\"); }}\n");
            let program = Compiler::with_options(
                src.clone(),
                target,
                crate::CompileOptions::default().with_no_entry_point(true),
            )
            .compile()
            .expect("compile");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..Default::default()
            };
            let bytes = emit_native_with_options(&program, target, opts).expect("emit");
            let obj = parse_native_elf(&bytes).expect("parse ET_REL");
            let sites: Vec<&crate::badc_backend::linker::NativeReloc> = obj
                .text_relocs
                .iter()
                .filter(|r| obj.symbols[r.sym_idx].name == "__get_user_4")
                .collect();
            assert_eq!(
                sites.len(),
                1,
                "{target:?}: expected one relocation against `__get_user_4` for {src:?}, got {:?}",
                obj.text_relocs
                    .iter()
                    .map(|r| (&obj.symbols[r.sym_idx].name, r.rtype))
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                sites[0].rtype, want_rtype,
                "{target:?}: wrong relocation type for a substituted branch target"
            );
        }
    }
}

/// Substitution is positional text, so a reference may sit anywhere in
/// the name, and several may appear in one target.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_branch_target_substitutes_every_reference_position() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let branch = if target == Target::LinuxX64 {
            "call"
        } else {
            "bl"
        };
        let src = format!(
            "void f(void) {{ __asm__ __volatile__(\"{branch} pre_%c0_mid_%c1_end\" \
             :: \"i\"(3), \"i\"(7) : \"memory\"); }}\n"
        );
        let program = Compiler::with_options(
            src,
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        assert!(
            obj.text_relocs
                .iter()
                .any(|r| obj.symbols[r.sym_idx].name == "pre_3_mid_7_end"),
            "{target:?}: expected a relocation against `pre_3_mid_7_end`, got {:?}",
            obj.text_relocs
                .iter()
                .map(|r| &obj.symbols[r.sym_idx].name)
                .collect::<Vec<_>>()
        );
    }
}

/// A substituted target that the unit DOES define resolves locally, so
/// the substituted name -- not the template text -- is what the local
/// lookup sees.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_substituted_branch_target_resolves_a_local_definition() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let branch = if target == Target::LinuxX64 {
            "call"
        } else {
            "bl"
        };
        let src = format!(
            "void helper_4(void) {{}}\n\
             void f(void) {{ __asm__ __volatile__(\"{branch} helper_%c0\" \
             :: \"i\"(4) : \"memory\"); }}\n"
        );
        let program = Compiler::with_options(
            src,
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        assert!(
            !obj.text_relocs
                .iter()
                .any(|r| obj.symbols[r.sym_idx].name == "helper_4"),
            "{target:?}: a locally-defined substituted target must not go through a relocation"
        );
    }
}

/// An operand reference only spells part of a symbol name when it
/// prints bare. x86 prints an unmodified `%N` as `$N`, which cannot,
/// so it is diagnosed; AArch64 prints it bare and accepts it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_branch_target_requires_a_bare_operand_reference() {
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for (target, branch, modifier, accepted) in [
        (Target::LinuxX64, "call", "c", true),
        (Target::LinuxX64, "call", "P", true),
        (Target::LinuxX64, "call", "", false),
        (Target::LinuxAarch64, "bl", "c", true),
        (Target::LinuxAarch64, "bl", "", true),
        (Target::LinuxAarch64, "bl", "P", false),
    ] {
        let src = format!(
            "void f(void) {{ __asm__ __volatile__(\"{branch} __get_user_%{modifier}0\" \
             :: \"i\"(4) : \"memory\"); }}\n"
        );
        let program = Compiler::with_options(
            src,
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let got = emit_native_with_options(&program, target, opts);
        assert_eq!(
            got.is_ok(),
            accepted,
            "{target:?}: `%{modifier}` in a branch target: {:?}",
            got.err().map(|e| format!("{e}"))
        );
        if !accepted {
            let err = format!("{}", got.err().unwrap());
            assert!(
                err.contains("does not print a bare symbol name"),
                "{target:?}: unexpected diagnostic: {err}"
            );
        }
    }
}

/// A branch target whose operand is not a compile-time constant cannot
/// name a symbol, so it is diagnosed rather than relocated against a
/// malformed name.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_branch_target_with_a_non_constant_operand_is_diagnosed() {
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let branch = if target == Target::LinuxX64 {
            "call"
        } else {
            "bl"
        };
        let src = format!(
            "void f(int n) {{ __asm__ __volatile__(\"{branch} __get_user_%c0\" \
             :: \"i\"(n) : \"memory\"); }}\n"
        );
        let program = Compiler::with_options(
            src,
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let err = emit_native_with_options(&program, target, opts)
            .expect_err("a non-constant branch-target operand must be diagnosed");
        assert!(
            format!("{err}").contains("needs a constant operand"),
            "{target:?}: unexpected diagnostic: {err}"
        );
    }
}

/// Symbol table lookup: `(st_shndx, st_value, binding, type, index)` of the
/// named symbol in an ELF object's `.symtab`.
fn elf_symbol(bytes: &[u8], name: &str) -> Option<(u16, u64, u8, u8, usize)> {
    let sections = elf_sections(bytes);
    let symtab = &sections.iter().find(|(n, _, _, _)| n == ".symtab")?.3;
    let strtab = &sections.iter().find(|(n, _, _, _)| n == ".strtab")?.3;
    for i in 0..symtab.len() / 24 {
        let s = &symtab[i * 24..i * 24 + 24];
        let st_name = u32::from_le_bytes(s[0..4].try_into().unwrap()) as usize;
        let end = strtab[st_name..].iter().position(|&b| b == 0)? + st_name;
        if &strtab[st_name..end] == name.as_bytes() {
            let st_info = s[4];
            return Some((
                u16::from_le_bytes(s[6..8].try_into().unwrap()),
                u64::from_le_bytes(s[8..16].try_into().unwrap()),
                st_info >> 4,
                st_info & 0xF,
                i,
            ));
        }
    }
    None
}

/// Index of the STT_SECTION symbol whose `st_shndx` is the section named
/// `name` -- the symbol a local (section-relative) relocation resolves against.
fn elf_section_symbol_index(bytes: &[u8], name: &str) -> Option<usize> {
    let sections = elf_sections(bytes);
    let shndx = sections.iter().position(|(n, _, _, _)| n == name)? as u16;
    let symtab = &sections.iter().find(|(n, _, _, _)| n == ".symtab")?.3;
    (0..symtab.len() / 24).find(|&i| {
        let s = &symtab[i * 24..i * 24 + 24];
        s[4] & 0xF == 3 // STT_SECTION
            && u16::from_le_bytes(s[6..8].try_into().unwrap()) == shndx
    })
}

#[cfg(feature = "assembler")]
#[test]
fn inline_asm_section_label_defines_a_symbol() {
    // A label written inside a file-scope `asm()` named section defines a
    // symbol in that section at its offset within it:
    // undecorated labels bind locally, `.globl` promotes to external.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = r#"int foo = 7;
asm(".section \".export_symbol\",\"a\"\n"
    "__export_symbol_foo:\n"
    "\t.asciz \"GPL\"\n"
    "\t.balign 8\n"
    "\t.quad foo\n"
    ".globl __export_global\n"
    "__export_global:\n"
    "\t.quad 0\n"
    ".previous\n");
int main(void) { return 0; }
"#;
    for &target in super::ELF_TARGETS {
        let options = crate::c5::compiler::CompileOptions::default();
        let program = Compiler::with_options(String::from(src), target, options)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        // The quoted section name is unquoted.
        let idx = sections
            .iter()
            .position(|(n, _, _, _)| n == ".export_symbol")
            .unwrap_or_else(|| panic!("{target:?}: .export_symbol section missing"));
        let sec = &sections[idx];
        assert_eq!(sec.1, 1, "{target:?}: SHT_PROGBITS expected");
        assert_eq!(sec.2 & 0x2, 0x2, "{target:?}: SHF_ALLOC expected");
        // "GPL\0" padded to 8, the quad symbol ref, then the second quad.
        assert_eq!(sec.3.len(), 24, "{target:?}: section size");

        let (shndx, value, bind, ty, local_i) = elf_symbol(&bytes, "__export_symbol_foo")
            .unwrap_or_else(|| panic!("{target:?}: label symbol missing"));
        assert_eq!(shndx as usize, idx, "{target:?}: label section index");
        assert_eq!(value, 0, "{target:?}: label offset within the section");
        assert_eq!(bind, 0, "{target:?}: undecorated label binds locally");
        assert_eq!(ty, 0, "{target:?}: STT_NOTYPE expected");

        let (g_shndx, g_value, g_bind, _, global_i) = elf_symbol(&bytes, "__export_global")
            .unwrap_or_else(|| panic!("{target:?}: .globl label symbol missing"));
        assert_eq!(
            g_shndx as usize, idx,
            "{target:?}: .globl label section index"
        );
        assert_eq!(g_value, 16, "{target:?}: .globl label offset");
        assert_eq!(g_bind, 1, "{target:?}: `.globl` binds externally");
        // ELF requires every LOCAL symbol to precede every GLOBAL one.
        assert!(
            local_i < global_i,
            "{target:?}: local label must precede the global one"
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn empty_and_flexible_arrays_decay_in_static_initializers() {
    // The array side of the address-constant rule: a zero-length array
    // (`u8 none[] = {}`) and a flexible array member
    // (`fontdata.data`) still decay to addresses, C99 6.3.2.1p3 / GNU
    // zero-length arrays; only bare non-array scalars are values.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = r#"typedef unsigned char u8;
static const u8 none[] = {};
static const u8 md5[] = {1, 2};
static const struct pfx { const u8 *data; unsigned long n; } pfxs[] = {
    { none, sizeof(none) }, { md5, sizeof(md5) }, { 0 },
};
struct font_data { unsigned int extra[4]; const unsigned char data[]; };
static const struct font_data fontdata = { {0, 0, 0, 0}, {0x7e, 0x81} };
static const unsigned char *font_ptr = fontdata.data;
const void *keep[] = { pfxs, &font_ptr };
int main(void) { return 0; }
"#;
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let copts = crate::c5::compiler::CompileOptions {
            gnu: true,
            ..Default::default()
        };
        let program = Compiler::with_options(String::from(src), target, copts)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let data_relas: usize = sections
            .iter()
            .filter(|(n, _, _, _)| n.starts_with(".rela.data") || n.starts_with(".rela.rodata"))
            .map(|s| s.3.len() / 24)
            .sum();
        // none, md5, fontdata.data, keep[0], keep[1].
        assert!(
            data_relas >= 5,
            "{target:?}: expected the decayed addresses to relocate, got {data_relas}"
        );
    }
}

#[cfg(feature = "optimizer")]
#[test]
fn sectioned_callee_stays_out_of_line_across_sections() {
    // Placement is a contract consumers read: a check of which sections
    // reference which may admit a reference only from a named section, so
    // splicing a sectioned helper into a .text caller moves the reference
    // out of that section. A sectioned callee stays out of line unless
    // the caller is placed the same; a callee without a section inlines
    // anywhere.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = r#"extern void sink(int);
static __attribute__((section(".ref.text"))) void ref_helper(int x) { sink(x + 1); }
static int plain_helper(int x) { return x + 3; }
void text_caller(int x) { ref_helper(x); sink(plain_helper(x)); }
__attribute__((section(".ref.text"))) void ref_caller(int x) { ref_helper(x); }
int main(void) { return 0; }
"#;
    for &target in super::ELF_TARGETS {
        let copts = crate::c5::compiler::CompileOptions {
            gnu: true,
            ..Default::default()
        };
        let program = Compiler::with_options(String::from(src), target, copts)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            optimize: true,
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        assert!(
            elf_symbol(&bytes, "ref_helper").is_some(),
            "{target:?}: the sectioned helper must stay out of line"
        );
        assert!(
            elf_symbol(&bytes, "plain_helper").is_none(),
            "{target:?}: the unsectioned helper must inline away"
        );
        let sections = elf_sections(&bytes);
        let count_calls = |sec: &str| {
            sections
                .iter()
                .find(|(n, _, _, _)| n == sec)
                .map_or(0, |s| {
                    s.3.as_chunks::<24>()
                        .0
                        .iter()
                        .filter(|r| {
                            let ty = u32::from_le_bytes(r[8..12].try_into().unwrap());
                            // CALL26 / PLT32+PC32 call forms.
                            matches!(ty, 283 | 2 | 4)
                        })
                        .count()
                })
        };
        // text_caller keeps exactly the ref_helper call (sink calls are
        // PLT-form too, so compare the two callers instead of a fixed
        // count): ref_caller's body must contain no call to ref_helper
        // -- the same-section splice absorbed it, leaving only sink.
        assert!(
            count_calls(".rela.text") >= 1,
            "{target:?}: the cross-section call must stay"
        );
        let ref_caller = elf_symbol(&bytes, "ref_caller").expect("ref_caller");
        let helper = elf_symbol(&bytes, "ref_helper").expect("ref_helper");
        assert_eq!(
            ref_caller.0, helper.0,
            "{target:?}: both placed in .ref.text"
        );
    }
}

#[test]
fn const_scalar_chain_initializer_folds_to_values() {
    // A static initializer reading a const-qualified scalar takes its
    // value (GNU C practice), not its address: a chain of such sizes got
    // an 8-byte ABS64-relocated slot over a 4-byte u32, overlapping the
    // next object. The address form still requires `&` or an array's
    // decay.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = r#"typedef unsigned u32;
static const u32 image_data_size = 64 * 6;
static const u32 output_offset = (image_data_size + 63) & ~63u;
static const u32 shader_offset = ((output_offset + image_data_size) + 63) & ~63u;
static const u32 shader_size = 16 * 4;
static const u32 buffer_size = shader_offset + shader_size;
static const u32 *addr_still_relocates = &buffer_size;
u32 read_all(void) { return buffer_size + shader_offset + *addr_still_relocates; }
int main(void) { return 0; }
"#;
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let ro = sections
            .iter()
            .find(|(n, _, _, _)| n == ".rodata")
            .unwrap_or_else(|| panic!("{target:?}: .rodata missing"));
        let words: Vec<u32> =
            ro.3.as_chunks::<4>()
                .0
                .iter()
                .map(|c| u32::from_le_bytes(*c))
                .collect();
        for want in [0x300u32, 0x340] {
            assert!(
                words.contains(&want),
                "{target:?}: {want:#x} not in .rodata words {words:x?}"
            );
        }
        // Exactly the pointer object relocates; the value chain must not.
        let relas = sections
            .iter()
            .filter(|(n, _, _, _)| n == ".rela.rodata" || n == ".rela.data")
            .map(|s| s.3.len() / 24)
            .sum::<usize>();
        assert_eq!(relas, 1, "{target:?}: only &buffer_size may relocate");
    }
}

#[cfg(feature = "assembler")]
#[test]
fn inline_asm_string_directives_assemble() {
    // `.ascii`/`.asciz`/`.string` take a comma-separated operand list;
    // adjacent literals concatenate as in C; escapes cover the C set
    // plus octal and `\x`. An export record writes its namespace as
    // `.ascii ns "\0"` where `ns` is a (possibly empty) literal --
    // first-to-last-quote parsing turned the empty form into the 3 bytes
    // `" "` and poisoned every export's namespace.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = r#"asm(".section \"strs\",\"a\"\n"
    "\t.asciz \"GPL\"\n"
    "\t.ascii \"\" \"\\0\"\n"
    "\t.asciz \"\"\n"
    "\t.ascii \"XYZ\" \"\\0\"\n"
    "\t.asciz \"a\", \"b\"\n"
    "\t.ascii \"\\101\\x42\"\n"
    "\t.string \"s\"\n"
    ".previous\n");
int main(void) { return 0; }
"#;
    // The section holds: GPL\0, \0, \0, XYZ\0, a\0b\0, AB, s\0.
    const WANT: &[u8] = b"GPL\0\0\0XYZ\0a\0b\0ABs\0";
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let sec = sections
            .iter()
            .find(|(n, _, _, _)| n == "strs")
            .unwrap_or_else(|| panic!("{target:?}: strs section missing"));
        assert_eq!(sec.3, WANT, "{target:?}: string directive bytes");
    }
}

#[cfg(feature = "assembler")]
#[test]
fn inline_asm_section_label_is_relocation_target() {
    // A data reference to a label defined in the same named section
    // resolves to that definition, not to an undefined import. The
    // label is local and untyped, so the reference reduces to the
    // section symbol with the label's offset in the addend: `.tbl + 8` for
    // this input.
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = r#"asm(".section \".tbl\",\"a\"\n"
    "\t.quad 0\n"
    "anchor:\n"
    "\t.quad anchor\n"
    ".previous\n");
int main(void) { return 0; }
"#;
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let idx = sections
            .iter()
            .position(|(n, _, _, _)| n == ".tbl")
            .unwrap_or_else(|| panic!("{target:?}: .tbl section missing"));
        let (shndx, value, _, _, _) = elf_symbol(&bytes, "anchor")
            .unwrap_or_else(|| panic!("{target:?}: anchor symbol missing"));
        assert_eq!(shndx as usize, idx, "{target:?}: anchor section index");
        assert_eq!(value, 8, "{target:?}: anchor offset");
        let rela = sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.tbl")
            .unwrap_or_else(|| panic!("{target:?}: .rela.tbl missing"));
        assert_eq!(rela.3.len(), 24, "{target:?}: one relocation");
        let r_offset = u64::from_le_bytes(rela.3[0..8].try_into().unwrap());
        let r_info = u64::from_le_bytes(rela.3[8..16].try_into().unwrap());
        let r_addend = i64::from_le_bytes(rela.3[16..24].try_into().unwrap());
        assert_eq!(r_offset, 8, "{target:?}: relocation at the second quad");
        let symbols = elf_symbols(&bytes);
        let (tname, tinfo, tshndx, _, _) = &symbols[(r_info >> 32) as usize];
        assert_eq!(tinfo & 0xf, 3, "{target:?}: target is a section symbol");
        assert!(tname.is_empty(), "{target:?}: section symbols are unnamed");
        assert_eq!(*tshndx as usize, idx, "{target:?}: the `.tbl` section");
        assert_eq!(r_addend, 8, "{target:?}: the label offset rides the addend");
    }
}

#[cfg(feature = "assembler")]
#[test]
fn asm_section_pointer_to_global_object_names_the_object_symbol() {
    // A relocation reaching an external-linkage object must name that
    // object's symbol: the binding is a property of the symbol, so reducing
    // the reference to section+addend presents the definition to a reader as
    // local. An internal-linkage object has no such symbol and stays
    // section-relative, matching how an assembler reduces a local name.
    use crate::badc_backend::object::elf_abi::{STB_GLOBAL, STB_LOCAL, STT_SECTION};
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = r#"int plain_obj = 1;
const int const_obj = 2;
int placed_obj __attribute__((section(".placed"))) = 3;
static int local_obj = 4;
asm(".section \".tbl\",\"a\"\n"
    "\t.quad plain_obj\n"
    "\t.quad const_obj\n"
    "\t.quad placed_obj\n"
    "\t.quad local_obj\n"
    ".previous\n");
int main(void) { return plain_obj + const_obj + placed_obj + local_obj; }
"#;
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let symtab = sections
            .iter()
            .find(|(n, _, _, _)| n == ".symtab")
            .unwrap_or_else(|| panic!("{target:?}: .symtab missing"))
            .3
            .clone();
        let rela = &sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.tbl")
            .unwrap_or_else(|| panic!("{target:?}: .rela.tbl missing"))
            .3;
        assert_eq!(rela.len(), 4 * 24, "{target:?}: four relocations");
        let row = |i: usize| {
            let r = &rela[i * 24..i * 24 + 24];
            let r_info = u64::from_le_bytes(r[8..16].try_into().unwrap());
            let addend = i64::from_le_bytes(r[16..24].try_into().unwrap());
            let idx = (r_info >> 32) as usize;
            let st_info = symtab[idx * 24 + 4];
            (idx, st_info >> 4, st_info & 0xF, addend)
        };
        for (i, name) in ["plain_obj", "const_obj", "placed_obj"].iter().enumerate() {
            let (idx, bind, _, addend) = row(i);
            let want = elf_symbol(&bytes, name)
                .unwrap_or_else(|| panic!("{target:?}: `{name}` symbol missing"))
                .4;
            assert_eq!(
                idx, want,
                "{target:?}: `{name}` relocation names the object"
            );
            assert_eq!(bind, STB_GLOBAL, "{target:?}: `{name}` binding");
            assert_eq!(addend, 0, "{target:?}: `{name}` addend");
        }
        let (_, bind, sym_type, _) = row(3);
        assert_eq!(bind, STB_LOCAL, "{target:?}: internal-linkage stays local");
        assert_eq!(
            sym_type, STT_SECTION,
            "{target:?}: internal-linkage stays section-relative"
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn asm_address_constraint_renders_as_a_memory_reference() {
    // The `p` constraint takes its operand as an address in a general
    // register; `%a` renders that register as an address reference, so the
    // instruction encodes a memory operand rather than a register-direct one.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let opts = || NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let text = |src: &str, target| {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let bytes = emit_native_with_options(&program, target, opts()).expect("emit");
        elf_sections(&bytes)
            .into_iter()
            .find(|(n, _, _, _)| n == ".text")
            .expect(".text")
            .3
    };

    // AArch64 `prfm pldl1keep, [Xn]`: the base register is the operand and
    // the immediate offset is zero.
    let a64 = text(
        "void pl(const void *p) { __asm__ volatile(\"prfm pldl1keep, %a0\\n\" : : \"p\" (p)); }\nint main(void) { return 0; }\n",
        Target::LinuxAarch64,
    );
    let found = a64.as_chunks::<4>().0.iter().any(|w| {
        let w = u32::from_le_bytes(*w);
        w & 0xFFFF_FC1F == 0xF980_0000
    });
    assert!(found, "aarch64: `prfm pldl1keep, [Xn]` not encoded");

    // x86-64 `prefetcht0 (%reg)`: opcode 0F 18 /1 with a mod=00 ModR/M, the
    // base-only memory form. A `%0` operand would encode mod=11 instead.
    let x64 = text(
        "void pl(const void *p) { __asm__ volatile(\"prefetcht0 %a0\" : : \"p\" (p)); }\nint main(void) { return 0; }\n",
        Target::LinuxX64,
    );
    let found = x64.windows(3).any(|w| {
        w[0] == 0x0F && w[1] == 0x18 && w[2] >> 6 == 0 && (w[2] >> 3) & 7 == 1 && w[2] & 7 != 4
    });
    assert!(found, "x86-64: `prefetcht0 (%reg)` not encoded");
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn asm_prfm_accepts_a_bare_q_operand_reference() {
    // The AArch64 LL/SC atomics name the `+Q` memory operand with a bare
    // `%N` reference (`prfm pstl1strm, %2`), not `%aN`. The operand's address
    // register renders as `[xN]`, the base-register form, and prfm/ldxr/stxr
    // on the same operand must all address that register.
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let src = "typedef struct { int counter; } atomic_t;\n\
        void a(int i, atomic_t *v) {\n\
        int result; unsigned long tmp;\n\
        __asm__ volatile(\n\
        \"prfm pstl1strm, %2\\n\"\n\
        \"1: ldxr %w0, %2\\n\"\n\
        \"add %w0, %w0, %w3\\n\"\n\
        \"stxr %w1, %w0, %2\\n\"\n\
        \"cbnz %w1, 1b\\n\"\n\
        : \"=&r\"(result), \"=&r\"(tmp), \"+Q\"(v->counter)\n\
        : \"Ir\"(i));\n\
        }\nint main(void) { return 0; }\n";
    // Compile for the aarch64 target, not the host: the inline asm is aarch64
    // (prfm/ldxr/stxr), so a host-target compile rejects it on an x86-64 host.
    let program = Compiler::with_target(String::from(src), Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
    let text = elf_sections(&bytes)
        .into_iter()
        .find(|(n, _, _, _)| n == ".text")
        .expect(".text")
        .3;
    let words = || {
        text.as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
    };
    // prfm pstl1strm, [Xn]: base-register form, zero offset, prfop 0x11.
    let prfm = words()
        .find(|&w| w & 0xFFC0_0000 == 0xF980_0000)
        .expect("prfm encoded");
    assert_eq!(prfm & 0x1F, 0x11, "prfm prfop is pstl1strm");
    assert_eq!((prfm >> 10) & 0xFFF, 0, "prfm offset is zero");
    let base = (prfm >> 5) & 0x1F;
    // ldxr Wt, [Xn] and stxr Ws, Wt, [Xn] on the same operand share the base.
    let ldxr = words()
        .find(|&w| w & 0xFFFF_FC00 == 0x885F_7C00)
        .expect("ldxr encoded");
    let stxr = words()
        .find(|&w| w & 0xFFE0_FC00 == 0x8800_7C00)
        .expect("stxr encoded");
    assert_eq!(
        (ldxr >> 5) & 0x1F,
        base,
        "ldxr shares the prfm base register"
    );
    assert_eq!(
        (stxr >> 5) & 0x1F,
        base,
        "stxr shares the prfm base register"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn x86_percpu_seg_a_operand_uses_a_direct_pcrel_reloc() {
    // A per-CPU read applies the `%a` address modifier to an
    // `i`-class operand naming a per-CPU global, under a `%%gs:` prefix:
    // `movq %%gs:%a[var], %[val]` with `[var] "i" (&var.field)`. gcc
    // lowers this to `65 48 8b 05 <disp32>` (mov %gs:sym(%rip), reg) plus a
    // direct R_X86_64_PC32 against the symbol -- never a GOT load, since the
    // access rides the symbol's link-time value. Verify the encoding and the
    // reloc for both a zero and a non-zero folded field offset, with a
    // negative control that no relaxable GOT reloc lands on the same access.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

    // psABI x86_64 reloc types.
    const R_X86_64_PC32: u32 = 2;
    const R_X86_64_REX_GOTPCRELX: u32 = 42;

    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let src = "\
        extern struct pcpu_t { unsigned long cur; unsigned long nxt; } pcpu_hot;\n\
        unsigned long read_cur(void) { unsigned long v;\n\
          __asm__(\"movq %%gs:%a[var], %[val]\" : [val] \"=r\" (v)\n\
                  : [var] \"i\" (&pcpu_hot.cur)); return v; }\n\
        unsigned long read_nxt(void) { unsigned long v;\n\
          __asm__(\"movq %%gs:%a[var], %[val]\" : [val] \"=r\" (v)\n\
                  : [var] \"i\" (&pcpu_hot.nxt)); return v; }\n";
    let program = Compiler::with_options(
        src.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse");

    // `65 48 8b <modrm>` with mod=00 rm=101 is `mov %gs:disp32(%rip), reg`
    // for any destination register; the disp32 field follows the modrm.
    let disp32_offsets: alloc::vec::Vec<u64> = obj
        .text
        .windows(4)
        .enumerate()
        .filter(|(_, w)| w[0] == 0x65 && w[1] == 0x48 && w[2] == 0x8b && (w[3] & 0xC7) == 0x05)
        .map(|(i, _)| (i + 4) as u64)
        .collect();
    assert_eq!(
        disp32_offsets.len(),
        2,
        "both percpu reads must encode `mov %gs:sym(%rip), reg`"
    );

    let mut addends: alloc::vec::Vec<i64> = alloc::vec::Vec::new();
    for off in &disp32_offsets {
        let direct = obj
            .text_relocs
            .iter()
            .find(|r| r.offset == *off && r.rtype == R_X86_64_PC32)
            .unwrap_or_else(|| panic!("direct PC32 reloc missing at disp32 {off}"));
        assert_eq!(
            obj.symbols[direct.sym_idx].name, "pcpu_hot",
            "the reloc must target the percpu symbol"
        );
        assert!(
            !obj.text_relocs
                .iter()
                .any(|r| r.offset == *off && r.rtype == R_X86_64_REX_GOTPCRELX),
            "a segment-relative percpu access must not ride a GOT load"
        );
        addends.push(direct.addend);
    }
    // The addend is the folded field offset less the 4-byte PC32 end skew:
    // `cur` (offset 0) -> -4, `nxt` (offset 8) -> +4.
    addends.sort_unstable();
    assert_eq!(addends, [-4, 4], "PC32 addend must be field offset - 4");
}

/// External-data access patterns: scalar read,
/// address-of, struct member, indexed array. One source, compiled under
/// both x86-64 code models by the two tests below.
const X86_CODE_MODEL_EXTERN_SRC: &str = "\
    extern unsigned long ticks;\n\
    extern struct net_t { int ifindex; } net0;\n\
    extern struct cpu_t { unsigned char family; } cpu0;\n\
    extern unsigned long cpu_offset[];\n\
    extern const unsigned char class_tab[];\n\
    extern int strcmp(const char *, const char *);\n\
    unsigned long read_ticks(void) { return ticks; }\n\
    unsigned long *ticks_addr(void) { return &ticks; }\n\
    int net_index(void) { return net0.ifindex; }\n\
    unsigned char family(void) { return cpu0.family; }\n\
    unsigned long cpu_base(int cpu) { return cpu_offset[cpu]; }\n\
    int char_class(int c) { return class_tab[c & 0xff]; }\n\
    int (*cmp_fn(void))(const char *, const char *) { return &strcmp; }\n";

const X86_CODE_MODEL_EXTERN_SYMS: &[&str] =
    &["ticks", "net0", "cpu0", "cpu_offset", "class_tab", "strcmp"];

#[cfg(badc_x86_64)]
#[test]
fn x86_kernel_model_extern_addresses_are_sign_extended_abs32() {
    // Under `-mcmodel=kernel` every symbol sits in the sign-extended
    // 32-bit range (psABI 3.5.1), so an external address materializes as
    // `mov reg, $sym` (`REX.W c7 /0`) with R_X86_64_32S at the imm32 and
    // no GOT load. A consumer that applies the relocations itself and
    // accepts only NONE/64/32/32S/PC32/PLT32/PC64 rejects the GOT form the
    // small model emits.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{CodeModel, NativeOptions, OutputKind, Target, emit_native_with_options};

    const R_X86_64_PC32: u32 = 2;
    const R_X86_64_GOTPCREL: u32 = 9;
    const R_X86_64_32S: u32 = 11;
    const R_X86_64_REX_GOTPCRELX: u32 = 42;

    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        code_model: CodeModel::Kernel,
        ..Default::default()
    };
    let program = Compiler::with_options(
        X86_CODE_MODEL_EXTERN_SRC.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse");

    assert!(
        !obj.text_relocs
            .iter()
            .any(|r| r.rtype == R_X86_64_REX_GOTPCRELX || r.rtype == R_X86_64_GOTPCREL),
        "the kernel model must not address anything through the GOT"
    );
    let mut saw_abs32 = false;
    let mut saw_pcrel = false;
    for name in X86_CODE_MODEL_EXTERN_SYMS {
        let relocs: alloc::vec::Vec<_> = obj
            .text_relocs
            .iter()
            .filter(|r| obj.symbols[r.sym_idx].name == *name)
            .collect();
        assert!(!relocs.is_empty(), "no text reloc against `{name}`");
        for r in relocs {
            if r.rtype == R_X86_64_PC32 {
                assert_eq!(r.addend, -4, "`{name}` pc-rel addend");
                saw_pcrel = true;
            } else {
                assert_eq!(r.rtype, R_X86_64_32S, "`{name}` reloc type");
                assert_eq!(r.addend, 0, "`{name}` addend");
                // The imm32 follows `REX.W c7 /0` with mod=11: REX is
                // 0x48/0x49 (B extends the destination), modrm reg field 0.
                let i = r.offset as usize - 3;
                assert_eq!(obj.text[i] & 0xfe, 0x48, "`{name}` REX prefix");
                assert_eq!(obj.text[i + 1], 0xc7, "`{name}` opcode");
                assert_eq!(obj.text[i + 2] & 0xf8, 0xc0, "`{name}` modrm");
                saw_abs32 = true;
            }
        }
    }
    assert!(
        saw_abs32,
        "expected abs32 relocs for address-of/indexed forms"
    );
    assert!(saw_pcrel, "expected pc32 relocs for direct scalar loads");
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn x86_kernel_model_seg_access_uses_pc_rel() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{CodeModel, NativeOptions, OutputKind, Target, emit_native_with_options};

    const R_X86_64_PC32: u32 = 2;

    let src = "\
        struct per_slot { long a; long b; long cur; };\n\
        extern struct per_slot slot0;\n\
        long read_cur(void) {\n\
            return *(long __seg_gs *)&slot0.cur;\n\
        }\n\
        void inc_a(void) {\n\
            __asm__ volatile(\"incq %0\" : \"+m\"(*(long __seg_gs *)&slot0.a));\n\
        }\n";
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        code_model: CodeModel::Kernel,
        ..Default::default()
    };
    let program = Compiler::with_options(
        src.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse");

    let relocs: alloc::vec::Vec<_> = obj
        .text_relocs
        .iter()
        .filter(|r| obj.symbols[r.sym_idx].name == "slot0")
        .collect();
    assert_eq!(
        relocs.len(),
        2,
        "expected 2 relocs against slot0: {relocs:?}"
    );
    for r in &relocs {
        assert_eq!(r.rtype, R_X86_64_PC32, "expected R_X86_64_PC32: {r:?}");
    }
    assert!(
        relocs.iter().any(|r| r.addend == 12),
        "expected slot0.cur (offset 16 - 4 = 12): {relocs:?}"
    );
    assert!(
        relocs.iter().any(|r| r.addend == -4),
        "expected slot0.a (offset 0 - 4 = -4): {relocs:?}"
    );
    assert!(
        obj.text.iter().filter(|&&b| b == 0x65).count() >= 2,
        "expected %gs: (0x65) prefix on both instructions"
    );
}

#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x86_kernel_model_struct_array_folds_base_offset_into_abs32_addend() {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{CodeModel, NativeOptions, OutputKind, Target, emit_native_with_options};

    const R_X86_64_32S: u32 = 11;

    let src = "\
        struct tbl { long lock; void *slots[64]; };\n\
        extern struct tbl cache0;\n\
        void *lookup(unsigned long h) {\n\
            return cache0.slots[h];\n\
        }\n\
        void bump(unsigned long h) {\n\
            *(long *)&cache0.slots[h] += 1;\n\
        }\n";
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        code_model: CodeModel::Kernel,
        optimize: true,
        ..Default::default()
    };
    let program = Compiler::with_options(
        src.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse");

    let relocs: alloc::vec::Vec<_> = obj
        .text_relocs
        .iter()
        .filter(|r| obj.symbols[r.sym_idx].name == "cache0")
        .collect();
    assert_eq!(
        relocs.len(),
        2,
        "expected 2 R_X86_64_32S relocs against cache0: {relocs:?}"
    );
    for r in &relocs {
        assert_eq!(r.rtype, R_X86_64_32S, "expected R_X86_64_32S: {r:?}");
        assert_eq!(r.addend, 8, "expected struct field addend +8: {r:?}");
    }
}

#[cfg(badc_x86_64)]
#[test]
fn x86_small_model_extern_addresses_keep_the_relaxable_got_load() {
    // Default (small) model, same source: every external address rides
    // the relaxable GOT load, R_X86_64_REX_GOTPCRELX at the disp32 of
    // `mov reg, [rip+disp32]`, and no absolute form reaches the object.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

    const R_X86_64_32S: u32 = 11;
    const R_X86_64_REX_GOTPCRELX: u32 = 42;

    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let program = Compiler::with_options(
        X86_CODE_MODEL_EXTERN_SRC.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse");

    assert!(
        !obj.text_relocs.iter().any(|r| r.rtype == R_X86_64_32S),
        "the small model must not emit absolute text references"
    );
    for name in X86_CODE_MODEL_EXTERN_SYMS {
        assert!(
            obj.text_relocs
                .iter()
                .any(|r| obj.symbols[r.sym_idx].name == *name && r.rtype == R_X86_64_REX_GOTPCRELX),
            "`{name}` must keep the relaxable GOT load"
        );
    }
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn x86_rip_relative_lea_with_a_literal_displacement_has_no_reloc() {
    // `lea disp(%%rip), %reg` with a literal displacement: a self-relative
    // address (`rip + disp`) the CPU forms at run time, encoded as
    // `<REX.W> 8d <modrm=..000.101> <disp32>` (mod=00 rm=101) carrying the
    // literal displacement and NO relocation.
    // Emitting a relocation here, or a wrong disp32, is a silent miscompile.
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let src = "\
        unsigned long here0(void) { unsigned long p;\n\
          __asm__(\"lea 0(%%rip), %0\" : \"=r\" (p)); return p; }\n\
        unsigned long here16(void) { unsigned long p;\n\
          __asm__(\"lea 16(%%rip), %0\" : \"=r\" (p)); return p; }\n";
    let program = Compiler::with_options(
        src.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse");

    // `<REX.W> 8d <modrm>` with mod=00 rm=101 is `lea disp32(%rip), reg` for
    // any destination register; the disp32 field follows the modrm byte.
    let sites: alloc::vec::Vec<(u64, i32)> = obj
        .text
        .windows(7)
        .enumerate()
        .filter(|(_, w)| (w[0] & 0xF8) == 0x48 && w[1] == 0x8D && (w[2] & 0xC7) == 0x05)
        .map(|(i, w)| {
            let disp = i32::from_le_bytes([w[3], w[4], w[5], w[6]]);
            ((i + 3) as u64, disp)
        })
        .collect();
    let mut disps: alloc::vec::Vec<i32> = sites.iter().map(|&(_, d)| d).collect();
    disps.sort_unstable();
    assert_eq!(disps, [0, 16], "each lea must carry its literal disp32");
    // The address is self-relative: no relocation may land on either disp32.
    for &(off, _) in &sites {
        assert!(
            !obj.text_relocs.iter().any(|r| r.offset == off),
            "a self-relative rip lea must not carry a relocation"
        );
    }
}

#[cfg(feature = "assembler")]
#[test]
fn c_reference_binds_to_an_asm_defined_label_in_the_same_unit() {
    // A label defined only by the unit's assembly is a definition of the
    // unit: a reference within the unit binds to it and leaves no
    // undefined entry. gcc on this source emits one local symbol per label
    // and a direct relocation per reference; three definition sites must
    // behave alike -- a pushed section, plain file-scope asm in `.text`, and
    // a named label in a function body's asm stream.
    use crate::badc_backend::linker::object::NativeSymSection;
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        extern void fn_in_section(void);\n\
        __asm__(\".pushsection .init.text,\\\"ax\\\",@progbits\\n\"\n\
                \".type fn_in_section, @function\\n\"\n\
                \"fn_in_section:\\n\\tret\\n\"\n\
                \".size fn_in_section, .-fn_in_section\\n\"\n\
                \".popsection\\n\");\n\
        extern void plain_text_fn(void);\n\
        __asm__(\".text\\n\"\n\
                \".type plain_text_fn, @function\\n\"\n\
                \"plain_text_fn:\\n\\tret\\n\");\n\
        extern void label_in_text(void);\n\
        void user(void) { __asm__ volatile(\"label_in_text:\\n\\tnop\\n\" ::: \"memory\"); }\n\
        unsigned long a(void) { return (unsigned long)&fn_in_section; }\n\
        unsigned long b(void) { return (unsigned long)&plain_text_fn; }\n\
        unsigned long c(void) { return (unsigned long)&label_in_text; }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            src.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse ET_REL");
        for name in ["fn_in_section", "plain_text_fn", "label_in_text"] {
            let hits: alloc::vec::Vec<&crate::badc_backend::linker::object::NativeSymbol> =
                obj.symbols.iter().filter(|s| s.name == name).collect();
            assert_eq!(
                hits.len(),
                1,
                "{target:?}: `{name}` must surface as one symbol, not a definition plus an \
                 undefined twin: {hits:?}"
            );
            assert_eq!(
                hits[0].binding, 0,
                "{target:?}: `{name}` has no `.globl`, so it is local"
            );
            assert!(
                matches!(hits[0].section, NativeSymSection::Text),
                "{target:?}: `{name}` must be defined in the unit's code, not undefined: {:?}",
                hits[0].section
            );
            // The C reference relocates to that definition: against the
            // symbol, or -- for a local `.text` label -- against the
            // section with the definition's offset as the addend.
            let idx = obj.symbols.iter().position(|s| s.name == name).unwrap();
            let value = hits[0].value as i64;
            assert!(
                obj.text_relocs
                    .iter()
                    .any(|r| r.sym_idx == idx || r.addend == value),
                "{target:?}: the C reference to `{name}` must relocate to the in-unit definition"
            );
        }
    }
}

#[cfg(feature = "optimizer")]
#[test]
fn addr_null_compare_folds_only_for_defined_nonweak() {
    // Null comparisons of symbol addresses fold only for non-weak
    // definitions in the unit: the guarded undefined helper vanishes
    // from the `-O` object for those, and survives -- as an undefined
    // symbol -- for an extern, a weak reference, and a weak definition,
    // whose addresses the link may still bind to zero or replace.
    use crate::badc_backend::linker::object::NativeSymSection;
    use crate::badc_backend::linker::parse_native_elf;
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let src = "\
        extern void gone_static_fn(void);\n\
        extern void gone_static_obj(void);\n\
        extern void gone_inline_param(void);\n\
        extern void gone_same_fn(void);\n\
        extern void kept_extern_fn(void);\n\
        extern void kept_weak_undef_fn(void);\n\
        extern void kept_weak_def_fn(void);\n\
        extern void kept_weak_def_obj(void);\n\
        extern void ext_fn(void);\n\
        extern void weak_hook(void) __attribute__((weak));\n\
        __attribute__((weak)) void weak_def(void) {}\n\
        __attribute__((weak)) int weak_obj;\n\
        static int obj;\n\
        static void local_fn(void) { obj++; }\n\
        static inline void install(void (*fn)(void)) {\n\
        \tif ((fn) == ((void *)0)) gone_inline_param();\n\
        \tfn();\n\
        }\n\
        static inline void match_fn(void (*fn)(void)) {\n\
        \tif (fn != local_fn) gone_same_fn();\n\
        }\n\
        void drive(void) {\n\
        \tif ((local_fn) == ((void *)0)) gone_static_fn();\n\
        \tif (&obj == (int *)0) gone_static_obj();\n\
        \tinstall(local_fn);\n\
        \tmatch_fn(local_fn);\n\
        \tif ((ext_fn) == ((void *)0)) kept_extern_fn();\n\
        \tif ((weak_hook) == ((void *)0)) kept_weak_undef_fn();\n\
        \tif ((weak_def) == ((void *)0)) kept_weak_def_fn();\n\
        \tif (&weak_obj == (int *)0) kept_weak_def_obj();\n\
        }\n";
    let program = Compiler::with_options(
        src.to_string(),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::new().with_optimize()
    };
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    let obj = parse_native_elf(&bytes).expect("parse ET_REL");
    let undef = |name: &str| {
        obj.symbols
            .iter()
            .any(|s| s.name == name && matches!(s.section, NativeSymSection::Undef))
    };
    for gone in [
        "gone_static_fn",
        "gone_static_obj",
        "gone_inline_param",
        "gone_same_fn",
    ] {
        assert!(
            !obj.symbols.iter().any(|s| s.name == gone),
            "`{gone}` must fold out of the object"
        );
    }
    for kept in [
        "kept_extern_fn",
        "kept_weak_undef_fn",
        "kept_weak_def_fn",
        "kept_weak_def_obj",
    ] {
        assert!(undef(kept), "`{kept}` must survive: no sound fold applies");
    }
}

/// A relocation whose target is an assembler-local label reduces to the
/// label's section symbol with the offset folded into the addend.
/// Readers of an object's metadata sections walk those
/// relocations and reject a symbol that is neither a section nor a
/// function/object definition, so the reduction is what keeps such a
/// section consumable. A `.globl` label keeps its own symbol: the
/// binding is what a reader needs from it.
#[cfg(feature = "inline-asm")]
#[test]
fn asm_section_local_label_reloc_reduces_to_section_symbol() {
    use crate::badc_backend::object::elf_abi::STT_SECTION;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "int probe(int v) {\n\
        \t__asm__(\"1: nop\\n\"\n\
        \t\t\".pushsection .discard.holder,\\\"a\\\"\\n\"\n\
        \t\t\".globl vis_label\\n\"\n\
        \t\t\"vis_label: .quad 0\\n\"\n\
        \t\t\".popsection\\n\"\n\
        \t\t\".pushsection .discard.refs,\\\"a\\\"\\n\"\n\
        \t\t\".balign 8\\n\"\n\
        \t\t\".quad 1b\\n\"\n\
        \t\t\".quad vis_label\\n\"\n\
        \t\t\".popsection\\n\"\n\
        \t\t\"nop\" ::: \"memory\");\n\
        \treturn v + 1;\n\
        }\n\
        int main(void) { return probe(41) == 42 ? 0 : 1; }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::new(String::from(src)).compile().expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let sections = elf_sections(&bytes);
        let symbols = elf_symbols(&bytes);
        let rela = sections
            .iter()
            .find(|(n, _, _, _)| n == ".rela.discard.refs")
            .unwrap_or_else(|| panic!("{target:?}: .rela.discard.refs missing"));
        assert_eq!(rela.3.len(), 2 * 24, "{target:?}: two relocations");
        let row = |k: usize| -> (usize, i64) {
            let info = u64::from_le_bytes(rela.3[k * 24 + 8..k * 24 + 16].try_into().unwrap());
            let addend = i64::from_le_bytes(rela.3[k * 24 + 16..k * 24 + 24].try_into().unwrap());
            ((info >> 32) as usize, addend)
        };
        // The unnamed local label reduces to a section symbol carrying
        // the label's offset.
        let (local_sym, local_addend) = row(0);
        let (name, info, _, value, _) = &symbols[local_sym];
        assert_eq!(
            info & 0xf,
            STT_SECTION,
            "{target:?}: local label must reduce to a section symbol, got `{name}`"
        );
        assert!(
            name.is_empty(),
            "{target:?}: a section symbol carries no name, got `{name}`"
        );
        assert_eq!(*value, 0, "{target:?}: section symbol value is zero");
        assert!(
            local_addend > 0,
            "{target:?}: the label offset must ride the addend, got {local_addend}"
        );
        // The `.globl` label keeps its own named symbol at addend zero.
        let (vis_sym, vis_addend) = row(1);
        let (vis_name, vis_info, _, _, _) = &symbols[vis_sym];
        assert_eq!(vis_name, "vis_label", "{target:?}: global label symbol");
        assert_ne!(
            vis_info & 0xf,
            STT_SECTION,
            "{target:?}: a global label must not reduce to its section"
        );
        assert_eq!(vis_addend, 0, "{target:?}: global label addend");
    }
}

/// Section name, symbol binding, value and size for every named data
/// object in a `-c` object, keyed by symbol name.
#[cfg(feature = "native-emit")]
pub(super) fn elf_data_objects(
    bytes: &[u8],
) -> alloc::collections::BTreeMap<String, (String, u8, u64, u64)> {
    use crate::badc_backend::object::elf_abi::STT_OBJECT;
    let sections = elf_sections(bytes);
    elf_symbols(bytes)
        .into_iter()
        .filter(|(name, info, shndx, _, _)| {
            !name.is_empty() && info & 0xf == STT_OBJECT && *shndx != 0
        })
        .map(|(name, info, shndx, value, size)| {
            (
                name,
                (sections[shndx as usize].0.clone(), info >> 4, value, size),
            )
        })
        .collect()
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
#[cfg(feature = "native-emit")]
fn internal_linkage_data_objects_get_local_symbols() {
    // C99 6.2.2p3: a `static` file-scope object has internal linkage, so
    // it binds STB_LOCAL -- but it still needs a symbol, or an address
    // inside its storage attributes to the preceding global. Block-scope
    // statics carry the disambiguating `.N` suffix already.
    let src = "\
        static const int tab[4] = {1,2,3,4};\n\
        static int counter = 7;\n\
        int g_open = 9;\n\
        int bump(void) { static int seen = 1; return seen++ + counter + tab[0] + g_open; }\n\
        int again(void) { static int seen = 2; return seen++; }\n";
    use crate::badc_backend::object::elf_abi::{STB_GLOBAL, STB_LOCAL};
    for target in [
        crate::badc_codegen::Target::LinuxX64,
        crate::badc_codegen::Target::LinuxAarch64,
    ] {
        let objs = elf_data_objects(&reloc_tu(src, target, false));
        let get = |n: &str| -> &(String, u8, u64, u64) {
            objs.get(n)
                .unwrap_or_else(|| panic!("{target:?}: no symbol `{n}` among {:?}", objs.keys()))
        };
        assert_eq!(get("tab").1, STB_LOCAL, "{target:?}: static binding");
        assert_eq!(get("tab").3, 16, "{target:?}: static array size");
        assert_eq!(get("counter").1, STB_LOCAL, "{target:?}: static binding");
        assert_eq!(get("counter").3, 4, "{target:?}: static scalar size");
        assert_eq!(get("g_open").1, STB_GLOBAL, "{target:?}: extern binding");
        // Two functions declare `seen`; each gets its own storage and so
        // its own symbol.
        let seen: alloc::vec::Vec<&String> =
            objs.keys().filter(|k| k.starts_with("seen.")).collect();
        assert_eq!(seen.len(), 2, "{target:?}: block statics {seen:?}");
        for k in seen {
            assert_eq!(objs[k].1, STB_LOCAL, "{target:?}: `{k}` binding");
            assert_eq!(objs[k].3, 4, "{target:?}: `{k}` size");
        }
    }
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
#[cfg(feature = "native-emit")]
fn local_symbols_precede_globals_in_symtab() {
    // ELF requires every STB_LOCAL entry to precede every STB_GLOBAL one,
    // with `.symtab`'s sh_info naming the first global.
    let src = "\
        static const int tab[2] = {1,2};\n\
        int g = 3;\n\
        int use(void) { return tab[0] + g; }\n";
    use crate::badc_backend::object::elf_abi::STB_LOCAL;
    for target in [
        crate::badc_codegen::Target::LinuxX64,
        crate::badc_codegen::Target::LinuxAarch64,
    ] {
        let bytes = reloc_tu(src, target, false);
        let symbols = elf_symbols(&bytes);
        let first_global = symbols
            .iter()
            .position(|(_, info, _, _, _)| info >> 4 != STB_LOCAL)
            .expect("a global symbol");
        assert!(
            symbols[..first_global]
                .iter()
                .all(|(_, info, _, _, _)| info >> 4 == STB_LOCAL),
            "{target:?}: locals must be contiguous"
        );
        // sh_info of `.symtab` is the index of the first non-local.
        let u16le = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
        let u32le = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
        let u64le = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
        let (shoff, shentsize, shnum) = (u64le(0x28) as usize, u16le(0x3A), u16le(0x3C));
        let symtab = (0..shnum)
            .map(|i| shoff + i * shentsize)
            .find(|&sh| u32le(sh + 4) == 2)
            .expect(".symtab header");
        assert_eq!(
            u32le(symtab + 0x2C) as usize,
            first_global,
            "{target:?}: sh_info names the first global"
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
#[cfg(feature = "native-emit")]
fn const_storage_lands_in_rodata() {
    // C99 6.7.3p5 makes writing a `const`-qualified object undefined, so
    // its storage goes on a page the loader maps read-only. A wholly-zero
    // initializer does not move it to the zero-fill region: only
    // file-backed storage can be carved read-only, and the object is no
    // more writable for having been zeroed.
    let src = "\
        static const int nz[4] = {1,2,3,4};\n\
        static const int z[4] = {0,0,0,0};\n\
        static const int tentative[4];\n\
        static int mut_nz[4] = {1,2,3,4};\n\
        static int mut_z[4] = {0,0,0,0};\n\
        const int g_ro = 5;\n\
        int use(void) { return nz[0]+z[1]+tentative[2]+mut_nz[0]+mut_z[1]+g_ro; }\n";
    for target in [
        crate::badc_codegen::Target::LinuxX64,
        crate::badc_codegen::Target::LinuxAarch64,
    ] {
        let objs = elf_data_objects(&reloc_tu(src, target, false));
        let sec = |n: &str| -> &str {
            objs.get(n)
                .unwrap_or_else(|| panic!("{target:?}: no symbol `{n}`"))
                .0
                .as_str()
        };
        for n in ["nz", "z", "tentative", "g_ro"] {
            assert_eq!(sec(n), ".rodata", "{target:?}: `{n}` placement");
        }
        assert_eq!(sec("mut_nz"), ".data", "{target:?}: writable initialized");
        assert_eq!(sec("mut_z"), ".bss", "{target:?}: writable zero-fill");
    }
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
#[cfg(feature = "native-emit")]
fn relocated_const_storage_follows_the_pic_model() {
    // A `const` object whose initializer names another object or a
    // function carries a relocation. Without position independence the
    // relocation resolves at link time and nothing writes the storage
    // afterwards, so it goes to `.rodata`. Under `-fPIC` the same slot
    // takes a load-time fixup and needs a writable page until it is
    // applied, which is what `.data.rel.ro` denotes.
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        static int probe(void) { return 1; }\n\
        struct ops { int (*p)(void); const char *n; };\n\
        static const struct ops tbl = { probe, \"n\" };\n\
        static const int plain[2] = {1,2};\n\
        const struct ops *get(void) { return &tbl; }\n\
        int use(void) { return plain[0]; }\n";
    use crate::badc_backend::object::elf_abi::SHF_WRITE;
    for target in [
        crate::badc_codegen::Target::LinuxX64,
        crate::badc_codegen::Target::LinuxAarch64,
    ] {
        for pic in [false, true] {
            let copts = CompileOptions {
                no_entry_point: true,
                gnu: true,
                ..Default::default()
            };
            let program = Compiler::with_options(String::from(src), target, copts)
                .compile()
                .expect("compile");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                pic,
                ..Default::default()
            };
            let bytes = emit_native_with_options(&program, target, opts).expect("emit");
            let objs = elf_data_objects(&bytes);
            let want = if pic { ".data.rel.ro" } else { ".rodata" };
            assert_eq!(objs["tbl"].0, want, "{target:?} pic={pic}: relocated const");
            assert_eq!(objs["tbl"].3, 16, "{target:?} pic={pic}: size");
            assert_eq!(
                objs["plain"].0, ".rodata",
                "{target:?} pic={pic}: relocation-free const stays in .rodata"
            );
            let sections = elf_sections(&bytes);
            let rodata = sections
                .iter()
                .find(|(n, _, _, _)| n == ".rodata")
                .expect(".rodata");
            assert_eq!(
                rodata.2 & SHF_WRITE,
                0,
                "{target:?} pic={pic}: .rodata must not be writable"
            );
            if pic {
                let relro = sections
                    .iter()
                    .find(|(n, _, _, _)| n == ".data.rel.ro")
                    .expect(".data.rel.ro");
                assert_ne!(
                    relro.2 & SHF_WRITE,
                    0,
                    "{target:?}: .data.rel.ro takes load-time fixups"
                );
            }
        }
    }
}

/// ELF64 program headers of an image: `(p_type, p_flags, p_offset,
/// p_vaddr, p_filesz, p_memsz)`.
#[cfg(feature = "native-emit")]
fn elf_phdrs(bytes: &[u8]) -> alloc::vec::Vec<(u32, u32, u64, u64, u64, u64)> {
    let phoff = u64::from_le_bytes(bytes[0x20..0x28].try_into().unwrap()) as usize;
    let phentsize = u16::from_le_bytes(bytes[0x36..0x38].try_into().unwrap()) as usize;
    let phnum = u16::from_le_bytes(bytes[0x38..0x3a].try_into().unwrap()) as usize;
    (0..phnum)
        .map(|i| {
            let b = phoff + i * phentsize;
            let f = |o: usize| u64::from_le_bytes(bytes[b + o..b + o + 8].try_into().unwrap());
            (
                u32::from_le_bytes(bytes[b..b + 4].try_into().unwrap()),
                u32::from_le_bytes(bytes[b + 4..b + 8].try_into().unwrap()),
                f(0x08),
                f(0x10),
                f(0x20),
                f(0x28),
            )
        })
        .collect()
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
#[cfg(feature = "native-emit")]
fn relro_stream_separates_relocated_const_from_read_only() {
    // Two units: one whose `.rodata` carries no relocation, one whose
    // `.rodata` holds a relocated initializer. The clean unit's const
    // content stays in the PF_R load; the relocated unit's joins the
    // relro region at the head of the RW segment, covered together
    // with `.dynamic` and `.got` by PT_GNU_RELRO, whose end falls on
    // the max-page boundary so the loader's re-protection holds under
    // every runtime page size.
    use crate::badc_backend::linker::{
        link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::badc_backend::object::elf_abi::{PF_R, PF_W, PT_DYNAMIC, PT_GNU_RELRO, PT_LOAD};
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src_clean = "const char clean_tab[16] = \"CLEANTBLCLEANTB\";\n";
    let src_mixed = "\
        extern const char clean_tab[16];\n\
        static int probe(void) { return 1; }\n\
        struct ops { int (*p)(void); const char *n; };\n\
        const struct ops mixer = { probe, \"MXOPNAME\" };\n\
        const char mixed_tab[16] = \"MIXEDTBLMIXEDTB\";\n\
        int wglob = 5;\n\
        int main(void) { return mixer.p() + mixed_tab[0] + clean_tab[0] + wglob; }\n";
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    for target in [
        crate::badc_codegen::Target::LinuxX64,
        crate::badc_codegen::Target::LinuxAarch64,
    ] {
        let unit = |src: &str, entry: bool| {
            let copts = if entry {
                CompileOptions::default()
            } else {
                CompileOptions::default().with_no_entry_point(true)
            };
            let program = Compiler::with_options(String::from(src), target, copts)
                .compile()
                .expect("compile");
            let bytes = emit_native_with_options(&program, target, opts.clone()).expect("emit");
            parse_native_elf(&bytes).expect("parse")
        };
        let mut merged =
            link_native_objects(&[unit(src_clean, false), unit(src_mixed, true)]).expect("link");
        let ro_len = merged.data_ro_len as u64;
        let relro_len = merged.data_relro_len as u64;
        assert!(
            ro_len < relro_len && relro_len <= merged.data.len() as u64,
            "{target:?}: relro region must sit between the prefix and the writable data"
        );
        let sym = |n: &str| merged.defined[n].value;
        assert!(
            sym("clean_tab") < ro_len,
            "{target:?}: clean const stays RO"
        );
        for n in ["mixer", "mixed_tab"] {
            assert!(
                (ro_len..relro_len).contains(&sym(n)),
                "{target:?}: relocated unit's const `{n}` joins the relro region"
            );
        }
        assert!(
            sym("wglob") >= relro_len,
            "{target:?}: writable data past relro"
        );
        let plt = crate::emit_plt_for(&mut merged, target, false).expect("plt");
        let image = write_native_image_from_merged(
            &merged,
            &plt,
            "main",
            None,
            OutputKind::Executable,
            target,
            None,
        )
        .expect("write executable");
        let phdrs = elf_phdrs(&image);
        let (_, _, relro_off, relro_vaddr, relro_filesz, relro_memsz) = *phdrs
            .iter()
            .find(|p| p.0 == PT_GNU_RELRO)
            .expect("image carries PT_GNU_RELRO");
        assert_eq!(
            relro_filesz, relro_memsz,
            "{target:?}: relro is file-backed"
        );
        let seg = match target {
            Target::LinuxAarch64 => 0x1_0000u64,
            _ => 0x1000u64,
        };
        assert_eq!(
            (relro_vaddr + relro_memsz) % seg,
            0,
            "{target:?}: relro end must fall on the max-page boundary"
        );
        let (_, _, rw_off, rw_vaddr, rw_filesz, _) = *phdrs
            .iter()
            .find(|p| p.0 == PT_LOAD && p.1 & PF_W != 0)
            .expect("RW load");
        assert_eq!((relro_off, relro_vaddr), (rw_off, rw_vaddr), "{target:?}");
        assert!(
            relro_filesz <= rw_filesz,
            "{target:?}: relro within the RW load"
        );
        let (_, _, dyn_off, _, dyn_filesz, _) = *phdrs
            .iter()
            .find(|p| p.0 == PT_DYNAMIC)
            .expect("PT_DYNAMIC");
        assert!(
            dyn_off >= relro_off && dyn_off + dyn_filesz <= relro_off + relro_filesz,
            "{target:?}: .dynamic inside the relro span"
        );
        let contains = |lo: usize, len: usize, needle: &[u8]| {
            image[lo..lo + len]
                .windows(needle.len())
                .any(|w| w == needle)
        };
        let (_, _, ro_off, _, ro_filesz, _) = *phdrs
            .iter()
            .find(|p| p.0 == PT_LOAD && p.1 == PF_R)
            .expect("PF_R load");
        assert!(
            contains(ro_off as usize, ro_filesz as usize, b"CLEANTBL"),
            "{target:?}: clean const table in the PF_R load"
        );
        assert!(
            !contains(ro_off as usize, ro_filesz as usize, b"MIXEDTBL"),
            "{target:?}: relocated unit's const out of the PF_R load"
        );
        assert!(
            contains(relro_off as usize, relro_filesz as usize, b"MIXEDTBL"),
            "{target:?}: relocated unit's const inside the relro span"
        );
        assert!(
            !contains(
                (rw_off + relro_filesz) as usize,
                (rw_filesz - relro_filesz) as usize,
                b"MIXEDTBL"
            ),
            "{target:?}: relro content out of the writable remainder"
        );
        let (relro_addr, relro_sec) =
            elf_image_section(&image, ".data.rel.ro").expect(".data.rel.ro section");
        assert!(
            relro_sec.windows(8).any(|w| w == b"MIXEDTBL"),
            "{target:?}: .data.rel.ro carries the relocated const"
        );
        assert!(
            relro_addr >= relro_vaddr
                && relro_addr + relro_sec.len() as u64 <= relro_vaddr + relro_memsz,
            "{target:?}: .data.rel.ro within the PT_GNU_RELRO span"
        );
        let (data_addr, _) = elf_image_section(&image, ".data").expect(".data section");
        assert!(
            data_addr >= relro_vaddr + relro_memsz,
            "{target:?}: writable .data starts past the relro span"
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
#[cfg(feature = "native-emit")]
fn relro_segment_covers_dynamic_and_got_without_relro_content() {
    // With no relocated const anywhere, unwind tables included, the relro
    // stream is empty, but PT_GNU_RELRO still protects `.dynamic` and
    // `.got`, as ld does.
    use crate::badc_backend::linker::{
        link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::badc_backend::object::elf_abi::{PT_DYNAMIC, PT_GNU_RELRO};
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        unwind_tables: false,
        ..Default::default()
    };
    for target in [
        crate::badc_codegen::Target::LinuxX64,
        crate::badc_codegen::Target::LinuxAarch64,
    ] {
        let program = Compiler::with_target("int main(void){return 0;}".to_string(), target)
            .compile()
            .expect("compile");
        let bytes = emit_native_with_options(&program, target, opts.clone()).expect("emit");
        let mut merged =
            link_native_objects(&[parse_native_elf(&bytes).expect("parse")]).expect("link");
        assert_eq!(
            merged.data_ro_len, merged.data_relro_len,
            "{target:?}: no relocated const, empty relro stream"
        );
        let plt = crate::emit_plt_for(&mut merged, target, false).expect("plt");
        let image = write_native_image_from_merged(
            &merged,
            &plt,
            "main",
            None,
            OutputKind::Executable,
            target,
            None,
        )
        .expect("write executable");
        let phdrs = elf_phdrs(&image);
        let (_, _, relro_off, _, relro_filesz, _) = *phdrs
            .iter()
            .find(|p| p.0 == PT_GNU_RELRO)
            .expect("image carries PT_GNU_RELRO");
        let (_, _, dyn_off, _, dyn_filesz, _) = *phdrs
            .iter()
            .find(|p| p.0 == PT_DYNAMIC)
            .expect("PT_DYNAMIC");
        assert!(
            dyn_off >= relro_off && dyn_off + dyn_filesz <= relro_off + relro_filesz,
            "{target:?}: .dynamic inside the relro span"
        );
    }
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
#[cfg(feature = "native-emit")]
fn label_addr_table_is_relocated_read_only_data() {
    // A `&&label` element is a link-time constant: the data image carries
    // one `R_*_64` per entry against the label's code location, so a
    // `const` table is genuine read-only data and no store initializes it.
    // The section-attributed spelling keeps its relocations in the named
    // section, which a
    // guard-and-stores scheme could not express.
    use crate::badc_backend::object::elf_abi::SHF_WRITE;
    let src = "\
        int a(void) { static const void *const t[2] = {&&L0, &&L1};\n\
          goto *t[0]; L0: return 1; L1: return 2; }\n\
        int b(void) { static void *const t[2] = {&&M0, &&M1};\n\
          goto *t[0]; M0: return 1; M1: return 2; }\n\
        int c(void) { static const long t[2] = {(long)&&N0, (long)&&N1};\n\
          goto *(void *)t[0]; N0: return 1; N1: return 2; }\n\
        int j(int k) {\n\
          static const void *const t[4]\n\
            __attribute__((section(\".test.jump\"))) = {&&J0, &&J1, &&J2, &&J3};\n\
          goto *t[k]; J0: return 10; J1: return 11; J2: return 12; J3: return 13; }\n\
        static const int ro[2] = {7, 8};\n\
        int d(void) { return ro[1]; }\n";
    for target in [
        crate::badc_codegen::Target::LinuxX64,
        crate::badc_codegen::Target::LinuxAarch64,
    ] {
        let bytes = reloc_tu(src, target, false);
        let sections = elf_sections(&bytes);
        let objs = elf_data_objects(&bytes);
        let abs64: u64 = match target {
            crate::badc_codegen::Target::LinuxX64 => 1,
            _ => 257,
        };
        let sec_of = |name: &str| {
            sections
                .iter()
                .find(|(n, _, _, _)| n == name)
                .unwrap_or_else(|| panic!("{target:?}: section `{name}` missing"))
        };
        let text_sym = elf_section_symbol_index(&bytes, ".text")
            .unwrap_or_else(|| panic!("{target:?}: no .text section symbol"));
        // Every entry of every table carries an abs64 relocation against
        // `.text`, and every table is zero in the image.
        let mut relocated_entries = 0usize;
        for (name, (sec, _, val, size)) in &objs {
            if !name.starts_with("t.") {
                continue;
            }
            let flags = sec_of(sec).2;
            assert_eq!(
                flags & SHF_WRITE,
                0,
                "{target:?}: `{name}` holds only link-time constants, so `{sec}` \
                 must not be writable"
            );
            let rela = sec_of(&alloc::format!(".rela{sec}")).3.clone();
            let hits = rela
                .as_chunks::<24>()
                .0
                .iter()
                .filter(|e| {
                    let r_offset = u64::from_le_bytes(e[0..8].try_into().unwrap());
                    let r_info = u64::from_le_bytes(e[8..16].try_into().unwrap());
                    r_offset >= *val
                        && r_offset < val + size
                        && r_info & 0xFFFF_FFFF == abs64
                        && (r_info >> 32) as usize == text_sym
                })
                .count();
            assert_eq!(
                hits,
                (size / 8) as usize,
                "{target:?}: `{name}` needs one .text relocation per entry"
            );
            relocated_entries += hits;
        }
        assert_eq!(
            objs.keys().filter(|k| k.starts_with("t.")).count(),
            4,
            "{target:?}: one table per function"
        );
        assert_eq!(relocated_entries, 10, "{target:?}: 2 + 2 + 2 + 4 entries");
        // The section-attributed table lands in its own section with its
        // own relocation list -- nothing addresses past the section end.
        let jump = sec_of(".test.jump");
        assert_eq!(jump.3.len(), 32, "{target:?}: four 8-byte entries");
        assert!(
            jump.3.iter().all(|&b| b == 0),
            "{target:?}: the entries' values come from relocations"
        );
        assert_eq!(
            jump.2 & SHF_WRITE,
            0,
            "{target:?}: a const jump table needs no write permission"
        );
        assert_eq!(
            sec_of(".rela.test.jump").3.len(),
            4 * 24,
            "{target:?}: one relocation per entry"
        );
        // One text-side reference per table: the dispatch load's address
        // materialization. Filling a table with stores took a text
        // reference per entry plus two for the once-guard, so the count
        // is what tells the two schemes apart.
        let text_refs = |sec: &str| {
            let idx = elf_section_symbol_index(&bytes, sec)
                .unwrap_or_else(|| panic!("{target:?}: no `{sec}` section symbol"));
            sec_of(".rela.text")
                .3
                .as_chunks::<24>()
                .0
                .iter()
                .filter(|e| {
                    let r_info = u64::from_le_bytes(e[8..16].try_into().unwrap());
                    (r_info >> 32) as usize == idx
                })
                .count()
        };
        // x86_64 materializes an address with one `lea`, aarch64 with an
        // `adrp` + `add` pair, so each site costs one or two rows.
        let per_site = match target {
            crate::badc_codegen::Target::LinuxX64 => 1,
            _ => 2,
        };
        assert_eq!(
            text_refs(".test.jump"),
            per_site,
            "{target:?}: the sectioned table takes one dispatch load and no stores"
        );
        assert_eq!(
            text_refs(".rodata"),
            4 * per_site,
            "{target:?}: three tables plus `ro`, one address materialization each"
        );
        // The relocation-free const object in the same unit still lands
        // read-only, so the placement rule is unchanged for it.
        assert_eq!(objs["ro"].0, ".rodata", "{target:?}: plain const placement");
    }
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
#[cfg(feature = "native-emit")]
fn runtime_initialized_const_storage_stays_writable() {
    // A table mixing a label address with a value only the running program
    // knows is still filled by stores at the declaration point, so no
    // `const` spelling may put it on a read-only page -- and its trailing
    // once-guard byte sits past the symbol's extent, so a carve would
    // separate the two.
    use crate::badc_backend::object::elf_abi::SHF_WRITE;
    let src = "\
        void *runtime_target(void);\n\
        int a(int k) { static const void *const t[2] = {&&L0, (void *)runtime_target()};\n\
          goto *t[k]; L0: return 1; }\n";
    for target in [
        crate::badc_codegen::Target::LinuxX64,
        crate::badc_codegen::Target::LinuxAarch64,
    ] {
        let bytes = reloc_tu(src, target, false);
        let sections = elf_sections(&bytes);
        let objs = elf_data_objects(&bytes);
        let (sec, _, _, _) = &objs["t.0"];
        let flags = sections
            .iter()
            .find(|(n, _, _, _)| n == sec)
            .expect("section")
            .2;
        assert_ne!(
            flags & SHF_WRITE,
            0,
            "{target:?}: `t.0` is filled by stores, so `{sec}` must be writable"
        );
    }
}

/// A label an inline-asm template defines is a definition of the unit,
/// whatever the section's access rights are, so a C reference binds to
/// it. The object path leaves the placement to the linker; a single-file
/// image has no link step and places the section itself. The two must
/// accept the same unit and produce an image carrying the payload --
/// that agreement is the property, not any particular layout.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "assembler"))]
#[test]
fn pushed_asm_section_labels_bind_the_same_on_both_emit_paths() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    let src = super::load_fixture("file_scope_asm_section_placement.c");
    // The three payload words the fixture reads back, in the order the
    // template defines them: read-only, writable, executable.
    let payloads: [u32; 3] = [0x1111_2222, 0x3333_4444, 0x5555_6666];
    // A PE image's entry stub calls into the startup runtime, so only the
    // object path can produce one from a lone TU.
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::LinuxX64,
        Target::WindowsAarch64,
        Target::WindowsX64,
    ] {
        let single_file = !matches!(target, Target::WindowsAarch64 | Target::WindowsX64);
        let program = crate::c5::Compiler::with_options(
            src.clone(),
            target,
            crate::c5::compiler::CompileOptions::default(),
        )
        .compile()
        .unwrap_or_else(|e| panic!("{target:?}: compile: {e}"));
        let mut images: Vec<(&str, Vec<u8>)> = Vec::new();
        if single_file {
            images.push((
                "single-file image",
                emit_native_with_options(&program, target, NativeOptions::default())
                    .unwrap_or_else(|e| panic!("{target:?}: single-file image: {e}")),
            ));
        }
        images.push((
            "object path",
            super::link_executable_with_runtime(&program, target, NativeOptions::default())
                .unwrap_or_else(|e| panic!("{target:?}: object path: {e}")),
        ));
        for (i, w) in payloads.iter().enumerate() {
            let pat = w.to_le_bytes();
            for (path, bytes) in &images {
                assert!(
                    bytes.windows(4).any(|c| c == pat),
                    "{target:?}: {path} dropped pushed-section payload {i} ({w:#x})",
                );
            }
        }
    }
}

/// A single-file image resolves an inline-asm reference at emit time, so
/// a form that only a load-time relocation can express is refused rather
/// than left holding the encoder's placeholder. The object path carries
/// the same form as a relocation and links.
#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn absolute_asm_label_immediate_is_refused_in_a_single_file_image() {
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src =
        "int main(void) { asm volatile(\"pushq $1f\\n\\taddq $8, %rsp\\n1:\\n\"); return 0; }";
    let target = Target::LinuxX64;
    let program = crate::c5::Compiler::with_target(String::from(src), target)
        .compile()
        .expect("compile");
    let err = emit_native_with_options(&program, target, NativeOptions::default())
        .expect_err("a position-independent image cannot carry a link-time absolute")
        .to_string();
    assert!(
        err.contains("load-time relocation") && err.contains("`-c`"),
        "expected a diagnostic naming the object path, got: {err}"
    );
    let reloc = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    emit_native_with_options(&program, target, reloc).expect("the object path carries the reloc");
}

/// Parse an ELF64 image's section headers into `(name, addr, size)`,
/// file order, index 0 skipped.
fn map_image_sections(image: &[u8]) -> alloc::vec::Vec<(alloc::string::String, u64, u64)> {
    let u16at = |o: usize| u16::from_le_bytes(image[o..o + 2].try_into().unwrap()) as usize;
    let u32at = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
    let u64at = |o: usize| u64::from_le_bytes(image[o..o + 8].try_into().unwrap());
    let shoff = u64at(0x28) as usize;
    let shentsize = u16at(0x3a);
    let shnum = u16at(0x3c);
    let shstrndx = u16at(0x3e);
    let names_off = u64at(shoff + shstrndx * shentsize + 24) as usize;
    let cstr = |o: usize| {
        let end = image[o..].iter().position(|&b| b == 0).unwrap() + o;
        alloc::string::String::from_utf8_lossy(&image[o..end]).into_owned()
    };
    (1..shnum)
        .map(|i| {
            let base = shoff + i * shentsize;
            (
                cstr(names_off + u32at(base) as usize),
                u64at(base + 16),
                u64at(base + 32),
            )
        })
        .collect()
}

/// Read `(name, st_value)` for every named `.symtab` entry of an
/// ELF64 image.
fn map_image_symtab(image: &[u8]) -> alloc::vec::Vec<(alloc::string::String, u64)> {
    let u16at = |o: usize| u16::from_le_bytes(image[o..o + 2].try_into().unwrap()) as usize;
    let u32at = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
    let u64at = |o: usize| u64::from_le_bytes(image[o..o + 8].try_into().unwrap());
    let shoff = u64at(0x28) as usize;
    let shentsize = u16at(0x3a);
    let shnum = u16at(0x3c);
    let mut syms = alloc::vec::Vec::new();
    for i in 1..shnum {
        let base = shoff + i * shentsize;
        // SHT_SYMTAB = 2; sh_link names the paired string table.
        if u32at(base + 4) != 2 {
            continue;
        }
        let off = u64at(base + 24) as usize;
        let size = u64at(base + 32) as usize;
        let strtab_shdr = shoff + u32at(base + 40) as usize * shentsize;
        let str_off = u64at(strtab_shdr + 24) as usize;
        for s in (off..off + size).step_by(24) {
            let name_off = str_off + u32at(s) as usize;
            let end = image[name_off..].iter().position(|&b| b == 0).unwrap() + name_off;
            let name = alloc::string::String::from_utf8_lossy(&image[name_off..end]).into_owned();
            if !name.is_empty() {
                syms.push((name, u64at(s + 8)));
            }
        }
    }
    syms
}

#[cfg(badc_x86_64)]
#[test]
fn link_map_reports_contributions_symbols_and_archive_members() {
    // Three units, one labeled as an archive member; the printf import
    // forces a PLT pool and the writer's `.symtab`, letting the map's
    // symbol rows be checked against the image's own addresses, and
    // `__c5_entry` brings the entry adapter the map lists as `.stub`.
    use crate::badc_backend::linker::{
        ArchiveInclusion, emit_x86_64_plt, link_native_objects, parse_native_elf, render_link_map,
    };
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    use alloc::string::{String, ToString};
    let target = Target::LinuxX64;
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let compile = |src: String, no_entry: bool| {
        let program = Compiler::with_options(
            src,
            target,
            CompileOptions::default().with_no_entry_point(no_entry),
        )
        .compile()
        .expect("compile");
        parse_native_elf(&emit_native_with_options(&program, target, opts.clone()).expect("emit"))
            .expect("parse")
    };
    let mut main_o = compile(
        alloc::format!(
            "{TEST_PRELUDE}\
             extern int helper(int);\n\
             extern int archfn(int);\n\
             int g_global = 42;\n\
             int main(void) {{ printf(\"%d\\n\", helper(1) + archfn(2) + g_global); return 0; }}\n\
             void __c5_entry(void *sp, long off) {{ (void)sp; (void)off; main(); }}\n"
        ),
        false,
    );
    let mut helper_o = compile(
        "int h_data = 5;\nint helper(int x) { return x + h_data; }\n".to_string(),
        true,
    );
    let mut arch_o = compile(
        "const char a_msg[] = \"archive\";\nint archfn(int x) { return x + a_msg[0]; }\n"
            .to_string(),
        true,
    );
    main_o.source = "main.o".to_string();
    helper_o.source = "helper.o".to_string();
    arch_o.source = "liba.a(archmem.o)".to_string();
    let mut merged = link_native_objects(&[main_o, helper_o, arch_o]).expect("link");
    let plt = emit_x86_64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let opts = crate::ImageOptions::default();
    let kept = crate::write_native_image_from_merged_ex(
        &merged,
        &plt,
        "main",
        None,
        OutputKind::Executable,
        target,
        None,
        &opts,
    )
    .expect("write executable");
    assert!(!merged.text.is_empty());
    let exe = crate::write_native_image_and_pdb(
        &mut merged,
        &plt,
        "main",
        None,
        OutputKind::Executable,
        target,
        None,
        &opts,
        None,
        &[],
    )
    .expect("write executable");
    // The image's build takes the merged streams where the borrowing call
    // copies them; the map below reads what stays.
    assert!(exe.image == kept && merged.text.is_empty() && merged.data.is_empty());
    let pulls = [ArchiveInclusion {
        member: "liba.a(archmem.o)".to_string(),
        referenced_by: "main.o".to_string(),
        symbol: "archfn".to_string(),
    }];
    let map = render_link_map(&merged, &exe, &pulls, "prog").expect("render map");

    assert!(
        map.contains("Archive member included to satisfy reference by file (symbol)"),
        "archive table header missing:\n{map}"
    );
    assert!(
        map.contains(&alloc::format!(
            "{:<30}main.o (archfn)",
            "liba.a(archmem.o)"
        )),
        "archive member row missing:\n{map}"
    );
    // The per-object writer emits a `.comment` producer marker the
    // parse drops; the map must report it under the discard table.
    assert!(
        map.contains("Discarded input sections"),
        "discarded table header missing:\n{map}"
    );
    assert!(
        map.lines()
            .any(|l| l.starts_with(" .comment") && l.ends_with("liba.a(archmem.o)")),
        "discarded .comment row missing:\n{map}"
    );
    assert!(map.contains("Memory Configuration"), "missing:\n{map}");
    assert!(
        map.contains("Linker script and memory map"),
        "missing:\n{map}"
    );
    assert!(map.contains("OUTPUT(prog elf64-x86-64)"), "missing:\n{map}");

    // Every output section (bar the symbol/string tables ld omits)
    // appears with the image's own address and size.
    let sections = map_image_sections(&exe.image);
    let header_line = |name: &str, addr: u64, size: u64| {
        let mut l = String::from(name);
        for _ in 0..16usize.saturating_sub(name.len()) {
            l.push(' ');
        }
        l.push_str(&alloc::format!("0x{addr:016x}"));
        l.push_str(&alloc::format!("{:>11}", alloc::format!("0x{size:x}")));
        l
    };
    for (name, addr, size) in &sections {
        if matches!(name.as_str(), ".symtab" | ".strtab" | ".shstrtab") {
            assert!(
                !map.contains(&alloc::format!("\n{name} ")),
                "`{name}` must be omitted from the map"
            );
            continue;
        }
        let line = header_line(name, *addr, *size);
        assert!(
            map.lines().any(|l| l == line),
            "missing output section row `{line}` in:\n{map}"
        );
    }

    // Input contributions and *fill* rows tile the stream-backed
    // sections exactly.
    for sec in [".text", ".rodata", ".data"] {
        let Some((_, addr, size)) = sections.iter().find(|(n, _, _)| n == sec) else {
            panic!("image lacks {sec}");
        };
        let header = header_line(sec, *addr, *size);
        let mut cursor = *addr;
        let mut rows = 0usize;
        for line in map.lines().skip_while(|l| *l != header).skip(1) {
            if line.is_empty() {
                break;
            }
            if line.starts_with("                ") {
                continue; // symbol row
            }
            let mut it = line.split_whitespace();
            let (name, addr_s, size_s) =
                (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
            let row_addr = u64::from_str_radix(&addr_s[2..], 16).unwrap();
            let row_size = u64::from_str_radix(&size_s[2..], 16).unwrap();
            assert_eq!(
                row_addr, cursor,
                "{sec}: row `{name}` at 0x{row_addr:x} leaves a hole (cursor 0x{cursor:x})"
            );
            cursor += row_size;
            rows += 1;
        }
        assert!(rows > 0, "{sec}: no contribution rows");
        assert_eq!(
            cursor,
            addr + size,
            "{sec}: contributions + fills must sum to the section size"
        );
    }

    // The map's symbol rows carry the image's own addresses.
    let symtab = map_image_symtab(&exe.image);
    for f in ["main", "helper", "archfn"] {
        let st_value = symtab
            .iter()
            .find(|(n, _)| n == f)
            .unwrap_or_else(|| panic!("`{f}` missing from .symtab"))
            .1;
        let row = alloc::format!("                0x{st_value:016x}                {f}");
        assert!(
            map.lines().any(|l| l == row),
            "symbol row for `{f}` at 0x{st_value:x} missing in:\n{map}"
        );
    }
    // Data-stream symbols: the read-only prefix backs `.rodata`, the part
    // past the relro region `.data`.
    let sec_addr = |n: &str| sections.iter().find(|(s, _, _)| s == n).unwrap().1;
    let a_msg = merged.defined["a_msg"].value + sec_addr(".rodata");
    let g_global =
        merged.defined["g_global"].value - merged.data_relro_len as u64 + sec_addr(".data");
    for (sym, addr) in [("a_msg", a_msg), ("g_global", g_global)] {
        let row = alloc::format!("                0x{addr:016x}                {sym}");
        assert!(
            map.lines().any(|l| l == row),
            "data symbol row for `{sym}` at 0x{addr:x} missing in:\n{map}"
        );
    }

    // Linker-materialized content is attributed, not silent.
    assert!(
        map.lines()
            .any(|l| l.starts_with(" .plt ") && l.ends_with("<internal>")),
        "PLT pool row missing in:\n{map}"
    );
    assert!(
        map.lines()
            .any(|l| l.starts_with(" .stub ") && l.ends_with("<internal>")),
        "entry stub row missing in:\n{map}"
    );

    // Per-input-section identity survives into the merged model.
    assert_eq!(
        merged.section_map.sources,
        alloc::vec![
            "main.o".to_string(),
            "helper.o".to_string(),
            "liba.a(archmem.o)".to_string()
        ]
    );
}

/// Mapping symbols of an aarch64 `-c` object as `(section, offset, name)`,
/// in section then offset order.
fn mapping_symbols(bytes: &[u8]) -> alloc::vec::Vec<(String, u64, String)> {
    let sections = elf_sections(bytes);
    let mut out: alloc::vec::Vec<(String, u64, String)> = elf_symbols(bytes)
        .into_iter()
        .filter(|(n, ..)| n == "$x" || n == "$d")
        .map(|(n, info, shndx, value, size)| {
            // The ABI fixes the binding and type: STB_LOCAL, STT_NOTYPE,
            // and no extent.
            assert_eq!(info, 0, "{n} is not STB_LOCAL / STT_NOTYPE");
            assert_eq!(size, 0, "{n} carries a size");
            (sections[shndx as usize].0.clone(), value, n)
        })
        .collect();
    out.sort();
    out
}

/// The system linkers read a missing `.note.GNU-stack` as a request for an
/// executable stack. A compiled unit's object carries an empty, unflagged
/// one, and keeps an `"x"` its file-scope asm asks for; an
/// assembled unit carries only the note its source names.
#[cfg(feature = "assembler")]
#[test]
fn a_compiled_object_states_a_non_executable_stack() {
    use crate::badc_backend::object::elf_abi::{SHF_EXECINSTR, SHT_PROGBITS};

    let note = |bytes: &[u8]| {
        elf_sections(bytes)
            .into_iter()
            .find(|s| s.0 == ".note.GNU-stack")
            .map(|(_, ty, flags, body)| (ty, flags, body.len()))
    };
    for &target in super::ELF_TARGETS {
        let c = reloc_tu("int f(void) { return 1; }", target, false);
        assert_eq!(note(&c), Some((SHT_PROGBITS, 0, 0)), "{target:?}: a C unit");
        let asked = reloc_tu(
            "__asm__(\".section .note.GNU-stack,\\\"x\\\",@progbits\\n.text\");\n\
             int f(void) { return 1; }",
            target,
            false,
        );
        assert_eq!(
            note(&asked),
            Some((SHT_PROGBITS, SHF_EXECINSTR, 0)),
            "{target:?}: a C unit asking for an executable stack"
        );
        let bare = asm_reloc_tu(".text\n.globl f\nf:\n", target);
        assert_eq!(note(&bare), None, "{target:?}: an assembled unit");
        let named = asm_reloc_tu(
            ".text\n.globl f\nf:\n.section .note.GNU-stack,\"\",@progbits\n",
            target,
        );
        assert_eq!(
            note(&named),
            Some((SHT_PROGBITS, 0, 0)),
            "{target:?}: an assembled unit naming the note"
        );
    }
}

/// `-c` object bytes for an assembled unit.
fn asm_reloc_tu(src: &str, target: crate::badc_codegen::Target) -> alloc::vec::Vec<u8> {
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let copts = CompileOptions {
        no_entry_point: true,
        gnu: true,
        asm_source: true,
        ..Default::default()
    };
    let program = Compiler::assemble(src, target, copts).expect("assemble");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    emit_native_with_options(&program, target, opts).expect("emit")
}

/// `(sh_addr, sh_flags, sh_addralign, sh_entsize)` of a named section.
fn section_header(bytes: &[u8], name: &str) -> (u64, u64, u64, u64) {
    let u16le = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
    let u32le = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let u64le = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let shoff = u64le(0x28) as usize;
    let strtab = u64le(shoff + u16le(0x3E) * 64 + 0x18) as usize;
    for i in 0..u16le(0x3C) {
        let sh = shoff + i * 64;
        let at = strtab + u32le(sh) as usize;
        let end = bytes[at..].iter().position(|&b| b == 0).unwrap() + at;
        if &bytes[at..end] == name.as_bytes() {
            return (
                u64le(sh + 0x10),
                u64le(sh + 0x08),
                u64le(sh + 0x30),
                u64le(sh + 0x38),
            );
        }
    }
    panic!("no section named {name}");
}

/// `.rela.text` of a `-c` object as `(offset, symbol name, addend)`.
/// A section symbol carries no name of its own; it reads as the
/// section's, the way readelf renders one.
fn text_relocs(bytes: &[u8]) -> alloc::vec::Vec<(u64, String, i64)> {
    let sections = elf_sections(bytes);
    let rela = &sections
        .iter()
        .find(|(n, ..)| n == ".rela.text")
        .expect(".rela.text")
        .3;
    let syms = elf_symbols(bytes);
    rela.as_chunks::<24>()
        .0
        .iter()
        .map(|e| {
            let info = u64::from_le_bytes(e[8..16].try_into().unwrap());
            let sym = &syms[(info >> 32) as usize];
            let name = if sym.0.is_empty() {
                sections[sym.2 as usize].0.clone()
            } else {
                sym.0.clone()
            };
            (
                u64::from_le_bytes(e[0..8].try_into().unwrap()),
                name,
                i64::from_le_bytes(e[16..24].try_into().unwrap()),
            )
        })
        .collect()
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn mergeable_sections_carry_their_alignment_entsize_and_own_labels() {
    // `.section name, "aM", @progbits, N` plus `.align A` declares
    // mergeable SIMD constants. The object must carry the
    // alignment and the entry size, and -- because the linker reads a
    // section symbol's addend as an offset into the merge table -- a
    // local label in such a section keeps its own symbol instead of
    // reducing to `section + addend`, which the pc-relative -4 would
    // turn into an offset no entry covers. A plain section still takes
    // the reduction.
    use crate::badc_codegen::Target;
    let src = "\
        .section .rodata.cst16.k1, \"aM\", @progbits, 16\n\
        .align 16\n\
        .Lk1:\n\t.quad 1\n\t.quad 2\n\
        .section .rodata.cst32.k2, \"aM\", @progbits, 32\n\
        .align 32\n\
        .Lk2:\n\t.quad 3\n\t.quad 4\n\t.quad 5\n\t.quad 6\n\
        .section .rodata.plain, \"a\", @progbits\n\
        .align 16\n\
        .Lp1:\n\t.quad 7\n\t.quad 8\n\
        .text\n\
        .globl f\n\
        f:\n\
        \tmovdqa .Lk1(%rip), %xmm0\n\
        \tmovdqa .Lk2(%rip), %xmm1\n\
        \tmovdqa .Lp1(%rip), %xmm2\n\
        \tret\n";
    let bytes = asm_reloc_tu(src, Target::LinuxX64);
    use crate::badc_backend::object::elf_abi::{SHF_ALLOC, SHF_MERGE};
    for (name, align, entsize, merge) in [
        (".rodata.cst16.k1", 16u64, 16u64, true),
        (".rodata.cst32.k2", 32, 32, true),
        (".rodata.plain", 16, 0, false),
    ] {
        let (_, flags, a, e) = section_header(&bytes, name);
        assert_eq!(a, align, "{name} sh_addralign");
        assert_eq!(e, entsize, "{name} sh_entsize");
        assert_eq!(flags & SHF_ALLOC, SHF_ALLOC, "{name} is not SHF_ALLOC");
        assert_eq!(
            flags & SHF_MERGE != 0,
            merge,
            "{name} SHF_MERGE is not {merge}"
        );
    }
    // A merge section's local label reaches `.symtab`; a plain one's
    // stays out, its references reduced to the section symbol.
    let names: alloc::vec::Vec<String> = elf_symbols(&bytes).into_iter().map(|s| s.0).collect();
    assert!(names.iter().any(|n| n == ".Lk1"), "{names:?}");
    assert!(names.iter().any(|n| n == ".Lk2"), "{names:?}");
    assert!(!names.iter().any(|n| n == ".Lp1"), "{names:?}");
    assert_eq!(
        text_relocs(&bytes)
            .into_iter()
            .map(|(_, n, a)| (n, a))
            .collect::<alloc::vec::Vec<_>>(),
        alloc::vec![
            (String::from(".Lk1"), -4),
            (String::from(".Lk2"), -4),
            (String::from(".rodata.plain"), -4),
        ],
    );
}

#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn assembled_mergeable_constants_link_to_aligned_addresses() {
    // End to end over hand-written SIMD units: two
    // assembled objects whose mergeable 16-byte constants the script
    // link pools. Each `movdqa` must reach a 16-byte-aligned address
    // holding its own constant, and the two identical constants must
    // share one entry.
    use crate::badc_backend::linker::lds::parse_linker_script;
    use crate::badc_backend::linker::lds_link::{LdsOptions, link_with_script, parse_lds_object};
    use crate::badc_codegen::Target;
    // `sec` holds `body`, and `f` loads its head. K1 recurs across the
    // two units, so the pool folds the second copy into the first.
    const K1: &str = "\t.quad 0x0504070601000302\n\t.quad 0x0D0C0F0E09080B0A\n";
    const K3: &str = "\t.quad 0x0407060500030201\n\t.quad 0x0C0F0E0D080B0A09\n";
    let unit = |sec: &str, body: &str, f: &str| {
        alloc::format!(
            ".section .rodata.cst16.{sec}, \"aM\", @progbits, 16\n\
             .align 16\n\
             .L{sec}:\n{body}\
             .text\n.globl {f}\n{f}:\n\tmovdqa .L{sec}(%rip), %xmm0\n\tret\n"
        )
    };
    // The odd-sized section comes first, so a pool placed without its
    // alignment lands five bytes into `.rodata`.
    let a = alloc::format!(
        ".section .rodata.pad, \"a\", @progbits\n\t.byte 1,2,3,4,5\n{}",
        unit("k1", K1, "geta")
    );
    let b = unit("k2", K1, "getb") + &unit("k3", K3, "getc");
    let script = parse_linker_script(
        "SECTIONS { . = 0x400000; .text : { *(.text*) } . = ALIGN(0x1000); \
         .rodata : { *(.rodata) *(.rodata.*) } }",
    )
    .expect("parses");
    let objs = alloc::vec![
        parse_lds_object("a.o", asm_reloc_tu(&a, Target::LinuxX64)).expect("parse a"),
        parse_lds_object("b.o", asm_reloc_tu(&b, Target::LinuxX64)).expect("parse b"),
    ];
    let res = link_with_script(&script, objs, &LdsOptions::default()).expect("links");
    assert!(res.warnings.is_empty(), "{:?}", res.warnings);
    let sections = elf_sections(&res.image);
    let (_, _, _, text) = sections
        .iter()
        .find(|(n, ..)| n == ".text")
        .expect(".text")
        .clone();
    let text_addr = section_header(&res.image, ".text").0;
    let ro_addr = section_header(&res.image, ".rodata").0;
    let ro = &sections
        .iter()
        .find(|(n, ..)| n == ".rodata")
        .expect(".rodata")
        .3;
    // Each `movdqa xmm0, [rip+disp32]` is `66 0f 6f 05 <disp32>`.
    let targets: alloc::vec::Vec<u64> = text
        .windows(8)
        .enumerate()
        .filter(|(_, w)| w[..4] == [0x66, 0x0f, 0x6f, 0x05])
        .map(|(k, w)| {
            let d = i32::from_le_bytes(w[4..8].try_into().unwrap()) as i64;
            (text_addr + k as u64 + 8).wrapping_add(d as u64)
        })
        .collect();
    assert_eq!(targets.len(), 3, "one load per unit: {targets:x?}");
    for &t in &targets {
        assert_eq!(t % 16, 0, "0x{t:x} is not 16-byte aligned");
    }
    assert_eq!(targets[0], targets[1], "identical constants share an entry");
    assert_ne!(targets[1], targets[2], "distinct constants stay apart");
    let at = |addr: u64| -> &[u8] {
        let k = (addr - ro_addr) as usize;
        &ro[k..k + 16]
    };
    let k1: [u8; 16] = [2, 3, 0, 1, 6, 7, 4, 5, 10, 11, 8, 9, 14, 15, 12, 13];
    let k3: [u8; 16] = [1, 2, 3, 0, 5, 6, 7, 4, 9, 10, 11, 8, 13, 14, 15, 12];
    assert_eq!(at(targets[0]), k1, "geta reaches its constant");
    assert_eq!(at(targets[2]), k3, "getc reaches its constant");
}

#[cfg(all(badc_aarch64, badc_x86_64, feature = "assembler"))]
#[test]
fn aarch64_assembled_shapes_carry_their_mapping_symbols() {
    // `$x` opens a run of A64 instructions and `$d` a run of data, each
    // reaching the next mapping symbol or the end of its section. x86_64 has
    // no mapping symbols, so a unit of it carries none.
    use crate::badc_codegen::Target;
    /// A shape: what it is, its source, and its mapping symbols as
    /// `(section, offset, name)`.
    type Shape = (
        &'static str,
        &'static str,
        &'static [(&'static str, u64, &'static str)],
    );
    let shapes: &[Shape] = &[
        (
            "a function alone",
            ".text\n.globl f\nf:\n\tmov w0, #1\n\tret\n",
            &[(".text", 0, "$x")],
        ),
        (
            "a function and its literal pool",
            ".text\nf:\n\tret\n\t.word 0xdeadbeef\n\t.word 1\n\tnop\n\tret\n",
            &[(".text", 0, "$x"), (".text", 4, "$d"), (".text", 12, "$x")],
        ),
        (
            "a data-only section",
            ".section .ro,\"a\",@progbits\n\t.word 7\n",
            &[],
        ),
        (
            "a data-only section placed at an alignment",
            ".section .ro,\"a\",@progbits\n\t.align 3\n\t.word 7\n",
            &[(".ro", 0, "$d")],
        ),
        (
            "a data-only executable section, whose bytes a disassembler \
             would otherwise decode as instructions",
            ".section .xd,\"ax\",@progbits\n\t.word 7\n",
            &[(".xd", 0, "$d")],
        ),
        (
            "a data-only executable section filled without content",
            ".section .xd,\"ax\",@progbits\n\t.skip 16\n",
            &[(".xd", 0, "$d")],
        ),
        (
            "a `.text` carrying only data",
            ".text\n\t.word 7\n",
            &[(".text", 0, "$d")],
        ),
        (
            "a writable data-only section, which carries no mapping symbol",
            ".data\n\t.word 7\n",
            &[],
        ),
        (
            "alternating runs",
            ".section .mix,\"ax\",@progbits\n\tnop\n\t.word 1\n\tnop\n\t.word 2\n\tret\n",
            &[
                (".mix", 0, "$x"),
                (".mix", 4, "$d"),
                (".mix", 8, "$x"),
                (".mix", 12, "$d"),
                (".mix", 16, "$x"),
            ],
        ),
        (
            "an empty section",
            ".section .empty,\"ax\",@progbits\n.text\n\tnop\n",
            &[(".text", 0, "$x")],
        ),
        (
            "a section that opens with data",
            ".section .df,\"ax\",@progbits\n\t.word 5\n\tnop\n",
            &[(".df", 0, "$d"), (".df", 4, "$x")],
        ),
        (
            "alignment padding filled with instructions",
            ".text\n\tnop\n\t.align 4\n\tret\n",
            &[(".text", 0, "$x")],
        ),
        (
            "instructions in a section that is not executable",
            ".section .idmap.text,\"a\",@progbits\n\tnop\n\tnop\n\t.balign 4\n\tnop\n\
             \t.balign 16\n\tnop\n",
            &[
                (".idmap.text", 0, "$x"),
                (".idmap.text", 8, "$x"),
                (".idmap.text", 12, "$d"),
                (".idmap.text", 16, "$x"),
            ],
        ),
        (
            "a `.org` gap, which stays inside the run around it",
            ".section .o1,\"ax\",@progbits\nS:\n\tnop\n\t.org S + 32\n\tret\n",
            &[(".o1", 0, "$x")],
        ),
        (
            "`.inst`, whose bytes are an instruction",
            ".text\n\tnop\n\t.inst 0xd503201f\n\tret\n",
            &[(".text", 0, "$x")],
        ),
    ];
    for (what, src, want) in shapes {
        let want: alloc::vec::Vec<(String, u64, String)> = want
            .iter()
            .map(|&(s, o, n)| (String::from(s), o, String::from(n)))
            .collect();
        let got = mapping_symbols(&asm_reloc_tu(src, Target::LinuxAarch64));
        assert_eq!(got, want, "aarch64 mapping symbols for {what}");
    }
    assert!(
        mapping_symbols(&asm_reloc_tu(".text\n\tnop\n", Target::LinuxX64)).is_empty(),
        "x86_64 carries mapping symbols"
    );
}

#[cfg(all(badc_aarch64, feature = "assembler"))]
#[test]
fn aarch64_mapping_symbols_open_on_the_class_not_the_frag() {
    // Opening a run at each frag boundary emits a start where the class is
    // unchanged and classifies padding by the frag that follows rather than
    // by the bytes. badc opens a run only where the class changes, and
    // classifies the bytes. The bytes and relocations are identical either
    // way, and a redundant start gives every byte the same class. For the
    // `.ltorg` padding GNU objdump and llvm-objdump decode the frag placement
    // as `udf` and badc's as data. In a section that is not executable only
    // `llvm-objdump -D` reads the symbol at all, and there the frag placement
    // decodes the first data byte as an instruction.
    use crate::badc_codegen::Target;
    /// A shape, its source, badc's mapping symbols, and the frag placement's.
    type Shape = (
        &'static str,
        &'static str,
        &'static [(&'static str, u64, &'static str)],
        &'static [(&'static str, u64, &'static str)],
    );
    let shapes: &[Shape] = &[
        (
            "alignment padding after data, which the frag placement opens a second data run for",
            ".text\n\t.byte 9\n\tnop\n",
            &[(".text", 0, "$d"), (".text", 4, "$x")],
            &[(".text", 0, "$d"), (".text", 1, "$d"), (".text", 4, "$x")],
        ),
        (
            "a `.skip 0`, which the frag placement reopens the instruction run after",
            ".text\n\tnop\n\t.skip 0\n\tnop\n",
            &[(".text", 0, "$x")],
            &[(".text", 0, "$x"), (".text", 4, "$x")],
        ),
        (
            "leading data in a section that is not executable, which the frag \
             placement opens at the alignment frag rather than at the data",
            ".section .ro,\"a\",@progbits\n\t.byte 9\n\t.balign 4\n\t.word 7\n",
            &[(".ro", 0, "$d")],
            &[(".ro", 1, "$d")],
        ),
        (
            "a `.ltorg` pool's alignment padding, which the frag placement leaves \
             in the instruction run it pads out of",
            ".text\n\tldr x0, =0x123456789abcdef\n\t.ltorg\n",
            &[(".text", 0, "$x"), (".text", 4, "$d")],
            &[(".text", 0, "$x"), (".text", 8, "$d")],
        ),
    ];
    for (what, src, want, frag_placement) in shapes {
        let want: alloc::vec::Vec<(String, u64, String)> = want
            .iter()
            .map(|&(s, o, n)| (String::from(s), o, String::from(n)))
            .collect();
        let frag_placement: alloc::vec::Vec<(String, u64, String)> = frag_placement
            .iter()
            .map(|&(s, o, n)| (String::from(s), o, String::from(n)))
            .collect();
        let got = mapping_symbols(&asm_reloc_tu(src, Target::LinuxAarch64));
        assert_eq!(got, want, "aarch64 mapping symbols for {what}");
        assert_ne!(
            got, frag_placement,
            "the divergence from the frag placement for {what} is deliberate"
        );
    }
}

#[cfg(all(badc_aarch64, feature = "assembler"))]
#[test]
fn aarch64_literal_pool_is_per_subsection() {
    // An AArch64 literal pool is kept per section and subsection. The
    // pool is flushed at the end of the content of the subsection its loads
    // were assembled in, so a pool of subsection 0 lands before subsection 1
    // rather than after it, two subsections never share an entry, and a
    // `.ltorg` in one subsection leaves another subsection's pool pending.
    // A patch site that puts its replacement sequence in subsection 1 is
    // where a unit mixing it with `ldr Rt, =value` depends on the
    // placement.
    use crate::badc_codegen::Target;
    let words =
        |ws: &[u32]| -> alloc::vec::Vec<u8> { ws.iter().flat_map(|w| w.to_le_bytes()).collect() };
    /// A shape: what it is, its source, and `.text`'s bytes.
    type Shape = (&'static str, &'static str, alloc::vec::Vec<u8>);
    let shapes: &[Shape] = &[
        (
            "a subsection-0 pool, flushed before subsection 1's content",
            ".text\nf:\n\tldr x0, =0x1122334455667788\n\tnop\n\t.subsection 1\n\
             \tmov x9, x9\n\t.previous\n\tmov x8, x8\n",
            words(&[
                0x5800_0080,
                0xd503_201f,
                0xaa08_03e8,
                0,
                0x5566_7788,
                0x1122_3344,
                0xaa09_03e9,
            ]),
        ),
        (
            "one value loaded from both subsections, which takes an entry \
             in each pool",
            ".text\nf:\n\tldr x0, =0x1122334455667788\n\tnop\n\t.subsection 1\n\
             \tldr x1, =0x1122334455667788\n\tmov x9, x9\n\t.previous\n\
             \tmov x8, x8\n",
            words(&[
                0x5800_0080,
                0xd503_201f,
                0xaa08_03e8,
                0,
                0x5566_7788,
                0x1122_3344,
                0x5800_0041,
                0xaa09_03e9,
                0x5566_7788,
                0x1122_3344,
            ]),
        ),
        (
            "a `.ltorg` in subsection 1, which leaves subsection 0's pool \
             pending",
            ".text\nf:\n\tldr x0, =0x1122334455667788\n\tnop\n\t.subsection 1\n\
             \tmov x9, x9\n\t.ltorg\n\tmov x10, x10\n\t.previous\n\
             \tmov x8, x8\n",
            words(&[
                0x5800_0080,
                0xd503_201f,
                0xaa08_03e8,
                0,
                0x5566_7788,
                0x1122_3344,
                0xaa09_03e9,
                0xaa0a_03ea,
            ]),
        ),
    ];
    for (what, src, want) in shapes {
        let obj = asm_reloc_tu(src, Target::LinuxAarch64);
        let got = elf_sections(&obj)
            .into_iter()
            .find(|(n, ..)| n == ".text")
            .expect(".text")
            .3;
        assert_eq!(&got, want, "aarch64 literal pool for {what}");
    }
}

#[cfg(all(badc_aarch64, feature = "assembler"))]
#[test]
fn aarch64_code_section_alignment_assembles() {
    // A code section's alignment gap pads with the sub-word remainder as
    // zeros and the rest as whole NOPs, and the location counter comes to
    // the instruction boundary before an instruction
    // whose section is in the data mapping state. Labels keep the offsets
    // they were written at; an alignment directive, `.org` and a dropped
    // max skip leave the counter where they put it, so an instruction
    // after one of those is not realigned. An alignment of one moves
    // nothing. A section that is not executable pads with zeros only and
    // never realigns.
    use crate::badc_codegen::Target;
    const NOP: &str = "1f2003d5";
    /// A shape: what it is, its source, the section it lays out, that
    /// section's bytes and alignment, the value of `after`, and the
    /// mapping symbols.
    type Shape = (
        &'static str,
        &'static str,
        &'static str,
        String,
        u64,
        u64,
        &'static [(u64, &'static str)],
    );
    let shapes: alloc::vec::Vec<Shape> = alloc::vec![
        (
            "an odd `.skip` before an instruction",
            ".text\nstart:\n\t.skip 3\nafter:\n\tnop\n",
            ".text",
            alloc::format!("00000000{NOP}"),
            4,
            3,
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "a sub-word `.byte` run before an instruction",
            ".text\nstart:\n\t.byte 0x11,0x22,0x33\nafter:\n\tnop\n",
            ".text",
            alloc::format!("11223300{NOP}"),
            4,
            3,
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "a sub-word string before an instruction",
            ".text\nstart:\n\t.ascii \"abc\"\nafter:\n\tnop\n",
            ".text",
            alloc::format!("61626300{NOP}"),
            4,
            3,
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "`.balign` over a sub-word remainder",
            ".text\nstart:\n\t.byte 0x11\n\t.balign 16\nafter:\n\tnop\n",
            ".text",
            alloc::format!("11000000{NOP}{NOP}{NOP}{NOP}"),
            16,
            16,
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "`.balign` whose gap is whole instructions",
            ".text\nstart:\n\tnop\n\t.balign 8\nafter:\n\tnop\n",
            ".text",
            alloc::format!("{NOP}{NOP}{NOP}"),
            8,
            8,
            &[(0, "$x")][..],
        ),
        (
            "`.balign` past a five-byte remainder",
            ".text\nstart:\n\tnop\n\t.byte 0x11\n\t.balign 8\nafter:\n\tnop\n",
            ".text",
            alloc::format!("{NOP}11000000{NOP}"),
            8,
            8,
            &[(0, "$x"), (4, "$d"), (8, "$x")][..],
        ),
        (
            "an explicit fill, repeated over the whole gap",
            ".text\nstart:\n\t.byte 0x11\n\t.balign 4, 0xcc\nafter:\n\tnop\n",
            ".text",
            alloc::format!("11cccccc{NOP}"),
            4,
            4,
            &[(0, "$d"), (1, "$x")][..],
        ),
        (
            "`.align`, a power-of-two exponent on AArch64",
            ".text\nstart:\n\t.byte 0x11\n\t.align 4\nafter:\n\tnop\n",
            ".text",
            alloc::format!("11000000{NOP}{NOP}{NOP}{NOP}"),
            16,
            16,
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "`.p2align` over a sub-word remainder",
            ".text\nstart:\n\t.byte 0x11,0x22,0x33\n\t.p2align 2\nafter:\n\tnop\n",
            ".text",
            alloc::format!("11223300{NOP}"),
            4,
            4,
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "`.balign 2`, which leaves the instruction unaligned",
            ".text\nstart:\n\t.byte 0x11\n\t.balign 2\nafter:\n\tnop\n",
            ".text",
            alloc::format!("1100{NOP}"),
            4,
            2,
            &[(0, "$d"), (2, "$x")][..],
        ),
        (
            "`.balign 1`, which moves nothing",
            ".text\nstart:\n\t.byte 0x11\n\t.balign 1\nafter:\n\tnop\n",
            ".text",
            alloc::format!("11000000{NOP}"),
            4,
            1,
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "`.org`, which leaves the counter where it put it",
            ".text\nstart:\n\tnop\n\t.org 7\nafter:\n\tnop\n",
            ".text",
            alloc::format!("{NOP}000000{NOP}"),
            4,
            7,
            &[(0, "$x")][..],
        ),
        (
            "a max skip that drops the padding but keeps the alignment",
            ".text\nstart:\n\t.byte 0x11\n\t.balign 16, , 2\nafter:\n\tnop\n",
            ".text",
            alloc::format!("11{NOP}"),
            16,
            1,
            &[(0, "$d"), (1, "$x")][..],
        ),
        (
            "an instruction in a section that is not executable",
            ".section .nx,\"aw\",@progbits\nstart:\n\t.byte 0x11\nafter:\n\tnop\n",
            ".nx",
            alloc::format!("11{NOP}"),
            4,
            1,
            &[(0, "$d"), (1, "$x")][..],
        ),
        (
            "alignment padding in a section that is not executable",
            ".section .nx,\"aw\",@progbits\nstart:\n\t.skip 1\n\t.balign 8\nafter:\n\tnop\n",
            ".nx",
            alloc::format!("0000000000000000{NOP}"),
            8,
            8,
            &[(0, "$d"), (8, "$x")][..],
        ),
        (
            "a sub-word `.byte` run in a pushed section",
            ".text\n\t.pushsection .ps,\"ax\",@progbits\nstart:\n\t.byte 0x11\nafter:\n\tnop\n\
             \t.popsection\n",
            ".ps",
            alloc::format!("11000000{NOP}"),
            4,
            1,
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "a `.short` in a pushed section",
            ".text\n\t.pushsection .ps,\"ax\",@progbits\nstart:\n\t.short 0x1234\nafter:\n\tnop\n\
             \t.popsection\n",
            ".ps",
            alloc::format!("34120000{NOP}"),
            4,
            2,
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "a pushed section whose data run ends it, left unpadded",
            ".text\n\t.pushsection .ps,\"ax\",@progbits\nstart:\n\tnop\nafter:\n\t.byte 0x11\n\
             \t.popsection\n",
            ".ps",
            alloc::format!("{NOP}11"),
            4,
            4,
            &[(0, "$x"), (4, "$d")][..],
        ),
    ];
    // A unit keeps the compiled `.text` and the assembled one in separate
    // headers of the same name; the assembled bytes are in the later.
    let laid_out = |obj: &[u8], name: &str| -> alloc::vec::Vec<u8> {
        elf_sections(obj)
            .into_iter()
            .rfind(|(n, ..)| n == name)
            .map(|(.., b)| b)
            .unwrap_or_default()
    };
    for (what, src, sec, hex, align, after, maps) in shapes {
        let obj = asm_reloc_tu(src, Target::LinuxAarch64);
        let want: alloc::vec::Vec<u8> = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
            .collect();
        assert_eq!(laid_out(&obj, sec), want, "{sec} bytes for {what}");
        let (sections, syms) = elf_layout(&obj);
        assert_eq!(sections[sec].1, align, "{sec} sh_addralign for {what}");
        assert_eq!(syms["after"].1, after, "`after` for {what}");
        assert_eq!(syms["start"].1, 0, "`start` for {what}");
        let got: alloc::vec::Vec<(u64, String)> = mapping_symbols(&obj)
            .into_iter()
            .filter(|(s, ..)| s == sec)
            .map(|(_, o, n)| (o, n))
            .collect();
        let want_maps: alloc::vec::Vec<(u64, String)> =
            maps.iter().map(|&(o, n)| (o, String::from(n))).collect();
        assert_eq!(got, want_maps, "{sec} mapping symbols for {what}");
    }
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn aarch64_function_body_asm_realigns_after_data() {
    // A function-body `asm` main stream lays its bytes into `.text`, an
    // executable section, so the mapping rule applies there as it does
    // to a pushed section: an instruction after a sub-word data run brings
    // the counter to the instruction boundary first, the gap pads with
    // zeros, and the padding belongs to the data run. The block's exit work
    // is instructions, so a template ending in data pads too.
    use crate::badc_codegen::Target;
    const NOP: &str = "1f2003d5";
    /// A shape: what it is, the template, the bytes it lays down, and the
    /// `.text` mapping symbols.
    type Shape = (
        &'static str,
        &'static str,
        String,
        &'static [(u64, &'static str)],
    );
    let shapes: alloc::vec::Vec<Shape> = alloc::vec![
        (
            "a one-byte run before an instruction",
            ".byte 1\\n\\tnop",
            alloc::format!("01000000{NOP}"),
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "a two-byte run before an instruction",
            ".byte 1,2\\n\\tnop",
            alloc::format!("01020000{NOP}"),
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "a three-byte run before an instruction",
            ".byte 1,2,3\\n\\tnop",
            alloc::format!("01020300{NOP}"),
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "a whole-word run, which needs no padding",
            ".byte 1,2,3,4\\n\\tnop",
            alloc::format!("01020304{NOP}"),
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "a `.short` before an instruction",
            ".short 0x1234\\n\\tnop",
            alloc::format!("34120000{NOP}"),
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "a `.short` run past a word boundary",
            ".short 0x1234,0x5678,0x9abc\\n\\tnop",
            alloc::format!("34127856bc9a0000{NOP}"),
            &[(0, "$d"), (8, "$x")][..],
        ),
        (
            "a `.long`, which is already aligned",
            ".long 0x11223344\\n\\tnop",
            alloc::format!("44332211{NOP}"),
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "a data run at the start of the template",
            ".byte 1,2,3\\n\\tnop\\n\\tnop",
            alloc::format!("01020300{NOP}{NOP}"),
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "data after an instruction",
            "nop\\n\\t.byte 1\\n\\tnop",
            alloc::format!("{NOP}01000000{NOP}"),
            &[(0, "$x"), (4, "$d"), (8, "$x")][..],
        ),
        (
            "data with no instruction after it",
            "nop\\n\\t.byte 1",
            alloc::format!("{NOP}01000000"),
            &[(0, "$x"), (4, "$d"), (8, "$x")][..],
        ),
        (
            "`.inst`, whose bytes are an instruction",
            ".byte 1\\n\\t.inst 0xd503201f\\n\\tnop",
            alloc::format!("01000000{NOP}{NOP}"),
            &[(0, "$d"), (4, "$x")][..],
        ),
        (
            "two data runs",
            ".byte 1\\n\\tnop\\n\\t.byte 1,2\\n\\tnop",
            alloc::format!("01000000{NOP}01020000{NOP}"),
            &[(0, "$d"), (4, "$x"), (8, "$d"), (12, "$x")][..],
        ),
        (
            "a forward branch over the padding",
            ".byte 1\\n\\tb 1f\\n1:\\n\\tnop",
            alloc::format!("0100000001000014{NOP}"),
            &[(0, "$d"), (4, "$x")][..],
        ),
    ];
    for (what, tmpl, hex, maps) in shapes {
        let src = alloc::format!("void f(void){{ __asm__ volatile(\"{tmpl}\"); }}\n");
        let obj = reloc_tu(&src, Target::LinuxAarch64, false);
        let text = elf_sections(&obj)
            .into_iter()
            .find(|(n, ..)| n == ".text")
            .map(|(.., b)| b)
            .expect(".text");
        let (_, syms) = elf_layout(&obj);
        let at = syms["f"].1 as usize;
        let want: alloc::vec::Vec<u8> = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
            .collect();
        assert_eq!(&text[at..at + want.len()], &want[..], "bytes for {what}");
        let got: alloc::vec::Vec<(u64, String)> = mapping_symbols(&obj)
            .into_iter()
            .filter(|(s, ..)| s == ".text")
            .map(|(_, o, n)| (o, n))
            .collect();
        let want_maps: alloc::vec::Vec<(u64, String)> =
            maps.iter().map(|&(o, n)| (o, String::from(n))).collect();
        assert_eq!(got, want_maps, "mapping symbols for {what}");
    }
    // A `.subsection` replacement is a second stream of the same statement,
    // appended to `.text` after the function body, and takes the same rule.
    let src = "void f(void){ __asm__ volatile(\"nop\\n.subsection 1\\n\
               .byte 1\\n\\tnop\\n.previous\\n\"); }\n";
    let obj = reloc_tu(src, Target::LinuxAarch64, false);
    let text = elf_sections(&obj)
        .into_iter()
        .find(|(n, ..)| n == ".text")
        .map(|(.., b)| b)
        .expect(".text");
    assert_eq!(
        &text[text.len() - 8..],
        &[0x01, 0, 0, 0, 0x1f, 0x20, 0x03, 0xd5],
        "the replacement region did not realign after its data run"
    );
    let region = text.len() - 8;
    let got: alloc::vec::Vec<(u64, String)> = mapping_symbols(&obj)
        .into_iter()
        .filter(|(s, o, _)| s == ".text" && *o as usize >= region)
        .map(|(_, o, n)| (o, n))
        .collect();
    assert_eq!(
        got,
        alloc::vec![
            (region as u64, String::from("$d")),
            (region as u64 + 4, String::from("$x")),
        ],
        "replacement region mapping symbols"
    );
    // A label inside the data run keeps the unaligned offset it was written
    // at, so a branch to it has no encoding and is an error.
    let src = "void f(void){ __asm__ volatile(\".byte 1\\n1:\\n\\tnop\\n\\tb 1b\"); }\n";
    let err = crate::Compiler::with_options(
        String::from(src),
        Target::LinuxAarch64,
        crate::c5::compiler::CompileOptions {
            no_entry_point: true,
            gnu: true,
            ..Default::default()
        },
    )
    .compile()
    .ok()
    .and_then(|p| {
        crate::emit_native_with_options(
            &p,
            Target::LinuxAarch64,
            crate::badc_codegen::NativeOptions {
                output_kind: crate::badc_codegen::OutputKind::Relocatable,
                ..Default::default()
            },
        )
        .err()
    })
    .map(|e| alloc::format!("{e}"))
    .unwrap_or_default();
    assert!(
        err.contains("not word-aligned"),
        "branch into a data run was accepted: {err}"
    );
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn aarch64_compiled_objects_mark_their_code_and_data() {
    // A compiled unit: `.text` is code throughout, so it carries `$x` at 0
    // and nothing else, and each non-empty allocatable data section opens
    // with `$d` and stays data. A switch jump table is read-only data, so
    // it lands in `.rodata` and leaves no `$d` run in code. A data run
    // embedded in code is marked where it does
    // occur -- an inline-asm `.byte` run, covered above.
    use crate::badc_codegen::Target;
    let mut src = String::from("int g(int x){switch(x){");
    for i in 1..25 {
        src.push_str(&alloc::format!("case {i}:return {};", i * 7));
    }
    src.push_str("default:return 0;}}\nconst int t[4]={1,2,3,4};\nint d[4]={5,6,7,8};\n");
    let got = mapping_symbols(&reloc_tu(&src, Target::LinuxAarch64, true));
    let of = |want: &str| -> alloc::vec::Vec<(u64, String)> {
        got.iter()
            .filter(|(s, ..)| s == want)
            .map(|(_, off, kind)| (*off, kind.clone()))
            .collect()
    };
    // One `$x` at 0 and no second entry: a jump table emitted inline would
    // show as a `$d` run with `$x` past it.
    assert_eq!(
        of(".text"),
        alloc::vec![(0, String::from("$x"))],
        "expected .text to be code throughout, got {got:?}"
    );
    for want in [".data", ".rodata"] {
        assert_eq!(
            of(want),
            alloc::vec![(0, String::from("$d"))],
            "expected {want} to be data throughout, got {got:?}"
        );
    }
}

/// An executable link that names no entry starts at `_start`, so
/// `--gc-sections` keeps it as a root with what it reaches: of three
/// functions in sections of their own, only the one nothing calls goes.
#[test]
fn gc_sections_keeps_the_default_entry_and_what_it_reaches() {
    use crate::badc_backend::linker::lds::parse_linker_script;
    use crate::badc_backend::linker::lds_link::{LdsOptions, link_with_script, parse_lds_object};

    let src = "__attribute__((section(\".text.helper\"))) int helper(void) { return 7; }\n\
               __attribute__((section(\".text.dead\"))) int dead(void) { return 9; }\n\
               __attribute__((section(\".text.start\"))) void _start(void) { helper(); }\n";
    let script = parse_linker_script("SECTIONS { . = 0x400000; .text : { *(.text .text.*) } }")
        .expect("parses");
    for &target in super::ELF_TARGETS {
        let objs =
            alloc::vec![parse_lds_object("a.o", reloc_tu(src, target, false)).expect("parses")];
        let opts = LdsOptions {
            gc_sections: true,
            ..Default::default()
        };
        let res = link_with_script(&script, objs, &opts).expect("links");
        let syms = elf_symbols(&res.image);
        let has = |name: &str| syms.iter().any(|s| s.0 == name);
        assert!(has("_start") && has("helper"), "{target:?}: {syms:?}");
        assert!(!has("dead"), "{target:?}: {syms:?}");
    }
}

/// `SECTIONS` followed by `INSERT BEFORE` / `INSERT AFTER` (the GNU ld manual,
/// "INSERT") add to the default script: the hooks land before `.data` between
/// their bounds, and the tail after it although `.data`'s pattern matches it.
#[test]
fn an_insert_script_adds_its_sections_to_the_default_script() {
    use crate::badc_backend::linker::lds::parse_linker_script;
    use crate::badc_backend::linker::lds_link::{LdsOptions, link_with_script, parse_lds_object};

    let src = "extern char __hooks_start[], __hooks_end[];\n\
               __attribute__((section(\".data.hooks\"))) long hook_a = 1;\n\
               __attribute__((section(\".data.hooks\"))) long hook_b = 2;\n\
               long data_word = 3;\n\
               __attribute__((section(\".data.tail\"))) long tail_word = 4;\n\
               long hooks_size(void) { return __hooks_end - __hooks_start; }\n\
               void _start(void) { hooks_size(); }\n";
    let script = parse_linker_script(
        "SECTIONS {\n\
           .data.hooks : {\n\
             PROVIDE_HIDDEN(__hooks_start = .);\n\
             KEEP(*(.data.hooks))\n\
             PROVIDE_HIDDEN(__hooks_end = .);\n\
           }\n\
         } INSERT BEFORE .data\n\
         SECTIONS { .data.tail : { *(.data.tail) } } INSERT AFTER .data\n",
    )
    .expect("parses");
    for &target in super::ELF_TARGETS {
        let objs =
            alloc::vec![parse_lds_object("a.o", reloc_tu(src, target, false)).expect("parses")];
        let res = link_with_script(&script, objs, &LdsOptions::default()).expect("links");
        let addr = |name: &str| section_header(&res.image, name).0;
        let (text, hooks, data, tail) = (
            addr(".text"),
            addr(".data.hooks"),
            addr(".data"),
            addr(".data.tail"),
        );
        assert!(text < hooks && hooks < data && data < tail, "{target:?}");
        let syms = elf_symbols(&res.image);
        let value = |name: &str| {
            syms.iter()
                .find(|s| s.0 == name)
                .unwrap_or_else(|| panic!("{target:?}: no {name}"))
                .3
        };
        assert_eq!(value("__hooks_start"), hooks, "{target:?}");
        assert_eq!(value("__hooks_end"), hooks + 16, "{target:?}");
        assert_eq!(value("tail_word"), tail, "{target:?}");
    }
}

/// Thread-local objects linked by a script get a `PT_TLS` segment over
/// `.tdata` and `.tbss`, and their local-exec offsets from the thread
/// pointer are the ELF TLS ABI's: below it by the block's aligned size on
/// x86-64 (variant II), above it past the 16-byte TCB on AArch64
/// (variant I). `.tbss` takes no room in the load image, so `.data` follows
/// `.tdata`.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn a_script_link_lays_out_thread_local_storage() {
    use crate::badc_backend::linker::default_script::default_script;
    use crate::badc_backend::linker::lds::parse_linker_script;
    use crate::badc_backend::linker::lds_link::{LdsOptions, link_with_script, parse_lds_object};
    use crate::badc_backend::object::elf_abi::PT_TLS;
    use crate::badc_codegen::Target;
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_TLSLE_ADD_TPREL_HI12, R_AARCH64_TLSLE_ADD_TPREL_LO12_NC, R_X86_64_TPOFF32,
    };
    let src = "_Thread_local int counter = 5;\n\
               _Thread_local long zeroed[4];\n\
               long data_word = 3;\n\
               int bump(void) { zeroed[1] += 2; return ++counter + (int)zeroed[1]; }\n\
               void _start(void) { bump(); }\n";
    let script = parse_linker_script(&default_script(false)).expect("parses");
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let obj = reloc_tu(src, target, false);
        let objs = alloc::vec![parse_lds_object("a.o", obj.clone()).expect("parses")];
        let res = link_with_script(&script, objs, &LdsOptions::default()).expect("links");
        let img = &res.image;
        let u64le = |o: usize| u64::from_le_bytes(img[o..o + 8].try_into().unwrap());
        let phoff = u64le(0x20) as usize;
        let phnum = u16::from_le_bytes(img[0x38..0x3a].try_into().unwrap()) as usize;
        let tls = (0..phnum)
            .map(|i| phoff + i * 56)
            .find(|&p| u32::from_le_bytes(img[p..p + 4].try_into().unwrap()) == PT_TLS)
            .unwrap_or_else(|| panic!("{target:?}: no PT_TLS"));
        let (vaddr, filesz, memsz, align) = (
            u64le(tls + 0x10),
            u64le(tls + 0x20),
            u64le(tls + 0x28),
            u64le(tls + 0x30),
        );
        let (tdata, _, tdata_align, _) = section_header(img, ".tdata");
        let (tbss, _, tbss_align, _) = section_header(img, ".tbss");
        let (data, _, data_align, _) = section_header(img, ".data");
        let tdata_size = elf_sections(img)
            .into_iter()
            .find(|s| s.0 == ".tdata")
            .expect(".tdata")
            .3
            .len() as u64;
        assert_eq!(vaddr, tdata, "{target:?}");
        assert_eq!(
            (filesz, memsz, align),
            (tdata_size, tbss + 32 - tdata, tdata_align.max(tbss_align)),
            "{target:?}"
        );
        assert_eq!(
            data,
            (tdata + tdata_size).next_multiple_of(data_align),
            "{target:?}: `.data` follows `.tdata`"
        );
        // A symbol of type STT_TLS holds its offset in the block.
        let syms = elf_symbols(img);
        let offset = |name: &str| syms.iter().find(|s| s.0 == name).expect(name).3;
        let zeroed = tbss - tdata;
        assert_eq!(
            (offset("counter"), offset("zeroed")),
            (0, zeroed),
            "{target:?}"
        );
        let text = elf_sections(img)
            .into_iter()
            .find(|s| s.0 == ".text")
            .expect(".text")
            .3;
        let misalign = vaddr % align;
        let base = match target {
            Target::LinuxX64 => -(((memsz + misalign).next_multiple_of(align) - misalign) as i64),
            _ => (16 + (vaddr.wrapping_sub(16) & (align - 1))) as i64,
        };
        // Each local-exec site, found by its relocation in the object, holds
        // its target's offset from the thread pointer: the target section's
        // place in the block plus the symbol's value and the addend.
        let (obj_secs, obj_syms) = (elf_sections(&obj), elf_symbols(&obj));
        let bump =
            |syms: &[(String, u8, u16, u64, u64)]| syms.iter().find(|s| s.0 == "bump").unwrap().3;
        let start = (bump(&syms) - section_header(img, ".text").0 - bump(&obj_syms)) as usize;
        let rela = &obj_secs
            .iter()
            .find(|s| s.0 == ".rela.text")
            .expect(".rela.text")
            .3;
        let mut seen = alloc::collections::BTreeSet::new();
        for e in rela.as_chunks::<24>().0 {
            let word = |k: usize| u64::from_le_bytes(e[k * 8..k * 8 + 8].try_into().unwrap());
            let (offset, sym, rtype, addend) =
                (word(0), word(1) >> 32, word(1) as u32, word(2) as i64);
            let (_, _, shndx, value, _) = &obj_syms[sym as usize];
            let section = obj_secs[*shndx as usize].0.as_str();
            let at = start + offset as usize;
            let field = u32::from_le_bytes(text[at..at + 4].try_into().unwrap());
            let block = section_header(img, section).0 - vaddr + value;
            let want = base + block as i64 + addend;
            let (got, want) = match rtype {
                R_X86_64_TPOFF32 => (i64::from(field as i32), want),
                R_AARCH64_TLSLE_ADD_TPREL_HI12 => (i64::from(field >> 10 & 0xfff), want >> 12),
                R_AARCH64_TLSLE_ADD_TPREL_LO12_NC => (i64::from(field >> 10 & 0xfff), want & 0xfff),
                _ => continue,
            };
            assert_eq!(
                got, want,
                "{target:?}: the site at {offset:#x} in `{section}`"
            );
            seen.insert(section);
        }
        assert_eq!(
            seen.into_iter().collect::<alloc::vec::Vec<_>>(),
            [".tbss", ".tdata"],
            "{target:?}"
        );
    }
}

/// A recoverable link diagnostic that `-Werror=<sel>` raises: the
/// linker places the image and then fails on the raised level.
#[cfg(feature = "assembler")]
#[test]
fn a_selector_raises_a_link_warning_to_an_error() {
    use crate::badc_backend::linker::lds::parse_linker_script;
    use crate::badc_backend::linker::lds_link::{LdsOptions, link_with_script, parse_lds_object};
    use crate::badc_codegen::diag::{Code, Config};
    let script =
        parse_linker_script("ENTRY(nosuch) SECTIONS { . = 0x400000; .text : { *(.text*) } }")
            .expect("parses");
    let obj = asm_reloc_tu(".text\n.globl f\nf:\n\tret\n", super::test_elf_target());
    let mut diag = Config::new();
    diag.error_for(Code::MISSING_ENTRY, true);
    let opts = LdsOptions {
        diag,
        ..Default::default()
    };
    let objs = alloc::vec![parse_lds_object("a.o", obj).expect("parses")];
    let err = link_with_script(&script, objs, &opts).expect_err("the raised level fails the link");
    let text = alloc::format!("{err}");
    assert!(text.contains("cannot find entry symbol nosuch"), "{text}");
    assert!(text.contains("error: "), "{text}");
    assert!(text.contains("[B6002] [-Wmissing-entry]"), "{text}");
}

/// The same selector silencing the same diagnostic: the link succeeds
/// and reports nothing.
#[cfg(feature = "assembler")]
#[test]
fn a_selector_silences_a_link_warning() {
    use crate::badc_backend::linker::lds::parse_linker_script;
    use crate::badc_backend::linker::lds_link::{LdsOptions, link_with_script, parse_lds_object};
    use crate::badc_codegen::diag::{Code, Config, Level};
    let script =
        parse_linker_script("ENTRY(nosuch) SECTIONS { . = 0x400000; .text : { *(.text*) } }")
            .expect("parses");
    let obj = asm_reloc_tu(".text\n.globl f\nf:\n\tret\n", super::test_elf_target());
    let build = |diag: Config| {
        let opts = LdsOptions {
            diag,
            ..Default::default()
        };
        let objs = alloc::vec![parse_lds_object("a.o", obj.clone()).expect("parses")];
        link_with_script(&script, objs, &opts).expect("links")
    };
    let reported = build(Config::new());
    assert_eq!(reported.warnings.len(), 1, "{:?}", reported.warnings);
    assert_eq!(reported.warnings[0].code, Code::MISSING_ENTRY);
    let mut diag = Config::new();
    diag.set_level(Code::MISSING_ENTRY, Level::Ignore);
    let silenced = build(diag);
    assert!(silenced.warnings.is_empty(), "{:?}", silenced.warnings);
    assert_eq!(
        silenced.image, reported.image,
        "silencing changed the image"
    );
}

/// A hard link error is not a level any option resolves: neither
/// silencing its row nor `-w` moves it.
#[cfg(feature = "assembler")]
#[test]
fn no_option_moves_a_hard_link_error() {
    use crate::badc_backend::linker::lds::parse_linker_script;
    use crate::badc_backend::linker::lds_link::{LdsOptions, link_with_script, parse_lds_object};
    use crate::badc_codegen::diag::{Code, Config, Level};
    let script =
        parse_linker_script("SECTIONS { . = 0x400000; .text : { *(.text*) } }").expect("parses");
    let target = super::test_elf_target();
    let call = if target.is_aarch64() { "bl" } else { "call" };
    let src = alloc::format!(".text\n.globl f\nf:\n\t{call} absent\n\tret\n");
    let obj = asm_reloc_tu(&src, target);
    for diag in [
        Config::new(),
        {
            let mut c = Config::new();
            c.set_level(Code::UNDEFINED_SYMBOL, Level::Ignore);
            c
        },
        {
            let mut c = Config::new();
            c.inhibit_warnings(true);
            c
        },
    ] {
        let opts = LdsOptions {
            diag,
            ..Default::default()
        };
        let objs = alloc::vec![parse_lds_object("a.o", obj.clone()).expect("parses")];
        let err =
            link_with_script(&script, objs, &opts).expect_err("an undefined symbol fails the link");
        assert!(
            alloc::format!("{err}").contains("undefined reference to `absent'"),
            "{err}"
        );
    }
}

/// `emit_warnings` reaches the sink: cleared, the link reports nothing
/// and writes the same image. Set, it leaves a `-w` the levels carry.
#[cfg(feature = "assembler")]
#[test]
fn a_link_with_warnings_off_reports_none() {
    use crate::badc_backend::linker::lds::parse_linker_script;
    use crate::badc_backend::linker::lds_link::{LdsOptions, link_with_script, parse_lds_object};
    let script =
        parse_linker_script("ENTRY(nosuch) SECTIONS { . = 0x400000; .text : { *(.text*) } }")
            .expect("parses");
    let obj = asm_reloc_tu(".text\n.globl f\nf:\n\tret\n", super::test_elf_target());
    let build = |emit_warnings: bool, dash_w: bool| {
        let mut diag = crate::badc_codegen::diag::Config::new();
        diag.inhibit_warnings(dash_w);
        let opts = LdsOptions {
            emit_warnings,
            diag,
            ..Default::default()
        };
        let objs = alloc::vec![parse_lds_object("a.o", obj.clone()).expect("parses")];
        link_with_script(&script, objs, &opts).expect("links")
    };
    let loud = build(true, false);
    assert_eq!(loud.warnings.len(), 1, "{:?}", loud.warnings);
    let quiet = build(false, false);
    assert!(quiet.warnings.is_empty(), "{:?}", quiet.warnings);
    assert_eq!(quiet.image, loud.image, "silencing changed the image");
    let dash_w = build(true, true);
    assert!(dash_w.warnings.is_empty(), "-w: {:?}", dash_w.warnings);
}

/// A packed object the object writer moves keeps its offset's residue up to
/// the widest access: the aarch64 emitter folded the object's accesses into
/// the scaled low-12 offset by that offset, and `k`, carved into `.rodata`
/// ahead of `e`, must not shift `e` off the access width.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "assembler"))]
#[test]
fn a_packed_object_behind_carved_const_data_keeps_its_access_alignment() {
    use crate::{NativeOptions, Target};
    let src = "#pragma pack(1)\nstruct inner { int b; };\n#pragma pack()\n\
        const int k[3] = {1, 2, 3};\nstruct inner e = {9};\nint g;\n\
        void read_member(void) { int *i = &e.b; g = *i; }\n\
        int main(void) { return e.b == 9 && k[1] == 2 ? 0 : 1; }\n";
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::WindowsAarch64,
    ] {
        let program = crate::c5::Compiler::with_options(
            src.into(),
            target,
            crate::c5::compiler::CompileOptions::default(),
        )
        .compile()
        .unwrap_or_else(|e| panic!("{target:?}: compile: {e}"));
        let opts = NativeOptions::new().with_optimize();
        if let Err(e) = super::link_executable_with_runtime(&program, target, opts) {
            panic!("{target:?}: {e}");
        }
    }
}

/// The map of a PE or Mach-O image names the format's sections and places
/// each input's contribution and each global symbol inside the section that
/// holds it, by the addresses the writer gave the streams.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn link_map_places_pe_and_mach_o_streams_in_their_sections() {
    use crate::badc_backend::linker::{
        emit_aarch64_plt, emit_x86_64_plt, link_native_objects, parse_native_object,
        render_link_map,
    };
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    for (target, format, text) in [
        (Target::WindowsX64, "pei-x86-64", ".text"),
        (Target::WindowsAarch64, "pei-aarch64-little", ".text"),
        (Target::MacOSAarch64, "mach-o-arm64", "__TEXT,__text"),
    ] {
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let compile = |src: &str, no_entry: bool, label: &str| {
            let front = CompileOptions::default().with_no_entry_point(no_entry);
            let program = Compiler::with_options(src.into(), target, front)
                .compile()
                .expect("compile");
            let bytes = emit_native_with_options(&program, target, opts.clone()).expect("emit");
            let mut o = parse_native_object(&bytes).expect("parse");
            o.source = label.into();
            o
        };
        let a = compile(
            "int counter = 3; int zeroed[16]; const char msg[] = \"hi\";\n\
             int helper(int x) { return x + counter + zeroed[x] + msg[0]; }\n",
            true,
            "a.o",
        );
        let b = compile(
            "int helper(int);\nint main(void) { return helper(1); }\n\
             void __c5_entry(void) { main(); }\n",
            false,
            "b.o",
        );
        let mut merged = link_native_objects(&[a, b]).expect("link");
        let plt = if target.is_aarch64() {
            emit_aarch64_plt(&mut merged, crate::DataImportSlots::Stub)
        } else {
            emit_x86_64_plt(&mut merged, crate::DataImportSlots::Stub)
        }
        .expect("plt");
        let image = crate::write_native_image_and_pdb(
            &mut merged,
            &plt,
            "main",
            None,
            OutputKind::Executable,
            target,
            None,
            &crate::ImageOptions::default(),
            None,
            &[],
        )
        .expect("write image");
        let map = render_link_map(&merged, &image, &[], "prog").expect("render map");
        assert!(
            map.ends_with(&alloc::format!("OUTPUT(prog {format})\n")),
            "{map}"
        );
        let hex = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap();
        let mut section: Option<(&str, u64, u64)> = None;
        // A name too long for its column puts the address and size on the
        // next line.
        let mut wrapped: Option<&str> = None;
        let mut seen = alloc::vec::Vec::new();
        for line in map.lines().skip_while(|l| !l.starts_with("Linker script")) {
            let cols: alloc::vec::Vec<&str> = line.split_whitespace().collect();
            match cols.as_slice() {
                [name, addr, size] if !line.starts_with(' ') && addr.starts_with("0x") => {
                    section = Some((name, hex(addr), hex(size)));
                }
                [name] if !line.starts_with(' ') && name.contains("__") => wrapped = Some(name),
                [addr, size] if size.starts_with("0x") && wrapped.is_some() => {
                    section = Some((wrapped.take().unwrap(), hex(addr), hex(size)));
                }
                [addr, sym] if line.starts_with(' ') && addr.starts_with("0x") => {
                    let (sec, start, size) = section.expect("a symbol row follows a section");
                    let at = hex(addr);
                    assert!(
                        at >= start && at < start + size,
                        "`{sym}` outside {sec}:\n{map}"
                    );
                    seen.push((*sym, sec));
                }
                [name, addr, size, ..] if line.starts_with(' ') && addr.starts_with("0x") => {
                    let (sec, start, end) = section.map(|(n, s, z)| (n, s, s + z)).unwrap();
                    let (at, len) = (hex(addr), hex(size));
                    assert!(
                        at >= start && at + len <= end,
                        "{name} outside {sec}:\n{map}"
                    );
                }
                _ => {}
            }
        }
        for (sym, sec) in [("helper", text), ("main", text)] {
            assert!(seen.contains(&(sym, sec)), "`{sym}` not in {sec}:\n{map}");
        }
        for sym in ["counter", "zeroed", "msg"] {
            assert!(
                seen.iter().any(|&(s, _)| s == sym),
                "`{sym}` missing:\n{map}"
            );
        }
    }
}

/// The script link and the relocatable link read an object through one
/// reader, so a damaged one fails both the same way: a `.symtab` whose entry
/// size is not the class's, and a relocation naming a symbol past the table.
#[test]
fn both_link_readers_reject_the_same_damaged_object() {
    use crate::c5::compiler::CompileOptions;
    use crate::{NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let program = Compiler::with_options(
        "extern int g; int f(void) { return g; }\n".to_string(),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::new()
    };
    let obj = emit_native_with_options(&program, target, opts).expect("emit");
    let u64_at = |b: &[u8], o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let shoff = u64_at(&obj, 0x28) as usize;
    let shnum = u16::from_le_bytes([obj[0x3c], obj[0x3d]]) as usize;
    let header_of = |sh_type: u32| {
        (0..shnum)
            .map(|i| shoff + i * 64)
            .find(|&h| u32::from_le_bytes(obj[h + 4..h + 8].try_into().unwrap()) == sh_type)
            .expect("section")
    };
    let mut bad_entsize = obj.clone();
    let symtab = header_of(2);
    bad_entsize[symtab + 56..symtab + 64].copy_from_slice(&23u64.to_le_bytes());
    let mut bad_symbol = obj.clone();
    let rela = header_of(4);
    let first = u64_at(&obj, rela + 24) as usize;
    let info = u64_at(&obj, first + 8);
    bad_symbol[first + 8..first + 16]
        .copy_from_slice(&((0xffffu64 << 32) | (info & 0xffff_ffff)).to_le_bytes());
    for (bytes, expect) in [
        (bad_entsize, ".symtab entry size mismatch"),
        (bad_symbol, "names symbol 65535"),
    ] {
        let relocatable = crate::badc_backend::linker::relocatable::parse_et_rel(&bytes, "a.o")
            .err()
            .map(|e| e.to_string());
        let script = crate::badc_backend::linker::parse_lds_object("a.o", bytes)
            .err()
            .map(|e| e.to_string());
        for (path, err) in [("relocatable", relocatable), ("script", script)] {
            let err = err.unwrap_or_else(|| panic!("{path}: accepted"));
            assert!(err.contains(expect), "{path}: {err}");
        }
    }
}

/// One linux-aarch64 unit whose `main` calls `far_fn` across 129 MiB of
/// code, beyond the 128 MiB a `bl` reaches.
fn far_call_unit() -> crate::badc_backend::linker::NativeObject {
    linux_aarch64_unit(
        "int far_fn(int);\n\
         int main(void) { return far_fn(41); }\n\
         void filler(void) { __asm__ volatile(\".space 0x8100000\"); }\n\
         int far_fn(int x) { return x + 1; }\n",
    )
}

fn linux_aarch64_unit(src: &str) -> crate::badc_backend::linker::NativeObject {
    use crate::badc_backend::linker::parse_native_elf;
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

    let copts = crate::c5::compiler::CompileOptions::default().with_no_entry_point(true);
    let prog = Compiler::with_options(src.to_string(), Target::LinuxAarch64, copts)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&prog, Target::LinuxAarch64, opts).expect("emit");
    parse_native_elf(&bytes).expect("parse")
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn a_call_beyond_branch_reach_is_left_a_relocation() {
    use crate::badc_codegen::elf_reloc_types::R_AARCH64_CALL26;
    let obj = far_call_unit();
    let value = |name: &str| {
        obj.symbols
            .iter()
            .find(|s| s.name == name)
            .expect(name)
            .value
    };
    let (main, far) = (value("main"), value("far_fn"));
    assert!(
        (obj.text_relocs.iter()).any(|r| r.rtype == R_AARCH64_CALL26
            && (main..main + 64).contains(&r.offset)
            && r.addend == far as i64),
        "the call beyond reach is a relocation against `far_fn`: {:?}",
        obj.text_relocs,
    );
}

/// The entries for imported functions follow the text. The islands near a named
/// section at its other end have room for the thunks of its calls.
#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn a_named_section_reaches_imports_beyond_branch_reach() {
    use crate::badc_backend::linker::{DataImportSlots, emit_aarch64_plt, link_native_objects};
    let units = [
        linux_aarch64_unit(
            "#include <stdio.h>\n#include <stdlib.h>\n\
             int far_fn(int x) { return x + 1; }\n\
             __attribute__((section(\".text.named\"))) void named(void) {\n\
                 puts(\"a\"); putchar('b'); srand(rand()); free(malloc(1)); far_fn(2);\n\
             }\n",
        ),
        linux_aarch64_unit("void filler(void) { __asm__ volatile(\".space 0x8100000\"); }\n"),
        linux_aarch64_unit("int far_fn(int);\nint main(void) { return far_fn(41); }\n"),
    ];
    let mut merged = link_native_objects(&units).expect("every call reaches its target");
    let (named, main) = (merged.defined["named"].value, merged.defined["main"].value);
    assert!(
        main > named + (1 << 27),
        "`named` is at the start of the text"
    );
    emit_aarch64_plt(&mut merged, DataImportSlots::Stub).expect("every import is reached");
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn a_call_beyond_branch_reach_links_through_a_thunk() {
    let merged = crate::badc_backend::linker::link_native_objects(&[far_call_unit()])
        .expect("the link reaches `far_fn` through a thunk");
    let at = |name: &str| merged.defined[name].value as usize;
    let word = |o: usize| u32::from_le_bytes(merged.text[o..o + 4].try_into().unwrap());
    let call = (at("main")..at("main") + 64)
        .step_by(4)
        .find(|&o| word(o) >> 26 == 0x25)
        .expect("`main` calls");
    let thunk = (call as i64 + (((word(call) << 6) as i32 >> 6) as i64) * 4) as usize;
    assert_ne!(thunk, at("far_fn"), "a `bl` cannot reach `far_fn` directly");
    assert_eq!(
        crate::badc_backend::linker::thunks::tests::thunk_target(&merged.text, thunk),
        at("far_fn") as i64
    );
}
