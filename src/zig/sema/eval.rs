//! Compile-time expression, statement, and function evaluator for Zig.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::zig::ast::*;
use crate::zig::hir::GlobalId;
use crate::zig::span::Span;
use crate::zig::types::*;

use super::comptime_val::*;
use super::layout::LayoutReason;
use super::options::Operand;
use super::{
    CallModifier, CallSite, ComptimePlace, ComptimeSwitch, DeclBinding, EvalSite, Peer, Sema,
};
use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::softfloat::{F128, Format};

/// Zig's note for a value of a type expression that is not comptime-known.
const TYPES: &str = "types must be comptime-known";

/// A comptime place: its slot, the path to it there, its type and the
/// qualifiers of a pointer to it.
type SlotPlace = (u32, Vec<ComptimePathStep>, TypeId, PlaceAttrs);

fn in_bounds(idx: usize, len: u64, sentinel: Option<Sentinel>) -> bool {
    let idx = idx as u64;
    idx < len || (idx == len && sentinel.is_some())
}

/// The allocation a comptime pointer points into.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ComptimeAlloc {
    Slot(u32),
    Global(GlobalId),
    Bytes(Vec<u8>),
    /// A pointer given by its address, as `@ptrFromInt` gives one.
    Address,
}

/// The end of a slicing: the sequence's length, or an explicit end, which
/// may not be comptime-known.
#[derive(Clone, Copy)]
enum SliceEnd {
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

pub(crate) struct EvalFrame {
    locals: Vec<BTreeMap<String, LocalSlot>>,
    cleanups: Vec<Vec<DeferItem>>,
    ret_ty: Option<TypeId>,
    /// A `return`, `break` or `continue` reached inside a builtin's argument.
    arg_flow: Option<EvalFlow>,
    /// The name of a container the call returns: `Fn(args)`.
    type_name: Option<String>,
}

impl EvalFrame {
    pub(crate) fn new(initial: &EvalEnv) -> Self {
        Self::from_slots(initial.clone())
    }

    fn from_slots(root: BTreeMap<String, LocalSlot>) -> Self {
        Self {
            locals: vec![root],
            cleanups: vec![Vec::new()],
            ret_ty: None,
            arg_flow: None,
            type_name: None,
        }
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
    /// A type, and a length, alignment or sentinel in one, is comptime anywhere.
    pub(crate) fn eval_type_expr(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        expr: ExprId,
    ) -> Option<TypeId> {
        let cv = self.full_comptime_scope(|s| {
            s.eval_comptime_expr(file, cid, env, expr, Some(TypeId::TYPE))
        })?;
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
        let span = self.files[file.0 as usize].ast.expr(expr).span;
        let cp = self.checkpoint();
        let cv = self.full_comptime_scope(|s| s.eval_comptime_expr(file, cid, env, expr, Some(ty)));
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
        let span = self.files[file.0 as usize].ast.expr(expr).span;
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
        let span = self.files[file.0 as usize].ast.expr(expr).span;
        if !self.types.equality_comparable(elem) {
            let msg = format!("non-scalar sentinel type `{}`", self.types.type_name(elem));
            self.err(file, span, msg);
            return None;
        }
        let cv =
            self.full_comptime_scope(|s| s.eval_comptime_expr(file, cid, env, expr, Some(elem)))?;
        let cv = self.coerce_comptime(file, span, cv, elem);
        Some(self.types.intern_sentinel(cv.val))
    }

    pub(super) fn checked_usize(
        &mut self,
        file: FileId,
        expr: ExprId,
        value: TypedComptime,
    ) -> Option<TypedComptime> {
        let span = self.files[file.0 as usize].ast.expr(expr).span;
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

    pub(crate) fn eval_comptime_usize(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        expr: ExprId,
    ) -> Option<usize> {
        let v = self.full_comptime_scope(|s| {
            s.eval_comptime_expr(file, cid, env, expr, Some(TypeId::USIZE))
        })?;
        if matches!(v.val, ComptimeVal::RuntimeValue) {
            return None;
        }
        self.checked_usize(file, expr, v)?.as_usize()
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

    /// The value of `expr`, and whether a `return` it ran produced it.
    pub(crate) fn eval_comptime_with_slots(
        &mut self,
        file: FileId,
        cid: ContainerId,
        slots: BTreeMap<String, LocalSlot>,
        expr: ExprId,
        tys: (Option<TypeId>, Option<TypeId>),
    ) -> Option<(TypedComptime, bool)> {
        let (target_ty, ret_ty) = tys;
        let mut frame = EvalFrame::from_slots(slots);
        frame.ret_ty = ret_ty;
        match self.eval_expr_flow(file, cid, &mut frame, expr, target_ty) {
            EvalFlow::Value(v) => Some((v, false)),
            EvalFlow::Return(v) => Some((v, true)),
            _ => None,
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
        let val = ComptimeVal::Array(elems);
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

    /// Execute `stmt` at comptime over the variables `slots`; false when it fails.
    pub(crate) fn exec_comptime_stmt(
        &mut self,
        file: FileId,
        cid: ContainerId,
        slots: BTreeMap<String, LocalSlot>,
        stmt: &Stmt,
    ) -> bool {
        let mut frame = EvalFrame::from_slots(slots);
        matches!(
            self.eval_comptime_stmt(file, cid, &mut frame, stmt),
            EvalFlow::Value(_)
        )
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
        let Some((slot, path, dst_ty)) = self.resolve_comptime_lvalue(file, cid, &mut frame, lhs)
        else {
            return false;
        };
        let span = self.files[file.0 as usize].ast.expr(lhs).span;
        let c = self.coerce_comptime(file, span, val, dst_ty);
        self.heap.write_path(&self.types, slot, &path, c.val);
        true
    }

    /// Execute a Zig function template at compile time with concrete comptime arguments.
    pub fn call_comptime_fn(
        &mut self,
        key: &FnTemplateKey,
        args: &[TypedComptime],
        site: CallSite,
    ) -> Option<TypedComptime> {
        self.nested(site, |s| s.call_comptime_fn_at(key, args, site))
    }

    fn call_comptime_fn_at(
        &mut self,
        key: &FnTemplateKey,
        args: &[TypedComptime],
        site: CallSite,
    ) -> Option<TypedComptime> {
        self.eval_steps += 1;
        if self.eval_steps > self.eval_quota {
            self.err(
                site.file,
                site.span,
                "comptime evaluation exceeded branch quota",
            );
            return None;
        }
        let decl = self.files[key.file.0 as usize].ast.decl(key.decl).clone();
        let DeclKind::Fn(fdecl) = decl.kind else {
            return None;
        };
        let body_expr = fdecl.body?;

        // The call is memoized by its arguments coerced to the parameter
        // types, unless one reaches a `comptime var`, which can change between
        // calls; a constant's slot cannot.
        let mut env = BTreeMap::new();
        let (mut memo_args, mut has_slot_arg) = (Vec::with_capacity(args.len()), false);
        for (i, p) in fdecl.proto.params.iter().enumerate() {
            let Some(arg) = args.get(i).cloned() else {
                break;
            };
            let coerced = match p.ty {
                _ if let Some(ty) = self.signature_type(key, Some(i)) => {
                    self.coerce_comptime(site.file, site.span, arg, ty)
                }
                ParamType::Expr(te) => {
                    if let Some(pty) = self.eval_type_expr(key.file, key.container, &env, te) {
                        self.coerce_comptime(site.file, site.span, arg, pty)
                    } else {
                        arg
                    }
                }
                ParamType::Anytype => arg,
            };
            has_slot_arg |= coerced.val.refs_comptime_var(&self.heap);
            memo_args.push((coerced.ty, coerced.val.to_key()));
            if let Some(ref pname) = p.name {
                env.insert(pname.clone(), LocalSlot::Const(coerced));
            }
        }
        let memo_key = (key.clone(), memo_args);
        if !has_slot_arg && let Some(cached) = self.comptime_fn_memo.get(&memo_key).cloned() {
            return Some(cached);
        }
        let diags = self.reports;
        let inferred = self
            .infers_error_set(key.file, fdecl.proto.ret_ty)
            .then(|| {
                // Inference may analyze a runtime body. An inline argument
                // pointing into this frame must then be a runtime parameter.
                let specs: Vec<_> = (args.iter())
                    .enumerate()
                    .map(|(i, a)| {
                        let known = !a.val.holds_runtime()
                            && (!a.val.refs_comptime_var(&self.heap)
                                || fdecl.proto.params.get(i).is_some_and(|p| p.is_comptime)
                                || self.comptime_only(a.ty));
                        (a.ty, known.then(|| a.clone()))
                    })
                    .collect();
                let (_, _, memo) = self.instance_params(key, &fdecl.proto, &specs, site)?;
                Some(self.inferred_error_set(&memo, &specs))
            });
        let ret_ty = self.instance_return_type(key, &env, fdecl.proto.ret_ty, inferred.flatten());
        if self.reports > diags {
            return None;
        }
        // The fields of the result type are resolved to tell.
        let ret_comptime_only = ret_ty.is_some_and(|t| self.comptime_only(t));
        // An @TypeOf operand is analyzed, not evaluated: only a call whose
        // result has no run-time representation runs.
        if self.typeof_operand
            && let Some(rt) = ret_ty
            && (!ret_comptime_only || args.iter().any(|a| a.val.holds_runtime()))
        {
            return Some(TypedComptime::new(rt, ComptimeVal::RuntimeValue));
        }
        // In a run-time context a call to a function that is not `inline` is a
        // run-time call unless its result type is comptime-only.
        let inline = site.inline || self.is_inline_fn(key);
        if self.folding_runtime && ret_ty.is_some() && !ret_comptime_only && !inline {
            return None;
        }
        let mut frame = EvalFrame::new(&env);
        frame.ret_ty = ret_ty;
        let fn_name = fdecl.proto.name.as_deref().unwrap_or_default();
        frame.type_name = self.fn_type_name(key.container, fn_name, args);
        // A call returning a comptime-only type is comptime wherever it is made.
        let comptime = !self.folding_runtime || ret_comptime_only;
        let flow = self.comptime_scope(comptime, |s| {
            s.eval_expr_flow(key.file, key.container, &mut frame, body_expr, ret_ty)
        });
        let result = match flow {
            EvalFlow::Return(v) | EvalFlow::Value(v) => {
                let v = if let Some(rt) = ret_ty {
                    self.coerce_comptime(site.file, site.span, v, rt)
                } else {
                    v
                };
                Some(v)
            }
            _ => None,
        };
        // Cache pure type-returning or non-mutating results (especially `fn(...) type`).
        if !has_slot_arg
            && self.reports == diags
            && let Some(ref res) = result
            && (ret_ty == Some(TypeId::TYPE) || res.ty == TypeId::TYPE)
        {
            self.comptime_fn_memo.insert(memo_key, res.clone());
        }
        result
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
                self.types.intern_error_union(e_ty, p_ty)
            }
            ExprKind::InferredErrorUnion(payload) => {
                let p_ty = self.eval_type_expr(file, cid, env, payload)?;
                self.types.intern_error_union(TypeId::ANYERROR, p_ty)
            }
            ExprKind::FnType(proto) => {
                let fn_ty = self.resolve_fn_proto_type(file, cid, env, &proto, None)?;
                self.check_extern_fn_type(file, &proto, fn_ty);
                fn_ty
            }
            ExprKind::AnyFrameType(_) => TypeId::USIZE,
            ExprKind::Container { .. } => self.instantiate_container(file, cid, env, expr_id),
            _ => return None,
        })
    }

    pub(crate) fn eval_expr_flow(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr_id: ExprId,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        self.eval_flow_in(file, cid, frame, expr_id, target_ty, false)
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
        target_ty: Option<TypeId>,
        is_statement: bool,
    ) -> EvalFlow {
        let outer = self.comptime_stop.take();
        let flow = self.eval_expr_kind(file, cid, frame, expr_id, target_ty, is_statement);
        match flow {
            EvalFlow::Err if self.comptime_stop.is_none() => {
                let span = self.files[file.0 as usize].ast.expr(expr_id).span;
                self.comptime_stop = Some((file, span));
            }
            EvalFlow::Err => {}
            _ => self.comptime_stop = outer,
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
                        bytes,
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
        target_ty: Option<TypeId>,
        is_statement: bool,
    ) -> EvalFlow {
        let expr = self.files[file.0 as usize].ast.expr(expr_id).clone();
        let span = expr.span;

        match expr.kind {
            kind @ (ExprKind::IntLit(_)
            | ExprKind::BigIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::EnumLiteral(_)) => self.eval_literal(file, span, kind, target_ty),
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
            ExprKind::Comptime(inner) => {
                self.full_comptime_scope(|s| s.eval_expr_flow(file, cid, frame, inner, target_ty))
            }
            ExprKind::NoSuspend(inner) => self.eval_expr_flow(file, cid, frame, inner, target_ty),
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
                        EvalFlow::Return(TypedComptime::new(
                            TypeId::ANYERROR,
                            ComptimeVal::Error(code),
                        ))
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
            ExprKind::Binary { op, lhs, rhs } => {
                self.eval_binary_expr(EvalSite { file, cid, span }, frame, op, lhs, rhs, target_ty)
            }
            ExprKind::Field {
                base,
                name,
                name_at,
            } => {
                let base_val = match self.eval_expr_flow(file, cid, frame, base, None) {
                    EvalFlow::Value(v) => v,
                    other => return other,
                };
                let ty = base_val.ty;
                match self.eval_comptime_field_access(file, cid, base_val, &name, span) {
                    Some(v) => EvalFlow::Value(v),
                    None => {
                        self.report_missing_field(file, name_at, ty, &name);
                        EvalFlow::Err
                    }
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
            ExprKind::Index { base, index } => {
                let base_val = match self.eval_expr_flow(file, cid, frame, base, None) {
                    EvalFlow::Value(v) => v,
                    other => return other,
                };
                let idx_val = match self.eval_usize_operand(file, cid, frame, index) {
                    EvalFlow::Value(v) => v,
                    other => return other,
                };
                // A run-time index selects an element known only at run time.
                if matches!(idx_val.val, ComptimeVal::RuntimeValue) {
                    let unknown = TypedComptime::new(base_val.ty, ComptimeVal::RuntimeValue);
                    return match self.eval_comptime_index(file, span, unknown, 0) {
                        EvalFlow::Value(v) => {
                            EvalFlow::Value(TypedComptime::new(v.ty, ComptimeVal::RuntimeValue))
                        }
                        other => other,
                    };
                }
                let Some(idx) = idx_val.as_usize() else {
                    return EvalFlow::Err;
                };
                self.eval_comptime_index(file, span, base_val, idx)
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
                self.comptime_blocks.push((label.name.clone(), target_ty));
                let flow = self.eval_comptime_block(file, cid, frame, Some(&label.name), &stmts);
                self.comptime_blocks.pop();
                flow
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
                file,
                cid,
                frame,
                cond,
                capture.as_ref(),
                then_expr,
                else_capture.as_ref(),
                else_expr,
                target_ty,
                false,
            ),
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
                target_ty,
            ),
            ExprKind::Return(val_expr) => {
                let ret_target = frame.ret_ty;
                if let (Some(e), Some(name)) = (val_expr, frame.type_name.clone()) {
                    self.name_container(file, e, name);
                }
                let v = match val_expr {
                    Some(e) => match self.eval_expr_flow(file, cid, frame, e, ret_target) {
                        EvalFlow::Value(v) => v,
                        other => return other,
                    },
                    None => TypedComptime::new(TypeId::VOID, ComptimeVal::Void),
                };
                EvalFlow::Return(v)
            }
            ExprKind::Break { label, value } => {
                let block = (self.comptime_blocks.iter())
                    .rfind(|(l, _)| label.as_deref() == Some(l.as_str()));
                let result_ty = block.and_then(|&(_, t)| t);
                let v = match value {
                    Some(e) => match self.eval_expr_flow(file, cid, frame, e, result_ty) {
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
                let v = match value {
                    Some(e) => match self.eval_expr_flow(file, cid, frame, e, operand_ty) {
                        EvalFlow::Value(v) => Some(v),
                        other => return other,
                    },
                    None => None,
                };
                if let (Some(i), Some(e)) = (at, value) {
                    let place = self.operand_place(file, cid, frame, e);
                    self.comptime_switches[i].place = place;
                }
                EvalFlow::Continue { label, value: v }
            }
            // These run only at run time: an `@TypeOf` operand has their type.
            ExprKind::Asm(asm) if self.typeof_operand => {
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
            ExprKind::Suspend(_) | ExprKind::Resume(_) if self.typeof_operand => {
                EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::RuntimeValue))
            }
            ExprKind::Asm(_) | ExprKind::Suspend(_) | ExprKind::Resume(_) => EvalFlow::Err,
        }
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
        let sent = sentinel.and_then(|s| match self.eval_expr_flow(file, cid, frame, s, None) {
            EvalFlow::Value(v) => Some((file, self.files[file.0 as usize].ast.expr(s).span, v)),
            _ => None,
        });
        if let Some((slot, path, bty, attrs)) = self.resolve_place(file, cid, frame, base, true)
            && matches!(self.types.get(bty), TypeKind::Array(_))
        {
            let ptr_ty = self.types.place_ptr(bty, attrs);
            let ptr = ComptimePtr::Slot {
                slot,
                path,
                offset: 0,
            };
            let at = TypedComptime::new(ptr_ty, ComptimeVal::Ptr(ptr));
            return self.eval_comptime_slice(at, lo_known, hi, sent, None);
        }
        // A global array is sliced through its address, which is comptime-known.
        if let Some((id, offset, gty, attrs)) =
            self.resolve_comptime_global_lvalue(file, cid, frame, base)
            && matches!(self.types.get(gty), TypeKind::Array(_))
        {
            let ptr_ty = self.types.place_ptr(gty, attrs);
            let at = TypedComptime::new(ptr_ty, self.global_addr(id, offset));
            return self.eval_comptime_slice(at, lo_known, hi, sent, None);
        }
        let base_val = match self.eval_expr_flow(file, cid, frame, base, None) {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        let place = (self.in_runtime_local(file, frame, base))
            .then(|| self.runtime_place_attrs(file, cid, frame, base));
        self.eval_comptime_slice(base_val, lo_known, hi, sent, place)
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
                let pty = match self.types.get(val.ty) {
                    TypeKind::ErrorUnion { payload, .. } => *payload,
                    _ => val.ty,
                };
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
        let base_val = match self.eval_expr_flow(file, cid, frame, base, None) {
            EvalFlow::Value(v) => v,
            other => return other,
        };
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
                return EvalFlow::Value(TypedComptime::new(arr_ty, ComptimeVal::Bytes(bytes)));
            }
            if let Some(elems) = self.extract_val_list(&base_val.val) {
                return EvalFlow::Value(TypedComptime::new(arr_ty, ComptimeVal::Array(elems)));
            }
            return EvalFlow::Err;
        }
        let child_ty = match self.types.get(base_val.ty) {
            TypeKind::Pointer(p) => p.child,
            _ => base_val.ty,
        };
        if self.typeof_operand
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

    /// `@call` at comptime: the call it stands for, over the argument tuple's
    /// value. At comptime `.always_tail` makes a plain call, and
    /// `.never_inline` and `.never_tail` are errors; while run-time code is
    /// folded, a modifier not yet known evaluates it as a plain call.
    fn eval_call_builtin(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        args: [ExprId; 3],
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let EvalSite { file, cid, span } = site;
        let at = self.files[file.0 as usize].ast.expr(args[0]).span;
        let opt = super::options::CALL_MODIFIER;
        let m = match self.builtin_option((file, cid), frame, args[0], opt, false) {
            Operand::Known(cv) => match self.call_modifier(file, at, &cv) {
                Some(CallModifier::NeverInline | CallModifier::NeverTail)
                    if !self.folding_runtime =>
                {
                    let name = self.enum_tag_name(&cv).unwrap_or_default();
                    let msg = format!("unable to perform '{name}' call at compile-time");
                    self.err(file, at, msg);
                    return EvalFlow::Err;
                }
                Some(m @ (CallModifier::CompileTime | CallModifier::AlwaysInline)) => m,
                Some(_) => CallModifier::Auto,
                None => return EvalFlow::Err,
            },
            Operand::Runtime => CallModifier::Auto,
            Operand::Failed => return EvalFlow::Err,
        };
        if self.tuple_literal_elems(file, args[2]).is_some() {
            let node = self.call_builtin_node(file, (args, span.start), 0, false, m);
            return self.eval_expr_flow(file, cid, frame, node, target_ty);
        }
        let tv = match self.eval_expr_flow(file, cid, frame, args[2], None) {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        let len = match self.types.get(tv.ty) {
            TypeKind::Struct(s) if s.is_tuple => s.fields.len(),
            _ => {
                let name = self.types.type_name(tv.ty);
                self.err(
                    file,
                    span,
                    format!("`@call` takes an argument tuple, not `{name}`"),
                );
                return EvalFlow::Err;
            }
        };
        frame.push_scope();
        frame.insert(String::from(super::CALL_ARGS), LocalSlot::Const(tv));
        let node = self.call_builtin_node(file, (args, span.start), len, true, m);
        let flow = self.eval_expr_flow(file, cid, frame, node, target_ty);
        frame.pop_scope();
        flow
    }

    fn eval_builtin_call(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let EvalSite { file, cid, span } = site;
        if name == "call"
            && let &[modifier, callee, tuple] = args
        {
            return self.eval_call_builtin(site, frame, [modifier, callee, tuple], target_ty);
        }
        if matches!(name, "memcpy" | "memmove") && args.len() >= 2 {
            let dst = match self.eval_expr_flow(file, cid, frame, args[0], None) {
                EvalFlow::Value(v) => v,
                other => return other,
            };
            let src = match self.eval_expr_flow(file, cid, frame, args[1], None) {
                EvalFlow::Value(v) => v,
                other => return other,
            };
            self.exec_comptime_memcpy(&dst, &src);
            return EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void));
        }
        if name == "memset" && args.len() >= 2 {
            let dst = match self.eval_expr_flow(file, cid, frame, args[0], None) {
                EvalFlow::Value(v) => v,
                other => return other,
            };
            let val = match self.eval_expr_flow(file, cid, frame, args[1], None) {
                EvalFlow::Value(v) => v,
                other => return other,
            };
            self.exec_comptime_memset(&dst, &val);
            return EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void));
        }
        let res =
            self.eval_comptime_builtin(EvalSite { file, cid, span }, frame, name, args, target_ty);
        match (frame.arg_flow.take(), res) {
            (Some(flow), _) => flow,
            (None, Some(v)) => EvalFlow::Value(v),
            (None, None) => EvalFlow::Err,
        }
    }

    /// A builtin's argument: a value, or `None` with any control transfer
    /// it performed left in `frame` for the builtin's caller.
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
        let span = self.files[file.0 as usize].ast.expr(expr).span;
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
        match self.eval_expr_flow(file, cid, frame, expr, target_ty) {
            EvalFlow::Value(v) if self.builtin_needs_values && !self.typeof_operand => {
                (!matches!(v.val, ComptimeVal::RuntimeValue)).then_some(v)
            }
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
        let span = self.files[file.0 as usize].ast.expr(expr).span;
        let val = self.checked_integer(file, span, v, TypeId::U32)?;
        u32::try_from(val.as_int()?).ok()
    }

    /// `&base[i]` with `base` a pointer into constant bytes: a pointer into
    /// the same bytes, which keeps its distance to the others into them.
    fn eval_addr_of_byte(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        operand: ExprId,
    ) -> Option<EvalFlow> {
        let ExprKind::Index { base, index } = self.files[file.0 as usize].ast.expr(operand).kind
        else {
            return None;
        };
        let EvalFlow::Value(b) = self.eval_expr_flow(file, cid, frame, base, None) else {
            return None;
        };
        let ComptimeVal::Ptr(ComptimePtr::Bytes {
            bytes,
            offset,
            nul_terminated,
            within,
        }) = b.val
        else {
            return None;
        };
        let TypeKind::Pointer(p) = self.types.get(b.ty).clone() else {
            return None;
        };
        let EvalFlow::Value(i) = self.eval_usize_operand(file, cid, frame, index) else {
            return None;
        };
        let i = i.as_usize()?;
        let elem = match self.types.get(p.child) {
            TypeKind::Array(a) => a.child,
            _ => p.child,
        };
        let ty = self.types.intern_one_ptr(elem, true);
        let ptr = ComptimePtr::Bytes {
            bytes,
            offset: offset.checked_add(i)?,
            nul_terminated,
            within,
        };
        Some(EvalFlow::Value(TypedComptime::new(
            ty,
            ComptimeVal::Ptr(ptr),
        )))
    }

    /// `&(place catch |e| rhs)` or `&(place orelse rhs)` with `place` in a
    /// comptime variable: a pointer to the payload there while it holds one,
    /// else to the handler's value, as Zig takes the operand by reference.
    fn eval_addr_of_unwrap(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        operand: ExprId,
    ) -> Option<EvalFlow> {
        let (lhs, capture, rhs) = match self.files[file.0 as usize].ast.expr(operand).kind.clone() {
            ExprKind::Catch { lhs, capture, rhs } => (lhs, capture.map(|c| c.name), rhs),
            ExprKind::Binary {
                op: BinaryOp::Orelse,
                lhs,
                rhs,
            } => (lhs, None, rhs),
            _ => return None,
        };
        let (slot, path, holder) = self.resolve_comptime_lvalue(file, cid, frame, lhs)?;
        let held = self.heap.read_path(&self.types, slot, &path)?;
        let (payload_ty, err_ty) = match self.types.get(holder) {
            TypeKind::ErrorUnion { payload, err } => (*payload, *err),
            TypeKind::Optional(c) => (*c, TypeId::ANYERROR),
            _ => return None,
        };
        let code = match held {
            ComptimeVal::ErrorUnion(Ok(_)) | ComptimeVal::Optional(Some(_)) => {
                let mut path = path;
                path.push(ComptimePathStep::Payload);
                let ptr = ComptimePtr::Slot {
                    slot,
                    path,
                    offset: 0,
                };
                let ty = self.types.intern_one_ptr(payload_ty, false);
                return Some(EvalFlow::Value(TypedComptime::new(
                    ty,
                    ComptimeVal::Ptr(ptr),
                )));
            }
            ComptimeVal::ErrorUnion(Err(code)) => Some(code),
            ComptimeVal::Optional(None) => None,
            _ => return None,
        };
        frame.push_scope();
        if let (Some(name), Some(code)) = (capture, code) {
            let e = TypedComptime::new(err_ty, ComptimeVal::Error(code));
            frame.insert(name, LocalSlot::Const(e));
        }
        let flow = self.eval_expr_flow(file, cid, frame, rhs, None);
        frame.pop_scope();
        Some(match flow {
            EvalFlow::Value(v) => {
                let ty = self.types.intern_one_ptr(v.ty, true);
                let ptr = ComptimePtr::Const {
                    val: Box::new(v.val),
                    ty: v.ty,
                };
                EvalFlow::Value(TypedComptime::new(ty, ComptimeVal::Ptr(ptr)))
            }
            other => other,
        })
    }

    /// The result type of the operand of `&` whose pointer has the result
    /// type `ptr_ty`, as Zig's `ref_coerced_ty`: the pointer's child, as an
    /// array for an anonymous list under a slice or many-item pointer. Under
    /// `*anyopaque` and `*[1]T` only an operand with no type of its own takes
    /// it; `ref_value_ty` decides for the others by their type.
    pub(super) fn ref_operand_ty(
        &mut self,
        file: FileId,
        operand: ExprId,
        ptr_ty: Option<TypeId>,
    ) -> Option<TypeId> {
        let mut t = ptr_ty?;
        while let TypeKind::Optional(c) | TypeKind::ErrorUnion { payload: c, .. } =
            self.types.get(t)
        {
            t = *c;
        }
        let TypeKind::Pointer(p) = self.types.get(t).clone() else {
            return None;
        };
        let kind = &self.files[file.0 as usize].ast.expr(operand).kind;
        let untyped = match kind {
            ExprKind::Init { ty: None, .. } | ExprKind::EnumLiteral(_) => true,
            ExprKind::BuiltinCall { name, .. } => super::builtins::cast_unwraps(name).is_some(),
            _ => false,
        };
        match kind {
            _ if p.size == PtrSize::One => match self.types.get(p.child) {
                TypeKind::AnyOpaque
                    if !untyped || matches!(kind, ExprKind::Init { ty: None, .. }) =>
                {
                    None
                }
                TypeKind::Array(a) if a.len == 1 && !untyped => None,
                _ => Some(p.child),
            },
            ExprKind::Init { ty: None, fields }
                if fields.iter().all(|f| matches!(f, InitField::Positional(_))) =>
            {
                let n = fields.len() as u64;
                Some(self.types.intern_array(n, p.child, p.sentinel))
            }
            _ => None,
        }
    }

    /// The type a value of type `val_ty` under `&` coerces to, as Zig's
    /// `coerce_ptr_elem_ty`: the child of the single-item pointer
    /// `ptr_ty`, unless it is `anyopaque`, or `[1]T` and `val_ty` is `T`,
    /// where the pointer coerces instead.
    pub(super) fn ref_value_ty(&self, ptr_ty: Option<TypeId>, val_ty: TypeId) -> Option<TypeId> {
        let mut t = ptr_ty?;
        while let TypeKind::Optional(c) | TypeKind::ErrorUnion { payload: c, .. } =
            self.types.get(t)
        {
            t = *c;
        }
        let child = match self.types.get(t) {
            TypeKind::Pointer(p) if p.size == PtrSize::One && p.child != val_ty => p.child,
            _ => return None,
        };
        match self.types.get(child) {
            TypeKind::AnyOpaque => None,
            TypeKind::Array(a) if a.len == 1 && a.child == val_ty => None,
            _ => Some(child),
        }
    }

    /// Taking an address within the current initializer must not first
    /// evaluate the base as a value.
    fn initializing_root(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &EvalFrame,
        mut expr: ExprId,
    ) -> Option<super::InitAddress> {
        if self.initializing.is_empty() {
            return None;
        }
        loop {
            match &self.files[file.0 as usize].ast.expr(expr).kind {
                ExprKind::Index { base, .. } | ExprKind::Field { base, .. } => expr = *base,
                ExprKind::Ident(name) if frame.lookup(name).is_none() => {
                    let name = name.clone();
                    let owner = self.declaring_container(cid, &name)?;
                    return self.initializing.get(&(owner, name)).copied();
                }
                _ => return None,
            }
        }
    }

    fn eval_addr_of(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        operand: ExprId,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        if let ExprKind::If {
            cond,
            capture,
            then_expr,
            else_capture,
            else_expr: Some(ee),
        } = self.files[file.0 as usize].ast.expr(operand).kind.clone()
        {
            return self.eval_comptime_if(
                file,
                cid,
                frame,
                cond,
                capture.as_ref(),
                then_expr,
                else_capture.as_ref(),
                Some(ee),
                target_ty,
                true,
            );
        }
        if let Some(flow) = self.eval_addr_of_unwrap(file, cid, frame, operand) {
            return flow;
        }
        let pending = self.initializing_root(file, cid, frame, operand);
        if pending.is_none()
            && let Some(flow) = self.eval_addr_of_byte(file, cid, frame, operand)
        {
            return flow;
        }
        if !matches!(pending, Some(super::InitAddress::Variable { .. }))
            && let Some((slot, path, elem_ty, attrs)) =
                self.resolve_place(file, cid, frame, operand, true)
        {
            let ptr_ty = self.types.place_ptr(elem_ty, attrs);
            return EvalFlow::Value(TypedComptime::new(
                ptr_ty,
                ComptimeVal::Ptr(ComptimePtr::Slot {
                    slot,
                    path,
                    offset: 0,
                }),
            ));
        }
        if let Some((id, offset, ty, attrs)) =
            self.resolve_comptime_global_lvalue(file, cid, frame, operand)
        {
            let gptr_ty = self.types.place_ptr(ty, attrs);
            return EvalFlow::Value(TypedComptime::new(gptr_ty, self.global_addr(id, offset)));
        }
        let inner_target = self.ref_operand_ty(file, operand, target_ty);
        // Immutable value address: `&const_expr`.
        let val = match self.eval_expr_flow(file, cid, frame, operand, inner_target) {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        // A place in a run-time local is at a run-time address, whatever is
        // known of its value.
        if self.in_runtime_local(file, frame, operand) {
            let attrs = self.runtime_place_attrs(file, cid, frame, operand);
            let ptr_ty = self.types.place_ptr(val.ty, attrs);
            return EvalFlow::Value(TypedComptime::new(ptr_ty, ComptimeVal::RuntimeValue));
        }
        if let ComptimeVal::ExternFn(id) = val.val {
            let ptr_ty = self.extern_fn_ptr_type(id, val.ty);
            return EvalFlow::Value(TypedComptime::new(
                ptr_ty,
                ComptimeVal::Ptr(ComptimePtr::ExternFn(id)),
            ));
        }
        if let ComptimeVal::FnTemplate(ref key) = val.val {
            let span = self.files[file.0 as usize].ast.expr(operand).span;
            if let Some(fid) = self.instantiate_concrete(key, CallSite::at(file, span)) {
                let ptr_ty = self.fn_ptr_type(fid);
                return EvalFlow::Value(TypedComptime::new(
                    ptr_ty,
                    ComptimeVal::Ptr(ComptimePtr::Fn(fid)),
                ));
            }
        }
        let span = self.files[file.0 as usize].ast.expr(operand).span;
        let val = match self.ref_value_ty(target_ty, val.ty).or(inner_target) {
            Some(it) if !matches!(val.val, ComptimeVal::RuntimeValue) => {
                self.coerce_comptime(file, span, val, it)
            }
            _ => val,
        };
        if matches!(val.val, ComptimeVal::RuntimeValue) {
            let attrs = self.runtime_place_attrs(file, cid, frame, operand);
            let ptr_ty = self.types.place_ptr(val.ty, attrs);
            return EvalFlow::Value(TypedComptime::new(ptr_ty, ComptimeVal::RuntimeValue));
        }
        let attrs = self.runtime_place_attrs(file, cid, frame, operand);
        let ptr_ty = (self.types).place_ptr(
            val.ty,
            PlaceAttrs {
                is_const: true,
                ..attrs
            },
        );
        EvalFlow::Value(TypedComptime::new(
            ptr_ty,
            ComptimeVal::Ptr(ComptimePtr::Const {
                val: Box::new(val.val),
                ty: val.ty,
            }),
        ))
    }

    /// Whether the place `e` is a run-time local or a field, element or
    /// payload of one: a local the env binds `&name` for.
    fn in_runtime_local(&self, file: FileId, frame: &EvalFrame, mut e: ExprId) -> bool {
        loop {
            match &self.files[file.0 as usize].ast.expr(e).kind {
                ExprKind::Field { base, .. }
                | ExprKind::Index { base, .. }
                | ExprKind::UnwrapOptional(base)
                | ExprKind::Try(base) => e = *base,
                ExprKind::Ident(n) => return frame.lookup(&format!("&{n}")).is_some(),
                _ => return false,
            }
        }
    }

    /// What `&place` takes from the run-time place `e`: a run-time local
    /// `x` from the type the env binds to `&x`, anything else as the
    /// checker's `place_attrs` does. A temporary gives a constant.
    fn runtime_place_attrs(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        e: ExprId,
    ) -> PlaceAttrs {
        let temp = PlaceAttrs {
            is_const: true,
            ..Default::default()
        };
        let ty_of = |s: &mut Self, frame: &mut EvalFrame, x: ExprId| match s
            .eval_expr_flow(file, cid, frame, x, None)
        {
            EvalFlow::Value(v) => Some(v.ty),
            _ => None,
        };
        match self.files[file.0 as usize].ast.expr(e).kind.clone() {
            ExprKind::Ident(n) => match frame.lookup(&format!("&{n}")) {
                Some(LocalSlot::Const(p)) => self.types.pointee_place(p.ty).unwrap_or(temp),
                _ => temp,
            },
            ExprKind::Deref(p) => (ty_of(self, frame, p))
                .and_then(|t| self.types.pointee_place(t))
                .unwrap_or_default(),
            ExprKind::Field { base, name, .. } => {
                let Some(bt) = ty_of(self, frame, base) else {
                    return temp;
                };
                let (holder, b) = match self.types.get(bt) {
                    TypeKind::Pointer(p) if p.size == PtrSize::One => {
                        (p.child, self.types.pointee_place(bt).unwrap_or_default())
                    }
                    _ => (bt, self.runtime_place_attrs(file, cid, frame, base)),
                };
                self.ensure_fields(holder);
                let idx = match self.types.get(holder) {
                    TypeKind::Struct(s) => s.fields.iter().position(|f| f.name == name),
                    TypeKind::Union(u) => u.fields.iter().position(|f| f.name == name),
                    _ => None,
                };
                idx.map_or(b, |i| self.types.field_place(b, holder, i))
            }
            ExprKind::Index { base, index } => {
                let Some(bt) = ty_of(self, frame, base) else {
                    return temp;
                };
                // A tuple's index names a field, through a pointer to it too.
                let holder = match self.types.get(bt) {
                    TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
                    _ => bt,
                };
                if matches!(self.types.get(holder), TypeKind::Struct(s) if s.is_tuple) {
                    let b = match self.types.pointee_place(bt) {
                        Some(b) => b,
                        None => self.runtime_place_attrs(file, cid, frame, base),
                    };
                    let i = match self.eval_usize_operand(file, cid, frame, index) {
                        EvalFlow::Value(v) => v.as_usize(),
                        _ => None,
                    };
                    return i.map_or(b, |i| self.types.field_place(b, holder, i));
                }
                let elem = match self.types.get(bt).clone() {
                    TypeKind::Array(a) => a.child,
                    TypeKind::Vector(v) => v.child,
                    TypeKind::Pointer(p) => match self.types.get(p.child) {
                        TypeKind::Array(a) if p.size == PtrSize::One => a.child,
                        _ => p.child,
                    },
                    _ => return temp,
                };
                let index = match self.eval_usize_operand(file, cid, frame, index) {
                    EvalFlow::Value(v) => v.as_usize().map(|i| i as u64),
                    _ => None,
                };
                let b = match self.types.pointee_place(bt) {
                    Some(b) => b,
                    None => self.runtime_place_attrs(file, cid, frame, base),
                };
                self.types.elem_place(b, elem, index)
            }
            ExprKind::UnwrapOptional(b) | ExprKind::Try(b) => {
                self.runtime_place_attrs(file, cid, frame, b)
            }
            _ => temp,
        }
    }

    /// Reports an optional or error union condition `cv` of `cond` that
    /// only the run time knows; a `bool` one `comptime_cond` reports.
    fn runtime_cond(&mut self, file: FileId, cond: ExprId, cv: &TypedComptime) -> bool {
        let unknown = matches!(cv.val, ComptimeVal::RuntimeValue)
            && !matches!(self.types.get(cv.ty), TypeKind::Bool);
        if unknown {
            let span = self.files[file.0 as usize].ast.expr(cond).span;
            self.err(file, span, "unable to resolve comptime value");
        }
        unknown
    }

    /// The address of global `id` at `offset`. A `threadlocal` variable's is
    /// run-time known, as Zig's Sema takes it with a run-time instruction.
    fn global_addr(&self, id: GlobalId, offset: i64) -> ComptimeVal {
        match self.hir_globals.get(id.0 as usize) {
            Some(g) if g.is_threadlocal => ComptimeVal::RuntimeValue,
            _ => ComptimeVal::Ptr(ComptimePtr::Global { id, offset }),
        }
    }

    fn resolve_comptime_global_lvalue(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr_id: ExprId,
    ) -> Option<(GlobalId, i64, TypeId, PlaceAttrs)> {
        let expr = self.files[file.0 as usize].ast.expr(expr_id).clone();
        let global = |s: &Self, id: GlobalId, is_const| PlaceAttrs {
            is_const,
            align: s.hir_globals.get(id.0 as usize).and_then(|g| g.align),
            ..Default::default()
        };
        match expr.kind {
            ExprKind::Ident(name) => {
                if frame.lookup(&name).is_some()
                    || self.bare_primitive(file, expr_id, &name).is_some()
                {
                    return None;
                }
                let owner = self.declaring_container(cid, &name)?;
                if let Some(DeclBinding::Global { id, ty, is_const }) =
                    self.global_place(owner, &name)
                {
                    return Some((id, 0, ty, global(self, id, is_const)));
                }
                None
            }
            ExprKind::Field { base, name, .. } => {
                if let Some((id, off, base_ty, attrs)) =
                    self.resolve_comptime_global_lvalue(file, cid, frame, base)
                {
                    if let TypeKind::Struct(s) = self.types.get(base_ty).clone()
                        && let Some(i) = s.fields.iter().position(|f| f.name == name)
                    {
                        let (f_off, f_ty) = (s.fields[i].offset, s.fields[i].ty);
                        let attrs = self.types.field_place(attrs, base_ty, i);
                        return Some((id, off + f_off as i64, f_ty, attrs));
                    }
                    return None;
                }
                if let EvalFlow::Value(bv) = self.eval_expr_flow(file, cid, frame, base, None)
                    && bv.ty == TypeId::TYPE
                    && let Some(target_t) = bv.val.as_type()
                    && let Some(tcid) = self.types.container_id_of(target_t)
                {
                    self.ensure_container_fields(tcid);
                    if let Some(DeclBinding::Global { id, ty, is_const }) =
                        self.global_place(tcid, &name)
                    {
                        return Some((id, 0, ty, global(self, id, is_const)));
                    }
                }
                None
            }
            ExprKind::Index { base, index } => {
                let (id, off, base_ty, attrs) =
                    self.resolve_comptime_global_lvalue(file, cid, frame, base)?;
                let elem_ty = match self.types.get(base_ty) {
                    TypeKind::Array(a) => a.child,
                    _ => return None,
                };
                let EvalFlow::Value(iv) = self.eval_usize_operand(file, cid, frame, index) else {
                    return None;
                };
                let idx = iv.as_usize()? as u64;
                let delta = i64::try_from(idx.checked_mul(self.size_of(elem_ty))?).ok()?;
                let attrs = self.types.elem_place(attrs, elem_ty, Some(idx));
                Some((id, off.checked_add(delta)?, elem_ty, attrs))
            }
            _ => None,
        }
    }

    /// Field `name` of the `ty` held at `slot`/`path`: its index and type. A
    /// union's field is a place only while it is the active one.
    fn field_step(
        &mut self,
        ty: TypeId,
        name: &str,
        slot: u32,
        path: &[ComptimePathStep],
    ) -> Option<(usize, TypeId)> {
        self.ensure_fields(ty);
        match self.types.get(ty) {
            TypeKind::Struct(s) => s
                .fields
                .iter()
                .position(|f| f.name == name)
                .map(|i| (i, s.fields[i].ty)),
            // A slice's `ptr` and `len` are its fields 0 and 1.
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => match name {
                "ptr" => {
                    let many = PtrTypeInfo {
                        size: PtrSize::Many,
                        ..p.clone()
                    };
                    Some((0, self.types.intern_ptr(many)))
                }
                "len" => Some((1, TypeId::USIZE)),
                _ => None,
            },
            TypeKind::Union(u) => {
                let i = u.fields.iter().position(|f| f.name == name)?;
                let (fty, layout) = (u.fields[i].ty, u.layout);
                let cur = self.heap.read_path(&self.types, slot, path)?;
                let ComptimeVal::Union { field_idx, .. } = cur else {
                    return None;
                };
                if field_idx == i {
                    return Some((i, fty));
                }
                // A store through an inactive field of a packed or extern
                // union as wide as the union writes all of its bits.
                let full = match layout {
                    ContainerLayout::Packed => self.bit_size_of(fty) == self.bit_size_of(ty),
                    ContainerLayout::Extern => self.size_of(fty) == self.size_of(ty),
                    ContainerLayout::Auto => false,
                };
                let payload = self.reinterpret_union_field(ty, &cur, i).filter(|_| full)?;
                let as_field = ComptimeVal::Union {
                    field_idx: i,
                    payload: Box::new(payload),
                };
                self.heap
                    .write_path(&self.types, slot, path, as_field)
                    .then_some((i, fty))
            }
            _ => None,
        }
    }

    /// The type of field `idx` of `ty` when `ty` is a tuple and the field
    /// has storage.
    fn tuple_field_place(&mut self, ty: TypeId, idx: usize) -> Option<TypeId> {
        self.ensure_type_laid_out(ty);
        match self.types.get(ty) {
            TypeKind::Struct(s) if s.is_tuple => {
                let f = s.fields.get(idx)?;
                (!f.is_comptime).then_some(f.ty)
            }
            _ => None,
        }
    }

    /// Element `idx` of what the pointer `p` at `slot`/`path`/`offset`
    /// points to: a field of a tuple it points to, else an element.
    fn elem_of_slot_ptr(
        &mut self,
        p: &PtrTypeInfo,
        slot: u32,
        mut path: Vec<ComptimePathStep>,
        offset: usize,
        idx: usize,
    ) -> Option<SlotPlace> {
        if p.size == PtrSize::One
            && let Some(fty) = self.tuple_field_place(p.child, idx)
        {
            if offset > 0 {
                path.push(ComptimePathStep::Index(offset));
            }
            path.push(ComptimePathStep::Field(idx));
            let attrs = self.types.field_place(p.pointee(), p.child, idx);
            return Some((slot, path, fty, attrs));
        }
        let child = match self.types.get(p.child) {
            TypeKind::Array(a) if p.size == PtrSize::One => a.child,
            TypeKind::Vector(v) if p.size == PtrSize::One => v.child,
            _ => p.child,
        };
        path.push(ComptimePathStep::Index(offset.checked_add(idx)?));
        let attrs = self.types.elem_place(p.pointee(), child, Some(idx as u64));
        Some((slot, path, child, attrs))
    }

    /// The value of `&seq[idx]` for `seq`, a comptime pointer or slice into a
    /// slot or a global, typed `ptr_ty`.
    pub(crate) fn seq_elem_ptr(
        &mut self,
        seq: &TypedComptime,
        idx: usize,
        ptr_ty: TypeId,
    ) -> Option<TypedComptime> {
        let TypeKind::Pointer(p) = self.types.get(seq.ty).clone() else {
            return None;
        };
        let ptr = match &seq.val {
            ComptimeVal::Ptr(ptr) | ComptimeVal::Slice { ptr, .. } => ptr,
            _ => return None,
        };
        let val = match ptr {
            ComptimePtr::Slot { slot, path, offset } => {
                let (slot, path, ..) =
                    self.elem_of_slot_ptr(&p, *slot, path.clone(), *offset, idx)?;
                ComptimePtr::Slot {
                    slot,
                    path,
                    offset: 0,
                }
            }
            ComptimePtr::Global { id, offset } => {
                let elem = match self.types.get(p.child) {
                    TypeKind::Array(a) if p.size == PtrSize::One => a.child,
                    _ => p.child,
                };
                let at = offset + (idx as i64) * self.size_of(elem) as i64;
                ComptimePtr::Global {
                    id: *id,
                    offset: at,
                }
            }
            _ => return None,
        };
        Some(TypedComptime::new(ptr_ty, ComptimeVal::Ptr(val)))
    }

    /// The comptime variable place `expr_id` names that a store may write: a
    /// slot, a path in it and the place's type.
    fn resolve_comptime_lvalue(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr_id: ExprId,
    ) -> Option<(u32, Vec<ComptimePathStep>, TypeId)> {
        let (slot, path, ty, attrs) = self.resolve_var_place(file, cid, frame, expr_id)?;
        (!attrs.is_const).then_some((slot, path, ty))
    }

    /// The place `expr_id` names in a comptime variable, whatever the
    /// qualifiers the pointers it is reached through give it.
    fn resolve_var_place(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr_id: ExprId,
    ) -> Option<SlotPlace> {
        let place = self.resolve_place(file, cid, frame, expr_id, false)?;
        (!self.heap.is_const(place.0)).then_some(place)
    }

    /// The place a store to `lhs` writes, or the error that it has none: a
    /// constant, or a place in no comptime variable.
    fn comptime_store_place(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        lhs: ExprId,
    ) -> Option<(u32, Vec<ComptimePathStep>, TypeId)> {
        if let Some(place) = self.resolve_comptime_lvalue(file, cid, frame, lhs) {
            return Some(place);
        }
        let span = self.files[file.0 as usize].ast.expr(lhs).span;
        let msg = match self.resolve_place(file, cid, frame, lhs, true) {
            Some((.., attrs)) if attrs.is_const => "cannot assign to constant",
            _ => "unable to evaluate comptime expression: store to a runtime value",
        };
        self.err(file, span, msg);
        None
    }

    /// The place of the container-level constant `name` of `owner`.
    fn decl_const_place(&mut self, owner: ContainerId, name: &str) -> Option<SlotPlace> {
        if self.containers[owner.0 as usize].resolving.contains(name) {
            let key = (owner, name.into());
            match self.initializing.get(&key).copied() {
                Some(super::InitAddress::Variable { .. }) => return None,
                Some(super::InitAddress::Constant { ty, align }) => {
                    let slot = *self
                        .decl_const_slots
                        .entry(key)
                        .or_insert_with(|| self.heap.alloc_const(ty, ComptimeVal::RuntimeValue));
                    if let Some(a) = align {
                        self.heap.set_align(slot, a);
                    }
                    return Some((slot, Vec::new(), ty, self.slot_attrs(slot)));
                }
                None => {}
            }
        }
        match self.resolve_container_decl(owner, name)? {
            DeclBinding::Comptime(v) => {
                let slot = self.decl_const_slot(owner, name, &v)?;
                Some((slot, Vec::new(), v.ty, self.slot_attrs(slot)))
            }
            _ => None,
        }
    }

    /// The comptime place of the field `name` of the place or pointer `base`.
    fn field_place(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        base: ExprId,
        name: &str,
        consts: bool,
    ) -> Option<SlotPlace> {
        if let Some((slot, mut path, mut bty, attrs)) =
            self.resolve_place(file, cid, frame, base, consts)
        {
            if let TypeKind::Pointer(p) = self.types.get(bty).clone()
                && p.size == PtrSize::One
            {
                if let Some(ComptimeVal::Ptr(ComptimePtr::Slot {
                    slot: pslot,
                    path: mut npath,
                    offset,
                })) = self.heap.read_path(&self.types, slot, &path)
                {
                    if offset > 0 {
                        npath.push(ComptimePathStep::Index(offset));
                    }
                    bty = p.child;
                    let (idx, fty) = self.field_step(bty, name, pslot, &npath)?;
                    npath.push(ComptimePathStep::Field(idx));
                    let attrs = self.types.field_place(p.pointee(), bty, idx);
                    return Some((pslot, npath, fty, attrs));
                }
                return None;
            }
            let (idx, fty) = self.field_step(bty, name, slot, &path)?;
            path.push(ComptimePathStep::Field(idx));
            let attrs = self.types.field_place(attrs, bty, idx);
            return Some((slot, path, fty, attrs));
        }
        // Field write through a const pointer pointing to a mutable slot (e.g. `self: *Self`).
        let base_v = match self.eval_expr_flow(file, cid, frame, base, None) {
            EvalFlow::Value(v) => v,
            _ => return None,
        };
        if consts
            && let Some(t) = base_v.val.as_type()
            && let Some(owner) = self.types.container_id_of(t)
        {
            return self.decl_const_place(owner, name);
        }
        if consts
            && matches!(
                self.types.get(base_v.ty),
                TypeKind::Struct(_) | TypeKind::Union(_)
            )
            && let Some(slot) = self.value_slot(file, frame, base, &base_v)
        {
            let (idx, fty) = self.field_step(base_v.ty, name, slot, &[])?;
            let attrs = (self.types).field_place(self.slot_attrs(slot), base_v.ty, idx);
            return Some((slot, vec![ComptimePathStep::Field(idx)], fty, attrs));
        }
        if let TypeKind::Pointer(p) = self.types.get(base_v.ty).clone()
            && p.size == PtrSize::One
            && let ComptimeVal::Ptr(ComptimePtr::Slot {
                slot: pslot,
                path: mut npath,
                offset,
            }) = base_v.val
        {
            if offset > 0 {
                npath.push(ComptimePathStep::Index(offset));
            }
            let (idx, fty) = self.field_step(p.child, name, pslot, &npath)?;
            npath.push(ComptimePathStep::Field(idx));
            let attrs = self.types.field_place(p.pointee(), p.child, idx);
            return Some((pslot, npath, fty, attrs));
        }
        None
    }

    /// The comptime place `expr_id` names, in a comptime variable or, with
    /// `consts`, in a constant, whose slot holds it for its address.
    fn resolve_place(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr_id: ExprId,
        consts: bool,
    ) -> Option<SlotPlace> {
        let expr = self.files[file.0 as usize].ast.expr(expr_id).clone();
        let root =
            |s: &Self, slot: u32, ty: TypeId| Some((slot, Vec::new(), ty, s.slot_attrs(slot)));
        match expr.kind {
            ExprKind::Ident(name) if self.bare_primitive(file, expr_id, &name).is_some() => None,
            ExprKind::Ident(name) => match frame.lookup(&name) {
                Some(LocalSlot::Var { slot, ty }) => root(self, slot, ty),
                _ if !consts => None,
                // A run-time local's address is a run-time value.
                Some(LocalSlot::Const(_)) if frame.lookup(&format!("&{name}")).is_some() => None,
                Some(LocalSlot::Const(v)) => {
                    let slot = self.const_slot(&v)?;
                    root(self, slot, v.ty)
                }
                None => match self.declaring_container(cid, &name) {
                    Some(owner) => self.decl_const_place(owner, &name),
                    None => match self.lookup_lexical(cid, &name)? {
                        DeclBinding::Comptime(v) => {
                            let slot = self.const_slot(&v)?;
                            root(self, slot, v.ty)
                        }
                        _ => None,
                    },
                },
            },
            ExprKind::Deref(inner) => {
                let v = match self.eval_expr_flow(file, cid, frame, inner, None) {
                    EvalFlow::Value(v) => v,
                    _ => return None,
                };
                let child = match self.types.get(v.ty).clone() {
                    TypeKind::Pointer(p) if p.size == PtrSize::Slice => match &v.val {
                        ComptimeVal::Slice { len, .. } => {
                            self.types.intern_array(*len as u64, p.child, p.sentinel)
                        }
                        _ => return None,
                    },
                    TypeKind::Pointer(p) => p.child,
                    _ => return None,
                };
                match v.val {
                    ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset })
                    | ComptimeVal::Slice {
                        ptr: ComptimePtr::Slot { slot, path, offset },
                        ..
                    } => {
                        let mut path = path;
                        // A pointer to an array within a larger array names a range of it.
                        let held = self.heap.read_path(&self.types, slot, &path);
                        let held_len = held.as_ref().and_then(|h| match h {
                            ComptimeVal::Array(v) => Some(v.len()),
                            ComptimeVal::Bytes(b) => Some(b.len()),
                            _ => None,
                        });
                        match self.types.get(child) {
                            TypeKind::Array(a)
                                if offset > 0 || held_len != Some(a.len as usize) =>
                            {
                                let len = a.len as usize;
                                path.push(ComptimePathStep::Range { start: offset, len });
                            }
                            _ if offset > 0 => path.push(ComptimePathStep::Index(offset)),
                            _ => {}
                        }
                        Some((slot, path, child, self.types.pointee_place(v.ty)?))
                    }
                    _ => None,
                }
            }
            ExprKind::Try(inner) | ExprKind::UnwrapOptional(inner) => {
                let (slot, mut path, ty, attrs) =
                    self.resolve_place(file, cid, frame, inner, consts)?;
                let payload = match self.types.get(ty) {
                    TypeKind::Optional(c) => *c,
                    TypeKind::ErrorUnion { payload, .. } => *payload,
                    _ => return None,
                };
                match self.heap.read_path(&self.types, slot, &path)? {
                    ComptimeVal::Optional(Some(_)) | ComptimeVal::ErrorUnion(Ok(_)) => {}
                    _ => return None,
                }
                path.push(ComptimePathStep::Payload);
                let attrs = PlaceAttrs {
                    align: None,
                    ..attrs
                };
                Some((slot, path, payload, attrs))
            }
            ExprKind::Field { base, name, .. } => {
                self.field_place(file, cid, frame, base, &name, consts)
            }
            ExprKind::BuiltinCall { name, args } if name == "field" && args.len() == 2 => {
                let fname = self.arg_val(file, cid, frame, args[1], None)?;
                let fname = String::from_utf8(fname.val.as_bytes(&self.heap, &self.types)?).ok()?;
                self.field_place(file, cid, frame, args[0], &fname, consts)
            }
            ExprKind::Index { base, index } => {
                let idx_val = match self.eval_usize_operand(file, cid, frame, index) {
                    EvalFlow::Value(v) => v.as_usize()?,
                    _ => return None,
                };
                if let Some((slot, mut path, bty, attrs)) =
                    self.resolve_place(file, cid, frame, base, consts)
                {
                    if let Some(fty) = self.tuple_field_place(bty, idx_val) {
                        path.push(ComptimePathStep::Field(idx_val));
                        let attrs = self.types.field_place(attrs, bty, idx_val);
                        return Some((slot, path, fty, attrs));
                    }
                    match self.types.get(bty).clone() {
                        TypeKind::Array(a) => {
                            // Let the index evaluator diagnose a bad subscript even under '&'.
                            if self.typeof_operand && !in_bounds(idx_val, a.len, a.sentinel) {
                                return None;
                            }
                            // An element of a range is an element of the array holding it.
                            let idx = match path.last() {
                                Some(&ComptimePathStep::Range { start, .. }) => {
                                    path.pop();
                                    start.checked_add(idx_val)?
                                }
                                _ => idx_val,
                            };
                            path.push(ComptimePathStep::Index(idx));
                            let attrs =
                                (self.types).elem_place(attrs, a.child, Some(idx_val as u64));
                            return Some((slot, path, a.child, attrs));
                        }
                        TypeKind::Vector(v) => {
                            path.push(ComptimePathStep::Index(idx_val));
                            let attrs =
                                (self.types).elem_place(attrs, v.child, Some(idx_val as u64));
                            return Some((slot, path, v.child, attrs));
                        }
                        TypeKind::Pointer(p) => {
                            let held = self.heap.read_path(&self.types, slot, &path);
                            if let Some((pslot, ppath, offset)) =
                                held.and_then(|v| self.pointee_slot(&v))
                            {
                                return self.elem_of_slot_ptr(&p, pslot, ppath, offset, idx_val);
                            }
                        }
                        _ => {}
                    }
                }
                // Indexing through a const slice/pointer pointing to a mutable slot (e.g. `slice_param[i] = x`).
                let base_v = match self.eval_expr_flow(file, cid, frame, base, None) {
                    EvalFlow::Value(v) => v,
                    _ => return None,
                };
                if let TypeKind::Pointer(p) = self.types.get(base_v.ty).clone()
                    && let Some((slot, path, offset)) = self.pointee_slot(&base_v.val)
                {
                    return self.elem_of_slot_ptr(&p, slot, path, offset, idx_val);
                }
                if consts
                    && let TypeKind::Array(a) = self.types.get(base_v.ty).clone()
                    && (!self.typeof_operand || in_bounds(idx_val, a.len, a.sentinel))
                    && let Some(slot) = self.value_slot(file, frame, base, &base_v)
                {
                    let attrs = self.slot_attrs(slot);
                    let attrs = (self.types).elem_place(attrs, a.child, Some(idx_val as u64));
                    return Some((slot, vec![ComptimePathStep::Index(idx_val)], a.child, attrs));
                }
                None
            }
            _ => None,
        }
    }

    /// The constant slot of the comptime-known value `v` of `e`, interned
    /// for the whole value so the address of a part of it keeps the layout
    /// around that part. A run-time local's value has no such slot.
    fn value_slot(
        &mut self,
        file: FileId,
        frame: &EvalFrame,
        e: ExprId,
        v: &TypedComptime,
    ) -> Option<u32> {
        if self.in_runtime_local(file, frame, e) {
            return None;
        }
        self.const_slot(v)
    }

    /// The slot place the pointer or slice `v` points to. A constant it
    /// points to is in the slot interned for that value, the one object it
    /// has, as Zig interns an anonymous value.
    fn pointee_slot(&mut self, v: &ComptimeVal) -> Option<(u32, Vec<ComptimePathStep>, usize)> {
        let (ComptimeVal::Ptr(ptr) | ComptimeVal::Slice { ptr, .. }) = v else {
            return None;
        };
        match ptr {
            ComptimePtr::Slot { slot, path, offset } => Some((*slot, path.clone(), *offset)),
            ComptimePtr::Const { val, ty } => {
                let held = TypedComptime::new(*ty, (**val).clone());
                Some((self.const_slot(&held)?, Vec::new(), 0))
            }
            _ => None,
        }
    }

    pub(super) fn eval_unary_val(
        &mut self,
        file: FileId,
        span: Span,
        op: UnaryOp,
        val: TypedComptime,
    ) -> EvalFlow {
        let is_vector = matches!(self.types.get(val.ty), TypeKind::Vector(_));
        if matches!(val.val, ComptimeVal::RuntimeValue) {
            let res_ty = if op == UnaryOp::Not && !is_vector {
                TypeId::BOOL
            } else {
                val.ty
            };
            return EvalFlow::Value(TypedComptime::new(res_ty, ComptimeVal::RuntimeValue));
        }
        if let (TypeKind::Vector(vt), ComptimeVal::Vector(elems)) =
            (self.types.get(val.ty), &val.val)
            && op != UnaryOp::AddrOf
        {
            return self.eval_unary_lanes(file, span, op, (vt.len, vt.child), elems.clone());
        }
        match op {
            UnaryOp::Not => match val.val.as_bool() {
                Some(b) => EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(!b))),
                None => EvalFlow::Err,
            },
            UnaryOp::Neg | UnaryOp::NegWrap => match val.val {
                ComptimeVal::Int(_) | ComptimeVal::BigInt(_) => {
                    let Some(v) = int_value(&self.types, &val.val, val.ty).map(|v| v.neg()) else {
                        return EvalFlow::Err;
                    };
                    match int_of_type(&self.types, &v, val.ty, op == UnaryOp::NegWrap) {
                        Some(r) => EvalFlow::Value(TypedComptime::new(val.ty, r)),
                        None => {
                            self.int_overflow(file, span, val.ty, &v);
                            EvalFlow::Err
                        }
                    }
                }
                ComptimeVal::Float(f) => {
                    EvalFlow::Value(TypedComptime::new(val.ty, ComptimeVal::Float(-f)))
                }
                _ => EvalFlow::Err,
            },
            UnaryOp::BitNot => match val.val {
                ComptimeVal::Bool(b) => {
                    EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(!b)))
                }
                ComptimeVal::Int(i) if self.types.int_info(val.ty).is_none_or(|t| t.1 <= 128) => {
                    let r = if let Some((signed, bits)) = self.types.int_info(val.ty) {
                        wrap_int(!i, signed, bits)
                    } else {
                        !i
                    };
                    EvalFlow::Value(TypedComptime::new(val.ty, ComptimeVal::Int(r)))
                }
                ComptimeVal::Int(_) | ComptimeVal::BigInt(_) => {
                    let v = int_value(&self.types, &val.val, val.ty);
                    match v.and_then(|v| int_of_type(&self.types, &v.not(), val.ty, true)) {
                        Some(r) => EvalFlow::Value(TypedComptime::new(val.ty, r)),
                        None => EvalFlow::Err,
                    }
                }
                _ => EvalFlow::Err,
            },
            UnaryOp::AddrOf => EvalFlow::Err,
        }
    }

    /// `op` of the vector `elems` of `len` lanes of `child`, each lane by the
    /// scalar rule; an undefined lane stays undefined, as in Zig's `zirBitNot`
    /// and `zirNegate`.
    fn eval_unary_lanes(
        &mut self,
        file: FileId,
        span: Span,
        op: UnaryOp,
        (len, child): (u32, TypeId),
        elems: Vec<ComptimeVal>,
    ) -> EvalFlow {
        let mut elem_ty = if op == UnaryOp::Not {
            TypeId::BOOL
        } else {
            child
        };
        let mut out = Vec::with_capacity(elems.len());
        for e in elems {
            if matches!(e, ComptimeVal::Undef) {
                out.push(e);
                continue;
            }
            match self.eval_unary_val(file, span, op, TypedComptime::new(child, e)) {
                EvalFlow::Value(v) => {
                    elem_ty = v.ty;
                    out.push(v.val);
                }
                other => return other,
            }
        }
        let ty = self.types.intern_vector(len, elem_ty);
        EvalFlow::Value(TypedComptime::new(ty, ComptimeVal::Vector(out)))
    }

    /// Reports a shift Zig rejects at comptime: a negative amount, or an
    /// nonzero amount at or above the width of a sized operand.
    fn check_shift(&mut self, file: FileId, span: Span, y: i128, ty: TypeId) -> bool {
        if y < 0 {
            self.err(file, span, format!("shift by negative amount `{y}`"));
            return false;
        }
        match self.types.int_info(ty) {
            Some((_, bits)) if y >= i128::from(bits.max(1)) => {
                self.shift_too_large(file, span, &y, ty);
                false
            }
            _ => true,
        }
    }

    fn shift_too_large(
        &mut self,
        file: FileId,
        span: Span,
        y: &dyn core::fmt::Display,
        ty: TypeId,
    ) {
        let name = self.types.type_name(ty);
        let msg = format!("shift amount `{y}` is too large for operand type `{name}`");
        self.err(file, span, msg);
    }

    fn eval_binary_expr(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        op: BinaryOp,
        lhs_expr: ExprId,
        rhs_expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let EvalSite { file, cid, span } = site;
        // Short-circuit operators first.
        match op {
            BinaryOp::And | BinaryOp::Or => {
                // The value that decides the result: `false` for `and`, `true` for `or`.
                let decides = op == BinaryOp::Or;
                let bool_val = |v| EvalFlow::Value(TypedComptime::new(TypeId::BOOL, v));
                let lv = match self.eval_expr_flow(file, cid, frame, lhs_expr, Some(TypeId::BOOL)) {
                    EvalFlow::Value(v) => v,
                    other => return other,
                };
                if matches!(lv.val, ComptimeVal::RuntimeValue) {
                    // A comptime-known right operand that decides the result
                    // makes it comptime-known, as Zig's `zirBoolBr` does.
                    let cp = self.begin_speculation();
                    let rv = self.eval_expr_flow(file, cid, frame, rhs_expr, Some(TypeId::BOOL));
                    let known = match rv {
                        EvalFlow::Value(v) => v.val.as_bool().filter(|&b| b == decides),
                        _ => None,
                    }
                    .filter(|_| !self.reported_since(cp) && !self.heap.speculation_wrote());
                    self.end_speculation(cp, known.is_some());
                    return bool_val(known.map_or(ComptimeVal::RuntimeValue, ComptimeVal::Bool));
                }
                let lspan = self.files[file.0 as usize].ast.expr(lhs_expr).span;
                let Some(lb) = self.comptime_cond(file, lspan, &lv) else {
                    return EvalFlow::Err;
                };
                if lb == decides {
                    return bool_val(ComptimeVal::Bool(lb));
                }
                let rv = match self.eval_expr_flow(file, cid, frame, rhs_expr, Some(TypeId::BOOL)) {
                    EvalFlow::Value(v) => v,
                    other => return other,
                };
                if matches!(rv.val, ComptimeVal::RuntimeValue) {
                    return bool_val(ComptimeVal::RuntimeValue);
                }
                let rspan = self.files[file.0 as usize].ast.expr(rhs_expr).span;
                return match self.comptime_cond(file, rspan, &rv) {
                    Some(b) => bool_val(ComptimeVal::Bool(b)),
                    None => EvalFlow::Err,
                };
            }
            BinaryOp::Orelse => {
                let lv = match self.eval_expr_flow(file, cid, frame, lhs_expr, None) {
                    EvalFlow::Value(v) => self.null_tested(v),
                    other => return other,
                };
                let lv = self.c_pointer_optional(lv);
                let inner_ty = match self.types.get(lv.ty) {
                    TypeKind::Optional(c) => Some(*c),
                    TypeKind::Null => None,
                    _ => Some(lv.ty),
                };
                return match lv.val {
                    ComptimeVal::Optional(Some(inner)) => {
                        EvalFlow::Value(TypedComptime::new(inner_ty.unwrap_or(lv.ty), *inner))
                    }
                    // The handler of a comptime-known null keeps its own type.
                    ComptimeVal::Optional(None) | ComptimeVal::Null => {
                        self.eval_expr_flow(file, cid, frame, rhs_expr, target_ty)
                    }
                    ComptimeVal::RuntimeValue => EvalFlow::Value(TypedComptime::new(
                        inner_ty.unwrap_or(lv.ty),
                        ComptimeVal::RuntimeValue,
                    )),
                    _ => EvalFlow::Value(lv),
                };
            }
            _ => {}
        }

        let lv = match self.eval_expr_flow(file, cid, frame, lhs_expr, None) {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        // The amount of `<<` and `>>` has the result type `Log2Int(@TypeOf(lhs))`.
        let shift = matches!(op, BinaryOp::Shl | BinaryOp::Shr);
        let amount_ty = shift.then(|| self.types.log2_int_type(lv.ty)).flatten();
        let right = if op == BinaryOp::ArrayMul {
            self.eval_usize_operand(file, cid, frame, rhs_expr)
        } else {
            self.eval_expr_flow(file, cid, frame, rhs_expr, amount_ty)
        };
        let rv = match right {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        self.eval_binary_values(file, span, op, lv, rv)
    }

    /// The comparison of a run-time integer with an integer constant that
    /// every value of the run-time operand's type gives, as Zig's
    /// `compareIntsOnlyPossibleResult` decides it.
    fn cmp_over_type(&self, op: BinaryOp, lv: &TypedComptime, rv: &TypedComptime) -> Option<bool> {
        let (c, other_ty, c_left) = match (&lv.val, &rv.val) {
            (ComptimeVal::RuntimeValue, ComptimeVal::RuntimeValue) => return None,
            (ComptimeVal::RuntimeValue, _) => (rv, lv.ty, false),
            (_, ComptimeVal::RuntimeValue) => (lv, rv.ty, true),
            _ => return None,
        };
        let holds: fn(Ordering) -> bool = match op {
            BinaryOp::Eq => |o| o.is_eq(),
            BinaryOp::Ne => |o| o.is_ne(),
            BinaryOp::Lt => |o| o.is_lt(),
            BinaryOp::Le => |o| o.is_le(),
            BinaryOp::Gt => |o| o.is_gt(),
            BinaryOp::Ge => |o| o.is_ge(),
            _ => return None,
        };
        known_number_comparison(&self.types, c, c_left, other_ty, op == BinaryOp::Ne, holds)
    }

    /// `lv op rv` over comptime values, for every operator but the
    /// short-circuiting ones and `orelse`.
    pub(crate) fn eval_binary_values(
        &mut self,
        file: FileId,
        span: Span,
        op: BinaryOp,
        lv: TypedComptime,
        rv: TypedComptime,
    ) -> EvalFlow {
        let (mut lv, mut rv) = match op {
            BinaryOp::Eq | BinaryOp::Ne => (self.null_tested(lv), self.null_tested(rv)),
            _ => (lv, rv),
        };
        if matches!(lv.val, ComptimeVal::RuntimeValue)
            || matches!(rv.val, ComptimeVal::RuntimeValue)
        {
            if let Some(b) = self.cmp_over_type(op, &lv, &rv) {
                return EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(b)));
            }
            let res_ty = if matches!(
                op,
                BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
            ) {
                match self.types.get(lv.ty) {
                    TypeKind::Vector(v) => {
                        let len = v.len;
                        self.types.intern_vector(len, TypeId::BOOL)
                    }
                    _ => TypeId::BOOL,
                }
            } else if matches!(op, BinaryOp::Shl | BinaryOp::ShlSat | BinaryOp::Shr) {
                lv.ty
            } else if op == BinaryOp::Sub
                && self.is_non_slice_ptr(lv.ty)
                && self.is_non_slice_ptr(rv.ty)
            {
                TypeId::USIZE
            } else if matches!(op, BinaryOp::Add | BinaryOp::Sub) && self.is_non_slice_ptr(lv.ty) {
                let index = rv.val.as_int().and_then(|v| u64::try_from(v).ok());
                self.ensure_pointee_layout(lv.ty);
                self.types.offset_ptr(lv.ty, index)
            } else {
                self.peer_type_at(file, span, (lv.ty, None), (rv.ty, None))
            };
            return EvalFlow::Value(TypedComptime::new(res_ty, ComptimeVal::RuntimeValue));
        }
        if let Some(flow) = self.eval_vector_binary(file, span, op, &lv, &rv) {
            return flow;
        }
        if op == BinaryOp::Sub && self.is_non_slice_ptr(lv.ty) && self.is_non_slice_ptr(rv.ty) {
            return self.eval_ptr_diff(file, span, &lv, &rv);
        }
        if matches!(op, BinaryOp::Add | BinaryOp::Sub)
            && let TypeKind::Pointer(p) = self.types.get(lv.ty)
            && matches!(p.size, PtrSize::Many | PtrSize::C)
        {
            let elem = p.child;
            let n = self
                .checked_integer(file, span, rv, TypeId::USIZE)
                .and_then(|v| v.as_int())
                .map(|n| if op == BinaryOp::Sub { -n } else { n });
            let index = n.and_then(|v| u64::try_from(v.unsigned_abs()).ok());
            return match n.and_then(|n| self.offset_comptime_ptr(&lv.val, elem, n)) {
                Some(v) => {
                    EvalFlow::Value(TypedComptime::new(self.types.offset_ptr(lv.ty, index), v))
                }
                None => EvalFlow::Err,
            };
        }

        // Error set merge: `E1 || E2`.
        if op == BinaryOp::ErrorMerge {
            let (Some(ta), Some(tb)) = (lv.val.as_type(), rv.val.as_type()) else {
                return EvalFlow::Err;
            };
            let merged = match (self.error_set_members(ta), self.error_set_members(tb)) {
                (Some(na), Some(nb)) => self.types.intern_error_set([na, nb].concat()),
                _ => TypeId::ANYERROR,
            };
            return EvalFlow::Value(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(merged)));
        }

        // Array concatenation `++` and repetition `**`: an array, or a constant
        // pointer to one when an operand (`**`: the left one) is a pointer, with
        // the sentinel both operands (`**`: the left one) have.
        if matches!(op, BinaryOp::ArrayCat | BinaryOp::ArrayMul)
            && let Some(flow) = self.eval_tuple_cat(op, &lv, &rv)
        {
            return flow;
        }
        if matches!(op, BinaryOp::ArrayCat | BinaryOp::ArrayMul) {
            let (le, ls, lp) = self.seq_shape(lv.ty);
            let (elem_ty, sentinel, by_ptr) = if op == BinaryOp::ArrayCat {
                let (re, rs, rp) = self.seq_shape(rv.ty);
                // A tuple operand takes the other's element type, as Zig's `getArrayCatInfo`.
                let elem = match (self.is_tuple(lv.ty), self.is_tuple(rv.ty)) {
                    (true, _) => re,
                    (_, true) => le,
                    _ => self.peer_type_at(file, span, (le, None), (re, None)),
                };
                (elem, cat_sentinel(ls, rs), lp || rp)
            } else {
                (le, ls, lp)
            };
            let count = if op == BinaryOp::ArrayMul {
                let Some(n) = rv.as_usize() else {
                    return EvalFlow::Err;
                };
                Some(n)
            } else {
                None
            };
            let bytes = match count {
                _ if elem_ty != TypeId::U8 => None,
                Some(k) => lv
                    .val
                    .as_bytes(&self.heap, &self.types)
                    .map(|ba| ba.repeat(k)),
                None => (lv.val.as_bytes(&self.heap, &self.types))
                    .zip(rv.val.as_bytes(&self.heap, &self.types))
                    .map(|(ba, bb)| [ba, bb].concat()),
            };
            if let Some(ba) = bytes {
                let arr_ty = self
                    .types
                    .intern_array(ba.len() as u64, TypeId::U8, sentinel);
                return EvalFlow::Value(if !by_ptr {
                    TypedComptime::new(arr_ty, ComptimeVal::Bytes(ba))
                } else if matches!(sentinel, None | Some(Sentinel::ZERO)) {
                    let ptr_ty = self.types.intern_one_ptr(arr_ty, true);
                    let bytes = ComptimePtr::Bytes {
                        bytes: ba,
                        offset: 0,
                        nul_terminated: sentinel.is_some(),
                        within: None,
                    };
                    TypedComptime::new(ptr_ty, ComptimeVal::Ptr(bytes))
                } else {
                    let elems = ba
                        .iter()
                        .map(|&x| ComptimeVal::Int(i128::from(x)))
                        .collect();
                    self.array_result(arr_ty, elems, true)
                });
            }
            let elems = match count {
                Some(k) => (self.seq_elems(&lv))
                    .map(|la| (0..k).flat_map(|_| la.iter().cloned()).collect::<Vec<_>>()),
                None => (self.cat_elems(file, span, &lv, elem_ty))
                    .zip(self.cat_elems(file, span, &rv, elem_ty))
                    .map(|(la, lb)| [la, lb].concat()),
            };
            if let Some(la) = elems {
                let arr_ty = self.types.intern_array(la.len() as u64, elem_ty, sentinel);
                return EvalFlow::Value(self.array_result(arr_ty, la, by_ptr));
            }
            let bad = match op == BinaryOp::ArrayCat && self.seq_elems(&lv).is_some() {
                true => rv.ty,
                false => lv.ty,
            };
            let name = self.types.type_name(bad);
            self.err(file, span, format!("expected indexable; found `{name}`"));
            return EvalFlow::Err;
        }

        // A `comptime_float` compared with a fixed-width float coerces to
        // its type, as Zig's `cmpNumeric`; other operands compare exactly.
        let cmp = matches!(
            op,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        );
        let fixed = |t: TypeId| matches!(self.types.get(t), TypeKind::Float { .. });
        let (lt, rt) = (lv.ty, rv.ty);
        for (v, other) in [(&mut lv, rt), (&mut rv, lt)] {
            if cmp
                && v.ty == TypeId::COMPTIME_FLOAT
                && fixed(other)
                && let ComptimeVal::Float(x) = v.val
            {
                *v = TypedComptime::new(other, ComptimeVal::Float(self.round_float(other, x)));
            }
        }

        // Equality / inequality (handles types, enums, tagged unions vs enum literals, optionals, ints, floats, bools, errors).
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
            let eq = self.comptime_eq(&lv, &rv);
            let res = if op == BinaryOp::Eq { eq } else { !eq };
            return EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(res)));
        }

        // Ordering comparisons.
        if matches!(
            op,
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        ) {
            // NaN is unordered. All four ordered comparisons are false.
            let is_nan = |v: &TypedComptime| matches!(v.val, ComptimeVal::Float(x) if x.is_nan());
            if is_nan(&lv) || is_nan(&rv) {
                return EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(false)));
            }
            if let Some(ord) = cmp_comptime(&self.types, &lv.val, lv.ty, &rv.val, rv.ty) {
                let res = match op {
                    BinaryOp::Lt => ord == Ordering::Less,
                    BinaryOp::Le => ord != Ordering::Greater,
                    BinaryOp::Gt => ord == Ordering::Greater,
                    BinaryOp::Ge => ord != Ordering::Less,
                    _ => false,
                };
                return EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(res)));
            }
            return EvalFlow::Err;
        }

        if let (ComptimeVal::Bool(a), ComptimeVal::Bool(b)) = (&lv.val, &rv.val) {
            let result = match op {
                BinaryOp::BitAnd => a & b,
                BinaryOp::BitOr => a | b,
                BinaryOp::BitXor => a ^ b,
                _ => return EvalFlow::Err,
            };
            return EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(result)));
        }
        // Arithmetic & bitwise on ints/floats.
        let pty = self.peer_type_at(file, span, (lv.ty, None), (rv.ty, None));
        if self.types.is_float(pty) {
            let (Some(x), Some(y)) = (self.float_value(&lv, pty), self.float_value(&rv, pty))
            else {
                return EvalFlow::Err;
            };
            let fmt = float_format(&self.types, pty);
            let r = match op {
                BinaryOp::Add => x.add(y, fmt),
                BinaryOp::Sub => x.sub(y, fmt),
                BinaryOp::Mul => x.mul(y, fmt),
                BinaryOp::Div => x.div(y, fmt),
                BinaryOp::Rem => x.rem_in(y, fmt),
                _ => {
                    self.err(file, span, "invalid float operator at comptime");
                    return EvalFlow::Err;
                }
            };
            return EvalFlow::Value(TypedComptime::new(pty, ComptimeVal::Float(r)));
        }
        if let Some(flow) = self.eval_int_binary(file, span, op, &mut lv, &mut rv, pty) {
            return flow;
        }

        EvalFlow::Err
    }

    /// `lv op rv` lane by lane when an operand is a vector, a scalar operand
    /// splatted: each lane follows the scalar rules, and a comparison gives
    /// a vector of `bool`.
    fn eval_vector_binary(
        &mut self,
        file: FileId,
        span: Span,
        op: BinaryOp,
        lv: &TypedComptime,
        rv: &TypedComptime,
    ) -> Option<EvalFlow> {
        let shape = |s: &Self, t: TypeId| match s.types.get(t) {
            TypeKind::Vector(v) => Some((v.len, v.child)),
            _ => None,
        };
        let (len, child) = shape(self, lv.ty).or_else(|| shape(self, rv.ty))?;
        let lanes = |v: &TypedComptime, s: &Self| match (&v.val, shape(s, v.ty)) {
            (ComptimeVal::Vector(es), Some((_, c))) => Some(
                es.iter()
                    .map(|e| TypedComptime::new(c, e.clone()))
                    .collect::<Vec<_>>(),
            ),
            (_, None) => Some(vec![v.clone(); len as usize]),
            _ => None,
        };
        let (a, b) = (lanes(lv, self)?, lanes(rv, self)?);
        let compare = matches!(
            op,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        );
        let mut elem_ty = if compare { TypeId::BOOL } else { child };
        let mut out = Vec::with_capacity(len as usize);
        for (x, y) in a.into_iter().zip(b) {
            match self.eval_binary_values(file, span, op, x, y) {
                EvalFlow::Value(v) => {
                    elem_ty = v.ty;
                    out.push(v.val);
                }
                other => return Some(other),
            }
        }
        let ty = self.types.intern_vector(len, elem_ty);
        Some(EvalFlow::Value(TypedComptime::new(
            ty,
            ComptimeVal::Vector(out),
        )))
    }

    /// `lv op rv` on integers: the exact result, computed in i128 when it and
    /// the operands fit and as a big integer otherwise, then wrapped,
    /// saturated, or reported as an overflow of the result type; `None` for a
    /// non-integer operand. A big operand of a sized operation is first
    /// coerced to the operation's type.
    fn eval_int_binary(
        &mut self,
        file: FileId,
        span: Span,
        op: BinaryOp,
        lv: &mut TypedComptime,
        rv: &mut TypedComptime,
        pty: TypeId,
    ) -> Option<EvalFlow> {
        use BinaryOp::*;
        let shift = matches!(op, Shl | ShlSat | Shr);
        let out_ty = if shift { lv.ty } else { pty };
        let info = self.types.int_info(out_ty);
        if info.is_some_and(|(_, bits)| bits <= 128) {
            if shift && let ComptimeVal::BigInt(y) = &rv.val {
                self.shift_too_large(file, span, y, out_ty);
                return Some(EvalFlow::Err);
            }
            for v in [&mut *lv, &mut *rv] {
                if matches!(v.val, ComptimeVal::BigInt(_)) {
                    *v = self.coerce_comptime(file, span, v.clone(), out_ty);
                }
            }
        }
        if let (Some(a), Some(b)) = (self.small_int(lv), self.small_int(rv)) {
            if matches!(op, Shl | Shr) && !self.check_shift(file, span, b, out_ty) {
                return Some(EvalFlow::Err);
            }
            let fits = |r: i128| info.is_none_or(|(signed, bits)| int_fits(r, signed, bits));
            if let Some(r) = exact_small(op, a, b).filter(|&r| fits(r)) {
                return Some(EvalFlow::Value(TypedComptime::new(
                    out_ty,
                    ComptimeVal::Int(r),
                )));
            }
        }
        let x = int_value(&self.types, &lv.val, lv.ty)?;
        let y = int_value(&self.types, &rv.val, rv.ty)?;
        let r = match op {
            Add | AddWrap | AddSat => x.add(&y),
            Sub | SubWrap | SubSat => x.sub(&y),
            Mul | MulWrap | MulSat => x.mul(&y),
            Div | Rem => {
                let Some((q, r)) = x.div_rem(&y) else {
                    self.div_by_zero(file, span);
                    return Some(EvalFlow::Err);
                };
                if op == Div { q } else { r }
            }
            BitAnd => x.bitwise(&y, |a, b| a & b),
            BitOr => x.bitwise(&y, |a, b| a | b),
            BitXor => x.bitwise(&y, |a, b| a ^ b),
            Shl | ShlSat | Shr => {
                // No integer type is wider than 65535 bits; a saturating shift
                // by more than the width saturates as by the width plus one.
                let limit = info.map_or(i128::from(u16::MAX), |(_, bits)| match op {
                    ShlSat => i128::from(bits),
                    _ => i128::from(bits) - 1,
                });
                let n = match y.to_i128() {
                    Some(n) if (0..=limit).contains(&n) => n as u64,
                    Some(_) | None if op == ShlSat && !y.is_neg() => limit as u64 + 1,
                    _ if y.is_neg() => {
                        self.err(file, span, format!("shift by negative amount `{y}`"));
                        return Some(EvalFlow::Err);
                    }
                    _ => {
                        self.shift_too_large(file, span, &y, out_ty);
                        return Some(EvalFlow::Err);
                    }
                };
                if op == Shr { x.shr(n) } else { x.shl(n) }
            }
            _ => return None,
        };
        let r = match info {
            Some((signed, bits)) if !r.fits(signed, bits) => match op {
                AddSat | SubSat | MulSat | ShlSat => {
                    let (lo, hi) = BigInt::int_range(signed, bits);
                    if r.is_neg() { lo } else { hi }
                }
                Add | Sub | Mul | Div => {
                    self.int_overflow(file, span, out_ty, &r);
                    return Some(EvalFlow::Err);
                }
                _ => r,
            },
            _ => r,
        };
        let v = int_of_type(&self.types, &r, out_ty, true)?;
        Some(EvalFlow::Value(TypedComptime::new(out_ty, v)))
    }

    /// The value of the integer `v` when it fits i128.
    fn small_int(&self, v: &TypedComptime) -> Option<i128> {
        match v.val {
            ComptimeVal::Int(i) if !int_key(&self.types, i, v.ty).0 => Some(i),
            _ => None,
        }
    }

    /// `@abs(v)`: the magnitude of an integer, of the unsigned type of its
    /// width, or of a float; element by element for a vector.
    pub(crate) fn comptime_abs(&mut self, v: TypedComptime) -> Option<TypedComptime> {
        let ty = self.abs_type(v.ty);
        let val = match (self.types.get(v.ty).clone(), v.val) {
            (_, ComptimeVal::RuntimeValue) => ComptimeVal::RuntimeValue,
            (TypeKind::Vector(vt), ComptimeVal::Vector(elems)) => {
                let lane =
                    |s: &mut Self, e| Some(s.comptime_abs(TypedComptime::new(vt.child, e))?.val);
                let lanes = elems.into_iter().map(|e| lane(self, e));
                ComptimeVal::Vector(lanes.collect::<Option<_>>()?)
            }
            (_, ComptimeVal::Float(f)) => ComptimeVal::Float(f.abs()),
            (_, val) => {
                let n = int_value(&self.types, &val, v.ty)?.abs();
                int_of_type(&self.types, &n, ty, false)?
            }
        };
        Some(TypedComptime::new(ty, val))
    }

    /// The type of `@abs` of an operand of type `ty`: the unsigned integer of
    /// a signed one's width, element by element for a vector.
    pub(crate) fn abs_type(&mut self, ty: TypeId) -> TypeId {
        match ty {
            TypeId::ISIZE => return TypeId::USIZE,
            TypeId::C_SHORT => return TypeId::C_USHORT,
            TypeId::C_INT => return TypeId::C_UINT,
            TypeId::C_LONG => return TypeId::C_ULONG,
            TypeId::C_LONGLONG => return TypeId::C_ULONGLONG,
            _ => {}
        }
        match self.types.get(ty) {
            TypeKind::Vector(vt) => {
                let (len, child) = (vt.len, vt.child);
                let child = self.abs_type(child);
                self.types.intern_vector(len, child)
            }
            _ => match self.types.int_info(ty) {
                Some((true, bits)) => self.types.intern_int(false, bits),
                _ => ty,
            },
        }
    }

    /// `@name(v)` of a float math builtin, converted to the integer type
    /// `int_dst` for a rounding builtin with an integer result type.
    pub(crate) fn unary_math_value(
        &mut self,
        file: FileId,
        span: Span,
        name: &str,
        v: TypedComptime,
        int_dst: Option<TypeId>,
    ) -> Option<TypedComptime> {
        if matches!(v.val, ComptimeVal::RuntimeValue) {
            let float =
                self.types.is_float(v.ty) || matches!(self.types.get(v.ty), TypeKind::Vector(_));
            let ty = int_dst.unwrap_or(if float { v.ty } else { TypeId::COMPTIME_FLOAT });
            return Some(TypedComptime::new(ty, ComptimeVal::RuntimeValue));
        }
        if let (TypeKind::Vector(vt), ComptimeVal::Vector(es)) = (self.types.get(v.ty), &v.val) {
            let (child, es) = (vt.child, es.clone());
            let elem_dst = int_dst.map(|t| self.types.scalar_type(t));
            let mut out = Vec::with_capacity(es.len());
            for e in es {
                let r = self.unary_math_value(
                    file,
                    span,
                    name,
                    TypedComptime::new(child, e),
                    elem_dst,
                )?;
                out.push(r.val);
            }
            return Some(TypedComptime::new(
                int_dst.unwrap_or(v.ty),
                ComptimeVal::Vector(out),
            ));
        }
        let rty = if self.types.is_float(v.ty) {
            v.ty
        } else {
            TypeId::COMPTIME_FLOAT
        };
        let fmt = float_format(&self.types, rty);
        let f = self.float_value(&v, rty)?;
        // A `comptime_float` operand is an `f128`.
        let bits = (self.types.float_bits(rty)).or((rty == TypeId::COMPTIME_FLOAT).then_some(128));
        let r = match name {
            "sin" | "cos" | "tan" | "exp" | "exp2" | "log" | "log2" | "log10" => {
                self.eval_float_routine(name, f, bits?, file, span)?
            }
            "sqrt" => f.sqrt(fmt),
            "floor" => f.integral_in(F128::floor, fmt),
            "ceil" => f.integral_in(F128::ceil, fmt),
            "trunc" => f.integral_in(F128::trunc, fmt),
            "round" => f.integral_in(F128::round, fmt),
            _ => f,
        };
        if let Some(dst) = int_dst {
            let v = self.int_from_float(file, span, r, dst, false)?;
            return Some(TypedComptime::new(dst, v));
        }
        Some(TypedComptime::new(rty, ComptimeVal::Float(r)))
    }

    /// `v` rounded to the float type `ty`, as each comptime float operation is.
    pub(crate) fn round_float(&self, ty: TypeId, v: F128) -> F128 {
        super::comptime_val::round_float(&self.types, ty, v)
    }

    /// The float or integer `v` rounded to the float type `ty`.
    pub(crate) fn float_value(&self, v: &TypedComptime, ty: TypeId) -> Option<F128> {
        let fmt = float_format(&self.types, ty);
        match &v.val {
            ComptimeVal::Float(f) => Some(convert_float(&self.types, *f, v.ty, ty)),
            val => Some(F128::from_big(&int_value(&self.types, val, v.ty)?, fmt)),
        }
    }

    pub fn comptime_eq(&self, a: &TypedComptime, b: &TypedComptime) -> bool {
        // A packed value compares by its backing integer, even when the
        // active fields of two unions differ.
        if a.ty == b.ty && self.types.is_packed(a.ty) {
            let image = |v: &TypedComptime| {
                let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
                serialize_comptime(
                    &self.types,
                    &self.heap,
                    v.ty,
                    &v.val,
                    &mut bytes,
                    &mut relocs,
                )?;
                let n = self.types.bit_size_of(v.ty) as usize;
                bytes.truncate(n.div_ceil(8));
                if !n.is_multiple_of(8)
                    && let Some(last) = bytes.last_mut()
                {
                    *last &= (1 << (n % 8)) - 1;
                }
                relocs.is_empty().then_some(bytes)
            };
            if let (Some(x), Some(y)) = (image(a), image(b)) {
                return x == y;
            }
        }
        match (&a.val, &b.val) {
            (ComptimeVal::BigInt(_), ComptimeVal::Int(_) | ComptimeVal::BigInt(_))
            | (ComptimeVal::Int(_), ComptimeVal::BigInt(_)) => {
                int_value(&self.types, &a.val, a.ty) == int_value(&self.types, &b.val, b.ty)
            }
            // An integer compares as its value rounded to binary128, as Zig's `order`.
            (ComptimeVal::Float(x), ComptimeVal::Float(y)) => x.eq_value(*y),
            (ComptimeVal::Float(x), ComptimeVal::Int(_) | ComptimeVal::BigInt(_))
            | (ComptimeVal::Int(_) | ComptimeVal::BigInt(_), ComptimeVal::Float(x)) => {
                let (iv, ity) = if matches!(a.val, ComptimeVal::Float(_)) {
                    (&b.val, b.ty)
                } else {
                    (&a.val, a.ty)
                };
                int_value(&self.types, iv, ity)
                    .is_some_and(|v| F128::from_big(&v, Format::F128).eq_value(*x))
            }
            (ComptimeVal::Ptr(a), ComptimeVal::Ptr(b)) => {
                match (
                    self.heap.pointer_place(&self.types, a),
                    self.heap.pointer_place(&self.types, b),
                ) {
                    (Some(x), Some(y)) => x == y,
                    _ => a.to_key() == b.to_key(),
                }
            }
            (ComptimeVal::Type(ta), ComptimeVal::Type(tb)) => ta == tb,
            (ComptimeVal::Bool(x), ComptimeVal::Bool(y)) => x == y,
            (ComptimeVal::Int(x), ComptimeVal::Int(y)) => {
                int_key(&self.types, *x, a.ty) == int_key(&self.types, *y, b.ty)
            }
            (ComptimeVal::Error(x), ComptimeVal::Error(y)) => x == y,
            (ComptimeVal::Error(x), ComptimeVal::ErrorUnion(r))
            | (ComptimeVal::ErrorUnion(r), ComptimeVal::Error(x)) => r.as_ref().err() == Some(x),
            (ComptimeVal::Null, ComptimeVal::Null) => true,
            (ComptimeVal::Optional(None), ComptimeVal::Null)
            | (ComptimeVal::Null, ComptimeVal::Optional(None)) => true,
            (ComptimeVal::Optional(Some(_)), ComptimeVal::Null)
            | (ComptimeVal::Null, ComptimeVal::Optional(Some(_))) => false,
            // An optional equals a value of its child type when it holds an equal one.
            (ComptimeVal::Optional(x), ComptimeVal::Optional(y)) => match (x, y) {
                (Some(x), Some(y)) => {
                    self.comptime_eq(&self.optional_payload(a, x), &self.optional_payload(b, y))
                }
                _ => x.is_none() && y.is_none(),
            },
            (ComptimeVal::Optional(x), _) => x
                .as_ref()
                .is_some_and(|x| self.comptime_eq(&self.optional_payload(a, x), b)),
            (_, ComptimeVal::Optional(y)) => y
                .as_ref()
                .is_some_and(|y| self.comptime_eq(a, &self.optional_payload(b, y))),
            (ComptimeVal::EnumLiteral(sa), ComptimeVal::EnumLiteral(sb)) => sa == sb,
            // Enum / tagged union compared with `.enum_lit`
            (ComptimeVal::Int(_) | ComptimeVal::BigInt(_), ComptimeVal::EnumLiteral(lit)) => {
                self.enum_val_matches_lit(a, lit)
            }
            (ComptimeVal::EnumLiteral(lit), ComptimeVal::Int(_) | ComptimeVal::BigInt(_)) => {
                self.enum_val_matches_lit(b, lit)
            }
            (ComptimeVal::Union { field_idx, .. }, ComptimeVal::EnumLiteral(lit)) => {
                if let TypeKind::Union(u) = self.types.get(a.ty) {
                    u.fields.get(*field_idx).is_some_and(|f| &f.name == lit)
                } else {
                    false
                }
            }
            (ComptimeVal::EnumLiteral(lit), ComptimeVal::Union { field_idx, .. }) => {
                if let TypeKind::Union(u) = self.types.get(b.ty) {
                    u.fields.get(*field_idx).is_some_and(|f| &f.name == lit)
                } else {
                    false
                }
            }
            (
                ComptimeVal::Union { field_idx, .. },
                v @ (ComptimeVal::Int(_) | ComptimeVal::BigInt(_)),
            )
            | (
                v @ (ComptimeVal::Int(_) | ComptimeVal::BigInt(_)),
                ComptimeVal::Union { field_idx, .. },
            ) => {
                let uty = if matches!(a.val, ComptimeVal::Union { .. }) {
                    a.ty
                } else {
                    b.ty
                };
                let TypeKind::Union(u) = self.types.get(uty) else {
                    return false;
                };
                let (Some(tag_ty), Some(f)) = (u.tag_ty, u.fields.get(*field_idx)) else {
                    return false;
                };
                int_eq(&self.types, self.types.tag_int_ty(tag_ty), f.tag(), v)
            }
            _ => a.val.to_key() == b.val.to_key(),
        }
    }

    fn optional_payload(&self, opt: &TypedComptime, payload: &ComptimeVal) -> TypedComptime {
        let ty = match self.types.get(opt.ty) {
            TypeKind::Optional(c) => *c,
            _ => opt.ty,
        };
        TypedComptime::new(ty, payload.clone())
    }

    fn enum_val_matches_lit(&self, v: &TypedComptime, lit: &str) -> bool {
        if let TypeKind::Enum(e) = self.types.get(v.ty) {
            e.field_with(&self.types, &v.val)
                .is_some_and(|f| f.name == lit)
        } else {
            false
        }
    }

    /// The sentinel of the array a comptime pointer `p` reaches, which
    /// follows its elements in memory whatever the pointer's own type.
    fn pointee_sentinel(&self, p: &ComptimeVal) -> Option<Sentinel> {
        let ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, .. }) = p else {
            return None;
        };
        match self.types.get(self.slot_place(*slot, path)?.0) {
            TypeKind::Array(a) => a.sentinel,
            _ => None,
        }
    }

    /// The type of the place `path` reaches in comptime variable `slot`, and
    /// its byte offset there; a packed struct's field is at its host's.
    fn slot_place(&self, slot: u32, path: &[ComptimePathStep]) -> Option<(TypeId, u64)> {
        let (mut ty, mut off) = (self.heap.slot_ty(slot)?, 0);
        for step in path {
            let t = &self.types;
            (ty, off) = match (step, t.get(ty)) {
                (ComptimePathStep::Field(i), TypeKind::Struct(s)) => {
                    let f = s.fields.get(*i)?;
                    let packed = s.layout == ContainerLayout::Packed;
                    (f.ty, off + if packed { 0 } else { f.offset })
                }
                (ComptimePathStep::Field(i), TypeKind::Union(u)) => {
                    (u.fields.get(*i)?.ty, off + u.payload_offset)
                }
                (ComptimePathStep::Index(i), TypeKind::Array(ArrayTypeInfo { child, .. }))
                | (ComptimePathStep::Index(i), TypeKind::Vector(VectorTypeInfo { child, .. })) => {
                    (*child, off + *i as u64 * t.size_of(*child))
                }
                (ComptimePathStep::Range { start, .. }, TypeKind::Array(a)) => {
                    (ty, off + *start as u64 * t.size_of(a.child))
                }
                (ComptimePathStep::Payload, TypeKind::Optional(c)) => (*c, off),
                (ComptimePathStep::Payload, TypeKind::ErrorUnion { payload, .. }) => {
                    (*payload, off + t.error_union_payload_offset(*payload))
                }
                (ComptimePathStep::View { byte_offset, ty }, _) => {
                    (*ty, off.checked_add(*byte_offset as u64)?)
                }
                (ComptimePathStep::Single | ComptimePathStep::Index(0), _) => (ty, off),
                _ => return None,
            };
        }
        Some((ty, off))
    }

    /// The place of slot `slot` as a whole.
    fn slot_attrs(&self, slot: u32) -> PlaceAttrs {
        PlaceAttrs {
            is_const: self.heap.is_const(slot),
            align: self.heap.slot_align(slot),
            ..Default::default()
        }
    }

    /// The allocation a comptime pointer `p` points into and its byte offset
    /// there.
    fn comptime_addr(&mut self, p: &ComptimeVal) -> Option<(ComptimeAlloc, u64)> {
        let p = match p {
            ComptimeVal::Ptr(p) => p,
            ComptimeVal::Int(a) => return Some((ComptimeAlloc::Address, u64::try_from(*a).ok()?)),
            _ => return None,
        };
        match p {
            ComptimePtr::Slot { slot, path, offset } => {
                let (ty, off) = self.slot_place(*slot, path)?;
                let elem = match self.types.get(ty) {
                    TypeKind::Array(a) => a.child,
                    _ => ty,
                };
                let off = off + *offset as u64 * self.size_of(elem);
                Some((ComptimeAlloc::Slot(*slot), off))
            }
            ComptimePtr::Global { id, offset } => {
                Some((ComptimeAlloc::Global(*id), u64::try_from(*offset).ok()?))
            }
            ComptimePtr::Bytes { bytes, offset, .. } => {
                Some((ComptimeAlloc::Bytes(bytes.clone()), *offset as u64))
            }
            _ => None,
        }
    }

    fn is_tuple(&self, ty: TypeId) -> bool {
        matches!(self.types.get(ty), TypeKind::Struct(s) if s.is_tuple)
    }

    /// The elements of the `++` operand `v`, each coerced to the result's
    /// element type `elem_ty`, as Zig's `zirArrayCat` coerces them.
    fn cat_elems(
        &mut self,
        file: FileId,
        span: Span,
        v: &TypedComptime,
        elem_ty: TypeId,
    ) -> Option<Vec<ComptimeVal>> {
        let vals = self.seq_elems(v)?;
        let tys: Vec<TypeId> = match self.types.get(v.ty) {
            TypeKind::Struct(s) if s.is_tuple => s.fields.iter().map(|f| f.ty).collect(),
            _ => vec![self.seq_shape(v.ty).0; vals.len()],
        };
        let coerce = |(val, ty)| {
            self.coerce_comptime(file, span, TypedComptime::new(ty, val), elem_ty)
                .val
        };
        Some(vals.into_iter().zip(tys).map(coerce).collect())
    }

    /// `a ++ b` of two tuples, or `a ** n` of a tuple: the tuple of their
    /// fields, comptime ones kept, as Zig's `analyzeTupleCat` and
    /// `analyzeTupleMul` give it.
    fn eval_tuple_cat(
        &mut self,
        op: BinaryOp,
        lv: &TypedComptime,
        rv: &TypedComptime,
    ) -> Option<EvalFlow> {
        let fields_of = |s: &mut Self, v: &TypedComptime| {
            s.ensure_type_laid_out(v.ty);
            let TypeKind::Struct(st) = s.types.get(v.ty).clone() else {
                return None;
            };
            let vals = match &v.val {
                ComptimeVal::Undef => vec![ComptimeVal::Undef; st.fields.len()],
                other => s.extract_val_list(other)?,
            };
            (st.is_tuple && vals.len() == st.fields.len()).then_some((st.fields, vals))
        };
        let (lf, lvals) = fields_of(self, lv)?;
        let (fields, vals) = if op == BinaryOp::ArrayCat {
            let (rf, rvals) = fields_of(self, rv)?;
            ([lf, rf].concat(), [lvals, rvals].concat())
        } else {
            let n = rv.as_usize()?;
            let fields = (0..n).flat_map(|_| lf.iter().cloned()).collect();
            (fields, (0..n).flat_map(|_| lvals.iter().cloned()).collect())
        };
        let fields = (fields.into_iter().enumerate())
            .map(|(i, f)| StructFieldInfo {
                name: format!("{i}"),
                ..f
            })
            .collect();
        let ty = self.intern_tuple(fields);
        Some(EvalFlow::Value(TypedComptime::new(
            ty,
            ComptimeVal::Struct(vals),
        )))
    }

    /// `a - b` of two comptime pointers into one allocation: their distance
    /// in elements of `a`'s pointee, which must divide it.
    fn eval_ptr_diff(
        &mut self,
        file: FileId,
        span: Span,
        a: &TypedComptime,
        b: &TypedComptime,
    ) -> EvalFlow {
        let Some(size) = self.ptr_diff_elem_size(file, span, a.ty, b.ty) else {
            return EvalFlow::Err;
        };
        let size = i128::from(size);
        let (Some((ka, xa)), Some((kb, xb))) =
            (self.comptime_addr(&a.val), self.comptime_addr(&b.val))
        else {
            return EvalFlow::Err;
        };
        let d = i128::from(xa) - i128::from(xb);
        let msg = if ka != kb {
            "pointers into different comptime allocations cannot be subtracted"
        } else if d < 0 {
            "operation results in overflow"
        } else {
            return EvalFlow::Value(TypedComptime::new(
                TypeId::USIZE,
                ComptimeVal::Int(d / size),
            ));
        };
        self.err(file, span, msg);
        EvalFlow::Err
    }

    /// The comptime pointer `n` elements of `elem` past `p`, as `p + n` of a
    /// many-item or C pointer gives it; `None` before its allocation.
    fn offset_comptime_ptr(
        &mut self,
        p: &ComptimeVal,
        elem: TypeId,
        n: i128,
    ) -> Option<ComptimeVal> {
        let size = i128::from(self.size_of(elem));
        let displacement = n.checked_mul(size)?;
        let ptr = match p {
            ComptimeVal::Int(a) => return Some(ComptimeVal::Int(a.checked_add(displacement)?)),
            ComptimeVal::Ptr(p) => p,
            _ => return None,
        };
        Some(ComptimeVal::Ptr(match ptr.clone() {
            // A place's offset counts the elements of the array there, or the place.
            ComptimePtr::Slot { slot, path, offset } => {
                let (ty, _) = self.slot_place(slot, &path)?;
                let unit = match self.types.get(ty) {
                    TypeKind::Array(a) => a.child,
                    _ => ty,
                };
                if i128::from(self.size_of(unit)) != size {
                    return None;
                }
                let offset = usize::try_from(offset as i128 + n).ok()?;
                ComptimePtr::Slot { slot, path, offset }
            }
            ComptimePtr::Bytes {
                bytes,
                offset,
                nul_terminated,
                within,
            } => ComptimePtr::Bytes {
                bytes,
                offset: usize::try_from((offset as i128).checked_add(displacement)?).ok()?,
                nul_terminated,
                within,
            },
            ComptimePtr::Global { id, offset } => ComptimePtr::Global {
                id,
                offset: i64::try_from(i128::from(offset).checked_add(displacement)?).ok()?,
            },
            _ => return None,
        }))
    }

    pub(super) fn eval_comptime_index(
        &mut self,
        file: FileId,
        span: Span,
        mut base: TypedComptime,
        idx: usize,
    ) -> EvalFlow {
        if base.val.targets_global() {
            base.val = ComptimeVal::RuntimeValue;
        }
        // A single-item pointer to a tuple or a vector indexes its pointee.
        if let TypeKind::Pointer(p) = self.types.get(base.ty).clone()
            && p.size == PtrSize::One
        {
            self.ensure_type_laid_out(p.child);
            if matches!(self.types.get(p.child), TypeKind::Struct(s) if s.is_tuple)
                || matches!(self.types.get(p.child), TypeKind::Vector(_))
            {
                let val = match base.val {
                    ComptimeVal::RuntimeValue => ComptimeVal::RuntimeValue,
                    ref v => match self.read_comptime_ptr(v, p.child) {
                        Some(v) => v,
                        None => return EvalFlow::Err,
                    },
                };
                let pointee = TypedComptime::new(p.child, val);
                return self.eval_comptime_index(file, span, pointee, idx);
            }
        }
        let elem_ty = match self.types.get(base.ty) {
            TypeKind::Array(a) => a.child,
            TypeKind::Vector(v) => v.child,
            TypeKind::Pointer(p) => match self.types.get(p.child) {
                TypeKind::Array(a) if p.size == PtrSize::One => a.child,
                _ => p.child,
            },
            TypeKind::Struct(s) if s.is_tuple => {
                if let Some(f) = s.fields.get(idx) {
                    if let Some(ci) = f.comptime_val_idx.filter(|_| f.is_comptime) {
                        return EvalFlow::Value(self.comptime_defaults[ci].clone());
                    }
                    if matches!(base.val, ComptimeVal::RuntimeValue) {
                        return EvalFlow::Value(TypedComptime::new(
                            f.ty,
                            ComptimeVal::RuntimeValue,
                        ));
                    }
                    if let ComptimeVal::Struct(ref vals) = base.val
                        && let Some(v) = vals.get(idx)
                    {
                        return EvalFlow::Value(TypedComptime::new(f.ty, v.clone()));
                    }
                }
                return EvalFlow::Err;
            }
            _ => TypeId::U8,
        };
        if matches!(base.val, ComptimeVal::RuntimeValue) {
            return EvalFlow::Value(TypedComptime::new(elem_ty, ComptimeVal::RuntimeValue));
        }
        if let Some(elems) = self.extract_val_list(&base.val) {
            if let Some(v) = elems.get(idx) {
                return EvalFlow::Value(TypedComptime::new(elem_ty, v.clone()));
            }
            // Sentinel access at index == len.
            if idx == elems.len() {
                let sent = match self.types.get(base.ty) {
                    TypeKind::Array(a) => a.sentinel,
                    TypeKind::Pointer(p) => p.sentinel.or_else(|| match self.types.get(p.child) {
                        TypeKind::Array(a) => a.sentinel,
                        _ => None,
                    }),
                    _ => None,
                };
                if let Some(s) = sent.or_else(|| self.pointee_sentinel(&base.val)) {
                    let v = self.types.sentinel_val(s).clone();
                    return EvalFlow::Value(TypedComptime::new(elem_ty, v));
                }
            }
            self.err(
                file,
                span,
                format!("comptime index {idx} out of bounds (len {})", elems.len()),
            );
            return EvalFlow::Err;
        }
        // Under @TypeOf an element's type and alignment need no read of
        // the underlying storage. Still check any bounds the type gives.
        if self.typeof_operand {
            let bounds = match self.types.get(base.ty) {
                TypeKind::Array(a) => Some((a.len, a.sentinel)),
                TypeKind::Pointer(p) => match p.size {
                    PtrSize::One => match self.types.get(p.child) {
                        TypeKind::Array(a) => Some((a.len, a.sentinel)),
                        _ => return EvalFlow::Err,
                    },
                    PtrSize::Slice => match base.val {
                        ComptimeVal::Slice { len, .. } => Some((len as u64, p.sentinel)),
                        _ => None,
                    },
                    PtrSize::Many | PtrSize::C if matches!(base.val, ComptimeVal::Undef) => {
                        self.err(
                            file,
                            span,
                            "use of undefined value here causes illegal behavior",
                        );
                        return EvalFlow::Err;
                    }
                    _ => None,
                },
                _ => return EvalFlow::Err,
            };
            if let Some((len, sentinel)) = bounds
                && !in_bounds(idx, len, sentinel)
            {
                self.err(
                    file,
                    span,
                    format!("index {idx} outside array of length {len}"),
                );
                return EvalFlow::Err;
            }
            return EvalFlow::Value(TypedComptime::new(elem_ty, ComptimeVal::RuntimeValue));
        }
        EvalFlow::Err
    }

    /// `base[lo..hi :sentinel]`, `lo` `None` where only known at run time,
    /// the sentinel with the file and span it is written at; `place` is the
    /// array place a run-time array `base` is in.
    fn eval_comptime_slice(
        &mut self,
        base: TypedComptime,
        lo_known: Option<usize>,
        hi: SliceEnd,
        sentinel: Option<(FileId, Span, TypedComptime)>,
        place: Option<PlaceAttrs>,
    ) -> EvalFlow {
        let lo = lo_known.unwrap_or(0);
        let (elem_ty, is_const, type_len) = match self.types.get(base.ty).clone() {
            TypeKind::Array(a) => (a.child, true, Some(a.len as usize)),
            TypeKind::Pointer(p) => match self.types.get(p.child).clone() {
                TypeKind::Array(a) if p.size == PtrSize::One => {
                    (a.child, p.is_const, Some(a.len as usize))
                }
                _ => (p.child, p.is_const, None),
            },
            _ => (TypeId::U8, true, None),
        };
        let sent_at = sentinel.as_ref().map(|(f, s, _)| (*f, *s));
        let sentinel = sentinel.map(|(file, span, v)| {
            let v = self.coerce_comptime(file, span, v, elem_ty);
            self.types.intern_sentinel(v.val)
        });
        // A comptime-known slice has a comptime-known length, as in Zig.
        let base_len = type_len.or(match &base.val {
            ComptimeVal::Slice { len, .. } => Some(*len),
            ComptimeVal::Bytes(b) => Some(b.len()),
            _ => None,
        });
        let end = match hi {
            SliceEnd::Len => base_len,
            SliceEnd::Explicit(e) => e,
        };
        let new_len = end.unwrap_or(0).saturating_sub(lo);
        let attrs = (self.types.pointee_place(base.ty).or(place)).unwrap_or(PlaceAttrs {
            is_const,
            ..Default::default()
        });
        let ends_at_len = matches!(hi, SliceEnd::Len) || (end.is_some() && end == base_len);
        let seq_sentinel = self.types.seq_sentinel(base.ty);
        let open_ptr = matches!(hi, SliceEnd::Len)
            && matches!(self.types.get(base.ty), TypeKind::Pointer(p) if matches!(p.size, PtrSize::Many | PtrSize::C));
        let result_ty = if open_ptr {
            if let Some((file, span)) = sent_at
                && sentinel != seq_sentinel
            {
                self.err(
                    file,
                    span,
                    "sentinel-terminated slicing of many-item pointer must match existing sentinel",
                );
                return EvalFlow::Err;
            }
            self.types.offset_ptr(base.ty, lo_known.map(|l| l as u64))
        } else {
            self.types.slice_result_ty(
                elem_ty,
                attrs,
                lo_known.map(|l| l as u64),
                end.map(|e| e as u64),
                ends_at_len,
                seq_sentinel,
                sentinel,
            )
        };
        let to_array =
            matches!(self.types.get(result_ty), TypeKind::Pointer(p) if p.size == PtrSize::One);
        let value = |ptr: ComptimePtr| match to_array {
            true => ComptimeVal::Ptr(ptr),
            false => ComptimeVal::Slice { ptr, len: new_len },
        };
        if self.typeof_operand && matches!(base.val, ComptimeVal::Undef) {
            return EvalFlow::Value(TypedComptime::new(result_ty, ComptimeVal::RuntimeValue));
        }
        if (open_ptr || to_array && matches!(base.val, ComptimeVal::Int(_)))
            && let Some(lo) = lo_known.filter(|_| !matches!(base.val, ComptimeVal::RuntimeValue))
        {
            return match self.offset_comptime_ptr(&base.val, elem_ty, lo as i128) {
                Some(v) => EvalFlow::Value(TypedComptime::new(result_ty, v)),
                None => EvalFlow::Err,
            };
        }
        if matches!(base.val, ComptimeVal::RuntimeValue) || lo_known.is_none() || end.is_none() {
            return EvalFlow::Value(TypedComptime::new(result_ty, ComptimeVal::RuntimeValue));
        }
        match base.val {
            ComptimeVal::Slice {
                ptr: ComptimePtr::Slot { slot, path, offset },
                ..
            }
            | ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                let mut path = path;
                if matches!(self.types.get(base.ty), TypeKind::Pointer(p) if p.size==PtrSize::One && !matches!(self.types.get(p.child),TypeKind::Array(_)))
                {
                    path.push(ComptimePathStep::Single);
                }
                let Some(offset) = offset.checked_add(lo) else {
                    return EvalFlow::Err;
                };
                let ptr = ComptimePtr::Slot { slot, path, offset };
                return EvalFlow::Value(TypedComptime::new(result_ty, value(ptr)));
            }
            _ => {}
        }
        let sub_sentinel = match self.types.get(result_ty) {
            TypeKind::Pointer(p) => p.sentinel.or_else(|| match self.types.get(p.child) {
                TypeKind::Array(a) => a.sentinel,
                _ => None,
            }),
            _ => None,
        };
        if elem_ty == TypeId::U8
            && let Some(bytes) = base.val.as_bytes(&self.heap, &self.types)
        {
            let stop = end.unwrap_or(bytes.len()).min(bytes.len());
            // A slice of a pointer's bytes is into the string they are part of.
            let within = match &base.val {
                ComptimeVal::Ptr(ComptimePtr::Bytes {
                    bytes,
                    offset,
                    nul_terminated,
                    within,
                })
                | ComptimeVal::Slice {
                    ptr:
                        ComptimePtr::Bytes {
                            bytes,
                            offset,
                            nul_terminated,
                            within,
                        },
                    ..
                } => Some(Box::new(match within.as_deref() {
                    Some(w) => BytesWithin {
                        start: w.start + offset + lo,
                        ..w.clone()
                    },
                    None => BytesWithin {
                        bytes: bytes.clone(),
                        start: offset + lo,
                        nul_terminated: *nul_terminated,
                    },
                })),
                _ => None,
            };
            let ptr = ComptimePtr::Bytes {
                bytes: bytes.get(lo..stop).unwrap_or(&[]).to_vec(),
                offset: 0,
                nul_terminated: sub_sentinel == Some(Sentinel::ZERO),
                within,
            };
            return EvalFlow::Value(TypedComptime::new(result_ty, value(ptr)));
        }
        if let Some(elems) = self.extract_val_list(&base.val) {
            let stop = end.unwrap_or(elems.len()).min(elems.len());
            let sub = elems.get(lo..stop).unwrap_or(&[]).to_vec();
            let arr_ty = self
                .types
                .intern_array(sub.len() as u64, elem_ty, sub_sentinel);
            let ptr = ComptimePtr::Const {
                val: Box::new(ComptimeVal::Array(sub)),
                ty: arr_ty,
            };
            return EvalFlow::Value(TypedComptime::new(result_ty, value(ptr)));
        }
        if let ComptimeVal::Ptr(ComptimePtr::Global { id, offset })
        | ComptimeVal::Slice {
            ptr: ComptimePtr::Global { id, offset },
            ..
        } = base.val
        {
            let offset = offset + (lo as u64 * self.size_of(elem_ty)) as i64;
            let ptr = ComptimePtr::Global { id, offset };
            return EvalFlow::Value(TypedComptime::new(result_ty, value(ptr)));
        }
        EvalFlow::Err
    }

    /// The call `callee_expr(arg_exprs)` at `call`, an inline call when an
    /// `.always_inline` modifier makes it one.
    fn eval_comptime_call(
        &mut self,
        (call, cid): (CallSite, ContainerId),
        frame: &mut EvalFrame,
        callee_expr: ExprId,
        arg_exprs: &[ExprId],
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let (file, span) = (call.file, call.span);
        // Check for method call `obj.method(args...)` or decl-literal call `.method(args...)`.
        let ce = self.files[file.0 as usize].ast.expr(callee_expr).clone();
        if let ExprKind::EnumLiteral(ref mname) = ce.kind
            && let Some(tt) = target_ty
            && let Some(tcid) = self
                .types
                .container_id_of(self.types.decl_literal_scope(tt))
            && let Some(key) = self
                .resolve_container_decl(tcid, mname)
                .and_then(|b| b.fn_template(&self.types).cloned())
        {
            let vals = match self.eval_call_args(file, cid, frame, Some(&key), vec![], arg_exprs) {
                Ok(vals) => vals,
                Err(flow) => return flow,
            };
            return match self.call_comptime_fn(&key, &vals, call) {
                Some(v) => EvalFlow::Value(v),
                None => EvalFlow::Err,
            };
        }
        if let ExprKind::Field { base, name, .. } = ce.kind {
            let base_val = match self.eval_expr_flow(file, cid, frame, base, None) {
                EvalFlow::Value(v) => v,
                other => return other,
            };
            // Namespace call: `Mod.func(...)` (base is `Type`).
            if base_val.ty == TypeId::TYPE {
                let target_t = match base_val.val.as_type() {
                    Some(t) => t,
                    None => return EvalFlow::Err,
                };
                if let Some(tcid) = self.types.container_id_of(target_t)
                    && let Some(key) = self
                        .resolve_container_decl(tcid, &name)
                        .and_then(|b| b.fn_template(&self.types).cloned())
                {
                    let vals = match self.eval_call_args(
                        file,
                        cid,
                        frame,
                        Some(&key),
                        vec![],
                        arg_exprs,
                    ) {
                        Ok(vals) => vals,
                        Err(flow) => return flow,
                    };
                    return match self.call_comptime_fn(&key, &vals, call) {
                        Some(v) => EvalFlow::Value(v),
                        None => EvalFlow::Err,
                    };
                }
            } else {
                // Method call: `val.method(args...)` where `val` is a struct/enum/union (or pointer to one).
                let recv_struct_ty = match self.types.get(base_val.ty) {
                    TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
                    _ => base_val.ty,
                };
                if let Some(tcid) = self.types.container_id_of(recv_struct_ty)
                    && let Some(binding) = self.resolve_container_decl(tcid, &name)
                    && (binding.fn_template(&self.types).is_some()
                        || self.typeof_operand && binding.extern_fn().is_some())
                {
                    let key = binding.fn_template(&self.types);
                    let sig = binding
                        .extern_fn()
                        .and_then(|(_, ty)| match self.types.get(ty) {
                            TypeKind::Fn(sig) => Some(sig.clone()),
                            _ => None,
                        });
                    let first = match key {
                        Some(k) => self.param_result_type(k, 0, &[]),
                        None => sig.as_ref().and_then(|f| f.params.first().copied()),
                    };
                    let needs_ptr = first.is_some_and(|ty| {
                        matches!(self.types.get(self.receiver_type(ty)), TypeKind::Pointer(_))
                    });
                    let self_arg = if needs_ptr
                        && !matches!(self.types.get(base_val.ty), TypeKind::Pointer(_))
                    {
                        if let Some((slot, path, elem_ty, attrs)) =
                            self.resolve_var_place(file, cid, frame, base)
                        {
                            let pty = self.types.place_ptr(elem_ty, attrs);
                            TypedComptime::new(
                                pty,
                                ComptimeVal::Ptr(ComptimePtr::Slot {
                                    slot,
                                    path,
                                    offset: 0,
                                }),
                            )
                        } else if let Some((id, offset, ty, attrs)) =
                            self.resolve_comptime_global_lvalue(file, cid, frame, base)
                        {
                            // A global receiver is its own place, not a copy.
                            let pty = self.types.place_ptr(ty, attrs);
                            TypedComptime::new(pty, self.global_addr(id, offset))
                        } else if self.in_runtime_local(file, frame, base) {
                            // An implicit address in a method call has the
                            // same qualifiers as an explicit `&receiver`.
                            let attrs = self.runtime_place_attrs(file, cid, frame, base);
                            let pty = self.types.place_ptr(base_val.ty, attrs);
                            TypedComptime::new(pty, ComptimeVal::RuntimeValue)
                        } else {
                            let pty = self.types.intern_one_ptr(base_val.ty, true);
                            TypedComptime::new(
                                pty,
                                ComptimeVal::Ptr(ComptimePtr::Const {
                                    val: Box::new(base_val.val),
                                    ty: base_val.ty,
                                }),
                            )
                        }
                    } else if !needs_ptr
                        && matches!(self.types.get(base_val.ty), TypeKind::Pointer(_))
                    {
                        let deref = self
                            .read_comptime_ptr(&base_val.val, recv_struct_ty)
                            .unwrap_or(base_val.val);
                        TypedComptime::new(recv_struct_ty, deref)
                    } else {
                        base_val
                    };
                    let Some(key) = key else {
                        let Some(mut sig) = sig.filter(|f| !f.params.is_empty()) else {
                            self.err(file, span, "method requires a receiver parameter");
                            return EvalFlow::Err;
                        };
                        self.coerce_comptime(file, ce.span, self_arg, sig.params.remove(0));
                        return self.eval_call_type(file, cid, frame, span, &sig, arg_exprs);
                    };
                    let vals = match self.eval_call_args(
                        file,
                        cid,
                        frame,
                        Some(key),
                        vec![self_arg],
                        arg_exprs,
                    ) {
                        Ok(vals) => vals,
                        Err(flow) => return flow,
                    };
                    return match self.call_comptime_fn(key, &vals, call) {
                        Some(v) => EvalFlow::Value(v),
                        None => EvalFlow::Err,
                    };
                }
            }
        }

        let callee_val = match self.eval_expr_flow(file, cid, frame, callee_expr, None) {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        let key = callee_val.fn_template(&self.types);
        if self.typeof_operand && key.is_none() {
            let ty = match self.types.get(callee_val.ty) {
                TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
                _ => callee_val.ty,
            };
            if let TypeKind::Fn(sig) = self.types.get(ty).clone()
                && !sig.is_generic(&self.types)
            {
                return self.eval_call_type(file, cid, frame, span, &sig, arg_exprs);
            }
        }
        let vals = match self.eval_call_args(file, cid, frame, key, vec![], arg_exprs) {
            Ok(vals) => vals,
            Err(flow) => return flow,
        };
        if let Some(key) = key {
            return match self.call_comptime_fn(key, &vals, call) {
                Some(v) => EvalFlow::Value(v),
                None => EvalFlow::Err,
            };
        }
        match callee_val.val {
            ComptimeVal::FnConcrete(fid) | ComptimeVal::Ptr(ComptimePtr::Fn(fid))
                if let Some((key, bound)) = self.fn_origins.get(&fid).cloned() =>
            {
                let mut runtime = vals.into_iter();
                let args: Vec<_> = (bound.into_iter())
                    .map_while(|b| b.or_else(|| runtime.next()))
                    .collect();
                match self.call_comptime_fn(&key, &args, call) {
                    Some(v) => EvalFlow::Value(v),
                    None => EvalFlow::Err,
                }
            }
            _ => {
                self.err(file, span, "expression is not callable at comptime");
                EvalFlow::Err
            }
        }
    }

    /// A call through an extern declaration or a function pointer in
    /// `@TypeOf` has a signature but need not have a body to evaluate.
    fn eval_call_type(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        span: Span,
        sig: &FnTypeInfo,
        args: &[ExprId],
    ) -> EvalFlow {
        let n = sig.params.len();
        if args.len() < n || !sig.is_varargs && args.len() != n {
            let min = if sig.is_varargs { "at least " } else { "" };
            self.err(
                file,
                span,
                format!("expected {min}{n} argument(s), found {}", args.len()),
            );
            return EvalFlow::Err;
        }
        for (i, &arg) in args.iter().enumerate() {
            let target = sig.params.get(i).copied();
            let val = match self.eval_expr_flow(file, cid, frame, arg, target) {
                EvalFlow::Value(v) => v,
                flow => return flow,
            };
            if let Some(ty) = target {
                let at = self.files[file.0 as usize].ast.expr(arg).span;
                self.coerce_comptime(file, at, val, ty);
            }
        }
        EvalFlow::Value(TypedComptime::new(sig.ret, ComptimeVal::RuntimeValue))
    }

    /// Appends the values of `arg_exprs` to `vals`, each evaluated with its
    /// parameter's type in `key` as the result type when that type resolves.
    fn eval_call_args(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        key: Option<&FnTemplateKey>,
        mut vals: Vec<TypedComptime>,
        arg_exprs: &[ExprId],
    ) -> Result<Vec<TypedComptime>, EvalFlow> {
        for &ae in arg_exprs {
            let target = key.and_then(|k| self.param_result_type(k, vals.len(), &vals));
            match self.eval_expr_flow(file, cid, frame, ae, target) {
                EvalFlow::Value(v) => vals.push(v),
                other => return Err(other),
            }
        }
        Ok(vals)
    }

    /// The type of parameter `idx` of `key` over the arguments `prior` before
    /// it, or `None` for `anytype` and a type that does not resolve.
    fn param_result_type(
        &mut self,
        key: &FnTemplateKey,
        idx: usize,
        prior: &[TypedComptime],
    ) -> Option<TypeId> {
        if let Some(t) = self.signature_type(key, Some(idx)) {
            return Some(t);
        }
        let DeclKind::Fn(fdecl) = &self.files[key.file.0 as usize].ast.decl(key.decl).kind else {
            return None;
        };
        let ParamType::Expr(te) = fdecl.proto.params.get(idx)?.ty else {
            return None;
        };
        let names: Vec<_> = fdecl.proto.params[..idx]
            .iter()
            .map(|p| p.name.clone())
            .collect();
        let env: BTreeMap<_, _> = (names.into_iter().zip(prior))
            .filter_map(|(n, v)| Some((n?, v.clone())))
            .collect();
        let (cp, stop) = (self.checkpoint(), self.comptime_stop);
        let ty = self.eval_type_expr(key.file, key.container, &const_env(&env), te);
        if self.reported_since(cp) {
            self.rollback(cp);
            self.comptime_stop = stop;
            return None;
        }
        ty.filter(|&t| t != TypeId::GENERIC)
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
            return EvalFlow::Value(TypedComptime::new(arr_ty, ComptimeVal::Array(elems)));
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
            let at = first.map_or(span, |v| self.files[file.0 as usize].ast.expr(v).span);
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
                    return EvalFlow::Value(TypedComptime::new(ty, ComptimeVal::Struct(vals)));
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
                    return EvalFlow::Value(TypedComptime::new(ty, ComptimeVal::Array(elems)));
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
                    return EvalFlow::Value(TypedComptime::new(ty, ComptimeVal::Vector(elems)));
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
                                val: Box::new(ComptimeVal::Array(elems)),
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
        EvalFlow::Value(TypedComptime::new(sty, ComptimeVal::Struct(vals)))
    }

    fn eval_comptime_block(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        label: Option<&str>,
        stmts: &[StmtId],
    ) -> EvalFlow {
        frame.push_scope();
        let mut flow = EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void));
        for &sid in stmts {
            let stmt = self.files[file.0 as usize].ast.stmt(sid).clone();
            flow = self.eval_comptime_stmt(file, cid, frame, &stmt);
            match &flow {
                EvalFlow::Value(_) => {}
                EvalFlow::Break {
                    label: bl,
                    value: bv,
                } => {
                    if label.is_some() && bl.as_deref() == label {
                        flow = EvalFlow::Value(bv.clone());
                    }
                    break;
                }
                _ => break,
            }
        }
        let cleanups = frame.take_cleanups();
        let mut failed = false;
        let ret_err_code = match &flow {
            EvalFlow::Return(v) => match &v.val {
                ComptimeVal::Error(c) | ComptimeVal::ErrorUnion(Err(c)) => Some(*c),
                _ => None,
            },
            _ => None,
        };
        for item in cleanups.into_iter().rev() {
            match item {
                DeferItem::Defer(d) => {
                    let r = self.eval_expr_flow(file, cid, frame, d, None);
                    if matches!(self.used_result(file, d, r), EvalFlow::Err) {
                        failed = true;
                        break;
                    }
                }
                DeferItem::ErrDefer { capture, body } => {
                    if let Some(code) = ret_err_code {
                        frame.push_scope();
                        if let Some(cname) = capture {
                            frame.insert(
                                cname,
                                LocalSlot::Const(TypedComptime::new(
                                    TypeId::ANYERROR,
                                    ComptimeVal::Error(code),
                                )),
                            );
                        }
                        let r = self.eval_expr_flow(file, cid, frame, body, None);
                        frame.pop_scope();
                        if matches!(self.used_result(file, body, r), EvalFlow::Err) {
                            failed = true;
                            break;
                        }
                    }
                }
            }
        }
        frame.pop_scope();
        if failed {
            return EvalFlow::Err;
        }
        flow
    }

    fn eval_comptime_stmt(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        stmt: &Stmt,
    ) -> EvalFlow {
        match &stmt.kind {
            StmtKind::VarDecl(vd) => {
                let env = frame.env();
                let explicit_ty = vd.ty.and_then(|e| self.eval_type_expr(file, cid, &env, e));
                let align = vd
                    .align
                    .and_then(|e| self.resolve_align(file, cid, &env, e));
                // Zig allocates a variable, and a constant whose initializer
                // takes it as its result location.
                let alloc = !vd.is_const || vd.init.is_some_and(|ie| self.is_init_expr(file, ie));
                let reason = match vd.is_const {
                    true => LayoutReason::Constant,
                    false => LayoutReason::Variable,
                };
                if let Some(t) = explicit_ty.filter(|_| alloc)
                    && !self.ensure_layout_resolved(file, stmt.span, t, reason)
                {
                    return EvalFlow::Err;
                }
                if let Some(ie) = vd.init {
                    self.name_local_container(file, cid, stmt.span, ie, &vd.name);
                }
                let val = if let Some(ie) = vd.init {
                    match self.eval_expr_flow(file, cid, frame, ie, explicit_ty) {
                        EvalFlow::Value(v) => v,
                        other => return other,
                    }
                } else {
                    TypedComptime::new(explicit_ty.unwrap_or(TypeId::VOID), ComptimeVal::Undef)
                };
                let ty = explicit_ty.unwrap_or(val.ty);
                let coerced = self.coerce_comptime(file, stmt.span, val, ty);
                let init_val = if matches!(coerced.val, ComptimeVal::Undef) && !vd.is_const {
                    self.ensure_type_fields_deep(ty);
                    default_undef_val(&self.types, ty)
                } else {
                    coerced.val
                };
                if vd.is_const {
                    frame.insert(
                        vd.name.clone(),
                        LocalSlot::Const(TypedComptime::new(ty, init_val)),
                    );
                } else {
                    let slot = self.heap.alloc(ty, init_val);
                    if let Some(a) = align {
                        self.heap.set_align(slot, a);
                    }
                    frame.insert(vd.name.clone(), LocalSlot::Var { slot, ty });
                }
                EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            StmtKind::Destructure { targets, value, .. } => {
                let rhs = match self.eval_expr_flow(file, cid, frame, *value, None) {
                    EvalFlow::Value(v) => v,
                    other => return other,
                };
                self.ensure_fields(rhs.ty);
                let elems = self.extract_val_list(&rhs.val).unwrap_or_default();
                for (i, t) in targets.iter().enumerate() {
                    let ev = elems.get(i).cloned().unwrap_or(ComptimeVal::Undef);
                    let ety = match self.types.get(rhs.ty) {
                        TypeKind::Struct(s) => s
                            .fields
                            .get(i)
                            .map(|f| f.ty)
                            .unwrap_or(TypeId::COMPTIME_INT),
                        TypeKind::Array(a) => a.child,
                        TypeKind::Vector(v) => v.child,
                        _ => TypeId::COMPTIME_INT,
                    };
                    match t {
                        DestructureTarget::VarDecl {
                            is_const, name, ty, ..
                        } => {
                            let env = frame.env();
                            let dst_ty = ty
                                .and_then(|e| self.eval_type_expr(file, cid, &env, e))
                                .unwrap_or(ety);
                            let c = self.coerce_comptime(
                                file,
                                stmt.span,
                                TypedComptime::new(ety, ev),
                                dst_ty,
                            );
                            if *is_const {
                                frame.insert(name.clone(), LocalSlot::Const(c));
                            } else {
                                let slot = self.heap.alloc(dst_ty, c.val);
                                frame.insert(name.clone(), LocalSlot::Var { slot, ty: dst_ty });
                            }
                        }
                        DestructureTarget::Expr(le) => {
                            if matches!(
                                &self.files[file.0 as usize].ast.expr(*le).kind,
                                ExprKind::Ident(n) if n == "_"
                            ) {
                                continue;
                            }
                            let Some((slot, path, dst_ty)) =
                                self.comptime_store_place(file, cid, frame, *le)
                            else {
                                return EvalFlow::Err;
                            };
                            let c = self.coerce_comptime(
                                file,
                                stmt.span,
                                TypedComptime::new(ety, ev),
                                dst_ty,
                            );
                            self.heap.write_path(&self.types, slot, &path, c.val);
                        }
                    }
                }
                EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            StmtKind::Assign { lhs, op, rhs } => {
                // Discard `_ = rhs;`
                if matches!(
                    &self.files[file.0 as usize].ast.expr(*lhs).kind,
                    ExprKind::Ident(n) if n == "_"
                ) {
                    return match self.eval_expr_flow(file, cid, frame, *rhs, None) {
                        EvalFlow::Value(v) => {
                            let span = self.files[file.0 as usize].ast.expr(*rhs).span;
                            if !self.ensure_result_non_error(file, span, v.ty) {
                                return EvalFlow::Err;
                            }
                            EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
                        }
                        other => other,
                    };
                }
                let Some((slot, path, dst_ty)) = self.comptime_store_place(file, cid, frame, *lhs)
                else {
                    return EvalFlow::Err;
                };
                let rhs_ty = self.compound_operand_type(*op, dst_ty);
                let rhs_val = match self.eval_expr_flow(file, cid, frame, *rhs, rhs_ty) {
                    EvalFlow::Value(v) => v,
                    other => return other,
                };
                let cur = self
                    .heap
                    .read_path(&self.types, slot, &path)
                    .unwrap_or(ComptimeVal::Undef);
                let Some(new_val) =
                    self.apply_comptime_compound_op(file, stmt.span, *op, dst_ty, cur, rhs_val)
                else {
                    return EvalFlow::Err;
                };
                self.heap.write_path(&self.types, slot, &path, new_val);
                EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            StmtKind::Comptime(e) => {
                self.full_comptime_scope(|s| s.eval_expr_flow(file, cid, frame, *e, None))
            }
            StmtKind::Expr(e) | StmtKind::NoSuspend(e) => {
                let flow = self.eval_flow_in(file, cid, frame, *e, None, true);
                self.used_result(file, *e, flow)
            }
            StmtKind::Defer { body } => {
                if let Some(c) = frame.cleanups.last_mut() {
                    c.push(DeferItem::Defer(*body));
                }
                EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            StmtKind::ErrDefer { capture, body } => {
                if let Some(c) = frame.cleanups.last_mut() {
                    c.push(DeferItem::ErrDefer {
                        capture: capture.as_ref().map(|c| c.name.clone()),
                        body: *body,
                    });
                }
                EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
        }
    }

    /// `cur op= rhs` for a destination of type `ty`: `rhs` coerced to its
    /// result type, then the operator.
    pub(crate) fn apply_comptime_compound_op(
        &mut self,
        file: FileId,
        span: Span,
        op: AssignOp,
        ty: TypeId,
        cur: ComptimeVal,
        rhs: TypedComptime,
    ) -> Option<ComptimeVal> {
        let Some(bop) = op.binary() else {
            return Some(self.coerce_comptime(file, span, rhs, ty).val);
        };
        let rhs = match self.compound_operand_type(op, ty) {
            Some(t) => self.coerce_comptime(file, span, rhs, t),
            None => rhs,
        };
        match self.eval_binary_values(file, span, bop, TypedComptime::new(ty, cur), rhs) {
            EvalFlow::Value(v) => Some(self.coerce_comptime(file, span, v, ty).val),
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_comptime_if(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        cond: ExprId,
        capture: Option<&Capture>,
        then_expr: ExprId,
        else_capture: Option<&Capture>,
        else_expr: Option<ExprId>,
        target_ty: Option<TypeId>,
        by_ref: bool,
    ) -> EvalFlow {
        let branch = |s: &mut Self, frame: &mut EvalFrame, e| {
            if by_ref {
                s.eval_addr_of(file, cid, frame, e, target_ty)
            } else {
                s.eval_expr_flow(file, cid, frame, e, target_ty)
            }
        };
        let cv = match self.eval_expr_flow(file, cid, frame, cond, None) {
            EvalFlow::Value(v) => self.null_tested(v),
            other => return other,
        };
        let cv = self.capture_condition(cv, capture);
        if self.typeof_operand && matches!(cv.val, ComptimeVal::RuntimeValue) {
            let branches = [(Some(then_expr), capture), (else_expr, else_capture)];
            return self.typeof_branches(file, cid, frame, cv.ty, &branches, target_ty);
        }
        if self.runtime_cond(file, cond, &cv) {
            return EvalFlow::Err;
        }
        match self.types.get(cv.ty).clone() {
            // `null` holds no payload.
            TypeKind::Null if capture.is_some() => match else_expr {
                Some(ee) => branch(self, frame, ee),
                None => EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void)),
            },
            TypeKind::Optional(inner_ty) => match cv.val {
                ComptimeVal::Optional(Some(inner)) => {
                    frame.push_scope();
                    if let Some(cap) = capture {
                        let step = (cv.ty, Some(ComptimePathStep::Payload));
                        let place = (cap.is_ptr)
                            .then(|| self.operand_place(file, cid, frame, cond))
                            .flatten();
                        let bound = self.bind_payload(cap.is_ptr, place, step, inner_ty, *inner);
                        frame.insert(cap.name.clone(), LocalSlot::Const(bound));
                    }
                    let r = branch(self, frame, then_expr);
                    frame.pop_scope();
                    r
                }
                _ => {
                    if let Some(ee) = else_expr {
                        branch(self, frame, ee)
                    } else {
                        EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
                    }
                }
            },
            TypeKind::ErrorUnion { payload, err } => match cv.val {
                ComptimeVal::ErrorUnion(Ok(inner)) => {
                    frame.push_scope();
                    if let Some(cap) = capture {
                        let step = (cv.ty, Some(ComptimePathStep::Payload));
                        let place = (cap.is_ptr)
                            .then(|| self.operand_place(file, cid, frame, cond))
                            .flatten();
                        let bound = self.bind_payload(cap.is_ptr, place, step, payload, *inner);
                        frame.insert(cap.name.clone(), LocalSlot::Const(bound));
                    }
                    let r = branch(self, frame, then_expr);
                    frame.pop_scope();
                    r
                }
                ComptimeVal::ErrorUnion(Err(code)) => {
                    if let Some(ee) = else_expr {
                        frame.push_scope();
                        if let Some(ec) = else_capture {
                            frame.insert(
                                ec.name.clone(),
                                LocalSlot::Const(TypedComptime::new(err, ComptimeVal::Error(code))),
                            );
                        }
                        let r = branch(self, frame, ee);
                        frame.pop_scope();
                        r
                    } else {
                        EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
                    }
                }
                _ => EvalFlow::Err,
            },
            _ => {
                let cspan = self.files[file.0 as usize].ast.expr(cond).span;
                let Some(taken) = self.comptime_cond(file, cspan, &cv) else {
                    return EvalFlow::Err;
                };
                if taken {
                    branch(self, frame, then_expr)
                } else if let Some(ee) = else_expr {
                    branch(self, frame, ee)
                } else {
                    EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
                }
            }
        }
    }

    /// The type of an @TypeOf operand `if` on a run-time condition: the peer
    /// type of its branches, each analyzed with its capture bound to a run-time
    /// value of the payload or error type.
    fn typeof_branches(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        cond_ty: TypeId,
        branches: &[(Option<ExprId>, Option<&Capture>); 2],
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let (then_ty, else_ty) = match self.types.get(cond_ty) {
            TypeKind::Optional(inner) => (*inner, TypeId::VOID),
            TypeKind::ErrorUnion { err, payload } => (*payload, *err),
            _ => (TypeId::VOID, TypeId::VOID),
        };
        let mut res: Peer = (TypeId::NORETURN, None);
        for (&(body, cap), cap_ty) in branches.iter().zip([then_ty, else_ty]) {
            frame.push_scope();
            if let Some(cap) = cap {
                let ty = if cap.is_ptr {
                    self.types.intern_one_ptr(cap_ty, false)
                } else {
                    cap_ty
                };
                let v = TypedComptime::new(ty, ComptimeVal::RuntimeValue);
                frame.insert(cap.name.clone(), LocalSlot::Const(v));
            }
            let flow = match body {
                Some(body) => self.eval_expr_flow(file, cid, frame, body, target_ty),
                None => EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void)),
            };
            frame.pop_scope();
            let at = body.map(|b| self.files[file.0 as usize].ast.expr(b).span);
            match flow {
                EvalFlow::Value(v) if res.0 == TypeId::NORETURN => res = (v.ty, at),
                EvalFlow::Value(v) => {
                    let span = at.or(res.1).unwrap_or_default();
                    res.0 = self.peer_type_at(file, span, res, (v.ty, at));
                }
                EvalFlow::Err => return EvalFlow::Err,
                _ => {}
            }
        }
        EvalFlow::Value(TypedComptime::new(res.0, ComptimeVal::RuntimeValue))
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_comptime_while(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        label: Option<&str>,
        cond: ExprId,
        capture: Option<&Capture>,
        cont: Option<ExprId>,
        body: ExprId,
        else_capture: Option<&Capture>,
        else_expr: Option<ExprId>,
        target_ty: Option<TypeId>,
        is_statement: bool,
    ) -> EvalFlow {
        loop {
            self.eval_steps += 1;
            if self.eval_steps > self.eval_quota {
                let span = self.files[file.0 as usize].ast.expr(cond).span;
                self.err(file, span, "comptime evaluation exceeded branch quota");
                return EvalFlow::Err;
            }
            let cv = match self.eval_expr_flow(file, cid, frame, cond, None) {
                EvalFlow::Value(v) => self.null_tested(v),
                other => return other,
            };
            let cv = self.capture_condition(cv, capture);
            if self.runtime_cond(file, cond, &cv) {
                return EvalFlow::Err;
            }
            let (keep_going, cap_val, err_code) = match self.types.get(cv.ty).clone() {
                TypeKind::Optional(inner_ty) => match cv.val {
                    ComptimeVal::Optional(Some(v)) => {
                        (true, Some(TypedComptime::new(inner_ty, *v)), None)
                    }
                    _ => (false, None, None),
                },
                TypeKind::ErrorUnion { payload, .. } => match cv.val {
                    ComptimeVal::ErrorUnion(Ok(v)) => {
                        (true, Some(TypedComptime::new(payload, *v)), None)
                    }
                    ComptimeVal::ErrorUnion(Err(c)) => (false, None, Some(c)),
                    _ => (false, None, None),
                },
                _ => {
                    let cspan = self.files[file.0 as usize].ast.expr(cond).span;
                    match self.comptime_cond(file, cspan, &cv) {
                        Some(b) => (b, None, None),
                        None => return EvalFlow::Err,
                    }
                }
            };
            if !keep_going {
                if let Some(ee) = else_expr {
                    frame.push_scope();
                    if let (Some(ec), Some(code)) = (else_capture, err_code) {
                        frame.insert(
                            ec.name.clone(),
                            LocalSlot::Const(TypedComptime::new(
                                TypeId::ANYERROR,
                                ComptimeVal::Error(code),
                            )),
                        );
                    }
                    let r = self.eval_expr_flow(file, cid, frame, ee, target_ty);
                    frame.pop_scope();
                    return self.else_result(file, ee, r, is_statement);
                }
                return EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void));
            }
            frame.push_scope();
            if let (Some(cap), Some(val)) = (capture, cap_val) {
                frame.insert(cap.name.clone(), LocalSlot::Const(val));
            }
            let bf = self.eval_expr_flow(file, cid, frame, body, None);
            let bf = self.used_result(file, body, bf);
            frame.pop_scope();
            match bf {
                EvalFlow::Value(_) => {}
                EvalFlow::Continue { label: cl, .. } => {
                    if cl.is_some() && cl.as_deref() != label {
                        return EvalFlow::Continue {
                            label: cl,
                            value: None,
                        };
                    }
                }
                EvalFlow::Break { label: bl, value } => {
                    if bl.is_none() || bl.as_deref() == label {
                        return EvalFlow::Value(value);
                    }
                    return EvalFlow::Break { label: bl, value };
                }
                other => return other,
            }
            if let Some(ce) = cont {
                let cf = self.eval_expr_flow(file, cid, frame, ce, None);
                match self.used_result(file, ce, cf) {
                    EvalFlow::Value(_) => {}
                    other => return other,
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_comptime_for(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        label: Option<&str>,
        inputs: &[ForInput],
        captures: &[Capture],
        body: ExprId,
        else_expr: Option<ExprId>,
        target_ty: Option<TypeId>,
        is_statement: bool,
    ) -> EvalFlow {
        enum IterSrc {
            List {
                elems: Vec<(ComptimeVal, TypeId)>,
                slot_base: Option<(u32, Vec<ComptimePathStep>, usize)>,
            },
            Range {
                start: usize,
            },
        }
        let mut sources = Vec::with_capacity(inputs.len());
        let mut len: Option<usize> = None;
        for inp in inputs {
            match inp {
                ForInput::Range { start, end } => {
                    let s = match self.eval_usize_operand(file, cid, frame, *start) {
                        EvalFlow::Value(v) => match v.as_usize() {
                            Some(n) => n,
                            None => return EvalFlow::Err,
                        },
                        other => return other,
                    };
                    let e = match end {
                        Some(ee) => match self.eval_usize_operand(file, cid, frame, *ee) {
                            EvalFlow::Value(v) => match v.as_usize() {
                                Some(n) => Some(n),
                                None => return EvalFlow::Err,
                            },
                            other => return other,
                        },
                        None => None,
                    };
                    if let Some(ev) = e {
                        len =
                            Some(len.map_or(ev.saturating_sub(s), |l| l.min(ev.saturating_sub(s))));
                    }
                    sources.push(IterSrc::Range { start: s });
                }
                ForInput::Expr(e) => {
                    let v = match self.eval_expr_flow(file, cid, frame, *e, None) {
                        EvalFlow::Value(v) => v,
                        other => return other,
                    };
                    self.ensure_fields(v.ty);
                    let elems = self.seq_elems(&v).unwrap_or_default();
                    let (typed_elems, _) = self.typed_seq_elems(v.ty, elems);
                    let slot_base = match &v.val {
                        ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset })
                        | ComptimeVal::Slice {
                            ptr: ComptimePtr::Slot { slot, path, offset },
                            ..
                        } => Some((*slot, path.clone(), *offset)),
                        _ => None,
                    };
                    len = Some(len.map_or(typed_elems.len(), |l| l.min(typed_elems.len())));
                    sources.push(IterSrc::List {
                        elems: typed_elems,
                        slot_base,
                    });
                }
            }
        }
        let count = len.unwrap_or(0);
        for i in 0..count {
            self.eval_steps += 1;
            if self.eval_steps > self.eval_quota {
                let span = self.files[file.0 as usize].ast.expr(body).span;
                self.err(file, span, "comptime evaluation exceeded branch quota");
                return EvalFlow::Err;
            }
            frame.push_scope();
            for (src, cap) in sources.iter().zip(captures.iter()) {
                if cap.name == "_" {
                    continue;
                }
                let val = match src {
                    IterSrc::Range { start, .. } => {
                        TypedComptime::new(TypeId::USIZE, ComptimeVal::Int((start + i) as i128))
                    }
                    IterSrc::List { elems, slot_base } => {
                        let (ev, elem_ty) = elems
                            .get(i)
                            .cloned()
                            .unwrap_or((ComptimeVal::Undef, TypeId::VOID));
                        if let Some((slot, base_path, base_off)) = slot_base {
                            let mut p = base_path.clone();
                            p.push(ComptimePathStep::Index(base_off + i));
                            if cap.is_ptr {
                                let pty = self.types.intern_one_ptr(elem_ty, false);
                                TypedComptime::new(
                                    pty,
                                    ComptimeVal::Ptr(ComptimePtr::Slot {
                                        slot: *slot,
                                        path: p,
                                        offset: 0,
                                    }),
                                )
                            } else {
                                let live =
                                    self.heap.read_path(&self.types, *slot, &p).unwrap_or(ev);
                                TypedComptime::new(elem_ty, live)
                            }
                        } else if cap.is_ptr {
                            let pty = self.types.intern_one_ptr(elem_ty, true);
                            TypedComptime::new(
                                pty,
                                ComptimeVal::Ptr(ComptimePtr::Const {
                                    val: Box::new(ev),
                                    ty: elem_ty,
                                }),
                            )
                        } else {
                            TypedComptime::new(elem_ty, ev)
                        }
                    }
                };
                frame.insert(cap.name.clone(), LocalSlot::Const(val));
            }
            let bf = self.eval_expr_flow(file, cid, frame, body, None);
            let bf = self.used_result(file, body, bf);
            frame.pop_scope();
            match bf {
                EvalFlow::Value(_) => {}
                EvalFlow::Continue { label: cl, .. } => {
                    if cl.is_some() && cl.as_deref() != label {
                        return EvalFlow::Continue {
                            label: cl,
                            value: None,
                        };
                    }
                }
                EvalFlow::Break { label: bl, value } => {
                    if bl.is_none() || bl.as_deref() == label {
                        return EvalFlow::Value(value);
                    }
                    return EvalFlow::Break { label: bl, value };
                }
                other => return other,
            }
        }
        if let Some(ee) = else_expr {
            let r = self.eval_expr_flow(file, cid, frame, ee, target_ty);
            self.else_result(file, ee, r, is_statement)
        } else {
            EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
        }
    }

    /// The flow of a loop's `else` branch `e`, whose value a loop statement
    /// does not use.
    fn else_result(
        &mut self,
        file: FileId,
        e: ExprId,
        r: EvalFlow,
        is_statement: bool,
    ) -> EvalFlow {
        match is_statement {
            true => self.used_result(file, e, r),
            false => r,
        }
    }

    /// `flow`, failed when it is the value of `e` and not `void` or
    /// `noreturn`: `e` is a statement, a loop body or continue expression,
    /// or a `defer` body, whose value is not used.
    fn used_result(&mut self, file: FileId, e: ExprId, flow: EvalFlow) -> EvalFlow {
        match flow {
            EvalFlow::Value(v) => {
                let span = self.files[file.0 as usize].ast.expr(e).span;
                match self.ensure_result_used(file, span, v.ty) {
                    true => EvalFlow::Value(v),
                    false => EvalFlow::Err,
                }
            }
            other => other,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_comptime_switch(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        label: Option<&str>,
        cond_expr: ExprId,
        prongs: &[SwitchProng],
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let mut cur_cond = match self.eval_expr_flow(file, cid, frame, cond_expr, None) {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        let mut place = self.operand_place(file, cid, frame, cond_expr);
        let Some(label) = label else {
            return self.eval_switch_prongs(
                file,
                cid,
                frame,
                (cond_expr, place.clone()),
                prongs,
                cur_cond,
                target_ty,
            );
        };
        let operand_ty = cur_cond.ty;
        self.comptime_switches.push(ComptimeSwitch {
            label: String::from(label),
            operand_ty,
            place: None,
        });
        let res = loop {
            let flow = self.eval_switch_prongs(
                file,
                cid,
                frame,
                (cond_expr, place.clone()),
                prongs,
                cur_cond,
                target_ty,
            );
            place = self
                .comptime_switches
                .last_mut()
                .and_then(|sw| sw.place.take());
            match flow {
                EvalFlow::Continue {
                    label: cl,
                    value: Some(next_val),
                } if cl.as_deref() == Some(label) => {
                    self.eval_steps += 1;
                    if self.eval_steps > self.eval_quota {
                        let span = self.files[file.0 as usize].ast.expr(cond_expr).span;
                        self.err(file, span, "comptime evaluation exceeded branch quota");
                        break EvalFlow::Err;
                    }
                    let span = self.files[file.0 as usize].ast.expr(cond_expr).span;
                    cur_cond = self.coerce_comptime(file, span, next_val, operand_ty);
                }
                EvalFlow::Break { label: bl, value } if bl.as_deref() == Some(label) => {
                    break EvalFlow::Value(value);
                }
                other => break other,
            }
        };
        self.comptime_switches.pop();
        res
    }

    /// A plain `else` captures the union itself. A named or inline
    /// prong of a tagged union captures the selected field.
    pub(super) fn switch_payload(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        (expr, place): (ExprId, Option<ComptimePlace>),
        prongs: &[SwitchProng],
        prong: &SwitchProng,
        cond: &TypedComptime,
    ) -> TypedComptime {
        let by_ptr = prong.capture.as_ref().is_some_and(|c| c.is_ptr);
        let (step, ty, val) = match (&cond.val, self.types.get(cond.ty)) {
            (
                ComptimeVal::Union {
                    field_idx: i,
                    payload,
                    ..
                },
                TypeKind::Union(u),
            ) if u.tag_ty.is_some() && (!prong.is_else || prong.is_inline) => {
                let ty = u.fields.get(*i).map_or(TypeId::VOID, |f| f.ty);
                (Some(ComptimePathStep::Field(*i)), ty, (**payload).clone())
            }
            (ComptimeVal::Error(code), TypeKind::ErrorSet(names)) if !names.is_empty() => {
                let mut names = names.clone();
                let mut codes = Vec::new();
                if prong.is_inline {
                    codes.push(*code);
                } else {
                    let listed = if prong.is_else {
                        prongs
                    } else {
                        core::slice::from_ref(prong)
                    };
                    for case in listed.iter().flat_map(|p| &p.cases) {
                        if let SwitchCase::Single(e) = case
                            && let EvalFlow::Value(cv) =
                                self.eval_expr_flow(file, cid, frame, *e, None)
                            && let ComptimeVal::Error(c) = cv.val
                        {
                            codes.push(c);
                        }
                    }
                }
                let rest = prong.is_else && !prong.is_inline;
                names.retain(|n| self.errors_map.get(n).is_some_and(|c| codes.contains(c)) != rest);
                (None, self.types.intern_error_set(names), cond.val.clone())
            }
            _ => (None, cond.ty, cond.val.clone()),
        };
        let field = match step {
            Some(ComptimePathStep::Field(i)) => Some(i),
            _ => None,
        };
        let mut result = self.bind_payload(by_ptr, place.clone(), (cond.ty, step), ty, val);
        if !by_ptr {
            return result;
        }
        let attrs = match place {
            Some((_, _, attrs)) => attrs,
            None if self.is_plain_place(file, expr) => {
                self.runtime_place_attrs(file, cid, frame, expr)
            }
            None => PlaceAttrs {
                is_const: true,
                ..Default::default()
            },
        };
        let Some(i) = field else {
            result.ty = self.types.place_ptr(ty, attrs);
            return result;
        };
        result.ty = self
            .types
            .place_ptr(ty, self.types.field_place(attrs, cond.ty, i));
        if !prong.is_inline
            && prong.cases.len() > 1
            && let TypeKind::Union(u) = self.types.get(cond.ty).clone()
        {
            for case in &prong.cases {
                let SwitchCase::Single(ce) = case else {
                    continue;
                };
                let EvalFlow::Value(tag) = self.eval_expr_flow(file, cid, frame, *ce, u.tag_ty)
                else {
                    continue;
                };
                let Some(i) = u.field_with_tag(&self.types, &tag.val) else {
                    continue;
                };
                let place = self.types.field_place(attrs, cond.ty, i);
                let fptr = self.types.place_ptr(u.fields[i].ty, place);
                let at = self.files[file.0 as usize].ast.expr(*ce).span;
                result.ty =
                    self.peer_type_at(file, prong.span, (result.ty, None), (fptr, Some(at)));
            }
        }
        result
    }

    /// The comptime variable and the path in it that the operand `e` of a
    /// capturing `if`, `switch` or `continue` names, when `e` is a place with
    /// no call in it.
    fn operand_place(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        e: ExprId,
    ) -> Option<ComptimePlace> {
        if !self.is_plain_place(file, e) {
            return None;
        }
        let (slot, path, _, attrs) = self.resolve_var_place(file, cid, frame, e)?;
        Some((slot, path, attrs))
    }

    /// What a capture binds to `val`, of type `ty`, which `step` reaches in
    /// an operand of type `holder` at `place`: the value, or for a `|*x|`
    /// capture (`by_ptr`) a pointer to it there, else to a constant copy.
    pub(super) fn bind_payload(
        &mut self,
        by_ptr: bool,
        place: Option<ComptimePlace>,
        (holder, step): (TypeId, Option<ComptimePathStep>),
        ty: TypeId,
        val: ComptimeVal,
    ) -> TypedComptime {
        if !by_ptr {
            return TypedComptime::new(ty, val);
        }
        let attrs = PlaceAttrs {
            is_const: place.as_ref().is_none_or(|p| p.2.is_const),
            ..Default::default()
        };
        let attrs = match (step.clone(), self.types.get(holder)) {
            (Some(ComptimePathStep::Field(i)), TypeKind::Union(_)) => {
                self.types.field_place(attrs, holder, i)
            }
            _ => attrs,
        };
        let pty = self.types.place_ptr(ty, attrs);
        let ptr = match place {
            Some((slot, mut path, _)) => {
                path.extend(step);
                ComptimePtr::Slot {
                    slot,
                    path,
                    offset: 0,
                }
            }
            None => ComptimePtr::Const {
                val: Box::new(val),
                ty,
            },
        };
        TypedComptime::new(pty, ComptimeVal::Ptr(ptr))
    }

    /// Whether `e` names a place with no call in it, so that resolving it
    /// again evaluates nothing twice.
    fn is_plain_place(&self, file: FileId, mut e: ExprId) -> bool {
        loop {
            match &self.files[file.0 as usize].ast.expr(e).kind {
                ExprKind::Ident(_) => return true,
                ExprKind::Field { base, .. }
                | ExprKind::Deref(base)
                | ExprKind::UnwrapOptional(base)
                | ExprKind::Try(base) => e = *base,
                ExprKind::Index { base, index } => {
                    let ast = &self.files[file.0 as usize].ast;
                    if !matches!(
                        ast.expr(*index).kind,
                        ExprKind::Ident(_) | ExprKind::IntLit(_)
                    ) {
                        return false;
                    }
                    e = *base;
                }
                _ => return false,
            }
        }
    }

    /// Evaluates the prong of `prongs` that `cur_cond` selects, the value of
    /// the operand `cond.0`, at `cond.1` where it is a comptime variable's.
    #[allow(clippy::too_many_arguments)]
    fn eval_switch_prongs(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        (cond_expr, place): (ExprId, Option<ComptimePlace>),
        prongs: &[SwitchProng],
        cur_cond: TypedComptime,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        if cur_cond.val.holds_runtime() && !self.typeof_operand {
            let span = self.files[file.0 as usize].ast.expr(cond_expr).span;
            self.err(file, span, "unable to resolve comptime value");
            return EvalFlow::Err;
        }
        let case_target = match self.types.get(cur_cond.ty) {
            TypeKind::Union(u) if !self.types.is_packed(cur_cond.ty) => u.tag_ty,
            TypeKind::ErrorSet(_) => Some(TypeId::ANYERROR),
            _ => Some(cur_cond.ty),
        };
        let mut matched: Option<&SwitchProng> = None;
        let mut else_prong: Option<&SwitchProng> = None;
        for p in prongs {
            if p.is_else {
                else_prong = Some(p);
                continue;
            }
            for case in &p.cases {
                match case {
                    SwitchCase::Single(ce) => {
                        if let EvalFlow::Value(cv) =
                            self.eval_expr_flow(file, cid, frame, *ce, case_target)
                            && self.comptime_eq(&cur_cond, &cv)
                        {
                            matched = Some(p);
                            break;
                        }
                    }
                    SwitchCase::Range(lo_e, hi_e) => {
                        if let (EvalFlow::Value(lo), EvalFlow::Value(hi)) = (
                            self.eval_expr_flow(file, cid, frame, *lo_e, None),
                            self.eval_expr_flow(file, cid, frame, *hi_e, None),
                        ) && let (Some(v), Some(a), Some(b)) = (
                            switch_value(&self.types, &cur_cond.val, cur_cond.ty),
                            switch_value(&self.types, &lo.val, lo.ty),
                            switch_value(&self.types, &hi.val, hi.ty),
                        ) && a <= v
                            && v <= b
                        {
                            matched = Some(p);
                            break;
                        }
                    }
                    SwitchCase::Unnamed => {
                        if self.types.is_unnamed_enum_value(cur_cond.ty, &cur_cond.val) {
                            matched = Some(p);
                            break;
                        }
                    }
                }
            }
            if matched.is_some() {
                break;
            }
        }
        let Some(prong) = matched.or(else_prong) else {
            let span = self.files[file.0 as usize].ast.expr(cond_expr).span;
            self.err(file, span, "no matching switch prong at comptime");
            return EvalFlow::Err;
        };
        frame.push_scope();
        if let Some(ref cap) = prong.capture
            && cap.name != "_"
        {
            let cap_val = self.switch_payload(
                (file, cid),
                frame,
                (cond_expr, place),
                prongs,
                prong,
                &cur_cond,
            );
            frame.insert(cap.name.clone(), LocalSlot::Const(cap_val));
        }
        if let Some(tcap) = prong.tag_capture.as_ref().map(|c| &c.name)
            && tcap != "_"
        {
            let tag_val = match (&cur_cond.val, self.types.get(cur_cond.ty).clone()) {
                (ComptimeVal::Union { field_idx, .. }, TypeKind::Union(u)) => {
                    let tty = u.tag_ty.unwrap_or(TypeId::COMPTIME_INT);
                    let tag = u.fields.get(*field_idx).map(|f| f.tag().clone());
                    TypedComptime::new(tty, tag.unwrap_or(ComptimeVal::Undef))
                }
                _ => cur_cond.clone(),
            };
            frame.insert(tcap.clone(), LocalSlot::Const(tag_val));
        }
        let res = self.eval_expr_flow(file, cid, frame, prong.body, target_ty);
        frame.pop_scope();
        res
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
