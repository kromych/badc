//! Arena-allocated Abstract Syntax Tree for Zig.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::diag::ZigError;
use super::span::Span;
use crate::badc_codegen::softfloat::F128;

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
    /// The errors Zig's AstGen reports beyond the syntax, which a file
    /// raises once analysis imports it.
    pub astgen_errors: Vec<ZigError>,
    /// The identifier expressions spelled `@"..."`: they name a
    /// declaration even where the name is a primitive's.
    pub quoted_idents: BTreeSet<ExprId>,
    /// The field pointer operands of the `@fieldParentPtr` calls a chain of
    /// pointer casts with an `@alignCast` wraps: those may increase the
    /// pointer's alignment.
    pub align_cast_parents: BTreeSet<ExprId>,
    /// The one expression of a ZON file; `None` for a Zig file.
    pub zon_root: Option<ExprId>,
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

    /// Whether `id` refers to any of `names` by identifier, anywhere within it.
    pub fn mentions(&self, id: ExprId, names: &[&str]) -> bool {
        self.any_expr(
            id,
            |k| matches!(k, ExprKind::Ident(n) if names.contains(&n.as_str())),
        )
    }

    /// Whether `id` or any expression within it satisfies `pred`.
    pub fn any_expr(&self, id: ExprId, mut pred: impl FnMut(&ExprKind) -> bool) -> bool {
        let mut work = alloc::vec![id];
        while let Some(e) = work.pop() {
            if pred(&self.expr(e).kind) {
                return true;
            }
            self.child_exprs(e, &mut work);
        }
        false
    }

    /// How `id` is stored to a destination: the language reference's "Result
    /// Locations". The analysis of run-time code and the evaluator both ask here.
    pub fn storing(&self, id: ExprId) -> Storing {
        match &self.expr(id).kind {
            ExprKind::Init { ty: None, fields } if !fields.is_empty() => Storing::Parts,
            ExprKind::Init { .. } => Storing::Whole,
            _ if self.uses_destination(id) => Storing::Branches,
            _ => Storing::Whole,
        }
    }

    /// Whether a `.{ ... }` gets the destination of `id`, by the rules of
    /// Zig's `AstRlAnnotate`.
    fn uses_destination(&self, id: ExprId) -> bool {
        match &self.expr(id).kind {
            ExprKind::Init { ty, .. } => ty.is_none(),
            ExprKind::NoSuspend(e) => self.uses_destination(*e),
            ExprKind::If {
                then_expr,
                else_expr: Some(else_expr),
                ..
            } => self.uses_destination(*then_expr) || self.uses_destination(*else_expr),
            ExprKind::Switch { prongs, .. } => {
                (prongs.iter()).any(|p| self.uses_destination(p.body))
            }
            ExprKind::Catch { rhs, .. }
            | ExprKind::Binary {
                op: BinaryOp::Orelse,
                rhs,
                ..
            } => self.uses_destination(*rhs),
            ExprKind::Block { label: Some(l), .. } => {
                self.break_uses_destination(id, Some(&l.name), false)
            }
            ExprKind::While {
                label,
                body,
                else_expr,
                ..
            }
            | ExprKind::For {
                label,
                body,
                else_expr,
                ..
            } => {
                else_expr.is_some_and(|e| self.uses_destination(e))
                    || self.break_uses_destination(*body, Label::name_of(label), true)
            }
            _ => false,
        }
    }

    /// Whether a `break` in `id` with an operand that uses the destination
    /// leaves the block or loop named `label`, or, when `unnamed`, the loop
    /// that a `break` with no label leaves.
    fn break_uses_destination(&self, id: ExprId, label: Option<&str>, unnamed: bool) -> bool {
        let mut work = vec![(id, unnamed)];
        let mut inner = Vec::new();
        while let Some((e, unnamed)) = work.pop() {
            let kind = &self.expr(e).kind;
            let own = match kind {
                ExprKind::Container { .. } => continue,
                ExprKind::Break {
                    label: to,
                    value: Some(v),
                } if to.as_deref().map_or(unnamed, |l| Some(l) == label)
                    && self.uses_destination(*v) =>
                {
                    return true;
                }
                ExprKind::While { body, .. } | ExprKind::For { body, .. } => Some(*body),
                _ => None,
            };
            self.child_exprs(e, &mut inner);
            work.extend(inner.drain(..).map(|c| (c, unnamed && own != Some(c))));
        }
        false
    }

    /// Append the expressions `id` contains directly, with those of its
    /// statements, declarations and container members.
    pub fn child_exprs(&self, id: ExprId, out: &mut Vec<ExprId>) {
        match &self.expr(id).kind {
            ExprKind::IntLit(_)
            | ExprKind::BigIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::Ident(_)
            | ExprKind::EnumLiteral(_)
            | ExprKind::Unreachable
            | ExprKind::ErrorSet(_)
            | ExprKind::ErrorValue(_) => {}
            ExprKind::Block { stmts, .. } => {
                for &s in stmts {
                    self.stmt_exprs(s, out);
                }
            }
            ExprKind::Unary { operand: e, .. }
            | ExprKind::Try(e)
            | ExprKind::Comptime(e)
            | ExprKind::NoSuspend(e)
            | ExprKind::Resume(e)
            | ExprKind::InferredErrorUnion(e)
            | ExprKind::Field { base: e, .. }
            | ExprKind::Deref(e)
            | ExprKind::UnwrapOptional(e)
            | ExprKind::OptionalType(e) => out.push(*e),
            ExprKind::Suspend(e)
            | ExprKind::Return(e)
            | ExprKind::Break { value: e, .. }
            | ExprKind::Continue { value: e, .. }
            | ExprKind::AnyFrameType(e) => out.extend(*e),
            ExprKind::Binary { lhs: a, rhs: b, .. }
            | ExprKind::Catch { lhs: a, rhs: b, .. }
            | ExprKind::ErrorUnion { err: a, payload: b }
            | ExprKind::Index { base: a, index: b } => out.extend([*a, *b]),
            ExprKind::Slice {
                base,
                start,
                end,
                sentinel,
            } => out.extend(
                [Some(*base), Some(*start), *end, *sentinel]
                    .into_iter()
                    .flatten(),
            ),
            ExprKind::Call { callee, args, .. } => {
                out.push(*callee);
                out.extend(args);
            }
            ExprKind::BuiltinCall { args, .. } => out.extend(args),
            ExprKind::Init { ty, fields } => {
                out.extend(*ty);
                out.extend(fields.iter().map(|f| match f {
                    InitField::Named { value, .. } | InitField::Positional(value) => *value,
                }));
            }
            ExprKind::If {
                cond,
                then_expr,
                else_expr,
                ..
            } => out.extend(
                [Some(*cond), Some(*then_expr), *else_expr]
                    .into_iter()
                    .flatten(),
            ),
            ExprKind::While {
                cond,
                cont,
                body,
                else_expr,
                ..
            } => out.extend(
                [Some(*cond), *cont, Some(*body), *else_expr]
                    .into_iter()
                    .flatten(),
            ),
            ExprKind::For {
                inputs,
                body,
                else_expr,
                ..
            } => {
                for input in inputs {
                    match input {
                        ForInput::Expr(e) => out.push(*e),
                        ForInput::Range { start, end } => {
                            out.extend([Some(*start), *end].into_iter().flatten())
                        }
                    }
                }
                out.extend([Some(*body), *else_expr].into_iter().flatten());
            }
            ExprKind::Switch { cond, prongs, .. } => {
                out.push(*cond);
                for p in prongs {
                    for c in &p.cases {
                        match c {
                            SwitchCase::Single(e) => out.push(*e),
                            SwitchCase::Range(a, b) => out.extend([*a, *b]),
                            SwitchCase::Unnamed => {}
                        }
                    }
                    out.push(p.body);
                }
            }
            ExprKind::PtrType(pt) => {
                let bits = pt.align_bit_range.map(|(a, b)| [a, b]);
                out.extend(
                    [pt.align, pt.addrspace, pt.sentinel, Some(pt.child)]
                        .into_iter()
                        .flatten(),
                );
                out.extend(bits.into_iter().flatten());
            }
            ExprKind::ArrayType {
                len,
                sentinel,
                child,
            } => out.extend([*len, *sentinel, Some(*child)].into_iter().flatten()),
            ExprKind::FnType(proto) => Self::proto_exprs(proto, out),
            ExprKind::Container {
                backing_ty,
                union_tag,
                members,
                ..
            } => {
                out.extend(*backing_ty);
                if let UnionTag::Explicit(t) = union_tag {
                    out.push(*t);
                }
                for m in members {
                    match m {
                        ContainerMember::Decl(d) => self.decl_exprs(*d, out),
                        ContainerMember::Field(f) => {
                            out.extend([f.ty, f.align, f.default].into_iter().flatten());
                        }
                        ContainerMember::Test(t) => out.push(t.body),
                        ContainerMember::ComptimeBlock { body, .. } => out.push(*body),
                    }
                }
            }
            ExprKind::Asm(a) => {
                out.push(a.template);
                for o in &a.outputs {
                    out.extend([o.target, o.ret_ty].into_iter().flatten());
                }
                out.extend(a.inputs.iter().map(|i| i.expr));
            }
        }
    }

    fn stmt_exprs(&self, id: StmtId, out: &mut Vec<ExprId>) {
        match &self.stmt(id).kind {
            StmtKind::VarDecl(v) => Self::var_exprs(v, out),
            StmtKind::Destructure { targets, value, .. } => {
                for t in targets {
                    match t {
                        DestructureTarget::VarDecl { ty, align, .. } => {
                            out.extend(*ty);
                            out.extend(*align);
                        }
                        DestructureTarget::Expr(e) => out.push(*e),
                    }
                }
                out.push(*value);
            }
            StmtKind::Assign { lhs, rhs, .. } => out.extend([*lhs, *rhs]),
            StmtKind::Expr(e)
            | StmtKind::Defer { body: e }
            | StmtKind::ErrDefer { body: e, .. }
            | StmtKind::Comptime(e)
            | StmtKind::NoSuspend(e) => out.push(*e),
        }
    }

    fn decl_exprs(&self, id: DeclId, out: &mut Vec<ExprId>) {
        match &self.decl(id).kind {
            DeclKind::Var(v) => Self::var_exprs(v, out),
            DeclKind::Fn(f) => {
                Self::proto_exprs(&f.proto, out);
                out.extend(f.body);
            }
        }
    }

    fn var_exprs(v: &VarDecl, out: &mut Vec<ExprId>) {
        out.extend(
            [v.ty, v.align, v.addrspace, v.linksection, v.init]
                .into_iter()
                .flatten(),
        );
    }

    fn proto_exprs(p: &FnProto, out: &mut Vec<ExprId>) {
        out.extend(p.params.iter().filter_map(|p| match p.ty {
            ParamType::Expr(e) => Some(e),
            ParamType::Anytype => None,
        }));
        out.extend(
            [
                p.align,
                p.addrspace,
                p.linksection,
                p.callconv,
                Some(p.ret_ty),
            ]
            .into_iter()
            .flatten(),
        );
    }
}

#[derive(Debug, Clone)]
pub enum ContainerMember {
    Decl(DeclId),
    Field(FieldDef),
    Test(TestDecl),
    ComptimeBlock { body: ExprId, span: Span },
}

#[derive(Debug, Clone)]
pub struct TestDecl {
    pub name: Option<String>,
    /// Named by a declaration (`test foo {}`) rather than a string.
    pub is_decltest: bool,
    pub name_span: Span,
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

impl Decl {
    /// The declaration from its `const`, `var`, or `fn`.
    pub fn from_keyword(&self) -> Span {
        match &self.kind {
            DeclKind::Var(v) => v.span,
            DeclKind::Fn(f) => f.span,
        }
    }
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
    pub name_span: Span,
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
    pub name_span: Span,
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
    pub name_span: Span,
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
        capture: Option<Capture>,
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
        name_span: Span,
        ty: Option<ExprId>,
        align: Option<ExprId>,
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

impl AssignOp {
    /// The operator `op` of `a op= b`, which stores `a op b`; none for `=`.
    pub fn binary(self) -> Option<BinaryOp> {
        Some(match self {
            AssignOp::Assign => return None,
            AssignOp::Add => BinaryOp::Add,
            AssignOp::AddWrap => BinaryOp::AddWrap,
            AssignOp::AddSat => BinaryOp::AddSat,
            AssignOp::Sub => BinaryOp::Sub,
            AssignOp::SubWrap => BinaryOp::SubWrap,
            AssignOp::SubSat => BinaryOp::SubSat,
            AssignOp::Mul => BinaryOp::Mul,
            AssignOp::MulWrap => BinaryOp::MulWrap,
            AssignOp::MulSat => BinaryOp::MulSat,
            AssignOp::Div => BinaryOp::Div,
            AssignOp::Rem => BinaryOp::Rem,
            AssignOp::BitAnd => BinaryOp::BitAnd,
            AssignOp::BitOr => BinaryOp::BitOr,
            AssignOp::BitXor => BinaryOp::BitXor,
            AssignOp::Shl => BinaryOp::Shl,
            AssignOp::ShlSat => BinaryOp::ShlSat,
            AssignOp::Shr => BinaryOp::Shr,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    /// The token a diagnostic on this expression points at. Keep the
    /// expression's full source range available to its enclosing nodes.
    pub(crate) fn diagnostic_span(&self) -> Span {
        match self.kind {
            ExprKind::Binary { op_at, .. } => op_at,
            _ => self.span,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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

/// How the value of an expression gets to its destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storing {
    /// `.{ ... }`: part by part, each with a destination of its own.
    Parts,
    /// A branching expression with a `.{ ... }` among its branches: each
    /// branch stores its value.
    Branches,
    /// Any other expression, `T{ ... }` and `@as(T, e)` among them: its value
    /// is complete before it is stored.
    Whole,
}

#[derive(Debug, Clone)]
pub struct Capture {
    pub name: String,
    pub is_ptr: bool,
    /// The name's span.
    pub span: Span,
}

/// The label of a block, loop or switch.
#[derive(Debug, Clone)]
pub struct Label {
    pub name: String,
    pub span: Span,
}

impl Label {
    pub fn name_of(label: &Option<Label>) -> Option<&str> {
        label.as_ref().map(|l| l.name.as_str())
    }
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
    pub tag_capture: Option<Capture>,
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
    /// Retained for callers building an AST directly. The parser does not produce it.
    ArrayMul,
}

impl BinaryOp {
    /// `+`, `-`, `*`, `/`, and `%` with their wrapping and saturating forms.
    pub fn is_arithmetic(self) -> bool {
        matches!(
            self,
            Self::Add
                | Self::AddWrap
                | Self::AddSat
                | Self::Sub
                | Self::SubWrap
                | Self::SubSat
                | Self::Mul
                | Self::MulWrap
                | Self::MulSat
                | Self::Div
                | Self::Rem
        )
    }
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
    FloatLit(F128),
    CharLit(u32),
    StringLit(Vec<u8>),
    Ident(String),
    EnumLiteral(String),
    Unreachable,

    // Grouping / blocks
    Block {
        label: Option<Label>,
        stmts: Vec<StmtId>,
    },

    // Operators
    Unary {
        op: UnaryOp,
        operand: ExprId,
    },
    Binary {
        op: BinaryOp,
        op_at: Span,
        lhs: ExprId,
        rhs: ExprId,
    },
    Catch {
        lhs: ExprId,
        capture: Option<Capture>,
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
        /// The name's token, where Zig reports what concerns the field.
        name_at: Span,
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
        /// The source offset of the `(`.
        lparen: u32,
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
        label: Option<Label>,
        is_inline: bool,
        cond: ExprId,
        capture: Option<Capture>,
        cont: Option<ExprId>,
        body: ExprId,
        else_capture: Option<Capture>,
        else_expr: Option<ExprId>,
    },
    For {
        label: Option<Label>,
        is_inline: bool,
        inputs: Vec<ForInput>,
        captures: Vec<Capture>,
        body: ExprId,
        else_expr: Option<ExprId>,
    },
    Switch {
        label: Option<Label>,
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

impl ExprKind {
    /// Whether the value is that of a branch, to which AstGen passes the
    /// result location. The branches of an `if` with no `else` give `void`.
    pub fn has_branches(&self) -> bool {
        match self {
            Self::If { else_expr, .. } => else_expr.is_some(),
            Self::Block { label, .. } => label.is_some(),
            Self::Switch { .. }
            | Self::While { .. }
            | Self::For { .. }
            | Self::Catch { .. }
            | Self::NoSuspend(_)
            | Self::Binary {
                op: BinaryOp::Orelse,
                ..
            } => true,
            _ => false,
        }
    }

    /// The operand of `.?`, `try`, `catch` or `orelse`, whose payload the
    /// expression is while the operand holds one.
    pub fn unwrapped(&self) -> Option<ExprId> {
        match self {
            Self::UnwrapOptional(operand)
            | Self::Try(operand)
            | Self::Catch { lhs: operand, .. }
            | Self::Binary {
                op: BinaryOp::Orelse,
                lhs: operand,
                ..
            } => Some(*operand),
            _ => None,
        }
    }
}
