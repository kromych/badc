//! End-to-end tests for the assembler driver, exercised through the
//! actual badc binary.
//!
//! The driver surface: `.S` (and `.sx`) preprocess before
//! assembling and get `__ASSEMBLER__` predefined, `.s` is taken
//! verbatim, `-c -o` names the object, the `-M` family describes the
//! unit, and `-Wa,` / `-Xassembler` hand options to the assembler.

use std::path::{Path, PathBuf};
use std::process::Command;

mod common;
use common::TempDir;

fn badc() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_badc"))
}

/// The ELF target whose assembly syntax the host writes natively, so a
/// test source assembles without a cross-target dialect switch.
const TARGET: &str = if cfg!(target_arch = "aarch64") {
    "linux-aarch64"
} else {
    "linux-x64"
};

/// A trivial leaf function in the host ISA's assembler syntax.
const LEAF: &str = if cfg!(target_arch = "aarch64") {
    "\t.text\n\t.globl leaf\n\t.type leaf, @function\nleaf:\n\tmov x0, #7\n\tret\n"
} else {
    "\t.text\n\t.globl leaf\n\t.type leaf, @function\nleaf:\n\tmovl $7, %eax\n\tret\n"
};

fn dir(name: &str) -> TempDir {
    TempDir::new(&format!("badc-asm-test-{name}"))
}

/// The directory a test works in is removed when the test ends, on return
/// and on unwind alike, so a run leaves nothing under the system temp
/// directory.
#[test]
fn a_finished_test_leaves_no_temp_directory() {
    let returned = {
        let d = dir("guard-return");
        write(&d, "a.s", LEAF);
        d.to_path_buf()
    };
    assert!(!returned.exists(), "{}", returned.display());
    let mut unwound = PathBuf::new();
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let d = dir("guard-unwind");
        write(&d, "a.s", LEAF);
        unwound = d.to_path_buf();
        panic!("unwind through the guard");
    }));
    assert!(caught.is_err());
    assert!(!unwound.exists(), "{}", unwound.display());
}

fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, body).expect("write file");
    p
}

/// Run badc in `dir`, returning `(status ok, stdout + stderr)`.
fn run(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(badc())
        .args(args)
        .current_dir(dir)
        .output()
        .expect("spawn badc");
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}

fn run_ok(dir: &Path, args: &[&str]) -> String {
    let (ok, text) = run(dir, args);
    assert!(ok, "badc {args:?} failed: {text}");
    text
}

/// Section names of an ELF64 relocatable object, in header order.
fn section_names(bytes: &[u8]) -> Vec<String> {
    let u16at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
    let shoff = u64at(0x28);
    let shentsize = u16at(0x3a);
    let shnum = u16at(0x3c);
    let shstrndx = u16at(0x3e);
    let strtab_off = u64at(shoff + shstrndx * shentsize + 0x18);
    (0..shnum)
        .map(|i| {
            let name_off = strtab_off + u32at(shoff + i * shentsize);
            let end = bytes[name_off..].iter().position(|&b| b == 0).unwrap();
            String::from_utf8_lossy(&bytes[name_off..name_off + end]).into_owned()
        })
        .collect()
}

#[test]
fn dot_s_assembles_to_an_object() {
    let d = dir("dot-s");
    write(&d, "leaf.s", LEAF);
    run_ok(&d, &["-q", "-c", &format!("--target={TARGET}"), "leaf.s"]);
    let bytes = std::fs::read(d.join("leaf.o")).expect("object written next to the source");
    assert_eq!(&bytes[..4], b"\x7fELF");
    let names = section_names(&bytes);
    assert_eq!(
        names.iter().filter(|n| *n == ".text").count(),
        1,
        "assembled `.text` is not named exactly once: {names:?}"
    );
}

#[test]
fn dot_capital_s_preprocesses_and_predefines_assembler() {
    let d = dir("dot-cap-s");
    write(&d, "bump.h", "#define SEVEN 7\n");
    // `__ASSEMBLER__` gates the C-only half of a shared header; only the
    // assembly half may reach the assembler.
    write(
        &d,
        "leaf.S",
        &format!(
            "#include \"bump.h\"\n#ifndef __ASSEMBLER__\nthis is not assembly\n#endif\n{}",
            LEAF.replace("7", "SEVEN")
        ),
    );
    run_ok(
        &d,
        &[
            "-q",
            "-c",
            &format!("--target={TARGET}"),
            "-I",
            ".",
            "leaf.S",
            "-o",
            "leaf.o",
        ],
    );
    assert_eq!(&std::fs::read(d.join("leaf.o")).unwrap()[..4], b"\x7fELF");
}

/// `-x assembler` assembles an input whatever its name, the form
/// configure-time probes use on `/dev/null`; `-x assembler-with-cpp`
/// preprocesses it first, as a `.S` is.
#[test]
fn x_assembler_takes_an_input_of_any_name() {
    let d = dir("x-assembler");
    write(&d, "leaf.txt", LEAF);
    write(&d, "macro.txt", &LEAF.replace("7", "SEVEN"));
    let target = format!("--target={TARGET}");
    let target = target.as_str();
    run_ok(
        &d,
        &[
            "-q",
            "-c",
            target,
            "-x",
            "assembler",
            "leaf.txt",
            "-o",
            "a.o",
        ],
    );
    let cpp = [
        "-x",
        "assembler-with-cpp",
        "macro.txt",
        "-DSEVEN=7",
        "-o",
        "b.o",
    ];
    run_ok(&d, &[&["-q", "-c", target][..], &cpp].concat());
    for obj in ["a.o", "b.o"] {
        assert_eq!(
            &std::fs::read(d.join(obj)).unwrap()[..4],
            b"\x7fELF",
            "{obj}"
        );
    }
    if cfg!(unix) {
        run_ok(
            &d,
            &[
                "-q",
                "-c",
                "-o",
                "/dev/null",
                "-x",
                "assembler",
                "/dev/null",
            ],
        );
    }
}

#[test]
fn dot_s_is_not_preprocessed() {
    let d = dir("dot-s-verbatim");
    // A `.s` unit is assembled verbatim, so a `#` line is the x86
    // comment / AArch64 line marker it looks like, never a directive.
    write(&d, "leaf.s", &format!("#include \"nonexistent.h\"\n{LEAF}"));
    run_ok(
        &d,
        &[
            "-q",
            "-c",
            &format!("--target={TARGET}"),
            "leaf.s",
            "-o",
            "leaf.o",
        ],
    );
    assert_eq!(&std::fs::read(d.join("leaf.o")).unwrap()[..4], b"\x7fELF");
}

#[test]
fn assembly_units_write_dependency_rules() {
    let d = dir("deps");
    write(&d, "bump.h", "#define SEVEN 7\n");
    write(
        &d,
        "leaf.S",
        &format!("#include \"bump.h\"\n{}", LEAF.replace("7", "SEVEN")),
    );
    // The `-Wp,-MMD,file` spelling: the rule keeps the source-derived name.
    run_ok(
        &d,
        &[
            "-q",
            "-c",
            &format!("--target={TARGET}"),
            "-I",
            ".",
            "-Wp,-MMD,leaf.d",
            "leaf.S",
            "-o",
            "leaf.o",
        ],
    );
    let dep = std::fs::read_to_string(d.join("leaf.d")).expect("depfile written");
    let (target, prereqs) = dep.split_once(':').expect("rule has a colon");
    assert_eq!(target.trim(), "leaf.o");
    let prereqs: Vec<&str> = prereqs.split_whitespace().filter(|t| *t != "\\").collect();
    assert_eq!(prereqs, ["leaf.S", "bump.h"]);
}

#[test]
fn a_dot_s_unit_answers_dash_mm_without_assembling() {
    let d = dir("dash-mm");
    write(&d, "bump.h", "#define SEVEN 7\n");
    write(
        &d,
        "leaf.S",
        &format!("#include \"bump.h\"\n{}", LEAF.replace("7", "SEVEN")),
    );
    let out = run_ok(
        &d,
        &["-MM", "-I", ".", &format!("--target={TARGET}"), "leaf.S"],
    );
    assert_eq!(out, "leaf.o: leaf.S bump.h\n");
    assert!(!d.join("leaf.o").exists(), "-MM must assemble nothing");
}

#[test]
fn an_unimplemented_construct_is_named_and_no_object_is_written() {
    let d = dir("diagnosed");
    write(&d, "bad.s", "\t.text\n\t.symver foo, foo@VERS_1\n\tnop\n");
    let (ok, text) = run(
        &d,
        &[
            "-q",
            "-c",
            &format!("--target={TARGET}"),
            "bad.s",
            "-o",
            "bad.o",
        ],
    );
    assert!(!ok, "an unimplemented directive must fail the unit: {text}");
    assert!(
        text.contains(".symver"),
        "the diagnostic must name the construct: {text}"
    );
    assert!(!d.join("bad.o").exists(), "no object on a failed unit");
}

/// `st_other` visibility of a symbol, or `None` when it is absent.
fn visibility(bytes: &[u8], want: &str) -> Option<u8> {
    let u16at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let shoff = u64at(0x28) as usize;
    let (shentsize, shnum) = (u16at(0x3a), u16at(0x3c));
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        if u32at(sh + 4) != 2 {
            continue;
        }
        let off = u64at(sh + 0x18) as usize;
        let size = u64at(sh + 0x20) as usize;
        let stroff = u64at(shoff + u32at(sh + 0x28) * shentsize + 0x18) as usize;
        for e in (0..size).step_by(24) {
            let sym = off + e;
            let n = stroff + u32at(sym);
            let end = bytes[n..].iter().position(|&b| b == 0).unwrap();
            if &bytes[n..n + end] == want.as_bytes() {
                return Some(bytes[sym + 5] & 3);
            }
        }
    }
    None
}

/// `(name, binding, section index)` of every named symbol table entry.
fn sym_bindings(bytes: &[u8]) -> Vec<(String, u8, u16)> {
    sym_table(bytes)
        .into_iter()
        .filter(|s| !s.0.is_empty())
        .map(|(n, info, shndx, _, _)| (n, info >> 4, shndx))
        .collect()
}

/// `(name, st_info, st_shndx, st_value, st_size)` of every `.symtab` entry,
/// in table order.
fn sym_table(bytes: &[u8]) -> Vec<(String, u8, u16, u64, u64)> {
    let u16at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let shoff = u64at(0x28) as usize;
    let (shentsize, shnum) = (u16at(0x3a), u16at(0x3c));
    let mut out = Vec::new();
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        if u32at(sh + 4) != 2 {
            continue;
        }
        let off = u64at(sh + 0x18) as usize;
        let size = u64at(sh + 0x20) as usize;
        let stroff = u64at(shoff + u32at(sh + 0x28) * shentsize + 0x18) as usize;
        for e in (0..size).step_by(24) {
            let sym = off + e;
            let n = stroff + u32at(sym);
            let end = bytes[n..].iter().position(|&b| b == 0).unwrap();
            let name = String::from_utf8(bytes[n..n + end].to_vec()).unwrap();
            out.push((
                name,
                bytes[sym + 4],
                u16at(sym + 6) as u16,
                u64at(sym + 8),
                u64at(sym + 16),
            ));
        }
    }
    out
}

/// Apple's assembler syntax: `.section SEGMENT,SECTION` names the section
/// badc's Mach-O writer places there, `.private_extern` is a hidden global,
/// and `sym@PAGE` / `sym@PAGEOFF` are the page and in-page relocations of
/// `adrp` and of an `add` or load offset, the addend on either side.
#[test]
fn apple_section_visibility_and_page_operands_assemble() {
    const ADR_PREL_PG_HI21: u32 = 275;
    const ADD_ABS_LO12_NC: u32 = 277;
    const LDST32_ABS_LO12_NC: u32 = 285;
    let d = dir("apple-syntax");
    write(
        &d,
        "m.s",
        ".section __TEXT,__const\nLrcon: .long 1,2,3,4\n.globl _tab\n_tab: .long 5\n\
         .section __DATA,__data\n_d: .long 1\n.section __DATA,__bss\n_z: .space 8\n\
         .text\n.private_extern _f\n.globl _f\n_f:\n\
         adrp x8, Lrcon@PAGE\nadd x8, x8, Lrcon@PAGEOFF\n\
         adrp x9, _tab@PAGE\nldr w1, [x9, _tab@PAGEOFF]\n\
         adrp x10, Lrcon+16@PAGE\nadd x10, x10, Lrcon@PAGEOFF+16\nret\n",
    );
    run_ok(
        &d,
        &["-q", "-c", "--target=macos-aarch64", "m.s", "-o", "m.o"],
    );
    let bytes = std::fs::read(d.join("m.o")).unwrap();
    let headers = section_headers(&bytes);
    for (name, sh_type) in [(".rodata", 1), (".data", 1), (".bss", 8)] {
        assert!(
            headers.iter().any(|h| h.0 == name && h.1 == sh_type),
            "{name}"
        );
    }
    // Apple's `_f` is the C name `f`.
    let f = sym_table(&bytes)
        .into_iter()
        .find(|s| s.0 == "f")
        .expect("f");
    assert_eq!(f.1 >> 4, 1, "`.private_extern` is global");
    assert_eq!(visibility(&bytes, "f"), Some(2), "and hidden");
    let got: Vec<(u32, i64)> = relocs(&bytes, ".rela.text")
        .into_iter()
        .map(|(_, rtype, addend)| (rtype, addend))
        .collect();
    let want = [
        (ADR_PREL_PG_HI21, 0),
        (ADD_ABS_LO12_NC, 0),
        (ADR_PREL_PG_HI21, 0),
        (LDST32_ABS_LO12_NC, 0),
        (ADR_PREL_PG_HI21, 16),
        (ADD_ABS_LO12_NC, 16),
    ];
    assert_eq!(got, want);
}

/// Apple's assembler reads a quoted `.section` operand as text the operands
/// after it continue, and requires one: a quoted `segment,section` alone is
/// an error, in a `.s` unit and in a function's asm, and with a type after
/// it is the unquoted form. An ELF target keeps the quoted name, comma
/// included, as a section with no attributes.
#[test]
fn a_quoted_mach_o_section_operand_needs_an_operand_after_it() {
    const PROGBITS: u32 = 1;
    const WA: u64 = 0x3;
    let d = dir("apple-quoted-section");
    let body = |section: &str| format!("{section}\n.globl _v\n_v: .quad 7\n");
    write(&d, "alone.s", &body(".section \"__DATA,__x\""));
    write(&d, "typed.s", &body(".section \"__DATA,__x\",regular"));
    write(
        &d,
        "f.c",
        "void f(void) { __asm__(\".pushsection \\\"__DATA,__x\\\"\\n.quad 1\\n.popsection\"); }\n",
    );
    for unit in ["alone.s", "f.c"] {
        let args = ["-q", "-c", "--target=macos-aarch64", unit, "-o", "bad.o"];
        let (ok, text) = run(&d, &args);
        assert!(
            !ok && text.contains("a comma must follow"),
            "{unit}: {text}"
        );
        assert!(!d.join("bad.o").exists(), "{unit}");
    }
    let args = [
        "-q",
        "-c",
        "--target=macos-aarch64",
        "typed.s",
        "-o",
        "typed.o",
    ];
    run_ok(&d, &args);
    let headers = section_headers(&std::fs::read(d.join("typed.o")).unwrap());
    assert!(
        headers
            .iter()
            .any(|h| h.0 == "__DATA,__x" && h.1 == PROGBITS && h.2 == WA),
        "{headers:?}"
    );
    for target in ["--target=linux-x64", "--target=linux-aarch64"] {
        run_ok(&d, &["-q", "-c", target, "alone.s", "-o", "elf.o"]);
        let headers = section_headers(&std::fs::read(d.join("elf.o")).unwrap());
        assert!(
            headers.iter().any(|h| h.0 == "__DATA,__x" && h.2 == 0),
            "{target}: {headers:?}"
        );
    }
}

/// An ELF section with a special name takes its type from the name and adds
/// the name's attributes to the written ones unless the written ones name
/// another attribute. A symbol in a thread-local section is `STT_TLS`.
#[test]
fn special_section_names_take_their_type_and_attributes() {
    const PROGBITS: u32 = 1;
    const NOTE: u32 = 7;
    const NOBITS: u32 = 8;
    const INIT_ARRAY: u32 = 14;
    const FINI_ARRAY: u32 = 15;
    const PREINIT_ARRAY: u32 = 16;
    const W: u64 = 0x1;
    const A: u64 = 0x2;
    const X: u64 = 0x4;
    const T: u64 = 0x400;
    let cases: &[(&str, &str, u32, u64)] = &[
        (".init", ".init", PROGBITS, A | X),
        (".fini", ".fini", PROGBITS, A | X),
        (".init_array", ".init_array", INIT_ARRAY, W | A),
        (".fini_array", ".fini_array", FINI_ARRAY, W | A),
        (".preinit_array", ".preinit_array", PREINIT_ARRAY, W | A),
        (".note.x", ".note.x", NOTE, 0),
        (".note.gnu.property, \"a\"", ".note.gnu.property", NOTE, A),
        (".tdata.x", ".tdata.x", PROGBITS, W | A | T),
        (".tbss.x", ".tbss.x", NOBITS, W | A | T),
        (".tdata.y, \"aw\"", ".tdata.y", PROGBITS, W | A | T),
        (".text.x", ".text.x", PROGBITS, A | X),
        (".rodata.x", ".rodata.x", PROGBITS, A),
        (".bss.x", ".bss.x", NOBITS, W | A),
        (".note.GNU-stack", ".note.GNU-stack", PROGBITS, 0),
        (".textx", ".textx", PROGBITS, 0),
    ];
    let d = dir("special-sections");
    let mut src = String::new();
    for (i, (directive, _, _, _)) in cases.iter().enumerate() {
        src.push_str(&format!(".section {directive}\nsym{i}: .byte 0\n"));
    }
    write(&d, "s.s", &src);
    run_ok(&d, &["-q", "-c", "--target=linux-x64", "s.s"]);
    let bytes = std::fs::read(d.join("s.o")).expect("object");
    let headers = section_headers(&bytes);
    let symbols = sym_table(&bytes);
    for (i, (directive, name, sh_type, flags)) in cases.iter().enumerate() {
        let got = headers.iter().find(|h| h.0 == *name);
        assert_eq!(
            got.map(|h| (h.1, h.2)),
            Some((*sh_type, *flags)),
            "`.section {directive}`"
        );
        let sym = symbols.iter().find(|s| s.0 == format!("sym{i}"));
        let tls = sym.map(|s| s.1 & 0xf == 6);
        assert_eq!(tls, Some(flags & T != 0), "`sym{i}` in `{name}`");
    }
}

/// A `.globl` naming a symbol the unit neither defines nor references still
/// gets an undefined global entry; a `.weak` in the same position gets no
/// entry at all, and `ld -r` carries the undefined global into the next link
/// stage.
#[test]
fn an_unreferenced_globl_declaration_reaches_the_symbol_table() {
    const STB_GLOBAL: u8 = 1;
    let bytes = object_of(
        "globl-undef",
        "\t.globl before_section\n\t.weak weak_before\n\t.text\n\t.globl after_section\n\
         \t.weak weak_after\n\t.globl defined_sym\ndefined_sym:\n\tret\n",
    );
    let syms = sym_bindings(&bytes);
    let find = |n: &str| syms.iter().find(|s| s.0 == n).cloned();
    const SHN_UNDEF: u16 = 0;
    assert_eq!(
        find("before_section"),
        Some((String::from("before_section"), STB_GLOBAL, SHN_UNDEF)),
        "a `.globl` before any section directive",
    );
    assert_eq!(
        find("after_section"),
        Some((String::from("after_section"), STB_GLOBAL, SHN_UNDEF)),
        "a `.globl` inside a section",
    );
    assert!(find("defined_sym").is_some_and(|s| s.2 != SHN_UNDEF));
    assert_eq!(find("weak_before"), None, "an unreferenced `.weak`");
    assert_eq!(find("weak_after"), None, "an unreferenced `.weak`");
}

/// An immediate whose expression folds to a value already fixed where the
/// instruction sits takes the operand's `imm8` form
/// (`subl $(1b - start), %ebp`). A form with no `imm8` keeps the wide
/// field, and so does a reference to a label the instruction's own width
/// would move -- there the field is settled before the layout, and the
/// two widths give different values.
#[test]
fn a_folded_expression_immediate_takes_the_narrow_form() {
    let back = "\t.text\nstart:\n\tcall 1f\n1:\tpopq %rbp\n";
    let t = text_of(
        "imm-narrow",
        &format!(
            "{back}\tsubl $(1b - start), %ebp\n\tsubq $(1b - start), %rbp\n\
             \tsubw $(1b - start), %bp\n\timull $(1b - start), %ebp, %ebp\n\
             \tpushq $(1b - start)\n\taddl $(1b - start), (%rsp)\n"
        ),
    );
    assert_eq!(
        &t[6..],
        [
            0x83, 0xed, 0x05, // subl
            0x48, 0x83, 0xed, 0x05, // subq
            0x66, 0x83, 0xed, 0x05, // subw
            0x6b, 0xed, 0x05, // imull
            0x6a, 0x05, // pushq
            0x83, 0x04, 0x24, 0x05, // addl to memory
        ],
    );
    // `test` and `mov` have no imm8 form, so the wide field stands.
    let t = text_of(
        "imm-wide-form",
        &format!("{back}\ttestl $(1b - start), %ebp\n\tmovl $(1b - start), %ebp\n"),
    );
    assert_eq!(&t[6..], [0xf7, 0xc5, 0x05, 0, 0, 0, 0xbd, 0x05, 0, 0, 0]);
    // A forward reference keeps the wide field and its value.
    let t = text_of(
        "imm-forward",
        "\t.text\nlo:\n\tsubl $(hi - lo), %ebp\n\tnop\n\tnop\nhi:\n\tnop\n",
    );
    assert_eq!(&t[..6], [0x81, 0xed, 0x08, 0, 0, 0]);
}

/// The `{disp32}` pseudo-prefix keeps a branch to a near label in its rel32
/// form and gives a memory operand a 32-bit displacement field; on an
/// instruction with neither it changes nothing (GNU as).
#[test]
fn the_disp32_pseudo_prefix_takes_the_32_bit_field() {
    let t = text_of(
        "disp32",
        "\t.text\nf:\t{disp32} jae 1f\n\t{disp32} jmp 1f\n\tjmp 1f\n\
         \t{disp32} movl 8(%rax), %ecx\n\t{disp32} movl (%rax), %ecx\n\
         \t{disp32} nop\n1:\tret\n",
    );
    assert_eq!(
        t,
        [
            0x0f, 0x83, 0x14, 0, 0, 0, // jae
            0xe9, 0x0f, 0, 0, 0, // jmp
            0xeb, 0x0d, // jmp
            0x8b, 0x88, 0x08, 0, 0, 0, // movl 8(%rax)
            0x8b, 0x88, 0, 0, 0, 0, // movl (%rax)
            0x90, 0xc3,
        ],
    );
}

/// A symbol name may hold bytes above 0x7f, as a C17 extended identifier
/// spelled in UTF-8 does; GNU as reads them as symbol characters in a label,
/// a directive, a branch target, a memory operand and an expression.
#[test]
fn a_symbol_name_may_hold_bytes_above_0x7f() {
    let x64 = "\t.text\n\t.globl caf\u{e9}\ncaf\u{e9}: ret\nf:\tcall caf\u{e9}\n\tjmp ma\u{f1}ana\n\
        \tmovl \u{e9}t\u{e9}(%rip), %eax\nma\u{f1}ana: ret\n\t.data\n\u{e9}t\u{e9}: .long ma\u{f1}ana - f\n";
    let a64 = "\t.text\n\t.globl caf\u{e9}\ncaf\u{e9}: ret\nf:\tbl caf\u{e9}\n\tadrp x0, \u{e9}t\u{e9}\n\
        \tadd x0, x0, :lo12:\u{e9}t\u{e9}\n\tb ma\u{f1}ana\nma\u{f1}ana: ret\n\t.data\n\u{e9}t\u{e9}: .long 1\n";
    for (target, src) in [("linux-x64", x64), ("linux-aarch64", a64)] {
        let o = object_for(&format!("utf8-{target}"), src, target);
        let syms = sym_bindings(&o);
        for name in ["caf\u{e9}", "ma\u{f1}ana", "\u{e9}t\u{e9}"] {
            assert!(
                syms.iter().any(|s| s.0 == name),
                "{target}: no `{name}` in {syms:?}"
            );
        }
        assert!(
            syms.iter().any(|s| s.0 == "caf\u{e9}" && s.1 == 1),
            "{target}: {syms:?}"
        );
        let call = relocs_by_symbol(&o, ".rela.text");
        assert!(
            call.iter().any(|r| r.1 == "caf\u{e9}"),
            "{target}: {call:?}"
        );
    }
    let data = section64(&object_for("utf8-data", x64, "linux-x64"), ".data");
    assert_eq!(data, [0x0d, 0, 0, 0]);
}

/// `inc` / `dec` on a 16- or 32-bit register take the one-byte `0x40+rd` /
/// `0x48+rd` form outside 64-bit mode, where those opcodes are the REX
/// prefix instead.
#[test]
fn one_byte_inc_and_dec_encode_outside_long_mode() {
    let t = text_of(
        "inc32",
        "\t.code32\n\tinc %ecx\n\tdec %ecx\n\tinc %cx\n\tinc %cl\n\tincl (%ecx)\n",
    );
    assert_eq!(t, [0x41, 0x49, 0x66, 0x41, 0xfe, 0xc1, 0xff, 0x01]);
    let t = text_of("inc16", "\t.code16\n\tinc %cx\n\tdec %cx\n\tinc %ecx\n");
    assert_eq!(t, [0x41, 0x49, 0x66, 0x41]);
    // In 64-bit mode the short form is a REX prefix, so the ModRM one stands.
    let t = text_of("inc64", "\t.code64\n\tinc %ecx\n\tdec %ecx\n\tinc %rcx\n");
    assert_eq!(t, [0xff, 0xc1, 0xff, 0xc9, 0x48, 0xff, 0xc1]);
}

#[test]
fn hidden_visibility_reaches_the_symbol_table() {
    // `_bss` and `_ebss` are `GLOBAL HIDDEN UND`, and a defined `.hidden`
    // symbol keeps its definition with STV_HIDDEN, as a unit marks the
    // symbols a linker script defines for it.
    let d = dir("hidden");
    write(
        &d,
        "vis.s",
        "\t.text\n\t.hidden _bss\n\t.hidden _ebss\n\t.globl vis\n\t.hidden vis\nvis:\n\
         \t.long _bss - .\n",
    );
    run_ok(
        &d,
        &[
            "-q",
            "-c",
            &format!("--target={TARGET}"),
            "vis.s",
            "-o",
            "vis.o",
        ],
    );
    let bytes = std::fs::read(d.join("vis.o")).unwrap();
    const STV_HIDDEN: u8 = 2;
    assert_eq!(visibility(&bytes, "vis"), Some(STV_HIDDEN));
    assert_eq!(visibility(&bytes, "_bss"), Some(STV_HIDDEN));
    // A `.hidden` name that surfaces nowhere else still gets an undefined
    // entry carrying the visibility.
    assert_eq!(visibility(&bytes, "_ebss"), Some(STV_HIDDEN));
}

#[test]
fn reloc_directive_places_a_relocation_of_the_named_type() {
    // `.reloc offset, TYPE, expr` measures the offset from the section
    // start, not the location counter, and takes the addend literally.
    // The source gives, in `.rela.myrel`, PC32 at 0 with addend 0x10, PC32 at
    // 4 with 0x20, 32 at 8, and 64 at 12 with 1. The arm64 hypervisor
    // relocation table is built entirely out of this.
    let d = dir("reloc");
    let (kind32, kind64) = if cfg!(target_arch = "aarch64") {
        ("R_AARCH64_PREL32", "R_AARCH64_ABS64")
    } else {
        ("R_X86_64_PC32", "R_X86_64_64")
    };
    write(
        &d,
        "rel.s",
        &format!(
            "\t.section .myrel, \"a\"\n\t.globl tgt\n\t.word 0\n\
             \t.reloc 0, {kind32}, tgt + 0x10\n\t.word 0\n\
             \t.reloc 4, {kind32}, tgt + 0x20\n\t.quad 0\n\
             \t.reloc 8, {kind64}, tgt + 1\n"
        ),
    );
    run_ok(
        &d,
        &[
            "-q",
            "-c",
            &format!("--target={TARGET}"),
            "rel.s",
            "-o",
            "rel.o",
        ],
    );
    let bytes = std::fs::read(d.join("rel.o")).unwrap();
    let want32 = if cfg!(target_arch = "aarch64") {
        261
    } else {
        2
    };
    let want64 = if cfg!(target_arch = "aarch64") {
        257
    } else {
        1
    };
    assert_eq!(
        relocs(&bytes, ".rela.myrel"),
        [(0, want32, 0x10), (4, want32, 0x20), (8, want64, 1)]
    );
}

#[test]
fn reloc_directive_offset_may_be_the_location_counter() {
    // `.reloc .`, `. - 4` and `. + 4` measure from the location counter.
    // The source gives, in `.rela.myrel`, the 32-bit pc-relative type at 8
    // with addend 0 and at 12 with 8, and the 64-bit absolute type at 20 with
    // 1, on x86-64 and aarch64 alike.
    let d = dir("reloc-here");
    let (kind32, kind64, want32, want64) = if cfg!(target_arch = "aarch64") {
        ("R_AARCH64_PREL32", "R_AARCH64_ABS64", 261, 257)
    } else {
        ("R_X86_64_PC32", "R_X86_64_64", 2, 1)
    };
    write(
        &d,
        "rel.s",
        &format!(
            "\t.section .myrel, \"a\"\n\t.globl tgt\n\t.quad 0\n\
             \t.reloc ., {kind32}, tgt\n\t.quad 0\n\
             \t.reloc . - 4, {kind32}, tgt + 8\n\
             \t.reloc .+4, {kind64}, tgt + 1\n\t.quad 0\n"
        ),
    );
    let target = format!("--target={TARGET}");
    run_ok(&d, &["-q", "-c", &target, "rel.s", "-o", "rel.o"]);
    let bytes = std::fs::read(d.join("rel.o")).unwrap();
    assert_eq!(
        relocs(&bytes, ".rela.myrel"),
        [(8, want32, 0), (12, want32, 8), (20, want64, 1)]
    );
}

#[test]
fn an_indirect_branch_through_a_segment_takes_its_override() {
    // `*` marks the operand of an indirect branch and the segment override
    // follows it: `call *%fs:sym@TPOFF` loads the target from the thread
    // block, `64 ff 14 25` and R_X86_64_TPOFF32 on the disp32, and
    // `jmp *%gs:0x10` from a literal offset, as GNU as and clang assemble.
    let d = dir("seg-indirect");
    write(
        &d,
        "ind.s",
        "\t.text\n\tcallq *%fs:fp@TPOFF\n\tjmpq *%gs:0x10\n\
         \t.section .tbss,\"awT\",@nobits\nfp:\t.zero 8\n",
    );
    run_ok(
        &d,
        &["-q", "-c", "--target=linux-x64", "ind.s", "-o", "ind.o"],
    );
    let bytes = std::fs::read(d.join("ind.o")).unwrap();
    assert_eq!(
        section_data(&bytes, ".text"),
        [
            0x64, 0xff, 0x14, 0x25, 0, 0, 0, 0, 0x65, 0xff, 0x24, 0x25, 0x10, 0, 0, 0
        ]
    );
    assert_eq!(relocs(&bytes, ".rela.text"), [(4, 23, 0)]);
}

/// `(offset, type, addend)` of every entry of a named RELA section.
fn relocs(bytes: &[u8], want: &str) -> Vec<(u64, u32, i64)> {
    let u16at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let shoff = u64at(0x28) as usize;
    let (shentsize, shnum, shstrndx) = (u16at(0x3a), u16at(0x3c), u16at(0x3e));
    let names = u64at(shoff + shstrndx * shentsize + 0x18) as usize;
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        let n = names + u32at(sh);
        let end = bytes[n..].iter().position(|&b| b == 0).unwrap();
        if &bytes[n..n + end] != want.as_bytes() {
            continue;
        }
        let off = u64at(sh + 0x18) as usize;
        let size = u64at(sh + 0x20) as usize;
        return (0..size)
            .step_by(24)
            .map(|e| {
                let r = off + e;
                (
                    u64at(r),
                    (u64at(r + 8) & 0xffff_ffff) as u32,
                    u64at(r + 16) as i64,
                )
            })
            .collect();
    }
    Vec::new()
}

#[test]
fn a_constant_assignment_with_external_linkage_becomes_an_absolute_symbol() {
    // `sym = <constant>` enters the symbol table as SHN_ABS. A
    // generated unit may define a payload's length that way for C code to
    // read, so the symbol has to survive the fold.
    let d = dir("abs-sym");
    write(
        &d,
        "lens.s",
        "\t.section .rodata\n\t.globl z_len\nz_len = 12345\n\t.globl blob\nblob:\n\t.long 1\n",
    );
    run_ok(
        &d,
        &[
            "-q",
            "-c",
            &format!("--target={TARGET}"),
            "lens.s",
            "-o",
            "lens.o",
        ],
    );
    let bytes = std::fs::read(d.join("lens.o")).unwrap();
    // SHN_ABS (0xfff1) with the assigned value, GLOBAL-bound.
    assert!(
        symbol(&bytes, "z_len") == Some((0xfff1, 12345)),
        "z_len must be an absolute symbol: {:?}",
        symbol(&bytes, "z_len")
    );
}

/// Contents of a named section, empty when the object has none.
fn section_data(bytes: &[u8], want: &str) -> Vec<u8> {
    let u16at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
    let shoff = u64at(0x28);
    let (shentsize, shnum, shstrndx) = (u16at(0x3a), u16at(0x3c), u16at(0x3e));
    let names = u64at(shoff + shstrndx * shentsize + 0x18);
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        let n = names + u32at(sh);
        let end = bytes[n..].iter().position(|&b| b == 0).unwrap();
        if &bytes[n..n + end] == want.as_bytes() {
            let off = u64at(sh + 0x18);
            return bytes[off..off + u64at(sh + 0x20)].to_vec();
        }
    }
    Vec::new()
}

/// Exception-table macros that each paste their own copy of a
/// `.L__gpr_num_*` register-number table make a template with two entries
/// assign every name twice with a read in between. Both
/// reads fold against the assignment in effect, so neither assignment may
/// reach the code stream: what is left of a function-body template is an
/// instruction stream, and no backend encodes `.set` as an instruction.
/// Each named it in its own words before -- aarch64 as a symbol operand
/// needing a relocation, x86_64 as an unsupported instruction -- so both
/// targets are checked here.
///
/// The section holds two PC-relative `.long`s per entry, then the type and
/// data shorts as `02 00 ff 03` (type 2, and 31 in both 5-bit register
/// fields).
#[test]
fn a_reassigned_gpr_number_table_leaves_the_exception_table_encodable() {
    const HEAD: &str = r#"
#define GPRNUMS \
"	.irp	num,0,1,2,3\n" \
"	.equ	.L__gpr_num_w\\num, \\num\n" \
"	.endr\n" \
"	.equ	.L__gpr_num_wzr, 31\n"

#define EXTAB(insn, fixup) \
	GPRNUMS \
	".pushsection	__ex_table, \"a\"\n" \
	".align		2\n" \
	".long		((" insn ") - .)\n" \
	".long		((" fixup ") - .)\n" \
	".short		(2)\n" \
	".short		(((.L__gpr_num_wzr) << 0) | ((.L__gpr_num_wzr) << 5))\n" \
	".popsection\n"

int f(unsigned *p)
{
	int ret = 0;
	asm volatile(
"#;
    // `1b` faults, `2b` faults, both are fixed up at `3f`.
    const A64_BODY: &str = r#""1:	ldxr	w0, [%[p]]\n"
"	cbz	w0, 3f\n"
"2:	stlxr	w1, w0, [%[p]]\n"
"3:\n"
	EXTAB("1b", "3b")
	EXTAB("2b", "3b")
	: "+r" (ret) : [p] "r" (p) : "memory", "w0", "w1");
	return ret;
}
"#;
    const X64_BODY: &str = r#""1:	movl	(%[p]), %%eax\n"
"	testl	%%eax, %%eax\n"
"	jz	3f\n"
"2:	movl	%%eax, (%[p])\n"
"3:\n"
	EXTAB("1b", "3b")
	EXTAB("2b", "3b")
	: "+r" (ret) : [p] "r" (p) : "memory", "eax");
	return ret;
}
"#;
    // R_AARCH64_PREL32 / R_X86_64_PC32: the entry addresses the faulting
    // instruction and its fixup relative to its own slot.
    for (target, body, pcrel) in [
        ("linux-aarch64", A64_BODY, 261u32),
        ("linux-x64", X64_BODY, 2u32),
    ] {
        let d = dir(&format!("extable-{target}"));
        write(&d, "ex.c", &format!("{HEAD}{body}"));
        run_ok(
            &d,
            &[
                "-q",
                "-c",
                &format!("--target={target}"),
                "ex.c",
                "-o",
                "ex.o",
            ],
        );
        let bytes = std::fs::read(d.join("ex.o")).unwrap();
        assert_eq!(
            section_data(&bytes, "__ex_table"),
            [
                0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0xff, 3, //
                0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0xff, 3,
            ],
            "{target}"
        );
        let r = relocs(&bytes, ".rela__ex_table");
        assert_eq!(
            r.iter().map(|e| (e.0, e.1)).collect::<Vec<_>>(),
            [(0, pcrel), (4, pcrel), (12, pcrel), (16, pcrel)],
            "{target}"
        );
        // Both entries are fixed up at the same label, and each faulting
        // instruction precedes it.
        assert_eq!(r[1].2, r[3].2, "{target}");
        assert!(r[0].2 < r[2].2 && r[2].2 < r[1].2, "{target}: {r:?}");
    }
}

/// `.set name, .` assigns the location counter's value, not an alias to a
/// symbol spelled `.`: the name reads back as a label at that spot.
#[test]
fn a_set_to_the_location_counter_defines_a_label() {
    let b = object_of(
        "set-dot-label",
        "\t.text\na:\n\tnop\n\t.set here, .\n\tnop\nb:\n\tnop\n\
         \t.data\n\t.byte here - a\n\t.byte b - here\n\t.long here - a\n",
    );
    assert_eq!(section64(&b, ".data"), [1, 1, 1, 0, 0, 0]);
}

#[test]
fn assembler_options_are_checked_rather_than_passed_on() {
    let d = dir("wa");
    write(&d, "leaf.s", LEAF);
    // Assembler options a build passes through `-Wa,`. `-march=` is an
    // instruction-set ceiling, which selects nothing badc varies.
    run_ok(
        &d,
        &[
            "-q",
            "-c",
            &format!("--target={TARGET}"),
            "-Wa,--fatal-warnings",
            "-Wa,-mrelax-relocations=no",
            "-Wa,-march=armv8.5-a",
            "leaf.s",
            "-o",
            "leaf.o",
        ],
    );
    let (ok, text) = run(
        &d,
        &[
            "-q",
            "-c",
            &format!("--target={TARGET}"),
            "-Wa,--nonesuch",
            "leaf.s",
            "-o",
            "x.o",
        ],
    );
    assert!(!ok, "an unimplemented assembler option must be refused");
    assert!(
        text.contains("--nonesuch"),
        "the option must be named: {text}"
    );
    // `-Xassembler` is the same surface spelled separately.
    let (ok, _) = run(
        &d,
        &[
            "-q",
            "-c",
            &format!("--target={TARGET}"),
            "-Xassembler",
            "--fatal-warnings",
            "leaf.s",
            "-o",
            "leaf.o",
        ],
    );
    assert!(ok, "-Xassembler must accept what -Wa, accepts");
}

/// A label whose name carries the local-label prefix stays out of
/// `.symtab` unless `-L` / `--keep-locals` is given, whatever `.type` and
/// `.size` name it: a `.L` label typed `@function` and sized is still
/// dropped. References reduce to the label's section plus an addend
/// either way, so the option moves no relocation.
#[test]
fn local_labels_reach_the_symbol_table_only_under_keep_locals() {
    const SRC: &str = "\t.text\n\t.globl entry\n\t.type entry, @function\nentry:\n\
                       \tnop\n\t.size entry, .-entry\n\
                       \t.type .Lno_longmode, @function\n.Lno_longmode:\n1:\thlt\n\
                       \tjmp 1b\n\t.size .Lno_longmode, .-.Lno_longmode\n\
                       \t.section .rodata\n\t.quad .Lno_longmode\n";
    let d = dir("keep-locals");
    write(&d, "b.s", SRC);
    let mut objs = Vec::new();
    for extra in [
        &[][..],
        &["-Wa,-L"][..],
        &["-Wa,--keep-locals"][..],
        &["-Xassembler", "-L"][..],
    ] {
        let mut args = vec!["-q", "-c", "--target=linux-x64"];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["b.s", "-o", "b.o"]);
        run_ok(&d, &args);
        objs.push(std::fs::read(d.join("b.o")).expect("object"));
    }
    let locals = |b: &[u8]| -> Vec<(String, u8, u64)> {
        sym_table(b)
            .into_iter()
            .filter(|(n, ..)| n.starts_with(".L"))
            .map(|(n, info, _, _, size)| (n, info, size))
            .collect()
    };
    assert!(
        locals(&objs[0]).is_empty(),
        "default keeps {:?}",
        locals(&objs[0])
    );
    // STB_LOCAL | STT_FUNC, sized by the `.size` directive. The numeric
    // label `1:` gets no entry: its stand-in carries no name a source can
    // spell and never reaches the table.
    for (i, o) in objs[1..].iter().enumerate() {
        assert_eq!(
            locals(o),
            vec![(".Lno_longmode".to_string(), 0x02, 3)],
            "keep-locals spelling {i} kept {:?}",
            locals(o)
        );
    }
    // The `.quad` reduces to `.text` + the label's offset in every mode --
    // the entry the option restores has no relocation reader.
    for (i, o) in objs.iter().enumerate() {
        assert_eq!(
            named_relocs(o, ".rela.rodata")
                .into_iter()
                .map(|(_, _, n, a)| (n, a))
                .collect::<Vec<_>>(),
            vec![(".text".to_string(), 1)],
            "object {i}"
        );
    }
}

/// One ELF32 section as `(name, sh_type, sh_offset, sh_size, sh_info,
/// sh_entsize)`, in header order.
fn elf32_sections(b: &[u8]) -> Vec<(String, u32, usize, usize, u32, u32)> {
    let u16at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize;
    let u32at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let shoff = u32at(0x20) as usize;
    let (shentsize, shnum, shstrndx) = (u16at(0x2e), u16at(0x30), u16at(0x32));
    let strtab = u32at(shoff + shstrndx * shentsize + 0x10) as usize;
    (0..shnum)
        .map(|i| {
            let sh = shoff + i * shentsize;
            let n = strtab + u32at(sh) as usize;
            let end = b[n..].iter().position(|&c| c == 0).unwrap();
            (
                String::from_utf8_lossy(&b[n..n + end]).into_owned(),
                u32at(sh + 4),
                u32at(sh + 0x10) as usize,
                u32at(sh + 0x14) as usize,
                u32at(sh + 0x1c),
                u32at(sh + 0x24),
            )
        })
        .collect()
}

/// `-m16` / `-m32` put an assembly unit's object out as ELFCLASS32 /
/// EM_386 for either, with the i386 psABI's record widths, `SHT_REL` shape,
/// `R_386_*` numbering and implicit addend.
#[test]
fn m16_and_m32_write_an_i386_object() {
    const SRC: &str = concat!(
        "\t.code16\n\t.section .text,\"ax\"\n\t.globl entry\nentry:\n",
        "\tmovw $msg, %ax\n\tcalll far_fn\n\t.byte msg\n\t.word msg\n\t.long msg\n",
        "\t.section .data,\"aw\"\nptr:\t.long entry\n",
    );
    for flag in ["-m16", "-m32"] {
        let d = dir(&format!("i386{}", &flag[2..]));
        write(&d, "rm.s", SRC);
        run_ok(
            &d,
            &["-q", "-c", "--target=linux-x64", flag, "rm.s", "-o", "rm.o"],
        );
        let b = std::fs::read(d.join("rm.o")).expect("object");
        assert_eq!(b[4], 1, "{flag}: EI_CLASS must be ELFCLASS32");
        assert_eq!(
            u16::from_le_bytes([b[18], b[19]]),
            3,
            "{flag}: e_machine must be EM_386"
        );
        assert_eq!(
            u16::from_le_bytes([b[16], b[17]]),
            1,
            "e_type must be ET_REL"
        );
        assert_eq!(
            u16::from_le_bytes([b[40], b[41]]),
            52,
            "Elf32_Ehdr is 52 bytes"
        );
        assert_eq!(
            u16::from_le_bytes([b[46], b[47]]),
            40,
            "Elf32_Shdr is 40 bytes"
        );

        let secs = elf32_sections(&b);
        let symtab = secs.iter().find(|s| s.1 == 2).expect(".symtab");
        assert_eq!(symtab.5, 16, "Elf32_Sym is 16 bytes");
        // i386 uses SHT_REL: the table is named `.rel<section>`, its
        // entries are 8 bytes, and no `.rela*` is emitted.
        assert!(
            !secs.iter().any(|s| s.0.starts_with(".rela")),
            "{flag}: an i386 object carries no RELA table: {secs:?}"
        );
        let rel = secs
            .iter()
            .find(|s| s.0 == ".rel.text")
            .unwrap_or_else(|| panic!("{flag}: no .rel.text in {secs:?}"));
        assert_eq!(rel.1, 9, "sh_type must be SHT_REL");
        assert_eq!(rel.5, 8, "Elf32_Rel is 8 bytes");
        let text = secs
            .iter()
            .find(|s| s.0 == ".text" && s.3 != 0)
            .expect(".text");
        assert_eq!(
            rel.4,
            secs.iter().position(|s| std::ptr::eq(s, text)).unwrap() as u32
        );

        // R_386_16 / R_386_8 / R_386_32 for the symbol-width data
        // directives, R_386_PC32 for the far call.
        let types: Vec<(u32, u32)> = (0..rel.3 / 8)
            .map(|i| {
                let o = rel.2 + i * 8;
                let off = u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
                let info = u32::from_le_bytes(b[o + 4..o + 8].try_into().unwrap());
                (off, info & 0xff)
            })
            .collect();
        assert_eq!(
            types.iter().map(|&(_, t)| t).collect::<Vec<_>>(),
            [20, 2, 22, 20, 1],
            "{flag}: R_386_16, R_386_PC32, R_386_8, R_386_16, R_386_32: {types:?}"
        );
        // SHT_REL has no addend field, so the `calll`'s -4 rides in the
        // relocated field.
        let (pc32_off, _) = types[1];
        let field = &b[text.2 + pc32_off as usize..text.2 + pc32_off as usize + 4];
        assert_eq!(field, (-4i32).to_le_bytes(), "{flag}: implicit addend");
    }
}

/// The assembler starts in 32-bit mode under `-m16` / `-m32`; `.code16`
/// in the source moves it from there.
#[test]
fn m32_starts_the_encoder_in_32_bit_mode() {
    let d = dir("m32-mode");
    write(
        &d,
        "m.s",
        "\tmovl $7, %eax\n\tpushl %eax\n\tpopl %eax\n\tret\n",
    );
    run_ok(
        &d,
        &["-q", "-c", "--target=linux-x64", "-m32", "m.s", "-o", "m.o"],
    );
    let b = std::fs::read(d.join("m.o")).expect("object");
    let secs = elf32_sections(&b);
    let t = secs
        .iter()
        .find(|s| s.0 == ".text" && s.3 != 0)
        .expect(".text");
    assert_eq!(
        &b[t.2..t.2 + t.3],
        [0xb8, 0x07, 0x00, 0x00, 0x00, 0x50, 0x58, 0xc3],
        "32-bit default operand size, no 0x66 prefixes"
    );
}

/// The direct far branch of real-mode mode-switch code, in its 16- and
/// 32-bit shapes.
#[test]
fn direct_far_branches_assemble_to_an_i386_object() {
    const SRC: &str = concat!(
        "\t.code16\n\t.text\n",
        "\tljmpw $0xf000, $0xfff0\n",
        "\tljmpw $8, $2f\n",
        "2:\tljmpl $(1*8), $pa_startup_32\n",
        "\t.code32\n",
        "\tljmpl $(1*8), $pa_startup_32\n",
    );
    let d = dir("far-branch");
    write(&d, "f.s", SRC);
    run_ok(
        &d,
        &["-q", "-c", "--target=linux-x64", "-m16", "f.s", "-o", "f.o"],
    );
    let b = std::fs::read(d.join("f.o")).expect("object");
    let secs = elf32_sections(&b);
    let text = secs
        .iter()
        .find(|s| s.0 == ".text" && s.3 != 0)
        .expect(".text");
    assert_eq!(
        &b[text.2..text.2 + text.3],
        [
            0xea, 0xf0, 0xff, 0x00, 0xf0, // ljmpw $0xf000, $0xfff0
            0xea, 0x0a, 0x00, 0x08, 0x00, // ljmpw $8, $2f
            0x66, 0xea, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, // .code16 ljmpl $8, $sym
            0xea, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, // .code32 ljmpl $8, $sym
        ]
    );
    let rel = secs.iter().find(|s| s.0 == ".rel.text").expect(".rel.text");
    // R_386_16 over the same-section label's offset, R_386_32 over each
    // external one. SHT_REL has no addend field, so the label's own
    // offset rides in the field it patches.
    let rels: Vec<(u32, u32)> = (0..rel.3 / 8)
        .map(|i| {
            let o = rel.2 + i * 8;
            (
                u32::from_le_bytes(b[o..o + 4].try_into().unwrap()),
                u32::from_le_bytes(b[o + 4..o + 8].try_into().unwrap()) & 0xff,
            )
        })
        .collect();
    assert_eq!(rels, [(6, 20), (12, 1), (19, 1)], "R_386_16, R_386_32 x2");
}

/// A `.code16` branch to a label in the same section resolves at
/// assembly time, leaving no relocation, and takes the `rel8` form its
/// displacement fits, in every code-size mode.
#[test]
fn code16_same_section_branches_resolve_in_place() {
    let d = dir("code16-br");
    write(
        &d,
        "b.s",
        "\t.code16\nc:\tnop\n\tjmp c\n\tnop\n\tjmp f\n\tnop\nf:\tnop\n\tje c\n",
    );
    run_ok(
        &d,
        &["-q", "-c", "--target=linux-x64", "-m16", "b.s", "-o", "b.o"],
    );
    let b = std::fs::read(d.join("b.o")).expect("object");
    let secs = elf32_sections(&b);
    assert!(
        !secs.iter().any(|s| s.0.starts_with(".rel")),
        "a same-section branch needs no relocation: {secs:?}"
    );
    let t = secs
        .iter()
        .find(|s| s.0 == ".text" && s.3 != 0)
        .expect(".text");
    assert_eq!(
        &b[t.2..t.2 + t.3],
        [0x90, 0xeb, 0xfd, 0x90, 0xeb, 0x01, 0x90, 0x90, 0x74, 0xf6],
        "16-bit short-branch displacements"
    );
}

/// The same source relaxes to the same `rel8` bytes under `.code32` and
/// `.code64`: only the long form's displacement width varies by mode.
#[test]
fn code32_and_code64_short_branches_take_rel8() {
    let bytes = [0x90, 0xeb, 0xfd, 0x90, 0xeb, 0x01, 0x90, 0x90, 0x74, 0xf6];
    let body = "c:\tnop\n\tjmp c\n\tnop\n\tjmp f\n\tnop\nf:\tnop\n\tje c\n";
    let t = text_of("code32-br", &format!("\t.code32\n\t.text\n{body}"));
    assert_eq!(t, bytes);
    let t = text_of("code64-br", &format!("\t.text\n{body}"));
    assert_eq!(t, bytes);
}

/// A branch out of reach until an earlier branch's long form moves it
/// toward a target an alignment holds in place stays short: with every
/// branch short `jb near` falls 128 bytes short of `near`, and once
/// `jne far` takes rel32 it reaches it with 124.
#[test]
fn a_branch_an_earlier_long_form_brings_into_reach_stays_short() {
    let t = text_of(
        "relax-in-order",
        "\t.text\n\tjne far\n\t.fill 12, 1, 0x90\n\tjb near\n\t.fill 120, 1, 0x90\n\
         \t.p2align 4\nnear:\tnop\n\t.fill 200, 1, 0x90\nfar:\tret\n",
    );
    assert_eq!(
        &t[..6],
        [0x0f, 0x85, 0x53, 0x01, 0x00, 0x00],
        "jne far, rel32"
    );
    assert_eq!(&t[0x12..0x14], [0x72, 0x7c], "jb near, rel8");
    assert_eq!(t[0x90], 0x90, "near is 16-byte aligned at 0x90");
}

/// `jcxz` / `jecxz` / `jrcxz` are one `E3 rel8` opcode; the counter the name
/// spells is the address size, so the name off the mode's default carries the
/// `67` prefix.
#[test]
fn e3_branches_take_the_address_size_prefix_by_mode() {
    const SRC: &str = concat!(
        "\t.code16\n",
        "a:\tjcxz a\n",  // e3 fe
        "b:\tjecxz b\n", // 67 e3 fd
        "\t.code32\n",
        "c:\tjecxz c\n", // e3 fe
        "d:\tjcxz d\n",  // 67 e3 fd
        "\t.code64\n",
        "e:\tjecxz e\n", // 67 e3 fd
        "f:\tjrcxz f\n", // e3 fe
    );
    assert_eq!(
        text_of("e3-branches", SRC),
        [
            0xe3, 0xfe, 0x67, 0xe3, 0xfd, 0xe3, 0xfe, 0x67, 0xe3, 0xfd, 0x67, 0xe3, 0xfd, 0xe3,
            0xfe
        ]
    );
    // A counter the mode cannot address is rejected.
    let d = dir("e3-reject");
    write(&d, "r.s", "x:\tjcxz x\n");
    let (ok, text) = run(&d, &["-q", "-c", "--target=linux-x64", "r.s", "-o", "r.o"]);
    assert!(!ok && text.contains("64-bit mode"), "{text}");
}

/// The SSE quadword move's r/m64 row names a 64-bit general register, so a
/// control, debug or segment register in that position is refused rather
/// than encoded as the general register its number aliases.
#[test]
fn sse_quadword_move_refuses_a_special_register_operand() {
    for (name, line) in [
        ("cr", "mov %cr0, %xmm0\n"),
        ("cr-store", "mov %xmm0, %cr0\n"),
        ("seg", "mov %ds, %xmm0\n"),
        ("dr", "mov %dr7, %xmm3\n"),
    ] {
        let d = dir(&format!("movq-{name}"));
        write(&d, "r.s", line);
        let (ok, text) = run(&d, &["-q", "-c", "--target=linux-x64", "r.s", "-o", "r.o"]);
        assert!(!ok && text.contains("`movq` takes ("), "{line:?}: {text}");
        assert!(!d.join("r.o").exists(), "{line:?} wrote an object");
    }
}

/// Opmask registers as first-class operands in a `.S` unit, where basic asm
/// reads `%kN` under a single `%` as a register (extended asm keeps the GNU C
/// `%k<N>` operand-modifier meaning).
#[test]
fn opmask_operands_assemble_in_a_section_unit() {
    const SRC: &str = concat!(
        "\t.text\n\t.globl mask_unit\nmask_unit:\n",
        "\tkxnorw %k2, %k2, %k2\n",           // c5 ec 46 d2
        "\tkmovd %eax, %k1\n",                // c5 fb 92 c8
        "\tkmovw %k1, %ecx\n",                // c5 f8 93 c9
        "\tkshiftrw $8, %k1, %k2\n",          // c4 e3 f9 30 d1 08
        "\tkmovq %k3, (%rdi)\n",              // c4 e1 f8 91 1f
        "\tkmovb 1(%rsi), %k4\n",             // c5 f9 90 66 01
        "\tkandq %k1, %k2, %k3\n",            // c4 e1 ec 41 d9
        "\tktestw %k1, %k2\n",                // c5 f8 99 d1
        "\tvpcmpeqd %zmm1, %zmm2, %k3\n",     // 62 f1 6d 48 76 d9
        "\tvpcmpub $6, (%rdx), %zmm5, %k1\n", // 62 f3 55 48 3e 0a 06
        "\tvpmovm2b %k1, %zmm3\n",            // 62 f2 7e 48 28 d9
        "\tvmovdqu8 (%rsi), %zmm0{%k1}{z}\n", // 62 f1 7f c9 6f 06
        "\tret\n",
    );
    assert_eq!(
        text_of("opmask-unit", SRC),
        [
            0xc5, 0xec, 0x46, 0xd2, 0xc5, 0xfb, 0x92, 0xc8, 0xc5, 0xf8, 0x93, 0xc9, 0xc4, 0xe3,
            0xf9, 0x30, 0xd1, 0x08, 0xc4, 0xe1, 0xf8, 0x91, 0x1f, 0xc5, 0xf9, 0x90, 0x66, 0x01,
            0xc4, 0xe1, 0xec, 0x41, 0xd9, 0xc5, 0xf8, 0x99, 0xd1, 0x62, 0xf1, 0x6d, 0x48, 0x76,
            0xd9, 0x62, 0xf3, 0x55, 0x48, 0x3e, 0x0a, 0x06, 0x62, 0xf2, 0x7e, 0x48, 0x28, 0xd9,
            0x62, 0xf1, 0x7f, 0xc9, 0x6f, 0x06, 0xc3,
        ]
    );
}

/// Contents of `.text`, from an object of either ELF class.
fn text_bytes(b: &[u8]) -> Vec<u8> {
    if b[4] == 1 {
        let t = elf32_sections(b)
            .into_iter()
            .find(|s| s.0 == ".text")
            .expect(".text");
        return b[t.2..t.2 + t.3].to_vec();
    }
    let u16at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize;
    let u64at = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap()) as usize;
    let (shoff, shentsize) = (u64at(0x28), u16at(0x3a));
    let (off, size) = section_names(b)
        .iter()
        .position(|n| n == ".text")
        .map(|i| {
            let sh = shoff + i * shentsize;
            (u64at(sh + 0x18), u64at(sh + 0x20))
        })
        .expect(".text");
    b[off..off + size].to_vec()
}

/// A difference of two local numeric labels is an absolute value in every
/// operand position, in plain `.text` as much as inside a `.pushsection`:
/// a patch site stores it as a length byte and reads it as an
/// instruction field. A backward difference takes the narrow field, a
/// forward one keeps the wide field the encoding chose.
#[test]
fn label_difference_operands_in_plain_text() {
    const SRC: &str = concat!(
        "\t.text\n\t.globl f\nf:\n",
        "661:\n\tnop\n\tnop\n662:\n",
        "\t.byte 662b-661b\n\t.short 662b-661b\n",
        "\t.long 662b-661b\n\t.quad 662b-661b\n",
        "\t.byte 664f-663f\n",
        "663:\n",
        "\tsubl $(662b - 661b), %ebp\n",
        "\tsubl $(664f - 663b), %ebp\n",
        "\tmovl (662b - 661b)(%rax), %ebx\n",
        "\tmovl (664f - 663b)(%rax), %ecx\n",
        "\tnop\n664:\n\tnop\n",
    );
    let d = dir("label-difference-text");
    write(&d, "ld.s", SRC);
    run_ok(
        &d,
        &["-q", "-c", "--target=linux-x64", "ld.s", "-o", "ld.o"],
    );
    let b = std::fs::read(d.join("ld.o")).expect("object");
    assert_eq!(
        text_bytes(&b),
        vec![
            0x90, 0x90, 0x02, 0x02, 0x00, 0x02, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x13, 0x83, 0xed, 0x02, 0x81, 0xed, 0x13, 0x00, 0x00, 0x00, 0x8b,
            0x58, 0x02, 0x8b, 0x88, 0x13, 0x00, 0x00, 0x00, 0x90, 0x90,
        ]
    );
}

/// A constant operand expression encodes as the literal, so it reaches
/// every short form the encoder has, not only the one-field-narrower one:
/// `disp8` and `imm8` in one instruction, the dropped displacement byte of
/// a zero, and the `D1` shift-by-one opcode.
#[test]
fn a_folded_operand_expression_takes_every_short_form() {
    let t = text_of(
        "fold-imm-disp",
        "\t.text\na:\n\tnop\nb:\n\taddl $(b - a), (a - b)(%rdx)\n",
    );
    assert_eq!(t, [0x90, 0x83, 0x42, 0xff, 0x01], "disp8 and imm8 together");
    let t = text_of(
        "fold-disp0",
        "\t.text\na:\nb:\n\tmovl (a - b)(%rbx), %eax\n",
    );
    assert_eq!(t, [0x8b, 0x03], "a zero displacement drops its byte");
    let t = text_of(
        "fold-shift1",
        "\t.text\na:\n\tnop\nb:\n\tshll $(b - a), %ecx\n",
    );
    assert_eq!(t, [0x90, 0xd1, 0xe1], "shift by one takes the D1 form");
    let t = text_of("fold-dot-imm", "\t.text\na:\n\tnop\n\tpushq $(. - a)\n");
    assert_eq!(t, [0x90, 0x6a, 0x01], "`.` is the instruction's own start");
    let t = text_of(
        "fold-dot-disp",
        "\t.text\na:\n\tnop\n\tmovl (a - .)(%rbx), %eax\n",
    );
    assert_eq!(t, [0x90, 0x8b, 0x43, 0xff]);
}

/// A non-branch field's width is fixed when the instruction is parsed,
/// so a difference folds only over items whose sizes are already fixed
/// there. A branch that may still relax, an alignment, and an `.org`
/// between the labels keep the wide field even though the final layout
/// would fit the narrow one -- the value is still resolved in place. A
/// fixed-size span folds whatever it holds: data, a `call`, an instruction
/// whose own wide field waits for a relocation.
#[test]
fn an_operand_difference_narrows_only_over_a_parse_fixed_span() {
    let t = text_of(
        "fold-branch-span",
        "\t.text\na:\n\tnop\n\tjmp far\nb:\n\tmovl (a - b)(%rbx), %eax\n\
         \taddq $(b - a), %r8\nfar:\n\tnop\n",
    );
    assert_eq!(
        t,
        [
            0x90, 0xeb, 0x0d, 0x8b, 0x83, 0xfd, 0xff, 0xff, 0xff, 0x49, 0x81, 0xc0, 0x03, 0x00,
            0x00, 0x00, 0x90,
        ],
        "a span over a relaxable jmp keeps both wide fields"
    );
    let t = text_of(
        "fold-align-span",
        "\t.text\na:\n\tnop\n\t.balign 4\nb:\n\tpushq $(b - a)\n",
    );
    assert_eq!(&t[4..], [0x68, 0x04, 0x00, 0x00, 0x00], "span over .balign");
    let t = text_of(
        "fold-org-span",
        "\t.text\na:\n\tnop\n\t.org 4\nb:\n\tpushq $(b - a)\n",
    );
    assert_eq!(&t[4..], [0x68, 0x04, 0x00, 0x00, 0x00], "span over .org");
    let t = text_of(
        "fold-fill-span",
        "\t.text\na:\n\tnop\n\t.fill 3,1,0x90\nb:\n\tpushq $(b - a)\n\
         c:\n\tnop\n\t.skip 3\nd:\n\tpushq $(d - c)\n",
    );
    assert_eq!(&t[4..6], [0x6a, 0x04], "a constant .fill span folds");
    assert_eq!(&t[10..], [0x6a, 0x04], "a constant .skip span folds");
    let t = text_of(
        "fold-fixed-insns-span",
        "\t.text\na:\n\tnop\n\tcall x\n\taddl $x, %eax\nb:\n\tpushq $(b - a)\n",
    );
    assert_eq!(
        &t[11..],
        [0x6a, 0x0b],
        "calls and relocated fields are fixed"
    );
    let t = text_of(
        "fold-mul-expr",
        "\t.text\na:\n\tnop\n\tnop\nb:\n\tpushq $((b - a) * 8 - 6)\n",
    );
    assert_eq!(&t[2..], [0x6a, 0x0a], "arithmetic over a folded difference");
}

/// The fold reads names as the source defined them up to the instruction:
/// numeric labels by their latest definition, `.set` aliases through the
/// chain, a `.set` to the location counter as a label, and a weak or global
/// binding not at all -- a difference of two defined locations is a value
/// whatever their binding. A subsection is its own chain, so a difference
/// across two of them stays wide.
#[test]
fn an_operand_difference_resolves_names_as_the_parse_defined_them() {
    let t = text_of(
        "fold-numeric",
        "\t.text\n1:\n\tnop\n2:\n\tpushq $(2b - 1b)\n",
    );
    assert_eq!(t, [0x90, 0x6a, 0x01]);
    let t = text_of(
        "fold-set-alias",
        "\t.text\na:\n\tnop\n\t.set x, a\nb:\n\tpushq $(b - x)\n",
    );
    assert_eq!(t, [0x90, 0x6a, 0x01]);
    let t = text_of(
        "fold-set-dot",
        "\t.text\na:\n\tnop\n\t.set x, .\nb:\n\tnop\n\tpushq $(x - a)\n",
    );
    assert_eq!(t, [0x90, 0x90, 0x6a, 0x01], "`.set x, .` is a location");
    let t = text_of(
        "fold-weak-diff",
        "\t.text\n\t.weak b\na:\n\tnop\nb:\n\tpushq $(b - a)\n",
    );
    assert_eq!(t, [0x90, 0x6a, 0x01], "binding does not hold a difference");
    let t = text_of(
        "fold-subsec-cross",
        "\t.text\n\t.subsection 1\na:\n\tnop\n\t.subsection 0\nb:\n\tnop\n\tpushq $(b - a)\n",
    );
    assert_eq!(
        t,
        [0x90, 0x68, 0xfa, 0xff, 0xff, 0xff, 0x90],
        "a cross-subsection difference stays wide"
    );
}

/// The preprocessor's predefines follow the code model: `-m16` and
/// `-m32` are i386 units, so `__i386__` is defined and `__x86_64__` is
/// not. `-m16` is `-m32` code generation with a 16-bit default operand
/// size, and the two take the same predefines.
#[test]
fn m16_and_m32_preprocess_as_i386() {
    const SRC: &str = concat!(
        "\t.text\n",
        "#ifndef __x86_64__\n\t.byte 0x11\n#endif\n",
        "#ifdef __i386__\n\t.byte 0x22\n#endif\n",
        "#ifdef __x86_64__\n\t.byte 0x33\n#endif\n",
    );
    let d = dir("m16-predefines");
    write(&d, "pp.S", SRC);
    for (flag, want) in [
        ("-m16", &[0x11u8, 0x22][..]),
        ("-m32", &[0x11, 0x22][..]),
        ("-m64", &[0x33][..]),
    ] {
        let obj = format!("pp{}.o", &flag[2..]);
        run_ok(
            &d,
            &["-q", "-c", "--target=linux-x64", flag, "pp.S", "-o", &obj],
        );
        let b = std::fs::read(d.join(&obj)).expect("object");
        assert_eq!(text_bytes(&b), want, "{flag}: predefine set");
    }
}

/// The data-model predefines follow the code model as well: an i386
/// unit is ILP32, with a 32-bit pointer and `long` and no `__int128`.
/// Values are gcc 16.1.1's for `-m32 -dM -E -x assembler-with-cpp`.
#[test]
fn m32_predefines_the_ilp32_data_model() {
    const SRC: &str = concat!(
        "#define Q(x) #x\n#define S(x) Q(x)\n",
        "__SIZEOF_POINTER__ __SIZEOF_LONG__ __SIZEOF_SIZE_T__ __SIZEOF_PTRDIFF_T__\n",
        "S(__SIZE_TYPE__) S(__PTRDIFF_TYPE__)\n",
        "#if defined(__ILP32__) && defined(_ILP32) && !defined(__LP64__) && !defined(_LP64)\n",
        "ilp32-ok\n#endif\n",
        "#ifndef __SIZEOF_INT128__\nno-int128\n#endif\n",
        "#ifdef __GCC_ASM_FLAG_OUTPUTS__\ncc-outputs\n#endif\n",
        "wchar S(__WCHAR_TYPE__)\n",
        "#ifdef __code_model_32__\ncm32-ok\n#endif\n",
    );
    let d = dir("m32-data-model");
    write(&d, "dm.S", SRC);
    let out = run_ok(
        &d,
        &["-q", "-E", "--gnu", "--target=linux-x64", "-m32", "dm.S"],
    );
    let body: String = out.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(body.contains("4 4 4 4"), "ILP32 widths: {body}");
    assert!(
        body.contains(r#""unsigned int" "int""#),
        "ILP32 size_t / ptrdiff_t: {body}"
    );
    assert!(body.contains(r#"wchar "long int""#), "i386 wchar_t: {body}");
    for want in ["ilp32-ok", "no-int128", "cc-outputs", "cm32-ok"] {
        assert!(body.contains(want), "missing {want}: {body}");
    }
}

/// `-fshort-wchar` reaches the front end from the driver: the `wchar_t`
/// predefine pair narrows and a wide literal stages 16-bit elements, so
/// an `unsigned short` array takes one (C99 6.7.8p15) where the default
/// 4-byte `wchar_t` refuses it. `-fno-short-wchar` is the explicit
/// default and leaves the already-16-bit Windows targets alone.
#[test]
fn short_wchar_narrows_wchar_t_from_the_driver() {
    const PP: &str = concat!(
        "#define Q(x) #x\n#define S(x) Q(x)\n",
        "wchar S(__WCHAR_TYPE__) __SIZEOF_WCHAR_T__\n",
    );
    let d = dir("short-wchar");
    write(&d, "pp.c", PP);
    for (target, flags, want) in [
        ("linux-x64", &[][..], r#"wchar "int" 4"#),
        ("linux-x64", &["-fno-short-wchar"][..], r#"wchar "int" 4"#),
        (
            "linux-x64",
            &["-fshort-wchar"][..],
            r#"wchar "unsigned short" 2"#,
        ),
        (
            "linux-aarch64",
            &["-fshort-wchar"][..],
            r#"wchar "unsigned short" 2"#,
        ),
        (
            "windows-x64",
            &["-fno-short-wchar"][..],
            r#"wchar "unsigned short" 2"#,
        ),
    ] {
        let tgt = format!("--target={target}");
        let mut args = vec!["-q", "-E", &tgt];
        args.extend_from_slice(flags);
        args.push("pp.c");
        let out = run_ok(&d, &args);
        let body: String = out.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(body.contains(want), "{target} {flags:?}: {body}");
    }
    // The staged bytes are UTF-16 code units, which is what makes the
    // 2-byte destination element legal.
    write(&d, "w.c", "unsigned short d[] = L\"ab\";\n");
    run_ok(
        &d,
        &[
            "-q",
            "-c",
            "--target=linux-x64",
            "-fshort-wchar",
            "w.c",
            "-o",
            "w.o",
        ],
    );
    let b = std::fs::read(d.join("w.o")).expect("object");
    assert!(
        b.windows(6).any(|w| w == b"a\0b\0\0\0"),
        "wide literal must stage 16-bit elements"
    );
    let (ok, text) = run(
        &d,
        &["-q", "-c", "--target=linux-x64", "w.c", "-o", "wide.o"],
    );
    assert!(!ok, "a 4-byte wchar_t must refuse a 2-byte element: {text}");
    assert!(
        text.contains("wchar_t-width array element"),
        "diagnostic must name the element width: {text}"
    );
}

/// `-fsigned-char` / `-funsigned-char` reach the front end from the
/// driver and move `__CHAR_UNSIGNED__` with the type, so `<limits.h>`
/// and the compiler agree. Without either, the target ABI decides:
/// unsigned on AArch64 ELF, signed elsewhere.
#[test]
fn char_signedness_flags_reach_the_front_end() {
    const PP: &str = concat!(
        "#ifdef __CHAR_UNSIGNED__\n",
        "plain unsigned\n#else\nplain signed\n#endif\n",
    );
    let d = dir("char-signedness");
    write(&d, "pp.c", PP);
    for (target, flags, want) in [
        ("linux-x64", &[][..], "plain signed"),
        ("linux-aarch64", &[][..], "plain unsigned"),
        ("macos-aarch64", &[][..], "plain signed"),
        ("windows-x64", &[][..], "plain signed"),
        ("linux-x64", &["-funsigned-char"][..], "plain unsigned"),
        ("linux-x64", &["-fno-signed-char"][..], "plain unsigned"),
        ("linux-aarch64", &["-fsigned-char"][..], "plain signed"),
        ("linux-aarch64", &["-fno-unsigned-char"][..], "plain signed"),
        // The last selection wins.
        (
            "linux-x64",
            &["-funsigned-char", "-fsigned-char"][..],
            "plain signed",
        ),
    ] {
        let tgt = format!("--target={target}");
        let mut args = vec!["-q", "-E", &tgt];
        args.extend_from_slice(flags);
        args.push("pp.c");
        let out = run_ok(&d, &args);
        let body: String = out.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(body.contains(want), "{target} {flags:?}: {body}");
    }
    // `<limits.h>` keys CHAR_MIN on the predefine, so a unit compiled
    // with the flag sees the matching range rather than the ABI's.
    write(
        &d,
        "l.c",
        "#include <limits.h>\nint probe[CHAR_MIN < 0 ? -1 : 1];\n",
    );
    run_ok(
        &d,
        &[
            "-q",
            "-c",
            "--target=linux-x64",
            "-funsigned-char",
            "l.c",
            "-o",
            "l.o",
        ],
    );
    let (ok, text) = run(&d, &["-q", "-c", "--target=linux-x64", "l.c", "-o", "ls.o"]);
    assert!(!ok, "the signed default must give CHAR_MIN < 0: {text}");
}

/// `-mcmodel` names the selected x86-64 model in a predefine and
/// `-m16` / `-m32` override the name to the 32-bit model; the aarch64
/// targets name none. Names are gcc 16.1.1's.
#[test]
fn the_code_model_macro_follows_mcmodel() {
    const SRC: &str = concat!(
        "#ifdef __code_model_32__\ncm-32\n#endif\n",
        "#ifdef __code_model_small__\ncm-small\n#endif\n",
        "#ifdef __code_model_kernel__\ncm-kernel\n#endif\n",
    );
    let d = dir("mcmodel-predefine");
    write(&d, "cm.S", SRC);
    let x64 = ["-q", "-E", "--target=linux-x64"];
    for (extra, want) in [
        (None, "cm-small"),
        (Some("-mcmodel=kernel"), "cm-kernel"),
        (Some("-m32"), "cm-32"),
        (Some("-m16"), "cm-32"),
    ] {
        let mut args = x64.to_vec();
        args.extend(extra);
        args.push("cm.S");
        let out = run_ok(&d, &args);
        for n in ["cm-32", "cm-small", "cm-kernel"] {
            assert_eq!(out.contains(n), n == want, "{extra:?}: {out}");
        }
    }
    let out = run_ok(&d, &["-q", "-E", "--target=linux-aarch64", "cm.S"]);
    assert!(
        !out.contains("cm-"),
        "aarch64 must name no code model: {out}"
    );
}

/// `-P` leaves the line markers out of `-E` output and nothing else;
/// without `-E` it has no effect.
#[test]
fn dash_p_drops_the_line_markers() {
    let d = dir("pp-no-markers");
    write(&d, "inc.h", "#define WIDTH 8\n");
    write(&d, "t.c", "#include \"inc.h\"\nint w = WIDTH;\n");
    let marked = run_ok(&d, &["-q", "-E", "t.c"]);
    assert!(marked.lines().any(|l| l.starts_with("# 1 \"")), "{marked}");
    let plain = run_ok(&d, &["-q", "-E", "-P", "t.c"]);
    let unmarked: String = marked
        .split_inclusive('\n')
        .filter(|l| !l.starts_with("# "))
        .collect();
    assert_eq!(plain, unmarked);
    assert!(plain.contains("int w = 8;"), "{plain}");
    run_ok(&d, &["-q", "-P", "-c", "t.c"]);
}

/// `-E` output compiles as its source does: the pragmas the preprocessor
/// consumed, <math.h>'s `#pragma intrinsic` lines among them, are written
/// where they stood, so `sqrt` stays the instruction and no reference.
#[test]
fn preprocessed_output_compiles_again() {
    let d = dir("pp-recompile");
    write(
        &d,
        "a.c",
        "#include <math.h>\n#include <stdatomic.h>\n\
         int f(atomic_int *p) { return atomic_fetch_add(p, 1); }\n\
         double g(double x) { return sqrt(x); }\n",
    );
    let t = "--target=linux-x64";
    run_ok(&d, &["-q", t, "-E", "a.c", "-o", "a_pp.c"]);
    run_ok(&d, &["-q", t, "-c", "a_pp.c", "-o", "a.o"]);
    let undefined: Vec<String> = sym_bindings(&std::fs::read(d.join("a.o")).unwrap())
        .into_iter()
        .filter(|s| s.2 == 0)
        .map(|s| s.0)
        .collect();
    assert!(undefined.is_empty(), "{undefined:?}");
}

/// A `.i` unit is C that needs no preprocessing: `-E` output compiles
/// from one, and its text is not expanded a second time, so a `#define`
/// in it names nothing.
#[test]
fn a_dot_i_unit_compiles_without_preprocessing() {
    let d = dir("dot-i");
    write(
        &d,
        "a.c",
        "#include <stdatomic.h>\n#define ONE 1\n\
         int main(void) { atomic_int x = ONE; return atomic_fetch_add(&x, 1) - ONE; }\n",
    );
    run_ok(&d, &["-q", "-E", "a.c", "-o", "a.i"]);
    run_ok(&d, &["-q", "-c", "a.i", "-o", "a.o"]);
    write(
        &d,
        "b.i",
        "# 1 \"b.c\"\n#define TWO 2\nint main(void) { return TWO - 2; }\n",
    );
    let (ok, text) = run(&d, &["-q", "-c", "b.i", "-o", "b.o"]);
    assert!(
        !ok && text.contains("b.c:2:") && text.contains("TWO") && text.contains("[B2022]"),
        "{text}"
    );
}

/// Which headers a unit opens depends on the predefine set, so the
/// preprocess-only modes take the code model too. Refusing them would
/// leave `-MM` describing a unit nobody builds.
#[test]
fn the_dependency_scan_follows_the_code_model() {
    let d = dir("m32-deps");
    write(&d, "i386.h", "");
    write(&d, "x64.h", "");
    write(
        &d,
        "dep.S",
        "#ifdef __i386__\n#include \"i386.h\"\n#else\n#include \"x64.h\"\n#endif\n\t.text\n",
    );
    for (flag, want) in [("-m32", "i386.h"), ("-m64", "x64.h")] {
        let out = run_ok(&d, &["-MM", "-I", ".", "--target=linux-x64", flag, "dep.S"]);
        assert_eq!(out, format!("dep.o: dep.S {want}\n"), "{flag}");
    }
}

/// `-m16` preprocesses as i386, so a CPUID-presence probe guarded by
/// `#ifndef __x86_64__` stays in a unit built `-m16`. Preprocessing it
/// with `__x86_64__` defined drops the probe, leaving a `cpuid` on a CPU
/// never established to have one.
#[test]
fn m16_selects_the_realmode_cpuid_check() {
    const SRC: &str = concat!(
        "\t.code16\n\t.text\nprobe_cpu:\n\tpushf\n\tpush\t$0\n\tpopf\n",
        "#ifndef __x86_64__\n",
        "\tpushfl\n\tpopl\t%eax\n\tmovl\t%eax,%ebx\n\txorl\t$0x200000,%eax\n",
        "\tpushl\t%eax\n\tpopfl\n\tpushfl\n\tpopl\t%eax\n\tcmpl\t%eax,%ebx\n",
        "#endif\n\tmovl\t$0x0,%eax\n\tcpuid\n",
    );
    // pushf; push $0; popf
    const PROLOGUE: &[u8] = &[0x9c, 0x6a, 0x00, 0x9d];
    // pushfl; popl %eax; movl %eax,%ebx; xorl $0x200000,%eax; pushl
    // %eax; popfl; pushfl; popl %eax; cmpl %eax,%ebx
    const CPUID_CHECK: &[u8] = &[
        0x66, 0x9c, 0x66, 0x58, 0x66, 0x89, 0xc3, 0x66, 0x35, 0x00, 0x00, 0x20, 0x00, 0x66, 0x50,
        0x66, 0x9d, 0x66, 0x9c, 0x66, 0x58, 0x66, 0x39, 0xc3,
    ];
    // movl $0x0,%eax; cpuid
    const LEAF0: &[u8] = &[0x66, 0xb8, 0x00, 0x00, 0x00, 0x00, 0x0f, 0xa2];
    let d = dir("m16-cpuid-probe");
    write(&d, "vc.S", SRC);
    run_ok(
        &d,
        &[
            "-q",
            "-c",
            "--target=linux-x64",
            "-m16",
            "vc.S",
            "-o",
            "vc.o",
        ],
    );
    let b = std::fs::read(d.join("vc.o")).expect("object");
    let mut want = PROLOGUE.to_vec();
    want.extend_from_slice(CPUID_CHECK);
    want.extend_from_slice(LEAF0);
    assert_eq!(text_bytes(&b), want, "the -m16 arm is the i386 one");
}

/// `-m16` / `-m32` name an x86 code model. AArch64 has no such option,
/// and badc has neither an AArch32 encoder nor an AArch32
/// predefine set, so the flag is refused rather than producing an
/// ELFCLASS32 AArch64 object.
#[test]
fn the_x86_code_models_are_refused_on_a_non_x86_target() {
    let d = dir("m32-aarch64");
    write(&d, "leaf.s", "\t.text\n\t.globl leaf\nleaf:\n\tret\n");
    for flag in ["-m16", "-m32"] {
        let (ok, text) = run(&d, &["-q", "-c", "--target=linux-aarch64", flag, "leaf.s"]);
        assert!(!ok, "{flag} must be refused on an AArch64 target");
        assert!(
            text.contains(flag) && text.contains("linux-aarch64"),
            "the diagnostic must name the flag and the target: {text}"
        );
    }
}

#[test]
fn non_64_bit_abis_are_refused_by_name() {
    let d = dir("m31");
    write(&d, "leaf.s", LEAF);
    for flag in ["-m31", "-mx32"] {
        let (ok, text) = run(
            &d,
            &["-q", "-c", &format!("--target={TARGET}"), flag, "leaf.s"],
        );
        assert!(!ok, "{flag} must be refused rather than assembled");
        assert!(
            text.contains(flag),
            "the diagnostic must name {flag}: {text}"
        );
    }
    // The 64-bit spelling is the default, and is accepted.
    run_ok(
        &d,
        &[
            "-q",
            "-c",
            &format!("--target={TARGET}"),
            "-m64",
            "leaf.s",
            "-o",
            "leaf.o",
        ],
    );
}

/// badc generates no i386 machine code and writes no 32-bit image, so
/// `-m16` / `-m32` reach a `-c` assembly unit only; anything else is
/// refused by name rather than failing inside the linker.
#[test]
fn m32_outside_a_c_assembly_unit_is_refused_by_name() {
    let d = dir("m32-c");
    write(&d, "u.c", "int f(void) { return 1; }\n");
    let (ok, text) = run(&d, &["-q", "-c", "--target=linux-x64", "-m32", "u.c"]);
    assert!(!ok, "a C source under -m32 must be refused");
    assert!(
        text.contains("-m32") && text.contains("u.c"),
        "the diagnostic must name the flag and the source: {text}"
    );
    write(
        &d,
        "leaf.s",
        "\t.text\n\t.globl leaf\n\t.type leaf, @function\nleaf:\n\tmovl $7, %eax\n\tret\n",
    );
    let (ok, text) = run(
        &d,
        &["-q", "--target=linux-x64", "-m32", "leaf.s", "-o", "prog"],
    );
    assert!(!ok, "a link under -m32 must be refused");
    assert!(
        text.contains("-m32") && text.contains("-c"),
        "the diagnostic must name the flag and where it applies: {text}"
    );
}

#[test]
fn the_vm_modes_refuse_assembly_rather_than_run_nothing() {
    let d = dir("jit");
    write(&d, "leaf.s", LEAF);
    let (ok, text) = run(&d, &["--jit", "leaf.s"]);
    assert!(!ok, "--jit must refuse an assembly unit");
    assert!(
        text.contains("leaf.s"),
        "the diagnostic must name the unit: {text}"
    );
}

#[test]
fn an_assembled_object_links_with_a_c_unit() {
    let d = dir("link");
    write(&d, "leaf.s", LEAF);
    write(
        &d,
        "main.c",
        "int leaf(void);\nint main(void){ return leaf() == 7 ? 0 : 1; }\n",
    );
    run_ok(
        &d,
        &[
            "-q",
            &format!("--target={TARGET}"),
            "main.c",
            "leaf.s",
            "-o",
            "prog",
        ],
    );
    assert!(d.join("prog").exists(), "the link produced no image");
}

/// `(st_shndx, st_value)` of a named symbol in an ELF64 object.
fn symbol(bytes: &[u8], want: &str) -> Option<(u16, u64)> {
    let u16at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let shoff = u64at(0x28) as usize;
    let shentsize = u16at(0x3a);
    let shnum = u16at(0x3c);
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        if u32at(sh + 4) != 2 {
            continue; // not SHT_SYMTAB
        }
        let off = u64at(sh + 0x18) as usize;
        let size = u64at(sh + 0x20) as usize;
        let strsh = shoff + u32at(sh + 0x28) * shentsize;
        let stroff = u64at(strsh + 0x18) as usize;
        for e in (0..size).step_by(24) {
            let sym = off + e;
            let n = stroff + u32at(sym);
            let end = bytes[n..].iter().position(|&b| b == 0).unwrap();
            if &bytes[n..n + end] == want.as_bytes() {
                return Some((u16at(sym + 6) as u16, u64at(sym + 8)));
            }
        }
    }
    None
}

/// The contents of a named section of an ELF64 object.
fn section64(bytes: &[u8], want: &str) -> Vec<u8> {
    let u16at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
    let shoff = u64at(0x28);
    let (shentsize, shnum, shstrndx) = (u16at(0x3a), u16at(0x3c), u16at(0x3e));
    let strtab = u64at(shoff + shstrndx * shentsize + 0x18);
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        let n = strtab + u32at(sh);
        let end = bytes[n..].iter().position(|&c| c == 0).unwrap();
        let size = u64at(sh + 0x20);
        if &bytes[n..n + end] == want.as_bytes() {
            let off = u64at(sh + 0x18);
            return bytes[off..off + size].to_vec();
        }
    }
    Vec::new()
}

/// An instruction whose memory operand neither a suffix nor a register
/// sizes takes a default width: the mode's default operand size
/// (`inc (%rax)` is `incl`), the mode's stack size for the stack and
/// near-branch group, and a form's sole width.
#[test]
fn an_unsized_memory_operand_takes_its_default_width() {
    for (insn, want) in [
        ("add $1, (%rax)", "83 00 01"),
        ("sub $300, (%rax)", "81 28 2c 01 00 00"),
        ("and $1, (%rax)", "83 20 01"),
        ("or $1, (%rax)", "83 08 01"),
        ("xor $1, (%rax)", "83 30 01"),
        ("adc $1, (%rax)", "83 10 01"),
        ("sbb $1, (%rax)", "83 18 01"),
        ("cmp $1, (%rax)", "83 38 01"),
        ("mov $1, (%rax)", "c7 00 01 00 00 00"),
        ("rol (%rax)", "d1 00"),
        ("ror $3, (%rax)", "c1 08 03"),
        ("rcl %cl, (%rax)", "d3 10"),
        ("rcr (%rax)", "d1 18"),
        ("sal $1, (%rax)", "d1 20"),
        ("shl $1, (%rax)", "d1 20"),
        ("shr %cl, (%rax)", "d3 28"),
        ("sar $2, (%rax)", "c1 38 02"),
        ("inc (%rax)", "ff 00"),
        ("dec (%rax)", "ff 08"),
        ("not (%rax)", "f7 10"),
        ("neg (%rax)", "f7 18"),
        ("mul (%rax)", "f7 20"),
        ("imul (%rax)", "f7 28"),
        ("div (%rax)", "f7 30"),
        ("idiv (%rax)", "f7 38"),
        ("test $1, (%rax)", "f7 00 01 00 00 00"),
        ("nop (%rax)", "0f 1f 00"),
        ("bt $3, (%rax)", "0f ba 20 03"),
        ("bts $3, (%rax)", "0f ba 28 03"),
        ("btr $3, (%rax)", "0f ba 30 03"),
        ("btc $3, (%rax)", "0f ba 38 03"),
        ("cvtsi2sd (%rax), %xmm0", "f2 0f 2a 00"),
        ("cvtsi2ss 8(%rax), %xmm1", "f3 0f 2a 48 08"),
        ("push (%rax)", "ff 30"),
        ("pop (%rax)", "8f 00"),
        ("call *(%rax)", "ff 10"),
        ("jmp *(%rax)", "ff 20"),
        ("sete (%rax)", "0f 94 00"),
        ("cmpxchg8b (%rax)", "0f c7 08"),
        ("lgdt (%rax)", "0f 01 10"),
        ("add $1, sym(%rip)", "83 05 00 00 00 00 01"),
    ] {
        let hex: Vec<String> = text_of("unsized-mem", &format!("{insn}\n"))
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(hex.join(" "), want, "{insn}");
    }
    for (mode, insn, want) in [
        (".code32", "inc (%eax)", "ff 00"),
        (".code32", "push (%eax)", "ff 30"),
        (".code32", "cmpxchg8b (%eax)", "0f c7 08"),
        (".code16", "inc (%bx)", "ff 07"),
        (".code16", "add $1, (%bx)", "83 07 01"),
        (".code16", "shl (%bx)", "d1 27"),
    ] {
        let hex: Vec<String> = text_of("unsized-mem-mode", &format!("{mode}\n{insn}\n.code64\n"))
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(hex.join(" "), want, "{mode} {insn}");
    }
}

/// The forms only 16- and 32-bit mode have, `enter`'s two immediates,
/// `bound`'s Intel operand order and `xlat`, in each mode; in 64-bit mode
/// the forms it lacks are errors.
#[test]
fn legacy_forms_and_enter_follow_the_mode() {
    for (mode, insn, want) in [
        (".code32", "aaa", "37"),
        (".code32", "daa", "27"),
        (".code32", "das", "2f"),
        (".code32", "aas", "3f"),
        (".code32", "aad", "d5 0a"),
        (".code32", "aam $16", "d4 10"),
        (".code32", "into", "ce"),
        (".code32", "salc", "d6"),
        (".code32", "arpl %ax, %bx", "63 c3"),
        (".code32", "bound %eax, 4(%ebx,%ecx,2)", "62 44 4b 04"),
        (".code32", "bound %ax, (%eax)", "66 62 00"),
        (".code16", "bound %eax, (%eax)", "67 66 62 00"),
        (".code32", "enter $0x1234, $3", "c8 34 12 03"),
        (".code32", "enterw $8, $0", "66 c8 08 00 00"),
        (".code16", "enterl $8, $0", "66 c8 08 00 00"),
        (".code64", "enter $8, $0", "c8 08 00 00"),
        (".code64", "enterw $8, $0", "66 c8 08 00 00"),
        (".code64", "rsm", "0f aa"),
        (".code64", "xlat", "d7"),
    ] {
        let hex: Vec<String> = text_of("legacy-forms", &format!("{mode}\n{insn}\n.code64\n"))
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(hex.join(" "), want, "{mode} {insn}");
    }
    let errors = assembly_errors(
        "linux-x64",
        "legacy.s",
        ".code64\naaa\nbound %eax, (%eax)\nsalc\n",
        &[],
    );
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert!(
        (errors.iter()).all(|e| e.contains("has no encoding in 64-bit mode")),
        "{errors:?}"
    );
}

/// The far-pointer loads take their width from the register, and `lds` /
/// `les` exist only outside long mode. A `66`
/// the 32-bit member under the same opcode goes without is the 16-bit
/// member's operand size, so 16-bit mode drops it (`crc32w`, `lgs`).
#[test]
fn far_pointer_loads_follow_the_mode() {
    for (mode, insn, want) in [
        (".code64", "lss (%eax), %eax", "67 0f b2 00"),
        (".code64", "lfs 8(%rax,%rbx,4), %rcx", "48 0f b4 4c 98 08"),
        (".code64", "lgs (%eax), %ax", "67 66 0f b5 00"),
        (".code32", "lgsl (%ebx), %ecx", "0f b5 0b"),
        (".code32", "lds (%eax), %eax", "c5 00"),
        (".code32", "les (%eax), %ax", "66 c4 00"),
        (".code16", "lss (%eax), %eax", "67 66 0f b2 00"),
        (".code16", "lgs (%eax), %ax", "67 0f b5 00"),
        (".code16", "lds (%bx), %si", "c5 37"),
        (".code16", "crc32w %ax, %ecx", "f2 0f 38 f1 c8"),
        (".code32", "crc32w %ax, %ecx", "66 f2 0f 38 f1 c8"),
    ] {
        let hex: Vec<String> = text_of("far-loads", &format!("{mode}\n{insn}\n.code64\n"))
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(hex.join(" "), want, "{mode} {insn}");
    }
    let errors = assembly_errors("linux-x64", "far.s", ".code64\nlds (%eax), %eax\n", &[]);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].contains("has no encoding in 64-bit mode"),
        "{errors:?}"
    );
}

/// The operand-size prefix outside long mode: the register of `vmread` and its group is 32-bit whatever the mode's
/// operand size, `crc32`'s operand size selects its source alone, an
/// extending move's destination is operand-sized, a `y` one included, and
/// the accumulator sign-extensions are sized by their implicit registers.
#[test]
fn operand_size_prefix_follows_what_it_selects() {
    for (mode, insn, want) in [
        (".code16", "vmread %eax, %ecx", "0f 78 c1"),
        (".code16", "vmwrite %eax, %ecx", "0f 79 c8"),
        (".code16", "rdpid %eax", "f3 0f c7 f8"),
        (".code16", "invept (%eax), %eax", "67 66 0f 38 80 00"),
        (".code16", "invpcid (%eax), %eax", "67 66 0f 38 82 00"),
        (".code32", "invpcid (%eax), %eax", "66 0f 38 82 00"),
        (".code64", "vmread %rax, %rcx", "0f 78 c1"),
        (".code16", "crc32l %eax, %ecx", "66 f2 0f 38 f1 c8"),
        (".code16", "crc32b %al, %ecx", "f2 0f 38 f0 c8"),
        (".code16", "crc32w %ax, %ecx", "f2 0f 38 f1 c8"),
        (".code32", "crc32b %al, %ecx", "f2 0f 38 f0 c8"),
        (".code16", "movswl (%eax), %ecx", "67 66 0f bf 08"),
        (".code16", "movzwl %ax, %ecx", "66 0f b7 c8"),
        (".code16", "movzbl %al, %ecx", "66 0f b6 c8"),
        (".code32", "movswl %ax, %ecx", "0f bf c8"),
        (".code16", "cwtl", "66 98"),
        (".code16", "cltd", "66 99"),
        (".code16", "cbtw", "98"),
        (".code16", "cwde", "66 98"),
        (".code32", "cbtw", "66 98"),
        (".code32", "cwtl", "98"),
        (".code64", "cltq", "48 98"),
        (".code64", "cqto", "48 99"),
        (".code64", "cwtd", "66 99"),
        (".code16", "cpuid", "0f a2"),
    ] {
        let hex: Vec<String> = text_of("opsize", &format!("{mode}\n{insn}\n.code64\n"))
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(hex.join(" "), want, "{mode} {insn}");
    }
}

/// The x87 set and the string operations: every x87 mnemonic at each memory
/// width and unsuffixed, its stack-register forms both ways and its
/// operand-free form, and the string operations unsuffixed and with their
/// operands, each with its encoding.
const X87_AND_STRING_FORMS: &[(&str, &str)] = &[
    ("fadds (%rax)", "d8 00"),
    ("faddl (%rax)", "dc 00"),
    ("fadd (%rax)", "d8 00"),
    ("fmuls (%rax)", "d8 08"),
    ("fmull (%rax)", "dc 08"),
    ("fmul (%rax)", "d8 08"),
    ("fcoms (%rax)", "d8 10"),
    ("fcoml (%rax)", "dc 10"),
    ("fcom (%rax)", "d8 10"),
    ("fcomps (%rax)", "d8 18"),
    ("fcompl (%rax)", "dc 18"),
    ("fcomp (%rax)", "d8 18"),
    ("fsubs (%rax)", "d8 20"),
    ("fsubl (%rax)", "dc 20"),
    ("fsub (%rax)", "d8 20"),
    ("fsubrs (%rax)", "d8 28"),
    ("fsubrl (%rax)", "dc 28"),
    ("fsubr (%rax)", "d8 28"),
    ("fdivs (%rax)", "d8 30"),
    ("fdivl (%rax)", "dc 30"),
    ("fdiv (%rax)", "d8 30"),
    ("fdivrs (%rax)", "d8 38"),
    ("fdivrl (%rax)", "dc 38"),
    ("fdivr (%rax)", "d8 38"),
    ("flds (%rax)", "d9 00"),
    ("fldl (%rax)", "dd 00"),
    ("fldt (%rax)", "db 28"),
    ("fld (%rax)", "d9 00"),
    ("fsts (%rax)", "d9 10"),
    ("fstl (%rax)", "dd 10"),
    ("fst (%rax)", "d9 10"),
    ("fstps (%rax)", "d9 18"),
    ("fstpl (%rax)", "dd 18"),
    ("fstpt (%rax)", "db 38"),
    ("fstp (%rax)", "d9 18"),
    ("fiadds (%rax)", "de 00"),
    ("fiaddl (%rax)", "da 00"),
    ("fiadd (%rax)", "de 00"),
    ("fimuls (%rax)", "de 08"),
    ("fimull (%rax)", "da 08"),
    ("fimul (%rax)", "de 08"),
    ("ficoms (%rax)", "de 10"),
    ("ficoml (%rax)", "da 10"),
    ("ficom (%rax)", "de 10"),
    ("ficomps (%rax)", "de 18"),
    ("ficompl (%rax)", "da 18"),
    ("ficomp (%rax)", "de 18"),
    ("fisubs (%rax)", "de 20"),
    ("fisubl (%rax)", "da 20"),
    ("fisub (%rax)", "de 20"),
    ("fisubrs (%rax)", "de 28"),
    ("fisubrl (%rax)", "da 28"),
    ("fisubr (%rax)", "de 28"),
    ("fidivs (%rax)", "de 30"),
    ("fidivl (%rax)", "da 30"),
    ("fidiv (%rax)", "de 30"),
    ("fidivrs (%rax)", "de 38"),
    ("fidivrl (%rax)", "da 38"),
    ("fidivr (%rax)", "de 38"),
    ("filds (%rax)", "df 00"),
    ("fildl (%rax)", "db 00"),
    ("fildll (%rax)", "df 28"),
    ("fildq (%rax)", "df 28"),
    ("fild (%rax)", "df 00"),
    ("fists (%rax)", "df 10"),
    ("fistl (%rax)", "db 10"),
    ("fist (%rax)", "df 10"),
    ("fistps (%rax)", "df 18"),
    ("fistpl (%rax)", "db 18"),
    ("fistpll (%rax)", "df 38"),
    ("fistpq (%rax)", "df 38"),
    ("fistp (%rax)", "df 18"),
    ("fisttps (%rax)", "df 08"),
    ("fisttpl (%rax)", "db 08"),
    ("fisttpll (%rax)", "dd 08"),
    ("fisttpq (%rax)", "dd 08"),
    ("fisttp (%rax)", "df 08"),
    ("fbld (%rax)", "df 20"),
    ("fbstp (%rax)", "df 30"),
    ("fldcw (%rax)", "d9 28"),
    ("fnstcw (%rax)", "d9 38"),
    ("fstcw (%rax)", "9b d9 38"),
    ("fldenv (%rax)", "d9 20"),
    ("fnstenv (%rax)", "d9 30"),
    ("fstenv (%rax)", "9b d9 30"),
    ("fnsave (%rax)", "dd 30"),
    ("fsave (%rax)", "9b dd 30"),
    ("frstor (%rax)", "dd 20"),
    ("fnstsw (%rax)", "dd 38"),
    ("fstsw (%rax)", "9b dd 38"),
    ("fnstsw %ax", "df e0"),
    ("fstsw %ax", "9b df e0"),
    ("fld (%r9)", "41 d9 01"),
    ("fldt 8(%r12,%r13,4)", "43 db 6c ac 08"),
    ("fistpll (%r8)", "41 df 38"),
    ("fstps 0x12345678(%rbx)", "d9 9b 78 56 34 12"),
    ("fadd %st(3), %st", "d8 c3"),
    ("fadd %st, %st(3)", "dc c3"),
    ("faddp %st, %st(3)", "de c3"),
    ("faddp", "de c1"),
    ("fadd %st(3)", "d8 c3"),
    ("fmul %st(3), %st", "d8 cb"),
    ("fmul %st, %st(3)", "dc cb"),
    ("fmulp %st, %st(3)", "de cb"),
    ("fmulp", "de c9"),
    ("fmul %st(3)", "d8 cb"),
    ("fsub %st(3), %st", "d8 e3"),
    ("fsub %st, %st(3)", "dc e3"),
    ("fsubp %st, %st(3)", "de e3"),
    ("fsubp", "de e1"),
    ("fsub %st(3)", "d8 e3"),
    ("fsubr %st(3), %st", "d8 eb"),
    ("fsubr %st, %st(3)", "dc eb"),
    ("fsubrp %st, %st(3)", "de eb"),
    ("fsubrp", "de e9"),
    ("fsubr %st(3)", "d8 eb"),
    ("fdiv %st(3), %st", "d8 f3"),
    ("fdiv %st, %st(3)", "dc f3"),
    ("fdivp %st, %st(3)", "de f3"),
    ("fdivp", "de f1"),
    ("fdiv %st(3)", "d8 f3"),
    ("fdivr %st(3), %st", "d8 fb"),
    ("fdivr %st, %st(3)", "dc fb"),
    ("fdivrp %st, %st(3)", "de fb"),
    ("fdivrp", "de f9"),
    ("fdivr %st(3)", "d8 fb"),
    ("fcom %st(3)", "d8 d3"),
    ("fcom", "d8 d1"),
    ("fcomp %st(3)", "d8 db"),
    ("fcomp", "d8 d9"),
    ("fucom %st(3)", "dd e3"),
    ("fucom", "dd e1"),
    ("fucomp %st(3)", "dd eb"),
    ("fucomp", "dd e9"),
    ("fcompp", "de d9"),
    ("fucompp", "da e9"),
    ("fcomi %st(3), %st", "db f3"),
    ("fcomi %st(3)", "db f3"),
    ("fcomip %st(3), %st", "df f3"),
    ("fcomip %st(3)", "df f3"),
    ("fucomi %st(3), %st", "db eb"),
    ("fucomi %st(3)", "db eb"),
    ("fucomip %st(3), %st", "df eb"),
    ("fucomip %st(3)", "df eb"),
    ("fcompi %st(3), %st", "df f3"),
    ("fcompi %st(3)", "df f3"),
    ("fucompi %st(3), %st", "df eb"),
    ("fucompi %st(3)", "df eb"),
    ("fld %st(3)", "d9 c3"),
    ("fst %st(3)", "dd d3"),
    ("fstp %st(3)", "dd db"),
    ("fxch %st(3)", "d9 cb"),
    ("ffree %st(3)", "dd c3"),
    ("ffreep %st(3)", "df c3"),
    ("fxch", "d9 c9"),
    ("fcmovb %st(3), %st", "da c3"),
    ("fcmove %st(3), %st", "da cb"),
    ("fcmovbe %st(3), %st", "da d3"),
    ("fcmovu %st(3), %st", "da db"),
    ("fcmovnb %st(3), %st", "db c3"),
    ("fcmovne %st(3), %st", "db cb"),
    ("fcmovnbe %st(3), %st", "db d3"),
    ("fcmovnu %st(3), %st", "db db"),
    ("fchs", "d9 e0"),
    ("fabs", "d9 e1"),
    ("ftst", "d9 e4"),
    ("fxam", "d9 e5"),
    ("fld1", "d9 e8"),
    ("fldl2t", "d9 e9"),
    ("fldl2e", "d9 ea"),
    ("fldpi", "d9 eb"),
    ("fldlg2", "d9 ec"),
    ("fldln2", "d9 ed"),
    ("fldz", "d9 ee"),
    ("f2xm1", "d9 f0"),
    ("fyl2x", "d9 f1"),
    ("fptan", "d9 f2"),
    ("fpatan", "d9 f3"),
    ("fxtract", "d9 f4"),
    ("fprem1", "d9 f5"),
    ("fdecstp", "d9 f6"),
    ("fincstp", "d9 f7"),
    ("fprem", "d9 f8"),
    ("fyl2xp1", "d9 f9"),
    ("fsqrt", "d9 fa"),
    ("fsincos", "d9 fb"),
    ("frndint", "d9 fc"),
    ("fscale", "d9 fd"),
    ("fsin", "d9 fe"),
    ("fcos", "d9 ff"),
    ("fnop", "d9 d0"),
    ("fnclex", "db e2"),
    ("fclex", "9b db e2"),
    ("fninit", "db e3"),
    ("finit", "9b db e3"),
    ("fwait", "9b"),
    ("wait", "9b"),
    ("movs (%rsi), (%rdi)", "a5"),
    ("movs %es:(%rdi), (%rsi)", "26 a5"),
    ("movsb (%rsi), (%rdi)", "a4"),
    ("lods (%rsi)", "ad"),
    ("lods (%rsi), %al", "ac"),
    ("lods (%rsi), %eax", "ad"),
    ("lodsq", "48 ad"),
    ("stos %al, (%rdi)", "aa"),
    ("stos %rax, %es:(%rdi)", "48 ab"),
    ("stos (%rdi)", "ab"),
    ("scas (%rdi), %al", "ae"),
    ("scas (%rdi)", "af"),
    ("cmps (%rdi), (%rsi)", "a7"),
    ("cmpsw (%rdi), (%rsi)", "66 a7"),
    ("ins (%dx), (%rdi)", "6d"),
    ("outs (%rsi), (%dx)", "6f"),
    ("rep movsb", "f3 a4"),
    ("rep stos %al, (%rdi)", "f3 aa"),
    ("movsl", "a5"),
];

/// Each statement of [`X87_AND_STRING_FORMS`] encodes to its bytes: the
/// statements are assembled in one unit, each read off its slice of `.text`.
#[test]
fn x87_and_string_forms_encode() {
    let src: String = (X87_AND_STRING_FORMS.iter())
        .map(|(insn, _)| format!("{insn}\n"))
        .collect();
    let text = text_of("x87-string-forms", &src);
    let mut at = 0;
    for (insn, bytes) in X87_AND_STRING_FORMS {
        let want: Vec<u8> = (bytes.split(' '))
            .map(|b| u8::from_str_radix(b, 16).expect("hex byte"))
            .collect();
        assert_eq!(text.get(at..at + want.len()), Some(&want[..]), "{insn}");
        at += want.len();
    }
    assert_eq!(at, text.len(), "bytes past the last statement");
}

/// A string operation's `rDI` operand is in the ES segment, which no prefix
/// overrides: `%es:` on it emits nothing, another segment is an error, and
/// the other operand's override is the prefix. Its memory operands share one
/// address size, valid in the mode.
#[test]
fn string_operation_operands_follow_the_segment_and_address_rules() {
    for (mode, insn, want) in [
        (".code64", "movsw %fs:(%rsi), %es:(%rdi)", "64 66 a5"),
        (".code64", "cmpsb %es:(%rdi), %fs:(%rsi)", "64 a6"),
        (".code64", "stosb %al, %es:(%rdi)", "aa"),
        (".code64", "lodsb %fs:(%rsi), %al", "64 ac"),
        (".code64", "rep movsl (%esi), (%edi)", "67 f3 a5"),
        (".code16", "rep movsl (%esi), (%edi)", "67 66 f3 a5"),
    ] {
        let hex: Vec<String> = text_of("string-ops", &format!("{mode}\n{insn}\n.code64\n"))
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(hex.join(" "), want, "{mode} {insn}");
    }
    let errors = assembly_errors(
        "linux-x64",
        "strings.s",
        concat!(
            ".code64\n",
            "stosb %al, %fs:(%rdi)\n",
            "scasb %fs:(%rdi), %al\n",
            "movsb (%rsi), %fs:(%rdi)\n",
            "cmpsb %fs:(%rdi), (%rsi)\n",
            ".code32\n",
            "movsb (%rsi), (%rdi)\n",
            "movsb (%esi), (%di)\n",
        ),
        &[],
    );
    assert_eq!(errors.len(), 6, "{errors:?}");
    assert!(
        errors[..4].iter().all(|e| e.contains("ES segment")),
        "{errors:?}"
    );
    assert!(errors[4].contains("address size 8"), "{errors:?}");
    assert!(errors[5].contains("differ in address size"), "{errors:?}");
}

/// An immediate where an AArch64 branch, `adr` or literal load takes its
/// target is the target's byte offset from the instruction, as `.` plus that
/// offset; a misaligned or out-of-range one is an error, and `adrp`, whose
/// operand is a page, takes none. `prfm` takes the literal targets too.
#[test]
fn a64_immediate_targets_are_offsets_from_the_instruction() {
    let src = concat!(
        "b #8\n",
        "bl #-8\n",
        "b.eq #8\n",
        "cbz x0, #-4\n",
        "tbnz w0, #3, #12\n",
        "adr x0, #8\n",
        "ldr x0, #8\n",
        "ldrsw x0, #12\n",
        "ldr q0, #32\n",
        "ldr x0, .+8\n",
        "prfm pldl1strm, #16\n",
        "prfm #5, #-4\n",
        "prfm pldl1keep, 1f\n",
        "1: nop\n",
    );
    let text = section64(
        &object_for("a64-imm-targets", src, "linux-aarch64"),
        ".text",
    );
    let words: Vec<u32> = (text.as_chunks::<4>().0.iter())
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    assert_eq!(
        words,
        [
            0x1400_0002,
            0x97FF_FFFE,
            0x5400_0040,
            0xB4FF_FFE0,
            0x3718_0060,
            0x1000_0040,
            0x5800_0040,
            0x9800_0060,
            0x9C00_0100,
            0x5800_0040,
            0xD800_0081,
            0xD8FF_FFE5,
            0xD800_0020,
            0xD503_201F,
        ]
    );
    let errors = assembly_errors(
        "linux-aarch64",
        "targets.s",
        "b #6\nldr x0, #6\nb.ne #0x100000\nadrp x0, #4096\n",
        &[],
    );
    assert_eq!(errors.len(), 4, "{errors:?}");
}

/// The blend and SHA-256 rounds instructions read `%xmm0` implicitly; AT&T
/// may write it as the first operand, which encodes as the two-operand form.
/// Another register there is an error.
#[test]
fn an_implicit_xmm0_may_be_written_out() {
    for (insn, want) in [
        ("blendvps %xmm0, %xmm1, %xmm2", "66 0f 38 14 d1"),
        ("blendvps %xmm1, %xmm2", "66 0f 38 14 d1"),
        ("blendvpd %xmm0, (%rax), %xmm3", "66 0f 38 15 18"),
        ("pblendvb %xmm0, %xmm9, %xmm10", "66 45 0f 38 10 d1"),
        ("sha256rnds2 %xmm0, %xmm1, %xmm2", "0f 38 cb d1"),
    ] {
        let hex: Vec<String> = text_of("implicit-xmm0", &format!("{insn}\n"))
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(hex.join(" "), want, "{insn}");
    }
    let errors = assembly_errors("linux-x64", "xmm0.s", "blendvps %xmm1, %xmm2, %xmm3\n", &[]);
    assert_eq!(errors.len(), 1, "{errors:?}");
}

/// `xbegin` names its abort handler as a relative target (`C7 F8` and a
/// rel32, or rel16 in 16-bit mode), and `xabort` / `hreset` are `/digit`
/// rows with a fixed ModRM byte; a C function's `xbegin` reaches a label in
/// its own asm statement.
#[test]
fn transaction_and_history_reset_forms_assemble() {
    for (insn, want) in [
        ("xbegin 1f\nnop\n1: xend", "c7 f8 01 00 00 00 90 0f 01 d5"),
        ("xabort $5", "c6 f8 05"),
        ("hreset $1", "f3 0f 3a f0 c0 01"),
        (".code16\nxbegin 1f\n1:\n.code64", "c7 f8 00 00"),
    ] {
        let hex: Vec<String> = text_of("rtm-forms", &format!("{insn}\n"))
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(hex.join(" "), want, "{insn}");
    }
    let obj = object_of_c(
        "rtm-c",
        "int f(void) { int r = 0; __asm__ volatile(\"xbegin 1f\\n\\tmovl $1, %0\\n\\txend\\n1:\" : \"+a\"(r)); return r; }\n",
    );
    let text = section64(&obj, ".text");
    let at = (text.windows(2).position(|w| w == [0xC7, 0xF8])).expect("xbegin in f");
    // The handler follows `movl $1, %eax` (5 bytes) and `xend` (3).
    assert_eq!(text[at + 2..at + 6], 8i32.to_le_bytes());
}

/// Assemble `src` for x86_64 and return its `.text`.
fn text_of(name: &str, src: &str) -> Vec<u8> {
    section64(&object_of(name, src), ".text")
}

/// Assemble `src` for x86_64 and return the object bytes.
fn object_of(name: &str, src: &str) -> Vec<u8> {
    object_for(name, src, "linux-x64")
}

/// Compile the C source `src` for x86_64 and return the object bytes.
fn object_of_c(name: &str, src: &str) -> Vec<u8> {
    let d = dir(name);
    write(&d, "u.c", src);
    run_ok(&d, &["-q", "-c", "--target=linux-x64", "u.c", "-o", "u.o"]);
    std::fs::read(d.join("u.o")).expect("object")
}

/// A linkage-only asm statement can name a label or an alias defined in
/// another statement, or declare a symbol the object leaves undefined.
#[test]
fn file_scope_globals_bind_across_asm_statements() {
    let asm = object_of(
        "global-unit",
        ".globl packet, missing\n.global other\n.data\npacket: .byte 7\n.set other, packet\n",
    );
    let c = object_of_c(
        "global-split",
        "__asm__(\".globl packet, missing\\n.global other\");\n\
         __asm__(\".data\\npacket: .byte 7\\n.set other, packet\");\n",
    );
    for object in [asm, c] {
        let entries = sym_bindings(&object);
        for name in ["packet", "other", "missing"] {
            let mut matching = entries.iter().filter(|(n, _, _)| n == name);
            let (_, binding, index) = matching
                .next()
                .unwrap_or_else(|| panic!("{name}: {entries:?}"));
            assert_eq!(*binding, 1, "{name}: {entries:?}");
            assert_eq!(*index == 0, name == "missing", "{name}: {entries:?}");
            assert!(matching.next().is_none(), "{name}: {entries:?}");
        }
    }
}

#[test]
fn file_scope_global_binds_a_label_in_either_order() {
    let def = "__asm__(\".data\\nitem: .long 42\");";
    for decl in [
        "__asm__(\".globl item\");",
        "__asm__(\".data\\n.globl item\");",
    ] {
        for src in [format!("{decl}\n{def}"), format!("{def}\n{decl}")] {
            let entries = sym_bindings(&object_of_c("global-order", &src));
            assert!(
                entries
                    .iter()
                    .any(|(name, bind, section)| name == "item" && *bind == 1 && *section != 0),
                "{src}: {entries:?}"
            );
        }
    }
}

/// Assemble `src` for `target` and return the object bytes.
fn object_for(name: &str, src: &str, target: &str) -> Vec<u8> {
    let d = dir(name);
    write(&d, "b.s", src);
    let t = format!("--target={target}");
    run_ok(&d, &["-q", "-c", &t, "b.s", "-o", "b.o"]);
    std::fs::read(d.join("b.o")).expect("object")
}

/// `(offset, type, symbol name, addend)` of every `.rela.text` entry.
fn text_relocs(name: &str, src: &str) -> Vec<(u64, u32, String, i64)> {
    named_relocs(&object_of(name, src), ".rela.text")
}

/// `(offset, type, symbol name, addend)` of every entry of the named RELA
/// section of an ELF64 object.
fn named_relocs(bytes: &[u8], want: &str) -> Vec<(u64, u32, String, i64)> {
    let u16at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let shoff = u64at(0x28) as usize;
    let shentsize = u16at(0x3a);
    let shnum = u16at(0x3c);
    // The symbol table the RELA section indexes, with its string table.
    let (symtab, stroff) = (0..shnum)
        .map(|i| shoff + i * shentsize)
        .find(|&sh| u32at(sh + 4) == 2)
        .map(|sh| {
            let strsh = shoff + u32at(sh + 0x28) * shentsize;
            (u64at(sh + 0x18) as usize, u64at(strsh + 0x18) as usize)
        })
        .expect(".symtab");
    let shstrndx = u16at(0x3e);
    let strtab = u64at(shoff + shstrndx * shentsize + 0x18) as usize;
    let str_at = |base: usize, off: usize| {
        let n = base + off;
        let end = bytes[n..].iter().position(|&b| b == 0).unwrap();
        String::from_utf8(bytes[n..n + end].to_vec()).unwrap()
    };
    // A section symbol carries no name of its own; readers take the
    // section's, so name it that way here too.
    let sym_name = |i: usize| {
        let sym = symtab + i * 24;
        if u32at(sym) == 0 {
            let sh = shoff + u16at(sym + 6) * shentsize;
            return str_at(strtab, u32at(sh));
        }
        str_at(stroff, u32at(sym))
    };
    let named = (0..shnum)
        .map(|i| shoff + i * shentsize)
        .find(|&sh| str_at(strtab, u32at(sh)) == want);
    let Some(sh) = named else {
        return Vec::new();
    };
    let (off, size) = (u64at(sh + 0x18) as usize, u64at(sh + 0x20) as usize);
    (0..size)
        .step_by(24)
        .map(|e| {
            let r = off + e;
            let info = u64at(r + 8);
            (
                u64at(r),
                (info & 0xffff_ffff) as u32,
                sym_name((info >> 32) as usize),
                u64at(r + 16) as i64,
            )
        })
        .collect()
}

/// A direct branch takes `R_X86_64_PLT32` only where the link may bind it
/// through a PLT slot -- a named function symbol. A target the assembler
/// reduces to a section symbol takes `R_X86_64_PC32`.
#[test]
fn a_branch_against_a_section_symbol_takes_pc32() {
    const PC32: u32 = 2;
    const PLT32: u32 = 4;
    assert_eq!(
        text_relocs(
            "reloc-xsec",
            "\t.text\nf:\n\tjmp o\n\t.section .other,\"ax\"\no:\n\tnop\n",
        ),
        [(1, PC32, String::from(".other"), -4)],
    );
    // A local label of a third section reduces the same way, and a `call`
    // to one does too: the reduction, not the mnemonic, picks the type.
    assert_eq!(
        text_relocs(
            "reloc-xsec-call",
            "\t.text\nf:\n\tcall o\n\t.section .other,\"ax\"\no:\n\tnop\n",
        ),
        [(1, PC32, String::from(".other"), -4)],
    );
    // An undefined named symbol keeps PLT32.
    assert_eq!(
        text_relocs("reloc-undef", "\t.text\nf:\n\tjmp undef\n"),
        [(1, PLT32, String::from("undef"), -4)],
    );
    // A `call` to a same-section global keeps PLT32; the relaxable `jmp`
    // to the same target resolves in place.
    assert_eq!(
        text_relocs(
            "reloc-glob-call",
            "\t.text\n\t.globl g\nf:\n\tcall g\n\tnop\ng:\n\tnop\n",
        ),
        [(1, PLT32, String::from("g"), -4)],
    );
    assert_eq!(
        text_relocs(
            "reloc-glob",
            "\t.text\n\t.globl g\nf:\n\tjmp g\n\tnop\ng:\n\tnop\n",
        ),
        [],
    );
}

/// `rel8` reaches a displacement in `-128..=127` measured from the end of
/// the short form, and nothing wider.
#[test]
fn short_branches_take_the_rel8_displacement_range() {
    // Backward: 126 bytes of filler puts the target 128 back from the end
    // of a two-byte branch; 127 puts it 129 back, which needs the long form.
    let t = text_of("relax-b128", "\t.text\nt:\n\t.fill 126,1,0x90\n\tjne t\n");
    assert_eq!(&t[126..], [0x75, 0x80], "jne at -128");
    let t = text_of("relax-b129", "\t.text\nt:\n\t.fill 127,1,0x90\n\tjne t\n");
    assert_eq!(
        &t[127..],
        [0x0f, 0x85, 0x7b, 0xff, 0xff, 0xff],
        "jne at -129"
    );
    let t = text_of("relax-jb128", "\t.text\nt:\n\t.fill 126,1,0x90\n\tjmp t\n");
    assert_eq!(&t[126..], [0xeb, 0x80], "jmp at -128");
    let t = text_of("relax-jb129", "\t.text\nt:\n\t.fill 127,1,0x90\n\tjmp t\n");
    assert_eq!(&t[127..], [0xe9, 0x7c, 0xff, 0xff, 0xff], "jmp at -129");
    // Forward: the filler count is the displacement itself.
    let t = text_of("relax-f127", "\t.text\n\tjne t\n\t.fill 127,1,0x90\nt:\n");
    assert_eq!(&t[..2], [0x75, 0x7f], "jne at +127");
    let t = text_of("relax-f128", "\t.text\n\tjne t\n\t.fill 128,1,0x90\nt:\n");
    assert_eq!(&t[..6], [0x0f, 0x85, 0x80, 0, 0, 0], "jne at +128");
    let t = text_of("relax-j127", "\t.text\n\tjmp t\n\t.fill 127,1,0x90\nt:\n");
    assert_eq!(&t[..2], [0xeb, 0x7f], "jmp at +127");
    let t = text_of("relax-j128", "\t.text\n\tjmp t\n\t.fill 128,1,0x90\nt:\n");
    assert_eq!(&t[..5], [0xe9, 0x80, 0, 0, 0], "jmp at +128");
}

/// Shortening one branch brings another into range, so each form is settled
/// against a layout that already accounts for the other: the outer `jmp`
/// reaches +127 only once the inner one is two bytes rather than five.
#[test]
fn branch_forms_settle_against_each_other() {
    let t = text_of(
        "relax-iter",
        "\t.text\na:\n\tjmp e\n\t.fill 124,1,0x90\nb:\n\tjmp b\n\t.fill 1,1,0x90\ne:\n\tnop\n",
    );
    assert_eq!(&t[..2], [0xeb, 0x7f], "outer jmp at +127");
    assert_eq!(&t[126..128], [0xeb, 0xfe], "inner jmp to itself");
    assert_eq!(t.len(), 130, "2 + 124 + 2 + 1 + 1 with both short");
}

/// A `.org` between a branch and its target absorbs what the branch saves,
/// so the short form does not reach even though it does in the layout the
/// long form produces. The long form holds: a form is taken only when it
/// reaches in the layout that choice produces.
#[test]
fn a_branch_an_org_pushes_out_of_range_keeps_the_long_form() {
    let t = text_of(
        "relax-org",
        "\t.text\nf:\n\tjmp 1f\n\t.org 0x84\n1:\n\tnop\n",
    );
    assert_eq!(&t[..5], [0xe9, 0x7f, 0, 0, 0], "long form across `.org`");
    assert_eq!(t.len(), 0x85, "the `.org` target is unmoved");
}

/// Only a reference the assembler resolves in place may take the short
/// form: a weak name, a name in another section, and an undefined name all
/// keep a relocation, which the link fills at the long form's width. A
/// same-section global is not among them -- the link cannot rebind it away
/// from the definition here, so the branch relaxes.
#[test]
fn a_relocated_branch_keeps_the_long_form() {
    let t = text_of(
        "relax-weak",
        "\t.text\n\t.weak w\nf:\n\tjmp w\n\tnop\nw:\n\tnop\n",
    );
    assert_eq!(&t[..5], [0xe9, 0, 0, 0, 0], "weak target");
    let t = text_of("relax-ext", "\t.text\nf:\n\tjmp undef\n");
    assert_eq!(&t[..5], [0xe9, 0, 0, 0, 0], "undefined target");
    let t = text_of(
        "relax-xsec",
        "\t.text\nf:\n\tjmp o\n\t.section .other,\"ax\"\no:\n\tnop\n",
    );
    assert_eq!(&t[..5], [0xe9, 0, 0, 0, 0], "target in another section");
    // A global definition in the same section relaxes to `eb 01` here, while
    // the non-relaxable `call` to the same target keeps rel32 and its
    // relocation.
    let t = text_of(
        "relax-glob",
        "\t.text\n\t.globl g\nf:\n\tjmp g\n\tnop\ng:\n\tnop\n",
    );
    assert_eq!(&t[..2], [0xeb, 0x01], "global target in this section");
    let t = text_of(
        "relax-glob-call",
        "\t.text\n\t.globl g\nf:\n\tcall g\n\tnop\ng:\n\tnop\n",
    );
    assert_eq!(&t[..5], [0xe8, 0, 0, 0, 0], "call to a same-section global");
}

/// The same binding rule inside a function-body template: an in-stream
/// definition satisfies a `jmp` / `jcc` only when the link cannot rebind it.
/// The stream this template pastes keeps the rel32 form and
/// `R_X86_64_PLT32 wk - 4`, and resolves a `.globl`-declared target against
/// its definition.
#[test]
fn a_template_branch_to_a_weak_label_keeps_its_relocation() {
    const PLT32: u32 = 4;
    let bytes = object_of_c(
        "tmpl-weak-branch",
        "int f(int x) {\n\
         __asm__ volatile(\"jmp wk\\n\\tnop\\n.weak wk\\nwk:\\n\\tnop\");\n\
         __asm__ volatile(\"jmp gl\\n\\t.globl gl\\ngl:\\n\\tnop\");\n\
         return x;\n}\n",
    );
    let relocs = named_relocs(&bytes, ".rela.text");
    let wk: Vec<_> = relocs.iter().filter(|(_, _, n, _)| n == "wk").collect();
    let t = section64(&bytes, ".text");
    assert_eq!(wk.len(), 1, "one branch row: {relocs:?}");
    let &(off, rtype, _, addend) = wk[0];
    assert_eq!((rtype, addend), (PLT32, -4));
    assert_eq!(t[off as usize - 1], 0xe9, "rel32 jmp under the reloc");
    assert_eq!(&t[off as usize..off as usize + 4], [0, 0, 0, 0]);
    assert!(
        !relocs.iter().any(|(_, _, n, _)| n == "gl"),
        "a global definition resolves in place: {relocs:?}"
    );
}

/// A template branch to a label of its own stream settles on the rel8 form
/// where the layout reaches, as the section path settles one: `eb 01` over
/// the nop and `75 fc` back over the `inc`, while the branch over the
/// 130-byte `.skip` holds the rel32 form; nothing here relocates.
#[test]
fn a_template_stream_branch_takes_the_short_form() {
    let bytes = object_of_c(
        "tmpl-branch-relax",
        "int f(void) {\n\
         __asm__ volatile(\"jmp 1f\\n\\tnop\\n1:\\n\\tinc %eax\\n\\tjne 1b\\n\\t\" \
         \"jmp 2f\\n\\t.skip 130\\n2:\\n\\tnop\" ::: \"eax\", \"cc\");\n\
         return 0;\n}\n",
    );
    let t = section64(&bytes, ".text");
    let seq = [
        0xeb, 0x01, 0x90, 0xff, 0xc0, 0x75, 0xfc, 0xe9, 0x82, 0x00, 0x00, 0x00,
    ];
    assert!(t.windows(seq.len()).any(|w| w == seq), "{t:x?}");
    assert!(
        named_relocs(&bytes, ".rela.text").is_empty(),
        "no relocation rows"
    );
}

/// A branch relaxes across `.align` and a label-valued `.skip`, whose
/// padding absorbs the branch's own width. The bytes depend on the
/// function's base keeping the 64-byte modulus the padding is measured
/// against.
#[test]
fn a_branch_over_alignment_padding_assembles() {
    let src = "\t.text\n\t.skip 32, 0x90\n\t.globl f\nf:\n\tpush %rbp\n\tmov %rsp, %rbp\n\
               \tmovl $5, %ecx\n\tcall 1f\n\tjmp 5f\n\t.align 64, 0xcc\n\
               \t.skip 32 - (.Lret1 - 1f), 0xcc\n1:\tcall 2f\n.Lret1:\tjmp thunk\n\
               \t.align 64, 0xcc\n\t.skip 32 - 18, 0xcc\n2:\tmovl $5, %eax\n\
               3:\tjmp 4f\n\tnop\n4:\tsub $1, %eax\n\tjnz 3b\n\tsub $1, %ecx\n\tjnz 1b\n\
               .Lret2:\tjmp thunk\n5:\tlfence\n\tpop %rbp\n\tjmp thunk\n";
    let t = text_of("relax-bhb", src);
    // The `jmp 5f` at 0x2e reaches 0xa5 in the short form; the following
    // `.align 64` absorbs the three bytes, so every later offset stands.
    assert_eq!(&t[0x2e..0x30], [0xeb, 0x75], "jmp 5f");
    assert_eq!(&t[0x29..0x2e], [0xe8, 0x2d, 0, 0, 0], "call 1f");
    assert_eq!(&t[0x5b..0x60], [0xe8, 0x2e, 0, 0, 0], "1: call 2f");
    assert_eq!(&t[0x8e..0x93], [0xb8, 0x05, 0, 0, 0], "2: movl $5, %eax");
    assert_eq!(&t[0xa5..0xa8], [0x0f, 0xae, 0xe8], "5: lfence");
}

/// A branch to a `.set name, symbol` alias takes the location and the
/// binding of the name the chain ends at. An alias of a local label of the
/// branch's own section resolves at assembly time and takes the short form,
/// and one of a label of another section reduces to that section's symbol.
/// An alias of a name the unit binds global relaxes, as a direct reference
/// to that name does.
#[test]
fn a_branch_to_a_set_alias_follows_the_chain() {
    let src = "\t.text\nf:\n\tjmp a\n\tnop\nt:\n\tnop\n\t.set a, t\n";
    assert_eq!(text_of("alias-local", src), [0xeb, 0x01, 0x90, 0x90]);
    assert_eq!(text_relocs("alias-local-rel", src), []);
    // A chain of assignments resolves the same way.
    let src = "\t.text\nf:\n\tjmp a\n\tnop\nt:\n\tnop\n\t.set a, b\n\t.set b, t\n";
    assert_eq!(text_of("alias-chain", src), [0xeb, 0x01, 0x90, 0x90]);
    assert_eq!(text_relocs("alias-chain-rel", src), []);
    // An alias of a label of another section reduces to that section.
    let src = "\t.text\nf:\n\tjmp ya\n\t.set ya, o\n\t.section .other,\"ax\"\no:\n\tnop\n";
    assert_eq!(&text_of("alias-xsec", src)[..5], [0xe9, 0, 0, 0, 0]);
    assert_eq!(
        text_relocs("alias-xsec-rel", src),
        [(1, 2, String::from(".other"), -4)],
    );
    // An alias of a same-section global relaxes, as a direct reference to
    // that name does: `eb 01` with no relocation.
    let src = "\t.text\n\t.globl g\nf:\n\tjmp ga\n\tnop\ng:\n\tnop\n\t.set ga, g\n";
    assert_eq!(&text_of("alias-glob", src)[..2], [0xeb, 0x01]);
    assert_eq!(text_relocs("alias-glob-rel", src), []);
}

/// A data field naming a `.set name, symbol` alias relocates against the
/// name the source wrote, on both targets: the chain supplies the value, not
/// the symbol the relocation names. An export table holding one entry per
/// name, read back by matching each entry's label suffix against the name
/// its relocation targets, rejects an entry reduced to the aliased name.
#[test]
fn a_data_reference_to_a_set_alias_names_the_written_symbol() {
    const X86_64: u32 = 1;
    const A64_ABS64: u32 = 257;
    let src = concat!(
        "\t.text\n\t.globl memcpy\nmemcpy:\n\tnop\n",
        "\t.globl __memcpy\n\t.set __memcpy, memcpy\n",
        "\t.section \"exp\",\"a\"\n\t.quad __memcpy\n\t.quad memcpy\n"
    );
    for (target, kind) in [("linux-x64", X86_64), ("linux-aarch64", A64_ABS64)] {
        let o = object_for(&format!("alias-data-{target}"), src, target);
        assert_eq!(
            named_relocs(&o, ".relaexp"),
            [
                (0, kind, String::from("__memcpy"), 0),
                (8, kind, String::from("memcpy"), 0),
            ],
            "{target}"
        );
    }
    // A branch still resolves through the chain: the alias of a local label
    // of the branch's own section needs no relocation on either target.
    let src = "\t.text\nf:\n\tjmp a\n\tnop\nt:\n\tnop\n\t.set a, t\n";
    assert_eq!(
        text_of("alias-data-branch-x64", src),
        [0xeb, 0x01, 0x90, 0x90]
    );
    assert_eq!(text_relocs("alias-data-branch-x64-rel", src), []);
    let src = "\t.text\nf:\n\tb a\n\tnop\nt:\n\tnop\n\t.set a, t\n";
    let o = object_for("alias-data-branch-a64", src, "linux-aarch64");
    assert_eq!(&section64(&o, ".text")[..4], [0x02, 0x00, 0x00, 0x14]);
    assert_eq!(named_relocs(&o, ".rela.text"), []);
}

/// A `.set` alias takes the binding the unit gave the name it assigns: local
/// unless a `.globl` or a `.weak` of the unit declared it. The three
/// positions the assignment holds -- a `.s` unit, file-scope asm, and a
/// function body's code stream -- share the rule, and every local entry
/// precedes the rest, as ELF requires of `sh_info`.
#[test]
fn a_set_alias_binds_as_the_unit_declared_the_name() {
    const LOCAL: u8 = 0;
    const GLOBAL: u8 = 1;
    const WEAK: u8 = 2;
    const BODY: &str = "\t.globl g\ng:\n\tnop\nt:\n\tnop\n\
                        \t.set la, t\n\t.set ga, g\n\
                        \t.globl ega\n\t.set ega, g\n\
                        \t.weak wa\n\t.set wa, t\n\t.set chain, la\n";
    const WANT: [(&str, u8); 6] = [
        ("la", LOCAL),
        ("ga", LOCAL),
        ("chain", LOCAL),
        ("g", GLOBAL),
        ("ega", GLOBAL),
        ("wa", WEAK),
    ];
    let body_c = BODY.replace('\n', "\\n").replace('\t', "\\t");
    let objects = [
        (
            "set-bind-s",
            object_of("set-bind-s", &format!("\t.text\n{BODY}")),
        ),
        (
            "set-bind-file",
            object_of_c(
                "set-bind-file",
                &format!("__asm__(\".text\\n{body_c}\");\n"),
            ),
        ),
        (
            "set-bind-body",
            object_of_c(
                "set-bind-body",
                &format!("void f(void) {{ __asm__ volatile(\"{body_c}\"); }}\n"),
            ),
        ),
    ];
    for (name, bytes) in &objects {
        let syms = sym_bindings(bytes);
        for (n, bind) in WANT {
            let got = syms.iter().find(|s| s.0 == n);
            assert!(
                got.is_some_and(|s| s.1 == bind),
                "{name}: `{n}` in {syms:?}"
            );
        }
        let first_nonlocal = syms.iter().position(|s| s.1 != LOCAL).unwrap_or(syms.len());
        assert!(
            syms[first_nonlocal..].iter().all(|s| s.1 != LOCAL),
            "{name}: a local entry follows a global one: {syms:?}"
        );
    }
}

/// A `.set` alias whose chain ends at a name the unit does not define emits
/// no symbol of its own: the alias drops out, every reference resolves
/// against the chain's end, and the end takes an undefined global entry
/// whether or not anything references it. A `.globl` on the alias
/// changes none of that.
#[test]
fn a_set_alias_of_an_undefined_name_resolves_against_the_name() {
    const GLOBAL: u8 = 1;
    const SHN_UNDEF: u16 = 0;
    const PLT32: u32 = 4;
    const ABS64: u32 = 1;
    let find = |syms: &[(String, u8, u16)], n: &str| syms.iter().find(|s| s.0 == n).cloned();
    // Unreferenced: the alias vanishes and the end surfaces undefined.
    let bytes = object_of("set-undef", "\t.text\n\t.set x, ext\n");
    let syms = sym_bindings(&bytes);
    assert_eq!(find(&syms, "x"), None, "{syms:?}");
    assert_eq!(
        find(&syms, "ext"),
        Some((String::from("ext"), GLOBAL, SHN_UNDEF)),
        "{syms:?}"
    );
    // A branch through the alias, also via a chain and under `.globl`,
    // relocates against the end.
    for (name, src) in [
        ("set-undef-call", "\t.text\n\t.set x, ext\n\tcall x\n"),
        (
            "set-undef-chain",
            "\t.text\n\t.set a, b\n\t.set b, ext\n\tcall a\n",
        ),
        (
            "set-undef-globl",
            "\t.text\n\t.globl x\n\t.set x, ext\n\tcall x\n",
        ),
    ] {
        let bytes = object_of(name, src);
        let syms = sym_bindings(&bytes);
        assert_eq!(find(&syms, "x"), None, "{name}: {syms:?}");
        assert_eq!(find(&syms, "a"), None, "{name}: {syms:?}");
        assert_eq!(find(&syms, "b"), None, "{name}: {syms:?}");
        assert_eq!(
            named_relocs(&bytes, ".rela.text"),
            [(1, PLT32, String::from("ext"), -4)],
            "{name}"
        );
    }
    // A data field through the alias relocates against the end too.
    let bytes = object_of("set-undef-data", "\t.set x, ext\n\t.data\n\t.quad x\n");
    assert_eq!(
        named_relocs(&bytes, ".rela.data"),
        [(0, ABS64, String::from("ext"), 0)],
    );
}

/// `.set name, sym + k` assigns the symbol at an offset. Where the unit's
/// layout does not place `sym`, the name is an alias with an addend: it
/// takes no symbol and every reference lands on `sym`, the offset folded
/// into the addend. `.text: .set x, ext+8; call x; jmp x` assembles to
/// `e8 00 00 00 00 e9 00 00 00 00` with `PLT32 ext + 4` at 0x1 and 0x6, and
/// `.set x, ext+8; .data; .quad x; .long x` to `64 ext + 8` at 0 and
/// `32 ext + 8` at 8. An alias of a name the unit defines takes its
/// place at the offset, keeping the target's type and size: `d+8` value 8
/// size 16 OBJECT and `f+1` value 1 size 1 FUNC.
#[test]
fn a_set_alias_of_a_symbol_at_an_offset_carries_the_addend() {
    const OBJECT_GLOBAL: u8 = 0x11;
    const FUNC_GLOBAL: u8 = 0x12;
    const GLOBAL: u8 = 1;
    const SHN_UNDEF: u16 = 0;
    const PLT32: u32 = 4;
    const ABS64: u32 = 1;
    const ABS32: u32 = 10;
    // An undefined end: no symbol for the alias, the offset in the addend.
    let src = "\t.text\n\t.set x, ext+8\n\tcall x\n\tjmp x\n";
    assert_eq!(
        text_of("set-off-call", src),
        [0xe8, 0, 0, 0, 0, 0xe9, 0, 0, 0, 0]
    );
    let bytes = object_of("set-off-undef", src);
    let syms = sym_bindings(&bytes);
    assert_eq!(syms.iter().find(|s| s.0 == "x"), None, "{syms:?}");
    assert_eq!(
        syms.iter().find(|s| s.0 == "ext"),
        Some(&(String::from("ext"), GLOBAL, SHN_UNDEF)),
        "{syms:?}"
    );
    assert_eq!(
        named_relocs(&bytes, ".rela.text"),
        [
            (1, PLT32, String::from("ext"), 4),
            (6, PLT32, String::from("ext"), 4),
        ],
    );
    let bytes = object_of(
        "set-off-data",
        "\t.set x, ext+8\n\t.data\n\t.quad x\n\t.long x\n",
    );
    assert_eq!(
        named_relocs(&bytes, ".rela.data"),
        [
            (0, ABS64, String::from("ext"), 8),
            (8, ABS32, String::from("ext"), 8),
        ],
    );
    // Offsets accumulate along a chain of assignments.
    let bytes = object_of(
        "set-off-chain",
        "\t.text\n\t.set a, b+2\n\t.set b, ext+8\n\t.quad a\n",
    );
    assert_eq!(
        named_relocs(&bytes, ".rela.text"),
        [(0, ABS64, String::from("ext"), 10)],
    );
    // A defined end: the name takes its target's place at the offset.
    let bytes = object_of_c(
        "set-off-defined",
        "int d[4] = {1,2,3,4};\nvoid f(void) {}\n\
         __asm__(\".globl ad\\n.set ad, d+8\\n.globl af\\n.set af, f+1\\n\");\n",
    );
    let syms = sym_table(&bytes);
    let of = |n: &str| syms.iter().find(|s| s.0 == n).cloned().unwrap();
    let (_, d_info, d_shndx, d_val, d_size) = of("d");
    let (_, f_info, f_shndx, f_val, f_size) = of("f");
    assert_eq!((d_info, d_size, f_info), (OBJECT_GLOBAL, 16, FUNC_GLOBAL));
    assert_eq!(
        of("ad"),
        (
            String::from("ad"),
            OBJECT_GLOBAL,
            d_shndx,
            d_val + 8,
            d_size
        )
    );
    assert_eq!(
        of("af"),
        (String::from("af"), FUNC_GLOBAL, f_shndx, f_val + 1, f_size)
    );
}

/// A `.set` alias whose chain ends at a definition of this unit takes that
/// definition's section, value, type and size, through whichever channel
/// defines the name. As `(value, size, type, bind)`: `(0, 4, OBJECT, LOCAL)`
/// for an alias of a `.data` object, `(0, 4, TLS, LOCAL)` for one of a
/// `.tdata` object, `(1, 0, NOTYPE, LOCAL)` for one of a code-stream label
/// at `.text+1`, and `(0, 3, FUNC, GLOBAL)` for a `.globl` alias of a 3-byte
/// function.
#[test]
fn a_set_alias_of_a_defined_name_takes_its_place() {
    const NOTYPE_LOCAL: u8 = 0x00;
    const OBJECT_LOCAL: u8 = 0x01;
    const TLS_LOCAL: u8 = 0x06;
    const OBJECT_GLOBAL: u8 = 0x11;
    const FUNC_GLOBAL: u8 = 0x12;
    const ABS64: u32 = 1;
    // `(st_info, st_shndx, st_value, st_size)` of a named entry.
    let place = |bytes: &[u8], n: &str| {
        sym_table(bytes)
            .into_iter()
            .find(|s| s.0 == n)
            .map(|(_, info, shndx, val, size)| (info, shndx, val, size))
    };
    let at = |bytes: &[u8], n: &str, info: u8| {
        let (_, shndx, val, size) = place(bytes, n).unwrap_or_else(|| panic!("no `{n}` entry"));
        (info, shndx, val, size)
    };
    // Assembled directly: an alias of a data object, a chain through it,
    // and a `.globl` alias of a function.
    let bytes = object_of(
        "set-defined-s",
        "\t.text\n\t.globl g\n\t.type g, @function\ng:\n\tret\n\t.size g, .-g\n\
         \t.data\n\t.globl d\n\t.type d, @object\n\t.size d, 4\nd:\n\t.long 5\n\
         \t.set alias_d, d\n\t.globl alias_g\n\t.set alias_g, g\n\t.set chain, alias_d\n",
    );
    let d = at(&bytes, "d", OBJECT_GLOBAL);
    let g = at(&bytes, "g", FUNC_GLOBAL);
    assert_eq!((d.2, d.3, g.2, g.3), (0, 4, 0, 1));
    assert_eq!(
        place(&bytes, "alias_d"),
        Some((OBJECT_LOCAL, d.1, d.2, d.3))
    );
    assert_eq!(place(&bytes, "chain"), Some((OBJECT_LOCAL, d.1, d.2, d.3)));
    assert_eq!(place(&bytes, "alias_g"), Some((FUNC_GLOBAL, g.1, g.2, g.3)));
    // The same assignments in a C unit's file-scope asm. A target that is
    // neither an inline-asm section label nor a function body reaches the
    // writer through another channel: a data or thread-local object, or a
    // label an inline-asm template defined in the main code stream.
    let bytes = object_of_c(
        "set-defined-c",
        "int d = 5;\n_Thread_local int t = 3;\n\
         void f(void) { __asm__ volatile(\"nop\\n mylbl:\\n nop\\n\"); }\n\
         __asm__(\".set ad, d\\n.set chain, ad\\n.set at, t\\n.set al, mylbl\\n\
         .globl af\\n.set af, f\\n\");\n",
    );
    let d = at(&bytes, "d", OBJECT_GLOBAL);
    let t = at(&bytes, "t", TLS_LOCAL | 0x10);
    let lbl = at(&bytes, "mylbl", NOTYPE_LOCAL);
    let f = at(&bytes, "f", FUNC_GLOBAL);
    assert_eq!((d.3, t.3, lbl.2), (4, 4, 1));
    assert_eq!(place(&bytes, "ad"), Some((OBJECT_LOCAL, d.1, d.2, d.3)));
    assert_eq!(place(&bytes, "chain"), Some((OBJECT_LOCAL, d.1, d.2, d.3)));
    assert_eq!(place(&bytes, "at"), Some((TLS_LOCAL, t.1, t.2, t.3)));
    assert_eq!(
        place(&bytes, "al"),
        Some((NOTYPE_LOCAL, lbl.1, lbl.2, lbl.3))
    );
    assert_eq!(place(&bytes, "af"), Some((FUNC_GLOBAL, f.1, f.2, f.3)));
    // A C reference to such an alias binds to the definition rather than
    // adding an undefined entry beside it.
    let bytes = object_of_c(
        "set-defined-ref",
        "int d = 5;\n__asm__(\".globl ad\\n.set ad, d\\n\");\nextern int ad;\nint *q = &ad;\n",
    );
    let ad: Vec<_> = sym_table(&bytes)
        .into_iter()
        .filter(|s| s.0 == "ad")
        .collect();
    assert_eq!(ad.len(), 1, "{ad:?}");
    assert_eq!(ad[0].1 >> 4, 1, "{ad:?}");
    assert_ne!(ad[0].2, 0, "{ad:?}");
    let rows: Vec<_> = named_relocs(&bytes, ".rela.data")
        .into_iter()
        .map(|(_, ty, name, addend)| (ty, name, addend))
        .collect();
    assert_eq!(rows, [(ABS64, String::from("ad"), 0)]);
}

/// An `__attribute__((alias))` declarator's symbol takes the declarator's own
/// linkage: `static` binds it local,
/// `__attribute__((weak))` weak, and external linkage global.
#[test]
fn an_attribute_alias_binds_as_its_declarator() {
    const LOCAL: u8 = 0;
    const GLOBAL: u8 = 1;
    const WEAK: u8 = 2;
    let bytes = object_of_c(
        "attr-alias-bind",
        "void real(void) {}\n\
         static void sal(void) __attribute__((alias(\"real\")));\n\
         void gal(void) __attribute__((alias(\"real\")));\n\
         void wal(void) __attribute__((weak, alias(\"real\")));\n\
         void use(void) { sal(); }\n",
    );
    let syms = sym_bindings(&bytes);
    for (n, bind) in [("sal", LOCAL), ("gal", GLOBAL), ("wal", WEAK)] {
        let got = syms.iter().find(|s| s.0 == n);
        assert!(got.is_some_and(|s| s.1 == bind), "`{n}` in {syms:?}");
    }
}

/// A branch target may be an expression over symbols and labels, as every
/// other operand may. A reference to a symbol at an offset takes `PC32`: the
/// offset is no entry point, so it binds no PLT slot. A plain reference keeps
/// `PLT32`, and so does one whose expression leaves no offset. A target in
/// the branch's own section resolves in place and takes the short form,
/// through a `.set` alias as a bare name does.
#[test]
fn a_branch_takes_an_expression_target() {
    let src = "\t.text\nf:\n\tjmp sym+4\n\tcall sym+8\n\tje sym+4\n\tjmp sym+0\n";
    assert_eq!(
        text_of("branch-expr", src),
        [
            0xe9, 0, 0, 0, 0, 0xe8, 0, 0, 0, 0, 0x0f, 0x84, 0, 0, 0, 0, 0xe9, 0, 0, 0, 0,
        ],
    );
    assert_eq!(
        text_relocs("branch-expr-rel", src),
        [
            (1, 2, String::from("sym"), 0),
            (6, 2, String::from("sym"), 4),
            (0xc, 2, String::from("sym"), 0),
            (0x11, 4, String::from("sym"), -4),
        ],
    );
    let src = "\t.text\nf:\n\tjmp lo+4\n\tnop\nlo:\n\tnop\n";
    assert_eq!(text_of("branch-expr-local", src), [0xeb, 0x05, 0x90, 0x90]);
    assert_eq!(text_relocs("branch-expr-local-rel", src), []);
    let src = "\t.text\nf:\n\tnop\n\tjmp a+1\n\t.set a, t\nt:\n\tnop\n";
    assert_eq!(text_of("branch-expr-alias", src), [0x90, 0xeb, 0x01, 0x90]);
    assert_eq!(text_relocs("branch-expr-alias-rel", src), []);
}

/// A 64-bit far branch is written with its `rex[.WRXB]` prefix or, in
/// LLVM's spelling, with a `q` suffix (`ljmpq`); both are accepted. On one
/// statement the prefix merges into the instruction's own REX byte, which is
/// where the extended base register puts its bit.
#[test]
fn a_rex_prefix_writes_a_far_branch() {
    let t = text_of(
        "rex-far",
        "\t.text\n\trex.W ljmp *(%rax)\n\trex.W ljmp *(%r13)\n\tljmpq *(%rax)\n",
    );
    assert_eq!(
        t,
        [0x48, 0xff, 0x28, 0x49, 0xff, 0x6d, 0x00, 0x48, 0xff, 0x28]
    );
}

/// The legacy prefixes go in the order segment, address size, operand size,
/// then repeat / lock, whatever order the statement writes them in, and a
/// memory operand's address size is the base register's. The three
/// positions a template holds -- a `.s` unit, file-scope asm, and a function
/// body -- share the ordering, so each yields the same bytes for the source
/// below.
#[test]
fn legacy_prefixes_keep_one_order_in_every_position() {
    const BODY: &str = "\tlock cmpxchgw %bx, 2(%rax)\n\
                        \tlock cmpxchgw %bx, 2(%eax)\n\
                        \tlock incl %gs:2(%rax)\n\
                        \tgs lock cmpxchgw %bx, 2(%rax)\n\
                        \tlock gs cmpxchgw %bx, 2(%rax)\n\
                        \trep stosw\n\
                        \trepnz scasb\n";
    const WANT: [u8; 37] = [
        0x66, 0xf0, 0x0f, 0xb1, 0x58, 0x02, // lock cmpxchgw %bx, 2(%rax)
        0x67, 0x66, 0xf0, 0x0f, 0xb1, 0x58, 0x02, // lock cmpxchgw %bx, 2(%eax)
        0x65, 0xf0, 0xff, 0x40, 0x02, // lock incl %gs:2(%rax)
        0x65, 0x66, 0xf0, 0x0f, 0xb1, 0x58, 0x02, // gs lock cmpxchgw %bx, 2(%rax)
        0x65, 0x66, 0xf0, 0x0f, 0xb1, 0x58, 0x02, // lock gs cmpxchgw %bx, 2(%rax)
        0x66, 0xf3, 0xab, // rep stosw
        0xf2, 0xae, // repnz scasb
    ];
    assert_eq!(
        text_of("prefix-order-s", &format!("\t.text\np:\n{BODY}")),
        WANT,
    );
    let body_c = BODY.replace('\n', "\\n").replace('\t', "\\t");
    for (name, src) in [
        (
            "prefix-order-file",
            format!("__asm__(\".text\\npf:\\n{body_c}\");\n"),
        ),
        (
            "prefix-order-body",
            format!("void f(void) {{ __asm__ volatile(\"{body_c}\"); }}\n"),
        ),
    ] {
        let t = section64(&object_of_c(name, &src), ".text");
        assert_eq!(
            t.windows(WANT.len()).filter(|w| *w == WANT).count(),
            1,
            "{name}: {t:02x?}"
        );
    }
}

/// `call` has no `rel8` form, so it keeps `e8 rel32` at any distance.
#[test]
fn a_near_call_is_not_shortened() {
    let t = text_of("relax-call", "\t.text\nf:\n\tcall 1f\n1:\n\tnop\n");
    assert_eq!(&t[..5], [0xe8, 0, 0, 0, 0], "call keeps rel32");
}

/// A near branch through an absolute address: AT&T's `*` makes the operand
/// the memory holding the target, which long mode addresses with a base-less
/// SIB: `jmp *0x1234` is `ff 24 25 34 12 00 00` and `call *0x1234`
/// `ff 14 25 34 12 00 00`; the symbol spelling takes an `R_X86_64_32S` in
/// the same displacement field.
#[test]
fn a_near_indirect_branch_takes_an_absolute_address() {
    const X86_64_32S: u32 = 11;
    let t = text_of("jmp-abs", "\t.text\n\tjmp *0x1234\n\tcall *0x1234\n");
    #[rustfmt::skip]
    let want = [0xff, 0x24, 0x25, 0x34, 0x12, 0, 0,
                0xff, 0x14, 0x25, 0x34, 0x12, 0, 0];
    assert_eq!(t, want);
    let src = "\t.text\n\tjmp *sym\n";
    assert_eq!(&text_of("jmp-abs-sym", src)[..3], [0xff, 0x24, 0x25]);
    assert_eq!(
        text_relocs("jmp-abs-sym-rel", src),
        [(3, X86_64_32S, String::from("sym"), 0)],
    );
    // Outside long mode the reference takes the mode's operand size, and the
    // address size decides the r/m form and the `67` prefix: `ff 26 34 12` /
    // `ff 27` in `.code16` and `ff 25 34 12 00 00` / `67 ff 27` in `.code32`.
    let t = text_of("jmp-abs-16", "\t.code16\n\tjmp *0x1234\n\tjmp *(%bx)\n");
    assert_eq!(t, [0xff, 0x26, 0x34, 0x12, 0xff, 0x27]);
    let t = text_of("jmp-abs-32", "\t.code32\n\tjmp *0x1234\n\tjmp *(%bx)\n");
    assert_eq!(t, [0xff, 0x25, 0x34, 0x12, 0, 0, 0x67, 0xff, 0x27]);
}

const X64: &str = "linux-x64";
const A64: &str = "linux-aarch64";

/// A prologue described by `.cfi_*` and nothing else: a `zR` CIE carrying
/// the x86-64 entry rules, then one FDE whose address field is a PC-relative
/// displacement the link resolves against `.text`.
#[test]
fn cfi_directives_build_the_eh_frame() {
    let b = object_for(
        "cfi-eh",
        "\t.text\n\t.globl f\n\t.type f,@function\nf:\n\
         \t.cfi_startproc\n\tpushq\t%rbp\n\t.cfi_adjust_cfa_offset 8\n\
         \t.cfi_rel_offset %rbp, 0\n\tnop\n\tpopq\t%rbp\n\
         \t.cfi_restore %rbp\n\t.cfi_def_cfa %rsp, 8\n\tret\n\
         \t.cfi_endproc\n\t.size f,.-f\n",
        X64,
    );
    assert_eq!(
        section_data(&b, ".eh_frame"),
        [
            0x14, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x7a, 0x52, 0x00, 0x01, 0x78, 0x10, 0x01, 0x1b, 0x0c,
            0x07, 0x08, 0x90, 0x01, 0x00, 0x00, 0x1c, 0, 0, 0, 0x1c, 0, 0, 0, 0, 0, 0, 0, 0x04, 0,
            0, 0, 0x00, 0x41, 0x0e, 0x10, 0x86, 0x02, 0x42, 0xc6, 0x0c, 0x07, 0x08, 0x00, 0, 0, 0,
            0
        ]
    );
    // R_X86_64_PC32 over the FDE's address field, so the table needs no
    // load-time relocation in a shared object.
    assert_eq!(relocs(&b, ".rela.eh_frame"), [(0x20, 2, 0)]);
    assert!(!section_names(&b).iter().any(|n| n == ".debug_frame"));
}

/// `.cfi_sections .debug_frame` moves the same description to the offline
/// table: an all-ones `cie_id`, an absolute address field, and a CIE
/// pointer the link rebases.
#[test]
fn cfi_sections_moves_the_table_to_debug_frame() {
    let b = object_for(
        "cfi-dbg",
        "\t.text\n\t.globl f\n\t.type f,@function\nf:\n\
         \t.cfi_sections .debug_frame\n\t.cfi_startproc\n\tpushq\t%rbp\n\
         \t.cfi_adjust_cfa_offset 8\n\t.cfi_rel_offset %rbp, 0\n\tnop\n\
         \tpopq\t%rbp\n\t.cfi_restore %rbp\n\t.cfi_def_cfa %rsp, 8\n\tret\n\
         \t.cfi_endproc\n\t.size f,.-f\n",
        X64,
    );
    assert_eq!(
        section_data(&b, ".debug_frame"),
        [
            0x14, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0x01, 0x00, 0x01, 0x78, 0x10, 0x0c, 0x07, 0x08,
            0x90, 0x01, 0x00, 0x00, 0, 0, 0, 0, 0x24, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0x04, 0, 0, 0, 0, 0, 0, 0, 0x41, 0x0e, 0x10, 0x86, 0x02, 0x42, 0xc6, 0x0c, 0x07, 0x08,
            0, 0, 0, 0, 0, 0
        ]
    );
    // The CIE pointer is a 32-bit offset into this section; the address
    // field is a full absolute address.
    assert_eq!(
        relocs(&b, ".rela.debug_frame"),
        [(0x1c, 10, 0), (0x20, 1, 0)]
    );
    assert!(!section_names(&b).iter().any(|n| n == ".eh_frame"));
}

/// `.cfi_signal_frame` marks the CIE in both tables: `zRS` where the
/// augmentation block exists, a bare `S` in `.debug_frame`. An unwinder
/// reads it to take the return address unmodified, which is what lets a
/// walk step out of a signal handler.
#[test]
fn a_signal_frame_is_marked_in_both_tables() {
    let b = object_for(
        "cfi-sig",
        "\t.text\n\t.globl f\n\t.type f,@function\nf:\n\
         \t.cfi_sections .eh_frame, .debug_frame\n\t.cfi_startproc\n\
         \t.cfi_signal_frame\n\tnop\n\t.cfi_endproc\n\t.size f,.-f\n",
        X64,
    );
    assert_eq!(&section_data(&b, ".eh_frame")[9..13], b"zRS\0");
    assert_eq!(&section_data(&b, ".debug_frame")[9..11], b"S\0");
}

/// The AArch64 PCS puts the entry CFA at `sp` with the return address in
/// x30, and factors code offsets by four.
#[test]
fn an_aarch64_frame_takes_the_pcs_alignment_factors() {
    let b = object_for(
        "cfi-a64",
        "\t.text\n\t.globl f\n\t.type f,%function\nf:\n\t.cfi_startproc\n\
         \tstp\tx29, x30, [sp, #-16]!\n\t.cfi_def_cfa_offset 16\n\
         \t.cfi_offset x29, -16\n\t.cfi_offset x30, -8\n\tnop\n\
         \tldp\tx29, x30, [sp], #16\n\t.cfi_restore x30\n\t.cfi_restore x29\n\
         \t.cfi_def_cfa_offset 0\n\tret\n\t.cfi_endproc\n\t.size f,.-f\n",
        A64,
    );
    assert_eq!(
        section_data(&b, ".eh_frame"),
        [
            0x10, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x7a, 0x52, 0x00, 0x04, 0x78, 0x1e, 0x01, 0x1b, 0x0c,
            0x1f, 0x00, 0x20, 0, 0, 0, 0x18, 0, 0, 0, 0, 0, 0, 0, 0x10, 0, 0, 0, 0x00, 0x41, 0x0e,
            0x10, 0x9d, 0x02, 0x9e, 0x01, 0x42, 0xde, 0xdd, 0x0e, 0x00, 0, 0, 0, 0, 0, 0, 0
        ]
    );
    // R_AARCH64_PREL32 over the FDE's address field.
    assert_eq!(relocs(&b, ".rela.eh_frame"), [(0x1c, 261, 0)]);
}

/// `-m32` narrows the object to i386, whose frame registers are numbered
/// from a different table (`ecx` is 1, the return column 8) and whose data
/// alignment factor is -4. This is the shape the 32-bit vDSO ships.
#[test]
fn an_i386_frame_takes_the_i386_register_numbering() {
    let d = dir("cfi-i386");
    write(
        &d,
        "u.s",
        "\t.text\n\t.globl f\n\t.type f,@function\nf:\n\t.cfi_startproc\n\
         \tpushl\t%ecx\n\t.cfi_adjust_cfa_offset 4\n\t.cfi_rel_offset ecx, 0\n\
         \tnop\n\tpopl\t%ecx\n\t.cfi_restore ecx\n\t.cfi_adjust_cfa_offset -4\n\
         \tret\n\t.cfi_endproc\n\t.size f,.-f\n",
    );
    run_ok(
        &d,
        &["-q", "-c", "--target=linux-x64", "-m32", "u.s", "-o", "u.o"],
    );
    let b = std::fs::read(d.join("u.o")).unwrap();
    let secs = elf32_sections(&b);
    let eh = secs.iter().find(|s| s.0 == ".eh_frame").expect(".eh_frame");
    assert_eq!(
        &b[eh.2..eh.2 + eh.3],
        [
            0x14, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x7a, 0x52, 0x00, 0x01, 0x7c, 0x08, 0x01, 0x1b, 0x0c,
            0x04, 0x04, 0x88, 0x01, 0x00, 0x00, 0x18, 0, 0, 0, 0x1c, 0, 0, 0, 0, 0, 0, 0, 0x04, 0,
            0, 0, 0x00, 0x41, 0x0e, 0x08, 0x81, 0x02, 0x42, 0xc1, 0x0e, 0x04, 0x00, 0x00
        ]
    );
    // i386 has no RELA: the FDE address is a `SHT_REL` R_386_PC32.
    assert!(secs.iter().any(|s| s.0 == ".rel.eh_frame"));
}

/// `.cfi_val_offset` states a register's value rather than where it was
/// saved, and takes the signed opcode when the factored offset is negative.
/// `.cfi_negate_ra_state` is the AArch64 return-address-signing toggle,
/// which shares its vendor opcode with `DW_CFA_GNU_window_save`.
#[test]
fn val_offset_and_ra_state_take_their_own_opcodes() {
    let b = object_for(
        "cfi-val",
        "\t.text\n\t.globl f\n\t.type f,%function\nf:\n\t.cfi_startproc\n\
         \t.cfi_negate_ra_state\n\tnop\n\t.cfi_val_offset x19, -16\n\tnop\n\
         \t.cfi_val_offset x20, 24\n\tnop\n\t.cfi_endproc\n\t.size f,.-f\n",
        A64,
    );
    assert_eq!(
        section_data(&b, ".eh_frame"),
        [
            0x10, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x7a, 0x52, 0x00, 0x04, 0x78, 0x1e, 0x01, 0x1b, 0x0c,
            0x1f, 0x00, 0x18, 0, 0, 0, 0x18, 0, 0, 0, 0, 0, 0, 0, 0x0c, 0, 0, 0, 0x00, 0x2d, 0x41,
            0x14, 0x13, 0x02, 0x41, 0x15, 0x14, 0x7d, 0x00, 0x00
        ]
    );
}

/// A frame operand is an absolute expression, not a literal: a signal
/// trampoline's CFI may spell every saved-register slot as offset
/// arithmetic over a macro argument. Both frames below describe the same
/// state, so the two must encode identically.
#[test]
fn a_frame_operand_may_be_a_constant_expression() {
    let lit = object_for(
        "cfi-lit",
        "\t.text\nf:\n\t.cfi_startproc simple\n\t.cfi_def_cfa %rsp, 12\n\
         \t.cfi_offset %rbx, -24\n\tnop\n\t.cfi_endproc\n",
        X64,
    );
    let expr = object_for(
        "cfi-expr",
        "\t.text\nf:\n\t.cfi_startproc simple\n\t.cfi_def_cfa %rsp, 16 - 4\n\
         \t.cfi_offset %rbx, (0 - 3) * 8\n\tnop\n\t.cfi_endproc\n",
        X64,
    );
    assert_eq!(
        section_data(&lit, ".eh_frame"),
        section_data(&expr, ".eh_frame")
    );
    assert!(!section_data(&lit, ".eh_frame").is_empty());
}

/// A unit with no `.cfi_startproc` gains no frame table, and an unclosed
/// description is an error rather than a truncated one: a consumer trusts
/// the table, so a partial one is worse than none.
#[test]
fn frames_appear_only_for_a_closed_description() {
    let plain = object_for("cfi-none", "\t.text\nf:\n\tnop\n\tret\n", X64);
    assert!(!section_names(&plain).iter().any(|n| n == ".eh_frame"));

    let d = dir("cfi-open");
    write(&d, "u.s", "\t.text\nf:\n\t.cfi_startproc\n\tnop\n");
    let (ok, out) = run(
        &d,
        &["-q", "-c", &format!("--target={X64}"), "u.s", "-o", "u.o"],
    );
    assert!(!ok, "an unclosed frame description must fail: {out}");
    assert!(out.contains("cfi_endproc"), "{out}");
}

/// `(name, st_info, st_shndx)` of every symbol table entry, the unnamed
/// ones included, in table order.
fn sym_entries(bytes: &[u8]) -> Vec<(String, u8, u16)> {
    sym_table(bytes)
        .into_iter()
        .map(|(n, info, shndx, _, _)| (n, info, shndx))
        .collect()
}

/// `(name, sh_type, sh_flags, sh_addralign, sh_entsize)` per section.
fn section_headers(bytes: &[u8]) -> Vec<(String, u32, u64, u64, u64)> {
    let u16at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let u64at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let shoff = u64at(0x28) as usize;
    let (shentsize, shnum, shstrndx) = (u16at(0x3a), u16at(0x3c), u16at(0x3e));
    let names = u64at(shoff + shstrndx * shentsize + 0x18) as usize;
    (0..shnum)
        .map(|i| {
            let sh = shoff + i * shentsize;
            let n = names + u32at(sh) as usize;
            let end = bytes[n..].iter().position(|&b| b == 0).unwrap();
            (
                String::from_utf8(bytes[n..n + end].to_vec()).unwrap(),
                u32at(sh + 4),
                u64at(sh + 8),
                u64at(sh + 0x30),
                u64at(sh + 0x38),
            )
        })
        .collect()
}

const STT_FILE_INFO: u8 = 4; // STB_LOCAL << 4 | STT_FILE
const STT_SECTION_INFO: u8 = 3; // STB_LOCAL << 4 | STT_SECTION

/// A unit with a call, a data reference, and a data definition, per ISA.
const SHAPE_A64: &str = "\t.text\n\t.globl f\n\t.type f, @function\nf:\n\
\tbl ext\n\tadrp x0, v\n\tadd x0, x0, :lo12:v\n\tret\n\
\t.data\n\t.globl v\nv:\n\t.word 7\n";
const SHAPE_X64: &str = "\t.text\n\t.globl f\n\t.type f, @function\nf:\n\
\tcall ext\n\tmovq v(%rip), %rax\n\tret\n\
\t.data\n\t.globl v\nv:\n\t.quad 7\n";

/// A `.s` object carries the default section roster and nothing else: the
/// null section, the three defaults, the used `.rela.text`, and the three
/// table sections; no `.note.badc`, no `.comment`, and no `.debug_*` without
/// `-g`.
#[test]
fn a_dot_s_object_carries_the_default_section_roster() {
    for (target, src) in [("linux-aarch64", SHAPE_A64), (X64, SHAPE_X64)] {
        let name = format!("roster-{target}");
        let bytes = object_for(&name, src, target);
        let mut names = section_names(&bytes);
        names.sort();
        let mut want: Vec<String> = [
            "",
            ".bss",
            ".data",
            ".rela.text",
            ".shstrtab",
            ".strtab",
            ".symtab",
            ".text",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        want.sort();
        assert_eq!(names, want, "{target}: section roster");
    }
}

/// An STT_FILE symbol appears only for a `.file "name"` directive, named
/// by its operand; a unit without one has none, and the numbered DWARF
/// form (`.file N "name"`) names no symbol either.
#[test]
fn a_file_symbol_appears_only_per_dot_file_directive() {
    let plain = object_for("file-none", SHAPE_A64, "linux-aarch64");
    assert!(
        !sym_entries(&plain).iter().any(|s| s.1 == STT_FILE_INFO),
        "no `.file`, no STT_FILE symbol"
    );

    let named = object_for(
        "file-named",
        "\t.file \"unit.c\"\n\t.text\nf:\n\tret\n",
        "linux-aarch64",
    );
    let files: Vec<_> = sym_entries(&named)
        .into_iter()
        .filter(|s| s.1 == STT_FILE_INFO)
        .collect();
    assert_eq!(
        files,
        vec![(String::from("unit.c"), STT_FILE_INFO, 0xfff1)],
        "`.file \"unit.c\"` names one SHN_ABS file symbol"
    );

    let numbered = object_for(
        "file-numbered",
        "\t.file 1 \"unit.c\"\n\t.text\nf:\n\tret\n",
        "linux-aarch64",
    );
    assert!(
        !sym_entries(&numbered).iter().any(|s| s.1 == STT_FILE_INFO),
        "the numbered `.file` form is line-table input, not a symbol"
    );
}

/// `.ident` strings pool into `.comment` -- a leading NUL, each string
/// NUL-terminated, SHF_MERGE | SHF_STRINGS with byte entsize.
#[test]
fn ident_strings_pool_into_dot_comment() {
    let bytes = object_for(
        "ident",
        "\t.ident \"one\"\n\t.ident \"two\"\n\t.text\nf:\n\tret\n",
        "linux-aarch64",
    );
    assert_eq!(section_data(&bytes, ".comment"), b"\0one\0two\0");
    let (_, ty, flags, _, entsize) = section_headers(&bytes)
        .into_iter()
        .find(|s| s.0 == ".comment")
        .expect(".comment present");
    assert_eq!(
        (ty, flags, entsize),
        (1, 0x30, 1),
        "PROGBITS, MS, entsize 1"
    );
}

/// A default section the unit leaves empty claims no alignment: `.text` /
/// `.data` / `.bss` stay at addralign 1 until content raises it.
#[test]
fn an_empty_default_section_claims_no_alignment() {
    let bytes = object_for(
        "empty-defaults",
        "\t.data\n\t.globl d\nd:\n\t.word 9\n",
        "linux-aarch64",
    );
    for want in [".text", ".bss"] {
        let (_, _, _, align, _) = section_headers(&bytes)
            .into_iter()
            .find(|s| s.0 == want)
            .unwrap_or_else(|| panic!("{want} present"));
        assert_eq!(align, 1, "empty {want} addralign");
    }
}

/// Section symbols follow a per-target policy: x86 omits every one no
/// relocation references, aarch64 keeps them all.
#[test]
fn unused_section_symbols_follow_the_target_policy() {
    let count = |bytes: &[u8]| {
        sym_entries(bytes)
            .iter()
            .filter(|s| s.1 == STT_SECTION_INFO)
            .count()
    };

    let x = object_for("secsym-x64", "\t.text\n\t.globl f\nf:\n\tret\n", X64);
    assert_eq!(count(&x), 0, "x86-64: no relocation, no section symbol");

    let x_used = object_for(
        "secsym-x64-used",
        "\t.text\nf:\n\tmovq lv(%rip), %rax\n\tret\n\t.data\nlv:\n\t.quad 1\n",
        X64,
    );
    assert_eq!(
        count(&x_used),
        1,
        "x86-64: only the `.data` a relocation names keeps its symbol"
    );

    let a = object_for(
        "secsym-a64",
        "\t.text\n\t.globl f\nf:\n\tret\n",
        "linux-aarch64",
    );
    assert_eq!(count(&a), 3, "aarch64: the three defaults keep theirs");
}

/// `(name, sh_type, sh_flags, sh_link, sh_entsize)` of every section header
/// of an ELF64 object.
fn section_headers64(b: &[u8]) -> Vec<(String, u32, u64, u32, u64)> {
    let u16at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize;
    let u32at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let u64at = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let shoff = u64at(0x28) as usize;
    let (shentsize, shnum, shstrndx) = (u16at(0x3a), u16at(0x3c), u16at(0x3e));
    let strtab = u64at(shoff + shstrndx * shentsize + 0x18) as usize;
    (0..shnum)
        .map(|i| {
            let sh = shoff + i * shentsize;
            let n = strtab + u32at(sh) as usize;
            let end = b[n..].iter().position(|&c| c == 0).unwrap();
            (
                String::from_utf8_lossy(&b[n..n + end]).into_owned(),
                u32at(sh + 4),
                u64at(sh + 8),
                u32at(sh + 0x28),
                u64at(sh + 0x38),
            )
        })
        .collect()
}

/// The `.previous` slot sits beside the `.pushsection` stack and
/// `.popsection` restores what the push saved, so a `.section` /
/// `.previous` pair bracketing a pushed section returns to the section
/// before the pair, and a label after the pair belongs to that section.
/// The `.discard.annotate_insn` header carries the `M` flag and the entry
/// size and `.text.hot` its `o` link.
#[test]
fn previous_after_a_push_pop_pair_and_the_section_attributes() {
    const PC32: u32 = 2;
    const SHT_PROGBITS: u32 = 1;
    const SHF_ALLOC_EXEC: u64 = 0x2 | 0x4;
    const SHF_MERGE: u64 = 0x10;
    const SHF_LINK_ORDER: u64 = 0x80;
    let src = "\t.text\n\t.globl f\nf:\n\t.section .init.text,\"ax\"\n\
               \t.pushsection .discard.unwind_hints\n\t.long 0\n\t.popsection\n\t.previous\n\
               .Lhere_1:\n\t.pushsection .discard.annotate_insn,\"M\",@progbits,8\n\
               \t.long .Lhere_1 - ., 1\n\t.popsection\n\tret\n\
               \t.section .text.hot,\"axo\",@progbits,.text\n\tret\n";
    let bytes = object_of("prev-after-pop", src);
    assert_eq!(
        named_relocs(&bytes, ".rela.discard.annotate_insn"),
        vec![(0, PC32, ".text".to_string(), 0)]
    );
    let headers = section_headers64(&bytes);
    let header = |name: &str| headers.iter().find(|h| h.0 == name).expect(name);
    let text = headers.iter().position(|h| h.0 == ".text").unwrap() as u32;
    let insn = header(".discard.annotate_insn");
    assert_eq!((insn.1, insn.2, insn.4), (SHT_PROGBITS, SHF_MERGE, 8));
    let hot = header(".text.hot");
    assert_eq!((hot.2, hot.3), (SHF_ALLOC_EXEC | SHF_LINK_ORDER, text));
}

/// A link-order section names its ordering section by header index.
/// The writer drops the fixed sections that stay empty and compacts
/// the indices of the rest, so in a unit whose only content is
/// assembly data `.bss` sits at index 1, not at its nominal 4. The `o`
/// link named the nominal index, which is another section here.
#[test]
fn link_order_to_a_default_data_section_follows_the_compacted_index() {
    const SHF_LINK_ORDER: u64 = 0x80;
    let src = "\t.data\n\t.globl d\nd:\n\t.long 1\n\
               \t.section .data.hot,\"awo\",@progbits,.data\n\t.long 2\n\
               \t.section .bss.hot,\"awo\",@nobits,.bss\n\t.zero 4\n";
    let bytes = object_of("link-order-data", src);
    let headers = section_headers64(&bytes);
    let index = |name: &str| headers.iter().position(|h| h.0 == name).expect(name) as u32;
    let header = |name: &str| headers.iter().find(|h| h.0 == name).expect(name);
    assert_ne!(
        index(".bss"),
        4,
        "the empty fixed sections before .bss are dropped"
    );
    assert_eq!(header(".data.hot").2 & SHF_LINK_ORDER, SHF_LINK_ORDER);
    assert_eq!(header(".data.hot").3, index(".data"));
    assert_eq!(header(".bss.hot").3, index(".bss"));
}

/// `(name, type, binding, section name, value, size)` of each named symbol.
fn named_syms(bytes: &[u8]) -> Vec<(String, u8, u8, String, u64, u64)> {
    let headers = section_headers64(bytes);
    (sym_table(bytes).into_iter())
        .filter(|s| !s.0.is_empty() && !matches!(s.1 & 15, 3 | 4) && !s.0.starts_with('$'))
        .map(|(name, info, shndx, value, size)| {
            let section = match shndx {
                0 => String::from("UND"),
                0xfff2 => String::from("COM"),
                i => headers[i as usize].0.clone(),
            };
            (name, info & 15, info >> 4, section, value, size)
        })
        .collect()
}

fn sym<'a>(
    syms: &'a [(String, u8, u8, String, u64, u64)],
    name: &str,
) -> (u8, u8, &'a str, u64, u64) {
    let s = syms.iter().find(|s| s.0 == name).expect(name);
    (s.1, s.2, s.3.as_str(), s.4, s.5)
}

const STT_OBJECT: u8 = 1;
const STT_FUNC: u8 = 2;
const STB_LOCAL: u8 = 0;
const STB_GLOBAL: u8 = 1;

/// `@gnu_unique_object` makes an `STT_OBJECT` bound `STB_GNU_UNIQUE`, `.globl`,
/// `.weak` or neither, and the OS/ABI GNU, which defines the binding.
#[test]
fn a_gnu_unique_object_is_bound_stb_gnu_unique() {
    const STB_GNU_UNIQUE: u8 = 10;
    let src = "\t.data\n\t.globl v\n\t.type v, @gnu_unique_object\nv:\n\t.long 7\n\t.size v, 4\n\
               \t.weak w\n\t.type w, @gnu_unique_object\nw:\n\t.long 8\n\t.size w, 4\n\
               \t.type lu, @gnu_unique_object\nlu:\n\t.long 9\n";
    for target in ["linux-x64", "linux-aarch64"] {
        let bytes = object_for("gnu-unique", src, target);
        let syms = named_syms(&bytes);
        assert_eq!(sym(&syms, "v"), (STT_OBJECT, STB_GNU_UNIQUE, ".data", 0, 4));
        assert_eq!(sym(&syms, "w"), (STT_OBJECT, STB_GNU_UNIQUE, ".data", 4, 4));
        assert_eq!(
            sym(&syms, "lu"),
            (STT_OBJECT, STB_GNU_UNIQUE, ".data", 8, 0)
        );
        assert_eq!(bytes[7], 3, "{target}: ELFOSABI_GNU");
    }
}

/// The `R` flag retains a section from a link's garbage collection
/// (`SHF_GNU_RETAIN`), and the object takes the OS/ABI GNU, which defines the
/// flag, as GNU as and LLVM's assembler give it; an object without it keeps
/// the OS/ABI none.
#[test]
fn a_retained_section_takes_shf_gnu_retain() {
    const SHF_GNU_RETAIN: u64 = 0x20_0000;
    let src = "\t.section .keep,\"aR\",@progbits\n\t.byte 1\n\t.section .plain,\"a\"\n\t.byte 2\n";
    for target in ["linux-x64", "linux-aarch64"] {
        let bytes = object_for("retain", src, target);
        let flags = |name: &str| {
            let h = section_headers(&bytes);
            h.iter().find(|s| s.0 == name).expect(name).2
        };
        assert_eq!(flags(".keep"), 0x2 | SHF_GNU_RETAIN, "{target}");
        assert_eq!(flags(".plain"), 0x2, "{target}");
        assert_eq!(bytes[7], 3, "{target}: ELFOSABI_GNU");
        let plain = object_for(
            "retain-none",
            "\t.section .plain,\"a\"\n\t.byte 2\n",
            target,
        );
        assert_eq!(plain[7], 0, "{target}: ELFOSABI_NONE");
    }
}

/// `.comm` defines a common symbol in any section, its value the alignment;
/// `.lcomm`, and `.comm` after `.local`, allocate a local object in `.bss`.
#[test]
fn a_common_symbol_is_defined_whatever_the_current_section() {
    let src = "\t.section .mysec,\"aw\",@progbits\n\t.long 1\n\t.comm c, 8, 8\n\t.comm a3, 3\n\
               \t.comm a32, 32\n\t.text\n\t.comm b, 4, 1\n\t.lcomm p, 1\n\t.lcomm q, 12\n\
               \t.lcomm r, 3\n\t.comm s, 8, 8\n\t.local s\n\t.local t\n\t.comm t, 4\n\
               \t.section .mysec\n\t.long 2\n";
    for target in ["linux-x64", "linux-aarch64"] {
        let bytes = object_for("common", src, target);
        let syms = named_syms(&bytes);
        for (name, align, size) in [("c", 8, 8), ("a3", 4, 3), ("a32", 16, 32), ("b", 1, 4)] {
            assert_eq!(
                sym(&syms, name),
                (STT_OBJECT, STB_GLOBAL, "COM", align, size),
                "{name}"
            );
        }
        assert_eq!(sym(&syms, "s"), (STT_OBJECT, STB_GLOBAL, "COM", 8, 8));
        for (name, offset, size) in [("p", 0, 1), ("q", 8, 12), ("r", 20, 3), ("t", 23, 4)] {
            assert_eq!(
                sym(&syms, name),
                (STT_OBJECT, STB_LOCAL, ".bss", offset, size),
                "{name}"
            );
        }
        assert_eq!(
            section_data(&bytes, ".mysec"),
            [1, 0, 0, 0, 2, 0, 0, 0],
            "{target}"
        );
    }
}

/// `.type` and `.size` may precede the label they name in another section,
/// and give a name nothing defines an undefined global.
#[test]
fn a_type_before_its_label_applies_in_any_section() {
    let src = "\t.type y, @object\n\t.size y, 4\n\t.type f2, @function\n\t.globl q\n\
               \t.type q, @object\n\t.size q, 4\n\t.type n, @object\n\t.data\n\t.globl y\n\
               y:\n\t.long 2\n\t.text\nf2:\n\tret\n\t.size f2, .-f2\n\
               \t.section .rodata.z,\"a\",@progbits\n\t.type z, @object\nz:\n\t.quad 3\n\
               \t.size z, 8\n";
    let bytes = object_of("type-first", src);
    let syms = named_syms(&bytes);
    assert_eq!(sym(&syms, "y"), (STT_OBJECT, STB_GLOBAL, ".data", 0, 4));
    assert_eq!(sym(&syms, "f2"), (STT_FUNC, STB_LOCAL, ".text", 0, 1));
    assert_eq!(sym(&syms, "z"), (STT_OBJECT, STB_LOCAL, ".rodata.z", 0, 8));
    assert_eq!(sym(&syms, "q"), (STT_OBJECT, STB_GLOBAL, "UND", 0, 4));
    assert_eq!(sym(&syms, "n"), (STT_OBJECT, STB_GLOBAL, "UND", 0, 0));
}

/// A program links against a unit's common, `.lcomm` and unique objects.
#[test]
fn a_program_links_against_common_and_unique_symbols() {
    let d = dir("common-link");
    let bump = if cfg!(target_arch = "aarch64") {
        "\tadrp x1, lv\n\tadd x1, x1, :lo12:lv\n\tldr w0, [x1]\n\tadd w0, w0, 1\n\tstr w0, [x1]\n\tret\n"
    } else {
        "\tincl lv(%rip)\n\tmovl lv(%rip), %eax\n\tret\n"
    };
    let src = format!(
        "\t.section .mysec,\"aw\",@progbits\n\t.comm cvar, 8, 8\n\t.lcomm lv, 4\n\t.data\n\
         \t.globl uv\n\t.type uv, @gnu_unique_object\nuv:\n\t.long 5\n\t.size uv, 4\n\t.text\n\
         \t.globl bump\n\t.type bump, @function\nbump:\n{bump}"
    );
    write(&d, "u.s", &src);
    write(
        &d,
        "m.c",
        "extern long cvar;\nextern int uv;\nint bump(void);\n\
         int main(void) { cvar = 3; return (int)cvar + uv + bump() - 9; }\n",
    );
    let t = format!("--target={TARGET}");
    run_ok(&d, &["-q", &t, "m.c", "u.s", "-o", "m"]);
    if cfg!(target_os = "linux") {
        let status = Command::new(d.join("m")).status().expect("run");
        assert_eq!(status.code(), Some(0));
    }
}

/// `(offset, type, symbol, addend)` of each relocation of `section` in an
/// ELF64 RELA object or an ELF32 REL one, whose addend is the field's.
fn rel_entries(bytes: &[u8], section: &str) -> Vec<(u64, u32, String, i64)> {
    let le = |o: usize, n: usize| {
        let mut v = [0u8; 8];
        v[..n].copy_from_slice(&bytes[o..o + n]);
        u64::from_le_bytes(v)
    };
    let is64 = bytes[4] == 2;
    let (w, shoff, shent, shnum, shstr) = if is64 {
        (8, le(0x28, 8), le(0x3a, 2), le(0x3c, 2), le(0x3e, 2))
    } else {
        (4, le(0x20, 4), le(0x2e, 2), le(0x30, 2), le(0x32, 2))
    };
    // `(sh_name, sh_type, sh_offset, sh_size, sh_link, sh_info)`.
    let sh = |i: u64| {
        let h = (shoff + i * shent) as usize;
        let at = |k: usize| {
            if is64 {
                [0, 4, 24, 32, 40, 44][k]
            } else {
                [0, 4, 16, 20, 24, 28][k]
            }
        };
        let wide = |k: usize| if is64 && (k == 2 || k == 3) { 8 } else { 4 };
        (0..6).map(|k| le(h + at(k), wide(k))).collect::<Vec<_>>()
    };
    let cstr = |o: u64| {
        let o = o as usize;
        let end = bytes[o..].iter().position(|&c| c == 0).unwrap();
        String::from_utf8_lossy(&bytes[o..o + end]).into_owned()
    };
    let name_of = |i: u64| cstr(sh(shstr)[2] + sh(i)[0]);
    let rel = (0..shnum).find(|&i| name_of(i) == section).expect(section);
    let (r, symtab) = (sh(rel), sh(sh(rel)[4]));
    let target = sh(r[5]);
    let strtab = sh(symtab[4])[2];
    let (esize, symsize) = if is64 { (24, 24) } else { (8, 16) };
    (0..r[3] / esize)
        .map(|k| {
            let o = (r[2] + k * esize) as usize;
            let (off, info) = (le(o, w), le(o + w, w));
            let (sym, ty) = if is64 {
                (info >> 32, info & 0xffff_ffff)
            } else {
                (info >> 8, info & 0xff)
            };
            let addend = if is64 {
                le(o + 16, 8) as i64
            } else {
                le((target[2] + off) as usize, 4) as u32 as i32 as i64
            };
            let name = cstr(strtab + le((symtab[2] + sym * symsize) as usize, 4));
            (off, ty as u32, name, addend)
        })
        .collect()
}

fn rel_list(rows: &[(u64, u32, &str, i64)]) -> Vec<(u64, u32, String, i64)> {
    rows.iter()
        .map(|&(o, t, s, a)| (o, t, String::from(s), a))
        .collect()
}

/// The x86-64 relocation operators on an operand or a data value take their
/// relocations: `@PLT` (a same-section target folds), `@GOTPCREL`
/// (`[REX_]GOTPCRELX` on a relaxable load or branch), `@GOT`, `@GOTOFF`,
/// `@TPOFF`, `@GOTTPOFF`, `@TLSGD`, `@TLSLD` and `@DTPOFF`.
#[test]
fn x86_64_relocation_operators_take_their_relocations() {
    let src = "\t.text\n\t.globl f\nf:\n\tcall wf@PLT\n\tjmp wf@PLT\n\tcall loc@PLT\n\
               \tmovq x@GOTPCREL(%rip), %rax\n\tmovl x@GOTPCREL(%rip), %eax\n\
               \tcall *wf@GOTPCREL(%rip)\n\taddq x@GOTPCREL(%rip), %rax\n\
               \tmovq x@GOTPCREL+8(%rip), %rax\n\tmovq x@GOT, %rax\n\tmovabsq $x@GOT, %rax\n\
               \tmovabsq $x@GOTOFF, %rax\n\tmovl %fs:t@TPOFF, %eax\n\tmovq $t@TPOFF, %rax\n\
               \tleaq t@TPOFF(%rax), %rcx\n\tmovq t@GOTTPOFF(%rip), %rax\n\
               \tleaq t@TLSGD(%rip), %rdi\n\tleaq t@TLSLD(%rip), %rdi\n\
               \tleaq t@DTPOFF(%rax), %rcx\n\tmovq t@DTPOFF+4(%rax), %rcx\nloc:\n\tret\n\
               \t.data\n\t.quad x@GOTPCREL\n\t.long x@GOTPCREL\n\t.quad t@DTPOFF\n\
               \t.long t@DTPOFF\n\t.quad x@GOTOFF\n\t.long wf@PLT\n\t.quad t@TPOFF\n\t.long t@TPOFF\n";
    let bytes = object_of("x64-reloc-ops", src);
    let text = rel_list(&[
        (0x01, 4, "wf", -4),
        (0x06, 4, "wf", -4),
        (0x12, 42, "x", -4),
        (0x18, 41, "x", -4),
        (0x1e, 41, "wf", -4),
        (0x25, 42, "x", -4),
        (0x2c, 42, "x", 4),
        (0x34, 3, "x", 0),
        (0x3a, 27, "x", 0),
        (0x44, 25, "x", 0),
        (0x50, 23, "t", 0),
        (0x57, 23, "t", 0),
        (0x5e, 23, "t", 0),
        (0x65, 22, "t", -4),
        (0x6c, 19, "t", -4),
        (0x73, 20, "t", -4),
        (0x7a, 21, "t", 0),
        (0x81, 21, "t", 4),
    ]);
    assert_eq!(rel_entries(&bytes, ".rela.text"), text);
    let data = rel_list(&[
        (0x00, 28, "x", 0),
        (0x08, 9, "x", 0),
        (0x0c, 17, "t", 0),
        (0x14, 21, "t", 0),
        (0x18, 25, "x", 0),
        (0x20, 4, "wf", 0),
        (0x24, 18, "t", 0),
        (0x2c, 23, "t", 0),
    ]);
    assert_eq!(rel_entries(&bytes, ".rela.data"), data);
}

/// i386's `@PLT`, `@GOT` (`GOT32X` on a relaxable load or branch) and
/// `@GOTOFF` take their relocations, the addend in the field.
#[test]
fn i386_relocation_operators_take_their_relocations() {
    let d = dir("i386-reloc-ops");
    write(
        &d,
        "b.s",
        "\t.text\n\t.globl g\ng:\n\tcall f@PLT\n\tmovl x@GOT(%ebx), %eax\n\
         \tleal x@GOTOFF(%ebx), %eax\n\tmovl x@GOTOFF(%ebx), %eax\n\tcall *f@GOT(%ebx)\n\
         \t.data\n\t.long x@GOTOFF\n\t.long x@GOT\n",
    );
    run_ok(
        &d,
        &["-q", "-c", "--target=linux-x64", "-m32", "b.s", "-o", "b.o"],
    );
    let bytes = std::fs::read(d.join("b.o")).expect("object");
    let text = rel_list(&[
        (1, 4, "f", -4),
        (7, 43, "x", 0),
        (0xd, 9, "x", 0),
        (0x13, 9, "x", 0),
        (0x19, 43, "f", 0),
    ]);
    assert_eq!(rel_entries(&bytes, ".rel.text"), text);
    assert_eq!(
        rel_entries(&bytes, ".rel.data"),
        rel_list(&[(0, 9, "x", 0), (4, 3, "x", 0)])
    );
}

/// A function's asm statement calls through `@PLT`; an operator no
/// relocation covers in its position is refused by name.
#[test]
fn relocation_operators_outside_their_forms_are_refused() {
    let bytes = object_of_c("plt-in-c", "void f(void) { __asm__(\"call wf@PLT\"); }\n");
    assert!(
        rel_entries(&bytes, ".rela.text")
            .iter()
            .any(|r| r.1 == 4 && r.2 == "wf")
    );
    for (src, want) in [
        (
            "\t.text\n\tleaq x@GOTOFF(%rbx), %rax\n",
            "relocation operator",
        ),
        ("\t.text\n\tcall wf@GOTPCREL\n", "other than `@PLT`"),
    ] {
        let d = dir("reloc-op-refused");
        write(&d, "b.s", src);
        let (ok, text) = run(&d, &["-q", "-c", "--target=linux-x64", "b.s", "-o", "b.o"]);
        assert!(!ok && text.contains(want), "{src}: {text}");
    }
    let d = dir("reloc-op-in-c");
    write(
        &d,
        "u.c",
        "long f(void) { long v; __asm__(\"movq x@GOTPCREL(%%rip), %0\" : \"=r\"(v)); return v; }\n",
    );
    let (ok, text) = run(&d, &["-q", "-c", "--target=linux-x64", "u.c", "-o", "u.o"]);
    assert!(
        !ok && text.contains("only supported in file-scope asm"),
        "{text}"
    );
}

/// The error and note lines of `name` (`body`, beside `extra`), which fails.
fn assembly_errors(target: &str, name: &str, body: &str, extra: &[(&str, &str)]) -> Vec<String> {
    let d = dir(&format!("errors-{target}-{name}"));
    write(&d, name, body);
    for (file, text) in extra {
        write(&d, file, text);
    }
    let (ok, text) = run(
        &d,
        &["-q", "-c", &format!("--target={target}"), name, "-o", "u.o"],
    );
    assert!(!ok, "{target}: a unit with errors must fail: {text}");
    assert!(
        !d.join("u.o").exists(),
        "{target}: no object on a failed unit"
    );
    assert!(!text.contains("inline asm"), "{target}: {text}");
    text.lines()
        .filter(|l| l.contains(" error: ") || l.contains(" note: "))
        .map(String::from)
        .collect()
}

fn error_positions(errors: &[String]) -> Vec<String> {
    errors
        .iter()
        .map(|e| e.splitn(3, ": ").take(2).collect::<Vec<_>>().join(": "))
        .collect()
}

/// Every error of a unit is reported, each at `file:line`; a block comment
/// over several lines leaves the lines after it in place.
#[test]
fn every_bad_statement_is_reported_at_its_line() {
    for (target, insn1, insn2) in [
        ("linux-x64", "frob %rax", "movq %rax, %zz"),
        ("linux-aarch64", "frob x0", "bogus x1, x2"),
    ] {
        let body = format!(
            "\t.text\n\t.globl f\nf:\n\tnop\n\t{insn1}\n\t/* a comment\n\t   over two lines */\n\
             \t.bogus 1\n\tnop\n\t{insn2}\n\tret\n"
        );
        let errors = assembly_errors(target, "bad.s", &body, &[]);
        assert_eq!(
            error_positions(&errors),
            ["bad.s:5: error", "bad.s:8: error", "bad.s:10: error"],
            "{target}: {errors:#?}"
        );
        assert!(
            errors[0].ends_with(&format!("(instruction `{insn1}`) [B5002] [assembler]")),
            "{target}: {}",
            errors[0]
        );
        assert!(errors[1].contains("`.bogus`"), "{target}: {}", errors[1]);
        assert!(
            errors[2].contains(&format!("(instruction `{insn2}`)")),
            "{target}: {}",
            errors[2]
        );
    }
}

/// The warning lines of a unit that assembles, under `flags`.
fn assembly_warnings(target: &str, name: &str, body: &str, flags: &[&str]) -> Vec<String> {
    let d = dir(&format!("warnings-{target}-{name}"));
    write(&d, name, body);
    let target = format!("--target={target}");
    let args = [&["-q", "-c", &target, name, "-o", "u.o"][..], flags].concat();
    let text = run_ok(&d, &args);
    (text.lines())
        .filter(|l| l.contains(" warning: "))
        .map(String::from)
        .collect()
}

/// A memory operand that neither a suffix nor a register sizes takes a
/// default width; where the instruction has more than one, the statement
/// is reported with the form encoded. A width the mode fixes (the stack
/// group) or the instruction's only width is no choice.
#[test]
fn a_defaulted_memory_operand_width_is_reported_with_the_form_encoded() {
    let body = "\t.text\n\t.globl f\nf:\n\tinc (%rax)\n\tincq (%rax)\n\tinc %eax\n\
                \tpush (%rax)\n\tfld (%rax)\n\tfldcw (%rax)\n\tlods (%rsi), %al\n\
                \tlods (%rsi)\n\tret\n";
    let warnings = assembly_warnings("linux-x64", "w.s", body, &[]);
    assert_eq!(
        error_positions(&warnings),
        ["w.s:4: warning", "w.s:8: warning", "w.s:11: warning"],
        "{warnings:#?}"
    );
    for (w, form) in warnings.iter().zip(["incl", "flds", "lodsl"]) {
        assert!(
            w.ends_with(&format!("encoded as `{form}` [B5003] [-Wasm-operand-size]")),
            "{w}"
        );
    }
    let quiet = assembly_warnings("linux-x64", "w.s", body, &["-Wno-asm-operand-size"]);
    assert!(quiet.is_empty(), "{quiet:#?}");
    let d = dir("operand-size-werror");
    write(&d, "w.s", body);
    let (ok, text) = run(
        &d,
        &[
            "-q",
            "-c",
            "--target=linux-x64",
            "-Werror=asm-operand-size",
            "w.s",
            "-o",
            "u.o",
        ],
    );
    assert!(!ok && text.contains("w.s:4: error"), "{text}");
}

/// `.warning` reports its text at its line and assembly goes on, also in a
/// conditional over section labels, which the layout values; `.error`
/// reports its text and fails the unit.
#[test]
fn warning_and_error_directives_report_their_text() {
    for target in ["linux-x64", "linux-aarch64"] {
        let body = "\t.text\n\t.globl f\nf:\n\t.warning \"check the table\"\n\tret\n";
        let warnings = assembly_warnings(target, "w.s", body, &[]);
        assert_eq!(error_positions(&warnings), ["w.s:4: warning"], "{target}");
        assert!(
            warnings[0].ends_with("`.warning` check the table [B5004] [-Wasm-warning]"),
            "{target}: {}",
            warnings[0]
        );
        let body = "\t.text\n\t.globl f\nf:\n\tnop\n1:\n\t.if 1b - f > 0\n\
                    \t.warning \"past the start\"\n\t.endif\n\tret\n";
        let warnings = assembly_warnings(target, "d.s", body, &[]);
        assert_eq!(error_positions(&warnings), ["d.s:7: warning"], "{target}");
        assert!(
            warnings[0].contains("`.warning` past the start"),
            "{target}: {}",
            warnings[0]
        );
        let body = "\t.text\n\t.globl f\nf:\n\t.error \"the table is full\"\n\tret\n";
        let errors = assembly_errors(target, "e.s", body, &[]);
        assert_eq!(error_positions(&errors), ["e.s:4: error"], "{target}");
        assert!(
            errors[0].contains("`.error` the table is full"),
            "{target}: {}",
            errors[0]
        );
    }
}

/// An `asm` statement's assembler warnings are reported at the statement,
/// in a function body and at file scope.
#[test]
fn an_asm_statement_reports_its_assembler_warnings_at_its_line() {
    let src = "void f(int *p)\n{\n    __asm__(\"inc %0\" : \"+m\"(*p));\n\
               __asm__(\".warning \\\"in a body\\\"\");\n}\n\
               __asm__(\".globl g\\ng:\\n\\tinc (%rax)\\n\\tret\\n\");\n";
    let d = dir("asm-statement-warnings");
    write(&d, "u.c", src);
    let text = run_ok(&d, &["-q", "-c", "--target=linux-x64", "u.c", "-o", "u.o"]);
    let warnings: Vec<&str> = text.lines().filter(|l| l.contains(" warning: ")).collect();
    let at = |line: &str, tail: &str| {
        warnings
            .iter()
            .any(|w| w.starts_with(&format!("u.c:{line}:")) && w.ends_with(tail))
    };
    assert!(
        at("3", "encoded as `incl` [B5003] [-Wasm-operand-size]"),
        "{text}"
    );
    assert!(
        at("4", "`.warning` in a body [B5004] [-Wasm-warning]"),
        "{text}"
    );
    assert!(
        at("6", "encoded as `incl` [B5003] [-Wasm-operand-size]"),
        "{text}"
    );
    assert_eq!(warnings.len(), 3, "{text}");
}

/// An error follows the preprocessor's line markers back to its line's file.
#[test]
fn a_preprocessed_unit_reports_the_line_of_the_original_file() {
    for (target, mov, bad, bad_in_header) in [
        ("linux-x64", "movq $ONE, %rax", "frob %rax", "frobh %rcx"),
        ("linux-aarch64", "mov x0, #ONE", "frob x0", "frobh x1"),
    ] {
        let header = format!("/* constants\n   of the unit */\n#define ONE 1\n\t{bad_in_header}\n");
        let body = format!("#include \"defs.h\"\n\n\n\t.text\nf:\n\t{mov}\n\t{bad}\n\tret\n");
        let errors = assembly_errors(target, "unit.S", &body, &[("defs.h", &header)]);
        assert_eq!(
            error_positions(&errors),
            ["defs.h:4: error", "unit.S:7: error"],
            "{target}: {errors:#?}"
        );
    }
}

/// An expansion's error is reported at its body line, a macro's with a note
/// per invocation, innermost first; markers apply as of the definition.
#[test]
fn an_error_in_an_expansion_is_reported_at_its_body_line() {
    let body = ".macro inner\n\tbogus_in\n.endm\n.macro outer\n\tnop\n\tinner\n.endm\n\touter\n\
                .rept 2\n\tbogus_rept\n.endr\n.irp r, a, b\n\tbogus_\\r\n.endr\n";
    let marked = "# 1 \"orig.S\"\n# 1 \"<built-in>\"\n# 1 \"orig.S\"\n\n\n.macro m\n\tbogus_m\n\
                  .endm\n# 10 \"orig.S\"\n\tm\n";
    for target in ["linux-x64", "linux-aarch64"] {
        let errors = assembly_errors(target, "n.s", body, &[]);
        assert_eq!(
            error_positions(&errors),
            [
                "n.s:2: error",
                "n.s:6: note",
                "n.s:8: note",
                "n.s:10: error",
                "n.s:10: error",
                "n.s:13: error",
                "n.s:13: error"
            ],
            "{target}: {errors:#?}"
        );
        assert!(
            errors[0].contains("(instruction `bogus_in`)"),
            "{}",
            errors[0]
        );
        assert!(
            errors[1].ends_with("note: macro invoked from here"),
            "{}",
            errors[1]
        );
        assert!(errors[6].contains("`bogus_b`"), "{}", errors[6]);
        let errors = assembly_errors(target, "m.s", marked, &[]);
        assert_eq!(
            error_positions(&errors),
            ["orig.S:4: error", "orig.S:10: note"],
            "{target}: {errors:#?}"
        );
    }
}

/// A count or a location counter past what a section holds is an error at
/// its line, and nothing is laid out for it: a label's and a relocation's
/// offset in a section have 32 bits. An `.org` target keeps all its bits,
/// and a repeat of nothing expands to nothing however often.
#[test]
fn a_size_past_the_section_limit_is_an_error_at_its_line() {
    for target in ["linux-x64", "linux-aarch64"] {
        for (name, body, at, what) in [
            (
                "fill.s",
                "\t.text\n\t.fill 0x400000000, 1, 0\n",
                "fill.s:2: error",
                "would hold 0x400000000 bytes",
            ),
            (
                "space.s",
                "\t.data\n\t.byte 1\n\t.space 0x100000000\n",
                "space.s:3: error",
                "would hold 0x100000001 bytes",
            ),
            (
                "org.s",
                "\t.data\n\t.byte 1\n\t.org 0x100001000\n\t.byte 2\n",
                "org.s:3: error",
                "would hold 0x100001000 bytes",
            ),
            (
                "rept.s",
                "\t.data\n\t.rept 0x7fffffffffff\n\t.byte 1\n\t.endr\n",
                "rept.s:2: error",
                "`.rept 0x7fffffffffff` expands",
            ),
        ] {
            let errors = assembly_errors(target, name, body, &[]);
            assert_eq!(error_positions(&errors), [at], "{target}: {errors:#?}");
            assert!(errors[0].contains(what), "{target}: {}", errors[0]);
        }
        let d = dir(&format!("limits-{target}"));
        let body = "\t.data\n\t.rept 0x7fffffffffff\n\t.endr\n\t.byte 7\n\t.org 0x1000\n\
                    \t.fill 16, 4, 0x11223344\n\t.space 5\n";
        write(&d, "ok.s", body);
        let object = format!("--target={target}");
        run_ok(&d, &["-q", "-c", &object, "ok.s", "-o", "ok.o"]);
        let data = section_data(&std::fs::read(d.join("ok.o")).unwrap(), ".data");
        assert_eq!(data.len(), 0x1000 + 64 + 5, "{target}");
        assert_eq!(
            (data[0], &data[0x1000..0x1004]),
            (7, &[0x44, 0x33, 0x22, 0x11][..])
        );
    }
}

/// The layout's errors are each reported at their lines too.
#[test]
fn every_layout_error_is_reported_at_its_line() {
    for target in ["linux-x64", "linux-aarch64"] {
        let body = "\t.data\na:\n\t.byte 1\n\t.org 0\n\t.byte 2\n\t.size a, 1 / 0\n1:\t.byte 3\n2:\n\
                    \t.if (2b - 1b) != 0\n\t.error \"one byte\"\n\t.endif\n";
        let errors = assembly_errors(target, "lay.s", body, &[]);
        assert_eq!(
            error_positions(&errors),
            ["lay.s:4: error", "lay.s:6: error", "lay.s:10: error"],
            "{target}: {errors:#?}"
        );
        assert!(
            errors[0].contains("`.org` moves backwards"),
            "{}",
            errors[0]
        );
        let sets = "\t.data\nx:\n\t.byte 1\n\t.set a, x * 2\n\t.byte 2\n\t.set b, . * 3\n";
        let errors = assembly_errors(target, "sets.s", sets, &[]);
        assert_eq!(
            error_positions(&errors),
            ["sets.s:4: error", "sets.s:6: error"],
            "{target}: {errors:#?}"
        );
    }
}

/// A unit in Intel syntax: registers and immediates bare, the
/// destination first, `size ptr` memory with a segment, a scaled index and a
/// RIP base, `offset`, an equated constant, MASM's `0FFh`, a character
/// constant, extending moves from memory, a size `ptr` gives where no
/// register does, indirect branches, AVX-512 decorations, prefixes, and a
/// return to AT&T syntax.
const INTEL_UNIT: &str = ".intel_syntax noprefix
.set K, 24
.text
.globl f
f:
    push rbp
    mov rbp, rsp
    mov eax, 1
    mov rax, qword ptr [rdi]
    mov qword ptr [rdi + 8], rax
    mov dword ptr [rdi + rcx*4 - 16], 7
    mov byte ptr [rdi], 0FFh
    add qword ptr [rsp + K], 1
    lea rax, [rip + g]
    lea rcx, [rax + rdx*8]
    mov rax, qword ptr fs:[0x28]
    movzx eax, byte ptr [rsi]
    movsx rax, word ptr [rsi]
    movsxd rax, dword ptr [rsi]
    movzx edi, ah
    movsx eax, bh
    mov ch, dl
    add dh, 3
    enter 32, 1
    and r8, NOT 15
    mov eax, (3 SHL 4) or 1
    mov ecx, 12 MOD 5
    mov edx, 64 SHR 2 XOR 1
    mov esi, [(r11 + 0) + 4 * rsi]
    mov [((rsp + K) + 1 * 8)], r11d
    lea rax, [(rax + rcx*2) + 3]
    cqo
    imul rax, qword ptr [rbx], 8
    shl dword ptr [rax], cl
    shld qword ptr [rsi], rbx, 3
    crc32 eax, byte ptr [rax]
    sete byte ptr [rdx]
    mov rax, offset g
    mov al, 'a'
    call g
    call qword ptr [rip + g@GOTPCREL]
    jmp qword ptr [rax + 8]
    jne 1f
    xor eax, eax
1:  cvtsi2sd xmm0, dword ptr [rax]
    fld qword ptr [rax]
    fild word ptr [rsi + 8]
    fistp qword ptr [rdi]
    fsub st(3), st
    fdivp st(2), st
    fsubp
    fadd st, st(1)
    vpaddd ymm0, ymm1, ymmword ptr [rax]
    vcvtpd2ps xmm0, ymmword ptr [rax]
    vcvttpd2dq xmm1, xmmword ptr [rax + 8]
    vcvtqq2ps xmm0, ymmword ptr [rax]
    vcvtpd2udq xmm2, xmmword ptr [rax]
    vcvtpd2ph xmm3, zmmword ptr [rax]
    vcvtph2psx zmm0, ymmword ptr [rax]
    vaddps zmm0{k1}{z}, zmm1, dword ptr [rax]{1to16}
    lock xadd dword ptr [rdx], eax
    rep movsb
    ret
.att_syntax
    movq %rax, %rbx
.data
g: .quad 0
";

/// The same unit in AT&T syntax.
const ATT_UNIT: &str = ".set K, 24
.text
.globl f
f:
    push %rbp
    mov %rsp, %rbp
    mov $1, %eax
    movq (%rdi), %rax
    movq %rax, 8(%rdi)
    movl $7, -16(%rdi,%rcx,4)
    movb $0xFF, (%rdi)
    addq $1, K(%rsp)
    lea g(%rip), %rax
    lea (%rax,%rdx,8), %rcx
    movq %fs:0x28, %rax
    movzbl (%rsi), %eax
    movswq (%rsi), %rax
    movslq (%rsi), %rax
    movzbl %ah, %edi
    movsbl %bh, %eax
    movb %dl, %ch
    addb $3, %dh
    enter $32, $1
    and $~15, %r8
    mov $((3 << 4) | 1), %eax
    mov $(12 % 5), %ecx
    mov $(64 >> 2 ^ 1), %edx
    movl (%r11,%rsi,4), %esi
    movl %r11d, K+8(%rsp)
    leaq 3(%rax,%rcx,2), %rax
    cqto
    imulq $8, (%rbx), %rax
    shll %cl, (%rax)
    shldq $3, %rbx, (%rsi)
    crc32b (%rax), %eax
    sete (%rdx)
    mov $g, %rax
    mov $'a', %al
    call g
    call *g@GOTPCREL(%rip)
    jmp *8(%rax)
    jne 1f
    xor %eax, %eax
1:  cvtsi2sdl (%rax), %xmm0
    fldl (%rax)
    filds 8(%rsi)
    fistpll (%rdi)
    fsubr %st, %st(3)
    fdivrp %st, %st(2)
    fsubrp
    fadd %st(1), %st
    vpaddd (%rax), %ymm1, %ymm0
    vcvtpd2psy (%rax), %xmm0
    vcvttpd2dqx 8(%rax), %xmm1
    vcvtqq2psy (%rax), %xmm0
    vcvtpd2udqx (%rax), %xmm2
    vcvtpd2phz (%rax), %xmm3
    vcvtph2psx (%rax), %zmm0
    vaddps (%rax){1to16}, %zmm1, %zmm0{%k1}{z}
    lock xadd %eax, (%rdx)
    rep movsb
    ret
    movq %rax, %rbx
.data
g: .quad 0
";

/// `.intel_syntax noprefix` assembles to the object its AT&T spelling does,
/// in a `.s` file and in `asm` statements, inline ones with operands
/// included.
#[test]
fn intel_syntax_assembles_as_its_att_spelling() {
    let d = dir("intel-syntax");
    let mut objects = Vec::new();
    for (name, body) in [("i.s", INTEL_UNIT), ("a.s", ATT_UNIT)] {
        write(&d, name, body);
        let obj = name.replace(".s", ".o");
        run_ok(&d, &["-q", "--target=linux-x64", "-c", name, "-o", &obj]);
        objects.push(std::fs::read(d.join(&obj)).expect("read object"));
    }
    assert!(
        objects[0] == objects[1],
        "the Intel and AT&T objects differ"
    );
    let inline = |template: &str| {
        format!(
            "int f(int x) {{ int r; __asm__({template} : \"=r\"(r) : \"r\"(x) : \"eax\"); return r; }}\n"
        )
    };
    let intel_c = inline(
        "\".intel_syntax noprefix\\n\\tlea eax, [rdi + rdi*2 + 7]\\n\\t.att_syntax\\n\\tmovl %%eax, %0\"",
    );
    let att_c = inline("\"leal 7(%%rdi,%%rdi,2), %%eax\\n\\tmovl %%eax, %0\"");
    let mut texts = Vec::new();
    for (name, body) in [("i.c", intel_c), ("a.c", att_c)] {
        write(&d, name, &body);
        let obj = name.replace(".c", ".o");
        run_ok(
            &d,
            &["-q", "--target=linux-x64", "-O", "-c", name, "-o", &obj],
        );
        texts.push(text_bytes(
            &std::fs::read(d.join(&obj)).expect("read object"),
        ));
    }
    assert_eq!(texts[0], texts[1]);
}

/// An Intel-syntax statement that names no instruction operand is reported
/// at its line, as is an `.att_syntax` mode badc does not read.
#[test]
fn intel_syntax_reports_what_it_cannot_restate() {
    let d = dir("intel-syntax-errors");
    write(
        &d,
        "bad.s",
        ".intel_syntax noprefix\n.text\nmov eax, [rax + rbx + rcx]\n.att_syntax noprefix\n",
    );
    let (ok, text) = run(
        &d,
        &["-q", "--target=linux-x64", "-c", "bad.s", "-o", "bad.o"],
    );
    assert!(!ok, "{text}");
    assert!(
        text.contains("bad.s:3:") && text.contains("adds three registers"),
        "{text}"
    );
    assert!(
        text.contains("bad.s:4:") && text.contains("`.att_syntax noprefix`"),
        "{text}"
    );
}

/// AT&T `shld` and `shrd` take a memory destination and `shrd` an immediate
/// count; an unsized memory operand takes the width of the register beside
/// it but a shift's `%cl` count, or the one width the instruction has.
#[test]
fn double_shifts_and_sole_width_memory_assemble() {
    let d = dir("double-shift");
    write(
        &d,
        "s.s",
        ".text\nshldw %cl, %bx, (%rsi)\nshld %cl, %ebx, (%rsi)\nshrdq $5, %r9, 8(%rax)\n\
         shrd $5, %r9, %r10\nsete (%rdx)\nsetnz 3(%rax)\n",
    );
    run_ok(&d, &["-q", "--target=linux-x64", "-c", "s.s", "-o", "s.o"]);
    let text = text_bytes(&std::fs::read(d.join("s.o")).expect("read object"));
    assert_eq!(
        text,
        [
            0x66, 0x0f, 0xa5, 0x1e, 0x0f, 0xa5, 0x1e, 0x4c, 0x0f, 0xac, 0x48, 0x08, 0x05, 0x4d,
            0x0f, 0xac, 0xca, 0x05, 0x0f, 0x94, 0x02, 0x0f, 0x95, 0x40, 0x03
        ]
    );
}

/// `(type, symbol name, addend)` of every entry of a named RELA section.
fn relocs_by_symbol(bytes: &[u8], want: &str) -> Vec<(u32, String, i64)> {
    let u16at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let syms = sym_table(bytes);
    let shoff = u64at(0x28) as usize;
    let (shentsize, shnum, shstrndx) = (u16at(0x3a), u16at(0x3c), u16at(0x3e));
    let names = u64at(shoff + shstrndx * shentsize + 0x18) as usize;
    let sections: Vec<String> = (0..shnum)
        .map(|i| {
            let n = names + u32at(shoff + i * shentsize);
            let end = bytes[n..].iter().position(|&b| b == 0).unwrap();
            String::from_utf8_lossy(&bytes[n..n + end]).into_owned()
        })
        .collect();
    let Some(i) = sections.iter().position(|n| n == want) else {
        return Vec::new();
    };
    let sh = shoff + i * shentsize;
    let (off, size) = (u64at(sh + 0x18) as usize, u64at(sh + 0x20) as usize);
    (0..size)
        .step_by(24)
        .map(|e| {
            let info = u64at(off + e + 8);
            let (name, _, shndx, _, _) = &syms[(info >> 32) as usize];
            // A section symbol carries no name of its own; it reads as its
            // section's.
            let name = match name.is_empty() {
                true => sections[*shndx as usize].clone(),
                false => name.clone(),
            };
            (
                (info & 0xffff_ffff) as u32,
                name,
                u64at(off + e + 16) as i64,
            )
        })
        .collect()
}

/// A relocation an operator writes (`@GOTPCREL`) against a label
/// the unit defines names the label, not its section plus its offset: the
/// addend of a GOT relocation applies to the slot, so the section's slot
/// stepped by the offset would read another entry. A `.L` temporary so
/// referenced stays in the symbol table. A plain reference still reduces
/// to the section.
#[test]
fn operator_relocations_name_a_local_label() {
    let d = dir("got-local");
    write(
        &d,
        "g.s",
        ".text\n.globl f\nf:\n    call g\n    call *g@GOTPCREL(%rip)\n    \
         movq .Lh@GOTPCREL(%rip), %rax\n    ret\n\
         .data\npad: .quad 0\ng: .quad 0\n.Lh: .quad 0\n",
    );
    run_ok(&d, &["-q", "--target=linux-x64", "-c", "g.s", "-o", "g.o"]);
    let bytes = std::fs::read(d.join("g.o")).unwrap();
    let (pc32, gotpcrelx, rex_gotpcrelx) = (2, 41, 42);
    assert_eq!(
        relocs_by_symbol(&bytes, ".rela.text"),
        [
            (pc32, String::from(".data"), 4),
            (gotpcrelx, String::from("g"), -4),
            (rex_gotpcrelx, String::from(".Lh"), -4),
        ]
    );
}

/// The aarch64 GOT access -- `adrp :got:` and `ldr :got_lo12:`, the `#`
/// optional -- names its symbol, a local label's own among them, since the
/// slot belongs to the symbol. A plain reference to the label still reduces
/// to its section.
#[test]
fn aarch64_got_accesses_name_their_symbol() {
    let d = dir("a64-got");
    write(
        &d,
        "g.s",
        ".text\n.globl f\nf:\n    adrp x0, :got:g\n    ldr x0, [x0, :got_lo12:g]\n    \
         adrp x1, :got:lab\n    ldr x1, [x1, #:got_lo12:lab]\n    adrp x2, lab\n    ret\n\
         lab:\n    ret\n",
    );
    run_ok(
        &d,
        &["-q", "--target=linux-aarch64", "-c", "g.s", "-o", "g.o"],
    );
    let bytes = std::fs::read(d.join("g.o")).unwrap();
    let (page, got_page, got_lo12) = (275, 311, 312);
    assert_eq!(
        relocs_by_symbol(&bytes, ".rela.text"),
        [
            (got_page, String::from("g"), 0),
            (got_lo12, String::from("g"), 0),
            (got_page, String::from("lab"), 0),
            (got_lo12, String::from("lab"), 0),
            (page, String::from(".text"), 0x18),
        ]
    );
    // The slot holds a 64-bit address, read by `ldr Xt` alone.
    for (body, op) in [
        ("add x0, x0, :got:g", ":got:"),
        ("ldr w0, [x0, :got_lo12:g]", ":got_lo12:"),
    ] {
        write(&d, "e.s", &format!(".text\nf:\n    {body}\n"));
        let (ok, err) = run(
            &d,
            &["-q", "--target=linux-aarch64", "-c", "e.s", "-o", "e.o"],
        );
        assert!(
            !ok && err.contains(&format!("`{op}` operand outside")),
            "{body}: {err}"
        );
    }
}

/// A symbol name in double quotes (the GNU as manual, "Symbol Names") is read
/// in instruction operands, label definitions and directives on x86-64 and
/// AArch64.
#[test]
fn quoted_symbol_operands_and_labels_assemble_on_both_arches() {
    let d = dir("quoted-sym");
    write(
        &d,
        "x64.s",
        ".text\n.globl f, \"a-b\"\n.type f, @function\nf:\n\
         \taddsd \".Lfp0\"(%rip), %xmm0\n\
         \tmovq \"ext-val\"(%rip), %rax\n\
         \tcall \"a-b\"\n\
         \tret\n\
         .size f, . - f\n\
         \"a-b\":\n\tret\n\
         .size \"a-b\", . - \"a-b\"\n\
         .section .rodata\n.p2align 3\n.Lfp0:\n\t.quad 4609434218613702656\n",
    );
    run_ok(
        &d,
        &["-q", "--target=linux-x64", "-c", "x64.s", "-o", "x64.o"],
    );
    let x64 = std::fs::read(d.join("x64.o")).unwrap();
    let (pc32, plt32) = (2, 4);
    assert_eq!(
        relocs_by_symbol(&x64, ".rela.text"),
        [
            (pc32, String::from(".rodata"), -4),
            (pc32, String::from("ext-val"), -4),
            (plt32, String::from("a-b"), -4),
        ]
    );

    write(
        &d,
        "a64.s",
        ".text\n.globl f, \"a-b\"\n.type f, @function\nf:\n\
         \tadrp x0, \".Lfp0\"\n\
         \tadd x0, x0, #:lo12:\".Lfp0\"\n\
         \tadrp x1, \"ext-val\"\n\
         \tldr x1, [x1, #:lo12:\"ext-val\"]\n\
         \tbl \"a-b\"\n\
         \tret\n\
         \"a-b\":\n\tret\n\
         .section .rodata\n.p2align 3\n.Lfp0:\n\t.quad 4609434218613702656\n",
    );
    run_ok(
        &d,
        &["-q", "--target=linux-aarch64", "-c", "a64.s", "-o", "a64.o"],
    );
    let a64 = std::fs::read(d.join("a64.o")).unwrap();
    let (adrp, add_lo12, ldst64_lo12, call26) = (275, 277, 286, 283);
    assert_eq!(
        relocs_by_symbol(&a64, ".rela.text"),
        [
            (adrp, String::from(".rodata"), 0),
            (add_lo12, String::from(".rodata"), 0),
            (adrp, String::from("ext-val"), 0),
            (ldst64_lo12, String::from("ext-val"), 0),
            (call26, String::from("a-b"), 0),
        ]
    );
}

/// On a PE target a section named with no flags takes the characteristics of
/// its special section in PE/COFF, a grouped `name$suffix` its `name`'s:
/// `.rdata` and `.rdata$zz` read-only data, `.text$mn` code. A reference into
/// each links, and the image's `.rdata` is readable and not writable.
#[test]
fn pe_special_sections_take_their_characteristics() {
    let d = dir("pe-special-sections");
    let src = write(
        &d,
        "a.S",
        "    .section .text$mn\n    .globl f\nf:\n\
         #if defined(__x86_64__)\n\
             lea one(%rip), %rax\n    lea two(%rip), %rcx\n    ret\n\
         #else\n\
             adrp x0, one\n    add x0, x0, :lo12:one\n    adrp x1, two\n    ret\n\
         #endif\n\
             .section .rdata\none:\n    .short 1\n\
             .section .rdata$zz\ntwo:\n    .short 2\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let image = d.join(format!("a-{target}.efi"));
        let out = Command::new(badc())
            .arg(format!("--target={target}"))
            .args(["--subsystem=efi_application", "--entry=f"])
            .arg(&src)
            .arg("-o")
            .arg(&image)
            .output()
            .expect("run badc");
        assert!(
            out.status.success(),
            "{target}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let pe = std::fs::read(&image).unwrap();
        let at =
            |o: usize, n: usize| u32::from_le_bytes(pe[o..o + 4].try_into().unwrap()) as usize & n;
        let hdr = at(0x3c, usize::MAX);
        let count = u16::from_le_bytes(pe[hdr + 6..hdr + 8].try_into().unwrap()) as usize;
        let opt = u16::from_le_bytes(pe[hdr + 20..hdr + 22].try_into().unwrap()) as usize;
        let rdata = (0..count)
            .map(|i| hdr + 24 + opt + i * 40)
            .find(|&s| pe[s..s + 8].starts_with(b".rdata"))
            .unwrap_or_else(|| panic!("{target}: no .rdata section"));
        let flags = at(rdata + 36, usize::MAX) as u32;
        assert_eq!(flags & 0xc000_0000, 0x4000_0000, "{target}: {flags:#x}");
    }
}

/// `.double` lays each operand's IEEE 754 binary64 encoding and `.float` /
/// `.single` its binary32 encoding, little-endian, in code and data
/// sections alike.
#[test]
fn floating_point_data_directives_lay_their_ieee_encodings() {
    let d = dir("float-data");
    let data = "c:\n\t.double 0.01\n\t.data\n\t.float 1.5, -0.0\n\
                \t.section .rodata\n\t.double -1, inf\n\t.single 0.1\n";
    for (target, code, text_len) in [
        ("linux-x64", "\tmovsd c(%rip), %xmm0\n\tret\n", 9),
        ("linux-aarch64", "\tldr d0, c\n\tret\n", 8),
    ] {
        write(&d, "f.s", &format!("\t.text\n\t.globl f\nf:\n{code}{data}"));
        run_ok(&d, &["-q", "-c", &format!("--target={target}"), "f.s"]);
        let obj = std::fs::read(d.join("f.o")).unwrap();
        let text = section_data(&obj, ".text");
        assert_eq!(
            text[text_len..],
            [0x7b, 0x14, 0xae, 0x47, 0xe1, 0x7a, 0x84, 0x3f],
            "{target}"
        );
        assert_eq!(
            section_data(&obj, ".data"),
            [0, 0, 0xc0, 0x3f, 0, 0, 0, 0x80],
            "{target}"
        );
        let rodata = section_data(&obj, ".rodata");
        assert_eq!(rodata[..8], (-1f64).to_le_bytes(), "{target}");
        assert_eq!(rodata[8..16], f64::INFINITY.to_le_bytes(), "{target}");
        assert_eq!(rodata[16..], 0.1f32.to_le_bytes(), "{target}");
    }
    write(&d, "bad.s", "\t.data\n\t.double sym\n");
    let (ok, text) = run(&d, &["-q", "-c", "--target=linux-x64", "bad.s"]);
    assert!(
        !ok && text.contains("not a floating-point constant"),
        "{text}"
    );
}
