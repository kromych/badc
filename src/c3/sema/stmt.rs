//! Statement checking, control-flow lowering, and foreach desugaring for C3.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Analyzer, GlobalInfo, InitializerContext, LoopTarget, ScopeBinding};
use crate::c3::ast::{
    BinaryOp, CasePattern, FnBody, FnDecl, IfCond, Stmt, StmtKind, TryChainElem, TypeExpr,
    TypeExprKind, VarDecl,
};
use crate::c3::hir::{
    FnId, GlobalId, GlobalInit, LocalId, LocalInfo, TypedCasePattern, TypedExpr, TypedExprKind,
    TypedFn, TypedStmt, TypedStmtKind, TypedSwitchCase,
};
use crate::c3::span::Span;
use crate::c3::types::{ConstVal, TypeId, TypeKind};

/// The diagnostic for a static initializer that is not a constant.
pub(crate) const NOT_CONSTANT: &str = "The expression must be a constant value.";

/// The diagnostic for a non-constant static initializer, and a type whose
/// values are taken as the target type's.
#[derive(Clone, Copy)]
pub(crate) struct InitRule<'a> {
    pub nonconst: &'a str,
    pub own: Option<TypeId>,
}

impl InitRule<'static> {
    pub(crate) const STATIC: Self = InitRule {
        nonconst: NOT_CONSTANT,
        own: None,
    };
}

/// A checked static initializer and its folded value.
#[derive(Debug, Clone)]
pub(crate) struct StaticInit {
    pub ty: TypeId,
    pub expr: TypedExpr,
    pub locals: Vec<LocalInfo>,
    pub value: Option<ConstVal>,
    pub ok: bool,
}

/// The binding shadowed by a compile-time loop variable.
struct CtBinding {
    name: String,
    value: Option<ConstVal>,
    ty: Option<TypeId>,
    type_var: Option<TypeId>,
    untyped: bool,
    uninit: bool,
    uninit_type: bool,
}

impl Analyzer {
    pub(crate) fn check_global_init(&mut self, mname: &str, gid: GlobalId, decl: &VarDecl) {
        self.cur_mod = String::from(mname);
        if decl.is_extern {
            return;
        }
        let ext_only = self
            .unit_external_only
            .get(self.cur_unit_idx)
            .copied()
            .unwrap_or(false);
        if self.global_inits[gid.0 as usize].is_some() {
            return;
        }
        let gty = self.globals[gid.0 as usize].ty;
        let is_inferred = self.is_inferred_len(gty);
        let Some(ref init_expr) = decl.init else {
            self.global_inits[gid.0 as usize] = Some(GlobalInit::Zero);
            return;
        };
        if ext_only
            && !is_inferred
            && let Some(cv) = self.eval_const_for_type(init_expr, gty)
            && let Some(init) = self.global_init_of_value(&cv, gty)
        {
            self.global_inits[gid.0 as usize] = Some(init);
            return;
        }
        self.resolving_globals.insert(gid);
        let si =
            self.check_static_init(Some(gid), Some(gty), init_expr, decl.span, InitRule::STATIC);
        self.resolving_globals.remove(&gid);
        let g = &mut self.globals[gid.0 as usize];
        g.ty = si.ty;
        if si.ok && g.is_const {
            g.const_init = Some(si.expr.clone());
        }
        self.global_inits[gid.0 as usize] = Some(self.static_global_init(si));
    }

    /// A use of global `gid` by name; a use from its own initializer is
    /// circular unless only its address is taken.
    pub(crate) fn use_named_global(&mut self, gid: GlobalId, span: Span) {
        if self.global_inits[gid.0 as usize].is_some() {
            return;
        }
        let inferred = self.is_inferred_len(self.globals[gid.0 as usize].ty);
        // A plain address is already known. An inferred array still needs
        // the declaration to supply the type of the pointer.
        if !inferred
            && (self.operand.address
                || self.initializer.global.is_none()
                || self.in_unevaluated_context)
        {
            return;
        }
        let Ok(i) = self.pending_globals.binary_search_by_key(&gid, |g| g.2) else {
            return;
        };
        let (mname, unit, _, decl) = &self.pending_globals[i];
        if self.resolving_globals.contains(&gid) {
            if inferred {
                self.err_in_unit(
                    *unit,
                    decl.name_span,
                    format!("Recursive definition of '{}'.", decl.name),
                );
            } else {
                self.err(
                    span,
                    "This looks like the initialization of the variable was circular.",
                );
            }
            return;
        }
        let (module, unit, decl) = (mname.clone(), *unit, decl.clone());
        self.in_decl_context(&module, unit, None, |this| {
            this.check_global_init(&module, gid, &decl)
        });
    }

    /// Checks the initializer of a global or constant against `gty`, None for
    /// an untyped constant; an inferred length is taken from the initializer.
    pub(crate) fn check_static_init(
        &mut self,
        owner: Option<GlobalId>,
        gty: Option<TypeId>,
        init_expr: &crate::c3::ast::Expr,
        span: Span,
        rule: InitRule,
    ) -> StaticInit {
        self.cur_locals.clear();
        self.local_const_vals.clear();
        self.scopes.clear();
        self.scopes.push(BTreeMap::new());
        let context = InitializerContext {
            global: owner,
            local: None,
            static_storage: true,
            constant: owner.is_none_or(|g| self.globals[g.0 as usize].is_const),
        };
        self.with_initializer(context, |this| {
            this.check_static_value(owner, gty, init_expr, span, rule)
        })
    }

    fn check_static_value(
        &mut self,
        owner: Option<GlobalId>,
        gty: Option<TypeId>,
        init_expr: &crate::c3::ast::Expr,
        span: Span,
        rule: InitRule,
    ) -> StaticInit {
        let err_before = self.errors.len();
        let checked = self.check_expr(init_expr, gty);
        if self.errors.len() != err_before && gty.is_some_and(|ty| self.is_inferred_len(ty)) {
            return StaticInit {
                ty: gty.unwrap_or(checked.ty),
                expr: checked,
                locals: core::mem::take(&mut self.cur_locals),
                ok: false,
                value: None,
            };
        }
        let checked = self.const_slice_init(checked, init_expr, gty);
        let ty = self.inferred_init_type(gty, &checked, init_expr, span);
        let coerced = if rule.own == Some(checked.ty) {
            TypedExpr {
                kind: TypedExprKind::Cast {
                    from: checked.ty,
                    to: ty,
                    expr: Box::new(checked),
                },
                ty,
                span: init_expr.span,
            }
        } else {
            self.coerce_vector_operand(checked, ty)
        };
        // A constant of an optional type that is not a fault has the type of its value.
        let (coerced, ty) = match coerced {
            TypedExpr {
                kind: TypedExprKind::OptionalOk(inner),
                ..
            } if owner.is_none() => (*inner, self.types.unwrap_optional(ty)),
            c => (c, ty),
        };
        if self.errors.len() == err_before {
            let (at, msg) = (init_expr.span, rule.nonconst);
            self.validate_static_initializer(&coerced, init_expr, ty, owner, at, msg);
        }
        let locals = core::mem::take(&mut self.cur_locals);
        let ok = self.errors.len() == err_before;
        let value = if ok {
            self.fold_initializer(&coerced, init_expr, ty)
        } else {
            None
        };
        StaticInit {
            ty,
            expr: coerced,
            locals,
            value,
            ok,
        }
    }

    /// The value of the run-time constant `e` a compile-time variable holds.
    fn ct_runtime_const_value(&self, e: &TypedExpr) -> Option<ConstVal> {
        (self.extract_const_val_from_typed(e))
            .or_else(|| self.fold_const(e))
            .or_else(|| self.read_const_bytes(e))
            .or_else(|| {
                // A constant, or a place in one, with no compile-time form.
                let (gid, offset) = self.const_place(e)?;
                Some(ConstVal::GlobalValue {
                    gid,
                    offset,
                    ty: e.ty,
                })
            })
    }

    /// A constant object of type `ty` initialized from `init`, as the value
    /// of a compile-time variable.
    fn ct_object(&mut self, ty: TypeId, init: TypedExpr) -> ConstVal {
        ConstVal::GlobalValue {
            gid: self.alloc_const_object(ty, init),
            offset: 0,
            ty,
        }
    }

    /// A constant global of type `ty` holding the run-time constant `init`.
    pub(crate) fn alloc_const_object(&mut self, ty: TypeId, init: TypedExpr) -> u32 {
        let expr = init.clone();
        let gid = self.alloc_static_const_global(
            ty,
            crate::c3::hir::GlobalInit::RuntimeExpr {
                expr,
                locals: Vec::new(),
            },
        );
        self.globals[gid.0 as usize].const_init = Some(init);
        gid.0
    }

    /// In the initializer of a constant or a compile-time variable, the slice
    /// of the `len` elements of array literal `arr` that have no compile-time
    /// form, kept in a constant global.
    pub(crate) fn const_slice_literal(
        &mut self,
        arr: &TypedExpr,
        len: u64,
        ty: TypeId,
    ) -> Option<TypedExpr> {
        if !self.initializer.constant
            || !self.is_runtime_const_typed_expr(arr, None)
            || self
                .fold_const(arr)
                .is_some_and(|v| self.holds_form(&v, arr.ty))
        {
            return None;
        }
        let gid = self.alloc_const_object(arr.ty, arr.clone());
        Some(TypedExpr {
            kind: TypedExprKind::Const(ConstVal::GlobalSlice { gid, len }),
            ty,
            span: arr.span,
        })
    }

    /// The slice `checked` initializing an array of type `gty`, as its constant.
    fn const_slice_init(
        &mut self,
        checked: TypedExpr,
        init_expr: &crate::c3::ast::Expr,
        gty: Option<TypeId>,
    ) -> TypedExpr {
        let Some(elem) = self.types.slice_elem(checked.ty) else {
            return checked;
        };
        if gty.is_none_or(|t| self.types.array_info(t).is_none())
            || Self::const_slice_array(&checked).is_some()
        {
            return checked;
        }
        let mark = self.errors.len();
        let value = self.fold_initializer(&checked, init_expr, checked.ty);
        self.errors.truncate(mark);
        let backing = match value {
            Some(ConstVal::GlobalSlice { gid, len }) if gid != u32::MAX => Some((gid, len)),
            Some(ConstVal::List(items)) => Some((
                self.alloc_const_slice_backing(&items, elem, checked.span).0,
                items.len() as u64,
            )),
            _ => None,
        };
        match backing {
            Some((gid, len)) => TypedExpr {
                kind: TypedExprKind::Const(ConstVal::GlobalSlice { gid, len }),
                ..checked
            },
            None => checked,
        }
    }

    /// Whether `ty` is the type an inferred-length `T[*]` or `T[<*>]`
    /// resolves to before its initializer gives the length.
    pub(crate) fn is_inferred_len(&self, ty: TypeId) -> bool {
        matches!(
            self.types.get(self.types.unwrap_optional(ty)).kind,
            TypeKind::Array { len: 0, .. } | TypeKind::Vector { len: 0, .. }
        )
    }

    /// The initializer `init` checked against the declared type `decl` and
    /// converted to it; an inferred-length `decl` takes the length of the
    /// checked initializer.
    pub(crate) fn check_init_for(
        &mut self,
        decl: TypeId,
        init: &crate::c3::ast::Expr,
    ) -> TypedExpr {
        let before = self.errors.len();
        let checked = self.check_expr(init, Some(decl));
        // A failed initializer has no reliable length or type to convert.
        if self.errors.len() != before {
            return checked;
        }
        let ty = self.inferred_init_type(Some(decl), &checked, init, init.span);
        self.coerce_vector_operand(checked, ty)
    }

    /// An explicit type can infer its length from a checked list. Without
    /// one, a list has no element type, even when returned by a macro.
    fn inferred_init_type(
        &mut self,
        decl: Option<TypeId>,
        checked: &TypedExpr,
        init: &crate::c3::ast::Expr,
        at: Span,
    ) -> TypeId {
        let Some(decl) = decl else {
            if checked.ty == TypeId::CT_UNTYPED_LIST {
                self.err(
                    init.span,
                    "The type of an untyped list cannot be inferred, you can try adding an explicit type to solve this.",
                );
            }
            return checked.ty;
        };
        let ty = self.inferred_len_type(decl, checked, at);
        let seq = self.types.unwrap_optional(ty);
        let elem = (self.types.array_info(seq)).or_else(|| self.types.vector_info(seq));
        if ty != decl
            && let (Some((Some(ce), _)), Some((elem, _))) = (self.checked_seq_len(checked), elem)
            && ce != elem
            && !self.can_implicitly_convert(ce, elem)
            && !matches!(init.kind, crate::c3::ast::ExprKind::InitList(_))
            && !(matches!(init.kind, crate::c3::ast::ExprKind::BytesLit(_))
                && elem == TypeId::ICHAR)
        {
            let msg = format!(
                "It is not possible to cast '{}' to '{}[*]'.",
                self.types.type_name(checked.ty),
                self.types.type_name(elem)
            );
            self.err(init.span, msg);
            return decl;
        }
        ty
    }

    /// The inferred-length type `decl` with the length of the checked
    /// sequence `checked`; `decl` when it has no inferred length, and after
    /// reporting a length of zero.
    pub(crate) fn inferred_len_type(
        &mut self,
        decl: TypeId,
        checked: &TypedExpr,
        at: Span,
    ) -> TypeId {
        if !self.is_inferred_len(decl) {
            return decl;
        }
        let length = self.checked_seq_len(checked).map(|(_, n)| n);
        self.type_with_seq_len(decl, length, Some(at))
    }

    /// Apply a sequence length to an array or vector, preserving optionality.
    /// Provisional constant evaluation defers diagnostics to the checked pass.
    pub(super) fn type_with_seq_len(
        &mut self,
        decl: TypeId,
        length: Option<u64>,
        at: Option<Span>,
    ) -> TypeId {
        let seq = self.types.unwrap_optional(decl);
        let (elem, is_vec) = match self.types.get(seq).kind {
            TypeKind::Array { elem, len: 0 } => (elem, false),
            TypeKind::Vector { elem, len: 0 } => (elem, true),
            _ => return decl,
        };
        let ty = match length {
            Some(n) if n > 0 && is_vec => self.types.make_vector(elem, n),
            Some(n) if n > 0 => self.types.make_array(elem, n),
            _ => {
                if let Some(at) = at {
                    self.check_inferred_seq_len(0, is_vec, at);
                }
                return decl;
            }
        };
        if seq == decl {
            ty
        } else {
            self.types.make_optional(ty)
        }
    }

    /// The element type, when it has one, and the length of the checked
    /// sequence `e`: an array or vector, a constant slice or string, or a
    /// constant list.
    fn checked_seq_len(&self, e: &TypedExpr) -> Option<(Option<TypeId>, u64)> {
        let ty = self.types.unwrap_optional(e.ty);
        if let Some((elem, n)) = (self.types.array_info(ty))
            .or_else(|| self.types.vector_info(ty))
            .filter(|&(_, n)| n > 0)
        {
            return Some((Some(elem), n));
        }
        if let Some(elem) = self.types.slice_elem(e.ty)
            && let Some(n) = self.const_slice_len(e)
        {
            return Some((Some(elem), n));
        }
        let val = self.fold_const(e)?;
        let elem = matches!(val, ConstVal::String(_) | ConstVal::Bytes(_)).then_some(TypeId::CHAR);
        Some((elem, super::consts::const_seq_len(&val)?))
    }

    /// The static initializer of a global from its checked initializer.
    pub(crate) fn static_global_init(&mut self, si: StaticInit) -> GlobalInit {
        if let Some(cv) = &si.value
            && let Some(init) = self.global_init_of_value(cv, si.ty)
        {
            return init;
        }
        if si.locals.is_empty()
            && let Some(init) = self.try_extract_static_global_reloc(&si.expr)
        {
            return init;
        }
        GlobalInit::RuntimeExpr {
            expr: si.expr,
            locals: si.locals,
        }
    }

    /// The static initializer holding the folded value `cv` of type `gty`.
    pub(crate) fn global_init_of_value(&self, cv: &ConstVal, gty: TypeId) -> Option<GlobalInit> {
        if let ConstVal::String(bytes) = cv
            && self.types.is_slice(gty)
        {
            return Some(GlobalInit::StringSlice(bytes.clone()));
        }
        if let ConstVal::GlobalAddr { gid: tgid, offset } = *cv
            && tgid != u32::MAX
            && self.types.is_ptr(gty)
        {
            let target = GlobalId(tgid);
            let g = &self.globals[target.0 as usize];
            if !g.is_tlocal && !g.is_extern {
                return Some(GlobalInit::GlobalAddr { target, offset });
            }
        }
        self.serialize_const_bytes(cv, gty).map(GlobalInit::Bytes)
    }

    fn try_extract_static_global_reloc(&self, expr: &TypedExpr) -> Option<GlobalInit> {
        let extract_gaddr = |e: &TypedExpr| -> Option<(GlobalId, i64)> {
            let mut cur = e;
            loop {
                match &cur.kind {
                    TypedExprKind::Cast { expr: sub, to, .. }
                        if self.types.size_of(*to) == self.types.ptr_size()
                            && (self.types.is_ptr(*to) || self.types.is_int(*to)) =>
                    {
                        cur = sub;
                    }
                    TypedExprKind::AddrOf(inner) => match &inner.kind {
                        TypedExprKind::Global(tgid) => {
                            let g = &self.globals[tgid.0 as usize];
                            if !g.is_tlocal && !g.is_extern {
                                return Some((*tgid, 0));
                            }
                            return None;
                        }
                        _ => return None,
                    },
                    TypedExprKind::Const(ConstVal::GlobalAddr { gid, offset }) => {
                        let tgid = GlobalId(*gid);
                        let g = &self.globals[tgid.0 as usize];
                        if !g.is_tlocal && !g.is_extern {
                            return Some((tgid, *offset));
                        }
                        return None;
                    }
                    _ => return None,
                }
            }
        };
        if let Some((target, offset)) = extract_gaddr(expr) {
            return Some(GlobalInit::GlobalAddr { target, offset });
        }
        if let TypedExprKind::AnyMake { ptr, typeid } = &expr.kind
            && let TypedExprKind::Const(ConstVal::Typeid(tid)) = typeid.kind
            && let Some((target, 0)) = extract_gaddr(ptr)
        {
            return Some(GlobalInit::AnyGlobal {
                target,
                typeid: tid,
            });
        }
        None
    }

    pub(crate) fn check_fn_body(&mut self, mname: &str, fid: FnId, decl: &FnDecl) {
        self.cur_mod = String::from(mname);
        let sig = self.fn_sigs[fid.0 as usize].clone();
        self.cur_fn_id = Some(fid);
        self.cur_fn_name = decl.name.clone();
        self.cur_fn_ret = sig.ret;
        self.initializer.local = None;
        if !decl.name.starts_with("__c3_lambda_") {
            self.macro_unbound_ellipsis_params.clear();
        }
        self.macro_scope_floors.clear();
        self.cur_fn_is_pure = self.pure_fns.contains(&fid);
        self.cur_fn_ensures = decl
            .contracts
            .iter()
            .filter(|c| c.is_ensure)
            .cloned()
            .collect();
        self.cur_fn_opt_returns =
            if let Some((fmod, raw_opt)) = self.fn_raw_opt_returns.get(&fid).cloned() {
                Some(self.resolve_doc_opt_returns_in_mod(&fmod, &raw_opt))
            } else {
                sig.opt_returns.clone()
            };
        let exp_fn_attrs = self.expand_attrs(&decl.attrs);
        self.cur_fn_is_naked = super::has_attr(&exp_fn_attrs, "naked");
        if self.cur_fn_is_naked {
            self.keep_current_frame();
        }
        self.cur_fn_param_locals.clear();
        self.defer_stack.clear();
        self.local_inout.clear();
        self.const_locals.clear();
        self.temp_stack_locals.clear();
        self.switch_nextcases.clear();
        self.cur_locals.clear();
        self.local_tags.clear();
        self.local_const_vals.clear();
        self.scopes.clear();
        self.unwrapped_opt_locals.clear();
        self.loop_stack.clear();
        self.scope_ends.clear();
        self.cur_stmt_start = 0;
        self.scopes.push(BTreeMap::new());

        let mut param_ids = Vec::new();
        for (i, p) in sig.params.iter().enumerate() {
            let pname = p.name.clone().unwrap_or_else(|| format!("__param_{i}"));
            let lid = self.alloc_local(pname.clone(), p.ty, true);
            self.bind_local(pname, lid);
            self.cur_fn_param_locals.insert(lid);
            if p.inout_mode != crate::c3::ast::ParamInOutMode::Any {
                self.local_inout.insert(lid, p.inout_mode);
            }
            param_ids.push(lid);
        }

        let mut body = Vec::new();
        if decl.body.is_some() {
            if self.safe_mode_panic_enabled() {
                for (i, p) in sig.params.iter().enumerate() {
                    let is_ref_syntax = decl.params.get(i).is_some_and(|ap| ap.is_ref);
                    let is_ref_doc = p.name.as_ref().is_some_and(|n| decl.ref_params.contains(n));
                    if (is_ref_syntax || is_ref_doc) && self.types.is_ptr(p.ty) {
                        let pname = p.name.as_deref().unwrap_or("self");
                        body.push(self.build_ref_param_null_check(
                            param_ids[i],
                            p.ty,
                            pname,
                            false,
                            false,
                            decl.span,
                        ));
                    }
                }
            }
            for c in decl.contracts.iter().filter(|c| !c.is_ensure) {
                body.push(self.check_contract_assert(c));
            }
        }
        let is_void_like = sig.ret == TypeId::VOID
            || (self.types.is_optional(sig.ret)
                && self.types.unwrap_optional(sig.ret) == TypeId::VOID);
        let ext_only = self
            .unit_external_only
            .get(self.cur_unit_idx)
            .copied()
            .unwrap_or(false);
        let fn_err_before = self.errors.len();
        match &decl.body {
            Some(FnBody::Block(stmts, bspan)) => {
                body.extend(self.check_stmt_list(stmts));
                if !ext_only
                    && !is_void_like
                    && !sig.is_noreturn
                    && !self.cur_fn_is_naked
                    && self.errors.len() == fn_err_before
                {
                    self.check_fn_missing_return(&body, *bspan);
                }
                if is_void_like && !self.cur_fn_ensures.is_empty() {
                    let ensures = self.cur_fn_ensures.clone();
                    for c in &ensures {
                        body.push(self.check_contract_assert(c));
                    }
                }
            }
            Some(FnBody::Expr(expr)) => {
                if sig.ret == TypeId::VOID {
                    let is_trailing_call = matches!(
                        expr.kind,
                        crate::c3::ast::ExprKind::Call {
                            trailing_body: Some(_),
                            ..
                        }
                    );
                    let hint = if is_trailing_call {
                        Some(TypeId::VOID)
                    } else {
                        None
                    };
                    let checked = self.check_expr(expr, hint);
                    let is_explicit_void = matches!(
                        decl.ret.kind,
                        crate::c3::ast::TypeExprKind::Prim(crate::c3::ast::PrimType::Void)
                    );
                    if is_explicit_void {
                        if !is_trailing_call
                            && !matches!(
                                &expr.kind,
                                crate::c3::ast::ExprKind::InitList(elems) if elems.is_empty()
                            )
                        {
                            self.check_discarded_stmt_expr(expr, &checked);
                        }
                    } else if checked.ty != TypeId::VOID
                        && !is_trailing_call
                        && !self.is_diverging_expr(&checked)
                    {
                        let got = super::eval::short_type_display(&self.types, checked.ty);
                        self.err(
                            expr.span,
                            format!("'{got}' cannot implicitly be converted to 'void'."),
                        );
                    }
                    body.push(TypedStmt {
                        span: expr.span,
                        kind: TypedStmtKind::Expr(checked),
                    });
                    let ensures = self.cur_fn_ensures.clone();
                    for c in &ensures {
                        body.push(self.check_contract_assert(c));
                    }
                } else if matches!(
                    expr.kind,
                    crate::c3::ast::ExprKind::Call {
                        trailing_body: Some(_),
                        ..
                    }
                ) {
                    let checked = self.check_expr(expr, Some(sig.ret));
                    if checked.ty == TypeId::VOID {
                        body.push(TypedStmt {
                            span: expr.span,
                            kind: TypedStmtKind::Expr(checked),
                        });
                    } else {
                        self.err(
                            expr.span,
                            format!(
                                "The macro itself returns '{}' here, but only 'void' is permitted when a macro with trailing body is used directly after '=>'.",
                                self.types.type_name(checked.ty)
                            ),
                        );
                        let coerced = self.coerce_expr(checked, sig.ret);
                        body.push(TypedStmt {
                            span: expr.span,
                            kind: TypedStmtKind::Return(Some(coerced)),
                        });
                    }
                } else {
                    body.push(self.check_return_stmt(Some(expr), expr.span));
                }
            }
            None => {}
        }
        self.cur_fn_ensures.clear();
        self.cur_fn_opt_returns = None;
        self.cur_fn_is_naked = false;
        self.cur_fn_param_locals.clear();
        self.cur_fn_id = None;

        self.typed_fns.push(TypedFn {
            id: fid,
            name: sig.name,
            link_name: sig.link_name,
            params: param_ids,
            locals: core::mem::take(&mut self.cur_locals),
            ret: sig.ret,
            is_exported: sig.is_exported,
            is_external_linkage: sig.is_external_linkage,
            is_nostrip: sig.is_nostrip,
            is_weak: sig.is_weak,
            is_stdlib: sig.is_stdlib,
            is_noreturn: sig.is_noreturn,
            is_test: sig.is_test,
            source_file: self.cur_unit_idx as u32,
            init_priority: sig.init_priority,
            finalizer_priority: sig.finalizer_priority,
            body,
            span: decl.span,
        });
    }

    pub(crate) fn alloc_local(&mut self, name: String, ty: TypeId, is_param: bool) -> LocalId {
        let id = LocalId(self.cur_locals.len() as u32);
        self.cur_locals.push(LocalInfo {
            id,
            name,
            ty,
            is_param,
            is_runtime_binding: false,
            is_lifted_call_result: false,
            decl: self.cur_stmt_start,
            scope_end: self.scope_ends.last().copied().unwrap_or(0),
        });
        id
    }

    pub(crate) fn bind_local(&mut self, name: String, lid: LocalId) {
        self.scopes
            .last_mut()
            .unwrap()
            .insert(name, ScopeBinding::Local(lid));
    }

    pub(crate) fn lookup_scope(&self, name: &str) -> Option<(ScopeBinding, TypeId)> {
        let floor = self.macro_scope_floors.last().copied().unwrap_or(0);
        for scope in self.scopes.get(floor..).unwrap_or(&[]).iter().rev() {
            if let Some(&binding) = scope.get(name) {
                let ty = match binding {
                    ScopeBinding::Local(lid) => self.cur_locals.get(lid.0 as usize)?.ty,
                    ScopeBinding::StaticGlobal(gid) => self.globals.get(gid.0 as usize)?.ty,
                };
                return Some((binding, ty));
            }
        }
        None
    }

    pub(crate) fn check_stmt_list(&mut self, stmts: &[Stmt]) -> Vec<TypedStmt> {
        let saved_unwrapped = self.unwrapped_opt_locals.clone();
        let mut out = Vec::new();
        for s in stmts {
            let ts = self.check_stmt(s);
            out.push(ts);
        }
        // Drop narrowings introduced inside this block, but keep invalidations
        // (removals caused by reassigning an outer optional local).
        self.unwrapped_opt_locals
            .retain(|k, _| saved_unwrapped.contains_key(k));
        out
    }

    fn catch_target_opt_locals(&self, cond: &IfCond) -> Vec<(LocalId, TypeId)> {
        let mut out = Vec::new();
        match cond {
            IfCond::CatchBind {
                expr, extra_exprs, ..
            } => {
                if let Some(pair) = self.opt_local_from_expr(expr) {
                    out.push(pair);
                }
                for ex in extra_exprs {
                    if let Some(pair) = self.opt_local_from_expr(ex) {
                        out.push(pair);
                    }
                }
            }
            IfCond::Expr(e) => {
                if let crate::c3::ast::ExprKind::Catch(sub) = &e.kind
                    && let Some(pair) = self.opt_local_from_expr(sub)
                {
                    out.push(pair);
                }
            }
            _ => {}
        }
        out
    }

    pub(crate) fn collect_try_opt_locals(
        &self,
        expr: &crate::c3::ast::Expr,
        out: &mut Vec<(LocalId, TypeId)>,
    ) {
        match &expr.kind {
            crate::c3::ast::ExprKind::Try(sub) => {
                if let Some(pair) = self.opt_local_from_expr(sub) {
                    out.push(pair);
                }
            }
            crate::c3::ast::ExprKind::Binary {
                op: BinaryOp::LogAnd,
                lhs,
                rhs,
            } => {
                self.collect_try_opt_locals(lhs, out);
                self.collect_try_opt_locals(rhs, out);
            }
            _ => {}
        }
    }

    fn try_target_opt_locals(&self, cond: &IfCond) -> Vec<(LocalId, TypeId)> {
        let mut out = Vec::new();
        match cond {
            IfCond::Expr(e) => self.collect_try_opt_locals(e, &mut out),
            IfCond::TryBind { chain, .. } => {
                for el in chain {
                    if let TryChainElem::Cond(c) = el {
                        self.collect_try_opt_locals(c, &mut out);
                    }
                }
            }
            _ => {}
        }
        out
    }

    fn opt_local_from_expr(&self, expr: &crate::c3::ast::Expr) -> Option<(LocalId, TypeId)> {
        let crate::c3::ast::ExprKind::Ident(ref name) = expr.kind else {
            return None;
        };
        let (ScopeBinding::Local(lid), ty) = self.lookup_scope(name)? else {
            return None;
        };
        if self.types.is_optional(ty) {
            Some((lid, self.types.unwrap_optional(ty)))
        } else {
            None
        }
    }

    pub(crate) fn stmt_always_exits(
        &self,
        stmt: &TypedStmt,
        ignore_break_label: Option<u32>,
    ) -> bool {
        let mut enclosed = alloc::collections::BTreeSet::new();
        if let Some(lbl) = ignore_break_label {
            enclosed.insert(lbl);
        }
        self.stmt_always_exits_enclosed(stmt, &mut enclosed)
    }

    fn stmt_always_exits_enclosed(
        &self,
        stmt: &TypedStmt,
        enclosed: &mut alloc::collections::BTreeSet<u32>,
    ) -> bool {
        match &stmt.kind {
            TypedStmtKind::Return(_) | TypedStmtKind::Nextcase { .. } | TypedStmtKind::Trap => true,
            TypedStmtKind::Break(lbl)
            | TypedStmtKind::BreakCatch(lbl)
            | TypedStmtKind::Continue(lbl) => !enclosed.contains(lbl),
            TypedStmtKind::Expr(e) => match &e.kind {
                TypedExprKind::Builtin {
                    kind: crate::c3::hir::C3Builtin::Trap,
                    ..
                }
                | TypedExprKind::Rethrow(_) => true,
                TypedExprKind::Call {
                    callee:
                        crate::c3::hir::Callee::Direct(fid) | crate::c3::hir::Callee::Extern(fid),
                    ..
                } => self.fn_sigs[fid.0 as usize].is_noreturn,
                TypedExprKind::BlockExpr { stmts, .. } => stmts
                    .iter()
                    .any(|s| self.stmt_always_exits_enclosed(s, enclosed)),
                _ => false,
            },
            TypedStmtKind::Block(stmts) | TypedStmtKind::FlatBlock(stmts) => stmts
                .iter()
                .any(|s| self.stmt_always_exits_enclosed(s, enclosed)),
            TypedStmtKind::If {
                label_id,
                then_br,
                else_br: Some(eb),
                ..
            } => {
                let inserted = label_id.is_some_and(|lid| enclosed.insert(lid));
                let out = self.stmt_always_exits_enclosed(then_br, enclosed)
                    && self.stmt_always_exits_enclosed(eb, enclosed);
                if inserted && let Some(lid) = label_id {
                    enclosed.remove(lid);
                }
                out
            }
            _ => false,
        }
    }

    /// Check `stmt`; a local it declares is in scope from the statement to
    /// the end of the innermost enclosing statement that opens a scope.
    pub(crate) fn check_stmt(&mut self, stmt: &Stmt) -> TypedStmt {
        let opens_scope = matches!(
            stmt.kind,
            StmtKind::Block(_)
                | StmtKind::If { .. }
                | StmtKind::While { .. }
                | StmtKind::DoWhile { .. }
                | StmtKind::For { .. }
                | StmtKind::Foreach { .. }
                | StmtKind::Switch { .. }
        );
        // Debug information for locals uses offsets in the enclosing
        // function's file, just like the expansion's statement rows.
        let debug_span = match self.macro_call_site {
            Some((call, _, caller)) if self.diagnostic_unit() != caller => call,
            _ => stmt.span,
        };
        if opens_scope {
            self.scope_ends.push(debug_span.end);
        }
        let outer = core::mem::replace(&mut self.cur_stmt_start, debug_span.start);
        let checked = self.check_stmt_kind(stmt);
        self.cur_stmt_start = outer;
        if opens_scope {
            self.scope_ends.pop();
        }
        checked
    }

    fn check_stmt_kind(&mut self, stmt: &Stmt) -> TypedStmt {
        let span = stmt.span;
        match &stmt.kind {
            StmtKind::Empty => TypedStmt {
                kind: TypedStmtKind::Nop,
                span,
            },
            StmtKind::Block(stmts) => {
                self.scopes.push(BTreeMap::new());
                let body = self.check_stmt_list(stmts);
                self.scopes.pop();
                TypedStmt {
                    kind: TypedStmtKind::Block(body),
                    span,
                }
            }
            StmtKind::VarDecl(vd) => self.check_local_var(vd),
            StmtKind::MultiVarDecl(vds) => {
                let mut stmts = Vec::new();
                for vd in vds {
                    stmts.push(self.check_local_var(vd));
                }
                TypedStmt {
                    kind: TypedStmtKind::Block(stmts),
                    span,
                }
            }
            StmtKind::Expr(e) => {
                if let crate::c3::ast::ExprKind::Call { callee, args, .. } = &e.kind
                    && let crate::c3::ast::ExprKind::Ident(ref cname) = callee.kind
                    && cname == "$expand"
                    && args.len() == 1
                {
                    if let Some(parsed) =
                        self.parse_expansion(&args[0].value, crate::c3::parser::parse_stmts_snippet)
                    {
                        self.macro_depth += 1;
                        let checked = self.check_stmt_list(&parsed);
                        self.macro_depth -= 1;
                        return TypedStmt {
                            kind: TypedStmtKind::Block(checked),
                            span,
                        };
                    }
                    return TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span,
                    };
                }
                if let crate::c3::ast::ExprKind::Ident(n) = &e.kind
                    && n.starts_with('$')
                    && (self.ct_var_env.contains_key(n) || self.ct_type_env.contains_key(n))
                {
                    return TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span,
                    };
                }
                if self.is_ct_mutation_expr(e) {
                    self.exec_ct_step(e);
                    return TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span,
                    };
                }
                let checked = self.check_expr(e, None);
                if super::untyped_list::untyped_list_items(&checked).is_some() {
                    return TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span,
                    };
                }
                self.check_discarded_stmt_expr(e, &checked);
                TypedStmt {
                    kind: TypedStmtKind::Expr(checked),
                    span,
                }
            }
            StmtKind::Return(opt_e) => self.check_return_stmt(opt_e.as_ref(), span),
            StmtKind::If {
                label,
                cond,
                misplaced_then,
                then_br,
                else_br,
            } => self.check_if_stmt(
                label.clone(),
                cond,
                *misplaced_then,
                then_br,
                else_br.as_deref(),
                span,
            ),
            StmtKind::While { label, cond, body } => {
                self.check_while_stmt(label.clone(), cond, body, span)
            }
            StmtKind::DoWhile { label, body, cond } => {
                let lid = self.alloc_label();
                self.loop_stack.push(LoopTarget {
                    label: label.clone(),
                    label_id: lid,
                    is_switch: false,
                    is_break_only: false,
                    scrut_ty: None,
                });
                let tbody = self.check_stmt(body);
                let tcond = cond.as_ref().map(|c| {
                    let ce = self.check_expr(c, Some(TypeId::BOOL));
                    self.coerce_to_bool(ce)
                });
                self.loop_stack.pop();
                TypedStmt {
                    kind: TypedStmtKind::DoWhile {
                        label_id: lid,
                        body: Box::new(tbody),
                        cond: tcond,
                    },
                    span,
                }
            }
            StmtKind::For {
                label,
                init,
                cond,
                step,
                body,
            } => self.check_for_stmt(
                label.clone(),
                init.as_deref(),
                cond.as_ref(),
                step.as_ref(),
                body,
                span,
            ),
            StmtKind::Foreach {
                label,
                reverse,
                index_var,
                elem_ty,
                elem_by_ref,
                elem_name,
                collection,
                body,
            } => self.check_foreach_stmt(
                label.clone(),
                *reverse,
                index_var.as_ref(),
                elem_ty.as_ref(),
                *elem_by_ref,
                elem_name,
                collection,
                body,
                span,
            ),
            StmtKind::Switch {
                label,
                expr,
                attrs,
                cases,
            } => self.check_switch_stmt(label.clone(), expr.as_ref(), attrs, cases, span),
            StmtKind::Break(lbl) => {
                if let Some(lid) =
                    self.resolve_loop_target_checked(lbl.as_deref(), true, true, span)
                {
                    TypedStmt {
                        kind: TypedStmtKind::Break(lid),
                        span,
                    }
                } else {
                    TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span,
                    }
                }
            }
            StmtKind::Continue(lbl) => {
                if let Some(lid) =
                    self.resolve_loop_target_checked(lbl.as_deref(), false, false, span)
                {
                    TypedStmt {
                        kind: TypedStmtKind::Continue(lid),
                        span,
                    }
                } else {
                    TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span,
                    }
                }
            }
            StmtKind::Nextcase {
                label,
                target,
                is_default,
            } => self.check_nextcase_stmt(label.as_deref(), target.as_ref(), *is_default, span),
            StmtKind::Defer {
                kind,
                catch_var,
                body,
            } => {
                self.defer_stack
                    .push((self.loop_stack.len(), self.macro_ret_stack.len()));
                let (catch_local, tbody) = if let Some(vname) = catch_var {
                    self.scopes.push(BTreeMap::new());
                    let lid = self.alloc_local(vname.clone(), TypeId::FAULT, false);
                    self.bind_local(vname.clone(), lid);
                    let tb = self.check_stmt(body);
                    self.scopes.pop();
                    (Some(lid), tb)
                } else {
                    (None, self.check_stmt(body))
                };
                self.defer_stack.pop();
                TypedStmt {
                    kind: TypedStmtKind::Defer {
                        kind: *kind,
                        catch_local,
                        body: Box::new(tbody),
                    },
                    span,
                }
            }
            StmtKind::Assert { cond, msg, args } => {
                self.build_assert_check(cond, msg.as_ref(), args, span)
            }
            StmtKind::CtIf {
                cond,
                then_stmts,
                else_stmts,
            } => {
                let checked = match self.ct_condition(cond, super::ct_check::CT_EVAL) {
                    Some(true) => self.check_stmt_list(then_stmts),
                    Some(false) => self.check_stmt_list(else_stmts),
                    None => Vec::new(),
                };
                TypedStmt {
                    kind: TypedStmtKind::FlatBlock(checked),
                    span,
                }
            }
            StmtKind::CtFor {
                init,
                cond,
                step,
                body,
            } => {
                let mark = self.errors.len();
                let mut loop_vars = Vec::new();
                if let Some(init_stmt) = init {
                    let mut init_list: Vec<&Stmt> = Vec::new();
                    match &init_stmt.kind {
                        StmtKind::Block(stmts) => {
                            for s in stmts {
                                init_list.push(s);
                            }
                        }
                        _ => init_list.push(init_stmt),
                    }
                    for s in init_list {
                        match &s.kind {
                            StmtKind::VarDecl(vd) => {
                                loop_vars.push(self.take_ct_binding(&vd.name));
                                if vd.name.starts_with('$') {
                                    self.check_ct_local_var(vd);
                                } else {
                                    self.err(
                                        vd.span,
                                        "Only compile time variables may be declared in '$for'.",
                                    );
                                }
                            }
                            StmtKind::Expr(e) => self.exec_ct_step(e),
                            _ => {}
                        }
                    }
                }
                let mut out = Vec::new();
                for iter in 0..=65536 {
                    if self.errors.len() != mark
                        || cond.as_ref().is_some_and(|c| {
                            self.ct_condition(
                                c,
                                "Expected a value that can be evaluated at compile time",
                            ) != Some(true)
                        })
                    {
                        break;
                    }
                    if iter == 65536 {
                        self.err(span, "Too many iterations in '$for'.");
                        break;
                    }
                    let err_before = self.errors.len() + self.fatal_errors.len();
                    let pbody_before = self.pending_fn_bodies.len();
                    for s in body {
                        out.push(self.check_stmt(s));
                    }
                    if self.pending_fn_bodies.len() > pbody_before {
                        self.flush_pending_lambdas_from(pbody_before);
                    }
                    if self.errors.len() + self.fatal_errors.len() > err_before {
                        break;
                    }
                    if let Some(st) = step {
                        self.exec_ct_step(st);
                    }
                }
                for old in loop_vars.into_iter().rev() {
                    self.restore_ct_binding(old);
                }
                TypedStmt {
                    kind: TypedStmtKind::FlatBlock(out),
                    span,
                }
            }
            StmtKind::CtForeach {
                idx_var,
                val_var,
                iterable,
                body,
            } => self.check_ct_foreach_stmt(idx_var.as_ref(), val_var, iterable, body, span),
            StmtKind::CtSwitch {
                expr,
                cases,
                default,
            } => {
                let checked = match self.ct_switch_case(expr.as_ref(), cases) {
                    Some(Some(i)) => self.check_stmt_list(&cases[i].1),
                    Some(None) => self.check_stmt_list(default),
                    None => Vec::new(),
                };
                TypedStmt {
                    kind: TypedStmtKind::FlatBlock(checked),
                    span,
                }
            }
            StmtKind::CtAssert { cond, msg, args } => {
                self.check_ct_assert(cond.as_ref(), msg.as_ref(), args, span);
                TypedStmt {
                    kind: TypedStmtKind::Nop,
                    span,
                }
            }
            StmtKind::CtEcho(msg) => {
                self.check_ct_echo(msg);
                TypedStmt {
                    kind: TypedStmtKind::Nop,
                    span,
                }
            }
            StmtKind::InlineAsm {
                template,
                outputs,
                inputs,
                clobbers,
                block,
            } => {
                // The template can use frame addresses outside the operands.
                self.keep_current_frame();
                if !cfg!(feature = "inline-asm") {
                    self.err(span, "inline assembly requires the `inline-asm` feature");
                }
                let prev_asm = self.in_inline_asm;
                self.in_inline_asm = true;
                let mut t_out = Vec::with_capacity(outputs.len());
                for (c, e) in outputs {
                    t_out.push((c.clone(), self.check_expr(e, None)));
                }
                let mut t_in = Vec::with_capacity(inputs.len());
                for (c, e) in inputs {
                    t_in.push((c.clone(), self.check_expr(e, None)));
                }
                self.in_inline_asm = prev_asm;
                TypedStmt {
                    kind: TypedStmtKind::InlineAsm {
                        template: template.clone(),
                        outputs: t_out,
                        inputs: t_in,
                        clobbers: clobbers.clone(),
                        block: *block,
                    },
                    span,
                }
            }
            StmtKind::AsmBlock(lines) => {
                let mut p = crate::c3::parser::Parser::new(Vec::new());
                let lowered = p.lower_c3_asm_block(lines, span, self.target.is_aarch64());
                self.errors.extend(p.errors);
                self.check_stmt(&lowered)
            }
        }
    }

    fn take_ct_binding(&mut self, name: &str) -> CtBinding {
        CtBinding {
            name: String::from(name),
            value: self.ct_var_env.remove(name),
            ty: self.ct_var_types.remove(name),
            type_var: self.ct_type_env.remove(name),
            untyped: self.ct_untyped_vars.remove(name),
            uninit: self.ct_uninit_vars.remove(name),
            uninit_type: self.ct_uninit_types.remove(name),
        }
    }

    fn restore_ct_binding(&mut self, old: CtBinding) {
        let _ = self.take_ct_binding(&old.name);
        if let Some(v) = old.value {
            self.ct_var_env.insert(old.name.clone(), v);
        }
        if let Some(ty) = old.ty {
            self.ct_var_types.insert(old.name.clone(), ty);
        }
        if let Some(ty) = old.type_var {
            self.ct_type_env.insert(old.name.clone(), ty);
        }
        if old.untyped {
            self.ct_untyped_vars.insert(old.name.clone());
        }
        if old.uninit {
            self.ct_uninit_vars.insert(old.name.clone());
        }
        if old.uninit_type {
            self.ct_uninit_types.insert(old.name);
        }
    }

    fn check_ct_foreach_stmt(
        &mut self,
        idx_var: Option<&String>,
        val_var: &String,
        iterable: &crate::c3::ast::Expr,
        body: &[Stmt],
        span: Span,
    ) -> TypedStmt {
        let enum_item_ty = self.ct_foreach_enum_item_ty(iterable);
        let items = self.eval_ct_iterable(iterable);
        let prev_idx = idx_var.map(|k| self.take_ct_binding(k));
        let prev_val = self.take_ct_binding(val_var);
        let mut out = Vec::new();
        for (i, item) in items.into_iter().enumerate() {
            if let Some(iv) = idx_var {
                self.ct_var_env.insert(iv.clone(), ConstVal::Int(i as i128));
                self.ct_var_types.remove(iv);
            }
            self.ct_var_env.insert(val_var.clone(), item);
            if let Some(etid) = enum_item_ty {
                self.ct_var_types.insert(val_var.clone(), etid);
            } else {
                self.ct_var_types.remove(val_var);
            }
            for s in body {
                out.push(self.check_stmt(s));
            }
        }
        self.restore_ct_binding(prev_val);
        if let Some(old) = prev_idx {
            self.restore_ct_binding(old);
        }
        TypedStmt {
            kind: TypedStmtKind::FlatBlock(out),
            span,
        }
    }

    pub(crate) fn ct_zero_elem(&self, elem_ty: TypeId) -> ConstVal {
        if self.types.is_slice(elem_ty) {
            ConstVal::String(Vec::new())
        } else {
            self.zero_const(elem_ty)
        }
    }

    fn check_ct_local_var(&mut self, vd: &VarDecl) -> TypedStmt {
        let rest = &vd.name[1..];
        // Compile-time type variable: `var $FunctionType = $Typeof(...);` or `var $Rep;`
        if rest.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
            let tid = if let Some(ref init_e) = vd.init {
                self.ct_uninit_types.remove(&vd.name);
                if let Some(ConstVal::Typeid(raw)) = self.eval_const_expr(init_e) {
                    self.find_type_by_stable_id(raw)
                        .unwrap_or_else(|| self.resolve_typeof_preserving_fn(init_e))
                } else if matches!(
                    init_e.kind,
                    crate::c3::ast::ExprKind::TypeProp { ref prop, .. } if prop == "typeid"
                ) || self.try_resolve_expr_as_type_id(init_e).is_some()
                {
                    self.resolve_typeof_preserving_fn(init_e)
                } else {
                    self.err(
                        init_e.span,
                        format!("Expected a type assigned to {}.", vd.name),
                    );
                    TypeId::INT
                }
            } else {
                self.ct_uninit_types.insert(vd.name.clone());
                self.ct_type_env.remove(&vd.name);
                return TypedStmt {
                    kind: TypedStmtKind::Nop,
                    span: vd.span,
                };
            };
            self.ct_type_env.insert(vd.name.clone(), tid);
            return TypedStmt {
                kind: TypedStmtKind::Nop,
                span: vd.span,
            };
        }
        // Compile-time value variable: `var $x = ...;`, `typeid[] $types = {};`, `sz $i = 0;`
        let is_untyped_list_decl = vd.ty.as_ref().is_some_and(|te| {
            matches!(
                &te.kind,
                TypeExprKind::Named { path, generic_args }
                    if generic_args.is_empty() && path.len() == 1 && path[0] == "untypedlist"
            )
        });
        let declared_ty = if is_untyped_list_decl {
            None
        } else {
            vd.ty.as_ref().map(|t| self.resolve_type(t))
        };
        if let Some(dt) = declared_ty
            && (dt == TypeId::VOID || self.types.unwrap_optional(dt) == TypeId::VOID)
        {
            self.err(
                vd.span,
                "Expected a runtime or compile time type with a well-defined zero value.",
            );
            return TypedStmt {
                kind: TypedStmtKind::Nop,
                span: vd.span,
            };
        }
        if let Some(ref init_e) = vd.init {
            use crate::c3::ast::ExprKind;
            let declared_ty = match (declared_ty, &init_e.kind) {
                (Some(ty), ExprKind::InitList(elems)) if self.is_inferred_len(ty) => {
                    self.init_list_len_type(ty, elems, init_e.span)
                }
                _ => declared_ty,
            };
            self.ct_uninit_vars.remove(&vd.name);
            if self.is_extern_const_expr(init_e) {
                self.err(
                    init_e.span,
                    format!(
                        "{} must be assigned a compile-time constant. 'extern' constants are resolved at link time.",
                        vd.name
                    ),
                );
                return TypedStmt {
                    kind: TypedStmtKind::Nop,
                    span: vd.span,
                };
            }
            if declared_ty.is_none()
                && matches!(init_e.kind, crate::c3::ast::ExprKind::InitList(_))
                && let Some(val) = self.eval_const_expr(init_e)
            {
                self.ct_var_env.insert(vd.name.clone(), val);
                self.ct_var_types.remove(&vd.name);
                self.ct_untyped_vars.insert(vd.name.clone());
                return TypedStmt {
                    kind: TypedStmtKind::Nop,
                    span: vd.span,
                };
            }
            let mark = self.errors.len();
            let constant = InitializerContext {
                constant: true,
                ..self.initializer
            };
            let checked = self.with_initializer(constant, |this| {
                if matches!(
                    init_e.kind,
                    ExprKind::TypedInit { .. }
                        | ExprKind::Slice { .. }
                        | ExprKind::Field { .. }
                        | ExprKind::Index { .. }
                        | ExprKind::TypeProp { .. }
                        | ExprKind::Ident(_)
                        | ExprKind::Binary {
                            op: crate::c3::ast::BinaryOp::CtConcat,
                            ..
                        }
                ) && declared_ty.is_none()
                {
                    this.eval_const_typed(init_e)
                } else if let Some(ty) = declared_ty {
                    this.checked_ct_initializer(init_e, ty).map(|v| (ty, v))
                } else {
                    this.checked_const(init_e, None)
                }
            });
            if let Some((ty, val)) = checked
                && (self.holds_form(&val, ty)
                    || declared_ty.is_none()
                        && matches!(val, ConstVal::Member { .. } | ConstVal::List(_)))
            {
                let val = self.editable_const(ty, val);
                self.ct_var_env.insert(vd.name.clone(), val);
                self.ct_var_types.insert(vd.name.clone(), ty);
                if declared_ty.is_none() {
                    self.ct_untyped_vars.insert(vd.name.clone());
                } else {
                    self.ct_untyped_vars.remove(&vd.name);
                }
                return TypedStmt {
                    kind: TypedStmtKind::Nop,
                    span: vd.span,
                };
            }
            if self.errors.len() > mark {
                return TypedStmt {
                    kind: TypedStmtKind::Nop,
                    span: vd.span,
                };
            }
            if let crate::c3::ast::ExprKind::Field { base, name } = &init_e.kind
                && let Some(owner_tid) = self.try_resolve_expr_as_type_id(base)
                && let Some(mval) = self.resolve_type_member_const(owner_tid, name)
            {
                self.ct_var_env.insert(vd.name.clone(), mval);
                self.ct_var_types.remove(&vd.name);
                self.ct_untyped_vars.insert(vd.name.clone());
                return TypedStmt {
                    kind: TypedStmtKind::Nop,
                    span: vd.span,
                };
            }
            // Check if RHS is runtime constant (`&g + 1`, `{ &g + 1, null }`) or `void` vs runtime non-constant:
            let em = self.errors.len();
            let rhs_te =
                self.with_initializer(constant, |this| this.check_expr(init_e, declared_ty));
            if self.errors.len() == em {
                if rhs_te.ty == TypeId::VOID {
                    self.err(
                        init_e.span,
                        "This expression is not a real value, so you cannot assign it to a compile time variable.",
                    );
                } else if self.is_runtime_const_typed_expr(&rhs_te, None)
                    || self.const_place(&rhs_te).is_some()
                {
                    let final_ty = declared_ty.unwrap_or(rhs_te.ty);
                    let cv = match &rhs_te.kind {
                        TypedExprKind::ArrayLit(items) => (items.iter())
                            .map(|it| self.ct_runtime_const_value(it))
                            .collect::<Option<Vec<_>>>()
                            .map(ConstVal::List),
                        _ => self.ct_runtime_const_value(&rhs_te),
                    };
                    // An initializer list with no compile-time form is held
                    // as an object.
                    let cv = match cv {
                        Some(v) if self.holds_form(&v, final_ty) => Some(v),
                        _ if matches!(init_e.kind, crate::c3::ast::ExprKind::InitList(_))
                            && self.types.is_aggregate(final_ty)
                            && self.is_runtime_const_typed_expr(&rhs_te, None) =>
                        {
                            Some(self.ct_object(final_ty, rhs_te))
                        }
                        cv => cv,
                    };
                    match cv {
                        Some(cv) => {
                            self.ct_var_env.insert(vd.name.clone(), cv);
                            self.ct_var_types.insert(vd.name.clone(), final_ty);
                            self.ct_untyped_vars.remove(&vd.name);
                        }
                        None => self.err(
                            init_e.span,
                            format!("{} cannot hold this run-time constant.", vd.name),
                        ),
                    }
                } else {
                    self.err(
                        init_e.span,
                        "You can only assign constants to a compile time variable.",
                    );
                }
            }
            return TypedStmt {
                kind: TypedStmtKind::Nop,
                span: vd.span,
            };
        }
        let init_val = if is_untyped_list_decl {
            ConstVal::List(Vec::new())
        } else if let Some(dt) = declared_ty {
            if let Some((elem_ty, arr_len)) = self
                .types
                .array_info(dt)
                .or_else(|| self.types.vector_info(dt))
            {
                if arr_len > 65_536 {
                    self.err(
                        vd.span,
                        "Compile-time array exceeds maximum compile-time element limit.",
                    );
                    ConstVal::List(Vec::new())
                } else {
                    let zero = self.ct_zero_elem(elem_ty);
                    ConstVal::List(alloc::vec![zero; arr_len as usize])
                }
            } else if self
                .types
                .slice_elem(self.types.unwrap_distinct(dt))
                .is_some_and(|e| e == TypeId::CHAR)
            {
                ConstVal::String(Vec::new())
            } else if self.types.is_slice(self.types.unwrap_distinct(dt)) {
                ConstVal::List(Vec::new())
            } else {
                self.zero_const(dt)
            }
        } else {
            self.ct_uninit_vars.insert(vd.name.clone());
            ConstVal::Int(0)
        };
        self.ct_var_env.insert(vd.name.clone(), init_val);
        if let Some(dt) = declared_ty {
            self.ct_uninit_vars.remove(&vd.name);
            self.ct_var_types.insert(vd.name.clone(), dt);
            self.ct_untyped_vars.remove(&vd.name);
        } else {
            self.ct_var_types.remove(&vd.name);
            self.ct_untyped_vars.insert(vd.name.clone());
        }
        TypedStmt {
            kind: TypedStmtKind::Nop,
            span: vd.span,
        }
    }

    fn check_local_var(&mut self, vd: &VarDecl) -> TypedStmt {
        if !self.decl_attrs_enabled(&vd.attrs, true) {
            return TypedStmt {
                kind: TypedStmtKind::Nop,
                span: vd.span,
            };
        }
        if vd.name.starts_with('$') && !vd.is_static && !vd.is_tlocal {
            return self.check_ct_local_var(vd);
        }
        if self.initializer.static_storage
            && !self.in_defined_probe
            && !self.macro_owner_stack.is_empty()
        {
            self.err(
                vd.span,
                "Macros with declarations may not be used outside of functions.",
            );
        }
        let exp_vd_attrs = self.expand_attrs(&vd.attrs);
        self.eval_align_attr(&exp_vd_attrs, vd.span);
        if vd.is_const {
            self.check_constant_attrs(&exp_vd_attrs);
        }
        if vd.ty.is_none()
            && !vd.is_const
            && self.macro_owner_stack.is_empty()
            && !super::has_attr(&exp_vd_attrs, "safeinfer")
            && !vd
                .init
                .as_ref()
                .is_some_and(|e| matches!(e.kind, crate::c3::ast::ExprKind::Lambda { .. }))
        {
            self.err(
                vd.span,
                "Type inference with 'var' is only allowed inside macros.",
            );
        }
        if !self.macro_owner_stack.is_empty()
            && self.scopes.last().is_some_and(|s| s.contains_key(&vd.name))
        {
            self.err(
                vd.span,
                format!("'{}' would shadow a previous declaration.", vd.name),
            );
        }
        let resolved_ty = vd.ty.as_ref().map(|te| self.resolve_type(te));

        if vd.is_static || vd.is_tlocal {
            if vd.is_tlocal && self.is_compiler_rt_mod(&self.cur_mod) {
                self.err(vd.span, "Thread locals may not be used in compiler-rt.");
            }
            if super::has_attr(&vd.attrs, "export") {
                self.err(
                    vd.span,
                    "'@export' is not a valid local static variable attribute.",
                );
            }
            if vd.no_init
                && let Some(t) = resolved_ty
                && self.type_requires_mustinit(t)
            {
                self.err(
                    vd.span,
                    format!(
                        "`{}` requires initialization ('@mustinit'); remove '@noinit'.",
                        self.types.type_name(t)
                    ),
                );
            }
            return self.check_static_local_var(vd, resolved_ty);
        }

        self.macro_unbound_ellipsis_params.remove(&vd.name);
        if let Some(top_bound) = self.macro_bound_frames.last_mut() {
            top_bound.remove(&vd.name);
        }
        let prebound_lid = if let Some(t) = resolved_ty
            && !self.is_inferred_len(t)
            && self.lookup_scope(&vd.name).is_none()
            && self.lookup_global_in_scope(&vd.name).is_none()
            && self.find_const_in_scope(&vd.name).is_none()
        {
            let lid = self.alloc_local(vd.name.clone(), t, false);
            self.bind_local(vd.name.clone(), lid);
            Some(lid)
        } else {
            None
        };

        let before_init = self.errors.len();
        let ctx = InitializerContext {
            local: prebound_lid.or(self.initializer.local),
            ..self.initializer
        };
        let (ty, init) = self.with_initializer(ctx, |this| match (resolved_ty, &vd.init) {
            (Some(t), Some(init_e)) => {
                let coerced = this.check_init_for(t, init_e);
                let t = if this.is_inferred_len(t) {
                    coerced.ty
                } else {
                    t
                };
                (t, Some(coerced))
            }
            (Some(t), None) => (t, None),
            (None, Some(init_e)) => {
                let checked = this.check_expr(init_e, None);
                let ty = this.inferred_init_type(None, &checked, init_e, init_e.span);
                if matches!(
                    &checked.kind,
                    TypedExprKind::Rethrow(sub) if matches!(sub.kind, TypedExprKind::OptionalErr(_))
                ) {
                    this.err(
                        init_e.span,
                        "No type can be inferred from the optional result.",
                    );
                } else if ty != TypeId::CT_UNTYPED_LIST
                    && (ty.is_ct_only()
                        || matches!(checked.kind, TypedExprKind::Const(ConstVal::Member { .. })))
                {
                    this.err(
                        init_e.span,
                        "Cannot declare a runtime variable of a compile time type.",
                    );
                }
                (ty, Some(checked))
            }
            (None, None) => {
                this.err(vd.span, "`var` declaration requires an initializer");
                (TypeId::INT, None)
            }
        });
        self.check_stack_object_size(ty, true, vd.span);

        if vd.no_init && self.type_requires_mustinit(ty) {
            self.err(
                vd.span,
                format!(
                    "`{}` requires initialization ('@mustinit'); remove '@noinit'.",
                    self.types.type_name(ty)
                ),
            );
        }
        let lid = if let Some(existing) = prebound_lid {
            existing
        } else {
            let lid = self.alloc_local(vd.name.clone(), ty, false);
            self.bind_local(vd.name.clone(), lid);
            lid
        };
        if vd.is_const {
            self.const_locals.insert(lid);
        } else {
            self.cur_locals[lid.0 as usize].is_runtime_binding = true;
        }
        if !vd.is_const && !vd.attrs.is_empty() {
            let ltags = self.check_nested_tags(&vd.attrs);
            if !ltags.is_empty() {
                self.local_tags.insert(lid, ltags);
            }
        }
        let mut init = init;
        // Only successful constant initializers need folding. Re-evaluating
        // an invalid one repeats its diagnostics and can cache a bogus value.
        if vd.is_const
            && self.errors.len() == before_init
            && let Some(ref init_e) = vd.init
            && let Some(cv) = init
                .as_ref()
                .and_then(|ie| self.fold_const(ie))
                .filter(|cv| self.scalar_const_of_type(cv, ty).is_some())
                .or_else(|| self.eval_const_for_type(init_e, ty))
                .or_else(|| self.eval_const_expr(init_e))
        {
            // A scalar constant is stored as its value: it is evaluated at
            // compile time, where `long::min / -1` wraps, and not again at
            // run time, where the division traps on x86-64.
            if let Some(v) = self.scalar_const_of_type(&cv, ty) {
                init = Some(TypedExpr {
                    kind: TypedExprKind::Const(v),
                    ty,
                    span: init_e.span,
                });
            }
            self.local_const_vals.insert(lid, cv);
        }
        TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: lid,
                init,
                zero_init: !vd.no_init,
            },
            span: vd.span,
        }
    }

    fn check_static_local_var(&mut self, vd: &VarDecl, resolved_ty: Option<TypeId>) -> TypedStmt {
        let span = vd.span;
        let ctx = InitializerContext {
            static_storage: true,
            ..self.initializer
        };
        let err_before = self.errors.len();
        let (ty, const_init, runtime_init) =
            self.with_initializer(ctx, |this| match (resolved_ty, &vd.init) {
                (Some(t), Some(init_e)) => {
                    let coerced = this.check_init_for(t, init_e);
                    let t = if this.is_inferred_len(t) {
                        coerced.ty
                    } else {
                        t
                    };
                    if this.errors.len() == err_before {
                        this.validate_static_initializer(
                            &coerced,
                            init_e,
                            t,
                            None,
                            init_e.span,
                            NOT_CONSTANT,
                        );
                    }
                    if this.errors.len() == err_before
                        && let Some(cv) = this.fold_initializer(&coerced, init_e, t)
                    {
                        if let ConstVal::String(bytes) = &cv
                            && this.types.is_slice(t)
                        {
                            (t, GlobalInit::StringSlice(bytes.clone()), None)
                        } else if let Some(bytes) = this.serialize_const_bytes(&cv, t) {
                            (t, GlobalInit::Bytes(bytes), None)
                        } else if let Some(si) = this.try_extract_static_global_reloc(&coerced) {
                            (t, si, None)
                        } else {
                            (t, GlobalInit::Zero, Some(coerced))
                        }
                    } else if let Some(si) = this.try_extract_static_global_reloc(&coerced) {
                        (t, si, None)
                    } else {
                        (t, GlobalInit::Zero, Some(coerced))
                    }
                }
                (Some(t), None) => (t, GlobalInit::Zero, None),
                (None, Some(init_e)) => {
                    let checked = this.check_expr(init_e, None);
                    let t = this.inferred_init_type(None, &checked, init_e, init_e.span);
                    if this.errors.len() == err_before {
                        this.validate_static_initializer(
                            &checked,
                            init_e,
                            t,
                            None,
                            init_e.span,
                            NOT_CONSTANT,
                        );
                    }
                    if this.errors.len() == err_before
                        && let Some(cv) = this.fold_initializer(&checked, init_e, t)
                    {
                        if let ConstVal::String(bytes) = &cv
                            && this.types.is_slice(t)
                        {
                            (t, GlobalInit::StringSlice(bytes.clone()), None)
                        } else if let Some(bytes) = this.serialize_const_bytes(&cv, t) {
                            (t, GlobalInit::Bytes(bytes), None)
                        } else {
                            (t, GlobalInit::Zero, Some(checked))
                        }
                    } else {
                        (t, GlobalInit::Zero, Some(checked))
                    }
                }
                (None, None) => {
                    this.err(span, "`var` declaration requires an initializer");
                    (TypeId::INT, GlobalInit::Zero, None)
                }
            });

        let gid = GlobalId(self.globals.len() as u32);
        let mod_clean = self.cur_mod.replace("::", "_");
        let link_name = format!("__c3_static_{mod_clean}_{}_{}", vd.name, gid.0);
        self.globals.push(GlobalInfo {
            section: None,
            id: gid,
            name: vd.name.clone(),
            link_name,
            ty,
            is_const: vd.is_const && runtime_init.is_none(),
            is_tlocal: vd.is_tlocal,
            is_extern: false,
            is_exported: false,
            is_external_linkage: false,
            is_nostrip: false,
            is_weak: false,
            is_stdlib: self.unit_is_stdlib(self.cur_unit_idx),
            qualified_name: vd.name.clone(),
            source_file: self.cur_unit_idx as u32,
            local: self.cur_fn_id.map(|owner| crate::c3::hir::StaticLocal {
                owner,
                decl: self.cur_stmt_start,
                scope_end: self.scope_ends.last().copied().unwrap_or(0),
            }),
            artificial: false,
            const_init: None,
        });
        self.global_inits.push(Some(const_init));
        self.scopes
            .last_mut()
            .unwrap()
            .insert(vd.name.clone(), ScopeBinding::StaticGlobal(gid));

        if let Some(init_expr) = runtime_init {
            let guard_id = GlobalId(self.globals.len() as u32);
            let guard_link = format!("__c3_static_guard_{mod_clean}_{}_{}", vd.name, guard_id.0);
            self.globals.push(GlobalInfo {
                section: None,
                id: guard_id,
                name: format!("__guard_{}", vd.name),
                link_name: guard_link,
                ty: TypeId::BOOL,
                is_const: false,
                is_tlocal: vd.is_tlocal,
                is_extern: false,
                is_exported: false,
                is_external_linkage: false,
                is_nostrip: false,
                is_weak: false,
                is_stdlib: self.unit_is_stdlib(self.cur_unit_idx),
                qualified_name: String::new(),
                source_file: self.cur_unit_idx as u32,
                local: None,
                artificial: true,
                const_init: None,
            });
            self.global_inits.push(Some(GlobalInit::Zero));

            let guard_ref = TypedExpr {
                kind: TypedExprKind::Global(guard_id),
                ty: TypeId::BOOL,
                span,
            };
            let not_init = TypedExpr {
                kind: TypedExprKind::Unary {
                    op: crate::c3::hir::TypedUnaryOp::LogNot,
                    expr: Box::new(guard_ref.clone()),
                },
                ty: TypeId::BOOL,
                span,
            };
            let set_guard = TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(guard_ref),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Bool(true)),
                            ty: TypeId::BOOL,
                            span,
                        }),
                    },
                    ty: TypeId::BOOL,
                    span,
                }),
                span,
            };
            let set_val = TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Global(gid),
                            ty,
                            span,
                        }),
                        rhs: Box::new(init_expr),
                    },
                    ty,
                    span,
                }),
                span,
            };
            TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: not_init,
                    then_br: Box::new(TypedStmt {
                        kind: TypedStmtKind::Block(alloc::vec![set_val, set_guard]),
                        span,
                    }),
                    else_br: None,
                },
                span,
            }
        } else {
            TypedStmt {
                kind: TypedStmtKind::Nop,
                span,
            }
        }
    }

    fn check_contract_assert(&mut self, clause: &crate::c3::ast::ContractClause) -> TypedStmt {
        self.build_contract_check(clause)
    }

    fn check_return_stmt(&mut self, opt_e: Option<&crate::c3::ast::Expr>, span: Span) -> TypedStmt {
        let _ = self.check_defer_return(span);
        if let Some(target) = self.macro_ret_stack.last() {
            let exit_label = target.exit_label;
            let caller_hint = target.caller_hint;
            let macro_ensures = target.ensures.clone();
            let macro_opt_returns = target.opt_returns.clone();
            let is_always_const = target.is_always_const;
            return match opt_e {
                None => {
                    if is_always_const {
                        self.err(span, "'@const' macros must provide a return value.");
                    }
                    if let Some(t) = self.macro_ret_stack.last_mut() {
                        t.used_return = true;
                    }
                    TypedStmt {
                        kind: TypedStmtKind::Break(exit_label),
                        span,
                    }
                }
                Some(e) => {
                    let void_opt = self.types.make_optional(TypeId::VOID);
                    let cur_expected = self.macro_ret_stack.last().and_then(|t| t.expected_ty);
                    let pre_result = self.macro_ret_stack.last().and_then(|t| t.result_ty);
                    if cur_expected.is_none()
                        && pre_result.is_none()
                        && matches!(&e.kind, crate::c3::ast::ExprKind::InitList(elems) if elems.is_empty())
                    {
                        let lid = self
                            .macro_ret_stack
                            .last()
                            .and_then(|t| t.result_local)
                            .unwrap_or_else(|| {
                                self.alloc_local(String::from("__c3_macro_ret"), TypeId::INT, false)
                            });
                        if let Some(t) = self.macro_ret_stack.last_mut() {
                            t.result_local = Some(lid);
                            t.used_return = true;
                        }
                        return TypedStmt {
                            kind: TypedStmtKind::Break(exit_label),
                            span,
                        };
                    }
                    let hint = if cur_expected.is_some() {
                        cur_expected
                    } else if matches!(e.kind, crate::c3::ast::ExprKind::InitList(_)) {
                        pre_result.filter(|&t| t != void_opt).or(caller_hint)
                    } else if matches!(
                        e.kind,
                        crate::c3::ast::ExprKind::OptionalFault(_)
                            | crate::c3::ast::ExprKind::Lambda { .. }
                    ) {
                        caller_hint
                    } else {
                        None
                    };
                    let checked = self.check_expr(e, hint);
                    let cur_result = self.macro_ret_stack.last().and_then(|t| t.result_ty);
                    let mut rty = cur_expected.or(cur_result).unwrap_or(checked.ty);
                    if cur_expected.is_none() {
                        if cur_result == Some(void_opt)
                            && checked.ty != void_opt
                            && checked.ty != TypeId::VOID
                        {
                            let inner = self.types.unwrap_optional(checked.ty);
                            rty = self.types.make_optional(inner);
                        } else if let Some(prev) = cur_result
                            && prev != checked.ty
                        {
                            let either_opt = self.types.is_optional(prev)
                                || self.types.is_optional(checked.ty)
                                || matches!(checked.kind, TypedExprKind::OptionalErr(_));
                            let pi = self.types.unwrap_optional(prev);
                            let ci = self.types.unwrap_optional(checked.ty);
                            let base_common = if pi == TypeId::VOID {
                                ci
                            } else if ci == TypeId::VOID {
                                pi
                            } else if let Some(cnum) = self.eval_typed_const_num(&checked)
                                && super::validate_casts::const_num_fits_type(&self.types, cnum, pi)
                            {
                                pi
                            } else {
                                self.common_arith_type(pi, ci)
                            };
                            rty = if either_opt {
                                self.types.make_optional(base_common)
                            } else {
                                base_common
                            };
                        }
                    }
                    let coerced = self.coerce_expr(checked, rty);
                    self.check_return_fault_contract(&coerced, macro_opt_returns.as_deref(), span);
                    self.check_static_ensure_on_return(e, &coerced, &macro_ensures, span);
                    let existing_lid = self.macro_ret_stack.last().and_then(|t| t.result_local);
                    let lid = if rty == TypeId::VOID || rty == TypeId::CT_UNTYPED_LIST {
                        None
                    } else if let Some(l) = existing_lid {
                        if let Some(info) = self.cur_locals.get_mut(l.0 as usize)
                            && info.ty != rty
                        {
                            info.ty = rty;
                        }
                        Some(l)
                    } else {
                        Some(self.alloc_local(String::from("__c3_macro_ret"), rty, false))
                    };
                    if let Some(t) = self.macro_ret_stack.last_mut() {
                        t.result_ty = Some(rty);
                        if lid.is_some() {
                            t.result_local = lid;
                        }
                        t.used_return = true;
                    }
                    let is_err_ret = matches!(coerced.kind, TypedExprKind::OptionalErr(_));
                    let mut stmts = Vec::with_capacity(2);
                    if let Some(res_lid) = lid {
                        stmts.push(TypedStmt {
                            kind: TypedStmtKind::Expr(TypedExpr {
                                kind: TypedExprKind::Assign {
                                    lhs: Box::new(TypedExpr {
                                        kind: TypedExprKind::Local(res_lid),
                                        ty: rty,
                                        span,
                                    }),
                                    rhs: Box::new(coerced),
                                },
                                ty: rty,
                                span,
                            }),
                            span,
                        });
                        if self.types.is_optional(rty) && !is_err_ret {
                            stmts.push(TypedStmt {
                                kind: TypedStmtKind::If {
                                    label_id: None,
                                    cond: TypedExpr {
                                        kind: TypedExprKind::Binary {
                                            op: BinaryOp::Ne,
                                            lhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::OptionalFault(Box::new(
                                                    TypedExpr {
                                                        kind: TypedExprKind::Local(res_lid),
                                                        ty: rty,
                                                        span,
                                                    },
                                                )),
                                                ty: TypeId::FAULT,
                                                span,
                                            }),
                                            rhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::Const(ConstVal::Uint(0)),
                                                ty: TypeId::FAULT,
                                                span,
                                            }),
                                        },
                                        ty: TypeId::BOOL,
                                        span,
                                    },
                                    then_br: Box::new(TypedStmt {
                                        kind: TypedStmtKind::BreakCatch(exit_label),
                                        span,
                                    }),
                                    else_br: None,
                                },
                                span,
                            });
                        }
                    } else {
                        stmts.push(TypedStmt {
                            kind: TypedStmtKind::Expr(coerced),
                            span,
                        });
                    }
                    stmts.push(TypedStmt {
                        kind: if is_err_ret {
                            TypedStmtKind::BreakCatch(exit_label)
                        } else {
                            TypedStmtKind::Break(exit_label)
                        },
                        span,
                    });
                    TypedStmt {
                        kind: TypedStmtKind::Block(stmts),
                        span,
                    }
                }
            };
        }
        let ret_ty = self.cur_fn_ret;
        let ensures = self.cur_fn_ensures.clone();
        match opt_e {
            None => {
                let ret_stmt = if self.types.is_optional(ret_ty)
                    && self.types.unwrap_optional(ret_ty) == TypeId::VOID
                {
                    let ok = TypedExpr {
                        kind: TypedExprKind::OptionalOk(Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                            ty: TypeId::VOID,
                            span,
                        })),
                        ty: ret_ty,
                        span,
                    };
                    TypedStmt {
                        kind: TypedStmtKind::Return(Some(ok)),
                        span,
                    }
                } else {
                    TypedStmt {
                        kind: TypedStmtKind::Return(None),
                        span,
                    }
                };
                if ensures.is_empty() {
                    return ret_stmt;
                }
                let mut stmts = Vec::with_capacity(ensures.len() + 1);
                for c in &ensures {
                    stmts.push(self.check_contract_assert(c));
                }
                stmts.push(ret_stmt);
                TypedStmt {
                    kind: TypedStmtKind::Block(stmts),
                    span,
                }
            }
            Some(e) => {
                let err_before = self.errors.len();
                let checked = self.check_expr(e, Some(ret_ty));
                let coerced = self.coerce_expr(checked, ret_ty);
                if self.errors.len() == err_before {
                    self.check_return_stack_escape(e, &coerced, span);
                    let fn_opt_rets = self.cur_fn_opt_returns.clone();
                    self.check_return_fault_contract(&coerced, fn_opt_rets.as_deref(), span);
                    self.check_static_ensure_on_return(e, &coerced, &ensures, span);
                }
                if ensures.is_empty() {
                    return TypedStmt {
                        kind: TypedStmtKind::Return(Some(coerced)),
                        span,
                    };
                }
                let ret_lid = self.alloc_local(String::from("__c3_ret_val"), ret_ty, false);
                let mut stmts = Vec::with_capacity(ensures.len() + 2);
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: ret_lid,
                        init: Some(coerced),
                        zero_init: false,
                    },
                    span,
                });
                self.scopes.push(BTreeMap::new());
                self.bind_local(String::from("__c3_ret_val"), ret_lid);
                if self.types.is_optional(ret_ty) {
                    let inner_ty = self.types.unwrap_optional(ret_ty);
                    let saved_unwrapped = self.unwrapped_opt_locals.clone();
                    self.unwrapped_opt_locals.insert(ret_lid, inner_ty);
                    let mut ensure_stmts = Vec::with_capacity(ensures.len());
                    for c in &ensures {
                        ensure_stmts.push(self.check_contract_assert(c));
                    }
                    self.unwrapped_opt_locals = saved_unwrapped;
                    let ok_cond = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Eq,
                            lhs: Box::new(TypedExpr {
                                kind: TypedExprKind::OptionalFault(Box::new(TypedExpr {
                                    kind: TypedExprKind::Local(ret_lid),
                                    ty: ret_ty,
                                    span,
                                })),
                                ty: TypeId::FAULT,
                                span,
                            }),
                            rhs: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Uint(0)),
                                ty: TypeId::FAULT,
                                span,
                            }),
                        },
                        ty: TypeId::BOOL,
                        span,
                    };
                    stmts.push(TypedStmt {
                        kind: TypedStmtKind::If {
                            label_id: None,
                            cond: ok_cond,
                            then_br: Box::new(TypedStmt {
                                kind: TypedStmtKind::Block(ensure_stmts),
                                span,
                            }),
                            else_br: None,
                        },
                        span,
                    });
                } else {
                    for c in &ensures {
                        stmts.push(self.check_contract_assert(c));
                    }
                }
                self.scopes.pop();
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::Return(Some(TypedExpr {
                        kind: TypedExprKind::Local(ret_lid),
                        ty: ret_ty,
                        span,
                    })),
                    span,
                });
                TypedStmt {
                    kind: TypedStmtKind::Block(stmts),
                    span,
                }
            }
        }
    }

    fn if_body_error(
        misplaced_then: Option<Span>,
        then_br: &Stmt,
        else_br: Option<&Stmt>,
    ) -> Option<(Span, &'static str)> {
        if let Some(at) = misplaced_then {
            return Some((
                at,
                "The 'then' part of a single line if-statement must start on the same line as the 'if' or use '{ }'.",
            ));
        }
        let eb = else_br?;
        if !matches!(then_br.kind, StmtKind::Block(_)) {
            return Some((
                then_br.span,
                "if-statements with an 'else' must use '{ }' even around a single statement.",
            ));
        }
        match &eb.kind {
            StmtKind::If {
                then_br: inner,
                misplaced_then: None,
                ..
            } if !matches!(inner.kind, StmtKind::Block(_)) => Some((
                inner.span,
                "An 'else if' must use '{ }' even around a single statement.",
            )),
            StmtKind::Block(_) | StmtKind::If { .. } => None,
            _ => Some((
                eb.span,
                "An 'else' must use '{ }' even around a single statement.",
            )),
        }
    }

    fn check_if_stmt(
        &mut self,
        label: Option<String>,
        cond: &IfCond,
        misplaced_then: Option<Span>,
        then_br: &Stmt,
        else_br: Option<&Stmt>,
        span: Span,
    ) -> TypedStmt {
        let before_cond = self.errors.len();
        let try_narrows = self.try_target_opt_locals(cond);
        let catch_narrows = self.catch_target_opt_locals(cond);
        self.scopes.push(BTreeMap::new());
        let cond_expr = match cond {
            IfCond::Expr(e) => {
                let ce = self.check_expr(e, Some(TypeId::BOOL));
                self.coerce_to_bool(ce)
            }
            IfCond::VarBind {
                ty,
                name,
                expr,
                extra,
            } => {
                let want = ty.as_ref().map(|t| self.resolve_type(t));
                let ce = self.check_expr(expr, want);
                let vty = want.unwrap_or(ce.ty);
                let coerced = self.coerce_expr(ce, vty);
                let lid = self.alloc_local(name.clone(), vty, false);
                self.bind_local(name.clone(), lid);
                let init_s = TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: lid,
                        init: Some(coerced),
                        zero_init: false,
                    },
                    span: expr.span,
                };
                let cond_val = if let Some(ex) = extra {
                    let ex_ce = self.check_expr(ex, Some(TypeId::BOOL));
                    self.coerce_to_bool(ex_ce)
                } else {
                    self.coerce_to_bool(TypedExpr {
                        kind: TypedExprKind::Local(lid),
                        ty: vty,
                        span: expr.span,
                    })
                };
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![init_s],
                        value: Some(Box::new(cond_val)),
                    },
                    ty: TypeId::BOOL,
                    span: expr.span,
                }
            }
            IfCond::TryBind {
                ty,
                name,
                expr,
                chain,
            } => self.check_try_bind_cond(ty.as_ref(), name, expr, chain),
            IfCond::CatchBind {
                name,
                expr,
                extra_exprs,
            } => self.check_catch_bind_cond(name.as_ref(), expr, extra_exprs),
        };
        if let Some((at, message)) = Self::if_body_error(misplaced_then, then_br, else_br) {
            if self.errors.len() == before_cond {
                self.err(at, message);
            }
            // The body is not a valid part of this statement. Don't emit
            // follow-on errors from inside it or leak condition bindings.
            self.scopes.pop();
            return TypedStmt {
                kind: TypedStmtKind::Nop,
                span,
            };
        }
        let label_id = label.map(|lbl| {
            let lid = self.alloc_label();
            self.loop_stack.push(LoopTarget {
                label: Some(lbl),
                label_id: lid,
                is_switch: false,
                is_break_only: true,
                scrut_ty: None,
            });
            lid
        });
        let before_if = self.unwrapped_opt_locals.clone();
        for &(lid, inner) in &try_narrows {
            self.unwrapped_opt_locals.insert(lid, inner);
        }
        let then_s = self.check_stmt(then_br);
        let after_then = self.unwrapped_opt_locals.clone();
        self.scopes.pop();
        self.unwrapped_opt_locals = before_if.clone();
        for &(lid, inner) in &catch_narrows {
            self.unwrapped_opt_locals.insert(lid, inner);
        }
        let else_s = else_br.map(|eb| Box::new(self.check_stmt(eb)));
        let after_else = self.unwrapped_opt_locals.clone();
        let then_exits = self.stmt_always_exits(&then_s, label_id);
        let else_exits = else_s
            .as_deref()
            .is_some_and(|eb| self.stmt_always_exits(eb, label_id));
        let mut merged = before_if;
        if !then_exits {
            merged.retain(|k, _| after_then.contains_key(k));
        }
        if !else_exits {
            merged.retain(|k, _| after_else.contains_key(k));
        }
        if !catch_narrows.is_empty() && then_exits {
            for &(lid, inner) in &catch_narrows {
                if else_s.is_none() || after_else.contains_key(&lid) {
                    merged.insert(lid, inner);
                }
            }
        } else if !try_narrows.is_empty() && else_exits {
            for &(lid, inner) in &try_narrows {
                if after_then.contains_key(&lid) {
                    merged.insert(lid, inner);
                }
            }
        }
        self.unwrapped_opt_locals = merged;
        if label_id.is_some() {
            self.loop_stack.pop();
        }
        TypedStmt {
            kind: TypedStmtKind::If {
                label_id,
                cond: cond_expr,
                then_br: Box::new(then_s),
                else_br: else_s,
            },
            span,
        }
    }

    fn check_catch_bind_cond(
        &mut self,
        name: Option<&String>,
        expr: &crate::c3::ast::Expr,
        extra_exprs: &[crate::c3::ast::Expr],
    ) -> TypedExpr {
        let lid = if let Some(n) = name {
            let id = self.alloc_local(n.clone(), TypeId::FAULT, false);
            self.bind_local(n.clone(), id);
            Some(id)
        } else if !extra_exprs.is_empty() {
            Some(self.alloc_local(String::from("__catch_tmp"), TypeId::FAULT, false))
        } else {
            None
        };
        let oe = self.check_expr(expr, None);
        let mut acc = TypedExpr {
            kind: TypedExprKind::CatchBind {
                local: lid,
                expr: Box::new(oe),
            },
            ty: TypeId::BOOL,
            span: expr.span,
        };
        for ex in extra_exprs {
            let next_oe = self.check_expr(ex, None);
            let next_cb = TypedExpr {
                kind: TypedExprKind::CatchBind {
                    local: lid,
                    expr: Box::new(next_oe),
                },
                ty: TypeId::BOOL,
                span: ex.span,
            };
            let merged_span = acc.span.merge(ex.span);
            acc = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::LogOr,
                    lhs: Box::new(acc),
                    rhs: Box::new(next_cb),
                },
                ty: TypeId::BOOL,
                span: merged_span,
            };
        }
        acc
    }

    fn check_single_try_bind(
        &mut self,
        ty: Option<&TypeExpr>,
        name: &str,
        bind_expr: &crate::c3::ast::Expr,
    ) -> TypedExpr {
        let explicit_inner = ty.map(|t| self.resolve_type(t));
        let expected_opt = explicit_inner.map(|t| self.types.make_optional(t));
        let mut oe = self.check_expr(bind_expr, expected_opt);
        let inner_ty = if !self.types.is_optional(oe.ty) {
            self.err(
                bind_expr.span,
                format!(
                    "`try` requires an optional expression, got `{}`",
                    self.types.type_name(oe.ty)
                ),
            );
            let fallback = explicit_inner.unwrap_or(oe.ty);
            let lid = self.alloc_local(String::from(name), fallback, false);
            self.bind_local(String::from(name), lid);
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Bool(false)),
                ty: TypeId::BOOL,
                span: bind_expr.span,
            };
        } else {
            let src_inner = self.types.unwrap_optional(oe.ty);
            if src_inner == TypeId::VOID {
                self.err(bind_expr.span, "cannot bind a value from `void?` optional");
                let fallback = explicit_inner.unwrap_or(TypeId::INT);
                let lid = self.alloc_local(String::from(name), fallback, false);
                self.bind_local(String::from(name), lid);
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Bool(false)),
                    ty: TypeId::BOOL,
                    span: bind_expr.span,
                };
            }
            if let Some(want_inner) = explicit_inner {
                let want_opt = self.types.make_optional(want_inner);
                oe = self.coerce_expr(oe, want_opt);
                want_inner
            } else {
                src_inner
            }
        };
        let lid = self.alloc_local(String::from(name), inner_ty, false);
        self.bind_local(String::from(name), lid);
        TypedExpr {
            kind: TypedExprKind::TryBind {
                local: lid,
                expr: Box::new(oe),
            },
            ty: TypeId::BOOL,
            span: bind_expr.span,
        }
    }

    fn check_try_bind_cond(
        &mut self,
        ty: Option<&TypeExpr>,
        name: &str,
        expr: &crate::c3::ast::Expr,
        chain: &[TryChainElem],
    ) -> TypedExpr {
        let (bind_expr, tail_cond) = if chain.is_empty()
            && let crate::c3::ast::ExprKind::Binary {
                op: BinaryOp::LogAnd,
                ref lhs,
                ref rhs,
            } = expr.kind
        {
            (lhs.as_ref(), Some(rhs.as_ref()))
        } else {
            (expr, None)
        };
        let mut acc = self.check_single_try_bind(ty, name, bind_expr);
        if let Some(rhs_e) = tail_cond {
            let rc = self.check_expr(rhs_e, Some(TypeId::BOOL));
            let rc = self.coerce_to_bool(rc);
            acc = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::LogAnd,
                    lhs: Box::new(acc),
                    rhs: Box::new(rc),
                },
                ty: TypeId::BOOL,
                span: expr.span,
            };
        }
        for el in chain {
            let rhs = match el {
                TryChainElem::Bind {
                    ty: bty,
                    name: bname,
                    expr: bexpr,
                } => self.check_single_try_bind(bty.as_ref(), bname, bexpr),
                TryChainElem::Cond(ce) => {
                    let rc = self.check_expr(ce, Some(TypeId::BOOL));
                    self.coerce_to_bool(rc)
                }
            };
            let merged_span = acc.span.merge(rhs.span);
            acc = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::LogAnd,
                    lhs: Box::new(acc),
                    rhs: Box::new(rhs),
                },
                ty: TypeId::BOOL,
                span: merged_span,
            };
        }
        acc
    }

    fn check_while_stmt(
        &mut self,
        label: Option<String>,
        cond: &IfCond,
        body: &Stmt,
        span: Span,
    ) -> TypedStmt {
        let lid = self.alloc_label();
        self.scopes.push(BTreeMap::new());
        let cond_expr = match cond {
            IfCond::Expr(e) => {
                let ce = self.check_expr(e, Some(TypeId::BOOL));
                self.coerce_to_bool(ce)
            }
            IfCond::VarBind {
                ty,
                name,
                expr,
                extra,
            } => {
                let want = ty.as_ref().map(|t| self.resolve_type(t));
                let ce = self.check_expr(expr, want);
                let vty = want.unwrap_or(ce.ty);
                let coerced = self.coerce_expr(ce, vty);
                let lid = self.alloc_local(name.clone(), vty, false);
                self.bind_local(name.clone(), lid);
                let init_s = TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: lid,
                        init: Some(coerced),
                        zero_init: false,
                    },
                    span: expr.span,
                };
                let cond_val = if let Some(ex) = extra {
                    let ex_ce = self.check_expr(ex, Some(TypeId::BOOL));
                    self.coerce_to_bool(ex_ce)
                } else {
                    self.coerce_to_bool(TypedExpr {
                        kind: TypedExprKind::Local(lid),
                        ty: vty,
                        span: expr.span,
                    })
                };
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![init_s],
                        value: Some(Box::new(cond_val)),
                    },
                    ty: TypeId::BOOL,
                    span: expr.span,
                }
            }
            IfCond::TryBind {
                ty,
                name,
                expr,
                chain,
            } => self.check_try_bind_cond(ty.as_ref(), name, expr, chain),
            IfCond::CatchBind {
                name,
                expr,
                extra_exprs,
            } => self.check_catch_bind_cond(name.as_ref(), expr, extra_exprs),
        };
        self.loop_stack.push(LoopTarget {
            label,
            label_id: lid,
            is_switch: false,
            is_break_only: false,
            scrut_ty: None,
        });
        let tbody = self.check_stmt(body);
        self.loop_stack.pop();
        self.scopes.pop();
        TypedStmt {
            kind: TypedStmtKind::Loop {
                label_id: lid,
                cond: Some(cond_expr),
                step: None,
                body: Box::new(tbody),
            },
            span,
        }
    }

    fn check_for_stmt(
        &mut self,
        label: Option<String>,
        init: Option<&Stmt>,
        cond: Option<&crate::c3::ast::Expr>,
        step: Option<&crate::c3::ast::Expr>,
        body: &Stmt,
        span: Span,
    ) -> TypedStmt {
        self.scopes.push(BTreeMap::new());
        let init_s = init.map(|s| match &s.kind {
            StmtKind::Block(stmts) => TypedStmt {
                kind: TypedStmtKind::Block(self.check_stmt_list(stmts)),
                span: s.span,
            },
            _ => self.check_stmt(s),
        });
        let cond_e = cond.map(|c| {
            // `for (init; T name = expr; step)` binds `name` in the loop's scope (visible in body & step).
            if let crate::c3::ast::ExprKind::StmtExpr(ref stmts) = c.kind
                && stmts.len() == 2
                && let StmtKind::VarDecl(ref vd) = stmts[0].kind
                && let StmtKind::Expr(ref tail_e) = stmts[1].kind
            {
                let decl_stmt = self.check_local_var(vd);
                let te = self.check_expr(tail_e, Some(TypeId::BOOL));
                let cond_bool = self.coerce_to_bool(te);
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![decl_stmt],
                        value: Some(Box::new(cond_bool)),
                    },
                    ty: TypeId::BOOL,
                    span: c.span,
                }
            } else {
                let ce = self.check_expr(c, Some(TypeId::BOOL));
                self.coerce_to_bool(ce)
            }
        });
        let step_e = step.map(|s| self.check_expr(s, None));
        let lid = self.alloc_label();
        self.loop_stack.push(LoopTarget {
            label,
            label_id: lid,
            is_switch: false,
            is_break_only: false,
            scrut_ty: None,
        });
        let tbody = self.check_stmt(body);
        self.loop_stack.pop();
        self.scopes.pop();

        let lp = TypedStmt {
            kind: TypedStmtKind::Loop {
                label_id: lid,
                cond: cond_e,
                step: step_e,
                body: Box::new(tbody),
            },
            span,
        };
        if let Some(is) = init_s {
            TypedStmt {
                kind: TypedStmtKind::Block(alloc::vec![is, lp]),
                span,
            }
        } else {
            lp
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn check_foreach_stmt(
        &mut self,
        label: Option<String>,
        reverse: bool,
        index_var: Option<&(Option<crate::c3::ast::TypeExpr>, String)>,
        elem_ty_expr: Option<&crate::c3::ast::TypeExpr>,
        elem_by_ref: bool,
        elem_name: &str,
        collection: &crate::c3::ast::Expr,
        body: &Stmt,
        span: Span,
    ) -> TypedStmt {
        self.scopes.push(BTreeMap::new());
        let declared_elem_ty = elem_ty_expr.map(|te| self.resolve_type(te));
        let coll_expected = if let crate::c3::ast::ExprKind::InitList(ref elems) = collection.kind
            && let Some(et) = declared_elem_ty
        {
            Some(self.types.make_array(et, elems.len() as u64))
        } else {
            None
        };
        let coll = self.check_expr(collection, coll_expected);
        let coll_ty = coll.ty;
        let coll_inout = if self.expr_is_out_param_ref(&coll) || self.lvalue_is_out_param(&coll) {
            Some(crate::c3::ast::ParamInOutMode::Out)
        } else if self.expr_is_in_param_ref(&coll) || self.is_in_param_write_target(&coll) {
            Some(crate::c3::ast::ParamInOutMode::In)
        } else {
            None
        };
        let coll_is_const = self.is_const_write_target(&coll) || self.is_const_slice_data(&coll);
        if !elem_by_ref && coll_inout == Some(crate::c3::ast::ParamInOutMode::Out) {
            self.err(collection.span, "'out' parameters may not be read.");
        }
        if self.is_fam_array_type(self.types.unwrap_distinct(coll_ty)) {
            self.err(
                collection.span,
                "It is not possible to enumerate over a flexible array member.",
            );
        }
        // For fixed arrays / operator containers that are lvalues, store a pointer instead of
        // copying so `foreach (&x : arr)` mutates in place and `@operator(&[])` takes `&self`.
        let capture_by_ptr = (self.types.array_info(coll_ty).is_some()
            || self.types.vector_info(coll_ty).is_some()
            || self
                .find_operator(coll_ty, crate::c3::sema::OperatorKind::Len)
                .is_some())
            && !self.types.is_ptr(coll_ty)
            && matches!(
                coll.kind,
                TypedExprKind::Local(_)
                    | TypedExprKind::Global(_)
                    | TypedExprKind::Deref(_)
                    | TypedExprKind::Field { bitfield: None, .. }
                    | TypedExprKind::Index { .. }
            );
        let (stored_ty, stored_init) = if capture_by_ptr {
            let pty = self.types.make_ptr(coll_ty);
            (
                pty,
                TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(coll)),
                    ty: pty,
                    span,
                },
            )
        } else {
            (coll_ty, coll)
        };
        // Materialize collection (or pointer to it) in a local so it is evaluated once.
        let coll_local = self.alloc_local(String::from("__fe_coll"), stored_ty, false);
        let init_coll = TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: coll_local,
                init: Some(stored_init),
                zero_init: false,
            },
            span,
        };

        let (coll_elem_ty, len_expr, access, op_idx_ty) =
            self.foreach_collection_info(coll_local, stored_ty, elem_by_ref, span);

        let len_local = self.alloc_local(String::from("__fe_len"), TypeId::USZ, false);
        let init_len = TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: len_local,
                init: Some(len_expr),
                zero_init: false,
            },
            span,
        };

        let idx_local = self.alloc_local(String::from("__fe_idx"), TypeId::USZ, false);
        let init_idx = TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: idx_local,
                init: Some(if reverse {
                    TypedExpr {
                        kind: TypedExprKind::Local(len_local),
                        ty: TypeId::USZ,
                        span,
                    }
                } else {
                    TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(0)),
                        ty: TypeId::USZ,
                        span,
                    }
                }),
                zero_init: false,
            },
            span,
        };

        let cond = if reverse {
            TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Gt,
                    lhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Local(idx_local),
                        ty: TypeId::USZ,
                        span,
                    }),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(0)),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: TypeId::BOOL,
                span,
            }
        } else {
            TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Lt,
                    lhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Local(idx_local),
                        ty: TypeId::USZ,
                        span,
                    }),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Local(len_local),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: TypeId::BOOL,
                span,
            }
        };

        let mut body_prefix = Vec::new();
        if reverse {
            body_prefix.push(TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::IncDec {
                        target: Box::new(TypedExpr {
                            kind: TypedExprKind::Local(idx_local),
                            ty: TypeId::USZ,
                            span,
                        }),
                        delta: -1,
                        is_post: false,
                    },
                    ty: TypeId::USZ,
                    span,
                }),
                span,
            });
        }

        if let Some((idx_ty_opt, idx_name)) = index_var {
            let ity = idx_ty_opt
                .as_ref()
                .map(|t| self.resolve_type(t))
                .or(op_idx_ty)
                .unwrap_or(TypeId::ISZ);
            if !self.types.is_int(ity)
                && !matches!(
                    self.types.get(self.types.unwrap_distinct(ity)).kind,
                    crate::c3::types::TypeKind::Enum(_)
                )
            {
                self.err(
                    span,
                    format!(
                        "Index variable must be an integer or enum type, not '{}'.",
                        self.types.type_name(ity)
                    ),
                );
            }
            let user_idx = self.alloc_local(idx_name.clone(), ity, false);
            self.bind_local(idx_name.clone(), user_idx);
            let raw_idx = TypedExpr {
                kind: TypedExprKind::Local(idx_local),
                ty: TypeId::USZ,
                span,
            };
            let val = self.cast_internal(raw_idx, ity);
            body_prefix.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: user_idx,
                    init: Some(val),
                    zero_init: false,
                },
                span,
            });
        }

        let idx_ref = TypedExpr {
            kind: TypedExprKind::Local(idx_local),
            ty: TypeId::USZ,
            span,
        };
        let op_idx_arg = if let Some(ety) = op_idx_ty {
            TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: Box::new(idx_ref.clone()),
                    from: TypeId::USZ,
                    to: ety,
                },
                ty: ety,
                span,
            }
        } else {
            idx_ref.clone()
        };
        let (bind_ty, bind_init) = match access {
            ForeachAccess::Ptr(base_ptr_expr) => {
                let elem_sz = self.types.size_of(coll_elem_ty);
                let elem_lval = TypedExpr {
                    kind: TypedExprKind::Index {
                        base: Box::new(base_ptr_expr),
                        index: Box::new(idx_ref),
                        elem_size: elem_sz,
                        bound: None,
                    },
                    ty: coll_elem_ty,
                    span,
                };
                if elem_by_ref {
                    let raw_pty = self.types.make_ptr(coll_elem_ty);
                    let target_pty = match declared_elem_ty {
                        Some(dt) if self.types.is_ptr(dt) => dt,
                        Some(dt) => self.types.make_ptr(dt),
                        None => raw_pty,
                    };
                    let addr = TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(elem_lval)),
                        ty: raw_pty,
                        span,
                    };
                    (target_pty, self.coerce_expr(addr, target_pty))
                } else {
                    let target_ty = declared_elem_ty.unwrap_or(coll_elem_ty);
                    (target_ty, self.coerce_expr(elem_lval, target_ty))
                }
            }
            ForeachAccess::OpIndexRef(coll_obj, ref_fid) => {
                let ptr_call =
                    self.build_operator_call(ref_fid, coll_obj, alloc::vec![op_idx_arg], span);
                if elem_by_ref {
                    let target_pty = match declared_elem_ty {
                        Some(dt) if self.types.is_ptr(dt) => dt,
                        Some(dt) => self.types.make_ptr(dt),
                        None => ptr_call.ty,
                    };
                    (target_pty, self.coerce_expr(ptr_call, target_pty))
                } else {
                    let elem_val = TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(ptr_call)),
                        ty: coll_elem_ty,
                        span,
                    };
                    let target_ty = declared_elem_ty.unwrap_or(coll_elem_ty);
                    (target_ty, self.coerce_expr(elem_val, target_ty))
                }
            }
            ForeachAccess::OpIndex(coll_obj, idx_fid) => {
                let elem_val =
                    self.build_operator_call(idx_fid, coll_obj, alloc::vec![op_idx_arg], span);
                let target_ty = declared_elem_ty.unwrap_or(coll_elem_ty);
                (target_ty, self.coerce_expr(elem_val, target_ty))
            }
        };
        let elem_local = self.alloc_local(String::from(elem_name), bind_ty, false);
        self.bind_local(String::from(elem_name), elem_local);
        if elem_by_ref {
            if let Some(mode) = coll_inout {
                self.local_inout.insert(elem_local, mode);
            }
            if coll_is_const {
                self.const_locals.insert(elem_local);
            }
        }
        body_prefix.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: elem_local,
                init: Some(bind_init),
                zero_init: false,
            },
            span,
        });

        let lid = self.alloc_label();
        self.loop_stack.push(LoopTarget {
            label,
            label_id: lid,
            is_switch: false,
            is_break_only: false,
            scrut_ty: None,
        });
        let user_body = self.check_stmt(body);
        self.loop_stack.pop();
        self.scopes.pop();

        body_prefix.push(user_body);
        let step = if reverse {
            None
        } else {
            Some(TypedExpr {
                kind: TypedExprKind::IncDec {
                    target: Box::new(TypedExpr {
                        kind: TypedExprKind::Local(idx_local),
                        ty: TypeId::USZ,
                        span,
                    }),
                    delta: 1,
                    is_post: false,
                },
                ty: TypeId::USZ,
                span,
            })
        };

        let lp = TypedStmt {
            kind: TypedStmtKind::Loop {
                label_id: lid,
                cond: Some(cond),
                step,
                body: Box::new(TypedStmt {
                    kind: TypedStmtKind::Block(body_prefix),
                    span,
                }),
            },
            span,
        };
        TypedStmt {
            kind: TypedStmtKind::Block(alloc::vec![init_coll, init_len, init_idx, lp]),
            span,
        }
    }

    fn foreach_collection_info(
        &mut self,
        coll_local: LocalId,
        coll_ty: TypeId,
        elem_by_ref: bool,
        span: Span,
    ) -> (TypeId, TypedExpr, ForeachAccess, Option<TypeId>) {
        let local_expr = TypedExpr {
            kind: TypedExprKind::Local(coll_local),
            ty: coll_ty,
            span,
        };
        // Auto-dereference pointer to collection (`&arr`, `List*`, `Slice*`, etc.)
        let (eff_expr, eff_ty, from_ptr) = if let Some(inner) = self.types.ptr_elem(coll_ty) {
            (
                TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(local_expr.clone())),
                    ty: inner,
                    span,
                },
                inner,
                Some(local_expr.clone()),
            )
        } else {
            (local_expr, coll_ty, None)
        };
        if let Some(elem) = self.types.slice_elem(eff_ty) {
            let pty = self.types.make_ptr(elem);
            let len = TypedExpr {
                kind: TypedExprKind::SliceLen(Box::new(eff_expr.clone())),
                ty: TypeId::USZ,
                span,
            };
            let ptr = TypedExpr {
                kind: TypedExprKind::SlicePtr(Box::new(eff_expr)),
                ty: pty,
                span,
            };
            return (elem, len, ForeachAccess::Ptr(ptr), None);
        }
        if let Some((elem, n)) = self
            .types
            .array_info(eff_ty)
            .or_else(|| self.types.vector_info(eff_ty))
        {
            let pty = self.types.make_ptr(elem);
            let len = TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                ty: TypeId::USZ,
                span,
            };
            let ptr = if let Some(raw_ptr) = from_ptr {
                TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(raw_ptr),
                        from: coll_ty,
                        to: pty,
                    },
                    ty: pty,
                    span,
                }
            } else {
                TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(eff_expr)),
                    ty: pty,
                    span,
                }
            };
            return (elem, len, ForeachAccess::Ptr(ptr), None);
        }
        // User container implementing `@operator(len)` + `@operator(&[])` / `@operator([])`
        if let Some(len_fid) = self.find_operator(eff_ty, crate::c3::sema::OperatorKind::Len) {
            let idx_ref_fid = self.find_operator(eff_ty, crate::c3::sema::OperatorKind::IndexRef);
            let idx_fid = self.find_operator(eff_ty, crate::c3::sema::OperatorKind::Index);
            let chosen = if elem_by_ref {
                idx_ref_fid.map(|f| (true, f))
            } else {
                idx_fid
                    .map(|f| (false, f))
                    .or_else(|| idx_ref_fid.map(|f| (true, f)))
            };
            if let Some((is_ref_op, op_fid)) = chosen {
                let len_call =
                    self.build_operator_call(len_fid, eff_expr.clone(), Vec::new(), span);
                let len = self.cast_internal(len_call, TypeId::USZ);
                let op_ret = self.fn_sigs[op_fid.0 as usize].ret;
                let raw_op_idx_ty = self.fn_sigs[op_fid.0 as usize].params.get(1).map(|p| p.ty);
                if let Some(pt) = raw_op_idx_ty
                    && !self.types.is_int(pt)
                    && !matches!(
                        self.types.get(self.types.unwrap_distinct(pt)).kind,
                        crate::c3::types::TypeKind::Enum(_)
                    )
                {
                    self.err(
                        span,
                        "Only types indexed by integers or enums may be used with 'foreach'.",
                    );
                }
                let op_idx_ty = raw_op_idx_ty;
                let elem = if is_ref_op {
                    self.types.ptr_elem(op_ret).unwrap_or(op_ret)
                } else {
                    op_ret
                };
                let acc = if is_ref_op {
                    ForeachAccess::OpIndexRef(eff_expr, op_fid)
                } else {
                    ForeachAccess::OpIndex(eff_expr, op_fid)
                };
                return (elem, len, acc, op_idx_ty);
            }
        }
        // Struct with `.entries` pointer and `.size` / `.len` (e.g. `List{T}`)
        if let Some((e_off, e_ty, _)) = self.types.lookup_field(eff_ty, "entries")
            && let Some(elem) = self.types.ptr_elem(e_ty)
            && let Some((s_off, s_ty, _)) = self
                .types
                .lookup_field(eff_ty, "size")
                .or_else(|| self.types.lookup_field(eff_ty, "len"))
        {
            let len = self.cast_internal(
                TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(eff_expr.clone()),
                        offset: s_off,
                        bitfield: None,
                        member: None,
                    },
                    ty: s_ty,
                    span,
                },
                TypeId::USZ,
            );
            let ptr = TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(eff_expr),
                    offset: e_off,
                    bitfield: None,
                    member: None,
                },
                ty: e_ty,
                span,
            };
            return (elem, len, ForeachAccess::Ptr(ptr), None);
        }
        self.err(
            span,
            format!(
                "cannot iterate over `{}` with `foreach`",
                self.types.type_name(coll_ty)
            ),
        );
        (
            TypeId::INT,
            TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Uint(0)),
                ty: TypeId::USZ,
                span,
            },
            ForeachAccess::Ptr(TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Null),
                ty: TypeId::VOID_PTR,
                span,
            }),
            None,
        )
    }

    fn check_switch_stmt(
        &mut self,
        label: Option<String>,
        expr: Option<&crate::c3::ast::Expr>,
        attrs: &[crate::c3::ast::Attribute],
        cases: &[crate::c3::ast::SwitchCase],
        span: Span,
    ) -> TypedStmt {
        let scrut_span = expr.map_or(span, |e| e.span);
        let scrut = expr.map(|e| self.check_expr(e, None));
        let is_any_switch = scrut.as_ref().is_some_and(|s| s.ty == TypeId::ANY);
        let match_expr = scrut.map(|s| {
            if is_any_switch {
                TypedExpr {
                    kind: TypedExprKind::AnyTypeid(Box::new(s)),
                    ty: TypeId::TYPEID,
                    span,
                }
            } else {
                s
            }
        });
        let scrut_ty = match_expr.as_ref().map(|s| s.ty);

        let lid = self.alloc_label();
        self.loop_stack.push(LoopTarget {
            label,
            label_id: lid,
            is_switch: true,
            is_break_only: false,
            scrut_ty,
        });
        self.switch_nextcases.push((lid, Vec::new()));

        let err_before = self.errors.len();
        let mut typed_cases = Vec::new();
        let mut default_idx = None;
        for (ci, c) in cases.iter().enumerate() {
            if c.patterns.is_empty() {
                default_idx = Some(ci);
            }
            let mut pats = Vec::new();
            for p in &c.patterns {
                match p {
                    CasePattern::Single(e) => {
                        let ce = self.check_switch_pattern_expr(e, scrut_ty);
                        pats.push(TypedCasePattern::Value(ce));
                    }
                    CasePattern::Range(lo, hi) => {
                        let vlo = self.check_switch_pattern_expr(lo, scrut_ty);
                        let vhi = self.check_switch_pattern_expr(hi, scrut_ty);
                        pats.push(TypedCasePattern::Range(vlo, vhi));
                    }
                    CasePattern::Type(te) => {
                        let tid = self.resolve_type(te);
                        pats.push(TypedCasePattern::Value(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Typeid(
                                self.types.stable_typeid(tid),
                            )),
                            ty: TypeId::TYPEID,
                            span: te.span,
                        }));
                    }
                }
            }
            self.scopes.push(BTreeMap::new());
            let stmts = self.check_stmt_list(&c.stmts);
            self.scopes.pop();
            typed_cases.push(TypedSwitchCase {
                patterns: pats,
                stmts,
            });
        }
        self.loop_stack.pop();
        let nextcases = self
            .switch_nextcases
            .pop()
            .map(|(_, list)| list)
            .unwrap_or_default();
        if self.errors.len() == err_before {
            self.validate_switch_stmt(
                scrut_ty,
                scrut_span,
                attrs,
                cases,
                &typed_cases,
                default_idx,
                &nextcases,
                span,
            );
        }

        TypedStmt {
            kind: TypedStmtKind::Switch {
                label_id: lid,
                expr: match_expr,
                cases: typed_cases,
                default_idx,
            },
            span,
        }
    }

    fn check_switch_pattern_expr(
        &mut self,
        e: &crate::c3::ast::Expr,
        scrut_ty: Option<TypeId>,
    ) -> TypedExpr {
        // Allow bare enum variant name in `switch (enum_val) { case RED: ... }`.
        if let Some(sty) = scrut_ty
            && let crate::c3::ast::ExprKind::Ident(ref vname) = e.kind
            && let TypeKind::Enum(ref el) = self.types.get(sty).kind
            && let Some(v) = el.variants.iter().find(|v| &v.name == vname)
        {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(v.value)),
                ty: sty,
                span: e.span,
            };
        }
        let checked = self.check_expr(e, scrut_ty);
        if let Some(sty) = scrut_ty {
            self.coerce_expr(checked, sty)
        } else {
            self.coerce_to_bool(checked)
        }
    }

    fn check_nextcase_stmt(
        &mut self,
        label: Option<&str>,
        target: Option<&crate::c3::ast::Expr>,
        is_default: bool,
        span: Span,
    ) -> TypedStmt {
        if let Some(l) = self.find_nextcase_switch(label, span) {
            let target_expr = if let Some(te) = target {
                if let Some(sty) = l.scrut_ty {
                    let checked_te = self.check_switch_pattern_expr(te, Some(sty));
                    if !is_default
                        && let Some((_, list)) = self
                            .switch_nextcases
                            .iter_mut()
                            .rev()
                            .find(|(sw_lid, _)| *sw_lid == l.label_id)
                    {
                        list.push((checked_te.clone(), te.span));
                    }
                    Some(checked_te)
                } else {
                    self.err(
                        span,
                        "'nextcase' cannot be used with an expressionless switch.",
                    );
                    None
                }
            } else {
                None
            };
            TypedStmt {
                kind: TypedStmtKind::Nextcase {
                    label_id: l.label_id,
                    target_case: if is_default { Some(usize::MAX) } else { None },
                    target_expr,
                },
                span,
            }
        } else {
            TypedStmt {
                kind: TypedStmtKind::Nop,
                span,
            }
        }
    }

    fn is_ct_mutation_expr(&self, expr: &crate::c3::ast::Expr) -> bool {
        use crate::c3::ast::{AssignOp, ExprKind, TypeExprKind, UnaryOp};
        match &expr.kind {
            ExprKind::Assign { op, lhs, .. } => {
                if matches!(&lhs.kind, ExprKind::Ident(n) if n.starts_with('$')) {
                    return true;
                }
                if let ExprKind::Index { base, .. } = &lhs.kind
                    && matches!(&base.kind, ExprKind::Ident(n) if n.starts_with('$'))
                {
                    return true;
                }
                *op == AssignOp::Assign
                    && matches!(
                        &lhs.kind,
                        ExprKind::TypeProp { ty, prop, .. }
                            if prop == "typeid"
                                && matches!(
                                    &ty.kind,
                                    TypeExprKind::Named { path, generic_args }
                                        if generic_args.is_empty() && path.len() == 1
                                )
                    )
            }
            ExprKind::Unary { op, expr: sub } => {
                let operand = match &sub.kind {
                    ExprKind::Index { base, .. } => &base.kind,
                    value => value,
                };
                matches!(
                    op,
                    UnaryOp::PreInc | UnaryOp::PostInc | UnaryOp::PreDec | UnaryOp::PostDec
                ) && matches!(
                    operand,
                    ExprKind::Ident(n) if self.ct_var_env.contains_key(n) || self.ct_uninit_vars.contains(n)
                )
            }
            _ => false,
        }
    }
}

enum ForeachAccess {
    Ptr(TypedExpr),
    OpIndex(TypedExpr, crate::c3::hir::FnId),
    OpIndexRef(TypedExpr, crate::c3::hir::FnId),
}

pub(crate) fn patch_macro_ret_stmts(
    stmts: &mut [TypedStmt],
    lid: LocalId,
    new_ty: TypeId,
    types: &crate::c3::types::TypeTable,
) {
    for s in stmts {
        patch_macro_ret_stmt(s, lid, new_ty, types);
    }
}

fn patch_macro_ret_stmt(
    stmt: &mut TypedStmt,
    lid: LocalId,
    new_ty: TypeId,
    types: &crate::c3::types::TypeTable,
) {
    match &mut stmt.kind {
        TypedStmtKind::Block(list) | TypedStmtKind::FlatBlock(list) => {
            patch_macro_ret_stmts(list, lid, new_ty, types)
        }
        TypedStmtKind::Expr(e) => patch_macro_ret_expr(e, lid, new_ty, types),
        TypedStmtKind::VarInit { init: Some(e), .. } => patch_macro_ret_expr(e, lid, new_ty, types),
        TypedStmtKind::If {
            cond,
            then_br,
            else_br,
            ..
        } => {
            patch_macro_ret_expr(cond, lid, new_ty, types);
            patch_macro_ret_stmt(then_br, lid, new_ty, types);
            if let Some(eb) = else_br {
                patch_macro_ret_stmt(eb, lid, new_ty, types);
            }
        }
        TypedStmtKind::Loop {
            cond, step, body, ..
        } => {
            if let Some(c) = cond {
                patch_macro_ret_expr(c, lid, new_ty, types);
            }
            if let Some(st) = step {
                patch_macro_ret_expr(st, lid, new_ty, types);
            }
            patch_macro_ret_stmt(body, lid, new_ty, types);
        }
        TypedStmtKind::DoWhile { body, cond, .. } => {
            patch_macro_ret_stmt(body, lid, new_ty, types);
            if let Some(c) = cond {
                patch_macro_ret_expr(c, lid, new_ty, types);
            }
        }
        TypedStmtKind::Switch { expr, cases, .. } => {
            if let Some(sc) = expr {
                patch_macro_ret_expr(sc, lid, new_ty, types);
            }
            for c in cases {
                patch_macro_ret_stmts(&mut c.stmts, lid, new_ty, types);
            }
        }
        TypedStmtKind::Defer { body, .. } => patch_macro_ret_stmt(body, lid, new_ty, types),
        TypedStmtKind::Return(Some(e)) | TypedStmtKind::Assert { cond: e, .. } => {
            patch_macro_ret_expr(e, lid, new_ty, types);
        }
        _ => {}
    }
}

fn patch_macro_ret_expr(
    expr: &mut TypedExpr,
    lid: LocalId,
    new_ty: TypeId,
    types: &crate::c3::types::TypeTable,
) {
    match &mut expr.kind {
        TypedExprKind::Local(l) if *l == lid => {
            expr.ty = new_ty;
        }
        TypedExprKind::Assign { lhs, rhs } => {
            if matches!(lhs.kind, TypedExprKind::Local(l) if l == lid) && lhs.ty != new_ty {
                let inner_new = types.unwrap_optional(new_ty);
                lhs.ty = new_ty;
                expr.ty = new_ty;
                if matches!(rhs.kind, TypedExprKind::OptionalErr(_)) {
                    rhs.ty = new_ty;
                } else if let TypedExprKind::OptionalOk(inner) = &mut rhs.kind {
                    if inner.ty != inner_new {
                        let from_ty = inner.ty;
                        let old_inner = core::mem::replace(
                            inner.as_mut(),
                            TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Int(0)),
                                ty: TypeId::VOID,
                                span: expr.span,
                            },
                        );
                        *inner.as_mut() = TypedExpr {
                            kind: TypedExprKind::Cast {
                                expr: Box::new(old_inner),
                                from: from_ty,
                                to: inner_new,
                            },
                            ty: inner_new,
                            span: expr.span,
                        };
                    }
                    rhs.ty = new_ty;
                } else if !types.is_optional(rhs.ty) {
                    if rhs.ty != inner_new {
                        let from_ty = rhs.ty;
                        let old_rhs = core::mem::replace(
                            rhs.as_mut(),
                            TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Int(0)),
                                ty: TypeId::VOID,
                                span: expr.span,
                            },
                        );
                        *rhs.as_mut() = TypedExpr {
                            kind: TypedExprKind::Cast {
                                expr: Box::new(old_rhs),
                                from: from_ty,
                                to: inner_new,
                            },
                            ty: inner_new,
                            span: expr.span,
                        };
                    }
                    if types.is_optional(new_ty) {
                        let old_rhs = core::mem::replace(
                            rhs.as_mut(),
                            TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Int(0)),
                                ty: TypeId::VOID,
                                span: expr.span,
                            },
                        );
                        *rhs.as_mut() = TypedExpr {
                            kind: TypedExprKind::OptionalOk(Box::new(old_rhs)),
                            ty: new_ty,
                            span: expr.span,
                        };
                    }
                }
            } else {
                patch_macro_ret_expr(lhs, lid, new_ty, types);
                patch_macro_ret_expr(rhs, lid, new_ty, types);
            }
        }
        TypedExprKind::BlockExpr { stmts, value } => {
            patch_macro_ret_stmts(stmts, lid, new_ty, types);
            if let Some(v) = value {
                patch_macro_ret_expr(v, lid, new_ty, types);
            }
        }
        TypedExprKind::OptionalFault(sub)
        | TypedExprKind::OptionalVal(sub)
        | TypedExprKind::OptionalOk(sub)
        | TypedExprKind::OptionalErr(sub)
        | TypedExprKind::Rethrow(sub)
        | TypedExprKind::ForceUnwrap(sub)
        | TypedExprKind::Deref(sub)
        | TypedExprKind::AddrOf(sub)
        | TypedExprKind::Bitcast(sub)
        | TypedExprKind::Unary { expr: sub, .. }
        | TypedExprKind::Cast { expr: sub, .. } => {
            patch_macro_ret_expr(sub, lid, new_ty, types);
        }
        TypedExprKind::Binary { lhs, rhs, .. } | TypedExprKind::OptionalOr { lhs, rhs } => {
            patch_macro_ret_expr(lhs, lid, new_ty, types);
            patch_macro_ret_expr(rhs, lid, new_ty, types);
        }
        TypedExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            patch_macro_ret_expr(cond, lid, new_ty, types);
            patch_macro_ret_expr(then_expr, lid, new_ty, types);
            patch_macro_ret_expr(else_expr, lid, new_ty, types);
        }
        TypedExprKind::Call { args, .. } | TypedExprKind::Builtin { args, .. } => {
            for a in args {
                patch_macro_ret_expr(a, lid, new_ty, types);
            }
        }
        _ => {}
    }
}

impl Analyzer {
    pub(crate) fn flush_pending_lambdas_from(&mut self, start_idx: usize) {
        if self.pending_fn_bodies.len() <= start_idx {
            return;
        }
        let queued: Vec<_> = self.pending_fn_bodies.drain(start_idx..).collect();
        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        let saved_fn_id = self.cur_fn_id;
        let saved_fn_name = self.cur_fn_name.clone();
        let saved_fn_ret = self.cur_fn_ret;
        let saved_fn_pure = self.cur_fn_is_pure;
        let saved_ensures = self.cur_fn_ensures.clone();
        let saved_opt_ret = self.cur_fn_opt_returns.clone();
        let saved_naked = self.cur_fn_is_naked;
        let saved_params = self.cur_fn_param_locals.clone();
        let saved_defers = self.defer_stack.clone();
        let saved_inout = self.local_inout.clone();
        let saved_consts = self.const_locals.clone();
        let saved_temps = self.temp_stack_locals.clone();
        let saved_nextcases = self.switch_nextcases.clone();
        let saved_locals = self.cur_locals.clone();
        let saved_ltags = self.local_tags.clone();
        let saved_lconsts = self.local_const_vals.clone();
        let saved_scopes = self.scopes.clone();
        let saved_unwrapped = self.unwrapped_opt_locals.clone();
        let saved_loops = self.loop_stack.clone();
        let saved_initializer = core::mem::take(&mut self.initializer);
        let saved_operand = core::mem::take(&mut self.operand);
        let saved_iasm = core::mem::replace(&mut self.in_inline_asm, false);
        let saved_uneval = core::mem::replace(&mut self.in_unevaluated_context, false);
        let saved_unbound = self.macro_unbound_ellipsis_params.clone();
        let saved_unbound_frames = core::mem::take(&mut self.macro_unbound_frames);
        let saved_bound_frames = core::mem::take(&mut self.macro_bound_frames);
        let saved_ret_stack = core::mem::take(&mut self.macro_ret_stack);
        let saved_owner_stack = core::mem::take(&mut self.macro_owner_stack);
        let saved_scope_floors = core::mem::take(&mut self.macro_scope_floors);
        let saved_expr_frames = core::mem::take(&mut self.macro_expr_frames);
        let saved_body_frames = core::mem::take(&mut self.macro_body_frames);
        let saved_va_frames = core::mem::take(&mut self.macro_va_frames);
        let saved_cv = self.ct_var_env.clone();
        let saved_cvt = self.ct_var_types.clone();
        let saved_cuv = self.ct_untyped_vars.clone();
        let saved_ct = self.ct_type_env.clone();
        let saved_uiv = self.ct_uninit_vars.clone();
        let saved_uit = self.ct_uninit_types.clone();
        let saved_md = self.macro_depth;
        let saved_ml = self.macro_limit_exceeded;

        for (mname, uidx, fid, decl) in queued {
            self.cur_unit_idx = uidx;
            if let Some(env) = self.lambda_ct_envs.remove(&fid) {
                self.ct_var_env = env.vars;
                self.ct_var_types = env.var_types;
                self.ct_untyped_vars = env.untyped_vars;
                self.ct_type_env = env.types;
                self.ct_uninit_vars = env.uninit_vars;
                self.ct_uninit_types = env.uninit_types;
                self.macro_unbound_ellipsis_params = env.unbound_ellipsis_params;
                self.macro_depth = env.macro_depth;
                self.macro_limit_exceeded = false;
            }
            self.check_fn_body(&mname, fid, &decl);
        }

        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
        self.cur_fn_id = saved_fn_id;
        self.cur_fn_name = saved_fn_name;
        self.cur_fn_ret = saved_fn_ret;
        self.cur_fn_is_pure = saved_fn_pure;
        self.cur_fn_ensures = saved_ensures;
        self.cur_fn_opt_returns = saved_opt_ret;
        self.cur_fn_is_naked = saved_naked;
        self.cur_fn_param_locals = saved_params;
        self.defer_stack = saved_defers;
        self.local_inout = saved_inout;
        self.const_locals = saved_consts;
        self.temp_stack_locals = saved_temps;
        self.switch_nextcases = saved_nextcases;
        self.cur_locals = saved_locals;
        self.local_tags = saved_ltags;
        self.local_const_vals = saved_lconsts;
        self.scopes = saved_scopes;
        self.unwrapped_opt_locals = saved_unwrapped;
        self.loop_stack = saved_loops;
        self.initializer = saved_initializer;
        self.operand = saved_operand;
        self.in_inline_asm = saved_iasm;
        self.in_unevaluated_context = saved_uneval;
        self.macro_unbound_ellipsis_params = saved_unbound;
        self.macro_unbound_frames = saved_unbound_frames;
        self.macro_bound_frames = saved_bound_frames;
        self.macro_ret_stack = saved_ret_stack;
        self.macro_owner_stack = saved_owner_stack;
        self.macro_scope_floors = saved_scope_floors;
        self.macro_expr_frames = saved_expr_frames;
        self.macro_body_frames = saved_body_frames;
        self.macro_va_frames = saved_va_frames;
        self.ct_var_env = saved_cv;
        self.ct_var_types = saved_cvt;
        self.ct_untyped_vars = saved_cuv;
        self.ct_type_env = saved_ct;
        self.ct_uninit_vars = saved_uiv;
        self.ct_uninit_types = saved_uit;
        self.macro_depth = saved_md;
        self.macro_limit_exceeded = saved_ml;
    }
}
