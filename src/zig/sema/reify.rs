//! The type-constructing builtins: `@Int`, `@EnumLiteral`, `@Tuple`,
//! `@Struct`, `@Enum`, `@Union`, `@Pointer` and `@Fn`. Each argument has the
//! result type the builtin declares, and attribute arguments are read by
//! field name.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::zig::ast::{ContainerLayout, ExprId, PtrSize};
use crate::zig::types::*;

use super::comptime_val::*;
use super::eval::EvalFrame;
use super::{EvalSite, Sema};

impl Sema {
    pub(crate) fn eval_reify_builtin(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        name: &str,
        args: &[ExprId],
    ) -> Option<TypedComptime> {
        let EvalSite { file, span, .. } = site;
        let argv = self.reify_args(site, frame, name, args)?;
        let arg = |i: usize| argv.get(i).cloned();
        let ty = match name {
            "EnumLiteral" => TypeId::ENUM_LITERAL,
            "Int" => {
                let signedness = arg(0)?;
                let bits = arg(1)?.val.as_int()?;
                let signed = self.tag_name(&signedness)? == "signed";
                let Ok(bits) = u16::try_from(bits) else {
                    self.err(
                        file,
                        span,
                        format!("integer type of {bits} bits exceeds 65535"),
                    );
                    return None;
                };
                self.types.intern_int(signed, bits)
            }
            "Tuple" => {
                let types = self.extract_type_list(&arg(0)?)?;
                let fields = types
                    .into_iter()
                    .enumerate()
                    .map(|(i, fty)| {
                        self.ensure_type_laid_out(fty);
                        plain_field(format!("{i}"), fty)
                    })
                    .collect();
                self.alloc_reified_struct(ContainerLayout::Auto, None, true, fields)
            }
            "Struct" => {
                let layout = self.container_layout(&arg(0)?)?;
                let backing_ty = opt_type(&arg(1)?.val);
                let names = self.extract_string_list(&arg(2)?)?;
                let types = self.extract_type_list(&arg(3)?)?;
                let attrs = arg(4)?;
                let attr_ty = self.list_elem_ty(attrs.ty).unwrap_or(TypeId::VOID);
                let attrs = self.seq_elems(&attrs).unwrap_or_default();
                let mut fields = Vec::with_capacity(names.len());
                for (i, (name, fty)) in names.into_iter().zip(types).enumerate() {
                    self.ensure_type_laid_out(fty);
                    let mut f = plain_field(name, fty);
                    if let Some(attr) = attrs.get(i) {
                        let (is_comptime, align, default) =
                            self.extract_struct_field_attrs(attr_ty, attr, fty);
                        f.is_comptime = is_comptime;
                        f.align = align;
                        if let Some(dv) = default {
                            f.comptime_val_idx = Some(self.comptime_defaults.len());
                            self.comptime_defaults.push(dv);
                        }
                    }
                    fields.push(f);
                }
                self.alloc_reified_struct(layout, backing_ty, false, fields)
            }
            "Enum" => {
                let tag_ty = arg(0)?.val.as_type()?;
                let mode = arg(1)?;
                let names = arg(2)?;
                let values = arg(3)?;
                let names = self.extract_string_list(&names)?;
                let values = self.seq_elems(&values)?;
                let fields = names
                    .into_iter()
                    .zip(values)
                    .map(|(name, v)| EnumFieldInfo {
                        name,
                        value: v.as_int().unwrap_or(0),
                    })
                    .collect();
                self.types.alloc_enum(EnumInfo {
                    name: format!("Enum_{}", self.types.len()),
                    backing_ty: tag_ty,
                    tag_explicit: true,
                    fields,
                    non_exhaustive: self.tag_name(&mode)? == "nonexhaustive",
                    container_id: None,
                })
            }
            "Union" => {
                let layout = arg(0)?;
                let layout = self.container_layout(&layout)?;
                let arg_ty = opt_type(&arg(1)?.val);
                let names = arg(2)?;
                let types = arg(3)?;
                let attrs = arg(4)?;
                let names = self.extract_string_list(&names)?;
                let types = self.extract_type_list(&types)?;
                let attr_ty = self.list_elem_ty(attrs.ty);
                let attrs = self.seq_elems(&attrs).unwrap_or_default();
                let tag_ty = arg_ty.filter(|_| layout != ContainerLayout::Packed);
                let tag_fields = match tag_ty.map(|t| self.types.get(t).clone()) {
                    Some(TypeKind::Enum(e)) => e.fields,
                    _ => Vec::new(),
                };
                let mut fields = Vec::with_capacity(names.len());
                for (i, (name, fty)) in names.into_iter().zip(types).enumerate() {
                    self.ensure_type_laid_out(fty);
                    let align = attrs
                        .get(i)
                        .zip(attr_ty)
                        .and_then(|(a, at)| self.named_field(at, a, "align"))
                        .and_then(|v| opt_int(&v))
                        .unwrap_or(0) as u64;
                    let tag_val = tag_fields
                        .iter()
                        .find(|f| f.name == name)
                        .map_or(i as i128, |f| f.value);
                    fields.push(UnionFieldInfo {
                        name,
                        ty: fty,
                        align,
                        tag_val,
                    });
                }
                let mut uinfo = UnionInfo {
                    name: format!("Union_{}", self.types.len()),
                    layout,
                    tag_ty,
                    safety_tag: None,
                    backing_ty: arg_ty.filter(|_| layout == ContainerLayout::Packed),
                    fields,
                    tag_offset: 0,
                    payload_offset: 0,
                    payload_size: 0,
                    size: 0,
                    align: 1,
                    container_id: None,
                };
                uinfo.safety_tag = self.safety_tag(&uinfo);
                self.types.layout_union(&mut uinfo);
                self.types.alloc_union(uinfo)
            }
            "Pointer" => {
                let size = arg(0)?;
                let size = match self.tag_name(&size)?.as_str() {
                    "one" => PtrSize::One,
                    "many" => PtrSize::Many,
                    "slice" => PtrSize::Slice,
                    _ => PtrSize::C,
                };
                let attrs = arg(1)?;
                let child = arg(2)?.val.as_type()?;
                let sentinel = match arg(3)?.val {
                    ComptimeVal::Optional(None) | ComptimeVal::Null => None,
                    ComptimeVal::Optional(Some(v)) => Some(self.types.intern_sentinel(*v)),
                    v => Some(self.types.intern_sentinel(v)),
                };
                let flag = |s: &Self, f: &str| {
                    s.named_field(attrs.ty, &attrs.val, f)
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                };
                let align = self
                    .named_field(attrs.ty, &attrs.val, "align")
                    .and_then(|v| opt_int(&v))
                    .map(|a| a as u32);
                self.ensure_type_laid_out(child);
                self.types.intern_ptr(PtrTypeInfo {
                    size,
                    is_const: flag(self, "const"),
                    is_volatile: flag(self, "volatile"),
                    is_allowzero: flag(self, "allowzero") || size == PtrSize::C,
                    align,
                    sentinel,
                    child,
                    packed: None,
                })
            }
            "Fn" => {
                let params = arg(0)?;
                let params = self.extract_type_list(&params)?;
                let pattrs = arg(1)?;
                let pattr_ty = self.list_elem_ty(pattrs.ty).unwrap_or(TypeId::VOID);
                let pattrs = self.seq_elems(&pattrs).unwrap_or_default();
                let noalias_params = (pattrs.iter().take(32).enumerate())
                    .filter(|(_, a)| {
                        let flag = self.named_field(pattr_ty, a, "noalias");
                        flag.and_then(|v| v.as_bool()).unwrap_or(false)
                    })
                    .fold(0, |m, (i, _)| m | 1 << i);
                let ret = arg(2)?.val.as_type()?;
                let attrs = arg(3)?;
                let callconv = self
                    .named_field(attrs.ty, &attrs.val, "callconv")
                    .zip(self.field_ty(attrs.ty, "callconv"))
                    .and_then(|(v, t)| self.tag_name(&TypedComptime::new(t, v)))
                    .map_or(CallConvKind::Auto, |n| {
                        callconv_kind(self.config.target, &n)
                    });
                let is_varargs = self
                    .named_field(attrs.ty, &attrs.val, "varargs")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                self.types.intern_fn(FnTypeInfo {
                    params,
                    ret,
                    is_varargs,
                    callconv,
                    comptime_params: 0,
                    noalias_params,
                })
            }
            _ => return None,
        };
        Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(ty)))
    }

    /// The arguments of `@name`, each evaluated against the result type the
    /// builtin declares for it; a later type may depend on an earlier value.
    fn reify_args(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        name: &str,
        args: &[ExprId],
    ) -> Option<Vec<TypedComptime>> {
        let EvalSite { file, cid, .. } = site;
        let mut out: Vec<TypedComptime> = Vec::with_capacity(args.len());
        for (i, &e) in args.iter().enumerate() {
            let target = self.reify_param_ty(name, i, &out);
            out.push(self.arg_val(file, cid, frame, e, target)?);
        }
        Some(out)
    }

    /// The type `@name` declares for argument `i`, given the arguments before it.
    fn reify_param_ty(&mut self, name: &str, i: usize, prior: &[TypedComptime]) -> Option<TypeId> {
        let list_len = |s: &mut Self, j: usize| {
            let v = prior.get(j)?.clone();
            s.seq_elems(&v).map(|l| l.len() as u64)
        };
        let names_ty = |s: &mut Self| {
            let name_ty = s.types.intern_slice(TypeId::U8, true, None);
            s.types.intern_slice(name_ty, true, None)
        };
        let ptr_to_array = |s: &mut Self, n: Option<u64>, elem: TypeId| {
            let arr = s.types.intern_array(n?, elem, None);
            Some(s.types.intern_one_ptr(arr, true))
        };
        let opt_type = |s: &mut Self| s.types.intern_optional(TypeId::TYPE);
        match (name, i) {
            ("Tuple" | "Fn", 0) => Some(self.types.intern_slice(TypeId::TYPE, true, None)),
            ("Struct" | "Union", 0) => self.lang_type_member(&["ContainerLayout"]),
            ("Struct" | "Union", 1) => Some(opt_type(self)),
            ("Struct" | "Union" | "Enum", 2) => Some(names_ty(self)),
            ("Struct" | "Union", 3) => {
                let n = list_len(self, 2);
                ptr_to_array(self, n, TypeId::TYPE)
            }
            ("Struct" | "Union", 4) => {
                let container = if name == "Struct" { "Struct" } else { "Union" };
                let attrs = self.lang_type_member(&[container, "FieldAttributes"])?;
                let n = list_len(self, 2);
                ptr_to_array(self, n, attrs)
            }
            ("Enum", 0) | ("Fn", 2) | ("Pointer", 2) => Some(TypeId::TYPE),
            ("Enum", 1) => self.lang_type_member(&["Enum", "Mode"]),
            ("Enum", 3) => {
                let tag = prior.first()?.val.as_type()?;
                let n = list_len(self, 2);
                ptr_to_array(self, n, tag)
            }
            ("Fn", 1) => {
                let attrs = self.lang_type_member(&["Fn", "ParamAttributes"])?;
                let n = list_len(self, 0);
                ptr_to_array(self, n, attrs)
            }
            ("Fn", 3) => self.lang_type_member(&["Fn", "Attributes"]),
            ("Pointer", 0) => self.lang_type_member(&["Pointer", "Size"]),
            ("Pointer", 1) => self.lang_type_member(&["Pointer", "Attributes"]),
            ("Pointer", 3) => {
                let elem = prior.get(2)?.val.as_type()?;
                Some(self.types.intern_optional(elem))
            }
            _ => None,
        }
    }

    fn alloc_reified_struct(
        &mut self,
        layout: ContainerLayout,
        backing_ty: Option<TypeId>,
        is_tuple: bool,
        fields: Vec<StructFieldInfo>,
    ) -> TypeId {
        if is_tuple && layout == ContainerLayout::Auto && backing_ty.is_none() {
            return self.intern_tuple(fields);
        }
        let mut sinfo = StructInfo {
            name: format!("Struct_{}", self.types.len()),
            layout,
            backing_ty,
            is_tuple,
            fields,
            size: 0,
            align: 1,
            container_id: None,
        };
        self.types.layout_struct(&mut sinfo);
        self.types.alloc_struct(sinfo)
    }

    /// The field or tag name an enum literal, enum value or union value
    /// names.
    pub(crate) fn tag_name(&self, v: &TypedComptime) -> Option<String> {
        match (&v.val, self.types.get(v.ty)) {
            (ComptimeVal::EnumLiteral(s), _) => Some(s.clone()),
            (ComptimeVal::Int(x), TypeKind::Enum(e)) => e
                .fields
                .iter()
                .find(|f| f.value == *x)
                .map(|f| f.name.clone()),
            (ComptimeVal::Union { field_idx, .. }, TypeKind::Union(u)) => {
                u.fields.get(*field_idx).map(|f| f.name.clone())
            }
            _ => None,
        }
    }

    fn container_layout(&self, v: &TypedComptime) -> Option<ContainerLayout> {
        Some(match self.tag_name(v)?.as_str() {
            "extern" => ContainerLayout::Extern,
            "packed" => ContainerLayout::Packed,
            _ => ContainerLayout::Auto,
        })
    }

    /// The value of field `name` of `val`, a value of struct type `ty`.
    pub(crate) fn named_field(
        &self,
        ty: TypeId,
        val: &ComptimeVal,
        name: &str,
    ) -> Option<ComptimeVal> {
        let TypeKind::Struct(s) = self.types.get(ty) else {
            return None;
        };
        let idx = s.fields.iter().position(|f| f.name == name)?;
        match val {
            ComptimeVal::Struct(vs) => vs.get(idx).cloned(),
            _ => None,
        }
    }

    fn field_ty(&self, ty: TypeId, name: &str) -> Option<TypeId> {
        match self.types.get(ty) {
            TypeKind::Struct(s) => s.fields.iter().find(|f| f.name == name).map(|f| f.ty),
            _ => None,
        }
    }

    /// The element type of an array, a slice, or a pointer to an array.
    pub(crate) fn list_elem_ty(&self, ty: TypeId) -> Option<TypeId> {
        match self.types.get(ty) {
            TypeKind::Array(a) => Some(a.child),
            TypeKind::Pointer(p) => match self.types.get(p.child) {
                TypeKind::Array(a) if p.size == PtrSize::One => Some(a.child),
                _ => Some(p.child),
            },
            _ => None,
        }
    }
}

/// Whether `@name` is answered from types alone: reflection and the
/// type-constructing builtins.
pub(crate) fn is_reflection_builtin(name: &str) -> bool {
    matches!(
        name,
        "TypeOf"
            | "typeInfo"
            | "typeName"
            | "sizeOf"
            | "bitSizeOf"
            | "alignOf"
            | "offsetOf"
            | "bitOffsetOf"
            | "hasDecl"
            | "hasField"
            | "This"
            | "import"
            | "Vector"
            | "Struct"
            | "Tuple"
            | "Int"
            | "EnumLiteral"
            | "Enum"
            | "Union"
            | "Pointer"
            | "Fn"
    )
}

/// The name Zig gives the calling convention `cc` on `target`: the C one
/// by the target's convention.
pub(crate) fn callconv_name(target: crate::Target, cc: CallConvKind) -> &'static str {
    match cc {
        CallConvKind::Auto => "auto",
        CallConvKind::Inline => "inline",
        CallConvKind::Naked => "naked",
        CallConvKind::C => match target {
            crate::Target::MacOSAarch64 => "aarch64_aapcs_darwin",
            crate::Target::LinuxAarch64 => "aarch64_aapcs",
            crate::Target::WindowsAarch64 => "aarch64_aapcs_win",
            crate::Target::LinuxX64 => "x86_64_sysv",
            crate::Target::WindowsX64 => "x86_64_win",
        },
    }
}

/// The calling convention a `std.lang.CallingConvention` tag names: the C
/// one by `c` or by the target's own name for it ([`callconv_name`]).
pub(crate) fn callconv_kind(target: crate::Target, name: &str) -> CallConvKind {
    match name {
        "c" | "C" => CallConvKind::C,
        "inline" | "Inline" => CallConvKind::Inline,
        "naked" | "Naked" => CallConvKind::Naked,
        _ if name == callconv_name(target, CallConvKind::C) => CallConvKind::C,
        _ => CallConvKind::Auto,
    }
}

fn plain_field(name: String, ty: TypeId) -> StructFieldInfo {
    StructFieldInfo {
        name,
        ty,
        is_comptime: false,
        offset: 0,
        bit_offset: 0,
        bit_width: 0,
        align: 0,
        default_expr: None,
        comptime_val_idx: None,
    }
}

/// The type a `?type` argument holds.
fn opt_type(v: &ComptimeVal) -> Option<TypeId> {
    match v {
        ComptimeVal::Type(t) => Some(*t),
        ComptimeVal::Optional(Some(t)) => t.as_type(),
        _ => None,
    }
}

fn opt_int(v: &ComptimeVal) -> Option<i128> {
    match v {
        ComptimeVal::Optional(Some(x)) => x.as_int(),
        ComptimeVal::Optional(None) | ComptimeVal::Null => None,
        x => x.as_int(),
    }
}
