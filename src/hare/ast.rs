use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::error::Loc;
use super::token::NumSuffix;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ident(pub Vec<String>);

impl Ident {
    pub fn single(name: impl Into<String>) -> Self {
        Self(alloc::vec![name.into()])
    }

    pub fn last(&self) -> &str {
        self.0.last().map(String::as_str).unwrap_or("")
    }

    pub fn unparse(&self) -> String {
        self.0.join("::")
    }

    pub fn to_sym(&self) -> String {
        self.0.join(".")
    }

    pub fn with_prefix(&self, ns: &[String]) -> Self {
        let mut out = Vec::with_capacity(ns.len() + self.0.len());
        out.extend(ns.iter().cloned());
        out.extend(self.0.iter().cloned());
        Self(out)
    }

    pub fn is_single(&self) -> bool {
        self.0.len() == 1
    }
}

#[derive(Debug, Clone)]
pub struct Import {
    pub loc: Loc,
    pub ident: Ident,
    pub mode: ImportMode,
}

#[derive(Debug, Clone)]
pub enum ImportMode {
    Normal,
    Alias(String),
    Members(Vec<(Loc, String)>),
    Wildcard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimType {
    Bool,
    Done,
    F32,
    F64,
    I8,
    I16,
    I32,
    I64,
    Int,
    Never,
    Nomem,
    Null,
    Opaque,
    Rune,
    Size,
    Str,
    U8,
    U16,
    U32,
    U64,
    Uint,
    Uintptr,
    Valist,
    Void,
}

impl PrimType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::Done => "done",
            Self::F32 => "f32",
            Self::F64 => "f64",
            Self::I8 => "i8",
            Self::I16 => "i16",
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::Int => "int",
            Self::Never => "never",
            Self::Nomem => "nomem",
            Self::Null => "null",
            Self::Opaque => "opaque",
            Self::Rune => "rune",
            Self::Size => "size",
            Self::Str => "str",
            Self::U8 => "u8",
            Self::U16 => "u16",
            Self::U32 => "u32",
            Self::U64 => "u64",
            Self::Uint => "uint",
            Self::Uintptr => "uintptr",
            Self::Valist => "valist",
            Self::Void => "void",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variadism {
    None,
    C,
    Hare,
}

#[derive(Debug, Clone)]
pub struct FuncParam {
    pub loc: Loc,
    pub name: String,
    pub ty: TypeExpr,
    pub default_val: Option<Expr>,
}

#[derive(Debug, Clone)]
pub struct FuncType {
    pub params: Vec<FuncParam>,
    pub variadism: Variadism,
    pub result: Box<TypeExpr>,
}

#[derive(Debug, Clone)]
pub struct StructFieldDecl {
    pub loc: Loc,
    /// `None` for anonymous/embedded struct/union/alias; `Some("_")` for padding field.
    pub name: Option<String>,
    pub ty: TypeExpr,
}

#[derive(Debug, Clone)]
pub struct EnumVariantDecl {
    pub loc: Loc,
    pub name: String,
    pub value: Option<Expr>,
}

#[derive(Debug, Clone)]
pub enum ArrayLen {
    Bounded(Box<Expr>),
    Unbounded,
    Contextual,
}

#[derive(Debug, Clone)]
pub struct TaggedMember {
    pub ty: TypeExpr,
    pub unwrap: bool,
}

#[derive(Debug, Clone)]
pub struct TypeExpr {
    pub loc: Loc,
    pub kind: TypeKind,
}

#[derive(Debug, Clone)]
pub enum TypeKind {
    Prim(PrimType),
    Alias(Ident),
    Error(Box<TypeExpr>),
    Pointer {
        nullable: bool,
        referent: Box<TypeExpr>,
    },
    Slice(Box<TypeExpr>),
    Array {
        len: ArrayLen,
        elem: Box<TypeExpr>,
    },
    Struct {
        packed: bool,
        fields: Vec<StructFieldDecl>,
    },
    Union {
        fields: Vec<StructFieldDecl>,
    },
    Tuple(Vec<TypeExpr>),
    Tagged(Vec<TaggedMember>),
    Enum {
        storage: PrimType,
        variants: Vec<EnumVariantDecl>,
    },
    Func(FuncType),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Band,
    Bor,
    Bxor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Land,
    Lor,
    Lxor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Bnot,
    Lnot,
    Deref,
    Addr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastKind {
    Cast,
    Assert,
    Test,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocKind {
    Object,
    Cap,
    Copy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForKind {
    Accumulator,
    EachValue,
    EachPointer,
    EachIterator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingKind {
    Let,
    Const,
    Def,
}

#[derive(Debug, Clone)]
pub enum BindingPattern {
    Single(Option<String>),
    Tuple(Vec<Option<String>>),
}

#[derive(Debug, Clone)]
pub struct BindingItem {
    pub loc: Loc,
    pub pattern: BindingPattern,
    pub ty: Option<TypeExpr>,
    pub init: Expr,
}

#[derive(Debug, Clone)]
pub struct StructFieldInit {
    pub loc: Loc,
    /// `None` for embedded anonymous struct init (`Inner { ... }` or `struct { ... }`).
    pub name: Option<String>,
    pub ty: Option<TypeExpr>,
    pub init: Expr,
}

#[derive(Debug, Clone)]
pub struct SwitchCase {
    pub loc: Loc,
    /// Empty for default (`case =>`).
    pub options: Vec<Expr>,
    pub body: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub struct MatchCase {
    pub loc: Loc,
    pub name: Option<String>,
    /// `None` for default (`case =>`).
    pub ty: Option<TypeExpr>,
    pub body: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub loc: Loc,
    pub kind: ExprKind,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    // Literals
    Bool(bool),
    Null,
    Void,
    Done,
    Nomem,
    Undefined,
    Int {
        val: u64,
        suffix: NumSuffix,
    },
    Float {
        val: f64,
        suffix: NumSuffix,
    },
    Rune(char),
    Str(Vec<u8>),
    Array {
        elems: Vec<Expr>,
        expand: bool,
    },
    Tuple(Vec<Expr>),
    Struct {
        ty: Option<Ident>,
        fields: Vec<StructFieldInit>,
        autofill: bool,
        undefined: bool,
    },

    // Access
    Ident(Ident),
    Field {
        obj: Box<Expr>,
        name: String,
    },
    TupleIndex {
        obj: Box<Expr>,
        index: u64,
    },
    Index {
        obj: Box<Expr>,
        index: Box<Expr>,
    },
    Slice {
        obj: Box<Expr>,
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
    },

    // Operators
    Unary {
        op: UnOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Cast {
        kind: CastKind,
        value: Box<Expr>,
        ty: TypeExpr,
    },
    Propagate {
        value: Box<Expr>,
        abort: bool,
    },
    Assign {
        /// `None` for plain `=`; `Some(op)` for compound `op=`.
        op: Option<BinOp>,
        /// `None` for discard `_ = value`.
        target: Option<Box<Expr>>,
        value: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
        variadic_spread: bool,
    },

    // Control flow and blocks
    Compound {
        label: Option<String>,
        stmts: Vec<Expr>,
        /// The closing brace.
        end: Loc,
    },
    Binding {
        kind: BindingKind,
        is_static: bool,
        items: Vec<BindingItem>,
    },
    If {
        cond: Box<Expr>,
        then_br: Box<Expr>,
        else_br: Option<Box<Expr>>,
    },
    IfLet {
        binding: Box<Expr>,
        then_br: Box<Expr>,
        else_br: Option<Box<Expr>>,
    },
    For {
        kind: ForKind,
        label: Option<String>,
        bindings: Option<Box<Expr>>,
        cond: Option<Box<Expr>>,
        afterthought: Option<Box<Expr>>,
        body: Box<Expr>,
        else_br: Option<Box<Expr>>,
    },
    Switch {
        label: Option<String>,
        value: Box<Expr>,
        cases: Vec<SwitchCase>,
    },
    Match {
        label: Option<String>,
        value: Box<Expr>,
        cases: Vec<MatchCase>,
    },
    Break {
        label: Option<String>,
        value: Option<Box<Expr>>,
    },
    Continue {
        label: Option<String>,
    },
    Yield {
        label: Option<String>,
        value: Option<Box<Expr>>,
    },
    Return {
        value: Option<Box<Expr>>,
    },
    Defer(Box<Expr>),

    // Builtins
    Assert {
        cond: Option<Box<Expr>>,
        message: Option<Box<Expr>>,
        is_static: bool,
    },
    Alloc {
        kind: AllocKind,
        init: Box<Expr>,
        cap: Option<Box<Expr>>,
    },
    Free(Box<Expr>),
    Append {
        object: Box<Expr>,
        value: Box<Expr>,
        length: Option<Box<Expr>>,
        is_static: bool,
        is_multi: bool,
    },
    Insert {
        object: Box<Expr>,
        value: Box<Expr>,
        length: Option<Box<Expr>>,
        is_static: bool,
        is_multi: bool,
    },
    Delete {
        expr: Box<Expr>,
        is_static: bool,
    },
    SizeOf(TypeExpr),
    AlignOf(TypeExpr),
    LenOf(Box<Expr>),
    OffsetOf(Box<Expr>),
    Defined(Ident),
    VaStart,
    VaArg {
        ap: Box<Expr>,
        ty: TypeExpr,
    },
    VaEnd(Box<Expr>),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FuncFlags {
    pub init: bool,
    pub fini: bool,
    pub test: bool,
}

#[derive(Debug, Clone)]
pub struct Decl {
    pub loc: Loc,
    pub exported: bool,
    pub kind: DeclKind,
}

#[derive(Debug, Clone)]
pub enum DeclKind {
    Global {
        is_const: bool,
        threadlocal: bool,
        symbol: Option<String>,
        ident: Ident,
        ty: Option<TypeExpr>,
        init: Option<Expr>,
    },
    Const {
        ident: Ident,
        ty: Option<TypeExpr>,
        init: Expr,
    },
    Type {
        ident: Ident,
        ty: TypeExpr,
    },
    Func {
        flags: FuncFlags,
        symbol: Option<String>,
        ident: Ident,
        proto: FuncType,
        body: Option<Expr>,
    },
    StaticAssert {
        cond: Option<Expr>,
        message: Option<Expr>,
    },
}

#[derive(Debug, Clone)]
pub struct Subunit {
    pub file: usize,
    pub imports: Vec<Import>,
    pub decls: Vec<Decl>,
}

#[derive(Debug, Clone)]
pub struct Unit {
    pub ns: Vec<String>,
    pub subunits: Vec<Subunit>,
}
