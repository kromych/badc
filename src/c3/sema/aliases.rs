//! Type aliases bind a name without introducing a type. Resolve the target
//! once, in its declaring file and generic environment, when a use needs it.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;

use super::{Analyzer, consts::GenericEnv, has_attr};
use crate::c3::ast::{AliasDecl, AliasTarget, TypeExpr, TypeExprKind};
use crate::c3::span::Span;
use crate::c3::types::{ConstVal, TypeId};

pub(super) struct PendingAlias {
    module: String,
    unit: usize,
    decl: AliasDecl,
    env: Option<Box<GenericEnv>>,
    previous: Option<usize>,
}

pub(super) enum AliasState {
    Pending(Box<PendingAlias>),
    Resolving {
        module: String,
        name: String,
        unit: usize,
        at: Span,
        builtin: bool,
    },
    Done,
}

impl Analyzer {
    pub(super) fn register_type_alias(&mut self, module: String, unit: usize, decl: AliasDecl) {
        if let Some(dc) = &decl.doc_contracts
            && !dc.opt_returns.is_empty()
        {
            self.alias_opt_returns
                .insert((module.clone(), decl.name.clone()), dc.opt_returns.clone());
        }
        let id = self.type_aliases.len();
        if has_attr(&decl.attrs, "builtin") {
            self.modules
                .get_mut("__prelude__")
                .unwrap()
                .type_aliases
                .insert(decl.name.clone(), id);
        }
        *self
            .pending_alias_names
            .entry(decl.name.clone())
            .or_default() += 1;
        let previous = self
            .modules
            .get_mut(&module)
            .unwrap()
            .type_aliases
            .insert(decl.name.clone(), id);
        let env = self.generic_env_here();
        self.type_aliases
            .push(AliasState::Pending(Box::new(PendingAlias {
                module,
                unit,
                decl,
                env,
                previous,
            })));
    }

    fn unbind_pending_alias(&mut self, module: &str, name: &str, builtin: bool, id: usize) {
        if let Some(count) = self.pending_alias_names.get_mut(name) {
            *count -= 1;
            if *count == 0 {
                self.pending_alias_names.remove(name);
            }
        }
        let mut remove = |owner: &str| {
            let m = self.modules.get_mut(owner).unwrap();
            if m.type_aliases.get(name) == Some(&id) {
                m.type_aliases.remove(name);
            }
        };
        remove(module);
        if builtin {
            remove("__prelude__");
        }
    }

    pub(super) fn require_type_alias(&mut self, id: usize) {
        let pending = match core::mem::replace(&mut self.type_aliases[id], AliasState::Done) {
            AliasState::Done => return,
            AliasState::Resolving {
                module,
                name,
                unit,
                at,
                builtin,
            } => {
                self.err_in_unit(unit, at, format!("Recursive definition of '{name}'."));
                self.unbind_pending_alias(&module, &name, builtin, id);
                self.install_type_alias(&module, name, TypeId::INT, builtin);
                return;
            }
            AliasState::Pending(pending) => pending,
        };
        let PendingAlias {
            module,
            unit,
            decl,
            env,
            previous,
        } = *pending;
        let builtin = has_attr(&decl.attrs, "builtin");
        self.type_aliases[id] = AliasState::Resolving {
            module: module.clone(),
            name: decl.name.clone(),
            unit,
            at: decl.span,
            builtin,
        };
        let target = self.in_decl_context(&module, unit, env.as_deref(), |this| {
            if !this.attrs_enabled(&decl.attrs) {
                return None;
            }
            Some(this.alias_target(&decl))
        });
        if matches!(self.type_aliases[id], AliasState::Done) {
            return; // The recursive use has already diagnosed this alias.
        }
        self.type_aliases[id] = AliasState::Done;
        self.unbind_pending_alias(&module, &decl.name, builtin, id);
        if let Some(tid) = target {
            self.install_type_alias(&module, decl.name, tid, builtin);
        } else if let Some(prev) = previous {
            // Multiple @if declarations can share a name. A disabled
            // alternative must not hide the preceding active one.
            self.require_type_alias(prev);
        }
    }

    fn check_aliased_type(&mut self, ty: &TypeExpr) -> TypeId {
        if matches!(
            ty.kind,
            TypeExprKind::InferredArray(_) | TypeExprKind::InferredVector(_)
        ) {
            self.err(ty.span, "Inferred array/vector types cannot be aliased.");
        }
        self.resolve_type(ty)
    }

    fn alias_target(&mut self, decl: &AliasDecl) -> TypeId {
        let chosen = match &decl.target {
            AliasTarget::Type(te) => te,
            AliasTarget::CondType {
                cond,
                lazy,
                then_ty,
                else_ty,
            } => {
                let take_then = self.with_unevaluated_expr(|this| {
                    this.ct_condition(cond, "A type alias requires a constant condition.")
                });
                let Some(take_then) = take_then else {
                    return TypeId::INT;
                };
                let (selected, other) = if take_then {
                    (then_ty, else_ty)
                } else {
                    (else_ty, then_ty)
                };
                if !lazy {
                    self.check_aliased_type(other);
                }
                selected
            }
            AliasTarget::ConstType(expr) => {
                let refusal = "A type alias requires a type or a constant typeid.";
                let result = self.with_unevaluated_expr(|this| this.ct_value(expr, None, refusal));
                let Some((_, value)) = result else {
                    return TypeId::INT;
                };
                if let ConstVal::Typeid(raw) = value
                    && let Some(ty) = self.find_type_by_stable_id(raw)
                {
                    return ty;
                }
                self.err(decl.span, refusal);
                return TypeId::INT;
            }
            AliasTarget::Path { .. } | AliasTarget::Expr(_) | AliasTarget::Module(_) => {
                unreachable!("only type aliases are registered here")
            }
        };
        let ty = self.check_aliased_type(chosen);
        // Only a direct alias re-exports the same declaration for
        // ambiguity checks. A conditional expression defines a new one.
        if matches!(decl.target, AliasTarget::Type(_)) && has_attr(&decl.attrs, "weak") {
            self.record_weak_type_alias(&decl.name, chosen);
        }
        ty
    }
}
