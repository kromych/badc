//! Type aliases bind a name without introducing a type. Resolve the target
//! once, in its declaring file and generic environment, when a use needs it.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;

use super::{Analyzer, const_is_truthy, consts::GenericEnv, has_attr};
use crate::c3::ast::{AliasDecl, AliasTarget};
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
            let target = this.alias_target(&decl);
            this.record_weak_type_alias_early(&module, &decl);
            Some(target)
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

    fn alias_target(&mut self, decl: &AliasDecl) -> TypeId {
        let mark = self.errors.len();
        match &decl.target {
            AliasTarget::Type(te) => self.resolve_type(te),
            AliasTarget::CondType {
                cond,
                then_ty,
                else_ty,
            } => {
                if let Some(value) = self.eval_const_expr(cond) {
                    return self.resolve_type(if const_is_truthy(&value) {
                        then_ty
                    } else {
                        else_ty
                    });
                }
                if self.errors.len() == mark {
                    let msg = match Self::expr_display_name(cond) {
                        Some(name) => {
                            format!("'{name}' is not a constant condition for a type alias.")
                        }
                        None => String::from("A type alias requires a constant condition."),
                    };
                    self.err(cond.span, msg);
                }
                TypeId::INT
            }
            AliasTarget::ConstType(expr) => {
                if let Some(ConstVal::Typeid(raw)) = self.eval_const_expr(expr)
                    && let Some(ty) = self.find_type_by_stable_id(raw)
                {
                    return ty;
                }
                if self.errors.len() == mark {
                    self.err(
                        decl.span,
                        "A type alias requires a type or a constant typeid.",
                    );
                }
                TypeId::INT
            }
            AliasTarget::Path { .. } | AliasTarget::Expr(_) | AliasTarget::Module(_) => {
                unreachable!("only type aliases are registered here")
            }
        }
    }
}
