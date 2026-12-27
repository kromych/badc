//! Per-function AST.
//!
//! Built by the parser (`c5::compiler`) one function at a time and
//! consumed by `c5::irgen` to drive
//! `badc_codegen::ssa::build::SsaBuilder`. The canonical
//! function-shaped IR the walker descends to produce
//! `FunctionSsa`.
//!
//! Layout follows the same indexed-arena shape `FunctionSsa` uses:
//! every node lives in a flat `Vec`, references are `u32` indices.
//! No `Box`, no `Rc` -- the whole AST drops on function exit.
//!
//! Type tags on each `Expr` keep the same `i64` encoding the
//! single-pass parser already computes into `self.ty` (see
//! `badc_codegen::types::Ty` for the band scheme: pointers add to the base,
//! `Ty::Long` is a target-width tag, `Ty::LongLong` is always
//! 64-bit, etc.). Symbol references are resolved at parse time and
//! stored as a symbol-table index, so the walker never re-runs name
//! lookup.

use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, MemOrder};

/// Index into [`Ast::exprs`].
pub(crate) type ExprId = u32;

/// Index into [`Ast::stmts`].
pub(crate) type StmtId = u32;

/// Index into [`Ast::decls`].
pub(crate) type DeclId = u32;

/// `Expr::StmtExpr::value_item` for a block that wrote no item, whose
/// statement expression therefore has no value.
pub(crate) const NO_VALUE_ITEM: u32 = u32::MAX;

/// Forward-referenced label slot for `goto`. Allocated at the first
/// `goto` or label definition; resolved when the matching
/// `Stmt::Labeled` is emitted.
pub(crate) type LabelId = u32;

/// Source position attached to every node. The walker stamps
/// the live `(file, line)` into `inst_src` so DWARF lands
/// per-Inst rows in the right file.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SrcPos {
    /// 1-based source line.
    pub line: u32,
    /// Index into the translation unit's source-file table.
    pub file: u16,
    /// Unit offset of the first token of the statement the node belongs
    /// to, where the diagnostic pragmas governing its reports resolve.
    pub offset: u32,
}

impl SrcPos {
    pub(crate) fn inst_src(self) -> crate::badc_codegen::ir::InstSrc {
        crate::badc_codegen::ir::InstSrc {
            line: self.line,
            col: 0,
            file: u32::from(self.file),
            offset: self.offset,
        }
    }
}

/// Short-circuit logical operator. C99 6.5.13 / 6.5.14:
/// `Lan` is `&&`, `Lor` is `||`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShortCircuitOp {
    /// `lhs && rhs` -- rhs is evaluated only when lhs is non-zero.
    Lan,
    /// `lhs || rhs` -- rhs is evaluated only when lhs is zero.
    Lor,
}

/// Unary operator. Pre/post-increment carry their step value
/// separately on the [`Expr::PreInc`] / [`Expr::PostInc`] variants
/// because pointer arithmetic scales the step by `sizeof(*ptr)`,
/// which the parser resolves at the AST-build site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnOp {
    /// Arithmetic negation, integer or floating per `child.ty`.
    Neg,
    /// Bitwise complement (`~`), C99 6.5.3.3.
    BitNot,
    /// `&expr` -- take the address of an lvalue. C99 6.5.3.2.
    AddrOf,
    /// `*expr` -- dereference a pointer. C99 6.5.3.2.
    Deref,
    /// A signed integer result computed in the 64-bit register, reduced
    /// to the width of the node's type by sign-extending its low bits.
    /// `nsw` marks an operation whose overflow is undefined in this unit
    /// (C99 6.5p5): `+ - *` and unary `-` without `-fwrapv`, `/` and `%`
    /// with it too.
    Renormalize { nsw: bool },
}

/// The string function an [`Expr::MemLoop`] performs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StringOp {
    /// C17 7.24.4.1 `memcmp`.
    Compare,
    /// C17 7.24.2.1 `memcpy`.
    Copy,
    /// C17 7.24.2.2 `memmove`.
    Move,
    /// C17 7.24.6.1 `memset`.
    Set,
}

impl StringOp {
    /// The library function's name.
    pub(crate) fn name(self) -> &'static str {
        match self {
            StringOp::Compare => "memcmp",
            StringOp::Copy => "memcpy",
            StringOp::Move => "memmove",
            StringOp::Set => "memset",
        }
    }
}

impl From<MemTransferOp> for StringOp {
    fn from(op: MemTransferOp) -> Self {
        match op {
            MemTransferOp::Copy => StringOp::Copy,
            MemTransferOp::Move => StringOp::Move,
            MemTransferOp::Fill => StringOp::Set,
        }
    }
}

/// Memory transfer the compiler expands inline, from a `__builtin_mem*`
/// call whose byte count is an integer constant expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MemTransferOp {
    /// C99 7.21.2.1 `memcpy` -- the objects may not overlap.
    Copy,
    /// C99 7.21.2.2 `memmove` -- the objects may overlap.
    Move,
    /// C99 7.21.6.1 `memset` -- fill with a byte value.
    Fill,
}

/// Alignment guaranteed for a frame slot address and for the `.data`
/// staging area a brace-list initializer is laid into: both are
/// 8-byte slotted. An `Inst::Mcpy` between two such addresses may be
/// transferred 8 bytes at a time whatever the copied type's own
/// alignment is.
pub(crate) const SLOT_ALIGN: u32 = 8;

/// Widest access the inline expansion of a memory transfer may use at
/// `align`-byte endpoint alignment.
pub(crate) fn mem_transfer_unit(align: u32) -> u32 {
    align.clamp(1, 8)
}

/// Number of accesses that expansion emits for `size` bytes: whole
/// units, then one access per set bit of the remainder as the width
/// halves down to a byte.
pub(crate) fn mem_transfer_accesses(size: i64, align: u32) -> i64 {
    let unit = i64::from(mem_transfer_unit(align));
    size / unit + i64::from((size % unit).count_ones())
}

/// The `(byte offset, access width)` sequence that expansion emits.
/// Width is never raised past the endpoint alignment, so the sequence
/// holds on a target that faults on a misaligned access.
pub(crate) fn mem_transfer_chunks(size: i64, align: u32) -> Vec<(i64, u32)> {
    let unit = mem_transfer_unit(align);
    let mut chunks = Vec::new();
    let mut off = 0i64;
    while off < size {
        let left = size - off;
        let w = [8u32, 4, 2, 1]
            .into_iter()
            .find(|w| *w <= unit && i64::from(*w) <= left)
            .unwrap_or(1);
        chunks.push((off, w));
        off += i64::from(w);
    }
    chunks
}

/// C11 7.17 generic atomic operation. The operand width is the
/// pointee type of the first argument; the walker lowers the load and
/// store kinds to a single access of that width and the
/// read-modify-write kinds to `Inst::AtomicRmw` / `Inst::AtomicCas`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AtomicKind {
    /// Whether a run-time size names a lock-free atomic width.
    IsLockFree,
    /// `atomic_load(p)` -- yield `*p`.
    Load,
    /// `atomic_store(p, v)` -- `*p = v`, no value.
    Store,
    /// `atomic_exchange(p, v)` -- store `v`, yield the prior `*p`.
    Exchange,
    /// `atomic_fetch_add/sub/and/or/xor(p, v)` -- apply the binary
    /// operator to `*p` and `v`, store the result, yield the prior
    /// `*p`.
    FetchAdd,
    FetchSub,
    FetchAnd,
    FetchOr,
    FetchXor,
    /// NAND, maximum and minimum read-modify-write builtins, including
    /// MSVC's `_InterlockedNand` / `_InterlockedMax` / `_InterlockedMin`
    /// families: store `~(*p & v)`, the greater or the lesser of `*p` and
    /// `v` (compared as the object's type is signed or not), and yield the
    /// prior `*p`.
    FetchNand,
    FetchMax,
    FetchMin,
    /// `atomic_compare_exchange_strong(p, expected, desired)` --
    /// if `*p == *expected`, store `desired` and yield 1; otherwise
    /// store `*p` into `*expected` and yield 0.
    CompareExchangeStrong,
    /// GCC `__sync_add_and_fetch` / `_sub_` / `_and_` / `_or_` /
    /// `_xor_and_fetch(p, v)` -- apply the operator and yield the NEW
    /// `*p` (the post-operation value), as opposed to the `Fetch*`
    /// forms which yield the prior value.
    AddFetch,
    SubFetch,
    AndFetch,
    OrFetch,
    XorFetch,
    NandFetch,
    MaxFetch,
    MinFetch,
    /// `__sync_val_compare_and_swap(p, old, new)` -- if `*p == old`
    /// store `new`; yield the prior `*p` in either case. `args` are
    /// `[p, old, new]` (`old`/`new` are by value, not pointers).
    SyncCasVal,
    /// `__sync_bool_compare_and_swap(p, old, new)` -- as `SyncCasVal`
    /// but yield 1 on a swap, 0 otherwise.
    SyncCasBool,
    /// GCC generic `__atomic_load(p, ret, memorder)` -- atomically load
    /// `*p` and write it through `ret`. `args` are `[p, ret]`; no value.
    LoadInto,
    /// Generic `__atomic_store(p, val, memorder)` -- atomically store
    /// `*val` into `*p`. `args` are `[p, val]`; no value.
    StoreFrom,
    /// `atomic_init(p, v)` (C17 7.17.2.2), clang's `__c11_atomic_init`: the
    /// non-atomic store of `v`, an object's lock word cleared. No value.
    Init,
}

impl AtomicKind {
    /// Whether an atomic read-modify-write yields the stored value.
    pub(crate) fn returns_new(self) -> bool {
        matches!(
            self,
            Self::AddFetch
                | Self::SubFetch
                | Self::AndFetch
                | Self::OrFetch
                | Self::XorFetch
                | Self::NandFetch
                | Self::MaxFetch
                | Self::MinFetch
        )
    }
}

/// Storage-unit width + bit position for a bitfield reference. The
/// parser resolves these from the struct-field metadata at parse
/// time; the walker emits the load + shift + mask sequence.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BitfieldDesc {
    /// Bit offset within the storage unit. Range `[0, 127]`.
    pub bit_offset: u8,
    /// Bit width of the field. Range `[1, 128]`.
    pub bit_width: u8,
    /// Storage-unit width in bytes: 1, 2, 4, 8 or 16, or the 3 to 17
    /// bytes a packed field spans where no such window fits. Drives the
    /// load / store opcode pair per C99 6.7.2.1p11: a split unit is
    /// reached in its power-of-two pieces, and one wider than 8 bytes as
    /// the two halves of a 128-bit value plus a 17th byte.
    pub unit_size: u8,
    /// True when the declared field type is signed -- C99
    /// 6.7.2.1p10 says the read sign-extends through the top of
    /// the storage word.
    pub signed: bool,
    /// The member's declared type. C99 6.5.16.1p2 converts an assigned
    /// value to it before the store; for every integer type that
    /// conversion is the width truncation the store already performs,
    /// but `_Bool` (6.3.1.2) and a floating source (6.3.1.4) are not
    /// expressible as a mask.
    pub ty: i64,
}

impl BitfieldDesc {
    /// True when the storage unit is wider than 8 bytes, accessed as the
    /// two halves of a 128-bit value.
    pub(crate) fn is_wide_unit(&self) -> bool {
        self.unit_size > 8
    }
}

/// True when a bitfield of `width` keeps its declared type under the
/// C99 6.3.1.1p2 integer promotions; a narrower field's value converts
/// to `int`, or to `unsigned int` at exactly `int`'s width.
pub(crate) fn bitfield_keeps_declared_ty(width: u32) -> bool {
    width > 32
}

/// A bitfield's slice of its storage unit: `((1 << width) - 1) << offset`.
/// A unit of 8 bytes or less keeps the whole result in the low 64 bits.
pub(crate) fn bitfield_slice_mask(width: u32, offset: u32) -> u128 {
    let m: u128 = if width >= 128 {
        u128::MAX
    } else {
        (1u128 << width) - 1
    };
    m << offset
}

/// Expression node. Every variant carries a `ty: i64` matching the
/// `i64` encoding the single-pass parser computes into `self.ty`,
/// so the walker never re-runs type resolution.
#[derive(Debug, Clone)]
pub(crate) enum Expr {
    /// Integer literal -- includes character constants and the
    /// resolved-at-parse-time integer value of an enum tag.
    IntLit { val: i64, ty: i64 },
    /// Floating-point literal. `ty` is `Ty::Float as i64` or
    /// `Ty::Double as i64`.
    FloatLit { bits: u64, ty: i64 },
    /// String literal. `data_off` is the byte offset of the first
    /// character inside the program's data segment.
    StrLit { data_off: i64, ty: i64 },
    /// Reference to a declared identifier. `sym` indexes the
    /// symbol table for diagnostics + identity; `class` and
    /// `val` are snapshotted at parse time so a later scope
    /// exit (C99 6.8.5.3 for-init scope; nested block locals)
    /// that restores the symbol's pre-declaration tag doesn't
    /// invalidate the AST. `class` is the Token tag the parser
    /// classified the identifier with (Loc / Glo / Sys / Fun /
    /// Num); `val` is the slot offset / data offset / ent_pc
    /// matching that class. `is_thread_local` mirrors the
    /// symbol's flag at parse time.
    Ident {
        sym: u32,
        ty: i64,
        class: i64,
        val: i64,
        is_thread_local: bool,
        /// Snapshot of `Symbol::array_size` at parse time. Non-zero
        /// for an array-shaped symbol (`T name[N];` -- the decay
        /// happens in the rvalue path); `-1` covers the shapes with
        /// no positive element count here, an incomplete `extern
        /// T x[];` and a zero-length `T x[] = {}`. Captured so the
        /// walker doesn't have to re-index the symbol table
        /// post-shadow.
        array_size: i64,
    },
    /// `op child`, where `child` is the operand. Increment /
    /// decrement go through [`Expr::PreInc`] / [`Expr::PostInc`]
    /// instead.
    Unary { op: UnOp, child: ExprId, ty: i64 },
    /// `&&label` -- GNU C labels-as-values. The address of a local
    /// label as a `void *`, consumed by `Stmt::GotoIndirect`.
    LabelAddr(LabelId),
    /// `lhs op rhs`. C99 6.5 operator-by-operator semantics; `op`
    /// is already the post-usual-arithmetic-conversion variant
    /// the parser picked (e.g. `Add` vs `Fadd`).
    Binary {
        op: BinOp,
        lhs: ExprId,
        rhs: ExprId,
        ty: i64,
    },
    /// `cond ? then_e : else_e` (C99 6.5.15). `elvis` marks the GNU
    /// `cond ?: else_e` form (omitted middle operand): the walker
    /// evaluates `cond` once and reuses its value as `then_e`.
    Ternary {
        cond: ExprId,
        then_e: ExprId,
        else_e: ExprId,
        ty: i64,
        elvis: bool,
    },
    /// `callee(args...)`. Variadic calls go through the same
    /// variant; the parser records the variadic boundary by the
    /// length of `args` exceeding the callee's declared param
    /// count (which the walker reads off the callee's symbol).
    Call {
        callee: ExprId,
        args: Vec<ExprId>,
        ty: i64,
    },
    /// Struct / union field access. `field_off` is the byte
    /// offset of the field; `bitfield` is `Some` only for
    /// bitfields. The address producer (`obj`) is built once;
    /// the walker decides whether to chase through `.` or `->`
    /// based on `obj`'s type.
    Member {
        obj: ExprId,
        field_off: i64,
        bitfield: Option<BitfieldDesc>,
        ty: i64,
        /// Non-zero when the field's declared shape is an array
        /// (`T name[N]` inside the struct). Per C99 6.3.2.1p3 +
        /// the c5 address-as-value rule the field's address IS
        /// its rvalue and no load runs at the access site; the
        /// walker keys off this to suppress the trailing load
        /// that scalar / pointer fields take.
        array_size: i64,
    },
    /// `array[idx]` -- the parser has already lowered pointer
    /// arithmetic to `*(array + idx * sizeof(*array))` in older
    /// code paths; AST keeps it as a distinct shape so the
    /// walker can emit `LoadIndexed` directly when the layout
    /// permits.
    Index { array: ExprId, idx: ExprId, ty: i64 },
    /// `(to_ty) child`. C99 6.5.4 -- the parser has already
    /// validated the cast is well-formed; the walker emits the
    /// required `FpCast` (int <-> fp) or width-change ops.
    Cast { child: ExprId, to_ty: i64 },
    /// `lhs = rhs`. `lhs` is an lvalue-shape expression node
    /// (Ident, Deref, Member, Index, or a Cast of one); the
    /// walker chases its address producer and emits a Store.
    Assign { lhs: ExprId, rhs: ExprId, ty: i64 },
    /// `obj.field = rhs` / `p->field = rhs` where `field` is a
    /// bitfield. C99 6.7.2.1: write a sub-word slice of the
    /// containing storage unit while preserving the surrounding
    /// bits. The walker emits the load-clear-shift-or-store
    /// sequence; the parser resolves `bitfield` from the struct
    /// field metadata at parse time. `obj` is the address-
    /// producing expression for the containing struct, already
    /// offset to the storage unit by `field_off`.
    BitfieldAssign {
        obj: ExprId,
        field_off: i64,
        bitfield: BitfieldDesc,
        rhs: ExprId,
        ty: i64,
    },
    /// `lhs op= rhs`. C99 6.5.16.2p3: `lhs` is evaluated exactly
    /// once, and `op` is performed in `op_ty`, the type of `lhs op rhs`:
    /// the usual arithmetic conversions of both operands, the promoted
    /// `lhs` for a shift, the pointer for `+=` / `-=` on one. The result
    /// converts to `ty`, the type of `lhs`. `nsw`: its overflow is
    /// undefined (C99 6.5p5).
    CompoundAssign {
        op: BinOp,
        lhs: ExprId,
        rhs: ExprId,
        ty: i64,
        op_ty: i64,
        nsw: bool,
    },
    /// Prefix `++` / `--`. `by` is the post-pointer-scaling step
    /// value (+1 / -1 for scalars, `+sizeof(*ptr)` / `-sizeof(*ptr)`
    /// for pointers) the parser resolved at this site; `nsw` as above.
    PreInc {
        lvalue: ExprId,
        by: i64,
        ty: i64,
        nsw: bool,
    },
    /// Postfix `++` / `--`. Same `by` and `nsw` semantics; the walker
    /// captures the pre-update value as the expression's result.
    PostInc {
        lvalue: ExprId,
        by: i64,
        ty: i64,
        nsw: bool,
    },
    /// `lhs, rhs`. C99 6.5.17 -- evaluate `lhs` for side effects,
    /// the value of the comma expression is `rhs`.
    Comma { lhs: ExprId, rhs: ExprId, ty: i64 },
    /// `lhs && rhs` (C99 6.5.13) / `lhs || rhs` (6.5.14). Both
    /// short-circuit: the rhs is evaluated only when the lhs
    /// doesn't already determine the result. `ir::BinOp` carries
    /// only the bitwise And / Or / Xor; the logical pair lives
    /// here so the walker can emit the proper branch + value-
    /// merge sequence.
    ShortCircuit {
        op: ShortCircuitOp,
        lhs: ExprId,
        rhs: ExprId,
        ty: i64,
    },
    /// Compiler-builtin call (alloca, memset, setjmp, longjmp,
    /// ...). `kind` is the `Intrinsic` enum discriminant; the
    /// walker forwards it to `Inst::Intrinsic`.
    Intrinsic {
        kind: i64,
        args: Vec<ExprId>,
        ty: i64,
    },
    /// GNU C extended inline asm with operands. The payload is an index
    /// into [`Ast::asm_blocks`]; the descriptor there holds the
    /// template, per-operand constraints, clobbers, and the operand
    /// expressions. As a statement it yields no value (`void`); the
    /// walker lowers it to `Inst::InlineAsm`.
    InlineAsm(u32),
    /// C11 7.17 atomic operation (`atomic_load`, `atomic_store`,
    /// `atomic_exchange`, `atomic_fetch_*`,
    /// `atomic_compare_exchange_strong`). `args` holds the pointer
    /// plus the operation's value / expected / desired operands;
    /// `ty` is the result type (the pointee type for the value-
    /// producing forms, `int` for the predicate and store forms).
    /// The walker lowers each kind to load / store / RMW on the
    /// pointee width.
    Atomic {
        kind: AtomicKind,
        args: Vec<ExprId>,
        /// Pointee type of the first argument -- drives the load /
        /// store width. Distinct from `ty` because the store and
        /// compare-exchange forms have a result type (`void` / `int`)
        /// that differs from the operand width.
        elem_ty: i64,
        ty: i64,
        /// The C11 7.17.1 order the call names, already narrowed to
        /// the orders the kind admits. The read-modify-write and
        /// compare-exchange kinds lower to the seq_cst sequence
        /// whatever it says.
        order: MemOrder,
    },
    /// `(type){ initializer-list }` -- C99 6.5.2.5 compound
    /// literal at block scope. The parser reserves a frame slot
    /// (automatic storage, lifetime = enclosing block per 6.5.2.5p5)
    /// and snapshots the initializer; the walker emits the init at
    /// the evaluation point (so non-constant elements observe the
    /// surrounding evaluation order) and yields the slot's address
    /// for array / struct objects, or the loaded scalar value.
    /// `array_size` is 0 for a scalar / struct literal, > 0 for an
    /// array literal.
    CompoundLiteral {
        slot_off: i64,
        ty: i64,
        array_size: i64,
        init: LocalInit,
    },
    /// A variable-length array identifier in a value context (C99
    /// 6.3.2.1p3 decay). The array's storage is at a runtime address
    /// held in `ptr_slot`; the walker loads that pointer. `ty` is the
    /// decayed element-pointer type.
    VlaBase { ptr_slot: i64, ty: i64 },
    /// `sizeof <vla>` -- the runtime byte count the matching
    /// `Decl::Vla` stored into `size_slot` (C99 6.5.3.4p2: for a VLA
    /// the operand is evaluated and the result is a runtime value).
    VlaSizeof { size_slot: i64 },
    /// GNU C statement expression `({ ... })` (Annex J.5 common
    /// extension). `block` is the enclosed compound statement (or,
    /// for a single-item block, the bare statement `ast_wrap_block_items`
    /// yields). `value_item` indexes the block item the value and type
    /// come from: the last expression-statement the source wrote, which
    /// is not the block's last item once the parser has appended the
    /// scope-exit statements (`cleanup` destructor calls, the VLA stack
    /// restore). `NO_VALUE_ITEM` when the block wrote no item, and `ty`
    /// is `Ty::Int` when the item is not an expression statement.
    #[allow(clippy::enum_variant_names)]
    StmtExpr {
        block: StmtId,
        ty: i64,
        value_item: u32,
    },
    /// GCC checked-arithmetic builtin
    /// `__builtin_{add,sub,mul}_overflow(a, b, dst)`. `op` is 0 = add,
    /// 1 = sub, 2 = mul. `dst` is the result pointer; `elem_ty` is its
    /// pointee type, which drives the operation width and signedness.
    /// The walker stores the wrapped `a op b` through `dst` and yields
    /// the `int` overflow flag (`ty`).
    CheckedArith {
        op: i64,
        a: ExprId,
        b: ExprId,
        dst: ExprId,
        elem_ty: i64,
        ty: i64,
    },
    /// x86 SIMD intrinsic (`__builtin_ia32_*`). `op` indexes the operation
    /// table in [`crate::badc_codegen::x86_simd`]. `args` are the operand expressions in
    /// source order, with a constant immediate or shift count already
    /// removed and folded into `imm`. `ty` is the result type -- a 16-byte
    /// vector or `int`.
    Simd {
        op: u32,
        args: Vec<ExprId>,
        imm: Option<u8>,
        ty: i64,
    },
    /// `__builtin_shufflevector(a, b, idx...)`: lane `k` of the result is
    /// lane `idx[k]` of `a`'s lanes followed by `b`'s, undefined for -1.
    /// `ty` is the result vector: `a`'s element type, one lane per index.
    ShuffleVector {
        a: ExprId,
        b: ExprId,
        idx: Vec<i32>,
        ty: i64,
    },
    /// `__builtin_memcpy` / `__builtin_memmove` / `__builtin_memset`
    /// with an integer-constant-expression byte count. `src` is the
    /// source address for the copies and the fill byte for the set.
    /// `align` is the alignment both endpoints satisfy by virtue of
    /// their pointer types (C99 6.3.2.3p7). The walker expands the
    /// transfer inline; the value is the destination address (`ty`).
    MemTransfer {
        op: MemTransferOp,
        dst: ExprId,
        src: ExprId,
        size: i64,
        align: u32,
        ty: i64,
    },
    /// A call to `memcmp`, `memcpy`, `memmove` or `memset` that
    /// `-finline-stringops` expands inline whatever its length: a loop over
    /// the `len` bytes. `a` and `b` are the two addresses, or `memset`'s
    /// destination and fill byte. The value is the destination address, or
    /// `memcmp`'s difference of the first bytes that differ (`ty`).
    MemLoop {
        op: StringOp,
        a: ExprId,
        b: ExprId,
        len: ExprId,
        ty: i64,
    },
    /// An MSVC intrinsic (`crate::c5::ms_intrinsic`): `args` are the value
    /// operands converted to the parameter types, `imm` the constant one.
    MsIntrinsic {
        op: crate::c5::ms_intrinsic::Op,
        args: Vec<ExprId>,
        imm: i64,
        ty: i64,
    },
}

/// Statement node. Same arena/index pattern as [`Expr`].
#[derive(Debug, Clone)]
pub(crate) enum Stmt {
    /// `{ ... }` (C99 6.8.2). `items` is the block-item-list in
    /// source order.
    Compound(Vec<StmtId>),
    /// Expression statement. The wrapped expression is evaluated
    /// for side effects; its value is discarded.
    Expr(ExprId),
    /// `if (cond) then_s [else else_s]` (C99 6.8.4.1).
    If {
        cond: ExprId,
        then_s: StmtId,
        else_s: Option<StmtId>,
    },
    /// `while (cond) body` (C99 6.8.5.1).
    While { cond: ExprId, body: StmtId },
    /// `do body while (cond)` (C99 6.8.5.2).
    DoWhile { body: StmtId, cond: ExprId },
    /// `for (init; cond; post) body` (C99 6.8.5.3). `init` is a
    /// statement, which a declaration is wrapped in; `cond` and `post`
    /// are independently optional.
    For {
        init: Option<StmtId>,
        cond: Option<ExprId>,
        post: Option<ExprId>,
        body: StmtId,
    },
    /// `switch (disc) body` (C99 6.8.4.2). `body` is the
    /// statement that contains the case labels.
    Switch { disc: ExprId, body: StmtId },
    /// `case val: body` (C99 6.8.1), or the GNU range `case val ... hi:
    /// body` (`hi == val` for a single label). The bounds hold the labels
    /// converted to the promoted type of the controlling expression
    /// (6.8.4.2p5); the walker maps every value in `[val, hi]` to this
    /// case's block.
    Case { val: i128, hi: i128, body: StmtId },
    /// `default: body` (C99 6.8.1).
    Default { body: StmtId },
    /// `break;` (C99 6.8.6.3).
    Break,
    /// `continue;` (C99 6.8.6.2).
    Continue,
    /// `return [value];` (C99 6.8.6.4).
    Return(Option<ExprId>),
    /// `goto label;` (C99 6.8.6.1).
    Goto(LabelId),
    /// `goto *expr;` -- GNU C computed goto. `target` evaluates to a
    /// label address produced by `Expr::LabelAddr`.
    GotoIndirect(ExprId),
    /// `label: body` (C99 6.8.1) -- the goto target.
    Labeled { label: LabelId, body: StmtId },
    /// GNU C `asm goto`: extended asm whose template may branch to the
    /// C labels listed in `asm_blocks[idx].labels`. A statement (not
    /// an expression) because it ends the current basic block;
    /// control either falls through or jumps to a listed label.
    AsmGoto(u32),
    /// Local declaration that lives inline in a block. C99 6.8.2
    /// allows `block-item-list` to interleave declarations and
    /// statements; the parser wraps each block-scope declaration
    /// in this variant so the existing snapshot/range-wrapping
    /// `parse_block_stmt` can capture decls alongside stmts via a
    /// single stmt-id sequence.
    Decl(DeclId),
    /// Snapshot the stack pointer into `save_slot` on entry to a
    /// block that declares a variable-length array. Paired with
    /// `VlaScopeExit` so the VLA storage is reclaimed on block exit
    /// and, for a loop body, on every iteration (C99 6.2.4p2).
    VlaScopeEnter { save_slot: i64 },
    /// Restore the stack pointer from `save_slot` on block exit.
    VlaScopeExit { save_slot: i64 },
    /// End of the lifetime of every automatic object the closing block
    /// declared (C99 6.2.4p2), as the frame slots holding them. The
    /// parser appends it as the block's last item; the walker turns each
    /// slot into an `Inst::LifetimeEnd`, which bounds how long the
    /// storage must stay the object's.
    ScopeEnd(Vec<i64>),
    /// A `goto` or computed `goto` (`jump`) running `cleanups` first, after
    /// a computed `goto`'s target is read.
    CleanupJump { cleanups: Vec<StmtId>, jump: StmtId },
    /// `__try body` with its `__except` or `__finally` handler (Microsoft
    /// structured exception handling), the function's `index`th `__try`.
    SehTry {
        body: StmtId,
        handler: SehHandler,
        index: u32,
    },
    /// `__leave;`: to the end of the innermost `__try` body.
    SehLeave,
    /// A jump out of the body of `__try` statement `index` runs its
    /// `__finally` block, abnormally; nothing for an `__except` handler.
    SehFinallyCall(u32),
}

/// The handler of a `__try` statement.
#[derive(Debug, Clone, Copy)]
pub(crate) enum SehHandler {
    /// `__except (filter) body`: `body` runs when `filter` evaluates to
    /// `EXCEPTION_EXECUTE_HANDLER`. A filter other than that constant is
    /// evaluated by `funclet`.
    Except {
        filter: ExprId,
        body: StmtId,
        funclet: Option<SehFunclet>,
    },
    /// `__finally body`: runs whenever control leaves the `__try` body, as
    /// `funclet`.
    Finally { body: StmtId, funclet: SehFunclet },
}

/// The function a filter expression or a `__finally` block compiles to, as
/// cl's `<f>$filt$<index>` or `<f>$fin$<index>`: the frame slots the parser
/// numbered past `slot_base` while parsing it, up to `slot_end`, are its
/// own, and it `allocates` on its stack (`alloca`, a VLA).
#[derive(Debug, Clone, Copy)]
pub(crate) struct SehFunclet {
    pub index: u32,
    pub slot_base: i64,
    pub slot_end: i64,
    pub allocates: bool,
}

/// Value source of one runtime-initializer element: an expression to
/// evaluate, or a copy of `bytes` from an earlier-initialized span of
/// the same object at `src_off`. The copy form implements the GNU
/// range designator (`[lo ... hi] = expr`) in an automatic
/// initializer: the expression is evaluated once into the range's
/// first span and every further span copies its bytes, matching the
/// reference compilers' once-evaluation semantics. The zero form starts
/// over a subobject that a brace-enclosed initializer takes after an
/// earlier initializer wrote into it (C17 6.7.9p19, p21).
#[derive(Debug, Clone, Copy)]
pub(crate) enum RuntimeInitValue {
    Expr(ExprId),
    Copy { src_off: i64, bytes: i64 },
    Zero { bytes: i64 },
}

/// One stored element in a runtime aggregate initializer.
/// `offset` is the byte offset into the local; `value` is the
/// element's expression or copy source; `ty` is the destination type
/// that drives the walker's `store_kind_for` pick. `bitfield`, when
/// set, makes the walker emit a load-clear-shift-or-store into the
/// storage unit at `offset` instead of a full-width store (a
/// bitfield member with a non-constant initializer).
#[derive(Debug, Clone, Copy)]
pub(crate) struct RuntimeInitElement {
    pub offset: i64,
    pub value: RuntimeInitValue,
    pub ty: i64,
    pub bitfield: Option<BitfieldDesc>,
}

/// Initializer shape on a `Decl::Local`. C99 6.7.8 admits four
/// flavors the AST distinguishes:
/// * `None` -- no initializer; C99 6.7.8p10 leaves the value
///   indeterminate.
/// * `Scalar(ExprId)` -- a single initializer expression for an
///   arithmetic / pointer / single-value local. Walker emits one
///   `store_local`.
/// * `Aggregate { src_data_off, size_bytes }` -- a brace-list
///   initializer whose every element folded to a compile-time
///   constant. The parser stages the bytes at `src_data_off`
///   inside `Program.data`; the walker emits `Inst::Mcpy` to
///   copy them into the local's slot.
/// * `Fill { byte, size_bytes }` -- every byte of the object takes
///   `byte`: the all-zero template of a brace list short enough to
///   store inline, which stages no bytes and emits no data object, or
///   the initialization `-ftrivial-auto-var-init` supplies for an
///   object the program declares without an initializer. The walker
///   emits unrolled stores within the inline bound and a store loop
///   past it.
/// * `Runtime { zero_init, elements }` -- a brace-list
///   initializer with at least one non-constant element. C99
///   6.7.8p13. `zero_init` is the optional prelude that implements
///   the "omitted entries are zero" rule (6.7.8p19), in either of
///   the two shapes above; `elements` is the per-position store
///   sequence.
#[derive(Debug, Clone)]
pub(crate) enum LocalInit {
    None,
    Scalar(ExprId),
    Aggregate {
        src_data_off: i64,
        size_bytes: i64,
    },
    Fill {
        byte: u8,
        size_bytes: i64,
    },
    Runtime {
        zero_init: Option<LocalInitPrelude>,
        elements: Vec<RuntimeInitElement>,
        /// The members a translation spells of the unions it initializes.
        #[cfg_attr(not(feature = "zig"), allow(dead_code))]
        unions: UnionMembers,
    },
}

/// The member a brace list initializes of each union it reaches, by the
/// union's offset in the object and its struct id: the first member or
/// the one a designator names (C17 6.7.9p17, p18).
pub(crate) type UnionMembers = alloc::collections::BTreeMap<(i64, u32), u32>;

/// The zero prelude of a `Runtime` initializer: either a copy from a
/// staged template or the inline stores that replace it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum LocalInitPrelude {
    Template { src_data_off: i64, size_bytes: i64 },
    Fill { byte: u8, size_bytes: i64 },
}

/// Declaration node. Captures variable / function declarations
/// that the AST needs to surface to the walker as side-effecting
/// (e.g. local variables with initializers, VLAs with a runtime
/// dimension). Global declarations and type definitions stay in
/// the symbol table; only the bits the walker needs land here.
#[derive(Debug, Clone)]
pub(crate) enum Decl {
    /// Local variable declaration. The slot offset is captured at
    /// parse time; the initializer (if any) is one of the shapes
    /// in [`LocalInit`] and is evaluated / Mcpy'd at the
    /// declaration site per C99 6.7.8. `ty` is snapshotted at the
    /// declaration site so the walker picks the right
    /// load/store width even after the symbol's outer-scope
    /// binding is restored at function-end.
    Local {
        sym: u32,
        ty: i64,
        slot_off: i64,
        init: LocalInit,
    },
    /// Variable-length array declaration (C99 6.7.6.2). `dim` is the
    /// runtime element-count expression; `elem_size` is the element's
    /// byte size. The walker evaluates `dim * elem_size`, allocates
    /// that many bytes from the stack via the alloca intrinsic, stores
    /// the base pointer into `ptr_slot`, and the byte count into
    /// `size_slot` (read back by `sizeof`). `fill` is the byte
    /// `-ftrivial-auto-var-init` stores over the allocation.
    Vla {
        sym: u32,
        elem_size: i64,
        ptr_slot: i64,
        size_slot: i64,
        dim: ExprId,
        fill: Option<u8>,
        /// Alignment past the 16 an allocation gets (C11 6.7.5), else 0.
        align: u32,
    },
    /// Block-scope `static T name [= init];` declaration. C99
    /// 6.2.4p3 (lifetime is whole program) + 6.7.8p4 (init must
    /// be constant). The parser promotes the symbol to the `Glo`
    /// class with persistent storage in `.data`; the initializer
    /// is staged at TU load time, not at the declaration site, so
    /// the walker emits nothing.
    StaticLocal {
        /// The binding, which names the object.
        #[cfg_attr(not(feature = "zig"), allow(dead_code))]
        sym: u32,
        /// The object, which a reference resolves to.
        #[cfg_attr(not(feature = "zig"), allow(dead_code))]
        record: u32,
        /// The initializer as written, for a Zig translation.
        init: LocalInit,
    },
    /// A struct, union or enumeration defined at block scope (C17 6.7.2.3), recorded
    /// for a Zig translation, which declares the type at this point. The
    /// walker emits nothing.
    Tag {
        #[cfg_attr(not(feature = "zig"), allow(dead_code))]
        id: usize,
    },
}

/// Per-function AST snapshot captured at function-end. Carries
/// the metadata the SSA walker needs alongside the node arenas:
/// the function's ent_pc identifier for symbol-PC remapping,
/// the param count + variadic flag for the function prologue,
/// and the post-parse local slot high-water mark for frame
/// sizing.
#[derive(Debug, Clone, Default)]
pub(crate) struct FinishedFunction {
    pub ast: Ast,
    pub ent_pc: usize,
    /// One-past-the-last ent_pc reserved for this function.
    /// Set at parser-emit close so the SSA tier knows the
    /// function's PC range without consulting a parser-side
    /// counter post hoc.
    pub end_pc: usize,
    pub n_params: usize,
    pub is_variadic: bool,
    /// True if the source declarator carried an `inline` /
    /// `__inline` / `__inline__` function specifier (C99 6.7.4).
    /// The walker propagates this onto `FunctionSsa::is_inline` so
    /// `inline` bypasses its body-size cap for these.
    pub is_inline: bool,
    /// True if the declarator carried a *mandatory* inline request
    /// (`__attribute__((always_inline))` or MSVC `__forceinline`).
    /// Propagated onto `FunctionSsa::is_always_inline`; implies
    /// `is_inline`.
    pub is_always_inline: bool,
    /// Propagated onto `FunctionSsa::is_noinline`.
    pub is_noinline: bool,
    /// `__attribute__((naked))`: propagated onto `FunctionSsa::is_naked`.
    pub is_naked: bool,
    /// `_Noreturn` (C11 6.7.4) on any declaration of the function:
    /// propagated onto `FunctionSsa::is_noreturn`.
    pub is_noreturn: bool,
    /// Some of the body was translated with `#pragma STDC FENV_ACCESS ON`:
    /// propagated onto `FunctionSsa::fenv_access`.
    pub fenv_access: bool,
    /// `__attribute__((ms_abi))` / `((sysv_abi))`: propagated onto
    /// `FunctionSsa::conv`. `CallConv::Target` when the definition
    /// follows the target's own convention.
    pub conv: crate::badc_codegen::target::CallConv,
    pub n_locals: i64,
    /// Per-parameter type tags in declared order. The walker
    /// reads these to emit the C99 6.2.4 / 6.5.2.2-mandated
    /// entry-Mcpy for struct-by-value parameters: the caller
    /// passes the struct's address in `arg_reg[i]`, and the
    /// callee copies the bytes into its own local slot before
    /// the body runs. Empty when there were no parameters.
    pub param_tys: alloc::vec::Vec<i64>,
    /// The type each argument arrives as, which the entry converts to the
    /// parameter's (C99 6.9.1p10): an old-style definition's promoted
    /// types or its prior prototype's; `param_tys` otherwise.
    pub param_arrival_tys: alloc::vec::Vec<i64>,
    /// Per-parameter local-slot offsets the parser allocated
    /// for the callee's local copy of each struct-by-value
    /// param. Slot `0` (= no offset) means the param is a
    /// scalar / pointer / unhandled shape -- the walker
    /// skips the entry-Mcpy for those.
    pub param_local_slots: alloc::vec::Vec<i64>,
    /// Bit `i` set when declared parameter `i` (0..64) has `restrict` on its
    /// outermost pointer derivation (`T *restrict p` or `T p[restrict]`).
    pub restrict_params: u64,
    /// True when the declared return type is a struct value
    /// (`struct T` rather than `struct T *`). Walker uses
    /// this to lower `return s;` as the C99 ABI's
    /// out-pointer Mcpy: load the hidden out-pointer from
    /// `slot 2`, copy `sizeof(T)` bytes from `s` into it,
    /// then return.
    pub returns_struct: bool,
    /// Byte size of the returned struct when `returns_struct`
    /// is true. Zero otherwise.
    pub return_struct_size: i64,
    /// Declared return type tag. The walker classifies the host-ABI
    /// return convention (registers / x8 / out-pointer) from it.
    pub return_ty: i64,
    /// `slot` operand for the function's `Inst::AllocaInit`. Non-
    /// zero when the body contains an `alloca` call: codegen
    /// reserves a per-frame arena and uses this local slot for
    /// the running top. Zero when `alloca` is unused, in which
    /// case codegen treats AllocaInit as a no-op.
    pub alloca_top_slot: i64,
    /// `(base_offset, cells)` for each declared aggregate local (any cell
    /// count) and multi-cell scalar: the local occupies `base_offset ..=
    /// base_offset + cells - 1`. The walker seeds `FunctionSsa::multi_cell_slots`
    /// with these; slot coalescing reserves the interior cells, which carry
    /// no direct slot reference (reached only via the base address), and the
    /// scalar promotion reads the list as its candidate set. Empty when the
    /// function has no such local.
    pub multi_cell_slots: alloc::vec::Vec<(i64, i64)>,
    /// Base slot of each declared automatic object that is an array, or an
    /// aggregate with an array member at any depth. The walker seeds
    /// `FunctionSsa::array_slots` with these; a protected frame orders its
    /// storage above the other locals. Empty when the function declares
    /// no such object.
    pub array_slots: alloc::vec::Vec<i64>,
    /// Base slots of the objects of a GNU vector type, for `FunctionSsa::vector_objects`.
    pub vector_objects: alloc::vec::Vec<i64>,
    /// `(slot_off, align, size_bytes)` for each automatic object whose required
    /// alignment exceeds the 8-byte frame slot (C11 6.7.5 `_Alignas` / GNU
    /// `aligned`, or a type naturally aligned to 16). The walker packs these
    /// into `FunctionSsa::over_aligned` + `frame_align`. Empty when every
    /// automatic object fits the frame slots.
    pub over_aligned_slots: alloc::vec::Vec<(i64, i64, i64)>,
    /// Stack-protector classification of the declared automatic objects;
    /// the walker copies it onto `FunctionSsa::ssp`. See
    /// [`crate::badc_codegen::ir::SspFacts`].
    pub ssp: crate::badc_codegen::ir::SspFacts,
    /// `&&label` elements of this function's static initializers, as
    /// data slots awaiting a label address. The walk resolves each
    /// label to its basic block and seeds
    /// `FunctionSsa::label_data_relocs`. Empty for a function with no
    /// label-address initializer.
    pub label_data_slots: alloc::vec::Vec<crate::c5::compiler::PendingLabelReloc>,
    pub name: alloc::string::String,
    /// The `ent_pc` of each filter and `__finally` funclet, by
    /// [`SehFunclet::index`].
    pub funclet_pcs: alloc::vec::Vec<usize>,
}

/// Per-function AST. One instance lives on the active function in
/// [`super::compiler::Compiler`]; dropped at function exit.
/// An extended-asm statement as parsed, before the walker evaluates
/// its operands. `block` carries the template, constraints, and
/// clobbers; `operand_exprs` is parallel to `block.operands` and holds
/// each operand's parenthesised expression (an lvalue for an output, an
/// rvalue for an input). Referenced by index from [`Expr::InlineAsm`].
#[derive(Debug, Clone)]
pub(crate) struct AsmBlockAst {
    pub block: crate::badc_codegen::ir::AsmBlock,
    pub operand_exprs: Vec<ExprId>,
    /// `asm goto` label list, in source order; a template `%lK`
    /// reference names `labels[K]`. Empty for plain extended asm.
    pub labels: Vec<LabelId>,
    /// Per label, the cleanup calls the jump to it runs.
    pub cleanups: Vec<Vec<StmtId>>,
}

use crate::depth::expr_depth_limit;

#[derive(Debug, Default, Clone)]
pub(crate) struct Ast {
    pub exprs: Vec<Expr>,
    /// The height of each expression's tree: one more than its tallest
    /// operand's. Same length as `exprs` during parsing.
    pub(crate) expr_depth: Vec<u32>,
    /// `exprs.len()` at the entry of each open level of parser nesting. An
    /// expression that holds others out of its own fields is built inside
    /// the level its contents were parsed in.
    pub(crate) nest_marks: Vec<u32>,
    /// Set once a tree is taller than [`crate::depth::MAX_EXPR_DEPTH`].
    pub(crate) too_deep: bool,
    /// The parser's integer folds of this tree's expressions, by expression
    /// and fold mode. A fold reads only the expression's own tree, and an
    /// operand of a chain is asked for again at each operator after it.
    pub(crate) folds: core::cell::RefCell<crate::hash::HashMap<(ExprId, u8), Option<i64>>>,
    pub stmts: Vec<Stmt>,
    pub decls: Vec<Decl>,
    /// Extended inline-asm descriptors, indexed by [`Expr::InlineAsm`].
    /// Sparse: empty unless a function uses operand-carrying asm.
    pub asm_blocks: Vec<AsmBlockAst>,
    /// Source position columns. Same length as the matching arena;
    /// `expr_src[ExprId as usize]` is the position of that node.
    pub expr_src: Vec<SrcPos>,
    pub stmt_src: Vec<SrcPos>,
    pub decl_src: Vec<SrcPos>,
    /// Root statement of the function body -- a [`Stmt::Compound`]
    /// in well-formed C. `None` until the parser finishes the
    /// function definition.
    pub body: Option<StmtId>,
    /// The labels whose address is taken, a computed `goto`'s targets.
    pub label_addrs: Vec<LabelId>,
    /// Forward-fixup table for `goto`. `goto_targets[id as usize]`
    /// is `Some(StmtId)` once the matching labeled statement is
    /// seen; `None` while the label is still pending.
    pub goto_targets: Vec<Option<StmtId>>,
    /// The function type of a call's callee expression, keyed by its
    /// `ExprId`, for every call other than one naming a function: what
    /// the parse converted the arguments to, and the fixed count and
    /// convention the walker places them by. Absent where the callee's
    /// type carries no function type.
    pub callee_types: alloc::collections::BTreeMap<ExprId, crate::badc_codegen::symbol::FnType>,
    /// The truth `__builtin_expect` predicts for its value, keyed by the
    /// node the call became.
    pub expected: alloc::collections::BTreeMap<ExprId, bool>,
    /// `Expr::Ident` nodes that reference a block-scope `extern` which
    /// shadows an enclosing bound name (a local, parameter, or enum
    /// constant). The shadowed binding is restored at block exit, so the
    /// slot's class at walk time no longer reflects the external
    /// reference; the walker resolves a node listed here against the
    /// same-TU file-scope definition (if one exists) or a name-keyed
    /// cross-TU relocation, rather than re-reading the restored slot.
    /// Sparse: empty unless a block-scope extern shadows a local.
    pub block_extern_refs: Vec<ExprId>,
    /// The runtime check `-fsanitize=` attaches to an operation, keyed by
    /// its node.
    pub checks: alloc::collections::BTreeMap<ExprId, SanitizeCheck>,
    /// The runtime checks `-fsanitize=` attaches to the value a node yields
    /// wherever it is read as an rvalue, keyed by the node.
    pub value_checks: alloc::collections::BTreeMap<ExprId, alloc::vec::Vec<ValueCheck>>,
    /// The runtime check of the value a compound assignment or an increment
    /// computes, before its store converts it, keyed by the node.
    pub store_checks: alloc::collections::BTreeMap<ExprId, ValueCheck>,
    /// The runtime check of the address a dereference, subscript or member
    /// node accesses, keyed by the node.
    pub access_checks: alloc::collections::BTreeMap<ExprId, ValueCheck>,
    /// The value of a `long double` floating constant, as binary128
    /// container bits, where the target's format is wider than the
    /// binary64 its node's `bits` hold.
    pub long_double_lits: alloc::collections::BTreeMap<ExprId, u128>,
    /// The expression the source wrote where the parse built a lowering of
    /// it, keyed by the lowering's node; recorded for a Zig translation.
    pub source_forms: alloc::collections::BTreeMap<ExprId, Expr>,
    /// How the source spelled a node, where the node does not show it,
    /// keyed by the node; recorded for a Zig translation.
    pub spellings: alloc::collections::BTreeMap<ExprId, Spelling>,
    /// The function type a node leads to and the pointer levels above it,
    /// for the nodes the parse recorded one for; kept for a Zig translation.
    pub fn_types: alloc::collections::BTreeMap<ExprId, (crate::badc_codegen::symbol::FnType, i64)>,
    /// The function type a block-scope function pointer's declaration
    /// names and its pointer levels, keyed by the declaration; recorded for
    /// a Zig translation.
    pub decl_fn_types:
        alloc::collections::BTreeMap<DeclId, (crate::badc_codegen::symbol::FnType, i64)>,
    /// The `case` labels as written, by statement; recorded for a Zig translation.
    pub case_labels: alloc::collections::BTreeMap<StmtId, (CaseLabel, Option<CaseLabel>)>,
    /// The macro whose replacement list gave a constant, by its node;
    /// recorded for a Zig translation.
    pub literal_macros: alloc::collections::BTreeMap<ExprId, alloc::string::String>,
    /// The nodes the source wrote in parentheses (C17 6.5.1p5); recorded
    /// for a Zig translation.
    pub grouped: alloc::collections::BTreeSet<ExprId>,
    /// The member a member node names, by its position in the fields of
    /// its record, an anonymous member's promoted ones included; recorded
    /// for a Zig translation.
    pub members: alloc::collections::BTreeMap<ExprId, u32>,
}

/// A `case` label's expression, and its value before the conversion to the
/// promoted type of the controlling expression (C17 6.8.4.2p5).
pub(crate) type CaseLabel = (ExprId, i128);

/// How the source spelled a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spelling {
    /// An enumeration constant, by its symbol.
    Enumerator(u32),
    /// A character constant: `wide` for an `L`, `u` or `U` prefix.
    Char { wide: bool },
    /// `!x`, which the parse builds as `x == 0`.
    LogicalNot,
    /// `&f` of a function designator, whose node is the designator's.
    FunctionAddress,
    /// `&a` of an array, whose node is the array's, of type `ty`; `row` where
    /// the array is a row of an array of arrays.
    ArrayAddress { ty: i64, row: bool },
    /// `sizeof` of type name `ty`, of base or, where `alone`, name `typedef`.
    SizeofType {
        ty: i64,
        typedef: Option<u32>,
        alone: bool,
    },
    /// `sizeof` of an expression node.
    SizeofExpr(ExprId),
    /// A cast whose type name spells its base type with a typedef name,
    /// by its symbol.
    Typedef(u32),
    /// A cast the source wrote whose type name names no typedef.
    Cast,
    /// A `~` (C17 6.5.3.3p4), built as an exclusive or with all ones.
    BitNot,
    /// A mask the parse adds to keep an unsigned value to its type's
    /// width (C17 6.2.5p9).
    Mask,
    /// A string literal of `bytes` bytes, its terminator included.
    String { bytes: u32 },
    /// The first element of an array a string literal initializes, by the
    /// literal's node.
    StringInit(ExprId),
    /// A compound literal whose type name spells its base type with
    /// `typedef`, and of an array of arrays `row` the type of a row, which
    /// its node, holding the element type and their count, does not give.
    Literal {
        typedef: Option<u32>,
        row: Option<i64>,
    },
    /// `a[i]` selecting a row of an array of arrays, whose node is the step
    /// to the row; the row decays to a pointer of type `ty`.
    Row { ty: i64 },
    /// `*p` of a pointer to an array, whose node casts `p` to the pointer
    /// the array decays to.
    Pointee,
}

/// A runtime check of a node's value: the check, and what the value is
/// held to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ValueCheck {
    pub check: SanitizeCheck,
    pub test: ValueTest,
}

/// What a checked value is held to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ValueTest {
    /// A subscript of an array of `len` elements: below `len`, or up to it
    /// where only the address one past the last element is formed.
    Index { len: u64, one_past: bool },
    /// A `_Bool` loaded: its byte 0 or 1.
    Bool,
    /// An integer of `from`'s width and signedness converted to `to`'s,
    /// narrower: the value it keeps there equal to the value it had.
    Truncation { from: (u8, bool), to: (u8, bool) },
    /// A variable-length array bound: above 0, or not 0 for an unsigned one.
    Positive { signed: bool },
    /// Not 0, reported with no value, or with the address of the data
    /// object at `site` -- the `SourceLocation` a handler takes beside its
    /// data.
    NonZero { site: Option<i64> },
    /// A floating value converted to an integer type: above `lo` (or at it,
    /// `lo_inclusive`) and below `hi`, the bounds `f64` bit patterns; a
    /// `float` value (`single`) compared as the `double` it widens to, a
    /// `long double` held as its image (`wide`) through the routines.
    FloatRange {
        lo: u64,
        hi: u64,
        lo_inclusive: bool,
        single: bool,
        wide: bool,
    },
    /// An address accessed: not null where `null`, and with no bit of
    /// `align_mask` set; never where `short`, the object it designates
    /// having fewer bytes left than the access.
    Pointer {
        null: bool,
        align_mask: u64,
        short: bool,
    },
    /// A function pointer called: where not null and the function it
    /// points to carries a `-fsanitize=function` prefix, the prefix's
    /// hash equal to `hash`, the called type's.
    FunctionType {
        hash: crate::badc_codegen::op::FunctionTypeHash,
    },
}

/// A runtime check of the operation at a node (`-fsanitize=`): what it
/// tests, the site data its handler reads, and the handler, or `None` to
/// trap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SanitizeCheck {
    /// The [`crate::c5::compiler::sanitize::Check`] bits the node tests.
    pub checks: u32,
    /// Data offset of the site's handler data.
    pub data: i64,
    /// The handler's symbol, or `None` where the check traps.
    pub handler: Option<u32>,
}

/// Every data-segment byte offset an AST's nodes hold, passed to `$f` through
/// the binding the arenas are iterated with (`&` or `&mut`): one exhaustive
/// list for the linker's rebase, the compaction remap and the reachability.
macro_rules! visit_data_offsets {
    (@init $init:ident, $f:ident) => {
        match $init {
            LocalInit::Aggregate { src_data_off, .. }
            | LocalInit::Runtime {
                zero_init: Some(LocalInitPrelude::Template { src_data_off, .. }),
                ..
            } => $f(src_data_off),
            LocalInit::Runtime {
                zero_init: Some(LocalInitPrelude::Fill { .. }) | None,
                ..
            }
            | LocalInit::Fill { .. }
            | LocalInit::None
            | LocalInit::Scalar(..) => {}
        }
    };
    ($exprs:expr, $decls:expr, $f:ident) => {
        for expr in $exprs {
            match expr {
                Expr::StrLit { data_off, .. } => $f(data_off),
                Expr::Ident {
                    class,
                    val,
                    is_thread_local,
                    ..
                } if *class == crate::c5::token::Token::Glo as i64 && !*is_thread_local => $f(val),
                Expr::CompoundLiteral { init, .. } => visit_data_offsets!(@init init, $f),
                Expr::Ident { .. }
                | Expr::IntLit { .. }
                | Expr::FloatLit { .. }
                | Expr::Unary { .. }
                | Expr::LabelAddr { .. }
                | Expr::Binary { .. }
                | Expr::Ternary { .. }
                | Expr::Call { .. }
                | Expr::Member { .. }
                | Expr::Index { .. }
                | Expr::Cast { .. }
                | Expr::Assign { .. }
                | Expr::BitfieldAssign { .. }
                | Expr::CompoundAssign { .. }
                | Expr::PreInc { .. }
                | Expr::PostInc { .. }
                | Expr::Comma { .. }
                | Expr::ShortCircuit { .. }
                | Expr::Intrinsic { .. }
                | Expr::InlineAsm { .. }
                | Expr::Atomic { .. }
                | Expr::VlaBase { .. }
                | Expr::VlaSizeof { .. }
                | Expr::StmtExpr { .. }
                | Expr::CheckedArith { .. }
                | Expr::Simd { .. }
                | Expr::ShuffleVector { .. }
                | Expr::MsIntrinsic { .. }
                | Expr::MemTransfer { .. }
                | Expr::MemLoop { .. } => {}
            }
        }
        for decl in $decls {
            match decl {
                Decl::Local { init, .. } | Decl::StaticLocal { init, .. } => {
                    visit_data_offsets!(@init init, $f)
                }
                Decl::Vla { .. } | Decl::Tag { .. } => {}
            }
        }
    };
}

impl Expr {
    /// Call `f` with each operand. `false` for an expression that holds
    /// others out of its own fields -- the block of a statement expression,
    /// the initializer of a compound literal, the operands of an `asm`.
    fn operands(&self, mut f: impl FnMut(ExprId)) -> bool {
        match self {
            Expr::IntLit { .. }
            | Expr::FloatLit { .. }
            | Expr::StrLit { .. }
            | Expr::Ident { .. }
            | Expr::LabelAddr(_)
            | Expr::VlaBase { .. }
            | Expr::VlaSizeof { .. } => {}
            Expr::Unary { child, .. } | Expr::Cast { child, .. } => f(*child),
            Expr::Member { obj, .. } => f(*obj),
            Expr::PreInc { lvalue, .. } | Expr::PostInc { lvalue, .. } => f(*lvalue),
            Expr::Binary { lhs, rhs, .. }
            | Expr::Assign { lhs, rhs, .. }
            | Expr::CompoundAssign { lhs, rhs, .. }
            | Expr::Comma { lhs, rhs, .. }
            | Expr::ShortCircuit { lhs, rhs, .. } => {
                f(*lhs);
                f(*rhs);
            }
            Expr::Index { array, idx, .. } => {
                f(*array);
                f(*idx);
            }
            Expr::BitfieldAssign { obj, rhs, .. } => {
                f(*obj);
                f(*rhs);
            }
            Expr::ShuffleVector { a, b, .. } => {
                f(*a);
                f(*b);
            }
            Expr::MemTransfer { dst, src, .. } => {
                f(*dst);
                f(*src);
            }
            Expr::Ternary {
                cond,
                then_e,
                else_e,
                ..
            } => {
                f(*cond);
                f(*then_e);
                f(*else_e);
            }
            Expr::CheckedArith { a, b, dst, .. } => {
                f(*a);
                f(*b);
                f(*dst);
            }
            Expr::MemLoop { a, b, len, .. } => {
                f(*a);
                f(*b);
                f(*len);
            }
            Expr::Call { callee, args, .. } => {
                f(*callee);
                args.iter().for_each(|&a| f(a));
            }
            Expr::Intrinsic { args, .. }
            | Expr::Atomic { args, .. }
            | Expr::Simd { args, .. }
            | Expr::MsIntrinsic { args, .. } => args.iter().for_each(|&a| f(a)),
            Expr::CompoundLiteral { .. } | Expr::StmtExpr { .. } | Expr::InlineAsm(_) => {
                return false;
            }
        }
        true
    }
}

impl Ast {
    /// The walker borrows each completed tree while building SSA. Drop
    /// the parser's scratch space and trim the node and source arenas
    /// now that the parser will no longer append to them.
    pub(crate) fn finish_parsing(&mut self) {
        self.expr_depth = Vec::new();
        self.nest_marks = Vec::new();
        self.folds = Default::default();

        self.exprs.shrink_to_fit();
        self.stmts.shrink_to_fit();
        self.decls.shrink_to_fit();
        self.expr_src.shrink_to_fit();
        self.stmt_src.shrink_to_fit();
        self.decl_src.shrink_to_fit();
    }

    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn push_expr(&mut self, e: Expr, src: SrcPos) -> ExprId {
        let id = self.exprs.len() as ExprId;
        let depths = &self.expr_depth;
        let mut below = 0u32;
        let own = e.operands(|op| {
            below = below.max(depths.get(op as usize).copied().unwrap_or(0));
        });
        if !own {
            // What it holds was built since the level it is parsed in opened.
            let mark = self.nest_marks.last().map_or(0, |&m| m as usize);
            let inside = &depths[mark.min(depths.len())..];
            below = inside.iter().copied().max().unwrap_or(0);
        }
        self.too_deep |= below >= expr_depth_limit();
        self.expr_depth.push(below + 1);
        self.exprs.push(e);
        self.expr_src.push(src);
        id
    }

    pub(crate) fn push_stmt(&mut self, s: Stmt, src: SrcPos) -> StmtId {
        let id = self.stmts.len() as StmtId;
        self.stmts.push(s);
        self.stmt_src.push(src);
        id
    }

    pub(crate) fn push_decl(&mut self, d: Decl, src: SrcPos) -> DeclId {
        let id = self.decls.len() as DeclId;
        self.decls.push(d);
        self.decl_src.push(src);
        id
    }

    pub(crate) fn alloc_label(&mut self) -> LabelId {
        let id = self.goto_targets.len() as LabelId;
        self.goto_targets.push(None);
        id
    }

    pub(crate) fn resolve_label(&mut self, label: LabelId, target: StmtId) {
        self.goto_targets[label as usize] = Some(target);
    }

    pub(crate) fn expr(&self, id: ExprId) -> &Expr {
        &self.exprs[id as usize]
    }

    pub(crate) fn expr_mut(&mut self, id: ExprId) -> &mut Expr {
        // What the folds held for it was of the expression as it stood.
        self.folds.get_mut().retain(|&(e, _), _| e != id);
        &mut self.exprs[id as usize]
    }

    /// Value type of an expression node, falling back to `Ty::Int`
    /// for a node the type helper does not classify. Used by the
    /// statement-expression parser to type `({ ...; expr; })` from
    /// its last expression-statement.
    pub(crate) fn expr_value_ty(&self, id: ExprId) -> i64 {
        expr_ty(self.expr(id)).unwrap_or(crate::badc_codegen::types::Ty::Int as i64)
    }

    pub(crate) fn stmt(&self, id: StmtId) -> &Stmt {
        &self.stmts[id as usize]
    }

    /// The value of an integer literal, cast or negated.
    pub(crate) fn folded_int(&self, id: ExprId) -> Option<i64> {
        match self.expr(id) {
            Expr::IntLit { val, .. } => Some(*val),
            Expr::Cast { child, .. } => self.folded_int(*child),
            Expr::Unary {
                op: UnOp::Neg,
                child,
                ..
            } => self.folded_int(*child).map(i64::wrapping_neg),
            _ => None,
        }
    }

    /// Apply `f` to every data-segment byte offset stored on AST nodes.
    fn for_each_data_offset(&mut self, f: &mut impl FnMut(&mut i64)) {
        for check in self.checks.values_mut() {
            f(&mut check.data);
        }
        for value in self.value_checks.values_mut().flatten() {
            f(&mut value.check.data);
        }
        for value in self
            .store_checks
            .values_mut()
            .chain(self.access_checks.values_mut())
        {
            f(&mut value.check.data);
        }
        visit_data_offsets!(&mut self.exprs, &mut self.decls, f);
    }

    /// The offsets [`Self::for_each_data_offset`] rewrites, read in place.
    pub(crate) fn data_offsets(&self, mut f: impl FnMut(i64)) {
        let mut read = |off: &i64| f(*off);
        for check in self.checks.values() {
            read(&check.data);
        }
        for value in self.value_checks.values().flatten() {
            read(&value.check.data);
        }
        for value in self
            .store_checks
            .values()
            .chain(self.access_checks.values())
        {
            read(&value.check.data);
        }
        visit_data_offsets!(&self.exprs, &self.decls, read);
    }

    /// Rewrite the thread-local template offset every `Expr::Ident` naming
    /// a thread-local object records.
    pub(crate) fn remap_tls_offsets(&mut self, f: &mut impl FnMut(&mut i64)) {
        use crate::c5::token::Token;
        for expr in &mut self.exprs {
            if let Expr::Ident {
                class,
                val,
                is_thread_local: true,
                ..
            } = expr
                && *class == Token::Glo as i64
            {
                f(val);
            }
        }
    }

    pub(crate) fn decl(&self, id: DeclId) -> &Decl {
        &self.decls[id as usize]
    }

    /// The statements and expressions of the function's tree, by id: those
    /// reachable from its body. A rewound or unevaluated parse leaves its
    /// nodes in the arenas, unreachable.
    pub(crate) fn reachable(&self) -> Reachable {
        let mut seen = Reachable {
            stmts: alloc::vec![false; self.stmts.len()],
            exprs: alloc::vec![false; self.exprs.len()],
        };
        let mut work: Vec<Node> = self.body.map(Node::Stmt).into_iter().collect();
        while let Some(n) = work.pop() {
            let (marks, id) = match n {
                Node::Stmt(id) => (&mut seen.stmts, id),
                Node::Expr(id) => (&mut seen.exprs, id),
            };
            if !core::mem::replace(&mut marks[id as usize], true) {
                self.for_each_child(n, |c| work.push(c));
            }
        }
        seen
    }

    /// Each node `n` holds directly: the operands, the statements of a body,
    /// an initializer's expressions and an asm statement's operands.
    fn for_each_child(&self, n: Node, mut f: impl FnMut(Node)) {
        let mut e = |id: ExprId| f(Node::Expr(id));
        match n {
            Node::Expr(id) => match self.expr(id) {
                Expr::IntLit { .. }
                | Expr::FloatLit { .. }
                | Expr::StrLit { .. }
                | Expr::Ident { .. }
                | Expr::LabelAddr(_)
                | Expr::VlaBase { .. }
                | Expr::VlaSizeof { .. } => {}
                Expr::Unary { child, .. } | Expr::Cast { child, .. } => e(*child),
                Expr::Binary { lhs, rhs, .. }
                | Expr::Assign { lhs, rhs, .. }
                | Expr::CompoundAssign { lhs, rhs, .. }
                | Expr::Comma { lhs, rhs, .. }
                | Expr::ShortCircuit { lhs, rhs, .. } => {
                    e(*lhs);
                    e(*rhs);
                }
                Expr::Ternary {
                    cond,
                    then_e,
                    else_e,
                    ..
                } => [*cond, *then_e, *else_e].into_iter().for_each(e),
                Expr::Call { callee, args, .. } => {
                    e(*callee);
                    args.iter().copied().for_each(e);
                }
                Expr::Member { obj, .. } => e(*obj),
                Expr::Index { array, idx, .. } => {
                    e(*array);
                    e(*idx);
                }
                Expr::BitfieldAssign { obj, rhs, .. } => {
                    e(*obj);
                    e(*rhs);
                }
                Expr::PreInc { lvalue, .. } | Expr::PostInc { lvalue, .. } => e(*lvalue),
                Expr::Intrinsic { args, .. }
                | Expr::Atomic { args, .. }
                | Expr::Simd { args, .. }
                | Expr::MsIntrinsic { args, .. } => args.iter().copied().for_each(e),
                Expr::InlineAsm(idx) => self.asm_children(*idx, &mut f),
                Expr::CompoundLiteral { init, .. } => init_children(init, e),
                Expr::StmtExpr { block, .. } => f(Node::Stmt(*block)),
                Expr::CheckedArith { a, b, dst, .. } => [*a, *b, *dst].into_iter().for_each(e),
                Expr::ShuffleVector { a, b, .. } => {
                    e(*a);
                    e(*b);
                }
                Expr::MemTransfer { dst, src, .. } => {
                    e(*dst);
                    e(*src);
                }
                Expr::MemLoop { a, b, len, .. } => [*a, *b, *len].into_iter().for_each(e),
            },
            Node::Stmt(id) => {
                let mut s = |id: StmtId| f(Node::Stmt(id));
                match self.stmt(id) {
                    Stmt::Break
                    | Stmt::Continue
                    | Stmt::Goto(_)
                    | Stmt::VlaScopeEnter { .. }
                    | Stmt::VlaScopeExit { .. }
                    | Stmt::ScopeEnd(_)
                    | Stmt::SehLeave
                    | Stmt::SehFinallyCall(_) => {}
                    Stmt::Compound(body) => body.iter().copied().for_each(s),
                    Stmt::Expr(x) | Stmt::GotoIndirect(x) => f(Node::Expr(*x)),
                    Stmt::Return(x) => x.iter().for_each(|x| f(Node::Expr(*x))),
                    Stmt::If {
                        cond,
                        then_s,
                        else_s,
                    } => {
                        f(Node::Expr(*cond));
                        f(Node::Stmt(*then_s));
                        else_s.iter().for_each(|x| f(Node::Stmt(*x)));
                    }
                    Stmt::While { cond, body } | Stmt::DoWhile { body, cond } => {
                        f(Node::Expr(*cond));
                        f(Node::Stmt(*body));
                    }
                    Stmt::For {
                        init,
                        cond,
                        post,
                        body,
                    } => {
                        init.iter().for_each(|x| f(Node::Stmt(*x)));
                        cond.iter().chain(post).for_each(|x| f(Node::Expr(*x)));
                        f(Node::Stmt(*body));
                    }
                    Stmt::Switch { disc, body } => {
                        f(Node::Expr(*disc));
                        f(Node::Stmt(*body));
                    }
                    Stmt::Case { body, .. }
                    | Stmt::Default { body }
                    | Stmt::Labeled { body, .. } => s(*body),
                    Stmt::AsmGoto(idx) => self.asm_children(*idx, &mut f),
                    Stmt::Decl(d) => match self.decl(*d) {
                        Decl::Local { init, .. } | Decl::StaticLocal { init, .. } => {
                            init_children(init, |x| f(Node::Expr(x)))
                        }
                        Decl::Vla { dim, .. } => f(Node::Expr(*dim)),
                        Decl::Tag { .. } => {}
                    },
                    Stmt::CleanupJump { cleanups, jump } => {
                        cleanups.iter().copied().for_each(&mut s);
                        s(*jump);
                    }
                    Stmt::SehTry { body, handler, .. } => {
                        s(*body);
                        match handler {
                            SehHandler::Except { filter, body, .. } => {
                                f(Node::Expr(*filter));
                                f(Node::Stmt(*body));
                            }
                            SehHandler::Finally { body, .. } => f(Node::Stmt(*body)),
                        }
                    }
                }
            }
        }
    }

    /// An asm statement's operand expressions and the cleanups its jumps run.
    fn asm_children(&self, idx: u32, f: &mut impl FnMut(Node)) {
        let blk = &self.asm_blocks[idx as usize];
        blk.operand_exprs.iter().for_each(|x| f(Node::Expr(*x)));
        blk.cleanups
            .iter()
            .flatten()
            .for_each(|x| f(Node::Stmt(*x)));
    }
}

/// A node of a function's tree.
#[derive(Clone, Copy)]
enum Node {
    Stmt(StmtId),
    Expr(ExprId),
}

/// [`Ast::reachable`]: whether each statement and expression is in the
/// function's tree.
pub(crate) struct Reachable {
    pub stmts: Vec<bool>,
    pub exprs: Vec<bool>,
}

/// The expressions a local initializer evaluates.
fn init_children(init: &LocalInit, mut f: impl FnMut(ExprId)) {
    match init {
        LocalInit::Scalar(x) => f(*x),
        LocalInit::Runtime { elements, .. } => {
            for el in elements {
                if let RuntimeInitValue::Expr(x) = el.value {
                    f(x);
                }
            }
        }
        LocalInit::None | LocalInit::Aggregate { .. } | LocalInit::Fill { .. } => {}
    }
}

/// Read the type tag off an expression node. Returns `None` for
/// shapes that don't carry one (intrinsics carry their own `ty`).
pub(crate) fn expr_ty(e: &Expr) -> Option<i64> {
    match e {
        plain_ty_expr!(ty) => Some(*ty),
        Expr::Cast { to_ty, .. } => Some(*to_ty),
        // `sizeof <vla>` is a runtime `size_t`; c5 types it as `int`.
        Expr::VlaSizeof { .. } => Some(crate::badc_codegen::types::Ty::Int as i64),
        Expr::CompoundLiteral { ty, .. } => Some(*ty),
        // GNU C types `&&label` as `void *`.
        Expr::LabelAddr(_) => Some(crate::badc_codegen::types::void_ptr_ty()),
        // An asm statement carries no value type.
        Expr::InlineAsm(_) => None,
    }
}

/// The expression variants whose type tag is a plain `ty` field, bound as
/// `$t`. One list, so a reader and a rewriter of the tags cannot drift
/// apart. `Cast` and `CompoundLiteral` are excluded: each carries its tag
/// under another name or alongside a nested initializer.
macro_rules! plain_ty_expr {
    ($t:ident) => {
        Expr::IntLit { ty: $t, .. }
            | Expr::FloatLit { ty: $t, .. }
            | Expr::StrLit { ty: $t, .. }
            | Expr::Ident { ty: $t, .. }
            | Expr::Unary { ty: $t, .. }
            | Expr::Binary { ty: $t, .. }
            | Expr::Ternary { ty: $t, .. }
            | Expr::Call { ty: $t, .. }
            | Expr::Member { ty: $t, .. }
            | Expr::Index { ty: $t, .. }
            | Expr::Assign { ty: $t, .. }
            | Expr::BitfieldAssign { ty: $t, .. }
            | Expr::CompoundAssign { ty: $t, .. }
            | Expr::PreInc { ty: $t, .. }
            | Expr::PostInc { ty: $t, .. }
            | Expr::Comma { ty: $t, .. }
            | Expr::ShortCircuit { ty: $t, .. }
            | Expr::Intrinsic { ty: $t, .. }
            | Expr::Atomic { ty: $t, .. }
            | Expr::VlaBase { ty: $t, .. }
            | Expr::StmtExpr { ty: $t, .. }
            | Expr::CheckedArith { ty: $t, .. }
            | Expr::Simd { ty: $t, .. }
            | Expr::ShuffleVector { ty: $t, .. }
            | Expr::MsIntrinsic { ty: $t, .. }
            | Expr::MemTransfer { ty: $t, .. }
            | Expr::MemLoop { ty: $t, .. }
    };
}
pub(crate) use plain_ty_expr;

impl crate::badc_codegen::layout::DataOffsets for FinishedFunction {
    fn remap_data_offsets(&mut self, r: &dyn crate::badc_codegen::layout::DataRemap) {
        let Self {
            ast,
            ent_pc: _,
            end_pc: _,
            n_params: _,
            is_variadic: _,
            is_inline: _,
            is_always_inline: _,
            is_noinline: _,
            is_naked: _,
            is_noreturn: _,
            fenv_access: _,
            conv: _,
            n_locals: _,
            param_tys: _,
            param_arrival_tys: _,
            param_local_slots: _,
            restrict_params: _,
            returns_struct: _,
            return_struct_size: _,
            return_ty: _,
            alloca_top_slot: _,
            multi_cell_slots: _,
            array_slots: _,
            vector_objects: _,
            over_aligned_slots: _,
            ssp: _,
            label_data_slots,
            name: _,
            funclet_pcs: _,
        } = self;
        label_data_slots
            .retain_mut(|s| crate::badc_codegen::layout::remap_kept_u64(&mut s.data_offset, r));
        ast.remap_data_offsets(r);
    }
}

impl crate::badc_codegen::layout::DataOffsets for Ast {
    fn remap_data_offsets(&mut self, r: &dyn crate::badc_codegen::layout::DataRemap) {
        self.for_each_data_offset(&mut |off| crate::badc_codegen::layout::remap_self(off, r));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::BinOp;
    use crate::c5::token::Token;

    /// Hand-build `return a + 1;`: Ident + IntLit -> Binary ->
    /// Return statement. Confirms the arena indices line up and
    /// the source-position columns stay parallel.
    #[test]
    fn return_a_plus_one() {
        let mut ast = Ast::new();
        let src = SrcPos {
            line: 7,
            file: 0,
            offset: 0,
        };
        let a = ast.push_expr(
            Expr::Ident {
                sym: 42,
                ty: 1,
                class: Token::Loc as i64,
                val: -1,
                is_thread_local: false,
                array_size: 0,
            },
            src,
        );
        let one = ast.push_expr(Expr::IntLit { val: 1, ty: 1 }, src);
        let sum = ast.push_expr(
            Expr::Binary {
                op: BinOp::Add,
                lhs: a,
                rhs: one,
                ty: 1,
            },
            src,
        );
        let ret = ast.push_stmt(Stmt::Return(Some(sum)), src);
        ast.body = Some(ret);

        ast.folds.get_mut().insert((one, 0), Some(1));
        ast.nest_marks.reserve(4);
        ast.finish_parsing();
        assert_eq!(ast.expr_depth.capacity(), 0);
        assert_eq!(ast.nest_marks.capacity(), 0);
        assert!(ast.folds.borrow().is_empty());
        assert_eq!(ast.exprs.len(), 3);
        assert_eq!(ast.expr_src.len(), 3);
        assert_eq!(ast.stmts.len(), 1);
        assert!(matches!(ast.stmt(ret), Stmt::Return(Some(_))));
        if let Expr::Binary { lhs, rhs, .. } = ast.expr(sum) {
            assert_eq!(*lhs, a);
            assert_eq!(*rhs, one);
        } else {
            panic!("expected Binary at sum");
        }
    }

    /// Allocate two label ids before either is resolved (forward
    /// goto). Resolving one leaves the other pending; the slot
    /// shape matches what the parser will need during a
    /// `goto L1; ... goto L2; ... L1: ... L2: ...` sequence.
    #[test]
    fn label_forward_fixups() {
        let mut ast = Ast::new();
        let l1 = ast.alloc_label();
        let l2 = ast.alloc_label();
        assert_eq!(ast.goto_targets, alloc::vec![None, None]);
        let src = SrcPos {
            line: 1,
            file: 0,
            offset: 0,
        };
        let body1 = ast.push_stmt(Stmt::Break, src);
        ast.resolve_label(l1, body1);
        assert_eq!(ast.goto_targets[l1 as usize], Some(body1));
        assert_eq!(ast.goto_targets[l2 as usize], None);
    }
}
