use alloc::string::String;
use alloc::vec::Vec;

use super::span::{LineMap, Span};
use super::token::{Dialect, IntRadix, Pragma, QuoteKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExprId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StmtId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeclId(pub u32);

impl ExprId {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl StmtId {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl TypeId {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl DeclId {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone, Default)]
pub struct AstArena {
    pub exprs: Vec<Expr>,
    pub stmts: Vec<Stmt>,
    pub types: Vec<Type>,
    pub decls: Vec<Decl>,
}

impl AstArena {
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

    pub fn alloc_type(&mut self, ty: Type) -> TypeId {
        let id = TypeId(self.types.len() as u32);
        self.types.push(ty);
        id
    }

    pub fn alloc_decl(&mut self, decl: Decl) -> DeclId {
        let id = DeclId(self.decls.len() as u32);
        self.decls.push(decl);
        id
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualIdent {
    pub parts: Vec<Ident>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct CompilationUnit {
    pub kind: UnitKind,
    /// The dialect the unit was parsed in.
    pub dialect: Dialect,
    pub arena: AstArena,
    pub pragmas: Vec<Pragma>,
    pub line_map: LineMap,
    pub span: Span,
}

impl CompilationUnit {
    pub fn expr(&self, id: ExprId) -> &Expr {
        &self.arena.exprs[id.index()]
    }

    pub fn stmt(&self, id: StmtId) -> &Stmt {
        &self.arena.stmts[id.index()]
    }

    pub fn ty(&self, id: TypeId) -> &Type {
        &self.arena.types[id.index()]
    }

    pub fn decl(&self, id: DeclId) -> &Decl {
        &self.arena.decls[id.index()]
    }

    pub fn module_name(&self) -> &Ident {
        match &self.kind {
            UnitKind::Definition(m) => &m.name,
            UnitKind::Implementation(m) | UnitKind::Program(m) => &m.name,
        }
    }
}

#[derive(Debug, Clone)]
pub enum UnitKind {
    Definition(DefinitionModule),
    Implementation(ModuleUnit),
    Program(ModuleUnit),
}

#[derive(Debug, Clone)]
pub struct DefinitionModule {
    pub name: Ident,
    /// Declared `DEFINITION MODULE FOR "C"`.
    pub for_c: bool,
    /// Bound to C by `FOR "C"`, a language tag, or `FOREIGN MODULE`.
    pub foreign: bool,
    pub imports: Vec<Import>,
    pub export: Option<Export>,
    pub decls: Vec<DeclId>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ModuleUnit {
    pub name: Ident,
    pub priority: Option<ExprId>,
    pub imports: Vec<Import>,
    pub block: ModuleBlock,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub from: Option<Ident>,
    pub names: Vec<Ident>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    pub qualified: bool,
    pub names: Vec<Ident>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ModuleBlock {
    pub decls: Vec<DeclId>,
    pub init: Option<BlockBody>,
    pub finally: Option<BlockBody>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ProcBlock {
    pub decls: Vec<DeclId>,
    pub body: Option<BlockBody>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct BlockBody {
    pub normal: Vec<StmtId>,
    pub except: Option<Vec<StmtId>>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Decl {
    pub kind: DeclKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum DeclKind {
    Const(ConstDecl),
    Type(TypeDecl),
    Var(VarDecl),
    Proc(ProcDecl),
    LocalModule(LocalModule),
}

#[derive(Debug, Clone)]
pub struct ConstDecl {
    pub name: Ident,
    pub value: ExprId,
}

#[derive(Debug, Clone)]
pub struct TypeDecl {
    pub name: Ident,
    pub ty: Option<TypeId>,
}

#[derive(Debug, Clone)]
pub struct VarDecl {
    pub vars: Vec<VarSpec>,
    pub ty: TypeId,
}

#[derive(Debug, Clone)]
pub struct VarSpec {
    pub name: Ident,
    pub address: Option<ExprId>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ProcDecl {
    pub heading: ProcHeading,
    pub body: ProcBody,
}

#[derive(Debug, Clone)]
pub enum ProcBody {
    Defined(ProcBlock),
    Forward,
    Interface,
}

#[derive(Debug, Clone)]
pub struct ProcHeading {
    pub name: Ident,
    pub params: Vec<ParamSection>,
    pub is_variadic: bool,
    pub return_type: Option<QualIdent>,
    /// A result written `: [T]`, which a call may discard (GNU Modula-2).
    pub optional_return: bool,
    /// Its language tag names the C convention (XDS `["C"]`, `["StdCall"]`):
    /// the procedure is named by its identifier, unmangled.
    pub c_name: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ParamSection {
    pub is_var: bool,
    pub allow_nil: bool,
    pub names: Vec<Ident>,
    pub ty: FormalType,
    /// GNU Modula-2's optional parameter, `[x: T = v]`, or `[x: T]` where
    /// a prior declaration gives the default `v` that a call omitting it
    /// passes.
    pub optional: bool,
    pub default: Option<ExprId>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FormalType {
    pub open_array_dims: u32,
    pub base: QualIdent,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct LocalModule {
    pub name: Ident,
    pub priority: Option<ExprId>,
    pub imports: Vec<Import>,
    pub export: Option<Export>,
    pub block: ModuleBlock,
}

#[derive(Debug, Clone)]
pub struct Type {
    pub kind: TypeKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum TypeKind {
    Named(QualIdent),
    Enum(Vec<Ident>),
    Subrange {
        base: Option<QualIdent>,
        low: ExprId,
        high: ExprId,
    },
    Array {
        indices: Vec<TypeId>,
        elem: TypeId,
    },
    Record {
        fields: Vec<FieldList>,
        /// gm2's `<* bytealignment (n) *>` before the first field.
        default_align: Option<ExprId>,
    },
    Set {
        packed: bool,
        base: TypeId,
    },
    Pointer {
        target: TypeId,
    },
    Procedure {
        params: Vec<ProcTypeParam>,
        return_type: Option<QualIdent>,
        optional_return: bool,
    },
    /// A declared type followed by gm2's `<* bytealignment (n) *>`.
    Aligned {
        inner: TypeId,
        align: ExprId,
    },
}

#[derive(Debug, Clone)]
pub struct ProcTypeParam {
    pub is_var: bool,
    pub allow_nil: bool,
    pub ty: FormalType,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum FieldList {
    Fixed {
        names: Vec<Ident>,
        ty: TypeId,
        /// A gm2 unused pragma applies to every name in the list.
        unused: bool,
        span: Span,
    },
    Variant {
        tag: Option<Ident>,
        tag_type: QualIdent,
        variants: Vec<Variant>,
        else_fields: Option<Vec<FieldList>>,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct Variant {
    pub labels: Vec<CaseLabel>,
    pub fields: Vec<FieldList>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Assign {
        target: Designator,
        value: ExprId,
    },
    Call {
        callee: Designator,
        args: Vec<ExprId>,
        has_parens: bool,
        discard_result: bool,
    },
    If {
        cond: ExprId,
        then_body: Vec<StmtId>,
        elsifs: Vec<ElsifBranch>,
        else_body: Option<Vec<StmtId>>,
    },
    Case {
        expr: ExprId,
        branches: Vec<CaseBranch>,
        else_body: Option<Vec<StmtId>>,
    },
    While {
        cond: ExprId,
        body: Vec<StmtId>,
    },
    Repeat {
        body: Vec<StmtId>,
        until: ExprId,
    },
    Loop {
        body: Vec<StmtId>,
    },
    For {
        var: Ident,
        start: ExprId,
        end: ExprId,
        step: Option<ExprId>,
        body: Vec<StmtId>,
    },
    With {
        target: Designator,
        body: Vec<StmtId>,
    },
    Exit,
    Return(Option<ExprId>),
    Retry,
    Asm(AsmStmt),
}

/// GNU Modula-2's `ASM [VOLATILE] "(" template [":" outputs [":" inputs
/// [":" clobbers]]] ")"`; `basic` when no `:` follows the template.
#[derive(Debug, Clone)]
pub struct AsmStmt {
    pub volatile: bool,
    pub template: AsmString,
    pub outputs: Vec<AsmElement>,
    pub inputs: Vec<AsmElement>,
    pub clobbers: Vec<AsmString>,
    pub basic: bool,
}

#[derive(Debug, Clone)]
pub struct AsmString {
    pub value: String,
    pub span: Span,
}

/// An operand: `["[" name "]"] "constraint" "(" Expression ")"`.
#[derive(Debug, Clone)]
pub struct AsmElement {
    pub name: Option<Ident>,
    pub constraint: AsmString,
    pub expr: ExprId,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ElsifBranch {
    pub cond: ExprId,
    pub body: Vec<StmtId>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct CaseBranch {
    pub labels: Vec<CaseLabel>,
    pub body: Vec<StmtId>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum CaseLabel {
    Single(ExprId),
    Range {
        low: ExprId,
        high: ExprId,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Int {
        value: u128,
        radix: IntRadix,
    },
    /// The decimal spelling is kept until the dialect and target are known.
    Real(String),
    /// GNU Modula-2's constant for a target floating-point property.
    RealProperty {
        ty: QualIdent,
        property: Ident,
    },
    Char(u32),
    /// The bytes between the quotes.
    String {
        value: Vec<u8>,
        quote: QuoteKind,
    },
    Designator(Designator),
    Call {
        callee: Designator,
        args: Vec<ExprId>,
    },
    Constructor {
        ty: Option<QualIdent>,
        elements: Vec<ConstructorElement>,
    },
    OpenArrayCtor {
        elem_ty: QualIdent,
        elements: Vec<ConstructorElement>,
    },
    Unary {
        op: UnaryOp,
        operand: ExprId,
    },
    Binary {
        op: BinaryOp,
        lhs: ExprId,
        rhs: ExprId,
    },
    Paren(ExprId),
}

#[derive(Debug, Clone)]
pub struct Designator {
    pub base: Ident,
    pub selectors: Vec<Selector>,
    pub span: Span,
}

impl Designator {
    pub fn into_qual_ident(self) -> Result<QualIdent, Self> {
        if self
            .selectors
            .iter()
            .all(|s| matches!(s, Selector::Field(_)))
        {
            let mut parts = Vec::with_capacity(1 + self.selectors.len());
            parts.push(self.base);
            for sel in self.selectors {
                if let Selector::Field(id) = sel {
                    parts.push(id);
                }
            }
            Ok(QualIdent {
                parts,
                span: self.span,
            })
        } else {
            Err(self)
        }
    }
}

#[derive(Debug, Clone)]
pub enum Selector {
    Field(Ident),
    Index { indices: Vec<ExprId>, span: Span },
    Deref { span: Span },
}

#[derive(Debug, Clone)]
pub enum ConstructorElement {
    Single(ExprId),
    Range {
        low: ExprId,
        high: ExprId,
        span: Span,
    },
    Repeated {
        value: ExprId,
        count: ExprId,
        span: Span,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Plus,
    Minus,
    Not,
    BitNot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    RealDiv,
    IntDiv,
    Mod,
    Rem,
    And,
    Or,
    BitAnd,
    BitOr,
    BitXor,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
}
