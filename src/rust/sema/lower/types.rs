//! The layouts of concrete types.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use super::super::Sema;
use super::super::generics::{GenericTypeId, MAX_MONO_INSTANCES};
use super::super::typeck::defs::*;
use super::super::typeck::ty::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::types::MonoArg;
use crate::rust::types::*;

/// The nesting of a type beyond which it is taken to come from an endless instantiation.
const MAX_NESTING: u32 = 1024;

impl Sema {
    /// The generic struct, enum, or union `gid` for the arguments `args`.
    pub(crate) fn adt_instance(&mut self, gid: GenericTypeId, args: Vec<MonoArg>) -> Res<TypeId> {
        let id = self.name_instance(gid, args)?;
        self.demand_parts(id, Span::DUMMY)?;
        Ok(id)
    }

    /// As `adt_instance`, without the parts of the type.
    pub(crate) fn name_instance(&mut self, gid: GenericTypeId, args: Vec<MonoArg>) -> Res<TypeId> {
        let key = (gid, args);
        if let Some(&id) = self.mono_types.get(&key) {
            return Ok(id);
        }
        let ty_args: Args = self.args_of(&key.1).into();
        let shown = self.tys.shown_args(AdtId::Generic(gid), &ty_args);
        let ty = self.tys.mk(TyKind::Adt(AdtId::Generic(gid), ty_args));
        self.check_nesting(ty)?;
        let decl = &self.generic_types[gid.0 as usize];
        let mut name = self.format_mono_name(&decl.name, &key.1[..shown]);
        if name.len() > MAX_NAME {
            // The number tells it from others with the same beginning.
            name = format!("{}<#{}>", decl.name, self.types.len());
        }
        let mut kind = decl.named_type(name);
        if decl.repr.has_range_arguments
            && let TypeKind::Struct(s) = &mut kind
            && let [.., MonoArg::Const(first), MonoArg::Const(last)] = key.1[..]
        {
            let repr = &mut Arc::make_mut(s).repr;
            (repr.first_value, repr.last_value) = (Some(first as u128), Some(last as u128));
        }
        let id = self.types.declare(kind);
        self.mono_types.insert(key.clone(), id);
        self.mono_type_origin.insert(id, key);
        Ok(id)
    }

    /// An error if types nest without end, as in a function that calls itself for `Option<T>`.
    pub(super) fn check_nesting(&mut self, ty: Ty) -> Res<()> {
        if self.tys.nesting(ty) > MAX_NESTING || self.types.len() >= MAX_MONO_INSTANCES {
            self.nests_too_deep = true;
            let ty = self.show_ty(ty);
            let message = format!("reached the recursion limit while instantiating `{ty}`");
            return Err(RustError::new(Phase::Sema, Span::DUMMY, message));
        }
        Ok(())
    }

    /// The type without a name in the source that holds values of these types: a function
    /// item, the captures of a closure, or the state of an `async` block.
    pub(crate) fn unnamed_type(&mut self, ty: Ty) -> Res<TypeId> {
        self.check_nesting(ty)?;
        let name = match self.tys.kind(ty) {
            TyKind::FnDef(..) => self.show_ty(ty),
            TyKind::Closure(id, _) | TyKind::Coroutine(id, _) => self.unnamed_name(*id),
            _ => return Err(self.type_error("the type is not concrete", ty)),
        };
        let id = match self.tys.kind(ty) {
            TyKind::Coroutine(..) => self.types.declare_state(name),
            _ => {
                let repr = Repr::default();
                self.types.declare(TypeKind::named_struct(name, true, repr))
            }
        };
        self.defs.from_ids.insert(id, ty);
        Ok(id)
    }

    /// What the named type `id` consists of.
    pub(crate) fn parts_of(&mut self, id: TypeId) -> Res<Parts> {
        let ty = self.ty_of(id);
        let (state, captures, args) = match self.tys.kind(ty).clone() {
            TyKind::Adt(adt, args) => {
                let parts = self.declared_parts(id, adt, &args);
                let span = self.adt_decl(adt)?.span;
                return parts.map_err(|e| e.or_at(span));
            }
            TyKind::Closure(id, args) => (None, self.capture_types(id), args),
            TyKind::Coroutine(id, args) => {
                let number = self.state_number(id)?;
                (Some(number), self.capture_types(id), args)
            }
            _ => (None, Vec::new(), Args::default()),
        };
        let mut fields = Vec::with_capacity(captures.len() + 1);
        fields.extend(state.map(|ty| field((String::from("$state"), ty))));
        for ty in captures {
            let ty = self.instance_ty(ty, &args)?;
            let name = format!("{}", fields.len());
            fields.push(field((name, self.name_type(ty)?)));
        }
        Ok(Parts::Fields(fields))
    }

    /// The fields of a struct or a union, or of the variant `variant` of an enum.
    pub(crate) fn struct_fields(&self, ty: TypeId, variant: usize) -> &[StructFieldInfo] {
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
