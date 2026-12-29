//! Fields, container layout dependencies, and tag values.

use super::super::ast::*;
use super::super::span::Span;
use super::super::types::*;
use super::comptime_val::{ComptimeKey, ComptimeVal};
use super::{Sema, comptime_val, layout};
use crate::badc_codegen::bigint::BigInt;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

impl Sema {
    /// Reports `fname` as a field the struct or union `ty`, or the one it
    /// points to, lacks, in Zig's words with a note at the type's
    /// declaration. Whether it does lack it.
    pub(crate) fn report_missing_field(
        &mut self,
        file: FileId,
        span: Span,
        ty: TypeId,
        fname: &str,
    ) -> bool {
        let ty = match self.types.get(ty) {
            TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
            _ => ty,
        };
        self.ensure_fields(ty);
        let (kind, name, cid) = match self.types.get(ty) {
            TypeKind::Struct(s)
                if !s.fields.iter().any(|f| f.name == fname) && !(s.is_tuple && fname == "len") =>
            {
                ("struct", s.name.clone(), s.container_id)
            }
            TypeKind::Union(u) if !u.fields.iter().any(|f| f.name == fname) => {
                ("union", u.name.clone(), u.container_id)
            }
            _ => return false,
        };
        let msg = format!("no field named `{fname}` in {kind} `{name}`");
        match cid
            .map(|c| &self.containers[c.0 as usize])
            .map(|c| (c.file, c.span))
        {
            Some((f, at)) => {
                self.err_with_note_in(file, span, &msg, f, (at, &format!("{kind} declared here")))
            }
            None => self.err(file, span, msg),
        }
        true
    }

    /// Whether every name the initializer `fields` gives is a field of the
    /// struct `ty`, as Zig's `zirStructInit` requires; the first that is not
    /// is reported.
    pub(crate) fn struct_init_names(
        &mut self,
        file: FileId,
        ty: TypeId,
        fields: &[InitField],
    ) -> bool {
        fields.iter().all(|f| match f {
            InitField::Named { name, span, .. } => {
                !self.report_missing_field(file, *span, ty, name)
            }
            InitField::Positional(_) => true,
        })
    }

    /// The field index and value of the initializer `fields` of the union
    /// `ty`, which must name exactly one of its fields, as Zig's
    /// `zirStructInit` and `zirStructInitEmpty` require; else reported.
    pub(crate) fn union_init_field(
        &mut self,
        file: FileId,
        span: Span,
        ty: TypeId,
        fields: &[InitField],
    ) -> Option<(usize, ExprId)> {
        let (name, value, at) = match fields {
            [InitField::Named { name, value, span }] => (name, *value, *span),
            [] => {
                self.err(file, span, "union initializer must initialize one field");
                return None;
            }
            [InitField::Positional(_), ..] => {
                let name = self.types.type_name(ty);
                let msg = format!("type `{name}` does not support array initialization syntax");
                self.err(file, span, msg);
                return None;
            }
            _ => {
                self.err(file, span, "union initialization expects exactly one field");
                return None;
            }
        };
        let TypeKind::Union(u) = self.types.get(ty) else {
            return None;
        };
        match u.fields.iter().position(|f| &f.name == name) {
            Some(idx) => Some((idx, value)),
            None => {
                self.report_missing_field(file, at, ty, name);
                None
            }
        }
    }

    /// Resolves the fields of `cid` as an analysis unit of its own, as Zig
    /// resolves a container's type; a use of one that failed fails too.
    pub fn ensure_container_fields(&mut self, cid: ContainerId) {
        if self.containers[cid.0 as usize].fields_resolved {
            if self.containers[cid.0 as usize].fields_failed {
                self.fail_transitively();
            }
            return;
        }
        self.containers[cid.0 as usize].fields_resolved = true;
        self.types
            .set_unresolved(self.containers[cid.0 as usize].ty, false);
        self.resolving.push(cid);
        self.resolving_why.push(self.layout_request.take());
        let failed = self.branch_scope(|s| {
            s.resolve_container_fields(cid);
            s.unit_failed == Some(true)
        });
        self.resolving.pop();
        self.resolving_why.pop();
        if failed {
            self.containers[cid.0 as usize].fields_failed = true;
            self.fail_transitively();
        }
        if self.resolving.is_empty() && !self.unsettled.is_empty() {
            let pending = core::mem::take(&mut self.unsettled);
            let mut done = Vec::new();
            for &c in &pending {
                self.settle_layout(c, &pending, &mut done);
            }
        }
        self.flush_struct_defaults();
    }

    /// Resolves the fields of the struct, union or enum `ty`: a container's as
    /// its own analysis unit, a reified type's by laying it out. Zig resolves
    /// both where their layout is needed.
    pub fn ensure_fields(&mut self, ty: TypeId) {
        if let Some(c) = self.types.container_id_of(ty) {
            return self.ensure_container_fields(c);
        }
        if !self.types.is_unresolved(ty) {
            return;
        }
        self.types.set_unresolved(ty, false);
        match self.types.get(ty).clone() {
            TypeKind::Struct(mut s) => {
                self.lay_out_struct(Rc::make_mut(&mut s));
                *self.types.get_mut(ty) = TypeKind::Struct(s);
            }
            TypeKind::Union(mut u) => {
                self.lay_out_union(Rc::make_mut(&mut u));
                *self.types.get_mut(ty) = TypeKind::Union(u);
            }
            _ => {}
        }
    }

    /// Lays out the struct `s` once the containers its fields hold in place
    /// are resolved.
    pub fn lay_out_struct(&mut self, s: &mut StructInfo) {
        let held: Vec<TypeId> = (s.fields.iter().filter(|f| !f.is_comptime))
            .map(|f| f.ty)
            .collect();
        held.into_iter().for_each(|t| self.ensure_type_laid_out(t));
        self.types.layout_struct(s);
    }

    /// Lays out the union `u` once the containers its fields hold in place
    /// are resolved.
    pub fn lay_out_union(&mut self, u: &mut UnionInfo) {
        let held: Vec<TypeId> = u.fields.iter().map(|f| f.ty).collect();
        held.into_iter().for_each(|t| self.ensure_type_laid_out(t));
        self.types.layout_union(u);
    }

    /// Resolves the layout of what the pointer, or optional pointer, `ptr`
    /// points to, which its alignment needs: Zig's `ensureLayoutResolved`
    /// for an alignment check.
    pub fn ensure_pointee_layout(&mut self, ptr: TypeId) {
        let ptr = match self.types.get(ptr) {
            TypeKind::Optional(c) => *c,
            _ => ptr,
        };
        if let TypeKind::Pointer(p) = self.types.get(ptr) {
            self.ensure_type_laid_out(p.child);
        }
    }

    /// The container a value of type `ty` holds in place, through arrays,
    /// vectors, optionals and error unions.
    fn by_value_container(&self, mut ty: TypeId) -> Option<ContainerId> {
        loop {
            ty = match self.types.get(ty) {
                TypeKind::Array(a) => a.child,
                TypeKind::Vector(v) => v.child,
                TypeKind::Optional(c) => *c,
                TypeKind::ErrorUnion { payload, .. } => *payload,
                TypeKind::Struct(s) => return s.container_id,
                TypeKind::Union(u) => return u.container_id,
                _ => return None,
            };
        }
    }

    /// Whether a field of type `ty` holds a container whose layout is not
    /// final yet.
    fn holds_unsettled(&self, ty: TypeId) -> bool {
        self.by_value_container(ty)
            .is_some_and(|c| self.resolving.contains(&c) || self.unsettled.contains(&c))
    }

    /// Lays out `cid` again, after the unsettled containers it holds.
    fn settle_layout(
        &mut self,
        cid: ContainerId,
        pending: &[ContainerId],
        done: &mut Vec<ContainerId>,
    ) {
        if done.contains(&cid) {
            return;
        }
        done.push(cid);
        let ty = self.containers[cid.0 as usize].ty;
        let held: Vec<TypeId> = match self.types.get(ty) {
            TypeKind::Struct(s) => s
                .fields
                .iter()
                .filter(|f| !f.is_comptime)
                .map(|f| f.ty)
                .collect(),
            TypeKind::Union(u) => u.fields.iter().map(|f| f.ty).collect(),
            _ => return,
        };
        for t in held {
            if let Some(c) = self.by_value_container(t)
                && pending.contains(&c)
            {
                self.settle_layout(c, pending, done);
            }
        }
        match self.types.get(ty).clone() {
            TypeKind::Struct(mut s) => {
                self.types.layout_struct(Rc::make_mut(&mut s));
                *self.types.get_mut(ty) = TypeKind::Struct(s);
            }
            TypeKind::Union(mut u) => {
                self.types.layout_union(Rc::make_mut(&mut u));
                *self.types.get_mut(ty) = TypeKind::Union(u);
            }
            _ => {}
        }
    }

    /// The type of the field `f` of `cid`, its layout resolved; one that
    /// needs the layout of a container being resolved is a dependency loop,
    /// and the field takes `void`.
    fn field_type(&mut self, file: FileId, cid: ContainerId, f: &FieldDef) -> TypeId {
        let Some(texpr) = f.ty else {
            return TypeId::VOID;
        };
        let ty = (self.eval_type_expr(file, cid, &BTreeMap::new(), texpr)).unwrap_or(TypeId::VOID);
        let span = self.files[file.0 as usize].ast.expr(texpr).span;
        match self.ensure_layout_resolved(file, span, ty, layout::LayoutReason::Field) {
            true => ty,
            false => TypeId::VOID,
        }
    }

    fn resolve_container_fields(&mut self, cid: ContainerId) {
        let file = self.containers[cid.0 as usize].file;
        let ty = self.containers[cid.0 as usize].ty;
        let members = self.containers[cid.0 as usize].members.clone();

        match self.types.get(ty).clone() {
            TypeKind::Struct(s) => {
                let mut sinfo = StructInfo::clone(&s);
                let mut fields = Vec::new();
                let mut is_tuple = false;
                let mut idx = 0usize;
                for m in &members {
                    if let ContainerMember::Field(f) = m {
                        if f.name.is_none() {
                            is_tuple = true;
                        }
                        let fname = f.name.clone().unwrap_or_else(|| format!("{idx}"));
                        let fty = self.field_type(file, cid, f);
                        let falign = if let Some(aexpr) = f.align {
                            self.resolve_align(file, cid, &BTreeMap::new(), aexpr)
                                .unwrap_or(0)
                        } else {
                            0
                        };
                        // A comptime field's value is part of the layout; the
                        // other defaults wait for it.
                        if f.default.is_some()
                            && !f.is_comptime
                            && self
                                .defaults
                                .insert(cid, layout::Defaults::Pending)
                                .is_none()
                        {
                            self.defaults_queue.push(cid);
                        }
                        let comptime_val_idx =
                            if let Some(dexpr) = f.default.filter(|_| f.is_comptime) {
                                if let Some(v) = self.eval_comptime_with_target(
                                    file,
                                    cid,
                                    &BTreeMap::new(),
                                    dexpr,
                                    Some(fty),
                                ) {
                                    let v = self.coerce_comptime(file, f.span, v, fty);
                                    let cidx = self.comptime_defaults.len();
                                    self.comptime_defaults.push(v);
                                    Some(cidx)
                                } else {
                                    None
                                }
                            } else {
                                None
                            };
                        fields.push(StructFieldInfo {
                            name: fname,
                            ty: fty,
                            is_comptime: f.is_comptime,
                            offset: 0,
                            bit_offset: 0,
                            bit_width: 0,
                            align: falign,
                            default_expr: f.default.map(|d| (file, d)),
                            comptime_val_idx,
                        });
                        idx += 1;
                    }
                }
                sinfo.is_tuple = is_tuple;
                sinfo.fields = fields;
                if sinfo
                    .fields
                    .iter()
                    .any(|f| !f.is_comptime && self.holds_unsettled(f.ty))
                {
                    self.unsettled.push(cid);
                }
                if let Some(e) = self.containers[cid.0 as usize].backing_expr {
                    sinfo.backing_ty = self.eval_type_expr(file, cid, &BTreeMap::new(), e);
                }
                self.types.layout_struct(&mut sinfo);
                *self.types.get_mut(ty) = TypeKind::Struct(Rc::new(sinfo));
            }
            TypeKind::Enum(e) => {
                let mut einfo = EnumInfo::clone(&e);
                let defs: Vec<&FieldDef> = (members.iter())
                    .filter_map(|m| match m {
                        ContainerMember::Field(f) => Some(f),
                        _ => None,
                    })
                    .collect();
                let tag_ty = (einfo.backing_ty != TypeId::VOID).then_some(einfo.backing_ty);
                let fields = self.tag_values(file, cid, tag_ty, &defs);
                if einfo.backing_ty == TypeId::VOID {
                    einfo.backing_ty = if fields.is_empty() && !einfo.non_exhaustive {
                        TypeId::NORETURN
                    } else {
                        self.types.enum_backing_for_count(fields.len())
                    };
                }
                einfo.fields = fields;
                *self.types.get_mut(ty) = TypeKind::Enum(Rc::new(einfo));
            }
            TypeKind::Union(u) => {
                let mut uinfo = UnionInfo::clone(&u);
                if let Some(tt) = uinfo.tag_ty {
                    self.ensure_type_laid_out(tt);
                }
                let mut fields = Vec::new();
                // If explicit tag_ty is an enum, look up its field values.
                let tag_enum_fields: Option<Vec<EnumFieldInfo>> = uinfo.tag_ty.and_then(|tt| {
                    if let TypeKind::Enum(e) = self.types.get(tt) {
                        Some(e.fields.clone())
                    } else {
                        None
                    }
                });
                let defs: Vec<&FieldDef> = (members.iter())
                    .filter_map(|m| match m {
                        ContainerMember::Field(f) => Some(f),
                        _ => None,
                    })
                    .collect();
                let int_tag = uinfo
                    .tag_ty
                    .filter(|&t| matches!(self.types.get(t), TypeKind::Int { .. }));
                let auto_enum_fields = match tag_enum_fields {
                    Some(_) => Vec::new(),
                    None => self.tag_values(file, cid, int_tag, &defs),
                };
                for (i, m) in members.iter().enumerate() {
                    if let ContainerMember::Field(f) = m {
                        let fname = f.name.clone().unwrap_or_default();
                        let fty = self.field_type(file, cid, f);
                        let falign = if let Some(aexpr) = f.align {
                            self.resolve_align(file, cid, &BTreeMap::new(), aexpr)
                                .unwrap_or(0)
                        } else {
                            0
                        };
                        let tag = match tag_enum_fields {
                            Some(ref efs) => efs.iter().find(|ef| ef.name == fname),
                            None => auto_enum_fields.get(fields.len()),
                        };
                        let tag = tag.map_or(ComptimeVal::Int(i as i128), |ef| ef.value().clone());
                        fields.push(UnionFieldInfo::new(fname, fty, falign, tag));
                    }
                }
                // Synthesize auto enum if `union(enum)` placeholder (TypeId::ENUM_LITERAL sentinel).
                if uinfo.tag_ty == Some(TypeId::ENUM_LITERAL) {
                    let backing = self.types.enum_backing_for_count(auto_enum_fields.len());
                    let tag_enum_ty = self.types.alloc_enum(EnumInfo {
                        name: format!("{}.Tag", uinfo.name),
                        backing_ty: backing,
                        tag_explicit: false,
                        fields: auto_enum_fields,
                        non_exhaustive: false,
                        container_id: None,
                    });
                    uinfo.tag_ty = Some(tag_enum_ty);
                } else if let Some(tt) = uinfo.tag_ty {
                    // `union(enum(BackingInt))` sentinel: tag_ty was an int type, wrap in enum.
                    if matches!(self.types.get(tt), TypeKind::Int { .. }) {
                        let tag_enum_ty = self.types.alloc_enum(EnumInfo {
                            name: format!("{}.Tag", uinfo.name),
                            backing_ty: tt,
                            tag_explicit: true,
                            fields: auto_enum_fields,
                            non_exhaustive: false,
                            container_id: None,
                        });
                        uinfo.tag_ty = Some(tag_enum_ty);
                    }
                }
                uinfo.fields = fields;
                uinfo.safety_tag = self.safety_tag(&uinfo);
                if uinfo.fields.iter().any(|f| self.holds_unsettled(f.ty)) {
                    self.unsettled.push(cid);
                }
                if let Some(e) = self.containers[cid.0 as usize].backing_expr {
                    uinfo.backing_ty = self.eval_type_expr(file, cid, &BTreeMap::new(), e);
                }
                self.types.layout_union(&mut uinfo);
                *self.types.get_mut(ty) = TypeKind::Union(Rc::new(uinfo));
            }
            _ => {}
        }
    }

    /// The tag values of the fields `defs` of an enum or a tagged union with
    /// the integer tag type `tag_ty`, `None` when the field count gives it.
    /// An explicit value is coerced to the tag type and an implicit one is
    /// the previous plus one, the first 0; a value taken twice is an error.
    fn tag_values(
        &mut self,
        file: FileId,
        cid: ContainerId,
        tag_ty: Option<TypeId>,
        defs: &[&FieldDef],
    ) -> Vec<EnumFieldInfo> {
        let mut out: Vec<EnumFieldInfo> = Vec::with_capacity(defs.len());
        let mut taken: BTreeMap<ComptimeKey, usize> = BTreeMap::new();
        let env = BTreeMap::new();
        let ty = tag_ty.unwrap_or(TypeId::COMPTIME_INT);
        for (i, f) in defs.iter().enumerate() {
            let name = f.name.clone().unwrap_or_default();
            let value = match (f.default, out.last()) {
                (Some(e), _) => {
                    let why = "enum field values must be comptime-known";
                    self.resolve_comptime_int_val(file, cid, &env, e, ty, why)
                }
                (None, None) => Some(ComptimeVal::Int(0)),
                (None, Some(prev)) => {
                    let next = comptime_val::int_value(&self.types, prev.value(), ty)
                        .map(|v| v.add(&BigInt::from_i128(1)));
                    let fits = (next.as_ref())
                        .and_then(|n| comptime_val::int_of_type(&self.types, n, ty, false));
                    if fits.is_none()
                        && let Some(n) = next
                    {
                        let tn = self.types.type_name(ty);
                        let msg = format!("enum tag value `{n}` too large for type `{tn}`");
                        self.err(file, f.span, msg);
                    }
                    fits
                }
            };
            let Some(value) = value else {
                // The error is reported; the field index stands in for the value.
                out.push(EnumFieldInfo::new(name, ComptimeVal::Int(i as i128)));
                continue;
            };
            let key = (comptime_val::int_value(&self.types, &value, ty))
                .map_or_else(|| value.to_key(), |n| ComptimeVal::from_big(n).to_key());
            if let Some(&j) = taken.get(&key) {
                let shown = comptime_val::int_value(&self.types, &value, ty)
                    .map_or_else(String::new, |v| format!("{v}"));
                let msg = format!("enum tag value `{shown}` for field `{name}` already taken");
                let note = format!("previous occurrence in field `{}`", out[j].name);
                self.err_with_notes(file, f.span, &msg, vec![(defs[j].span, note)]);
            } else {
                taken.insert(key, i);
            }
            out.push(EnumFieldInfo::new(name, value));
        }
        out
    }
}
