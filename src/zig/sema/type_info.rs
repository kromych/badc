//! `@typeInfo`: a value of the graph's own `std.lang.Type` (`std.builtin.Type`
//! in older libraries), whose payload structs are filled by field name.
//! Fields the definition adds beyond those below take their defaults.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::zig::ast::{ContainerLayout, ContainerMember, DeclKind, PtrSize};
use crate::zig::types::*;

use super::comptime_val::*;
use super::{DeclBinding, Sema};

impl Sema {
    /// The `Type` union of the graph's `std`.
    fn type_info_ty(&mut self) -> Option<TypeId> {
        if let Some(t) = self.type_info_ty {
            return Some(t);
        }
        let ty = self.std_builtin_type("Type")?;
        self.type_info_ty = Some(ty);
        Some(ty)
    }

    /// The type `std.builtin.<name>` (`std.lang.<name>`) of the graph's `std`.
    pub(crate) fn std_builtin_type(&mut self, name: &str) -> Option<TypeId> {
        let std_file = *self.config.named_modules.get("std")?;
        let std_cid = self.ensure_file_container(std_file);
        let ty = ["lang", "builtin"].into_iter().find_map(|ns| {
            let DeclBinding::Comptime(nv) = self.resolve_container_decl(std_cid, ns)? else {
                return None;
            };
            let ns_cid = self.types.container_id_of(nv.val.as_type()?)?;
            let DeclBinding::Comptime(tv) = self.resolve_container_decl(ns_cid, name)? else {
                return None;
            };
            tv.val.as_type()
        })?;
        self.ensure_type_laid_out(ty);
        Some(ty)
    }

    /// The declaration `std.lang.Type.<path>`, such as `Struct.FieldAttributes`.
    pub(crate) fn lang_type_member(&mut self, path: &[&str]) -> Option<TypeId> {
        let mut ty = self.type_info_ty()?;
        for name in path {
            let cid = self.types.container_id_of(ty)?;
            let DeclBinding::Comptime(v) = self.resolve_container_decl(cid, name)? else {
                return None;
            };
            ty = v.val.as_type()?;
        }
        self.ensure_type_laid_out(ty);
        Some(ty)
    }

    pub fn build_type_info_val(&mut self, ty: TypeId) -> Option<TypedComptime> {
        self.ensure_fields(ty);
        self.ensure_struct_defaults_at_decl(ty);
        let tu = self.type_info_ty()?;
        // A packed container's backing integer, declared or inferred.
        let backing = match self.types.get(ty) {
            TypeKind::Struct(s) if s.layout == ContainerLayout::Packed => {
                self.types.backing_int_of(ty)
            }
            TypeKind::Union(u) if u.layout == ContainerLayout::Packed => {
                self.types.backing_int_of(ty)
            }
            _ => None,
        };
        let (tag, fields): (&str, Vec<(&str, ComptimeVal)>) = match self.types.get(ty).clone() {
            TypeKind::Type => ("type", Vec::new()),
            TypeKind::Void => ("void", Vec::new()),
            TypeKind::Bool => ("bool", Vec::new()),
            TypeKind::NoReturn => ("noreturn", Vec::new()),
            TypeKind::ComptimeFloat => ("comptime_float", Vec::new()),
            TypeKind::ComptimeInt => ("comptime_int", Vec::new()),
            TypeKind::Undefined => ("undefined", Vec::new()),
            TypeKind::Null => ("null", Vec::new()),
            TypeKind::EnumLiteral => ("enum_literal", Vec::new()),
            TypeKind::Int { signed, bits } => {
                let pty = self.ti_field_ty(tu, "int")?;
                let sty = self.ti_field_ty(pty, "signedness")?;
                let sign = if signed { "signed" } else { "unsigned" };
                let fields = vec![
                    ("signedness", self.ti_enum(sty, sign)),
                    ("bits", ComptimeVal::Int(i128::from(bits))),
                ];
                ("int", fields)
            }
            TypeKind::Float { bits } => {
                ("float", vec![("bits", ComptimeVal::Int(i128::from(bits)))])
            }
            TypeKind::Pointer(p) => {
                let pty = self.ti_field_ty(tu, "pointer")?;
                let size_ty = self.ti_field_ty(pty, "size")?;
                let attrs_ty = self.ti_field_ty(pty, "attrs")?;
                let addrspace = self.ti_field_ty(attrs_ty, "addrspace")?;
                let TypeKind::Optional(addrspace) = *self.types.get(addrspace) else {
                    return None;
                };
                let size = match p.size {
                    PtrSize::One => "one",
                    PtrSize::Many => "many",
                    PtrSize::Slice => "slice",
                    PtrSize::C => "c",
                };
                let attrs = vec![
                    ("const", ComptimeVal::Bool(p.is_const)),
                    ("volatile", ComptimeVal::Bool(p.is_volatile)),
                    ("allowzero", ComptimeVal::Bool(p.is_allowzero)),
                    ("addrspace", opt(Some(self.ti_enum(addrspace, "generic")))),
                    (
                        "align",
                        opt(p.align.map(|a| ComptimeVal::Int(i128::from(a)))),
                    ),
                ];
                let fields = vec![
                    ("size", self.ti_enum(size_ty, size)),
                    ("attrs", self.ti_struct(attrs_ty, attrs)),
                    ("child", ComptimeVal::Type(p.child)),
                    (
                        "sentinel_ptr",
                        sentinel_ptr(&self.types, p.sentinel, p.child),
                    ),
                ];
                ("pointer", fields)
            }
            TypeKind::Array(a) => {
                let fields = vec![
                    ("len", ComptimeVal::Int(i128::from(a.len))),
                    ("child", ComptimeVal::Type(a.child)),
                    (
                        "sentinel_ptr",
                        sentinel_ptr(&self.types, a.sentinel, a.child),
                    ),
                ];
                ("array", fields)
            }
            TypeKind::Vector(v) => {
                let fields = vec![
                    ("len", ComptimeVal::Int(i128::from(v.len))),
                    ("child", ComptimeVal::Type(v.child)),
                ];
                ("vector", fields)
            }
            TypeKind::Optional(c) => ("optional", vec![("child", ComptimeVal::Type(c))]),
            TypeKind::ErrorUnion { err, payload } => {
                let fields = vec![
                    ("error_set", ComptimeVal::Type(err)),
                    ("payload", ComptimeVal::Type(payload)),
                ];
                ("error_union", fields)
            }
            TypeKind::AnyError => ("error_set", vec![("error_names", opt(None))]),
            TypeKind::ErrorSet(_) => {
                let Some(mut names) = self.error_set_members(ty) else {
                    return self.build_type_info_val(TypeId::ANYERROR);
                };
                // Reflection lists errors in intern order.
                names.sort_by_key(|n| self.errors_map.get(n));
                let pty = self.ti_field_ty(tu, "error_set")?;
                let names_ty = self.ti_field_ty(pty, "error_names")?;
                let names_ty = match self.types.get(names_ty) {
                    TypeKind::Optional(c) => *c,
                    _ => names_ty,
                };
                let elems = names.iter().map(|n| str_val(n)).collect();
                let slice = self.ti_slice(names_ty, elems);
                ("error_set", vec![("error_names", opt(Some(slice)))])
            }
            TypeKind::Struct(s) => {
                let pty = self.ti_field_ty(tu, "struct")?;
                let layout_ty = self.ti_field_ty(pty, "layout")?;
                let attrs_slice_ty = self.ti_field_ty(pty, "field_attrs")?;
                let attr_ty = slice_child(&self.types, attrs_slice_ty)?;
                let mut names = Vec::with_capacity(s.fields.len());
                let mut types = Vec::with_capacity(s.fields.len());
                let mut attrs = Vec::with_capacity(s.fields.len());
                for f in &s.fields {
                    names.push(str_val(&f.name));
                    types.push(ComptimeVal::Type(f.ty));
                    let default = f.comptime_val_idx.map(|ci| {
                        ComptimeVal::Ptr(ComptimePtr::Const {
                            val: Box::new(self.comptime_defaults[ci].val.clone()),
                            ty: f.ty,
                        })
                    });
                    let align = (f.align > 0).then(|| ComptimeVal::Int(i128::from(f.align)));
                    let attr = vec![
                        ("comptime", ComptimeVal::Bool(f.is_comptime)),
                        ("align", opt(align)),
                        ("default_value_ptr", opt(default)),
                    ];
                    attrs.push(self.ti_struct(attr_ty, attr));
                }
                let fields = vec![
                    ("is_tuple", ComptimeVal::Bool(s.is_tuple)),
                    ("layout", self.ti_layout(layout_ty, s.layout)),
                    ("backing_integer", opt(backing.map(ComptimeVal::Type))),
                    (
                        "field_names",
                        self.ti_named_slice(pty, "field_names", names)?,
                    ),
                    (
                        "field_types",
                        self.ti_named_slice(pty, "field_types", types)?,
                    ),
                    ("field_attrs", self.ti_slice(attrs_slice_ty, attrs)),
                    ("decl_names", self.ti_decl_names(pty, s.container_id)?),
                ];
                ("struct", fields)
            }
            TypeKind::Enum(e) => {
                let pty = self.ti_field_ty(tu, "enum")?;
                let mode_ty = self.ti_field_ty(pty, "mode")?;
                let mode = if e.non_exhaustive {
                    "nonexhaustive"
                } else {
                    "exhaustive"
                };
                let names = e.fields.iter().map(|f| str_val(&f.name)).collect();
                let values = e.fields.iter().map(|f| f.value().clone()).collect();
                let fields = vec![
                    ("tag_type", ComptimeVal::Type(e.backing_ty)),
                    ("mode", self.ti_enum(mode_ty, mode)),
                    (
                        "field_names",
                        self.ti_named_slice(pty, "field_names", names)?,
                    ),
                    (
                        "field_values",
                        self.ti_named_slice(pty, "field_values", values)?,
                    ),
                    ("decl_names", self.ti_decl_names(pty, e.container_id)?),
                ];
                ("enum", fields)
            }
            TypeKind::Union(u) => {
                let pty = self.ti_field_ty(tu, "union")?;
                let layout_ty = self.ti_field_ty(pty, "layout")?;
                let attrs_slice_ty = self.ti_field_ty(pty, "field_attrs")?;
                let attr_ty = slice_child(&self.types, attrs_slice_ty)?;
                let names = u.fields.iter().map(|f| str_val(&f.name)).collect();
                let types = u.fields.iter().map(|f| ComptimeVal::Type(f.ty)).collect();
                let attrs = u
                    .fields
                    .iter()
                    .map(|f| {
                        let align = (f.align > 0).then(|| ComptimeVal::Int(i128::from(f.align)));
                        self.ti_struct(attr_ty, vec![("align", opt(align))])
                    })
                    .collect();
                let fields = vec![
                    ("layout", self.ti_layout(layout_ty, u.layout)),
                    ("tag_type", opt(u.tag_ty.map(ComptimeVal::Type))),
                    ("backing_integer", opt(backing.map(ComptimeVal::Type))),
                    (
                        "field_names",
                        self.ti_named_slice(pty, "field_names", names)?,
                    ),
                    (
                        "field_types",
                        self.ti_named_slice(pty, "field_types", types)?,
                    ),
                    ("field_attrs", self.ti_slice(attrs_slice_ty, attrs)),
                    ("decl_names", self.ti_decl_names(pty, u.container_id)?),
                ];
                ("union", fields)
            }
            TypeKind::Fn(f) => {
                let pty = self.ti_field_ty(tu, "fn")?;
                let attrs_ty = self.ti_field_ty(pty, "attrs")?;
                let cc_ty = self.ti_field_ty(attrs_ty, "callconv")?;
                let pattrs_slice_ty = self.ti_field_ty(pty, "param_attrs")?;
                let pattr_ty = slice_child(&self.types, pattrs_slice_ty)?;
                let callconv = self.ti_callconv(cc_ty, f.callconv, f.stack_align)?;
                let attrs = vec![
                    ("callconv", callconv),
                    ("varargs", ComptimeVal::Bool(f.is_varargs)),
                ];
                let known = |t: TypeId| (t != TypeId::GENERIC).then_some(ComptimeVal::Type(t));
                let params = f.params.iter().map(|&p| opt(known(p))).collect();
                let pattrs = (0..f.params.len())
                    .map(|i| {
                        let noalias = i < 32 && f.noalias_params & (1 << i) != 0;
                        self.ti_struct(pattr_ty, vec![("noalias", ComptimeVal::Bool(noalias))])
                    })
                    .collect();
                let fields = vec![
                    ("attrs", self.ti_struct(attrs_ty, attrs)),
                    ("is_generic", ComptimeVal::Bool(f.is_generic(&self.types))),
                    ("return_type", opt(known(f.ret))),
                    (
                        "param_types",
                        self.ti_named_slice(pty, "param_types", params)?,
                    ),
                    ("param_attrs", self.ti_slice(pattrs_slice_ty, pattrs)),
                ];
                ("fn", fields)
            }
            TypeKind::Generic => return None,
            TypeKind::AnyOpaque => {
                let pty = self.ti_field_ty(tu, "opaque")?;
                (
                    "opaque",
                    vec![("decl_names", self.ti_decl_names(pty, None)?)],
                )
            }
            TypeKind::Opaque { container_id, .. } => {
                let pty = self.ti_field_ty(tu, "opaque")?;
                let decls = self.ti_decl_names(pty, container_id)?;
                ("opaque", vec![("decl_names", decls)])
            }
        };
        let payload_ty = self.ti_field_ty(tu, tag)?;
        let payload = if fields.is_empty() && payload_ty == TypeId::VOID {
            ComptimeVal::Void
        } else {
            self.ti_struct(payload_ty, fields)
        };
        let val = self.ti_union(tu, tag, payload)?;
        Some(TypedComptime::new(tu, val))
    }

    /// The type of field `name` of struct or union `ty`.
    pub(crate) fn ti_field_ty(&mut self, ty: TypeId, name: &str) -> Option<TypeId> {
        self.ensure_type_laid_out(ty);
        let fty = match self.types.get(ty) {
            TypeKind::Struct(s) => s.fields.iter().find(|f| f.name == name)?.ty,
            TypeKind::Union(u) => u.fields.iter().find(|f| f.name == name)?.ty,
            _ => return None,
        };
        self.ensure_type_laid_out(fty);
        Some(fty)
    }

    /// A value of struct `ty` with the given fields, the rest at their
    /// defaults.
    fn ti_struct(&mut self, ty: TypeId, given: Vec<(&str, ComptimeVal)>) -> ComptimeVal {
        self.ensure_type_laid_out(ty);
        self.ensure_struct_defaults_at_decl(ty);
        let TypeKind::Struct(s) = self.types.get(ty).clone() else {
            return ComptimeVal::Undef;
        };
        let vals = s
            .fields
            .iter()
            .map(|f| match given.iter().find(|(n, _)| *n == f.name) {
                Some((_, v)) => v.clone(),
                None => match f.comptime_val_idx {
                    Some(ci) => self.comptime_defaults[ci].val.clone(),
                    None => default_undef_val(&self.types, f.ty),
                },
            })
            .collect();
        ComptimeVal::Struct(vals)
    }

    fn ti_union(&self, ty: TypeId, name: &str, payload: ComptimeVal) -> Option<ComptimeVal> {
        let TypeKind::Union(u) = self.types.get(ty) else {
            return None;
        };
        let field_idx = u.fields.iter().position(|f| f.name == name)?;
        Some(ComptimeVal::Union {
            field_idx,
            payload: Box::new(payload),
        })
    }

    fn ti_enum(&self, ty: TypeId, name: &str) -> ComptimeVal {
        match self.types.get(ty) {
            TypeKind::Enum(e) => e
                .fields
                .iter()
                .find(|f| f.name == name)
                .map_or(ComptimeVal::Undef, |f| f.value().clone()),
            _ => ComptimeVal::EnumLiteral(String::from(name)),
        }
    }

    fn ti_layout(&self, ty: TypeId, layout: ContainerLayout) -> ComptimeVal {
        let name = match layout {
            ContainerLayout::Auto => "auto",
            ContainerLayout::Extern => "extern",
            ContainerLayout::Packed => "packed",
        };
        self.ti_enum(ty, name)
    }

    /// A slice of type `slice_ty` over `elems`.
    fn ti_slice(&mut self, slice_ty: TypeId, elems: Vec<ComptimeVal>) -> ComptimeVal {
        let child = slice_child(&self.types, slice_ty).unwrap_or(TypeId::VOID);
        let len = elems.len();
        let arr_ty = self.types.intern_array(len as u64, child, None);
        ComptimeVal::Slice {
            ptr: ComptimePtr::Const {
                val: Box::new(ComptimeVal::Array(elems.into())),
                ty: arr_ty,
            },
            len,
        }
    }

    fn ti_named_slice(
        &mut self,
        payload_ty: TypeId,
        field: &str,
        elems: Vec<ComptimeVal>,
    ) -> Option<ComptimeVal> {
        let slice_ty = self.ti_field_ty(payload_ty, field)?;
        Some(self.ti_slice(slice_ty, elems))
    }

    /// The names of the public declarations of `cid`, in source order.
    fn ti_decl_names(
        &mut self,
        payload_ty: TypeId,
        cid: Option<ContainerId>,
    ) -> Option<ComptimeVal> {
        let mut names = Vec::new();
        if let Some(c) = cid {
            let file = self.containers[c.0 as usize].file;
            for m in &self.containers[c.0 as usize].members {
                let ContainerMember::Decl(did) = m else {
                    continue;
                };
                let d = self.files[file.0 as usize].ast.decl(*did);
                let name = match &d.kind {
                    DeclKind::Var(v) => Some(v.name.as_str()),
                    DeclKind::Fn(f) => f.proto.name.as_deref(),
                };
                if d.is_pub
                    && let Some(n) = name
                {
                    names.push(str_val(n));
                }
            }
        }
        self.ti_named_slice(payload_ty, "decl_names", names)
    }

    /// A `std.lang.CallingConvention` value: the target's C convention by
    /// the name Zig gives it, the others by their own, with the options'
    /// `incoming_stack_alignment`.
    fn ti_callconv(
        &mut self,
        ty: TypeId,
        cc: CallConvKind,
        stack_align: Option<u64>,
    ) -> Option<ComptimeVal> {
        let name = cc.zig_name(self.config.target);
        if matches!(self.types.get(ty), TypeKind::Enum(_)) {
            return Some(self.ti_enum(ty, name));
        }
        let payload_ty = self.ti_field_ty(ty, name)?;
        let payload = if payload_ty == TypeId::VOID {
            ComptimeVal::Void
        } else {
            let align = opt(stack_align.map(|a| ComptimeVal::Int(i128::from(a))));
            self.ti_struct(payload_ty, vec![("incoming_stack_alignment", align)])
        };
        self.ti_union(ty, name, payload)
    }
}

fn opt(v: Option<ComptimeVal>) -> ComptimeVal {
    ComptimeVal::Optional(v.map(Box::new))
}

fn str_val(s: &str) -> ComptimeVal {
    ComptimeVal::Slice {
        ptr: ComptimePtr::Bytes {
            bytes: s.as_bytes().to_vec().into(),
            offset: 0,
            nul_terminated: true,
            within: None,
        },
        len: s.len(),
    }
}

fn sentinel_ptr(types: &TypeTable, sentinel: Option<Sentinel>, child: TypeId) -> ComptimeVal {
    opt(sentinel.map(|s| {
        ComptimeVal::Ptr(ComptimePtr::Const {
            val: Box::new(types.sentinel_val(s).clone()),
            ty: child,
        })
    }))
}

fn slice_child(types: &TypeTable, ty: TypeId) -> Option<TypeId> {
    match types.get(ty) {
        TypeKind::Pointer(p) => Some(p.child),
        _ => None,
    }
}
