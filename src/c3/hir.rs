//! Typed high-level IR (HIR) emitted by semantic analysis and consumed by SSA IRgen.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::{BinaryOp, DeferKind};
use super::span::Span;
use super::types::{BitFieldInfo, ConstVal, TypeId, TypeTable};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FnId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GlobalId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FaultId(pub u32);

#[derive(Debug, Clone)]
pub struct FaultInfo {
    pub id: FaultId,
    pub name: String,
    pub qualified: String,
}

impl FaultInfo {
    /// C3 `fault.description` string (`"<last_module_segment>::<name>"`).
    pub fn description(&self) -> String {
        if let Some((mod_path, fname)) = self.qualified.rsplit_once("::") {
            let mod_leaf = mod_path.rsplit("::").next().unwrap_or(mod_path);
            let mod_leaf = mod_leaf.split('$').next().unwrap_or(mod_leaf);
            alloc::format!("{mod_leaf}::{fname}")
        } else {
            self.qualified.clone()
        }
    }
}

#[derive(Debug, Clone)]
pub struct IfaceImplEntry {
    pub concrete_tid: u64,
    pub method_hash: u64,
    pub fn_id: FnId,
    pub offset: u64,
}

#[derive(Debug, Clone)]
pub struct TypeMetaEntry {
    pub stable_id: u64,
    pub size: u64,
    pub kind: u8,
    pub len: u64,
    pub inner_id: u64,
    pub parent_id: u64,
    pub names: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct TypedProgram {
    pub types: TypeTable,
    pub faults: Vec<FaultInfo>,
    pub globals: Vec<TypedGlobal>,
    pub extern_fns: Vec<ExternFnInfo>,
    pub fns: Vec<TypedFn>,
    pub iface_impls: Vec<IfaceImplEntry>,
    /// `@operator(==)` overloads keyed by receiver `TypeId` (used for recursive
    /// element-by-element equality on arrays/slices of user types).
    pub eq_overloads: BTreeMap<TypeId, FnId>,
    /// Runtime `typeid` metadata records for `.size`, `.kind`, `.len`, `.inner`, `.parent`, `.names`.
    pub type_meta: Vec<TypeMetaEntry>,
    pub entry_fn: Option<FnId>,
    pub entry_kind: EntryKind,
    /// The libraries the `@link` attributes of each function and global name,
    /// its module section's included; c3c links those of the declarations it
    /// emits.
    pub fn_links: BTreeMap<FnId, Vec<String>>,
    pub global_links: BTreeMap<GlobalId, Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    None,
    /// `fn int main()`
    IntNoArgs,
    /// `fn void main()`
    VoidNoArgs,
    /// `fn int main(String[] args)`
    IntSliceArgs,
    /// `fn void main(String[] args)`
    VoidSliceArgs,
    /// `fn int main(int argc, char** argv)`
    IntCArgs,
    /// `fn void main(int argc, char** argv)`
    VoidCArgs,
}

#[derive(Debug, Clone)]
pub struct TypedGlobal {
    pub id: GlobalId,
    pub name: String,
    pub link_name: String,
    pub section: Option<String>,
    pub ty: TypeId,
    pub is_const: bool,
    pub is_tlocal: bool,
    pub is_extern: bool,
    pub is_exported: bool,
    pub is_external_linkage: bool,
    /// `@nostrip`: kept in its unit's object when nothing references it.
    pub is_nostrip: bool,
    pub is_weak: bool,
    pub is_stdlib: bool,
    /// The name as C3 qualifies it, `module::name`; a static local's is its
    /// identifier.
    pub qualified_name: String,
    /// The index of the source file declaring the global.
    pub source_file: u32,
    pub local: Option<StaticLocal>,
    /// An object the compiler introduces, not one the source declares.
    pub artificial: bool,
    pub init: Option<GlobalInit>,
}

/// A static local's place in its function: the function, the source offset
/// of the declaring statement, and where its scope ends, 0 for the end of
/// the function.
#[derive(Debug, Clone, Copy)]
pub struct StaticLocal {
    pub owner: FnId,
    pub decl: u32,
    pub scope_end: u32,
}

#[derive(Debug, Clone)]
pub enum GlobalInit {
    Bytes(Vec<u8>),
    Zero,
    /// Runtime-initialized global (executed inside a synthetic `@init` constructor).
    RuntimeExpr {
        expr: TypedExpr,
        locals: Vec<LocalInfo>,
    },
    /// String slice global `{ ptr, len }` initialized from static string data.
    StringSlice(Vec<u8>),
    /// Static pointer global initialized to `&target + offset` (relocated in `.data`/`.tdata`).
    GlobalAddr {
        target: GlobalId,
        offset: i64,
    },
    /// Static `any`/interface global initialized to `{ &target, typeid }` (relocated in `.data`/`.tdata`).
    AnyGlobal {
        target: GlobalId,
        typeid: u64,
    },
}

#[derive(Debug, Clone)]
pub struct ExternFnInfo {
    pub id: FnId,
    pub name: String,
    pub link_name: String,
    pub params: Vec<TypeId>,
    pub ret: TypeId,
    pub is_variadic: bool,
    pub is_noreturn: bool,
}

#[derive(Debug, Clone)]
pub struct LocalInfo {
    pub id: LocalId,
    pub name: String,
    pub ty: TypeId,
    pub is_param: bool,
    pub is_runtime_binding: bool,
    /// The result temporary of a call made optional by one of its arguments.
    pub is_lifted_call_result: bool,
    /// Source offset of the statement declaring the local.
    pub decl: u32,
    /// Source offset where the local's scope ends, 0 for the end of the
    /// function.
    pub scope_end: u32,
}

#[derive(Debug, Clone)]
pub struct TypedFn {
    pub id: FnId,
    pub name: String,
    pub link_name: String,
    pub params: Vec<LocalId>,
    pub locals: Vec<LocalInfo>,
    pub ret: TypeId,
    pub is_exported: bool,
    pub is_external_linkage: bool,
    pub is_nostrip: bool,
    pub is_weak: bool,
    pub is_stdlib: bool,
    pub is_noreturn: bool,
    pub is_test: bool,
    pub source_file: u32,
    /// `@init` and `@finalizer`: the priority, None for the default.
    pub init_priority: Option<Option<u32>>,
    pub finalizer_priority: Option<Option<u32>>,
    pub body: Vec<TypedStmt>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct TypedStmt {
    pub kind: TypedStmtKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum TypedStmtKind {
    Nop,
    Block(Vec<TypedStmt>),
    /// Sequence of statements from compile-time control flow (`$if`, `$switch`, `$for`, `$foreach`)
    /// that shares the enclosing runtime block's `defer` scope.
    FlatBlock(Vec<TypedStmt>),
    VarInit {
        local: LocalId,
        init: Option<TypedExpr>,
        zero_init: bool,
    },
    Expr(TypedExpr),
    Return(Option<TypedExpr>),
    If {
        label_id: Option<u32>,
        cond: TypedExpr,
        then_br: Box<TypedStmt>,
        else_br: Option<Box<TypedStmt>>,
    },
    Loop {
        label_id: u32,
        cond: Option<TypedExpr>,
        step: Option<TypedExpr>,
        body: Box<TypedStmt>,
    },
    DoWhile {
        label_id: u32,
        body: Box<TypedStmt>,
        cond: Option<TypedExpr>,
    },
    Switch {
        label_id: u32,
        expr: Option<TypedExpr>,
        cases: Vec<TypedSwitchCase>,
        default_idx: Option<usize>,
    },
    Break(u32),
    BreakCatch(u32),
    Continue(u32),
    Nextcase {
        label_id: u32,
        target_case: Option<usize>,
        target_expr: Option<TypedExpr>,
    },
    Defer {
        kind: DeferKind,
        catch_local: Option<LocalId>,
        body: Box<TypedStmt>,
    },
    Assert {
        cond: TypedExpr,
        msg: Vec<u8>,
    },
    InlineAsm {
        template: Vec<u8>,
        outputs: Vec<(String, TypedExpr)>,
        inputs: Vec<(String, TypedExpr)>,
        clobbers: Vec<String>,
        /// The `asm { }` block form, whose clobbers the compiler infers.
        block: bool,
    },
    Trap,
}

#[derive(Debug, Clone)]
pub struct TypedSwitchCase {
    pub patterns: Vec<TypedCasePattern>,
    pub stmts: Vec<TypedStmt>,
}

#[derive(Debug, Clone)]
pub enum TypedCasePattern {
    Value(TypedExpr),
    Range(TypedExpr, TypedExpr),
}

#[derive(Debug, Clone)]
pub enum Callee {
    Direct(FnId),
    Extern(FnId),
    Indirect(Box<TypedExpr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypedUnaryOp {
    Neg,
    LogNot,
    BitNot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum C3Builtin {
    Trap,
    Memcpy,
    Memset,
    Memmove,
    Abs,
    Min,
    Max,
    Sqrt,
    Floor,
    Ceil,
    Trunc,
    Round,
    Roundeven,
    Rint,
    Fma,
    Copysign,
    Mod,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Exp,
    Exp2,
    Exp10,
    Log,
    Log2,
    Log10,
    Pow,
    Clz,
    Ctz,
    Popcount,
    Bswap,
    Bitreverse,
    Fshl,
    Fshr,
    SatAdd,
    SatSub,
    SatMul,
    SatShl,
    OverflowAdd,
    OverflowSub,
    OverflowMul,
    AtomicLoad,
    AtomicStore,
    AtomicFetchAdd,
    AtomicFetchSub,
    AtomicFetchAnd,
    AtomicFetchOr,
    AtomicFetchXor,
    AtomicFetchXchg,
    AtomicCas,
    AtomicFence,
    FrameAddress,
    Sysclock,
    Syscall,
    GetRoundingMode,
    SetRoundingMode,
    TypeidSize,
    TypeidKind,
    TypeidLen,
    TypeidInner,
    TypeidParent,
    TypeidNames,
    FaultDescription,
}

#[derive(Debug, Clone)]
pub struct TypedExpr {
    pub kind: TypedExprKind,
    pub ty: TypeId,
    pub span: Span,
}

/// A union a member access or initializer passes through: its offset in
/// the object accessed and the direct member taken, `None` for an access
/// into an anonymous struct or union member of the union.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnionPick {
    pub offset: u64,
    pub member: Option<u32>,
}

/// An initializer of a struct or union literal: the place it writes, the
/// unions its designator passes through in order, and the value.
#[derive(Debug, Clone)]
pub struct FieldInit {
    pub offset: u64,
    pub bitfield: Option<BitFieldInfo>,
    pub unions: Box<[UnionPick]>,
    pub value: TypedExpr,
}

impl FieldInit {
    pub fn new(offset: u64, bitfield: Option<BitFieldInfo>, value: TypedExpr) -> Self {
        Self {
            offset,
            bitfield,
            unions: Box::default(),
            value,
        }
    }
}

#[derive(Debug, Clone)]
pub enum TypedExprKind {
    Const(ConstVal),
    StringLit(Vec<u8>),
    CStringLit(Vec<u8>),
    BytesLit(Vec<u8>),
    Local(LocalId),
    Global(GlobalId),
    FnRef(FnId),
    ExternFnRef(FnId),
    Deref(Box<TypedExpr>),
    AddrOf(Box<TypedExpr>),
    /// A member: `member` indexes the flattened fields of the struct or
    /// union `base` names it in, `None` for a member found through an
    /// `inline` one or a part of a built-in aggregate.
    Field {
        base: Box<TypedExpr>,
        offset: u64,
        bitfield: Option<BitFieldInfo>,
        member: Option<u32>,
    },
    Index {
        base: Box<TypedExpr>,
        index: Box<TypedExpr>,
        elem_size: u64,
        bound: Option<u64>,
    },
    SliceMake {
        ptr: Box<TypedExpr>,
        len: Box<TypedExpr>,
    },
    SlicePtr(Box<TypedExpr>),
    SliceLen(Box<TypedExpr>),
    AnyMake {
        ptr: Box<TypedExpr>,
        typeid: Box<TypedExpr>,
    },
    AnyPtr(Box<TypedExpr>),
    AnyTypeid(Box<TypedExpr>),
    Unary {
        op: TypedUnaryOp,
        expr: Box<TypedExpr>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<TypedExpr>,
        rhs: Box<TypedExpr>,
    },
    Cast {
        expr: Box<TypedExpr>,
        from: TypeId,
        to: TypeId,
    },
    Bitcast(Box<TypedExpr>),
    Assign {
        lhs: Box<TypedExpr>,
        rhs: Box<TypedExpr>,
    },
    IncDec {
        target: Box<TypedExpr>,
        delta: i64,
        is_post: bool,
    },
    Ternary {
        cond: Box<TypedExpr>,
        then_expr: Box<TypedExpr>,
        else_expr: Box<TypedExpr>,
    },
    Call {
        callee: Callee,
        args: Vec<TypedExpr>,
    },
    InterfaceCall {
        receiver: Box<TypedExpr>,
        args: Vec<TypedExpr>,
        param_tys: Vec<TypeId>,
        method_hash: u64,
        targets: Vec<(u64, FnId, u64)>,
        is_optional: bool,
        on_miss: Option<Box<TypedStmt>>,
    },
    StructLit {
        fields: Vec<FieldInit>,
    },
    ArrayLit(Vec<TypedExpr>),
    VectorSplat(Box<TypedExpr>),
    VectorSwizzle {
        base: Box<TypedExpr>,
        lanes: Vec<u8>,
    },
    VectorSwizzleAssign {
        base: Box<TypedExpr>,
        lanes: Vec<u8>,
        rhs: Box<TypedExpr>,
    },
    /// Wrap non-fault value `T` into `T?`.
    OptionalOk(Box<TypedExpr>),
    /// Wrap fault tag (`TypeId::FAULT`) into `T?`.
    OptionalErr(Box<TypedExpr>),
    /// Extract value payload from `T?` (assumes fault == 0).
    OptionalVal(Box<TypedExpr>),
    /// Extract fault tag from `T?` (0 if ok).
    OptionalFault(Box<TypedExpr>),
    /// `expr!`: evaluate `T?`; if fault != 0, run defers and return fault from current fn.
    Rethrow(Box<TypedExpr>),
    /// `expr!!`: evaluate `T?`; if fault != 0, trap; else yield value.
    ForceUnwrap(Box<TypedExpr>),
    /// `lhs ?? rhs`: if `lhs` has fault == 0 yield `lhs.val`, else evaluate `rhs`.
    OptionalOr {
        lhs: Box<TypedExpr>,
        rhs: Box<TypedExpr>,
    },
    /// `if (try local = expr)`
    TryBind {
        local: LocalId,
        expr: Box<TypedExpr>,
    },
    /// `if (catch local = expr)`
    CatchBind {
        local: Option<LocalId>,
        expr: Box<TypedExpr>,
    },
    /// Enum associated-value lookup table: `e.field`.
    EnumAssoc {
        enum_ty: TypeId,
        expr: Box<TypedExpr>,
        assoc_idx: usize,
    },
    Builtin {
        kind: C3Builtin,
        args: Vec<TypedExpr>,
    },
    BlockExpr {
        stmts: Vec<TypedStmt>,
        value: Option<Box<TypedExpr>>,
    },
}

impl TypedExprKind {
    /// Description for folding and lowering diagnostics.
    pub(crate) fn description(&self) -> &'static str {
        use TypedExprKind as K;
        match self {
            K::Local(..) => "a run-time variable",
            K::Global(..) => "a global variable",
            K::FnRef(..) | K::ExternFnRef(..) => "a function",
            K::Deref(..) => "a dereference",
            K::AddrOf(..) => "an address",
            K::Field { .. } => "a member",
            K::Index { .. } | K::VectorSwizzle { .. } => "an element",
            K::SliceMake { .. } | K::SlicePtr(..) | K::SliceLen(..) => "a slice",
            K::AnyMake { .. } | K::AnyPtr(..) | K::AnyTypeid(..) => "an `any` value",
            K::Bitcast(..) => "a bitcast",
            K::Assign { .. } | K::IncDec { .. } | K::VectorSwizzleAssign { .. } => "an assignment",
            K::Call { .. } | K::InterfaceCall { .. } => "a function call",
            K::Builtin { .. } => "a builtin call",
            K::StructLit { .. } => "a struct literal",
            K::ArrayLit(..) => "an array literal",
            K::VectorSplat(..) => "a vector splat",
            K::CStringLit(..) => "a C string literal",
            K::OptionalOk(..)
            | K::OptionalErr(..)
            | K::OptionalVal(..)
            | K::OptionalFault(..)
            | K::Rethrow(..)
            | K::ForceUnwrap(..)
            | K::OptionalOr { .. }
            | K::TryBind { .. }
            | K::CatchBind { .. } => "an optional",
            K::BlockExpr { .. } => "a macro body",
            _ => "an operation",
        }
    }
}

impl TypedExpr {
    /// Move a substituted expression into the using function's source file.
    /// An expansion can contain nested blocks even in an index, initializer
    /// or call argument. All their statements become debug line rows.
    pub(crate) fn set_use_span(&mut self, at: Span) {
        use TypedExprKind as E;
        self.span = at;
        match &mut self.kind {
            E::Const(_)
            | E::StringLit(_)
            | E::CStringLit(_)
            | E::BytesLit(_)
            | E::Local(_)
            | E::Global(_)
            | E::FnRef(_)
            | E::ExternFnRef(_) => {}
            E::Deref(e)
            | E::AddrOf(e)
            | E::Field { base: e, .. }
            | E::SlicePtr(e)
            | E::SliceLen(e)
            | E::AnyPtr(e)
            | E::AnyTypeid(e)
            | E::Unary { expr: e, .. }
            | E::Cast { expr: e, .. }
            | E::Bitcast(e)
            | E::IncDec { target: e, .. }
            | E::VectorSplat(e)
            | E::VectorSwizzle { base: e, .. }
            | E::OptionalOk(e)
            | E::OptionalErr(e)
            | E::OptionalVal(e)
            | E::OptionalFault(e)
            | E::Rethrow(e)
            | E::ForceUnwrap(e)
            | E::TryBind { expr: e, .. }
            | E::CatchBind { expr: e, .. }
            | E::EnumAssoc { expr: e, .. } => e.set_use_span(at),
            E::Index {
                base: lhs,
                index: rhs,
                ..
            }
            | E::SliceMake { ptr: lhs, len: rhs }
            | E::AnyMake {
                ptr: lhs,
                typeid: rhs,
            }
            | E::Assign { lhs, rhs }
            | E::OptionalOr { lhs, rhs }
            | E::VectorSwizzleAssign { base: lhs, rhs, .. }
            | E::Binary { lhs, rhs, .. } => {
                lhs.set_use_span(at);
                rhs.set_use_span(at);
            }
            E::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                cond.set_use_span(at);
                then_expr.set_use_span(at);
                else_expr.set_use_span(at);
            }
            E::Call { callee, args } => {
                if let Callee::Indirect(e) = callee {
                    e.set_use_span(at);
                }
                for e in args {
                    e.set_use_span(at);
                }
            }
            E::InterfaceCall {
                receiver,
                args,
                on_miss,
                ..
            } => {
                receiver.set_use_span(at);
                for e in args {
                    e.set_use_span(at);
                }
                if let Some(s) = on_miss {
                    s.set_use_span(at);
                }
            }
            E::StructLit { fields } => {
                for field in fields {
                    field.value.set_use_span(at);
                }
            }
            E::ArrayLit(items) | E::Builtin { args: items, .. } => {
                for e in items {
                    e.set_use_span(at);
                }
            }
            E::BlockExpr { stmts, value } => {
                for s in stmts {
                    s.set_use_span(at);
                }
                if let Some(e) = value {
                    e.set_use_span(at);
                }
            }
        }
    }
}

impl TypedStmt {
    fn set_use_span(&mut self, at: Span) {
        use TypedStmtKind as S;
        self.span = at;
        match &mut self.kind {
            S::Nop | S::Trap | S::Break(_) | S::BreakCatch(_) | S::Continue(_) => {}
            S::Block(stmts) | S::FlatBlock(stmts) => {
                for s in stmts {
                    s.set_use_span(at);
                }
            }
            S::VarInit { init: e, .. } | S::Return(e) | S::Nextcase { target_expr: e, .. } => {
                if let Some(e) = e {
                    e.set_use_span(at);
                }
            }
            S::Expr(e) | S::Assert { cond: e, .. } => e.set_use_span(at),
            S::If {
                cond,
                then_br,
                else_br,
                ..
            } => {
                cond.set_use_span(at);
                then_br.set_use_span(at);
                if let Some(s) = else_br {
                    s.set_use_span(at);
                }
            }
            S::Loop {
                cond, step, body, ..
            } => {
                if let Some(e) = cond {
                    e.set_use_span(at);
                }
                if let Some(e) = step {
                    e.set_use_span(at);
                }
                body.set_use_span(at);
            }
            S::DoWhile { body, cond, .. } => {
                body.set_use_span(at);
                if let Some(e) = cond {
                    e.set_use_span(at);
                }
            }
            S::Switch { expr, cases, .. } => {
                if let Some(e) = expr {
                    e.set_use_span(at);
                }
                for case in cases {
                    for pattern in &mut case.patterns {
                        match pattern {
                            TypedCasePattern::Value(e) => e.set_use_span(at),
                            TypedCasePattern::Range(low, high) => {
                                low.set_use_span(at);
                                high.set_use_span(at);
                            }
                        }
                    }
                    for s in &mut case.stmts {
                        s.set_use_span(at);
                    }
                }
            }
            S::Defer { body, .. } => body.set_use_span(at),
            S::InlineAsm {
                inputs, outputs, ..
            } => {
                for (_, e) in inputs.iter_mut().chain(outputs) {
                    e.set_use_span(at);
                }
            }
        }
    }
}
