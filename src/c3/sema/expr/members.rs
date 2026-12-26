//! Field access, reflected members, and enumeration and type properties.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    Analyzer, BinaryOp, C3Builtin, ConstVal, Expr, ExprKind, FnId, GlobalId, OperatorKind, Span,
    TYPE_PROPERTIES, TypeId, TypeKind, TypedExpr, TypedExprKind, TypedStmt, TypedStmtKind,
    is_const_name, parse_swizzle, untyped_list_items,
};
use crate::c3::types::BitFieldInfo;

impl Analyzer {
    pub(super) fn check_field(&mut self, base: &Expr, name: &str, span: Span) -> TypedExpr {
        if let Some(error) = self.builtin_member_error(base) {
            return error;
        }
        let resolved_ct_name: Option<String> = if name.starts_with('$') {
            match self.ct_var_env.get(name) {
                Some(ConstVal::String(b) | ConstVal::Bytes(b)) => {
                    core::str::from_utf8(b).ok().map(String::from)
                }
                _ => None,
            }
        } else {
            None
        };
        let name = resolved_ct_name.as_deref().unwrap_or(name);
        if name == "len"
            && let Some(n) = self.reflected_list_len(base)
        {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                ty: TypeId::USZ,
                span,
            };
        }
        if matches!(base.kind, ExprKind::CtVasplat(None)) && name == "len" {
            if self.macro_va_frames.is_empty() {
                self.err(
                    span,
                    "'$vaarg.len' can only be used inside of a macro with untyped vaargs.",
                );
            }
            let n = self
                .macro_va_frames
                .last()
                .map(|f| f.args.len() as i128)
                .unwrap_or(0);
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(n)),
                ty: TypeId::ISZ,
                span,
            };
        }
        if let ExprKind::Call { callee, args, .. } = &base.kind
            && let ExprKind::Ident(ref cname) = callee.kind
            && cname == "$reflect"
            && args.len() == 1
        {
            if let Some(cv) = self.eval_reflect_prop(&args[0].value, name) {
                if name == "kind" {
                    let tk_ty = self
                        .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                        .map(|(_, t)| t)
                        .unwrap_or(TypeId::INT);
                    return TypedExpr {
                        kind: TypedExprKind::Const(cv),
                        ty: tk_ty,
                        span,
                    };
                }
                if let ConstVal::List(items) = cv {
                    let elem_ty = match name {
                        "generic_args" => TypeId::TYPEID,
                        _ => self
                            .lookup_type_in_scope("String")
                            .unwrap_or(TypeId::STRING),
                    };
                    return self.reflected_list(&items, elem_ty, span);
                }
                return self.typed_expr_from_const_val(cv, span);
            }
            self.err(
                span,
                format!("There is no property '{name}' available for the reflected expression."),
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span,
            };
        }
        if let ExprKind::Ident(ref bname) = base.kind
            && bname.starts_with('$')
            && let Some(ConstVal::Member {
                owner_ty,
                field_idx,
            }) = self.ct_var_env.get(bname).cloned()
            && let Some(cv) = self.eval_member_prop(owner_ty, field_idx, name)
        {
            if name == "kind" {
                let tk_ty = self
                    .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                    .map(|(_, t)| t)
                    .unwrap_or(TypeId::INT);
                return TypedExpr {
                    kind: TypedExprKind::Const(cv),
                    ty: tk_ty,
                    span,
                };
            }
            return self.typed_expr_from_const_val(cv, span);
        }
        let obj = self.check_lvalue_expr(base);
        if let TypedExprKind::Const(ConstVal::Member {
            owner_ty,
            field_idx,
        }) = obj.kind
        {
            if let Some(cv) = self.eval_member_access(base, owner_ty, field_idx, name) {
                if name == "kind" {
                    let tk_ty = self
                        .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                        .map(|(_, t)| t)
                        .unwrap_or(TypeId::INT);
                    return TypedExpr {
                        kind: TypedExprKind::Const(cv),
                        ty: tk_ty,
                        span,
                    };
                }
                if let ConstVal::List(items) = cv {
                    let elem_ty = self
                        .lookup_type_in_scope("String")
                        .unwrap_or(TypeId::STRING);
                    return self.reflected_list(&items, elem_ty, span);
                }
                return self.typed_expr_from_const_val(cv, span);
            }
            self.err(
                base.span,
                format!("No member or property '{name}' was found."),
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span,
            };
        }
        if let TypedExprKind::Const(ConstVal::Typeid(raw)) = obj.kind
            && let Some(tid) = self.find_type_by_stable_id(raw)
        {
            if let Some(cv) = self
                .eval_type_prop_const(tid, name)
                .or_else(|| self.resolve_type_member_const(tid, name))
            {
                if name == "kind" {
                    let tk_ty = self
                        .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                        .map(|(_, t)| t)
                        .unwrap_or(TypeId::INT);
                    return TypedExpr {
                        kind: TypedExprKind::Const(cv),
                        ty: tk_ty,
                        span,
                    };
                }
                if let ConstVal::List(items) = cv {
                    let elem_ty = match name {
                        "values" => tid,
                        "generic_args" => TypeId::TYPEID,
                        _ => self
                            .lookup_type_in_scope("String")
                            .unwrap_or(TypeId::STRING),
                    };
                    return self.reflected_list(&items, elem_ty, span);
                }
                let mut te = self.typed_expr_from_const_val(cv, span);
                if matches!(name, "min" | "max" | "inf" | "nan") {
                    te.ty = match &self.types.get(tid).kind {
                        TypeKind::Enum(e) if !e.is_constset => e.backing,
                        _ => tid,
                    };
                } else if matches!(name, "size" | "alignment" | "len" | "elements") {
                    te.ty = TypeId::ISZ;
                }
                return te;
            }
            self.ensure_pending_method_registered(tid, name);
            if let Some((fid, _)) = self.find_method_for_type(tid, name) {
                return self.fn_ref_expr(fid, span);
            }
        }
        if self.types.is_optional(obj.ty) {
            return self.lift_one_opt(obj, span, |this, inner| {
                this.check_field_typed(inner, name, span)
            });
        }
        self.check_field_typed(obj, name, span)
    }

    pub(super) fn check_type_prop(
        &mut self,
        ty: &crate::c3::ast::TypeExpr,
        prop: &str,
        prop_span: Span,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let tid = self.resolve_type(ty);
        if tid.is_ct_only() {
            if prop == "typeid" {
                let tdisp = crate::c3::sema::eval::short_type_display(&self.types, tid);
                let msg = if span == ty.span {
                    format!("You cannot take the typeid of a compile time type '{tdisp}'.")
                } else {
                    format!("Cannot get typeid of '{tdisp}'.")
                };
                self.err(span, msg);
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: expected.unwrap_or(TypeId::TYPEID),
                    span,
                };
            }
            let allowed = if tid == TypeId::CT_UNTYPED_LIST {
                matches!(prop, "kind" | "name" | "qname")
            } else {
                matches!(prop, "kind" | "qname")
            };
            if !allowed {
                return self.invalid_type_property(tid, prop, prop_span, expected, span);
            }
        }
        if !TYPE_PROPERTIES.contains(&prop) {
            return self.invalid_type_property(tid, prop, prop_span, expected, span);
        }
        match self.eval_type_prop_const(tid, prop) {
            Some(cv) => self.typed_type_const(tid, prop, cv, expected, span),
            None => self.invalid_type_property(tid, prop, prop_span, expected, span),
        }
    }

    fn invalid_type_property(
        &mut self,
        tid: TypeId,
        prop: &str,
        prop_span: Span,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let tdisp = crate::c3::sema::eval::short_type_display(&self.types, tid);
        match prop {
            "tags" => self.err(
                span,
                format!("'tags' is not defined for builtin types like '{tdisp}'."),
            ),
            "is_generic" => self.err(span, "A tag name must be given."),
            _ => self.err(
                prop_span,
                format!("'{prop}' is not a valid property for '{tdisp}'."),
            ),
        }
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: expected.unwrap_or(TypeId::INT),
            span,
        }
    }

    /// `Type.name`: an enum constant, a member, or a method of the type.
    pub(super) fn check_type_access(
        &mut self,
        ty: &crate::c3::ast::TypeExpr,
        prop: &str,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let tid = self.resolve_type(ty);
        if let Some(cv) = self.eval_type_access_const(tid, prop) {
            return self.typed_type_const(tid, prop, cv, expected, span);
        }
        if let Some(il) = self.types.interface_layout(tid)
            && let Some(m) = il.methods.iter().find(|m| m.name == prop)
        {
            let mut params = alloc::vec![TypeId::VOID_PTR];
            params.extend_from_slice(&m.params);
            let fpty = self.types.make_fn_ptr(m.ret, params, false);
            // A method signature can be inspected by $defined and $Typeof.
            // Only a receiver can select an implementation at run time.
            if !self.in_defined_probe {
                if self.in_addr_of_operand > 0 {
                    self.err(span, "You may not take the address of an interface method.");
                } else {
                    self.err(span, format!("A function name cannot be used as a value, did you want to pass it by pointer? If so then you need to add '&', like '&{prop}'."));
                }
            }
            TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Null),
                ty: fpty,
                span,
            }
        } else {
            self.ensure_pending_method_registered(tid, prop);
            if let Some((fid, _)) = self.find_method_for_type(tid, prop) {
                self.fn_ref_expr(fid, span)
            } else if self.in_defined_probe && self.has_macro_method_for_type(tid, prop) {
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: TypeId::INT,
                    span,
                }
            } else {
                self.no_type_member(tid, prop, span);
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: expected.unwrap_or(TypeId::INT),
                    span,
                }
            }
        }
    }

    /// Reports `name` as neither a member nor a method of `tid`.
    fn no_type_member(&mut self, tid: TypeId, name: &str, span: Span) {
        let tdisp = crate::c3::sema::eval::short_type_display(&self.types, tid);
        let msg = match &self.types.get(self.types.unwrap_distinct(tid)).kind {
            TypeKind::Enum(e) if is_const_name(name) => {
                let what = if e.is_constset {
                    "value"
                } else {
                    "enumeration value"
                };
                format!("'{tdisp}' has no {what} '{name}'.")
            }
            TypeKind::Struct(_)
            | TypeKind::Enum(_)
            | TypeKind::Bitstruct(_)
            | TypeKind::Interface(_)
            | TypeKind::Distinct { .. } => {
                format!("No method or inner struct/union '{tdisp}.{name}' found.")
            }
            _ => format!("'{tdisp}' does not have a member or method '{name}'."),
        };
        let suggestion = match name {
            "sizeof" | "size" => Some("size"),
            "alignof" | "alignment" => Some("alignment"),
            "min" | "max" if self.types.is_int(tid) || self.types.is_float(tid) => Some(name),
            _ => None,
        };
        if let Some(prop) = suggestion {
            self.err(
                span,
                format!("{msg} Use '{tdisp}::{prop}' for the type property."),
            );
        } else {
            self.err(span, msg);
        }
    }

    /// The value `cv` of `tid`'s property or constant `prop`.
    fn typed_type_const(
        &mut self,
        tid: TypeId,
        prop: &str,
        cv: ConstVal,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        if prop == "kind" {
            let tk_ty = self
                .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                .map(|(_, t)| t)
                .unwrap_or(TypeId::INT);
            return TypedExpr {
                kind: TypedExprKind::Const(cv),
                ty: tk_ty,
                span,
            };
        }
        if let ConstVal::List(items) = cv {
            if items.is_empty()
                && let Some(exp) = expected
                && !self.types.is_slice(self.types.unwrap_optional(exp))
            {
                return self.check_init_list(&[], exp, span);
            }
            let elem_ty = match prop {
                "values" => tid,
                "generic_args" => TypeId::TYPEID,
                _ => self
                    .lookup_type_in_scope("String")
                    .unwrap_or(TypeId::STRING),
            };
            return self.reflected_list(&items, elem_ty, span);
        }
        let is_enum_variant_prop = matches!(self.types.get(tid).kind, TypeKind::Enum(_))
            && !matches!(
                prop,
                "size"
                    | "alignment"
                    | "typeid"
                    | "type"
                    | "elements"
                    | "len"
                    | "values"
                    | "names"
                    | "methods"
                    | "members"
                    | "params"
                    | "returns"
                    | "inner"
                    | "parent"
                    | "parentof"
                    | "min"
                    | "max"
                    | "inf"
                    | "nan"
                    | "name"
                    | "qname"
                    | "cname"
                    | "generic_qname"
                    | "generic_args"
                    | "is_anonymous"
                    | "is_nested"
                    | "kind"
                    | "is_generic"
                    | "is_ordered"
                    | "has_equals"
            );
        if let ConstVal::String(bytes) = cv {
            let sty = if is_enum_variant_prop {
                tid
            } else {
                self.lookup_type_in_scope("String")
                    .unwrap_or(TypeId::STRING)
            };
            return TypedExpr {
                kind: TypedExprKind::StringLit(bytes),
                ty: sty,
                span,
            };
        }
        let rty = if is_enum_variant_prop {
            tid
        } else if matches!(prop, "min" | "max" | "inf" | "nan") {
            match &self.types.get(tid).kind {
                TypeKind::Enum(e) if !e.is_constset => e.backing,
                _ => tid,
            }
        } else if matches!(prop, "size" | "alignment" | "len" | "elements") {
            TypeId::ISZ
        } else {
            self.const_default_type(&cv)
        };
        TypedExpr {
            kind: TypedExprKind::Const(cv),
            ty: rty,
            span,
        }
    }

    fn materialize_const_list_as_slice(
        &mut self,
        items: &[ConstVal],
        elem_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        let slice_ty = self.types.make_slice(elem_ty);
        if items.is_empty() {
            return TypedExpr {
                kind: TypedExprKind::SliceMake {
                    ptr: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Null),
                        ty: self.types.make_ptr(elem_ty),
                        span,
                    }),
                    len: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(0)),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: slice_ty,
                span,
            };
        }
        let gid = self.alloc_const_slice_backing(items, elem_ty, span);
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::GlobalSlice {
                gid: gid.0,
                len: items.len() as u64,
            }),
            ty: slice_ty,
            span,
        }
    }

    /// A reflected list as a run-time slice of `elem_ty`; a list of member
    /// references has no run-time type, as in c3c.
    fn reflected_list(&mut self, items: &[ConstVal], elem_ty: TypeId, span: Span) -> TypedExpr {
        if items.iter().any(|i| matches!(i, ConstVal::Member { .. })) {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::List(items.to_vec())),
                ty: TypeId::CT_UNTYPED_LIST,
                span,
            };
        }
        self.materialize_const_list_as_slice(items, elem_ty, span)
    }

    /// The length of the reflected list `base` names, a compile-time constant.
    fn reflected_list_len(&mut self, base: &Expr) -> Option<u64> {
        let reflected = match &base.kind {
            ExprKind::TypeProp { .. } => true,
            ExprKind::Field { base: inner, .. } => matches!(&inner.kind,
                ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::Ident(n) if n == "$reflect")),
            _ => false,
        };
        if !reflected {
            return None;
        }
        match self.eval_const_expr(base)? {
            ConstVal::List(items) => Some(items.len() as u64),
            _ => None,
        }
    }

    fn typed_expr_from_const_val(&mut self, cv: ConstVal, span: Span) -> TypedExpr {
        match cv {
            ConstVal::String(b) => {
                let sty = self
                    .lookup_type_in_scope("String")
                    .unwrap_or(TypeId::STRING);
                TypedExpr {
                    kind: TypedExprKind::StringLit(b),
                    ty: sty,
                    span,
                }
            }
            ConstVal::Bytes(b) => {
                let ty = self.types.make_array(TypeId::CHAR, b.len() as u64);
                TypedExpr {
                    kind: TypedExprKind::BytesLit(b),
                    ty,
                    span,
                }
            }
            ConstVal::GlobalAddr { gid, offset: 0 } => {
                let gty = self.globals[gid as usize].ty;
                let pty = self.types.make_ptr(gty);
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::GlobalAddr { gid, offset: 0 }),
                    ty: pty,
                    span,
                }
            }
            ConstVal::GlobalValue { gid, offset: 0, ty } => TypedExpr {
                kind: TypedExprKind::Global(GlobalId(gid)),
                ty,
                span,
            },
            v @ ConstVal::GlobalValue { ty, .. } => TypedExpr {
                kind: TypedExprKind::Const(v),
                ty,
                span,
            },
            ConstVal::Fn(fid) => self.fn_ref_expr(FnId(fid), span),
            other => {
                let ty = self.const_default_type(&other);
                TypedExpr {
                    kind: TypedExprKind::Const(other),
                    ty,
                    span,
                }
            }
        }
    }

    fn fixed_sequence_len(&self, obj: &TypedExpr) -> Option<i128> {
        if let Some(items) = untyped_list_items(obj) {
            return Some(items.len() as i128);
        }
        self.types
            .array_info(obj.ty)
            .or_else(|| self.types.vector_info(obj.ty))
            .map(|(_, len)| i128::from(len))
    }

    /// Resolve a reflected member by its direct or flattened field index.
    fn reflected_field(
        &self,
        owner_ty: TypeId,
        field_idx: u32,
    ) -> Option<(String, u64, TypeId, Option<BitFieldInfo>)> {
        let unw = self.types.unwrap_distinct(owner_ty);
        match &self.types.get(unw).kind {
            TypeKind::Struct(sl) => {
                if (field_idx & 0x8000_0000) == 0
                    && let Some(dm) = self
                        .struct_direct_members
                        .get(&unw)
                        .and_then(|v| v.get(field_idx as usize))
                {
                    Some((dm.name.clone(), dm.offset, dm.ty, None))
                } else {
                    let flat = (field_idx & 0x7FFF_FFFF) as usize;
                    sl.fields
                        .get(flat)
                        .map(|f| (f.name.clone(), f.offset, f.ty, f.bitfield))
                }
            }
            TypeKind::Bitstruct(bl) => bl.fields.get(field_idx as usize).map(|(n, t, lo, w)| {
                (
                    n.clone(),
                    0,
                    *t,
                    Some(BitFieldInfo {
                        backing: bl.backing,
                        bit_lo: *lo,
                        bit_width: *w,
                        is_bigendian: bl.is_bigendian,
                    }),
                )
            }),
            TypeKind::Enum(el) => el
                .assoc_fields
                .get(field_idx as usize)
                .map(|(n, t)| (n.clone(), 0, *t, None)),
            _ => None,
        }
    }

    pub(super) fn check_field_typed(
        &mut self,
        mut obj: TypedExpr,
        name: &str,
        span: Span,
    ) -> TypedExpr {
        if name.starts_with('$')
            && let Some(ConstVal::Member {
                owner_ty,
                field_idx,
            }) = self.ct_var_env.get(name).cloned()
            && let Some((fname, off, fty, bf)) = self.reflected_field(owner_ty, field_idx)
        {
            if !fname.is_empty() {
                return self.check_field_typed(obj, &fname, span);
            }
            if let Some(elem) = self.types.ptr_elem(obj.ty) {
                obj = self.wrap_deref_safety(obj, elem, None, span);
            }
            return TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(obj),
                    offset: off,
                    bitfield: bf,
                    member: None,
                },
                ty: fty,
                span,
            };
        }
        // Auto-dereference pointer for field access (`p.x` == `(*p).x`).
        if let Some(elem) = self.types.ptr_elem(obj.ty) {
            if matches!(obj.kind, TypedExprKind::Const(ConstVal::Null)) {
                self.err(
                    obj.span,
                    "This value is known to be null so you cannot dereference it.",
                );
            }
            obj = self.wrap_deref_safety(obj, elem, None, span);
        }
        let oty = obj.ty;
        // Slice / String `.len` and `.ptr`
        if let Some(elem) = self.types.slice_elem(oty) {
            if name == "len" {
                return TypedExpr {
                    kind: TypedExprKind::SliceLen(Box::new(obj)),
                    ty: TypeId::ISZ,
                    span,
                };
            }
            if name == "ptr" {
                let pty = self.types.make_ptr(elem);
                return TypedExpr {
                    kind: TypedExprKind::SlicePtr(Box::new(obj)),
                    ty: pty,
                    span,
                };
            }
        }
        if name == "len"
            && let Some(len) = self.fixed_sequence_len(&obj)
        {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(len)),
                ty: TypeId::ISZ,
                span,
            };
        }
        // SIMD vector swizzles (`.x`/`.y`/`.z`/`.w`, `.r`/`.g`/`.b`/`.a`, `.xy`, `.bgr`, `.zyxw`)
        if let Some((elem, vlen)) = self.types.vector_info(oty)
            && let Some(lanes) = parse_swizzle(name, vlen)
        {
            if lanes.len() == 1 {
                let pty = self.types.make_ptr(elem);
                let ptr = TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(obj)),
                    ty: pty,
                    span,
                };
                let esz = self.types.size_of(elem);
                return TypedExpr {
                    kind: TypedExprKind::Index {
                        base: Box::new(ptr),
                        index: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(i128::from(lanes[0]))),
                            ty: TypeId::ISZ,
                            span,
                        }),
                        elem_size: esz,
                        bound: Some(vlen),
                    },
                    ty: elem,
                    span,
                };
            }
            let swiz_ty = self.types.make_vector(elem, lanes.len() as u64);
            return TypedExpr {
                kind: TypedExprKind::VectorSwizzle {
                    base: Box::new(obj),
                    lanes,
                },
                ty: swiz_ty,
                span,
            };
        }
        // `any` / `interface` `.ptr`, `.type`, and optional interface method presence checks.
        if oty == TypeId::ANY || self.types.is_interface(oty) {
            if name == "ptr" {
                return TypedExpr {
                    kind: TypedExprKind::AnyPtr(Box::new(obj)),
                    ty: TypeId::VOID_PTR,
                    span,
                };
            }
            if name == "type" {
                return TypedExpr {
                    kind: TypedExprKind::AnyTypeid(Box::new(obj)),
                    ty: TypeId::TYPEID,
                    span,
                };
            }
            if let Some(il) = self.types.interface_layout(oty)
                && let Some(m) = il.methods.iter().find(|m| m.name == name)
            {
                let mut params = alloc::vec![TypeId::VOID_PTR];
                params.extend_from_slice(&m.params);
                let fpty = self.types.make_fn_ptr(m.ret, params, false);
                let obj_lid = self.alloc_local(String::from("__iface_m"), oty, false);
                let tid_lid = self.alloc_local(String::from("__iface_tid"), TypeId::TYPEID, false);
                let tid_ref = TypedExpr {
                    kind: TypedExprKind::Local(tid_lid),
                    ty: TypeId::TYPEID,
                    span,
                };
                let mut expr = TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Null),
                    ty: fpty,
                    span,
                };
                let mut seen_tids = alloc::collections::BTreeSet::new();
                let all_type_count = self.types.len();
                for tid_raw in 0..all_type_count {
                    let cty = TypeId(tid_raw as u32);
                    if !matches!(
                        self.types.get(cty).kind,
                        TypeKind::Struct(_)
                            | TypeKind::Distinct { .. }
                            | TypeKind::Enum(_)
                            | TypeKind::Bitstruct(_)
                    ) {
                        continue;
                    }
                    if self.type_implements_interface(cty, oty).is_ok()
                        && let Some((fid, _)) = self.find_method_for_type(cty, name)
                        && !self.fn_sigs[fid.0 as usize].is_extern
                    {
                        let tid_val = self.types.stable_typeid(cty);
                        if seen_tids.insert(tid_val) {
                            let fn_val = TypedExpr {
                                kind: TypedExprKind::Cast {
                                    expr: Box::new(TypedExpr {
                                        kind: TypedExprKind::FnRef(fid),
                                        ty: fpty,
                                        span,
                                    }),
                                    from: fpty,
                                    to: fpty,
                                },
                                ty: fpty,
                                span,
                            };
                            expr = TypedExpr {
                                kind: TypedExprKind::Ternary {
                                    cond: Box::new(TypedExpr {
                                        kind: TypedExprKind::Binary {
                                            op: BinaryOp::Eq,
                                            lhs: Box::new(tid_ref.clone()),
                                            rhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::Const(ConstVal::Typeid(
                                                    tid_val,
                                                )),
                                                ty: TypeId::TYPEID,
                                                span,
                                            }),
                                        },
                                        ty: TypeId::BOOL,
                                        span,
                                    }),
                                    then_expr: Box::new(fn_val),
                                    else_expr: Box::new(expr),
                                },
                                ty: fpty,
                                span,
                            };
                        }
                    }
                }
                return TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![
                            TypedStmt {
                                kind: TypedStmtKind::VarInit {
                                    local: obj_lid,
                                    init: Some(obj),
                                    zero_init: false,
                                },
                                span,
                            },
                            TypedStmt {
                                kind: TypedStmtKind::VarInit {
                                    local: tid_lid,
                                    init: Some(TypedExpr {
                                        kind: TypedExprKind::AnyTypeid(Box::new(TypedExpr {
                                            kind: TypedExprKind::Local(obj_lid),
                                            ty: oty,
                                            span,
                                        })),
                                        ty: TypeId::TYPEID,
                                        span,
                                    }),
                                    zero_init: false,
                                },
                                span,
                            },
                        ],
                        value: Some(Box::new(expr)),
                    },
                    ty: fpty,
                    span,
                };
            }
        }
        // `fault.description` returns a `String` describing the fault value.
        if self.types.unwrap_distinct(oty) == TypeId::FAULT && name == "description" {
            let sty = self
                .lookup_type_in_scope("String")
                .unwrap_or(TypeId::STRING);
            if let TypedExprKind::Const(ConstVal::Fault(fid)) = obj.kind {
                let desc = if fid > 0 {
                    self.faults
                        .get((fid - 1) as usize)
                        .map(|f| f.description())
                        .unwrap_or_else(|| String::from("<fault>"))
                } else {
                    String::from("<fault>")
                };
                return TypedExpr {
                    kind: TypedExprKind::StringLit(desc.into_bytes()),
                    ty: sty,
                    span,
                };
            }
            return TypedExpr {
                kind: TypedExprKind::Builtin {
                    kind: crate::c3::hir::C3Builtin::FaultDescription,
                    args: alloc::vec![obj],
                },
                ty: sty,
                span,
            };
        }
        // `typeid` compile-time & runtime metadata properties (`.kind`, `.size`, `.sizeof`, `.inner`, `.parent`, `.len`, `.names`).
        if self.types.unwrap_distinct(oty) == TypeId::TYPEID
            && let Some(res) = self.check_typeid_field_prop(&obj, name, span)
        {
            return res;
        }
        // User `@operator(len)` via `.len` (direct or via `inline` ancestor)
        if name == "len" {
            if let Some(fid) = self.find_operator(oty, OperatorKind::Len) {
                return self.build_operator_call(fid, obj, Vec::new(), span);
            }
            if let Some(res) = self.try_inline_len(&obj, span) {
                return res;
            }
        }
        // `.ordinal` of an enum vector is the vector of the lanes' ordinals.
        if name == "ordinal"
            && let Some((elem, _)) = self.types.vector_info(oty)
            && let TypeKind::Enum(ref el) = self.types.get(self.types.unwrap_distinct(elem)).kind
            && !el.is_constset
            && let Some(to) = self.types.vector_with_elem(oty, el.backing)
        {
            return TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: Box::new(obj),
                    from: oty,
                    to,
                },
                ty: to,
                span,
            };
        }
        // Enum associated value / `.ordinal` / `.description` / `.nameof` (including `inline` distinct)
        let inline_unw_oty = self.types.unwrap_inline_distinct(oty);
        if let TypeKind::Enum(ref el) = self.types.get(inline_unw_oty).kind.clone() {
            let enum_obj = if inline_unw_oty == oty {
                obj.clone()
            } else {
                TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(obj.clone()),
                        from: oty,
                        to: inline_unw_oty,
                    },
                    ty: inline_unw_oty,
                    span,
                }
            };
            if name == "ordinal" {
                return TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(enum_obj),
                        from: inline_unw_oty,
                        to: el.backing,
                    },
                    ty: el.backing,
                    span,
                };
            }
            if name == "description" {
                let str_ty = self
                    .lookup_type_in_scope("String")
                    .unwrap_or(TypeId::STRING);
                let items: Vec<ConstVal> = el
                    .variants
                    .iter()
                    .map(|v| ConstVal::String(v.name.as_bytes().to_vec()))
                    .collect();
                let names_slice = self.materialize_const_list_as_slice(&items, str_ty, span);
                let idx_expr = TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(enum_obj),
                        from: inline_unw_oty,
                        to: TypeId::ISZ,
                    },
                    ty: TypeId::ISZ,
                    span,
                };
                return self.check_index_typed(names_slice, idx_expr, false, span);
            }
            if let Some((idx, (_, fty))) = el
                .assoc_fields
                .iter()
                .enumerate()
                .find(|(_, (fnm, _))| fnm == name)
            {
                return TypedExpr {
                    kind: TypedExprKind::EnumAssoc {
                        enum_ty: inline_unw_oty,
                        expr: Box::new(enum_obj),
                        assoc_idx: idx,
                    },
                    ty: *fty,
                    span,
                };
            }
            if el.is_inline_backing {
                let backing_obj = TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(enum_obj),
                        from: inline_unw_oty,
                        to: el.backing,
                    },
                    ty: el.backing,
                    span,
                };
                return self.check_field_typed(backing_obj, name, span);
            }
        }
        // Struct / union / bitstruct field (including inline sub-structs and `inline` distinct)
        self.require_layout(oty);
        if let Some((offset, fty, bitfield)) = self
            .types
            .lookup_field(oty, name)
            .or_else(|| self.types.lookup_field(inline_unw_oty, name))
        {
            if self.inactive_literal_member(&obj, name) {
                self.err(
                    span,
                    format!(
                        "Could not fold to member '{name}' -- it wasn't the last assigned member."
                    ),
                );
            }
            let member = self.types.member_index(oty, name);
            return TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(obj),
                    offset,
                    bitfield,
                    member,
                },
                ty: fty,
                span,
            };
        }
        // Swizzle on an `inline` vector member of a struct / distinct type.
        for (inline_off, anc_ty) in self.types.inline_ancestors(oty) {
            if self.types.is_vector(anc_ty) {
                let sub_vec = TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(obj),
                        offset: inline_off,
                        bitfield: None,
                        member: None,
                    },
                    ty: anc_ty,
                    span,
                };
                return self.check_field_typed(sub_vec, name, span);
            }
        }

        // Forward `.ptr`, `.type`, and optional interface method lookup through `inline` `any`/`interface` fields.
        for (offset, anc_ty) in self.types.inline_ancestors(oty) {
            let is_any_or_iface = anc_ty == TypeId::ANY || self.types.is_interface(anc_ty);
            if !is_any_or_iface {
                continue;
            }
            let matches_iface_prop = name == "ptr"
                || name == "type"
                || self
                    .types
                    .interface_layout(anc_ty)
                    .is_some_and(|il| il.methods.iter().any(|m| m.name == name));
            if matches_iface_prop {
                let sub = TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(obj),
                        offset,
                        bitfield: None,
                        member: None,
                    },
                    ty: anc_ty,
                    span,
                };
                return self.check_field_typed(sub, name, span);
            }
        }

        if self.in_defined_probe {
            self.ensure_pending_method_registered(oty, name);
            if let Some((fid, _)) = self.find_method_for_type(oty, name) {
                return self.fn_ref_expr(fid, span);
            }
            if self.has_macro_method_for_type(oty, name) {
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: TypeId::INT,
                    span,
                };
            }
        }

        self.err(
            span,
            format!("no field `{name}` on `{}`", self.types.type_name(oty)),
        );
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: TypeId::INT,
            span,
        }
    }

    fn check_typeid_field_prop(
        &mut self,
        obj: &TypedExpr,
        name: &str,
        span: Span,
    ) -> Option<TypedExpr> {
        if let TypedExprKind::Const(ConstVal::Typeid(raw)) = obj.kind
            && let Some(tid) = self.find_type_by_stable_id(raw)
            && let Some(cv) = self.eval_type_prop_const(tid, name)
        {
            if name == "kind" {
                let tk_ty = self
                    .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                    .map(|(_, t)| t)
                    .unwrap_or(TypeId::INT);
                return Some(TypedExpr {
                    kind: TypedExprKind::Const(cv),
                    ty: tk_ty,
                    span,
                });
            }
            if let ConstVal::List(items) = cv {
                let sty = self
                    .lookup_type_in_scope("String")
                    .unwrap_or(TypeId::STRING);
                return Some(self.materialize_const_list_as_slice(&items, sty, span));
            }
            let mut te = self.typed_expr_from_const_val(cv, span);
            if matches!(name, "min" | "max" | "inf" | "nan") {
                te.ty = match &self.types.get(tid).kind {
                    TypeKind::Enum(e) if !e.is_constset => e.backing,
                    _ => tid,
                };
            } else if matches!(name, "size" | "alignment" | "len" | "elements") {
                te.ty = TypeId::ISZ;
            }
            return Some(te);
        }
        match name {
            "kind" => {
                let tk_ty = self
                    .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                    .map(|(_, t)| t)
                    .unwrap_or(TypeId::INT);
                Some(TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: C3Builtin::TypeidKind,
                        args: alloc::vec![obj.clone()],
                    },
                    ty: tk_ty,
                    span,
                })
            }
            "size" => Some(TypedExpr {
                kind: TypedExprKind::Builtin {
                    kind: C3Builtin::TypeidSize,
                    args: alloc::vec![obj.clone()],
                },
                ty: TypeId::ISZ,
                span,
            }),
            "len" | "elements" => Some(self.wrap_typeid_prop_safety(
                name,
                obj.clone(),
                TypeId::ISZ,
                C3Builtin::TypeidLen,
                span,
            )),
            "alignment" => Some(TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::ISZ,
                span,
            }),
            "inner" => Some(self.wrap_typeid_prop_safety(
                name,
                obj.clone(),
                TypeId::TYPEID,
                C3Builtin::TypeidInner,
                span,
            )),
            "parent" | "parentof" => Some(TypedExpr {
                kind: TypedExprKind::Builtin {
                    kind: C3Builtin::TypeidParent,
                    args: alloc::vec![obj.clone()],
                },
                ty: TypeId::TYPEID,
                span,
            }),
            "names" => {
                let sty = self
                    .lookup_type_in_scope("String")
                    .unwrap_or(TypeId::STRING);
                let sl = self.types.make_slice(sty);
                Some(self.wrap_typeid_prop_safety(
                    name,
                    obj.clone(),
                    sl,
                    C3Builtin::TypeidNames,
                    span,
                ))
            }
            _ => None,
        }
    }

    pub(crate) fn resolve_enum_type_prop_callee(
        &mut self,
        callee: &Expr,
        prop_name: &str,
    ) -> Option<TypeId> {
        match &callee.kind {
            ExprKind::TypeProp { ty, prop, .. } if prop == prop_name => {
                let tid = self.resolve_type(ty);
                if matches!(self.types.get(tid).kind, TypeKind::Enum(_)) {
                    Some(tid)
                } else {
                    None
                }
            }
            ExprKind::Path { segments, .. }
                if segments.len() >= 2
                    && segments.last().map(|s| s.as_str()) == Some(prop_name) =>
            {
                let prefix = &segments[..segments.len() - 1];
                let tid = if prefix.len() == 1 {
                    self.ct_type_env
                        .get(&prefix[0])
                        .copied()
                        .or_else(|| self.generic_type_env.get(&prefix[0]).copied())
                        .or_else(|| self.lookup_type_in_scope(&prefix[0]))
                } else {
                    let mod_p = prefix[..prefix.len() - 1].join("::");
                    let leaf = prefix.last().unwrap();
                    self.lookup_type_qualified_with_mod(&mod_p, leaf)
                        .map(|(_, t)| t)
                }?;
                if matches!(self.types.get(tid).kind, TypeKind::Enum(_)) {
                    Some(tid)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub(super) fn lower_enum_lookup_field(
        &mut self,
        enum_ty: TypeId,
        field_arg: &Expr,
        val_arg: &Expr,
        span: Span,
    ) -> TypedExpr {
        let opt_ty = self.types.make_optional(enum_ty);
        let field_name = match &field_arg.kind {
            ExprKind::Ident(n) => Some(n.clone()),
            ExprKind::StringLit(b) => core::str::from_utf8(b).ok().map(String::from),
            _ => None,
        };
        let Some(fname) = field_name else {
            self.err(field_arg.span, "expected enum associated field name");
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: opt_ty,
                span,
            };
        };
        let el = match &self.types.get(enum_ty).kind {
            TypeKind::Enum(e) => e.clone(),
            _ => {
                self.err(span, "`lookup_field` requires an enum type");
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: opt_ty,
                    span,
                };
            }
        };
        let Some((fidx, field_ty)) = el
            .assoc_fields
            .iter()
            .enumerate()
            .find(|(_, (n, _))| n == &fname)
            .map(|(i, (_, t))| (i, *t))
        else {
            self.err(
                field_arg.span,
                format!("enum `{}` has no associated field `{fname}`", el.name),
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: opt_ty,
                span,
            };
        };
        let key_expr = self.check_expr(val_arg, Some(field_ty));
        let build = |this: &mut Self, key_val: TypedExpr| -> TypedExpr {
            let key_coerced = this.coerce_expr(key_val, field_ty);
            let key_lid = this.alloc_local(String::from("__elookup_key"), field_ty, false);
            let key_ref = TypedExpr {
                kind: TypedExprKind::Local(key_lid),
                ty: field_ty,
                span,
            };
            let not_found = this
                .lookup_fault_in_scope("NOT_FOUND")
                .or_else(|| this.lookup_fault_qualified("std::core::builtin", "NOT_FOUND"))
                .unwrap_or_else(|| {
                    let fid = crate::c3::hir::FaultId(this.faults.len() as u32 + 1);
                    this.faults.push(crate::c3::sema::FaultInfo {
                        id: fid,
                        name: String::from("NOT_FOUND"),
                        qualified: String::from("std::core::builtin::NOT_FOUND"),
                    });
                    fid
                });
            let res_lid = this.alloc_local(String::from("__elookup_res"), opt_ty, false);
            let res_ref = TypedExpr {
                kind: TypedExprKind::Local(res_lid),
                ty: opt_ty,
                span,
            };
            let err_init = TypedExpr {
                kind: TypedExprKind::OptionalErr(Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Fault(not_found.0)),
                    ty: TypeId::FAULT,
                    span,
                })),
                ty: opt_ty,
                span,
            };
            let mut chain: Option<TypedStmt> = None;
            for v in el.variants.iter().rev() {
                let Some(cv) = v.assoc_values.get(fidx).cloned() else {
                    continue;
                };
                let assoc_e = this.const_val_to_init_expr(cv, field_ty, span);
                let cond = this.check_binary_typed(BinaryOp::Eq, assoc_e, key_ref.clone(), span);
                let val_e = TypedExpr {
                    kind: TypedExprKind::OptionalOk(Box::new(TypedExpr {
                        kind: TypedExprKind::Cast {
                            expr: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Int(v.value)),
                                ty: el.backing,
                                span,
                            }),
                            from: el.backing,
                            to: enum_ty,
                        },
                        ty: enum_ty,
                        span,
                    })),
                    ty: opt_ty,
                    span,
                };
                let set_stmt = TypedStmt {
                    kind: TypedStmtKind::Expr(TypedExpr {
                        kind: TypedExprKind::Assign {
                            lhs: Box::new(res_ref.clone()),
                            rhs: Box::new(val_e),
                        },
                        ty: opt_ty,
                        span,
                    }),
                    span,
                };
                chain = Some(TypedStmt {
                    kind: TypedStmtKind::If {
                        label_id: None,
                        cond,
                        then_br: Box::new(set_stmt),
                        else_br: chain.map(Box::new),
                    },
                    span,
                });
            }
            let mut stmts = alloc::vec![
                TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: key_lid,
                        init: Some(key_coerced),
                        zero_init: false,
                    },
                    span,
                },
                TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: res_lid,
                        init: Some(err_init),
                        zero_init: false,
                    },
                    span,
                },
            ];
            if let Some(if_stmt) = chain {
                stmts.push(if_stmt);
            }
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts,
                    value: Some(Box::new(res_ref)),
                },
                ty: opt_ty,
                span,
            }
        };
        if self.types.is_optional(key_expr.ty) && !self.types.is_optional(field_ty) {
            self.lift_one_opt(key_expr, span, build)
        } else {
            build(self, key_expr)
        }
    }
}
