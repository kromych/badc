use super::*;
use crate::badc_backend::linker::object::parse_native_elf;
use crate::badc_codegen::test_targets::{native_target_enabled, test_elf_target};
use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};

use crate::badc_codegen::elf_reloc_types::{
    R_AARCH64_CONDBR19, R_AARCH64_LD_PREL_LO19, R_AARCH64_TSTBR14, R_X86_64_32S,
};

/// A relocation site with no containing object, for exercising a
/// patcher directly.
/// An object carrying nothing, for a test that fills in one aspect.
fn blank_object(machine: NativeMachine) -> NativeObject {
    NativeObject::empty(machine)
}

fn site(machine: NativeMachine, rtype: u32, offset: u64) -> RelocSite<'static> {
    RelocOrigin::merged(".text").at(machine, rtype, "gfar", offset)
}

/// A Mach-O input's unwind tables reach the merged streams: an imported
/// personality routine through the import's slot, one another unit
/// defines through a `.data` slot an `__eh_frame` field shares.
#[test]
fn unwind_tables_reach_the_merged_streams() {
    use crate::badc_backend::linker::object::{
        CompactUnwindEntry, EhFrameInput, EhFrameInputField,
    };
    let sym = |name: &str, section, value| NativeSymbol {
        name: name.into(),
        section,
        value,
        size: 0,
        binding: 1,
        kind: 2,
        visibility: 0,
        input_section: None,
    };
    let ret4: Vec<u8> = [0xd65f_03c0u32; 4]
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    let mut lib = blank_object(NativeMachine::Aarch64);
    lib.text = ret4.clone();
    lib.symbols = alloc::vec![
        sym("", NativeSymSection::Undef, 0),
        sym("my_personality", NativeSymSection::Text, 0),
    ];
    let mut a = blank_object(NativeMachine::Aarch64);
    a.text = [ret4.clone(), ret4].concat();
    a.rodata = alloc::vec![0; 16];
    a.symbols = alloc::vec![
        sym("", NativeSymSection::Undef, 0),
        sym("f", NativeSymSection::Text, 0),
        sym("g", NativeSymSection::Text, 0x10),
        sym("__gxx_personality_v0", NativeSymSection::Undef, 0),
        sym("my_personality", NativeSymSection::Undef, 0),
        sym("table", NativeSymSection::RoData, 0),
    ];
    let entry = |text_offset, personality, lsda| CompactUnwindEntry {
        text_offset,
        encoding: 0x0400_0000,
        personality: Some((personality, 0)),
        lsda,
    };
    a.compact_unwind = alloc::vec![entry(0, 3, Some((5, 8))), entry(0x10, 4, None)];
    a.eh_frame = Some(EhFrameInput {
        bytes: alloc::vec![0; 32],
        fields: alloc::vec![
            EhFrameInputField {
                offset: 8,
                width: 8,
                target: (2, 4),
                got: false,
            },
            EhFrameInputField {
                offset: 16,
                width: 4,
                target: (4, 0),
                got: true,
            },
        ],
        fdes: alloc::vec![0],
    });
    let objs = [lib, a];
    let merged = link_native_objects_with_shared_libs(&objs, true, &[]).expect("link");
    let at = |name: &str| merged.defined[name].value;
    let import = merged
        .imports
        .iter()
        .position(|n| n == "__gxx_personality_v0")
        .expect("the imported routine");
    let slot = match merged.compact_unwind[1].personality {
        Some(PointerSlot::Data(slot)) => slot,
        other => panic!("the defined routine's slot: {other:?}"),
    };
    assert_eq!(
        merged.compact_unwind,
        [
            CompactUnwind {
                text_offset: at("f"),
                encoding: 0x0400_0000,
                personality: Some(PointerSlot::Import(import)),
                lsda: Some(at("table") + 8),
            },
            CompactUnwind {
                text_offset: at("g"),
                encoding: 0x0400_0000,
                personality: Some(PointerSlot::Data(slot)),
                lsda: None,
            },
        ]
    );
    assert!(
        merged.data_abs_relocs.iter().any(|r| r.slot_offset == slot
            && matches!(r.target, MergedTarget::Text(t) if t as u64 == at("my_personality"))),
        "the slot holds the routine's address"
    );
    let block = &merged.eh_frame[0];
    assert_eq!(
        block.fields.iter().map(|f| f.target).collect::<Vec<_>>(),
        [
            EhFrameTarget::Text(at("g") + 4),
            EhFrameTarget::Slot(PointerSlot::Data(slot)),
        ]
    );
    assert_eq!(block.fdes, [(0, at("g") + 4)]);
}

/// The fold keeps one copy of each distinct string and maps every
/// unit-local offset onto it, interior and out-of-range included.
#[test]
fn debug_str_fold_shares_one_copy_of_each_string() {
    let a: &[u8] = b"\0int\0Shape\0";
    let b: &[u8] = b"\0Shape\0width\0";
    let empty: &[u8] = b"";
    let fold = DebugStrFold::from_blobs([a, b, empty].into_iter());
    assert_eq!(fold.at(0, 0), 0, "the empty string sits at 0");
    assert_eq!(fold.at(1, 0), 0);
    assert_eq!(fold.at(0, 1), 1, "`int` follows it");
    assert_eq!(fold.at(0, 5), 5, "`Shape` follows `int`");
    assert_eq!(fold.at(1, 1), 5, "the second unit shares that copy");
    assert_eq!(fold.at(1, 7), 11, "`width` is the only new string");
    assert_eq!(fold.at(0, 6), 6, "an interior offset names the tail");
    assert_eq!(fold.at(0, 11), 0, "past the blob names nothing");
    assert_eq!(fold.at(2, 0), 0, "a unit with no pool names nothing");
    assert_eq!(fold.at(9, 0), 0, "nor does an out-of-range unit");
    assert_eq!(fold.into_bytes(), b"\0int\0Shape\0width\0");
}

/// Reference words GNU ld 2.46.1 wrote for
/// `b.eq gfar` / `ldr x0, gfar` / `tbz x1, #3, gfar` at
/// `.text` 0x400000 with `gfar` at 0x400010, taken from
/// `objdump -s -j .text`. Each patcher must reproduce them from
/// the same `S + A` and `P`.
#[test]
fn aarch64_pcrel_patchers_match_gnu_ld() {
    // (rtype, site offset, unpatched word, ld's word)
    let cases: &[(u32, usize, u32, u32)] = &[
        (R_AARCH64_CONDBR19, 0x0, 0x5400_0000, 0x5400_0080),
        (R_AARCH64_LD_PREL_LO19, 0x4, 0x5800_0000, 0x5800_0060),
        (R_AARCH64_TSTBR14, 0x8, 0x3618_0001, 0x3618_0041),
        (R_AARCH64_CALL26, 0xc, 0x9400_0000, 0x9400_0001),
    ];
    for &(rtype, off, before, want) in cases {
        let mut text = alloc::vec![0u8; 0x20];
        text[off..off + 4].copy_from_slice(&before.to_le_bytes());
        patch_aarch64_pcrel(
            &mut text,
            off,
            0x10,
            &site(NativeMachine::Aarch64, rtype, off as u64),
        )
        .expect("an in-range displacement patches");
        let got = u32::from_le_bytes(text[off..off + 4].try_into().unwrap());
        assert_eq!(
            got,
            want,
            "{} wrote {got:#010x}, GNU ld wrote {want:#010x}",
            reloc_desc(NativeMachine::Aarch64, rtype),
        );
    }
}

/// A local-exec load / store takes its offset's bits `[11:0]` scaled by the
/// access size (AAELF64 `TLSLE_LDST<n>_TPREL_LO12_NC`); a misaligned one fails.
#[test]
fn aarch64_tprel_load_store_scales_its_offset() {
    use crate::badc_codegen::elf_reloc_types::R_AARCH64_TLSLE_LDST32_TPREL_LO12_NC;
    let ldr = 0xB940_0109u32; // ldr w9, [x8]
    let s = site(
        NativeMachine::Aarch64,
        R_AARCH64_TLSLE_LDST32_TPREL_LO12_NC,
        0,
    );
    let mut text = ldr.to_le_bytes().to_vec();
    apply_tprel_reloc(&mut text, 0, 0x1234, &s).expect("aligned offset");
    let word = u32::from_le_bytes(text[..4].try_into().unwrap());
    assert_eq!(word, ldr | ((0x234 / 4) << 10));
    let mut text = ldr.to_le_bytes().to_vec();
    assert!(apply_tprel_reloc(&mut text, 0, 0x1236, &s).is_err());
}

/// `R_AARCH64_ADR_PREL_LO21` splits its displacement across immlo
/// and immhi; the patcher must agree with the shared `adr` encoder
/// for a byte-granular target, and reject one past +-1 MiB.
#[test]
fn aarch64_adr_patcher_matches_the_shared_encoder() {
    use crate::badc_codegen::aarch64::encode::{Reg, enc_adr};
    for disp in [0x10i32, -0x24, (1 << 20) - 1, -(1 << 20)] {
        let mut text = alloc::vec![0u8; 4];
        text[..4].copy_from_slice(&enc_adr(Reg(7), 0).word.to_le_bytes());
        apply_reloc(
            &mut text,
            0,
            disp as i64,
            &site(NativeMachine::Aarch64, R_AARCH64_ADR_PREL_LO21, 0),
        )
        .expect("an in-range displacement patches");
        let got = u32::from_le_bytes(text[..4].try_into().unwrap());
        assert_eq!(got, enc_adr(Reg(7), disp).word, "disp {disp:#x}");
    }
    let mut text = alloc::vec![0u8; 4];
    text[..4].copy_from_slice(&enc_adr(Reg(7), 0).word.to_le_bytes());
    apply_reloc(
        &mut text,
        0,
        1 << 20,
        &site(NativeMachine::Aarch64, R_AARCH64_ADR_PREL_LO21, 0),
    )
    .expect_err("a displacement past +-1 MiB is a link error");
}

/// GNU ld reports `relocation truncated to fit` at 0x40000 for
/// TSTBR14 and at 0x110000 for CONDBR19 / LD_PREL_LO19, and links
/// both without complaint one unit inside the field's range.
#[test]
fn aarch64_pcrel_range_checks_match_gnu_ld() {
    // (rtype, first rejected displacement)
    let cases: &[(u32, i64)] = &[
        (R_AARCH64_TSTBR14, 1 << 15),
        (R_AARCH64_CONDBR19, 1 << 20),
        (R_AARCH64_LD_PREL_LO19, 1 << 20),
        (R_AARCH64_CALL26, 1 << 27),
    ];
    for &(rtype, limit) in cases {
        let mut text = alloc::vec![0u8; 8];
        let s = site(NativeMachine::Aarch64, rtype, 0);
        patch_aarch64_pcrel(&mut text, 0, limit - 4, &s)
            .unwrap_or_else(|e| panic!("{limit:#x}-4 is in range: {e}"));
        patch_aarch64_pcrel(&mut text, 0, -limit, &s)
            .unwrap_or_else(|e| panic!("-{limit:#x} is in range: {e}"));
        let over = patch_aarch64_pcrel(&mut text, 0, limit, &s)
            .expect_err("a displacement past the field's range is a link error");
        assert!(
            alloc::format!("{over}").contains("relocation truncated to fit"),
            "range diagnostic must read like GNU ld's: {over}"
        );
        patch_aarch64_pcrel(&mut text, 0, -limit - 4, &s)
            .expect_err("a displacement past the field's negative range is a link error");
        patch_aarch64_pcrel(&mut text, 0, 2, &s)
            .expect_err("an unaligned displacement has no encoding");
    }
}

/// A `.long x - .` / `.quad x - .` word inside `.text`. GNU ld
/// 2.46.1 wrote `2c 00 10 00` and `28 00 10 00 00 00 00 00` for
/// `gdata` at 0x500030 with the words at 0x400004 and 0x400008.
#[test]
fn aarch64_pcrel_data_words_match_gnu_ld() {
    use crate::badc_codegen::elf_reloc_types::{R_AARCH64_PREL32, R_AARCH64_PREL64};
    let mut text = alloc::vec![0u8; 0x20];
    let s32 = site(NativeMachine::Aarch64, R_AARCH64_PREL32, 4);
    apply_reloc(&mut text, 4, 0x10_0030, &s32).expect("PREL32 in text applies");
    assert_eq!(text[4..8], [0x2c, 0x00, 0x10, 0x00]);
    let s64 = site(NativeMachine::Aarch64, R_AARCH64_PREL64, 8);
    apply_reloc(&mut text, 8, 0x10_0030, &s64).expect("PREL64 in text applies");
    assert_eq!(
        text[8..16],
        [0x28, 0x00, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00]
    );
    // AAELF64 checks PREL32 as `-2^31 <= X < 2^32`.
    apply_reloc(&mut text, 4, 0x1_0000_0004, &s32)
        .expect_err("a displacement past 32 bits is a link error");
}

/// An unsupported type names the ABI type, the symbol and the
/// containing object, and is a link error rather than an internal
/// one.
#[test]
fn unsupported_type_names_the_type_symbol_and_object() {
    use crate::badc_backend::linker::object::InputSection;
    let sections = alloc::vec![InputSection {
        name: ".init.text".to_string(),
        family: SectionFamily::Text,
        offset: 0,
        size: 0x40,
        align: 4,
        literals: None,
        retain: false,
    }];
    let origin = RelocOrigin::in_input("image.o", &sections, SectionFamily::Text);
    // R_AARCH64_MOVW_PREL_G0 has no patcher in the native path.
    let e = origin
        .at(NativeMachine::Aarch64, 287, "entry", 0x30)
        .unsupported();
    assert_eq!(
        alloc::format!("{e}"),
        "error: image.o(.init.text+0x30): unsupported R_AARCH64_MOVW_PREL_G0 (287) \
             against symbol `entry` [B6012] [relocation]"
    );
}

/// One output section takes every contribution of its name: a read-only
/// one and a relocated one land together in the relocated region,
/// rather than an extent spanning both regions and what lies between.
#[test]
fn a_named_section_with_read_only_and_relocated_parts_is_one_region() {
    use crate::badc_backend::linker::object::{InputSection, NativeSymbol};
    let sec = |name: &str, family, offset, size| InputSection {
        name: name.to_string(),
        family,
        offset,
        size,
        align: 8,
        literals: None,
        retain: false,
    };
    let sym = |name: &str, section| NativeSymbol {
        name: name.to_string(),
        section,
        value: 0,
        size: 8,
        binding: 1,
        kind: 1,
        visibility: 0,
        input_section: None,
    };
    let mut a = NativeObject::empty(NativeMachine::X86_64);
    a.rodata = alloc::vec![0x11; 8];
    a.sections = alloc::vec![sec("grp", SectionFamily::RoData, 0, 8)];
    a.symbols = alloc::vec![sym("a_part", NativeSymSection::RoData)];
    let mut b = NativeObject::empty(NativeMachine::X86_64);
    b.rodata = alloc::vec![0x22; 64];
    b.relro = alloc::vec![0x33; 8];
    b.sections = alloc::vec![
        sec(".rodata", SectionFamily::RoData, 0, 64),
        sec("grp", SectionFamily::RelRo, 0, 8),
    ];
    b.symbols = alloc::vec![sym("b_part", NativeSymSection::RelRo)];
    let merged = link_native_objects(&[a, b]).expect("link");
    let grp = (merged.named_sections.iter())
        .find(|n| n.name == "grp")
        .expect("grp");
    assert!(grp.size <= 24, "{grp:?}");
    let relro = merged.data_ro_len as u64..merged.data_relro_len as u64;
    for name in ["a_part", "b_part"] {
        let at = merged.defined[name].value;
        assert!(relro.contains(&at) && (grp.offset..grp.offset + grp.size).contains(&at));
    }
    let at = merged.defined["a_part"].value as usize;
    assert_eq!(merged.data[at..at + 8], [0x11; 8]);
}

/// A section symbol has no name of its own; a diagnostic names the
/// input section it stands for.
#[test]
fn a_section_symbol_is_named_by_its_section_in_a_diagnostic() {
    use crate::badc_backend::linker::object::{InputSection, NativeSymbol};
    let sec = |name: &str, family, offset, size| InputSection {
        name: name.to_string(),
        family,
        offset,
        size,
        align: 8,
        literals: None,
        retain: false,
    };
    let sections = alloc::vec![
        sec(".text", SectionFamily::Text, 0, 0x40),
        sec(".rodata", SectionFamily::RoData, 0, 0),
        sec(".rodata.jump_tables", SectionFamily::RoData, 0, 0x40),
        sec(".rodata.str1.1", SectionFamily::RoData, 0x40, 0x10),
        sec(".tbss", SectionFamily::Tbss, 0, 8),
    ];
    let sym = |name: &str, section, value, kind| NativeSymbol {
        name: name.to_string(),
        section,
        value,
        size: 0,
        binding: 0,
        kind,
        visibility: 0,
        input_section: None,
    };
    let origin = RelocOrigin::in_input("t.o", &sections, SectionFamily::Text);
    for (s, want) in [
        (
            sym("", NativeSymSection::RoData, 0, STT_SECTION),
            ".rodata.jump_tables",
        ),
        (
            sym("", NativeSymSection::RoData, 0x40, STT_SECTION),
            ".rodata.str1.1",
        ),
        (sym("", NativeSymSection::Tls, 0, STT_SECTION), ".tbss"),
        (sym("f", NativeSymSection::Text, 0, STT_FUNC), "f"),
    ] {
        assert_eq!(origin.symbol_name(&s), want);
    }
    let s = sym("", NativeSymSection::RoData, 0, STT_SECTION);
    let site = origin.at(
        NativeMachine::X86_64,
        R_X86_64_32S,
        origin.symbol_name(&s),
        0xd,
    );
    assert_eq!(
        alloc::format!("{}", site.absolute_in_pie(false)),
        "error: t.o(.text+0xd): R_X86_64_32S (11) against symbol `.rodata.jump_tables` can \
             not be used when making a position-independent executable: the reference needs an \
             absolute address, which no load address supplies [B6012] [relocation]"
    );
}

/// An absolute form in a position-independent image is refused on
/// the reference, not on a missing patcher, and names the output
/// kind.
#[test]
fn an_absolute_in_a_pie_names_the_constraint_and_the_output_kind() {
    let origin = RelocOrigin::in_named_section("t.o", ".text");
    let site = origin.at(NativeMachine::X86_64, R_X86_64_32S, "per_slot_base", 0x4);
    assert_eq!(
        alloc::format!("{}", site.absolute_in_pie(false)),
        "error: t.o(.text+0x4): R_X86_64_32S (11) against symbol `per_slot_base` can not \
             be used when making a position-independent executable: the reference needs an \
             absolute address, which no load address supplies [B6012] [relocation]"
    );
    assert_eq!(
        alloc::format!("{}", site.absolute_in_pie(true)),
        "error: t.o(.text+0x4): R_X86_64_32S (11) against symbol `per_slot_base` can not \
             be used when making a shared object: the reference needs an absolute address, \
             which no load address supplies [B6012] [relocation]"
    );
}

/// Single-TU link: `main` + a helper in the same source.
/// Exercises the section-concat + symbol-table population
/// path. Cross-unit symbol resolution lands once the
/// compile path drops the "must define main" check for
/// `OutputKind::Relocatable` builds (currently
/// `Compiler::compile()` errors without a main; the
/// per-TU compile-then-link surface is a separate task).
#[test]
fn single_unit_link_records_defined_symbols() {
    let target = test_elf_target();
    let mut opts = NativeOptions::new().with_debug_info(false);
    opts.output_kind = OutputKind::Relocatable;
    let obj = compile_native(
        "int helper(void){return 7;}\nint main(void){return helper();}\n",
        target,
        opts,
    );
    let merged = link_native_objects(&[obj]).expect("link");
    let helper = merged
        .defined
        .get("helper")
        .expect("helper symbol in merged defined table");
    assert!(matches!(helper.section, NativeSymSection::Text));
    assert!(helper.size > 0);
    let main_sym = merged
        .defined
        .get("main")
        .expect("main symbol in merged defined table");
    assert!(matches!(main_sym.section, NativeSymSection::Text));
    // Sanity: every pending import resolves to a real
    // import slot or is parked as a data ref
    // (`usize::MAX`).
    for p in &merged.pending_imports {
        assert!(
            p.import_index == usize::MAX || p.import_index < merged.imports.len(),
            "pending import index {} out of range",
            p.import_index,
        );
    }
}

/// Cross-TU call resolves at link time. `b.c` defines
/// `helper`; `a.c` extern-declares it and calls. After
/// `link_native_objects`, the `bl 0x0` placeholder in a's
/// `.text` has its imm26 patched to reach b's `helper`
/// body at the merged offset, and `helper` no longer parks
/// in `pending_imports`. Pins the end-to-end relocatable
/// path: codegen emits the placeholder + reloc, reader
/// surfaces the UNDEF symbol, link pass resolves in place.
#[cfg(badc_aarch64)]
#[test]
fn cross_unit_call_resolves_to_defined_symbol() {
    let target = Target::LinuxAarch64;
    let mut opts = NativeOptions::new().with_debug_info(false);
    opts.output_kind = OutputKind::Relocatable;
    let copts = crate::CompileOptions::default().with_no_entry_point(true);

    let a = compile_native_with(
        "int helper(void); int caller(void){return helper();}\n",
        target,
        opts.clone(),
        copts.clone(),
    );
    let b = compile_native_with("int helper(void){return 7;}\n", target, opts, copts);

    // Snapshot a.o's text for a before-vs-after compare on
    // the patch site.
    let a_text_before = a.text.clone();
    let helper_call_site = a
        .text_relocs
        .iter()
        .find(|r| {
            a.symbols
                .get(r.sym_idx)
                .map(|s| s.name == "helper")
                .unwrap_or(false)
        })
        .map(|r| r.offset as usize)
        .expect("a.o should carry a CALL26 reloc against helper");
    let placeholder = u32::from_le_bytes(
        a_text_before[helper_call_site..helper_call_site + 4]
            .try_into()
            .unwrap(),
    );
    assert_eq!(
        placeholder & 0x03ff_ffff,
        0,
        "expected bl placeholder's imm26 to be zero pre-link",
    );

    let merged = link_native_objects(&[a, b]).expect("link");
    let helper_def = merged
        .defined
        .get("helper")
        .expect("helper landed in merged defined table");
    assert!(matches!(helper_def.section, NativeSymSection::Text));

    // Every reloc against `helper` in the merged image
    // should have been resolved in place; nothing parks in
    // `pending_imports` with `helper` as its target.
    for p in &merged.pending_imports {
        let name = &merged.imports[p.import_index];
        assert_ne!(
            name, "helper",
            "expected helper reloc to resolve in place, but it parked as import",
        );
    }

    // Post-link the imm26 should reach helper_def.value
    // from helper_call_site. Decode + compare.
    let patched = u32::from_le_bytes(
        merged.text[helper_call_site..helper_call_site + 4]
            .try_into()
            .unwrap(),
    );
    let imm26 = patched & 0x03ff_ffff;
    let words = if imm26 & (1 << 25) != 0 {
        (imm26 | 0xfc00_0000) as i32 as i64
    } else {
        imm26 as i64
    };
    let resolved = helper_call_site as i64 + (words << 2);
    assert_eq!(
        resolved as u64, helper_def.value,
        "post-link bl should reach helper at 0x{:x}, got 0x{resolved:x}",
        helper_def.value,
    );
}

/// Where the loader binds data slots, a static pointer to a libc function
/// is relocated against the import's own symbol, not a forwarding body,
/// and the link leaves it to the writer without a call stub; an ELF
/// executable placed at its link address holds the stub instead, which it
/// publishes as the import's address.
#[test]
fn a_static_pointer_to_a_libc_function_names_the_import() {
    for (target, symbol) in [
        (Target::MacOSAarch64, "_puts"),
        (Target::LinuxX64, "puts"),
        (Target::LinuxAarch64, "puts"),
    ] {
        if !native_target_enabled(target) {
            continue;
        }
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        // The unit's `.eh_frame` relocates against its text.
        opts.unwind_tables = false;
        let obj = compile_native_with(
            "#include <stdio.h>\nint (*fp)(const char *) = puts;\n\
                 int main(void) { return fp == 0; }\n",
            target,
            opts,
            crate::CompileOptions::default(),
        );
        let slots: Vec<&str> = (obj.data_relocs.iter().chain(&obj.relro_relocs))
            .map(|r| obj.symbols[r.sym_idx].name.as_str())
            .collect();
        assert_eq!(slots, [symbol], "{target:?}");
        assert!(
            !obj.symbols
                .iter()
                .any(|s| s.section == NativeSymSection::Text && s.name.contains("puts")),
            "{target:?}: no forwarding body: {:?}",
            obj.symbols
        );
        let objs = [obj];
        let mut merged = link_native_objects(&objs).expect("link");
        assert_eq!(merged.data_import_refs.len(), 1, "{target:?}");
        let stubs = emit_plt_for(&mut merged, target, false).expect("plt");
        assert_eq!(merged.data_import_refs.len(), 1, "{target:?}: left to bind");
        assert!(
            stubs.is_empty(),
            "{target:?}: no stub for an import nothing calls"
        );
        if target != Target::MacOSAarch64 {
            let mut placed = link_native_objects(&objs).expect("link");
            let stubs = emit_plt_for(&mut placed, target, true).expect("plt");
            assert!(placed.data_import_refs.is_empty(), "{target:?}");
            assert_eq!(stubs.len(), 1, "{target:?}");
            assert_eq!(
                placed.stub_address_imports.iter().collect::<Vec<_>>(),
                [&stubs[0].import_index],
                "{target:?}"
            );
        }
    }
}

/// An otherwise-undefined reference resolves against a shared
/// library's exports: the executable link succeeds instead of
/// erroring, the symbol becomes a load-time import, and the
/// library is recorded as a DT_NEEDED dependency by its SONAME.
#[test]
fn shared_library_data_object_resolves_as_data_import() {
    // A reference to a shared library's data object (a `STT_OBJECT`
    // export) must resolve to the object's address through the GOT --
    // a slot read -- not to a PLT stub, whose bytes are code. The
    // `data_exports` set drives this: it marks the site the way a
    // `#pragma binding(data ...)` local's is marked, so the PLT pass
    // skips a call stub for it.
    let target = test_elf_target();
    let mut opts = NativeOptions::new().with_debug_info(false);
    opts.output_kind = OutputKind::Relocatable;
    let copts = crate::CompileOptions::default().with_no_entry_point(true);
    let src = "extern unsigned short tbl[]; int f(void){ return tbl[3]; }\n";
    let obj = compile_native_with(src, target, opts, copts);

    let names = |n: &str| core::iter::once(alloc::string::String::from(n)).collect();
    let lib = SharedLibrary {
        soname: alloc::string::String::from("libext.so.1"),
        machine: obj.machine,
        exports: names("tbl"),
        slot_exports: Default::default(),
        data_exports: names("tbl"),
        tls_exports: Default::default(),
        object_sizes: Default::default(),
        export_symbols: alloc::collections::BTreeMap::new(),
        export_versions: alloc::collections::BTreeMap::new(),
        from_image: true,
        load: Default::default(),
        export_ordinals: Default::default(),
        export_hints: Default::default(),
        references: Default::default(),
        protected_exports: Default::default(),
    };
    let merged = link_native_objects_with_shared_libs(&[obj], false, &[lib])
        .expect("link resolves the data object against the shared library");
    let idx = merged
        .imports
        .iter()
        .position(|n| n == "tbl")
        .expect("tbl recorded as an import");
    assert!(
        merged
            .pending_imports
            .iter()
            .filter(|p| p.import_index == idx)
            .all(|p| p.slot_load),
        "a shared-library data object must route as a slot read, not a call stub",
    );
}

/// A shared library's unresolved function is a load-time import the
/// loader's global scope resolves on ELF; a PE import names its DLL,
/// so a DLL link reports the same reference undefined.
#[test]
fn a_dll_link_reports_a_reference_no_library_supplies() {
    let src = "int host_fn(void);\nint f(void) { return host_fn(); }\n";
    for target in [
        test_elf_target(),
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        if !native_target_enabled(target) {
            continue;
        }
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        let copts = crate::CompileOptions::default().with_no_entry_point(true);
        let obj = compile_native_with(src, target, opts, copts);
        let link = LinkOptions {
            allow_undefined: true,
            shared: true,
            format: target.binary_format(),
            ..Default::default()
        };
        let got = link_native_objects_with(core::slice::from_ref(&obj), &[], &link);
        if target.binary_format() == BinaryFormat::Pe {
            let err = got.err().map(|e| e.to_string()).unwrap_or_default();
            assert!(
                err.contains("undefined reference to `host_fn`"),
                "{target:?}: {err}"
            );
        } else {
            assert!(got.expect("ELF admits it").flat_imports.contains("host_fn"));
        }
    }
}

/// A shared library's own undefined references: the host supplies
/// both at load time, so both become imports, but only the call gets
/// a stub. A stub for the data symbol would leave every read of it
/// returning the stub's instruction bytes.
#[test]
fn shared_library_undefined_data_reference_takes_no_call_stub() {
    let src = "extern int host_var;\nextern int host_fn(void);\n\
                   int read_var(void) { return host_var; }\n\
                   int call_fn(void) { return host_fn(); }\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        if !native_target_enabled(target) {
            continue;
        }
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        let copts = crate::CompileOptions::default().with_no_entry_point(true);
        let obj = compile_native_with(src, target, opts, copts);
        let mut merged = link_native_objects_with_options(&[obj], true)
            .expect("a shared library admits both undefined references");
        let idx = |n: &str| {
            merged
                .imports
                .iter()
                .position(|i| i == n)
                .unwrap_or_else(|| panic!("{target:?}: {n} recorded as an import"))
        };
        let (data, code) = (idx("host_var"), idx("host_fn"));
        // `(sites reading the slot, sites branching)` per import.
        let sites = |i: usize| -> (usize, usize) {
            let mut counts = (0usize, 0usize);
            for p in merged
                .pending_imports
                .iter()
                .filter(|p| p.import_index == i)
            {
                if p.slot_load {
                    counts.0 += 1;
                } else {
                    counts.1 += 1;
                }
            }
            counts
        };
        let (data_reads, data_branches) = sites(data);
        assert!(
            data_reads > 0 && data_branches == 0,
            "{target:?}: every site of an undefined data reference reads its slot, \
                 got {data_reads} read(s) and {data_branches} branch(es)",
        );
        let (code_reads, code_branches) = sites(code);
        assert!(
            code_branches > 0 && code_reads == 0,
            "{target:?}: a call site branches, got {code_reads} read(s) and \
                 {code_branches} branch(es)",
        );
        let plt = emit_plt_for(&mut merged, target, false).expect("plt pass");
        assert!(
            plt.iter().all(|t| t.import_index != data),
            "{target:?}: the data import must get no call stub",
        );
        assert!(
            plt.iter().any(|t| t.import_index == code),
            "{target:?}: the call must get a stub",
        );
    }
}

#[test]
fn shared_library_export_resolves_undefined_reference() {
    let target = test_elf_target();
    let mut opts = NativeOptions::new().with_debug_info(false);
    opts.output_kind = OutputKind::Relocatable;
    let copts = crate::CompileOptions::default().with_no_entry_point(true);
    let src = "int ext_fn(void); int caller(void){ return ext_fn(); }\n";
    let caller = compile_native_with(src, target, opts.clone(), copts.clone());

    // With no provider, an executable link rejects the reference.
    let unresolved = compile_native_with(src, target, opts, copts);
    let err = link_native_objects(&[unresolved]).unwrap_err();
    assert!(
        alloc::format!("{err}").contains("ext_fn"),
        "expected an undefined-reference error naming ext_fn, got {err}",
    );

    // A shared library that exports it turns the reference into a
    // load-time import and records the library as DT_NEEDED.
    let lib = SharedLibrary {
        soname: alloc::string::String::from("libext.so.1"),
        machine: caller.machine,
        exports: core::iter::once(alloc::string::String::from("ext_fn")).collect(),
        slot_exports: Default::default(),
        data_exports: alloc::collections::BTreeSet::new(),
        tls_exports: Default::default(),
        object_sizes: Default::default(),
        export_symbols: alloc::collections::BTreeMap::new(),
        export_versions: alloc::collections::BTreeMap::new(),
        from_image: true,
        load: Default::default(),
        export_ordinals: Default::default(),
        export_hints: Default::default(),
        references: Default::default(),
        protected_exports: Default::default(),
    };
    let merged = link_native_objects_with_shared_libs(&[caller], false, &[lib])
        .expect("link resolves ext_fn against the shared library");
    assert!(
        merged.dylibs.iter().any(|d| d == "libext.so.1"),
        "DT_NEEDED should include the shared library, got {:?}",
        merged.dylibs,
    );
    assert!(
        merged.imports.iter().any(|n| n == "ext_fn"),
        "ext_fn should be recorded as a runtime import",
    );
}

/// A file-scope function-pointer table entry naming a shared-library
/// import (`static fn t = ext_fn;`, an address-of-import static
/// initializer) links instead of erroring, and the PLT pass turns the
/// data slot into a
/// stub-targeting DataAbsReloc so the slot holds a valid pointer.
#[cfg(badc_aarch64)]
#[test]
fn shared_library_function_pointer_in_data_resolves_via_stub() {
    let target = Target::LinuxAarch64;
    let mut opts = NativeOptions::new().with_debug_info(false);
    opts.output_kind = OutputKind::Relocatable;
    let copts = crate::CompileOptions::default().with_no_entry_point(true);
    let src = "int ext_fn(void);\n\
                   int (*tbl)(void) = ext_fn;\n\
                   int use_tbl(void){ return tbl != 0; }\n";
    let obj = compile_native_with(src, target, opts, copts);
    let lib = SharedLibrary {
        soname: alloc::string::String::from("libext.so.1"),
        machine: NativeMachine::Aarch64,
        exports: core::iter::once(alloc::string::String::from("ext_fn")).collect(),
        slot_exports: Default::default(),
        data_exports: alloc::collections::BTreeSet::new(),
        tls_exports: Default::default(),
        object_sizes: Default::default(),
        export_symbols: alloc::collections::BTreeMap::new(),
        export_versions: alloc::collections::BTreeMap::new(),
        from_image: true,
        load: Default::default(),
        export_ordinals: Default::default(),
        export_hints: Default::default(),
        references: Default::default(),
        protected_exports: Default::default(),
    };
    let mut merged = link_native_objects_with_shared_libs(&[obj], false, &[lib])
        .expect("a data reference to a shared-library import must link");
    assert!(
        !merged.data_import_refs.is_empty(),
        "the function pointer in data should be recorded as a data import",
    );
    let before = merged.data_abs_relocs.len();
    let _ = emit_aarch64_plt(&mut merged, DataImportSlots::Stub).expect("plt pass");
    assert!(
        merged.data_abs_relocs.len() > before,
        "the PLT pass should emit a stub-targeting DataAbsReloc for the data import",
    );
}

/// A `b <target>` tail call (R_AARCH64_JUMP26, type 282, emitted by
/// other toolchains' objects) patches its 26-bit branch immediate
/// exactly like a `bl` CALL26, rather than erroring as an
/// unimplemented relocation.
#[test]
fn jump26_reloc_patches_branch_immediate() {
    let mut text = alloc::vec![0u8; 0x40];
    // Branch from offset 0 to offset 0x20: imm26 = 0x20 >> 2 = 8.
    apply_reloc(
        &mut text,
        0,
        0x20,
        &site(NativeMachine::Aarch64, R_AARCH64_JUMP26, 0),
    )
    .expect("JUMP26 must be an implemented relocation");
    let instr = u32::from_le_bytes(text[0..4].try_into().unwrap());
    assert_eq!(
        instr & 0x03ff_ffff,
        8,
        "JUMP26 imm26 should encode the 0x20-byte forward branch",
    );
}

/// Linking the same TU twice triggers the duplicate-
/// definition guard: every `STB_GLOBAL` defined symbol
/// (main, helper, ...) appears in both objects.
#[test]
fn duplicate_global_definition_errors() {
    let target = test_elf_target();
    let mut opts = NativeOptions::new().with_debug_info(false);
    opts.output_kind = OutputKind::Relocatable;
    let a = compile_native("int main(void){return 0;}\n", target, opts.clone());
    let b = compile_native("int main(void){return 0;}\n", target, opts);
    let err = link_native_objects(&[a, b]).unwrap_err();
    assert!(
        err.to_string().contains("multiple definition of"),
        "unexpected error: {err}",
    );
}

/// `emit_x86_64_plt` materializes one trampoline per
/// unique import the merged image reaches for, then
/// patches each call site's disp32 to reach its
/// trampoline. Pins the shape: one `printf` import + one
/// `puts` import => two trampolines past the original
/// `.text` payload, each starting with `FF 25` (jmp
/// qword ptr [rip + disp32]).
#[cfg(badc_x86_64)]
#[test]
fn emit_x86_64_plt_materializes_one_trampoline_per_import() {
    let target = Target::LinuxX64;
    let mut opts = NativeOptions::new().with_debug_info(false);
    opts.output_kind = OutputKind::Relocatable;
    let copts = crate::CompileOptions::default().with_no_entry_point(true);
    // `#include <stdio.h>` brings printf + puts into the
    // imports table even though only one is called;
    // calling both pins the trampoline emit for both.
    let a = compile_native_with(
        "#include <stdio.h>\nint hello(void) { return printf(\"hi\\n\") + puts(\"bye\"); }\n",
        target,
        opts,
        copts,
    );
    let mut merged = link_native_objects(&[a]).expect("link");
    let text_pre = merged.text.len();
    let pending_pre = merged.pending_imports.len();
    assert!(
        pending_pre >= 2,
        "expected at least two pending imports (printf + puts), got {pending_pre}",
    );

    let trampolines = emit_x86_64_plt(&mut merged, DataImportSlots::Stub).expect("plt");
    assert!(
        trampolines.len() >= 2,
        "expected >= 2 trampolines for printf + puts, got {}",
        trampolines.len(),
    );
    // Every PLT-resolvable pending import got lowered to a
    // trampoline; only `<data-ref>` parks (import_index ==
    // usize::MAX, surfaced by `park_data_ref`) remain.
    for r in &merged.pending_imports {
        assert_eq!(
            r.import_index,
            usize::MAX,
            "emit_x86_64_plt should drain every non-data-ref pending import",
        );
    }
    // Trampolines are appended past the original text.
    for t in &trampolines {
        assert!(
            t.text_offset >= text_pre,
            "trampoline @ {:#x} should sit past original text end {:#x}",
            t.text_offset,
            text_pre,
        );
        // Each trampoline starts with `FF 25` (JMP qword
        // ptr [rip + disp32]).
        assert_eq!(
            &merged.text[t.text_offset..t.text_offset + 2],
            &[0xFF, 0x25],
            "trampoline @ {:#x} prologue mismatch",
            t.text_offset,
        );
        // The disp32 is still zero (writer patches it).
        assert_eq!(
            u32::from_le_bytes(
                merged.text[t.text_offset + 2..t.text_offset + 6]
                    .try_into()
                    .unwrap(),
            ),
            0,
            "trampoline @ {:#x} disp32 should start zero",
            t.text_offset,
        );
    }
    // Trampolines should be 16-byte aligned (alignment
    // pad lands between the original text and the first
    // trampoline).
    assert_eq!(
        trampolines[0].text_offset & 0xF,
        0,
        "first trampoline should be 16-byte aligned",
    );
}

/// Errors out cleanly on aarch64 -- that path needs an
/// adrp+ldr+br trampoline, not the x86_64 jmp shape.
#[cfg(badc_aarch64)]
#[test]
fn emit_x86_64_plt_rejects_aarch64() {
    let target = Target::LinuxAarch64;
    let mut opts = NativeOptions::new().with_debug_info(false);
    opts.output_kind = OutputKind::Relocatable;
    let copts = crate::CompileOptions::default().with_no_entry_point(true);
    let a = compile_native_with("int caller(void) { return 0; }\n", target, opts, copts);
    let mut merged = link_native_objects(&[a]).expect("link");
    let err = emit_x86_64_plt(&mut merged, DataImportSlots::Stub).unwrap_err();
    assert!(
        err.to_string().contains("X86_64"),
        "unexpected error: {err}",
    );
}

/// Aarch64 analogue of the x86_64 trampoline test. Compiles a
/// libc-using TU for Linux aarch64, runs `emit_aarch64_plt`,
/// and verifies one twelve-byte `adrp+ldr+br` trampoline per
/// unique import. `pending_imports` drains of every
/// `R_AARCH64_CALL26` reloc; data-ref parks stay.
#[cfg(badc_aarch64)]
#[test]
fn emit_aarch64_plt_materializes_one_trampoline_per_import() {
    let target = Target::LinuxAarch64;
    let mut opts = NativeOptions::new().with_debug_info(false);
    opts.output_kind = OutputKind::Relocatable;
    let copts = crate::CompileOptions::default().with_no_entry_point(true);
    let a = compile_native_with(
        "#include <stdio.h>\nint hello(void) { return printf(\"hi\\n\") + puts(\"bye\"); }\n",
        target,
        opts,
        copts,
    );
    let mut merged = link_native_objects(&[a]).expect("link");
    let text_pre = merged.text.len();
    let pending_pre = merged.pending_imports.len();
    assert!(
        pending_pre >= 2,
        "expected at least two pending imports (printf + puts), got {pending_pre}",
    );

    let trampolines = emit_aarch64_plt(&mut merged, DataImportSlots::Stub).expect("plt");
    assert!(
        trampolines.len() >= 2,
        "expected >= 2 trampolines for printf + puts, got {}",
        trampolines.len(),
    );
    for r in &merged.pending_imports {
        assert_eq!(
            r.import_index,
            usize::MAX,
            "emit_aarch64_plt should drain every non-data-ref pending import",
        );
    }
    for t in &trampolines {
        assert!(
            t.text_offset >= text_pre,
            "trampoline @ {:#x} should sit past original text end {:#x}",
            t.text_offset,
            text_pre,
        );
        let adrp = u32::from_le_bytes(
            merged.text[t.text_offset..t.text_offset + 4]
                .try_into()
                .unwrap(),
        );
        let ldr = u32::from_le_bytes(
            merged.text[t.text_offset + 4..t.text_offset + 8]
                .try_into()
                .unwrap(),
        );
        let br = u32::from_le_bytes(
            merged.text[t.text_offset + 8..t.text_offset + 12]
                .try_into()
                .unwrap(),
        );
        // adrp x16, 0 -- immhi / immlo bits stay zero.
        assert_eq!(adrp, 0x9000_0010, "trampoline @ {:#x} adrp", t.text_offset);
        // ldr x16, [x16] -- imm12 stays zero.
        assert_eq!(ldr, 0xF940_0210, "trampoline @ {:#x} ldr", t.text_offset);
        // br x16
        assert_eq!(br, 0xD61F_0200, "trampoline @ {:#x} br", t.text_offset);
    }
    assert_eq!(
        trampolines[0].text_offset & 0xF,
        0,
        "first trampoline should be 16-byte aligned",
    );
}

/// Aarch64 emitter rejects x86_64 input.
#[cfg(badc_x86_64)]
#[test]
fn emit_aarch64_plt_rejects_x86_64() {
    let target = Target::LinuxX64;
    let mut opts = NativeOptions::new().with_debug_info(false);
    opts.output_kind = OutputKind::Relocatable;
    let copts = crate::CompileOptions::default().with_no_entry_point(true);
    let a = compile_native_with("int caller(void) { return 0; }\n", target, opts, copts);
    let mut merged = link_native_objects(&[a]).expect("link");
    let err = emit_aarch64_plt(&mut merged, DataImportSlots::Stub).unwrap_err();
    assert!(
        err.to_string().contains("Aarch64"),
        "unexpected error: {err}",
    );
}

/// Two units each declare an uninitialised `int common_var;`
/// (parser surfaces as SHN_COMMON with size=4, alignment=4).
/// C99 6.9.2: the linker reserves a single `.bss` slot of
/// `max(size) == 4` bytes, aligned to `max(align) == 4`.
/// Both units' references must resolve to that one slot.
#[test]
fn common_symbols_coalesce_to_single_bss_slot() {
    let mk_unit = |size: u64, align: u64| NativeObject {
        unique: Default::default(),
        symbols: alloc::vec![
            super::super::object::NativeSymbol {
                name: alloc::string::String::new(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 0,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
            super::super::object::NativeSymbol {
                name: "common_var".to_string(),
                section: NativeSymSection::Common,
                value: align,
                size,
                binding: 1,
                kind: 1,
                visibility: 0,
                input_section: None,
            },
        ],
        ..blank_object(NativeMachine::X86_64)
    };
    // Unit A claims size=4 align=4; unit B claims size=8 align=8.
    // C99 6.9.2: max(size)=8, max(align)=8.
    let a = mk_unit(4, 4);
    let b = mk_unit(8, 8);
    let merged = link_native_objects(&[a, b]).expect("link");
    let def = merged
        .defined
        .get("common_var")
        .expect("coalesced common_var should be defined");
    assert!(matches!(def.section, NativeSymSection::Bss));
    assert_eq!(def.size, 8, "max size wins");
    // Total bss = sum-per-unit (0) + coalesced common (8, 8-aligned at offset 0).
    assert_eq!(merged.bss_size, 8);
    assert_eq!(
        def.value, 0,
        "common slot lands at the start of the post-unit bss extent"
    );
}

/// Every unit's `.eh_frame` joins one table in the relro region: the
/// padding ahead of a contribution lengthens the previous unit's last
/// record, so no zero word ends the table early, and a zero-length
/// entry ends the whole. No `__start_` / `__stop_` bound names it.
#[test]
fn unit_unwind_tables_form_one_terminated_table() {
    // A 12-byte CIE: length 8, id 0, version 1, empty augmentation,
    // code and data alignment factors.
    let cie: alloc::vec::Vec<u8> = [8u32.to_le_bytes(), 0u32.to_le_bytes()]
        .concat()
        .into_iter()
        .chain([1, 0, 1, 0x78])
        .collect();
    let unit = || NativeObject {
        unique: Default::default(),
        relro: cie.clone(),
        relro_align: 8,
        sections: alloc::vec![super::super::object::InputSection {
            name: EH_FRAME.to_string(),
            family: SectionFamily::RelRo,
            offset: 0,
            size: 12,
            align: 8,
            literals: None,
            retain: false,
        }],
        ..blank_object(NativeMachine::X86_64)
    };
    let merged = link_native_objects(&[unit(), unit()]).expect("link");
    let eh = (merged.named_sections.iter())
        .find(|n| n.name == EH_FRAME)
        .expect("one .eh_frame");
    let at = eh.offset as usize;
    assert!(at >= merged.data_ro_len && at < merged.data_relro_len);
    assert_eq!(eh.size, 12 + 4 + 12 + 4);
    let table = &merged.data[at..at + eh.size as usize];
    assert_eq!(
        &table[..4],
        &12u32.to_le_bytes(),
        "the first CIE takes the padding"
    );
    assert_eq!(&table[12..16], &[0; 4]);
    assert_eq!(&table[16..28], &cie[..]);
    assert_eq!(&table[28..], &[0; 4], "the terminator");
    assert!(!merged.defined.keys().any(|k| k.contains(EH_FRAME)));
}

/// Two units define `f` in one COMDAT group. The later group's text is
/// displaced and the FDE its `.eh_frame` holds for `f` goes with it: the
/// record is blanked into the CIE ahead of it and its relocation is not
/// applied, so the frame table holds one FDE.
#[test]
fn a_displaced_groups_fde_leaves_the_frame_table() {
    use super::super::object::{Comdat, InputSection, NativeReloc, NativeSymbol};
    let cie: alloc::vec::Vec<u8> = [8u32.to_le_bytes(), 0u32.to_le_bytes()]
        .concat()
        .into_iter()
        .chain([1, 0, 1, 0x78])
        .collect();
    // Length 12, the distance back to the CIE, the initial location and
    // the range.
    let fde: alloc::vec::Vec<u8> = [12u32, 16, 0, 16]
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    let section = |name: &str, family, size| InputSection {
        name: name.to_string(),
        family,
        offset: 0,
        size,
        align: 8,
        literals: None,
        retain: false,
    };
    let symbol = |name: &str| NativeSymbol {
        name: name.to_string(),
        section: NativeSymSection::Text,
        value: 0,
        size: if name.is_empty() { 0 } else { 16 },
        binding: if name.is_empty() { 0 } else { 2 },
        kind: if name.is_empty() { 0 } else { 2 },
        visibility: 0,
        input_section: None,
    };
    let unit = || NativeObject {
        unique: Default::default(),
        text: alloc::vec![0xc3; 16],
        relro: [cie.clone(), fde.clone()].concat(),
        relro_align: 8,
        sections: alloc::vec![
            section(".text.f", SectionFamily::Text, 16),
            section(EH_FRAME, SectionFamily::RelRo, 28),
        ],
        relro_relocs: alloc::vec![NativeReloc {
            offset: 20,
            sym_idx: 1,
            rtype: R_X86_64_PC32,
            addend: 0,
        }],
        symbols: alloc::vec![symbol(""), symbol("f")],
        comdats: alloc::vec![Comdat {
            key: "f".into(),
            selection: super::super::comdat::IMAGE_COMDAT_SELECT_ANY,
            size: 0,
            checksum: 0,
            sections: alloc::vec![0],
        }],
        ..blank_object(NativeMachine::X86_64)
    };
    let merged = link_native_objects(&[unit(), unit()]).expect("link");
    let eh = (merged.named_sections.iter())
        .find(|n| n.name == EH_FRAME)
        .expect("one .eh_frame");
    let table = &merged.data[eh.offset as usize..(eh.offset + eh.size) as usize];
    assert_eq!(crate::badc_backend::object::eh_frame::count_fdes(table), 1);
}

/// A GOT-relative data field reads a `.data` slot holding the symbol's
/// address. The addend moves the field on x86-64 (`G + A - P`) and the
/// slot's contents on aarch64 (`G(GDAT(S + A)) - P`).
#[test]
fn a_got_relative_data_field_reads_a_slot_holding_the_address() {
    use super::super::object::{NativeReloc, NativeSymbol};
    let symbol = |name: &str, value| NativeSymbol {
        name: name.to_string(),
        section: NativeSymSection::Data,
        value,
        size: 8,
        binding: u8::from(!name.is_empty()),
        kind: 1,
        visibility: 0,
        input_section: None,
    };
    for (machine, rtype, in_field, in_slot) in [
        (NativeMachine::X86_64, R_X86_64_GOTPCREL, 4, 0),
        (NativeMachine::Aarch64, R_AARCH64_GOTPCREL32, 0, 4),
    ] {
        // The field at 0, `x` at 8.
        let unit = NativeObject {
            data: alloc::vec![0; 16],
            data_align: 8,
            data_relocs: alloc::vec![NativeReloc {
                offset: 0,
                sym_idx: 1,
                rtype,
                addend: 4,
            }],
            symbols: alloc::vec![symbol("", 0), symbol("x", 8)],
            ..blank_object(machine)
        };
        let merged = link_native_objects(&[unit]).expect("link");
        let [field] = merged.data_pcrel_relocs[..] else {
            panic!("{machine:?}: one pc-relative field");
        };
        let MergedTarget::Data(slot) = field.anchor else {
            panic!("{machine:?}: the field names a data slot");
        };
        assert_eq!(
            field.target,
            MergedTarget::Data(slot + in_field),
            "{machine:?}"
        );
        let held = (merged.data_abs_relocs.iter())
            .find(|r| r.slot_offset == slot as u64)
            .expect("the slot holds an address");
        let x = field.slot_offset as i64 + 8;
        assert_eq!(held.target, MergedTarget::Data(x + in_slot), "{machine:?}");
    }
}

/// The merge keeps per-input-section identity: each contribution's
/// stream offset is the owning unit's base plus the section's
/// offset in that unit, and a coalesced COMMON slot is attributed
/// to its declaring unit.
#[test]
fn section_map_records_placements_and_common_slots() {
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let mut a = compile_native(
        "int a_data = 1;\nint main(void) { return a_data; }\n",
        test_elf_target(),
        opts.clone(),
    );
    a.source = "a.o".to_string();
    let mut b = compile_native_with(
        "int b_data = 2;\nint bfn(void) { return b_data; }\n",
        test_elf_target(),
        opts,
        crate::CompileOptions::default().with_no_entry_point(true),
    );
    b.source = "lib.a(b.o)".to_string();
    // A tentative definition (SHN_COMMON) declared by unit B.
    b.symbols.push(super::super::object::NativeSymbol {
        name: "tentative".to_string(),
        section: NativeSymSection::Common,
        value: 8,
        size: 16,
        binding: 1,
        kind: 1,
        visibility: 0,
        input_section: None,
    });
    let a_text_len = a.text.len();
    let merged = link_native_objects(&[a, b]).expect("link");
    let sm = &merged.section_map;
    assert_eq!(
        sm.sources,
        alloc::vec!["a.o".to_string(), "lib.a(b.o)".to_string()]
    );
    let a_text = sm
        .text
        .iter()
        .find(|c| c.input == Some(0) && c.name == ".text")
        .expect("unit A .text contribution");
    assert_eq!(a_text.offset, 0);
    let b_text = sm
        .text
        .iter()
        .find(|c| c.input == Some(1) && c.name == ".text")
        .expect("unit B .text contribution");
    // Unit B's base: unit A's text, 16-aligned.
    assert_eq!(b_text.offset as usize, a_text_len.next_multiple_of(16));
    let bfn = merged.defined.get("bfn").expect("bfn defined");
    assert!(
        (b_text.offset..b_text.offset + b_text.size).contains(&bfn.value),
        "bfn (0x{:x}) must lie inside unit B's .text contribution",
        bfn.value,
    );
    let tent = merged.defined.get("tentative").expect("tentative defined");
    assert!(matches!(tent.section, NativeSymSection::Bss));
    let slot = sm
        .bss
        .iter()
        .find(|c| c.name == "COMMON")
        .expect("COMMON contribution");
    assert_eq!(slot.input, Some(1), "attributed to the declaring unit");
    assert_eq!(slot.offset, tent.value);
    assert_eq!(slot.size, 16);
}

/// A reloc against an SHN_COMMON symbol parks a *unified* data-byte
/// offset, the same as one against a `.bss`-defined symbol: the
/// coalesced slot offset is bss-relative, so it needs the merged
/// `.data` length added. Without the bias the reference lands
/// `data.len()` bytes low, inside `.data`.
#[test]
fn common_symbol_reloc_is_biased_past_merged_data() {
    let mk_unit = |data: alloc::vec::Vec<u8>, with_reloc: bool| NativeObject {
        unique: Default::default(),
        text: alloc::vec![0u8; 16],
        data,
        symbols: alloc::vec![
            super::super::object::NativeSymbol {
                name: alloc::string::String::new(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 0,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
            super::super::object::NativeSymbol {
                name: "common_var".to_string(),
                section: NativeSymSection::Common,
                value: 4,
                size: 4,
                binding: 1,
                kind: 1,
                visibility: 0,
                input_section: None,
            },
        ],
        text_relocs: if with_reloc {
            alloc::vec![super::super::object::NativeReloc {
                offset: 4,
                sym_idx: 1,
                rtype: R_X86_64_PC32,
                addend: -4,
            }]
        } else {
            alloc::vec::Vec::new()
        },
        ..blank_object(NativeMachine::X86_64)
    };
    // Unit A contributes 24 `.data` bytes; unit B holds the reloc.
    let merged = link_native_objects(&[
        mk_unit(alloc::vec![7u8; 24], false),
        mk_unit(Vec::new(), true),
    ])
    .expect("link");
    assert_eq!(merged.data.len(), 24, "merged .data from unit A");
    let def = merged.defined.get("common_var").expect("coalesced");
    assert_eq!(def.value, 0, "common slot at the start of the bss extent");
    let parked: Vec<&PendingImportReloc> = merged
        .pending_imports
        .iter()
        .filter(|p| p.import_index == usize::MAX)
        .collect();
    assert_eq!(parked.len(), 1, "one parked reference to the common slot");
    assert!(matches!(parked[0].target_section, NativeSymSection::Data));
    assert_eq!(
        parked[0].addend,
        merged.data.len() as i64 + def.value as i64 - 4,
        "parked offset must clear the merged .data extent"
    );
}

/// SHN_COMMON tentative def + strong (Data) definition of
/// the same name: per C99 6.9.2 the strong def wins, the
/// Common is silently dropped. The linker must not error on
/// the duplicate name nor allocate a second bss slot.
#[test]
fn common_yields_to_strong_definition() {
    let unit_common = NativeObject {
        unique: Default::default(),
        symbols: alloc::vec![
            super::super::object::NativeSymbol {
                name: alloc::string::String::new(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 0,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
            super::super::object::NativeSymbol {
                name: "x".to_string(),
                section: NativeSymSection::Common,
                value: 4,
                size: 4,
                binding: 1,
                kind: 1,
                visibility: 0,
                input_section: None,
            },
        ],
        ..blank_object(NativeMachine::X86_64)
    };
    let unit_strong = NativeObject {
        unique: Default::default(),
        data: alloc::vec![0u8; 4],
        symbols: alloc::vec![
            super::super::object::NativeSymbol {
                name: alloc::string::String::new(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 0,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
            super::super::object::NativeSymbol {
                name: "x".to_string(),
                section: NativeSymSection::Data,
                value: 0,
                size: 4,
                binding: 1,
                kind: 1,
                visibility: 0,
                input_section: None,
            },
        ],
        ..blank_object(NativeMachine::X86_64)
    };
    let merged = link_native_objects(&[unit_common, unit_strong]).expect("link");
    let def = merged
        .defined
        .get("x")
        .expect("x should resolve to the strong def");
    assert!(matches!(def.section, NativeSymSection::Data));
    assert_eq!(merged.bss_size, 0, "Common dropped, no bss slot");
}

/// The C runtime's tables run in section-name order across units, link
/// order within a name; the exit tables run forward, so the backward
/// fini walk reaches them reversed. TLS callbacks need a PE image.
#[test]
fn crt_tables_order_by_section_name_across_units() {
    use super::super::object::{InitTable, NativeInitFunc};
    let unit = |tables: &[(&str, u64)]| {
        let mut o = NativeObject::empty(NativeMachine::X86_64);
        o.text = alloc::vec![0xc3; 16];
        o.init_funcs = (tables.iter())
            .map(|&(t, at)| NativeInitFunc {
                table: InitTable::Crt(t.into()),
                target: InitTarget::Text(at),
                comdat: None,
            })
            .collect();
        o
    };
    let a = unit(&[("CU", 0), ("TU", 1), ("PU", 2), ("IU", 3)]);
    let b = unit(&[("CB", 0), ("IU", 1), ("TB", 2), ("PA", 3)]);
    let merged = link_native_objects(&[a, b]).expect("link");
    let slots = |(start, len): (u64, u64)| -> Vec<i64> {
        (0..len / 8)
            .map(|k| {
                let r = (merged.data_abs_relocs.iter())
                    .find(|r| r.slot_offset == start + k * 8)
                    .expect("slot relocation");
                match r.target {
                    MergedTarget::Text(off) => off,
                    MergedTarget::Data(_) => panic!("a data target"),
                }
            })
            .collect()
    };
    let arrays = merged.init_fini_arrays;
    assert_eq!(slots(arrays.init.unwrap()), [3, 17, 16, 0]);
    assert_eq!(slots(arrays.fini.unwrap()), [1, 18, 2, 19]);
    assert_eq!(arrays.tls_callbacks, None);
    let err = link_native_objects(&[unit(&[("LB", 0)])]).expect_err("refused");
    assert!(format!("{err}").contains("PE image only"), "{err}");
}

/// A constructor-table section in a COMDAT group goes with its group
/// (PE/COFF specification 5.5.6, an associative section; System V gABI,
/// "Section Groups"): of two units carrying the group, the kept one's
/// entry runs and the displaced one's does not, while an entry outside
/// any group stays. A template's static member ran its initializer once
/// a unit before.
#[test]
fn a_displaced_groups_constructor_entry_goes_with_it() {
    use super::super::object::{Comdat, InitTable, NativeInitFunc};
    let unit = |own: u64| {
        let mut o = NativeObject::empty(NativeMachine::X86_64);
        o.text = alloc::vec![0xc3; 16];
        o.comdats = alloc::vec![Comdat {
            key: "shared".into(),
            selection: super::super::comdat::IMAGE_COMDAT_SELECT_ANY,
            size: 0,
            checksum: 0,
            sections: Vec::new(),
        }];
        let entry = |at, comdat| NativeInitFunc {
            table: InitTable::Crt("CU".into()),
            target: InitTarget::Text(at),
            comdat,
        };
        o.init_funcs = alloc::vec![entry(0, Some(0)), entry(own, None)];
        o
    };
    let merged = link_native_objects(&[unit(1), unit(2)]).expect("link");
    let (start, len) = merged.init_fini_arrays.init.expect("a constructor table");
    let targets: Vec<i64> = (0..len / 8)
        .map(|k| {
            let r = (merged.data_abs_relocs.iter())
                .find(|r| r.slot_offset == start + k * 8)
                .expect("slot relocation");
            match r.target {
                MergedTarget::Text(off) => off,
                MergedTarget::Data(_) => panic!("a data target"),
            }
        })
        .collect();
    // The first unit's group entry and own entry, then the second
    // unit's own entry at its text base 16.
    assert_eq!(targets, [0, 1, 18]);
}

// STB_WEAK defined symbols from a foreign object must resolve a
// reference rather than being dropped (ELF/SysV: a weak definition
// is a real, overridable definition). A strong definition of the
// same name wins, order-independently, with no multiple-definition
// error.
#[test]
fn weak_defined_symbol_resolves_and_yields_to_strong() {
    use super::super::object::{NativeReloc, NativeSymbol};
    let null_sym = || NativeSymbol {
        name: alloc::string::String::new(),
        section: NativeSymSection::Undef,
        value: 0,
        size: 0,
        binding: 0,
        kind: 0,
        visibility: 0,
        input_section: None,
    };
    let mk = |text: alloc::vec::Vec<u8>,
              data: alloc::vec::Vec<u8>,
              symbols: alloc::vec::Vec<NativeSymbol>,
              text_relocs: alloc::vec::Vec<NativeReloc>|
     -> NativeObject {
        NativeObject {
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
            machine: NativeMachine::X86_64,
            text,
            data,
            data_align: 1,
            bss_size: 0,
            bss_align: 1,
            tls_data: alloc::vec::Vec::new(),
            tls_relocs: alloc::vec::Vec::new(),
            tls_bss_size: 0,
            tls_align: 1,
            symbols,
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
            mismatch_keys: Vec::new(),
            section_merges: Vec::new(),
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
    };
    // Weak definition of `weak_target` in `.text`.
    let weak_unit = || {
        mk(
            alloc::vec![0xC3],
            alloc::vec::Vec::new(),
            alloc::vec![
                null_sym(),
                NativeSymbol {
                    name: "weak_target".to_string(),
                    section: NativeSymSection::Text,
                    value: 0,
                    size: 1,
                    binding: 2,
                    kind: 2,
                    visibility: 0,
                    input_section: None,
                },
            ],
            alloc::vec::Vec::new(),
        )
    };
    // `call weak_target` (R_X86_64_PC32) with an UNDEF reference.
    let ref_unit = mk(
        alloc::vec![0xE8, 0, 0, 0, 0],
        alloc::vec::Vec::new(),
        alloc::vec![
            null_sym(),
            NativeSymbol {
                name: "weak_target".to_string(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 1,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
        ],
        alloc::vec![NativeReloc {
            offset: 1,
            sym_idx: 1,
            rtype: 2,
            addend: -4,
        }],
    );
    // A weak def now satisfies the reference (previously "undefined
    // reference to `weak_target`").
    let merged = link_native_objects(&[weak_unit(), ref_unit]).expect("weak def resolves");
    let def = merged.defined.get("weak_target").expect("weak def present");
    assert!(matches!(def.section, NativeSymSection::Text));

    // Strong definition in `.data`.
    let strong_unit = || {
        mk(
            alloc::vec::Vec::new(),
            alloc::vec![0u8; 4],
            alloc::vec![
                null_sym(),
                NativeSymbol {
                    name: "weak_target".to_string(),
                    section: NativeSymSection::Data,
                    value: 0,
                    size: 4,
                    binding: 1,
                    kind: 1,
                    visibility: 0,
                    input_section: None,
                },
            ],
            alloc::vec::Vec::new(),
        )
    };
    // Strong wins over weak, independent of link order, no error.
    for pair in [[weak_unit(), strong_unit()], [strong_unit(), weak_unit()]] {
        let merged = link_native_objects(&pair).expect("strong+weak links");
        let def = merged.defined.get("weak_target").expect("resolved");
        assert!(
            matches!(def.section, NativeSymSection::Data),
            "strong definition must win"
        );
    }
}

// A code reference and a data initializer that both name the same
// wholly-zero global must resolve to the same byte in the `.bss`
// region. Before the fix the code reference parked a bss-relative
// offset tagged `Data`, aliasing a `.data` byte, while the data
// initializer correctly reached `.bss` -- the two diverged.
#[test]
fn code_and_data_bss_references_agree() {
    let opts = NativeOptions {
        bss_segregate: true,
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::new()
    };
    // `big` (partially non-zero) inflates `.data` so a bss-relative
    // offset is strictly smaller than the data length; `lead` and `g`
    // (wholly zero) land in `.bss`. `lead` keeps `g` off the region's
    // first byte, so the parked value stays inside the region under
    // the x86-64 pc-relative addend bias. `readg` makes a code
    // reference to `g`.
    let src = "long big[16] = {1}; long lead[8]; long g[8]; \
                   long *const gp = &g[0]; long *const lp = &lead[0]; \
                   long readg(void){ return g[0]; } \
                   int main(void){ return (int)readg() + (gp != 0) \
                   + (lp != 0) + (int)big[0]; }";
    let obj = compile_native(src, test_elf_target(), opts);
    let merged = link_native_objects(&[obj]).expect("link");
    assert!(merged.bss_size > 0, "the zero global must occupy bss");

    // The data initializer `gp = &g[0]` reaches the bss section.
    assert!(
        merged
            .data_abs_relocs
            .iter()
            .any(|r| matches!(r.target, MergedTarget::Data(_))),
        "gp initializer must target the bss section"
    );

    // The code reference to `g` parks a unified data-byte offset in
    // the bss region (at or past the data image); before the fix it
    // stayed bss-relative and aliased a `.data` byte.
    let data_len = merged.data.len() as i64;
    let bss_end = data_len + merged.bss_size as i64;
    assert!(
        merged
            .pending_imports
            .iter()
            .any(|p| p.import_index == usize::MAX && p.addend >= data_len && p.addend < bss_end),
        "code reference to a bss global must resolve into the bss region [{data_len}, {bss_end})"
    );
}

/// Two objects routing the same import name to different dylibs is a
/// conflict; first-writer-wins previously bound the loser's calls
/// against the wrong library with no diagnostic.
#[test]
fn conflicting_import_dylib_routing_errors() {
    // `call f` (R_X86_64_PC32) against an UNDEF `f`: the reference
    // is what puts the routed name in the image.
    let mk = |dylib: &str| NativeObject {
        unique: Default::default(),
        dylibs: alloc::vec![dylib.to_string()],
        import_dylib_map: alloc::vec![("f".to_string(), 0u32)],
        import_locals: alloc::vec::Vec::new(),
        text: alloc::vec![0xE8, 0, 0, 0, 0],
        symbols: alloc::vec![
            NativeSymbol {
                name: alloc::string::String::new(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 0,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
            NativeSymbol {
                name: "f".to_string(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 1,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
        ],
        text_relocs: alloc::vec![NativeReloc {
            offset: 1,
            sym_idx: 1,
            rtype: 2,
            addend: -4,
        }],
        ..blank_object(NativeMachine::X86_64)
    };
    // Same routing across units links fine.
    let merged = link_native_objects(&[mk("libA.so"), mk("libA.so")]).expect("consistent");
    assert_eq!(merged.import_dylib_map.get("f"), Some(&0));
    // Divergent routing errors and names both libraries.
    let err = link_native_objects(&[mk("libA.so"), mk("libB.so")]).unwrap_err();
    assert!(
        err.to_string().contains("libA.so") && err.to_string().contains("libB.so"),
        "error must name both dylibs: {err}"
    );
    // A per-unit dylib index past the unit's dylib list errors.
    let mut bad = mk("libA.so");
    bad.import_dylib_map = alloc::vec![("f".to_string(), 5u32)];
    let err = link_native_objects(&[bad]).unwrap_err();
    assert!(
        err.to_string().contains("out of range"),
        "expected an index diagnostic, got: {err}"
    );
}

/// A name binds to the first library in link order that exports it, as
/// ld and ld64 bind it: a library the link read supplies a name a binding
/// routes to the C library, whose description does not decide it, unless
/// it defines the name only at a non-default version. On Mach-O the
/// binding names the host symbol `_f`.
#[test]
fn a_library_the_link_read_supplies_a_routed_name() {
    let mk = |name: &str| NativeObject {
        unique: Default::default(),
        dylibs: alloc::vec!["libc.so.6".to_string()],
        import_dylib_map: alloc::vec![(name.to_string(), 0u32)],
        import_locals: alloc::vec::Vec::new(),
        text: alloc::vec![0xE8, 0, 0, 0, 0],
        symbols: alloc::vec![
            NativeSymbol {
                name: alloc::string::String::new(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 0,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
            NativeSymbol {
                name: name.to_string(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 1,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
        ],
        text_relocs: alloc::vec![NativeReloc {
            offset: 1,
            sym_idx: 1,
            rtype: 2,
            addend: -4,
        }],
        ..blank_object(NativeMachine::X86_64)
    };
    let lib = |from_image| SharedLibrary {
        exports: ["f".to_string()].into_iter().collect(),
        from_image,
        ..SharedLibrary::described("libans.so".to_string(), NativeMachine::X86_64)
    };
    let mach_o = LinkOptions {
        format: BinaryFormat::MachO,
        ..Default::default()
    };
    let bound = |name: &str, lib: SharedLibrary, opts: &LinkOptions| {
        let merged = link_native_objects_with(&[mk(name)], &[lib], opts).expect("link");
        let at = merged.import_dylib_map.get(name).copied();
        let soname = at.map(|i| merged.dylibs[i as usize].clone());
        // The loader searches a library that binds ahead of the C library.
        let libc_only = merged.dylibs == ["libc.so.6"];
        assert!(
            libc_only || merged.dylibs == ["libans.so", "libc.so.6"],
            "{name}"
        );
        soname
    };
    for (name, opts) in [("f", LinkOptions::default()), ("_f", mach_o)] {
        for (from_image, soname) in [(true, "libans.so"), (false, "libc.so.6")] {
            let got = bound(name, lib(from_image), &opts);
            assert_eq!(got.as_deref(), Some(soname), "{name}, read: {from_image}");
        }
    }
    for (version, soname) in [(1, "libans.so"), (2, "libans.so"), (0x8002, "libc.so.6")] {
        let image =
            super::super::object::tests::versioned_shared_object("libans.so", &[("f", version)]);
        let lib = super::super::object::parse_shared_library(&image).expect("parse .so");
        let got = bound("f", lib, &LinkOptions::default());
        assert_eq!(got.as_deref(), Some(soname), "version index {version:#x}");
    }
}

fn compile_native(src: &str, target: Target, opts: NativeOptions) -> NativeObject {
    let program = Compiler::new(src.to_string()).compile().expect("compile");
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    parse_native_elf(&bytes).expect("parse")
}

fn compile_native_with(
    src: &str,
    target: Target,
    opts: NativeOptions,
    copts: crate::CompileOptions,
) -> NativeObject {
    let program = crate::Compiler::with_options(src.to_string(), target, copts)
        .compile()
        .expect("compile");
    let bytes = emit_native_with_options(&program, target, opts).expect("emit");
    parse_native_elf(&bytes).expect("parse")
}

/// A `.debug_*` section outside the four `NativeObject` names merges
/// by name: `.debug_line_str` folds by content, `.debug_rnglists`
/// concatenates with its text address deferred to the writer, and a
/// `.debug_info` reference to either lands on the unit's contribution.
#[test]
fn other_debug_sections_merge_by_name() {
    use super::super::object::DebugInput;
    let sym = |name: &str, section| NativeSymbol {
        name: name.to_string(),
        section,
        value: 0,
        size: 0,
        binding: 0,
        kind: 3,
        visibility: 0,
        input_section: None,
    };
    let reloc = |offset, sym_idx, rtype, addend| NativeReloc {
        offset,
        sym_idx,
        rtype,
        addend,
    };
    let unit = |strs: &[u8], text: usize| {
        let mut o = blank_object(NativeMachine::X86_64);
        o.text = alloc::vec![0xc3; text];
        o.symbols = alloc::vec![
            sym("", NativeSymSection::Undef),
            sym("", NativeSymSection::Text),
            sym("", NativeSymSection::DebugOther(0)),
            sym("", NativeSymSection::DebugOther(1)),
        ];
        o.debug_other = alloc::vec![
            DebugInput {
                name: ".debug_line_str".to_string(),
                bytes: strs.to_vec(),
                strings: true,
                relocs: Vec::new(),
            },
            DebugInput {
                name: ".debug_rnglists".to_string(),
                bytes: alloc::vec![0xee; 12],
                strings: false,
                relocs: alloc::vec![reloc(4, 1, R_X86_64_64, 1)],
            },
        ];
        // The unit's last string and its range list.
        o.debug_info = alloc::vec![0; 8];
        let last = strs[..strs.len() - 1]
            .iter()
            .rposition(|&b| b == 0)
            .unwrap()
            + 1;
        o.debug_info_relocs = alloc::vec![
            reloc(0, 2, R_X86_64_32, last as i64),
            reloc(4, 3, R_X86_64_32, 4),
        ];
        o
    };
    let a = unit(b"/src\0a.c\0", 16);
    let b = unit(b"/src\0b.c\0", 8);
    let merged = link_native_objects(&[a, b]).expect("link");
    let named = |n: &str| merged.debug_other.iter().find(|s| s.name == n).unwrap();
    let strs = named(".debug_line_str");
    assert_eq!(strs.bytes, b"/src\0a.c\0b.c\0", "`/src` is kept once");
    let rng = named(".debug_rnglists");
    assert_eq!(rng.bytes.len(), 24);
    let deferred: Vec<_> = (rng.text_relocs.iter())
        .map(|r| (r.byte_offset, r.merged_text_offset))
        .collect();
    assert_eq!(deferred, [(4, 1), (16, 17)], "each unit's .text base + 1");
    let word = |at: usize| u32::from_le_bytes(merged.debug_info[at..at + 4].try_into().unwrap());
    assert_eq!([word(0), word(4)], [5, 4], "unit A: `a.c`, its list at 4");
    assert_eq!(
        [word(8), word(12)],
        [9, 16],
        "unit B: `b.c`, its list at 12 + 4"
    );
}

#[test]
fn debug_reloc_to_external_symbol_resolves_or_nulls() {
    // Debug info from another toolchain (gcc -g) names symbols that are
    // Undef in the referencing unit: a text symbol defined in another unit
    // must defer to the merged text base; a symbol defined nowhere (a libc
    // import) has no debug-usable link-time address and is nulled. Neither
    // may abort the link.
    use super::super::object::{NativeReloc, NativeSymbol};
    let base = || NativeObject {
        unique: Default::default(),
        ..blank_object(NativeMachine::X86_64)
    };
    let sym = |name: &str, section| NativeSymbol {
        name: name.to_string(),
        section,
        value: 0,
        size: 0,
        binding: 1,
        kind: 2,
        visibility: 0,
        input_section: None,
    };
    // Unit B defines `ext_fn` in .text.
    let mut b = base();
    b.text = alloc::vec![0x90u8; 16];
    b.symbols = alloc::vec![
        sym("", NativeSymSection::Undef),
        sym("ext_fn", NativeSymSection::Text),
    ];
    // Unit A's .debug_info holds three 64-bit references: to `ext_fn`
    // (defined in B) at offset 0, to `libc_import` (defined nowhere) at
    // offset 8, and to its own `.data` symbol at offset 16.
    let mut a = base();
    a.text = alloc::vec![0xC3u8; 8];
    a.data = alloc::vec![0u8; 8];
    a.symbols = alloc::vec![
        sym("", NativeSymSection::Undef),
        sym("ext_fn", NativeSymSection::Undef),
        sym("libc_import", NativeSymSection::Undef),
        sym("local_data", NativeSymSection::Data),
    ];
    a.debug_info = alloc::vec![0u8; 24];
    a.debug_info_relocs = alloc::vec![
        NativeReloc {
            offset: 0,
            sym_idx: 1,
            rtype: R_X86_64_64,
            addend: 0
        },
        NativeReloc {
            offset: 8,
            sym_idx: 2,
            rtype: R_X86_64_64,
            addend: 0
        },
        NativeReloc {
            offset: 16,
            sym_idx: 3,
            rtype: R_X86_64_64,
            addend: 0
        },
    ];
    let merged = link_native_objects(&[a, b]).expect("cross-unit debug reference must not ICE");
    let ext_off = merged.defined.get("ext_fn").expect("ext_fn defined").value;
    // Exactly one deferred text reloc -- the cross-unit function reference,
    // pointing where `ext_fn` landed. The import and data references defer
    // nothing and are left null in the merged section.
    assert_eq!(merged.debug_info_text_relocs.len(), 1);
    assert_eq!(merged.debug_info_text_relocs[0].byte_offset, 0);
    assert_eq!(merged.debug_info_text_relocs[0].merged_text_offset, ext_off);
    assert_eq!(&merged.debug_info[8..24], &[0u8; 16]);
}
/// A thread-local's debug location takes its offset in the module's
/// block in either width: gcc's `.long x@dtpoff, 0` and clang's quad.
#[test]
fn a_debug_location_takes_the_thread_block_offset_in_either_width() {
    use crate::badc_codegen::elf_reloc_types::R_X86_64_DTPOFF32;
    let mut b = blank_object(NativeMachine::X86_64);
    b.tls_data = alloc::vec![0; 0x10];
    b.tls_align = 8;
    let mut a = blank_object(NativeMachine::X86_64);
    a.tls_data = alloc::vec![0; 16];
    a.tls_align = 8;
    a.symbols = alloc::vec![
        NativeSymbol {
            name: String::new(),
            section: NativeSymSection::Undef,
            value: 0,
            size: 0,
            binding: 0,
            kind: 0,
            visibility: 0,
            input_section: None,
        },
        NativeSymbol {
            name: "tl".to_string(),
            section: NativeSymSection::Tls,
            value: 4,
            size: 4,
            binding: 0,
            kind: 6,
            visibility: 0,
            input_section: None,
        },
    ];
    a.debug_info = alloc::vec![0xaa; 16];
    a.debug_info[4..8].fill(0);
    a.debug_info_relocs = alloc::vec![
        NativeReloc {
            offset: 0,
            sym_idx: 1,
            rtype: R_X86_64_DTPOFF32,
            addend: 0,
        },
        NativeReloc {
            offset: 8,
            sym_idx: 1,
            rtype: R_X86_64_DTPOFF64,
            addend: 2,
        },
    ];
    let merged = link_native_objects(&[b, a]).expect("link");
    let at = |i: usize| u64::from_le_bytes(merged.debug_info[i..i + 8].try_into().unwrap());
    assert_eq!([at(0), at(8)], [0x14, 0x16]);
}

/// Every unit's `.tdata` precedes every unit's `.tbss` in the merged
/// block, so the zero fill stays out of the file image, and a unit's
/// thread-local symbols follow the half their offset falls in.
#[test]
fn every_units_tdata_precedes_every_units_tbss() {
    use crate::badc_codegen::SymbolPlace;
    let unit = |init: usize, zero: usize, syms: &[(&str, u64)]| {
        let mut o = blank_object(NativeMachine::X86_64);
        o.tls_data = alloc::vec![1; init];
        o.tls_bss_size = zero;
        o.tls_align = 8;
        o.symbols = (syms.iter())
            .map(|&(name, value)| NativeSymbol {
                name: name.to_string(),
                section: NativeSymSection::Tls,
                value,
                size: 4,
                binding: 1,
                kind: 6,
                visibility: 0,
                input_section: None,
            })
            .collect();
        o
    };
    let a = unit(8, 0x100, &[("a_zero", 8)]);
    let b = unit(16, 0x20, &[("b_init", 0), ("b_zero", 16)]);
    let merged = link_native_objects(&[a, b]).expect("link");
    assert_eq!(merged.tls_init_size, 24);
    // The template holds the initialized bytes; the zero fill is a length.
    assert_eq!(
        (merged.tls_data.len(), merged.tls_zero_fill_len),
        (24, 0x100 + 0x20)
    );
    assert!(merged.tls_data[..24].iter().all(|&byte| byte == 1));
    let at = |name: &str| {
        merged
            .symbols
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.place)
    };
    assert_eq!(at("b_init"), Some(SymbolPlace::Tls(8)));
    assert_eq!(at("a_zero"), Some(SymbolPlace::Tls(24)));
    assert_eq!(at("b_zero"), Some(SymbolPlace::Tls(24 + 0x100)));
}

/// A thread-local reference from an object with no note fixups, as
/// another compiler writes one: the field takes the offset from the
/// thread pointer of `S + A` in the merged block, for a local
/// symbol, a section symbol with an addend, and a global another
/// object defines. A site a note covers keeps the note's value.
#[test]
fn a_foreign_local_exec_reference_takes_its_thread_pointer_offset() {
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_TLSLE_ADD_TPREL_HI12, R_AARCH64_TLSLE_ADD_TPREL_LO12,
        R_AARCH64_TLSLE_ADD_TPREL_LO12_NC, R_AARCH64_TLSLE_MOVW_TPREL_G0_NC,
        R_AARCH64_TLSLE_MOVW_TPREL_G1, R_X86_64_TPOFF32, R_X86_64_TPOFF64,
    };
    let sym = |name: &str, section, value, binding| NativeSymbol {
        name: name.to_string(),
        section,
        value,
        size: 0,
        binding,
        kind: 6,
        visibility: 0,
        input_section: None,
    };
    let reloc = |offset, sym_idx, rtype, addend| NativeReloc {
        offset,
        sym_idx,
        rtype,
        addend,
    };
    // A: `tl` at 4 of a 16-byte `.tdata` and a 0x2000-byte `.tbss`;
    // B: `ext` at the start of its own block, which lands at 0x2010.
    let foreign = |machine, text: Vec<u8>, text_relocs: Vec<NativeReloc>| {
        let mut a = blank_object(machine);
        a.tls_data = alloc::vec![0; 16];
        a.tls_bss_size = 0x2000;
        a.tls_align = 8;
        a.text = text;
        a.symbols = alloc::vec![
            sym("", NativeSymSection::Undef, 0, 0),
            sym("tl", NativeSymSection::Tls, 4, 0),
            sym("", NativeSymSection::Tls, 0, 0),
            sym("ext", NativeSymSection::Undef, 0, 1),
        ];
        a.text_relocs = text_relocs;
        let mut b = blank_object(machine);
        b.tls_bss_size = 4;
        b.tls_align = 4;
        b.symbols = alloc::vec![
            sym("", NativeSymSection::Undef, 0, 0),
            sym("ext", NativeSymSection::Tls, 0, 1),
        ];
        alloc::vec![a, b]
    };
    let word = |text: &[u8], at: usize| u32::from_le_bytes(text[at..at + 4].try_into().unwrap());

    // x86_64: the block, 0x2014 bytes rounded to 0x2018, ends at the
    // thread pointer.
    let mut objs = foreign(
        NativeMachine::X86_64,
        alloc::vec![0; 24],
        alloc::vec![
            reloc(0, 1, R_X86_64_TPOFF32, 0),
            reloc(4, 2, R_X86_64_TPOFF32, 12),
            reloc(8, 3, R_X86_64_TPOFF32, 0),
            reloc(12, 1, R_X86_64_TPOFF32, 0),
            reloc(16, 3, R_X86_64_TPOFF64, 0),
        ],
    );
    objs[0].elf_tpoff_fixups = alloc::vec![(12, ElfTpoffTarget::Local(0))];
    let merged = link_native_objects(&objs).expect("link");
    let tpoff = |at: usize| word(&merged.text, at) as i32;
    assert_eq!(
        [tpoff(0), tpoff(4), tpoff(8), tpoff(12)],
        [4 - 0x2018, 12 - 0x2018, 0x2010 - 0x2018, -0x2018],
        "a local, a section symbol + 12, another object's global, a noted site"
    );
    let wide = i64::from_le_bytes(merged.text[16..24].try_into().unwrap());
    assert_eq!(wide, 0x2010 - 0x2018, "the 8-byte form");

    // aarch64: the block starts 16 bytes past the thread pointer.
    let add = 0x9100_0000u32;
    let objs = foreign(
        NativeMachine::Aarch64,
        [add | 1 << 22, add, add, 0xd2a0_0001, 0xf280_0001]
            .iter()
            .flat_map(|w: &u32| w.to_le_bytes())
            .collect(),
        alloc::vec![
            reloc(0, 3, R_AARCH64_TLSLE_ADD_TPREL_HI12, 0),
            reloc(4, 3, R_AARCH64_TLSLE_ADD_TPREL_LO12_NC, 0),
            reloc(8, 1, R_AARCH64_TLSLE_ADD_TPREL_LO12, 0),
            reloc(12, 3, R_AARCH64_TLSLE_MOVW_TPREL_G1, 0),
            reloc(16, 3, R_AARCH64_TLSLE_MOVW_TPREL_G0_NC, 0),
        ],
    );
    let merged = link_native_objects(&objs).expect("link");
    let imm12 = |at: usize| (word(&merged.text, at) >> 10) & 0xfff;
    let imm16 = |at: usize| (word(&merged.text, at) >> 5) & 0xffff;
    assert_eq!(
        [imm12(0), imm12(4), imm12(8), imm16(12), imm16(16)],
        [0x2, 0x20, 4 + 16, 0, 0x2020],
        "`ext` at 0x2010 + 16 through an `add` pair and a MOVW pair; `tl` at 4 + 16"
    );

    // The checked low form holds no offset of 4096 or more.
    let objs = foreign(
        NativeMachine::Aarch64,
        add.to_le_bytes().to_vec(),
        alloc::vec![reloc(0, 3, R_AARCH64_TLSLE_ADD_TPREL_LO12, 0)],
    );
    let err = link_native_objects(&objs).expect_err("0x2020 overflows the 12 bits");
    assert!(format!("{err}").contains("relocation truncated"), "{err}");
}

/// GOT references to a symbol the link defines: a load, a call and a
/// jump take their direct forms; any other instruction,
/// and every reference to an absolute symbol, reads an 8-byte `.data`
/// slot the link fills; an import's slot read stays with the writer.
#[test]
fn foreign_x86_64_got_references_relax_or_read_a_slot() {
    use crate::badc_codegen::elf_reloc_types::R_X86_64_GOTPCRELX;
    let sym = |name: &str, section, value, binding| NativeSymbol {
        name: name.to_string(),
        section,
        value,
        size: 0,
        binding,
        kind: 2,
        visibility: 0,
        input_section: None,
    };
    let reloc = |offset, sym_idx, rtype, addend| NativeReloc {
        offset,
        sym_idx,
        rtype,
        addend,
    };
    let code: &[&[u8]] = &[
        &[0xff, 0x15, 0, 0, 0, 0],          // 0: call *f@GOTPCREL(%rip)
        &[0xff, 0x25, 0, 0, 0, 0],          // 6: jmp *f@GOTPCREL(%rip)
        &[0x48, 0x8b, 0x05, 0, 0, 0, 0],    // 12: mov f@GOTPCREL(%rip), %rax
        &[0x48, 0x3b, 0x05, 0, 0, 0, 0],    // 19: cmp f@GOTPCREL(%rip), %rax
        &[0x48, 0x83, 0x3d, 0, 0, 0, 0, 0], // 26: cmpq $0, k@GOTPCREL(%rip)
        &[0x48, 0x8b, 0x05, 0, 0, 0, 0],    // 34: mov k@GOTPCREL(%rip), %rax
        &[0xff, 0x15, 0, 0, 0, 0],          // 41: call *imp@GOTPCREL(%rip)
    ];
    let mut a = blank_object(NativeMachine::X86_64);
    a.text = code.concat();
    a.symbols = alloc::vec![
        sym("", NativeSymSection::Undef, 0, 0),
        sym("f", NativeSymSection::Undef, 0, 1),
        sym("k", NativeSymSection::Undef, 0, 1),
        sym("imp", NativeSymSection::Undef, 0, 1),
    ];
    a.text_relocs = alloc::vec![
        reloc(2, 1, R_X86_64_GOTPCRELX, -4),
        reloc(8, 1, R_X86_64_GOTPCRELX, -4),
        reloc(15, 1, R_X86_64_REX_GOTPCRELX, -4),
        reloc(22, 1, R_X86_64_REX_GOTPCRELX, -4),
        reloc(29, 2, R_X86_64_GOTPCREL, -5),
        reloc(37, 2, R_X86_64_REX_GOTPCRELX, -4),
        reloc(43, 3, R_X86_64_GOTPCRELX, -4),
    ];
    let mut b = blank_object(NativeMachine::X86_64);
    b.text = alloc::vec![0xc3];
    b.symbols = alloc::vec![
        sym("", NativeSymSection::Undef, 0, 0),
        sym("f", NativeSymSection::Text, 0, 1),
        sym("k", NativeSymSection::Abs, 0x1234, 1),
    ];
    let merged = link_native_objects_with_options(&[a, b], true).expect("link");
    let f = 48i32;
    let t = &merged.text;
    let rel = |at: usize| i32::from_le_bytes(t[at..at + 4].try_into().unwrap());
    assert_eq!(
        (&t[0..2], rel(2)),
        (&[0x67, 0xe8][..], f - 6),
        "addr32 call"
    );
    assert_eq!((t[6], rel(7), t[11]), (0xe9, f - 11, 0x90), "jmp; nop");
    assert_eq!((t[13], rel(15)), (0x8d, f - 19), "lea");
    assert_eq!(&t[19..22], [0x48, 0x3b, 0x05], "the cmp keeps its form");
    assert_eq!(t[35], 0x8b, "an absolute symbol keeps the load");

    let parked = |at: u64| {
        let p = (merged.pending_imports.iter())
            .find(|p| p.text_offset == at)
            .unwrap_or_else(|| panic!("no parked site at {at}"));
        (p.target_section, p.addend, p.rtype, p.slot_load)
    };
    let (f_slot, k_slot) = (0i64, 8i64);
    assert_eq!(
        parked(22),
        (NativeSymSection::Data, f_slot - 4, R_X86_64_PC32, false)
    );
    assert_eq!(
        parked(29),
        (NativeSymSection::Data, k_slot - 5, R_X86_64_PC32, false)
    );
    assert_eq!(
        parked(37),
        (NativeSymSection::Data, k_slot - 4, R_X86_64_PC32, false),
        "one slot per symbol"
    );
    assert_eq!(
        parked(43),
        (NativeSymSection::Undef, -4, R_X86_64_GOTPCRELX, true),
        "the import's own slot"
    );
    let slot = |at: i64| u64::from_le_bytes(merged.data[at as usize..][..8].try_into().unwrap());
    assert_eq!(slot(k_slot), 0x1234, "a constant needs no relocation");
    let filled: Vec<_> = (merged.data_abs_relocs.iter())
        .map(|r| (r.slot_offset, r.target))
        .collect();
    assert!(
        matches!(filled[..], [(0, MergedTarget::Text(48))]),
        "{filled:?}"
    );
}

/// A: accessor code, `tl` at 4 of a 16-byte `.tdata` and a 0x2000-byte
/// `.tbss`; symbols 1 `tl`, 2 `ext`, 3 `__tls_get_addr`, 4 the module
/// base. B: `ext` at the start of its block, which lands at 0x2010.
fn tls_accessor(
    machine: NativeMachine,
    text: Vec<u8>,
    relocs: &[(u64, usize, u32, i64)],
) -> Vec<NativeObject> {
    let sym = |name: &str, section, value, binding, kind| NativeSymbol {
        name: name.to_string(),
        section,
        value,
        size: 0,
        binding,
        kind,
        visibility: 0,
        input_section: None,
    };
    let mut a = blank_object(machine);
    a.tls_data = alloc::vec![0; 16];
    a.tls_bss_size = 0x2000;
    a.tls_align = 8;
    a.text = text;
    a.symbols = alloc::vec![
        sym("", NativeSymSection::Undef, 0, 0, 0),
        sym("tl", NativeSymSection::Tls, 4, 0, 6),
        sym("ext", NativeSymSection::Undef, 0, 1, 6),
        sym(TLS_GET_ADDR, NativeSymSection::Undef, 0, 1, 0),
        sym(TLS_MODULE_BASE, NativeSymSection::Undef, 0, 1, 6),
    ];
    a.text_relocs = (relocs.iter())
        .map(|&(offset, sym_idx, rtype, addend)| NativeReloc {
            offset,
            sym_idx,
            rtype,
            addend,
        })
        .collect();
    let mut b = blank_object(machine);
    b.tls_bss_size = 4;
    b.tls_align = 4;
    b.symbols = alloc::vec![
        sym("", NativeSymSection::Undef, 0, 0, 0),
        sym("ext", NativeSymSection::Tls, 0, 1, 6),
    ];
    alloc::vec![a, b]
}

/// Each x86-64 model's sequence becomes its local-exec form, without its
/// `__tls_get_addr` call. The block, 0x2014 bytes
/// rounded to 0x2018, ends at the thread pointer: `ext` at -8, `tl` -0x2014.
#[test]
fn foreign_x86_64_thread_local_sequences_become_local_exec() {
    use crate::badc_codegen::elf_reloc_types::{
        R_X86_64_DTPOFF32, R_X86_64_GOTPC32_TLSDESC, R_X86_64_GOTPCRELX, R_X86_64_GOTTPOFF,
        R_X86_64_TLSDESC_CALL, R_X86_64_TLSGD, R_X86_64_TLSLD,
    };
    let code: &[&[u8]] = &[
        &[0x48, 0x8b, 0x05, 0, 0, 0, 0], // 0: mov ext@gottpoff(%rip), %rax
        &[0x4c, 0x03, 0x25, 0, 0, 0, 0], // 7: add ext@gottpoff(%rip), %r12
        &[0x48, 0x03, 0x0d, 0, 0, 0, 0], // 14: add ext@gottpoff(%rip), %rcx
        &[0x4c, 0x8b, 0x0d, 0, 0, 0, 0], // 21: mov tl@gottpoff(%rip), %r9
        &[0x66, 0x48, 0x8d, 0x3d, 0, 0, 0, 0], // 28: data16 lea ext@tlsgd(%rip), %rdi
        &[0x66, 0x66, 0x48, 0xe8, 0, 0, 0, 0], // 36: call __tls_get_addr@plt
        &[0x66, 0x48, 0x8d, 0x3d, 0, 0, 0, 0], // 44: the -fno-plt form
        &[0x66, 0x48, 0xff, 0x15, 0, 0, 0, 0], // 52: call *__tls_get_addr@gotpcrel
        &[0x48, 0x8d, 0x3d, 0, 0, 0, 0], // 60: lea tl@tlsld(%rip), %rdi
        &[0xe8, 0, 0, 0, 0],             // 67: call __tls_get_addr@plt
        &[0x8b, 0x80, 0, 0, 0, 0],       // 72: mov tl@dtpoff(%rax), %eax
        &[0x48, 0x8d, 0x3d, 0, 0, 0, 0], // 78: lea tl@tlsld(%rip), %rdi
        &[0xff, 0x15, 0, 0, 0, 0],       // 85: call *__tls_get_addr@gotpcrel
        &[0x4c, 0x8d, 0x05, 0, 0, 0, 0], // 91: lea ext@tlsdesc(%rip), %r8
        &[0xff, 0x10],                   // 98: call *ext@tlscall(%rax)
        &[0x48, 0x8d, 0x05, 0, 0, 0, 0], // 100: lea base@tlsdesc(%rip), %rax
        &[0xff, 0x10],                   // 107: call *base@tlscall(%rax)
        &[0x64, 0x8b, 0x90, 0, 0, 0, 0], // 109: mov %fs:tl@dtpoff(%rax), %edx
    ];
    let relocs = [
        (3, 2, R_X86_64_GOTTPOFF, -4),
        (10, 2, R_X86_64_GOTTPOFF, -4),
        (17, 2, R_X86_64_GOTTPOFF, -4),
        (24, 1, R_X86_64_GOTTPOFF, -4),
        (32, 2, R_X86_64_TLSGD, -4),
        (40, 3, R_X86_64_PLT32, -4),
        (48, 2, R_X86_64_TLSGD, -4),
        (56, 3, R_X86_64_GOTPCRELX, -4),
        (63, 1, R_X86_64_TLSLD, -4),
        (68, 3, R_X86_64_PLT32, -4),
        (74, 1, R_X86_64_DTPOFF32, 0),
        (81, 1, R_X86_64_TLSLD, -4),
        (87, 3, R_X86_64_GOTPCRELX, -4),
        (94, 2, R_X86_64_GOTPC32_TLSDESC, -4),
        (98, 2, R_X86_64_TLSDESC_CALL, 0),
        (103, 4, R_X86_64_GOTPC32_TLSDESC, -4),
        (107, 4, R_X86_64_TLSDESC_CALL, 0),
        (112, 1, R_X86_64_DTPOFF32, 0),
    ];
    let objs = tls_accessor(NativeMachine::X86_64, code.concat(), &relocs);
    let merged = link_native_objects(&objs).expect("link");
    assert!(merged.imports.is_empty(), "{:?}", merged.imports);
    let ext = (-8i32).to_le_bytes();
    let tl = (-0x2014i32).to_le_bytes();
    let load_tp = [0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0];
    let want: &[&[u8]] = &[
        &[0x48, 0xc7, 0xc0],
        &ext, // mov $-8, %rax
        &[0x49, 0x81, 0xc4],
        &ext, // add $-8, %r12
        &[0x48, 0x8d, 0x89],
        &ext, // lea -8(%rcx), %rcx
        &[0x49, 0xc7, 0xc1],
        &tl, // mov $-0x2014, %r9
        &load_tp,
        &[0x48, 0x8d, 0x80],
        &ext, // lea -8(%rax), %rax
        &load_tp,
        &[0x48, 0x8d, 0x80],
        &ext,
        &[0x66; 3],
        &load_tp,
        &[0x8b, 0x80],
        &tl, // mov -0x2014(%rax), %eax
        &[0x66; 4],
        &load_tp,
        &[0x49, 0xc7, 0xc0],
        &ext, // mov $-8, %r8
        &[0x66, 0x90],
        &[0x48, 0xc7, 0xc0, 0, 0, 0, 0], // mov $0, %rax
        &[0x66, 0x90],
        &[0x64, 0x8b, 0x90],
        &tl, // mov %fs:-0x2014(%rax), %edx
    ];
    assert_eq!(&merged.text[..116], &want.concat()[..]);

    // Refused: bytes not the sequence, a sequence without its call.
    let err = |code: &[u8], relocs: &[(u64, usize, u32, i64)]| {
        let objs = tls_accessor(NativeMachine::X86_64, code.to_vec(), relocs);
        format!("{}", link_native_objects(&objs).expect_err("refused"))
    };
    let msg = err(
        &[0x48, 0x8d, 0x05, 0, 0, 0, 0],
        &[(3, 2, R_X86_64_GOTTPOFF, -4)],
    );
    assert!(msg.contains("cannot rewrite R_X86_64_GOTTPOFF"), "{msg}");
    let msg = err(
        &[
            0x66, 0x48, 0x8d, 0x3d, 0, 0, 0, 0, 0x66, 0x66, 0x48, 0xe8, 0, 0, 0, 0,
        ],
        &[(4, 2, R_X86_64_TLSGD, -4)],
    );
    assert!(msg.contains("`__tls_get_addr`"), "{msg}");
    let objs = tls_accessor(
        NativeMachine::X86_64,
        code.concat(),
        &[(3, 2, R_X86_64_GOTTPOFF, -4)],
    );
    let msg = format!(
        "{}",
        link_native_objects_with_options(&objs, true).expect_err("a shared library")
    );
    assert!(msg.contains("unsupported R_X86_64_GOTTPOFF"), "{msg}");
}

/// The aarch64 counterparts, `movz` / `movk` of `ext`'s offset 0x2020 (the
/// block starts past the 16-byte TCB).
#[test]
fn foreign_aarch64_thread_local_sequences_become_local_exec() {
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_TLSDESC_ADD_LO12, R_AARCH64_TLSDESC_ADR_PAGE21, R_AARCH64_TLSDESC_CALL,
        R_AARCH64_TLSDESC_LD64_LO12, R_AARCH64_TLSGD_ADD_LO12_NC, R_AARCH64_TLSGD_ADR_PAGE21,
        R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC,
    };
    let words = |w: &[u32]| -> Vec<u8> { w.iter().flat_map(|w| w.to_le_bytes()).collect() };
    let nop = 0xd503_201f;
    let code = words(&[
        0x9000_0003, // 0: adrp x3, :gottprel:ext
        0xf940_0063, // 4: ldr x3, [x3, :gottprel_lo12:ext]
        0x9000_0000, // 8: adrp x0, :tlsgd:ext
        0x9100_0000, // 12: add x0, x0, :tlsgd_lo12:ext
        0x9400_0000, // 16: bl __tls_get_addr
        nop,         // 20
        0x9000_0000, // 24: adrp x0, :tlsdesc:ext
        0xf940_0001, // 28: ldr x1, [x0, :tlsdesc_lo12:ext]
        0x9100_0000, // 32: add x0, x0, :tlsdesc_lo12:ext
        0xd63f_0020, // 36: blr x1
    ]);
    let relocs = [
        (0, 2, R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, 0),
        (4, 2, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC, 0),
        (8, 2, R_AARCH64_TLSGD_ADR_PAGE21, 0),
        (12, 2, R_AARCH64_TLSGD_ADD_LO12_NC, 0),
        (16, 3, R_AARCH64_CALL26, 0),
        (24, 2, R_AARCH64_TLSDESC_ADR_PAGE21, 0),
        (28, 2, R_AARCH64_TLSDESC_LD64_LO12, 0),
        (32, 2, R_AARCH64_TLSDESC_ADD_LO12, 0),
        (36, 2, R_AARCH64_TLSDESC_CALL, 0),
    ];
    let objs = tls_accessor(NativeMachine::Aarch64, code, &relocs);
    let merged = link_native_objects(&objs).expect("link");
    assert!(merged.imports.is_empty(), "{:?}", merged.imports);
    let movz = |rd: u32| 0xd2a0_0000 | rd;
    let movk = |rd: u32| 0xf280_0000 | 0x2020 << 5 | rd;
    let want = words(&[
        movz(3),
        movk(3),
        movz(0),
        movk(0),
        0xd53b_d041, // mrs x1, tpidr_el0
        0x8b00_0020, // add x0, x1, x0
        movz(0),
        movk(0),
        nop,
        nop,
    ]);
    assert_eq!(&merged.text[..40], &want[..]);

    // The `movk` continues the `movz` only in the register the page took.
    let objs = tls_accessor(
        NativeMachine::Aarch64,
        words(&[0x9000_0003, 0xf940_0064]),
        &relocs[..2],
    );
    let msg = format!("{}", link_native_objects(&objs).expect_err("x4 from x3"));
    assert!(
        msg.contains("cannot rewrite R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC"),
        "{msg}"
    );
}

/// `libtl.so` exporting `ext`, as a thread-local or an ordinary object.
fn tls_library(machine: NativeMachine, tls: bool) -> SharedLibrary {
    let ext = || ["ext".to_string()].into_iter().collect();
    SharedLibrary {
        soname: "libtl.so".to_string(),
        machine,
        exports: ext(),
        slot_exports: Default::default(),
        data_exports: if tls { Default::default() } else { ext() },
        tls_exports: if tls { ext() } else { Default::default() },
        object_sizes: Default::default(),
        export_symbols: Default::default(),
        export_versions: Default::default(),
        from_image: true,
        load: Default::default(),
        export_ordinals: Default::default(),
        export_hints: Default::default(),
        references: Default::default(),
        protected_exports: Default::default(),
    }
}

/// An initial-exec reference to a thread-local a shared library
/// defines keeps its code and reads the GOT slot of an import, which
/// the loader fills with the variable's offset from the thread pointer.
#[test]
fn an_initial_exec_reference_to_a_library_thread_local_reads_a_got_slot() {
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC,
        R_X86_64_GOTTPOFF,
    };
    let words = |w: &[u32]| -> Vec<u8> { w.iter().flat_map(|w| w.to_le_bytes()).collect() };
    let cases = [
        (
            NativeMachine::X86_64,
            alloc::vec![
                0x48, 0x8b, 0x05, 0, 0, 0, 0, // mov ext@gottpoff(%rip), %rax
                0x4c, 0x03, 0x25, 0, 0, 0, 0, // add ext@gottpoff(%rip), %r12
            ],
            alloc::vec![
                (3, 2, R_X86_64_GOTTPOFF, -4),
                (10, 2, R_X86_64_GOTTPOFF, -4)
            ],
        ),
        (
            NativeMachine::Aarch64,
            words(&[
                0x9000_0003, // adrp x3, :gottprel:ext
                0xf940_0063, // ldr x3, [x3, :gottprel_lo12:ext]
            ]),
            alloc::vec![
                (0, 2, R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, 0),
                (4, 2, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC, 0),
            ],
        ),
    ];
    for (machine, code, relocs) in cases {
        let objs = tls_accessor(machine, code.clone(), &relocs);
        let lib = tls_library(machine, true);
        let merged = link_native_objects_with_shared_libs(&objs[..1], false, &[lib]).expect("link");
        assert_eq!(merged.imports, ["ext"], "{machine:?}");
        assert_eq!(merged.tls_imports, [0].into(), "{machine:?}");
        assert_eq!(merged.dylibs, ["libtl.so"], "{machine:?}");
        assert_eq!(&merged.text[..code.len()], &code[..], "{machine:?}");
        let sites: Vec<_> = (merged.pending_imports.iter())
            .map(|p| {
                (
                    p.text_offset,
                    p.import_index,
                    p.rtype,
                    p.addend,
                    p.slot_load,
                )
            })
            .collect();
        let want: Vec<_> = (relocs.iter())
            .map(|&(at, _, rtype, addend)| (at, 0, rtype, addend, true))
            .collect();
        assert_eq!(sites, want, "{machine:?}");
    }
}

/// The general-dynamic and descriptor sequences reaching a shared
/// library's thread-local become initial-exec ones, reading the GOT
/// slot of the thread-local's import, without the
/// `__tls_get_addr` call.
#[test]
fn a_library_thread_locals_dynamic_sequences_become_initial_exec() {
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_TLSDESC_ADD_LO12, R_AARCH64_TLSDESC_ADR_PAGE21, R_AARCH64_TLSDESC_CALL,
        R_AARCH64_TLSDESC_LD64_LO12, R_AARCH64_TLSGD_ADD_LO12_NC, R_AARCH64_TLSGD_ADR_PAGE21,
        R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC,
        R_X86_64_GOTPC32_TLSDESC, R_X86_64_GOTPCRELX, R_X86_64_GOTTPOFF, R_X86_64_TLSDESC_CALL,
        R_X86_64_TLSGD,
    };
    let link = |machine, code: Vec<u8>, relocs: &[(u64, usize, u32, i64)]| {
        let objs = tls_accessor(machine, code, relocs);
        let lib = tls_library(machine, true);
        let merged = link_native_objects_with_shared_libs(&objs[..1], false, &[lib]).expect("link");
        assert_eq!(merged.imports, ["ext"], "{machine:?}");
        assert_eq!(merged.tls_imports, [0].into(), "{machine:?}");
        let slots: Vec<_> = (merged.pending_imports.iter())
            .map(|p| {
                (
                    p.text_offset,
                    p.import_index,
                    p.rtype,
                    p.addend,
                    p.slot_load,
                )
            })
            .collect();
        (merged.text, slots)
    };
    let x86_64: &[&[u8]] = &[
        &[0x66, 0x48, 0x8d, 0x3d, 0, 0, 0, 0], // 0: data16 lea ext@tlsgd(%rip), %rdi
        &[0x66, 0x66, 0x48, 0xe8, 0, 0, 0, 0], // 8: call __tls_get_addr@plt
        &[0x66, 0x48, 0x8d, 0x3d, 0, 0, 0, 0], // 16: the -fno-plt form
        &[0x66, 0x48, 0xff, 0x15, 0, 0, 0, 0], // 24: call *__tls_get_addr@gotpcrel
        &[0x4c, 0x8d, 0x05, 0, 0, 0, 0],       // 32: lea ext@tlsdesc(%rip), %r8
        &[0xff, 0x10],                         // 39: call *ext@tlscall(%rax)
    ];
    let (text, slots) = link(
        NativeMachine::X86_64,
        x86_64.concat(),
        &[
            (4, 2, R_X86_64_TLSGD, -4),
            (12, 3, R_X86_64_PLT32, -4),
            (20, 2, R_X86_64_TLSGD, -4),
            (28, 3, R_X86_64_GOTPCRELX, -4),
            (35, 2, R_X86_64_GOTPC32_TLSDESC, -4),
            (39, 2, R_X86_64_TLSDESC_CALL, 0),
        ],
    );
    let load_tp = [0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0];
    let want: &[&[u8]] = &[
        &load_tp,
        &[0x48, 0x03, 0x05, 0, 0, 0, 0], // add ext@gottpoff(%rip), %rax
        &load_tp,
        &[0x48, 0x03, 0x05, 0, 0, 0, 0],
        &[0x4c, 0x8b, 0x05, 0, 0, 0, 0], // mov ext@gottpoff(%rip), %r8
        &[0x66, 0x90],
    ];
    assert_eq!(&text[..41], &want.concat()[..]);
    let gottpoff = |at| (at, 0, R_X86_64_GOTTPOFF, -4, true);
    assert_eq!(slots, [gottpoff(12), gottpoff(28), gottpoff(35)]);

    let words = |w: &[u32]| -> Vec<u8> { w.iter().flat_map(|w| w.to_le_bytes()).collect() };
    let nop = 0xd503_201f;
    let (text, slots) = link(
        NativeMachine::Aarch64,
        words(&[
            0x9000_0000, // 0: adrp x0, :tlsgd:ext
            0x9100_0000, // 4: add x0, x0, :tlsgd_lo12:ext
            0x9400_0000, // 8: bl __tls_get_addr
            nop,         // 12
            0x9000_0000, // 16: adrp x0, :tlsdesc:ext
            0xf940_0001, // 20: ldr x1, [x0, :tlsdesc_lo12:ext]
            0x9100_0000, // 24: add x0, x0, :tlsdesc_lo12:ext
            0xd63f_0020, // 28: blr x1
        ]),
        &[
            (0, 2, R_AARCH64_TLSGD_ADR_PAGE21, 0),
            (4, 2, R_AARCH64_TLSGD_ADD_LO12_NC, 0),
            (8, 3, R_AARCH64_CALL26, 0),
            (16, 2, R_AARCH64_TLSDESC_ADR_PAGE21, 0),
            (20, 2, R_AARCH64_TLSDESC_LD64_LO12, 0),
            (24, 2, R_AARCH64_TLSDESC_ADD_LO12, 0),
            (28, 2, R_AARCH64_TLSDESC_CALL, 0),
        ],
    );
    let want = words(&[
        0x9000_0000, // adrp x0, :gottprel:ext
        0xf940_0000, // ldr x0, [x0, :gottprel_lo12:ext]
        0xd53b_d041, // mrs x1, tpidr_el0
        0x8b00_0020, // add x0, x1, x0
        0x9000_0000,
        0xf940_0000,
        nop,
        nop,
    ]);
    assert_eq!(&text[..32], &want[..]);
    let page = |at| (at, 0, R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, 0, true);
    let in_page = |at| (at, 0, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC, 0, true);
    assert_eq!(slots, [page(0), in_page(4), page(16), in_page(20)]);
}

/// A local-exec or local-dynamic access cannot reach a shared
/// library's thread-local, and a sequence the rewrite does not
/// recognize is refused.
#[test]
fn a_library_thread_local_is_refused_to_the_other_models() {
    use crate::badc_codegen::elf_reloc_types::{
        R_X86_64_DTPOFF32, R_X86_64_TLSGD, R_X86_64_TPOFF32,
    };
    let refused = |code: &[u8], relocs: &[(u64, usize, u32, i64)]| {
        let objs = tls_accessor(NativeMachine::X86_64, code.to_vec(), relocs);
        let lib = tls_library(NativeMachine::X86_64, true);
        let err = link_native_objects_with_shared_libs(&objs[..1], false, &[lib]);
        format!("{}", err.expect_err("refused"))
    };
    for (code, rtype, name) in [
        (
            &[0x48, 0x81, 0xc0, 0, 0, 0, 0][..],
            R_X86_64_TPOFF32,
            "R_X86_64_TPOFF32 (23)",
        ), // add $ext@tpoff, %rax
        (
            &[0x8b, 0x80, 0, 0, 0, 0, 0][..],
            R_X86_64_DTPOFF32,
            "R_X86_64_DTPOFF32 (21)",
        ), // mov ext@dtpoff(%rax), %eax
    ] {
        let msg = refused(code, &[(2, 2, rtype, 0)]);
        assert!(
            msg.contains(&format!(
                "{name} against symbol `ext`, a thread-local of shared library `libtl.so`: \
                     a local-exec or local-dynamic access reaches only the executable's own \
                     thread-locals"
            )),
            "{msg}"
        );
    }
    let msg = refused(
        &[
            0x48, 0x8d, 0x3d, 0, 0, 0, 0, // lea ext@tlsgd(%rip), %rdi, no data16
            0x66, 0x66, 0x48, 0xe8, 0, 0, 0, 0, // call __tls_get_addr@plt
        ],
        &[(3, 2, R_X86_64_TLSGD, -4), (11, 3, R_X86_64_PLT32, -4)],
    );
    assert!(
        msg.contains("cannot rewrite R_X86_64_TLSGD (19) against symbol `ext` to initial-exec"),
        "{msg}"
    );
}

/// A thread-local access binds no library's ordinary symbol, and no
/// other reference binds a library's thread-local: neither names an
/// address the loader could give the other, so both are refused.
#[test]
fn a_thread_local_and_an_ordinary_symbol_do_not_bind_to_each_other() {
    use crate::badc_codegen::elf_reloc_types::R_X86_64_GOTTPOFF;
    let link = |obj: NativeObject, tls: bool| {
        let lib = tls_library(NativeMachine::X86_64, tls);
        let err = link_native_objects_with_shared_libs(&[obj], false, &[lib]);
        format!("{}", err.expect_err("refused"))
    };
    let objs = tls_accessor(
        NativeMachine::X86_64,
        alloc::vec![0x48, 0x8b, 0x05, 0, 0, 0, 0], // mov ext@gottpoff(%rip), %rax
        &[(3, 2, R_X86_64_GOTTPOFF, -4)],
    );
    let msg = link(objs[0].clone(), false);
    assert!(
        msg.contains(
            "`ext` is accessed as a thread-local but shared library `libtl.so` defines it \
                 as an ordinary symbol"
        ),
        "{msg}"
    );
    let ordinary = |text: bool| {
        let mut o = blank_object(NativeMachine::X86_64);
        o.symbols = alloc::vec![
            NativeSymbol {
                name: String::new(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 0,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
            NativeSymbol {
                name: "ext".to_string(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 1,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
        ];
        let reloc = |offset, rtype, addend| NativeReloc {
            offset,
            sym_idx: 1,
            rtype,
            addend,
        };
        if text {
            // `movl ext(%rip), %eax`
            o.text = alloc::vec![0x8b, 0x05, 0, 0, 0, 0];
            o.text_relocs = alloc::vec![reloc(2, R_X86_64_PC32, -4)];
        } else {
            // `void *p = &ext;`
            o.data = alloc::vec![0; 8];
            o.data_relocs = alloc::vec![reloc(0, R_X86_64_64, 0)];
        }
        o
    };
    for text in [true, false] {
        let msg = link(ordinary(text), true);
        assert!(
            msg.contains(
                "`ext` is a thread-local of shared library `libtl.so` but is referenced as \
                     an ordinary symbol"
            ),
            "{msg}"
        );
    }
}

/// A thread-local definition listed only in an object's badc note is
/// strong against another object's weak and strong table entries.
#[test]
fn a_note_only_thread_local_definition_is_strong() {
    // mov %fs:0, %rax; add $0, %rax -- an access the note names.
    let access = || {
        let mut o = blank_object(NativeMachine::X86_64);
        o.text = alloc::vec![0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0, 0x48, 0x81, 0xc0];
        o.text.extend_from_slice(&[0; 4]);
        o.elf_tpoff_fixups = alloc::vec![(12, ElfTpoffTarget::Extern("tw".to_string()))];
        o
    };
    let definer = |binding: Option<u8>| {
        let mut o = blank_object(NativeMachine::X86_64);
        o.tls_data = alloc::vec![0; 8];
        o.tls_align = 8;
        o.tls_symbols = alloc::vec![("tw".to_string(), 0, 8)];
        if let Some(binding) = binding {
            o.symbols = alloc::vec![NativeSymbol {
                name: "tw".to_string(),
                section: NativeSymSection::Tls,
                value: 0,
                size: 8,
                binding,
                kind: 6,
                visibility: 0,
                input_section: None,
            }];
        }
        o
    };
    let tpoff = |objs: &[NativeObject]| {
        let merged = link_native_objects(objs).expect("link");
        i32::from_le_bytes(merged.text[12..16].try_into().unwrap())
    };
    // The 16-byte block ends at the thread pointer: the first definer's
    // copy sits at -16, the second's at -8.
    assert_eq!(tpoff(&[access(), definer(Some(2)), definer(None)]), -8);
    assert_eq!(tpoff(&[access(), definer(None), definer(Some(2))]), -16);
    let err = link_native_objects(&[access(), definer(Some(1)), definer(None)])
        .expect_err("two strong definitions");
    assert!(
        format!("{err}").contains("multiple definition of `tw`"),
        "{err}"
    );
}

/// A noted thread-local access no unit defines is an undefined
/// reference, and one to a shared library's thread-local is refused:
/// the noted forms reach the image's own block only.
#[test]
fn a_noted_access_to_an_undefined_thread_local_is_diagnosed() {
    let mut obj = blank_object(NativeMachine::X86_64);
    // mov %fs:0, %rax; add $0, %rax
    obj.text = alloc::vec![0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0, 0x48, 0x81, 0xc0];
    obj.text.extend_from_slice(&[0; 4]);
    obj.elf_tpoff_fixups = alloc::vec![(12, ElfTpoffTarget::Extern("ext".to_string()))];
    let err = link_native_objects(core::slice::from_ref(&obj)).expect_err("undefined");
    assert!(
        format!("{err}").contains("undefined reference to `ext`"),
        "{err}"
    );
    let lib = tls_library(NativeMachine::X86_64, true);
    let err = link_native_objects_with_shared_libs(&[obj], false, &[lib]).expect_err("lib");
    assert!(
        format!("{err}").contains(
            "`ext` is a thread-local of shared library `libtl.so`, and this access reaches \
                 only the image's own thread-locals"
        ),
        "{err}"
    );
}

/// A shared-library data object an object reads directly, as
/// another compiler's code does, gets a copy in `.bss` at the size
/// and alignment the library states, the image's data raised to that
/// alignment, bound to the library's object at the version the library
/// gives it by a copy relocation, and to the library as a load-time need,
/// whatever badc's note says of the name. A library that states no size
/// cannot give one; without copies the read is refused and a `lea` loads
/// the slot.
#[test]
fn a_library_object_read_directly_gets_a_copy() {
    let shaped = |sizes: bool, align: u64| SharedLibrary {
        soname: "libcnt.so".to_string(),
        machine: NativeMachine::X86_64,
        exports: ["counter".to_string()].into_iter().collect(),
        slot_exports: Default::default(),
        data_exports: ["counter".to_string()].into_iter().collect(),
        tls_exports: Default::default(),
        object_sizes: if sizes {
            [("counter".to_string(), (24, align))].into_iter().collect()
        } else {
            Default::default()
        },
        export_symbols: Default::default(),
        export_versions: [("counter".to_string(), "CNT_1".to_string())]
            .into_iter()
            .collect(),
        from_image: true,
        load: Default::default(),
        export_ordinals: Default::default(),
        export_hints: Default::default(),
        references: Default::default(),
        protected_exports: Default::default(),
    };
    let lib = |sizes: bool| shaped(sizes, 8);
    // `movl counter(%rip), %eax`, or `leaq counter(%rip), %rax`.
    let reader = |routed: bool, text: &[u8]| {
        let mut o = blank_object(NativeMachine::X86_64);
        o.text = text.to_vec();
        o.bss_size = 4;
        o.symbols = alloc::vec![
            NativeSymbol {
                name: String::new(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 0,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
            NativeSymbol {
                name: "counter".to_string(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 1,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
        ];
        o.text_relocs = alloc::vec![NativeReloc {
            offset: text.len() as u64 - 4,
            sym_idx: 1,
            rtype: R_X86_64_PC32,
            addend: -4,
        }];
        if routed {
            o.extern_data_names = alloc::vec!["counter".to_string()];
        }
        o
    };
    let movl: &[u8] = &[0x8b, 0x05, 0, 0, 0, 0];
    let leaq: &[u8] = &[0x48, 0x8d, 0x05, 0, 0, 0, 0];
    for routed in [false, true] {
        let merged =
            link_native_objects_with_shared_libs(&[reader(routed, movl)], false, &[lib(true)])
                .expect("link");
        let copy = merged.defined.get("counter").expect("the copy is defined");
        assert_eq!(
            (copy.section, copy.value, copy.size),
            (NativeSymSection::Bss, 8, 24),
            "past the unit's 4 bytes, on the object's alignment"
        );
        assert_eq!(
            merged.copy_relocs,
            alloc::vec![("counter".to_string(), "counter".to_string())]
        );
        let at = merged.dylibs.iter().position(|d| d == "libcnt.so");
        let library = merged.copy_libraries.get("counter").cloned();
        assert_eq!(
            library,
            Some((at.unwrap() as u32, Some(Some("CNT_1".to_string()))))
        );
    }
    let merged =
        link_native_objects_with_shared_libs(&[reader(false, movl)], false, &[shaped(true, 64)])
            .expect("link");
    let copy = merged.defined.get("counter").expect("the copy is defined");
    assert_eq!((copy.value, merged.data_align % 64), (64, 0));

    let err = link_native_objects_with_shared_libs(&[reader(false, movl)], false, &[lib(false)])
        .expect_err("no size, no copy");
    assert!(format!("{err}").contains("states no size"), "{err}");

    let no_copies = LinkOptions {
        format: BinaryFormat::MachO,
        ..Default::default()
    };
    let err = link_native_objects_with(&[reader(true, movl)], &[lib(true)], &no_copies)
        .expect_err("no copy relocation");
    assert!(
        format!("{err}").contains("uses it in place or at an offset"),
        "{err}"
    );
    let merged = link_native_objects_with(&[reader(true, leaq)], &[lib(true)], &no_copies)
        .expect("a lea loads the slot");
    assert!(merged.copy_relocs.is_empty());
}

/// A data slot holding a shared-library data object's address has
/// no GOT to go through, so it asks for a copy even from an object
/// whose note routes its code's references through the GOT, and the
/// slot takes the copy's address, not the import's call stub.
#[test]
fn a_data_initializer_naming_a_library_object_gets_a_copy() {
    use crate::badc_codegen::elf_reloc_types::R_X86_64_64;
    let lib = SharedLibrary {
        soname: "libcnt.so".to_string(),
        machine: NativeMachine::X86_64,
        exports: ["counter".to_string()].into_iter().collect(),
        slot_exports: Default::default(),
        data_exports: ["counter".to_string()].into_iter().collect(),
        tls_exports: Default::default(),
        object_sizes: [("counter".to_string(), (4, 4))].into_iter().collect(),
        export_symbols: Default::default(),
        export_versions: Default::default(),
        from_image: true,
        load: Default::default(),
        export_ordinals: Default::default(),
        export_hints: Default::default(),
        references: Default::default(),
        protected_exports: Default::default(),
    };
    let mut o = blank_object(NativeMachine::X86_64);
    // `int *const counter_addr = &counter;`
    o.relro = alloc::vec![0; 8];
    o.relro_align = 8;
    o.symbols = alloc::vec![
        NativeSymbol {
            name: String::new(),
            section: NativeSymSection::Undef,
            value: 0,
            size: 0,
            binding: 0,
            kind: 0,
            visibility: 0,
            input_section: None,
        },
        NativeSymbol {
            name: "counter".to_string(),
            section: NativeSymSection::Undef,
            value: 0,
            size: 0,
            binding: 1,
            kind: 0,
            visibility: 0,
            input_section: None,
        },
    ];
    o.relro_relocs = alloc::vec![NativeReloc {
        offset: 0,
        sym_idx: 1,
        rtype: R_X86_64_64,
        addend: 0,
    }];
    o.extern_data_names = alloc::vec!["counter".to_string()];
    let merged = link_native_objects_with_shared_libs(&[o], false, &[lib]).expect("link");
    let copy = merged.defined.get("counter").expect("the copy is defined");
    assert_eq!(copy.section, NativeSymSection::Bss);
    assert!(
        merged.data_import_refs.is_empty(),
        "no slot points at a stub"
    );
    assert!(
            merged
                .data_abs_relocs
                .iter()
                .any(|r| matches!(r.target, MergedTarget::Data(at) if at as u64 == merged.data.len() as u64 + copy.value)),
            "the slot holds the copy's address"
        );
}

/// `/FAILIFMISMATCH`: inputs that agree on a key link; two values for
/// one key stop the link, naming both inputs.
#[test]
fn a_mismatch_key_takes_one_value_across_the_link() {
    let with = |source: &str, pairs: &[(&str, &str)]| NativeObject {
        source: source.to_string(),
        mismatch_keys: (pairs.iter())
            .map(|&(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        ..blank_object(NativeMachine::X86_64)
    };
    let a = with(
        "a.obj",
        &[
            ("_MSC_VER", "1900"),
            ("RuntimeLibrary", "MD_DynamicRelease"),
        ],
    );
    let b = with("b.obj", &[("_MSC_VER", "1900")]);
    let c = with("c.obj", &[("RuntimeLibrary", "MT_StaticRelease")]);
    assert!(check_mismatch_keys(&[a.clone(), b]).is_ok());
    let err = check_mismatch_keys(&[a, c]).unwrap_err().to_string();
    assert!(
        err.contains(
            "`/FAILIFMISMATCH` key `RuntimeLibrary` is `MD_DynamicRelease` in a.obj \
                 and `MT_StaticRelease` in c.obj"
        ),
        "{err}"
    );
}
