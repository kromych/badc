use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::{AllocKind, BinOp, CastKind, ForKind, FuncFlags, Ident, PrimType, UnOp};
use super::error::Loc;
use super::types::{TagConv, TagPath, TyKind, TypeId, TypeStore};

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

impl FixedAbort {
    /// Every reason, in the order of its runtime index.
    pub const ALL: [FixedAbort; 6] = [
        FixedAbort::Oob,
        FixedAbort::TypeAssertion,
        FixedAbort::Unreachable,
        FixedAbort::CapTooSmall,
        FixedAbort::AnonAssertionFailed,
        FixedAbort::PropagateError,
    ];

    /// The message the runtime prints for this reason.
    pub fn message(self) -> &'static str {
        match self {
            FixedAbort::Oob => "slice or array access out of bounds",
            FixedAbort::TypeAssertion => "type assertion failed",
            FixedAbort::Unreachable => "execution reached unreachable code (compiler bug)",
            FixedAbort::CapTooSmall => "slice allocation capacity smaller than initializer",
            FixedAbort::AnonAssertionFailed => "assertion failed",
            FixedAbort::PropagateError => "error occurred",
        }
    }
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
    Array(ConstArray),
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

/// A constant array of `len` elements: `elems`, then the last of them
/// repeated, as `[a, b...]` writes one. An expansion or a default of a
/// large array stores one element rather than all of them.
impl ConstVal {
    /// The little-endian representation of a scalar constant of type `ty`
    /// and its size, or None when `ty` is no scalar of this constant's kind.
    pub fn scalar_bytes(&self, ts: &TypeStore, ty: TypeId) -> Option<([u8; 8], usize)> {
        let d = ts.enum_storage(ty);
        let size = usize::try_from(ts.size_of(d))
            .ok()
            .filter(|s| (1..=8).contains(s))?;
        let int_like = ts.is_integer(d) || d == TypeId::RUNE;
        let ptr_like = matches!(ts.get(d).kind, TyKind::Pointer { .. }) || d == TypeId::UINTPTR;
        let bits = match (&ts.get(d).kind, self) {
            (TyKind::Prim(PrimType::Bool), ConstVal::Bool(b)) => u64::from(*b),
            (_, ConstVal::Int(n)) if int_like => *n as u64,
            (_, ConstVal::Uint(n)) if int_like || ptr_like => *n,
            (_, ConstVal::Rune(r)) if int_like => u64::from(*r),
            (TyKind::Prim(PrimType::F32), ConstVal::Float(f)) => u64::from((*f as f32).to_bits()),
            (TyKind::Prim(PrimType::F64), ConstVal::Float(f)) => f.to_bits(),
            (_, ConstVal::Null) if ptr_like => 0,
            _ => return None,
        };
        Some((bits.to_le_bytes(), size))
    }

    /// The scalar constant of type `ty` whose representation is `bytes`.
    pub fn from_scalar_bytes(ts: &TypeStore, ty: TypeId, bytes: &[u8]) -> Option<ConstVal> {
        let d = ts.enum_storage(ty);
        let size = bytes.len();
        if ts.size_of(d) != size as u64 || !(1..=8).contains(&size) {
            return None;
        }
        let mut buf = [0u8; 8];
        buf[..size].copy_from_slice(bytes);
        let bits = u64::from_le_bytes(buf);
        Some(match ts.get(d).kind {
            TyKind::Prim(PrimType::Bool) => ConstVal::Bool(bits != 0),
            TyKind::Prim(PrimType::F32) => ConstVal::Float(f64::from(f32::from_bits(bits as u32))),
            TyKind::Prim(PrimType::F64) => ConstVal::Float(f64::from_bits(bits)),
            TyKind::Prim(PrimType::Rune) => ConstVal::Rune(bits as u32),
            TyKind::Pointer { .. } if bits == 0 => ConstVal::Null,
            TyKind::Pointer { .. } => ConstVal::Uint(bits),
            _ if ts.is_signed(d) => {
                let shift = 64 - 8 * size as u32;
                ConstVal::Int(i128::from(((bits << shift) as i64) >> shift))
            }
            _ if ts.is_integer(d) => ConstVal::Uint(bits),
            _ => return None,
        })
    }
}

#[derive(Debug, Clone)]
pub struct ConstArray {
    pub elems: Vec<ConstVal>,
    pub len: u64,
}

impl ConstArray {
    /// The array of exactly `elems`.
    pub fn new(elems: Vec<ConstVal>) -> Self {
        let len = elems.len() as u64;
        Self { elems, len }
    }

    /// `elems` with the last repeated up to `len` elements.
    pub fn filled(elems: Vec<ConstVal>, len: u64) -> Self {
        let len = if elems.is_empty() {
            0
        } else {
            len.max(elems.len() as u64)
        };
        Self { elems, len }
    }

    /// Element `i`, if the array has one.
    pub fn get(&self, i: u64) -> Option<&ConstVal> {
        if i >= self.len {
            return None;
        }
        usize::try_from(i)
            .ok()
            .and_then(|i| self.elems.get(i))
            .or(self.elems.last())
    }

    /// Every element in order, the repeated ones included.
    pub fn iter(&self) -> impl Iterator<Item = &ConstVal> {
        (0..self.len).filter_map(|i| self.get(i))
    }

    /// The elements as a vector of all of them.
    pub fn into_vec(self) -> Vec<ConstVal> {
        let mut elems = self.elems;
        if let Some(last) = elems.last().cloned() {
            elems.resize(self.len as usize, last);
        }
        elems
    }
}

impl PartialEq for ConstArray {
    fn eq(&self, other: &Self) -> bool {
        // Past both stored prefixes each side repeats the element at the
        // longer prefix's end, which the loop has compared.
        let stored = self.elems.len().max(other.elems.len()) as u64;
        self.len == other.len && (0..stored.min(self.len)).all(|i| self.get(i) == other.get(i))
    }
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
        /// The function declaring a static local.
        owner_fn: Option<SymId>,
        /// The source declaration and scope, absent for artificial objects.
        scope: Option<LocalScope>,
        /// An object the compiler introduces, not one the source declares.
        artificial: bool,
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
    /// Where the binding is in scope; `None` for one the compiler
    /// introduces.
    pub scope: Option<LocalScope>,
}

/// The lines of a binding's scope in source file `file`: from its
/// declaration to the end of the block declaring it, 0 for the end of the
/// function.
#[derive(Debug, Clone, Copy)]
pub struct LocalScope {
    pub file: usize,
    pub decl_line: u32,
    pub end_line: u32,
}

#[derive(Debug, Clone)]
pub struct HirExpr {
    pub loc: Loc,
    pub ty: TypeId,
    pub kind: HirExprKind,
}

impl HirExpr {
    /// Whether the object this expression designates may be misaligned for its type.
    pub fn is_packed(&self) -> bool {
        match self.kind {
            HirExprKind::Field { packed, .. }
            | HirExprKind::TupleIndex { packed, .. }
            | HirExprKind::Index { packed, .. } => packed,
            _ => false,
        }
    }

    /// Whether evaluating the expression cannot modify an object: names,
    /// constants, and the reads, operators, casts, and literals built from them,
    /// a literal writing only the new object it makes. A bounds check, division,
    /// or type assertion among them that fails aborts and does not return. Any
    /// other form, including one added later, counts as one that may.
    pub fn cannot_modify(&self) -> bool {
        use HirExprKind as K;
        match &self.kind {
            K::Const(_) | K::GlobalRef(_) | K::FuncRef(_) | K::LocalRef(_) => true,
            K::Field { obj: e, .. }
            | K::TupleIndex { obj: e, .. }
            | K::Unary { operand: e, .. }
            | K::Cast { value: e, .. }
            | K::Len(e) => e.cannot_modify(),
            K::Index { obj, index, .. } => obj.cannot_modify() && index.cannot_modify(),
            K::Slice {
                obj, start, end, ..
            } => {
                obj.cannot_modify()
                    && start.as_ref().is_none_or(|e| e.cannot_modify())
                    && end.as_ref().is_none_or(|e| e.cannot_modify())
            }
            K::Binary { lhs, rhs, .. } => lhs.cannot_modify() && rhs.cannot_modify(),
            K::ArrayLit { elems, .. } => elems.iter().all(HirExpr::cannot_modify),
            K::TupleLit(members)
            | K::StructLit {
                fields: members, ..
            } => members.iter().all(|(_, e)| e.cannot_modify()),
            _ => false,
        }
    }

    /// Whether the value is a new object no other expression designates.
    pub fn is_new_object(&self) -> bool {
        use HirExprKind as K;
        matches!(
            self.kind,
            K::Const(_)
                | K::Call { .. }
                | K::ArrayLit { .. }
                | K::TupleLit(_)
                | K::StructLit { .. }
        )
    }

    /// Calls `f` on each expression `self` holds directly.
    pub(crate) fn for_each_child_mut(&mut self, f: &mut dyn FnMut(&mut HirExpr)) {
        fn opt(e: &mut Option<Box<HirExpr>>, f: &mut dyn FnMut(&mut HirExpr)) {
            if let Some(e) = e {
                f(e);
            }
        }
        use HirExprKind as K;
        match &mut self.kind {
            K::Const(_)
            | K::GlobalRef(_)
            | K::FuncRef(_)
            | K::LocalRef(_)
            | K::Continue { .. }
            | K::VaStart => {}
            K::Field { obj: e, .. }
            | K::TupleIndex { obj: e, .. }
            | K::Unary { operand: e, .. }
            | K::Cast { value: e, .. }
            | K::Defer(e)
            | K::Free(e)
            | K::Len(e)
            | K::VaEnd(e)
            | K::VaArg { ap: e }
            | K::Delete { expr: e, .. } => f(e),
            K::Index { obj, index, .. } => {
                f(obj);
                f(index);
            }
            K::Slice {
                obj, start, end, ..
            } => {
                f(obj);
                opt(start, f);
                opt(end, f);
            }
            K::Binary { lhs, rhs, .. } => {
                f(lhs);
                f(rhs);
            }
            K::Assign { target, value, .. } => {
                opt(target, f);
                f(value);
            }
            K::Call { callee, args } => {
                f(callee);
                args.iter_mut().for_each(f);
            }
            K::ArrayLit { elems: es, .. } | K::Compound { stmts: es, .. } => {
                es.iter_mut().for_each(f);
            }
            K::TupleLit(fields) | K::StructLit { fields, .. } => {
                fields.iter_mut().for_each(|(_, e)| f(e));
            }
            K::Binding(bindings) => bindings.iter_mut().for_each(|b| f(&mut b.init)),
            K::If {
                cond: c,
                then_br,
                else_br,
            }
            | K::IfLet {
                init: c,
                then_br,
                else_br,
                ..
            } => {
                f(c);
                f(then_br);
                opt(else_br, f);
            }
            K::For {
                bindings,
                cond,
                afterthought,
                body,
                else_br,
                iter_target,
                ..
            } => {
                opt(bindings, f);
                if let Some(t) = iter_target {
                    f(&mut t.source);
                    opt(&mut t.bind, f);
                }
                opt(cond, f);
                opt(afterthought, f);
                f(body);
                opt(else_br, f);
            }
            K::Switch { value, cases, .. } => {
                f(value);
                cases.iter_mut().for_each(|c| f(&mut c.body));
            }
            K::Match { value, cases, .. } => {
                f(value);
                cases.iter_mut().for_each(|c| f(&mut c.body));
            }
            K::Break { value, .. } | K::Yield { value, .. } | K::Return { value } => opt(value, f),
            K::Assert { cond, message, .. } => {
                opt(cond, f);
                opt(message, f);
            }
            K::Alloc { init, cap, .. } => {
                f(init);
                opt(cap, f);
            }
            K::Append {
                object,
                value,
                length,
                ..
            } => {
                f(object);
                f(value);
                opt(length, f);
            }
            K::Insert {
                object,
                index,
                value,
                length,
                ..
            } => {
                f(object);
                f(index);
                f(value);
                opt(length, f);
            }
        }
    }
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
        /// True when the member may be misaligned for its type.
        packed: bool,
    },
    TupleIndex {
        obj: Box<HirExpr>,
        offset: u64,
        auto_deref: bool,
        packed: bool,
    },
    Index {
        obj: Box<HirExpr>,
        index: Box<HirExpr>,
        bounds_checked: bool,
        packed: bool,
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
        /// What a type test or assertion reaches in a tagged union (`TypeStore::test_path`).
        tag: Option<TagPath>,
        /// How a cast converts into, out of, or between tagged unions.
        conv: Option<TagConv>,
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
        tag: Option<TagPath>,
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
    Defer(Box<HirExpr>),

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
    pub elem_ty: TypeId,
    pub source: Box<HirExpr>,
    /// The pattern's binding from `dest`, converted to a declared type not the element's.
    pub bind: Option<Box<HirExpr>>,
    /// For an iterator, the paths to its `done` member and to its element.
    pub done_tag: Option<TagPath>,
    pub elem_tag: Option<TagPath>,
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
    pub tag: Option<TagPath>,
    pub body: HirExpr,
}

#[derive(Debug, Clone)]
pub struct HirFunc {
    pub sym: SymId,
    pub params: Vec<LocalId>,
    pub locals: Vec<LocalVar>,
    pub body: HirExpr,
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
    /// The cataloged diagnostics the checker reported, at the levels the options resolved.
    pub warnings: Vec<crate::diag::Diagnostic>,
}
