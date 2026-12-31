//! The type-constructing builtins: `@Int`, `@EnumLiteral`, `@Tuple`,
//! `@Struct`, `@Enum`, `@Union`, `@Pointer` and `@Fn`. Each argument has the
//! result type the builtin declares, and attribute arguments are read by
//! field name.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::zig::ast::{ContainerLayout, ExprId, ExprKind, PtrSize};
use crate::zig::types::*;

use super::comptime_val::*;
use super::eval::EvalFrame;
use super::{EvalSite, Sema};

/// What tells apart the types that one `@Struct`, `@Enum` or `@Union` makes,
/// as Zig hashes its arguments: the same ones give the same type again.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ReifiedShape {
    /// Each field with its type, whether it is `comptime`, its alignment, and
    /// its default value.
    Struct(
        ContainerLayout,
        Option<TypeId>,
        Vec<(String, TypeId, bool, u64, Option<ComptimeKey>)>,
    ),
    Enum(TypeId, bool, Vec<(String, ComptimeKey)>),
    /// Each field with its type and its alignment.
    Union(ContainerLayout, Option<TypeId>, Vec<(String, TypeId, u64)>),
}

impl Sema {
    /// Names the type that `expr` makes, when it is a call of a builtin that
    /// makes one: Zig names it after the declaration or the function call
    /// whose value it is. `expr` is to be evaluated next.
    pub(super) fn name_reified(
        &mut self,
        file: FileId,
        expr: ExprId,
        name: impl FnOnce(&Self) -> String,
    ) {
        let e = self.files[file.0 as usize].ast.expr(expr);
        if let ExprKind::BuiltinCall { name: builtin, .. } = &e.kind
            && matches!(builtin.as_str(), "Struct" | "Enum" | "Union")
        {
            let span = e.span;
            self.reified_name = Some((file, span, name(self)));
        }
    }

    /// The type of `shape` that the builtin at `site` makes: `make` gives it
    /// the name it takes, or one after what holds the call.
    fn intern_reified(
        &mut self,
        site: EvalSite,
        name: Option<String>,
        shape: ReifiedShape,
        make: impl FnOnce(&mut Self, String) -> TypeId,
    ) -> TypeId {
        let EvalSite { file, cid, span } = site;
        let word = match &shape {
            ReifiedShape::Struct(..) => "struct",
            ReifiedShape::Enum(..) => "enum",
            ReifiedShape::Union(..) => "union",
        };
        let key = (file, span.start, span.end, shape);
        if let Some(&ty) = self.reified_types.get(&key) {
            return ty;
        }
        let name = name.unwrap_or_else(|| {
            let scope = self.scope_name(file, cid, span, true);
            format!("{scope}__{word}_{}", self.types.len())
        });
        let ty = make(self, name);
        self.reified_types.insert(key, ty);
        ty
    }

    pub(crate) fn eval_reify_builtin(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        name: &str,
        args: &[ExprId],
    ) -> Option<TypedComptime> {
        let EvalSite { file, span, .. } = site;
        // The arguments may make types with names of their own.
        let type_name = (self.reified_name.take())
            .filter(|(f, at, _)| (*f, *at) == (file, span))
            .map(|(.., name)| name);
        let argv = self.reify_args(site, frame, name, args)?;
        let arg = |i: usize| argv.get(i).cloned();
        let ty = match name {
            "EnumLiteral" => TypeId::ENUM_LITERAL,
            "Int" => {
                let signedness = arg(0)?;
                let at = self.files[file.0 as usize].ast.expr(*args.get(1)?).span;
                let bits = self.checked_integer(file, at, arg(1)?, TypeId::U16)?;
                let bits = u16::try_from(bits.as_int()?).ok()?;
                let signed = self.tag_name(&signedness)? == "signed";
                if signed && bits == 0 {
                    self.err(file, at, "signed integer cannot have bit width 0");
                    return None;
                }
                self.types.intern_int(signed, bits)
            }
            "Tuple" => {
                let types = self.extract_type_list(&arg(0)?)?;
                let fields = types
                    .into_iter()
                    .enumerate()
                    .map(|(i, fty)| plain_field(format!("{i}"), fty))
                    .collect();
                self.intern_reified_tuple(fields)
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
                let mut shape = Vec::with_capacity(fields.len());
                for f in &fields {
                    let default = f
                        .comptime_val_idx
                        .map(|i| self.comptime_defaults[i].clone());
                    let default = default.map(|v| self.value_key(v.ty, &v.val));
                    shape.push((f.name.clone(), f.ty, f.is_comptime, f.align, default));
                }
                let shape = ReifiedShape::Struct(layout, backing_ty, shape);
                self.intern_reified(site, type_name, shape, |s, name| {
                    let ty = s.types.alloc_struct(StructInfo {
                        name,
                        layout,
                        backing_ty,
                        is_tuple: false,
                        fields,
                        size: 0,
                        align: 1,
                        container_id: None,
                    });
                    s.types.set_unresolved(ty, true);
                    ty
                })
            }
            "Enum" => {
                let tag_ty = arg(0)?.val.as_type()?;
                let mode = arg(1)?;
                let names = arg(2)?;
                let values = arg(3)?;
                let names = self.extract_string_list(&names)?;
                let elem_ty = self.list_elem_ty(values.ty).unwrap_or(tag_ty);
                let values = self.seq_elems(&values)?;
                let mut fields = Vec::with_capacity(names.len());
                for (name, v) in names.into_iter().zip(values) {
                    let v = TypedComptime::new(elem_ty, v);
                    let v = self.coerce_comptime(file, span, v, tag_ty).val;
                    if !matches!(v, ComptimeVal::Int(_) | ComptimeVal::BigInt(_)) {
                        return None;
                    }
                    fields.push(EnumFieldInfo::new(name, v));
                }
                let non_exhaustive = self.tag_name(&mode)? == "nonexhaustive";
                let shape = (fields.iter())
                    .map(|f| (f.name.clone(), self.value_key(tag_ty, f.value())))
                    .collect();
                let shape = ReifiedShape::Enum(tag_ty, non_exhaustive, shape);
                self.intern_reified(site, type_name, shape, |s, name| {
                    s.types.alloc_enum(EnumInfo {
                        name,
                        backing_ty: tag_ty,
                        tag_explicit: true,
                        fields,
                        non_exhaustive,
                        container_id: None,
                    })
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
                if let Some(t) = tag_ty {
                    self.ensure_type_laid_out(t);
                }
                let tag_enum = match tag_ty.map(|t| self.types.get(t)) {
                    Some(TypeKind::Enum(e)) => Some(e.clone()),
                    _ => None,
                };
                let tags: BTreeMap<&str, &ComptimeVal> = (tag_enum.iter().flat_map(|e| &e.fields))
                    .map(|f| (f.name.as_str(), f.value()))
                    .collect();
                let mut fields = Vec::with_capacity(names.len());
                for (i, (name, fty)) in names.into_iter().zip(types).enumerate() {
                    let align = attrs
                        .get(i)
                        .zip(attr_ty)
                        .and_then(|(a, at)| self.named_field(at, a, "align"))
                        .and_then(|v| opt_int(&v))
                        .unwrap_or(0) as u64;
                    let tag = (tags.get(name.as_str()).copied().cloned())
                        .unwrap_or(ComptimeVal::Int(i as i128));
                    fields.push(UnionFieldInfo::new(name, fty, align, tag));
                }
                let shape = fields.iter().map(|f| (f.name.clone(), f.ty, f.align));
                let shape = ReifiedShape::Union(layout, arg_ty, shape.collect());
                self.intern_reified(site, type_name, shape, |s, name| {
                    let mut uinfo = UnionInfo {
                        name,
                        layout,
                        tag_ty,
                        safety_tag: None,
                        backing_ty: arg_ty.filter(|_| layout == ContainerLayout::Packed),
                        fields,
                        tag_offset: None,
                        payload_offset: 0,
                        size: 0,
                        align: 1,
                        container_id: None,
                    };
                    uinfo.safety_tag = s.safety_tag(&uinfo);
                    let ty = s.types.alloc_union(uinfo);
                    s.types.set_unresolved(ty, true);
                    ty
                })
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
                let sent = arg(3)?;
                let sentinel = match sent.val {
                    v if sent.ty == child => Some(self.intern_sentinel(v, child)),
                    ComptimeVal::Optional(None) | ComptimeVal::Null => None,
                    ComptimeVal::Optional(Some(v)) => Some(self.intern_sentinel(*v, child)),
                    v => Some(self.intern_sentinel(v, child)),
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
                self.types.intern_ptr(PtrTypeInfo {
                    size,
                    is_const: flag(self, "const"),
                    is_volatile: flag(self, "volatile"),
                    is_allowzero: flag(self, "allowzero"),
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
                let cc = (self.named_field(attrs.ty, &attrs.val, "callconv"))
                    .zip(self.field_ty(attrs.ty, "callconv"));
                let (callconv, stack_align) = match cc {
                    Some((v, t)) => self.resolve_callconv(file, span, &TypedComptime::new(t, v))?,
                    None => (CallConvKind::Auto, None),
                };
                let is_varargs = self
                    .named_field(attrs.ty, &attrs.val, "varargs")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                self.types.intern_fn(FnTypeInfo {
                    params,
                    ret,
                    is_varargs,
                    callconv,
                    stack_align,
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
            let arg = self.arg_val(file, cid, frame, e, target)?;
            out.push(match (name, i, target) {
                ("Int", 0, Some(ty)) => {
                    let at = self.files[file.0 as usize].ast.expr(e).span;
                    self.coerce_comptime(file, at, arg, ty)
                }
                _ => arg,
            });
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
            ("Int", 0) => self.std_builtin_type("Signedness"),
            ("Int", 1) => Some(TypeId::U16),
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

    /// The field or tag name an enum literal, enum value or union value
    /// names.
    pub(crate) fn tag_name(&self, v: &TypedComptime) -> Option<String> {
        match (&v.val, self.types.get(v.ty)) {
            (ComptimeVal::EnumLiteral(s), _) => Some(s.clone()),
            (ComptimeVal::Int(_) | ComptimeVal::BigInt(_), TypeKind::Enum(e)) => {
                e.field_with(&self.types, &v.val).map(|f| f.name.clone())
            }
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
            | "FieldType"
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
