//! Compile-time expression, statement, and function evaluator for Zig.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::zig::ast::*;
use crate::zig::hir::GlobalId;
use crate::zig::span::Span;
use crate::zig::types::*;

use super::comptime_val::*;
use super::layout::LayoutReason;
use super::{CallSite, ComptimeExit, DeclBinding, EvalSite, ResultLoc, Sema};
use crate::badc_codegen::bigint::BigInt;

mod calls;
mod control;
mod operators;
mod place;
mod referent;
mod sequence;

pub(super) use referent::HeldOperand;
use referent::{Referent, passes_ref};

/// Zig's note for a value of a type expression that is not comptime-known.
const TYPES: &str = "types must be comptime-known";

/// A comptime place: its slot, the path to it there, its type and the
/// qualifiers of a pointer to it.
type SlotPlace = (u32, Vec<ComptimePathStep>, TypeId, PlaceAttrs);

fn in_bounds(idx: usize, len: u64, sentinel: Option<Sentinel>) -> bool {
    let idx = idx as u64;
    idx < len || (idx == len && sentinel.is_some())
}

/// Where a loop's `break` operands go: a loop that is a statement has no result.
fn loop_result(is_statement: bool, rl: &ResultLoc) -> ResultLoc {
    match is_statement {
        true => ResultLoc::None,
        false => rl.clone(),
    }
}

/// The allocation a comptime pointer points into.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ComptimeAlloc {
    Slot(u32),
    Global(GlobalId),
    Bytes(Shared<u8>),
    /// A pointer given by its address, as `@ptrFromInt` gives one.
    Address,
}

/// The end of a slicing: the sequence's length, or an explicit end, which
/// may not be comptime-known.
#[derive(Clone, Copy)]
pub(super) enum SliceEnd {
    Len,
    Explicit(Option<usize>),
}

/// Control-flow transfer during comptime execution.
#[derive(Debug, Clone)]
pub enum EvalFlow {
    Value(TypedComptime),
    Return(TypedComptime),
    Break {
        label: Option<String>,
        value: TypedComptime,
    },
    Continue {
        label: Option<String>,
        value: Option<TypedComptime>,
    },
    Err,
}

/// The sentinel of `a ++ b`: the one either operand has, none when they differ.
pub(crate) fn cat_sentinel(lhs: Option<Sentinel>, rhs: Option<Sentinel>) -> Option<Sentinel> {
    match (lhs, rhs) {
        (Some(l), Some(r)) => (l == r).then_some(l),
        (l, r) => l.or(r),
    }
}

/// The flow out of a loop labeled `label`: a `break` to it from the loop's
/// `else` branch gives the loop's value.
fn loop_flow(flow: EvalFlow, label: Option<&str>) -> EvalFlow {
    match flow {
        EvalFlow::Break {
            label: Some(l),
            value,
        } if label == Some(l.as_str()) => EvalFlow::Value(value),
        other => other,
    }
}

/// Comptime local variable binding (either immutable value or mutable heap slot).
#[derive(Debug, Clone)]
pub(crate) enum LocalSlot {
    Const(TypedComptime),
    Var { slot: u32, ty: TypeId },
}

/// The bindings a comptime evaluation starts from; a comptime variable is
/// its slot, which the evaluation reads and writes in place.
pub(crate) type EvalEnv = BTreeMap<String, LocalSlot>;

/// `values` as an environment of constants.
pub(crate) fn const_env(values: &BTreeMap<String, TypedComptime>) -> EvalEnv {
    (values.iter())
        .map(|(k, v)| (k.clone(), LocalSlot::Const(v.clone())))
        .collect()
}

#[derive(Debug, Clone)]
pub(crate) enum DeferItem {
    Defer(ExprId),
    ErrDefer {
        capture: Option<String>,
        body: ExprId,
    },
}

/// How an expression is being evaluated. An operand of `@TypeOf` may
/// supply a type without a value, independently of `@inComptime()`.
#[derive(Clone, Copy)]
pub(super) struct EvalMode {
    pub(super) folding_runtime: bool,
    pub(super) type_only: bool,
}

impl EvalMode {
    pub(super) const COMPTIME: Self = Self {
        folding_runtime: false,
        type_only: false,
    };
    pub(super) const FOLD: Self = Self {
        folding_runtime: true,
        type_only: false,
    };
}

/// The innermost expression at which evaluation stopped, when one is known.
/// Each failed evaluation returns its own location to the diagnostic site.
pub(super) type EvalStop = Option<(FileId, Span)>;

pub(crate) struct EvalFrame {
    pub(super) stop: EvalStop,
    pub(super) mode: EvalMode,
    locals: Vec<BTreeMap<String, LocalSlot>>,
    cleanups: Vec<Vec<DeferItem>>,
    ret_ty: Option<TypeId>,
    /// A `return`, `break` or `continue` reached inside a builtin's argument.
    arg_flow: Option<EvalFlow>,
    /// The name of a container the call returns: `Fn(args)`.
    type_name: Option<String>,
    /// The blocks, `switch`es, and loops of an `@TypeOf` operand that are
    /// being typed, the innermost last.
    exits: Vec<TypedExit>,
}

/// A value that a branch of an `@TypeOf` operand gives, and where it does.
type TypedResult = (TypedComptime, Option<Span>);

/// What `break`s leave in an `@TypeOf` operand, and the values they give it.
pub(super) struct TypedExit {
    pub(super) label: Option<String>,
    pub(super) is_loop: bool,
    pub(super) results: Vec<TypedResult>,
}

impl EvalFrame {
    pub(crate) fn new(initial: &EvalEnv) -> Self {
        Self::from_slots(initial.clone())
    }

    fn from_slots(root: BTreeMap<String, LocalSlot>) -> Self {
        Self {
            mode: EvalMode::COMPTIME,
            stop: None,
            locals: vec![root],
            cleanups: vec![Vec::new()],
            ret_ty: None,
            arg_flow: None,
            type_name: None,
            exits: Vec::new(),
        }
    }

    /// A nested operand can change mode without changing its bindings or
    /// affecting the analysis of a declaration it happens to resolve.
    pub(super) fn with_mode<T>(&mut self, mode: EvalMode, f: impl FnOnce(&mut Self) -> T) -> T {
        let outer = core::mem::replace(&mut self.mode, mode);
        let result = f(self);
        self.mode = outer;
        result
    }

    /// Enters a construct that `break`s can leave. Only the type of an
    /// `@TypeOf` operand needs all of them.
    pub(super) fn enter(&mut self, label: Option<&str>, is_loop: bool) {
        if self.mode.type_only {
            self.exits.push(TypedExit {
                label: label.map(String::from),
                is_loop,
                results: Vec::new(),
            });
        }
    }

    /// Leaves the construct that `enter` entered last.
    pub(super) fn leave(&mut self) -> Option<TypedExit> {
        self.mode.type_only.then(|| self.exits.pop()).flatten()
    }

    fn push_scope(&mut self) {
        self.locals.push(BTreeMap::new());
        self.cleanups.push(Vec::new());
    }

    fn pop_scope(&mut self) -> Vec<DeferItem> {
        self.locals.pop();
        self.cleanups.pop().unwrap_or_default()
    }

    /// The innermost scope's deferred items, leaving its locals in scope for them.
    fn take_cleanups(&mut self) -> Vec<DeferItem> {
        self.cleanups
            .last_mut()
            .map(core::mem::take)
            .unwrap_or_default()
    }

    fn lookup(&self, name: &str) -> Option<LocalSlot> {
        for scope in self.locals.iter().rev() {
            if let Some(v) = scope.get(name) {
                return Some(v.clone());
            }
        }
        None
    }

    fn insert(&mut self, name: String, slot: LocalSlot) {
        if let Some(scope) = self.locals.last_mut() {
            scope.insert(name, slot);
        }
    }

    /// The bindings in scope, the innermost of each name.
    pub(super) fn env(&self) -> EvalEnv {
        let mut out = BTreeMap::new();
        for scope in &self.locals {
            out.extend(scope.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        out
    }
}

impl Sema {
    /// Reports an index `idx` outside the array type `base`, or the one that
    /// the single-item pointer type `base` points to.
    pub(super) fn check_array_index(
        &mut self,
        file: FileId,
        at: Span,
        base: TypeId,
        idx: usize,
    ) -> bool {
        let ty = match self.types.get(base) {
            TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
            _ => base,
        };
        match self.types.get(ty) {
            &TypeKind::Array(ArrayTypeInfo { len, sentinel, .. }) => {
                self.check_index((file, at), idx, "array", (len, sentinel))
            }
            _ => true,
        }
    }

    /// Reports an index `idx` outside the slice `s`, if its length is known.
    fn check_slice_index(&mut self, at: (FileId, Span), s: &TypedComptime, idx: usize) -> bool {
        match (&s.val, self.types.get(s.ty)) {
            (&ComptimeVal::Slice { len, .. }, TypeKind::Pointer(p)) if p.size == PtrSize::Slice => {
                let sentinel = p.sentinel;
                if len == 0 && sentinel.is_none() {
                    self.err(at.0, at.1, "indexing into empty slice is not allowed");
                    return false;
                }
                self.check_index(at, idx, "slice", (len as u64, sentinel))
            }
            _ => true,
        }
    }

    fn check_index(
        &mut self,
        (file, at): (FileId, Span),
        idx: usize,
        what: &str,
        (len, sentinel): (u64, Option<Sentinel>),
    ) -> bool {
        if in_bounds(idx, len, sentinel) {
            return true;
        }
        let extra = match sentinel {
            Some(_) => " +1 (sentinel)",
            None => "",
        };
        let msg = format!("index {idx} outside {what} of length {len}{extra}");
        self.err(file, at, msg);
        false
    }

    /// A type, and a length, alignment or sentinel in one, is comptime anywhere.
    pub(crate) fn eval_type_expr(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        expr: ExprId,
    ) -> Option<TypeId> {
        let cv = self.eval_comptime_expr(file, cid, env, expr, Some(TypeId::TYPE))?;
        cv.val.as_type()
    }

    /// `expr` as a comptime-known integer of type `ty`, as Zig's `resolveInt`
    /// takes it: a value not known at comptime is an error noted with
    /// `reason`, and any other one coerces to `ty`.
    pub(crate) fn resolve_comptime_int(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        expr: ExprId,
        ty: TypeId,
        reason: &str,
    ) -> Option<i128> {
        debug_assert!(self.types.int_info(ty).is_none_or(|(_, bits)| bits <= 128));
        self.resolve_comptime_int_val(file, cid, env, expr, ty, reason)?
            .as_int()
    }

    /// `expr` as `resolve_comptime_int` takes it, in the encoding of a
    /// comptime value of `ty`, which holds an integer of any width.
    pub(crate) fn resolve_comptime_int_val(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        expr: ExprId,
        ty: TypeId,
        reason: &str,
    ) -> Option<ComptimeVal> {
        let span = self.expr_span(file, expr);
        let cp = self.checkpoint();
        let cv = self.eval_comptime_expr(file, cid, env, expr, Some(ty));
        let Some(cv) = cv.filter(|cv| !matches!(cv.val, ComptimeVal::RuntimeValue)) else {
            if !self.reported_since(cp) {
                let notes = vec![(span, String::from(reason))];
                self.err_with_notes(file, span, "unable to resolve comptime value", notes);
            }
            return None;
        };
        if self.reported_since(cp) {
            return None;
        }
        self.checked_integer(file, span, cv, ty)
    }

    /// Apply the target type before reading an integer as a length, index or count.
    pub(super) fn checked_integer(
        &mut self,
        file: FileId,
        span: Span,
        cv: TypedComptime,
        ty: TypeId,
    ) -> Option<ComptimeVal> {
        let cp = self.checkpoint();
        let cv = self.coerce_comptime(file, span, cv, ty);
        if self.reported_since(cp) {
            return None;
        }
        match cv.val {
            v @ (ComptimeVal::Int(_) | ComptimeVal::BigInt(_)) => Some(v),
            ComptimeVal::Undef => {
                let msg = "use of undefined value here causes illegal behavior";
                self.err(file, span, msg);
                None
            }
            _ => {
                let tn = self.types.type_name(cv.ty);
                self.err(file, span, format!("expected integer, found `{tn}`"));
                None
            }
        }
    }

    /// `expr` as an alignment, as Zig's `analyzeAsAlign` takes it: a
    /// comptime-known `u29` that is a power of two.
    pub(crate) fn resolve_align(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        expr: ExprId,
    ) -> Option<u64> {
        let ty = self.types.intern_int(false, 29);
        let reason = "alignment must be comptime-known";
        let a = self.resolve_comptime_int(file, cid, env, expr, ty, reason)? as u64;
        let span = self.expr_span(file, expr);
        match a {
            0 => self.err(file, span, "alignment must be >= 1"),
            _ if !a.is_power_of_two() => {
                self.err(
                    file,
                    span,
                    format!("alignment value '{a}' is not a power of two"),
                );
            }
            _ => return Some(a),
        }
        None
    }

    /// The sentinel `expr` of a sequence of `elem`, a type `==` compares, as
    /// Zig's `checkSentinelType` requires.
    pub(crate) fn eval_sentinel(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        expr: ExprId,
        elem: TypeId,
    ) -> Option<Sentinel> {
        let span = self.expr_span(file, expr);
        if !self.types.equality_comparable(elem) {
            let msg = format!("non-scalar sentinel type `{}`", self.types.type_name(elem));
            self.err(file, span, msg);
            return None;
        }
        let cv = self.eval_comptime_expr(file, cid, env, expr, Some(elem))?;
        let cv = self.coerce_comptime(file, span, cv, elem);
        Some(self.types.intern_sentinel(cv.val))
    }

    pub(super) fn checked_usize(
        &mut self,
        file: FileId,
        expr: ExprId,
        value: TypedComptime,
    ) -> Option<TypedComptime> {
        let span = self.expr_span(file, expr);
        let v = self.checked_integer(file, span, value, TypeId::USIZE)?;
        Some(TypedComptime::new(TypeId::USIZE, v))
    }

    fn eval_usize_operand(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr: ExprId,
    ) -> EvalFlow {
        match self.eval_expr_flow(file, cid, frame, expr, Some(TypeId::USIZE)) {
            EvalFlow::Value(cv) if !matches!(cv.val, ComptimeVal::RuntimeValue) => {
                match self.checked_usize(file, expr, cv) {
                    Some(cv) => EvalFlow::Value(cv),
                    None => EvalFlow::Err,
                }
            }
            other => other,
        }
    }

    pub(crate) fn eval_comptime_with_target(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        self.eval_comptime_expr(file, cid, env, expr, target_ty)
    }

    pub(crate) fn eval_comptime_expr(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        let mut frame = EvalFrame::new(env);
        match self.eval_expr_flow(file, cid, &mut frame, expr, target_ty) {
            EvalFlow::Value(v) | EvalFlow::Return(v) => Some(v),
            _ => None,
        }
    }

    /// The address of the place `operand` names, as `&operand` evaluates.
    pub(crate) fn eval_comptime_addr_of(
        &mut self,
        file: FileId,
        cid: ContainerId,
        slots: EvalEnv,
        operand: ExprId,
    ) -> Option<TypedComptime> {
        let mut frame = EvalFrame::from_slots(slots);
        match self.eval_addr_of(file, cid, &mut frame, operand, None) {
            EvalFlow::Value(v) => Some(v),
            _ => None,
        }
    }

    /// `v`, which the function `frame` evaluates returns at `span`, as its
    /// return type.
    fn returned(
        &mut self,
        file: FileId,
        span: Span,
        frame: &EvalFrame,
        v: TypedComptime,
    ) -> TypedComptime {
        match frame.ret_ty {
            Some(ty) => self.coerce_comptime(file, span, v, ty),
            None => v,
        }
    }

    /// The value of `expr`, and whether a `return` it ran produced it.
    pub(super) fn eval_comptime_with_slots(
        &mut self,
        file: FileId,
        cid: ContainerId,
        slots: BTreeMap<String, LocalSlot>,
        expr: ExprId,
        tys: (Option<TypeId>, Option<TypeId>),
        mode: EvalMode,
    ) -> Result<(TypedComptime, bool), EvalStop> {
        let (target_ty, ret_ty) = tys;
        let mut frame = EvalFrame::from_slots(slots);
        frame.mode = mode;
        frame.ret_ty = ret_ty;
        match self.eval_expr_flow(file, cid, &mut frame, expr, target_ty) {
            EvalFlow::Value(v) => Ok((v, false)),
            EvalFlow::Return(v) => Ok((v, true)),
            _ => Err(frame.stop),
        }
    }

    /// The value of the comptime condition `cv`; reports one that is not a known `bool`.
    pub(crate) fn comptime_cond(
        &mut self,
        file: FileId,
        span: Span,
        cv: &TypedComptime,
    ) -> Option<bool> {
        if let Some(b) = cv.val.as_bool() {
            return Some(b);
        }
        let msg = match cv.val {
            ComptimeVal::RuntimeValue => String::from("unable to resolve comptime value"),
            ComptimeVal::Undef => {
                String::from("use of undefined value here causes illegal behavior")
            }
            _ => format!(
                "expected type `bool`, found `{}`",
                self.types.type_name(cv.ty)
            ),
        };
        self.err(file, span, msg);
        None
    }

    /// The result of `++` or `**`: the array, or a constant pointer to it when an
    /// operand is a pointer.
    fn array_result(
        &mut self,
        arr_ty: TypeId,
        elems: Vec<ComptimeVal>,
        by_ptr: bool,
    ) -> TypedComptime {
        let val = ComptimeVal::Array(elems.into());
        if !by_ptr {
            return TypedComptime::new(arr_ty, val);
        }
        let ptr_ty = self.types.intern_one_ptr(arr_ty, true);
        let ptr = ComptimePtr::Const {
            val: Box::new(val),
            ty: arr_ty,
        };
        TypedComptime::new(ptr_ty, ComptimeVal::Ptr(ptr))
    }

    /// The element type, sentinel and pointer-ness of a `++` or `**` operand.
    pub(crate) fn seq_shape(&self, ty: TypeId) -> (TypeId, Option<Sentinel>, bool) {
        match self.types.get(ty) {
            TypeKind::Array(a) => (a.child, a.sentinel, false),
            TypeKind::Pointer(p) => match self.types.get(p.child) {
                TypeKind::Array(a) => (a.child, a.sentinel, true),
                _ => (p.child, p.sentinel, true),
            },
            _ => (TypeId::COMPTIME_INT, None, false),
        }
    }

    /// Execute `stmt` at comptime over the variables `slots`.
    pub(crate) fn exec_comptime_stmt(
        &mut self,
        file: FileId,
        cid: ContainerId,
        slots: BTreeMap<String, LocalSlot>,
        stmt: &Stmt,
    ) -> Result<(), EvalStop> {
        let mut frame = EvalFrame::from_slots(slots);
        match self.eval_comptime_stmt(file, cid, &mut frame, stmt) {
            EvalFlow::Value(_) => Ok(()),
            _ => Err(frame.stop),
        }
    }

    /// Store `val` through the comptime lvalue `lhs`, whose variables are `slots`.
    pub(crate) fn store_comptime_lvalue(
        &mut self,
        file: FileId,
        cid: ContainerId,
        slots: BTreeMap<String, LocalSlot>,
        lhs: ExprId,
        val: TypedComptime,
    ) -> bool {
        let mut frame = EvalFrame::from_slots(slots);
        let Ok((slot, path, dst_ty)) = self.store_place((file, cid), &mut frame, lhs) else {
            return false;
        };
        let span = self.expr_span(file, lhs);
        let c = self.coerce_comptime(file, span, val, dst_ty);
        self.heap.write_path(&self.types, slot, &path, c.val);
        true
    }

    /// The type a type constructor expression `kind` names.
    fn eval_type_ctor(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        expr_id: ExprId,
        kind: ExprKind,
    ) -> Option<TypeId> {
        Some(match kind {
            ExprKind::ErrorSet(names) => {
                for n in &names {
                    self.intern_error(n);
                }
                self.types.intern_error_set(names)
            }
            ExprKind::OptionalType(inner) => {
                let child = self.eval_type_expr(file, cid, env, inner)?;
                self.types.intern_optional(child)
            }
            ExprKind::PtrType(pt) => {
                let child = self.eval_type_expr(file, cid, env, pt.child)?;
                let align = (pt.align)
                    .and_then(|e| self.resolve_align(file, cid, env, e))
                    .map(|a| a as u32);
                let sentinel = pt
                    .sentinel
                    .and_then(|e| self.eval_sentinel(file, cid, env, e, child));
                let packed = match pt.align_bit_range {
                    Some((b, h)) => Some(PackedOffset {
                        bit_offset: self.resolve_comptime_int(
                            file,
                            cid,
                            env,
                            b,
                            TypeId::U16,
                            TYPES,
                        )? as u16,
                        host_size: self.resolve_comptime_int(
                            file,
                            cid,
                            env,
                            h,
                            TypeId::U16,
                            TYPES,
                        )? as u16,
                    }),
                    None => None,
                };
                if packed.is_some() {
                    self.ensure_type_laid_out(child);
                }
                self.types.intern_ptr(PtrTypeInfo {
                    size: pt.size,
                    is_const: pt.is_const,
                    is_volatile: pt.is_volatile,
                    is_allowzero: pt.is_allowzero,
                    align,
                    sentinel,
                    child,
                    packed,
                })
            }
            ExprKind::ArrayType {
                len,
                sentinel,
                child,
            } => {
                let child_ty = self.eval_type_expr(file, cid, env, child)?;
                // AstGen takes `[n]T`'s length with the reason of a type.
                let reason = match sentinel {
                    Some(_) => "array length must be comptime-known",
                    None => TYPES,
                };
                let len_val = match len {
                    Some(le) => {
                        self.resolve_comptime_int(file, cid, env, le, TypeId::USIZE, reason)? as u64
                    }
                    None => 0,
                };
                let sent = sentinel.and_then(|e| self.eval_sentinel(file, cid, env, e, child_ty));
                self.types.intern_array(len_val, child_ty, sent)
            }
            ExprKind::ErrorUnion { err, payload } => {
                let e_ty = self.eval_type_expr(file, cid, env, err)?;
                let p_ty = self.eval_type_expr(file, cid, env, payload)?;
                if !matches!(
                    self.types.get(e_ty),
                    TypeKind::AnyError | TypeKind::ErrorSet(_) | TypeKind::Generic
                ) {
                    let name = self.types.type_name(e_ty);
                    let msg = format!("expected error set type, found `{name}`");
                    self.err(file, self.expr_span(file, err), msg);
                    return None;
                }
                self.error_union_type(file, e_ty, (payload, p_ty))?
            }
            ExprKind::InferredErrorUnion(payload) => {
                let p_ty = self.eval_type_expr(file, cid, env, payload)?;
                self.error_union_type(file, TypeId::ANYERROR, (payload, p_ty))?
            }
            ExprKind::FnType(proto) => {
                let fn_ty = self.resolve_fn_proto_type(file, cid, env, &proto, None)?;
                self.check_extern_fn_type(file, &proto, fn_ty);
                fn_ty
            }
            ExprKind::AnyFrameType(_) => TypeId::USIZE,
            ExprKind::Container { .. } => self.instantiate_container(file, cid, env, expr_id, None),
            _ => return None,
        })
    }

    /// The error union of the set `err` and the payload type that the
    /// expression `payload` names, by Zig's `validateErrorUnionPayloadType`.
    pub(super) fn error_union_type(
        &mut self,
        file: FileId,
        err: TypeId,
        (payload, ty): (ExprId, TypeId),
    ) -> Option<TypeId> {
        let kind = match self.types.get(ty) {
            TypeKind::AnyOpaque | TypeKind::Opaque { .. } => "opaque",
            TypeKind::AnyError | TypeKind::ErrorSet(_) => "error set",
            _ => return Some(self.types.intern_error_union(err, ty)),
        };
        let name = self.types.type_name(ty);
        let msg = format!("error union with payload of {kind} type `{name}` not allowed");
        self.err(file, self.expr_span(file, payload), msg);
        None
    }

    pub(crate) fn eval_expr_flow(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr_id: ExprId,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        self.eval_flow_in(file, cid, frame, expr_id, &ResultLoc::of(target_ty), false)
    }

    /// `eval_expr_flow`, where `is_statement` marks an expression statement:
    /// a loop there does not use the value of its `else`, as in AstGen's
    /// `whileExpr`.
    fn eval_flow_in(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr_id: ExprId,
        rl: &ResultLoc,
        is_statement: bool,
    ) -> EvalFlow {
        let outer = frame.stop.take();
        let flow = self.eval_expr_kind(file, cid, frame, expr_id, rl, is_statement);
        match flow {
            EvalFlow::Err if frame.stop.is_none() => {
                let span = self.expr_span(file, expr_id);
                frame.stop = Some((file, span));
            }
            EvalFlow::Err => {}
            _ => frame.stop = outer,
        }
        flow
    }

    /// A literal's value, coerced to `target_ty` when one is given.
    fn eval_literal(
        &mut self,
        file: FileId,
        span: Span,
        kind: ExprKind,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let cv = match kind {
            ExprKind::IntLit(v) => {
                let lit_ty = match target_ty {
                    Some(tt) if self.types.is_int(tt) => tt,
                    _ => TypeId::COMPTIME_INT,
                };
                let Some(cv) = self.int_lit(file, span, v, lit_ty) else {
                    return EvalFlow::Err;
                };
                if target_ty == Some(cv.ty) {
                    return EvalFlow::Value(cv);
                }
                cv
            }
            ExprKind::BigIntLit(limbs) => TypedComptime::new(
                TypeId::COMPTIME_INT,
                ComptimeVal::from_big(BigInt::from_limbs(&limbs)),
            ),
            ExprKind::FloatLit(v) => {
                TypedComptime::new(TypeId::COMPTIME_FLOAT, ComptimeVal::Float(v))
            }
            ExprKind::CharLit(c) => {
                TypedComptime::new(TypeId::COMPTIME_INT, ComptimeVal::Int(i128::from(c)))
            }
            ExprKind::StringLit(bytes) => {
                let arr_ty =
                    self.types
                        .intern_array(bytes.len() as u64, TypeId::U8, Some(Sentinel::ZERO));
                let ptr_ty = self.types.intern_one_ptr(arr_ty, true);
                TypedComptime::new(
                    ptr_ty,
                    ComptimeVal::Ptr(ComptimePtr::Bytes {
                        bytes: bytes.into(),
                        offset: 0,
                        nul_terminated: true,
                        within: None,
                    }),
                )
            }
            ExprKind::EnumLiteral(name) => {
                if let Some(tt) = target_ty {
                    // Support Zig 0.14+ decl literals like `var list: std.ArrayList(T) = .empty;`.
                    if let Some(tcid) = self
                        .types
                        .container_id_of(self.types.decl_literal_scope(tt))
                        && let Some(DeclBinding::Comptime(dv)) =
                            self.resolve_container_decl(tcid, &name)
                    {
                        return EvalFlow::Value(self.coerce_comptime(file, span, dv, tt));
                    }
                    // A struct has no tags: `.name` is one of its declarations.
                    if matches!(self.types.get(tt), TypeKind::Struct(_)) {
                        let tn = self.types.type_name(tt);
                        self.err(
                            file,
                            span,
                            format!("struct `{tn}` has no member named `{name}`"),
                        );
                        return EvalFlow::Err;
                    }
                }
                TypedComptime::new(TypeId::ENUM_LITERAL, ComptimeVal::EnumLiteral(name))
            }
            _ => unreachable!("not a literal"),
        };
        EvalFlow::Value(match target_ty {
            Some(tt) => self.coerce_comptime(file, span, cv, tt),
            None => cv,
        })
    }

    fn eval_expr_kind(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr_id: ExprId,
        rl: &ResultLoc,
        is_statement: bool,
    ) -> EvalFlow {
        let expr = self.files[file.0 as usize].ast.expr(expr_id).clone();
        if let ResultLoc::Ref(target) = rl
            && !passes_ref(&expr.kind)
        {
            return self.eval_addr_of(file, cid, frame, expr_id, *target);
        }
        let target_ty = rl.operand_ty(&expr.kind);
        let span = expr.diagnostic_span();

        match expr.kind {
            kind @ (ExprKind::IntLit(_)
            | ExprKind::BigIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::EnumLiteral(_)) => self.eval_literal(file, span, kind, target_ty),
            ExprKind::Unreachable if frame.mode.type_only => {
                let ty = TypeId::NORETURN;
                EvalFlow::Value(TypedComptime::new(ty, ComptimeVal::RuntimeValue))
            }
            ExprKind::Unreachable => {
                self.err(
                    file,
                    span,
                    "reached `unreachable` during comptime evaluation",
                );
                EvalFlow::Err
            }
            ExprKind::Ident(name) => {
                if let Some(DeclBinding::Comptime(v)) = self.bare_primitive(file, expr_id, &name) {
                    return EvalFlow::Value(v);
                }
                if let Some(local) = frame.lookup(&name) {
                    let cv = match local {
                        LocalSlot::Const(v) => v,
                        LocalSlot::Var { slot, ty } => {
                            let val = self
                                .heap
                                .read_slot(slot)
                                .cloned()
                                .unwrap_or(ComptimeVal::Undef);
                            TypedComptime::new(ty, val)
                        }
                    };
                    return EvalFlow::Value(cv);
                }
                if let Some(binding) = self.lookup_lexical(cid, &name) {
                    let cv = match binding {
                        DeclBinding::Comptime(v) => v,
                        DeclBinding::FnTemplate(key) => self.fn_template_value(key),
                        DeclBinding::ExternFn { id, ty } => {
                            TypedComptime::new(ty, ComptimeVal::ExternFn(id))
                        }
                        DeclBinding::Global { ty, .. } => {
                            TypedComptime::new(ty, ComptimeVal::RuntimeValue)
                        }
                    };
                    return EvalFlow::Value(cv);
                }
                if !self.declared_lexically(cid, &name) {
                    self.unresolved_name(file, span, &name);
                }
                EvalFlow::Err
            }
            ExprKind::ErrorValue(name) => {
                let code = self.intern_error(&name);
                let es = self.types.intern_error_set(vec![name]);
                let cv = TypedComptime::new(es, ComptimeVal::Error(code));
                // An error coerces only to an error type; a consumer reports any other.
                let to_error = |k: &TypeKind| {
                    matches!(
                        k,
                        TypeKind::ErrorSet(_) | TypeKind::AnyError | TypeKind::ErrorUnion { .. }
                    )
                };
                EvalFlow::Value(match target_ty {
                    Some(tt) if to_error(self.types.get(tt)) => {
                        self.coerce_comptime(file, span, cv, tt)
                    }
                    _ => cv,
                })
            }
            kind @ (ExprKind::ErrorSet(_)
            | ExprKind::OptionalType(_)
            | ExprKind::PtrType(_)
            | ExprKind::ArrayType { .. }
            | ExprKind::ErrorUnion { .. }
            | ExprKind::InferredErrorUnion(_)
            | ExprKind::FnType(_)
            | ExprKind::AnyFrameType(_)
            | ExprKind::Container { .. }) => {
                let env = frame.env();
                match self.eval_type_ctor(file, cid, &env, expr_id, kind) {
                    Some(ty) => {
                        EvalFlow::Value(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(ty)))
                    }
                    None => EvalFlow::Err,
                }
            }
            ExprKind::Comptime(inner) => frame.with_mode(EvalMode::COMPTIME, |f| {
                self.eval_flow_in(file, cid, f, inner, rl, false)
            }),
            ExprKind::NoSuspend(inner) => self.eval_flow_in(file, cid, frame, inner, rl, false),
            ExprKind::Try(inner) => {
                // Only a decl literal callee, `try .f(...)`, sees the result type.
                let decl_call = matches!(&self.files[file.0 as usize].ast.expr(inner).kind,
                    ExprKind::Call { callee, .. }
                        if matches!(self.files[file.0 as usize].ast.expr(*callee).kind, ExprKind::EnumLiteral(_)));
                let inner_ty = target_ty.filter(|_| decl_call);
                let val = match self.eval_expr_flow(file, cid, frame, inner, inner_ty) {
                    EvalFlow::Value(v) => v,
                    other => return other,
                };
                match val.val {
                    ComptimeVal::ErrorUnion(Ok(v)) => {
                        let pty = match self.types.get(val.ty) {
                            TypeKind::ErrorUnion { payload, .. } => *payload,
                            _ => val.ty,
                        };
                        EvalFlow::Value(TypedComptime::new(pty, *v))
                    }
                    ComptimeVal::ErrorUnion(Err(code)) | ComptimeVal::Error(code) => {
                        let set = self.error_set_of(val.ty).unwrap_or(val.ty);
                        let e = TypedComptime::new(set, ComptimeVal::Error(code));
                        let at = self.expr_span(file, inner);
                        EvalFlow::Return(self.returned(file, at, frame, e))
                    }
                    ComptimeVal::RuntimeValue => {
                        let pty = match self.types.get(val.ty) {
                            TypeKind::ErrorUnion { payload, .. } => *payload,
                            _ => val.ty,
                        };
                        EvalFlow::Value(TypedComptime::new(pty, ComptimeVal::RuntimeValue))
                    }
                    _ => EvalFlow::Value(val),
                }
            }
            ExprKind::Catch { lhs, capture, rhs } => self.eval_catch(
                EvalSite { file, cid, span },
                frame,
                lhs,
                capture.map(|c| c.name),
                rhs,
                target_ty,
            ),
            ExprKind::Unary { op, operand } => {
                if op == UnaryOp::AddrOf {
                    return self.eval_addr_of(file, cid, frame, operand, target_ty);
                }
                if matches!(op, UnaryOp::Neg | UnaryOp::NegWrap)
                    && let Some(v) = self.int_lit_value(file, operand)
                {
                    return match (self.neg_int_lit(file, span, v, target_ty), target_ty) {
                        (Some(cv), Some(t)) if t != cv.ty => {
                            EvalFlow::Value(self.coerce_comptime(file, span, cv, t))
                        }
                        (Some(cv), _) => EvalFlow::Value(cv),
                        (None, _) => EvalFlow::Err,
                    };
                }
                // The operand has no result type, as AstGen evaluates it.
                let val = match self.eval_expr_flow(file, cid, frame, operand, None) {
                    EvalFlow::Value(v) => v,
                    other => return other,
                };
                match (self.eval_unary_val(file, span, op, val), target_ty) {
                    (EvalFlow::Value(v), Some(t)) if t != v.ty => {
                        EvalFlow::Value(self.coerce_comptime(file, span, v, t))
                    }
                    (flow, _) => flow,
                }
            }
            ExprKind::Binary { op, lhs, rhs, .. } => {
                self.eval_binary_expr(EvalSite { file, cid, span }, frame, op, lhs, rhs, target_ty)
            }
            ExprKind::Field { .. } | ExprKind::Index { .. } => {
                let place = self.eval_ref((file, cid), frame, expr_id, false, None);
                match place.and_then(|place| self.read_ref(frame.mode, place)) {
                    Ok(v) => EvalFlow::Value(v),
                    Err(flow) => flow,
                }
            }
            ExprKind::Deref(base) => self.eval_deref(file, cid, frame, base),
            ExprKind::UnwrapOptional(base) => {
                let base_val = match self.eval_expr_flow(file, cid, frame, base, None) {
                    EvalFlow::Value(v) => self.null_tested(v),
                    other => return other,
                };
                let child_ty = match self.types.get(base_val.ty) {
                    TypeKind::Optional(c) => *c,
                    _ => base_val.ty,
                };
                match base_val.val {
                    ComptimeVal::Optional(Some(inner)) => {
                        EvalFlow::Value(TypedComptime::new(child_ty, *inner))
                    }
                    ComptimeVal::Optional(None) | ComptimeVal::Null => {
                        self.err(file, span, "unwrapped null optional at comptime");
                        EvalFlow::Err
                    }
                    ComptimeVal::RuntimeValue => {
                        EvalFlow::Value(TypedComptime::new(child_ty, ComptimeVal::RuntimeValue))
                    }
                    _ => EvalFlow::Value(base_val),
                }
            }
            ExprKind::Slice {
                base,
                start,
                end,
                sentinel,
            } => {
                let site = EvalSite { file, cid, span };
                self.eval_slice_expr(site, frame, base, start, end, sentinel)
            }
            ExprKind::BuiltinCall { name, args } => {
                self.eval_builtin_call(EvalSite { file, cid, span }, frame, &name, &args, target_ty)
            }
            ExprKind::Call { callee, args, .. } => {
                let inline = self.call_inline.get(&(file, expr_id)) == Some(&true);
                let site = CallSite {
                    inline,
                    ..CallSite::at(file, span)
                };
                self.eval_comptime_call((site, cid), frame, callee, &args, target_ty)
            }
            ExprKind::Init { ty, fields } => {
                // A ZON list with a slice result type is a slice of an array
                // of its elements, as Zig's `LowerZon` lowers it.
                let zon = self.files[file.0 as usize].ast.zon_root.is_some();
                if let Some(t) = target_ty.filter(|_| zon && ty.is_none())
                    && matches!(self.types.get(t), TypeKind::Pointer(p) if p.size == PtrSize::Slice)
                {
                    return match self.eval_addr_of(file, cid, frame, expr_id, target_ty) {
                        EvalFlow::Value(v) => {
                            EvalFlow::Value(self.coerce_comptime(file, span, v, t))
                        }
                        flow => flow,
                    };
                }
                self.eval_comptime_init(EvalSite { file, cid, span }, frame, ty, &fields, target_ty)
            }
            ExprKind::Block {
                label: Some(label),
                stmts,
            } => {
                self.comptime_exits
                    .push(ComptimeExit::of(Some(&label.name), false, rl));
                frame.enter(Some(&label.name), false);
                let flow = self.eval_comptime_block(file, cid, frame, Some(&label.name), &stmts);
                self.comptime_exits.pop();
                self.with_breaks(file, frame, expr_id, flow, rl)
            }
            ExprKind::Block { label: None, stmts } => {
                self.eval_comptime_block(file, cid, frame, None, &stmts)
            }
            ExprKind::If {
                cond,
                capture,
                then_expr,
                else_capture,
                else_expr,
            } => self.eval_comptime_if(
                EvalSite { file, cid, span },
                frame,
                cond,
                capture.as_ref(),
                then_expr,
                else_capture.as_ref(),
                else_expr,
                rl,
            ),
            ExprKind::While {
                label,
                is_inline: false,
                cond,
                capture,
                cont,
                body,
                else_capture,
                else_expr,
            } if frame.mode.type_only => {
                let exit =
                    ComptimeExit::of(Label::name_of(&label), true, &loop_result(is_statement, rl));
                self.comptime_exits.push(exit);
                let flow = self.typeof_while(
                    EvalSite { file, cid, span },
                    frame,
                    Label::name_of(&label),
                    (cond, capture.as_ref(), cont, body),
                    (else_expr, else_capture.as_ref()),
                    target_ty.filter(|_| !is_statement),
                );
                self.comptime_exits.pop();
                flow
            }
            ExprKind::For {
                label,
                is_inline: false,
                inputs,
                captures,
                body,
                else_expr,
            } if frame.mode.type_only => {
                let exit =
                    ComptimeExit::of(Label::name_of(&label), true, &loop_result(is_statement, rl));
                self.comptime_exits.push(exit);
                let flow = self.typeof_for(
                    EvalSite { file, cid, span },
                    frame,
                    Label::name_of(&label),
                    (&inputs, &captures, body),
                    else_expr,
                    target_ty.filter(|_| !is_statement),
                );
                self.comptime_exits.pop();
                flow
            }
            ExprKind::While {
                label,
                cond,
                capture,
                cont,
                body,
                else_capture,
                else_expr,
                ..
            } => {
                let exit =
                    ComptimeExit::of(Label::name_of(&label), true, &loop_result(is_statement, rl));
                self.comptime_exits.push(exit);
                let flow = self.eval_comptime_while(
                    file,
                    cid,
                    frame,
                    Label::name_of(&label),
                    cond,
                    capture.as_ref(),
                    cont,
                    body,
                    else_capture.as_ref(),
                    else_expr,
                    target_ty,
                    is_statement,
                );
                self.comptime_exits.pop();
                loop_flow(flow, Label::name_of(&label))
            }
            ExprKind::For {
                label,
                inputs,
                captures,
                body,
                else_expr,
                ..
            } => {
                let exit =
                    ComptimeExit::of(Label::name_of(&label), true, &loop_result(is_statement, rl));
                self.comptime_exits.push(exit);
                let flow = self.eval_comptime_for(
                    file,
                    cid,
                    frame,
                    Label::name_of(&label),
                    &inputs,
                    &captures,
                    body,
                    else_expr,
                    target_ty,
                    is_statement,
                );
                self.comptime_exits.pop();
                loop_flow(flow, Label::name_of(&label))
            }
            ExprKind::Switch {
                label,
                cond,
                prongs,
            } => self.eval_comptime_switch(
                file,
                cid,
                frame,
                Label::name_of(&label),
                cond,
                &prongs,
                rl,
            ),
            ExprKind::Return(val_expr) => {
                let ret_target = frame.ret_ty;
                let v = match (val_expr, &frame.type_name) {
                    (Some(e), Some(name)) if self.is_container_expr(file, e) => {
                        self.named_container(file, cid, &frame.env(), e, name.clone())
                    }
                    (Some(e), name) => {
                        if let Some(name) = name.clone() {
                            self.name_reified(file, e, |_| name);
                        }
                        match self.eval_expr_flow(file, cid, frame, e, ret_target) {
                            EvalFlow::Value(v) => v,
                            other => return other,
                        }
                    }
                    (None, _) => TypedComptime::new(TypeId::VOID, ComptimeVal::Void),
                };
                let at = val_expr.map_or(span, |e| self.expr_span(file, e));
                EvalFlow::Return(self.returned(file, at, frame, v))
            }
            ExprKind::Break { label, value } => {
                let left = (self.comptime_exits.iter()).rfind(|x| x.is_left_by(label.as_deref()));
                let result = left.map_or(ResultLoc::None, |x| x.rl.clone());
                let v = match value {
                    Some(e) => match self.eval_flow_in(file, cid, frame, e, &result, false) {
                        EvalFlow::Value(v) => v,
                        other => return other,
                    },
                    None => TypedComptime::new(TypeId::VOID, ComptimeVal::Void),
                };
                EvalFlow::Break { label, value: v }
            }
            ExprKind::Continue { label, value } => {
                let at = (self.comptime_switches.iter())
                    .rposition(|sw| label.as_deref() == Some(sw.label.as_str()));
                let operand_ty = at.map(|i| self.comptime_switches[i].operand_ty);
                let by_ref = at.is_some_and(|i| self.comptime_switches[i].by_ref);
                let v = match value {
                    Some(e) => match self.eval_operand((file, cid), frame, e, by_ref, operand_ty) {
                        Ok((v, held)) => {
                            if let Some(i) = at {
                                self.comptime_switches[i].held = Some(held);
                            }
                            Some(v)
                        }
                        Err(flow) => return flow,
                    },
                    None => None,
                };
                EvalFlow::Continue { label, value: v }
            }
            // These run only at run time: an `@TypeOf` operand has their type.
            ExprKind::Asm(asm) if frame.mode.type_only => {
                let env = frame.env();
                let out = asm.outputs.iter().find_map(|o| o.ret_ty);
                let ty = out.map_or(Some(TypeId::VOID), |t| {
                    self.eval_type_expr(file, cid, &env, t)
                });
                let Some(ty) = ty else {
                    return EvalFlow::Err;
                };
                EvalFlow::Value(TypedComptime::new(ty, ComptimeVal::RuntimeValue))
            }
            ExprKind::Suspend(_) | ExprKind::Resume(_) if frame.mode.type_only => {
                EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::RuntimeValue))
            }
            ExprKind::Asm(_) | ExprKind::Suspend(_) | ExprKind::Resume(_) => EvalFlow::Err,
        }
    }

    pub(super) fn report_slice_base(&mut self, file: FileId, span: Span, ty: TypeId) {
        let name = self.types.type_name(ty);
        self.err(file, span, format!("slice of non-array type `{name}`"));
    }

    /// `base[start..end :sentinel]`, sliced through the place `base` names when it
    /// is an array.
    fn eval_slice_expr(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        base: ExprId,
        start: ExprId,
        end: Option<ExprId>,
        sentinel: Option<ExprId>,
    ) -> EvalFlow {
        let EvalSite { file, cid, .. } = site;
        // The base is evaluated first: an array as the place it names, which
        // keeps its address, a pointer or slice in a place as that place,
        // which the bounds can store to.
        let base = match self.eval_ref((file, cid), frame, base, true, None) {
            Ok(r) => r,
            Err(flow) => return flow,
        };
        let lo_known = match self.eval_usize_operand(file, cid, frame, start) {
            EvalFlow::Value(v) => v.as_usize(),
            other => return other,
        };
        let hi = match end {
            Some(e) => match self.eval_usize_operand(file, cid, frame, e) {
                EvalFlow::Value(v) => SliceEnd::Explicit(v.as_usize()),
                other => return other,
            },
            None => SliceEnd::Len,
        };
        let place = match &base {
            Referent::Value(_, attrs) => *attrs,
            _ => None,
        };
        let is_array = matches!(self.types.get(self.referent_ty(&base)), TypeKind::Array(_));
        let base_val = match base {
            Referent::Value(v, _) => v,
            base if is_array => self.ref_address(base),
            base => match self.read_ref(frame.mode, base) {
                Ok(v) => v,
                Err(flow) => return flow,
            },
        };
        let Some(elem_ty) = self.list_elem_ty(base_val.ty) else {
            self.report_slice_base(file, site.span, base_val.ty);
            return EvalFlow::Err;
        };
        let sent = if let Some(s) = sentinel {
            match self.eval_expr_flow(file, cid, frame, s, Some(elem_ty)) {
                EvalFlow::Value(v) => Some((file, self.expr_span(file, s), v)),
                other => return other,
            }
        } else {
            None
        };
        self.eval_comptime_slice(base_val, lo_known, hi, sent, place, frame.mode)
    }

    fn eval_catch(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        lhs: ExprId,
        capture: Option<String>,
        rhs: ExprId,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let EvalSite { file, cid, span } = site;
        let val = match self.eval_expr_flow(file, cid, frame, lhs, None) {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        match val.val {
            ComptimeVal::ErrorUnion(Ok(v)) => {
                let pty = match self.types.get(val.ty) {
                    TypeKind::ErrorUnion { payload, .. } => *payload,
                    _ => val.ty,
                };
                EvalFlow::Value(TypedComptime::new(pty, *v))
            }
            // The handler of a comptime-known error is the value, with its
            // own type: Zig analyzes only the branch the operand takes.
            ComptimeVal::ErrorUnion(Err(code)) | ComptimeVal::Error(code) => {
                let err_ty = match self.types.get(val.ty) {
                    TypeKind::ErrorUnion { err, .. } => *err,
                    _ => val.ty,
                };
                frame.push_scope();
                if let Some(cname) = capture {
                    let e = TypedComptime::new(err_ty, ComptimeVal::Error(code));
                    frame.insert(cname, LocalSlot::Const(e));
                }
                let res = self.eval_expr_flow(file, cid, frame, rhs, target_ty);
                frame.pop_scope();
                match (res, target_ty) {
                    (EvalFlow::Value(rv), Some(t)) => {
                        EvalFlow::Value(self.coerce_comptime(file, span, rv, t))
                    }
                    (other, _) => other,
                }
            }
            ComptimeVal::RuntimeValue => {
                let (err, pty) = match self.types.get(val.ty) {
                    TypeKind::ErrorUnion { payload, err } => (*err, *payload),
                    _ => (val.ty, val.ty),
                };
                if frame.mode.type_only {
                    let unknown = TypedComptime::new(err, ComptimeVal::RuntimeValue);
                    let captured = capture.map(|name| (name, unknown));
                    return self.typeof_handled(
                        (file, cid),
                        frame,
                        (lhs, pty),
                        captured,
                        rhs,
                        target_ty,
                    );
                }
                EvalFlow::Value(TypedComptime::new(pty, ComptimeVal::RuntimeValue))
            }
            _ => EvalFlow::Value(val),
        }
    }

    fn eval_deref(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        base: ExprId,
    ) -> EvalFlow {
        match self.eval_expr_flow(file, cid, frame, base, None) {
            EvalFlow::Value(v) => self.deref_value(frame.mode, v),
            other => other,
        }
    }

    /// What a read through the pointer `base_val` gives.
    fn deref_value(&mut self, mode: EvalMode, base_val: TypedComptime) -> EvalFlow {
        if let ComptimeVal::Slice { len, .. } = base_val.val {
            // A `*[N]T` may hold its elements as a slice does.
            let arr_ty = match self.types.get(base_val.ty).clone() {
                TypeKind::Pointer(p)
                    if p.size != PtrSize::Slice
                        && matches!(self.types.get(p.child), TypeKind::Array(_)) =>
                {
                    p.child
                }
                TypeKind::Pointer(p) => self.types.intern_array(len as u64, p.child, p.sentinel),
                _ => self.types.intern_array(len as u64, TypeId::U8, None),
            };
            let elem_ty = match self.types.get(arr_ty) {
                TypeKind::Array(a) => a.child,
                _ => TypeId::U8,
            };
            if elem_ty == TypeId::U8
                && let Some(bytes) = base_val.val.as_bytes(&self.heap, &self.types)
            {
                return EvalFlow::Value(TypedComptime::new(
                    arr_ty,
                    ComptimeVal::Bytes(bytes.into()),
                ));
            }
            if let Some(elems) = self.extract_val_list(&base_val.val) {
                return EvalFlow::Value(TypedComptime::new(
                    arr_ty,
                    ComptimeVal::Array(elems.into()),
                ));
            }
            return EvalFlow::Err;
        }
        let child_ty = match self.types.get(base_val.ty) {
            TypeKind::Pointer(p) => p.child,
            _ => base_val.ty,
        };
        if mode.type_only
            && matches!(self.types.get(base_val.ty), TypeKind::Pointer(p) if matches!(p.size, PtrSize::One | PtrSize::C))
            && !self.comptime_only(child_ty)
        {
            return EvalFlow::Value(TypedComptime::new(child_ty, ComptimeVal::RuntimeValue));
        }
        if matches!(base_val.val, ComptimeVal::RuntimeValue) || base_val.val.targets_global() {
            return EvalFlow::Value(TypedComptime::new(child_ty, ComptimeVal::RuntimeValue));
        }
        if let Some(v) = self.read_comptime_ptr(&base_val.val, child_ty) {
            EvalFlow::Value(TypedComptime::new(child_ty, v))
        } else {
            EvalFlow::Err
        }
    }

    /// The pointer operand `expr` of `@export`, which must be comptime-known.
    pub(crate) fn export_target(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr: ExprId,
    ) -> Option<TypedComptime> {
        let v = match self.eval_expr_flow(file, cid, frame, expr, None) {
            EvalFlow::Value(v) => v,
            EvalFlow::Err => return None,
            flow => {
                frame.arg_flow.get_or_insert(flow);
                return None;
            }
        };
        if !v.val.holds_runtime() {
            return Some(v);
        }
        let span = self.expr_span(file, expr);
        let note = (span, String::from("export target must be comptime-known"));
        self.err_with_notes(file, span, "unable to resolve comptime value", vec![note]);
        None
    }

    pub(crate) fn arg_val(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        self.arg_val_rl(file, cid, frame, expr, &ResultLoc::of(target_ty))
    }

    pub(super) fn arg_val_rl(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr: ExprId,
        rl: &ResultLoc,
    ) -> Option<TypedComptime> {
        let v = self.arg_operand(file, cid, frame, expr, rl)?;
        (frame.mode.type_only || !matches!(v.val, ComptimeVal::RuntimeValue)).then_some(v)
    }

    /// An argument whose type may suffice even when the value is runtime.
    /// A control transfer stays on this frame for the builtin's caller.
    pub(super) fn arg_operand(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr: ExprId,
        rl: &ResultLoc,
    ) -> Option<TypedComptime> {
        match self.eval_flow_in(file, cid, frame, expr, rl, false) {
            EvalFlow::Value(v) => Some(v),
            EvalFlow::Err => None,
            flow => {
                frame.arg_flow.get_or_insert(flow);
                None
            }
        }
    }

    pub(crate) fn arg_type(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr: ExprId,
    ) -> Option<TypeId> {
        self.arg_val(file, cid, frame, expr, Some(TypeId::TYPE))?
            .val
            .as_type()
    }

    pub(crate) fn arg_u32(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr: ExprId,
    ) -> Option<u32> {
        let v = self.arg_val(file, cid, frame, expr, Some(TypeId::U32))?;
        let span = self.expr_span(file, expr);
        let val = self.checked_integer(file, span, v, TypeId::U32)?;
        u32::try_from(val.as_int()?).ok()
    }

    /// A C pointer tests as an optional whose payload is the pointer itself.
    pub(super) fn c_pointer_optional(&mut self, cv: TypedComptime) -> TypedComptime {
        if !self.types.is_c_ptr(cv.ty) {
            return cv;
        }
        let payload = match cv.val {
            ComptimeVal::Null | ComptimeVal::Ptr(ComptimePtr::Null) | ComptimeVal::Int(0) => None,
            ComptimeVal::Ptr(_) | ComptimeVal::Bytes(_) | ComptimeVal::Int(_) => {
                Some(Box::new(cv.val))
            }
            _ => return cv,
        };
        TypedComptime::new(
            self.types.intern_optional(cv.ty),
            ComptimeVal::Optional(payload),
        )
    }

    pub(super) fn capture_condition(
        &mut self,
        cv: TypedComptime,
        capture: Option<&Capture>,
    ) -> TypedComptime {
        if capture.is_some_and(|c| !c.is_ptr) {
            self.c_pointer_optional(cv)
        } else {
            cv
        }
    }

    fn eval_comptime_init(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        ty_expr: Option<ExprId>,
        fields: &[InitField],
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let EvalSite { file, cid, span } = site;
        // Handle inferred-length array literal `[_]T{ ... }`.
        if let Some(te) = ty_expr
            && let ExprKind::ArrayType {
                len: None,
                sentinel,
                child,
            } = self.files[file.0 as usize].ast.expr(te).kind.clone()
        {
            let env = frame.env();
            let Some(child_ty) = self.eval_type_expr(file, cid, &env, child) else {
                return EvalFlow::Err;
            };
            let sent = sentinel.and_then(|s| self.eval_sentinel(file, cid, &env, s, child_ty));
            let arr_ty = self.types.intern_array(fields.len() as u64, child_ty, sent);
            let mut elems = Vec::with_capacity(fields.len());
            for f in fields {
                let InitField::Positional(ve) = f else {
                    continue;
                };
                let v = match self.eval_expr_flow(file, cid, frame, *ve, Some(child_ty)) {
                    EvalFlow::Value(v) => self.coerce_comptime(file, span, v, child_ty).val,
                    other => return other,
                };
                elems.push(v);
            }
            return EvalFlow::Value(TypedComptime::new(arr_ty, ComptimeVal::Array(elems.into())));
        }

        let explicit_ty = if let Some(te) = ty_expr {
            let env = frame.env();
            self.eval_type_expr(file, cid, &env, te)
        } else {
            target_ty.map(|t| self.types.init_result_type(t))
        };

        if let Some(ty) = explicit_ty {
            // Zig asks for the layout with the first initializer's field type.
            let first = fields.first().map(|f| match f {
                InitField::Named { value, .. } | InitField::Positional(value) => *value,
            });
            let at = first.map_or(span, |v| self.expr_span(file, v));
            if !self.ensure_layout_resolved(file, at, ty, LayoutReason::Init)
                || !self.ensure_struct_defaults(file, span, ty)
            {
                return EvalFlow::Err;
            }
            match self.types.get(ty).clone() {
                TypeKind::Struct(s) => {
                    if !self.struct_init_names(file, ty, fields) {
                        return EvalFlow::Err;
                    }
                    let mut vals = Vec::with_capacity(s.fields.len());
                    let mut missing = Vec::new();
                    let is_named = fields.iter().any(|f| matches!(f, InitField::Named { .. }));
                    if is_named || fields.is_empty() {
                        for (i, f) in s.fields.iter().enumerate() {
                            if let Some(InitField::Named { value, .. }) = fields.iter().find(
                                |fi| matches!(fi, InitField::Named { name, .. } if name == &f.name),
                            ) {
                                let v =
                                    match self.eval_expr_flow(file, cid, frame, *value, Some(f.ty))
                                    {
                                        EvalFlow::Value(v) => {
                                            self.coerce_comptime(file, span, v, f.ty).val
                                        }
                                        other => return other,
                                    };
                                vals.push(v);
                            } else if let Some(ci) = f.comptime_val_idx {
                                vals.push(self.comptime_defaults[ci].val.clone());
                            } else {
                                if f.default_expr.is_none() {
                                    missing.push((i, f.name.clone()));
                                }
                                vals.push(default_undef_val(&self.types, f.ty));
                            }
                        }
                    } else {
                        for (i, f) in s.fields.iter().enumerate() {
                            if let Some(InitField::Positional(ve)) = fields.get(i) {
                                let v = match self.eval_expr_flow(file, cid, frame, *ve, Some(f.ty))
                                {
                                    EvalFlow::Value(v) => {
                                        self.coerce_comptime(file, span, v, f.ty).val
                                    }
                                    other => return other,
                                };
                                vals.push(v);
                            } else if let Some(ci) = f.comptime_val_idx {
                                vals.push(self.comptime_defaults[ci].val.clone());
                            } else {
                                if f.default_expr.is_none() {
                                    missing.push((i, f.name.clone()));
                                }
                                vals.push(default_undef_val(&self.types, f.ty));
                            }
                        }
                    }
                    if !missing.is_empty() {
                        self.report_missing_fields(file, span, s.is_tuple, &missing);
                        return EvalFlow::Err;
                    }
                    return EvalFlow::Value(TypedComptime::new(
                        ty,
                        ComptimeVal::Struct(vals.into()),
                    ));
                }
                TypeKind::Union(u) => {
                    let Some((idx, value)) = self.union_init_field(file, span, ty, fields) else {
                        return EvalFlow::Err;
                    };
                    let f = &u.fields[idx];
                    let pv = match self.eval_expr_flow(file, cid, frame, value, Some(f.ty)) {
                        EvalFlow::Value(v) => self.coerce_comptime(file, span, v, f.ty).val,
                        other => return other,
                    };
                    return EvalFlow::Value(TypedComptime::new(
                        ty,
                        ComptimeVal::Union {
                            field_idx: idx,
                            payload: Box::new(pv),
                        },
                    ));
                }
                TypeKind::Array(a) => {
                    let mut elems = Vec::with_capacity(fields.len());
                    for f in fields {
                        if let InitField::Positional(ve) = f {
                            let v = match self.eval_expr_flow(file, cid, frame, *ve, Some(a.child))
                            {
                                EvalFlow::Value(v) => {
                                    self.coerce_comptime(file, span, v, a.child).val
                                }
                                other => return other,
                            };
                            elems.push(v);
                        }
                    }
                    return EvalFlow::Value(TypedComptime::new(
                        ty,
                        ComptimeVal::Array(elems.into()),
                    ));
                }
                TypeKind::Vector(vinfo) => {
                    let mut elems = Vec::with_capacity(fields.len());
                    for f in fields {
                        if let InitField::Positional(ve) = f {
                            let v =
                                match self.eval_expr_flow(file, cid, frame, *ve, Some(vinfo.child))
                                {
                                    EvalFlow::Value(v) => {
                                        self.coerce_comptime(file, span, v, vinfo.child).val
                                    }
                                    other => return other,
                                };
                            elems.push(v);
                        }
                    }
                    return EvalFlow::Value(TypedComptime::new(
                        ty,
                        ComptimeVal::Vector(elems.into()),
                    ));
                }
                TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
                    // Coerce `.{ e0, e1 }` to slice `[]const T` if targeted directly
                    let mut elems = Vec::with_capacity(fields.len());
                    for f in fields {
                        if let InitField::Positional(ve) = f {
                            let v = match self.eval_expr_flow(file, cid, frame, *ve, Some(p.child))
                            {
                                EvalFlow::Value(v) => {
                                    self.coerce_comptime(file, span, v, p.child).val
                                }
                                other => return other,
                            };
                            elems.push(v);
                        }
                    }
                    let len = elems.len();
                    let arr_ty = self.types.intern_array(len as u64, p.child, p.sentinel);
                    return EvalFlow::Value(TypedComptime::new(
                        ty,
                        ComptimeVal::Slice {
                            ptr: ComptimePtr::Const {
                                val: Box::new(ComptimeVal::Array(elems.into())),
                                ty: arr_ty,
                            },
                            len,
                        },
                    ));
                }
                _ => {}
            }
        }

        // Anonymous struct / tuple literal `.{ ... }` with no target type: synthesize a tuple/anon struct type
        let mut sfields = Vec::with_capacity(fields.len());
        let mut vals = Vec::with_capacity(fields.len());
        let is_tuple = !fields.iter().any(|f| matches!(f, InitField::Named { .. }));
        for (i, f) in fields.iter().enumerate() {
            let (fname, ve) = match f {
                InitField::Named { name, value, .. } => (name.clone(), *value),
                InitField::Positional(value) => (format!("{i}"), *value),
            };
            let v = match self.eval_expr_flow(file, cid, frame, ve, None) {
                EvalFlow::Value(v) => v,
                other => return other,
            };
            // A comptime-known element is a `comptime` field, as the checker
            // makes it, but for a pointer into a comptime variable.
            let into_var = matches!(v.val, ComptimeVal::Ptr(ComptimePtr::Slot { .. }));
            let is_comptime = self.comptime_only(v.ty)
                || !(into_var || v.val.holds_runtime() || matches!(v.val, ComptimeVal::Undef));
            let comptime_val_idx = is_comptime.then(|| {
                self.comptime_defaults.push(v.clone());
                self.comptime_defaults.len() - 1
            });
            sfields.push(StructFieldInfo {
                name: fname,
                ty: v.ty,
                is_comptime,
                offset: 0,
                bit_offset: 0,
                bit_width: 0,
                align: 0,
                default_expr: None,
                comptime_val_idx,
            });
            vals.push(v.val);
        }
        let sty = if is_tuple {
            self.intern_tuple(sfields)
        } else {
            self.intern_anon_struct(site, sfields)
        };
        EvalFlow::Value(TypedComptime::new(sty, ComptimeVal::Struct(vals.into())))
    }
}

/// `a op b` exactly when it fits i128; `None` when it does not, or for a
/// division by zero and a shift by a negative amount.
fn exact_small(op: BinaryOp, a: i128, b: i128) -> Option<i128> {
    use BinaryOp::*;
    match op {
        Add | AddWrap | AddSat => a.checked_add(b),
        Sub | SubWrap | SubSat => a.checked_sub(b),
        Mul | MulWrap | MulSat => a.checked_mul(b),
        Div => a.checked_div(b),
        Rem => a.checked_rem(b),
        BitAnd => Some(a & b),
        BitOr => Some(a | b),
        BitXor => Some(a ^ b),
        Shl | ShlSat => (0..127)
            .contains(&b)
            .then(|| a << b)
            .filter(|&r| r >> b == a),
        Shr => (b >= 0).then(|| a >> b.min(127)),
        _ => None,
    }
}
