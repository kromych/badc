//! Abstract syntax tree for Fortran 90 (including Fortran 77 compatibility).

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::span::Span;
use super::token::KindSpec;

/// One parsed Fortran source file containing one or more program units.
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub units: Vec<ProgramUnit>,
}

/// Top-level Fortran program unit.
#[derive(Debug, Clone)]
pub enum ProgramUnit {
    MainProgram(MainProgram),
    Module(ModuleUnit),
    Subprogram(Subprogram),
    BlockData(BlockDataUnit),
}

#[derive(Debug, Clone)]
pub struct MainProgram {
    pub name: Option<String>,
    pub uses: Vec<UseStmt>,
    pub decls: Vec<DeclStmt>,
    pub body: Vec<Stmt>,
    pub contains: Vec<Subprogram>,
    pub end_label: Option<u32>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ModuleUnit {
    pub name: String,
    /// Ancestor module name for F2008 `SUBMODULE (parent[:anc]) name`.
    pub parent_module: Option<String>,
    pub uses: Vec<UseStmt>,
    pub decls: Vec<DeclStmt>,
    pub contains: Vec<Subprogram>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct BlockDataUnit {
    pub name: Option<String>,
    pub uses: Vec<UseStmt>,
    pub decls: Vec<DeclStmt>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubprogramKind {
    Subroutine,
    Function,
}

#[derive(Debug, Clone)]
pub enum DummyParam {
    Name(String),
    /// Alternate return `*`.
    AltReturn,
}

#[derive(Debug, Clone)]
pub struct Subprogram {
    pub kind: SubprogramKind,
    pub name: String,
    pub params: Vec<DummyParam>,
    pub return_type: Option<TypeSpec>,
    pub result_name: Option<String>,
    pub is_recursive: bool,
    pub is_pure: bool,
    pub is_elemental: bool,
    pub is_module_proc: bool,
    pub is_separate_module_proc: bool,
    pub bind_c: Option<Option<String>>,
    pub uses: Vec<UseStmt>,
    pub decls: Vec<DeclStmt>,
    pub body: Vec<Stmt>,
    pub contains: Vec<Subprogram>,
    pub end_label: Option<u32>,
    pub span: Span,
    /// Set on the procedures a subprogram with ENTRY statements becomes.
    pub entry: Option<EntryRole>,
}

/// A subprogram with ENTRY statements (15.6.2.6) is analyzed as a master that holds its
/// body and one thunk per procedure it defines, each forwarding to the master.
#[derive(Debug, Clone)]
pub enum EntryRole {
    /// `names[k]` is the procedure that enters with selector `k`, the subprogram's own
    /// first, and `results[k]` its result variable (empty for a subroutine).
    Master {
        names: Vec<String>,
        results: Vec<String>,
    },
    Thunk {
        master: String,
        selector: u32,
    },
}

/// `USE [, INTRINSIC|NON_INTRINSIC ::] modname [, ONLY: ...] [, local => use_name]`
#[derive(Debug, Clone)]
pub struct UseStmt {
    pub module_name: String,
    pub is_intrinsic: bool,
    pub only: bool,
    pub items: Vec<UseItem>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum UseItem {
    /// `local_name => use_name` (or just `name` when `local_name == use_name`).
    Rename { local: String, remote: String },
    /// Generic operator or assignment in `ONLY:` list.
    Generic(GenericSpec),
}

/// Generic interface specifier (`name`, `OPERATOR(op)`, `ASSIGNMENT(=)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenericSpec {
    Name(String),
    Operator(String),
    Assignment,
}

/// Fortran type specifier.
#[derive(Debug, Clone)]
pub enum TypeSpec {
    Integer {
        kind: Option<Box<Expr>>,
    },
    Real {
        kind: Option<Box<Expr>>,
    },
    DoublePrecision,
    Complex {
        kind: Option<Box<Expr>>,
        is_byte_star: bool,
    },
    DoubleComplex,
    Logical {
        kind: Option<Box<Expr>>,
    },
    Character {
        len: Option<CharLenSpec>,
        kind: Option<Box<Expr>>,
    },
    Derived(String),
}

/// Character length selector (`LEN=n`, `*`, `:`, or `*n`).
#[derive(Debug, Clone)]
pub enum CharLenSpec {
    Expr(Box<Expr>),
    Assumed,  // *
    Deferred, // :
}

/// Entity attribute in a type declaration statement.
#[derive(Debug, Clone)]
pub enum AttrSpec {
    Parameter,
    Public,
    Private,
    Allocatable,
    Dimension(Vec<DimSpec>),
    External,
    Intent(IntentKind),
    Intrinsic,
    Optional,
    Pointer,
    Save,
    Target,
    Value,
    Contiguous,
    Volatile,
    BindC(Option<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntentKind {
    In,
    Out,
    InOut,
}

/// One dimension specifier in an array declaration.
#[derive(Debug, Clone)]
pub enum DimSpec {
    /// `upper` (lower bound defaults to 1) or `lower : upper`.
    Explicit { lower: Option<Expr>, upper: Expr },
    /// `*` or `lower : *` (assumed-size).
    AssumedSize { lower: Option<Expr> },
    /// `:` or `lower :` (assumed-shape or deferred-shape).
    Deferred { lower: Option<Expr> },
    /// `..` (F2018 assumed-rank dummy).
    AssumedRank,
}

/// Single declared entity in a type declaration statement.
#[derive(Debug, Clone)]
pub struct EntityDecl {
    pub name: String,
    pub dims: Vec<DimSpec>,
    pub char_len: Option<CharLenSpec>,
    pub init: Option<EntityInit>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum EntityInit {
    /// `= expr`
    Value(Expr),
    /// `=> expr` (e.g. `=> NULL()`)
    Pointer(Expr),
    /// F77 `/ val, val, ... /` inline DATA initializer
    DataVals(Vec<DataVal>),
}

/// Specification statement inside a program unit or subprogram.
#[derive(Debug, Clone)]
pub enum DeclStmt {
    TypeDecl {
        ty: TypeSpec,
        attrs: Vec<AttrSpec>,
        entities: Vec<EntityDecl>,
        span: Span,
    },
    ImplicitNone {
        span: Span,
    },
    Implicit {
        rules: Vec<ImplicitRule>,
        span: Span,
    },
    Parameter {
        items: Vec<(String, Expr)>,
        span: Span,
    },
    Dimension {
        items: Vec<(String, Vec<DimSpec>)>,
        span: Span,
    },
    Common {
        blocks: Vec<CommonBlock>,
        span: Span,
    },
    Equivalence {
        groups: Vec<Vec<Expr>>,
        span: Span,
    },
    Data {
        groups: Vec<DataGroup>,
        span: Span,
    },
    Save {
        items: Vec<SaveItem>,
        span: Span,
    },
    External {
        names: Vec<String>,
        span: Span,
    },
    Intrinsic {
        names: Vec<String>,
        span: Span,
    },
    Intent {
        intent: IntentKind,
        names: Vec<String>,
        span: Span,
    },
    Optional {
        names: Vec<String>,
        span: Span,
    },
    Allocatable {
        items: Vec<(String, Vec<DimSpec>)>,
        span: Span,
    },
    Pointer {
        items: Vec<(String, Vec<DimSpec>)>,
        span: Span,
    },
    Target {
        items: Vec<(String, Vec<DimSpec>)>,
        span: Span,
    },
    Value {
        names: Vec<String>,
        span: Span,
    },
    Access {
        is_public: bool,
        items: Vec<GenericSpec>,
        span: Span,
    },
    TypeDef(DerivedTypeDef),
    Interface(InterfaceBlock),
    Namelist {
        groups: Vec<(String, Vec<String>)>,
        span: Span,
    },
    Format {
        label: Option<u32>,
        spec: String,
        span: Span,
    },
    Import {
        names: Vec<String>,
        span: Span,
    },
    /// F2003 `PROCEDURE([iface|type]) [, attrs] [::] entities`.
    Procedure {
        interface: Option<String>,
        ret_type: Option<TypeSpec>,
        attrs: Vec<AttrSpec>,
        entities: Vec<EntityDecl>,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct ImplicitRule {
    pub ty: TypeSpec,
    /// Inclusive ASCII lowercase character ranges `(lo, hi)`.
    pub ranges: Vec<(u8, u8)>,
}

#[derive(Debug, Clone)]
pub struct CommonBlock {
    pub name: Option<String>,
    pub items: Vec<(String, Vec<DimSpec>)>,
}

#[derive(Debug, Clone)]
pub enum SaveItem {
    Var(String),
    Common(String),
}

#[derive(Debug, Clone)]
pub struct DataGroup {
    pub targets: Vec<DataTarget>,
    pub values: Vec<DataVal>,
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum DataTarget {
    Expr(Expr),
    ImpliedDo {
        items: Vec<DataTarget>,
        var: String,
        start: Expr,
        end: Expr,
        step: Option<Expr>,
    },
}

#[derive(Debug, Clone)]
pub struct DataVal {
    pub repeat: Option<Expr>,
    pub value: Expr,
}

#[derive(Debug, Clone)]
pub struct DerivedTypeDef {
    pub name: String,
    pub is_public: Option<bool>,
    pub is_sequence: bool,
    pub is_private_components: bool,
    pub bind_c: bool,
    pub components: Vec<DeclStmt>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct InterfaceBlock {
    pub spec: Option<GenericSpec>,
    pub is_abstract: bool,
    pub module_procedures: Vec<String>,
    pub bodies: Vec<Subprogram>,
    pub span: Span,
}

/// Executable statement with optional numeric label and span.
#[derive(Debug, Clone)]
pub struct Stmt {
    pub label: Option<u32>,
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Assign {
        lhs: Expr,
        rhs: Expr,
    },
    PointerAssign {
        lhs: Expr,
        rhs: Expr,
    },
    If {
        construct_name: Option<String>,
        cond: Expr,
        then_body: Vec<Stmt>,
        else_ifs: Vec<(Expr, Vec<Stmt>)>,
        else_body: Vec<Stmt>,
        end_label: Option<u32>,
    },
    ArithmeticIf {
        cond: Expr,
        neg_label: u32,
        zero_label: u32,
        pos_label: u32,
    },
    SelectCase {
        construct_name: Option<String>,
        expr: Expr,
        cases: Vec<CaseArm>,
        end_label: Option<u32>,
    },
    Do {
        construct_name: Option<String>,
        end_label: Option<u32>,
        header: DoHeader,
        body: Vec<Stmt>,
    },
    Exit {
        construct_name: Option<String>,
    },
    Cycle {
        construct_name: Option<String>,
    },
    Goto(u32),
    ComputedGoto {
        labels: Vec<u32>,
        expr: Expr,
    },
    AssignLabel {
        label: u32,
        var: String,
    },
    AssignedGoto {
        var: String,
        labels: Vec<u32>,
    },
    Continue,
    Stop {
        code: Option<Expr>,
        quiet: Option<Expr>,
        is_error: bool,
    },
    Return {
        alt: Option<Expr>,
    },
    Call {
        name: String,
        args: Vec<CallArg>,
    },
    Allocate {
        type_spec: Option<TypeSpec>,
        objects: Vec<AllocObject>,
        stat: Option<Expr>,
        source: Option<Expr>,
        mold: Option<Expr>,
    },
    Deallocate {
        objects: Vec<Expr>,
        stat: Option<Expr>,
    },
    Nullify {
        objects: Vec<Expr>,
    },
    Where {
        mask: Expr,
        then_body: Vec<Stmt>,
        else_wheres: Vec<(Option<Expr>, Vec<Stmt>)>,
    },
    Forall {
        type_spec: Option<TypeSpec>,
        headers: Vec<ForallTriplet>,
        mask: Option<Expr>,
        body: Vec<Stmt>,
    },
    /// F2008 `[name:] BLOCK [decls] body END BLOCK [name]`.
    Block {
        construct_name: Option<String>,
        decls: Vec<DeclStmt>,
        body: Vec<Stmt>,
        end_label: Option<u32>,
    },
    /// F2003 `[name:] ASSOCIATE (name => selector, ...) body END ASSOCIATE [name]`.
    Associate {
        construct_name: Option<String>,
        bindings: Vec<(String, Expr)>,
        body: Vec<Stmt>,
        end_label: Option<u32>,
    },
    Print {
        fmt: IoFmt,
        items: Vec<IoItem>,
    },
    Write {
        controls: Vec<IoControl>,
        items: Vec<IoItem>,
    },
    Read {
        controls: Vec<IoControl>,
        items: Vec<IoItem>,
    },
    Open {
        controls: Vec<IoControl>,
    },
    Close {
        controls: Vec<IoControl>,
    },
    Rewind {
        controls: Vec<IoControl>,
    },
    Backspace {
        controls: Vec<IoControl>,
    },
    Endfile {
        controls: Vec<IoControl>,
    },
    Flush {
        controls: Vec<IoControl>,
    },
    Inquire {
        controls: Vec<IoControl>,
    },
    Format {
        spec: String,
    },
    Data(Vec<DataGroup>),
    Entry {
        name: String,
        params: Vec<DummyParam>,
        result_name: Option<String>,
        bind_c: Option<Option<String>>,
    },
}

impl StmtKind {
    /// The statement bodies a construct holds.
    pub fn bodies(&self) -> Vec<&[Stmt]> {
        match self {
            StmtKind::If {
                then_body,
                else_ifs,
                else_body,
                ..
            } => core::iter::once(then_body.as_slice())
                .chain(else_ifs.iter().map(|(_, b)| b.as_slice()))
                .chain(core::iter::once(else_body.as_slice()))
                .collect(),
            StmtKind::SelectCase { cases, .. } => cases.iter().map(|c| c.body.as_slice()).collect(),
            StmtKind::Where {
                then_body,
                else_wheres,
                ..
            } => core::iter::once(then_body.as_slice())
                .chain(else_wheres.iter().map(|(_, b)| b.as_slice()))
                .collect(),
            StmtKind::Do { body, .. }
            | StmtKind::Forall { body, .. }
            | StmtKind::Block { body, .. }
            | StmtKind::Associate { body, .. } => alloc::vec![body.as_slice()],
            _ => Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum DoHeader {
    Infinite,
    While(Expr),
    Range {
        var: String,
        start: Expr,
        end: Expr,
        step: Option<Expr>,
        local_type: Option<TypeSpec>,
    },
}

#[derive(Debug, Clone)]
pub struct CaseArm {
    pub selectors: Option<Vec<CaseSelector>>, // None = CASE DEFAULT
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum CaseSelector {
    Single(Expr),
    Range { lo: Option<Expr>, hi: Option<Expr> },
}

#[derive(Debug, Clone)]
pub struct AllocObject {
    pub target: Expr,
    pub bounds: Vec<DimSpec>,
}

#[derive(Debug, Clone)]
pub struct ForallTriplet {
    pub var: String,
    pub start: Expr,
    pub end: Expr,
    pub step: Option<Expr>,
}

#[derive(Debug, Clone)]
pub enum IoFmt {
    ListDirected, // *
    Expr(Expr),
}

#[derive(Debug, Clone)]
pub struct IoControl {
    pub keyword: Option<String>,
    pub value: IoControlVal,
}

#[derive(Debug, Clone)]
pub enum IoControlVal {
    Star,
    Expr(Expr),
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum IoItem {
    Expr(Expr),
    ImpliedDo {
        items: Vec<IoItem>,
        var: String,
        start: Expr,
        end: Expr,
        step: Option<Expr>,
    },
}

/// Expression node.
#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    IntLit {
        value: i128,
        kind: Option<KindSpec>,
    },
    RealLit {
        text: String,
        is_double: bool,
        kind: Option<KindSpec>,
    },
    BozLit {
        radix: u8,
        digits: String,
    },
    StringLit {
        value: String,
        kind: Option<KindSpec>,
    },
    LogicalLit {
        value: bool,
        kind: Option<KindSpec>,
    },
    ComplexLit {
        re: Box<Expr>,
        im: Box<Expr>,
    },
    Var(String),
    CallOrIndex {
        base: Box<Expr>,
        args: Vec<CallArg>,
    },
    Member {
        base: Box<Expr>,
        field: String,
    },
    Substring {
        base: Box<Expr>,
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    ArrayCtor {
        type_spec: Option<TypeSpec>,
        items: Vec<ArrayCtorItem>,
    },
    Paren(Box<Expr>),
}

/// Argument in a procedure call, array subscript, or array section.
#[derive(Debug, Clone)]
pub enum CallArg {
    /// Positional or keyword value argument (`expr` or `kw = expr`).
    Value { keyword: Option<String>, expr: Expr },
    /// Array section triplet `lo:hi:stride` (any part optional).
    Triplet {
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        stride: Option<Box<Expr>>,
    },
    /// Alternate return actual argument (`*label`).
    AltReturn(u32),
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum ArrayCtorItem {
    Expr(Expr),
    ImpliedDo {
        items: Vec<ArrayCtorItem>,
        var: String,
        start: Expr,
        end: Expr,
        step: Option<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnaryOp {
    Plus,
    Minus,
    Not,
    Defined(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinaryOp {
    Power,
    Mul,
    Div,
    Add,
    Sub,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Eqv,
    Neqv,
    Defined(String),
}
