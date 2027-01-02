//! High-level intermediate representation (HIR) produced by Fortran semantic analysis
//! and consumed directly by SSA lowering (`irgen`).

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::{BinaryOp, SubprogramKind, UnaryOp};
use super::span::Span;
use super::types::{BaseType, CharLen, ConstVal, DerivedId, FType, TypeTable};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProcId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ExternProcId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GlobalId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommonId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalId(pub u32);

/// Entire semantically analyzed Fortran compilation.
#[derive(Debug, Clone)]
pub struct HirProgram {
    pub types: TypeTable,
    pub commons: Vec<HirCommonBlock>,
    pub globals: Vec<HirGlobal>,
    pub procs: Vec<HirProc>,
    pub extern_procs: Vec<HirExternProc>,
    pub main_proc: Option<ProcId>,
}

/// Global `COMMON /name/` storage block shared across procedures and translation units.
#[derive(Debug, Clone)]
pub struct HirCommonBlock {
    pub id: CommonId,
    /// Original Fortran name (`None` for blank common).
    pub name: Option<String>,
    /// Linker symbol name (`<name>_` or `__BLNK__`).
    pub link_name: String,
    pub size: u64,
    pub align: u64,
    /// Optional static initial image (from `BLOCK DATA` or `DATA`).
    pub init_bytes: Option<Vec<u8>>,
}

/// Static global variable (module variable, `SAVE`d procedure local, or `DATA`-initialized local).
#[derive(Debug, Clone)]
pub struct HirGlobal {
    pub id: GlobalId,
    pub name: String,
    pub link_name: String,
    pub is_exported: bool,
    pub is_external_only: bool,
    pub ty: FType,
    pub is_allocatable: bool,
    pub is_pointer: bool,
    /// As `HirLocal::is_shared`.
    pub is_shared: bool,
    /// Optional raw byte initialization (for complex `DATA` / `EQUIVALENCE` overlaps).
    pub init_bytes: Option<Vec<u8>>,
    /// If set, this global aliases a COMMON block at `offset` instead of owning its own bytes.
    pub common_alias: Option<(CommonId, u64)>,
}

/// External procedure (external `SUBROUTINE`/`FUNCTION`, `BIND(C)`, or imported from `.mod`).
#[derive(Debug, Clone)]
pub struct HirExternProc {
    pub id: ExternProcId,
    pub link_name: String,
    pub ret_type: FType,
    pub has_explicit_interface: bool,
    pub ret_is_pointer: bool,
    pub ret_is_allocatable: bool,
}

/// Defined procedure (`PROGRAM`, `SUBROUTINE`, `FUNCTION`, module proc, or internal proc).
#[derive(Debug, Clone)]
pub struct HirProc {
    pub id: ProcId,
    pub name: String,
    pub link_name: String,
    pub kind: SubprogramKind,
    pub is_exported: bool,
    pub is_external_only: bool,
    /// Enclosing host procedure if this is an internal (`CONTAINS`) procedure.
    pub host_proc: Option<ProcId>,
    /// Local variables captured from the host frame (index in host's `locals`).
    pub host_captures: Vec<LocalId>,
    pub params: Vec<HirParam>,
    pub locals: Vec<HirLocal>,
    /// Local slot holding the function result (for `FUNCTION`).
    pub result_local: Option<LocalId>,
    pub ret_type: FType,
    pub ret_is_pointer: bool,
    pub ret_is_allocatable: bool,
    /// `FORMAT` statements keyed by numeric statement label.
    pub formats: BTreeMap<u32, String>,
    /// Equivalence storage groups among locals: `(group_size, group_align, [(local_id, byte_offset)])`.
    pub equiv_groups: Vec<HirEquivGroup>,
    pub body: Vec<HirStmt>,
    pub end_label: Option<u32>,
    pub span: Span,
    pub source_file: u32,
    pub entry: Option<HirEntry>,
    /// Has the BIND attribute: its interface is a C prototype's (F2018 18.3.6).
    pub bind_c: bool,
}

/// The part a procedure plays for a subprogram with ENTRY statements (15.6.2.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirEntry {
    /// Holds the body; its union dummies are optional and its first dummy after the
    /// alternate returns is the selector.
    Master,
    /// Forwards its arguments to `master` with `selector`, matching dummies by name.
    Thunk { master: ProcId, selector: u32 },
}

impl HirProc {
    pub fn new_stub(
        name: String,
        link_name: String,
        kind: SubprogramKind,
        ret_type: FType,
        is_exported: bool,
        is_external_only: bool,
        span: Span,
    ) -> Self {
        Self {
            id: ProcId(0),
            name,
            link_name,
            kind,
            is_exported,
            is_external_only,
            host_proc: None,
            host_captures: Vec::new(),
            params: Vec::new(),
            locals: Vec::new(),
            result_local: None,
            ret_type,
            ret_is_pointer: false,
            ret_is_allocatable: false,
            formats: BTreeMap::new(),
            equiv_groups: Vec::new(),
            body: Vec::new(),
            end_label: None,
            span,
            source_file: 0,
            entry: None,
            bind_c: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HirEquivGroup {
    pub size: u64,
    pub align: u64,
    pub members: Vec<(LocalId, u64)>,
}

#[derive(Debug, Clone)]
pub struct HirParam {
    pub ty: FType,
    pub is_optional: bool,
    pub is_value: bool,
    pub is_allocatable: bool,
    pub is_pointer: bool,
    /// TARGET or VOLATILE: the object may change other than through the dummy.
    pub is_shared: bool,
    pub is_intent_out: bool,
    pub is_alt_return: bool,
}

/// Storage class of a local variable in a procedure.
#[derive(Debug, Clone)]
pub enum LocalStorage {
    /// Stack-allocated value (or stack pointer for automatic arrays / dynamic strings).
    Stack,
    /// Dummy parameter passed by reference (pointer) or descriptor or value.
    Param { param_index: usize },
    /// Aliases a module or `SAVE`d static global.
    Global(GlobalId),
    /// Aliases a `COMMON` block at a constant byte offset.
    Common { block: CommonId, offset: u64 },
    /// Host-associated variable in an enclosing procedure (accessed via static link).
    HostVar { host_capture_idx: usize },
}

/// Runtime dimension bound expressions for explicit-shape / automatic arrays.
#[derive(Debug, Clone)]
pub struct HirDimExpr {
    pub lower: HirExpr,
    pub upper: Option<HirExpr>, // None for assumed-size `*`
}

#[derive(Debug, Clone)]
pub struct HirLocal {
    pub id: LocalId,
    pub name: String,
    pub ty: FType,
    pub storage: LocalStorage,
    pub is_allocatable: bool,
    pub is_pointer: bool,
    /// Another name can reach the storage: TARGET, VOLATILE, EQUIVALENCE, or the selector of an
    /// ASSOCIATE construct.
    pub is_shared: bool,
    /// True for `BLOCK`-local dynamic arrays/strings whose `alloca` runs at `BLOCK` entry.
    pub is_block_scoped: bool,
    /// Runtime dimension bounds for explicit-shape / automatic / assumed-size arrays.
    pub dim_exprs: Vec<HirDimExpr>,
    /// Runtime character length expression when `CharLen::Dynamic`.
    pub char_len_expr: Option<HirExpr>,
    /// If true, this local is initialized at procedure entry (non-SAVE default derived init).
    pub init_expr: Option<HirExpr>,
}

/// Typed executable statement.
#[derive(Debug, Clone)]
pub struct HirStmt {
    pub label: Option<u32>,
    pub kind: HirStmtKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum HirStmtKind {
    Assign {
        lhs: HirExpr,
        rhs: HirExpr,
    },
    PointerAssign {
        lhs: HirExpr,
        rhs: HirExpr,
    },
    If {
        cond: HirExpr,
        then_body: Vec<HirStmt>,
        else_ifs: Vec<(HirExpr, Vec<HirStmt>)>,
        else_body: Vec<HirStmt>,
        end_label: Option<u32>,
    },
    ArithmeticIf {
        cond: HirExpr,
        neg_label: u32,
        zero_label: u32,
        pos_label: u32,
    },
    SelectCase {
        expr: HirExpr,
        cases: Vec<HirCaseArm>,
        end_label: Option<u32>,
    },
    Do {
        id: u32,
        end_label: Option<u32>,
        header: HirDoHeader,
        body: Vec<HirStmt>,
    },
    Block {
        loop_id: u32,
        end_label: Option<u32>,
        scoped_allocs: Vec<LocalId>,
        scoped_allocatables: Vec<LocalId>,
        body: Vec<HirStmt>,
    },
    Exit {
        loop_id: u32,
    },
    Cycle {
        loop_id: u32,
    },
    Goto(u32),
    ComputedGoto {
        labels: Vec<u32>,
        expr: HirExpr,
    },
    AssignLabel {
        label: u32,
        var: HirExpr,
    },
    AssignedGoto {
        var: HirExpr,
        labels: Vec<u32>,
    },
    Continue,
    Stop {
        code: Option<HirExpr>,
        quiet: Option<HirExpr>,
        is_error: bool,
    },
    Return {
        alt: Option<HirExpr>,
    },
    Call {
        callee: HirCallee,
        args: Vec<HirCallArg>,
        /// Alternate return targets `[(1-based alt index, target label)]`.
        alt_returns: Vec<(i32, u32)>,
        is_elemental: bool,
    },
    IntrinsicSub {
        kind: IntrinsicSubKind,
        args: Vec<Option<HirExpr>>,
    },
    Allocate {
        char_len: Option<HirExpr>,
        objects: Vec<HirAllocObj>,
        stat: Option<HirExpr>,
        source: Option<HirExpr>,
        mold: Option<HirExpr>,
    },
    Deallocate {
        objects: Vec<HirExpr>,
        stat: Option<HirExpr>,
    },
    Nullify {
        objects: Vec<HirExpr>,
    },
    Where {
        mask: HirExpr,
        then_body: Vec<HirStmt>,
        else_wheres: Vec<(Option<HirExpr>, Vec<HirStmt>)>,
    },
    Forall {
        headers: Vec<HirForallTriplet>,
        mask: Option<HirExpr>,
        body: Vec<HirStmt>,
    },
    Write {
        unit: HirIoUnit,
        fmt: HirIoFmt,
        cond: HirIoCond,
        advance_no: bool,
        rec: Option<HirExpr>,
        modes: HirIoModes,
        items: Vec<HirIoItem>,
    },
    Read {
        unit: HirIoUnit,
        fmt: HirIoFmt,
        cond: HirIoCond,
        rec: Option<HirExpr>,
        modes: HirIoModes,
        items: Vec<HirIoItem>,
    },
    Open {
        unit: HirExpr,
        file: Option<HirExpr>,
        status: Option<HirExpr>,
        form: Option<HirExpr>,
        access: Option<HirExpr>,
        action: Option<HirExpr>,
        position: Option<HirExpr>,
        recl: Option<HirExpr>,
        cond: HirIoCond,
        newunit: Option<HirExpr>,
        modes: HirIoModes,
    },
    Close {
        unit: HirExpr,
        status: Option<HirExpr>,
        cond: HirIoCond,
    },
    FilePos {
        op: FilePosOp,
        unit: HirExpr,
        cond: HirIoCond,
    },
    Inquire {
        unit: Option<HirExpr>,
        file: Option<HirExpr>,
        exist: Option<HirExpr>,
        opened: Option<HirExpr>,
        cond: HirIoCond,
        size: Option<HirExpr>,
    },
}

/// The condition specifiers of an I/O statement (F2018 12.11): IOSTAT=, IOMSG=, and the
/// labels of ERR= and END=.
#[derive(Debug, Clone, Default)]
pub struct HirIoCond {
    pub iostat: Option<HirExpr>,
    pub iomsg: Option<HirExpr>,
    pub err: Option<u32>,
    pub end: Option<u32>,
}

/// The changeable connection modes an OPEN or a data transfer statement gives (F2018
/// 12.5.2), each a character expression, in the order [`IO_MODES`] names them.
pub type HirIoModes = [Option<HirExpr>; 6];

/// The mode specifiers and the values each takes, in the order of [`HirIoModes`].
pub const IO_MODES: [(&str, &[&str]); 6] = [
    ("blank", &["null", "zero"]),
    ("decimal", &["point", "comma"]),
    ("delim", &["apostrophe", "quote", "none"]),
    ("pad", &["yes", "no"]),
    (
        "round",
        &[
            "nearest",
            "up",
            "down",
            "zero",
            "compatible",
            "processor_defined",
        ],
    ),
    ("sign", &["plus", "suppress", "processor_defined"]),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePosOp {
    Rewind,
    Backspace,
    Endfile,
    Flush,
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum HirDoHeader {
    Infinite,
    While(HirExpr),
    Range {
        var: LocalId,
        start: HirExpr,
        end: HirExpr,
        step: Option<HirExpr>,
    },
}

#[derive(Debug, Clone)]
pub struct HirCaseArm {
    pub selectors: Option<Vec<HirCaseSelector>>,
    pub body: Vec<HirStmt>,
}

#[derive(Debug, Clone)]
pub enum HirCaseSelector {
    Single(HirExpr),
    Range {
        lo: Option<HirExpr>,
        hi: Option<HirExpr>,
    },
}

#[derive(Debug, Clone)]
pub struct HirAllocObj {
    pub target: HirExpr,
    pub bounds: Vec<HirDimExpr>,
}

#[derive(Debug, Clone)]
pub struct HirForallTriplet {
    pub var: LocalId,
    pub start: HirExpr,
    pub end: HirExpr,
    pub step: Option<HirExpr>,
}

#[derive(Debug, Clone)]
pub enum HirIoUnit {
    Stdout,
    Stdin,
    UnitNum(HirExpr),
    InternalString(HirExpr),
}

#[derive(Debug, Clone)]
pub struct HirNamelistEntry {
    pub name: String,
    pub target: HirExpr,
}

#[derive(Debug, Clone)]
pub enum HirIoFmt {
    ListDirected,
    Unformatted,
    Label(u32),
    Expr(HirExpr),
    Namelist {
        group: String,
        entries: Vec<HirNamelistEntry>,
    },
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum HirIoItem {
    Expr(HirExpr),
    ImpliedDo {
        items: Vec<HirIoItem>,
        var: LocalId,
        start: HirExpr,
        end: HirExpr,
        step: Option<HirExpr>,
    },
}

/// Callee target in HIR calls.
#[derive(Debug, Clone)]
pub enum HirCallee {
    Proc(ProcId),
    Extern(ExternProcId),
    /// Indirect call through a dummy procedure parameter.
    DummyProc(LocalId),
    /// Indirect call through a procedure pointer variable (local or module global).
    ProcPtr(Box<HirExpr>),
}

/// Whether a dummy parameter receives a trailing hidden character length in the ABI.
pub(crate) fn param_has_hidden_char_len(
    ty: &FType,
    is_allocatable: bool,
    is_pointer: bool,
) -> bool {
    ty.base.is_character()
        && !matches!(ty.base, BaseType::Character(CharLen::Deferred))
        && (!ty.uses_descriptor() || is_allocatable || is_pointer)
}

/// Whether a dummy parameter is passed directly by scalar register value in the ABI.
pub(crate) fn param_passed_by_value(ty: &FType, is_value: bool, is_optional: bool) -> bool {
    is_value && !is_optional && ty.is_scalar() && ty.base.is_direct_abi_scalar()
}

/// Whether a dummy of a procedure with the BIND attribute, `bind_c`, is a VALUE scalar of
/// derived type, which crosses the call as C passes the structure (F2018 18.3.6p2 (4)).
pub(crate) fn param_passed_as_c_struct(
    ty: &FType,
    is_value: bool,
    is_optional: bool,
    bind_c: bool,
) -> bool {
    bind_c && is_value && !is_optional && ty.is_scalar() && matches!(ty.base, BaseType::Derived(_))
}

/// One argument in a resolved HIR procedure call.
#[derive(Debug, Clone)]
pub enum HirCallArg {
    Expr {
        expr: HirExpr,
        pass_by_value: bool,
        /// See `param_passed_as_c_struct`.
        c_struct: bool,
        is_value: bool,
        may_write: bool,
        force_copy: bool,
        pass_as_descriptor: bool,
        is_proc_arg: bool,
        pass_char_len: bool,
        formal_is_opt_non_ap: bool,
        formal_is_pointer: bool,
        formal_is_assumed_rank: bool,
        formal_rank: usize,
    },
    /// Omitted `OPTIONAL` argument carrying formal ABI metadata.
    Absent {
        is_char: bool,
        pass_by_value: bool,
        base: BaseType,
    },
}

/// Standard intrinsic subroutines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntrinsicSubKind {
    CpuTime,
    SystemClock,
    DateAndTime,
    RandomNumber,
    RandomSeed,
    GetCommandArgument,
    GetEnvironmentVariable,
    MoveAlloc,
    Mvbits,
    CFPointer,
    Exit,
    ExecuteCommandLine,
}

/// Standard intrinsic functions (scalar, elemental, inquiry, and transformational).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntrinsicFnKind {
    // Type conversions
    Int,
    Nint,
    Floor,
    Ceiling,
    Real,
    Dble,
    Cmplx,
    Aimag,
    Conjg,
    Ichar,
    Char,
    Logical,
    Transfer,

    // Math (elemental)
    Abs,
    Mod,
    Modulo,
    Sign,
    Dim,
    Dprod,
    Max,
    Min,
    Sqrt,
    Exp,
    Log,
    Log10,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Sinh,
    Cosh,
    Tanh,
    Aint,
    Anint,
    Hypot,
    Erf,
    Erfc,
    Gamma,
    LogGamma,

    // Bit intrinsics (elemental)
    Iand,
    Ior,
    Ieor,
    Not,
    Ishft,
    Ishftc,
    Ibits,
    Btest,
    Ibset,
    Ibclr,
    Leadz,
    Trailz,
    Popcnt,
    Shiftl,
    Shiftr,
    Shifta,

    // Character intrinsics
    Len,
    LenTrim,
    Trim,
    Adjustl,
    Adjustr,
    Index,
    Scan,
    Verify,
    Repeat,
    Lge,
    Lgt,
    Lle,
    Llt,

    // Array inquiry & transformational intrinsics
    Size,
    Shape,
    Lbound,
    Ubound,
    Rank,
    StorageSize,
    Sum,
    Product,
    Maxval,
    Minval,
    Maxloc,
    Minloc,
    DotProduct,
    Matmul,
    Transpose,
    All,
    Any,
    Count,
    Pack,
    Unpack,
    Merge,
    Spread,
    Reshape,
    Cshift,
    Eoshift,
    Allocated,
    Associated,
    Present,

    // Numeric manipulation & inquiry
    Exponent,
    Fraction,
    Nearest,
    Rrspacing,
    Scale,
    SetExponent,
    Spacing,
    IeeeIsNan,
    IeeeIsFinite,
    IeeeValue,
    IsIostatEnd,
    IsIostatEor,

    // System & C interop
    CommandArgumentCount,
    Etime,
    CLoc,
    CAssociated,
    Null,
}

/// Typed expression node.
#[derive(Debug, Clone)]
pub struct HirExpr {
    pub ty: FType,
    pub kind: HirExprKind,
    pub span: Span,
}

impl HirExpr {
    pub fn new(ty: FType, kind: HirExprKind, span: Span) -> Self {
        Self { ty, kind, span }
    }
}

#[derive(Debug, Clone)]
pub enum HirExprKind {
    Const(ConstVal),
    Local(LocalId),
    Global(GlobalId),
    /// Reference to a procedure as an actual argument (e.g. `CALL FOO(DSIN)` or `CALL HYBRD(FCN, ...)`).
    ProcRef(HirCallee),
    /// Scalar element index `arr(i, j, ...)` (one index per dimension, all scalars).
    ArrayIndex {
        base: Box<HirExpr>,
        indices: Vec<HirExpr>,
    },
    /// Array section `arr(lo:hi:stride, j, ...)` producing an array of rank >= 1.
    ArraySection {
        base: Box<HirExpr>,
        subscripts: Vec<HirSubscript>,
    },
    /// Character substring `str(start:end)` (1-based inclusive).
    Substring {
        base: Box<HirExpr>,
        start: Option<Box<HirExpr>>,
        end: Option<Box<HirExpr>>,
    },
    /// Derived type component access `x%field`.
    Field {
        base: Box<HirExpr>,
        derived_id: DerivedId,
        field_idx: usize,
    },
    /// Implicit/explicit scalar or elemental type cast (e.g. `INTEGER -> REAL`, `REAL(4) -> REAL(8)`).
    Cast {
        expr: Box<HirExpr>,
        target_base: BaseType,
    },
    Unary {
        op: UnaryOp,
        expr: Box<HirExpr>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<HirExpr>,
        rhs: Box<HirExpr>,
    },
    ComplexCtor {
        re: Box<HirExpr>,
        im: Box<HirExpr>,
    },
    StructCtor {
        derived_id: DerivedId,
        fields: Vec<HirExpr>,
    },
    ArrayCtor {
        items: Vec<HirArrayCtorItem>,
        char_len: Option<Box<HirExpr>>,
    },
    Call {
        callee: HirCallee,
        args: Vec<HirCallArg>,
        is_elemental: bool,
        ret_is_pointer: bool,
        ret_is_allocatable: bool,
        /// The interface has the BIND attribute.
        bind_c: bool,
    },
    IntrinsicCall {
        kind: IntrinsicFnKind,
        args: Vec<Option<HirExpr>>,
    },
}

#[derive(Debug, Clone)]
pub enum HirSubscript {
    Scalar(HirExpr),
    Triplet {
        start: Option<Box<HirExpr>>,
        end: Option<Box<HirExpr>>,
        stride: Option<Box<HirExpr>>,
    },
    /// Vector subscript `a(idx_array)`.
    Vector(HirExpr),
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum HirArrayCtorItem {
    Expr(HirExpr),
    ImpliedDo {
        items: Vec<HirArrayCtorItem>,
        var: LocalId,
        start: HirExpr,
        end: HirExpr,
        step: Option<HirExpr>,
    },
}
