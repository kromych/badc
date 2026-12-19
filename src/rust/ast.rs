//! Abstract Syntax Tree for the Rust frontend.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::macros::MacroDef;
use super::span::Span;
use super::token::{FloatSuffix, IntSuffix};

#[derive(Debug, Clone)]
pub struct Crate {
    pub attrs: Vec<Attr>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone)]
pub struct Attr {
    pub path: Vec<String>,
    pub args: AttrArgs,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum AttrArgs {
    Empty,
    EqStr(String),
    EqInt(i64),
    List(Vec<AttrMeta>),
    Raw(String),
}

#[derive(Debug, Clone)]
pub enum AttrMeta {
    Word(String),
    NameValue { key: String, val: String },
    List { name: String, items: Vec<AttrMeta> },
    RawList { name: String, raw: String },
    Int(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vis {
    Private,
    Pub,
    PubCrate,
    PubSuper,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub attrs: Vec<Attr>,
    pub vis: Vis,
    pub kind: ItemKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ItemKind {
    Fn(FnDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
    Union(UnionDecl),
    TypeAlias {
        name: String,
        generics: Vec<GenericParam>,
        ty: TypeExpr,
    },
    Const(ConstDecl),
    Static(StaticDecl),
    ExternBlock(ExternBlock),
    ExternCrate {
        name: String,
        alias: Option<String>,
    },
    Trait(TraitDecl),
    Impl(ImplBlock),
    Mod {
        name: String,
        items: Option<Vec<Item>>,
    },
    Use(UseTree),
    MacroDef(MacroDef),
    GlobalAsm {
        templates: Vec<String>,
        operands: Vec<AsmOperandSpec>,
        options: AsmOptions,
    },
}

#[derive(Debug, Clone)]
pub enum UseTree {
    Path { prefix: String, rest: Box<UseTree> },
    Name { name: String, alias: Option<String> },
    Glob,
    Group(Vec<UseTree>),
}

#[derive(Debug, Clone)]
pub struct FnBound {
    pub params: Vec<TypeExpr>,
    pub ret: Option<Box<TypeExpr>>,
    pub is_async: bool,
}

#[derive(Debug, Clone)]
pub enum GenericParam {
    Type {
        name: String,
        fn_bound: Option<FnBound>,
        trait_bounds: Vec<Vec<String>>,
        trait_bound_args: Vec<(Vec<String>, Vec<GenericArg>)>,
        assoc_bounds: Vec<(Vec<String>, String, TypeExpr)>,
        default: Option<TypeExpr>,
        span: Span,
    },
    Const {
        name: String,
        ty: TypeExpr,
        default: Option<Expr>,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub enum GenericArg {
    Type(TypeExpr),
    Const(Expr),
}

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub where_assoc_bounds: Vec<(TypeExpr, Vec<String>, String, TypeExpr)>,
    pub where_trait_bounds: Vec<(TypeExpr, Vec<String>, Vec<GenericArg>)>,
    pub is_unsafe: bool,
    pub is_const: bool,
    pub abi: Option<String>,
    pub params: Vec<FnParam>,
    pub is_variadic: bool,
    pub ret: Option<TypeExpr>,
    pub body: Option<alloc::rc::Rc<Block>>,
    pub span: Span,
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum FnParam {
    SelfParam {
        is_ref: bool,
        is_mut: bool,
        span: Span,
    },
    Typed {
        pat: Pat,
        ty: TypeExpr,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub kind: StructKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum StructKind {
    Unit,
    Tuple(Vec<TupleFieldDecl>),
    Named(Vec<FieldDecl>),
}

#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub attrs: Vec<Attr>,
    pub vis: Vis,
    pub name: String,
    pub ty: TypeExpr,
    pub default: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct TupleFieldDecl {
    pub attrs: Vec<Attr>,
    pub vis: Vis,
    pub ty: TypeExpr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub variants: Vec<VariantDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct VariantDecl {
    pub attrs: Vec<Attr>,
    pub name: String,
    pub kind: StructKind,
    pub discriminant: Option<Expr>,
    pub is_default: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct UnionDecl {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub fields: Vec<FieldDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ConstDecl {
    pub name: String,
    pub ty: TypeExpr,
    pub init: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct StaticDecl {
    pub name: String,
    pub is_mut: bool,
    pub ty: TypeExpr,
    pub init: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ExternBlock {
    pub abi: Option<String>,
    pub items: Vec<Item>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct TraitDecl {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub supertraits: Vec<Vec<String>>,
    pub supertrait_bound_args: Vec<(Vec<String>, Vec<GenericArg>)>,
    pub supertrait_assocs: Vec<(String, TypeExpr)>,
    pub supertrait_fn_bound: Option<FnBound>,
    pub items: Vec<TraitItem>,
    pub is_alias: bool,
    pub is_auto: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum TraitItem {
    Fn(FnDecl),
    Type {
        name: String,
        generics: Vec<GenericParam>,
        trait_bound_args: Vec<(Vec<String>, Vec<GenericArg>)>,
        default: Option<TypeExpr>,
        span: Span,
    },
    Const {
        name: String,
        ty: TypeExpr,
        default: Option<Expr>,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct ImplBlock {
    pub is_negative: bool,
    pub is_default: bool,
    pub generics: Vec<GenericParam>,
    pub where_assoc_bounds: Vec<(TypeExpr, Vec<String>, String, TypeExpr)>,
    pub where_trait_bounds: Vec<(TypeExpr, Vec<String>, Vec<GenericArg>)>,
    pub trait_path: Option<(Vec<String>, Vec<GenericArg>)>,
    pub target: TypeExpr,
    pub items: Vec<Item>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct TypeExpr {
    pub kind: TypeExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum TypeExprKind {
    Path {
        segs: Vec<String>,
        args: Vec<GenericArg>,
    },
    Qualified {
        self_ty: Box<TypeExpr>,
        trait_path: Option<Vec<String>>,
        trait_args: Vec<GenericArg>,
        assoc: String,
        args: Vec<GenericArg>,
    },
    Tuple(Vec<TypeExpr>),
    Array(Box<TypeExpr>, Box<Expr>),
    Slice(Box<TypeExpr>),
    Ptr {
        mutable: bool,
        inner: Box<TypeExpr>,
    },
    Ref {
        mutable: bool,
        inner: Box<TypeExpr>,
    },
    FnPtr {
        params: Vec<TypeExpr>,
        ret: Option<Box<TypeExpr>>,
        abi: Option<String>,
        is_variadic: bool,
    },
    ImplFn(FnBound),
    ImplTrait {
        bounds: Vec<Vec<String>>,
        bound_args: Vec<(Vec<String>, Vec<GenericArg>)>,
        assoc_bounds: Vec<(Vec<String>, String, TypeExpr)>,
    },
    DynTrait {
        path: Vec<String>,
        args: Vec<GenericArg>,
        assoc_bindings: Vec<(String, TypeExpr)>,
        fn_bound: Option<FnBound>,
    },
    Never,
    Infer,
}

#[derive(Debug, Clone)]
pub struct Pat {
    pub kind: PatKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum PatKind {
    Wildcard,
    Ident {
        is_mut: bool,
        by_ref: bool,
        name: String,
        subpat: Option<Box<Pat>>,
    },
    Lit(LitPat),
    Range {
        lo: Option<Box<Expr>>,
        hi: Option<Box<Expr>>,
        inclusive: bool,
    },
    Path(Vec<String>),
    QualifiedPath {
        self_ty: Box<TypeExpr>,
        trait_path: Option<Vec<String>>,
        trait_args: Vec<GenericArg>,
        item: String,
    },
    TupleStruct {
        path: Vec<String>,
        elems: Vec<Pat>,
        rest_pos: Option<usize>,
    },
    Struct {
        path: Vec<String>,
        ty_args: Vec<GenericArg>,
        fields: Vec<FieldPat>,
        rest: bool,
    },
    Tuple {
        elems: Vec<Pat>,
        rest_pos: Option<usize>,
    },
    Slice {
        prefix: Vec<Pat>,
        rest: Option<Option<String>>,
        suffix: Vec<Pat>,
    },
    Ref {
        mutable: bool,
        inner: Box<Pat>,
    },
    Or(Vec<Pat>),
}

#[derive(Debug, Clone)]
pub struct FieldPat {
    pub name: String,
    pub pat: Pat,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum LitPat {
    Int {
        neg: bool,
        value: u128,
        suffix: Option<IntSuffix>,
    },
    Float {
        neg: bool,
        value: f64,
        suffix: Option<FloatSuffix>,
    },
    Bool(bool),
    Char(char),
    Byte(u8),
    Str(String),
    ByteStr(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub tail: Option<Box<Expr>>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Let {
        pat: Pat,
        ty: Option<TypeExpr>,
        init: Option<Expr>,
        else_blk: Option<Block>,
    },
    Item(Item),
    Expr {
        expr: Expr,
        has_semi: bool,
    },
}

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub pat: Pat,
    pub guard: Option<Expr>,
    pub body: Expr,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
    Deref,
    AddrOf,
    AddrOfMut,
    RawAddrOfConst,
    RawAddrOfMut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOpKind {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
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

#[derive(Debug, Clone)]
pub enum FieldName {
    Named(String),
    Index(u32),
}

#[derive(Debug, Clone)]
pub struct ClosureParam {
    pub pat: Pat,
    pub ty: Option<TypeExpr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    IntLit {
        value: u128,
        suffix: Option<IntSuffix>,
    },
    FloatLit {
        value: f64,
        suffix: Option<FloatSuffix>,
        raw: String,
    },
    BoolLit(bool),
    CharLit(char),
    ByteLit(u8),
    StrLit(String),
    ByteStrLit(Vec<u8>),
    CStrLit(Vec<u8>),
    Path {
        segs: Vec<String>,
        parent_ty_args: Vec<GenericArg>,
        ty_args: Vec<GenericArg>,
    },
    QualifiedPath {
        self_ty: Box<TypeExpr>,
        trait_path: Option<Vec<String>>,
        trait_args: Vec<GenericArg>,
        item: String,
        ty_args: Vec<GenericArg>,
    },
    Block {
        label: Option<String>,
        is_unsafe: bool,
        block: Block,
    },
    ConstBlock(Block),
    If {
        cond: Box<Expr>,
        then_blk: Block,
        else_expr: Option<Box<Expr>>,
    },
    IfLet {
        pat: Pat,
        scrutinee: Box<Expr>,
        then_blk: Block,
        else_expr: Option<Box<Expr>>,
    },
    Let {
        pat: Box<Pat>,
        scrutinee: Box<Expr>,
    },
    Match {
        scrutinee: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    Loop {
        label: Option<String>,
        body: Block,
    },
    While {
        label: Option<String>,
        cond: Box<Expr>,
        body: Block,
    },
    WhileLet {
        label: Option<String>,
        pat: Pat,
        scrutinee: Box<Expr>,
        body: Block,
    },
    For {
        label: Option<String>,
        pat: Pat,
        iter: Box<Expr>,
        body: Block,
    },
    Break {
        label: Option<String>,
        value: Option<Box<Expr>>,
    },
    Continue {
        label: Option<String>,
    },
    Return {
        value: Option<Box<Expr>>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinOpKind,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Assign {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    CompoundAssign {
        op: BinOpKind,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Cast {
        expr: Box<Expr>,
        ty: TypeExpr,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    MethodCall {
        receiver: Box<Expr>,
        method: String,
        ty_args: Vec<GenericArg>,
        args: Vec<Expr>,
    },
    Field {
        base: Box<Expr>,
        field: FieldName,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    Tuple(Vec<Expr>),
    Array(Vec<Expr>),
    ArrayRepeat {
        value: Box<Expr>,
        count: Box<Expr>,
    },
    StructLit {
        path: Vec<String>,
        ty_args: Vec<GenericArg>,
        fields: Vec<(String, Expr)>,
        base: Option<Box<Expr>>,
    },
    Closure {
        is_move: bool,
        params: Vec<ClosureParam>,
        ret: Option<Box<TypeExpr>>,
        body: Box<Expr>,
    },
    Async {
        is_move: bool,
        ret: Option<Box<TypeExpr>>,
        body: Block,
        capture_all_locals: bool,
    },
    Range {
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        inclusive: bool,
    },
    FormatPrint {
        stderr: bool,
        newline: bool,
        fmt: String,
        args: Vec<Expr>,
    },
    FormatWrite {
        target: Box<Expr>,
        newline: bool,
        fmt: String,
        args: Vec<Expr>,
    },
    Try(Box<Expr>),
    TryBlock {
        ty: Option<Box<TypeExpr>>,
        body: Block,
    },
    Panic {
        fmt: Option<String>,
        args: Vec<Expr>,
    },
    AssertEq {
        is_ne: bool,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        msg: Option<String>,
    },
    OffsetOf {
        ty: Box<TypeExpr>,
        fields: Vec<FieldName>,
    },
    NakedAsm {
        templates: Vec<String>,
        operands: Vec<AsmOperandSpec>,
        options: AsmOptions,
    },
    InlineAsm {
        templates: Vec<String>,
        operands: Vec<AsmOperandSpec>,
        clobber_abis: Vec<String>,
        options: AsmOptions,
        brace_delim: bool,
    },
}

#[derive(Debug, Clone)]
pub struct AsmOperandSpec {
    pub name: Option<String>,
    pub kind: AsmOperandKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum AsmOperandKind {
    In {
        reg: String,
        expr: Box<Expr>,
    },
    Out {
        reg: String,
        late: bool,
        expr: Option<Box<Expr>>,
    },
    InOut {
        reg: String,
        late: bool,
        in_expr: Box<Expr>,
        out_expr: Option<Box<Expr>>,
        is_split: bool,
    },
    Const(Box<Expr>),
    Sym {
        path: Vec<String>,
        ty_args: Vec<GenericArg>,
    },
    Label(Block),
}

#[derive(Debug, Clone, Default)]
pub struct AsmOptions {
    pub pure_asm: bool,
    pub nomem: bool,
    pub readonly: bool,
    pub preserves_flags: bool,
    pub noreturn: bool,
    pub nostack: bool,
    pub att_syntax: bool,
    pub raw: bool,
}
