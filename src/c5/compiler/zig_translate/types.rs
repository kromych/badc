//! C types as Zig spells them for C interoperation: a pointer to an opaque
//! or a function type is `?*`, any other pointer `[*c]`, a function pointer
//! `?*const fn (...) callconv(.c) R`, an array `[N]T`.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{Tr, names};
use crate::badc_codegen::symbol::{FnParams, FnType};
use crate::badc_codegen::target::CallConv;
use crate::badc_codegen::types as ct;

/// The parameter lists a declaration spelled, by which its function types
/// find their parameters' names and typedefs.
pub(super) type ProtoList<'a> = &'a [(FnParams, Vec<super::super::zig_record::ParamSpelling>)];

/// A type the translation cannot express, with the reason.
pub(super) type R<T> = Result<T, String>;

/// The C type of a declaration: the derivations of `ty` up to level `top`
/// (0 the base type), the function `fnp.1` levels below `top` when it leads
/// to one, the typedef `td` the base was spelled through, and the array
/// bounds around it, outermost first (-1 for none given).
#[derive(Clone, Copy)]
pub(super) struct View<'a> {
    pub ty: i64,
    pub top: i64,
    pub fnp: Option<(&'a FnType, i64)>,
    pub td: Option<u32>,
    pub dims: &'a [i64],
    pub protos: ProtoList<'a>,
}

/// A function the translation spells: its type, the view of its return
/// type, and its parameters' names and typedef spellings when known.
pub(super) struct Proto<'a> {
    pub f: &'a FnType,
    pub ret: View<'a>,
    pub params: Option<&'a [super::super::zig_record::ParamSpelling]>,
    pub noreturn: bool,
    /// Whether the declaration has a body: an unprototyped one then takes
    /// no arguments rather than any.
    pub has_body: bool,
}

/// The parameter list and the return type of a spelled function.
pub(super) struct ProtoParts {
    pub params: Vec<String>,
    /// Each parameter's type, and whether it is `noalias`.
    pub tys: Vec<(bool, String)>,
    pub ret: String,
}

impl<'c> Tr<'c> {
    /// The Zig type `v` describes.
    pub(super) fn view_ty(&mut self, v: &View) -> R<String> {
        let (dims, td) = self.own_dims(v);
        let inner = self.level_ty(
            &View {
                td,
                dims: &[],
                ..*v
            },
            v.top,
        )?;
        Ok(self.wrap_dims(v, dims, inner))
    }

    /// The bounds `v` adds to its typedef's, and the typedef when it
    /// still applies: to the array a pointer of `v` points to, whose
    /// bounds the array tag at its base holds, where not to `v`'s own.
    fn own_dims<'v>(&self, v: &View<'v>) -> (&'v [i64], Option<u32>) {
        let Some(td) = v.td else {
            return (v.dims, None);
        };
        let tdims = sym_dims(&self.c.symbols[td as usize]);
        if tdims.is_empty() {
            return (v.dims, Some(td));
        }
        let pointee = |f: &crate::badc_codegen::types::StructField| field_dims(f).ends_with(&tdims);
        match v.dims.len().checked_sub(tdims.len()) {
            Some(k) if v.dims[k..] == tdims[..] => (&v.dims[..k], Some(td)),
            _ if self.array_field(v.ty).is_some_and(pointee) => (v.dims, Some(td)),
            _ => (v.dims, None),
        }
    }

    fn wrap_dims(&self, v: &View, dims: &[i64], inner: String) -> String {
        let (c, vol, _) = self.c.quals.level_qualifiers(v.ty, v.top);
        dims.iter().rev().fold(inner, |acc, &d| {
            if d < 0 {
                format!("[*c]{}{acc}", quals(c, vol))
            } else {
                format!("[{d}]{acc}")
            }
        })
    }

    /// The level at which the typedef of `v` stands for the type.
    fn td_level(&self, v: &View) -> Option<i64> {
        let td = &self.c.symbols[v.td? as usize];
        let tt = td.type_;
        let dt = ct::ptr_depth_of(tt);
        let depth = ct::ptr_depth_of(v.ty);
        if dt > v.top || dt > depth {
            return None;
        }
        let at = ct::add_ptr_levels(v.ty, dt - depth);
        (self.c.quals.unqualified_object_ty(at) == self.c.quals.unqualified_object_ty(tt))
            .then_some(dt)
    }

    /// The level of the pointer to the function of `v`.
    fn fn_level(v: &View) -> Option<i64> {
        let (_, n) = v.fnp?;
        let at = v.top - n.max(1) + 1;
        (at >= 1).then_some(at)
    }

    /// The Zig type of derivation `level` of `v`.
    fn level_ty(&mut self, v: &View, level: i64) -> R<String> {
        let td_level = self.td_level(v);
        if td_level == Some(level) {
            let td = v.td.unwrap_or_default() as usize;
            let name = self.typedef_name(td)?;
            let name = match super::builtin_typedef(&self.c.symbols[td].name) {
                Some(_) => name,
                None => names::id(&name),
            };
            if self.c.symbols[td].is_function_type {
                return Ok(format!("?*const {name}"));
            }
            return Ok(name);
        }
        if Self::fn_level(v) == Some(level)
            && let Some((f, depth)) = v.fnp
        {
            if f.block {
                let spelled = self
                    .c
                    .quals
                    .fn_type_spelling(v.ty, f, depth, &self.c.structs);
                return Err(format!("unsupported type: '{spelled}'"));
            }
            let ret = View {
                top: level - 1,
                fnp: f.ret.as_ref().map(|(g, d)| (&**g, *d)),
                td: v.td.filter(|_| td_level.is_some_and(|l| l < level)),
                ..*v
            };
            let params = v.protos.iter().find(|(p, _)| *p == f.params);
            let proto = self.fn_type(&Proto {
                f,
                ret,
                params: params.map(|(_, s)| s.as_slice()),
                noreturn: false,
                has_body: false,
            })?;
            return Ok(format!("?*const {proto}"));
        }
        if level == 0 {
            return match self
                .array_field(v.ty)
                .filter(|_| v.fnp.is_some() || v.td.is_some())
            {
                Some(f) => self.array_of(v, f),
                None => self.base_ty(v.ty),
            };
        }
        let below = self.level_ty(v, level - 1)?;
        let (c, vol, atomic) = self.c.quals.level_qualifiers(v.ty, level - 1);
        if atomic {
            return Err("TODO support atomic type".to_string());
        }
        let opaque = if td_level == Some(level - 1) {
            self.typedef_is_opaque(v.td.unwrap_or_default() as usize)
        } else {
            level == 1 && self.base_is_opaque(v.ty)
        };
        let q = quals(c, vol);
        Ok(match opaque {
            true => format!("?*{q}{below}"),
            false => format!("[*c]{q}{below}"),
        })
    }

    /// The element of the array tag that is the base of `ty`, if it is one.
    pub(super) fn array_field(
        &self,
        ty: i64,
    ) -> Option<&'c crate::badc_codegen::types::StructField> {
        let s = &self.c.structs[tag_id(ct::strip_ptr_levels(ty))?];
        s.is_array.then(|| &s.fields[0])
    }

    /// The array `v` points to, of elements `f` with the function and typedef
    /// `v` declares; the tag holds the element type alone, which `int *[2]`
    /// and `int (*[2])(void)` share.
    fn array_of(&mut self, v: &View, f: &crate::badc_codegen::types::StructField) -> R<String> {
        let dims = field_dims(f);
        let elem = View {
            ty: f.ty,
            top: ct::ptr_depth_of(f.ty),
            fnp: v
                .fnp
                .and_then(|(g, n)| (n > v.top).then_some((g, n - v.top))),
            td: v.td,
            dims: &dims,
            protos: v.protos,
        };
        let (c, vol) = self.typedef_quals(v.ty, v.td);
        Ok(format!("{}{}", quals(c, vol), self.view_ty(&elem)?))
    }

    /// The `const` and `volatile` a pointer of type `ty` to the array
    /// typedef `td` names gives that typedef: those of the elements the
    /// typedef does not have. Aro keeps the qualifiers written on an array
    /// typedef on it, where C17 6.7.3p10 gives them to the elements.
    pub(super) fn typedef_quals(&self, ty: i64, td: Option<u32>) -> (bool, bool) {
        let (Some(td), Some(f)) = (td, self.array_field(ty)) else {
            return (false, false);
        };
        let s = &self.c.symbols[td as usize];
        let base = |t| self.c.quals.unqualified_object_ty(t);
        if field_dims(f) != sym_dims(s) || base(f.ty) != base(s.type_) {
            return (false, false);
        }
        let own = |t: i64| self.c.quals.level_qualifiers(t, ct::ptr_depth_of(t));
        let ((ec, ev, _), (tc, tv, _)) = (own(f.ty), own(s.type_));
        (ec && !tc, ev && !tv)
    }

    /// Whether the type typedef `td` names has no Zig layout.
    fn typedef_is_opaque(&self, td: usize) -> bool {
        let s = &self.c.symbols[td];
        if s.is_function_type || s.array_size != 0 || ct::ptr_depth_of(s.type_) != 0 {
            return false;
        }
        self.base_is_opaque(s.type_)
    }

    /// Whether the base type of `ty` translates to an opaque type.
    pub(super) fn base_is_opaque(&self, ty: i64) -> bool {
        let base = ct::strip_ptr_levels(ty);
        if ct::is_void_ty(base) {
            return true;
        }
        let Some(id) = tag_id(base) else {
            return false;
        };
        let s = &self.c.structs[id];
        if s.is_enum || s.enum_underlying.is_some() {
            return self.opaque_demotes.contains(&id);
        }
        if s.is_array || s.is_vector || s.name == "__int128" {
            return false;
        }
        !s.is_complete
            || self.opaque_demotes.contains(&id)
            || s.fields.iter().any(|f| f.bit_width > 0)
            || !s.anon_bitfields.is_empty()
    }

    /// The Zig type of the base type of `ty`.
    pub(super) fn base_ty(&mut self, ty: i64) -> R<String> {
        let base = ct::strip_ptr_levels(ty);
        if self.c.quals.level_qualifiers(ty, 0).2 {
            return Err("TODO support atomic type".to_string());
        }
        if let Some(id) = tag_id(base) {
            return self.tag_base_ty(base, id);
        }
        if ct::is_void_ty(base) {
            return Ok("anyopaque".to_string());
        }
        let unsigned = ct::is_unsigned_ty(base);
        let pick = |s: &'static str, u: &'static str| if unsigned { u } else { s };
        let bare = ct::strip_unsigned(base);
        let name = if ct::is_bool_ty(base) {
            "bool"
        } else if ct::is_long_double_ty(base) {
            "c_longdouble"
        } else if ct::is_float_ty(base) {
            "f32"
        } else if ct::is_double_ty(base) {
            "f64"
        } else if ct::is_long_long_ty(base) {
            pick("c_longlong", "c_ulonglong")
        } else if ct::is_long_ty(base) {
            pick("c_long", "c_ulong")
        } else if ct::is_short_ty(base) {
            pick("c_short", "c_ushort")
        } else if bare == 1 {
            pick("c_int", "c_uint")
        } else if bare == 0 {
            if ct::is_plain_char_ty(base) || unsigned {
                "u8"
            } else {
                "i8"
            }
        } else {
            return Err(format!(
                "unsupported type: '{}'",
                self.c.quals.format_type(base, &self.c.structs)
            ));
        };
        Ok(name.to_string())
    }

    /// The base type that is tag `id`: a record or enum, or one of the
    /// types the tag registry models (an array a pointer points to, a
    /// vector, `__int128`).
    fn tag_base_ty(&mut self, base: i64, id: usize) -> R<String> {
        let s = &self.c.structs[id];
        if s.is_array {
            let f = &s.fields[0];
            let dims = field_dims(f);
            let v = View {
                ty: f.ty,
                top: ct::ptr_depth_of(f.ty),
                fnp: (f.fn_ptr_indirection > 0).then_some((&f.fn_type, f.fn_ptr_indirection)),
                td: f.decl_spelling.typedef,
                dims: &dims,
                protos: &[],
            };
            return self.view_ty(&v);
        }
        if s.is_vector {
            let f = &s.fields[0];
            let (len, elem) = (f.array_size, f.ty);
            let elem = self.base_ty(elem)?;
            return Ok(format!("@Vector({len}, {elem})"));
        }
        if s.name == "__int128" {
            return Ok(if ct::is_unsigned_ty(base) {
                "u128"
            } else {
                "i128"
            }
            .to_string());
        }
        if s.sve.is_some() {
            return Err(format!("unsupported type: '{}'", s.name));
        }
        let name = self.tag_name(id)?;
        Ok(names::id(&name))
    }

    /// `fn (params) callconv(.c) R`, the type of function `p`.
    pub(super) fn fn_type(&mut self, p: &Proto) -> R<String> {
        let parts = self.proto_parts(p)?;
        let cc = self.callconv(p.f, true);
        Ok(format!(
            "fn ({}){cc} {}",
            parts.params.join(", "),
            parts.ret
        ))
    }

    /// The ` callconv(...)` of function type `f`; a declaration names
    /// only a convention other than C's.
    pub(super) fn callconv(&self, f: &FnType, in_type: bool) -> String {
        let arm = self.c.target.is_aarch64();
        let cc = match f.conv {
            CallConv::Target if in_type => ".c",
            CallConv::Target => return String::new(),
            CallConv::Ms if arm => ".aarch64_aapcs_win",
            CallConv::Ms => ".x86_64_win",
            CallConv::SysV => ".x86_64_sysv",
            CallConv::Sve => ".aarch64_sve_pcs",
        };
        format!(" callconv({cc})")
    }

    pub(super) fn proto_parts(&mut self, p: &Proto) -> R<ProtoParts> {
        let (mut params, mut tys) = (Vec::new(), Vec::new());
        let named = p.params.filter(|s| s.len() == p.f.params.types.len());
        for (i, &ty) in p.f.params.types.iter().enumerate() {
            let spelled = named.map(|s| s[i]);
            let spelling = spelled.map(|s| s.spelling).unwrap_or_default();
            let v = View {
                ty,
                top: ct::ptr_depth_of(ty),
                fnp: p.f.params.fn_type(i),
                td: spelling.typedef,
                dims: &[],
                protos: p.ret.protos,
            };
            let t = self.view_ty(&v)?;
            let name = spelled
                .and_then(|s| s.sym)
                .map(|s| self.c.symbols[s as usize].name.as_str())
                .filter(|n| !n.is_empty());
            let noalias = if spelling.outer_restrict {
                "noalias "
            } else {
                ""
            };
            params.push(match name {
                Some(n) => format!("{noalias}{}: {t}", names::id(n)),
                None => format!("{noalias}{t}"),
            });
            tys.push((spelling.outer_restrict, t));
        }
        if p.f.params.variadic || (!p.f.params.prototyped && !p.has_body) {
            params.push("...".to_string());
        }
        let ret = if p.noreturn {
            "noreturn".to_string()
        } else if p.ret.top == 0
            && p.ret.fnp.is_none()
            && ct::is_void_ty(ct::strip_ptr_levels(p.ret.ty))
        {
            "void".to_string()
        } else {
            self.view_ty(&p.ret)
                .map_err(|_| "unsupported function proto return type".to_string())?
        };
        Ok(ProtoParts { params, tys, ret })
    }

    /// The zero value a struct field of type `v` defaults to.
    pub(super) fn zero_value(&self, v: &View, zig_ty: &str) -> String {
        let zeroes = || format!("@import(\"std\").mem.zeroes({zig_ty})");
        if !v.dims.is_empty() {
            return zeroes();
        }
        if v.top > 0 {
            return "null".to_string();
        }
        if let Some(td) = v.td {
            let s = &self.c.symbols[td as usize];
            if s.array_size != 0 {
                return zeroes();
            }
            if s.is_function_type || ct::ptr_depth_of(s.type_) > 0 {
                return "null".to_string();
            }
        }
        let base = ct::strip_ptr_levels(v.ty);
        if ct::is_bool_ty(base) {
            return "false".to_string();
        }
        match tag_id(base) {
            Some(id) if self.c.structs[id].name == "__int128" => "0".to_string(),
            Some(_) => zeroes(),
            None if ct::is_void_ty(base) => zeroes(),
            None => "0".to_string(),
        }
    }
}

/// `const ` and `volatile ` as a pointer's child qualifiers.
fn quals(c: bool, v: bool) -> &'static str {
    match (c, v) {
        (true, true) => "const volatile ",
        (true, false) => "const ",
        (false, true) => "volatile ",
        (false, false) => "",
    }
}

/// The struct, union or enum registry id of base type `base`.
pub(super) fn tag_id(base: i64) -> Option<usize> {
    match ct::enum_id_of(base) {
        Some(id) => Some(id),
        None if ct::is_struct_ty(base) && ct::struct_ptr_depth(base) == 0 => {
            Some(ct::struct_id_of(base))
        }
        None => None,
    }
}

/// The bounds of an array declarator, outermost first: -1 for one not
/// given, 0 for a GNU zero-length array.
pub(super) fn bounds(size: i64, dims: &[i64], zero_len: bool) -> Vec<i64> {
    let mut d = match (dims.is_empty(), size) {
        (_, 0) => Vec::new(),
        (true, n) => alloc::vec![n],
        (false, _) => dims.to_vec(),
    };
    if zero_len && let Some(first) = d.first_mut() {
        *first = 0;
    }
    d
}

pub(super) fn field_dims(f: &crate::badc_codegen::types::StructField) -> Vec<i64> {
    bounds(f.array_size, &f.array_dims, f.zero_len)
}

pub(super) fn sym_dims(s: &crate::badc_codegen::symbol::Symbol) -> Vec<i64> {
    bounds(s.array_size, &s.array_dims, s.is_zero_len_array)
}
