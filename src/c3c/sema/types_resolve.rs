//! Type resolution, struct/enum/bitstruct layout, and coercion rules for C3.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Analyzer, has_attr};
use crate::c3c::ast::{
    BitstructDecl, EnumDecl, PrimType, StructDecl, StructMember, TypeExpr, TypeExprKind,
};
use crate::c3c::hir::{C3Builtin, TypedExpr, TypedExprKind, TypedStmt, TypedStmtKind};
use crate::c3c::span::Span;
use crate::c3c::types::{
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
                self.types.make_ptr(e)
            }
            TypeExprKind::Slice(inner) => {
                let e = self.resolve_type(inner);
                self.types.make_slice(e)
            }
            TypeExprKind::Array(inner, len_expr) => {
                let e = self.resolve_type(inner);
                let len = self
                    .eval_const_int(len_expr)
                    .map(|n| n.max(0) as u64)
                    .unwrap_or_else(|| {
                        self.err(len_expr.span, "array length must be a constant integer");
                        0
                    });
                self.types.make_array(e, len)
            }
            TypeExprKind::InferredArray(inner) => {
                let e = self.resolve_type(inner);
                self.types.make_array(e, 0)
            }
            TypeExprKind::Vector(inner, len_expr) => {
                let e = self.resolve_type(inner);
                let len = self
                    .eval_const_int(len_expr)
                    .map(|n| n.max(1) as u64)
                    .unwrap_or(1);
                self.types.make_vector(e, len)
            }
            TypeExprKind::InferredVector(inner) => {
                let e = self.resolve_type(inner);
                self.types.make_vector(e, 0)
            }
            TypeExprKind::Optional(inner) => {
                let e = self.resolve_type(inner);
                self.types.make_optional(e)
            }
            TypeExprKind::FnPtr {
                ret,
                params,
                variadic,
            } => {
                let r = self.resolve_type(ret);
                let ps: Vec<TypeId> = params.iter().map(|p| self.resolve_type(p)).collect();
                self.types.make_fn_ptr(r, ps, *variadic)
            }
            TypeExprKind::Typeof(e) => {
                let typed = self.check_expr(e, None);
                typed.ty
            }
            TypeExprKind::EvalType(e) => {
                if let Some(ConstVal::String(bytes)) = self.eval_const_expr(e)
                    && let Ok(name) = core::str::from_utf8(&bytes)
                {
                    return self.resolve_type_by_name(name.trim(), te.span);
                }
                self.err(te.span, "$evaltype requires a compile-time string");
                TypeId::INT
            }
            TypeExprKind::CtTypefrom(e) => {
                match self.eval_const_expr(e) {
                    Some(ConstVal::Typeid(raw_id)) => {
                        if let Some(tid) = self.find_type_by_stable_id(raw_id) {
                            return tid;
                        }
                        self.err(te.span, "$typefrom: unknown typeid");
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
                    "$typefrom requires a compile-time typeid or type name",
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
        generic_args: &[crate::c3c::ast::GenericArg],
        span: Span,
    ) -> TypeId {
        if path.len() == 1 {
            let name = &path[0];
            if let Some(&tid) = self.ct_type_env.get(name) {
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
            if let Some((owner, tid)) = self.lookup_type_in_scope_with_mod(name) {
                self.check_visibility(&owner, name, span);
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
        if self
            .generic_items
            .contains_key(&(self.cur_mod.clone(), String::from(item_name)))
        {
            return Some((self.cur_mod.clone(), String::from(item_name)));
        }
        if let Some(m) = self.modules.get(&self.cur_mod) {
            for imp in &m.imports {
                if self
                    .generic_items
                    .contains_key(&(imp.clone(), String::from(item_name)))
                {
                    return Some((imp.clone(), String::from(item_name)));
                }
            }
        }
        if let Some(owner) = self.builtin_generic_items.get(item_name) {
            return Some((owner.clone(), String::from(item_name)));
        }
        None
    }

    pub(crate) fn find_generic_item_qualified(
        &self,
        prefix: &str,
        item_name: &str,
    ) -> Option<(String, String)> {
        if self
            .generic_items
            .contains_key(&(String::from(prefix), String::from(item_name)))
        {
            return Some((String::from(prefix), String::from(item_name)));
        }
        let suffix = format!("::{prefix}");
        for (mname, iname) in self.generic_items.keys() {
            if iname == item_name && mname.ends_with(&suffix) {
                return Some((mname.clone(), iname.clone()));
            }
        }
        None
    }

    fn resolve_generic_type(
        &mut self,
        tname: &str,
        generic_args: &[crate::c3c::ast::GenericArg],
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
                    && tmpl.sections.iter().any(|(_, sec)| {
                        sec.generic_params.len() == generic_args.len()
                            && sec.decls.iter().any(|d| match d {
                                crate::c3c::ast::TopDecl::Struct(s) => s.name == tname,
                                crate::c3c::ast::TopDecl::Alias(a) => a.name == tname,
                                crate::c3c::ast::TopDecl::Typedef(t) => t.name == tname,
                                crate::c3c::ast::TopDecl::Enum(e) => e.name == tname,
                                crate::c3c::ast::TopDecl::Interface(i) => i.name == tname,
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

    pub(crate) fn find_generic_template(&self, prefix: &str) -> Option<String> {
        if self.generic_templates.contains_key(prefix) {
            return Some(String::from(prefix));
        }
        let suffix = format!("::{prefix}");
        self.generic_templates
            .keys()
            .find(|k| k.ends_with(&suffix))
            .cloned()
    }

    pub(crate) fn lookup_type_in_scope(&self, name: &str) -> Option<TypeId> {
        self.lookup_type_in_scope_with_mod(name).map(|(_, t)| t)
    }

    pub(crate) fn lookup_type_in_scope_with_mod(&self, name: &str) -> Option<(String, TypeId)> {
        let mut fallback: Option<(String, TypeId)> = None;
        let eff_unit = self.eff_unit_idx();
        if let Some(m) = self.modules.get(&self.cur_mod) {
            if let Some(&tid) = m.local_types.get(&(eff_unit, String::from(name))) {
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
                    if self.is_item_accessible(imp, name) {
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
        mod_prefix: &str,
        name: &str,
    ) -> Option<(String, TypeId)> {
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
        if let Some(&tid) = self.modules.get(mod_prefix).and_then(|m| m.types.get(name)) {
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

    pub(crate) fn finish_struct_layout(&mut self, mname: &str, tid: TypeId, decl: &StructDecl) {
        let packed = has_attr(&decl.attrs, "packed");
        let explicit_align = self.eval_align_attr(&decl.attrs, decl.span);
        let mut field_tag_lists = Vec::new();
        let (fields, size, mut align) =
            self.layout_member_list(&decl.members, decl.is_union, packed, &mut field_tag_lists);
        for (i, tags) in field_tag_lists.into_iter().enumerate() {
            if !tags.is_empty() {
                self.field_tags.insert((tid, i), tags);
            }
        }
        if let Some(ea) = explicit_align {
            align = align.max(ea);
        }
        let final_size = if packed { size } else { align_up(size, align) };
        self.types.finish_struct(
            tid,
            StructLayout {
                name: format!("{mname}::{}", decl.name),
                is_union: decl.is_union,
                packed,
                fields,
                size: final_size,
                align,
            },
        );
    }

    fn collect_tag_attrs(
        &mut self,
        attrs: &[crate::c3c::ast::Attribute],
    ) -> Vec<crate::c3c::ast::Attribute> {
        if attrs.is_empty() {
            return Vec::new();
        }
        self.expand_attrs(attrs)
            .into_iter()
            .filter(|a| a.name == "tag")
            .collect()
    }

    fn layout_member_list(
        &mut self,
        members: &[StructMember],
        is_union: bool,
        packed: bool,
        field_tags_out: &mut Vec<Vec<crate::c3c::ast::Attribute>>,
    ) -> (Vec<FieldLayout>, u64, u64) {
        let mut fields = Vec::new();
        let mut cur_off = 0u64;
        let mut max_size = 0u64;
        let mut max_align = 1u64;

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
                    let fsz = self.types.size_of(fty);
                    let mut fal = if packed { 1 } else { self.types.align_of(fty) };
                    if let Some(ea) = self.eval_align_attr(attrs, *span) {
                        fal = fal.max(ea);
                    }
                    max_align = max_align.max(fal);
                    let ftags = self.collect_tag_attrs(attrs);
                    for fname in names {
                        let off = if is_union {
                            0
                        } else {
                            let aligned = align_up(cur_off, fal);
                            cur_off = aligned + fsz;
                            aligned
                        };
                        max_size = max_size.max(off + fsz);
                        fields.push(FieldLayout {
                            name: fname.clone(),
                            ty: fty,
                            offset: off,
                            is_inline: *is_inline,
                            bitfield: None,
                        });
                        field_tags_out.push(ftags.clone());
                    }
                }
                StructMember::AnonSub {
                    is_union: sub_u,
                    name,
                    members: sub_m,
                    attrs,
                    ..
                } => {
                    if !self.attrs_enabled(attrs) {
                        continue;
                    }
                    let mut sub_tags = Vec::new();
                    let (sub_fields, ssz, sal) =
                        self.layout_member_list(sub_m, *sub_u, packed, &mut sub_tags);
                    let al = if packed { 1 } else { sal };
                    max_align = max_align.max(al);
                    let base_off = if is_union {
                        0
                    } else {
                        let aligned = align_up(cur_off, al);
                        cur_off = aligned + ssz;
                        aligned
                    };
                    max_size = max_size.max(base_off + ssz);
                    if let Some(sub_name) = name {
                        let sub_tid =
                            self.types
                                .alloc_struct_placeholder(sub_name.clone(), *sub_u, packed);
                        for (si, st) in sub_tags.into_iter().enumerate() {
                            if !st.is_empty() {
                                self.field_tags.insert((sub_tid, si), st);
                            }
                        }
                        self.types.finish_struct(
                            sub_tid,
                            StructLayout {
                                name: sub_name.clone(),
                                is_union: *sub_u,
                                packed,
                                fields: sub_fields,
                                size: align_up(ssz, al),
                                align: al,
                            },
                        );
                        fields.push(FieldLayout {
                            name: sub_name.clone(),
                            ty: sub_tid,
                            offset: base_off,
                            is_inline: false,
                            bitfield: None,
                        });
                        field_tags_out.push(self.collect_tag_attrs(attrs));
                    } else {
                        for (mut sf, st) in sub_fields.into_iter().zip(sub_tags) {
                            sf.offset += base_off;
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
                    let bsz = self.types.size_of(bty);
                    let explicit_align = self.eval_align_attr(attrs, *bspan);
                    let is_be = has_attr(attrs, "bigendian");
                    let bal = if packed {
                        1
                    } else {
                        explicit_align.unwrap_or_else(|| self.types.align_of(bty))
                    };
                    max_align = max_align.max(bal);
                    let base_off = if is_union {
                        0
                    } else {
                        let aligned = align_up(cur_off, bal);
                        cur_off = aligned + bsz;
                        aligned
                    };
                    max_size = max_size.max(base_off + bsz);
                    if let Some(bname) = name {
                        let bfl = self.resolve_bitstruct_fields(bfields, bty);
                        let btid = self.types.add_bitstruct(
                            BitstructLayout {
                                name: bname.clone(),
                                backing: bty,
                                fields: bfl,
                                is_bigendian: is_be,
                            },
                            explicit_align,
                        );
                        fields.push(FieldLayout {
                            name: bname.clone(),
                            ty: btid,
                            offset: base_off,
                            is_inline: false,
                            bitfield: None,
                        });
                        field_tags_out.push(self.collect_tag_attrs(attrs));
                    } else {
                        let bfl = self.resolve_bitstruct_fields(bfields, bty);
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
                            field_tags_out.push(Vec::new());
                        }
                    }
                }
            }
        }
        (fields, max_size, max_align)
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
                self.eval_const_int(ve).unwrap_or(next_val)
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
        let bsz = self.types.size_of(backing);
        let bal = self.types.align_of(backing);
        self.types.entries[tid.index()] = crate::c3c::types::TypeEntry {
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

    pub(crate) fn finish_enum_layout(&mut self, mname: &str, tid: TypeId, decl: &EnumDecl) {
        let backing = decl
            .backing
            .as_ref()
            .map(|t| self.resolve_type(t))
            .unwrap_or(TypeId::INT);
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
        for v in &decl.variants {
            let (val, const_value) = if decl.is_constset && backing_is_bitstruct {
                if let Some(ref ve) = v.value
                    && let Some(raw) = self.eval_const_for_type(ve, backing)
                {
                    if let ConstVal::Bytes(ref bytes) = raw
                        && self.types.is_int(backing)
                        && bytes.len() <= 16
                    {
                        let mut acc = 0u128;
                        for (bi, &byte) in bytes.iter().enumerate() {
                            acc |= u128::from(byte) << (bi * 8);
                        }
                        (acc as i128, None)
                    } else {
                        (next_val, Some(raw))
                    }
                } else {
                    let val = v
                        .value
                        .as_ref()
                        .and_then(|ve| self.eval_const_int(ve))
                        .unwrap_or(next_val);
                    (val, None)
                }
            } else if decl.is_constset && !self.types.is_int(backing) {
                let cv = v.value.as_ref().and_then(|ve| {
                    let raw = self.eval_const_for_type(ve, backing)?;
                    if let ConstVal::List(ref items) = raw
                        && let Some(elem_ty) = self.types.slice_elem(backing)
                        && let Some(gid) = self.alloc_const_slice_backing(items, elem_ty)
                    {
                        return Some(ConstVal::GlobalSlice {
                            gid: gid.0,
                            len: items.len() as u64,
                        });
                    }
                    Some(raw)
                });
                (next_val, cv)
            } else {
                let val = if let Some(ref ve) = v.value {
                    self.eval_const_int(ve).unwrap_or(next_val)
                } else {
                    next_val
                };
                (val, None)
            };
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
                    if let Some(&(_, aty)) = assoc_fields.get(ai) {
                        let raw = self
                            .eval_const_for_type(ae, aty)
                            .unwrap_or(ConstVal::Int(0));
                        if let ConstVal::List(ref items) = raw
                            && let Some(elem_ty) = self.types.slice_elem(aty)
                            && let Some(gid) = self.alloc_const_slice_backing(items, elem_ty)
                        {
                            return ConstVal::GlobalSlice {
                                gid: gid.0,
                                len: items.len() as u64,
                            };
                        }
                        raw
                    } else {
                        self.eval_const_expr(ae).unwrap_or(ConstVal::Int(0))
                    }
                })
                .collect();
            variants.push(EnumVariantLayout {
                name: v.name.clone(),
                value: val,
                const_value,
                assoc_values,
            });
            // Expose enum variants in const table for `Enum.VARIANT` or unqualified lookup if needed.
        }
        let bsz = self.types.size_of(backing);
        let bal = self.types.align_of(backing);
        self.types.entries[tid.index()] = crate::c3c::types::TypeEntry {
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

    fn resolve_bitstruct_fields(
        &mut self,
        raw: &[crate::c3c::ast::BitstructField],
        backing: TypeId,
    ) -> Vec<(String, TypeId, u32, u32)> {
        let backing_bits = self.types.size_of(backing).saturating_mul(8);
        let mut fields = Vec::new();
        let mut next_bit: u32 = 0;
        for f in raw {
            let fty = self.resolve_type(&f.ty);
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
        let backing = self.resolve_type(&bs.backing);
        let fields = self.resolve_bitstruct_fields(&bs.fields, backing);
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

    /// Canonical C3 arithmetic promotion (`cast_numeric_arithmetic_promotion`):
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
            use crate::c3c::float16::FloatKind;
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
    pub(crate) fn coerce_expr(&mut self, expr: TypedExpr, target_ty: TypeId) -> TypedExpr {
        if expr.ty == target_ty || target_ty == TypeId::VOID {
            return expr;
        }
        let span = expr.span;

        // Diverging expressions (`BAD~!`, `unreachable()`, `$$trap()`, `@noreturn` calls, macro rethrow)
        // coerce to any target type.
        let is_diverging = expr.ty == TypeId::VOID
            && match &expr.kind {
                TypedExprKind::Rethrow(_)
                | TypedExprKind::Builtin {
                    kind: C3Builtin::Trap,
                    ..
                } => true,
                TypedExprKind::Call {
                    callee:
                        crate::c3c::hir::Callee::Direct(fn_id) | crate::c3c::hir::Callee::Extern(fn_id),
                    ..
                } => self
                    .fn_sigs
                    .get(fn_id.0 as usize)
                    .is_some_and(|s| s.is_noreturn),
                TypedExprKind::BlockExpr { stmts, value: None } => {
                    stmts.iter().any(|s| self.stmt_always_exits(s, None))
                }
                _ => false,
            };
        if is_diverging {
            if self.types.is_aggregate(target_ty) {
                let dummy = self.alloc_local(String::from("__c3_diverge"), target_ty, false);
                return TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![
                            crate::c3c::hir::TypedStmt {
                                kind: crate::c3c::hir::TypedStmtKind::Expr(expr),
                                span,
                            },
                            crate::c3c::hir::TypedStmt {
                                kind: crate::c3c::hir::TypedStmtKind::VarInit {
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
            return TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![crate::c3c::hir::TypedStmt {
                        kind: crate::c3c::hir::TypedStmtKind::Expr(expr),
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
            };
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
            let inner = self.types.unwrap_optional(target_ty);
            if expr.ty == TypeId::FAULT {
                return TypedExpr {
                    kind: TypedExprKind::OptionalErr(Box::new(expr)),
                    ty: target_ty,
                    span,
                };
            }
            let inner_expr = self.coerce_expr(expr, inner);
            return TypedExpr {
                kind: TypedExprKind::OptionalOk(Box::new(inner_expr)),
                ty: target_ty,
                span,
            };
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
                },
                ty: target_ty,
                span,
            };
        }

        // Vector <-> fixed-size Array of identical length & element representation, or `bool[<N>]` -> `Int[<N>]`.
        if let (Some((fe, fl)), Some((te, tl))) = (
            self.types.vector_info(expr.ty),
            self.types.array_info(target_ty),
        ) && fl == tl
            && self.types.underlying_repr(fe) == self.types.underlying_repr(te)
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
        if let (Some((fe, fl)), Some((te, tl))) = (
            self.types.array_info(expr.ty),
            self.types.vector_info(target_ty),
        ) && fl == tl
            && self.types.underlying_repr(fe) == self.types.underlying_repr(te)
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
        if let (Some(fe), Some((te, _))) = (
            self.types.slice_elem(expr.ty),
            self.types.vector_info(target_ty),
        ) && (self.types.underlying_repr(fe) == self.types.underlying_repr(te)
            || self.can_implicitly_convert(fe, te))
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
                    self.types.type_name(expr.ty),
                    self.types.type_name(target_ty)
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

        // Fixed array `T[N]` (or vector `T[<N>]`) -> slice `T[]` (canonical C3 `RVASL`).
        if let Some(slice_elem) = self.types.slice_elem(target_ty)
            && let Some((arr_elem, len)) = self
                .types
                .array_info(expr.ty)
                .or_else(|| self.types.vector_info(expr.ty))
            && self.types.underlying_repr(arr_elem) == self.types.underlying_repr(slice_elem)
        {
            return self.coerce_seq_to_slice(expr, slice_elem, len, target_ty, span);
        }

        // Pointer to fixed array `T[N]*` -> slice `T[]`
        if let Some(slice_elem) = self.types.slice_elem(target_ty)
            && let Some(pe) = self.types.ptr_elem(expr.ty)
            && let Some((arr_elem, len)) = self.types.array_info(pe)
            && self.types.underlying_repr(arr_elem) == self.types.underlying_repr(slice_elem)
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

        // Pointer `T*` -> `any` or `Interface` (`{ ptr, T.typeid }`)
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

        // `Interface` -> `any` (identical 16-byte `{ void* ptr, typeid type }` layout)
        if target_ty == TypeId::ANY && self.types.is_interface(expr.ty) {
            return TypedExpr {
                kind: TypedExprKind::Cast {
                    from: expr.ty,
                    to: TypeId::ANY,
                    expr: Box::new(expr),
                },
                ty: TypeId::ANY,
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

        // Vector -> Vector element-wise conversion (same lane count)
        if let (Some((_, l1)), Some((_, l2))) = (
            self.types.vector_info(expr.ty),
            self.types.vector_info(target_ty),
        ) && l1 == l2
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

        // Pointer to derived struct `Child*` -> `Parent*` via `inline` field upcast.
        if let (Some(c_elem), Some(p_elem)) =
            (self.types.ptr_elem(expr.ty), self.types.ptr_elem(target_ty))
            && let Some(off) = self.types.inline_substruct_offset(c_elem, p_elem)
        {
            return self.coerce_ptr_inline_upcast(expr, target_ty, off, span);
        }

        // Numeric / pointer / bool / inline-distinct conversions.
        let from = expr.ty;
        if self.can_implicitly_convert(from, target_ty) {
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
        self.err(
            span,
            format!(
                "cannot implicitly convert `{}` to `{}`",
                self.types.type_name(from),
                self.types.type_name(target_ty)
            ),
        );
        expr
    }

    fn coerce_seq_to_slice(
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
                op: crate::c3c::ast::BinaryOp::Eq,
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
                        op: crate::c3c::ast::BinaryOp::Add,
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

    /// Canonical C3 boolean condition conversion (`if`, `while`, `for`, `?:`, `!`, `&&`, `||`).
    /// Uses explicit-to-bool semantics so distinct typedefs over pointers/scalars (e.g. `ObjId`)
    /// work directly in conditions, matching canonical `c3c`'s `cast_explicit(cond, type_bool)`.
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
        if depth >= 32 {
            return false;
        }
        if from == to || self.types.is_inline_distinct_subtype(from, to) {
            return true;
        }
        if self.find_inline_struct_offset(from, to).is_some() {
            return true;
        }
        if let (Some((fe, fl)), Some((te, tl))) =
            (self.types.vector_info(from), self.types.array_info(to))
            && fl == tl
            && self.types.underlying_repr(fe) == self.types.underlying_repr(te)
        {
            return true;
        }
        if let (Some((fe, fl)), Some((te, tl))) =
            (self.types.array_info(from), self.types.vector_info(to))
            && fl == tl
            && self.types.underlying_repr(fe) == self.types.underlying_repr(te)
        {
            return true;
        }
        if let (Some(fe), Some((te, _))) = (self.types.slice_elem(from), self.types.vector_info(to))
            && (self.types.underlying_repr(fe) == self.types.underlying_repr(te)
                || self.can_implicitly_convert_rec(fe, te, depth + 1))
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
        // Fixed array `T[N]` / vector `T[<N>]` -> slice `T[]`.
        if let Some(se) = self.types.slice_elem(to)
            && let Some((ae, _)) = self
                .types
                .array_info(from)
                .or_else(|| self.types.vector_info(from))
            && self.types.underlying_repr(ae) == self.types.underlying_repr(se)
        {
            return true;
        }
        // Unwrap only `inline` distinct on the source (`typedef Foo = inline int;` -> `int`).
        // Converting `int -> Foo` still requires an explicit cast (untyped literals use `expected`).
        let uf = self.types.unwrap_inline_distinct(from);
        let ut = to;
        if uf == ut {
            return true;
        }
        // Enums / bitstructs only match themselves or their explicit cast target (or bool in conditions),
        // except `constset : inline T` / `enum : inline T` which implicitly converts to its backing type.
        if let TypeKind::Enum(ref el) = self.types.get(uf).kind {
            if el.is_inline_backing && self.can_implicitly_convert_rec(el.backing, ut, depth + 1) {
                return true;
            }
            return self.types.is_bool(ut);
        }
        if matches!(self.types.get(uf).kind, TypeKind::Bitstruct(_))
            || matches!(
                self.types.get(ut).kind,
                TypeKind::Enum(_) | TypeKind::Bitstruct(_)
            )
        {
            return self.types.is_bool(ut);
        }
        // Integer <-> Integer, Integer -> Float, Integer/Float/Ptr/Fault/Typeid -> Bool.
        if (self.types.is_int(uf) || self.types.is_bool(uf))
            && (self.types.is_int(ut) || self.types.is_float(ut) || self.types.is_bool(ut))
        {
            return true;
        }
        if self.types.is_float(uf) && (self.types.is_float(ut) || self.types.is_bool(ut)) {
            return true;
        }
        if matches!(self.types.get(uf).kind, TypeKind::Fault | TypeKind::Typeid)
            && self.types.is_bool(ut)
        {
            return true;
        }
        // Pointer conversions: `void*` <-> `T*`, `T[N]*` -> `T*`, same pointee, or `Ptr -> bool`.
        if let (Some(pe_f), Some(pe_t)) = (self.types.ptr_elem(uf), self.types.ptr_elem(ut)) {
            if pe_f == pe_t
                || pe_f == TypeId::VOID
                || pe_t == TypeId::VOID
                || self.types.unwrap_inline_distinct(pe_f) == pe_t
            {
                return true;
            }
            if let Some((arr_elem, _)) = self.types.array_info(pe_f)
                && (arr_elem == pe_t || self.types.unwrap_inline_distinct(arr_elem) == pe_t)
            {
                return true;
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
        if self.types.is_interface(uf) && ut == TypeId::ANY {
            return true;
        }
        if self.types.is_ptr(uf) && self.types.is_bool(ut) {
            return true;
        }
        if (self.types.is_slice(uf) || uf == TypeId::ANY || self.types.is_interface(uf))
            && self.types.is_bool(ut)
        {
            return true;
        }
        // Canonical C3: `T[] -> void*`, `T[] -> T*`, `T[] -> T[N]*`, `void[] <-> T[]`, `any -> void*`, `Interface -> void*`.
        if let Some(se) = self.types.slice_elem(uf)
            && let Some(pe) = self.types.ptr_elem(ut)
            && (pe == TypeId::VOID
                || pe == se
                || self.types.unwrap_inline_distinct(se) == pe
                || self.types.array_info(pe).is_some_and(|(ae, _)| ae == se))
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
            return ut == TypeId::VOID_PTR || self.types.is_bool(ut);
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

    /// Find the nearest common `inline` distinct ancestor of `a` and `b` (canonical C3:
    /// `typedef Foo = inline int; typedef Bar = inline Foo; typedef Baz = inline Foo;`
    /// -> `(Baz)1 + (Bar)1` has type `Foo`; `(Other2)1 + (Def)1` falls back to `int`).
    pub(crate) fn find_common_inline_distinct(&self, a: TypeId, b: TypeId) -> Option<TypeId> {
        let mut chain_a = Vec::new();
        let mut cur = a;
        for _ in 0..32 {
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
        for _ in 0..32 {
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
