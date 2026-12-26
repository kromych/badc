//! Abstract syntax tree for the C3 frontend.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::span::Span;
use super::token::{FloatSuffix, IntSuffix};

/// A parsed C3 source file (one or more `module` sections).
#[derive(Debug, Clone)]
pub struct ModuleFile {
    pub sections: Vec<ModuleSection>,
}

/// One `module ...;` section within a file.
#[derive(Debug, Clone)]
pub struct ModuleSection {
    pub name: Vec<String>,
    pub generic_params: Vec<GenericParam>,
    pub attrs: Vec<Attribute>,
    pub doc_contracts: Option<Box<DocContractSpec>>,
    pub imports: Vec<ImportDecl>,
    pub decls: Vec<TopDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct GenericParam {
    pub name: String,
    pub is_type: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ImportDecl {
    pub path: Vec<String>,
    pub is_public: bool,
    pub is_recursive: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Attribute {
    pub name: String,
    pub args: Vec<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum TopDecl {
    Fn(FnDecl),
    Macro(MacroDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
    Bitstruct(BitstructDecl),
    FaultDef(FaultDefDecl),
    Alias(AliasDecl),
    Typedef(TypedefDecl),
    Interface(InterfaceDecl),
    Const(ConstDecl),
    GlobalVar(VarDecl),
    CtIf(CtIfTop),
    CtSwitch {
        expr: Option<Expr>,
        cases: Vec<(Vec<CasePattern>, Vec<TopDecl>)>,
        default: Vec<TopDecl>,
        span: Span,
    },
    /// `$assert cond : msg, args;`, or `$error msg, args;` without a
    /// condition.
    CtAssert {
        cond: Option<Expr>,
        msg: Option<Expr>,
        args: Vec<Expr>,
        span: Span,
    },
    CtEcho {
        expr: Expr,
        span: Span,
    },
    CtExpand {
        expr: Expr,
        span: Span,
    },
    AttrDef(AttrDefDecl),
    FeatDef(FeatDefDecl),
}

/// `$featdef NAME;` declares a feature `-D` may set; `$featdef NAME = expr;`
/// derives one from other features.
#[derive(Debug, Clone)]
pub struct FeatDefDecl {
    pub name: String,
    pub derived: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AttrDefDecl {
    pub name: String,
    pub params: Vec<String>,
    pub body: Vec<Attribute>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct CtIfTop {
    pub cond: Expr,
    pub then_decls: Vec<TopDecl>,
    pub else_decls: Vec<TopDecl>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamInOutMode {
    Any,
    In,
    Out,
    InOut,
    Own,
    Init,
    Drop,
}

#[derive(Debug, Clone)]
pub struct ContractParamSpec {
    pub name: String,
    pub mode: ParamInOutMode,
    pub is_ref: bool,
    pub description: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone, Default)]
pub struct DocContractSpec {
    pub description: Option<String>,
    pub clauses: Vec<ContractClause>,
    pub params: Vec<ContractParamSpec>,
    pub opt_returns: Vec<Expr>,
    pub return_desc: Option<String>,
    pub is_pure: bool,
    pub is_deprecated: bool,
    pub has_var_require: bool,
    pub has_non_require: bool,
    pub span: Option<Span>,
}

#[derive(Debug, Clone)]
pub struct ContractClause {
    pub is_ensure: bool,
    pub param_filter: Option<String>,
    pub cond: Expr,
    pub cond_text: String,
    pub msg: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub is_extern: bool,
    pub ret: TypeExpr,
    /// Optional receiver type for methods: `fn int Point.len(&self)`.
    pub receiver_type: Option<TypeExpr>,
    pub name: String,
    pub name_span: Span,
    pub generic_params: Vec<GenericParam>,
    pub params: Vec<Param>,
    pub is_variadic: bool,
    pub attrs: Vec<Attribute>,
    pub contracts: Vec<ContractClause>,
    pub ref_params: Vec<String>,
    pub doc_contracts: Option<Box<DocContractSpec>>,
    pub body: Option<FnBody>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum FnBody {
    Block(Vec<Stmt>, Span),
    Expr(Expr),
}

#[derive(Debug, Clone)]
pub struct MacroDecl {
    pub ret: Option<TypeExpr>,
    pub receiver_type: Option<TypeExpr>,
    pub name: String,
    pub generic_params: Vec<GenericParam>,
    pub params: Vec<MacroParam>,
    pub is_variadic: bool,
    pub body_param: Option<Vec<String>>,
    pub body_param_types: Vec<Option<TypeExpr>>,
    pub attrs: Vec<Attribute>,
    pub ref_params: Vec<String>,
    pub doc_contracts: Option<Box<DocContractSpec>>,
    pub body: FnBody,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroParamKind {
    Normal,
    CtValue, // $x
    CtType,  // $Type
    Expr,    // #x
    Ref,     // &x
}

#[derive(Debug, Clone)]
pub struct MacroParam {
    pub ty: Option<TypeExpr>,
    pub name: String,
    pub kind: MacroParamKind,
    pub is_vararg_typed: bool,
    pub is_kw_only: bool,
    pub is_optional_ellipsis: bool,
    pub default: Option<Expr>,
    /// The source text of `default`.
    pub default_text: String,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub ty: Option<TypeExpr>,
    pub name: Option<String>,
    pub is_ref: bool,
    pub is_vararg_typed: bool,   // `Type... args` or `args...`
    pub is_vararg_untyped: bool, // untyped `args...` (always boxes by value into `any`)
    pub attrs: Vec<Attribute>,
    pub default: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub name: String,
    pub name_span: Span,
    pub is_union: bool,
    pub generic_params: Vec<GenericParam>,
    pub interfaces: Vec<TypeExpr>,
    pub attrs: Vec<Attribute>,
    pub doc_contracts: Option<Box<DocContractSpec>>,
    pub members: Vec<StructMember>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum StructMember {
    Field {
        ty: TypeExpr,
        /// The first declarator, distinct from the span of its type.
        name_span: Span,
        names: Vec<String>,
        is_inline: bool,
        attrs: Vec<Attribute>,
        span: Span,
    },
    AnonSub {
        is_union: bool,
        name: Option<String>,
        members: Vec<StructMember>,
        attrs: Vec<Attribute>,
        span: Span,
    },
    BitstructInline {
        name: Option<String>,
        backing: TypeExpr,
        fields: Vec<BitstructField>,
        attrs: Vec<Attribute>,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub name: String,
    pub is_constset: bool,
    pub is_inline_backing: bool,
    pub interfaces: Vec<TypeExpr>,
    pub backing: Option<TypeExpr>,
    pub assoc_params: Vec<(TypeExpr, String)>,
    pub attrs: Vec<Attribute>,
    pub variants: Vec<EnumVariant>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumVariant {
    pub name: String,
    pub attrs: Vec<Attribute>,
    pub value: Option<Expr>,
    pub assoc_values: Vec<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct BitstructDecl {
    pub name: String,
    pub name_span: Span,
    pub interfaces: Vec<TypeExpr>,
    pub backing: TypeExpr,
    pub attrs: Vec<Attribute>,
    pub fields: Vec<BitstructField>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct BitstructField {
    pub ty: TypeExpr,
    pub name: String,
    pub bit_lo: Option<Expr>,
    pub bit_hi: Option<Expr>,
    pub attrs: Vec<Attribute>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FaultDefDecl {
    pub names: Vec<(String, Span)>,
    pub item_attrs: Vec<Vec<Attribute>>,
    pub attrs: Vec<Attribute>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AliasDecl {
    pub name: String,
    pub generic_params: Vec<GenericParam>,
    pub target: AliasTarget,
    pub attrs: Vec<Attribute>,
    pub doc_contracts: Option<Box<DocContractSpec>>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum AliasTarget {
    Module(Vec<String>),
    Type(TypeExpr),
    Path {
        path: Vec<String>,
        generic_args: Vec<GenericArg>,
    },
    CondType {
        cond: Expr,
        /// `???` checks only the selected type. `?` checks both.
        lazy: bool,
        then_ty: TypeExpr,
        else_ty: TypeExpr,
    },
    ConstType(Expr),
    Expr(Expr),
}

#[derive(Debug, Clone)]
pub struct TypedefDecl {
    pub name: String,
    pub generic_params: Vec<GenericParam>,
    pub interfaces: Vec<TypeExpr>,
    pub is_inline: bool,
    pub target: TypeExpr,
    pub attrs: Vec<Attribute>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct InterfaceDecl {
    pub name: String,
    pub generic_params: Vec<GenericParam>,
    pub parents: Vec<TypeExpr>,
    pub methods: Vec<FnDecl>,
    pub attrs: Vec<Attribute>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ConstDecl {
    pub ty: Option<TypeExpr>,
    pub name: String,
    pub name_span: Span,
    pub generic_params: Vec<GenericParam>,
    pub value: Expr,
    pub attrs: Vec<Attribute>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct VarDecl {
    pub name_span: Span,
    pub ty: Option<TypeExpr>, // None for `var x = ...`
    pub name: String,
    pub is_static: bool,
    pub is_tlocal: bool,
    pub is_extern: bool,
    pub is_const: bool,
    pub no_init: bool, // `int x @noinit;`
    pub attrs: Vec<Attribute>,
    pub init: Option<Expr>,
    pub span: Span,
}

/// Built-in primitive C3 types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrimType {
    Void,
    Bool,
    Char,
    Ichar,
    Short,
    Ushort,
    Int,
    Uint,
    Long,
    Ulong,
    Int128,
    Uint128,
    Isz,
    Usz,
    Iptr,
    Uptr,
    Float16,
    BFloat,
    Float,
    Double,
    Any,
    Fault,
    Typeid,
}

#[derive(Debug, Clone)]
pub enum GenericArg {
    Type(TypeExpr),
    Expr(Expr),
}

#[derive(Debug, Clone)]
pub struct TypeExpr {
    pub kind: TypeExprKind,
    pub span: Span,
}

impl TypeExpr {
    /// Calls `f` with the path of each named type this type is built from,
    /// generic arguments included.
    pub fn for_each_named(&self, f: &mut impl FnMut(&[String])) {
        match &self.kind {
            TypeExprKind::Named { path, generic_args } => {
                f(path);
                for ga in generic_args {
                    if let GenericArg::Type(t) = ga {
                        t.for_each_named(f);
                    }
                }
            }
            TypeExprKind::Ptr(i)
            | TypeExprKind::Array(i, _)
            | TypeExprKind::InferredArray(i)
            | TypeExprKind::Slice(i)
            | TypeExprKind::Vector(i, _)
            | TypeExprKind::InferredVector(i)
            | TypeExprKind::Optional(i)
            | TypeExprKind::Simd(i)
            | TypeExprKind::TypeAssoc { ty: i, .. } => i.for_each_named(f),
            TypeExprKind::FnPtr { ret, params, .. } => {
                ret.for_each_named(f);
                for p in params {
                    p.for_each_named(f);
                }
            }
            TypeExprKind::Prim(_) | TypeExprKind::Typeof(_) | TypeExprKind::CtTypefrom(_) => {}
        }
    }
}

#[derive(Debug, Clone)]
pub enum TypeExprKind {
    Prim(PrimType),
    Named {
        path: Vec<String>,
        generic_args: Vec<GenericArg>,
    },
    Ptr(Box<TypeExpr>),
    Array(Box<TypeExpr>, Box<Expr>),
    InferredArray(Box<TypeExpr>),
    Slice(Box<TypeExpr>),
    Vector(Box<TypeExpr>, Box<Expr>),
    InferredVector(Box<TypeExpr>),
    Optional(Box<TypeExpr>),
    FnPtr {
        ret: Box<TypeExpr>,
        params: Vec<TypeExpr>,
        param_names: Vec<Option<String>>,
        param_defaults: Vec<Option<Expr>>,
        variadic: bool,
    },
    Typeof(Box<Expr>),
    CtTypefrom(Box<Expr>),
    TypeAssoc {
        ty: Box<TypeExpr>,
        prop: String,
        prop_span: Span,
    },
    Simd(Box<TypeExpr>),
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Empty,
    Block(Vec<Stmt>),
    VarDecl(VarDecl),
    MultiVarDecl(Vec<VarDecl>),
    Expr(Expr),
    Return(Option<Expr>),
    If {
        label: Option<String>,
        cond: IfCond,
        /// An unbraced then-statement starting after the closing line.
        misplaced_then: Option<Span>,
        then_br: Box<Stmt>,
        else_br: Option<Box<Stmt>>,
    },
    While {
        label: Option<String>,
        cond: IfCond,
        body: Box<Stmt>,
    },
    DoWhile {
        label: Option<String>,
        body: Box<Stmt>,
        cond: Option<Expr>,
    },
    For {
        label: Option<String>,
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        step: Option<Expr>,
        body: Box<Stmt>,
    },
    Foreach {
        label: Option<String>,
        reverse: bool,
        index_var: Option<(Option<TypeExpr>, String)>,
        elem_ty: Option<TypeExpr>,
        elem_by_ref: bool,
        elem_name: String,
        collection: Expr,
        body: Box<Stmt>,
    },
    Switch {
        label: Option<String>,
        expr: Option<Expr>,
        attrs: Vec<Attribute>,
        cases: Vec<SwitchCase>,
    },
    Break(Option<String>),
    Continue(Option<String>),
    Nextcase {
        label: Option<String>,
        target: Option<Expr>,
        is_default: bool,
    },
    Defer {
        kind: DeferKind,
        catch_var: Option<String>,
        body: Box<Stmt>,
    },
    Assert {
        cond: Expr,
        msg: Option<Expr>,
        args: Vec<Expr>,
    },
    CtIf {
        cond: Expr,
        then_stmts: Vec<Stmt>,
        else_stmts: Vec<Stmt>,
    },
    CtFor {
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        step: Option<Expr>,
        body: Vec<Stmt>,
    },
    CtForeach {
        idx_var: Option<String>,
        val_var: String,
        iterable: Expr,
        body: Vec<Stmt>,
    },
    CtSwitch {
        expr: Option<Expr>,
        cases: Vec<(Vec<CasePattern>, Vec<Stmt>)>,
        default: Vec<Stmt>,
    },
    /// `$assert cond : msg, args;`, or `$error msg, args;` without a
    /// condition.
    CtAssert {
        cond: Option<Expr>,
        msg: Option<Expr>,
        args: Vec<Expr>,
    },
    CtEcho(Expr),
    InlineAsm {
        template: Vec<u8>,
        outputs: Vec<(String, Expr)>,
        inputs: Vec<(String, Expr)>,
        clobbers: Vec<String>,
        /// The `asm { }` block form, whose clobbers the compiler infers.
        block: bool,
    },
    /// An `asm { }` block's `;`-delimited lines, lowered for the target.
    AsmBlock(Vec<Vec<super::token::Token>>),
}

#[derive(Debug, Clone)]
pub enum TryChainElem {
    Bind {
        ty: Option<TypeExpr>,
        name: String,
        expr: Expr,
    },
    Cond(Expr),
}

#[derive(Debug, Clone)]
pub enum IfCond {
    Expr(Expr),
    /// `if (int x = expr)`, `if (var x = expr, x < 5)`, or `while (sz n = read()!)`
    VarBind {
        ty: Option<TypeExpr>,
        name: String,
        expr: Expr,
        extra: Option<Box<Expr>>,
    },
    /// `if (try x = opt)` or `if (try int x = opt && try int y = opt2 && cond)`
    TryBind {
        ty: Option<TypeExpr>,
        name: String,
        expr: Expr,
        chain: Vec<TryChainElem>,
    },
    /// `if (catch err = opt, opt2)` or `if (catch opt1, opt2)`
    CatchBind {
        name: Option<String>,
        expr: Expr,
        extra_exprs: Vec<Expr>,
    },
}

#[derive(Debug, Clone)]
pub struct SwitchCase {
    pub patterns: Vec<CasePattern>, // empty for `default:`
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum CasePattern {
    Single(Expr),
    Range(Expr, Expr),
    Type(TypeExpr),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeferKind {
    Always,
    Try,
    Catch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Pos,
    LogNot,
    BitNot,
    Deref,
    MaybeDeref,
    AddrOf,
    TempAddrOf,
    PreInc,
    PreDec,
    PostInc,
    PostDec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Shl,
    Shr,
    BitAnd,
    BitOr,
    BitXor,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    LogAnd,
    LogOr,
    CtConcat,
    CtAnd,
    CtOr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Assign,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
    ModAssign,
    ShlAssign,
    ShrAssign,
    BitAndAssign,
    BitOrAssign,
    BitXorAssign,
    CtConcatEq,
}

#[derive(Debug, Clone)]
pub struct CallArg {
    pub name: Option<String>,
    pub name_expr: Option<Expr>,
    pub value: Expr,
    pub is_splat: bool,
    pub span: Span,
    /// The source text of `value`, which `$stringify` of a `#` parameter
    /// bound to it returns; empty for an argument the analyzer builds.
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct InitElem {
    pub designator: Option<Designator>,
    pub is_splat: bool,
    pub value: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Designator {
    Field(String),
    FieldEval(Expr),
    Index(Expr),
    IndexRange(Expr, Expr),
    Nested(Vec<Designator>),
}

/// The range of `...$vaarg[range]`: `start..end` with `end` included, or
/// `start:len`; `^n` counts a bound from the end.
#[derive(Debug, Clone)]
pub struct VasplatRange {
    pub start: Option<Box<Expr>>,
    pub start_from_end: bool,
    pub end: Option<Box<Expr>>,
    pub end_from_end: bool,
    pub is_len: bool,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    IntLit(u128, IntSuffix),
    FloatLit(f64, FloatSuffix),
    BoolLit(bool),
    CharLit(u64, u8),
    StringLit(Vec<u8>),
    BytesLit(Vec<u8>),
    Null,
    Ident(String),
    /// An attribute macro's own constant, bound before argument substitution.
    AttrConst {
        module: String,
        name: String,
    },
    Path {
        segments: Vec<String>,
        generic_args: Vec<GenericArg>,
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
    Assign {
        op: AssignOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Ternary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    CtTernary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    Elvis {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    OptionalOr {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Try(Box<Expr>),
    Catch(Box<Expr>),
    /// Postfix `!` (propagate fault to caller) or `FAULT?` (wrap fault as optional).
    Rethrow(Box<Expr>),
    ForceUnwrap(Box<Expr>),
    OptionalFault(Box<Expr>),
    Cast {
        ty: TypeExpr,
        expr: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<CallArg>,
        trailing_body: Option<TrailingBody>,
        is_pure_call: bool,
    },
    Field {
        base: Box<Expr>,
        name: String,
    },
    FieldEval {
        base: Box<Expr>,
        name_expr: Box<Expr>,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
        from_end: bool, // `arr[^1]`
    },
    Slice {
        base: Box<Expr>,
        start: Option<Box<Expr>>,
        start_from_end: bool,
        end: Option<Box<Expr>>,
        end_from_end: bool,
        is_len: bool, // `arr[lo:len]` vs `arr[lo..hi]`
    },
    InitList(Vec<InitElem>),
    TypedInit {
        ty: TypeExpr,
        elems: Vec<InitElem>,
    },
    VectorLit(Vec<Expr>),
    Lambda {
        ret: Option<TypeExpr>,
        params: Vec<Param>,
        attrs: Vec<Attribute>,
        body: Box<FnBody>,
    },
    Lengthof(Box<Expr>),
    /// `Type::prop`: a type property.
    TypeProp {
        ty: TypeExpr,
        prop: String,
        prop_span: Span,
    },
    /// `Type.name`: an enum constant, a member, or a method of the type.
    TypeAccess {
        ty: TypeExpr,
        name: String,
    },
    TypePropEval {
        ty: TypeExpr,
        prop_expr: Box<Expr>,
    },
    BuiltinCall {
        name: String,
        args: Vec<Expr>,
        /// Distinguish a bare builtin from the result of a zero-argument call.
        invoked: bool,
    },
    CtDefined(Vec<Expr>),
    /// `$stringify(#param)`; the parser turns any other operand into its
    /// source text.
    CtStringify(Box<Expr>),
    CtEval(Box<Expr>),
    CtFeature(Box<Expr>),
    CtEmbed(Box<Expr>),
    CtVacount,
    CtVaarg(Box<Expr>),
    CtVasplat(Option<VasplatRange>),
    /// Comma-separated expression sequence (e.g., `for` step `a++, b--`).
    Comma(Vec<Expr>),
    /// Inline statement expression / macro block value: `{| ... |}`.
    StmtExpr(Vec<Stmt>),
}

#[derive(Debug, Clone)]
pub struct TrailingBody {
    pub params: Vec<String>,
    pub param_types: Vec<Option<TypeExpr>>,
    pub stmts: Vec<Stmt>,
}
