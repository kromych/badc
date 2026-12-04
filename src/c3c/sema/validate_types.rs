//! Type-formation, struct/union layout, bitstruct, enum/constset, generic, and initializer checks.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Analyzer, Visibility, has_attr, visibility_of};
use crate::c3c::ast::{
    Attribute, Designator, EnumDecl, Expr, ExprKind, InitElem, ModuleSection, StructDecl,
    StructMember, TopDecl, TypeExpr, TypeExprKind,
};
use crate::c3c::diag::{C3Error, Phase};
use crate::c3c::span::Span;
use crate::c3c::types::{ConstVal, TypeId, TypeKind, align_up};

pub(crate) const MAX_TYPE_BYTE_SIZE: u128 = 1u128 << 30;

impl Analyzer {
    /// Record an unrecoverable semantic error that survives `$defined(...)` and speculative rollbacks.
    pub(crate) fn fatal_err(&mut self, span: Span, msg: impl Into<String>) {
        let mut e = C3Error::new(Phase::Sema, span, msg);
        if let Some(fname) = self.unit_files.get(self.cur_unit_idx)
            && !fname.is_empty()
        {
            e = e.with_file(fname.clone());
        }
        self.fatal_errors.push(e);
    }

    pub(crate) fn has_unresolved_typedef(&self, mut ty: TypeId) -> bool {
        for _ in 0..16 {
            if self.unresolved_typedef_ids.contains(&ty) {
                return true;
            }
            match self.types.get(ty).kind {
                TypeKind::Distinct { inner, .. }
                | TypeKind::Ptr(inner)
                | TypeKind::Slice(inner)
                | TypeKind::Array { elem: inner, .. }
                | TypeKind::Vector { elem: inner, .. }
                | TypeKind::Optional(inner) => ty = inner,
                _ => return false,
            }
        }
        false
    }

    pub(crate) fn is_valid_array_or_slice_elem(&self, elem: TypeId) -> bool {
        let u = self.types.underlying_repr(elem);
        u != TypeId::VOID && !self.types.is_optional(elem) && !self.types.is_optional(u)
    }

    pub(crate) fn is_valid_vector_elem(&self, elem: TypeId) -> bool {
        if self.types.is_optional(elem) {
            return false;
        }
        let u = self.types.unwrap_distinct(elem);
        match &self.types.get(u).kind {
            TypeKind::Int { .. }
            | TypeKind::Float { .. }
            | TypeKind::Bool
            | TypeKind::Ptr(_)
            | TypeKind::Typeid
            | TypeKind::Fault => true,
            TypeKind::Enum(el) => self.types.is_int(self.types.underlying_repr(el.backing)),
            _ => false,
        }
    }

    pub(crate) fn check_inferred_seq_len(&mut self, len: u64, is_vec: bool, span: Span) -> u64 {
        if len == 0 {
            if is_vec {
                self.err(span, "Zero length vectors are not valid.");
            } else {
                self.err(span, "Zero length arrays are not valid.");
            }
            return 1;
        }
        len
    }

    pub(crate) fn is_fam_array_type(&self, ty: TypeId) -> bool {
        matches!(self.types.get(ty).kind, TypeKind::Array { len: 0, .. })
    }

    pub(crate) fn check_type_tag_self_ref(&mut self, tname: &str, attrs: &[Attribute]) {
        let expanded = self.expand_attrs(attrs);
        for a in &expanded {
            if a.name != "tag" {
                continue;
            }
            for arg in &a.args {
                if expr_refs_type_self(arg, tname) {
                    self.err(arg.span, format!("Recursive definition of '{tname}'."));
                    return;
                }
            }
        }
    }

    pub(crate) fn check_generic_section_accessible(
        &self,
        tmpl_mod: &str,
        sec_uidx: usize,
        sec_attrs: &[Attribute],
    ) -> bool {
        let vis = visibility_of(&[], sec_attrs);
        let (raw_eff_mod, raw_eff_unit) = self
            .macro_owner_stack
            .last()
            .map(|(m, u)| (m.as_str(), *u))
            .unwrap_or((self.cur_mod.as_str(), self.cur_unit_idx));
        let (eff_mod, eff_unit) = if let Some((om, ou)) = self.generic_inst_origin.get(raw_eff_mod)
        {
            (om.as_str(), *ou)
        } else {
            (raw_eff_mod, raw_eff_unit)
        };
        match vis {
            Visibility::Public => true,
            Visibility::Private => {
                eff_mod == tmpl_mod || self.is_module_visible_from_current_unit(tmpl_mod, true)
            }
            Visibility::Local => eff_mod == tmpl_mod && eff_unit == sec_uidx,
        }
    }

    pub(crate) fn check_generic_item_accessible(
        &self,
        owner_mod: &str,
        tmpl: &super::GenericItemTemplate,
    ) -> bool {
        let item_attrs = decl_attrs_of(&tmpl.decl);
        let vis = visibility_of(item_attrs, &tmpl.sec_attrs);
        let (raw_eff_mod, raw_eff_unit) = self
            .macro_owner_stack
            .last()
            .map(|(m, u)| (m.as_str(), *u))
            .unwrap_or((self.cur_mod.as_str(), self.cur_unit_idx));
        let (eff_mod, eff_unit) = if let Some((om, ou)) = self.generic_inst_origin.get(raw_eff_mod)
        {
            (om.as_str(), *ou)
        } else {
            (raw_eff_mod, raw_eff_unit)
        };
        match vis {
            Visibility::Public => true,
            Visibility::Private => {
                eff_mod == owner_mod || self.is_module_visible_from_current_unit(owner_mod, true)
            }
            Visibility::Local => eff_mod == owner_mod && eff_unit == tmpl.unit_idx,
        }
    }

    pub(crate) fn drain_pending_generic_doc_contracts(&mut self) {
        let items = core::mem::take(&mut self.pending_generic_doc_contracts);
        if items.is_empty() {
            return;
        }
        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        let saved_tenv = self.generic_type_env.clone();
        let saved_cenv = self.generic_const_env.clone();
        let saved_ctenv = self.generic_const_types.clone();

        for item in items {
            if self
                .unit_external_only
                .get(item.call_unit_idx)
                .copied()
                .unwrap_or(false)
            {
                continue;
            }
            self.cur_mod = item.inst_mod;
            self.cur_unit_idx = item.call_unit_idx;
            self.generic_type_env = item.tenv;
            self.generic_const_env = item.cenv;
            self.generic_const_types = item.ctenv;
            for clause in &item.docs.clauses {
                if clause.is_ensure {
                    continue;
                }
                let err_mark = self.errors.len();
                let val = self.eval_const_expr(&clause.cond);
                if self.errors.len() > err_mark {
                    self.errors.truncate(err_mark);
                }
                if let Some(cv) = val
                    && !super::const_is_truthy(&cv)
                {
                    let msg = match &clause.msg {
                        Some(m) => format!("Parameter(s) failed validation: {m}"),
                        None => format!(
                            "Parameter(s) failed validation: @require \"{}\"",
                            clause.cond_text
                        ),
                    };
                    self.err(item.call_span, msg);
                }
            }
        }

        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
        self.generic_type_env = saved_tenv;
        self.generic_const_env = saved_cenv;
        self.generic_const_types = saved_ctenv;
    }

    pub(crate) fn generic_module_has_methods(&self, base_mod: &str) -> bool {
        let Some(tmpl) = self.generic_templates.get(base_mod) else {
            return false;
        };
        tmpl.sections.iter().any(|(_, sec)| {
            sec.decls.iter().any(|d| match d {
                TopDecl::Fn(f) => f.receiver_type.is_some(),
                TopDecl::Macro(m) => m.receiver_type.is_some(),
                _ => false,
            })
        })
    }

    pub(crate) fn record_struct_generic_field_inst(
        &mut self,
        struct_tid: TypeId,
        ty_ast: &TypeExpr,
    ) {
        let mut stack = alloc::vec![ty_ast];
        while let Some(te) = stack.pop() {
            match &te.kind {
                TypeExprKind::Named { path, generic_args } if !generic_args.is_empty() => {
                    let gname = path.last().cloned().unwrap_or_default();
                    let has_methods = if path.len() == 1 {
                        self.find_generic_item_in_scope(&gname)
                            .and_then(|k| self.generic_items.get(&k))
                            .is_some_and(|t| !t.methods.is_empty())
                            || self.generic_templates.iter().any(|(mname, tmpl)| {
                                tmpl.sections
                                    .iter()
                                    .any(|(_, s)| super::section_defines_symbol(s, &gname))
                                    && self.generic_module_has_methods(mname)
                            })
                    } else {
                        let prefix = path[..path.len() - 1].join("::");
                        self.find_generic_item_qualified(&prefix, &gname)
                            .and_then(|k| self.generic_items.get(&k))
                            .is_some_and(|t| !t.methods.is_empty())
                            || self
                                .find_generic_template(&prefix)
                                .is_some_and(|m| self.generic_module_has_methods(&m))
                    };
                    if has_methods {
                        self.struct_generic_method_fields
                            .entry(struct_tid)
                            .or_default()
                            .push((gname, te.span));
                    }
                    for ga in generic_args {
                        if let crate::c3c::ast::GenericArg::Type(sub) = ga {
                            stack.push(sub);
                        }
                    }
                }
                TypeExprKind::Ptr(i)
                | TypeExprKind::Slice(i)
                | TypeExprKind::Array(i, _)
                | TypeExprKind::InferredArray(i)
                | TypeExprKind::Vector(i, _)
                | TypeExprKind::InferredVector(i)
                | TypeExprKind::Optional(i)
                | TypeExprKind::Simd(i) => stack.push(i),
                _ => {}
            }
        }
    }

    pub(crate) fn check_ct_expand_out_of_order_generics(&mut self) {
        let queried = core::mem::take(&mut self.ct_expand_queried_types);
        for tid in queried {
            if let Some(entries) = self.struct_generic_method_fields.get(&tid).cloned() {
                for (gname, sp) in entries {
                    self.err(
                        sp,
                        format!(
                            "Instantiation of the generic type '{gname}' happens before methods are registered, please try to rearrange the instantiation order."
                        ),
                    );
                }
            }
        }
    }

    pub(crate) fn validate_resolved_structs(&mut self, start_idx: usize) {
        let count = self.all_resolved_structs.len();
        let mut has_new_user_structs = false;
        let mut need_padding_sets = false;
        for idx in start_idx..count {
            let rec = &self.all_resolved_structs[idx];
            if self.validated_struct_tids.contains(&rec.tid)
                || self
                    .unit_external_only
                    .get(rec.uidx)
                    .copied()
                    .unwrap_or(false)
            {
                continue;
            }
            has_new_user_structs = true;
            if decl_may_use_padding_attrs(&rec.decl) {
                need_padding_sets = true;
            }
        }
        if !has_new_user_structs
            && self.pending_array_elem_checks.is_empty()
            && self.pending_vector_elem_checks.is_empty()
        {
            return;
        }
        if has_new_user_structs || !self.pending_array_elem_checks.is_empty() {
            self.recompute_struct_layout_sets(need_padding_sets);
        }
        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        let saved_tenv = self.generic_type_env.clone();
        let saved_cenv = self.generic_const_env.clone();
        let saved_ctenv = self.generic_const_types.clone();

        if has_new_user_structs {
            for idx in start_idx..count {
                if self
                    .unit_external_only
                    .get(self.all_resolved_structs[idx].uidx)
                    .copied()
                    .unwrap_or(false)
                {
                    continue;
                }
                let rec = self.all_resolved_structs[idx].clone();
                if !self.validated_struct_tids.insert(rec.tid) {
                    continue;
                }
                self.cur_mod = rec.mname.clone();
                self.cur_unit_idx = rec.uidx;
                self.generic_type_env = rec.generic_type_env;
                self.generic_const_env = rec.generic_const_env;
                self.generic_const_types = rec.generic_const_types;

                self.check_type_tag_self_ref(&rec.decl.name, &rec.decl.attrs);
                self.validate_one_struct_decl(rec.tid, &rec.decl);
            }
        }

        // Validate array/slice types formed over void/optional or structs containing flexible array members.
        let arr_checks = core::mem::take(&mut self.pending_array_elem_checks);
        for (uidx, elem_tid, span) in arr_checks {
            if self.has_unresolved_typedef(elem_tid) {
                self.pending_array_elem_checks.push((uidx, elem_tid, span));
                continue;
            }
            if !self.is_valid_array_or_slice_elem(elem_tid) {
                let prev_u = core::mem::replace(&mut self.cur_unit_idx, uidx);
                self.fatal_err(
                    span,
                    format!(
                        "You cannot form an array or slice with elements of type '{}'.",
                        self.types.type_name(elem_tid)
                    ),
                );
                self.cur_unit_idx = prev_u;
                continue;
            }
            if self.unit_external_only.get(uidx).copied().unwrap_or(false) {
                continue;
            }
            if self.type_contains_fam_struct(elem_tid) {
                let prev_u = core::mem::replace(&mut self.cur_unit_idx, uidx);
                self.err(
                    span,
                    "Arrays of structs with flexible array members is not allowed.",
                );
                self.cur_unit_idx = prev_u;
            }
        }
        let vec_checks = core::mem::take(&mut self.pending_vector_elem_checks);
        for (uidx, elem_tid, span) in vec_checks {
            if self.unresolved_typedef_ids.contains(&elem_tid) {
                self.pending_vector_elem_checks.push((uidx, elem_tid, span));
                continue;
            }
            if !self.is_valid_vector_elem(elem_tid) {
                let prev_u = core::mem::replace(&mut self.cur_unit_idx, uidx);
                self.fatal_err(
                    span,
                    format!(
                        "'{}' is not of a vectorizable type.",
                        self.types.type_name(elem_tid)
                    ),
                );
                self.cur_unit_idx = prev_u;
            }
        }

        self.generic_type_env = saved_tenv;
        self.generic_const_env = saved_cenv;
        self.generic_const_types = saved_ctenv;
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
    }

    fn type_contains_fam_struct(&self, mut tid: TypeId) -> bool {
        for _ in 0..16 {
            tid = self.types.unwrap_distinct(tid);
            if self.fam_struct_types.contains(&tid) {
                return true;
            }
            if let TypeKind::Array { elem, len } = self.types.get(tid).kind
                && len > 0
            {
                tid = elem;
            } else {
                return false;
            }
        }
        false
    }

    fn recompute_struct_layout_sets(&mut self, need_padding_sets: bool) {
        self.fam_struct_types.clear();
        for rec in &self.all_resolved_structs {
            if !rec.decl.is_union {
                for m in &rec.decl.members {
                    if let StructMember::Field { ty, .. } = m
                        && matches!(ty.kind, TypeExprKind::InferredArray(_))
                    {
                        self.fam_struct_types.insert(rec.tid);
                    }
                }
            }
        }
        if !self.fam_struct_types.is_empty() {
            for _ in 0..8 {
                let mut changed = false;
                for rec in &self.all_resolved_structs {
                    if rec.decl.is_union || self.fam_struct_types.contains(&rec.tid) {
                        continue;
                    }
                    if let TypeKind::Struct(ref sl) = self.types.get(rec.tid).kind
                        && let Some(last) = sl.fields.last()
                        && self
                            .fam_struct_types
                            .contains(&self.types.unwrap_distinct(last.ty))
                    {
                        self.fam_struct_types.insert(rec.tid);
                        changed = true;
                    }
                }
                if !changed {
                    break;
                }
            }
        }
        if !need_padding_sets {
            return;
        }
        self.nopadding_types.clear();
        self.padded_types.clear();

        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        let saved_tenv = self.generic_type_env.clone();
        let saved_cenv = self.generic_const_env.clone();
        let saved_ctenv = self.generic_const_types.clone();

        let recs = self.all_resolved_structs.clone();
        for rec in &recs {
            let exp = self.expand_attrs(&rec.decl.attrs);
            if has_attr(&exp, "nopadding") || has_attr(&exp, "compact") {
                self.nopadding_types.insert(rec.tid);
            }
        }
        for rec in &recs {
            self.cur_mod = rec.mname.clone();
            self.cur_unit_idx = rec.uidx;
            self.generic_type_env = rec.generic_type_env.clone();
            self.generic_const_env = rec.generic_const_env.clone();
            self.generic_const_types = rec.generic_const_types.clone();
            if self.member_list_has_direct_padding(
                &rec.decl.members,
                rec.decl.is_union,
                has_attr(&rec.decl.attrs, "packed"),
                &rec.decl.attrs,
                rec.decl.span,
            ) {
                self.padded_types.insert(rec.tid);
            }
        }
        for _ in 0..8 {
            let mut changed = false;
            for rec in &recs {
                if self.padded_types.contains(&rec.tid) {
                    continue;
                }
                if let TypeKind::Struct(ref sl) = self.types.get(rec.tid).kind
                    && sl.fields.iter().any(|f| self.type_has_any_padding(f.ty, 0))
                {
                    self.padded_types.insert(rec.tid);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }

        self.generic_type_env = saved_tenv;
        self.generic_const_env = saved_cenv;
        self.generic_const_types = saved_ctenv;
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
    }

    fn type_has_any_padding(&self, mut tid: TypeId, depth: u8) -> bool {
        if depth > 16 {
            return false;
        }
        for _ in 0..8 {
            if self.padded_types.contains(&tid) {
                return true;
            }
            match &self.types.get(tid).kind {
                TypeKind::Distinct { inner, .. } => tid = *inner,
                TypeKind::Array { elem, len } if *len > 0 => tid = *elem,
                TypeKind::Struct(sl) => {
                    return sl
                        .fields
                        .iter()
                        .any(|f| self.type_has_any_padding(f.ty, depth + 1));
                }
                _ => return false,
            }
        }
        false
    }

    fn member_list_has_direct_padding(
        &mut self,
        members: &[StructMember],
        is_union: bool,
        packed: bool,
        owner_attrs: &[Attribute],
        owner_span: Span,
    ) -> bool {
        let mut cur_off = 0u64;
        let mut max_size = 0u64;
        let mut max_align = 1u64;
        for m in members {
            match m {
                StructMember::Field {
                    ty,
                    names,
                    attrs,
                    span,
                    ..
                } => {
                    if !self.attrs_enabled(attrs) {
                        continue;
                    }
                    let err_mark = self.errors.len();
                    let fty = self.resolve_type(ty);
                    let mut fal = if packed { 1 } else { self.types.align_of(fty) };
                    if let Some(ea) = self.eval_align_attr(attrs, *span) {
                        fal = fal.max(ea);
                    }
                    self.errors.truncate(err_mark);
                    let fsz = self.types.size_of(fty);
                    max_align = max_align.max(fal);
                    for _ in names {
                        if is_union {
                            max_size = max_size.max(fsz);
                        } else {
                            let aligned = align_up(cur_off, fal);
                            if aligned > cur_off {
                                return true;
                            }
                            cur_off = aligned + fsz;
                            max_size = max_size.max(cur_off);
                        }
                    }
                }
                StructMember::AnonSub {
                    is_union: sub_u,
                    members: sub_m,
                    attrs,
                    span,
                    ..
                } => {
                    if !self.attrs_enabled(attrs) {
                        continue;
                    }
                    if self.member_list_has_direct_padding(sub_m, *sub_u, packed, attrs, *span) {
                        return true;
                    }
                    let (ssz, sal) = self.measure_sub_member_list(sub_m, *sub_u, packed);
                    let al = if packed { 1 } else { sal };
                    max_align = max_align.max(al);
                    let sub_final = align_up(ssz, al);
                    if !is_union {
                        let aligned = align_up(cur_off, al);
                        if aligned > cur_off {
                            return true;
                        }
                        cur_off = aligned + sub_final;
                        max_size = max_size.max(cur_off);
                    } else {
                        max_size = max_size.max(sub_final);
                    }
                }
                StructMember::BitstructInline {
                    backing,
                    attrs,
                    span,
                    ..
                } => {
                    if !self.attrs_enabled(attrs) {
                        continue;
                    }
                    let err_mark = self.errors.len();
                    let bty = self.resolve_type(backing);
                    let ea = self.eval_align_attr(attrs, *span);
                    self.errors.truncate(err_mark);
                    let bsz = self.types.size_of(bty);
                    let bal = if packed {
                        1
                    } else {
                        ea.unwrap_or_else(|| self.types.align_of(bty))
                    };
                    max_align = max_align.max(bal);
                    if !is_union {
                        let aligned = align_up(cur_off, bal);
                        if aligned > cur_off {
                            return true;
                        }
                        cur_off = aligned + bsz;
                        max_size = max_size.max(cur_off);
                    } else {
                        max_size = max_size.max(bsz);
                    }
                }
            }
        }
        let err_mark = self.errors.len();
        let explicit_align = self.eval_align_attr(owner_attrs, owner_span);
        self.errors.truncate(err_mark);
        if let Some(ea) = explicit_align {
            max_align = max_align.max(ea);
        }
        if !is_union {
            let final_size = if packed && explicit_align.is_none() {
                max_size
            } else {
                align_up(max_size, max_align)
            };
            if final_size > cur_off {
                return true;
            }
        }
        false
    }

    fn measure_sub_member_list(
        &mut self,
        members: &[StructMember],
        is_union: bool,
        packed: bool,
    ) -> (u64, u64) {
        let mut cur_off = 0u64;
        let mut max_size = 0u64;
        let mut max_align = 1u64;
        for m in members {
            match m {
                StructMember::Field {
                    ty,
                    names,
                    attrs,
                    span,
                    ..
                } => {
                    if !self.attrs_enabled(attrs) {
                        continue;
                    }
                    let err_mark = self.errors.len();
                    let fty = self.resolve_type(ty);
                    let mut fal = if packed { 1 } else { self.types.align_of(fty) };
                    if let Some(ea) = self.eval_align_attr(attrs, *span) {
                        fal = fal.max(ea);
                    }
                    self.errors.truncate(err_mark);
                    let fsz = self.types.size_of(fty);
                    max_align = max_align.max(fal);
                    for _ in names {
                        let off = if is_union {
                            0
                        } else {
                            let aligned = align_up(cur_off, fal);
                            cur_off = aligned + fsz;
                            aligned
                        };
                        max_size = max_size.max(off + fsz);
                    }
                }
                StructMember::AnonSub {
                    is_union: sub_u,
                    members: sub_m,
                    attrs,
                    ..
                } => {
                    if !self.attrs_enabled(attrs) {
                        continue;
                    }
                    let (ssz, sal) = self.measure_sub_member_list(sub_m, *sub_u, packed);
                    let al = if packed { 1 } else { sal };
                    max_align = max_align.max(al);
                    let sfinal = align_up(ssz, al);
                    let off = if is_union {
                        0
                    } else {
                        let aligned = align_up(cur_off, al);
                        cur_off = aligned + sfinal;
                        aligned
                    };
                    max_size = max_size.max(off + sfinal);
                }
                StructMember::BitstructInline {
                    backing,
                    attrs,
                    span,
                    ..
                } => {
                    if !self.attrs_enabled(attrs) {
                        continue;
                    }
                    let err_mark = self.errors.len();
                    let bty = self.resolve_type(backing);
                    let ea = self.eval_align_attr(attrs, *span);
                    self.errors.truncate(err_mark);
                    let bsz = self.types.size_of(bty);
                    let bal = if packed {
                        1
                    } else {
                        ea.unwrap_or_else(|| self.types.align_of(bty))
                    };
                    max_align = max_align.max(bal);
                    let off = if is_union {
                        0
                    } else {
                        let aligned = align_up(cur_off, bal);
                        cur_off = aligned + bsz;
                        aligned
                    };
                    max_size = max_size.max(off + bsz);
                }
            }
        }
        (max_size, max_align)
    }

    fn validate_one_struct_decl(&mut self, tid: TypeId, decl: &StructDecl) {
        if self.struct_has_value_cycle(tid) {
            self.err(
                decl.span,
                format!("Recursive definition of '{}'.", decl.name),
            );
            return;
        }
        let mut seen_names = BTreeSet::new();
        self.check_member_duplicates_and_empty(&decl.members, decl.span, &mut seen_names);

        if u128::from(self.types.size_of(tid)) > MAX_TYPE_BYTE_SIZE {
            self.err(decl.span, "Type size exceeds maximum allowed size.");
        }

        let exp_attrs = self.expand_attrs(&decl.attrs);
        let packed = has_attr(&exp_attrs, "packed");
        let is_compact = has_attr(&exp_attrs, "compact");
        let is_nopadding = is_compact || has_attr(&exp_attrs, "nopadding");

        self.validate_member_types_and_padding(
            &decl.members,
            decl.is_union,
            packed,
            is_nopadding,
            is_compact,
            &exp_attrs,
            decl.span,
        );
    }

    fn check_member_duplicates_and_empty(
        &mut self,
        members: &[StructMember],
        owner_span: Span,
        seen: &mut BTreeSet<String>,
    ) {
        let mut count = 0usize;
        for m in members {
            match m {
                StructMember::Field {
                    names, attrs, span, ..
                } => {
                    if !self.attrs_enabled(attrs) {
                        continue;
                    }
                    for n in names {
                        count += 1;
                        if !n.is_empty() && !seen.insert(n.clone()) {
                            self.err(*span, format!("Duplicate member '{n}'."));
                        }
                    }
                }
                StructMember::AnonSub {
                    name,
                    members: sub_m,
                    attrs,
                    span,
                    ..
                } => {
                    if !self.attrs_enabled(attrs) {
                        continue;
                    }
                    count += 1;
                    if let Some(sn) = name {
                        if !sn.is_empty() && !seen.insert(sn.clone()) {
                            self.err(*span, format!("Duplicate member '{sn}'."));
                        }
                        let mut sub_seen = BTreeSet::new();
                        self.check_member_duplicates_and_empty(sub_m, *span, &mut sub_seen);
                    } else {
                        self.check_member_duplicates_and_empty(sub_m, *span, seen);
                    }
                }
                StructMember::BitstructInline {
                    name,
                    fields: bf,
                    attrs,
                    span,
                    ..
                } => {
                    if !self.attrs_enabled(attrs) {
                        continue;
                    }
                    count += 1;
                    if let Some(bn) = name {
                        if !bn.is_empty() && !seen.insert(bn.clone()) {
                            self.err(*span, format!("Duplicate member '{bn}'."));
                        }
                        let mut sub_seen = BTreeSet::new();
                        for f in bf {
                            if !f.name.is_empty() && !sub_seen.insert(f.name.clone()) {
                                self.err(f.span, format!("Duplicate member '{}'.", f.name));
                            }
                        }
                    } else {
                        for f in bf {
                            if !f.name.is_empty() && !seen.insert(f.name.clone()) {
                                self.err(f.span, format!("Duplicate member '{}'.", f.name));
                            }
                        }
                    }
                }
            }
        }
        if count == 0 {
            self.err(
                owner_span,
                "Zero sized structs and unions are not permitted.",
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn validate_member_types_and_padding(
        &mut self,
        members: &[StructMember],
        is_union: bool,
        packed: bool,
        inherit_nopadding: bool,
        inherit_compact: bool,
        owner_attrs: &[Attribute],
        owner_span: Span,
    ) {
        let enabled: Vec<&StructMember> = members
            .iter()
            .filter(|m| match m {
                StructMember::Field { attrs, .. }
                | StructMember::AnonSub { attrs, .. }
                | StructMember::BitstructInline { attrs, .. } => self.attrs_enabled(attrs),
            })
            .collect();
        let total_enabled = enabled.len();
        let mut cur_off = 0u64;
        let mut max_size = 0u64;
        let mut max_align = 1u64;

        for (mi, m) in enabled.into_iter().enumerate() {
            let is_last_member = mi + 1 == total_enabled;
            match m {
                StructMember::Field {
                    ty,
                    names,
                    is_inline,
                    attrs,
                    span,
                } => {
                    let f_exp = self.expand_attrs(attrs);
                    if has_attr(&f_exp, "compact") {
                        self.err(*span, "'@compact' is not a valid member attribute.");
                    }
                    let field_nopadding = inherit_nopadding || has_attr(&f_exp, "nopadding");
                    if matches!(ty.kind, TypeExprKind::InferredVector(_)) {
                        self.err(*span, "Inferred vector types are not allowed as members.");
                        continue;
                    }
                    if matches!(ty.kind, TypeExprKind::InferredArray(_)) {
                        if is_union {
                            self.err(*span, "Flexible array members not allowed in unions.");
                        } else if !is_last_member || names.len() > 1 {
                            self.err(*span, "The flexible array member must be the last element.");
                        } else if total_enabled == 1 && names.len() == 1 {
                            self.err(
                                *span,
                                "The flexible array member cannot be the only element.",
                            );
                        }
                    }
                    let err_mark = self.errors.len();
                    let fty = self.resolve_type(ty);
                    let ea = self.eval_align_attr(&f_exp, *span);
                    self.errors.truncate(err_mark);
                    let u_fty = self.types.underlying_repr(fty);
                    if u_fty == TypeId::VOID || self.types.is_optional(fty) {
                        self.err(
                            *span,
                            format!(
                                "'{}' is not a valid member type.",
                                self.types.type_name(fty)
                            ),
                        );
                        continue;
                    }
                    if !matches!(ty.kind, TypeExprKind::InferredArray(_))
                        && self
                            .fam_struct_types
                            .contains(&self.types.unwrap_distinct(fty))
                    {
                        if is_union {
                            self.err(*span, "Flexible array members not allowed in unions.");
                        } else if !is_last_member || names.len() > 1 {
                            self.err(
                                *span,
                                "A struct member with a flexible array must be the last element.",
                            );
                        }
                    }
                    if self.type_contains_fam_struct_array(fty) {
                        self.err(
                            *span,
                            "Arrays of structs with flexible array members is not allowed.",
                        );
                    }
                    if *is_inline
                        && inherit_nopadding
                        && matches!(
                            self.types.get(self.types.unwrap_distinct(fty)).kind,
                            TypeKind::Struct(_)
                        )
                        && !self
                            .nopadding_types
                            .contains(&self.types.unwrap_distinct(fty))
                    {
                        self.err(
                            *span,
                            "An inlined struct or union type also requires the `@nopadding` attribute.",
                        );
                    }
                    if inherit_compact && !*is_inline && self.type_has_any_padding(fty, 0) {
                        self.err(
                            *span,
                            format!(
                                "'{}' has padding and cannot be used in a '@compact' type.",
                                self.types.type_name(fty)
                            ),
                        );
                    }
                    let fsz = self.types.size_of(fty);
                    let mut fal = if packed { 1 } else { self.types.align_of(fty) };
                    if let Some(a) = ea {
                        fal = fal.max(a);
                    }
                    max_align = max_align.max(fal);
                    for _ in names {
                        if is_union {
                            max_size = max_size.max(fsz);
                        } else {
                            let aligned = align_up(cur_off, fal);
                            if field_nopadding && aligned > cur_off {
                                let pad = aligned - cur_off;
                                self.err(
                                    *span,
                                    format!("{pad} bytes of padding would be added to align this member."),
                                );
                            }
                            cur_off = aligned + fsz;
                            max_size = max_size.max(cur_off);
                        }
                    }
                }
                StructMember::AnonSub {
                    is_union: sub_u,
                    members: sub_m,
                    attrs,
                    span,
                    ..
                } => {
                    let s_exp = self.expand_attrs(attrs);
                    if has_attr(&s_exp, "compact") {
                        self.err(*span, "'@compact' is not a valid member attribute.");
                    }
                    let sub_nopad = inherit_nopadding || has_attr(&s_exp, "nopadding");
                    let (ssz, sal) = self.measure_sub_member_list(sub_m, *sub_u, packed);
                    let al = if packed { 1 } else { sal };
                    max_align = max_align.max(al);
                    let sfinal = align_up(ssz, al);
                    if !is_union {
                        let aligned = align_up(cur_off, al);
                        if sub_nopad && aligned > cur_off {
                            let pad = aligned - cur_off;
                            self.err(
                                *span,
                                format!(
                                    "{pad} bytes of padding would be added to align this member."
                                ),
                            );
                        }
                        cur_off = aligned + sfinal;
                        max_size = max_size.max(cur_off);
                    } else {
                        max_size = max_size.max(sfinal);
                    }
                    self.validate_member_types_and_padding(
                        sub_m,
                        *sub_u,
                        packed,
                        sub_nopad,
                        inherit_compact,
                        &s_exp,
                        *span,
                    );
                }
                StructMember::BitstructInline {
                    backing,
                    fields: bfields,
                    attrs,
                    span,
                    ..
                } => {
                    let b_exp = self.expand_attrs(attrs);
                    if has_attr(&b_exp, "compact") {
                        self.err(*span, "'@compact' is not a valid member attribute.");
                    }
                    let b_nopad = inherit_nopadding || has_attr(&b_exp, "nopadding");
                    let err_mark = self.errors.len();
                    let bty = self.resolve_type(backing);
                    let ea = self.eval_align_attr(&b_exp, *span);
                    self.errors.truncate(err_mark);
                    if self.validate_bitstruct_backing(bty, backing.span) {
                        let resolved_bf = self.resolve_bitstruct_fields(bfields, bty);
                        self.validate_bitstruct_fields_rules(
                            bfields,
                            &resolved_bf,
                            has_attr(&b_exp, "overlap"),
                        );
                    }
                    let bsz = self.types.size_of(bty);
                    let bal = if packed {
                        1
                    } else {
                        ea.unwrap_or_else(|| self.types.align_of(bty))
                    };
                    max_align = max_align.max(bal);
                    if !is_union {
                        let aligned = align_up(cur_off, bal);
                        if b_nopad && aligned > cur_off {
                            let pad = aligned - cur_off;
                            self.err(
                                *span,
                                format!(
                                    "{pad} bytes of padding would be added to align this member."
                                ),
                            );
                        }
                        cur_off = aligned + bsz;
                        max_size = max_size.max(cur_off);
                    } else {
                        max_size = max_size.max(bsz);
                    }
                }
            }
        }
        let err_mark = self.errors.len();
        let explicit_align = self.eval_align_attr(owner_attrs, owner_span);
        self.errors.truncate(err_mark);
        if let Some(ea) = explicit_align {
            max_align = max_align.max(ea);
        }
        if !is_union && inherit_nopadding {
            let final_size = if packed && explicit_align.is_none() {
                max_size
            } else {
                align_up(max_size, max_align)
            };
            if final_size > cur_off {
                let pad = final_size - cur_off;
                self.err(
                    owner_span,
                    format!("{pad} bytes of padding would be added to the end of this struct."),
                );
            }
        }
    }

    fn type_contains_fam_struct_array(&self, mut tid: TypeId) -> bool {
        for _ in 0..8 {
            tid = self.types.unwrap_distinct(tid);
            if let TypeKind::Array { elem, len } = self.types.get(tid).kind
                && len > 0
            {
                return self.type_contains_fam_struct(elem);
            }
            return false;
        }
        false
    }

    fn struct_has_value_cycle(&self, root: TypeId) -> bool {
        let mut visited = BTreeSet::new();
        let mut stack = Vec::new();
        self.push_struct_value_deps(root, &mut stack);
        while let Some(cur) = stack.pop() {
            if cur == root {
                return true;
            }
            if !visited.insert(cur) {
                continue;
            }
            self.push_struct_value_deps(cur, &mut stack);
        }
        false
    }

    fn push_struct_value_deps(&self, tid: TypeId, out: &mut Vec<TypeId>) {
        match &self.types.get(tid).kind {
            TypeKind::Struct(sl) => {
                for f in &sl.fields {
                    out.push(f.ty);
                }
                if let Some((mname, _)) = sl.name.rsplit_once("::")
                    && self.generic_inst_mods.contains(mname)
                    && let Some(args) = self.generic_inst_args.get(mname)
                {
                    for cv in args {
                        if let ConstVal::Typeid(raw) = cv
                            && let Some(gtid) = self.find_type_by_stable_id(*raw)
                        {
                            self.push_fnptr_arg_deps(gtid, out);
                        }
                    }
                }
            }
            TypeKind::Distinct { inner, .. } | TypeKind::Optional(inner) => out.push(*inner),
            TypeKind::Array { elem, len } if *len > 0 => out.push(*elem),
            TypeKind::Vector { elem, .. } => out.push(*elem),
            _ => {}
        }
    }

    fn push_fnptr_arg_deps(&self, mut tid: TypeId, out: &mut Vec<TypeId>) {
        for _ in 0..8 {
            tid = self.types.unwrap_distinct(self.types.unwrap_optional(tid));
            if let TypeKind::FnPtr { ret, params, .. } = &self.types.get(tid).kind {
                let r = self.types.unwrap_optional(*ret);
                if !self.types.is_ptr(r) && !self.types.is_slice(r) {
                    out.push(r);
                }
                for &p in params {
                    let pu = self.types.unwrap_optional(p);
                    if !self.types.is_ptr(pu) && !self.types.is_slice(pu) {
                        out.push(pu);
                    }
                }
            }
            break;
        }
    }

    pub(crate) fn validate_bitstruct_backing(&mut self, backing: TypeId, span: Span) -> bool {
        let unw = self.types.unwrap_distinct(backing);
        let ok = self.types.is_int(unw)
            || matches!(
                self.types.get(unw).kind,
                TypeKind::Array { elem, len }
                    if len > 0 && self.types.unwrap_distinct(elem) == TypeId::CHAR
            );
        if !ok {
            self.err(
                span,
                format!(
                    "The type of the bitstruct cannot be '{}' but must be an integer or char array.",
                    self.types.type_name(backing)
                ),
            );
        }
        ok
    }

    pub(crate) fn validate_bitstruct_fields_rules(
        &mut self,
        raw: &[crate::c3c::ast::BitstructField],
        resolved: &[(String, TypeId, u32, u32)],
        allow_overlap: bool,
    ) {
        let has_ranged = raw.iter().any(|f| f.bit_lo.is_some());
        if has_ranged {
            for f in raw {
                if f.bit_lo.is_none() {
                    let msg = if raw.first().is_some_and(|first| first.bit_lo.is_none()) {
                        "Bitstruct mixes ranged and non-ranged members; add ranges to all other members."
                    } else {
                        "Bitstruct mixes ranged and non-ranged members; remove ranges from the other members."
                    };
                    if raw.first().is_some_and(|first| first.bit_lo.is_none()) {
                        if let Some(ranged_f) = raw.iter().find(|rf| rf.bit_lo.is_some()) {
                            self.err(ranged_f.span, msg);
                        } else {
                            self.err(f.span, msg);
                        }
                    } else {
                        self.err(f.span, msg);
                    }
                    return;
                }
            }
        }
        for f in raw {
            let fty = self.resolve_type(&f.ty);
            let u_fty = self.types.underlying_repr(fty);
            if f.bit_lo.is_some() && f.bit_hi.is_none() && u_fty != TypeId::BOOL {
                self.err(f.span, "Only booleans may use non-range indices.");
                continue;
            }
            if u_fty != TypeId::BOOL && !self.types.is_int(u_fty) {
                self.err(
                    f.span,
                    format!(
                        "'{}' is not supported in a bitstruct, only enums, booleans and integers may be used.",
                        self.types.type_name(fty)
                    ),
                );
            }
        }
        let mut seen_ranges: Vec<(u32, u32)> = Vec::new();
        for (i, (_, fty, lo, width)) in resolved.iter().enumerate() {
            let fspan = raw.get(i).map(|rf| rf.span).unwrap_or(Span::new(0, 0));
            let u_fty = self.types.underlying_repr(*fty);
            let max_bits = if u_fty == TypeId::BOOL {
                1u64
            } else {
                self.types.size_of(u_fty).saturating_mul(8)
            };
            if u64::from(*width) > max_bits {
                self.err(
                    fspan,
                    format!(
                        "The bit width of '{}' ({max_bits}) is less than the bit range width ({width}).",
                        self.types.type_name(*fty)
                    ),
                );
            }
            let hi = lo.saturating_add(width.saturating_sub(1));
            if !allow_overlap && *width > 0 {
                if seen_ranges
                    .iter()
                    .any(|&(plo, phi)| *lo <= phi && plo <= hi)
                {
                    self.err(fspan, "Overlapping members in bitstruct.");
                }
                seen_ranges.push((*lo, hi));
            }
        }
    }

    pub(crate) fn validate_enum_decl_rules(
        &mut self,
        tid: TypeId,
        decl: &EnumDecl,
        backing: TypeId,
    ) {
        self.check_type_tag_self_ref(&decl.name, &decl.attrs);
        if !decl.is_constset && decl.variants.is_empty() {
            self.err(decl.span, "An enum must have at least one value.");
        }
        if !decl.is_constset && !self.types.is_int(self.types.underlying_repr(backing)) {
            self.err(
                decl.backing.as_ref().map(|b| b.span).unwrap_or(decl.span),
                format!(
                    "The enum type must be an integer type not '{}'.",
                    self.types.type_name(backing)
                ),
            );
        }
        let mut seen_params = BTreeSet::new();
        for (pte, pname) in &decl.assoc_params {
            if !seen_params.insert(pname.clone()) {
                self.err(pte.span, format!("Duplicate parameter name '{pname}'."));
            }
            if matches!(
                pname.as_str(),
                "ordinal"
                    | "description"
                    | "nameof"
                    | "typeid"
                    | "values"
                    | "elements"
                    | "len"
                    | "names"
                    | "associated"
            ) {
                self.err(
                    pte.span,
                    format!("'{pname}' is not a valid parameter name for enums."),
                );
            }
            let pty = self.resolve_type(pte);
            if self.types.underlying_repr(pty) == TypeId::VOID || self.types.is_optional(pty) {
                self.err(
                    pte.span,
                    format!(
                        "An associated value must be a runtime type, not '{}'.",
                        self.types.type_name(pty)
                    ),
                );
            }
        }
        for (vi, v) in decl.variants.iter().enumerate() {
            if !decl.is_constset
                && self.types.is_int(self.types.underlying_repr(backing))
                && !super::validate_casts::signed_int_fits_type(
                    &self.types,
                    vi as i128,
                    self.types.underlying_repr(backing),
                )
            {
                self.err(
                    v.span,
                    format!(
                        "The enum value would implicitly be {vi} which does not fit in '{}'.",
                        self.types.type_name(backing)
                    ),
                );
                break;
            }
            if !decl.assoc_params.is_empty() {
                if v.assoc_values.len() > decl.assoc_params.len() {
                    self.err(
                        v.span,
                        format!(
                            "You're adding too many values, only {} associated values expected.",
                            decl.assoc_params.len()
                        ),
                    );
                } else if v.assoc_values.len() < decl.assoc_params.len() {
                    self.err(
                        v.span,
                        format!(
                            "Expected {} associated values for this enum value.",
                            decl.assoc_params.len()
                        ),
                    );
                }
            }
        }
        if decl.is_constset {
            self.validate_constset_cycles(tid, decl);
        }
    }

    fn validate_constset_cycles(&mut self, _tid: TypeId, decl: &EnumDecl) {
        let mut state = alloc::vec![0u8; decl.variants.len()];
        let name_to_idx: BTreeMap<&str, usize> = decl
            .variants
            .iter()
            .enumerate()
            .map(|(i, v)| (v.name.as_str(), i))
            .collect();
        for i in 0..decl.variants.len() {
            if state[i] == 0
                && let Some(cycle_idx) =
                    check_constset_variant_cycle(i, decl, &name_to_idx, &mut state)
            {
                let v = &decl.variants[cycle_idx];
                let is_direct_self = v
                    .value
                    .as_ref()
                    .is_some_and(|e| expr_mentions_variant_name(e, &v.name, &decl.name));
                if is_direct_self {
                    self.err(v.span, "Recursive resolution of expression.");
                } else {
                    self.err(
                        v.span,
                        "Unable to properly resolve constset value, this can sometimes happen in recursive definitions.",
                    );
                }
                return;
            }
        }
    }

    pub(crate) fn check_receiver_method_and_operator_rules(
        &mut self,
        recv: TypeId,
        method_name: &str,
        attrs: &[Attribute],
        span: Span,
    ) {
        if self.in_defined_probe
            || self
                .unit_external_only
                .get(self.cur_unit_idx)
                .copied()
                .unwrap_or(false)
        {
            return;
        }
        match &self.types.get(recv).kind.clone() {
            TypeKind::Bitstruct(bl) => {
                if !method_name.starts_with("__macop_")
                    && bl.fields.iter().any(|(fname, ..)| fname == method_name)
                {
                    self.err(
                        span,
                        format!(
                            "'{}' already has a field with the same name '{method_name}'.",
                            self.types.type_name(recv)
                        ),
                    );
                }
                for a in attrs {
                    if matches!(a.name.as_str(), "operator" | "operator_s" | "operator_r")
                        && let Some(op_s) = a.args.first().and_then(expr_str_lit)
                        && matches!(op_s, "&" | "|" | "^" | "~" | "&=" | "|=" | "^=")
                    {
                        self.err(
                            a.span,
                            format!("Bitstructs do not support overloading '{op_s}'."),
                        );
                    }
                }
            }
            TypeKind::Enum(_) => {
                for a in attrs {
                    if matches!(a.name.as_str(), "operator" | "operator_s" | "operator_r")
                        && let Some(op_s) = a.args.first().and_then(expr_str_lit)
                    {
                        if op_s == "len" {
                            self.err(
                                a.span,
                                "Enums already have a .len property, you can't use '@operator(len)' on them.",
                            );
                        } else if matches!(op_s, "==" | "!=" | "<") {
                            self.err(
                                a.span,
                                format!("Enums do not support overloading the '{op_s}' operator."),
                            );
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Validate vector swizzle designator contiguity.
    pub(crate) fn validate_init_list_designators(&mut self, elems: &[InitElem], target_ty: TypeId) {
        let base = self.types.unwrap_distinct(target_ty);
        if let Some((_, vlen)) = self.types.vector_info(base) {
            for el in elems {
                if let Some(Designator::Field(ref name)) = el.designator {
                    self.validate_vector_swizzle_designator(name, vlen, el.span);
                } else if let Some(Designator::FieldEval(ref fe)) = el.designator
                    && let Some(name) = self.eval_const_str_name(fe)
                {
                    self.validate_vector_swizzle_designator(&name, vlen, el.span);
                }
            }
        }
    }

    fn validate_vector_swizzle_designator(&mut self, name: &str, vlen: u64, span: Span) {
        let Some(lanes) = parse_vector_init_swizzle(name) else {
            self.err(span, format!("Invalid vector component '.{name}'."));
            return;
        };
        if lanes.iter().any(|&l| u64::from(l) >= vlen) {
            self.err(
                span,
                format!("Vector component '.{name}' exceeds vector width {vlen}."),
            );
            return;
        }
        for pair in lanes.windows(2) {
            if pair[1] != pair[0] + 1 {
                self.err(
                    span,
                    format!(
                        "Vector initializer swizzle '.{name}' must have contiguous ascending lanes."
                    ),
                );
                return;
            }
        }
    }
}

pub(crate) fn parse_vector_init_swizzle(name: &str) -> Option<Vec<u32>> {
    if name.is_empty() || name.len() > 4 {
        return None;
    }
    let set_xyzw = name.chars().all(|c| matches!(c, 'x' | 'y' | 'z' | 'w'));
    let set_rgba = name.chars().all(|c| matches!(c, 'r' | 'g' | 'b' | 'a'));
    if !set_xyzw && !set_rgba {
        return None;
    }
    Some(
        name.chars()
            .map(|c| match c {
                'x' | 'r' => 0,
                'y' | 'g' => 1,
                'z' | 'b' => 2,
                _ => 3,
            })
            .collect(),
    )
}

fn decl_attrs_of(d: &TopDecl) -> &[Attribute] {
    match d {
        TopDecl::Struct(s) => &s.attrs,
        TopDecl::Enum(e) => &e.attrs,
        TopDecl::Bitstruct(b) => &b.attrs,
        TopDecl::Typedef(t) => &t.attrs,
        TopDecl::Alias(a) => &a.attrs,
        TopDecl::Interface(i) => &i.attrs,
        TopDecl::Fn(f) => &f.attrs,
        TopDecl::Macro(m) => &m.attrs,
        TopDecl::Const(c) => &c.attrs,
        _ => &[],
    }
}

fn expr_str_lit(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::StringLit(b) => core::str::from_utf8(b).ok(),
        _ => None,
    }
}

fn expr_refs_type_self(e: &Expr, tname: &str) -> bool {
    match &e.kind {
        ExprKind::Ident(n) => n == tname,
        ExprKind::Path { segments, .. } => segments.first().is_some_and(|s| s == tname),
        ExprKind::Field { base, .. } | ExprKind::FieldEval { base, .. } => {
            expr_refs_type_self(base, tname)
        }
        ExprKind::TypeProp { ty, .. } | ExprKind::TypePropEval { ty, .. } => {
            type_expr_refs_self(ty, tname)
        }
        ExprKind::Call { callee, args, .. } => {
            expr_refs_type_self(callee, tname)
                || args.iter().any(|a| expr_refs_type_self(&a.value, tname))
        }
        ExprKind::Unary { expr: sub, .. } | ExprKind::Cast { expr: sub, .. } => {
            expr_refs_type_self(sub, tname)
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            expr_refs_type_self(lhs, tname) || expr_refs_type_self(rhs, tname)
        }
        _ => false,
    }
}

fn type_expr_refs_self(te: &TypeExpr, tname: &str) -> bool {
    match &te.kind {
        TypeExprKind::Named { path, .. } => path.len() == 1 && path[0] == tname,
        TypeExprKind::Ptr(i)
        | TypeExprKind::Slice(i)
        | TypeExprKind::Array(i, _)
        | TypeExprKind::InferredArray(i)
        | TypeExprKind::Vector(i, _)
        | TypeExprKind::InferredVector(i)
        | TypeExprKind::Optional(i)
        | TypeExprKind::Simd(i) => type_expr_refs_self(i, tname),
        _ => false,
    }
}

fn check_constset_variant_cycle(
    idx: usize,
    decl: &EnumDecl,
    name_to_idx: &BTreeMap<&str, usize>,
    state: &mut [u8],
) -> Option<usize> {
    state[idx] = 1;
    let mut deps = Vec::new();
    if let Some(ref ve) = decl.variants[idx].value {
        collect_constset_variant_deps(ve, &decl.name, name_to_idx, &mut deps);
    } else if idx > 0 {
        deps.push(idx - 1);
    }
    for d in deps {
        if state[d] == 1 {
            return Some(idx);
        }
        if state[d] == 0
            && let Some(c) = check_constset_variant_cycle(d, decl, name_to_idx, state)
        {
            return Some(c);
        }
    }
    state[idx] = 2;
    None
}

fn collect_constset_variant_deps(
    e: &Expr,
    enum_name: &str,
    name_to_idx: &BTreeMap<&str, usize>,
    out: &mut Vec<usize>,
) {
    match &e.kind {
        ExprKind::Ident(n) => {
            if let Some(&i) = name_to_idx.get(n.as_str()) {
                out.push(i);
            }
        }
        ExprKind::Field { base, name } => {
            if let ExprKind::Ident(bn) = &base.kind
                && bn == enum_name
                && let Some(&i) = name_to_idx.get(name.as_str())
            {
                out.push(i);
                return;
            }
            collect_constset_variant_deps(base, enum_name, name_to_idx, out);
        }
        ExprKind::TypeProp { ty, prop } => {
            if let TypeExprKind::Named { path, .. } = &ty.kind
                && path.last().is_some_and(|s| s == enum_name)
                && let Some(&i) = name_to_idx.get(prop.as_str())
            {
                out.push(i);
            }
        }
        ExprKind::Unary { expr: sub, .. } | ExprKind::Cast { expr: sub, .. } => {
            collect_constset_variant_deps(sub, enum_name, name_to_idx, out);
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            collect_constset_variant_deps(lhs, enum_name, name_to_idx, out);
            collect_constset_variant_deps(rhs, enum_name, name_to_idx, out);
        }
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            collect_constset_variant_deps(cond, enum_name, name_to_idx, out);
            collect_constset_variant_deps(then_expr, enum_name, name_to_idx, out);
            collect_constset_variant_deps(else_expr, enum_name, name_to_idx, out);
        }
        _ => {}
    }
}

fn expr_mentions_variant_name(e: &Expr, vname: &str, enum_name: &str) -> bool {
    let mut map = BTreeMap::new();
    map.insert(vname, 0usize);
    let mut out = Vec::new();
    collect_constset_variant_deps(e, enum_name, &map, &mut out);
    !out.is_empty()
}

#[allow(dead_code)]
fn _keep_section_type(_: &ModuleSection) {}

fn attrs_may_use_padding(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.name == "nopadding"
            || a.name == "compact"
            || a.name
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase())
    })
}

fn members_may_use_padding(members: &[StructMember]) -> bool {
    members.iter().any(|m| match m {
        StructMember::Field { attrs, .. } | StructMember::BitstructInline { attrs, .. } => {
            attrs_may_use_padding(attrs)
        }
        StructMember::AnonSub { attrs, members, .. } => {
            attrs_may_use_padding(attrs) || members_may_use_padding(members)
        }
    })
}

fn decl_may_use_padding_attrs(decl: &StructDecl) -> bool {
    attrs_may_use_padding(&decl.attrs) || members_may_use_padding(&decl.members)
}
