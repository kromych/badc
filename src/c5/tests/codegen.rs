//! Codegen tests: compile a fixture and inspect post-link metadata.

use super::compile_fixture_bare;
use crate::badc_codegen::ir::CallOperands;

#[test]
fn entry_pc_points_at_main() {
    // `main` is the first (and only) function in this fixture, so its
    // ent_pc is 0.
    let program = compile_fixture_bare("ir_translation_simple.c");
    assert_eq!(program.entry_pc, 0);
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn unsupported_inline_asm_reports_the_specific_form() {
    use crate::{NativeOptions, Target};
    // An inline-asm form the encoder cannot handle must report the specific
    // reason, not the generic "op outside the implemented subset" fallback that
    // reads like an internal compiler error. `add` with too many registers has
    // no encoding -- a stable trigger, since no `add` form ever takes five.
    let program = crate::Compiler::with_target(
        "int main(void){ __asm__ volatile(\"add x0, x1, x2, x3, x5\" ::: \"x0\"); return 0; }"
            .into(),
        Target::LinuxAarch64,
    )
    .compile()
    .expect("compile");
    let err = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::LinuxAarch64,
        NativeOptions::default(),
    )
    .expect_err("add with five registers is not encodable");
    let msg = format!("{err}");
    assert!(msg.contains("no A64 encoding"), "specific reason: {msg}");
    assert!(
        !msg.contains("implemented subset"),
        "not the generic fallback: {msg}"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn unsupported_inline_asm_reports_the_specific_form_x86_64() {
    use crate::{NativeOptions, Target};
    // The x86_64 counterpart of the case above: `add` takes two operands,
    // so a three-operand spelling has no encoding.
    let program = crate::Compiler::with_target(
        "int main(void){ __asm__ volatile(\"add %rax, %rbx, %rcx\" ::: \"rax\"); return 0; }"
            .into(),
        Target::LinuxX64,
    )
    .compile()
    .expect("compile");
    let err = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::LinuxX64,
        NativeOptions::default(),
    )
    .expect_err("add with three operands is not encodable");
    assert_eq!(
        format!("{err}"),
        "error: inline asm: unsupported instruction `Add` (x86_64, function `main`) [B4001] [unsupported]"
    );
}

/// A single-file image refuses a static slot naming nothing, and on PE one
/// naming an imported object, whose address the loader writes elsewhere.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn an_unbound_static_slot_in_a_single_image_is_reported() {
    use crate::{Compiler, NativeOptions, Target};
    let emit = |src: &str, target: Target| {
        let program = Compiler::with_target(super::with_prelude(src), target)
            .compile()
            .unwrap_or_else(|e| panic!("compile {target:?}: {e}"));
        crate::emit_native_with_options(&program, target, NativeOptions::default())
            .expect_err("the slot has no binding")
            .to_string()
    };
    let undefined = "extern int nowhere_obj;\nint *p = &nowhere_obj;\n\
                     int main(void) { return *p; }\n";
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
    ] {
        let err = emit(undefined, target);
        assert!(
            err.contains("undefined reference to `nowhere_obj`"),
            "{target:?}: {err}"
        );
    }
    let environ = "#include <stdlib.h>\nchar ***pe = &_environ;\n\
                   int main(void) { return *pe != _environ; }\n";
    let err = emit(environ, Target::WindowsX64);
    assert!(err.contains("import address table"), "{err}");
}

/// A weak reference no input defines is 0 in an ELF single-file image (an
/// unresolved weak symbol's gABI value) and an undefined reference in a
/// Mach-O one. Darwin's `weak_import` is `weak` there and ignored on ELF.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn a_weak_reference_no_input_defines_is_undefined_in_a_mach_o_image() {
    use crate::{Compiler, NativeOptions, Target};
    for (attr, name) in [("weak", "w_fn"), ("weak_import", "w_fn"), ("weak", "w_obj")] {
        let src = format!(
            "int w_fn(void) __attribute__(({attr}));\n\
             extern int w_obj __attribute__(({attr}));\n\
             int main(void) {{ return {name} ? 1 : 0; }}\n"
        );
        for target in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
            let program = Compiler::with_target(super::with_prelude(&src), target)
                .compile()
                .unwrap_or_else(|e| panic!("compile {target:?}: {e}"));
            let emit = crate::emit_native_with_options(&program, target, NativeOptions::default());
            let undefined = target == Target::MacOSAarch64 || attr == "weak_import";
            match emit {
                Err(e) if undefined => {
                    let err = e.to_string();
                    let want = format!("undefined reference to `{name}`");
                    assert!(err.contains(&want), "{attr} {name} {target:?}: {err}");
                }
                r => assert!(!undefined && r.is_ok(), "{attr} {name} {target:?}: {r:?}"),
            }
        }
    }
}

#[cfg(badc_aarch64)]
#[test]
fn deliberate_walker_rejection_is_not_an_internal_error() {
    use crate::{NativeOptions, Target};
    // A construct the backend does not provide is the caller's to work
    // around, so it reads as an ordinary error; the `internal compiler
    // error` marker stays reserved for a broken invariant.
    // Parse for a target with the runtime so this reaches the walker
    // even on a Windows host, where parsing already rejects the call.
    let program = super::compile_str_bare_for(
        "struct T { char c[3]; } g, r;\n\
         int main(void){ __atomic_load(&g, &r, __ATOMIC_SEQ_CST); return 0; }",
        Target::LinuxAarch64,
    );
    let err = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::WindowsAarch64,
        NativeOptions::default(),
    )
    .map(|_| ())
    .expect_err("a 3-byte atomic object has no lowering on Windows");
    let msg = format!("{err}");
    assert!(
        !msg.contains("internal compiler error"),
        "a deliberate rejection must not be tagged as an ICE: {msg}"
    );
    assert!(msg.starts_with("error: "), "normal error prefix: {msg}");
    assert!(
        msg.contains("generic atomic runtime"),
        "names the missing lowering: {msg}"
    );
    assert!(
        !msg.contains("irgen"),
        "no internal locator in a user-facing diagnostic: {msg}"
    );
}

/// Every emitted binary -- regardless of target -- carries the
/// `OUTPUT_MARKER` at the tail of the code section so a `strings`
/// scan reveals the badc version that produced it. The marker is
/// appended in `codegen::lower_for` after the per-arch `lower()`
/// returns; nothing references those bytes, so they're invisible
/// at runtime but easy to find on disk.
///
/// The marker carries the release version only. The git commit /
/// branch / remote that `--version` reports (`BUILD_INFO`) must
/// NOT appear in output: they vary with the build environment and
/// would make identical source/flags/target produce different
/// bytes depending on where badc was built. This test asserts
/// both the version marker is present and the git fields are
/// absent.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn output_marker_is_version_only_and_present_in_every_target() {
    use crate::{NativeOptions, Target};
    let program = super::compile_str("int main() { return 0; }");
    // `OUTPUT_MARKER` is the one-line identification `badc
    // <version> (...)` (see `src/lib.rs`).
    let needle = crate::OUTPUT_MARKER.as_bytes();
    // The git tail only ever appears in `BUILD_INFO`; its label
    // must not reach the output. Taken from `BUILD_INFO` itself so
    // the two spellings cannot drift, and skipped when badc was
    // built outside a checkout, where there is no tail to look for.
    let tail_label = crate::BUILD_INFO.split_once('\n').map(|(_, t)| t);
    let git_tail = tail_label.map(str::as_bytes);
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            target,
            NativeOptions::default(),
        )
        .unwrap_or_else(|e| panic!("emit_native({target:?}): {e}"));
        let found = bytes.windows(needle.len()).any(|w| w == needle);
        assert!(
            found,
            "{target:?}: expected `OUTPUT_MARKER` in emitted binary"
        );
        if let Some(tail) = git_tail {
            let leaked = bytes.windows(tail.len()).any(|w| w == tail);
            assert!(
                !leaked,
                "{target:?}: git provenance leaked into output -- breaks reproducibility"
            );
        }
        // The marker sits outside the instruction stream (ELF
        // `.comment`, `__TEXT,__const`, `.rdata`): decoders walking
        // the code section must never reach it.
        match target {
            Target::ElfAarch64(_) | Target::ElfX64(_) => {
                for &(flags, off, len) in &elf_load_file_ranges(&bytes) {
                    assert!(
                        !contains(&bytes[off..off + len], needle),
                        "{target:?}: marker inside a loaded segment (p_flags {flags:#x})"
                    );
                }
            }
            Target::MacOSAarch64 => {
                let (off, len) =
                    macho_section_range(&bytes, "__TEXT", "__text").expect("__text section");
                assert!(
                    !contains(&bytes[off..off + len], needle),
                    "marker inside __TEXT,__text"
                );
                let (coff, clen) =
                    macho_section_range(&bytes, "__TEXT", "__const").expect("__const section");
                assert!(
                    contains(&bytes[coff..coff + clen], needle),
                    "marker not in __TEXT,__const"
                );
            }
            Target::PeX64(_) | Target::PeAarch64(_) => {
                let (_, toff, tlen) = pe_section(&bytes, ".text").expect(".text section");
                assert!(
                    !contains(&bytes[toff..toff + tlen], needle),
                    "{target:?}: marker inside .text"
                );
                let (_, roff, rlen) = pe_section(&bytes, ".rdata").expect(".rdata section");
                assert!(
                    contains(&bytes[roff..roff + rlen], needle),
                    "{target:?}: marker not in .rdata"
                );
            }
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {}
        }
    }
}

/// The first line of `--version` (`BUILD_INFO`) is the complete
/// identification consumers record: a build keeps
/// `$(CC) --version | head -n1` as its compiler's name in what it
/// produces. It must name the compiler, its release version, and the
/// gcc-compatibility claim, and, where the source named one, the
/// commit the compiler was built from -- so an image records which
/// compiler build produced it, not merely which release. On a
/// detached merge, which is what a forge checks out for a pull
/// request, it names the merge's parents as `<head> on <base>`:
/// the merge commit itself is on no branch and a reader cannot
/// resolve it, while both parents resolve and determine it.
///
/// It must NOT equal `OUTPUT_MARKER`, which goes into every emitted
/// object: the commit varies with where badc was built, and output
/// bytes must be a function of the source, flags and target alone.
/// The marker has to be a prefix of the version line, so the two
/// identify the same compiler without the marker carrying
/// provenance.
#[test]
fn version_line_is_a_complete_single_line_identification() {
    assert!(
        !crate::OUTPUT_MARKER.contains(env!("BADC_GIT_ID")),
        "output marker {:?} carries build provenance",
        crate::OUTPUT_MARKER
    );
    let marker_body = crate::OUTPUT_MARKER.trim_end_matches(')');
    assert!(
        crate::VERSION_LINE.starts_with(marker_body),
        "version line {:?} does not extend the marker {:?}",
        crate::VERSION_LINE,
        crate::OUTPUT_MARKER
    );
    assert_eq!(crate::BUILD_INFO.lines().next(), Some(crate::VERSION_LINE));
    assert!(!crate::VERSION_LINE.contains('\n'));
    let expect = format!("badc {} (", env!("CARGO_PKG_VERSION"));
    assert!(
        crate::VERSION_LINE.starts_with(&expect),
        "version line {:?} does not start with {expect:?}",
        crate::VERSION_LINE
    );
    assert!(
        crate::VERSION_LINE.contains("gcc-compatible")
            && crate::VERSION_LINE.contains(crate::GNU_COMPAT_VERSION),
        "version line {:?} lacks the gcc-compatibility statement",
        crate::VERSION_LINE
    );
}

/// `-g` / `with_debug_info(true)` carries DWARF into the emitted
/// image; the default (off) strips it. The `debug_info` substring
/// shows up in the section-name tables of every format the writer
/// emits: ELF has `.debug_info` in `.shstrtab`, PE has `.debug_info`
/// in the COFF string table (the 8-char section-name field
/// overflows to the strtab), Mach-O has `__debug_info` in its
/// `Section64` table. Presence / absence is a single substring
/// scan per target.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "debuginfo"))]
#[test]
fn with_debug_info_false_strips_dwarf_for_every_target() {
    use crate::{NativeOptions, Target};
    let program = super::compile_str("int main() { return 0; }");
    let needle = b"debug_info";
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let emit = |debug_info| {
            let options = NativeOptions::new().with_debug_info(debug_info);
            crate::badc_backend::object::single_tu_image_for_test(&program, target, options)
                .map(|(image, _)| image)
                .unwrap_or_else(|e| panic!("emit_native({debug_info}, {target:?}): {e}"))
        };
        let has_dwarf = |b: &[u8]| b.windows(needle.len()).any(|w| w == needle);
        let (on, off) = (emit(true), emit(false));
        // A Mach-O image's DWARF is its dSYM's.
        let in_image = target != Target::MacOSAarch64;
        let dwarf = match in_image {
            true => &on.image,
            false => on.dsym.as_ref().expect("a `-g` Mach-O image has a dSYM"),
        };
        assert_eq!(
            has_dwarf(&on.image),
            in_image,
            "{target:?}: DWARF in the image"
        );
        assert!(
            has_dwarf(dwarf),
            "{target:?}: expected `debug_info` section name in the DWARF-on (`-g`) image"
        );
        assert!(
            off.dsym.is_none(),
            "{target:?}: a no-debug image has no dSYM"
        );
        let (on, off) = (on.image, off.image);
        assert!(
            !has_dwarf(&off),
            "{target:?}: `debug_info` byte sequence leaked into the no-debug image \
             (DWARF section name should be gone)"
        );
        assert!(
            off.len() < on.len() || !in_image,
            "{target:?}: no-debug image ({} bytes) should be strictly smaller than \
             default ({} bytes)",
            off.len(),
            on.len()
        );
    }
}

/// Byte range of every PT_LOAD in an ELF image, with its p_flags.
fn elf_load_file_ranges(bytes: &[u8]) -> alloc::vec::Vec<(u32, usize, usize)> {
    let u16at = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let u64at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
    let (phoff, phentsize, phnum) = (u64at(0x20), u16at(0x36), u16at(0x38));
    (0..phnum)
        .map(|i| phoff + i * phentsize)
        .filter(|&p| u32at(p) == 1) // PT_LOAD
        .map(|p| (u32at(p + 4), u64at(p + 8), u64at(p + 32)))
        .collect()
}

/// `(p_flags, file_offset, p_filesz)` of the first program header of
/// `p_type` in an ELF image.
fn elf_phdr_file_range(bytes: &[u8], p_type: u32) -> Option<(u32, usize, usize)> {
    let u16at = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let u64at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
    let (phoff, phentsize, phnum) = (u64at(0x20), u16at(0x36), u16at(0x38));
    (0..phnum)
        .map(|i| phoff + i * phentsize)
        .find(|&p| u32at(p) == p_type)
        .map(|p| (u32at(p + 4), u64at(p + 8), u64at(p + 32)))
}

/// `flags` field of a Mach-O `LC_SEGMENT_64` located by name.
fn macho_segment_flags(bytes: &[u8], seg: &str) -> Option<u32> {
    let ncmds = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
    let mut p = 32usize;
    for _ in 0..ncmds {
        let cmd = u32::from_le_bytes(bytes[p..p + 4].try_into().unwrap());
        let cmdsize = u32::from_le_bytes(bytes[p + 4..p + 8].try_into().unwrap()) as usize;
        if cmd == 0x19 {
            let name = &bytes[p + 8..p + 24];
            if name.starts_with(seg.as_bytes()) && name[seg.len()] == 0 {
                return Some(u32::from_le_bytes(
                    bytes[p + 68..p + 72].try_into().unwrap(),
                ));
            }
        }
        p += cmdsize;
    }
    None
}

/// `(file_offset, size)` of a Mach-O section, plus the byte range of a
/// segment, located by name.
fn macho_section_range(bytes: &[u8], seg: &str, sect: &str) -> Option<(usize, usize)> {
    let ncmds = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
    let mut p = 32usize;
    for _ in 0..ncmds {
        let cmd = u32::from_le_bytes(bytes[p..p + 4].try_into().unwrap());
        let cmdsize = u32::from_le_bytes(bytes[p + 4..p + 8].try_into().unwrap()) as usize;
        if cmd == 0x19 {
            // LC_SEGMENT_64
            let name = &bytes[p + 8..p + 24];
            if name.starts_with(seg.as_bytes()) && name[seg.len()] == 0 {
                let nsects = u32::from_le_bytes(bytes[p + 64..p + 68].try_into().unwrap());
                for s in 0..nsects as usize {
                    let so = p + 72 + s * 80;
                    let sname = &bytes[so..so + 16];
                    if sname.starts_with(sect.as_bytes()) && sname[sect.len()] == 0 {
                        let size = u64::from_le_bytes(bytes[so + 40..so + 48].try_into().unwrap());
                        let off = u32::from_le_bytes(bytes[so + 48..so + 52].try_into().unwrap());
                        return Some((off as usize, size as usize));
                    }
                }
                return None;
            }
        }
        p += cmdsize;
    }
    None
}

/// `(characteristics, file_offset, raw_size)` of a PE section by name.
fn pe_section(bytes: &[u8], name: &str) -> Option<(u32, usize, usize)> {
    let u16at = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let pe = u32at(0x3C) as usize;
    let nsects = u16at(pe + 6);
    let opt_size = u16at(pe + 20);
    let table = pe + 24 + opt_size;
    let mut field = [0u8; 8];
    field[..name.len()].copy_from_slice(name.as_bytes());
    (0..nsects).map(|i| table + i * 40).find_map(|h| {
        (bytes[h..h + 8] == field).then(|| {
            (
                u32at(h + 36),
                u32at(h + 20) as usize,
                u32at(h + 16) as usize,
            )
        })
    })
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// C99 6.4.5p6 leaves writing through a string literal undefined, and
/// every production toolchain enforces it with a read-only mapping.
/// The direct single-TU image places `Build::data[..data_ro_len]` --
/// literals and other const storage with no relocated slot -- in an
/// ELF PF_R load, Mach-O `__TEXT,__const`, or PE `.rdata`; no
/// writable section carries those bytes.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn string_literals_land_read_only_in_every_target() {
    use crate::{NativeOptions, Target};
    let program = super::compile_str_bare(
        "int wglobal = 5; \
         int main(void) { char *p = \"roseg-probe\"; wglobal += p[0]; return wglobal; }",
    );
    let needle = b"roseg-probe";
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            target,
            NativeOptions::default(),
        )
        .unwrap_or_else(|e| panic!("emit_native({target:?}): {e}"));
        match target {
            Target::ElfAarch64(_) | Target::ElfX64(_) => {
                let loads = elf_load_file_ranges(&bytes);
                use crate::badc_backend::object::elf_abi::PF_R;
                let ro = loads
                    .iter()
                    .find(|&&(flags, off, len)| {
                        flags == PF_R && contains(&bytes[off..off + len], needle)
                    })
                    .is_some();
                assert!(ro, "{target:?}: literal not in any PF_R-only load");
                for &(flags, off, len) in &loads {
                    if flags & 2 != 0 {
                        assert!(
                            !contains(&bytes[off..off + len], needle),
                            "{target:?}: literal also present in a PF_W load"
                        );
                    }
                }
            }
            Target::MacOSAarch64 => {
                let (off, len) = macho_section_range(&bytes, "__TEXT", "__const")
                    .expect("__TEXT,__const section");
                assert!(
                    contains(&bytes[off..off + len], needle),
                    "literal not in __TEXT,__const"
                );
                let (doff, dlen) =
                    macho_section_range(&bytes, "__DATA", "__data").expect("__DATA,__data");
                assert!(
                    !contains(&bytes[doff..doff + dlen], needle),
                    "literal also present in writable __DATA,__data"
                );
            }
            Target::PeX64(_) | Target::PeAarch64(_) => {
                const MEM_READ: u32 = 0x4000_0000;
                const MEM_WRITE: u32 = 0x8000_0000;
                let (chars, off, len) = pe_section(&bytes, ".rdata").expect(".rdata section");
                assert_eq!(
                    chars & MEM_READ,
                    MEM_READ,
                    "{target:?}: .rdata not MEM_READ"
                );
                assert_eq!(chars & MEM_WRITE, 0, "{target:?}: .rdata is writable");
                assert!(
                    contains(&bytes[off..off + len], needle),
                    "{target:?}: literal not in .rdata"
                );
                let (dchars, doff, dlen) = pe_section(&bytes, ".data").expect(".data section");
                assert_eq!(
                    dchars & MEM_WRITE,
                    MEM_WRITE,
                    "{target:?}: .data not writable"
                );
                assert!(
                    !contains(&bytes[doff..doff + dlen], needle),
                    "{target:?}: literal also present in .data"
                );
            }
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {}
        }
    }
}

/// A `const` object carrying a relocation cannot ride the pure
/// read-only prefix -- the loader has to write its slot before the
/// image runs -- so it belongs in the relro region, read-only by the
/// time control arrives. Every format expresses that: ELF covers it
/// with `PT_GNU_RELRO`, Mach-O gives it `__DATA_CONST` (`SG_READ_ONLY`,
/// as ld64 emits), PE puts it in `.rdata` (`MEM_READ` without
/// `MEM_WRITE`) and relocates through it, as link.exe does. In no
/// format may it land in the writable region.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn relocated_const_lands_in_relro_region_in_every_target() {
    use crate::badc_backend::linker::{
        link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::badc_backend::object::elf_abi::PT_GNU_RELRO;
    use crate::c5::compiler::CompileOptions;
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    const MEM_READ: u32 = 0x4000_0000;
    const MEM_WRITE: u32 = 0x8000_0000;
    const SG_READ_ONLY: u32 = 0x10;
    // `clean_tab` holds no relocation and stays in the pure prefix;
    // `mixer` carries a function pointer and a literal address, so it
    // must move to the relro region. `wglob` anchors the writable side.
    // The unit supplies `__c5_entry`, so the link stays freestanding and
    // needs no runtime on any of the five targets.
    let src_clean = "const char clean_tab[16] = \"CLEANTBLCLEANTB\";\n";
    let src_mixed = "\
        extern const char clean_tab[16];\n\
        static int probe(void) { return 1; }\n\
        struct ops { int (*p)(void); const char *n; };\n\
        const struct ops mixer = { probe, \"MIXEDTBL\" };\n\
        int wglob = 5;\n\
        void __c5_entry(void *sp, long off) {\n\
            (void)sp; (void)off; wglob += mixer.p() + clean_tab[0];\n\
        }\n";
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let unit = |src: &str| {
            let copts = CompileOptions::default().with_no_entry_point(true);
            let program = Compiler::with_options(alloc::string::String::from(src), target, copts)
                .compile()
                .expect("compile");
            let bytes = emit_native_with_options(&program, target, opts.clone()).expect("emit");
            parse_native_elf(&bytes).expect("parse")
        };
        let mut merged = link_native_objects(&[unit(src_clean), unit(src_mixed)]).expect("link");
        assert!(
            merged.data_ro_len < merged.data_relro_len,
            "{target:?}: the link must produce a non-empty relro region"
        );
        let plt = crate::emit_plt_for(&mut merged, target, false).expect("plt");
        let image = write_native_image_from_merged(
            &merged,
            &plt,
            "__c5_entry",
            None,
            OutputKind::Executable,
            target,
            None,
        )
        .expect("write executable");
        let holds =
            |off: usize, len: usize, needle: &[u8]| contains(&image[off..off + len], needle);
        match target {
            Target::ElfAarch64(_) | Target::ElfX64(_) => {
                let (_, off, len) =
                    elf_phdr_file_range(&image, PT_GNU_RELRO).expect("PT_GNU_RELRO");
                assert!(
                    holds(off, len, b"MIXEDTBL"),
                    "{target:?}: relocated const outside PT_GNU_RELRO"
                );
            }
            Target::MacOSAarch64 => {
                let (off, len) = macho_section_range(&image, "__DATA_CONST", "__const")
                    .expect("__DATA_CONST,__const section");
                assert!(
                    holds(off, len, b"MIXEDTBL"),
                    "relocated const not in __DATA_CONST,__const"
                );
                assert_eq!(
                    macho_segment_flags(&image, "__DATA_CONST").expect("__DATA_CONST segment")
                        & SG_READ_ONLY,
                    SG_READ_ONLY,
                    "__DATA_CONST must carry SG_READ_ONLY"
                );
                let (doff, dlen) =
                    macho_section_range(&image, "__DATA", "__data").expect("__DATA,__data");
                assert!(
                    !holds(doff, dlen, b"MIXEDTBL"),
                    "relocated const also present in writable __DATA,__data"
                );
            }
            Target::PeX64(_) | Target::PeAarch64(_) => {
                let (chars, off, len) = pe_section(&image, ".rdata").expect(".rdata section");
                assert_eq!(
                    chars & MEM_READ,
                    MEM_READ,
                    "{target:?}: .rdata not MEM_READ"
                );
                assert_eq!(chars & MEM_WRITE, 0, "{target:?}: .rdata is writable");
                assert!(
                    holds(off, len, b"MIXEDTBL"),
                    "{target:?}: relocated const not in .rdata"
                );
                let (_, doff, dlen) = pe_section(&image, ".data").expect(".data section");
                assert!(
                    !holds(doff, dlen, b"MIXEDTBL"),
                    "{target:?}: relocated const also present in .data"
                );
            }
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {}
        }
    }
}

/// A relocatable object compiled for a link that applies its
/// relocations after mapping keeps `.rodata` pure: only the
/// relocation-carrying `const` goes to `.data.rel.ro`. A section is the
/// atom of placement, so a `.rodata` carrying relocations forces the
/// link to move the whole section -- and with it the unit's pure
/// `const` objects -- into the relro region, which is the placement
/// this separation recovers. Without the flag the object keeps such
/// storage in `.rodata` for a link that resolves the relocation
/// statically.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn relro_const_leaves_the_rodata_prefix_intact_in_every_target() {
    use crate::badc_backend::linker::{
        link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::badc_backend::object::elf_abi::PT_GNU_RELRO;
    use crate::c5::compiler::CompileOptions;
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    const MEM_WRITE: u32 = 0x8000_0000;
    // One unit mixing a pure `const` with a relocation-carrying one.
    // `mixer.tag` is the probe for the relocated object itself; the
    // literal it points at is a pure `const` of its own and rides the
    // prefix, so it cannot stand in for it.
    let src = "\
        const char pure_tab[16] = \"PURETABPURETAB\";\n\
        static int probe(void) { return 1; }\n\
        struct ops { int (*p)(void); char tag[8]; };\n\
        const struct ops mixer = { probe, \"MIXTAG\" };\n\
        int wglob = 5;\n\
        void __c5_entry(void *sp, long off) {\n\
            (void)sp; (void)off; wglob += mixer.p() + pure_tab[0] + mixer.tag[0];\n\
        }\n";
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let object = |pic_link: bool| {
            let copts = CompileOptions::default().with_no_entry_point(true);
            let program = Compiler::with_options(alloc::string::String::from(src), target, copts)
                .compile()
                .expect("compile");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                pic_link,
                ..Default::default()
            };
            emit_native_with_options(&program, target, opts).expect("emit")
        };

        // A link that resolves the relocation statically keeps the default
        // assignment: both objects in `.rodata`, relocated through
        // `.rela.rodata`.
        let objs = super::linker::elf_data_objects(&object(false));
        assert_eq!(objs["pure_tab"].0, ".rodata", "{target:?}: pure const");
        assert_eq!(objs["mixer"].0, ".rodata", "{target:?}: static link form");

        let bytes = object(true);
        let objs = super::linker::elf_data_objects(&bytes);
        assert_eq!(
            objs["pure_tab"].0, ".rodata",
            "{target:?}: pure const must not follow the relocated one out of .rodata"
        );
        assert_eq!(
            objs["mixer"].0, ".data.rel.ro",
            "{target:?}: relocated const belongs in .data.rel.ro"
        );

        let mut merged =
            link_native_objects(&[parse_native_elf(&bytes).expect("parse")]).expect("link");
        assert!(
            merged.data_ro_len > 0 && merged.data_relro_len > merged.data_ro_len,
            "{target:?}: the link must keep a read-only prefix and a relro region"
        );
        let plt = crate::emit_plt_for(&mut merged, target, false).expect("plt");
        let image = write_native_image_from_merged(
            &merged,
            &plt,
            "__c5_entry",
            None,
            OutputKind::Executable,
            target,
            None,
        )
        .expect("write executable");
        let holds =
            |off: usize, len: usize, needle: &[u8]| contains(&image[off..off + len], needle);
        match target {
            Target::ElfAarch64(_) | Target::ElfX64(_) => {
                let loads = elf_load_file_ranges(&image);
                assert!(
                    loads
                        .iter()
                        .any(|&(f, o, l)| f == 4 && contains(&image[o..o + l], b"PURETAB")),
                    "{target:?}: pure const outside every PF_R-only load"
                );
                let (_, roff, rlen) =
                    elf_phdr_file_range(&image, PT_GNU_RELRO).expect("PT_GNU_RELRO");
                assert!(
                    holds(roff, rlen, b"MIXTAG"),
                    "{target:?}: relocated const outside PT_GNU_RELRO"
                );
                assert!(
                    !holds(roff, rlen, b"PURETAB"),
                    "{target:?}: pure const demoted into PT_GNU_RELRO"
                );
            }
            Target::MacOSAarch64 => {
                let (off, len) =
                    macho_section_range(&image, "__TEXT", "__const").expect("__TEXT,__const");
                assert!(
                    holds(off, len, b"PURETAB"),
                    "pure const not in __TEXT,__const"
                );
                let (croff, crlen) = macho_section_range(&image, "__DATA_CONST", "__const")
                    .expect("__DATA_CONST,__const");
                assert!(
                    holds(croff, crlen, b"MIXTAG"),
                    "relocated const not in __DATA_CONST,__const"
                );
                assert!(
                    !holds(croff, crlen, b"PURETAB"),
                    "pure const demoted into __DATA_CONST"
                );
            }
            Target::PeX64(_) | Target::PeAarch64(_) => {
                let (chars, off, len) = pe_section(&image, ".rdata").expect(".rdata section");
                assert_eq!(chars & MEM_WRITE, 0, "{target:?}: .rdata is writable");
                assert!(
                    holds(off, len, b"PURETAB") && holds(off, len, b"MIXTAG"),
                    "{target:?}: const storage not in .rdata"
                );
                let (_, doff, dlen) = pe_section(&image, ".data").expect(".data section");
                assert!(
                    !holds(doff, dlen, b"PURETAB") && !holds(doff, dlen, b"MIXTAG"),
                    "{target:?}: const storage also present in .data"
                );
            }
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {}
        }
    }
}

/// An object compiled for a link that resolves its relocations
/// statically, then handed to this toolchain's own linker instead:
/// every image it writes is `ET_DYN`, so the relocation needs a
/// load-time fixup and a section is the atom of placement, which costs
/// the whole `.rodata` the read-only prefix. `ld` refuses such an
/// object for a `-pie` link outright, so there is no reference
/// placement to match; what has to hold is that the demotion lands the
/// storage in the relro region rather than in writable data, and that
/// the region's end anchors on the maximum page size so the loader's
/// re-protection covers it under every runtime page size.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn statically_relocated_object_keeps_const_storage_read_only_when_linked() {
    use crate::badc_backend::linker::{
        link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::badc_backend::object::elf_abi::PT_GNU_RELRO;
    use crate::c5::compiler::CompileOptions;
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "\
        const char pure_tab[16] = \"PURETABPURETAB\";\n\
        static int probe(void) { return 1; }\n\
        struct ops { int (*p)(void); char tag[8]; };\n\
        const struct ops mixer = { probe, \"MIXTAG\" };\n\
        int wglob = 5;\n\
        void __c5_entry(void *sp, long off) {\n\
            (void)sp; (void)off; wglob += mixer.p() + pure_tab[0] + mixer.tag[0];\n\
        }\n";
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        let copts = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(alloc::string::String::from(src), target, copts)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            pic_link: false,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        // The premise: both objects share one `.rodata`, which is what
        // makes the section the unit of the demotion below.
        let objs = super::linker::elf_data_objects(&bytes);
        assert_eq!(objs["pure_tab"].0, ".rodata", "{target:?}: pure const");
        assert_eq!(objs["mixer"].0, ".rodata", "{target:?}: relocated const");

        let mut merged =
            link_native_objects(&[parse_native_elf(&bytes).expect("parse")]).expect("link");
        assert_eq!(
            merged.data_ro_len, 0,
            "{target:?}: a relocated `.rodata` leaves no read-only prefix"
        );
        assert!(
            merged.data_relro_len > 0,
            "{target:?}: the demoted section must reach the relro region"
        );
        let plt = crate::emit_plt_for(&mut merged, target, false).expect("plt");
        let image = write_native_image_from_merged(
            &merged,
            &plt,
            "__c5_entry",
            None,
            OutputKind::Executable,
            target,
            None,
        )
        .expect("write executable");
        let (_, roff, rlen) = elf_phdr_file_range(&image, PT_GNU_RELRO).expect("PT_GNU_RELRO");
        // Both objects rode the demotion, and both stay inside the
        // span the loader re-protects: the placement is lost, the
        // read-only storage is not.
        for needle in [b"PURETAB".as_slice(), b"MIXTAG".as_slice()] {
            assert!(
                contains(&image[roff..roff + rlen], needle),
                "{target:?}: const storage outside PT_GNU_RELRO"
            );
        }
        // The loader aligns the span's end down to the runtime page
        // size, so a 4K-anchored end protects nothing on a 16K or 64K
        // kernel. aarch64 allows all three; x86_64 is always 4K.
        let max_page = if target == Target::LinuxAarch64 {
            0x1_0000
        } else {
            0x1000
        };
        assert_eq!(
            (roff + rlen) % max_page,
            0,
            "{target:?}: PT_GNU_RELRO must end on the maximum page size"
        );
    }
}

/// The direct single-TU image segregates `.data` into the same three
/// regions the multi-object link produces: `const` storage with no
/// relocated slot forms the read-only prefix, `const` storage whose
/// slot a relocation writes forms the relro region, and the rest stays
/// writable. One relocation-carrying object costs only itself the
/// prefix, not the whole unit.
///
/// The boundaries the writer is handed decide the placement, so they
/// are asserted directly; the image is then checked for the region a
/// format maps each range into. ELF splits them across a PF_R load and
/// `PT_GNU_RELRO` and Mach-O across `__TEXT,__const` and
/// `__DATA_CONST,__const`; PE carries both in `.rdata`, so there the
/// image check confirms protection and the boundaries carry the split.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn single_tu_const_storage_splits_into_regions_in_every_target() {
    use crate::badc_backend::object::elf_abi::PT_GNU_RELRO;
    use crate::c5::compiler::CompileOptions;
    use crate::{Compiler, NativeOptions, Target};
    const MEM_READ: u32 = 0x4000_0000;
    const MEM_WRITE: u32 = 0x8000_0000;
    const SG_READ_ONLY: u32 = 0x10;
    // `pure_tab` holds no relocation and rides the prefix. `mixer`
    // carries a pointer to a literal, so it belongs in relro; its
    // `tag` field is the byte probe for the object itself, distinct
    // from the literal it points at, which is a pure const of its own.
    // `wglob` anchors the writable side.
    let unit_pure = "\
        const char pure_tab[16] = \"PURETABPURETAB\";\n\
        int wglob = 5;\n\
        int main(void){ return pure_tab[0] + wglob; }\n";
    let unit_mixed = "\
        const char pure_tab[16] = \"PURETABPURETAB\";\n\
        struct ops { const char *n; char tag[8]; };\n\
        const struct ops mixer = { \"MIXEDLIT\", \"MIXTAG\" };\n\
        int wglob = 5;\n\
        int main(void){ return pure_tab[0] + mixer.tag[0] + wglob; }\n";
    // A relocation-carrying const alone: nothing else is const, so the
    // prefix is empty and the relro region carries the unit's only
    // protected object.
    let unit_reloc = "\
        char wtarget[8] = \"WTARGET\";\n\
        struct ops { char *n; char tag[8]; };\n\
        const struct ops solo = { wtarget, \"SOLOTAG\" };\n\
        int main(void){ return solo.tag[0]; }\n";
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let emit = |src: &str| {
            let program = Compiler::with_options(
                alloc::string::String::from(src),
                target,
                CompileOptions::default(),
            )
            .compile()
            .expect("compile");
            let (image, regions) = crate::badc_backend::object::single_tu_image_for_test(
                &program,
                target,
                NativeOptions::default(),
            )
            .expect("emit");
            (image.image, regions)
        };
        let region =
            |r: &crate::badc_backend::object::SingleTuRegions, name: &str| -> &'static str {
                let off = r
                    .sym_offsets
                    .iter()
                    .find(|(n, _)| n == name)
                    .unwrap_or_else(|| panic!("{target:?}: no symbol `{name}`"))
                    .1 as usize;
                if off < r.ro_len {
                    "ro"
                } else if off < r.relro_len {
                    "relro"
                } else {
                    "rw"
                }
            };

        let (_, pure) = emit(unit_pure);
        assert_eq!(region(&pure, "pure_tab"), "ro", "{target:?}: pure const");
        assert_eq!(region(&pure, "wglob"), "rw", "{target:?}: writable global");
        assert_eq!(
            pure.ro_len, pure.relro_len,
            "{target:?}: a unit with no relocated const needs no relro region"
        );

        let (image, mixed) = emit(unit_mixed);
        assert_eq!(
            region(&mixed, "pure_tab"),
            "ro",
            "{target:?}: a relocated const must not cost the prefix to the rest of the unit"
        );
        assert_eq!(
            region(&mixed, "mixer"),
            "relro",
            "{target:?}: relocated const belongs in the relro region"
        );
        assert_eq!(region(&mixed, "wglob"), "rw", "{target:?}: writable global");
        assert!(
            mixed.ro_len > 0 && mixed.relro_len > mixed.ro_len,
            "{target:?}: the mixed unit must produce both regions"
        );

        let (_, solo) = emit(unit_reloc);
        assert_eq!(
            region(&solo, "solo"),
            "relro",
            "{target:?}: a relocated const alone still belongs in relro"
        );
        assert_eq!(
            region(&solo, "wtarget"),
            "rw",
            "{target:?}: writable target stays writable"
        );

        // The mixed image: the prefix probe in the region the format
        // maps read-only, the relro probe in the re-protected one, and
        // neither in writable storage.
        let holds =
            |off: usize, len: usize, needle: &[u8]| contains(&image[off..off + len], needle);
        match target {
            Target::ElfAarch64(_) | Target::ElfX64(_) => {
                use crate::badc_backend::object::elf_abi::PF_W;
                let loads = elf_load_file_ranges(&image);
                assert!(
                    loads
                        .iter()
                        .any(|&(f, o, l)| f == 4 && contains(&image[o..o + l], b"PURETAB")),
                    "{target:?}: pure const outside every PF_R-only load"
                );
                let (_, roff, rlen) =
                    elf_phdr_file_range(&image, PT_GNU_RELRO).expect("PT_GNU_RELRO");
                assert!(
                    holds(roff, rlen, b"MIXTAG"),
                    "{target:?}: relocated const outside PT_GNU_RELRO"
                );
                for &(f, o, l) in &loads {
                    if f & PF_W != 0 {
                        assert!(
                            !contains(&image[o..o + l], b"PURETAB"),
                            "{target:?}: pure const also present in a PF_W load"
                        );
                    }
                }
            }
            Target::MacOSAarch64 => {
                let (off, len) =
                    macho_section_range(&image, "__TEXT", "__const").expect("__TEXT,__const");
                assert!(
                    holds(off, len, b"PURETAB"),
                    "pure const not in __TEXT,__const"
                );
                let (croff, crlen) = macho_section_range(&image, "__DATA_CONST", "__const")
                    .expect("__DATA_CONST,__const");
                assert!(
                    holds(croff, crlen, b"MIXTAG"),
                    "relocated const not in __DATA_CONST,__const"
                );
                assert_eq!(
                    macho_segment_flags(&image, "__DATA_CONST").expect("__DATA_CONST segment")
                        & SG_READ_ONLY,
                    SG_READ_ONLY,
                    "__DATA_CONST must carry SG_READ_ONLY"
                );
                let (doff, dlen) =
                    macho_section_range(&image, "__DATA", "__data").expect("__DATA,__data");
                assert!(
                    !holds(doff, dlen, b"PURETAB") && !holds(doff, dlen, b"MIXTAG"),
                    "const storage also present in writable __DATA,__data"
                );
            }
            Target::PeX64(_) | Target::PeAarch64(_) => {
                let (chars, off, len) = pe_section(&image, ".rdata").expect(".rdata section");
                assert_eq!(
                    chars & MEM_READ,
                    MEM_READ,
                    "{target:?}: .rdata not MEM_READ"
                );
                assert_eq!(chars & MEM_WRITE, 0, "{target:?}: .rdata is writable");
                assert!(
                    holds(off, len, b"PURETAB") && holds(off, len, b"MIXTAG"),
                    "{target:?}: const storage not in .rdata"
                );
                let (_, doff, dlen) = pe_section(&image, ".data").expect(".data section");
                assert!(
                    !holds(doff, dlen, b"PURETAB") && !holds(doff, dlen, b"MIXTAG"),
                    "{target:?}: const storage also present in .data"
                );
            }
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {}
        }
    }
}

/// x86_64 switch dispatch tables (`Build::rodata`) belong to the
/// read-only image: the ELF writer already places them in the PF_R
/// load; the PE writer carries them at the 8-aligned tail of
/// `.rdata` instead of folding them into `.text`.
#[cfg(badc_x86_64)]
#[test]
fn pe_switch_tables_ride_rdata_not_text() {
    use crate::{NativeOptions, Target};
    let program = super::compile_fixture_bare("switch_jump_table_dense.c");
    let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::WindowsX64,
        NativeOptions::default(),
    )
    .expect("emit WindowsX64");
    let (chars, _, _) = pe_section(&bytes, ".rdata").expect(".rdata section");
    assert_eq!(chars & 0x8000_0000, 0, ".rdata is writable");
    // Contrast against a switch-free image: the tables (plus any
    // const data), not just the fingerprint, must account for the
    // section's extent.
    let (vsize, _, _) = pe_section_dims(&bytes, b".rdata\0\0").expect(".rdata dims");
    let plain = crate::badc_backend::object::emit_native_single_tu_for_test(
        &super::compile_str_bare("int main(void){ return 0; }"),
        Target::WindowsX64,
        NativeOptions::default(),
    )
    .expect("emit plain WindowsX64");
    let (base_vsize, _, _) = pe_section_dims(&plain, b".rdata\0\0").expect("baseline dims");
    assert!(
        vsize > base_vsize,
        ".rdata must carry the dispatch tables past the fingerprint ({vsize} vs {base_vsize})"
    );
}

/// Every emitted target gets one PLT trampoline per import
/// plus a matching local-name symbol table entry. The
/// trampoline lets `gdb b malloc` resolve into the produced
/// binary instead of getting lost in the dynamic linker; the
/// local symbol gives the trampoline a real name (`nm` shows
/// it, `objdump -d` annotates calls with `malloc@plt`-style
/// labels).
///
/// Cross-target structural check: a tiny program that calls
/// `puts` emits a binary whose bytes contain the import name
/// at least twice -- once in the dynamic-import table and once
/// in the static symtab (PE COFF symtab / ELF `.symtab` /
/// Mach-O `__LINKEDIT` symbol entries).
#[test]
fn plt_trampoline_local_names_appear_in_every_target() {
    use crate::NativeOptions;
    // Call `puts` so the resolver pulls it in as an import on
    // every target (the test prelude `#include <stdio.h>` is
    // already wired up via `compile_str`). With the import in
    // hand, the assertions below check that the binary's bytes
    // contain the import name at least twice -- once in the
    // dynamic-import table and once in the static (PLT-trampoline)
    // symbol table the linker emits per target.
    let program = super::compile_str("int main() { puts(\"x\"); return 0; }");
    let needle = b"puts";
    for target in super::native_targets() {
        let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            target,
            NativeOptions::default(),
        )
        .unwrap_or_else(|e| panic!("emit_native({target:?}): {e}"));
        let occurrences = bytes.windows(needle.len()).filter(|w| *w == needle).count();
        assert!(
            occurrences >= 2,
            "{target:?}: expected `puts` byte sequence at least twice (dynamic \
             import + local PLT-trampoline symbol), found {occurrences}"
        );
    }
}

/// A profiler attributes a sample by `[st_value, st_value + st_size)`,
/// so every defined function must carry a non-zero `st_size` in the ELF
/// `.symtab` -- perf / `nm` / `gdb` otherwise cannot name the address.
/// The static `priv` exercises the merged-path local-symbol carry
/// (`link_native_objects` -> `local_funcs` -> synth `func_names`), which
/// a previous globals-only attempt missed; `pub` / `main` cover the
/// global path. Link the program and confirm all three appear as sized
/// `STT_FUNC` symbols.
#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn defined_functions_get_sized_symtab_entries() {
    use crate::{NativeOptions, Target};
    // Compile without the header prelude: the program needs no libc,
    // and pulling the prelude would drag a tentative `environ` into the
    // link alongside the runtime's definition.
    let program = super::compile_str_bare(
        "static int priv(int x){return x*x;} \
         int pub(int x){return priv(x)+1;} \
         int main(){return pub(7);}",
    );
    let bytes =
        super::link_executable_with_runtime(&program, Target::LinuxX64, NativeOptions::default())
            .expect("link LinuxX64");
    let funcs = elf_func_symbols(&bytes);
    for name in ["priv", "pub", "main"] {
        let size = funcs.iter().find(|(n, _)| n == name).map(|(_, s)| *s);
        assert!(
            matches!(size, Some(s) if s > 0),
            "function `{name}` must have a non-zero .symtab st_size; got {size:?} \
             (all FUNC symbols: {funcs:?})"
        );
    }
}

/// `#pragma binding(data libc::environ, "__environ")` (in `<unistd.h>`,
/// `__linux__`) records a data-import copy relocation in the object's
/// `.note.badc`, mapping the local `environ` to the host's `__environ`.
/// The linker turns it into an `R_*_COPY` against runtime.c's environ
/// slot (verified end to end by the native demos); here the object-level
/// contract is locked: the host symbol name reaches the relocatable
/// object, and a program with no environ binding carries none.
#[test]
fn environ_data_binding_records_copy_relocation() {
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    let target = super::test_elf_target();
    let emit_obj = |src: &str| -> alloc::vec::Vec<u8> {
        // The binding is `__linux__`-gated, so compile for a Linux
        // target; the host may be macOS, where environ takes a different
        // form.
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::default()
        };
        emit_native_with_options(&program, target, opts).expect("emit")
    };
    let has_host_symbol = |bytes: &[u8]| {
        let needle = b"__environ";
        bytes.windows(needle.len()).any(|w| w == needle)
    };

    let with_env = emit_obj("#include <unistd.h>\nint main(void){ return environ != 0; }");
    assert!(
        has_host_symbol(&with_env),
        "a program referencing environ must record the __environ copy relocation"
    );

    let without_env = emit_obj("int main(void){ return 0; }");
    assert!(
        !has_host_symbol(&without_env),
        "a program with no environ binding must not record __environ"
    );
}

/// The Windows headers declare `setenv`, `unsetenv` and `realpath` no more
/// than mingw-w64's do, and declare its one-argument `mkdir`, so a program's
/// own Windows fallbacks -- a `static void setenv`, a `static char *realpath`
/// over `_fullpath` -- compile there and a `mkdir(path)` calls the CRT's. The
/// same fallback is a conflicting redeclaration where the headers declare
/// POSIX's.
#[test]
fn windows_headers_leave_posix_fallbacks_to_the_program() {
    use crate::{Compiler, Target};
    const SRC: &str = "#include <limits.h>\n#include <stdlib.h>\n#include <unistd.h>\n\
        static void setenv(const char *name, const char *value, int overwrite)\n\
        { if (overwrite || !getenv(name)) _putenv_s(name, value); }\n\
        static int unsetenv(const char *name) { return _putenv_s(name, \"\"); }\n\
        static char *realpath(const char *path, char *buf)\n\
        { return _fullpath(buf, path, PATH_MAX); }\n\
        int main(void) { char b[PATH_MAX]; setenv(\"K\", \"V\", 0);\n\
          return unsetenv(\"K\") + mkdir(realpath(\".\", b)); }\n";
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        if let Err(e) = Compiler::with_target(SRC.to_string(), target).compile() {
            panic!("{target:?}: {e}");
        }
    }
    let posix = "#include <stdlib.h>\n\
        static void setenv(const char *name, const char *value, int overwrite) {}\n\
        int main(void) { return 0; }\n";
    let err = Compiler::with_target(posix.to_string(), Target::LinuxX64)
        .compile()
        .expect_err("POSIX <stdlib.h> declares setenv");
    assert!(
        alloc::format!("{err}").contains("conflicting types for `setenv`"),
        "{err}"
    );
}

/// The POSIX functions mingw-w64's headers do not declare are undeclared on
/// the Windows targets, so a program's own function of the name compiles
/// whatever its type; the POSIX headers that declare the rest are not found
/// there. The same unit is a conflicting redeclaration where the headers
/// declare POSIX's.
#[test]
fn windows_headers_leave_undeclared_posix_names_to_the_program() {
    use crate::{Compiler, Target};
    const MINGW: &str = "#include <unistd.h>\n#include <stdlib.h>\n#include <signal.h>\n\
        #include <sys/stat.h>\n";
    const POSIX: &[&str] = &[
        "termios.h",
        "sys/mman.h",
        "pwd.h",
        "grp.h",
        "poll.h",
        "sys/wait.h",
        "sys/socket.h",
        "netdb.h",
    ];
    const NAMES: &[&str] = &[
        "fork",
        "pipe",
        "getuid",
        "fsync",
        "lstat",
        "kill",
        "random",
        "tcgetattr",
        "mmap",
        "getpwuid",
        "getgrgid",
        "poll",
        "waitpid",
        "socketpair",
        "hstrerror",
    ];
    let mut body = alloc::string::String::new();
    for n in NAMES {
        body += &alloc::format!("static void {n}(void) {{}}\n");
    }
    body += "int main(void) {\n";
    for n in NAMES {
        body += &alloc::format!("    {n}();\n");
    }
    body += "    return 0;\n}\n";
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        if let Err(e) = Compiler::with_target(alloc::format!("{MINGW}{body}"), target).compile() {
            panic!("{target:?}: {e}");
        }
        for h in POSIX {
            let src = alloc::format!("#include <{h}>\n");
            let err = Compiler::with_target(src, target).compile().expect_err(h);
            assert!(
                alloc::format!("{err}").contains("[B1010]"),
                "{target:?}: {err}"
            );
        }
    }
    let posix: alloc::string::String = POSIX
        .iter()
        .map(|h| alloc::format!("#include <{h}>\n"))
        .collect();
    let err = Compiler::with_target(alloc::format!("{MINGW}{posix}{body}"), Target::LinuxX64)
        .compile()
        .expect_err("POSIX <unistd.h> declares fork");
    assert!(
        alloc::format!("{err}").contains("conflicting types for `fork`"),
        "{err}"
    );
}

/// Every function the Windows `<pthread.h>` and `<sched.h>` declare has a
/// definition the link finds, in the C-library sources it offers like
/// archive members. The PE fixtures run them on a Windows host; this links
/// them on any host.
#[cfg(feature = "assembler")]
#[test]
fn windows_pthread_declarations_link() {
    use crate::{Compiler, NativeOptions};
    const SRC: &str = "#include <pthread.h>\n#include <sched.h>\n\
        typedef void (*fn)(void);\n\
        static const fn used[] = {\n\
          (fn)pthread_create, (fn)pthread_join, (fn)pthread_exit, (fn)pthread_detach,\n\
          (fn)pthread_self, (fn)pthread_equal, (fn)pthread_once,\n\
          (fn)pthread_key_create, (fn)pthread_key_delete,\n\
          (fn)pthread_setspecific, (fn)pthread_getspecific,\n\
          (fn)pthread_mutex_init, (fn)pthread_mutex_lock, (fn)pthread_mutex_trylock,\n\
          (fn)pthread_mutex_unlock, (fn)pthread_mutex_destroy,\n\
          (fn)pthread_mutexattr_init, (fn)pthread_mutexattr_settype,\n\
          (fn)pthread_mutexattr_destroy,\n\
          (fn)pthread_cond_init, (fn)pthread_cond_destroy, (fn)pthread_cond_wait,\n\
          (fn)pthread_cond_timedwait, (fn)pthread_cond_signal, (fn)pthread_cond_broadcast,\n\
          (fn)pthread_condattr_init, (fn)pthread_condattr_destroy,\n\
          (fn)pthread_condattr_setclock,\n\
          (fn)pthread_attr_init, (fn)pthread_attr_destroy, (fn)pthread_attr_setdetachstate,\n\
          (fn)pthread_attr_setstacksize, (fn)pthread_attr_setscope,\n\
          (fn)pthread_attr_setschedpolicy, (fn)pthread_attr_setschedparam,\n\
          (fn)pthread_attr_getschedparam, (fn)pthread_attr_getguardsize,\n\
          (fn)pthread_attr_getstack, (fn)pthread_attr_setinheritsched,\n\
          (fn)sched_yield, (fn)sched_get_priority_min, (fn)sched_get_priority_max,\n\
        };\n\
        int main(void) { return used[0] == 0 || pthread_atfork(0, 0, 0); }\n";
    for &target in super::PE_TARGETS {
        let program = Compiler::with_target(SRC.to_string(), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        if let Err(e) =
            super::link_executable_with_runtime(&program, target, NativeOptions::default())
        {
            panic!("{target:?}: {e}");
        }
    }
}

/// Links a unit that takes the address of each `(name, ..)` after `headers`
/// for `target` and checks that each is imported as `symbol` from `dll`.
fn assert_windows_imports(
    target: crate::Target,
    headers: &str,
    imports: &[(&str, &str, &str)],
) -> alloc::vec::Vec<u8> {
    let mut src =
        alloc::format!("{headers}typedef void (*fn)(void);\nstatic const fn used[] = {{\n");
    for (name, ..) in imports {
        src += &alloc::format!("    (fn){name},\n");
    }
    src += "};\nint main(void) { return used[0] == 0; }\n";
    let symbols: alloc::vec::Vec<_> = imports.iter().map(|&(_, s, d)| (s, d)).collect();
    assert_windows_unit_imports(target, &src, &symbols)
}

/// Links `src` for `target`, which compiles with no diagnostic and no
/// auto-included header, checks that each `(symbol, dll)` is imported, and
/// returns the image.
fn assert_windows_unit_imports(
    target: crate::Target,
    src: &str,
    imports: &[(&str, &str)],
) -> alloc::vec::Vec<u8> {
    use crate::{Compiler, NativeOptions};
    let program = Compiler::with_target(src.to_string(), target)
        .compile()
        .unwrap_or_else(|e| panic!("{target:?}: {e}"));
    assert!(
        program.warnings.is_empty() && program.notes.is_empty(),
        "{target:?}: {:?} {:?}",
        program.warnings,
        program.notes
    );
    let image = super::link_executable_with_runtime(&program, target, NativeOptions::default())
        .unwrap_or_else(|e| panic!("{target:?}: {e}"));
    for (symbol, dll) in imports {
        assert_eq!(
            pe_import_dll_of(&image, symbol).as_deref(),
            Some(*dll),
            "{target:?}: {symbol}"
        );
    }
    image
}

/// The user32, gdi32, opengl32 and advapi32 functions `<windows.h>`
/// declares are imported from the DLL whose import library defines them in
/// mingw-w64, with no binding of the program's own.
#[cfg(feature = "assembler")]
#[test]
fn windows_h_imports_its_win32_functions_from_their_dlls() {
    for &target in super::PE_TARGETS {
        assert_windows_imports(
            target,
            "#include <windows.h>\n",
            &[
                ("ShowWindow", "ShowWindow", "user32.dll"),
                ("CreateWindowExW", "CreateWindowExW", "user32.dll"),
                ("GetUpdateRect", "GetUpdateRect", "user32.dll"),
                ("GetUpdateRgn", "GetUpdateRgn", "user32.dll"),
                ("GetMessageW", "GetMessageW", "user32.dll"),
                ("PeekMessageW", "PeekMessageW", "user32.dll"),
                ("DispatchMessageW", "DispatchMessageW", "user32.dll"),
                ("PostQuitMessage", "PostQuitMessage", "user32.dll"),
                ("SetCapture", "SetCapture", "user32.dll"),
                ("ReleaseCapture", "ReleaseCapture", "user32.dll"),
                ("SetRect", "SetRect", "user32.dll"),
                (
                    "IsClipboardFormatAvailable",
                    "IsClipboardFormatAvailable",
                    "user32.dll",
                ),
                ("UnregisterClassW", "UnregisterClassW", "user32.dll"),
                ("BitBlt", "BitBlt", "gdi32.dll"),
                ("SwapBuffers", "SwapBuffers", "gdi32.dll"),
                ("wglMakeCurrent", "wglMakeCurrent", "opengl32.dll"),
                ("RegGetValueW", "RegGetValueW", "advapi32.dll"),
            ],
        );
    }
}

/// The event-log, `RegDeleteTree` and `GetOEMCP` calls `<windows.h>`
/// declares, and the CRT's `_wcsnicmp` and `_wopen` / `_open`, which read
/// the mode only with `_O_CREAT`, compile without a diagnostic in the forms
/// mingw-w64 declares and import the entry points their DLLs export.
#[cfg(feature = "assembler")]
#[test]
fn windows_event_log_registry_tree_and_crt_wide_calls_compile_silently() {
    const SRC: &str = "#include <windows.h>\n#include <wchar.h>\n#include <io.h>\n\
        #include <fcntl.h>\n\
        _Static_assert(EVENTLOG_SUCCESS == 0 && EVENTLOG_ERROR_TYPE == 1 &&\n\
            EVENTLOG_WARNING_TYPE == 2 && EVENTLOG_INFORMATION_TYPE == 4 &&\n\
            EVENTLOG_AUDIT_SUCCESS == 8 && EVENTLOG_AUDIT_FAILURE == 0x10, \"\");\n\
        int main(void)\n{\n\
            HANDLE ev = RegisterEventSourceW(NULL, L\"probe\");\n\
            LPCWSTR msg = L\"probe\";\n\
            if (ev) {\n\
                ReportEventW(ev, EVENTLOG_INFORMATION_TYPE, 0, 1, NULL, 1, 0, &msg, NULL);\n\
                DeregisterEventSource(ev);\n\
            }\n\
            int fd = _wopen(L\"NUL\", _O_RDONLY) + _open(\"NUL\", _O_RDONLY);\n\
            return (int)GetOEMCP() + (int)RegDeleteTreeW(HKEY_CURRENT_USER, L\"absent\")\n\
                   + _wcsnicmp(L\"ABC\", L\"abd\", 2) + fd * 0;\n\
        }\n";
    const A: &str = "advapi32.dll";
    const M: &str = "msvcrt.dll";
    for &target in super::PE_TARGETS {
        assert_windows_unit_imports(
            target,
            SRC,
            &[
                ("RegisterEventSourceW", A),
                ("ReportEventW", A),
                ("DeregisterEventSource", A),
                ("RegDeleteTreeW", A),
                ("GetOEMCP", "kernel32.dll"),
                ("_wopen", M),
                ("_open", M),
                ("_wcsnicmp", M),
            ],
        );
    }
}

/// A generic Win32 name selects the W form under `UNICODE` and the A form
/// otherwise, as mingw-w64's `__MINGW_NAME_AW` / `__MINGW_TYPEDEF_AW` do:
/// each function imports its suffixed entry point, each type is its
/// suffixed struct, and `TEXT` / `MAKEINTRESOURCE` follow. `<winsock2.h>`
/// and `<rpc.h>` map their names the same way.
#[cfg(feature = "assembler")]
#[test]
fn windows_generic_names_follow_unicode() {
    const K: &str = "kernel32.dll";
    const U: &str = "user32.dll";
    const A: &str = "advapi32.dll";
    const V: &str = "version.dll";
    const R: &str = "rpcrt4.dll";
    const S: &str = "ws2_32.dll";
    let functions = [
        ("CompareString", K),
        ("CreateDirectory", K),
        ("CreateEvent", K),
        ("CreateFile", K),
        ("CreateFileTransacted", K),
        ("CreateMutex", K),
        ("CreateProcess", K),
        ("CreateSemaphore", K),
        ("DeleteFile", K),
        ("ExpandEnvironmentStrings", K),
        ("FillConsoleOutputCharacter", K),
        ("FindFirstFile", K),
        ("FindNextFile", K),
        ("FoldString", K),
        ("FormatMessage", K),
        ("GetConsoleTitle", K),
        ("GetCurrentDirectory", K),
        ("GetDiskFreeSpace", K),
        ("GetEnvironmentVariable", K),
        ("GetFileAttributes", K),
        ("GetFullPathName", K),
        ("GetModuleFileName", K),
        ("GetModuleHandle", K),
        ("GetStringTypeEx", K),
        ("GetSystemDirectory", K),
        ("GetTempFileName", K),
        ("GetTempPath", K),
        ("GetVersionEx", K),
        ("GetWindowsDirectory", K),
        ("LoadLibrary", K),
        ("LoadLibraryEx", K),
        ("MoveFileEx", K),
        ("OpenEvent", K),
        ("OutputDebugString", K),
        ("PeekConsoleInput", K),
        ("ReadConsole", K),
        ("ReadConsoleInput", K),
        ("RemoveDirectory", K),
        ("ScrollConsoleScreenBuffer", K),
        ("SearchPath", K),
        ("SetConsoleTitle", K),
        ("SetCurrentDirectory", K),
        ("SetFileAttributes", K),
        ("VerifyVersionInfo", K),
        ("WriteConsole", K),
        ("WriteConsoleInput", K),
        ("lstrcpy", K),
        ("CreateWindowEx", U),
        ("DefWindowProc", U),
        ("EnumDisplayDevices", U),
        ("GetMonitorInfo", U),
        ("GetRawInputDeviceInfo", U),
        ("GetWindowLong", U),
        ("GetWindowLongPtr", U),
        ("LoadCursor", U),
        ("LoadIcon", U),
        ("MapVirtualKey", U),
        ("PostMessage", U),
        ("RegisterClass", U),
        ("SendMessage", U),
        ("SetWindowLong", U),
        ("SetWindowLongPtr", U),
        ("SetWindowText", U),
        ("CryptAcquireContext", A),
        ("LookupPrivilegeValue", A),
        ("RegDeleteTree", A),
        ("RegisterEventSource", A),
        ("ReportEvent", A),
        ("CreateHardLink", K),
        ("CreateSymbolicLink", K),
        ("GetComputerNameEx", K),
        ("GetDiskFreeSpaceEx", K),
        ("GetDriveType", K),
        ("GetFileAttributesEx", K),
        ("GetFinalPathNameByHandle", K),
        ("GetLongPathName", K),
        ("GetNamedPipeHandleState", K),
        ("NeedCurrentDirectoryForExePath", K),
        ("SetEnvironmentVariable", K),
        ("ChangeDisplaySettingsEx", U),
        ("CharLower", U),
        ("CharLowerBuff", U),
        ("CharUpper", U),
        ("EnumDisplaySettings", U),
        ("GetKeyNameText", U),
        ("GetProp", U),
        ("LoadImage", U),
        ("RemoveProp", U),
        ("SetClassLongPtr", U),
        ("SetProp", U),
        ("ConvertStringSecurityDescriptorToSecurityDescriptor", A),
        ("GetUserName", A),
        ("RegConnectRegistry", A),
        ("RegCreateKey", A),
        ("RegCreateKeyEx", A),
        ("RegDeleteKey", A),
        ("RegDeleteKeyEx", A),
        ("RegDeleteValue", A),
        ("RegEnumKeyEx", A),
        ("RegEnumValue", A),
        ("RegGetValue", A),
        ("RegLoadKey", A),
        ("RegOpenKeyEx", A),
        ("RegQueryInfoKey", A),
        ("RegQueryValueEx", A),
        ("RegSaveKey", A),
        ("RegSetValueEx", A),
        ("GetFileVersionInfo", V),
        ("GetFileVersionInfoSize", V),
        ("VerQueryValue", V),
        ("RpcStringFree", R),
        ("UuidFromString", R),
        ("UuidToString", R),
        ("WSADuplicateSocket", S),
        ("WSASocket", S),
        ("WSAStringToAddress", S),
    ];
    let types = [
        "DEVMODE",
        "DISPLAY_DEVICE",
        "MONITORINFOEX",
        "OSVERSIONINFO",
        "OSVERSIONINFOEX",
        "STARTUPINFO",
        "STARTUPINFOEX",
        "WIN32_FIND_DATA",
        "WNDCLASS",
        "WSAPROTOCOL_INFO",
    ];
    for &target in super::PE_TARGETS {
        for (unicode, s, ch) in [("", "A", "CHAR"), ("#define UNICODE\n", "W", "WCHAR")] {
            let mut src = alloc::format!(
                "{unicode}#include <winsock2.h>\n#include <windows.h>\n#include <wincrypt.h>\n\
                 #include <rpc.h>\n\
                 _Static_assert(sizeof(TEXT(\"ab\")) == 3 * sizeof({ch}), \"\");\n\
                 _Static_assert(sizeof(*MAKEINTRESOURCE(1)) == sizeof({ch}), \"\");\n\
                 _Static_assert(sizeof(*IDC_ARROW) == sizeof({ch}), \"\");\n"
            );
            for t in types {
                src += &alloc::format!("{t}{s} *{t}_probe = ({t} *)0;\n");
            }
            src += "typedef void (*fn)(void);\nstatic const fn used[] = {\n";
            for (name, _) in &functions {
                src += &alloc::format!("    (fn){name},\n");
            }
            src += "};\nint main(void) { return used[0] == 0; }\n";
            let symbols: alloc::vec::Vec<String> = functions
                .iter()
                .map(|(n, _)| alloc::format!("{n}{s}"))
                .collect();
            let imports: alloc::vec::Vec<_> = (symbols.iter().zip(&functions))
                .map(|(sym, (_, dll))| (sym.as_str(), *dll))
                .collect();
            assert_windows_unit_imports(target, &src, &imports);
        }
    }
}

/// `<share.h>`'s sharing modes, the sharing opens `_sopen_s` / `_fsopen`,
/// `freopen_s` and the checked `mbstowcs_s` / `wcstombs_s` are declared in
/// the headers mingw-w64 declares them in, with its types and values, and
/// import msvcrt.dll's entry points; the generic `FindFirstFile` /
/// `WIN32_FIND_DATA` and `_TEXT` compile beside them.
#[cfg(feature = "assembler")]
#[test]
fn windows_sharing_opens_and_checked_conversions_import_msvcrt() {
    const SRC: &str = "#include <windows.h>\n#include <tchar.h>\n#include <share.h>\n\
        #include <stdio.h>\n#include <stdlib.h>\n#include <io.h>\n\
        _Static_assert(_SH_COMPAT == 0 && _SH_DENYRW == 0x10 && _SH_DENYWR == 0x20 &&\n\
            _SH_DENYRD == 0x30 && _SH_DENYNO == 0x40 && _SH_SECURE == 0x80 &&\n\
            SH_DENYNO == _SH_DENYNO, \"\");\n\
        int main(void)\n{\n\
            WIN32_FIND_DATA fd;\n\
            HANDLE h = FindFirstFile(_TEXT(\"*\"), &fd);\n\
            wchar_t w[8];\n\
            char c[8];\n\
            size_t n;\n\
            int fh;\n\
            FILE *f, *g;\n\
            if (h != INVALID_HANDLE_VALUE)\n\
                FindClose(h);\n\
            mbstowcs_s(&n, w, 8, \"abc\", 3);\n\
            wcstombs_s(&n, c, 8, w, 3);\n\
            _sopen_s(&fh, \"nul\", 0, _SH_DENYNO, 0);\n\
            f = _fsopen(\"nul\", \"r\", _SH_DENYNO);\n\
            return f && freopen_s(&g, \"nul\", \"r\", f) ? 0 : 1;\n\
        }\n";
    const M: &str = "msvcrt.dll";
    for &target in super::PE_TARGETS {
        assert_windows_unit_imports(
            target,
            SRC,
            &[
                ("FindFirstFileA", "kernel32.dll"),
                ("mbstowcs_s", M),
                ("wcstombs_s", M),
                ("_sopen_s", M),
                ("_fsopen", M),
                ("freopen_s", M),
            ],
        );
    }
}

/// mingw-w64's `<windows.h>` brings the x86 intrinsics on x86-64. The C
/// library's own sources take the Win32 surface without them, through
/// `<__badc_windows.h>`, which a program's `#include` does not reach.
#[cfg(feature = "inline-asm")]
#[test]
fn library_sources_take_the_win32_surface_without_the_intrinsics() {
    use crate::{CompileOptions, Compiler, Target};
    let probe = |header: &str, has: bool| {
        let test = if has { "ifndef" } else { "ifdef" };
        alloc::format!(
            "#include <{header}>\n#{test} _bit_scan_forward\n#error intrinsics\n#endif\n\
             void *f(void) {{ return (void *)CreateFileA; }}\n"
        )
    };
    let compile = |src: String, own: bool| {
        let opts = (CompileOptions::default())
            .with_no_entry_point(true)
            .with_own_source(own);
        Compiler::with_options(src, Target::WindowsX64, opts).compile()
    };
    compile(probe("windows.h", true), false).expect("<windows.h> with the intrinsics");
    compile(probe("__badc_windows.h", false), true).expect("the surface alone");
    assert!(compile(probe("__badc_windows.h", false), false).is_err());
    for (name, body) in crate::embedded_compiler_rt()
        .iter()
        .chain(crate::embedded_libc())
    {
        assert!(!body.contains("#include <windows.h>"), "{name}");
    }
}

/// `<stdlib.h>`'s `__clear_cache` reaches kernel32's FlushInstructionCache
/// through a reserved name, so a unit's own declaration of the Win32 name
/// with the SDK's types, before or after the header, and `<windows.h>`'s
/// agree; `<winsock2.h>` shares `struct timeval` and its timer macros with
/// a unit that defines it under `_TIMEVAL_DEFINED`, as mingw-w64's headers
/// do.
#[cfg(feature = "assembler")]
#[test]
fn windows_crt_headers_leave_win32_names_to_their_headers() {
    const SRC: &str = "int FlushInstructionCache(void *hProcess, const void *lpBaseAddress,\n\
        unsigned long long dwSize);\n\
        #define _TIMEVAL_DEFINED\n\
        struct timeval { long tv_sec; long tv_usec; };\n\
        #include <stdlib.h>\n#include <time.h>\n#include <winsock2.h>\n#include <windows.h>\n\
        int main(void)\n{\n\
            char code[16] = {0};\n\
            struct timeval t = {1, 2};\n\
            __clear_cache(code, code + sizeof code);\n\
            return FlushInstructionCache(GetCurrentProcess(), code, sizeof code) &&\n\
                   t.tv_usec == 2 ? 0 : 1;\n\
        }\n";
    const TIMER: &str = "#include <time.h>\n#include <winsock2.h>\n\
        int main(void)\n{\n\
            struct timeval a = {1, 2}, b = {1, 3};\n\
            timerclear(&a);\n\
            return !timerisset(&a) && timercmp(&a, &b, <) ? 0 : 1;\n\
        }\n";
    for &target in super::PE_TARGETS {
        assert_windows_unit_imports(
            target,
            SRC,
            &[
                ("FlushInstructionCache", "kernel32.dll"),
                ("GetCurrentProcess", "kernel32.dll"),
            ],
        );
        assert_windows_unit_imports(target, TIMER, &[]);
    }
}

/// The SDK's winsock.h and winsock2.h define `struct timeval` and the timer
/// macros unguarded, under `_WINSOCKAPI_`, and the UCRT's `<time.h>` defines
/// neither. On the Windows targets `<time.h>` defines neither either, and
/// `<sys/time.h>` defines them unless the SDK's headers did: both combine
/// with the SDK's definitions in either order in every language mode, and
/// gettimeofday takes the SDK's struct.
#[cfg(feature = "assembler")]
#[test]
fn windows_time_h_leaves_struct_timeval_to_the_winsock_headers() {
    use crate::{CStd, CompileOptions, Compiler};
    // The definitions as winsock2.h 10.0.26100.0 spells them.
    const SDK: &str = "#define _WINSOCK2API_\n#define _WINSOCKAPI_\n\
        struct timeval {\n        long    tv_sec;\n        long    tv_usec;\n};\n\
        #define timerisset(tvp)         ((tvp)->tv_sec || (tvp)->tv_usec)\n\
        #define timercmp(tvp, uvp, cmp) \\\n        ((tvp)->tv_sec cmp (uvp)->tv_sec || \\\n\
        \x20        (tvp)->tv_sec == (uvp)->tv_sec && (tvp)->tv_usec cmp (uvp)->tv_usec)\n\
        #define timerclear(tvp)         (tvp)->tv_sec = (tvp)->tv_usec = 0\n";
    const USE: &str = "int main(void)\n{\n\
        struct timeval a = {1, 2}, b = {1, 3};\n\
        timerclear(&a);\n\
        return !timerisset(&a) && timercmp(&a, &b, <) && gettimeofday(&b, 0) == 0 ? 0 : 1;\n\
        }\n";
    // Without the SDK's headers <time.h> leaves the tag free and
    // <sys/time.h> defines the struct and the macros.
    const UCRT: &str = "#include <time.h>\n#ifdef timerisset\n#error timerisset\n#endif\n\
        struct timeval { char own; };\nint main(void) { return 0; }\n";
    let units = [
        alloc::format!("{SDK}#include <time.h>\n#include <sys/time.h>\n{USE}"),
        alloc::format!("#include <time.h>\n{SDK}#include <sys/time.h>\n{USE}"),
        alloc::format!("#include <sys/time.h>\n{USE}"),
        UCRT.to_string(),
    ];
    for &target in super::PE_TARGETS {
        for std in ["c89", "c99", "c11", "c17", "c23", "gnu11", "gnu17", "gnu23"] {
            for src in &units {
                let opts = CompileOptions::default().with_std(CStd::from_dialect(std).unwrap());
                let program = Compiler::with_options(src.clone(), target, opts)
                    .compile()
                    .unwrap_or_else(|e| panic!("{target:?} {std}: {e}\n{src}"));
                assert!(
                    program.warnings.is_empty() && program.notes.is_empty(),
                    "{target:?} {std}: {:?} {:?}\n{src}",
                    program.warnings,
                    program.notes
                );
            }
        }
        assert_windows_unit_imports(
            target,
            &units[1],
            &[("GetSystemTimePreciseAsFileTime", "kernel32.dll")],
        );
    }
}

/// glibc's and the macOS SDK's `<time.h>` neither define `struct timeval`
/// nor declare gettimeofday, so a program may define the tag after it.
/// `<sys/time.h>`, `<sys/select.h>`, `<sys/resource.h>` and `<utmpx.h>` each
/// define the struct alone, under the C library's own guard, so a definition
/// under that guard before or after them stands.
#[test]
fn posix_time_h_leaves_struct_timeval_to_sys_time_h() {
    use crate::{CompileOptions, Compiler, Target};
    let compile = |src: &str, target: Target, opts: CompileOptions| {
        let opts = opts.with_no_entry_point(true);
        Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}\n{src}"))
    };
    const OWN: &str = "#include <time.h>\nstruct timeval { int x; };\n\
        int main(void) { struct timeval t = {1}; return t.x - 1; }\n";
    const GLIBC: (&str, &str) = (
        "__timeval_defined",
        "#define __timeval_defined 1\nstruct timeval { long tv_sec; long tv_usec; };",
    );
    const SDK: (&str, &str) = (
        "_STRUCT_TIMEVAL",
        "#define _STRUCT_TIMEVAL struct timeval\n_STRUCT_TIMEVAL { long tv_sec; int tv_usec; };",
    );
    const CALL: &str = "int f(struct timeval *tv) { return gettimeofday(tv, 0); }\n";
    let plain = CompileOptions::default;
    // Without the auto-include retry, a call needs the declaring header.
    let no_retry = || CompileOptions::default().with_no_builtin(true);
    for (target, (guard, guarded)) in [
        (Target::LinuxX64, GLIBC),
        (Target::LinuxAarch64, GLIBC),
        (Target::MacOSAarch64, SDK),
    ] {
        compile(OWN, target, plain());
        let opts = no_retry().with_no_entry_point(true);
        let time_h = alloc::format!("#include <time.h>\nstruct timeval;\n{CALL}");
        let refused = Compiler::with_options(time_h, target, opts).compile();
        assert!(refused.is_err(), "{target:?}: gettimeofday");
        let sys_time = alloc::format!("#include <sys/time.h>\n{CALL}");
        compile(&sys_time, target, no_retry());
        for header in ["sys/time.h", "sys/select.h", "sys/resource.h", "utmpx.h"] {
            let size = "_Static_assert(sizeof(struct timeval) == 16, \"timeval\");";
            let alone = alloc::format!("#include <{header}>\n{size}\n");
            compile(&alone, target, plain());
            let before = alloc::format!("{guarded}\n#include <{header}>\n");
            compile(&before, target, plain());
            let after = alloc::format!("#include <{header}>\n#ifndef {guard}\n{guarded}\n#endif\n");
            compile(&after, target, plain());
        }
    }
}

/// `<windows.h>` includes `<wingdi.h>`, mingw-w64's gdi32 surface: the
/// drawing, text, region and bitmap calls import gdi32.dll's entry points,
/// AlphaBlend / GradientFill / TransparentBlt msimg32.dll's, and the
/// structures and constants they take are declared with them; under
/// `NOGDI` none of it is.
#[cfg(feature = "assembler")]
#[test]
fn windows_h_includes_wingdi_h_with_its_dlls() {
    const G: &str = "gdi32.dll";
    const I: &str = "msimg32.dll";
    let headers = "#include <windows.h>\n#include <wingdi.h>\n\
        _Static_assert(sizeof(LOGPEN) == 16 && sizeof(LOGBRUSH) == 16 &&\n\
            sizeof(TEXTMETRICW) == 60 && sizeof(LOGFONTA) == 60 && sizeof(TRIVERTEX) == 16 &&\n\
            sizeof(GRADIENT_RECT) == 8 && sizeof(BLENDFUNCTION) == 4 &&\n\
            sizeof(BITMAPFILEHEADER) == 14 && sizeof(DEVMODEW) == 220, \"\");\n\
        _Static_assert(PS_SOLID == 0 && DC_PEN == 19 && DC_BRUSH == 18 && TRANSPARENT == 1 &&\n\
            ETO_CLIPPED == 4 && AD_COUNTERCLOCKWISE == 1 && GRADIENT_FILL_RECT_H == 0 &&\n\
            AC_SRC_OVER == 0 && AC_SRC_ALPHA == 1, \"\");\n";
    let imports = [
        ("CreatePen", G),
        ("ExtCreatePen", G),
        ("GetStockObject", G),
        ("SetDCPenColor", G),
        ("SetDCBrushColor", G),
        ("MoveToEx", G),
        ("LineTo", G),
        ("Rectangle", G),
        ("RoundRect", G),
        ("Ellipse", G),
        ("Pie", G),
        ("SetArcDirection", G),
        ("Polygon", G),
        ("Polyline", G),
        ("PolyBezier", G),
        ("IntersectClipRect", G),
        ("SelectClipRgn", G),
        ("SetBkMode", G),
        ("SetBkColor", G),
        ("SetTextColor", G),
        ("ExtTextOutW", G),
        ("GetTextMetricsW", G),
        ("CreateFontA", G),
        ("GetObjectA", G),
        ("CreateCompatibleBitmap", G),
        ("StretchBlt", G),
        ("SetDIBits", G),
        ("GdiGradientFill", G),
        ("BitBlt", G),
        ("CreateDIBSection", G),
        ("AlphaBlend", I),
        ("GradientFill", I),
        ("TransparentBlt", I),
    ];
    let imports: alloc::vec::Vec<_> = imports.iter().map(|&(n, d)| (n, n, d)).collect();
    for &target in super::PE_TARGETS {
        assert_windows_imports(target, headers, &imports);
        let nogdi = "#define NOGDI\n#include <windows.h>\n\
            #ifdef PS_SOLID\n#error wingdi.h under NOGDI\n#endif\n\
            int main(void) { return GetCurrentProcessId() == 0; }\n";
        assert_windows_unit_imports(target, nogdi, &[("GetCurrentProcessId", "kernel32.dll")]);
    }
}

/// `<stringapiset.h>` included alone declares the string comparison,
/// folding, classification and conversion calls mingw-w64's declares, and
/// the A forms its `<winnls.h>` adds, each imported from kernel32.dll; the
/// generic names follow `UNICODE`.
#[cfg(feature = "assembler")]
#[test]
fn windows_stringapiset_h_imports_its_functions_from_kernel32() {
    const K: &str = "kernel32.dll";
    let names = [
        "CompareStringA",
        "CompareStringW",
        "CompareStringEx",
        "CompareStringOrdinal",
        "FoldStringA",
        "FoldStringW",
        "GetStringTypeA",
        "GetStringTypeW",
        "GetStringTypeExA",
        "GetStringTypeExW",
        "MultiByteToWideChar",
        "WideCharToMultiByte",
    ];
    let imports: alloc::vec::Vec<_> = names.iter().map(|n| (*n, *n, K)).collect();
    let generic = [
        ("CompareString", "CompareString"),
        ("FoldString", "FoldString"),
        ("GetStringTypeEx", "GetStringTypeEx"),
    ];
    for &target in super::PE_TARGETS {
        assert_windows_imports(target, "#include <stringapiset.h>\n", &imports);
        for (unicode, suffix) in [("", "A"), ("#define UNICODE\n", "W")] {
            let headers = alloc::format!("{unicode}#include <stringapiset.h>\n");
            let symbols: alloc::vec::Vec<String> = generic
                .iter()
                .map(|(_, s)| alloc::format!("{s}{suffix}"))
                .collect();
            let imports: alloc::vec::Vec<_> = (generic.iter().zip(&symbols))
                .map(|((n, _), s)| (*n, s.as_str(), K))
                .collect();
            assert_windows_imports(target, &headers, &imports);
        }
    }
}

/// `<tchar.h>` maps the generic-text names to the wide C runtime functions
/// under `_UNICODE`, to the `<mbstring.h>` ones under `_MBCS` (through
/// definitions, or macros under `_MB_MAP_DIRECT`) and to the single-byte ones
/// otherwise, as mingw-w64's does, and `_T` / `_TEXT` build a literal of the
/// matching width. `TCHAR` follows `UNICODE`, which `<windows.h>` reads first.
#[cfg(feature = "assembler")]
#[test]
fn windows_tchar_maps_generic_text_names_by_unicode() {
    const M: &str = "msvcrt.dll";
    let narrow = "#include <windows.h>\n#include <tchar.h>\n\
        _Static_assert(sizeof(_TEXT(\"ab\")) == 3 && sizeof(_T('a')) == sizeof(int), \"\");\n\
        _Static_assert(sizeof(_TCHAR) == 1 && sizeof(TCHAR) == 1, \"\");\n";
    let wide = "#define _UNICODE\n#include <windows.h>\n#include <tchar.h>\n\
        _Static_assert(sizeof(_TEXT(\"ab\")) == 6 && sizeof(_T('a')) == sizeof(wchar_t), \"\");\n\
        _Static_assert(sizeof(_TCHAR) == 2 && sizeof(TCHAR) == 1, \"\");\n";
    for &target in super::PE_TARGETS {
        assert_windows_imports(
            target,
            narrow,
            &[
                ("_tcsncmp", "strncmp", M),
                ("_tcsnccmp", "strncmp", M),
                ("_tcsncpy", "strncpy", M),
                ("_tcslen", "strlen", M),
                ("__strncnt", "__strncnt", M),
            ],
        );
        assert_windows_imports(
            target,
            wide,
            &[
                ("_tcsncmp", "wcsncmp", M),
                ("_tcsnccmp", "wcsncmp", M),
                ("_tcsncpy", "wcsncpy", M),
                ("_tcslen", "wcslen", M),
                ("__wcsncnt", "__wcsncnt", M),
                ("_ftprintf", "__stdio_common_vswprintf", "ucrtbase.dll"),
                ("_fgettc", "fgetwc", M),
                ("_tcsspn", "wcsspn", M),
                ("_tcstoll", "_wcstoi64", M),
            ],
        );
        for map in ["", "#define _MB_MAP_DIRECT\n"] {
            let mbcs = alloc::format!(
                "#define _MBCS\n{map}#include <windows.h>\n#include <ctype.h>\n#include <tchar.h>\n\
                 _Static_assert(sizeof(_TXCHAR) == 1 && (_TINT)-1 > 0, \"\");\n"
            );
            assert_windows_imports(
                target,
                &mbcs,
                &[
                    ("_tcsncmp", "_mbsnbcmp", M),
                    ("_tcsnccmp", "_mbsncmp", M),
                    ("_tcsncpy", "_mbsnbcpy", M),
                    ("_tcsinc", "_mbsinc", M),
                    ("_tcsclen", "_mbslen", M),
                    ("_tcscnlen", "_mbsnlen", M),
                    ("_tcslen", "strlen", M),
                    ("_istalpha", "_ismbcalpha", M),
                    ("_istleadbyte", "isleadbyte", M),
                ],
            );
        }
    }
}

/// On the PE targets `<wchar.h>` alone declares every wide-string function
/// the UCRT's corecrt_wstring.h does, as `<string.h>` does; `<locale.h>` and
/// `<wchar.h>` declare `_wsetlocale`; `<stdlib.h>` declares the number
/// conversions under a locale object. Each imports msvcrt.dll's entry, the
/// long long and long double forms its 64-bit and double ones, and
/// `_strtof_l` is the runtime's over `_strtod_l`, which links beside strtod.
#[cfg(feature = "assembler")]
#[test]
fn windows_wide_strings_wsetlocale_and_l_conversions_bind_msvcrt() {
    const M: &str = "msvcrt.dll";
    const BLOCK: &str = include_str!("../../../libc/include/__badc_wstring.h");
    let wide: alloc::vec::Vec<(&str, &str, &str)> = BLOCK
        .lines()
        .filter_map(|l| l.strip_prefix("#pragma binding(msvcrt::"))
        .filter_map(|l| {
            let (name, rest) = l.split_once(", \"")?;
            Some((name, rest.split_once('"')?.0, M))
        })
        .collect();
    assert!(wide.len() > 50, "{wide:?}");
    let locale = [("_wsetlocale", "_wsetlocale", M)];
    let conversions = [
        ("_strtod_l", "_strtod_l", M),
        ("_strtold_l", "_strtod_l", M),
        ("_strtol_l", "_strtol_l", M),
        ("_strtoul_l", "_strtoul_l", M),
        ("_strtoi64_l", "_strtoi64_l", M),
        ("_strtoll_l", "_strtoi64_l", M),
        ("_strtoui64_l", "_strtoui64_l", M),
        ("_strtoull_l", "_strtoui64_l", M),
        ("_atof_l", "_atof_l", M),
        ("_atoi_l", "_atoi_l", M),
        ("_atol_l", "_atol_l", M),
        ("_atoi64_l", "_atoi64_l", M),
        ("_atoll_l", "_atoi64_l", M),
    ];
    for &target in super::PE_TARGETS {
        for headers in [
            "#include <wchar.h>\n",
            "#include <string.h>\n#include <wchar.h>\n",
        ] {
            assert_windows_imports(target, headers, &wide);
        }
        assert_windows_imports(target, "#include <locale.h>\n", &locale);
        assert_windows_imports(target, "#include <wchar.h>\n", &locale);
        assert_windows_imports(target, "#include <stdlib.h>\n", &conversions);
        let src = "#include <stdlib.h>\n\
                   int main(void) { char *e; return (int)(_strtof_l(\"1\", &e, 0) + strtod(\"2\", &e)); }\n";
        let image = assert_windows_unit_imports(target, src, &[("_strtod_l", M)]);
        assert_eq!(pe_import_dll_of(&image, "_strtof_l"), None, "{target:?}");
    }
}

/// On the PE targets `<wchar.h>` and each set's own header declare the
/// functions of the UCRT's corecrt_w*.h sets that msvcrt.dll exports, as the
/// UCRT's and mingw-w64's headers do, and each imports the entry its binding
/// names; `<stdlib.h>` declares the `_atodbl` family with the UCRT's result
/// types, and `_wcstof_l` is the runtime's over `_wcstod_l`.
#[cfg(feature = "assembler")]
#[test]
fn windows_ucrt_wide_sets_import_their_entry_points() {
    const BLOCKS: &[(&str, &[&str])] = &[
        (
            include_str!("../../../libc/include/__badc_wstdlib.h"),
            &["stdlib.h"],
        ),
        (
            include_str!("../../../libc/include/__badc_wstdio.h"),
            &["stdio.h"],
        ),
        (
            include_str!("../../../libc/include/__badc_wio.h"),
            &["io.h"],
        ),
        (
            include_str!("../../../libc/include/__badc_wdirect.h"),
            &["direct.h"],
        ),
        (
            include_str!("../../../libc/include/__badc_wprocess.h"),
            &["process.h"],
        ),
        (
            include_str!("../../../libc/include/__badc_wtime.h"),
            &["time.h"],
        ),
        (
            include_str!("../../../libc/include/__badc_wconio.h"),
            &["conio.h"],
        ),
        (
            include_str!("../../../libc/include/__badc_wctype.h"),
            &["ctype.h", "wctype.h"],
        ),
    ];
    // The bindings outside a nested conditional, with their DLLs.
    let bindings = |block: &'static str| {
        let mut depth = 0usize;
        let mut out: alloc::vec::Vec<(&str, &str, &str)> = alloc::vec::Vec::new();
        for line in block.lines() {
            if line.starts_with("#if") {
                depth += 1;
            } else if line.starts_with("#endif") {
                depth -= 1;
            } else if depth == 1
                && let Some(rest) = line.strip_prefix("#pragma binding(")
                && let Some((lib, rest)) = rest.split_once("::")
                && let Some((name, rest)) = rest.split_once(", \"")
                && let Some((symbol, _)) = rest.split_once('"')
            {
                let dll = if lib == "ucrtbase" {
                    "ucrtbase.dll"
                } else {
                    "msvcrt.dll"
                };
                out.push((name, symbol, dll));
            }
        }
        out
    };
    const M: &str = "msvcrt.dll";
    for &target in super::PE_TARGETS {
        for &(block, homes) in BLOCKS {
            let imports = bindings(block);
            assert!(imports.len() >= 5, "{imports:?}");
            assert_windows_imports(target, "#include <wchar.h>\n", &imports);
            for home in homes {
                assert_windows_imports(target, &alloc::format!("#include <{home}>\n"), &imports);
            }
        }
        assert_windows_imports(
            target,
            "#include <stdlib.h>\n\
             _Static_assert(sizeof(_LDOUBLE) == 10 && sizeof(_CRT_DOUBLE) == 8 && \
             sizeof(_CRT_FLOAT) == 4, \"\");\n",
            &[
                ("_atodbl", "_atodbl", M),
                ("_atoldbl", "_atoldbl", M),
                ("_atodbl_l", "_atodbl_l", M),
                ("_atoflt_l", "_atoflt_l", M),
                ("_atoldbl_l", "_atoldbl_l", M),
                ("_atoflt", "_atoflt_l", M),
            ],
        );
        let src = "#include <wchar.h>\n\
                   int main(void) { wchar_t *e; return (int)(_wcstof_l(L\"1\", &e, 0) + wcstod(L\"2\", &e)); }\n";
        let image = assert_windows_unit_imports(target, src, &[("_wcstod_l", M)]);
        assert_eq!(pe_import_dll_of(&image, "_wcstof_l"), None, "{target:?}");
    }
}

/// `<tchar.h>`'s bounds-checked generic-text names, as mingw-w64's
/// `sec_api/tchar_s.h` maps them, each resolve for both Windows targets under
/// `_UNICODE`, `_MBCS` (with and without `_MB_MAP_DIRECT`) and neither, and
/// import msvcrt.dll's entry point; the names over function-like macros are
/// called.
#[cfg(feature = "assembler")]
#[test]
fn windows_tchar_bounds_checked_names_reach_msvcrt() {
    const M: &str = "msvcrt.dll";
    const NARROW: &[&str] = &[
        "_tprintf_s",
        "_tprintf_s_l",
        "_tcprintf_s",
        "_tcprintf_s_l",
        "_vtcprintf_s",
        "_vtcprintf_s_l",
        "_ftprintf_s",
        "_ftprintf_s_l",
        "_stprintf_s",
        "_stprintf_s_l",
        "_sntprintf_s",
        "_sntprintf_s_l",
        "_vtprintf_s",
        "_vtprintf_s_l",
        "_vftprintf_s",
        "_vftprintf_s_l",
        "_vstprintf_s",
        "_vstprintf_s_l",
        "_vsntprintf_s",
        "_vsntprintf_s_l",
        "_tscanf_s",
        "_tscanf_s_l",
        "_tcscanf_s",
        "_tcscanf_s_l",
        "_ftscanf_s",
        "_ftscanf_s_l",
        "_stscanf_s",
        "_stscanf_s_l",
        "_sntscanf_s",
        "_sntscanf_s_l",
        "_cgetts_s",
        "_itot_s",
        "_ltot_s",
        "_ultot_s",
        "_i64tot_s",
        "_ui64tot_s",
        "_tcscat_s",
        "_tcscpy_s",
        "_tcserror_s",
        "__tcserror_s",
        "_tasctime_s",
        "_tctime_s",
        "_tctime32_s",
        "_tctime64_s",
        "_tstrdate_s",
        "_tstrtime_s",
        "_tgetenv_s",
        "_tmakepath_s",
        "_tputenv_s",
        "_tsearchenv_s",
        "_tsplitpath_s",
        "_tfopen_s",
        "_tfreopen_s",
        "_ttmpnam_s",
        "_tmktemp_s",
        "_taccess_s",
        "_tsopen_s",
    ];
    const STRINGS: &[&str] = &[
        "_tcsncat_s",
        "_tcsncpy_s",
        "_tcstok_s",
        "_tcsset_s",
        "_tcsnccat_s",
        "_tcsnccpy_s",
        "_tcsncset_s",
        "_tcslwr_s",
        "_tcslwr_s_l",
        "_tcsupr_s",
        "_tcsupr_s_l",
    ];
    const MBCS_LOCALE: &[&str] = &[
        "_tcsncat_s_l",
        "_tcsncpy_s_l",
        "_tcstok_s_l",
        "_tcsset_s_l",
        "_tcsnccat_s_l",
        "_tcsnccpy_s_l",
        "_tcsncset_s_l",
    ];
    const MBCS_DIRECT: &[&str] = &["_tcsnset_s", "_tcsnset_s_l", "_tccpy_s", "_tccpy_s_l"];
    const NSET: &[&str] = &["_tcsnset_s"];
    // Over the function-like _str*_s_l / _wcs*_s_l macros of tchar_s.h; the
    // wide set has the _wcstok_s_l one besides.
    const CALLS: &str = "static void calls(_TCHAR *b, _TCHAR **c)\n{\n\
        (void)c;\n(void)_tcsnset_s_l(b, 4, 'x', 1, 0);\n(void)_tcsset_s_l(b, 4, 'x', 0);\n\
        (void)_tcsncset_s_l(b, 4, 'x', 1, 0);\n";
    const WIDE_CALLS: &str = "(void)_tcstok_s_l(b, b, c, 0);\n";
    let headers = "#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n\
        #include <wchar.h>\n#include <time.h>\n#include <io.h>\n#include <conio.h>\n\
        #include <tchar.h>\n";
    // The defines, the name lists, whether the calls apply, the imports.
    type Config<'a> = (&'a str, &'a [&'a [&'a str]], bool, &'a [(&'a str, &'a str)]);
    let configs: [Config; 4] = [
        (
            "",
            &[NARROW, STRINGS, NSET],
            true,
            &[
                ("strcpy_s", M),
                ("strncpy_s", M),
                ("sprintf_s", M),
                ("_splitpath_s", M),
                ("_ctime64_s", M),
                ("_strnset_s", M),
            ],
        ),
        (
            "#define _MBCS\n",
            &[NARROW, STRINGS, MBCS_LOCALE],
            false,
            &[("_mbsnbcpy_s", M), ("_mbstok_s_l", M), ("_mbslwr_s", M)],
        ),
        (
            "#define _MBCS\n#define _MB_MAP_DIRECT\n",
            &[NARROW, STRINGS, MBCS_LOCALE, MBCS_DIRECT],
            false,
            &[("_mbsnbcpy_s", M), ("_mbsnbset_s", M), ("_mbccpy_s", M)],
        ),
        (
            "#define _UNICODE\n",
            &[NARROW, STRINGS, NSET],
            true,
            &[
                ("wcscpy_s", M),
                ("swprintf_s", M),
                ("_wsplitpath_s", M),
                ("_wctime64_s", M),
                ("_wcsnset_s", M),
                ("_itow_s", M),
            ],
        ),
    ];
    for &target in super::PE_TARGETS {
        for (config, lists, calls, imports) in &configs {
            let mut src = alloc::format!("{config}{headers}typedef void (*fn)(void);\n");
            if *calls {
                src += CALLS;
                if config.contains("_UNICODE") {
                    src += WIDE_CALLS;
                }
                src += "}\n";
            }
            src += "static const fn used[] = {\n";
            for name in lists.iter().flat_map(|l| l.iter()) {
                src += &alloc::format!("    (fn){name},\n");
            }
            if *calls {
                src += "    (fn)calls,\n";
            }
            src += "};\nint main(void) { return used[0] == 0; }\n";
            assert_windows_unit_imports(target, &src, imports);
        }
    }
}

/// msvcrt.dll's bounds-checked `localtime` and `gmtime` forms, which
/// mingw-w64's `sec_api/time_s.h` declares, resolve for both Windows targets
/// and import msvcrt.dll's entry points under their own names.
#[cfg(feature = "assembler")]
#[test]
fn windows_bounds_checked_time_conversions_reach_msvcrt() {
    const M: &str = "msvcrt.dll";
    let src = "#include <time.h>\n\
               int main(void) { __time32_t t32 = 0; __time64_t t64 = 0; struct tm tm;\n\
               return _localtime32_s(&tm, &t32) + _localtime64_s(&tm, &t64)\n\
               + _gmtime32_s(&tm, &t32) + _gmtime64_s(&tm, &t64); }\n";
    let names = [
        "_localtime32_s",
        "_localtime64_s",
        "_gmtime32_s",
        "_gmtime64_s",
    ];
    for &target in super::PE_TARGETS {
        assert_windows_unit_imports(target, src, &names.map(|n| (n, M)));
    }
}

/// The UCRT's `<string.h>`, `<memory.h>` and `<wchar.h>` include `<errno.h>`
/// through corecrt_memcpy_s.h, so `errno` and its macros follow them on the
/// Windows targets; glibc's `<string.h>` does not.
#[test]
fn windows_string_headers_reach_errno_as_the_ucrts_do() {
    use crate::Target;
    for header in ["string.h", "memory.h", "wchar.h"] {
        let src = alloc::format!(
            "#include <{header}>\nint f(void) {{ errno = EOVERFLOW; return errno; }}\n"
        );
        for t in [Target::WindowsX64, Target::WindowsAarch64] {
            let opts = crate::CompileOptions::default().with_no_entry_point(true);
            let compiled = crate::Compiler::with_options(src.clone(), t, opts).compile();
            assert!(compiled.is_ok(), "{t:?} <{header}>: {:?}", compiled.err());
        }
    }
    let src = "#include <string.h>\nint f(void) { return errno; }\n".to_string();
    let opts = crate::CompileOptions::default().with_no_entry_point(true);
    let err = (crate::Compiler::with_options(src, Target::LinuxX64, opts).compile()).unwrap_err();
    assert!(err.to_string().contains("errno"), "{err}");
}

/// On the Windows targets `<string.h>` declares the wide-string functions the
/// UCRT's declares through corecrt_wstring.h and vcruntime_string.h, with its
/// prototypes, alone and beside `<wchar.h>`; each imports msvcrt.dll's entry
/// point, the POSIX-style names the underscored one, but for C99's `wcstok`
/// and the two-argument `_wcstok`, which the runtime defines: msvcrt.dll's
/// `wcstok` is the two-argument form, which the image does not import. The
/// undeclared names take the hint of a header declaring them there.
#[cfg(feature = "assembler")]
#[test]
fn windows_string_h_declares_the_ucrt_wide_string_functions() {
    const M: &str = "msvcrt.dll";
    const S: &str = "size_t (*)(const wchar_t *, const wchar_t *)";
    const CMP: &str = "int (*)(const wchar_t *, const wchar_t *)";
    const NCMP: &str = "int (*)(const wchar_t *, const wchar_t *, size_t)";
    const CMP_L: &str = "int (*)(const wchar_t *, const wchar_t *, _locale_t)";
    const NCMP_L: &str = "int (*)(const wchar_t *, const wchar_t *, size_t, _locale_t)";
    const CAT: &str = "wchar_t *(*)(wchar_t *, const wchar_t *)";
    const NCAT: &str = "wchar_t *(*)(wchar_t *, const wchar_t *, size_t)";
    const CAT_S: &str = "int (*)(wchar_t *, size_t, const wchar_t *)";
    const NCAT_S: &str = "int (*)(wchar_t *, size_t, const wchar_t *, size_t)";
    const FIND: &str = "wchar_t *(*)(const wchar_t *, const wchar_t *)";
    const CHR: &str = "wchar_t *(*)(const wchar_t *, wchar_t)";
    const TOK: &str = "wchar_t *(*)(wchar_t *, const wchar_t *, wchar_t **)";
    const DUP: &str = "wchar_t *(*)(const wchar_t *)";
    const MAP: &str = "wchar_t *(*)(wchar_t *)";
    const MAP_L: &str = "wchar_t *(*)(wchar_t *, _locale_t)";
    const MAP_S: &str = "int (*)(wchar_t *, size_t)";
    const MAP_S_L: &str = "int (*)(wchar_t *, size_t, _locale_t)";
    const XFRM: &str = "size_t (*)(wchar_t *, const wchar_t *, size_t)";
    // (name, type, imported symbol)
    const DECLS: &[(&str, &str, &str)] = &[
        ("wcscat_s", CAT_S, "wcscat_s"),
        ("wcscpy_s", CAT_S, "wcscpy_s"),
        ("wcsncat_s", NCAT_S, "wcsncat_s"),
        ("wcsncpy_s", NCAT_S, "wcsncpy_s"),
        ("wcstok_s", TOK, "wcstok_s"),
        ("_wcsdup", DUP, "_wcsdup"),
        ("wcscat", CAT, "wcscat"),
        ("wcscmp", CMP, "wcscmp"),
        ("wcscpy", CAT, "wcscpy"),
        ("wcscspn", S, "wcscspn"),
        ("wcslen", "size_t (*)(const wchar_t *)", "wcslen"),
        ("wcsnlen", "size_t (*)(const wchar_t *, size_t)", "wcsnlen"),
        ("wcsncat", NCAT, "wcsncat"),
        ("wcsncmp", NCMP, "wcsncmp"),
        ("wcsncpy", NCAT, "wcsncpy"),
        ("wcspbrk", FIND, "wcspbrk"),
        ("wcsspn", S, "wcsspn"),
        ("_wcserror", "wchar_t *(*)(int)", "_wcserror"),
        (
            "_wcserror_s",
            "int (*)(wchar_t *, size_t, int)",
            "_wcserror_s",
        ),
        ("__wcserror", DUP, "__wcserror"),
        ("__wcserror_s", CAT_S, "__wcserror_s"),
        ("_wcsicmp", CMP, "_wcsicmp"),
        ("_wcsicmp_l", CMP_L, "_wcsicmp_l"),
        ("_wcsnicmp", NCMP, "_wcsnicmp"),
        ("_wcsnicmp_l", NCMP_L, "_wcsnicmp_l"),
        (
            "_wcsnset_s",
            "int (*)(wchar_t *, size_t, wchar_t, size_t)",
            "_wcsnset_s",
        ),
        (
            "_wcsnset",
            "wchar_t *(*)(wchar_t *, wchar_t, size_t)",
            "_wcsnset",
        ),
        ("_wcsrev", MAP, "_wcsrev"),
        (
            "_wcsset_s",
            "int (*)(wchar_t *, size_t, wchar_t)",
            "_wcsset_s",
        ),
        ("_wcsset", "wchar_t *(*)(wchar_t *, wchar_t)", "_wcsset"),
        ("_wcslwr_s", MAP_S, "_wcslwr_s"),
        ("_wcslwr", MAP, "_wcslwr"),
        ("_wcslwr_s_l", MAP_S_L, "_wcslwr_s_l"),
        ("_wcslwr_l", MAP_L, "_wcslwr_l"),
        ("_wcsupr_s", MAP_S, "_wcsupr_s"),
        ("_wcsupr", MAP, "_wcsupr"),
        ("_wcsupr_s_l", MAP_S_L, "_wcsupr_s_l"),
        ("_wcsupr_l", MAP_L, "_wcsupr_l"),
        ("wcsxfrm", XFRM, "wcsxfrm"),
        (
            "_wcsxfrm_l",
            "size_t (*)(wchar_t *, const wchar_t *, size_t, _locale_t)",
            "_wcsxfrm_l",
        ),
        ("wcscoll", CMP, "wcscoll"),
        ("_wcscoll_l", CMP_L, "_wcscoll_l"),
        ("_wcsicoll", CMP, "_wcsicoll"),
        ("_wcsicoll_l", CMP_L, "_wcsicoll_l"),
        ("_wcsncoll", NCMP, "_wcsncoll"),
        ("_wcsncoll_l", NCMP_L, "_wcsncoll_l"),
        ("_wcsnicoll", NCMP, "_wcsnicoll"),
        ("_wcsnicoll_l", NCMP_L, "_wcsnicoll_l"),
        ("wcschr", CHR, "wcschr"),
        ("wcsrchr", CHR, "wcsrchr"),
        ("wcsstr", FIND, "wcsstr"),
        ("wcsdup", DUP, "_wcsdup"),
        ("wcswcs", FIND, "wcsstr"),
        ("wcsicmp", CMP, "_wcsicmp"),
        ("wcsnicmp", NCMP, "_wcsnicmp"),
        (
            "wcsnset",
            "wchar_t *(*)(wchar_t *, wchar_t, size_t)",
            "_wcsnset",
        ),
        ("wcsrev", MAP, "_wcsrev"),
        ("wcsset", "wchar_t *(*)(wchar_t *, wchar_t)", "_wcsset"),
        ("wcslwr", MAP, "_wcslwr"),
        ("wcsupr", MAP, "_wcsupr"),
        ("wcsicoll", CMP, "_wcsicoll"),
    ];
    let mut types = alloc::string::String::from(
        "_Static_assert(_Generic(&wcsnlen_s, size_t (*)(const wchar_t *, size_t): 1, \
         default: 0), \"wcsnlen_s\");\n",
    );
    let runtime = [("wcstok", TOK, ""), ("_wcstok", CAT, "")];
    for (name, ty, _) in DECLS.iter().chain(&runtime) {
        types += &alloc::format!(
            "_Static_assert(_Generic(&{name}, {ty}: 1, default: 0), \"{name}\");\n"
        );
    }
    let imports: alloc::vec::Vec<_> = DECLS.iter().map(|&(n, _, s)| (n, s, M)).collect();
    for &target in super::PE_TARGETS {
        for headers in [
            "#include <string.h>\n",
            "#include <string.h>\n#include <wchar.h>\n",
            "#include <wchar.h>\n#include <string.h>\n",
        ] {
            assert_windows_imports(target, &alloc::format!("{headers}{types}"), &imports);
            let src = alloc::format!(
                "{headers}typedef void (*fn)(void);\n\
                 static const fn used[] = {{ (fn)wcstok, (fn)_wcstok }};\n\
                 int main(void) {{ return used[0] == 0; }}\n"
            );
            let image = assert_windows_unit_imports(target, &src, &[]);
            assert_eq!(pe_import_dll_of(&image, "wcstok"), None, "{target:?}");
        }
        for name in ["wcslen", "wcschr", "_wcsdup", "_wcsrev", "wcsicmp"] {
            assert!(
                matches!(
                    crate::c5::headers::header_declaring(name, target),
                    Some("string.h" | "wchar.h")
                ),
                "{target:?}: {name}"
            );
        }
    }
}

/// On the Windows targets `<stdlib.h>` defines the UCRT's C `max` and `min`,
/// which `NOMINMAX` leaves in place, alone and beside `<windows.h>`'s, and
/// `<locale.h>` declares `_wcreate_locale` with the UCRT's type. msvcrt.dll
/// exports no `_wcreate_locale`: the image imports its `_create_locale`, and
/// links beside the formatting and conversion that run in a ucrtbase.dll
/// locale.
#[cfg(feature = "assembler")]
#[test]
fn windows_stdlib_minmax_and_wcreate_locale_follow_the_ucrt() {
    const CHECKS: &str = "#include <stdio.h>\n\
        _Static_assert(max(3, 8) == 8 && min(3, 8) == 3, \"minmax\");\n\
        _Static_assert(_Generic(&_wcreate_locale, _locale_t (*)(int, const wchar_t *): 1, \
        default: 0), \"_wcreate_locale\");\n\
        int main(void) {\n\
        char b[8];\n\
        return _wcreate_locale(LC_ALL, L\"C\") == 0 || _create_locale(LC_ALL, \"C\") == 0 ||\n\
        snprintf(b, 8, \"%.1f\", strtod(\"1.5\", 0)) != 3;\n\
        }\n";
    const IMPORTS: &[(&str, &str)] = &[
        ("_create_locale", "msvcrt.dll"),
        ("__stdio_common_vsprintf", "ucrtbase.dll"),
        ("GetProcAddress", "kernel32.dll"),
    ];
    for &target in super::PE_TARGETS {
        for headers in [
            "#include <stdlib.h>\n#include <locale.h>\n",
            "#define NOMINMAX\n#include <windows.h>\n#include <stdlib.h>\n#include <locale.h>\n",
            "#include <windows.h>\n#include <stdlib.h>\n#include <locale.h>\n",
            "#include <stdlib.h>\n#include <windows.h>\n#include <locale.h>\n",
        ] {
            let src = alloc::format!("{headers}{CHECKS}");
            let image = assert_windows_unit_imports(target, &src, IMPORTS);
            assert_eq!(
                pe_import_dll_of(&image, "_wcreate_locale"),
                None,
                "{target:?}"
            );
        }
    }
}

/// The CRT's names without the leading underscore are declared by default,
/// as MSVC declares them, and `_CRT_DECLARE_NONSTDC_NAMES` defined to 0 (the
/// UCRT's opt-out) or mingw-w64's `NO_OLDNAMES` frees each for the program;
/// the underscored names stay. A program's own `strdup` imports nothing.
#[cfg(feature = "assembler")]
#[test]
fn windows_nonstdc_names_follow_the_crt_switch() {
    const HEADERS: &str = "#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n\
        #include <wchar.h>\n#include <ctype.h>\n#include <io.h>\n#include <direct.h>\n\
        #include <process.h>\n#include <search.h>\n#include <share.h>\n#include <fcntl.h>\n\
        #include <sys/stat.h>\n#include <time.h>\n";
    const DECLARED: &str = "_Static_assert(max(3, 8) == 8 && min(3, 8) == 3, \"minmax\");\n\
        _Static_assert(P_NOWAIT == _P_NOWAIT && WAIT_CHILD == _WAIT_CHILD && \
        SH_DENYNO == _SH_DENYNO && O_BINARY == _O_BINARY && O_RDONLY == _O_RDONLY && \
        S_IFMT == _S_IFMT && S_IREAD == _S_IREAD, \"constants\");\n\
        _Static_assert(_Generic(&strdup, char *(*)(const char *): 1, default: 0) && \
        _Generic(&fileno, int (*)(FILE *): 1, default: 0) && \
        _Generic(&stricmp, int (*)(const char *, const char *): 1, default: 0), \"functions\");\n\
        int main(void) { return isascii('a') + (environ == 0) + (lfind == 0) + (tzset == 0); }\n";
    const FREED: &str = "static int min(int a, int b) { return a < b ? a : b; }\n\
        static int max(int a, int b) { return a > b ? a : b; }\n\
        static char *strdup(const char *s) { return (char *)s; }\n\
        static int fileno, itoa, environ, sys_nerr, putenv, stricmp, wcsdup, isascii, mkdir;\n\
        static int getcwd, open, lseek, lfind, stat, fstat, tzset, creat, execl, fdopen;\n\
        enum { P_WAIT, P_NOWAIT, WAIT_CHILD, SH_DENYNO, O_RDONLY, O_BINARY, O_TEXT, S_IFMT, S_IREAD };\n\
        int main(void) {\n\
        return min(1, 2) + max(1, 2) + strdup(\"x\")[0] + fileno + itoa + environ + sys_nerr +\n\
        putenv + stricmp + wcsdup + isascii + mkdir + getcwd + open + lseek + lfind + stat +\n\
        fstat + tzset + creat + execl + fdopen + P_NOWAIT + O_BINARY + S_IFMT +\n\
        _P_NOWAIT + _O_BINARY + _SH_DENYNO + S_ISDIR(_S_IFDIR) + (int)_strdup(\"\")[0];\n\
        }\n";
    for &target in super::PE_TARGETS {
        assert_windows_unit_imports(target, &alloc::format!("{HEADERS}{DECLARED}"), &[]);
        for opt_out in [
            "#define _CRT_DECLARE_NONSTDC_NAMES 0\n",
            "#define NO_OLDNAMES\n",
        ] {
            let src = alloc::format!("{opt_out}{HEADERS}{FREED}");
            let image = assert_windows_unit_imports(target, &src, &[("_strdup", "msvcrt.dll")]);
            assert_eq!(
                pe_import_dll_of(&image, "strdup"),
                None,
                "{target:?} {opt_out}"
            );
        }
    }
}

/// C99 logb, lgamma, remquo and nexttoward in their three precisions import
/// ucrtbase.dll's entry points (`long double` is `double` on Windows).
/// asctime, ctime and their reentrant forms link from the C-library sources,
/// which write C17's format over msvcrt.dll's localtime and import neither
/// of msvcrt.dll's, whose day of the month is zero-padded.
#[cfg(feature = "assembler")]
#[test]
fn windows_math_and_asctime_import_the_entry_points_their_dlls_export() {
    const M: &str = "msvcrt.dll";
    const U: &str = "ucrtbase.dll";
    let imports = [
        ("logb", "logb", U),
        ("logbf", "logbf", U),
        ("logbl", "logb", U),
        ("lgamma", "lgamma", U),
        ("lgammaf", "lgammaf", U),
        ("lgammal", "lgamma", U),
        ("remquo", "remquo", U),
        ("remquof", "remquof", U),
        ("remquol", "remquo", U),
        ("nexttoward", "nexttoward", U),
        ("nexttowardf", "nexttowardf", U),
        ("nexttowardl", "nexttoward", U),
        ("asctime", "_errno", M),
        ("asctime_r", "_errno", M),
        ("ctime", "localtime", M),
        ("ctime_r", "localtime", M),
    ];
    for &target in super::PE_TARGETS {
        let headers = "#define _POSIX_C_SOURCE 200809L\n#include <math.h>\n#include <time.h>\n";
        let image = assert_windows_imports(target, headers, &imports);
        for name in ["asctime", "ctime"] {
            assert_eq!(pe_import_dll_of(&image, name), None, "{target:?}: {name}");
        }
    }
}

/// The C runtime functions mingw-w64's `<io.h>`, `<process.h>`, `<wchar.h>`
/// and `<wctype.h>` declare under their POSIX and C99 names import an entry
/// point the DLL exports: msvcrt.dll's, or ucrtbase.dll's for what the
/// target's msvcrt.dll lacks. The wide-character functions msvcrt.dll does
/// not export, and arm64's `_getws`, reach the ones it does through the
/// header's and the C-library sources' definitions: ucrtbase.dll's follow
/// the UCRT's locale and stdin, not msvcrt.dll's. The floating conversions
/// find ucrtbase.dll's `_strtod_l` family by name, importing none of it.
/// `<unistd.h>` binds the exec family as `<process.h>` does.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "assembler"))]
#[test]
fn windows_crt_names_import_the_entry_points_their_dlls_export() {
    use crate::Target;
    const M: &str = "msvcrt.dll";
    const U: &str = "ucrtbase.dll";
    const K: &str = "kernel32.dll";
    const HEADERS: &str = "#include <io.h>\n#include <process.h>\n#include <wchar.h>\n\
        #include <wctype.h>\n#include <stdio.h>\n#include <setjmp.h>\n#include <stdlib.h>\n";
    let common = [
        ("chmod", "_chmod", M),
        ("mktemp", "_mktemp", M),
        ("execl", "_execl", M),
        ("execle", "_execle", M),
        ("execlp", "_execlp", M),
        ("execv", "_execv", M),
        ("execve", "_execve", M),
        ("execvp", "_execvp", M),
        ("btowc", "btowc", M),
        ("wctob", "wctob", M),
        ("mbrtowc", "mbrtowc", M),
        ("wcrtomb", "wcrtomb", M),
        ("iswctype", "iswctype", M),
        ("iswblank", "iswctype", M),
        ("wctype", "iswctype", M),
        ("wctrans", "towupper", M),
        ("towctrans", "towlower", M),
        ("fwprintf", "__stdio_common_vswprintf", U),
        ("vfwprintf", "__stdio_common_vswprintf", U),
        ("vwprintf", "__stdio_common_vswprintf", U),
        ("fgetws", "fgetws", M),
        ("fputws", "fputws", M),
        ("wcsncat", "wcsncat", M),
        ("wcscspn", "wcscspn", M),
        ("wcspbrk", "wcspbrk", M),
        ("wcsspn", "wcsspn", M),
        ("wcsstr", "wcsstr", M),
        ("mbrlen", "mbrlen", M),
        ("wcstoll", "_wcstoi64", M),
        ("wcstoull", "_wcstoui64", M),
        ("swprintf", "__stdio_common_vswprintf", U),
        ("vswprintf", "__stdio_common_vswprintf", U),
        ("wcstod", "GetProcAddress", K),
        ("wcstof", "GetProcAddress", K),
        ("wcstold", "GetProcAddress", K),
        ("strtod", "GetProcAddress", K),
        ("strtof", "GetProcAddress", K),
        ("strtold", "GetProcAddress", K),
        ("atof", "GetProcAddress", K),
    ];
    for (target, own) in [
        (
            Target::WindowsX64,
            [("_getws", "_getws", M), ("setjmp", "_setjmp", M)],
        ),
        (
            Target::WindowsAarch64,
            [("_getws", "fgetwc", M), ("setjmp", "_setjmpex", M)],
        ),
    ] {
        let imports: alloc::vec::Vec<_> = common.iter().chain(own.iter()).copied().collect();
        let image = assert_windows_imports(target, HEADERS, &imports);
        for name in ["iswblank", "wctype", "wctrans", "towctrans"] {
            assert_eq!(pe_import_dll_of(&image, name), None, "{target:?}: {name}");
        }
        if target == Target::WindowsAarch64 {
            assert_eq!(pe_import_dll_of(&image, "_getws"), None, "{target:?}");
        }
        assert_windows_imports(
            target,
            "#include <unistd.h>\n",
            &[("execv", "_execv", M), ("execvp", "_execvp", M)],
        );
    }
}

/// A stream scanner on Windows holds the stream's lock across its call
/// through msvcrt.dll's `_lock` / `_unlock` for its static streams and
/// kernel32's critical-section calls for the rest, msvcrt exporting no
/// `_lock_file`.
#[cfg(feature = "assembler")]
#[test]
fn windows_stream_scanners_take_the_stream_lock() {
    for &target in super::PE_TARGETS {
        assert_windows_unit_imports(
            target,
            "#include <stdio.h>\n\
             int main(void) { int x; return fscanf(stdin, \"%d\", &x); }\n",
            &[
                ("_lock", "msvcrt.dll"),
                ("_unlock", "msvcrt.dll"),
                ("EnterCriticalSection", "kernel32.dll"),
                ("LeaveCriticalSection", "kernel32.dll"),
            ],
        );
    }
}

/// The twelve C99 scanners are libc/lib/scanf_ext.c's on Windows: an image
/// taking each one's address imports no C-library scanner, and converts
/// floating input through ucrtbase.dll's `_strtod_l` and `_strtof_l`, found
/// by name, so it imports neither.
#[cfg(feature = "assembler")]
#[test]
fn windows_scanners_import_no_crt_scanner() {
    use crate::{Compiler, NativeOptions};
    const SRC: &str = "#include <stdio.h>\n#include <wchar.h>\n\
        typedef void (*fn)(void);\n\
        static const fn used[] = {(fn)scanf, (fn)fscanf, (fn)sscanf, (fn)vscanf, (fn)vfscanf,\n\
          (fn)vsscanf, (fn)wscanf, (fn)fwscanf, (fn)swscanf, (fn)vwscanf, (fn)vfwscanf,\n\
          (fn)vswscanf};\n\
        int main(void) { return used[0] == 0; }\n";
    const CRT_SCANNERS: [&str; 9] = [
        "scanf",
        "fscanf",
        "sscanf",
        "wscanf",
        "fwscanf",
        "swscanf",
        "__stdio_common_vsscanf",
        "__stdio_common_vfscanf",
        "__stdio_common_vswscanf",
    ];
    for &target in super::PE_TARGETS {
        let program = Compiler::with_target(SRC.to_string(), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let image = super::link_executable_with_runtime(&program, target, NativeOptions::default())
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        for symbol in CRT_SCANNERS {
            assert_eq!(
                pe_import_dll_of(&image, symbol),
                None,
                "{target:?}: {symbol}"
            );
        }
        for symbol in ["_strtod_l", "_strtof_l", "_wcstod_l", "_wcstof_l"] {
            assert_eq!(
                pe_import_dll_of(&image, symbol),
                None,
                "{target:?}: {symbol}"
            );
        }
        assert_eq!(
            pe_import_dll_of(&image, "GetProcAddress").as_deref(),
            Some("kernel32.dll"),
            "{target:?}"
        );
    }
}

/// The external functions and objects the startup runtime, the compiler
/// runtime and the C-library sources the link offers define for `target`,
/// in C or as `.globl` labels of file-scope asm, and those an executable's
/// link defines at its header.
fn link_definitions(target: crate::Target) -> alloc::collections::BTreeSet<String> {
    use crate::badc_codegen::program::AliasBind;
    use crate::badc_codegen::symbol::Linkage;
    use crate::c5::token::Token;
    use crate::{CompileOptions, Compiler};
    let crt = alloc::vec![("__BADC_C5_START__".to_string(), "1".to_string())];
    let mut defined = alloc::collections::BTreeSet::new();
    let sources = crate::embedded_runtime().iter();
    for (name, body) in sources
        .chain(crate::embedded_compiler_rt())
        .chain(crate::embedded_libc())
    {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_own_source(true)
            .with_defines(crt.clone());
        let program = Compiler::with_options(body.to_string(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?} {name}: {e}"));
        for s in &program.symbols {
            let entity = s.is_fun_entity() || s.class == Token::Glo as i64;
            if entity && s.defined_here && s.linkage == Linkage::External {
                defined.insert(s.link_name().to_string());
            }
        }
        defined.extend(program.asm_global_names.iter().cloned());
        let aliases = program.function_aliases.iter();
        let external = aliases.filter(|a| matches!(a.bind, AliasBind::Global | AliasBind::Weak));
        defined.extend(external.map(|a| a.name.clone()));
    }
    let format = target.binary_format();
    use crate::badc_codegen::target::BinaryFormat;
    let (pe, mach_o) = (format == BinaryFormat::Pe, format == BinaryFormat::MachO);
    let header = crate::badc_backend::linker::link::image_header_symbols(pe, mach_o, false);
    defined.extend(header.iter().map(|name| name.to_string()));
    defined
}

/// Asserts that every function and object a bundled header declares for
/// `target` resolves at link: it is bound to a library, defined by the
/// header, an intrinsic, in the target's C library export set, or defined by
/// the startup runtime or a C-library source the link offers like an archive
/// member, which a unit naming all of those then links against.
/// `own_library` names what a program's own `-l` library supplies. Each
/// header served on `target` is compiled alone with the feature macros that
/// widen its surface; one that stops at an `#error` serves another
/// configuration.
fn assert_header_declarations_resolve(target: crate::Target, own_library: &[&str]) {
    use crate::badc_codegen::symbol::Linkage;
    use crate::c5::preprocessor::Preprocessor;
    use crate::c5::token::Token;
    use crate::{CompileOptions, Compiler, NativeOptions, TargetCLibrary};
    const MACROS: &str = "#define _GNU_SOURCE 1\n#define _POSIX_C_SOURCE 200809L\n";
    let defined = link_definitions(target);
    let mut library = TargetCLibrary::new(target);
    let mut unresolved = alloc::vec::Vec::new();
    let mut from_sources = alloc::collections::BTreeMap::new();
    for (header, targets, _) in crate::embedded_headers() {
        if !targets.contains(target) {
            continue;
        }
        let src = alloc::format!("{MACROS}#include <{header}>\n");
        let opts = CompileOptions::default().with_no_entry_point(true);
        let program = match Compiler::with_options(src.clone(), target, opts).compile() {
            Ok(program) => program,
            Err(e) => {
                let text = alloc::format!("{e}");
                assert!(
                    text.contains("[error-directive]"),
                    "{target:?} <{header}>: {text}"
                );
                continue;
            }
        };
        let mut pp = Preprocessor::new(target.id_str(), target, "0");
        pp.process(&src).expect("the unit compiled");
        let bound = |name: &str| {
            (pp.dylibs.iter()).any(|d| d.bindings.iter().any(|b| b.local_name == name))
        };
        for s in &program.symbols {
            let object = s.class == Token::Glo as i64 && s.declares_no_storage();
            let function = s.is_fun_entity() && !s.defined_here;
            let name = s.link_name();
            if !(object || function) || s.linkage != Linkage::External || bound(name) {
                continue;
            }
            let ms_intrinsic = crate::c5::preprocessor::builtins::is_ms_intrinsic(name, target);
            if pp.intrinsics.contains_key(name) || ms_intrinsic || library.admit(name) {
                continue;
            }
            if own_library.contains(&name) {
                continue;
            }
            if defined.contains(name) {
                from_sources.insert(name.to_string(), object);
            } else {
                unresolved.push(alloc::format!("<{header}> {name}"));
            }
        }
    }
    unresolved.sort();
    unresolved.dedup();
    assert!(
        unresolved.is_empty(),
        "{target:?}: declared with no definition:\n  {}",
        unresolved.join("\n  ")
    );
    let mut unit = alloc::string::String::new();
    for (name, object) in &from_sources {
        unit += &if *object {
            alloc::format!("extern char {name};\n")
        } else {
            alloc::format!("void {name}(void);\n")
        };
    }
    unit += "static void *const used[] = {\n";
    for name in from_sources.keys() {
        unit += &alloc::format!("    (void *)&{name},\n");
    }
    unit += "};\nint main(void) { return used[0] == 0; }\n";
    let program = crate::c5::tests::compile_str_bare_for(&unit, target);
    if let Err(e) = super::link_executable_with_runtime(&program, target, NativeOptions::default())
    {
        panic!("{target:?}: {e}");
    }
}

/// Every declaration a bundled header makes for a Windows target resolves at
/// link. A name mingw-w64 does not declare is left undeclared instead
/// (`native-compilation.md` states the rule).
#[cfg(feature = "assembler")]
#[test]
fn windows_header_declarations_resolve_at_link() {
    for &target in super::PE_TARGETS {
        assert_header_declarations_resolve(target, &[]);
    }
}

/// Every function a bundled header binds with `#pragma binding` it also
/// declares with a prototype, on every target the header serves and under
/// the feature-test macros that hide or show its extensions, so a call
/// takes the function's return type and parameter conversions. A PE import
/// names an object as well as a function, so an object declaration serves
/// too. A binding a header makes without a declaration routes the one the
/// source makes itself, and agrees with the header that declares the name.
#[cfg(feature = "inline-asm")]
#[test]
fn bundled_bindings_come_with_a_prototype() {
    use crate::c5::preprocessor::Preprocessor;
    use crate::c5::token::Token;
    use crate::{CompileOptions, Compiler};
    use alloc::collections::BTreeSet;
    use alloc::string::String;
    const MACROS: [&str; 2] = [
        "",
        "#define _GNU_SOURCE 1\n#define _POSIX_C_SOURCE 200809L\n",
    ];
    type Route = (&'static str, &'static str, String, String, String);
    let mut declared: BTreeSet<Route> = BTreeSet::new();
    let mut routing: alloc::vec::Vec<(Route, &str)> = alloc::vec::Vec::new();
    for (target, macros) in [
        crate::Target::LinuxX64,
        crate::Target::LinuxAarch64,
        crate::Target::MacOSAarch64,
        crate::Target::WindowsX64,
        crate::Target::WindowsAarch64,
    ]
    .into_iter()
    .flat_map(|t| MACROS.map(|m| (t, m)))
    {
        for (header, targets, _) in crate::embedded_headers() {
            if !targets.contains(target) {
                continue;
            }
            let src = alloc::format!("{macros}#include <{header}>\n");
            let opts = CompileOptions::default().with_no_entry_point(true);
            let Ok(program) = Compiler::with_options(src.clone(), target, opts).compile() else {
                continue;
            };
            let mut pp = Preprocessor::new(target.id_str(), target, "0");
            pp.process(&src).expect("the unit compiled");
            for spec in &pp.dylibs {
                for binding in spec.bindings.iter().filter(|b| !b.is_data) {
                    let name = binding.local_name.as_str();
                    let route = (
                        target.id_str(),
                        macros,
                        name.into(),
                        spec.path.clone(),
                        binding.real_symbol.clone(),
                    );
                    let has_prototype = program.symbols.iter().any(|s| {
                        s.name == name
                            && ((s.class == Token::Sys as i64 && s.prototyped())
                                || s.class == Token::Glo as i64)
                    });
                    if has_prototype {
                        declared.insert(route);
                    } else {
                        routing.push((route, header));
                    }
                }
            }
        }
    }
    let mut missing: alloc::vec::Vec<String> = (routing.iter())
        .filter(|(route, _)| !declared.contains(route))
        .map(|((target, macros, name, path, _), header)| {
            let mode = if macros.is_empty() {
                ""
            } else {
                " (feature macros)"
            };
            alloc::format!("{target} <{header}>{mode} {name} from {path}")
        })
        .collect();
    missing.sort();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "{} bound without a prototype:\n{}",
        missing.len(),
        missing.join("\n")
    );
}

/// Every declaration a bundled header makes for macOS and the Linux targets
/// resolves at link. A name the platform's C library does not provide is
/// left undeclared there. The gettext functions and crypt are what a
/// program's own libintl and libcrypt supply.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn posix_header_declarations_resolve_at_link() {
    const OWN: &[&str] = &[
        "bind_textdomain_codeset",
        "bindtextdomain",
        "crypt",
        "dcgettext",
        "dcngettext",
        "dgettext",
        "dngettext",
        "gettext",
        "ngettext",
        "textdomain",
    ];
    for target in [
        crate::Target::MacOSAarch64,
        crate::Target::LinuxX64,
        crate::Target::LinuxAarch64,
    ] {
        assert_header_declarations_resolve(target, OWN);
    }
}

/// On a Windows host, every binding the bundled headers state for the host's
/// target names an export of its DLL, so an image importing it loads.
#[cfg(windows)]
#[test]
fn windows_bindings_name_exports_of_their_dlls() {
    use crate::badc_backend::host::Host;
    let target = if cfg!(target_arch = "aarch64") {
        crate::Target::WindowsAarch64
    } else {
        crate::Target::WindowsX64
    };
    let mut host = crate::StdHost::default();
    let mut missing = alloc::vec::Vec::new();
    for (dll, symbol) in crate::library_bindings(target) {
        let handle = host.dlopen(Some(&dll), 0);
        if handle == 0 || host.dlsym(handle, &symbol) == 0 {
            missing.push(alloc::format!("{dll} {symbol}"));
        }
    }
    assert!(
        missing.is_empty(),
        "{target:?}: not exported:\n  {}",
        missing.join("\n  ")
    );
}

/// On a macOS or Linux host, every binding the bundled headers state for the
/// host's target names an export of its library, so an image importing it
/// loads. A Mach-O symbol carries the leading underscore `dlsym` does not
/// take. A binding whose glibc version node (`src/badc_backend/versions`) is newer than
/// the host's glibc is not looked for: an image importing it needs that
/// glibc.
#[cfg(all(
    unix,
    any(target_os = "macos", target_os = "linux"),
    any(target_arch = "aarch64", target_arch = "x86_64")
))]
#[test]
fn posix_bindings_name_exports_of_their_libraries() {
    use crate::badc_backend::host::Host;
    const RTLD_LAZY: i64 = 1;
    let target = if cfg!(target_os = "macos") {
        crate::Target::MacOSAarch64
    } else if cfg!(target_arch = "aarch64") {
        crate::Target::LinuxAarch64
    } else {
        crate::Target::LinuxX64
    };
    let mut host = crate::StdHost::default();
    let glibc = host_glibc_release(&mut host);
    let machine = if cfg!(target_arch = "aarch64") {
        crate::badc_codegen::target::Machine::Aarch64
    } else {
        crate::badc_codegen::target::Machine::X86_64
    };
    let mut missing = alloc::vec::Vec::new();
    for (library, symbol) in crate::library_bindings(target) {
        let node =
            crate::badc_backend::object::so_versions::manifest_version(machine, &library, &symbol);
        if let (Some(host), Some(need)) = (glibc, node.and_then(|v| v.strip_prefix("GLIBC_")))
            && release(need).is_some_and(|need| need > host)
        {
            continue;
        }
        let name = if cfg!(target_os = "macos") {
            symbol.strip_prefix('_').unwrap_or(&symbol)
        } else {
            &symbol
        };
        let handle = host.dlopen(Some(&library), RTLD_LAZY);
        if handle == 0 || host.dlsym(handle, name) == 0 {
            missing.push(alloc::format!("{library} {symbol}"));
        }
    }
    assert!(
        missing.is_empty(),
        "{target:?}: not exported:\n  {}",
        missing.join("\n  ")
    );
}

/// `major.minor` of a glibc release or version node.
#[cfg(all(unix, any(target_os = "macos", target_os = "linux")))]
fn release(v: &str) -> Option<(u32, u32)> {
    let (major, rest) = v.split_once('.')?;
    let minor = rest.split('.').next()?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// The host's `dlsym` and `dlclose` take a handle its `dlopen` returned
/// and has not closed (POSIX `dlsym`: a handle "returned from a call to
/// dlopen()"). Any other value was passed to the host loader, which
/// dereferences it; it is refused, with a `dlerror` message.
#[test]
fn the_host_loader_takes_only_a_handle_it_returned() {
    use crate::badc_backend::host::Host;
    let mut host = crate::StdHost::default();
    assert_eq!(host.dlsym(0xdead_beef, "f"), 0);
    let refused = host.dlerror().unwrap_or_default();
    assert!(refused.contains("invalid handle 0xdeadbeef"), "{refused}");
    assert_ne!(host.dlclose(0xdead_beef), 0);
    assert!(host.dlerror().is_some());
    // RTLD_NOW; the program's own image.
    let own = host.dlopen(None, 2);
    assert_ne!(own, 0);
    assert_eq!(host.dlopen(None, 2), own, "one image, one handle");
    if cfg!(unix) {
        assert_eq!(host.dlclose(own), 0);
        assert_eq!(host.dlclose(own), 0, "the second open");
        assert_ne!(host.dlclose(own), 0, "closed as often as opened");
    }
}

/// The host glibc's release, from `gnu_get_libc_version`; `None` on a host
/// whose C library is not glibc.
#[cfg(all(unix, any(target_os = "macos", target_os = "linux")))]
fn host_glibc_release(host: &mut crate::StdHost) -> Option<(u32, u32)> {
    use crate::badc_backend::host::Host;
    let libc = host.dlopen(Some("libc.so.6"), 1);
    let f = if libc == 0 {
        0
    } else {
        host.dlsym(libc, "gnu_get_libc_version")
    };
    if f == 0 {
        return None;
    }
    // SAFETY: glibc declares `const char *gnu_get_libc_version(void)`, which
    // returns a static NUL-terminated string.
    let text = unsafe {
        let get: extern "C" fn() -> *const core::ffi::c_char = core::mem::transmute(f as usize);
        core::ffi::CStr::from_ptr(get())
    };
    release(text.to_str().ok()?)
}

/// A `#pragma binding(data lib::sym, ...)` import on the Windows
/// x86-64 PE target must lower the data reference as a load of the
/// import's IAT slot, not as the address of a `jmp [IAT]` call
/// trampoline. The msvcrt `_sys_errlist` array is the bundled
/// `<stdlib.h>` example (`extern char *_sys_errlist[]` bound to
/// `msvcrt::_sys_errlist` under `_WIN32`); the binding is declared
/// inline here so the TU pulls in only the data import under test.
/// Compile a TU
/// that indexes the array, link a complete PE, locate the import's
/// IAT slot via the standard import-table walk, and confirm the
/// referencing `.text` instruction is a RIP-relative `mov`
/// (`48 8B`, an IAT-slot load) rather than `lea` (`48 8D`, an
/// address-of), and that no `jmp [rip]` thunk (`FF 25`) stands in
/// for the data symbol.
#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn data_import_lowers_as_iat_load_not_thunk_on_windows_x64() {
    use crate::{Compiler, NativeOptions, Target};
    // The msvcrt data binding is `_WIN32`-gated in the bundled
    // header; declare it directly and compile for the Windows target
    // so the binding is in scope regardless of the build host.
    let program = Compiler::with_target(
        "#pragma dylib(msvcrt, \"msvcrt.dll\")\n\
         #pragma binding(data msvcrt::_sys_errlist, \"_sys_errlist\")\n\
         extern char *_sys_errlist[];\n\
         char *f(int i){return _sys_errlist[i];}\n\
         int main(void){return f(1)!=0;}\n"
            .to_string(),
        Target::WindowsX64,
    )
    .compile()
    .expect("compile _sys_errlist TU for WindowsX64");
    let image =
        super::link_executable_with_runtime(&program, Target::WindowsX64, NativeOptions::default())
            .expect("link WindowsX64 executable");

    let slot_rva = pe_iat_slot_rva(&image, "_sys_errlist")
        .expect("_sys_errlist must appear as a named IAT import");
    let (text_rva, text) = pe_text_section(&image).expect("PE must carry a .text section");

    // Scan .text for every RIP-relative instruction whose computed
    // target equals the IAT slot RVA. `lea`/`mov reg, [rip+disp32]`
    // share the 7-byte REX.W(+R) + modrm 00 reg 101 + disp32 layout,
    // differing only in the opcode (0x8D vs 0x8B); the `jmp [rip+disp32]` thunk
    // is `FF 25` + disp32 over 6 bytes.
    let mut lea_to_slot = 0usize; // 48 8D 05 (address-of -- the bug)
    let mut mov_to_slot = 0usize; // 48 8B 05 (IAT-slot load -- the fix)
    let mut thunk_to_slot = 0usize; // FF 25     (call trampoline standing in for data)
    let mut i = 0usize;
    while i + 7 <= text.len() {
        if text[i] & 0xFB == 0x48
            && text[i + 2] & 0xC7 == 0x05
            && (text[i + 1] == 0x8D || text[i + 1] == 0x8B)
        {
            let disp = i32::from_le_bytes(text[i + 3..i + 7].try_into().unwrap());
            let instr_rva = text_rva + i as u32;
            let target = (instr_rva as i64 + 7 + disp as i64) as u32;
            if target == slot_rva {
                if text[i + 1] == 0x8D {
                    lea_to_slot += 1;
                } else {
                    mov_to_slot += 1;
                }
            }
        }
        if text[i] == 0xFF && text[i + 1] == 0x25 {
            let disp = i32::from_le_bytes(text[i + 2..i + 6].try_into().unwrap());
            let instr_rva = text_rva + i as u32;
            let target = (instr_rva as i64 + 6 + disp as i64) as u32;
            if target == slot_rva {
                thunk_to_slot += 1;
            }
        }
        i += 1;
    }

    assert_eq!(
        thunk_to_slot, 0,
        "data import _sys_errlist must not get a `jmp [IAT]` (FF 25) call trampoline; \
         found {thunk_to_slot} targeting its IAT slot"
    );
    assert_eq!(
        lea_to_slot, 0,
        "data import _sys_errlist reference must not be `lea` (48 8D, address-of a thunk); \
         found {lea_to_slot} targeting its IAT slot"
    );
    assert!(
        mov_to_slot >= 1,
        "data import _sys_errlist reference must be a RIP-relative `mov` (48 8B, IAT-slot load); \
         found none targeting its IAT slot"
    );
}

/// PE has no COPY-relocation semantics: a zero-filled definition of a
/// name bound as a data import would resolve the references to the local
/// slot and silently drop the binding, so the link rejects the collision
/// as a diagnostic. (On ELF the same dual is the design: the local
/// definition is the COPY destination.)
#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn data_binding_with_local_definition_is_a_link_error_on_windows_x64() {
    use crate::{CompileOptions, Compiler, NativeOptions, Target};
    let program = Compiler::with_options(
        "#pragma dylib(msvcrt, \"msvcrt.dll\")\n\
         #pragma binding(data msvcrt::__badc_env_alias, \"_environ\")\n\
         char **__badc_env_alias;\n\
         int main(void){return __badc_env_alias == 0;}\n"
            .to_string(),
        Target::WindowsX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile colliding data-binding TU for WindowsX64");
    let err =
        super::link_executable_with_runtime(&program, Target::WindowsX64, NativeOptions::default())
            .expect_err("a data binding shadowed by a local definition must fail the link");
    assert!(
        err.contains("bound as a data import") && !err.contains("internal compiler error"),
        "diagnostic must name the collision; got: {err}"
    );
}

/// A data binding whose local name differs from the host symbol must
/// put the HOST name in the import table: the loader resolves the
/// import-by-name entry against the DLL's export table, and msvcrt
/// exports `_environ`, not the local alias. Emitting the local name
/// loads with STATUS_ENTRYPOINT_NOT_FOUND (0xC0000139).
#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn data_import_renamed_binding_uses_export_name_on_windows_x64() {
    use crate::{CompileOptions, Compiler, NativeOptions, Target};
    // Mirror the CLI: user TUs compile with `no_entry_point` so an
    // `extern` data declaration stays UNDEF instead of taking a
    // tentative local slot, letting the link admit the data import.
    let program = Compiler::with_options(
        "#pragma dylib(msvcrt, \"msvcrt.dll\")\n\
         #pragma binding(data msvcrt::__badc_env_alias, \"_environ\")\n\
         extern char **__badc_env_alias;\n\
         int main(void){return __badc_env_alias == 0;}\n"
            .to_string(),
        Target::WindowsX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile renamed data-binding TU for WindowsX64");
    let image =
        super::link_executable_with_runtime(&program, Target::WindowsX64, NativeOptions::default())
            .expect("link WindowsX64 executable");
    assert!(
        pe_iat_slot_rva(&image, "_environ").is_some(),
        "renamed data binding must import the host symbol `_environ`"
    );
    assert!(
        pe_iat_slot_rva(&image, "__badc_env_alias").is_none(),
        "the local alias must not appear in the import table"
    );
}

/// The bundled `<stdlib.h>` binds the Windows/x64 environment vectors
/// as msvcrt data imports: `_environ` / `_wenviron` under their export
/// names and POSIX `environ` aliased to the `_environ` export. No unit
/// (the runtime included) may define them locally -- a local slot
/// shadows the import and reads NULL, which upstream surfaced as an
/// empty environment in every spawned child process.
#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn windows_x64_environ_family_resolves_to_msvcrt_data_imports() {
    use crate::{CompileOptions, Compiler, NativeOptions, Target};
    let program = Compiler::with_options(
        "#include <stdlib.h>\n\
         int main(void){return (environ != 0) + (_environ != 0) + (_wenviron != 0);}\n"
            .to_string(),
        Target::WindowsX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile environ TU for WindowsX64");
    let image =
        super::link_executable_with_runtime(&program, Target::WindowsX64, NativeOptions::default())
            .expect("link WindowsX64 executable");
    assert_eq!(
        pe_import_dll_of(&image, "_environ").as_deref(),
        Some("msvcrt.dll"),
        "`_environ` must be a msvcrt data import"
    );
    assert_eq!(
        pe_import_dll_of(&image, "_wenviron").as_deref(),
        Some("msvcrt.dll"),
        "`_wenviron` must be a msvcrt data import"
    );
    assert!(
        pe_iat_slot_rva(&image, "environ").is_none(),
        "POSIX `environ` must alias the `_environ` export, not import a bare `environ`"
    );
}

/// On Windows/arm64 msvcrt.dll exports no environment data symbols, so
/// `<stdlib.h>` maps the family to msvcrt's `_get_environ` /
/// `_get_wenviron` accessor functions. ucrtbase's `__p__*` accessors
/// must not appear: they read UCRT's separate environment copy, which
/// msvcrt's getenv / _putenv / _wgetenv never update.
#[cfg(all(badc_aarch64, feature = "assembler"))]
#[test]
fn windows_arm64_environ_family_lowers_via_msvcrt_accessors() {
    use crate::{CompileOptions, Compiler, NativeOptions, Target};
    let program = Compiler::with_options(
        "#include <stdlib.h>\n\
         int main(void){return (environ != 0) + (_environ != 0) + (_wenviron != 0);}\n"
            .to_string(),
        Target::WindowsAarch64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile environ TU for WindowsAarch64");
    let image = super::link_executable_with_runtime(
        &program,
        Target::WindowsAarch64,
        NativeOptions::default(),
    )
    .expect("link WindowsAarch64 executable");
    for accessor in ["_get_environ", "_get_wenviron"] {
        assert_eq!(
            pe_import_dll_of(&image, accessor).as_deref(),
            Some("msvcrt.dll"),
            "`{accessor}` must be imported from msvcrt.dll"
        );
    }
    for absent in [
        "environ",
        "_environ",
        "_wenviron",
        "__p__wenviron",
        "__p__environ",
    ] {
        assert!(
            pe_iat_slot_rva(&image, absent).is_none(),
            "`{absent}` must not appear in the arm64 import table"
        );
    }
}

/// A data binding must route to its declaring dylib's import
/// descriptor. Data imports carry no call site, so their routing rides
/// the `.note.badc` binding map; without an entry the import falls
/// back to descriptor 0, which here is kernel32.dll -- a DLL that does
/// not export `_environ`, so the image would fail to load.
#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn data_import_routes_to_declaring_dylib_on_windows_x64() {
    use crate::{CompileOptions, Compiler, NativeOptions, Target};
    let program = Compiler::with_options(
        "#pragma dylib(kernel32, \"kernel32.dll\")\n\
         #pragma binding(kernel32::GetCurrentProcess, \"GetCurrentProcess\")\n\
         void *GetCurrentProcess(void);\n\
         #pragma dylib(msvcrt, \"msvcrt.dll\")\n\
         #pragma binding(data msvcrt::__badc_env_alias, \"_environ\")\n\
         extern char **__badc_env_alias;\n\
         int main(void){return GetCurrentProcess() != 0 && __badc_env_alias == 0;}\n"
            .to_string(),
        Target::WindowsX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile dylib-routing TU for WindowsX64");
    let image =
        super::link_executable_with_runtime(&program, Target::WindowsX64, NativeOptions::default())
            .expect("link WindowsX64 executable");
    assert_eq!(
        pe_import_dll_of(&image, "_environ").as_deref(),
        Some("msvcrt.dll"),
        "`_environ` must sit under msvcrt.dll's import descriptor"
    );
}

/// The C99 printf family is libc/lib/printf_ext.c's on Windows: an image
/// taking each one's address imports none of msvcrt's formatters, and
/// formats through ucrtbase.dll's `__stdio_common_vsprintf` and
/// `__stdio_common_vswprintf`.
#[cfg(feature = "assembler")]
#[test]
fn windows_printf_family_formats_through_ucrtbase() {
    use crate::{Compiler, NativeOptions};
    const SRC: &str = "#include <stdio.h>\n#include <wchar.h>\n\
        typedef void (*fn)(void);\n\
        static const fn used[] = {(fn)printf, (fn)fprintf, (fn)sprintf, (fn)snprintf,\n\
          (fn)vprintf, (fn)vfprintf, (fn)vsprintf, (fn)vsnprintf, (fn)wprintf, (fn)fwprintf,\n\
          (fn)swprintf, (fn)vwprintf, (fn)vfwprintf, (fn)vswprintf};\n\
        int main(void) { return used[0] == 0; }\n";
    const MSVCRT_FORMATTERS: [&str; 14] = [
        "printf",
        "fprintf",
        "sprintf",
        "vprintf",
        "vfprintf",
        "vsprintf",
        "_vsnprintf",
        "_vscprintf",
        "wprintf",
        "fwprintf",
        "vwprintf",
        "vfwprintf",
        "_vsnwprintf",
        "_vscwprintf",
    ];
    for &target in super::PE_TARGETS {
        let program = Compiler::with_target(SRC.to_string(), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let image = super::link_executable_with_runtime(&program, target, NativeOptions::default())
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        for symbol in MSVCRT_FORMATTERS {
            assert_eq!(
                pe_import_dll_of(&image, symbol),
                None,
                "{target:?}: {symbol}"
            );
        }
        for symbol in [
            "__stdio_common_vsprintf",
            "__stdio_common_vswprintf",
            "_set_printf_count_output",
        ] {
            assert_eq!(
                pe_import_dll_of(&image, symbol).as_deref(),
                Some("ucrtbase.dll"),
                "{target:?}: {symbol}"
            );
        }
    }
}

/// The narrow and the wide printf families are separate members on Windows:
/// an image that calls one imports no formatter of the other, nor any of the
/// UCRT's that only its stream formatters call.
#[cfg(feature = "assembler")]
#[test]
fn windows_printf_family_imports_only_the_formatter_it_calls() {
    use crate::{Compiler, NativeOptions};
    const NARROW: &str =
        "#include <stdio.h>\nint main(void) { return printf(\"%d\\n\", 4) < 0; }\n";
    const WIDE: &str =
        "#include <wchar.h>\nint main(void) { return wprintf(L\"%d\\n\", 4) < 0; }\n";
    const UCRT: [&str; 6] = [
        "__stdio_common_vsprintf",
        "__stdio_common_vsprintf_s",
        "__stdio_common_vsprintf_p",
        "__stdio_common_vswprintf",
        "__stdio_common_vswprintf_s",
        "__stdio_common_vswprintf_p",
    ];
    for &target in super::PE_TARGETS {
        for (src, called) in [(NARROW, UCRT[0]), (WIDE, UCRT[3])] {
            let program = Compiler::with_target(src.to_string(), target)
                .compile()
                .unwrap_or_else(|e| panic!("{target:?}: {e}"));
            let image =
                super::link_executable_with_runtime(&program, target, NativeOptions::default())
                    .unwrap_or_else(|e| panic!("{target:?}: {e}"));
            for symbol in UCRT {
                let want = (symbol == called).then_some("ucrtbase.dll");
                assert_eq!(
                    pe_import_dll_of(&image, symbol).as_deref(),
                    want,
                    "{target:?} {called}: {symbol}"
                );
            }
        }
    }
}

/// Return the `(VirtualAddress, raw bytes)` of the PE `.text`
/// section. RVA-relative byte scans use the VirtualAddress; the raw
/// bytes are the section's file image.
fn pe_text_section(image: &[u8]) -> Option<(u32, &[u8])> {
    let u16a = |o: usize| u16::from_le_bytes(image[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
    let pe = u32a(0x3c) as usize;
    let num_sections = u16a(pe + 6) as usize;
    let opt_size = u16a(pe + 20) as usize;
    let sec_table = pe + 24 + opt_size;
    for s in 0..num_sections {
        let sh = sec_table + s * 40;
        if &image[sh..sh + 5] == b".text" {
            let va = u32a(sh + 12);
            let raw_off = u32a(sh + 20) as usize;
            let raw_size = u32a(sh + 16) as usize;
            return Some((va, &image[raw_off..raw_off + raw_size]));
        }
    }
    None
}

/// `(virtual_size, virtual_address, size_of_raw_data)` of the named PE
/// section (an 8-byte NUL-padded name).
fn pe_section_dims(image: &[u8], name: &[u8; 8]) -> Option<(u32, u32, u32)> {
    let u16a = |o: usize| u16::from_le_bytes(image[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
    let pe = u32a(0x3c) as usize;
    let num_sections = u16a(pe + 6) as usize;
    let opt_size = u16a(pe + 20) as usize;
    let sec_table = pe + 24 + opt_size;
    (0..num_sections)
        .map(|s| sec_table + s * 40)
        .find(|&sh| &image[sh..sh + 8] == name)
        .map(|sh| (u32a(sh + 8), u32a(sh + 12), u32a(sh + 16)))
}

/// Under segregation a wholly-zero global enlarges `.data`'s VirtualSize
/// past its SizeOfRawData -- the loader zero-fills the tail and the
/// bytes never reach disk. Every other section's RVA must clear the
/// enlarged `.data` extent so the bss tail does not overlap it.
#[cfg(all(badc_x86_64, feature = "assembler"))]
#[test]
fn bss_segregation_extends_pe_data_virtual_size() {
    use crate::{NativeOptions, Target};
    let opts = NativeOptions {
        bss_segregate: true,
        ..NativeOptions::new()
    };
    let program = super::compile_str_bare(
        "static long zeros[4096]; long *const p = &zeros[3000]; \
         int main(void){ return (p == &zeros[3000]) ? 0 : 1; }",
    );
    let bytes = super::link_executable_with_runtime(&program, Target::WindowsX64, opts)
        .expect("link WindowsX64");
    let (vsize, va, raw) = pe_section_dims(&bytes, b".data\0\0\0").expect(".data section");
    assert!(
        vsize > raw,
        ".data VirtualSize {vsize:#x} must exceed SizeOfRawData {raw:#x} for the bss tail"
    );
    // No section starts inside `.data`'s [va, va + vsize) virtual extent.
    let u16a = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let pe = u32a(0x3c) as usize;
    let sec_table = pe + 24 + u16a(pe + 20) as usize;
    for s in 0..u16a(pe + 6) as usize {
        let other_va = u32a(sec_table + s * 40 + 12);
        assert!(
            other_va <= va || other_va >= va + vsize,
            "section at RVA {other_va:#x} overlaps the .data bss extent [{va:#x}, {:#x})",
            va + vsize
        );
    }
}

/// Walk a PE32+ import table and return the DLL name whose descriptor
/// carries the named import. Same walk as [`pe_iat_slot_rva`], reading
/// each descriptor's Name field instead of the IAT slot.
fn pe_import_dll_of(image: &[u8], want: &str) -> Option<String> {
    let u16a = |o: usize| u16::from_le_bytes(image[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
    let u64a = |o: usize| u64::from_le_bytes(image[o..o + 8].try_into().unwrap());
    let pe = u32a(0x3c) as usize;
    let opt = pe + 24;
    let import_dir_rva = u32a(opt + 112 + 8);
    if import_dir_rva == 0 {
        return None;
    }
    let num_sections = u16a(pe + 6) as usize;
    let opt_size = u16a(pe + 20) as usize;
    let sec_table = pe + 24 + opt_size;
    let rva_to_off = |rva: u32| -> Option<usize> {
        for s in 0..num_sections {
            let sh = sec_table + s * 40;
            let va = u32a(sh + 12);
            let vsize = u32a(sh + 8);
            let raw_off = u32a(sh + 20);
            if rva >= va && rva < va + vsize {
                return Some((raw_off + (rva - va)) as usize);
            }
        }
        None
    };
    let cstr_at = |off: usize| -> String {
        let end = image[off..]
            .iter()
            .position(|&c| c == 0)
            .map_or(off, |n| off + n);
        String::from_utf8_lossy(&image[off..end]).into_owned()
    };
    let import_dir_off = rva_to_off(import_dir_rva)?;
    let mut d = import_dir_off;
    loop {
        let ilt_rva = u32a(d);
        let name_rva = u32a(d + 12);
        if ilt_rva == 0 && name_rva == 0 && u32a(d + 16) == 0 {
            break;
        }
        let ilt_off = rva_to_off(ilt_rva)?;
        let mut k = 0usize;
        loop {
            let entry = u64a(ilt_off + k * 8);
            if entry == 0 {
                break;
            }
            if entry & (1u64 << 63) == 0 {
                let name_off = rva_to_off(entry as u32)? + 2;
                if cstr_at(name_off) == want {
                    return Some(cstr_at(rva_to_off(name_rva)?));
                }
            }
            k += 1;
        }
        d += 20;
    }
    None
}

/// Walk a PE32+ import table and return the RVA of the IAT slot for
/// the named import. Follows the format: data directory 1 -> import
/// descriptors; each descriptor's OriginalFirstThunk (ILT) entries
/// reference an `IMAGE_IMPORT_BY_NAME` (u16 hint + NUL name); the
/// parallel FirstThunk (IAT) entry at the same index is the slot.
fn pe_iat_slot_rva(image: &[u8], want: &str) -> Option<u32> {
    let u16a = |o: usize| u16::from_le_bytes(image[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
    let u64a = |o: usize| u64::from_le_bytes(image[o..o + 8].try_into().unwrap());
    let pe = u32a(0x3c) as usize;
    let opt = pe + 24;
    // PE32+ data directories start at optional-header offset 112;
    // entry 1 is the Import Directory (8 bytes: RVA, size).
    let import_dir_rva = u32a(opt + 112 + 8);
    if import_dir_rva == 0 {
        return None;
    }
    // Section table maps RVAs to file offsets.
    let num_sections = u16a(pe + 6) as usize;
    let opt_size = u16a(pe + 20) as usize;
    let sec_table = pe + 24 + opt_size;
    let rva_to_off = |rva: u32| -> Option<usize> {
        for s in 0..num_sections {
            let sh = sec_table + s * 40;
            let va = u32a(sh + 12);
            let vsize = u32a(sh + 8);
            let raw_off = u32a(sh + 20);
            if rva >= va && rva < va + vsize {
                return Some((raw_off + (rva - va)) as usize);
            }
        }
        None
    };
    let import_dir_off = rva_to_off(import_dir_rva)?;
    // 20-byte descriptors terminated by an all-zero entry.
    let mut d = import_dir_off;
    loop {
        let ilt_rva = u32a(d); // OriginalFirstThunk
        let iat_rva = u32a(d + 16); // FirstThunk
        if ilt_rva == 0 && iat_rva == 0 && u32a(d + 12) == 0 {
            break;
        }
        let ilt_off = rva_to_off(ilt_rva)?;
        let mut k = 0usize;
        loop {
            let entry = u64a(ilt_off + k * 8);
            if entry == 0 {
                break;
            }
            // High bit set selects ordinal import; named imports
            // store the hint/name RVA in the low bits.
            if entry & (1u64 << 63) == 0 {
                let name_off = rva_to_off(entry as u32)? + 2; // skip u16 hint
                let end = image[name_off..]
                    .iter()
                    .position(|&c| c == 0)
                    .map_or(name_off, |n| name_off + n);
                if &image[name_off..end] == want.as_bytes() {
                    return Some(iat_rva + (k * 8) as u32);
                }
            }
            k += 1;
        }
        d += 20;
    }
    None
}

/// `(sh_addr, contents)` of the named section of a linked ELF image.
#[cfg(feature = "linker")]
fn elf_section_addr_bytes(b: &[u8], want: &[u8]) -> Option<(u64, alloc::vec::Vec<u8>)> {
    let u16a = |o: usize| u16::from_le_bytes(b[o..o + 2].try_into().unwrap()) as usize;
    let u32a = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize;
    let u64a = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap()) as usize;
    let shoff = u64a(0x28);
    let shentsize = u16a(0x3a);
    let shnum = u16a(0x3c);
    let stroff = u64a(shoff + u16a(0x3e) * shentsize + 0x18);
    (0..shnum).map(|i| shoff + i * shentsize).find_map(|sh| {
        let name = stroff + u32a(sh);
        let end = name + b[name..].iter().position(|&c| c == 0)?;
        if &b[name..end] != want {
            return None;
        }
        let off = u64a(sh + 0x18);
        let size = u64a(sh + 0x20);
        Some((u64a(sh + 0x10) as u64, b[off..off + size].to_vec()))
    })
}

/// `(addr, contents)` of the named section of a linked Mach-O image.
#[cfg(feature = "linker")]
fn macho_section_addr_bytes(b: &[u8], want: &[u8]) -> Option<(u64, alloc::vec::Vec<u8>)> {
    let u32a = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize;
    let u64a = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let ncmds = u32a(16);
    let mut lc = 32;
    for _ in 0..ncmds {
        // LC_SEGMENT_64 = 0x19; sections follow the 72-byte command.
        if u32a(lc) == 0x19 {
            let nsects = u32a(lc + 64);
            for s in 0..nsects {
                let sh = lc + 72 + s * 80;
                let end = sh + b[sh..sh + 16].iter().position(|&c| c == 0).unwrap_or(16);
                if &b[sh..end] == want {
                    let off = u32a(sh + 48);
                    let size = u64a(sh + 40) as usize;
                    return Some((u64a(sh + 32), b[off..off + size].to_vec()));
                }
            }
        }
        lc += u32a(lc + 4);
    }
    None
}

/// `(code address, code bytes, address range of the import slots)` of a
/// linked image: the IAT entry named by `pe_import` for a PE, the `.got`
/// / `__got` region for the other two formats.
#[cfg(feature = "linker")]
fn import_slot_layout(
    image: &[u8],
    target: crate::Target,
    pe_import: &str,
) -> Option<(u64, alloc::vec::Vec<u8>, core::ops::Range<u64>)> {
    use crate::Target;
    match target {
        Target::PeX64(_) | Target::PeAarch64(_) => {
            let (text_rva, text) = pe_text_section(image)?;
            let slot = pe_iat_slot_rva(image, pe_import)? as u64;
            Some((text_rva as u64, text.to_vec(), slot..slot + 8))
        }
        Target::ElfX64(_) | Target::ElfAarch64(_) => {
            let (text_addr, text) = elf_section_addr_bytes(image, b".text")?;
            let (got_addr, got) = elf_section_addr_bytes(image, b".got")?;
            Some((text_addr, text, got_addr..got_addr + got.len() as u64))
        }
        Target::MacOSAarch64 => {
            let (text_addr, text) = macho_section_addr_bytes(image, b"__text")?;
            let (got_addr, got) = macho_section_addr_bytes(image, b"__got")?;
            Some((text_addr, text, got_addr..got_addr + got.len() as u64))
        }
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => None,
    }
}

/// Count the references into `slots` that read through a slot and the
/// ones that materialize a slot's own address. Scans `code` for the
/// two page-relative forms each machine uses; the resolved target has
/// to land in `slots`, so an unaligned scan start cannot contribute.
#[cfg(feature = "linker")]
fn count_slot_references(
    target: crate::Target,
    code_va: u64,
    code: &[u8],
    slots: &core::ops::Range<u64>,
) -> (usize, usize) {
    use crate::Target;
    let (mut through, mut addressed) = (0usize, 0usize);
    match target {
        Target::ElfX64(_) | Target::PeX64(_) => {
            // `REX.W 8B /r` loads and `REX.W 8D /r` takes the address;
            // both are 7 bytes with a RIP-relative modrm (mod 00, rm 101).
            for i in 0..code.len().saturating_sub(7) {
                if code[i] & 0xF8 != 0x48 || code[i + 2] & 0xC7 != 0x05 {
                    continue;
                }
                let disp = i32::from_le_bytes(code[i + 3..i + 7].try_into().unwrap()) as i64;
                let hit = slots.contains(&((code_va + i as u64 + 7).wrapping_add(disp as u64)));
                match code[i + 1] {
                    0x8B if hit => through += 1,
                    0x8D if hit => addressed += 1,
                    _ => {}
                }
            }
        }
        Target::ElfAarch64(_) | Target::PeAarch64(_) | Target::MacOSAarch64 => {
            let word = |i: usize| u32::from_le_bytes(code[i..i + 4].try_into().unwrap());
            for i in (0..code.len().saturating_sub(7)).step_by(4) {
                let adrp = word(i);
                if adrp & 0x9F00_0000 != 0x9000_0000 {
                    continue;
                }
                let imm21 = ((adrp >> 29) & 3) | (((adrp >> 5) & 0x7_FFFF) << 2);
                let pages = (((imm21 << 11) as i32) >> 11) as i64;
                let page = (((code_va + i as u64) & !0xFFF) as i64 + (pages << 12)) as u64;
                let next = word(i + 4);
                if (next >> 5) & 0x1F != adrp & 0x1F {
                    continue;
                }
                let imm12 = ((next >> 10) & 0xFFF) as u64;
                if next & 0x7F80_0000 == 0x1100_0000 {
                    addressed += slots.contains(&page.wrapping_add(imm12)) as usize;
                } else if next & 0x3B00_0000 == 0x3900_0000 {
                    let scale = 1u64 << (next >> 30);
                    through += slots.contains(&page.wrapping_add(imm12 * scale)) as usize;
                }
            }
        }
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {}
    }
    (through, addressed)
}

/// A reference to an imported data object reaches the object through the
/// slot the loader fills, so the emitted sequence has to read that slot.
/// Materializing the slot's address instead hands the object's address
/// to code expecting its value, and every later dereference is off by
/// one indirection. Each of the three image writers patches the site
/// with its own helper, so the property is checked on every target.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "assembler"))]
#[test]
fn an_import_slot_reference_reads_the_slot_on_every_target() {
    use crate::{Compiler, NativeOptions, Target};
    const SRC: &str = "#include <stdio.h>\n#include <time.h>\n\
                       void *fp(void) { return (void *)&puts; }\n\
                       long tz(void) { return timezone; }\n\
                       int main(void) { return fp() != 0 && tz() == 0; }\n";
    let targets = [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
        Target::MacOSAarch64,
    ];
    // An ELF x86_64 image resolves the bound data object by copy
    // relocation, so `timezone` reads no slot there; `&puts` still does,
    // so every target ends up reading one.
    let mut reading = 0usize;
    for target in targets {
        let program = Compiler::with_target(SRC.to_string(), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: compile: {e:?}"));
        let image = super::link_executable_with_runtime(&program, target, NativeOptions::default())
            .unwrap_or_else(|e| panic!("{target:?}: link: {e}"));
        let (code_va, code, slots) = import_slot_layout(&image, target, "_timezone")
            .unwrap_or_else(|| panic!("{target:?}: image carries no import-slot region"));
        let (through, addressed) = count_slot_references(target, code_va, &code, &slots);
        assert_eq!(
            addressed, 0,
            "{target:?}: {addressed} reference(s) materialize an import slot's address \
             instead of reading it"
        );
        reading += usize::from(through > 0);
    }
    assert_eq!(
        reading,
        targets.len(),
        "the scan proves nothing unless the images actually read their import slots"
    );
}

/// A shared library's reference to an undefined data symbol reaches the
/// object through the import slot the loader fills. Routing it to a call
/// stub instead leaves the reference pointing at code, so every read
/// returns instruction bytes -- with no diagnostic at link or load. The
/// source materializes no other in-code address, so a page-relative
/// address landing inside the code section is that misrouting.
#[cfg(feature = "linker")]
#[test]
fn a_shared_library_data_import_reads_its_slot_on_every_target() {
    use crate::{Compiler, NativeOptions};
    const SRC: &str = "extern int host_var;\nextern int host_fn(void);\n\
                       #pragma export(read_var)\nint read_var(void) { return host_var; }\n\
                       #pragma export(call_fn)\nint call_fn(void) { return host_fn(); }\n";
    for target in super::native_targets() {
        let program = Compiler::with_target(SRC.to_string(), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: compile: {e:?}"));
        let image = super::link_shared_library(&program, target, NativeOptions::default())
            .unwrap_or_else(|e| panic!("{target:?}: link: {e}"));
        let (code_va, code, slots) = import_slot_layout(&image, target, "host_var")
            .unwrap_or_else(|| panic!("{target:?}: image carries no import-slot region"));
        let (through, addressed) = count_slot_references(target, code_va, &code, &slots);
        assert_eq!(
            addressed, 0,
            "{target:?}: a data import's slot is read, never addressed"
        );
        assert!(
            through > 0,
            "{target:?}: the data reference must read the import slot"
        );
        let text = code_va..code_va + code.len() as u64;
        let (_, into_text) = count_slot_references(target, code_va, &code, &text);
        assert_eq!(
            into_text, 0,
            "{target:?}: {into_text} reference(s) materialize an address inside the code \
             section -- a data import bound to a call stub"
        );
    }
}

/// Walk an emitted ELF64 `.symtab` and return `(name, st_size)` for
/// every `STT_FUNC` entry. Minimal fixed-offset parse for the symbol-
/// size regression above.
pub(super) fn elf_func_symbols(b: &[u8]) -> alloc::vec::Vec<(alloc::string::String, u64)> {
    let u16a = |o: usize| u16::from_le_bytes(b[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let u64a = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let shoff = u64a(0x28) as usize;
    let shentsize = u16a(0x3a) as usize;
    let shnum = u16a(0x3c) as usize;
    // SHT_SYMTAB == 2; its sh_link names the matching .strtab section.
    let mut symtab_sh = None;
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        if u32a(sh + 4) == 2 {
            symtab_sh = Some(sh);
            break;
        }
    }
    let Some(sh) = symtab_sh else {
        return alloc::vec::Vec::new();
    };
    let sym_off = u64a(sh + 0x18) as usize;
    let sym_len = u64a(sh + 0x20) as usize;
    let strsh = shoff + (u32a(sh + 0x28) as usize) * shentsize;
    let str_off = u64a(strsh + 0x18) as usize;
    let mut out = alloc::vec::Vec::new();
    let mut p = sym_off;
    while p + 24 <= sym_off + sym_len {
        let st_name = u32a(p) as usize;
        let st_info = b[p + 4];
        let st_size = u64a(p + 16);
        if st_info & 0xf == 2 {
            let s = str_off + st_name;
            let e = b[s..].iter().position(|&c| c == 0).map_or(s, |n| s + n);
            out.push((
                alloc::string::String::from_utf8_lossy(&b[s..e]).into_owned(),
                st_size,
            ));
        }
        p += 24;
    }
    out
}

/// `st_value` of the named FUNC symbol. In a relocatable object `.text`
/// starts at vaddr 0, so this is the function's byte offset within the
/// `.text` section bytes returned by [`elf64_section`].
pub(super) fn elf_func_value(b: &[u8], name: &str) -> Option<u64> {
    let u16a = |o: usize| u16::from_le_bytes(b[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let u64a = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let shoff = u64a(0x28) as usize;
    let shentsize = u16a(0x3a) as usize;
    let shnum = u16a(0x3c) as usize;
    let mut symtab_sh = None;
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        if u32a(sh + 4) == 2 {
            symtab_sh = Some(sh);
            break;
        }
    }
    let sh = symtab_sh?;
    let sym_off = u64a(sh + 0x18) as usize;
    let sym_len = u64a(sh + 0x20) as usize;
    let strsh = shoff + (u32a(sh + 0x28) as usize) * shentsize;
    let str_off = u64a(strsh + 0x18) as usize;
    let mut p = sym_off;
    while p + 24 <= sym_off + sym_len {
        let st_name = u32a(p) as usize;
        let st_info = b[p + 4];
        let st_value = u64a(p + 8);
        if st_info & 0xf == 2 {
            let s = str_off + st_name;
            let e = b[s..].iter().position(|&c| c == 0).map_or(s, |n| s + n);
            if b[s..e] == *name.as_bytes() {
                return Some(st_value);
            }
        }
        p += 24;
    }
    None
}

/// A block reaches the block its code runs into without a branch, and no
/// branch lands on a branch: an `if` / `else` whose arms rejoin, an `if`
/// with an empty arm and a `do` left by `break`, decoded on both ELF
/// targets at `-O0` and `-O`. The instructions are decoded: a zero-distance
/// x86-64 `jmp` is `eb 00` once relaxed, not `e9 00 00 00 00`.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn jmp_to_next_block_falls_through() {
    use super::perf_codegen::{
        a64_at, a64_branches_land_on_code, x64_at, x64_branches_land_on_code,
    };
    let src = "int rejoin(int x) { int r; if (x > 0) { r = 1; } else { r = 2; } return r + x; }\n\
               int empty_arm(int x) { if (x) { } else { } return x; }\n\
               int left_by_break(int x) { do { if (x) break; x += 3; } while (0); return x; }\n";
    for &optimize in super::optimization_levels() {
        for name in ["rejoin", "empty_arm", "left_by_break"] {
            let ws = a64_at(src, name, optimize);
            assert!(
                a64_branches_land_on_code(&ws),
                "aarch64 {name} (-O {optimize}): {ws:08x?}"
            );
            let insns = x64_at(src, name, optimize);
            assert!(
                x64_branches_land_on_code(&insns),
                "x86-64 {name} (-O {optimize}): {insns:x?}"
            );
        }
    }
}

/// Switch lowering: a dense case set (>= 8 cases, span < 2 * cases)
/// dispatches through `Terminator::JumpTable` behind an unsigned
/// bounds check to default; a hole's table slot routes to default.
/// A small or sparse set keeps the balanced compare tree.
#[test]
fn dense_switch_lowers_to_jump_table_sparse_keeps_tree() {
    use crate::Target;
    use crate::badc_codegen::ir::{FunctionSsa, Terminator};
    let program = super::compile_str_bare(
        "int dense8(int x) { switch (x) { \
             case 3: return 1; case 4: return 2; case 5: return 3; \
             case 6: return 4; case 8: return 5; case 9: return 6; \
             case 10: return 7; case 11: return 8; default: return 0; } } \
         int dense7(int x) { switch (x) { \
             case 0: return 1; case 1: return 2; case 2: return 3; \
             case 3: return 4; case 4: return 5; case 5: return 6; \
             case 6: return 7; default: return 0; } } \
         int half8(int x) { switch (x) { \
             case 0: return 1; case 2: return 2; case 4: return 3; \
             case 6: return 4; case 8: return 5; case 10: return 6; \
             case 12: return 7; case 14: return 8; default: return 0; } } \
         int sparse8(int x) { switch (x) { \
             case 0: return 1; case 3: return 2; case 6: return 3; \
             case 9: return 4; case 12: return 5; case 15: return 6; \
             case 18: return 7; case 21: return 8; default: return 0; } } \
         int main(void) { return dense8(3) + dense7(0) + half8(0) + sparse8(0); }",
    );
    let funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, Target::host(), false, true)
            .expect("produce_ssa_funcs");
    let table_of = |name: &str| -> Option<(u32, u32)> {
        let f: &FunctionSsa = funcs.iter().find(|f| f.name == name).unwrap();
        f.blocks.iter().enumerate().find_map(|(b, blk)| {
            if let Terminator::JumpTable { table, .. } = blk.terminator {
                Some((b as u32, table))
            } else {
                None
            }
        })
    };
    // dense8: cases 3..11 with a hole at 7 -> a 9-entry table whose
    // hole slot names the same block the bounds check defaults to.
    let (dispatch, table) = table_of("dense8").expect("dense8 uses a jump table");
    let dense8: &FunctionSsa = funcs.iter().find(|f| f.name == "dense8").unwrap();
    assert_eq!(dense8.jump_tables[table as usize].len(), 9);
    let deflt = dense8
        .blocks
        .iter()
        .find_map(|blk| match blk.terminator {
            Terminator::Bz {
                target,
                fall_through,
                ..
            } if fall_through == dispatch => Some(target),
            _ => None,
        })
        .expect("bounds check branches to default ahead of the table");
    assert_eq!(dense8.jump_tables[table as usize][4], deflt);
    // half8: span 14 with 8 cases passes the 50% density gate.
    assert!(table_of("half8").is_some(), "half-dense set uses a table");
    // dense7 is below the case minimum; sparse8 fails the density gate.
    assert!(table_of("dense7").is_none(), "7 cases keep the tree");
    assert!(table_of("sparse8").is_none(), "sparse set keeps the tree");
}

/// Stacked case labels, and a label whose statement is an empty compound,
/// take the block of the label before them: the table names one block per arm.
#[test]
fn stacked_case_labels_share_one_jump_table_target() {
    use crate::Target;
    use crate::badc_codegen::ir::Terminator;
    let program = super::compile_str_bare(
        "int arms(int x) { switch (x) { \
             case 0: case 1: return 1; \
             case 2: case 3: return 2; \
             case 4: case 5: return 3; \
             case 6: {} case 7: return 4; \
             default: return 0; } } \
         int main(void) { return arms(3); }",
    );
    let funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, Target::host(), false, true)
            .expect("produce_ssa_funcs");
    let f = funcs.iter().find(|f| f.name == "arms").unwrap();
    let table = f
        .blocks
        .iter()
        .find_map(|blk| match blk.terminator {
            Terminator::JumpTable { table, .. } => Some(table),
            _ => None,
        })
        .expect("arms uses a jump table");
    let entries = &f.jump_tables[table as usize];
    let mut targets = entries.clone();
    targets.sort_unstable();
    targets.dedup();
    assert_eq!(entries.len(), 8);
    assert_eq!(targets.len(), 4, "one target per arm: {entries:?}");
}

/// C99 6.3.1.8 + 6.5p5: the post-binop sign-narrow that renormalizes an
/// `int` result is built as `Inst::Extend { kind: I32 }`, which the
/// aarch64 emit lowers to `SXTW Xd, Wn` (`SBFM Xd, Xn, #0, #31`) and the
/// x86_64 emit to `movsxd r64, r32`. The product is returned as `long`,
/// which observes its upper bits, so the extension is kept. Verify the
/// encoded byte sequence shows up and the pre-canonicalization shift
/// pair (a `movz xN, #32` feeding an `lsl`) does not.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn sxtw_fold_collapses_int_mul_sign_narrow() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    let program = super::compile_str(
        "long product(int a, int b) { return a * b; } int main() { return (int)product(7, 6); }",
    );
    let bytes_arm =
        emit_native_with_options(&program, Target::MacOSAarch64, NativeOptions::default())
            .expect("emit_native MacOSAarch64");
    // SXTW (SBFM with immr=0, imms=31) carries the fixed high bytes
    // 0x40 0x93 regardless of the rd / rn register fields. Scan for
    // that opcode signature so the assertion stays reg-agnostic.
    let any_sxtw = bytes_arm.windows(4).any(|w| w[2] == 0x40 && w[3] == 0x93);
    assert!(
        any_sxtw,
        "expected an SXTW byte pattern in aarch64 image (the sign-narrow Shl/Shr pair did not fold)",
    );
    // Pre-fold: the lsl #32 / asr #32 pair was materialized through a
    // `movz xN, #32` before the lsl. `#32` lives in bits 21..5 of the
    // movz word, so the encoded value 32 produces high bytes 0x80 0xd2
    // regardless of which N gets picked. Their absence confirms the
    // fold removed the shift pair.
    let any_movz_32 = bytes_arm
        .windows(4)
        .any(|w| w[2] == 0x80 && w[3] == 0xd2 && w[1] == 0x04);
    assert!(
        !any_movz_32,
        "expected the pre-fold `movz xN, #32` pattern to be absent post-fold",
    );

    let bytes_x64 = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("emit_native LinuxX64");
    // movsxd r, r: REX.W prefix (0x48..0x4f with W=1), opcode 0x63,
    // ModR/M with mod=11 (register direct). Scan for that shape so
    // the test does not depend on which register the allocator picks.
    let any_movsxd_r_r = bytes_x64.windows(3).any(|w| {
        let rex = w[0];
        (rex & 0xf0) == 0x40 && (rex & 0x08) != 0 && w[1] == 0x63 && (w[2] & 0xc0) == 0xc0
    });
    assert!(
        any_movsxd_r_r,
        "expected a `movslq` reg/reg byte pattern in x86_64 image",
    );
}

/// C99 6.6 constant-expression evaluation: both-IntLit operands
/// fold to a single SSA `Imm`. The walker's `Expr::Binary` arm
/// detects this and emits no binop at all. Run via the in-process
/// JIT so the fold is verified end-to-end.
#[test]
fn constant_fold_evaluates_binops_at_translation_time() {
    use crate::{Compiler, jit_run};
    // Each return value exercises one folded shape. The compile
    // succeeds only if the fold produces a valid `Imm`; the JIT
    // exit code confirms the value is correct.
    let src = "
        int add(void)   { return 7 + 3; }
        int sub(void)   { return 100 - 42; }
        int mul(void)   { return 4 * 6; }
        int and_op(void){ return 0xff & 0x0f; }
        int or_op(void) { return 0x10 | 0x01; }
        int xor_op(void){ return 0xff ^ 0x0f; }
        int shl(void)   { return 1 << 8; }
        int shr(void)   { return 0x100 >> 4; }
        int eq_lt(void) { return 5 < 9; }
        int main(void) {
            if (add()    != 10)   return 1;
            if (sub()    != 58)   return 2;
            if (mul()    != 24)   return 3;
            if (and_op() != 0x0f) return 4;
            if (or_op()  != 0x11) return 5;
            if (xor_op() != 0xf0) return 6;
            if (shl()    != 256)  return 7;
            if (shr()    != 0x10) return 8;
            if (eq_lt()  != 1)    return 9;
            return 0;
        }
    ";
    let program = Compiler::new(src.into())
        .compile()
        .expect("constant-fold fixture compiles");
    let exit = jit_run(&program, &["constant_fold".to_string()])
        .expect("constant-fold fixture runs under JIT");
    assert_eq!(
        exit, 0,
        "constant-fold values must match standard arithmetic"
    );
}

/// Algebraic peepholes inside `SsaBuilder::binop_imm`: identity
/// rhs values (`Add/Sub/Or/Xor/Shift` with 0, `Mul` with 1,
/// `And` with -1) return the lhs unchanged; zero-collapse rhs
/// values (`Mul/And` with 0) produce `Imm(0)`. The compiler
/// always reaches these through `binop_imm` so each shape lands
/// in the SSA stream as either the lhs or a single Imm, and
/// the JIT exit confirms the value matches standard arithmetic.
#[test]
fn ssa_build_binop_imm_identity_and_zero_collapse() {
    use crate::{Compiler, jit_run};
    let src = "
        int identity_add(int x) { return x + 0; }
        int identity_sub(int x) { return x - 0; }
        int identity_or(int x)  { return x | 0; }
        int identity_xor(int x) { return x ^ 0; }
        int identity_shl(int x) { return x << 0; }
        int identity_shr(int x) { return x >> 0; }
        int identity_mul(int x) { return x * 1; }
        int identity_and(int x) { return x & -1; }
        int collapse_mul(int x) { return x * 0; }
        int collapse_and(int x) { return x & 0; }
        int main(void) {
            if (identity_add(42)  != 42) return 1;
            if (identity_sub(42)  != 42) return 2;
            if (identity_or(42)   != 42) return 3;
            if (identity_xor(42)  != 42) return 4;
            if (identity_shl(42)  != 42) return 5;
            if (identity_shr(42)  != 42) return 6;
            if (identity_mul(42)  != 42) return 7;
            if (identity_and(42)  != 42) return 8;
            if (collapse_mul(42)  != 0)  return 9;
            if (collapse_and(42)  != 0)  return 10;
            return 0;
        }
    ";
    let program = Compiler::new(src.into())
        .compile()
        .expect("identity/collapse fixture compiles");
    let exit = jit_run(&program, &["identity_collapse".to_string()])
        .expect("identity/collapse fixture runs under JIT");
    assert_eq!(
        exit, 0,
        "binop_imm identity / zero-collapse folds must preserve C99 semantics"
    );
}

/// A non-variadic callee whose every register-passed parameter is
/// `Inst::ParamRef`-seeded, has no address taken, and whose c5
/// cdecl slots have no surviving `LoadLocal` or `StoreLocal` with
/// consumers compiles with `frame.param_cells_bytes == 0`, so the
/// prologue stores no parameter home and the frame reserves no cell.
/// The structural marker -- the frame record as the entry's first
/// instruction -- locks the elision in. A regression that brings the
/// homes back gets caught here before it reaches the perf workloads.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn native_eligible_callee_skips_param_spill_in_prologue() {
    use crate::{Compiler, NativeOptions, Target, emit_native_with_options};
    // `fib` reads `n` four times after mem2reg promotion; with the
    // `ParamRef` seed plus the prologue helper the slot drops out.
    let src = "
        static long fib(int n) {
            if (n < 2) return (long)n;
            return fib(n - 1) + fib(n - 2);
        }
        int main(int argc, char **argv) { (void)argv; return (int)fib(argc); }
    ";
    let program = Compiler::new(crate::c5::tests::with_prelude(src))
        .compile()
        .expect("compile");
    let bytes = emit_native_with_options(
        &program,
        Target::MacOSAarch64,
        NativeOptions::new().with_optimize(),
    )
    .expect("emit_native");
    // The elided shape needs no frame at all past the record, so the
    // entry is `stp x29, x30, [sp, -0x10]!` (encoded as
    // `0xa9_bf_7b_fd`); a reserved cell region would put a `sub sp`
    // behind it. Scan the .text section's bytes for the stp at some
    // 4-byte-aligned offset; absence is the regression marker.
    let stp_word: [u8; 4] = 0xa9_bf_7b_fd_u32.to_le_bytes();
    let found = bytes.windows(4).any(|w| w == stp_word);
    assert!(
        found,
        "expected the Native-elided prologue's `stp x29, x30, [sp, -16]!` byte word \
         (0xa9bf7bfd) to appear in the emitted .text; if absent, the elision \
         regressed and every fully-Native callee paid a parameter home"
    );
}

/// A function whose only user-local has every store killed by
/// mem2reg's write-only-slot pass and uses no callee-saved
/// registers should have its frame allocation skipped: no `sub sp`
/// for the local, no x19 reservation, no `add sp` in the epilogue.
/// Verified by inspecting the byte stream for the `sub sp, sp, #16`
/// and `sub sp, sp, #32` words that the prior frame layout emitted
/// for this shape.
///
/// Without this elision, `int foo(void) { int a = 1; a = 2; return
/// 1; }` lowered with -O paid eight extra bytes of frame plus the
/// matching `sub sp` / `add sp` pair on every call. With this
/// commit the function lowers to `stp fp,lr; mov fp,sp; mov w0,1;
/// ldp fp,lr; ret` -- five instructions, twenty bytes.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn dead_local_only_function_skips_frame_sub_sp() {
    use crate::{Compiler, NativeOptions, Target, emit_native_with_options};
    let src = "
        static int foo(void) {
            int a = 1;
            a = 2;
            return 1;
        }
        int main(void) { return foo(); }
    ";
    let program = Compiler::new(crate::c5::tests::with_prelude(src))
        .compile()
        .expect("compile");
    // This asserts an exact frame-elision shape, which holds only with
    // the full register file; pin the allocator to the full pool so the
    // codegen_test pressure knobs (BADC_MAX_GPR / BADC_MAX_FPR) do not
    // perturb it.
    let bytes = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
        usize::MAX,
        usize::MAX,
        || {
            emit_native_with_options(
                &program,
                Target::MacOSAarch64,
                NativeOptions::new().with_optimize(),
            )
        },
    )
    .expect("emit_native");
    // Foo's fully-elided shape is exactly two consecutive words:
    //   movz x0, #1                   -> 0xd2800020
    //   ret                           -> 0xd65f03c0
    // The leaf-prologue elision plus the empty-frame elision means
    // foo has no stp / mov fp,sp / sub sp / ldp / add sp / any
    // saves. A regression that reinstates the stp prologue breaks
    // the two-word adjacency. Other functions in the binary (the
    // c5 runtime shims, the start stub) can legitimately emit
    // `movz x0, #1` followed by something else; this positive
    // pattern stays specific to foo because nothing else returns
    // 1 with zero prologue.
    let movz_x0_1 = 0xd2800020_u32.to_le_bytes();
    let ret_x30 = 0xd65f03c0_u32.to_le_bytes();
    let mut found = false;
    for w in bytes.windows(8) {
        if w[0..4] == movz_x0_1 && w[4..8] == ret_x30 {
            found = true;
            break;
        }
    }
    assert!(
        found,
        "expected foo's leaf+frame-elided two-word shape \
         (movz x0, #1; ret) consecutive in .text; the absence means \
         either the frame elision regressed (some `sub sp` or `stp` \
         word slipped in) or the leaf elision regressed (the standard \
         prologue's stp x29, x30 came back). foo should compile to \
         exactly two instructions under -O on AAPCS64"
    );
}

/// True when `needle` appears as a contiguous subslice of `hay`.
fn contains_bytes(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// x86_64 parallel-move cycle breaking uses `xchg`. A call that permutes
/// its caller's argument registers -- `other(b, a)` from `swap_call(a,
/// b)` -- forms a register cycle (rdi holds a but the call needs b there,
/// rsi the reverse). The argument marshaller resolves it with a single
/// `xchg rdi, rsi` (REX.W 87, bytes 48 87) rather than a three-move
/// shuffle through a scratch register.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_arg_permutation_cycle_uses_xchg() {
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_target(
        "int other(int a, int b); \
         int swap_call(int a, int b) { return other(b, a); } \
         int main(void) { return swap_call(1, 2); }"
            .to_string(),
        Target::LinuxX64,
    )
    .compile()
    .expect("compile");
    let obj = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
        usize::MAX,
        usize::MAX,
        || {
            emit_native_with_options(
                &program,
                Target::LinuxX64,
                NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    ..NativeOptions::new().with_optimize()
                },
            )
        },
    )
    .expect("emit relocatable");
    let text = elf64_section(&obj, ".text").expect(".text");
    let entry = elf_func_value(&obj, "swap_call").expect("swap_call symbol") as usize;
    let end = (entry + 96).min(text.len());
    assert!(
        contains_bytes(&text[entry..end], &[0x48, 0x87]),
        "swap_call must break the rdi<->rsi argument cycle with `xchg` (REX.W 87 = 48 87); \
         bytes={:02x?}",
        &text[entry..end]
    );
}

/// x86_64 leaf-frame elision. A spill-free function that calls nothing
/// and needs no callee-saved register must emit no prologue: no `push
/// %rbp`, no `sub %rsp`, and no save of a scratch register. The emit
/// reserves r10 / r11 as its fixed scratch pair; both are caller-saved,
/// so a body that only uses scratch touches no callee-saved register and
/// `gpr_used` stays empty, letting `is_full_leaf` fire. (Before, the
/// secondary scratch was the callee-saved r13, saved unconditionally,
/// which forced a frame on every function and elided none.) The body
/// adds three arguments, so it exercises the `Binop` path that the old
/// over-broad save predicate always flagged.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_spillfree_leaf_elides_frame_and_scratch_save() {
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_target(
        "long leaf_add(long a, long b, long c) { return a + b + c; } \
         int main(void) { return (int)leaf_add(1, 2, 3); }"
            .to_string(),
        Target::LinuxX64,
    )
    .compile()
    .expect("compile");
    // Pin the full register file so the codegen_test pressure knobs do
    // not spill the body and reintroduce a frame.
    let obj = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
        usize::MAX,
        usize::MAX,
        || {
            emit_native_with_options(
                &program,
                Target::LinuxX64,
                NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    ..NativeOptions::new().with_optimize()
                },
            )
        },
    )
    .expect("emit relocatable");
    let text = elf64_section(&obj, ".text").expect(".text");
    let entry = elf_func_value(&obj, "leaf_add").expect("leaf_add symbol") as usize;
    // A frame prologue opens with `push %rbp` (0x55). A frameless leaf
    // starts straight into the address arithmetic (lea / mov / add).
    assert_ne!(
        text[entry],
        0x55,
        "leaf_add must not push %rbp: a spill-free, call-free leaf elides its frame. \
         text[entry..]={:02x?}",
        &text[entry..(entry + 16).min(text.len())]
    );
    // It must also not save r13 (`push %r13` = 41 55): an ordinary
    // callee-saved allocation target, saved only when it holds a value,
    // and this leaf holds none there. The whole function pushes nothing.
    let size = elf_func_symbols(&obj)
        .into_iter()
        .find(|(n, _)| n == "leaf_add")
        .expect("leaf_add size")
        .1 as usize;
    let body = &text[entry..entry + size];
    assert!(
        !contains_bytes(body, &[0x41, 0x55]),
        "leaf_add must not save r13; the scratch pair is the caller-saved r10/r11: {body:02x?}"
    );
    assert_eq!(body.last(), Some(&0xc3), "{body:02x?}");
    assert!(
        !body.iter().any(|b| matches!(b, 0x50..=0x57)),
        "a frameless leaf pushes nothing: {body:02x?}"
    );
}

/// Microsoft ARM64 calling convention: a c5-internal variadic call on
/// Windows-on-ARM64 follows the host variadic ABI rather than the c5
/// cdecl 16-byte stack push. The callee spills all eight integer
/// argument registers x0..x7 into a 64-byte gr-save area above the
/// saved fp/lr, the named parameters and the variadic tail share an
/// 8-byte cell stride, and `va_arg` walks that stride. This locks the
/// byte-level signatures on the macOS host (which emits but cannot run
/// the PE) so a regression that reverts the call site to the 16-byte
/// push, drops the x7 spill, or restores the 16-byte `va_arg` stride is
/// caught without a Windows box.
#[cfg(badc_aarch64)]
#[test]
fn c5_internal_variadic_lowers_to_win_arm64_host_abi() {
    use crate::{Compiler, NativeOptions, Target};
    let src = r#"
        #include <stdarg.h>
        int vsum(int count, ...) {
            va_list ap;
            int total;
            int i;
            total = 0;
            va_start(ap, count);
            for (i = 0; i < count; i = i + 1)
                total = total + va_arg(ap, int);
            va_end(ap);
            return total;
        }
        int main(void) { return vsum(3, 10, 20, 30); }
    "#;
    let program = Compiler::with_target(super::with_prelude(src), Target::WindowsAarch64)
        .compile()
        .expect("compile");
    // Byte-exact assertions hold only with the full register file; pin
    // the allocator to the full pool so the codegen_test pressure knobs
    // (BADC_MAX_GPR / BADC_MAX_FPR) do not perturb the encoding.
    let bytes = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
        usize::MAX,
        usize::MAX,
        || {
            crate::badc_backend::object::emit_native_single_tu_for_test(
                &program,
                Target::WindowsAarch64,
                NativeOptions::default(),
            )
            .expect("emit_native windows-arm64")
        },
    );

    // Callee gr-save spill of x7: `str x7, [sp, #0x38]` (the eighth and
    // last 8-byte slot of the 64-byte gr-save area). A non-variadic
    // callee spills only its named parameters, so x7 is spilled here
    // only because the variadic callee homes the whole x0..x7 bank.
    // Encoding f9001fe7 (little-endian e7 1f 00 f9).
    let str_x7_sp_0x38 = 0xf9001fe7u32.to_le_bytes();
    assert!(
        contains_bytes(&bytes, &str_x7_sp_0x38),
        "win-arm64 variadic callee must spill x7 into the gr-save slot [sp+0x38]"
    );

    // va_start / va_arg advance the cursor by 8 (the Microsoft ARM64
    // va_list stride), not 16. The advance is `add x16, x17, #0x8`
    // (91002230); the Linux aarch64 c5 cdecl path would emit
    // `add x16, x17, #0x10` (91004230). Assert the 8-byte-stride form is
    // present and the 16-byte-stride form is absent for this shape.
    let add_stride8 = 0x91002230u32.to_le_bytes();
    let add_stride16 = 0x91004230u32.to_le_bytes();
    assert!(
        contains_bytes(&bytes, &add_stride8),
        "win-arm64 va_arg / va_start must advance the cursor by 8"
    );
    assert!(
        !contains_bytes(&bytes, &add_stride16),
        "win-arm64 must not emit the 16-byte c5 cdecl va_list stride for this function"
    );
}

/// A program defining its own `__c5_entry` links freestanding: the
/// embedded runtime is not linked (no `__c5_exit` / `environ`), the
/// image entry is `__c5_entry`, and the default `main` need not exist.
#[test]
fn user_defined_c5_entry_links_freestanding() {
    use crate::{CompileOptions, Compiler, NativeOptions};
    let target = super::test_elf_target();
    let src = "\
        #pragma dylib(libc, \"libc.so.6\")\n\
        #pragma binding(libc::exit, \"exit\")\n\
        extern void exit(int);\n\
        void __c5_entry(void *sp, long off) { (void)sp; (void)off; exit(0); }\n";
    let program = Compiler::with_options(
        src.to_string(),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    // Links without a `main` and without the embedded runtime.
    let bytes = super::link_freestanding(&program, target, NativeOptions::default())
        .expect("freestanding link must not require `main`");
    let has = |needle: &str| bytes.windows(needle.len()).any(|w| w == needle.as_bytes());
    assert!(
        !has("__c5_exit"),
        "freestanding image must not pull in the runtime __c5_exit"
    );
    assert!(
        !has("environ"),
        "freestanding image must not pull in the runtime environ"
    );
}

/// The PE entry stub direct-calls `__c5_entry`, which a bare single-TU
/// image has no runtime to supply. The resulting failure is a problem
/// with the link inputs, so it must be reported in the `error: <message>`
/// form every diagnostic reader keys on rather than as a bare sentence a
/// log scraper cannot find.
#[cfg(badc_x86_64)]
#[test]
fn pe_entry_stub_without_runtime_reports_a_link_error() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    let program = super::compile_str_bare("int main(void) { return 0; }");
    let err = emit_native_with_options(&program, Target::WindowsX64, NativeOptions::default())
        .expect_err("a PE image with no linked runtime has no `__c5_entry` to call");
    let msg = format!("{err}");
    assert!(
        msg.starts_with("error: ") && msg.contains("__c5_entry"),
        "the missing-runtime failure is not a well-formed diagnostic: {msg:?}"
    );
}

/// C11 7.17.7.2 + Intel SDM Vol.2: `atomic_fetch_add` must lower to a
/// genuine `LOCK XADD`, not a plain load-op-store. Confirm the emitted
/// x86_64 image carries the `F0` LOCK prefix immediately followed by
/// the XADD opcode `0F C1` (the 64-bit add form).
#[cfg(badc_x86_64)]
#[test]
fn atomic_fetch_add_emits_lock_xadd_x86_64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    let program = super::compile_str_bare(
        "#include <stdatomic.h>\n\
         long f(long *p){ return atomic_fetch_add((_Atomic long *)p, 1); } \
         int main(){ long x = 0; return (int)f(&x); }",
    );
    let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("emit LinuxX64");
    let found = bytes
        .windows(4)
        .any(|w| w == [0xF0, 0x48, 0x0F, 0xC1] || (w[0] == 0xF0 && w[2] == 0x0F && w[3] == 0xC1));
    assert!(
        found,
        "expected a `LOCK XADD` (F0 .. 0F C1) byte sequence in the x86_64 image",
    );
}

/// C11 7.17.7.4 + Intel SDM Vol.2: `atomic_compare_exchange_strong`
/// must lower to a `LOCK CMPXCHG`. Confirm the emitted x86_64 image
/// carries the CMPXCHG opcode `0F B1`.
#[cfg(badc_x86_64)]
#[test]
fn atomic_compare_exchange_emits_cmpxchg_x86_64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    let program = super::compile_str_bare(
        "#include <stdatomic.h>\n\
         int f(int *p, int *e, int d){ \
             return atomic_compare_exchange_strong((_Atomic int *)p, e, d); } \
         int main(){ int x = 0, e = 0; return f(&x, &e, 1); }",
    );
    let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("emit LinuxX64");
    let found = bytes.windows(2).any(|w| w == [0x0F, 0xB1]);
    assert!(
        found,
        "expected a `CMPXCHG` (0F B1) byte sequence in the x86_64 image",
    );
}

/// Every atomic form on a 16-byte object lowers through the paired
/// compare-exchange: `LOCK CMPXCHG16B` on x86-64 and `CASP` on aarch64,
/// never two 8-byte accesses, which would tear. The runtime behavior is
/// `atomic_int128_operations.c`.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn atomic128_lowers_to_the_paired_compare_exchange() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    let bodies = [
        "return __atomic_compare_exchange_n(p, e, n, 0, 5, 5);",
        "__atomic_store_n(p, n, 5); return 0;",
        "return (int)__atomic_load_n(p, 5);",
        "return (int)__atomic_fetch_add(p, n, 5);",
        "__atomic_load(p, e, 5); return 0;",
        "__atomic_store(p, e, 5); return 0;",
    ];
    for body in bodies {
        let src = alloc::format!(
            "int f(unsigned __int128 *p, unsigned __int128 *e, unsigned __int128 n){{ {body} }} \
             int main(){{ return 0; }}"
        );
        let program = super::compile_str_bare(&src);
        let x64 = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
            .expect("x86-64");
        // `F0 REX.W 0F C7` with the /1 operand.
        assert!(
            x64.windows(5).any(|w| w[0] == 0xF0
                && w[1] & 0xF8 == 0x48
                && w[2..4] == [0x0F, 0xC7]
                && (w[4] >> 3) & 7 == 1),
            "`{body}`: no CMPXCHG16B"
        );
        let a64 =
            emit_native_with_options(&program, Target::LinuxAarch64, NativeOptions::default())
                .expect("aarch64");
        assert!(
            a64.chunks(4).any(
                |w| u32::from_le_bytes(w.try_into().unwrap_or([0; 4])) & 0xFFA0_7C00 == 0x4820_7C00
            ),
            "`{body}`: no CASP"
        );
    }
}

/// The type-specific checked-arithmetic builtins name their operand and
/// result type, so the result pointer's pointee must be that type; the
/// generic three take any integer type.
#[test]
fn typed_overflow_builtins_check_their_result_pointer() {
    crate::Compiler::new(
        "int main(void) { int s; unsigned long ul; long long sll;          return __builtin_sadd_overflow(1, 2, &s)              + __builtin_uaddl_overflow(1UL, 2UL, &ul)              + __builtin_smulll_overflow(1LL, 2LL, &sll); }"
            .to_string(),
    )
    .compile()
    .expect("the type-specific overflow builtins must compile over their own types");
    let Err(err) = crate::Compiler::new(
        "int main(void) { long long x; return __builtin_sadd_overflow(1, 2, &x); }".to_string(),
    )
    .compile() else {
        panic!("a mismatched result pointer must be rejected");
    };
    let msg = format!("{err:?}");
    assert!(
        msg.contains("must be `int *`"),
        "names the required pointee type: {msg}"
    );
    let Err(err) = crate::Compiler::new(
        "int main(void) { int x; return __builtin_uadd_overflow(1u, 2u, &x); }".to_string(),
    )
    .compile() else {
        panic!("a signedness mismatch must be rejected");
    };
    assert!(
        format!("{err:?}").contains("must be `unsigned int *`"),
        "names the required pointee type: {err:?}"
    );
}

/// `__builtin_*_overflow` with a 128-bit operand or result lowers over
/// the two halves on every target: the walk must produce the wrapped
/// value and the flag inline, with no call to a runtime helper. The
/// values are checked against gcc / clang by
/// `int128_overflow_builtin.c`.
#[test]
fn builtin_overflow_on_128bit_operand_lowers_inline() {
    use crate::{NativeOptions, emit_native_with_options};
    let program = super::compile_str_bare(
        "int f(unsigned __int128 a, unsigned __int128 b, unsigned __int128 *r){ \
             return __builtin_add_overflow(a, b, r); } \
         int g(__int128 a, long long b, int *r){ \
             return __builtin_mul_overflow(a, b, r); } \
         int main(){ return 0; }",
    );
    for &target in super::ELF_TARGETS {
        emit_native_with_options(&program, target, NativeOptions::default())
            .expect("128-bit __builtin_*_overflow must lower");
    }
}

/// An x86 `x` (xmm) inline-asm operand is a vector or a `float` /
/// `double` in the low lane; one of another type, such as `int`, is rejected
/// at parse rather than moved at a width its storage does not have.
#[cfg(feature = "inline-asm")]
#[test]
fn x_inline_asm_operand_is_a_vector_or_a_floating_scalar() {
    use crate::{Compiler, Target};
    let compile = |src: &str| Compiler::with_target(src.to_string(), Target::LinuxX64).compile();
    compile(
        "double f(double a){ double r; __asm__(\"movsd %1, %0\" : \"=x\"(r) : \"x\"(a)); \
             return r; } int main(void){ return (int) f(1.0); }",
    )
    .expect("a double `x` operand");
    let err = compile(
        "int f(int a){ int r; __asm__(\"movd %1, %0\" : \"=x\"(r) : \"x\"(a)); \
             return r; } int main(void){ return f(1); }",
    )
    .expect_err("an int `x` operand");
    assert!(
        err.to_string().contains(
            "an `x` operand is a vector of 16, 32, or 64 bytes, a `float`, or a `double`"
        ),
        "{err}"
    );
}

/// `__int128` <-> scalar conversions run correctly. An integer initializer,
/// cast, or assignment to `__int128` widens into the 16-byte object (low
/// half = value, high half = sign); a cast to a narrower integer loads the
/// low bytes. Before, the initializer copied 16 bytes from the scalar
/// treated as an address (fault), the narrowing cast returned the object's
/// address instead of its value, and the assignment was rejected at parse.
#[test]
fn int128_scalar_conversions_run_correctly() {
    use crate::jit_run;
    let program = super::compile_str_bare(
        "typedef unsigned __int128 u128; typedef signed __int128 s128;\n\
         typedef union { u128 v; unsigned long long h[2]; } U;\n\
         typedef union { s128 v; unsigned long long h[2]; } S;\n\
         static int uok(u128 x, unsigned long long hi, unsigned long long lo){ U u; u.v=x; return u.h[0]==lo&&u.h[1]==hi; }\n\
         static int sok(s128 x, unsigned long long hi, unsigned long long lo){ S u; u.v=x; return u.h[0]==lo&&u.h[1]==hi; }\n\
         int main(void){\n\
           int n=-5; s128 a=n; if(!sok(a,0xFFFFFFFFFFFFFFFFull,0xFFFFFFFFFFFFFFFBull))return 1;\n\
           unsigned un=5u; u128 b=un; if(!uok(b,0,5))return 2;\n\
           u128 c=(u128)0xABCDu; if(!uok(c,0,0xABCD))return 3;\n\
           U g; g.h[0]=0xDEADBEEFull; g.h[1]=0x1111ull;\n\
           if((unsigned long long)g.v!=0xDEADBEEFull)return 4;\n\
           if((unsigned)g.v!=0xDEADBEEFu)return 5;\n\
           u128 d; unsigned e=9u; d=e; if(!uok(d,0,9))return 6;\n\
           s128 h; int m=-3; h=m; if(!sok(h,0xFFFFFFFFFFFFFFFFull,0xFFFFFFFFFFFFFFFDull))return 7;\n\
           return 0; }",
    );
    let exit = jit_run(&program, &["int128_conv".to_string()])
        .expect("int128 conversion fixture runs under JIT");
    assert_eq!(
        exit, 0,
        "int128 scalar conversion produced a wrong value or fault: exit {exit}",
    );
}

/// C99 6.3.1.2: an `__int128` converted to `_Bool` is 0 only when the
/// whole value is: the conversion ORs both loaded halves ahead of the
/// test, in a cast, a `return`, an argument and a bit-field store.
#[test]
fn an_int128_converts_to_bool_by_testing_both_halves() {
    use crate::badc_codegen::ir::{BinOp, Inst};
    use crate::{CompileOptions, Compiler, Target};
    const SRC: &str = "struct S { _Bool f : 1; };\n\
        _Bool cast(__int128 *p) { return (_Bool)*p; }\n\
        _Bool ret(__int128 *p) { return *p; }\n\
        static int take(_Bool b) { return b; }\n\
        int arg(__int128 *p) { return take(*p); }\n\
        void field(struct S *s, __int128 *p) { s->f = *p; }\n";
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(SRC.to_string(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        for name in ["cast", "ret", "arg", "field"] {
            let f = funcs.iter().find(|f| f.name == name).expect(name);
            let is_load = |v: u32| matches!(f.insts[v as usize], Inst::Load { .. });
            let halves = f.insts.iter().any(
                |i| matches!(i, Inst::Binop { op: BinOp::Or, lhs, rhs } if is_load(*lhs) && is_load(*rhs)),
            );
            assert!(halves, "{target:?} {name}: {:?}", f.insts);
        }
    }
}

/// C99 6.5.2.1, 6.5.6p8, 6.5.7p3 and 6.7.5.2p5: an `__int128` subscript,
/// pointer offset, shift count of a narrower operand and array dimension
/// take the operand's value, its low half: no 128-bit product or shift is
/// formed in a temporary whose address would stand in for the value.
#[test]
fn an_int128_offset_count_or_dimension_takes_its_low_half() {
    use crate::badc_codegen::ir::{BinOp, Inst};
    use crate::{CompileOptions, Compiler, Target};
    const SRC: &str = "int sub(int *p, __int128 i) { return p[i]; }\n\
        int rsub(int *p, __int128 i) { return i[p]; }\n\
        int add(int *p, __int128 i) { return *(i + p); }\n\
        int *step(int *p, __int128 i) { p -= i; return p; }\n\
        int shl(int v, __int128 n) { return v << n; }\n\
        int shl_assign(int v, __int128 n) { v <<= n; return v; }\n\
        int vla(__int128 n) { int a[n]; a[0] = 1; return a[0] + (int)sizeof a; }\n";
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(SRC.to_string(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let find = |name: &str| funcs.iter().find(|f| f.name == name).expect(name);
        for name in ["sub", "rsub", "add", "step", "shl", "shl_assign"] {
            let f = find(name);
            let stores = f.insts.iter().any(|i| matches!(i, Inst::Store { .. }));
            assert!(!stores, "{target:?} {name}: {:?}", f.insts);
        }
        let f = find("vla");
        let scaled_low_half = f.insts.iter().any(|i| {
            matches!(i, Inst::BinopI { op: BinOp::Mul | BinOp::Shl, lhs, .. }
                if matches!(f.insts[*lhs as usize], Inst::Load { .. }))
        });
        assert!(scaled_low_half, "{target:?} vla: {:?}", f.insts);
    }
}

/// C99 6.8.4.2p5: a `switch` on an `__int128` compares the labels with
/// all 128 bits. The dispatcher tests the loaded high half of the value
/// against each label's -- 0 for 3, -1 for -2, 1 for 2^64 -- before it
/// searches the low half.
#[test]
fn a_switch_on_an_int128_tests_the_high_half() {
    use crate::badc_codegen::ir::{BinOp, Inst};
    use crate::{CompileOptions, Compiler, Target};
    const SRC: &str = "int sw(__int128 x) { switch (x) { case 3: return 30; \
        case -2: return -20; case (__int128)1 << 64: return 64; default: return 99; } }\n";
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(SRC.to_string(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let f = funcs.iter().find(|f| f.name == "sw").expect("sw");
        for high in [0i64, -1, 1] {
            let tested = f.insts.iter().any(|i| {
                matches!(i, Inst::BinopI { op: BinOp::Eq, lhs, rhs_imm }
                    if *rhs_imm == high && matches!(f.insts[*lhs as usize], Inst::Load { .. }))
            });
            assert!(tested, "{target:?} high half {high}: {:?}", f.insts);
        }
    }
}

/// C11 7.17.7: an atomic builtin's value operand converts to the object's
/// type, and an intrinsic's integer operand -- `__builtin_alloca`'s size --
/// takes a floating or `__int128` value converted to an integer: the
/// operation sees the `__int128`'s loaded low half and the double's
/// truncation, not the temporary's address or the floating bits.
#[test]
fn a_builtin_operand_converts_to_the_type_the_builtin_takes() {
    use crate::badc_codegen::ir::{FpCastKind, Inst};
    use crate::{CompileOptions, Compiler, Target};
    const SRC: &str = "int add(int *p, __int128 v) { return __atomic_fetch_add(p, v, 5); }\n\
        void store(int *p, double d) { __atomic_store_n(p, d, 5); }\n\
        char *wide(__int128 n) { char *m = __builtin_alloca(n); m[0] = 0; return 0; }\n\
        char *fp(double d) { char *m = __builtin_alloca(d); m[0] = 0; return 0; }\n";
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(SRC.to_string(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let find = |name: &str| funcs.iter().find(|f| f.name == name).expect(name);
        let f = find("add");
        let low_half = f.insts.iter().any(|i| {
            matches!(i, Inst::AtomicRmw { value, .. }
                if matches!(f.insts[*value as usize], Inst::Load { .. } | Inst::Extend { .. }))
        });
        assert!(low_half, "{target:?} add: {:?}", f.insts);
        for name in ["store", "fp"] {
            let f = find(name);
            let truncated = f.insts.iter().any(|i| {
                matches!(
                    i,
                    Inst::FpCast {
                        kind: FpCastKind::FpToInt,
                        ..
                    }
                )
            });
            assert!(truncated, "{target:?} {name}: {:?}", f.insts);
        }
        let f = find("wide");
        let sized_by_value = f.insts.iter().any(|i| {
            matches!(i, Inst::Intrinsic { args, .. }
                if args.len() == 1 && matches!(f.insts[args[0] as usize], Inst::Load { .. }))
        });
        assert!(sized_by_value, "{target:?} wide: {:?}", f.insts);
    }
}

/// ARM ARM C6.2: the aarch64 atomic read-modify-write lowering is one LSE
/// instruction, for a seq_cst fetch-add the acquire-release `LDADDAL`.
/// Match it by the bits that do not depend on the registers:
/// `11_111000_1_1_1 Rs 0_000_00 Rn Rt`.
#[cfg(badc_aarch64)]
#[test]
fn atomic_rmw_emits_ldaddal_aarch64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    let program = super::compile_str_bare(
        "#include <stdatomic.h>\n\
         long f(long *p){ return atomic_fetch_add((_Atomic long *)p, 1); } \
         int main(){ long x = 0; return (int)f(&x); }",
    );
    let bytes = emit_native_with_options(&program, Target::MacOSAarch64, NativeOptions::default())
        .expect("emit MacOSAarch64");
    let any_ldaddal = bytes
        .windows(4)
        .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
        .any(|w| w & 0xFFE0_FC00 == 0xF8E0_0000);
    assert!(
        any_ldaddal,
        "expected an LDADDAL opcode word in the aarch64 image",
    );
}

/// The 128-bit atomic asm shape lowers to an LDAXP / STLXP exclusive-pair
/// loop. Match the opcode words by the fixed bits independent of the
/// register fields: LDAXP is `11001000_0111_1111_1_Rt2_Rn_Rt` and STLXP is
/// `11001000_001_Rs_1_Rt2_Rn_Rt`.
#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn atomic128_emits_ldaxp_stlxp_aarch64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    let program = super::compile_str_bare(
        "typedef struct { unsigned long long lo, hi; } u128;\n\
         void x(u128 *p, unsigned long long nl, unsigned long long nh,\n\
                unsigned long long *ol, unsigned long long *oh){\n\
           unsigned long long rl, rh; unsigned t;\n\
           __asm__(\"0: ldaxp %[oldl], %[oldh], %[mem]\\n\\t\"\n\
                   \"stlxp %w[tmp], %[newl], %[newh], %[mem]\\n\\t\"\n\
                   \"cbnz %w[tmp], 0b\"\n\
                   : [mem] \"+m\"(*p), [tmp] \"=&r\"(t), [oldl] \"=&r\"(rl), [oldh] \"=&r\"(rh)\n\
                   : [newl] \"r\"(nl), [newh] \"r\"(nh) : \"memory\");\n\
           *ol = rl; *oh = rh; }\n\
         int main(){ return 0; }",
    );
    let bytes = emit_native_with_options(&program, Target::MacOSAarch64, NativeOptions::default())
        .expect("emit MacOSAarch64");
    let words = || {
        bytes
            .windows(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
    };
    let any_ldaxp = words().any(|w| (w & 0xFFFF_8000) == 0xC87F_8000);
    let any_stlxp = words().any(|w| (w & 0xFFE0_8000) == 0xC820_8000);
    assert!(
        any_ldaxp,
        "expected an LDAXP opcode word in the aarch64 image"
    );
    assert!(
        any_stlxp,
        "expected an STLXP opcode word in the aarch64 image"
    );
}

/// The 128-bit atomic load / store shapes lower to plain LDP / STP and
/// exclusive-pair LDXP / STXP. LDXP / STXP are matched by their fixed bits
/// (bit 15, the acquire/release `o0`, is 0, distinguishing them from
/// LDAXP / STLXP); the plain LDP / STP by the zero-offset form over a base
/// other than sp, which the frame-save pairs (base sp) never use.
#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn atomic128_emits_ldp_stp_ldxp_stxp_aarch64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    let program = super::compile_str_bare(
        "typedef struct { unsigned long long lo, hi; } u128;\n\
         void ld(const u128 *p, unsigned long long *ol, unsigned long long *oh){\n\
           unsigned long long l, h;\n\
           __asm__(\"ldp %[l], %[h], %[mem]\"\n\
                   : [l] \"=r\"(l), [h] \"=r\"(h) : [mem] \"m\"(*p));\n\
           *ol = l; *oh = h; }\n\
         void st(u128 *p, unsigned long long l, unsigned long long h){\n\
           __asm__(\"stp %[l], %[h], %[mem]\"\n\
                   : [mem] \"=m\"(*p) : [l] \"r\"(l), [h] \"r\"(h)); }\n\
         void ldx(u128 *p, unsigned long long *ol, unsigned long long *oh){\n\
           unsigned long long l, h; unsigned t;\n\
           __asm__(\"0: ldxp %[l], %[h], %[mem]\\n\\t\"\n\
                   \"stxp %w[tmp], %[l], %[h], %[mem]\\n\\t\"\n\
                   \"cbnz %w[tmp], 0b\"\n\
                   : [mem] \"+m\"(*p), [tmp] \"=&r\"(t), [l] \"=&r\"(l), [h] \"=&r\"(h)\n\
                   :: \"memory\");\n\
           *ol = l; *oh = h; }\n\
         void stx(u128 *p, unsigned long long l, unsigned long long h){\n\
           unsigned long long a, b;\n\
           __asm__(\"0: ldxp %[t1], %[t2], %[mem]\\n\\t\"\n\
                   \"stxp %w[t1], %[l], %[h], %[mem]\\n\\t\"\n\
                   \"cbnz %w[t1], 0b\"\n\
                   : [mem] \"+m\"(*p), [t1] \"=&r\"(a), [t2] \"=&r\"(b)\n\
                   : [l] \"r\"(l), [h] \"r\"(h) : \"memory\"); }\n\
         int main(){ return 0; }",
    );
    let bytes = emit_native_with_options(&program, Target::MacOSAarch64, NativeOptions::default())
        .expect("emit MacOSAarch64");
    let words = || {
        bytes
            .windows(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
    };
    let any_ldxp = words().any(|w| (w & 0xFFFF_8000) == 0xC87F_0000);
    let any_stxp = words().any(|w| (w & 0xFFE0_8000) == 0xC820_0000);
    let off0 = |w: u32, op: u32| (w & 0xFFFF_8000) == op && (w >> 5) & 31 != 31;
    let any_ldp = words().any(|w| off0(w, 0xA940_0000));
    let any_stp = words().any(|w| off0(w, 0xA900_0000));
    assert!(
        any_ldxp,
        "expected an LDXP opcode word in the aarch64 image"
    );
    assert!(
        any_stxp,
        "expected an STXP opcode word in the aarch64 image"
    );
    assert!(
        any_ldp,
        "expected the plain 128-bit-load LDP opcode word in the aarch64 image"
    );
    assert!(
        any_stp,
        "expected the plain 128-bit-store STP opcode word in the aarch64 image"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn atomic128_positional_ldp_load_pair_aarch64() {
    // The aligned 128-bit load-extract idiom writes its `ldp` with positional
    // operands (`%0, %1, %2`) and an unnamed `"m"` memory input, unlike the
    // named-operand `ldp %[l], %[h], %[mem]` shape. Both lower to the same
    // plain LDP register pair.
    use crate::{NativeOptions, Target, emit_native_with_options};
    let program = super::compile_str_bare(
        "typedef struct { unsigned long long lo, hi; } u128;\n\
         void ld(const u128 *p, unsigned long long *ol, unsigned long long *oh){\n\
           unsigned long long l, h;\n\
           __asm__(\"ldp %0, %1, %2\" : \"=r\"(l), \"=r\"(h) : \"m\"(*p));\n\
           *ol = l; *oh = h; }\n\
         int main(){ return 0; }",
    );
    let bytes = emit_native_with_options(&program, Target::MacOSAarch64, NativeOptions::default())
        .expect("emit MacOSAarch64");
    // LDP Xt1, Xt2, [Xn] at offset 0 over a base other than sp.
    let any_ldp = bytes
        .windows(4)
        .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
        .any(|w| (w & 0xFFFF_8000) == 0xA940_0000 && (w >> 5) & 31 != 31);
    assert!(
        any_ldp,
        "positional ldp load-extract must lower to the plain LDP register pair"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn atomic128_store_insert_aarch64() {
    // The masked 128-bit store-insert `*mem = (*mem & ~msk) | val` lowers to
    // an LDXP / BIC / BIC / ORR / ORR / STXP exclusive retry loop. The `[l]`,
    // `[h]`, `[f]` operands are asm scratch (no C output), and the value /
    // mask halves are inputs.
    use crate::{NativeOptions, Target, emit_native_with_options};
    let program = super::compile_str_bare_for(
        "typedef struct { unsigned long long lo, hi; } u128;\n\
         void si(u128 *ps, unsigned long long vl, unsigned long long vh,\n\
                 unsigned long long ml, unsigned long long mh){\n\
           unsigned long long tl, th; unsigned f;\n\
           __asm__(\"0: ldxp %[l], %[h], %[mem]\\n\\t\"\n\
                   \"bic %[l], %[l], %[ml]\\n\\t\"\n\
                   \"bic %[h], %[h], %[mh]\\n\\t\"\n\
                   \"orr %[l], %[l], %[vl]\\n\\t\"\n\
                   \"orr %[h], %[h], %[vh]\\n\\t\"\n\
                   \"stxp %w[f], %[l], %[h], %[mem]\\n\\t\"\n\
                   \"cbnz %w[f], 0b\\n\"\n\
                   : [mem]\"+Q\"(*ps), [f]\"=&r\"(f), [l]\"=&r\"(tl), [h]\"=&r\"(th)\n\
                   : [vl]\"r\"(vl), [vh]\"r\"(vh), [ml]\"r\"(ml), [mh]\"r\"(mh)); }\n\
         int main(){ return 0; }",
        Target::MacOSAarch64,
    );
    let bytes = emit_native_with_options(&program, Target::MacOSAarch64, NativeOptions::default())
        .expect("emit MacOSAarch64");
    let words = || {
        bytes
            .windows(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
    };
    let any_ldxp = words().any(|w| (w & 0xFFFF_8000) == 0xC87F_0000);
    let any_stxp = words().any(|w| (w & 0xFFE0_8000) == 0xC820_0000);
    // BIC (logical shifted-register AND with N=1): base 0x8A20_0000.
    let any_bic = words().any(|w| (w & 0xFFE0_0000) == 0x8A20_0000);
    assert!(any_ldxp, "store-insert must emit an LDXP");
    assert!(any_stxp, "store-insert must emit an STXP");
    assert!(any_bic, "store-insert must emit a BIC (mask clear)");
}

/// 128-bit compare-and-swap through the pre-LSE `ldxp`/`stxp` exclusive pair
/// in inline asm. Unlike the recognized load/store
/// idioms this is not lowered to an intrinsic: `prfm`, `ldxp`, `cmp`, `ccmp`,
/// `b.ne`, `stxp`/`stlxp` and `cbnz` each go through the per-instruction
/// inline-asm encoder. Before `ldxp` gained a catalog row this failed to
/// encode; the test locks the generic encoding and the plain / release forms.
#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn atomic128_cmpxchg_llsc_generic_encoder_aarch64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    let program = super::compile_str_bare_for(
        "typedef unsigned long long u64;\n\
         typedef unsigned __int128 u128;\n\
         int cx(volatile u128 *p, u64 ol, u64 oh, u64 nl, u64 nh){\n\
           u64 rl, rh; unsigned t;\n\
           __asm__ volatile(\"prfm pstl1strm, %[v]\\n\\t\"\n\
             \"1: ldxp %[rl], %[rh], %[v]\\n\\t\"\n\
             \"cmp %[rl], %[ol]\\n\\t\"\n\
             \"ccmp %[rh], %[oh], 0, eq\\n\\t\"\n\
             \"b.ne 2f\\n\\t\"\n\
             \"stxp %w[t], %[nl], %[nh], %[v]\\n\\t\"\n\
             \"cbnz %w[t], 1b\\n2:\"\n\
             : [v]\"+Q\"(*p), [rl]\"=&r\"(rl), [rh]\"=&r\"(rh), [t]\"=&r\"(t)\n\
             : [ol]\"r\"(ol), [oh]\"r\"(oh), [nl]\"r\"(nl), [nh]\"r\"(nh)\n\
             : \"cc\", \"memory\"); return rl==ol && rh==oh; }\n\
         int cxm(volatile u128 *p, u64 ol, u64 oh, u64 nl, u64 nh){\n\
           u64 rl, rh; unsigned t;\n\
           __asm__ volatile(\"prfm pstl1strm, %[v]\\n\\t\"\n\
             \"1: ldxp %[rl], %[rh], %[v]\\n\\t\"\n\
             \"cmp %[rl], %[ol]\\n\\t\"\n\
             \"ccmp %[rh], %[oh], 0, eq\\n\\t\"\n\
             \"b.ne 2f\\n\\t\"\n\
             \"stlxp %w[t], %[nl], %[nh], %[v]\\n\\t\"\n\
             \"cbnz %w[t], 1b\\n\\tdmb ish\\n2:\"\n\
             : [v]\"+Q\"(*p), [rl]\"=&r\"(rl), [rh]\"=&r\"(rh), [t]\"=&r\"(t)\n\
             : [ol]\"r\"(ol), [oh]\"r\"(oh), [nl]\"r\"(nl), [nh]\"r\"(nh)\n\
             : \"cc\", \"memory\"); return rl==ol && rh==oh; }\n\
         int main(void){ return 0; }",
        Target::LinuxAarch64,
    );
    let bytes = emit_native_with_options(&program, Target::MacOSAarch64, NativeOptions::default())
        .expect("emit MacOSAarch64");
    let words = || {
        bytes
            .windows(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
    };
    // LDXP Xt1, Xt2, [Xn] (acquire bit 15 clear), verified against clang.
    let any_ldxp = words().any(|w| (w & 0xFFFF_8000) == 0xC87F_0000);
    // STXP Ws, Xt1, Xt2, [Xn] and its release sibling STLXP (bit 15 set).
    let any_stxp = words().any(|w| (w & 0xFFE0_8000) == 0xC820_0000);
    let any_stlxp = words().any(|w| (w & 0xFFE0_8000) == 0xC820_8000);
    // PRFM (immediate), unsigned-offset form.
    let any_prfm = words().any(|w| (w & 0xFFC0_0000) == 0xF980_0000);
    assert!(any_ldxp, "cmpxchg128 must emit a generic-path LDXP");
    assert!(any_stxp, "cmpxchg128 must emit an STXP");
    assert!(any_stlxp, "cmpxchg128 (release) must emit an STLXP");
    assert!(any_prfm, "cmpxchg128 must emit the PRFM prefetch");
}

/// The AArch64 `Q` constraint: a memory operand whose address is a single
/// base register, substituted as `[xN]`. Operand registers assign in pool
/// order (x0, x1, ...), so the expected words are exact; each is verified
/// against `clang -target aarch64-linux-gnu`.
#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn q_constraint_acquire_release_aarch64() {
    use crate::{Compiler, NativeOptions, Target, emit_native_with_options};
    let program = Compiler::with_target(
        "long la(long *p){ long v;\n\
           __asm__ volatile(\"ldar %0, %1\" : \"=r\"(v) : \"Q\"(*p) : \"memory\");\n\
           return v; }\n\
         void sr(long *p, long v){\n\
           __asm__ volatile(\"stlr %1, %0\" : \"=Q\"(*p) : \"r\"(v) : \"memory\"); }\n\
         int main(){ return 0; }"
            .to_string(),
        Target::LinuxAarch64,
    )
    .compile()
    .expect("compile");
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, NativeOptions::default())
        .expect("emit LinuxAarch64");
    let words = || {
        bytes
            .windows(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
    };
    // `=r` -> x0, `Q` -> x1; `=Q` -> x0, `r` -> x1.
    assert!(words().any(|w| w == 0xC8DF_FC20), "ldar x0, [x1]");
    assert!(words().any(|w| w == 0xC89F_FC01), "stlr x1, [x0]");
}

/// The AArch64 `m` constraint: `%N` is the memory reference `[xN]` through
/// the register holding the object's address, both in a plain template and
/// in one the assembler directive pass substitutes. Each word is verified
/// against `clang -target aarch64-linux-gnu`.
#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn m_constraint_substitutes_as_a_memory_reference_aarch64() {
    use crate::{Compiler, NativeOptions, Target, emit_native_with_options};
    let program = Compiler::with_target(
        "long ld(long *p){ long v;\n\
           __asm__ volatile(\"ldr %0, %1\" : \"=r\"(v) : \"m\"(*p));\n\
           return v; }\n\
         void st(long *p, long v){\n\
           __asm__ volatile(\"str %1, %0\" : \"=m\"(*p) : \"r\"(v)); }\n\
         void stu(long *p, long v){\n\
           __asm__ volatile(\"stur %1, %0\" : \"=m\"(*p) : \"r\"(v)); }\n\
         int ldw(int *p){ int v;\n\
           __asm__ volatile(\"ldr %w0, %1\" : \"=r\"(v) : \"m\"(*p));\n\
           return v; }\n\
         int ldb(unsigned char *p, long k){ int v;\n\
           __asm__ volatile(\".rept 1\\n\\tldrb %w0, %2\\n\\t.endr\"\n\
                            : \"=r\"(v) : \"r\"(k), \"m\"(*p));\n\
           return v; }\n\
         int main(){ return 0; }"
            .to_string(),
        Target::LinuxAarch64,
    )
    .compile()
    .expect("compile");
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, NativeOptions::default())
        .expect("emit LinuxAarch64");
    let words = || {
        bytes
            .windows(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
    };
    // Operands take x0, x1, x2 in order.
    assert!(words().any(|w| w == 0xF940_0020), "ldr x0, [x1]");
    assert!(words().any(|w| w == 0xF900_0001), "str x1, [x0]");
    assert!(words().any(|w| w == 0xF800_0001), "stur x1, [x0]");
    assert!(words().any(|w| w == 0xB940_0020), "ldr w0, [x1]");
    assert!(words().any(|w| w == 0x3940_0040), "ldrb w0, [x2]");
}

/// The `+Q` read-write form in an LL/SC retry loop: one `%2` reference
/// feeds both exclusive instructions, and the `%w` modifiers on the other
/// operands are unaffected. The four words must be contiguous; each is
/// verified against `clang -target aarch64-linux-gnu`.
#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn q_constraint_llsc_loop_aarch64() {
    use crate::{Compiler, NativeOptions, Target, emit_native_with_options};
    let program = Compiler::with_target(
        "unsigned fa(unsigned *p, unsigned inc){ unsigned res, tmp;\n\
           __asm__ volatile(\"1: ldxr %w0, %2\\n\\t\"\n\
                            \"add %w0, %w0, %w3\\n\\t\"\n\
                            \"stxr %w1, %w0, %2\\n\\t\"\n\
                            \"cbnz %w1, 1b\"\n\
                            : \"=&r\"(res), \"=&r\"(tmp), \"+Q\"(*p)\n\
                            : \"r\"(inc) : \"memory\");\n\
           return res; }\n\
         int main(){ return 0; }"
            .to_string(),
        Target::LinuxAarch64,
    )
    .compile()
    .expect("compile");
    let bytes = emit_native_with_options(&program, Target::LinuxAarch64, NativeOptions::default())
        .expect("emit LinuxAarch64");
    // res -> x0, tmp -> x1, `+Q` -> x2 (address), inc -> x3.
    let expected: [u32; 4] = [
        0x885F_7C40, // ldxr w0, [x2]
        0x0B03_0000, // add w0, w0, w3
        0x8801_7C40, // stxr w1, w0, [x2]
        0x35FF_FFA1, // cbnz w1, 1b (-12)
    ];
    let found = bytes.windows(16).any(|w| {
        (0..4).all(|i| u32::from_le_bytes(w[i * 4..i * 4 + 4].try_into().unwrap()) == expected[i])
    });
    assert!(found, "expected the contiguous ldxr/add/stxr/cbnz loop");
}

/// Bytes of the section named `name` in an ELF64 little-endian
/// object, or `None` when absent. Reads only the section header
/// table and the section-name string table.
fn elf64_section<'a>(obj: &'a [u8], name: &str) -> Option<&'a [u8]> {
    let rd_u16 = |off: usize| u16::from_le_bytes(obj[off..off + 2].try_into().unwrap()) as usize;
    let rd_u32 = |off: usize| u32::from_le_bytes(obj[off..off + 4].try_into().unwrap()) as usize;
    let rd_u64 = |off: usize| u64::from_le_bytes(obj[off..off + 8].try_into().unwrap()) as usize;
    let e_shoff = rd_u64(0x28);
    let e_shentsize = rd_u16(0x3a);
    let e_shnum = rd_u16(0x3c);
    let e_shstrndx = rd_u16(0x3e);
    let sh = |i: usize| e_shoff + i * e_shentsize;
    let shstr_off = rd_u64(sh(e_shstrndx) + 0x18);
    let sh_name_str = |hdr: usize| {
        let n = rd_u32(hdr); // sh_name at +0x00
        let start = shstr_off + n;
        let end = start + obj[start..].iter().position(|&b| b == 0).unwrap();
        &obj[start..end]
    };
    (0..e_shnum)
        .map(sh)
        .find(|&hdr| sh_name_str(hdr) == name.as_bytes())
        .map(|hdr| {
            let off = rd_u64(hdr + 0x18);
            let size = rd_u64(hdr + 0x20);
            &obj[off..off + size]
        })
}

/// `(sh_addr, sh_size)` of the named section. Unlike [`elf64_section`]
/// this works for `SHT_NOBITS` (`.bss`), which carries an address and
/// size but no file bytes.
fn elf64_section_addr_size(obj: &[u8], name: &str) -> Option<(u64, u64)> {
    let rd_u16 = |off: usize| u16::from_le_bytes(obj[off..off + 2].try_into().unwrap()) as usize;
    let rd_u32 = |off: usize| u32::from_le_bytes(obj[off..off + 4].try_into().unwrap()) as usize;
    let rd_u64 = |off: usize| u64::from_le_bytes(obj[off..off + 8].try_into().unwrap());
    let e_shoff = rd_u64(0x28) as usize;
    let e_shentsize = rd_u16(0x3a);
    let e_shnum = rd_u16(0x3c);
    let e_shstrndx = rd_u16(0x3e);
    let sh = |i: usize| e_shoff + i * e_shentsize;
    let shstr_off = rd_u64(sh(e_shstrndx) + 0x18) as usize;
    let sh_name_str = |hdr: usize| {
        let n = rd_u32(hdr);
        let start = shstr_off + n;
        let end = start + obj[start..].iter().position(|&b| b == 0).unwrap();
        &obj[start..end]
    };
    (0..e_shnum)
        .map(sh)
        .find(|&hdr| sh_name_str(hdr) == name.as_bytes())
        .map(|hdr| (rd_u64(hdr + 0x10), rd_u64(hdr + 0x20)))
}

/// A wholly-zero global moved to `.bss` under segregation, plus a
/// pointer initializer into it, must resolve to the global's `.bss`
/// address through a full link. Locks the synth + ELF-writer bss path
/// and the `.bss` section header in a linked executable.
#[cfg(feature = "inline-asm")]
#[test]
fn bss_segregation_resolves_data_pointer_into_bss() {
    use crate::NativeOptions;
    let opts = NativeOptions {
        bss_segregate: true,
        ..NativeOptions::new()
    };
    let program = super::compile_str_bare(
        "long g[8]; long *const gp = &g[3]; \
         int main(void){ return gp == &g[3] ? 0 : 1; }",
    );
    let bytes = super::link_executable_with_runtime(&program, super::test_elf_target(), opts)
        .expect("link LinuxX64");
    let (bss_addr, bss_size) =
        elf64_section_addr_size(&bytes, ".bss").expect(".bss section must be present");
    assert!(bss_size > 0, ".bss must be non-empty");
    // Some 8-byte data word holds `gp = &g[3]`, a pointer into `.bss`.
    // Before the fix it pointed into `.data` and nothing reached `.bss`.
    // A relocated `const` object rides `.data.rel.ro`, so both writable
    // streams are searched.
    let into_bss = [".data", ".data.rel.ro"]
        .iter()
        .filter_map(|name| elf64_section(&bytes, name))
        .flat_map(|sec| sec.as_chunks::<8>().0.iter())
        .map(|c| u64::from_le_bytes(*c))
        .any(|v| v >= bss_addr && v < bss_addr + bss_size);
    assert!(
        into_bss,
        "the data streams must hold a pointer into .bss [{bss_addr:#x}, {:#x})",
        bss_addr + bss_size
    );
}

/// A unit whose only aggregate initializers are zero must allocate no
/// `.bss` and no `.data` beyond the leading guard: the zero image is
/// filled, not copied from a template, at any size. A vDSO link script
/// discards both sections, so a `.text` relocation into one fails the link.
/// A template that does survive -- a non-zero one -- is never written, so
/// it belongs in `.rodata`.
#[test]
fn zero_local_aggregate_emits_no_writable_template() {
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    let src = "\
        extern void sink(void *);\n\
        void zero(void) { unsigned counter[2] = { 0 }; sink(counter); }\n\
        void big(void) { char buf[512] = { 0 }; sink(buf); }\n\
        void nonzero(void) { unsigned a[4] = { 1, 2, 3, 4 }; sink(a); }\n";
    for &target in super::ELF_TARGETS {
        let copts = crate::CompileOptions {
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
        let bss = elf64_section_addr_size(&bytes, ".bss").map_or(0, |(_, size)| size);
        assert_eq!(
            bss, 0,
            "{target:?}: no initializer template belongs in .bss"
        );
        // The surviving template is read-only; `.data` keeps only the
        // 8-byte leading guard.
        let data = elf64_section(&bytes, ".data").map_or(0, <[u8]>::len);
        assert!(
            data <= 8,
            "{target:?}: .data is {data} bytes, expected <= 8"
        );
        let rodata = elf64_section(&bytes, ".rodata").expect(".rodata");
        assert_eq!(
            rodata.len(),
            16,
            "{target:?}: .rodata must hold the non-zero template alone"
        );
    }
}

/// Block-scoped arrays with disjoint lifetimes share one frame block
/// (the interpreter-loop shape); an array whose address escapes into a
/// call argument and whose block is left by `break` -- so no end-of-
/// lifetime marker is reached -- keeps dedicated whole-function storage.
/// Variable bounds keep the subscripts non-constant so the arrays stay
/// memory-resident. The `-O0` mode is the one under test: the lifetime
/// bound is the repack mode's.
#[test]
fn block_scoped_arrays_share_frame_slots() {
    use crate::Target;
    let program = super::compile_str(
        r#"
            long long tally(const long long *p, int n) {
                long long s = 0;
                for (int i = 0; i < n; i++) s += p[i];
                return s;
            }
            long long dispatch(int op, long long x, int n) {
                long long r = 0;
                switch (op) {
                case 0: { long long a[8];
                          for (int i = 0; i < n; i++) a[i] = x + i;
                          for (int i = 0; i < n; i++) r += a[i]; break; }
                case 1: { long long b[8];
                          for (int i = 0; i < n; i++) b[i] = x * i;
                          for (int i = 0; i < n; i++) r += b[i]; break; }
                case 2: { long long c[8];
                          for (int i = 0; i < n; i++) c[i] = x - i;
                          for (int i = 0; i < n; i++) r += c[i]; break; }
                case 3: { long long e[8];
                          for (int i = 0; i < n; i++) e[i] = x ^ i;
                          r = tally(e, n); break; }
                }
                return r;
            }
            int main(void) { return (int)dispatch(0, 1, 8); }
        "#,
    );
    let mut funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, Target::host(), false, true)
            .expect("ssa");
    let locals_of = |funcs: &[crate::badc_codegen::ir::FunctionSsa]| {
        funcs
            .iter()
            .find(|f| f.name == "dispatch")
            .expect("dispatch")
            .locals
    };
    let before = locals_of(&funcs);
    assert!(before >= 32, "four 8-cell arrays occupy the walked frame");
    crate::badc_codegen::ssa::slot_coalesce::run(
        &mut funcs,
        false,
        crate::badc_codegen::StackProtect::OFF,
    );
    let after = locals_of(&funcs);
    assert!(
        after <= before - 16,
        "arms 0-2 share one block ({before} -> {after})"
    );
    assert!(
        after >= 16,
        "the escaped arm keeps its own 8-cell block ({after})"
    );
}

/// Slots of `name` after the repack, which is where an object's lifetime
/// bounds its storage. `-O0` (`compact == false`) keeps every declared
/// object's own cell, so the two modes are reported separately.
#[cfg(test)]
fn coalesced_locals(src: &str, name: &str, compact: bool) -> i64 {
    coalesced(src, name, compact).locals
}

/// Function `name` of `src` after slot coalescing.
fn coalesced(src: &str, name: &str, compact: bool) -> crate::badc_codegen::ir::FunctionSsa {
    use crate::Target;
    let program = super::compile_str(src);
    let mut funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &program,
        Target::host(),
        compact,
        true,
    )
    .expect("ssa");
    crate::badc_codegen::ssa::slot_coalesce::run(
        &mut funcs,
        compact,
        crate::badc_codegen::StackProtect::OFF,
    );
    funcs
        .into_iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no function {name}"))
}

/// C99 6.2.4p2: an automatic object is dead once its block's execution
/// ends, whatever its address reached, so objects declared in disjoint
/// blocks share one cell however far their addresses escaped. Without the
/// bound each escaped object pinned a cell for the whole function.
#[test]
fn escaped_objects_in_disjoint_blocks_share_one_cell() {
    let src = r#"
        void sink(unsigned *p);
        void many(void)
        {
            { unsigned a = 1; sink(&a); }
            { unsigned b = 2; sink(&b); }
            { unsigned c = 3; sink(&c); }
            { unsigned d = 4; sink(&d); }
        }
        int main(void) { return 0; }
    "#;
    assert_eq!(coalesced_locals(src, "many", true), 1);
    assert_eq!(
        coalesced_locals(src, "many", false),
        5,
        "-O0 keeps each object's own cell and its debug location"
    );
}

/// Only a statement expression yields its last statement's value, so a
/// plain block ending in an aggregate assignment still ends the lifetimes
/// of its objects (C99 6.2.4p2), and two such sibling blocks share storage.
#[test]
fn a_block_ending_in_an_aggregate_assignment_ends_its_objects_lifetime() {
    let src = r#"
        typedef struct { unsigned long bits; } ref;
        ref wrap(unsigned *p);
        void sink(ref *r);
        void last(int n)
        {
            ref r;
            if (n) { unsigned a[4]; r = wrap(a); }
            else { unsigned b[4]; r = wrap(b); }
            sink(&r);
        }
        int main(void) { return 0; }
    "#;
    assert_eq!(
        coalesced_locals(src, "last", true),
        4,
        "the arrays share two cells, beside `r` and the call result's"
    );
}

/// An object declared without an initializer is indeterminate each time
/// its declaration is reached (C17 6.2.4p6), so a read the compiler cannot
/// tie to this pass's assignment does not carry the previous pass's value
/// round the loop: the counter is the loop header's only phi.
#[test]
fn an_uninitialized_declaration_starts_each_pass_indeterminate() {
    let src = r#"
        int guarded(int n, const int *a, int *out)
        {
            for (int i = 0; i < n; i++) {
                int t;
                int ok = a[i] > 0;
                if (ok)
                    t = a[i] * 3;
                if (ok)
                    out[i] = t;
            }
            return 0;
        }
        int main(void) { return 0; }
    "#;
    let program = super::compile_str(src);
    let mut funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &program,
        crate::Target::host(),
        true,
        true,
    )
    .expect("ssa");
    let f = funcs
        .iter_mut()
        .find(|f| f.name == "guarded")
        .expect("guarded");
    crate::badc_codegen::ssa::mem2reg::run(f);
    let phis_in = |b: &crate::badc_codegen::ir::Block| {
        b.inst_range
            .clone()
            .filter(|&v| {
                matches!(
                    f.insts[v as usize],
                    crate::badc_codegen::ir::Inst::Phi { .. }
                )
            })
            .count()
    };
    // The loop header is the first block holding a phi.
    let header = f
        .blocks
        .iter()
        .find(|b| phis_in(b) > 0)
        .expect("a loop phi");
    assert_eq!(phis_in(header), 1, "{:?}", f.insts);
}

/// A block left by `break` ends the lifetime of the object it declared on
/// that edge too (C99 6.2.4p2), so the object shares its cell with one
/// declared after the loop.
#[test]
fn a_block_left_by_break_ends_its_objects_lifetime() {
    let src = r#"
        void sink(unsigned *p);
        void looped(int n)
        {
            for (int i = 0; i < n; i++) {
                { unsigned a = 1; sink(&a); break; }
            }
            { unsigned b = 2; sink(&b); }
        }
        int main(void) { return 0; }
    "#;
    assert_eq!(
        coalesced_locals(src, "looped", true),
        2,
        "the two objects share a cell, beside the loop counter's"
    );
}

/// The lifetimes overlap when one block encloses the other, so the two
/// objects keep their own cells: the inner object's address may still be
/// written through while the outer one is live.
#[test]
fn an_object_live_across_an_inner_block_keeps_its_own_cell() {
    let src = r#"
        void sink(unsigned *p);
        void nested(void)
        {
            { unsigned outer = 1; sink(&outer);
              { unsigned inner = 2; sink(&inner); }
              sink(&outer); }
        }
        int main(void) { return 0; }
    "#;
    assert_eq!(coalesced_locals(src, "nested", true), 2);
}

/// Two objects of one block are alive at the same time, so they keep
/// distinct storage even though each is written and read only once.
#[test]
fn two_escaped_objects_of_one_block_keep_distinct_cells() {
    let src = r#"
        void sink(unsigned *p);
        void together(void)
        {
            { unsigned a = 1; unsigned b = 2; sink(&a); sink(&b); }
        }
        int main(void) { return 0; }
    "#;
    assert_eq!(coalesced_locals(src, "together", true), 2);
}

/// An object no instruction reads or writes is observable only through a
/// comparison of its address, which needs both objects alive; the pair in
/// one scope therefore keeps distinct cells while successive scopes share
/// them. A macro that checks two types by comparing the addresses of a
/// dummy of each has this shape.
#[test]
fn address_compared_dummies_share_across_scopes_only() {
    let checks = |scopes: &str| {
        alloc::format!(
            r#"
        int use(int x);
        int checks(int v)
        {{
            int r = 0;
            {scopes}
            return use(r);
        }}
        int main(void) {{ return 0; }}
    "#
        )
    };
    let one = coalesced_locals(
        &checks("r += ({ int d1; int d2; (void)(&d1 == &d2); v; });"),
        "checks",
        true,
    );
    let three = coalesced_locals(
        &checks(
            "r += ({ int d1; int d2; (void)(&d1 == &d2); v; });\n\
             r += ({ int e1; int e2; (void)(&e1 == &e2); v; });\n\
             r += ({ int f1; int f2; (void)(&f1 == &f2); v; });",
        ),
        "checks",
        true,
    );
    assert_eq!(one, 3, "one scope: two dummy cells beside the accumulator");
    assert_eq!(three, one, "three scopes cost what one does");
}

/// A `volatile` object keeps its own storage: its accesses are not the
/// pass's to account for, and a lifetime bound does not change that.
#[test]
fn a_volatile_object_does_not_share_storage() {
    let src = r#"
        void sink(volatile unsigned *p);
        void vols(void)
        {
            { volatile unsigned a = 1; sink(&a); a = 2; }
            { volatile unsigned b = 3; sink(&b); b = 4; }
        }
        int main(void) { return 0; }
    "#;
    assert_eq!(coalesced_locals(src, "vols", true), 2);
}

/// An over-aligned object's storage is its region block alone: it keeps no
/// locals cell. Objects in disjoint blocks share one block as ordinary
/// objects share a cell; objects alive together, and every object at -O0,
/// keep blocks of their own.
#[test]
fn an_over_aligned_object_takes_region_storage_alone() {
    let src = r#"
        void sink(unsigned *p);
        void aligned16(void)
        {
            { _Alignas(16) unsigned a = 1; sink(&a); }
            { _Alignas(16) unsigned b = 2; sink(&b); }
        }
        void together(void)
        {
            _Alignas(16) unsigned a = 1;
            _Alignas(16) unsigned b = 2;
            sink(&a);
            sink(&b);
        }
        int main(void) { return 0; }
    "#;
    let f = coalesced(src, "aligned16", true);
    assert_eq!(
        (f.locals, f.realign_region_bytes),
        (0, 16),
        "{:?}",
        f.over_aligned
    );
    assert_eq!(f.over_aligned.len(), 2);
    assert_eq!(f.over_aligned[0].off, f.over_aligned[1].off);
    let g = coalesced(src, "together", true);
    assert_eq!(
        (g.locals, g.realign_region_bytes),
        (0, 32),
        "{:?}",
        g.over_aligned
    );
    let h = coalesced(src, "aligned16", false);
    assert_eq!(
        (h.locals, h.realign_region_bytes),
        (0, 32),
        "{:?}",
        h.over_aligned
    );
}

/// AAPCS64 B.4 and the Microsoft x64 convention pass an aggregate by
/// reference: the call takes, untagged, the address of a copy the walker
/// makes -- a region member aligned to 16 under Win64 -- and never the
/// object's own. Windows AArch64 passes a variadic homogeneous aggregate over
/// 16 bytes so too; System V AMD64 and the other AArch64 calls take the
/// aggregate's layout and marshal its bytes.
#[test]
fn a_by_reference_argument_is_the_address_of_a_copy() {
    use crate::Target;
    use crate::badc_codegen::ir::{FunctionSsa, Inst};
    let src = "struct big { long long a, b, c; };\n\
        struct hfa4 { double a, b, c, d; };\n\
        long long h(struct big s) { return s.a; }\n\
        double v(int n, ...) { return n; }\n\
        long long f(void) { struct big s = { 1, 2, 3 }; return h(s) + s.b; }\n\
        double g(void) { struct hfa4 x = { 1, 2, 3, 4 }; return v(1, x); }\n\
        int main(void) { return (int)f() + (int)g(); }\n";
    // The copy slot argument `j` of `f`'s first call names, with its region
    // alignment, or `None` when the argument carries an aggregate layout.
    let copy = |f: &FunctionSsa, j: usize| -> Option<(i64, i64)> {
        let (args, aggs) = f.insts.iter().find_map(|i| match i {
            Inst::Call { call, .. } => {
                let CallOperands { arg_aggs, args, .. } = &**call;
                Some((args, arg_aggs))
            }
            _ => None,
        })?;
        if aggs.get(j).is_some_and(Option::is_some) {
            return None;
        }
        let Inst::LocalAddr(slot) = f.insts[args[j] as usize] else {
            panic!("argument {j} is no frame address");
        };
        assert!(
            f.insts.iter().any(|i| matches!(i, Inst::Mcpy { dst, .. }
                if matches!(f.insts[*dst as usize], Inst::LocalAddr(s) if s == slot))),
            "argument {j} names slot {slot}, which no copy fills"
        );
        let align = f
            .over_aligned
            .iter()
            .find(|m| m.slot == slot)
            .map_or(8, |m| m.align);
        Some((slot, align))
    };
    for (target, big, hfa) in [
        (Target::LinuxAarch64, Some(8), None),
        (Target::MacOSAarch64, Some(8), None),
        (Target::WindowsAarch64, Some(8), Some(8)),
        (Target::WindowsX64, Some(16), Some(16)),
        (Target::LinuxX64, None, None),
    ] {
        let program = crate::Compiler::with_target(src.into(), target)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let f = funcs.iter().find(|f| f.name == "f").expect("f");
        assert_eq!(copy(f, 0).map(|c| c.1), big, "{target:?} h(s)");
        let g = funcs.iter().find(|f| f.name == "g").expect("g");
        assert_eq!(copy(g, 1).map(|c| c.1), hfa, "{target:?} v(1, x)");
    }
}

/// A parameter has the alignment of its type (C17 6.7.5). AAPCS64 promises the
/// copy of a by-reference argument 16 bytes of it (6.8.2, stage B.6), so a
/// callee on Linux may not use a more aligned one in place, and gcc aligns the
/// copy for an `ms_abi` function to 32 at most. Elsewhere the copy has the
/// alignment of the type.
#[cfg(feature = "optimizer")]
#[test]
fn a_by_reference_parameter_is_used_in_place_where_its_copy_is_aligned() {
    use crate::{CompileOptions, Target};
    let src = "#ifdef __x86_64__\n\
        #define MS __attribute__((ms_abi))\n\
        #else\n\
        #define MS\n\
        #endif\n\
        struct a16 { _Alignas(16) long long v[4]; };\n\
        struct a32 { _Alignas(32) long long v[4]; };\n\
        struct a64 { _Alignas(64) long long v[8]; };\n\
        MS long long f(struct a16 a, struct a32 b, struct a64 c) { return a.v[1] + b.v[1] + c.v[1]; }\n";
    for (target, in_place) in [
        (Target::LinuxAarch64, 1),
        (Target::LinuxX64, 2),
        (Target::MacOSAarch64, 3),
        (Target::WindowsAarch64, 3),
        (Target::WindowsX64, 3),
    ] {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true);
        let program = crate::Compiler::with_options(src.into(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, true, true)
                .expect("ssa");
        let f = funcs.iter().find(|f| f.name == "f").expect("f");
        assert_eq!(f.owned_params.len(), in_place, "{target:?}");
    }
}

/// An `_Atomic` aggregate, or one with an `_Atomic` member, is no
/// homogeneous aggregate to macOS's clang-compiled code and passes in the
/// general registers; gcc-compiled Linux code takes `_Atomic` as a
/// qualifier, so there the floating-point members still form one.
#[test]
fn an_atomic_member_ends_a_homogeneous_aggregate_on_macos() {
    use crate::Target;
    use crate::badc_codegen::ir::Inst;
    let src = "struct pf { float x, y; };\n\
        struct hf { _Atomic float a; float b; };\n\
        struct hd { double a; _Atomic double b; };\n\
        struct q { _Atomic struct pf p; float a, b; };\n\
        int t0(struct pf v); int t1(struct hf v); int t2(struct hd v);\n\
        int t3(struct q v); int t4(_Atomic struct pf v);\n\
        int f(struct pf a, struct hf b, struct hd c, struct q d, _Atomic struct pf e) {\n\
            return t0(a) + t1(b) + t2(c) + t3(d) + t4(e);\n\
        }\n\
        int main(void) { return 0; }\n";
    for (target, atomic_hfa) in [(Target::LinuxAarch64, true), (Target::MacOSAarch64, false)] {
        let program = crate::Compiler::with_target(src.into(), target)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let f = funcs.iter().find(|f| f.name == "f").expect("f");
        let hfa: alloc::vec::Vec<bool> = (f.insts.iter())
            .filter_map(|i| match i {
                Inst::Call { call, .. } => {
                    let CallOperands { arg_aggs, .. } = &**call;
                    arg_aggs[0]
                }
                _ => None,
            })
            .map(|a| f.agg_descs[a as usize].homogeneous.is_some())
            .collect();
        let want = [true, atomic_hfa, atomic_hfa, atomic_hfa, atomic_hfa];
        assert_eq!(hfa, want, "{target:?}");
    }
}

/// The Microsoft x64 convention passes an aggregate of 1, 2, 4 or 8 bytes by
/// value as an integer whatever its members, so a floating-point member
/// leaves the argument and the parameter with their layout and an integer
/// register.
#[test]
fn win64_small_fp_aggregates_pass_as_integers() {
    use crate::Target;
    use crate::badc_codegen::ArgPlacement;
    use crate::badc_codegen::ir::Inst;
    use crate::badc_codegen::ssa::emit_common::param_placements_common;
    const SHAPES: [&str; 4] = [
        "struct { float x, y; }",
        "struct { double d; }",
        "struct { float f; }",
        "struct { char c; float f; }",
    ];
    let mut src = alloc::string::String::new();
    for (i, ty) in SHAPES.iter().enumerate() {
        src += &alloc::format!(
            "typedef {ty} T{i};\nlong take{i}(T{i} t, long x) {{ (void)t; return x; }}\n\
             long call{i}(T{i} *p) {{ return take{i}(*p, 1); }}\n"
        );
    }
    let target = Target::WindowsX64;
    let program = crate::Compiler::with_options(
        src,
        target,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa");
    for (i, ty) in SHAPES.iter().enumerate() {
        let take = funcs
            .iter()
            .find(|f| f.name == alloc::format!("take{i}"))
            .expect("take");
        let plan = param_placements_common(take, target.abi());
        assert!(
            matches!(plan[0], ArgPlacement::StructRegs { n: 1, regs, .. } if !regs[0].is_fp),
            "`{ty}` parameter: {:?}",
            plan[0]
        );
        let call = funcs
            .iter()
            .find(|f| f.name == alloc::format!("call{i}"))
            .expect("call");
        let tagged = call.insts.iter().any(|inst| {
            matches!(inst, Inst::Call { call: cop, .. } if cop.arg_aggs.first().is_some_and(Option::is_some))
        });
        assert!(tagged, "`{ty}` argument takes no layout");
    }
}

/// A variadic function returning an aggregate through the hidden pointer
/// takes the pointer in the first integer register and its named arguments
/// in their own classes after it (System V AMD64 3.2.3): `struct pair` in
/// rsi:rdx, the double in xmm0 and n in ecx, on both sides of the call.
#[test]
fn a_variadic_hidden_pointer_callee_takes_named_arguments_by_class() {
    use crate::Target;
    use crate::badc_codegen::ir::Inst;
    use crate::badc_codegen::ssa::emit_common::param_placements_common;
    use crate::badc_codegen::{ArgPlacement, ClassReg};
    let src = "#include <stdarg.h>\n\
        struct big { long a, b, c; };\n\
        struct pair { long lo, hi; };\n\
        struct big vb(struct pair p, double d, int n, ...)\n\
        { va_list ap; va_start(ap, n); long v = va_arg(ap, long); va_end(ap);\n\
          struct big r = { p.lo, p.hi + (long)d, n + v }; return r; }\n\
        long use(void) { struct pair p = { 1, 2 }; return vb(p, 2.5, 3, 4L).c; }\n";
    let target = Target::LinuxX64;
    let program = crate::Compiler::with_options(
        src.into(),
        target,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa");
    let abi = target.abi();
    let int = |reg| ClassReg { reg, is_fp: false };
    let vb = funcs.iter().find(|f| f.name == "vb").expect("vb");
    let plan = param_placements_common(vb, abi);
    assert_eq!(
        plan[0],
        ArgPlacement::IntReg(abi.int_arg_regs[0]),
        "result pointer"
    );
    assert!(
        matches!(plan[1], ArgPlacement::StructRegs { regs, n: 2, .. }
            if regs[..2] == [int(abi.int_arg_regs[1]), int(abi.int_arg_regs[2])]),
        "pair: {:?}",
        plan[1]
    );
    assert_eq!(plan[2], ArgPlacement::FpReg(0), "double");
    assert_eq!(plan[3], ArgPlacement::IntReg(abi.int_arg_regs[3]), "n");
    let caller = funcs.iter().find(|f| f.name == "use").expect("use");
    let (fixed, aggs, mask) = caller
        .insts
        .iter()
        .find_map(|i| match i {
            Inst::Call { call, .. } => {
                let CallOperands {
                    arg_aggs,
                    fixed_args,
                    fp_arg_mask,
                    ..
                } = &**call;
                Some((*fixed_args, arg_aggs.clone(), fp_arg_mask.clone()))
            }
            _ => None,
        })
        .expect("call");
    assert_eq!(fixed, 4, "the result pointer and three named arguments");
    assert!(
        aggs.get(1).is_some_and(Option::is_some),
        "the pair takes a layout"
    );
    assert!(
        mask.has(2) && !mask.has(4),
        "the double, not the long, is FP"
    );
}

/// A floating-point vector of one element is System V MEMORY class, where
/// gcc-compiled code places it: on linux-x64 a function returning one,
/// bare or as a struct's member, takes the result pointer in rdi, and one
/// taking one finds it on the stack with the integers around it in rdi and
/// rsi. A vector of two floats stays in xmm0, and linux-aarch64 passes the
/// struct in x1 and the `double` vector in d0.
#[test]
fn a_single_fp_vector_is_memory_class_on_system_v() {
    use crate::Target;
    use crate::badc_codegen::ssa::emit_common::param_placements_common;
    use crate::badc_codegen::{ArgPlacement, ClassReg};
    let src = "typedef float v1f __attribute__((vector_size(4)));\n\
        typedef double v1d __attribute__((vector_size(8)));\n\
        typedef float v2f __attribute__((vector_size(8)));\n\
        struct f1 { v1f v; };\n\
        struct f1 make_f1(void) { struct f1 r = {{1.5f}}; return r; }\n\
        v1d make_d1(void) { v1d r = {2.5}; return r; }\n\
        v2f make_f2(void) { v2f r = {1.5f, 2.5f}; return r; }\n\
        long take_f1(long k, struct f1 s, long n) { return k + (long)s.v[0] + n; }\n\
        long take_d1(long k, v1d v, long n) { return k + (long)v[0] + n; }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program = crate::Compiler::with_options(
            src.into(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile: {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let abi = target.abi();
        let plan = |name: &str| {
            let f = funcs.iter().find(|f| f.name == name).expect(name);
            param_placements_common(f, abi)
        };
        let int = |i: usize| ArgPlacement::IntReg(abi.int_arg_regs[i]);
        if target == Target::LinuxX64 {
            for name in ["make_f1", "make_d1"] {
                assert_eq!(plan(name), [int(0)], "{name}: the result pointer");
            }
            assert!(plan("make_f2").is_empty(), "make_f2 returns in xmm0");
            for name in ["take_f1", "take_d1"] {
                let p = plan(name);
                assert!(
                    matches!(p[1], ArgPlacement::StructStack { off: 0, .. }),
                    "{name}: {:?}",
                    p[1]
                );
                assert_eq!((p[0], p[2]), (int(0), int(1)), "{name}");
            }
        } else {
            assert!(plan("make_f1").is_empty() && plan("make_d1").is_empty());
            let reg = |reg, is_fp| ClassReg { reg, is_fp };
            let p = plan("take_f1");
            assert!(
                matches!(p[1], ArgPlacement::StructRegs { regs, n: 1, .. }
                    if regs[0] == reg(abi.int_arg_regs[1], false)),
                "take_f1: {:?}",
                p[1]
            );
            let p = plan("take_d1");
            assert!(
                matches!(p[1], ArgPlacement::StructRegs { regs, n: 1, .. } if regs[0] == reg(0, true)),
                "take_d1: {:?}",
                p[1]
            );
        }
    }
}

/// Microsoft x64 passes a floating-point argument to a variadic or
/// unprototyped callee in its FP register, which the call copies into the
/// integer one: a named `float` keeps its type, a variadic one widens to
/// `double`, and a call without a prototype names no argument. The variadic
/// definition reads its named `float` from the integer register's home at
/// the width it arrives at.
#[test]
fn win64_variadic_and_unprototyped_calls_keep_fp_arguments_in_fp_registers() {
    use crate::Target;
    use crate::badc_codegen::ir::{FpMask, Inst, LoadKind};
    let src = "double vd(double d, float f, int n, ...) { return d + f + n; }\n\
        double un();\n\
        double (*up)();\n\
        double callv(void) { return vd(2.5, 1.5f, 1, 3.5f); }\n\
        double callu(void) { return un(2.5, 3); }\n\
        double callp(void) { return up(2.5, 1.5f); }\n\
        double un(a, b) double a; int b; { return a + b; }\n";
    let target = Target::WindowsX64;
    let program = crate::Compiler::with_options(
        src.into(),
        target,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa");
    let func = |name: &str| funcs.iter().find(|f| f.name == name).expect(name);
    let call = |name: &str| -> (bool, usize, FpMask) {
        func(name)
            .insts
            .iter()
            .find_map(|i| match i {
                Inst::Call { call, .. } => {
                    let CallOperands {
                        fixed_args,
                        fp_arg_mask,
                        ..
                    } = &**call;
                    Some((false, *fixed_args, fp_arg_mask.clone()))
                }
                Inst::CallIndirect { call, .. } => {
                    let CallOperands {
                        callee_variadic,
                        fixed_args,
                        fp_arg_mask,
                        ..
                    } = &**call;
                    Some((*callee_variadic, *fixed_args, fp_arg_mask.clone()))
                }
                _ => None,
            })
            .expect("call")
    };
    let (_, fixed, mask) = call("callv");
    assert_eq!(fixed, 3, "three named arguments");
    assert!(
        mask.has(0) && mask.has(1) && !mask.has(2) && mask.has(3),
        "callv: {mask:x}"
    );
    let (_, fixed, mask) = call("callu");
    assert_eq!(fixed, 0, "no named argument");
    assert!(mask.has(0) && !mask.has(1), "callu: {mask:x}");
    let (variadic, fixed, mask) = call("callp");
    assert!(
        variadic && fixed == 0,
        "callp: variadic {variadic}, {fixed} named"
    );
    assert!(mask.has(0) && mask.has(1), "callp: {mask:x}");
    // A positive offset is an argument cell.
    let f32_cell = func("vd").insts.iter().any(|i| {
        matches!(
            i,
            Inst::LoadLocal {
                off,
                kind: LoadKind::F32,
                ..
            } if *off > 0
        )
    });
    assert!(f32_cell, "vd reads its named float's cell at 32 bits");
}

/// An aggregate with no member of storage takes no argument register on
/// System V x86-64 and AAPCS64 -- Windows arm64's included, where MSVC's
/// layout gives it 4 bytes -- and returns in none, so the argument after it
/// takes the first register and a result needs no hidden pointer; Microsoft
/// x64 gives it 4 bytes and a slot. A variadic call passes it as an
/// aggregate of no bytes, not a loaded integer.
#[test]
fn an_empty_record_takes_no_register_outside_microsoft_x64() {
    use crate::Target;
    use crate::badc_codegen::ArgPlacement;
    use crate::badc_codegen::ir::Inst;
    let src = "struct E {};\n\
        int takei(struct E e, int y) { (void)e; return y; }\n\
        struct E mk(int y) { struct E e; (void)y; return e; }\n\
        int v(int n, ...) { return n; }\n\
        int callv(struct E e) { return v(1, e, 3); }\n";
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsAarch64,
        Target::WindowsX64,
    ] {
        let ms = target == Target::WindowsX64;
        let program = crate::Compiler::with_options(
            src.into(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("{target:?}: compile: {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let func = |name: &str| funcs.iter().find(|f| f.name == name).expect(name);
        let abi = target.abi();
        let placed = |name: &str| {
            crate::badc_codegen::ssa::emit_common::param_placements_common(func(name), abi)
        };
        let y = abi.int_arg_regs[usize::from(ms)];
        assert_eq!(
            placed("takei")[1],
            ArgPlacement::IntReg(y),
            "{target:?}: takei's y"
        );
        assert_eq!(
            placed("mk")[0],
            ArgPlacement::IntReg(abi.int_arg_regs[0]),
            "{target:?}: mk's y"
        );
        let mk = func("mk");
        let ret_size = mk.ret_agg.map(|i| mk.agg_descs[i as usize].size);
        assert_eq!(
            ret_size,
            Some(if ms { 4 } else { 0 }),
            "{target:?}: mk's result"
        );
        let callv = func("callv");
        let arg_aggs = callv
            .insts
            .iter()
            .find_map(|i| match i {
                Inst::Call { call, .. } => {
                    let CallOperands { arg_aggs, .. } = &**call;
                    Some(arg_aggs.clone())
                }
                _ => None,
            })
            .expect("call");
        let e_size = arg_aggs
            .get(1)
            .copied()
            .flatten()
            .map(|i| callv.agg_descs[i as usize].size);
        assert_eq!(e_size, (!ms).then_some(0), "{target:?}: the variadic e");
    }
}

/// A member declared without brackets is not a zero-length array, whatever
/// the declarator before it was: a record after a `[0]` member keeps its
/// storage and crosses a call by reference on the AArch64 targets, so the
/// argument after it takes the second register.
#[test]
fn a_record_after_a_zero_length_array_member_keeps_its_storage() {
    use crate::Target;
    use crate::badc_codegen::ArgPlacement;
    let src = "struct Z { int n; char tail[0]; };\n\
        struct T { int a; long b; const char *s, *e; void *m; long x; };\n\
        int take(struct T t, int y) { return y + t.a; }\n";
    for target in [
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsAarch64,
    ] {
        let program = crate::Compiler::with_options(
            src.into(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("{target:?}: compile: {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let take = funcs.iter().find(|f| f.name == "take").expect("take");
        let abi = target.abi();
        let placed = crate::badc_codegen::ssa::emit_common::param_placements_common(take, abi);
        assert_eq!(
            placed[1],
            ArgPlacement::IntReg(abi.int_arg_regs[1]),
            "{target:?}: take's y"
        );
    }
}

/// A declarator's zero-length bound is its own (C99 6.9.2p2): a file-scope
/// array of unknown size with no initializer gets one element after a
/// `[0]` declaration, both through an array typedef (`T t;`) and when a
/// parameter of its element type is declared `[0]` (`int (*fa[])(int
/// b[0])`). The `[0]` object itself stays empty.
#[test]
fn a_zero_length_bound_does_not_carry_to_another_declarator() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    let src = "typedef int T[];\n\
               int z[0];\n\
               T t;\n\
               int (*fa[])(int b[0]);\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            src.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new()
        };
        let obj = crate::emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit ({target:?}): {e}"));
        let syms = elf64_symbol_records(&obj);
        let size = |name: &str| syms.iter().find(|s| s.0 == name).map(|s| s.4);
        assert_eq!(
            (size("z"), size("t"), size("fa")),
            (Some(0), Some(4), Some(8)),
            "{target:?}: {syms:?}"
        );
    }
}

/// Windows arm64 passes every argument to a variadic callee in the integer
/// bank, a named `float` as its own 32 bits and a variadic one widened to
/// `double`: the call's FP mask states both, the named value stays single
/// precision and the variadic one widens, directly and through a pointer. The
/// variadic definition reads its named `float`'s cell at 32 bits.
#[test]
fn windows_arm64_variadic_calls_pass_a_named_float_as_its_own_bits() {
    use crate::Target;
    use crate::badc_codegen::ir::{FpCastKind, Inst, LoadKind};
    let src = "double vf(float f, int n, ...) { return f + n; }\n\
        double (*vp)(float, int, ...);\n\
        double callv(float x) { return vf(x, 1, x); }\n\
        double callp(float x) { return vp(x, 1, x); }\n";
    let target = Target::WindowsAarch64;
    let program = crate::Compiler::with_options(
        src.into(),
        target,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa");
    let func = |name: &str| funcs.iter().find(|f| f.name == name).expect(name);
    for name in ["callv", "callp"] {
        let f = func(name);
        let (args, mask) = f
            .insts
            .iter()
            .find_map(|i| match i {
                Inst::Call { call, .. } | Inst::CallIndirect { call, .. } => {
                    let CallOperands {
                        args, fp_arg_mask, ..
                    } = &**call;
                    Some((args.clone(), fp_arg_mask.clone()))
                }
                _ => None,
            })
            .expect("call");
        assert!(
            mask.has(0) && !mask.has(1) && mask.has(2),
            "{name}: FP mask {mask:x}"
        );
        assert!(
            f.f32_values[args[0] as usize],
            "{name}: the named float is single precision"
        );
        assert!(
            matches!(
                f.insts[args[2] as usize],
                Inst::FpCast {
                    kind: FpCastKind::F32ToF64,
                    ..
                }
            ),
            "{name}: the variadic float widens to double"
        );
    }
    let f32_cell = func("vf").insts.iter().any(|i| {
        matches!(
            i,
            Inst::LoadLocal {
                off,
                kind: LoadKind::F32,
                ..
            } if *off > 0
        )
    });
    assert!(f32_cell, "vf reads its named float's cell at 32 bits");
}

/// A variadic import takes the Microsoft ARM64 convention a variadic callee
/// the unit defines takes: every argument in x0..x7 then the stack, a named
/// `float` as its 32 bits, a named homogeneous aggregate as its bytes. The
/// call's FP mask states the argument types there as elsewhere.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn windows_arm64_variadic_imports_pass_named_arguments_in_the_integer_bank() {
    use crate::Target;
    use crate::badc_codegen::aarch64::encode::{
        Reg, enc_fmov_d_to_x, enc_movz, enc_str_d_imm, enc_str_imm,
    };
    use crate::badc_codegen::ir::Inst;
    const SRC: &str = "#pragma dylib(vlib, \"vlib.dll\")\n\
        #pragma binding(vlib::vf, \"vf\")\n\
        #pragma binding(vlib::vh, \"vh\")\n\
        #pragma binding(vlib::vs, \"vs\")\n\
        struct hf { float a, b; };\n\
        void vf(float x, ...);\n\
        void vh(struct hf h, float y, ...);\n\
        void vs(int a, int b, int c, int d, int e, int f, int g, int h, float x, ...);\n\
        void call_f(float x, double d) { vf(x, 1, d); }\n\
        void call_k(void) { vf(1.5f, 2.5); }\n\
        void call_h(struct hf h, float y) { vh(h, y, 7); }\n\
        void call_s(float x) { vs(1, 2, 3, 4, 5, 6, 7, 8, x, 9); }\n";
    for target in [Target::WindowsAarch64, Target::LinuxAarch64] {
        let program = crate::Compiler::with_options(
            SRC.into(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let f = funcs.iter().find(|f| f.name == "call_f").expect("call_f");
        let mask = f
            .insts
            .iter()
            .find_map(|i| match i {
                Inst::CallExt { call, .. } => {
                    let CallOperands { fp_arg_mask, .. } = &**call;
                    Some(fp_arg_mask.clone())
                }
                _ => None,
            })
            .expect("CallExt");
        assert!(
            mask.has(0) && !mask.has(1) && mask.has(2),
            "{target:?}: FP mask {mask:x}"
        );
    }
    let obj = relocatable_object(SRC, Target::WindowsAarch64);
    let x = Reg;
    expect_words(
        &function_words(&obj, "call_f"),
        &[
            enc_fmov_d_to_x(x(0), 0).word,
            enc_movz(x(1), 1, 0).word,
            enc_fmov_d_to_x(x(2), 1).word,
        ],
        "call_f",
    );
    // 1.5f and 2.5 as their bit patterns.
    expect_words(
        &function_words(&obj, "call_k"),
        &[
            enc_movz(x(0), 0x3fc0, 1).word,
            enc_movz(x(1), 0x4004, 3).word,
        ],
        "call_k",
    );
    expect_words(
        &function_words(&obj, "call_h"),
        &[enc_fmov_d_to_x(x(1), 2).word],
        "call_h",
    );
    // `x` in the first stack slot, 9 in the second.
    let ws = function_words(&obj, "call_s");
    assert!(
        ws.contains(&enc_str_d_imm(0, x(31), 0).word),
        "call_s: x is not at [sp]"
    );
    assert!(
        (0..31).any(|r| ws.contains(&enc_str_imm(x(r), x(31), 8).word)),
        "call_s: 9 is not at [sp, #8]"
    );
}

/// A call's aggregate result aligned above the 8-byte frame slot is a member
/// of the over-aligned region, as a declared object of its type is, whether
/// the callee stores it through the result pointer or it returns in
/// registers (C11 6.2.4p8, 6.7.5); slot coalescing keeps the membership.
#[test]
fn an_aggregate_call_result_takes_its_type_alignment() {
    use crate::Target;
    use crate::badc_codegen::ir::{FunctionSsa, Inst};
    let src = "struct m16 { _Alignas(16) char a[32]; };\n\
        struct r16 { _Alignas(16) char a[16]; };\n\
        struct m32 { _Alignas(32) char a[64]; };\n\
        struct m16 f16(void) { struct m16 r = {{1}}; return r; }\n\
        struct r16 g16(void) { struct r16 r = {{1}}; return r; }\n\
        struct m32 f32(void) { struct m32 r = {{1}}; return r; }\n\
        int use_f16(void) { return f16().a[1]; }\n\
        int use_g16(void) { return g16().a[1]; }\n\
        int use_f32(void) { return f32().a[1]; }\n\
        int main(void) { return use_f16() + use_g16() + use_f32(); }\n";
    let placed = |f: &FunctionSsa| {
        let slot = f.insts.iter().find_map(|i| match i {
            Inst::Call { call, .. } => Some(call.ret_slot_local),
            _ => None,
        });
        let member = f.over_aligned.iter().find(|m| Some(m.slot) == slot);
        (member.map(|m| m.align), f.frame_align)
    };
    const USES: [(&str, i64); 3] = [("use_f16", 16), ("use_g16", 16), ("use_f32", 32)];
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let program = crate::Compiler::with_target(src.into(), target)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        for (name, align) in USES {
            let f = funcs.iter().find(|f| f.name == name).expect(name);
            assert_eq!(placed(f), (Some(align), align), "{target:?} {name}");
        }
    }
    for (name, align) in USES {
        let f = coalesced(src, name, true);
        assert_eq!(placed(&f), (Some(align), align), "{name} coalesced");
    }
}

/// A body that may be re-entered after its first return does not have its
/// lifetimes bounded by control flow at all (C99 7.13.2.1p3), so no two
/// objects share storage however disjoint their scopes.
#[test]
fn a_returns_twice_call_bars_scope_sharing() {
    let body = |decl: &str| {
        alloc::format!(
            r#"
        {decl}
        void sink(unsigned *p);
        jmp_buf env;
        void twice(void)
        {{
            if (setjmp(env)) return;
            {{ unsigned a = 1; sink(&a); }}
            {{ unsigned b = 2; sink(&b); }}
        }}
        int main(void) {{ return 0; }}
    "#
        )
    };
    assert_eq!(
        coalesced_locals(&body("#include <setjmp.h>"), "twice", true),
        2
    );
    assert_eq!(
        coalesced_locals(
            &body("typedef long jmp_buf[32];\nint setjmp(jmp_buf env);"),
            "twice",
            true
        ),
        2,
        "a callee declared in the unit rather than through the header counts too"
    );
}

/// A callee renamed by an `asm` label to a setjmp-family name, or declared
/// `returns_twice` (before or after the declarator), marks the caller as a
/// call to `setjmp` does: disjoint scopes do not share a stack slot.
#[test]
fn asm_renamed_and_attributed_returns_twice_calls_bar_scope_sharing() {
    let body = |decl: &str| {
        alloc::format!(
            r#"
        typedef long jmp_buf[32];
        {decl}
        void sink(unsigned *p);
        jmp_buf env;
        void twice(void)
        {{
            if (custom_sj(env)) return;
            {{ unsigned a = 1; sink(&a); }}
            {{ unsigned b = 2; sink(&b); }}
        }}
        int main(void) {{ return 0; }}
    "#
        )
    };
    assert_eq!(
        coalesced_locals(&body("int custom_sj(jmp_buf env);"), "twice", true),
        1,
        "plain callee allows disjoint scopes to share a stack slot"
    );
    assert_eq!(
        coalesced_locals(
            &body("extern int custom_sj(jmp_buf env) __asm__(\"_setjmp\");"),
            "twice",
            true
        ),
        2,
        "asm-label rename to a returns-twice symbol must bar slot sharing"
    );
    assert_eq!(
        coalesced_locals(
            &body("__attribute__((returns_twice)) int custom_sj(jmp_buf env);"),
            "twice",
            true
        ),
        2,
        "leading __attribute__((returns_twice)) must bar slot sharing"
    );
    assert_eq!(
        coalesced_locals(
            &body("int custom_sj(jmp_buf env) __attribute__((returns_twice));"),
            "twice",
            true
        ),
        2,
        "trailing __attribute__((returns_twice)) must bar slot sharing"
    );
}

/// The declarations a `for` initializer and a variable-length array block
/// own are not stated as ending, so their storage keeps the whole
/// function: a VLA's bytes are sp-carved and reclaimed by the block's own
/// bracket, and the `for` scope closes outside `parse_block_stmt`.
#[test]
fn a_vla_block_keeps_its_own_storage() {
    let src = r#"
        void sink(unsigned *p);
        void vla(int n)
        {
            { unsigned a[8]; sink(a); }
            { unsigned b[n]; sink(b); }
        }
        int main(void) { return 0; }
    "#;
    assert_eq!(
        coalesced_locals(src, "vla", true),
        7,
        "the fixed array's four cells stay beside the VLA's bookkeeping"
    );
}

/// `-g` must not change emitted machine code: DWARF tables are
/// appended to the image, never woven into `.text`. The function's
/// disjoint-lifetime locals exercise slot coalescing -- the pass
/// whose debug gate was the only -g/codegen coupling. Emit with
/// debug info on and off for each ELF target and require
/// byte-identical `.text`.
#[cfg(feature = "debuginfo")]
#[test]
fn debug_info_does_not_change_codegen() {
    use crate::{NativeOptions, emit_native_with_options};
    let program = super::compile_str(
        r#"
            int coalesce_me(int n) {
                int a = n + 1, b = n + 2; int s1 = a + b;
                int c = n + 3, d = n + 4; int s2 = c + d;
                int e = n + 5, g = n + 6; int s3 = e + g;
                return s1 + s2 + s3;
            }
            int main() { return coalesce_me(7); }
        "#,
    );
    for &target in super::ELF_TARGETS {
        let emit = |debug: bool| {
            emit_native_with_options(
                &program,
                target,
                NativeOptions::new().with_debug_info(debug),
            )
            .unwrap_or_else(|e| panic!("emit_native({target:?}, debug={debug}): {e}"))
        };
        let with_g = emit(true);
        let without_g = emit(false);
        let text_g = elf64_section(&with_g, ".text").expect(".text in -g image");
        let text_no_g = elf64_section(&without_g, ".text").expect(".text in no-g image");
        assert!(!text_g.is_empty(), ".text must be non-empty");
        assert_eq!(
            text_g,
            text_no_g,
            "-g changed .text for {target:?} ({} vs {} bytes)",
            text_g.len(),
            text_no_g.len()
        );
    }
}

/// PE/COFF orders the export name pointer table lexically: the loader's
/// import binding and GetProcAddress binary-search it, so a table in
/// declaration order resolves names data-dependently (a miss surfaces as
/// STATUS_ENTRYPOINT_NOT_FOUND). Export in non-alphabetical declaration
/// order and byte-walk the emitted directory: the name table must come
/// out sorted with each name's ordinal still selecting its own
/// function's AddressOfFunctions slot.
#[cfg(badc_x86_64)]
#[test]
fn pe_export_name_table_is_lexically_sorted() {
    use crate::badc_backend::linker::{
        emit_x86_64_plt, link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::{
        CompileOptions, Compiler, NativeOptions, OutputKind, Target, emit_native_with_options,
    };
    // Each function carries a unique imm32 marker so the export's
    // resolved address can be tied back to the right body.
    let program = Compiler::with_options(
        "#pragma export(zeta)\n\
         #pragma export(mike)\n\
         #pragma export(alpha)\n\
         int zeta(void) { return 0x5a17aa01; }\n\
         int mike(void) { return 0x5a17aa02; }\n\
         int alpha(void) { return 0x5a17aa03; }\n"
            .to_string(),
        Target::WindowsX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile export TU");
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
        Some("exp.dll"),
    )
    .expect("write DLL");

    let u16a = |o: usize| u16::from_le_bytes(dll[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(dll[o..o + 4].try_into().unwrap());
    let pe = u32a(0x3c) as usize;
    let opt = pe + 24;
    // Section table maps RVAs to file offsets.
    let num_sections = u16a(pe + 6) as usize;
    let opt_size = u16a(pe + 20) as usize;
    let sec_table = pe + 24 + opt_size;
    let rva_to_off = |rva: u32| -> usize {
        for s in 0..num_sections {
            let sh = sec_table + s * 40;
            let va = u32a(sh + 12);
            let vsize = u32a(sh + 8);
            let raw_off = u32a(sh + 20);
            if rva >= va && rva < va + vsize {
                return (raw_off + (rva - va)) as usize;
            }
        }
        panic!("rva {rva:#x} outside every section");
    };
    let cstr_at = |off: usize| -> alloc::string::String {
        let end = dll[off..]
            .iter()
            .position(|&c| c == 0)
            .map_or(off, |n| off + n);
        alloc::string::String::from_utf8_lossy(&dll[off..end]).into_owned()
    };
    // Data directory 0 is the Export Directory (PE32+: opt + 112).
    let edata_rva = u32a(opt + 112);
    assert_ne!(edata_rva, 0, "DLL must carry an export directory");
    let ed = rva_to_off(edata_rva);
    let n_names = u32a(ed + 24) as usize;
    assert_eq!(n_names, 3);
    let funcs_off = rva_to_off(u32a(ed + 28));
    let names_off = rva_to_off(u32a(ed + 32));
    let ords_off = rva_to_off(u32a(ed + 36));

    let names: alloc::vec::Vec<alloc::string::String> = (0..n_names)
        .map(|i| cstr_at(rva_to_off(u32a(names_off + 4 * i))))
        .collect();
    assert_eq!(
        names,
        ["alpha", "mike", "zeta"],
        "name pointer table must be lexically sorted"
    );
    // Ground truth per function: the file offset of its unique marker.
    let marker_off = |imm: u32| -> usize {
        let needle = imm.to_le_bytes();
        let hits: alloc::vec::Vec<usize> = dll
            .windows(4)
            .enumerate()
            .filter(|(_, w)| *w == needle)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(hits.len(), 1, "marker {imm:#x} must be unique");
        hits[0]
    };
    let markers = [
        ("zeta", marker_off(0x5a17aa01)),
        ("mike", marker_off(0x5a17aa02)),
        ("alpha", marker_off(0x5a17aa03)),
    ];
    for (i, name) in names.iter().enumerate() {
        let ordinal = u16a(ords_off + 2 * i) as usize;
        let fn_off = rva_to_off(u32a(funcs_off + 4 * ordinal));
        // The nearest marker at or past the function's entry must be
        // this export's own -- the ordinal table maps name -> body.
        let (owner, _) = markers
            .iter()
            .filter(|&&(_, m)| m >= fn_off)
            .min_by_key(|&&(_, m)| m)
            .expect("a marker must follow the entry");
        assert_eq!(
            owner, name,
            "export `{name}` (ordinal {ordinal}) must resolve to its own body"
        );
    }
}

/// Minimal foreign ET_REL mirroring clang -O2's SSE constant pool: a
/// 4-byte `.rodata` (align 4) followed by `.rodata.cst16` (align 16)
/// holding `mask`, with a global object symbol `c16_mask` on it.
fn foreign_et_rel_with_cst16(mask: &[u8; 16]) -> alloc::vec::Vec<u8> {
    let rodata: [u8; 4] = [1, 2, 3, 4];
    let strtab = b"\0c16_mask\0";
    let shstrtab = b"\0.rodata\0.rodata.cst16\0.symtab\0.strtab\0.shstrtab\0";
    let rodata_off = 64usize;
    let cst16_off = rodata_off + rodata.len();
    let symtab_off = cst16_off + mask.len();
    // Elf64Sym pair: the null symbol, then GLOBAL OBJECT `c16_mask`
    // at offset 0 of section 2 (`.rodata.cst16`).
    let mut symtab = alloc::vec![0u8; 24];
    symtab.extend_from_slice(&1u32.to_le_bytes());
    symtab.push(0x11); // (STB_GLOBAL << 4) | STT_OBJECT
    symtab.push(0);
    symtab.extend_from_slice(&2u16.to_le_bytes());
    symtab.extend_from_slice(&0u64.to_le_bytes());
    symtab.extend_from_slice(&16u64.to_le_bytes());
    let strtab_off = symtab_off + symtab.len();
    let shstr_off = strtab_off + strtab.len();
    let shoff = (shstr_off + shstrtab.len()).next_multiple_of(8);

    let mut out = alloc::vec![0u8; 64];
    out[0..4].copy_from_slice(b"\x7fELF");
    out[4] = 2; // ELFCLASS64
    out[5] = 1; // ELFDATA2LSB
    out[6] = 1; // EV_CURRENT
    out[16..18].copy_from_slice(&1u16.to_le_bytes()); // ET_REL
    out[18..20].copy_from_slice(&62u16.to_le_bytes()); // EM_X86_64
    out[20..24].copy_from_slice(&1u32.to_le_bytes()); // e_version
    out[40..48].copy_from_slice(&(shoff as u64).to_le_bytes());
    out[52..54].copy_from_slice(&64u16.to_le_bytes()); // e_ehsize
    out[58..60].copy_from_slice(&64u16.to_le_bytes()); // e_shentsize
    out[60..62].copy_from_slice(&6u16.to_le_bytes()); // e_shnum
    out[62..64].copy_from_slice(&5u16.to_le_bytes()); // e_shstrndx
    out.extend_from_slice(&rodata);
    out.extend_from_slice(mask);
    out.extend_from_slice(&symtab);
    out.extend_from_slice(strtab);
    out.extend_from_slice(shstrtab);
    out.resize(shoff, 0);
    let mut shdr = |name: u32,
                    ty: u32,
                    flags: u64,
                    off: usize,
                    size: usize,
                    link: u32,
                    info: u32,
                    align: u64,
                    entsize: u64| {
        out.extend_from_slice(&name.to_le_bytes());
        out.extend_from_slice(&ty.to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes()); // sh_addr
        out.extend_from_slice(&(off as u64).to_le_bytes());
        out.extend_from_slice(&(size as u64).to_le_bytes());
        out.extend_from_slice(&link.to_le_bytes());
        out.extend_from_slice(&info.to_le_bytes());
        out.extend_from_slice(&align.to_le_bytes());
        out.extend_from_slice(&entsize.to_le_bytes());
    };
    shdr(0, 0, 0, 0, 0, 0, 0, 0, 0);
    shdr(1, 1, 2, rodata_off, rodata.len(), 0, 0, 4, 0); // .rodata
    shdr(9, 1, 2, cst16_off, mask.len(), 0, 0, 16, 0); // .rodata.cst16
    shdr(23, 2, 0, symtab_off, symtab.len(), 4, 1, 8, 24); // .symtab
    shdr(31, 3, 0, strtab_off, strtab.len(), 0, 0, 1, 0); // .strtab
    shdr(39, 3, 0, shstr_off, shstrtab.len(), 0, 0, 1, 0); // .shstrtab
    out
}

/// `(sh_addr, sh_offset)` of the named section in an ELF64 image.
fn elf64_shdr_addr_off(b: &[u8], want: &str) -> Option<(u64, u64)> {
    let u16a = |o: usize| u16::from_le_bytes(b[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let u64a = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let shoff = u64a(0x28) as usize;
    let shentsize = u16a(0x3a) as usize;
    let shnum = u16a(0x3c) as usize;
    let shstrndx = u16a(0x3e) as usize;
    let str_off = u64a(shoff + shstrndx * shentsize + 0x18) as usize;
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        let name_off = str_off + u32a(sh) as usize;
        let end = b[name_off..]
            .iter()
            .position(|&c| c == 0)
            .map_or(name_off, |n| name_off + n);
        if &b[name_off..end] == want.as_bytes() {
            return Some((u64a(sh + 0x10), u64a(sh + 0x18)));
        }
    }
    None
}

/// A foreign object's `.rodata.cst16`-style section (sh_addralign 16, an
/// SSE constant pool) must keep its alignment through the family
/// concatenation, the unit merge, and the final image placement:
/// legacy-SSE aligned loads (`xorps`/`movaps`) fault on a misaligned
/// operand. Link the foreign object after a badc unit and check the
/// constant's final vaddr.
#[cfg(badc_x86_64)]
#[test]
fn foreign_cst16_section_lands_sixteen_aligned_in_image() {
    use crate::badc_backend::linker::{
        emit_x86_64_plt, link_native_objects, parse_native_elf, write_native_image_from_merged,
    };
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let mask: [u8; 16] = [
        0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xab, 0xac, 0xad, 0xae,
        0xaf,
    ];
    let foreign = parse_native_elf(&foreign_et_rel_with_cst16(&mask)).expect("parse foreign");
    // Both sections are read-only, so they join the rodata stream.
    assert_eq!(foreign.rodata_align, 16, "sh_addralign must be recorded");
    // Intra-object: the 4-byte `.rodata` ahead forces 12 bytes of pad.
    assert_eq!(&foreign.rodata[16..32], &mask);

    // A badc unit with an import so the image carries `.dynamic` and a
    // non-empty `.got` ahead of `.data` (the placement the alignment
    // rounding must correct).
    let program = super::compile_str_bare(
        "#pragma dylib(libc, \"libc.so.6\")\n\
         #pragma binding(libc::puts, \"puts\")\n\
         int puts(const char *s); \
         int main(void) { return puts(\"x\"); }",
    );
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let tu = parse_native_elf(&bytes).expect("parse TU");
    let mut merged = link_native_objects(&[tu, foreign]).expect("link");
    assert_eq!(merged.data_align, 16, "merge must carry the max alignment");
    let sym_value = merged
        .defined
        .get("c16_mask")
        .expect("foreign data symbol must survive the merge")
        .value;
    assert_eq!(sym_value % 16, 0, "merged .data offset must stay aligned");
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
    // The constant is read-only, so the image places it in `.rodata`;
    // `sym_value` is its offset in the merged data-byte space, whose
    // read-only prefix starts at that section.
    let (ro_addr, ro_off) = elf64_shdr_addr_off(&exe, ".rodata").expect(".rodata section header");
    assert_eq!(
        (ro_addr + sym_value) % 16,
        0,
        "the 16-byte constant's runtime address must be 16-aligned"
    );
    let at = (ro_off + sym_value) as usize;
    assert_eq!(
        &exe[at..at + 16],
        &mask,
        "the constant's bytes must land at the placed offset"
    );
}

/// A constant controlling expression in a `?:` or `if` selects one
/// arm at translation time (C99 6.5.15 / 6.8.4.1); the walker emits
/// only that arm, so a dead arm's call -- and the undefined-symbol
/// reference it would carry into the object -- never reaches the SSA,
/// at -O0 too. A non-constant condition must still emit both arms.
#[test]
fn constant_condition_drops_dead_branch_call() {
    use crate::badc_codegen::ir::Inst;
    use crate::{Compiler, Target};
    let target = Target::LinuxAarch64;
    let program = Compiler::with_target(
        "extern int dead_sink(int); \
         int t_false(int x){ return 0 ? dead_sink(x) : x + 1; } \
         int t_true(int x){ return 1 ? x + 2 : dead_sink(x); } \
         int if_zero(int x){ if (0) { dead_sink(x); } return x + 3; } \
         int if_else(int x){ if (0) return dead_sink(x); else return x + 4; } \
         int short_circuit(int x){ return (1 && 0) ? dead_sink(x) : x + 5; } \
         int cast_zero(int x){ return (char)256 ? dead_sink(x) : x + 6; } \
         int runtime_cond(int c, int x){ return c ? dead_sink(x) : x + 7; } \
         int main(void){ return 0; }"
            .to_string(),
        target,
    )
    .compile()
    .expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa");
    let has_call = |name: &str| -> bool {
        let f = funcs
            .iter()
            .find(|f| f.name == name)
            .unwrap_or_else(|| panic!("function `{name}` not produced"));
        f.insts.iter().any(|i| {
            matches!(
                i,
                Inst::Call { .. } | Inst::CallExt { .. } | Inst::CallIndirect { .. }
            )
        })
    };
    for name in [
        "t_false",
        "t_true",
        "if_zero",
        "if_else",
        "short_circuit",
        "cast_zero",
    ] {
        assert!(
            !has_call(name),
            "{name}: constant-condition fold must not emit the dead-branch call"
        );
    }
    // The fold fires only on compile-time constants: a runtime
    // condition still evaluates and calls into its selected arm.
    assert!(
        has_call("runtime_cond"),
        "runtime_cond: a non-constant condition must still emit the call"
    );
}

/// A constant struct-field offset folds into the displacement of a
/// floating-point load and store, and the AArch64 emit carries that
/// displacement into the immediate-offset encoding. The load side used
/// to hard-code offset 0 while the store side honored it, masked only
/// by the fold declining FP kinds.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn aarch64_fp_access_folds_constant_displacement() {
    use crate::badc_codegen::ir::{Inst, LoadKind, StoreKind};
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    let target = Target::LinuxAarch64;
    let program = Compiler::with_target(
        "struct s { long tag; float f; double d; }; \
         float rf(struct s *p) { return p->f; } \
         double rd(struct s *p) { return p->d; } \
         void wd(struct s *p) { p->d = p->d + 0.5; } \
         int main(void) { return 0; }"
            .to_string(),
        target,
    )
    .compile()
    .expect("compile");
    let mut funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
            .expect("ssa");
    crate::badc_codegen::passes::index_fold::run(&mut funcs);
    let mut f32_load = false;
    let mut f64_load = false;
    let mut f64_store = false;
    for inst in funcs.iter().flat_map(|f| f.insts.iter()) {
        match inst {
            Inst::Load {
                disp: 8,
                kind: LoadKind::F32,
                ..
            } => f32_load = true,
            Inst::Load {
                disp: 16,
                kind: LoadKind::F64,
                ..
            } => f64_load = true,
            Inst::Store {
                disp: 16,
                kind: StoreKind::F64,
                ..
            } => f64_store = true,
            _ => {}
        }
    }
    assert!(f32_load, "p->f must fold to Load {{ disp: 8, F32 }}");
    assert!(f64_load, "p->d must fold to Load {{ disp: 16, F64 }}");
    assert!(
        f64_store,
        "p->d = ... must fold to Store {{ disp: 16, F64 }}"
    );
    let obj = emit_native_with_options(
        &program,
        target,
        NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        },
    )
    .expect("emit relocatable");
    let text = elf64_section(&obj, ".text").expect(".text");
    let words = || {
        text.as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
    };
    // Unsigned-offset FP loads/stores scale the immediate by the access
    // width, so #8 (F32) and #16 (F64) both encode imm12 = 2. Register
    // fields are masked out.
    let imm2 = |w: u32, class: u32| (w & 0xFFC0_0000) == class && (w >> 10) & 0xFFF == 2;
    assert!(
        words().any(|w| imm2(w, 0xBD40_0000)),
        "expected `ldr s, [xN, #8]` for the folded F32 load"
    );
    assert!(
        words().any(|w| imm2(w, 0xFD40_0000)),
        "expected `ldr d, [xN, #16]` for the folded F64 load"
    );
    assert!(
        words().any(|w| imm2(w, 0xFD00_0000)),
        "expected `str d, [xN, #16]` for the folded F64 store"
    );
}

/// An outgoing-argument area wider than the 12-bit add/sub immediate
/// joins the frame, so the prologue's allocation splits into the
/// page-step + remainder pair its wide-frame path uses. 261 by-value
/// 16-byte structs leave 257 on the AAPCS64 stack: 257 * 16 = 4112 =
/// 4096 + 16 bytes. The raw encoder used to fold 4112 into the
/// `lsl #12` bit and adjust SP by 65536 instead.
#[cfg(badc_aarch64)]
#[test]
fn aarch64_frame_reserves_wide_outgoing_area_once() {
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    let mut src = String::from("struct pair { long a; long b; };\nstatic struct pair g[261];\n");
    src.push_str("long take(");
    for i in 0..261 {
        src.push_str(&format!("struct pair p{i}"));
        src.push_str(if i < 260 { ", " } else { ");\n" });
    }
    src.push_str("long caller(void) { return take(");
    for i in 0..261 {
        src.push_str(&format!("g[{i}]"));
        src.push_str(if i < 260 { ", " } else { "); }\n" });
    }
    src.push_str("int main(void) { return (int)caller(); }\n");
    let program = Compiler::with_target(src, Target::LinuxAarch64)
        .compile()
        .expect("compile");
    let obj = emit_native_with_options(
        &program,
        Target::LinuxAarch64,
        NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new()
        },
    )
    .expect("emit relocatable");
    let text = elf64_section(&obj, ".text").expect(".text");
    let entry = elf_func_value(&obj, "caller").expect("caller symbol") as usize;
    let size = elf_func_symbols(&obj)
        .into_iter()
        .find(|(n, _)| n == "caller")
        .map(|(_, s)| s as usize)
        .expect("caller size");
    let body = &text[entry..(entry + size).min(text.len())];
    let words: alloc::vec::Vec<u32> = body
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    // The 4112-byte outgoing area joins the frame, so the prologue's
    // allocation takes the wide path -- one `sub sp, sp, #N, lsl #12` page
    // step and one plain residual `sub sp, sp, #imm` -- and the epilogue's
    // mirror pair of `add sp` is the only other sp adjustment: the call
    // site moves sp neither before nor after its `bl`.
    let call = words
        .iter()
        .position(|&w| w & 0xFC00_0000 == 0x9400_0000)
        .expect("caller's bl");
    let (before, after) = words.split_at(call);
    let sp_imm = |base: u32, shifted: bool| {
        move |&&w: &&u32| {
            w & 0xFF80_0000 == base && w & 0x3FF == 0x3FF && (w & 0x40_0000 != 0) == shifted
        }
    };
    for (part, base, what) in [
        (before, 0xD100_0000, "sub sp before the call"),
        (after, 0x9100_0000, "add sp after the call"),
    ] {
        let page_step = part.iter().filter(sp_imm(base, true)).count();
        let residual = part.iter().filter(sp_imm(base, false)).count();
        assert_eq!((page_step, residual), (1, 1), "{what}: {words:08x?}");
    }
    for (part, base, what) in [
        (after, 0xD100_0000, "sub sp after the call"),
        (before, 0x9100_0000, "add sp before the call"),
    ] {
        let n = part.iter().filter(sp_imm(base, true)).count()
            + part.iter().filter(sp_imm(base, false)).count();
        assert_eq!(n, 0, "{what}: {words:08x?}");
    }
    // The area puts the callee-saved registers past the pair forms' reach:
    // the saves and the restores address them through x16 = sp + 4112
    // (`add x16, sp, #1, lsl #12; add x16, x16, #16`).
    let x16_base = |part: &[u32]| part.windows(2).any(|p| p == [0x9140_07F0, 0x9100_4210]);
    let pair_off_x16 = |part: &[u32], load: u32| {
        part.iter()
            .any(|&w| w & 0xFFC0_0000 == 0xA900_0000 | load && (w >> 5) & 31 == 16)
    };
    assert!(
        x16_base(before)
            && pair_off_x16(before, 0)
            && x16_base(after)
            && pair_off_x16(after, 1 << 22),
        "saved registers through x16: {words:08x?}"
    );
    // The raw-encoder overflow artifact: 4112 << 10 sets the shift bit
    // and leaves imm12 = 16, i.e. a 65536-byte adjustment.
    for word in [0xD140_43FFu32, 0x9140_43FF] {
        assert!(
            !words.contains(&word),
            "caller must not adjust SP by 65536 (mis-encoded 4112): {word:#010x}"
        );
    }
}

/// Build the walker SSA for `src` (a `main` is appended so it links)
/// and return the named function.
fn ssa_func_named(src: &str, name: &str) -> crate::badc_codegen::ir::FunctionSsa {
    use crate::Target;
    use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
    let src = format!("{src}\nint main(void) {{ return 0; }}\n");
    let program = crate::Compiler::new(super::with_prelude(&src))
        .compile()
        .expect("compile");
    let funcs =
        produce_ssa_funcs(&program, Target::host(), false, true).expect("produce_ssa_funcs");
    funcs
        .into_iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("function `{name}` not found"))
}

/// A by-value aggregate argument is the address of the caller's copy
/// while the callee's parameter list is in scope; with no list the walker
/// falls back to loading the object's single eightbyte into a machine
/// word. A redeclaration through the function's own type keeps the list
/// (C99 6.2.7p4), so the site stays in address form.
#[test]
fn redeclared_callee_keeps_aggregate_argument_in_address_form() {
    use crate::badc_codegen::ir::Inst;
    let f = ssa_func_named(
        "typedef struct { unsigned val; } wrap;\n\
         unsigned take(wrap w);\n\
         unsigned take(wrap w) { return w.val; }\n\
         extern typeof(take) take;\n\
         unsigned caller(wrap w) { return take(w); }\n",
        "caller",
    );
    let args = f
        .insts
        .iter()
        .find_map(|i| match i {
            Inst::Call { call, .. } => {
                let CallOperands { args, .. } = &**call;
                Some(args.clone())
            }
            _ => None,
        })
        .expect("a call in `caller`");
    assert_eq!(args.len(), 1, "one argument: {args:?}");
    let operand = &f.insts[args[0] as usize];
    assert!(
        matches!(operand, Inst::LocalAddr(_)),
        "aggregate argument must be the copy's address, got {operand:?}"
    );
}

/// C99 6.3.1.4: `(float)n` converts the integer directly to single
/// precision. The walker emits a single `FpCast(IntToFp)` whose result
/// is f32-marked -- no `IntToFp`-to-double followed by an `F64ToF32`
/// narrowing (the double-then-narrow pair the direct path removes).
#[test]
fn int_to_float_lowers_to_single_precision_fpcast() {
    use crate::badc_codegen::ir::{FpCastKind, Inst};
    let f = ssa_func_named("float f(int n) { return (float)n; }", "f");
    let mut int_to_fp = None;
    for (i, inst) in f.insts.iter().enumerate() {
        if let Inst::FpCast { kind, .. } = inst {
            assert!(
                !matches!(kind, FpCastKind::F32ToF64 | FpCastKind::F64ToF32),
                "unexpected float<->double hop in a direct int->float cast"
            );
            assert!(int_to_fp.is_none(), "expected exactly one FpCast");
            int_to_fp = Some(i);
        }
    }
    let idx = int_to_fp.expect("an IntToFp cast");
    assert!(
        matches!(
            f.insts[idx],
            Inst::FpCast {
                kind: FpCastKind::IntToFp,
                ..
            }
        ),
        "the cast is IntToFp"
    );
    assert_eq!(
        f.f32_values.get(idx),
        Some(&true),
        "the IntToFp result is single-precision so emit picks scvtf s / cvtsi2ss"
    );
}

/// C99 6.3.1.4: `(int)f` on a `float` truncates directly. The walker
/// emits a single `FpCast(FpToInt)` reading the f32-marked source -- no
/// `F32ToF64` widen bracketing the conversion.
#[test]
fn float_to_int_lowers_to_direct_fpcast() {
    use crate::badc_codegen::ir::{FpCastKind, Inst};
    let f = ssa_func_named("int g(float x) { return (int)x; }", "g");
    let mut fp_to_int = None;
    for (i, inst) in f.insts.iter().enumerate() {
        if let Inst::FpCast { kind, value } = inst {
            assert!(
                !matches!(kind, FpCastKind::F32ToF64 | FpCastKind::F64ToF32),
                "unexpected float<->double hop in a direct float->int cast"
            );
            assert!(matches!(kind, FpCastKind::FpToInt), "the cast is FpToInt");
            assert_eq!(
                f.f32_values.get(*value as usize),
                Some(&true),
                "the source is single-precision so emit picks fcvtzs s / cvttss2si"
            );
            fp_to_int = Some(i);
        }
    }
    assert!(fp_to_int.is_some(), "expected an FpToInt cast");
}

/// C99 6.6: `(float)K` / `(double)K` of an integer literal folds to the
/// converted floating constant at build time -- no runtime `FpCast`,
/// so no int-register-to-FP conversion is materialized.
#[test]
fn int_const_cast_to_float_folds_to_imm() {
    use crate::badc_codegen::ir::Inst;
    for (src, name, want_f32) in [
        ("float h(void) { return (float)6; }", "h", true),
        ("double d(void) { return (double)6; }", "d", false),
    ] {
        let f = ssa_func_named(src, name);
        assert!(
            !f.insts.iter().any(|i| matches!(i, Inst::FpCast { .. })),
            "{name}: a constant cast must not leave a runtime FpCast"
        );
        // The returned value is an f32-marked (float) / plain (double)
        // Imm carrying the converted bit pattern. A function without marked
        // values has no marks.
        let is_f32 = |i: usize| f.f32_values.get(i) == Some(&true);
        let mut insts = f.insts.iter().enumerate();
        let found = insts.any(|(i, inst)| matches!(inst, Inst::Imm(_)) && is_f32(i) == want_f32);
        assert!(found, "{name}: expected a folded floating Imm constant");
    }
}

/// x86_64: an int->float convert emits an `xorps` of the destination
/// (dependency break) before `cvtsi2ss`, and the direct single-precision
/// convert means no `cvtss2sd` / `cvtsd2ss` (opcode `0F 5A`) double hop.
#[cfg(badc_x86_64)]
#[test]
fn x64_int_to_float_breaks_dep_and_avoids_double_hop() {
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    let program = Compiler::with_target(
        String::from("float f(int n) { return (float)n; }\nint main(void){return 0;}"),
        Target::LinuxX64,
    )
    .compile()
    .expect("compile");
    let obj = emit_native_with_options(
        &program,
        Target::LinuxX64,
        NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new()
        },
    )
    .expect("emit relocatable");
    let text = elf64_section(&obj, ".text").expect(".text");
    let entry = elf_func_value(&obj, "f").expect("f symbol") as usize;
    let size = elf_func_symbols(&obj)
        .into_iter()
        .find(|(n, _)| n == "f")
        .map(|(_, s)| s as usize)
        .expect("f size");
    let body = &text[entry..(entry + size).min(text.len())];
    // `xorps xmm0, xmm0` = 0F 57 C0 (dependency break).
    let has_xorps = body.windows(3).any(|w| w == [0x0F, 0x57, 0xC0]);
    assert!(
        has_xorps,
        "expected an xorps dep-break before cvtsi2ss: {body:02x?}"
    );
    // `cvtsi2ss xmm, r64` = F3 REX.W 0F 2A (direct single convert).
    let has_cvtsi2ss = body
        .windows(4)
        .any(|w| w[0] == 0xF3 && w[1] & 0xF8 == 0x48 && w[2] == 0x0F && w[3] == 0x2A);
    assert!(
        has_cvtsi2ss,
        "expected cvtsi2ss (direct int->single): {body:02x?}"
    );
    // `0F 5A` is cvtss2sd / cvtsd2ss -- the double-then-narrow hop that
    // the direct path removes.
    let has_hop = body.windows(2).any(|w| w == [0x0F, 0x5A]);
    assert!(
        !has_hop,
        "unexpected float<->double convert (double hop): {body:02x?}"
    );
}

/// A relocatable Linux unit surfaces its `_Thread_local` layout to an
/// external linker: STT_TLS symbols for the defined globals (UNDEF for
/// the externs) and standard relocations at each access site, so several
/// units' TLS blocks merge with per-symbol offsets. Without them every
/// unit's baked single-unit offsets alias onto the merged block's first
/// slots and the units clobber each other. The unit's own thread-locals
/// take the local-exec relocations against its TLS sections; an extern
/// one, which a shared library may define, the initial-exec ones against
/// its symbol.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn relocatable_elf_reads_own_thread_locals_local_exec_and_others_initial_exec() {
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    // R_AARCH64_TLSLE_ADD_TPREL_HI12 / _LO12_NC, R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21 /
    // _LD64_GOTTPREL_LO12_NC; R_X86_64_TPOFF32, R_X86_64_GOTTPOFF.
    for (target, local_exec, initial_exec) in [
        (Target::LinuxAarch64, &[549u32, 551][..], &[541u32, 542][..]),
        (Target::LinuxX64, &[23u32][..], &[22u32][..]),
    ] {
        let src = "_Thread_local long counter = 7;\n\
                   static _Thread_local long private_counter = 9;\n\
                   extern _Thread_local long other;\n\
                   long bump(void) { counter += other + private_counter; return counter; }\n\
                   int main(void) { return (int)bump(); }\n";
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .unwrap();
        let obj = emit_native_with_options(
            &program,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new()
            },
        )
        .expect("emit relocatable");
        let symtab = elf64_section(&obj, ".symtab").expect(".symtab");
        let strtab = elf64_section(&obj, ".strtab").expect(".strtab");
        let name_at = |off: usize| {
            let end = strtab[off..].iter().position(|b| *b == 0).unwrap() + off;
            core::str::from_utf8(&strtab[off..end]).unwrap()
        };
        // Each TLS relocation's type, by the name of the symbol it names:
        // `other`, or a section symbol's empty name.
        let rela = elf64_section(&obj, ".rela.text").expect(".rela.text");
        let mut types: std::collections::BTreeMap<&str, std::collections::BTreeSet<u32>> =
            Default::default();
        for e in rela.as_chunks::<24>().0.iter() {
            let r_info = u64::from_le_bytes(e[8..16].try_into().unwrap());
            let rtype = (r_info & 0xffff_ffff) as u32;
            let sym = &symtab[(r_info >> 32) as usize * 24..][..24];
            let name = name_at(u32::from_le_bytes(sym[0..4].try_into().unwrap()) as usize);
            if local_exec.contains(&rtype) || initial_exec.contains(&rtype) {
                types.entry(name).or_default().insert(rtype);
            }
        }
        assert_eq!(
            types,
            [
                ("", local_exec.iter().copied().collect()),
                ("other", initial_exec.iter().copied().collect())
            ]
            .into_iter()
            .collect(),
            "{target:?}"
        );
        let (mut saw_counter, mut saw_other_undef, mut saw_private) = (false, false, false);
        for e in symtab.as_chunks::<24>().0.iter() {
            let st_name = u32::from_le_bytes(e[0..4].try_into().unwrap()) as usize;
            let st_info = e[4];
            let st_shndx = u16::from_le_bytes(e[6..8].try_into().unwrap());
            if st_info & 0xf != 6 {
                continue;
            }
            match name_at(st_name) {
                "counter" => {
                    assert_ne!(st_shndx, 0, "{target:?}: `counter` must be defined STT_TLS");
                    assert_eq!(st_info >> 4, 1, "{target:?}: `counter` binds STB_GLOBAL");
                    saw_counter = true;
                }
                "private_counter" => {
                    assert_ne!(st_shndx, 0, "{target:?}: `private_counter` is defined");
                    assert_eq!(
                        st_info >> 4,
                        0,
                        "{target:?}: a `static` thread-local binds STB_LOCAL"
                    );
                    saw_private = true;
                }
                "other" => {
                    assert_eq!(st_shndx, 0, "{target:?}: `other` must be UNDEF STT_TLS");
                    saw_other_undef = true;
                }
                _ => {}
            }
        }
        assert!(
            saw_counter && saw_other_undef && saw_private,
            "{target:?}: missing STT_TLS symtab entries (counter={saw_counter}, \
             other={saw_other_undef}, private_counter={saw_private})"
        );
        // ELF requires every STB_LOCAL entry to precede the first
        // non-local one, which `.symtab`'s sh_info points at.
        let bindings: Vec<u8> = symtab
            .as_chunks::<24>()
            .0
            .iter()
            .map(|e| e[4] >> 4)
            .collect();
        assert!(
            bindings.windows(2).all(|w| !(w[0] != 0 && w[1] == 0)),
            "{target:?}: an STB_LOCAL symbol follows a non-local one"
        );
    }
}

/// A `_Thread_local` access whose destination spills. Under a two-GPR
/// pool the allocator places the `TlsAddr` result in a frame slot, and
/// each aarch64 sequence must materialize it through a scratch and store
/// it, as the other address-producing lowerings do. Refusing the place
/// fails the build only under the pressure caps, which is the register
/// matrix rather than a default run.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn thread_local_address_lowers_with_a_spilled_destination() {
    use crate::badc_codegen::ssa::reg_alloc::with_pool_size_override;
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = super::with_prelude(&super::load_fixture("thread_local_address_per_thread.c"));
    for target in [
        Target::LinuxAarch64,
        Target::WindowsAarch64,
        Target::MacOSAarch64,
    ] {
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .unwrap();
        with_pool_size_override(2, 2, || {
            emit_native_with_options(
                &program,
                target,
                NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    ..NativeOptions::new().with_optimize()
                },
            )
            .unwrap_or_else(|e| panic!("{target:?}: spilled TlsAddr destination: {e}"));
        });
    }
}

/// Every internal-linkage data object -- a file-scope `static`, a
/// block-scope static (`name.N`), the C99 6.4.2.2 `__func__` array and
/// a compound literal with static storage duration -- reaches the
/// relocatable object under its own `STB_LOCAL` `STT_OBJECT` symbol,
/// with the storage's section, offset and size. Without one, a tool
/// attributing an address to a symbol names the nearest preceding
/// global instead.
#[test]
fn internal_linkage_data_objects_are_named_by_local_symbols() {
    use crate::badc_backend::object::elf_abi::{SHT_SYMTAB, STB_LOCAL, STT_OBJECT};
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    let src = "static const int s_const_scalar = 7;\n\
               static int s_mut_scalar = 11;\n\
               int g_global = 3;\n\
               struct P { int a, b, c; };\n\
               struct P *pp = &(struct P){ 1, 2, 3 };\n\
               const char *who(void) { return __func__; }\n\
               int *bump(void) { static int local_mut = 28; return &local_mut; }\n\
               int rd(void) { return s_const_scalar + s_mut_scalar; }\n\
               int main(void) { return rd() + *bump() + who()[0] + pp->a; }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("compile");
        let obj = emit_native_with_options(
            &program,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new()
            },
        )
        .expect("emit relocatable");
        let headers = elf64_section_headers(&obj);
        let records = elf64_symbol_records(&obj);
        // (name, section, size): `__func__` is `char[4]` for "who",
        // the literal is one `struct P`.
        for (name, section, size) in [
            ("s_const_scalar", ".rodata", 4u64),
            ("s_mut_scalar", ".data", 4),
            ("local_mut.0", ".data", 4),
            ("__func__.0", ".rodata", 4),
            ("__compound.0", ".data", 12),
        ] {
            let (_, st_info, st_shndx, _, st_size) = records
                .iter()
                .find(|(n, ..)| n == name)
                .unwrap_or_else(|| panic!("{target:?}: `{name}` missing from .symtab"));
            assert_eq!(
                (st_info >> 4, st_info & 0xf),
                (STB_LOCAL, STT_OBJECT),
                "{target:?}: `{name}` must bind STB_LOCAL STT_OBJECT"
            );
            assert_eq!(*st_size, size, "{target:?}: `{name}` st_size");
            assert_eq!(
                headers[*st_shndx as usize].0, section,
                "{target:?}: `{name}` section"
            );
        }
        // The external object keeps its global binding beside them.
        let g = records.iter().find(|(n, ..)| n == "g_global").expect("g");
        assert_eq!(g.1 >> 4, 1, "{target:?}: `g_global` stays STB_GLOBAL");
        // ELF requires every local to precede the first non-local, and
        // `.symtab`'s sh_info to name that first non-local.
        let first_global = records
            .iter()
            .position(|(_, info, ..)| info >> 4 != STB_LOCAL)
            .expect("a global symbol");
        assert!(
            records[first_global..]
                .iter()
                .all(|(_, info, ..)| info >> 4 != STB_LOCAL),
            "{target:?}: an STB_LOCAL symbol follows a non-local one"
        );
        let sh_info = headers
            .iter()
            .find(|(n, ty, ..)| n == ".symtab" && *ty == SHT_SYMTAB)
            .expect(".symtab header")
            .4;
        assert_eq!(
            sh_info as usize, first_global,
            "{target:?}: .symtab sh_info must name the first non-local symbol"
        );
    }
}

/// Every undefined reference is untyped -- an extern array, an
/// address-taken function and a plain call all reach `.symtab` as
/// `STT_NOTYPE` `SHN_UNDEF`, only `extern _Thread_local` is typed
/// (`STT_TLS`). A linker adopts a typed UNDEF onto an untyped
/// definition, so `STT_OBJECT` on a reference to an assembly code
/// label retypes it in the linked image and objdump renders the
/// label's range as data. The distinction rides the vendor note.
#[test]
fn undefined_references_stay_untyped() {
    use crate::badc_backend::object::elf_abi::{STT_NOTYPE, STT_TLS};
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    let src = "extern char ext_array[];\n\
               extern void ext_fn_addr(void);\n\
               extern void ext_fn_call(void);\n\
               extern _Thread_local int ext_tls;\n\
               unsigned long f(void) {\n\
                   ext_fn_call();\n\
                   return (unsigned long)ext_array + (unsigned long)ext_fn_addr\n\
                       + (unsigned long)ext_tls;\n\
               }\n\
               int main(void) { return (int)f(); }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("compile");
        let obj = emit_native_with_options(
            &program,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new()
            },
        )
        .expect("emit relocatable");
        let records = elf64_symbol_records(&obj);
        for (name, want) in [
            ("ext_array", STT_NOTYPE),
            ("ext_fn_addr", STT_NOTYPE),
            ("ext_fn_call", STT_NOTYPE),
            ("ext_tls", STT_TLS),
        ] {
            let hits: alloc::vec::Vec<_> = records.iter().filter(|(n, ..)| n == name).collect();
            assert_eq!(
                hits.len(),
                1,
                "{target:?}: one `.symtab` entry for `{name}`"
            );
            let (_, st_info, st_shndx, _, _) = hits[0];
            assert_eq!(*st_shndx, 0, "{target:?}: `{name}` is undefined");
            assert_eq!(st_info & 0xf, want, "{target:?}: `{name}` symbol type");
        }
        // The note channel carries what the symbol type no longer does.
        // It names the sites that materialize an address -- the data
        // object, and an address-taken function, which shares that
        // lowering -- and not a call site, which binds to a stub.
        let parsed = crate::badc_backend::linker::parse_native_object(&obj).expect("parse object");
        assert!(
            parsed.extern_data_names.iter().any(|n| n == "ext_array"),
            "{target:?}: the data reference is named by NT_BADC_EXTERN_DATA"
        );
        assert!(
            parsed.extern_data_names.iter().any(|n| n == "ext_fn_addr"),
            "{target:?}: an address-taken function shares the data lowering"
        );
        assert!(
            !parsed.extern_data_names.iter().any(|n| n == "ext_fn_call"),
            "{target:?}: a call site is not an address materialization"
        );
    }
}

/// A thread-local relocation in assembly names the variable's own
/// `STT_TLS` symbol: a defined one, internal linkage included, and an
/// import only assembly reaches, which GNU as types `STT_TLS` and GNU ld
/// requires of a reference to a thread-local definition.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "assembler"))]
#[test]
fn asm_thread_local_relocations_name_tls_symbols() {
    use crate::badc_backend::object::elf_abi::{STB_GLOBAL, STB_LOCAL, STT_TLS};
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    let decls = "extern _Thread_local int ext_tls;\n\
                 __attribute__((used)) static _Thread_local int loc_tls = 1;\n\
                 _Thread_local int glob_tls;\n";
    let x64 = "__asm__(\".text\\n.globl xf\\nxf:\\n\
               movq ext_tls@GOTTPOFF(%rip), %rax\\n\
               movl %fs:loc_tls@TPOFF, %eax\\n\
               movl %fs:glob_tls@TPOFF, %eax\\nret\\n\");\n";
    let a64 = "__asm__(\".text\\n.globl xf\\nxf:\\n\
               adrp x0, :gottprel:ext_tls\\n\
               ldr x0, [x0, :gottprel_lo12:ext_tls]\\n\
               add x0, x0, :tprel_lo12_nc:loc_tls\\n\
               add x0, x0, :tprel_hi12:glob_tls\\nret\\n\");\n";
    for (target, asm) in [(Target::LinuxX64, x64), (Target::LinuxAarch64, a64)] {
        let src = alloc::format!("{decls}{asm}int main(void) {{ return glob_tls; }}\n");
        let program = Compiler::with_target(src, target)
            .compile()
            .expect("compile");
        let obj = emit_native_with_options(
            &program,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new()
            },
        )
        .expect("emit relocatable");
        let records = elf64_symbol_records(&obj);
        for (name, bind, defined) in [
            ("ext_tls", STB_GLOBAL, false),
            ("loc_tls", STB_LOCAL, true),
            ("glob_tls", STB_GLOBAL, true),
        ] {
            let hits: alloc::vec::Vec<_> = records.iter().filter(|(n, ..)| n == name).collect();
            assert_eq!(
                hits.len(),
                1,
                "{target:?}: one `.symtab` entry for `{name}`"
            );
            let (_, st_info, st_shndx, _, _) = hits[0];
            assert_eq!(*st_shndx != 0, defined, "{target:?}: `{name}` definition");
            assert_eq!(st_info & 0xf, STT_TLS, "{target:?}: `{name}` symbol type");
            assert_eq!(st_info >> 4, bind, "{target:?}: `{name}` binding");
        }
    }
}

/// `.section name,...,unique,N` is a section apart from every other of its
/// name, one per ID, which keeps the bytes clang writes there (a string
/// literal beside an array placed in the section by attribute) out of the
/// section without the ID.
#[cfg(feature = "assembler")]
#[test]
fn asm_unique_sections_stay_apart() {
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    let src = "__asm__(\".section .t.prel,\\\"aw\\\",@progbits\\n.byte 1\\n\
               .section .t.prel,\\\"aMS\\\",@progbits,1,unique,1\\n.asciz \\\"s\\\"\\n\
               .section .t.prel,\\\"aw\\\",@progbits,unique,2\\n.byte 2\\n\
               .section .t.prel,\\\"aw\\\",@progbits\\n.byte 3\\n\
               .section .t.prel,\\\"aw\\\",@progbits,unique,2\\n.byte 4\\n.text\\n\");\n\
               int main(void) { return 0; }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("compile");
        let obj = emit_native_with_options(
            &program,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new()
            },
        )
        .expect("emit relocatable");
        let bodies: alloc::vec::Vec<&[u8]> = (elf64_section_headers(&obj).into_iter())
            .filter(|(n, ..)| n == ".t.prel")
            .map(|(_, _, off, size, _)| &obj[off as usize..(off + size) as usize])
            .collect();
        assert_eq!(bodies, [&[1u8, 3][..], b"s\0", &[2, 4]], "{target:?}");
    }
}

/// A `_Bool` returned by a callee defined in another unit is only
/// defined in the low byte per the psABI; a caller's test of it (`!f()`
/// / `if (f())`) must read the low byte only, or garbage high bits (e.g.
/// a gcc `sete %al` with no zero-extend) make the branch go the wrong
/// way. Regression for a cross-unit `_Bool`-returning call whose `!f()`
/// test took the wrong branch on garbage high bits.
#[cfg(badc_x86_64)]
#[test]
fn external_bool_return_is_masked_before_branch() {
    crate::badc_codegen::ssa::reg_alloc::with_default_registers(|| {
        use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
        let src = "int _Bool_ext(void);\n\
                   extern _Bool other(void);\n\
                   int main(void) { return other() ? 7 : 3; }\n";
        let program = Compiler::with_target(src.to_string(), Target::LinuxX64)
            .compile()
            .unwrap();
        let obj = emit_native_with_options(
            &program,
            Target::LinuxX64,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new()
            },
        )
        .expect("emit relocatable");
        let text = elf64_section(&obj, ".text").expect(".text");
        // The branch reads the low byte of the bool return only: `and $0xff,
        // %rax` ahead of a full test (the accumulator form 48 25 ff 00 00 00, or
        // the 81 /4 form 48 81 e0 ff 00 00 00 of another register), or the
        // `test $0xff, %al` (a8 ff) a mask fuses into when the branch alone
        // reads it, followed by `je` / `jne`.
        let masks = text
            .windows(6)
            .any(|w| w == [0x48, 0x25, 0xff, 0x00, 0x00, 0x00])
            || text
                .windows(7)
                .any(|w| w == [0x48, 0x81, 0xe0, 0xff, 0x00, 0x00, 0x00])
            || text
                .windows(3)
                .any(|w| w[..2] == [0xa8, 0xff] && matches!(w[2], 0x74 | 0x75 | 0x0f));
        assert!(
            masks,
            "expected the external _Bool return to be masked to its low byte before use"
        );
    })
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn naked_function_emits_body_only() {
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    // A `__attribute__((naked))` function's machine code is exactly its
    // inline-asm body -- no prologue (push rbp), no epilogue, no synthetic
    // return -- so an interrupt service routine can end in `iretq`.
    let src = "__attribute__((naked)) void isr(void){ __asm__ volatile(\"hlt\\n\\tiretq\"); }\n\
               int main(void){ return 0; }\n";
    let program = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .unwrap();
    let obj = emit_native_with_options(
        &program,
        Target::LinuxX64,
        NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new()
        },
    )
    .expect("emit relocatable");
    let text = elf64_section(&obj, ".text").expect(".text");
    let off = elf_func_value(&obj, "isr").expect("isr symbol value") as usize;
    let size = elf_func_symbols(&obj)
        .into_iter()
        .find(|(n, _)| n == "isr")
        .expect("isr symbol")
        .1 as usize;
    // hlt = F4, iretq = 48 CF. Body-only: exactly these three bytes, with no
    // prologue byte (55 = push rbp) and no trailing return (C3 / xor+ret).
    assert_eq!(
        &text[off..off + size],
        &[0xF4, 0x48, 0xCF],
        "naked function must emit its inline-asm body verbatim"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn explicit_register_inline_asm_x64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    // Basic (operand-less) asm names hardware registers with a single `%`,
    // as an ISR's context-save does. The parser resolves `%rax`/`%r15` to the
    // register directly rather than treating `%` as an operand reference.
    let program = super::compile_str_bare(
        "void isr(void){ __asm__ volatile(\"mov %rax, %rbx\\n\\tpush %r15\\n\\tpop %r15\"); }\n\
         int main(void){ return 0; }",
    );
    let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("emit LinuxX64");
    let has = |w: &[u8]| bytes.windows(w.len()).any(|c| c == w);
    assert!(has(&[0x48, 0x89, 0xc3]), "mov %rax,%rbx = 48 89 c3");
    assert!(has(&[0x41, 0x57]), "push %r15 = 41 57");
    assert!(has(&[0x41, 0x5f]), "pop %r15 = 41 5f");
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn inline_asm_call_symbol_x64() {
    use crate::{Compiler, NativeOptions, Target, emit_native_with_options};
    // A naked ISR's `call <symbol>` resolves to the target function through a
    // relocation (E8 + rel32), patched by the same fixup pass as a normal
    // call. Compilation succeeding proves the symbol resolved -- an unknown
    // target bails -- and the naked body's `iretq` (48 cf) survives intact.
    let src = "void schedule(void){ }\n\
               __attribute__((naked)) void isr(void){ __asm__ volatile(\"call schedule\\n\\tiretq\"); }\n\
               int main(void){ return 0; }\n";
    let program = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .unwrap();
    let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("naked call-symbol must emit -- the target must resolve");
    assert!(
        bytes.windows(2).any(|w| w == [0x48, 0xcf]),
        "the naked ISR body (iretq) must be present"
    );
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn local_label_jump_inline_asm_x64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    // Numeric local labels resolve within the block: `Nb` branches backward to
    // the nearest prior `N:`, `Nf` forward to the next. An in-reach target
    // settles the branch on the rel8 form.
    // The windows below are self-relative, so they hold regardless of
    // the block's position.
    let program = super::compile_str_bare(
        "void f(void){ __asm__ volatile(\n\
           \"1:\\n\\tnop\\n\\tjmp 1b\\n\\t\
            jmp 2f\\n\\tnop\\n\\t2:\\n\\t\
            3:\\n\\tjne 3b\"); }\n\
         int main(void){ return 0; }",
    );
    let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("emit LinuxX64");
    let has = |w: &[u8]| bytes.windows(w.len()).any(|c| c == w);
    // `1: nop; jmp 1b` -> nop (90) then EB with rel8 = -3.
    assert!(has(&[0x90, 0xeb, 0xfd]), "backward jmp 1b");
    // `jmp 2f; nop; 2:` -> EB with rel8 = +1 (skips the nop 90).
    assert!(has(&[0xeb, 0x01, 0x90]), "forward jmp 2f");
    // `3: jne 3b` -> 75 with rel8 = -2 (its own length).
    assert!(has(&[0x75, 0xfe]), "backward jne 3b");
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn in_out_port_forms_inline_asm_x64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    // The variable-port form uses dx (EC/ED/EE/EF); the immediate-port form
    // uses E4/E5/E6/E7 + an imm8 (dropping the immediate would be a silent
    // miscompile). Word width adds the 0x66 prefix.
    let program = super::compile_str_bare(
        "void io(void){ __asm__ volatile(\n\
           \"inb %dx, %al\\n\\toutb %al, %dx\\n\\tinb $0x20, %al\\n\\t\
            outb %al, $0x20\\n\\tinw $0x60, %ax\\n\\toutl %eax, $0x70\"); }\n\
         int main(void){ return 0; }",
    );
    let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("emit LinuxX64");
    let has = |w: &[u8]| bytes.windows(w.len()).any(|c| c == w);
    assert!(has(&[0xec]) && has(&[0xee]), "dx forms inb/outb = ec/ee");
    assert!(has(&[0xe4, 0x20]), "inb $0x20 = e4 20");
    assert!(has(&[0xe6, 0x20]), "outb $0x20 = e6 20");
    assert!(has(&[0x66, 0xe5, 0x60]), "inw $0x60 = 66 e5 60");
    assert!(has(&[0xe7, 0x70]), "outl $0x70 = e7 70");
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn fxsave_fxrstor_inline_asm_x64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    // x87/SSE state is saved and restored through `asm("fxsave %0")` /
    // `asm("fxrstor %0")`; the x86_64 emit lowers them to `fxsave m`
    // (0F AE /0) and `fxrstor m` (0F AE /1).
    let program = super::compile_str_bare(
        "typedef struct { unsigned char b[512]; } FXBUF;\n\
         void save(FXBUF *p){ __asm__ __volatile__(\"fxsave %0\":\"=m\"(*p)); }\n\
         void restore(FXBUF *p){ __asm__ __volatile__(\"fxrstor %0\"::\"m\"(*p)); }\n\
         int main(){ return 0; }",
    );
    let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("emit LinuxX64");
    // fxsave m: 0F AE with ModRM reg field 0 (mod=00); fxrstor: reg field 1.
    let has = |reg: u8| {
        bytes
            .windows(3)
            .any(|w| w[0] == 0x0F && w[1] == 0xAE && (w[2] >> 3) & 7 == reg && w[2] >> 6 == 0)
    };
    assert!(has(0), "expected an `fxsave m` (0F AE /0) encoding");
    assert!(has(1), "expected an `fxrstor m` (0F AE /1) encoding");
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn movd_mmx_inline_asm_x64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    // The MMX registers are read and written through
    // `asm("movd %%mm0, %0")` / `asm("movd %0, %%mm3")`; the x86_64 emit
    // lowers them to `movd r/m32, mm` (0F 7E /r) and `movd mm, r/m32`
    // (0F 6E /r) with the mm index in ModRM.reg and no 0x66 prefix.
    let program = super::compile_str_bare(
        "typedef unsigned long long U64;\n\
         U64 rd(void){ U64 d; __asm__ __volatile__(\"movd %%mm0, %0\":\"=r\"(d)); return d; }\n\
         void wr(U64 v){ __asm__ __volatile__(\"movd %0, %%mm3\"::\"r\"(v)); }\n\
         int main(){ return 0; }",
    );
    let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("emit LinuxX64");
    let has = |op: u8| bytes.windows(2).any(|w| w[0] == 0x0F && w[1] == op);
    assert!(has(0x7E), "expected a `movd r/m32, mm` (0F 7E) encoding");
    assert!(has(0x6E), "expected a `movd mm, r/m32` (0F 6E) encoding");
    // The XMM form (0x66 0F 6E/7E) must NOT be emitted for MMX movd.
    let has_66 = bytes
        .windows(3)
        .any(|w| w[0] == 0x66 && w[1] == 0x0F && (w[2] == 0x6E || w[2] == 0x7E));
    assert!(!has_66, "MMX movd must not carry the 0x66 (XMM) prefix");
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn operandless_privileged_inline_asm_x64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    // The operandless privileged instructions are reached through
    // bare `asm("sti")` / `asm("cli")` / etc. The general x86_64 asm path
    // encodes each from its mnemonic with no operands.
    let program = super::compile_str_bare_for(
        "void e_sti(void){ __asm__ __volatile__(\"sti\":::\"memory\"); }\n\
         void e_cli(void){ __asm__ __volatile__(\"cli\":::\"memory\"); }\n\
         void e_wbinvd(void){ __asm__ __volatile__(\"wbinvd\":::\"memory\"); }\n\
         void e_invd(void){ __asm__ __volatile__(\"invd\":::\"memory\"); }\n\
         unsigned long long e_rdmsr(unsigned int i){ unsigned int lo,hi;\
           __asm__ __volatile__(\"rdmsr\":\"=a\"(lo),\"=d\"(hi):\"c\"(i));\
           return ((unsigned long long)hi<<32)|lo; }\n\
         void e_wrmsr(unsigned int i,unsigned int lo,unsigned int hi){\
           __asm__ __volatile__(\"wrmsr\"::\"c\"(i),\"a\"(lo),\"d\"(hi)); }\n\
         void e_monitor(void*p,unsigned int e,unsigned int h){\
           __asm__ __volatile__(\"monitor\"::\"a\"(p),\"c\"(e),\"d\"(h)); }\n\
         void e_mwait(unsigned int e,unsigned int h){\
           __asm__ __volatile__(\"mwait\"::\"a\"(e),\"c\"(h)); }\n\
         int main(){ return 0; }",
        Target::LinuxX64,
    );
    let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("emit LinuxX64");
    let has1 = |op: u8| bytes.contains(&op);
    let has2 = |a: u8, b: u8| bytes.windows(2).any(|w| w[0] == a && w[1] == b);
    let has3 = |a: u8, b: u8, c: u8| {
        bytes
            .windows(3)
            .any(|w| w[0] == a && w[1] == b && w[2] == c)
    };
    assert!(has1(0xFB), "expected `sti` (FB)");
    assert!(has1(0xFA), "expected `cli` (FA)");
    assert!(has2(0x0F, 0x09), "expected `wbinvd` (0F 09)");
    assert!(has2(0x0F, 0x08), "expected `invd` (0F 08)");
    assert!(has2(0x0F, 0x32), "expected `rdmsr` (0F 32)");
    assert!(has2(0x0F, 0x30), "expected `wrmsr` (0F 30)");
    assert!(has3(0x0F, 0x01, 0xC8), "expected `monitor` (0F 01 C8)");
    assert!(has3(0x0F, 0x01, 0xC9), "expected `mwait` (0F 01 C9)");
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn descriptor_table_inline_asm_x64() {
    crate::badc_codegen::ssa::reg_alloc::with_default_registers(|| {
        use crate::{NativeOptions, Target, emit_native_with_options};
        // The descriptor-table registers are read and written, and cache lines
        // flushed, through single-operand asm, encoded by opcode + ModRM.reg:
        //   sgdt/sidt = 0F 01 /0,/1 ; lgdt/lidt = 0F 01 /2,/3 ;
        //   sldt/str/lldt = 0F 00 /0,/1,/2 ; clflush = 0F AE /7.
        let program = super::compile_str_bare(
            "typedef struct { unsigned short limit; unsigned long base; } DESC;\n\
             static DESC gd;\n\
             void sgdt(DESC*g){ __asm__ __volatile__(\"sgdt %0\":\"=m\"(*g)); }\n\
             void lgdt(DESC*g){ __asm__ __volatile__(\"lgdt %0\"::\"m\"(*g)); }\n\
             void sidt(DESC*g){ __asm__ __volatile__(\"sidt  %0\":\"=m\"(*g)); }\n\
             void lidt(DESC*g){ __asm__ __volatile__(\"lidt %0\"::\"m\"(*g)); }\n\
             void sgdt_static(void){ __asm__ __volatile__(\"sgdt %0\":\"=m\"(gd)); }\n\
             unsigned short str_(void){ unsigned short d;\
               __asm__ __volatile__(\"str  %0\":\"=r\"(d)); return d; }\n\
             unsigned short sldt(void){ unsigned short d;\
               __asm__ __volatile__(\"sldt  %0\":\"=g\"(d)); return d; }\n\
             void lldt(unsigned short v){ __asm__ __volatile__(\"lldtw  %0\"::\"g\"(v)); }\n\
             void* clflush(void*p){ __asm__ __volatile__(\"clflush (%0)\"::\"r\"(p):\"memory\");\
               return p; }\n\
             int main(){ return 0; }",
        );
        let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
            .expect("emit LinuxX64");
        // `0F op2 ModRM` with ModRM.reg = `field`, and a memory operand when `mem`.
        let has = |op2: u8, field: u8, mem: bool| {
            bytes.windows(3).any(|w| {
                w[0] == 0x0F && w[1] == op2 && (w[2] >> 3) & 7 == field && (!mem || w[2] >> 6 != 3)
            })
        };
        assert!(has(0x01, 0, true), "expected `sgdt m` (0F 01 /0)");
        assert!(has(0x01, 2, true), "expected `lgdt m` (0F 01 /2)");
        assert!(has(0x01, 1, true), "expected `sidt m` (0F 01 /1)");
        assert!(has(0x01, 3, true), "expected `lidt m` (0F 01 /3)");
        assert!(has(0x00, 1, false), "expected `str` (0F 00 /1)");
        assert!(has(0x00, 0, false), "expected `sldt` (0F 00 /0)");
        assert!(has(0x00, 2, false), "expected `lldt` (0F 00 /2)");
        assert!(has(0xAE, 7, true), "expected `clflush m` (0F AE /7)");
        // A static object is `disp32(%rip)`: ModRM mod=00, rm=101.
        assert!(
            bytes.windows(3).any(|w| w == [0x0F, 0x01, 0x05]),
            "expected `sgdt disp32(%rip)`"
        );
    })
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn control_debug_segment_mov_inline_asm_x64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    // The control (cr0..cr4) and debug (dr0..dr7) registers are read and
    // written, and the segment registers read, through `mov` with a special
    // register named in the template. The x86_64 emit selects:
    //   read  cr/dr -> gpr : 0F 20 / 0F 21 ; write gpr -> cr/dr : 0F 22 / 0F 23
    //   read  seg   -> gpr : 8C.
    let program = super::compile_str_bare_for(
        "typedef unsigned long long UN;\n\
         UN rcr0(void){ UN d; __asm__ __volatile__(\"mov  %%cr0,%0\":\"=r\"(d)); return d; }\n\
         UN rcr3(void){ UN d; __asm__ __volatile__(\"mov  %%cr3,  %0\":\"=r\"(d)); return d; }\n\
         void wcr0(UN v){ __asm__ __volatile__(\"mov  %0, %%cr0\"::\"r\"(v)); }\n\
         void wcr4(UN v){ __asm__ __volatile__(\"mov  %0, %%cr4\"::\"r\"(v)); }\n\
         UN rdr0(void){ UN d; __asm__ __volatile__(\"mov  %%dr0, %0\":\"=r\"(d)); return d; }\n\
         UN rdr7(void){ UN d; __asm__ __volatile__(\"mov  %%dr7, %0\":\"=r\"(d)); return d; }\n\
         void wdr0(UN v){ __asm__ __volatile__(\"mov  %0, %%dr0\"::\"r\"(v)); }\n\
         void wdr7(UN v){ __asm__ __volatile__(\"mov  %0, %%dr7\"::\"r\"(v)); }\n\
         unsigned short rcs(void){ unsigned short d;\
           __asm__ __volatile__(\"mov   %%cs, %0\":\"=a\"(d)); return d; }\n\
         int main(){ return 0; }",
        Target::LinuxX64,
    );
    let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("emit LinuxX64");
    // 0F <op2> ModRM(mod=11, reg=cr/dr index, rm=gpr). Match by opcode + the
    // ModRM.reg field so a specific register index is asserted.
    let has_special = |op2: u8, reg: u8| {
        bytes
            .windows(3)
            .any(|w| w[0] == 0x0F && w[1] == op2 && w[2] >> 6 == 3 && (w[2] >> 3) & 7 == reg)
    };
    assert!(has_special(0x20, 0), "expected `mov cr0, r` (0F 20 reg=0)");
    assert!(has_special(0x20, 3), "expected `mov cr3, r` (0F 20 reg=3)");
    assert!(has_special(0x22, 0), "expected `mov r, cr0` (0F 22 reg=0)");
    assert!(has_special(0x22, 4), "expected `mov r, cr4` (0F 22 reg=4)");
    assert!(has_special(0x21, 0), "expected `mov dr0, r` (0F 21 reg=0)");
    assert!(has_special(0x21, 7), "expected `mov dr7, r` (0F 21 reg=7)");
    assert!(has_special(0x23, 0), "expected `mov r, dr0` (0F 23 reg=0)");
    assert!(has_special(0x23, 7), "expected `mov r, dr7` (0F 23 reg=7)");
    // Segment read: 8C /r with ModRM.reg = the Sreg code (cs = 1).
    let has_seg = bytes
        .windows(2)
        .any(|w| w[0] == 0x8C && w[1] >> 6 == 3 && (w[1] >> 3) & 7 == 1);
    assert!(has_seg, "expected `mov cs, r` (8C reg=1)");
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn interlocked_and_halt_inline_asm_x64() {
    use crate::{NativeOptions, Target, emit_native_with_options};
    // The atomic primitives and the halt are reached through `lock`-prefixed
    // multi-line asm blocks. The general asm path encodes each line:
    // lock = F0, xadd = 0F C1, cmpxchg = 0F B1,
    // inc/dec = FF /0,/1, hlt = F4. The `"+m"` destinations are memory
    // references (`(%reg)`, ModRM mod != 11); a `lock` prefix on a register
    // destination is an invalid encoding that faults at runtime (#UD).
    let program = super::compile_str_bare_for(
        "typedef unsigned int U32;\n\
         void sleep(void){ __asm__ __volatile__(\"hlt\":::\"memory\"); }\n\
         U32 inc(U32 *v){ U32 r; __asm__ __volatile__(\
           \"movl $1, %%eax \\n\\t\" \"lock \\n\\t\" \"xadd %%eax, %1 \\n\\t\" \"inc %%eax \\n\\t\"\
           : \"=&a\"(r), \"+m\"(*v) : : \"memory\",\"cc\"); return r; }\n\
         U32 dec(U32 *v){ U32 r; __asm__ __volatile__(\
           \"movl $-1, %%eax \\n\\t\" \"lock \\n\\t\" \"xadd %%eax, %1 \\n\\t\" \"dec %%eax \\n\\t\"\
           : \"=&a\"(r), \"+m\"(*v) : : \"memory\",\"cc\"); return r; }\n\
         U32 cx(U32 *v,U32 c,U32 x){ U32 r; __asm__ __volatile__(\
           \"lock \\n\\t\" \"cmpxchgl %2, %1 \\n\\t\"\
           : \"=a\"(r),\"+m\"(*v) : \"q\"(x),\"0\"(c) : \"memory\",\"cc\"); return r; }\n\
         int main(){ return 0; }",
        Target::LinuxX64,
    );
    let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("emit LinuxX64");
    assert!(bytes.contains(&0xF4), "expected `hlt` (F4)");
    assert!(bytes.contains(&0xF0), "expected the `lock` prefix (F0)");
    // xadd / cmpxchg to a `"+m"` destination: 0F C1 / 0F B1 with ModRM.mod
    // != 11 (a memory reference), so the preceding `lock` is a valid form.
    let has_mem = |a: u8, b: u8| {
        bytes
            .windows(3)
            .any(|w| w[0] == a && w[1] == b && w[2] >> 6 != 3)
    };
    assert!(has_mem(0x0F, 0xC1), "expected `xadd r, m` (0F C1, memory)");
    assert!(
        has_mem(0x0F, 0xB1),
        "expected `cmpxchg r, m` (0F B1, memory)"
    );
    // inc/dec r/m32: FF /0 and FF /1, register form.
    let has_ff = |field: u8| {
        bytes
            .windows(2)
            .any(|w| w[0] == 0xFF && w[1] >> 6 == 3 && (w[1] >> 3) & 7 == field)
    };
    assert!(has_ff(0), "expected `inc r/m` (FF /0)");
    assert!(has_ff(1), "expected `dec r/m` (FF /1)");
}

/// A `register T v asm("reg")` local used as an `r` operand must be
/// carried in exactly the named register: the template instruction's
/// encoding fixes both source registers, so the bytes prove the pin.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn register_asm_variable_pins_the_named_register() {
    use crate::{Compiler, NativeOptions, Target};
    // x86-64: `movq %r9, %rax` (4C 89 C8) then `addq %r12, %rax`
    // (4C 01 E0) -- %0 is rax (first pool register), %1 = r9, %2 = r12.
    let src_x64 = "int main(void) { \
        register long a asm(\"r9\") = 30; \
        register long b asm(\"r12\") = 10; \
        long out; \
        __asm__(\"movq %1, %0; addq %2, %0\" : \"=r\"(out) : \"r\"(a), \"r\"(b)); \
        return (int)out - 40; }";
    let program = Compiler::with_target(src_x64.to_string(), Target::LinuxX64)
        .compile()
        .expect("register-asm x64 source compiles");
    let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::LinuxX64,
        NativeOptions::default(),
    )
    .expect("emit_native(LinuxX64)");
    let has = |pat: &[u8]| bytes.windows(pat.len()).any(|w| w == pat);
    assert!(has(&[0x4C, 0x89, 0xC8]), "expected `movq %r9, %rax`");
    assert!(has(&[0x4C, 0x01, 0xE0]), "expected `addq %r12, %rax`");

    // AArch64: `add x0, x9, x12` = 0x8B0C0120 little-endian.
    let src_a64 = "int main(void) { \
        register long a asm(\"x9\") = 30; \
        register long b asm(\"x12\") = 10; \
        long out; \
        __asm__(\"add %0, %1, %2\" : \"=r\"(out) : \"r\"(a), \"r\"(b)); \
        return (int)out - 40; }";
    let program = Compiler::with_target(src_a64.to_string(), Target::LinuxAarch64)
        .compile()
        .expect("register-asm a64 source compiles");
    let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::LinuxAarch64,
        NativeOptions::default(),
    )
    .expect("emit_native(LinuxAarch64)");
    let word = 0x8B0C0120u32.to_le_bytes();
    assert!(
        bytes.windows(4).any(|w| w == word),
        "expected `add x0, x9, x12`"
    );
}

/// The registers the emitters would otherwise reserve as asm-staging
/// scratch are still bindable where honoring the pin is guaranteed:
/// x86-64 r11 (r10 stays the scratch) and AArch64 r0 via GCC's `rN`
/// spelling. A `+r` output round-trips through the named register, and
/// the staging never uses it as scratch, so the template bytes fix it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "inline-asm"))]
#[test]
fn register_asm_variable_binds_scratch_neighbor_and_r_spelling() {
    use crate::{Compiler, NativeOptions, Target};
    // x86-64: `addq %rax, %r11` (49 01 C3) -- %0 = r11 (the bound `+r`
    // output), %1 = rax (first pool register for the input).
    let src_x64 = "int main(void) { \
        register long v asm(\"r11\") = 30; \
        long b = 12; \
        __asm__(\"addq %1, %0\" : \"+r\"(v) : \"r\"(b) : \"cc\"); \
        return (int)v - 42; }";
    let program = Compiler::with_target(src_x64.to_string(), Target::LinuxX64)
        .compile()
        .expect("register-asm r11 source compiles");
    let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::LinuxX64,
        NativeOptions::default(),
    )
    .expect("emit_native(LinuxX64)");
    assert!(
        bytes.windows(3).any(|w| w == [0x49, 0x01, 0xC3]),
        "expected `addq %rax, %r11`"
    );

    // AArch64: `add x2, x0, x1` = 0x8B010002 -- %1 = r0 (=x0), %2 = r1
    // (=x1), both via the `rN` spelling; %0 = out (next free pool reg).
    let src_a64 = "int main(void) { \
        register long a asm(\"r0\") = 30; \
        register long b asm(\"r1\") = 10; \
        long out; \
        __asm__(\"add %0, %1, %2\" : \"=r\"(out) : \"r\"(a), \"r\"(b)); \
        return (int)out - 40; }";
    let program = Compiler::with_target(src_a64.to_string(), Target::LinuxAarch64)
        .compile()
        .expect("register-asm r0 source compiles");
    let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
        &program,
        Target::LinuxAarch64,
        NativeOptions::default(),
    )
    .expect("emit_native(LinuxAarch64)");
    assert!(
        bytes.windows(4).any(|w| w == 0x8B010002u32.to_le_bytes()),
        "expected `add x2, x0, x1`"
    );
}

/// `asm goto` lowers on both targets at -O0 and -O: the label branch
/// leaves through a restore trampoline patched to the label's block.
#[cfg(all(
    badc_aarch64,
    badc_x86_64,
    feature = "optimizer",
    feature = "inline-asm"
))]
#[test]
fn asm_goto_emits_for_both_targets() {
    use crate::{Compiler, NativeOptions, Target};
    let cases = [
        (
            Target::LinuxX64,
            "int f(int v) { \
                 __asm__ goto(\"testl %0, %0; jnz %l[out]\" : : \"r\"(v) : : out); \
                 return 1; out: return 2; } \
             int main(void) { return f(1) + f(0); }",
        ),
        (
            Target::LinuxAarch64,
            "int f(int v) { \
                 __asm__ goto(\"cbnz %w0, %l[out]\" : : \"r\"(v) : : out); \
                 return 1; out: return 2; } \
             int main(void) { return f(1) + f(0); }",
        ),
    ];
    for (target, src) in cases {
        for optimize in [false, true] {
            let program = Compiler::with_target(src.to_string(), target)
                .compile()
                .unwrap_or_else(|e| panic!("asm goto compiles for {target:?}: {e}"));
            let opts = if optimize {
                NativeOptions::new().with_optimize()
            } else {
                NativeOptions::default()
            };
            crate::badc_backend::object::emit_native_single_tu_for_test(&program, target, opts)
                .unwrap_or_else(|e| panic!("emit_native({target:?}, -O={optimize}): {e}"));
        }
    }
}

/// An `asm goto` patch site: a `1: nop` whose `%l[l_yes]` is published to
/// a table section and never branched by the template.
/// `out_op` is the output list; `extra_op` adds inputs after the `"i"`
/// key reference.
fn a64_patch_site_object(
    out_op: &str,
    extra_op: &str,
) -> crate::badc_backend::linker::object::NativeObject {
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    let decl = if out_op.is_empty() { "" } else { "int o = 0;" };
    let ret = if out_op.is_empty() { "0" } else { "o" };
    // Outputs lead the `%N` numbering, so the `"i"(&g)` operand shifts.
    let gi = if out_op.is_empty() { 0 } else { 1 };
    let src = alloc::format!(
        r#"
static int g;
static int probe(void) {{
    {decl}
    __asm__ goto("1: nop\n\t"
                 ".pushsection __jump_table, \"aw\"\n\t"
                 ".align 3\n\t"
                 ".long 1b - ., %l[l_yes] - .\n\t"
                 ".quad %c{gi} - .\n\t"
                 ".popsection\n\t"
                 : {out_op} : "i"(&g){extra_op} : : l_yes);
    return {ret};
l_yes:
    return 1;
}}
int main(void) {{ return probe(); }}
"#
    );
    let program = Compiler::with_target(src, Target::LinuxAarch64)
        .compile()
        .expect("patch-site shape compiles");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    // The asserted shapes are the ones the full register file produces;
    // the codegen_test bank caps would spill and change them.
    let bytes = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
        usize::MAX,
        usize::MAX,
        || emit_native_with_options(&program, Target::LinuxAarch64, opts),
    )
    .expect("emit");
    crate::badc_backend::linker::parse_native_elf(&bytes).expect("parse ET_REL")
}

/// The two `.long 1b - ., %l[l_yes] - .` fields of the jump-table entry,
/// resolved to text offsets: (patch site, published label target).
fn a64_jump_table_entry(obj: &crate::badc_backend::linker::object::NativeObject) -> (usize, usize) {
    use crate::badc_backend::linker::object::NativeSymSection;
    use crate::badc_codegen::elf_reloc_types::R_AARCH64_PREL32;
    let mut fields = obj.data_relocs.iter().filter(|r| {
        r.rtype == R_AARCH64_PREL32
            && matches!(obj.symbols[r.sym_idx].section, NativeSymSection::Text)
    });
    let mut off = |name: &str| {
        let r = fields.next().unwrap_or_else(|| panic!("{name} reloc"));
        (obj.symbols[r.sym_idx].value as i64 + r.addend) as usize
    };
    (off("patch-site"), off("published-label"))
}

/// The aarch64 inline-asm operand region (captures + store-backs) is
/// static frame storage, not an sp carve around the template: a published
/// `%l` (a patch site) is reached by a branch patched in at run time,
/// which bypasses every template exit path, so sp must already be balanced
/// there. Locks, for the mixed shape (an output the label edge must store
/// back + published label, no template branch): sp moves only in the
/// prologue / epilogue, and the published entry names the exit trampoline
/// -- the store-back, then the label branch -- rather than the raw label
/// block.
#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn a64_asm_goto_published_label_static_frame_region() {
    use crate::badc_backend::linker::object::NativeSymSection;
    let obj = a64_patch_site_object("\"=r\"(o)", ", \"r\"(g)");
    let probe = obj
        .symbols
        .iter()
        .find(|s| s.name == "probe" && matches!(s.section, NativeSymSection::Text))
        .expect("probe symbol");
    let (lo, hi) = (probe.value as usize, (probe.value + probe.size) as usize);
    let words: alloc::vec::Vec<u32> = obj.text[lo..hi]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    let count = |base: u32| words.iter().filter(|&&w| w & 0xFF80_03FF == base).count();
    assert_eq!(
        count(0xD100_03FF),
        1,
        "one `sub sp, sp, #imm` (the prologue frame): {words:08x?}"
    );
    assert_eq!(
        count(0x9100_03FF),
        2,
        "one `add sp, sp, #imm` per return: {words:08x?}"
    );
    let word = |off: usize| u32::from_le_bytes(obj.text[off..off + 4].try_into().unwrap());
    let (site, target) = a64_jump_table_entry(&obj);
    assert_eq!(word(site), 0xD503_201F, "patch site is the template nop");
    assert!(
        (lo..hi).contains(&target),
        "published target {target:#x} inside probe {lo:#x}..{hi:#x}"
    );
    assert_eq!(
        word(target) & 0xFFC0_03E0,
        0xF940_03E0,
        "published target opens with the region reload `ldr xN, [sp, #..]`: {:08x}",
        word(target)
    );
    assert_eq!(
        word(target + 4) & 0xFFC0_0000,
        0xB900_0000,
        "the reload is followed by the output store-back `str wN, [xM]`: {:08x}",
        word(target + 4)
    );
    assert_eq!(
        word(target + 8) & 0xFC00_0000,
        0x1400_0000,
        "the store-back is followed by the label branch: {:08x}",
        word(target + 8)
    );
}

/// A patch site whose every operand is an immediate takes no operand
/// region: the function stays frameless (no sp adjustment, no frame
/// record) and the published `%l` names the label's block itself.
#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn a64_asm_goto_immediate_patch_site_frameless() {
    use crate::badc_backend::linker::object::NativeSymSection;
    let obj = a64_patch_site_object("", "");
    let probe = obj
        .symbols
        .iter()
        .find(|s| s.name == "probe" && matches!(s.section, NativeSymSection::Text))
        .expect("probe symbol");
    let (lo, hi) = (probe.value as usize, (probe.value + probe.size) as usize);
    let words: alloc::vec::Vec<u32> = obj.text[lo..hi]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    assert!(
        words
            .iter()
            .all(|&w| w & 0xFF80_03FF != 0xD100_03FF && w & 0xFF80_03FF != 0x9100_03FF),
        "no sp adjustment anywhere: {words:08x?}"
    );
    assert!(
        words.iter().all(|&w| w & 0xFFC0_0000 != 0xA980_0000),
        "no frame record: {words:08x?}"
    );
    let word = |off: usize| u32::from_le_bytes(obj.text[off..off + 4].try_into().unwrap());
    let (site, target) = a64_jump_table_entry(&obj);
    assert_eq!(word(site), 0xD503_201F, "patch site is the template nop");
    assert!(
        (lo..hi).contains(&target),
        "published target {target:#x} inside probe {lo:#x}..{hi:#x}"
    );
    assert_eq!(
        word(target),
        0xD280_0020,
        "published target is the `l_yes` block (`mov x0, #1`)"
    );
}

/// Every symbol name in an ELF64 `.symtab`, paired with `st_shndx`
/// (`0` == SHN_UNDEF). Complements [`elf_func_symbols`], which reports
/// only defined `STT_FUNC` entries.
fn elf_symbol_shndx(b: &[u8]) -> alloc::vec::Vec<(alloc::string::String, u16)> {
    let u16a = |o: usize| u16::from_le_bytes(b[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let u64a = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let shoff = u64a(0x28) as usize;
    let shentsize = u16a(0x3a) as usize;
    let shnum = u16a(0x3c) as usize;
    let Some(sh) = (0..shnum)
        .map(|i| shoff + i * shentsize)
        .find(|&sh| u32a(sh + 4) == 2)
    else {
        return alloc::vec::Vec::new();
    };
    let sym_off = u64a(sh + 0x18) as usize;
    let sym_len = u64a(sh + 0x20) as usize;
    let strsh = shoff + (u32a(sh + 0x28) as usize) * shentsize;
    let str_off = u64a(strsh + 0x18) as usize;
    let mut out = alloc::vec::Vec::new();
    let mut p = sym_off;
    while p + 24 <= sym_off + sym_len {
        let s = str_off + u32a(p) as usize;
        let e = b[s..].iter().position(|&c| c == 0).map_or(s, |n| s + n);
        out.push((
            alloc::string::String::from_utf8_lossy(&b[s..e]).into_owned(),
            u16a(p + 6),
        ));
        p += 24;
    }
    out
}

/// A body writing into its own by-value aggregate parameter is spliced.
/// The write is what makes the splice reproduce the prologue's copy, so
/// the parameter's cell relocates into the caller's frame and is filled
/// from the argument and the write lands in the callee's own copy.
/// `pair` is an integer register pair under both ABIs, the shape that
/// reaches the parameter-cell path on each. Each helper is `static` and
/// called once, so an inlined one leaves no symbol behind.
#[cfg(feature = "optimizer")]
#[test]
fn a_write_into_a_struct_parameter_is_spliced() {
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        struct pair { long x, y; }; \
        static __attribute__((always_inline)) long bump(struct pair p, long k) \
            { p.x += k; return p.x * 10 + p.y; } \
        static __attribute__((always_inline)) long overwrite(struct pair p, \
            const struct pair *q) { p = *q; return p.x * 10 + p.y; } \
        static inline long swap2(struct pair p) \
            { long t = p.x; p.x = p.y; p.y = t; return p.x * 10 + p.y; } \
        long use_bump(struct pair *p, long k) { return bump(*p, k); } \
        long use_overwrite(struct pair *p, struct pair *q) \
            { return overwrite(*p, q); } \
        long use_swap(struct pair *p) { return swap2(*p); }";

    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        let obj = emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit object ({target:?}): {e}"));
        let syms = elf_symbol_shndx(&obj);
        let named = |n: &str| syms.iter().any(|(s, _)| s == n);
        for gone in ["bump", "overwrite", "swap2"] {
            assert!(
                !named(gone),
                "{target:?}: `{gone}` was left out of line (symbols: {syms:?})"
            );
        }
        assert!(
            named("use_bump") && named("use_overwrite") && named("use_swap"),
            "{target:?}: a caller was dropped (symbols: {syms:?})"
        );
    }
}

/// A by-value aggregate parameter is spliced whatever the host ABI class:
/// the SSA call carries the address of the caller's object for all of
/// them, and the splice copies the bytes into the parameter's cell as the
/// prologue does out of line. `big` is System V MEMORY class and AAPCS64
/// by-reference; `dpair` is a System V SSE eightbyte pair and a two-member
/// AAPCS64 HFA; `dquad` is System V MEMORY class and a four-member HFA.
/// Each helper is `static` and called once, so an inlined one leaves no
/// symbol behind.
#[cfg(feature = "optimizer")]
#[test]
fn aggregate_parameter_classes_are_all_spliced() {
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        struct big { long a, b, c, d, e; }; \
        struct dpair { double x, y; }; \
        struct dquad { double a, b, c, d; }; \
        static __attribute__((always_inline)) long big_sum(struct big v) \
            { return v.a + v.b + v.c + v.d + v.e; } \
        static __attribute__((always_inline)) double pair_sum(struct dpair p) \
            { return p.x + p.y; } \
        static __attribute__((always_inline)) double quad_sum(struct dquad q) \
            { return q.a + q.b + q.c + q.d; } \
        long use_big(struct big *p) { return big_sum(*p); } \
        double use_pair(struct dpair *p) { return pair_sum(*p); } \
        double use_quad(struct dquad *p) { return quad_sum(*p); }";

    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        let obj = emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit object ({target:?}): {e}"));
        let syms = elf_symbol_shndx(&obj);
        let named = |n: &str| syms.iter().any(|(s, _)| s == n);
        for gone in ["big_sum", "pair_sum", "quad_sum"] {
            assert!(
                !named(gone),
                "{target:?}: `{gone}` was left out of line (symbols: {syms:?})"
            );
        }
        assert!(
            named("use_big") && named("use_pair") && named("use_quad"),
            "{target:?}: a caller was dropped (symbols: {syms:?})"
        );
    }
}

/// AAPCS64 5.9.5: a union holds as many homogeneous-aggregate elements as
/// its largest member, a struct the sum of its members', an anonymous
/// member counts as one member, 64- or 128-bit vectors of one width are one
/// base type whatever their lanes, and padding, a bit-field of nonzero
/// width, a vector of another width, a vector beside a scalar or a flexible
/// or zero-length array makes none.
/// `take` reads the `double` after the aggregate from the first SIMD
/// register past its elements, and `make` returns one per element.
#[test]
fn homogeneous_aggregate_elements_follow_the_members() {
    use crate::Target;
    use crate::badc_codegen::ArgPlacement;
    use crate::badc_codegen::abi_classify::fp_member_layout;
    use crate::badc_codegen::ssa::emit_common::param_placements_common;
    const SHAPES: &[(&str, u8)] = &[
        ("union { double a; double b; }", 1),
        ("union { float f[2]; struct { float x, y; } p; }", 2),
        ("union { float f[3]; struct { float x, y; } p; }", 3),
        ("union { double d[3]; struct { double a, b; } s; }", 3),
        ("union { long double a; long double b; }", 1),
        (
            "struct { double x; union { double y; double z[1]; } u; double w; }",
            3,
        ),
        ("struct { union { float a; float b; } u[3]; }", 3),
        ("struct { float a; union { float b; float c; }; }", 2),
        ("union { struct { float a, b; }; float c[2]; }", 2),
        ("union { struct {} e; double d; }", 1),
        ("struct { float a; int :0; float b; }", 2),
        ("union { float f; double d; }", 0),
        ("union { struct { float a, b; } s; double d; }", 0),
        ("union { float a; int :8; }", 0),
        ("struct { float a; int :8; float b; }", 0),
        (
            "struct { float a; float b __attribute__((aligned(8))); }",
            0,
        ),
        ("struct __attribute__((aligned(16))) { double d; }", 0),
        (
            "union { struct __attribute__((aligned(8))) { float a; } s; float c[2]; }",
            0,
        ),
        ("struct { double a; double b[]; }", 0),
        ("struct { double a; double z[0]; }", 0),
        ("struct { float __attribute__((vector_size(4))) v; }", 0),
        ("union { v4f v; v4f w; }", 1),
        ("struct { v4f a; v4i b; }", 2),
        ("struct { v4f a, b, c, d; }", 4),
        ("struct { v2f a, b, c; }", 3),
        ("struct { v4f a[2]; }", 2),
        ("struct { union { v4f a; v4f b; } u; v4f c; }", 2),
        ("struct { v4f a; }", 1),
        ("struct { v2f a; double d; }", 0),
        ("struct { v4f a; v2f b; }", 0),
        ("union { v4f v; struct { v2f lo, hi; } s; }", 0),
    ];
    let mut src = alloc::string::String::from(
        "typedef float v4f __attribute__((vector_size(16)));\n\
         typedef int v4i __attribute__((vector_size(16)));\n\
         typedef float v2f __attribute__((vector_size(8)));\n",
    );
    for (i, (ty, _)) in SHAPES.iter().enumerate() {
        src += &alloc::format!(
            "typedef {ty} T{i};\n\
             double take{i}(T{i} t, double x) {{ (void)t; return x; }}\n\
             T{i} make{i}(T{i} *p) {{ return *p; }}\n"
        );
    }
    for target in [
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsAarch64,
    ] {
        let program = crate::Compiler::with_options(
            src.clone(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let func = |name: &str| funcs.iter().find(|f| f.name == name).expect(name);
        for (i, &(ty, n)) in SHAPES.iter().enumerate() {
            let take = func(&alloc::format!("take{i}"));
            assert_eq!(
                param_placements_common(take, target.abi()).get(1),
                Some(&ArgPlacement::FpReg(n)),
                "{target:?} `{ty}`: the next double's register"
            );
            let make = func(&alloc::format!("make{i}"));
            let desc = &make.agg_descs[make.ret_agg.expect("an aggregate return") as usize];
            assert_eq!(
                fp_member_layout(desc, true).map_or(0, |m| m.len()),
                usize::from(n),
                "{target:?} `{ty}`: the result's SIMD registers"
            );
        }
    }
}

/// System V AMD64 3.2.3: an eightbyte no field overlaps takes no register,
/// and a union's 16-byte vector beside a double or another vector takes one
/// whole xmm register. An unnamed bit-field's bytes are INTEGER, the class
/// gcc-compiled code gives them, inside an anonymous member too; a
/// zero-width one covers none in a structure and a union's first byte, and
/// an array's eightbyte of padding takes its first element's class.
/// The argument after each aggregate lands in the register past the ones
/// the aggregate takes, and the result takes as many.
#[test]
fn sysv_eightbyte_classes_place_the_following_argument() {
    use crate::Target;
    use crate::badc_codegen::ArgPlacement;
    use crate::badc_codegen::abi_classify::{AggClass, classify_aggregate, register_slots};
    use crate::badc_codegen::ssa::emit_common::param_placements_common;
    // (type, the next parameter's type, whether it is FP, its register index,
    // the result's register count)
    const SHAPES: &[(&str, &str, bool, usize, usize)] = &[
        (
            "struct __attribute__((aligned(16))) { double d; }",
            "long",
            false,
            0,
            1,
        ),
        (
            "struct __attribute__((aligned(16))) { int a; }",
            "long",
            false,
            1,
            1,
        ),
        (
            "union { double d; __attribute__((aligned(16))) char c; }",
            "long",
            false,
            1,
            1,
        ),
        (
            "union { struct __attribute__((aligned(16))) { double d; } s; double e; }",
            "long",
            false,
            0,
            1,
        ),
        ("union { v4f v; double d; }", "double", true, 1, 1),
        ("union { v4f v; v4f w; }", "double", true, 1, 1),
        ("union { float f[4]; v4f v; }", "double", true, 2, 2),
        ("union { double a; double b; }", "double", true, 1, 1),
        ("struct { double d; long l; }", "long", false, 1, 2),
        ("struct { int :8; }", "long", false, 1, 1),
        ("struct { double d; int :32; }", "long", false, 1, 2),
        (
            "struct { float f; int :16; float g; }",
            "double",
            true,
            1,
            2,
        ),
        (
            "struct __attribute__((packed)) { double d; int :32; }",
            "long",
            false,
            1,
            2,
        ),
        ("struct { double d; int :0; }", "long", false, 0, 1),
        ("union { int :8; double d; }", "double", true, 0, 1),
        ("union { int :0; double d; }", "double", true, 0, 1),
        (
            "struct { struct __attribute__((packed)) { int x; char c; } a[2]; }",
            "long",
            false,
            2,
            2,
        ),
        (
            "struct __attribute__((packed)) { char p; struct { int m : 8; } x[2]; }",
            "long",
            false,
            2,
            2,
        ),
        (
            "struct __attribute__((packed)) { char p[2]; struct { int m : 16; } x[2]; }",
            "long",
            false,
            2,
            2,
        ),
        (
            "struct __attribute__((packed)) { char p[6]; struct { char a, b, c; } x[2]; }",
            "long",
            false,
            2,
            2,
        ),
        (
            "struct { double d; struct { int :32; float f; }; }",
            "double",
            true,
            1,
            2,
        ),
        (
            "struct { float f; union { int :0; float g; }; }",
            "double",
            true,
            0,
            1,
        ),
        (
            "struct { double d; union { struct { int :0; }; double e; }; }",
            "double",
            true,
            2,
            2,
        ),
    ];
    let mut src =
        alloc::string::String::from("typedef float v4f __attribute__((vector_size(16)));\n");
    for (i, (ty, next, _, _, _)) in SHAPES.iter().enumerate() {
        src += &alloc::format!(
            "typedef {ty} T{i};\n\
             {next} take{i}(T{i} t, {next} x) {{ (void)t; return x; }}\n\
             T{i} make{i}(T{i} *p) {{ return *p; }}\n"
        );
    }
    let target = Target::LinuxX64;
    let abi = target.abi();
    let program = crate::Compiler::with_options(
        src,
        target,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa");
    let func = |name: &str| funcs.iter().find(|f| f.name == name).expect(name);
    for (i, &(ty, _, fp, reg, ret_regs)) in SHAPES.iter().enumerate() {
        let want = if fp {
            ArgPlacement::FpReg(reg as u8)
        } else {
            ArgPlacement::IntReg(abi.int_arg_regs[reg])
        };
        let take = func(&alloc::format!("take{i}"));
        assert_eq!(
            param_placements_common(take, abi).get(1),
            Some(&want),
            "`{ty}`: the next argument's register"
        );
        let make = func(&alloc::format!("make{i}"));
        let desc = &make.agg_descs[make.ret_agg.expect("an aggregate return") as usize];
        let AggClass::Regs(classes) = classify_aggregate(desc, abi, true) else {
            panic!("`{ty}`: returned in registers")
        };
        assert_eq!(
            register_slots(&classes).count(),
            ret_regs,
            "`{ty}`: the result's registers"
        );
    }
}

/// System V AMD64 3.2.3: a packed aggregate with a member off its natural
/// alignment is MEMORY class, on the stack ahead of the argument after it,
/// which takes the first integer register; a packed aggregate whose members
/// all lie aligned is not. In the classification gcc-compiled code uses, a
/// structure's bit-field binds its width when that is an integer mode's, it
/// starts on a multiple of it, and past a byte it is not packed, else
/// nothing; a union's bit-field binds the union's offset to its integer
/// mode, a zero width to one byte; past an array's first element nothing
/// is bound; and an array whose first element straddles an eightbyte
/// boundary goes to memory when a later element holds data in an
/// eightbyte where the first holds none.
#[test]
fn sysv_misaligned_members_send_the_aggregate_to_memory() {
    use crate::Target;
    use crate::badc_codegen::ArgPlacement;
    use crate::badc_codegen::ssa::emit_common::param_placements_common;
    const SHAPES: &[(&str, bool)] = &[
        ("struct __attribute__((packed)) { char c; int x; }", true),
        ("struct __attribute__((packed)) { char c; double d; }", true),
        (
            "struct { char c; struct __attribute__((packed)) { char a; int b; } s; }",
            true,
        ),
        ("struct __attribute__((packed)) { int a; int b; }", false),
        (
            "struct __attribute__((packed)) { char c; char d[3]; }",
            false,
        ),
        (
            "struct __attribute__((packed)) { char c; int x : 16; }",
            false,
        ),
        (
            "struct { char c[5]; union { int :24; char x; } u; float f[2]; }",
            true,
        ),
        (
            "struct { char c[5]; union __attribute__((packed)) { int x : 24; char y; } u; float f[2]; }",
            true,
        ),
        (
            "struct __attribute__((packed)) { char c; union { int x : 24; char y; }; char d[3]; float f; }",
            true,
        ),
        (
            "struct { char c[4]; union { int :24; char x; } u; float f[2]; }",
            false,
        ),
        (
            "struct { char c[7]; union { int :0; char x; } u; float f[2]; }",
            false,
        ),
        (
            "struct { union { int :24; char x; } u[2]; char c[2]; float f[2]; }",
            false,
        ),
        (
            "struct __attribute__((packed)) { char c; struct { int m : 16; } a; }",
            true,
        ),
        (
            "struct __attribute__((packed)) { short c; struct { int m : 16; } a; }",
            false,
        ),
        (
            "struct __attribute__((packed)) { char c; struct { int m : 8; } a; }",
            false,
        ),
        (
            "struct __attribute__((packed)) { char c; struct { int m : 15; } a; }",
            false,
        ),
        (
            "struct __attribute__((packed)) { char c[2]; struct { int m : 32; } a; }",
            true,
        ),
        (
            "struct __attribute__((packed)) { char c; struct { char d; int m : 16; } a; }",
            false,
        ),
        (
            "struct __attribute__((packed)) { char c; struct { char e, d; int m : 16; } a; }",
            true,
        ),
        (
            "struct __attribute__((packed)) { char c; struct { char d[3]; int m : 16; } a; }",
            true,
        ),
        (
            "struct __attribute__((packed)) { char c; struct { int : 16; char d; } a; }",
            true,
        ),
        (
            "struct __attribute__((packed)) { char c; struct { char e, d; int m : 16 __attribute__((packed)); } a; }",
            false,
        ),
        (
            "struct __attribute__((packed)) { char c; struct { char e, d; int m : 16; } __attribute__((packed)) a; }",
            false,
        ),
        (
            "struct __attribute__((packed)) { char c; struct q2 a; }",
            false,
        ),
        (
            "struct __attribute__((packed)) { char c; struct q2b a; }",
            true,
        ),
        (
            "struct __attribute__((packed)) { char p[5]; struct { int m : 8; } x[2]; }",
            true,
        ),
    ];
    let mut src = alloc::string::String::from(
        "#pragma pack(push, 1)\nstruct p { short a; int b; };\n#pragma pack(pop)\n\
         #pragma pack(push, 2)\nstruct q2 { char c; int m : 16; };\n\
         struct q2b { char c, d; int m : 16; };\n#pragma pack(pop)\n",
    );
    for (i, (ty, _)) in SHAPES.iter().enumerate() {
        src += &alloc::format!(
            "typedef {ty} T{i};\nlong take{i}(T{i} t, long x) {{ (void)t; return x; }}\n"
        );
    }
    src += "long take_p(struct p t, long x) { (void)t; return x; }\n";
    let target = Target::LinuxX64;
    let abi = target.abi();
    let program = crate::Compiler::with_options(
        src,
        target,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa");
    let rows = SHAPES
        .iter()
        .enumerate()
        .map(|(i, &(ty, memory))| (alloc::format!("take{i}"), ty, memory))
        .chain(core::iter::once((
            "take_p".into(),
            "#pragma pack(1) struct",
            true,
        )));
    for (name, ty, memory) in rows {
        let f = funcs.iter().find(|f| f.name == name).expect("take");
        let plan = param_placements_common(f, abi);
        let next = abi.int_arg_regs[usize::from(!memory)];
        assert_eq!(
            (matches!(plan[0], ArgPlacement::StructStack { .. }), plan[1]),
            (memory, ArgPlacement::IntReg(next)),
            "`{ty}`"
        );
    }
}

/// System V AMD64 3.2.3: overlapping `long double` members merge to one
/// X87 + X87UP pair, which returns in st(0); beside an integer member, or
/// beside a `double`, the aggregate is MEMORY class and returns through the
/// hidden pointer.
#[test]
fn sysv_x87_aggregates_return_as_their_eightbytes_merge() {
    use crate::Target;
    use crate::badc_codegen::abi_classify::{AggClass, RegClass, classify_aggregate};
    const SHAPES: &[(&str, bool)] = &[
        ("union { long double a; long double b; }", true),
        ("union { long double x; long double y[1]; }", true),
        (
            "struct { union { long double a; long double b; } u; }",
            true,
        ),
        ("struct { long double x; }", true),
        ("union { long double x; long long l; }", false),
        ("union { long double x; double d; }", false),
    ];
    let mut src = alloc::string::String::new();
    for (i, (ty, _)) in SHAPES.iter().enumerate() {
        src += &alloc::format!("typedef {ty} T{i};\nT{i} make{i}(T{i} *p) {{ return *p; }}\n");
    }
    let target = Target::LinuxX64;
    let program = crate::Compiler::with_options(
        src,
        target,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa");
    for (i, &(ty, in_st0)) in SHAPES.iter().enumerate() {
        let make = funcs
            .iter()
            .find(|f| f.name == alloc::format!("make{i}"))
            .expect("make");
        let class = make
            .ret_agg
            .map(|ai| classify_aggregate(&make.agg_descs[ai as usize], target.abi(), true));
        let want = in_st0.then(|| AggClass::Regs(alloc::vec![RegClass::X87]));
        assert_eq!(class, want, "`{ty}`");
    }
}

/// C99 6.2.2: a static object nothing reachable references is
/// unobservable. `.data` is packed before lowering, from the pre-inline
/// call graph, so an object whose last reference the inliner removes --
/// here the table passed to a stub that ignores its parameter -- is only
/// dead once the -O pipeline has run. Without the post-inline re-run it
/// stays in the image and its relocations pull in the functions it names,
/// leaving those functions' undefined references in the object.
///
/// Locks: the orphaned table and its `.rela.data` entries are gone, so is
/// every function reachable only through them and the extern they alone
/// called, while the sibling global that is still referenced survives at
/// an offset its `.text` relocation follows.
#[cfg(feature = "optimizer")]
#[test]
fn post_inline_orphaned_static_and_its_relocations_drop() {
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        struct dev; \
        struct dev_ops { long long (*read)(struct dev *); long long (*write)(struct dev *); }; \
        extern long long dev_private(struct dev *d); \
        static long long ops_read(struct dev *d) { return dev_private(d); } \
        static long long ops_write(struct dev *d) { return dev_private(d) + 1; } \
        static const struct dev_ops dead_ops = { ops_read, ops_write }; \
        const char kept_tag[8] = \"kept\"; \
        static struct dev *alloc_dev(void *priv, const struct dev_ops *ops) \
            { (void)ops; return (struct dev *)priv; } \
        struct dev *make_dev(void *p) { return alloc_dev(p, &dead_ops); } \
        const char *tag(void) { return kept_tag; }";

    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        let obj = emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit object ({target:?}): {e}"));

        let syms = elf_symbol_shndx(&obj);
        let named = |n: &str| syms.iter().any(|(s, _)| s == n);
        for gone in ["dev_private", "ops_read", "ops_write"] {
            assert!(
                !named(gone),
                "{target:?}: `{gone}` survives after the orphaned ops table is dropped \
                 (symbols: {syms:?})"
            );
        }
        assert!(
            named("kept_tag") && named("make_dev") && named("tag"),
            "{target:?}: a still-referenced definition was dropped (symbols: {syms:?})"
        );
        let rela_data = elf64_section(&obj, ".rela.data").unwrap_or(&[]);
        assert!(
            rela_data.is_empty(),
            "{target:?}: the dropped table's function-pointer relocations survive \
             ({} bytes of .rela.data)",
            rela_data.len()
        );

        // The survivor kept its bytes, and the code that names it points
        // at where the repack put it. `kept_tag` is `const` and holds no
        // relocated slot, so it is carved into `.rodata` and `.data`
        // keeps only the NULL guard.
        let data = elf64_section(&obj, ".data").expect("no .data section");
        let rodata = elf64_section(&obj, ".rodata").expect("no .rodata section");
        let (value, size) =
            elf_data_symbol_value_size(&obj, "kept_tag").expect("kept_tag symtab entry");
        assert_eq!(
            size, 8,
            "{target:?}: `kept_tag` lost its st_size across the repack"
        );
        assert_eq!(
            data.len(),
            crate::badc_codegen::layout::DATA_GUARD,
            "{target:?}: .data should hold only the NULL guard"
        );
        assert_eq!(
            value, 0,
            "{target:?}: `kept_tag` moved to an unexpected offset"
        );
        assert_eq!(
            &rodata[value as usize..value as usize + 5],
            b"kept\0",
            "{target:?}: `kept_tag` bytes did not move with its symbol"
        );
        let text_target = elf_first_data_reloc_target(&obj, target);
        assert_eq!(
            text_target,
            Some(value),
            "{target:?}: the `.text` reference to `kept_tag` does not follow the repack"
        );
    }
}

/// Section header table of an ELF64 object as
/// `(name, sh_type, sh_size, sh_link, sh_info)`.
/// `sh_flags` of a named section.
fn elf64_section_flags(obj: &[u8], name: &str) -> Option<u64> {
    let u16a = |o: usize| u16::from_le_bytes(obj[o..o + 2].try_into().unwrap()) as usize;
    let u32a = |o: usize| u32::from_le_bytes(obj[o..o + 4].try_into().unwrap());
    let u64a = |o: usize| u64::from_le_bytes(obj[o..o + 8].try_into().unwrap());
    let shoff = u64a(0x28) as usize;
    let shentsize = u16a(0x3a);
    let str_off = u64a(shoff + u16a(0x3e) * shentsize + 0x18) as usize;
    (0..u16a(0x3c)).find_map(|i| {
        let h = shoff + i * shentsize;
        let s = str_off + u32a(h) as usize;
        let e = obj[s..].iter().position(|&c| c == 0).map_or(s, |n| s + n);
        (&obj[s..e] == name.as_bytes()).then(|| u64a(h + 8))
    })
}

/// C99 6.4.5p6 leaves modifying a string literal undefined, and the
/// placement is what enforces it. Consumers also classify a pointer by
/// where it landed rather than by its declared type: a release routine
/// that skips pointers into the read-only data range would free a literal
/// left in the writable image as though it were heap.
///
/// Locks both directions: anonymous literals -- including the template a
/// local aggregate is copied from -- land in a `.rodata` carrying no
/// `SHF_WRITE`, while every form in which a literal becomes an object's
/// writable storage stays in `.data`.
#[test]
fn string_literals_are_placed_in_read_only_data() {
    use crate::badc_backend::object::elf_abi::SHF_WRITE;
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        char mut_g[] = \"mutable-global\"; \
        static char mut_s[] = \"mutable-static\"; \
        char mut_pad[10] = \"padded-ab\"; \
        const char c_named[] = \"const-named\"; \
        const char *anon(void) { return \"anon-literal\"; } \
        const char *tab[] = { \"tab-entry\" }; \
        char local_copy(void) { char t[] = \"local-template\"; t[0] = 'Z'; return t[1]; } \
        char *touch(int i) { return i ? mut_g : (i > 1 ? mut_s : mut_pad); }";

    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let obj = emit_native_with_options(
            &program,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new()
            },
        )
        .unwrap_or_else(|e| panic!("emit object ({target:?}): {e}"));

        let rodata = elf64_section(&obj, ".rodata").expect("no .rodata section");
        let data = elf64_section(&obj, ".data").unwrap_or(&[]);
        let holds =
            |hay: &[u8], needle: &str| hay.windows(needle.len()).any(|w| w == needle.as_bytes());

        let flags = elf64_section_flags(&obj, ".rodata").expect("no .rodata header");
        assert_eq!(
            flags & SHF_WRITE,
            0,
            "{target:?}: .rodata is writable (sh_flags {flags:#x})"
        );
        // Anonymous immutable data: the literal an expression yields, the
        // one a pointer table names, and a local aggregate's template.
        for lit in ["anon-literal", "tab-entry", "local-template", "const-named"] {
            assert!(holds(rodata, lit), "{target:?}: `{lit}` is not in .rodata");
            assert!(
                !holds(data, lit),
                "{target:?}: `{lit}` is still in the writable .data"
            );
        }
        // A literal that initializes writable storage is that object's
        // image and must stay writable.
        for mutable in ["mutable-global", "mutable-static", "padded-ab"] {
            assert!(
                holds(data, mutable),
                "{target:?}: `{mutable}` left the writable .data"
            );
            assert!(
                !holds(rodata, mutable),
                "{target:?}: `{mutable}` was made read-only"
            );
        }
    }
}

fn elf64_section_table(obj: &[u8]) -> alloc::vec::Vec<(alloc::string::String, u32, u64, u32, u32)> {
    let u16a = |o: usize| u16::from_le_bytes(obj[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(obj[o..o + 4].try_into().unwrap());
    let u64a = |o: usize| u64::from_le_bytes(obj[o..o + 8].try_into().unwrap());
    let shoff = u64a(0x28) as usize;
    let shentsize = u16a(0x3a) as usize;
    let shnum = u16a(0x3c) as usize;
    let hdr = |i: usize| shoff + i * shentsize;
    let str_off = u64a(hdr(u16a(0x3e) as usize) + 0x18) as usize;
    (0..shnum)
        .map(|i| {
            let h = hdr(i);
            let s = str_off + u32a(h) as usize;
            let e = obj[s..].iter().position(|&c| c == 0).map_or(s, |n| s + n);
            (
                alloc::string::String::from_utf8_lossy(&obj[s..e]).into_owned(),
                u32a(h + 4),
                u64a(h + 0x20),
                u32a(h + 0x28),
                u32a(h + 0x2c),
            )
        })
        .collect()
}

/// A relocation section with no entries describes nothing, and a
/// consumer that reaches one through its target's `sh_info` link has no
/// entry to read. Emitting one is also outside what any other producer
/// does, so the writer drops it and compacts the section numbering; the
/// checks below cover both halves.
#[cfg(feature = "debuginfo")]
#[test]
fn relocatable_objects_carry_no_empty_relocation_sections() {
    use crate::badc_backend::object::elf_abi::{SHN_LORESERVE, SHT_RELA, SHT_SYMTAB};
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    // Each source leaves a different subset of the fixed relocation
    // tables empty: no relocations at all, code-only, data-only, and
    // both.
    const CASES: &[&str] = &[
        "int f(int x){return x+1;}",
        "int g=3; int f(void){return g;}",
        "extern int e; int *p=&e;",
        "extern int e; int *p=&e; int f(void){return *p;}",
        "_Thread_local int t; int f(void){return t;}",
        "__attribute__((section(\"placed\"))) int s=7; int f(void){return s;}",
    ];
    for src in CASES {
        for debug in [false, true] {
            for &target in super::ELF_TARGETS {
                let program = Compiler::with_options(
                    src.to_string(),
                    target,
                    CompileOptions::default().with_no_entry_point(true),
                )
                .compile()
                .unwrap_or_else(|e| panic!("compile ({src}, {target:?}): {e}"));
                let opts = NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    ..NativeOptions::new().with_debug_info(debug)
                };
                let obj = crate::emit_native_with_options(&program, target, opts)
                    .unwrap_or_else(|e| panic!("emit ({src}, {target:?}): {e}"));
                let secs = elf64_section_table(&obj);
                let ctx = alloc::format!("{src} [{target:?}, debug={debug}]");
                for (name, ty, size, link, info) in &secs {
                    if *ty != SHT_RELA {
                        continue;
                    }
                    assert!(*size != 0, "{ctx}: `{name}` has no entries");
                    assert_eq!(
                        secs.get(*link as usize).map(|s| s.1),
                        Some(SHT_SYMTAB),
                        "{ctx}: `{name}` sh_link does not name the symbol table"
                    );
                    let base = name.strip_prefix(".rela").expect("relocation section name");
                    assert_eq!(
                        secs.get(*info as usize).map(|s| s.0.as_str()),
                        Some(base),
                        "{ctx}: `{name}` sh_info does not name `{base}`"
                    );
                }
                // Every section index recorded in the symbol table still
                // names a section after the numbering was compacted.
                for (sym, shndx) in elf_symbol_shndx(&obj) {
                    assert!(
                        shndx >= SHN_LORESERVE || (shndx as usize) < secs.len(),
                        "{ctx}: symbol `{sym}` names section {shndx} of {}",
                        secs.len()
                    );
                }
                // A defined data object lands in a content section, not
                // in a relocation or string table.
                for (sym, shndx) in elf_symbol_shndx(&obj) {
                    if sym != "g" && sym != "p" && sym != "s" {
                        continue;
                    }
                    let sec = &secs[shndx as usize];
                    assert_ne!(sec.1, SHT_RELA, "{ctx}: `{sym}` resolves to `{}`", sec.0);
                }
            }
        }
    }
}

/// Section headers of an ELF64 object as
/// `(name, sh_type, sh_offset, sh_size, sh_info)`.
fn elf64_section_headers(
    obj: &[u8],
) -> alloc::vec::Vec<(alloc::string::String, u32, u64, u64, u32)> {
    let u16a = |o: usize| u16::from_le_bytes(obj[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(obj[o..o + 4].try_into().unwrap());
    let u64a = |o: usize| u64::from_le_bytes(obj[o..o + 8].try_into().unwrap());
    let shoff = u64a(0x28) as usize;
    let shentsize = u16a(0x3a) as usize;
    let shnum = u16a(0x3c) as usize;
    let hdr = |i: usize| shoff + i * shentsize;
    let str_off = u64a(hdr(u16a(0x3e) as usize) + 0x18) as usize;
    (0..shnum)
        .map(|i| {
            let h = hdr(i);
            let s = str_off + u32a(h) as usize;
            let e = obj[s..].iter().position(|&c| c == 0).map_or(s, |n| s + n);
            (
                alloc::string::String::from_utf8_lossy(&obj[s..e]).into_owned(),
                u32a(h + 4),
                u64a(h + 0x18),
                u64a(h + 0x20),
                u32a(h + 0x2c),
            )
        })
        .collect()
}

/// `(sh_flags, sh_addralign, section index)` of the section named
/// `name`, read straight from the header table.
fn elf64_shdr_flags_align(obj: &[u8], name: &str) -> Option<(u64, u64, usize)> {
    let u16a = |o: usize| u16::from_le_bytes(obj[o..o + 2].try_into().unwrap());
    let u64a = |o: usize| u64::from_le_bytes(obj[o..o + 8].try_into().unwrap());
    let shoff = u64a(0x28) as usize;
    let shentsize = u16a(0x3a) as usize;
    let names = elf64_section_headers(obj);
    let idx = names.iter().position(|(n, ..)| n == name)?;
    let h = shoff + idx * shentsize;
    Some((u64a(h + 8), u64a(h + 0x30), idx))
}

/// Full `.symtab` records of an ELF64 object as
/// `(name, st_info, st_shndx, st_value, st_size)`.
fn elf64_symbol_records(b: &[u8]) -> alloc::vec::Vec<(alloc::string::String, u8, u16, u64, u64)> {
    let u16a = |o: usize| u16::from_le_bytes(b[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let u64a = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let shoff = u64a(0x28) as usize;
    let shentsize = u16a(0x3a) as usize;
    let shnum = u16a(0x3c) as usize;
    let Some(sh) = (0..shnum)
        .map(|i| shoff + i * shentsize)
        .find(|&sh| u32a(sh + 4) == 2)
    else {
        return alloc::vec::Vec::new();
    };
    let sym_off = u64a(sh + 0x18) as usize;
    let sym_len = u64a(sh + 0x20) as usize;
    let strsh = shoff + (u32a(sh + 0x28) as usize) * shentsize;
    let str_off = u64a(strsh + 0x18) as usize;
    let mut out = alloc::vec::Vec::new();
    let mut p = sym_off;
    while p + 24 <= sym_off + sym_len {
        let s = str_off + u32a(p) as usize;
        let e = b[s..].iter().position(|&c| c == 0).map_or(s, |n| s + n);
        out.push((
            alloc::string::String::from_utf8_lossy(&b[s..e]).into_owned(),
            b[p + 4],
            u16a(p + 6),
            u64a(p + 8),
            u64a(p + 16),
        ));
        p += 24;
    }
    out
}

/// For a RELA relocation the addend lives in `r_addend`; the target
/// field in the section image carries no information and stays zero, and
/// a loader may require it zero before applying the
/// relocation. Pointer slots in static data used to leak the VM's baked
/// values (the target's data offset for data pointers, the function's
/// `ent_pc` for function pointers).
#[cfg(feature = "debuginfo")]
#[test]
fn relocated_slots_are_zero_in_relocatable_objects() {
    use crate::badc_backend::object::elf_abi::{SHT_NOBITS, SHT_RELA};
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    // Data pointers to a static object, function pointers to static
    // functions (several, so a leaked consecutive index is caught), a
    // pointer to an extern object, a string-literal pointer, and a
    // function pointer the section attribute moves into a named
    // section.
    const SRC: &str = "\
        static int inc(int x) { return x + 1; } \
        static int dec(int x) { return x - 1; } \
        static int gv = 7; \
        extern int ev; \
        typedef int (*fnp)(int); \
        static fnp table[4] = { inc, dec, inc, dec }; \
        static int *pg = &gv; \
        static int *pe = &ev; \
        static const char *msg = \"m\"; \
        __attribute__((section(\"placed\"))) fnp placed_fn = inc; \
        int use(int i) { return table[i](*pg + *pe) + (int)*msg; }";
    // Slot width of a relocation type whose target field is a whole
    // little-endian integer. Instruction-field relocations (aarch64
    // ADRP/ADD/CALL26, TLS immediates) encode into opcode bits and are
    // not slot-shaped.
    fn slot_width(machine: u16, rtype: u32) -> Option<usize> {
        match (machine, rtype) {
            // R_X86_64_64 / PC64, then PC32 / PLT32 / 32 / 32S.
            (62, 1) | (62, 24) => Some(8),
            (62, 2) | (62, 4) | (62, 10) | (62, 11) => Some(4),
            // R_AARCH64_ABS64 / PREL64, then ABS32 / PREL32.
            (183, 257) | (183, 260) => Some(8),
            (183, 258) | (183, 261) => Some(4),
            _ => None,
        }
    }
    for debug in [false, true] {
        for &target in super::ELF_TARGETS {
            let program = Compiler::with_options(
                SRC.to_string(),
                target,
                CompileOptions::default().with_no_entry_point(true),
            )
            .compile()
            .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new().with_debug_info(debug)
            };
            let obj = crate::emit_native_with_options(&program, target, opts)
                .unwrap_or_else(|e| panic!("emit ({target:?}): {e}"));
            let machine = u16::from_le_bytes(obj[0x12..0x14].try_into().unwrap());
            let secs = elf64_section_headers(&obj);
            let ctx = alloc::format!("{target:?}, debug={debug}");
            let mut abs_slots = 0usize;
            for (name, ty, off, size, info) in &secs {
                if *ty != SHT_RELA {
                    continue;
                }
                let (tname, tty, toff, _tsize, _) = &secs[*info as usize];
                assert_ne!(
                    *tty, SHT_NOBITS,
                    "{ctx}: `{name}` relocates the no-bits section `{tname}`"
                );
                for r in obj[*off as usize..(*off + *size) as usize]
                    .as_chunks::<24>()
                    .0
                    .iter()
                {
                    let r_offset = u64::from_le_bytes(r[0..8].try_into().unwrap());
                    let rtype = u32::from_le_bytes(r[8..12].try_into().unwrap());
                    let Some(w) = slot_width(machine, rtype) else {
                        continue;
                    };
                    if w == 8 {
                        abs_slots += 1;
                    }
                    let lo = (*toff + r_offset) as usize;
                    let slot = &obj[lo..lo + w];
                    assert!(
                        slot.iter().all(|&b| b == 0),
                        "{ctx}: `{name}` entry at {r_offset:#x} (type {rtype}) leaves \
                         {slot:02x?} in `{tname}`"
                    );
                }
            }
            // 4 table entries + pg + pe + msg + placed_fn.
            assert!(
                abs_slots >= 8,
                "{ctx}: only {abs_slots} absolute pointer slots seen -- the sweep \
                 no longer covers the initializers it was written for"
            );
        }
    }
}

/// An `extern` declaration carrying `alias("target")` defines the
/// symbol, and a name referenced from file-scope asm binds to that
/// definition -- one symbol table entry, no undefined duplicate, with
/// the definition at the target's storage. A later `extern typeof(x) x;`
/// redeclaration denotes the same definition and must not detach it.
#[cfg(feature = "assembler")]
#[test]
fn alias_defined_object_referenced_from_asm_binds_to_its_definition() {
    use crate::badc_backend::object::elf_abi::SHN_LORESERVE;
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    const SRC: &str = "\
        static const unsigned fk[4] __attribute__((__aligned__(1 << 6))) = { 1, 2, 3, 4 }; \
        extern const unsigned pub_fk[4] __attribute__((alias(\"fk\"))); \
        static const unsigned priv_fk[4] __attribute__((alias(\"fk\"))); \
        extern typeof(pub_fk) pub_fk; \
        asm(\".section \\\".export_symbol\\\",\\\"a\\\"\\n\" \
            \"__export_symbol_pub_fk:\\n\" \
            \".asciz \\\"\\\"\\n\" \
            \".balign 8\\n\" \
            \".quad pub_fk\\n\" \
            \".quad priv_fk\\n\" \
            \".previous\\n\"); \
        int probe(void) { return (int)(pub_fk[0] + priv_fk[1]); }";
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new()
        };
        let obj = crate::emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit ({target:?}): {e}"));
        let syms = elf64_symbol_records(&obj);
        let pubs: alloc::vec::Vec<_> = syms.iter().filter(|s| s.0 == "pub_fk").collect();
        assert_eq!(
            pubs.len(),
            1,
            "{target:?}: `pub_fk` must have one entry, got {pubs:?}"
        );
        let &(_, info, shndx, value, size) = pubs[0];
        assert_eq!(info >> 4, 1, "{target:?}: `pub_fk` binding is not GLOBAL");
        assert_eq!(info & 0xf, 1, "{target:?}: `pub_fk` type is not OBJECT");
        assert!(
            shndx != 0 && shndx < SHN_LORESERVE,
            "{target:?}: `pub_fk` is not defined (st_shndx {shndx})"
        );
        assert_eq!(size, 16, "{target:?}: `pub_fk` lost the target's size");
        // The definition names the target's storage: the section bytes
        // at `st_value` are `fk`'s initializer.
        let secs = elf64_section_headers(&obj);
        let (_, _, sec_off, _, _) = secs[shndx as usize];
        let lo = (sec_off + value) as usize;
        let mut want = [0u8; 16];
        for (i, v) in [1u32, 2, 3, 4].iter().enumerate() {
            want[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        assert_eq!(
            &obj[lo..lo + 16],
            &want,
            "{target:?}: `pub_fk` does not point at `fk`'s bytes"
        );
        // The internal-linkage alias resolved section-relative; no
        // undefined entry may carry either alias name.
        for (name, _, shndx, _, _) in &syms {
            assert!(
                !((name == "pub_fk" || name == "priv_fk") && *shndx == 0),
                "{target:?}: `{name}` gained an undefined entry"
            );
        }
        // Both asm references landed, each against a defined target.
        let rela = elf64_section(&obj, ".rela.export_symbol").expect("asm section relocations");
        assert_eq!(rela.len(), 48, "{target:?}: expected two RELA entries");
        for r in rela.as_chunks::<24>().0.iter() {
            let sym_idx = u32::from_le_bytes(r[12..16].try_into().unwrap()) as usize;
            let (name, _, shndx, _, _) = &syms[sym_idx];
            assert!(
                *shndx != 0,
                "{target:?}: asm reference to `{name}` binds to an undefined symbol"
            );
        }
    }
}

/// An assembly-time assignment to a name defines an `SHN_ABS` symbol, and
/// a `.size` naming a `.set` alias states the alias's own extent. A name
/// carrying the local-label prefix stays out of the table.
#[cfg(feature = "assembler")]
#[test]
fn an_assembly_time_assignment_defines_an_absolute_symbol() {
    use crate::badc_backend::object::elf_abi::SHN_ABS;
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    const SRC: &str = "\
        asm(\".text\\n\" \
            \".globl real\\n\" \
            \"real:\\n\" \
            \".byte 0,0,0,0\\n\" \
            \".set sz, 4\\n\" \
            \".set .Lhidden, 8\\n\" \
            \".globl aliased\\n\" \
            \".set aliased, real\\n\" \
            \".size aliased, sz\\n\");";
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new()
        };
        let obj = crate::emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit ({target:?}): {e}"));
        let syms = elf64_symbol_records(&obj);
        let sz: alloc::vec::Vec<_> = syms.iter().filter(|s| s.0 == "sz").collect();
        assert_eq!(
            sz.len(),
            1,
            "{target:?}: `sz` must have one entry: {syms:?}"
        );
        let &(_, info, shndx, value, size) = sz[0];
        assert_eq!((info >> 4, info & 0xf), (0, 0), "{target:?}: `sz` binding");
        assert_eq!(shndx, SHN_ABS, "{target:?}: `sz` is not SHN_ABS");
        assert_eq!((value, size), (4, 0), "{target:?}: `sz` value/size");
        let aliased = syms
            .iter()
            .find(|s| s.0 == "aliased")
            .unwrap_or_else(|| panic!("{target:?}: `aliased` missing from .symtab"));
        assert_eq!(aliased.4, 4, "{target:?}: `aliased` lost its own `.size`");
        assert!(
            !syms.iter().any(|s| s.0 == ".Lhidden"),
            "{target:?}: a local-label assignment reached .symtab"
        );
    }
}

/// An export table built through file-scope asm holds one
/// `.export_symbol` record per export: a `__export_symbol_<name>`
/// label, the license as `.asciz`, the namespace as adjacent `.ascii`
/// literals with an explicit NUL, then `.balign 8` and a `.quad <name>`.
/// A post-link reader pairs each relocation with the nearest label at or
/// below its offset and requires the relocation's target to be the GLOBAL
/// symbol named by the label suffix, so the byte layout, the label
/// placement, and the relocation targets must be what that reader expects.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "assembler"))]
#[test]
fn file_scope_export_records_take_the_expected_shape() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    const SRC: &str = "\
        int plain_sym; \
        int ns_sym; \
        asm(\".section \\\".export_symbol\\\",\\\"a\\\" ; __export_symbol_plain_sym: ; .asciz \\\"\\\" ; .ascii \\\"\\\" \\\"\\\\0\\\" ; .balign 8 ; .quad plain_sym ; .previous\"); \
        asm(\".section \\\".export_symbol\\\",\\\"a\\\" ; __export_symbol_ns_sym: ; .asciz \\\"GPL\\\" ; .ascii \\\"module:\\\" \\\"m_one,m_two\\\" \\\"\\\\0\\\" ; .balign 8 ; .quad ns_sym ; .previous\");";
    // Record 0 holds two empty strings and its pointer slot at +8; record 1
    // starts at +16 with "GPL\0", the concatenated namespace, padding, and
    // its slot at +40.
    let mut want = [0u8; 48];
    want[16..20].copy_from_slice(b"GPL\0");
    want[20..39].copy_from_slice(b"module:m_one,m_two\0");
    for (target, reloc_ty) in [(Target::LinuxX64, 1u32), (Target::LinuxAarch64, 257u32)] {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new()
        };
        let obj = crate::emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit ({target:?}): {e}"));
        let sec = elf64_section(&obj, ".export_symbol").expect("export section");
        assert_eq!(
            sec, want,
            "{target:?}: record bytes differ from the expected layout"
        );
        let (flags, addralign, sec_idx) =
            elf64_shdr_flags_align(&obj, ".export_symbol").expect("export header");
        assert_eq!(flags, 2, "{target:?}: section flags are not SHF_ALLOC");
        assert_eq!(addralign, 8, "{target:?}: section alignment diverges");
        let syms = elf64_symbol_records(&obj);
        for (label, at) in [
            ("__export_symbol_plain_sym", 0u64),
            ("__export_symbol_ns_sym", 16),
        ] {
            let (_, info, shndx, value, _) = *syms
                .iter()
                .find(|s| s.0 == label)
                .unwrap_or_else(|| panic!("{target:?}: `{label}` missing"));
            assert_eq!(info >> 4, 0, "{target:?}: `{label}` is not LOCAL");
            assert_eq!(info & 0xf, 0, "{target:?}: `{label}` is not NOTYPE");
            assert_eq!(shndx as usize, sec_idx, "{target:?}: `{label}` section");
            assert_eq!(value, at, "{target:?}: `{label}` is off its record");
        }
        let rela = elf64_section(&obj, ".rela.export_symbol").expect("export relocations");
        assert_eq!(rela.len(), 48, "{target:?}: expected two RELA entries");
        for (r, (off, name)) in rela
            .as_chunks::<24>()
            .0
            .iter()
            .zip([(8u64, "plain_sym"), (40, "ns_sym")])
        {
            assert_eq!(
                u64::from_le_bytes(r[0..8].try_into().unwrap()),
                off,
                "{target:?}: `{name}` slot offset"
            );
            assert_eq!(
                u32::from_le_bytes(r[8..12].try_into().unwrap()),
                reloc_ty,
                "{target:?}: `{name}` relocation type"
            );
            assert_eq!(r[16..24], [0; 8], "{target:?}: `{name}` addend");
            let sym_idx = u32::from_le_bytes(r[12..16].try_into().unwrap()) as usize;
            let (target_name, info, shndx, _, _) = &syms[sym_idx];
            assert_eq!(target_name, name, "{target:?}: relocation target name");
            assert_eq!(info >> 4, 1, "{target:?}: `{name}` target is not GLOBAL");
            assert_ne!(*shndx, 0, "{target:?}: `{name}` target is undefined");
        }
    }
}

/// A block-scope static object has no linkage (C99 6.2.2p6): a name
/// shared with a file-scope `extern` declaration must bind to the
/// block-scope storage, and the unreferenced extern must not surface
/// as an undefined symbol or a relocation target.
#[test]
fn block_scope_static_shadowing_an_extern_binds_locally() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    const SRC: &str = "\
        extern unsigned long long cc_mask; \
        unsigned long pick(unsigned int cc, unsigned long flags) { \
            static const unsigned long cc_mask[6] = {0x800, 1, 0x40, 0x41, 0x80, 4}; \
            return flags & cc_mask[cc >> 1]; \
        }";
    let mut table = [0u8; 48];
    for (i, v) in [0x800u64, 1, 0x40, 0x41, 0x80, 4].iter().enumerate() {
        table[i * 8..i * 8 + 8].copy_from_slice(&v.to_le_bytes());
    }
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new()
        };
        let obj = crate::emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit ({target:?}): {e}"));
        let syms = elf64_symbol_records(&obj);
        for (name, _, shndx, _, _) in &syms {
            assert!(
                !(name == "cc_mask" && *shndx == 0),
                "{target:?}: the shadowed extern surfaced as an undefined symbol"
            );
        }
        for (name, ty, off, size, _) in elf64_section_headers(&obj) {
            if ty != 4 || !name.starts_with(".rela") {
                continue;
            }
            for r in obj[off as usize..(off + size) as usize].as_chunks::<24>().0 {
                let sym_idx = u32::from_le_bytes(r[12..16].try_into().unwrap()) as usize;
                assert_ne!(
                    syms[sym_idx].0, "cc_mask",
                    "{target:?}: a reference relocated against the extern"
                );
            }
        }
        assert!(
            obj.windows(48).any(|w| w == table),
            "{target:?}: the block-scope table's storage is missing"
        );
    }
}

/// A `.set` / `.equ` / `.equiv` at function-body code level defines a
/// symbol of the unit, as one inside a section does: it leaves the code
/// stream the arch backend encodes and reaches the unit's declarations. A
/// constant binds the name `SHN_ABS`, an assignment to another name takes
/// that name's definition, and an assignment to a name the unit does not
/// define emits no symbol.
#[cfg(feature = "inline-asm")]
#[test]
fn code_level_assignment_defines_a_unit_symbol() {
    use crate::badc_backend::object::elf_abi::SHN_ABS;
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    const SRC: &str = "\
        void f(void) { \
          asm(\".pushsection .tgt,\\\"a\\\"\\n\" \
              \"lbl:\\n\" \
              \".long 0\\n\" \
              \".popsection\\n\" \
              \".globl al\\n\" \
              \".set al, lbl\\n\" \
              \".globl kq\\n\" \
              \".equiv kq, 5\\n\" \
              \".set dangling, nowhere\\n\"); }";
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new()
        };
        let obj = crate::emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit ({target:?}): {e}"));
        let syms = elf64_symbol_records(&obj);
        let one = |n: &str| {
            let found: alloc::vec::Vec<_> = syms.iter().filter(|s| s.0 == n).collect();
            assert_eq!(found.len(), 1, "{target:?}: `{n}` entries {found:?}");
            (found[0].1, found[0].2, found[0].3)
        };
        assert_eq!(
            one("kq"),
            (0x10, SHN_ABS, 5),
            "{target:?}: `.equiv kq, 5` is not a global absolute 5"
        );
        let (_, lbl_shndx, lbl_value) = one("lbl");
        assert_eq!(
            one("al"),
            (0x10, lbl_shndx, lbl_value),
            "{target:?}: `.set al, lbl` did not take the label's definition"
        );
        assert!(
            !syms.iter().any(|s| s.0 == "dangling"),
            "{target:?}: an assignment to an undefined name emitted a symbol"
        );
    }
}

/// The post-inline recompaction lowers prebuilt bodies, so the import
/// table has to come from those bodies rather than from the ASTs. An
/// import whose only source reference is a static helper the inliner
/// consumed survives only in the caller's inlined copy: resolving from
/// the (now function-pruned) ASTs left the binding unresolved and the
/// `Inst::ImmExtCode` emit with no import to relocate against.
#[cfg(feature = "optimizer")]
#[test]
fn post_inline_recompaction_keeps_inlined_import() {
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        #include <string.h> \n\
        struct dev; struct dev_ops { long long (*read)(struct dev *); }; \
        extern long long dev_private(struct dev *d); \
        static long long ops_read(struct dev *d) { return dev_private(d); } \
        static const struct dev_ops dead_ops = { ops_read }; \
        static unsigned long apply(const char *s, unsigned long (*fn)(const char *)) \
            { return fn(s); } \
        static unsigned long measure(const char *s) { return apply(s, strlen); } \
        static struct dev *alloc_dev(void *p, const struct dev_ops *o) \
            { (void)o; return (struct dev *)p; } \
        unsigned long span(const char *s, void *p) \
            { return measure(s) + (alloc_dev(p, &dead_ops) != 0); }";

    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        let obj = emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit object ({target:?}): {e}"));
        let syms = elf_symbol_shndx(&obj);
        assert!(
            syms.iter().any(|(n, _)| n == "strlen"),
            "{target:?}: the inlined import lost its symbol (symbols: {syms:?})"
        );
        assert!(
            !syms
                .iter()
                .any(|(n, _)| n == "ops_read" || n == "dev_private"),
            "{target:?}: the orphaned table's function survived (symbols: {syms:?})"
        );
    }
}

/// A data-liveness probe stops as soon as it has a report, so its
/// `Build` carries no image -- not even the `output_kind` the writer
/// routes on. Stopping only pays off when the caller holds a compaction
/// plan to replay the report against. A unit with no function to walk
/// gets no plan, yet the -O pipeline still reports its unreferenced
/// objects, so the probe must run to completion instead of handing the
/// writer an empty `Build`: PE routed that to the executable writer and
/// failed on the entry stub, ELF wrote a linked image where an object
/// was asked for.
///
/// Locks: `-O` relocatable output for a data-only unit is an `ET_REL`
/// object that still defines its externally visible data.
#[cfg(feature = "optimizer")]
#[test]
fn data_only_unit_at_o_emits_relocatable_object() {
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "static const char dead_tag[8] = \"dead\"; \
                       const char kept_tag[8] = \"kept\";";

    for target in super::native_targets() {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        let obj = emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit object ({target:?}): {e}"));
        assert_eq!(
            u16::from_le_bytes(obj[16..18].try_into().unwrap()),
            1,
            "{target:?}: relocatable output is not ET_REL"
        );
        let syms = elf_symbol_shndx(&obj);
        assert!(
            syms.iter().any(|(n, _)| n == "kept_tag"),
            "{target:?}: the unit's data symbol is missing (symbols: {syms:?})"
        );
    }
}

/// `(st_value, st_size)` of the named `STT_OBJECT` symbol.
fn elf_data_symbol_value_size(b: &[u8], name: &str) -> Option<(u64, u64)> {
    let u16a = |o: usize| u16::from_le_bytes(b[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let u64a = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let shoff = u64a(0x28) as usize;
    let shentsize = u16a(0x3a) as usize;
    let shnum = u16a(0x3c) as usize;
    let sh = (0..shnum)
        .map(|i| shoff + i * shentsize)
        .find(|&sh| u32a(sh + 4) == 2)?;
    let sym_off = u64a(sh + 0x18) as usize;
    let sym_len = u64a(sh + 0x20) as usize;
    let strsh = shoff + (u32a(sh + 0x28) as usize) * shentsize;
    let str_off = u64a(strsh + 0x18) as usize;
    let mut p = sym_off;
    while p + 24 <= sym_off + sym_len {
        let s = str_off + u32a(p) as usize;
        let e = b[s..].iter().position(|&c| c == 0).map_or(s, |n| s + n);
        if b[s..e] == *name.as_bytes() && b[p + 4] & 0xf == 1 {
            return Some((u64a(p + 8), u64a(p + 16)));
        }
        p += 24;
    }
    None
}

/// `.data`-relative byte the object's single `.rela.text` entry names.
/// x86-64 uses a PC-relative `lea` whose addend carries the -4 the
/// instruction end contributes; aarch64's `adrp` / `add` pair addends
/// are the target offset itself.
fn elf_first_data_reloc_target(b: &[u8], target: crate::Target) -> Option<u64> {
    let rela = elf64_section(b, ".rela.text")?;
    if rela.len() < 24 {
        return None;
    }
    let addend = i64::from_le_bytes(rela[16..24].try_into().unwrap());
    Some(match target {
        crate::Target::LinuxX64 => (addend + 4) as u64,
        _ => addend as u64,
    })
}

/// `-mstrict-align` (`NativeOptions::strict_align`): an aggregate copy
/// must not transfer in units wider than the copied type's alignment.
/// Code that runs with the MMU off sees Device-typed memory, where an
/// unaligned access raises an alignment fault rather than being fixed
/// up, so an 8-byte load against a 4-aligned `struct { int x, y; }`
/// faults there.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn strict_align_narrows_the_aggregate_copy_transfer_width() {
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};

    const SRC: &str = "struct T { int x, y; };\n\
         void copy_t(struct T *d, struct T *s) { *d = *s; }\n";
    let emit = |target: Target, strict_align: bool| -> Vec<u8> {
        let prog = crate::Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile struct copy: {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            strict_align,
            ..NativeOptions::default()
        };
        emit_native_with_options(&prog, target, opts)
            .unwrap_or_else(|e| panic!("emit object (strict_align={strict_align}): {e}"))
    };

    // aarch64: count LDR/STR <Xt>, [<Xn>, #imm] (unsigned offset,
    // size=11) off a base that is neither `sp` nor `fp`. The frame is
    // 16-aligned by construction; every other base in this fixture is
    // one of the two 4-aligned struct pointers.
    let a64_wide = |obj: &[u8]| -> usize {
        elf_text(obj)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .filter(|insn| {
                let ldst64 = insn & 0xFFC0_0000 == 0xF940_0000 || insn & 0xFFC0_0000 == 0xF900_0000;
                let base = (insn >> 5) & 31;
                ldst64 && base != 29 && base != 31
            })
            .count()
    };
    assert_eq!(
        a64_wide(&emit(Target::LinuxAarch64, false)),
        2,
        "aarch64 default should copy the 8-byte struct with one ldr/str pair"
    );
    assert_eq!(
        a64_wide(&emit(Target::LinuxAarch64, true)),
        0,
        "aarch64 strict_align still copies through 64-bit accesses"
    );

    // x86_64: the copy's 8-byte `mov` carries a REX.W prefix; the
    // narrowed form drops it. Count `REX.W 8B /r` (load) and
    // `REX.W 89 /r` (store) with a register base and no SIB.
    let x64_wide = |obj: &[u8]| -> usize {
        elf_text(obj)
            .windows(3)
            .filter(|w| w[0] & 0xF8 == 0x48 && (w[1] == 0x8B || w[1] == 0x89) && w[2] >> 6 != 3)
            .count()
    };
    let x64_before = x64_wide(&emit(Target::LinuxX64, false));
    assert!(
        x64_before >= 2,
        "x86_64 default should copy the 8-byte struct through 64-bit movs, saw {x64_before}"
    );
    assert!(
        x64_wide(&emit(Target::LinuxX64, true)) < x64_before,
        "x86_64 strict_align did not narrow the copy"
    );
}

/// Count of aarch64 load / store instructions wider than one byte
/// whose base register is neither `sp` nor `fp`. The frame is
/// 16-aligned by construction, so every remaining base in these
/// fixtures is a pointer to the caller's aggregate. Covers the scaled
/// unsigned-offset forms (the only ones the marshalling emits) in both
/// register files.
fn a64_wide_off_object(obj: &[u8]) -> usize {
    const WIDE: [u32; 8] = [
        0xF940_0000, // ldr  Xt
        0xF900_0000, // str  Xt
        0xFD40_0000, // ldr  Dt
        0xFD00_0000, // str  Dt
        0xB940_0000, // ldr  Wt
        0xB900_0000, // str  Wt
        0xBD40_0000, // ldr  St
        0xBD00_0000, // str  St
    ];
    elf_text(obj)
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .filter(|insn| {
            let base = (insn >> 5) & 31;
            WIDE.contains(&(insn & 0xFFC0_0000)) && base != 29 && base != 31
        })
        .count()
}

/// Count of x86_64 eight-byte memory accesses off a base that is not
/// `rbp` / `rsp` / rip-relative: `REX.W 8B/89` and `F2 0F 10/11`
/// (`movsd`). A four-byte access carries neither REX.W nor the prefix,
/// so it is counted separately where a fixture needs it.
fn x64_wide_off_object(obj: &[u8]) -> usize {
    let text = elf_text(obj);
    // Register operands (mod 3), a SIB escape (rm 4) and the rbp /
    // rip-relative forms (rm 5) name the frame or a global, neither of
    // which is the caller's aggregate.
    let off_object = |modrm: u8| -> bool { modrm >> 6 != 3 && modrm & 7 != 4 && modrm & 7 != 5 };
    let mov_rm = |w: &[u8]| -> bool {
        w.len() >= 3 && w[0] & 0xF8 == 0x48 && (w[1] == 0x8B || w[1] == 0x89) && off_object(w[2])
    };
    // `movsd`, whose REX prefix sits between the F2 and the escape.
    let movsd = |w: &[u8]| -> bool {
        if w.first() != Some(&0xF2) {
            return false;
        }
        let r = &w[1..];
        let r = if r.first().is_some_and(|b| b & 0xF0 == 0x40) {
            &r[1..]
        } else {
            r
        };
        r.len() >= 3 && r[0] == 0x0F && (r[1] == 0x10 || r[1] == 0x11) && off_object(r[2])
    };
    (0..text.len())
        .filter(|&i| mov_rm(&text[i..]) || movsd(&text[i..]))
        .count()
}

/// `-mstrict-align` bounds the host-ABI aggregate register
/// marshalling as well as the copies: an eightbyte or HFA member of an
/// under-aligned aggregate is composed from accesses no wider than the
/// aggregate's alignment proves, rather than loaded whole. Covers the
/// caller-side argument gather (integer eightbytes, HFA members, System
/// V SSE eightbytes) and the callee-side by-value return gather.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn strict_align_narrows_the_aggregate_register_marshalling() {
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};

    // Both aggregates are alignment 1, so under the flag no access
    // against them may exceed a byte. `P9` takes two integer eightbytes
    // (an HFA on neither ABI); `H2` is an AAPCS64 HFA and a System V
    // all-SSE eightbyte.
    const SRC: &str = "struct __attribute__((packed)) P9 { char c; int a, b; };\n\
         struct __attribute__((packed)) H2 { float a, b; };\n\
         int take_p(struct P9);\n\
         float take_h(struct H2);\n\
         int call_p(struct P9 *p) { return take_p(*p); }\n\
         float call_h(struct H2 *p) { return take_h(*p); }\n\
         struct P9 ret_p(struct P9 *p) { return *p; }\n\
         struct H2 ret_h(struct H2 *p) { return *p; }\n";
    let emit = |target: Target, strict_align: bool| -> alloc::vec::Vec<u8> {
        let prog = crate::Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile packed marshalling: {e}"));
        emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                strict_align,
                ..NativeOptions::default()
            },
        )
        .unwrap_or_else(|e| panic!("emit object (strict_align={strict_align}): {e}"))
    };

    for (target, count) in [
        (
            Target::LinuxAarch64,
            &a64_wide_off_object as &dyn Fn(&[u8]) -> usize,
        ),
        (Target::LinuxX64, &x64_wide_off_object),
    ] {
        let loose = count(&emit(target, false));
        assert!(
            loose >= 4,
            "{target:?} default should marshal through whole eightbytes, saw {loose}"
        );
        assert_eq!(
            count(&emit(target, true)),
            0,
            "{target:?} strict_align still marshals an alignment-1 aggregate through wide accesses"
        );
    }
}

/// The byte-moving halves of the same lowering: the caller's by-stack
/// aggregate argument copy (System V MEMORY class) and the callee's
/// gather through the indirect-result pointer both read the caller's
/// object, so `-mstrict-align` caps their transfer unit too.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn strict_align_narrows_the_oversize_aggregate_transfers() {
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};

    const SRC: &str = "struct __attribute__((packed)) P25 { char c; long a, b, d; };\n\
         int take_big(struct P25);\n\
         int call_big(struct P25 *p) { return take_big(*p); }\n\
         struct P25 ret_big(struct P25 *p) { return *p; }\n";
    let emit = |target: Target, strict_align: bool| -> alloc::vec::Vec<u8> {
        let prog = crate::Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile oversize aggregate: {e}"));
        emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                strict_align,
                ..NativeOptions::default()
            },
        )
        .unwrap_or_else(|e| panic!("emit object (strict_align={strict_align}): {e}"))
    };

    // aarch64: `strb Wt, [Xn, #imm]`, one per copied byte.
    let a64_strb = |obj: &[u8]| -> usize {
        elf_text(obj)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .filter(|insn| insn & 0xFFC0_0000 == 0x3900_0000)
            .count()
    };
    assert!(
        a64_strb(&emit(Target::LinuxAarch64, false)) < 25,
        "aarch64 default should not copy the aggregate byte by byte"
    );
    assert!(
        a64_strb(&emit(Target::LinuxAarch64, true)) >= 25,
        "aarch64 strict_align left an oversize aggregate transfer unnarrowed"
    );

    // x86_64: `mov [base + disp], r8` -- opcode 0x88 with a memory ModRM.
    let x64_movb = |obj: &[u8]| -> usize {
        elf_text(obj)
            .windows(2)
            .filter(|w| w[0] == 0x88 && w[1] >> 6 != 3)
            .count()
    };
    assert!(
        x64_movb(&emit(Target::LinuxX64, false)) < 25,
        "x86_64 default should not copy the aggregate byte by byte"
    );
    assert!(
        x64_movb(&emit(Target::LinuxX64, true)) >= 25,
        "x86_64 strict_align left the by-stack aggregate copy unnarrowed"
    );
}

/// `Inst::Load` / `Inst::Store` carry the alignment the walker proved
/// for the accessed address, so `-mstrict-align` reaches the accesses a
/// type's layout leaves under-aligned: a packed member, a packed
/// bitfield's storage unit, and a member whose type carries a reduced
/// `__attribute__((aligned))`. Each composes from accesses no wider
/// than that bound instead of one whole-width access.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn strict_align_narrows_the_under_aligned_member_access() {
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};

    // `P` is alignment 1 throughout; `R`'s reduced-alignment member sits
    // at offset 4 with an 8-byte type, so its bound is 4.
    const SRC: &str = "struct __attribute__((packed)) P { char c; int a; long b; };\n\
         struct __attribute__((packed)) B { char c; unsigned x : 24; };\n\
         typedef long __attribute__((aligned(4))) l4;\n\
         struct R { int a; l4 b; };\n\
         int get_a(struct P *p) { return p->a; }\n\
         void set_a(struct P *p, int v) { p->a = v; }\n\
         long get_b(struct P *p) { return p->b; }\n\
         unsigned get_x(struct B *p) { return p->x; }\n\
         void set_x(struct B *p, unsigned v) { p->x = v; }\n\
         long get_r(struct R *p) { return p->b; }\n";
    let emit = |target: Target, strict_align: bool| -> alloc::vec::Vec<u8> {
        let prog = crate::Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile under-aligned member: {e}"));
        emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                strict_align,
                ..NativeOptions::default()
            },
        )
        .unwrap_or_else(|e| panic!("emit object (strict_align={strict_align}): {e}"))
    };

    // Every access against a struct pointer here is under-aligned, so
    // under the flag none may exceed its bound; `get_r`'s is 4, so the
    // aarch64 counter (which admits 4-byte forms) sees it separately.
    let a64_over_bound = |obj: &[u8]| -> usize {
        elf_text(obj)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .filter(|insn| {
                let base = (insn >> 5) & 31;
                let op = insn & 0xFFC0_0000;
                // 8-byte forms, plus the 2/4-byte ones off a pointer.
                let wide = matches!(op, 0xF940_0000 | 0xF900_0000);
                let sub = matches!(
                    op,
                    0xB940_0000 | 0xB900_0000 | 0x7940_0000 | 0x7900_0000 | 0xB980_0000
                );
                (wide || sub) && base != 29 && base != 31
            })
            .count()
    };
    let loose = a64_over_bound(&emit(Target::LinuxAarch64, false));
    assert!(
        loose >= 6,
        "aarch64 default should access each member at its natural width, saw {loose}"
    );
    // `get_r` keeps two 4-byte accesses under the flag: its bound is 4.
    assert_eq!(
        a64_over_bound(&emit(Target::LinuxAarch64, true)),
        2,
        "aarch64 strict_align still accesses an under-aligned member above its bound"
    );

    let x64_loose = x64_wide_off_object(&emit(Target::LinuxX64, false));
    assert!(
        x64_loose >= 2,
        "x86_64 default should access each member at its natural width, saw {x64_loose}"
    );
    assert_eq!(
        x64_wide_off_object(&emit(Target::LinuxX64, true)),
        0,
        "x86_64 strict_align still accesses an under-aligned member through a wide mov"
    );
    // `get_a` reads its four bytes with one `movslq` (`REX.W 63 /r`) or `movl`
    // (`8B /r`); the narrowed form composes from `movzbq` instead.
    let x64_dword_loads = |code: &[u8]| -> usize {
        let mem = |m: u8| m >> 6 != 3 && m & 7 != 5;
        (0..code.len().saturating_sub(2))
            .filter(|&i| {
                let (a, b, c) = (code[i], code[i + 1], code[i + 2]);
                let rex_w = i > 0 && code[i - 1] & 0xF8 == 0x48;
                (a & 0xF8 == 0x48 && b == 0x63 && mem(c)) || (a == 0x8B && mem(b) && !rex_w)
            })
            .count()
    };
    let get_a = |strict_align: bool| function_bytes(&emit(Target::LinuxX64, strict_align), "get_a");
    assert_eq!(
        x64_dword_loads(&get_a(false)),
        1,
        "x86_64 default should read the packed int member in one access"
    );
    assert_eq!(
        x64_dword_loads(&get_a(true)),
        0,
        "x86_64 strict_align still reads a packed int member in one access"
    );
}

/// System V AMD64 3.2.3: the copy of a MEMORY-class argument into the
/// outgoing area and the allocation of that area take code of bounded
/// size, so a 1 MiB aggregate passed by value compiles to a short call.
#[cfg(badc_x86_64)]
#[test]
fn a_large_stack_aggregate_argument_takes_bounded_code() {
    use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "struct big { char b[1 << 20]; };\n\
               void take(struct big);\n\
               void f(struct big *p) { take(*p); }\n";
    for &optimize in super::optimization_levels() {
        let prog = crate::Compiler::with_options(
            src.into(),
            Target::LinuxX64,
            crate::CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(optimize),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize,
            ..NativeOptions::default()
        };
        let obj = emit_native_with_options(&prog, Target::LinuxX64, opts).expect("emit");
        let len = elf_text(&obj).len();
        assert!(len < 160, "-O {optimize}: {len} bytes of code");
    }
}

/// Minimal ELF64 section walk returning the `.text` bytes.
fn elf_text(bytes: &[u8]) -> alloc::vec::Vec<u8> {
    let u16le = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
    let u32le = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64le = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
    let shoff = u64le(0x28);
    let shentsize = u16le(0x3A);
    let shnum = u16le(0x3C);
    let shstrndx = u16le(0x3E);
    let stroff = u64le(shoff + shstrndx * shentsize + 0x18);
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        let name_off = stroff + u32le(sh);
        let end = bytes[name_off..].iter().position(|&c| c == 0).unwrap();
        if &bytes[name_off..name_off + end] == b".text" {
            let off = u64le(sh + 0x18);
            let size = u64le(sh + 0x20);
            return bytes[off..off + size].to_vec();
        }
    }
    alloc::vec::Vec::new()
}

/// The staged brace-list template an `Inst::Mcpy` copies into a frame
/// local is 8-aligned, so that copy keeps its 8-byte transfer unit even
/// under `-mstrict-align`. A template landing 1- or 2-aligned made the
/// copy read 8 bytes from an under-aligned address.
#[cfg(badc_aarch64)]
#[test]
fn staged_aggregate_template_is_eight_aligned() {
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};

    // The odd-sized array ahead of the compound literals leaves the data
    // cursor unaligned unless the staging site realigns it.
    const SRC: &str = "typedef struct { unsigned long v; } w_t;\n\
         void take(w_t);\n\
         char msg[5] = \"abcd\";\n\
         void f(void) { take((w_t){ 0x1122334455667788UL }); }\n\
         void g(void) { take((w_t){ 0x99aabbccddeeff00UL }); }\n";
    let prog = crate::Compiler::with_options(
        SRC.to_string(),
        Target::LinuxAarch64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile staged aggregate");
    let obj = emit_native_with_options(
        &prog,
        Target::LinuxAarch64,
        NativeOptions {
            output_kind: OutputKind::Relocatable,
            strict_align: true,
            ..NativeOptions::default()
        },
    )
    .expect("emit object");
    // One `ldr x` / `str x` pair per staged copy. A narrowed copy shows
    // `ldrb` / `strb` (0x39400000 / 0x39000000) or `ldrh` / `strh`
    // (0x79400000 / 0x79000000); the fixture emits no other subword
    // access, so any is a narrowed template copy.
    let count = |want: u32| -> usize {
        elf_text(&obj)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .filter(|insn| insn & 0xFFC0_0000 == want)
            .count()
    };
    let narrow: usize = [0x3940_0000, 0x3900_0000, 0x7940_0000, 0x7900_0000]
        .into_iter()
        .map(count)
        .sum();
    assert_eq!(
        narrow, 0,
        "a staged template copy narrowed, so its data offset was under-aligned"
    );
    assert!(
        count(0xF940_0000) >= 2,
        "expected one 8-byte load per staged aggregate copy"
    );
}

/// A speculative initializer parse may stage a C99 6.5.2.5 compound
/// literal and then be rolled back. The data segment is truncated, so
/// those offsets go back to later objects; the synthetic symbol
/// anchoring the literal has to go with them. The data-object model
/// identifies an object by its start offset -- static DCE intervals,
/// the section carve, and the object symbol table all read it -- so a
/// symbol left behind claims storage another object owns.
#[test]
fn rolled_back_compound_literal_leaves_no_symbol_behind() {
    use crate::{CompileOptions, Compiler, Target};

    // The scalar's initializer folds to an integer, so the address path
    // stages the literal in the arm it does not take and then restores its
    // checkpoint; the table that follows is allocated over the reclaimed
    // bytes.
    const SRC: &str = "struct s { int a; int b; };\n\
         struct e { const char *n; const struct s *p; };\n\
         static const long delta =\n\
         1 ? 4 : (long)&((struct s){ 1, 2 }).a;\n\
         static const struct e tab[] = {\n\
         { \"a\", &(struct s){ .a = 1 } },\n\
         { \"b\", &(struct s){ .a = 2 } },\n\
         };\n\
         const struct e *get(void) { return tab; }\n\
         long get_delta(void) { return delta; }\n";
    let prog = Compiler::with_options(
        SRC.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");

    // Every defined data object starts at an offset of its own: one
    // symbol per anchor, and no compound literal on top of a named
    // object's storage.
    let defined: alloc::vec::Vec<(i64, &str)> = prog
        .symbols
        .iter()
        .filter(|s| {
            s.class == crate::c5::token::Token::Glo as i64
                && s.defined_here
                && !s.is_alias
                && !s.is_thread_local
                && (0..prog.data.len() as i64).contains(&s.val)
        })
        .map(|s| (s.val, s.name.as_str()))
        .collect();
    let mut anchors: alloc::vec::Vec<i64> = defined.iter().map(|&(v, _)| v).collect();
    anchors.sort_unstable();
    anchors.dedup();
    assert_eq!(
        anchors.len(),
        defined.len(),
        "two data objects anchor one offset: {defined:?}"
    );
    assert!(
        prog.symbols
            .iter()
            .filter(|s| s.is_compound_literal)
            .all(|s| (0..prog.data.len() as i64).contains(&s.val)),
        "a compound-literal symbol anchors reclaimed storage"
    );
    // Every pointer member of the table keeps its relocation: two
    // strings and two literal addresses.
    let tab = prog
        .symbols
        .iter()
        .find(|s| s.name == "tab")
        .expect("tab defined");
    let slots = prog
        .data_relocs
        .iter()
        .filter(|r| {
            let off = r.data_offset as i64;
            off >= tab.val && off < tab.val + 32
        })
        .count();
    assert_eq!(slots, 4, "a table pointer slot lost its relocation");
}

/// C99 6.5.2.5p3: a compound literal is an unnamed object with storage of
/// its own. An empty element list (`(T[]){ }`, accepted as an extension)
/// still needs a slot -- without one its symbol anchors the next
/// definition's start, and the data-object model identifies an object by
/// that start.
#[test]
fn empty_array_compound_literal_owns_its_storage() {
    use crate::{CompileOptions, Compiler, Target};

    const SRC: &str = "struct list { const int *p; unsigned char n; };\n\
         struct desc { const struct list *l; int v; };\n\
         static const struct list empty = { .p = (const int[]){ }, .n = 0 };\n\
         static const struct desc table[] = { { &empty, 1 } };\n\
         const struct desc *get(void) { return table; }\n";
    let prog = Compiler::with_options(
        SRC.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");

    let anchor = |name: &str| -> i64 {
        prog.symbols
            .iter()
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("{name} defined"))
            .val
    };
    let literal = prog
        .symbols
        .iter()
        .find(|s| s.is_compound_literal)
        .expect("compound literal symbol")
        .val;
    for named in ["empty", "table"] {
        assert_ne!(
            literal,
            anchor(named),
            "the empty array literal shares `{named}`'s storage"
        );
    }
}

/// Every function's name is looked for in the inline-asm templates, to
/// decide which bodies escape the call graph. The search reads the
/// distinct identifier runs rather than the templates themselves, which
/// is the same test over far fewer bytes.
///
/// Both sizes below are measured in bytes read, against the bytes a
/// rescan of every template per name would read, so the bound holds
/// whatever the machine is doing. The search is still names x haystack
/// bytes -- the runs shrink the haystack by a constant, they do not
/// change the shape -- so the ratio, not its growth, is what is bounded,
/// and it is checked at both sizes to catch a narrowing that decays as
/// the unit grows.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn escape_analysis_reads_identifier_runs_not_whole_templates() {
    use crate::{
        CompileOptions, Compiler, NativeOptions, OutputKind, Target, emit_native_with_options,
    };
    fn unit(n: usize) -> alloc::string::String {
        let mut s = alloc::string::String::new();
        for i in 0..n {
            s.push_str(&alloc::format!(
                "static int h{i}(int a) {{ return a + {i}; }}\n\
                 static int u{i}(int a) {{\n\
                   int r;\n\
                   __asm__ volatile (\"nop /* pad{i} aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa \
                    bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb cccccccccccccccccccccccccccccccc */\"\n\
                     : \"=r\"(r) : : \"memory\");\n\
                   return r + h{i}(a);\n\
                 }}\n"
            ));
        }
        s.push_str("int main(void) { int t = 0;\n");
        for i in 0..n {
            s.push_str(&alloc::format!("t += u{i}(1);\n"));
        }
        s.push_str("return t; }\n");
        s
    }
    let once = |src: &str| -> (u64, u64) {
        let program = Compiler::with_options(
            src.to_string(),
            Target::LinuxX64,
            CompileOptions::default().with_optimize(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize: true,
            ..NativeOptions::default()
        };
        crate::badc_codegen::ssa::thread_state::count(|w| w.asm_name_search = (0, 0));
        emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
        crate::badc_codegen::ssa::thread_state::work().asm_name_search
    };
    for n in [150usize, 600] {
        let (read, rescan) = once(&unit(n));
        assert!(read > 0, "n={n}: the asm-name search did not run");
        assert!(
            read * 8 <= rescan,
            "n={n}: the search read {read} bytes against the {rescan} a \
             per-name template rescan would read, under the 8x narrowing \
             the identifier runs give",
        );
    }
}

/// A unit that uses a library builtin and has the library name declared
/// compiles in one front-end pass with nothing recovered.
#[test]
fn library_builtins_need_no_auto_include_retry() {
    use crate::{CompileOptions, Compiler, Target};
    let src = "
        int memcmp(const void *a, const void *b, unsigned long n);
        int strcmp(const char *a, const char *b);
        int probe(const void *a, const void *b, unsigned long n)
        {
            return __builtin_memcmp(a, b, n) + __builtin_strcmp(a, b);
        }
        int main(void) { return 0; }
    ";
    let prog = Compiler::with_options(src.into(), Target::LinuxX64, CompileOptions::default())
        .compile()
        .expect("the builtins resolve without a retry");
    assert!(
        prog.auto_includes.is_empty(),
        "no retry should be needed, got {:?}",
        prog.auto_includes
    );
}

/// Each `__builtin_` library function has its prototype with no
/// declaration in scope. Where no header can be auto-included -- under
/// `-nostdinc`, `-ffreestanding` and for preprocessed input -- the unit
/// compiles with no note; the absolute values and the functions a header
/// binds to an instruction leave no reference, and the rest call the
/// library function. `cli_fixture_smoke` links and runs it.
#[cfg(feature = "linker")]
#[test]
fn builtin_library_functions_need_no_declaration() {
    use crate::{CompileOptions, Compiler, NativeOptions, NativeSymSection, OutputKind};
    let src = super::load_fixture("builtin_library_functions_need_no_declaration.c");
    const INLINE: &[&str] = &[
        "abs", "labs", "llabs", "imaxabs", "fabs", "fabsf", "fabsl", "sqrt", "floor",
    ];
    const CALLED: &[&str] = &[
        "memset",
        "memcpy",
        "memmove",
        "strlen",
        "strcmp",
        "strncmp",
        "memcmp",
        "strchr",
        "vsnprintf",
        "malloc",
        "free",
    ];
    for target in super::native_targets() {
        let base = CompileOptions::default;
        let nostdinc = base().with_nostdinc(true);
        let text = Compiler::preprocess(src.clone(), target, nostdinc.clone()).expect("-E");
        for (mode, text, opts) in [
            ("-nostdinc", &src, nostdinc),
            (
                "-ffreestanding",
                &src,
                base().with_no_builtin(true).with_freestanding(true),
            ),
            (".i", &text, base().with_preprocessed(true)),
        ] {
            for &optimize in super::optimization_levels() {
                let what = alloc::format!("{target:?} {mode} optimize={optimize}");
                let program = Compiler::with_options(text.clone(), target, opts.clone())
                    .compile()
                    .unwrap_or_else(|e| panic!("{what}: {e}"));
                assert!(program.notes.is_empty(), "{what}: {:?}", program.notes);
                let reloc = NativeOptions {
                    optimize,
                    output_kind: OutputKind::Relocatable,
                    ..NativeOptions::default()
                };
                let object = crate::emit_native_with_options(&program, target, reloc)
                    .unwrap_or_else(|e| panic!("{what}: {e}"));
                let object = crate::parse_native_object(&object).expect("object");
                let undefined: alloc::vec::Vec<&str> = (object.symbols.iter())
                    .filter(|s| s.section == NativeSymSection::Undef)
                    .map(|s| s.name.as_str())
                    .collect();
                for name in INLINE {
                    assert!(!undefined.contains(name), "{what}: {name} is called");
                }
                for name in CALLED {
                    assert!(undefined.contains(name), "{what}: {name} is not called");
                }
            }
        }
    }
}

/// A freestanding unit that defines a library function after calling its
/// builtin calls its own definition: the object holds the one symbol, defined.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn a_builtin_calls_the_units_later_definition() {
    use crate::{CompileOptions, Compiler, NativeOptions, NativeSymSection, OutputKind, Target};
    const SRC: &str = "typedef __SIZE_TYPE__ size_t;\n\
        size_t g(const char *s) { return __builtin_strlen(s); }\n\
        void *h(void *d, const void *s, size_t n) { return __builtin_memcpy(d, s, n); }\n\
        size_t strlen(const char *s) { size_t n = 0; while (s[n]) n++; return n; }\n\
        void *memcpy(void *d, const void *s, size_t n) {\n\
            char *p = d; const char *q = s; while (n--) *p++ = *q++; return d; }\n";
    for target in [Target::LinuxX64, Target::WindowsX64, Target::MacOSAarch64] {
        let opts = CompileOptions::default()
            .with_no_builtin(true)
            .with_no_entry_point(true);
        let program = Compiler::with_options(SRC.to_string(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let reloc = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::default()
        };
        let object = crate::emit_native_with_options(&program, target, reloc).expect("emit");
        let object = crate::parse_native_object(&object).expect("object");
        for name in ["strlen", "memcpy"] {
            let entries: alloc::vec::Vec<_> = (object.symbols.iter())
                .filter(|s| s.name == name)
                .map(|s| s.section == NativeSymSection::Undef)
                .collect();
            assert_eq!(entries, [false], "{target:?} {name}");
        }
    }
}

/// Each basic `<arm_neon.h>` floating form is the AArch64 instruction gcc 16
/// emits for it, in the caller at every optimization level, since the
/// intrinsics are always inlined; the load and the store at -O. The masks
/// clear the register fields.
#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn arm_neon_float_intrinsics_are_their_instructions() {
    const SRC: &str = "#include <arm_neon.h>\n\
        float32x4_t add(float32x4_t a, float32x4_t b) { return vaddq_f32(a, b); }\n\
        float32x2_t add2(float32x2_t a, float32x2_t b) { return vadd_f32(a, b); }\n\
        float64x2_t mul(float64x2_t a, float64x2_t b) { return vmulq_f64(a, b); }\n\
        float64x1_t add1(float64x1_t a, float64x1_t b) { return vadd_f64(a, b); }\n\
        float32x4_t fma4(float32x4_t a, float32x4_t b, float32x4_t c) { return vfmaq_f32(a, b, c); }\n\
        uint32x4_t eq(float32x4_t a, float32x4_t b) { return vceqq_f32(a, b); }\n\
        uint32x4_t lt(float32x4_t a, float32x4_t b) { return vcltq_f32(a, b); }\n\
        int32x4_t cvt(float32x4_t a) { return vcvtq_s32_f32(a); }\n\
        float32x4_t cvtf(uint32x4_t a) { return vcvtq_f32_u32(a); }\n\
        float64x2_t wide(float32x2_t a) { return vcvt_f64_f32(a); }\n\
        float32x4_t ld(const float *p) { return vld1q_f32(p); }\n\
        void st(float *p, float32x4_t v) { vst1q_f32(p, v); }\n\
        float32x4_t sel(uint32x4_t m, float32x4_t a, float32x4_t b) { return vbslq_f32(m, a, b); }\n";
    const THREE: u32 = 0xFFE0_FC00;
    const TWO: u32 = 0xFFFF_FC00;
    for &optimize in super::optimization_levels() {
        for (caller, intrinsic, mask, want, insn) in [
            ("add", "vaddq_f32", THREE, 0x4E20_D400u32, "fadd .4s"),
            ("add2", "vadd_f32", THREE, 0x0E20_D400, "fadd .2s"),
            ("mul", "vmulq_f64", THREE, 0x6E60_DC00, "fmul .2d"),
            ("add1", "vadd_f64", THREE, 0x1E60_2800, "fadd d"),
            ("fma4", "vfmaq_f32", THREE, 0x4E20_CC00, "fmla .4s"),
            ("eq", "vceqq_f32", THREE, 0x4E20_E400, "fcmeq .4s"),
            ("lt", "vcltq_f32", THREE, 0x6EA0_E400, "fcmgt .4s"),
            ("cvt", "vcvtq_s32_f32", TWO, 0x4EA1_B800, "fcvtzs .4s"),
            ("cvtf", "vcvtq_f32_u32", TWO, 0x6E21_D800, "ucvtf .4s"),
            ("wide", "vcvt_f64_f32", TWO, 0x0E61_7800, "fcvtl .2d, .2s"),
            ("ld", "vld1q_f32", 0xFFC0_0000, 0x3DC0_0000, "ldr q"),
            ("st", "vst1q_f32", 0xFFC0_0000, 0x3D80_0000, "str q"),
            ("sel", "vbslq_f32", THREE, 0x6E60_1C00, "bsl .16b"),
        ] {
            // At -O0 a load or store is the 16-byte copy its `memcpy` is.
            if !optimize && matches!(caller, "ld" | "st") {
                continue;
            }
            let words = super::perf_codegen::a64_at(SRC, caller, optimize);
            assert!(
                words.iter().any(|w| w & mask == want),
                "{caller} ({intrinsic}) optimize={optimize}: no {insn} in {words:08x?}"
            );
        }
    }
}

/// C99 7.12.14's comparison builtins lower to the quiet compares:
/// `ucomisd` / `ucomiss` on x86-64 and `fcmp` on AArch64, never the
/// signaling `comis*` or `fcmpe`, at -O0 and -O.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn c99_comparison_builtins_compare_quietly() {
    use crate::{Compiler, NativeOptions, Target};
    let src = "int gt(double a, double b) { return __builtin_isgreater(a, b); }\n\
        int ge(double a, double b) { return __builtin_isgreaterequal(a, b); }\n\
        int lt(double a, double b) { return __builtin_isless(a, b); }\n\
        int le(double a, double b) { return __builtin_islessequal(a, b); }\n\
        int lg(double a, double b) { return __builtin_islessgreater(a, b); }\n\
        int un(double a, double b) { return __builtin_isunordered(a, b); }\n\
        int gtf(float a, float b) { return __builtin_isgreater(a, b); }\n\
        int main(void) { return 0; }\n";
    let word = |w: &[u8]| u32::from_le_bytes([w[0], w[1], w[2], w[3]]);
    for target in [
        Target::LinuxX64,
        Target::WindowsX64,
        Target::LinuxAarch64,
        Target::WindowsAarch64,
    ] {
        for &optimize in super::optimization_levels() {
            let program = Compiler::with_target(src.to_string(), target)
                .compile()
                .unwrap_or_else(|e| panic!("{target:?}: {e}"));
            let opts = NativeOptions {
                optimize,
                ..NativeOptions::default()
            };
            let bytes =
                crate::badc_backend::object::emit_native_single_tu_for_test(&program, target, opts)
                    .expect("emit_native");
            let what = alloc::format!("{target:?} optimize={optimize}");
            if target.is_x86_64() {
                // ucomisd 66 0f 2e, ucomiss 0f 2e; comisd 66 0f 2f, comiss 0f 2f.
                assert!(
                    bytes.windows(3).any(|w| w == [0x66, 0x0f, 0x2e]),
                    "{what}: ucomisd"
                );
                assert!(
                    bytes
                        .windows(3)
                        .any(|w| w[0] != 0x66 && w[1..] == [0x0f, 0x2e]),
                    "{what}: ucomiss"
                );
                assert!(
                    !bytes.windows(2).any(|w| w == [0x0f, 0x2f]),
                    "{what}: comis*"
                );
            } else {
                // FCMP (register) is 0x1e202000 | ftype << 22, FCMPE sets bit 4.
                let compare = |w: u32| w & 0xff20_fc0f == 0x1e20_2000;
                assert!(
                    bytes
                        .windows(4)
                        .any(|w| compare(word(w)) && word(w) & 0x10 == 0),
                    "{what}: fcmp"
                );
                assert!(
                    !bytes
                        .windows(4)
                        .any(|w| compare(word(w)) && word(w) & 0x10 != 0),
                    "{what}: fcmpe"
                );
            }
        }
    }
}

/// The absolute-value builtins fold in a constant expression alongside
/// the other library builtins.
#[test]
fn absolute_value_builtins_fold_alongside_the_library_builtins() {
    use crate::{CompileOptions, Compiler, Target};
    let src = "
        int memcmp(const void *a, const void *b, unsigned long n);
        static const int ai = __builtin_abs(-6);
        enum { EA = __builtin_labs(-3L) };
        static int arr[__builtin_llabs(-4LL)];
        int probe(const void *a, const void *b) { return __builtin_memcmp(a, b, 2); }
        int main(void) { return ai + EA + (int) (sizeof(arr) / sizeof(arr[0])); }
    ";
    Compiler::with_options(src.into(), Target::LinuxX64, CompileOptions::default())
        .compile()
        .expect("the absolute-value builtins still fold");
}

/// A driver `-include` file may hold a translation unit's body rather than
/// declarations; the builtins are visible to it as to the main source,
/// since they are visible before any input is read.
#[test]
#[cfg(feature = "linker")]
fn builtins_are_visible_to_a_forced_include_body() {
    use crate::{CompileOptions, Compiler, Target};
    let dir = std::env::temp_dir().join(format!("badc-force-include-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let body = dir.join("forced_body.c");
    std::fs::write(
        &body,
        "unsigned long forced_probe(const unsigned long *p)\n\
         {\n\
         \tunsigned long v;\n\
         \t__builtin_memcpy(&v, p, sizeof(v));\n\
         \treturn v;\n\
         }\n",
    )
    .expect("write forced body");
    let opts = CompileOptions::default()
        .with_include_paths(alloc::vec![dir.display().to_string()])
        .with_force_includes(alloc::vec!["forced_body.c".to_string()]);
    let prog = Compiler::with_options(
        "int main(void) { return 42; }".to_string(),
        Target::LinuxX64,
        opts,
    )
    .compile();
    std::fs::remove_file(&body).ok();
    std::fs::remove_dir(&dir).ok();
    prog.expect("the builtins are visible to a forced-include body");
}

#[cfg(badc_x86_64)]
#[test]
#[cfg(feature = "linker")]
fn auto_include_retry_emits_what_the_force_include_would() {
    // A call to a library function with no declaration in scope is
    // invalid (C17 6.5.1p2). The driver recovers by re-running the compile
    // with the declaring header force-included, so the retry's object
    // must equal the one a caller gets by naming that header up front.
    use crate::{
        CompileOptions, Compiler, NativeOptions, OutputKind, Target, emit_native_with_options,
    };
    let src = "
        int probe(const void *a, const void *b, unsigned long n)
        {
            return __builtin_memcmp(a, b, n);
        }
        int main(void)
        {
            char x[2];
            x[0] = 1;
            x[1] = 2;
            return probe(x, x, 2);
        }
    ";
    let target = Target::LinuxX64;
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };

    let retried = Compiler::with_options(src.to_string(), target, CompileOptions::default())
        .compile()
        .expect("auto-include retry recovers the undeclared builtin");
    // `__builtin_memcmp` is supplied by the compiler, so what the retry
    // recovers is the library name the builtin binds to.
    assert!(
        retried.auto_includes.iter().any(|a| a.name == "memcmp"),
        "expected the retry to record the recovered name, got {:?}",
        retried.auto_includes
    );

    let headers: Vec<String> = (retried.auto_includes.iter())
        .map(|a| a.header.clone())
        .collect();
    let forced = CompileOptions::default().with_force_includes(headers);
    let direct = Compiler::with_options(src.to_string(), target, forced)
        .compile()
        .expect("the same unit compiles with the header named up front");
    assert!(direct.auto_includes.is_empty(), "no retry was needed");

    let a = emit_native_with_options(&retried, target, opts.clone()).expect("emit retried object");
    let b = emit_native_with_options(&direct, target, opts).expect("emit direct object");
    assert_eq!(
        a, b,
        "the retry's object differs from the force-included one"
    );
}

/// Full source-pass count of `f`'s compile, from the preprocessor's
/// per-thread hook. A reused pass re-runs only the preamble and does
/// not count.
#[cfg(feature = "linker")]
fn counting_source_passes<T>(f: impl FnOnce() -> T) -> (T, usize) {
    use crate::c5::preprocessor::FULL_SOURCE_PASSES;
    let before = FULL_SOURCE_PASSES.with(|c| c.get());
    let value = f();
    (value, FULL_SOURCE_PASSES.with(|c| c.get()) - before)
}

#[cfg(badc_x86_64)]
#[test]
#[cfg(feature = "linker")]
fn auto_include_retry_reuses_the_first_preprocessor_pass() {
    // Nothing this unit observed overlaps what <string.h> installs, so
    // the retry must reuse the recorded first pass (one full source
    // pass, not two) and still emit exactly what naming the header up
    // front emits.
    use crate::{
        CompileOptions, Compiler, NativeOptions, OutputKind, Target, emit_native_with_options,
    };
    let src = "
        int probe(const void *a, const void *b, unsigned long n)
        {
            return memcmp(a, b, n);
        }
        int main(void)
        {
            char x[2];
            x[0] = 1;
            x[1] = 2;
            return probe(x, x, 2);
        }
    ";
    let target = Target::LinuxX64;
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };

    let (retried, passes) = counting_source_passes(|| {
        Compiler::with_options(src.to_string(), target, CompileOptions::default())
            .compile()
            .expect("auto-include retry recovers the undeclared call")
    });
    assert!(
        retried.auto_includes.iter().any(|a| a.name == "memcmp"),
        "expected a retry, got {:?}",
        retried.auto_includes
    );
    assert_eq!(passes, 1, "the retry re-preprocessed instead of reusing");

    let forced = CompileOptions::default().with_force_includes(vec!["string.h".to_string()]);
    let (direct, direct_passes) = counting_source_passes(|| {
        Compiler::with_options(src.to_string(), target, forced)
            .compile()
            .expect("the same unit compiles with the header named up front")
    });
    assert_eq!(direct_passes, 1);

    let a = emit_native_with_options(&retried, target, opts.clone()).expect("emit retried object");
    let b = emit_native_with_options(&direct, target, opts).expect("emit direct object");
    assert_eq!(a, b, "the reused pass changed the emitted object");
    // Same diagnostics too, below the retry's own info line.
    assert_eq!(retried.warnings, direct.warnings);
    let notes = &retried.notes[retried.notes.len() - direct.notes.len()..];
    assert_eq!(notes, &direct.notes[..]);
}

#[cfg(badc_x86_64)]
#[test]
#[cfg(feature = "linker")]
fn auto_include_retry_falls_back_when_the_header_touches_observed_names() {
    // The unit tested `NULL` before the retry adds <string.h>, which
    // defines it: the recorded pass is not reusable, so the retry must
    // re-preprocess from source -- and still match the up-front
    // force-include compile.
    use crate::{
        CompileOptions, Compiler, NativeOptions, OutputKind, Target, emit_native_with_options,
    };
    let src = "
        #ifndef NULL
        #define NULL 0
        #endif
        int probe(const void *a, const void *b, unsigned long n)
        {
            return memcmp(a, b, n) == NULL;
        }
        int main(void)
        {
            return probe(\"x\", \"x\", 1);
        }
    ";
    let target = Target::LinuxX64;
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };

    let (retried, passes) = counting_source_passes(|| {
        Compiler::with_options(src.to_string(), target, CompileOptions::default())
            .compile()
            .expect("auto-include retry recovers the undeclared call")
    });
    assert!(retried.auto_includes.iter().any(|a| a.name == "memcmp"));
    assert_eq!(
        passes, 2,
        "an observed-name collision must fall back to a full pass"
    );

    let forced = CompileOptions::default().with_force_includes(vec!["string.h".to_string()]);
    let direct = Compiler::with_options(src.to_string(), target, forced)
        .compile()
        .expect("the same unit compiles with the header named up front");
    let a = emit_native_with_options(&retried, target, opts.clone()).expect("emit retried object");
    let b = emit_native_with_options(&direct, target, opts).expect("emit direct object");
    assert_eq!(a, b, "the fallback path changed the emitted object");
}

/// `.text`'s `sh_addralign` and every `STT_FUNC` symbol's
/// `(name, st_value, st_size)` from a relocatable ELF64 object.
#[cfg(feature = "linker")]
fn elf_text_align_and_funcs(bytes: &[u8]) -> (u64, alloc::vec::Vec<(String, u64, u64)>) {
    let u16le = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
    let u32le = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64le = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
    let name_at = |base: usize, off: usize| {
        let s = base + off;
        let n = bytes[s..].iter().position(|&c| c == 0).unwrap();
        String::from_utf8_lossy(&bytes[s..s + n]).into_owned()
    };
    let (shoff, shentsize, shnum, shstrndx) = (u64le(0x28), u16le(0x3A), u16le(0x3C), u16le(0x3E));
    let sh = |i: usize| shoff + i * shentsize;
    let shstr = u64le(sh(shstrndx) + 0x18);
    let mut text_align = 0u64;
    let mut funcs = alloc::vec::Vec::new();
    for i in 0..shnum {
        match name_at(shstr, u32le(sh(i))).as_str() {
            ".text" => text_align = u64le(sh(i) + 0x30) as u64,
            // SHT_SYMTAB: sh_link names the string table.
            _ if u32le(sh(i) + 4) == 2 => {
                let (off, size) = (u64le(sh(i) + 0x18), u64le(sh(i) + 0x20));
                let str_base = u64le(sh(u32le(sh(i) + 0x28)) + 0x18);
                for e in (off..off + size).step_by(24) {
                    // st_info low nibble 2 is STT_FUNC.
                    if bytes[e + 4] & 0xf == 2 {
                        funcs.push((
                            name_at(str_base, u32le(e)),
                            u64le(e + 8) as u64,
                            u64le(e + 16) as u64,
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    (text_align, funcs)
}

#[test]
#[cfg(feature = "linker")]
fn min_function_alignment_places_entries_without_growing_symbol_sizes() {
    // `-fmin-function-alignment=N` starts every function at a multiple of
    // N and raises `.text`'s own alignment to match, so the placement
    // holds once the section is placed. The fill belongs to no function:
    // each `st_size` stays the size the packed object gave it.
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "int one(int x) { return x + 1; }\n\
                       int two(int x) { return x + 2; }\n\
                       int three(int x) { return x + 3; }\n";
    for &target in super::ELF_TARGETS {
        let prog = Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile: {e}"));
        let base = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::default()
        };
        let packed = emit_native_with_options(&prog, target, base.clone()).expect("emit packed");
        let aligned = emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                min_function_alignment: 32,
                ..base
            },
        )
        .expect("emit aligned");

        let (_, packed_funcs) = elf_text_align_and_funcs(&packed);
        let (align, aligned_funcs) = elf_text_align_and_funcs(&aligned);
        assert_eq!(align, 32, "{target:?}: .text must claim the alignment");
        assert!(
            packed_funcs.iter().any(|&(_, v, _)| v % 32 != 0),
            "{target:?}: the packed object must not already be aligned: {packed_funcs:?}"
        );
        for (name, value, size) in &aligned_funcs {
            assert_eq!(value % 32, 0, "{target:?}: `{name}` at {value:#x}");
            let (_, _, packed_size) = packed_funcs
                .iter()
                .find(|(n, _, _)| n == name)
                .unwrap_or_else(|| panic!("{target:?}: `{name}` missing from the packed object"));
            assert_eq!(
                size, packed_size,
                "{target:?}: `{name}` size grew by the fill"
            );
        }
    }
}

#[cfg(badc_x86_64)]
#[test]
#[cfg(feature = "linker")]
fn no_builtin_stops_the_library_name_folds_but_not_the_builtin_spellings() {
    // gcc's `-fno-builtin` bars the library spelling from folding and
    // leaves the `__builtin_` one alone. `-fno-builtin-<name>` does the
    // same for one name. A declined fold leaves a call, so the object
    // names the function.
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    const SRC: &str = "unsigned long strlen(const char *s);\n\
                       int strcmp(const char *a, const char *b);\n\
                       unsigned long n(void) { return strlen(\"hello\"); }\n\
                       int c(void) { return strcmp(\"a\", \"b\"); }\n\
                       unsigned long b(void) { return __builtin_strlen(\"hello\"); }\n\
                       _Static_assert(__builtin_strlen(\"hello\") == 5,\n\
                                      \"the __builtin_ spelling keeps folding\");\n";
    let target = Target::LinuxX64;
    let base = || CompileOptions::default().with_no_entry_point(true);
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::default()
    };
    let undefined = |co: CompileOptions| -> alloc::vec::Vec<String> {
        let prog = Compiler::with_options(SRC.to_string(), target, co)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"));
        let bytes = crate::emit_native_with_options(&prog, target, opts.clone()).expect("emit");
        elf_undefined_names(&bytes)
    };

    let folded = undefined(base());
    assert!(
        !folded.iter().any(|n| n == "strlen" || n == "strcmp"),
        "both names fold by default, so neither reaches the object: {folded:?}"
    );

    let opaque = undefined(base().with_no_builtin(true));
    assert!(
        opaque.iter().any(|n| n == "strlen") && opaque.iter().any(|n| n == "strcmp"),
        "-fno-builtin must leave both as calls: {opaque:?}"
    );

    let one = undefined(base().with_no_builtin_fns(alloc::vec!["strcmp".to_string()]));
    assert!(
        one.iter().any(|n| n == "strcmp") && !one.iter().any(|n| n == "strlen"),
        "-fno-builtin-strcmp must bar only that name: {one:?}"
    );

    // The same for a `#pragma intrinsic` name: the instruction badc has
    // for it is a substitution either flag withdraws, the per-name one for
    // that name alone.
    const SQRT: &str = "#pragma intrinsic(sqrt)\n#pragma intrinsic(fabs)\n\
                        double sqrt(double x);\ndouble fabs(double x);\n\
                        double f(double x) { return sqrt(x) + fabs(x); }\n";
    let intrinsic = |co: CompileOptions| -> alloc::vec::Vec<String> {
        let prog = Compiler::with_options(SQRT.to_string(), target, co)
            .compile()
            .unwrap_or_else(|e| panic!("compile sqrt: {e}"));
        elf_undefined_names(
            &crate::emit_native_with_options(&prog, target, opts.clone()).expect("emit"),
        )
    };
    assert!(
        !intrinsic(base()).iter().any(|n| n == "sqrt"),
        "sqrt lowers to the instruction by default"
    );
    assert!(
        intrinsic(base().with_no_builtin(true))
            .iter()
            .any(|n| n == "sqrt"),
        "-fno-builtin must leave sqrt as a call"
    );
    let one = intrinsic(base().with_no_builtin_fns(alloc::vec!["sqrt".to_string()]));
    assert!(
        one.iter().any(|n| n == "sqrt") && !one.iter().any(|n| n == "fabs"),
        "-fno-builtin-sqrt must leave sqrt alone as a call: {one:?}"
    );
}

/// C17 7.1.4p1 lets instructions take the place of a library call. The
/// sizes here are constants only once the calls are inlined.
#[test]
#[cfg(feature = "linker")]
fn copies_whose_sizes_inlining_makes_constant_are_no_calls() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    const SRC: &str = "typedef __SIZE_TYPE__ size_t;\n\
         void *memcpy(void *, const void *, size_t);\n\
         void *memmove(void *, const void *, size_t);\n\
         void *memset(void *, int, size_t);\n\
         static void copy(void *d, const void *s, size_t n) { memcpy(d, s, n); }\n\
         static void shift(void *d, const void *s, size_t n) { memmove(d, s, n); }\n\
         static void fill(void *d, size_t n) { memset(d, 7, n); }\n\
         void f(char *d, const char *s) { copy(d, s, 4); shift(d + 1, d, 12); fill(d, 3); }\n";
    const NAMES: [&str; 3] = ["memcpy", "memmove", "memset"];
    let base = || {
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true)
    };
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        optimize: true,
        ..NativeOptions::default()
    };
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let calls = |co: CompileOptions| -> alloc::vec::Vec<&str> {
            let prog = Compiler::with_options(SRC.to_string(), target, co)
                .compile()
                .unwrap_or_else(|e| panic!("compile: {e}"));
            let bytes = crate::emit_native_with_options(&prog, target, opts.clone()).expect("emit");
            let undefined = elf_undefined_names(&bytes);
            let is_called = |name: &&str| undefined.iter().any(|u| u == name);
            NAMES.into_iter().filter(is_called).collect()
        };
        assert_eq!(calls(base()), [""; 0], "{target:?}");
        assert_eq!(calls(base().with_no_builtin(true)), NAMES, "{target:?}");
        let one = base().with_no_builtin_fns(alloc::vec!["memmove".to_string()]);
        assert_eq!(calls(one), ["memmove"], "{target:?}");
    }
}

/// The header operations no library defines stay inline under
/// `-fno-builtin` and `-ffreestanding` on every target: the C11 7.17
/// generic functions, `alloca`, and the frame a Windows `setjmp` records.
/// A hosted POSIX unit calling `alloca` without its header gets the header
/// from the auto-include recovery.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
#[cfg(feature = "linker")]
fn no_builtin_keeps_the_header_operations_no_library_defines() {
    use crate::{CompileOptions, Compiler, NativeOptions, NativeSymSection, OutputKind, Target};
    const SRC: &str = "#include <stdatomic.h>\n#include <setjmp.h>\n#include <malloc.h>\n\
        atomic_int x;\n\
        atomic_flag fl;\n\
        jmp_buf jb;\n\
        int f(void) { atomic_store(&x, 1); int e = 1; atomic_compare_exchange_strong(&x, &e, 2);\n\
          atomic_compare_exchange_weak(&x, &e, 2); atomic_flag_clear(&fl);\n\
          return atomic_load(&x) + atomic_fetch_add(&x, 1) + atomic_fetch_sub(&x, 1)\n\
            + atomic_fetch_and(&x, 1) + atomic_fetch_or(&x, 1) + atomic_fetch_xor(&x, 1)\n\
            + atomic_exchange(&x, 3) + atomic_flag_test_and_set(&fl); }\n\
        int g(int n) { char *p = alloca(n); p[0] = 1; return p[0]; }\n\
        int h(void) { if (setjmp(jb)) return 1; longjmp(jb, 1); }\n";
    const BARE: &str = "int g(int n) { char *p = alloca(n); p[0] = 1; return p[0]; }\n";
    for target in Target::NATIVE {
        let src = match target.is_windows() {
            true => SRC.to_string(),
            false => SRC.replace("<malloc.h>", "<alloca.h>"),
        };
        let hosted = CompileOptions::default().with_no_entry_point(true);
        let base = || hosted.clone().with_no_builtin(true);
        let mut cases = alloc::vec![
            ("-fno-builtin", src.clone(), base()),
            ("-ffreestanding", src, base().with_freestanding(true)),
        ];
        if !target.is_windows() {
            cases.push(("hosted, no header", BARE.to_string(), hosted.clone()));
        }
        for (mode, src, opts) in cases {
            let program = Compiler::with_options(src, target, opts)
                .compile()
                .unwrap_or_else(|e| panic!("{target:?} {mode}: {e}"));
            let reloc = NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::default()
            };
            let object = crate::emit_native_with_options(&program, target, reloc).expect("emit");
            let object = crate::parse_native_object(&object).expect("object");
            let leaked: alloc::vec::Vec<&str> = (object.symbols.iter())
                .filter(|s| s.section == NativeSymSection::Undef)
                .map(|s| s.name.trim_start_matches('_'))
                .filter(|n| n.starts_with("atomic_") || n.starts_with("c5_") || *n == "alloca")
                .collect();
            assert!(leaked.is_empty(), "{target:?} {mode}: {leaked:?}");
        }
    }
}

#[cfg(badc_x86_64)]
#[test]
#[cfg(feature = "linker")]
fn an_x87_long_double_object_names_only_routines_libgcc_defines() {
    // libgcc on x86-64 has no XF arithmetic, comparison or conversion from
    // a 64-bit or narrower type; gcc emits x87 instructions for them, and a
    // call of the compiler-rt routine expands to the same.
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    const SRC: &str = "long double f(long double a, long double b, double d, float s,\n\
                       long long i, unsigned long long u, __int128 t) {\n\
                       long double r = (a + b) * (a - b) / d + s + i + u + t;\n\
                       return (a < b) + (a <= b) + (a > b) + (a >= b) + (a == b) +\n\
                       (a != b) + __builtin_isunordered(a, b) + (float)r + (double)r +\n\
                       (long long)r + (unsigned long long)r + (__int128)r;\n}\n";
    let target = Target::LinuxX64;
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::default()
    };
    for optimize in [false, true] {
        let co = CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(optimize);
        let prog = Compiler::with_options(SRC.to_string(), target, co)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"));
        let bytes = crate::emit_native_with_options(&prog, target, opts.clone()).expect("emit");
        let mut undefined = elf_undefined_names(&bytes);
        undefined.sort();
        assert_eq!(
            undefined,
            ["__fixxfti", "__floattixf"],
            "optimize {optimize}"
        );
    }
}

/// Names of the `SHT_SYMTAB` entries with `st_shndx == SHN_UNDEF`.
#[cfg(feature = "linker")]
fn elf_undefined_names(bytes: &[u8]) -> alloc::vec::Vec<String> {
    let u16le = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
    let u32le = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64le = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
    let (shoff, shentsize, shnum) = (u64le(0x28), u16le(0x3A), u16le(0x3C));
    let sh = |i: usize| shoff + i * shentsize;
    let mut out = alloc::vec::Vec::new();
    for i in 0..shnum {
        if u32le(sh(i) + 4) != 2 {
            continue;
        }
        let (off, size) = (u64le(sh(i) + 0x18), u64le(sh(i) + 0x20));
        let strs = u64le(sh(u32le(sh(i) + 0x28)) + 0x18);
        for e in (off..off + size).step_by(24) {
            if u16le(e + 6) == 0 && u32le(e) != 0 {
                let s = strs + u32le(e);
                let n = bytes[s..].iter().position(|&c| c == 0).unwrap();
                out.push(String::from_utf8_lossy(&bytes[s..s + n]).into_owned());
            }
        }
    }
    out
}

#[test]
fn a_freestanding_unit_takes_the_isdigit_builtin_it_probes() {
    // `__builtin_isdigit` stands in for `isdigit` when `__has_builtin`
    // reports it, in a unit with no library headers, so it folds from its
    // operand.
    use crate::{CompileOptions, Compiler, Target};
    let src = "#if __has_builtin(__builtin_isdigit)\n\
               #define isdigit(c) __builtin_isdigit(c)\n\
               #endif\n\
               int digits(const char *s) { int n = 0; while (isdigit(*s++)) n++; return n; }\n";
    let opts = CompileOptions::default()
        .with_no_entry_point(true)
        .with_nostdinc(true);
    Compiler::with_options(src.to_string(), Target::LinuxAarch64, opts)
        .compile()
        .expect("__builtin_isdigit needs no library function");
}

/// Outside strict ISO C mode gcc handles `alloca` as the builtin by its name
/// (gcc, "Other Builtins"), also where a header only declares it.
#[cfg(all(feature = "native-emit", badc_x86_64))]
#[test]
fn alloca_is_a_builtin_by_its_name_in_the_gnu_dialect() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let src = "typedef __SIZE_TYPE__ size_t;\n\
        void *alloca(size_t);\n\
        int f(int n) { char *p = alloca(n); p[0] = 1; return p[0]; }\n";
    let calls_function = |opts: CompileOptions| {
        let target = Target::LinuxX64;
        let opts = opts.with_no_entry_point(true);
        let program = Compiler::with_options(src.to_string(), target, opts).compile();
        let native = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new()
        };
        let obj = crate::emit_native_with_options(&program.expect("compile"), target, native);
        let symbols = elf_symbol_shndx(&obj.expect("emit"));
        symbols.iter().any(|(name, _)| name == "alloca")
    };
    let gnu = CompileOptions::default().with_gnu(true);
    let dialect = gnu.clone().with_gnu_dialect(true);
    assert!(!calls_function(dialect.clone()));
    assert!(calls_function(dialect.with_no_builtin(true)));
    assert!(calls_function(gnu));
}

/// A fortified header of another C library calls the checking builtins and
/// does not declare the functions they stand for, which gcc and clang know
/// by themselves. An undeclared function that is no builtin stays an error.
#[test]
fn a_builtin_declares_what_another_librarys_header_does_not() {
    use crate::{CompileOptions, Compiler, Target};
    let header = "#pragma once\nvoid *memcpy(void *, const void *, unsigned long);
        void *memset(void *, int, unsigned long);
        #define memcpy(d, s, n) __builtin___memcpy_chk(d, s, n, __builtin_object_size(d, 0))
        #define memset(d, c, n) __builtin___memset_chk(d, c, n, __builtin_object_size(d, 0))\n";
    let compile = |body: &str| {
        let files = [(String::from("other/string.h"), header.as_bytes().to_vec())];
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_isystem_paths(alloc::vec!["other".into()])
            .with_files(files.into_iter().collect());
        let src = format!("#include <string.h>\nchar d[8];\n{body}\n");
        Compiler::with_options(src, Target::MacOSAarch64, opts).compile()
    };
    let prog = compile("void f(const char *s, int n) { memcpy(d, s, n); memset(d, n, n); }")
        .expect("the builtins declare their functions");
    assert!(prog.auto_includes.is_empty(), "{:?}", prog.auto_includes);
    assert!(prog.notes.is_empty(), "{:?}", prog.notes);
    let err = compile("void f(const char *s) { stpcpy(d, s); }").expect_err("undeclared");
    assert!(
        format!("{err:?}").contains("unknown function `stpcpy`"),
        "{err:?}"
    );
}

#[test]
fn nostdinc_declines_the_auto_include_retry() {
    // A unit built with `-nostdinc` asked for no library headers, so the
    // auto-include recovery must not splice one in: the undeclared-function
    // error stands. Without the flag the same source compiles.
    use crate::{CompileOptions, Compiler, Target};
    let src = "unsigned long probe(const char *s) { return strlen(s); }\n";
    let target = Target::LinuxX64;
    let base = CompileOptions::default().with_no_entry_point(true);

    let hosted = Compiler::with_options(src.to_string(), target, base.clone())
        .compile()
        .expect("the retry recovers the undeclared library function");
    assert!(
        hosted.auto_includes.iter().any(|a| a.name == "strlen"),
        "expected the retry to record the recovered name, got {:?}",
        hosted.auto_includes
    );

    let err = Compiler::with_options(src.to_string(), target, base.with_nostdinc(true))
        .compile()
        .expect_err("under -nostdinc the undeclared call must not recover");
    assert!(
        format!("{err:?}").contains("unknown function `strlen`"),
        "{err:?}"
    );
}

#[test]
fn no_builtin_name_declines_the_auto_include_retry_for_that_name() {
    // `-fno-builtin-<name>` makes a call spelled with that library
    // function's name an ordinary call, so the auto-include recovery is
    // withdrawn for it alone: the undeclared-function error stands, and
    // every other library name keeps the recovery. The `__builtin_`
    // spelling stays callable, its fallback call binding the name itself
    // as it does where the retry cannot run at all.
    use crate::{CompileOptions, Compiler, Target};
    let src = "int probe(void) { return puts(\"x\"); }\n";
    let target = Target::LinuxX64;
    let opts = |names: &[&str]| {
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_no_builtin_fns(names.iter().map(|n| n.to_string()).collect())
    };

    let err = Compiler::with_options(src.to_string(), target, opts(&["puts"]))
        .compile()
        .expect_err("the listed name must not recover");
    assert!(
        format!("{err:?}").contains("unknown function `puts`"),
        "{err:?}"
    );

    let other = Compiler::with_options(src.to_string(), target, opts(&["memcpy"]))
        .compile()
        .expect("an unlisted name keeps the recovery");
    assert!(
        other.auto_includes.iter().any(|a| a.name == "puts"),
        "expected the retry to record the recovered name, got {:?}",
        other.auto_includes
    );

    let fallback =
        "void f(void *d, const void *s, unsigned long n) { __builtin_memcpy(d, s, n); }\n";
    let built = Compiler::with_options(fallback.to_string(), target, opts(&["memcpy"]))
        .compile()
        .expect("the builtin's fallback call binds without a declaration");
    assert!(
        built.auto_includes.is_empty(),
        "no retry may run, got {:?}",
        built.auto_includes
    );
}

#[test]
#[cfg(feature = "linker")]
fn freestanding_builtin_mem_transfer_binds_its_own_fallback() {
    // The `__builtin_` spelling stays callable in every mode: a
    // transfer whose count is no small constant falls back to a call of
    // the library function, and the builtin supplies that binding
    // itself, so a freestanding unit compiles with the name left
    // undefined for the link to resolve.
    use crate::{CompileOptions, Compiler, Target};
    let src = "void f(void *d, const void *s, unsigned long n)\n\
               { __builtin_memcpy(d, s, n); __builtin_memset(d, 0, n); }\n";
    let opts = CompileOptions::default()
        .with_no_entry_point(true)
        .with_no_builtin(true)
        .with_nostdinc(true);
    let built = Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
        .compile()
        .expect("the builtin fallback needs no declaration");
    assert!(built.auto_includes.is_empty(), "no retry may run");
}

/// A dense case set lowers to a table dispatch whose table must stay
/// out of the code section: unwind-metadata generators decode `.text`
/// as a pure instruction stream and reject embedded data. The
/// relocatable object places the tables in an anonymous read-only
/// section under the `.rodata` name prefix, one `R_*_64` relocation
/// per 8-byte entry against the `.text` section symbol with the
/// target's offset as the addend -- the shape jump-table discovery in
/// unwind tooling keys on -- and relocates the dispatch's base
/// materialization against that section's STT_SECTION symbol. The object
/// is the driver's default `-c` one, for a link that relocates it after
/// mapping; a static link's form is
/// `static_link_switch_dispatch_indexes_the_table_by_its_address`.
#[cfg(badc_x86_64)]
#[test]
fn switch_table_lands_in_rodata_section_of_object() {
    use crate::{
        CompileOptions, Compiler, NativeOptions, OutputKind, Target, emit_native_with_options,
    };

    const SRC: &str = "int pick(int x) {\n\
         \tswitch (x) {\n\
         \tcase 0: return 10;\n\
         \tcase 1: return 11;\n\
         \tcase 2: return 12;\n\
         \tcase 3: return 13;\n\
         \tcase 4: return 14;\n\
         \tcase 5: return 15;\n\
         \tcase 6: return 16;\n\
         \tcase 7: return 17;\n\
         \tcase 8: return 18;\n\
         \tcase 9: return 19;\n\
         \tdefault: return -1;\n\
         \t}\n\
         }\n";
    let prog = Compiler::with_options(
        SRC.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile dense switch: {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        pic_link: true,
        ..NativeOptions::default()
    };
    let bytes = emit_native_with_options(&prog, Target::LinuxX64, opts)
        .unwrap_or_else(|e| panic!("emit object: {e}"));

    let rd_u16 = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap());
    let rd_u32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let rd_u64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let e_shoff = rd_u64(0x28) as usize;
    let e_shnum = rd_u16(0x3C) as usize;
    let e_shstrndx = rd_u16(0x3E) as usize;
    let shdr = |i: usize| e_shoff + i * 64;
    let sh_name = |i: usize| rd_u32(shdr(i));
    let sh_type = |i: usize| rd_u32(shdr(i) + 4);
    let sh_flags = |i: usize| rd_u64(shdr(i) + 8);
    let sh_offset = |i: usize| rd_u64(shdr(i) + 24) as usize;
    let sh_size = |i: usize| rd_u64(shdr(i) + 32) as usize;
    let sh_info = |i: usize| rd_u32(shdr(i) + 44) as usize;
    let shstr_off = sh_offset(e_shstrndx);
    let name_at = |noff: u32| -> String {
        let start = shstr_off + noff as usize;
        let len = bytes[start..].iter().position(|&b| b == 0).unwrap();
        String::from_utf8_lossy(&bytes[start..start + len]).into_owned()
    };
    let find = |name: &str| (0..e_shnum).find(|&i| name_at(sh_name(i)) == name);

    // The table section: allocated, read-only, non-executable, and a
    // whole number of 8-byte entries covering the 10-case span.
    let tbl = find(".rodata.jump_tables").expect("object lacks the table section");
    use crate::badc_backend::object::elf_abi::SHF_ALLOC;
    assert_eq!(sh_type(tbl), 1, "table section must be SHT_PROGBITS");
    assert_eq!(sh_flags(tbl), SHF_ALLOC, "table must be alloc, read-only");
    let tbl_size = sh_size(tbl);
    assert!(
        tbl_size >= 10 * 8 && tbl_size % 8 == 0,
        "table size {tbl_size} does not cover 10 dense cases in 8-byte entries"
    );

    // Its relocation companion: one R_X86_64_64 per entry, 8-byte
    // stride, every one against the `.text` section symbol with an
    // in-bounds target offset as the addend.
    let rela = find(".rela.rodata.jump_tables").expect("object lacks the table relocations");
    assert_eq!(sh_type(rela), 4, "table relocations must be SHT_RELA");
    assert_eq!(sh_info(rela), tbl, "sh_info must name the table section");
    let (roff, rsize) = (sh_offset(rela), sh_size(rela));
    assert_eq!(rsize % 24, 0);
    assert_eq!(rsize / 24, tbl_size / 8, "one relocation per table entry");
    let symtab = find(".symtab").expect("object lacks .symtab");
    let (sym_off, sym_size) = (sh_offset(symtab), sh_size(symtab));
    let text = find(".text").expect("object lacks .text");
    let text_size = sh_size(text) as u64;
    let sym_shndx = |s: usize| rd_u16(sym_off + s * 24 + 6) as usize;
    let sym_info = |s: usize| bytes[sym_off + s * 24 + 4];
    const R_X86_64_64: u32 = 1;
    for k in 0..rsize / 24 {
        let p = roff + k * 24;
        assert_eq!(rd_u64(p), (k * 8) as u64, "entry {k} offset stride");
        let info = rd_u64(p + 8);
        assert_eq!((info & 0xffff_ffff) as u32, R_X86_64_64);
        let s = (info >> 32) as usize;
        assert_eq!(
            sym_info(s) & 0xf,
            3,
            "entry {k} must target a section symbol"
        );
        assert_eq!(sym_shndx(s), text, "entry {k} must target `.text`");
        let addend = rd_u64(p + 16);
        assert!(
            addend < text_size,
            "entry {k} addend {addend:#x} must name a `.text` byte"
        );
    }

    // The dispatch's base materialization: a pc-relative text
    // relocation against the table section's own STT_SECTION symbol.
    const R_X86_64_PC32: u32 = 2;
    let rela_text = find(".rela.text").expect("object lacks .rela.text");
    let (toff, tsize) = (sh_offset(rela_text), sh_size(rela_text));
    let lea_rows = (0..tsize / 24)
        .filter(|k| {
            let info = rd_u64(toff + k * 24 + 8);
            let s = (info >> 32) as usize;
            (info & 0xffff_ffff) as u32 == R_X86_64_PC32
                && sym_info(s) & 0xf == 3
                && sym_shndx(s) == tbl
        })
        .count();
    assert_eq!(lea_rows, 1, "one base materialization for one table");

    // Anonymity: no named symbol covers the tables, only the section
    // symbol addresses them (consumers that discover compiler jump
    // tables require the region symbol-free).
    for s in 0..sym_size / 24 {
        assert!(
            sym_shndx(s) != tbl || sym_info(s) & 0xf == 3,
            "symbol {s} covers the table section"
        );
    }
}

/// `-fPIC` (`NativeOptions::pic`): the relocatable object's switch
/// tables take the label-difference form -- 4-byte pc-relative slots
/// -- so no absolute relocation reaches the object and a consumer
/// that forbids absolute references (a wholesale-relocated
/// position-independent island) can take it.
#[cfg(badc_x86_64)]
#[test]
fn switch_table_pic_object_uses_pcrel_entries() {
    use crate::{
        CompileOptions, Compiler, NativeOptions, OutputKind, Target, emit_native_with_options,
    };

    const SRC: &str = "int pick(int x) {\n\
         \tswitch (x) {\n\
         \tcase 0: return 10;\n\
         \tcase 1: return 11;\n\
         \tcase 2: return 12;\n\
         \tcase 3: return 13;\n\
         \tcase 4: return 14;\n\
         \tcase 5: return 15;\n\
         \tcase 6: return 16;\n\
         \tcase 7: return 17;\n\
         \tcase 8: return 18;\n\
         \tcase 9: return 19;\n\
         \tdefault: return -1;\n\
         \t}\n\
         }\n";
    let prog = Compiler::with_options(
        SRC.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile dense switch: {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        pic: true,
        ..NativeOptions::default()
    };
    let bytes = emit_native_with_options(&prog, Target::LinuxX64, opts)
        .unwrap_or_else(|e| panic!("emit pic object: {e}"));

    let rd_u16 = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap());
    let rd_u32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let rd_u64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let e_shoff = rd_u64(0x28) as usize;
    let e_shnum = rd_u16(0x3C) as usize;
    let e_shstrndx = rd_u16(0x3E) as usize;
    let shdr = |i: usize| e_shoff + i * 64;
    let sh_name = |i: usize| rd_u32(shdr(i));
    let sh_type = |i: usize| rd_u32(shdr(i) + 4);
    let sh_offset = |i: usize| rd_u64(shdr(i) + 24) as usize;
    let sh_size = |i: usize| rd_u64(shdr(i) + 32) as usize;
    let shstr_off = sh_offset(e_shstrndx);
    let name_at = |noff: u32| -> String {
        let start = shstr_off + noff as usize;
        let len = bytes[start..].iter().position(|&b| b == 0).unwrap();
        String::from_utf8_lossy(&bytes[start..start + len]).into_owned()
    };

    // No absolute relocation anywhere in the object.
    const R_X86_64_64: u32 = 1;
    const R_X86_64_PC32: u32 = 2;
    use crate::badc_backend::object::elf_abi::SHT_RELA;
    for i in 0..e_shnum {
        if sh_type(i) != SHT_RELA {
            continue;
        }
        let (off, size) = (sh_offset(i), sh_size(i));
        for k in 0..size / 24 {
            let rtype = (rd_u64(off + k * 24 + 8) & 0xffff_ffff) as u32;
            assert_ne!(
                rtype,
                R_X86_64_64,
                "absolute relocation in {} row {k}",
                name_at(sh_name(i))
            );
        }
    }

    // The table's rows are 4-byte-stride pc-relative entries.
    let rela = (0..e_shnum)
        .find(|&i| name_at(sh_name(i)) == ".rela.rodata.jump_tables")
        .expect("pic object lacks the table relocations");
    let (roff, rsize) = (sh_offset(rela), sh_size(rela));
    assert!(rsize / 24 >= 10, "table must cover the 10 dense cases");
    for k in 0..rsize / 24 {
        let p = roff + k * 24;
        assert_eq!(rd_u64(p), (k * 4) as u64, "entry {k} offset stride");
        let rtype = (rd_u64(p + 8) & 0xffff_ffff) as u32;
        assert_eq!(rtype, R_X86_64_PC32, "entry {k} relocation kind");
    }
}

/// Minimal ELF64 section / relocation reader for the object tests.
struct ElfView<'a> {
    bytes: &'a [u8],
    shoff: usize,
    shnum: usize,
    shstr: usize,
    symtab: Option<(usize, usize)>,
}

/// One `Elf64_Rela` row.
struct RelaRow {
    offset: u64,
    rtype: u32,
    sym: usize,
    addend: u64,
}

impl<'a> ElfView<'a> {
    const SHDR: usize = 64;
    const SYM: usize = 24;
    const RELA: usize = 24;

    fn new(bytes: &'a [u8]) -> Self {
        let mut v = Self {
            bytes,
            shoff: 0,
            shnum: 0,
            shstr: 0,
            symtab: None,
        };
        v.shoff = v.u64(0x28) as usize;
        v.shnum = v.u16(0x3C) as usize;
        v.shstr = v.u16(0x3E) as usize;
        v.symtab = v
            .find(".symtab")
            .map(|i| (v.sh_offset(i), v.sh_size(i) / Self::SYM));
        v
    }

    fn u16(&self, o: usize) -> u16 {
        u16::from_le_bytes(self.bytes[o..o + 2].try_into().unwrap())
    }
    fn u32(&self, o: usize) -> u32 {
        u32::from_le_bytes(self.bytes[o..o + 4].try_into().unwrap())
    }
    fn u64(&self, o: usize) -> u64 {
        u64::from_le_bytes(self.bytes[o..o + 8].try_into().unwrap())
    }

    fn shdr(&self, i: usize) -> usize {
        self.shoff + i * Self::SHDR
    }
    fn sh_type(&self, i: usize) -> u32 {
        self.u32(self.shdr(i) + 4)
    }
    fn sh_flags(&self, i: usize) -> u64 {
        self.u64(self.shdr(i) + 8)
    }
    fn sh_offset(&self, i: usize) -> usize {
        self.u64(self.shdr(i) + 24) as usize
    }
    fn sh_size(&self, i: usize) -> usize {
        self.u64(self.shdr(i) + 32) as usize
    }
    fn sh_entsize(&self, i: usize) -> usize {
        self.u64(self.shdr(i) + 56) as usize
    }

    fn name_of(&self, i: usize) -> &'a str {
        let start = self.sh_offset(self.shstr) + self.u32(self.shdr(i)) as usize;
        let len = self.bytes[start..].iter().position(|&b| b == 0).unwrap();
        core::str::from_utf8(&self.bytes[start..start + len]).unwrap()
    }

    fn find(&self, name: &str) -> Option<usize> {
        (0..self.shnum).find(|&i| self.name_of(i) == name)
    }

    fn sym_count(&self) -> usize {
        self.symtab.map(|(_, n)| n).unwrap_or(0)
    }
    fn sym_shndx(&self, s: usize) -> usize {
        let (off, _) = self.symtab.expect("object lacks .symtab");
        self.u16(off + s * Self::SYM + 6) as usize
    }
    /// `st_info & 0xf` -- `3` is `STT_SECTION`.
    fn sym_type(&self, s: usize) -> u8 {
        let (off, _) = self.symtab.expect("object lacks .symtab");
        self.bytes[off + s * Self::SYM + 4] & 0xf
    }
    fn sym_name(&self, s: usize) -> &'a str {
        let (off, _) = self.symtab.expect("object lacks .symtab");
        let strtab = self.find(".strtab").expect("object lacks .strtab");
        let start = self.sh_offset(strtab) + self.u32(off + s * Self::SYM) as usize;
        let len = self.bytes[start..].iter().position(|&b| b == 0).unwrap();
        core::str::from_utf8(&self.bytes[start..start + len]).unwrap()
    }

    fn rela_rows(&self, sec: usize) -> alloc::vec::Vec<RelaRow> {
        let (off, size) = (self.sh_offset(sec), self.sh_size(sec));
        (0..size / Self::RELA)
            .map(|k| {
                let p = off + k * Self::RELA;
                let info = self.u64(p + 8);
                RelaRow {
                    offset: self.u64(p),
                    rtype: (info & 0xffff_ffff) as u32,
                    sym: (info >> 32) as usize,
                    addend: self.u64(p + 16),
                }
            })
            .collect()
    }
}

/// Source shared by the switch-dispatch object tests: ten consecutive
/// cases, dense enough to reach `emit_switch_table`.
const DENSE_SWITCH_SRC: &str = "int pick(int x) {\n\
     \tswitch (x) {\n\
     \tcase 0: return 10;\n\
     \tcase 1: return 11;\n\
     \tcase 2: return 12;\n\
     \tcase 3: return 13;\n\
     \tcase 4: return 14;\n\
     \tcase 5: return 15;\n\
     \tcase 6: return 16;\n\
     \tcase 7: return 17;\n\
     \tcase 8: return 18;\n\
     \tcase 9: return 19;\n\
     \tdefault: return -1;\n\
     \t}\n\
     }\n";

/// Compile [`DENSE_SWITCH_SRC`] to a relocatable object for `target`.
fn dense_switch_object(target: crate::Target, pic: bool, jump_tables: bool) -> alloc::vec::Vec<u8> {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, emit_native_with_options};
    let prog = Compiler::with_options(
        DENSE_SWITCH_SRC.to_string(),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile dense switch: {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        pic,
        jump_tables,
        ..NativeOptions::default()
    };
    emit_native_with_options(&prog, target, opts).unwrap_or_else(|e| panic!("emit object: {e}"))
}

/// A relocatable x86-64 object for `opts`, compiled at `-O`.
fn x64_object_at_o(src: &str, opts: crate::NativeOptions) -> alloc::vec::Vec<u8> {
    use crate::{CompileOptions, Compiler, Target, emit_native_with_options};
    let prog = Compiler::with_options(
        src.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let opts = crate::NativeOptions {
        output_kind: crate::OutputKind::Relocatable,
        ..opts.with_optimize()
    };
    emit_native_with_options(&prog, Target::LinuxX64, opts)
        .unwrap_or_else(|e| panic!("emit object: {e}"))
}

/// `.rela.text` as `(offset, type, target, addend)`, a section symbol
/// named by its section.
fn text_rela_by_target(bytes: &[u8]) -> alloc::vec::Vec<(usize, u32, String, u64)> {
    let elf = ElfView::new(bytes);
    let Some(rela) = elf.find(".rela.text") else {
        return alloc::vec::Vec::new();
    };
    elf.rela_rows(rela)
        .into_iter()
        .map(|r| {
            let target = if elf.sym_type(r.sym) == 3 {
                elf.name_of(elf.sym_shndx(r.sym))
            } else {
                elf.sym_name(r.sym)
            };
            (r.offset as usize, r.rtype, target.to_string(), r.addend)
        })
        .collect()
}

/// Whether the four bytes at `at` are the displacement of a base-less
/// SIB operand: ModRM mod=00 rm=100, SIB base=101.
fn indexes_by_address(text: &[u8], at: usize) -> bool {
    text[at - 2] & 0xc7 == 0x04 && text[at - 1] & 0x07 == 0x05
}

/// A link that resolves the relocations statically (`pic_link` clear:
/// `-fno-pic`, the kernel code model) takes an absolute field, so the
/// dispatch loads its entry through the table's address, `mov
/// table(,%idx,8), %r10`: one `R_X86_64_32S` at that load's displacement
/// against the table section's STT_SECTION symbol and no `lea`.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn static_link_switch_dispatch_indexes_the_table_by_its_address() {
    use crate::badc_codegen::elf_reloc_types::R_X86_64_32S;
    use crate::{CodeModel, NativeOptions};
    for code_model in [CodeModel::Small, CodeModel::Kernel] {
        let opts = NativeOptions {
            code_model,
            ..NativeOptions::default()
        };
        let bytes = x64_object_at_o(DENSE_SWITCH_SRC, opts);
        let text = elf_text(&bytes);
        let rows: alloc::vec::Vec<_> = text_rela_by_target(&bytes)
            .into_iter()
            .filter(|r| r.2 == ".rodata.jump_tables")
            .collect();
        assert_eq!(rows.len(), 1, "{code_model:?}: one reference to the table");
        let (at, rtype, _, addend) = rows[0];
        assert_eq!(rtype, R_X86_64_32S, "{code_model:?}: reference type");
        assert_eq!(addend, 0, "{code_model:?}: the table opens its section");
        assert!(
            indexes_by_address(&text, at),
            "{code_model:?}: operand form"
        );
        // `jmp *table(,%idx,8)` (FF /4 at scale 8) or `mov table(,%idx,8), r64` (REX.W 8b /r).
        let is_jmp = text[at - 3] == 0xff && (text[at - 2] & 0x38) == 0x20;
        let is_mov = text[at - 4] & 0xf8 == 0x48 && text[at - 3] == 0x8b;
        assert!(is_jmp || is_mov, "{code_model:?}: jmp or mov opcode");
        assert_eq!(text[at - 1] >> 6, 3, "{code_model:?}: scale 8");
    }
}

/// Under a static link an indexed access to an object reads it through
/// the object's address, `sym(,%idx,scale)` with `R_X86_64_32S` at the
/// displacement: a load, a store, an immediate store, a zero test and a
/// computed-goto table, and under the kernel code model an object of
/// another unit, which the small model reaches through the GOT. A link
/// that relocates after mapping keeps every access RIP-relative.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn static_link_indexes_data_by_its_address() {
    use crate::badc_codegen::elf_reloc_types::{
        R_X86_64_32S, R_X86_64_PC32, R_X86_64_REX_GOTPCRELX,
    };
    use crate::{CodeModel, NativeOptions};
    const SRC: &str = "static long tab[16];\n\
        static short half[16];\n\
        extern unsigned long ext_arr[];\n\
        long ld(unsigned i) { return tab[i]; }\n\
        void st(unsigned i, long v) { tab[i] = v; }\n\
        void sti(unsigned i) { half[i] = 7; }\n\
        int zt(unsigned i) { if (half[i]) return 3; return 5; }\n\
        unsigned long ex(unsigned i) { return ext_arr[i]; }\n\
        int cg(unsigned i) {\n\
            static const void *const t[] = { &&a, &&b };\n\
            goto *t[i & 1];\n\
        a: return 1;\n\
        b: return 2;\n\
        }\n";
    for code_model in [CodeModel::Kernel, CodeModel::Small] {
        let kernel = code_model == CodeModel::Kernel;
        let opts = NativeOptions {
            code_model,
            ..NativeOptions::default()
        };
        let bytes = x64_object_at_o(SRC, opts);
        let text = elf_text(&bytes);
        let rows = text_rela_by_target(&bytes);
        let mut abs: alloc::vec::Vec<&str> = alloc::vec::Vec::new();
        for (at, rtype, target, _) in &rows {
            if *rtype == R_X86_64_32S {
                assert!(
                    indexes_by_address(&text, *at),
                    "{code_model:?}: `{target}` at {at:#x} is not a base-less index"
                );
                abs.push(target);
            }
            assert!(
                !(*rtype == R_X86_64_PC32 && (target == ".bss" || target == ".rodata")),
                "{code_model:?}: `{target}` still addressed RIP-relative at {at:#x}"
            );
        }
        abs.sort_unstable();
        let mut want = alloc::vec![".bss", ".bss", ".bss", ".bss", ".rodata"];
        if kernel {
            want.push("ext_arr");
        }
        assert_eq!(abs, want, "{code_model:?}: absolute fields by target");
        let got = rows
            .iter()
            .any(|r| r.1 == R_X86_64_REX_GOTPCRELX && r.2 == "ext_arr");
        assert_eq!(got, !kernel, "{code_model:?}: `ext_arr` through the GOT");
    }
    let opts = NativeOptions {
        pic_link: true,
        ..NativeOptions::default()
    };
    let bytes = x64_object_at_o(SRC, opts);
    assert!(
        !text_rela_by_target(&bytes)
            .iter()
            .any(|r| r.1 == R_X86_64_32S),
        "a link relocating after mapping takes no absolute field"
    );
}

/// A call whose callee writes nothing but its own frame and whose result
/// nothing reads is not evaluated at `-O`, `noinline` and a section of its
/// own notwithstanding, so the symbols only its arguments named are not
/// referenced. A callee that writes a static, a call whose result is
/// returned, and a weak callee keep their calls.
#[cfg(feature = "optimizer")]
#[test]
fn a_call_to_a_function_with_no_effect_is_not_evaluated() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        extern int only_empty[], only_reads[], only_pure[], kept_write[], kept_used[], kept_weak[];\n\
        __attribute__((noinline, section(\".init.text\"))) void empty(int *s, int *e) { }\n\
        __attribute__((noinline)) int reads(int *s) { int t = 0; for (int i = 0; i < 2; i++) t += s[i]; return t; }\n\
        __attribute__((noinline)) int pure1(int *s) { return s[0] + 1; }\n\
        static int seen;\n\
        __attribute__((noinline)) void writes(int *s) { seen = s[0]; }\n\
        __attribute__((weak, noinline)) void weak_empty(int *s) { }\n\
        void calls(void) { empty(only_empty, only_empty); reads(only_reads); pure1(only_pure);\n\
            writes(kept_write); weak_empty(kept_weak); }\n\
        int used(void) { return pure1(kept_used); }\n";
    for &target in super::ELF_TARGETS {
        let prog = crate::Compiler::with_options(
            alloc::string::String::from(SRC),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        let obj = emit_native_with_options(&prog, target, opts)
            .unwrap_or_else(|e| panic!("emit -O for {target:?}: {e}"));
        let syms = elf_symbol_shndx(&obj);
        let named = |n: &str| syms.iter().any(|(s, _)| s == n);
        for gone in ["only_empty", "only_reads", "only_pure"] {
            assert!(!named(gone), "{target:?}: `{gone}` is still referenced");
        }
        for kept in ["kept_write", "kept_used", "kept_weak"] {
            assert!(named(kept), "{target:?}: `{kept}` lost its call");
        }
    }
}

/// Under the kernel code model the address of the unit's own object or
/// literal is its sign-extended 32-bit link-time address, as an external
/// name's is: `mov reg, imm32` with `R_X86_64_32S`. Code running before its
/// virtual mapping subtracts one such address from another, which a
/// RIP-relative address there breaks. A load stays RIP-relative, and so do
/// the memory operand of `lgdt` naming a static object and a template's own
/// `leaq %c1(%%rip)`, which asks for the address the code runs at.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn kernel_model_takes_the_units_own_addresses_absolute() {
    use crate::badc_codegen::elf_reloc_types::{R_X86_64_32S, R_X86_64_PC32};
    use crate::{CodeModel, NativeOptions};
    const SRC: &str = "extern char ext[];\n\
        static int obj[4] = {1, 2, 3, 4};\n\
        static int inc(int x) { return x + 1; }\n\
        int load(void) { return obj[1]; }\n\
        unsigned long diff(unsigned long p) { return (unsigned long)obj - (unsigned long)ext + p; }\n\
        void *fp(void) { return (void *)inc; }\n\
        const char *lit(void) { return \"literal\"; }\n\
        struct desc { unsigned short size; unsigned long address; } __attribute__((packed));\n\
        static struct desc gd = {7, 0};\n\
        void ld(void) { __asm__ volatile(\"lgdt %0\" : : \"m\"(gd)); }\n\
        static long here_obj;\n\
        void *here(void) { void *p; __asm__(\"leaq %c1(%%rip), %0\" : \"=r\"(p) : \"i\"(&here_obj)); return p; }\n";
    for code_model in [CodeModel::Kernel, CodeModel::Small] {
        let opts = NativeOptions {
            code_model,
            ..NativeOptions::default()
        };
        let bytes = x64_object_at_o(SRC, opts);
        let text = elf_text(&bytes);
        let rows = text_rela_by_target(&bytes);
        let mut abs: alloc::vec::Vec<&str> = (rows.iter())
            .filter(|r| r.1 == R_X86_64_32S)
            .map(|r| r.2.as_str())
            .collect();
        abs.sort_unstable();
        abs.dedup();
        let own = [".data", ".bss", ".rodata", ".text"];
        if code_model == CodeModel::Kernel {
            assert_eq!(abs, [".data", ".rodata", "ext"]);
            for (at, rtype, _, _) in &rows {
                if *rtype == R_X86_64_32S {
                    assert_eq!(text[at - 3] & 0xf8, 0x48, "REX.W at {at:#x}");
                    assert_eq!(text[at - 2], 0xc7, "mov imm32 at {at:#x}");
                }
            }
        } else {
            assert!(abs.iter().all(|t| !own.contains(t)), "small model: {abs:?}");
        }
        assert!(
            rows.iter().any(|r| r.1 == R_X86_64_PC32 && r.2 == ".data"),
            "{code_model:?}: the load stays RIP-relative"
        );
        // `lgdt disp32(%rip)` is `0f 01 15`.
        assert!(
            rows.iter()
                .any(|&(at, rtype, ref t, _)| rtype == R_X86_64_PC32
                    && t == ".data"
                    && text[at - 3..at] == [0x0f, 0x01, 0x15]),
            "{code_model:?}: `lgdt` of a static object is RIP-relative"
        );
        // `leaq disp32(%rip), reg` is `REX.W 8d /r` with modrm.rm 101.
        assert!(
            rows.iter()
                .any(|&(at, rtype, ref t, _)| rtype == R_X86_64_PC32
                    && t == ".bss"
                    && text[at - 2] == 0x8d
                    && text[at - 1] & 0xc7 == 0x05),
            "{code_model:?}: the template's `leaq %c1(%%rip)` stays RIP-relative"
        );
    }
}

/// aarch64 twin of `switch_table_lands_in_rodata_section_of_object`:
/// the table belongs in the read-only section, not in `.text`, where a
/// disassembler decodes it as instructions. The dispatch materializes
/// the base with an `adrp` + `add` pair, so the object carries the two
/// relocations that pair takes against the table section's own symbol,
/// and one absolute entry relocation per case naming a `.text` byte.
#[cfg(badc_aarch64)]
#[test]
fn aarch64_switch_table_lands_in_rodata_section_of_object() {
    use crate::Target;
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_ABS64, R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_ADR_PREL_PG_HI21,
    };

    let bytes = dense_switch_object(Target::LinuxAarch64, false, true);
    let elf = ElfView::new(&bytes);
    let tbl = elf.find(".rodata.jump_tables").expect("no table section");
    use crate::badc_backend::object::elf_abi::SHF_ALLOC;
    assert_eq!(elf.sh_type(tbl), 1, "table section must be SHT_PROGBITS");
    assert_eq!(
        elf.sh_flags(tbl),
        SHF_ALLOC,
        "table must be alloc, read-only, non-executable"
    );
    let tbl_size = elf.sh_size(tbl);
    assert!(
        tbl_size >= 10 * 8 && tbl_size.is_multiple_of(8),
        "table size {tbl_size} does not cover 10 dense cases in 8-byte entries"
    );

    // One absolute entry per case, each naming a `.text` byte.
    let rela = elf
        .find(".rela.rodata.jump_tables")
        .expect("no table relocations");
    let text = elf.find(".text").expect("no .text");
    let text_size = elf.sh_size(text) as u64;
    let rows = elf.rela_rows(rela);
    assert_eq!(rows.len(), tbl_size / 8, "one relocation per table entry");
    for (k, r) in rows.iter().enumerate() {
        assert_eq!(r.offset, (k * 8) as u64, "entry {k} offset stride");
        assert_eq!(r.rtype, R_AARCH64_ABS64, "entry {k} relocation kind");
        assert_eq!(elf.sym_shndx(r.sym), text, "entry {k} must target `.text`");
        assert!(
            r.addend < text_size,
            "entry {k} addend {:#x} must name a `.text` byte",
            r.addend
        );
    }

    // The base materialization: the adrp + add pair, both against the
    // table section's own STT_SECTION symbol.
    let rela_text = elf.find(".rela.text").expect("no .rela.text");
    let text_rows = elf.rela_rows(rela_text);
    let pair: alloc::vec::Vec<u32> = text_rows
        .iter()
        .filter(|r| elf.sym_shndx(r.sym) == tbl && elf.sym_type(r.sym) == 3)
        .map(|r| r.rtype)
        .collect();
    assert_eq!(
        pair,
        alloc::vec![R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_ADD_ABS_LO12_NC],
        "one adrp + add pair addresses the table"
    );

    // No named symbol covers the table: consumers that discover
    // compiler jump tables require the region symbol-free. The
    // section symbol and the `$d` mapping symbol are not names in
    // that sense.
    for s in 0..elf.sym_count() {
        assert!(
            elf.sym_shndx(s) != tbl || elf.sym_type(s) == 3 || elf.sym_name(s).starts_with('$'),
            "symbol {s} (`{}`) covers the table section",
            elf.sym_name(s)
        );
    }
}

/// A floating literal lands in the mergeable constant section of its
/// width, one entry per pattern whichever functions load it, and each
/// load takes the page relocation and the low-12 one scaled by its access
/// size, both against that section.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn aarch64_floating_literal_lands_in_a_constant_section_of_its_width() {
    use crate::Target;
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_LDST32_ABS_LO12_NC, R_AARCH64_LDST64_ABS_LO12_NC,
    };
    const SRC: &str = "double d(double x) { return x * 0.001; }\n\
double e(double x) { return x + 0.001; }\n\
float f(float x) { return x * 0.1f; }\n";
    let bytes = super::perf_codegen::object_at(SRC, Target::LinuxAarch64, true);
    let elf = ElfView::new(&bytes);
    const SHF_ALLOC_MERGE: u64 = 0x2 | 0x10;
    let rows = elf.rela_rows(elf.find(".rela.text").expect("no .rela.text"));
    for (name, lo12, pattern, loads) in [
        (
            ".rodata.cst8",
            R_AARCH64_LDST64_ABS_LO12_NC,
            0.001f64.to_bits().to_le_bytes().to_vec(),
            2,
        ),
        (
            ".rodata.cst4",
            R_AARCH64_LDST32_ABS_LO12_NC,
            0.1f32.to_bits().to_le_bytes().to_vec(),
            1,
        ),
    ] {
        let sec = elf.find(name).expect(name);
        assert_eq!(elf.sh_flags(sec), SHF_ALLOC_MERGE, "{name} flags");
        assert_eq!(elf.sh_entsize(sec), pattern.len(), "{name} entry size");
        let at = elf.sh_offset(sec);
        assert_eq!(
            &bytes[at..at + elf.sh_size(sec)],
            &pattern[..],
            "{name} holds one slot"
        );
        let pairs: alloc::vec::Vec<(u32, u64)> = rows
            .iter()
            .filter(|r| elf.sym_shndx(r.sym) == sec && elf.sym_type(r.sym) == 3)
            .map(|r| (r.rtype, r.addend))
            .collect();
        let pair = [(R_AARCH64_ADR_PREL_PG_HI21, 0), (lo12, 0)];
        assert_eq!(pairs, pair.repeat(loads), "{name} loads");
    }
}

/// `-fPIC` on aarch64 takes the same label-difference form the x86-64
/// side does: 4-byte pc-relative slots, so no absolute relocation
/// reaches the object.
#[cfg(badc_aarch64)]
#[test]
fn aarch64_switch_table_pic_object_uses_pcrel_entries() {
    use crate::Target;
    use crate::badc_codegen::elf_reloc_types::R_AARCH64_PREL32;

    let bytes = dense_switch_object(Target::LinuxAarch64, true, true);
    let elf = ElfView::new(&bytes);
    let tbl = elf.find(".rodata.jump_tables").expect("no table section");
    let tbl_size = elf.sh_size(tbl);
    assert!(
        tbl_size >= 10 * 4 && tbl_size.is_multiple_of(4),
        "table size {tbl_size} does not cover 10 dense cases in 4-byte entries"
    );
    let rela = elf
        .find(".rela.rodata.jump_tables")
        .expect("no table relocations");
    let rows = elf.rela_rows(rela);
    assert_eq!(rows.len(), tbl_size / 4, "one relocation per table entry");
    for (k, r) in rows.iter().enumerate() {
        assert_eq!(r.offset, (k * 4) as u64, "entry {k} offset stride");
        assert_eq!(r.rtype, R_AARCH64_PREL32, "entry {k} relocation kind");
    }
}

/// Under `-mbranch-protection=bti` and `-fcf-protection=branch` every
/// switch-table slot lands on a landing pad, and a case with no code of its
/// own takes the slot of the block its edge reaches: no slot lands on a pad
/// followed by a jump, and the empty cases share one slot target.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn switch_slots_land_on_pads_where_their_cases_reach() {
    use crate::{
        CompileOptions, Compiler, Hardening, NativeOptions, OutputKind, Target,
        emit_native_with_options,
    };
    const SRC: &str = "int classify(int x) {\n\
         int r = 0;\n\
         switch (x) {\n\
         case 0: break; case 1: case 2: r = 10; break; case 3: break;\n\
         case 4: r = 40; break; case 5: case 6: case 7: break;\n\
         case 8: r = 80; break; case 9: break; default: r = -1; break;\n\
         }\n\
         return r + x;\n}\n";
    const EMPTY: [usize; 6] = [0, 3, 5, 6, 7, 9];
    let bti = Hardening {
        bti: true,
        ..Hardening::NONE
    };
    let cet = Hardening {
        cf_protection_branch: true,
        ..Hardening::NONE
    };
    for (target, hardening, pad, jump) in [
        (
            Target::LinuxAarch64,
            bti,
            &[0x9F, 0x24, 0x03, 0xD5][..],
            (|c: &[u8]| c[3] & 0xFC == 0x14) as fn(&[u8]) -> bool,
        ),
        (Target::LinuxX64, cet, &[0xF3, 0x0F, 0x1E, 0xFA][..], |c| {
            matches!(c[0], 0xE9 | 0xEB)
        }),
    ] {
        for &optimize in super::optimization_levels() {
            let prog = Compiler::with_options(
                SRC.to_string(),
                target,
                CompileOptions::default()
                    .with_no_entry_point(true)
                    .with_optimize(optimize),
            )
            .compile()
            .expect("compile");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                hardening,
                optimize,
                ..NativeOptions::default()
            };
            let obj = emit_native_with_options(&prog, target, opts).expect("emit");
            let elf = ElfView::new(&obj);
            let text = elf.find(".text").expect("no .text");
            let code = &obj[elf.sh_offset(text)..][..elf.sh_size(text)];
            let rela = elf.find(".rela.rodata.jump_tables").expect("no table");
            let slots: Vec<usize> = elf
                .rela_rows(rela)
                .iter()
                .map(|r| r.addend as usize)
                .collect();
            assert_eq!(slots.len(), 10, "{target:?} -O {optimize}");
            for &at in &slots {
                let ctx = || format!("{target:?} -O {optimize}: slot at {at:#x}");
                assert_eq!(&code[at..at + 4], pad, "{}", ctx());
                assert!(!jump(&code[at + 4..]), "{}", ctx());
            }
            assert!(
                EMPTY.iter().all(|&k| slots[k] == slots[EMPTY[0]]),
                "{target:?} -O {optimize}: {slots:x?}"
            );
        }
    }
}

/// `-fno-jump-tables`: a dense set that would otherwise table-dispatch
/// stays on the compare tree, so no table section reaches the object
/// and the dispatch takes no indirect branch. A build under retpolines
/// or indirect-branch tracking passes the flag for exactly that reason.
#[test]
fn no_jump_tables_keeps_a_dense_switch_on_the_compare_tree() {
    for &target in super::ELF_TARGETS {
        let with = dense_switch_object(target, false, true);
        assert!(
            ElfView::new(&with).find(".rodata.jump_tables").is_some(),
            "{target:?}: the dense set must table-dispatch by default",
        );
        let without = dense_switch_object(target, false, false);
        let elf = ElfView::new(&without);
        assert!(
            elf.find(".rodata.jump_tables").is_none(),
            "{target:?}: -fno-jump-tables must emit no table section",
        );
        assert!(
            elf.find(".rela.rodata.jump_tables").is_none(),
            "{target:?}: -fno-jump-tables must emit no table relocations",
        );
    }
}

/// A declaration in a `for` initializer has the whole for statement as
/// its scope (C99 6.8.5.3), so it is a function local like any other:
/// it belongs in the DWARF variable list, and an aggregate among them
/// belongs in `FinishedFunction::multi_cell_slots`, which is what
/// reserves the interior cells against slot coalescing and what the
/// scalar promotion reads as its candidate set. The for-statement
/// parser restored its bindings without recording them, so both lists
/// missed it while the equivalent nested-block declaration was kept.
#[test]
fn for_init_declaration_is_recorded_as_a_function_local() {
    let program = crate::Compiler::with_options(
        "struct pair { long a; long b; }; \
         extern void sink(struct pair *); \
         long f(long n) { \
             long r = 0; \
             for (struct pair p = { 1, 2 }; p.a < n; p.a++) { sink(&p); r += p.b; } \
             { struct pair q = { 3, 4 }; sink(&q); r += q.a; } \
             return r; \
         }"
        .to_string(),
        crate::Target::LinuxX64,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let names: alloc::vec::Vec<&str> = program.variables.iter().map(|v| v.name.as_str()).collect();
    for name in ["p", "q", "r"] {
        assert!(
            names.contains(&name),
            "local `{name}` missing from the variable list ({names:?})"
        );
    }
    let cells = |name: &str| -> i64 {
        let slot = program
            .variables
            .iter()
            .find(|v| v.name == name)
            .expect("declared local")
            .fp_slot;
        crate::c5::irgen::bodies::finished(&program)
            .iter()
            .flat_map(|f| f.multi_cell_slots.iter())
            .find(|&&(base, _)| base == slot)
            .map(|&(_, cells)| cells)
            .unwrap_or(0)
    };
    assert_eq!(cells("p"), 2, "the for-init aggregate reserves two cells");
    assert_eq!(
        cells("q"),
        2,
        "the block-scope aggregate reserves two cells"
    );
}

/// A state machine over an address-taken automatic aggregate. The loop
/// condition already excludes the state the stepper's first case
/// handles, so that case is unreachable and the build-time-assert call
/// in it must not reach the object. The exclusion is visible only once
/// `passes::sroa` lifts the state member out of memory: in the memory
/// form the stepper's own store to the member runs between the header's
/// read and the next iteration's, so no dominator-scoped fact survives;
/// once the member is a phi, the header's branch narrows the same
/// expression the stepper compares. The second canary is guarded by a
/// runtime load and must survive, or the check proves nothing.
#[cfg(feature = "optimizer")]
#[test]
fn address_taken_aggregate_state_fold_drops_unreachable_call() {
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        enum st { st_done = 0, st_run, st_wait }; \
        struct walk { enum st state; unsigned long data; long *back; }; \
        extern void assert_canary(void); \
        extern void runtime_canary(void); \
        extern long gate; \
        static __attribute__((always_inline)) void step(struct walk *w, long n) { \
            switch (w->state) { \
            case st_done: assert_canary(); return; \
            case st_run: w->data += (unsigned long)n; w->state = st_wait; return; \
            case st_wait: w->state = st_done; return; \
            } \
        } \
        long walk_all(long n) { \
            long acc = 0; \
            for (struct walk w = { .state = st_run, .data = 5 }; \
                 w.state != st_done; step(&w, n)) \
                acc += (long)w.data; \
            if (gate == 77) runtime_canary(); \
            return acc; \
        }";

    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        let obj = emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit object ({target:?}): {e}"));
        let syms = elf_symbol_shndx(&obj);
        let named = |n: &str| syms.iter().any(|(s, _)| s == n);
        assert!(
            !named("assert_canary"),
            "{target:?}: the unreachable state's call survives (symbols: {syms:?})"
        );
        assert!(
            named("runtime_canary"),
            "{target:?}: the runtime-guarded call was dropped, so the check is vacuous \
             (symbols: {syms:?})"
        );
    }
}

/// The same state machine, with the aggregate padded by members that are
/// written and never read. `passes::sroa` declines an object whose fields
/// outnumber the target's usable GPR file, and counting the write-only
/// members put this one over it on both targets -- 32 fields against 12
/// (x86-64) and 25 (aarch64) -- so the state member stayed in memory and
/// the unreachable call survived. A member no load reads occupies no
/// register: the split gives it a value that the store elimination
/// removes. Two members are read here, so the split's register demand is
/// two whatever the padding is.
#[cfg(feature = "optimizer")]
#[test]
fn write_only_aggregate_members_do_not_decline_the_split() {
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const PAD: usize = 30;
    let mut pads = String::new();
    for i in 0..PAD {
        pads.push_str(&alloc::format!("w.pad[{i}] = (unsigned long)n + {i}; "));
    }
    let src = alloc::format!(
        "enum st {{ st_done = 0, st_run, st_wait }}; \
         struct walk {{ enum st state; unsigned long data; unsigned long pad[{PAD}]; }}; \
         extern void assert_canary(void); \
         extern void runtime_canary(void); \
         extern long gate; \
         static __attribute__((always_inline)) void step(struct walk *w, long n) {{ \
             switch (w->state) {{ \
             case st_done: assert_canary(); return; \
             case st_run: w->data += (unsigned long)n; w->state = st_wait; return; \
             case st_wait: w->state = st_done; return; \
             }} \
         }} \
         long walk_all(long n) {{ \
             long acc = 0; \
             for (struct walk w = {{ .state = st_run, .data = 5 }}; \
                  w.state != st_done; step(&w, n)) {{ \
                 acc += (long)w.data; {pads} \
             }} \
             if (gate == 77) runtime_canary(); \
             return acc; \
         }}"
    );

    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            src.clone(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        let obj = emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit object ({target:?}): {e}"));
        let syms = elf_symbol_shndx(&obj);
        let named = |n: &str| syms.iter().any(|(s, _)| s == n);
        assert!(
            !named("assert_canary"),
            "{target:?}: {PAD} write-only members declined the split, so the \
             unreachable state's call survives (symbols: {syms:?})"
        );
        assert!(
            named("runtime_canary"),
            "{target:?}: the runtime-guarded call was dropped, so the check is vacuous \
             (symbols: {syms:?})"
        );
    }
}

/// A far byte of a large struct copied from a pointer keeps its displacement
/// through the split; each emitter picks the address form.
#[cfg(feature = "optimizer")]
#[test]
fn copied_far_field_keeps_its_displacement() {
    const SRC: &str = "struct big { char data[9000]; int tag; };\n\
        static inline int far_byte(struct big *b) { return b->data[8192] + b->data[1]; }\n\
        int from_big(struct big *s) {\n\
            struct big t = *s;\n\
            return far_byte(&t);\n\
        }\n";
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function(SRC, "from_big", target);
        assert!(
            insts
                .iter()
                .any(|(_, i)| i.starts_with("Load {") && i.contains("disp=8192")),
            "{target:?}: the far field is read at its displacement: {body}"
        );
        assert!(
            !insts
                .iter()
                .any(|(_, i)| i.starts_with("BinopI { op=add") && i.contains("rhs_imm=8192")),
            "{target:?}: no address is added for the far field: {body}"
        );
    }
}

/// The `--dump-ssa` body of function `name` of `src` lowered for `target`
/// at `-O`, and its instructions as `(id, text)`, each text cut before the
/// allocated place.
fn optimized_function(
    src: &str,
    name: &str,
    target: crate::Target,
) -> (String, alloc::vec::Vec<(u32, String)>) {
    optimized_function_with(src, name, target, crate::CompileOptions::default())
}

/// [`optimized_function`] with the front end configured by `opts`.
pub(super) fn optimized_function_with(
    src: &str,
    name: &str,
    target: crate::Target,
    opts: crate::CompileOptions,
) -> (String, alloc::vec::Vec<(u32, String)>) {
    use crate::{Compiler, NativeOptions, OutputKind};
    let program = Compiler::with_options(
        String::from(src),
        target,
        opts.with_no_entry_point(true).with_optimize(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::new().with_optimize().with_dump_ssa()
    };
    let dump = crate::badc_codegen::lower_for(&program, target, opts)
        .unwrap_or_else(|e| panic!("lower ({target:?}): {e:?}"))
        .ssa_dump;
    let head = alloc::format!("; name={name}\n");
    let start = dump
        .find(&head)
        .unwrap_or_else(|| panic!("{target:?}: no `{name}` in the dump"));
    let body = &dump[start + head.len()..];
    let body = body.split("\n; ").next().unwrap_or(body);
    let insts = body
        .lines()
        .map(str::trim_start)
        .filter_map(|l| l.strip_prefix('v'))
        .filter_map(|l| l.split_once(char::is_whitespace))
        .filter_map(|(id, inst)| {
            let text = inst.split("->").next()?.trim();
            Some((id.parse().ok()?, String::from(text)))
        })
        .collect();
    (String::from(body), insts)
}

/// A register of an aggregate argument that holds one constant at every call
/// is that constant in the function: a length bounds a loop, which is unrolled.
/// A register that two calls fill differently is read.
#[cfg(feature = "optimizer")]
#[test]
fn a_constant_in_a_register_of_an_aggregate_reaches_the_function() {
    use crate::Target;
    let pair = "struct s { const long *at; unsigned long long len; };
        __attribute__((noinline)) static long sum(struct s v) {
            long s = 0;
            for (unsigned long long i = 0; i < v.len; i++) s = s * 3 + v.at[i];
            return s;
        }
        long f(const long *p) { return sum((struct s){p, 4}); }
        long g(const long *p, unsigned long long n) { return sum((struct s){p, LEN}); }";
    let one = "struct s { unsigned long long len; };
        __attribute__((noinline)) static long sum(const long *at, struct s v) {
            long s = 0;
            for (unsigned long long i = 0; i < v.len; i++) s = s * 3 + at[i];
            return s;
        }
        long f(const long *p) { return sum(p, (struct s){4}); }
        long g(const long *p, unsigned long long n) { return sum(p, (struct s){LEN}); }";
    for (src, part, target) in [
        (pair, "ParamPart(0, part=1", Target::LinuxX64),
        (pair, "ParamPart(0, part=1", Target::LinuxAarch64),
        (one, "ParamPart(1, part=0", Target::LinuxX64),
        (one, "ParamPart(1, part=0", Target::LinuxAarch64),
        (one, "ParamPart(1, part=0", Target::WindowsX64),
    ] {
        for (len, is_constant) in [("4", true), ("5", false), ("n", false)] {
            let (body, _) = optimized_function(&src.replace("LEN", len), "sum", target);
            let is_read = body.contains(part) || body.contains("Phi {");
            assert_eq!(is_read, !is_constant, "{target:?} {len}: {body}");
        }
    }
}

/// The end of a block-scope object's lifetime is no effect once the objects
/// have their slots: of two stores around it the first one goes, and an arm
/// that it ends becomes a select.
#[cfg(feature = "optimizer")]
#[test]
fn the_end_of_a_lifetime_keeps_no_store_and_no_branch() {
    let src = "struct p { long a, b; };
        void twice(struct p *p, long k) {
            p->a = k;
            { long t[2]; (void)t; }
            p->b = k + 1;
            { long t[2]; (void)t; }
            p->a = k + 2;
        }
        long pick(long a, long b) {
            long r = a;
            if (a < b) { long t[2]; (void)t; r = b + 1; }
            return r;
        }";
    for target in [crate::Target::LinuxX64, crate::Target::LinuxAarch64] {
        let (body, insts) = optimized_function(src, "twice", target);
        let stores = insts.iter().filter(|(_, i)| i.starts_with("Store {"));
        assert_eq!(stores.count(), 2, "{target:?}: {body}");
        let (body, _) = optimized_function(src, "pick", target);
        assert!(body.contains("Select {"), "{target:?}: {body}");
    }
}

/// A `long double` member is copied as its image, 16 bytes wide, and
/// never converted through the F80 / F128 load and store kinds.
#[cfg(feature = "optimizer")]
#[test]
fn a_long_double_member_is_copied_as_its_image() {
    const SRC: &str = "struct ld { int a; int b; long double x; };\n\
        static inline int get_b(struct ld *s) { return s->b; }\n\
        int wide(int i, long double v) {\n\
            struct ld s;\n\
            s.a = i;\n\
            if (i > 2) { s.b = 5; s.x = v; }\n\
            return get_b(&s) + s.a + (int)s.x;\n\
        }\n";
    let converts = |i: &str| i.contains("kind=F80") || i.contains("kind=F128");
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function(SRC, "wide", target);
        assert!(
            !insts.iter().any(|(_, i)| converts(i)),
            "{target:?}: {body}"
        );
    }
}

/// System V AMD64 passes a `long double` in memory and returns it in
/// `st(0)` (3.2.3); AAPCS64 moves it whole in a vector register (6.8.2).
/// Either way the caller passes the address of the argument's image as an
/// aggregate, not a double in an FP argument register, the callee returns
/// the address of its result's image, and neither converts the value.
#[cfg(feature = "optimizer")]
#[test]
fn long_double_crosses_a_call_as_its_image() {
    const SRC: &str = "__attribute__((noinline)) long double f(long double x) { return x * 2; }\n\
        long double g(long double y) { return f(y) + 1; }\n";
    let converts = |i: &str| i.contains("kind=F80") || i.contains("kind=F128");
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function(SRC, "g", target);
        let call = insts
            .iter()
            .find(|(_, i)| i.starts_with("Call {"))
            .unwrap_or_else(|| panic!("{target:?}: no call: {body}"));
        assert!(
            call.1.contains("fp_arg_mask=0x0") && call.1.contains("fp_return=false"),
            "{target:?}: no double rides an FP register: {body}"
        );
        assert!(
            !insts.iter().any(|(_, i)| converts(i)),
            "{target:?}: {body}"
        );
        let (body, insts) = optimized_function(SRC, "f", target);
        let ret = body
            .split("Return(v")
            .nth(1)
            .and_then(|r| r.split(')').next())
            .and_then(|r| r.parse::<u32>().ok());
        assert!(
            insts
                .iter()
                .any(|(v, i)| Some(*v) == ret && i.starts_with("LocalAddr")),
            "{target:?}: the callee returns its result's image: {body}"
        );
    }
}

/// A `long double` constant expression, and its conversion to another
/// arithmetic type, is evaluated at translation time (C17 F.8.2) and calls
/// no routine; under `FENV_ACCESS` on it rounds and raises at execution
/// time (F.8.4).
#[cfg(feature = "optimizer")]
#[test]
fn a_long_double_constant_folds_outside_fenv_access() {
    const SRC: &str = "double third(void) { return 1.0L / 3; }\n\
        int whole(void) { return (int)(2.0L * 3 - 0.5L); }\n\
        long double sum(void) { return -(1.0L + 0x1p-60L); }\n\
        #pragma STDC FENV_ACCESS ON\n\
        double third_at_run_time(void) { return 1.0L / 3; }\n";
    let calls = |insts: &[(u32, String)]| insts.iter().any(|(_, i)| i.starts_with("Call {"));
    for &target in super::ELF_TARGETS {
        for name in ["third", "whole", "sum"] {
            let (body, insts) = optimized_function(SRC, name, target);
            assert!(!calls(&insts), "{target:?}: {name} folds: {body}");
            assert!(
                name != "whole" || body.contains("Imm(5)"),
                "{target:?}: {body}"
            );
        }
        let (body, insts) = optimized_function(SRC, "third_at_run_time", target);
        assert!(calls(&insts), "{target:?}: {body}");
    }
}

/// An inlined callee reads a `long double` parameter's image through the
/// argument's address or from a cell the splice copied the argument into.
/// A cell bound to the argument's address but read with `LoadLocal` was
/// never written, and `pick` read garbage at -O. So every cell a
/// `LoadLocal` reads is written, through its address or directly.
#[cfg(feature = "optimizer")]
#[test]
fn inlined_long_double_parameter_reads_the_argument_copy() {
    const SRC: &str = "static long double pick(int c, long double a, long double b)\n\
        { if (c) return a; return b; }\n\
        long double f(int c, long double *p) { return pick(c, p[0], p[1]); }\n";
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function(SRC, "f", target);
        assert!(
            !insts.iter().any(|(_, i)| i.starts_with("Call {")),
            "{target:?}: pick is inlined: {body}"
        );
        assert!(
            insts.iter().any(|(_, i)| i.starts_with("Load {")),
            "{target:?}: an argument's image is read: {body}"
        );
        let reads = insts
            .iter()
            .filter(|(_, i)| i.starts_with("LoadLocal"))
            .filter_map(|(_, i)| i.split("off=").nth(1)?.split(',').next());
        for off in reads {
            let addr = alloc::format!("LocalAddr({off})");
            let through_addr = |i: &str| {
                insts.iter().any(|(v, a)| {
                    *a == addr
                        && (i.starts_with("Mcpy {")
                            && i.contains(alloc::format!("dst=v{v},").as_str())
                            || i.starts_with("Store {")
                                && i.contains(alloc::format!("addr=v{v},").as_str()))
                })
            };
            let written = insts.iter().any(|(_, i)| {
                through_addr(i)
                    || i.starts_with(alloc::format!("StoreLocal {{ off={off},").as_str())
            });
            assert!(
                written,
                "{target:?}: cell {off} is written before it is read: {body}"
            );
        }
    }
}

/// A call to a function that does not return ends its block whatever
/// expression holds it, at every level: the `return` of a call to a
/// `_Noreturn` function, here one another unit defines. At -O a function of
/// this unit no path of which returns ends the blocks of the calls to it
/// too, in a chain: `die` never returns, so neither does `wrap`, spliced
/// into `via_return`. Each call is followed by the trap, not by a return.
#[cfg(feature = "optimizer")]
#[test]
fn a_call_to_a_function_that_does_not_return_ends_its_block() {
    const SRC: &str = "extern _Noreturn long stop(int);\n\
        static int die(int x) { stop(x); return 1; }\n\
        static long wrap(int x) { long r = die(x); return r + 2; }\n\
        long via_return(int x) { return wrap(x); }\n\
        long declared(int x) { return stop(x) + 3; }\n";
    for &target in super::ELF_TARGETS {
        for name in ["via_return", "declared"] {
            let (body, insts) = optimized_function(SRC, name, target);
            assert!(
                body.contains("terminator Unreachable") && !body.contains("terminator Return"),
                "{target:?}: {name} ends after its call: {body}"
            );
            assert!(
                insts.iter().any(|(_, i)| i.starts_with("Call {")),
                "{target:?}: {name} keeps its call: {body}"
            );
        }
    }
}

/// An always_inline function returning an aggregate it did not build in a
/// local of its own -- its by-value parameter, a global, a pointer's
/// target, a member reached through one -- is inlined: the splice copies
/// the result from the returned address, as for a multi-block body, where
/// it once refused with B4004. A result stored through a pointer takes the
/// same path.
#[cfg(feature = "optimizer")]
#[test]
fn an_always_inline_aggregate_return_from_any_address_is_inlined() {
    const SRC: &str = "#define AI static inline __attribute__((always_inline))\n\
        typedef struct { unsigned long v; } word_t;\n\
        struct holder { int pad; word_t p; };\n\
        word_t global_word;\n\
        AI word_t same(word_t p) { return p; }\n\
        AI word_t global(void) { return global_word; }\n\
        AI word_t through(const word_t *q) { return *q; }\n\
        AI word_t member(struct holder *q) { return q->p; }\n\
        unsigned long via_param(word_t p) { return same(p).v; }\n\
        unsigned long via_global(void) { return global().v; }\n\
        unsigned long via_pointer(const word_t *q) { return through(q).v; }\n\
        unsigned long via_member(struct holder *q) { return member(q).v; }\n\
        void store_through(word_t *d, word_t p) { *d = same(p); }\n";
    for &target in super::ELF_TARGETS {
        for name in [
            "via_param",
            "via_global",
            "via_pointer",
            "via_member",
            "store_through",
        ] {
            let (body, insts) = optimized_function(SRC, name, target);
            assert!(
                !insts.iter().any(|(_, i)| i.starts_with("Call {")),
                "{target:?}: {name} keeps a call: {body}"
            );
        }
    }
}

/// A `long double` conditional merges the addresses of its arms' images,
/// converting neither through the F80 / F128 load and store kinds.
#[cfg(feature = "optimizer")]
#[test]
fn a_long_double_conditional_merges_the_address_of_its_image() {
    const SRC: &str = "long double pick(int c, long double a, double b) { return c ? a : b; }\n";
    let converts = |i: &str| i.contains("kind=F80") || i.contains("kind=F128");
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function(SRC, "pick", target);
        assert!(
            !insts.iter().any(|(_, i)| converts(i)),
            "{target:?}: {body}"
        );
    }
}

/// `-fno-unroll-loops` keeps -O from fully unrolling a constant-trip loop:
/// the loop keeps its header phi, which the default unroll removes.
#[cfg(feature = "optimizer")]
#[test]
fn no_unroll_loops_keeps_a_constant_trip_loop() {
    use crate::{Compiler, NativeOptions, OutputKind};
    const SRC: &str =
        "int sum4(const int *a) { int s = 0; for (int i = 0; i < 4; i++) s += a[i]; return s; }\n";
    let target = super::test_elf_target();
    let phis = |unroll_loops: bool| {
        let opts = crate::CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true);
        let program = Compiler::with_options(String::from(SRC), target, opts)
            .compile()
            .unwrap();
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            unroll_loops,
            ..NativeOptions::new().with_optimize().with_dump_ssa()
        };
        let dump = crate::badc_codegen::lower_for(&program, target, opts)
            .unwrap()
            .ssa_dump;
        let start = dump
            .find("; name=sum4\n")
            .unwrap_or_else(|| panic!("{dump}"));
        let body = &dump[start + "; name=sum4\n".len()..];
        let body = body.split("\n; ").next().unwrap_or(body);
        (body.matches("Phi {").count(), body.to_string())
    };
    let (unrolled, body) = phis(true);
    assert_eq!(unrolled, 0, "{body}");
    let (kept, body) = phis(false);
    assert!(kept > 0, "{body}");
}

/// Scalar promotion runs in every function holding an aggregate: a struct
/// copied in from a pointer and read by field is split and lifted where
/// neither the inliner nor the unroller changed the function.
#[cfg(feature = "optimizer")]
#[test]
fn block_copy_from_a_pointer_splits_without_an_inline() {
    const SRC: &str = "struct p { long a, b; };\n\
        long from_ptr(struct p *p) { struct p t = *p; return t.a + t.b; }\n";
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function_full_pool(SRC, "from_ptr", target);
        assert!(
            !insts
                .iter()
                .any(|(_, i)| i.starts_with("Mcpy") || i.starts_with("LocalAddr")),
            "{target:?}: the local keeps no storage: {body}"
        );
        let param = insts
            .iter()
            .find(|(_, i)| i.starts_with("ParamRef(0"))
            .map(|(id, _)| *id)
            .expect("the parameter");
        let through = alloc::format!("Load {{ addr=v{param}, ");
        assert_eq!(
            insts
                .iter()
                .filter(|(_, i)| i.starts_with(&through))
                .count(),
            2,
            "{target:?}: both fields are read through the pointer: {body}"
        );
    }
}

/// A compound literal assigned through a pointer is built in a temporary
/// and copied out: the split temporary's copy stores each member through
/// the pointer, and the temporary goes.
#[cfg(feature = "optimizer")]
#[test]
fn literal_assigned_through_a_pointer_stores_its_members() {
    const SRC: &str = "struct p { long a, b; };\n\
        void literal_ptr(struct p *p, long x) { *p = (struct p){x, 7}; }\n";
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function_full_pool(SRC, "literal_ptr", target);
        assert!(
            !insts
                .iter()
                .any(|(_, i)| i.starts_with("Mcpy") || i.starts_with("LocalAddr")),
            "{target:?}: no temporary: {body}"
        );
        let id_of = |head: &str| {
            insts
                .iter()
                .find(|(_, i)| i.starts_with(head))
                .map(|(id, _)| *id)
                .unwrap_or_else(|| panic!("{target:?}: no `{head}`: {body}"))
        };
        let (dst, x, seven) = (id_of("ParamRef(0"), id_of("ParamRef(1"), id_of("Imm(7)"));
        for (disp, value) in [(0, x), (8, seven)] {
            let want =
                alloc::format!("Store {{ addr=v{dst}, disp={disp}, value=v{value}, kind=I64 }}");
            assert!(
                insts.iter().any(|(_, i)| *i == want),
                "{target:?}: `{want}` missing: {body}"
            );
        }
    }
}

/// A struct assigned from another automatic struct: both objects split,
/// the copy between them becomes the fields' values, and neither keeps
/// storage.
#[cfg(feature = "optimizer")]
#[test]
fn copy_between_two_locals_keeps_neither_in_memory() {
    const SRC: &str = "struct p { long a, b; };\n\
        long local_copy(long x, long y) {\n\
            struct p t = {x, y};\n\
            struct p u = t;\n\
            return u.a + u.b;\n\
        }\n";
    let memory = ["LocalAddr", "Mcpy", "Load {", "Store {"];
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function_full_pool(SRC, "local_copy", target);
        assert!(
            !insts
                .iter()
                .any(|(_, i)| memory.iter().any(|h| i.starts_with(h))),
            "{target:?}: no memory access remains: {body}"
        );
    }
}

/// An aggregate holding an array, or of more cells than the usable GPR
/// file on either target, stays in memory: the field splitter declines
/// it and its initializer keeps writing memory. The initializer writes
/// the destination and no copy follows, since the temporary the walker
/// staged is written whole in the block that copied it.
#[cfg(feature = "optimizer")]
#[test]
fn size_bound_keeps_the_object_in_memory() {
    const SRC: &str = "struct arr { long a[2]; };\n\
        struct q4 { long a, b, c, d; };\n\
        struct wide { struct q4 a, b, c, d, e, f, g, h; };\n\
        void array_member_copy(struct arr *out, long x) {\n\
            struct arr s = {{x, x + 5}};\n\
            *out = s;\n\
        }\n\
        void wide_copy(struct wide *out, long x) {\n\
            struct wide w = {.a.a = x, .h.d = x + 1};\n\
            *out = w;\n\
        }\n";
    for &target in super::ELF_TARGETS {
        for name in ["array_member_copy", "wide_copy"] {
            let (body, insts) = optimized_function(SRC, name, target);
            let param = insts
                .iter()
                .find(|(_, i)| i.starts_with("ParamRef(0"))
                .map(|(id, _)| *id)
                .expect("the pointer");
            assert!(
                !insts.iter().any(|(_, i)| i.starts_with("Mcpy {")),
                "{target:?}: {name} keeps a copy: {body}"
            );
            let writes = alloc::format!("v{param},");
            assert!(
                insts.iter().any(|(_, i)| {
                    (i.starts_with("Store {") || i.starts_with("Mzero {")) && i.contains(&writes)
                }),
                "{target:?}: {name} writes the destination: {body}"
            );
        }
    }
}

/// A frame object whose addresses only write it and that no load reads
/// holds nothing anyone observes: the zero fill and the stores of the
/// `vzipq_s8` pair's temporary go once the copy out reads the stored
/// values. One whose address reaches a call keeps them, the
/// callee reading it.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn writes_to_an_object_nothing_reads_go() {
    const SRC: &str = "#include <arm_neon.h>\n\
        void sink(int8x16x2_t *);\n\
        void q(int8x16x2_t *out, const int8x16_t *a, const int8x16_t *b) {\n\
            *out = vzipq_s8(*a, *b);\n\
        }\n\
        void r(const int8x16_t *a) { int8x16x2_t p = vzipq_s8(*a, *a); sink(&p); }\n";
    let target = crate::Target::LinuxAarch64;
    let writes = |name: &str| {
        let (body, insts) = optimized_function_full_pool(SRC, name, target);
        let n = (insts.iter())
            .filter(|(_, i)| {
                i.starts_with("Mzero") || i.starts_with("StoreLocal") || i.starts_with("Mcpy")
            })
            .count();
        (n, body)
    };
    let (n, body) = writes("q");
    assert_eq!(n, 0, "q writes its temporary: {body}");
    let (n, body) = writes("r");
    assert!(n > 0, "r drops the writes the callee reads: {body}");
}

/// A vector held in a register still folds against its constant template:
/// a lane read past an insert of another lane reads the template's lane,
/// and an array element stored from such a vector holds the template's
/// bytes, so the function returns a constant.
#[cfg(feature = "optimizer")]
#[test]
fn a_vector_value_folds_against_its_template() {
    const SRC: &str = "typedef unsigned int u32x4 __attribute__((vector_size(16)));\n\
        typedef unsigned char u8x16 __attribute__((vector_size(16)));\n\
        int f(void) {\n\
            u32x4 v = {1, 2, 3, 4};\n\
            v[2] = 30000;\n\
            u8x16 a = {1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16};\n\
            u8x16 arr[2] = {a, a};\n\
            return v[0] + v[1] + v[2] + v[3] + ((unsigned char *)&arr[1])[15];\n\
        }\n";
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function_full_pool(SRC, "f", target);
        assert!(
            !insts
                .iter()
                .any(|(_, i)| i.starts_with("VecExtract") || i.starts_with("LoadLocal")),
            "{target:?}: the reads fold: {body}"
        );
    }
}

/// A broadcast writes no memory: lane reads of a vector copied from its
/// constant template fold to the template's bytes past the all-ones splat
/// `~` takes on x86-64, which cleared the known slot contents when it was
/// not counted a pure value.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_splat_keeps_a_template_copy_known() {
    const SRC: &str = "typedef unsigned char u8 __attribute__((vector_size(16)));\n\
        u8 g;\n\
        int f(void) {\n\
            u8 a = {128, 255, 0, 1, 127, 5, 251, 3, 3, 9, 247, 100, 156, 0, 7, 8};\n\
            g = ~a;\n\
            return a[1] + a[4];\n\
        }\n";
    let target = crate::Target::LinuxX64;
    let (body, insts) = optimized_function_full_pool(SRC, "f", target);
    assert!(
        insts
            .iter()
            .any(|(_, i)| i.starts_with("VecSplat") || i.starts_with("VecConst"))
            && !insts
                .iter()
                .any(|(_, i)| i.starts_with("LoadLocal") && i.contains("U8")),
        "{target:?}: the lane reads fold past the splat: {body}"
    );
}

/// An aggregate whose reads an earlier pass forwarded, with its writes
/// dropped, holds only loads nothing reads: the split gives up its storage
/// with them, and no load of a frame slot is left for the frame to keep
/// but the volatile object's own.
#[cfg(feature = "optimizer")]
#[test]
fn forwarded_aggregate_leaves_no_slot_load() {
    const SRC: &str = "struct p { long a, b; };\n\
        long pair(long x, long y) { struct p t = {x, y}; return t.a + t.b; }\n\
        long vcopy(struct p *out, long x) {\n\
            volatile struct p v = {x, x + 1};\n\
            struct p w = v;\n\
            *out = v;\n\
            return w.a + w.b;\n\
        }\n";
    for &target in super::ELF_TARGETS {
        for name in ["pair", "vcopy"] {
            let (body, insts) = optimized_function_full_pool(SRC, name, target);
            assert!(
                !insts
                    .iter()
                    .any(|(_, i)| i.starts_with("LoadLocal { off=-") && !i.contains("volatile")),
                "{target:?}: {name} keeps no slot load: {body}"
            );
        }
    }
}

/// `(off, disp)` of a `LoadLocal` / `StoreLocal` (as `head`) in dump text.
fn slot_access(inst: &str, head: &str) -> Option<(String, String)> {
    let fields = inst.strip_prefix(head)?.strip_prefix(" {")?;
    let field = |name: &str| {
        fields
            .split([',', ' ', '}'])
            .find_map(|f| f.strip_prefix(name))
            .map(String::from)
    };
    Some((field("off=")?, field("disp=").unwrap_or_default()))
}

/// The read slot loads of a dump whose bytes a `StoreLocal` earlier in
/// the block, with no call between, wrote: re-reads left unforwarded.
fn unforwarded_rereads(body: &str) -> Vec<String> {
    let read = |id: &str| {
        let operand = alloc::format!("v{id}");
        body.lines().map(str::trim_start).any(|l| {
            let text = match l.split_once(char::is_whitespace) {
                Some((head, text)) if head.starts_with('v') => text,
                _ => l,
            };
            text.split(|c: char| !c.is_ascii_alphanumeric())
                .any(|t| t == operand)
        })
    };
    let mut stored = Vec::new();
    let mut left = Vec::new();
    for line in body.lines().map(str::trim_start) {
        if line.starts_with("block ") {
            stored.clear();
        }
        let Some((id, rest)) = line
            .strip_prefix('v')
            .and_then(|l| l.split_once(char::is_whitespace))
        else {
            continue;
        };
        let inst = rest.split("->").next().unwrap_or("").trim();
        if inst.starts_with("Call") || inst.starts_with("Intrinsic") {
            stored.clear();
        } else if let Some(at) = slot_access(inst, "StoreLocal") {
            stored.push(at);
        } else if let Some(at) = slot_access(inst, "LoadLocal")
            && stored.contains(&at)
            && read(id)
        {
            left.push(alloc::format!("v{id} {inst}"));
        }
    }
    left
}

/// A field stored and read back in one block, and one read twice around
/// a load through it, forward in a frame with alloca and in a by-value
/// parameter holding a union, whose slot the prologue fills.
#[cfg(feature = "optimizer")]
#[test]
fn slot_fields_forward_in_alloca_frames_and_by_value_parameters() {
    const SRC: &str = "typedef unsigned long long u64;\n\
        void keep(void *);\n\
        struct F { u64 a, b, c, d; };\n\
        u64 with_alloca(int n) {\n\
            struct F s = {0}; keep(&s);\n\
            char *q = __builtin_alloca(n); keep(q);\n\
            u64 t = 0;\n\
            for (int i = 0; i < n; i++) {\n\
                s.a += i; s.b += s.a; s.c += s.b; s.d += s.c; t += s.d;\n\
            }\n\
            return t;\n\
        }\n\
        typedef struct { union { void *ptr; double d; int i; } u; long tag; } V;\n\
        long param_loop(V v, int n) {\n\
            keep(&v);\n\
            long t = 0;\n\
            for (int i = 0; i < n; i++) { v.u.i += i; v.tag += v.u.i; t += v.tag; }\n\
            return t;\n\
        }\n\
        long twice(V v) {\n\
            keep(&v);\n\
            unsigned char *p = v.u.ptr;\n\
            long r = p[17] & 1;\n\
            unsigned char *q = v.u.ptr;\n\
            return r + q[3] + v.tag;\n\
        }\n";
    for &target in super::ELF_TARGETS {
        for name in ["with_alloca", "param_loop"] {
            let (body, _) = optimized_function(SRC, name, target);
            let left = unforwarded_rereads(&body);
            assert!(
                left.is_empty(),
                "{target:?}: {name} re-reads {left:?}: {body}"
            );
        }
        let (body, insts) = optimized_function(SRC, "twice", target);
        let ptr_reads: Vec<u32> = insts
            .iter()
            .filter(|(_, i)| slot_access(i, "LoadLocal").is_some_and(|(_, d)| d.is_empty()))
            .map(|(id, _)| *id)
            .collect();
        let through = |id: u32| {
            let addr = alloc::format!("addr=v{id},");
            insts
                .iter()
                .any(|(_, i)| i.starts_with("Load {") && i.contains(&addr))
        };
        let used: Vec<u32> = ptr_reads
            .iter()
            .copied()
            .filter(|&id| through(id))
            .collect();
        assert_eq!(
            used.len(),
            1,
            "{target:?}: twice reads `v.u.ptr` through {used:?}: {body}"
        );
    }
}

/// Block copies into, out of and within automatic aggregates, one shape per
/// function, for the tests below.
const BLOCK_COPY_SHAPES: &str = r#"
struct P { long a, b; };
union U { long l; int i; };
long union_one_width(long x) { union U u; u.l = x; union U v = u; return v.l; }
long union_two_widths(union U *out, long x) {
    union U u; u.l = x; u.i = 5; *out = u; return u.l & 0xffffffff;
}
struct B { unsigned a : 3, b : 5; unsigned c : 12; long d; };
void bitfield_copy(struct B *out, long x) {
    struct B t = {.a = 5, .b = 17, .d = x}; t.c = (unsigned)x & 0xfff; *out = t;
}
struct C { char c; long l; };
void padded_copy(struct C *out, long x) { *out = (struct C){(char)x, x * 3}; }
struct F { long n; long tail[]; };
void fam_copy(struct F *out, long x) { struct F f; f.n = x; *out = f; }
long self_assign(long x, long y) { struct P t = {x, y}; t = t; return t.a - t.b; }
struct R { struct P p1, p2; };
long member_copy(long x, long y) {
    struct R r = {{x, y}, {y, x}};
    r.p1 = r.p2; r.p2.a = 1;
    return r.p1.a * 10 + r.p1.b + r.p2.a * 100;
}
__attribute__((noinline)) static void clobber(struct P *p) { p->a = -1; p->b = -2; }
long escape_after_copy(struct P *out, long x) {
    struct P t = {x, 2 * x}; *out = t; clobber(&t); return t.a + t.b;
}
__attribute__((noinline)) static long take(struct P v) { return v.a * 3 + v.b; }
long by_value_arg(struct P *out, long x) { struct P t = {x, 4}; *out = t; return take(t); }
struct L { long a, b, c; };
struct L make_large(long x) { struct L t = {x, 1, 2}; t.c += x; return t; }
static inline struct L make_large_inl(long x) { struct L t = {x, 3, 4}; return t; }
long large_return_inlined(long x) { struct L l = make_large_inl(x); return l.a + l.b + l.c; }
struct W { long v; };
static inline struct W wrap(long x) { struct W w = {x}; return w; }
long use_wrap(long x) { struct W a = wrap(x); struct W b = a; return b.v + 1; }
typedef long jmp_buf[8];
int setjmp(jmp_buf);
void longjmp(jmp_buf, int);
static jmp_buf jb;
long copy_across_setjmp(struct P *out, long x) {
    struct P t = {x, 5};
    if (setjmp(jb)) { *out = t; return out->a + out->b; }
    longjmp(jb, 1);
    return -1;
}
long vla_copy(struct P *p, long n) {
    char buf[n]; buf[n - 1] = 3;
    struct P t = *p; t.b += buf[n - 1]; struct P u = t;
    return u.a + u.b;
}
long from_ptr(struct P *p) { struct P t = *p; return t.a + t.b; }
"#;

/// [`optimized_function`] over the full register pool: the register budget
/// the split is admitted under does not follow the pressure caps.
pub(super) fn optimized_function_full_pool(
    src: &str,
    name: &str,
    target: crate::Target,
) -> (String, alloc::vec::Vec<(u32, String)>) {
    crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(usize::MAX, usize::MAX, || {
        optimized_function(src, name, target)
    })
}

/// An address a load folds into its displacement is left unread and
/// unemitted; it holds no register and no slot, also under two registers
/// per bank, where a placed one takes a slot no emitted value shares.
#[cfg(feature = "optimizer")]
#[test]
fn an_unemitted_value_takes_no_place() {
    const SRC: &str = "struct node { long pad[7]; int *count; };\n\
        long f(struct node **v, long a, long b, long c) {\n\
            struct node *n = v[9];\n\
            return a * b + c + *n->count + a + b + c;\n\
        }\n";
    for &target in super::ELF_TARGETS {
        let (body, _) = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(2, 2, || {
            optimized_function(SRC, "f", target)
        });
        let folded: Vec<&str> = body
            .lines()
            .filter(|l| l.contains("BinopI { op=add,") && l.contains("rhs_imm=56 }"))
            .collect();
        assert!(!folded.is_empty(), "{target:?}: no folded address: {body}");
        assert!(
            body.contains("disp=56, kind=I64") && folded.iter().all(|l| l.ends_with("-> -")),
            "{target:?}: {body}"
        );
    }
}

/// The id of the first instruction whose text starts with `head`.
fn inst_id(insts: &[(u32, String)], head: &str, body: &str) -> u32 {
    insts
        .iter()
        .find(|(_, i)| i.starts_with(head))
        .map(|(id, _)| *id)
        .unwrap_or_else(|| panic!("no `{head}`: {body}"))
}

/// Whether some instruction's text starts with one of `heads`.
fn has_inst(insts: &[(u32, String)], heads: &[&str]) -> bool {
    insts
        .iter()
        .any(|(_, i)| heads.iter().any(|h| i.starts_with(h)))
}

/// `(disp, kind, value)` of each store through the address `addr`.
fn stores_through(insts: &[(u32, String)], addr: u32) -> Vec<(i64, String, u32)> {
    let head = alloc::format!("Store {{ addr=v{addr}, ");
    insts
        .iter()
        .filter_map(|(_, i)| {
            let rest = i.strip_prefix(&head)?;
            let field = |name: &str| {
                rest.split(", ")
                    .find_map(|f| f.trim_end_matches(" }").strip_prefix(name))
            };
            Some((
                field("disp=")?.parse().ok()?,
                String::from(field("kind=")?),
                field("value=v")?.parse().ok()?,
            ))
        })
        .collect()
}

/// The `(disp, kind)` pairs of `stores`.
fn store_shape(stores: &[(i64, String, u32)]) -> Vec<(i64, &str)> {
    stores.iter().map(|(d, k, _)| (*d, k.as_str())).collect()
}

/// A copy transfers the object representation: a union written at two
/// widths holds the narrower store merged into the wider one, which the
/// copy stores as one word, and one read at one width becomes the value
/// stored in it.
#[cfg(feature = "optimizer")]
#[test]
fn copy_of_a_union_read_at_two_widths_keeps_its_bytes() {
    for &target in super::ELF_TARGETS {
        let (body, insts) =
            optimized_function_full_pool(BLOCK_COPY_SHAPES, "union_two_widths", target);
        let out = inst_id(&insts, "ParamRef(0", &body);
        let stores = stores_through(&insts, out);
        assert_eq!(store_shape(&stores), [(0, "I64")], "{target:?}: {body}");
        assert!(
            !has_inst(&insts, &["Mcpy", "LocalAddr"]),
            "{target:?}: {body}"
        );
        let (body, insts) =
            optimized_function_full_pool(BLOCK_COPY_SHAPES, "union_one_width", target);
        let x = inst_id(&insts, "ParamRef(0", &body);
        assert!(
            !has_inst(&insts, &["Mcpy", "LocalAddr", "Load {", "Store {"])
                && body.contains(&alloc::format!("Return(v{x})")),
            "{target:?}: {body}"
        );
    }
}

/// A structure whose first member is a union moves through its register
/// parts: a call's result, a member update read at the union's narrower
/// member, and the return leave it no frame object.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn an_aggregate_holding_a_union_moves_through_its_registers() {
    const SRC: &str = "typedef union { int i; double d; void *p; } U;\n\
typedef struct { U u; long tag; } V;\n\
V call(V f, int n);\n\
V run(V *sp, int k) {\n\
    V r = call(sp[-1], k);\n\
    if ((int)r.tag == 6) return sp[0];\n\
    r.u.i += k;\n\
    return r;\n\
}\n";
    for target in [crate::Target::LinuxX64, crate::Target::LinuxAarch64] {
        let (body, insts) = optimized_function_full_pool(SRC, "run", target);
        assert!(
            !has_inst(&insts, &["Mcpy", "LocalAddr"]),
            "{target:?}: {body}"
        );
    }
}

/// A split object copied out stores each field and each byte its
/// initializer wrote: a bitfield storage unit with the padding the
/// initializer zeroed beside it as one word, and a `char` with its zeroed
/// padding as the `char` zero-extended.
#[cfg(feature = "optimizer")]
#[test]
fn copied_bitfields_and_padding_carry_the_bytes_their_initializer_wrote() {
    for &target in super::ELF_TARGETS {
        let (body, insts) =
            optimized_function_full_pool(BLOCK_COPY_SHAPES, "bitfield_copy", target);
        let out = inst_id(&insts, "ParamRef(0", &body);
        let x = inst_id(&insts, "ParamRef(1", &body);
        let stores = stores_through(&insts, out);
        assert_eq!(
            store_shape(&stores),
            [(0, "I64"), (8, "I64")],
            "{target:?}: {body}"
        );
        assert_eq!(stores[1].2, x, "{target:?}: the long member: {body}");
        assert!(
            !has_inst(&insts, &["Mcpy", "LocalAddr"]),
            "{target:?}: {body}"
        );

        let (body, insts) = optimized_function_full_pool(BLOCK_COPY_SHAPES, "padded_copy", target);
        let out = inst_id(&insts, "ParamRef(0", &body);
        let stores = stores_through(&insts, out);
        assert_eq!(
            store_shape(&stores),
            [(0, "I64"), (8, "I64")],
            "{target:?}: {body}"
        );
        assert!(
            insts
                .iter()
                .any(|(id, i)| *id == stores[0].2 && i.contains("op=and") && i.contains("=255 ")),
            "{target:?}: the padding beside the char is stored as zero: {body}"
        );
        assert!(
            !has_inst(&insts, &["Mcpy", "LocalAddr"]),
            "{target:?}: {body}"
        );
    }
}

/// A bit-field of a packed aggregate no 1-, 2-, 4-, 8- or 16-byte window fits
/// is reached in power-of-two pieces inside the object: a read, a store and
/// an update of a field spanning most of a 3-, 5-, 6- or 7-byte aggregate,
/// or reaching the 9th or 17th byte from bit 1, load and store only the
/// aggregate's bytes. The MS layout of the PE
/// targets gives each field a whole unit of its type, which its accesses
/// stay inside as well.
#[test]
fn packed_bitfield_accesses_stay_inside_the_object() {
    use crate::Target;
    use crate::badc_codegen::ir::{BinOp, Inst, LoadKind, StoreKind};
    // (tag, members, size in the GNU layout, size in the MS one)
    const SHAPES: &[(&str, &str, u32, u32)] = &[
        ("t3", "int f : 22;", 3, 4),
        ("t5", "long long f : 36;", 5, 8),
        ("t6", "long long f : 44;", 6, 8),
        ("t7", "long long f : 52;", 7, 8),
        ("u3", "unsigned char c : 4; int f : 20;", 3, 5),
        ("p7", "unsigned char c; unsigned long long f : 48;", 7, 9),
        (
            "n9",
            "unsigned char c : 1; unsigned long long f : 64; unsigned char d : 7;",
            9,
            10,
        ),
        (
            "w17",
            "unsigned char c : 1; unsigned __int128 f : 128; unsigned char d : 7;",
            17,
            18,
        ),
    ];
    let mut src = alloc::string::String::from("#pragma pack(push, 1)\n");
    for (name, members, ..) in SHAPES {
        src += &alloc::format!(
            "struct {name} {{ {members} }};\n\
             long long get_{name}(struct {name} *p) {{ return p->f; }}\n\
             void set_{name}(struct {name} *p, long long v) {{ p->f = v; }}\n\
             void inc_{name}(struct {name} *p) {{ p->f += 3; }}\n"
        );
    }
    src += "#pragma pack(pop)\n";
    let load_bytes = |k: LoadKind| match k {
        LoadKind::I8 | LoadKind::U8 => 1,
        LoadKind::I16 | LoadKind::U16 => 2,
        LoadKind::I32 | LoadKind::U32 | LoadKind::F32 => 4,
        _ => 8,
    };
    let store_bytes = |k: StoreKind| match k {
        StoreKind::I8 => 1,
        StoreKind::I16 => 2,
        StoreKind::I32 | StoreKind::F32 => 4,
        _ => 8,
    };
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let program = crate::Compiler::with_options(
            src.clone(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        for &(name, _, gnu, ms) in SHAPES {
            let size = if target.ms_layout() { ms } else { gnu };
            for f in ["get", "set", "inc"].map(|op| alloc::format!("{op}_{name}")) {
                let func = funcs.iter().find(|g| g.name == f).expect("function");
                // The byte offset an address adds to the struct pointer.
                let offset = |mut v: u32| {
                    let mut off = 0i64;
                    while let Inst::BinopI {
                        op: BinOp::Add,
                        lhs,
                        rhs_imm,
                    } = func.insts[v as usize]
                    {
                        off += rhs_imm;
                        v = lhs;
                    }
                    off
                };
                let accesses = func.insts.iter().filter_map(|i| match *i {
                    Inst::Load {
                        addr, disp, kind, ..
                    } => Some((offset(addr) + i64::from(disp), load_bytes(kind))),
                    Inst::Store {
                        addr, disp, kind, ..
                    } => Some((offset(addr) + i64::from(disp), store_bytes(kind))),
                    _ => None,
                });
                let mut seen = 0;
                for (at, bytes) in accesses {
                    seen += 1;
                    assert!(
                        at >= 0 && at + bytes <= i64::from(size),
                        "{target:?} {f}: {bytes} bytes at {at} in a {size}-byte object"
                    );
                }
                assert!(seen > 0, "{target:?} {f}: no access");
            }
        }
    }
}

/// A named address space after the `*` of a pointer to an array qualifies
/// that pointer object, so reading or writing the pointer rides the
/// segment and the array's elements do not: through a typedef, spelled
/// out, two-dimensional, variable-length, and as a global.
#[test]
fn a_segment_on_a_pointer_to_an_array_rides_that_pointer() {
    use crate::badc_codegen::ir::{AsmSeg, Inst};
    const SRC: &str = "typedef int A[4];\n\
        int a1(A *__seg_gs *pp) { return (**pp)[1]; }\n\
        int a2(A *__seg_fs *pp) { return (**pp)[1]; }\n\
        int a3(int (*__seg_gs *pp)[2][3]) { return (**pp)[1][2]; }\n\
        int a4(int n, int (*__seg_gs *pp)[n]) { return (**pp)[1]; }\n\
        extern A *__seg_gs g;\n\
        int a5(void) { return (*g)[1]; }\n\
        void a6(A *__seg_fs *pp, A *q) { *pp = q; }\n";
    let program = crate::Compiler::with_options(
        SRC.into(),
        crate::Target::LinuxX64,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &program,
        crate::Target::LinuxX64,
        true,
        true,
    )
    .expect("ssa");
    for (name, want) in [
        ("a1", AsmSeg::Gs),
        ("a2", AsmSeg::Fs),
        ("a3", AsmSeg::Gs),
        ("a4", AsmSeg::Gs),
        ("a5", AsmSeg::Gs),
        ("a6", AsmSeg::Fs),
    ] {
        let func = funcs.iter().find(|g| g.name == name).expect("function");
        let seg = (func.insts.iter())
            .filter(|i| {
                matches!(i, Inst::SegLoad { seg, .. } | Inst::SegStore { seg, .. } if *seg == want)
            })
            .count();
        assert_eq!(seg, 1, "{name}: {:?}", func.insts);
    }
}

/// A bit-field in a unit wider than 8 bytes is read, written and updated
/// through its named address space, every piece of the unit riding the
/// segment. A 128-bit value read there is rejected, as any 128-bit access
/// in a named address space is.
#[test]
fn wide_bitfield_unit_rides_its_named_address_space() {
    use crate::badc_codegen::ir::{AsmSeg, Inst};
    const SRC: &str = "struct v { __int128 f : 100; __int128 g : 20; };\n\
        int get(struct v __seg_gs *p) { return p->g; }\n\
        void set(struct v __seg_gs *p, int x) { p->g = x; }\n\
        void inc(struct v __seg_gs *p) { p->g += 3; }\n";
    let compile = |src: &str| {
        let program = crate::Compiler::with_options(
            src.into(),
            crate::Target::LinuxX64,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            crate::Target::LinuxX64,
            true,
            true,
        )
    };
    let funcs = compile(SRC).expect("ssa");
    for (name, writes) in [("get", false), ("set", true), ("inc", true)] {
        let func = funcs.iter().find(|g| g.name == name).expect("function");
        let count = |want: fn(&Inst) -> bool| func.insts.iter().filter(|i| want(i)).count();
        let seg_loads = count(|i| {
            matches!(
                i,
                Inst::SegLoad {
                    seg: AsmSeg::Gs,
                    ..
                }
            )
        });
        let seg_stores = count(|i| {
            matches!(
                i,
                Inst::SegStore {
                    seg: AsmSeg::Gs,
                    ..
                }
            )
        });
        let plain = count(|i| matches!(i, Inst::Load { .. } | Inst::Store { .. }));
        assert!(
            seg_loads > 0 && (seg_stores > 0) == writes && plain == 0,
            "{name}: {seg_loads} segment loads, {seg_stores} segment stores, {plain} plain"
        );
    }
    let err = compile(
        "struct v { __int128 f : 100; };\n\
         __int128 get(struct v __seg_gs *p) { return p->f; }\n",
    )
    .expect_err("a 128-bit read in a named address space is rejected");
    assert!(
        alloc::format!("{err}").contains("128-bit access in a named address space"),
        "{err}"
    );
}

/// The flexible array member is ignored by an assignment (C99 6.7.2.1p16):
/// the copy out of a split object writes the named member alone.
#[cfg(feature = "optimizer")]
#[test]
fn flexible_array_member_copy_writes_the_named_member_only() {
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function_full_pool(BLOCK_COPY_SHAPES, "fam_copy", target);
        let out = inst_id(&insts, "ParamRef(0", &body);
        let x = inst_id(&insts, "ParamRef(1", &body);
        assert_eq!(
            stores_through(&insts, out),
            [(0, String::from("I64"), x)],
            "{target:?}: {body}"
        );
        assert!(
            !has_inst(&insts, &["Mcpy", "LocalAddr"]),
            "{target:?}: {body}"
        );
    }
}

/// An assignment of an object to itself changes nothing and goes; a copy
/// between two members of one object keeps the object and its block copy.
#[cfg(feature = "optimizer")]
#[test]
fn self_assignment_goes_and_a_copy_inside_one_object_stays() {
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function_full_pool(BLOCK_COPY_SHAPES, "self_assign", target);
        assert!(
            !has_inst(&insts, &["Mcpy", "LocalAddr", "Load {", "Store {"]),
            "{target:?}: {body}"
        );
        let (body, insts) = optimized_function_full_pool(BLOCK_COPY_SHAPES, "member_copy", target);
        assert_eq!(
            insts
                .iter()
                .filter(|(_, i)| i.starts_with("Mcpy {") && i.contains("size=16"))
                .count(),
            1,
            "{target:?}: {body}"
        );
    }
}

/// An object a call writes after the copy keeps its storage, and its copy
/// out stays a block copy.
#[cfg(feature = "optimizer")]
#[test]
fn copy_out_of_an_object_a_call_reaches_stays_a_block_copy() {
    for &target in super::ELF_TARGETS {
        let (body, insts) =
            optimized_function_full_pool(BLOCK_COPY_SHAPES, "escape_after_copy", target);
        let out = inst_id(&insts, "ParamRef(0", &body);
        let copy = alloc::format!("Mcpy {{ dst=v{out}, ");
        assert!(
            has_inst(&insts, &[copy.as_str()]) && has_inst(&insts, &["LocalAddr("]),
            "{target:?}: {body}"
        );
    }
}

/// An object passed by value reaches the call through a copy into the
/// call's argument temporary, so it splits: the copy out and the temporary
/// take its fields, and no block copy is left. The temporary goes as well:
/// the call takes the fields as the parts of its registers.
#[cfg(feature = "optimizer")]
#[test]
fn an_object_passed_by_value_splits_into_the_argument_copy() {
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function_full_pool(BLOCK_COPY_SHAPES, "by_value_arg", target);
        let out = inst_id(&insts, "ParamRef(0", &body);
        assert!(!has_inst(&insts, &["Mcpy"]), "{target:?}: {body}");
        assert_eq!(
            store_shape(&stores_through(&insts, out)),
            [(0, "I64"), (8, "I64")],
            "{target:?}: {body}"
        );
        let temp_stores = insts
            .iter()
            .filter(|(_, i)| i.starts_with("StoreLocal"))
            .count();
        assert_eq!(temp_stores, 0, "{target:?}: {body}");
        assert!(has_inst(&insts, &["AggParts {"]), "{target:?}: {body}");
    }
}

/// A split object returned in memory of the caller, whose address comes as
/// the first argument on x86-64 and in x8 on AArch64, writes its fields
/// there. The inlined returns -- one word wide, which
/// `passes::struct_return_reg` forwards, and three words -- leave no memory
/// access.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn struct_returns_of_split_objects_leave_no_block_copy() {
    for target in [crate::Target::LinuxX64, crate::Target::LinuxAarch64] {
        let (body, insts) = optimized_function_full_pool(BLOCK_COPY_SHAPES, "make_large", target);
        let result = insts
            .iter()
            .find_map(|(_, i)| {
                i.strip_prefix("Store { addr=v")?
                    .split(',')
                    .next()?
                    .parse::<u32>()
                    .ok()
            })
            .unwrap_or_else(|| panic!("{target:?}: no store: {body}"));
        let stores = stores_through(&insts, result);
        assert_eq!(
            store_shape(&stores),
            [(0, "I64"), (8, "I64"), (16, "I64")],
            "{target:?}: {body}"
        );
        assert!(
            !has_inst(&insts, &["Mcpy", "LocalAddr"])
                && insts
                    .iter()
                    .filter(|(_, i)| i.starts_with("Store {"))
                    .count()
                    == 3,
            "{target:?}: {body}"
        );
        for name in ["large_return_inlined", "use_wrap"] {
            let (body, insts) = optimized_function_full_pool(BLOCK_COPY_SHAPES, name, target);
            assert!(
                !has_inst(&insts, &["Mcpy", "LocalAddr", "Load {", "Store {"]),
                "{target:?}: {name}: {body}"
            );
        }
    }
}

/// An object initialized before a setjmp call and copied out after its
/// second return is not modified between the two (C99 7.13.2.1p3), so it
/// splits and the copy stores its fields' values.
#[cfg(feature = "optimizer")]
#[test]
fn copy_across_setjmp_stores_the_split_fields() {
    for &target in super::ELF_TARGETS {
        let (body, insts) =
            optimized_function_full_pool(BLOCK_COPY_SHAPES, "copy_across_setjmp", target);
        let out = inst_id(&insts, "ParamRef(0", &body);
        let x = inst_id(&insts, "ParamRef(1", &body);
        let stores = stores_through(&insts, out);
        assert_eq!(
            store_shape(&stores),
            [(0, "I64"), (8, "I64")],
            "{target:?}: {body}"
        );
        assert!(
            stores[0].2 == x
                && insts
                    .iter()
                    .any(|(id, i)| *id == stores[1].2 && i == "Imm(5)"),
            "{target:?}: {body}"
        );
        assert!(
            !has_inst(&insts, &["Mcpy", "LocalAddr"]),
            "{target:?}: {body}"
        );
    }
}

/// A function holding a VLA splits its fixed-size aggregates; the VLA stays
/// a dynamic allocation.
#[cfg(feature = "optimizer")]
#[test]
fn vla_function_splits_its_fixed_size_aggregates() {
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function_full_pool(BLOCK_COPY_SHAPES, "vla_copy", target);
        assert!(
            has_inst(&insts, &["Intrinsic { kind=Alloca"])
                && !has_inst(&insts, &["Mcpy", "LocalAddr"]),
            "{target:?}: {body}"
        );
    }
}

/// A fully split object has no storage left, so its slot is among the
/// promoted slots the debug-info emitter gives no frame location; an object
/// a call still writes keeps its location.
#[cfg(feature = "optimizer")]
#[test]
fn split_object_is_reported_for_the_debug_location_drop() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            String::from(BLOCK_COPY_SHAPES),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize().with_dump_ssa()
        };
        let build = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || crate::badc_codegen::lower_for(&program, target, opts),
        )
        .unwrap_or_else(|e| panic!("lower ({target:?}): {e:?}"));
        // `t`, the only local of both functions, is slot -2.
        let promoted = |name: &str| {
            let head = alloc::format!("; name={name}\nfn ent_pc=");
            let at = build
                .ssa_dump
                .find(&head)
                .unwrap_or_else(|| panic!("{target:?}: no `{name}` in the dump"));
            let ent_pc: usize = build.ssa_dump[at + head.len()..]
                .split(' ')
                .next()
                .and_then(|n| n.parse().ok())
                .expect("the entry pc");
            build
                .promoted_local_slots
                .get(&ent_pc)
                .is_some_and(|slots| slots.contains(&-2))
        };
        assert!(
            promoted("from_ptr"),
            "{target:?}: from_ptr's object is gone"
        );
        assert!(
            !promoted("escape_after_copy"),
            "{target:?}: escape_after_copy's object keeps its storage"
        );
    }
}

/// A compound literal holding an array is an object of its own (C99
/// 6.5.2.5p5) that the field splitter declines, so its initializer
/// stays in memory -- and writes the destination, since nothing between
/// the writes and the copy can reach it.
#[cfg(feature = "optimizer")]
#[test]
fn literal_holding_an_array_is_built_in_place() {
    const SRC: &str = "struct arr { long a[2]; };\n\
        void literal(struct arr *out, long x) { *out = (struct arr){{x, x + 5}}; }\n";
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function_full_pool(SRC, "literal", target);
        let out = inst_id(&insts, "ParamRef(0", &body);
        assert!(
            !insts.iter().any(|(_, i)| i.starts_with("Mcpy {")),
            "{target:?}: the literal is still copied: {body}"
        );
        assert_eq!(
            stores_through(&insts, out).len(),
            2,
            "{target:?}: both elements are written through the parameter: {body}"
        );
    }
}

/// A floating local written with a constant on one path and a computed
/// value on the other lives in a register: the constant is an FP store.
#[cfg(feature = "optimizer")]
#[test]
fn fp_local_written_with_a_constant_leaves_the_frame() {
    const SRC: &str = "double pick(int c, long x) { double d = 0.0; if (c) d = (double)x; return d; }\n\
        float scale(int n) { float acc = 0.5f; for (int i = 0; i < n; i++) acc = acc * 1.5f; return acc; }\n";
    for &target in super::ELF_TARGETS {
        for name in ["pick", "scale"] {
            let (body, insts) = optimized_function_full_pool(SRC, name, target);
            assert!(
                !has_inst(&insts, &["LoadLocal { off=-", "StoreLocal { off=-"]),
                "{target:?}: {name} keeps no frame slot: {body}"
            );
        }
    }
}

/// A struct of doubles initialized from integers splits, its fill and copy
/// moving each field at its FP kind.
#[cfg(feature = "optimizer")]
#[test]
fn fp_fields_of_an_initialized_struct_split_at_their_kind() {
    const SRC: &str = "typedef struct { double x, y; } point;\n\
        double sum(int w, int h) { point p = {w, h}; return p.x + p.y; }\n\
        void put(point *out, long x) { *out = (point){(double)x, 0.5}; }\n";
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function_full_pool(SRC, "sum", target);
        assert!(
            !has_inst(
                &insts,
                &[
                    "LocalAddr",
                    "Mzero",
                    "LoadLocal { off=-",
                    "StoreLocal { off=-"
                ]
            ),
            "{target:?}: sum keeps nothing in the frame: {body}"
        );
        let (body, insts) = optimized_function_full_pool(SRC, "put", target);
        let out = inst_id(&insts, "ParamRef(0", &body);
        assert_eq!(
            store_shape(&stores_through(&insts, out)),
            [(0, "F64"), (8, "F64")],
            "{target:?}: put stores both fields as doubles: {body}"
        );
        assert!(
            !has_inst(&insts, &["Mcpy", "LocalAddr"]),
            "{target:?}: {body}"
        );
    }
}

/// A by-value volatile aggregate parameter arriving by address is copied through
/// volatile stores; one in the System V argument area is read in place, volatile.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn volatile_parameter_entry_copy_stores_volatile() {
    const SRC: &str = "struct big { long a, b, c, d; };\n\
        long take(volatile struct big p, ...) { return p.a + p.d; }\n";
    for (target, stores) in [
        (crate::Target::LinuxX64, 0),
        (crate::Target::LinuxAarch64, 4),
    ] {
        let (body, insts) = optimized_function(SRC, "take", target);
        let count = |head: &str, volatile: bool| {
            insts
                .iter()
                .filter(|(_, i)| i.starts_with(head) && (!volatile || i.contains(", volatile")))
                .count()
        };
        // An access of the copy's own slot folds the frame offset into it,
        // so it carries its volatile mark in `LoadLocal` / `StoreLocal`
        // form.
        let volatile_loads = count("Load {", true) + count("LoadLocal {", true);
        let copy_stores = |volatile| count("Store {", volatile) + count("StoreLocal {", volatile);
        assert!(
            !has_inst(&insts, &["Mcpy"])
                && copy_stores(false) == stores
                && copy_stores(true) == stores
                && volatile_loads >= 2,
            "{target:?}: the parameter is copied and read through volatile accesses: {body}"
        );
    }
}

/// A volatile aggregate's initializer and the copies out of it stay
/// volatile accesses (C99 6.7.3p6), so no block copy or register holds its
/// bytes; the copies' destinations keep plain accesses.
#[cfg(feature = "optimizer")]
#[test]
fn volatile_aggregate_copies_stay_volatile_accesses() {
    const SRC: &str = "struct p { long a, b; };\n\
        long volatile_copy(struct p *out, long x) {\n\
            volatile struct p vt = {x, x + 1};\n\
            struct p w = vt;\n\
            *out = vt;\n\
            return w.a + w.b;\n\
        }\n";
    for &target in super::ELF_TARGETS {
        let (body, insts) = optimized_function(SRC, "volatile_copy", target);
        let count = |heads: &[&str], vol: bool| {
            insts
                .iter()
                .filter(|(_, i)| {
                    heads.iter().any(|h| i.starts_with(h)) && i.contains(", volatile") == vol
                })
                .count()
        };
        assert!(
            !insts.iter().any(|(_, i)| i.starts_with("Mcpy")),
            "{target:?}: no block copy names the object: {body}"
        );
        // The volatile object's accesses fold the frame offset into the
        // access, so the volatile mark rides the local forms.
        assert!(
            count(&["Store {", "StoreLocal {"], true) >= 2
                && count(&["Load {", "LoadLocal {"], true) == 4,
            "{target:?}: the initializer and both copies read and write it volatile: {body}"
        );
        assert_eq!(
            count(&["Store {"], false),
            2,
            "{target:?}: the copy through the pointer stores plain: {body}"
        );
    }
}

/// A copy of a volatile aggregate past the inline access bound is one loop
/// of volatile unit accesses rather than an access per unit.
#[cfg(feature = "optimizer")]
#[test]
fn large_volatile_copy_is_a_loop() {
    const SRC: &str = "struct big { long w[8192]; };\n\
        volatile struct big vg;\n\
        void copy_in(struct big *p) { vg = *p; }\n\
        void copy_out(struct big *p) { *p = vg; }\n";
    for &target in super::ELF_TARGETS {
        for (name, load_vol, store_vol) in [("copy_in", false, true), ("copy_out", true, false)] {
            let (body, insts) = optimized_function(SRC, name, target);
            let count = |head: &str, vol: bool| {
                insts
                    .iter()
                    .filter(|(_, i)| i.starts_with(head) && i.contains(", volatile") == vol)
                    .count()
            };
            assert!(
                insts.len() < 64
                    && count("Load {", load_vol) == 1
                    && count("Store {", store_vol) == 1
                    && !has_inst(&insts, &["Mcpy"]),
                "{target:?}: {name} copies in one loop: {body}"
            );
        }
    }
}

/// A declared aggregate is recorded as a slot group whatever its cell
/// count: an 8-byte struct and an 8-byte array each take a `(base, 1)`
/// entry, which is what admits them to the scalar promotion's candidate
/// set. A scalar local takes none.
#[test]
fn one_cell_aggregate_is_recorded_as_a_slot_group() {
    let program = crate::Compiler::with_options(
        "struct pair { unsigned int a; unsigned int b; }; \
         extern void sink(struct pair *, int *); \
         long f(void) { \
             long r = 0; \
             struct pair s = { 1, 2 }; \
             int a[2] = { 3, 4 }; \
             sink(&s, a); \
             r += s.a + a[1]; \
             return r; \
         }"
        .to_string(),
        crate::Target::LinuxX64,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let cells = |name: &str| -> Option<i64> {
        let slot = program
            .variables
            .iter()
            .find(|v| v.name == name)
            .expect("declared local")
            .fp_slot;
        crate::c5::irgen::bodies::finished(&program)
            .iter()
            .flat_map(|f| f.multi_cell_slots.iter())
            .find(|&&(base, _)| base == slot)
            .map(|&(_, c)| c)
    };
    assert_eq!(cells("s"), Some(1), "the one-cell struct takes a group");
    assert_eq!(cells("a"), Some(1), "the one-cell array takes a group");
    assert_eq!(cells("r"), None, "a scalar takes none");
}

/// The state machine again, over an aggregate that fits one 8-byte cell.
/// The candidate set is the walker's slot-group list, and one-cell
/// aggregates were not recorded there, so the state member stayed in
/// memory and the unreachable call survived while the same shape with
/// 8-byte members folded.
#[cfg(feature = "optimizer")]
#[test]
fn one_cell_aggregate_state_fold_drops_unreachable_call() {
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        enum st { st_done = 0, st_run, st_wait }; \
        struct walk { enum st state; unsigned int data; }; \
        extern void assert_canary(void); \
        extern void runtime_canary(void); \
        extern long gate; \
        static __attribute__((always_inline)) void step(struct walk *w, long n) { \
            switch (w->state) { \
            case st_done: assert_canary(); return; \
            case st_run: w->data += (unsigned int)n; w->state = st_wait; return; \
            case st_wait: w->state = st_done; return; \
            } \
        } \
        long walk_all(long n) { \
            long acc = 0; \
            for (struct walk w = { .state = st_run, .data = 5 }; \
                 w.state != st_done; step(&w, n)) \
                acc += (long)w.data; \
            if (gate == 77) runtime_canary(); \
            return acc; \
        }";

    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        let obj = emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit object ({target:?}): {e}"));
        let syms = elf_symbol_shndx(&obj);
        let named = |n: &str| syms.iter().any(|(s, _)| s == n);
        assert!(
            !named("assert_canary"),
            "{target:?}: the one-cell aggregate's state member stayed in memory, \
             so the unreachable state's call survives (symbols: {syms:?})"
        );
        assert!(
            named("runtime_canary"),
            "{target:?}: the runtime-guarded call was dropped, so the check is vacuous \
             (symbols: {syms:?})"
        );
    }
}

/// `(rela section, r_offset, symbol name, addend)` for every relocation
/// the object carries.
fn elf_relocations(
    b: &[u8],
) -> alloc::vec::Vec<(alloc::string::String, u64, alloc::string::String, i64)> {
    let u16a = |o: usize| u16::from_le_bytes(b[o..o + 2].try_into().unwrap());
    let u32a = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let u64a = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let shoff = u64a(0x28) as usize;
    let shentsize = u16a(0x3a) as usize;
    let shnum = u16a(0x3c) as usize;
    let shstrndx = u16a(0x3e) as usize;
    let sh = |i: usize| shoff + i * shentsize;
    let name_at = |base: usize, n: usize| {
        let s = base + n;
        let e = s + b[s..].iter().position(|&c| c == 0).unwrap();
        alloc::string::String::from_utf8_lossy(&b[s..e]).into_owned()
    };
    let shstr = u64a(sh(shstrndx) + 0x18) as usize;
    let mut out = alloc::vec::Vec::new();
    for i in 0..shnum {
        let h = sh(i);
        if u32a(h + 4) != 4 {
            continue; // SHT_RELA
        }
        let symsh = sh(u32a(h + 0x28) as usize);
        let symoff = u64a(symsh + 0x18) as usize;
        let strbase = u64a(sh(u32a(symsh + 0x28) as usize) + 0x18) as usize;
        let off = u64a(h + 0x18) as usize;
        let size = u64a(h + 0x20) as usize;
        let sec = name_at(shstr, u32a(h) as usize);
        for e in (0..size / 24).map(|k| off + k * 24) {
            let sym = (u64a(e + 8) >> 32) as usize;
            out.push((
                sec.clone(),
                u64a(e),
                name_at(strbase, u32a(symoff + sym * 24) as usize),
                u64a(e + 16) as i64,
            ));
        }
    }
    out
}

/// C99 6.7.8p19: when an initializer list names one subobject twice, the
/// later initializer overrides the earlier one. The overridden bytes are
/// replaced, so the relocation the overridden initializer recorded for
/// that slot has to be retired with them. Leaving it in place gives the
/// slot two relocations, whose application order then decides the linked
/// value, or -- when the override is a constant -- one relocation with no
/// initializer behind it, writing an address into a slot the source sets
/// to zero.
///
/// Locks each override shape the walker handles: a repeated member
/// designator, a constant overriding a pointer, two union members sharing
/// one slot, a brace group replacing a subobject a nested designator
/// already wrote, and an override of an element that held the address of
/// a compound literal -- that one appends the literal and writes the
/// pointer back into the slot below it, so the write offset retreats
/// below every slot the literal just recorded.
#[cfg(feature = "optimizer")]
#[test]
fn duplicate_initializer_retires_the_overridden_relocation() {
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        extern void f1(void); extern void f2(void); \
        extern void f3(void); extern void f4(void); \
        extern void g1(void); extern void g2(void); extern void g3(void); \
        struct s { void (*p)(void); int x; }; \
        struct outer { struct s in; int y; }; \
        union u { void (*a)(void); void (*b)(void); }; \
        const struct s member_override = { .p = f1, .p = g1 }; \
        const struct s const_override = { .p = f2, .p = 0 }; \
        const union u union_override = { .a = f3, .b = g2 }; \
        const struct outer nested_override = { .in.p = f4, .in = { g3 } }; \
        typedef struct E E; \
        struct V { int type; union { const char *s; E *d; } u; }; \
        struct E { const char *k; struct V v; }; \
        extern E ext_e; \
        const struct V literal_override = \
            { .type = 1, \
              .u.d = ((E[]) { { \"a\", { 2, { .s = \"x\" } } }, { 0 } }), \
              .u.d = &ext_e }; \
        const void *keep(int i) { \
            switch (i) { \
            case 0: return &member_override; \
            case 1: return &const_override; \
            case 2: return &union_override; \
            case 3: return &literal_override; \
            } \
            return &nested_override; \
        }";

    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            SRC.to_string(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        let obj = emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit object ({target:?}): {e}"));

        let relocs = elf_relocations(&obj);
        let count = |n: &str| relocs.iter().filter(|(_, _, s, _)| s == n).count();
        for overridden in ["f1", "f2", "f3", "f4"] {
            assert_eq!(
                count(overridden),
                0,
                "{target:?}: the overridden initializer's relocation to `{overridden}` \
                 survives (relocations: {relocs:?})"
            );
        }
        for kept in ["g1", "g2", "g3", "ext_e"] {
            assert_eq!(
                count(kept),
                1,
                "{target:?}: the surviving initializer needs exactly one relocation to \
                 `{kept}` (relocations: {relocs:?})"
            );
        }
        let mut slots: alloc::vec::Vec<(alloc::string::String, u64)> = relocs
            .iter()
            .map(|(sec, off, _, _)| (sec.clone(), *off))
            .collect();
        slots.sort();
        let dups = slots.windows(2).filter(|w| w[0] == w[1]).count();
        assert_eq!(
            dups, 0,
            "{target:?}: a data slot carries two relocations (relocations: {relocs:?})"
        );
    }
}

/// `always_inline` is a mandatory request: one that cannot be honored is
/// an error rather than a call silently left out of line, so the inliner's
/// size and frame budgets do not apply to it and a chain of such callees is
/// admitted whatever the caller's frame costs.
/// Every relocated callee slot must still address correctly.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn always_inline_is_admitted_regardless_of_caller_frame() {
    use crate::{Compiler, NativeOptions, Target};
    let mut src = alloc::string::String::from(
        "static __attribute__((always_inline)) inline long helper(long n) {\n\
             char buf[1000000];\n\
             long i = n & 0xffff;\n\
             buf[i] = (char)n;\n\
             if (n > 0) { buf[i + 1] = (char)(n + 1); } else { buf[i + 1] = 0; }\n\
             return (long)buf[i] + (long)buf[i + 1];\n\
         }\n\
         long caller(long n) {\n\
             long s = 0;\n",
    );
    for i in 0..20 {
        src.push_str(&alloc::format!("    s += helper(n + {i});\n"));
    }
    src.push_str("    return s;\n}\nint main(void) { return (int)caller(1); }\n");

    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        let program = Compiler::with_target(src.clone(), target)
            .compile()
            .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
        let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            target,
            NativeOptions::new().with_optimize(),
        )
        .unwrap_or_else(|e| panic!("emit_native({target:?}): {e}"));
        assert!(!bytes.is_empty());
    }
}

/// A frame past the 24-bit reach of the immediate `ADD`/`SUB` must still
/// emit: the aarch64 teardown materializes the byte count and applies it
/// with the extended-register form, and the body addresses its slots the
/// same way. Before that this aborted the compiler in the epilogue.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn frame_past_the_immediate_reach_emits_register_form() {
    use crate::{Compiler, NativeOptions, Target};
    let src = "long f(long n) { char buf[20000000]; long i = n & 0xffff; \
               buf[i] = (char)n; return (long)buf[i]; } \
               int main(void) { return (int)f(1); }";
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
        let bytes = crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            target,
            NativeOptions::default(),
        )
        .unwrap_or_else(|e| panic!("emit_native({target:?}): {e}"));
        if target == Target::LinuxAarch64 {
            // `add sp, sp, x16` -- the immediate forms top out at 16 MiB.
            let want = 0x8B30_63FFu32.to_le_bytes();
            assert!(
                bytes.windows(4).any(|w| w == want),
                "expected the register-form stack teardown in the aarch64 image",
            );
        }
    }
}

/// A frame larger than the backends' frame addressing can represent is a
/// compile diagnostic on every target, not a panic and not a truncated
/// stack adjustment. The frame byte count is carried as `u32`, so past
/// 4 GiB an unchecked one wrapped: a 4295000008-byte frame allocated
/// 32720 bytes and the program ran on top of its own caller.
#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn frame_past_the_addressable_maximum_is_a_diagnostic() {
    use crate::{Compiler, NativeOptions, Target};
    for (size, bytes) in [
        (2_500_000_000u64, 2_500_000_008u64),
        (4_295_000_000, 4_295_000_008),
    ] {
        let src = alloc::format!(
            "long f(long n) {{ long a; char buf[{size}]; a = n + 1; (void)buf; return a; }} \
             int main(void) {{ return (int)f(1); }}"
        );
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let program = Compiler::with_target(src.clone(), target)
                .compile()
                .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
            let err = crate::badc_backend::object::emit_native_single_tu_for_test(
                &program,
                target,
                NativeOptions::default(),
            )
            .expect_err("an over-maximum frame has no representation");
            let msg = alloc::format!("{err}");
            assert!(
                msg.contains(&alloc::format!("stack frame of {bytes} bytes exceeds")),
                "{target:?}: expected the frame-size diagnostic, got: {msg}",
            );
        }
    }
}

/// Section bodies of a relocatable ELF object, keyed by name.
fn elf_section_bodies(
    bytes: &[u8],
) -> alloc::vec::Vec<(alloc::string::String, alloc::vec::Vec<u8>)> {
    let u16le = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
    let u32le = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64le = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
    let shoff = u64le(0x28);
    let shentsize = u16le(0x3A);
    let shnum = u16le(0x3C);
    let shstrndx = u16le(0x3E);
    let stroff = u64le(shoff + shstrndx * shentsize + 0x18);
    let mut out = alloc::vec::Vec::new();
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        let name_off = stroff + u32le(sh);
        let end = bytes[name_off..].iter().position(|&c| c == 0).unwrap();
        let name =
            alloc::string::String::from_utf8_lossy(&bytes[name_off..name_off + end]).into_owned();
        let off = u64le(sh + 0x18);
        let size = u64le(sh + 0x20);
        // SHT_NOBITS (8) occupies no file bytes.
        let body = if u32le(sh + 4) == 8 {
            alloc::vec::Vec::new()
        } else {
            bytes[off..off + size].to_vec()
        };
        out.push((name, body));
    }
    out
}

/// A `typeof(<string literal>)` member with `aligned(sizeof(T))` is an
/// array of char stored in place: the attribute argument's `sizeof`
/// parse must not reset the member's declared-type carriers. The
/// regression emitted an 8-byte relocation to a pooled copy in `.bss`
/// instead of the literal's characters.
#[test]
fn typeof_literal_member_with_sizeof_aligned_attr_stores_in_place() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        typedef unsigned int Word;\n\
        struct hdr { Word a, b, c; };\n\
        static const struct {\n\
            struct hdr _hdr;\n\
            unsigned char _name[sizeof(\"Linux\")] __attribute__((aligned(4)));\n\
            typeof(\"\") _desc __attribute__((aligned(sizeof(Word))));\n\
        } n __attribute__((__used__, section(\".note.T\"), aligned(4))) = {\n\
            { sizeof(\"Linux\"), sizeof(\"\"), 0x100, }, \"Linux\", \"\"\n\
        };\n";
    const EXPECTED: [u8; 24] = [
        6, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, b'L', b'i', b'n', b'u', b'x', 0, 0, 0, 0, 0, 0, 0,
    ];
    for &target in super::ELF_TARGETS {
        let prog = crate::Compiler::with_options(
            alloc::string::String::from(SRC),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::default()
        };
        let obj = emit_native_with_options(&prog, target, opts)
            .unwrap_or_else(|e| panic!("emit for {target:?}: {e}"));
        let sections = elf_section_bodies(&obj);
        let note = sections
            .iter()
            .find(|(name, _)| name == ".note.T")
            .unwrap_or_else(|| panic!("{target:?}: no .note.T section"));
        assert_eq!(note.1, EXPECTED, "{target:?}: .note.T bytes");
        assert!(
            !sections.iter().any(|(name, _)| name == ".rela.note.T"),
            "{target:?}: the literal member must not be relocated"
        );
    }
}

/// A compile-time assertion guarded by a constant-index read of a
/// string literal must fold away at `-O`: the load folds to the
/// literal's byte (C99 6.4.5p6 makes the storage immutable), the guard
/// becomes constant, and no reference to the assert helper survives.
/// A check that a format string ends in a newline
/// (`fmt[sizeof(fmt) - 2] != '\n'`) is this shape. A guard that holds
/// must keep its call.
#[cfg(feature = "optimizer")]
#[test]
fn literal_index_guarded_assert_call_folds_away() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        extern void __compiletime_assert_1(void) __attribute__((__error__(\"newline\")));\n\
        extern void __compiletime_assert_2(void) __attribute__((__warning__(\"held\")));\n\
        void f(void) {\n\
            do {\n\
                if (!(!(\"HW step 0x%0x\\n\"[sizeof(\"HW step 0x%0x\\n\") - 2] != '\\n')))\n\
                    __compiletime_assert_1();\n\
            } while (0);\n\
        }\n\
        void g(void) {\n\
            if (!(\"A\\n\"[0] != 'A'))\n\
                __compiletime_assert_2();\n\
        }\n";
    for &target in super::ELF_TARGETS {
        let prog = crate::Compiler::with_options(
            alloc::string::String::from(SRC),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
        let obj = emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new().with_optimize()
            },
        )
        .unwrap_or_else(|e| panic!("emit for {target:?}: {e}"));
        let syms = elf_symbol_shndx(&obj);
        assert!(
            !syms.iter().any(|(n, _)| n == "__compiletime_assert_1"),
            "{target:?}: the folded guard must leave no assert reference"
        );
        assert!(
            syms.iter().any(|(n, _)| n == "__compiletime_assert_2"),
            "{target:?}: a guard that holds must keep its call"
        );
    }
}

/// A call to a noreturn function ends its path: the lowering stops at the
/// call, so the trap that seals the block follows it directly. A stack
/// argument area released after the call would be an instruction no path
/// reaches.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_noreturn_call_is_followed_by_its_trap() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        __attribute__((noreturn)) void die(const char *, ...);\n\
        long sink;\n\
        void f(int x, long a, long b, long c, long d, long e, long g, long h, long i) {\n\
            if (x) die(\"%ld\", a, b, c, d, e, g, h, i, a, b);\n\
            sink = x;\n\
        }\n";
    for target in [crate::Target::LinuxX64, crate::Target::LinuxAarch64] {
        for optimize in [false, true] {
            let prog = crate::Compiler::with_options(
                alloc::string::String::from(SRC),
                target,
                CompileOptions::default().with_no_entry_point(true),
            )
            .compile()
            .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
            let mut opts = NativeOptions::new();
            if optimize {
                opts = opts.with_optimize();
            }
            let obj = emit_native_with_options(
                &prog,
                target,
                NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    ..opts
                },
            )
            .unwrap_or_else(|e| panic!("emit for {target:?}: {e}"));
            let text = (elf_section_bodies(&obj).into_iter())
                .find(|(n, _)| n == ".text")
                .expect(".text")
                .1;
            let (site, ..) = (text_relocs(&obj).into_iter())
                .find(|(_, n, _)| n == "die")
                .expect("a relocation against die");
            let (next, trap): (usize, &[u8]) = match target {
                crate::Target::LinuxX64 => (site as usize + 4, &[0x0F, 0x0B]),
                _ => (site as usize + 4, &0xD420_0020u32.to_le_bytes()),
            };
            assert_eq!(
                &text[next..next + trap.len()],
                trap,
                "{target:?} -O={optimize}: the call to die must be followed by the trap"
            );
        }
    }
}

/// `__builtin_unreachable()` as an operand of `,` ends its block as the
/// statement form does: one trap, and no move into the join after it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn an_unreachable_operand_seals_its_block_with_one_trap() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        unsigned long f4(unsigned long *), f5(unsigned long *);\n\
        static inline unsigned long pick(unsigned m, unsigned long *p) {\n\
            switch (m) { case 4: return f4(p); case 5: return f5(p); }\n\
            do { (void)0, __builtin_unreachable(); } while (0);\n\
            return 0;\n\
        }\n\
        unsigned long g(unsigned m, unsigned long *p) {\n\
            unsigned long r = pick(m, p);\n\
            return r > 9 ? r : 9;\n\
        }\n";
    for target in [crate::Target::LinuxX64, crate::Target::LinuxAarch64] {
        let prog = crate::Compiler::with_options(
            alloc::string::String::from(SRC),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        let dump = crate::badc_codegen::lower_for(&prog, target, opts.clone().with_dump_ssa())
            .expect("lower")
            .ssa_dump;
        let after = dump.split("kind=Trap").nth(1).expect("a trap in the dump");
        let next = after.lines().nth(1).map(str::trim_start).unwrap_or("");
        assert!(
            next.starts_with("terminator Unreachable"),
            "{target:?}: {dump}"
        );
        let obj = emit_native_with_options(&prog, target, opts)
            .unwrap_or_else(|e| panic!("emit for {target:?}: {e}"));
        let text = (elf_section_bodies(&obj).into_iter())
            .find(|(n, _)| n == ".text")
            .expect(".text")
            .1;
        let traps = match target {
            crate::Target::LinuxX64 => text.windows(2).filter(|w| w == &[0x0F, 0x0B]).count(),
            _ => (text.as_chunks::<4>().0.iter())
                .filter(|w| matches!(u32::from_le_bytes(**w), 0xD420_0000 | 0xD420_0020))
                .count(),
        };
        assert_eq!(traps, 1, "{target:?}: {text:02x?}");
    }
}

/// The library `memcpy`, `memmove` and `memset` of a constant size lower as
/// their builtins, at -O0 too; under `-fno-builtin` they stay calls, and a
/// variable size calls the library.
#[test]
fn library_memory_transfers_of_a_constant_size_expand_inline() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "#include <string.h>\n\
        struct s { int a, b, c, d; };\n\
        void copy(struct s *d, const struct s *s) { memcpy(d, s, sizeof *d); }\n\
        void fill(char *p) { memset(p, 7, 24); memmove(p + 1, p, 8); }\n";
    for (extra, no_builtin, calls) in [
        ("", false, false),
        ("", true, true),
        (
            "void *dyn(void *d, const void *s, size_t n) { return memcpy(d, s, n); }\n",
            false,
            true,
        ),
    ] {
        for &target in super::ELF_TARGETS {
            let prog = crate::Compiler::with_options(
                alloc::format!("{SRC}{extra}"),
                target,
                CompileOptions::default()
                    .with_no_entry_point(true)
                    .with_no_builtin(no_builtin),
            )
            .compile()
            .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::default()
            };
            let obj = emit_native_with_options(&prog, target, opts).expect("emit");
            let names = elf_symbol_shndx(&obj);
            let named = |n: &str| names.iter().any(|(s, _)| *s == n);
            assert_eq!(
                named("memcpy"),
                calls,
                "{target:?} -fno-builtin={no_builtin} {extra:?}"
            );
            assert_eq!(
                named("memset"),
                no_builtin,
                "{target:?} -fno-builtin={no_builtin}"
            );
        }
    }
}

/// A fortified inline's compile-time overflow check reaches its error
/// function once inlining makes the object and the length constant:
/// `__builtin_object_size` of a parameter answers the bytes left in the
/// object, a library `strlen` of const data folds, and
/// `__builtin_constant_p` of a load through a parameter folds on const
/// data. A check that holds drops its call. Type 3 keeps its fallback
/// 0, and under `-fno-builtin` a call to `strlen` stays a call while
/// `__builtin_strlen` still folds.
#[cfg(feature = "optimizer")]
#[test]
fn fortified_inline_overflow_checks_fold() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        typedef __SIZE_TYPE__ size_t;\n\
        #define FI static inline __attribute__((__always_inline__))\n\
        #define FAIL(n) extern void over_##n(void) __attribute__((__warning__(\"over\")))\n\
        FAIL(1); FAIL(2); FAIL(3); FAIL(4); FAIL(5); FAIL(6); FAIL(7);\n\
        FI size_t known_len(const char *p) {\n\
            size_t n = __builtin_object_size(p, 1);\n\
            if (n != (size_t)-1 && __builtin_constant_p(*p) &&\n\
                __builtin_constant_p(p[n - 1]) && p[n - 1] == 0)\n\
                return __builtin_strlen(p);\n\
            return (size_t)-1;\n\
        }\n\
        FI int copy_overflows(char *p, const char *q) {\n\
            size_t room = __builtin_object_size(p, 1), need = known_len(q) + 1;\n\
            return __builtin_constant_p(room < need) && room < need;\n\
        }\n\
        FI int read_overflows(const void *p, size_t n) {\n\
            return __builtin_constant_p(n) && __builtin_object_size(p, 0) < n;\n\
        }\n\
        FI size_t len(const char *q) { return strlen(q); }\n\
        const char large[32] = \"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\";\n\
        const char fits[16] = \"AAAAAAAAAAAAAAA\";\n\
        char small[16];\n\
        void f1(void) { if (copy_overflows(small, large)) over_1(); }\n\
        void f2(void) { if (copy_overflows(small, \"AAAAAAAAAAAAAAAAAAAAAAAA\")) over_2(); }\n\
        void f3(void) { if (copy_overflows(small, fits)) over_3(); }\n\
        void f4(void) { if (read_overflows(small, 17)) over_4(); }\n\
        void f5(void) { if (read_overflows(small + 8, 8)) over_5(); }\n\
        void f6(void) { if (__builtin_object_size(small + 0, 3) == 16) return; over_6(); }\n\
        void f7(void) { if (len(\"abc\") != 3) over_7(); }\n";
    let cases: [(&str, bool, &[&str]); 3] = [
        (
            "#include <string.h>\n",
            false,
            &["over_1", "over_2", "over_4"],
        ),
        (
            "size_t strlen(const char *);\n",
            false,
            &["over_1", "over_2", "over_4"],
        ),
        (
            "size_t strlen(const char *);\n",
            true,
            &["over_1", "over_2", "over_4", "over_7"],
        ),
    ];
    for (decl, no_builtin, kept) in cases {
        for &target in super::ELF_TARGETS {
            let prog = crate::Compiler::with_options(
                alloc::format!("typedef __SIZE_TYPE__ size_t;\n{decl}{SRC}"),
                target,
                CompileOptions::default()
                    .with_no_entry_point(true)
                    .with_no_builtin(no_builtin),
            )
            .compile()
            .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
            let obj = emit_native_with_options(
                &prog,
                target,
                NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    ..NativeOptions::new().with_optimize()
                },
            )
            .unwrap_or_else(|e| panic!("emit for {target:?}: {e}"));
            let syms = elf_symbol_shndx(&obj);
            for n in 1..=7 {
                let name = alloc::format!("over_{n}");
                assert_eq!(
                    syms.iter().any(|(s, _)| *s == name),
                    kept.contains(&name.as_str()),
                    "{target:?} {decl:?} -fno-builtin={no_builtin}: {name}"
                );
            }
        }
    }
}

/// A fortified inline's `__builtin_object_size(p, 1)` of a parameter
/// answers the subobject the caller's argument addresses, resolved after
/// inlining at -O2: a member array, an element of it, a member
/// reached through a pointer or of a local, and through an inline that
/// passes its own parameter on. Type 3 answers the same and type 0 the
/// whole object. A check the bound fails keeps its call.
#[cfg(feature = "optimizer")]
#[test]
fn an_inlined_object_size_answers_the_arguments_subobject() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        typedef __SIZE_TYPE__ size_t;\n\
        #define FI static inline __attribute__((__always_inline__))\n\
        extern void over_1(void), over_2(void), over_3(void), over_4(void);\n\
        extern void over_5(void), over_6(void), over_7(void), over_8(void);\n\
        extern void sink(void *);\n\
        FI size_t room(const void *p) { return __builtin_object_size(p, 1); }\n\
        FI size_t whole(const void *p) { return __builtin_object_size(p, 0); }\n\
        FI size_t least(const void *p) { return __builtin_object_size(p, 3); }\n\
        FI size_t inner(const char *p) { return room(p + 2); }\n\
        struct s { char buf[16]; int tail; } inst;\n\
        void f1(void) { if (room(inst.buf) != 16) over_1(); }\n\
        void f2(void) { if (room(&inst.buf[4]) != 12) over_2(); }\n\
        void f3(void) { if (whole(inst.buf) != 20) over_3(); }\n\
        void f4(void) { if (least(inst.buf) != 16) over_4(); }\n\
        void f5(struct s *ps) { if (room(ps->buf) != 16) over_5(); }\n\
        void f6(void) { struct s l; if (room(l.buf) != 16) over_6(); sink(&l); }\n\
        void f7(void) { if (inner(inst.buf) != 14) over_7(); }\n\
        void f8(void) { if (room(inst.buf) < 17) over_8(); }\n";
    for &target in super::ELF_TARGETS {
        let prog = crate::Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
        let obj = emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new().with_optimize()
            },
        )
        .unwrap_or_else(|e| panic!("emit for {target:?}: {e}"));
        let syms = elf_symbol_shndx(&obj);
        for n in 1..=8 {
            let name = alloc::format!("over_{n}");
            assert_eq!(
                syms.iter().any(|(s, _)| *s == name),
                n == 8,
                "{target:?}: {name}"
            );
        }
    }
}

/// A string literal is an array of its characters and the NUL (C17
/// 6.4.5p6): `""` measures one byte under `__builtin_object_size`, and the
/// literal lexed before it keeps its own length rather than gaining that
/// NUL. A check the size fails keeps its call.
#[cfg(feature = "optimizer")]
#[test]
fn an_empty_string_literal_is_a_one_byte_object() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        typedef __SIZE_TYPE__ size_t;\n\
        #define FI static inline __attribute__((__always_inline__))\n\
        extern void over_1(void), over_2(void), over_3(void), over_4(void);\n\
        FI size_t whole(const void *p) { return __builtin_object_size(p, 0); }\n\
        static const char *tab[] = { \"xyz\", \"q\" };\n\
        const char **use_tab = tab;\n\
        void f1(void) { if (whole(\"\") != 1) over_1(); }\n\
        void f2(void) { const char *m = \"abc\"; if (whole(m) != 4) over_2(); }\n\
        void f3(void) { if (whole(\"\") != 1) over_3(); }\n\
        void f4(void) { if (whole(\"\") < 2) over_4(); }\n";
    for &target in super::ELF_TARGETS {
        let prog = crate::Compiler::with_options(
            SRC.to_string(),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
        let obj = emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new().with_optimize()
            },
        )
        .unwrap_or_else(|e| panic!("emit for {target:?}: {e}"));
        let syms = elf_symbol_shndx(&obj);
        for n in 1..=4 {
            let name = alloc::format!("over_{n}");
            assert_eq!(
                syms.iter().any(|(s, _)| *s == name),
                n == 4,
                "{target:?}: {name}"
            );
        }
    }
}

/// A shift whose count is outside `0 ..= 63` has no result C99 6.5.7p3
/// defines, so it must not fold to one: folding makes
/// `__builtin_constant_p` over the result true and decides the guard of
/// a branch the source only reaches when the count is in range. A
/// bit-field packing macro's range check is this shape -- an arm the
/// compiler cannot prove dead computes `1 << (12 - 12 - 1)`, and a
/// folded count leaves an unconditional call to a build-time assertion
/// that has no definition. An in-range count still folds, and the same
/// check then fires as written.
#[cfg(feature = "optimizer")]
#[test]
fn out_of_range_shift_count_does_not_feed_a_constant_p_guard() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        extern void __compiletime_assert_73(void) __attribute__((__error__(\"too large\")));\n\
        extern void __compiletime_assert_74(void) __attribute__((__warning__(\"too large\")));\n\
        unsigned long long sink;\n\
        static void undefined_count(unsigned lg2) {\n\
            unsigned long long v = ((unsigned long long)1 << (lg2 - 12 - 1)) - 1;\n\
            if (__builtin_constant_p(v) ? (~0xffffffffffull & v) : 0)\n\
                __compiletime_assert_73();\n\
            sink = v;\n\
        }\n\
        static void defined_count(unsigned lg2) {\n\
            unsigned long long v = ((unsigned long long)1 << (lg2 + 30)) - 1;\n\
            if (__builtin_constant_p(v) ? (~0xffffffffffull & v) : 0)\n\
                __compiletime_assert_74();\n\
            sink = v;\n\
        }\n\
        void f(void) { undefined_count(12); }\n\
        void g(void) { defined_count(12); }\n";
    for &target in super::ELF_TARGETS {
        let prog = crate::Compiler::with_options(
            alloc::string::String::from(SRC),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
        let obj = emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new().with_optimize()
            },
        )
        .unwrap_or_else(|e| panic!("emit for {target:?}: {e}"));
        let syms = elf_symbol_shndx(&obj);
        assert!(
            !syms.iter().any(|(n, _)| n == "__compiletime_assert_73"),
            "{target:?}: an undefined shift count must leave no assert reference"
        );
        assert!(
            syms.iter().any(|(n, _)| n == "__compiletime_assert_74"),
            "{target:?}: an in-range count must still decide the guard"
        );
    }
}

/// A build-time assertion written on a member the function has just
/// assigned must fold at `-O`: the store's constant answers the read
/// back of the same location, the guard becomes constant, and the
/// unreachable assert call goes with its block. A power-of-two
/// assertion on such a member is this shape -- a `u8` member, so the
/// read back is an unsigned narrow one, and the guard's second half sits
/// past a branch the first half decides. A member whose value is not a
/// power of two keeps its call, and without `-O` both calls stay.
#[cfg(feature = "optimizer")]
#[test]
fn member_store_constant_guarded_assert_call_folds_away() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        extern void __compiletime_assert_761(void) __attribute__((__error__(\"not a power of 2\")));\n\
        extern void __compiletime_assert_762(void) __attribute__((__warning__(\"held\")));\n\
        struct dev { void *buf; unsigned char size; };\n\
        static int config_size(unsigned short device) { (void)device; return 8; }\n\
        void init(struct dev *d, unsigned short device) {\n\
            d->size = 24 + config_size(device);\n\
            if (!(d->size != 0 && ((d->size & (d->size - 1)) == 0)))\n\
                __compiletime_assert_761();\n\
        }\n\
        void init_bad(struct dev *d, unsigned short device) {\n\
            d->size = 24 + config_size(device) + 1;\n\
            if (!(d->size != 0 && ((d->size & (d->size - 1)) == 0)))\n\
                __compiletime_assert_762();\n\
        }\n";
    for &target in super::ELF_TARGETS {
        let prog = crate::Compiler::with_options(
            alloc::string::String::from(SRC),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
        let opt = emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new().with_optimize()
            },
        )
        .unwrap_or_else(|e| panic!("emit -O for {target:?}: {e}"));
        let syms = elf_symbol_shndx(&opt);
        assert!(
            !syms.iter().any(|(n, _)| n == "__compiletime_assert_761"),
            "{target:?}: the member's stored constant must decide the guard"
        );
        assert!(
            syms.iter().any(|(n, _)| n == "__compiletime_assert_762"),
            "{target:?}: a guard that holds must keep its call"
        );
        let plain = emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new()
            },
        )
        .expect_err("without -O the call stays")
        .to_string();
        assert!(
            plain.contains("call to `__compiletime_assert_761` declared with attribute error"),
            "{target:?}: without -O the guard stays a runtime test, and is diagnosed: {plain}"
        );
    }
}

/// `__builtin_constant_p` over a marker pointer must answer 1 once the
/// splices that carry the marker have happened. A build-time assertion
/// `!__builtin_constant_p(p == &marker)` reaches its query through an
/// `always_inline` body that holds a call of its own returning a struct
/// by value, and through a function-pointer parameter the splice turns
/// into a direct call. A site whose marker
/// is a runtime argument keeps its call, and without `-O` both stay.
#[cfg(feature = "optimizer")]
#[test]
fn constant_p_marker_folds_through_an_aggregate_returning_splice() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        struct desc { unsigned long addr; unsigned len; };\n\
        extern void __compiletime_assert_905(void) __attribute__((__error__(\"not constant\")));\n\
        extern void __compiletime_assert_906(void) __attribute__((__warning__(\"held\")));\n\
        #define MARKER ((const void *)0x9e37fffffffc0001ull)\n\
        static struct desc raw(unsigned i) { struct desc d; d.addr = i; d.len = i; return d; }\n\
        static inline __attribute__((always_inline)) struct desc fill(unsigned i, unsigned long long priv) {\n\
            struct desc d = raw(i);\n\
            const void *tmo = (const void *)(unsigned long)priv;\n\
            if (!__builtin_constant_p(tmo == MARKER)) __compiletime_assert_905();\n\
            d.len += (tmo == MARKER) ? 1u : 0u;\n\
            return d;\n\
        }\n\
        static inline __attribute__((always_inline)) struct desc fill_rt(unsigned i, unsigned long long priv) {\n\
            struct desc d = raw(i);\n\
            const void *tmo = (const void *)(unsigned long)priv;\n\
            if (!__builtin_constant_p(tmo == MARKER)) __compiletime_assert_906();\n\
            d.len += (tmo == MARKER) ? 1u : 0u;\n\
            return d;\n\
        }\n\
        static inline __attribute__((always_inline)) unsigned bulk(unsigned n, unsigned long long priv,\n\
                struct desc (*f)(unsigned, unsigned long long)) {\n\
            unsigned t = 0;\n\
            for (unsigned i = 0; i < n; i++) t += f(i, priv).len;\n\
            return t;\n\
        }\n\
        unsigned sink;\n\
        void top(unsigned n) { sink = bulk(n, (unsigned long long)(unsigned long)MARKER, fill); }\n\
        void top_rt(unsigned n, unsigned long long priv) { sink = bulk(n, priv, fill_rt); }\n";
    for &target in super::ELF_TARGETS {
        let prog = crate::Compiler::with_options(
            alloc::string::String::from(SRC),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
        let opt = emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new().with_optimize()
            },
        )
        .unwrap_or_else(|e| panic!("emit -O for {target:?}: {e}"));
        let syms = elf_symbol_shndx(&opt);
        assert!(
            !syms.iter().any(|(n, _)| n == "__compiletime_assert_905"),
            "{target:?}: the marker must reach the query through the splices"
        );
        assert!(
            syms.iter().any(|(n, _)| n == "__compiletime_assert_906"),
            "{target:?}: a runtime marker must keep its call"
        );
        let plain = emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new()
            },
        )
        .expect_err("without -O the call stays")
        .to_string();
        assert!(
            plain.contains("call to `__compiletime_assert_905` declared with attribute error"),
            "{target:?}: without -O the query answers 0 and the call stays, and is diagnosed: {plain}"
        );
    }
}

/// A local reached through its own address -- a one-word array and a
/// scalar whose address an inline helper takes -- holds the constants
/// stored into it, so `__builtin_constant_p` of a value read back answers
/// 1: the `addr != 0` and `*addr` queries select the constant arm of a
/// bit operation, and a count of the stored bits folds. A word loaded from
/// a parameter keeps its query open and its call.
#[cfg(all(feature = "optimizer", feature = "inline-asm"))]
#[test]
fn constant_p_reads_constants_stored_through_a_local_address() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        extern void not_folded(void) __attribute__((__error__(\"not folded\")));\n\
        extern void runtime_word(void) __attribute__((__warning__(\"runtime\")));\n\
        static inline int const_test(int nr, const unsigned long *p) { return (*p >> nr) & 1; }\n\
        static inline int var_test(int nr, const volatile unsigned long *p) {\n\
            int r; __asm__ volatile(\"\" : \"=r\"(r) : \"r\"(nr), \"r\"(p) : \"memory\"); return r;\n\
        }\n\
        static inline void const_flip(int nr, unsigned long *p) { *p ^= 1UL << nr; }\n\
        static inline void var_flip(int nr, volatile unsigned long *p) {\n\
            __asm__ volatile(\"\" : : \"r\"(nr), \"r\"(p) : \"memory\");\n\
        }\n\
        #define bitop(op, nr, addr) \\\n\
            ((__builtin_constant_p(nr) && __builtin_constant_p((unsigned long)(addr) != 0UL) && \\\n\
              (unsigned long)(addr) != 0UL && __builtin_constant_p(*(const unsigned long *)(addr))) \\\n\
             ? const_##op(nr, addr) : var_##op(nr, addr))\n\
        static inline void clear_all(unsigned long *p) { *p &= 0; }\n\
        static inline void set_range(unsigned long *p, int s, int n) { *p |= ((1UL << n) - 1) << s; }\n\
        static inline unsigned weight(unsigned long w) {\n\
            return __builtin_constant_p(w) ? (unsigned)__builtin_popcountl(w) : 99;\n\
        }\n\
        int eval(void) {\n\
            unsigned long map[1];\n\
            unsigned long word = 0;\n\
            int res;\n\
            clear_all(map);\n\
            if (!bitop(test, 7, map)) set_range(map, 5, 2);\n\
            res = weight(map[0] & 0xfffff);\n\
            if (!__builtin_constant_p(res) || res != 2) not_folded();\n\
            bitop(flip, 31, &word);\n\
            word >>= 11;\n\
            res = !bitop(test, 18, &word);\n\
            if (!__builtin_constant_p(res) || !res) not_folded();\n\
            return res;\n\
        }\n\
        int eval_rt(unsigned long seed) {\n\
            unsigned long word = seed;\n\
            int res = !bitop(test, 18, &word);\n\
            if (!__builtin_constant_p(res)) runtime_word();\n\
            return res;\n\
        }\n";
    for &target in super::ELF_TARGETS {
        let prog = crate::Compiler::with_options(
            alloc::string::String::from(SRC),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
        let opt = emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new().with_optimize()
            },
        )
        .unwrap_or_else(|e| panic!("emit -O for {target:?}: {e}"));
        let syms = elf_symbol_shndx(&opt);
        assert!(
            syms.iter().any(|(n, _)| n == "runtime_word"),
            "{target:?}: a word loaded from a parameter keeps its query open"
        );
    }
}

/// A local whose address escapes keeps its frame slot, so every read of
/// it is a reload. What the body last stored into that slot still bounds
/// the reload, which is what decides the signedness tag a type-checked
/// `clamp` asserts on: a call fills `val` through its address, `val &= 7`
/// bounds it, and the clamp compares it against an `unsigned` field.
/// Without the mask the tag really is open and the call stays, and
/// without `-O` both stay.
#[cfg(feature = "optimizer")]
#[test]
fn stored_bound_decides_a_clamp_signedness_assert() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "\
        extern void __compiletime_assert_612(void) __attribute__((__error__(\"clamp() signedness error\")));\n\
        extern void __compiletime_assert_613(void) __attribute__((__warning__(\"held\")));\n\
        extern int read_reg(void *m, unsigned reg, int *val);\n\
        struct desc { unsigned int count; };\n\
        struct dev { struct desc *desc; };\n\
        #define TAG(v) ((((typeof(v))(-1)) < (typeof(v))1) \\\n\
                ? (2 + (__builtin_constant_p((long long)(v) >= 0) && ((long long)(v) >= 0))) \\\n\
                : (1 + 2 * (sizeof(v) < 4)))\n\
        #define CLAMP(a, b, c, fail) ({ __auto_type __v = (a); __auto_type __l = (b); __auto_type __h = (c); \\\n\
                do { if (!(!(!(TAG(__v) & TAG(__l) & TAG(__h))))) fail(); } while (0); \\\n\
                ((__v) >= (__h) ? (__h) : ((__v) <= (__l) ? (__l) : (__v))); })\n\
        int bounded(void *m, struct dev *dev) {\n\
            int val;\n\
            if (read_reg(m, 0x2c, &val)) return -1;\n\
            val = val & 0x7;\n\
            return CLAMP(val, 1, dev->desc->count, __compiletime_assert_612) - 1;\n\
        }\n\
        int open_range(void *m, struct dev *dev) {\n\
            int val;\n\
            if (read_reg(m, 0x2c, &val)) return -1;\n\
            return CLAMP(val, 1, dev->desc->count, __compiletime_assert_613) - 1;\n\
        }\n";
    for &target in super::ELF_TARGETS {
        let prog = crate::Compiler::with_options(
            alloc::string::String::from(SRC),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile for {target:?}: {e}"));
        let opt = emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new().with_optimize()
            },
        )
        .unwrap_or_else(|e| panic!("emit -O for {target:?}: {e}"));
        let syms = elf_symbol_shndx(&opt);
        assert!(
            !syms.iter().any(|(n, _)| n == "__compiletime_assert_612"),
            "{target:?}: the mask must bound the reload and settle the tag"
        );
        assert!(
            syms.iter().any(|(n, _)| n == "__compiletime_assert_613"),
            "{target:?}: an unbounded reload must keep its call"
        );
        let plain = emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::new()
            },
        )
        .expect_err("without -O the call stays")
        .to_string();
        assert!(
            plain.contains("call to `__compiletime_assert_612` declared with attribute error"),
            "{target:?}: without -O the tag stays a runtime test, and is diagnosed: {plain}"
        );
    }
}

/// `(offset, symbol name, addend)` for every `.rela.text` entry whose
/// type is `R_X86_64_PLT32` (4): the branches this unit leaves for the
/// linker to resolve by name.
fn x64_branch_relocs(obj: &[u8]) -> alloc::vec::Vec<(u64, alloc::string::String, i64)> {
    let sections = elf_section_bodies(obj);
    let body = |n: &str| {
        sections
            .iter()
            .find(|(name, _)| name == n)
            .map(|(_, b)| b.clone())
            .unwrap_or_default()
    };
    let (rela, symtab, strtab) = (body(".rela.text"), body(".symtab"), body(".strtab"));
    let mut out = alloc::vec::Vec::new();
    for e in rela.as_chunks::<24>().0.iter() {
        let r_offset = u64::from_le_bytes(e[0..8].try_into().unwrap());
        let r_info = u64::from_le_bytes(e[8..16].try_into().unwrap());
        let r_addend = i64::from_le_bytes(e[16..24].try_into().unwrap());
        if r_info & 0xffff_ffff != 4 {
            continue;
        }
        let sym = (r_info >> 32) as usize;
        let name_off =
            u32::from_le_bytes(symtab[sym * 24..sym * 24 + 4].try_into().unwrap()) as usize;
        let end = strtab[name_off..].iter().position(|&b| b == 0).unwrap() + name_off;
        out.push((
            r_offset,
            alloc::string::String::from_utf8_lossy(&strtab[name_off..end]).into_owned(),
            r_addend,
        ));
    }
    out
}

/// Compile `src` to a relocatable object for `target` under `hardening`.
fn emit_hardened(
    src: &str,
    target: crate::Target,
    hardening: crate::Hardening,
) -> alloc::vec::Vec<u8> {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    let prog = crate::Compiler::with_options(
        alloc::string::String::from(src),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        hardening,
        ..NativeOptions::default()
    };
    emit_native_with_options(&prog, target, opts).unwrap_or_else(|e| panic!("emit: {e}"))
}

/// One unit reaching every site the mitigations touch: a return, an
/// indirect call, a switch-table dispatch and a computed goto.
const HARDENING_SRC: &str = "\
    typedef int (*fp)(int);\n\
    int viaptr(fp f, int x) { int a = f(x); return a + 1; }\n\
    int sw(int x) {\n\
      switch (x) {\n\
      case 0: return 10; case 1: return 21; case 2: return 32; case 3: return 43;\n\
      case 4: return 54; case 5: return 65; case 6: return 76; case 7: return 87;\n\
      case 8: return 98; default: return -1;\n\
      }\n\
    }\n\
    int cgoto(int x) {\n\
      static void *tab[] = { &&a, &&b };\n\
      goto *tab[x & 1];\n\
      a: return 1;\n\
      b: return 2;\n\
    }\n";

/// Every `FF /2` (indirect call) and `FF /4` (indirect jump) instruction,
/// whether register- or memory-indirect.
fn x64_indirect_forms(text: &[u8]) -> usize {
    super::perf_codegen::x64_insns(text)
        .iter()
        .filter(|i| i.op == 0xFF && i.modrm.is_some_and(|m| matches!((m >> 3) & 7, 2 | 4)))
        .count()
}

#[cfg(badc_x86_64)]
#[test]
fn x64_function_return_thunk_replaces_every_ret() {
    // `-mfunction-return=thunk-extern`: each return becomes a `jmp rel32`
    // (0xE9) with a zero displacement and a PLT32 relocation naming the
    // externally provided return thunk, addend -4.
    let plain = emit_hardened(
        HARDENING_SRC,
        crate::Target::LinuxX64,
        crate::Hardening::NONE,
    );
    let hardened = emit_hardened(
        HARDENING_SRC,
        crate::Target::LinuxX64,
        crate::Hardening {
            function_return_thunk: true,
            ..crate::Hardening::NONE
        },
    );
    assert!(
        elf_text(&plain).contains(&0xC3),
        "the unhardened object returns by `ret`"
    );

    let text = elf_text(&hardened);
    let thunk: alloc::vec::Vec<_> = x64_branch_relocs(&hardened)
        .into_iter()
        .filter(|(_, n, _)| n == "__x86_return_thunk")
        .collect();
    assert!(
        !thunk.is_empty(),
        "the hardened object branches to the return thunk"
    );
    for (off, _, addend) in &thunk {
        assert_eq!(*addend, -4, "branch relocation addend");
        // The relocation lands on the rel32 field, so the byte before it
        // is the `jmp rel32` opcode and the displacement stays zero.
        assert_eq!(text[*off as usize - 1], 0xE9, "jmp rel32 opcode");
        assert_eq!(&text[*off as usize..*off as usize + 4], [0, 0, 0, 0]);
    }
}

#[cfg(badc_x86_64)]
#[test]
fn x64_indirect_branch_thunk_covers_call_switch_and_computed_goto() {
    // `-mindirect-branch=thunk-extern`: the indirect call, the
    // switch-table dispatch and the computed goto each become a direct
    // branch to the thunk named for the register holding the target.
    let plain = emit_hardened(
        HARDENING_SRC,
        crate::Target::LinuxX64,
        crate::Hardening::NONE,
    );
    let hardened = emit_hardened(
        HARDENING_SRC,
        crate::Target::LinuxX64,
        crate::Hardening {
            indirect_branch: crate::IndirectBranch::ThunkExtern,
            ..crate::Hardening::NONE
        },
    );
    let names: alloc::vec::Vec<alloc::string::String> = x64_branch_relocs(&hardened)
        .into_iter()
        .map(|(_, n, _)| n)
        .filter(|n| n.starts_with("__x86_indirect_thunk_"))
        .collect();
    assert!(
        names.len() >= 3,
        "call, switch dispatch and computed goto all thunked, got {names:?}"
    );
    assert!(
        x64_indirect_forms(&elf_text(&plain)) >= 3,
        "the unhardened object has indirect transfers"
    );
    assert_eq!(
        x64_indirect_forms(&elf_text(&hardened)),
        0,
        "no indirect transfer survives"
    );
}

/// `(offset, type, symbol name, addend)` for every `.rela.text` entry.
fn elf_text_relocs(obj: &[u8]) -> alloc::vec::Vec<(usize, u32, alloc::string::String, i64)> {
    let sections = elf_section_bodies(obj);
    let body = |n: &str| {
        (sections.iter().find(|(name, _)| name == n))
            .map(|(_, b)| b.clone())
            .unwrap_or_default()
    };
    let (rela, symtab, strtab) = (body(".rela.text"), body(".symtab"), body(".strtab"));
    let name = |sym: usize| {
        let at = u32::from_le_bytes(symtab[sym * 24..sym * 24 + 4].try_into().unwrap()) as usize;
        let end = strtab[at..].iter().position(|&b| b == 0).unwrap() + at;
        alloc::string::String::from_utf8_lossy(&strtab[at..end]).into_owned()
    };
    (rela.as_chunks::<24>().0.iter())
        .map(|e| {
            let info = u64::from_le_bytes(e[8..16].try_into().unwrap());
            (
                u64::from_le_bytes(e[0..8].try_into().unwrap()) as usize,
                info as u32,
                name((info >> 32) as usize),
                i64::from_le_bytes(e[16..24].try_into().unwrap()),
            )
        })
        .collect()
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
fn guard_cf_checks_an_indirect_call_through_the_guard_pointer() {
    // `-mguard=cf`: x86-64 moves the call's target to rax and calls
    // `[rip + __guard_dispatch_icall_fptr]`; AArch64 moves it to x15, calls
    // `__guard_check_icall_fptr` through x16, then `blr x15`. The switch
    // dispatch and the computed goto are jumps, which the guard leaves.
    let guard = crate::Hardening {
        guard_cf: true,
        ..crate::Hardening::NONE
    };
    let obj = emit_hardened(HARDENING_SRC, crate::Target::WindowsX64, guard);
    let text = elf_text(&obj);
    let calls = |t: &[u8]| {
        super::perf_codegen::x64_insns(t)
            .iter()
            .filter(|i| i.op == 0xFF && i.modrm.is_some_and(|m| (m >> 3) & 7 == 2 && m != 0x15))
            .count()
    };
    let relocs = elf_text_relocs(&obj);
    let dispatch: alloc::vec::Vec<_> = (relocs.iter())
        .filter(|r| r.2 == "__guard_dispatch_icall_fptr")
        .collect();
    assert_eq!(dispatch.len(), 1, "{relocs:?}");
    let &(at, rtype, _, addend) = dispatch[0];
    // R_X86_64_PC32 on the disp32 of `rex.w call [rip + disp32]`.
    assert_eq!((rtype, addend), (2, -4));
    assert_eq!(&text[at - 3..at + 4], [0x48, 0xFF, 0x15, 0, 0, 0, 0]);
    assert_eq!(calls(&text), 0, "no unguarded indirect call survives");
    let plain = emit_hardened(
        HARDENING_SRC,
        crate::Target::WindowsX64,
        crate::Hardening::NONE,
    );
    assert_eq!(calls(&elf_text(&plain)), 1);
    assert_eq!(
        x64_indirect_forms(&text),
        x64_indirect_forms(&elf_text(&plain)),
        "the guard call replaces the indirect call and the jumps keep their form"
    );

    let obj = emit_hardened(HARDENING_SRC, crate::Target::WindowsAarch64, guard);
    let text = elf_text(&obj);
    let word = |at: usize| u32::from_le_bytes(text[at..at + 4].try_into().unwrap());
    let relocs = elf_text_relocs(&obj);
    let check: alloc::vec::Vec<_> = (relocs.iter())
        .filter(|r| r.2 == "__guard_check_icall_fptr")
        .collect();
    // R_AARCH64_ADR_PREL_PG_HI21 and R_AARCH64_ADD_ABS_LO12_NC.
    let types: alloc::vec::Vec<_> = check.iter().map(|r| r.1).collect();
    assert_eq!(types, [275, 277], "{relocs:?}");
    let at = check[0].0;
    // mov x15, xN; adrp x16; add x16; ldr x16, [x16]; blr x16; blr x15.
    assert_eq!(word(at - 4) & 0xFFE0_FFFF, 0xAA00_03EF, "mov x15, xN");
    assert_eq!(word(at + 8), 0xF940_0210, "ldr x16, [x16]");
    assert_eq!(word(at + 12), 0xD63F_0200, "blr x16");
    assert_eq!(word(at + 16), 0xD63F_01E0, "blr x15");
}

#[cfg(badc_x86_64)]
#[test]
fn x64_indirect_branch_thunk_inline_embeds_the_retpoline() {
    // `-mindirect-branch=thunk-inline` (the vDSO's form: no external
    // symbol may be named): every indirect transfer embeds the
    // retpoline. The capture loop is `pause; lfence; jmp .-7` and the
    // slot overwrite follows; a call site hops over the body first so
    // the continuation stays after the site.
    const CAPTURE: &[u8] = &[0xF3, 0x90, 0x0F, 0xAE, 0xE8, 0xEB, 0xF9];
    const CALL_HEAD: &[u8] = &[0xEB, 0x11, 0xE8, 0x07, 0x00, 0x00, 0x00];
    const JMP_HEAD: &[u8] = &[0xE8, 0x07, 0x00, 0x00, 0x00, 0xF3, 0x90];
    let hardened = emit_hardened(
        HARDENING_SRC,
        crate::Target::LinuxX64,
        crate::Hardening {
            indirect_branch: crate::IndirectBranch::ThunkInline,
            ..crate::Hardening::NONE
        },
    );
    assert!(
        x64_branch_relocs(&hardened)
            .iter()
            .all(|(_, n, _)| !n.starts_with("__x86_indirect_thunk_")),
        "inline form names no thunk symbol"
    );
    let text = elf_text(&hardened);
    let count = |pat: &[u8]| text.windows(pat.len()).filter(|w| *w == pat).count();
    assert!(
        count(CAPTURE) >= 3,
        "call, switch dispatch and computed goto each embed the capture"
    );
    assert!(count(CALL_HEAD) >= 1, "call form hops over the body");
    assert!(
        count(JMP_HEAD) >= 1,
        "jump form enters the capture directly"
    );
    assert_eq!(
        x64_indirect_forms(&text),
        0,
        "no indirect transfer survives"
    );
}

/// A call to another unit's function whose result the caller returns
/// unchanged is a sibling call at -O2: the epilogue runs and `jmp` (0xE9)
/// reaches the callee by a PLT32 relocation. The declaration supplies the
/// return contract a definition in the unit would. A declaration without
/// a prototype or with a variadic one keeps the call, and
/// `-fno-optimize-sibling-calls` keeps every call.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_returned_call_to_another_unit_is_a_sibling_call() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "extern long ext(long, long);\n\
        long tail(long x) { return ext(x + 1, 2); }\n\
        extern long ext_unprototyped();\n\
        long unprototyped(long x) { return ext_unprototyped(x); }\n\
        extern int ext_variadic(const char *, ...);\n\
        int variadic(const char *s) { return ext_variadic(s); }\n";
    let emit = |sibling_calls: bool| {
        let prog = crate::Compiler::with_options(
            alloc::string::String::from(SRC),
            crate::Target::LinuxX64,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile: {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            sibling_calls: Some(sibling_calls),
            ..NativeOptions::new().with_optimize()
        };
        emit_native_with_options(&prog, crate::Target::LinuxX64, opts)
            .unwrap_or_else(|e| panic!("emit: {e}"))
    };
    // The opcode ahead of the branch relocation naming `callee`.
    let opcode = |obj: &[u8], callee: &str| {
        let text = elf_text(obj);
        let (off, _, _) = x64_branch_relocs(obj)
            .into_iter()
            .find(|(_, n, _)| n == callee)
            .unwrap_or_else(|| panic!("no branch to {callee}"));
        text[off as usize - 1]
    };
    let on = emit(true);
    assert_eq!(opcode(&on, "ext"), 0xE9, "the returned call is a jump");
    for callee in ["ext_unprototyped", "ext_variadic"] {
        assert_eq!(opcode(&on, callee), 0xE8, "{callee} keeps its call");
    }
    assert_eq!(opcode(&emit(false), "ext"), 0xE8, "the flag keeps the call");
}

/// A function returning a narrow integer returns a callee of its own
/// return type with a jump: the callee leaves the register under the
/// contract the caller's return states, so its result needs no extension
/// first (System V AMD64 3.2.3 leaves the bits past the type unspecified).
/// A return that converts to another type keeps the call and the
/// extension.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_returned_call_of_the_same_narrow_type_is_a_sibling_call() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "unsigned char uc(void); unsigned char r_uc(void) { return uc(); }\n\
        signed char sc(void); signed char r_sc(void) { return sc(); }\n\
        short sh(void); short r_sh(void) { return sh(); }\n\
        unsigned short us(void); unsigned short r_us(void) { return us(); }\n\
        _Bool bo(void); _Bool r_bo(void) { return bo(); }\n\
        int in(int); int r_in(int x) { return in(x + 1); }\n\
        unsigned char uc2(void); int r_widened(void) { return uc2(); }\n\
        short sh2(void); signed char r_narrowed(void) { return sh2(); }\n";
    let prog = crate::Compiler::with_options(
        alloc::string::String::from(SRC),
        crate::Target::LinuxX64,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::new().with_optimize()
    };
    let obj = emit_native_with_options(&prog, crate::Target::LinuxX64, opts)
        .unwrap_or_else(|e| panic!("emit: {e}"));
    let text = elf_text(&obj);
    let relocs = x64_branch_relocs(&obj);
    let opcode = |callee: &str| {
        let (off, _, _) = relocs
            .iter()
            .find(|(_, n, _)| n == callee)
            .unwrap_or_else(|| panic!("no branch to {callee}"));
        text[*off as usize - 1]
    };
    for callee in ["uc", "sc", "sh", "us", "bo", "in"] {
        assert_eq!(opcode(callee), 0xE9, "the call of {callee} is a jump");
    }
    for callee in ["uc2", "sh2"] {
        assert_eq!(
            opcode(callee),
            0xE8,
            "{callee}'s result converts, so it keeps its call"
        );
    }
}

/// A function that calls a returns-twice function keeps its returned call:
/// `longjmp` back to the `setjmp` resumes in this function's frame (C99
/// 7.13.2.1), which a sibling call would have torn down.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn x64_a_function_calling_setjmp_makes_no_sibling_call() {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    const SRC: &str = "typedef long jmp_buf[8];\n\
        int setjmp(jmp_buf);\n\
        extern jmp_buf env;\n\
        extern long ext(long);\n\
        extern long ext2(long);\n\
        long guarded(long x) { if (setjmp(env)) return -1; return ext(x); }\n\
        long plain(long x) { return ext2(x); }\n";
    let prog = crate::Compiler::with_options(
        alloc::string::String::from(SRC),
        crate::Target::LinuxX64,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::new().with_optimize()
    };
    let obj = emit_native_with_options(&prog, crate::Target::LinuxX64, opts)
        .unwrap_or_else(|e| panic!("emit: {e}"));
    let text = elf_text(&obj);
    let relocs = x64_branch_relocs(&obj);
    let opcode = |callee: &str| {
        let (off, _, _) = relocs
            .iter()
            .find(|(_, n, _)| n == callee)
            .unwrap_or_else(|| panic!("no branch to {callee}"));
        text[*off as usize - 1]
    };
    assert_eq!(
        opcode("ext"),
        0xE8,
        "after setjmp the returned call stays a call"
    );
    assert_eq!(opcode("ext2"), 0xE9, "without one it is a jump");
}

#[cfg(badc_x86_64)]
#[test]
fn x64_direct_tail_call_is_not_routed_through_a_thunk() {
    // A call in tail position becomes a direct `jmp` to the callee: it is
    // neither a return nor an indirect branch. The callee's own epilogue
    // carries the return thunk, so converting this site would enter the
    // thunk instead of the callee.
    const SRC: &str = "static int leaf(int x) { return x + 1; }\n\
                       int tail(int x) { return leaf(x); }\n";
    let hardened = emit_hardened(
        SRC,
        crate::Target::LinuxX64,
        crate::Hardening {
            function_return_thunk: true,
            indirect_branch: crate::IndirectBranch::ThunkExtern,
            ..crate::Hardening::NONE
        },
    );
    // `leaf` is defined here, so the tail branch resolves inside the unit
    // and names no thunk; only the two returns reach the return thunk.
    let relocs = x64_branch_relocs(&hardened);
    assert!(
        !relocs.is_empty() && relocs.iter().all(|(_, n, _)| n == "__x86_return_thunk"),
        "the tail branch stays a direct jump: {relocs:?}"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn x64_harden_sls_traps_after_ret_and_indirect_jmp() {
    // `-mharden-sls=return` puts an int3 after each `ret`;
    // `=indirect-jmp` after each indirect jump: `C3 CC` and `FF E0 CC`
    // for the two. A byte scan alone cannot tell an opcode from a
    // displacement or SIB byte holding the same value, so each
    // case uses a fixture with exactly one guarded transfer and checks
    // the one-byte growth as well as the pattern.
    const ONE_RET: &str = "int f(int x) { return x + 1; }\n";
    const ONE_INDIRECT: &str = "int g(int x) {\n\
          static void *tab[] = { &&a, &&b };\n\
          goto *tab[x & 1];\n\
          a: return 1;\n\
          b: return 2;\n\
        }\n";
    let text =
        |src: &str, h: crate::Hardening| elf_text(&emit_hardened(src, crate::Target::LinuxX64, h));

    let sls_return = crate::Hardening {
        sls_return: true,
        ..crate::Hardening::NONE
    };
    let sls_jmp = crate::Hardening {
        sls_indirect_jmp: true,
        ..crate::Hardening::NONE
    };

    // One function, one return: the trap adds exactly one byte, and the
    // text ends `C3 CC`.
    let plain = text(ONE_RET, crate::Hardening::NONE);
    let trapped = text(ONE_RET, sls_return);
    assert_eq!(*plain.last().unwrap(), 0xC3, "the fixture ends in `ret`");
    assert_eq!(trapped.len(), plain.len() + 1, "one trap, one byte");
    assert_eq!(trapped[trapped.len() - 2..], [0xC3, 0xCC]);

    // Two returns and one indirect jump. `return` traps the two returns
    // and leaves the jump bare; `indirect-jmp` does the reverse, so the
    // selectors are independent rather than one combined switch.
    let plain = text(ONE_INDIRECT, crate::Hardening::NONE);
    assert_eq!(
        text(ONE_INDIRECT, sls_return).len(),
        plain.len() + 2,
        "`return` traps both returns and not the jump"
    );
    let trapped = text(ONE_INDIRECT, sls_jmp);
    assert_eq!(
        trapped.len(),
        plain.len() + 1,
        "`indirect-jmp` traps the jump and neither return"
    );
    let trapped_insns = super::perf_codegen::x64_insns(&trapped);
    assert!(
        trapped_insns.windows(2).any(|w| {
            w[0].op == 0xFF && w[0].modrm.is_some_and(|m| (m >> 3) & 7 == 4) && w[1].op == 0xCC
        }),
        "the trap follows the indirect jump"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn x64_return_thunk_suppresses_the_sls_return_trap() {
    // A thunked return leaves no `ret` for the trap to guard, and the
    // branch into the thunk is not an indirect jump, so no int3 follows
    // it under `-mharden-sls=all -mfunction-return=thunk-extern`.
    let obj = emit_hardened(
        "int f(int x) { return x + 1; }\n",
        crate::Target::LinuxX64,
        crate::Hardening {
            function_return_thunk: true,
            sls_return: true,
            sls_indirect_jmp: true,
            ..crate::Hardening::NONE
        },
    );
    let text = elf_text(&obj);
    assert!(!text.contains(&0xC3), "no `ret` at a thunked return");
    assert!(!text.contains(&0xCC), "no trap at a thunked return");
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn x64_naked_function_gets_no_return_thunk() {
    // A naked function's inline-asm body is the whole function and
    // supplies its own transfer (`iretq`, `sysretq`, a bare `ret`). The
    // compiler emits no epilogue for it, so no return thunk either.
    const SRC: &str = "__attribute__((naked)) void n(void) { __asm__ volatile(\"ret\"); }\n";
    let obj = emit_hardened(
        SRC,
        crate::Target::LinuxX64,
        crate::Hardening {
            function_return_thunk: true,
            ..crate::Hardening::NONE
        },
    );
    assert!(
        x64_branch_relocs(&obj).is_empty(),
        "a naked body keeps its own return"
    );
    assert!(
        elf_text(&obj).contains(&0xC3),
        "the asm-supplied `ret` survives"
    );
}

#[cfg(badc_aarch64)]
#[test]
fn a64_branch_protection_lands_pads_at_entries_and_indirect_targets() {
    // `-mbranch-protection=bti`: `BTI C` opens every function, since an
    // entry is reachable by `BLR` and by a `BR` through x16/x17; `BTI J`
    // opens every block a `BR` can enter (switch-table successors,
    // computed-goto labels).
    const BTI_C: u32 = 0xD503_245F;
    const BTI_J: u32 = 0xD503_249F;
    let words = |o: &[u8]| -> alloc::vec::Vec<u32> {
        elf_text(o)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .collect()
    };
    let plain = words(&emit_hardened(
        HARDENING_SRC,
        crate::Target::LinuxAarch64,
        crate::Hardening::NONE,
    ));
    let hardened = words(&emit_hardened(
        HARDENING_SRC,
        crate::Target::LinuxAarch64,
        crate::Hardening {
            bti: true,
            ..crate::Hardening::NONE
        },
    ));
    assert_eq!(
        plain.iter().filter(|&&w| w == BTI_C || w == BTI_J).count(),
        0,
        "no landing pad without the flag"
    );
    assert_eq!(
        hardened.iter().filter(|&&w| w == BTI_C).count(),
        3,
        "one entry pad per function in the fixture"
    );
    assert!(
        hardened.iter().filter(|&&w| w == BTI_J).count() >= 3,
        "switch and computed-goto targets take a jump pad"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn a64_branch_protection_skips_a_naked_body() {
    // Same admission rule as the x86 return thunk: a naked function's
    // body is the entire function, so nothing is prefixed to it.
    const SRC: &str = "__attribute__((naked)) void n(void) { __asm__ volatile(\"ret\"); }\n";
    let obj = emit_hardened(
        SRC,
        crate::Target::LinuxAarch64,
        crate::Hardening {
            bti: true,
            ..crate::Hardening::NONE
        },
    );
    let first = u32::from_le_bytes(elf_text(&obj)[0..4].try_into().unwrap());
    assert_ne!(first, 0xD503_245F, "no pad ahead of a naked body");
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn a64_asm_template_ending_in_data_pads_only_ahead_of_an_instruction() {
    // An executable section's counter reaches the instruction boundary
    // when an instruction is assembled out of the data mapping state, not
    // at the end of a data run. A naked function's body is its
    // inline asm, so a template ending in a data directive is the last
    // content of the section and takes no padding; an ordinary function's
    // epilogue follows, and the padding is the gap ahead of it.
    const NAKED: &str = "__attribute__((naked)) void f(void) { __asm__(\".byte 9\"); }\n";
    const NAKED_TWO: &str = "__attribute__((naked)) void f(void) \
         { __asm__(\".byte 9\"); __asm__(\".byte 8\"); }\n";
    const NAKED_THEN_INSN: &str = "__attribute__((naked)) void f(void) \
         { __asm__(\".byte 9\"); __asm__(\"nop\"); }\n";
    const ORDINARY: &str = "void f(void) { __asm__(\".byte 9\"); }\n";
    let text = |src: &str| {
        elf_text(&emit_hardened(
            src,
            crate::Target::LinuxAarch64,
            crate::Hardening::NONE,
        ))
    };
    assert_eq!(text(NAKED), alloc::vec![0x09], "a naked body pads nothing");
    assert_eq!(
        text(NAKED_TWO),
        alloc::vec![0x09, 0x08],
        "consecutive data templates stay adjacent"
    );
    assert_eq!(
        text(NAKED_THEN_INSN),
        alloc::vec![0x09, 0, 0, 0, 0x1f, 0x20, 0x03, 0xd5],
        "an instruction in a later template takes the padding"
    );
    assert_eq!(
        text(ORDINARY)[..4],
        [0x09, 0, 0, 0],
        "an epilogue takes the padding"
    );
    // A naked function preserves nothing, so a clobber leaves the body the
    // data byte and there is nothing after it to pad ahead of.
    const NAKED_CLOBBER: &str = "__attribute__((naked)) void f(void) \
         { __asm__(\".byte 9\" ::: \"x5\"); }\n";
    assert_eq!(
        text(NAKED_CLOBBER),
        alloc::vec![0x09],
        "a naked clobber adds no exit work"
    );
    // An ordinary function preserves the ABI-reserved registers at the site,
    // so a clobber of one gives the block a restore and the padding is the
    // gap ahead of it rather than the end of the body.
    const ORDINARY_CLOBBER: &str = "void f(void) \
         { __asm__(\".byte 9\" ::: \"x19\"); }\n";
    let clobber = text(ORDINARY_CLOBBER);
    let at = clobber
        .iter()
        .position(|&b| b == 0x09)
        .expect("the data byte");
    assert_eq!(
        clobber[at..at + 4],
        [0x09, 0, 0, 0],
        "the restore takes the padding"
    );
    assert_eq!(clobber.len() % 4, 0, "the body ends on an instruction");
    // The mapping state spans the section, so the next function's entry pays
    // the padding its predecessor's data tail left owing: `g` is at 1 and
    // its first instruction at 4.
    const TWO_NAKED: &str = "__attribute__((naked)) void f(void) \
         { __asm__(\".byte 9\"); }\n\
         __attribute__((naked)) void g(void) { __asm__(\"nop\"); }\n";
    assert_eq!(
        text(TWO_NAKED),
        alloc::vec![0x09, 0, 0, 0, 0x1f, 0x20, 0x03, 0xd5],
        "the next function's entry takes the padding"
    );
    const NAKED_THEN_ORDINARY: &str = "__attribute__((naked)) void f(void) \
         { __asm__(\".byte 9\"); }\n\
         int g(int x) { return x + 1; }\n";
    assert_eq!(
        text(NAKED_THEN_ORDINARY)[..4],
        [0x09, 0, 0, 0],
        "an ordinary entry takes it too"
    );
}

const PACIASP: u32 = 0xD503_233F;
const AUTIASP: u32 = 0xD503_23BF;
const A64_RET: u32 = 0xD65F_03C0;

/// The three frame shapes the signing decision distinguishes. `leaf`
/// takes no frame at all (no param spill, no callee save, no call), so
/// x30 is never stored; `framed` saves it across a call; `vla` moves sp
/// at run time and restores it from x29 on the way out.
const PAC_LEAF_SRC: &str = "int leaf(void) { return 1; }\n";
const PAC_FRAMED_SRC: &str = "extern int g(int);\nint framed(int x) { return g(x) + 1; }\n";
const PAC_VLA_SRC: &str = "int vla(int n) { int a[n]; a[0] = n; for (int i = 1; i < n; i++) a[i] = a[i-1] + i; \
     return a[n-1]; }\n";

/// `.text` as instruction words.
fn a64_words(obj: &[u8]) -> alloc::vec::Vec<u32> {
    elf_text(obj)
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect()
}

fn a64_pac_words(src: &str, hardening: crate::Hardening) -> alloc::vec::Vec<u32> {
    a64_words(&emit_hardened(src, crate::Target::LinuxAarch64, hardening))
}

const PAC_RET_ONLY: crate::Hardening = crate::Hardening {
    pac_ret: true,
    ..crate::Hardening::NONE
};

#[cfg(badc_aarch64)]
#[test]
fn a64_pac_ret_signs_a_function_that_stores_the_link_register() {
    // `-mbranch-protection=pac-ret`: `paciasp` opens the function and
    // `autiasp` closes it, one pair per emitted return.
    for src in [PAC_FRAMED_SRC, PAC_VLA_SRC] {
        let plain = a64_pac_words(src, crate::Hardening::NONE);
        assert_eq!(
            plain
                .iter()
                .filter(|&&w| w == PACIASP || w == AUTIASP)
                .count(),
            0,
            "no signing without the flag"
        );
        let signed = a64_pac_words(src, PAC_RET_ONLY);
        assert_eq!(signed.first().copied(), Some(PACIASP), "signs at entry");
        let rets = signed.iter().filter(|&&w| w == A64_RET).count();
        assert_eq!(
            signed.iter().filter(|&&w| w == AUTIASP).count(),
            rets,
            "one authentication per return"
        );
        assert_eq!(
            signed.iter().filter(|&&w| w == PACIASP).count(),
            1,
            "one signature per function"
        );
    }
}

#[cfg(badc_aarch64)]
#[test]
fn a64_pac_ret_authenticates_with_sp_at_its_entry_value() {
    // `autiasp` salts with sp, so it has to sit after the last teardown
    // instruction -- immediately ahead of the `ret` it protects.
    for src in [PAC_FRAMED_SRC, PAC_VLA_SRC] {
        let w = a64_pac_words(src, PAC_RET_ONLY);
        let rets: alloc::vec::Vec<usize> = w
            .iter()
            .enumerate()
            .filter(|&(_, &x)| x == A64_RET)
            .map(|(i, _)| i)
            .collect();
        assert!(!rets.is_empty(), "the fixture returns");
        for i in rets {
            assert_eq!(w[i - 1], AUTIASP, "`autiasp` directly precedes the `ret`");
        }
    }
}

#[cfg(badc_aarch64)]
#[test]
fn a64_pac_ret_leaves_a_frameless_leaf_unsigned() {
    // A full leaf never stores x30, so no return address exists on the
    // stack to protect and the pair would be pure cost.
    let w = a64_pac_words(PAC_LEAF_SRC, PAC_RET_ONLY);
    assert_eq!(
        w.iter().filter(|&&x| x == PACIASP || x == AUTIASP).count(),
        0,
        "no pair around a frameless leaf"
    );
    assert!(w.contains(&A64_RET), "the leaf still returns");
}

#[cfg(badc_aarch64)]
#[test]
fn a64_pac_ret_leaf_signs_a_frameless_leaf() {
    // `-mbranch-protection=pac-ret+leaf`: a full leaf signs the return
    // address it keeps in x30 as well, with the pair around its body and
    // `autiasp` directly ahead of the `ret`; under `bti` the signature
    // stands in for the landing pad.
    let leaf_too = crate::Hardening {
        pac_ret: true,
        pac_ret_leaf: true,
        ..crate::Hardening::NONE
    };
    for hardening in [
        leaf_too,
        crate::Hardening {
            bti: true,
            ..leaf_too
        },
    ] {
        let w = a64_pac_words(PAC_LEAF_SRC, hardening);
        assert_eq!(w.first().copied(), Some(PACIASP), "signs at entry");
        let rets: alloc::vec::Vec<usize> = w
            .iter()
            .enumerate()
            .filter(|&(_, &x)| x == A64_RET)
            .map(|(i, _)| i)
            .collect();
        assert!(!rets.is_empty(), "the leaf returns");
        for i in rets {
            assert_eq!(w[i - 1], AUTIASP, "`autiasp` directly precedes the `ret`");
        }
        assert_eq!(w.iter().filter(|&&x| x == PACIASP).count(), 1);
    }
    // A framed function signs once, as under plain `pac-ret`.
    let framed = a64_pac_words(PAC_FRAMED_SRC, leaf_too);
    assert_eq!(framed, a64_pac_words(PAC_FRAMED_SRC, PAC_RET_ONLY));
}

#[cfg(badc_aarch64)]
#[test]
fn a64_branch_protection_standard_opens_each_function_once() {
    // `standard` is `bti+pac-ret`. `PACIASP` is itself a landing pad for
    // the BTYPEs a function entry is reached with, so a signed function
    // takes no separate `BTI C`; an unsigned one still does.
    const BTI_C: u32 = 0xD503_245F;
    let both = crate::Hardening {
        bti: true,
        pac_ret: true,
        ..crate::Hardening::NONE
    };
    let leaf = a64_pac_words(PAC_LEAF_SRC, both);
    assert_eq!(leaf.first().copied(), Some(BTI_C), "unsigned leaf pads");
    assert_eq!(
        leaf.iter().filter(|&&w| w == PACIASP).count(),
        0,
        "the leaf is not signed"
    );
    let framed = a64_pac_words(PAC_FRAMED_SRC, both);
    assert_eq!(framed.first().copied(), Some(PACIASP), "signed entry");
    assert_eq!(
        framed.iter().filter(|&&w| w == BTI_C).count(),
        0,
        "no pad ahead of `paciasp`"
    );
}

#[cfg(all(badc_aarch64, feature = "inline-asm"))]
#[test]
fn a64_pac_ret_skips_a_naked_body() {
    // Same admission rule as the BTI pad: a naked function's body is the
    // entire function, so nothing is prefixed to it and its own `ret`
    // takes no authentication.
    const SRC: &str = "__attribute__((naked)) void n(void) { __asm__ volatile(\"ret\"); }\n";
    let w = a64_pac_words(SRC, PAC_RET_ONLY);
    assert_eq!(
        w.iter().filter(|&&x| x == PACIASP || x == AUTIASP).count(),
        0,
        "a naked body is emitted verbatim"
    );
}

#[cfg(badc_aarch64)]
#[test]
fn a64_return_address_strips_the_authentication_code() {
    // `__builtin_return_address` reads a slot `paciasp` signed, so the
    // raw load returns a pointer matching no symbol range. `xpaclri`
    // strips it. The hint is emitted whatever `-mbranch-protection`
    // selects, since it is a NOP without FEAT_PAuth; check the staging
    // register the hint form forces. A level above 0 reads the slot of the
    // record the walk reached through the same strip.
    const XPACLRI: u32 = 0xD503_20FF;
    // `ldr x30, [<Xn>, #8]` -- the offset field scales by 8.
    const LDR_X30_SLOT: u32 = 0xF940_0000 | (1 << 10) | 30;
    const RN_MASK: u32 = 0x1F << 5;
    for (src, level) in [
        (
            "void *ra(void) { return __builtin_return_address(0); }\n",
            0,
        ),
        (
            "void *ra(void) { return __builtin_return_address(1); }\n",
            1,
        ),
    ] {
        for hardening in [crate::Hardening::NONE, PAC_RET_ONLY] {
            let w = a64_pac_words(src, hardening);
            assert_eq!(
                w.iter().filter(|&&x| x == XPACLRI).count(),
                1,
                "level {level}: one strip per read, whatever the flag selects"
            );
            let at = w
                .iter()
                .position(|&x| x == XPACLRI)
                .expect("xpaclri emitted");
            // The hint reaches x30 only, so the slot has to load into it.
            let ldr = w[at - 1];
            assert_eq!(
                ldr & !RN_MASK,
                LDR_X30_SLOT,
                "level {level}: the strip follows `ldr x30, [xN, #8]`"
            );
            // Level 0 reads the current record; a walked level reads the
            // record the loaded frame pointer names.
            assert_eq!(
                (ldr & RN_MASK) >> 5 == 29,
                level == 0,
                "level {level}: the slot's base register"
            );
        }
    }
}

#[test]
fn hardening_absent_leaves_the_object_unchanged() {
    // The mitigations are opt-in: an object emitted with every field off
    // is byte-identical to one emitted with the option left at its
    // default, on both architectures.
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    for &target in super::ELF_TARGETS {
        let prog = crate::Compiler::with_options(
            alloc::string::String::from(HARDENING_SRC),
            target,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let baseline = emit_native_with_options(
            &prog,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..NativeOptions::default()
            },
        )
        .expect("emit");
        let explicit = emit_hardened(HARDENING_SRC, target, crate::Hardening::NONE);
        assert_eq!(
            baseline, explicit,
            "{target:?}: no drift with mitigations off"
        );
    }
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn x64_inline_asm_ret_is_left_verbatim() {
    // The mitigations apply to compiler-generated transfers. A `ret`
    // written in inline asm is the author's instruction and stays a bare
    // `ret`, while the same function's epilogue still takes the thunk.
    // Neither the text nor the operands of an asm statement are rewritten.
    const SRC: &str = "int f(int x) { __asm__ volatile(\"ret\"); return x + 1; }\n";
    let obj = emit_hardened(
        SRC,
        crate::Target::LinuxX64,
        crate::Hardening {
            function_return_thunk: true,
            sls_return: true,
            ..crate::Hardening::NONE
        },
    );
    assert!(
        elf_text(&obj).contains(&0xC3),
        "the asm-supplied `ret` survives untouched"
    );
    assert!(
        x64_branch_relocs(&obj)
            .iter()
            .any(|(_, n, _)| n == "__x86_return_thunk"),
        "the epilogue still takes the thunk"
    );
}

#[cfg(badc_x86_64)]
#[test]
fn x64_cf_protection_branch_lands_endbr_at_entries_and_indirect_targets() {
    // `-fcf-protection=branch`: `endbr64` (F3 0F 1E FA) opens every
    // function, since an entry is reachable by an indirect call, and
    // every block an indirect branch can enter (switch-table
    // successors, computed-goto labels). It is the only instruction CET
    // indirect-branch tracking permits such a transfer to land on.
    const ENDBR: [u8; 4] = [0xF3, 0x0F, 0x1E, 0xFA];
    let count = |o: &[u8]| elf_text(o).windows(4).filter(|w| *w == ENDBR).count();
    let plain = emit_hardened(
        HARDENING_SRC,
        crate::Target::LinuxX64,
        crate::Hardening::NONE,
    );
    let hardened = emit_hardened(
        HARDENING_SRC,
        crate::Target::LinuxX64,
        crate::Hardening {
            cf_protection_branch: true,
            ..crate::Hardening::NONE
        },
    );
    assert_eq!(count(&plain), 0, "no landing pad without the flag");
    // Three function entries plus the switch and computed-goto targets.
    assert!(
        count(&hardened) >= 3 + 3,
        "entries and indirect targets both padded, got {}",
        count(&hardened)
    );
    // The first bytes of the unit are a function entry.
    assert_eq!(elf_text(&hardened)[..4], ENDBR);
}

#[cfg(all(badc_x86_64, feature = "inline-asm"))]
#[test]
fn x64_cf_protection_skips_a_naked_body() {
    // Same admission rule as the return thunk and the aarch64 pad: a
    // naked function's body is the entire function.
    const SRC: &str = "__attribute__((naked)) void n(void) { __asm__ volatile(\"ret\"); }\n";
    let obj = emit_hardened(
        SRC,
        crate::Target::LinuxX64,
        crate::Hardening {
            cf_protection_branch: true,
            ..crate::Hardening::NONE
        },
    );
    // The body is the one-byte `ret` the asm supplied and nothing else.
    assert_eq!(elf_text(&obj), [0xC3], "no pad ahead of a naked body");
}

#[cfg(badc_x86_64)]
#[test]
fn scoped_fn_declaration_keeps_its_entity_for_the_link() {
    // A function declared only inside a block unbinds at scope exit
    // (C99 6.2.1p4), but the declared entity stays on the symbol slot
    // (6.2.2p4): the import scan and the encoders' variadic-callee
    // classification read it after every scope is unwound.
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "int f(void) { int scoped_vfn(const char *, ...); return scoped_vfn(\"x\", 1.5); }\n\
               int main(void) { return f(); }";
    let program = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .expect("compile");
    let sym = program
        .symbols
        .iter()
        .find(|s| s.name == "scoped_vfn")
        .expect("symbol");
    assert_eq!(sym.class, 0, "the name must unbind at scope exit");
    assert!(
        sym.is_fun_entity() && sym.is_variadic(),
        "the entity and its prototype must survive the unbind"
    );
    assert!(
        program
            .extern_function_imports
            .iter()
            .any(|(_, n)| n == "scoped_vfn"),
        "the unbound declaration still needs an import placeholder"
    );
    // System V x86_64 variadic calls set `al` to the FP-register
    // argument count; the classification reads the surviving entity.
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    assert!(
        bytes.windows(2).any(|w| w == [0xB0, 0x01]),
        "the call to the scoped variadic declaration must set al = 1"
    );
}

/// The walker reserves each label's SSA block through a table indexed by
/// `LabelId`, so a `goto` chain costs exactly one block per label and the
/// forward `goto` shares the block its labeled statement gets.
#[test]
fn a_goto_chain_reserves_one_block_per_label() {
    use crate::Target;
    let chain_blocks = |n: usize| -> usize {
        let mut src = alloc::string::String::from("int f(void) { int acc = 0;\n");
        for i in 0..n {
            src.push_str(&alloc::format!("goto L{i};\nL{i}: acc += {i};\n"));
        }
        src.push_str("return acc; }\nint main(void) { return f(); }\n");
        let program = super::compile_str_bare(&src);
        let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            Target::host(),
            false,
            false,
        )
        .expect("produce_ssa_funcs");
        funcs
            .iter()
            .find(|f| f.name == "f")
            .expect("f is walked")
            .blocks
            .len()
    };
    let (short, long) = (chain_blocks(8), chain_blocks(24));
    assert_eq!(
        long - short,
        16,
        "16 more labels must reserve 16 more blocks: {short} -> {long}"
    );
}

/// The gotos and `asm goto` edges to one label leaving the same scopes and
/// running the same cleanup functions share one exit block and its calls.
/// Returns running one cleanup list from the same scopes share one exit,
/// which runs the calls once and returns the value each assigned.
#[test]
fn returns_leaving_the_same_scopes_share_their_cleanup_calls() {
    use crate::badc_codegen::ir::Inst;
    const SRC: &str = "void end(int *p);\n\
        #define CL __attribute__((cleanup(end)))\n\
        int one_list(int a, int b) {\n\
            int m CL = 0;\n\
            if (a) return 1;\n\
            if (b) return 2;\n\
            if (a + b > 3) return 3;\n\
            return 0;\n\
        }\n\
        int two_lists(int k) {\n\
            int a CL = 0;\n\
            if (k == 0) return 1;\n\
            if (k == 1) return 2;\n\
            int b CL = 0;\n\
            if (k == 2) return 3;\n\
            return 4;\n\
        }\n\
        void no_value(int k) {\n\
            int m CL = 0;\n\
            if (k) return;\n\
            if (k + 1) return;\n\
        }\n";
    let calls = |name: &str| {
        ssa_func_named(SRC, name)
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::Call { .. } | Inst::CallExt { .. }))
            .count()
    };
    assert_eq!(calls("one_list"), 1, "one exit for the four returns");
    assert_eq!(
        calls("two_lists"),
        3,
        "`a` for two returns, `b` `a` for two"
    );
    assert_eq!(calls("no_value"), 2, "one exit for the returns, one end");
}

#[cfg(feature = "inline-asm")]
#[test]
fn jumps_leaving_the_same_scopes_share_their_cleanup_calls() {
    use crate::badc_codegen::ir::Inst;
    const SRC: &str = "static void end(int *p) { *p = 1; }\n\
        #define CL __attribute__((cleanup(end)))\n\
        int one_scope(int *p) {\n\
            { int g CL = 0;\n\
              if (p[0]) goto fault;\n\
              if (p[1]) goto fault;\n\
              if (p[2]) goto fault;\n\
              asm goto(\"\" : : : : fault);\n\
              asm goto(\"\" : : : : fault); }\n\
            return 0;\n\
        fault:\n\
            return -14;\n\
        }\n\
        int two_depths(int *p) {\n\
            { int g CL = 0;\n\
              if (p[0]) goto fault;\n\
              { int a[2] = {p[1], p[2]};\n\
                if (a[0]) goto fault;\n\
                if (a[1]) goto fault; }\n\
              if (p[3]) goto fault; }\n\
            return 0;\n\
        fault:\n\
            return -14;\n\
        }\n\
        int two_lists(int *p) {\n\
            { int a CL = 0;\n\
              if (p[0]) goto out;\n\
              int b CL = 0;\n\
              if (p[1]) goto out;\n\
              if (p[2]) goto out; }\n\
            return 0;\n\
        out:\n\
            return 1;\n\
        }\n";
    let calls = |name: &str| {
        ssa_func_named(SRC, name)
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::Call { .. } | Inst::CallExt { .. }))
            .count()
    };
    assert_eq!(
        calls("one_scope"),
        2,
        "one exit for the five jumps, one end"
    );
    assert_eq!(calls("two_depths"), 3, "the array's block adds an exit");
    assert_eq!(
        calls("two_lists"),
        5,
        "`a` for one goto, `b` `a` for two, and the end"
    );
}

/// An integer multiply whose only reader is an add or a subtract
/// contracts into AArch64's three-operand multiply-accumulate: `c -
/// a*b` is one `MSUB` and `c + a*b` one `MADD`. Both the 32- and the
/// 64-bit source widths lower through the same 64-bit encodings (the
/// SSA computes in 64 bits and renormalises the declared width), so
/// each function contributes one fused instruction and no separate
/// `MUL`.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn integer_multiply_contracts_into_madd_msub_aarch64() {
    use crate::{CompileOptions, Compiler, NativeOptions, Target, emit_native_with_options};
    let src = "int subi(int a, int b, int c){ return c - a*b; }\n\
               int addi(int a, int b, int c){ return c + a*b; }\n\
               long long subl(long long a, long long b, long long c){ return c - a*b; }\n\
               long long addl(long long a, long long b, long long c){ return c + a*b; }\n\
               int main(void){ return 0; }";
    let program = Compiler::with_options(
        src.to_string(),
        Target::LinuxAarch64,
        CompileOptions::default().with_optimize(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        optimize: true,
        ..NativeOptions::default()
    };
    let bytes =
        emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit LinuxAarch64");
    let words = || {
        bytes
            .windows(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
    };
    // MADD / MSUB share the data-processing (3 source) opcode; bit 15
    // (o0) picks the subtract. MUL is MADD with Ra = XZR.
    let madd = words()
        .filter(|w| w & 0xFFE0_8000 == 0x9B00_0000 && (w >> 10) & 0x1f != 31)
        .count();
    let msub = words().filter(|w| w & 0xFFE0_8000 == 0x9B00_8000).count();
    let mul = words().filter(|w| w & 0xFFE0_FC00 == 0x9B00_7C00).count();
    assert_eq!(msub, 2, "one MSUB per `c - a*b` at each width");
    assert_eq!(madd, 2, "one MADD per `c + a*b` at each width");
    assert_eq!(mul, 0, "the contracted products leave no MUL behind");
}

// ---- Stack protector (`-fstack-protector*`) ----

/// One unit per shape the `-fstack-protector*` modes distinguish. The
/// expected sets below are the ones gcc 14 produces at `-O0` for the same
/// source on `x86_64-linux` and `aarch64-linux`.
const SSP_SHAPES_SRC: &str = "\
    void snk(void *);\n\
    int g(int *);\n\
    struct A { int n; char buf[4]; };\n\
    struct T { int a, b; };\n\
    int c7(int i) { char b[7]; b[0] = (char)i; return b[0]; }\n\
    int c8(int i) { char b[8]; b[0] = (char)i; return b[0]; }\n\
    int i2(int i) { int a[2]; a[0] = i; return a[0]; }\n\
    int addr(int i) { int x = i; return g(&x); }\n\
    int arrmem(int i) { struct A s; s.n = i; return s.n; }\n\
    int noarr(int i) { struct T t; t.a = i; t.b = i; return t.a + t.b; }\n\
    int scal(int i) { int x = i * 3; return x + 1; }\n\
    int leaf(int i) { return i + 1; }\n";

/// Compile `src` to a relocatable object under `ssp`.
fn emit_ssp(src: &str, target: crate::Target, ssp: crate::StackProtect) -> alloc::vec::Vec<u8> {
    emit_ssp_model(src, target, ssp, crate::CodeModel::Small)
}

/// [`emit_ssp`] under `code_model`.
fn emit_ssp_model(
    src: &str,
    target: crate::Target,
    ssp: crate::StackProtect,
    code_model: crate::CodeModel,
) -> alloc::vec::Vec<u8> {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    let prog = crate::Compiler::with_options(
        alloc::string::String::from(src),
        target,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        stack_protect: ssp,
        code_model,
        ..NativeOptions::default()
    };
    emit_native_with_options(&prog, target, opts).unwrap_or_else(|e| panic!("emit: {e}"))
}

/// Names of the functions in `obj` whose body branches to `symbol`, sorted.
fn functions_calling(obj: &[u8], symbol: &str) -> alloc::vec::Vec<alloc::string::String> {
    let (_, funcs) = elf_text_align_and_funcs(obj);
    let mut out: alloc::vec::Vec<alloc::string::String> = text_relocs(obj)
        .into_iter()
        .filter(|(_, name, _)| name == symbol)
        .filter_map(|(off, _, _)| {
            funcs
                .iter()
                .find(|(_, value, size)| off >= *value && off < value + size)
                .map(|(name, _, _)| name.clone())
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Every `.rela.text` entry as `(r_offset, symbol name, r_addend)`,
/// whatever its type -- the branch-only view is `x64_branch_relocs`.
pub(super) fn text_relocs(obj: &[u8]) -> alloc::vec::Vec<(u64, alloc::string::String, i64)> {
    let sections = elf_section_bodies(obj);
    let body = |n: &str| {
        sections
            .iter()
            .find(|(name, _)| name == n)
            .map(|(_, b)| b.clone())
            .unwrap_or_default()
    };
    let (rela, symtab, strtab) = (body(".rela.text"), body(".symtab"), body(".strtab"));
    rela.as_chunks::<24>()
        .0
        .iter()
        .map(|e| {
            let r_offset = u64::from_le_bytes(e[0..8].try_into().unwrap());
            let r_info = u64::from_le_bytes(e[8..16].try_into().unwrap());
            let r_addend = i64::from_le_bytes(e[16..24].try_into().unwrap());
            let sym = (r_info >> 32) as usize;
            let name_off =
                u32::from_le_bytes(symtab[sym * 24..sym * 24 + 4].try_into().unwrap()) as usize;
            let end = strtab[name_off..].iter().position(|&b| b == 0).unwrap() + name_off;
            (
                r_offset,
                alloc::string::String::from_utf8_lossy(&strtab[name_off..end]).into_owned(),
                r_addend,
            )
        })
        .collect()
}

#[test]
#[cfg(feature = "linker")]
fn stack_protector_modes_select_the_shapes_gcc_selects() {
    use crate::{StackProtect, StackProtector};
    let expect = |mode, want: &[&str]| {
        for &target in super::ELF_TARGETS {
            let obj = emit_ssp(
                SSP_SHAPES_SRC,
                target,
                StackProtect {
                    mode,
                    ..StackProtect::OFF
                },
            );
            let got = functions_calling(&obj, "__stack_chk_fail");
            assert_eq!(
                got,
                want.iter()
                    .map(|s| (*s).into())
                    .collect::<alloc::vec::Vec<alloc::string::String>>(),
                "{target:?} {mode:?}"
            );
        }
    };
    expect(StackProtector::Off, &[]);
    // A character array of at least `ssp-buffer-size` (8) bytes only.
    expect(StackProtector::Basic, &["c8"]);
    // Plus any array, any aggregate with an array member, and any local
    // whose address the body takes.
    expect(
        StackProtector::Strong,
        &["addr", "arrmem", "c7", "c8", "i2"],
    );
    expect(
        StackProtector::All,
        &["addr", "arrmem", "c7", "c8", "i2", "leaf", "noarr", "scal"],
    );
}

/// The temporaries of a full expression -- an unsigned division, an
/// integer-left mixed operation, `int + pointer`, a call through a member
/// -- are free once it is evaluated: sixteen such statements take the frame
/// one does.
#[test]
fn a_full_expression_s_temporaries_are_reused_by_the_next() {
    let locals = |params: &str, ret: &str, stmt: &str, n: usize| {
        let src = alloc::format!(
            "struct T {{ int (*fp)(int, int, int); }};\n\
             {ret} f({params}) {{ {ret} r = 0; {} return r; }}\n\
             int main(void) {{ return 0; }}\n",
            stmt.repeat(n)
        );
        let target = crate::Target::LinuxX64;
        let program = crate::Compiler::with_target(src, target)
            .compile()
            .expect("compile");
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("produce_ssa_funcs");
        funcs.iter().find(|f| f.name == "f").expect("f").locals
    };
    for (params, ret, stmt) in [
        (
            "unsigned a, unsigned b",
            "unsigned",
            "r += a / b; r += a % b; ",
        ),
        ("int a, double b", "int", "r += a + b; "),
        ("int a, int *p", "int *", "r = a + p; "),
        ("struct T *t, int i", "int", "r += t->fp(r, i, 3); "),
    ] {
        assert_eq!(
            locals(params, ret, stmt, 16),
            locals(params, ret, stmt, 1),
            "{stmt}"
        );
    }
}

/// An operand that is not evaluated reserves no frame slot: a statement
/// expression's array in a `sizeof`, `_Alignof` or `__typeof__` operand,
/// or in the arm `__builtin_choose_expr` does not select, leaves the frame
/// and the debug variables as they are without the operand.
#[test]
fn an_unevaluated_operand_reserves_no_frame_slot() {
    let body = |e: &str| {
        alloc::format!(
            "void g(int *);\nlong f(void) {{ int x = 1; g(&x); return {e} + x; }}\n\
                        int main(void) {{ return (int)f(); }}\n"
        )
    };
    let locals = |e: &str| {
        let target = crate::Target::LinuxX64;
        let program = crate::Compiler::with_target(body(e), target)
            .compile()
            .expect("compile");
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("produce_ssa_funcs");
        let f = funcs.iter().find(|f| f.name == "f").expect("f");
        let frame = (f.locals, f.frame_align, f.realign_region_bytes);
        (frame, f.ssp.dynamic_alloca, f.vector_objects.len())
    };
    let bare = locals("0");
    for e in [
        "sizeof(({ int b[64]; b[0] = 0; 0; }))",
        "_Alignof(({ int b[64]; b[0]; }))",
        "sizeof(__typeof__(({ int b[64]; b[0]; })))",
        "sizeof(({ _Alignas(64) int b[4]; b[0] = 1; 0; }))",
        "sizeof(({ char *q = __builtin_alloca(16); q[0]; }))",
        "sizeof(({ typedef int v4 __attribute__((vector_size(16))); v4 v = {1}; v[0]; }))",
        "__builtin_choose_expr(1, 0, ({ int b[64]; b[0]; }))",
        "__builtin_choose_expr(0, ({ int b[64]; b[0]; }), 0)",
    ] {
        assert_eq!(locals(e), bare, "{e}");
        let program = crate::Compiler::with_target(body(e), crate::Target::LinuxX64)
            .compile()
            .expect("compile");
        let names: Vec<&str> = program.variables.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(names, ["x"], "{e}");
    }
}

/// C99 6.5.3.4p2: a `sizeof` operand is not evaluated, so `&x` in it takes
/// no address and leaves the function to `-fstack-protector-strong` as if
/// it were absent; an `&x` the function evaluates still counts.
#[test]
fn an_address_in_an_unevaluated_operand_is_not_taken() {
    let src = "long f(void) { int x = 1; return sizeof(&x) + x; }\n\
               long g(void) { int x = 1; long *p = (long *)&x; return x + (p != 0); }\n\
               int main(void) { return (int)(f() + g()); }\n";
    let target = crate::Target::LinuxX64;
    let program = crate::Compiler::with_target(src.into(), target)
        .compile()
        .expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("produce_ssa_funcs");
    let taken = |name: &str| {
        funcs
            .iter()
            .find(|f| f.name == name)
            .expect(name)
            .ssp
            .addr_taken
    };
    assert!(!taken("f"));
    assert!(taken("g"));
}

/// A return taken ahead of the frame runs before the canary is stored and
/// leaves without checking it: under `-fstack-protector-all` at `-O` the
/// return after `fib`'s body touches no memory, and the frame path still
/// checks the canary.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
#[cfg(feature = "linker")]
fn an_early_return_leaves_without_the_canary() {
    use crate::{CompileOptions, NativeOptions, OutputKind, StackProtect, StackProtector, Target};
    const SRC: &str = "long fib(int n) { if (n < 2) return n; return fib(n - 1) + fib(n - 2); }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program = crate::Compiler::with_options(
            alloc::string::String::from(SRC),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile: {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            stack_protect: StackProtect {
                mode: StackProtector::All,
                ..StackProtect::OFF
            },
            ..NativeOptions::new().with_optimize()
        };
        let build = crate::badc_codegen::lower_for(&program, target, opts.clone())
            .unwrap_or_else(|e| panic!("lower: {e}"));
        let [early] = build.early_returns[..] else {
            panic!(
                "{target:?}: fib returns ahead of its frame: {:?}",
                build.early_returns
            );
        };
        let end = build.func_ends.first().copied().unwrap_or(build.text.len());
        let stub = &build.text[(early.begin + early.exit) as usize..end];
        let touches_memory = match target {
            Target::LinuxX64 => super::perf_codegen::x64_insns(stub)
                .iter()
                .any(|i| i.modrm.is_some_and(|m| m >> 6 != 3)),
            _ => stub
                .as_chunks::<4>()
                .0
                .iter()
                .any(|w| (u32::from_le_bytes(*w) >> 25) & 0b101 == 0b100),
        };
        assert!(!touches_memory, "{target:?}: {stub:02x?}");
        let obj = crate::emit_native_with_options(&program, target, opts)
            .unwrap_or_else(|e| panic!("emit: {e}"));
        assert_eq!(
            functions_calling(&obj, "__stack_chk_fail"),
            ["fib"],
            "{target:?}"
        );
    }
}

#[cfg(badc_x86_64)]
#[test]
#[cfg(feature = "linker")]
fn ssp_buffer_size_moves_the_character_array_threshold() {
    use crate::{StackProtect, StackProtector, Target};
    let at = |n: u32| {
        functions_calling(
            &emit_ssp(
                SSP_SHAPES_SRC,
                Target::LinuxX64,
                StackProtect {
                    mode: StackProtector::Basic,
                    buffer_size: n,
                    ..StackProtect::OFF
                },
            ),
            "__stack_chk_fail",
        )
    };
    assert_eq!(
        at(8),
        ["c8"],
        "the default threshold takes the 8-byte array"
    );
    assert_eq!(at(7), ["c7", "c8"], "a lower threshold takes both");
    assert!(at(9).is_empty(), "a higher threshold takes neither");
}

#[test]
#[cfg(feature = "linker")]
fn stack_protector_off_leaves_the_object_unchanged() {
    use crate::StackProtect;
    for &target in super::ELF_TARGETS {
        assert_eq!(
            emit_ssp(SSP_SHAPES_SRC, target, StackProtect::OFF),
            emit_ssp(SSP_SHAPES_SRC, target, StackProtect::default()),
            "{target:?}: the default is off and emits the unprotected object"
        );
    }
}

#[test]
#[cfg(feature = "linker")]
fn stack_protector_checks_every_return_path() {
    use crate::{StackProtect, StackProtector};
    // Three source-level returns over one frame that holds an array.
    let src = "int f(int i) { char b[16]; b[0] = (char)i;\n\
               if (i == 1) return b[0];\n\
               if (i == 2) return b[0] + 1;\n\
               return b[0] + 2; }\n";
    for &target in super::ELF_TARGETS {
        let obj = emit_ssp(
            src,
            target,
            StackProtect {
                mode: StackProtector::Strong,
                ..StackProtect::OFF
            },
        );
        let calls = text_relocs(&obj)
            .into_iter()
            .filter(|(_, n, _)| n == "__stack_chk_fail")
            .count();
        assert_eq!(calls, 3, "{target:?}: one check per return path");
    }
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
#[cfg(feature = "linker")]
fn stack_protector_canary_sits_between_the_locals_and_the_return_address() {
    use crate::{StackProtect, StackProtector, Target};
    // A single character array, so every frame byte below the canary
    // belongs to it. The store the prologue makes is the topmost frame
    // access; the array's own accesses are all below it.
    let src = "void snk(void *); void f(void) { char b[32]; snk(b); }\n";
    let ssp = StackProtect {
        mode: StackProtector::Strong,
        ..StackProtect::OFF
    };
    // x86-64: `mov %r11, -0x8(%rbp)` is REX.WB 89 /r with mod=01,
    // reg=r11, rm=rbp and an 8-bit displacement of -8.
    let x64 = elf_text(&emit_ssp(src, Target::LinuxX64, ssp));
    assert!(
        x64.windows(4).any(|w| w == [0x4C, 0x89, 0x5D, 0xF8]),
        "the canary store addresses [rbp - 8]"
    );
    // No other frame access reaches above `[rbp - 16]`: the canary
    // region is the topmost object in the frame.
    assert!(
        !x64.windows(3)
            .any(|w| w[0] == 0x8D && w[1] & 0xC7 == 0x45 && (w[2] as i8) > -16),
        "no `lea` names a frame byte inside the canary region"
    );
    // aarch64: `stur x16, [x29, #-8]` or `str x16, [sp, #(frame - 8)]`, both
    // addressing the slot directly below the saved fp/lr record.
    let a64 = elf_text(&emit_ssp(src, Target::LinuxAarch64, ssp));
    let a64_words: alloc::vec::Vec<u32> = a64
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let frame_size = a64_words
        .iter()
        .find_map(|&w| ((w >> 22) == 0x344 && (w & 0x3FF) == 0x3FF).then_some((w >> 10) & 0xFFF))
        .expect("sub sp, sp, #frame");
    let stur_canary = 0xF800_0000u32 | ((-8i32 as u32 & 0x1FF) << 12) | (29 << 5) | 16;
    let str_sp_canary = 0xF900_0000u32 | (((frame_size - 8) / 8) << 10) | (31 << 5) | 16;
    assert!(
        a64_words
            .iter()
            .any(|&w| w == stur_canary || w == str_sp_canary),
        "the canary store addresses [fp - 8]"
    );
}

/// x86-64 `lea disp8(%rbp), r64` displacements: REX.W 8D with mod=01 and
/// rm=rbp. Every frame address the body materializes is one of these.
#[cfg(feature = "linker")]
fn rbp_lea_disps(code: &[u8]) -> alloc::vec::Vec<i32> {
    code.windows(4)
        .filter(|w| w[0] & 0xF8 == 0x48 && w[1] == 0x8D && w[2] & 0xC7 == 0x45)
        .map(|w| w[3] as i8 as i32)
        .collect()
}

/// aarch64 fp-relative frame address displacements materialized by the body,
/// whether as `sub xD, x29, #imm` (`-imm`) or `add xD, sp, #imm` (`imm - frame`).
#[cfg(feature = "linker")]
fn a64_frame_addr_disps(code: &[u8]) -> alloc::vec::Vec<i32> {
    let words: alloc::vec::Vec<u32> = code
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let frame = words
        .iter()
        .find_map(|&w| {
            ((w >> 22) == 0x344 && (w & 0x3FF) == 0x3FF).then_some(((w >> 10) & 0xFFF) as i32)
        })
        .unwrap_or(0);
    words
        .into_iter()
        .filter_map(|w| {
            let rd = w & 0x1F;
            let rn = (w >> 5) & 0x1F;
            let imm = ((w >> 10) & 0xFFF) as i32;
            if w >> 22 == 0x344 && rn == 29 {
                Some(-imm)
            } else if w >> 22 == 0x244 && rn == 31 && rd != 29 && rd != 31 {
                Some(imm - frame)
            } else {
                None
            }
        })
        .collect()
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
#[cfg(feature = "linker")]
fn stack_protector_orders_arrays_above_the_other_locals() {
    use crate::{StackProtect, StackProtector, Target};
    // The pointer is declared first, so the parser's slot order puts it
    // above the array and a linear overflow of the array reaches it
    // before anything else. A protected frame reverses that: the array's
    // last byte abuts the canary region, so the overflow reaches the
    // canary first. The two objects are the only frame addresses the body
    // materializes besides the parameter home, which sits below both, so
    // the array's base is the one nearest the frame base.
    let src = "void snk(void *);\n\
               int f(int i) { int *p; char b[32]; p = &i; snk(b); return *p; }\n";
    let canary = crate::badc_codegen::CANARY_REGION_BYTES as i32;
    let strong = StackProtect {
        mode: StackProtector::Strong,
        ..StackProtect::OFF
    };
    let x64_base = |ssp| {
        *rbp_lea_disps(&elf_text(&emit_ssp(src, Target::LinuxX64, ssp)))
            .iter()
            .max()
            .expect("a frame address")
    };
    assert_eq!(
        x64_base(strong) + 32,
        -canary,
        "x86-64: the array's last byte abuts the canary region"
    );
    assert!(
        x64_base(StackProtect::OFF) + 32 < 0,
        "x86-64: unprotected, another local keeps the top of the frame"
    );
    let a64_base = |ssp| {
        *a64_frame_addr_disps(&elf_text(&emit_ssp(src, Target::LinuxAarch64, ssp)))
            .iter()
            .max()
            .expect("a frame address")
    };
    assert_eq!(
        a64_base(strong) + 32,
        -canary,
        "aarch64: the array's last byte abuts the canary region"
    );
    assert!(
        a64_base(StackProtect::OFF) + 32 < 0,
        "aarch64: unprotected, another local keeps the top of the frame"
    );
}

#[cfg(all(badc_aarch64, badc_x86_64))]
#[test]
#[cfg(feature = "linker")]
fn stack_guard_forms_reach_the_object() {
    use crate::{GuardSeg, GuardSymbol, StackGuard, StackProtect, StackProtector, Target};
    let src = "void snk(void *); void f(void) { char b[32]; snk(b); }\n";
    let base = StackProtect {
        mode: StackProtector::Strong,
        ..StackProtect::OFF
    };
    // Linux/x86-64's ABI form: the canary lives in the thread control
    // block at %fs:0x28, which needs no symbol at all.
    let abi = emit_ssp(src, Target::LinuxX64, base);
    assert!(
        elf_text(&abi)
            .windows(9)
            .any(|w| w == [0x64, 0x4C, 0x8B, 0x1C, 0x25, 0x28, 0x00, 0x00, 0x00]),
        "the default guard is `mov %fs:0x28, %r11`"
    );
    assert!(
        !text_relocs(&abi)
            .iter()
            .any(|(_, n, _)| n == "__stack_chk_guard"),
        "the thread-block form names no guard object"
    );
    // The x86-64 named-guard form: a %gs-relative reference to a named
    // object, relocated PC-relative like any other RIP-relative access.
    let tls_sym = emit_ssp(
        src,
        Target::LinuxX64,
        StackProtect {
            guard: StackGuard::Tls {
                seg: GuardSeg::Gs,
                offset: 0,
            },
            guard_symbol: GuardSymbol::new("__ref_stack_chk_guard").unwrap(),
            ..base
        },
    );
    let refs: alloc::vec::Vec<_> = text_relocs(&tls_sym)
        .into_iter()
        .filter(|(_, n, _)| n == "__ref_stack_chk_guard")
        .collect();
    assert_eq!(
        refs.len(),
        2,
        "one guard read in the prologue, one at the return"
    );
    for (off, _, addend) in &refs {
        assert_eq!(
            *addend, -4,
            "the displacement measures from the instruction end"
        );
        // The relocated displacement follows the segment prefix, the
        // REX byte, the opcode and the ModRM byte.
        assert_eq!(elf_text(&tls_sym)[*off as usize - 4], 0x65, "%gs prefix");
    }
    // aarch64's ABI form: the C library's `__stack_chk_guard` object.
    let global = emit_ssp(src, Target::LinuxAarch64, base);
    assert_eq!(
        text_relocs(&global)
            .iter()
            .filter(|(_, n, _)| n == "__stack_chk_guard")
            .count(),
        4,
        "an adrp + add pair per guard read"
    );
    // The aarch64 system-register form: `mrs xN, <sysreg>` then a load at
    // the given offset, naming no symbol.
    let sysreg = emit_ssp(
        src,
        Target::LinuxAarch64,
        StackProtect {
            guard: StackGuard::Sysreg {
                sysreg: crate::stack_guard_sysreg("sp_el0").expect("sp_el0"),
                offset: 1360,
            },
            ..base
        },
    );
    let a64 = elf_text(&sysreg);
    let mrs_sp_el0 = 0xD538_4100u32 | 16;
    assert_eq!(
        a64.as_chunks::<4>()
            .0
            .iter()
            .filter(|w| u32::from_le_bytes(**w) == mrs_sp_el0)
            .count(),
        2,
        "one `mrs x16, sp_el0` per guard read"
    );
    assert!(
        !text_relocs(&sysreg)
            .iter()
            .any(|(_, n, _)| n == "__stack_chk_guard"),
        "the system-register form names no guard object"
    );
}

/// The kernel code model reads the default guard through `%gs`: a unit
/// that names no guard register reads its canary at `%gs:0x28`. A named
/// segment is kept under either model.
#[cfg(badc_x86_64)]
#[test]
#[cfg(feature = "linker")]
fn the_kernel_code_model_reads_the_default_guard_through_gs() {
    use crate::{CodeModel, GuardSeg, SYSV_TLS_GUARD_OFFSET, StackGuard, StackProtect};
    let src = "void snk(void *); void f(void) { char b[32]; snk(b); }\n";
    let all = StackProtect {
        mode: crate::StackProtector::All,
        ..StackProtect::OFF
    };
    let fs = StackProtect {
        guard: StackGuard::Tls {
            seg: GuardSeg::Fs,
            offset: SYSV_TLS_GUARD_OFFSET,
        },
        ..all
    };
    // `mov %fs:0x28, %r11` / `mov %gs:0x28, %r11`.
    let reads = |obj: &[u8], prefix: u8| {
        elf_text(obj)
            .windows(9)
            .filter(|w| *w == [prefix, 0x4C, 0x8B, 0x1C, 0x25, 0x28, 0x00, 0x00, 0x00])
            .count()
    };
    for (model, ssp, prefix, other) in [
        (CodeModel::Kernel, all, 0x65, 0x64),
        (CodeModel::Kernel, fs, 0x64, 0x65),
        (CodeModel::Small, all, 0x64, 0x65),
    ] {
        let obj = emit_ssp_model(src, crate::Target::LinuxX64, ssp, model);
        let what = alloc::format!("{model:?}, {:?}", ssp.guard);
        assert_eq!(
            reads(&obj, prefix),
            2,
            "{what}: the prologue and the return read"
        );
        assert_eq!(
            reads(&obj, other),
            0,
            "{what}: no read through the other segment"
        );
    }
}

#[cfg(all(badc_x86_64, feature = "debuginfo"))]
#[test]
#[cfg(feature = "linker")]
fn stack_protector_moves_the_debug_info_frame_offsets_with_the_locals() {
    use crate::{
        CompileOptions, NativeOptions, OutputKind, StackProtect, StackProtector, Target,
        emit_native_with_options,
    };
    // One local, a 32-byte array at the top of the locals region: its
    // `DW_OP_fbreg` operand is -32 unprotected and -48 once the canary
    // region sits above it. Both fit one SLEB128 byte, so the location
    // expression is `uleb(2) DW_OP_fbreg sleb(off)` either way.
    let src = "void snk(void *);\nvoid f(void) { char b[32]; snk(b); }\n";
    let emit = |ssp: StackProtect| {
        let prog = crate::Compiler::with_options(
            alloc::string::String::from(src),
            Target::LinuxX64,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            debug_info: true,
            stack_protect: ssp,
            ..NativeOptions::default()
        };
        let obj = emit_native_with_options(&prog, Target::LinuxX64, opts).expect("emit");
        elf_section_bodies(&obj)
            .into_iter()
            .find(|(name, _)| name == ".debug_info")
            .map(|(_, b)| b)
            .expect(".debug_info")
    };
    const DW_OP_FBREG: u8 = 0x91;
    let has = |info: &[u8], sleb: u8| info.windows(3).any(|w| w == [2, DW_OP_FBREG, sleb]);
    let plain = emit(StackProtect::OFF);
    assert!(has(&plain, 0x60), "unprotected: DW_OP_fbreg -32");
    let guarded = emit(StackProtect {
        mode: StackProtector::Strong,
        ..StackProtect::OFF
    });
    assert!(has(&guarded, 0x50), "protected: DW_OP_fbreg -48");
    assert!(
        !has(&guarded, 0x60),
        "the unprotected offset must not survive: it names the canary region"
    );
}

/// C99 6.5.2.2p7: a call argument is converted as if by assignment,
/// so `&(T){...}` is a pointer and the callee receives the literal
/// object's address. Classifying the argument by the compound-literal
/// slot backing it instead of by its type tagged it as a by-value
/// aggregate through a function pointer: the emitter loaded the
/// literal's eightbytes into the argument registers and shifted every
/// later argument up one. A by-value literal argument keeps its tag.
#[test]
fn address_of_compound_literal_argument_stays_a_scalar_pointer() {
    use crate::badc_codegen::ir::Inst;
    use crate::{Compiler, Target};
    const SRC: &str = "typedef struct { unsigned long a, b; } g; \
         int by_addr(int (*fp)(void *, const g *, void **), void *h, void **o) \
         { return fp(h, &(g){ 1, 2 }, o); } \
         int by_value(int (*fv)(void *, g, void **), void *h, void **o) \
         { return fv(h, (g){ 1, 2 }, o); } \
         int main(void){ return 0; }";
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        let program = Compiler::with_target(SRC.to_string(), target)
            .compile()
            .expect("compile");
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let idx = |name: &str| {
            funcs
                .iter()
                .position(|f| f.name == name)
                .unwrap_or_else(|| panic!("{name}: not produced"))
        };
        // Argument list and whether argument 2 carries a by-value
        // aggregate tag.
        let shape = |i: usize| -> (alloc::vec::Vec<u32>, bool) {
            funcs[i]
                .insts
                .iter()
                .find_map(|inst| match inst {
                    Inst::CallIndirect { call, .. } => {
                        let CallOperands { arg_aggs, args, .. } = &**call;
                        Some((args.clone(), matches!(arg_aggs.get(1), Some(Some(_)))))
                    }
                    _ => None,
                })
                .expect("indirect call")
        };
        let by_addr = idx("by_addr");
        let (args, tagged) = shape(by_addr);
        assert_eq!(args.len(), 3, "{target:?}: by_addr argument count");
        assert!(
            !tagged,
            "{target:?}: `&(g){{...}}` must not be tagged as a by-value aggregate"
        );
        assert!(
            matches!(funcs[by_addr].insts[args[1] as usize], Inst::LocalAddr(_)),
            "{target:?}: argument 2 must be the literal slot's address, got {:?}",
            funcs[by_addr].insts[args[1] as usize]
        );
        let (args, tagged) = shape(idx("by_value"));
        assert_eq!(args.len(), 3, "{target:?}: by_value argument count");
        assert!(
            tagged,
            "{target:?}: a by-value struct literal argument keeps its aggregate tag"
        );
    }
}

/// `__attribute__((ms_abi))` puts a definition, and a call through a
/// pointer whose declared type carries it, on the Microsoft x64 calling
/// convention while the rest of the unit stays on System V: arguments in
/// rcx/rdx/r8/r9 by position, 32 bytes of caller-reserved shadow space,
/// rsi/rdi callee-saved. UEFI firmware calls an x86-64 image's entry
/// point on this convention, as the UEFI specification states; compiling
/// the attribute away leaves the entry reading its system-table argument
/// out of the wrong register.
///
/// The attribute is x86-only: on the aarch64 targets and on Windows --
/// where it names the target's own convention -- it changes nothing,
/// which the second half asserts.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn ms_abi_selects_the_microsoft_x64_convention() {
    use crate::{
        CompileOptions, Compiler, NativeOptions, OutputKind, Target, emit_native_with_options,
    };
    // One function per unit, so a byte pattern found anywhere in `.text`
    // belongs to the function under test.
    let text = |src: &str, target: Target| -> alloc::vec::Vec<u8> {
        let copts = CompileOptions {
            no_entry_point: true,
            ..Default::default()
        };
        let program = Compiler::with_options(src.to_string(), target, copts)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize: true,
            ..NativeOptions::default()
        };
        // Which register the convention names is the question; whether the
        // value is moved there or reloaded from a spill is not. The
        // codegen-test pressure caps decide the latter, so the emission is
        // taken over the whole register file.
        let bytes = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || emit_native_with_options(&program, target, opts),
        )
        .expect("emit");
        let obj = crate::badc_backend::linker::relocatable::parse_et_rel(&bytes, "conv.o")
            .expect("parse");
        obj.sections
            .into_iter()
            .find(|s| s.name == ".text")
            .expect(".text")
            .bytes
    };
    let has = |hay: &[u8], needle: &[u8]| hay.windows(needle.len()).any(|w| w == needle);

    // `mov rax, rcx` / `mov rax, rdi`: which register the first integer
    // parameter arrives in.
    const FROM_RCX: &[u8] = &[0x48, 0x89, 0xc8];
    const FROM_RDI: &[u8] = &[0x48, 0x89, 0xf8];
    // `sub rsp, 0x20`: the caller-reserved shadow space (Microsoft x64
    // calling convention); System V reserves none.
    const SHADOW: &[u8] = &[0x48, 0x83, 0xec, 0x20];
    // `mov rcx, rdi` / `mov rsi, rdi`: the first argument's outgoing
    // register at a call site.
    const TO_RCX: &[u8] = &[0x48, 0x89, 0xf9];
    const TO_RSI: &[u8] = &[0x48, 0x89, 0xfe];

    const FIRST_PARAM: &str = "long long f(long long a, long long b) { return a; }\n";
    const MS_FIRST_PARAM: &str = "long long f(long long, long long) __attribute__((ms_abi));\n\
         long long f(long long a, long long b) { return a; }\n";
    const CALL: &str =
        "long long (*p)(long long, long long);\nlong long c(long long x) { return p(x, x); }\n";
    const MS_CALL: &str = "long long (__attribute__((ms_abi)) *p)(long long, long long);\n\
         long long c(long long x) { return p(x, x); }\n";

    let sysv_def = text(FIRST_PARAM, Target::LinuxX64);
    let ms_def = text(MS_FIRST_PARAM, Target::LinuxX64);
    assert!(
        has(&sysv_def, FROM_RDI) && !has(&sysv_def, FROM_RCX),
        "a System V definition takes its first integer parameter in rdi"
    );
    assert!(
        has(&ms_def, FROM_RCX) && !has(&ms_def, FROM_RDI),
        "an ms_abi definition takes its first integer parameter in rcx"
    );

    let sysv_call = text(CALL, Target::LinuxX64);
    let ms_call = text(MS_CALL, Target::LinuxX64);
    assert!(
        has(&sysv_call, TO_RSI) && !has(&sysv_call, SHADOW),
        "a System V call site passes in rdi/rsi and reserves no shadow space"
    );
    assert!(
        has(&ms_call, TO_RCX) && has(&ms_call, SHADOW),
        "a call through an ms_abi function pointer passes in rcx/rdx and \
         reserves 32 bytes of shadow space"
    );

    // Off x86_64, and on a target already on this convention, the
    // attribute is inert: the same source emits the same code with and
    // without it.
    for target in [
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsAarch64,
        Target::WindowsX64,
    ] {
        assert_eq!(
            text(FIRST_PARAM, target),
            text(MS_FIRST_PARAM, target),
            "{target:?}: ms_abi must be inert here"
        );
        assert_eq!(
            text(CALL, target),
            text(MS_CALL, target),
            "{target:?}: ms_abi must be inert here"
        );
    }

    // `sysv_abi` is the mirror image: inert on the System V x86_64
    // target, and the System V convention on Windows.
    const SYSV_FIRST_PARAM: &str = "long long f(long long, long long) __attribute__((sysv_abi));\n\
         long long f(long long a, long long b) { return a; }\n";
    assert_eq!(
        text(FIRST_PARAM, Target::LinuxX64),
        text(SYSV_FIRST_PARAM, Target::LinuxX64),
        "sysv_abi must be inert on a System V target"
    );
    let win_sysv_def = text(SYSV_FIRST_PARAM, Target::WindowsX64);
    assert!(
        has(&win_sysv_def, FROM_RDI) && !has(&win_sysv_def, FROM_RCX),
        "a sysv_abi definition on Windows takes its first parameter in rdi"
    );
}

/// A definition on the Microsoft x64 convention has to give back
/// rsi/rdi and xmm6..xmm15, which System V leaves volatile, so any of
/// them the body colors joins the prologue's save list. The allocation
/// banks stay System V's: a value live across a call must sit in a
/// register the *callee* preserves, and an `ms_abi` function's callees
/// are on the target's convention unless they say otherwise.
#[test]
fn an_ms_abi_definition_preserves_the_registers_that_convention_reserves() {
    use crate::badc_codegen::ssa::reg_alloc::{self, allocate};
    use crate::{CompileOptions, Compiler, Target};
    // Both premises here are that the allocation reaches past the
    // callee-saved bank into rsi/rdi. The codegen-test pressure caps
    // truncate the bank, so it spills instead of reaching; the
    // convention this asks about is a property of the whole file.
    // Ten live values summed pairwise at the end: more than the five
    // System V callee-saved registers, so the allocator reaches into the
    // caller-saved bank, which is where rsi and rdi are.
    const BODY: &str = "\
long f(long a, long b, long c, long d, long e, long g, long h, long i, long j, long k) {\n\
    long s = a * b + c * d + e * g + h * i + j * k;\n\
    return s + a + b + c + d + e + g + h + i + j + k;\n\
}\n";
    let saved = |src: &str| -> alloc::vec::Vec<u8> {
        let copts = CompileOptions {
            no_entry_point: true,
            ..Default::default()
        };
        let program = Compiler::with_options(src.to_string(), Target::LinuxX64, copts)
            .compile()
            .expect("compile");
        let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            Target::LinuxX64,
            false,
            true,
        )
        .expect("ssa");
        let f = funcs.iter().find(|f| f.name == "f").expect("f");
        let mut regs = reg_alloc::with_pool_size_override(usize::MAX, usize::MAX, || {
            allocate(f, Target::LinuxX64, crate::FixedRegs::NONE).gpr_used
        });
        regs.sort_unstable();
        regs
    };
    const MS: &str = "long f(long, long, long, long, long, long, long, long, long, long) \
                      __attribute__((ms_abi));\n";
    // rsi (6) and rdi (7) are System V argument registers, so a System V
    // definition never saves them; the same body on the Microsoft x64
    // convention must.
    let sysv = saved(BODY);
    assert!(
        !sysv.contains(&6) && !sysv.contains(&7),
        "System V leaves rsi/rdi volatile, saved={sysv:?}"
    );
    let ms = saved(&alloc::format!("{MS}{BODY}"));
    assert!(
        ms.contains(&6) || ms.contains(&7),
        "an ms_abi definition that colors rsi/rdi must save them, saved={ms:?}"
    );

    // A call marshals its arguments into the *callee's* argument
    // registers, and an ms_abi function's callees are on the target's
    // convention: on System V that writes rsi and rdi, which this
    // function owes its caller whether or not the allocator handed
    // either one out as a value.
    const CALLS_OUT: &str = "\
extern long sink(long, long);\n\
long g(long a, long b) __attribute__((ms_abi));\n\
long g(long a, long b) { return sink(a, b); }\n";
    let calls_out = {
        let copts = CompileOptions {
            no_entry_point: true,
            ..Default::default()
        };
        let program = Compiler::with_options(CALLS_OUT.to_string(), Target::LinuxX64, copts)
            .compile()
            .expect("compile");
        let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            Target::LinuxX64,
            false,
            true,
        )
        .expect("ssa");
        let f = funcs.iter().find(|f| f.name == "g").expect("g");
        let mut regs = reg_alloc::with_pool_size_override(usize::MAX, usize::MAX, || {
            allocate(f, Target::LinuxX64, crate::FixedRegs::NONE).gpr_used
        });
        regs.sort_unstable();
        regs
    };
    assert!(
        calls_out.contains(&6) && calls_out.contains(&7),
        "an ms_abi definition that calls out must give rsi/rdi back, saved={calls_out:?}"
    );
}

/// A System V callee preserves neither rsi, rdi nor any xmm register (AMD64
/// psABI 3.2.1): a Microsoft x64 caller keeps no value there across the call
/// and saves them for its own caller, the xmm registers but under `-mno-sse`.
#[test]
fn a_call_clobbers_what_its_callee_s_convention_leaves_volatile() {
    crate::badc_codegen::ssa::reg_alloc::with_default_registers(|| {
        use crate::badc_codegen::ssa::liveness::Liveness;
        use crate::badc_codegen::ssa::reg_alloc::{Place, allocate, call_clobbers};
        use crate::{CompileOptions, Compiler, FixedRegs, Target};
        let funcs = |src: &str, target: Target| {
            let copts = CompileOptions {
                no_entry_point: true,
                ..Default::default()
            };
            let program = Compiler::with_options(src.to_string(), target, copts)
                .compile()
                .expect("compile");
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa")
        };
        let mask = |regs: &[u8]| regs.iter().fold(0u32, |m, &r| m | 1 << r);
        let xmm6_15 = 0xffc0u32;
        let rsi_rdi = (1u32 << 6) | (1 << 7);
        const WIN: &str = "\
    __attribute__((sysv_abi)) double svx(double);\n\
    __attribute__((sysv_abi)) long long svl(long long);\n\
    double f(double p, double q) { double s = p * q; double t = svx(p); return s + t + q; }\n\
    long long g(long long a, long long b, long long c) {\n\
        long long t = svl(a);\n\
        return t + a * b + c;\n\
    }\n";
        let win = funcs(WIN, Target::WindowsX64);
        for name in ["f", "g"] {
            let func = win.iter().find(|f| f.name == name).expect(name);
            let alloc = allocate(func, Target::WindowsX64, FixedRegs::NONE);
            let live = Liveness::compute(func);
            let mut calls = 0;
            for (c, inst) in func.insts.iter().enumerate() {
                if inst.call_conv().is_none() || !live.in_cfg(c as u32) {
                    continue;
                }
                calls += 1;
                let clobbers = call_clobbers(
                    inst,
                    Target::WindowsX64,
                    Target::WindowsX64,
                    FixedRegs::NONE,
                );
                assert_eq!(
                    clobbers,
                    (rsi_rdi, xmm6_15),
                    "{name}: the System V call's set"
                );
                for v in 0..func.insts.len() as u32 {
                    if v == c as u32 || !live.in_cfg(v) || !live.live_after(func, v, c as u32) {
                        continue;
                    }
                    let kept = match alloc.places[v as usize] {
                        Place::IntReg(r) => clobbers.0 & (1 << r) == 0,
                        Place::FpReg(r) => clobbers.1 & (1 << r) == 0,
                        _ => true,
                    };
                    assert!(
                        kept,
                        "{name}: v{v} at {:?} across the call",
                        alloc.places[v as usize]
                    );
                }
            }
            assert_eq!(calls, 1, "{name}");
            assert_eq!(
                mask(&alloc.gpr_used) & rsi_rdi,
                rsi_rdi,
                "{name}: {:?}",
                alloc.gpr_used
            );
            assert_eq!(
                mask(&alloc.fp_used) & xmm6_15,
                xmm6_15,
                "{name}: {:?}",
                alloc.fp_used
            );
            let mut nosse = func.clone();
            nosse.general_regs_only = true;
            let alloc = allocate(&nosse, Target::WindowsX64, FixedRegs::NONE);
            assert_eq!(
                mask(&alloc.gpr_used) & rsi_rdi,
                rsi_rdi,
                "{name}: {:?}",
                alloc.gpr_used
            );
            assert_eq!(
                mask(&alloc.fp_used) & 0xff00,
                0,
                "{name} -mno-sse: {:?}",
                alloc.fp_used
            );
        }
        // The same on a System V target; the reverse direction owes nothing more.
        const LINUX: &str = "\
    long long svl(long long);\n\
    __attribute__((ms_abi)) long long msl(long long);\n\
    __attribute__((ms_abi)) long long ms_calls_out(long long a) { return svl(a) + 1; }\n\
    long long sv_calls_ms(long long a) { return msl(a) + 1; }\n";
        let linux = funcs(LINUX, Target::LinuxX64);
        let saved = |name: &str| {
            let func = linux.iter().find(|f| f.name == name).expect(name);
            let alloc = allocate(func, Target::LinuxX64, FixedRegs::NONE);
            (mask(&alloc.gpr_used), mask(&alloc.fp_used))
        };
        assert_eq!(saved("ms_calls_out"), (rsi_rdi, xmm6_15));
        assert_eq!(saved("sv_calls_ms"), (0, 0));
    })
}

/// A struct or union assigned from a compound literal whose initializer is
/// the zero image is filled in place: one `Mzero` over the destination with
/// the aggregate's size and alignment, no temporary object and no copy,
/// whichever spelling gives the zero image. A literal with a non-zero member
/// keeps the copy.
#[test]
fn a_zero_literal_assignment_fills_the_destination_in_place() {
    use crate::badc_codegen::ir::Inst;
    use crate::{CompileOptions, Compiler, Target};
    let src = "struct A { long long s; long n; };\n\
               struct B { char c[3]; };\n\
               struct C { int i; short s; char c; };\n\
               union U { long l; char c[9]; };\n\
               void empty(struct A *a) { *a = (struct A){}; }\n\
               void zero(struct A *a) { *a = (struct A){0}; }\n\
               void desig(struct A *a) { *a = (struct A){.n = 0}; }\n\
               void both(struct A *a) { *a = (struct A){0, 0}; }\n\
               void odd(struct B *b) { *b = (struct B){}; }\n\
               void mixed(struct C *c) { *c = (struct C){}; }\n\
               void un(union U *u) { *u = (union U){}; }\n\
               void one(struct A *a) { *a = (struct A){1}; }\n";
    let program = Compiler::with_options(
        alloc::string::String::from(src),
        Target::LinuxAarch64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &program,
        Target::LinuxAarch64,
        false,
        true,
    )
    .expect("produce_ssa_funcs");
    let body = |name: &str| {
        &funcs
            .iter()
            .find(|f| f.name == name)
            .unwrap_or_else(|| panic!("no `{name}`"))
            .insts
    };
    for (name, size, align) in [
        ("empty", 16, 8),
        ("zero", 16, 8),
        ("desig", 16, 8),
        ("both", 16, 8),
        ("odd", 3, 1),
        ("mixed", 8, 4),
        ("un", 16, 8),
    ] {
        let insts = body(name);
        let fills: alloc::vec::Vec<(u32, i64, u32)> = insts
            .iter()
            .filter_map(|i| match i {
                Inst::Mzero { dst, size, align } => Some((*dst, *size, *align)),
                _ => None,
            })
            .collect();
        assert_eq!(fills.len(), 1, "{name}: {insts:?}");
        let (dst, got_size, got_align) = fills[0];
        assert_eq!((got_size, got_align), (size, align), "{name}");
        assert!(
            matches!(insts[dst as usize], Inst::LoadLocal { off: 2, .. }),
            "{name}: the fill writes through the parameter: {insts:?}"
        );
        assert!(
            !insts.iter().any(|i| matches!(
                i,
                Inst::Mcpy { .. } | Inst::LocalAddr(_) | Inst::Store { .. }
            )),
            "{name}: no temporary is built: {insts:?}"
        );
    }
    let one = body("one");
    assert!(
        one.iter().any(|i| matches!(i, Inst::Mcpy { .. }))
            && !one.iter().any(|i| matches!(i, Inst::Mzero { .. })),
        "a literal with a non-zero member is copied: {one:?}"
    );
}

/// After the `-O` passes the fill through a pointer is the function's only
/// memory access on both architectures, so the function keeps no frame: the
/// frame report, asked for every function, names nothing. A 4 KiB literal,
/// past the inline store bound, is filled the same way.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_zero_literal_assignment_through_a_pointer_keeps_no_frame() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let cases = [
        (
            "struct A { long long s; long n; };\n\
             void zero(struct A *a) { *a = (struct A){}; }\n",
            "size=16, align=8",
        ),
        (
            "struct S { long long w[512]; };\n\
             void zero(struct S *a) { *a = (struct S){0}; }\n",
            "size=4096, align=8",
        ),
    ];
    for (target, (src, shape)) in [Target::LinuxAarch64, Target::LinuxX64]
        .into_iter()
        .flat_map(|t| cases.map(|c| (t, c)))
    {
        let program = Compiler::with_options(
            alloc::string::String::from(src),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .expect("compile");
        let mut opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize().with_dump_ssa()
        };
        opts.frame_larger_than = Some(0);
        let build = crate::badc_codegen::lower_for(&program, target, opts).expect("lower");
        let head = "; name=zero\n";
        let start = build
            .ssa_dump
            .find(head)
            .unwrap_or_else(|| panic!("{target:?}: no `zero` in the dump"));
        let body = &build.ssa_dump[start + head.len()..];
        let body = body.split("\n; ").next().unwrap_or(body);
        let insts: alloc::vec::Vec<(&str, &str)> = body
            .lines()
            .map(str::trim_start)
            .filter_map(|l| l.strip_prefix('v'))
            .filter_map(|l| l.split_once(char::is_whitespace))
            .map(|(id, inst)| (id, inst.split("->").next().unwrap_or(inst).trim()))
            .collect();
        let fill = insts
            .iter()
            .find(|(_, inst)| inst.starts_with("Mzero {"))
            .unwrap_or_else(|| panic!("{target:?}: no fill: {body}"));
        assert!(fill.1.contains(shape), "{target:?} {shape}: {body}");
        let dst = fill.1["Mzero { dst=v".len()..]
            .split(',')
            .next()
            .expect("a destination");
        assert!(
            insts
                .iter()
                .any(|(id, inst)| *id == dst && inst.starts_with("ParamRef(0")),
            "{target:?}: the fill writes through the parameter: {body}"
        );
        assert!(
            !insts
                .iter()
                .any(|(_, inst)| inst.starts_with("LocalAddr") || inst.starts_with("Mcpy")),
            "{target:?}: no temporary: {body}"
        );
        assert!(
            build
                .diagnostics
                .iter()
                .all(|d| !d.text.contains("function `zero`")),
            "{target:?}: `zero` keeps no frame: {:?}",
            build.diagnostics
        );
    }
}

/// An aggregate returned through the hidden out-pointer (the System V
/// MEMORY class, a Win64 oversize return) is written whole by the callee
/// and dead after its copy, so each call's result temporary shares
/// storage with the next one's. Thirty pairs of such calls, each result
/// copied into an object whose address escapes, keep a frame of a few
/// temporaries rather than one per call. So do calls of an inline function
/// that returns what the callee does: the call in its place writes the
/// temporary of the caller, and names a cell of the caller's frame.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn out_pointer_result_temporaries_share_their_storage() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let cases: alloc::string::String = (0..30)
        .map(|i| {
            alloc::format!(
                "case {i}: r = mk(d, {i}); h.x = {i}; add(d, &r, &h); \
                 r = mk(d, {i} + 1); add(d, &r, &h); break;\n"
            )
        })
        .collect();
    let src = alloc::format!(
        "struct rec {{ unsigned a[12]; unsigned char b, c; int d; }};\n\
         struct hpd {{ int x, y; }};\n\
         void add(void *d, struct rec *r, struct hpd *h);\n\
         static __attribute__((noinline)) struct rec mk(void *d, int i)\n\
         {{ struct rec r = {{{{0}}}}; r.d = i + (d != 0); return r; }}\n\
         int f(void *d, int k) {{ struct rec r; struct hpd h = {{0, 0}};\n\
         switch (k) {{\n{cases}}}\n return 0; }}\n"
    );
    let wrapped = src.replace("r = mk(", "r = by(").replace(
        "int f(",
        "static inline struct rec by(void *d, int i) { return mk(d, i); }\nint f(",
    );
    let targets = [Target::LinuxX64, Target::WindowsX64];
    for (target, src) in targets.iter().flat_map(|&t| [(t, &src), (t, &wrapped)]) {
        let program = Compiler::with_options(
            src.clone(),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .expect("compile");
        let mut opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize().with_verify_ssa()
        };
        opts.frame_larger_than = Some(192);
        let build = crate::badc_codegen::lower_for(&program, target, opts).expect("lower");
        assert!(
            build
                .diagnostics
                .iter()
                .all(|d| !d.text.contains("function `f`")),
            "{target:?}: {:?}",
            build.diagnostics
        );
    }
}

/// A function that returns the structure that another call returns is spliced
/// into its callers, for a structure in registers and for one in memory.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_function_that_returns_what_a_call_does_is_spliced() {
    use crate::Target;
    for members in [
        "long a, b;",
        "double a; int b;",
        "double a, b, c, d;",
        "long a, b[8];",
    ] {
        let src = alloc::format!(
            "struct v {{ {members} }};
            struct v made(int);
            static inline struct v next(int i) {{ return made(i + 5); }}
            static inline struct v at(struct v (*f)(int), int i) {{ return f(i + 7); }}
            long f(int i) {{ return (long)next(i).a; }}
            long g(int i) {{ return (long)at(made, i).a; }}"
        );
        for target in [Target::LinuxAarch64, Target::LinuxX64, Target::WindowsX64] {
            for (name, step) in [("f", "rhs_imm=5 "), ("g", "rhs_imm=7 ")] {
                let (body, insts) = optimized_function(&src, name, target);
                let has = |what: &str| insts.iter().any(|(_, i)| i.contains(what));
                let is_spliced = has(step) && !has("CallIndirect");
                assert!(is_spliced, "{target:?} {members}: {body}");
            }
        }
    }
}

/// An object that is copied before anything writes it takes no storage, as its
/// bytes have no value (C17 6.2.4p6), also where an inline function returns it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn an_object_that_is_only_copied_from_takes_no_frame() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let src = "struct Buffer { unsigned char at[4096]; };\n\
         void use(void *p);\n\
         static inline struct Buffer empty(void) { struct Buffer b; return b; }\n\
         static inline struct Buffer passed(struct Buffer b) { return b; }\n\
         void copied(void) { struct Buffer a, b; b = a; use(&b); }\n\
         void returned(void) { struct Buffer b = empty(); use(&b); }\n\
         void on(void) { struct Buffer b = passed(passed(empty())); use(&b); }\n\
         void both(void) { struct Buffer a, b; use(&a); b = a; use(&b); }\n";
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        let options = CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true);
        let program = Compiler::with_options(src.into(), target, options);
        let program = program.compile().expect("compile");
        let mut opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        opts.frame_larger_than = Some(4096 + 64);
        let build = crate::badc_codegen::lower_for(&program, target, opts).expect("lower");
        let large = |name: &str| {
            let name = alloc::format!("function `{name}`");
            build.diagnostics.iter().any(|d| d.text.contains(&name))
        };
        for (name, want) in [
            ("copied", false),
            ("returned", false),
            ("on", false),
            ("both", true),
        ] {
            assert_eq!(
                large(name),
                want,
                "{target:?} {name}: {:?}",
                build.diagnostics
            );
        }
    }
}

/// Forty-eight arrays of a structure read through one pointer in loops
/// nested in another: every array's address is invariant in both, more
/// than the register file holds. The addresses that would be spilled are
/// computed in the inner loops, so no address or offset takes a frame slot.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn invariant_addresses_past_the_register_file_take_no_frame_slots() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let fields: alloc::string::String = (0..48)
        .map(|j| alloc::format!("double a{j}[1024]; "))
        .collect();
    let loops: alloc::string::String = (0..48)
        .step_by(3)
        .map(|j| {
            alloc::format!(
                "for (int k = 0; k < v->n; k++) v->a{j}[k] = v->a{}[k] * v->a{}[k] + i;\n",
                j + 1,
                j + 2
            )
        })
        .collect();
    let src = alloc::format!(
        "struct s {{ int n, m; {fields}}};\n\
         void f(struct s *v) {{ for (int i = 0; i < v->m; i++) {{\n{loops}}} }}\n"
    );
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        let program = Compiler::with_options(
            src.clone(),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize().with_dump_ssa()
        };
        // The premise is the full register file, not the pressure knobs'.
        let build = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || crate::badc_codegen::lower_for(&program, target, opts),
        )
        .expect("lower");
        let head = "; name=f\n";
        let start =
            (build.ssa_dump.find(head)).unwrap_or_else(|| panic!("{target:?}: no `f` in the dump"));
        let body = &build.ssa_dump[start + head.len()..];
        let body = body.split("\n; ").next().unwrap_or(body);
        let spilled: alloc::vec::Vec<&str> =
            (body.lines()).filter(|l| l.contains("-> [spill")).collect();
        assert!(
            (spilled.iter()).all(|l| !l.contains("op=add") && !l.contains("Imm(")),
            "{target:?}: {spilled:?}"
        );
    }
}

/// The interpreter zeroes the destination's bytes and no byte beside them.
#[test]
fn the_interpreter_zero_fills_the_destination() {
    let bad = super::run_str(
        "struct C { int i; short s; char c; };\n\
         int main(void) {\n\
             long long buf[3];\n\
             unsigned char *b = (unsigned char *)buf;\n\
             for (int i = 0; i < 24; i++) b[i] = 7;\n\
             struct C *p = (struct C *)&buf[1];\n\
             *p = (struct C){};\n\
             int bad = 0;\n\
             for (int i = 0; i < 24; i++)\n\
                 bad += (i >= 8 && i < 16) ? b[i] != 0 : b[i] != 7;\n\
             return bad;\n\
         }\n",
    );
    assert_eq!(bad, 0, "bytes other than the object's eight or not zeroed");
}

/// `-mno-sse` keeps the x86_64 zero fill on integer stores: a 4 KiB fill
/// is the immediate-store loop, with no `xorps` / `movups`, which the same
/// fill takes without the flag.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn a_zero_fill_under_no_fp_regs_writes_no_xmm() {
    crate::badc_codegen::ssa::reg_alloc::with_default_registers(|| {
        use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
        let src = "struct S { long long w[512]; };\n\
                   void zero(struct S *p) { *p = (struct S){0}; }\n";
        let text = |no_fp_regs: bool| {
            let program = Compiler::with_options(
                alloc::string::String::from(src),
                Target::LinuxX64,
                CompileOptions::default()
                    .with_no_entry_point(true)
                    .with_optimize(true),
            )
            .compile()
            .expect("compile");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                no_fp_regs,
                ..NativeOptions::new().with_optimize()
            };
            crate::badc_codegen::lower_for(&program, Target::LinuxX64, opts)
                .expect("lower")
                .text
        };
        let has = |text: &[u8], pat: &[u8]| text.windows(pat.len()).any(|w| w == pat);
        // `xorps xmm14, xmm14`, `movups [r10], xmm14`, `movq $0, [r10]`.
        let (xorps, movups, store) = (
            [0x45, 0x0F, 0x57, 0xF6],
            [0x45, 0x0F, 0x11, 0x32],
            [0x49, 0xC7, 0x02, 0, 0, 0, 0],
        );
        let plain = text(false);
        assert!(has(&plain, &xorps) && has(&plain, &movups), "{plain:02x?}");
        let no_sse = text(true);
        assert!(
            has(&no_sse, &store) && !has(&no_sse, &xorps[1..3]) && !has(&no_sse, &movups[1..3]),
            "{no_sse:02x?}"
        );
    })
}

/// Under `-mno-sse` / `-mgeneral-regs-only` a GNU vector operation stays
/// lane by lane in the integer registers: the whole-vector instruction it
/// takes otherwise needs the vector registers the flag withholds.
#[cfg(feature = "optimizer")]
#[test]
fn vector_arithmetic_under_no_fp_regs_stays_in_integer_registers() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    let src = "typedef int v4si __attribute__((vector_size(16)));\n\
               typedef int v8si __attribute__((vector_size(32)));\n\
               void a4(v4si *r, const v4si *a, const v4si *b) { *r = *a + *b; }\n\
               void a8(v8si *r, const v8si *a, const v8si *b) { *r = *a ^ *b; }\n";
    for &target in super::ELF_TARGETS {
        for optimize in [false, true] {
            let program = Compiler::with_options(
                alloc::string::String::from(src),
                target,
                CompileOptions::default()
                    .with_no_entry_point(true)
                    .with_no_fp_regs(true)
                    .with_optimize(optimize),
            )
            .compile()
            .expect("compile");
            let mut opts = NativeOptions::new();
            if optimize {
                opts = opts.with_optimize();
            }
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                no_fp_regs: true,
                ..opts
            };
            if let Err(e) = crate::badc_codegen::lower_for(&program, target, opts) {
                panic!("{target:?} optimize={optimize}: {e}");
            }
        }
    }
}

/// A read of a zero-filled local folds at `-O` as a read of a stored zero
/// does: after the fill and a byte store over part of it, `s[0]` and `s[8]`
/// are known, so the function compiles to its constant return.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn reads_of_a_zero_filled_local_fold_at_o() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let text = |src: &str, target: Target| {
        let program = Compiler::with_options(
            alloc::string::String::from(src),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(true),
        )
        .compile()
        .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize()
        };
        crate::badc_codegen::lower_for(&program, target, opts)
            .expect("lower")
            .text
    };
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        assert_eq!(
            text(
                "int f(void) { char s[9] = \"\"; s[0] = 'x'; return s[0] + s[8]; }\n",
                target
            ),
            text("int f(void) { return 'x'; }\n", target),
            "{target:?}"
        );
    }
}

/// A zero image initializes a local through one `Mzero` at any size: a
/// `{0}` past the inline store bound stages no template, so the walked SSA
/// holds no data address and no copy.
#[test]
fn a_zero_initialized_local_past_the_store_bound_is_one_fill() {
    use crate::badc_codegen::ir::Inst;
    use crate::{CompileOptions, Compiler, Target};
    let src = "struct S { long long w[512]; };\n\
               long long page(unsigned long i)\n\
               { struct S x = {0}; x.w[i % 512] = (long long)i; return x.w[0]; }\n\
               long long wide(unsigned long i)\n\
               { long long a[8192] = {0}; a[i % 8192] = (long long)i; return a[0]; }\n";
    let program = Compiler::with_options(
        alloc::string::String::from(src),
        Target::LinuxAarch64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &program,
        Target::LinuxAarch64,
        false,
        true,
    )
    .expect("produce_ssa_funcs");
    for (name, size) in [("page", 4096i64), ("wide", 65536)] {
        let insts = &funcs
            .iter()
            .find(|f| f.name == name)
            .unwrap_or_else(|| panic!("no `{name}`"))
            .insts;
        let fills: alloc::vec::Vec<(i64, u32)> = insts
            .iter()
            .filter_map(|i| match i {
                Inst::Mzero { size, align, .. } => Some((*size, *align)),
                _ => None,
            })
            .collect();
        assert_eq!(fills, [(size, 8u32)], "{name}: {insts:?}");
        assert!(
            !insts
                .iter()
                .any(|i| matches!(i, Inst::ImmData(_) | Inst::Mcpy { .. })),
            "{name}: no staged template: {insts:?}"
        );
    }
}

/// `-ftrivial-auto-var-init=zero` fills an uninitialized aggregate through
/// one `Mzero` below the inline store bound and past it, with no store;
/// `=pattern` keeps its stores of the pattern byte.
#[test]
fn zero_auto_var_init_of_an_aggregate_is_one_fill() {
    use crate::badc_codegen::ir::Inst;
    use crate::{AUTO_VAR_INIT_PATTERN_BYTE, AutoVarInit, CompileOptions, Compiler, Target};
    let src = "long long page(unsigned long i)\n\
               { long long a[512]; a[i % 512] = (long long)i; return a[0]; }\n\
               int small(unsigned long i)\n\
               { struct { int x[3]; } s; s.x[i % 3] = (int)i; return s.x[0]; }\n";
    for mode in [AutoVarInit::Zero, AutoVarInit::Pattern] {
        let program = Compiler::with_options(
            alloc::string::String::from(src),
            Target::LinuxAarch64,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_auto_var_init(mode),
        )
        .compile()
        .expect("compile");
        let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
            &program,
            Target::LinuxAarch64,
            false,
            true,
        )
        .expect("produce_ssa_funcs");
        for (name, size) in [("page", 4096i64), ("small", 12)] {
            let insts = &funcs
                .iter()
                .find(|f| f.name == name)
                .unwrap_or_else(|| panic!("no `{name}`"))
                .insts;
            let fills: alloc::vec::Vec<i64> = insts
                .iter()
                .filter_map(|i| match i {
                    Inst::Mzero { size, .. } => Some(*size),
                    _ => None,
                })
                .collect();
            let imm_stores: alloc::vec::Vec<u8> = insts
                .iter()
                .filter_map(|i| match i {
                    Inst::Store { value, .. } => match insts[*value as usize] {
                        Inst::Imm(k) => Some(k as u8),
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            if mode == AutoVarInit::Zero {
                assert_eq!(fills, [size], "{name}: {insts:?}");
                assert!(imm_stores.is_empty(), "{name}: {insts:?}");
            } else {
                assert!(fills.is_empty(), "{name}: {insts:?}");
                assert!(
                    !imm_stores.is_empty()
                        && imm_stores.iter().all(|&b| b == AUTO_VAR_INIT_PATTERN_BYTE),
                    "{name}: {insts:?}"
                );
            }
        }
    }
}

/// C99 6.5.6p3: a difference of pointers to qualified and unqualified
/// versions of one type is an element distance. The walked SSA subtracts
/// the two pointers themselves, whichever operand carries `const` or
/// `volatile`, while a pointer minus an integer still scales the integer.
#[test]
fn a_pointer_difference_ignores_the_pointees_qualifiers() {
    use crate::badc_codegen::ir::{BinOp, Inst};
    use crate::{CompileOptions, Compiler, Target};
    let src = "long const_left(const unsigned *p, unsigned *q) { return p - q; }\n\
               long const_right(unsigned *p, const unsigned *q) { return p - q; }\n\
               long volatile_left(volatile unsigned *p, unsigned *q) { return p - q; }\n\
               long both(unsigned *const *p, unsigned **q) { return p - q; }\n\
               long scaled(const unsigned *p, long n) { return (long)(p - n); }\n";
    let program = Compiler::with_options(
        alloc::string::String::from(src),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(
        &program,
        Target::LinuxX64,
        false,
        true,
    )
    .expect("produce_ssa_funcs");
    let insts = |name: &str| {
        &funcs
            .iter()
            .find(|f| f.name == name)
            .unwrap_or_else(|| panic!("no `{name}`"))
            .insts
    };
    // The loads of the two parameter cells, by cell offset.
    let param_load = |insts: &[Inst], v: u32, off: i64| matches!(insts[v as usize], Inst::LoadLocal { off: o, .. } if o == off);
    for name in ["const_left", "const_right", "volatile_left", "both"] {
        let body = insts(name);
        assert!(
            body.iter().any(|i| matches!(i,
                Inst::Binop { op: BinOp::Sub, lhs, rhs }
                    if param_load(body, *lhs, 2) && param_load(body, *rhs, 3))),
            "{name}: the difference subtracts the two pointers: {body:?}"
        );
    }
    let body = insts("scaled");
    assert!(
        body.iter().any(|i| matches!(i,
            Inst::BinopI { op: BinOp::Mul | BinOp::Shl, lhs, .. } if param_load(body, *lhs, 3))),
        "a pointer minus an integer scales the integer: {body:?}"
    );
}

/// C99 6.5.6p3: the operands of a pointer difference point to qualified or
/// unqualified versions of compatible types. Two pointers to other types --
/// `int` and `long`, a row and its element, `char` and `unsigned char`, or
/// pointees whose qualifiers differ below their own level -- are an error
/// naming both types; the pointee's own qualifiers, an array pointee's
/// element qualifiers and an enumerated type against its integer type are
/// not.
#[test]
fn a_difference_of_pointers_to_incompatible_types_is_rejected() {
    use crate::{Compiler, Target};
    let decls = "int a[4]; long b[4]; int two[2][3]; int (*rp)[3]; const int (*crp)[3];\n\
                 const int *cp; int *ip; volatile int *vp; const int **cpp; int **ipp;\n\
                 int *const *icpp; char *c1; unsigned char *uc1; enum E { E1 = 1 } *ep;\n\
                 unsigned *up; void *v1, *v2;\n";
    let compile = |body: &str| {
        let src = alloc::format!(
            "{decls}long f(void) {{ return {body}; }}\nint main(void) {{ return 0; }}\n"
        );
        Compiler::with_target(src, Target::LinuxX64).compile()
    };
    for (body, types) in [
        ("(a + 3) - b", "`int*` and `long*`"),
        ("rp - ip", "`int (*)[3]` and `int*`"),
        ("cpp - ipp", "`const int**` and `int**`"),
        ("c1 - uc1", "`char*` and `unsigned char*`"),
        ("v1 - ip", "`void*` and `int*`"),
    ] {
        let err = compile(body)
            .err()
            .unwrap_or_else(|| panic!("`{body}` compiled"));
        let msg = err.to_string();
        assert!(
            msg.contains(&alloc::format!(
                "{types} are not pointers to compatible types"
            )) && msg.contains("[pointer-difference]"),
            "`{body}`: {msg}"
        );
    }
    for body in [
        "cp - ip",
        "vp - ip",
        "icpp - ipp",
        "crp - rp",
        "ep - up",
        "two[1] - two[0]",
        "&two[1] - rp",
        "v1 - v2",
    ] {
        compile(body).unwrap_or_else(|e| panic!("`{body}`: {e}"));
    }
}

/// A `void` function's returns name no value -- its end, a bare `return`
/// and a `return` of a void expression -- and neither a void conditional
/// nor a cast to void reads a call's result, while `main`, of either type,
/// and a value-returning function reaching their end return 0.
#[test]
fn a_void_function_returns_no_value() {
    use crate::badc_codegen::ir::{FunctionSsa, Inst, Terminator};
    use crate::{CompileOptions, Compiler, Target};
    let ssa = |src: &str| {
        let program = Compiler::with_options(
            alloc::string::String::from(src),
            Target::LinuxX64,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .expect("compile");
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, Target::LinuxX64, false, true)
            .expect("produce_ssa_funcs")
    };
    let returns = |f: &FunctionSsa| -> alloc::vec::Vec<Option<u32>> {
        f.blocks
            .iter()
            .filter_map(|b| match b.terminator {
                Terminator::Return(v) => Some(v),
                _ => None,
            })
            .collect()
    };
    let returns_zero = |f: &FunctionSsa| {
        returns(f)
            .iter()
            .flatten()
            .any(|&v| matches!(f.insts.get(v as usize), Some(Inst::Imm(0))))
    };
    let funcs = ssa("typedef void nothing;\n\
         void g(int *p);\n\
         void fall(int *p) { *p = 1; }\n\
         void bare(int *p) { if (*p) return; *p = 2; }\n\
         void forward(int *p) { return g(p); }\n\
         void pick(int c, int *p) { c ? g(p) : g(p); }\n\
         void discard(int *p) { (void)g(p); }\n\
         nothing through_typedef(int *p) { *p = 3; }\n\
         int value_end(int c) { if (c) return 1; }\n\
         int main(void) { }\n");
    let func = |name: &str| {
        funcs
            .iter()
            .find(|f| f.name == name)
            .unwrap_or_else(|| panic!("no `{name}`"))
    };
    for name in [
        "fall",
        "bare",
        "forward",
        "pick",
        "discard",
        "through_typedef",
    ] {
        let f = func(name);
        let rets = returns(f);
        assert!(
            !rets.is_empty() && rets.iter().all(Option::is_none),
            "{name}: every return names no value: {:?}",
            f.blocks
        );
        for inst in &f.insts {
            inst.for_each_operand(|v| {
                assert!(
                    !matches!(f.insts.get(v as usize), Some(Inst::Call { .. })),
                    "{name}: {inst:?} reads a call's result"
                )
            });
        }
    }
    for name in ["value_end", "main"] {
        assert!(returns_zero(func(name)), "{name}: its end returns 0");
    }
    let funcs = ssa("void main(void) { }\n");
    let main = funcs.iter().find(|f| f.name == "main").expect("main");
    assert!(returns_zero(main), "a void `main` returns 0 at its end");
}

/// A signed load whose only reader masks off its sign is an unsigned load
/// without a mask, also where no pass has changed the function since the
/// first run of the one that does this, which leaves narrow loads alone.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_narrow_load_under_a_mask_is_unsigned() {
    use crate::Target;
    let src = "unsigned f(const short *p) { return *p & 0xffff; }
        unsigned g(const signed char *p, unsigned x) { return (*p & 0xff) + x; }";
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        for (name, kind) in [("f", "kind=U16"), ("g", "kind=U8")] {
            let (body, _) = optimized_function(src, name, target);
            let emitted = |what: &str| {
                let mut lines = body.lines().filter(|l| !l.trim_end().ends_with("-> -"));
                lines.any(|l| l.contains(what))
            };
            assert!(emitted(kind) && !emitted("op=and"), "{target:?}: {body}");
        }
    }
}

/// The narrowing read of a join -- a phi, or the select a short branch
/// becomes -- whose incoming values already fit it is dropped: a byte
/// merged with zero across a branch, and a byte and a signed byte carried
/// around a loop. A join reached by a full `int` keeps its mask.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn narrow_read_of_a_join_that_fits_is_dropped() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    const SRC: &str = "int g(int);\n\
        int f(void) { int x = g(42); unsigned char c = 0;\n\
          if ((unsigned)x < 128) c = (unsigned char)(x & 0xff);\n\
          return (c ^ 42) != 0; }\n\
        int h(int x) { unsigned char c = 0;\n\
          for (int i = 0; i < x; i++) c = (unsigned char)(c + g(i));\n\
          return c ^ 42; }\n\
        int s(int n) { signed char c = 0;\n\
          for (int i = 0; i < n; i++) c = (signed char)(c + 3);\n\
          return c; }\n\
        int k(int x, int y) { int v = 0; if (x > 0) v = y;\n\
          return (unsigned char)v; }\n";
    let mask = |t: &str| t.contains("op=and");
    let sext8 = |t: &str| t.starts_with("Extend {") && t.contains("kind=I8");
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true);
        let program = Compiler::with_options(alloc::string::String::from(SRC), target, opts)
            .compile()
            .expect("compile");
        let nopts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize().with_dump_ssa()
        };
        let dump = crate::badc_codegen::lower_for(&program, target, nopts)
            .expect("lower")
            .ssa_dump;
        let phi_reads = |name: &str, read: &dyn Fn(&str) -> bool| {
            let head = alloc::format!("; name={name}\n");
            let start = dump.find(&head).expect("the function in the dump");
            let body = &dump[start + head.len()..];
            let body = body.split("\n; ").next().unwrap_or(body);
            let mut insts = alloc::collections::BTreeMap::new();
            let mut work = alloc::vec::Vec::new();
            for line in body.lines().map(str::trim_start) {
                if let Some(ret) = line.strip_prefix("terminator Return(v") {
                    work.extend(ret.split(')').next().and_then(|v| v.parse::<u32>().ok()));
                } else if let Some((id, inst)) = line
                    .strip_prefix('v')
                    .and_then(|l| l.split_once(char::is_whitespace))
                    && let Ok(id) = id.parse::<u32>()
                {
                    insts.insert(id, inst.split("->").next().unwrap_or(inst).trim());
                }
            }
            let operands = |text: &str| -> alloc::vec::Vec<u32> {
                text.split(|c: char| !c.is_ascii_alphanumeric())
                    .filter_map(|t| t.strip_prefix('v')?.parse().ok())
                    .collect()
            };
            let mut seen = alloc::collections::BTreeSet::new();
            let mut hits = alloc::vec::Vec::new();
            while let Some(v) = work.pop() {
                let Some(text) = insts.get(&v).copied().filter(|_| seen.insert(v)) else {
                    continue;
                };
                let ops = operands(text);
                let phi = |o: &u32| {
                    insts
                        .get(o)
                        .is_some_and(|t| t.starts_with("Phi") || t.starts_with("Select"))
                };
                if read(text) && ops.iter().any(phi) {
                    hits.push(text);
                }
                work.extend(ops);
            }
            hits
        };
        for (name, read, kept) in [
            ("f", &mask as &dyn Fn(&str) -> bool, 0),
            ("h", &mask, 0),
            ("s", &sext8, 0),
            ("k", &mask, 1),
        ] {
            let hits = phi_reads(name, read);
            assert_eq!(hits.len(), kept, "{target:?} {name}: {hits:?}\n{dump}");
        }
    }
}

/// Words of the first function of `src` at `-O` for AArch64 Linux, up to its `ret`.
fn a64_first_function_body(src: &str) -> alloc::vec::Vec<u32> {
    use crate::{CompileOptions, NativeOptions, OutputKind, emit_native_with_options};
    let target = crate::Target::LinuxAarch64;
    let options = CompileOptions::default()
        .with_no_entry_point(true)
        .with_optimize(true);
    let prog = crate::Compiler::with_options(alloc::string::String::from(src), target, options)
        .compile()
        .unwrap_or_else(|e| panic!("compile: {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        optimize: true,
        ..NativeOptions::default()
    };
    let obj = emit_native_with_options(&prog, target, opts).unwrap_or_else(|e| panic!("emit: {e}"));
    let mut words = a64_words(&obj);
    let ret = words.iter().position(|&w| w == A64_RET).expect("a `ret`");
    words.truncate(ret);
    words
}

/// An `and` / `orr` / `eor` / `ands` with a bitmask immediate.
fn a64_logical_imm(w: u32) -> bool {
    w & 0x1F80_0000 == 0x1200_0000
}

/// A `movn` / `movz` / `movk`.
fn a64_move_wide(w: u32) -> bool {
    w & 0x1F80_0000 == 0x1280_0000
}

/// Whether `w` is `op` with the immediate `value`, on its own registers.
fn a64_logical_imm_of(
    w: u32,
    op: crate::badc_codegen::aarch64::encode::LogicalOp,
    is64: bool,
    value: u64,
) -> bool {
    use crate::badc_codegen::aarch64::encode::{Reg, enc_logical_imm};
    let (rd, rn) = (Reg((w & 0x1F) as u8), Reg(((w >> 5) & 0x1F) as u8));
    enc_logical_imm(op, is64, rd, rn, value).map(|i| i.word) == Some(w)
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_bitmask_immediate_mask_is_one_instruction() {
    use crate::badc_codegen::aarch64::encode::LogicalOp;
    for (expr, op, mask) in [
        ("x & 0xff", LogicalOp::And, 0xff),
        (
            "x | 0xf0f0f0f0f0f0f0f0",
            LogicalOp::Orr,
            0xf0f0_f0f0_f0f0_f0f0,
        ),
        (
            "x ^ 0x8000000000000000",
            LogicalOp::Eor,
            0x8000_0000_0000_0000,
        ),
    ] {
        let body = a64_first_function_body(&alloc::format!(
            "unsigned long f(unsigned long x) {{ return {expr}; }}\n"
        ));
        assert!(
            matches!(body[..], [w] if a64_logical_imm_of(w, op, true, mask)),
            "{expr}: {body:08x?}"
        );
    }
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_low_word_mask_takes_the_32_bit_logical_form() {
    // A clear-high `and`, and an `eor` whose high word the `int` sign extension drops.
    use crate::badc_codegen::aarch64::encode::LogicalOp;
    for (src, op, mask) in [
        (
            "unsigned f(unsigned x) { return x & 0x0f0f0f0f; }\n",
            LogicalOp::And,
            0x0f0f_0f0f,
        ),
        (
            "int f(int x) { return x ^ 0x55555555; }\n",
            LogicalOp::Eor,
            0x5555_5555,
        ),
    ] {
        let body = a64_first_function_body(src);
        assert!(
            !body.iter().any(|&w| a64_move_wide(w)),
            "{src}: {body:08x?}"
        );
        let taken: alloc::vec::Vec<u32> = body
            .iter()
            .copied()
            .filter(|&w| a64_logical_imm(w))
            .collect();
        assert!(
            matches!(taken[..], [w] if a64_logical_imm_of(w, op, false, mask)),
            "{src}: {body:08x?}"
        );
    }
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_mask_outside_the_bitmask_encoding_is_built_in_a_register() {
    let body = a64_first_function_body("unsigned long f(unsigned long x) { return x & 0x1234; }\n");
    assert!(body.iter().any(|&w| a64_move_wide(w)), "{body:08x?}");
    // A shifted-register logical instruction reads the built constant.
    assert!(
        body.iter().any(|&w| w & 0x1F00_0000 == 0x0A00_0000),
        "{body:08x?}"
    );
    assert!(!body.iter().any(|&w| a64_logical_imm(w)), "{body:08x?}");
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_an_operand_under_a_clear_high_mask_takes_the_32_bit_form() {
    // The `unsigned` result renormalizes through `and 0xffffffff`, which reads
    // no high word; an 8-byte result or a mask reaching bit 32 reads it.
    use crate::badc_codegen::aarch64::encode::LogicalOp;
    let eor32 = |w: u32| a64_logical_imm_of(w, LogicalOp::Eor, false, 0x00ff_00ff);
    let body = a64_first_function_body("unsigned f(unsigned x) { return x ^ 0x00ff00ff; }\n");
    assert!(body.iter().any(|&w| eor32(w)), "{body:08x?}");
    assert!(!body.iter().any(|&w| a64_move_wide(w)), "{body:08x?}");
    for src in [
        "unsigned long f(unsigned long x) { return x ^ 0x00ff00ff; }\n",
        "unsigned long f(unsigned long x) { return (x ^ 0x00ff00ff) & 0x1ffffffff; }\n",
    ] {
        let body = a64_first_function_body(src);
        assert!(!body.iter().any(|&w| eor32(w)), "{src}: {body:08x?}");
        assert!(body.iter().any(|&w| a64_move_wide(w)), "{src}: {body:08x?}");
    }
}

#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_a_sign_extension_under_a_clear_high_mask_is_dropped() {
    let sxtw = |w: u32| w & 0xFFFF_FC00 == 0x9340_7C00;
    let body = a64_first_function_body("long f(int x) { return (long)x & 0xff; }\n");
    assert!(!body.iter().any(|&w| sxtw(w)), "{body:08x?}");
    let body = a64_first_function_body("long f(int x) { return (long)x & 0x1ffffffffL; }\n");
    assert!(body.iter().any(|&w| sxtw(w)), "{body:08x?}");
}

/// The -O linux-aarch64 words of function `name` in `src`.
fn a64_opt_function_words(src: &str, name: &str) -> alloc::vec::Vec<u32> {
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};
    let prog = crate::Compiler::with_options(
        alloc::string::String::from(src),
        Target::LinuxAarch64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile: {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::new().with_optimize()
    };
    let obj = emit_native_with_options(&prog, Target::LinuxAarch64, opts)
        .unwrap_or_else(|e| panic!("emit: {e}"));
    let (_, funcs) = elf_text_align_and_funcs(&obj);
    let &(_, at, size) = funcs
        .iter()
        .find(|f| f.0 == name)
        .unwrap_or_else(|| panic!("no `{name}`"));
    a64_words(&obj)[(at / 4) as usize..((at + size) / 4) as usize].to_vec()
}

/// The SVE data-processing forms assemble in inline asm: vectors and
/// predicates of each element size, merging and zeroing predication,
/// `movprfx`, the widening dot products, the reductions, the aliases of
/// `mov`, and the immediates. The words are Apple clang 21.0.0's
/// (`-march=armv9-a+sve2+f64mm`).
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a64_inline_asm_assembles_the_sve_data_processing_forms() {
    const SRC: &str = "void f(void) { __asm__ volatile(\"\
        add z0.s, z1.s, z2.s\\n add z3.d, p1/m, z3.d, z4.d\\n sub z5.h, z5.h, #512\\n\
        mul z6.b, z6.b, #-7\\n mla z16.s, p0/m, z0.s, z5.s\\n movprfx z7.s, p2/z, z8.s\\n\
        add z7.s, p2/m, z7.s, z9.s\\n movprfx z10, z11\\n add z10.b, p0/m, z10.b, z12.b\\n\
        sdot z0.d, z1.h, z2.h\\n udot z3.s, z4.b, z5.b\\n uaddv d0, p0, z0.d\\n\
        saddv d1, p7, z2.b\\n ptrue p0.s\\n ptrue p1.b, vl4\\n whilelt p2.s, x8, x3\\n\
        whilelo p3.d, w9, w10\\n orr p4.b, p5/z, p6.b, p7.b\\n bics p9.b, p2/z, p11.b, p12.b\\n\
        mov p4.b, p0.b\\n mov z8.d, z1.d\\n mov z1.d, x11\\n mov z2.s, w11\\n mov z5.s, #7\\n\
        mov z6.h, #-50\\n mov z9.s, #0x1200\\n fmov z3.d, #0.0\\n index z4.d, #0, #1\\n\
        index z0.s, w1, #-3\\n incd z16.d\\n uzp1 z4.s, z4.s, z16.s\\n uzp1 z1.q, z2.q, z3.q\\n\
        sel z0.h, p3, z1.h, z2.h\\n cmphi p1.s, p2/z, z3.s, #100\\n uqincp w13, p10.s\\n\
        uqincp x13, p10.s\\n bic z3.b, p2/m, z3.b, z7.b\\n fmla z0.s, p1/m, z2.s, z3.s\\n\
        fadd z1.d, z2.d, z3.d\"); }\n";
    let words = a64_opt_function_words(SRC, "f");
    assert_eq!(
        words[..words.len() - 1],
        [
            0x04A20020, 0x04C00483, 0x2561E045, 0x2530DF26, 0x04854010, 0x04902907, 0x04800927,
            0x0420BD6A, 0x0400018A, 0x44C20020, 0x44850483, 0x04C12000, 0x04003C41, 0x2598E3E0,
            0x2518E081, 0x25A31502, 0x25EA0D23, 0x258754C4, 0x254C4979, 0x25804004, 0x04613028,
            0x05E03961, 0x05A03962, 0x25B8C0E5, 0x2578D9C6, 0x25B8E249, 0x25F8C003, 0x04E14004,
            0x04BD4420, 0x04F0C3F0, 0x05B06884, 0x05A30841, 0x0562CC20, 0x24B90871, 0x25A9894D,
            0x25A98D4D, 0x041B08E3, 0x65A30440, 0x65C30041,
        ],
        "{words:08x?}"
    );
}

/// The SVE contiguous loads and stores of one register assemble in inline
/// asm, with each memory and element size, an offset in vector lengths and
/// a scaled index. The words are Apple clang 21.0.0's.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a64_inline_asm_assembles_the_sve_contiguous_loads_and_stores() {
    const SRC: &str = "void f(void) { __asm__ volatile(\"\
        ld1b {z0.h}, p0/z, [x0]\\n ld1sw {z0.d}, p0/z, [x0]\\n ld1h { z0.s }, p0/z, [x0]\\n\
        ld1sh {z0.s}, p0/z, [x0]\\n ld1w {z0.d}, p0/z, [x0]\\n ld1sb {z0.h}, p0/z, [x0]\\n\
        ld1d {z0.d}, p0/z, [x0]\\n ld1w {z1.s}, p2/z, [x3, #-8, mul vl]\\n\
        ld1w {z1.s}, p2/z, [x3, x4, lsl #2]\\n ld1b {z1.b}, p2/z, [x3, x4]\\n\
        st1b {z0.d}, p0, [x0]\\n st1h {z0.s}, p0, [x0]\\n st1w {z0.s}, p0, [x0]\\n\
        st1d {z0.d}, p0, [x0]\\n st1w {z1.s}, p2, [x3, #7, mul vl]\\n\
        st1w {z1.s}, p2, [x3, x4, lsl #2]\\n st1b {z1.b}, p2, [sp, x4]\"); }\n";
    let words = a64_opt_function_words(SRC, "f");
    assert_eq!(
        words[..words.len() - 1],
        [
            0xA420A000, 0xA480A000, 0xA4C0A000, 0xA520A000, 0xA560A000, 0xA5C0A000, 0xA5E0A000,
            0xA548A861, 0xA5444861, 0xA4044861, 0xE460E000, 0xE4C0E000, 0xE540E000, 0xE5E0E000,
            0xE547E861, 0xE5444861, 0xE4044BE1,
        ],
        "{words:08x?}"
    );
    let assembles = |insn: &str| {
        use crate::{CompileOptions, NativeOptions, OutputKind, Target};
        let src = alloc::format!("void f(void) {{ __asm__ volatile(\"{insn}\"); }}\n");
        let options = CompileOptions::default().with_no_entry_point(true);
        crate::Compiler::with_options(src, Target::LinuxAarch64, options)
            .compile()
            .is_ok_and(|p| {
                let opts = NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    ..NativeOptions::new().with_optimize()
                };
                crate::emit_native_with_options(&p, Target::LinuxAarch64, opts).is_ok()
            })
    };
    assert!(assembles("ld1w {z0.s}, p0/z, [x0]"));
    for bad in [
        "ld1w {z0.s}, p0/m, [x0]",
        "ld1w {z0.s}, p0/z, [x0, #8, mul vl]",
        "ld1w {z0.s}, p0/z, [x0, x1, lsl #1]",
        "ld1w {z0.s}, p8/z, [x0]",
        "ld1w {z0.h}, p0/z, [x0]",
        "st1w {z0.s}, p0/z, [x0]",
    ] {
        assert!(!assembles(bad), "{bad}");
    }
}

/// The SVE shifts by an immediate, the logical immediates with their
/// `mov` alias, the floating-point immediates and `ext`'s split byte
/// offset assemble in inline asm to Apple clang 21.0.0's words; the
/// out-of-range ones are refused.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a64_inline_asm_assembles_the_sve_immediate_forms() {
    const SRC: &str = "void f(void) { __asm__ volatile(\"\
        asr z0.b, z1.b, #8\\n lsr z2.h, z3.h, #1\\n lsl z4.s, z5.s, #31\\n\
        lsl z6.d, p1/m, z6.d, #63\\n asr z7.d, p2/m, z7.d, #64\\n asrd z8.s, p3/m, z8.s, #3\\n\
        and z6.b, z6.b, #0x3c\\n orr z9.h, z9.h, #0xff00\\n\
        eor z10.d, z10.d, #0x5555555555555555\\n bic z7.s, z7.s, #0xff\\n\
        dupm z11.s, #0xfffffff0\\n mov z1.s, #0xff00\\n mov z3.h, #-1\\n\
        fadd z12.s, p1/m, z12.s, #0.5\\n fsub z13.h, p2/m, z13.h, #1.0\\n\
        fmul z14.d, p3/m, z14.d, #2.0\\n fmax z15.s, p4/m, z15.s, #0.0\\n\
        fminnm z16.d, p5/m, z16.d, #1.0\\n fdup z17.s, #-2.0\\n fmov z18.d, #1.5\\n\
        fcpy z19.h, p6/m, #0.25\\n fmov z20.s, p7/m, #0.0\\n fcmeq p1.s, p2/z, z21.s, #0.0\\n\
        fcmlt p3.d, p4/z, z22.d, #0.0\\n ext z0.b, z0.b, z1.b, #200\"); }\n";
    let words = a64_opt_function_words(SRC, "f");
    assert_eq!(
        words[..words.len() - 1],
        [
            0x04289020, 0x043F9462, 0x047F9CA4, 0x04C387E6, 0x04808807, 0x04448FA8, 0x05803666,
            0x050044E9, 0x0540078A, 0x0580C2E7, 0x05C0E36B, 0x05C0C0E1, 0x2578DFE3, 0x6598840C,
            0x6559882D, 0x65DA8C2E, 0x659E900F, 0x65DD9430, 0x25B9D011, 0x25F9CF12, 0x0556CA13,
            0x05974014, 0x65922AA1, 0x65D132C3, 0x05390020,
        ],
        "{words:08x?}"
    );
    let assembles = |insn: &str| {
        use crate::{CompileOptions, NativeOptions, OutputKind, Target};
        let src = alloc::format!("void f(void) {{ __asm__ volatile(\"{insn}\"); }}\n");
        let options = CompileOptions::default().with_no_entry_point(true);
        crate::Compiler::with_options(src, Target::LinuxAarch64, options)
            .compile()
            .is_ok_and(|p| {
                let opts = NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    ..NativeOptions::new().with_optimize()
                };
                crate::emit_native_with_options(&p, Target::LinuxAarch64, opts).is_ok()
            })
    };
    assert!(assembles("lsl z0.b, z0.b, #7"));
    for bad in [
        "lsl z0.b, z0.b, #8",
        "lsr z0.b, z0.b, #9",
        "lsr z0.s, z0.s, #0",
        "and z0.b, z0.b, #0x100",
        "and z0.s, z0.s, #0x12345",
        "fadd z0.s, p0/m, z0.s, #2.0",
        "fmax z0.s, p0/m, z0.s, #0.5",
        "fmov z0.b, #0.0",
        "fdup z0.s, #0.1",
        "ext z0.b, z0.b, z1.b, #256",
    ] {
        assert!(!assembles(bad), "{bad}");
    }
}

/// The SVE by-element forms assemble in inline asm: an index in one field
/// or split in two, the multiplicand in a 3- or 4-bit field, the widening
/// ones, and the indexed dup with its `mov` alias, whose index and element
/// size share one field. The words are Apple clang 21.0.0's.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a64_inline_asm_assembles_the_sve_indexed_forms() {
    const SRC: &str = "void f(void) { __asm__ volatile(\"\
        fmla z0.h, z1.h, z7.h[7]\\n fmla z2.s, z3.s, z4.s[3]\\n fmla z5.d, z6.d, z15.d[1]\\n\
        fmul z8.s, z9.s, z2.s[2]\\n sdot z10.s, z11.b, z3.b[3]\\n sdot z12.d, z13.h, z14.h[1]\\n\
        mul z16.h, z17.h, z5.h[6]\\n smlalb z18.s, z19.h, z6.h[7]\\n\
        umlalt z20.d, z21.s, z13.s[3]\\n sqdmullb z22.d, z23.s, z12.s[2]\\n\
        dup z24.b, z25.b[63]\\n dup z26.q, z27.q[3]\\n mov z28.s, z29.s[15]\\n\
        dup z30.d, z31.d[0]\"); }\n";
    let words = a64_opt_function_words(SRC, "f");
    assert_eq!(
        words[..words.len() - 1],
        [
            0x647F0020, 0x64BC0062, 0x64FF00C5, 0x64B22128, 0x44BB016A, 0x44FE01AC, 0x4475FA30,
            0x44BE8A72, 0x44FD9EB4, 0x44FCE2F6, 0x05FF2338, 0x05F0237A, 0x05FC23BC, 0x052823FE,
        ],
        "{words:08x?}"
    );
    let assembles = |insn: &str| {
        use crate::{CompileOptions, NativeOptions, OutputKind, Target};
        let src = alloc::format!("void f(void) {{ __asm__ volatile(\"{insn}\"); }}\n");
        let options = CompileOptions::default().with_no_entry_point(true);
        crate::Compiler::with_options(src, Target::LinuxAarch64, options)
            .compile()
            .is_ok_and(|p| {
                let opts = NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    ..NativeOptions::new().with_optimize()
                };
                crate::emit_native_with_options(&p, Target::LinuxAarch64, opts).is_ok()
            })
    };
    assert!(assembles("fmla z0.s, z1.s, z7.s[3]"));
    for bad in [
        "fmla z0.s, z1.s, z7.s[4]",
        "fmla z0.s, z1.s, z8.s[0]",
        "fmla z0.d, z1.d, z16.d[0]",
        "umlalt z20.d, z21.s, z13.s[4]",
        "dup z0.d, z1.d[8]",
        "dup z0.q, z1.q[4]",
        "dup z0.s, z1.d[0]",
    ] {
        assert!(!assembles(bad), "{bad}");
    }
}

/// The SVE structure loads and stores of two to four registers, the
/// non-temporal, first-faulting and non-faulting loads, and the
/// replicating ones assemble in inline asm to Apple clang 21.0.0's words:
/// lists that wrap past z31, offsets in multiples of the register count,
/// an xzr index and the bare base of the first-faulting load.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a64_inline_asm_assembles_the_sve_structure_and_faulting_loads() {
    const SRC: &str = "void f(void) { __asm__ volatile(\"\
        ld2w {z0.s, z1.s}, p0/z, [x0]\\n ld2w {z0.s, z1.s}, p0/z, [x0, #2, mul vl]\\n\
        ld2w {z0.s, z1.s}, p0/z, [x0, x1, lsl #2]\\n ld3b {z0.b, z1.b, z2.b}, p0/z, [x0, #3, mul vl]\\n\
        ld4d {z30.d, z31.d, z0.d, z1.d}, p7/z, [sp, x1, lsl #3]\\n\
        st2w {z0.s - z1.s}, p0, [x0, #-16, mul vl]\\n st4h {z0.h, z1.h, z2.h, z3.h}, p0, [x0, x1, lsl #1]\\n\
        ldff1w {z0.s}, p0/z, [x0, x1, lsl #2]\\n ldff1w {z0.s}, p0/z, [x0]\\n\
        ldff1sh {z5.d}, p3/z, [x2, xzr, lsl #1]\\n ldnf1w {z0.s}, p0/z, [x0, #1, mul vl]\\n\
        ldnf1sb {z0.h}, p0/z, [x0]\\n ld1rw {z0.s}, p0/z, [x0, #4]\\n ld1rsb {z9.d}, p1/z, [x3, #63]\\n\
        ld1rqw {z0.s}, p0/z, [x0, #16]\\n ld1rqd {z2.d}, p4/z, [x5, x6, lsl #3]\\n\
        ldnt1w {z0.s}, p0/z, [x0, #1, mul vl]\\n stnt1w {z0.s}, p0, [x0, x1, lsl #2]\"); }\n";
    let words = a64_opt_function_words(SRC, "f");
    assert_eq!(
        words[..words.len() - 1],
        [
            0xA520E000, 0xA521E000, 0xA521C000, 0xA441E000, 0xA5E1DFFE, 0xE538E000, 0xE4E16000,
            0xA5416000, 0xA55F6000, 0xA51F6C45, 0xA551A000, 0xA5D0A000, 0x8541C000, 0x85FF8469,
            0xA5012000, 0xA58610A2, 0xA501E000, 0xE5016000,
        ],
        "{words:08x?}"
    );
    let assembles = |insn: &str| {
        use crate::{CompileOptions, NativeOptions, OutputKind, Target};
        let src = alloc::format!("void f(void) {{ __asm__ volatile(\"{insn}\"); }}\n");
        let options = CompileOptions::default().with_no_entry_point(true);
        crate::Compiler::with_options(src, Target::LinuxAarch64, options)
            .compile()
            .is_ok_and(|p| {
                let opts = NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    ..NativeOptions::new().with_optimize()
                };
                crate::emit_native_with_options(&p, Target::LinuxAarch64, opts).is_ok()
            })
    };
    assert!(assembles("ld2w {z0.s, z1.s}, p0/z, [x0, #14, mul vl]"));
    for bad in [
        "ld2w {z0.s, z1.s}, p0/z, [x0, #3, mul vl]",
        "ld2w {z0.s, z2.s}, p0/z, [x0]",
        "ld3w {z0.s, z1.s}, p0/z, [x0]",
        "ld1w {z0.s}, p0/z, [x0, xzr, lsl #2]",
        "ld1rw {z0.s}, p0/z, [x0, #2]",
        "ld1rqw {z0.s}, p0/z, [x0, #8]",
        "ldnf1w {z0.s}, p0/z, [x0, x1, lsl #2]",
    ] {
        assert!(!assembles(bad), "{bad}");
    }
}

/// The SVE gathers, their first-faulting forms and the scatters assemble
/// in inline asm to Apple clang 21.0.0's words: a vector base with a
/// scaled offset, and a scalar base with a 64-bit index, shifted or not,
/// or a 32-bit one zero- or sign-extended, scaled or not.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a64_inline_asm_assembles_the_sve_gathers_and_scatters() {
    const SRC: &str = "void f(void) { __asm__ volatile(\"\
        ld1w {z1.s}, p2/z, [z3.s]\\n ld1w {z1.s}, p2/z, [z3.s, #124]\\n\
        ld1d {z4.d}, p5/z, [z6.d, #8]\\n ld1sb {z7.d}, p1/z, [z8.d, #31]\\n\
        ld1w {z9.s}, p3/z, [x10, z11.s, uxtw]\\n ld1sh {z12.s}, p4/z, [sp, z13.s, sxtw #1]\\n\
        ld1d {z14.d}, p6/z, [x15, z16.d]\\n ld1d {z17.d}, p7/z, [x18, z19.d, lsl #3]\\n\
        ld1sw {z20.d}, p0/z, [x21, z22.d, uxtw #2]\\n ld1h {z23.d}, p1/z, [x24, z25.d, sxtw]\\n\
        ldff1d {z26.d}, p2/z, [z27.d, #248]\\n ldff1w {z28.s}, p3/z, [x29, z30.s, uxtw #2]\\n\
        st1w {z1.s}, p2, [z3.s, #4]\\n st1b {z4.s}, p5, [x6, z7.s, sxtw]\\n\
        st1h {z8.d}, p1, [x9, z10.d, lsl #1]\\n st1d {z11.d}, p4, [x12, z13.d, sxtw #3]\\n\
        st1d {z14.d}, p7, [z15.d, #248]\"); }\n";
    let words = a64_opt_function_words(SRC, "f");
    assert_eq!(
        words[..words.len() - 1],
        [
            0x8520C861, 0x853FC861, 0xC5A1D4C4, 0xC43F8507, 0x850B4D49, 0x84ED13EC, 0xC5D0D9EE,
            0xC5F3DE51, 0xC53602B4, 0xC4D94717, 0xC5BFEB7A, 0x853E6FBC, 0xE561A861, 0xE447D4C4,
            0xE4AAA528, 0xE5ADD18B, 0xE5DFBDEE,
        ],
        "{words:08x?}"
    );
    let assembles = |insn: &str| {
        use crate::{CompileOptions, NativeOptions, OutputKind, Target};
        let src = alloc::format!("void f(void) {{ __asm__ volatile(\"{insn}\"); }}\n");
        let options = CompileOptions::default().with_no_entry_point(true);
        crate::Compiler::with_options(src, Target::LinuxAarch64, options)
            .compile()
            .is_ok_and(|p| {
                let opts = NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    ..NativeOptions::new().with_optimize()
                };
                crate::emit_native_with_options(&p, Target::LinuxAarch64, opts).is_ok()
            })
    };
    assert!(assembles("ld1w {z1.s}, p2/z, [z3.s, #4]"));
    for bad in [
        "ld1w {z1.s}, p2/z, [z3.s, #2]",
        "ld1w {z1.s}, p2/z, [z3.s, #128]",
        "ld1w {z1.s}, p2/z, [x0, z3.s]",
        "ld1w {z1.s}, p2/z, [x0, z3.s, uxtw #1]",
        "ld1d {z1.d}, p2/z, [x0, z3.d, lsl #2]",
        "ld1b {z1.d}, p2/z, [x0, z3.d, lsl #0]",
        "ld1sw {z1.s}, p2/z, [z3.s]",
        "st1w {z1.s}, p2/z, [z3.s]",
    ] {
        assert!(!assembles(bad), "{bad}");
    }
}

/// Followed from x0, the byte loads of `from_big` read offsets 1 and 8192.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_far_field_load_reads_its_displacement() {
    const SRC: &str = "struct big { char data[9000]; int tag; };\n\
         static inline int far_byte(struct big *b) { return b->data[8192] + b->data[1]; }\n\
         int from_big(struct big *s) { struct big t = *s; return far_byte(&t); }\n";
    let words = a64_opt_function_words(SRC, "from_big");
    let mut reg: [Option<i64>; 32] = [None; 32];
    reg[0] = Some(0);
    let mut reads = alloc::vec::Vec::new();
    for &w in &words {
        let base = reg[((w >> 5) & 31) as usize];
        let mut def = None;
        if matches!(w & 0xFF80_0000, 0x9100_0000 | 0xD100_0000) {
            // ADD / SUB (immediate), shifted by 12 when bit 22 is set.
            let imm = i64::from((w >> 10) & 0xFFF) << (12 * ((w >> 22) & 1));
            def = base.map(|b| {
                if w & 0x4000_0000 != 0 {
                    b - imm
                } else {
                    b + imm
                }
            });
        } else if w & 0xFF00_0000 == 0x3900_0000 && w & 0x00C0_0000 != 0 {
            // LDRB / LDRSB, scaled offset.
            reads.extend(base.map(|b| b + i64::from((w >> 10) & 0xFFF)));
        } else if w & 0xFF20_0C00 == 0x3800_0000 && w & 0x00C0_0000 != 0 {
            // LDURB / LDURSB, signed 9-bit offset.
            let imm9 = ((((w >> 12) & 0x1FF) as i32) << 23) >> 23;
            reads.extend(base.map(|b| b + i64::from(imm9)));
        }
        reg[(w & 31) as usize] = def;
    }
    reads.sort_unstable();
    assert_eq!(reads, [1, 8192], "byte reads of `from_big`: {words:08x?}");
}

/// An add or subtract of a multiple of 4096 below 2^24 is one shifted-immediate
/// instruction.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_page_multiple_add_takes_the_shifted_immediate() {
    const SRC: &str = "long up(long x) { return x + 8192; }\n\
         long down(long x) { return x - 8192; }\n";
    // ADD / SUB Xd, Xn, #2, LSL #12, with the register fields masked.
    for (name, want) in [("up", 0x9140_0800u32), ("down", 0xD140_0800)] {
        let words = a64_opt_function_words(SRC, name);
        assert!(
            words.iter().any(|&w| w & 0xFFFF_FC00 == want),
            "{name}: {words:08x?}"
        );
    }
}

/// A `double` slot in the frame is stored and read in one instruction
/// without a built address: scaled `str`/`ldr` off `sp` in a static frame,
/// and `stur`/`ldur` off `x29` when sp moves dynamically.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn a64_fp_slot_below_the_frame_pointer_takes_one_instruction() {
    const STATIC_SRC: &str = "double keep(double x) { volatile double y = x; return y + 1.0; }\n";
    let words = a64_opt_function_words(STATIC_SRC, "keep");
    // STR / LDR D at [sp, #imm] (unsigned scaled offset) or STUR / LDUR D at [x29, #-imm].
    let sp_slot = |w: u32, opc: u32| (w & 0xFFC0_03E0) == (0xFD00_03E0 | (opc << 22));
    let fp_slot = |w: u32, opc: u32| {
        (w & 0xFFE0_0FE0) == (0xFC00_03A0 | (opc << 22)) && ((w >> 12) & 0x1FF) >= 0x100
    };
    assert!(
        words.iter().any(|&w| sp_slot(w, 0) || fp_slot(w, 0)),
        "str/stur d: {words:08x?}"
    );
    assert!(
        words.iter().any(|&w| sp_slot(w, 1) || fp_slot(w, 1)),
        "ldr/ldur d: {words:08x?}"
    );
    const DYN_SRC: &str = "void use(void *);\n\
        double keep_dyn(double x, int n) {\n\
            volatile double y = x;\n\
            char buf[n];\n\
            use(buf);\n\
            return y + 1.0;\n\
        }\n";
    let dyn_words = a64_opt_function_words(DYN_SRC, "keep_dyn");
    assert!(
        dyn_words.iter().any(|&w| fp_slot(w, 0)),
        "dynamic stur d: {dyn_words:08x?}"
    );
    assert!(
        dyn_words.iter().any(|&w| fp_slot(w, 1)),
        "dynamic ldur d: {dyn_words:08x?}"
    );
    for ws in [&words, &dyn_words] {
        for pair in ws.windows(2) {
            let sub_fp = (pair[0] & 0xFF80_03E0) == 0xD100_03A0;
            let simd_via =
                (pair[1] & 0x3F00_0000) == 0x3D00_0000 && ((pair[1] >> 5) & 31) == (pair[0] & 31);
            assert!(
                !(sub_fp && simd_via),
                "an FP slot access through a built address: {ws:08x?}"
            );
        }
    }
}

/// An `-O` object over the full register pool, so the pressure caps do not move registers.
fn relocatable_object(src: &str, target: crate::Target) -> alloc::vec::Vec<u8> {
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    let program = Compiler::with_options(
        src.to_string(),
        target,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::new().with_optimize()
    };
    crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(usize::MAX, usize::MAX, || {
        emit_native_with_options(&program, target, opts)
    })
    .unwrap_or_else(|e| panic!("emit object ({target:?}): {e}"))
}

pub(super) fn function_bytes(obj: &[u8], name: &str) -> alloc::vec::Vec<u8> {
    let text = elf64_section(obj, ".text").expect(".text");
    let start = elf_func_value(obj, name).unwrap_or_else(|| panic!("no `{name}`")) as usize;
    let (_, size) = elf_func_symbols(obj)
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no size for `{name}`"));
    text[start..start + size as usize].to_vec()
}

/// `%kN` in an address names the operand's 32-bit register, so the address has
/// 32 bits, which takes the 67 prefix; `%N` and `%qN` name the 64-bit one.
#[cfg(all(badc_x86_64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn an_x86_address_takes_the_width_of_its_operand_registers() {
    const SRC: &str = "int near(long c) { int r; __asm__(\"leal 1(%k1), %0\" : \"=a\"(r) : \"c\"(c)); return r; }\n\
        int far(long c) { int r; __asm__(\"leal 1(%q1), %0\" : \"=a\"(r) : \"c\"(c)); return r; }\n\
        int sum(long c, long d) { int r;\n\
          __asm__(\"leal 5(%k1,%k2,2), %0\" : \"=a\"(r) : \"c\"(c), \"d\"(d)); return r; }\n";
    let obj = relocatable_object(SRC, crate::Target::LinuxX64);
    for (name, code) in [
        ("near", &[0x67, 0x8d, 0x41, 0x01][..]),
        ("far", &[0x8d, 0x41, 0x01]),
        ("sum", &[0x67, 0x8d, 0x44, 0x51, 0x05]),
    ] {
        let bytes = function_bytes(&obj, name);
        let at = bytes.windows(code.len()).position(|w| w == code);
        let at = at.unwrap_or_else(|| panic!("{name}: {bytes:02x?}"));
        let is_near = code[0] == 0x67;
        assert!(
            is_near || at == 0 || bytes[at - 1] != 0x67,
            "{name}: {bytes:02x?}"
        );
    }
}

/// With no modifier an AArch64 general-register operand prints as its `x`
/// view whatever its width, as GCC's operand modifiers specify, and `%w`
/// gives the `w` view. An `int`, and on Windows a `long`, is 32 bits.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "inline-asm"))]
#[test]
fn a_narrow_asm_operand_prints_as_its_x_register() {
    const SRC: &str = "int load(int *p) { int v; __asm__(\"ldr %0, [%1]\" : \"=r\"(v) : \"r\"(p)); return v; }\n\
        int load_w(int *p) { int v; __asm__(\"ldr %w0, [%1]\" : \"=r\"(v) : \"r\"(p)); return v; }\n\
        long here(void) { long a; __asm__(\"adr %0, 1f\\n1:\" : \"=r\"(a)); return a; }\n";
    for target in [crate::Target::LinuxAarch64, crate::Target::WindowsAarch64] {
        let obj = relocatable_object(SRC, target);
        // The template's LDR (unsigned offset): offset 0 from neither sp nor fp.
        let ldr = |name| {
            let ws = function_words(&obj, name);
            let is_ldr =
                |w: &u32| w & 0xbfff_fc00 == 0xb940_0000 && !matches!((w >> 5) & 31, 29 | 31);
            ws.into_iter()
                .find(is_ldr)
                .unwrap_or_else(|| panic!("{target:?}: no LDR in `{name}`"))
        };
        assert_ne!(
            ldr("load") & 1 << 30,
            0,
            "{target:?}: `%0` of an `int` loads 8 bytes"
        );
        assert_eq!(
            ldr("load_w") & 1 << 30,
            0,
            "{target:?}: `%w0` loads 4 bytes"
        );
        let adr = function_words(&obj, "here")
            .iter()
            .any(|w| w & 0x9f00_0000 == 0x1000_0000);
        assert!(adr, "{target:?}: `adr %0` of a `long`");
    }
}

pub(super) fn function_words(obj: &[u8], name: &str) -> alloc::vec::Vec<u32> {
    let b = function_bytes(obj, name);
    b.as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect()
}

/// Whether `ws` stores `rt` and `rt + 1` eight bytes apart from one base, by
/// STP, a scaled STR or STUR.
fn stores_pair(ws: &[u32], rt: u8) -> bool {
    let (lo, hi) = (u32::from(rt), u32::from(rt) + 1);
    let slots = |r: u32| {
        ws.iter().filter_map(move |&w| {
            let base = (w >> 5) & 0x1f;
            if w & 0x1f != r {
                None
            } else if w & 0xffc0_0000 == 0xf900_0000 {
                Some((base, i64::from((w >> 10) & 0xfff) * 8))
            } else if w & 0xffe0_0c00 == 0xf800_0000 {
                Some((base, i64::from(((w >> 12) as i32) << 23 >> 23)))
            } else {
                None
            }
        })
    };
    let stp = |&w: &u32| w & 0xffc0_0000 == 0xa900_0000 && w & 0x1f == lo && (w >> 10) & 0x1f == hi;
    ws.iter().any(stp) || slots(lo).any(|(base, off)| slots(hi).any(|s| s == (base, off + 8)))
}

/// Whether `ws` adds registers `a` and `b` into x0, in either order.
fn adds_regs(ws: &[u32], a: u8, b: u8) -> bool {
    use crate::badc_codegen::aarch64::encode::{Reg, enc_add_reg};
    ws.contains(&enc_add_reg(Reg(0), Reg(a), Reg(b)).word)
        || ws.contains(&enc_add_reg(Reg(0), Reg(b), Reg(a)).word)
}

fn expect_words(ws: &[u32], want: &[u32], what: &str) {
    for w in want {
        assert!(ws.contains(w), "{what}: {w:#010x} missing");
    }
}

/// Apple arm64 stores a named stack argument at its own size and alignment,
/// `char`, `short`, `int`, `char`, `long` past eight `long`s at 0, 2, 4, 8
/// and 16, and a variadic one in an 8-byte slot from the next multiple of 8;
/// the callee loads each from there. AAPCS64 gives every one 8 bytes.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn apple_arm64_packs_narrow_stack_arguments() {
    use crate::Target;
    const SRC: &str = "typedef long L;\n\
        L take(L a0, L a1, L a2, L a3, L a4, L a5, L a6, L a7, char c, short s, int i,\n\
            char c2, L l) { return c + s * 3 + i * 5 + c2 * 7 + l * 11; }\n\
        L ext(L a0, L a1, L a2, L a3, L a4, L a5, L a6, L a7, char c, short s, int i,\n\
            char c2, L l);\n\
        L ext_va(L a0, L a1, L a2, L a3, L a4, L a5, L a6, L a7, int n, ...);\n\
        L give(char c, short s, int i) { return ext(0, 1, 2, 3, 4, 5, 6, 7, c, s, i, c, 9); }\n\
        L give_va(char c) { return ext_va(0, 1, 2, 3, 4, 5, 6, 7, 1, c); }\n";
    // (bytes, offset) of each general-register store, or load of either
    // extension, at `[base, #offset]` (unsigned offset: size 111 0 01 opc
    // imm12 Rn Rt, opc 00 a store), in offset order.
    let accesses = |ws: &[u32], base: u32, load: bool| {
        let mut got: alloc::vec::Vec<(u32, u32)> = ws
            .iter()
            .filter(|&&w| {
                w & 0x3f00_0000 == 0x3900_0000
                    && ((w >> 22) & 3 != 0) == load
                    && (w >> 5) & 0x1f == base
            })
            .map(|&w| (1 << (w >> 30), ((w >> 10) & 0xfff) << (w >> 30)))
            .collect();
        got.sort_by_key(|&(_, off)| off);
        got
    };
    let packed = [(1, 0), (2, 2), (4, 4), (1, 8), (8, 16)];
    for (target, named, variadic) in [
        (Target::MacOSAarch64, &packed, [(4, 0), (8, 8)]),
        (
            Target::LinuxAarch64,
            &[(8, 0), (8, 8), (8, 16), (8, 24), (8, 32)],
            [(8, 0), (8, 8)],
        ),
    ] {
        let obj = relocatable_object(SRC, target);
        let give = function_words(&obj, "give");
        assert_eq!(
            accesses(&give, 31, false),
            named,
            "{target:?} give: {give:08x?}"
        );
        let give_va = function_words(&obj, "give_va");
        assert_eq!(
            accesses(&give_va, 31, false),
            variadic,
            "{target:?} give_va: {give_va:08x?}"
        );
        // Each at its type's width, above the frame record.
        let take = function_words(&obj, "take");
        let from_fp: alloc::vec::Vec<(u32, u32)> = named
            .iter()
            .zip([1, 2, 4, 1, 8])
            .map(|(&(_, off), bytes)| (bytes, off + 16))
            .collect();
        assert_eq!(
            accesses(&take, 29, true),
            from_fp,
            "{target:?} take: {take:08x?}"
        );
    }
}

/// A `float` vector of 4 bytes, narrower than AAPCS64's Short Vectors
/// (6.4.2), crosses a call where clang-compiled code places it on every
/// AArch64 target: as a 32-bit integer argument, in the next general
/// register or an `int`'s stack slot (4 bytes on Apple arm64), and returned
/// in s0. A struct holding it stays in the general registers.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn aarch64_narrow_float_vector_crosses_as_clang_places_it() {
    use crate::Target;
    use crate::badc_codegen::ArgPlacement;
    use crate::badc_codegen::aarch64::encode::{
        Reg, enc_ldr_s_imm, enc_ldr32_imm, enc_str_imm, enc_str_s_imm, enc_str32_imm,
    };
    use crate::badc_codegen::ssa::emit_common::param_placements_common;
    const SRC: &str = "typedef float v1f __attribute__((vector_size(4)));\n\
        struct sf { v1f v; };\n\
        v1f ext_r(void);\n\
        void ext_take(int k, v1f v, int j);\n\
        void ext_s(long a0, long a1, long a2, long a3, long a4, long a5, long a6, long a7,\n\
            v1f v, int j);\n\
        v1f give(v1f *p) { return *p; }\n\
        struct sf give_s(struct sf *p) { return *p; }\n\
        void keep(v1f *out) { *out = ext_r(); }\n\
        void pass(v1f *p) { ext_take(1, *p, 2); }\n\
        void pass_s(v1f *p) { ext_s(0, 1, 2, 3, 4, 5, 6, 7, *p, 9); }\n\
        int take_s(long a0, long a1, long a2, long a3, long a4, long a5, long a6, long a7,\n\
            v1f v, int j) { return j; }\n";
    let x = Reg;
    // `enc` with some register as the base.
    let any_base = |ws: &[u32], enc: &dyn Fn(Reg) -> u32| (0..31).any(|n| ws.contains(&enc(x(n))));
    for (target, slot) in [
        (Target::MacOSAarch64, 4),
        (Target::LinuxAarch64, 8),
        (Target::WindowsAarch64, 8),
    ] {
        let program = crate::Compiler::with_options(
            SRC.into(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let take = funcs.iter().find(|f| f.name == "take_s").expect("take_s");
        let placed = param_placements_common(take, target.abi());
        assert!(
            matches!(
                placed[8],
                ArgPlacement::StructStack {
                    off: 0,
                    size: 4,
                    ..
                }
            ),
            "{target:?} take_s v: {:?}",
            placed[8]
        );
        assert_eq!(placed[9], ArgPlacement::Stack(slot), "{target:?} take_s j");
        let obj = relocatable_object(SRC, target);
        let ws = |name: &str| function_words(&obj, name);
        assert!(
            ws("give").contains(&enc_ldr_s_imm(0, x(0), 0).word),
            "{target:?} give: the vector is not returned in s0"
        );
        assert!(
            any_base(&ws("give_s"), &|b| enc_ldr32_imm(x(0), b, 0).word),
            "{target:?} give_s: the struct is not returned in w0"
        );
        assert!(
            any_base(&ws("keep"), &|b| enc_str_s_imm(0, b, 0).word),
            "{target:?} keep: the result is not read from s0"
        );
        assert!(
            any_base(&ws("pass"), &|b| enc_ldr32_imm(x(1), b, 0).word),
            "{target:?} pass: the vector is not passed in w1"
        );
        // `j` stored at [sp, #slot] as a word, or as a doubleword in an 8-byte slot.
        let pass_s = ws("pass_s");
        assert!(
            (0..31).any(|r| {
                pass_s.contains(&enc_str32_imm(x(r), x(31), slot).word)
                    || (slot == 8 && pass_s.contains(&enc_str_imm(x(r), x(31), slot).word))
            }),
            "{target:?} pass_s: j is not at [sp, #{slot}]"
        );
    }
}

/// An integer vector narrower than 8 bytes returns where clang-compiled
/// code reads it on every AArch64 target: a single element as its bytes in
/// the low bytes of v0 (`ldr s0`, `ldr h0`, `ldr b0`), several widened to
/// equal lanes of d0 (`ushll` from the bytes), which the caller narrows
/// back (`xtn`) before it stores them.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn aarch64_narrow_integer_vectors_return_as_clang_places_them() {
    use crate::Target;
    use crate::badc_codegen::aarch64::encode::{
        Reg, enc_ldr_bh_imm, enc_ldr_s_imm, enc_uxtl, enc_xtn,
    };
    // (type, element bytes, element count)
    const SHAPES: &[(&str, u32, u32)] = &[
        ("int", 4, 1),
        ("short", 2, 1),
        ("char", 1, 1),
        ("short", 2, 2),
        ("char", 1, 4),
        ("char", 1, 2),
    ];
    let mut src = alloc::string::String::new();
    for (i, &(ty, elem, count)) in SHAPES.iter().enumerate() {
        src += &alloc::format!(
            "typedef {ty} v{i} __attribute__((vector_size({})));\n\
             v{i} give{i}(v{i} *p) {{ return *p; }}\n\
             v{i} ext{i}(void);\n\
             int first{i}(void) {{ return ext{i}()[0]; }}\n",
            elem * count
        );
    }
    let x = Reg;
    for target in [
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsAarch64,
    ] {
        let obj = relocatable_object(&src, target);
        for (i, &(_, elem, count)) in SHAPES.iter().enumerate() {
            let size = elem * count;
            let give = function_words(&obj, &alloc::format!("give{i}"));
            let load_v0 = |b: Reg| {
                if size == 4 {
                    enc_ldr_s_imm(0, b, 0).word
                } else {
                    enc_ldr_bh_imm(size, 0, b, 0).word
                }
            };
            assert!(
                (0..31).any(|r| give.contains(&load_v0(x(r)))),
                "{target:?} give{i}: the vector's bytes are not loaded into v0"
            );
            // The widening steps from the element width to 8 / count bytes.
            let lane = if count > 1 { 8 / count } else { elem };
            let mut w = elem;
            while w < lane {
                assert!(
                    give.contains(&enc_uxtl(0, 0, w).word),
                    "{target:?} give{i}: no widening from {w}-byte lanes"
                );
                w *= 2;
            }
            let first = function_words(&obj, &alloc::format!("first{i}"));
            let mut w = lane;
            while w > elem {
                w /= 2;
                assert!(
                    first.contains(&enc_xtn(0, 0, w).word),
                    "{target:?} first{i}: no narrowing to {w}-byte lanes"
                );
            }
            if count == 1 {
                assert!(
                    !give
                        .iter()
                        .chain(&first)
                        .any(|&w| w & 0xBF00_FC00 == 0x0F00_A400 || w & 0xBF3F_FC00 == 0x0E21_2800),
                    "{target:?} {i}: a single element is widened or narrowed"
                );
            }
        }
    }
}

/// Arguments with 16-byte alignment: AAPCS64 C.10 starts one at an even
/// general register, which the Apple arm64 convention does not, and C.14 and
/// System V AMD64 3.5.7 align its stack slot and its `va_arg` read to 16.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn align16_arguments_pair_registers_and_align_stack_slots() {
    use crate::Target;
    use crate::badc_codegen::aarch64::encode::{
        Reg, enc_add_imm, enc_and_align_down, enc_ldr_imm, enc_movz, enc_str_imm,
    };
    const SRC: &str = "#include <stdarg.h>\n\
        typedef long long ll;\n\
        ll take_c(void *ctx, __int128 a, ll c) { return c + (ll)a; }\n\
        ll after_five(ll r0, ll r1, ll r2, ll r3, ll r4, __int128 a, ll c) { return c + (ll)a; }\n\
        ll after_seven(ll r0, ll r1, ll r2, ll r3, ll r4, ll r5, ll r6, __int128 a, ll c)\n\
            { return c + (ll)a; }\n\
        ll va_pair(int n, ...) { va_list ap; va_start(ap, n);\n\
            __int128 a = va_arg(ap, __int128); ll c = va_arg(ap, ll);\n\
            va_end(ap); return (ll)a + c + n; }\n\
        ll ext_take(void *ctx, __int128 a, ll c);\n\
        ll ext_five(ll r0, ll r1, ll r2, ll r3, ll r4, __int128 a, ll c);\n\
        ll ext_seven(ll r0, ll r1, ll r2, ll r3, ll r4, ll r5, ll r6, __int128 a, ll c);\n\
        ll ext_va(int n, ...);\n\
        ll (*ext_va_ptr)(int n, ...);\n\
        ll call_take(void *p, __int128 a) { return ext_take(p, a, 3); }\n\
        ll call_five(__int128 a) { return ext_five(1, 2, 3, 4, 5, a, 9); }\n\
        ll call_seven(__int128 a) { return ext_seven(1, 2, 3, 4, 5, 6, 7, a, 9); }\n\
        ll call_va(__int128 a) { return ext_va(0, a, 3LL); }\n\
        ll call_va_ptr(__int128 a) { return ext_va_ptr(0, a, 3LL); }\n";
    let x = Reg;
    let sp = Reg(31);
    let stores_at = |ws: &[u32], off: u32| {
        ws.iter()
            .any(|&w| w & !0x1f == enc_str_imm(x(0), sp, off).word & !0x1f)
    };
    let rounds = |ws: &[u32]| {
        ws.windows(2)
            .filter(|p| {
                (0..31).any(|r| {
                    p[0] == enc_add_imm(x(r), x(r), 15).word
                        && p[1] == enc_and_align_down(x(r), x(r), 4).word
                })
            })
            .count()
    };

    // (target, the pair's first register, the next general register).
    for (target, pair, next) in [
        (Target::LinuxAarch64, 2, 4),
        (Target::WindowsAarch64, 2, 4),
        (Target::MacOSAarch64, 1, 3),
    ] {
        let obj = relocatable_object(SRC, target);
        // The sum reads the pair's low register and `c` straight from
        // their argument registers.
        let take_c = function_words(&obj, "take_c");
        assert!(
            adds_regs(&take_c, pair, next),
            "{target:?} take_c: the pair is not x{pair}: {take_c:08x?}"
        );
        // The pair arrives where the call passes it, as its parts outside
        // Windows; Windows loads it from the parameter's object.
        let call_take = function_words(&obj, "call_take");
        let what_take = alloc::format!("{target:?} call_take");
        expect_words(&call_take, &[enc_movz(x(next), 3, 0).word], &what_take);
        if matches!(target, Target::WindowsAarch64) {
            let loads = [
                enc_ldr_imm(x(pair + 1), x(pair), 8).word,
                enc_ldr_imm(x(pair), x(pair), 0).word,
            ];
            expect_words(&call_take, &loads, &what_take);
        } else {
            assert_eq!(call_take.len(), 6, "{what_take}: {call_take:08x?}");
        }
        let want = if matches!(target, Target::LinuxAarch64) {
            2
        } else {
            1
        };
        assert_eq!(
            rounds(&function_words(&obj, "va_pair")),
            want,
            "{target:?} va_pair"
        );
        for name in ["call_va", "call_va_ptr"] {
            let call = function_words(&obj, name);
            let what = alloc::format!("{target:?} {name}");
            if matches!(target, Target::MacOSAarch64) {
                expect_words(
                    &call,
                    &[
                        enc_str_imm(x(17), sp, 0).word,
                        enc_str_imm(x(17), sp, 8).word,
                    ],
                    &what,
                );
                assert!(stores_at(&call, 16), "{what}: c not at [sp, #16]");
            } else {
                let caller = [
                    enc_ldr_imm(x(3), x(2), 8).word,
                    enc_ldr_imm(x(2), x(2), 0).word,
                    enc_movz(x(4), 3, 0).word,
                ];
                expect_words(&call, &caller, &what);
            }
        }
    }

    // After five register arguments the pair takes x6:x7 and `c` the stack;
    // after seven the pair itself spills, 16-aligned, ahead of `c`.
    let obj = relocatable_object(SRC, Target::LinuxAarch64);
    let after_five = function_words(&obj, "after_five");
    let reads_c = after_five
        .iter()
        .any(|&w| w & !0x1f == enc_ldr_imm(x(0), x(29), 16).word & !0x1f);
    assert!(
        reads_c && (0..31).any(|r| adds_regs(&after_five, 6, r)),
        "after_five: the pair is not x6: {after_five:08x?}"
    );
    let seven = [
        enc_ldr_imm(x(17), x(29), 16).word,
        enc_ldr_imm(x(17), x(29), 24).word,
        enc_ldr_imm(x(0), x(29), 32).word,
    ];
    expect_words(&function_words(&obj, "after_seven"), &seven, "after_seven");
    // The pair moves from its parameter registers into x6:x7 as its parts:
    // nothing is loaded into them.
    let call_five = function_words(&obj, "call_five");
    let loads_pair = |&w: &u32| w & 0xffc0_0000 == 0xf940_0000 && matches!(w & 0x1f, 6 | 7);
    assert!(
        !call_five.iter().any(loads_pair),
        "call_five: {call_five:08x?}"
    );
    assert!(stores_at(&call_five, 0), "call_five: c not at [sp]");
    let call_seven = function_words(&obj, "call_seven");
    expect_words(
        &call_seven,
        &[
            enc_str_imm(x(17), sp, 0).word,
            enc_str_imm(x(17), sp, 8).word,
        ],
        "call_seven",
    );
    assert!(stores_at(&call_seven, 16), "call_seven: c not at [sp, #16]");

    let va = function_bytes(&relocatable_object(SRC, Target::LinuxX64), "va_pair");
    let align = [0x49, 0x83, 0xc2, 0x0f, 0x49, 0x83, 0xe2, 0xf0];
    assert!(
        va.windows(align.len()).any(|w| w == align),
        "LinuxX64 va_pair: the overflow read is not aligned to 16"
    );
}

/// A struct aligned to 16 only by its own attribute: Linux arm64 places it by its
/// natural alignment, the Apple and Windows arm64 conventions by its full alignment.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn attribute_aligned_aggregate_is_placed_per_arm64_platform() {
    use crate::Target;
    use crate::badc_codegen::aarch64::encode::{Reg, enc_ldr_imm, enc_movz, enc_str_imm};
    const SRC: &str = "typedef long long ll;\n\
        struct whole16 { ll lo; ll hi; } __attribute__((aligned(16)));\n\
        ll take_reg(ll x, struct whole16 s, ll c) { return c + s.hi; }\n\
        ll ext_reg(ll x, struct whole16 s, ll c);\n\
        ll ext_stack(ll r0, ll r1, ll r2, ll r3, ll r4, ll r5, ll r6, ll r7, ll x,\n\
            struct whole16 s, ll c);\n\
        ll call_reg(struct whole16 *p) { return ext_reg(1, *p, 3); }\n\
        ll call_stack(struct whole16 *p) { return ext_stack(0, 1, 2, 3, 4, 5, 6, 7, 8, *p, 3); }\n";
    let x = Reg;
    let sp = Reg(31);
    for (target, pair, slot) in [
        (Target::LinuxAarch64, 1, 8),
        (Target::MacOSAarch64, 1, 16),
        (Target::WindowsAarch64, 2, 16),
    ] {
        let obj = relocatable_object(SRC, target);
        let what = |f: &str| alloc::format!("{target:?} {f}");
        // The sum reads the pair's high register and `c` straight from
        // their argument registers.
        let take_reg = function_words(&obj, "take_reg");
        assert!(
            adds_regs(&take_reg, pair + 1, pair + 2),
            "{}: the pair is not x{pair}: {take_reg:08x?}",
            what("take_reg")
        );
        // The eightbytes load from `*p` into the pair, as the parts outside
        // Windows, through the base routed into the pair on Windows.
        let call_reg = function_words(&obj, "call_reg");
        let base = if matches!(target, Target::WindowsAarch64) {
            pair
        } else {
            0
        };
        let pair_load =
            crate::badc_codegen::aarch64::encode::enc_ldp_off(x(pair), x(pair + 1), x(base), 0)
                .word;
        let single_loads = [
            enc_ldr_imm(x(pair + 1), x(base), 8).word,
            enc_ldr_imm(x(pair), x(base), 0).word,
        ];
        assert!(
            call_reg.contains(&pair_load) || single_loads.iter().all(|w| call_reg.contains(w)),
            "{}: neither paired nor single loads for struct halves: {call_reg:08x?}",
            what("call_reg")
        );
        expect_words(
            &call_reg,
            &[enc_movz(x(pair + 2), 3, 0).word],
            &what("call_reg"),
        );
        let stack = function_words(&obj, "call_stack");
        let copy = [
            enc_str_imm(x(17), sp, slot).word,
            enc_str_imm(x(17), sp, slot + 8).word,
        ];
        expect_words(&stack, &copy, &what("call_stack"));
        let other = if slot == 8 { 24 } else { 8 };
        assert!(
            !stack.contains(&enc_str_imm(x(17), sp, other).word),
            "{}: a struct half at [sp, #{other}]",
            what("call_stack")
        );
    }
}

/// Each argument class takes its own registers (AAPCS64 6.4.2, System V AMD64
/// 3.2.3), a variadic callee's named `double` included unless its convention
/// passes variadic calls in the integer bank; Windows x64 places by position.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn argument_classes_take_their_own_registers() {
    use crate::Target;
    use crate::badc_codegen::ir::{FpMask, Inst};
    let wide: alloc::vec::Vec<alloc::string::String> =
        (0..34).map(|i| alloc::format!("ll a{i}")).collect();
    let src = alloc::format!(
        "#include <stdarg.h>\n\
         typedef long long ll;\n\
         double take8(ll a0, ll a1, ll a2, ll a3, ll a4, ll a5, ll a6, ll a7, ll a8, double d)\n\
         {{ return d; }}\n\
         ll take9d(double d0, double d1, double d2, double d3, double d4, double d5,\n\
           double d6, double d7, double d8, ll x) {{ return x; }}\n\
         double take34({}, double d) {{ return d; }}\n\
         double vnamed(double first, int n, ...)\n\
         {{ va_list ap; va_start(ap, n); double s = first + va_arg(ap, double); va_end(ap);\n\
           return s; }}\n\
         double ext8(ll a0, ll a1, ll a2, ll a3, ll a4, ll a5, ll a6, ll a7, ll a8, double d);\n\
         ll ext9d(double d0, double d1, double d2, double d3, double d4, double d5,\n\
           double d6, double d7, double d8, ll x);\n\
         double call8(double d) {{ return ext8(0, 1, 2, 3, 4, 5, 6, 7, 8, d); }}\n\
         ll call9d(ll x) {{ return ext9d(0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5, x); }}\n",
        wide.join(", ")
    );
    let all = [
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
    ];
    for target in all {
        let program = crate::Compiler::with_options(
            src.clone(),
            target,
            crate::CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let func = |name: &str| {
            funcs
                .iter()
                .find(|f| f.name == name)
                .unwrap_or_else(|| panic!("{target:?}: no `{name}`"))
        };
        let call_mask = |name: &str| -> FpMask {
            func(name)
                .insts
                .iter()
                .find_map(|i| match i {
                    Inst::Call { call, .. } => {
                        let CallOperands { fp_arg_mask, .. } = &**call;
                        Some(fp_arg_mask.clone())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{target:?}: `{name}` makes no call"))
        };
        assert!(func("take8").param_fp_mask.has(9), "{target:?} take8");
        assert!(func("take34").param_fp_mask.has(34), "{target:?} take34");
        assert!(
            (0..9).all(|i| func("take9d").param_fp_mask.has(i)),
            "{target:?} take9d"
        );
        assert!(call_mask("call8").has(9), "{target:?} call8");
        assert!(
            (0..9).all(|i| call_mask("call9d").has(i)),
            "{target:?} call9d"
        );
        let int_only = matches!(target, Target::WindowsAarch64 | Target::WindowsX64);
        assert_eq!(
            func("vnamed").param_fp_mask.has(0),
            !int_only,
            "{target:?} vnamed"
        );
    }

    // A load of a d register from memory: `ldr` with a scaled offset, `ldur`.
    let loads_d = |ws: &[u32]| {
        ws.iter()
            .any(|&w| w & 0xffc0_0000 == 0xfd40_0000 || w & 0xffe0_0c00 == 0xfc40_0000)
    };
    // A store of any x or d register to `[sp, #off]`.
    let stores_sp = |ws: &[u32], off: u32| {
        let imm = off / 8;
        ws.iter().any(|&w| {
            let base = w & !0x1f;
            base == (0xf900_0000 | (imm << 10) | (31 << 5))
                || base == (0xfd00_0000 | (imm << 10) | (31 << 5))
        })
    };
    for target in [
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsAarch64,
    ] {
        let obj = relocatable_object(&src, target);
        for name in ["take8", "take34"] {
            assert!(
                !loads_d(&function_words(&obj, name)),
                "{target:?} {name}: reads d from memory"
            );
        }
        for name in ["call8", "call9d"] {
            let ws = function_words(&obj, name);
            assert!(stores_sp(&ws, 0), "{target:?} {name}: no argument at [sp]");
            assert!(
                !stores_sp(&ws, 8),
                "{target:?} {name}: an argument at [sp, #8]"
            );
        }
    }
    // An x86 load of an xmm register from memory: movsd or movq with a memory operand.
    let loads_xmm = |b: &[u8]| {
        (0..b.len()).any(|i| {
            let rest = &b[i + 1..];
            let rest = match rest.first() {
                Some(0x40..=0x4f) => &rest[1..],
                _ => rest,
            };
            rest.len() >= 3
                && matches!(
                    (b[i], rest[0], rest[1]),
                    (0xf2, 0x0f, 0x10) | (0xf3, 0x0f, 0x7e)
                )
                && rest[2] >> 6 != 3
        })
    };
    let sysv = relocatable_object(&src, Target::LinuxX64);
    for name in ["take8", "take34"] {
        assert!(
            !loads_xmm(&function_bytes(&sysv, name)),
            "LinuxX64 {name}: reads xmm from memory"
        );
    }
    let win = relocatable_object(&src, Target::WindowsX64);
    assert!(
        loads_xmm(&function_bytes(&win, "take8")),
        "WindowsX64 take8: `d` is not read from the stack"
    );
}

/// A variadic aggregate over 16 bytes is read through the address in its slot on
/// AArch64 (AAPCS64 B.4; an HFA outside Windows by value) and from the System V stack.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn variadic_aggregate_over_16_bytes_is_read_where_the_caller_passed_it() {
    use crate::Target;
    use crate::badc_codegen::aarch64::encode::{Reg, enc_add_imm, enc_ldr_imm, enc_str_imm};
    const SRC: &str = "#include <stdarg.h>\n\
        typedef long long ll;\n\
        struct big { ll a, b, c; };\n\
        struct hfa3 { double a, b, c; };\n\
        ll va_big(int n, ...) { va_list ap; va_start(ap, n);\n\
            struct big s = va_arg(ap, struct big); va_end(ap); return s.a + s.c + n; }\n\
        double va_hfa(int n, ...) { va_list ap; va_start(ap, n);\n\
            struct hfa3 s = va_arg(ap, struct hfa3); va_end(ap); return s.a + s.c + n; }\n";
    let x = Reg;
    // The cursor advance `add a, r, #stride ; str a, [p]`, then `ldr r, [r]` or not.
    let cursor = |ws: &[u32], stride: u32, by_ref: bool| {
        ws.windows(3).any(|w| {
            (0..31).any(|r| {
                (0..31).any(|a| {
                    w[0] == enc_add_imm(x(a), x(r), stride).word
                        && (0..31).any(|p| w[1] == enc_str_imm(x(a), x(p), 0).word)
                        && (w[2] == enc_ldr_imm(x(r), x(r), 0).word) == by_ref
                })
            })
        })
    };
    for (target, name, stride, by_ref) in [
        (Target::MacOSAarch64, "va_big", 8, true),
        (Target::MacOSAarch64, "va_hfa", 24, false),
        (Target::WindowsAarch64, "va_big", 8, true),
        (Target::WindowsAarch64, "va_hfa", 8, true),
    ] {
        let ws = function_words(&relocatable_object(SRC, target), name);
        assert!(cursor(&ws, stride, by_ref), "{target:?} {name}");
    }
    let ws = function_words(&relocatable_object(SRC, Target::LinuxAarch64), "va_big");
    expect_words(
        &ws,
        &[
            enc_add_imm(x(16), x(16), 8).word,
            enc_add_imm(x(9), x(16), 8).word,
            enc_ldr_imm(x(16), x(16), 0).word,
        ],
        "LinuxAarch64 va_big",
    );
    let b = function_bytes(&relocatable_object(SRC, Target::LinuxX64), "va_big");
    let has = |seq: &[u8]| b.windows(seq.len()).any(|w| w == seq);
    assert!(
        has(&[0x4d, 0x8b, 0x53, 0x08, 0x49, 0x83, 0x43, 0x08, 0x18]),
        "LinuxX64 va_big: no `mov r10, [r11 + 8]; add qword [r11 + 8], 24`"
    );
    assert!(
        !has(&[0x41, 0x83, 0x03, 0x18]),
        "LinuxX64 va_big: read from the save area"
    );
}

/// AAPCS64 B.4: `va_arg` of a homogeneous aggregate takes `__vr_offs`
/// forward by 16 per element and copies element `k` from its save slot at
/// `16 * k` to `k * width` of a temporary; `__gr_offs` is not read. A
/// binary128 element or a 128-bit vector is its whole slot.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn variadic_hfa_elements_come_from_the_vector_save_area() {
    use crate::Target;
    use crate::badc_codegen::aarch64::encode::{
        Reg, enc_add_imm, enc_ldr_imm, enc_ldr32_imm, enc_ldrsw_imm, enc_str_imm, enc_str32_imm,
    };
    const SRC: &str = "#include <stdarg.h>\n\
        struct d3 { double a, b, c; };\n\
        struct f4 { float a, b, c, d; };\n\
        struct q1 { long double v; };\n\
        typedef float v4f __attribute__((vector_size(16)));\n\
        struct v2 { v4f a, b; };\n\
        double va_d3(int n, ...) { va_list ap; va_start(ap, n);\n\
            struct d3 s = va_arg(ap, struct d3); va_end(ap); return s.a + s.c + n; }\n\
        double va_f4(int n, ...) { va_list ap; va_start(ap, n);\n\
            struct f4 s = va_arg(ap, struct f4); va_end(ap); return s.a + s.d + n; }\n\
        long double va_q1(int n, ...) { va_list ap; va_start(ap, n);\n\
            struct q1 s = va_arg(ap, struct q1); va_end(ap); return s.v + n; }\n\
        float va_v2(int n, ...) { va_list ap; va_start(ap, n);\n\
            struct v2 s = va_arg(ap, struct v2); va_end(ap); return s.a[0] + s.b[3] + n; }\n";
    let x = Reg;
    let obj = relocatable_object(SRC, Target::LinuxAarch64);
    for (name, n, width) in [
        ("va_d3", 3u32, 8u32),
        ("va_f4", 4, 4),
        ("va_q1", 1, 16),
        ("va_v2", 2, 16),
    ] {
        let ws = function_words(&obj, name);
        expect_words(
            &ws,
            &[
                enc_ldrsw_imm(x(16), x(17), 28).word,
                enc_add_imm(x(16), x(16), 16 * n).word,
            ],
            name,
        );
        assert!(
            !ws.contains(&enc_ldrsw_imm(x(16), x(17), 24).word),
            "{name}: reads __gr_offs"
        );
        // `ldr x17, [src, #16k + p] ; str x17, [dst, #wk + p]` for each part.
        let parts: alloc::vec::Vec<(u32, u32)> = (0..n)
            .flat_map(|k| {
                (0..width)
                    .step_by(8)
                    .map(move |p| (16 * k + p, width * k + p))
            })
            .collect();
        let copy = |src: u8, dst: u8, (from, to): (u32, u32)| {
            if width == 4 {
                [
                    enc_ldr32_imm(x(17), x(src), from).word,
                    enc_str32_imm(x(17), x(dst), to).word,
                ]
            } else {
                [
                    enc_ldr_imm(x(17), x(src), from).word,
                    enc_str_imm(x(17), x(dst), to).word,
                ]
            }
        };
        let copies = ws.windows(2 * parts.len()).any(|w| {
            (0..31).any(|src| {
                (0..31).any(|dst| {
                    parts
                        .iter()
                        .enumerate()
                        .all(|(i, &p)| w[2 * i..2 * i + 2] == copy(src, dst, p))
                })
            })
        });
        assert!(
            copies,
            "{name}: the elements are not copied from their slots"
        );
    }
}

/// System V AMD64 3.5.7: `va_arg` takes each eightbyte of an aggregate from
/// the save area of its class, checking room for all of them first -- two
/// SSE eightbytes from the vector area, 16 bytes apart; an INTEGER and an
/// SSE one from one area each -- and an x87 aggregate only from the
/// overflow area.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn sysv_va_arg_takes_each_eightbyte_from_its_area() {
    use crate::Target;
    use crate::badc_codegen::x86_64::encode::{Reg, emit_mi, emit_mov_r32_mem, emit_ri};
    use crate::badc_codegen::x86_64::table::Mnem;
    const SRC: &str = "#include <stdarg.h>\n\
        struct d2 { double x, y; };\n\
        struct ld { long l; double d; };\n\
        struct x87 { long double v; };\n\
        double va_d2(int n, ...) { va_list ap; va_start(ap, n);\n\
            struct d2 s = va_arg(ap, struct d2); va_end(ap); return s.x + s.y + n; }\n\
        double va_ld(int n, ...) { va_list ap; va_start(ap, n);\n\
            struct ld s = va_arg(ap, struct ld); va_end(ap); return s.l + s.d + n; }\n\
        long double va_x87(int n, ...) { va_list ap; va_start(ap, n);\n\
            struct x87 s = va_arg(ap, struct x87); va_end(ap); return s.v + n; }\n";
    let (r10, r11) = (Reg(10), Reg(11));
    let bytes = |f: &dyn Fn(&mut crate::badc_codegen::ssa::code_buf::CodeBuf)| {
        let mut v = crate::badc_codegen::ssa::code_buf::CodeBuf::default();
        f(&mut v);
        v.into_bytes()
    };
    // Load an offset field, check it, advance it.
    let load_gp = bytes(&|v| emit_mov_r32_mem(v, r10, r11, 0));
    let load_fp = bytes(&|v| emit_mov_r32_mem(v, r10, r11, 4));
    let room = |limit| bytes(&|v| emit_ri(v, Mnem::Cmp, 8, r10, limit));
    let step_gp = bytes(&|v| emit_mi(v, Mnem::Add, 4, r11, 0, 8));
    let step_fp = bytes(&|v| emit_mi(v, Mnem::Add, 4, r11, 4, 16));
    let obj = relocatable_object(SRC, Target::LinuxX64);
    let has = |b: &[u8], seq: &[u8]| b.windows(seq.len()).any(|w| w == seq);
    let count = |b: &[u8], seq: &[u8]| b.windows(seq.len()).filter(|w| *w == seq).count();
    let d2 = function_bytes(&obj, "va_d2");
    assert!(
        has(&d2, &[load_fp.clone(), room(176 - 32)].concat()),
        "va_d2: room for two"
    );
    assert_eq!(count(&d2, &step_fp), 2, "va_d2: two vector slots");
    assert!(!has(&d2, &load_gp), "va_d2: reads gp_offset");
    let ld = function_bytes(&obj, "va_ld");
    assert!(
        has(&ld, &[load_gp.clone(), room(48 - 8)].concat()),
        "va_ld: room in the gp area"
    );
    assert!(
        has(&ld, &[load_fp.clone(), room(176 - 16)].concat()),
        "va_ld: room in the fp area"
    );
    assert_eq!(
        (count(&ld, &step_gp), count(&ld, &step_fp)),
        (1, 1),
        "va_ld"
    );
    let x87 = function_bytes(&obj, "va_x87");
    assert!(
        !has(&x87, &load_gp) && !has(&x87, &load_fp),
        "va_x87: reads a register save area"
    );
}

/// Win64 passes every argument not of 1, 2, 4 or 8 bytes by reference, so `va_arg` loads it.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn win64_va_arg_reads_a_type_passed_by_reference_through_its_slot() {
    use crate::Target;
    const SRC: &str = "#include <stdarg.h>\n\
        typedef long long ll;\n\
        struct s16 { ll a, b; };\n\
        struct s3 { char a, b, c; };\n\
        struct s8 { ll a; };\n\
        ll va_i128(int n, ...) { va_list ap; va_start(ap, n);\n\
            __int128 a = va_arg(ap, __int128); va_end(ap); return (ll)a + n; }\n\
        ll va_s16(int n, ...) { va_list ap; va_start(ap, n);\n\
            struct s16 s = va_arg(ap, struct s16); va_end(ap); return s.a + s.b + n; }\n\
        ll va_s3(int n, ...) { va_list ap; va_start(ap, n);\n\
            struct s3 s = va_arg(ap, struct s3); va_end(ap); return s.a + s.c + n; }\n\
        ll va_s8(int n, ...) { va_list ap; va_start(ap, n);\n\
            struct s8 s = va_arg(ap, struct s8); va_end(ap); return s.a + n; }\n";
    let obj = relocatable_object(SRC, Target::WindowsX64);
    // `add qword [ap], 8` then `mov r, [r]`, both REX.W with a mod-00 ModRM.
    let loads_through = |b: &[u8]| {
        b.windows(7).any(|w| {
            let modrm = w[6];
            w[0] & 0xfe == 0x48
                && w[1] == 0x83
                && w[2] >> 3 == 0
                && w[3] == 0x08
                && w[4] & 0xfa == 0x48
                && w[5] == 0x8b
                && modrm >> 6 == 0
                && (modrm >> 3) & 7 == modrm & 7
                && (w[4] >> 2) & 1 == w[4] & 1
        })
    };
    for (name, by_ref) in [
        ("va_i128", true),
        ("va_s16", true),
        ("va_s3", true),
        ("va_s8", false),
    ] {
        assert_eq!(
            loads_through(&function_bytes(&obj, name)),
            by_ref,
            "WindowsX64 {name}"
        );
    }
}

/// A Windows arm64 variadic 16-byte composite that reaches x7 is split as the
/// convention's imaginary stack lays it out: its first eightbyte in x7, the
/// second at [sp]. AAPCS64 C.13 puts the whole composite on the stack.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn windows_arm64_variadic_composite_at_x7_is_split_with_the_stack() {
    use crate::Target;
    use crate::badc_codegen::aarch64::encode::{Reg, enc_ldr_imm, enc_str_imm};
    const SRC: &str = "typedef long long ll;\n\
        struct s16 { ll a, b; };\n\
        ll ext7(int n, ...);\n\
        ll call7(struct s16 *p) { return ext7(0, 1LL, 2LL, 3LL, 4LL, 5LL, 6LL, *p, 9LL); }\n";
    let (x, sp) = (Reg, Reg(31));
    let ws = function_words(&relocatable_object(SRC, Target::WindowsAarch64), "call7");
    expect_words(
        &ws,
        &[
            enc_ldr_imm(x(7), x(7), 0).word,
            enc_ldr_imm(x(17), x(16), 8).word,
            enc_str_imm(x(17), sp, 0).word,
        ],
        "WindowsAarch64 call7",
    );
    assert!(
        !ws.contains(&enc_str_imm(x(17), sp, 8).word),
        "WindowsAarch64 call7"
    );
    assert!(
        ws.iter()
            .any(|&w| w & !0x1f == enc_str_imm(x(0), sp, 8).word & !0x1f),
        "WindowsAarch64 call7: the argument after the composite is not at [sp, #8]"
    );
    let ws = function_words(&relocatable_object(SRC, Target::LinuxAarch64), "call7");
    expect_words(
        &ws,
        &[
            enc_str_imm(x(17), sp, 0).word,
            enc_str_imm(x(17), sp, 8).word,
        ],
        "LinuxAarch64 call7",
    );
}

/// Whether `code` holds a 64-bit load `mov r64, [base + disp]` from the
/// general register `base` below r8, `disp` 0 or an 8-bit displacement.
fn loads_from(code: &[u8], base: u8, disp: u8) -> bool {
    code.windows(4).any(|w| {
        let (md, rm) = (w[2] >> 6, w[2] & 7);
        matches!(w[0], 0x48 | 0x4c)
            && w[1] == 0x8b
            && rm == base
            && ((md == 0 && disp == 0) || (md == 1 && w[3] == disp))
    })
}

/// A variadic callee's named by-value aggregate travels in registers as a
/// non-variadic one's does, and `va_start` starts past it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn named_aggregate_of_a_variadic_callee_is_passed_by_value() {
    use crate::Target;
    use crate::badc_codegen::aarch64::encode::{Reg, enc_add_imm, enc_ldr_imm, enc_movn};
    const SRC: &str = "#include <stdarg.h>\n\
        typedef long long ll;\n\
        struct s8 { ll v; };\n\
        ll nva(__int128 a, ...) { va_list ap; va_start(ap, a);\n\
            ll c = va_arg(ap, ll); va_end(ap); return (ll)a + c; }\n\
        ll ext_nva(__int128 a, ...);\n\
        ll call_nva(__int128 *p) { return ext_nva(*p, 3LL); }\n\
        ll w8(struct s8 s, ...) { va_list ap; va_start(ap, s);\n\
            ll c = va_arg(ap, ll); va_end(ap); return s.v + c; }\n\
        ll ext_w8(struct s8 s, ...);\n\
        ll call_w8(struct s8 *p) { return ext_w8(*p, 3LL); }\n";
    let x = Reg;
    let pair = [
        enc_ldr_imm(x(1), x(0), 8).word,
        enc_ldr_imm(x(0), x(0), 0).word,
    ];
    for (target, nva_start, w8_start) in [
        (Target::LinuxAarch64, 0, 0),
        (Target::MacOSAarch64, 16, 16),
        (Target::WindowsAarch64, 32, 24),
    ] {
        let obj = relocatable_object(SRC, target);
        let what = |f: &str| alloc::format!("{target:?} {f}");
        let mut nva = alloc::vec::Vec::new();
        if nva_start > 0 {
            nva.push(enc_add_imm(x(17), x(29), nva_start).word);
            expect_words(
                &function_words(&obj, "w8"),
                &[enc_add_imm(x(17), x(29), w8_start).word],
                &what("w8"),
            );
        } else {
            nva.push(enc_movn(x(17), 0x2f, 0).word);
        }
        let nva_words = function_words(&obj, "nva");
        assert!(
            stores_pair(&nva_words, 0),
            "{}: the pair is not x0",
            what("nva")
        );
        expect_words(&nva_words, &nva, &what("nva"));
        expect_words(&function_words(&obj, "call_nva"), &pair, &what("call_nva"));
        let ws = function_words(&obj, "call_w8");
        assert!(
            ws.contains(&enc_ldr_imm(x(0), x(0), 0).word),
            "{}",
            what("call_w8")
        );
    }
    let has = |b: &[u8], seq: &[u8]| b.windows(seq.len()).any(|w| w == seq);
    let sysv = relocatable_object(SRC, Target::LinuxX64);
    // movl $16, gp_offset ; mov rsi, [rdi + 8] ; mov rdi, [rdi]
    assert!(has(
        &function_bytes(&sysv, "nva"),
        &[0xc7, 0x00, 0x10, 0, 0, 0]
    ));
    // The named `__int128` goes as its two eightbytes, each loaded from `*p`.
    let call = function_bytes(&sysv, "call_nva");
    assert!(
        loads_from(&call, 7, 8) && loads_from(&call, 7, 0),
        "call_nva: {call:x?}"
    );
    let win = relocatable_object(SRC, Target::WindowsX64);
    // lea r10, [rbp + 24] ; mov rcx, [rcx]
    assert!(has(&function_bytes(&win, "w8"), &[0x4c, 0x8d, 0x55, 0x18]));
    assert!(has(&function_bytes(&win, "call_w8"), &[0x48, 0x8b, 0x09]));
}

/// Through a pointer, a hidden-pointer callee takes a named aggregate in its class, a
/// variadic one as well, and a variadic tail takes its aggregates by value.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn out_pointer_callee_aggregates_follow_the_callee_convention() {
    use crate::Target;
    const SRC: &str = "typedef long long ll;\n\
        struct pair { ll lo, hi; };\n\
        struct big { ll a, b, c; };\n\
        struct big vtail(int n, ...);\n\
        struct big (*fp)(ll, struct pair);\n\
        struct big (*vfp)(struct pair, ...);\n\
        ll call_ptr(struct pair *p) { return fp(1, *p).c; }\n\
        ll vcall_ptr(struct pair *p) { return vfp(*p, 1LL).c; }\n\
        ll call_vtail(struct pair *p) { return vtail(1, *p).c; }\n";
    let obj = relocatable_object(SRC, Target::LinuxX64);
    let has = |name: &str, seq: &[u8]| {
        function_bytes(&obj, name)
            .windows(seq.len())
            .any(|w| w == seq)
    };
    // A named pair goes as its eightbytes, each loaded from `*p` in rdi.
    for name in ["call_ptr", "vcall_ptr"] {
        let code = function_bytes(&obj, name);
        assert!(
            loads_from(&code, 7, 0) && loads_from(&code, 7, 8),
            "{name}: {code:x?}"
        );
    }
    // mov rcx, [rdx + 8] and mov rdx, [rdx]: the variadic tail's pair, by address.
    let (hi, lo) = ([0x48, 0x8b, 0x4a, 0x08], [0x48, 0x8b, 0x12]);
    assert!(
        has("call_vtail", &hi) && has("call_vtail", &lo),
        "call_vtail: the pair by address"
    );
}

/// C99 7.20.3.3: `malloc` takes a `size_t`, so a 3 GiB request reaches the
/// call unextended on every target.
#[test]
fn malloc_size_reaches_the_call_unextended() {
    use crate::badc_codegen::ir::Inst;
    let src = "#include <stdlib.h>\n\
               void *big(size_t n) { return malloc(n); }\n\
               int main(void) { return big((size_t)3 << 30) != 0; }\n";
    for target in crate::Target::NATIVE {
        let program = crate::Compiler::with_target(src.to_string(), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let big = funcs.iter().find(|f| f.name == "big").expect("big");
        assert!(
            !big.insts.iter().any(|i| matches!(i, Inst::Extend { .. })),
            "{target:?}: the `size_t` argument of `malloc` must not be extended"
        );
    }
}

/// System V AMD64 3.2.3 and Win64: the hidden result pointer is integer argument 0 and
/// every declared parameter keeps its class, at the call and in the callee.
#[test]
fn hidden_result_pointer_leaves_argument_classes_in_place() {
    use crate::Target;
    use crate::badc_codegen::ArgPlacement as P;
    use crate::badc_codegen::ir::Inst;
    const SRC: &str = "struct big { long long a, b, c, d; };\n\
        struct pt { double x, y; };\n\
        struct big f(double d, struct pt p, int i)\n\
        { struct big r = { (long long)d, (long long)p.x, (long long)p.y, i }; return r; }\n\
        long long use_f(void) { struct pt p = { 2.0, 3.0 }; return f(1.0, p, 7).d; }\n\
        struct big g(float a, float b, float c, float d, float e)\n\
        { struct big r = { (long long)a, (long long)b, (long long)c, (long long)(d + e) }; return r; }\n\
        int main(void) { return use_f() != 7 || g(1, 2, 3, 4, 5).d != 9; }\n";
    for target in [Target::LinuxX64, Target::WindowsX64] {
        let program = crate::Compiler::with_target(SRC.to_string(), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let abi = target.abi();
        let reg = |k: usize| abi.int_arg_regs[k];
        let f = funcs.iter().find(|x| x.name == "f").expect("f");
        let plan = crate::badc_codegen::ssa::emit_common::param_plan(f, abi, f.n_params);
        assert_eq!(
            plan.placements[0],
            P::IntReg(reg(0)),
            "{target:?}: hidden pointer"
        );
        if matches!(target, Target::LinuxX64) {
            assert_eq!(plan.placements[1], P::FpReg(0), "{target:?}: d");
            assert!(
                matches!(plan.placements[2], P::StructRegs { regs, n: 2, .. }
                    if regs[0].is_fp && regs[0].reg == 1 && regs[1].is_fp && regs[1].reg == 2),
                "{target:?}: p in xmm1:xmm2, got {:?}",
                plan.placements[2]
            );
            assert_eq!(plan.placements[3], P::IntReg(reg(1)), "{target:?}: i");
        } else {
            assert_eq!(plan.placements[1], P::FpReg(1), "{target:?}: d");
            assert_eq!(plan.placements[2], P::IntReg(reg(2)), "{target:?}: &p");
            assert_eq!(plan.placements[3], P::IntReg(reg(3)), "{target:?}: i");
        }
        // No parameter of `g` reads an argument cell, so the count must name the pointer.
        let g = funcs.iter().find(|x| x.name == "g").expect("g");
        let plan_g = crate::badc_codegen::ssa::emit_common::param_plan(g, abi, g.n_params);
        assert_eq!(g.n_params, 6, "{target:?}: g's arguments");
        assert_eq!(
            plan_g.placements[0],
            P::IntReg(reg(0)),
            "{target:?}: g's hidden pointer"
        );
        let caller = funcs.iter().find(|x| x.name == "use_f").expect("use_f");
        let mask = caller
            .insts
            .iter()
            .find_map(|i| match i {
                Inst::Call { call, .. } => {
                    let CallOperands { fp_arg_mask, .. } = &**call;
                    Some(fp_arg_mask.clone())
                }
                _ => None,
            })
            .expect("the call to f");
        assert!(
            mask.has(1) && !mask.has(0) && !mask.has(2) && !mask.has(3),
            "{target:?}: the call places only d in the FP bank"
        );
    }
}

/// A loop's condition and step carry their own lines. The statement was
/// stamped where the parser finished it, after the body, so the test of a
/// `while` took the line of the statement after the loop, and a `for`
/// step or a `do` condition took the line of the body's last statement.
#[test]
fn loop_conditions_and_steps_take_their_own_lines() {
    use crate::badc_codegen::ir::{BinOp, Inst};
    use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
    const SRC: &str = "int w(int n) {\n\
        \x20 int i = 0, s = 0;\n\
        \x20 /* line 3 */\n\
        \x20 while (i < n) {\n\
        \x20   s += i;\n\
        \x20   i++;\n\
        \x20 }\n\
        \x20 s += 1;\n\
        \x20 return s;\n\
        }\n\
        int g(int n) {\n\
        \x20 int s = 0;\n\
        \x20 for (int i = 0;\n\
        \x20      i < n;\n\
        \x20      i += 3) {\n\
        \x20   s += i;\n\
        \x20 }\n\
        \x20 do {\n\
        \x20   s--;\n\
        \x20 } while (s > 100);\n\
        \x20 return s;\n\
        }\n\
        int main(void) { return w(1) + g(1); }\n";
    let program = super::compile_str_bare(SRC);
    let funcs = produce_ssa_funcs(&program, crate::Target::host(), false, true).expect("ssa");
    let lines_of = |name: &str, want: &dyn Fn(&Inst) -> bool| -> alloc::vec::Vec<u32> {
        let f = funcs.iter().find(|f| f.name == name).expect(name);
        (0..f.insts.len())
            .filter(|&v| want(&f.insts[v]))
            .map(|v| f.inst_src[v].line)
            .collect()
    };
    let is = |want: BinOp| move |i: &Inst| matches!(i, Inst::BinopI { op, .. } | Inst::Binop { op, .. } if *op == want);
    assert_eq!(lines_of("w", &is(BinOp::Lt)), [4], "while test");
    assert_eq!(lines_of("g", &is(BinOp::Lt)), [14], "for test");
    assert_eq!(lines_of("g", &is(BinOp::Gt)), [20], "do test");
    let step = |i: &Inst| {
        matches!(
            i,
            Inst::BinopI {
                op: BinOp::Add,
                rhs_imm: 3,
                ..
            }
        )
    };
    assert_eq!(lines_of("g", &step), [15], "for step");
}

/// A block-scope typedef binds its type within its block only (C99
/// 6.2.1p4): after the block the outer typedef's function type holds again,
/// its calling convention included.
#[test]
fn a_block_typedef_leaves_the_outer_convention_after_its_block() {
    use crate::badc_codegen::ir::Inst;
    use crate::badc_codegen::target::CallConv;
    let src = "typedef long long ll;\n\
               typedef ll (*T)(ll, ll);\n\
               void shadow(void) {\n\
                   { typedef ll (__attribute__((sysv_abi)) *T)(ll, ll); }\n\
               }\n\
               T g;\n\
               ll call(void) { return g(4, 3); }\n\
               int main(void) { return 0; }\n";
    let target = crate::Target::WindowsX64;
    let program = crate::Compiler::with_target(src.to_string(), target)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
        .expect("ssa");
    let call = funcs.iter().find(|f| f.name == "call").expect("call");
    let convs: alloc::vec::Vec<CallConv> = call
        .insts
        .iter()
        .filter(|i| matches!(i, Inst::CallIndirect { .. }))
        .filter_map(Inst::call_conv)
        .collect();
    assert_eq!(convs, [CallConv::Target]);
}

/// A member of an aggregate nested in a packed one, or of an element of a
/// packed one's array, is only as aligned as the packed aggregate: each such
/// load records the one-byte bound under `-mstrict-align`.
#[test]
fn a_member_reached_through_a_packed_aggregate_records_its_alignment() {
    use crate::badc_codegen::ir::{Inst, LoadKind};
    let src = "struct in { int a; short b; };\n\
               #pragma pack(push, 1)\n\
               struct out { char c; struct in i; struct in arr[2]; };\n\
               #pragma pack(pop)\n\
               struct out g;\n\
               struct out g2[1][2];\n\
               int f(int k) { return g.i.a + g.arr[1].a + g.i.b + g.arr[k].b + g2[0][k].i.a; }\n\
               int main(void) { return 0; }\n";
    let program = crate::Compiler::new(src.to_string())
        .compile()
        .expect("compile");
    let options = crate::badc_codegen::ssa::bodies::BodyOptions {
        target: crate::Target::host(),
        optimize: true,
        jump_tables: true,
        strict_align: true,
    };
    let funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs_with(&program, options).expect("ssa");
    let f = funcs.iter().find(|f| f.name == "f").expect("f");
    let aligns: Vec<u8> = (f.insts.iter())
        .filter_map(|i| match i {
            Inst::Load { kind, align, .. } if !matches!(kind, LoadKind::I8 | LoadKind::U8) => {
                Some(*align)
            }
            _ => None,
        })
        .collect();
    assert!(
        !aligns.is_empty() && aligns.iter().all(|&a| a == 1),
        "{aligns:?}"
    );
}

/// The callee-saved registers the `save_*` codes in `codes` name, x19-x28
/// as 19..=28 and d8-d15 as 108..=115 (Microsoft, "ARM64 exception
/// handling").
fn a64_codes_save(codes: &[u8]) -> alloc::vec::Vec<u8> {
    let mut regs = alloc::vec::Vec::new();
    let mut i = 0;
    while i < codes.len() {
        let b = codes[i];
        let w = (u16::from(b) << 8) | u16::from(*codes.get(i + 1).unwrap_or(&0));
        let save = match b {
            0x20..=0x3F => Some((19, true)),
            0xC8..=0xCF => Some((19 + ((w >> 6) & 15) as u8, true)),
            0xD0..=0xD3 => Some((19 + ((w >> 6) & 15) as u8, false)),
            0xD4..=0xD5 => Some((19 + ((w >> 5) & 15) as u8, false)),
            0xD8..=0xDB => Some((108 + ((w >> 6) & 7) as u8, true)),
            0xDC..=0xDD => Some((108 + ((w >> 6) & 7) as u8, false)),
            0xDE => Some((108 + ((w >> 5) & 7) as u8, false)),
            _ => None,
        };
        if let Some((r, pair)) = save {
            regs.push(r);
            if pair {
                regs.push(r + 1);
            }
        }
        i += match b {
            0xC0..=0xDF | 0xE2 => 2,
            0xE0 => 4,
            _ => 1,
        };
    }
    regs.sort_unstable();
    regs
}

/// The callee-saved registers `w` stores through sp, numbered as in
/// [`a64_codes_save`].
fn a64_callee_stores(w: u32) -> alloc::vec::Vec<u8> {
    let (rt, rn, rt2) = (w & 31, (w >> 5) & 31, (w >> 10) & 31);
    let pair = w & 0x3A40_0000 == 0x2800_0000;
    let single = w & 0x3B40_0000 == 0x3900_0000 || w & 0x3B60_0000 == 0x3800_0000;
    let simd = w & (1 << 26) != 0;
    let name = |r: u32| match (simd, r) {
        (false, 19..=28) => Some(r as u8),
        (true, 8..=15) => Some(100 + r as u8),
        _ => None,
    };
    let regs = match (rn, pair, single) {
        (31, true, _) => [name(rt), name(rt2)],
        (31, false, true) => [name(rt), None],
        _ => [None, None],
    };
    regs.into_iter().flatten().collect()
}

/// Windows on ARM64: the prolog stores every callee-saved register before
/// `add x29`, and its unwind codes name each one; a frame that folds keeps
/// the block at its bottom, a larger one directly below the frame record.
#[cfg(all(badc_aarch64, feature = "optimizer"))]
#[test]
fn win_arm64_unwind_codes_name_every_callee_save() {
    const SRC: &str = "long h(long); double g(double); void snk(char *);\n\
        long kept(long a, long b, double x, double y) {\n\
          long c = h(a); double z = g(x);\n\
          return c + a + b + (long)(x * y * z);\n\
        }\n\
        long wide(long a, long b, double x, double y) {\n\
          char buf[8192]; snk(buf);\n\
          long c = h(a); double z = g(x);\n\
          return c + a + b + buf[a & 7] + (long)(x * y * z);\n\
        }\n";
    let obj = relocatable_object(SRC, crate::Target::WindowsAarch64);
    for name in ["kept", "wide"] {
        let code = function_bytes(&obj, name);
        let words = function_words(&obj, name);
        let codes =
            crate::badc_backend::object::arm64_unwind::prologue_codes(&code, 0, code.len() as u32)
                .unwrap_or_else(|| panic!("`{name}`: no codes for {words:08x?}"));
        // `add x29, sp, #k` ends the prolog.
        let end = (words.iter())
            .position(|w| w & 0xFF80_001F == 0x9100_001D)
            .unwrap_or_else(|| panic!("`{name}`: no add x29 in {words:08x?}"));
        let mut stored: alloc::vec::Vec<u8> = words[..end]
            .iter()
            .flat_map(|&w| a64_callee_stores(w))
            .collect();
        stored.sort_unstable();
        assert!(stored.len() >= 4, "`{name}`: {words:08x?}");
        assert_eq!(a64_codes_save(&codes), stored, "`{name}`: {codes:02x?}");
        let late: alloc::vec::Vec<u8> = words[end..]
            .iter()
            .flat_map(|&w| a64_callee_stores(w))
            .collect();
        assert!(
            late.is_empty(),
            "`{name}` saves {late:?} after x29: {words:08x?}"
        );
    }
}

/// Each `.pdata` entry of a windows-arm64 image: its begin RVA, its length
/// in bytes and, for an `.xdata` record, its unwind codes.
#[cfg(feature = "linker")]
fn a64_pe_unwind_entries(pe: &[u8]) -> alloc::vec::Vec<(u32, u32, Option<alloc::vec::Vec<u8>>)> {
    let word = |at: usize| u32::from_le_bytes(pe[at..at + 4].try_into().unwrap());
    let hdr = word(0x3C) as usize;
    let opt = hdr + 24;
    let table = opt + usize::from(u16::from_le_bytes([pe[hdr + 20], pe[hdr + 21]]));
    let sections = usize::from(u16::from_le_bytes([pe[hdr + 6], pe[hdr + 7]]));
    let off = |rva: u32| {
        (0..sections).map(|i| table + 40 * i).find_map(|s| {
            let (va, raw) = (word(s + 12), word(s + 20));
            (va..va + word(s + 8).max(word(s + 16)))
                .contains(&rva)
                .then(|| (raw + rva - va) as usize)
        })
    };
    let (dir, size) = (word(opt + 112 + 24), word(opt + 112 + 28));
    let start = off(dir).expect("exception directory");
    (0..size as usize / 8)
        .map(|i| {
            let (begin, info) = (word(start + 8 * i), word(start + 8 * i + 4));
            if info & 3 != 0 {
                return (begin, 4 * ((info >> 2) & 0x7FF), None);
            }
            let at = off(info).expect("xdata");
            let h = word(at);
            let (words, epilogs, ext) = match (h >> 27, (h >> 22) & 31) {
                (0, 0) => (word(at + 4) >> 16 & 0xFF, word(at + 4) & 0xFFFF, 4),
                (w, e) => (w, if h >> 21 & 1 == 1 { 0 } else { e }, 0),
            };
            let codes = at + 4 + ext + 4 * epilogs as usize;
            let codes = pe[codes..codes + 4 * words as usize].to_vec();
            (begin, 4 * (h & 0x3_FFFF), Some(codes))
        })
        .collect()
}

/// Whether the unwind code opening `code` describes the instruction `w`
/// (Microsoft, "ARM64 exception handling").
#[cfg(feature = "linker")]
fn a64_code_describes(code: &[u8], w: u32) -> bool {
    let z = |b: u8| u32::from(b);
    match code[0] {
        0xE3 => matches!(w, 0xD503_245F | 0xD503_201F) || w & 0xFFC0_03E0 == 0xF900_03E0,
        // `paciasp`, or `pacibsp`, which the Windows targets sign with.
        0xFC => w == 0xD503_233F || w == 0xD503_237F,
        0xE1 => w == 0x9100_03FD,
        0xE2 => w == 0x9100_03FD | (8 * z(code[1])) << 10,
        0x81 => w == 0xA9BF_7BFD,
        b @ 0x40..=0x7F => w == 0xA900_7BFD | z(b & 0x3F) << 15,
        b @ 0x00..=0x1F => w == 0xD100_03FF | (16 * z(b)) << 10,
        0xC8..=0xDF => !a64_callee_stores(w).is_empty(),
        _ => false,
    }
}

/// Windows on ARM64 under `-mbranch-protection`: each function of a linked
/// image with a frame or a signed return address has its own `.xdata`
/// record, one code per prolog instruction from the entry, or from the
/// frame where the test of an early return precedes it. `bti c` takes `nop`
/// and `paciasp` `pac_sign_lr`, as the `.seh_nop` and `.seh_pac_sign_lr`
/// directives record them.
#[cfg(all(badc_aarch64, feature = "optimizer", feature = "assembler"))]
#[test]
fn win_arm64_hardened_entries_take_their_own_unwind_records() {
    use crate::{Hardening, NativeOptions, OutputKind, Target};
    const SRC: &str = "#include <stdarg.h>\n\
        __attribute__((noinline)) int g(int x) { return x * 3 + 1; }\n\
        __attribute__((noinline)) int f(int x) { int a = g(x), b = g(a); return a + b + g(b); }\n\
        __attribute__((noinline)) int e(int *p) { if (!p) return 0; return g(*p) + g(p[1]); }\n\
        __attribute__((noinline)) int sum(int n, ...) {\n\
          va_list ap; va_start(ap, n); int s = 0;\n\
          while (n--) s += va_arg(ap, int);\n\
          va_end(ap); return s;\n\
        }\n\
        int main(void) { int v[2] = {1, 2}; return f(1) + e(v) + sum(2, 3, 4) - 31; }\n";
    let target = Target::WindowsAarch64;
    let bti = Hardening {
        bti: true,
        ..Hardening::NONE
    };
    let standard = Hardening {
        pac_ret: true,
        ..bti
    };
    let leaf = Hardening {
        pac_ret_leaf: true,
        ..standard
    };
    for (label, hardening, optimize) in [
        ("bti", bti, false),
        ("bti", bti, true),
        ("standard", standard, false),
        ("standard", standard, true),
        ("pac-ret+leaf+bti", leaf, true),
    ] {
        let program = crate::Compiler::with_target(SRC.into(), target)
            .compile()
            .expect("front end");
        let opts = NativeOptions {
            hardening,
            optimize,
            ..NativeOptions::new()
        };
        let case = alloc::format!("{label} -O={optimize}");
        let obj = crate::emit_native_with_options(
            &program,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..opts.clone()
            },
        )
        .expect("object");
        let pe = super::link_executable_with_runtime(&program, target, opts).expect("link");
        let (text_rva, text) = pe_text_section(&pe).expect(".text");
        let entries = a64_pe_unwind_entries(&pe);
        // The program's object leads the image's text.
        let first = function_bytes(&obj, "g");
        let found = text.windows(first.len()).position(|w| w == first);
        let base =
            text_rva + found.expect("`g`") as u32 - elf_func_value(&obj, "g").unwrap() as u32;
        for name in ["g", "f", "e", "sum", "main"] {
            let words = function_words(&obj, name);
            let at = base + elf_func_value(&obj, name).unwrap() as u32;
            let span = at..at + 4 * words.len() as u32;
            let x29 = words.iter().position(|w| w & 0xFFC0_03FF == 0x9100_03FD);
            // `pacibsp`, the key the Windows targets sign with.
            let last = x29.or_else(|| words.iter().position(|&w| w == 0xD503_237F));
            let n = 4 * (last.unwrap_or(0) + 1);
            let image = &text[(at - text_rva) as usize..][..n];
            assert_eq!(image, &function_bytes(&obj, name)[..n], "{case}: `{name}`");
            let own: alloc::vec::Vec<_> = (entries.iter())
                .filter(|(b, _, c)| span.contains(b) && c.is_some())
                .collect();
            let Some(last) = last else {
                assert!(own.is_empty(), "{case}: `{name}` unsigned leaf: {own:x?}");
                continue;
            };
            assert_eq!(own.len(), 1, "{case}: `{name}` {words:08x?}: {entries:x?}");
            let (begin, len, codes) = own[0];
            let codes = codes.as_deref().unwrap();
            let s = ((begin - at) / 4) as usize;
            assert!(begin + len > at + 4 * last as u32, "{case}: `{name}`");
            // The codes, last first, from the end of the prolog.
            let mut prolog = alloc::vec::Vec::new();
            let mut i = 0;
            while i < codes.len() && codes[i] != 0xE4 {
                prolog.push(&codes[i..]);
                i += match codes[i] {
                    0xC0..=0xDF | 0xE2 => 2,
                    0xE0 => 4,
                    _ => 1,
                };
            }
            prolog.reverse();
            let want = last + 1 - s;
            assert_eq!(prolog.len(), want, "{case}: `{name}`: {codes:02x?}");
            for (k, code) in prolog.iter().enumerate() {
                assert!(
                    a64_code_describes(code, words[s + k]),
                    "{case}: `{name}` insn {} {:08x} takes {:02x}",
                    s + k,
                    words[s + k],
                    code[0]
                );
            }
        }
    }
}

/// A function holding `__builtin_va_arg_pack` or `__builtin_va_arg_pack_len`
/// lowered out of line is an error: one whose address is taken, and one not
/// `always_inline` at -O0. Inlined at every call, it is none.
#[cfg(feature = "optimizer")]
#[test]
fn an_argument_pack_left_out_of_line_is_an_error() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let decls = "int sum(int n, ...);
\
                 static inline __attribute__((always_inline)) int f(int n, ...) {
\
                     return sum(n, __builtin_va_arg_pack()) + __builtin_va_arg_pack_len();
\
                 }
\
                 int g(void) { return f(2, 3, 4); }
";
    let lower = |src: &str, target: Target, optimize: bool| {
        let program = Compiler::with_options(
            alloc::format!("{decls}{src}"),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(optimize),
        )
        .compile()
        .expect("compile");
        let mut opts = NativeOptions::new();
        opts.output_kind = OutputKind::Relocatable;
        if optimize {
            opts = opts.with_optimize();
        }
        crate::badc_codegen::lower_for(&program, target, opts)
    };
    for target in super::native_targets() {
        for optimize in [false, true] {
            let at = alloc::format!("{target:?} optimize={optimize}");
            lower("", target, optimize).expect(&at);
            let err = lower(
                "int (*p)(int, ...) = f;
",
                target,
                optimize,
            )
            .expect_err(&at)
            .to_string();
            assert!(
                err.contains("`__builtin_va_arg_pack()` in `f`, which is not inlined"),
                "{at}: {err}"
            );
        }
        let err = lower(
            "int h(int n, ...) { return __builtin_va_arg_pack_len(); }
\
                         int k(void) { return h(1, 2); }
",
            target,
            false,
        )
        .expect_err("a plain function stays out of line at -O0")
        .to_string();
        assert!(
            err.contains("`__builtin_va_arg_pack_len()` in `h`"),
            "{target:?}: {err}"
        );
    }
}

/// gcc's `error` and `warning` function attributes diagnose a call left in
/// the emitted code: one the optimizer folds away is not, one it keeps is,
/// and an error fails the lowering.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_call_left_to_an_error_or_warning_function_is_diagnosed() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let decls = "extern void bad(void) __attribute__((error(\"too small\")));\n\
                 extern void soft(void) __attribute__((__warning__(\"prefer checked\")));\n\
                 static inline void check(int n) { if (n > 8) bad(); }\n\
                 int f(void) { check(4); soft(); return 0; }\n";
    let lower = |src: &str, target: Target, optimize: bool| {
        let program = Compiler::with_options(
            alloc::format!("{decls}{src}"),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(optimize),
        )
        .compile()
        .expect("compile");
        let mut opts = NativeOptions::new();
        opts.output_kind = OutputKind::Relocatable;
        if optimize {
            opts = opts.with_optimize();
        }
        crate::badc_codegen::lower_for(&program, target, opts)
    };
    let error = "call to `bad` declared with attribute error: too small";
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::WindowsX64,
        Target::MacOSAarch64,
    ] {
        let build = lower("", target, true).expect("the folded call is no error");
        let texts: alloc::vec::Vec<&str> =
            build.diagnostics.iter().map(|d| d.text.as_str()).collect();
        assert!(
            texts
                .iter()
                .any(|t| t
                    .starts_with("call to `soft` declared with attribute warning: prefer checked")),
            "{target:?}: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t.contains("`bad`")),
            "{target:?}: {texts:?}"
        );
        let err = lower("", target, false)
            .expect_err("-O0 keeps the call")
            .to_string();
        assert!(err.contains(error), "{target:?}: {err}");
        let err = lower("int g(int n) { check(n); return n; }\n", target, true)
            .expect_err("a call -O keeps")
            .to_string();
        assert!(err.contains(error), "{target:?}: {err}");
    }
}

/// Code the inliner splices takes the call site's position, so a call it
/// leaves to an `error` function is reported at the inlined call.
#[cfg(feature = "optimizer")]
#[test]
fn a_call_spliced_from_an_inlined_body_is_reported_at_the_call_site() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    let src = "extern void bad(void) __attribute__((error(\"too many\")));\n\
               extern int sink(int);\n\
               static inline __attribute__((always_inline)) int pick(int n) {\n\
                   if (n > 8) bad();\n\
                   return n > 4 ? sink(n + 1) : sink(n);\n\
               }\n\
               static inline __attribute__((always_inline)) int one(int n) { bad(); return sink(n); }\n\
               int f(int a) {\n\
                   int x = sink(a);\n\
                   x += pick(a);\n\
                   return x + one(a);\n\
               }\n";
    for target in super::native_targets() {
        for optimize in [false, true] {
            let program = Compiler::with_options(
                src.into(),
                target,
                CompileOptions::default()
                    .with_no_entry_point(true)
                    .with_optimize(optimize),
            )
            .compile()
            .expect("compile");
            let mut opts = NativeOptions::new();
            opts.output_kind = OutputKind::Relocatable;
            if optimize {
                opts = opts.with_optimize();
            }
            let at = alloc::format!("{target:?} optimize={optimize}");
            let Err(crate::badc_codegen::error::C5Error::Compile(diags)) =
                crate::badc_codegen::lower_for(&program, target, opts)
            else {
                panic!("{at}: the calls to `bad` are kept");
            };
            let lines: alloc::vec::Vec<_> = (diags.iter())
                .filter(|d| d.text.ends_with("(in `f`)"))
                .map(|d| d.loc.as_ref().map(|l| l.line))
                .collect();
            assert_eq!(lines, [Some(10), Some(11)], "{at}: {diags:?}");
        }
    }
}

/// A function declared with `error` in a block, as a compile-time assertion
/// declares it, keeps the attribute past the block: its scope ends there
/// (C99 6.2.1p4), the function and its calls do not.
#[test]
fn a_block_scope_error_function_is_diagnosed_past_its_block() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    let target = super::test_elf_target();
    let src = "void f(int x) {\n\
               do { extern void assert_1(void) __attribute__((error(\"x is set\")));\n\
               if (x) assert_1(); } while (0);\n}\n";
    for optimize in [false, true] {
        let program = Compiler::with_options(
            src.to_string(),
            target,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(optimize),
        )
        .compile()
        .expect("compile");
        let mut opts = NativeOptions::new();
        opts.output_kind = OutputKind::Relocatable;
        let err = crate::badc_codegen::lower_for(&program, target, opts)
            .expect_err("the call stays")
            .to_string();
        assert!(
            err.contains("call to `assert_1` declared with attribute error: x is set"),
            "{err}"
        );
    }
}

/// A function holding an automatic object aligned above 16 is spliced: its
/// object joins the caller's over-aligned region at its own alignment, and
/// the caller's prologue realigns sp to it.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn a_callee_aligned_above_16_is_inlined() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let src = "typedef long long v4di __attribute__((vector_size(32)));\n\
               static inline __attribute__((always_inline)) v4di add(v4di a, v4di b) \
               { return a + b; }\n\
               void f(v4di *v) { v[0] = add(v[0], v[1]); }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::WindowsX64] {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true);
        let program = Compiler::with_options(src.into(), target, opts)
            .compile()
            .expect("compile");
        let mut native = NativeOptions::new().with_optimize();
        native.output_kind = OutputKind::Relocatable;
        let build = crate::badc_codegen::lower_for(&program, target, native).expect("lower");
        assert!(
            build.diagnostics.is_empty(),
            "{target:?}: {:?}",
            build.diagnostics
        );
    }
}

/// A call to a `warning` function reports at the call, not at the function
/// making it, and the diagnostic pragmas around the call govern the report.
#[test]
fn an_attribute_warning_reports_at_the_call() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    let target = super::test_elf_target();
    let src = "extern void old(void) __attribute__((warning(\"old\")));\n\
               void use(int a) {\n\
                   if (a)\n\
                       old();\n\
               }\n\
               void quiet(int a) {\n\
               #pragma GCC diagnostic push\n\
               #pragma GCC diagnostic ignored \"-Wattribute-warning\"\n\
                   if (a)\n\
                       old();\n\
               #pragma GCC diagnostic pop\n\
               }\n";
    let opts = CompileOptions::default().with_no_entry_point(true);
    let program = Compiler::with_options(src.into(), target, opts)
        .compile()
        .expect("compile");
    let mut native = NativeOptions::new();
    native.output_kind = OutputKind::Relocatable;
    let build = crate::badc_codegen::lower_for(&program, target, native).expect("lower");
    let lines: alloc::vec::Vec<u32> = (build.diagnostics.iter())
        .map(|d| d.loc.as_ref().map_or(0, |l| l.line))
        .collect();
    assert_eq!(lines, [4], "{:?}", build.diagnostics);
}

/// C17 6.5.1.1p3: the controlling expression of a generic selection and
/// the associations it does not select are not evaluated, and what a
/// bounds check staged for them goes with them. Each pointer slot of the
/// data is relocated once, and a selection alone leaves none: a slot of a
/// discarded operand's site stayed in the list, a second relocation of the
/// slot the evaluated operand's site then took, or one past the data.
#[test]
fn a_check_site_of_an_unevaluated_operand_leaves_no_relocation() {
    use crate::c5::compiler::CompileOptions;
    use crate::{Compiler, NativeOptions, OutputKind, emit_native_with_options};
    use crate::{Sanitize, SanitizerCheck};
    let target = super::test_elf_target();
    let sanitize = Sanitize {
        enabled: SanitizerCheck::Bounds.bit(),
        ..Sanitize::default()
    };
    let slots = |value: &str| {
        let src = format!(
            "struct n {{ unsigned int count[6]; int last; }};\n\
             unsigned f(struct n *p, int dir) {{ return {value}; }}\n"
        );
        let options = CompileOptions::default()
            .with_no_entry_point(true)
            .with_sanitize(sanitize);
        let program = Compiler::with_options(src, target, options)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = crate::badc_backend::linker::parse_native_elf(&bytes).expect("parse ET_REL");
        let mut slots: alloc::vec::Vec<u64> = obj.data_relocs.iter().map(|r| r.offset).collect();
        slots.sort_unstable();
        slots
    };
    // A site holds its file's name and a descriptor of each of two types.
    let x = "p->count[dir]";
    for (value, sites) in [
        (x.to_string(), 1),
        (
            format!("_Generic(({x}), unsigned int: 1, default: 2) + {x}"),
            1,
        ),
        (format!("_Generic(({x}), char: 1, default: ({x})) + {x}"), 2),
        (format!("_Generic(({x}), char: 1, default: 2)"), 0),
    ] {
        let slots = slots(&value);
        assert_eq!(slots.len(), 3 * sites, "{value}: {slots:?}");
        assert!(slots.windows(2).all(|w| w[0] != w[1]), "{value}: {slots:?}");
    }
}

/// Lowering `Intrinsic::BuiltinArg` under `-fno-builtin` must preserve the
/// floating-point register bank of its operand when `resolve_constant_p`
/// removes the wrapper rather than inserting an integer `Inst::Copy`.
#[cfg(all(badc_aarch64, badc_x86_64, feature = "optimizer"))]
#[test]
fn builtin_arg_forwarding_preserves_fp_register_bank() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
    let src = "float f(float x) { return 1.0f - __builtin_cosf(x * 1.5f); }\n\
               double g(double x) { return 1.0 - __builtin_cos(x + 1.0); }\n";
    let targets = [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ];
    for target in targets {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_no_builtin(true)
            .with_optimize(true);
        let program = Compiler::with_options(src.into(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?} compile: {e}"));
        let mut native = NativeOptions::new().with_optimize().with_verify_ssa();
        native.output_kind = OutputKind::Relocatable;
        let bytes = crate::emit_native_with_options(&program, target, native)
            .unwrap_or_else(|e| panic!("{target:?} emit: {e}"));
        assert!(!bytes.is_empty(), "{target:?} emitted empty object");
        if target == Target::LinuxX64 {
            // Ensure x86-64 emits no GP<->XMM movd/movq (0F 6E / 0F 7E)
            // round-trip for the forwarded floating-point argument.
            for name in ["f", "g"] {
                let insns = super::perf_codegen::x64_insns(&function_bytes(&bytes, name));
                assert!(
                    !insns.iter().any(|i| matches!(i.op, 0x0F6E | 0x0F7E)),
                    "unexpected GP<->XMM move in `{name}`: {insns:?}"
                );
            }
        }
    }
}

/// The macOS SDK declares `realpath` with `__DARWIN_EXTSN(realpath)`, which
/// names `_realpath$DARWIN_EXTSN`: the entry that allocates the result for a
/// null buffer.
#[test]
fn macos_realpath_binds_darwin_extsn_symbol() {
    use crate::{CompileOptions, Compiler, Target};
    for header in ["<stdlib.h>", "<unistd.h>"] {
        let src = format!(
            "#include {header}\n\
             char *f(const char *p) {{ return realpath(p, (char *)0); }}\n"
        );
        let opts = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src, Target::MacOSAarch64, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{header}: {e}"));
        let bound = program
            .dylibs
            .iter()
            .flat_map(|d| &d.bindings)
            .find(|b| b.local_name == "realpath")
            .map(|b| b.real_symbol.as_str());
        assert_eq!(bound, Some("_realpath$DARWIN_EXTSN"), "{header}");
    }
}

/// GCC's `crtbegin.o` supplies the hidden `__dso_handle` on ELF targets, the
/// token glibc's `libc_nonshared.a` passes to `__cxa_atexit`; badc's runtime
/// supplies it, in a member of its own, so a reference links.
#[cfg(feature = "inline-asm")]
#[test]
fn a_reference_to_dso_handle_links_on_linux() {
    use crate::{CompileOptions, Compiler, NativeOptions};
    let src = "extern void *__dso_handle;\n\
               int main(void) { return __dso_handle != &__dso_handle; }\n";
    for &target in [&crate::Target::MacOSAarch64]
        .into_iter()
        .chain(super::ELF_TARGETS)
    {
        let program = Compiler::with_options(src.into(), target, CompileOptions::default())
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        super::link_executable_with_runtime(&program, target, NativeOptions::default())
            .unwrap_or_else(|e| panic!("{target:?} link: {e}"));
    }
}

/// The `__dso_handle` member defines that one hidden name on Linux, and on
/// macOS for the interpreter, so pulling it adds nothing a C library archive
/// also defines, and nothing on the other targets.
#[test]
fn the_dso_handle_member_defines_only_the_hidden_token() {
    use crate::badc_codegen::program::SymVisibility;
    use crate::badc_codegen::symbol::Linkage;
    use crate::c5::token::Token;
    use crate::{CompileOptions, Compiler, Target};
    let (_, body) = crate::embedded_compiler_rt()
        .iter()
        .find(|&&(name, _)| name == "dso_handle.c")
        .expect("dso_handle.c is a runtime member");
    let interp = || {
        let mut opts = CompileOptions::default().with_no_entry_point(true);
        opts.defines.push(("__BADC_INTERP__".into(), "1".into()));
        opts
    };
    for (target, opts, defines) in [
        (Target::LinuxX64, CompileOptions::default(), true),
        (Target::LinuxAarch64, CompileOptions::default(), true),
        (Target::MacOSAarch64, CompileOptions::default(), false),
        (Target::MacOSAarch64, interp(), true),
        (Target::WindowsX64, interp(), false),
        (Target::WindowsAarch64, CompileOptions::default(), false),
    ] {
        let opts = opts.with_no_entry_point(true);
        let program = Compiler::with_options((*body).to_string(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let defined: alloc::vec::Vec<_> = (program.symbols.iter())
            .filter(|s| {
                (s.is_fun_entity() || s.class == Token::Glo as i64)
                    && s.defined_here
                    && s.linkage == Linkage::External
            })
            .collect();
        if defines {
            assert_eq!(defined.len(), 1, "{target:?}");
            assert_eq!(defined[0].link_name(), "__dso_handle");
            assert_eq!(defined[0].visibility, Some(SymVisibility::Hidden));
        } else {
            assert!(defined.is_empty(), "{target:?}");
        }
    }
}

/// The Windows SDK's <winhttp.h>, <fileapi.h> and <sal.h>, and the
/// `MEMORYSTATUSEX`, `CopyFile` and `MoveFile` declarations of <windows.h>,
/// bind their DLLs with the SDK's record sizes; the CRT's <io.h> has
/// `_findclose` and the `_A_*` attributes, and its <direct.h> the POSIX
/// directory names. Under `--msvc`, as with MSVC's headers, <stdlib.h>
/// includes <limits.h> and <io.h> leaves the directory calls to <direct.h>.
#[cfg(feature = "assembler")]
#[test]
fn windows_winhttp_fileapi_sal_and_memory_status_surfaces() {
    let winhttp_imports = [
        ("WinHttpCrackUrl", "WinHttpCrackUrl", "winhttp.dll"),
        ("WinHttpOpen", "WinHttpOpen", "winhttp.dll"),
        ("WinHttpSetOption", "WinHttpSetOption", "winhttp.dll"),
        ("WinHttpConnect", "WinHttpConnect", "winhttp.dll"),
        ("WinHttpOpenRequest", "WinHttpOpenRequest", "winhttp.dll"),
        ("WinHttpSendRequest", "WinHttpSendRequest", "winhttp.dll"),
        (
            "WinHttpReceiveResponse",
            "WinHttpReceiveResponse",
            "winhttp.dll",
        ),
        ("WinHttpQueryHeaders", "WinHttpQueryHeaders", "winhttp.dll"),
        ("WinHttpReadData", "WinHttpReadData", "winhttp.dll"),
        ("WinHttpCloseHandle", "WinHttpCloseHandle", "winhttp.dll"),
    ];
    let kernel_imports = [
        (
            "GlobalMemoryStatusEx",
            "GlobalMemoryStatusEx",
            "kernel32.dll",
        ),
        ("CopyFileW", "CopyFileW", "kernel32.dll"),
        ("MoveFileW", "MoveFileW", "kernel32.dll"),
    ];
    let layouts = "#include <windows.h>\n\
                   #include <winhttp.h>\n\
                   #include <fileapi.h>\n\
                   #include <sal.h>\n\
                   #include <io.h>\n\
                   #include <direct.h>\n\
                   _Static_assert(sizeof(MEMORYSTATUSEX) == 64, \"MEMORYSTATUSEX\");\n\
                   _Static_assert(sizeof(URL_COMPONENTS) == 104, \"URL_COMPONENTS\");\n\
                   _Static_assert(_A_SUBDIR == 0x10, \"_A_SUBDIR\");\n\
                   void fmt(_In_ _Printf_format_string_ const char *s, ...) { (void)s; }\n\
                   int main(void) {\n\
                       char buf[16];\n\
                       (void)getcwd(buf, 16);\n\
                       return _findclose(-1) == 0;\n\
                   }\n";
    for &target in super::PE_TARGETS {
        assert_windows_imports(target, "#include <winhttp.h>\n", &winhttp_imports);
        assert_windows_imports(target, "#include <fileapi.h>\n", &kernel_imports);
        assert_windows_unit_imports(
            target,
            layouts,
            &[("_getcwd", "msvcrt.dll"), ("_findclose", "msvcrt.dll")],
        );
        // Under --msvc, <stdlib.h> exposes <limits.h> (INT_MAX) and <io.h>
        // omits the directory calls (which live in <direct.h>), so a
        // 2-argument POSIX mkdir macro does not collide with <io.h>.
        let msvc_src = "#include <stdlib.h>\n\
                        #include <direct.h>\n\
                        #define mkdir(p, m) _mkdir(p)\n\
                        #include <io.h>\n\
                        _Static_assert(INT_MAX == 2147483647, \"INT_MAX\");\n\
                        int main(void) { return mkdir(\"x\", 0755) + _findclose(-1); }\n";
        let msvc_opts = crate::CompileOptions::default()
            .with_msvc(true)
            .with_no_entry_point(true);
        let prog = crate::Compiler::with_options(msvc_src.into(), target, msvc_opts)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?} msvc compile: {e}"));
        let mut native = crate::NativeOptions::new();
        native.output_kind = crate::OutputKind::Relocatable;
        let bytes = crate::emit_native_with_options(&prog, target, native)
            .unwrap_or_else(|e| panic!("{target:?} msvc emit: {e}"));
        assert!(!bytes.is_empty(), "{target:?}");
    }
}

/// Each line of the SSA dump that shows an instruction or a terminator names
/// the source line it came from, as the listing's lines do; the others none.
#[cfg(feature = "optimizer")]
#[test]
fn ssa_dump_lines_name_their_source_lines() {
    use crate::{CompileOptions, Compiler, NativeOptions, OutputKind};
    let target = super::test_elf_target();
    let src =
        "int f(int x)\n{\n  int y = x * 3;\n  if (y > 10)\n    return y + 1;\n  return y;\n}\n";
    let program = Compiler::with_options(
        src.to_string(),
        target,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    let mut opts = NativeOptions::new().with_optimize().with_dump_ssa();
    opts.output_kind = OutputKind::Relocatable;
    let e = crate::emit_native_reporting(program, target, opts, None).expect("emit");
    let lines: alloc::vec::Vec<&str> = e.ssa_dump.lines().collect();
    assert_eq!(lines.len(), e.ssa_lines.len());
    let line_of = |needle: &str| {
        let at = lines.iter().position(|l| l.contains(needle)).expect(needle);
        e.ssa_lines[at].map(|(_, line)| line)
    };
    assert_eq!(line_of("op=mul"), Some(3));
    assert_eq!(line_of("op=gt"), Some(4));
    assert_eq!(line_of("op=add"), Some(5));
    assert_eq!(line_of("terminator Return(v4)"), Some(6));
    assert_eq!(line_of("fn ent_pc="), None);
}

/// A call that copies a large structure takes as long to compile as any other: neither the
/// description of the argument nor the cells of the temporary grow with its elements.
#[test]
fn a_large_aggregate_does_not_list_its_fields() {
    use crate::badc_codegen::aggregate::host_abi_agg_desc;
    let target = crate::Target::LinuxX64;
    let src = "struct small { char a[200]; } few;\n\
               struct large { char a[1 << 30]; } many;\n\
               struct large made(void);\n\
               int take(struct large);\n\
               int main(void) { return take(made()); }\n";
    let program = super::compile_str_bare_for(src, target);
    let fields = |name: &str| {
        let symbol = program.symbols.iter().find(|s| s.name == name).unwrap();
        let desc = host_abi_agg_desc(&program.structs, target, symbol.type_).unwrap();
        desc.fields.len()
    };
    assert_eq!((fields("few"), fields("many")), (200, 0));
}

/// A constant of any size can be added to the integer value of an address, and
/// a copy or a fill can name any number of bytes. What no object reaches is
/// undefined only when it runs, so each access has to be translated.
#[cfg(feature = "optimizer")]
#[test]
fn an_access_that_no_object_reaches_is_translated() {
    use super::perf_codegen::object_at;
    const SRC: &str = "struct fields { long long a, b, c; };\n\
void *memcpy(void *, const void *, unsigned long long);\n\
void *memset(void *, int, unsigned long long);\n\
static long long ends(long long *p) { return p[0] + p[2]; }\n\
static void store(long long *p, long long v) { p[1] = p[2] = v; }\n\
static struct fields make(long long v) { struct fields f = {v, v + 1, v + 2}; return f; }\n\
long long far(int way, long long x) {\n\
    struct fields f = {x, x + 1, x + 2};\n\
    long long other[4] = {x, x, x, x};\n\
    unsigned long long p = (unsigned long long)&f;\n\
    switch (way) {\n\
    case 1: other[1] = ((long long *)(p + OFFSET))[7]; break;\n\
    case 2: *(struct fields *)(p - OFFSET) = make(x); break;\n\
    case 3: memcpy((void *)(p + OFFSET), other, 24); break;\n\
    case 4: memcpy(other, (void *)(p + OFFSET), sizeof other); break;\n\
    case 5: store((long long *)(p + OFFSET), x); break;\n\
    case 6: other[2] = ends((long long *)(p + OFFSET)); break;\n\
    }\n\
    return f.b + other[1] + other[2];\n\
}\n\
long long past(int way, long long x) {\n\
    long long f[4] = {x, x, x, x};\n\
    if (way) *(long long *)((unsigned long long)f + OFFSET) = x;\n\
    return f[2];\n\
}\n\
long long large(int way, long long x) {\n\
    long long f[4] = {x, x + 1, x + 2, x + 3}, other[4] = {x, x, x, x};\n\
    if (way == 1) memset(f, 0, OFFSET);\n\
    if (way == 2) memcpy(f + 1, other, OFFSET);\n\
    if (way == 3) memcpy(other + 1, f, OFFSET);\n\
    return f[1] + other[1] + other[2];\n\
}\n\
static long long third(long long x) { return (x - (long long)OFFSET) / 3; }\n\
long long value(long long x, long long y) { return third(x) + third(y); }\n";
    let offsets = [
        "0x7fffffffffffffffull",
        "0x7ffffffffffffffcull",
        "0x7ffffffffffffff0ull",
        "0x8000000000000000ull",
        "0x8000000000000010ull",
        "0xffffffffffffffe0ull",
        "0x1000000000000000ull",
        "0x0ffffffffffffff8ull",
        "0x10000000000ull",
        "0x7ffffff8ull",
    ];
    for offset in offsets {
        for target in [crate::Target::LinuxX64, crate::Target::LinuxAarch64] {
            object_at(&SRC.replace("OFFSET", offset), target, true);
        }
    }
}

/// The constants added to an address are summed modulo 2^64: an object whose
/// accesses are inside of it once they are summed needs no storage.
#[cfg(all(badc_x86_64, feature = "optimizer"))]
#[test]
fn constants_added_to_an_address_are_summed_modulo_2_64() {
    const SRC: &str = "long back(long x) {\n\
    long f[4] = {x, x + 1, x + 2, x + 3};\n\
    unsigned long p = (unsigned long)f + 0x7fffffffffffffffUL;\n\
    p += 0x7fffffffffffffffUL;\n\
    *(long *)(p + 10) = x + 7;\n\
    p -= 0x8000000000000000UL;\n\
    return *(long *)(p - 0x7ffffffffffffff6UL) - *(long *)(p - 0x7fffffffffffffeeUL);\n\
}\n";
    let insns = super::perf_codegen::x64_at(SRC, "back", true);
    // The stored `x + 7` less the element behind it, `x + 2`; `lea` has a
    // memory operand that it does not read.
    let mut accesses = insns.iter().filter(|i| i.op != 0x8D);
    assert!(accesses.all(|i| i.mem_base().is_none()), "{insns:x?}");
    assert!(insns.len() < 8, "{insns:x?}");
}
