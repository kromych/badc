//! Initializer parsing and packing.
//!
//! Every leaf of an initializer for an object with static storage
//! duration folds to a constant or a relocatable address at parse time,
//! so the per-target writers can lay the bytes into the data segment
//! with the rebase entries they need. The parse side reads the array,
//! struct and union forms -- designated and positional entries, brace
//! elision, anonymous-group descent, string literals -- and the write
//! side turns one leaf into bytes plus its relocation.
//!
//! One aggregate walk serves both destinations, `.data` for static
//! storage and runtime stores for a stack local; [`InitTarget`] selects
//! the leaf store.

use crate::badc_codegen::diag::Code;
use alloc::format;
use alloc::vec::Vec;

use super::super::lexer::{InitEntry, LexerSnapshot};
use super::super::token::Token;
use super::Compiler;
use super::const_expr::ConstVal;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::softfloat::F128;
use crate::badc_codegen::types::AnonMember;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{
    add_ptr_level, is_bool_ty, is_integer_scalar_ty, is_pointer_ty, is_struct_ty,
    is_struct_value_ty, is_unsigned_ty, is_vector_ty, is_void_ty, pointee_ty, strip_unsigned,
    struct_id_of, struct_ptr_depth, struct_ty_for,
};

/// A resolved chained array designator `[i][j]...`: `base` and
/// `range_end` are flat element indices at the level the run started
/// (`range_end == 0` for the single form), `depth` the levels it
/// descended below that level, and `element_chain` an unconsumed
/// `[` / `.` continuation into the element (the `=` was consumed
/// otherwise).
pub(super) struct ArrayDesignator {
    pub(super) base: i64,
    pub(super) range_end: i64,
    pub(super) depth: usize,
    pub(super) element_chain: bool,
}

/// The image an object's storage is reserved in.
pub(super) enum DataStore {
    /// The unit's `.data` image.
    Static,
    /// The thread-local block that becomes `.tdata` / `.tbss`.
    ThreadLocal,
}

/// What the head of an array initializer turned out to be.
enum ArrayInitHead {
    /// A string literal (C99 6.7.8p14/p15); these are its elements.
    String(Vec<(i128, InitElemReloc)>),
    /// A brace list, inside this many still-open grouping parens.
    BraceList(usize),
}

/// One parsed array-designator subscript: `[lo]`, or the GNU range form
/// `[lo ... hi]` with `ranged` set (`hi == lo` for the single form).
pub(super) struct DesignatorSubscript {
    pub(super) lo: i64,
    pub(super) hi: i64,
    pub(super) ranged: bool,
}

/// What a brace level accepts in one subscript, and the index check it
/// applies before the closing `]` is required.
pub(super) enum DesignatorRule {
    /// `0 <= lo <= hi < extent`, reported as one out-of-bounds message.
    Extent(i64),
    /// `lo >= 0` and `hi >= lo`, each reported on its own. Levels whose
    /// extent is not yet known (a deferred array size) use this.
    Ordered,
    /// No check here: the caller applies its own once the `]` is consumed.
    Deferred,
    /// One index, no GNU range. A `...` is left unconsumed, so the `]`
    /// step reports it.
    SingleIndex,
}

/// A string literal staged in the data segment, ready to fill an
/// array-shaped destination. Every string-literal initializer -- bare
/// or brace-wrapped array, multi-dimensional row, struct member,
/// flexible array member -- reads its elements through this, so the
/// C99 6.7.8p14/p21 copy rules are stated once.
pub(super) struct StagedStringLiteral {
    /// Data-segment offset of the literal's first byte.
    start: usize,
    /// Bytes per element: 1 for a narrow literal, the target's
    /// `wchar_t` width for a wide one.
    elem_bytes: usize,
    /// Elements the literal spells, terminator excluded. An embedded
    /// NUL is one of them (C99 6.4.5p5 counts it in the literal's
    /// length), not a stop.
    chars: usize,
    line: usize,
    /// Source offset of the literal's first token.
    pos: usize,
}

impl StagedStringLiteral {
    /// Elements that initialize a destination of `target` elements
    /// (`None` when its size is taken from the initializer). C99
    /// 6.7.8p14: the spelled characters plus the terminator, which is
    /// dropped when the literal exactly fills a bounded destination.
    /// A count above `target` is the caller's "too many initializers".
    fn elem_count(&self, target: Option<usize>) -> usize {
        match target {
            Some(t) if self.chars >= t => self.chars,
            _ => self.chars + 1,
        }
    }

    /// Whether the literal is too long for `bound` elements (C99 6.7.8p14).
    pub(super) fn overruns(&self, bound: usize) -> bool {
        self.chars > bound
    }
}

/// A constant address of a global's sub-object (see
/// [`Compiler::parse_const_address`]): its displacement in the global's
/// data, the global, whether the designation is an array that decayed, and
/// the type of the address.
pub(super) struct ConstAddress {
    pub(super) off: i64,
    pub(super) sym_idx: usize,
    pub(super) is_array: bool,
    pub(super) ty: i64,
}

/// A constant initializer leaf: the bits it stores, the relocation they
/// need, and the type of the expression they come from, which the
/// initializer converts from as if by assignment (C99 6.7.8p11).
#[derive(Clone, Copy)]
pub(super) struct InitLeaf {
    pub(super) value: i128,
    pub(super) reloc: InitElemReloc,
    pub(super) ty: i64,
    pub(super) enumeration: Option<i64>,
}

impl InitLeaf {
    fn of(value: i128, reloc: InitElemReloc, ty: i64) -> Self {
        InitLeaf {
            value,
            reloc,
            ty,
            enumeration: None,
        }
    }

    /// The arithmetic constant a leaf without a relocation holds.
    pub(super) fn arith(&self) -> Option<ConstVal> {
        match self.reloc {
            InitElemReloc::None => Some(ConstVal::Int {
                val: self.value,
                ty: self.ty,
                enumeration: self.enumeration,
            }),
            InitElemReloc::FloatBits => Some(ConstVal::Float {
                val: F128::from_bits(self.value as u128),
                ty: self.ty,
            }),
            _ => None,
        }
    }

    /// An integer constant zero: a null pointer constant (C99 6.3.2.3p3).
    pub(super) fn is_zero_int(&self) -> bool {
        matches!(self.reloc, InitElemReloc::None) && self.value == 0
    }
}

/// Relocation kind for one initializer-element value. Tracks
/// whether the bytes need to be patched at link / load time so
/// the per-format writer can emit the right rebase entry.
#[derive(Debug, Clone, Copy)]
pub(super) enum InitElemReloc {
    /// Plain integer constant; bytes are final.
    None,
    /// Value is a data-segment offset; needs a DataReloc. The
    /// optional payload is the originating `Token::Glo`
    /// symbol's index (for `&global` initializers) or `None`
    /// for string-literal addresses where no source symbol
    /// owns the bytes. Cross-TU link-unit assembly reads this
    /// to convert `Some(sym)` entries against undefined
    /// externals into `DataDataAbs64` relocations.
    Data(Option<usize>),
    /// Value is a function ent_pc; needs a CodeReloc. The
    /// payload is the function's symbol index, captured at parse
    /// time so the post-body fixup pass can look up the
    /// resolved ent_pc and patch both the data bytes and
    /// the matching `Program::code_relocs` entry.
    Code(usize),
    /// Value is a `&&label` block address (GNU C labels as values) in the
    /// function being parsed; needs a `LabelReloc`. The payload is the
    /// label id, which the walker resolves to a basic block and native
    /// emit to a text offset.
    Label(crate::c5::ast::LabelId),
    /// Value is the binary128 encoding of a floating constant, which
    /// holds every floating type's value exactly. No on-image relocation:
    /// the marker separates `static float a[] = { 1.0f }`, a floating
    /// value, from `static float a[] = { 1 }`, an integer the writer
    /// still has to convert.
    FloatBits,
}

/// Where an initializer engine writes its leaves. The aggregate walk is
/// identical for both, so it is written once and parameterized by this.
///
/// `base` is the aggregate's own start: an absolute `self.data` index
/// for `Data`, a byte offset relative to `local_val` for `Runtime`.
#[derive(Clone, Copy)]
pub(super) enum InitTarget {
    /// Stage constant bytes into `self.data` (file-scope, `static`,
    /// and the constant-local fast path that later `Mcpy`s the blob).
    Data { base: usize },
    /// Emit runtime store elements at `local_val + offset` for a
    /// stack local whose initializer is not all compile-time constant.
    Runtime { local_val: i64, base: i64 },
}

/// The stores a runtime aggregate initializer has staged, in list order,
/// and the bytes they write as disjoint spans, end by start.
#[derive(Default)]
pub(super) struct RuntimeInitStores {
    list: Vec<super::super::ast::RuntimeInitElement>,
    written: alloc::collections::BTreeMap<i64, i64>,
    unions: super::super::ast::UnionMembers,
}

impl RuntimeInitStores {
    /// Stage `e`, which writes `bytes` bytes.
    fn push(&mut self, e: super::super::ast::RuntimeInitElement, bytes: i64) {
        let (mut lo, mut hi) = (e.offset, e.offset + bytes.max(0));
        self.list.push(e);
        if let Some((&start, &end)) = self.written.range(..lo).next_back()
            && end >= lo
        {
            (lo, hi) = (start, hi.max(end));
        }
        while let Some((&start, &end)) = self.written.range(lo..=hi).next() {
            self.written.remove(&start);
            hi = hi.max(end);
        }
        if lo < hi {
            self.written.insert(lo, hi);
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Whether a staged store writes a byte of `[lo, hi)`.
    fn writes_into(&self, lo: i64, hi: i64) -> bool {
        let below = self.written.range(..hi).next_back();
        below.is_some_and(|(_, &end)| end > lo)
    }

    pub(super) fn take(
        &mut self,
    ) -> (
        Vec<super::super::ast::RuntimeInitElement>,
        super::super::ast::UnionMembers,
    ) {
        self.written.clear();
        (
            core::mem::take(&mut self.list),
            core::mem::take(&mut self.unions),
        )
    }

    pub(super) fn clear(&mut self) {
        self.list.clear();
        self.written.clear();
        self.unions.clear();
    }
}

/// The sub-object a C99 6.7.8p7 designator list resolves to: its byte
/// offset and field record, plus the run a GNU `[lo ... hi]` step selects
/// (`extra` sub-objects after the first, `stride` bytes apart), which the
/// caller fills by re-parsing the entry value once per index. `steps`
/// holds the list's steps, the range's at index `range_step`.
pub(super) struct DesignatedSubobject {
    pub offset: i64,
    pub field: crate::badc_codegen::types::StructField,
    pub extra: i64,
    pub stride: i64,
    steps: Vec<DesignatorStep>,
    range_step: usize,
}

/// One step of a designator list: the subobject it names within the
/// object the step before it named, placed at `base`.
#[derive(Clone)]
enum DesignatorStep {
    /// Member `idx` of structure or union `sid`.
    Member { sid: usize, idx: usize, base: i64 },
    /// Element `index` of the array member `array`.
    Element {
        array: alloc::boxed::Box<crate::badc_codegen::types::StructField>,
        index: i64,
        base: i64,
    },
}

impl DesignatedSubobject {
    /// The steps naming the last sub-object of a range, after which
    /// initialization resumes (the GNU C range extension).
    fn last_steps(&self) -> Vec<DesignatorStep> {
        let shift = self.extra * self.stride;
        let mut steps = self.steps.clone();
        for (k, step) in steps.iter_mut().enumerate() {
            match step {
                DesignatorStep::Element { index, .. } if k == self.range_step => {
                    *index += self.extra
                }
                DesignatorStep::Member { base, .. } | DesignatorStep::Element { base, .. }
                    if k > self.range_step =>
                {
                    *base += shift
                }
                _ => {}
            }
        }
        steps
    }
}

impl InitTarget {
    /// The aggregate's start offset (data index for `Data`,
    /// local-relative for `Runtime`).
    fn base(self) -> i64 {
        match self {
            InitTarget::Data { base } => base as i64,
            InitTarget::Runtime { base, .. } => base,
        }
    }

    /// Same kind, re-based to `new_base` for descent into a member /
    /// element sub-object at that offset.
    fn rebased(self, new_base: i64) -> InitTarget {
        match self {
            InitTarget::Data { .. } => InitTarget::Data {
                base: new_base as usize,
            },
            InitTarget::Runtime { local_val, .. } => InitTarget::Runtime {
                local_val,
                base: new_base,
            },
        }
    }

    fn is_runtime(self) -> bool {
        matches!(self, InitTarget::Runtime { .. })
    }
}

/// Where a parse stands, for undoing it exactly: the lexer, the
/// diagnostics reported, the lengths of the data, its relocation lists and
/// the block-scope statics' records, the jump records, and every field
/// `compiler_state!` gives a discipline. A speculation, a lookahead that may
/// stage a literal, and an initializer pre-scan each rewind to one
/// ([`Compiler::rewind_parse`]); the parse that follows reports what
/// applies again.
#[derive(Clone)]
pub(super) struct ParseMark {
    lex: LexerSnapshot,
    reported: (usize, usize),
    pub(super) data: usize,
    data_relocs: usize,
    code_relocs: usize,
    code_reloc_sym_idx: usize,
    extern_data_relocs: usize,
    pending_label_relocs: usize,
    block_statics: usize,
    jumps: super::jumps::JumpsMark,
    fields: super::FieldsMark,
}

impl ParseMark {
    /// The lexer position alone, for re-reading the tokens while what was
    /// staged since stays: a parse that returns forward to a later mark.
    pub(super) fn tokens(&self) -> LexerSnapshot {
        self.lex.clone()
    }
}

#[cfg(test)]
thread_local! {
    /// Entries initializer roll-backs and override retirements examined, entries
    /// a sweep per roll-back would examine, and conditional parses begun.
    pub(crate) static INIT_BOOKKEEPING: core::cell::Cell<(u64, u64, u64)> =
        const { core::cell::Cell::new((0, 0, 0)) };
}

#[cfg(test)]
pub(super) fn note_init_bookkeeping(examined: usize, swept: usize, cond_parses: usize) {
    INIT_BOOKKEEPING.with(|c| {
        let (e, s, p) = c.get();
        c.set((
            e + examined as u64,
            s + swept as u64,
            p + cond_parses as u64,
        ));
    });
}

#[cfg(not(test))]
pub(super) fn note_init_bookkeeping(_examined: usize, _swept: usize, _cond_parses: usize) {}

/// A `&&label` element staged while parsing a function body: the data
/// slot at `data_offset` holds the address of `label`'s code location
/// plus `addend`. Moved onto the finished function so the walk can
/// resolve the label to a basic block.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PendingLabelReloc {
    pub data_offset: u64,
    pub label: crate::c5::ast::LabelId,
}

/// Remove the entries of `items` that `pick` selects, with their
/// counterparts in the parallel list `tags`, in order.
fn take_where<T>(
    items: &mut Vec<T>,
    tags: &mut Vec<usize>,
    pick: impl Fn(&T) -> bool,
) -> Vec<(T, usize)> {
    debug_assert_eq!(items.len(), tags.len());
    let mut taken = Vec::new();
    let mut kept = (Vec::with_capacity(items.len()), Vec::new());
    for (item, tag) in core::mem::take(items)
        .into_iter()
        .zip(core::mem::take(tags))
    {
        if pick(&item) {
            taken.push((item, tag));
        } else {
            kept.0.push(item);
            kept.1.push(tag);
        }
    }
    (*items, *tags) = kept;
    taken
}

impl Compiler {
    /// C11 6.2.8 placement alignment of an object with static storage
    /// duration, `bytes` long, of `ty` (the element type of an `array`):
    /// the alignment the declaration settled on, else the type's own. The
    /// x86-64 psABI 3.1.2 aligns an array variable of 16 bytes or more on
    /// 16. `decl_align` already carries any lowering a variable-level
    /// `aligned(N)` applied, so the type's alignment does not override it.
    pub(super) fn data_placement_align(
        &self,
        ty: i64,
        decl_align: usize,
        bytes: i64,
        array: bool,
    ) -> usize {
        let own = if decl_align > 0 {
            decl_align
        } else {
            self.align_of_type(ty)
        };
        let abi = if array && bytes >= 16 && self.target.is_x86_64() {
            16
        } else {
            1
        };
        own.max(abi).max(1)
    }

    /// Reserve `bytes` zeroed bytes in `store`, first padding it so the
    /// object starts on an `align`-byte boundary. Returns the offset of its
    /// first byte. Callers pass [`Self::data_placement_align`] for an
    /// object's own storage, or the transfer width for a template a later
    /// block copy reads.
    pub(super) fn reserve_data_bytes(
        &mut self,
        store: DataStore,
        align: usize,
        bytes: usize,
    ) -> i64 {
        match store {
            DataStore::Static => {
                if align > 8 {
                    self.data_align = self.data_align.max(align);
                }
                if align > 1 {
                    self.align_data_to(align);
                }
                let off = self.data.len();
                self.data.resize(off + bytes, 0);
                off as i64
            }
            DataStore::ThreadLocal => {
                self.tls_align = self.tls_align.max(align);
                let off = self.tls_data.len().next_multiple_of(align.max(1));
                self.tls_data.resize(off + bytes, 0);
                off as i64
            }
        }
    }

    /// Refuse a definition whose `bytes` of static storage would take the
    /// unit's past [`super::CompileOptions::static_storage_limit`]; checked
    /// before the storage is reserved.
    pub(super) fn check_static_storage(&self, bytes: i64) -> Result<(), C5Error> {
        let Some(limit) = self.static_storage_limit else {
            return Ok(());
        };
        let used =
            self.data.len() + self.tls_data.len() + self.zero_region.len + self.tls_zero_region.len;
        if used.saturating_add(bytes.max(0) as usize) > limit {
            let msg = format!("the unit's static storage would pass its limit of {limit} bytes");
            return Err(self.compile_err(Code::LIMIT, msg));
        }
        Ok(())
    }

    /// Whether the static object `idx` being declared, of type `ty`, takes
    /// the zero region: no initializer follows or came with an earlier
    /// declaration (C17 6.9.2p1), and neither `const` (read-only pages hold
    /// its bytes) nor a named section (which carves its bytes from `.data`)
    /// keeps it in the image.
    pub(super) fn takes_zero_region(&self, idx: usize, ty: i64) -> bool {
        self.lex.tk != Token::Assign
            && !self.symbols[idx].has_initializer
            && !self.declared_object_is_const(ty)
            && self.symbols[idx].section_name.is_none()
    }

    /// Reserve `bytes` of static storage no initializer names, on `align`,
    /// in the zero region: its bytes stay out of `.data`, which the unit's
    /// image places them past.
    pub(super) fn reserve_zero_bytes(&mut self, align: usize, bytes: usize) -> i64 {
        // Each object is at most `MAX_OBJECT_BYTES`; a region of 2^15 of
        // them is past what an image holds, and its offsets stay in `i64`.
        if self.zero_region.len > (crate::badc_codegen::types::MAX_OBJECT_BYTES as usize) << 15 {
            self.size_past.set(true);
            return crate::badc_codegen::layout::ZERO_REGION_BASE;
        }
        self.zero_region.reserve(align, bytes)
    }

    /// Reserve `bytes` zeroed bytes in `.data` for a template a block copy
    /// reads into a frame slot. The copy transfers in units up to 8 bytes,
    /// so the template starts on the same boundary.
    pub(super) fn stage_template_bytes(&mut self, bytes: usize) -> usize {
        self.reserve_data_bytes(DataStore::Static, 8, bytes) as usize
    }

    /// Reserve `bytes` zeroed bytes in `.data` for an unnamed object of
    /// `ty` -- a compound literal (C99 6.5.2.5p5) -- on the type's boundary.
    pub(super) fn reserve_literal_bytes(&mut self, ty: i64, bytes: usize) -> i64 {
        let align = self.align_of_type(ty).max(1);
        self.note_static_align(align, self.lex.line);
        self.reserve_data_bytes(DataStore::Static, align, bytes)
    }

    /// Move the image an initializer staged in `.data` for the
    /// `_Thread_local` object `id_idx` into fresh thread-local storage on
    /// `align`. C11 6.7.9 gives an object with thread storage duration the
    /// initializers of one with static duration, and the initializer walk
    /// writes `.data`; the object's reservation there is its staging area.
    pub(super) fn move_to_thread_local_storage(
        &mut self,
        id_idx: usize,
        align: usize,
    ) -> Result<(), C5Error> {
        let stage = self.symbols[id_idx].val as usize;
        let bytes = self.symbols[id_idx].reserved_data_bytes as usize;
        let tls_off = self.reserve_data_bytes(DataStore::ThreadLocal, align, bytes);
        self.move_staged_image(stage, bytes, tls_off as usize)?;
        self.symbols[id_idx].val = tls_off;
        Ok(())
    }

    /// Move `bytes` staged at `.data` offset `stage` into the thread-local
    /// template at `tls_off`, with the relocations recorded inside them,
    /// and clear the staging area, which goes back when nothing follows it.
    pub(super) fn move_staged_image(
        &mut self,
        stage: usize,
        bytes: usize,
        tls_off: usize,
    ) -> Result<(), C5Error> {
        let span = stage as u64..(stage + bytes) as u64;
        if self
            .pending_label_relocs
            .iter()
            .any(|r| span.contains(&r.data_offset))
        {
            return Err(self.compile_err(
                Code::UNSUPPORTED,
                "a label address in a `_Thread_local` initializer is not supported",
            ));
        }
        self.tls_data[tls_off..tls_off + bytes].copy_from_slice(&self.data[stage..stage + bytes]);
        let to_tls = |off: u64| off - span.start + tls_off as u64;
        let staged = |r: &crate::badc_codegen::program::DataReloc| span.contains(&r.data_offset);
        let (moved, kept) = core::mem::take(&mut self.data_relocs)
            .into_iter()
            .partition(staged);
        self.data_relocs = kept;
        for mut r in moved {
            r.data_offset = to_tls(r.data_offset);
            self.tls_data_relocs.push(r);
        }
        let staged = |r: &crate::badc_codegen::program::CodeReloc| span.contains(&r.data_offset);
        for (mut r, sym) in take_where(&mut self.code_relocs, &mut self.code_reloc_sym_idx, staged)
        {
            r.data_offset = to_tls(r.data_offset);
            self.tls_code_relocs.push(r);
            self.tls_code_reloc_sym_idx.push(sym);
        }
        let (moved, kept) = core::mem::take(&mut self.extern_data_relocs)
            .into_iter()
            .partition::<Vec<_>, _>(|r| span.contains(&r.data_offset));
        self.extern_data_relocs = kept;
        for mut r in moved {
            r.data_offset = to_tls(r.data_offset);
            self.tls_extern_data_relocs.push(r);
        }
        self.forget_init_relocs_in(stage, stage + bytes);
        self.tls_init_size = self.tls_init_size.max(tls_off + bytes);
        self.data[stage..stage + bytes].fill(0);
        if self.data.len() == stage + bytes {
            self.truncate_data(stage);
        }
        Ok(())
    }

    /// Reserve `bytes` of thread-local storage no initializer names, on
    /// `align`, in the thread-local zero region the template does not hold.
    pub(super) fn reserve_thread_local_zero_bytes(&mut self, align: usize, bytes: usize) -> i64 {
        self.tls_align = self.tls_align.max(align);
        self.tls_zero_region.reserve(align, bytes)
    }

    /// Move the thread-local zero region past the template, on the block
    /// alignment, and name its size: the symbols and the identifiers in
    /// the parsed functions take its objects' final offsets.
    pub(super) fn place_thread_local_zero_region(&mut self) -> usize {
        let region = core::mem::take(&mut self.tls_zero_region);
        if region.len == 0 {
            return 0;
        }
        let len = self.tls_data.len();
        let align = crate::badc_codegen::layout::tls_image_align(self.tls_align).max(region.align);
        let base = len.next_multiple_of(align) as i64;
        let place = |v: &mut i64| {
            if crate::badc_codegen::layout::in_zero_region(*v) {
                *v = *v - crate::badc_codegen::layout::ZERO_REGION_BASE + base;
            }
        };
        for s in &mut self.symbols {
            if s.is_thread_local {
                place(&mut s.val);
            }
        }
        for f in &mut self.finished_functions {
            f.ast.remap_tls_offsets(&mut |v| place(v));
        }
        base as usize + region.len - len
    }

    /// Order the thread-local template: the objects whose bytes or
    /// relocations initialize them first, as `.tdata`, then the all-zero
    /// ones, which join the `.tbss` zero fill whatever their declaration
    /// order or initializer. An object's extent runs to the next object's
    /// start and moves to the placement alignment it was reserved on.
    /// `.tdata` holds the whole extent of each initialized object, as the
    /// link places every unit's `.tdata` ahead of every `.tbss`, and ends
    /// on the block alignment, where the relocatable writer and the reader
    /// both start `.tbss`. Every template byte is reserved for an object,
    /// the first at 0, so none precedes the first object.
    pub(super) fn lay_out_thread_locals(&mut self) {
        let len = self.tls_data.len();
        // Each object's start and the alignment it was reserved on.
        let mut objects: alloc::collections::BTreeMap<usize, usize> = Default::default();
        for s in &self.symbols {
            if s.class == Token::Glo as i64 && s.is_thread_local && s.defined_here {
                let want = (s.data_align.max(0) as usize).max(self.align_of_type(s.type_));
                let array = s.array_size > 0;
                let align = self.data_placement_align(s.type_, want, s.reserved_data_bytes, array);
                let at = objects.entry(s.val as usize).or_insert(1);
                *at = (*at).max(align);
            }
        }
        objects.retain(|&v, _| v <= len);
        let starts: Vec<(usize, usize)> = objects.into_iter().collect();
        let Some(&(first, _)) = starts.first() else {
            debug_assert_eq!(
                self.tls_init_size, 0,
                "initialized thread-local bytes, no object"
            );
            return;
        };
        let mut patched = alloc::vec![false; len];
        let slots = (self.tls_data_relocs.iter().map(|r| r.data_offset))
            .chain(self.tls_code_relocs.iter().map(|r| r.data_offset))
            .chain(self.tls_extern_data_relocs.iter().map(|r| r.data_offset));
        let pw = self.target.ptr_width_bytes();
        for at in slots {
            for b in patched.iter_mut().skip(at as usize).take(pw) {
                *b = true;
            }
        }
        let data = &self.tls_data;
        let significant = |i: usize| data[i] != 0 || patched[i];
        debug_assert!(
            !(0..first).any(significant),
            "an initialized thread-local byte ahead of the first object"
        );
        let align = crate::badc_codegen::layout::tls_image_align(self.tls_align);
        // (old start, old end, new start), initialized objects first.
        let mut moves: Vec<(usize, usize, usize)> = Vec::with_capacity(starts.len());
        let mut image: Vec<u8> = Vec::with_capacity(len);
        let mut init_end = 0usize;
        for initialized in [true, false] {
            if !initialized {
                init_end = init_end.next_multiple_of(align);
                image.resize(image.len().max(init_end), 0);
            }
            for (k, &(old, object_align)) in starts.iter().enumerate() {
                let end = starts.get(k + 1).map_or(len, |s| s.0);
                let last = (old..end).rev().find(|&i| significant(i));
                if last.is_some() != initialized {
                    continue;
                }
                let new = image.len().next_multiple_of(object_align.max(1));
                image.resize(new, 0);
                image.extend_from_slice(&data[old..end]);
                if initialized {
                    init_end = new + end - old;
                }
                moves.push((old, end, new));
            }
        }
        let remap = |off: u64| {
            let off = off as usize;
            let owner = moves.iter().find(|m| off >= m.0 && off < m.1.max(m.0 + 1));
            owner.map_or(off, |m| m.2 + off - m.0) as u64
        };
        for s in &mut self.symbols {
            if s.class == Token::Glo as i64 && s.is_thread_local && s.defined_here {
                s.val = remap(s.val as u64) as i64;
            }
        }
        for r in &mut self.tls_data_relocs {
            r.data_offset = remap(r.data_offset);
        }
        for r in &mut self.tls_code_relocs {
            r.data_offset = remap(r.data_offset);
        }
        for r in &mut self.tls_extern_data_relocs {
            r.data_offset = remap(r.data_offset);
        }
        for f in &mut self.finished_functions {
            f.ast
                .remap_tls_offsets(&mut |v| *v = remap(*v as u64) as i64);
        }
        self.tls_init_size = init_end.min(image.len());
        self.tls_data = image;
    }

    /// Push the relocation entry that an initializer element needs
    /// at byte offset `here` within `self.data`.
    ///   * `None`        -- plain integer constant, no entry.
    ///   * `Data`        -- data-segment offset, push a DataReloc
    ///                      so the per-format writer can patch the
    ///                      slot to the runtime address.
    ///   * `Code(sym)`   -- function ent_pc, push a CodeReloc
    ///                      and stash the symbol index for the
    ///                      post-body fixup pass.
    ///   * `Label(id)`   -- `&&label`, stage a pending label reloc the
    ///                      function's walk resolves to a basic block.
    /// Whether an object of type `ty` holds an address constant: a
    /// pointer, or an integer as wide as one, the `(intptr_t)&x` form. A
    /// narrower integer would need a truncating relocation, and a floating
    /// object takes no address (C99 6.5.4p4).
    pub(super) fn holds_address(&self, ty: i64) -> bool {
        let floating = crate::badc_codegen::types::is_floating_scalar(ty)
            || crate::badc_codegen::types::is_long_double_ty(ty);
        is_pointer_ty(ty)
            || (!floating
                && !is_bool_ty(ty)
                && self.size_of_type(ty) >= self.size_of_type(add_ptr_level(Ty::Char as i64)))
    }

    /// The relocation an initializer value takes in an object of type
    /// `ty`: its own where the object holds an address, none for `_Bool`,
    /// to which an address converts as 1 (C99 6.3.1.2), and an error
    /// otherwise.
    pub(super) fn init_reloc_for(
        &self,
        reloc: InitElemReloc,
        ty: i64,
    ) -> Result<InitElemReloc, C5Error> {
        if matches!(reloc, InitElemReloc::None | InitElemReloc::FloatBits) || self.holds_address(ty)
        {
            return Ok(reloc);
        }
        if is_bool_ty(ty) {
            return Ok(InitElemReloc::None);
        }
        Err(self.compile_err(
            Code::CONSTANT_EXPRESSION,
            format!(
                "an address constant does not fit an object of type `{}`",
                crate::badc_codegen::types::format_type(ty, &self.structs)
            ),
        ))
    }

    fn push_init_reloc(
        &mut self,
        here: usize,
        value: i64,
        reloc: InitElemReloc,
    ) -> Result<(), C5Error> {
        match reloc {
            InitElemReloc::None | InitElemReloc::FloatBits => {}
            InitElemReloc::Data(src_sym) => {
                if let Some(sym_idx) = src_sym {
                    self.reject_load_time_addr_const(sym_idx)?;
                }
                // A block-scope static's address anchors to its emission
                // record (see `emit_addr_reloc`).
                let src_sym =
                    src_sym.map(|i| self.symbols[i].entity_record.map_or(i, |r| r as usize));
                self.note_init_reloc(here);
                // A target defined in another unit (`extern T x;` with no
                // definition here) resolves by name at link time, not
                // against this unit's `.data`. The scalar `T *p = &x;`
                // path routes through `extern_data_relocs`; a `&x` inside
                // a brace-list / struct initializer reaches here and must
                // do the same, otherwise the reloc lands on the extern's
                // permissive local fallback slot instead of the defining
                // unit's object.
                if let Some(sym_idx) = src_sym
                    && self.names_extern_object(sym_idx)
                {
                    let name: alloc::string::String = self.symbols[sym_idx].link_name().into();
                    let addend = value - self.symbols[sym_idx].val;
                    self.symbols[sym_idx].binding.was_referenced = true;
                    self.extern_data_relocs
                        .push(crate::badc_codegen::program::ExternDataReloc {
                            data_offset: here as u64,
                            symbol_name: name,
                            addend,
                        });
                    return Ok(());
                }
                let anchor = match src_sym {
                    Some(sym_idx) => self.symbols[sym_idx].val,
                    None => value,
                };
                self.data_relocs
                    .push(crate::badc_codegen::program::DataReloc {
                        data_offset: here as u64,
                        target_offset: value as u64,
                        target_anchor: anchor as u64,
                        target_sym: src_sym.map(|i| i as u32),
                    });
            }
            InitElemReloc::Code(sym_idx) => {
                self.note_init_reloc(here);
                self.push_code_reloc(false, here as u64, sym_idx, value);
            }
            InitElemReloc::Label(label) => {
                self.note_init_reloc(here);
                self.pending_label_relocs.push(PendingLabelReloc {
                    data_offset: here as u64,
                    label,
                });
            }
        }
        Ok(())
    }

    /// Record that a relocation now covers the data slot at `off`.
    pub(super) fn note_init_reloc(&mut self, off: usize) {
        self.init_reloc_slots.insert(off as u64);
    }

    /// True when a recorded initializer relocation lies in `[lo, hi)`.
    fn init_reloc_in(&self, lo: usize, hi: usize) -> bool {
        self.init_reloc_slots
            .range(lo as u64..hi as u64)
            .next()
            .is_some()
    }

    /// Relocation records staged so far: what a walk over all of them examines.
    pub(super) fn init_reloc_records(&self) -> usize {
        self.code_relocs.len()
            + self.data_relocs.len()
            + self.extern_data_relocs.len()
            + self.pending_label_relocs.len()
    }

    /// Release the slots in `[lo, hi)`.
    fn forget_init_relocs_in(&mut self, lo: usize, hi: usize) {
        let doomed: alloc::vec::Vec<u64> = self
            .init_reloc_slots
            .range(lo as u64..hi as u64)
            .copied()
            .collect();
        for off in doomed {
            self.init_reloc_slots.remove(&off);
        }
    }

    /// Drop any initializer relocation already recorded in the byte range
    /// `[lo, hi)`. A later designator for the same subobject (`[N].p = q`
    /// after a range fill already wrote `[N].p`) overwrites the bytes; the
    /// stale relocation must go too, or both apply and corrupt the slot.
    fn clear_init_relocs_in(&mut self, lo: usize, hi: usize) {
        note_init_bookkeeping(self.init_reloc_records(), 0, 0);
        self.forget_init_relocs_in(lo, hi);
        let (lo, hi) = (lo as u64, hi as u64);
        let hit = |off: u64| off >= lo && off < hi;
        if self.code_relocs.iter().any(|r| hit(r.data_offset)) {
            let keep: alloc::vec::Vec<bool> = self
                .code_relocs
                .iter()
                .map(|r| !hit(r.data_offset))
                .collect();
            let mut it = keep.iter();
            self.code_relocs.retain(|_| *it.next().unwrap());
            let mut it = keep.iter();
            self.code_reloc_sym_idx.retain(|_| *it.next().unwrap());
        }
        self.data_relocs.retain(|r| !hit(r.data_offset));
        if self.extern_data_relocs.iter().any(|r| hit(r.data_offset)) {
            self.extern_data_relocs.retain(|r| !hit(r.data_offset));
        }
        if self.pending_label_relocs.iter().any(|r| hit(r.data_offset)) {
            self.pending_label_relocs.retain(|r| !hit(r.data_offset));
        }
    }

    /// C99 6.4.2.2 predefined identifier `__func__` (with the GNU C
    /// `__FUNCTION__` / `__PRETTY_FUNCTION__` aliases), valid only inside a
    /// function body. The cursor must be on the identifier token.
    pub(super) fn is_func_name_ident(&self) -> bool {
        self.lex.tk == Token::Id
            && !self.current_function_name.is_empty()
            && matches!(
                self.symbols[self.lex.curr_id_idx].name.as_str(),
                "__func__" | "__FUNCTION__" | "__PRETTY_FUNCTION__"
            )
    }

    /// Materialize the enclosing function's name as the bytes of an implicit
    /// `static const char[]` (C99 6.4.2.2) in the data segment and return the
    /// offset of the first byte. The caller advances past the identifier,
    /// which must be the one `is_func_name_ident` accepted.
    ///
    /// C99 6.4.2.2 declares one object per function, so a second reference to
    /// the same spelling in the same function reuses the storage rather than
    /// staging a copy: `__func__ == __func__` compares equal.
    pub(super) fn intern_func_name(&mut self) -> i64 {
        let spelling = self.symbols[self.lex.curr_id_idx].name.clone();
        let func = self.current_function_name.clone();
        if let Some(&(_, _, off)) = self
            .func_name_objects
            .iter()
            .find(|(f, s, _)| *f == func && *s == spelling)
        {
            return off;
        }
        let offset = self.data.len() as i64;
        self.data.extend_from_slice(func.as_bytes());
        self.data.push(0);
        self.data_object_starts.push(offset);
        // A `static const char[]` (C99 6.4.2.2): its image is its value.
        self.const_data_ranges
            .push((offset, self.data.len() as i64));
        self.intern_func_name_symbol(offset, &spelling, func.len() as i64 + 1);
        self.func_name_objects.push((func, spelling, offset));
        offset
    }

    /// [`Self::intern_func_name`] with the storage's symbol, which roots
    /// its address as an address constant (C99 6.6p9), and its size.
    pub(super) fn intern_func_name_object(&mut self) -> (i64, usize, i64) {
        let off = self.intern_func_name();
        let at = self.staged_literal_syms.partition_point(|&(v, _)| v < off);
        let sym = self.staged_literal_syms[at].1;
        (off, sym, self.symbols[sym].data_byte_size)
    }

    /// The type `__func__` decays to: a pointer to `const char`.
    pub(super) fn func_name_ptr_ty(&self) -> i64 {
        let c = crate::badc_codegen::types::plain_char_ty(self.lex.char_signed);
        self.ptr_level(crate::badc_codegen::types::apply_qual_bits(
            c,
            crate::badc_codegen::types::CONST_BIT,
        ))
    }

    /// Internal-linkage symbol naming the `__func__` storage at `off`, as
    /// `<spelling>.<n>`. Registered against its storage like a compound
    /// literal, so a rolled-back speculative parse retires it.
    fn intern_func_name_symbol(&mut self, off: i64, spelling: &str, bytes: i64) {
        let counter = self.next_func_name_id;
        self.next_func_name_id += 1;
        let sym_name = alloc::format!("{spelling}.{counter}");
        let new_idx = self.symbols.len();
        let hash = crate::c5::lexer::hash_name(sym_name.as_bytes());
        self.symbols.push(crate::badc_codegen::symbol::Symbol {
            name: sym_name,
            token: Token::Id as i64,
            class: Token::Glo as i64,
            type_: crate::badc_codegen::types::plain_char_ty(self.lex.char_signed),
            val: off,
            data_byte_size: bytes.max(0),
            array_size: bytes.max(0),
            linkage: crate::badc_codegen::symbol::Linkage::Internal,
            defined_here: true,
            has_initializer: true,
            artificial: true,
            ..Default::default()
        });
        self.symbol_index.record(hash);
        let at = self.staged_literal_syms.partition_point(|&(v, _)| v <= off);
        self.staged_literal_syms.insert(at, (off, new_idx));
    }

    /// The bit pattern an initializer element's `(value, reloc)` lands
    /// as for an element of `elem_ty`. A floating destination takes the
    /// pattern at the element's own width, so an integer constant
    /// converts (`static float a[] = { 1 }` is the bits of `1.0f`) and
    /// an f64 pattern narrows for a `float`. Non-floating element types
    /// and relocation-bearing values pass through. Callers write
    /// `size_of_type(elem_ty)` low bytes of the result.
    pub(super) fn to_storage_bits(&self, value: i128, reloc: InitElemReloc, elem_ty: i64) -> i128 {
        let stripped = strip_unsigned(elem_ty);
        if stripped != Ty::Float as i64 && stripped != Ty::Double as i64 {
            // C99 6.3.1.2: a scalar converted to `_Bool` is 0 when it
            // compares equal to 0 and 1 otherwise -- not its low bit,
            // and for a floating source not its truncation either
            // (`(_Bool)0.5` is 1). A relocation carries an object
            // address, which is never null.
            if is_bool_ty(elem_ty) && !is_pointer_ty(elem_ty) {
                let nonzero = match reloc {
                    InitElemReloc::FloatBits => !F128::from_bits(value as u128).is_zero(),
                    InitElemReloc::None => value != 0,
                    _ => true,
                };
                return i128::from(nonzero);
            }
            // A floating constant initializing an integer element
            // converts to the integer value (C99 6.3.1.4, truncation
            // toward zero); without this the raw IEEE-754 bit pattern
            // would land in the slot (e.g. `int a[] = {1.5}` -> 0).
            if matches!(reloc, InitElemReloc::FloatBits) {
                return super::const_expr::float_to_i128(F128::from_bits(value as u128));
            }
            return value;
        }
        // The value rounds once to the element's format (C99 6.3.1.4p2,
        // 6.3.1.5p1); the caller writes `size_of_type` bytes of its image.
        let fmt = super::const_expr::float_format(elem_ty, self.ld_format());
        let v = match reloc {
            InitElemReloc::FloatBits => F128::from_bits(value as u128),
            InitElemReloc::None => F128::from_i128(value, fmt),
            // A relocation lands in a pointer-typed slot; the type mix
            // is rejected upstream.
            _ => return value,
        };
        v.image(fmt) as i128
    }

    /// Write `n_bytes` little-endian bytes of `value` into
    /// `self.data` at byte offset `here`. Caller has already
    /// grown `self.data` to at least `here + n_bytes`.
    fn write_init_bytes(&mut self, here: usize, value: i128, n_bytes: usize) {
        // C99 6.7.8p19: a later initializer for a subobject overrides the
        // earlier one. The bytes are about to be replaced, so the relocation
        // an overridden initializer recorded for them is stale and goes too.
        if self.init_reloc_in(here, here + n_bytes) {
            self.clear_init_relocs_in(here, here + n_bytes);
        }
        // `value` carries at most 16 significant bytes; zero a wider
        // destination's tail rather than wrapping the shift count.
        for i in 0..n_bytes {
            self.data[here + i] = if i < 16 { (value >> (i * 8)) as u8 } else { 0 };
        }
    }

    /// The string literal that is the whole initializer of an array of
    /// `elem_ty` (C99 6.7.8p14, p15), bare, parenthesized or in braces:
    /// narrow for a character element, wide for another integer one of its
    /// width. Consumed with its closing tokens; else the cursor stays.
    pub(super) fn take_string_init(
        &mut self,
        elem_ty: i64,
    ) -> Result<Option<StagedStringLiteral>, C5Error> {
        let snap = self.mark_parse();
        let braced = self.accept('{')?;
        let mut parens = 0usize;
        while self.accept('(')? {
            parens += 1;
        }
        let (wide, lit_bytes) = (self.lex.str_is_wide, self.lex.str_elem_bytes);
        let of_kind = if wide {
            is_integer_scalar_ty(elem_ty)
        } else {
            strip_unsigned(elem_ty) == Ty::Char as i64
        };
        let mut span = None;
        let (line, pos) = (self.lex.line, self.lex.tok_start());
        if self.lex.tk == '"' && of_kind {
            let start = self.take_concat_string_literal()?;
            span = Some((start, self.data.len() - start));
            for _ in 0..parens {
                if !self.accept(')')? {
                    span = None;
                    break;
                }
            }
        }
        let whole = span.is_some()
            && if braced {
                if self.accept(',')? && self.lex.tk != '}' {
                    self.drop_excess_initializers("char array")?;
                }
                self.accept('}')?
            } else {
                self.at_initializer_end()
            };
        let Some((start, staged)) = span.filter(|_| whole) else {
            self.rewind_parse(snap.clone());
            return Ok(None);
        };
        let elem_bytes = if wide { self.size_of_type(elem_ty) } else { 1 };
        if wide && lit_bytes != elem_bytes {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "wide string initializer requires a wchar_t-width array element",
            ));
        }
        // The lexer appends a wide literal's terminator and leaves a
        // narrow one's to the parser; report the spelled length either way.
        let chars = (staged / elem_bytes).saturating_sub(usize::from(wide));
        Ok(Some(StagedStringLiteral {
            start,
            elem_bytes,
            chars,
            line,
            pos,
        }))
    }

    /// Report a string longer than the `bound` elements it initializes
    /// (C99 6.7.8p2); the fill drops the excess.
    pub(super) fn warn_string_overrun(&mut self, lit: &StagedStringLiteral, bound: usize) {
        if lit.overruns(bound) && self.warned_string_overruns.insert(lit.pos) {
            let text = format!(
                "initializer string is too long for an array of {bound} ({} dropped)",
                lit.chars - bound
            );
            let at = crate::badc_codegen::diag::Site {
                line: lit.line,
                offset: Some(lit.pos as u32),
            };
            self.warn_at(Code::EXCESS_INITIALIZERS, at, text);
        }
    }

    /// Report the elements of a braced initializer from the current one to the
    /// list's `}`, which provide values for no object of the `what` it
    /// initializes (C17 6.7.9p2), and drop them unevaluated; the cursor is
    /// left on the `}`.
    pub(super) fn drop_excess_initializers(&mut self, what: &str) -> Result<(), C5Error> {
        let text = format!("excess elements in {what} initializer");
        self.warn_at(Code::EXCESS_INITIALIZERS, self.site(), text);
        // A string literal's bytes join the data segment as it is lexed.
        let data = self.data.len();
        let mut depth = 0usize;
        loop {
            let tk = self.lex.tk;
            if tk == 0 {
                return Err(self.compile_err(Code::SYNTAX, "`}` expected in initializer"));
            } else if tk == '}' && depth == 0 {
                break;
            } else if tk == '{' || tk == '(' || tk == '[' {
                depth += 1;
            } else if tk == '}' || tk == ')' || tk == ']' {
                depth -= 1;
            }
            self.next()?;
        }
        self.truncate_data(data);
        Ok(())
    }

    /// The length a string initializer gives an unsized array of `elem_ty`.
    pub(super) fn string_init_len(&mut self, elem_ty: i64) -> Result<Option<i64>, C5Error> {
        let snap = self.mark_parse();
        let lit = self.take_string_init(elem_ty)?;
        self.rewind_parse(snap.clone());
        Ok(lit.map(|l| l.elem_count(None) as i64))
    }

    /// The element count of an array of unknown size whose initializer
    /// gave `elements`: whole outer elements of `inner_dims`, the last one
    /// zero-filled (C99 6.7.8p21, p22).
    pub(super) fn deferred_array_count(
        elements: &mut Vec<(i128, InitElemReloc)>,
        inner_dims: &[i64],
    ) -> i64 {
        let span = inner_dims.iter().product::<i64>().max(1) as usize;
        elements.resize(
            elements.len().div_ceil(span) * span,
            (0, InitElemReloc::None),
        );
        elements.len() as i64
    }

    /// The rows of an unsized array literal of non-aggregate elements
    /// (C99 6.7.8p22), `inner_dims` its bounds below the outermost, and
    /// whether an element needs a runtime store.
    pub(super) fn array_literal_rows(
        &mut self,
        elem_ty: i64,
        inner_dims: &[i64],
    ) -> Result<(i64, bool), C5Error> {
        if inner_dims.is_empty()
            && let Some(n) = self.string_init_len(elem_ty)?
        {
            return Ok((n, false));
        }
        let (scanned, runtime) = self.scan_array_init()?;
        let inner_span: i64 = inner_dims.iter().product::<i64>().max(1);
        // The scan count tallies leaves, not rows, so it is no floor for a
        // multi-dimensional literal.
        let fallback = if inner_span > 1 { 0 } else { scanned };
        let string_rows = self.string_rows(elem_ty, inner_dims);
        let rows = self.designated_array_count(fallback, inner_span, string_rows)?;
        Ok((rows, runtime))
    }

    /// The element type and length of an innermost row a string may fill.
    pub(super) fn string_rows(&self, elem_ty: i64, inner_dims: &[i64]) -> Option<(i64, i64)> {
        let len = *inner_dims.last()?;
        (len > 0).then_some((elem_ty, len))
    }

    /// Store `count` elements of `lit` at `base` in the data segment.
    fn write_string_init(
        &mut self,
        base: usize,
        lit: &StagedStringLiteral,
        count: usize,
        elem_ty: i64,
    ) -> Result<(), C5Error> {
        let w = lit.elem_bytes;
        for k in 0..count {
            let v = self.string_init_elem(lit, k) as i128;
            self.write_init_value(base + k * w, w, v, InitElemReloc::None, elem_ty)?;
        }
        Ok(())
    }

    /// Record a constant store of `count` elements of `lit` at local `base`.
    pub(super) fn push_string_init_stores(
        &mut self,
        base: i64,
        lit: &StagedStringLiteral,
        count: usize,
        elem_ty: i64,
    ) {
        for k in 0..count {
            let v = self.string_init_elem(lit, k);
            let value = self.ast_emit_int_lit(v, elem_ty);
            if k == 0 {
                let bytes = (lit.chars + 1) * lit.elem_bytes;
                self.zig_string_init(value, lit.start, bytes, elem_ty);
            }
            self.stage_runtime_store(super::super::ast::RuntimeInitElement {
                offset: base + (k * lit.elem_bytes) as i64,
                value: super::super::ast::RuntimeInitValue::Expr(value),
                ty: elem_ty,
                bitfield: None,
            });
        }
    }

    /// For a translation, a string literal that initializes a
    /// one-dimensional automatic array of `elem_ty`, braced or not, as the
    /// stores of its `count` elements, or all the literal holds for `None`:
    /// the count, or `None` with the cursor in place for another
    /// initializer.
    pub(super) fn zig_string_stores(
        &mut self,
        elem_ty: i64,
        count: Option<usize>,
    ) -> Result<Option<usize>, C5Error> {
        let Some(lit) = self.take_string_init(elem_ty)? else {
            return Ok(None);
        };
        let n = count.unwrap_or_else(|| lit.elem_count(None));
        self.warn_string_overrun(&lit, n);
        self.push_string_init_stores(0, &lit, n, elem_ty);
        Ok(Some(n))
    }

    fn member_excess_err(
        &self,
        struct_id: usize,
        field: &crate::badc_codegen::types::StructField,
    ) -> C5Error {
        let s = &self.structs[struct_id].name;
        let text = format!("too many initializers for `{s}.{}`", field.name);
        self.compile_err(Code::INVALID_INITIALIZER, text)
    }

    pub(super) fn row_excess_err(&self, written: usize, row: usize) -> C5Error {
        let text = format!("too many initializers for array row ({written} > {row})");
        self.compile_err(Code::INVALID_INITIALIZER, text)
    }

    /// Value of `lit`'s element `k`, little-endian at the literal's
    /// stride. Elements from the terminator on are zero: C99 6.7.8p14
    /// terminates the copy and 6.7.8p21 zero-fills a bounded
    /// destination past it, and both read as the same zero element.
    /// Bytes that were never staged read as zero too, so a destination
    /// longer than the literal cannot index past the data segment.
    fn string_init_elem(&self, lit: &StagedStringLiteral, k: usize) -> i64 {
        if k >= lit.chars {
            return 0;
        }
        let base = lit.start + k * lit.elem_bytes;
        let mut v: i64 = 0;
        if base + lit.elem_bytes <= self.data.len() {
            for b in 0..lit.elem_bytes {
                v |= (self.data[base + b] as i64) << (b * 8);
            }
        }
        v
    }

    /// [`Self::list_separator`] after an initializer. A brace-elided list
    /// (`elided`) ends once `complete`, and before a designator, which
    /// names a subobject of the braced list's object; it leaves the `,` to
    /// the enclosing list (C99 6.7.8p17, p20).
    pub(super) fn initializer_separator(
        &mut self,
        elided: bool,
        complete: bool,
    ) -> Result<bool, C5Error> {
        if elided
            && (complete
                || self.lex.tk == ',' && self.lex.peek_initializer_entry() == InitEntry::Designator)
        {
            return Ok(false);
        }
        self.list_separator('}', "initializer")
    }

    /// Consume the `,` before a positional entry of the current list;
    /// false at its `}` or before a designator.
    fn take_positional_entry(&mut self) -> Result<bool, C5Error> {
        if self.lex.tk != ',' || self.lex.peek_initializer_entry() != InitEntry::Value {
            return Ok(false);
        }
        self.next()?;
        Ok(true)
    }

    /// C99 6.7.8p17: after a designated initializer, initialization goes
    /// on in order from the subobject after the designated one, through
    /// each object the designator list descended into, innermost first
    /// and with its braces elided (p20).
    fn resume_after_designation(
        &mut self,
        struct_id: usize,
        steps: &[DesignatorStep],
        target: InitTarget,
    ) -> Result<(), C5Error> {
        for step in steps.iter().rev() {
            match step {
                &DesignatorStep::Member { sid, idx, base } => {
                    let start = self.positional_next(sid, idx);
                    if start < self.structs[sid].fields.len() && self.take_positional_entry()? {
                        self.fill_struct_fields_from(sid, target.rebased(base), false, start)?;
                    }
                }
                DesignatorStep::Element { array, index, base } => {
                    let (elem, count, step_bytes) = self.array_member_element(array);
                    for j in index + 1..count {
                        if !self.take_positional_entry()? {
                            break;
                        }
                        let at = (base + j * step_bytes) as usize;
                        self.fill_member_value_t(struct_id, &elem, target, at, false)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The field record of an element of array member `arr` (one rank
    /// dropped; a scalar leaf for the last rank), its element count and
    /// the bytes between its elements.
    fn array_member_element(
        &self,
        arr: &crate::badc_codegen::types::StructField,
    ) -> (crate::badc_codegen::types::StructField, i64, i64) {
        let dims: Vec<i64> = if arr.array_dims.len() >= 2 {
            arr.array_dims.clone()
        } else {
            alloc::vec![arr.array_size]
        };
        let inner: i64 = dims[1..].iter().product::<i64>().max(1);
        let mut elem = arr.clone();
        elem.array_size = if dims.len() >= 2 { inner } else { 0 };
        elem.inner_array_size = if dims.len() >= 3 { dims[2] } else { 0 };
        elem.array_dims = if dims.len() >= 3 {
            dims[1..].to_vec()
        } else {
            Vec::new()
        };
        let step = inner * self.size_of_type(arr.ty) as i64;
        (elem, dims[0], step)
    }

    /// Consume `depth` closing parentheses after a parenthesized string
    /// literal initializer (`char x[] = ("abc")`).
    fn expect_close_parens(&mut self, depth: usize) -> Result<(), C5Error> {
        for _ in 0..depth {
            if self.lex.tk != ')' {
                return Err(self.compile_err(
                    Code::SYNTAX,
                    "`)` expected to close a parenthesized string initializer",
                ));
            }
            self.next()?;
        }
        Ok(())
    }

    /// Collect an array initializer into a flat per-element list of
    /// values and relocation kinds. The accepted forms are a string
    /// literal, valid for a target whose element type matches it, and a
    /// brace list; a string literal inside a brace list contributes its
    /// data-segment offset and the relocation for it.
    /// `elem_fn` is the function type an element leads to, if any.
    pub(super) fn collect_array_initializer(
        &mut self,
        elem_ty: i64,
        elem_fn: Option<(crate::badc_codegen::symbol::FnType, i64)>,
    ) -> Result<Vec<(i128, InitElemReloc)>, C5Error> {
        let outer = core::mem::replace(&mut self.array_elem_fn, elem_fn);
        let r = self.with_nesting("initializer", |c| {
            c.collect_array_initializer_inner(elem_ty)
        });
        self.array_elem_fn = outer;
        r
    }

    /// Consume `[` and one array designator's index, plus the GNU
    /// `... index` range when it follows (C99 6.7.8p6). The cursor must be
    /// on the `[` and is left on the `]`, which
    /// [`Self::expect_designator_close`] consumes once the level has
    /// applied whatever further check it makes.
    pub(super) fn take_designator_subscript(
        &mut self,
        rule: DesignatorRule,
    ) -> Result<DesignatorSubscript, C5Error> {
        self.next()?; // consume `[`
        let lo = self.parse_constant_int_folding_const_objects()?;
        if matches!(rule, DesignatorRule::Ordered) && lo < 0 {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                format!("array designator index must be non-negative (got {lo})"),
            ));
        }
        let mut hi = lo;
        let ranged = self.lex.tk == Token::Ellipsis && !matches!(rule, DesignatorRule::SingleIndex);
        if ranged {
            self.next()?;
            hi = self.parse_constant_int_folding_const_objects()?;
            if matches!(rule, DesignatorRule::Ordered) && hi < lo {
                return Err(self.compile_err(
                    Code::INVALID_INITIALIZER,
                    format!("array range designator high {hi} below low {lo}"),
                ));
            }
        }
        if let DesignatorRule::Extent(extent) = rule {
            self.check_designator_extent(lo, hi, extent)?;
        }
        Ok(DesignatorSubscript { lo, hi, ranged })
    }

    /// C99 6.7.8p6: an array designator's index, and every index a GNU
    /// `[lo ... hi]` range covers, names an element of the array being
    /// initialized. Levels that learn the extent only after the subscript
    /// is parsed call this once they have it.
    pub(super) fn check_designator_extent(
        &self,
        lo: i64,
        hi: i64,
        extent: i64,
    ) -> Result<(), C5Error> {
        if lo < 0 || hi < lo || hi >= extent {
            let index = if hi == lo {
                format!("{lo}")
            } else {
                format!("{lo}..{hi}")
            };
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                format!("array designator index {index} out of bounds [0, {extent})"),
            ));
        }
        Ok(())
    }

    /// Consume the `]` closing an array designator's subscript.
    pub(super) fn expect_designator_close(&mut self) -> Result<(), C5Error> {
        if self.lex.tk != ']' {
            return Err(self.compile_err(Code::SYNTAX, "`]` expected after array designator index"));
        }
        self.next()?;
        Ok(())
    }

    /// Consume the `=` introducing the value of an array designator whose
    /// list ends at the subscript (C99 6.7.8p6).
    pub(super) fn expect_designator_assign(&mut self) -> Result<(), C5Error> {
        if self.lex.tk != Token::Assign {
            return Err(self.compile_err(Code::SYNTAX, "`=` expected after array designator"));
        }
        self.next()?;
        Ok(())
    }

    /// Consume a chained array designator `[a][b]...` at a brace level
    /// whose dimensions below are `inner_dims` (C99 6.7.8p6; the GNU
    /// `[lo ... hi]` range only on the last subscript). Subscript `d`
    /// scales by the product of `inner_dims[d..]`; at most
    /// `inner_dims.len() + 1` subscripts index dimensions, a further
    /// `[` / `.` step belongs to the element and is left unconsumed
    /// with `element_chain` set. The trailing `=` is consumed
    /// otherwise. `None` when the entry carries no designator. Each
    /// subscript is held to its dimension, the first to `outer` where that
    /// is known (above 0).
    pub(super) fn take_chained_array_designator(
        &mut self,
        inner_dims: &[i64],
        outer: i64,
    ) -> Result<Option<ArrayDesignator>, C5Error> {
        if self.lex.tk != Token::Brak {
            return Ok(None);
        }
        let mut base: i64 = 0;
        let mut range_end: i64 = 0;
        let mut depth: usize = 0;
        loop {
            let sub = self.take_designator_subscript(DesignatorRule::Ordered)?;
            let extent = match depth {
                0 => outer,
                d => inner_dims[d - 1],
            };
            if extent > 0 {
                self.check_designator_extent(sub.lo, sub.hi, extent)?;
            }
            let scale: i64 = inner_dims.iter().skip(depth).product::<i64>().max(1);
            self.expect_designator_close()?;
            base += sub.lo * scale;
            if sub.hi > sub.lo {
                range_end = base + (sub.hi - sub.lo) * scale + scale;
            }
            depth += 1;
            if self.lex.tk == Token::Brak && depth <= inner_dims.len() {
                if range_end > 0 {
                    return Err(self.compile_err(
                        Code::INVALID_INITIALIZER,
                        "range designator must be the last subscript",
                    ));
                }
                continue;
            }
            break;
        }
        let desig = ArrayDesignator {
            base,
            range_end,
            depth: depth - 1,
            element_chain: self.lex.tk == Token::Brak || self.lex.tk == Token::Dot,
        };
        if !desig.element_chain {
            if self.lex.tk != Token::Assign {
                return Err(self.compile_err(Code::SYNTAX, "`=` expected after `[N]` designator"));
            }
            self.next()?;
        }
        Ok(Some(desig))
    }

    /// The head of an array initializer: a string literal, optionally
    /// brace-wrapped (C99 6.7.8p14) or parenthesized, or the `{` of a brace
    /// list -- stripping a compound literal's cast and reporting how many
    /// grouping parens stay open around it.
    fn take_array_initializer_head(
        &mut self,
        elem_ty: i64,
        inner_dims: &[i64],
        target_size: i64,
    ) -> Result<ArrayInitHead, C5Error> {
        // C99 6.7.8p14: `target_size` bounds the copy, else the string sizes it.
        if inner_dims.is_empty()
            && let Some(lit) = self.take_string_init(elem_ty)?
        {
            let target = (target_size > 0).then_some(target_size as usize);
            let mut count = lit.elem_count(target);
            if let Some(t) = target {
                self.warn_string_overrun(&lit, t);
                count = count.min(t);
            }
            let elems: Vec<(i128, InitElemReloc)> = (0..count)
                .map(|k| (self.string_init_elem(&lit, k) as i128, InitElemReloc::None))
                .collect();
            return Ok(ArrayInitHead::String(elems));
        }
        // GCC "Compound Literals": an array initialized by a compound
        // literal of array type takes the literal's brace list, for static
        // and automatic storage alike (`static u8 m[6] = (u8[6]){ ... }`,
        // the shape a macro produces). Strip the cast so the list fills the
        // object in place; the grouping parens close after it.
        let mut paren_depth = 0usize;
        if self.lex.tk == '(' && self.skip_opt_compound_literal_cast()? {
            paren_depth += core::mem::take(&mut self.pending.compound_lit_close_parens) as usize;
        }
        Ok(ArrayInitHead::BraceList(paren_depth))
    }

    fn collect_array_initializer_inner(
        &mut self,
        elem_ty: i64,
    ) -> Result<Vec<(i128, InitElemReloc)>, C5Error> {
        // The dimensions below this level, set by a caller whose
        // declarator is `T xs[N][M]`: a nested `{ row }` shorter than M
        // zero-pads to the row width per C99 6.7.8p21, which keeps the
        // rows that follow on their stride. Read-and-clear, so a
        // recursive call into an inner brace does not inherit it.
        let inner_dims = core::mem::take(&mut self.pending.init_inner_dims);
        let target_size = core::mem::take(&mut self.pending.init_target_array_size);
        let paren_depth =
            match self.take_array_initializer_head(elem_ty, &inner_dims, target_size)? {
                ArrayInitHead::String(elems) => return Ok(elems),
                ArrayInitHead::BraceList(depth) => depth,
            };
        if self.lex.tk != '{' {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "array initializer must be a string literal or `{ ... }`",
            ));
        }
        self.next()?;
        let mut elements: Vec<(i128, InitElemReloc)> = Vec::new();
        // C99 6.7.8 designated initializers: a `[N] = ...` clause
        // sets the write position to N; subsequent positional
        // entries (and chained `[K] = ...` clauses) continue
        // from there. Track the cursor here so designated and
        // positional entries can interleave per 6.7.8p17.
        let mut cursor: usize = 0;
        // Set by a range designator `[a ... b] = value` to the
        // one-past-the-last scalar index the next value fills.
        let mut desig_range_end: Option<usize> = None;
        // Sub-array levels a chained designator descended (`[i][j] =` is
        // one below `[i] =`), so the value that follows spans that
        // level's row rather than this level's.
        let mut desig_depth: usize = 0;
        while self.lex.tk != '}' {
            // Array designator `[N] = ...`, optionally a range
            // `[a ... b] = ...`, and optionally chained for a
            // multi-dimensional array (`[i][j] = value`, C99 6.7.8p6).
            // A `.field` step names a member the scalar element does not
            // have.
            let mut entry_designated = false;
            let row: i64 = inner_dims.iter().product::<i64>().max(1);
            let outer = if target_size > 0 {
                target_size / row
            } else {
                0
            };
            if let Some(d) = self.take_chained_array_designator(&inner_dims, outer)? {
                if d.element_chain {
                    return Err(
                        self.compile_err(Code::SYNTAX, "`=` expected after `[N]` designator")
                    );
                }
                entry_designated = true;
                cursor = d.base as usize;
                desig_range_end = if d.range_end > 0 {
                    Some(d.range_end as usize)
                } else {
                    None
                };
                desig_depth = d.depth;
            }
            if !entry_designated && target_size > 0 && cursor >= target_size as usize {
                self.drop_excess_initializers("array")?;
                break;
            }
            // The level the entry that follows belongs to: one deeper per
            // extra chained subscript for a designated entry. C99 6.7.8p17
            // resumes a positional entry at the subobject after the one the
            // last designator named, so its level is the outermost one whose
            // row boundary the cursor sits on -- a whole-row span measured
            // from mid-row would advance the count past the object.
            let level = core::mem::replace(&mut desig_depth, 0);
            // A nested brace list is one sub-array. The element list is
            // flat, so the recursion concatenates the rows and pads each
            // to `child_span`, the scalar count its sub-array spans,
            // which keeps the rows that follow on their stride.
            if self.lex.tk == '{' {
                let before = cursor;
                let level = if entry_designated {
                    level
                } else {
                    (0..=inner_dims.len())
                        .find(|&k| {
                            let s: usize = inner_dims[k..].iter().map(|&d| d as usize).product();
                            s > 0 && before.is_multiple_of(s)
                        })
                        .unwrap_or(inner_dims.len())
                };
                let dims_below = inner_dims.get(level..).unwrap_or(&[]);
                let span: usize = dims_below.iter().map(|&d| d as usize).product();
                self.pending.init_inner_dims = if dims_below.is_empty() {
                    alloc::vec::Vec::new()
                } else {
                    dims_below[1..].to_vec()
                };
                self.pending.init_target_array_size = span as i64;
                let inner = self.collect_array_initializer(elem_ty, self.array_elem_fn.clone())?;
                let written = inner.len();
                if !dims_below.is_empty() && span > 0 && written > span {
                    return Err(self.row_excess_err(written, span));
                }
                // One sub-array copy spans its declared element count, or
                // its own length when the brace list is longer (no declared
                // inner dimension).
                let stride = span.max(written);
                // A range designator (`[a ... b] = { ... }`) replicates the
                // sub-array across every covered index; a plain designator or
                // positional entry writes it once (C99 6.7.8 with the GNU C
                // range extension over an array of aggregates). A short brace
                // list zero-pads to `stride` per C99 6.7.8p21.
                let reps = match desig_range_end.take() {
                    Some(end) if stride > 0 && end > before => (end - before).div_ceil(stride),
                    _ => 1,
                };
                let total = before + reps * stride;
                if elements.len() < total {
                    elements.resize(total, (0, InitElemReloc::None));
                }
                for r in 0..reps {
                    let dst = before + r * stride;
                    for (i, &entry) in inner.iter().enumerate() {
                        elements[dst + i] = entry;
                    }
                }
                cursor = total;
                self.list_separator('}', "initializer")?;
                continue;
            }
            // A string literal at a row boundary fills that innermost row of
            // a multi-dimensional array (C99 6.7.8p14): its elements, then a
            // terminator if the row has room, zero-padded to the row width.
            if let Some((_, row)) = self.string_rows(elem_ty, &inner_dims)
                && cursor.is_multiple_of(row as usize)
                && let Some(lit) = self.take_string_init(elem_ty)?
            {
                let row = row as usize;
                self.warn_string_overrun(&lit, row);
                let before = cursor;
                // A range designator (`[a ... b] = "..."`) replicates the row
                // across every covered index; a plain entry fills one row.
                let reps = match desig_range_end.take() {
                    Some(end) if row > 0 && end > before => (end - before).div_ceil(row),
                    _ => 1,
                };
                let total = before + reps * row;
                if elements.len() < total {
                    elements.resize(total, (0, InitElemReloc::None));
                }
                for r in 0..reps {
                    let dst = before + r * row;
                    for k in 0..row {
                        elements[dst + k] =
                            (self.string_init_elem(&lit, k) as i128, InitElemReloc::None);
                    }
                }
                // The string's bytes were appended to the data segment by
                // the lexer; they are copied into `elements` now, so drop
                // them to avoid an orphaned literal.
                self.truncate_data(lit.start);
                cursor = total;
                self.list_separator('}', "initializer")?;
                continue;
            }
            // One element takes the same leaf parser a struct member's
            // value does.
            let elem_fn = self.array_elem_fn.clone();
            let InitLeaf { value, reloc, .. } =
                self.parse_init_leaf_for_bits(elem_ty, 0, &elem_fn)?;
            // A range designator fills `[cursor, end)` with the value;
            // a plain entry fills the single slot at `cursor`.
            let end = desig_range_end.take().unwrap_or(cursor + 1);
            if elements.len() < end {
                elements.resize(end, (0i128, InitElemReloc::None));
            }
            elements[cursor..end].fill((value, reloc));
            cursor = end;
            self.list_separator('}', "initializer")?;
        }
        self.next()?; // consume `}`
        self.expect_close_parens(paren_depth)?;
        Ok(elements)
    }

    /// Pack array initializer elements into the data segment as a
    /// template a later block copy or direct write lays out at the
    /// target, returning `(start_addr, total_bytes)`. Element values are
    /// little-endian; an element holding an address records its
    /// relocation.
    pub(super) fn pack_initializer_into_data(
        &mut self,
        elem_ty: i64,
        elements: &[(i128, InitElemReloc)],
    ) -> Result<(usize, usize), C5Error> {
        let elem_size = self.size_of_type(elem_ty);
        let bytes = elements.len() * elem_size;
        let start_addr = self.stage_template_bytes(bytes);
        for (idx, &(v, reloc)) in elements.iter().enumerate() {
            let here = start_addr + idx * elem_size;
            self.write_init_value(here, elem_size, v, reloc, elem_ty)?;
        }
        Ok((start_addr, bytes))
    }

    /// Parse a static initializer leaf that is a constant address of a
    /// global object's sub-object: `&g.field`, `g.array_field`,
    /// `&arr[i].field`, or the parenthesised `(&buf[i])->field` form a
    /// `#define`d stream macro expands to. Returns `(byte offset into
    /// the global's data, owning Glo symbol index)` for a `Data`
    /// relocation, or `None` (with the lexer restored) when the leaf is
    /// not this shape. Consumed grammar:
    ///
    ///   addr   := ('&' | '(')* Glo postfix*
    ///   postfix := '[' const ']' | '.' field | '->' field | ')'
    ///
    /// The leading `&` / `(` and a balancing `)` are skipped; the byte
    /// offset accumulates the array-index strides and field offsets.
    pub(super) fn parse_const_address(&mut self) -> Result<Option<ConstAddress>, C5Error> {
        let snap = self.mark_parse();
        let snap_start = self.lex.tok_start();
        // Byte stride for a trailing `+ N` / `- N` (C99 6.6 address
        // constant `&object + integer`). A pointer cast before the `&`
        // (`(uint8_t*)&g + offsetof(...)`) sets the stride to its
        // pointee size; without a cast the symbol's element size is
        // used. `None` until a cast or the base symbol resolves it.
        let mut cast_stride: Option<i64> = None;
        // The type of the whole address: the outermost cast's, if any.
        let mut cast_type: Option<i64> = None;
        // Count of leading grouping `(` that must be balanced by trailing
        // `)`. Only that many `)` are consumed at the end, so a `)` that
        // belongs to an enclosing construct (a conditional arm's closing
        // paren) is left for the caller rather than greedily eaten.
        let mut group_depth: i64 = 0;
        // Skip the `&` and any leading grouping parentheses. A `(` that
        // opens a cast (`(T*)&g`) is skipped whole -- the cast only
        // retypes the address, which is the same constant value. A
        // grouping `(` is matched by the trailing `)` consumed below.
        let mut ampersands = 0usize;
        // The group depth of each `&` whose group is still open, and the
        // count of those a `)` closed: `(&a[i])->f` is `a[i].f`, so a `->`
        // after the group takes one back.
        let mut open_amps: alloc::vec::Vec<i64> = alloc::vec::Vec::new();
        let mut closed_amps = 0usize;
        loop {
            if self.lex.tk == Token::AndOp {
                ampersands += 1;
                open_amps.push(group_depth);
                self.next()?;
            } else if self.lex.tk == '(' {
                let paren_snap = self.lex.snapshot();
                self.next()?;
                if self.lex_is_type_start() {
                    // Only a cast of the whole address is scanned; inside a
                    // group or under `&` it retypes an operand the scan
                    // would go on to designate with the uncast type.
                    if ampersands > 0 || group_depth > 0 {
                        self.rewind_parse(snap.clone());
                        return Ok(None);
                    }
                    let cast_ty = self.parse_const_type_name()?.ty;
                    // A cast to a type that cannot hold the address
                    // converts it (to `_Bool`, 1); the evaluator folds that.
                    if self.lex.tk == ')' && !self.holds_address(cast_ty) {
                        self.rewind_parse(snap.clone());
                        return Ok(None);
                    }
                    if self.lex.tk == ')' && !is_struct_value_ty(cast_ty) {
                        cast_type.get_or_insert(cast_ty);
                        // The cast retypes the address and so sets the
                        // stride of a following `+ N`: a pointer target
                        // strides by its pointee (C99 6.5.6p8), an integer
                        // target by bytes (6.3.2.3p6). Same rule the
                        // const-expr evaluator applies to `ConstAddr`. The
                        // outermost of several casts is the one applied last.
                        cast_stride.get_or_insert(
                            if is_pointer_ty(cast_ty)
                                || (is_struct_ty(cast_ty) && struct_ptr_depth(cast_ty) > 0)
                            {
                                (self.size_of_type(pointee_ty(cast_ty)) as i64).max(1)
                            } else {
                                1
                            },
                        );
                        self.next()?; // consume `)`
                    } else {
                        // A more elaborate abstract declarator (function
                        // pointer, array). Skip the whole group by token
                        // balance; such casts do not appear before a
                        // pointer-arithmetic address constant.
                        cast_type.get_or_insert(self.ptr_level(cast_ty));
                        self.restore_lex(paren_snap);
                        self.next()?; // re-consume `(`
                        let mut depth: i64 = 1;
                        while depth > 0 && self.lex.tk != 0 {
                            if self.lex.tk == '(' {
                                depth += 1;
                            } else if self.lex.tk == ')' {
                                depth -= 1;
                                if depth == 0 {
                                    self.next()?;
                                    break;
                                }
                            }
                            self.next()?;
                        }
                    }
                } else {
                    // A grouping `(` (not a cast). Record it so exactly
                    // the matching `)` is consumed below -- a `)` that
                    // closes an enclosing construct (e.g. a conditional
                    // arm) is left for the caller.
                    group_depth += 1;
                }
            } else {
                break;
            }
        }
        if self.lex.tk != Token::Id || self.symbols[self.lex.curr_id_idx].class != Token::Glo as i64
        {
            self.address_probe_miss = Some((snap_start, self.lex.tok_start()));
            self.rewind_parse(snap.clone());
            return Ok(None);
        }
        let sym_idx = self.lex.curr_id_idx;
        let mut off = self.symbols[sym_idx].val;
        let mut cur_ty = self.symbols[sym_idx].type_;
        let base_zero_len = self.symbols[sym_idx].is_zero_len_array;
        // A subscript at level `i` of a multi-dimensional array strides by
        // `product(array_dims[i+1..]) * sizeof(element)` -- the first index
        // spans whole sub-arrays, the innermost one element (C99
        // 6.5.2.1p2). An empty `array_dims` is the 1D case. A `.field`
        // selection resets the dimension ladder to the field's own type.
        let mut cur_dims = self.symbols[sym_idx].array_dims.clone();
        // Element count of the current sub-object's array (a 1D array records
        // it here with an empty `array_dims`), used to report whether the
        // final sub-object still has an unsubscripted dimension.
        let mut cur_array_size = self.symbols[sym_idx].array_size;
        let mut level = 0usize;
        let elem_stride_at = |cur_ty: i64, cur_dims: &[i64], level: usize, this: &Self| -> i64 {
            let elem = this.size_of_type(cur_ty) as i64;
            if level < cur_dims.len() {
                cur_dims[level + 1..].iter().product::<i64>() * elem
            } else {
                elem
            }
        };
        self.warn_deprecated_use(sym_idx);
        self.next()?; // consume the identifier
        loop {
            // A `.` or `[` after a group that took an address applies to a
            // pointer; neither designates.
            let on_address = closed_amps > 0 && self.lex.tk != Token::Arrow;
            if on_address && (self.lex.tk == Token::Brak || self.lex.tk == Token::Dot) {
                self.rewind_parse(snap.clone());
                return Ok(None);
            }
            if self.lex.tk == Token::Brak {
                self.next()?;
                let n = self.parse_constant_int_folding_const_objects()?;
                if self.lex.tk != ']' {
                    self.rewind_parse(snap.clone());
                    return Ok(None);
                }
                self.next()?;
                off += n * elem_stride_at(cur_ty, &cur_dims, level, self);
                level += 1;
            } else if self.lex.tk == Token::Dot || self.lex.tk == Token::Arrow {
                // `->` takes back an `&` a closed group applied, or reaches
                // the first element of an array (`a->f` is `a[0].f`).
                if self.lex.tk == Token::Arrow {
                    let rank = if cur_dims.is_empty() {
                        (cur_array_size != 0) as usize
                    } else {
                        cur_dims.len()
                    };
                    if closed_amps > 0 {
                        closed_amps -= 1;
                        ampersands -= 1;
                    } else if level >= rank {
                        self.rewind_parse(snap.clone());
                        return Ok(None);
                    }
                }
                self.next()?;
                if self.lex.tk != Token::Id || !(is_struct_value_ty(cur_ty)) {
                    self.rewind_parse(snap.clone());
                    return Ok(None);
                }
                let fname = self.symbols[self.lex.curr_id_idx].name.clone();
                let sid = struct_id_of(cur_ty);
                let Some(fpos) = self.structs[sid]
                    .fields
                    .iter()
                    .position(|f| f.name == fname)
                else {
                    self.rewind_parse(snap.clone());
                    return Ok(None);
                };
                self.warn_deprecated_member(sid, &fname, self.site());
                let field = self.structs[sid].fields[fpos].clone();
                off += field.offset as i64;
                cur_ty = field.ty;
                cur_dims = field.array_dims.clone();
                cur_array_size = field.array_size;
                level = 0;
                self.next()?;
            } else if self.lex.tk == Token::AddOp || self.lex.tk == Token::SubOp {
                // C99 6.6: `&object + integer-constant`. The stride is
                // the cast's pointee size when present (the common
                // `(uint8_t*)&g + offset` byte form), else the size of the
                // current sub-object (one element at the current level).
                // A right operand that is not an integer constant (e.g.
                // another address, `&s.b - &s.a`) is left with its operator
                // for the caller's full evaluator, which folds the pointer
                // difference (6.5.6p9).
                let subtract = self.lex.tk == Token::SubOp;
                let op_snap = self.mark_parse();
                self.next()?;
                // A pointer operand, a null one included, makes the
                // expression a difference (`(char *)&g - (char *)0`).
                let n = match self.parse_constant_folding_const_objects() {
                    Ok(v) if !is_pointer_ty(v.expr_ty()) && v.addr().is_none() => v.as_int(),
                    _ => {
                        self.rewind_parse(op_snap.clone());
                        break;
                    }
                };
                // An address taken with `&` steps over whole objects of the
                // designated type, an array included (C99 6.5.6p8); an
                // array that decays steps over its elements. The sum is
                // over the address when its `&` stands in this group or a
                // closed one; an `&` outside the group applies to the sum.
                let over_address = closed_amps > 0 || open_amps.last() == Some(&group_depth);
                let whole = if level < cur_dims.len() {
                    cur_dims[level..].iter().product::<i64>()
                } else if cur_dims.is_empty() && level == 0 && cur_array_size > 0 {
                    cur_array_size
                } else {
                    1
                };
                // A cast of the whole address applies to a sum outside any
                // group; one inside a group is the cast's operand.
                let cast = cast_stride.filter(|_| group_depth == 0);
                let stride = cast.unwrap_or_else(|| {
                    if over_address {
                        whole * self.size_of_type(cur_ty) as i64
                    } else {
                        elem_stride_at(cur_ty, &cur_dims, level, self)
                    }
                });
                off += if subtract { -n } else { n } * stride;
            } else if self.lex.tk == ')' && group_depth > 0 {
                group_depth -= 1;
                let closing = open_amps.iter().filter(|&&d| d > group_depth).count();
                open_amps.truncate(open_amps.len() - closing);
                closed_amps += closing;
                self.next()?;
            } else {
                break;
            }
        }
        // C99 6.3.2.1p3: the designation is an array object (an unsubscripted
        // dimension remains) that decays to the address of its first element.
        // The caller uses this to accept a bare `g.arr` pointer initializer.
        // A 1D array records its extent in `cur_array_size` with empty
        // `cur_dims` (`-1` for a flexible or zero-length member, which
        // still decays); a multi-dim one lists every dimension in
        // `cur_dims`. A zero-length base object records array-ness in
        // its own flag.
        let rank = if cur_dims.is_empty() {
            (cur_array_size != 0 || (level == 0 && base_zero_len)) as usize
        } else {
            cur_dims.len()
        };
        let final_is_array = level < rank;
        // An address constant needs an `&` or an array's decay (C99
        // 6.6p9, 6.3.2.1p3). A bare non-array designation names a
        // value: the caller's evaluator folds it when something (a
        // const-qualified scalar) makes it constant.
        // The address of an address is not an lvalue (C99 6.5.3.2p1).
        if (ampersands == 0 && !final_is_array) || ampersands > 1 {
            self.rewind_parse(snap.clone());
            return Ok(None);
        }
        // An array designation decays to a pointer to its first element
        // (C99 6.3.2.1p3); `&` gives a pointer to the designated object.
        let designated = if final_is_array && ampersands == 1 {
            let dims = if cur_dims.is_empty() {
                alloc::vec![cur_array_size]
            } else {
                cur_dims[level..].to_vec()
            };
            self.array_agg_type(cur_ty, &dims)
        } else if final_is_array && level + 1 < cur_dims.len() {
            self.array_agg_type(cur_ty, &cur_dims[level + 1..])
        } else {
            cur_ty
        };
        Ok(Some(ConstAddress {
            off,
            sym_idx,
            is_array: final_is_array,
            ty: cast_type.unwrap_or(self.ptr_level(designated)),
        }))
    }

    /// Consume the not-taken arm of a constant conditional without
    /// requiring it to be a constant-init value: C99 6.6p3 admits
    /// otherwise-disallowed operators (e.g. a function call) in a
    /// subexpression that is not evaluated. The shared constant grammar
    /// consumes such an operand in unevaluated mode; on failure the
    /// lexer is restored and the caller falls back to parsing the arm
    /// as a full init value.
    fn skip_unevaluated_cond_arm(&mut self) -> Result<Option<Option<ConstVal>>, C5Error> {
        // A failed attempt may have staged a compound literal's bytes and
        // relocations; roll back the full initializer state, not just the
        // lexer, or the stale relocations patch whatever lands at those
        // offsets next.
        let cp = self.mark_parse();
        let nonconst = self.pending.const_expr_nonconst;
        self.const_unevaluated += 1;
        let arm = self.parse_const_expr_cond_val();
        self.const_unevaluated -= 1;
        if let Ok(v) = arm {
            return Ok(Some(Some(v)));
        }
        self.rewind_parse(cp);
        self.pending.const_expr_nonconst = nonconst;
        Ok(self
            .parse_constant_init_value()
            .ok()
            .map(|leaf| leaf.arith()))
    }

    /// Parse `cond`'s two arms with the selection already known: the taken
    /// arm is a full constant-init value, the not-taken arm is consumed
    /// unevaluated (with the init-value parse as a fallback for shapes the
    /// constant grammar does not cover). Returns `None` -- without a lexer
    /// guarantee -- when either parse fails; callers restore. The selected
    /// value takes the arms' common type (C99 6.5.15p5).
    fn parse_selected_cond_arms(&mut self, taken_first: bool) -> Result<Option<InitLeaf>, C5Error> {
        let (selected, other) = if taken_first {
            let Ok(v) = self.parse_constant_init_value() else {
                return Ok(None);
            };
            if self.lex.tk != ':' {
                return Ok(None);
            }
            self.next()?;
            let Some(other) = self.skip_unevaluated_cond_arm()? else {
                return Ok(None);
            };
            (v, other)
        } else {
            let Some(other) = self.skip_unevaluated_cond_arm()? else {
                return Ok(None);
            };
            if self.lex.tk != ':' {
                return Ok(None);
            }
            self.next()?;
            let Ok(v) = self.parse_constant_init_value() else {
                return Ok(None);
            };
            (v, other)
        };
        match (selected.arith(), other) {
            (Some(s), Some(o)) => self
                .init_scalar_of(self.const_cond_result(true, s, o))
                .map(Some),
            _ => Ok(Some(selected)),
        }
    }

    /// Try to parse `cond ? A : B )` as a constant-init value, with the
    /// opening `(` already consumed. The condition is a constant integer;
    /// the selected arm is a constant-init value (an address constant or
    /// an integer), the other arm is consumed unevaluated. Returns the
    /// selected arm and consumes the closing `)`, or restores the lexer
    /// and returns `None` when the parens do not hold a conditional (so
    /// the caller's other paren handling runs).
    fn try_const_cond_init_value(&mut self) -> Result<Option<InitLeaf>, C5Error> {
        // Without a `?` at this depth there is no conditional; skip the
        // speculative parse (it would stage and roll back every nested
        // compound literal in the operand).
        if !self.lex.scan_ahead_for_cond(i64::from(
            self.lex.tk == '(' || self.lex.tk == '{' || self.lex.tk == Token::Brak,
        )) {
            return Ok(None);
        }
        // A bail-out may leave behind a speculatively staged compound
        // literal; restore the full initializer state.
        let cp = self.mark_parse();
        note_init_bookkeeping(0, 0, 1);
        // The condition runs up to `?` (a logical-OR expression). A
        // non-integer leaf (e.g. a bare `(T*)&g` with no conditional)
        // makes the evaluator error; treat that as "not a conditional".
        let cond = match self.parse_const_expr_or() {
            Ok(c) => c,
            Err(_) => {
                self.rewind_parse(cp);
                return Ok(None);
            }
        };
        if self.lex.tk != Token::Cond {
            self.rewind_parse(cp);
            return Ok(None);
        }
        self.next()?; // consume `?`
        let selected = self.parse_selected_cond_arms(cond != 0)?;
        let Some(v) = selected else {
            self.rewind_parse(cp);
            return Ok(None);
        };
        if self.lex.tk != ')' {
            self.rewind_parse(cp);
            return Ok(None);
        }
        self.next()?; // consume the closing `)`
        Ok(Some(v))
    }

    /// A constant initializer leaf for an object of type `ty`, which it
    /// converts to as if by assignment (C99 6.7.8p11): the value and the
    /// relocation it needs.
    pub(super) fn parse_init_leaf_for(&mut self, ty: i64) -> Result<InitLeaf, C5Error> {
        self.parse_init_leaf_for_bits(ty, 0, &None)
    }

    /// [`Self::parse_init_leaf_for`] a bit-field of `bits` bits, or an
    /// object of type `ty` when `bits` is zero.
    /// `target_fn` is the function type an object of pointer type leads to.
    fn parse_init_leaf_for_bits(
        &mut self,
        ty: i64,
        bits: u32,
        target_fn: &Option<(crate::badc_codegen::symbol::FnType, i64)>,
    ) -> Result<InitLeaf, C5Error> {
        if self.measuring_init {
            self.skip_init_element_value()?;
            return Ok(InitLeaf::of(0, InitElemReloc::None, ty));
        }
        let at = self.site();
        let fn_checked = self.check_designator_initializer(ty, target_fn, at)?;
        let leaf = self.parse_constant_init_value()?;
        if !fn_checked {
            let flags = (leaf.is_zero_int(), false);
            self.check_constant_init_conversion(ty, target_fn, leaf.ty, flags, at)?;
        }
        if matches!(leaf.reloc, InitElemReloc::None) {
            self.check_constant_conversion(leaf.value, leaf.ty, ty, bits, at);
            if !self.initializes_as_is(leaf.ty, ty) {
                self.check_enum_conversion(leaf.enumeration.or(Some(leaf.ty)), ty, bits, at);
            }
        }
        Ok(leaf)
    }

    /// Parse one constant-expression initializer leaf into its bytes, the
    /// relocation kind they need and its type: an integer or float
    /// literal, a string literal or `&id` as a data offset, a function name
    /// as a code position, an enum or macro constant as its value, and the
    /// cast, parenthesized and conditional forms over those.
    pub(super) fn parse_constant_init_value(&mut self) -> Result<InitLeaf, C5Error> {
        // A constant initializer's value position folds block-scope
        // `const` scalar objects (`static int x = h;` inside a function),
        // as C99 6.6p10 permits; type dimensions nested in the value (a compound
        // literal's `[N]`) re-mask the fold (see `const_object_fold`).
        self.const_object_fold += 1;
        let r = self.parse_constant_init_value_inner();
        self.const_object_fold -= 1;
        r
    }

    fn parse_constant_init_value_inner(&mut self) -> Result<InitLeaf, C5Error> {
        // C11 6.5.1.1 generic selection as an aggregate initializer
        // element: select the association, then evaluate the winning
        // expression as a constant (which may itself be an address).
        if self.lex.tk == Token::Generic {
            let after = self.generic_select_to_winner()?;
            let result = self.parse_constant_init_value()?;
            self.resume_after_generic(after)?;
            return Ok(result);
        }
        // `&(T){...}` -- the address of a compound literal, possibly with a
        // designator chain (`&((T){...}).member`) -- reaches the shared
        // constant-designation grammar through the `Token::AndOp` leaf
        // below, which handles the literal, grouping parens, and any
        // trailing `.member` / `[i]` steps in one pass (C99 6.5.2.5, 6.6p9).
        // A constant address of a global's sub-object: `&g.field`,
        // `g.array_field`, `(&buf[i])->field`. Takes priority over the
        // integer / `&global` leaves below, which only handle a whole
        // symbol with no member or index chain.
        let at = self.lex.tok_start();
        let known_miss = self
            .address_probe_miss
            .is_some_and(|(lo, hi)| lo <= at && at < hi);
        if (self.lex.tk == Token::AndOp || self.lex.tk == Token::Id || self.lex.tk == '(')
            && !known_miss
        {
            let snap = self.lex.snapshot();
            // A `:` or `)` terminator appears when this value is a
            // conditional arm (`cond ? &a : &b`) or a parenthesised leaf;
            // `,` / `}` terminate a brace-list element and `;` a scalar
            // declaration's initializer.
            if let Some(a) = self.parse_const_address()?
                && (self.lex.tk == ','
                    || self.lex.tk == '}'
                    || self.lex.tk == ':'
                    || self.lex.tk == ')'
                    || self.lex.tk == ';')
            {
                let reloc = InitElemReloc::Data(Some(a.sym_idx));
                return Ok(InitLeaf::of(a.off as i128, reloc, a.ty));
            }
            self.restore_lex(snap);
        }
        // An unparenthesized constant conditional `cond ? A : B` whose arms
        // may be address constants -- a dispatch table's
        // `.fn = COND ? impl : NULL`. The integer/float const-expr evaluator
        // below handles only arithmetic arms, so fold the constant condition
        // here and take the selected arm as a full init value (which may be a
        // function pointer, `&global`, or an integer). The parenthesized form
        // `( cond ? A : B )` is handled by the paren path below. The
        // speculative parse can emit a compound literal (bytes and
        // relocations), so the bail-out restores a full checkpoint. A `?`
        // scan gates the attempt: without one the parse cannot commit.
        if self.lex.scan_ahead_for_cond(i64::from(
            self.lex.tk == '(' || self.lex.tk == '{' || self.lex.tk == Token::Brak,
        )) {
            let cp = self.mark_parse();
            note_init_bookkeeping(0, 0, 1);
            let mut selected: Option<InitLeaf> = None;
            if let Ok(cond) = self.parse_const_expr_or()
                && self.lex.tk == Token::Cond
            {
                self.next()?; // `?`
                selected = self.parse_selected_cond_arms(cond != 0)?;
            }
            if let Some(v) = selected {
                return Ok(v);
            }
            self.rewind_parse(cp);
        }
        // A float literal is stored as its f64 bit pattern; the element
        // type drives the interpretation. C99 6.6 allows arithmetic over
        // floating operands, so a trailing `+ - * /` continues the
        // chain and folds in f64 precision.
        if self.lex.tk == Token::FloatNum {
            let v = self.const_float_literal()?;
            return self.float_init_chain(v);
        }
        // A signed numeric literal, intercepted only when a digit
        // follows the sign; the tail's `parse_constant_int` takes
        // `-(expr)` and `-IDENT`. C99 6.6 admits unary `-` on a numeric
        // literal, which for a float flips the IEEE-754 sign bit rather
        // than negating an integer, and 6.5.3.3p2 makes unary `+` the
        // identity.
        if self.lex.tk == Token::AddOp && self.lex.peek_after_whitespace_starts_digit() {
            let snap = self.lex.snapshot();
            self.next()?; // consume `+`
            if self.lex.tk == Token::FloatNum {
                let v = self.const_float_literal()?;
                return self.float_init_chain(v);
            }
            if self.lex.tk == Token::Num {
                self.restore_lex(snap);
                return self.parse_constant_init_scalar();
            }
            return Err(self.compile_err(
                Code::SYNTAX,
                format!(
                    "expected numeric literal after `+` in initializer (got {})",
                    super::super::token::describe(self.lex.tk)
                ),
            ));
        }
        if self.lex.tk == Token::SubOp && self.lex.peek_after_whitespace_starts_digit() {
            let snap = self.lex.snapshot();
            self.next()?; // consume `-`
            if self.lex.tk == Token::FloatNum {
                let v = self.const_float_literal()?;
                let neg = ConstVal::float(-v.as_f128(), v.expr_ty(), self.ld_format());
                return self.float_init_chain(neg);
            }
            if self.lex.tk == Token::Num {
                // A leading `-Num` may head a binary integer chain, so
                // rewind to the `-` and let the C99 6.6 precedence chain
                // consume it whole; a trailing operator left behind
                // would be counted as a brace-list entry.
                self.restore_lex(snap);
                return self.parse_constant_init_scalar();
            }
            return Err(self.compile_err(
                Code::SYNTAX,
                format!(
                    "expected numeric literal after `-` in initializer (got {})",
                    super::super::token::describe(self.lex.tk)
                ),
            ));
        }
        // A sign before a parenthesized float expression (`-(1.0e+308 *
        // 10.0)`, what `-INFINITY` expands to) takes the f64 folder,
        // which applies the sign; the integer fallback would coerce the
        // result to an `i64`.
        if self.lex.tk == Token::SubOp || self.lex.tk == Token::AddOp {
            let snap = self.lex.snapshot();
            self.next()?; // consume the sign
            let signed_float_paren =
                self.lex.tk == '(' && self.contents_until_close_paren_have_float()?;
            self.restore_lex(snap);
            if signed_float_paren {
                let v = self.parse_const_expr_add_val()?;
                return self.init_scalar_of(v);
            }
        }
        // A cast, a compound literal or a parenthesized constant
        // expression.
        if self.lex.tk == '(' {
            return self.parse_const_init_paren();
        }
        if self.lex.tk == '"' {
            let cp = self.mark_parse();
            let (addr, elem_ty, _) = self.stage_const_string()?;
            // A subscript or an operator makes the literal an operand
            // (`"..."[i]`, `"..." + n`); rewind past the staged bytes and
            // let the scalar evaluator fold the whole expression.
            let complete = self.lex.tk == ','
                || self.lex.tk == '}'
                || self.lex.tk == ';'
                || self.lex.tk == ')'
                || self.lex.tk == ':';
            if !complete {
                self.rewind_parse(cp);
                return self.parse_constant_init_scalar();
            }
            let ty = self.ptr_level(elem_ty);
            return Ok(InitLeaf::of(addr as i128, InitElemReloc::Data(None), ty));
        }
        if self.lex.tk == Token::AndOp {
            // A static initializer leaf that begins with `&` folds to a
            // constant address (C99 6.6p9): either a relocation-bearing
            // pointer (`&global` / `&func`, equivalent under C99 6.3.2.1p4)
            // or a byte offset (the C99 7.19 `offsetof` expansion
            // `&((T *)0)->field`). The designation grammar in `const_expr`
            // recurses through parentheses and casts, so `&foo`, `&(foo)`,
            // and `&arr[i]` all fold uniformly; a symbol root yields a Code /
            // Data relocation, and the offsetof form yields a bare offset.
            let cp = self.mark_parse();
            let a = self.parse_const_address_of()?;
            // A trailing operator means the address is an operand of a
            // larger constant expression (`&s.b - &s.a`, C99 6.5.6p9);
            // rewind -- including any staged compound literal -- and let
            // the full evaluator fold it to an integer.
            let complete = self.lex.tk == ','
                || self.lex.tk == '}'
                || self.lex.tk == ';'
                || self.lex.tk == ')'
                || self.lex.tk == ':';
            if !complete {
                self.rewind_parse(cp);
                return self.parse_constant_init_scalar();
            }
            return Ok(InitLeaf::of(
                a.value as i128,
                Self::init_elem_reloc_of(a),
                a.ty,
            ));
        }
        if self.lex.tk == Token::Id {
            return self.parse_const_init_identifier();
        }
        // Fall back to the shared constant evaluator.
        self.parse_constant_init_scalar()
    }

    /// A parenthesized constant initializer leaf (C99 6.6): a `(T)expr`
    /// cast, a compound literal `(T){...}` of array, scalar or struct type,
    /// or a parenthesized constant expression. The cursor is on the `(`.
    fn parse_const_init_paren(&mut self) -> Result<InitLeaf, C5Error> {
        // The cast and float-content probes both look past the `(`,
        // and the integer fall-through has to start outside it so a
        // trailing operator (`{ (127-13) << 23 }`) joins the chain.
        let snap = self.mark_parse();
        self.next()?;
        if self.lex_is_type_start() {
            return self.parse_const_init_cast(snap);
        }
        // `(cond ? A : B)` -- a constant conditional whose arms may be
        // address constants (C99 6.6: a conditional expression with a
        // constant condition is itself a constant expression). The
        // integer evaluator below can fold the value but not carry an
        // address-valued arm's relocation, so select the arm here and
        // keep its reloc. Falls through when the parens hold a plain
        // arithmetic expression.
        if let Some(leaf) = self.try_const_cond_init_value()? {
            // A pure-integer parenthesized conditional may be followed by
            // any binary operator (`(cond ? a : b) * N`, `(cond ? a : b)
            // | N << 8`) or another `?:`; continue the full const-expr
            // chain so the trailing operators are absorbed rather than
            // left for the brace list to misread as extra elements.
            // An arm no operator follows, or an address-valued one, is
            // returned as-is, with its own type.
            let ends = self.lex.tk == ','
                || self.lex.tk == '}'
                || self.lex.tk == ';'
                || self.lex.tk == ')'
                || self.lex.tk == ':';
            if let Some(seed) = leaf.arith()
                && !ends
            {
                let folded = self.parse_const_expr_cond_from(seed)?;
                return self.init_scalar_of(folded);
            }
            return Ok(leaf);
        }
        // The inner value, recursively: a relocation-bearing leaf --
        // `(func)`, `(&global)`, possibly multiply parenthesised, as
        // produced by the `(method_fn)(((void(*)(void))((fn))))`
        // method-table idiom -- or an arithmetic constant, which seeds
        // the operator chain past the `)`.
        {
            let inner = self.mark_parse();
            let leaf = self.parse_constant_init_value()?;
            // A comma operand: the evaluator folds the comma expression.
            if self.lex.tk == ',' {
                self.rewind_parse(snap);
                return self.parse_constant_init_scalar();
            }
            if self.lex.tk == ')'
                && let Some(seed) = leaf.arith()
            {
                self.next()?; // consume the matching `)`
                let v = self.parse_const_expr_cond_from(seed)?;
                return self.init_scalar_of(v);
            }
            if !matches!(leaf.reloc, InitElemReloc::None | InitElemReloc::FloatBits)
                && self.lex.tk == ')'
            {
                self.next()?; // consume the matching `)`
                if self.at_initializer_end() {
                    return Ok(leaf);
                }
                // An operand of a trailing operator (`((char *)f) + 6`).
                self.rewind_parse(snap.clone());
                return self.parse_constant_init_scalar();
            }
            self.rewind_parse(inner);
        }
        // A float token anywhere up to the matching `)` puts the whole
        // sub-expression through the f64 folder, so `(1.0f + 2.0f) *
        // 4.0f` round-trips; integer parens fall through, where a
        // trailing operator is absorbed too.
        if self.contents_until_close_paren_have_float()? {
            let seed = self.parse_const_expr_unary_val()?;
            let v = self.parse_const_expr_add_from(seed)?;
            if self.lex.tk != ')' {
                return Err(self.compile_err(Code::SYNTAX, "close paren expected in initializer"));
            }
            self.next()?;
            return self.float_init_chain(v);
        }
        // A cast around a string literal inside grouping parens,
        // `((const T *)"...")`: the outer `(` is not a cast start but
        // the value still carries a Data relocation, which the integer
        // evaluator would drop for the parse-time offset. The shape
        // `(<type-tokens>*) "..."` is peeked for before the recursion.
        if self.lex.tk == '(' {
            let peek_snap = self.mark_parse();
            self.next()?; // consume inner `(`
            let inner_is_cast = self.lex_is_type_start();
            let mut is_cast_of_string = false;
            if inner_is_cast {
                let _ = self.parse_const_type_name()?;
                if self.lex.tk == ')' {
                    self.next()?;
                    is_cast_of_string = self.lex.tk == '"';
                }
            }
            self.rewind_parse(peek_snap.clone());
            if is_cast_of_string {
                let leaf = self.parse_constant_init_value()?;
                if self.lex.tk != ')' {
                    return Err(
                        self.compile_err(Code::SYNTAX, "close paren expected in initializer")
                    );
                }
                self.next()?;
                return Ok(leaf);
            }
        }
        // Rewind, so the integer evaluator below takes the whole
        // `(expr) op rhs` chain as one expression; its primaries cover
        // the string-literal and offsetof forms.
        self.rewind_parse(snap.clone());
        self.parse_constant_init_scalar()
    }

    /// The `(T)` head of a parenthesized constant leaf: a compound literal
    /// `(T){...}` of array, scalar or struct type, or a cast applied to a
    /// constant operand (C99 6.5.2.5, 6.6). `snap` is the cursor at the `(`,
    /// restored where the leaf turns out to be an arithmetic expression the
    /// const-expr evaluator has to read whole.
    fn parse_const_init_cast(&mut self, snap: ParseMark) -> Result<InitLeaf, C5Error> {
        let name = self.parse_const_type_name()?;
        let cast_ty = name.ty;
        // C99 6.5.2.5 array-typed compound literal:
        // `(T[]){...}` / `(T[N]){...}`. The array name decays to a
        // pointer to its first element, so the literal contributes
        // an anonymous static array and the element stores its
        // address. Distinguished from a plain cast by the `[`, or
        // for an array typedef (`(row){...}`) by the `{` past `)`.
        if self.lex.tk == Token::Brak || self.at_array_type_literal(&name)? {
            let elem = (cast_ty, name.fn_ty.clone());
            let (v, reloc, dims) = self.parse_array_compound_literal(elem, &name.dims)?;
            if let InitElemReloc::Data(Some(sym)) = reloc {
                self.symbols[sym].storage_is_const = name.object_is_const;
                self.reject_automatic_compound_literal(sym)?;
                if !self.at_initializer_end() {
                    // An operand (`(char[]){1, 2} + 1`).
                    let seed = self.literal_row_addr(sym, v as i64, cast_ty, &dims, 0);
                    let v = self.parse_const_expr_cond_from(seed)?;
                    return self.init_scalar_of(v);
                }
            }
            // An array of arrays decays to a pointer to its first row.
            let ty = self.array_value_ty(cast_ty, &dims);
            return Ok(InitLeaf::of(v, reloc, ty));
        }
        self.reject_cast_type(!name.dims.is_empty(), name.is_function)?;
        // A `void` operand of a comma; see `parse_const_expr_comma_val`.
        if is_void_ty(cast_ty) {
            self.rewind_parse(snap);
            self.parse_const_expr_discarded()?;
            if self.lex.tk != ',' {
                self.reject_void_value(cast_ty)?;
            }
            return Ok(InitLeaf::of(0, InitElemReloc::None, cast_ty));
        }
        // C99 6.5.2.5 scalar-typed compound literal `(T){ v }`: the
        // brace holds a single value; the result is that value
        // converted to `T`, keeping any relocation it carries.
        if self.lex.tk == ')' && !is_struct_value_ty(cast_ty) {
            let paren_snap = self.mark_parse();
            self.next()?;
            if self.lex.tk == '{' {
                self.next()?;
                let leaf = self.parse_init_leaf_for(cast_ty)?;
                let (v, reloc) = (leaf.value, leaf.reloc);
                self.accept(',')?;
                if self.lex.tk != '}' {
                    return Err(self.compile_err(
                        Code::INVALID_INITIALIZER,
                        "scalar compound literal holds a single value",
                    ));
                }
                self.next()?;
                let leaf = match leaf.arith() {
                    Some(v) => self.init_scalar_of(self.const_convert(v, cast_ty))?,
                    None => InitLeaf::of(v, reloc, cast_ty),
                };
                return Ok(InitLeaf {
                    ty: cast_ty,
                    enumeration: None,
                    ..leaf
                });
            }
            self.rewind_parse(paren_snap.clone());
        }
        // The whole element folds with the cast applied first: a cast
        // in arithmetic strides by its pointee (`(char *)&s.b - (char
        // *)&s.a`, C99 6.5.6) and must not be dropped by the reloc-leaf
        // shortcut below. The result stands when it consumed the whole
        // element: an arithmetic one only when it staged nothing, an
        // address with the relocation against what it staged.
        {
            let cp = self.mark_parse();
            let data_before = self.data.len();
            self.restore_lex(snap.tokens());
            let whole = self.parse_const_expr_cond_val();
            let ends = self.lex.tk == ','
                || self.lex.tk == '}'
                || self.lex.tk == ';'
                || self.lex.tk == ')'
                || self.lex.tk == ':';
            let done = ends && self.data.len() == data_before;
            match whole {
                Ok(v @ ConstVal::Float { .. }) if done => {
                    return self.init_scalar_of(v);
                }
                Ok(v @ ConstVal::Int { .. }) if done => {
                    return self.init_scalar_of(v);
                }
                Ok(v @ ConstVal::Addr(a)) if ends && a.root.is_symbolic() => {
                    return self.init_scalar_of(v);
                }
                _ => self.rewind_parse(cp),
            }
        }
        // A cast of an arithmetic operand converts to the target type
        // (C99 6.5.4, 6.3.1.3), so the element goes to the
        // constant-expression evaluator, which applies every cast in the
        // chain at its own width: `(long)(int)0x92492493` sign-extends
        // through `int`. A cast of a relocation-bearing leaf only
        // retypes the address and takes the skip-and-recurse path below.
        if !self.post_cast_is_reloc_leaf()? {
            self.rewind_parse(snap);
            return self.parse_constant_init_scalar();
        }
        if self.lex.tk != ')' {
            return Err(self.compile_err(
                Code::SYNTAX,
                "close paren expected after cast in initializer",
            ));
        }
        self.next()?;
        let leaf = self.parse_constant_init_value()?;
        Ok(InitLeaf {
            ty: cast_ty,
            enumeration: None,
            ..leaf
        })
    }

    /// An identifier as a constant initializer leaf: `__func__`, an enum
    /// constant, a function designator, a `static const` object whose value
    /// folds, or an array / function name that decays to its address.
    fn parse_const_init_identifier(&mut self) -> Result<InitLeaf, C5Error> {
        let idx = self.lex.curr_id_idx;
        let class = self.symbols[idx].class;
        // C99 6.4.2.2: __func__ / __FUNCTION__ / __PRETTY_FUNCTION__
        // decay to a pointer to the enclosing function's name, an address
        // constant the evaluator folds with what follows (`__func__ + 1`),
        // so the undeclared name is not taken as a forward fn.
        if self.is_func_name_ident() {
            return self.parse_constant_init_scalar();
        }
        // A name with no declaration is either a builtin the constant
        // evaluator folds (C99 6.6p10) or undeclared; the evaluator
        // tells the two apart and diagnoses whichever holds. A fold may
        // select an address constant (`__builtin_choose_expr` over an
        // array), which carries its relocation.
        if class == 0 {
            return self.parse_constant_init_scalar();
        }
        // A declared name followed by `(` is a call, not the symbol's
        // address: taking the branches below would consume the name
        // alone and leave the argument list to be misread as further
        // elements. A static initializer admits a call only when it
        // folds (a library function over a literal), so defer to the
        // evaluator and fall through when it cannot, leaving the
        // diagnostics below to report the shape.
        if self.lex.peek_after_whitespace(b'(') {
            let snap = self.mark_parse();
            let nonconst = self.pending.const_expr_nonconst;
            if let Ok(leaf) = self.parse_constant_init_scalar() {
                return Ok(leaf);
            }
            self.rewind_parse(snap.clone());
            self.pending.const_expr_nonconst = nonconst;
        }
        // `f + 3`: GNU arithmetic on a function address, an evaluator operand.
        if (class == Token::Fun as i64 || class == Token::Sys as i64)
            && !self.id_ends_initializer()?
        {
            return self.parse_constant_init_scalar();
        }
        if class == Token::Fun as i64 {
            self.warn_deprecated_use(idx);
            self.symbols[idx].binding.was_referenced = true;
            let ent_pc = self.symbols[idx].val;
            self.next()?;
            let ty = self.ptr_level(self.symbols[idx].type_);
            return Ok(InitLeaf::of(ent_pc as i128, InitElemReloc::Code(idx), ty));
        }
        if class == Token::Num as i64 {
            // A bare enum / macro value, or the head of a constant
            // arithmetic expression: the integer-constant evaluator
            // folds the trailing operator chain per C99 6.6.
            return self.parse_constant_init_scalar();
        }
        if class == Token::Sys as i64 {
            // A libc binding's address lives in the loader's GOT / IAT
            // and cannot be folded at compile time, so the slot takes a
            // per-binding trampoline that re-dispatches through an
            // external call. The CodeReloc names the trampoline's
            // symbol, whose `val` [`Compiler::emit_sys_trampolines`]
            // fills in during the post-parse fixup; a call through the
            // slot sees an ordinary function pointer.
            let tr_idx = self.ensure_sys_trampoline_sym(idx);
            self.warn_deprecated_use(idx);
            self.next()?;
            let ty = self.ptr_level(self.symbols[idx].type_);
            return Ok(InitLeaf::of(0, InitElemReloc::Code(tr_idx), ty));
        }
        if class == Token::Glo as i64 {
            // A scalar global names its value, not its address, so the
            // shared evaluator decides it: a const-qualified object
            // folds, the rest is rejected. Only an array
            // decays here.
            if self.symbols[idx].array_size == 0 && !self.symbols[idx].is_zero_len_array {
                return self.parse_constant_init_scalar();
            }
            // C99 6.3.2.1p3 array decay: the value is the array's
            // data-segment offset plus a DataReloc.
            let cp = self.mark_parse();
            self.warn_deprecated_use(idx);
            let mut off = self.symbols[idx].val;
            let array_size = self.symbols[idx].array_size;
            let inner_dim = self.symbols[idx].inner_array_size;
            let elem_ty = self.symbols[idx].type_;
            let rank = self.symbols[idx].array_dims.len().max(1);
            self.next()?;
            // A trailing `[N]` run that stops at a row of a
            // multi-dimensional array decays to that row's address.
            //
            // TODO: a symbol records only the second dimension of `T
            // name[A][B]`, so there is no stride for a third index. A
            // `[0]` past the second is accepted, since it leaves the
            // address unchanged; a non-zero one is rejected.
            let mut depth: usize = 0;
            while self.lex.tk == Token::Brak {
                // One that reaches an element designates its value (C99
                // 6.3.2.1p2), which only the evaluator folds or rejects.
                if depth + 1 >= rank {
                    self.rewind_parse(cp);
                    return self.parse_constant_init_scalar();
                }
                self.next()?;
                let n = self.parse_constant_int_folding_const_objects()?;
                if self.lex.tk != ']' {
                    return Err(self.compile_err(
                        Code::SYNTAX,
                        format!(
                            "close bracket expected in `{}[...]` initializer",
                            self.symbols[idx].name
                        ),
                    ));
                }
                self.next()?;
                let stride: i64 = if depth == 0 {
                    if inner_dim > 0 {
                        // 2D / 3D: first index strides over rows.
                        inner_dim * self.size_of_type(elem_ty) as i64
                    } else if array_size > 0 {
                        self.size_of_type(elem_ty) as i64
                    } else {
                        1
                    }
                } else if depth == 1 {
                    // Second index: scalar element stride.
                    self.size_of_type(elem_ty) as i64
                } else {
                    // No recorded stride past the second dimension.
                    if n != 0 {
                        return Err(self.compile_err(
                            Code::UNSUPPORTED,
                            format!(
                                "static initializer index past 2D for `{}` -- \
                             c5 only tracks two dimensions, only `[0]` is \
                             accepted beyond that",
                                self.symbols[idx].name
                            ),
                        ));
                    }
                    0
                };
                off += n * stride;
                depth += 1;
            }
            if self.lex.tk == Token::Dot || self.lex.tk == Token::Arrow {
                self.rewind_parse(cp);
                return self.parse_constant_init_scalar();
            }
            let ty = self.ptr_level(elem_ty);
            return Ok(InitLeaf::of(
                off as i128,
                InitElemReloc::Data(Some(idx)),
                ty,
            ));
        }
        Err(self.compile_err(
            Code::CONSTANT_EXPRESSION,
            format!(
                "identifier `{}` is not a constant-expression value",
                self.symbols[idx].name
            ),
        ))
    }

    /// A scalar initializer element folded by the shared constant
    /// evaluator. C99 6.6p9 admits an integer constant expression added
    /// to an address constant in either order, so `N + &obj` reaches
    /// here with the integer leading and only the evaluator can tell the
    /// two apart.
    fn parse_constant_init_scalar(&mut self) -> Result<InitLeaf, C5Error> {
        let v = self.parse_const_expr_cond_val()?;
        self.init_scalar_of(v)
    }

    /// A floating leaf `v` and the `+ - * /` chain that may follow it.
    fn float_init_chain(&mut self, v: ConstVal) -> Result<InitLeaf, C5Error> {
        let v = if self.tk_is_float_arith_op() {
            self.parse_const_expr_add_from(v)?
        } else {
            v
        };
        self.init_scalar_of(v)
    }

    /// The relocation an address constant's root calls for.
    fn init_elem_reloc_of(a: super::const_expr::ConstAddr) -> InitElemReloc {
        use super::const_expr::ConstRoot;
        match a.root {
            ConstRoot::None => InitElemReloc::None,
            ConstRoot::Data(idx) => InitElemReloc::Data(Some(idx)),
            ConstRoot::Code(idx) => InitElemReloc::Code(idx),
            ConstRoot::Label(l) => InitElemReloc::Label(l),
        }
    }

    /// A folded constant as an initializer element: a symbol-relative
    /// address carries its relocation, a floating value its `f64` bit
    /// pattern, and an integer is a plain value.
    fn init_scalar_of(&self, v: ConstVal) -> Result<InitLeaf, C5Error> {
        match v {
            ConstVal::Addr(a) if a.root.is_symbolic() => Ok(InitLeaf::of(
                a.value as i128,
                Self::init_elem_reloc_of(a),
                a.ty,
            )),
            ConstVal::Float { val, ty } => Ok(InitLeaf::of(
                val.to_bits() as i128,
                InitElemReloc::FloatBits,
                ty,
            )),
            v => {
                let v = self.require_integer_const(v)?;
                Ok(InitLeaf {
                    enumeration: v.enumeration(),
                    ..InitLeaf::of(v.as_i128(), InitElemReloc::None, v.expr_ty())
                })
            }
        }
    }

    /// Drain the array-typedef base carriers into the dimension list an
    /// array compound literal appends innermost (C99 6.7.7: the typedef
    /// name denotes the array type, so its bounds sit below any bracket
    /// the literal's type name adds; one of unknown size leads with `-1`,
    /// which the initializer completes). Empty when a `*` absorbed the
    /// typedef array into the pointee (`ptr_levels > 0`) or the base is no
    /// array or a zero-length one.
    pub(super) fn take_typedef_literal_dims(&mut self, ptr_levels: i64) -> alloc::vec::Vec<i64> {
        let unknown_size = self.typedef_base_incomplete();
        let extent = core::mem::take(&mut self.pending.typedef_base_array_size);
        let dims = core::mem::take(&mut self.pending.typedef_base_array_dims);
        if (extent <= 0 && !unknown_size) || ptr_levels > 0 {
            return alloc::vec::Vec::new();
        }
        let mut dims = if dims.is_empty() {
            alloc::vec![extent]
        } else {
            dims
        };
        if unknown_size && dims[0] == 0 {
            dims[0] = -1;
        }
        dims
    }

    /// C99 6.5.2.5 array-typed compound literal in a static initializer:
    /// `(T[]){ ... }` / `(T[N]){ ... }`. The array name decays to a
    /// pointer to its first element, so the literal contributes an
    /// anonymous static array and the enclosing element stores its
    /// address. On entry the current token is the leading `[` of the
    /// array declarator, or the closing `)` when `base_dims` (an array
    /// typedef's own dimensions, appended innermost) supplies the whole
    /// shape; `elem_ty` is the element type. Returns the offset, the
    /// relocation, and the resolved dimensions (outermost first) for
    /// the subscript paths.
    fn parse_array_compound_literal(
        &mut self,
        (elem_ty, elem_fn): (i64, Option<(crate::badc_codegen::symbol::FnType, i64)>),
        base_dims: &[i64],
    ) -> Result<(i128, InitElemReloc, alloc::vec::Vec<i64>), C5Error> {
        // Bracket run, outermost first; only the leading dimension may be
        // omitted (C99 6.7.5.2) and is then completed by the initializer.
        let mut dims: alloc::vec::Vec<i64> = alloc::vec::Vec::new();
        while self.lex.tk == Token::Brak {
            self.next()?; // consume `[`
            if self.lex.tk == ']' {
                if !dims.is_empty() {
                    return Err(self.unknown_size_element_err());
                }
                dims.push(-1);
            } else {
                // A type dimension: the const-object fold stays masked so
                // `(int[h]){...}` with a const local `h` is rejected as a
                // variably sized literal.
                dims.push(self.with_const_object_fold_masked(|c| c.parse_constant_int())?);
                if self.lex.tk != ']' {
                    return Err(self
                        .compile_err(Code::SYNTAX, "`]` expected in array compound-literal type"));
                }
            }
            self.next()?; // consume `]`
        }
        dims.extend_from_slice(base_dims);
        self.require_complete_elements(elem_ty, &dims)?;
        if self.lex.tk != ')' {
            return Err(
                self.compile_err(Code::SYNTAX, "`)` expected to close compound-literal type")
            );
        }
        self.next()?; // consume `)`
        self.reject_cast_type(self.lex.tk != '{', false)?;
        let elem_size = self.size_of_type(elem_ty);
        let elem_is_struct = is_struct_value_ty(elem_ty);
        let inner_span: i64 = dims[1..].iter().product::<i64>().max(1);
        // The element count must be known before the storage is reserved:
        // a struct element with a string-literal or `&global` field
        // appends to the data segment as it is filled, so per-element
        // offsets are computed as `off + i * elem_size`, not from the
        // live `self.data` length. A `[N]` designator can push the count
        // past the positional entry total (C99 6.7.8p22).
        let rows = if elem_is_struct {
            // Brace elision folds a run of field values into one
            // aggregate element, not one per leaf (C99 6.7.8p20).
            self.struct_array_init_rows(elem_ty, &dims[1..])?
                .max(dims[0])
        } else if dims[0] >= 0 {
            dims[0]
        } else {
            self.array_literal_rows(elem_ty, &dims[1..])?.0
        };
        let rows = rows.max(0);
        let count = (rows * inner_span) as usize;
        let mut full_dims = alloc::vec::Vec::with_capacity(dims.len());
        full_dims.push(rows);
        full_dims.extend_from_slice(&dims[1..]);
        let off = self.reserve_literal_bytes(elem_ty, count * elem_size);
        if elem_is_struct {
            self.collect_struct_array_data(elem_ty, off, &full_dims)?;
        } else {
            self.pending.init_target_array_size = count as i64;
            self.pending.init_inner_dims = dims[1..].to_vec();
            let elements = self.collect_array_initializer(elem_ty, elem_fn)?;
            if elements.len() > count {
                return Err(self.compile_err(
                    Code::INVALID_INITIALIZER,
                    "too many initializers for array compound literal",
                ));
            }
            self.write_array_init_into_data(off, elem_ty, &elements)?;
        }
        // An empty element list reserves a slot of its own: the literal
        // is a distinct unnamed object (C99 6.5.2.5p3) and the data-object
        // model identifies an object by its start offset, so it must not
        // share one with whatever is placed next.
        if self.data.len() as i64 == off {
            self.data.push(0);
        }
        let sym_idx = self.intern_compound_literal_symbol(off, elem_ty, (count * elem_size) as i64);
        Ok((off as i128, InitElemReloc::Data(Some(sym_idx)), full_dims))
    }

    /// Stage an array-typed compound literal `(T[]){...}` in the data segment
    /// (cursor on the leading `[` of the array declarator) and return its byte
    /// offset, interned symbol and resolved dimensions, for the
    /// constant-expression address path.
    pub(super) fn emit_array_compound_literal_body(
        &mut self,
        elem: (i64, Option<(crate::badc_codegen::symbol::FnType, i64)>),
        base_dims: &[i64],
    ) -> Result<(i64, usize, alloc::vec::Vec<i64>), C5Error> {
        match self.parse_array_compound_literal(elem, base_dims)? {
            (off, InitElemReloc::Data(Some(sym)), dims) => Ok((off as i64, sym, dims)),
            _ => Err(self.compile_err(
                Code::INTERNAL,
                "array compound literal did not intern a symbol",
            )),
        }
    }

    /// Create a synthetic internal `__compound.N` symbol anchored at
    /// data offset `off`, used as the relocation target for an
    /// anonymous compound literal stored in the data segment. `bytes` is
    /// the storage reserved for it -- the whole array for an array-typed
    /// literal, not its first element (C99 6.5.2.5) -- recorded on the
    /// symbol rather than re-derived from `ty`, which describes one
    /// element. Returns its symbol index.
    ///
    /// The symbol is registered against its storage so a truncation of
    /// the data segment retires it: a speculative parse stages literals
    /// it may roll back, and the offsets go on to unrelated objects.
    pub(super) fn intern_compound_literal_symbol(
        &mut self,
        off: i64,
        ty: i64,
        bytes: i64,
    ) -> usize {
        let counter = self.next_compound_literal_id;
        self.next_compound_literal_id += 1;
        let sym_name = alloc::format!("__compound.{counter}");
        let new_idx = self.symbols.len();
        let hash = crate::c5::lexer::hash_name(sym_name.as_bytes());
        let sym = crate::badc_codegen::symbol::Symbol {
            name: sym_name,
            token: Token::Id as i64,
            class: Token::Glo as i64,
            type_: ty,
            val: off,
            data_byte_size: bytes.max(0),
            linkage: crate::badc_codegen::symbol::Linkage::Internal,
            defined_here: true,
            has_initializer: true,
            is_compound_literal: true,
            artificial: true,
            ..Default::default()
        };
        self.symbols.push(sym);
        self.symbol_index.record(hash);
        // Ordered by offset: an inner literal staged while an outer one
        // fills is interned first, at the higher offset.
        let at = self.staged_literal_syms.partition_point(|&(v, _)| v <= off);
        self.staged_literal_syms.insert(at, (off, new_idx));
        new_idx
    }

    /// Emit a `(T){ ... }` compound-literal body -- entered with `tk` on the
    /// opening `{` and `cl_ty` the (struct) type. Reserve aligned storage in
    /// the data segment, intern an anonymous internal-linkage symbol for it,
    /// fill its bytes through the shared struct-initializer path, and return
    /// (its data offset, its symbol index) so the caller stores its address.
    /// Used by `&(T){...}` at file scope and as an aggregate element / member
    /// value; a nested `&(T){...}` inside recurses through the same path.
    pub(super) fn emit_compound_literal_body(
        &mut self,
        cl_ty: i64,
    ) -> Result<(i64, usize), C5Error> {
        // A zero-sized type still takes a slot: the literal is a distinct
        // unnamed object (C99 6.5.2.5p3) and the data-object model
        // identifies an object by its start offset.
        let size = self.size_of_type(cl_ty).max(1);
        let off = self.reserve_literal_bytes(cl_ty, size.div_ceil(8) * 8);
        let sym_idx = self.intern_compound_literal_symbol(off, cl_ty, size as i64);
        self.collect_struct_initializer(struct_id_of(cl_ty), off)?;
        Ok((off, sym_idx))
    }

    /// Emit a scalar-typed `(T){ v }` compound-literal body -- entered with
    /// `tk` on the opening `{` and `cl_ty` an integer, floating or pointer
    /// type. Reserve an aligned slot in the data segment, intern an
    /// anonymous internal-linkage symbol for it, and fill it through the
    /// scalar static-initializer path, which takes the brace pair and
    /// every constant value form, an address with its relocation
    /// included. Returns (its data offset, its symbol index).
    pub(super) fn emit_scalar_compound_literal_body(
        &mut self,
        cl_ty: i64,
    ) -> Result<(i64, usize), C5Error> {
        let size = self.size_of_type(cl_ty).max(1);
        let off = self.reserve_literal_bytes(cl_ty, size.div_ceil(8) * 8);
        let sym_idx = self.intern_compound_literal_symbol(off, cl_ty, size as i64);
        self.parse_global_initializer(cl_ty, off, false, &None)?;
        Ok((off, sym_idx))
    }

    /// Walk a C99 6.7.8p7 designator-chain tail (the part after the
    /// first `.field` has already been consumed) and resolve it down
    /// to the final member: its absolute byte offset and its
    /// `StructField` record (so the caller sees array / bitfield
    /// shape, not just the element type). Accepts `.member` steps and
    /// `[index]` sub-array designators, one rank per index, in any
    /// mix (`.a[i][j]`, `.a[i].b`). The current type must be a
    /// value-typed struct or union for any `.` step.
    pub(super) fn resolve_nested_designator_chain(
        &mut self,
        mut cur_offset: i64,
        mut cur_ty: i64,
        entry_field: Option<crate::badc_codegen::types::StructField>,
    ) -> Result<DesignatedSubobject, C5Error> {
        // `entry_field` seeds the current object so a leading `[N]` step can
        // index an array member the caller already consumed (`.member[i]`,
        // where `.member` was read before this call). A `.member` step
        // overwrites it.
        let mut last: Option<crate::badc_codegen::types::StructField> = entry_field;
        let mut steps: Vec<DesignatorStep> = Vec::new();
        let mut range_step = usize::MAX;
        let mut extra: i64 = 0;
        let mut stride: i64 = 0;
        while self.lex.tk == Token::Dot || self.lex.tk == Token::Brak {
            if self.lex.tk == Token::Dot {
                if !is_struct_ty(cur_ty) || struct_ptr_depth(cur_ty) != 0 {
                    return Err(self.compile_err(
                        Code::INVALID_INITIALIZER,
                        "`.` designator on a non-struct / non-union field",
                    ));
                }
                let sid = struct_id_of(cur_ty);
                self.next()?;
                if self.lex.tk != Token::Id {
                    return Err(self.compile_err(Code::SYNTAX, "field name expected after `.`"));
                }
                let sub_name = self.symbols[self.lex.curr_id_idx].name.clone();
                self.next()?;
                let sub_idx = self.structs[sid]
                    .fields
                    .iter()
                    .position(|f| f.name == sub_name)
                    .ok_or_else(|| {
                        self.compile_err(
                            Code::UNDECLARED_IDENTIFIER,
                            format!(
                                "struct {} has no field {}",
                                self.structs[sid].name, sub_name
                            ),
                        )
                    })?;
                let sub = self.structs[sid].fields[sub_idx].clone();
                steps.push(DesignatorStep::Member {
                    sid,
                    idx: sub_idx,
                    base: cur_offset,
                });
                cur_offset += sub.offset as i64;
                cur_ty = sub.ty;
                last = Some(sub);
            } else {
                // C99 6.7.8p7 `.member[i]`: index the current array member,
                // one rank per designator. The element type is `cur_ty`; the
                // field record carries the dimensions (`array_size` is the
                // total element count, `array_dims` the per-rank list for a
                // multi-dimensional member), so each step scales by the
                // product of the remaining inner dimensions.
                let arr = match &last {
                    Some(f) if f.array_size > 0 => f.clone(),
                    _ => {
                        return Err(self.compile_err(
                            Code::INVALID_INITIALIZER,
                            "`[N]` designator on a non-array field",
                        ));
                    }
                };
                // Drop the indexed rank: the remaining dims describe the
                // selected row, and a scalar leaf clears the array shape so
                // the value fill writes a single element.
                let (elem, count, step) = self.array_member_element(&arr);
                // A GNU range designator `[lo ... hi]` has one entry value
                // fill every index in the range. A later step adds a
                // constant offset to each, so the run is carried as
                // (count, stride) and applied by the caller's re-parse loop.
                let DesignatorSubscript { lo: m, hi, ranged } =
                    self.take_designator_subscript(DesignatorRule::Deferred)?;
                if ranged && extra != 0 {
                    return Err(self.compile_err(
                        Code::INVALID_INITIALIZER,
                        "two `[lo ... hi]` designators in one designator list",
                    ));
                }
                self.check_designator_extent(m, hi, count)?;
                if self.lex.tk != ']' {
                    return Err(
                        self.compile_err(Code::SYNTAX, "`]` expected after sub-designator index")
                    );
                }
                self.next()?;
                if hi > m {
                    extra = hi - m;
                    stride = step;
                    range_step = steps.len();
                }
                steps.push(DesignatorStep::Element {
                    array: alloc::boxed::Box::new(arr),
                    index: m,
                    base: cur_offset,
                });
                cur_offset += m * step;
                last = Some(elem);
            }
        }
        if steps.is_empty() {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "empty designator chain after `.field`",
            ));
        }
        let field = last.ok_or_else(|| {
            self.compile_err(
                Code::INVALID_INITIALIZER,
                "empty designator chain after `.field`",
            )
        })?;
        Ok(DesignatedSubobject {
            offset: cur_offset,
            field,
            extra,
            stride,
            steps,
            range_step,
        })
    }

    /// Continue a designator chain (`[i]`, `.inner`) from an already-selected
    /// member `entry` based at `entry_base`, consume the trailing `=`, and
    /// write the value through the shared member dispatch. The cursor is on
    /// the first `[`/`.` of the continuation. Shared by the top-level struct
    /// path and the flattened anonymous struct/union brace handlers so
    /// `.member[i]` / `.member.inner` designators (C99 6.7.8p7) resolve the
    /// same way in every initializer context.
    fn fill_member_designator_chain_t(
        &mut self,
        struct_id: usize,
        entry: &crate::badc_codegen::types::StructField,
        entry_base: usize,
        target: InitTarget,
    ) -> Result<(), C5Error> {
        let d =
            self.resolve_nested_designator_chain(entry_base as i64, entry.ty, Some(entry.clone()))?;
        self.zig_union_steps(&d, target);
        if self.lex.tk != Token::Assign {
            return Err(
                self.compile_err(Code::SYNTAX, "`=` expected after nested-designator chain")
            );
        }
        self.next()?;
        let value = self.lex.snapshot();
        for k in 0..=d.extra {
            if k > 0 {
                self.restore_lex(value.clone());
            }
            // A pointer final member stores the address of a compound literal,
            // so keep the cast for the scalar leaf; a value member drops it.
            if is_pointer_ty(d.field.ty) || struct_ptr_depth(d.field.ty) > 0 {
                self.pending.compound_lit_close_parens = 0;
            } else {
                self.skip_opt_compound_literal_cast()?;
            }
            let chain_parens = core::mem::take(&mut self.pending.compound_lit_close_parens);
            self.fill_member_value_t(
                struct_id,
                &d.field,
                target,
                (d.offset + k * d.stride) as usize,
                false,
            )?;
            for _ in 0..chain_parens {
                self.accept(')')?;
            }
        }
        self.resume_after_designation(struct_id, &d.last_steps(), target)
    }

    /// A compound array-element designator `[N].field... = v` in a struct
    /// array, entered with the cursor just past `[N]` on the leading
    /// `.`/`[`. Resolves the field chain from the element's base and writes
    /// one value there, overriding only that field -- the shape that fills
    /// every element with `[lo ... hi] = { ... }`, then overrides one field
    /// per element (`[k].field = ...`).
    pub(super) fn fill_element_field_designator(
        &mut self,
        struct_id: usize,
        elem_ty: i64,
        elem_base: i64,
        resume: bool,
    ) -> Result<(), C5Error> {
        self.fill_element_field_designator_t(
            struct_id,
            elem_ty,
            elem_base,
            InitTarget::Data {
                base: elem_base as usize,
            },
            resume,
        )
    }

    /// [`Self::fill_element_field_designator`] against either target: an
    /// array whose element values are not all constant stages nothing, so
    /// the chain writes through the runtime store path instead. `resume`
    /// goes on past the designated member (C99 6.7.8p17); a range resumes
    /// after its last element only.
    pub(super) fn fill_element_field_designator_t(
        &mut self,
        struct_id: usize,
        elem_ty: i64,
        elem_base: i64,
        target: InitTarget,
        resume: bool,
    ) -> Result<(), C5Error> {
        let d = self.resolve_nested_designator_chain(elem_base, elem_ty, None)?;
        self.zig_union_steps(&d, target);
        if self.lex.tk != Token::Assign {
            return Err(self.compile_err(Code::SYNTAX, "`=` expected after `[N].field` designator"));
        }
        self.next()?;
        let elem = self.size_of_type(d.field.ty);
        let span = if d.field.array_size > 0 {
            d.field.array_size as usize * elem
        } else {
            elem
        };
        let value = self.lex.snapshot();
        for k in 0..=d.extra {
            if k > 0 {
                self.restore_lex(value.clone());
            }
            let off = (d.offset + k * d.stride) as usize;
            // A pointer final member stores the address of a compound literal,
            // so keep the cast for the scalar leaf; a value member drops it.
            if is_pointer_ty(d.field.ty) || struct_ptr_depth(d.field.ty) > 0 {
                self.pending.compound_lit_close_parens = 0;
            } else {
                self.skip_opt_compound_literal_cast()?;
            }
            let close_parens = core::mem::take(&mut self.pending.compound_lit_close_parens);
            if !target.is_runtime() {
                self.clear_init_relocs_in(off, off + span);
            }
            self.fill_member_value_t(struct_id, &d.field, target, off, false)?;
            for _ in 0..close_parens {
                self.accept(')')?;
            }
        }
        if !resume {
            return Ok(());
        }
        self.resume_after_designation(struct_id, &d.last_steps(), target)
    }

    /// The aggregate's flexible array member: a trailing `T v[]`
    /// (C99 6.7.2.1p16) or its GNU `T v[0]` spelling, both carried as
    /// `array_size < 0`. Only a trailing member is one. The same
    /// spelling earlier in the aggregate is a zero-storage position
    /// marker whose offset is not the fixed part's size, and the
    /// members after it hold the object's bytes.
    pub(super) fn flexible_array_member(
        &self,
        struct_id: usize,
    ) -> Option<&crate::badc_codegen::types::StructField> {
        self.structs[struct_id]
            .fields
            .last()
            .filter(|f| f.array_size < 0)
    }

    /// Whether member `idx` of `struct_id` is its flexible array member.
    pub(super) fn is_flexible_array_member(&self, struct_id: usize, idx: usize) -> bool {
        let fields = &self.structs[struct_id].fields;
        idx + 1 == fields.len() && fields[idx].array_size < 0
    }

    /// Bytes a definition of type `ty` adds past `sizeof` for its
    /// flexible array member's initializer. The lexer must be at the
    /// `=` of the definition and is left there. 0 when `ty` is not a
    /// FAM-bearing struct, the declaration has no initializer, or the
    /// initializer does not reach the member. The object's storage
    /// reservation and its recorded byte size both take this term:
    /// C99 6.7.2.1p16 keeps the member out of `sizeof`, but the object
    /// still occupies the initialized elements, and the following
    /// object starts past them.
    pub(super) fn flexible_array_init_tail_bytes(&mut self, ty: i64) -> Result<i64, C5Error> {
        if !is_struct_ty(ty) || struct_ptr_depth(ty) != 0 || self.lex.tk != Token::Assign {
            return Ok(0);
        }
        let sid = struct_id_of(ty);
        let Some(elem_ty) = self.flexible_array_member(sid).map(|f| f.ty) else {
            return Ok(0);
        };
        let elem = self.size_of_type(elem_ty) as i64;
        let snap = self.lex.snapshot();
        self.next()?; // `=`
        let count = self.flexible_array_init_count(sid)? as i64;
        self.restore_lex(snap);
        Ok(count * elem)
    }

    /// Count the elements a struct's flexible array member (`T v[]`,
    /// C99 6.7.2.1) is initialized with. An object of a FAM-bearing
    /// struct is laid out as if the member were a fixed
    /// array sized to its initializer; the storage reservation must
    /// include those element bytes *before* the field fill runs, or an
    /// earlier field's string literal is appended into that trailing
    /// region and then overwritten by the member's data.
    ///
    /// The count is obtained by running the ordinary struct-initializer
    /// descent speculatively against a scratch tail of the data segment,
    /// so a positional member, a `.<fam> =` designator, brace elision,
    /// and string / struct element forms are all counted exactly as the
    /// real fill lays them out. Every speculative write is rolled back
    /// through [`ParseMark`]. The lexer must be at the struct
    /// initializer's opening `{`; it is restored before returning.
    /// Returns 0 when the struct has no FAM or the initializer does not
    /// reach it.
    pub(super) fn flexible_array_init_count(&mut self, sid: usize) -> Result<usize, C5Error> {
        let Some(fam_offset) = self.flexible_array_member(sid).map(|f| f.offset) else {
            return Ok(0);
        };
        if self.lex.tk != '{' {
            return Ok(0);
        }
        let cp = self.mark_parse();
        // Reserve the fixed part so the non-FAM members' writes land in
        // bounds, then let the FAM fill grow the tail. The FAM's offset
        // is not that size on its own: sharing a union with a wider arm
        // puts members past it, so take the aggregate's size too.
        let scratch = self.data.len();
        let fixed = fam_offset.max(self.structs[sid].size);
        self.data.resize(scratch + fixed, 0);
        self.flex_array_measured_count = None;
        let filled = self.collect_struct_initializer(sid, scratch as i64);
        // A genuine initializer error is left for the real fill to report
        // with an accurate source position; the under-count it yields is
        // moot because that fill then aborts the compile.
        let count = if filled.is_ok() {
            self.flex_array_measured_count
        } else {
            None
        };
        self.rewind_parse(cp);
        Ok(count.unwrap_or(0))
    }

    /// The [`ParseMark`] of the parse as it stands. Identifier interning
    /// is left to the rewound parse: it is idempotent, and a later lex of
    /// the same name reuses the entry.
    pub(super) fn mark_parse(&self) -> ParseMark {
        ParseMark {
            lex: self.lex.snapshot(),
            reported: self.sink.mark(),
            data: self.data.len(),
            data_relocs: self.data_relocs.len(),
            code_relocs: self.code_relocs.len(),
            code_reloc_sym_idx: self.code_reloc_sym_idx.len(),
            extern_data_relocs: self.extern_data_relocs.len(),
            pending_label_relocs: self.pending_label_relocs.len(),
            block_statics: self.pending_block_static_syms.len(),
            jumps: self.mark_jumps(),
            fields: self.mark_fields(),
        }
    }

    /// [`Self::rewind_parse`] for a parse no other reads again: its
    /// diagnostics stay.
    pub(super) fn rewind_parse_keeping_reports(&mut self, mut cp: ParseMark) {
        cp.reported = self.sink.mark();
        self.rewind_parse(cp);
    }

    /// Undo the parse since `cp` was marked.
    pub(super) fn rewind_parse(&mut self, cp: ParseMark) {
        // By length, ahead of the data: a record staged since the
        // checkpoint may name a slot below the checkpoint's data end, in
        // an object reserved before it. The records are about to go, so
        // their slots are free again; one record per slot, so releasing a
        // popped record's offset cannot release a surviving record's.
        let mut popped = alloc::vec::Vec::new();
        let off = |r: &crate::badc_codegen::program::DataReloc| r.data_offset;
        popped.extend(self.data_relocs.iter().skip(cp.data_relocs).map(off));
        popped.extend(
            self.code_relocs
                .iter()
                .skip(cp.code_relocs)
                .map(|r| r.data_offset),
        );
        popped.extend(
            self.extern_data_relocs
                .iter()
                .skip(cp.extern_data_relocs)
                .map(|r| r.data_offset),
        );
        popped.extend(
            self.pending_label_relocs
                .iter()
                .skip(cp.pending_label_relocs)
                .map(|r| r.data_offset),
        );
        note_init_bookkeeping(popped.len(), self.init_reloc_records(), 0);
        for slot in popped {
            self.init_reloc_slots.remove(&slot);
        }
        self.data_relocs.truncate(cp.data_relocs);
        self.code_relocs.truncate(cp.code_relocs);
        self.code_reloc_sym_idx.truncate(cp.code_reloc_sym_idx);
        self.extern_data_relocs.truncate(cp.extern_data_relocs);
        self.pending_label_relocs.truncate(cp.pending_label_relocs);
        self.truncate_data(cp.data);
        // The records the truncation by offset keeps go by length.
        self.rewind_fields(cp.fields);
        // A block-scope static the parse defined is no object: its storage
        // went with the truncation, and a parse that follows names its own.
        for i in self.pending_block_static_syms.split_off(cp.block_statics) {
            self.symbols[i].defined_here = false;
            self.symbols[i].has_initializer = false;
        }
        self.rewind_jumps(cp.jumps);
        self.sink.rollback(cp.reported);
        // Last: a restored string literal re-records its boundary, which
        // has to land on the truncated list, above none of the stale ones
        // the truncation pops from its tail.
        self.restore_lex(cp.lex);
    }

    /// Fill a `{ ... }` struct or union initializer at `base`. An entry
    /// is designated (`.field = value`, C99 6.7.8p7) or positional, and a
    /// designator moves the running position to the field after the one
    /// it named (6.7.8p17).
    pub(super) fn collect_struct_initializer(
        &mut self,
        struct_id: usize,
        var_offset: i64,
    ) -> Result<(), C5Error> {
        self.collect_struct_initializer_t(
            struct_id,
            InitTarget::Data {
                base: var_offset as usize,
            },
        )
    }

    pub(super) fn collect_struct_initializer_t(
        &mut self,
        struct_id: usize,
        target: InitTarget,
    ) -> Result<(), C5Error> {
        self.with_nesting("initializer", |c| {
            c.collect_struct_initializer_inner_t(struct_id, target)
        })
    }

    /// Runtime struct initialization at `local_val + base`. With
    /// `braced` true an explicit `{ ... }` is consumed; with `braced`
    /// false the struct's fields are filled from a brace-elided flat
    /// list (C99 6.7.8p20). The single entry point for a local struct
    /// / struct-array element whose initializer isn't all constant.
    pub(super) fn emit_struct_runtime_at(
        &mut self,
        local_val: i64,
        base: i64,
        sid: usize,
        braced: bool,
    ) -> Result<(), C5Error> {
        let target = InitTarget::Runtime { local_val, base };
        if braced {
            self.collect_struct_initializer_t(sid, target)
        } else {
            self.fill_struct_fields_t(sid, target, false)
        }
    }

    fn collect_struct_initializer_inner_t(
        &mut self,
        struct_id: usize,
        target: InitTarget,
    ) -> Result<(), C5Error> {
        if let InitTarget::Data { base } = target
            && self.take_union_cast_init(struct_id, base)?
        {
            return Ok(());
        }
        if self.lex.tk != '{' {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "struct initializer must start with `{`",
            ));
        }
        self.next()?;
        self.restart_subobject(target, self.structs[struct_id].size);
        self.fill_struct_fields_t(struct_id, target, true)?;
        self.next()?; // consume `}`
        Ok(())
    }

    /// A brace-enclosed initializer initializes all of its subobject, the
    /// members it leaves out to zero (C17 6.7.9p21), and overrides what an
    /// earlier initializer gave a part of it (p19): the `bytes` bytes at
    /// `target` start over as zero ahead of the list.
    fn restart_subobject(&mut self, target: InitTarget, bytes: usize) {
        match target {
            InitTarget::Data { base } => {
                let end = (base + bytes).min(self.data.len());
                if base < end {
                    if self.init_reloc_in(base, end) {
                        self.clear_init_relocs_in(base, end);
                    }
                    self.data[base..end].fill(0);
                }
            }
            InitTarget::Runtime { base, .. } => self.restart_runtime_subobject(base, bytes as i64),
        }
    }

    /// [`Self::restart_subobject`] for a local: a zero fill where a staged
    /// store wrote into the subobject, which the object's own zero fill
    /// came before.
    pub(super) fn restart_runtime_subobject(&mut self, base: i64, bytes: i64) {
        use super::super::ast::{RuntimeInitElement, RuntimeInitValue};
        if bytes > 0
            && self
                .pending_local_runtime_elements
                .writes_into(base, base + bytes)
        {
            self.stage_runtime_store(RuntimeInitElement {
                offset: base,
                value: RuntimeInitValue::Zero { bytes },
                ty: Ty::Char as i64,
                bitfield: None,
            });
        }
    }

    /// Stage a store of the local being initialized.
    /// Member `idx` of `struct_id` at `target` is the one its initializer
    /// initializes, which a translation spells where `struct_id` is a union.
    fn zig_union_member(&mut self, target: InitTarget, struct_id: usize, idx: usize) {
        if let InitTarget::Runtime { base, .. } = target
            && self.zig.is_some()
            && self.structs[struct_id].is_union
        {
            let key = (base, struct_id as u32);
            self.pending_local_runtime_elements
                .unions
                .insert(key, idx as u32);
        }
    }

    /// [`Self::zig_union_member`] for each member step of designator list
    /// `d`, which names a member of the object at `target`.
    fn zig_union_steps(&mut self, d: &DesignatedSubobject, target: InitTarget) {
        for step in &d.steps {
            if let &DesignatorStep::Member { sid, idx, base } = step {
                self.zig_union_member(target.rebased(base), sid, idx);
            }
        }
    }

    pub(super) fn stage_runtime_store(&mut self, e: super::super::ast::RuntimeInitElement) {
        use super::super::ast::RuntimeInitValue;
        let bytes = match e.value {
            RuntimeInitValue::Copy { bytes, .. } | RuntimeInitValue::Zero { bytes } => bytes,
            RuntimeInitValue::Expr(_) => self.size_of_type(e.ty) as i64,
        };
        self.pending_local_runtime_elements.push(e, bytes);
    }

    /// A GNU cast to union `struct_id` as a constant initializer at `base`,
    /// `(union U)v`: the member of `v`'s type takes `v`, the rest stays
    /// zero. `false`, the cursor in place, for any other initializer.
    fn take_union_cast_init(&mut self, struct_id: usize, base: usize) -> Result<bool, C5Error> {
        if self.lex.tk != '(' || !self.structs[struct_id].is_union {
            return Ok(false);
        }
        let snap = self.mark_parse();
        let union_ty = struct_ty_for(struct_id);
        self.next()?;
        let cast = self.lex_is_type_start() && {
            let name = self.parse_const_type_name()?;
            let to = crate::badc_codegen::types::unqualified_object_ty(name.ty);
            self.accept(')')? && self.lex.tk != '{' && to == union_ty
        };
        if !cast {
            self.rewind_parse(snap.clone());
            return Ok(false);
        }
        let v = self.parse_const_expr_unary_val()?;
        let leaf = self.init_scalar_of(v)?;
        self.check_cast(union_ty, leaf.ty)?;
        let Some(m) = self.union_cast_member(union_ty, leaf.ty) else {
            return Err(self.compile_err(Code::INVALID_OPERANDS, "cast to a union of its own type"));
        };
        let size = self.size_of_type(m.ty);
        self.write_init_value(base + m.offset, size, leaf.value, leaf.reloc, m.ty)?;
        Ok(true)
    }

    /// Fill a (possibly multi-dimensional) array of structs from a brace
    /// list. `elem_ty` is the element struct type; `dims` lists the
    /// remaining dimensions, outermost first; `base` is the sub-array's
    /// data offset. Consumes the opening `{` through the matching `}`.
    /// Each entry may be positional, `[N] =`, `[lo ... hi] =` (the value
    /// re-parsed per index), a chained `[i][j]... =` naming a deeper
    /// sub-object, or a subscript run ending in a `.field` chain
    /// (C99 6.7.8p6/p7/p17-p21 with the GNU C range extension).
    pub(super) fn collect_struct_array_data(
        &mut self,
        elem_ty: i64,
        base: i64,
        dims: &[i64],
    ) -> Result<(), C5Error> {
        if self.lex.tk != '{' {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "array initializer must start with `{`",
            ));
        }
        self.next()?;
        self.with_nesting("initializer", |c| {
            c.collect_struct_array_entries(elem_ty, base, dims)
        })?;
        Ok(())
    }

    /// The entry loop of [`Self::collect_struct_array_data`], entered past
    /// the opening `{`; consumes through the matching `}`. Returns the
    /// one-past-the-highest flat element index the list initialized, for
    /// the deferred-size outer dimension (C99 6.7.8p22).
    pub(super) fn collect_struct_array_entries(
        &mut self,
        elem_ty: i64,
        base: i64,
        dims: &[i64],
    ) -> Result<i64, C5Error> {
        self.collect_struct_array_entries_braced(elem_ty, base, dims, true)
    }

    /// [`Self::collect_struct_array_entries`], plus the C99 6.7.9p20
    /// brace-elided form: a sub-array with no braces of its own takes as
    /// many entries as it holds from the enclosing list and leaves the
    /// rest, so the loop ends at its element count rather than at a `}`
    /// and consumes no closing brace.
    pub(super) fn collect_struct_array_entries_braced(
        &mut self,
        elem_ty: i64,
        base: i64,
        dims: &[i64],
        braced: bool,
    ) -> Result<i64, C5Error> {
        let sid = struct_id_of(elem_ty);
        let elem_size = self.size_of_type(elem_ty) as i64;
        let child = &dims[1..];
        let child_span: i64 = child.iter().product::<i64>().max(1);
        let stride = elem_size * child_span;
        let total = dims[0] * child_span;
        // Flat element cursor: a chained designator leaves it just past
        // the designated subobject, so a positional entry resumes there
        // (C99 6.7.8p17), at the outermost level whose row boundary the
        // cursor sits on. `high` tracks the extent for a deferred outer
        // dimension.
        let mut cursor: i64 = 0;
        let mut high: i64 = 0;
        while self.lex.tk != '}' && (braced || cursor < total) {
            if let Some((lo, hi, chain)) = self.take_struct_array_designator(dims[0])? {
                if chain && hi > lo {
                    // `[lo ... hi].field = v` replicates the member fill
                    // across the range, re-parsing the value per index.
                    if dims.len() != 1 {
                        return Err(self.compile_err(
                            Code::INVALID_INITIALIZER,
                            "`[lo ... hi].field` requires a single-dimension level",
                        ));
                    }
                    for e in lo..=hi {
                        let snap = self.lex.snapshot();
                        self.fill_element_field_designator(
                            sid,
                            elem_ty,
                            base + e * stride,
                            e == hi,
                        )?;
                        if e < hi {
                            self.restore_lex(snap);
                        }
                    }
                    cursor = (hi + 1) * child_span;
                } else if chain {
                    let end =
                        self.fill_struct_array_designated(elem_ty, base + lo * stride, child)?;
                    cursor = (end - base) / elem_size;
                } else if hi > lo {
                    for e in lo..=hi {
                        let snap = self.lex.snapshot();
                        let here = base + e * stride;
                        if child.is_empty() {
                            self.init_struct_array_element(sid, here)?;
                        } else {
                            self.collect_struct_array_data(elem_ty, here, child)?;
                        }
                        if e < hi {
                            self.restore_lex(snap);
                        }
                    }
                    cursor = (hi + 1) * child_span;
                } else {
                    let here = base + lo * stride;
                    if child.is_empty() {
                        self.init_struct_array_element(sid, here)?;
                    } else {
                        self.collect_struct_array_data(elem_ty, here, child)?;
                    }
                    cursor = (lo + 1) * child_span;
                }
                high = high.max(cursor);
                if !self.initializer_separator(!braced, cursor >= total)? {
                    break;
                }
                continue;
            }
            if cursor >= total {
                if braced {
                    self.drop_excess_initializers("array")?;
                }
                break;
            }
            // The rank a positional entry fills: the outermost level whose
            // row boundary the cursor sits on; mid-row it names a deeper
            // subobject, down to a single element.
            let level = (0..=child.len())
                .find(|&k| {
                    let s: i64 = child[k..].iter().product();
                    s > 0 && cursor % s == 0
                })
                .unwrap_or(child.len());
            let sub = &child[level..];
            let here = base + cursor * elem_size;
            if sub.is_empty() {
                self.init_struct_array_element(sid, here)?;
            } else if self.lex.tk == '{' {
                self.collect_struct_array_data(elem_ty, here, sub)?;
            } else {
                self.collect_struct_array_entries_braced(elem_ty, here, sub, false)?;
            }
            cursor += sub.iter().product::<i64>().max(1);
            high = high.max(cursor);
            if !self.initializer_separator(!braced, cursor >= total)? {
                break;
            }
        }
        if braced {
            self.next()?; // consume `}`
        }
        Ok(high)
    }

    /// Take an `[N]` / `[lo ... hi]` designator at the current level, the
    /// cursor left after the `]`. Returns `(lo, hi, chain)`: `chain` is true
    /// when the designator continues (`[..][..]` / `[..].field`) and the
    /// continuation plus its `=` and value are left for
    /// [`Self::fill_struct_array_designated`]; otherwise the `=` is consumed.
    fn take_struct_array_designator(
        &mut self,
        count: i64,
    ) -> Result<Option<(i64, i64, bool)>, C5Error> {
        if self.lex.tk != Token::Brak {
            return Ok(None);
        }
        let DesignatorSubscript { lo, hi, .. } =
            self.take_designator_subscript(DesignatorRule::Extent(count))?;
        self.expect_designator_close()?;
        if self.lex.tk == Token::Brak || self.lex.tk == Token::Dot {
            if hi > lo && self.lex.tk == Token::Brak {
                return Err(self.compile_err(
                    Code::INVALID_INITIALIZER,
                    "`[lo ... hi]` range cannot combine with a further subscript",
                ));
            }
            return Ok(Some((lo, hi, true)));
        }
        if self.lex.tk != Token::Assign {
            return Err(self.compile_err(Code::SYNTAX, "`=` expected after `[N]` designator"));
        }
        self.next()?; // `=`
        Ok(Some((lo, hi, false)))
    }

    /// Continue a designator chain below a consumed subscript: the
    /// sub-object at `at` has dimensions `dims_below` (empty for a single
    /// element). Further `[k]` steps descend; a `.field` chain resolves a
    /// member; the terminating `=` takes a value for the designated
    /// sub-object (C99 6.7.8p7). Returns the byte offset one past the
    /// designated sub-object, where a positional entry resumes (p17).
    fn fill_struct_array_designated(
        &mut self,
        elem_ty: i64,
        at: i64,
        dims_below: &[i64],
    ) -> Result<i64, C5Error> {
        let sid = struct_id_of(elem_ty);
        let elem_size = self.size_of_type(elem_ty) as i64;
        if self.lex.tk == Token::Brak {
            if dims_below.is_empty() {
                // Element-level `[k]` continues into an array member
                // (`[i][j].arr[k] = v` has a leading `.`; a direct `[k]`
                // on a struct element is invalid).
                return Err(self.compile_err(
                    Code::INVALID_INITIALIZER,
                    "`[` designator on a non-array element",
                ));
            }
            let n = self
                .take_designator_subscript(DesignatorRule::SingleIndex)?
                .lo;
            self.check_designator_extent(n, n, dims_below[0])?;
            self.expect_designator_close()?;
            let stride = elem_size * dims_below[1..].iter().product::<i64>().max(1);
            return self.fill_struct_array_designated(elem_ty, at + n * stride, &dims_below[1..]);
        }
        if self.lex.tk == Token::Dot {
            if !dims_below.is_empty() {
                return Err(self.compile_err(
                    Code::INVALID_INITIALIZER,
                    "`.field` designator requires indexing down to one element",
                ));
            }
            self.fill_element_field_designator(sid, elem_ty, at, true)?;
            return Ok(at + elem_size);
        }
        if self.lex.tk != Token::Assign {
            return Err(self.compile_err(Code::SYNTAX, "`=` expected after designator chain"));
        }
        self.next()?; // `=`
        if dims_below.is_empty() {
            self.init_struct_array_element(sid, at)?;
            Ok(at + elem_size)
        } else {
            self.collect_struct_array_data(elem_ty, at, dims_below)?;
            Ok(at + elem_size * dims_below.iter().product::<i64>().max(1))
        }
    }

    /// Non-destructive: the struct id named by a compound-literal cast
    /// `(T){ ... }` at the current position (possibly behind grouping
    /// parens), when `T` is a struct/union value type. `None` otherwise.
    /// The lexer is restored before returning.
    pub(super) fn peek_element_compound_literal_sid(&mut self) -> Result<Option<usize>, C5Error> {
        if self.lex.tk != '(' {
            return Ok(None);
        }
        let snap = self.lex.snapshot();
        loop {
            self.next()?; // consume `(`
            if self.lex.tk != '(' {
                break;
            }
        }
        // C99 6.7.7p1: a type-name is a specifier-qualifier-list, so
        // qualifiers may lead it without changing the type it names.
        while self.lex.tk == Token::TypeQual {
            self.next()?;
        }
        let sid = if self.lex.tk == Token::Struct as i64 || self.lex.tk == Token::Union as i64 {
            self.next()?;
            if self.lex.tk == Token::Id {
                let name = self.symbols[self.lex.curr_id_idx].name.clone();
                self.find_struct_id(&name)
            } else {
                None
            }
        } else if self.is_lex_typedef_name() {
            let ty = self.symbols[self.lex.curr_id_idx].type_;
            if is_struct_value_ty(ty) {
                Some(struct_id_of(ty))
            } else {
                None
            }
        } else {
            None
        };
        // A parenthesized type name opens a compound literal only when `{`
        // follows its `)`; before anything else it is a cast (C99 6.5.4),
        // which a vector type admits.
        let mut depth = 1u32;
        while sid.is_some() && depth > 0 && self.lex.tk != 0 {
            self.next()?;
            if self.lex.tk == '(' {
                depth += 1;
            } else if self.lex.tk == ')' {
                depth -= 1;
            }
        }
        if sid.is_some() {
            self.next()?;
        }
        let sid = sid.filter(|_| self.lex.tk == '{');
        self.restore_lex(snap);
        Ok(sid)
    }

    /// Initialize one struct array element at `here` from the current
    /// brace-list position. The element may be a braced initializer
    /// (`{ ... }`), a brace-elided flat run of field values (C99
    /// 6.7.8p20), or a whole-element compound literal `(T){ ... }` (C99
    /// 6.5.2.5) whose type names the element's own struct. A `(U){ ... }`
    /// naming a different type is the initializer of the element's first
    /// field under brace elision, so it is left for `fill_struct_fields`.
    /// (A by-value field cannot have the element's own struct type, so
    /// the type match is unambiguous.)
    pub(super) fn init_struct_array_element(
        &mut self,
        struct_id: usize,
        here: i64,
    ) -> Result<(), C5Error> {
        if self.measured_struct_value(struct_id)? {
            return Ok(());
        }
        if self.peek_element_compound_literal_sid()? == Some(struct_id) {
            self.skip_opt_compound_literal_cast()?;
            let close_parens = core::mem::take(&mut self.pending.compound_lit_close_parens);
            self.collect_struct_initializer(struct_id, here)?;
            for _ in 0..close_parens {
                self.accept(')')?;
            }
            return Ok(());
        }
        if self.lex.tk == '{' {
            self.collect_struct_initializer(struct_id, here)?;
        } else {
            self.fill_struct_fields(struct_id, here, false)?;
        }
        Ok(())
    }

    /// Whether a measuring fill took the next value whole as an expression
    /// of structure `sid`, which the fill parses itself.
    fn measured_struct_value(&mut self, sid: usize) -> Result<bool, C5Error> {
        if !self.measuring_init || !self.next_is_struct_value(sid)? {
            return Ok(false);
        }
        self.skip_init_element_value()?;
        Ok(true)
    }

    /// Whether the next initializer is an expression of structure `sid`
    /// (C99 6.7.8p13): one begun by a name, `*` or a `(` that does not
    /// open a compound literal.
    fn next_is_struct_value(&mut self, sid: usize) -> Result<bool, C5Error> {
        let starts = self.lex.tk == Token::Id || self.lex.tk == '(' || self.lex.tk == Token::MulOp;
        if !starts {
            return Ok(false);
        }
        if self.lex.tk == '(' && self.peek_element_compound_literal_sid()?.is_some() {
            return Ok(false);
        }
        let ty = self.peek_expr_type().unwrap_or(0);
        Ok(is_struct_value_ty(ty) && struct_id_of(ty) == sid)
    }

    /// The runtime twin of `init_struct_array_element`: fill one struct array
    /// element with non-constant values at `off` from the current brace-list
    /// position. Accepts a whole-element compound literal `(T){ ... }` (C99
    /// 6.5.2.5) naming the element's own type, a braced initializer, or a
    /// brace-elided flat run (6.7.8p20).
    pub(super) fn emit_struct_array_element_runtime(
        &mut self,
        local_val: i64,
        off: i64,
        sid: usize,
    ) -> Result<(), C5Error> {
        if self.peek_element_compound_literal_sid()? == Some(sid) {
            self.skip_opt_compound_literal_cast()?;
            let close_parens = core::mem::take(&mut self.pending.compound_lit_close_parens);
            self.emit_struct_runtime_at(local_val, off, sid, true)?;
            for _ in 0..close_parens {
                self.accept(')')?;
            }
        } else if self.lex.tk != '{' && is_vector_ty(&self.structs, struct_ty_for(sid)) {
            // C99 6.7.8p13 over the GNU C vector extension: an element of vector
            // type takes either a brace list of lanes or one compatible
            // whole-vector expression, which must not elide into the lanes.
            self.emit_array_leaf_runtime(local_val, off, struct_ty_for(sid))?;
        } else {
            let braced = self.lex.tk == '{';
            self.emit_struct_runtime_at(local_val, off, sid, braced)?;
        }
        Ok(())
    }

    /// C99 6.5.2.5: an initializer element may be written as a compound
    /// literal `(Type){ ... }`. When it appears as an aggregate member's
    /// value the cast type names the member's own type, so the `(Type)`
    /// prefix is redundant; consume it and leave the `{ ... }` for the
    /// brace path to handle as a nested initializer. Returns true when a
    /// cast was skipped. The lexer is restored when the `(` opens an
    /// ordinary parenthesised expression or a scalar cast instead.
    pub(super) fn skip_opt_compound_literal_cast(&mut self) -> Result<bool, C5Error> {
        self.pending.compound_lit_close_parens = 0;
        if self.lex.tk != '(' {
            return Ok(false);
        }
        let snap = self.mark_parse();
        // C99 6.5.1/6.5.2.5: a compound literal is a primary expression and
        // may be wrapped in grouping parentheses (`((T){...})`), a common
        // macro-body shape. Consume any leading grouping parens (a `(` not
        // immediately starting a type) before the cast; the matching close
        // parens are consumed by the aggregate-initializer dispatch after
        // the literal's brace list, via `compound_lit_close_parens`.
        let mut grouping: i64 = 0;
        loop {
            self.next()?; // consume `(`
            if self.lex_is_type_start() {
                break;
            }
            if self.lex.tk == '(' {
                grouping += 1;
                continue;
            }
            self.rewind_parse(snap);
            return Ok(false);
        }
        // Skip the balanced token run to the matching `)`. The type name
        // plus any abstract declarator (pointers, array brackets) is a
        // no-op here; only the following `{` decides a compound literal.
        let mut depth: i64 = 1;
        while depth > 0 && self.lex.tk != 0 {
            if self.lex.tk == '(' {
                depth += 1;
            } else if self.lex.tk == ')' {
                depth -= 1;
                if depth == 0 {
                    self.next()?; // consume the matching `)`
                    break;
                }
            }
            self.next()?;
        }
        if self.lex.tk == '{' {
            // C99 6.5.2.5p1: `( type-name ){ ... }` is a primary expression.
            // Elide the redundant `( type-name )` cast and let the brace list
            // fill the member in place only when the literal is the complete
            // value -- a terminator (`,`/`}`/`;`/`)`/`]` or end of input)
            // follows it and its grouping parens. When a postfix
            // (`.`/`->`/`[`/`(`/`++`/`--`) or an operator continues the
            // literal it is a sub-expression, so the whole run goes to the
            // expression parser instead. The `;` terminator matters because
            // this detector also fronts the outer literal of a declaration
            // initializer (`T v = (T){ ... };`).
            let at_brace = self.mark_parse();
            let mut brace_depth: i64 = 0;
            while self.lex.tk != 0 {
                if self.lex.tk == '{' {
                    brace_depth += 1;
                } else if self.lex.tk == '}' {
                    brace_depth -= 1;
                    if brace_depth == 0 {
                        self.next()?; // past the literal's closing `}`
                        break;
                    }
                }
                self.next()?;
            }
            for _ in 0..grouping {
                if self.lex.tk == ')' {
                    self.next()?;
                }
            }
            let complete = self.lex.tk == 0
                || self.lex.tk == ','
                || self.lex.tk == '}'
                || self.lex.tk == ';'
                || self.lex.tk == ')'
                || self.lex.tk == ']';
            if complete {
                self.rewind_parse(at_brace);
                self.pending.compound_lit_close_parens = grouping;
                return Ok(true);
            }
            self.rewind_parse(snap);
            return Ok(false);
        }
        self.rewind_parse(snap);
        Ok(false)
    }

    /// Write a flexible array member's static initializer (a GNU C
    /// extension over C99 6.7.2.1p18) at `field_base`, growing
    /// `self.data` to hold the trailing elements. The member's element
    /// type is `elem_ty`. The cursor is positioned at the member's
    /// initializer (a brace list, or a string literal for a char member)
    /// and is left at the following `,` / `}`.
    fn fill_flexible_array_member(
        &mut self,
        field_base: usize,
        (elem_ty, elem_fn): (i64, Option<(crate::badc_codegen::symbol::FnType, i64)>),
        inner_dims: &[i64],
    ) -> Result<(), C5Error> {
        let elem_size = self.size_of_type(elem_ty);
        let grow_to = |data: &mut alloc::vec::Vec<u8>, end: usize| {
            if data.len() < end {
                data.resize(end, 0);
            }
        };
        // Multi-dimensional struct flexible array member
        // (`struct S v[][M]`): each top-level entry is a row of `M`
        // structs. Grow the storage per row and fill each through the
        // shared struct-array walker; the measured count is the flat
        // element total, matching the one-dimensional struct case.
        if !inner_dims.is_empty() && self.lex.tk == '{' && is_struct_value_ty(elem_ty) {
            self.next()?; // outer `{`
            let row_span: usize = inner_dims.iter().map(|&d| d as usize).product();
            let row_bytes = row_span * elem_size;
            let mut row: i64 = 0;
            let mut rows: i64 = 0;
            while self.lex.tk != '}' {
                if let Some((lo, hi, chain)) = self.take_struct_array_designator(i64::MAX)? {
                    if chain {
                        return Err(self.compile_err(
                            Code::UNSUPPORTED,
                            "designator chain on a flexible-array row is not supported",
                        ));
                    }
                    for e in lo..=hi {
                        let snap = self.lex.snapshot();
                        let here = field_base + e as usize * row_bytes;
                        grow_to(&mut self.data, here + row_bytes);
                        self.collect_struct_array_data(elem_ty, here as i64, inner_dims)?;
                        if e < hi {
                            self.restore_lex(snap);
                        }
                    }
                    row = hi + 1;
                } else {
                    let here = field_base + row as usize * row_bytes;
                    grow_to(&mut self.data, here + row_bytes);
                    self.collect_struct_array_data(elem_ty, here as i64, inner_dims)?;
                    row += 1;
                }
                rows = rows.max(row);
                self.list_separator('}', "initializer")?;
            }
            self.next()?; // consume `}`
            self.flex_array_measured_count = Some(rows as usize * row_span);
            return Ok(());
        }
        // Multi-dimensional flexible array member (`T v[][M]`): each
        // element of the flexible outer dimension is itself a sub-array.
        // The general array collector fills a brace list of arbitrary rank,
        // zero-padding short rows (C99 6.7.8p21); write its flat leaves into
        // the member and record the scalar-leaf count the enclosing object
        // uses to size its tail (bytes = count * sizeof(base element)).
        if !inner_dims.is_empty() && self.lex.tk == '{' && !(is_struct_value_ty(elem_ty)) {
            self.pending.init_inner_dims = inner_dims.to_vec();
            let elems = self.collect_array_initializer(elem_ty, elem_fn)?;
            grow_to(&mut self.data, field_base + elems.len() * elem_size);
            self.write_array_init_into_data(field_base as i64, elem_ty, &elems)?;
            self.flex_array_measured_count = Some(elems.len());
            return Ok(());
        }
        if inner_dims.is_empty()
            && let Some(lit) = self.take_string_init(elem_ty)?
        {
            // A flexible array member has no declared bound, so the copy is
            // the literal plus its terminator; the count sizes the object's
            // tail. An embedded NUL is one of the copied elements.
            let count = lit.elem_count(None);
            grow_to(&mut self.data, field_base + count * lit.elem_bytes);
            self.write_string_init(field_base, &lit, count, elem_ty)?;
            self.flex_array_measured_count = Some(count);
            return Ok(());
        }
        if self.lex.tk != '{' {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "flexible array member initializer must be a brace list or string",
            ));
        }
        self.next()?;
        let elem_is_struct = is_struct_value_ty(elem_ty);
        let mut idx = 0usize;
        let mut count = 0usize;
        while self.lex.tk != '}' {
            // C99 6.7.8p7 array designator `[index] = value` (or the GNU C
            // range form `[lo ... hi]`): set the element the
            // value fills; a positional element continues after it.
            let mut range_hi = idx;
            if self.lex.tk == Token::Brak {
                let sub = self.take_designator_subscript(DesignatorRule::Ordered)?;
                self.expect_designator_close()?;
                self.expect_designator_assign()?;
                idx = sub.lo as usize;
                range_hi = sub.hi as usize;
            }
            if elem_is_struct {
                let here = field_base + idx * elem_size;
                grow_to(&mut self.data, here + elem_size);
                self.init_struct_array_element(struct_id_of(elem_ty), here as i64)?;
            } else {
                let InitLeaf { value, reloc, .. } =
                    self.parse_init_leaf_for_bits(elem_ty, 0, &elem_fn)?;
                for i in idx..=range_hi {
                    let here = field_base + i * elem_size;
                    grow_to(&mut self.data, here + elem_size);
                    self.write_init_value(here, elem_size, value, reloc, elem_ty)?;
                }
            }
            idx = range_hi + 1;
            count = count.max(idx);
            self.list_separator('}', "initializer")?;
        }
        self.next()?; // consume `}`
        self.flex_array_measured_count = Some(count);
        Ok(())
    }

    /// Fill the fields of a struct from the current brace-list position.
    /// With `braced` true the caller has already consumed the opening
    /// `{` and consumes the matching `}` after this returns; the loop
    /// runs until that `}`. With `braced` false (C99 6.7.8p20 brace
    /// elision) there is no enclosing `{ }`: the loop returns as soon as
    /// every field is filled, leaving the remaining initializers for the
    /// surrounding aggregate's next sub-object.
    pub(super) fn fill_struct_fields(
        &mut self,
        struct_id: usize,
        var_offset: i64,
        braced: bool,
    ) -> Result<(), C5Error> {
        self.fill_struct_fields_t(
            struct_id,
            InitTarget::Data {
                base: var_offset as usize,
            },
            braced,
        )
    }

    pub(super) fn fill_struct_fields_t(
        &mut self,
        struct_id: usize,
        target: InitTarget,
        braced: bool,
    ) -> Result<(), C5Error> {
        if let InitTarget::Data { base } = target
            && !braced
            && self.take_union_cast_init(struct_id, base)?
        {
            return Ok(());
        }
        self.fill_struct_fields_from(struct_id, target, braced, 0)
    }

    /// [`Self::fill_struct_fields_t`] from member `start` on.
    fn fill_struct_fields_from(
        &mut self,
        struct_id: usize,
        target: InitTarget,
        braced: bool,
        start: usize,
    ) -> Result<(), C5Error> {
        let var_offset = target.base();
        let n_fields = self.structs[struct_id].fields.len();
        let mut pos: usize = start;
        let mut items = 0usize;
        while self.lex.tk != '}' && (braced || pos < n_fields) {
            // Designator?
            let designated = self.lex.tk == Token::Dot;
            if !designated && self.structs[struct_id].designated_init {
                let text = format!(
                    "positional initialization of a member of struct {}, declared with \
                     `designated_init`",
                    self.structs[struct_id].name
                );
                self.warn_at(Code::DESIGNATED_INIT, self.site(), text);
            }
            // C99 6.7.8p2, p17: a union holds one object to initialize,
            // so a positional initializer after the list's first item
            // names nothing; a designated one overrides (p19).
            if !designated && items > 0 && self.structs[struct_id].is_union {
                if braced {
                    self.drop_excess_initializers("union")?;
                }
                break;
            }
            items += 1;
            let field_idx = if self.lex.tk == Token::Dot {
                self.next()?;
                if self.lex.tk != Token::Id {
                    return Err(self.compile_err(Code::SYNTAX, "field name expected after `.`"));
                }
                let field_name = self.symbols[self.lex.curr_id_idx].name.clone();
                self.next()?;
                let outer_idx = self.structs[struct_id]
                    .fields
                    .iter()
                    .position(|f| f.name == field_name)
                    .ok_or_else(|| {
                        self.compile_err(
                            Code::UNDECLARED_IDENTIFIER,
                            format!(
                                "struct {} has no field {}",
                                self.structs[struct_id].name, field_name
                            ),
                        )
                    })?;
                // C99 6.7.8p7: a designator list may be a chain of
                // `.member` and `[index]` steps. `.outer.inner = v`
                // is equivalent to `.outer = { .inner = v }`. Walk
                // the chain to the final member, then initialize it
                // through the shared member dispatch so a char-array
                // member takes a string literal (6.7.8p14) and a
                // bitfield merges into its unit, exactly as when the
                // member is named directly. Falls through to the
                // single-level path when no extra steps follow.
                if self.lex.tk == Token::Dot || self.lex.tk == Token::Brak {
                    self.zig_union_member(target, struct_id, outer_idx);
                    let outer = self.structs[struct_id].fields[outer_idx].clone();
                    let chain_base = (var_offset as usize) + outer.offset;
                    self.fill_member_designator_chain_t(struct_id, &outer, chain_base, target)?;
                    pos = self.positional_next(struct_id, outer_idx);
                    if !self.initializer_separator(!braced, pos >= n_fields)? {
                        break;
                    }
                    continue;
                }
                if self.lex.tk != Token::Assign {
                    return Err(self.compile_err(
                        Code::SYNTAX,
                        format!("`=` expected after `.{field_name}` designator"),
                    ));
                }
                self.next()?;
                outer_idx
            } else {
                pos
            };
            if field_idx >= self.structs[struct_id].fields.len() {
                let kind = if self.structs[struct_id].is_union {
                    "union"
                } else {
                    "struct"
                };
                if braced {
                    self.drop_excess_initializers(kind)?;
                }
                break;
            }
            self.zig_union_member(target, struct_id, field_idx);
            let field = self.structs[struct_id].fields[field_idx].clone();
            let field_base = (var_offset as usize) + field.offset;
            // A member value written as a compound literal `(Type){ ... }`
            // (C99 6.5.2.5) that names the member's own type is dropped so
            // the brace paths below initialize the member in place. A
            // pointer member instead stores the ADDRESS of the literal
            // (`.fields = (const T[]){ ... }`, a common table-descriptor
            // shape); there the cast carries
            // the literal's type, so leave it for the scalar leaf to consume
            // via `parse_constant_init_value`.
            if is_pointer_ty(field.ty) || struct_ptr_depth(field.ty) > 0 {
                self.pending.compound_lit_close_parens = 0;
            } else {
                self.skip_opt_compound_literal_cast()?;
            }
            let close_parens = core::mem::take(&mut self.pending.compound_lit_close_parens);
            // C11 6.7.2.1p13 makes the members of an anonymous aggregate
            // members of the enclosing one, and C99 6.7.9p17 gives the
            // anonymous aggregate its own brace level. The promoted run
            // mirrors the inner aggregate's field list one-to-one, so the
            // brace initializes an object of that type at the member's
            // offset -- which handles union alternatives, designators and
            // any nesting depth through the ordinary struct path. Without
            // the brace the object takes its members from this list (p20),
            // and in a union it is the one member initialized (p17).
            // Skipped for a field reached by an explicit `.name`
            // designator: the brace then belongs to that member's own type.
            if !designated && let Some(m) = self.anon_member_starting_at(struct_id, field_idx) {
                let inner = target.rebased((var_offset as usize + m.offset) as i64);
                let elided = self.lex.tk != '{';
                if elided {
                    self.fill_struct_fields_t(m.inner, inner, false)?;
                } else {
                    self.collect_struct_initializer_t(m.inner, inner)?;
                }
                pos = m.first as usize + m.count as usize;
                for _ in 0..close_parens {
                    self.accept(')')?;
                }
                let complete = (elided && self.structs[struct_id].is_union) || pos >= n_fields;
                if !self.initializer_separator(!braced, complete)? {
                    break;
                }
                continue;
            }
            // A `T v[0]` member ahead of the last one is a zero-storage
            // position marker, not the aggregate's flexible array member.
            // It has no subobject to initialize and shares its offset with
            // the member after it, so its element is consumed and dropped
            // rather than written.
            if field.array_size < 0 && !self.is_flexible_array_member(struct_id, field_idx) {
                let data_snap = self.data.len();
                self.skip_init_element_value()?;
                self.truncate_data(data_snap);
                for _ in 0..close_parens {
                    self.accept(')')?;
                }
                pos = field_idx + 1;
                if !self.initializer_separator(!braced, pos >= n_fields)? {
                    break;
                }
                continue;
            }
            // Flexible array member (`T v[]`, array_size == -1) with a
            // static initializer. C99 6.7.2.1p18 forbids initializing a
            // FAM, but GNU C accepts it for a top-level object,
            // laying the object out as if the member were a fixed array
            // sized to the initializer. Such an object cannot be nested
            // (6.7.2.1: a FAM-bearing struct is not a member or array
            // element), so its storage is the last region in `self.data`;
            // the trailing element bytes extend the tail beyond the fixed
            // struct size reserved by the caller, so grow `self.data` as
            // each element is written.
            if field.array_size < 0 {
                if target.is_runtime() {
                    return Err(self.compile_err(
                        Code::UNSUPPORTED,
                        "non-constant flexible array member initializer not yet supported",
                    ));
                }
                let inner_dims: Vec<i64> = field
                    .array_dims
                    .get(1..)
                    .map(|s| s.to_vec())
                    .unwrap_or_default();
                let elem = (field.ty, self.field_elem_fn_type(&field));
                self.fill_flexible_array_member(field_base, elem, &inner_dims)?;
                pos = field_idx + 1;
                if !self.initializer_separator(!braced, pos >= n_fields)? {
                    break;
                }
                continue;
            }
            // A brace-elided first field may take a whole struct value
            // by copy (Runtime only); when it does, the object is filled.
            let first_elided = !braced && field_idx == 0 && field.offset == 0;
            let whole_object_done =
                self.fill_member_value_t(struct_id, &field, target, field_base, first_elided)?;
            // Consume the grouping `)` that wrapped a parenthesized
            // compound literal element (`((T){...})`), counted while the
            // cast was stripped above.
            for _ in 0..close_parens {
                self.accept(')')?;
            }
            if whole_object_done {
                return Ok(());
            }
            pos = self.positional_next(struct_id, field_idx);
            // C99 6.7.8p17: without designators a union takes a single
            // initializer, for its first named member; in a brace-elided
            // context stop there rather than consuming values meant for
            // the surrounding aggregate's next members.
            let complete = self.structs[struct_id].is_union || pos >= n_fields;
            if !self.initializer_separator(!braced, complete)? {
                break;
            }
        }
        Ok(())
    }

    /// The anonymous member whose promoted run starts at `field_idx`, if
    /// any, searched through the nested records (each promotion level
    /// keeps its own), with `first` and `offset` rebased to `struct_id`.
    /// The outermost run starting there wins: its brace opens first, and
    /// deeper levels open through its own initializer. A run with no
    /// fields of its own has nothing to initialize and shares its start
    /// with the entry after it, so it is not one.
    fn anon_member_starting_at(&self, struct_id: usize, field_idx: usize) -> Option<AnonMember> {
        let mut agg = struct_id;
        let mut first_base = 0usize;
        let mut offset_base = 0usize;
        loop {
            let runs = &self.structs[agg].anon_members;
            if let Some(m) = runs
                .iter()
                .copied()
                .find(|m| m.count > 0 && first_base + m.first as usize == field_idx)
            {
                return Some(AnonMember {
                    first: (first_base + m.first as usize) as u32,
                    offset: offset_base + m.offset,
                    ..m
                });
            }
            let m = runs.iter().copied().find(|m| {
                let start = first_base + m.first as usize;
                m.count > 0 && field_idx > start && field_idx < start + m.count as usize
            })?;
            first_base += m.first as usize;
            offset_base += m.offset;
            agg = m.inner;
        }
    }

    /// The positional cursor after filling field `i` of `struct_id`.
    /// C99 6.7.9p17: a union takes one initializer, so once the alternative
    /// holding `i` is complete the rest of the union is skipped -- its
    /// members share the same storage. Anonymous members nest, so the test
    /// runs from the innermost aggregate holding `i` out to `struct_id`.
    fn positional_next(&self, struct_id: usize, i: usize) -> usize {
        // (aggregate, index of its first field, index one past its last)
        let mut levels = alloc::vec![(struct_id, 0usize, self.structs[struct_id].fields.len())];
        while let Some(&(agg, base, _)) = levels.last() {
            let Some(m) = self.structs[agg].anon_members.iter().copied().find(|m| {
                let start = base + m.first as usize;
                m.count > 0 && i >= start && i < start + m.count as usize
            }) else {
                break;
            };
            let start = base + m.first as usize;
            levels.push((m.inner, start, start + m.count as usize));
        }
        let mut pos = i + 1;
        for k in (0..levels.len()).rev() {
            let (agg, _, end) = levels[k];
            // The direct member of `agg` holding `i` ends where the next
            // level down ends, or at `i` itself for a plain field.
            let member_end = levels.get(k + 1).map_or(i + 1, |&(_, _, e)| e);
            if pos < member_end {
                break;
            }
            if self.structs[agg].is_union {
                pos = end;
            }
        }
        pos
    }

    /// Initialize one member at `field_base`, dispatching on its shape:
    /// a char array from a string literal (C99 6.7.8p14), an array or a
    /// nested struct / union from a brace list or a brace-elided flat
    /// run (6.7.8p20), a bitfield through its storage unit, or a scalar
    /// from one constant expression. Shared by the positional walk and
    /// the nested-designator path, so `.outer.inner = value` takes the
    /// same shapes as a directly named member.
    ///
    /// Returns `true` when a whole-object copy -- a brace-elided struct
    /// value filling the first field -- consumed the enclosing object,
    /// so the field walk must stop. `first_elided` marks the position
    /// where such a copy is legal (`!braced && field_idx == 0`).
    fn fill_member_value_t(
        &mut self,
        struct_id: usize,
        field: &crate::badc_codegen::types::StructField,
        target: InitTarget,
        field_base: usize,
        first_elided: bool,
    ) -> Result<bool, C5Error> {
        if let InitTarget::Runtime { local_val, .. } = target {
            return self.fill_member_value_runtime(
                struct_id,
                field,
                local_val,
                field_base as i64,
                first_elided,
            );
        }
        // C99 6.7.8p14: a string fills a one-dimensional member; braces take the list.
        let row = field.array_dims.last().map_or(field.array_size, |&d| d) as usize;
        if field.array_size > 0
            && field.inner_array_size == 0
            && self.lex.tk != '{'
            && let Some(lit) = self.take_string_init(field.ty)?
        {
            self.warn_string_overrun(&lit, row);
            self.write_string_init(field_base, &lit, row, field.ty)?;
        } else if field.array_size > 0 && self.lex.tk == '{' {
            // C99 6.7.8p21: a brace-enclosed initializer for the array
            // member initializes every element; positions not named by a
            // designator -- and any value left by an overridden duplicate
            // initializer (6.7.8p19) -- are set to zero. Clear the member's
            // region, then fill through the shared array walkers, which
            // handle arbitrary rank, designator chains, ranges, and (for
            // char rows) string literals.
            let elem_size = self.size_of_type(field.ty);
            let region = elem_size * field.array_size as usize;
            if self.init_reloc_in(field_base, field_base + region) {
                self.clear_init_relocs_in(field_base, field_base + region);
            }
            for b in &mut self.data[field_base..field_base + region] {
                *b = 0;
            }
            if self.is_traversable_aggregate_ty(field.ty) {
                let dims: Vec<i64> = if field.array_dims.len() >= 2 {
                    field.array_dims.clone()
                } else {
                    alloc::vec![field.array_size]
                };
                self.collect_struct_array_data(field.ty, field_base as i64, &dims)?;
            } else {
                self.pending.init_inner_dims = field.array_dims.get(1..).unwrap_or(&[]).to_vec();
                self.pending.init_target_array_size = field.array_size;
                let elem_fn = self.field_elem_fn_type(field);
                let elements = self.collect_array_initializer(field.ty, elem_fn)?;
                if elements.len() as i64 > field.array_size {
                    return Err(self.member_excess_err(struct_id, field));
                }
                self.write_array_init_into_data(field_base as i64, field.ty, &elements)?;
            }
        } else if field.array_size > 0 {
            // C99 6.7.8p20 "implicit braces removed": a flat
            // value list inside a struct initializer can fill
            // an array field directly, without nested braces.
            // Absorb up to `array_size` values from the
            // surrounding brace list; the outer struct loop
            // then advances to the next field on the
            // following `,`. A canonical instance is
            //   struct { unsigned char c[4]; } v = { 1,2,3,4 };
            // where the inner array's brace pair is elided.
            let elem_size = self.size_of_type(field.ty);
            let mut idx: usize = 0;
            while (idx as i64) < field.array_size && self.lex.tk != '}' {
                let here = field_base + idx * elem_size;
                // An aggregate element takes its own members from the same
                // list, its braces elided too; a string fills a row.
                if self.is_traversable_aggregate_ty(field.ty) {
                    self.init_struct_array_element(struct_id_of(field.ty), here as i64)?;
                    idx += 1;
                } else if field.inner_array_size != 0
                    && idx.is_multiple_of(row)
                    && let Some(lit) = self.take_string_init(field.ty)?
                {
                    self.warn_string_overrun(&lit, row);
                    self.write_string_init(here, &lit, row, field.ty)?;
                    idx += row;
                } else {
                    let InitLeaf { value, reloc, .. } = self.parse_init_leaf_for(field.ty)?;
                    self.write_init_value(here, elem_size, value, reloc, field.ty)?;
                    idx += 1;
                }
                if !self.initializer_separator(true, idx as i64 >= field.array_size)? {
                    break;
                }
            }
        } else if self.is_traversable_aggregate_ty(field.ty) {
            let nested_sid = struct_id_of(field.ty);
            if self.lex.tk == '{' {
                self.collect_struct_initializer(nested_sid, field_base as i64)?;
            } else if !self.measured_struct_value(nested_sid)? {
                // C99 6.7.8p20: a nested aggregate field's braces may be
                // elided, filling its members from the surrounding flat
                // list. Mirrors the array-of-struct element path. For a
                // union the recursion converts and stores one value into
                // the first named member (6.7.8p17) and returns.
                self.fill_struct_fields(nested_sid, field_base as i64, false)?;
            }
        } else if field.bit_width > 0 {
            // Bitfield brace-initializer entry. C99 6.7.8 says
            // the initializer's value is converted to the
            // bitfield's type as if assigned. A naive
            // `write_init_value(field_base, sizeof(base), value)`
            // would clobber every other bitfield sharing the
            // same storage unit -- adjacent fields in the same
            // brace list each rewrite the entire unit. Merge
            // the bitfield's bits into the existing storage
            // unit instead.
            let InitLeaf { value, reloc, .. } =
                self.parse_init_leaf_for_bits(field.ty, field.bit_width, &None)?;
            if !matches!(
                self.init_reloc_for(reloc, field.ty)?,
                InitElemReloc::None | InitElemReloc::FloatBits
            ) {
                return Err(self.compile_err(
                    Code::CONSTANT_EXPRESSION,
                    "an address constant does not fit a bit-field",
                ));
            }
            // C99 6.7.9p11 initializes as if by assignment, so the value
            // converts to the member's declared type first. The mask
            // below expresses that for an integer field but not for a
            // floating source (C99 6.3.1.4) or a `_Bool` field (6.3.1.2).
            let value = self.to_storage_bits(value, reloc, field.ty);
            // C99 6.7.2.1p11: only the field's bits change, which lie in
            // its storage unit, up to 17 bytes from `field_base`.
            let bits = value as u128 & super::super::ast::bitfield_slice_mask(field.bit_width, 0);
            for i in 0..field.bit_width as usize {
                let at = field.bit_offset as usize + i;
                let byte = &mut self.data[field_base + at / 8];
                let set = 1u8 << (at % 8);
                *byte = if bits >> i & 1 != 0 {
                    *byte | set
                } else {
                    *byte & !set
                };
            }
        } else {
            // C99 6.7.9p11: a scalar member's initializer may be
            // enclosed in braces (`{ .field = { expr } }`); strip a
            // single wrapper, matching the runtime scalar path.
            let braced_scalar = self.lex.tk == '{';
            if braced_scalar {
                self.next()?;
            }
            let field_fn = self.field_fn_type(field);
            let InitLeaf { value, reloc, .. } =
                self.parse_init_leaf_for_bits(field.ty, 0, &field_fn)?;
            let field_size = self.size_of_type(field.ty);
            self.write_init_value(field_base, field_size, value, reloc, field.ty)?;
            if braced_scalar {
                self.accept(',')?;
                if self.lex.tk != '}' {
                    self.drop_excess_initializers("scalar")?;
                }
                self.next()?; // consume `}`
            }
        }
        Ok(false)
    }

    /// Runtime leaf for one struct member: evaluates the initializer
    /// as an assignment-expression and records the store element(s).
    /// Handles a narrow-string char-array member, a braced nested
    /// aggregate (via the shared traversal), a whole-object struct
    /// copy at a brace-elided first field (returns `true`), and the
    /// scalar / pointer leaf. Wide strings, non-char arrays, flexible
    /// array members, and bitfields aren't modeled yet.
    fn fill_member_value_runtime(
        &mut self,
        struct_id: usize,
        field: &crate::badc_codegen::types::StructField,
        local_val: i64,
        field_base: i64,
        first_elided: bool,
    ) -> Result<bool, C5Error> {
        // A bitfield member falls through to the scalar leaf below (its
        // value parses like any scalar); the element it records is tagged
        // with the bitfield descriptor so the walker emits a
        // read-modify-write of the storage unit instead of a full store.
        // At a brace-elided first array field, a value of the enclosing
        // structure's type is the whole object's, which the leaf copies.
        let whole = first_elided
            && field.array_size > 0
            && self.lex.tk != '{'
            && self.next_is_struct_value(struct_id)?;
        if field.array_size > 0 && !whole {
            // C99 6.7.8p14: a string fills a one-dimensional member, a store each.
            if field.inner_array_size == 0
                && let Some(lit) = self.take_string_init(field.ty)?
            {
                let n = field.array_size as usize;
                self.warn_string_overrun(&lit, n);
                self.push_string_init_stores(field_base, &lit, n, field.ty);
                return Ok(false);
            }
            // C99 6.7.8p13: an array member initialized by a brace list of
            // non-constant elements, or that same list with the member's
            // braces elided into the enclosing struct's list (6.7.8p20).
            // The struct slot is already zero-seeded, so positions left
            // unwritten stay zero (6.7.8p21). Route through the runtime
            // local-array filler at the member's byte offset.
            let elem_size = self.size_of_type(field.ty) as i64;
            let inner_dim = field.inner_array_size;
            if self.lex.tk == '{' {
                let inner: &[i64] = if inner_dim > 0 {
                    core::slice::from_ref(&inner_dim)
                } else {
                    &[]
                };
                self.emit_local_array_init_runtime(
                    local_val,
                    field_base,
                    (field.ty, self.field_elem_fn_type(field)),
                    field.array_size,
                    inner,
                    "<array member>",
                )?;
            } else {
                let rows = (inner_dim > 0)
                    .then(|| field.array_dims.last().copied())
                    .flatten();
                self.fill_array_leaves_runtime(
                    local_val,
                    field_base,
                    (field.array_size, rows),
                    field.ty,
                    elem_size,
                )?;
            }
            return Ok(false);
        }
        // A nested aggregate member initialized by a brace list (or a
        // compound literal naming its type) recurses through the shared
        // traversal at the member's offset (C99 6.7.8p13).
        if self.is_traversable_aggregate_ty(field.ty) && self.lex.tk == '{' {
            self.collect_struct_initializer_t(
                struct_id_of(field.ty),
                InitTarget::Runtime {
                    local_val,
                    base: field_base,
                },
            )?;
            return Ok(false);
        }
        // C99 6.7.8p20: a value that is not of the member's own type (p13),
        // nor of the enclosing one at an elided first member, fills the
        // member's fields from the surrounding list.
        if self.is_traversable_aggregate_ty(field.ty)
            && !self.next_is_struct_value(struct_id_of(field.ty))?
            && !(first_elided && self.next_is_struct_value(struct_id)?)
        {
            self.emit_struct_runtime_at(local_val, field_base, struct_id_of(field.ty), false)?;
            return Ok(false);
        }
        // Scalar / pointer leaf, or a whole-object struct copy.
        self.emit_lea(local_val);
        if field_base > 0 {
            self.ast_psh();
            self.emit_imm(field_base);
            self.ast_binop(crate::badc_codegen::ir::BinOp::Add);
        }
        self.ast_psh();
        // C99 6.7.9p11: a scalar member's initializer may be enclosed
        // in braces; strip a single wrapper as the constant path does.
        let braced_scalar = self.lex.tk == '{';
        if braced_scalar {
            self.next()?;
        }
        let at = self.site();
        self.expr(Token::Assign as i64)?;
        if braced_scalar {
            self.accept(',')?;
            if self.lex.tk != '}' {
                self.drop_excess_initializers("scalar")?;
            }
            self.next()?; // consume `}`
        }
        // C99 6.7.9p13: a brace-elided first field taking an expression
        // of the enclosing struct's own type is a whole-object copy, not
        // elision into the first scalar field. Copy the bytes and stop.
        if first_elided && is_struct_value_ty(self.ty) && struct_id_of(self.ty) == struct_id {
            let value = self.ast_acc;
            let elem_ty = self.ty;
            self.ast_assign();
            if let Some(value) = value {
                self.stage_runtime_store(super::super::ast::RuntimeInitElement {
                    offset: field_base,
                    value: super::super::ast::RuntimeInitValue::Expr(value),
                    ty: elem_ty,
                    bitfield: None,
                });
            }
            return Ok(true);
        }
        // C99 6.7.8p13: a struct member may be initialized by a single
        // compatible struct expression (copied); a scalar value would be
        // brace elision into its sub-fields, which this path can't model.
        if self.is_traversable_aggregate_ty(field.ty) && !(is_struct_value_ty(self.ty)) {
            return Err(self.compile_err(
                Code::UNSUPPORTED,
                "brace elision into a non-constant struct member is not supported",
            ));
        }
        let field_fn = self.field_fn_type(field);
        self.check_initializer_expr_to((field.ty, &field_fn), field.bit_width, at)?;
        self.convert_assign_rhs(field.ty);
        let field_ast = self.ast_acc;
        self.ast_assign();
        if let Some(value) = field_ast {
            // A bitfield member records its storage-unit descriptor so the
            // walker read-modify-writes the unit; a regular scalar stores
            // full-width.
            let bitfield = if field.bit_width > 0 {
                Some(super::super::ast::BitfieldDesc {
                    bit_offset: field.bit_offset as u8,
                    bit_width: field.bit_width as u8,
                    unit_size: field.bit_unit_size,
                    // C99 6.2.5p2: `_Bool` holds only 0 or 1, so a
                    // `_Bool` field is unsigned even at width 1.
                    signed: !is_unsigned_ty(field.ty) && !is_bool_ty(field.ty),
                    ty: field.ty,
                })
            } else {
                None
            };
            self.stage_runtime_store(super::super::ast::RuntimeInitElement {
                offset: field_base,
                value: super::super::ast::RuntimeInitValue::Expr(value),
                ty: field.ty,
                bitfield,
            });
        }
        Ok(false)
    }

    /// Initialize one scalar / pointer leaf of type `ty` at target
    /// offset `at` (an absolute `self.data` index for `Data`, a byte
    /// offset relative to `local_val` for `Runtime`) from the current
    /// initializer position. The `Data` arm folds a constant leaf and
    /// stages its bytes; the `Runtime` arm evaluates the leaf as an
    /// assignment-expression and records a runtime store element.
    pub(super) fn init_leaf_scalar(
        &mut self,
        target: InitTarget,
        at: i64,
        leaf: (i64, &Option<(crate::badc_codegen::symbol::FnType, i64)>),
    ) -> Result<(), C5Error> {
        let ty = leaf.0;
        // C99 6.7.9p11: a scalar member's initializer may be enclosed
        // in braces; strip a single wrapper on either target path.
        let braced_scalar = !self.is_traversable_aggregate_ty(ty) && self.lex.tk == '{';
        if braced_scalar {
            self.next()?;
        }
        let r = self.init_leaf_scalar_value(target, at, leaf);
        if braced_scalar && r.is_ok() {
            self.accept(',')?;
            if self.lex.tk != '}' {
                self.drop_excess_initializers("scalar")?;
            }
            self.next()?; // consume `}`
        }
        r
    }

    fn init_leaf_scalar_value(
        &mut self,
        target: InitTarget,
        at: i64,
        (ty, target_fn): (i64, &Option<(crate::badc_codegen::symbol::FnType, i64)>),
    ) -> Result<(), C5Error> {
        match target {
            InitTarget::Data { .. } => {
                let InitLeaf { value, reloc, .. } =
                    self.parse_init_leaf_for_bits(ty, 0, target_fn)?;
                let size = self.size_of_type(ty);
                self.write_init_value(at as usize, size, value, reloc, ty)?;
                Ok(())
            }
            InitTarget::Runtime { local_val, .. } => {
                self.emit_lea(local_val);
                if at > 0 {
                    self.ast_psh();
                    self.emit_imm(at);
                    self.ast_binop(crate::badc_codegen::ir::BinOp::Add);
                }
                self.ast_psh();
                // Assignment precedence: a `,` between entries is the
                // list delimiter, not a comma operator.
                let site = self.site();
                self.expr(Token::Assign as i64)?;
                // C99 6.7.9p11: convert as in assignment (integer leaf
                // of a floating member rounds through IEEE-754).
                if target_fn.is_some() {
                    self.check_initializer_expr_to((ty, target_fn), 0, site)?;
                } else {
                    self.check_initializer_expr(ty, 0, site)?;
                }
                self.convert_assign_rhs(ty);
                let v = self.ast_acc;
                self.ast_assign();
                if let Some(value) = v {
                    self.stage_runtime_store(super::super::ast::RuntimeInitElement {
                        offset: at,
                        value: super::super::ast::RuntimeInitValue::Expr(value),
                        ty,
                        bitfield: None,
                    });
                }
                Ok(())
            }
        }
    }

    /// Emit one runtime scalar store `local[off] = expr` for an array
    /// element -- the shared runtime leaf, used by the array filler.
    pub(super) fn emit_array_leaf_runtime(
        &mut self,
        local_val: i64,
        off: i64,
        ty: i64,
    ) -> Result<(), C5Error> {
        let elem_fn = self.array_elem_fn.clone();
        let target = InitTarget::Runtime { local_val, base: 0 };
        self.init_leaf_scalar(target, off, (ty, &elem_fn))
    }

    /// Write `field_size` little-endian bytes of an initializer element
    /// of `elem_ty` at byte offset `here`, then the relocation the value
    /// needs. The value takes its storage bit pattern for `elem_ty`
    /// first, so a `float` element lands as the 4-byte pattern rather
    /// than the low half of the f64 one (C99 6.7.9).
    pub(super) fn write_init_value(
        &mut self,
        here: usize,
        field_size: usize,
        value: i128,
        reloc: InitElemReloc,
        elem_ty: i64,
    ) -> Result<(), C5Error> {
        if self.constexpr_init > 0 {
            match reloc {
                InitElemReloc::Data(_) | InitElemReloc::Code(_) | InitElemReloc::Label(_) => {
                    return Err(self.compile_err(
                        Code::CONSTANT_EXPRESSION,
                        "`constexpr` pointer initializer must be a null pointer constant",
                    ));
                }
                InitElemReloc::FloatBits => {
                    let val = F128::from_bits(value as u128);
                    let cv = super::const_expr::ConstVal::float(val, elem_ty, self.ld_format());
                    self.check_constexpr_representable(&cv, elem_ty)?;
                }
                InitElemReloc::None => {
                    let cv = super::const_expr::ConstVal::Int {
                        val: value,
                        ty: elem_ty,
                        enumeration: None,
                    };
                    self.check_constexpr_representable(&cv, elem_ty)?;
                }
            }
        }
        let kept = self.init_reloc_for(reloc, elem_ty)?;
        let bits = self.to_storage_bits(value, reloc, elem_ty);
        self.write_init_bytes(here, bits, field_size);
        self.push_init_reloc(here, value as i64, kept)
    }

    /// Write packed initializer bytes for a global array at
    /// `var_offset`. Each element takes `elem_size` little-endian bytes;
    /// an element holding a data offset records a DataReloc.
    /// A zero-element array definition still reserves one slot when it
    /// sits at the end of the data segment: the object model identifies
    /// objects by start offset (static DCE intervals, the named-section
    /// carve), so no two objects may share one. An object placed in
    /// storage a tentative declaration already reserved keeps that
    /// storage and needs nothing here.
    pub(super) fn reserve_zero_length_array_slot(&mut self, id_idx: usize) {
        if !self.symbols[id_idx].is_zero_len_array
            || self.symbols[id_idx].val != self.data.len() as i64
        {
            return;
        }
        self.symbols[id_idx].reserved_data_bytes = 8;
        for _ in 0..8 {
            self.data.push(0);
        }
    }

    pub(super) fn write_array_init_into_data(
        &mut self,
        var_offset: i64,
        elem_ty: i64,
        elements: &[(i128, InitElemReloc)],
    ) -> Result<(), C5Error> {
        let elem_size = self.size_of_type(elem_ty);
        let mut byte_off = var_offset as usize;
        for &(v, reloc) in elements {
            self.write_init_value(byte_off, elem_size, v, reloc, elem_ty)?;
            byte_off += elem_size;
        }
        Ok(())
    }

    /// True when the bytes staged at `[off, off + len)` are the zero
    /// image a local initializer fills directly instead of copying: all
    /// zero, and under no relocation (whose value lands in the slot after
    /// staging).
    fn staged_template_is_zero(&self, off: usize, len: usize) -> bool {
        let span = off as u64..(off + len) as u64;
        let relocated = |o: &u64| span.contains(o);
        self.data
            .get(off..off + len)
            .is_some_and(|s| s.iter().all(|&b| b == 0))
            && !self.data_relocs.iter().any(|r| relocated(&r.data_offset))
            && !self.code_relocs.iter().any(|r| relocated(&r.data_offset))
            && !self
                .extern_data_relocs
                .iter()
                .any(|r| relocated(&r.data_offset))
            && !self
                .pending_label_relocs
                .iter()
                .any(|r| relocated(&r.data_offset))
    }

    /// Initialize the local at `local_val` from the `total_bytes`
    /// staged at `src_data_addr` (a position in self.data), either as
    /// a Mcpy from those bytes or, when they are the zero image, as a
    /// fill that needs no data object at all.
    pub(super) fn emit_local_array_init(
        &mut self,
        local_val: i64,
        src_data_addr: usize,
        total_bytes: usize,
    ) {
        use super::super::ast::LocalInitPrelude;
        if total_bytes == 0 {
            return;
        }
        self.emit_lea(local_val);
        self.ast_psh();
        // A zero image carries no information, and the object holding it
        // is never written, so a writable section is the wrong home for
        // it: a link script that discards `.data` / `.bss` -- every
        // platform's vDSO -- rejects a `.text` relocation into one. The
        // fill also writes each unit once where the copy loads and stores it.
        if self.staged_template_is_zero(src_data_addr, total_bytes) {
            // Drop the staged bytes while they are still the tail of the
            // image; otherwise they stay as an object nothing names,
            // which static DCE removes.
            if src_data_addr + total_bytes == self.data.len() {
                self.data.truncate(src_data_addr);
            } else {
                self.data_object_starts.push(src_data_addr as i64);
            }
            self.mark_emit_other();
            self.pending_local_aggregate_ast = Some(LocalInitPrelude::Fill {
                byte: 0,
                size_bytes: total_bytes as i64,
            });
            return;
        }
        // The staged template is an anonymous data object (the Mcpy
        // source); record its boundary like a literal's so static DCE
        // neither glues it to a neighbor nor drops part of it, and its
        // range so the const-data load fold may read its bytes (nothing
        // names a template, so its image never changes).
        self.data_object_starts.push(src_data_addr as i64);
        self.const_data_ranges
            .push((src_data_addr as i64, (src_data_addr + total_bytes) as i64));
        self.emit_data_imm(src_data_addr as i64);
        self.mark_emit_other();
        // Dual-emit: record the Mcpy source descriptor so the
        // surrounding decl-site caller can build
        // `Decl::Local { init: Aggregate { src_data_off,
        // size_bytes } }`.
        self.pending_local_aggregate_ast = Some(LocalInitPrelude::Template {
            src_data_off: src_data_addr as i64,
            size_bytes: total_bytes as i64,
        });
    }

    /// Emit the store sequence for a local-variable initializer:
    ///   `Lea local_val ; Psh ; <init expr> ; Si | Sc | Mcpy`
    /// On entry `tk` is positioned just past the `=`; on exit it
    /// is at the comma or semicolon following the initializer.
    pub(super) fn emit_local_init_store(
        &mut self,
        local_val: i64,
        ty: i64,
        target_fn: Option<(crate::badc_codegen::symbol::FnType, i64)>,
    ) -> Result<(), C5Error> {
        let init_at = self.site();
        self.emit_lea(local_val);
        self.ast_psh();
        // C99 6.7.8p11: a scalar initializer is a single expression,
        // optionally enclosed in braces (`int x = { 42 };`, `char *p =
        // { "s" };`). Strip a single brace wrapper here so the scalar
        // path matches the file-scope handler in `parse_global_initializer`.
        let braced = self.lex.tk == '{';
        if braced {
            self.next()?; // consume `{`
        }
        self.expr(Token::Assign as i64)?;
        if braced {
            // A trailing `,` before `}` is allowed in C99.
            self.accept(',')?;
            if self.lex.tk != '}' {
                self.drop_excess_initializers("scalar")?;
            }
            self.next()?; // consume `}`
        }
        // C99 6.7.8p11: a scalar object's initializer converts as if by
        // assignment; function pointers are compared by their types.
        self.check_initializer_expr_to((ty, &target_fn), 0, init_at)?;
        // C99 6.5.16.1p2: the RHS of an assignment is converted
        // to the unqualified LHS type. For a float / double
        // destination with an integer-typed initializer (a
        // common case: `float r = data[i];` where `data[i]` is
        // `unsigned char`), the bit pattern in `a` is an int
        // that has to be lifted to an IEEE-754 f64 before the
        // store lands. Mirror logic for the reverse direction
        // (int destination, float source).
        self.convert_assign_rhs(ty);
        // Dual-emit: capture the init expression's ExprId for
        // `Decl::Local { init: Some(...) }`. Capture after the
        // convert so a `Cast { child, to_ty }` wrapper from
        // `convert_assign_rhs` (when the implicit conversion
        // fires) flows through to the walker. The Si below
        // already runs through `ast_apply_assign`, but the
        // lvalue is `emit_lea`-shaped (no AST counterpart), so
        // the assign drops. The caller pushes a `Decl::Local`
        // wrapping `init_ast` so the walker can issue the
        // canonical `store_local` directly.
        self.pending_local_init_ast = self.ast_acc;
        if is_struct_value_ty(ty) {
            self.mark_emit_other();
        } else if strip_unsigned(ty) == Ty::Char as i64 {
            self.ast_assign();
        } else if strip_unsigned(ty) == Ty::Float as i64 {
            // A `float` local narrows the f64 accumulator and stores 4
            // bytes. The frame slot is a whole 8-byte word, so its upper
            // half keeps whatever it held; `LoadKind::F32` reads the low
            // 4 and widens them back.
            self.ast_assign();
        } else {
            // Local int / long / pointer: the slot is a full c5
            // stack word (8 bytes), so a single `Si` writes the
            // whole slot. The narrower-width `Sw` would only
            // write the low 4 bytes and leave the high half as
            // whatever was in the slot, which would surface on
            // a later 8-byte Li -- but no caller of this helper
            // re-reads via Li, so the wide store is fine and the
            // existing optimizer recognizes Si patterns.
            self.ast_assign();
        }
        Ok(())
    }

    /// Peek tokens from the current position (just past an
    /// already-consumed `(`) up to the matching `)`; returns true
    /// if any FloatNum literal appears inside. Used by the
    /// initializer paren branch to decide between the integer
    /// constant evaluator and the f64 folder. Snapshots /
    /// restores the lexer so the caller's position is unchanged.
    fn contents_until_close_paren_have_float(&mut self) -> Result<bool, C5Error> {
        let snap = self.lex.snapshot();
        let mut depth: i64 = 1;
        let mut has_float = false;
        while depth > 0 && self.lex.tk != 0 {
            if self.lex.tk == '(' {
                depth += 1;
            } else if self.lex.tk == ')' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            } else if self.lex.tk == Token::FloatNum {
                has_float = true;
                break;
            }
            self.next()?;
        }
        self.restore_lex(snap);
        Ok(has_float)
    }

    /// True when `self.lex.tk` is `+ / - / * / /` -- the binary
    /// float operators the constant-initializer evaluator
    /// recognizes. Whitespace-only check; doesn't consume.
    fn tk_is_float_arith_op(&self) -> bool {
        self.lex.tk == Token::AddOp
            || self.lex.tk == Token::SubOp
            || self.lex.tk == Token::MulOp
            || self.lex.tk == Token::DivOp
    }
}

#[cfg(test)]
mod parse_mark_tests {
    use super::super::Compiler;
    use crate::badc_codegen::program::DataReloc;

    /// A rewind retires what the parse staged since its mark: the data, an
    /// object start, a function entry, and a relocation record into an
    /// object reserved before the mark, whose slot is free again; a by-offset
    /// truncation of the data keeps that record.
    #[test]
    fn a_rewind_retires_what_the_parse_staged() {
        let mut c = Compiler::new("int x;".into());
        c.data.extend_from_slice(&[0; 16]);
        c.data_object_starts.push(0);
        let mark = c.mark_parse();
        let (data, starts, entries) = (c.data.len(), c.data_object_starts.clone(), c.next_ent_pc);
        c.data.extend_from_slice(&[1; 8]);
        c.data_object_starts.push(data as i64);
        c.data_relocs.push(DataReloc {
            data_offset: 8,
            target_offset: data as u64,
            target_anchor: data as u64,
            target_sym: None,
        });
        c.init_reloc_slots.insert(8);
        c.next_ent_pc += 1;
        c.rewind_parse(mark);
        assert_eq!(c.data.len(), data);
        assert_eq!(c.data_object_starts, starts);
        assert!(c.data_relocs.is_empty());
        assert!(!c.init_reloc_slots.contains(&8));
        assert_eq!(c.next_ent_pc, entries);
    }

    /// The data records the parse pushed for storage below the mark's data
    /// end -- a boundary inside an object reserved before it -- go by
    /// length, as the truncation by offset keeps them; the empty literal
    /// awaiting its bytes is the lexer's and returns with it.
    #[test]
    fn a_rewind_retires_records_below_its_data_end() {
        let mut c = Compiler::new("int x;".into());
        c.data.extend_from_slice(&[0; 32]);
        c.data_align_marks.push((8, 16));
        let mark = c.mark_parse();
        let aligns = c.data_align_marks.clone();
        c.data_align_marks.push((16, 16));
        c.data_object_starts.push(24);
        c.data_pad_ranges.push((20, 24));
        c.const_data_ranges.push((24, 28));
        c.pending_empty_literal = Some(30);
        c.rewind_parse(mark);
        assert_eq!(c.data_align_marks, aligns);
        assert!(c.data_object_starts.is_empty());
        assert!(c.data_pad_ranges.is_empty());
        assert!(c.const_data_ranges.is_empty());
        assert_eq!(c.pending_empty_literal, None);
    }
}
