//! Relocatable-link (`ld -r`) merge tests: parse ET_REL objects the
//! compiler emits, merge them with `link_relocatable`, and assert on
//! the round-tripped output (section extents, symbol resolution,
//! relocation rewriting, script handling).

use crate::badc_backend::object::elf_abi::{STB_GLOBAL, STB_LOCAL};

use crate::badc_backend::linker::relocatable::{
    EtGroup, EtRel, EtReloc, EtSection, EtSym, EtSymRef, RelinkOptions, glob_match,
    link_relocatable, parse_et_rel, parse_module_script,
};
use crate::{
    CompileOptions, Compiler, NativeOptions, OutputKind, Target, emit_native_with_options,
};

fn compile_bytes(src: &str, target: Target) -> Vec<u8> {
    let copts = CompileOptions {
        no_entry_point: true,
        ..Default::default()
    };
    let program = Compiler::with_options(src.to_string(), target, copts)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    emit_native_with_options(&program, target, opts).expect("emit")
}

fn compile_obj(src: &str, name: &str) -> EtRel {
    parse_et_rel(&compile_bytes(src, super::test_elf_target()), name).expect("parse")
}

#[test]
fn a_relocated_thread_local_slot_holds_zero_like_a_data_slot() {
    // The addend is in the relocation for `.rela.tdata` as for `.rela.data`,
    // and the slot either patches holds zero.
    let src = "int g[4]; _Thread_local int *x = &g[2]; int *y = &g[2];";
    for &target in super::ELF_TARGETS {
        let obj = parse_et_rel(&compile_bytes(src, target), "t.o").expect("parse");
        for name in [".tdata", ".data"] {
            let sec = obj.sections.iter().find(|s| s.name == name).expect(name);
            assert!(!sec.relocs.is_empty(), "{name} [{target:?}]: no relocation");
            for r in &sec.relocs {
                let at = r.offset as usize;
                assert_eq!(
                    &sec.bytes[at..at + 8],
                    &[0; 8],
                    "{name} [{target:?}] at {at}"
                );
            }
        }
    }
}

/// Each access must still reach its own variable after the initialized
/// slices join ahead of both zero-fill slices. The second unit also reads
/// the first unit's zero-filled variable through an external reference.
#[test]
fn thread_local_notes_follow_their_code_and_storage() {
    use crate::badc_backend::linker::object::{ElfTpoffTarget, NativeObject, parse_native_elf};

    // Each site, its variable and whether the access is by name. On ELF
    // the external access has only an initial-exec relocation.
    fn accesses(obj: &NativeObject) -> Vec<(u64, &str, bool)> {
        let local = |off| {
            let sym = obj.tls_symbols.iter().find(|s| s.1 == off).unwrap();
            sym.0.as_str()
        };
        let offsets = obj.elf_tpoff_fixups.iter().map(|(site, var)| match var {
            ElfTpoffTarget::Local(off) => (*site, local(*off), false),
            ElfTpoffTarget::Extern(name) => (*site, name.as_str(), true),
        });
        let tlvs = obj.macho_tlv_fixups.iter().map(|f| {
            let idx = f.descriptor_index;
            let site = f.offset as u64;
            match obj.macho_tlv_descriptor_syms.iter().find(|s| s.0 == idx) {
                Some((_, name)) => (site, name.as_str(), true),
                None => (site, local(obj.macho_tlv_descriptors[idx]), false),
            }
        });
        offsets.chain(tlvs).collect()
    }

    for target in super::native_targets() {
        let a = compile_bytes(
            "_Thread_local int a = 1; _Thread_local int az; int first(void) { return a + az; }",
            target,
        );
        let b = compile_bytes(
            "_Thread_local _Alignas(16) int b = 2; _Thread_local int bz;\n\
             extern _Thread_local int az; int second(void) { return b + bz + az; }",
            target,
        );
        let inputs = [
            parse_et_rel(&a, "a.o").unwrap(),
            parse_et_rel(&b, "b.o").unwrap(),
        ];
        let bytes = link_relocatable(&inputs, &RelinkOptions::default()).unwrap();
        let joined = parse_native_elf(&bytes).unwrap();
        let symbols = &joined.symbols;
        let value = |name: &str| symbols.iter().find(|s| s.name == name).unwrap().value;
        assert_eq!(joined.tls_align, 16, "{target:?}");
        assert_eq!(joined.tls_symbols.len(), 4);
        for (name, off, _) in &joined.tls_symbols {
            assert_eq!(*off, value(name), "{target:?}: {name}");
        }
        let a = parse_native_elf(&a).unwrap();
        let b = parse_native_elf(&b).unwrap();
        let base = value("second");
        let mut want = accesses(&a);
        for (at, name, external) in accesses(&b) {
            want.push((base + at, name, external));
        }
        assert!(want.len() >= 4, "{target:?}");
        assert_eq!(accesses(&joined), want, "{target:?}");
        let mut indices = a.tls_index_fixups;
        indices.extend(b.tls_index_fixups.iter().map(|at| base as usize + at));
        assert_eq!(joined.tls_index_fixups, indices, "{target:?}");
    }
}

#[test]
fn owned_and_borrowed_emit_agree() {
    // The owning entry hands the program to the data compaction, which
    // rewrites it in place; the borrowing one copies it first. Both must
    // emit the same image, including for a unit whose `.data` the
    // compaction prunes (the unused string below).
    let src = "static const char unused[] = \"drop me\";\n\
               const char kept[] = \"keep me\";\n\
               const char *pick(void) { return kept; }\n";
    let copts = CompileOptions {
        no_entry_point: true,
        ..Default::default()
    };
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(src.to_string(), target, copts.clone())
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let borrowed = emit_native_with_options(&program, target, opts.clone()).expect("emit");
        let owned = crate::emit_native_with_options_owned(program, target, opts).expect("emit");
        assert_eq!(borrowed, owned, "{target:?}");
    }
}

fn compile_obj_aarch64(src: &str, name: &str) -> EtRel {
    parse_et_rel(&compile_bytes(src, Target::LinuxAarch64), name).expect("parse")
}

#[cfg(feature = "debuginfo")]
fn compile_obj_with_debug_info(src: &str, name: &str) -> EtRel {
    let copts = CompileOptions {
        no_entry_point: true,
        ..Default::default()
    };
    let program = Compiler::with_options(src.to_string(), super::test_elf_target(), copts)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        debug_info: true,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, super::test_elf_target(), opts).expect("emit");
    parse_et_rel(&bytes, name).expect("parse")
}

fn merge(objs: &[EtRel], opts: &RelinkOptions) -> EtRel {
    let bytes = link_relocatable(objs, opts).expect("merge");
    parse_et_rel(&bytes, "merged").expect("round-trip parse")
}

/// `-z muldefs` in a relocatable link: the first of two definitions
/// stands, where without it the link fails.
#[test]
fn muldefs_keeps_the_first_definition_in_a_relocatable_link() {
    let a = compile_obj("int f(void) { return 1; }\n", "a.o");
    let b = compile_obj("int f(void) { return 2; }\n", "b.o");
    let pair = [a, b];
    let err = link_relocatable(&pair, &RelinkOptions::default()).expect_err("two definitions");
    assert!(
        format!("{err}").contains("multiple definition of `f'"),
        "{err}"
    );
    let merged = merge(
        &pair,
        &RelinkOptions {
            allow_multiple_definition: true,
            ..Default::default()
        },
    );
    let defs: Vec<_> = merged.symbols.iter().filter(|s| s.name == "f").collect();
    assert_eq!(defs.len(), 1, "one global f");
    assert_eq!(defs[0].value, 0, "a.o's body opens the merged .text");
}

#[test]
fn merges_sections_symbols_and_relocs() {
    let a = compile_obj(
        "extern int shared_counter;\n\
         int bump(int n) { return shared_counter + n; }\n",
        "a.o",
    );
    let b = compile_obj(
        "int shared_counter = 7;\n\
         int bump(int n);\n\
         int twice(int n) { return bump(n) + bump(n); }\n",
        "b.o",
    );
    let merged = merge(&[a.clone(), b.clone()], &RelinkOptions::default());

    // Same-name sections concatenate: merged .text spans both inputs.
    let text_in = |o: &EtRel| {
        o.sections
            .iter()
            .find(|s| s.name == ".text")
            .expect("input .text")
            .size()
    };
    let text_out = merged
        .sections
        .iter()
        .find(|s| s.name == ".text")
        .expect("merged .text");
    assert!(text_out.size() >= text_in(&a) + text_in(&b));

    // Undef + def resolves without leaving a duplicate entry.
    let counters: Vec<_> = merged
        .symbols
        .iter()
        .filter(|s| s.name == "shared_counter")
        .collect();
    assert_eq!(counters.len(), 1);
    assert!(matches!(counters[0].sec, EtSymRef::Section(_)));
    let bumps: Vec<_> = merged.symbols.iter().filter(|s| s.name == "bump").collect();
    assert_eq!(bumps.len(), 1);
    assert!(matches!(bumps[0].sec, EtSymRef::Section(_)));

    // Every relocation survives (none resolved) and lands inside the
    // merged section with a valid symbol index.
    let in_relocs: usize = [&a, &b]
        .iter()
        .flat_map(|o| o.sections.iter())
        .map(|s| s.relocs.len())
        .sum();
    let out_relocs: usize = merged.sections.iter().map(|s| s.relocs.len()).sum();
    assert_eq!(in_relocs, out_relocs);
    for s in &merged.sections {
        for r in &s.relocs {
            assert!(r.offset < s.size().max(1), "reloc offset inside section");
            assert!((r.sym as usize) < merged.symbols.len());
        }
    }

    // b.o's `twice` calls `bump`; after the merge the reloc must
    // reference the merged `bump` entry.
    let bump_idx = merged
        .symbols
        .iter()
        .position(|s| s.name == "bump")
        .unwrap() as u32;
    let text = merged.sections.iter().find(|s| s.name == ".text").unwrap();
    assert!(
        text.relocs.iter().any(|r| r.sym == bump_idx),
        "call reloc re-indexed to the merged symbol"
    );
}

#[test]
fn undefined_globals_stay_undefined() {
    let a = compile_obj(
        "int helper(int);\n\
         int entry(int n) { return helper(n); }\n",
        "a.o",
    );
    let merged = merge(&[a], &RelinkOptions::default());
    let helper = merged
        .symbols
        .iter()
        .find(|s| s.name == "helper")
        .expect("undef kept");
    assert_eq!(helper.sec, EtSymRef::Undef);
}

#[test]
fn asm_label_renames_every_emitted_symbol() {
    // A GNU asm-label is the assembler name of the entity: definitions,
    // undefined references and the relocations against them all carry it,
    // and the identifier reaches the object nowhere.
    use crate::badc_backend::object::elf_abi::{STB_LOCAL, STB_WEAK, STV_HIDDEN};
    let a = compile_obj(
        "int fn(void) __asm__(\"real_fn\");\n\
         int fn(void) { return 1; }\n\
         static int stat_fn(void) __asm__(\"real_stat\");\n\
         static int stat_fn(void) { return 2; }\n\
         int weak_fn(void) __asm__(\"real_weak\") __attribute__((weak));\n\
         int weak_fn(void) { return 3; }\n\
         int hid_fn(void) __asm__(\"real_hid\") __attribute__((visibility(\"hidden\")));\n\
         int hid_fn(void) { return 4; }\n\
         int sect_fn(void) __asm__(\"real_sect\") __attribute__((section(\".text.r\")));\n\
         int sect_fn(void) { return 6; }\n\
         int blk(void) { static int q __asm__(\"real_blk_q\") = 7; return q; }\n\
         int obj __asm__(\"real_obj\") = 5;\n\
         extern int ext_fn(void) __asm__(\"real_ext\");\n\
         extern int ext_obj __asm__(\"real_ext_obj\");\n\
         int *p __asm__(\"real_p\") = &ext_obj;\n\
         int use(void) { return fn() + stat_fn() + weak_fn() + hid_fn() + obj + ext_fn(); }\n",
        "a.o",
    );
    let sym = |n: &str| {
        a.symbols
            .iter()
            .find(|s| s.name == n)
            .unwrap_or_else(|| panic!("`{n}` missing from the symbol table"))
    };
    for name in [
        "real_fn",
        "real_stat",
        "real_weak",
        "real_hid",
        "real_obj",
        "real_ext",
        "real_ext_obj",
        "real_p",
        "real_sect",
        "real_blk_q",
    ] {
        sym(name);
    }
    // The identifier names nothing in the object.
    for ident in [
        "fn", "stat_fn", "weak_fn", "hid_fn", "obj", "ext_fn", "ext_obj", "p", "sect_fn", "q",
        "q.0",
    ] {
        assert!(
            !a.symbols.iter().any(|s| s.name == ident),
            "identifier `{ident}` must not reach the object"
        );
    }
    // The rename composes with, rather than replaces, the linkage and
    // visibility the declaration asked for.
    assert_eq!(sym("real_stat").binding, STB_LOCAL);
    assert_eq!(sym("real_weak").binding, STB_WEAK);
    assert_eq!(sym("real_hid").other & 0x3, STV_HIDDEN);
    assert!(matches!(sym("real_ext").sec, EtSymRef::Undef));
    // `section` places the renamed definition, and a block-scope static's
    // record takes the label outright instead of the `name.N` form.
    let sect = match sym("real_sect").sec {
        EtSymRef::Section(i) => a.sections[i].name.as_str(),
        _ => panic!("`real_sect` is not section-relative"),
    };
    assert_eq!(sect, ".text.r");
    assert_eq!(sym("real_blk_q").binding, STB_LOCAL);
    assert!(matches!(sym("real_ext_obj").sec, EtSymRef::Undef));
    // Every relocation resolves through the renamed symbol.
    let named: alloc::vec::Vec<&str> = a
        .sections
        .iter()
        .flat_map(|sec| sec.relocs.iter())
        .map(|r| a.symbols[r.sym as usize].name.as_str())
        .collect();
    assert!(named.contains(&"real_ext"), "call reloc names the label");
    assert!(
        named.contains(&"real_ext_obj"),
        "data reloc names the label"
    );
}

#[test]
fn an_internal_linkage_data_alias_names_its_target() {
    // `static T a __attribute__((alias("t")))` is an additional local name
    // for `t`'s storage: the alias symbol takes `t`'s section, value and
    // size.
    use crate::badc_backend::object::elf_abi::{STB_GLOBAL, STB_LOCAL, STT_OBJECT};
    let a = compile_obj(
        "struct id { unsigned v, d, cls; };\n\
         static const struct id tbl[] = { { 1, 2, 3 }, { 0, 0, 0 } };\n\
         int glob[3] = { 4, 5, 6 };\n\
         static typeof(tbl) tbl_alias __attribute__((used, alias(\"tbl\")));\n\
         static int glob_alias[3] __attribute__((used, alias(\"glob\")));\n\
         extern const struct id tbl_ext[] __attribute__((alias(\"tbl\")));\n\
         extern int glob_first __attribute__((alias(\"glob\")));\n\
         const struct id *anchor(void) { return tbl; }\n",
        "a.o",
    );
    let sym = |n: &str| {
        a.symbols
            .iter()
            .find(|s| s.name == n)
            .unwrap_or_else(|| panic!("`{n}` missing from the symbol table"))
    };
    for (alias, target, binding) in [
        ("tbl_alias", "tbl", STB_LOCAL),
        ("glob_alias", "glob", STB_LOCAL),
        ("tbl_ext", "tbl", STB_GLOBAL),
        // Declared `int`, the symbol still spans `glob`.
        ("glob_first", "glob", STB_GLOBAL),
    ] {
        let (al, tg) = (sym(alias), sym(target));
        assert_eq!(al.binding, binding, "{alias} binding");
        assert_eq!(al.kind, STT_OBJECT, "{alias} type");
        assert_eq!(al.value, tg.value, "{alias} value");
        assert_eq!(al.size, tg.size, "{alias} size");
        assert!(
            matches!((al.sec, tg.sec), (EtSymRef::Section(i), EtSymRef::Section(j)) if i == j),
            "{alias} must sit in {target}'s section"
        );
    }
}

#[test]
fn a_thread_local_aggregate_initializer_fills_the_thread_local_template() {
    // C11 6.7.9: the image of an initialized thread-local array or struct
    // is the `.tdata` template, with its address constants relocated there;
    // `.data` keeps only the objects of static storage duration.
    let a = compile_obj(
        "int g[2] = { 7, 8 };\n\
         _Thread_local int ta[3] = { 1, 2, 3 };\n\
         _Thread_local struct { int x; int *p; } ts = { 5, &g[1] };\n\
         int *use(void) { static _Thread_local int b[2] = { 9, 10 }; return b; }\n",
        "a.o",
    );
    let sec = |n: &str| {
        a.sections
            .iter()
            .find(|s| s.name == n)
            .unwrap_or_else(|| panic!("`{n}` missing"))
    };
    let tdata = sec(".tdata");
    let words: Vec<u32> = tdata
        .bytes
        .chunks(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    assert_eq!(&words[..3], &[1, 2, 3], "ta");
    assert_eq!(words[4], 5, "ts.x");
    assert_eq!(&words[8..10], &[9, 10], "the block-scope array");
    assert_eq!(tdata.relocs.len(), 1, "ts.p");
    assert_eq!(tdata.relocs[0].offset, 24);
    // The NULL guard, padding to `g`'s boundary, and `g`.
    assert_eq!(
        sec(".data").bytes.len(),
        4 + 8,
        "the null guard and g alone"
    );
}

#[test]
fn a_tentative_definition_takes_the_storage_of_its_completed_type() {
    // C99 6.9.2p2: an object declared while its type was incomplete is
    // defined with the type the unit ends with. Its symbol spans that type
    // on its boundary without overlapping the objects declared around it,
    // in `.bss` and in the thread-local image alike, and an alias bound
    // before the object moved names the moved storage.
    let a = compile_obj(
        "struct S v;\n\
         extern struct S av __attribute__((alias(\"v\")));\n\
         int w;\n\
         _Thread_local struct S tv;\n\
         extern _Thread_local struct S tav __attribute__((alias(\"tv\")));\n\
         _Thread_local int tw;\n\
         char c;\n\
         struct A over;\n\
         char d;\n\
         int xs[];\n\
         extern int xa __attribute__((alias(\"xs\")));\n\
         struct S { long a, b, c; };\n\
         struct A { _Alignas(32) long x; };\n\
         int xs[3] = { 1, 2, 3 };\n\
         struct S *anchor(void) { return &v; }\n",
        "a.o",
    );
    let sym = |n: &str| {
        a.symbols
            .iter()
            .find(|s| s.name == n)
            .unwrap_or_else(|| panic!("`{n}` missing from the symbol table"))
    };
    let same_section = |x: &EtSym, y: &EtSym| matches!((x.sec, y.sec), (EtSymRef::Section(i), EtSymRef::Section(j)) if i == j);
    for (obj, size, other) in [
        ("v", 24, "w"),
        ("tv", 24, "tw"),
        ("over", 32, "c"),
        ("over", 32, "d"),
    ] {
        let (o, n) = (sym(obj), sym(other));
        assert_eq!(o.size, size, "{obj} size");
        assert!(
            !same_section(o, n) || o.value + o.size <= n.value || n.value + n.size <= o.value,
            "{obj} at {:#x}+{} overlaps {other} at {:#x}+{}",
            o.value,
            o.size,
            n.value,
            n.size
        );
    }
    assert_eq!(
        sym("over").value % 32,
        0,
        "over is placed on its type's boundary"
    );
    for (alias, target) in [("av", "v"), ("tav", "tv"), ("xa", "xs")] {
        let (al, tg) = (sym(alias), sym(target));
        assert_eq!(al.value, tg.value, "{alias} value");
        assert!(
            same_section(al, tg),
            "{alias} must sit in {target}'s section"
        );
    }
}

#[test]
fn a_zero_length_object_ends_the_objects_of_its_own_section() {
    // A GNU zero-length array is an object of size zero. It sits in the
    // section its type and initializer give it, after the objects defined
    // there before it -- not at the start of the next section's first
    // object.
    let src = "const long ro_a[2] = {1, 2};\n\
               const long ro_z[0] = {};\n\
               long rw_a[2] = {3, 4};\n\
               long rw_z[0] = {};\n\
               long bss_a[2];\n\
               long *f(void) { return bss_a; }\n";
    for &target in super::ELF_TARGETS {
        let a = parse_et_rel(&compile_bytes(src, target), "z.o").expect("parse");
        let sym = |n: &str| a.symbols.iter().find(|s| s.name == n).expect(n);
        let section = |n: &str| match sym(n).sec {
            EtSymRef::Section(i) => a.sections[i].name.as_str(),
            _ => panic!("{n} is not defined in a section"),
        };
        assert_eq!(section("ro_z"), ".rodata", "{target:?}");
        assert_eq!(sym("ro_z").value, sym("ro_a").value + 16, "{target:?}");
        assert_eq!(section("rw_z"), ".bss", "{target:?}");
        assert_ne!(sym("rw_z").value, sym("bss_a").value, "{target:?}");
    }
}

#[test]
fn an_object_initialized_to_zero_stays_in_data_under_no_zero_initialized_in_bss() {
    // gcc `-fno-zero-initialized-in-bss`: an object whose initializer is
    // all zeros goes to `.data`, one with no initializer to `.bss`, a
    // block-scope `static` alike.
    let src = "int a;\nint b = 0;\nstatic int c = 0;\nstatic int d;\nint e[4] = {0};\n\
               int *f(void) { static int h = 0; static int k; c++; d++; h++; k++; return &h; }\n";
    for &target in super::ELF_TARGETS {
        let program = Compiler::with_options(
            src.to_string(),
            target,
            CompileOptions {
                no_entry_point: true,
                ..Default::default()
            },
        )
        .compile()
        .expect("compile");
        let sections = |zero_init_in_bss: bool| {
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                zero_init_in_bss,
                ..Default::default()
            };
            let bytes = emit_native_with_options(&program, target, opts).expect("emit");
            let o = parse_et_rel(&bytes, "z.o").expect("parse");
            ["a", "b", "c", "d", "e", "h.0", "k.1"].map(|n| {
                match o.symbols.iter().find(|s| s.name == n).expect(n).sec {
                    EtSymRef::Section(i) => o.sections[i].name.clone(),
                    _ => panic!("{n} is not defined in a section"),
                }
            })
        };
        assert_eq!(sections(true), [".bss"; 7], "{target:?}");
        assert_eq!(
            sections(false),
            [".bss", ".data", ".data", ".bss", ".data", ".data", ".bss"],
            "{target:?}"
        );
    }
}

#[test]
fn a_unit_without_functions_places_its_objects_as_any_unit_does() {
    // Each object takes the section its constness, initializer and
    // relocated slots give it whether or not the unit defines a function:
    // a zero-filled one is `.bss`, the slot a copy relocation fills.
    let objs = "const int k = 5;\nint x;\nlong y[4];\nint i = 3;\nint *const p = &x;\n";
    let with_fn = alloc::format!("{objs}int f(void) {{ return 0; }}\n");
    for &target in super::ELF_TARGETS {
        let sections = |src: &str| {
            let a = parse_et_rel(&compile_bytes(src, target), "o.o").expect("parse");
            ["k", "x", "y", "i", "p"].map(|n| {
                match a.symbols.iter().find(|s| s.name == n).expect(n).sec {
                    EtSymRef::Section(i) => a.sections[i].name.clone(),
                    _ => panic!("{n} is not defined in a section"),
                }
            })
        };
        let alone = sections(objs);
        assert_eq!(
            alone[..4],
            [".rodata", ".bss", ".bss", ".data"],
            "{target:?}"
        );
        assert_eq!(alone, sections(&with_fn), "{target:?}");
    }
}

/// gcc `-fno-plt`: a call to a function the link resolves loads the callee
/// from its GOT entry, on x86-64 ELF always and on aarch64 under `-fPIC`; a
/// hidden callee and a `static` one stay direct, and so does every call
/// without the option, at -O0 and -O.
#[test]
fn no_plt_calls_load_the_callee_from_its_got_entry() {
    use crate::badc_codegen::elf_reloc_types::*;
    let src = "extern void g(int);\n\
               __attribute__((visibility(\"hidden\"))) extern void h(void);\n\
               static void s(void) {}\n\
               void f(void) { g(1); h(); s(); }\n";
    let relocs = |target: Target, no_plt: bool, pic: bool, optimize: bool| {
        let copts = CompileOptions {
            no_entry_point: true,
            ..Default::default()
        };
        let program = Compiler::with_options(src.to_string(), target, copts)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            no_plt,
            pic,
            optimize,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_et_rel(&bytes, "n.o").expect("parse");
        let text = obj
            .sections
            .iter()
            .find(|s| s.name == ".text")
            .expect(".text");
        let mut out: Vec<(String, u32)> = (text.relocs.iter())
            .map(|r| (obj.symbols[r.sym as usize].name.clone(), r.rtype))
            .collect();
        out.sort();
        out
    };
    let calls = |r: &[(String, u32)], name: &str| -> Vec<u32> {
        r.iter()
            .filter(|(n, _)| n == name)
            .map(|(_, t)| *t)
            .collect()
    };
    for &optimize in super::optimization_levels() {
        if cfg!(badc_x86_64) {
            let x64 = relocs(Target::LinuxX64, true, false, optimize);
            assert_eq!(calls(&x64, "g"), [R_X86_64_REX_GOTPCRELX], "{x64:?}");
            assert_eq!(calls(&x64, "h"), [R_X86_64_PLT32], "{x64:?}");
            assert!(calls(&x64, "s").is_empty(), "{x64:?}");
            let x64 = relocs(Target::LinuxX64, false, false, optimize);
            assert_eq!(calls(&x64, "g"), [R_X86_64_PLT32], "{x64:?}");
        }
        if cfg!(badc_aarch64) {
            let a64 = relocs(Target::LinuxAarch64, true, true, optimize);
            assert_eq!(
                calls(&a64, "g"),
                [R_AARCH64_ADR_GOT_PAGE, R_AARCH64_LD64_GOT_LO12_NC],
                "{a64:?}"
            );
            let direct = |r: &[(String, u32)], name: &str| {
                let t = calls(r, name);
                !t.is_empty()
                    && t.iter()
                        .all(|t| matches!(*t, R_AARCH64_CALL26 | R_AARCH64_JUMP26))
            };
            assert!(direct(&a64, "h"), "{a64:?}");
            let a64 = relocs(Target::LinuxAarch64, true, false, optimize);
            assert!(direct(&a64, "g"), "{a64:?}");
        }
    }
}

#[test]
#[cfg(badc_x86_64)]
fn a_pic_unit_names_its_interposable_definitions() {
    // System V gABI, symbol visibility: `-fPIC` code reaches the functions
    // and objects of default visibility it defines through their symbols,
    // so the link decides whether another component preempts them -- a
    // call by PLT relocation, an address and a read through the GOT, an
    // initializer against the symbol. A weak definition is one of them: a
    // PC-relative address of it is refused in a shared object by GNU ld and
    // lld, and bound to this copy by a linker that accepts it. A `static`
    // and a hidden definition stay direct.
    let src = "int g = 1;\nint *pg = &g;\nint f(void) { return 1; }\nint (*pf)(void) = f;\n\
               static int s(void) { return 3; }\n\
               __attribute__((visibility(\"hidden\"))) int h(void) { return 4; }\n\
               __attribute__((weak)) int w(void) { return 5; }\n\
               int use(void) { return f() + s() + h() + g + (pf == f) + (pf == w); }\n";
    let copts = CompileOptions {
        no_entry_point: true,
        ..Default::default()
    };
    let program = Compiler::with_options(src.to_string(), Target::LinuxX64, copts)
        .compile()
        .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        pic: true,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let obj = parse_et_rel(&bytes, "p.o").expect("parse");
    let name_of = |r: &EtReloc| obj.symbols[r.sym as usize].name.clone();
    let section = |n: &str| obj.sections.iter().find(|s| s.name == n).expect(n);
    let text: Vec<(String, u32)> = (section(".text").relocs.iter())
        .map(|r| (name_of(r), r.rtype))
        .collect();
    // R_X86_64_PLT32 (4) and R_X86_64_REX_GOTPCRELX (42).
    for want in [("f", 4), ("f", 42), ("g", 42), ("w", 42)] {
        assert!(
            text.iter().any(|(n, t)| (n.as_str(), *t) == want),
            "{want:?}: {text:?}"
        );
    }
    assert!(!text.iter().any(|(n, _)| n == "s" || n == "h"), "{text:?}");
    assert!(!text.iter().any(|(n, t)| n == "w" && *t == 2), "{text:?}");
    let data: Vec<String> = section(".data").relocs.iter().map(name_of).collect();
    assert!(
        data.contains(&"g".to_string()) && data.contains(&"f".to_string()),
        "{data:?}"
    );
}

#[test]
fn a_c23_attribute_takes_the_operands_its_gnu_spelling_does() {
    // C23 6.7.13.2: `[[gnu::name(...)]]` is the GNU attribute `name`, with
    // its operands. `section`, `visibility` and `alias` were dropped in the
    // `[[ ]]` spelling: the object went to `.data`, default visibility, and
    // the alias was never defined.
    let body = |a: &dyn Fn(&str) -> String| {
        alloc::format!(
            "{} int v = 1;\n{} int w = 2;\n{} extern int al;\n{} static int t;\n\
             int *use(void) {{ return &t; }}\n",
            a("section(\".mysec\")"),
            a("visibility(\"hidden\")"),
            a("alias(\"v\")"),
            a("aligned(64)"),
        )
    };
    let gnu = body(&|x| alloc::format!("__attribute__(({x}))"));
    let c23 = body(&|x| alloc::format!("[[gnu::{x}]]"));
    for &target in super::ELF_TARGETS {
        let want = compile_bytes(&gnu, target);
        assert!(want.windows(6).any(|w| w == b".mysec"), "{target:?}");
        assert!(compile_bytes(&c23, target) == want, "{target:?}");
    }
}

#[test]
fn a_block_scope_extern_thread_local_is_referenced_as_one() {
    // C11 6.7.1p3: `_Thread_local` belongs to the object a block-scope
    // `extern` declaration names, which another unit defines. Its access
    // takes the thread-local relocations a file-scope declaration gives,
    // against an undefined `STT_TLS` symbol -- not data relocations, nor
    // a local-exec offset into this unit's empty block.
    let src = "long get(void) { extern __thread long tv; return tv; }\n";
    for &target in super::ELF_TARGETS {
        let a = parse_et_rel(&compile_bytes(src, target), "a.o").expect("parse");
        let tv = a.symbols.iter().position(|s| s.name == "tv").expect("tv");
        assert_eq!(a.symbols[tv].kind, 6, "{target:?}: STT_TLS");
        let text = a
            .sections
            .iter()
            .find(|s| s.name == ".text")
            .expect(".text");
        let types: Vec<u32> = (text.relocs.iter())
            .filter(|r| r.sym as usize == tv)
            .map(|r| r.rtype)
            .collect();
        // R_X86_64_GOTTPOFF; R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21 and _LD64_GOTTPREL_LO12_NC.
        let want: &[u32] = match target {
            Target::LinuxX64 => &[22],
            _ => &[541, 542],
        };
        assert_eq!(types, want, "{target:?}");
    }
}

#[test]
fn a_called_function_whose_address_is_taken_has_one_undefined_entry() {
    // The call and the address-of reach one undefined symbol; the symbol
    // table holds no second entry of the name.
    let src = "int f(void);\nint g(void) { return f ? f() : 7; }\n";
    for &target in super::ELF_TARGETS {
        let a = parse_et_rel(&compile_bytes(src, target), "f.o").expect("parse");
        let f: Vec<usize> = (0..a.symbols.len())
            .filter(|&i| a.symbols[i].name == "f")
            .collect();
        assert_eq!(f.len(), 1, "{target:?}");
        let text = a
            .sections
            .iter()
            .find(|s| s.name == ".text")
            .expect(".text");
        let refs = text
            .relocs
            .iter()
            .filter(|r| r.sym as usize == f[0])
            .count();
        assert!(
            refs >= 2,
            "{target:?}: the call and the address use the entry"
        );
    }
}

#[test]
fn pragma_weak_binds_a_declared_reference_weak() {
    // `#pragma weak` binds a reference weak whether it stands before or
    // after the declaration, a C-library function's included.
    let src = "#pragma weak atoi\n#include <stdlib.h>\n\
               int f(void);\n#pragma weak f\nextern int o;\n#pragma weak o\n\
               long g(void) { return atoi(\"1\") + (f ? f() : 0) + (&o ? o : 0); }\n";
    for &target in super::ELF_TARGETS {
        let a = parse_et_rel(&compile_bytes(src, target), "w.o").expect("parse");
        for name in ["atoi", "f", "o"] {
            let syms: Vec<&EtSym> = a.symbols.iter().filter(|s| s.name == name).collect();
            assert_eq!(syms.len(), 1, "{target:?}: one entry for `{name}`");
            assert_eq!(syms[0].binding, 2, "{target:?}: `{name}` is STB_WEAK");
        }
    }
}

#[test]
fn an_always_inline_call_is_inlined_without_optimization() {
    // An `always_inline` function inlines at -O0: no call to it and no
    // body of it remain.
    let src = "static inline __attribute__((always_inline)) int h(int x) { return x + 1; }\n\
               int k(int x) { return h(x); }\n";
    for &target in super::ELF_TARGETS {
        let a = parse_et_rel(&compile_bytes(src, target), "k.o").expect("parse");
        assert!(a.symbols.iter().all(|s| s.name != "h"), "{target:?}");
        let text = a
            .sections
            .iter()
            .find(|s| s.name == ".text")
            .expect(".text");
        assert!(text.relocs.is_empty(), "{target:?}: {:?}", text.relocs);
    }
}

#[test]
fn duplicate_strong_definitions_are_rejected() {
    let a = compile_obj("int dup_val = 1;\n", "a.o");
    let b = compile_obj("int dup_val = 2;\n", "b.o");
    let e = link_relocatable(&[a, b], &RelinkOptions::default()).unwrap_err();
    assert!(format!("{e:?}").contains("multiple definition"));
}

#[test]
fn locals_kept_per_object() {
    let a = compile_obj(
        "static int secret_a = 5;\n\
         int geta(void) { return secret_a; }\n",
        "a.o",
    );
    let b = compile_obj(
        "static int secret_b = 6;\n\
         int getb(void) { return secret_b; }\n",
        "b.o",
    );
    let merged = merge(&[a, b], &RelinkOptions::default());
    assert!(merged.symbols.iter().any(|s| s.name == "secret_a"));
    assert!(merged.symbols.iter().any(|s| s.name == "secret_b"));
    // ELF ordering: every local precedes every global.
    let last_local = merged.symbols.iter().rposition(|s| s.binding == 0).unwrap();
    let first_global = merged.symbols.iter().position(|s| s.binding != 0).unwrap();
    assert!(last_local < first_global);
}

#[test]
#[cfg(all(badc_x86_64, feature = "inline-asm"))]
fn unreferenced_section_static_drops_its_whole_cascade() {
    // A section attribute selects placement, not retention, so an
    // unreferenced section-attributed static drops and the sweep cascades:
    // the static function only its initializer named goes with it, and
    // with that function goes its reference to a symbol this unit
    // never defines: a table entry declared with a section and without
    // `used`. `used`, an ordinary reference, and a name spelled in an asm
    // template each still pin their definition.
    let a = compile_obj(
        "struct e { const char *n; int (*s)(int); };\n\
         int builtin_only(int);\n\
         static int dead_setup(int v) { return builtin_only(v); }\n\
         static const struct e dead_tbl __attribute__((unused))\n\
           __attribute__((section(\"__earlycon_table\"))) = { \"d\", dead_setup };\n\
         static int used_setup(int v) { return v + 1; }\n\
         static const struct e used_tbl __attribute__((used))\n\
           __attribute__((section(\"__earlycon_table\"))) = { \"u\", used_setup };\n\
         static int live_counter = 3;\n\
         static int asm_only = 9;\n\
         int reach(int i) { __asm__(\"lea asm_only(%rip), %rax\");\n\
           live_counter += i; return live_counter; }\n",
        "a.o",
    );
    let mentioned = |n: &str| a.symbols.iter().any(|s| s.name == n);
    let defined = |n: &str| {
        a.symbols
            .iter()
            .any(|s| s.name == n && s.sec != EtSymRef::Undef)
    };

    assert!(!mentioned("dead_tbl"), "unreferenced section table kept");
    assert!(!mentioned("dead_setup"), "table's callee kept");
    assert!(
        !mentioned("builtin_only"),
        "dropped cascade left an undefined reference"
    );

    assert!(defined("used_tbl"), "`used` object dropped");
    assert!(defined("used_setup"), "`used` object's callee dropped");
    assert!(defined("live_counter"), "referenced static dropped");
    assert!(defined("asm_only"), "asm-template-named static dropped");
}

#[test]
#[cfg(all(badc_x86_64, feature = "inline-asm"))]
fn an_asm_named_definition_gets_no_undefined_entry_beside_it() {
    // A name spelled in an inline-asm template is a reference by name.
    // Where the unit defines the name, the reference binds to that
    // definition: an undefined entry beside it is a second reference to
    // the same name, and for an internal-linkage definition nothing can
    // ever resolve it -- a module carrying one fails to load. Only a
    // name nothing here defines keeps an undefined entry.
    let a = compile_obj(
        "static const char s_obj[8] = \"s\";\n\
         const char g_obj[8] = \"g\";\n\
         extern const char x_obj[8];\n\
         static int s_fun(int v) { return v; }\n\
         int g_fun(int v) { return v; }\n\
         int reach(int v) {\n\
           __asm__(\"lea s_obj(%rip), %rax\");\n\
           __asm__(\"lea g_obj(%rip), %rax\");\n\
           __asm__(\"lea x_obj(%rip), %rax\");\n\
           __asm__(\"lea s_fun(%rip), %rax\");\n\
           __asm__(\"lea g_fun(%rip), %rax\");\n\
           return v; }\n",
        "a.o",
    );
    let named = |n: &str, undef: bool| {
        a.symbols
            .iter()
            .filter(|s| s.name == n && (s.sec == EtSymRef::Undef) == undef)
            .count()
    };
    for n in ["s_obj", "g_obj", "s_fun", "g_fun"] {
        assert_eq!(named(n, false), 1, "`{n}` lost its definition");
        assert_eq!(named(n, true), 0, "`{n}` got an undefined entry too");
    }
    assert_eq!(named("x_obj", true), 1, "a genuine extern lost its UNDEF");
    assert_eq!(named("x_obj", false), 0, "a genuine extern gained a body");

    // Every relocation resolves against a defined symbol, bar the one
    // naming the object this unit does not define.
    for sec in &a.sections {
        for r in &sec.relocs {
            let sym = &a.symbols[r.sym as usize];
            assert!(
                sym.sec != EtSymRef::Undef || sym.name == "x_obj",
                "{}: reloc at {:#x} targets undefined `{}`",
                sec.name,
                r.offset,
                sym.name
            );
        }
    }
}

#[test]
fn block_static_shadowing_extern_keeps_per_instance_objects() {
    // Same-named block-scope statics across sibling scopes and functions,
    // shadowing a file-scope `extern` of the name: each static is a defined
    // local object and no reference resolves to the extern unless the
    // extern itself is named.
    let base = "extern char _data[];\n\
                extern int sink(const unsigned char *p, int n);\n\
                int f(int k) {\n\
                    if (k) { static const unsigned char _data[] = {1, 2}; return sink(_data, 2); }\n\
                    { static const unsigned char _data[] = {3, 4, 5}; return sink(_data, 3); }\n\
                }\n\
                int g(void) {\n\
                    static const unsigned char _data[] = {6};\n\
                    static const unsigned char *p = _data;\n\
                    static const unsigned char *tab[] = {_data, &_data[0]};\n\
                    return sink(p, 1) + sink(tab[1], 1);\n\
                }\n";
    let count = |a: &EtRel| {
        let defined = a
            .symbols
            .iter()
            .filter(|s| {
                s.name.starts_with("_data.")
                    && s.binding == 0
                    && matches!(s.sec, EtSymRef::Section(_))
            })
            .count();
        let undef = a
            .symbols
            .iter()
            .filter(|s| s.name == "_data" && matches!(s.sec, EtSymRef::Undef))
            .count();
        (defined, undef)
    };
    for &target in super::ELF_TARGETS {
        let a = parse_et_rel(&compile_bytes(base, target), "a.o").expect("parse");
        // One defined local object per declaration, zero undefined `_data`.
        assert_eq!(count(&a), (3, 0), "{target:?}");
        assert!(!a.symbols.iter().any(|s| s.name == "_data"), "{target:?}");
    }
    // A genuine reference to the file-scope extern coexists with the
    // shadowing statics: exactly one undefined `_data` row, defined
    // objects unchanged.
    let with_ref =
        alloc::format!("{base}int h(void) {{ return sink((const unsigned char *)_data, 1); }}\n");
    let b = compile_obj(&with_ref, "b.o");
    assert_eq!(count(&b), (3, 1));
}

#[test]
fn discard_all_converts_local_relocs_to_section_relative() {
    use crate::badc_backend::linker::relocatable::DiscardLocals;
    let a = compile_obj(
        "static int hidden = 9;\n\
         int reach(void) { return hidden; }\n",
        "a.o",
    );
    let merged = merge(
        &[a],
        &RelinkOptions {
            discard_locals: DiscardLocals::All,
            ..Default::default()
        },
    );
    assert!(
        !merged.symbols.iter().any(|s| s.name == "hidden"),
        "-x drops named locals"
    );
    // Every surviving relocation must reference a live symbol; the
    // one against `hidden` now goes through its section's symbol.
    for s in &merged.sections {
        for r in &s.relocs {
            let sym = &merged.symbols[r.sym as usize];
            assert!(
                sym.kind == 3 || !sym.name.is_empty(),
                "reloc target is a section symbol or a named symbol"
            );
        }
    }
}

#[test]
fn module_script_discard_and_gather() {
    let script_text = "\
        SECTIONS {\n\
         /DISCARD/ : { *(.discard) *(.discard.*) *(.export_symbol) }\n\
         __ksymtab 0 : { *(SORT(___ksymtab+*)) }\n\
         .data : {\n\
          . = ALIGN(8); __start_alloc_tags = .; KEEP(*(alloc_tags)) __stop_alloc_tags = .;\n\
         }\n\
        }\n";
    let script = parse_module_script(script_text).expect("parse script");
    assert_eq!(
        script.discard,
        ["\u{2e}discard", ".discard.*", ".export_symbol"].map(str::to_string)
    );
    assert_eq!(script.outsecs.len(), 2);
    assert_eq!(script.outsecs[0].name, "__ksymtab");

    let a = compile_obj("int probe(void) { return 1; }\n int gd = 3;\n", "a.o");
    let merged = merge(
        &[a],
        &RelinkOptions {
            script: Some(script),
            ..Default::default()
        },
    );
    // The .data rule defines the bracketing symbols even with no
    // alloc_tags input, and they are globals in .data.
    for name in ["__start_alloc_tags", "__stop_alloc_tags"] {
        let s = merged
            .symbols
            .iter()
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("{name} defined"));
        assert!(matches!(s.sec, EtSymRef::Section(_)), "{name} in a section");
        assert!(s.binding != 0, "{name} global");
    }
}

/// A `.debug_info` reference to an object the script discarded
/// resolves to null instead of failing the link: the section describes
/// the image rather than taking part in it.
#[test]
#[cfg(feature = "debuginfo")]
fn debug_reference_to_a_discarded_object_resolves_to_null() {
    let script = parse_module_script("SECTIONS {\n /DISCARD/ : { *(.discard) *(.discard.*) }\n}\n")
        .expect("parse script");
    let a = compile_obj_with_debug_info(
        "int target = 5;\n\
         static void *addressable __attribute__((used, section(\".discard.addressable\")))\n\
             = (void *)&target;\n\
         int probe(void) { return target; }\n",
        "a.o",
    );
    assert!(
        a.sections.iter().any(|s| s.name == ".discard.addressable"),
        "the object carries the section the script discards"
    );
    let merged = merge(
        &[a],
        &RelinkOptions {
            script: Some(script),
            ..Default::default()
        },
    );
    assert!(
        !merged
            .sections
            .iter()
            .any(|s| s.name == ".discard.addressable"),
        "the section is discarded"
    );
    let info = merged
        .sections
        .iter()
        .find(|s| s.name == ".debug_info")
        .expect("merged .debug_info");
    // Every surviving reference names a real symbol; the discarded one
    // became the null entry with a zero addend.
    for r in &info.relocs {
        if r.sym == 0 {
            assert_eq!(r.addend, 0, "a null reference carries no addend");
        }
    }
}

/// Names in `.debug_info` are `DW_FORM_strp` slots relocated against
/// the unit's `.debug_str`. The pool stores each distinct name once,
/// its section is marked mergeable so the link can fold what units
/// share, and every reference lands on a string start.
#[test]
#[cfg(feature = "debuginfo")]
fn debug_info_names_reach_a_deduplicated_debug_str() {
    use crate::badc_backend::object::elf_abi::{SHF_MERGE, SHF_STRINGS};
    let obj = compile_obj_with_debug_info(
        "struct P { int x; int y; };\n\
         int first(struct P *p) { int x = p->x; return x; }\n\
         int second(struct P *p) { int x = p->y; return x; }\n",
        "a.o",
    );
    let str_idx = obj
        .sections
        .iter()
        .position(|s| s.name == ".debug_str")
        .expect(".debug_str");
    let pool = &obj.sections[str_idx];
    assert_eq!(
        pool.flags & (SHF_MERGE | SHF_STRINGS),
        SHF_MERGE | SHF_STRINGS
    );
    assert_eq!(pool.entsize, 1);
    assert_eq!(pool.bytes.last(), Some(&0), "the pool ends on a terminator");

    let strings: Vec<&[u8]> = pool.bytes[..pool.bytes.len() - 1]
        .split(|&b| b == 0)
        .collect();
    let mut sorted = strings.clone();
    sorted.sort_unstable();
    let before = sorted.len();
    sorted.dedup();
    assert_eq!(sorted.len(), before, "the pool holds a name twice");
    for want in [&b"first"[..], b"second", b"P", b"x", b"y", b"int"] {
        assert!(strings.contains(&want), "the pool lost a name");
    }

    // Offsets a name can start at: 0 plus one past every terminator.
    let mut starts = alloc::vec![0u64];
    starts.extend(
        pool.bytes
            .iter()
            .enumerate()
            .filter(|&(i, &b)| b == 0 && i + 1 < pool.bytes.len())
            .map(|(i, _)| i as u64 + 1),
    );
    let info = obj
        .sections
        .iter()
        .find(|s| s.name == ".debug_info")
        .expect(".debug_info");
    let into_pool = info.relocs.iter().filter(|r| {
        obj.symbols
            .get(r.sym as usize)
            .is_some_and(|s| s.sec == EtSymRef::Section(str_idx))
    });
    let mut seen = 0;
    for r in into_pool {
        assert!(
            starts.contains(&(r.addend as u64)),
            "a name reference points into the middle of a string"
        );
        seen += 1;
    }
    assert!(seen >= strings.len(), "every pooled name is referenced");
}

#[test]
fn glob_match_shapes() {
    assert!(glob_match(".discard.*", ".discard.retpoline"));
    assert!(glob_match("___ksymtab+*", "___ksymtab+printk"));
    assert!(!glob_match("___ksymtab+*", "___ksymtab_gpl+printk"));
    assert!(glob_match("*", ".anything"));
    assert!(glob_match(".text", ".text"));
    assert!(!glob_match(".text", ".text.hot"));
    // Character classes, as a script spells a name's tail.
    assert!(glob_match(".text.[0-9a-zA-Z_]*", ".text.unlikely"));
    assert!(glob_match(".data.[0-9a-zA-Z_]*", ".data.once"));
    assert!(!glob_match(".bss.[0-9a-zA-Z_]*", ".bss..L0"));
    assert!(glob_match(".bss..L*", ".bss..L0"));
    assert!(glob_match("a[!x]c", "abc"));
    assert!(!glob_match("a[!x]c", "axc"));
    assert!(glob_match(".rodata.[0-9a-zA-Z_]*", ".rodata.jump_tables"));
}

#[test]
fn module_script_arch_tail_and_byte() {
    // A second, architecture-specific SECTIONS block follows the first;
    // `.plt`-style placeholders carry one literal byte a loader resizes.
    let text = "\
        SECTIONS {\n\
         .text 0 : { *(.text .text.[0-9a-zA-Z_]*) }\n\
        }\n\
        SECTIONS {\n\
         .plt 0 : { BYTE(0) }\n\
         .init.plt 0 : { BYTE(0) }\n\
        }\n";
    let script = parse_module_script(text).expect("parse");
    assert_eq!(script.outsecs.len(), 3);
    let a = compile_obj("int f(void) { return 3; }\n", "a.o");
    let merged = merge(
        &[a],
        &RelinkOptions {
            script: Some(script),
            ..Default::default()
        },
    );
    for name in [".plt", ".init.plt"] {
        let s = merged
            .sections
            .iter()
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("{name} kept"));
        assert_eq!(s.size(), 1, "{name} carries the BYTE(0) placeholder");
    }
}

/// Object-attribute sections hold one attribute set. Concatenating the
/// inputs' copies produces a section BFD rejects ("bad subsection
/// length"), so only the first is kept.
#[test]
fn object_attributes_are_kept_once_not_concatenated() {
    let attrs: Vec<u8> = {
        let mut v = alloc::vec![b'A'];
        let body = b"\x01\x00\x00\x00gnu\x00";
        v.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
        v.extend_from_slice(body);
        v
    };
    let obj = |fname: &str, src: &str| -> EtRel {
        let mut o = compile_obj(&alloc::format!("int {fname}(void) {{ return 1; }}\n"), src);
        o.sections.push(EtSection {
            name: ".ARM.attributes".to_string(),
            sh_type: 0x7000_0003,
            flags: 0,
            addralign: 1,
            entsize: 0,
            bytes: attrs.clone(),
            nobits_size: 0,
            link_target: None,
            relocs: Vec::new(),
            group: None,
        });
        o
    };
    let bytes = link_relocatable(
        &[obj("f", "a.o"), obj("g", "b.o")],
        &RelinkOptions::default(),
    )
    .expect("link");
    let merged = parse_et_rel(&bytes, "merged").expect("parse merged");
    let sec = merged
        .sections
        .iter()
        .find(|s| s.name == ".ARM.attributes")
        .expect("attributes kept");
    assert_eq!(sec.bytes, attrs, "one attribute set, not two");
}

/// AArch64 build attributes merge per tag: `aeabi_feature_and_bits`
/// AND-s its tags across the inputs, and an input carrying no
/// attribute section withholds every bit. The expected bytes are what
/// `ld -r` (binutils 2.46) writes for the same inputs.
#[test]
#[cfg(badc_aarch64)]
fn aarch64_feature_bits_merge_per_tag_across_a_relocatable_link() {
    use crate::badc_backend::object::elf_abi::EM_AARCH64;
    // 'A', subsection length, "aeabi_feature_and_bits\0", optional,
    // ULEB128, then Tag_Feature_BTI/PAC/GCS values.
    let attrs = |bti: u8, pac: u8, gcs: u8| -> Vec<u8> {
        let mut v = alloc::vec![b'A', 0x23, 0, 0, 0];
        v.extend_from_slice(b"aeabi_feature_and_bits\0\x01\x00");
        v.extend_from_slice(&[0, bti, 1, pac, 2, gcs]);
        v
    };
    let obj = |fname: &str, src: &str, body: Option<Vec<u8>>| -> EtRel {
        let mut o =
            compile_obj_aarch64(&alloc::format!("int {fname}(void) {{ return 1; }}\n"), src);
        if let Some(bytes) = body {
            o.sections.push(EtSection {
                name: ".ARM.attributes".to_string(),
                sh_type: 0x7000_0003,
                flags: 0,
                addralign: 1,
                entsize: 0,
                bytes,
                nobits_size: 0,
                link_target: None,
                relocs: Vec::new(),
                group: None,
            });
        }
        o
    };
    let opts = RelinkOptions {
        expect_machine: Some(EM_AARCH64),
        ..Default::default()
    };
    let merged_attrs = |objs: &[EtRel]| -> Vec<u8> {
        let bytes = link_relocatable(objs, &opts).expect("link");
        let merged = parse_et_rel(&bytes, "merged").expect("parse merged");
        merged
            .sections
            .iter()
            .find(|s| s.name == ".ARM.attributes")
            .expect("attributes kept")
            .bytes
            .clone()
    };
    assert_eq!(
        merged_attrs(&[
            obj("f", "a.o", Some(attrs(1, 1, 0))),
            obj("g", "b.o", Some(attrs(1, 0, 1))),
        ]),
        attrs(1, 0, 0),
        "each tag is AND-ed, not the first input's set kept"
    );
    assert_eq!(
        merged_attrs(&[obj("f", "a.o", Some(attrs(1, 1, 1))), obj("g", "b.o", None),]),
        attrs(0, 0, 0),
        "an input with no attribute section claims nothing"
    );
}

/// `ld -r` merges the inputs' property notes into one, the same way a
/// final link does: intersecting the feature bits and dropping what an
/// input withholds, rather than concatenating the notes.
#[test]
fn property_notes_merge_across_a_relocatable_link() {
    use crate::badc_backend::linker::gnu_property::{self, Property};
    const AARCH64_FEATURE_1_AND: u32 = 0xc000_0000;
    const STACK_SIZE: u32 = 1;
    let note = |props: &[(u32, usize, u64)]| {
        gnu_property::encode(
            &props
                .iter()
                .map(|&(ty, datasz, value)| Property::number(ty, datasz, value))
                .collect::<Vec<_>>(),
            8,
        )
    };
    let obj = |fname: &str, src: &str, body: Vec<u8>| -> EtRel {
        let mut o = compile_obj(&alloc::format!("int {fname}(void) {{ return 1; }}\n"), src);
        o.sections.push(EtSection {
            name: ".note.gnu.property".to_string(),
            sh_type: 7,
            flags: 2,
            addralign: 8,
            entsize: 0,
            bytes: body,
            nobits_size: 0,
            link_target: None,
            relocs: Vec::new(),
            group: None,
        });
        o
    };
    // BTI|PAC against BTI, and a stack size the larger of which wins.
    // The unrecognized type leads, so a walk that stopped at it would
    // lose both properties behind it.
    let a = note(&[
        (0x10, 4, 0xaabb_ccdd),
        (STACK_SIZE, 8, 0x1000),
        (AARCH64_FEATURE_1_AND, 4, 0x3),
    ]);
    let b = note(&[(STACK_SIZE, 8, 0x2000), (AARCH64_FEATURE_1_AND, 4, 0x1)]);
    let bytes = link_relocatable(
        &[obj("f", "a.o", a), obj("g", "b.o", b)],
        &RelinkOptions::default(),
    )
    .expect("link");
    let merged = parse_et_rel(&bytes, "merged").expect("parse merged");
    let sec = merged
        .sections
        .iter()
        .find(|s| s.name == ".note.gnu.property")
        .expect("the merged note is emitted");
    assert_eq!(
        sec.bytes,
        note(&[(STACK_SIZE, 8, 0x2000), (AARCH64_FEATURE_1_AND, 4, 0x1)]),
        "one note holding the merge, not the inputs' concatenation"
    );
}

/// The compiler claims the branch protections it emitted, and only
/// those: the merge is an intersection, so a bit set by an object that
/// does not carry the instructions would disarm the whole image.
#[test]
#[cfg(badc_aarch64)]
fn a_hardened_object_carries_the_matching_property_note() {
    use crate::badc_backend::linker::gnu_property::{self, Property};
    const AARCH64_FEATURE_1_AND: u32 = 0xc000_0000;
    const SRC: &str = "extern int g(int);\nint f(int x) { return g(x) + 1; }\n";
    let obj = |hardening: crate::Hardening| -> EtRel {
        let copts = CompileOptions {
            no_entry_point: true,
            ..Default::default()
        };
        let program = Compiler::with_options(SRC.to_string(), Target::LinuxAarch64, copts)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            hardening,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, Target::LinuxAarch64, opts).expect("emit");
        parse_et_rel(&bytes, "o.o").expect("parse")
    };
    let note = |o: &EtRel| -> Option<Vec<u8>> {
        o.sections
            .iter()
            .find(|s| s.name == ".note.gnu.property")
            .map(|s| s.bytes.clone())
    };
    assert_eq!(
        note(&obj(crate::Hardening::NONE)),
        None,
        "an unhardened object claims nothing"
    );
    for (hardening, bits) in [
        (
            crate::Hardening {
                bti: true,
                ..crate::Hardening::NONE
            },
            1u64,
        ),
        (
            crate::Hardening {
                pac_ret: true,
                ..crate::Hardening::NONE
            },
            2,
        ),
        (
            crate::Hardening {
                bti: true,
                pac_ret: true,
                ..crate::Hardening::NONE
            },
            3,
        ),
    ] {
        let o = obj(hardening);
        assert_eq!(
            note(&o).as_deref(),
            Some(
                gnu_property::encode(&[Property::number(AARCH64_FEATURE_1_AND, 4, bits)], 8)
                    .as_slice()
            ),
            "the note the linker's own encoder would produce for {bits:#x}"
        );
        let sec = o
            .sections
            .iter()
            .find(|s| s.name == ".note.gnu.property")
            .expect("note section");
        assert_eq!(sec.sh_type, 7, "SHT_NOTE");
        assert_eq!(sec.flags & 2, 2, "SHF_ALLOC");
        assert_eq!(sec.addralign, 8, "ELF64 note alignment");
    }
}

/// The note's descriptor is the style's digest of the output file, with
/// the descriptor zero: 20 bytes of SHA-1, or lld's 8-byte `fast` id.
#[test]
fn build_id_note_is_emitted_and_stable() {
    use crate::badc_codegen::BuildId;
    let a = compile_obj("int v(void) { return 2; }\n", "a.o");
    for (style, len) in [(BuildId::Sha1, 20), (BuildId::Fast, 8)] {
        let opts = RelinkOptions {
            build_id: style,
            ..Default::default()
        };
        let one = link_relocatable(std::slice::from_ref(&a), &opts).expect("merge");
        let two = link_relocatable(std::slice::from_ref(&a), &opts).expect("merge");
        assert_eq!(one, two, "{style:?}: deterministic output");
        let merged = parse_et_rel(&one, "merged").expect("parse");
        let note = merged
            .sections
            .iter()
            .find(|s| s.name == ".note.gnu.build-id")
            .expect("build-id note");
        assert_eq!(note.bytes.len(), 16 + len, "{style:?}");
        assert_eq!(&note.bytes[4..8], &(len as u32).to_le_bytes());
        assert_eq!(&note.bytes[12..16], b"GNU\0");
        let desc = &note.bytes[16..];
        let at = (one.windows(desc.len()))
            .position(|w| w == desc)
            .expect("the descriptor in the file");
        let mut zeroed = one.clone();
        zeroed[at..at + len].fill(0);
        assert_eq!(
            desc,
            &crate::badc_backend::object::build_id_digest(style, &zeroed)[..],
            "{style:?}"
        );
    }
}

/// `.debug_str` is `SHF_MERGE | SHF_STRINGS`, so the link folds it:
/// two units naming the same type, member or base type share one copy,
/// and every `DW_FORM_strp` reference is rewritten onto that copy.
#[test]
#[cfg(feature = "debuginfo")]
fn a_native_link_folds_debug_str_across_units() {
    use crate::badc_backend::linker::link::link_native_objects;
    use crate::badc_backend::linker::object::{NativeSymSection, parse_native_elf};

    let compile = |src: &str| {
        let copts = CompileOptions {
            no_entry_point: true,
            ..Default::default()
        };
        let program = Compiler::with_options(src.to_string(), super::test_elf_target(), copts)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            debug_info: true,
            ..Default::default()
        };
        let bytes =
            emit_native_with_options(&program, super::test_elf_target(), opts).expect("emit");
        parse_native_elf(&bytes).expect("parse")
    };
    const SHARED: &str = "struct Shape { int width; int height; };\n";
    let a = compile(&alloc::format!(
        "{SHARED}int area(struct Shape *s) {{ return s->width * s->height; }}\n"
    ));
    let b = compile(&alloc::format!(
        "{SHARED}int perim(struct Shape *s) {{ return 2 * (s->width + s->height); }}\n"
    ));
    let unit_pools = [a.debug_str.clone(), b.debug_str.clone()];
    let objs = [a, b];
    let merged = link_native_objects(&objs).expect("link");

    let count = |blob: &[u8], want: &[u8]| blob.split(|&c| c == 0).filter(|s| *s == want).count();
    let apart: usize = unit_pools.iter().map(|p| count(p, b"Shape")).sum();
    assert_eq!(apart, 2, "each unit names the shared type on its own");
    for name in [&b"Shape"[..], b"width", b"height", b"int"] {
        assert_eq!(
            count(&merged.debug_str, name),
            1,
            "the merged pool holds `{}` more than once",
            core::str::from_utf8(name).unwrap()
        );
    }
    let apart_bytes: usize = unit_pools.iter().map(|p| p.len()).sum();
    assert!(
        merged.debug_str.len() < apart_bytes,
        "folding {apart_bytes} bytes of pools produced {} bytes",
        merged.debug_str.len()
    );

    // Every rewritten reference names the same string it named before.
    fn string_at(blob: &[u8], off: usize) -> &[u8] {
        let end = blob[off..]
            .iter()
            .position(|&c| c == 0)
            .map_or(blob.len(), |i| off + i);
        &blob[off..end]
    }
    let mut checked = 0;
    for (unit, obj) in objs.iter().enumerate() {
        for r in &obj.debug_info_relocs {
            let sym = &obj.symbols[r.sym_idx];
            if sym.section != NativeSymSection::DebugStr {
                continue;
            }
            let local = (sym.value as i64 + r.addend) as usize;
            let slot = merged.debug_info_bases[unit] + r.offset as usize;
            let folded = u32::from_le_bytes(
                merged.debug_info[slot..slot + 4]
                    .try_into()
                    .expect("strp slot"),
            ) as usize;
            assert_eq!(
                string_at(&merged.debug_str, folded),
                string_at(&unit_pools[unit], local),
                "a folded reference in unit {unit} names a different string"
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "the units carry no `.debug_str` references");
}

/// A function in a named code section takes its `DW_AT_low_pc` and a
/// line-program sequence in that section, so both name its linked address
/// when the link places the section apart from its unit's other code.
#[test]
#[cfg(feature = "debuginfo")]
fn debug_info_follows_a_function_into_its_named_code_section() {
    use crate::badc_backend::linker::link::link_native_objects;
    use crate::badc_backend::linker::object::parse_native_elf;

    let compile = |src: &str| {
        let copts = CompileOptions {
            no_entry_point: true,
            ..Default::default()
        };
        let program = Compiler::with_options(src.to_string(), super::test_elf_target(), copts)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            debug_info: true,
            ..Default::default()
        };
        let bytes =
            emit_native_with_options(&program, super::test_elf_target(), opts).expect("emit");
        parse_native_elf(&bytes).expect("parse")
    };
    let a = compile(
        "__attribute__((section(\"mytext\"))) int named(int x) { return x * 3; }\n\
         int first(int x) { return named(x) + 1; }\n",
    );
    let b = compile("int second(int x) { return x - 1; }\n");
    let merged = link_native_objects(&[a, b]).expect("link");
    let at = merged.defined.get("named").expect("named is defined").value;
    let offsets = |relocs: &[crate::badc_backend::linker::link::DebugTextReloc]| -> Vec<u64> {
        relocs.iter().map(|r| r.merged_text_offset).collect()
    };
    let (info, line) = (
        offsets(&merged.debug_info_text_relocs),
        offsets(&merged.debug_line_text_relocs),
    );
    assert!(
        info.contains(&at),
        "no DW_AT_low_pc at `named`, {at:#x}: {info:x?}"
    );
    assert!(
        line.contains(&at),
        "no line sequence at `named`, {at:#x}: {line:x?}"
    );
}

#[test]
#[cfg(badc_x86_64)]
fn emit_relocs_survive_into_final_elf() {
    use crate::badc_backend::linker::link::link_native_objects;
    use crate::badc_backend::linker::object::parse_native_elf;
    use crate::badc_backend::linker::{emit_x86_64_plt, write_native_image_from_merged_ex};

    let compile = |src: &str, no_entry: bool| {
        let copts = CompileOptions {
            no_entry_point: no_entry,
            ..Default::default()
        };
        let program = Compiler::with_options(src.to_string(), Target::LinuxX64, copts)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
        parse_native_elf(&bytes).expect("parse")
    };
    let a = compile(
        "int helper(int n);\nint main(void) { return helper(3); }\n",
        false,
    );
    let b = compile(
        "int gval = 7;\nint helper(int n) { return n + gval; }\n",
        true,
    );
    let mut merged = link_native_objects(&[a, b]).expect("link");
    assert!(
        !merged.applied_text_relocs.is_empty(),
        "merge records the applied text relocations"
    );
    let plt = emit_x86_64_plt(&mut merged, crate::DataImportSlots::Stub).expect("plt");
    let image = |emit: bool| {
        write_native_image_from_merged_ex(
            &merged,
            &plt,
            "main",
            None,
            OutputKind::Executable,
            Target::LinuxX64,
            None,
            &crate::badc_backend::ImageOptions {
                emit_relocs: emit,
                ..Default::default()
            },
        )
        .expect("write")
    };
    let with = image(true);
    let without = image(false);
    let names = |b: &[u8]| {
        (
            b.windows(10).any(|w| w == b".rela.text"),
            b.windows(7).any(|w| w == b".symtab"),
        )
    };
    assert_eq!(names(&with), (true, true));
    assert!(!names(&without).0, "off by default");
    // The emitted .rela.text carries every applied entry; count the
    // SHT_RELA sections' entries whose sh_flags carry SHF_INFO_LINK
    // (the .rela.dyn dynamic section is SHF_ALLOC instead).
    use crate::badc_backend::linker::object::{Elf64Ehdr, Elf64Shdr, read_struct};
    let ehdr: Elf64Ehdr = read_struct(&with, 0).unwrap();
    let mut emitted = 0usize;
    for i in 0..ehdr.e_shnum as usize {
        let sh: Elf64Shdr =
            read_struct(&with, ehdr.e_shoff as usize + i * ehdr.e_shentsize as usize).unwrap();
        if sh.sh_type == 4 && sh.sh_flags & 0x40 != 0 {
            emitted += (sh.sh_size / 24) as usize;
        }
    }
    assert!(
        emitted >= merged.applied_text_relocs.len(),
        "every applied reloc re-emitted ({emitted} entries)"
    );
}

/// Every relocatable ELF object carries the producer identification
/// in `.comment`: one NUL-terminated line, SHF_MERGE | SHF_STRINGS with
/// a byte entsize, so a linker folds the identical line from many badc
/// objects into one copy in the linked image.
#[test]
fn comment_section_is_a_mergeable_single_line_identification() {
    use crate::badc_backend::linker::object::{Elf64Ehdr, Elf64Shdr, read_struct};
    let copts = CompileOptions {
        no_entry_point: true,
        ..Default::default()
    };
    let program = Compiler::with_options(
        "int f(void){return 1;}".into(),
        super::test_elf_target(),
        copts,
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, super::test_elf_target(), opts).expect("emit");
    let ehdr: Elf64Ehdr = read_struct(&bytes, 0).unwrap();
    let shstr: Elf64Shdr = read_struct(
        &bytes,
        ehdr.e_shoff as usize + ehdr.e_shstrndx as usize * ehdr.e_shentsize as usize,
    )
    .unwrap();
    let name_at = |off: usize| {
        let base = shstr.sh_offset as usize + off;
        let end = bytes[base..].iter().position(|&b| b == 0).unwrap() + base;
        core::str::from_utf8(&bytes[base..end]).unwrap()
    };
    let mut found = false;
    for i in 0..ehdr.e_shnum as usize {
        let sh: Elf64Shdr = read_struct(
            &bytes,
            ehdr.e_shoff as usize + i * ehdr.e_shentsize as usize,
        )
        .unwrap();
        if name_at(sh.sh_name as usize) != ".comment" {
            continue;
        }
        found = true;
        assert_eq!(sh.sh_type, 1, ".comment is SHT_PROGBITS");
        assert_eq!(sh.sh_flags, 0x30, ".comment is SHF_MERGE | SHF_STRINGS");
        assert_eq!(sh.sh_entsize, 1, ".comment merges byte strings");
        let content = &bytes[sh.sh_offset as usize..(sh.sh_offset + sh.sh_size) as usize];
        let mut want = alloc::vec![0u8];
        want.extend_from_slice(crate::OUTPUT_MARKER.as_bytes());
        want.push(0);
        assert_eq!(
            content, want,
            ".comment is a leading NUL, then the NUL-terminated version line"
        );
        assert!(
            !content.contains(&b'\n'),
            ".comment holds a single line, as `readelf -p` renders it"
        );
    }
    assert!(found, "no .comment section in the relocatable object");
}

#[test]
fn ld_invocation_detection() {
    use crate::badc_backend::linker::ld_driver::is_ld_invocation;
    assert!(is_ld_invocation("/usr/bin/ld", None));
    assert!(is_ld_invocation("ld", Some("-r")));
    assert!(is_ld_invocation("aarch64-linux-gnu-ld", None));
    assert!(is_ld_invocation("badc", Some("--ld")));
    assert!(!is_ld_invocation("badc", Some("-r")));
    assert!(!is_ld_invocation("/usr/bin/badc", None));
}

// ---------------------------------------------- COMDAT / linkonce

/// The gABI requires SHF_GROUP on every section a group lists, including
/// the unwind records and relocation sections of a link-once function.
#[test]
fn link_once_sections_carry_the_group_flag() {
    use crate::badc_backend::linker::elf_rel;
    use crate::badc_backend::object::elf_abi::SHF_GROUP;

    for &target in super::ELF_TARGETS {
        let src = "int x = 1, y = 0; int f(void) { return x + y; }";
        let opts = CompileOptions::default().with_no_entry_point(true);
        let mut program = Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .unwrap();
        for (name, section) in [("f", ".text.f"), ("x", ".data.x"), ("y", ".bss.y")] {
            let sym = program.symbols.iter_mut().find(|s| s.name == name).unwrap();
            sym.link_once = true;
            sym.section_name = Some(section.to_string());
        }
        let native = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let bytes = emit_native_with_options(&program, target, native).unwrap();
        let obj = elf_rel::read("group.o", &bytes).unwrap();
        let members: Vec<_> = obj
            .groups
            .iter()
            .flat_map(|g| &g.members)
            .map(|&i| &obj.sections[i as usize])
            .collect();
        for name in [
            ".text.f",
            ".data.x",
            ".bss.y",
            ".eh_frame",
            ".rela.text.f",
            ".rela.eh_frame",
        ] {
            assert!(
                members.iter().any(|s| s.name == name),
                "{target:?}: missing {name}"
            );
        }
        for s in members {
            assert_ne!(s.flags & SHF_GROUP, 0, "{target:?}: {}", s.name);
        }
    }
}

/// One ET_REL input built section by section, for the group rules.
fn group_obj(source: &str, secs: &[(&str, u64, &[u8])]) -> EtRel {
    EtRel {
        source: source.to_string(),
        machine: 62,
        osabi: 0,
        abiversion: 0,
        eflags: 0,
        sections: secs
            .iter()
            .map(|(name, flags, bytes)| EtSection {
                name: name.to_string(),
                sh_type: 1,
                flags: *flags,
                addralign: 4,
                entsize: 0,
                bytes: bytes.to_vec(),
                nobits_size: 0,
                link_target: None,
                relocs: Vec::new(),
                group: None,
            })
            .collect(),
        symbols: Vec::new(),
        groups: Vec::new(),
    }
}

fn sym(name: &str, binding: u8, sec: usize, value: u64) -> EtSym {
    EtSym {
        name: name.to_string(),
        binding,
        kind: 2,
        other: 0,
        sec: EtSymRef::Section(sec),
        value,
        size: 0,
    }
}

const SHF_A: u64 = 0x2;
const SHF_AX: u64 = 0x6;
const R_X86_64_64: u32 = 1;

/// The relocatable merge deduplicates COMDAT groups on the signature
/// symbol's name, as a final link does: the later group loses every
/// member and the symbols it defined go with it.
#[test]
fn a_comdat_group_survives_a_relocatable_merge_once() {
    let unit = |source: &str, fill: u8, only: &str| {
        let mut o = group_obj(source, &[(".text.f", SHF_AX, &[fill; 8])]);
        o.symbols.push(sym("f", STB_GLOBAL, 0, 0));
        o.symbols.push(sym(only, STB_GLOBAL, 0, 4));
        o.groups.push(EtGroup {
            flags: 1,
            signature: "f".to_string(),
            members: alloc::vec![0],
        });
        o.sections[0].group = Some(0);
        o
    };
    let bytes = link_relocatable(
        &[unit("a.o", 0xa1, "aonly"), unit("b.o", 0xb1, "bonly")],
        &RelinkOptions::default(),
    )
    .expect("link");
    let merged = parse_et_rel(&bytes, "merged").expect("parse merged");
    let text = merged
        .sections
        .iter()
        .find(|s| s.name == ".text.f")
        .expect(".text.f");
    assert_eq!(text.bytes, alloc::vec![0xa1u8; 8], "the first copy stays");
    let names: Vec<&str> = merged.symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"aonly"), "{names:?}");
    assert!(
        !names.contains(&"bonly"),
        "a dropped member defines nothing"
    );
}

/// `.gnu.linkonce.*` deduplicates by section name here too: the first
/// copy stays and the later one is dropped whole.
#[test]
fn gnu_linkonce_deduplicates_in_a_relocatable_merge() {
    let unit = |source: &str, fill: u8, only: &str| {
        let mut o = group_obj(source, &[(".gnu.linkonce.t.foo", SHF_AX, &[fill; 4])]);
        o.symbols.push(sym("foo", STB_GLOBAL, 0, 0));
        o.symbols.push(sym(only, STB_GLOBAL, 0, 2));
        o
    };
    let bytes = link_relocatable(
        &[unit("a.o", 0xa1, "aonly"), unit("b.o", 0xb1, "bonly")],
        &RelinkOptions::default(),
    )
    .expect("link");
    let merged = parse_et_rel(&bytes, "merged").expect("parse merged");
    let sec = merged
        .sections
        .iter()
        .find(|s| s.name == ".gnu.linkonce.t.foo")
        .expect("kept once");
    assert_eq!(sec.bytes, alloc::vec![0xa1u8; 4]);
    let names: Vec<&str> = merged.symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(
        names.contains(&"aonly") && !names.contains(&"bonly"),
        "{names:?}"
    );
}

/// A local reference into a dropped member is reported rather than
/// redirected onto the surviving copy; the surviving group's contents
/// need bear no relation to the dropped one's.
#[test]
fn a_local_reference_into_a_dropped_group_fails_the_merge() {
    let unit = |source: &str, fill: u8, refs: bool| {
        let mut o = group_obj(
            source,
            &[
                (".text.f", SHF_AX, &[fill; 8]),
                (".data.b", SHF_A, &[0u8; 8]),
            ],
        );
        o.symbols.push(sym("f", STB_GLOBAL, 0, 0));
        o.symbols.push(sym("bloc", STB_LOCAL, 0, 4));
        o.groups.push(EtGroup {
            flags: 1,
            signature: "f".to_string(),
            members: alloc::vec![0],
        });
        o.sections[0].group = Some(0);
        if refs {
            o.sections[1].relocs.push(EtReloc {
                offset: 0,
                sym: 1,
                rtype: R_X86_64_64,
                addend: 0,
            });
        }
        o
    };
    let e = link_relocatable(
        &[unit("a.o", 0xa1, false), unit("b.o", 0xb1, true)],
        &RelinkOptions::default(),
    )
    .expect_err("the reference has nowhere to land");
    assert!(format!("{e}").contains("discarded local `bloc'"), "{e}");
}

// ------------------------------------------- raw ET_REL inspection

/// Section-header view over a written ET_REL image, resolving the
/// extended-numbering escapes in section header 0.
struct Img<'a> {
    b: &'a [u8],
}

impl<'a> Img<'a> {
    fn u16(&self, at: usize) -> u16 {
        u16::from_le_bytes(self.b[at..at + 2].try_into().unwrap())
    }
    fn u32(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.b[at..at + 4].try_into().unwrap())
    }
    fn u64(&self, at: usize) -> u64 {
        u64::from_le_bytes(self.b[at..at + 8].try_into().unwrap())
    }
    fn shoff(&self) -> usize {
        self.u64(40) as usize
    }
    fn shdr(&self, i: usize) -> usize {
        self.shoff() + i * self.u16(58) as usize
    }
    fn shnum(&self) -> usize {
        match self.u16(60) {
            0 => self.u64(self.shdr(0) + 32) as usize,
            n => n as usize,
        }
    }
    fn shstrndx(&self) -> usize {
        match self.u16(62) {
            0xffff => self.u32(self.shdr(0) + 40) as usize,
            n => n as usize,
        }
    }
    fn body(&self, i: usize) -> &'a [u8] {
        let (off, size) = (
            self.u64(self.shdr(i) + 24) as usize,
            self.u64(self.shdr(i) + 32) as usize,
        );
        &self.b[off..off + size]
    }
    fn strz(&self, tab: &[u8], off: usize) -> String {
        let end = tab[off..].iter().position(|&c| c == 0).unwrap() + off;
        String::from_utf8(tab[off..end].to_vec()).unwrap()
    }
    fn name(&self, i: usize) -> String {
        let shstr = self.body(self.shstrndx());
        self.strz(shstr, self.u32(self.shdr(i)) as usize)
    }
    fn find(&self, name: &str) -> usize {
        (1..self.shnum())
            .find(|&i| self.name(i) == name)
            .unwrap_or_else(|| panic!("no section `{name}'"))
    }
    /// `(name, st_shndx)` of every `.symtab` entry.
    fn syms(&self) -> Vec<(String, u16)> {
        let symtab = self.find(".symtab");
        let strtab = self.body(self.u32(self.shdr(symtab) + 40) as usize);
        let body = self.body(symtab);
        body.as_chunks::<24>()
            .0
            .iter()
            .map(|e| {
                let name = u32::from_le_bytes(e[0..4].try_into().unwrap()) as usize;
                (
                    self.strz(strtab, name),
                    u16::from_le_bytes(e[6..8].try_into().unwrap()),
                )
            })
            .collect()
    }
    /// `st_name` offsets, in symbol order.
    fn sym_name_offsets(&self) -> Vec<u32> {
        self.body(self.find(".symtab"))
            .as_chunks::<24>()
            .0
            .iter()
            .map(|e| u32::from_le_bytes(e[0..4].try_into().unwrap()))
            .collect()
    }
}

/// An output past `SHN_LORESERVE` sections numbers itself by the gABI's
/// extended section numbering: `e_shnum` 0 with the real count in
/// section header 0's `sh_size`, `e_shstrndx` `SHN_XINDEX` with the
/// real index in its `sh_link`, and every symbol in a high section
/// reaching it through `SHT_SYMTAB_SHNDX`.
#[test]
fn extended_section_numbering_round_trips() {
    const N: usize = 0xff00 + 16;
    use crate::badc_backend::object::elf_abi::SHN_XINDEX;
    let names: Vec<String> = (0..N).map(|i| alloc::format!(".s{i}")).collect();
    let secs: Vec<(&str, u64, &[u8])> = names
        .iter()
        .map(|n| (n.as_str(), SHF_A, &[0u8; 8][..]))
        .collect();
    let mut o = group_obj("big.o", &secs);
    o.symbols.push(sym("low", STB_GLOBAL, 0, 0));
    o.symbols.push(sym("high", STB_GLOBAL, N - 1, 0));
    // A relocation against the high symbol: its entry must survive the
    // renumbering with the symbol index intact.
    o.sections[0].relocs.push(EtReloc {
        offset: 0,
        sym: 1,
        rtype: R_X86_64_64,
        addend: 0,
    });
    let bytes = link_relocatable(&[o], &RelinkOptions::default()).expect("link");
    let img = Img { b: &bytes };

    let shnum = img.shnum();
    assert!(shnum > 0xff00, "{shnum} sections");
    assert_eq!(img.u16(60), 0, "e_shnum escapes to section header 0");
    assert_eq!(img.u64(img.shdr(0) + 32) as usize, shnum);
    assert_eq!(img.u16(62), SHN_XINDEX, "e_shstrndx escapes too");
    assert_eq!(img.name(img.shstrndx()), ".shstrtab");

    // The companion index table covers the whole symbol table.
    let xi = img.find(".symtab_shndx");
    let symtab = img.find(".symtab");
    assert_eq!(img.u32(img.shdr(xi) + 4), 18, "SHT_SYMTAB_SHNDX");
    assert_eq!(img.u32(img.shdr(xi) + 40) as usize, symtab, "sh_link");
    assert_eq!(img.u64(img.shdr(xi) + 56), 4, "sh_entsize");
    let ext: Vec<u32> = img
        .body(xi)
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let syms = img.syms();
    assert_eq!(ext.len(), syms.len());

    // The high definition points through the table, the low one does
    // not, and both name the section they were defined in.
    let at = |n: &str| syms.iter().position(|(s, _)| s == n).expect(n);
    let high = at("high");
    assert_eq!(syms[high].1, SHN_XINDEX);
    assert!(ext[high] >= 0xff00);
    assert_eq!(img.name(ext[high] as usize), names[N - 1]);
    let low = at("low");
    assert!(syms[low].1 < 0xff00 && syms[low].1 != 0);
    assert_eq!(ext[low], 0, "a low section needs no extended entry");
    assert_eq!(img.name(syms[low].1 as usize), names[0]);

    // Reading the output back resolves both symbols to their sections.
    let merged = parse_et_rel(&bytes, "merged").expect("round-trip parse");
    let sec_of = |n: &str| match merged.symbols.iter().find(|s| s.name == n).expect(n).sec {
        EtSymRef::Section(i) => merged.sections[i].name.clone(),
        other => panic!("{n}: {other:?}"),
    };
    assert_eq!(sec_of("high"), names[N - 1]);
    assert_eq!(sec_of("low"), names[0]);
    let reloc_syms: Vec<&str> = merged
        .sections
        .iter()
        .flat_map(|s| s.relocs.iter())
        .map(|r| merged.symbols[r.sym as usize].name.as_str())
        .collect();
    assert_eq!(reloc_syms, alloc::vec!["high"]);
}

/// An object the compiler writes past `SHN_LORESERVE` sections takes the
/// same extended numbering, and a reference to a label in a high section,
/// local or global, reaches that section through `SHT_SYMTAB_SHNDX`.
#[test]
#[cfg(all(badc_x86_64, feature = "assembler"))]
fn a_written_object_past_the_index_range_numbers_its_sections_extended() {
    use crate::badc_backend::object::elf_abi::SHN_XINDEX;
    use core::fmt::Write;
    const N: usize = 0xff00 + 16;
    let last = alloc::format!(".d{}", N - 1);
    let mut asm = alloc::format!(
        "\t.text\n\t.globl f\nf:\n\tleaq s0(%rip), %rax\n\tleaq s{}(%rip), %rax\n\
         \tleaq h(%rip), %rax\n\tret\n",
        N - 1
    );
    for i in 0..N {
        writeln!(asm, "\t.section .d{i},\"a\"\ns{i}:\n\t.byte 1").unwrap();
    }
    asm.push_str("\t.globl h\nh:\n\t.byte 2\n");
    let copts = CompileOptions {
        no_entry_point: true,
        ..Default::default()
    };
    let program = Compiler::assemble(&asm, Target::LinuxX64, copts).expect("assemble");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let bytes = emit_native_with_options(&program, Target::LinuxX64, opts).expect("emit");
    let img = Img { b: &bytes };

    let shnum = img.shnum();
    assert!(shnum > N, "{shnum} sections");
    assert_eq!(img.u16(60), 0, "e_shnum escapes to section header 0");
    assert_eq!(img.name(img.shstrndx()), ".shstrtab");
    let xi = img.find(".symtab_shndx");
    let symtab = img.find(".symtab");
    assert_eq!(img.u32(img.shdr(xi) + 4), 18, "SHT_SYMTAB_SHNDX");
    assert_eq!(img.u32(img.shdr(xi) + 40) as usize, symtab, "sh_link");
    let ext: Vec<u32> = (img.body(xi).as_chunks::<4>().0.iter())
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let syms = img.syms();
    assert_eq!(ext.len(), syms.len());
    let h = syms.iter().position(|(n, _)| n == "h").expect("h");
    assert_eq!(syms[h].1, SHN_XINDEX);
    assert_eq!(img.name(ext[h] as usize), last);
    for (i, &(_, shndx)) in syms.iter().enumerate() {
        assert_eq!(shndx == SHN_XINDEX, ext[i] != 0, "symbol {i}");
    }

    let obj = parse_et_rel(&bytes, "big.o").expect("round-trip parse");
    let sec_of = |sym: u32| match obj.symbols[sym as usize].sec {
        EtSymRef::Section(i) => obj.sections[i].name.clone(),
        other => panic!("symbol {sym}: {other:?}"),
    };
    let text = obj
        .sections
        .iter()
        .find(|s| s.name == ".text")
        .expect(".text");
    let targets: Vec<String> = text.relocs.iter().map(|r| sec_of(r.sym)).collect();
    assert_eq!(targets, [".d0", last.as_str(), last.as_str()]);
}

/// The merged string tables share suffixes: a name that ends another
/// name points into it and the tail is stored once.
#[test]
fn merged_string_tables_share_suffixes() {
    let mut o = group_obj("a.o", &[(".text", SHF_AX, &[0u8; 8])]);
    for n in ["do_bump", "bump", "ump", "unrelated"] {
        o.symbols.push(sym(n, STB_GLOBAL, 0, 0));
    }
    o.sections[0].relocs.push(EtReloc {
        offset: 0,
        sym: 0,
        rtype: R_X86_64_64,
        addend: 0,
    });
    let bytes = link_relocatable(&[o], &RelinkOptions::default()).expect("link");
    let img = Img { b: &bytes };

    let syms = img.syms();
    let offs = img.sym_name_offsets();
    let at = |n: &str| offs[syms.iter().position(|(s, _)| s == n).expect(n)];
    assert_eq!(at("bump"), at("do_bump") + 3);
    assert_eq!(at("ump"), at("do_bump") + 4);
    assert_ne!(at("unrelated"), at("do_bump"));
    // Leading NUL, "do_bump", "unrelated": the two suffixes cost
    // nothing and the section symbols have no names.
    let strtab = img.body(img.u32(img.shdr(img.find(".symtab")) + 40) as usize);
    assert_eq!(strtab.len(), 1 + 8 + 10);

    // Section names merge the same way: `.text` is a suffix of
    // `.rela.text`.
    let sh_name = |n: &str| img.u32(img.shdr(img.find(n)));
    assert_eq!(sh_name(".text"), sh_name(".rela.text") + 5);
}

/// Rewrite every `SHT_RELA` table into `SHT_REL` form: the addend
/// moves into the field the entry relocates, which is where a REL
/// producer keeps it. Bodies shrink in place, so the file keeps its
/// layout.
fn to_rel_form(bytes: &[u8]) -> Vec<u8> {
    use crate::badc_backend::linker::object::elf_reloc_field_width;
    let mut out = bytes.to_vec();
    let img = Img { b: bytes };
    let machine = img.u16(18);
    for i in 1..img.shnum() {
        let sh = img.shdr(i);
        if img.u32(sh + 4) != 4 {
            continue; // not SHT_RELA
        }
        let target = img.shdr(img.u32(sh + 44) as usize);
        let (tgt_off, tgt_nobits) = (img.u64(target + 24) as usize, img.u32(target + 4) == 8);
        let body = img.body(i).to_vec();
        let mut rel: Vec<u8> = Vec::new();
        for e in body.as_chunks::<24>().0 {
            let r_offset = u64::from_le_bytes(e[0..8].try_into().unwrap());
            let r_info = u64::from_le_bytes(e[8..16].try_into().unwrap());
            let addend = i64::from_le_bytes(e[16..24].try_into().unwrap());
            let width = elf_reloc_field_width(machine, (r_info & 0xffff_ffff) as u32);
            if let Some(w) = width
                && !tgt_nobits
            {
                let at = tgt_off + r_offset as usize;
                out[at..at + w as usize].copy_from_slice(&addend.to_le_bytes()[..w as usize]);
            }
            rel.extend_from_slice(&r_offset.to_le_bytes());
            rel.extend_from_slice(&r_info.to_le_bytes());
        }
        let off = img.u64(sh + 24) as usize;
        out[off..off + rel.len()].copy_from_slice(&rel);
        out[sh + 4..sh + 8].copy_from_slice(&9u32.to_le_bytes()); // SHT_REL
        out[sh + 32..sh + 40].copy_from_slice(&(rel.len() as u64).to_le_bytes());
        out[sh + 56..sh + 64].copy_from_slice(&16u64.to_le_bytes());
    }
    out
}

/// A `SHT_REL` input reads the same as the `SHT_RELA` object it was
/// made from: every entry keeps its offset, symbol and type, and the
/// addend comes back out of the relocated field.
#[test]
#[cfg(badc_x86_64)]
fn sht_rel_inputs_take_their_addend_from_the_relocated_field() {
    let rela_bytes = compile_bytes(
        "extern int table[8];\n\
         int helper(int);\n\
         int pick(int n) { return table[n] + helper(n) + table[3]; }\n",
        Target::LinuxX64,
    );
    let rel_bytes = to_rel_form(&rela_bytes);
    let img = Img { b: &rel_bytes };
    assert!(
        (1..img.shnum()).any(|i| img.u32(img.shdr(i) + 4) == 9),
        "the input carries SHT_REL tables"
    );
    assert!(
        !(1..img.shnum()).any(|i| img.u32(img.shdr(i) + 4) == 4),
        "and no SHT_RELA table is left"
    );

    let rela = parse_et_rel(&rela_bytes, "a.o").expect("parse RELA");
    let rel = parse_et_rel(&rel_bytes, "a.o").expect("parse REL");
    let entries = |o: &EtRel| -> Vec<(String, u64, u32, u32, i64)> {
        o.sections
            .iter()
            .flat_map(|s| {
                s.relocs
                    .iter()
                    .map(move |r| (s.name.clone(), r.offset, r.sym, r.rtype, r.addend))
            })
            .collect()
    };
    assert!(
        entries(&rela).iter().any(|e| e.4 != 0),
        "addends to recover"
    );
    assert_eq!(entries(&rela), entries(&rel));

    // Both forms merge to the same tables: the output is RELA
    // whatever the input carried. Only the relocated fields differ,
    // and a RELA consumer overwrites those.
    let opts = RelinkOptions::default();
    let merge_of = |o: EtRel| {
        let bytes = link_relocatable(&[o], &opts).expect("link");
        parse_et_rel(&bytes, "merged").expect("parse merged")
    };
    let (ma, mb) = (merge_of(rela), merge_of(rel));
    assert_eq!(entries(&ma), entries(&mb));
    let names = |o: &EtRel| -> Vec<String> { o.symbols.iter().map(|s| s.name.clone()).collect() };
    assert_eq!(names(&ma), names(&mb));
}

/// An aarch64 instruction relocation splits its value across an
/// encoding, so a `SHT_REL` entry has no field to read an addend from.
/// The input is declined by name rather than reported as a badc bug.
#[test]
#[cfg(badc_aarch64)]
fn an_aarch64_instruction_relocation_has_no_implicit_addend() {
    let bytes = compile_bytes(
        "int helper(int);\nint entry(int n) { return helper(n); }\n",
        Target::LinuxAarch64,
    );
    let e = parse_et_rel(&to_rel_form(&bytes), "a.o").expect_err("no field to read");
    let msg = alloc::format!("{e}");
    assert!(msg.contains("has no implicit-addend field"), "{msg}");
    assert!(msg.contains("R_AARCH64_"), "{msg}");
    assert!(!msg.contains("internal compiler error"), "{msg}");
}

fn compile_pie_optimized(src: &str, target: Target) -> EtRel {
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
        pic: true,
        pic_link: true,
        ..Default::default()
    };
    parse_et_rel(
        &emit_native_with_options(&program, target, opts).expect("emit"),
        "pie.o",
    )
    .expect("parse")
}

/// C99 6.7.3p5: a `const` pointer object with static storage duration
/// holds its initializer's address for the whole execution, so at `-O`
/// a load from it is the address constant itself and no pointer object,
/// and no absolute relocation, reaches the object -- the form a
/// consumer that forbids absolute relocations outside the debug sections
/// requires. An object whose address escapes stays, with its relocation.
#[test]
#[cfg(feature = "optimizer")]
fn const_pointer_objects_fold_to_their_address_in_a_pie_object() {
    use crate::badc_codegen::elf_reloc_types as rt;
    const FOLDED: &str = "\
static const char *const file_scope = \"file scope\";\n\
static const struct { const char *name; int n; } agg = {\"aggregate\", 7};\n\
static const int table[4] = {10, 20, 30, 40};\n\
static const int *const table_end = &table[4];\n\
extern int ext_arr[8];\n\
static int *const ext_two = &ext_arr[2];\n\
static int twice(int v) { return v * 2; }\n\
static int (*const op)(int) = twice;\n\
const char *pick(int k) {\n\
    static const char *const block_scope = \"block scope\";\n\
    switch (k) {\n\
    case 1: return file_scope;\n\
    case 2: return block_scope + 6;\n\
    case 3: return agg.name;\n\
    default: return block_scope;\n\
    }\n\
}\n\
const int *end(void) { return table_end; }\n\
int *ext(void) { return ext_two; }\n\
int apply(int v) { return op(v) + agg.n; }\n";
    const ESCAPED: &str = "\
static const char *const escaped = \"escaped\";\n\
const char *const *through(void) { return &escaped; }\n";
    let pointer_objects = [
        "file_scope",
        "block_scope",
        "agg",
        "table_end",
        "ext_two",
        "op",
    ];
    for (target, abs) in [
        (Target::LinuxAarch64, rt::R_AARCH64_ABS64),
        (Target::LinuxX64, rt::R_X86_64_64),
    ] {
        if !super::native_target_enabled(target) {
            continue;
        }
        let abs_relocs = |o: &EtRel| -> Vec<(String, u64)> {
            o.sections
                .iter()
                .filter(|s| !s.name.starts_with(".debug"))
                .flat_map(|s| {
                    s.relocs
                        .iter()
                        .filter(|r| r.rtype == abs)
                        .map(move |r| (s.name.clone(), r.offset))
                })
                .collect()
        };
        let obj = compile_pie_optimized(FOLDED, target);
        assert_eq!(abs_relocs(&obj), Vec::new(), "{target:?}");
        assert!(
            !obj.sections.iter().any(|s| s.name == ".data.rel.ro"),
            "{target:?}: a folded pointer object left in .data.rel.ro"
        );
        let left: Vec<&str> = obj
            .symbols
            .iter()
            .map(|s| s.name.as_str())
            .filter(|n| {
                pointer_objects
                    .iter()
                    .any(|p| n == p || n.strip_prefix(p).is_some_and(|t| t.starts_with('.')))
            })
            .collect();
        assert_eq!(left, Vec::<&str>::new(), "{target:?}");
        // The extern's address is materialized in code, by name.
        let ext_arr = obj
            .symbols
            .iter()
            .position(|s| s.name == "ext_arr")
            .expect("ext_arr stays undefined") as u32;
        let text = obj
            .sections
            .iter()
            .find(|s| s.name == ".text")
            .expect(".text");
        assert!(
            text.relocs.iter().any(|r| r.sym == ext_arr),
            "{target:?}: no text relocation against ext_arr"
        );

        let obj = compile_pie_optimized(ESCAPED, target);
        assert!(
            obj.symbols.iter().any(|s| s.name == "escaped"),
            "{target:?}: an address-taken pointer object must stay"
        );
        assert_eq!(
            abs_relocs(&obj),
            alloc::vec![(String::from(".data.rel.ro"), 0)],
            "{target:?}"
        );
    }
}

/// A relocatable link writes the map `-Map` asks for, attributing a
/// section's bytes to the object that contributed them in rows of
/// exactly four fields that begin with one space and carry a non-zero
/// size. The row shape is what this pins.
#[test]
fn a_relocatable_link_renders_gnu_ld_map_rows() {
    use crate::badc_backend::linker::relocatable::link_relocatable_with_map;

    let a = compile_obj("int av;\nint af(void) { return av; }\n", "a.o");
    let b = compile_obj("int bv;\nint bf(void) { return bv; }\n", "b.o");
    let (_, map) = link_relocatable_with_map(&[a, b], &RelinkOptions::default(), "out.o")
        .expect("link with map");

    // Input-section rows: ` <osect> <addr> <size> <obj>`.
    let rows: alloc::vec::Vec<alloc::vec::Vec<&str>> = map
        .lines()
        .filter(|l| l.starts_with(' ') && !l.starts_with("  "))
        .map(|l| l.split_whitespace().collect::<alloc::vec::Vec<_>>())
        .filter(|f| f.len() == 4 && f[2] != "0x0")
        .collect();
    assert!(!rows.is_empty(), "no input-section rows:\n{map}");

    let text: alloc::vec::Vec<_> = rows.iter().filter(|f| f[0] == ".text").collect();
    assert_eq!(text.len(), 2, "one .text row per input: {text:?}");
    assert_eq!(text[0][3], "a.o");
    assert_eq!(text[1][3], "b.o");
    // The second input starts where the first ends, so the offsets
    // partition the output section rather than repeating.
    let off = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap();
    let size = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap();
    assert_eq!(off(text[0][1]), 0);
    assert!(off(text[1][1]) >= size(text[0][2]), "{text:?}");

    assert!(map.contains("LOAD a.o"), "inputs are listed:\n{map}");
    assert!(map.contains("OUTPUT(out.o "), "output is named:\n{map}");
}

/// C11 6.2.8: a file-scope object sits on its own type's boundary and
/// spans its own size, and a negative initializer leaves the bytes past
/// its object zero. The x86-64 psABI 3.1.2 puts an array variable of 16
/// bytes or more on 16. The sections hold nothing else: `.data` the
/// one-byte NULL guard and the initialized objects, `.bss` the rest; the
/// `const` object moved to `.rodata` leaves no gap.
#[test]
fn file_scope_objects_take_their_own_size_and_boundary() {
    let src = "char c1 = -1; char c2; short s1; int i1; int i2; static int i3; int *p;\n\
               const int k = 3; char t1 = -1; int arr[4] = {-1}; short s2 = -1;\n\
               int use(void) { return c1 + c2 + s1 + i1 + i2 + i3 + (p != 0) + t1 + arr[0] + s2 + k; }\n";
    let objects = [
        ("c1", 1, 1),
        ("c2", 1, 1),
        ("s1", 2, 2),
        ("i1", 4, 4),
        ("i2", 4, 4),
        ("i3", 4, 4),
        ("p", 8, 8),
        ("t1", 1, 1),
        ("arr", 16, 4),
        ("s2", 2, 2),
    ];
    for &target in super::ELF_TARGETS {
        let obj = parse_et_rel(&compile_bytes(src, target), "t.o").expect("parse");
        let data = obj
            .sections
            .iter()
            .position(|s| s.name == ".data")
            .expect(".data");
        let mut written = alloc::vec![false; obj.sections[data].bytes.len()];
        for (name, size, align) in objects {
            let s = obj.symbols.iter().find(|s| s.name == name).expect(name);
            let align = if name == "arr" && target == Target::LinuxX64 {
                16
            } else {
                align
            };
            assert_eq!(s.size, size, "{target:?}: sizeof {name}");
            assert_eq!(s.value % align, 0, "{target:?}: {name} at {}", s.value);
            if matches!(s.sec, EtSymRef::Section(i) if i == data) {
                let at = s.value as usize;
                written[at..at + size as usize].fill(true);
            }
        }
        let bytes = &obj.sections[data].bytes;
        // guard, c1, t1, arr (on 16 or 4), s2.
        let data_len = if target == Target::LinuxX64 { 34 } else { 22 };
        assert_eq!(bytes.len(), data_len, "{target:?}: .data {bytes:02x?}");
        let bss = obj
            .sections
            .iter()
            .find(|s| s.name == ".bss")
            .expect(".bss");
        assert_eq!(bss.nobits_size, 24, "{target:?}: .bss");
        let stray: Vec<usize> = (0..bytes.len())
            .filter(|&i| !written[i] && bytes[i] != 0)
            .collect();
        assert!(
            stray.is_empty(),
            "{target:?}: nonzero padding at {stray:?}: {bytes:02x?}"
        );
    }
}
