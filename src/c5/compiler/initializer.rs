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

mod aggregate;
mod scalar;
mod storage;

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

impl Compiler {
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
