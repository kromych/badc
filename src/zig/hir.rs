//! Concrete monomorphized High-level Intermediate Representation (HIR) for Zig.
//!
//! Every expression in HIR has a concrete runtime `TypeId` and all comptime
//! evaluation, generic instantiation, and `inline` unrolling has completed.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::sema::comptime_val::ComptimeVal;
use super::span::{LineMap, Span};
use super::types::{CallConvKind, FileId, TypeId, TypeKind, TypeTable};
use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::softfloat::F128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FnId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ExternFnId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GlobalId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalId(pub u32);

/// The link name of the function that the program begins with.
pub const ENTRY_NAME: &str = "main";

#[derive(Debug, Clone)]
pub struct HirProgram {
    pub types: TypeTable,
    /// Global error table: error code `1 + idx` corresponds to `errors[idx]`.
    pub errors: Vec<String>,
    pub globals: Vec<HirGlobal>,
    pub extern_fns: Vec<HirExternFn>,
    pub fns: Vec<HirFn>,
    pub entry_fn: Option<FnId>,
    pub tests: Vec<HirTest>,
    pub debug_sources: Vec<(String, LineMap)>,
    /// Whether run-time safety checks are emitted, as in Debug and
    /// ReleaseSafe; `@setRuntimeSafety` sets it for the rest of a block.
    pub runtime_safety: bool,
    /// The functions of `std.builtin.panic` when the root file declares
    /// `panic`; empty, the built-in handler serves.
    pub panic_handlers: PanicHandlers,
    /// The compiler-rt routines the program calls, by name (`sin_f128`).
    pub float_routines: BTreeMap<String, FnId>,
    /// The names `@export` gives a definition besides its link name.
    pub export_aliases: Vec<HirExportAlias>,
}

/// A further symbol name for an exported function or variable: Zig keeps a
/// list of exports per declaration, each its own symbol.
#[derive(Debug, Clone)]
pub struct HirExportAlias {
    pub target: HirExportTarget,
    pub name: String,
    pub sym: HirSymbolOptions,
}

/// How a symbol binds and where its bytes go: the options of `@export`
/// and `@extern`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HirSymbolOptions {
    /// `.linkage = .weak`.
    pub weak: bool,
    pub visibility: HirVisibility,
    /// The object section of a definition, in the target's spelling.
    pub section: Option<String>,
    /// `.is_dll_import`: references go through the import address slot.
    pub dll_import: bool,
}

/// `std.builtin.SymbolVisibility`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HirVisibility {
    #[default]
    Default,
    Hidden,
    Protected,
}

/// The definition an `@export` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirExportTarget {
    Fn(FnId),
    Global(GlobalId),
}

/// The functions of `std.builtin.panic` a program calls: those of fixed
/// parameters, and the generic ones by the type of their operands.
#[derive(Debug, Clone, Default)]
pub struct PanicHandlers {
    pub fns: BTreeMap<PanicFn, FnId>,
    pub generic: BTreeMap<(PanicFn, TypeId), FnId>,
}

/// A function of Zig's panic namespace: `call` serves `@panic`, the rest
/// the run-time safety check each names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanicFn {
    Call,
    SentinelMismatch,
    UnwrapError,
    OutOfBounds,
    StartGreaterThanEnd,
    InactiveUnionField,
    SliceCastLenRemainder,
    ReachedUnreachable,
    UnwrapNull,
    CastToNull,
    IncorrectAlignment,
    InvalidErrorCode,
    IntegerOutOfBounds,
    IntegerOverflow,
    ShlOverflow,
    ShrOverflow,
    DivideByZero,
    ExactDivisionRemainder,
    IntegerPartOutOfBounds,
    CorruptSwitch,
    ShiftRhsTooBig,
    InvalidEnumValue,
    ForLenMismatch,
    CopyLenMismatch,
    MemcpyAlias,
    NoreturnReturned,
}

impl PanicFn {
    pub const ALL: [PanicFn; 26] = {
        use PanicFn::*;
        [
            Call,
            SentinelMismatch,
            UnwrapError,
            OutOfBounds,
            StartGreaterThanEnd,
            InactiveUnionField,
            SliceCastLenRemainder,
            ReachedUnreachable,
            UnwrapNull,
            CastToNull,
            IncorrectAlignment,
            InvalidErrorCode,
            IntegerOutOfBounds,
            IntegerOverflow,
            ShlOverflow,
            ShrOverflow,
            DivideByZero,
            ExactDivisionRemainder,
            IntegerPartOutOfBounds,
            CorruptSwitch,
            ShiftRhsTooBig,
            InvalidEnumValue,
            ForLenMismatch,
            CopyLenMismatch,
            MemcpyAlias,
            NoreturnReturned,
        ]
    };

    /// The function's name in the namespace.
    pub fn name(self) -> &'static str {
        use PanicFn::*;
        match self {
            Call => "call",
            SentinelMismatch => "sentinelMismatch",
            UnwrapError => "unwrapError",
            OutOfBounds => "outOfBounds",
            StartGreaterThanEnd => "startGreaterThanEnd",
            InactiveUnionField => "inactiveUnionField",
            SliceCastLenRemainder => "sliceCastLenRemainder",
            ReachedUnreachable => "reachedUnreachable",
            UnwrapNull => "unwrapNull",
            CastToNull => "castToNull",
            IncorrectAlignment => "incorrectAlignment",
            InvalidErrorCode => "invalidErrorCode",
            IntegerOutOfBounds => "integerOutOfBounds",
            IntegerOverflow => "integerOverflow",
            ShlOverflow => "shlOverflow",
            ShrOverflow => "shrOverflow",
            DivideByZero => "divideByZero",
            ExactDivisionRemainder => "exactDivisionRemainder",
            IntegerPartOutOfBounds => "integerPartOutOfBounds",
            CorruptSwitch => "corruptSwitch",
            ShiftRhsTooBig => "shiftRhsTooBig",
            InvalidEnumValue => "invalidEnumValue",
            ForLenMismatch => "forLenMismatch",
            CopyLenMismatch => "copyLenMismatch",
            MemcpyAlias => "memcpyAlias",
            NoreturnReturned => "noreturnReturned",
        }
    }

    /// Whether the function takes operands of the checked value's type.
    pub fn is_generic(self) -> bool {
        matches!(
            self,
            PanicFn::SentinelMismatch | PanicFn::InactiveUnionField
        )
    }

    /// The message of Zig's default handler for a check without operands.
    pub fn message(self) -> &'static str {
        use PanicFn::*;
        match self {
            ReachedUnreachable => "reached unreachable code",
            UnwrapNull => "attempt to use null value",
            CastToNull => "cast causes pointer to be null",
            IncorrectAlignment => "incorrect alignment",
            InvalidErrorCode => "invalid error code",
            IntegerOutOfBounds => "integer does not fit in destination type",
            IntegerOverflow => "integer overflow",
            ShlOverflow => "left shift overflowed bits",
            ShrOverflow => "right shift overflowed bits",
            DivideByZero => "division by zero",
            ExactDivisionRemainder => "exact division produced remainder",
            IntegerPartOutOfBounds => "integer part of floating point value out of bounds",
            CorruptSwitch => "switch on corrupt value",
            ShiftRhsTooBig => "shift amount is greater than the type size",
            InvalidEnumValue => "invalid enum value",
            ForLenMismatch => "for loop over objects with non-equal lengths",
            CopyLenMismatch => "source and destination arguments have non-equal lengths",
            MemcpyAlias => "@memcpy arguments alias",
            NoreturnReturned => "'noreturn' function returned",
            Call
            | SentinelMismatch
            | UnwrapError
            | OutOfBounds
            | StartGreaterThanEnd
            | InactiveUnionField
            | SliceCastLenRemainder => "",
        }
    }
}

#[derive(Debug, Clone)]
pub struct HirTest {
    pub name: String,
    /// The name Zig's test runner reports: `<namespace>.test.<name>`.
    pub fqn: String,
    pub fn_id: FnId,
}

#[derive(Debug, Clone)]
pub struct HirGlobal {
    pub id: GlobalId,
    pub name: String,
    pub link_name: String,
    pub ty: TypeId,
    pub is_const: bool,
    pub is_threadlocal: bool,
    pub is_extern: bool,
    /// The library an `extern` variable names, as `extern "c"` does.
    pub extern_lib: Option<String>,
    pub is_exported: bool,
    pub sym: HirSymbolOptions,
    /// An anonymous constant: equal ones share one address, as Zig interns
    /// comptime values.
    pub is_anon: bool,
    pub align: Option<u64>,
    pub init: HirGlobalInit,
    pub file: FileId,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum HirGlobalInit {
    Zero,
    Bytes {
        bytes: Vec<u8>,
        relocs: Vec<HirReloc>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum HirReloc {
    /// Relocate 8-byte pointer at `offset` to `target_global + addend`.
    Global {
        offset: usize,
        target: GlobalId,
        addend: i64,
    },
    /// Relocate 8-byte pointer at `offset` to a static byte blob (e.g. string literal or nested const struct).
    Bytes {
        offset: usize,
        bytes: Vec<u8>,
        align: usize,
        addend: i64,
        sub_relocs: Vec<HirReloc>,
    },
    /// Relocate 8-byte function pointer at `offset` to `FnId`.
    Fn { offset: usize, target: FnId },
    /// Relocate 8-byte function pointer at `offset` to `ExternFnId`.
    ExternFn { offset: usize, target: ExternFnId },
}

#[derive(Debug, Clone)]
pub struct HirExternFn {
    pub id: ExternFnId,
    pub name: String,
    pub link_name: String,
    pub extern_lib: Option<String>,
    pub align: Option<u64>,
    pub sym: HirSymbolOptions,
    pub params: Vec<TypeId>,
    pub ret: TypeId,
    pub is_varargs: bool,
    pub callconv: CallConvKind,
}

#[derive(Debug, Clone)]
pub struct HirLocal {
    pub id: LocalId,
    pub name: String,
    pub ty: TypeId,
    pub is_param: bool,
    /// Declared with `var`: the only kind of local an assignment may name.
    pub is_var: bool,
    pub align: Option<u64>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct HirFn {
    pub id: FnId,
    pub name: String,
    pub link_name: String,
    pub is_exported: bool,
    pub sym: HirSymbolOptions,
    /// An `align(N)` on the declaration: the alignment of its code.
    pub align: Option<u64>,
    /// Declared `noinline`: no call to it is inlined.
    pub is_noinline: bool,
    pub is_varargs: bool,
    pub callconv: CallConvKind,
    /// The `incoming_stack_alignment` of the convention's options.
    pub stack_align: Option<u64>,
    pub params: Vec<(LocalId, TypeId)>,
    pub ret: TypeId,
    pub locals: Vec<HirLocal>,
    pub body: HirBlock,
    pub file: FileId,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct HirBlock {
    pub label: Option<u32>,
    pub stmts: Vec<HirStmt>,
    pub result: Option<Box<HirExpr>>,
    pub ty: TypeId,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum HirStmt {
    InitLocal {
        local: LocalId,
        value: Option<HirExpr>,
        span: Span,
    },
    /// The value is complete before it is stored.
    Assign {
        lhs: HirExpr,
        rhs: HirExpr,
        span: Span,
    },
    /// Makes the place `holder` hold `member`, which later statements store.
    Activate {
        holder: HirExpr,
        member: Member,
        span: Span,
    },
    Expr(HirExpr),
    /// The statements after it in its block are from `file`, as those of
    /// an inlined function body are.
    SourceFile(FileId),
}

/// What an optional, an error union, or a union can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Member {
    /// The payload of an optional or an error union.
    Payload,
    /// A field of a union.
    Field(usize),
}

#[derive(Debug, Clone)]
pub struct HirExpr {
    pub kind: HirExprKind,
    pub ty: TypeId,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirUnaryOp {
    Not,
    Neg,
    NegWrap,
    BitNot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirBinOp {
    Add,
    AddWrap,
    AddSat,
    Sub,
    SubWrap,
    SubSat,
    Mul,
    MulWrap,
    MulSat,
    Div,
    Rem,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    ShlSat,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    LogAnd,
    LogOr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirCastKind {
    IntToInt,
    /// `@intCast`: `IntToInt` the safe modes check.
    IntCast,
    /// `@enumFromInt` of an enum: `IntToInt` the safe modes check.
    EnumFromInt,
    /// `@ptrCast` and its kin: `PtrToPtr` the safe modes check.
    PtrCast,
    /// `@ptrFromInt`: `IntToPtr` the safe modes check.
    PtrFromInt,
    Truncate,
    IntToFloat,
    FloatToInt,
    FloatToFloat,
    PtrToPtr,
    PtrToInt,
    IntToPtr,
    BitCast,
    BoolToInt,
    IntToBool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirOverflowOp {
    Add,
    Sub,
    Mul,
    Shl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirReduceOp {
    And,
    Or,
    Xor,
    Min,
    Max,
    Add,
    Mul,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirAtomicRmwOp {
    Xchg,
    Add,
    Sub,
    And,
    Nand,
    Or,
    Xor,
    Max,
    Min,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirBuiltinOp {
    Sqrt,
    Sin,
    Cos,
    Tan,
    Exp,
    Exp2,
    Log,
    Log2,
    Log10,
    Floor,
    Ceil,
    Trunc,
    Round,
    Abs,
    Min,
    Max,
    MulAdd,
    Clz,
    Ctz,
    PopCount,
    BitReverse,
    ByteSwap,
    DivExact,
    DivFloor,
    DivCeil,
    DivTrunc,
    Mod,
    Rem,
    ShlExact,
    ShrExact,
    Memcpy,
    Memset,
    Memmove,
    Panic,
    Trap,
    /// `@setRuntimeSafety(b)`, `b` a `Bool` constant.
    SetRuntimeSafety,
    /// The safe modes' checks of a slice's bounds: start, end, end with
    /// the result's sentinel, and the length with the operand's sentinel
    /// when it has one.
    CheckSlice,
    /// The safe modes' check that the element `args[0]` at a slice's end
    /// is the sentinel `args[1]` the slice names.
    CheckSentinel,
    /// The safe modes' check of the error code `args[0]`: no error when
    /// `args[1]` is true, any error of the program when `args[2]` is, and
    /// the codes that follow.
    CheckErrorCode,
    /// The safe modes' check that a `for` loop's operands, each given by
    /// its length, have the first one's.
    CheckForLens,
    /// The address the current function returns to.
    ReturnAddress,
    FrameAddress,
    /// `memory.size` of the memory its `Int` operand indexes, in 64 KiB pages.
    WasmMemorySize,
    /// `memory.grow` of the memory its `Int` operand indexes by the second
    /// operand: the size before, or -1.
    WasmMemoryGrow,
    ErrorName,
    /// `x catch unreachable` reaching its handler with the error code
    /// `args[0]`: the safe modes panic naming the error.
    UnwrapErrorPanic,
    TagName,
    Fence,
}

impl HirBuiltinOp {
    /// The compiler-rt routine family of a transcendental builtin: `sin`
    /// for `@sin`, whose `f128` routine is `sin_f128`.
    pub fn float_routine(self) -> Option<&'static str> {
        Some(match self {
            Self::Sin => "sin",
            Self::Cos => "cos",
            Self::Tan => "tan",
            Self::Exp => "exp",
            Self::Exp2 => "exp2",
            Self::Log => "log",
            Self::Log2 => "log2",
            Self::Log10 => "log10",
            _ => return None,
        })
    }
}

#[derive(Debug, Clone)]
pub struct HirSwitchCase {
    pub ranges: Vec<(BigInt, BigInt)>,
    pub body: HirExpr,
}

#[derive(Debug, Clone)]
pub struct HirAsmOutput {
    pub name: String,
    pub constraint: String,
    pub target: Option<HirExpr>,
    pub ty: TypeId,
}

#[derive(Debug, Clone)]
pub struct HirAsmInput {
    pub name: String,
    pub constraint: String,
    pub expr: HirExpr,
}

#[derive(Debug, Clone)]
pub enum HirExprKind {
    Void,
    /// A value of a comptime-only type, such as a type: it has no run-time
    /// representation, and analysis can take it from a block's result.
    Comptime(ComptimeVal),
    Undef,
    Null,
    Bool(bool),
    Int(i128),
    /// An integer outside the `i128` range: a `comptime_int`, or a value of
    /// an integer type wider than 128 bits.
    WideInt(BigInt),
    /// A float of the expression's type, exactly.
    Float(F128),
    ErrorCode(u16),
    /// An enum literal of type `@EnumLiteral()`, resolved by name when
    /// coerced to an enum, a union, or an optional or error union of one.
    EnumLiteral(String),
    /// Pointer to static constant bytes (with optional relocs).
    ConstData {
        bytes: Vec<u8>,
        align: usize,
        relocs: Vec<HirReloc>,
    },
    /// Aggregate constant materialized in static data (loaded by value).
    ConstAggregate {
        bytes: Vec<u8>,
        align: usize,
        relocs: Vec<HirReloc>,
    },
    FnAddr(FnId),
    ExternFnAddr(ExternFnId),

    Local(LocalId),
    Global(GlobalId),
    AddrOf(Box<HirExpr>),
    Deref(Box<HirExpr>),
    Field {
        base: Box<HirExpr>,
        field_idx: usize,
    },
    /// Byte offset pointer arithmetic (`ptr + byte_off` or `ptr - byte_off`).
    PtrByteOffset {
        base: Box<HirExpr>,
        byte_offset: i64,
    },
    Index {
        base: Box<HirExpr>,
        index: Box<HirExpr>,
    },
    /// Construct a slice `{ ptr, len }`.
    SliceInit {
        ptr: Box<HirExpr>,
        len: Box<HirExpr>,
    },
    SlicePtr(Box<HirExpr>),
    SliceLen(Box<HirExpr>),

    /// Optional operations.
    OptionalWrap(Box<HirExpr>),
    OptionalIsSome(Box<HirExpr>),
    /// The payload of an optional; `checked`, for `.?`, makes the safe
    /// modes panic on null.
    OptionalUnwrap {
        base: Box<HirExpr>,
        checked: bool,
    },

    /// Error union operations.
    ErrorUnionOk(Box<HirExpr>),
    ErrorUnionErr(Box<HirExpr>),
    ErrorUnionCode(Box<HirExpr>),
    ErrorUnionPayload(Box<HirExpr>),

    /// Tagged/untagged union operations.
    UnionInit {
        field_idx: usize,
        payload: Option<Box<HirExpr>>,
    },
    UnionTag(Box<HirExpr>),
    /// A union's field; `checked`, for an access the program makes, makes
    /// the safe modes panic when a tagged union has another field active.
    UnionPayload {
        base: Box<HirExpr>,
        field_idx: usize,
        checked: bool,
    },

    /// Struct / array / vector literals.
    StructInit(Vec<(usize, HirExpr)>),
    /// An array's elements, and the sentinel its type has after them.
    ArrayInit {
        elems: Vec<HirExpr>,
        sentinel: Option<Box<HirExpr>>,
    },
    VectorInit(Vec<HirExpr>),
    Splat {
        elem: Box<HirExpr>,
        sentinel: Option<Box<HirExpr>>,
    },
    Shuffle {
        a: Box<HirExpr>,
        b: Box<HirExpr>,
        mask: Vec<i32>,
    },
    Select {
        pred: Box<HirExpr>,
        a: Box<HirExpr>,
        b: Box<HirExpr>,
    },
    Reduce {
        op: HirReduceOp,
        val: Box<HirExpr>,
    },

    Unary {
        op: HirUnaryOp,
        operand: Box<HirExpr>,
    },
    Binary {
        op: HirBinOp,
        lhs: Box<HirExpr>,
        rhs: Box<HirExpr>,
    },
    Cast {
        kind: HirCastKind,
        operand: Box<HirExpr>,
    },
    OverflowOp {
        op: HirOverflowOp,
        lhs: Box<HirExpr>,
        rhs: Box<HirExpr>,
    },
    Builtin {
        op: HirBuiltinOp,
        args: Vec<HirExpr>,
    },
    VaStart,
    VaArg(Box<HirExpr>),
    VaCopy(Box<HirExpr>),
    VaEnd(Box<HirExpr>),
    AtomicLoad {
        ptr: Box<HirExpr>,
    },
    AtomicStore {
        ptr: Box<HirExpr>,
        val: Box<HirExpr>,
    },
    AtomicRmw {
        op: HirAtomicRmwOp,
        ptr: Box<HirExpr>,
        val: Box<HirExpr>,
    },
    Cmpxchg {
        ptr: Box<HirExpr>,
        expected: Box<HirExpr>,
        desired: Box<HirExpr>,
    },

    Call {
        /// Return the call in the caller's frame, or reject it.
        must_tail: bool,
        callee: FnId,
        args: Vec<HirExpr>,
        /// The source offset of the call's debug position: its `(`, as
        /// Zig's AstGen places it.
        at: u32,
    },
    CallExtern {
        /// As for `Call`.
        must_tail: bool,
        callee: ExternFnId,
        args: Vec<HirExpr>,
        /// The source offset of the call's debug position: its `(`, as
        /// Zig's AstGen places it.
        at: u32,
    },
    CallIndirect {
        /// As for `Call`.
        must_tail: bool,
        callee: Box<HirExpr>,
        args: Vec<HirExpr>,
        fn_ty: TypeId,
        /// The source offset of the call's debug position: its `(`, as
        /// Zig's AstGen places it.
        at: u32,
    },

    Block(HirBlock),
    If {
        cond: Box<HirExpr>,
        then_expr: Box<HirExpr>,
        else_expr: Option<Box<HirExpr>>,
    },
    While {
        label: u32,
        cond: Box<HirExpr>,
        cont: Option<Box<HirExpr>>,
        body: Box<HirExpr>,
        else_expr: Option<Box<HirExpr>>,
    },
    Switch {
        label: Option<u32>,
        cond: Box<HirExpr>,
        cases: Vec<HirSwitchCase>,
        else_expr: Option<Box<HirExpr>>,
    },
    Return(Option<Box<HirExpr>>),
    Break {
        label: u32,
        value: Option<Box<HirExpr>>,
    },
    Continue {
        label: u32,
    },
    Asm {
        template: Vec<u8>,
        outputs: Vec<HirAsmOutput>,
        inputs: Vec<HirAsmInput>,
        clobbers: Vec<String>,
        ret_output: Option<usize>,
        volatile: bool,
    },
    Unreachable,
    /// A run-time safety check the analysis decided fails, as Zig's
    /// `safetyPanic`: the panic it names, or `unreachable` with safety off.
    FailedCheck(PanicFn),
    /// The end of a naked function's body, as Zig's `zirRetImplicit`.
    NakedEnd,
}

/// Calls `$f` on each expression of the statements and result of the block
/// `$b`, borrowed as `$b` is, with `$iter` its iterator method.
macro_rules! each_block_expr {
    ($b:expr, $f:expr, $iter:ident) => {{
        let (b, f) = ($b, $f);
        for stmt in b.stmts.$iter() {
            match stmt {
                HirStmt::InitLocal { value, .. } => value.$iter().for_each(&mut *f),
                HirStmt::Assign { lhs, rhs, .. } => {
                    f(lhs);
                    f(rhs);
                }
                HirStmt::Activate { holder: e, .. } | HirStmt::Expr(e) => f(e),
                HirStmt::SourceFile(_) => {}
            }
        }
        b.result.$iter().for_each(|e| f(e));
    }};
}

/// Calls `$f` on each direct subexpression of the expression kind `$e`,
/// borrowed as `$e` is: `iter` and `as_ref` for `&`, `iter_mut` and
/// `as_mut` for `&mut`.
macro_rules! each_child {
    ($e:expr, $f:expr, $iter:ident, $as_ref:ident) => {{
        use HirExprKind as K;
        let f = $f;
        match $e {
            K::Void
            | K::Comptime(_)
            | K::Undef
            | K::Null
            | K::Bool(_)
            | K::Int(_)
            | K::WideInt(_)
            | K::Float(_)
            | K::ErrorCode(_)
            | K::EnumLiteral(_)
            | K::ConstData { .. }
            | K::ConstAggregate { .. }
            | K::FnAddr(_)
            | K::ExternFnAddr(_)
            | K::Local(_)
            | K::Global(_)
            | K::Continue { .. }
            | K::Unreachable
            | K::FailedCheck(_)
            | K::VaStart
            | K::NakedEnd => {}
            K::AddrOf(e)
            | K::Deref(e)
            | K::SlicePtr(e)
            | K::SliceLen(e)
            | K::OptionalWrap(e)
            | K::OptionalIsSome(e)
            | K::ErrorUnionOk(e)
            | K::ErrorUnionErr(e)
            | K::ErrorUnionCode(e)
            | K::ErrorUnionPayload(e)
            | K::UnionTag(e)
            | K::Field { base: e, .. }
            | K::PtrByteOffset { base: e, .. }
            | K::OptionalUnwrap { base: e, .. }
            | K::UnionPayload { base: e, .. }
            | K::Reduce { val: e, .. }
            | K::Unary { operand: e, .. }
            | K::Cast { operand: e, .. }
            | K::VaArg(e)
            | K::VaCopy(e)
            | K::VaEnd(e)
            | K::AtomicLoad { ptr: e } => f(e),
            K::Index { base: a, index: b }
            | K::SliceInit { ptr: a, len: b }
            | K::Shuffle { a, b, .. }
            | K::Binary { lhs: a, rhs: b, .. }
            | K::OverflowOp { lhs: a, rhs: b, .. }
            | K::AtomicStore { ptr: a, val: b }
            | K::AtomicRmw { ptr: a, val: b, .. } => {
                f(a);
                f(b);
            }
            K::Select { pred, a, b } => {
                f(pred);
                f(a);
                f(b);
            }
            K::Cmpxchg {
                ptr,
                expected,
                desired,
            } => {
                f(ptr);
                f(expected);
                f(desired);
            }
            K::UnionInit { payload, .. } => payload.$iter().for_each(|e| f(e)),
            K::StructInit(fields) => fields.$iter().for_each(|(_, e)| f(e)),
            K::Splat { elem, sentinel } => {
                f(elem);
                sentinel.$iter().for_each(|e| f(e));
            }
            K::ArrayInit { elems, sentinel } => {
                elems.$iter().for_each(&mut *f);
                sentinel.$iter().for_each(|e| f(e));
            }
            K::VectorInit(elems)
            | K::Builtin { args: elems, .. }
            | K::Call { args: elems, .. }
            | K::CallExtern { args: elems, .. } => elems.$iter().for_each(&mut *f),
            K::CallIndirect { callee, args, .. } => {
                f(callee);
                args.$iter().for_each(&mut *f);
            }
            K::Block(block) => each_block_expr!(block, f, $iter),
            K::If {
                cond,
                then_expr,
                else_expr,
            } => {
                f(cond);
                f(then_expr);
                else_expr.$iter().for_each(|e| f(e));
            }
            K::While {
                cond,
                cont,
                body,
                else_expr,
                ..
            } => {
                f(cond);
                cont.$iter().chain(else_expr.$iter()).for_each(|e| f(e));
                f(body);
            }
            K::Switch {
                cond,
                cases,
                else_expr,
                ..
            } => {
                f(cond);
                cases.$iter().for_each(|HirSwitchCase { body, .. }| f(body));
                else_expr.$iter().for_each(|e| f(e));
            }
            K::Return(e) | K::Break { value: e, .. } => e.$iter().for_each(|e| f(e)),
            K::Asm {
                outputs, inputs, ..
            } => {
                (outputs.$iter())
                    .filter_map(|o| o.target.$as_ref())
                    .for_each(&mut *f);
                inputs.$iter().for_each(|HirAsmInput { expr, .. }| f(expr));
            }
        }
    }};
}

impl HirBlock {
    /// Calls `f` on each expression of the block's statements and its result.
    pub fn for_each_expr(&self, f: &mut dyn FnMut(&HirExpr)) {
        each_block_expr!(self, f, iter)
    }

    /// `for_each_expr`, with each expression borrowed mutably.
    pub fn for_each_expr_mut(&mut self, f: &mut dyn FnMut(&mut HirExpr)) {
        each_block_expr!(self, f, iter_mut)
    }
}

impl HirExpr {
    /// Whether evaluating the expression writes no memory: a constant, a read
    /// of a variable, of a field or element, or through a pointer that is not
    /// volatile, or arithmetic and literals of those. A safety check counts as
    /// writing nothing: when it fails it does not return, so no operand is read
    /// after.
    pub fn writes_nothing(&self, types: &TypeTable) -> bool {
        use HirExprKind as K;
        match &self.kind {
            K::Void | K::Comptime(_) | K::Undef | K::Null | K::Bool(_) | K::Int(_) => true,
            K::WideInt(_) | K::Float(_) | K::ErrorCode(_) | K::EnumLiteral(_) => true,
            K::ConstData { .. } | K::ConstAggregate { .. } | K::FnAddr(_) => true,
            K::ExternFnAddr(_) | K::Local(_) | K::Global(_) => true,
            K::Deref(p) => {
                let volatile = matches!(types.get(p.ty), TypeKind::Pointer(i) if i.is_volatile);
                !volatile && p.writes_nothing(types)
            }
            K::AddrOf(x) | K::SlicePtr(x) | K::SliceLen(x) | K::OptionalIsSome(x) => {
                x.writes_nothing(types)
            }
            K::ErrorUnionOk(x) | K::ErrorUnionErr(x) | K::ErrorUnionCode(x) => {
                x.writes_nothing(types)
            }
            K::ErrorUnionPayload(x) | K::UnionTag(x) => x.writes_nothing(types),
            K::Field { base, .. } | K::PtrByteOffset { base, .. } => base.writes_nothing(types),
            K::OptionalUnwrap { base, .. } | K::UnionPayload { base, .. } => {
                base.writes_nothing(types)
            }
            K::Unary { operand, .. } | K::Cast { operand, .. } => operand.writes_nothing(types),
            K::OptionalWrap(_)
            | K::SliceInit { .. }
            | K::UnionInit { .. }
            | K::StructInit(_)
            | K::ArrayInit { .. }
            | K::VectorInit(_)
            | K::Splat { .. } => {
                let mut pure = true;
                self.for_each_child(&mut |e| pure = pure && e.writes_nothing(types));
                pure
            }
            K::Index { base: a, index: b }
            | K::Binary { lhs: a, rhs: b, .. }
            | K::OverflowOp { lhs: a, rhs: b, .. } => {
                a.writes_nothing(types) && b.writes_nothing(types)
            }
            _ => false,
        }
    }

    /// Calls `f` on each direct subexpression.
    pub fn for_each_child(&self, f: &mut dyn FnMut(&HirExpr)) {
        each_child!(&self.kind, f, iter, as_ref)
    }

    /// `for_each_child`, with each subexpression borrowed mutably.
    pub fn for_each_child_mut(&mut self, f: &mut dyn FnMut(&mut HirExpr)) {
        each_child!(&mut self.kind, f, iter_mut, as_mut)
    }
}

/// What the storage of a place belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Root {
    Local(LocalId),
    Global(GlobalId),
    /// Whatever a pointer points to.
    Pointee,
}

/// Whether a value and its destination may overlap.
pub struct Overlap<'a> {
    pub types: &'a TypeTable,
    /// Whether no pointer reaches a local.
    pub private: &'a dyn Fn(LocalId) -> bool,
}

impl Overlap<'_> {
    /// Whether the value `e` may be another one after a part of the place
    /// `dest` is stored to, or its evaluation may store something.
    pub fn depends(&self, e: &HirExpr, dest: &HirExpr) -> bool {
        !e.writes_nothing(self.types) || self.reads(e, self.root(dest))
    }

    fn through_pointer(&self, base: &HirExpr) -> bool {
        matches!(self.types.get(base.ty), TypeKind::Pointer(_))
    }

    fn root(&self, place: &HirExpr) -> Root {
        match &place.kind {
            HirExprKind::Local(l) => Root::Local(*l),
            HirExprKind::Global(g) => Root::Global(*g),
            HirExprKind::Index { base, .. } if self.through_pointer(base) => Root::Pointee,
            HirExprKind::Field { base, .. }
            | HirExprKind::Index { base, .. }
            | HirExprKind::OptionalUnwrap { base, .. }
            | HirExprKind::UnionPayload { base, .. }
            | HirExprKind::ErrorUnionPayload(base) => self.root(base),
            _ => Root::Pointee,
        }
    }

    fn reads(&self, e: &HirExpr, dest: Root) -> bool {
        let own = match (&e.kind, dest) {
            (HirExprKind::Local(l), Root::Local(d)) => *l == d,
            (HirExprKind::Local(l), Root::Pointee) => !(self.private)(*l),
            (HirExprKind::Global(g), Root::Global(d)) => *g == d,
            (HirExprKind::Global(_), Root::Pointee) | (HirExprKind::Deref(_), _) => true,
            (HirExprKind::Index { base, .. }, _) => self.through_pointer(base),
            (HirExprKind::AddrOf(place), _) => return self.address_reads(place, dest),
            _ => false,
        };
        let mut found = own;
        e.for_each_child(&mut |c| found = found || self.reads(c, dest));
        found
    }

    /// `reads` for the address of `place`, which loads only pointers and indices.
    fn address_reads(&self, place: &HirExpr, dest: Root) -> bool {
        match &place.kind {
            HirExprKind::Local(_) | HirExprKind::Global(_) => false,
            HirExprKind::Field { base, .. }
            | HirExprKind::OptionalUnwrap { base, .. }
            | HirExprKind::UnionPayload { base, .. }
            | HirExprKind::ErrorUnionPayload(base) => self.address_reads(base, dest),
            HirExprKind::Deref(p) => self.reads(p, dest),
            HirExprKind::Index { base, index } if !self.through_pointer(base) => {
                self.address_reads(base, dest) || self.reads(index, dest)
            }
            _ => true,
        }
    }
}
