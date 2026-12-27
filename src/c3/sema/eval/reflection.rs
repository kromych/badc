//! Compile-time reflection on types, members, and symbols.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Analyzer, ConstVal, Expr, ExprKind, TypeId, TypeKind, is_member_path};

impl Analyzer {
    /// Direct member paths such as `Foo.a.b` take only nested members.
    /// Reflected members additionally expose their properties.
    pub(crate) fn eval_member_access(
        &mut self,
        base: &Expr,
        owner_ty: TypeId,
        field_idx: u32,
        name: &str,
    ) -> Option<ConstVal> {
        let direct = is_member_path(base);
        if !direct && let Some(value) = self.eval_member_prop(owner_ty, field_idx, name) {
            return Some(value);
        }
        let Some(ConstVal::Typeid(raw)) = self.eval_member_prop(owner_ty, field_idx, "type") else {
            return None;
        };
        let fty = self.find_type_by_stable_id(raw)?;
        let member = self.resolve_type_member_const(fty, name);
        if direct {
            member.filter(|v| matches!(v, ConstVal::Member { .. }))
        } else {
            member.or_else(|| self.eval_type_prop_const(fty, name))
        }
    }

    pub(crate) fn eval_member_prop(
        &mut self,
        owner_ty: TypeId,
        field_idx: u32,
        prop: &str,
    ) -> Option<ConstVal> {
        if !self.require_layout(owner_ty) {
            return None;
        }
        let unw = self.types.unwrap_distinct(owner_ty);
        if prop == "default_value" {
            let fid = *self.fn_type_origin.get(&owner_ty)?;
            let sig = self.fn_sigs[fid.0 as usize].clone();
            let ps = sig.params.get(field_idx as usize)?;
            let def = ps.default.as_ref()?;
            let saved = core::mem::replace(&mut self.cur_mod, sig.module);
            let cv = self
                .eval_const_for_type(def, ps.ty)
                .or_else(|| self.eval_const_expr(def));
            self.cur_mod = saved;
            return cv;
        }
        if prop == "tags" {
            let owner = self.field_tag_owner(owner_ty, field_idx);
            return Some(self.tag_keys(&owner.tags));
        }
        let (fname, fty, offset, bit_info, is_nested, is_anonymous): (
            String,
            TypeId,
            u64,
            Option<(u32, u32)>,
            bool,
            bool,
        ) = match &self.types.get(unw).kind {
            TypeKind::Struct(sl) => {
                if (field_idx & 0x8000_0000) == 0
                    && let Some(dm) = self
                        .struct_direct_members
                        .get(&unw)
                        .and_then(|v| v.get(field_idx as usize))
                {
                    (
                        dm.name.clone(),
                        dm.ty,
                        dm.offset,
                        None,
                        dm.is_nested,
                        dm.is_anonymous,
                    )
                } else {
                    let flat = (field_idx & 0x7FFF_FFFF) as usize;
                    let f = sl.fields.get(flat)?;
                    let bf = f.bitfield.map(|b| (b.bit_lo, b.bit_width));
                    (f.name.clone(), f.ty, f.offset, bf, false, false)
                }
            }
            TypeKind::Bitstruct(bl) => {
                let (n, t, lo, w) = bl.fields.get(field_idx as usize)?;
                (
                    n.clone(),
                    *t,
                    u64::from(*lo / 8),
                    Some((*lo, *w)),
                    false,
                    false,
                )
            }
            TypeKind::Enum(el) => {
                let (n, t) = el.assoc_fields.get(field_idx as usize)?;
                (n.clone(), *t, 0, None, false, false)
            }
            TypeKind::FnPtr { params, .. } => {
                let pty = *params.get(field_idx as usize)?;
                let pname = if let Some(&fid) = self.fn_type_origin.get(&owner_ty) {
                    self.fn_sigs[fid.0 as usize]
                        .params
                        .get(field_idx as usize)
                        .and_then(|p| p.name.clone())
                        .unwrap_or_default()
                } else {
                    self.fn_type_param_names
                        .get(&owner_ty)
                        .or_else(|| self.fn_type_param_names.get(&unw))
                        .and_then(|v| v.get(field_idx as usize))
                        .cloned()
                        .unwrap_or_default()
                };
                (pname, pty, 0, None, false, false)
            }
            _ => return None,
        };
        match prop {
            "name" => Some(ConstVal::String(fname.into_bytes())),
            "type" | "typeid" => Some(ConstVal::Typeid(self.types.stable_typeid(fty))),
            "offset" => Some(ConstVal::Uint(u128::from(offset))),
            "bitoffset" => {
                let (lo, _) = bit_info?;
                Some(ConstVal::Int(i128::from(lo)))
            }
            "bitsize" => {
                let (_, w) = bit_info?;
                Some(ConstVal::Int(i128::from(w)))
            }
            "size" => Some(ConstVal::Uint(u128::from(self.types.size_of(fty)))),
            "alignment" => Some(ConstVal::Uint(u128::from(self.types.align_of(fty)))),
            "kind" => self.eval_type_prop_const(fty, "kind"),
            "is_nested" => Some(ConstVal::Bool(is_nested)),
            "is_anonymous" => Some(ConstVal::Bool(is_anonymous)),
            "members" => self.eval_type_prop_const(fty, "members"),
            _ => None,
        }
    }

    pub(crate) fn canonical_type_qname(&self, tid: TypeId) -> String {
        if tid == TypeId::CT_UNTYPED_LIST {
            return String::from("untypedlist");
        }
        let full = self.types.type_name(tid);
        if let Some((mod_part, short)) = full.rsplit_once("::")
            && let Some((origin_mod, _)) = self.generic_inst_origin.get(mod_part)
            && let Some(gargs) = self.generic_inst_args.get(mod_part)
        {
            let mut arg_strs = Vec::with_capacity(gargs.len());
            for &(ty, ref arg) in gargs {
                let flat = self.types.unwrap_distinct(ty);
                let value = match arg {
                    ConstVal::Typeid(_) => self.canonical_type_short_name(ty),
                    _ if flat != ty => format!(
                        "({}){}",
                        self.canonical_type_short_name(ty),
                        self.ct_text(ty, arg)
                    ),
                    _ if matches!(&self.types.get(flat).kind, TypeKind::Enum(e) if !e.is_constset) =>
                    {
                        format!(
                            "{}.{}",
                            self.canonical_type_short_name(ty),
                            self.ct_text(ty, arg)
                        )
                    }
                    ConstVal::Int(n) => format!("{n}"),
                    ConstVal::Uint(n) => format!("{n}"),
                    _ => self.ct_text(ty, arg),
                };
                arg_strs.push(value);
            }
            let (head, tail) = match short.find('.') {
                Some(pos) => (&short[..pos], &short[pos..]),
                None => (short, ""),
            };
            return format!("{origin_mod}::{head}{{{}}}{tail}", arg_strs.join(", "));
        }
        full
    }

    pub(crate) fn canonical_type_short_name(&self, tid: TypeId) -> String {
        let q = self.canonical_type_qname(tid);
        String::from(q.rsplit("::").next().unwrap_or(&q))
    }

    pub(crate) fn canonical_type_cname(&self, tid: TypeId) -> String {
        if let Some(n) = self.type_extern(tid) {
            return n;
        }
        let q = self.canonical_type_qname(tid);
        if let Some(rest) = q.strip_prefix("std::core::builtin::") {
            return String::from(rest);
        }
        q.replace("::", ".")
    }

    pub(crate) fn eval_type_prop_const(&mut self, tid: TypeId, prop: &str) -> Option<ConstVal> {
        if tid.is_ct_only()
            && !matches!(prop, "kind" | "qname")
            && !(tid.has_typeid() && matches!(prop, "typeid" | "name"))
        {
            return None;
        }
        if matches!(prop, "size" | "alignment" | "members") && !self.require_layout(tid) {
            return None;
        }
        let unw = self.types.unwrap_distinct(tid);
        match prop {
            "cname"
                if matches!(
                    self.types.get(tid).kind,
                    TypeKind::Void
                        | TypeKind::Bool
                        | TypeKind::Int { .. }
                        | TypeKind::Float { .. }
                        | TypeKind::Fault
                        | TypeKind::Typeid
                        | TypeKind::Any
                        | TypeKind::FnPtr { .. }
                        | TypeKind::Interface(_)
                ) =>
            {
                None
            }
            "is_anonymous" | "is_nested"
                if !matches!(
                    self.types.get(unw).kind,
                    TypeKind::Struct(_) | TypeKind::Bitstruct(_)
                ) =>
            {
                None
            }
            "size" => Some(ConstVal::Int(i128::from(self.types.size_of(tid)))),
            "alignment" => Some(ConstVal::Int(i128::from(self.types.align_of(tid)))),
            "typeid" | "type" => Some(ConstVal::Typeid(self.types.stable_typeid(tid))),
            "param_struct" => {
                let stid = self.get_or_build_param_struct_for_type(tid)?;
                Some(ConstVal::Typeid(self.types.stable_typeid(stid)))
            }
            "tags" => {
                if !matches!(
                    self.types.get(tid).kind,
                    TypeKind::Struct(_)
                        | TypeKind::Bitstruct(_)
                        | TypeKind::Enum(_)
                        | TypeKind::Distinct { .. }
                        | TypeKind::Interface(_)
                ) {
                    return None;
                }
                let owner = self.type_tag_owner(tid);
                Some(self.tag_keys(&owner.tags))
            }
            "params" => match &self.types.get(unw).kind {
                TypeKind::FnPtr { params, .. } => Some(ConstVal::List(
                    (0..params.len())
                        .map(|i| ConstVal::Member {
                            owner_ty: tid,
                            field_idx: i as u32,
                        })
                        .collect(),
                )),
                _ => None,
            },
            "returns" => match &self.types.get(unw).kind {
                TypeKind::FnPtr { ret, .. } => {
                    Some(ConstVal::Typeid(self.types.stable_typeid(*ret)))
                }
                _ => None,
            },
            "parent" => {
                let parent = self.types.direct_inline_parent(tid).unwrap_or(TypeId::VOID);
                Some(ConstVal::Typeid(self.types.stable_typeid(parent)))
            }
            "methods" => {
                let names = self.method_order.get(&tid).cloned().unwrap_or_default();
                Some(ConstVal::List(
                    names
                        .into_iter()
                        .map(|n| ConstVal::String(n.into_bytes()))
                        .collect(),
                ))
            }
            "inner" => match &self.types.get(tid).kind {
                TypeKind::Distinct { inner, .. }
                | TypeKind::Ptr(inner)
                | TypeKind::Slice(inner)
                | TypeKind::Optional(inner)
                | TypeKind::Array { elem: inner, .. }
                | TypeKind::Vector { elem: inner, .. } => {
                    Some(ConstVal::Typeid(self.types.stable_typeid(*inner)))
                }
                TypeKind::Enum(e) => Some(ConstVal::Typeid(self.types.stable_typeid(e.backing))),
                TypeKind::Bitstruct(b) => {
                    Some(ConstVal::Typeid(self.types.stable_typeid(b.backing)))
                }
                _ => None,
            },
            "len" => match &self.types.get(unw).kind {
                TypeKind::Enum(e) => Some(ConstVal::Uint(e.variants.len() as u128)),
                TypeKind::Array { len, .. } | TypeKind::Vector { len, .. } => {
                    Some(ConstVal::Uint(u128::from(*len)))
                }
                _ => None,
            },
            "values" => match &self.types.get(unw).kind {
                TypeKind::Enum(e) => Some(ConstVal::List(
                    e.variants.iter().map(|v| ConstVal::Int(v.value)).collect(),
                )),
                _ => None,
            },
            "members" => match &self.types.get(unw).kind {
                TypeKind::Struct(sl) => {
                    let count = self
                        .struct_direct_members
                        .get(&unw)
                        .map_or(sl.fields.len(), Vec::len);
                    Some(ConstVal::List(
                        (0..count)
                            .map(|i| ConstVal::Member {
                                owner_ty: unw,
                                field_idx: i as u32,
                            })
                            .collect(),
                    ))
                }
                TypeKind::Bitstruct(bl) => Some(ConstVal::List(
                    (0..bl.fields.len())
                        .map(|i| ConstVal::Member {
                            owner_ty: unw,
                            field_idx: i as u32,
                        })
                        .collect(),
                )),
                TypeKind::Enum(el) => Some(ConstVal::List(
                    (0..el.assoc_fields.len())
                        .map(|i| ConstVal::Member {
                            owner_ty: unw,
                            field_idx: i as u32,
                        })
                        .collect(),
                )),
                _ => None,
            },
            "names" => match &self.types.get(unw).kind {
                TypeKind::Enum(e) => Some(ConstVal::List(
                    e.variants
                        .iter()
                        .map(|v| ConstVal::String(v.name.as_bytes().to_vec()))
                        .collect(),
                )),
                _ => None,
            },
            "inf" => match self.types.get(self.types.underlying_repr(tid)).kind {
                TypeKind::Float { .. } => Some(ConstVal::Float(f64::INFINITY)),
                _ => None,
            },
            "nan" => match self.types.get(self.types.underlying_repr(tid)).kind {
                TypeKind::Float { .. } => Some(ConstVal::Float(f64::NAN)),
                _ => None,
            },
            "qname" => Some(ConstVal::String(
                self.canonical_type_qname(tid).into_bytes(),
            )),
            "name" => Some(ConstVal::String(
                self.canonical_type_short_name(tid).into_bytes(),
            )),
            "cname" => Some(ConstVal::String(
                self.canonical_type_cname(tid).into_bytes(),
            )),
            "is_anonymous" => Some(ConstVal::Bool(self.anon_sub_types.contains(&unw))),
            "is_nested" => Some(ConstVal::Bool(false)),
            "generic_args" => {
                let full = self.types.type_name(tid);
                let args = full
                    .rsplit_once("::")
                    .and_then(|(module, _)| self.generic_inst_args.get(module));
                Some(ConstVal::List(
                    args.into_iter().flatten().map(|(_, v)| v.clone()).collect(),
                ))
            }
            "generic_qname" => {
                let full = self.types.type_name(tid);
                if let Some((module, short)) = full.rsplit_once("::")
                    && let Some((origin_mod, _)) = self.generic_inst_origin.get(module)
                {
                    let head = short.split('.').next().unwrap_or(short);
                    Some(ConstVal::String(
                        format!("{origin_mod}::{head}").into_bytes(),
                    ))
                } else {
                    Some(ConstVal::String(Vec::new()))
                }
            }
            "kind" => Some(ConstVal::Int(self.canonical_type_kind(tid))),
            // The predicate itself exists, but only a call supplies a value.
            "is_generic" => self.in_defined_probe.then_some(ConstVal::Bool(false)),
            "is_ordered" => Some(ConstVal::Bool(self.type_is_ordered(tid))),
            "has_equals" => Some(ConstVal::Bool(self.type_has_equals(tid))),
            "min" | "max" if matches!(&self.types.get(unw).kind, TypeKind::Enum(e) if !e.is_constset) => {
                None
            }
            "min" => self.type_min_val(unw),
            "max" => self.type_max_val(unw),
            _ => self.eval_type_access_const(tid, prop),
        }
    }

    /// `Type.name` as a constant: an enum constant or a member reference.
    pub(crate) fn eval_type_access_const(&mut self, tid: TypeId, name: &str) -> Option<ConstVal> {
        let unw = self.types.unwrap_distinct(tid);
        if let TypeKind::Enum(e) = &self.types.get(unw).kind
            && let Some(idx) = e.variants.iter().position(|v| v.name == name)
        {
            let v = &e.variants[idx];
            let cv = v.const_value.clone().unwrap_or(ConstVal::Int(v.value));
            self.note_enum_member_read(unw, idx);
            return Some(cv);
        }
        self.resolve_type_member_const(tid, name)
    }

    pub(crate) fn type_is_generic_of(&self, tid: TypeId, template_name: Option<&str>) -> bool {
        let full = self.types.type_name(tid);
        let Some((mod_part, short)) = full.rsplit_once("::") else {
            return false;
        };
        if !self.generic_inst_mods.contains(mod_part) {
            return false;
        }
        match template_name {
            None => true,
            Some(want) => short == want,
        }
    }

    pub(crate) fn type_is_ordered(&self, mut tid: TypeId) -> bool {
        for _ in 0..self.types.len() {
            match self.types.get(tid).kind {
                TypeKind::Int { .. }
                | TypeKind::Float { .. }
                | TypeKind::Bool
                | TypeKind::Ptr(_)
                | TypeKind::Enum(_)
                | TypeKind::Bitstruct(_)
                | TypeKind::Fault
                | TypeKind::Typeid
                | TypeKind::Any
                | TypeKind::Interface(_)
                | TypeKind::FnPtr { .. }
                | TypeKind::Vector { .. } => return true,
                TypeKind::Struct(_) => {
                    return self
                        .find_operator_matching(
                            tid,
                            crate::c3::sema::OperatorKind::Lt,
                            Some(tid),
                            false,
                        )
                        .is_some();
                }
                TypeKind::Distinct {
                    inner, is_inline, ..
                } => {
                    if self
                        .find_operator_matching(
                            tid,
                            crate::c3::sema::OperatorKind::Lt,
                            Some(tid),
                            false,
                        )
                        .is_some()
                    {
                        return true;
                    }
                    if is_inline {
                        tid = inner;
                    } else {
                        return false;
                    }
                }
                TypeKind::Slice(elem) | TypeKind::Array { elem, .. } => {
                    tid = elem;
                }
                _ => return false,
            }
        }
        false
    }

    pub(crate) fn type_has_equals(&self, mut tid: TypeId) -> bool {
        for _ in 0..self.types.len() {
            match self.types.get(tid).kind {
                TypeKind::Int { .. }
                | TypeKind::Float { .. }
                | TypeKind::Bool
                | TypeKind::Ptr(_)
                | TypeKind::Enum(_)
                | TypeKind::Bitstruct(_)
                | TypeKind::Fault
                | TypeKind::Typeid
                | TypeKind::Any
                | TypeKind::Interface(_)
                | TypeKind::FnPtr { .. }
                | TypeKind::Vector { .. } => return true,
                TypeKind::Struct(_) => {
                    return self
                        .find_operator_matching(
                            tid,
                            crate::c3::sema::OperatorKind::Eq,
                            Some(tid),
                            false,
                        )
                        .is_some();
                }
                TypeKind::Distinct {
                    inner, is_inline, ..
                } => {
                    if self
                        .find_operator_matching(
                            tid,
                            crate::c3::sema::OperatorKind::Eq,
                            Some(tid),
                            false,
                        )
                        .is_some()
                    {
                        return true;
                    }
                    if is_inline {
                        tid = inner;
                    } else {
                        return false;
                    }
                }
                TypeKind::Slice(elem) | TypeKind::Array { elem, .. } => {
                    tid = elem;
                }
                _ => return false,
            }
        }
        false
    }

    /// Type properties and runtime typeids share the same representation.
    /// Without the core enum c3c exposes its unsigned byte backing type.
    pub(crate) fn type_kind_type(&self) -> TypeId {
        self.lookup_type_qualified_with_mod("std::core::types", "TypeKind")
            .map_or(TypeId::CHAR, |(_, ty)| ty)
    }

    pub(crate) fn canonical_type_kind(&self, tid: TypeId) -> i128 {
        if tid == TypeId::CT_UNTYPED_LIST {
            return 21;
        }
        match &self.types.get(tid).kind {
            TypeKind::Void => 0,
            TypeKind::Bool => 1,
            TypeKind::Int { signed: true, .. } => 2,
            TypeKind::Int { signed: false, .. } => 3,
            TypeKind::Float { .. } => 4,
            TypeKind::Typeid => 5,
            TypeKind::Fault => 6,
            TypeKind::Any => 7,
            TypeKind::Enum(e) => {
                if e.is_constset {
                    9
                } else {
                    8
                }
            }
            TypeKind::Struct(s) => {
                if s.is_union {
                    11
                } else {
                    10
                }
            }
            TypeKind::Bitstruct(_) => 12,
            TypeKind::FnPtr { .. } => 13,
            TypeKind::Optional(_) => 14,
            TypeKind::Array { .. } => 15,
            TypeKind::Slice(_) => 16,
            TypeKind::Vector { .. } => 17,
            TypeKind::Distinct { .. } => 18,
            TypeKind::Ptr(_) => 19,
            TypeKind::Interface(_) => 20,
        }
    }

    fn type_min_val(&self, tid: TypeId) -> Option<ConstVal> {
        match self.types.get(self.types.underlying_repr(tid)).kind {
            TypeKind::Int {
                bits,
                signed: false,
            } => {
                let _ = bits;
                Some(ConstVal::Uint(0))
            }
            TypeKind::Int { bits, signed: true } => {
                let min = if bits == 128 {
                    i128::MIN
                } else {
                    -(1i128 << (bits - 1))
                };
                Some(ConstVal::Int(min))
            }
            TypeKind::Float {
                bits: 16,
                bfloat: false,
            } => Some(ConstVal::Float(-65504.0)),
            TypeKind::Float {
                bits: 16,
                bfloat: true,
            } => Some(ConstVal::Float(f64::from(f32::from_bits(0xff7f_0000)))),
            TypeKind::Float { bits: 32, .. } => Some(ConstVal::Float(f64::from(f32::MIN))),
            TypeKind::Float { bits: 64, .. } => Some(ConstVal::Float(f64::MIN)),
            _ => None,
        }
    }

    fn type_max_val(&self, tid: TypeId) -> Option<ConstVal> {
        match self.types.get(self.types.underlying_repr(tid)).kind {
            TypeKind::Int {
                bits,
                signed: false,
            } => {
                let max = if bits == 128 {
                    u128::MAX
                } else {
                    (1u128 << bits) - 1
                };
                Some(ConstVal::Uint(max))
            }
            TypeKind::Int { bits, signed: true } => {
                let max = if bits == 128 {
                    i128::MAX
                } else {
                    (1i128 << (bits - 1)) - 1
                };
                Some(ConstVal::Int(max))
            }
            TypeKind::Float {
                bits: 16,
                bfloat: false,
            } => Some(ConstVal::Float(65504.0)),
            TypeKind::Float {
                bits: 16,
                bfloat: true,
            } => Some(ConstVal::Float(f64::from(f32::from_bits(0x7f7f_0000)))),
            TypeKind::Float { bits: 32, .. } => Some(ConstVal::Float(f64::from(f32::MAX))),
            TypeKind::Float { bits: 64, .. } => Some(ConstVal::Float(f64::MAX)),
            _ => None,
        }
    }

    pub(in crate::c3::sema) fn is_stable_typeid_subtype_of(
        &self,
        sub_raw: u64,
        base_raw: u64,
    ) -> bool {
        if sub_raw == base_raw {
            return true;
        }
        let Some(mut cur) = self.find_type_by_stable_id(sub_raw) else {
            return false;
        };
        let Some(base) = self.find_type_by_stable_id(base_raw) else {
            return false;
        };
        for _ in 0..self.types.len() {
            if cur == base {
                return true;
            }
            if let Some(parent) = self.types.direct_inline_parent(cur) {
                cur = parent;
            } else {
                break;
            }
        }
        false
    }

    pub(crate) fn eval_reflect_prop(&mut self, arg: &Expr, prop: &str) -> Option<ConstVal> {
        if let ExprKind::CtVaarg(index) = &arg.kind {
            return self
                .with_vaarg(index, arg.span, |this, source| {
                    // A type passed as an argument is a typeid value.
                    // Measure that value, not the type it denotes.
                    if matches!(prop, "size" | "alignment")
                        && this.try_resolve_expr_as_type_id(source).is_some()
                    {
                        return this.eval_type_prop_const(TypeId::TYPEID, prop);
                    }
                    this.eval_reflect_prop(source, prop)
                })
                .flatten();
        }
        // `kind` belongs to types and typeids. A reflected expression does
        // not expose it, even if the underlying value has a known type.
        if prop == "kind" {
            return None;
        }
        // Reflection measures the storage of a value or a member. A type
        // expression has none; its layout is queried with Type::size.
        if matches!(prop, "size" | "alignment") && self.try_resolve_expr_as_type_id(arg).is_some() {
            return None;
        }
        if let ExprKind::CtEval(inner) = &arg.kind
            && let Some(s) = self.eval_const_str_name(inner)
        {
            let synth = if s.contains("::") {
                Expr {
                    kind: ExprKind::Path {
                        segments: s.split("::").map(String::from).collect(),
                        generic_args: Vec::new(),
                    },
                    span: arg.span,
                }
            } else {
                Expr {
                    kind: ExprKind::Ident(s),
                    span: arg.span,
                }
            };
            return self.eval_reflect_prop(&synth, prop);
        }
        let err_mark = self.errors.len();
        let maybe_member = self.eval_const_expr(arg);
        let member_ok = self.errors.len() == err_mark;
        self.errors.truncate(err_mark);
        if member_ok
            && let Some(ConstVal::Member {
                owner_ty,
                field_idx,
            }) = maybe_member
        {
            if let Some(v) = self.eval_member_prop(owner_ty, field_idx, prop) {
                return Some(v);
            }
            if let Some(ConstVal::Typeid(raw)) = self.eval_member_prop(owner_ty, field_idx, "type")
                && let Some(fty) = self.find_type_by_stable_id(raw)
            {
                return self.eval_type_prop_const(fty, prop);
            }
        }
        if matches!(prop, "name" | "qname" | "cname")
            && let Some(sym_res) = self.eval_reflect_symbol_name(arg, prop)
        {
            return sym_res;
        }
        let field_lookup = match &arg.kind {
            ExprKind::Field { base, name } => {
                let err_mark = self.errors.len();
                let base_ty = self.resolve_type_or_expr_type(base);
                self.errors.truncate(err_mark);
                Some((base_ty, name.as_str()))
            }
            ExprKind::TypeAccess { ty, name: fname } => {
                let err_mark = self.errors.len();
                let base_ty = self.resolve_type(ty);
                self.errors.truncate(err_mark);
                Some((base_ty, fname.as_str()))
            }
            _ => None,
        };
        if let Some((base_ty, name)) = field_lookup {
            let owner = self.types.ptr_elem(base_ty).unwrap_or(base_ty);
            if !self.require_layout(owner) {
                return None;
            }
            if let Some((offset, fty, _)) = self.types.lookup_field(owner, name) {
                match prop {
                    "offset" => return Some(ConstVal::Uint(u128::from(offset))),
                    "name" => return Some(ConstVal::String(name.as_bytes().to_vec())),
                    "qname" => {
                        let q = format!("{}.{}", self.canonical_type_qname(owner), name);
                        return Some(ConstVal::String(q.into_bytes()));
                    }
                    "size" => {
                        return Some(ConstVal::Uint(u128::from(self.types.size_of(fty))));
                    }
                    "alignment" => {
                        return Some(ConstVal::Uint(u128::from(self.types.align_of(fty))));
                    }
                    "type" => return Some(ConstVal::Typeid(self.types.stable_typeid(fty))),
                    "is_optional" => return Some(ConstVal::Bool(self.types.is_optional(fty))),
                    _ => return self.eval_type_prop_const(fty, prop),
                }
            }
        }
        match prop {
            "param_struct" => {
                let err_mark = self.errors.len();
                let tid = self.resolve_typeof_preserving_fn(arg);
                self.errors.truncate(err_mark);
                let stid = self.get_or_build_param_struct_for_type(tid)?;
                Some(ConstVal::Typeid(self.types.stable_typeid(stid)))
            }
            "is_const" => {
                let err_mark = self.errors.len();
                let ok = self.eval_const_expr(arg).is_some() && self.errors.len() == err_mark;
                self.errors.truncate(err_mark);
                Some(ConstVal::Bool(ok))
            }
            "is_optional" => {
                let err_mark = self.errors.len();
                let tid = self.resolve_type_or_expr_type(arg);
                self.errors.truncate(err_mark);
                Some(ConstVal::Bool(self.types.is_optional(tid)))
            }
            "qname" | "name" | "cname" => {
                let tid = self.try_resolve_expr_as_type_id(arg)?;
                self.eval_type_prop_const(tid, prop)
            }
            _ => {
                let err_mark = self.errors.len();
                let tid = self.with_initializer(
                    super::super::InitializerContext {
                        global: None,
                        local: None,
                        ..self.initializer
                    },
                    |this| this.resolve_type_or_expr_type(arg),
                );
                let tid = if prop == "kind" {
                    tid
                } else {
                    self.types.unwrap_optional(tid)
                };
                if tid == TypeId::VOID
                    && self.try_resolve_expr_as_type_id(arg).is_none()
                    && matches!(prop, "size" | "alignment")
                {
                    self.errors.truncate(err_mark);
                    return None;
                }
                let res = self.eval_type_prop_const(tid, prop);
                if self.in_defined_probe || res.is_none() {
                    self.errors.truncate(err_mark);
                }
                res
            }
        }
    }

    /// Returns `Some(Some(val))` for matched symbol property, `Some(None)` when the property does
    /// not exist on that symbol kind (e.g. `cname` on a local), or `None` if `arg` is not a symbol.
    fn eval_reflect_symbol_name(&mut self, arg: &Expr, prop: &str) -> Option<Option<ConstVal>> {
        match &arg.kind {
            ExprKind::Ident(name) => {
                if name.starts_with('#')
                    && let Some(binding) = self
                        .macro_expr_frames
                        .iter()
                        .rev()
                        .find_map(|f| f.get(name))
                        .and_then(|o| o.as_ref())
                        .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.eval_reflect_symbol_name(&binding.expr, prop)
                    });
                }
                if self.ct_type_env.contains_key(name)
                    || self.generic_type_env.contains_key(name)
                    || self.lookup_type_in_scope(name).is_some()
                {
                    return None;
                }
                if let Some((binding, _)) = self.lookup_scope(name) {
                    return match binding {
                        crate::c3::sema::ScopeBinding::Local(lid) => {
                            let lname = self.cur_locals[lid.0 as usize].name.clone();
                            match prop {
                                "name" | "qname" => {
                                    Some(Some(ConstVal::String(lname.into_bytes())))
                                }
                                "cname" => Some(None),
                                _ => None,
                            }
                        }
                        crate::c3::sema::ScopeBinding::StaticGlobal(gid) => {
                            let g = &self.globals[gid.0 as usize];
                            match prop {
                                "name" | "qname" => {
                                    Some(Some(ConstVal::String(g.name.as_bytes().to_vec())))
                                }
                                "cname" => {
                                    Some(Some(ConstVal::String(g.link_name.as_bytes().to_vec())))
                                }
                                _ => None,
                            }
                        }
                    };
                }
                if let Some((gmod, gid)) = self.lookup_global_in_scope_with_mod(name) {
                    let g = &self.globals[gid.0 as usize];
                    let cname = reflected_cname(&gmod, &g.name, &g.link_name);
                    return match prop {
                        "name" => Some(Some(ConstVal::String(g.name.as_bytes().to_vec()))),
                        "qname" => Some(Some(ConstVal::String(
                            format!("{gmod}::{}", g.name).into_bytes(),
                        ))),
                        "cname" => Some(Some(ConstVal::String(cname.into_bytes()))),
                        _ => None,
                    };
                }
                if let Some((fmod, fid)) = self.lookup_fn_in_scope_with_mod(name) {
                    let sig = &self.fn_sigs[fid.0 as usize];
                    let short = sig.name.rsplit("::").next().unwrap_or(&sig.name);
                    let cname = reflected_cname(&fmod, short, &sig.link_name);
                    return match prop {
                        "name" => Some(Some(ConstVal::String(short.as_bytes().to_vec()))),
                        "qname" => Some(Some(ConstVal::String(
                            format!("{fmod}::{short}").into_bytes(),
                        ))),
                        "cname" => Some(Some(ConstVal::String(cname.into_bytes()))),
                        _ => None,
                    };
                }
                None
            }
            ExprKind::Path { segments, .. } if segments.len() >= 2 => {
                let prefix = segments[..segments.len() - 1].join("::");
                let leaf = segments.last().unwrap();
                if self.lookup_type_qualified_with_mod(&prefix, leaf).is_some() {
                    return None;
                }
                if let Some((gmod, gid)) = self.lookup_global_qualified_with_mod(&prefix, leaf) {
                    let g = &self.globals[gid.0 as usize];
                    let cname = reflected_cname(&gmod, &g.name, &g.link_name);
                    return match prop {
                        "name" => Some(Some(ConstVal::String(g.name.as_bytes().to_vec()))),
                        "qname" => Some(Some(ConstVal::String(
                            format!("{gmod}::{}", g.name).into_bytes(),
                        ))),
                        "cname" => Some(Some(ConstVal::String(cname.into_bytes()))),
                        _ => None,
                    };
                }
                if let Some((fmod, fid)) = self.lookup_fn_qualified_with_mod(&prefix, leaf) {
                    let sig = &self.fn_sigs[fid.0 as usize];
                    let short = sig.name.rsplit("::").next().unwrap_or(&sig.name);
                    let cname = reflected_cname(&fmod, short, &sig.link_name);
                    return match prop {
                        "name" => Some(Some(ConstVal::String(short.as_bytes().to_vec()))),
                        "qname" => Some(Some(ConstVal::String(
                            format!("{fmod}::{short}").into_bytes(),
                        ))),
                        "cname" => Some(Some(ConstVal::String(cname.into_bytes()))),
                        _ => None,
                    };
                }
                None
            }
            _ => None,
        }
    }
}

/// The `cname` of declaration `name` of `module` with link name
/// `link`: its external name, or `a.b.name` for one badc names internally.
fn reflected_cname(module: &str, name: &str, link: &str) -> String {
    if link == crate::c3::sema::mangle_sym(module, name) || link == "__c3_user_main" {
        format!("{}.{name}", module.replace("::", "."))
    } else {
        String::from(link)
    }
}
