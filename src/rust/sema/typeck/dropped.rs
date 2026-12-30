//! What dropping a value can use of the lifetimes in its type (Reference, `destructors`, and the
//! Rustonomicon on the drop check). A borrow that only a destructor could still use, and that
//! no destructor does, can end before the value.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::Sema;
use super::capture::is_copy;
use super::declared::ImplId;
use super::defs::*;
use super::lifetimes::Lt;
use super::select::Cx;
use super::ty::*;
use crate::hash::HashMap;
use crate::rust::ast::GenericParam;

/// What a destructor does with the values of a type parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Use {
    None,
    /// The type says that it owns such values. What drops them is not part of the type.
    Promised,
    /// It drops them.
    Dropped,
    /// It can do anything with them.
    Any,
}

/// An associated type whose values are dropped. What that does depends on the type that it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DroppedAssoc {
    pub ty: Ty,
    /// Its lifetimes. The number of a parameter is that of a position in the type of the value,
    /// or that of a parameter of the declaration.
    pub lts: Vec<Lt>,
    /// The type only says that it owns such values.
    pub is_promised: bool,
}

impl DroppedAssoc {
    fn with(mut self, param: impl Fn(u32) -> Lt) -> Self {
        for lt in &mut self.lts {
            if let Lt::Param(i) = *lt {
                *lt = param(i);
            }
        }
        self
    }
}

/// What dropping a value of a type does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Dropped {
    /// Whether it does anything, apart from what the values of other types need.
    pub has_destructor: bool,
    /// For each position whether it can use what has that lifetime.
    pub positions: Vec<bool>,
    /// The type parameters and what it does with their values.
    params: Vec<(u32, Use)>,
    pub assocs: Vec<DroppedAssoc>,
}

/// The same for a struct, an enum, or a union in its parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AdtDropped {
    has_destructor: bool,
    lifetimes: Vec<bool>,
    params: Vec<Use>,
    assocs: Vec<DroppedAssoc>,
    /// The types of the values that it owns have no end. All that they have is used.
    is_endless: bool,
}

/// With more associated types than that, or with one that is nested deeper, the type is taken for
/// an endless one.
const MAX_ASSOCS: usize = 4096;

#[derive(Default)]
pub(crate) struct DropTable {
    types: HashMap<Ty, Rc<Dropped>>,
    adts: HashMap<AdtId, Rc<AdtDropped>>,
}

impl Dropped {
    /// Whether dropping a value of the type can do anything.
    pub fn is_needed(&self) -> bool {
        self.has_destructor || self.drops_params() || self.assocs.iter().any(|a| !a.is_promised)
    }

    fn drops_params(&self) -> bool {
        self.params.iter().any(|(_, does)| *does >= Use::Dropped)
    }

    fn add(&mut self, of: Dropped) {
        let first = self.positions.len() as u32;
        self.has_destructor |= of.has_destructor;
        self.positions.extend(of.positions);
        self.params.extend(of.params);
        let assocs = of.assocs.into_iter();
        self.assocs
            .extend(assocs.map(|a| a.with(|i| Lt::Param(i + first))));
    }
}

impl Cx<'_> {
    /// Whether dropping a value of the type can do anything for some arguments of the item around
    /// it.
    pub(super) fn needs_drop(&mut self, ty: Ty) -> bool {
        let mut seen: Vec<Ty> = Vec::new();
        let mut open = alloc::vec![ty];
        while let Some(ty) = open.pop() {
            let ty = self.normalize(ty);
            if seen.contains(&ty) || is_copy(self, ty) {
                continue;
            }
            seen.push(ty);
            let Ok(of) = self.sema.dropped(ty) else {
                continue;
            };
            let is_unknown = matches!(self.kind(ty), TyKind::Proj(..) | TyKind::Opaque(..));
            if is_unknown || of.has_destructor || of.drops_params() {
                return true;
            }
            open.extend(of.assocs.iter().filter(|a| !a.is_promised).map(|a| a.ty));
        }
        false
    }
}

impl Sema {
    /// What dropping a value of the type `ty` does.
    pub(crate) fn dropped(&mut self, ty: Ty) -> Res<Rc<Dropped>> {
        if let Some(known) = self.defs.dropped.types.get(&ty) {
            return Ok(Rc::clone(known));
        }
        let mut found = Vec::new();
        self.find_dropped_adts(ty, &mut found);
        self.find_uses(found)?;
        let of = Rc::new(self.drop_of(ty)?);
        self.defs.dropped.types.insert(ty, Rc::clone(&of));
        Ok(of)
    }

    /// Dropping `ty` uses each of its lifetimes and values, or none.
    fn drop_all(&mut self, ty: Ty, is_used: bool) -> Res<Dropped> {
        let shape = self.places(ty)?;
        let of = if is_used { Use::Any } else { Use::None };
        Ok(Dropped {
            has_destructor: is_used,
            positions: alloc::vec![is_used; shape.positions.len()],
            params: shape.holes.iter().map(|h| (h.param, of)).collect(),
            assocs: Vec::new(),
        })
    }

    fn drop_of(&mut self, ty: Ty) -> Res<Dropped> {
        match self.tys.kind(ty).clone() {
            TyKind::Never
            | TyKind::Bool
            | TyKind::Char
            | TyKind::Int(_)
            | TyKind::Float(_)
            | TyKind::Str
            | TyKind::Var(_)
            | TyKind::Error
            | TyKind::Ref(..)
            | TyKind::Ptr(..)
            | TyKind::FnPtr(_)
            | TyKind::FnDef(..)
            // There are no elements.
            | TyKind::Array(_, Const::Value(0)) => self.drop_all(ty, false),
            TyKind::Param(i, _) => Ok(Dropped {
                has_destructor: false,
                positions: Vec::new(),
                params: alloc::vec![(i, Use::Dropped)],
                assocs: Vec::new(),
            }),
            TyKind::Array(t, _) | TyKind::Slice(t) => self.drop_of(t),
            TyKind::Tuple(ts) => self.drop_of_list(&ts),
            TyKind::Closure(id, args) => {
                let fields = self.fields_of_closure(id, &args)?;
                let result = self.result_of_closure(id, &args)?;
                let mut out = self.drop_of_list(&fields)?;
                out.add(self.drop_all(result, false)?);
                Ok(out)
            }
            TyKind::Coroutine(id, args) => {
                let fields = self.fields_of_closure(id, &args)?;
                let result = self.result_of_closure(id, &args)?;
                let mut out = self.drop_of_list(&fields)?;
                let captured = out.positions.len();
                out.add(self.drop_all(result, false)?);
                let Some(held) = self.held_by(id) else {
                    return self.drop_all(ty, true);
                };
                for &t in held.iter() {
                    let t = self.tys.subst(t, &args);
                    let of = self.drop_of(t)?;
                    if !of.is_needed() {
                        continue;
                    }
                    out.has_destructor = true;
                    // The lifetimes in what it holds are among those that it has captured.
                    let uses_any = of.positions.contains(&true)
                        || !of.params.is_empty()
                        || !of.assocs.is_empty();
                    if uses_any {
                        let captured = out.positions[..captured].iter_mut();
                        captured.for_each(|used| *used = true);
                    }
                }
                Ok(out)
            }
            // Nothing tells what the value is, or which other values it has.
            TyKind::Dyn(_) | TyKind::Opaque(..) => self.drop_all(ty, true),
            TyKind::Proj(..) => {
                let count = self.places(ty)?.positions.len();
                Ok(Dropped {
                    has_destructor: false,
                    positions: alloc::vec![false; count],
                    params: Vec::new(),
                    assocs: alloc::vec![DroppedAssoc {
                        ty,
                        lts: (0..count as u32).map(Lt::Param).collect(),
                        is_promised: false,
                    }],
                })
            }
            TyKind::Adt(id, args) => {
                let of = Rc::clone(&self.defs.dropped.adts[&id]);
                if of.is_endless {
                    return self.drop_all(ty, true);
                }
                let mut out = Dropped {
                    has_destructor: of.has_destructor,
                    positions: of.lifetimes.clone(),
                    params: Vec::new(),
                    assocs: Vec::new(),
                };
                let mut parts: Vec<Vec<Lt>> = Vec::with_capacity(args.len());
                for (arg, &does) in args.iter().zip(&of.params) {
                    let first = out.positions.len() as u32;
                    parts.push(Vec::new());
                    let Some(ty) = arg.ty() else {
                        continue;
                    };
                    let mut part = match does {
                        Use::None => self.drop_all(ty, false)?,
                        Use::Any => self.drop_all(ty, true)?,
                        Use::Promised | Use::Dropped => self.drop_of(ty)?,
                    };
                    if does == Use::Promised {
                        part.has_destructor = false;
                        for (_, does) in &mut part.params {
                            *does = (*does).min(Use::Promised);
                        }
                        part.assocs.iter_mut().for_each(|a| a.is_promised = true);
                    }
                    out.add(part);
                    let own = first..out.positions.len() as u32;
                    parts
                        .last_mut()
                        .expect("was put in")
                        .extend(own.map(Lt::Param));
                }
                let own: Vec<Lt> = (0..of.lifetimes.len() as u32).map(Lt::Param).collect();
                for a in &of.assocs {
                    let shape = self.places(a.ty)?;
                    let depths = |i: u32| self.depths_of(args[i as usize]);
                    let lts = shape.fill(&a.lts, &own, &parts, depths, |lt| lt);
                    out.assocs.push(DroppedAssoc {
                        ty: self.tys.subst(a.ty, &args),
                        lts,
                        is_promised: a.is_promised,
                    });
                }
                Ok(out)
            }
        }
    }

    fn drop_of_list(&mut self, types: &[Ty]) -> Res<Dropped> {
        let mut out = Dropped::default();
        for &t in types {
            out.add(self.drop_of(t)?);
        }
        Ok(out)
    }

    /// Adds the structs, enums, and unions that the value of a type can have as a part.
    fn find_dropped_adts(&mut self, ty: Ty, found: &mut Vec<AdtId>) {
        let kind = self.tys.kind(ty).clone();
        match &kind {
            TyKind::Adt(id, _)
                if !self.defs.dropped.adts.contains_key(id) && !found.contains(id) =>
            {
                found.push(*id);
            }
            TyKind::Closure(id, args) | TyKind::Coroutine(id, args) => {
                let fields = self.fields_of_closure(*id, args);
                for t in fields.into_iter().flatten() {
                    self.find_dropped_adts(t, found);
                }
                if let TyKind::Coroutine(..) = &kind
                    && let Some(held) = self.held_by(*id)
                {
                    for &t in held.iter() {
                        let t = self.tys.subst(t, args);
                        self.find_dropped_adts(t, found);
                    }
                }
            }
            _ => {}
        }
        let mut parts = Vec::new();
        super::infer::parts(&kind, &mut |t| parts.push(t));
        parts
            .into_iter()
            .for_each(|t| self.find_dropped_adts(t, found));
    }

    /// Finds what the destructors of the types `found`, and of the types of their fields, use:
    /// the least that agrees with their fields.
    fn find_uses(&mut self, mut found: Vec<AdtId>) -> Res<()> {
        let mut next = 0;
        while let Some(&id) = found.get(next) {
            next += 1;
            for field in self.adt_lifetimes(id)?.fields.iter().flatten() {
                self.find_dropped_adts(field.ty, &mut found);
            }
        }
        for &id in &found {
            let decl = self.adt_decl(id)?;
            let none = AdtDropped {
                has_destructor: false,
                lifetimes: alloc::vec![false; decl.generics.lifetimes.len()],
                params: alloc::vec![Use::None; decl.generics.len()],
                assocs: Vec::new(),
                is_endless: false,
            };
            self.defs.dropped.adts.insert(id, Rc::new(none));
        }
        let mut is_changed = !found.is_empty();
        while is_changed {
            is_changed = false;
            for &id in &found {
                let new = self.uses_by_fields(id)?;
                let old = self.defs.dropped.adts.get_mut(&id).expect("was put in");
                if **old != new {
                    *old = Rc::new(new);
                    is_changed = true;
                }
            }
        }
        Ok(())
    }

    fn uses_by_fields(&mut self, id: AdtId) -> Res<AdtDropped> {
        let mut out = AdtDropped::clone(&self.defs.dropped.adts[&id]);
        let lang = self.lang();
        if Some(id) == lang.phantom_data {
            out.params = alloc::vec![Use::Promised];
            return Ok(out);
        }
        // A box owns what its pointer, the first field, points to.
        if matches!(id, AdtId::Generic(g) if Some(g) == lang.boxed) {
            out.params[0] = Use::Dropped;
        }
        let info = self.adt_info(id)?;
        if Some(id) == lang.manually_drop || info.kind == AdtKind::Foreign {
            return Ok(out);
        }
        // The fields of a union are not dropped.
        if info.kind != AdtKind::Union {
            let declared = self.adt_lifetimes(id)?;
            for field in declared.fields.iter().flatten() {
                let of = self.drop_of(field.ty)?;
                out.has_destructor |= of.has_destructor;
                for (lt, _) in field.lts.iter().zip(&of.positions).filter(|(_, u)| **u) {
                    if let Lt::Param(i) = lt {
                        out.lifetimes[*i as usize] = true;
                    }
                }
                for (param, does) in of.params {
                    let known = &mut out.params[param as usize];
                    *known = (*known).max(does);
                }
                for a in of.assocs {
                    let a = a.with(|i| field.lts[i as usize]);
                    if !out.assocs.contains(&a) {
                        out.is_endless |= !self.limit().allows(self.tys.nesting(a.ty) as usize);
                        out.assocs.push(a);
                    }
                }
            }
            out.is_endless |= out.assocs.len() > MAX_ASSOCS;
            if out.is_endless {
                out.assocs.clear();
            }
        }
        self.add_destructor(id, &mut out)?;
        Ok(out)
    }

    /// The impl with the destructor of the type itself.
    pub(super) fn destructor_of(&mut self, id: AdtId) -> Option<usize> {
        let drop = self.lang().drop?;
        let impls = self.impls_for(drop, Some(Head::Adt(id)), false);
        impls.first().copied()
    }

    /// The destructor of the type itself uses everything but what its impl promises not to.
    fn add_destructor(&mut self, id: AdtId, out: &mut AdtDropped) -> Res<()> {
        let Some(idx) = self.destructor_of(id) else {
            return Ok(());
        };
        out.has_destructor = true;
        let of = self.impl_lifetimes(ImplId::Trait(idx))?;
        for (used, lt) in out.lifetimes.iter_mut().zip(of.self_ty.lts.iter()) {
            let may_dangle = matches!(lt, Lt::Param(i) if of.params.get(*i as usize).is_some_and(|p| p.may_dangle));
            *used |= !may_dangle;
        }
        let block = Rc::clone(&self.trait_impls[idx].block);
        let TyKind::Adt(_, args) = self.tys.kind(of.self_ty.ty).clone() else {
            return Ok(());
        };
        let may_dangle = |i: u32| {
            let param = block.generics.get(i as usize);
            matches!(param, Some(GenericParam::Type(t)) if t.may_dangle)
        };
        for (does, arg) in out.params.iter_mut().zip(args.iter()) {
            let dangles = match arg.ty().map(|t| self.tys.kind(t)) {
                Some(TyKind::Param(i, _)) => may_dangle(*i),
                _ => false,
            };
            if !dangles {
                *does = Use::Any;
            }
        }
        Ok(())
    }
}
