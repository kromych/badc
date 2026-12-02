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
                if matches!(self.types.dealias(inner_id), TypeId::DONE | TypeId::NEVER) {
                    return self.err(te.loc, "done or never cannot be an error type");
                }
                self.types.mk_error(inner_id)
            }
            TypeKind::Pointer { nullable, referent } => {
                self.in_indirect_depth += 1;
                let ref_id = self.resolve_indirect_type(referent);
                self.in_indirect_depth -= 1;
                let ref_id = ref_id?;
                if self.types.dealias(ref_id) == TypeId::NEVER {
                    return self.err(te.loc, "cannot have pointer to never");
                }
                if self.types.size_of(ref_id) == 0 && !self.types.is_unresolved_alias(ref_id) {
                    return self.err(te.loc, "cannot have pointer to zero-sized type");
                }
                self.types.mk_pointer(ref_id, *nullable)
            }
            TypeKind::Slice(elem) => {
                self.in_indirect_depth += 1;
                let elem_id = self.resolve_indirect_type(elem);
                self.in_indirect_depth -= 1;
                let elem_id = elem_id?;
                if self.types.dealias(elem_id) == TypeId::NEVER {
                    return self.err(te.loc, "never is not a valid slice member");
                }
                if self.types.size_of(elem_id) == 0 && !self.types.is_unresolved_alias(elem_id) {
                    return self.err(te.loc, "zero-sized type is not a valid slice member");
                }
                self.types.mk_slice(elem_id)
            }
            TypeKind::Array { len, elem } => {
                let elem_id = self.resolve_type(elem)?;
                if self.types.dealias(elem_id) == TypeId::NEVER {
                    return self.err(te.loc, "never is not a valid array member");
                }
                if self.types.size_of(elem_id) == 0 && !self.types.is_unresolved_alias(elem_id) {
                    return self.err(te.loc, "zero-sized type is not a valid array member");
                }
                if self.types.size_of(elem_id) == SIZE_UNDEFINED
                    && !(self.in_indirect_depth > 0 && self.types.is_unresolved_alias(elem_id))
                {
                    return self.err(te.loc, "array element type has undefined size");
                }
                let arr_id = match len {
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
                };
                if self.types.layout_overflows(arr_id) {
                    return self.err(te.loc, "type is too big");
                }
                arr_id
            }
            TypeKind::Struct { packed, fields } => {
                let mut resolved = Vec::with_capacity(fields.len());
                let mut seen_names = alloc::collections::BTreeSet::new();
                for (i, f) in fields.iter().enumerate() {
                    let fty = self.resolve_type(&f.ty)?;
                    let unresolved_ind =
                        self.in_indirect_depth > 0 && self.types.is_unresolved_alias(fty);
                    if self.types.has_undefined_align(fty) && !unresolved_ind {
                        return self.err(f.loc, "struct field has undefined alignment");
                    }
                    if self.types.size_of(fty) == SIZE_UNDEFINED
                        && i + 1 != fields.len()
                        && !unresolved_ind
                    {
                        return self.err(f.loc, "non-final struct field has undefined size");
                    }
                    if let Some(ref name) = f.name {
                        if name != "_" && !seen_names.insert(name.clone()) {
                            return self.err(f.loc, format!("duplicate struct member '{name}'"));
                        }
                    } else {
                        if !matches!(
                            self.types.get(self.types.dealias(fty)).kind,
                            TyKind::Struct { .. } | TyKind::Union { .. }
                        ) {
                            return self.err(f.loc, "embedded field must be a struct or union");
                        }
                        let mut emb_names = Vec::new();
                        collect_struct_field_names(&self.types, fty, &mut emb_names);
                        for en in emb_names {
                            if !seen_names.insert(en.clone()) {
                                return self.err(f.loc, format!("duplicate struct member '{en}'"));
                            }
                        }
                    }
                    resolved.push((f.name.clone(), fty));
                }
                let st_id = self.types.mk_struct(*packed, resolved);
                if self.types.layout_overflows(st_id) {
                    return self.err(te.loc, "type is too big");
                }
                st_id
            }
            TypeKind::Union { fields } => {
                let mut resolved = Vec::with_capacity(fields.len());
                let mut seen_names = alloc::collections::BTreeSet::new();
                for f in fields {
                    let fty = self.resolve_type(&f.ty)?;
                    let unresolved_ind =
                        self.in_indirect_depth > 0 && self.types.is_unresolved_alias(fty);
                    if self.types.has_undefined_align(fty) && !unresolved_ind {
                        return self.err(f.loc, "union field has undefined alignment");
                    }
                    if let Some(ref name) = f.name {
                        if name != "_" && !seen_names.insert(name.clone()) {
                            return self.err(f.loc, format!("duplicate union member '{name}'"));
                        }
                    } else {
                        if !matches!(
                            self.types.get(self.types.dealias(fty)).kind,
                            TyKind::Struct { .. } | TyKind::Union { .. }
                        ) {
                            return self.err(f.loc, "embedded field must be a struct or union");
                        }
                        let mut emb_names = Vec::new();
                        collect_struct_field_names(&self.types, fty, &mut emb_names);
                        for en in emb_names {
                            if !seen_names.insert(en.clone()) {
                                return self.err(f.loc, format!("duplicate union member '{en}'"));
                            }
                        }
                    }
                    resolved.push((f.name.clone(), fty));
                }
                let un_id = self.types.mk_union(resolved);
                if self.types.layout_overflows(un_id) {
                    return self.err(te.loc, "type is too big");
                }
                un_id
            }
            TypeKind::Tuple(elems) => {
                let mut resolved = Vec::with_capacity(elems.len());
                for e in elems {
                    let ety = self.resolve_type(e)?;
                    if self.types.dealias(ety) == TypeId::NEVER {
                        return self.err(e.loc, "never is not a valid tuple member");
                    }
                    if self.types.size_of(ety) == SIZE_UNDEFINED
                        && !(self.in_indirect_depth > 0 && self.types.is_unresolved_alias(ety))
                    {
                        return self.err(e.loc, "tuple element type has undefined size");
                    }
                    resolved.push(ety);
                }
                let tup_id = self.types.mk_tuple(resolved);
                if self.types.layout_overflows(tup_id) {
                    return self.err(te.loc, "type is too big");
                }
                tup_id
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
                        if self.types.dealias(mty) == TypeId::NEVER {
                            return self.err(m.ty.loc, "never is not a valid tagged union member");
                        }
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
                if self.types.layout_overflows(tid) {
                    return self.err(te.loc, "type is too big");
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
            let unresolved_ind = self.in_indirect_depth > 0 && self.types.is_unresolved_alias(pty);
            if self.types.dealias(pty) == TypeId::NEVER
                || (self.types.size_of(pty) == SIZE_UNDEFINED && !unresolved_ind)
            {
                return self.err(p.loc, "function parameter types must have defined size");
            }
            let is_hare_var =
                ft.variadism == super::super::ast::Variadism::Hare && i + 1 == ft.params.len();
            if is_hare_var {
                if self.types.size_of(pty) == 0 && !unresolved_ind {
                    return self.err(p.loc, "zero-sized type is not a valid variadic parameter");
                }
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
        if self.types.size_of(result) == SIZE_UNDEFINED
            && !(self.in_indirect_depth > 0 && self.types.is_unresolved_alias(result))
        {
            return self.err(ft.result.loc, "function return type must have defined size");
        }
        Ok(self.types.mk_func(FuncSig {
            params,
            variadism: ft.variadism,
            result,
        }))
    }
}

pub(crate) fn collect_struct_field_names(
    types: &TypeStore,
    ty: TypeId,
    out: &mut Vec<alloc::string::String>,
) {
    let d = types.dealias(ty);
    match &types.get(d).kind {
        TyKind::Struct { fields, .. } | TyKind::Union { fields } => {
            for f in fields {
                if let Some(ref name) = f.name {
                    if name != "_" {
                        out.push(name.clone());
                    }
                } else {
                    collect_struct_field_names(types, f.ty, out);
                }
            }
        }
        _ => {}
    }
}
