//! Checked static initializers, inferred sequence lengths and relocations.
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Analyzer, InitializerContext};
use crate::c3::ast::VarDecl;
use crate::c3::hir::{GlobalId, GlobalInit, LocalInfo, TypedExpr, TypedExprKind};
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
        let checked = self.const_slice_init(checked, gty);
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
        let (mut coerced, ty) = match coerced {
            TypedExpr {
                kind: TypedExprKind::OptionalOk(inner),
                ..
            } if owner.is_none() => (*inner, self.types.unwrap_optional(ty)),
            c => (c, ty),
        };
        if self.errors.len() == err_before {
            let (at, msg) = (init_expr.span, rule.nonconst);
            self.validate_static_initializer(&coerced, owner, at, msg);
        }
        let locals = core::mem::take(&mut self.cur_locals);
        let ok = self.errors.len() == err_before;
        let mut value = if ok {
            self.fold_initializer(&coerced)
        } else {
            None
        };
        if let Some(ConstVal::List(items)) = &value
            && !items.is_empty()
            && let Some(elem) = self.types.slice_elem(ty)
        {
            let gid = self.alloc_const_slice_backing(items, elem, coerced.span);
            self.globals[gid.0 as usize].is_const = self.initializer.constant;
            let slice = ConstVal::GlobalSlice {
                gid: gid.0,
                len: items.len() as u64,
            };
            coerced.kind = TypedExprKind::Const(slice.clone());
            value = Some(slice);
        }
        StaticInit {
            ty,
            expr: coerced,
            locals,
            value,
            ok,
        }
    }

    /// The value of the run-time constant `e` a compile-time variable holds.
    pub(super) fn ct_runtime_const_value(&self, e: &TypedExpr) -> Option<ConstVal> {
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
    pub(super) fn ct_object(&mut self, ty: TypeId, init: TypedExpr) -> ConstVal {
        ConstVal::GlobalValue {
            gid: self.alloc_const_object(ty, init),
            offset: 0,
            ty,
        }
    }

    /// A constant global of type `ty` holding the run-time constant `init`.
    pub(crate) fn alloc_const_object(&mut self, ty: TypeId, init: TypedExpr) -> u32 {
        let storage = self
            .fold_initializer(&init)
            .and_then(|cv| self.global_init_of_value(&cv, ty))
            .unwrap_or_else(|| GlobalInit::RuntimeExpr {
                expr: init.clone(),
                locals: Vec::new(),
            });
        let gid = self.alloc_static_const_global(ty, storage);
        self.globals[gid.0 as usize].const_init = Some(init);
        gid.0
    }

    /// A static constant slice needs an immutable backing array. A compile-time
    /// variable can instead bind the list directly if its elements all fold.
    pub(crate) fn const_slice_literal(
        &mut self,
        arr: &TypedExpr,
        len: u64,
        ty: TypeId,
    ) -> Option<TypedExpr> {
        if !self.initializer.constant
            || !self.is_runtime_const_typed_expr(arr, None)
            || (!self.initializer.static_storage
                && self
                    .fold_const(arr)
                    .is_some_and(|v| self.holds_form(&v, arr.ty)))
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
    fn const_slice_init(&mut self, checked: TypedExpr, gty: Option<TypeId>) -> TypedExpr {
        let Some(elem) = self.types.slice_elem(checked.ty) else {
            return checked;
        };
        if gty.is_none_or(|t| self.types.array_info(t).is_none())
            || Self::const_slice_array(&checked).is_some()
        {
            return checked;
        }
        let value = self.fold_initializer(&checked);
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
    pub(super) fn inferred_init_type(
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

    pub(super) fn try_extract_static_global_reloc(&self, expr: &TypedExpr) -> Option<GlobalInit> {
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
}
