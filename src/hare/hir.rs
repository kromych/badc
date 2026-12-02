use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::{AllocKind, BinOp, CastKind, ForKind, FuncFlags, Ident, UnOp};
use super::error::Loc;
use super::types::{TypeId, TypeStore};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SymId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScopeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixedAbort {
    Oob = 0,
    TypeAssertion = 1,
    Unreachable = 2,
    CapTooSmall = 3,
    AnonAssertionFailed = 4,
    PropagateError = 5,
}

#[derive(Debug, Clone)]
pub enum ConstVal {
    Bool(bool),
    Int(i128),
    Uint(u64),
    Float(f64),
    Rune(u32),
    Str(Vec<u8>),
    Null,
    Void,
    Done,
    Nomem,
    Undefined,
    Array(Vec<ConstVal>),
    Slice {
        base: SliceBase,
        start: u64,
        len: u64,
        cap: u64,
    },
    Struct(Vec<(u64, TypeId, ConstVal)>),
    Tuple(Vec<(u64, TypeId, ConstVal)>),
    Tagged {
        tag: TypeId,
        val: Box<ConstVal>,
    },
    /// Address of a global object or function plus byte offset.
    Addr {
        sym: SymId,
        offset: i64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum SliceBase {
    Inline(Vec<ConstVal>),
    Global { sym: SymId, offset: u64 },
}

impl PartialEq for ConstVal {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Uint(a), Self::Uint(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => {
                (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
            }
            (Self::Rune(a), Self::Rune(b)) => a == b,
            (Self::Str(a), Self::Str(b)) => a == b,
            (Self::Null, Self::Null)
            | (Self::Void, Self::Void)
            | (Self::Done, Self::Done)
            | (Self::Nomem, Self::Nomem)
            | (Self::Undefined, Self::Undefined) => true,
            (Self::Array(a), Self::Array(b)) => a == b,
            (
                Self::Slice {
                    base: b1,
                    start: s1,
                    len: l1,
                    cap: c1,
                },
                Self::Slice {
                    base: b2,
                    start: s2,
                    len: l2,
                    cap: c2,
                },
            ) => b1 == b2 && s1 == s2 && l1 == l2 && c1 == c2,
            (Self::Struct(a), Self::Struct(b)) | (Self::Tuple(a), Self::Tuple(b)) => a == b,
            (Self::Tagged { tag: t1, val: v1 }, Self::Tagged { tag: t2, val: v2 }) => {
                t1 == t2 && v1 == v2
            }
            (
                Self::Addr {
                    sym: s1,
                    offset: o1,
                },
                Self::Addr {
                    sym: s2,
                    offset: o2,
                },
            ) => s1 == s2 && o1 == o2,
            _ => false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum SymKind {
    Global {
        ty: TypeId,
        is_const: bool,
        threadlocal: bool,
        defined_here: bool,
        init: Option<ConstVal>,
    },
    Const {
        ty: TypeId,
        val: ConstVal,
    },
    Func {
        ty: TypeId,
        flags: FuncFlags,
        defined_here: bool,
    },
    Type(TypeId),
}

#[derive(Debug, Clone)]
pub struct Symbol {
    pub id: SymId,
    pub ident: Ident,
    pub link_name: String,
    pub exported: bool,
    pub imported: bool,
    pub kind: SymKind,
}

#[derive(Debug, Clone)]
pub struct LocalVar {
    pub id: LocalId,
    pub name: String,
    pub ty: TypeId,
    pub is_const: bool,
    pub is_param: bool,
}

#[derive(Debug, Clone)]
pub struct HirExpr {
    pub loc: Loc,
    pub ty: TypeId,
    pub kind: HirExprKind,
}

#[derive(Debug, Clone)]
pub enum HirExprKind {
    Const(ConstVal),
    GlobalRef(SymId),
    FuncRef(SymId),
    LocalRef(LocalId),

    Field {
        obj: Box<HirExpr>,
        offset: u64,
        /// True when `obj` is a pointer that auto-dereferences.
        auto_deref: bool,
    },
    TupleIndex {
        obj: Box<HirExpr>,
        offset: u64,
        auto_deref: bool,
    },
    Index {
        obj: Box<HirExpr>,
        index: Box<HirExpr>,
        bounds_checked: bool,
    },
    Slice {
        obj: Box<HirExpr>,
        start: Option<Box<HirExpr>>,
        end: Option<Box<HirExpr>>,
        bounds_checked: bool,
    },

    Unary {
        op: UnOp,
        operand: Box<HirExpr>,
    },
    Binary {
        op: BinOp,
        lhs: Box<HirExpr>,
        rhs: Box<HirExpr>,
    },
    Cast {
        kind: CastKind,
        value: Box<HirExpr>,
        target: TypeId,
    },
    Assign {
        op: Option<BinOp>,
        target: Option<Box<HirExpr>>,
        value: Box<HirExpr>,
    },
    Call {
        callee: Box<HirExpr>,
        args: Vec<HirExpr>,
    },

    ArrayLit {
        elems: Vec<HirExpr>,
        expand: bool,
    },
    TupleLit(Vec<(u64, HirExpr)>),
    StructLit {
        fields: Vec<(u64, HirExpr)>,
        autofill_zero: bool,
    },

    Compound {
        scope: ScopeId,
        stmts: Vec<HirExpr>,
    },
    Binding(Vec<HirBinding>),
    If {
        cond: Box<HirExpr>,
        then_br: Box<HirExpr>,
        else_br: Option<Box<HirExpr>>,
    },
    IfLet {
        local: Option<LocalId>,
        expected_ty: TypeId,
        init: Box<HirExpr>,
        then_br: Box<HirExpr>,
        else_br: Option<Box<HirExpr>>,
    },
    For {
        scope: ScopeId,
        kind: ForKind,
        bindings: Option<Box<HirExpr>>,
        cond: Option<Box<HirExpr>>,
        afterthought: Option<Box<HirExpr>>,
        body: Box<HirExpr>,
        else_br: Option<Box<HirExpr>>,
        /// For `EachValue`/`EachPointer`/`EachIterator`: the element binding(s).
        iter_target: Option<HirIterTarget>,
    },
    Switch {
        scope: ScopeId,
        value: Box<HirExpr>,
        cases: Vec<HirSwitchCase>,
    },
    Match {
        scope: ScopeId,
        value: Box<HirExpr>,
        cases: Vec<HirMatchCase>,
    },
    Break {
        target: ScopeId,
        value: Option<Box<HirExpr>>,
    },
    Continue {
        target: ScopeId,
    },
    Yield {
        target: ScopeId,
        value: Option<Box<HirExpr>>,
    },
    Return {
        value: Option<Box<HirExpr>>,
    },
    Defer {
        scope: ScopeId,
        expr: Box<HirExpr>,
    },

    Assert {
        cond: Option<Box<HirExpr>>,
        message: Option<Box<HirExpr>>,
        fixed: FixedAbort,
    },
    Alloc {
        kind: AllocKind,
        init: Box<HirExpr>,
        cap: Option<Box<HirExpr>>,
        /// For `alloc([v...], len)` where `kind == Cap` and `init` is expandable.
        expand_len: bool,
    },
    Free(Box<HirExpr>),
    Append {
        object: Box<HirExpr>,
        value: Box<HirExpr>,
        length: Option<Box<HirExpr>>,
        is_static: bool,
        is_multi: bool,
    },
    Insert {
        object: Box<HirExpr>,
        index: Box<HirExpr>,
        value: Box<HirExpr>,
        length: Option<Box<HirExpr>>,
        is_static: bool,
        is_multi: bool,
    },
    Delete {
        expr: Box<HirExpr>,
        is_static: bool,
    },
    Len(Box<HirExpr>),
    VaStart,
    VaArg {
        ap: Box<HirExpr>,
    },
    VaEnd(Box<HirExpr>),
}

#[derive(Debug, Clone)]
pub enum HirBindDest {
    Discard,
    Local(LocalId),
    Tuple(Vec<(u64, Option<LocalId>)>),
}

#[derive(Debug, Clone)]
pub struct HirBinding {
    pub dest: HirBindDest,
    pub init: HirExpr,
}

#[derive(Debug, Clone)]
pub struct HirIterTarget {
    pub dest: HirBindDest,
    pub source: Box<HirExpr>,
}

#[derive(Debug, Clone)]
pub struct HirSwitchCase {
    pub options: Vec<ConstVal>,
    pub body: HirExpr,
}

#[derive(Debug, Clone)]
pub struct HirMatchCase {
    pub local: Option<LocalId>,
    /// `None` for default case.
    pub ty: Option<TypeId>,
    pub body: HirExpr,
}

#[derive(Debug, Clone)]
pub struct HirFunc {
    pub sym: SymId,
    pub ty: TypeId,
    pub flags: FuncFlags,
    pub params: Vec<LocalId>,
    pub locals: Vec<LocalVar>,
    pub body: HirExpr,
    pub root_scope: ScopeId,
}

pub struct HirUnit {
    pub ns: Vec<String>,
    pub emit_native_init_funcs: bool,
    /// Display / `-M`-stripped source file paths (used for diagnostics and `rt.abort` strings).
    pub source_files: Vec<String>,
    /// Unstripped original source file paths (used for DWARF debug info and source excerpts).
    pub full_source_files: Vec<String>,
    pub types: TypeStore,
    pub symbols: Vec<Symbol>,
    pub funcs: Vec<HirFunc>,
    pub main_sym: Option<SymId>,
    pub imports: Vec<Ident>,
}
