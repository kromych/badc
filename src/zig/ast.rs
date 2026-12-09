//! Arena-allocated Abstract Syntax Tree for Zig.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ExprId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StmtId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeclId(pub u32);

#[derive(Debug, Clone, Default)]
pub struct AstFile {
    pub exprs: Vec<Expr>,
    pub stmts: Vec<Stmt>,
    pub decls: Vec<Decl>,
    pub root_members: Vec<ContainerMember>,
}

impl AstFile {
    pub fn alloc_expr(&mut self, expr: Expr) -> ExprId {
        let id = ExprId(self.exprs.len() as u32);
        self.exprs.push(expr);
        id
    }

    pub fn alloc_stmt(&mut self, stmt: Stmt) -> StmtId {
        let id = StmtId(self.stmts.len() as u32);
        self.stmts.push(stmt);
        id
    }

    pub fn alloc_decl(&mut self, decl: Decl) -> DeclId {
        let id = DeclId(self.decls.len() as u32);
        self.decls.push(decl);
        id
    }

    pub fn expr(&self, id: ExprId) -> &Expr {
        &self.exprs[id.0 as usize]
    }

    pub fn stmt(&self, id: StmtId) -> &Stmt {
        &self.stmts[id.0 as usize]
    }

    pub fn decl(&self, id: DeclId) -> &Decl {
        &self.decls[id.0 as usize]
    }
}

#[derive(Debug, Clone)]
pub enum ContainerMember {
    Decl(DeclId),
    Field(FieldDef),
    Test(TestDecl),
    ComptimeBlock {
        body: ExprId,
        span: Span,
    },
    UsingNamespace {
        is_pub: bool,
        expr: ExprId,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct TestDecl {
    pub name: Option<String>,
    pub body: ExprId,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FieldDef {
    pub is_comptime: bool,
    pub name: Option<String>, // None for tuple fields
    pub ty: Option<ExprId>,   // None for enum fields or tag-only union fields
    pub align: Option<ExprId>,
    pub default: Option<ExprId>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Decl {
    pub is_pub: bool,
    pub kind: DeclKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum DeclKind {
    Var(VarDecl),
    Fn(FnDecl),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkageKind {
    Normal,
    Extern,
    Export,
}

#[derive(Debug, Clone)]
pub struct VarDecl {
    pub is_const: bool,
    pub is_threadlocal: bool,
    pub is_comptime: bool,
    pub linkage: LinkageKind,
    pub extern_lib: Option<String>,
    pub name: String,
    pub ty: Option<ExprId>,
    pub align: Option<ExprId>,
    pub addrspace: Option<ExprId>,
    pub linksection: Option<ExprId>,
    pub init: Option<ExprId>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub proto: FnProto,
    pub body: Option<ExprId>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FnProto {
    pub name: Option<String>,
    pub linkage: LinkageKind,
    pub extern_lib: Option<String>,
    pub is_inline: bool,
    pub is_noinline: bool,
    pub params: Vec<Param>,
    pub is_varargs: bool,
    pub align: Option<ExprId>,
    pub addrspace: Option<ExprId>,
    pub linksection: Option<ExprId>,
    pub callconv: Option<ExprId>,
    pub ret_ty: ExprId,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub is_comptime: bool,
    pub is_noalias: bool,
    pub name: Option<String>,
    pub ty: ParamType,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ParamType {
    Expr(ExprId),
    Anytype,
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    VarDecl(VarDecl),
    /// Destructuring declaration or assignment: `const a, var b = expr;` or `a, b = expr;`.
    /// A leading `comptime` makes every declared variable comptime and every store comptime.
    Destructure {
        targets: Vec<DestructureTarget>,
        value: ExprId,
        is_comptime: bool,
    },
    Assign {
        lhs: ExprId,
        op: AssignOp,
        rhs: ExprId,
    },
    Expr(ExprId),
    Defer {
        body: ExprId,
    },
    ErrDefer {
        capture: Option<String>,
        body: ExprId,
    },
    Comptime(ExprId),
    NoSuspend(ExprId),
}

#[derive(Debug, Clone)]
pub enum DestructureTarget {
    VarDecl {
        is_const: bool,
        name: String,
        ty: Option<ExprId>,
        span: Span,
    },
    Expr(ExprId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Assign,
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
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerLayout {
    Auto,
    Extern,
    Packed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerKind {
    Struct,
    Enum,
    Union,
    Opaque,
}

#[derive(Debug, Clone)]
pub enum UnionTag {
    None,
    AutoEnum,
    Explicit(ExprId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PtrSize {
    One,
    Many,
    Slice,
    C,
}

#[derive(Debug, Clone)]
pub struct PtrType {
    pub size: PtrSize,
    pub is_const: bool,
    pub is_volatile: bool,
    pub is_allowzero: bool,
    pub align: Option<ExprId>,
    pub align_bit_range: Option<(ExprId, ExprId)>,
    pub addrspace: Option<ExprId>,
    pub sentinel: Option<ExprId>,
    pub child: ExprId,
}

#[derive(Debug, Clone)]
pub struct Capture {
    pub name: String,
    pub is_ptr: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ForInput {
    Expr(ExprId),
    Range { start: ExprId, end: Option<ExprId> },
}

#[derive(Debug, Clone)]
pub struct SwitchProng {
    pub is_inline: bool,
    pub cases: Vec<SwitchCase>,
    pub is_else: bool,
    pub capture: Option<Capture>,
    pub tag_capture: Option<String>,
    pub body: ExprId,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum SwitchCase {
    Single(ExprId),
    Range(ExprId, ExprId),
    /// `_`: the values of a non-exhaustive enum that name no field.
    Unnamed,
}

#[derive(Debug, Clone)]
pub enum InitField {
    Named {
        name: String,
        value: ExprId,
        span: Span,
    },
    Positional(ExprId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Not,
    Neg,
    NegWrap,
    BitNot,
    AddrOf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    BitAnd,
    BitXor,
    BitOr,
    ErrorMerge,
    Orelse,
    Shl,
    ShlSat,
    Shr,
    Add,
    AddWrap,
    AddSat,
    Sub,
    SubWrap,
    SubSat,
    ArrayCat,
    Mul,
    MulWrap,
    MulSat,
    Div,
    Rem,
    ArrayMul,
}

#[derive(Debug, Clone)]
pub struct AsmOutput {
    pub name: String,
    pub constraint: String,
    pub target: Option<ExprId>, // None for `-> RetType`
    pub ret_ty: Option<ExprId>,
}

#[derive(Debug, Clone)]
pub struct AsmInput {
    pub name: String,
    pub constraint: String,
    pub expr: ExprId,
}

#[derive(Debug, Clone)]
pub struct AsmExpr {
    pub is_volatile: bool,
    pub template: ExprId,
    pub outputs: Vec<AsmOutput>,
    pub inputs: Vec<AsmInput>,
    pub clobbers: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    IntLit(u128),
    /// 64-bit limbs, least significant first.
    BigIntLit(Vec<u64>),
    FloatLit(f64),
    CharLit(u32),
    StringLit(Vec<u8>),
    Ident(String),
    EnumLiteral(String),
    Unreachable,

    // Grouping / blocks
    Block {
        label: Option<String>,
        stmts: Vec<StmtId>,
    },

    // Operators
    Unary {
        op: UnaryOp,
        operand: ExprId,
    },
    Binary {
        op: BinaryOp,
        lhs: ExprId,
        rhs: ExprId,
    },
    Catch {
        lhs: ExprId,
        capture: Option<String>,
        rhs: ExprId,
    },
    Try(ExprId),
    Comptime(ExprId),
    NoSuspend(ExprId),
    Suspend(Option<ExprId>),
    Resume(ExprId),
    ErrorUnion {
        err: ExprId,
        payload: ExprId,
    },
    InferredErrorUnion(ExprId),

    // Postfix
    Field {
        base: ExprId,
        name: String,
    },
    Deref(ExprId),
    UnwrapOptional(ExprId),
    Index {
        base: ExprId,
        index: ExprId,
    },
    Slice {
        base: ExprId,
        start: ExprId,
        end: Option<ExprId>,
        sentinel: Option<ExprId>,
    },
    Call {
        callee: ExprId,
        args: Vec<ExprId>,
    },
    BuiltinCall {
        name: String,
        args: Vec<ExprId>,
    },
    Init {
        ty: Option<ExprId>,
        fields: Vec<InitField>,
    },

    // Control flow
    If {
        cond: ExprId,
        capture: Option<Capture>,
        then_expr: ExprId,
        else_capture: Option<Capture>,
        else_expr: Option<ExprId>,
    },
    While {
        label: Option<String>,
        is_inline: bool,
        cond: ExprId,
        capture: Option<Capture>,
        cont: Option<ExprId>,
        body: ExprId,
        else_capture: Option<Capture>,
        else_expr: Option<ExprId>,
    },
    For {
        label: Option<String>,
        is_inline: bool,
        inputs: Vec<ForInput>,
        captures: Vec<Capture>,
        body: ExprId,
        else_expr: Option<ExprId>,
    },
    Switch {
        label: Option<String>,
        cond: ExprId,
        prongs: Vec<SwitchProng>,
    },
    Return(Option<ExprId>),
    Break {
        label: Option<String>,
        value: Option<ExprId>,
    },
    Continue {
        label: Option<String>,
        value: Option<ExprId>,
    },

    // Type constructors
    OptionalType(ExprId),
    PtrType(Box<PtrType>),
    ArrayType {
        len: Option<ExprId>, // None for `[_]T`
        sentinel: Option<ExprId>,
        child: ExprId,
    },
    ErrorSet(Vec<String>),
    ErrorValue(String),
    FnType(Box<FnProto>),
    AnyFrameType(Option<ExprId>),
    Container {
        kind: ContainerKind,
        layout: ContainerLayout,
        backing_ty: Option<ExprId>,
        union_tag: UnionTag,
        non_exhaustive: bool,
        members: Vec<ContainerMember>,
    },
    Asm(Box<AsmExpr>),
}
