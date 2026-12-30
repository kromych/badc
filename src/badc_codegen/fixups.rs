//! Address and relocation records that lowering hands to the object writer.

use super::*;

/// Reject any record but a `lea`'s on x86_64, for a reference whose
/// instruction the writer rewrites or reads.
/// The offset of the displacement an x86_64 address record at `site`
/// covers: 3 bytes into a `lea` for [`AddrPart::Whole`], the site itself
/// for [`AddrPart::Disp32`]. RIP is 4 bytes past it.
pub fn x86_disp32_field(site: u64, part: AddrPart, label: &str) -> Result<u64, error::C5Error> {
    match part {
        AddrPart::Whole => Ok(site + 3),
        AddrPart::Disp32 => Ok(site),
        AddrPart::Page | AddrPart::InPage => Err(error::C5Error::internal(alloc::format!(
            "{label}: x86_64 reference recorded as {part:?}"
        ))),
    }
}

pub fn require_whole_addr(part: AddrPart, label: &str) -> Result<(), error::C5Error> {
    if part == AddrPart::Whole {
        return Ok(());
    }
    Err(error::C5Error::internal(alloc::format!(
        "{label}: x86_64 reference recorded as {part:?}"
    )))
}

/// Stream a resolved relocation's site or target lives in. `Data`
/// offsets index the unified data stream (read-only prefix, then
/// writable data, then the zero-fill region); the ELF writer maps
/// them onto `.rodata` / `.data` / `.bss`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmitStream {
    Text,
    Data,
}

/// What a resolved relocation's target names: an offset in a stream,
/// an offset from the GOT base, or a link-time constant address, which
/// the ELF writer emits against no symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmitTarget {
    Stream(EmitStream),
    GotBase,
    Absolute,
}

/// One resolved relocation carried into a final ELF image under
/// `--emit-relocs`: the KASLR-style consumers read the surviving
/// `.rela.*` sections to locate every fixed-up slot.
#[derive(Debug, Clone, Copy)]
pub struct EmittedFinalReloc {
    pub site: EmitStream,
    /// Site offset within its stream.
    pub site_offset: u64,
    /// ELF relocation type as applied.
    pub rtype: u32,
    pub target: EmitTarget,
    /// Resolved `S + A`: an offset into the target stream or from the
    /// GOT base, or the address itself.
    pub addend: i64,
}

/// A data slot the loader binds to `import + addend`; `import` indexes the resolved imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataImportBind {
    pub data_offset: u64,
    pub import: usize,
    pub addend: i64,
}

/// A slot an unwinder reads a routine's address from: an import's, which
/// the loader binds, or one in the data-byte space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PointerSlot {
    Import(usize),
    Data(u64),
}

/// A linked Mach-O input's compact unwind entry at its `Build::text`
/// offset, with its personality routine's slot and its LSDA's data offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompactUnwind {
    pub text_offset: u64,
    pub encoding: u32,
    pub personality: Option<PointerSlot>,
    pub lsda: Option<u64>,
}

/// A linked Mach-O input's `__eh_frame`: the bytes, the fields the writer
/// fills, and each FDE's offset with its function's `Build::text` offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EhFrameBlock {
    pub bytes: Vec<u8>,
    pub fields: Vec<EhFrameField>,
    pub fdes: Vec<(u32, u64)>,
}

/// `width` (4 or 8) bytes at `offset` holding `target - field`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EhFrameField {
    pub offset: u32,
    pub width: u8,
    pub target: EhFrameTarget,
}

/// A text offset, a data offset attributed to the region of `anchor` (as
/// `DataPcRelReloc` does), or a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EhFrameTarget {
    Text(u64),
    Data { offset: u64, anchor: u64 },
    Slot(PointerSlot),
}

/// An input section the merge grouped by name across units (a C-identifier
/// name, or `.eh_frame`), for a writer that gives it an output section of
/// its own. `offset` is into `Build::data`, or into the zero-fill region
/// when `bss`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedSection {
    pub name: String,
    pub offset: u64,
    pub size: u64,
    pub align: u64,
    /// Zero-fill: no file bytes.
    pub bss: bool,
    /// Loader-writable, as the data and relro families are.
    pub write: bool,
    /// A literal section's constant size: 1 for strings, else 4, 8, or 16.
    pub literals: Option<u8>,
}

/// The `/EXPORT:` options past a plain export: `@ordinal`, the name's slot
/// in the export address table; `NONAME`, no entry in the name table;
/// `PRIVATE`, none in the import library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportForm {
    pub name: String,
    pub ordinal: Option<u16>,
    pub noname: bool,
    pub private: bool,
}

/// One macOS arm64 Thread-Local Variable. A 24-byte `__thread_vars`
/// descriptor is emitted per entry; the codegen's
/// [`MachoTlvFixup`]s reference these by index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachoTlvDescriptor {
    /// Byte offset within this unit's TLS block where the variable
    /// starts. Mirrors `Inst::TlsAddr`'s operand. The linker rebases
    /// it by the unit's base in the merged TLS block; for a `symbol`
    /// descriptor it is overwritten with the resolved offset.
    pub offset_in_block: u64,
    /// Set for a cross-unit `extern _Thread_local` access: the
    /// referenced variable's name. The linker resolves it to the
    /// variable's offset in the merged TLS block. `None` for a
    /// unit-local definition (the `offset_in_block` path).
    pub symbol: Option<alloc::string::String>,
}

/// Refer-by-index relocation between a code site and a `__got` slot.
/// The codegen emits zero bytes where the adrp + ldr would go, then
/// records this so the Mach-O writer can fill them in once it knows
/// the data segment's final vmaddr.
/// Per-call-site placeholder the trampoline post-pass patches once the import
/// trampolines are laid out at the tail of `code`: a `CALL`/`JMP rel32`
/// (x86_64) or `BL`/`B` / `adrp+add` (aarch64) whose displacement resolves to
/// the import's shared stub. Shared by both backends.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PltCallFixup {
    /// Byte offset within `code` of the patched instruction.
    pub(crate) instr_offset: usize,
    /// Import slot the call reaches via its trampoline.
    pub(crate) import_index: usize,
    /// Tail jump (`JMP`/`B`) when true, else a call (`CALL`/`BL`).
    pub(crate) is_tail: bool,
    /// Address-materialization site (`LEA rip` / `adrp+add`) taking the
    /// import's address rather than transferring control; `is_tail` unused.
    pub(crate) is_addr: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct GotFixup {
    /// Byte offset within `Build::text` of the relocated instruction.
    pub instr_offset: usize,
    /// Fields of the reference this record covers.
    pub part: AddrPart,
    /// The import whose __got slot the reference loads.
    pub import_index: usize,
    /// True when the site is a data-import reference that must read
    /// the IAT slot's value rather than branch to a call thunk. On
    /// x86_64 the reference is a `lea reg, [rip+disp32]` the writer
    /// rewrites to `mov reg, [rip+disp32]` against the slot RVA; a
    /// data import emits no `jmp [IAT]` trampoline. On aarch64 the
    /// adrp + ldr form already loads the slot, so the flag is unused.
    pub is_data_load: bool,
}

/// A shared library's thread-local GOT entry: the dynamic TLS model it
/// serves (psABI TLS supplement, AAELF64) and the variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TlsGotEntry {
    pub kind: TlsGotKind,
    pub target: TlsGotTarget,
}

/// A descriptor pair, a general-dynamic module index and offset, a
/// local-dynamic module index, or an initial-exec offset from the thread
/// pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TlsGotKind {
    Descriptor,
    ModuleOffset,
    Module,
    TpOffset,
}

impl TlsGotKind {
    pub fn words(self) -> usize {
        match self {
            TlsGotKind::TpOffset => 1,
            _ => 2,
        }
    }
}

/// An offset into this module's block, or a thread-local import by index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TlsGotTarget {
    Local(u64),
    Import(usize),
}

/// A text field addressing a TLS GOT entry: the x86-64 field or the
/// AArch64 instruction at `site_text_offset`, `addend` an x86-64 RIP bias.
#[derive(Debug, Clone, Copy)]
pub struct TlsGotField {
    pub site_text_offset: u64,
    pub entry: usize,
    pub form: TlsGotForm,
    pub addend: i64,
}

/// A RIP-relative disp32 (`entry + addend - field`), an `adrp` to the
/// entry's page, or the `ldr` / `add` taking its offset in the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TlsGotForm {
    Pc32,
    A64Page,
    A64Lo12,
}

/// A site holding a link-defined base plus `offset`: the GOT base
/// `_GLOBAL_OFFSET_TABLE_` names, PE's `__ImageBase`, or an import's slot.
/// Same encoding shapes as [`DataFixup`]; the writer supplies the base's
/// address.
#[derive(Debug, Clone, Copy)]
pub struct BaseFixup {
    /// Byte offset within `Build::text` of the relocated instruction.
    pub instr_offset: usize,
    /// [`ImageAddr::GotBase`], [`ImageAddr::ImageBase`] or [`ImageAddr::ImportSlot`].
    pub base: ImageAddr,
    pub offset: i64,
    /// Fields of the reference this record covers.
    pub part: AddrPart,
}

/// A pointer-sized data slot holding PE's `__ImageBase` plus `addend`.
#[derive(Debug, Clone, Copy)]
pub struct ImageBaseSlot {
    pub data_offset: u64,
    pub addend: i64,
}

/// A 32-bit PC-relative field of an object-linked x86-64 instruction
/// that reads an import's slot (a GOTPCREL-family relocation): the field
/// takes `slot + addend - field`, whatever the instruction.
#[derive(Debug, Clone, Copy)]
pub struct GotPcRelFixup {
    /// Byte offset of the field within `Build::text`.
    pub site_text_offset: u64,
    /// Index into the image's imports.
    pub import_index: usize,
    pub addend: i64,
}

/// A field of an object-linked instruction holding `to + addend - from`: the
/// x86-64 medium and large PIC forms relative to `_GLOBAL_OFFSET_TABLE_`
/// (psABI 4.4.1), and PE's image-relative ones, from `__ImageBase`.
#[derive(Debug, Clone, Copy)]
pub struct ImageRelField {
    /// Byte offset of the field within `Build::text`.
    pub site_text_offset: u64,
    pub to: ImageAddr,
    pub from: ImageAddr,
    pub addend: i64,
    /// Field width in bytes: 4 or 8.
    pub width: u8,
}

/// An address the image writer places, named by what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageAddr {
    /// The relocated field itself.
    Site,
    /// The GOT base `_GLOBAL_OFFSET_TABLE_` names.
    GotBase,
    /// The image's base address, PE `__ImageBase`.
    ImageBase,
    /// A `Build::text` byte offset.
    Text(u64),
    /// A byte offset in the data-byte space, zero-fill tail included.
    Data(u64),
    /// The GOT slot of an import, by index into the image's imports.
    ImportSlot(usize),
    /// A link-time constant address: `S + A` of an unresolved weak
    /// reference, whose `S` is 0.
    Absolute(u64),
}

/// Relocation for `Inst::ImmData`: the codegen emits an
/// `adrp + add` placeholder pair to materialize the address into
/// the VM accumulator, and the writer patches it once it knows where
/// `__data` lands in vmaddr space.
#[derive(Debug, Clone, Copy)]
pub struct DataFixup {
    /// Byte offset within `Build::text` of the relocated instruction.
    pub instr_offset: usize,
    /// Offset into `Build::data`.
    pub data_offset: u64,
    /// Displacement from the object's address: `S + A`.
    pub addend: i64,
    /// Fields of the reference this record covers.
    pub part: AddrPart,
}

/// Relocation for an inline-asm main-stream instruction that references a
/// label defined in one of the template's pushed sections (`jmp 6f` where
/// `6:` sits in a `.pushsection` block). The two land in different object
/// sections, so the reference is a relocation against the target section's
/// symbol, not an in-stream displacement. The writer resolves `section_index`
/// to that section's placement and emits one PC-relative reloc.
#[derive(Debug, Clone, Copy)]
pub struct AsmSectionTextRef {
    /// Byte offset within `Build::text` of the relocated field (the branch
    /// displacement); the reloc's `r_offset`.
    pub instr_offset: usize,
    /// Index into `Build::asm_sections` of the section holding the label.
    pub section_index: usize,
    /// Byte offset of the label within that section's own bytes.
    pub section_offset: u32,
    /// Addend applied on top of the label's placed offset; -4 for a 4-byte
    /// PC-relative field, whose displacement is measured from its own end.
    pub addend: i64,
    /// The field holds the label's absolute address (a `$LABEL` immediate)
    /// rather than a PC-relative displacement. x86_64 only.
    pub absolute: bool,
    /// Field flavor: `Data` is the x86_64 rel32 / abs32 field; an aarch64
    /// branch or `adr` carries the instruction-field kind, which selects
    /// the `R_AARCH64_*` type and the in-place patch.
    pub kind: crate::badc_codegen::asm::AsmRelocKind,
}

/// Relocation for a function-body inline-asm instruction whose operand
/// names a symbol (`adrp x0, sym`, `ldr w0, [x0, :lo12:sym]`). One record
/// covers one instruction word in `Build::text`; `kind` is the section
/// encoder's field flavor, so the relocatable writer emits the same
/// `R_AARCH64_*` row for either path. The emitter resolves an
/// internal-linkage data name to its offset (`AsmSectionTarget::Data`) and
/// leaves every other name symbolic. aarch64-only; the x86_64 function-body
/// path records its RIP-relative symbol operands as [`UserExternDataRef`] /
/// [`DataFixup`].
#[derive(Debug, Clone)]
pub struct AsmSymFixup {
    /// Byte offset within `Build::text` of the instruction word.
    pub instr_offset: usize,
    pub kind: crate::badc_codegen::asm::AsmRelocKind,
    /// Only the `Data` and `Symbol` arms are produced.
    pub target: crate::badc_codegen::asm::AsmSectionTarget,
    pub addend: i64,
}

/// Relocation for an inline-asm instruction taking a template-local label's
/// address as an absolute immediate (`pushq $1f`). The label and the
/// referencing instruction share `.text`, but the address is a link-time
/// value, so the 32-bit immediate carries an `R_X86_64_32S` reloc against the
/// `.text` symbol with the label's text offset as addend.
#[derive(Debug, Clone, Copy)]
pub struct AsmTextAbsRef {
    /// Byte offset within `Build::text` of the relocated 4-byte immediate.
    pub field_offset: usize,
    /// Byte offset within `Build::text` of the referenced label.
    pub target_offset: usize,
}

/// An x86-64 instruction field holding a link-time address as a
/// sign-extended 32-bit displacement: the table of a switch dispatch or the
/// base of an indexed access, `sym(,%index,scale)`. Only a relocatable
/// object for a static link carries one ([`NativeOptions::abs32_addrs`]);
/// the ELF writer emits an `R_X86_64_32S` per field.
#[derive(Debug, Clone)]
pub struct AbsAddrRef {
    /// Byte offset within `Build::text` of the 4-byte field.
    pub field_offset: usize,
    pub target: AbsAddrTarget,
    /// Signed addend applied to the resolved target (for `pc_rel`, includes
    /// `disp - 4 - trailing`).
    pub addend: i64,
    /// Emit `R_X86_64_PC32` when true, `R_X86_64_32S` when false.
    pub pc_rel: bool,
}

/// What an [`AbsAddrRef`] addresses.
#[derive(Debug, Clone)]
pub enum AbsAddrTarget {
    /// Offset into `Build::data`.
    Data(u64),
    /// A data symbol another unit defines.
    Extern(alloc::string::String),
    /// Offset into `RodataBuild::bytes`, a switch table.
    Rodata(u64),
}

/// Address-materialization site in `Build::text` reaching a byte of
/// `RodataBuild::bytes`: `lea reg, [rip+disp32]` on x86_64 (disp32 at
/// `code_offset + 3`) or any rip-relative operand's displacement
/// ([`AddrPart::Disp32`]), `adrp + add` on aarch64. Same patch shape as
/// [`DataFixup`], resolved against the read-only blob's base instead.
#[derive(Debug, Clone, Copy)]
pub struct RodataAddrFixup {
    /// Byte offset within `Build::text` of the instruction (pair), or of
    /// the displacement for `Disp32`.
    pub code_offset: usize,
    /// Offset into `RodataBuild::bytes`.
    pub rodata_offset: u64,
    pub part: AddrPart,
}

/// 4-byte slot inside `RodataBuild::bytes` holding a text-relative
/// displacement: once layout is final the slot receives
/// `(text_base + text_offset) - (rodata_base + base_offset)` as a
/// little-endian i32. Switch dispatch reads the slot and adds the
/// table base back, so the stored difference keeps the image free of
/// absolute-address relocations. The relocatable writer emits each
/// slot as an `R_*_PC32`-class reloc against the `.text` section
/// symbol with `addend = text_offset + (slot_offset - base_offset)`.
#[derive(Debug, Clone, Copy)]
pub struct RodataRel32 {
    /// Slot position within `RodataBuild::bytes`.
    pub slot_offset: u64,
    /// Base the difference is taken against (the table start).
    pub base_offset: u64,
    /// Target byte offset within `Build::text`.
    pub text_offset: u64,
}

/// 8-byte slot inside `RodataBuild::bytes` holding the absolute
/// address of a `Build::text` byte. Only relocatable output uses this
/// form: the ET_REL writer emits one `R_*_64` against the `.text`
/// section symbol with `addend = text_offset`, the addend-names-the-
/// target shape jump-table discovery in unwind tooling requires. A
/// final image never carries these (its tables use [`RodataRel32`]
/// differences, keeping the image free of load-time relocations).
#[derive(Debug, Clone, Copy)]
pub struct RodataAbs64 {
    /// Slot position within `RodataBuild::bytes`.
    pub slot_offset: u64,
    /// Target byte offset within `Build::text`.
    pub text_offset: u64,
}

/// A data-image slot holding the address of a labeled code location
/// (GNU C `&&label` in a static initializer), resolved once the owning
/// function's block layout is final. The relocatable writers emit one
/// `R_*_64` against the `.text` section symbol with `addend =
/// text_offset`, the same shape a function-pointer initializer takes;
/// the final-image writers bake the address in and add a load-time
/// rebase entry where the format needs one.
#[derive(Debug, Clone, Copy)]
pub struct LabelReloc {
    /// Byte offset in `Program::data` of the 8-byte slot.
    pub data_offset: u64,
    /// Target byte offset within `Build::text`.
    pub text_offset: u64,
}

/// Read-only data materialized during native emit: switch dispatch
/// tables and floating-point literals. Kept out of `Build::text` so the
/// code section holds only instructions, and out of `Build::data`
/// because data/bss offsets are fixed before lowering runs. Writers
/// place `bytes` in a read-only region at an 8-aligned address, resolve
/// `addr_fixups` sites, and fill each `rel32` slot; `abs64` slots
/// surface as relocations of the relocatable object.
#[derive(Debug, Default)]
pub struct RodataBuild {
    pub bytes: Vec<u8>,
    pub addr_fixups: Vec<RodataAddrFixup>,
    pub rel32: Vec<RodataRel32>,
    pub abs64: Vec<RodataAbs64>,
    /// Floating literals, placed after the tables by [`Self::place_literals`].
    pub literals: LiteralPool,
}

/// One slot per pattern and width, in a run of 8-byte and one of 4-byte slots.
#[derive(Debug, Default)]
pub struct LiteralPool {
    slots: alloc::collections::BTreeMap<(u128, u8), u64>,
    runs: [Vec<u8>; Self::WIDTHS.len()],
    /// `(code_offset, width, offset in run, part)` per load.
    loads: Vec<(usize, u8, u64, AddrPart)>,
    /// `(offset, len)` of each run in `RodataBuild::bytes` once placed.
    pub spans: [(u64, u64); Self::WIDTHS.len()],
}

/// A read of the literal `bits` of `width` bytes. At the code offset `site`
/// is the `adrp` + `ldr` pair, or the displacement of a rip-relative operand.
/// One of 32 bytes has `bits` twice.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LiteralUse {
    pub(crate) site: usize,
    pub(crate) bits: u128,
    pub(crate) width: u8,
}

impl LiteralPool {
    /// The widths of the runs, in placement order.
    pub const WIDTHS: [u8; 4] = [8, 4, 16, 32];

    fn run(width: u8) -> usize {
        let run = Self::WIDTHS.iter().position(|&w| w == width);
        run.expect("a literal has one of the widths")
    }

    /// `part` of the literal's address is what the site takes.
    pub(crate) fn load(&mut self, literal: LiteralUse, part: AddrPart) {
        let LiteralUse { site, bits, width } = literal;
        let run = &mut self.runs[Self::run(width)];
        let at = *self.slots.entry((bits, width)).or_insert_with(|| {
            let at = run.len() as u64;
            run.extend(bits.to_le_bytes().iter().cycle().take(width.into()));
            at
        });
        self.loads.push((site, width, at, part));
    }

    /// Takes the reads of `part` in their order, so that each literal gets the slot that it would
    /// have without parts.
    pub(crate) fn join(&mut self, part: Self, code: usize) {
        for (site, width, at, piece) in part.loads {
            let slot = &part.runs[Self::run(width)][at as usize..];
            let mut bits = [0; 16];
            let len = usize::from(width).min(bits.len());
            bits[..len].copy_from_slice(&slot[..len]);
            let literal = LiteralUse {
                site: site + code,
                bits: u128::from_le_bytes(bits),
                width,
            };
            self.load(literal, piece);
        }
    }
}

impl RodataBuild {
    /// Append the literal runs to `bytes` and their loads to `addr_fixups`;
    /// once, after the last function.
    pub(crate) fn place_literals(&mut self) {
        let pool = &mut self.literals;
        for (k, width) in LiteralPool::WIDTHS.into_iter().enumerate() {
            let width = usize::from(width);
            if pool.runs[k].is_empty() {
                continue;
            }
            let at = self.bytes.len().next_multiple_of(width);
            self.bytes.resize(at, 0);
            self.bytes.append(&mut pool.runs[k]);
            pool.spans[k] = (at as u64, (self.bytes.len() - at) as u64);
        }
        for (code_offset, width, at, part) in pool.loads.drain(..) {
            self.addr_fixups.push(RodataAddrFixup {
                code_offset,
                rodata_offset: pool.spans[LiteralPool::run(width)].0 + at,
                part,
            });
        }
    }

    /// Length of the part of `bytes` ahead of the literals: the tables.
    pub fn tables_len(&self) -> u64 {
        let spans = self.literals.spans.iter().filter(|s| s.1 > 0);
        spans.map(|s| s.0).min().unwrap_or(self.bytes.len() as u64)
    }
}

/// Object-link analogue of [`RodataRel32`]: a 4- or 8-byte slot
/// inside the merged data stream (reloc-bearing read-only sections
/// fold into it) whose final value is `target_vaddr - slot_vaddr`.
/// Produced by the linker from pc-relative relocations whose site
/// lives in a data-family section.
#[derive(Debug, Clone, Copy)]
pub struct DataPcRelReloc {
    pub slot_data_offset: u64,
    /// Target byte offset: within `Build::text` when
    /// `target_in_data` is false, else within the data-byte space
    /// (writers map it like any data offset, zero-fill tail
    /// included).
    pub target_offset: u64,
    /// Offset of the symbol `target_offset` is measured from, before
    /// the relocation addend. An addend can place the target outside
    /// the data image (`sym - 8`), and the data-byte space maps to
    /// non-contiguous runtime regions, so writers attribute the region
    /// from the anchor and apply `target_offset - target_anchor` to the
    /// address it maps to. Equals `target_offset` for a zero addend.
    pub target_anchor: u64,
    pub target_in_data: bool,
    /// Slot width in bytes: 4 or 8.
    pub width: u8,
    /// The slot holds the RVA `target_vaddr - image base`, not a distance.
    pub image_relative: bool,
    /// The slot is an AArch64 branch word: the distance over 4 fills bits
    /// 25:0 and the word's other bits stay.
    pub branch26: bool,
}

/// Text-sited counterpart of [`DataPcRelReloc`]: a plain 4- or 8-byte
/// field inside `Build::text` (an assembler `value - .` record in a
/// pushed executable section) whose final value is
/// `target_vaddr - site_vaddr`, the target in the data-byte space.
/// Produced by the multi-object synthesizer from parked pc-relative
/// data-word relocations; text-target ones resolve during the merge.
#[derive(Debug, Clone, Copy)]
pub struct TextPcRelReloc {
    /// Byte offset of the field within `Build::text`.
    pub site_text_offset: u64,
    /// Target byte offset within the data-byte space (zero-fill tail
    /// included), `S + A` of the source relocation.
    pub target_data_offset: u64,
    /// `S`: the region is taken from it.
    pub target_anchor: u64,
    /// Field width in bytes: 4 or 8.
    pub width: u8,
}

/// An absolute form inside `Build::text` holding `S + A` as a runtime
/// address: a plain N-byte field (`movq $sym, %rax` from an object
/// assembler, a `.quad sym` word in an executable section), or an
/// aarch64 MOVW group taking one 16-bit slice of it. The merge parks
/// these because only the writer knows where the image loads; the
/// writer stores the address and records whatever base relocation its
/// format needs so a slide keeps the field correct.
///
/// Produced by the multi-object synthesizer for a format that rebases
/// an executable section (a plain field) or for an image placed at its
/// link address (either form); a position-independent ELF or Mach-O
/// image has no value to write, and the synthesizer declines the
/// reference instead.
#[derive(Debug, Clone, Copy)]
pub struct TextAbsReloc {
    /// Byte offset of the field within `Build::text`.
    pub site_text_offset: u64,
    /// Target byte offset: within `Build::text` when `target_in_text`
    /// is set, else within the data-byte space (zero-fill tail
    /// included). `S + A` of the source relocation.
    pub target_offset: u64,
    /// `S`: the region is taken from it.
    pub target_anchor: u64,
    pub target_in_text: bool,
    /// ELF relocation type of the source site. badc's relocatable
    /// format is ELF ET_REL on every target, so this names the field's
    /// width and overflow rule through the one relocation table.
    pub rtype: u32,
}

// TLS relocations don't need a writer-time fixup type for Linux:
// the per-target TLS offset (variant-1 TCB_HEAD + offset on
// aarch64, variant-2 -(tls_size - offset) on x86_64) only depends
// on the total TLS block size, which is known when the codegen
// lowers `Inst::TlsAddr`. The codegen materializes the final
// immediate inline; the writer just needs `Build::tls_data` /
// `Build::tls_init_size` to lay out `.tdata` / `.tbss`.
//
// Win64 is different: TLS access goes through `_tls_index`, a
// DWORD whose runtime value the loader writes when it processes
// the TLS directory. The codegen reads that value at every TLS
// access (so the same compiled image works regardless of which
// slot the loader picked). The address of `_tls_index` isn't
// known until the writer lays out the data segments, so each
// `Inst::TlsAddr` lowering site records a [`TlsIndexFixup`] for
// the writer to patch.

/// Relocation for a Win64 TLS access. Records a code site whose
/// instruction needs to be patched with the displacement to the
/// `_tls_index` DWORD slot. The PE writer reserves the slot in
/// `.data` and patches all such fixups once it knows the layout.
///
/// On x86_64 the fixup points at the start of the
/// `mov ecx, [rip+disp32]` instruction; the writer rewrites the
/// disp32 field. On aarch64 the fixup points at an `adrp + ldr`
/// pair (same encoding shape as [`DataFixup`]) that loads the
/// 32-bit `_tls_index` value.
#[derive(Debug, Clone, Copy)]
pub struct TlsIndexFixup {
    /// Byte offset within `Build::text` of the instruction (or
    /// instruction pair) needing patching. See the per-arch
    /// docs above for the exact encoding shape.
    pub instr_offset: usize,
}

/// Relocation for a Win64 TLS access whose final per-variable
/// offset is too large to fit the inline `add` immediate. The
/// codegen records the offset; the writer patches a
/// movz/movk-style sequence. None of our current fixtures trip
/// this -- the `add rd, x16, #imm12` form covers TLS blocks
/// up to 4080 bytes -- but the type is here so larger TLS
/// programs surface a real error rather than silent
/// truncation.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub(crate) struct TlsOffsetFixup {
    pub instr_offset: usize,
    pub var_offset: u64,
}

/// Relocation for a macOS arm64 Thread-Local Variable access.
/// The codegen emits an `adrp + add` pair that materializes the
/// address of the variable's `__thread_vars` descriptor (a
/// 24-byte triple of pointers); the Mach-O writer patches both
/// halves with the descriptor's vmaddr once the
/// `__DATA,__thread_vars` section is laid out. An object another
/// assembler wrote relocates each half on its own.
///
/// The descriptor is shared across every access to the same TLS
/// variable -- the walker dedups TlsLea offsets up front so each
/// variable gets a single descriptor with a stable
/// `descriptor_index` ordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MachoTlvFixup {
    /// Byte offset within `Build::text` of the instruction `part` names:
    /// the `adrp` of a whole pair, whose `add` follows it.
    pub offset: usize,
    /// Index into [`Build::macho_tlv_descriptors`]. The writer
    /// resolves this to the descriptor's vmaddr at patch time.
    pub descriptor_index: usize,
    pub part: aarch64::patch::AddrPart,
}

impl MachoTlvFixup {
    /// The `NT_BADC_MACHO_TLV_FIXUP` record: the offset, then the index
    /// with the part in its top byte (0 whole, 1 page, 2 in-page).
    pub fn note_words(&self) -> [u64; 2] {
        use aarch64::patch::AddrPart;
        let part: u64 = match self.part {
            AddrPart::Page => 1,
            AddrPart::InPage => 2,
            AddrPart::Whole | AddrPart::Disp32 => 0,
        };
        [
            self.offset as u64,
            self.descriptor_index as u64 | part << 56,
        ]
    }

    /// The fixup a note record states; `None` for a part no record names.
    pub fn from_note_words([offset, word]: [u64; 2]) -> Option<Self> {
        use aarch64::patch::AddrPart;
        let part = match word >> 56 {
            0 => AddrPart::Whole,
            1 => AddrPart::Page,
            2 => AddrPart::InPage,
            _ => return None,
        };
        Some(MachoTlvFixup {
            offset: usize::try_from(offset).ok()?,
            descriptor_index: (word & ((1 << 56) - 1)) as usize,
            part,
        })
    }
}

/// A thread-local access whose operand the link supplies. The local-exec
/// shapes carry an immediate the linker resolves against the merged TLS
/// block once every unit's `.tdata` / `.tbss` is concatenated:
///   * Linux/x86_64 -- `mov rd, fs:[0]; add rd, imm32`: variant-2
///     places the block below the thread pointer, so `imm32 =
///     merged_offset - roundup(merged_size, align)`.
///   * Linux/aarch64 -- `mrs rd, tpidr_el0; add rd, rd, #hi12, lsl 12;
///     add rd, rd, #lo12`: variant-1 places the block above the thread
///     pointer after a 16-byte TCB reserve, so the pair adds
///     `roundup(16, align) + merged_offset`.
///   * Windows -- the TEB sequence ending in `lea rd, [r10 + disp32]` /
///     `add rd, x16, #imm12`: the register already holds the module's
///     TLS block base, so the field is `merged_offset`. This shape also
///     records a `TlsIndexFixup`, which is how the linker tells it apart
///     from the ELF shape on the same machine.
/// The codegen leaves the immediate at a single-unit default (or 0 for an
/// extern access); `target` selects how the linker finds `merged_offset`.
/// [`ElfTpoffTarget::InitialExec`] marks the initial-exec shape instead,
/// whose operand is a GOT slot.
#[derive(Debug, Clone)]
pub struct ElfTpoffFixup {
    /// Byte offset within `Build::text` of the field the linker rewrites:
    /// the x86_64 imm32 or disp32, the first aarch64 `add`, or the
    /// initial-exec `adrp`.
    pub imm_offset: usize,
    pub target: ElfTpoffTarget,
}

/// A `_Thread_local` access by symbol: local-exec when this unit defines it
/// (a weak definition), else the GOT, as another unit may be a library.
#[derive(Debug, Clone)]
pub(crate) struct TlsSymbolRef {
    pub name: alloc::string::String,
    pub defined_here: bool,
}

/// How the link resolves an [`ElfTpoffFixup`].
#[derive(Debug, Clone)]
pub enum ElfTpoffTarget {
    /// Cross-unit `extern _Thread_local` in the Windows TEB shape: the
    /// merged offset is the named symbol's entry in the merged TLS symbol
    /// table.
    Extern(String),
    /// Same-unit `_Thread_local`: the merged offset is this unit's
    /// base in the merged TLS block plus this byte offset within the
    /// unit's own block.
    Local(u64),
    /// A thread-local another ELF unit or a shared library defines, read
    /// initial-exec through the GOT slot holding its offset from the
    /// thread pointer (R_X86_64_GOTTPOFF, R_AARCH64_TLSIE_*); an executable
    /// link rewrites it to local-exec where it defines the variable.
    InitialExec(String),
    /// Linux `-fPIC`: the TLS descriptor sequence starting at the fixup,
    /// of the named variable, or of the module's block followed by this
    /// unit offset into it.
    Descriptor(String),
    ModuleDescriptor(u64),
}

/// Relocatable-object call site: the byte offset of the BL / B
/// (aarch64) or CALL / JMP (x86_64) placeholder that reaches an
/// external symbol via its PLT trampoline. The final-image
/// writer rewrites these in place after the trampoline pool is
/// laid out; the `OutputKind::Relocatable` writer surfaces them
/// as `R_AARCH64_CALL26` / `R_X86_64_PLT32` entries in
/// `.rela.text` against the import's external symbol.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // consumed only by the std-only elf_reloc writer
pub struct RelocCallSite {
    /// Byte offset within `Build::text` of the call instruction.
    /// For aarch64 BL/B the imm26 occupies the low 26 bits of
    /// the 4-byte instruction; the ELF reloc applies at this
    /// offset directly. For x86_64 CALL/JMP rel32 the rel32
    /// operand starts at `instr_offset + 1`; the ELF reloc
    /// applies there.
    pub instr_offset: usize,
    /// Index into `Build::imports.imports` -- which external
    /// symbol the call reaches for.
    pub import_index: usize,
    /// `true` for tail-jumps (`b` / `jmp rel32`), `false` for
    /// calls (`bl` / `call rel32`). x86_64 uses `R_X86_64_PLT32`
    /// for both; aarch64 types the field `R_AARCH64_JUMP26` /
    /// `R_AARCH64_CALL26`, the AAELF64 relocations for `b` / `bl`.
    pub is_tail: bool,
    /// `true` for an address-of site (`lea` rip-relative on
    /// x86_64, `adrp + add` on aarch64) materializing the import's
    /// stub address (`Inst::ImmExtCode`). The relocatable writer
    /// emits a PC-relative data reloc (`R_X86_64_PC32` /
    /// `R_AARCH64_ADR_PREL_PG_HI21` + `R_AARCH64_ADD_ABS_LO12_NC`)
    /// against the import symbol rather than the call relocation.
    #[allow(dead_code)]
    pub is_addr: bool,
}

/// A call or tail branch to code of the unit that its displacement field
/// cannot reach: the AArch64 `b` / `bl` field reaches 128 MiB either way.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // consumed only by the std-only elf_reloc writer
pub struct FarBranchSite {
    /// Byte offset within `Build::text` of the branch instruction.
    pub instr_offset: usize,
    /// Byte offset within `Build::text` of its target.
    pub target: usize,
    /// `true` for `b`, `false` for `bl`.
    pub is_tail: bool,
}

/// The error for a branch at `from` whose target at `to` lies beyond its
/// reach in an image the lowering lays out itself.
pub(crate) fn branch_beyond_reach(from: usize, to: usize) -> crate::badc_codegen::error::C5Error {
    crate::badc_codegen::error::C5Error::internal(alloc::format!(
        "a branch at .text+{from:#x} cannot reach its target at .text+{to:#x}"
    ))
}

/// Cross-TU user-function call site. Same shape as
/// [`RelocCallSite`] but the target is named directly --
/// `extern_function_imports` lives on `Program`, not on `Build`,
/// and a single `String` per call site is cheaper than threading
/// a second `Vec<String>` plus an index. Unique names get folded
/// into one undefined symbol each by the writer's strtab build.
#[derive(Debug, Clone)]
#[allow(dead_code)] // consumed only by the std-only elf_reloc writer
pub struct UserExternCallSite {
    /// Byte offset within `Build::text` of the call instruction.
    /// Same convention as [`RelocCallSite::instr_offset`].
    pub instr_offset: usize,
    /// Symbol name of the cross-TU callee. The writer interns
    /// this into the strtab and emits one undefined symbol per
    /// unique name.
    pub symbol_name: alloc::string::String,
    /// `true` for tail-jumps (`b` / `jmp rel32`), `false` for
    /// calls (`bl` / `call rel32`).
    pub is_tail: bool,
}

/// Cross-TU data reference. Same `adrp + add` (aarch64) or
/// `lea` rip-rel (x86_64) shape as [`DataFixup`], but the
/// target is a named symbol defined in another TU rather than
/// a local `.data` byte offset. The writer emits one undefined
/// `STT_NOTYPE STB_GLOBAL` symbol per unique name (untyped) and
/// one reloc per ref pointing at that symbol; the name also
/// enters the unit's `NT_BADC_EXTERN_DATA` note, which carries
/// what the symbol type no longer does. A cross-TU function
/// pointer rides this channel too -- materializing an address is
/// the same lowering -- so the note names functions as well as
/// data.
#[derive(Debug, Clone)]
#[allow(dead_code)] // consumed only by the std-only elf_reloc writer
pub struct UserExternDataRef {
    /// Byte offset within `Build::text` of the `adrp` /
    /// `lea`-prefix instruction. The writer pairs it with the
    /// follow-up `add` on aarch64 to emit both halves of the
    /// page-relative load. For a `direct_pcrel` entry the disp32
    /// starts at `instr_offset + 3` as for the GOT form.
    pub instr_offset: usize,
    /// Symbol name of the cross-TU data global.
    pub symbol_name: alloc::string::String,
    /// `None` for the default GOT-relaxable load. `Some(addend)` for a
    /// direct `R_X86_64_PC32` against the symbol (x86_64 only), the shape a
    /// segment-qualified inline-asm `%a` operand takes (`%%gs:sym(%rip)`):
    /// the access rides the symbol's link-time value, so a GOT indirection
    /// would be wrong. `addend` is the operand's constant offset less the
    /// 4-byte PC-relative end skew.
    pub direct_pcrel: Option<i64>,
    /// `symbol_name` is a dllimport entity's import-address slot
    /// `__imp_<name>`, which the reference reads instead of a GOT entry.
    pub import_slot: bool,
}

/// A PE image reaches a dllimport entity through its import-address slot
/// `__imp_<name>`: each address reference reads the slot. The address of a
/// header-bound import becomes such a reference too.
pub(crate) fn read_import_slots(
    program: &crate::badc_codegen::program::Program,
    imports: &ResolvedImports,
    call_sites: &mut Vec<RelocCallSite>,
    data_refs: &mut Vec<UserExternDataRef>,
) {
    use crate::badc_codegen::symbol::SymbolClass;
    let imported = |s: &&crate::badc_codegen::symbol::Symbol| s.dllimport && !s.defined_here;
    let named: alloc::collections::BTreeSet<&str> = (program.symbols.iter())
        .filter(|s| imported(s) && s.class != SymbolClass::Sys as i64)
        .map(|s| s.link_name())
        .collect();
    let bound: alloc::collections::BTreeSet<i64> = (program.symbols.iter())
        .filter(|s| imported(s) && s.class == SymbolClass::Sys as i64)
        .map(|s| s.val)
        .collect();
    for r in data_refs.iter_mut() {
        if r.direct_pcrel.is_none() && named.contains(r.symbol_name.as_str()) {
            r.symbol_name = alloc::format!("__imp_{}", r.symbol_name);
            r.import_slot = true;
        }
    }
    call_sites.retain(|s| {
        let import = &imports.imports[s.import_index];
        if !s.is_addr || !bound.contains(&import.binding_idx) {
            return true;
        }
        data_refs.push(UserExternDataRef {
            instr_offset: s.instr_offset,
            symbol_name: alloc::format!("__imp_{}", import.real_symbol),
            direct_pcrel: None,
            import_slot: true,
        });
        false
    });
}

/// Relocation for a function-pointer literal (`Inst::ImmCode`).
/// Same shape as [`DataFixup`], but the target is another position
/// inside `Build::text` rather than `Build::data`.
#[derive(Debug, Clone, Copy)]
pub struct FuncFixup {
    /// Byte offset within `Build::text` of the relocated instruction.
    pub instr_offset: usize,
    /// Byte offset within `Build::text` of the target function's first
    /// instruction. Resolved by the codegen during `lower()` so the
    /// writer doesn't need to consult `pc_to_native` for this entry.
    pub target_native_offset: usize,
    /// Displacement from the target's address: `S + A`.
    pub addend: i64,
    /// Fields of the reference this record covers.
    pub part: AddrPart,
}
