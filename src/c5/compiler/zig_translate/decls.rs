//! Records, enums, typedefs, functions and objects as Zig declarations.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::super::zig_record::{ParamSpelling, SrcAt};
use super::bodies::{self, Param};
use super::types::{Proto, ProtoList, ProtoParts, R, View, field_dims, sym_dims, tag_id};
use super::{Container, Node, Tr, builtin_typedef, names};
use crate::badc_codegen::symbol::Linkage;
use crate::badc_codegen::types as ct;

/// An enumerator: its name, its Zig type and its value.
pub(super) type Enumerator = (String, String, String);

/// A member of a record as declared: a named field, or an anonymous
/// struct or union whose members the record's field list holds promoted.
struct Member<'a> {
    field: Option<&'a crate::badc_codegen::types::StructField>,
    anon: Option<usize>,
    /// The position of the member's first entry in the record's fields.
    index: usize,
    protos: ProtoList<'a>,
    offset: usize,
    size: usize,
    align: usize,
}

/// A member of a record as its Zig container declares it: the position of
/// its first entry in the record's fields, the entries it spans, its name,
/// and the record of an anonymous member.
pub(super) struct ZigMember {
    pub index: usize,
    pub count: usize,
    pub name: String,
    pub anon: Option<usize>,
}

/// The name of member `m`, the record's next `unnamed_N` where it has none.
fn member_name(m: &Member, unnamed: &mut usize) -> String {
    match m.field {
        Some(f) if !f.name.is_empty() => f.name.clone(),
        _ => {
            *unnamed += 1;
            format!("unnamed_{}", *unnamed - 1)
        }
    }
}

impl<'c> Tr<'c> {
    /// The name tag `id` is translated under, translating it first.
    pub(super) fn tag_name(&mut self, id: usize) -> R<String> {
        if let Some(n) = self.containers.get(&id) {
            return Ok(n.clone());
        }
        if self.tag_keyword(id) == "enum" {
            self.trans_enum(id);
        } else {
            self.trans_record(id);
        }
        Ok(self.containers[&id].clone())
    }

    /// The name tag `id` is declared under: its typedef's for an untagged
    /// one, else the keyword and the tag.
    fn tag_decl_name(&mut self, id: usize, kind: &str) -> (String, String, bool) {
        if let Some(n) = self.unnamed_typedefs.get(&id) {
            return (n.clone(), n.clone(), false);
        }
        let (bare, unnamed) = self.tag_bare(id);
        let mut name = format!("{kind}_{bare}");
        if !unnamed && kind != "enum" {
            name = self.mangle_weak(&name);
        }
        (bare, name, unnamed)
    }

    /// The tag of `id`, else `unnamed_N`, and whether it has none.
    fn tag_bare(&mut self, id: usize) -> (String, bool) {
        let s = &self.c.structs[id];
        match s.is_anonymous || s.name.is_empty() {
            true => (format!("unnamed_{}", self.next_mangle()), true),
            false => (s.name.clone(), false),
        }
    }

    /// The name a function body declares record `id` under before its
    /// block mangles it: the keyword and the tag.
    pub(super) fn block_tag_base(&mut self, id: usize) -> String {
        let kind = self.tag_keyword(id);
        format!("{kind}_{}", self.tag_bare(id).0)
    }

    /// Record `id`, defined in a function body, as the `const` the body
    /// declares under `name`; `None` where it has no Zig layout.
    pub(super) fn block_record(&mut self, id: usize, name: &str) -> Option<String> {
        if !self.c.structs[id].anon_members.is_empty() {
            return None;
        }
        self.containers.insert(id, name.to_string());
        let mut k = self.container(id, name, false);
        self.record_body(id, self.tag_keyword(id), &mut k).ok()?;
        let mut out = String::new();
        super::render_container(&mut out, &k);
        Some(out)
    }

    /// The id of the struct or union `ty` is an object of.
    pub(super) fn record_id(&self, ty: i64) -> Option<usize> {
        let id = tag_id(ty)?;
        let s = &self.c.structs[id];
        let plain = !(s.is_enum || s.enum_underlying.is_some() || s.is_array || s.is_vector);
        (plain && s.name != "__int128").then_some(id)
    }

    /// The Zig type of member `i` of record `id` and the zero value it
    /// takes by default.
    pub(super) fn member_spelling(&mut self, id: usize, i: usize) -> Option<(String, String)> {
        let m = self.members(id).into_iter().find(|m| m.index == i)?;
        let (zig_ty, dims, _) = self.member_ty(&m, false).ok()?;
        let zero = self.member_zero(&m, &dims, &zig_ty);
        Some((zig_ty, zero))
    }

    fn container(&self, id: usize, name: &str, is_pub: bool) -> Container {
        let kind = match self.tag_keyword(id) {
            "union" => "extern union",
            _ => "extern struct",
        };
        Container {
            name: name.to_string(),
            is_pub,
            kind,
            fields: Vec::new(),
            field_names: Vec::new(),
            decls: Vec::new(),
        }
    }

    /// `want` unless another declaration claims it or no file-scope
    /// declaration named the tag, else `want_N`.
    fn mangle_weak(&mut self, want: &str) -> String {
        let mut name = want.to_string();
        if !self.weak_names.contains(want) {
            name = format!("{want}_{}", self.next_mangle());
        }
        while self.global_names.contains(&name) {
            name = format!("{want}_{}", self.next_mangle());
        }
        name
    }

    fn tag_site(&self, id: usize) -> SrcAt {
        self.z.tag_sites.get(&id).cloned().unwrap_or_else(|| {
            let file = self.c.source_files.first().cloned().unwrap_or_default();
            (file, 1, 1)
        })
    }

    fn trans_enum(&mut self, id: usize) {
        let (bare, name, unnamed) = self.tag_decl_name(id, "enum");
        self.containers.insert(id, name.clone());
        let underlying = self.c.structs[id].enum_underlying;
        let init = match underlying {
            Some(u) => {
                for (n, ty, v) in self.enumerators(id, u) {
                    self.add_decl(&n, format!("pub const {}: {ty} = {v};\n", names::id(&n)));
                }
                self.base_ty(u).unwrap_or_else(|_| "c_int".to_string())
            }
            None => {
                self.opaque_demotes.insert(id);
                "opaque {}".to_string()
            }
        };
        let vis = if unnamed { "" } else { "pub " };
        let text = format!("{vis}const {} = {init};\n", names::id(&name));
        self.add_decl(&name, text);
        if !unnamed {
            self.aliases.push((bare, name));
        }
    }

    /// Each enumerator of tag `id`. They have type `int` unless a value
    /// does not fit it, when all have the enumerated type's (C23 6.7.2.2p15).
    fn enumerators(&mut self, id: usize, underlying: i64) -> Vec<Enumerator> {
        let Some(def) = self.c.enums.iter().find(|e| e.tag_id == Some(id)) else {
            return Vec::new();
        };
        let wide = def
            .constants
            .iter()
            .any(|&(_, v)| v < i32::MIN as i64 || v > i32::MAX as i64);
        let ty = match wide {
            true => self
                .base_ty(underlying)
                .unwrap_or_else(|_| "c_int".to_string()),
            false => "c_int".to_string(),
        };
        let unsigned = ct::is_unsigned_ty(underlying);
        (def.constants.iter())
            .map(|(n, v)| {
                let value = match unsigned && wide {
                    true => (*v as u64).to_string(),
                    false => v.to_string(),
                };
                (n.clone(), ty.clone(), value)
            })
            .collect()
    }

    /// Enumeration `id`, defined in a function body: its enumerators and
    /// the Zig type of its values.
    pub(super) fn block_enum(&mut self, id: usize) -> Option<(Vec<Enumerator>, String)> {
        let underlying = self.c.structs[id].enum_underlying?;
        let enumerators = self.enumerators(id, underlying);
        Some((enumerators, self.base_ty(underlying).ok()?))
    }

    fn trans_record(&mut self, id: usize) {
        let kind = self.tag_keyword(id);
        let (bare, name, unnamed) = self.tag_decl_name(id, kind);
        self.containers.insert(id, name.clone());
        let mut k = self.container(id, &name, !unnamed);
        if let Err(why) = self.record_body(id, kind, &mut k) {
            if let Some((why, at)) = why {
                self.warn(&at, &format!("{kind} demoted to opaque type - {why}"));
            }
            self.opaque_demotes.insert(id);
            k.kind = "opaque";
            k.fields.clear();
            k.field_names.clear();
            k.decls.clear();
        }
        if self.sym_table.insert(name.clone()) {
            self.container_nodes.insert(id, self.nodes.len());
            self.member_fns.push((id, Vec::new()));
            self.nodes.push(Node::Container(Box::new(k)));
            if !unnamed && !self.global_names.contains(&bare) && self.weak_names.contains(&bare) {
                self.aliases.push((bare, name));
            }
        }
    }

    /// The members of record `id` as fields of `k`; `Err` when it has no
    /// Zig layout, with the reason a warning gives and the member's site.
    fn record_body(
        &mut self,
        id: usize,
        kind: &str,
        k: &mut Container,
    ) -> Result<(), Option<(String, SrcAt)>> {
        let c = self.c;
        let s = &c.structs[id];
        if !s.is_complete {
            return Err(None);
        }
        let members = self.members(id);
        let site = |t: &Self, m: &Member| match m.anon {
            Some(inner) => t.tag_site(inner),
            None => {
                t.z.field_sites
                    .get(&(id, m.index))
                    .cloned()
                    .unwrap_or_else(|| t.tag_site(id))
            }
        };
        let first_bitfield = s.fields.iter().position(|f| f.bit_width > 0);
        if first_bitfield.is_some() || !s.anon_bitfields.is_empty() {
            let at = match members.iter().find(|m| Some(m.index) == first_bitfield) {
                Some(m) => site(self, m),
                None => self.tag_site(id),
            };
            return Err(Some(("has bitfield".to_string(), at)));
        }
        let parent = s.align.max(1);
        let natural = members.iter().map(|m| m.align).max().unwrap_or(0);
        let head = (natural != parent).then_some(parent);
        let mut unnamed = 0;
        let last = members.len().saturating_sub(1);
        for (i, m) in members.iter().enumerate() {
            let fname = member_name(m, &mut unnamed);
            let (zig_ty, view_dims, flexible) = self
                .member_ty(m, i == last || kind == "union")
                .map_err(|_| {
                    Some((
                        format!("unable to translate type of field {fname}"),
                        site(self, m),
                    ))
                })?;
            if m.field
                .is_some_and(|f| f.array_size == 0 && self.demoted_to_opaque(f.ty))
                || m.anon.is_some_and(|a| self.opaque_demotes.contains(&a))
            {
                return Err(Some(("has opaque field".to_string(), site(self, m))));
            }
            let fname = match flexible {
                true => {
                    k.decls.push(flexible_fn(&fname));
                    format!("_{fname}")
                }
                false => fname,
            };
            let align = match align_for(&members, i, head, parent) {
                Some(a) => format!(" align({a})"),
                None => String::new(),
            };
            let default = match kind {
                "union" => String::new(),
                _ => format!(" = {}", self.member_zero(m, &view_dims, &zig_ty)),
            };
            k.fields.push(format!(
                "{}: {zig_ty}{align}{default},",
                names::field_id(&fname)
            ));
            k.field_names.push(fname);
        }
        Ok(())
    }

    /// Whether an object of type `ty` is a record or enum translated as
    /// `opaque {}` (Translator.typeWasDemotedToOpaque).
    pub(super) fn demoted_to_opaque(&self, ty: i64) -> bool {
        ct::ptr_depth_of(ty) == 0 && tag_id(ty).is_some_and(|id| self.opaque_demotes.contains(&id))
    }

    /// The Zig type of member `m`, its bounds, and whether it is a
    /// flexible array member (`[]` or `[0]`, when `may_flex`).
    fn member_ty(&mut self, m: &Member<'c>, may_flex: bool) -> R<(String, Vec<i64>, bool)> {
        let Some(f) = m.field else {
            let inner = m.anon.unwrap_or_default();
            let name = self.tag_name(inner)?;
            return Ok((names::id(&name), Vec::new(), false));
        };
        let dims = field_dims(f);
        let v = View {
            ty: f.ty,
            top: ct::ptr_depth_of(f.ty),
            fnp: (f.fn_ptr_indirection > 0).then_some((&f.fn_type, f.fn_ptr_indirection)),
            td: f.decl_spelling.typedef,
            dims: &dims,
            protos: m.protos,
        };
        if may_flex && dims.first().is_some_and(|&d| d <= 0) {
            let elem = View {
                dims: &dims[1..],
                ..v
            };
            if let Ok(e) = self.view_ty(&elem) {
                return Ok((format!("[0]{e}"), dims, true));
            }
        }
        Ok((self.view_ty(&v)?, dims, false))
    }

    fn member_zero(&self, m: &Member, dims: &[i64], zig_ty: &str) -> String {
        let Some(f) = m.field else {
            return format!("@import(\"std\").mem.zeroes({zig_ty})");
        };
        let v = View {
            ty: f.ty,
            top: ct::ptr_depth_of(f.ty),
            fnp: (f.fn_ptr_indirection > 0).then_some((&f.fn_type, f.fn_ptr_indirection)),
            td: f.decl_spelling.typedef,
            dims,
            protos: m.protos,
        };
        self.zero_value(&v, zig_ty)
    }

    /// The members of record `id` as its container declares them.
    pub(super) fn zig_members(&self, id: usize) -> Vec<ZigMember> {
        let runs = &self.c.structs[id].anon_members;
        let mut unnamed = 0;
        (self.members(id).iter())
            .map(|m| ZigMember {
                index: m.index,
                count: match m.anon {
                    Some(_) => runs
                        .iter()
                        .find(|a| a.first as usize == m.index)
                        .map_or(1, |a| a.count as usize),
                    None => 1,
                },
                name: member_name(m, &mut unnamed),
                anon: m.anon,
            })
            .collect()
    }

    /// The members of record `id` as declared.
    fn members(&self, id: usize) -> Vec<Member<'c>> {
        let (c, z) = (self.c, self.z);
        let s = &c.structs[id];
        let mut out = Vec::new();
        let mut anon = s.anon_members.iter().peekable();
        let mut i = 0;
        loop {
            if let Some(a) = anon.next_if(|a| a.first as usize == i) {
                let inner = &c.structs[a.inner];
                out.push(Member {
                    field: None,
                    anon: Some(a.inner),
                    index: i,
                    protos: &[],
                    offset: a.offset,
                    size: a.size,
                    align: inner.align.max(1),
                });
                i += a.count as usize;
                continue;
            }
            let Some(f) = s.fields.get(i) else {
                break;
            };
            let count = match field_dims(f).iter().product::<i64>() {
                n if n < 0 => 0,
                n => n as usize,
            };
            let elem = c.size_of_type(f.ty);
            out.push(Member {
                field: Some(f),
                anon: None,
                index: i,
                protos: z.field_protos.get(&(id, i)).map_or(&[], Vec::as_slice),
                offset: f.offset,
                size: if f.array_size != 0 {
                    elem * count
                } else {
                    elem
                },
                align: c.align_of_type(f.ty).max(1),
            });
            i += 1;
        }
        out
    }

    pub(super) fn trans_typedef(&mut self, sym: usize, at: &SrcAt) {
        if let Err(why) = self.typedef_name(sym) {
            let name = self.c.symbols[sym].name.clone();
            let _ = why;
            self.fail_decl(at, &name, "unable to resolve typedef child type");
        }
    }

    /// The name typedef `sym` is translated under, translating it first.
    pub(super) fn typedef_name(&mut self, sym: usize) -> R<String> {
        if let Some(n) = self.typedef_decls.get(&sym) {
            return Ok(n.clone());
        }
        let s = &self.c.symbols[sym];
        let name = s.name.clone();
        self.typedefs.insert(name.clone());
        if let Some(z) = builtin_typedef(&name) {
            self.typedef_decls.insert(sym, z.to_string());
            return Ok(z.to_string());
        }
        self.typedef_decls.insert(sym, name.clone());
        let protos = self.sym_protos(sym);
        let ty = if s.is_function_type {
            let ret = View {
                ty: s.type_,
                top: ct::ptr_depth_of(s.type_) - 1,
                fnp: s.fn_type.ret.as_ref().map(|(g, d)| (&**g, *d)),
                td: s.binding.decl_spelling.typedef,
                dims: &[],
                protos,
            };
            let params = protos.iter().find(|(p, _)| *p == s.fn_type.params);
            self.fn_type(&Proto {
                f: &s.fn_type,
                ret,
                params: params.map(|(_, s)| s.as_slice()),
                noreturn: false,
                has_body: false,
            })?
        } else {
            self.typedef_body(sym)?
        };
        let text = format!("pub const {} = {ty};\n", names::id(&name));
        self.add_decl(&name, text);
        Ok(name)
    }

    /// The type object typedef `sym` names, as its declaration spells it.
    pub(super) fn typedef_body(&mut self, sym: usize) -> R<String> {
        let s = &self.c.symbols[sym];
        let dims = sym_dims(s);
        let v = View {
            ty: s.type_,
            top: ct::ptr_depth_of(s.type_),
            fnp: (s.fn_ptr_indirection > 0).then_some((&s.fn_type, s.fn_ptr_indirection)),
            td: s.binding.decl_spelling.typedef,
            dims: &dims,
            protos: self.sym_protos(sym),
        };
        self.view_ty(&v)
    }

    pub(super) fn sym_protos(&self, sym: usize) -> ProtoList<'c> {
        let z = self.z;
        z.sym_protos.get(&sym).map_or(&[], Vec::as_slice)
    }

    /// A function declaration or definition (Translator.transFnDecl); a body
    /// the translation cannot spell is declared `extern` with a warning.
    pub(super) fn trans_fn(&mut self, sym: usize, params: &[ParamSpelling], def: bool, at: &SrcAt) {
        let s = &self.c.symbols[sym];
        let name = s.name.clone();
        if self.sym_table.contains(&name) {
            return;
        }
        let export_weak = self.z.dependency && s.is_weak_definition();
        if s.is_weak && !export_weak {
            self.warn(at, "TODO weak linkage ignored");
        }
        let ret = View {
            ty: s.type_,
            top: ct::ptr_depth_of(s.type_),
            fnp: s.fn_type.ret.as_ref().map(|(g, d)| (&**g, *d)),
            td: s.binding.decl_spelling.typedef,
            dims: &[],
            protos: self.sym_protos(sym),
        };
        let proto = Proto {
            f: &s.fn_type,
            ret,
            params: Some(params),
            noreturn: s.is_noreturn,
            has_body: false,
        };
        let parts = match self.proto_parts(&proto) {
            Ok(p) => p,
            Err(_) => {
                self.fail_decl(at, &name, "unable to resolve prototype of function");
                return;
            }
        };
        let body = if def {
            self.fn_body(sym, params, &parts, at)
        } else {
            None
        };
        let bools = parts
            .params
            .iter()
            .map(|p| p == "bool" || p.ends_with(": bool"))
            .collect();
        self.bool_params.insert(name.clone(), bools);
        let cc = self.callconv(&s.fn_type, false);
        let translated = body.as_ref().is_some_and(|b| b.1);
        let mut text = body.map(|b| b.0).unwrap_or_else(|| {
            let params = parts.params.join(", ");
            format!(
                "pub extern fn {}({params}){cc} {};\n",
                names::id(&name),
                parts.ret
            )
        });
        if export_weak && translated {
            text.push_str(&weak_export(s));
        }
        if self.add_decl(&name, text) && (!def || translated) {
            self.add_member_fn(&s.fn_type, &name);
        }
    }

    /// Definition `sym` with its body, and whether it has one: one demoted
    /// to `extern` follows the warning, and `None` leaves the declaration as
    /// the prototype spells it (Translator.transFnDecl).
    fn fn_body(
        &mut self,
        sym: usize,
        spelled: &[ParamSpelling],
        parts: &ProtoParts,
        at: &SrcAt,
    ) -> Option<(String, bool)> {
        let c = self.c;
        let s = &c.symbols[sym];
        if s.fn_type.params.variadic {
            self.warn(
                at,
                "TODO unable to translate variadic function, demoted to extern",
            );
            return None;
        }
        let f = c.finished_functions.iter().find(|f| f.name == s.name);
        let mut params = Vec::new();
        for (i, (noalias, zig_ty)) in parts.tys.iter().enumerate() {
            let p = spelled.get(i).and_then(|p| p.sym);
            let name = p.map(|p| c.symbols[p as usize].name.clone());
            let Some(name) = name.filter(|n| !n.is_empty()) else {
                let msg = format!(
                    "function {} parameter has no name, demoted to extern",
                    s.name
                );
                self.warn(at, &msg);
                return None;
            };
            let declared = f.and_then(|f| f.param_tys.get(i).copied());
            params.push(Param {
                name,
                sym: p,
                ty: declared.unwrap_or(s.fn_type.params.types[i]),
                zig_ty: zig_ty.clone(),
                noalias: *noalias,
                td: spelled.get(i).and_then(|p| p.spelling.typedef),
            });
        }
        let (kw, cc) = match f {
            Some(f) if f.is_always_inline => ("inline ", String::new()),
            Some(f) if s.linkage == Linkage::Internal || f.is_inline || s.is_weak => {
                ("", self.callconv(&s.fn_type, true))
            }
            _ => ("export ", self.callconv(&s.fn_type, false)),
        };
        let id = names::id(&s.name);
        let ret = (s.name == "main", s.binding.decl_spelling.typedef);
        let translated = f.map(|f| bodies::translate(self, f, &params, ret));
        let ret = &parts.ret;
        let (heads, stmts) = match translated {
            Some(Ok(t)) => t,
            Some(Err(heads)) => {
                self.warn(at, "unable to translate function, demoted to extern");
                let cc = if kw.is_empty() { cc } else { String::new() };
                let heads = heads?.join(", ");
                return Some((format!("pub extern fn {id}({heads}){cc} {ret};\n"), false));
            }
            None => {
                self.warn(at, "unable to translate function, demoted to extern");
                return None;
            }
        };
        let heads = heads.join(", ");
        let body = match stmts.is_empty() {
            true => String::from("{}"),
            false => format!("{{\n{stmts}}}"),
        };
        Some((format!("pub {kw}fn {id}({heads}){cc} {ret} {body}\n"), true))
    }

    /// Note function `name` as a member of the record its first parameter
    /// is or points to.
    fn add_member_fn(&mut self, f: &crate::badc_codegen::symbol::FnType, name: &str) {
        let Some(&ty) = f.params.types.first() else {
            return;
        };
        if ct::ptr_depth_of(ty) > 1 || f.params.fn_type(0).is_some() {
            return;
        }
        let Some(id) = tag_id(ct::strip_ptr_levels(ty)) else {
            return;
        };
        if let Some((_, fns)) = self.member_fns.iter_mut().find(|(r, _)| *r == id) {
            fns.push(name.to_string());
        }
    }

    pub(super) fn trans_var(&mut self, sym: usize, at: &SrcAt) {
        let s = &self.c.symbols[sym];
        let name = s.name.clone();
        if self.sym_table.contains(&name) {
            return;
        }
        let extern_decl = s.is_extern_decl && !s.has_initializer;
        let dims = sym_dims(s);
        let depth = ct::ptr_depth_of(s.type_);
        let v = View {
            ty: s.type_,
            top: depth,
            fnp: (s.fn_ptr_indirection > 0).then_some((&s.fn_type, s.fn_ptr_indirection)),
            td: s.binding.decl_spelling.typedef,
            dims: &dims,
            protos: self.sym_protos(sym),
        };
        let mut ty = match self.view_ty(&v) {
            Ok(t) => t,
            Err(_) => {
                self.fail_decl(at, &name, "unable to translate variable declaration type");
                return;
            }
        };
        if dims.is_empty()
            && depth == 0
            && s.fn_ptr_indirection == 0
            && self.base_is_opaque(s.type_)
            && !extern_decl
        {
            self.fail_decl(at, &name, "non-extern variable has opaque type");
            return;
        }
        let export_weak = self.z.dependency && s.is_weak_definition();
        if s.is_weak && !export_weak {
            self.warn(at, "TODO weak linkage ignored");
        }
        let is_const = self.c.quals.level_qualifiers(s.type_, depth).0;
        let tls = if s.is_thread_local {
            "threadlocal "
        } else {
            ""
        };
        let id = names::id(&name);
        let mut text = if extern_decl && dims.first() == Some(&-1) {
            format!(
                "pub const {id}: {ty} = @extern({ty}, .{{\n    .name = \"{}\",\n}});\n",
                super::expr::escape_str(&name)
            )
        } else if extern_decl {
            let kw = if is_const { "const" } else { "var" };
            format!("pub extern {tls}{kw} {id}: {ty};\n")
        } else {
            let written = s
                .has_initializer
                .then(|| super::bodies::static_init(self, sym, &ty));
            let init = match (s.has_initializer, &s.const_object_value) {
                (false, _) => self.zero_value(&v, &ty),
                _ if let Some(Some((x, typed))) = written => {
                    ty = typed;
                    x
                }
                (true, Some(crate::badc_codegen::symbol::ConstObjectValue::Int(n)))
                    if depth == 0 =>
                {
                    n.to_string()
                }
                _ => {
                    self.fail_decl(at, &name, "unable to resolve var init expr");
                    return;
                }
            };
            let export = match s.linkage {
                crate::badc_codegen::symbol::Linkage::Internal => "",
                _ if s.is_weak => "",
                _ => "export ",
            };
            let kw = if is_const { "const" } else { "var" };
            format!("pub {export}{tls}{kw} {id}: {ty} = {init};\n")
        };
        if export_weak && !extern_decl {
            text.push_str(&weak_export(s));
        }
        if !is_const {
            self.mutable_vars.insert(name.clone());
        }
        self.add_decl(&name, text);
    }
}

/// A Zig `export` declaration would be strong. Use the same `@export`
/// options as a hand-written weak definition.
fn weak_export(s: &crate::badc_codegen::symbol::Symbol) -> String {
    let id = names::id(&s.name);
    let link = super::expr::escape_str(s.def_link_name());
    format!("comptime {{ @export(&{id}, .{{ .name = \"{link}\", .linkage = .weak }}); }}\n")
}

/// The accessor of flexible array member `name`, a slice-like view
/// through the record pointer.
fn flexible_fn(name: &str) -> String {
    let id = names::id(name);
    let field = names::field_id(&format!("_{name}"));
    format!(
        "    pub fn {id}(_self: anytype) __helpers.FlexibleArrayType(@TypeOf(_self), @typeInfo(@TypeOf(_self.*.{field})).array.child) {{\n        return @ptrCast(@alignCast(&_self.*.{field}));\n    }}\n"
    )
}

/// The `align(N)` member `i` needs so Zig lays the record out as C did,
/// `None` where its natural alignment does.
fn align_for(members: &[Member], i: usize, head: Option<usize>, parent: usize) -> Option<usize> {
    let m = &members[i];
    if m.size == 0 && (m.anon.is_some() || m.field.is_some_and(|f| tag_id(f.ty).is_some())) {
        return Some(1);
    }
    if m.offset == 0 {
        return head;
    }
    let natural = m.align;
    let rem = m.offset % natural;
    if rem > 0 {
        return Some(match rem.is_power_of_two() {
            true => rem.min(parent),
            false => 1,
        });
    }
    let possible = parent.min(m.offset);
    if possible == natural {
        return None;
    }
    if possible < natural {
        return Some(if possible.is_power_of_two() {
            possible
        } else {
            1
        });
    }
    let prev = &members[i - 1];
    let padding = m.offset - (prev.offset + prev.size);
    (padding >= natural).then_some(possible)
}
