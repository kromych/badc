//! `@tag` attributes: the tags a declaration carries, the declaration a
//! query names, and what `has_tag` and `get_tag` yield. A tag's value is
//! the expression the attribute holds, resolved in the declaring module:
//! c3c's `get_tag` yields a copy of the analyzed expression, so the value
//! keeps its type. A later tag with the same key replaces an earlier one.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Analyzer, ScopeBinding};
use crate::c3::ast::{Attribute, Expr, ExprKind};
use crate::c3::hir::{FnId, TypedExpr, TypedExprKind};
use crate::c3::span::Span;
use crate::c3::types::{ConstVal, TypeId};

/// The `@tag` attributes of one declaration and the module declaring it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Tags {
    pub module: String,
    pub attrs: Vec<Attribute>,
}

impl Tags {
    pub(crate) fn is_empty(&self) -> bool {
        self.attrs.is_empty()
    }
}

/// The declaration a query names: its tags and, for a type, the type,
/// whose tag values may not query the type's own tags.
pub(crate) struct TagOwner {
    pub tags: Tags,
    pub ty: Option<TypeId>,
}

impl TagOwner {
    fn of(tags: Tags) -> Self {
        Self { tags, ty: None }
    }
}

/// What a query yields before a tag's value is resolved.
enum TagAnswer {
    Has(bool),
    Value(Expr),
    /// No tag has the key.
    Undefined(String),
    /// The key is not a constant string, or the tag lacks its value, which
    /// the declaration's check reports.
    Refused,
}

impl Analyzer {
    /// The expanded `@tag` attributes among `attrs`, declared in `module`.
    pub(crate) fn tags_in(&self, module: &str, attrs: &[Attribute]) -> Tags {
        let attrs = if attrs.is_empty() {
            Vec::new()
        } else {
            let expanded = self.expand_attrs(attrs);
            expanded.into_iter().filter(|a| a.name == "tag").collect()
        };
        Tags {
            module: String::from(module),
            attrs,
        }
    }

    /// [`Self::tags_in`] the current module.
    pub(crate) fn collect_tag_attrs(&self, attrs: &[Attribute]) -> Tags {
        self.tags_in(&self.cur_mod, attrs)
    }

    /// Each tag's key, resolved in the declaring module; `None` for a key
    /// that is not a constant string.
    fn tag_keys_of(&mut self, tags: &Tags) -> Vec<Option<String>> {
        let saved = core::mem::replace(&mut self.cur_mod, tags.module.clone());
        let keys = (tags.attrs.iter())
            .map(|a| a.args.first().and_then(|k| self.eval_const_str_name(k)))
            .collect();
        self.cur_mod = saved;
        keys
    }

    /// The distinct keys of `tags`, in the order first declared.
    pub(crate) fn tag_keys(&mut self, tags: &Tags) -> ConstVal {
        let mut keys: Vec<String> = Vec::new();
        for k in self.tag_keys_of(tags).into_iter().flatten() {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        ConstVal::List(
            keys.into_iter()
                .map(|k| ConstVal::String(k.into_bytes()))
                .collect(),
        )
    }

    fn answer_tag_query(&mut self, tags: &Tags, method: &str, key_expr: &Expr) -> TagAnswer {
        let Some(key) = self.eval_const_str_name(key_expr) else {
            return TagAnswer::Refused;
        };
        let keys = self.tag_keys_of(tags);
        let Some(i) = keys
            .iter()
            .rposition(|k| k.as_deref() == Some(key.as_str()))
        else {
            return match method {
                "has_tag" => TagAnswer::Has(false),
                _ => TagAnswer::Undefined(key),
            };
        };
        match (method, tags.attrs[i].args.get(1)) {
            ("has_tag", _) => TagAnswer::Has(true),
            (_, Some(v)) if tags.attrs[i].args.len() == 2 => TagAnswer::Value(v.clone()),
            _ => TagAnswer::Refused,
        }
    }

    /// The tags of type `tid`, or of the function a function type names.
    pub(crate) fn type_tag_owner(&mut self, tid: TypeId) -> TagOwner {
        if self.in_top_level_ct_expand {
            self.ct_expand_queried_types.insert(tid);
        }
        let tags = (self.type_tags.get(&tid).cloned())
            .or_else(|| self.fn_tags.get(self.fn_type_origin.get(&tid)?).cloned())
            .unwrap_or_default();
        TagOwner {
            tags,
            ty: Some(tid),
        }
    }

    pub(crate) fn fn_tag_owner(&self, fid: FnId) -> TagOwner {
        TagOwner::of(self.fn_tags.get(&fid).cloned().unwrap_or_default())
    }

    /// The tags of member `field_idx` of `owner_ty`: a function type's
    /// parameter, a direct member, or a flattened field.
    pub(crate) fn field_tag_owner(&self, owner_ty: TypeId, field_idx: u32) -> TagOwner {
        if let Some(&fid) = self.fn_type_origin.get(&owner_ty) {
            let tags = self.param_tags.get(&(fid, field_idx as usize)).cloned();
            return TagOwner::of(tags.unwrap_or_default());
        }
        let unw = self.types.unwrap_distinct(owner_ty);
        if (field_idx & 0x8000_0000) == 0
            && let Some(dm) =
                (self.struct_direct_members.get(&unw)).and_then(|v| v.get(field_idx as usize))
        {
            return TagOwner::of(dm.tags.clone());
        }
        let flat = (field_idx & 0x7FFF_FFFF) as usize;
        let tags = (self.field_tags.get(&(unw, flat)))
            .or_else(|| self.field_tags.get(&(owner_ty, flat)))
            .cloned();
        TagOwner::of(tags.unwrap_or_default())
    }

    /// The declaration `base` names in `base.get_tag(...)`.
    pub(crate) fn tag_owner_of_expr(&mut self, base: &Expr) -> Option<TagOwner> {
        self.tag_owner(base, false)
    }

    /// Only reflection queries a variable's declaration. An ordinary method
    /// call on a variable looks up methods of its type, including get_tag.
    fn tag_owner(&mut self, base: &Expr, reflected: bool) -> Option<TagOwner> {
        if let ExprKind::Call { callee, args, .. } = &base.kind
            && matches!(&callee.kind, ExprKind::Ident(c) if c == "$reflect")
            && args.len() == 1
        {
            return self.tag_owner(&args[0].value, true);
        }
        if let ExprKind::CtEval(inner) = &base.kind
            && let Some(s) = self.eval_const_str_name(inner)
        {
            let kind = if s.contains("::") {
                ExprKind::Path {
                    segments: s.split("::").map(String::from).collect(),
                    generic_args: Vec::new(),
                }
            } else {
                ExprKind::Ident(s)
            };
            return self.tag_owner(
                &Expr {
                    kind,
                    span: base.span,
                },
                reflected,
            );
        }
        let err_mark = self.errors.len();
        let maybe_member = self.eval_const_expr(base);
        self.errors.truncate(err_mark);
        if let Some(ConstVal::Member {
            owner_ty,
            field_idx,
        }) = maybe_member
        {
            return Some(self.field_tag_owner(owner_ty, field_idx));
        }
        if let Some(tid) = self.try_resolve_expr_as_type_id(base) {
            return Some(self.type_tag_owner(tid));
        }
        if let ExprKind::Ident(n) = &base.kind
            && n.starts_with('#')
            && let Some(binding) = (self.macro_expr_frames.last())
                .and_then(|f| f.get(n))
                .and_then(|o| o.as_ref())
                .cloned()
        {
            return self.with_macro_binding_context(&binding, |this| {
                this.tag_owner(&binding.expr, reflected)
            });
        }
        match &base.kind {
            ExprKind::Ident(n) => {
                if let Some((ScopeBinding::Local(lid), _)) = self.lookup_scope(n) {
                    return reflected.then(|| {
                        TagOwner::of(self.local_tags.get(&lid).cloned().unwrap_or_default())
                    });
                }
                if let Some(gid) = self.lookup_global_in_scope(n) {
                    return reflected.then(|| {
                        TagOwner::of(self.global_tags.get(&gid).cloned().unwrap_or_default())
                    });
                }
                if let Some(fid) = self.lookup_fn_in_scope(n) {
                    return Some(self.fn_tag_owner(fid));
                }
                self.macro_tag_owner(base)
            }
            ExprKind::Path { segments, .. } if segments.len() >= 2 => {
                let prefix = segments[..segments.len() - 1].join("::");
                let leaf = segments.last()?;
                if let Some((_, gid)) = self.lookup_global_qualified_with_mod(&prefix, leaf) {
                    return reflected.then(|| {
                        TagOwner::of(self.global_tags.get(&gid).cloned().unwrap_or_default())
                    });
                }
                if let Some((_, fid)) = self.lookup_fn_qualified_with_mod(&prefix, leaf) {
                    return Some(self.fn_tag_owner(fid));
                }
                self.macro_tag_owner(base)
            }
            ExprKind::Lambda { attrs, .. } => Some(TagOwner::of(self.collect_tag_attrs(attrs))),
            _ => None,
        }
    }

    fn macro_tag_owner(&mut self, base: &Expr) -> Option<TagOwner> {
        let (mmod, mdecl) = self.resolve_macro_callee(base, base.span)?;
        Some(TagOwner::of(self.tags_in(&mmod, &mdecl.attrs)))
    }

    /// Runs `f` unless the owner is a type whose tag query is already in
    /// progress: a tag value querying its own type's tags has no value.
    fn guard_tag_query<R>(
        &mut self,
        owner: &TagOwner,
        span: Span,
        f: impl FnOnce(&mut Self) -> R,
    ) -> Option<R> {
        let Some(tid) = owner.ty else {
            return Some(f(self));
        };
        if !self.tag_queries.insert(tid) {
            let name = self.types.type_name(tid);
            self.err(span, format!("Recursive definition of '{name}'."));
            return None;
        }
        let res = f(self);
        self.tag_queries.remove(&tid);
        Some(res)
    }

    /// A query's result in a compile-time evaluation.
    pub(crate) fn tag_query_const(
        &mut self,
        owner: &TagOwner,
        method: &str,
        key_expr: &Expr,
    ) -> Option<ConstVal> {
        match self.answer_tag_query(&owner.tags, method, key_expr) {
            TagAnswer::Has(b) => Some(ConstVal::Bool(b)),
            TagAnswer::Value(v) => self
                .guard_tag_query(owner, key_expr.span, |this| {
                    let module = owner.tags.module.clone();
                    let saved = core::mem::replace(&mut this.cur_mod, module.clone());
                    let cv = this.eval_const_expr(&v);
                    this.cur_mod = saved;
                    // The value's type, for the evaluator's typed reading of a call.
                    let (ty, _) = this.with_speculative_probe(|this| {
                        this.with_caller_context(module, 0, 0, 0, |this| {
                            this.check_expr(&v, None).ty
                        })
                    });
                    this.last_ct_ret_ty = Some(ty);
                    cv
                })
                .flatten(),
            TagAnswer::Undefined(_) | TagAnswer::Refused => None,
        }
    }

    /// A query in a checked expression: `has_tag` is a constant, and
    /// `get_tag` the tag's value expression checked in the declaring module.
    pub(crate) fn check_tag_query(
        &mut self,
        owner: &TagOwner,
        method: &str,
        key_expr: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let refused = |ty| TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty,
            span,
        };
        match self.answer_tag_query(&owner.tags, method, key_expr) {
            TagAnswer::Has(b) => TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Bool(b)),
                ty: TypeId::BOOL,
                span,
            },
            TagAnswer::Value(v) => {
                let module = owner.tags.module.clone();
                self.guard_tag_query(owner, key_expr.span, |this| {
                    this.with_caller_context(module, 0, 0, 0, |this| this.check_expr(&v, None))
                })
                .unwrap_or_else(|| refused(expected.unwrap_or(TypeId::INT)))
            }
            TagAnswer::Undefined(key) => {
                self.err(
                    span,
                    format!("The tag '{key}' is not defined, always check with '.has_tag(...)'."),
                );
                refused(expected.unwrap_or(TypeId::INT))
            }
            TagAnswer::Refused => {
                if self.eval_const_str_name(key_expr).is_none() {
                    self.err(key_expr.span, "The tag name should be a string constant.");
                }
                refused(expected.unwrap_or(TypeId::INT))
            }
        }
    }
}
