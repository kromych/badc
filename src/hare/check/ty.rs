use alloc::format;
use alloc::vec::Vec;

use super::super::ast::{ArrayLen, FuncType, TypeExpr, TypeKind};
use super::super::error::HareResult;
use super::super::hir::SymKind;
use super::super::types::{
    ArrayKind, FuncParamInfo, FuncSig, SIZE_UNDEFINED, TyKind, TypeId, TypeStore,
};
use super::{Checker, ScopeItem, const_to_i128};

/// Sentinel array kind for contextual `[_]T` resolved against its initializer.
#[derive(Debug, Clone, Copy)]
pub(crate) enum BindingType {
    Concrete(TypeId),
    ContextualArray(TypeId),
}

impl Checker {
    pub(crate) fn resolve_type(&mut self, te: &TypeExpr) -> HareResult<TypeId> {
        match self.resolve_type_inner(te, false)? {
            BindingType::Concrete(id) => Ok(id),
            BindingType::ContextualArray(_) => {
                self.err(te.loc, "context-defined array type not allowed here")
            }
        }
    }

    pub(crate) fn resolve_type_binding_kind(&mut self, te: &TypeExpr) -> HareResult<BindingType> {
        self.resolve_type_inner(te, true)
    }

    pub(crate) fn resolve_type_binding(&mut self, te: &TypeExpr) -> HareResult<TypeId> {
        match self.resolve_type_inner(te, true)? {
            BindingType::Concrete(id) => Ok(id),
            BindingType::ContextualArray(elem) => {
                Ok(self.types.mk_array(elem, ArrayKind::Unbounded))
            }
        }
    }

    fn resolve_type_inner(
        &mut self,
        te: &TypeExpr,
        allow_contextual: bool,
    ) -> HareResult<BindingType> {
        let id = match &te.kind {
            TypeKind::Prim(p) => TypeStore::prim_id(*p),
            TypeKind::Alias(ident) => match self.lookup_ident(ident, te.loc)? {
                ScopeItem::Sym(sym_id) => match self.symbols[sym_id.0 as usize].kind {
                    SymKind::Type(tid) => tid,
                    _ => return self.err(te.loc, format!("'{}' is not a type", ident.unparse())),
                },
                _ => return self.err(te.loc, format!("'{}' is not a type", ident.unparse())),
            },
            TypeKind::Error(inner) => {
                let inner_id = self.resolve_type(inner)?;
                self.types.mk_error(inner_id)
            }
            TypeKind::Pointer { nullable, referent } => {
                self.in_indirect_depth += 1;
                let ref_id = self.resolve_indirect_type(referent);
                self.in_indirect_depth -= 1;
                self.types.mk_pointer(ref_id?, *nullable)
            }
            TypeKind::Slice(elem) => {
                self.in_indirect_depth += 1;
                let elem_id = self.resolve_indirect_type(elem);
                self.in_indirect_depth -= 1;
                self.types.mk_slice(elem_id?)
            }
            TypeKind::Array { len, elem } => {
                let elem_id = self.resolve_type(elem)?;
                if self.types.size_of(elem_id) == SIZE_UNDEFINED
                    && !(self.in_indirect_depth > 0 && self.types.is_unresolved_alias(elem_id))
                {
                    return self.err(te.loc, "array element type has undefined size");
                }
                match len {
                    ArrayLen::Unbounded => self.types.mk_array(elem_id, ArrayKind::Unbounded),
                    ArrayLen::Contextual => {
                        if !allow_contextual {
                            return self.err(te.loc, "context-defined array type not allowed here");
                        }
                        return Ok(BindingType::ContextualArray(elem_id));
                    }
                    ArrayLen::Bounded(len_expr) => {
                        let hexpr = self.check_expr(len_expr, Some(TypeId::SIZE))?;
                        let cv = self.eval_const(&hexpr)?;
                        let n = const_to_i128(&cv).ok_or_else(|| {
                            super::super::error::HareError::new(
                                super::super::error::ErrorKind::Check,
                                len_expr.loc,
                                "array length must be a constant integer",
                            )
                        })?;
                        if n < 0 {
                            return self.err(len_expr.loc, "array length must be non-negative");
                        }
                        self.types.mk_array(elem_id, ArrayKind::Bounded(n as u64))
                    }
                }
            }
            TypeKind::Struct { packed, fields } => {
                let mut resolved = Vec::with_capacity(fields.len());
                for (i, f) in fields.iter().enumerate() {
                    let fty = self.resolve_type(&f.ty)?;
                    if self.types.size_of(fty) == SIZE_UNDEFINED
                        && i + 1 != fields.len()
                        && !(self.in_indirect_depth > 0 && self.types.is_unresolved_alias(fty))
                    {
                        return self.err(f.loc, "non-final struct field has undefined size");
                    }
                    if f.name.is_none()
                        && !matches!(
                            self.types.get(self.types.dealias(fty)).kind,
                            TyKind::Struct { .. } | TyKind::Union { .. }
                        )
                    {
                        return self.err(f.loc, "embedded field must be a struct or union");
                    }
                    resolved.push((f.name.clone(), fty));
                }
                self.types.mk_struct(*packed, resolved)
            }
            TypeKind::Union { fields } => {
                let mut resolved = Vec::with_capacity(fields.len());
                for f in fields {
                    let fty = self.resolve_type(&f.ty)?;
                    resolved.push((f.name.clone(), fty));
                }
                self.types.mk_union(resolved)
            }
            TypeKind::Tuple(elems) => {
                let mut resolved = Vec::with_capacity(elems.len());
                for e in elems {
                    let ety = self.resolve_type(e)?;
                    if self.types.size_of(ety) == SIZE_UNDEFINED
                        && !(self.in_indirect_depth > 0 && self.types.is_unresolved_alias(ety))
                    {
                        return self.err(e.loc, "tuple element type has undefined size");
                    }
                    resolved.push(ety);
                }
                self.types.mk_tuple(resolved)
            }
            TypeKind::Tagged(members) => {
                let mut resolved = Vec::new();
                for m in members {
                    let mty = self.resolve_type(&m.ty)?;
                    if m.unwrap {
                        let d = self.types.dealias(mty);
                        if let TyKind::Tagged(sub) = self.types.get(d).kind.clone() {
                            resolved.extend(sub);
                        } else {
                            return self
                                .err(m.ty.loc, "cannot unwrap non-tagged type in tagged union");
                        }
                    } else {
                        if self.types.size_of(mty) == SIZE_UNDEFINED
                            && !(self.in_indirect_depth > 0 && self.types.is_unresolved_alias(mty))
                        {
                            return self.err(m.ty.loc, "tagged union member has undefined size");
                        }
                        resolved.push(mty);
                    }
                }
                let tid = self.types.mk_tagged(resolved);
                if !matches!(self.types.get(tid).kind, TyKind::Tagged(_)) {
                    return self.err(
                        te.loc,
                        "tagged union must contain at least two distinct types",
                    );
                }
                tid
            }
            TypeKind::Func(ft) => self.resolve_func_type(ft)?,
            TypeKind::Enum { .. } => {
                return self.err(te.loc, "enum only allowed in type declaration");
            }
        };
        Ok(BindingType::Concrete(id))
    }

    fn resolve_indirect_type(&mut self, te: &TypeExpr) -> HareResult<TypeId> {
        if let TypeKind::Alias(ident) = &te.kind
            && ident.is_single()
            && let Some(&pidx) = self.unit_decls.get(&ident.0[0])
            && self.pending[pidx].state == super::ResolveState::Unresolved
            && let super::super::ast::DeclKind::Type { ident: dident, ty } =
                &self.pending[pidx].decl.kind
            && !matches!(ty.kind, TypeKind::Enum { .. })
        {
            let exported = self.pending[pidx].decl.exported;
            let full = self.qualify_ident(dident);
            let (alias_id, _) = self.ensure_pre_alias(pidx, full, exported);
            return Ok(alias_id);
        }
        self.resolve_type(te)
    }

    pub(crate) fn resolve_func_type(&mut self, ft: &FuncType) -> HareResult<TypeId> {
        let mut params = Vec::with_capacity(ft.params.len());
        let mut saw_default = false;
        for (i, p) in ft.params.iter().enumerate() {
            let mut pty = self.resolve_type(&p.ty)?;
            let is_hare_var =
                ft.variadism == super::super::ast::Variadism::Hare && i + 1 == ft.params.len();
            if is_hare_var {
                pty = self.types.mk_slice(pty);
            }
            let default_val = if let Some(def_ast) = &p.default_val {
                saw_default = true;
                let mut hdef = self.check_expr(def_ast, Some(pty))?;
                self.coerce_in_place(&mut hdef, pty)?;
                Some(self.eval_const(&hdef)?)
            } else {
                if saw_default && !is_hare_var {
                    return self.err(
                        p.loc,
                        "parameter without default value cannot follow one with a default value",
                    );
                }
                None
            };
            params.push(FuncParamInfo {
                name: p.name.clone(),
                ty: pty,
                default_val,
            });
        }
        let result = self.resolve_type(&ft.result)?;
        Ok(self.types.mk_func(FuncSig {
            params,
            variadism: ft.variadism,
            result,
        }))
    }
}
