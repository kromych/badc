//! Types that contain themselves by value, which have no end (E0072).

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use hashbrown::HashMap;

use super::super::Sema;
use super::super::generics::{GenericTypeId, GenericTypeKind};
use super::defs::AdtInfo;
use super::fields::listed;
use super::ty::{AdtId, Ty, TyKind};
use crate::rust::diag::{Phase, RustError};

/// The names of a circle that a message shows.
const SHOWN: usize = 5;

struct Visit<'a> {
    sema: &'a mut Sema,
    /// The types that are being visited, each a part of the one before.
    open: Vec<AdtId>,
    /// Whether a type that was visited has an end.
    ends: HashMap<AdtId, bool>,
    /// Which parameters of a type it holds a value of.
    holds: HashMap<AdtId, Rc<[bool]>>,
    errors: Vec<RustError>,
}

impl Sema {
    /// An error for each circle of types of the primary crate whose declarations say that they
    /// contain one another.
    pub(crate) fn check_recursive_types(&mut self) -> Vec<RustError> {
        let plain = self.plain_types.keys().map(|&ty| AdtId::Plain(ty));
        let generic =
            (0..self.generic_types.len()).map(|i| AdtId::Generic(GenericTypeId(i as u32)));
        let mut own: Vec<AdtId> = plain.chain(generic).filter(|&id| self.is_own(id)).collect();
        own.sort_by_key(|&id| self.position_of(id));
        let mut visit = Visit {
            sema: self,
            open: Vec::new(),
            ends: HashMap::new(),
            holds: HashMap::new(),
            errors: Vec::new(),
        };
        for id in own {
            visit.adt(id);
        }
        visit.errors
    }

    fn is_own(&self, id: AdtId) -> bool {
        let is_alias = |kind: &GenericTypeKind| {
            use GenericTypeKind::{Alias, OpaqueAlias};
            matches!(kind, Alias(_) | OpaqueAlias(_))
        };
        let is_own = |mod_id: usize| self.modules[mod_id].crate_root == 0;
        let decl = self.adt_decl(id);
        decl.is_ok_and(|d| is_own(d.mod_id) && !is_alias(&d.kind))
    }

    fn position_of(&self, id: AdtId) -> (u32, u32) {
        let decl = self.adt_decl(id);
        decl.map_or((0, 0), |d| (d.file.0, d.span.start))
    }
}

impl Visit<'_> {
    /// Whether the type has an end.
    fn adt(&mut self, id: AdtId) -> bool {
        if let Some(&ends) = self.ends.get(&id) {
            return ends;
        }
        if let Some(start) = self.open.iter().position(|&open| open == id) {
            let circle = self.open[start..].to_vec();
            self.report(circle);
            return false;
        }
        // What is wrong with the declaration itself is reported where it is used.
        let Ok(info) = self.sema.adt_info(id) else {
            return true;
        };
        self.open.push(id);
        let ends = field_types(&info).all(|ty| self.ty(ty));
        self.open.pop();
        self.ends.insert(id, ends);
        ends
    }

    fn ty(&mut self, ty: Ty) -> bool {
        match self.sema.tys.kind(ty).clone() {
            TyKind::Adt(id, args) => {
                if self.sema.is_own(id) && !self.adt(id) {
                    return false;
                }
                let holds = self.holds(id);
                let mut held = args.iter().zip(holds.iter()).filter(|(_, holds)| **holds);
                held.all(|(arg, _)| arg.ty().is_none_or(|ty| self.ty(ty)))
            }
            TyKind::Array(elem, _) => self.ty(elem),
            TyKind::Tuple(elems) => elems.iter().all(|&ty| self.ty(ty)),
            _ => true,
        }
    }

    fn holds(&mut self, id: AdtId) -> Rc<[bool]> {
        if let Some(known) = self.holds.get(&id) {
            return Rc::clone(known);
        }
        let Ok(info) = self.sema.adt_info(id) else {
            return Rc::from([]);
        };
        let mut held = vec![false; info.generics.params.len()];
        // The answer while the type is visited, if it contains itself.
        self.holds.insert(id, Rc::from(&held[..]));
        for ty in field_types(&info) {
            self.find_params(ty, &mut held);
        }
        let held: Rc<[bool]> = Rc::from(held);
        self.holds.insert(id, Rc::clone(&held));
        held
    }

    /// Marks the parameters whose values a value of the type holds.
    fn find_params(&mut self, ty: Ty, held: &mut [bool]) {
        match self.sema.tys.kind(ty).clone() {
            TyKind::Param(i, _) => {
                if let Some(held) = held.get_mut(i as usize) {
                    *held = true;
                }
            }
            TyKind::Adt(id, args) => {
                let inner = self.holds(id);
                for (arg, _) in args.iter().zip(inner.iter()).filter(|(_, holds)| **holds) {
                    if let Some(ty) = arg.ty() {
                        self.find_params(ty, held);
                    }
                }
            }
            TyKind::Array(elem, _) => self.find_params(elem, held),
            TyKind::Tuple(elems) => elems.iter().for_each(|&ty| self.find_params(ty, held)),
            _ => {}
        }
    }

    /// Reports the circle at the type that comes first in the source.
    fn report(&mut self, mut circle: Vec<AdtId>) {
        let positions = circle.iter().map(|&id| self.sema.position_of(id));
        let first = positions.enumerate().min_by_key(|&(_, at)| at);
        circle.rotate_left(first.map_or(0, |(i, _)| i));
        let Ok(decl) = self.sema.adt_decl(circle[0]) else {
            return;
        };
        let name = |&id: &AdtId| {
            let decl = self.sema.adt_decl(id);
            decl.map_or(String::new(), |d| format!("`{}`", d.name))
        };
        let names: Vec<String> = circle.iter().take(SHOWN).map(name).collect();
        let names = match circle.len() {
            n if n > SHOWN => format!("{} and {} more", names.join(", "), n - SHOWN),
            _ => listed(&names),
        };
        let msg = match circle.len() {
            1 => format!("recursive type {names} has infinite size"),
            _ => format!("recursive types {names} have infinite size"),
        };
        let path = self.sema.files[decl.file.0 as usize].path.clone();
        let error = RustError::new(Phase::Sema, decl.span, msg).with_file(path);
        self.errors.push(error);
    }
}

fn field_types(info: &AdtInfo) -> impl Iterator<Item = Ty> + '_ {
    info.variants.iter().flat_map(|v| &v.fields).map(|f| f.ty)
}
