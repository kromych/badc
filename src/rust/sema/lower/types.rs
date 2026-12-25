//! The layouts of concrete types.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::Sema;
use super::super::generics::{GenericTypeId, MAX_MONO_INSTANCES, MonoArg};
use super::super::typeck::defs::*;
use super::super::typeck::ty::*;
use crate::rust::types::*;

/// The length from which the name of a type is replaced by a number.
const MAX_NAME: usize = 2048;

/// The nesting of a type beyond which it is taken to come from an endless instantiation.
const MAX_NESTING: u32 = 1024;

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
        let decl = &self.generic_types[gid.0 as usize];
        let mut name = self.format_mono_name(&decl.name, &key.1);
        if name.len() > MAX_NAME {
            name = format!("{}<#{}>", decl.name, self.types.len());
        }
        self.new_instance(key, name, |sema, _, (variant, i), _| {
            let ty = sema.instance_ty(info.variants[variant].fields[i].ty, &ty_args)?;
            sema.type_id_of(ty)
        })
    }

    /// An error if types nest without end, as in a function that calls itself for `Option<T>`.
    pub(super) fn check_nesting(&self, ty: Ty) -> Res<()> {
        if self.tys.nesting(ty) > MAX_NESTING || self.types.len() >= MAX_MONO_INSTANCES {
            let msg = "the instances of a generic item do not end";
            return Err(self.type_error(msg, self.tys.error));
        }
        Ok(())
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
        // The poll function finds the captures at the places that they have in this order.
        let repr = Repr {
            is_c: state.is_some(),
            ..Repr::default()
        };
        let empty = TypeKind::empty_struct(name, true, repr);
        let id = self.types.declare(empty);
        self.types.expect(id);
        self.defs.to_ids.insert(ty, id);
        self.defs.from_ids.insert(id, ty);
        match self.fields_of_captures(state, &fields, &args) {
            Ok(fields) => self.types.complete(id, Parts::Fields(fields)),
            Err(e) => {
                self.types.abandon(id);
                self.defs.to_ids.remove(&ty);
                self.defs.from_ids.remove(&id);
                return Err(e);
            }
        }
        Ok(id)
    }

    fn fields_of_captures(
        &mut self,
        state: Option<TypeId>,
        captures: &[Ty],
        args: &Args,
    ) -> Res<Vec<StructFieldInfo>> {
        let mut fields = Vec::with_capacity(captures.len() + 1);
        fields.extend(state.map(|ty| field((String::from("$state"), ty))));
        for &ty in captures {
            let ty = self.instance_ty(ty, args)?;
            let name = format!("{}", fields.len());
            fields.push(field((name, self.type_id_of(ty)?)));
        }
        Ok(fields)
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
