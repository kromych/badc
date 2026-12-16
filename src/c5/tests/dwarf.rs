//! End-to-end DWARF-validation tests: compile a fixture with badc,
//! drop the Mach-O binary into a temp dir, then run `lldb --batch`
//! against it and assert the type-tree output matches the expected
//! shape. Cover per-c5-tag base-type DIEs, pointer-type chains,
//! struct DIEs with member offsets, and the multi-TU line-program
//! file table against regressions.
//!
//! Gated to macOS for the same reason `native.rs` is: the produced
//! binary is a Mach-O the host loader will accept. lldb has to be
//! on `PATH`; if it isn't, the tests skip with a printed note rather
//! than fail.

#![cfg(target_os = "macos")]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{CompileOptions, Compiler, Target};

/// Compile the inline source with the standard prelude and write
/// an ad-hoc-signed Mach-O into a unique temp file. The path is
/// returned so callers can hand it to lldb; the caller is
/// responsible for cleanup (`remove_image` at the bottom of each
/// test).
fn build_signed_mach_o(src: &str, stem: &str) -> PathBuf {
    build_signed_mach_o_opt(src, stem, false)
}

fn build_signed_mach_o_opt(src: &str, stem: &str, optimize: bool) -> PathBuf {
    let mut program = Compiler::new(super::with_prelude(src))
        .compile()
        .unwrap_or_else(|e| panic!("compile failed for {stem}: {e}"));
    // Set source_path so the CU's DW_AT_name is a real string
    // rather than `<unknown>`; lldb prefers a non-empty CU name
    // when listing types.
    program.source_path = format!("{stem}.c");
    let mut options = crate::NativeOptions::new().with_debug_info(true);
    if optimize {
        options = options.with_optimize();
    }
    let emit = crate::emit_native_reporting(program, Target::MacOSAarch64, options, None)
        .unwrap_or_else(|e| panic!("emit_native_reporting failed for {stem}: {e}"));
    write_executable(stem, &emit.image, emit.dsym.as_deref())
}

/// Write `image` to a unique temp file, executable, and its dSYM where a
/// debugger looks for it: `<image>.dSYM/Contents/Resources/DWARF/<image>`.
fn write_executable(stem: &str, image: &[u8], dsym: Option<&[u8]>) -> PathBuf {
    let path = super::unique_temp_path("badc-dwarf", stem, ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(image).expect("write temp file");
    }
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(&path).unwrap().permissions();
    perms.set_mode(perms.mode() | 0o111);
    std::fs::set_permissions(&path, perms).unwrap();
    if let Some(dsym) = dsym {
        let file = debug_file(&path);
        std::fs::create_dir_all(file.parent().unwrap()).expect("create dSYM");
        std::fs::write(file, dsym).expect("write dSYM");
    }
    path
}

fn dsym_bundle(path: &Path) -> PathBuf {
    let mut bundle = path.as_os_str().to_owned();
    bundle.push(".dSYM");
    bundle.into()
}

/// The file holding the DWARF of the image at `path`.
fn debug_file(path: &Path) -> PathBuf {
    let name = path.file_name().expect("image file name");
    dsym_bundle(path)
        .join("Contents/Resources/DWARF")
        .join(name)
}

/// Best-effort removal of an image `write_executable` wrote.
fn remove_image(path: &Path) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir_all(dsym_bundle(path));
}

/// Run `lldb --batch -o '<cmd>' ... <path>` and return its stdout.
/// `None` when lldb is missing on PATH (the test should `return`
/// rather than fail in that case so CI lanes without the
/// developer-tools install still run green).
fn lldb_batch(path: &Path, commands: &[&str]) -> Option<String> {
    let mut cmd = Command::new("lldb");
    cmd.arg("--batch");
    for c in commands {
        cmd.arg("-o").arg(c);
    }
    cmd.arg(path);
    let out = match cmd.output() {
        Ok(o) => o,
        Err(_) => return None,
    };
    // Shown with a failing test's output: a launch that fails reports only here.
    if !out.status.success() || !out.stderr.is_empty() {
        eprintln!(
            "lldb {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Run `dwarfdump --debug-info <path>` and return its stdout.
/// Used for tests that need to inspect DIE shape directly --
/// pointer / array types have no `DW_AT_name`, so lldb's
/// `image lookup -t` can't always reach them. `None` when
/// dwarfdump is missing on PATH.
fn dwarfdump_debug_info(path: &Path) -> Option<String> {
    let out = Command::new("dwarfdump")
        .arg("--debug-info")
        .arg(debug_file(path))
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Run `dwarfdump --debug-line <path>` and return its stdout.
/// Used to inspect the line program directly -- specifically, to
/// confirm a multi-TU link produced one file-table entry per
/// translation-unit `.c` file and that the line program references
/// each one. `None` when dwarfdump is missing on PATH.
/// Disassemble a single function by name via lldb. Returns its
/// instruction listing, or `None` when lldb is missing or the symbol
/// is absent. Used to inspect prologue / epilogue shape.
fn lldb_disasm(path: &Path, func: &str) -> Option<String> {
    let out = Command::new("lldb")
        .args([
            "-b",
            "-o",
            &alloc::format!("disassemble --name {func}"),
            "-o",
            "quit",
        ])
        .arg(path)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if text.contains("<+0>") {
        Some(text)
    } else {
        None
    }
}

fn dwarfdump_debug_line(path: &Path) -> Option<String> {
    let out = Command::new("dwarfdump")
        .arg("--debug-line")
        .arg(debug_file(path))
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Run `dwarfdump --debug-frame <path>` to inspect the CFI
/// section directly. CFI lives outside `.debug_info` -- it has
/// its own `.debug_frame` (ELF / Mach-O `__debug_frame`)
/// section -- so the type-tree dumper above can't see it.
fn dwarfdump_debug_frame(path: &Path) -> Option<String> {
    let out = Command::new("dwarfdump")
        .arg("--debug-frame")
        .arg(debug_file(path))
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[test]
fn lldb_resolves_distinct_base_types() {
    let path = build_signed_mach_o(
        r#"
        int main() {
            char c; unsigned char uc; short s; unsigned short us;
            int i; unsigned int ui;
            long l; unsigned long ul;
            long long ll; unsigned long long ull;
            float f; double d;
            c = 1; uc = 2; s = 3; us = 4; i = 5; ui = 6;
            l = 7; ul = 8; ll = 9; ull = 10;
            f = 11.5; d = 12.5;
            return c + uc + s + us + i + (int)ui + (int)l + (int)ul
                 + (int)ll + (int)ull + (int)f + (int)d;
        }
        "#,
        "base_types",
    );
    let Some(out) = lldb_batch(
        &path,
        &[
            "image lookup -t int",
            "image lookup -t double",
            "image lookup -t \"long long\"",
            "image lookup -t \"unsigned int\"",
        ],
    ) else {
        eprintln!("lldb not on PATH -- skipping base-type DWARF smoke test");
        remove_image(&path);
        return;
    };
    // Each lookup should report a real type, not "0 matches found".
    for needle in [
        "byte-size = 4", // int
        "byte-size = 8", // double / long long
        "long long",     // explicit name match
        "unsigned int",  // signedness rendering
    ] {
        assert!(
            out.contains(needle),
            "lldb output missing `{needle}`:\n{out}"
        );
    }
    remove_image(&path);
}

#[test]
fn dwarfdump_emits_pointer_chains() {
    // `DW_TAG_pointer_type` DIEs carry no `DW_AT_name`, so
    // lldb's `image lookup -t` can't address them by spelling
    // (`int *` looks up the type-tree leaf, not the pointer
    // wrapper). Read the chain straight out of `.debug_info`
    // via `dwarfdump` so the assertions pin down the actual
    // bytes the emitter produced.
    let path = build_signed_mach_o(
        r#"
        int main(int argc, char **argv) {
            int i = 0; int *pi = &i; int **ppi = &pi;
            // Touch every level so the optimizer can't drop them.
            **ppi = 1;
            return argc + i + (int)(long)pi + (int)(long)ppi + (int)(long)argv;
        }
        "#,
        "pointer_chains",
    );
    let Some(out) = dwarfdump_debug_info(&path) else {
        eprintln!("dwarfdump not on PATH -- skipping pointer-chain DWARF smoke test");
        remove_image(&path);
        return;
    };
    // Pre-1B output had every pointer-typed local routing through
    // a single `void *` base DIE, so the dump contained no
    // `DW_TAG_pointer_type` at all. After 1B every (leaf, depth)
    // gets its own DIE; dwarfdump prints the resolved chain in
    // the `DW_AT_type` line as `"int *"`, `"int **"`, etc.
    let n_pointer_dies = out.matches("DW_TAG_pointer_type").count();
    assert!(
        n_pointer_dies >= 2,
        "expected at least two DW_TAG_pointer_type DIEs (int* and int**), got {n_pointer_dies}:\n{out}"
    );
    assert!(
        out.contains("\"int *\""),
        "expected dwarfdump to render `int *` somewhere in:\n{out}"
    );
    assert!(
        out.contains("\"int **\""),
        "expected dwarfdump to render `int **` somewhere in:\n{out}"
    );
    remove_image(&path);
}

#[test]
fn lldb_resolves_struct_with_member_offsets() {
    let path = build_signed_mach_o(
        r#"
        struct Point { int x; int y; };
        int main() {
            struct Point p;
            p.x = 1; p.y = 2;
            return p.x + p.y;
        }
        "#,
        "struct_basic",
    );
    let Some(out) = lldb_batch(&path, &["image lookup -t Point"]) else {
        eprintln!("lldb not on PATH -- skipping struct DWARF smoke test");
        remove_image(&path);
        return;
    };
    assert!(
        out.contains("byte-size = 8"),
        "expected `byte-size = 8` in:\n{out}"
    );
    assert!(out.contains("int x"), "expected `int x` member in:\n{out}");
    assert!(out.contains("int y"), "expected `int y` member in:\n{out}");
    remove_image(&path);
}

#[test]
fn lldb_resolves_recursive_struct_pointer() {
    let path = build_signed_mach_o(
        r#"
        struct Node { int value; struct Node *next; struct Node *prev; };
        int main() {
            struct Node n;
            n.value = 7; n.next = 0; n.prev = 0;
            return n.value;
        }
        "#,
        "struct_recursive",
    );
    let Some(out) = lldb_batch(&path, &["image lookup -t Node"]) else {
        eprintln!("lldb not on PATH -- skipping recursive struct DWARF smoke test");
        remove_image(&path);
        return;
    };
    // The catalog's transitive expansion should pull `struct Node *`
    // into the chain and the layout pass should resolve it even
    // though `Node` references itself. Pre-1C output had this
    // routing through `void *`.
    assert!(
        out.contains("Node *next"),
        "expected `Node *next` in:\n{out}"
    );
    assert!(
        out.contains("Node *prev"),
        "expected `Node *prev` in:\n{out}"
    );
    remove_image(&path);
}

#[test]
fn lldb_resolves_union_with_overlapping_fields() {
    let path = build_signed_mach_o(
        r#"
        union Variant {
            int as_int;
            double as_double;
        };
        int main() {
            union Variant v;
            v.as_int = 42;
            return v.as_int;
        }
        "#,
        "union_basic",
    );
    let Some(out) = lldb_batch(&path, &["image lookup -t Variant"]) else {
        eprintln!("lldb not on PATH -- skipping union DWARF smoke test");
        remove_image(&path);
        return;
    };
    // lldb renders a `DW_TAG_union_type` as `union Variant { ... }`
    // whose fields all sit at offset 0; if we'd routed unions to
    // the structure_type abbrev, the test would see two distinct
    // offsets instead.
    assert!(
        out.contains("union Variant"),
        "expected `union Variant` rendering in:\n{out}"
    );
    remove_image(&path);
}

#[test]
fn dwarfdump_emits_cfi_with_post_prologue_rules() {
    // Verify the CFI section: a CIE describing c5's standard
    // prologue plus one FDE per user function. Without it the
    // unwinder falls back to prologue heuristics, which break
    // under -O / restructured frames.
    let path = build_signed_mach_o(
        r#"
        int helper(int x) { return x + 1; }
        int main() { return helper(41); }
        "#,
        "cfi_basic",
    );
    let Some(out) = dwarfdump_debug_frame(&path) else {
        eprintln!("dwarfdump not on PATH -- skipping CFI smoke test");
        remove_image(&path);
        return;
    };
    // CIE assertions: c5's prologue convention on aarch64 has
    // CFA = WSP at function entry, code_alignment_factor 4
    // (instructions are 4 bytes), data_alignment_factor -8
    // (8-byte saved-register slots), return-address register x30.
    assert!(
        out.contains("Code alignment factor: 4"),
        "CIE missing aarch64 code_alignment_factor:\n{out}"
    );
    assert!(
        out.contains("Data alignment factor: -8"),
        "CIE missing data_alignment_factor:\n{out}"
    );
    assert!(
        out.contains("Return address column: 30"),
        "CIE missing aarch64 return-address column:\n{out}"
    );
    assert!(
        out.contains("CFA=WSP"),
        "CIE entry-state CFA rule missing:\n{out}"
    );
    // Each user function (we have helper + main, plus libc
    // trampolines) gets an FDE. After the prologue's
    // `DW_CFA_advance_loc`, the rules switch to fp-based.
    assert!(
        out.contains("DW_CFA_advance_loc"),
        "FDE didn't advance past the prologue:\n{out}"
    );
    assert!(
        out.contains("CFA=W29+16"),
        "post-prologue CFA = x29 + 16 rule missing:\n{out}"
    );
    assert!(
        out.contains("W29=[CFA-16]"),
        "x29 saved at CFA-16 rule missing:\n{out}"
    );
    assert!(
        out.contains("W30=[CFA-8]"),
        "x30 saved at CFA-8 rule missing:\n{out}"
    );
    remove_image(&path);
}

#[test]
fn lldb_resolves_bitfield_widths() {
    let path = build_signed_mach_o(
        r#"
        struct Bits {
            unsigned int width: 5;
            unsigned int height: 6;
            unsigned int rest: 21;
        };
        int main() {
            struct Bits b;
            b.width = 1; b.height = 2; b.rest = 3;
            return b.width + b.height + b.rest;
        }
        "#,
        "struct_bitfield",
    );
    let Some(out) = lldb_batch(&path, &["image lookup -t Bits"]) else {
        eprintln!("lldb not on PATH -- skipping bitfield DWARF smoke test");
        remove_image(&path);
        return;
    };
    // lldb prints bitfield widths as `<name> : <bits>`.
    for needle in ["width : 5", "height : 6", "rest : 21"] {
        assert!(out.contains(needle), "expected `{needle}` in:\n{out}");
    }
    // Widths alone leave the field positions unchecked. DWARF 4
    // 5.6.6 puts each field at DW_AT_data_bit_offset bits from the
    // start of the aggregate, so the three run 0 / 5 / 11.
    if let Some(info) = dwarfdump_debug_info(&path) {
        for needle in [
            "DW_AT_data_bit_offset\t(0)",
            "DW_AT_data_bit_offset\t(5)",
            "DW_AT_data_bit_offset\t(11)",
        ] {
            assert!(info.contains(needle), "expected `{needle}` in:\n{info}");
        }
    }
    remove_image(&path);
}

/// Compile two inline TUs with distinct source labels to ET_REL,
/// link them through the native path, and write an ad-hoc-signed
/// Mach-O. The distinct source labels propagate through the
/// preprocessor into each object's `.debug_*`; after
/// `link_native_objects` merges them, the DWARF line program places
/// one file-table entry per TU. The embedded runtime is linked in
/// too so the image launches under lldb.
fn build_signed_mach_o_two_units(
    src_a: &str,
    label_a: &str,
    src_b: &str,
    label_b: &str,
    stem: &str,
) -> PathBuf {
    let target = Target::MacOSAarch64;
    let mut reloc_opts = crate::NativeOptions::new().with_debug_info(true);
    reloc_opts.output_kind = crate::OutputKind::Relocatable;
    let compile_rel = |src: String, label: &str| -> crate::NativeObject {
        let program = Compiler::with_options(
            super::with_prelude(&src),
            target,
            CompileOptions::default()
                .with_source_label(label)
                .with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile failed for {label}: {e}"));
        let bytes = crate::emit_native_with_options(&program, target, reloc_opts.clone())
            .unwrap_or_else(|e| panic!("emit_native_with_options failed for {label}: {e}"));
        crate::parse_native_elf(&bytes)
            .unwrap_or_else(|e| panic!("parse_native_elf failed for {label}: {e}"))
    };
    let mut objs = alloc::vec![
        compile_rel(src_a.to_string(), label_a),
        compile_rel(src_b.to_string(), label_b),
    ];
    for (rt_name, rt_body) in crate::embedded_runtime() {
        objs.push(compile_rel(rt_body.to_string(), rt_name));
    }
    let mut merged = crate::link_native_objects(&objs)
        .unwrap_or_else(|e| panic!("link_native_objects failed: {e}"));
    let plt = crate::emit_plt_for(&mut merged, target, false)
        .unwrap_or_else(|e| panic!("emit_plt_for failed: {e}"));
    let linked = crate::write_native_image_and_pdb(
        &mut merged,
        &plt,
        "main",
        None,
        crate::OutputKind::Executable,
        target,
        None,
        &crate::ImageOptions::default(),
        None,
        &[],
    )
    .unwrap_or_else(|e| panic!("write_native_image_and_pdb failed for {stem}: {e}"));
    write_executable(stem, &linked.image, linked.dsym.as_deref())
}

#[test]
fn multi_tu_dwarf_line_table_carries_both_files() {
    // The DWARF line program must attribute each PC back to the
    // `.c` file it came from across translation units. The
    // emitter walks `program.source_files` (skipping the lexer's
    // `<source>` placeholder) and assigns one DWARF file number
    // per entry; line-program rows reach the right file via
    // `DW_LNS_SET_FILE` through `program.source_file_indices`.
    // If the linker's source-table merge or the file-index remap
    // regresses, the file table loses one TU or every PC
    // attributes back to file 1.
    let path = build_signed_mach_o_two_units(
        // TU A: a helper that does a couple of statements so its
        // body has more than one line-program row.
        r#"
        int helper(int x) {
            int y;
            y = x + 1;
            y = y * 2;
            return y;
        }
        "#,
        "tu_helper.c",
        // TU B: main calls helper through an extern.
        r#"
        extern int helper(int x);
        int main() {
            int r;
            r = helper(20);
            return r;
        }
        "#,
        "tu_main.c",
        "multi_tu_lines",
    );
    let Some(out) = dwarfdump_debug_line(&path) else {
        eprintln!("dwarfdump not on PATH -- skipping multi-TU DWARF line-table test");
        remove_image(&path);
        return;
    };
    // Both TUs should appear as file-table entries. dwarfdump renders
    // each file row containing the file name as a quoted string.
    assert!(
        out.contains("tu_main.c"),
        "expected `tu_main.c` in dwarfdump --debug-line output:\n{out}"
    );
    assert!(
        out.contains("tu_helper.c"),
        "expected `tu_helper.c` in dwarfdump --debug-line output:\n{out}"
    );
    // dwarfdump prints the file_names table with `file_names[<n>]`.
    // At least two entries (one per TU) should be present beyond the
    // sentinel; dwarfdump uses 1-based numbering and a buggy single-
    // file emit would print only one row.
    let n_file_rows = out.matches("file_names[").count();
    assert!(
        n_file_rows >= 2,
        "expected at least two file_names rows in line program, got {n_file_rows}:\n{out}"
    );
    remove_image(&path);
}

#[test]
fn multi_tu_lldb_step_crosses_translation_unit_boundary() {
    // Scripted lldb step test: run to `main`, step into `helper`
    // (defined in a different TU), and verify lldb resolves the
    // PC to the helper's source file. Catches any drift where the
    // multi-TU line-program either drops the file change or
    // produces unsteppable rows (PC ranges that don't cover the
    // call site, line=0 stop reasons, etc.).
    let path = build_signed_mach_o_two_units(
        r#"
        int helper(int x) {
            int y;
            y = x + 1;
            y = y * 2;
            return y;
        }
        "#,
        "tu_helper.c",
        r#"
        extern int helper(int x);
        int main() {
            int r;
            r = helper(20);
            return r;
        }
        "#,
        "tu_main.c",
        "multi_tu_step",
    );
    // `b helper` sets a breakpoint on the helper symbol. `run`
    // launches; the first `stop reason = breakpoint` row carries
    // the file name lldb resolved through the DWARF line program.
    let Some(out) = lldb_batch(
        &path,
        &["breakpoint set --name helper", "run", "frame info", "quit"],
    ) else {
        eprintln!("lldb not on PATH -- skipping multi-TU lldb step test");
        remove_image(&path);
        return;
    };
    // lldb's `frame info` prints something like
    //   frame #0: 0x... `helper(x=20) at tu_helper.c:3
    // when DWARF resolved the PC to the right source file. If the
    // linker had collapsed both TUs onto a single file entry, the
    // resolution would say `tu_main.c` instead.
    assert!(
        out.contains("helper"),
        "expected lldb to stop in `helper`:\n{out}"
    );
    assert!(
        out.contains("tu_helper.c"),
        "expected lldb to attribute helper's PC to `tu_helper.c`:\n{out}"
    );
    remove_image(&path);
}

/// A function in a named code section takes a line-program sequence and a
/// `DW_AT_low_pc` in that section, so lldb stops in it at its first
/// statement wherever the link places the section.
#[test]
fn lldb_stops_in_a_function_of_a_named_code_section() {
    let src_a = r#"
        __attribute__((section("__TEXT,__mytext"))) int named(int x) {
            int y = x * 3;
            return y + 1;
        }
        extern int other(int x);
        int main() { return named(4) + other(1) == 15 ? 0 : 1; }
        "#;
    let src_b = r#"
        int other(int x) {
            return x + 1;
        }
        "#;
    let path =
        build_signed_mach_o_two_units(src_a, "tu_named.c", src_b, "tu_other.c", "named_code_lldb");
    let Some(out) = lldb_batch(
        &path,
        &["breakpoint set --name named", "run", "frame info", "quit"],
    ) else {
        eprintln!("lldb not on PATH -- skipping named code section lldb test");
        remove_image(&path);
        return;
    };
    let line = (super::with_prelude(src_a).lines())
        .position(|l| l.contains("int y = x * 3;"))
        .unwrap()
        + 1;
    assert!(
        out.contains("stop reason = breakpoint 1.1") && !out.contains("locations"),
        "expected one breakpoint location, hit:\n{out}"
    );
    assert!(
        out.contains(&format!("named(x=4) at tu_named.c:{line}")),
        "expected lldb to stop in `named` at tu_named.c:{line}:\n{out}"
    );
    remove_image(&path);
}

#[test]
fn lldb_backtrace_has_no_duplicate_caller_frame() {
    // A function's `.debug_frame` FDE must mark `DW_CFA_advance_loc`
    // at the real post-prologue offset. When the post-prologue marker
    // is stored per-`ent_pc` (not in a shared `pc_to_native` slot that
    // a neighboring small function's PC can alias), a tiny callee's
    // FDE describes its body as established-frame. If it regresses to
    // a too-late prologue-end, the unwinder reads the return address
    // from the live link register inside the callee and synthesizes a
    // phantom duplicate of the caller frame.
    let path = build_signed_mach_o_two_units(
        r#"
        int helper(void) {
            int a = 1;
            return a;
        }
        "#,
        "tu_helper.c",
        r#"
        extern int helper(void);
        int main(void) {
            return helper();
        }
        "#,
        "tu_main.c",
        "no_dup_frame",
    );
    let Some(out) = lldb_batch(
        &path,
        &["breakpoint set --name helper", "run", "bt", "quit"],
    ) else {
        eprintln!("lldb not on PATH -- skipping duplicate-frame backtrace test");
        remove_image(&path);
        return;
    };
    remove_image(&path);
    // Each `bt` frame prints `<image>`<symbol> at <file>`. `main` is
    // called once, so exactly one frame should resolve to it; the
    // duplicate-frame bug printed two `\`main at` rows at the same PC.
    let main_frames = out.matches("`main at").count();
    assert_eq!(
        main_frames, 1,
        "expected exactly one `main` frame in the backtrace, got {main_frames}:\n{out}"
    );
}

/// At `-O` the base case of `fib` returns without the frame: the entry's
/// test branches to a return after the body. A stop at the test and one at
/// that return each unwind through every caller once, and stepping out of
/// the return lands in the calling `fib` with the returned value.
#[test]
fn lldb_steps_out_of_a_return_ahead_of_the_frame() {
    // Kept out of its own recursive calls, so each call is one frame; the
    // argument is not a constant, so the call is not evaluated at compile time.
    const SRC: &str = r#"
        __attribute__((noinline)) long fib(int n) {
            if (n < 2) return n;
            return fib(n - 1) + fib(n - 2);
        }
        int main(int argc, char **argv) { (void)argv; return (int)fib(argc + 4); }
        "#;
    let program = Compiler::new(super::with_prelude(SRC))
        .compile()
        .expect("compile");
    let options = crate::NativeOptions::new()
        .with_debug_info(true)
        .with_optimize();
    let build =
        crate::c5::codegen::lower_for(&program, Target::MacOSAarch64, options).expect("lower");
    let [early] = build.early_returns[..] else {
        panic!(
            "fib alone returns ahead of its frame: {:?}",
            build.early_returns
        );
    };
    let path = build_signed_mach_o_opt(SRC, "early_return_bt", true);
    let at_return = alloc::format!(
        "breakpoint set -n fib --skip-prologue false -R {}",
        early.exit
    );
    let Some(out) = lldb_batch(
        &path,
        &[
            "breakpoint set -n fib --skip-prologue false -c '(int)$x0 < 2'",
            "run",
            "bt",
            "breakpoint delete 1",
            &at_return,
            "continue",
            "bt",
            "finish",
            "bt",
            "register read x0",
        ],
    ) else {
        eprintln!("lldb not on PATH -- skipping early-return backtrace test");
        remove_image(&path);
        return;
    };
    remove_image(&path);
    let frames = |bt: &str, name: &str| {
        bt.lines()
            .filter(|l| l.contains("frame #") && l.contains(&alloc::format!("`{name}")))
            .count()
    };
    let counts: alloc::vec::Vec<(usize, usize)> = out
        .split("(lldb) bt")
        .skip(1)
        .map(|t| t.split("(lldb) ").next().unwrap_or(""))
        .map(|t| (frames(t, "fib"), frames(t, "main")))
        .collect();
    // fib(1) under fib(5)..fib(2) under main, at the test and at the return;
    // then fib(2).
    assert_eq!(counts, [(5, 1), (5, 1), (4, 1)], "{out}");
    assert!(
        out.contains("x0 = 0x0000000000000001"),
        "fib(1) returned 1:\n{out}"
    );
}

/// Per-statement granularity in the line program: a function with
/// N straight-line statements must produce at least N distinct
/// `(addr, line)` rows so a debugger can stop on each one. Before
/// the SSA emit started recording per-`Inst` source positions, the
/// walker-driven path produced exactly one row per function and
/// `lldb step` walked straight out of the body in one go.
#[test]
fn debug_line_has_per_statement_rows() {
    let path = build_signed_mach_o(
        r#"
        int main(void) {
            int a;
            int b;
            int c;
            int d;
            a = 1;
            b = 2;
            c = 3;
            d = 4;
            return a + b + c + d;
        }
        "#,
        "per_stmt_rows",
    );
    let Some(out) = dwarfdump_debug_line(&path) else {
        eprintln!("dwarfdump not on PATH -- skipping per-statement row test");
        remove_image(&path);
        return;
    };
    // The exact line numbers in the output depend on the prelude's
    // length, so count distinct source-line values appearing in
    // line-program rows instead of asserting against absolute
    // numbers. A function with 5 user-visible statements (4
    // assignments + return) needs at least 5 distinct lines.
    let mut distinct: alloc::collections::BTreeSet<u32> = alloc::collections::BTreeSet::new();
    for line in out.lines() {
        let parts: alloc::vec::Vec<&str> = line.split_whitespace().collect();
        // dwarfdump rows start with the address column (0x...).
        if parts.len() < 2 || !parts[0].starts_with("0x") {
            continue;
        }
        if let Ok(line_no) = parts[1].parse::<u32>()
            && line_no > 0
        {
            distinct.insert(line_no);
        }
    }
    assert!(
        distinct.len() >= 5,
        "expected at least 5 distinct line-program rows (one per statement), got {}:\n{out}",
        distinct.len(),
    );
    remove_image(&path);
}

/// A local mem2reg promotes to a register under -O has its frame
/// stores removed, so the DWARF location for it must be empty rather
/// than a stale DW_OP_fbreg pointing at uninitialised frame memory.
/// Locals that stay in the frame keep their fbreg location.
#[test]
fn promoted_local_has_empty_location() {
    let src = "long f(long n){ long base = n + 100; long keep = n; long *pk = &keep;\
               long acc = 0; long i = 0;\
               while (i < 3) { acc = acc + base + *pk; i = i + 1; } return acc; }\
               int main(void){ return (int)f(5); }";
    let path = build_signed_mach_o_opt(src, "promoted_local_loc", true);
    let Some(out) = dwarfdump_debug_info(&path) else {
        return;
    };
    // `base` is address-free -> promoted; its location is empty.
    // `keep` has its address taken (`pk`), so it stays in the frame
    // with a real fbreg location. Both checks are scoped to the
    // variable's own DIE so unrelated subprograms can't satisfy them.
    let loc_of = |name: &str| {
        let at = out
            .find(&format!("(\"{name}\")"))
            .unwrap_or_else(|| panic!("no `{name}` variable in:\n{out}"));
        let after = &out[at..];
        let end = after.find("DW_TAG").unwrap_or(after.len());
        &after[..end]
    };
    assert!(
        loc_of("base").contains("DW_AT_location\t(<empty>)"),
        "promoted local `base` should have an empty location, got:\n{}",
        loc_of("base"),
    );
    assert!(
        loc_of("keep").contains("DW_OP_fbreg"),
        "address-taken local `keep` should keep an fbreg location, got:\n{}",
        loc_of("keep"),
    );
    remove_image(&path);
}

/// An over-aligned automatic's location is its storage in the over-aligned
/// region: a lone 528-byte object aligned 16 sits right below the frame
/// record, at fp - 528. One past a realignment has no frame-base offset, so
/// its location is empty rather than a slot that holds nothing of it.
#[test]
fn over_aligned_local_is_located_in_its_region() {
    let src = "struct st16 { _Alignas(16) unsigned char v[512]; unsigned fpsr, fpcr; };\
               void *seen;\
               __attribute__((noinline)) void use(void *p) { seen = p; }\
               void one16(void) { struct st16 s; use(&s); }\
               void one64(void) { _Alignas(64) unsigned char w[64]; use(w); }\
               int main(void){ one16(); one64(); return 0; }";
    let path = build_signed_mach_o(src, "over_aligned_local_loc");
    let Some(out) = dwarfdump_debug_info(&path) else {
        return;
    };
    let loc_of = |name: &str| {
        let at = out
            .find(&format!("(\"{name}\")"))
            .unwrap_or_else(|| panic!("no `{name}` variable in:\n{out}"));
        let after = &out[at..];
        let end = after.find("DW_TAG").unwrap_or(after.len());
        &after[..end]
    };
    assert!(
        loc_of("s").contains("DW_OP_fbreg -528"),
        "`s` should be located in its region, got:\n{}",
        loc_of("s"),
    );
    assert!(
        loc_of("w").contains("DW_AT_location\t(<empty>)"),
        "`w` past a realignment should have an empty location, got:\n{}",
        loc_of("w"),
    );
    remove_image(&path);
}

/// C99 6.2.1 block scope: a local declared inside a nested `{ ... }`
/// block needs its own DW_TAG_variable so a debugger can inspect it.
/// The symbol-table restore at block exit unbinds such locals before
/// the function-close collection runs, so they are captured at block
/// exit and merged into the function's variable list.
#[test]
fn block_scoped_local_emitted() {
    let src = "int main(void){ int outer = 1;\
               for (int k = 0; k < 3; k++) { int inner = outer + k; outer += inner; }\
               return outer; }";
    let path = build_signed_mach_o(src, "block_scoped_local");
    let Some(out) = dwarfdump_debug_info(&path) else {
        return;
    };
    assert!(
        out.contains("(\"inner\")"),
        "block-scoped local `inner` should have a DW_TAG_variable:\n{out}"
    );
    remove_image(&path);
}

/// x19 is callee-saved (AAPCS64) and the emitter's third scratch. No
/// lowering of an arithmetic leaf, a global access or an external call
/// writes it, so none of their prologues saves it.
#[test]
fn leaf_function_omits_x19_save() {
    let src = "extern int puts(const char *);\n\
               int g_sink;\n\
               int leaf(int a, int b, int c){ return a * b + c; }\n\
               int uses(int a){ g_sink = a; return g_sink; }\n\
               int with_ext(void){ puts(\"hi\"); return 0; }\n\
               int main(void){ return leaf(1, 2, 3) + uses(4) + with_ext(); }";
    let path = build_signed_mach_o(src, "leaf_callee_probe");
    let Some(leaf) = lldb_disasm(&path, "leaf") else {
        remove_image(&path);
        return;
    };
    assert!(
        !leaf.contains("x19"),
        "address-free leaf must not save/restore x19:\n{leaf}"
    );
    let uses =
        lldb_disasm(&path, "uses").unwrap_or_else(|| panic!("lldb could not disassemble `uses`"));
    assert!(
        !uses.contains("x19"),
        "global-only function (ImmData picks its own dst) must not save x19:\n{uses}"
    );
    let with_ext = lldb_disasm(&path, "with_ext")
        .unwrap_or_else(|| panic!("lldb could not disassemble `with_ext`"));
    assert!(
        !with_ext.contains("x19"),
        "an external call writes no x19, so nothing saves it:\n{with_ext}"
    );
    remove_image(&path);
}
