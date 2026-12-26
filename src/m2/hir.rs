use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use super::diag::ParseError;
use super::span::Span;
use super::types::{M2TypeId, PackedField, TypeTable};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlobalId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProcId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LocalId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ParamId(pub u32);

impl GlobalId {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl ProcId {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl LocalId {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl ParamId {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConstVal {
    Int(i128),
    Real(crate::badc_codegen::softfloat::F128),
    Complex(
        crate::badc_codegen::softfloat::F128,
        crate::badc_codegen::softfloat::F128,
    ),
    Char(u32),
    Bool(bool),
    Set(u64),
    WideSet(Vec<u64>),
    /// A string constant's bytes, without a terminating 0C.
    String(Vec<u8>),
    Nil,
    Aggregate(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct GlobalVar {
    /// The link name: the module path and the identifier joined by `__`.
    pub name: String,
    /// The name as Modula-2 qualifies it: the module path and the
    /// identifier joined by `.`.
    pub qualified_name: String,
    pub ty: M2TypeId,
    pub exported: bool,
    /// A variable another unit defines: a reference to `name`.
    pub external: bool,
    pub address: Option<u64>,
    pub span: Span,
    pub decl_line: u32,
}

#[derive(Debug, Clone)]
pub struct ParamVar {
    pub name: String,
    pub ty: M2TypeId,
    pub is_var: bool,
    pub allow_nil: bool,
    pub captured: bool,
    pub span: Span,
    pub decl_line: u32,
}

#[derive(Debug, Clone)]
pub struct LocalVar {
    pub name: String,
    pub ty: M2TypeId,
    pub captured: bool,
    pub span: Span,
    pub decl_line: u32,
}

#[derive(Debug, Clone)]
pub struct TypedProc {
    pub id: ProcId,
    /// Link symbol, including module and enclosing procedure names.
    pub name: String,
    /// The identifier in the heading, absent for compiler-generated bodies.
    pub source_name: Option<String>,
    pub params: Vec<ParamVar>,
    pub return_type: Option<M2TypeId>,
    /// The result is written `: [T]`; see `ProcSig::optional_result`.
    pub optional_result: bool,
    /// The value a call that omits the optional last parameter passes.
    pub default_arg: Option<ConstVal>,
    pub locals: Vec<LocalVar>,
    pub body: Vec<TypedStmt>,
    pub except_body: Option<Vec<TypedStmt>>,
    pub defined: bool,
    pub exported: bool,
    pub parent: Option<ProcId>,
    pub depth: u32,
    pub needs_static_link: bool,
    pub has_capture_frame: bool,
    pub is_main: bool,
    pub module_priority: Option<i64>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct TypedProgram {
    pub types: TypeTable,
    pub globals: Vec<GlobalVar>,
    pub procs: Vec<TypedProc>,
    pub init_procs: Vec<ProcId>,
    /// The link names of plain definition modules' declarations defined elsewhere.
    pub defined_elsewhere: BTreeSet<String>,
    pub finally_procs: Vec<ProcId>,
    pub main_proc: Option<ProcId>,
    pub uses_exceptions: bool,
    pub uses_args: bool,
    pub uses_protection: bool,
    pub uses_termination: bool,
    pub warnings: Vec<ParseError>,
}

#[derive(Debug, Clone)]
pub struct TypedStmt {
    pub kind: TypedStmtKind,
    pub line: u32,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum TypedStmtKind {
    Assign {
        target: TypedLValue,
        value: TypedExpr,
    },
    Call {
        callee: Callee,
        args: Vec<TypedArg>,
        return_ty: M2TypeId,
    },
    If {
        cond: TypedExpr,
        then_body: Vec<TypedStmt>,
        elsifs: Vec<(TypedExpr, Vec<TypedStmt>)>,
        else_body: Option<Vec<TypedStmt>>,
    },
    Case {
        expr: TypedExpr,
        branches: Vec<TypedCaseBranch>,
        else_body: Option<Vec<TypedStmt>>,
    },
    While {
        cond: TypedExpr,
        body: Vec<TypedStmt>,
    },
    Repeat {
        body: Vec<TypedStmt>,
        until: TypedExpr,
    },
    Loop {
        body: Vec<TypedStmt>,
    },
    For {
        var: TypedLValue,
        var_ty: M2TypeId,
        start: TypedExpr,
        end: TypedExpr,
        step: i128,
        body: Vec<TypedStmt>,
    },
    With {
        target: TypedLValue,
        base_local: LocalId,
        body: Vec<TypedStmt>,
    },
    Exit,
    Return(Option<TypedExpr>),
    Retry,
    Inc {
        target: TypedLValue,
        amount: Option<TypedExpr>,
    },
    Dec {
        target: TypedLValue,
        amount: Option<TypedExpr>,
    },
    Incl {
        target: TypedLValue,
        elem: TypedExpr,
        low: i128,
    },
    Excl {
        target: TypedLValue,
        elem: TypedExpr,
        low: i128,
    },
    Halt(Option<TypedExpr>),
    MemFill {
        addr: TypedExpr,
        val: TypedExpr,
        len: TypedExpr,
    },
    Seq(Vec<TypedStmt>),
    /// GNU Modula-2's ASM statement; `args` is parallel to the operands.
    Asm {
        code: AsmCode,
        args: Vec<TypedAsmArg>,
    },
}

/// An ASM statement's template, classified operands and clobbers, as
/// `Inst::InlineAsm` takes them.
#[derive(Debug, Clone)]
pub struct AsmCode(pub(crate) Box<crate::badc_codegen::ir::AsmBlock>);

/// An ASM operand: the address of an output or a memory operand, the value
/// of any other input.
#[derive(Debug, Clone)]
pub enum TypedAsmArg {
    Address(TypedLValue),
    Value(TypedExpr),
}

#[derive(Debug, Clone)]
pub struct TypedCaseBranch {
    pub labels: Vec<(i128, i128)>,
    pub body: Vec<TypedStmt>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaticLinkSource {
    None,
    CurrentFrame,
    Walk(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExternPrim {
    Malloc,
    Free,
    PutChar,
    GetChar,
    Fflush,
    Exit,
    FOpen,
    FClose,
    FGetC,
    FPutC,
    FRead,
    FWrite,
    FSeek,
    FTell,
    FflushStream,
    Sqrt,
    ExcAllocSource,
    ExcRaise,
    /// SYSTEM.THROW: raises an exception of the reserved throw source.
    ExcThrow,
    ExcCurrentNumber,
    ExcCurrentSource,
    ExcIsHandling,
    ExcGetMessage,
    ArgCount,
    ArgGet,
    CoroInit,
    CoroSwitch,
    ProtGet,
    ProtSet,
    M2Trap,
    Time,
    TermIsTerminating,
    TermHasHalted,
    StrLen,
    WriteFd,
    FileNo,
}

#[derive(Debug, Clone)]
pub enum Callee {
    Direct {
        proc: ProcId,
        static_link: StaticLinkSource,
    },
    Indirect(Box<TypedExpr>),
    Extern(ExternPrim),
    Foreign {
        symbol: String,
        sig: super::types::ProcSig,
        is_variadic: bool,
        c_abi: bool,
        /// Its constant string arguments were read with C's escape sequences.
        c_escapes: bool,
    },
}

#[derive(Debug, Clone)]
pub struct ByteHighInfo {
    pub dims: Vec<OpenDimLen>,
    pub elem_stride: u64,
    pub unit_size: u64,
}

#[derive(Debug, Clone)]
pub enum OpenDimLen {
    Const(u64),
    ParamHigh {
        param: ParamId,
        dim: u32,
    },
    UpvalueHigh {
        hops: u32,
        owner: ProcId,
        param: ParamId,
        dim: u32,
    },
    ByteHigh(Box<ByteHighInfo>),
}

#[derive(Debug, Clone)]
pub enum OpenArraySource {
    LValue(TypedLValue),
    StringLit(Vec<u8>),
    OpenParam(TypedLValue),
    TempExpr(Box<TypedExpr>),
}

#[derive(Debug, Clone)]
pub enum TypedArg {
    Value(TypedExpr),
    Var(TypedLValue),
    OpenArray {
        source: OpenArraySource,
        dims: Vec<OpenDimLen>,
        elem_ty: M2TypeId,
        is_var: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpvalueTarget {
    Local(LocalId),
    Param { id: ParamId, is_var: bool },
}

#[derive(Debug, Clone)]
pub struct TypedLValue {
    pub kind: TypedLValueKind,
    pub ty: M2TypeId,
    pub line: u32,
    pub span: Span,
}

impl TypedLValue {
    pub(crate) fn packed(&self) -> Option<PackedField> {
        match self.kind {
            TypedLValueKind::Field { packed, .. } => packed,
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum TypedLValueKind {
    Global(GlobalId),
    Local(LocalId),
    Param {
        id: ParamId,
        is_var: bool,
    },
    Upvalue {
        hops: u32,
        owner: ProcId,
        target: UpvalueTarget,
    },
    Field {
        base: Box<TypedLValue>,
        offset: u64,
        packed: Option<PackedField>,
    },
    Index {
        base: Box<TypedLValue>,
        index: Box<TypedExpr>,
        low: i128,
        len: u64,
        elem_stride: u64,
    },
    OpenIndex {
        base: Box<TypedLValue>,
        index: Box<TypedExpr>,
        elem_stride: u64,
        bound: OpenDimLen,
        inner_dims: Vec<OpenDimLen>,
    },
    Deref(Box<TypedExpr>),
    WithBase(LocalId),
    ConstData(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct TypedExpr {
    pub kind: TypedExprKind,
    pub ty: M2TypeId,
    pub line: u32,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum TypedExprKind {
    Int(i128),
    Real(crate::badc_codegen::softfloat::F128),
    Char(u32),
    Bool(bool),
    Nil,
    String(Vec<u8>),
    ConstAggregate(Vec<u8>),
    ProcAddr(ProcId),
    /// The code address of a procedure a separately compiled module defines.
    ForeignProcAddr(String),
    Load(Box<TypedLValue>),
    Call {
        callee: Callee,
        args: Vec<TypedArg>,
    },
    Unary {
        op: TypedUnaryOp,
        operand: Box<TypedExpr>,
    },
    Binary {
        op: TypedBinaryOp,
        lhs: Box<TypedExpr>,
        rhs: Box<TypedExpr>,
    },
    Convert {
        expr: Box<TypedExpr>,
        from: M2TypeId,
        to: M2TypeId,
    },
    BitCast {
        expr: Box<TypedExpr>,
        from: M2TypeId,
        to: M2TypeId,
    },
    AddrOf(Box<TypedLValue>),
    SetCtor {
        low: i128,
        elements: Vec<TypedSetElem>,
    },
    RecordCtor {
        fields: Vec<(u64, M2TypeId, Option<PackedField>, TypedExpr)>,
    },
    ArrayCtor {
        elem_ty: M2TypeId,
        elem_stride: u64,
        elements: Vec<(TypedExpr, u64)>,
    },
    ComplexCtor {
        re: Box<TypedExpr>,
        im: Box<TypedExpr>,
    },
    ComplexRe(Box<TypedExpr>),
    ComplexIm(Box<TypedExpr>),
    SetShift {
        set: Box<TypedExpr>,
        shift: Box<TypedExpr>,
        bits: u32,
        rotate: bool,
    },
    Abs(Box<TypedExpr>),
    Cap(Box<TypedExpr>),
    Odd(Box<TypedExpr>),
    OpenHigh(OpenDimLen),
    Length {
        source: OpenArraySource,
        high: OpenDimLen,
    },
}

#[derive(Debug, Clone)]
pub enum TypedSetElem {
    Single(TypedExpr),
    Range(TypedExpr, TypedExpr),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypedUnaryOp {
    IntNeg,
    RealNeg,
    ComplexNeg,
    SetComplement,
    BoolNot,
    BitNot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypedBinaryOp {
    IntAdd,
    IntSub,
    IntMul,
    BitAnd,
    BitOr,
    BitXor,
    IntDivFloor,
    IntDivTrunc,
    IntModFloor,
    IntRem,
    UIntDiv,
    UIntMod,
    RealAdd,
    RealSub,
    RealMul,
    RealDiv,
    ComplexAdd,
    ComplexSub,
    ComplexMul,
    ComplexDiv,
    ComplexEq,
    ComplexNe,
    SetUnion,
    SetDiff,
    SetInter,
    SetSymDiff,
    SetEq,
    SetNe,
    SetSubset,
    SetSuperset,
    SetStrictSubset,
    SetStrictSuperset,
    SetIn { low: i128, high: i128 },
    BoolAnd,
    BoolOr,
    IntEq,
    IntNe,
    IntLt,
    IntLe,
    IntGt,
    IntGe,
    UIntLt,
    UIntLe,
    UIntGt,
    UIntGe,
    RealEq,
    RealNe,
    RealLt,
    RealLe,
    RealGt,
    RealGe,
}
