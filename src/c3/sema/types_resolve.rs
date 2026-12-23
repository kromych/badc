//! Type resolution, struct/enum/bitstruct layout, and coercion rules for C3.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::stmt::InitRule;
use super::{Analyzer, LayoutDeclKind, has_attr};
use crate::c3::ast::{
    BitstructDecl, EnumDecl, PrimType, StructDecl, StructMember, TypeExpr, TypeExprKind,
};
use crate::c3::hir::{C3Builtin, TypedExpr, TypedExprKind, TypedStmt, TypedStmtKind};
use crate::c3::span::Span;
use crate::c3::types::{
    BitFieldInfo, BitstructLayout, ConstVal, EnumLayout, EnumVariantLayout, FieldLayout,
    StructLayout, TypeId, TypeKind, align_up,
};

impl Analyzer {
    pub(crate) fn resolve_type(&mut self, te: &TypeExpr) -> TypeId {
        match &te.kind {
            TypeExprKind::Prim(p) => match p {
                PrimType::Void => TypeId::VOID,
                PrimType::Bool => TypeId::BOOL,
                PrimType::Char => TypeId::CHAR,
                PrimType::Ichar => TypeId::ICHAR,
                PrimType::Short => TypeId::SHORT,
                PrimType::Ushort => TypeId::USHORT,
                PrimType::Int => TypeId::INT,
                PrimType::Uint => TypeId::UINT,
                PrimType::Long => TypeId::LONG,
                PrimType::Ulong => TypeId::ULONG,
                PrimType::Int128 => TypeId::INT128,
                PrimType::Uint128 => TypeId::UINT128,
                PrimType::Isz => TypeId::ISZ,
                PrimType::Usz => TypeId::USZ,
                PrimType::Iptr => TypeId::IPTR,
                PrimType::Uptr => TypeId::UPTR,
                PrimType::Float16 => TypeId::FLOAT16,
                PrimType::BFloat => TypeId::BFLOAT,
                PrimType::Float => TypeId::FLOAT,
                PrimType::Double => TypeId::DOUBLE,
                PrimType::Any => TypeId::ANY,
                PrimType::Fault => TypeId::FAULT,
                PrimType::Typeid => TypeId::TYPEID,
            },
            TypeExprKind::Ptr(inner) => {
                let e = self.resolve_type(inner);
                if e == TypeId::CT_UNTYPED_LIST {
                    self.fatal_err(
                        te.span,
                        "It's not possible to create a pointer to an untyped list.",
                    );
                } else if e.is_ct_only() {
                    self.fatal_err(
                        te.span,
                        format!(
                            "It's not possible to create a pointer to '{}'.",
                            self.types.type_name(e)
                        ),
                    );
                }
                self.types.make_ptr(e)
            }
            TypeExprKind::Slice(inner) => {
                let e = self.resolve_type(inner);
                if self.has_unresolved_typedef(e) {
                    if !self.in_defined_probe {
                        self.pending_array_elem_checks
                            .push((self.cur_unit_idx, e, te.span, None));
                    }
                } else if !self.is_valid_array_or_slice_elem(e) {
                    self.fatal_err(
                        te.span,
                        format!(
                            "You cannot form a slice with elements of type '{}'.",
                            self.types.type_name(e)
                        ),
                    );
                }
                self.types.make_slice(e)
            }
            TypeExprKind::Array(inner, len_expr) => {
                let e = self.resolve_type(inner);
                let unresolved = self.has_unresolved_typedef(e);
                if !unresolved && !self.is_valid_array_or_slice_elem(e) {
                    self.fatal_err(
                        te.span,
                        format!(
                            "You cannot form an array with elements of type '{}'.",
                            self.types.type_name(e)
                        ),
                    );
                }
                // A field may be a pointer to an array of the enclosing
                // type. Check the byte limit once its layout is available.
                let defer_size = !self.layouts_in_progress.is_empty() && !self.in_defined_probe;
                let len_err_before = self.errors.len();
                let len = match self.eval_const_int(len_expr) {
                    None => {
                        if self.in_defined_probe {
                            // Unknown identifier inside a type's array length (`$defined(int[y])`)
                            // is a hard error even inside `$defined(...)`.
                            self.check_unknown_ident_in_type_len(len_expr);
                        }
                        if self.errors.len() == len_err_before {
                            self.err(len_expr.span, "array length must be a constant integer");
                        }
                        1
                    }
                    Some(n) if n < 0 => {
                        self.err(len_expr.span, "An array may not have a negative length.");
                        1
                    }
                    Some(0) => {
                        self.err(len_expr.span, "An array may not have zero length.");
                        1
                    }
                    Some(n) if n as u128 > super::validate_types::MAX_TYPE_BYTE_SIZE => {
                        self.err(te.span, "Type size exceeds maximum allowed size.");
                        1
                    }
                    Some(n) if defer_size => n as u64,
                    Some(_) if !self.require_layout(e) => 1,
                    Some(n) => {
                        let esz = u128::from(self.types.size_of(e).max(1));
                        if (n as u128).saturating_mul(esz)
                            > super::validate_types::MAX_TYPE_BYTE_SIZE
                        {
                            self.err(te.span, "Type size exceeds maximum allowed size.");
                            1
                        } else {
                            n as u64
                        }
                    }
                };
                if !self.in_defined_probe
                    && (defer_size
                        || unresolved
                        || !self
                            .unit_external_only
                            .get(self.cur_unit_idx)
                            .copied()
                            .unwrap_or(false))
                {
                    self.pending_array_elem_checks.push((
                        self.cur_unit_idx,
                        e,
                        te.span,
                        defer_size.then_some(len),
                    ));
                }
                self.types.make_array(e, len)
            }
            TypeExprKind::InferredArray(inner) => {
                let e = self.resolve_type(inner);
                if self.has_unresolved_typedef(e) {
                    if !self.in_defined_probe {
                        self.pending_array_elem_checks
                            .push((self.cur_unit_idx, e, te.span, None));
                    }
                } else if !self.is_valid_array_or_slice_elem(e) {
                    self.fatal_err(
                        te.span,
                        format!(
                            "You cannot form an array with elements of type '{}'.",
                            self.types.type_name(e)
                        ),
                    );
                }
                self.types.make_array(e, 0)
            }
            TypeExprKind::Vector(inner, len_expr) => {
                let e = self.resolve_type(inner);
                if self.has_unresolved_typedef(e) {
                    if !self.pass4_complete {
                        self.err(te.span, "unresolved typedef in vector type");
                    }
                    if !self.in_defined_probe {
                        self.pending_vector_elem_checks
                            .push((self.cur_unit_idx, e, te.span));
                    }
                } else if !self.is_valid_vector_elem(e) {
                    self.fatal_err(
                        te.span,
                        format!(
                            "'{}' is not of a vectorizable type.",
                            self.types.type_name(e)
                        ),
                    );
                }
                let len = match self.eval_const_int(len_expr) {
                    None => {
                        self.err(len_expr.span, "vector width must be a constant integer");
                        1
                    }
                    Some(n) if n < 0 => {
                        self.err(len_expr.span, "A vector may not have a negative width.");
                        1
                    }
                    Some(0) => {
                        self.err(len_expr.span, "A vector may not have a zero width.");
                        1
                    }
                    Some(_) if !self.require_layout(e) => 1,
                    Some(n) => {
                        let bits = (n as u128)
                            .saturating_mul(u128::from(self.types.size_of(e).max(1)))
                            .saturating_mul(8);
                        if bits > 4096 || n > 4096 {
                            self.err(te.span, "Vectors with bitsize over 4096 are not supported.");
                            1
                        } else {
                            n as u64
                        }
                    }
                };
                self.types.make_vector(e, len)
            }
            TypeExprKind::InferredVector(inner) => {
                let e = self.resolve_type(inner);
                if self.has_unresolved_typedef(e) {
                    if !self.pass4_complete {
                        self.err(te.span, "unresolved typedef in vector type");
                    }
                    if !self.in_defined_probe {
                        self.pending_vector_elem_checks
                            .push((self.cur_unit_idx, e, te.span));
                    }
                } else if !self.is_valid_vector_elem(e) {
                    self.fatal_err(
                        te.span,
                        format!(
                            "'{}' is not of a vectorizable type.",
                            self.types.type_name(e)
                        ),
                    );
                }
                self.types.make_vector(e, 0)
            }
            TypeExprKind::Optional(inner) => {
                let e = self.resolve_type(inner);
                self.types.make_optional(e)
            }
            TypeExprKind::FnPtr {
                ret,
                params,
                param_names,
                param_defaults,
                variadic,
            } => {
                let r = self.resolve_type(ret);
                let ps: Vec<TypeId> = params.iter().map(|p| self.resolve_type(p)).collect();
                if param_names.iter().any(Option::is_some)
                    || param_defaults.iter().any(Option::is_some)
                {
                    let tid = self.types.make_unique_fn_ptr(r, ps, *variadic);
                    let pnames: Vec<String> = param_names
                        .iter()
                        .enumerate()
                        .map(|(i, n)| n.clone().unwrap_or_else(|| format!("__anon_{i}")))
                        .collect();
                    self.fn_type_param_names.insert(tid, pnames);
                    self.fn_type_call_meta.insert(
                        tid,
                        (
                            self.cur_mod.clone(),
                            param_names.clone(),
                            param_defaults.clone(),
                        ),
                    );
                    tid
                } else {
                    self.types.make_fn_ptr(r, ps, *variadic)
                }
            }
            TypeExprKind::Typeof(e) => self.resolve_typeof_preserving_fn(e),
            TypeExprKind::CtTypefrom(e) => {
                match self.eval_const_expr(e) {
                    Some(ConstVal::Typeid(raw_id)) => {
                        if let Some(tid) = self.find_type_by_stable_id(raw_id) {
                            return tid;
                        }
                        self.err(te.span, "$Typefrom: unknown typeid");
                        return TypeId::INT;
                    }
                    Some(ConstVal::String(bytes)) => {
                        if let Ok(name) = core::str::from_utf8(&bytes) {
                            return self.resolve_type_by_name(name.trim(), te.span);
                        }
                    }
                    _ => {}
                }
                self.err(
                    te.span,
                    "$Typefrom requires a compile-time typeid or type name",
                );
                TypeId::INT
            }
            TypeExprKind::Named { path, generic_args } => {
                self.resolve_named_type(path, generic_args, te.span)
            }
            TypeExprKind::TypeAssoc { ty, prop } => {
                let tid = self.resolve_type(ty);
                let base = self.types.unwrap_distinct(tid);
                match prop.as_str() {
                    "inner" => match self.types.get(tid).kind {
                        TypeKind::Ptr(e)
                        | TypeKind::Slice(e)
                        | TypeKind::Array { elem: e, .. }
                        | TypeKind::Vector { elem: e, .. }
                        | TypeKind::Optional(e) => e,
                        TypeKind::Distinct { inner, .. } => inner,
                        TypeKind::Enum(ref el) => el.backing,
                        TypeKind::Bitstruct(ref bl) => bl.backing,
                        _ => base,
                    },
                    "returns" => match self.types.get(base).kind {
                        TypeKind::FnPtr { ret, .. } => ret,
                        _ => TypeId::VOID,
                    },
                    "base" => self.types.underlying_repr(tid),
                    _ => tid,
                }
            }
            TypeExprKind::Simd(inner) => {
                let base = self.resolve_type(inner);
                if let Some((elem, len)) = self.types.vector_info(base) {
                    self.types.make_simd_vector(elem, len)
                } else {
                    base
                }
            }
        }
    }

    fn resolve_type_by_name(&mut self, name: &str, span: Span) -> TypeId {
        match name {
            "void" => TypeId::VOID,
            "bool" => TypeId::BOOL,
            "char" => TypeId::CHAR,
            "ichar" => TypeId::ICHAR,
            "short" => TypeId::SHORT,
            "ushort" => TypeId::USHORT,
            "int" => TypeId::INT,
            "uint" => TypeId::UINT,
            "long" => TypeId::LONG,
            "ulong" => TypeId::ULONG,
            "int128" => TypeId::INT128,
            "uint128" => TypeId::UINT128,
            "isz" => TypeId::ISZ,
            "usz" => TypeId::USZ,
            "iptr" => TypeId::IPTR,
            "uptr" => TypeId::UPTR,
            "float" => TypeId::FLOAT,
            "double" => TypeId::DOUBLE,
            "any" => TypeId::ANY,
            "fault" => TypeId::FAULT,
            "typeid" => TypeId::TYPEID,
            _ => {
                if let Some(rest) = name.strip_prefix('$')
                    && let Some(&tid) = self
                        .ct_type_env
                        .get(name)
                        .or_else(|| self.ct_type_env.get(rest))
                {
                    return tid;
                }
                let path: Vec<String> = name.split("::").map(String::from).collect();
                self.resolve_named_type(&path, &[], span)
            }
        }
    }

    pub(crate) fn find_type_by_stable_id(&self, raw_id: u64) -> Option<TypeId> {
        for idx in 0..self.types.len() {
            let tid = TypeId(idx as u32);
            if self.types.stable_typeid(tid) == raw_id {
                return Some(tid);
            }
        }
        None
    }

    fn resolve_named_type(
        &mut self,
        path: &[String],
        generic_args: &[crate::c3::ast::GenericArg],
        span: Span,
    ) -> TypeId {
        if path.len() == 1 {
            let name = &path[0];
            if name == "untypedlist" {
                return TypeId::CT_UNTYPED_LIST;
            }
            if self.ct_uninit_types.contains(name) {
                self.err(span, format!("You need to assign a type to '{name}'."));
                return TypeId::INT;
            }
            if let Some(rest) = name.strip_prefix('$')
                && let Some(&tid) = self
                    .ct_type_env
                    .get(name)
                    .or_else(|| self.ct_type_env.get(rest))
            {
                return tid;
            }
            if let Some(&tid) = self.generic_type_env.get(name) {
                return tid;
            }
            if !generic_args.is_empty()
                && let Some(tid) = self.resolve_generic_type(name, generic_args, span)
            {
                return tid;
            }
            if let Some((owner, tid)) = self.check_ambiguous_unqualified_type(name, span) {
                self.check_visibility(&owner, name, span);
                return tid;
            }
            if generic_args.is_empty()
                && let Some((owner_mod, _)) = self.generic_inst_origin.get(&self.cur_mod).cloned()
                && let Some(tid) = self
                    .modules
                    .get(&owner_mod)
                    .and_then(|m| m.types.get(name))
                    .copied()
            {
                return tid;
            }
            // Sibling item-level generic inside an item-level generic instantiation
            // (e.g. `NonNull` referenced inside `Nullable.to_nonnull` sharing `<Type>`).
            if generic_args.is_empty()
                && let Some((owner_mod, _)) = self.generic_inst_origin.get(&self.cur_mod).cloned()
                && self
                    .generic_items
                    .contains_key(&(owner_mod.clone(), name.clone()))
            {
                let mut inferred = self.generic_type_env.clone();
                if let Some(m) = self.modules.get(&self.cur_mod) {
                    for (k, &v) in &m.types {
                        inferred.entry(k.clone()).or_insert(v);
                    }
                }
                if let Some(inst) =
                    self.instantiate_generic_item_with_types(&owner_mod, name, &inferred, span)
                    && let Some(tid) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.types.get(name))
                        .copied()
                {
                    return tid;
                }
            }
        } else {
            let mod_prefix = path[..path.len() - 1].join("::");
            let tname = path.last().unwrap();
            if !generic_args.is_empty() {
                if let Some((owner_mod, item_name)) =
                    self.find_generic_item_qualified(&mod_prefix, tname)
                    && let Some(inst) =
                        self.instantiate_generic_item(&owner_mod, &item_name, generic_args, span)
                    && let Some(tid) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.types.get(&item_name))
                        .copied()
                {
                    return tid;
                }
                if let Some(tmpl_mod) = self.find_generic_template(&mod_prefix)
                    && let Some(inst) = self.instantiate_generic_module_for_symbol(
                        &tmpl_mod,
                        Some(tname),
                        generic_args,
                        span,
                    )
                    && let Some(tid) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.types.get(tname))
                        .copied()
                {
                    return tid;
                }
            }
            if let Some((owner, tid)) = self.lookup_type_qualified_with_mod(&mod_prefix, tname) {
                self.check_visibility(&owner, tname, span);
                return tid;
            }
        }
        self.err(span, format!("unknown type `{}`", path.join("::")));
        TypeId::INT
    }

    pub(crate) fn find_generic_item_in_scope(&self, item_name: &str) -> Option<(String, String)> {
        if !self.generic_items.is_empty() {
            for amod in self.allowed_unqualified_symbol_modules() {
                if amod == "__prelude__" {
                    continue;
                }
                if let Some(tmpl) = self
                    .generic_items
                    .get(&(amod.clone(), String::from(item_name)))
                    && self.check_generic_item_accessible(&amod, tmpl)
                {
                    return Some((amod, String::from(item_name)));
                }
            }
        }
        if let Some(owner) = self.builtin_generic_items.get(item_name) {
            return Some((owner.clone(), String::from(item_name)));
        }
        if !self.generic_items.is_empty()
            && let Some(m) = self.modules.get(&self.cur_mod)
        {
            for ((gmod, iname), tmpl) in &self.generic_items {
                if iname != item_name || !m.imports.iter().any(|imp| imp == gmod) {
                    continue;
                }
                let is_type_decl = matches!(
                    tmpl.decl,
                    crate::c3::ast::TopDecl::Struct(_)
                        | crate::c3::ast::TopDecl::Enum(_)
                        | crate::c3::ast::TopDecl::Bitstruct(_)
                        | crate::c3::ast::TopDecl::Typedef(_)
                        | crate::c3::ast::TopDecl::Interface(_)
                        | crate::c3::ast::TopDecl::Alias(_)
                );
                if is_type_decl
                    && self.is_module_visible_from_current_unit(gmod, false)
                    && self.check_generic_item_accessible(gmod, tmpl)
                {
                    return Some((gmod.clone(), String::from(item_name)));
                }
            }
        }
        None
    }

    pub(crate) fn find_generic_item_qualified(
        &self,
        raw_prefix: &str,
        item_name: &str,
    ) -> Option<(String, String)> {
        if self.generic_items.is_empty() {
            return None;
        }
        let aliased = self.resolve_module_alias_prefix(raw_prefix);
        let prefix = aliased.as_deref().unwrap_or(raw_prefix);
        if let Some(tmpl) = self
            .generic_items
            .get(&(String::from(prefix), String::from(item_name)))
            && self.is_module_visible_from_current_unit(prefix, false)
            && self.check_generic_item_accessible(prefix, tmpl)
        {
            return Some((String::from(prefix), String::from(item_name)));
        }
        let suffix = format!("::{prefix}");
        for ((mname, iname), tmpl) in &self.generic_items {
            if iname == item_name
                && mname.ends_with(&suffix)
                && self.is_module_visible_from_current_unit(mname, false)
                && self.check_generic_item_accessible(mname, tmpl)
            {
                return Some((mname.clone(), iname.clone()));
            }
        }
        None
    }

    fn resolve_generic_type(
        &mut self,
        tname: &str,
        generic_args: &[crate::c3::ast::GenericArg],
        span: Span,
    ) -> Option<TypeId> {
        // First check item-level generic declarations (`struct Atomic <Type>`, `typedef PriorityQueue <Type>`).
        if let Some((owner_mod, item_name)) = self.find_generic_item_in_scope(tname)
            && let Some(inst) =
                self.instantiate_generic_item(&owner_mod, &item_name, generic_args, span)
            && let Some(tid) = self
                .modules
                .get(&inst)
                .and_then(|m| m.types.get(&item_name))
                .copied()
        {
            return Some(tid);
        }
        let imports = self
            .modules
            .get(&self.cur_mod)
            .map(|m| m.imports.clone())
            .unwrap_or_default();
        let candidates: Vec<String> = self
            .generic_templates
            .iter()
            .filter(|(mname, tmpl)| {
                (imports
                    .iter()
                    .any(|imp| mname.as_str() == imp || mname.ends_with(&format!("::{imp}")))
                    || *mname == &self.cur_mod)
                    && tmpl.sections.iter().any(|(sec_uidx, sec)| {
                        sec.generic_params.len() == generic_args.len()
                            && self.check_generic_section_accessible(mname, *sec_uidx, &sec.attrs)
                            && sec.decls.iter().any(|d| match d {
                                crate::c3::ast::TopDecl::Struct(s) => s.name == tname,
                                crate::c3::ast::TopDecl::Alias(a) => a.name == tname,
                                crate::c3::ast::TopDecl::Typedef(t) => t.name == tname,
                                crate::c3::ast::TopDecl::Enum(e) => e.name == tname,
                                crate::c3::ast::TopDecl::Interface(i) => i.name == tname,
                                _ => false,
                            })
                    })
            })
            .map(|(k, _)| k.clone())
            .collect();
        let tmpl_mod = candidates.into_iter().next()?;
        let inst =
            self.instantiate_generic_module_for_symbol(&tmpl_mod, Some(tname), generic_args, span)?;
        self.modules
            .get(&inst)
            .and_then(|m| m.types.get(tname))
            .copied()
    }

    pub(crate) fn find_generic_template(&self, raw_prefix: &str) -> Option<String> {
        let aliased = self.resolve_module_alias_prefix(raw_prefix);
        let prefix = aliased.as_deref().unwrap_or(raw_prefix);
        if let Some(tmpl) = self.generic_templates.get(prefix)
            && self.is_module_visible_from_current_unit(prefix, false)
            && tmpl
                .sections
                .iter()
                .any(|(u, s)| self.check_generic_section_accessible(prefix, *u, &s.attrs))
        {
            return Some(String::from(prefix));
        }
        let suffix = format!("::{prefix}");
        self.generic_templates
            .iter()
            .find(|(k, tmpl)| {
                k.ends_with(&suffix)
                    && self.is_module_visible_from_current_unit(k, false)
                    && tmpl
                        .sections
                        .iter()
                        .any(|(u, s)| self.check_generic_section_accessible(k, *u, &s.attrs))
            })
            .map(|(k, _)| k.clone())
    }

    pub(crate) fn lookup_type_in_scope(&self, name: &str) -> Option<TypeId> {
        self.lookup_type_in_scope_with_mod(name).map(|(_, t)| t)
    }

    pub(crate) fn lookup_type_in_scope_with_mod(&self, name: &str) -> Option<(String, TypeId)> {
        let mut fallback: Option<(String, TypeId)> = None;
        let eff_unit = self.eff_unit_idx();
        if let Some(m) = self.modules.get(&self.cur_mod) {
            if !m.local_types.is_empty()
                && let Some(&tid) = m.local_types.get(&(eff_unit, String::from(name)))
            {
                return Some((self.cur_mod.clone(), tid));
            }
            if let Some(&tid) = m.types.get(name) {
                if self.is_item_accessible(&self.cur_mod, name) {
                    return Some((self.cur_mod.clone(), tid));
                }
                fallback = Some((self.cur_mod.clone(), tid));
            }
            for imp in &m.imports {
                if let Some(&tid) = self.modules.get(imp).and_then(|im| im.types.get(name)) {
                    if imp != "__prelude__" && !self.is_module_visible_from_current_unit(imp, false)
                    {
                        continue;
                    }
                    if imp == "__prelude__" || self.is_item_accessible(imp, name) {
                        return Some((imp.clone(), tid));
                    }
                    if fallback.is_none() {
                        fallback = Some((imp.clone(), tid));
                    }
                }
            }
        }
        if let Some(ref gmod) = self.generic_infer_mod
            && let Some(&tid) = self.modules.get(gmod).and_then(|m| m.types.get(name))
        {
            return Some((gmod.clone(), tid));
        }
        if let Some(&tid) = self
            .modules
            .get("__prelude__")
            .and_then(|p| p.types.get(name))
        {
            return Some((String::from("__prelude__"), tid));
        }
        fallback
    }

    pub(crate) fn lookup_type_qualified_with_mod(
        &self,
        raw_prefix: &str,
        name: &str,
    ) -> Option<(String, TypeId)> {
        let aliased = self.resolve_module_alias_prefix(raw_prefix);
        let mod_prefix = aliased.as_deref().unwrap_or(raw_prefix);
        let suffix = format!("::{mod_prefix}");
        if self.cur_mod_matches_qualified(mod_prefix, &suffix)
            && let Some(&tid) = self
                .modules
                .get(&self.cur_mod)
                .and_then(|m| m.types.get(name))
        {
            return Some((self.cur_mod.clone(), tid));
        }
        let mut fallback: Option<(String, TypeId)> = None;
        if let Some(cur) = self.modules.get(&self.cur_mod) {
            for imp in &cur.imports {
                if (imp == mod_prefix || imp.ends_with(&suffix))
                    && let Some(&tid) = self.modules.get(imp).and_then(|m| m.types.get(name))
                    && self.is_module_visible_from_current_unit(imp, false)
                {
                    if self.is_item_accessible(imp, name) {
                        return Some((imp.clone(), tid));
                    }
                    if fallback.is_none() {
                        fallback = Some((imp.clone(), tid));
                    }
                }
            }
        }
        if let Some(gmod) = self.generic_infer_mod_matching(mod_prefix, &suffix)
            && let Some(&tid) = self.modules.get(gmod).and_then(|m| m.types.get(name))
        {
            return Some((String::from(gmod), tid));
        }
        if let Some(&tid) = self.modules.get(mod_prefix).and_then(|m| m.types.get(name))
            && self.is_module_visible_from_current_unit(mod_prefix, false)
        {
            if self.is_item_accessible(mod_prefix, name) {
                return Some((String::from(mod_prefix), tid));
            }
            if fallback.is_none() {
                fallback = Some((String::from(mod_prefix), tid));
            }
        }
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(&tid) = m.types.get(name)
                && self.is_module_visible_from_current_unit(mname, false)
            {
                if self.is_item_accessible(mname, name) {
                    return Some((mname.clone(), tid));
                }
                if fallback.is_none() {
                    fallback = Some((mname.clone(), tid));
                }
            }
        }
        fallback
    }

    /// Computes the layout of the struct, union, or bitstruct `ty` holds by
    /// value, through arrays, vectors, and distinct types, if it is not
    /// computed yet, in the context of its declaration. False when that
    /// layout is being computed: a member or size of the type needs itself,
    /// reported at its declaration (c3c sema_decls.c, "Recursive definition").
    pub(crate) fn require_layout(&mut self, ty: TypeId) -> bool {
        let mut t = ty;
        loop {
            if self.unresolved_typedef_ids.contains(&t) && !self.resolve_layout_decl(t) {
                return false;
            }
            match self.types.get(t).kind {
                TypeKind::Array { elem, .. } | TypeKind::Vector { elem, .. } => t = elem,
                TypeKind::Distinct { inner, .. } | TypeKind::Optional(inner) => t = inner,
                TypeKind::Struct(_) | TypeKind::Bitstruct(_) => break,
                _ => return true,
            }
        }
        self.resolve_layout_decl(t)
    }

    pub(super) fn resolve_layout_decl(&mut self, t: TypeId) -> bool {
        if !self.types.lacks_layout(t) && !self.unresolved_typedef_ids.contains(&t) {
            return true;
        }
        let Some(ld) = self.layout_decls.remove(&t) else {
            let open = self.layouts_in_progress.iter_mut().find(|(p, ..)| *p == t);
            if let Some((_, at, name)) = open
                && let Some(name) = name.take()
            {
                let at = *at;
                self.err(at, format!("Recursive definition of '{name}'."));
            }
            return false;
        };
        let (at, name) = match &ld.decl {
            LayoutDeclKind::Struct(d) => (d.name_span, d.name.clone()),
            LayoutDeclKind::Bitstruct(d) => (d.name_span, d.name.clone()),
            LayoutDeclKind::Typedef(d) => (d.span, d.name.clone()),
        };
        // A failed alias probe can read a layout whose members still need
        // other aliases. Retry that declaration with its dependencies in scope.
        let mark = self.errors.len();
        let original =
            (self.probing_alias_at == Some(self.generic_depth)).then(|| self.types.get(t).clone());
        self.layouts_in_progress.push((t, at, Some(name)));
        self.in_decl_context(&ld.module, ld.unit, ld.env.as_deref(), |this| {
            match &ld.decl {
                LayoutDeclKind::Struct(decl) => {
                    this.finish_struct_layout(&ld.module, t, decl);
                    if original.is_none() || this.errors.len() == mark {
                        this.record_resolved_struct(&ld.module, ld.unit, t, decl);
                    }
                }
                LayoutDeclKind::Bitstruct(decl) => {
                    this.finish_bitstruct_layout(&ld.module, t, decl)
                }
                LayoutDeclKind::Typedef(decl) => this.finish_typedef(&ld.module, t, decl),
            }
        });
        self.layouts_in_progress.pop();
        if let Some(original) = original
            && self.errors.len() > mark
        {
            self.types.entries[t.index()] = original;
            if matches!(ld.decl, LayoutDeclKind::Typedef(_)) {
                self.unresolved_typedef_ids.insert(t);
            }
            self.layout_decls.insert(t, ld);
            return false;
        }
        true
    }

    pub(crate) fn finish_struct_layout(&mut self, mname: &str, tid: TypeId, decl: &StructDecl) {
        if !self
            .unit_external_only
            .get(self.cur_unit_idx)
            .copied()
            .unwrap_or(false)
            && !self.struct_generic_method_fields.contains_key(&tid)
        {
            for m in &decl.members {
                if let StructMember::Field { ty, attrs, .. } = m
                    && self.attrs_enabled(attrs)
                {
                    self.record_struct_generic_field_inst(tid, ty);
                }
            }
        }
        let qname = format!("{mname}::{}", decl.name);
        let mut field_tag_lists = Vec::new();
        let mut direct_members = Vec::new();
        let (fields, size, align) = self.layout_member_list(
            &qname,
            &decl.members,
            decl.is_union,
            (&decl.attrs, decl.span),
            &mut field_tag_lists,
            &mut direct_members,
        );
        for (i, tags) in field_tag_lists.into_iter().enumerate() {
            if !tags.is_empty() {
                self.field_tags.insert((tid, i), tags);
            }
        }
        let stags = self.collect_tag_attrs(&decl.attrs);
        if !stags.is_empty() {
            self.type_tags.insert(tid, stags);
        }
        self.struct_direct_members.insert(tid, direct_members);
        let packed = has_attr(&self.expand_attrs(&decl.attrs), "packed");
        self.types.finish_struct(
            tid,
            StructLayout {
                name: qname,
                is_union: decl.is_union,
                packed,
                fields,
                size,
                align,
            },
        );
    }

    fn layout_member_list(
        &mut self,
        parent_qname: &str,
        members: &[StructMember],
        is_union: bool,
        (list_attrs, list_span): (&[crate::c3::ast::Attribute], Span),
        field_tags_out: &mut Vec<super::Tags>,
        direct_out: &mut Vec<super::DirectMemberInfo>,
    ) -> (Vec<FieldLayout>, u64, u64) {
        let packed = has_attr(&self.expand_attrs(list_attrs), "packed");
        let explicit_align = self.eval_align_attr(list_attrs, list_span);
        let mut fields = Vec::new();
        let mut place = MemberPlacer::new(is_union);

        for m in members {
            match m {
                StructMember::Field {
                    ty,
                    names,
                    is_inline,
                    attrs,
                    span,
                } => {
                    if !self.attrs_enabled(attrs) {
                        continue;
                    }
                    let fty = self.resolve_type(ty);
                    if !self.require_layout(fty) {
                        continue;
                    }
                    let fsz = self.types.size_of(fty);
                    let tal = self.types.align_of(fty);
                    let fal = match self.eval_align_attr(attrs, *span) {
                        Some(ea) if is_union => tal.max(ea),
                        Some(ea) => ea,
                        None if packed => 1,
                        None => tal,
                    };
                    let ftags = self.check_nested_tags(attrs);
                    for fname in names {
                        let off = place.place(fsz, fal);
                        fields.push(FieldLayout {
                            name: fname.clone(),
                            ty: fty,
                            offset: off,
                            is_inline: *is_inline,
                            bitfield: None,
                        });
                        field_tags_out.push(ftags.clone());
                        direct_out.push(super::DirectMemberInfo {
                            name: fname.clone(),
                            ty: fty,
                            offset: off,
                            is_nested: false,
                            is_anonymous: false,
                            tags: ftags.clone(),
                        });
                    }
                }
                StructMember::AnonSub {
                    is_union: sub_u,
                    name,
                    members: sub_m,
                    attrs,
                    span,
                } => {
                    if !self.attrs_enabled(attrs) {
                        continue;
                    }
                    let sub_idx = direct_out.len();
                    let sub_qname = match name {
                        Some(sn) => format!("{parent_qname}.{sn}"),
                        None => format!("{parent_qname}.{sub_idx}"),
                    };
                    let mut sub_tags = Vec::new();
                    let mut sub_direct = Vec::new();
                    let (sub_fields, ssz, sal) = self.layout_member_list(
                        &sub_qname,
                        sub_m,
                        *sub_u,
                        (attrs, *span),
                        &mut sub_tags,
                        &mut sub_direct,
                    );
                    let base_off = place.place(ssz, sal);
                    let sub_packed = has_attr(&self.expand_attrs(attrs), "packed");
                    let sub_tid =
                        self.types
                            .alloc_struct_placeholder(sub_qname.clone(), *sub_u, sub_packed);
                    self.anon_sub_types.insert(sub_tid);
                    self.struct_direct_members.insert(sub_tid, sub_direct);
                    for (si, st) in sub_tags.iter().enumerate() {
                        if !st.is_empty() {
                            self.field_tags.insert((sub_tid, si), st.clone());
                        }
                    }
                    self.types.finish_struct(
                        sub_tid,
                        StructLayout {
                            name: sub_qname,
                            is_union: *sub_u,
                            packed: sub_packed,
                            fields: sub_fields.clone(),
                            size: ssz,
                            align: sal,
                        },
                    );
                    let sub_member_tags = self.check_nested_tags(attrs);
                    direct_out.push(super::DirectMemberInfo {
                        name: name.clone().unwrap_or_default(),
                        ty: sub_tid,
                        offset: base_off,
                        is_nested: true,
                        is_anonymous: name.is_none(),
                        tags: sub_member_tags.clone(),
                    });
                    if let Some(sub_name) = name {
                        fields.push(FieldLayout {
                            name: sub_name.clone(),
                            ty: sub_tid,
                            offset: base_off,
                            is_inline: false,
                            bitfield: None,
                        });
                        field_tags_out.push(sub_member_tags);
                    } else {
                        for (mut sf, st) in sub_fields.into_iter().zip(sub_tags) {
                            sf.offset = sf.offset.saturating_add(base_off);
                            fields.push(sf);
                            field_tags_out.push(st);
                        }
                    }
                }
                StructMember::BitstructInline {
                    name,
                    backing,
                    fields: bfields,
                    attrs,
                    span: bspan,
                } => {
                    if !self.attrs_enabled(attrs) {
                        continue;
                    }
                    let bty = self.resolve_type(backing);
                    if !self.require_layout(bty) {
                        continue;
                    }
                    let bsz = self.types.size_of(bty);
                    let b_align = self.eval_align_attr(attrs, *bspan);
                    let is_be = has_attr(attrs, "bigendian");
                    let bal = match b_align {
                        Some(ea) => ea,
                        None if packed => 1,
                        None => self.types.align_of(bty),
                    };
                    let base_off = place.place(bsz, bal);
                    let sub_idx = direct_out.len();
                    let sub_qname = match name {
                        Some(bn) => format!("{parent_qname}.{bn}"),
                        None => format!("{parent_qname}.{sub_idx}"),
                    };
                    let bfl = self.resolve_bitstruct_fields(bfields, bty);
                    let btid = self.types.add_bitstruct(
                        BitstructLayout {
                            name: sub_qname,
                            backing: bty,
                            fields: bfl.clone(),
                            is_bigendian: is_be,
                        },
                        b_align,
                    );
                    self.anon_sub_types.insert(btid);
                    let btags = self.check_nested_tags(attrs);
                    direct_out.push(super::DirectMemberInfo {
                        name: name.clone().unwrap_or_default(),
                        ty: btid,
                        offset: base_off,
                        is_nested: true,
                        is_anonymous: name.is_none(),
                        tags: btags.clone(),
                    });
                    if let Some(bname) = name {
                        fields.push(FieldLayout {
                            name: bname.clone(),
                            ty: btid,
                            offset: base_off,
                            is_inline: false,
                            bitfield: None,
                        });
                        field_tags_out.push(btags);
                    } else {
                        for (fname, fty, lo, width) in bfl {
                            fields.push(FieldLayout {
                                name: fname,
                                ty: fty,
                                offset: base_off,
                                is_inline: false,
                                bitfield: Some(BitFieldInfo {
                                    backing: bty,
                                    bit_lo: lo,
                                    bit_width: width,
                                    is_bigendian: is_be,
                                }),
                            });
                            field_tags_out.push(super::Tags::default());
                        }
                    }
                }
            }
        }
        let align = if packed && is_union {
            explicit_align.unwrap_or(1)
        } else {
            explicit_align.unwrap_or(1).max(place.max_align)
        };
        (fields, align_up(place.end, align), align)
    }

    pub(crate) fn set_enum_backing_layout(&mut self, mname: &str, tid: TypeId, decl: &EnumDecl) {
        let backing = decl
            .backing
            .as_ref()
            .map(|t| self.resolve_type(t))
            .unwrap_or(TypeId::INT);
        let mut variants = Vec::new();
        let mut next_val = 0i128;
        for v in &decl.variants {
            let val = if let Some(ref ve) = v.value {
                // The declaration's members are not all in scope yet.
                // finish_enum_layout checks the initializer in member order.
                let mark = self.errors.len();
                let value = self.eval_const_int(ve);
                self.errors.truncate(mark);
                value.unwrap_or(next_val)
            } else {
                next_val
            };
            next_val = val.saturating_add(1);
            variants.push(EnumVariantLayout {
                name: v.name.clone(),
                value: val,
                const_value: None,
                assoc_values: Vec::new(),
            });
        }
        if !self.require_layout(backing) {
            return;
        }
        let bsz = self.types.size_of(backing);
        let bal = self.types.align_of(backing);
        self.types.entries[tid.index()] = crate::c3::types::TypeEntry {
            kind: TypeKind::Enum(EnumLayout {
                name: format!("{mname}::{}", decl.name),
                backing,
                is_constset: decl.is_constset,
                is_inline_backing: decl.is_inline_backing,
                assoc_fields: Vec::new(),
                variants,
            }),
            size: bsz,
            align: bal,
        };
    }

    /// Lays out the values of enum `tid`, provisionally until `final_`.
    pub(crate) fn finish_enum_layout(
        &mut self,
        mname: &str,
        tid: TypeId,
        decl: &EnumDecl,
        final_: bool,
    ) {
        let backing = decl
            .backing
            .as_ref()
            .map(|t| self.resolve_type(t))
            .unwrap_or(TypeId::INT);
        if !self.require_layout(backing) {
            return;
        }
        self.validate_enum_decl_rules(tid, decl, backing);
        let assoc_fields: Vec<(String, TypeId)> = decl
            .assoc_params
            .iter()
            .map(|(t, n)| (n.clone(), self.resolve_type(t)))
            .collect();
        let mut variants = Vec::new();
        let mut next_val = 0i128;
        let backing_is_bitstruct = matches!(
            self.types.get(self.types.unwrap_distinct(backing)).kind,
            TypeKind::Bitstruct(_)
        );
        // A constset value may be a member of the constset itself.
        let member_rule = InitRule {
            nonconst: "Expected an constant enum value.",
            own: decl.is_constset.then_some(tid),
        };
        let assoc_rule = InitRule {
            nonconst: "Associated values must be constant expressions.",
            own: None,
        };
        const FORWARD: &str = "Unable to properly resolve constset value, this can sometimes \
                               happen in recursive definitions.";
        // A checked constset value names earlier members only, as in c3c.
        let in_order = final_ && decl.is_constset;
        let saved_progress = self.enum_layout_progress;
        for (idx, v) in decl.variants.iter().enumerate() {
            if in_order {
                self.enum_layout_progress = Some((tid, idx));
                self.enum_forward_read.set(false);
            }
            let value = v.value.as_ref().and_then(|ve| {
                let value = self.enum_const_value(ve, backing, final_, member_rule);
                if in_order && self.enum_forward_read.get() {
                    self.err(ve.span, FORWARD);
                    return None;
                }
                value
            });
            let (val, const_value) = match value {
                Some(ConstVal::Bytes(bytes))
                    if decl.is_constset
                        && backing_is_bitstruct
                        && self.types.is_int(backing)
                        && bytes.len() <= 16 =>
                {
                    let mut acc = 0u128;
                    for (bi, &byte) in bytes.iter().enumerate() {
                        acc |= u128::from(byte) << (bi * 8);
                    }
                    (acc as i128, None)
                }
                Some(raw) if decl.is_constset && backing_is_bitstruct => (next_val, Some(raw)),
                Some(raw) if decl.is_constset && !self.types.is_int(backing) => (
                    next_val,
                    Some(self.const_slice_backing(raw, backing, v.span)),
                ),
                Some(ConstVal::Int(n)) => (n, None),
                Some(ConstVal::Uint(n)) => (n as i128, None),
                Some(ConstVal::Bool(b)) => (i128::from(b), None),
                _ => (next_val, None),
            };
            if in_order
                && let TypeKind::Enum(el) = &mut self.types.entries[tid.index()].kind
                && let Some(done) = el.variants.get_mut(idx)
            {
                done.value = val;
                done.const_value = const_value.clone();
            }
            next_val = match val.checked_add(1) {
                Some(n) => n,
                None => {
                    self.err(v.span, "enum variant value overflows 128-bit integer");
                    i128::MAX
                }
            };
            let assoc_values: Vec<ConstVal> = v
                .assoc_values
                .iter()
                .enumerate()
                .map(|(ai, ae)| {
                    let raw = match assoc_fields.get(ai) {
                        Some(&(_, aty)) => self
                            .enum_const_value(ae, aty, final_, assoc_rule)
                            .map(|raw| self.const_slice_backing(raw, aty, ae.span)),
                        None => self.eval_const_expr(ae),
                    };
                    // Reported, or laid out again once declarations are final.
                    raw.unwrap_or(ConstVal::Int(0))
                })
                .collect();
            variants.push(EnumVariantLayout {
                name: v.name.clone(),
                value: val,
                const_value,
                assoc_values,
            });
        }
        self.enum_layout_progress = saved_progress;
        let etags = self.collect_tag_attrs(&decl.attrs);
        if !etags.is_empty() {
            self.type_tags.insert(tid, etags);
        }
        let bsz = self.types.size_of(backing);
        let bal = self.types.align_of(backing);
        self.types.entries[tid.index()] = crate::c3::types::TypeEntry {
            kind: TypeKind::Enum(EnumLayout {
                name: format!("{mname}::{}", decl.name),
                backing,
                is_constset: decl.is_constset,
                is_inline_backing: decl.is_inline_backing,
                assoc_fields,
                variants,
            }),
            size: bsz,
            align: bal,
        };
    }

    /// `raw` of type `ty`, with a slice's elements in an array of their own.
    fn const_slice_backing(&mut self, raw: ConstVal, ty: TypeId, span: Span) -> ConstVal {
        if let ConstVal::List(ref items) = raw
            && let Some(elem_ty) = self.types.slice_elem(ty)
        {
            return ConstVal::GlobalSlice {
                gid: self.alloc_const_slice_backing(items, elem_ty, span).0,
                len: items.len() as u64,
            };
        }
        raw
    }

    pub(crate) fn resolve_bitstruct_fields(
        &mut self,
        raw: &[crate::c3::ast::BitstructField],
        backing: TypeId,
    ) -> Vec<(String, TypeId, u32, u32)> {
        let backing_bits = self.types.size_of(backing).saturating_mul(8);
        let mut fields = Vec::new();
        let mut next_bit: u32 = 0;
        for f in raw {
            let fty = self.resolve_type(&f.ty);
            if !self.require_layout(fty) {
                continue;
            }
            let (lo, width) = if let Some(ref lo_expr) = f.bit_lo {
                let lo_i = self.eval_const_int(lo_expr).unwrap_or(-1);
                let hi_i = if let Some(ref hi_expr) = f.bit_hi {
                    self.eval_const_int(hi_expr).unwrap_or(-1)
                } else {
                    lo_i
                };
                if lo_i < 0
                    || hi_i < lo_i
                    || (hi_i as u128) >= u128::from(backing_bits)
                    || hi_i > i128::from(u32::MAX)
                {
                    self.err(
                        f.span,
                        format!(
                            "bitstruct field `{}` bit range {lo_i}..{hi_i} out of bounds for {backing_bits}-bit backing type",
                            f.name
                        ),
                    );
                    continue;
                }
                let lo = lo_i as u32;
                let hi = hi_i as u32;
                let w = hi.saturating_sub(lo).saturating_add(1);
                next_bit = lo.saturating_add(w).max(next_bit);
                (lo, w)
            } else {
                let w = if self.types.underlying_repr(fty) == TypeId::BOOL {
                    1
                } else {
                    (self.types.size_of(fty).min(u64::from(u32::MAX / 8)) as u32 * 8).max(1)
                };
                let lo = next_bit;
                let end = u64::from(lo).saturating_add(u64::from(w));
                if end > backing_bits {
                    self.err(
                        f.span,
                        format!(
                            "bitstruct field `{}` exceeds {backing_bits}-bit backing type",
                            f.name
                        ),
                    );
                    continue;
                }
                next_bit = lo.saturating_add(w);
                (lo, w)
            };
            fields.push((f.name.clone(), fty, lo, width));
        }
        fields
    }

    pub(crate) fn finish_bitstruct_layout(&mut self, mname: &str, tid: TypeId, bs: &BitstructDecl) {
        self.check_type_tag_self_ref(&bs.name, &bs.attrs);
        let backing = self.resolve_type(&bs.backing);
        let backing = if self.require_layout(backing) {
            backing
        } else {
            TypeId::INT
        };
        let backing_ok = self.validate_bitstruct_backing(backing, bs.backing.span);
        let fields = if backing_ok {
            let resolved = self.resolve_bitstruct_fields(&bs.fields, backing);
            let exp_attrs = self.expand_attrs(&bs.attrs);
            self.validate_bitstruct_fields_rules(
                &bs.fields,
                &resolved,
                has_attr(&exp_attrs, "overlap"),
            );
            resolved
        } else {
            Vec::new()
        };
        let btags = self.collect_tag_attrs(&bs.attrs);
        if !btags.is_empty() {
            self.type_tags.insert(tid, btags);
        }
        for (i, f) in bs.fields.iter().enumerate() {
            let ftags = self.check_nested_tags(&f.attrs);
            if !ftags.is_empty() {
                self.field_tags.insert((tid, i), ftags);
            }
        }
        let explicit_align = self.eval_align_attr(&bs.attrs, bs.span);
        self.types.finish_bitstruct(
            tid,
            BitstructLayout {
                name: format!("{mname}::{}", bs.name),
                backing,
                is_bigendian: has_attr(&bs.attrs, "bigendian"),
                fields,
            },
            explicit_align,
        );
    }

    /// C3 arithmetic promotion (c3c's `cast_numeric_arithmetic_promotion`):
    /// plain sub-32-bit integers (`char`, `ichar`, `short`, `ushort`) promote to `int`,
    /// and `float16`/`bfloat` promote to `float`. Distinct/enum types stay distinct.
    pub(crate) fn promote_arith_type(&self, ty: TypeId) -> TypeId {
        match self.types.get(ty).kind {
            TypeKind::Int { bits, .. } if bits < 32 => TypeId::INT,
            TypeKind::Float { bits: 16, .. } => TypeId::FLOAT,
            _ => ty,
        }
    }

    pub(crate) fn common_arith_type(&self, a: TypeId, b: TypeId) -> TypeId {
        if a == b {
            return a;
        }
        let ua = self.types.underlying_repr(a);
        let ub = self.types.underlying_repr(b);
        if ua == ub {
            if let Some(common) = self.find_common_inline_distinct(a, b) {
                return common;
            }
            if matches!(
                self.types.get(a).kind,
                TypeKind::Enum(ref el) if el.is_inline_backing
            ) || matches!(
                self.types.get(b).kind,
                TypeKind::Enum(ref el) if el.is_inline_backing
            ) {
                return ua;
            }
            return a;
        }
        if self.types.is_float(ua) || self.types.is_float(ub) {
            use crate::c3::float16::FloatKind;
            return match (self.types.float_kind(ua), self.types.float_kind(ub)) {
                (Some(FloatKind::F64), _) | (_, Some(FloatKind::F64)) => TypeId::DOUBLE,
                (Some(FloatKind::F32), _) | (_, Some(FloatKind::F32)) => TypeId::FLOAT,
                (Some(FloatKind::F16), Some(FloatKind::Bf16))
                | (Some(FloatKind::Bf16), Some(FloatKind::F16)) => TypeId::FLOAT,
                (Some(FloatKind::F16), _) | (_, Some(FloatKind::F16)) => TypeId::FLOAT16,
                (Some(FloatKind::Bf16), _) | (_, Some(FloatKind::Bf16)) => TypeId::BFLOAT,
                _ => TypeId::FLOAT,
            };
        }
        if let (Some((ba, sa)), Some((bb, sb))) = (self.types.int_info(ua), self.types.int_info(ub))
        {
            if ba < 32 && bb < 32 {
                return TypeId::INT;
            }
            let bits = ba.max(bb).max(32);
            let signed = if ba == bb {
                sa && sb
            } else if ba > bb {
                sa
            } else {
                sb
            };
            return match (bits, signed) {
                (128, true) => TypeId::INT128,
                (128, false) => TypeId::UINT128,
                (64, true) => TypeId::LONG,
                (64, false) => TypeId::ULONG,
                (32, false) => TypeId::UINT,
                _ => TypeId::INT,
            };
        }
        a
    }

    /// Implicitly coerce `expr` to `target_ty` when permitted by C3 rules.
    /// The array backing the constant slice `expr`, and its length.
    pub(crate) fn const_slice_array(expr: &TypedExpr) -> Option<(u32, u64)> {
        match &expr.kind {
            TypedExprKind::Const(ConstVal::GlobalSlice { gid, len }) if *gid != u32::MAX => {
                Some((*gid, *len))
            }
            TypedExprKind::BlockExpr { value: Some(v), .. } => Self::const_slice_array(v),
            _ => None,
        }
    }

    /// The constant slice `expr` read as its backing array of type `ty`.
    fn const_slice_as_array(expr: TypedExpr, ty: TypeId) -> TypedExpr {
        let kind = match expr.kind {
            TypedExprKind::BlockExpr {
                stmts,
                value: Some(v),
            } => TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(Self::const_slice_as_array(*v, ty))),
            },
            TypedExprKind::Const(ConstVal::GlobalSlice { gid, .. }) => {
                TypedExprKind::Global(crate::c3::hir::GlobalId(gid))
            }
            kind => kind,
        };
        TypedExpr {
            kind,
            ty,
            span: expr.span,
        }
    }

    pub(crate) fn coerce_expr(&mut self, expr: TypedExpr, target_ty: TypeId) -> TypedExpr {
        if expr.ty == target_ty || target_ty == TypeId::VOID {
            return expr;
        }
        let span = expr.span;
        if let Some(items) = super::untyped_list::untyped_list_items(&expr) {
            return self.untyped_list_as(items.to_vec(), target_ty, span);
        }

        // Diverging expressions (`BAD~!`, `BAD~!!`, `unreachable()`, `$$trap()`, `@noreturn` calls)
        // coerce to any target type.
        if self.is_diverging_expr(&expr) {
            return self.materialize_diverging_coercion(expr, target_ty, span);
        }

        // Re-type an optional fault (`BAD~` typed as `void?`) to any `T?`.
        if self.types.is_optional(target_ty)
            && let TypedExprKind::OptionalErr(fe) = expr.kind
        {
            return TypedExpr {
                kind: TypedExprKind::OptionalErr(fe),
                ty: target_ty,
                span,
            };
        }

        // `T?` -> `U?` when `T` implicitly converts to `U` (e.g. `ulong?` -> `long?`).
        if self.types.is_optional(expr.ty) && self.types.is_optional(target_ty) {
            let from_inner = self.types.unwrap_optional(expr.ty);
            let to_inner = self.types.unwrap_optional(target_ty);
            if from_inner != TypeId::VOID
                && to_inner != TypeId::VOID
                && self.can_implicitly_convert(from_inner, to_inner)
            {
                return self
                    .lift_one_opt(expr, span, |this, inner| this.coerce_expr(inner, to_inner));
            }
        }

        // Wrap non-optional `T` into `T?`.
        if self.types.is_optional(target_ty) && !self.types.is_optional(expr.ty) {
            if expr.ty == TypeId::FAULT {
                self.err(
                    span,
                    "You need to add a trailing '~' to turn the fault into an optional.",
                );
                return TypedExpr {
                    kind: TypedExprKind::OptionalErr(Box::new(expr)),
                    ty: target_ty,
                    span,
                };
            }
            let inner = self.types.unwrap_optional(target_ty);
            let inner_expr = self.coerce_expr(expr, inner);
            return TypedExpr {
                kind: TypedExprKind::OptionalOk(Box::new(inner_expr)),
                ty: target_ty,
                span,
            };
        }

        if let TypedExprKind::BytesLit(bytes) = &expr.kind
            && self.types.ptr_elem(target_ty).is_some_and(|pe| {
                pe == TypeId::VOID || self.types.int_info(pe).is_some_and(|(b, _)| b == 8)
            })
        {
            return TypedExpr {
                kind: TypedExprKind::CStringLit(bytes.clone()),
                ty: target_ty,
                span,
            };
        }

        if !matches!(expr.kind, TypedExprKind::Const(ConstVal::Null))
            && self.conversion(expr.ty, target_ty) != super::validate_casts::Conversion::Check
        {
            self.err(
                span,
                format!(
                    "cannot implicitly convert `{}` to `{}`",
                    self.canonical_type_qname(expr.ty),
                    self.canonical_type_qname(target_ty)
                ),
            );
            return expr;
        }

        // A slice with a known length can also name the exact backing array.
        if let Some(se) = self.types.slice_elem(expr.ty)
            && let Some(pe) = self.types.ptr_elem(target_ty)
            && let Some((ae, n)) = self.types.array_info(pe)
            && ae == se
            && self.const_slice_len(&expr) == Some(n)
        {
            let from = expr.ty;
            return TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: Box::new(expr),
                    from,
                    to: target_ty,
                },
                ty: target_ty,
                span,
            };
        }

        // A constant slice converts to an array of its length, as in c3c.
        if let Some((_, n)) = self.types.array_info(target_ty)
            && self.types.slice_elem(expr.ty) == self.types.array_info(target_ty).map(|(e, _)| e)
            && Self::const_slice_array(&expr).is_some_and(|(_, len)| len == n)
        {
            return Self::const_slice_as_array(expr, target_ty);
        }

        // String/bytes literal -> ZString / char* / void*, `typedef String = inline char[]`, or `char[N]` / `ichar[N]`.
        if let TypedExprKind::StringLit(ref bytes) | TypedExprKind::BytesLit(ref bytes) = expr.kind
        {
            if matches!(expr.kind, TypedExprKind::StringLit(_)) && self.types.is_ptr(target_ty) {
                return TypedExpr {
                    kind: TypedExprKind::CStringLit(bytes.clone()),
                    ty: target_ty,
                    span,
                };
            }
            if matches!(expr.kind, TypedExprKind::StringLit(_))
                && self.types.unwrap_distinct(target_ty) == TypeId::STRING
            {
                return TypedExpr {
                    kind: TypedExprKind::StringLit(bytes.clone()),
                    ty: target_ty,
                    span,
                };
            }
            if let Some((arr_elem, arr_len)) = self.types.array_info(target_ty)
                && self
                    .types
                    .int_info(arr_elem)
                    .is_some_and(|(bits, _)| bits == 8)
                && (bytes.len() as u64) <= arr_len
            {
                let mut padded = bytes.clone();
                padded.resize(arr_len as usize, 0);
                return TypedExpr {
                    kind: TypedExprKind::BytesLit(padded),
                    ty: target_ty,
                    span,
                };
            }
        }

        // Struct with `inline` member implicitly converts to the inline member's type (recursively).
        if let Some((off, _)) = self.find_inline_struct_offset(expr.ty, target_ty) {
            return TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(expr),
                    offset: off,
                    bitfield: None,
                    member: None,
                },
                ty: target_ty,
                span,
            };
        }

        // Vector <-> fixed-size Array of identical length & compatible element type, or `bool[<N>]` -> `Int[<N>]`.
        if let (Some((fe, fl)), Some((te, tl))) = (
            self.types.vector_info(expr.ty),
            self.types.array_info(target_ty),
        ) && fl == tl
            && (fe == te || self.types.is_inline_distinct_subtype(fe, te))
        {
            return self.cast_internal(expr, target_ty);
        }
        if let (Some((fe, fl)), Some((te, tl))) = (
            self.types.array_info(expr.ty),
            self.types.vector_info(target_ty),
        ) && fl == tl
            && (fe == te || self.can_implicitly_convert(fe, te))
        {
            if self.types.underlying_repr(fe) == self.types.underlying_repr(te) {
                return self.cast_internal(expr, target_ty);
            }
            let src_vec_ty = self.types.make_vector(fe, fl);
            let as_vec = self.cast_internal(expr, src_vec_ty);
            return self.cast_internal(as_vec, target_ty);
        }
        if let (Some(fe), Some((te, tl))) = (
            self.types.slice_elem(expr.ty),
            self.types.vector_info(target_ty),
        ) && self.const_slice_len(&expr) == Some(tl)
            && (fe == te || self.can_implicitly_convert(fe, te))
        {
            return self.cast_internal(expr, target_ty);
        }
        if let (Some(fe), Some((te, tl))) = (
            self.types.slice_elem(expr.ty),
            self.types.array_info(target_ty),
        ) && self.const_slice_len(&expr) == Some(tl)
            && (fe == te || self.types.is_inline_distinct_subtype(fe, te))
        {
            let arr_ptr_ty = self.types.make_ptr(target_ty);
            let elem_ptr_ty = self.types.make_ptr(fe);
            let sptr = TypedExpr {
                kind: TypedExprKind::SlicePtr(Box::new(expr)),
                ty: elem_ptr_ty,
                span,
            };
            let cast_ptr = self.cast_internal(sptr, arr_ptr_ty);
            return TypedExpr {
                kind: TypedExprKind::Deref(Box::new(cast_ptr)),
                ty: target_ty,
                span,
            };
        }
        if let (Some((fe, fl)), Some((te, tl))) = (
            self.types.vector_info(expr.ty),
            self.types.vector_info(target_ty),
        ) && fl == tl
            && self.types.is_bool(self.types.underlying_repr(fe))
            && self.types.is_int(self.types.underlying_repr(te))
        {
            let from = expr.ty;
            return TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: Box::new(expr),
                    from,
                    to: target_ty,
                },
                ty: target_ty,
                span,
            };
        }

        // `Child = inline Parent` implicitly converts to any `inline` typedef ancestor (e.g. `PathPosix -> String`).
        if self.types.is_inline_distinct_subtype(expr.ty, target_ty) {
            let from = expr.ty;
            return TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: Box::new(expr),
                    from,
                    to: target_ty,
                },
                ty: target_ty,
                span,
            };
        }

        // `@constinit` typedef accepts constant expressions convertible to its underlying type.
        if self.types.is_constinit_distinct(target_ty) && is_const_typed_expr(&expr) {
            let inner = self.types.unwrap_distinct(target_ty);
            if expr.ty == inner || self.can_implicitly_convert(expr.ty, inner) {
                let inner_expr = self.coerce_expr(expr, inner);
                let from = inner_expr.ty;
                return TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(inner_expr),
                        from,
                        to: target_ty,
                    },
                    ty: target_ty,
                    span,
                };
            }
        }

        // Reject implicit conversions across non-inline `distinct` boundaries or into any `distinct`.
        if self.types.is_non_inline_distinct(expr.ty)
            || matches!(self.types.get(target_ty).kind, TypeKind::Distinct { .. })
        {
            self.err(
                span,
                format!(
                    "cannot implicitly convert `{}` to `{}`",
                    self.canonical_type_qname(expr.ty),
                    self.canonical_type_qname(target_ty)
                ),
            );
            return expr;
        }

        // `null` -> `any` or `Interface` produces `{ ptr: null, typeid: 0 }`.
        if (target_ty == TypeId::ANY || self.types.is_interface(target_ty))
            && matches!(expr.kind, TypedExprKind::Const(ConstVal::Null))
        {
            return TypedExpr {
                kind: TypedExprKind::AnyMake {
                    ptr: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Null),
                        ty: TypeId::VOID_PTR,
                        span,
                    }),
                    typeid: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Typeid(0)),
                        ty: TypeId::TYPEID,
                        span,
                    }),
                },
                ty: target_ty,
                span,
            };
        }

        // Fixed array `T[N]` (or vector `T[<N>]`) -> slice `T[]` (c3c's `rule_vecarr_to_slice`: only on constant arrays!).
        if let Some(slice_elem) = self.types.slice_elem(target_ty)
            && let Some((arr_elem, len)) = self
                .types
                .array_info(expr.ty)
                .or_else(|| self.types.vector_info(expr.ty))
            && self.types.underlying_repr(arr_elem) == self.types.underlying_repr(slice_elem)
        {
            if !self.is_runtime_const_typed_expr(&expr, None) {
                self.err(
                    span,
                    "Conversions from arrays or vectors to slices are only permitted on constant arrays, use `&arr` or `arr[..]` instead.",
                );
            }
            return self.coerce_seq_to_slice(expr, slice_elem, len, target_ty, span);
        }

        // Pointer to fixed array `T[N]*` -> slice `T[]`
        if let Some(slice_elem) = self.types.slice_elem(target_ty)
            && let Some(pe) = self.types.ptr_elem(expr.ty)
            && let Some((arr_elem, len)) = self.types.array_info(pe)
            && (self.types.underlying_repr(arr_elem) == self.types.underlying_repr(slice_elem)
                || self.can_ptr_compat_no_align_increase(arr_elem, slice_elem))
            && self.types.align_of(arr_elem) >= self.types.align_of(slice_elem)
        {
            let ptr_ty = self.types.make_ptr(slice_elem);
            let ptr_expr = TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: Box::new(expr),
                    from: ptr_ty,
                    to: ptr_ty,
                },
                ty: ptr_ty,
                span,
            };
            return TypedExpr {
                kind: TypedExprKind::SliceMake {
                    ptr: Box::new(ptr_expr),
                    len: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(u128::from(len))),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: target_ty,
                span,
            };
        }

        // Pointer `T*` -> `any` or `Interface` (`{ ptr, T::typeid }`)
        if (target_ty == TypeId::ANY || self.types.is_interface(target_ty))
            && self.types.is_ptr(expr.ty)
        {
            let pointee = self.types.ptr_elem(expr.ty).unwrap_or(TypeId::VOID);
            if self.types.is_interface(target_ty) {
                if let Err(msg) = self.type_implements_interface(pointee, target_ty) {
                    self.err(span, msg);
                } else {
                    self.used_iface_impls.insert((pointee, target_ty));
                }
            }
            let tid_val = self.types.stable_typeid(pointee);
            let void_ptr = TypedExpr {
                kind: TypedExprKind::Cast {
                    from: expr.ty,
                    to: TypeId::VOID_PTR,
                    expr: Box::new(expr),
                },
                ty: TypeId::VOID_PTR,
                span,
            };
            return TypedExpr {
                kind: TypedExprKind::AnyMake {
                    ptr: Box::new(void_ptr),
                    typeid: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Typeid(tid_val)),
                        ty: TypeId::TYPEID,
                        span,
                    }),
                },
                ty: target_ty,
                span,
            };
        }

        // `Interface` -> `any` or `ChildInterface` -> `ParentInterface` (identical 16-byte layout)
        if self.types.is_interface(expr.ty)
            && (target_ty == TypeId::ANY
                || (self.types.is_interface(target_ty)
                    && self.types.interface_inherits(expr.ty, target_ty)))
        {
            return TypedExpr {
                kind: TypedExprKind::Cast {
                    from: expr.ty,
                    to: target_ty,
                    expr: Box::new(expr),
                },
                ty: target_ty,
                span,
            };
        }

        // Scalar -> SIMD vector broadcast (`float[<4>] v = 2.0f;`, `int128[<2>] v = (int128)10;`)
        if let Some((elem_ty, _)) = self.types.vector_info(target_ty)
            && (!self.types.is_aggregate(expr.ty) || self.types.is_int128(expr.ty))
        {
            let scalar = self.coerce_expr(expr, elem_ty);
            return TypedExpr {
                kind: TypedExprKind::VectorSplat(Box::new(scalar)),
                ty: target_ty,
                span,
            };
        }

        // Vector -> Vector element-wise conversion (same lane count and implicitly convertible elements)
        if let (Some((e1, l1)), Some((e2, l2))) = (
            self.types.vector_info(expr.ty),
            self.types.vector_info(target_ty),
        ) && l1 == l2
            && self.can_implicitly_convert(e1, e2)
        {
            return self.cast_internal(expr, target_ty);
        }

        // Pointer to derived struct `Child*` -> `Parent*` via `inline` field upcast.
        if let (Some(c_elem), Some(p_elem)) =
            (self.types.ptr_elem(expr.ty), self.types.ptr_elem(target_ty))
            && let Some(off) = self.types.inline_substruct_offset(c_elem, p_elem)
        {
            return self.coerce_ptr_inline_upcast(expr, target_ty, off, span);
        }

        // Strict C3 numeric (`Int` / `Float`) implicit conversions (`rule_widen_narrow` + `rule_int_to_float`).
        let from = expr.ty;
        let uf_num = super::validate_casts::unwrap_inline_numeric(&self.types, from);
        if matches!(
            self.types.get(uf_num).kind,
            TypeKind::Int { .. } | TypeKind::Float { .. }
        ) && matches!(
            self.types.get(target_ty).kind,
            TypeKind::Int { .. } | TypeKind::Float { .. }
        ) {
            self.check_implicit_numeric_cast(&expr, target_ty);
            return self.cast_internal(expr, target_ty);
        }

        // Pointer / bool / inline-distinct conversions.
        if self.can_implicitly_convert(from, target_ty) {
            return self.cast_internal(expr, target_ty);
        }
        self.err(
            span,
            format!(
                "cannot implicitly convert `{}` to `{}`",
                self.canonical_type_qname(from),
                self.canonical_type_qname(target_ty)
            ),
        );
        expr
    }

    pub(crate) fn is_diverging_expr(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Rethrow(_)
            | TypedExprKind::Builtin {
                kind: C3Builtin::Trap,
                ..
            } => expr.ty == TypeId::VOID,
            TypedExprKind::ForceUnwrap(inner) => {
                matches!(inner.kind, TypedExprKind::OptionalErr(_))
            }
            TypedExprKind::Call {
                callee:
                    crate::c3::hir::Callee::Direct(fn_id) | crate::c3::hir::Callee::Extern(fn_id),
                ..
            } => {
                expr.ty == TypeId::VOID
                    && self
                        .fn_sigs
                        .get(fn_id.0 as usize)
                        .is_some_and(|s| s.is_noreturn)
            }
            TypedExprKind::BlockExpr { stmts, value: None } => {
                expr.ty == TypeId::VOID
                    && stmts.iter().any(|s| {
                        matches!(
                            s.kind,
                            TypedStmtKind::Trap
                                | TypedStmtKind::Return(_)
                                | TypedStmtKind::Break(_)
                                | TypedStmtKind::BreakCatch(_)
                                | TypedStmtKind::Continue(_)
                                | TypedStmtKind::Nextcase { .. }
                        )
                    })
            }
            _ => false,
        }
    }

    fn materialize_diverging_coercion(
        &mut self,
        expr: TypedExpr,
        target_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        if self.types.is_aggregate(target_ty) {
            let dummy = self.alloc_local(String::from("__c3_diverge"), target_ty, false);
            return TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![
                        crate::c3::hir::TypedStmt {
                            kind: crate::c3::hir::TypedStmtKind::Expr(expr),
                            span,
                        },
                        crate::c3::hir::TypedStmt {
                            kind: crate::c3::hir::TypedStmtKind::VarInit {
                                local: dummy,
                                init: None,
                                zero_init: true,
                            },
                            span,
                        },
                    ],
                    value: Some(Box::new(TypedExpr {
                        kind: TypedExprKind::Local(dummy),
                        ty: target_ty,
                        span,
                    })),
                },
                ty: target_ty,
                span,
            };
        }
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![crate::c3::hir::TypedStmt {
                    kind: crate::c3::hir::TypedStmtKind::Expr(expr),
                    span,
                }],
                value: Some(Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: target_ty,
                    span,
                })),
            },
            ty: target_ty,
            span,
        }
    }

    /// True if `from` and `to` are layout-compatible pointers (`T[<N>]*` <-> `T[N]*`)
    /// without increasing pointee alignment.
    fn can_ptr_compat_no_align_increase(&self, from: TypeId, to: TypeId) -> bool {
        if from == to {
            return true;
        }
        let Some(pe_f) = self.types.ptr_elem(from) else {
            return false;
        };
        let Some(pe_t) = self.types.ptr_elem(to) else {
            return false;
        };
        if self.types.align_of(pe_f) < self.types.align_of(pe_t) {
            return false;
        }
        if pe_f == pe_t || self.types.is_inline_distinct_subtype(pe_f, pe_t) {
            return true;
        }
        let seq_f = self
            .types
            .array_info(pe_f)
            .or_else(|| self.types.vector_info(pe_f));
        let seq_t = self
            .types
            .array_info(pe_t)
            .or_else(|| self.types.vector_info(pe_t));
        if let (Some((ef, lf)), Some((et, lt))) = (seq_f, seq_t) {
            return lf == lt && self.types.underlying_repr(ef) == self.types.underlying_repr(et);
        }
        false
    }

    pub(crate) fn coerce_seq_to_slice(
        &mut self,
        expr: TypedExpr,
        slice_elem: TypeId,
        len: u64,
        target_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        let src_ty = expr.ty;
        let ptr_ty = self.types.make_ptr(slice_elem);
        let (init_stmt, tmp_ref) = self.alloc_temp_storage("__arr_sl", src_ty, expr, false, span);
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![init_stmt],
                value: Some(Box::new(TypedExpr {
                    kind: TypedExprKind::SliceMake {
                        ptr: Box::new(TypedExpr {
                            kind: TypedExprKind::Cast {
                                expr: Box::new(TypedExpr {
                                    kind: TypedExprKind::AddrOf(Box::new(tmp_ref)),
                                    ty: self.types.make_ptr(src_ty),
                                    span,
                                }),
                                from: self.types.make_ptr(src_ty),
                                to: ptr_ty,
                            },
                            ty: ptr_ty,
                            span,
                        }),
                        len: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Uint(u128::from(len))),
                            ty: TypeId::USZ,
                            span,
                        }),
                    },
                    ty: target_ty,
                    span,
                })),
            },
            ty: target_ty,
            span,
        }
    }

    fn coerce_ptr_inline_upcast(
        &mut self,
        expr: TypedExpr,
        target_ty: TypeId,
        off: u64,
        span: Span,
    ) -> TypedExpr {
        let from = expr.ty;
        if off == 0 {
            return TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: Box::new(expr),
                    from,
                    to: target_ty,
                },
                ty: target_ty,
                span,
            };
        }
        // Preserve `null`: `(Child*)null` must upcast to `(Parent*)null`, not `(Parent*)off`.
        let ptr_lid = self.alloc_local(String::from("__upcast_ptr"), from, false);
        let ptr_ref = TypedExpr {
            kind: TypedExprKind::Local(ptr_lid),
            ty: from,
            span,
        };
        let is_null = TypedExpr {
            kind: TypedExprKind::Binary {
                op: crate::c3::ast::BinaryOp::Eq,
                lhs: Box::new(ptr_ref.clone()),
                rhs: Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Null),
                    ty: from,
                    span,
                }),
            },
            ty: TypeId::BOOL,
            span,
        };
        let as_bytes = TypedExpr {
            kind: TypedExprKind::Cast {
                expr: Box::new(ptr_ref),
                from,
                to: TypeId::CHAR_PTR,
            },
            ty: TypeId::CHAR_PTR,
            span,
        };
        let shifted = TypedExpr {
            kind: TypedExprKind::Cast {
                expr: Box::new(TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: crate::c3::ast::BinaryOp::Add,
                        lhs: Box::new(as_bytes),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(off as i128)),
                            ty: TypeId::ISZ,
                            span,
                        }),
                    },
                    ty: TypeId::CHAR_PTR,
                    span,
                }),
                from: TypeId::CHAR_PTR,
                to: target_ty,
            },
            ty: target_ty,
            span,
        };
        let null_target = TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Null),
            ty: target_ty,
            span,
        };
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: ptr_lid,
                        init: Some(expr),
                        zero_init: false,
                    },
                    span,
                }],
                value: Some(Box::new(TypedExpr {
                    kind: TypedExprKind::Ternary {
                        cond: Box::new(is_null),
                        then_expr: Box::new(null_target),
                        else_expr: Box::new(shifted),
                    },
                    ty: target_ty,
                    span,
                })),
            },
            ty: target_ty,
            span,
        }
    }

    /// C3 boolean condition conversion (`if`, `while`, `for`, `?:`, `!`, `&&`, `||`).
    /// Uses explicit-to-bool semantics so distinct typedefs over pointers/scalars (e.g. `ObjId`)
    /// work directly in conditions, as c3c's `cast_explicit(cond, type_bool)` does.
    pub(crate) fn coerce_to_bool(&mut self, expr: TypedExpr) -> TypedExpr {
        if expr.ty == TypeId::BOOL {
            return expr;
        }
        let span = expr.span;
        let from = expr.ty;
        let u = self.types.unwrap_distinct(from);
        if !self.types.is_optional(u)
            && (self.types.is_bool(u)
                || self.types.is_int(u)
                || self.types.is_float(u)
                || self.types.is_ptr(u)
                || self.types.is_slice(u)
                || u == TypeId::ANY
                || self.types.is_interface(u)
                || matches!(
                    self.types.get(u).kind,
                    TypeKind::Enum(_)
                        | TypeKind::Bitstruct(_)
                        | TypeKind::Fault
                        | TypeKind::Typeid
                        | TypeKind::FnPtr { .. }
                ))
        {
            return TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: Box::new(expr),
                    from,
                    to: TypeId::BOOL,
                },
                ty: TypeId::BOOL,
                span,
            };
        }
        self.coerce_expr(expr, TypeId::BOOL)
    }

    pub(crate) fn find_inline_struct_offset(
        &self,
        from: TypeId,
        to: TypeId,
    ) -> Option<(u64, TypeId)> {
        self.find_inline_struct_offset_rec(from, to, 0)
    }

    fn find_inline_struct_offset_rec(
        &self,
        from: TypeId,
        to: TypeId,
        depth: u32,
    ) -> Option<(u64, TypeId)> {
        if depth >= 32 {
            return None;
        }
        let uf = self.types.unwrap_inline_distinct(from);
        let TypeKind::Struct(ref sl) = self.types.get(uf).kind else {
            return None;
        };
        for f in &sl.fields {
            if !f.is_inline {
                continue;
            }
            if f.ty == to || self.types.unwrap_inline_distinct(f.ty) == to {
                return Some((f.offset, f.ty));
            }
            if let Some((sub_off, sub_ty)) = self.find_inline_struct_offset_rec(f.ty, to, depth + 1)
            {
                return Some((f.offset.saturating_add(sub_off), sub_ty));
            }
        }
        None
    }

    pub(crate) fn can_implicitly_convert(&self, from: TypeId, to: TypeId) -> bool {
        self.can_implicitly_convert_rec(from, to, 0)
    }

    fn can_implicitly_convert_rec(&self, from: TypeId, to: TypeId, depth: u32) -> bool {
        if depth as usize >= self.types.len() {
            return false;
        }
        if from == to || self.types.is_inline_distinct_subtype(from, to) {
            return true;
        }
        if self.conversion(from, to) != super::validate_casts::Conversion::Check {
            return false;
        }
        if self.find_inline_struct_offset(from, to).is_some() {
            return true;
        }
        if let (Some((fe, fl)), Some((te, tl))) =
            (self.types.vector_info(from), self.types.array_info(to))
            && fl == tl
            && (fe == te || self.types.is_inline_distinct_subtype(fe, te))
        {
            return true;
        }
        if let (Some((fe, fl)), Some((te, tl))) =
            (self.types.array_info(from), self.types.vector_info(to))
            && fl == tl
            && (fe == te || self.can_implicitly_convert_rec(fe, te, depth + 1))
        {
            return true;
        }
        if let (Some((fe, fl)), Some((te, tl))) =
            (self.types.vector_info(from), self.types.vector_info(to))
            && fl == tl
            && ((self.types.is_bool(self.types.underlying_repr(fe))
                && self.types.is_int(self.types.underlying_repr(te)))
                || self.can_implicitly_convert_rec(fe, te, depth + 1))
        {
            return true;
        }
        // Non-inline `distinct` (`typedef`) types never convert implicitly across boundaries,
        // and no distinct target accepts an implicit conversion from another type.
        if self.types.is_non_inline_distinct(from)
            || matches!(self.types.get(to).kind, TypeKind::Distinct { .. })
        {
            return false;
        }
        // Optional values must be explicitly unwrapped (`!`, `!!`, `??`, `try`),
        // except `T?` -> `U?` when `T` implicitly converts to `U`.
        if self.types.is_optional(from) || self.types.is_optional(to) {
            if self.types.is_optional(from) && self.types.is_optional(to) {
                let fi = self.types.unwrap_optional(from);
                let ti = self.types.unwrap_optional(to);
                return fi != TypeId::VOID
                    && ti != TypeId::VOID
                    && self.can_implicitly_convert_rec(fi, ti, depth + 1);
            }
            return false;
        }
        // Fixed array `T[N]` / vector `T[<N>]` / array pointer `T[N]*` -> slice `T[]`.
        if let Some(se) = self.types.slice_elem(to) {
            if let Some((ae, _)) = self
                .types
                .array_info(from)
                .or_else(|| self.types.vector_info(from))
                && self.types.underlying_repr(ae) == self.types.underlying_repr(se)
            {
                return true;
            }
            if let Some(pe) = self.types.ptr_elem(from)
                && let Some((ae, _)) = self.types.array_info(pe)
                && (self.types.underlying_repr(ae) == self.types.underlying_repr(se)
                    || self.can_ptr_compat_no_align_increase(ae, se))
                && self.types.align_of(ae) >= self.types.align_of(se)
            {
                return true;
            }
        }
        // Unwrap only `inline` distinct on the source (`typedef Foo = inline int;` -> `int`).
        // Converting `int -> Foo` still requires an explicit cast (untyped literals use `expected`).
        let uf = self.types.unwrap_inline_distinct(from);
        let ut = to;
        if uf == ut {
            return true;
        }
        // Enums / bitstructs only match themselves or their explicit cast target,
        // except `constset : inline T` / `enum : inline T` which implicitly converts to its backing type.
        if let TypeKind::Enum(ref el) = self.types.get(uf).kind {
            if el.is_inline_backing && self.can_implicitly_convert_rec(el.backing, ut, depth + 1) {
                return true;
            }
            return false;
        }
        if matches!(self.types.get(uf).kind, TypeKind::Bitstruct(_))
            || matches!(
                self.types.get(ut).kind,
                TypeKind::Enum(_) | TypeKind::Bitstruct(_)
            )
        {
            return false;
        }
        // Strict C3 numeric widening (`may_convert_int_float`).
        if (self.types.is_int(uf) || self.types.is_float(uf))
            && (self.types.is_int(ut) || self.types.is_float(ut))
        {
            return super::validate_casts::may_convert_int_float(&self.types, uf, ut);
        }
        if let (
            TypeKind::FnPtr {
                ret: r1,
                params: p1,
                variadic: v1,
            },
            TypeKind::FnPtr {
                ret: r2,
                params: p2,
                variadic: v2,
            },
        ) = (&self.types.get(uf).kind, &self.types.get(ut).kind)
            && *r1 == *r2
            && *p1 == *p2
            && *v1 == *v2
        {
            return true;
        }
        // Pointer conversions: `void*` <-> `T*`, `T**..*` <-> `void**..*` (matching depth),
        // `T[N]*` -> `T*`, inline subtype/substruct, or same pointee.
        if let (Some(pe_f), Some(pe_t)) = (self.types.ptr_elem(uf), self.types.ptr_elem(ut)) {
            if pe_f == pe_t
                || pe_f == TypeId::VOID
                || pe_t == TypeId::VOID
                || self.types.is_inline_distinct_subtype(pe_f, pe_t)
                || self.types.inline_substruct_offset(pe_f, pe_t).is_some()
            {
                return true;
            }
            {
                let mut df = 0u32;
                let mut lf = uf;
                while let TypeKind::Ptr(inner) = self.types.get(lf).kind {
                    df += 1;
                    lf = inner;
                }
                let mut dt = 0u32;
                let mut lt = ut;
                while let TypeKind::Ptr(inner) = self.types.get(lt).kind {
                    dt += 1;
                    lt = inner;
                }
                if df >= 2 && df == dt && (lf == TypeId::VOID || lt == TypeId::VOID) {
                    return true;
                }
            }
            if self.types.align_of(pe_f) >= self.types.align_of(pe_t) {
                let seq_f = self
                    .types
                    .array_info(pe_f)
                    .or_else(|| self.types.vector_info(pe_f));
                let seq_t = self
                    .types
                    .array_info(pe_t)
                    .or_else(|| self.types.vector_info(pe_t));
                if let (Some((ef, lf)), Some((et, lt))) = (seq_f, seq_t)
                    && lf == lt
                    && self.types.underlying_repr(ef) == self.types.underlying_repr(et)
                {
                    return true;
                }
            }
            let mut cur_arr = pe_f;
            while let Some((arr_elem, _)) = self.types.array_info(cur_arr) {
                if arr_elem == pe_t || self.types.is_inline_distinct_subtype(arr_elem, pe_t) {
                    return true;
                }
                cur_arr = arr_elem;
            }
            return false;
        }
        if self.types.is_ptr(uf) && (ut == TypeId::ANY || self.types.is_interface(ut)) {
            if ut == TypeId::ANY {
                return true;
            }
            if let Some(pe) = self.types.ptr_elem(uf) {
                return self.type_implements_interface(pe, ut).is_ok();
            }
        }
        if self.types.is_interface(uf)
            && (ut == TypeId::ANY
                || (self.types.is_interface(ut) && self.types.interface_inherits(uf, ut)))
        {
            return true;
        }
        // C3: `T[] -> void*`, `T[] -> T*`, `T[] -> T[N]*`, `void[] <-> T[]`, `any -> void*`, `Interface -> void*`.
        if let Some(se) = self.types.slice_elem(uf)
            && let Some(pe) = self.types.ptr_elem(ut)
            && (pe == TypeId::VOID
                || ((pe == se
                    || self.types.is_inline_distinct_subtype(se, pe)
                    || self.can_ptr_compat_no_align_increase(se, pe))
                    && self.types.align_of(se) >= self.types.align_of(pe)))
        {
            return true;
        }
        if let (Some(se_f), Some(se_t)) = (self.types.slice_elem(uf), self.types.slice_elem(ut))
            && (se_f == TypeId::VOID
                || se_t == TypeId::VOID
                || self.types.unwrap_inline_distinct(se_f) == se_t)
        {
            return true;
        }
        if (uf == TypeId::ANY || self.types.is_interface(uf)) && ut == TypeId::VOID_PTR {
            return true;
        }
        if let TypeKind::FnPtr {
            ret: r1,
            params: p1,
            variadic: v1,
        } = &self.types.get(uf).kind
        {
            if let TypeKind::FnPtr {
                ret: r2,
                params: p2,
                variadic: v2,
            } = &self.types.get(ut).kind
            {
                return r1 == r2 && p1 == p2 && v1 == v2;
            }
            return ut == TypeId::VOID_PTR;
        }
        if let (TypeKind::Vector { elem: e1, len: l1 }, TypeKind::Vector { elem: e2, len: 0 }) =
            (&self.types.get(uf).kind, &self.types.get(ut).kind)
            && *l1 > 0
            && e1 == e2
        {
            return true;
        }
        uf == TypeId::VOID_PTR && matches!(self.types.get(ut).kind, TypeKind::FnPtr { .. })
    }

    /// Find the nearest common `inline` distinct ancestor of `a` and `b` (C3:
    /// `typedef Foo = inline int; typedef Bar = inline Foo; typedef Baz = inline Foo;`
    /// -> `(Baz)1 + (Bar)1` has type `Foo`; `(Other2)1 + (Def)1` falls back to `int`).
    pub(crate) fn find_common_inline_distinct(&self, a: TypeId, b: TypeId) -> Option<TypeId> {
        let mut chain_a = Vec::new();
        let mut cur = a;
        for _ in 0..self.types.len() {
            chain_a.push(cur);
            if let TypeKind::Distinct {
                inner,
                is_inline: true,
                ..
            } = self.types.get(cur).kind
            {
                cur = inner;
            } else {
                break;
            }
        }
        let mut cur_b = b;
        for _ in 0..self.types.len() {
            if chain_a.contains(&cur_b) {
                return Some(cur_b);
            }
            if let TypeKind::Distinct {
                inner,
                is_inline: true,
                ..
            } = self.types.get(cur_b).kind
            {
                cur_b = inner;
            } else {
                break;
            }
        }
        None
    }

    pub(crate) fn wrap_fn_typeof_tid(&mut self, fid: crate::c3::hir::FnId) -> TypeId {
        if let Some(&cached) = self.fn_typeof_cache.get(&fid) {
            return cached;
        }
        let sig = self.fn_sigs[fid.0 as usize].clone();
        let param_tys: Vec<TypeId> = sig.params.iter().map(|p| p.ty).collect();
        let pnames: Vec<String> = sig
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| p.name.clone().unwrap_or_else(|| format!("__anon_{i}")))
            .collect();
        let tid = self
            .types
            .make_unique_fn_ptr(sig.ret, param_tys, sig.is_variadic);
        self.fn_typeof_cache.insert(fid, tid);
        self.fn_type_origin.insert(tid, fid);
        self.fn_type_param_names.insert(tid, pnames);
        if let Some(tags) = self.fn_tags.get(&fid).cloned() {
            self.type_tags.insert(tid, tags);
        }
        tid
    }

    pub(crate) fn resolve_typeof_preserving_fn(&mut self, e: &crate::c3::ast::Expr) -> TypeId {
        use crate::c3::ast::{ExprKind, UnaryOp};
        let inner = match &e.kind {
            ExprKind::Unary {
                op: UnaryOp::AddrOf,
                expr: sub,
            } => sub.as_ref(),
            _ => e,
        };
        if let ExprKind::TypeAccess { ty, name: prop } = &inner.kind {
            let rty = self.resolve_type(ty);
            if let Some(il) = self.types.interface_layout(rty)
                && let Some(m) = il.methods.iter().find(|m| m.name == *prop)
            {
                let key = (rty, prop.clone());
                if let Some(&cached) = self.iface_method_typeof_cache.get(&key) {
                    return cached;
                }
                let mut ptys = alloc::vec![TypeId::VOID_PTR];
                ptys.extend_from_slice(&m.params);
                let mut pnames = alloc::vec![String::from("self")];
                if let Some((_, psigs)) = self.iface_method_params.get(&key) {
                    for (i, ps) in psigs.iter().enumerate() {
                        pnames.push(
                            ps.name
                                .clone()
                                .unwrap_or_else(|| format!("__anon_{}", i + 1)),
                        );
                    }
                }
                let ftid = self.types.make_unique_fn_ptr(m.ret, ptys, false);
                self.iface_method_typeof_cache.insert(key.clone(), ftid);
                self.iface_method_type_origin.insert(ftid, key);
                self.fn_type_param_names.insert(ftid, pnames);
                return ftid;
            }
            if let Some((fid, _)) = self.find_method_for_type(rty, prop) {
                return self.wrap_fn_typeof_tid(fid);
            }
            if self.resolve_type_member_const(rty, prop).is_some() {
                return TypeId::CT_MEMBER_REF;
            }
        }
        if let ExprKind::TypePropEval { ty, prop_expr } = &inner.kind
            && let Some(prop) = self.eval_const_str_name(prop_expr)
        {
            let rty = self.resolve_type(ty);
            if let Some((fid, _)) = self.find_method_for_type(rty, &prop) {
                return self.wrap_fn_typeof_tid(fid);
            }
        }
        if matches!(e.kind, ExprKind::InitList(_)) {
            return TypeId::CT_UNTYPED_LIST;
        }
        if let ExprKind::Call { callee, args, .. } = &inner.kind
            && let ExprKind::Ident(ref cname) = callee.kind
            && cname == "$reflect"
            && args.len() == 1
        {
            return TypeId::CT_REFLECT_REF;
        }
        if let ExprKind::Field { base, name } = &inner.kind
            && let Some(rty) = self.try_resolve_expr_as_type_id(base)
        {
            if let Some(il) = self.types.interface_layout(rty)
                && il.methods.iter().any(|m| m.name == *name)
            {
                let te = crate::c3::ast::TypeExpr {
                    kind: crate::c3::ast::TypeExprKind::Typeof(Box::new(base.as_ref().clone())),
                    span: base.span,
                };
                let synth = crate::c3::ast::Expr {
                    kind: ExprKind::TypeAccess {
                        ty: te,
                        name: name.clone(),
                    },
                    span: inner.span,
                };
                return self.resolve_typeof_preserving_fn(&synth);
            }
            if let Some((fid, _)) = self.find_method_for_type(rty, name) {
                return self.wrap_fn_typeof_tid(fid);
            }
            let unw_rty = self.types.unwrap_distinct(rty);
            let is_member = self.types.lookup_field(unw_rty, name).is_some()
                || matches!(
                    &self.types.get(unw_rty).kind,
                    TypeKind::Bitstruct(bl) if bl.fields.iter().any(|f| f.0 == *name)
                )
                || matches!(
                    &self.types.get(unw_rty).kind,
                    TypeKind::Enum(el) if el.assoc_fields.iter().any(|f| f.0 == *name)
                );
            if is_member {
                return TypeId::CT_MEMBER_REF;
            }
        }
        if let ExprKind::FieldEval { base, name_expr } = &inner.kind
            && let Some(prop) = self.eval_const_str_name(name_expr)
            && let Some(rty) = self.try_resolve_expr_as_type_id(base)
            && let Some((fid, _)) = self.find_method_for_type(rty, &prop)
        {
            return self.wrap_fn_typeof_tid(fid);
        }
        let typed = self.with_unevaluated_expr(|this| this.check_expr(e, None));
        if matches!(
            &typed.kind,
            TypedExprKind::ForceUnwrap(sub) | TypedExprKind::Rethrow(sub)
                if matches!(sub.kind, TypedExprKind::OptionalErr(_))
        ) {
            self.err(e.span, "This expression lacks a concrete type.");
            return TypeId::VOID;
        }
        match &typed.kind {
            TypedExprKind::FnRef(fid) => self.wrap_fn_typeof_tid(*fid),
            TypedExprKind::AddrOf(sub) => {
                if let TypedExprKind::FnRef(fid) = sub.kind {
                    self.wrap_fn_typeof_tid(fid)
                } else {
                    typed.ty
                }
            }
            _ => typed.ty,
        }
    }

    pub(crate) fn get_or_build_param_struct_for_fn(&mut self, fid: crate::c3::hir::FnId) -> TypeId {
        let cache_key = u64::from(fid.0);
        if let Some(&cached) = self.param_struct_cache.get(&cache_key) {
            return cached;
        }
        let sig = self.fn_sigs[fid.0 as usize].clone();
        if sig.params.is_empty() {
            self.param_struct_cache.insert(cache_key, TypeId::VOID);
            return TypeId::VOID;
        }
        let sname = format!("{}::__params_{}_{}", sig.module, sig.name, fid.0);
        let psigs = sig.params;
        let stid = self.build_param_struct_type(sname, &psigs);
        self.param_struct_cache.insert(cache_key, stid);
        stid
    }

    pub(crate) fn get_or_build_param_struct_for_type(&mut self, tid: TypeId) -> Option<TypeId> {
        if let Some(&fid) = self.fn_type_origin.get(&tid) {
            return Some(self.get_or_build_param_struct_for_fn(fid));
        }
        if let Some((iface_tid, mname)) = self.iface_method_type_origin.get(&tid).cloned() {
            let key_str = format!("iface#{}#{}", iface_tid.0, mname);
            let cache_key =
                0x8000_0000_0000_0000 | crate::c3::types::fnv1a_64_nonzero(key_str.as_bytes());
            if let Some(&cached) = self.param_struct_cache.get(&cache_key) {
                return Some(cached);
            }
            let (_, raw_psigs) = self
                .iface_method_params
                .get(&(iface_tid, mname.clone()))
                .cloned()
                .unwrap_or_else(|| (String::new(), Vec::new()));
            let mut psigs = Vec::with_capacity(raw_psigs.len() + 1);
            psigs.push(super::FnParamSig {
                name: Some(String::from("self")),
                ty: TypeId::VOID_PTR,
                default: None,
                vararg_elem: None,
                is_vararg_untyped: false,
                inout_mode: crate::c3::ast::ParamInOutMode::Any,
            });
            psigs.extend(raw_psigs);
            let sname = format!("{}::__params_{}", self.types.type_name(iface_tid), mname);
            let stid = self.build_param_struct_type(sname, &psigs);
            self.param_struct_cache.insert(cache_key, stid);
            return Some(stid);
        }
        let unw = self.types.unwrap_distinct(tid);
        if let TypeKind::FnPtr { params, .. } = self.types.get(unw).kind.clone() {
            if params.is_empty() {
                return Some(TypeId::VOID);
            }
            let cache_key = 0x4000_0000_0000_0000 | u64::from(tid.0);
            if let Some(&cached) = self.param_struct_cache.get(&cache_key) {
                return Some(cached);
            }
            let pnames = self
                .fn_type_param_names
                .get(&tid)
                .cloned()
                .unwrap_or_default();
            let psigs: Vec<super::FnParamSig> = params
                .iter()
                .enumerate()
                .map(|(i, &pty)| super::FnParamSig {
                    name: pnames.get(i).cloned().filter(|s| !s.is_empty()),
                    ty: pty,
                    default: None,
                    vararg_elem: None,
                    is_vararg_untyped: false,
                    inout_mode: crate::c3::ast::ParamInOutMode::Any,
                })
                .collect();
            let sname = format!("__fnptr_params_{}", tid.0);
            let stid = self.build_param_struct_type(sname, &psigs);
            self.param_struct_cache.insert(cache_key, stid);
            return Some(stid);
        }
        None
    }

    fn build_param_struct_type(&mut self, sname: String, psigs: &[super::FnParamSig]) -> TypeId {
        let stid = self
            .types
            .alloc_struct_placeholder(sname.clone(), false, false);
        let mut fields = Vec::with_capacity(psigs.len());
        let mut dms = Vec::with_capacity(psigs.len());
        let mut cur_off = 0u64;
        let mut max_align = 1u64;
        for (i, ps) in psigs.iter().enumerate() {
            let fname = ps
                .name
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("__anon_{i}"));
            let fty = if ps.is_vararg_untyped {
                self.types.make_slice(TypeId::ANY)
            } else {
                ps.ty
            };
            let fsz = self.types.size_of(fty);
            let fal = self.types.align_of(fty).max(1);
            max_align = max_align.max(fal);
            let off = align_up(cur_off, fal);
            cur_off = off + fsz;
            fields.push(FieldLayout {
                name: fname.clone(),
                ty: fty,
                offset: off,
                is_inline: false,
                bitfield: None,
            });
            dms.push(super::DirectMemberInfo {
                name: fname,
                ty: fty,
                offset: off,
                is_nested: false,
                is_anonymous: false,
                tags: super::Tags::default(),
            });
        }
        let size = align_up(cur_off, max_align);
        self.struct_direct_members.insert(stid, dms);
        self.types.finish_struct(
            stid,
            StructLayout {
                name: sname,
                is_union: false,
                packed: false,
                fields,
                size,
                align: max_align,
            },
        );
        stid
    }

    fn check_unknown_ident_in_type_len(&mut self, expr: &crate::c3::ast::Expr) {
        use crate::c3::ast::ExprKind;
        match &expr.kind {
            ExprKind::Ident(name) => {
                if !name.starts_with('$')
                    && self.lookup_scope(name).is_none()
                    && self.find_const_in_scope(name).is_none()
                    && self.lookup_global_in_scope(name).is_none()
                    && !self.generic_const_env.contains_key(name)
                {
                    self.fatal_err(
                        expr.span,
                        format!("'{name}' could not be found, did you spell it right?"),
                    );
                }
            }
            ExprKind::Unary { expr: sub, .. } => self.check_unknown_ident_in_type_len(sub),
            ExprKind::Binary { lhs, rhs, .. } => {
                self.check_unknown_ident_in_type_len(lhs);
                self.check_unknown_ident_in_type_len(rhs);
            }
            _ => {}
        }
    }
}

fn is_const_typed_expr(e: &TypedExpr) -> bool {
    match &e.kind {
        TypedExprKind::Const(_)
        | TypedExprKind::StringLit(_)
        | TypedExprKind::CStringLit(_)
        | TypedExprKind::BytesLit(_)
        | TypedExprKind::FnRef(_) => true,
        TypedExprKind::AddrOf(sub) => matches!(sub.kind, TypedExprKind::FnRef(_)),
        TypedExprKind::Cast { expr, .. } | TypedExprKind::Unary { expr, .. } => {
            is_const_typed_expr(expr)
        }
        TypedExprKind::Binary { lhs, rhs, .. } => {
            is_const_typed_expr(lhs) && is_const_typed_expr(rhs)
        }
        _ => false,
    }
}

/// Member placement for a struct or union: a struct member goes at the next
/// offset aligned to its alignment and advances by its type's size; a union
/// member goes at offset 0.
struct MemberPlacer {
    is_union: bool,
    next: u64,
    end: u64,
    max_align: u64,
}

impl MemberPlacer {
    fn new(is_union: bool) -> Self {
        Self {
            is_union,
            next: 0,
            end: 0,
            max_align: 1,
        }
    }

    fn place(&mut self, size: u64, align: u64) -> u64 {
        self.max_align = self.max_align.max(align);
        let off = if self.is_union {
            0
        } else {
            align_up(self.next, align)
        };
        self.next = off.saturating_add(size);
        self.end = self.end.max(self.next);
        off
    }
}
