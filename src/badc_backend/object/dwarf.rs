//! DWARF emitter for a final image: `.debug_info`, `.debug_abbrev`,
//! `.debug_line`, `.debug_str` and `.debug_frame` over committed
//! addresses. The relocatable form lives in `dwarf_reloc`.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use super::{Build, Target};
use crate::badc_codegen::layout::pad_to_align as pad_to_alignment;
use crate::badc_codegen::program::Program;
use crate::badc_codegen::types;
use crate::badc_codegen::types::Ty;

// DWARF spec constants ----  Names mirror the DWARF 4 standard's
// `DW_*` identifiers so a reader cross-referencing the spec or another
// emitter can match them at a glance.

const DW_ATE_BOOLEAN: u8 = 0x02;
const DW_ATE_FLOAT: u8 = 0x04;
const DW_ATE_SIGNED: u8 = 0x05;
const DW_ATE_SIGNED_CHAR: u8 = 0x06;
const DW_ATE_UNSIGNED: u8 = 0x07;
const DW_ATE_UNSIGNED_CHAR: u8 = 0x08;

const DW_OP_FBREG: u8 = 0x91;

const DW_LNS_COPY: u8 = 0x01;
const DW_LNS_ADVANCE_PC: u8 = 0x02;
const DW_LNS_ADVANCE_LINE: u8 = 0x03;
const DW_LNS_SET_FILE: u8 = 0x04;
const DW_LNS_SET_COLUMN: u8 = 0x05;
const DW_LNS_SET_PROLOGUE_END: u8 = 0x0a;

const DW_LNE_END_SEQUENCE: u8 = 0x01;

use crate::badc_codegen::ssa::cfi;
/// `DW_CFA_advance_loc` is encoded as an opcode-with-operand: the top two
/// bits are `0b01` (= 0x40) and the low six bits carry the factored delta.
use crate::badc_codegen::ssa::cfi::{
    DW_CFA_ADVANCE_LOC_HI, DW_CFA_ADVANCE_LOC1, DW_CFA_ADVANCE_LOC2, DW_CFA_ADVANCE_LOC4,
    DW_CFA_DEF_CFA, DW_CFA_NEGATE_RA_STATE, DW_CFA_OFFSET_HI, DW_CFA_RESTORE_HI, DW_CFA_UNDEFINED,
    write_sleb128, write_uleb128,
};
use crate::badc_codegen::{A64Unwind, FnUnwind};

const AARCH64_REG_X29: u8 = 29;
const AARCH64_REG_X30: u8 = 30;
const AARCH64_REG_SP: u8 = 31;

const X86_64_REG_RBP: u8 = 6;
const X86_64_REG_RSP: u8 = 7;
const X86_64_REG_RA: u8 = 16;

/// The byte vectors the emitter produces.
#[derive(Default)]
pub(crate) struct DwarfSections {
    pub debug_info: Vec<u8>,
    pub debug_abbrev: Vec<u8>,
    pub debug_line: Vec<u8>,
    pub debug_str: Vec<u8>,
    pub debug_frame: Vec<u8>,
    /// A linked image's other `.debug_*` sections, by name. The ELF and
    /// PE writers emit them; no Mach-O input carries one.
    pub other: Vec<(String, Vec<u8>)>,
}

/// `.debug_aranges` (DWARF 5 6.1.2, version 2) of `units`, for 8-byte
/// addresses; a unit with no range has no set.
pub(crate) fn aranges(units: &[super::dwarf_read::UnitRanges]) -> Vec<u8> {
    let mut out = Vec::new();
    for unit in units.iter().filter(|u| !u.ranges.is_empty()) {
        let wide = unit.offset_size == 8;
        let mut set = Vec::new();
        set.extend_from_slice(&2u16.to_le_bytes());
        match wide {
            true => set.extend_from_slice(&(unit.offset as u64).to_le_bytes()),
            false => set.extend_from_slice(&(unit.offset as u32).to_le_bytes()),
        }
        set.extend_from_slice(&[8, 0]);
        // The tuples start at a multiple of twice the address size.
        let length = if wide { 12 } else { 4 };
        set.resize((length + set.len()).next_multiple_of(16) - length, 0);
        for &(low, high) in &unit.ranges {
            set.extend_from_slice(&low.to_le_bytes());
            set.extend_from_slice(&(high - low).to_le_bytes());
        }
        set.extend_from_slice(&[0; 16]);
        match wide {
            true => {
                out.extend_from_slice(&u32::MAX.to_le_bytes());
                out.extend_from_slice(&(set.len() as u64).to_le_bytes());
            }
            false => out.extend_from_slice(&(set.len() as u32).to_le_bytes()),
        }
        out.extend_from_slice(&set);
    }
    out
}

/// The `.debug_frame` of an image's functions, its PLT pool and its
/// `_start` stub. The rest of an image's DWARF is its units' relocatable
/// emission at the image's addresses (`image::image_dwarf`).
pub(crate) fn frame_table(
    build: &Build,
    target: Target,
    code_vmaddr: u64,
    start_stub_range: Option<(u64, u64)>,
) -> Vec<u8> {
    let subs = collect_subprograms(build, target, code_vmaddr);
    build_debug_frame(
        target,
        &subs,
        plt_pool_range(build, code_vmaddr),
        start_stub_range,
    )
}

/// Where a subprogram's FDE installs its frame rules. The x86_64 lowering
/// records its prologue steps, so each instruction gets the rule that holds
/// after it; a full leaf keeps the CIE's entry rule throughout, as does an
/// aarch64 function whose prologue is hints alone; otherwise the body rule
/// installs at the post-prologue offset.
#[derive(Clone, Debug, PartialEq, Eq)]
enum FrameRules {
    PostPrologue,
    Leaf,
    /// The FDE instructions of the frame the function's emitter recorded.
    Recorded(Vec<u8>),
}

impl FrameRules {
    fn of(build: &Build, arch: CfiArch, ent_pc: usize, low_pc: usize) -> Self {
        let recorded = |ops: cfi::FrameOps, t| match cfi::fde_instructions(&ops, t) {
            Ok(bytes) => Some(FrameRules::Recorded(bytes)),
            Err(e) => {
                debug_assert!(false, "recorded frame rules: {e}");
                None
            }
        };
        let a64 = build.a64_unwind_at(low_pc);
        if let Some(u) = a64.filter(|u| !u.steps.is_empty())
            && let Some(rules) = recorded(a64_frame_ops(build, u), A64_CFI)
        {
            return rules;
        }
        match build.fn_unwind_at(low_pc) {
            None if arch == CfiArch::Aarch64 && a64_prologue_is_hints(build, ent_pc, low_pc) => {
                FrameRules::Leaf
            }
            None => FrameRules::PostPrologue,
            Some(u) if u.leaf => FrameRules::Leaf,
            Some(u) => {
                recorded(x64_frame_ops(build, u), X64_CFI).unwrap_or(FrameRules::PostPrologue)
            }
        }
    }
}

/// The compact unwind mode that states a lowered function's body frame: a
/// frame record at `CFA - 16` and nothing else saved, the entry's rules
/// throughout, or neither, which the function's FDE describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoweredFrame {
    Record,
    Leaf,
    Fde,
}

/// The positions in `program.variables` of each function's variables, by
/// the function's entry and in the order recorded.
pub(super) fn variables_by_function(program: &Program) -> BTreeMap<u64, Vec<usize>> {
    let mut by: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (k, v) in program.variables.iter().enumerate() {
        if !v.has_frame_slot() {
            continue;
        }
        by.entry(v.function_bc_pc).or_default().push(k);
    }
    by
}

pub(crate) fn lowered_frames(build: &Build, target: Target) -> Vec<(usize, LoweredFrame)> {
    let arch = CfiArch::of(target);
    (build.func_ent_pcs.iter())
        .filter(|pc| build.func_prologue_native.contains_key(pc))
        .filter_map(|&pc| {
            let lo = *build.pc_to_native.get(pc).filter(|&&n| n != usize::MAX)?;
            let a64 = build.a64_unwind_at(lo);
            let frame = match a64.map(cfi::a64_body) {
                Some(cfi::A64Body::Fde) => LoweredFrame::Fde,
                Some(cfi::A64Body::Record) => LoweredFrame::Record,
                Some(cfi::A64Body::Frameless) => LoweredFrame::Leaf,
                None if FrameRules::of(build, arch, pc, lo) == FrameRules::Leaf => {
                    LoweredFrame::Leaf
                }
                None => LoweredFrame::Record,
            };
            Some((lo, frame))
        })
        .collect()
}

const A64_CFI: cfi::CfiTarget = cfi::CfiTarget {
    arch: cfi::CfiArch::Aarch64,
    addr_bytes: 8,
};

const X64_CFI: cfi::CfiTarget = cfi::CfiTarget {
    arch: cfi::CfiArch::X86_64,
    addr_bytes: 8,
};

/// The CFI of the arm64 function `u` describes, at offsets from its start.
pub(crate) fn a64_frame_ops(build: &Build, u: &A64Unwind) -> cfi::FrameOps {
    let early = build.early_return_at(u.begin as usize);
    cfi::a64_frame_ops(u, early.map_or(0, |e| e.frame), early.map(|e| e.exit))
}

/// The CFI of the x86_64 function `u` describes, at offsets from its start.
pub(crate) fn x64_frame_ops(build: &Build, u: &FnUnwind) -> cfi::FrameOps {
    let early = build.early_return_at(u.begin as usize);
    cfi::x64_frame_ops(u, early.map(|e| e.exit))
}

struct Subprog {
    low_pc: u64,
    high_pc: u64,
    prologue_size: u32,
    /// `None` for a function the lowering did not emit: its producer's
    /// unwind table describes it, and this writer cannot.
    frame_rules: Option<FrameRules>,
    ra_signed_at: Option<u32>,
    /// Offset of the return taken ahead of the frame, where the entry's
    /// rules hold again.
    early_return: Option<u32>,
}

/// Native bytes from a function's `low_pc` to the first byte of its body --
/// i.e. the size of the standard prologue emitted by the arch lowerings.
fn prologue_size_for(ent_pc: usize, low_pc: usize, build: &Build) -> u32 {
    let body_start = build
        .func_prologue_native
        .get(&ent_pc)
        .copied()
        .unwrap_or(low_pc);
    if body_start <= low_pc {
        0
    } else {
        (body_start - low_pc) as u32
    }
}

/// Whether the aarch64 function at `low_pc` enters its body having stored
/// nothing: its recorded prologue is `bti`, `nop` and `paciasp` alone, so sp
/// and the return address in x30 keep their entry values throughout.
fn a64_prologue_is_hints(build: &Build, ent_pc: usize, low_pc: usize) -> bool {
    let Some(&body) = build.func_prologue_native.get(&ent_pc) else {
        return false;
    };
    build.text.get(low_pc..body).is_some_and(|prologue| {
        prologue
            .as_chunks::<4>()
            .0
            .iter()
            .all(|w| u32::from_le_bytes(*w) & 0xFFFF_F01F == 0xD503_201F)
    })
}

/// Where the function at `low_pc` signs its return address, read off the
/// emitted code rather than the option: only the a64 emitter decides which
/// functions take the pair, and these are the same instruction words it
/// wrote. `PACIASP` opens the frame path: past the landing pad and the NOPs,
/// or at `frame` where the test of an early return precedes it.
fn paciasp_offset(build: &Build, low_pc: usize, frame: Option<u32>) -> Option<u32> {
    use crate::badc_codegen::aarch64::encode;
    let word = |at: usize| -> Option<u32> {
        build
            .text
            .get(at..at + 4)
            .and_then(|w| w.try_into().ok())
            .map(u32::from_le_bytes)
    };
    let mut at = low_pc;
    if let Some(frame) = frame {
        at += frame as usize;
    } else {
        if word(at) == Some(encode::BTI_C.word) {
            at += 4;
        }
        while word(at) == Some(encode::NOP.word) {
            at += 4;
        }
    }
    (word(at).is_some_and(|w| w == encode::PACIASP.word || w == encode::PACIBSP.word))
        .then(|| (at - low_pc) as u32)
}

/// The frame-base-relative byte offset of the variable the front end placed
/// on `fp_slot` of the function at `ent_pc`, or `None` where no frame slot
/// holds its value: mem2reg promoted it, slot coalescing gave it shared
/// storage, or it is an over-aligned automatic past a realignment.
pub(super) fn frame_offset(build: &Build, ent_pc: usize, fp_slot: i64) -> Option<i64> {
    let moved = (build.coalesced_slot_remap.get(&ent_pc)).and_then(|m| m.get(fp_slot));
    let promoted = build.promoted_local_slots.get(&ent_pc);
    if moved == Some(None) || promoted.is_some_and(|slots| slots.contains(&fp_slot)) {
        return None;
    }
    let eff = moved.flatten().unwrap_or(fp_slot);
    // TODO: one past a realignment has no frame-base offset; its location
    // needs a stack-pointer-relative description.
    if let Some(&region) = (build.region_frame_offsets.get(&ent_pc)).and_then(|m| m.get(&eff)) {
        return region;
    }
    if eff >= 2 {
        // A parameter sits where the backend homed it; the 16-byte cell
        // above the frame record is the layout of a function with no record.
        let homes = build.param_frame_offsets.get(&ent_pc);
        return homes
            .and_then(|h| h.get((eff - 2) as usize).copied())
            .unwrap_or(Some((eff - 1) * 16));
    }
    // A protected frame reserves its canary region at the top of the
    // locals, so every local slot sits that much lower.
    let local_shift = build.local_shift_bytes.get(&ent_pc).copied().unwrap_or(0);
    Some(eff * 8 - i64::from(local_shift))
}

/// `DW_AT_location` as `DW_FORM_exprloc`: `DW_OP_fbreg` at `offset`, or
/// the empty expression where the frame holds no value.
pub(super) fn write_fbreg_location(body: &mut Vec<u8>, offset: Option<i64>) {
    let Some(offset) = offset else {
        write_uleb128(body, 0);
        return;
    };
    let mut loc: Vec<u8> = Vec::with_capacity(8);
    loc.push(DW_OP_FBREG);
    write_sleb128(&mut loc, offset);
    write_uleb128(body, loc.len() as u64);
    body.extend_from_slice(&loc);
}

/// One-past-the-last byte of user code in `build.text`.
fn end_of_user_text(build: &Build) -> usize {
    build
        .plt_trampoline_offsets
        .iter()
        .copied()
        .flatten()
        .min()
        .unwrap_or(build.text.len())
}

fn collect_subprograms(build: &Build, target: Target, code_vmaddr: u64) -> Vec<Subprog> {
    let mut out: Vec<Subprog> = Vec::new();
    let mut ent_pcs: Vec<usize> = build.func_ent_pcs.clone();
    ent_pcs.sort_unstable_by_key(|&pc| build.pc_to_native.get(pc).copied().unwrap_or(usize::MAX));
    // Sentinel for end-of-last-function range. The PLT trampoline pool is
    // appended to `build.text` after the last user function; addresses
    // inside the pool must NOT fall inside any user `Subprog`'s [low_pc,
    // high_pc) range, or else gdb / lldb attribute PLT-stub hits to the
    // closing brace of the last function.
    let total_native = end_of_user_text(build);
    for (i, &ent_pc) in ent_pcs.iter().enumerate() {
        let lo = build
            .pc_to_native
            .get(ent_pc)
            .copied()
            .unwrap_or(usize::MAX);
        if lo == usize::MAX {
            continue;
        }
        let hi = if let Some(&next_ent) = ent_pcs.get(i + 1) {
            build
                .pc_to_native
                .get(next_ent)
                .copied()
                .unwrap_or(total_native)
        } else {
            total_native
        };
        if hi <= lo {
            continue;
        }
        let early = build.early_return_at(lo);
        out.push(Subprog {
            low_pc: code_vmaddr + lo as u64,
            high_pc: code_vmaddr + hi as u64,
            prologue_size: prologue_size_for(ent_pc, lo, build),
            frame_rules: (build.func_prologue_native.contains_key(&ent_pc))
                .then(|| FrameRules::of(build, CfiArch::of(target), ent_pc, lo)),
            ra_signed_at: paciasp_offset(build, lo, early.map(|e| e.frame)),
            // A predicted return follows the test, ahead of the frame, and
            // leaves no code after the body to take the entry's rules.
            early_return: early.map(|e| e.exit).filter(|&x| (x as usize) < hi - lo),
        });
    }
    out
}

/// One distinct scalar base type in the DWARF type tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct BaseTypeKey {
    pub(super) name: &'static str,
    pub(super) byte_size: u8,
    pub(super) encoding: u8,
}

/// Build a `BaseTypeKey` for a *bare* leaf scalar tag (no pointer depth).
pub(super) fn base_key_for_leaf(
    leaf_tag: i64,
    target: Target,
    addr_bytes: u8,
) -> Option<BaseTypeKey> {
    if types::is_void_ty(leaf_tag) {
        return None;
    }
    let unsigned = types::is_unsigned_ty(leaf_tag);
    let bare = types::strip_unsigned(leaf_tag);

    let key = if bare == Ty::Bool as i64 {
        BaseTypeKey {
            name: "_Bool",
            byte_size: 1,
            encoding: DW_ATE_BOOLEAN,
        }
    } else if bare == Ty::Char as i64 {
        // C99 6.2.5p15: three types; plain `char` is named as spelled at
        // the target's signedness.
        BaseTypeKey {
            name: if types::is_plain_char_ty(leaf_tag) {
                "char"
            } else if unsigned {
                "unsigned char"
            } else {
                "signed char"
            },
            byte_size: 1,
            encoding: if unsigned {
                DW_ATE_UNSIGNED_CHAR
            } else {
                DW_ATE_SIGNED_CHAR
            },
        }
    } else if bare == Ty::Short as i64 {
        BaseTypeKey {
            name: if unsigned { "unsigned short" } else { "short" },
            byte_size: 2,
            encoding: if unsigned {
                DW_ATE_UNSIGNED
            } else {
                DW_ATE_SIGNED
            },
        }
    } else if bare == Ty::Int as i64 {
        BaseTypeKey {
            name: if unsigned { "unsigned int" } else { "int" },
            byte_size: 4,
            encoding: if unsigned {
                DW_ATE_UNSIGNED
            } else {
                DW_ATE_SIGNED
            },
        }
    } else if bare == Ty::Long as i64 {
        // LLP64 keeps `long` at 4 bytes; the other data models give it the
        // address width, as the codegen's load width does.
        let byte_size = if target.long_width_bytes() == 4 {
            4
        } else {
            addr_bytes
        };
        BaseTypeKey {
            name: if unsigned { "unsigned long" } else { "long" },
            byte_size,
            encoding: if unsigned {
                DW_ATE_UNSIGNED
            } else {
                DW_ATE_SIGNED
            },
        }
    } else if bare == Ty::LongLong as i64 {
        BaseTypeKey {
            name: if unsigned {
                "unsigned long long"
            } else {
                "long long"
            },
            byte_size: 8,
            encoding: if unsigned {
                DW_ATE_UNSIGNED
            } else {
                DW_ATE_SIGNED
            },
        }
    } else if bare == Ty::Float as i64 {
        // A scalar `float` is a 4-byte IEEE-754 single (sizeof(float)==4,
        // LoadKind::F32 reads 4 bytes); the relocatable DWARF path agrees.
        BaseTypeKey {
            name: "float",
            byte_size: 4,
            encoding: DW_ATE_FLOAT,
        }
    } else if bare == Ty::Double as i64 {
        BaseTypeKey {
            name: "double",
            byte_size: 8,
            encoding: DW_ATE_FLOAT,
        }
    } else {
        return None;
    };
    Some(key)
}

// Abbreviation codes. Naming them keeps the two sides legible and matches
// the ET_REL emitter (`dwarf_reloc`).

/// Coarse arch flavor the CFI emitter dispatches on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CfiArch {
    Aarch64,
    X86_64,
}

impl CfiArch {
    fn of(target: Target) -> Self {
        match target {
            Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64 => {
                CfiArch::Aarch64
            }
            Target::LinuxX64
            | Target::WindowsX64
            | Target::Wasm32
            | Target::Wasm32Wasi
            | Target::Wasm64
            | Target::Wasm64Wasi => CfiArch::X86_64,
        }
    }
}

/// `code_alignment_factor` -- the multiplier applied to factored PC deltas
/// in CIE / FDE instructions.
fn cfi_code_alignment_factor(arch: CfiArch) -> u64 {
    match arch {
        CfiArch::Aarch64 => 4,
        CfiArch::X86_64 => 1,
    }
}

const CFI_DATA_ALIGNMENT_FACTOR: i64 = -8;

/// DWARF return-address register column.
fn cfi_return_address_register(arch: CfiArch) -> u64 {
    match arch {
        CfiArch::Aarch64 => AARCH64_REG_X30 as u64,
        CfiArch::X86_64 => X86_64_REG_RA as u64,
    }
}

/// Initial CFI rules effective at function entry.
fn write_cie_initial_instructions(out: &mut Vec<u8>, arch: CfiArch) {
    match arch {
        CfiArch::Aarch64 => {
            out.push(DW_CFA_DEF_CFA);
            write_uleb128(out, AARCH64_REG_SP as u64);
            write_uleb128(out, 0);
        }
        CfiArch::X86_64 => {
            out.push(DW_CFA_DEF_CFA);
            write_uleb128(out, X86_64_REG_RSP as u64);
            write_uleb128(out, 8);
            out.push(DW_CFA_OFFSET_HI | X86_64_REG_RA);
            write_uleb128(out, 1);
        }
    }
}

/// CFI rules effective from the first byte of the function body (i.e. after
/// the prologue completes).
fn write_post_prologue_instructions(out: &mut Vec<u8>, arch: CfiArch) {
    match arch {
        CfiArch::Aarch64 => {
            out.push(DW_CFA_DEF_CFA);
            write_uleb128(out, AARCH64_REG_X29 as u64);
            write_uleb128(out, 16);
            out.push(DW_CFA_OFFSET_HI | AARCH64_REG_X29);
            write_uleb128(out, 2);
            out.push(DW_CFA_OFFSET_HI | AARCH64_REG_X30);
            write_uleb128(out, 1);
        }
        CfiArch::X86_64 => {
            // CFA = rbp + 16 (rbp covers ret-addr + saved-rbp slots). rbp
            // itself saved at CFA - 16; the return address at CFA - 8 was
            // already declared by the CIE and stays put.
            out.push(DW_CFA_DEF_CFA);
            write_uleb128(out, X86_64_REG_RBP as u64);
            write_uleb128(out, 16);
            out.push(DW_CFA_OFFSET_HI | X86_64_REG_RBP);
            write_uleb128(out, 2);
        }
    }
}

/// The entry's rules again, where a return taken ahead of the frame follows
/// the body: the CIE's CFA and register rules, the return address unsigned
/// where it was `signed`. Not `DW_CFA_restore_state`: gdb 17 keeps the
/// AArch64 return address signed across a state remembered before any
/// `DW_CFA_AARCH64_negate_ra_state`.
fn write_entry_rules(out: &mut Vec<u8>, arch: CfiArch, signed: bool) {
    write_cie_initial_instructions(out, arch);
    let saved: &[u8] = match arch {
        CfiArch::Aarch64 => &[AARCH64_REG_X29, AARCH64_REG_X30],
        CfiArch::X86_64 => &[X86_64_REG_RBP],
    };
    for &reg in saved {
        out.push(DW_CFA_RESTORE_HI | reg);
    }
    if signed {
        out.push(DW_CFA_NEGATE_RA_STATE);
    }
}

/// Encode a `DW_CFA_advance_loc` covering `bytes` of native code, expanding
/// into the smallest opcode form that fits the factored delta.
fn write_advance_loc(out: &mut Vec<u8>, arch: CfiArch, bytes: u32) {
    let factor = cfi_code_alignment_factor(arch) as u32;
    debug_assert_eq!(
        bytes % factor,
        0,
        "prologue size {bytes} not divisible by code_alignment_factor {factor}"
    );
    let units = bytes / factor;
    if units == 0 {
        return;
    }
    if units < 64 {
        out.push(DW_CFA_ADVANCE_LOC_HI | units as u8);
    } else if units < 256 {
        out.push(DW_CFA_ADVANCE_LOC1);
        out.push(units as u8);
    } else if units < 65_536 {
        out.push(DW_CFA_ADVANCE_LOC2);
        out.extend_from_slice(&(units as u16).to_le_bytes());
    } else {
        out.push(DW_CFA_ADVANCE_LOC4);
        out.extend_from_slice(&units.to_le_bytes());
    }
}

/// Common-Information Entry header (`.debug_frame` form).
#[repr(C, packed)]
struct DebugFrameCieHeader {
    unit_length: u32,
    cie_id: u32,
    version: u8,
    augmentation_terminator: u8,
    address_size: u8,
    segment_selector_size: u8,
}

impl DebugFrameCieHeader {
    fn write_le(&self, out: &mut Vec<u8>) {
        let DebugFrameCieHeader {
            unit_length,
            cie_id,
            version,
            augmentation_terminator,
            address_size,
            segment_selector_size,
        } = *self;
        out.extend_from_slice(&unit_length.to_le_bytes());
        out.extend_from_slice(&cie_id.to_le_bytes());
        out.push(version);
        out.push(augmentation_terminator);
        out.push(address_size);
        out.push(segment_selector_size);
    }
}

/// Frame-Description Entry header (`.debug_frame` form).
#[repr(C, packed)]
struct DebugFrameFdeHeader {
    unit_length: u32,
    cie_pointer: u32,
    initial_location: u64,
    address_range: u64,
}

impl DebugFrameFdeHeader {
    fn write_le(&self, out: &mut Vec<u8>) {
        let DebugFrameFdeHeader {
            unit_length,
            cie_pointer,
            initial_location,
            address_range,
        } = *self;
        out.extend_from_slice(&unit_length.to_le_bytes());
        out.extend_from_slice(&cie_pointer.to_le_bytes());
        out.extend_from_slice(&initial_location.to_le_bytes());
        out.extend_from_slice(&address_range.to_le_bytes());
    }
}

/// VMA range covered by the PLT trampoline pool, or `None` when the binary
/// has no imports.
fn plt_pool_range(build: &Build, code_vmaddr: u64) -> Option<(u64, u64)> {
    let first = build
        .plt_trampoline_offsets
        .iter()
        .copied()
        .flatten()
        .min()?;
    let start = code_vmaddr + first as u64;
    let end = code_vmaddr + build.text.len() as u64;
    if end > start {
        Some((start, end))
    } else {
        None
    }
}

/// Build the `.debug_frame` section: one CIE at offset 0, one FDE per
/// `Subprog` with frame rules, plus optional final FDEs covering the PLT
/// trampoline pool and the ELF `_start` stub.
fn build_debug_frame(
    target: Target,
    subs: &[Subprog],
    plt_pool: Option<(u64, u64)>,
    start_stub: Option<(u64, u64)>,
) -> Vec<u8> {
    if subs.iter().all(|s| s.frame_rules.is_none()) && plt_pool.is_none() && start_stub.is_none() {
        return Vec::new();
    }
    let arch = CfiArch::of(target);
    let mut out: Vec<u8> = Vec::with_capacity(64 + subs.len() * 32);

    let mut cie_body: Vec<u8> = Vec::new();
    write_uleb128(&mut cie_body, cfi_code_alignment_factor(arch));
    write_sleb128(&mut cie_body, CFI_DATA_ALIGNMENT_FACTOR);
    write_uleb128(&mut cie_body, cfi_return_address_register(arch));
    write_cie_initial_instructions(&mut cie_body, arch);

    // `unit_length` covers everything after itself, so its own 4 bytes
    // are subtracted. The record is padded to 8 bytes so the FDE that
    // follows starts 8-aligned, as 64-bit address-size CFI requires.
    let mut cie = Vec::with_capacity(16 + cie_body.len());
    let cie_inner_len = (4 /* cie_id */ + 1 /* version */ + 1 /* aug NUL */
        + 1 /* address_size */ + 1 /* segment_size */ + cie_body.len())
        as u32;
    let header = DebugFrameCieHeader {
        unit_length: cie_inner_len,
        cie_id: 0xffff_ffff,
        version: 4,
        augmentation_terminator: 0,
        address_size: 8,
        segment_selector_size: 0,
    };
    header.write_le(&mut cie);
    cie.extend_from_slice(&cie_body);
    pad_to_alignment(&mut cie, 8);
    let actual_cie_unit_length = (cie.len() - 4) as u32;
    cie[..4].copy_from_slice(&actual_cie_unit_length.to_le_bytes());
    out.extend_from_slice(&cie);

    for sub in subs {
        let Some(frame_rules) = &sub.frame_rules else {
            continue;
        };
        let mut fde_body: Vec<u8> = Vec::new();
        // Where the rules below end, and whether they sign the return address.
        let (ruled, signed) = match frame_rules {
            // The rules cover an early return.
            FrameRules::Recorded(bytes) => {
                fde_body.extend_from_slice(bytes);
                (0, false)
            }
            // An aarch64 leaf under `pac-ret+leaf` signs at its `paciasp`.
            FrameRules::Leaf => match sub.ra_signed_at {
                Some(at) => {
                    write_advance_loc(&mut fde_body, arch, at + 4);
                    fde_body.push(DW_CFA_NEGATE_RA_STATE);
                    (at + 4, true)
                }
                None => (0, false),
            },
            FrameRules::PostPrologue => {
                let sign_end = sub.ra_signed_at.map(|at| at + 4);
                let signed = sign_end.is_some_and(|end| sub.prologue_size >= end);
                if let Some(end) = sign_end
                    && signed
                {
                    write_advance_loc(&mut fde_body, arch, end);
                    fde_body.push(DW_CFA_NEGATE_RA_STATE);
                    write_advance_loc(&mut fde_body, arch, sub.prologue_size - end);
                } else if sub.prologue_size > 0 {
                    write_advance_loc(&mut fde_body, arch, sub.prologue_size);
                }
                write_post_prologue_instructions(&mut fde_body, arch);
                (sub.prologue_size, signed)
            }
        };
        if let Some(exit) = sub
            .early_return
            .filter(|_| !matches!(frame_rules, FrameRules::Recorded(_)))
        {
            write_advance_loc(&mut fde_body, arch, exit - ruled);
            write_entry_rules(&mut fde_body, arch, signed);
        }

        let mut fde = Vec::with_capacity(24 + fde_body.len());
        let fde_inner_len = (4 /* cie_pointer */ + 8 /* initial_location */
            + 8 /* address_range */ + fde_body.len()) as u32;
        let header = DebugFrameFdeHeader {
            unit_length: fde_inner_len,
            cie_pointer: 0,
            initial_location: sub.low_pc,
            address_range: sub.high_pc - sub.low_pc,
        };
        header.write_le(&mut fde);
        fde.extend_from_slice(&fde_body);
        pad_to_alignment(&mut fde, 8);
        let actual_fde_unit_length = (fde.len() - 4) as u32;
        fde[..4].copy_from_slice(&actual_fde_unit_length.to_le_bytes());
        out.extend_from_slice(&fde);
    }

    // Emit one FDE covering the entire PLT trampoline pool. Trampolines are
    // stack-neutral leaves -- aarch64's `adrp+ldr+br` doesn't touch sp /
    // x30, x86_64's `jmp [rip+ disp]` doesn't touch rsp.
    if let Some((start, end)) = plt_pool {
        out.extend_from_slice(&fde_with_body(start, end, &[]));
    }

    // Emit one FDE covering the ELF `_start` stub. Mark the return- address
    // column as `DW_CFA_undefined` so the unwinder recognizes the bottom of
    // the stack and stops with a clean "Backtrace stopped: at top of stack"
    // instead of reading garbage.
    if let Some((start, end)) = start_stub {
        let ra_col = cfi_return_address_register(arch);
        let mut body: Vec<u8> = Vec::with_capacity(4);
        body.push(DW_CFA_UNDEFINED);
        write_uleb128(&mut body, ra_col);
        out.extend_from_slice(&fde_with_body(start, end, &body));
    }

    out
}

/// Build one `.debug_frame` FDE record with the given address range and
/// body bytes (the inline CFI program).
fn fde_with_body(start: u64, end: u64, body: &[u8]) -> Vec<u8> {
    let mut fde = Vec::with_capacity(24 + body.len());
    let fde_inner_len = (4 /* cie_pointer */ + 8 /* initial_location */
        + 8 /* address_range */ + body.len()) as u32;
    let header = DebugFrameFdeHeader {
        unit_length: fde_inner_len,
        cie_pointer: 0,
        initial_location: start,
        address_range: end - start,
    };
    header.write_le(&mut fde);
    fde.extend_from_slice(body);
    pad_to_alignment(&mut fde, 8);
    let actual_fde_unit_length = (fde.len() - 4) as u32;
    fde[..4].copy_from_slice(&actual_fde_unit_length.to_le_bytes());
    fde
}

/// Append a table [`build_debug_frame`] wrote to the `.debug_frame` records
/// in `out`. An FDE's CIE pointer is a section offset, so each one in
/// `table` moves by the bytes ahead of it.
pub(crate) fn append_frame_table(out: &mut Vec<u8>, table: &[u8]) {
    let base = out.len();
    out.extend_from_slice(table);
    let mut at = base;
    while at + 8 <= out.len() {
        let len = u32::from_le_bytes(out[at..at + 4].try_into().unwrap()) as usize;
        let id = u32::from_le_bytes(out[at + 4..at + 8].try_into().unwrap());
        if id != u32::MAX {
            out[at + 4..at + 8].copy_from_slice(&(id + base as u32).to_le_bytes());
        }
        at += 4 + len;
    }
}

/// DWARF file number of each `program.source_files` entry.
pub(super) fn dwarf_file_numbers(program: &Program) -> Vec<u64> {
    let mut next: u64 = 2;
    program
        .source_files
        .iter()
        .map(|name| {
            if name == "<source>" {
                1
            } else {
                let n = next;
                next += 1;
                n
            }
        })
        .collect()
}

/// One `file_names` entry: the name, directory 0, no mtime, no size.
pub(super) fn push_file_entry(out: &mut Vec<u8>, name: &str) {
    out.extend_from_slice(name.as_bytes());
    out.push(0);
    write_uleb128(out, 0);
    write_uleb128(out, 0);
    write_uleb128(out, 0);
}

/// The line-number state machine's registers the program advances.
pub(super) struct LineState {
    addr: u64,
    line: i64,
    col: u64,
    file: u64,
    row_emitted: bool,
}

impl LineState {
    pub(super) fn new(addr: u64) -> Self {
        LineState {
            addr,
            line: 1,
            col: 0,
            file: 1,
            row_emitted: false,
        }
    }

    /// Advance to `(addr, line, col, file)`, emitting a row when anything
    /// changed; `prologue_end` stamps `DW_LNS_set_prologue_end` on it.
    pub(super) fn emit_row(
        &mut self,
        buf: &mut Vec<u8>,
        addr: u64,
        (line, col): (i64, u64),
        file: u64,
        prologue_end: bool,
    ) {
        if addr > self.addr {
            advance_pc(buf, addr - self.addr);
            self.addr = addr;
            self.row_emitted = false;
        }
        if file != self.file {
            buf.push(DW_LNS_SET_FILE);
            write_uleb128(buf, file);
            self.file = file;
            self.row_emitted = false;
        }
        if line != self.line {
            advance_line(buf, line - self.line);
            self.line = line;
            self.row_emitted = false;
        }
        if col != self.col {
            buf.push(DW_LNS_SET_COLUMN);
            write_uleb128(buf, col);
            self.col = col;
            self.row_emitted = false;
        }
        if !self.row_emitted {
            if prologue_end {
                buf.push(DW_LNS_SET_PROLOGUE_END);
            }
            buf.push(DW_LNS_COPY);
            self.row_emitted = true;
        }
    }

    /// `DW_LNE_end_sequence` one past `end`.
    pub(super) fn end_sequence(&mut self, buf: &mut Vec<u8>, end: u64) {
        if end > self.addr {
            advance_pc(buf, end - self.addr);
            self.addr = end;
        }
        write_extended(buf, DW_LNE_END_SEQUENCE, &[]);
    }
}

/// One row per source-position change the SSA emit recorded in the native
/// offsets `span`, at `base` plus the native offset.
pub(super) fn write_line_rows(
    buf: &mut Vec<u8>,
    build: &Build,
    files: &[u64],
    base: u64,
    state: &mut LineState,
    span: core::ops::Range<u64>,
) {
    let within = |n: usize| span.contains(&(n as u64));
    let mut func_starts: Vec<usize> = build
        .func_ent_pcs
        .iter()
        .filter_map(|&pc| build.pc_to_native.get(pc).copied())
        .filter(|&n| n != usize::MAX && within(n))
        .collect();
    func_starts.sort_unstable();
    func_starts.dedup();
    let mut func_start_iter = func_starts.iter().copied().peekable();
    // `prologue_end` goes on a function's first row at or past its
    // post-prologue anchor; a test ahead of the frame has rows before it.
    let mut anchors: Vec<usize> = (build.func_prologue_native.values().copied())
        .filter(|&a| within(a))
        .collect();
    anchors.sort_unstable();
    let mut anchor_iter = anchors.into_iter().peekable();
    let mut prologue_end_pending = false;
    for row in &build.ssa_line_rows {
        if row.line == 0 || !within(row.at) {
            continue;
        }
        let (native, at) = (row.at, (i64::from(row.line), u64::from(row.col)));
        let file = files.get(row.file as usize).copied().unwrap_or(1);
        let target_addr = base + native as u64;
        while let Some(&fn_start) = func_start_iter.peek() {
            let entry_addr = base + fn_start as u64;
            if entry_addr > target_addr {
                break;
            }
            state.emit_row(buf, entry_addr, at, file, false);
            func_start_iter.next();
            while anchor_iter.next_if(|&at| at < fn_start).is_some() {}
            prologue_end_pending = false;
        }
        while anchor_iter.next_if(|&at| at <= native).is_some() {
            prologue_end_pending = true;
        }
        state.emit_row(buf, target_addr, at, file, prologue_end_pending);
        prologue_end_pending = false;
    }
}

pub(super) fn write_extended(buf: &mut Vec<u8>, op: u8, data: &[u8]) {
    buf.push(0);
    write_uleb128(buf, (1 + data.len()) as u64);
    buf.push(op);
    buf.extend_from_slice(data);
}

fn advance_pc(buf: &mut Vec<u8>, delta: u64) {
    buf.push(DW_LNS_ADVANCE_PC);
    write_uleb128(buf, delta);
}

fn advance_line(buf: &mut Vec<u8>, delta: i64) {
    buf.push(DW_LNS_ADVANCE_LINE);
    write_sleb128(buf, delta);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A set's tuples start at a multiple of 16 from it, the set ends in a
    /// zero tuple, a unit with no range has none, and a 64-bit unit's
    /// starts with the DWARF64 escape.
    #[test]
    fn aranges_align_tuples_and_end_each_set_in_a_zero_tuple() {
        use super::super::dwarf_read::UnitRanges;
        let unit = |offset, offset_size, ranges| UnitRanges {
            offset,
            offset_size,
            ranges,
        };
        let out = aranges(&[
            unit(0, 4, alloc::vec![(0x1000, 0x1010)]),
            unit(0x40, 4, Vec::new()),
            unit(0x80, 8, alloc::vec![(0x2000, 0x2008)]),
        ]);
        let u64_at = |b: &[u8], at: usize| u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
        assert_eq!(&out[..12], &[44, 0, 0, 0, 2, 0, 0, 0, 0, 0, 8, 0]);
        assert_eq!((u64_at(&out, 16), u64_at(&out, 24)), (0x1000, 0x10));
        assert_eq!(&out[32..48], &[0; 16]);
        let wide = &out[48..];
        assert_eq!(wide.len(), 64);
        assert_eq!(&wide[..4], &u32::MAX.to_le_bytes());
        assert_eq!((u64_at(wide, 4), u64_at(wide, 14)), (52, 0x80));
        assert_eq!((u64_at(wide, 32), u64_at(wide, 40)), (0x2000, 8));
        assert_eq!(&wide[48..], &[0; 16]);
    }

    #[test]
    fn uleb128_round_trips_small_and_large() {
        for v in [0u64, 1, 127, 128, 0xffff_ffff, 0xffff_ffff_ffff_ffff] {
            let mut buf = Vec::new();
            write_uleb128(&mut buf, v);
            let (decoded, _) = decode_uleb128(&buf);
            assert_eq!(decoded, v, "round trip failed for {v}");
        }
    }

    #[test]
    fn sleb128_handles_negative() {
        for v in [0i64, 1, -1, 63, -64, 64, -65, i64::MIN, i64::MAX] {
            let mut buf = Vec::new();
            write_sleb128(&mut buf, v);
            let (decoded, _) = decode_sleb128(&buf);
            assert_eq!(decoded, v, "round trip failed for {v}");
        }
    }

    #[test]
    fn plt_pool_range_skips_when_no_imports() {
        let mut build = Build {
            copy_relocs: Default::default(),
            text: alloc::vec![0u8; 0x100],
            ..Build::default()
        };
        assert_eq!(plt_pool_range(&build, 0x1000), None);
        build.plt_trampoline_offsets = alloc::vec![Some(0xc0), Some(0xcc)];
        build.text.extend(alloc::vec![0u8; 0x40]); // pretend trampolines are appended
        assert_eq!(plt_pool_range(&build, 0x1000), Some((0x10c0, 0x1140)));
    }

    #[test]
    fn debug_frame_emits_plt_fde_when_pool_present() {
        // The PLT trampoline pool gets one extra FDE so unwinders can step
        // through a stub. Body is empty -- the FDE inherits the CIE's
        // initial CFA rule, which exactly matches the trampoline's "no
        // stack manipulation" shape.
        let subs: Vec<Subprog> = Vec::new(); // no user subs is fine
        let with_pool =
            build_debug_frame(Target::LinuxAarch64, &subs, Some((0x1100, 0x1140)), None);
        let without_pool = build_debug_frame(Target::LinuxAarch64, &subs, None, None);
        assert!(without_pool.is_empty(), "no subs + no pool -> empty");
        assert!(
            !with_pool.is_empty(),
            "no subs + pool -> CIE + PLT FDE bytes"
        );
        // With an empty FDE body the unit_length field is exactly the inner
        // header size (cie_pointer + initial_location + address_range = 4 +
        // 8 + 8 = 20 bytes), so the FDE record is 4 (unit_length) + 20 = 24
        // bytes -- already 8-aligned, no DW_CFA_nop padding required.
        let last_24 = &with_pool[with_pool.len() - 24..];
        assert_eq!(&last_24[..4], &20u32.to_le_bytes());
        assert_eq!(&last_24[8..16], &0x1100u64.to_le_bytes());
        assert_eq!(&last_24[16..24], &0x40u64.to_le_bytes());
    }

    /// `(offset, CIE pointer, initial location)` of each FDE in a
    /// `.debug_frame` table.
    fn frame_fdes(table: &[u8]) -> Vec<(usize, u32, u64)> {
        let mut fdes = Vec::new();
        let mut at = 0;
        while at + 8 <= table.len() {
            let len = u32::from_le_bytes(table[at..at + 4].try_into().unwrap()) as usize;
            let id = u32::from_le_bytes(table[at + 4..at + 8].try_into().unwrap());
            if id != u32::MAX {
                let loc = u64::from_le_bytes(table[at + 8..at + 16].try_into().unwrap());
                fdes.push((at, id, loc));
            }
            at += 4 + len;
        }
        fdes
    }

    fn framed_sub(low_pc: u64, frame_rules: Option<FrameRules>) -> Subprog {
        Subprog {
            low_pc,
            high_pc: low_pc + 0x20,
            prologue_size: 4,
            frame_rules,
            ra_signed_at: None,
            early_return: None,
        }
    }

    /// A function the lowering did not emit takes no FDE: its producer's
    /// own table describes it, by that producer's rules.
    #[test]
    fn debug_frame_describes_only_the_functions_the_lowering_emitted() {
        let subs = [
            framed_sub(0x1000, Some(FrameRules::PostPrologue)),
            framed_sub(0x1020, None),
        ];
        let out = build_debug_frame(Target::LinuxX64, &subs, None, None);
        let locs: Vec<u64> = frame_fdes(&out).iter().map(|f| f.2).collect();
        assert_eq!(locs, [0x1000]);
        assert!(build_debug_frame(Target::LinuxX64, &subs[1..], None, None).is_empty());
    }

    /// Behind the inputs' records, each FDE of the writer's table still
    /// names the writer's CIE, and the inputs' FDEs keep theirs.
    #[test]
    fn an_appended_frame_table_keeps_its_cie() {
        let table = build_debug_frame(
            Target::LinuxX64,
            &[framed_sub(0x1000, Some(FrameRules::PostPrologue))],
            None,
            None,
        );
        let mut out = table.clone();
        append_frame_table(&mut out, &table);
        let fdes = frame_fdes(&out);
        assert_eq!(fdes.len(), 2);
        assert_eq!(fdes[0].1, 0, "the input FDE keeps its CIE");
        assert_eq!(
            fdes[1].1 as usize,
            table.len(),
            "the appended FDE names its own"
        );
    }

    #[test]
    fn debug_frame_follows_the_x86_64_frame_instructions() {
        let sub = |frame_rules| Subprog {
            low_pc: 0x1000,
            high_pc: 0x1040,
            prologue_size: 12,
            frame_rules: Some(frame_rules),
            ra_signed_at: None,
            early_return: None,
        };
        let body = |rules| {
            let out = build_debug_frame(Target::LinuxX64, &[sub(rules)], None, None);
            let fde = 4 + u32::from_le_bytes(out[..4].try_into().unwrap()) as usize;
            let len = u32::from_le_bytes(out[fde..fde + 4].try_into().unwrap()) as usize;
            let mut b = out[fde + 24..fde + 4 + len].to_vec();
            while b.last() == Some(&0) {
                b.pop();
            }
            b
        };
        use crate::badc_codegen::PrologueStep::{Alloc, Push, SaveXmm, SetFrame};
        use cfi::{DW_CFA_DEF_CFA_OFFSET, DW_CFA_DEF_CFA_REGISTER};
        let x86 = |steps| {
            let u = FnUnwind {
                end: 0x40,
                steps,
                ..FnUnwind::default()
            };
            let ops = cfi::x64_frame_ops(&u, None);
            FrameRules::Recorded(cfi::fde_instructions(&ops, X64_CFI).unwrap())
        };
        // Past `push rbp` the CFA is rsp + 16 with rbp at CFA - 16; past
        // `mov rbp, rsp` the CFA register is rbp, and the allocation after it
        // takes no rule.
        assert_eq!(
            body(x86(alloc::vec![
                (1, Push(5)),
                (4, SetFrame(0)),
                (8, Alloc(32)),
            ])),
            [
                DW_CFA_ADVANCE_LOC_HI | 1,
                DW_CFA_DEF_CFA_OFFSET,
                16,
                DW_CFA_OFFSET_HI | X86_64_REG_RBP,
                2,
                DW_CFA_ADVANCE_LOC_HI | 3,
                DW_CFA_DEF_CFA_REGISTER,
                X86_64_REG_RBP,
            ]
        );
        // The Win64 save block: rbx (DWARF 3) at CFA - 24, the 24-byte pad and
        // xmm area, xmm6 (DWARF 23) at CFA - 48, rbp = rsp + 32 = CFA - 16.
        assert_eq!(
            body(x86(alloc::vec![
                (1, Push(5)),
                (2, Push(3)),
                (6, Alloc(24)),
                (10, SaveXmm { xmm: 6, off: 0 }),
                (15, SetFrame(32)),
            ])),
            [
                DW_CFA_ADVANCE_LOC_HI | 1,
                DW_CFA_DEF_CFA_OFFSET,
                16,
                DW_CFA_OFFSET_HI | X86_64_REG_RBP,
                2,
                DW_CFA_ADVANCE_LOC_HI | 1,
                DW_CFA_DEF_CFA_OFFSET,
                24,
                DW_CFA_OFFSET_HI | 3,
                3,
                DW_CFA_ADVANCE_LOC_HI | 4,
                DW_CFA_DEF_CFA_OFFSET,
                48,
                DW_CFA_ADVANCE_LOC_HI | 4,
                DW_CFA_OFFSET_HI | 23,
                6,
                DW_CFA_ADVANCE_LOC_HI | 5,
                DW_CFA_DEF_CFA,
                X86_64_REG_RBP,
                16,
            ]
        );
        // A full leaf keeps the CIE's entry rule throughout.
        assert!(body(FrameRules::Leaf).is_empty());
        // Without a record the body rule installs past the prologue.
        assert_eq!(
            body(FrameRules::PostPrologue),
            [
                DW_CFA_ADVANCE_LOC_HI | 12,
                DW_CFA_DEF_CFA,
                X86_64_REG_RBP,
                16,
                DW_CFA_OFFSET_HI | X86_64_REG_RBP,
                2,
            ]
        );
    }

    #[test]
    fn debug_frame_flags_a_signed_return_address() {
        let sub = |ra_signed_at| Subprog {
            low_pc: 0x1000,
            high_pc: 0x1040,
            prologue_size: 12,
            frame_rules: Some(FrameRules::PostPrologue),
            ra_signed_at,
            early_return: None,
        };
        let body = |ra_signed| {
            let out = build_debug_frame(Target::LinuxAarch64, &[sub(ra_signed)], None, None);
            let fde = 4 + u32::from_le_bytes(out[..4].try_into().unwrap()) as usize;
            let len = u32::from_le_bytes(out[fde..fde + 4].try_into().unwrap()) as usize;
            let mut b = out[fde + 24..fde + 4 + len].to_vec();
            while b.last() == Some(&0) {
                b.pop();
            }
            b
        };
        let plain = body(None);
        let signed = body(Some(0));
        assert!(
            !plain.contains(&DW_CFA_NEGATE_RA_STATE),
            "an unsigned frame claims nothing"
        );
        assert_eq!(
            &signed[..3],
            &[
                DW_CFA_ADVANCE_LOC_HI | 1,
                DW_CFA_NEGATE_RA_STATE,
                DW_CFA_ADVANCE_LOC_HI | 2,
            ]
        );
        assert_eq!(&signed[3..], &plain[1..], "same rules follow");
        let displaced = body(Some(8));
        assert_eq!(
            &displaced[..2],
            &[DW_CFA_ADVANCE_LOC_HI | 3, DW_CFA_NEGATE_RA_STATE]
        );
        assert_eq!(&displaced[2..], &plain[1..], "same rules follow");
    }

    /// A predicted early return follows its test, ahead of the signed frame
    /// path, and no row after the body restates the entry's rules.
    #[cfg(all(feature = "optimizer", feature = "debuginfo", badc_aarch64))]
    #[test]
    fn debug_frame_takes_a_predicted_early_return_ahead_of_the_frame() {
        use crate::badc_codegen::aarch64::encode;
        let src = "long fib(int n) { if (__builtin_expect(n < 2, 1)) return n;\n\
                   return fib(n - 1) + fib(n - 2); }\n\
                   int main(int argc, char **argv) { (void)argv; return (int)fib(argc); }\n";
        let program = crate::Compiler::new(crate::c5::tests::with_prelude(src))
            .compile()
            .expect("compile");
        let options = crate::NativeOptions {
            optimize: true,
            debug_info: true,
            hardening: crate::Hardening {
                pac_ret: true,
                ..crate::Hardening::NONE
            },
            ..Default::default()
        };
        let build =
            crate::badc_codegen::lower_for(&program, Target::LinuxAarch64, options).expect("lower");
        let word = |at: usize| u32::from_le_bytes(build.text[at..at + 4].try_into().unwrap());
        let subs = collect_subprograms(&build, Target::LinuxAarch64, 0);
        let early = build.early_returns[0];
        let fib = subs
            .iter()
            .find(|s| s.low_pc as usize == early.begin as usize)
            .expect("fib returns ahead of its frame");
        let (lo, frame) = (fib.low_pc as usize, early.frame as usize);
        assert_eq!(early.exit as u64, fib.high_pc - fib.low_pc);
        assert_eq!(fib.early_return, None);
        assert_eq!(word(lo + frame - 4), encode::enc_ret(encode::Reg(30)).word);
        assert_eq!(word(lo + frame), encode::PACIASP.word);
        assert_eq!(fib.ra_signed_at, Some(frame as u32));
    }

    /// The frame path signs x30 at the `PACIASP` past the entry's test, where
    /// the FDE flips the return-address state; the early return after the
    /// body states the entry's rules again, the return address unsigned.
    #[cfg(all(feature = "optimizer", feature = "debuginfo", badc_aarch64))]
    #[test]
    fn debug_frame_signs_the_frame_path_past_an_early_return() {
        use crate::badc_codegen::aarch64::encode;
        let src = "long fib(int n) { if (n < 2) return n; return fib(n - 1) + fib(n - 2); }\n\
                   int main(int argc, char **argv) { (void)argv; return (int)fib(argc); }\n";
        let program = crate::Compiler::new(crate::c5::tests::with_prelude(src))
            .compile()
            .expect("compile");
        let options = crate::NativeOptions {
            optimize: true,
            debug_info: true,
            hardening: crate::Hardening {
                bti: true,
                pac_ret: true,
                ..crate::Hardening::NONE
            },
            ..Default::default()
        };
        let build =
            crate::badc_codegen::lower_for(&program, Target::LinuxAarch64, options).expect("lower");
        let word = |at: usize| u32::from_le_bytes(build.text[at..at + 4].try_into().unwrap());
        let subs = collect_subprograms(&build, Target::LinuxAarch64, 0);
        let fib = subs
            .iter()
            .find(|s| s.early_return.is_some())
            .expect("fib returns ahead of its frame");
        let lo = fib.low_pc as usize;
        let early = build.early_returns[0];
        assert_eq!(early.begin as usize, lo);
        let (frame, exit) = (early.frame as usize, early.exit as usize);
        assert_eq!(
            word(lo),
            encode::BTI_C.word,
            "the landing pad opens the function"
        );
        assert_eq!(
            word(lo + frame),
            encode::PACIASP.word,
            "the frame path signs first"
        );
        assert_eq!(fib.ra_signed_at, Some(frame as u32));
        let ret = encode::enc_ret(encode::Reg(30)).word;
        assert_eq!(
            word(fib.high_pc as usize - 4),
            ret,
            "the early return closes fib"
        );
        assert_eq!(word(lo + exit - 4), ret, "after the frame path's");
        let out = build_debug_frame(Target::LinuxAarch64, core::slice::from_ref(fib), None, None);
        let fde = 4 + u32::from_le_bytes(out[..4].try_into().unwrap()) as usize;
        let len = u32::from_le_bytes(out[fde..fde + 4].try_into().unwrap()) as usize;
        let mut body = out[fde + 24..fde + 4 + len].to_vec();
        while body.last() == Some(&0) {
            body.pop();
        }
        let unit = |bytes: usize| DW_CFA_ADVANCE_LOC_HI | (bytes / 4) as u8;
        assert_eq!(
            &body[..2],
            &[unit(frame + 4), DW_CFA_NEGATE_RA_STATE],
            "unsigned through the test"
        );
        let u = (build.a64_unwind.iter()).find(|u| u.begin as usize == lo);
        let ops = a64_frame_ops(&build, u.expect("fib's frame"));
        assert_eq!(body, cfi::fde_instructions(&ops, A64_CFI).unwrap());
        use cfi::{CfiOp, CfiReg};
        let saved: Vec<_> = (ops.iter())
            .filter_map(|(at, op)| match op {
                CfiOp::Offset { reg, .. } if (*at as usize) < exit => Some(reg.clone()),
                _ => None,
            })
            .collect();
        assert!(saved.len() > 2, "fib saves a register past x29 and x30");
        let mut entry = alloc::vec![
            CfiOp::RestoreState,
            CfiOp::DefCfa {
                reg: CfiReg::Num(31),
                off: 0,
            },
        ];
        entry.extend(saved.into_iter().map(CfiOp::Restore));
        entry.push(CfiOp::NegateRaState);
        let at_exit = ops.iter().filter(|(at, _)| *at as usize == exit);
        assert_eq!(
            at_exit.map(|(_, op)| op.clone()).collect::<Vec<_>>(),
            entry,
            "the entry's rules at the early return"
        );
    }

    #[test]
    fn debug_frame_emits_start_stub_fde_with_undefined_ra() {
        // The `_start` FDE must mark the return-address column as
        // `DW_CFA_undefined` so the unwinder terminates cleanly.
        let subs: Vec<Subprog> = Vec::new();
        let bytes = build_debug_frame(
            Target::LinuxAarch64,
            &subs,
            None,
            Some((0x1000, 0x1018)), // 24-byte aarch64 _start stub
        );
        let last_32 = &bytes[bytes.len() - 32..];
        let unit_len = u32::from_le_bytes(last_32[..4].try_into().unwrap());
        assert_eq!(unit_len as usize, 28);
        assert_eq!(&last_32[8..16], &0x1000u64.to_le_bytes());
        assert_eq!(&last_32[16..24], &0x18u64.to_le_bytes());
        assert_eq!(last_32[24], DW_CFA_UNDEFINED);
        assert_eq!(last_32[25], 30);
    }

    #[test]
    fn end_of_user_text_skips_plt_pool() {
        // When the PLT trampoline pool follows user code, the line-table
        // end_sequence and last Subprog::high_pc must stop at the first
        // trampoline byte.
        let mut build = Build {
            copy_relocs: Default::default(),
            text: alloc::vec![0u8; 0x200],
            plt_trampoline_offsets: alloc::vec![Some(0x180), Some(0x18c), Some(0x198)],
            ..Build::default()
        };
        assert_eq!(end_of_user_text(&build), 0x180);

        build.plt_trampoline_offsets.clear();
        assert_eq!(end_of_user_text(&build), 0x200);
    }

    fn decode_uleb128(buf: &[u8]) -> (u64, usize) {
        let mut value: u64 = 0;
        let mut shift = 0;
        let mut i = 0;
        loop {
            let b = buf[i];
            value |= ((b & 0x7f) as u64) << shift;
            i += 1;
            if b & 0x80 == 0 {
                return (value, i);
            }
            shift += 7;
        }
    }

    fn decode_sleb128(buf: &[u8]) -> (i64, usize) {
        let mut value: i64 = 0;
        let mut shift = 0;
        let mut i = 0;
        loop {
            let b = buf[i];
            value |= ((b & 0x7f) as i64) << shift;
            i += 1;
            shift += 7;
            if b & 0x80 == 0 {
                if (b & 0x40) != 0 && shift < 64 {
                    value |= -1i64 << shift;
                }
                return (value, i);
            }
        }
    }
}

#[cfg(test)]
mod info_golden {}
