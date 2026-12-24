//! The layouts of concrete types.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::Sema;
use super::super::generics::{GenericTypeId, GenericTypeKind, MAX_MONO_INSTANCES, MonoArg};
use super::super::typeck::defs::*;
use super::super::typeck::ty::*;
use crate::rust::types::*;

/// The length from which the name of a type is replaced by a number.
const MAX_NAME: usize = 2048;

/// The nesting of a type beyond which it is taken to come from an endless instantiation.
const MAX_NESTING: u32 = 1024;

type Fields = Vec<(String, TypeId)>;

impl Sema {
    /// The generic struct, enum, or union `gid` for the arguments `args`.
    pub(crate) fn adt_instance(&mut self, gid: GenericTypeId, args: Vec<MonoArg>) -> Res<TypeId> {
        let key = (gid, args);
        if let Some(&id) = self.mono_types.get(&key) {
            return Ok(id);
        }
        let ty = AdtId::Generic(gid);
        let ty_args: Args = self.args_of(&key.1).into();
        let ty = self.tys.mk(TyKind::Adt(ty, Rc::clone(&ty_args)));
        self.check_nesting(ty)?;
        let info = self.adt_info(AdtId::Generic(gid))?;
        let tpl = Rc::clone(&self.generic_types[gid.0 as usize]);
        let mut name = self.format_mono_name(&tpl.name, &key.1);
        if name.len() > MAX_NAME {
            name = format!("{}<#{}>", tpl.name, self.types.len());
        }
        let is_tuple = info
            .variants
            .first()
            .is_some_and(|v| v.ctor == CtorKind::Tuple);
        // Registered before its fields, which can point to the type itself.
        let id = self.types.push(match info.kind {
            AdtKind::Struct => empty_struct(name, is_tuple, tpl.repr),
            AdtKind::Union => TypeKind::Union(UnionType {
                name,
                repr: tpl.repr,
                fields: Vec::new(),
                size: 0,
                align: 1,
            }),
            AdtKind::Enum => TypeKind::Enum(Rc::new(EnumType {
                name,
                repr: tpl.repr,
                tag_ty: TY_I32,
                has_payload: false,
                payload_offset: 0,
                variants: Vec::new(),
                size: 4,
                align: 4,
                niche: None,
                is_stub: true,
                tagless_zst: false,
            })),
        });
        self.mono_types.insert(key.clone(), id);
        self.mono_type_origin.insert(id, key.clone());
        let laid_out = self.lay_out_adt(id, gid, &info, &ty_args);
        if laid_out.is_err() {
            self.mono_types.remove(&key);
            self.mono_type_origin.remove(&id);
        }
        laid_out.map(|()| id)
    }

    /// An error if types nest without end, as in a function that calls itself for `Option<T>`.
    pub(super) fn check_nesting(&self, ty: Ty) -> Res<()> {
        if self.tys.nesting(ty) > MAX_NESTING || self.types.len() >= MAX_MONO_INSTANCES {
            let msg = "the instances of a generic item do not end";
            return Err(self.type_error(msg, self.tys.error));
        }
        Ok(())
    }

    fn lay_out_adt(
        &mut self,
        id: TypeId,
        gid: GenericTypeId,
        info: &AdtInfo,
        args: &Args,
    ) -> Res<()> {
        let mut variants: Vec<Fields> = Vec::with_capacity(info.variants.len());
        for v in &info.variants {
            let mut fields = Vec::with_capacity(v.fields.len());
            for f in &v.fields {
                let ty = self.instance_ty(f.ty, args)?;
                fields.push((String::from(self.tys.name(f.name)), self.type_id_of(ty)?));
            }
            variants.push(fields);
        }
        let tpl = Rc::clone(&self.generic_types[gid.0 as usize]);
        match &tpl.kind {
            GenericTypeKind::Struct(s) => self.record_field_defaults(id, 0, &s.kind, tpl.mod_id),
            GenericTypeKind::Enum(e) => {
                for (i, v) in e.variants.iter().enumerate() {
                    self.record_field_defaults(id, i, &v.kind, tpl.mod_id);
                }
            }
            _ => {}
        }
        let repr = tpl.repr;
        match info.kind {
            AdtKind::Struct => {
                let declared = &info.variants[0].fields;
                let last = declared.last().filter(|_| declared.len() > 1);
                // The last field stays last where its type can become unsized.
                let pin_last = last.is_some_and(|f| self.tys.has(f.ty, HAS_PARAM));
                if pin_last {
                    self.types.mark_pin_last(id);
                }
                self.set_fields(id, &variants[0], repr, pin_last);
            }
            AdtKind::Union => {
                let (fields, size, align) = self.types.layout_union(&variants[0], repr);
                if let TypeKind::Union(u) = self.types.get_mut(id) {
                    (u.fields, u.size, u.align) = (fields, size, align);
                }
            }
            AdtKind::Enum => {
                let discriminants = self.discriminants(gid, id)?;
                let infos = info.variants.iter().zip(discriminants).zip(variants);
                let list: Vec<_> = infos
                    .map(|((v, d), fields)| {
                        let name = String::from(self.tys.name(v.name));
                        (name, d, v.ctor == CtorKind::Tuple, fields)
                    })
                    .collect();
                let lay = self.layout_enum(repr, &list);
                if let TypeKind::Enum(e) = self.types.get_mut(id) {
                    let e = Rc::make_mut(e);
                    e.tag_ty = lay.tag_ty;
                    e.has_payload = lay.has_payload;
                    e.payload_offset = lay.payload_offset;
                    e.variants = lay.variants;
                    e.size = lay.size;
                    e.align = lay.align;
                    e.niche = lay.niche;
                    e.is_stub = false;
                    e.tagless_zst = lay.tagless_zst;
                }
            }
        }
        self.settle_layouts(id);
        Ok(())
    }

    fn discriminants(&mut self, gid: GenericTypeId, id: TypeId) -> Res<Vec<i128>> {
        let tpl = Rc::clone(&self.generic_types[gid.0 as usize]);
        let GenericTypeKind::Enum(decl) = &tpl.kind else {
            return Ok(Vec::new());
        };
        let mut next: i128 = 0;
        let mut out = Vec::with_capacity(decl.variants.len());
        for v in &decl.variants {
            if let Some(e) = &v.discriminant {
                let value = self.eval_const_expr(e, Some(TY_ISIZE), tpl.mod_id, Some(id))?;
                next = value.0.as_i128().unwrap_or(next);
            }
            out.push(next);
            next = next.wrapping_add(1);
        }
        Ok(out)
    }

    fn set_fields(&mut self, id: TypeId, fields: &Fields, repr: Repr, pin_last: bool) {
        let layout = self
            .types
            .layout_fields_with_tail_pin(fields, repr, pin_last);
        if let TypeKind::Struct(s) = self.types.get_mut(id) {
            let s = Rc::make_mut(s);
            (s.fields, s.size, s.align) = layout;
        }
    }

    /// Lays out the types again that were made while the fields of `from` were.
    fn settle_layouts(&mut self, from: TypeId) {
        if self.types.len() <= from.0 as usize + 1 {
            return;
        }
        let mut changed = false;
        while self.types.recompute_aggregate_layouts_from(from.0 as usize) {
            changed = true;
        }
        if changed {
            self.needs_drop_cache.clear();
        }
    }

    /// The type without a name in the source that holds values of these types: a function
    /// item, the captures of a closure, or the state of an `async` block.
    pub(crate) fn unnamed_type(&mut self, ty: Ty) -> Res<TypeId> {
        self.check_nesting(ty)?;
        let (name, state, fields, args) = match self.tys.kind(ty).clone() {
            TyKind::FnDef(..) => (self.show_ty(ty), None, Vec::new(), Rc::default()),
            TyKind::Closure(id, args) => {
                let name = format!("{{closure#{id}}}");
                (name, None, self.capture_types(id), args)
            }
            TyKind::Coroutine(id, args) => {
                let name = format!("{{async block#{id}}}");
                (name, Some(TY_U32), self.capture_types(id), args)
            }
            _ => return Err(self.type_error("the type is not concrete", ty)),
        };
        let repr = Repr::default();
        let id = self.types.push(empty_struct(name, true, repr));
        self.defs.to_ids.insert(ty, id);
        self.defs.from_ids.insert(id, ty);
        let mut list = Fields::new();
        list.extend(state.map(|t| (String::from("__state"), t)));
        for f in fields {
            let ty = self.instance_ty(f, &args)?;
            let name = format!("{}", list.len());
            list.push((name, self.type_id_of(ty)?));
        }
        self.set_fields(id, &list, repr, false);
        self.settle_layouts(id);
        Ok(id)
    }

    /// The fields of a struct or a union, or of the variant `variant` of an enum.
    pub(super) fn struct_fields(&self, ty: TypeId, variant: usize) -> &[StructFieldInfo] {
        match self.types.get(ty) {
            TypeKind::Struct(s) => &s.fields,
            TypeKind::Union(u) => &u.fields,
            TypeKind::Enum(e) => &e.variants[variant].fields,
            _ => &[],
        }
    }

    pub(super) fn field_named(&self, ty: TypeId, variant: usize, name: &str) -> Option<usize> {
        let fields = self.struct_fields(ty, variant);
        fields.iter().position(|f| f.name == name)
    }

    fn capture_types(&mut self, id: u32) -> Vec<Ty> {
        let def = Rc::clone(&self.defs.closures[&id]);
        let captures = def.captures.iter();
        captures.map(|c| c.field_ty(&mut self.tys)).collect()
    }
}

fn empty_struct(name: String, is_tuple: bool, repr: Repr) -> TypeKind {
    TypeKind::Struct(Rc::new(StructType {
        name,
        is_tuple,
        repr,
        fields: Vec::new(),
        size: 0,
        align: 1,
    }))
}
