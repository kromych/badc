//! The lifetimes in the declarations of items.

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::hash::HashMap;

use super::super::constant::Queries;
use super::super::generics::{GenericTypeId, GenericTypeKind};
use super::super::{Sema, TraitId};
use super::defs::*;
use super::implied::Longest;
use super::lifetimes::*;
use super::lower::{Given, Lower};
use super::select::{Cx, is_async_call};
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::names;
use crate::rust::span::Span;

/// The lifetimes of a function, a constant, a static, an alias, or the associated type of an
/// impl.
#[derive(Debug)]
pub(crate) struct DefLifetimes {
    /// First those of what encloses the item.
    pub params: Vec<LtParam>,
    pub parent: usize,
    /// Whether each call of the function has its own lifetime for the parameter. The others
    /// belong to the function item (Reference, `type.fn-item.unique`): those that a bound names,
    /// and those that no argument tells.
    pub is_late: Vec<bool>,
    pub inputs: Vec<LtTy>,
    /// The parameter that is the lifetime of the list of variadic arguments (Reference,
    /// `items.fn.c-variadic.lifetime`).
    pub variadic: Option<u32>,
    /// The result of a function, or the type of anything else.
    pub output: LtTy,
    pub demands: Demands,
    pub opaques: Vec<OpaqueLifetimes>,
    /// Those of `Self` in an impl, and of the trait that is declared or that the impl is for.
    pub self_lts: Rc<[Lt]>,
    trait_lts: Rc<[Lt]>,
    pub errors: Vec<RustError>,
}

#[derive(Debug)]
pub(crate) struct AdtLifetimes {
    /// For each variant.
    pub fields: Vec<Vec<LtTy>>,
    pub demands: Demands,
    pub errors: Vec<RustError>,
}

/// What the parameters and the bounds of a function tell, before the type of its result.
struct Inputs {
    types: Vec<LtTy>,
    variadic: Option<u32>,
    notes: Option<Box<Notes>>,
    outer: Option<Outer>,
}

#[derive(Debug)]
pub(crate) struct ImplLifetimes {
    pub params: Vec<LtParam>,
    pub self_ty: LtTy,
    /// Those of the trait.
    pub of_trait: Rc<[Lt]>,
    pub demands: Demands,
    pub errors: Vec<RustError>,
}

#[derive(Debug)]
pub(crate) struct TraitLifetimes {
    pub params: Vec<LtParam>,
    /// Those of the supertraits, in the order of [`TraitInfo::supers`], or those of an
    /// associated type.
    pub demands: Demands,
    pub errors: Vec<RustError>,
}

impl ImplLifetimes {
    /// What the source calls the lifetime `lt` of the declaration.
    pub fn name_of(&self, lt: Lt, tys: &TyTable) -> String {
        let param = match lt {
            Lt::Static => return String::from("'static"),
            Lt::Param(i) => self.params[i as usize].name,
            _ => None,
        };
        param.map_or_else(
            || String::from("'_"),
            |name| alloc::format!("'{}", tys.name(name)),
        )
    }
}

/// An impl of a trait or an inherent impl, by its index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ImplId {
    Trait(usize),
    Inherent(usize),
}

#[derive(Default)]
pub(crate) struct LifetimeTable {
    defs: Queries<DefId, Rc<DefLifetimes>>,
    adts: HashMap<AdtId, Rc<AdtLifetimes>>,
    /// Whether a type names bounds with lifetimes.
    bounded: HashMap<Ty, bool>,
    impls: Queries<ImplId, Rc<ImplLifetimes>>,
    traits: Queries<TraitId, Rc<TraitLifetimes>>,
    assocs: Queries<(TraitId, Symbol), Rc<TraitLifetimes>>,
    clauses: Queries<(TraitId, Option<Symbol>), Rc<Demands>>,
    /// Those clauses of a trait that are about one of its associated types.
    of_assocs: HashMap<(TraitId, Symbol), Rc<Demands>>,
    outlived: Queries<TraitId, Rc<[Lt]>>,
    /// The number of lifetime parameters of the functions whose parameters are lowered.
    counts: HashMap<DefId, usize>,
}

/// The lifetime parameters as arguments where they are declared.
fn identity(count: usize) -> Rc<[Lt]> {
    (0..count as u32).map(Lt::Param).collect()
}

impl Lower<'_> {
    /// `te` with its lifetimes.
    fn with_lifetimes(&mut self, te: &TypeExpr) -> Res<LtTy> {
        let mark = self.mark();
        let ty = self.ty(te)?;
        self.noted_type(ty, mark)
    }

    /// Notes the errors in the lifetimes of the defaults of these parameters.
    fn defaults(&mut self, params: &GenericParams) -> Res<()> {
        let never = Elided::Never(Never::Bound);
        let outside = self.notes.as_mut().map(|n| n.set_elided(never));
        // A trait has `Self` before its own parameters.
        let first = self.scope.generics.params.len() - params.len();
        for (i, p) in params.iter().enumerate() {
            if let GenericParam::Type(p) = p
                && let Some(te) = &p.default
            {
                let scope = Rc::new(self.scope.of_default(first + i));
                let scope = core::mem::replace(&mut self.scope, scope);
                self.with_lifetimes(te)?;
                self.scope = scope;
            }
        }
        if let (Some(notes), Some(outside)) = (&mut self.notes, outside) {
            notes.set_elided(outside);
        }
        Ok(())
    }

    fn noted_type(&mut self, ty: Ty, mark: usize) -> Res<LtTy> {
        let lts: Rc<[Lt]> = self.noted(mark).into();
        let count = self.sema.places(ty)?.positions.len();
        if count != lts.len() {
            let what = alloc::format!("{count} positions and {} lifetimes in", lts.len());
            return Err(self.sema.type_error(&what, ty));
        }
        Ok(LtTy { ty, lts })
    }
}

impl Cx<'_> {
    /// The type that the body of an item with the lifetimes `of` writes as `te`, with the
    /// errors in its lifetimes. Those that it leaves out are open. With `in_expr`, it begins a
    /// path in an expression, which can leave out all arguments.
    pub(super) fn written_lifetimes(
        &mut self,
        scope: &Rc<Scope>,
        of: Option<&DefLifetimes>,
        te: &TypeExpr,
        in_expr: bool,
    ) -> Res<(LtTy, Vec<RustError>)> {
        let notes = match of {
            Some(of) => {
                let mut notes = Notes::new(Elided::Open);
                notes.params.clone_from(&of.params);
                notes.self_lts = Rc::clone(&of.self_lts);
                notes.trait_lts = Rc::clone(&of.trait_lts);
                notes
            }
            None => Notes::without_declaration(self.sema, scope)?,
        };
        let mut lower = Lower::new(self.sema, scope);
        lower.holes = Some(&mut self.infer);
        lower.in_expr = in_expr;
        lower.notes = Some(Box::new(notes));
        let written = lower.with_lifetimes(te)?;
        let errors = lower.notes.map_or_else(Vec::new, |n| n.errors);
        Ok((written, errors))
    }

    /// The same for a lifetime.
    pub(super) fn written_lifetime(
        &mut self,
        of: Option<&DefLifetimes>,
        l: &Lifetime,
    ) -> (Lt, Vec<RustError>) {
        let mut notes = Notes::new(Elided::Open);
        if let Some(of) = of {
            notes.params.clone_from(&of.params);
        }
        let lt = notes.read(l, &mut self.sema.tys);
        (lt, notes.errors)
    }
}

impl Sema {
    pub(crate) fn def_lifetimes(&mut self, id: DefId) -> Res<Rc<DefLifetimes>> {
        let cycle = |s: &Self| s.cycle_of(id, "the lifetimes of");
        let make = |s: &mut Self| s.make_def_lifetimes(id).map(Rc::new);
        self.query(|s| &mut s.defs.lifetimes.defs, id, cycle, make)
    }

    /// The number of the lifetime parameters of `id`, those that the source leaves out included.
    pub(super) fn count_of_lifetimes(&mut self, id: DefId) -> Res<usize> {
        match self.defs.lifetimes.counts.get(&id) {
            Some(count) => Ok(*count),
            None => Ok(self.def_lifetimes(id)?.params.len()),
        }
    }

    /// What makes the type of an inherent impl well-formed. Its items rely on that, as those of a
    /// trait impl do, which the use of the trait demands.
    fn demands_of_type(&mut self, of: &LtTy, info: &DefInfo, span: Span) -> Res<Vec<Outlives>> {
        let lt = |lt: &Lt| match lt {
            Lt::Param(i) => of.lts[*i as usize],
            other => *other,
        };
        let is_free = |l: &Lt| matches!(l, Lt::Param(_) | Lt::Static);
        let mut out = Vec::new();
        for r in self.relations(of.ty)?.iter() {
            let shorter = lt(&r.shorter);
            if !is_free(&shorter) {
                continue;
            }
            let of_param = |s: &mut Self, p: u32| {
                let name = info.generics.params[p as usize].name;
                let ty = s.tys.mk(TyKind::Param(p, name));
                let lts = Rc::new([]);
                Longer::Type(LtTy { ty, lts })
            };
            let of_lifetime = |l: &Lt| is_free(&lt(l)).then(|| Longer::Lifetime(lt(l)));
            let longer: Vec<Longer> = match &r.longer {
                Longest::Lifetime(l) => of_lifetime(l).into_iter().collect(),
                Longest::Param(p) => alloc::vec![of_param(self, *p)],
                Longest::Alias(ty, lts, inside) => {
                    let places = self.places(*ty)?;
                    let of = Longest::Alias(*ty, lts.iter().map(lt).collect(), *inside);
                    match of.settled(&places) {
                        Longest::Alias(ty, lts, 0) => {
                            let lts = lts.into();
                            alloc::vec![Longer::Type(LtTy { ty, lts })]
                        }
                        // No type outside of the binder stands for it, but all that it depends on.
                        _ => {
                            let lifetimes = lts.iter().filter_map(of_lifetime);
                            let lifetimes: Vec<Longer> = lifetimes.collect();
                            let params = places.holes.iter().map(|h| of_param(self, h.param));
                            lifetimes.into_iter().chain(params).collect()
                        }
                    }
                }
            };
            out.extend(longer.into_iter().map(|longer| Outlives {
                longer,
                shorter,
                span,
            }));
        }
        Ok(out)
    }

    /// The notes for the item `def` with what the impl or trait around it declares, and that
    /// impl.
    fn begin_notes(&mut self, def: Def) -> Res<(Notes, Option<Rc<ImplLifetimes>>)> {
        let within = match def {
            Def::Inherent(i, _) => Some(self.impl_lifetimes(ImplId::Inherent(i))?),
            Def::ImplItem(i, _) => Some(self.impl_lifetimes(ImplId::Trait(i))?),
            _ => None,
        };
        let mut notes = Notes::new(Elided::Static);
        if let Some(of) = &within {
            notes.params.clone_from(&of.params);
            notes.self_lts = Rc::clone(&of.self_ty.lts);
            notes.trait_lts = Rc::clone(&of.of_trait);
        } else if let Def::Trait(tid, _) = def {
            notes.params.clone_from(&self.trait_lifetimes(tid)?.params);
            notes.trait_lts = identity(notes.params.len());
        }
        notes.parent = notes.params.len();
        Ok((notes, within))
    }

    /// How many items with bounds are around the item `def`.
    fn parents(def: Def) -> usize {
        let is_inside = matches!(def, Def::Inherent(..) | Def::ImplItem(..) | Def::Trait(..));
        usize::from(is_inside)
    }

    /// Finds the number of lifetime parameters of the function `id`, before the type of its result
    /// is known.
    pub(super) fn count_lifetimes(
        &mut self,
        id: DefId,
        decl: &FnDecl,
        scope: &Rc<Scope>,
        has_self: bool,
    ) -> Res<()> {
        let def = self.def(id);
        let (notes, _) = self.begin_notes(def)?;
        self.inputs(id, decl, (scope, has_self), (notes, Self::parents(def)))?;
        Ok(())
    }

    fn make_def_lifetimes(&mut self, id: DefId) -> Res<DefLifetimes> {
        let def = self.def(id);
        let info = self.def_info(id)?;
        if let Def::Ctor(adt, variant) = def {
            return self.ctor_lifetimes(adt, variant);
        }
        let (mut notes, within) = self.begin_notes(def)?;
        if let (Def::Inherent(i, _), Some(of)) = (def, &within) {
            let decl = self.fn_decl(def);
            // Whoever has a receiver sees to it that its type is well-formed.
            if !decl.is_some_and(|f| f.has_self()) {
                let span = self.generic_impls[i].block.target.span;
                notes.demands.outlives = self.demands_of_type(&of.self_ty, &info, span)?;
            }
        }
        let parents = Self::parents(def);
        if let Some(decl) = self.fn_decl(def).cloned() {
            return self.fn_lifetimes(id, &decl, &info, (notes, parents));
        }
        let mut is_alias = matches!(def, Def::Alias(_));
        let te = match def {
            Def::Alias(gid) => {
                let decl = Rc::clone(&self.generic_types[gid.0 as usize]);
                notes.declare(&decl.generics.lifetimes, &mut self.tys);
                notes.set_elided(Elided::Never(Never::Item));
                match &decl.kind {
                    GenericTypeKind::Alias { ty, .. } => ty.clone(),
                    _ => return Err(no_item()),
                }
            }
            Def::ImplItem(i, k) => {
                let block = Rc::clone(&self.trait_impls[i].block);
                match &block.items[k as usize].kind {
                    ItemKind::TypeAlias(a) => {
                        is_alias = true;
                        notes.declare(&a.generics.lifetimes, &mut self.tys);
                        let own = notes.params.len() - notes.parent;
                        notes.set_elided(Elided::Never(match own {
                            0 => Never::AssocType,
                            _ => Never::Bound,
                        }));
                        a.ty.clone()
                    }
                    ItemKind::Const(c) => c.ty.clone(),
                    _ => return Err(no_item()),
                }
            }
            _ => self.value_type(def).cloned().ok_or_else(no_item)?,
        };
        if parents > 0 && self.is_constant(id) {
            notes.show_hidden();
        }
        self.defs.lifetimes.counts.insert(id, notes.params.len());
        let mut lower = Lower::new(self, &info.scope);
        if is_alias {
            lower.opaque_of = Ok(id);
        }
        lower.notes = Some(Box::new(notes));
        if let Def::Alias(gid) = def {
            let decl = Rc::clone(&lower.sema.generic_types[gid.0 as usize]);
            lower.defaults(&decl.generics)?;
        }
        let output = lower.with_lifetimes(&te)?;
        let mut notes = lower.notes;
        self.declared_preds(&info.scope, &mut notes, parents)?;
        let notes = *notes.ok_or_else(no_item)?;
        Ok(DefLifetimes {
            is_late: alloc::vec![false; notes.params.len()],
            params: notes.params,
            parent: notes.parent,
            inputs: Vec::new(),
            variadic: None,
            output,
            demands: notes.demands,
            opaques: notes.opaques,
            self_lts: notes.self_lts,
            trait_lts: notes.trait_lts,
            errors: notes.errors,
        })
    }

    fn ctor_lifetimes(&mut self, adt: AdtId, variant: u32) -> Res<DefLifetimes> {
        let of = self.adt_lifetimes(adt)?;
        let info = self.adt_info(adt)?;
        let decl = self.adt_decl(adt)?;
        let args = info.generics.identity(&mut self.tys);
        let mut notes = Notes::new(Elided::Static);
        notes.declare(&decl.generics.lifetimes, &mut self.tys);
        Ok(DefLifetimes {
            parent: 0,
            is_late: alloc::vec![false; notes.params.len()],
            inputs: of.fields[variant as usize].clone(),
            variadic: None,
            output: LtTy {
                ty: self.tys.adt(adt, args),
                lts: identity(notes.params.len()),
            },
            params: notes.params,
            demands: of.demands.clone(),
            opaques: Vec::new(),
            self_lts: Rc::new([]),
            trait_lts: Rc::new([]),
            errors: Vec::new(),
        })
    }

    /// The lifetimes of the parameters and the bounds of the function `id`, whose signature has
    /// this scope.
    fn inputs(
        &mut self,
        id: DefId,
        decl: &FnDecl,
        (scope, has_self): (&Rc<Scope>, bool),
        (mut notes, parents): (Notes, usize),
    ) -> Res<Inputs> {
        notes.declare(&decl.generics.lifetimes, &mut self.tys);
        let own = decl.generics.lifetimes.iter().map(|p| {
            let name = &p.lifetime.name;
            decl.generics.bounds_name(&decl.where_clause, name)
        });
        notes.early = Some(
            core::iter::repeat_n(true, notes.parent)
                .chain(own)
                .collect(),
        );
        let mut lower = Lower::new(self, scope);
        lower.notes = Some(Box::new(notes));
        let outer = lower.begin_params();
        if is_async(decl) {
            lower.notes.iter_mut().for_each(|n| n.is_async());
        }
        let mut inputs = Vec::with_capacity(decl.params.len());
        let mut receiver = Receiver::None;
        for p in decl.params.iter() {
            let mark = lower.mark();
            let ty = match p {
                FnParam::SelfParam { by, span } => {
                    let self_ty = lower.self_ty(*span)?;
                    match by {
                        SelfBy::Value { .. } => {
                            lower.note_self();
                            self_ty
                        }
                        SelfBy::Ref { lifetime, mutable } => {
                            let outside = lower.enter_reference(lifetime.as_deref(), *span);
                            lower.note_self();
                            lower.restore(outside);
                            lower.sema.tys.reference(*mutable, self_ty)
                        }
                    }
                }
                FnParam::Typed { ty, .. } => lower.ty(ty)?,
                FnParam::Variadic { .. } => break,
            };
            let input = lower.noted_type(ty, mark)?;
            if inputs.is_empty() && has_self {
                let found = lower.sema.lifetimes_of_self(&input, scope.self_ty)?;
                receiver = Receiver::of(&found);
                lower
                    .notes
                    .iter_mut()
                    .for_each(|n| n.end_receiver(receiver));
            }
            inputs.push(input);
        }
        // The bounds can add parameters, which the result can depend on.
        let mut notes = lower.notes;
        let used = notes.as_mut().map(|n| n.end_params());
        let is_variadic = |p: &FnParam| matches!(p, FnParam::Variadic { .. });
        let notes_of_list = notes
            .as_mut()
            .filter(|_| decl.params.iter().any(is_variadic));
        let variadic = notes_of_list.map(|n| n.unnamed());
        self.declared_preds(scope, &mut notes, parents)?;
        if let (Some(n), Some(used)) = (&mut notes, used) {
            n.begin_output(used, receiver);
            self.defs.lifetimes.counts.insert(id, n.params.len());
        }
        Ok(Inputs {
            types: inputs,
            variadic,
            notes,
            outer,
        })
    }

    fn fn_lifetimes(
        &mut self,
        id: DefId,
        decl: &FnDecl,
        info: &DefInfo,
        begun: (Notes, usize),
    ) -> Res<DefLifetimes> {
        let given = (&info.scope, info.sig.has_self);
        let Inputs {
            types: inputs,
            variadic,
            notes,
            outer,
        } = self.inputs(id, decl, given, begun)?;
        let mut lower = Lower::new(self, &info.scope);
        lower.notes = notes;
        lower.opaque_of = Ok(id);
        let output = match &decl.ret {
            Some(te) => lower.with_lifetimes(te)?,
            None => LtTy {
                ty: lower.sema.tys.unit,
                lts: Rc::new([]),
            },
        };
        lower.end_signature(outer);
        let notes = *lower.notes.ok_or_else(no_item)?;
        let all = 0..notes.params.len();
        let is_late = all.map(|i| {
            let lt = Lt::Param(i as u32);
            let is_in = |t: &LtTy| t.lts.contains(&lt);
            i >= notes.parent
                && !notes.demands.names(lt)
                && (inputs.iter().any(is_in) || !is_in(&output))
        });
        Ok(DefLifetimes {
            is_late: is_late.collect(),
            params: notes.params,
            parent: notes.parent,
            inputs,
            variadic,
            output,
            demands: notes.demands,
            opaques: notes.opaques,
            self_lts: notes.self_lts,
            trait_lts: notes.trait_lts,
            errors: notes.errors,
        })
    }

    /// The lifetimes of the references in the type of `self` that lead to `Self`
    /// (`lifetime-elision.function.receiver-lifetime`).
    // The Reference names only `&Self` and `&mut Self`. Those in smart pointers follow rustc.
    fn lifetimes_of_self(&mut self, input: &LtTy, self_ty: Option<Ty>) -> Res<Vec<Lt>> {
        let mut found = Vec::new();
        let mut todo = alloc::vec![(input.ty, 0)];
        while let Some((ty, mut at)) = todo.pop() {
            match self.tys.kind(ty).clone() {
                TyKind::Ref(_, t) => {
                    if self_ty.is_some_and(|own| self.names(t, own)) {
                        found.push(input.lts[at]);
                    }
                    todo.push((t, at + 1));
                }
                TyKind::Adt(id, args) => {
                    at += self.adt_decl(id)?.generics.lifetimes.len();
                    for t in args.iter().filter_map(Arg::ty) {
                        todo.push((t, at));
                        at += self.places(t)?.positions.len();
                    }
                }
                _ => {}
            }
        }
        Ok(found)
    }

    /// Whether `part` is `ty` or a type in it.
    fn names(&self, ty: Ty, part: Ty) -> bool {
        let mut is_named = ty == part;
        super::infer::parts(self.tys.kind(ty), &mut |t| {
            is_named = is_named || self.names(t, part)
        });
        is_named
    }

    /// Whether the type names a struct, enum, union, or associated type that has bounds with
    /// lifetimes.
    pub(super) fn names_bounds(&mut self, ty: Ty) -> bool {
        if let Some(known) = self.defs.lifetimes.bounded.get(&ty) {
            return *known;
        }
        let has = |demands: &Demands| demands.own().0.iter().any(|p| !p.lts.is_empty());
        let mut found = match *self.tys.kind(ty) {
            TyKind::Adt(id, _) => self.adt_lifetimes(id).is_ok_and(|of| has(&of.demands)),
            TyKind::Proj(tid, name, _) if !is_async_call(tid) => {
                let mut clauses = |of| self.trait_clauses(tid, of).is_ok_and(|c| has(&c));
                clauses(None) || clauses(Some(name))
            }
            _ => false,
        };
        let mut parts = Vec::new();
        super::infer::parts(self.tys.kind(ty), &mut |t| parts.push(t));
        found = found || parts.into_iter().any(|t| self.names_bounds(t));
        self.defs.lifetimes.bounded.insert(ty, found);
        found
    }

    pub(crate) fn adt_lifetimes(&mut self, id: AdtId) -> Res<Rc<AdtLifetimes>> {
        if let Some(found) = self.defs.lifetimes.adts.get(&id) {
            return Ok(Rc::clone(found));
        }
        let decl = self.adt_decl(id)?;
        let scope = self.decl_scope(id, &decl)?;
        let mut notes = Notes::new(Elided::Never(Never::Item));
        notes.declare(&decl.generics.lifetimes, &mut self.tys);
        notes.self_lts = identity(notes.params.len());
        let mut lower = Lower::new(self, &scope);
        lower.notes = Some(Box::new(notes));
        let mut fields = Vec::new();
        for v in decl.variants() {
            let of_variant = v.fields.iter().map(|f| lower.with_lifetimes(f.ty));
            fields.push(of_variant.collect::<Res<Vec<_>>>()?);
        }
        lower.defaults(&decl.generics)?;
        let mut notes = lower.notes;
        self.declared_preds(&scope, &mut notes, 0)?;
        let notes = *notes.ok_or_else(no_item)?;
        let out = Rc::new(AdtLifetimes {
            fields,
            demands: notes.demands,
            errors: notes.errors,
        });
        self.defs.lifetimes.adts.insert(id, Rc::clone(&out));
        Ok(out)
    }

    pub(crate) fn impl_lifetimes(&mut self, id: ImplId) -> Res<Rc<ImplLifetimes>> {
        let block = match id {
            ImplId::Trait(i) => Rc::clone(&self.trait_impls[i].block),
            ImplId::Inherent(i) => Rc::clone(&self.generic_impls[i].block),
        };
        let cycle = |_: &Self| impl_cycle(&block);
        let make = |s: &mut Self| s.make_impl_lifetimes(id, &block).map(Rc::new);
        self.query(|s| &mut s.defs.lifetimes.impls, id, cycle, make)
    }

    fn make_impl_lifetimes(&mut self, id: ImplId, block: &ImplBlock) -> Res<ImplLifetimes> {
        let info = match id {
            ImplId::Trait(i) => self.trait_impl(i)?,
            ImplId::Inherent(i) => self.inherent_impl(i)?,
        };
        let mut notes = Notes::new(Elided::Fresh(None));
        notes.show_hidden();
        notes.declare(&block.generics.lifetimes, &mut self.tys);
        let mut lower = Lower::new(self, &info.scope);
        lower.notes = Some(Box::new(notes));
        let self_ty = lower.with_lifetimes(&block.target)?;
        if let Some(n) = &mut lower.notes {
            // The arguments of the trait can name it.
            n.self_lts = Rc::clone(&self_ty.lts);
        }
        let mut of_trait: Rc<[Lt]> = Rc::new([]);
        if let (Some(tr), Some((path, args))) = (&info.trait_ref, &block.trait_path) {
            let last = path.len().saturating_sub(1);
            let at = lower.sema.sources.segment(block.trait_span, last);
            let given = Given::new(args, at);
            let mark = lower.mark();
            lower.trait_args(tr.trait_id, (self_ty.ty, &self_ty.lts), given)?;
            of_trait = lower.noted(mark).into();
        }
        let mut notes = lower.notes;
        if let Some(n) = &mut notes {
            n.trait_lts = Rc::clone(&of_trait);
        }
        self.declared_preds(&info.scope, &mut notes, 0)?;
        let notes = *notes.ok_or_else(no_item)?;
        Ok(ImplLifetimes {
            params: notes.params,
            self_ty,
            of_trait,
            demands: notes.demands,
            errors: notes.errors,
        })
    }

    /// The notes for the bounds that the trait `decl` puts on `Self`.
    pub(super) fn trait_notes(&mut self, decl: &TraitDecl) -> Box<Notes> {
        let mut notes = Notes::new(Elided::Never(Never::Item));
        notes.declare(&decl.generics.lifetimes, &mut self.tys);
        notes.trait_lts = identity(notes.params.len());
        Box::new(notes)
    }

    pub(crate) fn trait_lifetimes(&mut self, tid: TraitId) -> Res<Rc<TraitLifetimes>> {
        let decl = Rc::clone(&self.traits[tid.0 as usize].decl);
        let cycle = |_: &Self| {
            let message = alloc::format!(
                "cycle detected when computing the lifetimes of `{}`",
                decl.name
            );
            RustError::new(Phase::Sema, decl.span, message)
        };
        let make = |s: &mut Self| {
            let scope = Rc::clone(&s.trait_info(tid)?.scope);
            let notes = s.trait_notes(&decl);
            let mut lower = Lower::new(s, &scope);
            lower.notes = Some(notes);
            let self_ty = lower.self_ty(decl.span)?;
            lower.self_bounds(self_ty, &decl, &mut Vec::new())?;
            lower.defaults(&decl.generics)?;
            let notes = *lower.notes.ok_or_else(no_item)?;
            Ok(Rc::new(TraitLifetimes {
                params: notes.params,
                demands: notes.demands,
                errors: notes.errors,
            }))
        };
        self.query(|s| &mut s.defs.lifetimes.traits, tid, cycle, make)
    }

    /// What the trait demands of its parameters and in its where clause, or its associated type
    /// `name` in the same places. First is that `Self` has the trait. What the where clause says
    /// of `Self` is one of the supertraits.
    pub(crate) fn trait_clauses(&mut self, tid: TraitId, name: Option<Symbol>) -> Res<Rc<Demands>> {
        let decl = Rc::clone(&self.traits[tid.0 as usize].decl);
        let cycle = |_: &Self| {
            let of = &decl.name;
            let message =
                alloc::format!("cycle detected when computing the where clause of `{of}`");
            RustError::new(Phase::Sema, decl.span, message)
        };
        let make = |s: &mut Self| {
            let mut notes = s.trait_notes(&decl);
            let scope = match name {
                Some(name) => {
                    let (generics, scope) = s.assoc_scope(tid, name)?;
                    notes.parent = notes.params.len();
                    notes.declare(&generics.lifetimes, &mut s.tys);
                    scope
                }
                None => Rc::clone(&s.trait_info(tid)?.scope),
            };
            let mut notes = Some(notes);
            s.declared_preds(&scope, &mut notes, usize::from(name.is_some()))?;
            let demands = notes.ok_or_else(no_item)?.demands;
            Ok(Rc::new(match (name, scope.self_ty) {
                (None, Some(of)) => demands.without(of, &s.tys),
                _ => demands,
            }))
        };
        self.query(|s| &mut s.defs.lifetimes.clauses, (tid, name), cycle, make)
    }

    /// What the where clause of the trait says of its associated type `name` or of one to which
    /// that leads. It holds for every type with the trait, as the bounds of the associated type.
    pub(crate) fn assoc_clauses(&mut self, tid: TraitId, name: Symbol) -> Res<Rc<Demands>> {
        if let Some(known) = self.defs.lifetimes.of_assocs.get(&(tid, name)) {
            return Ok(Rc::clone(known));
        }
        let mut about = Demands::default();
        if !self.traits[tid.0 as usize].decl.where_clause.is_empty() {
            let scope = Rc::clone(&self.trait_info(tid)?.scope);
            let args = scope.generics.identity(&mut self.tys);
            let ty = self.tys.mk(TyKind::Proj(tid, name, args.into()));
            let clauses = self.trait_clauses(tid, None)?;
            let (preds, outlives) = clauses.own();
            let is_about = |of: Ty| self.tys.is_type_of(of, ty);
            let preds = preds.iter().filter(|p| is_about(p.pred.self_ty(&self.tys)));
            about.preds.extend(preds.cloned());
            let of_type = |o: &&Outlives| matches!(&o.longer, Longer::Type(t) if is_about(t.ty));
            about
                .outlives
                .extend(outlives.iter().filter(of_type).cloned());
        }
        let about = Rc::new(about);
        let known = Rc::clone(&about);
        self.defs.lifetimes.of_assocs.insert((tid, name), known);
        Ok(about)
    }

    /// Adds to `told` the lifetime parameters that `demands` tells: an associated type or the
    /// result of a call tells its own if all that it depends on are known (Reference,
    /// `items.impl.generics.constrain`). `types` are the known type parameters.
    pub(super) fn tell_lifetimes(
        &mut self,
        demands: &Demands,
        types: &[u32],
        told: &mut Vec<u32>,
    ) -> Res<()> {
        let mut open: Vec<(Vec<u32>, Vec<u32>)> = Vec::new();
        for p in &demands.preds {
            let mut needed = Vec::new();
            let output = match &p.pred {
                Pred::Proj(proj, ty) => {
                    self.tys.params_of(*proj, &mut needed);
                    *ty
                }
                Pred::Fn(f) => {
                    let of = f.params.iter().chain([&f.callee]);
                    of.for_each(|&t| self.tys.params_of(t, &mut needed));
                    f.ret
                }
                Pred::Trait(_) => continue,
            };
            if !needed.iter().all(|i| types.contains(i)) {
                continue;
            }
            let count = self.places(output)?.positions.len();
            let (of, lts) = p.lts.split_at(p.lts.len() - count);
            let of = of.iter().filter_map(|lt| match lt {
                Lt::Param(i) => Some(*i),
                _ => None,
            });
            open.push((of.collect(), self.fixed_params(output, lts)?));
        }
        let is_told = |told: &[u32], of: &[u32]| of.iter().all(|i| told.contains(i));
        while let Some(i) = open.iter().position(|(of, _)| is_told(told, of)) {
            told.append(&mut open.swap_remove(i).1);
        }
        Ok(())
    }

    /// The parameters of the associated type `name` of a trait, and the scope inside of it.
    pub(super) fn assoc_scope(
        &mut self,
        tid: TraitId,
        name: Symbol,
    ) -> Res<(GenericParams, Rc<Scope>)> {
        let decl = Rc::clone(&self.traits[tid.0 as usize].decl);
        let text = self.tys.name(name);
        let item = decl.items.iter().find_map(|item| match item {
            TraitItem::Type {
                name,
                generics,
                where_clause,
                ..
            } if name == text => Some((generics, where_clause)),
            _ => None,
        });
        let (generics, where_clause) = item.ok_or_else(no_item)?;
        let scope = Rc::clone(&self.trait_info(tid)?.scope);
        let decls = BoundDecls {
            mod_id: scope.mod_id,
            generics: generics.clone(),
            where_clause: where_clause.clone(),
        };
        Ok((generics.clone(), self.extend_scope(&scope, decls, true)?))
    }

    /// What the declaration of a trait says of its supertraits for the bound `tr`, which has the
    /// lifetimes `lts` and is in a binder with `bound` ones. Those that a supertrait binds itself
    /// come after them.
    pub(super) fn super_bounds(
        &mut self,
        tr: &TraitRef,
        lts: &[Lt],
        bound: usize,
    ) -> Res<Vec<(Pred, Vec<Lt>)>> {
        let supers = self.trait_lifetimes(tr.trait_id)?;
        let of_self = self.places(tr.self_ty())?.positions.len();
        let (own, rest) = lts.split_at(of_self);
        let (lifetimes, of_args) = rest.split_at(supers.params.len());
        let of_args = [own, of_args].concat();
        let args = self.split_lifetimes(&tr.args, &of_args)?;
        let mut out = Vec::with_capacity(supers.demands.preds.len());
        for p in &supers.demands.preds {
            // The declaration of a type whose variance it would need can ask for this.
            let shape = self.places_of_pred(&p.pred)?;
            let depths = shape.positions.iter().map(|p| p.depth);
            let own = p.lts.iter().zip(depths).map(|(lt, of)| match *lt {
                Lt::Bound { depth, index } if depth == of => Lt::Bound {
                    depth,
                    index: index + bound as u32,
                },
                other => other,
            });
            let own: Vec<Lt> = own.collect();
            let depths = |i: u32| self.depths_of(tr.args[i as usize]);
            let lts = shape.fill(&own, lifetimes, &args, depths, |lt| lt);
            out.push((p.pred.subst(&mut self.tys, &tr.args), lts));
        }
        Ok(out)
    }

    /// The bounds that the trait puts on its associated type `name`.
    pub(crate) fn assoc_lifetimes(
        &mut self,
        tid: TraitId,
        name: Symbol,
    ) -> Res<Rc<TraitLifetimes>> {
        let decl = Rc::clone(&self.traits[tid.0 as usize].decl);
        let cycle = |s: &Self| {
            let (name, of) = (s.tys.name(name), &decl.name);
            let message =
                alloc::format!("cycle detected when computing the bounds of `{of}::{name}`");
            RustError::new(Phase::Sema, decl.span, message)
        };
        let make = |s: &mut Self| {
            let text = String::from(s.tys.name(name));
            let bounds = decl.items.iter().find_map(|item| match item {
                TraitItem::Type {
                    name: n, bounds, ..
                } if *n == text => Some(bounds),
                _ => None,
            });
            let bounds = bounds.ok_or_else(no_item)?;
            let (generics, scope) = s.assoc_scope(tid, name)?;
            let mut notes = s.trait_notes(&decl);
            notes.parent = notes.params.len();
            notes.errors.clear();
            notes.declare(&generics.lifetimes, &mut s.tys);
            let own = identity(notes.params.len());
            let args = scope.generics.identity(&mut s.tys);
            let ty = s.tys.mk(TyKind::Proj(tid, name, args.into()));
            let is_sized = s.is_sized_by_default(bounds, scope.mod_id);
            let mut lower = Lower::new(s, &scope);
            lower.notes = Some(notes);
            lower.begin_bounds(&Binder::new(), false);
            let mut out = Vec::new();
            if is_sized {
                lower.sized((ty, &own), Span::DUMMY, &mut out);
            }
            lower.bounds((ty, &own), bounds, &mut out)?;
            lower.leave_binder();
            let mut notes = lower.notes;
            // The bounds of its parameters are errors of their own.
            let demands = notes.as_mut().map(|n| core::mem::take(&mut n.demands));
            s.declared_preds(&scope, &mut notes, 1)?;
            let notes = *notes.ok_or_else(no_item)?;
            Ok(Rc::new(TraitLifetimes {
                params: notes.params,
                demands: demands.unwrap_or_default(),
                errors: notes.errors,
            }))
        };
        self.query(|s| &mut s.defs.lifetimes.assocs, (tid, name), cycle, make)
    }

    /// The type that the trait gives its associated type `name` if an impl does not, in the
    /// parameters of the trait and those of the type.
    pub(super) fn assoc_default(&mut self, tid: TraitId, name: Symbol) -> Res<Option<LtTy>> {
        let decl = Rc::clone(&self.traits[tid.0 as usize].decl);
        let text = String::from(self.tys.name(name));
        let item = decl.items.iter().find_map(|item| match item {
            TraitItem::Type {
                name: n,
                generics,
                default,
                ..
            } if *n == text => Some((generics, default.as_ref()?)),
            _ => None,
        });
        let Some((generics, default)) = item else {
            return Ok(None);
        };
        let scope = Rc::clone(&self.trait_info(tid)?.scope);
        let decls = BoundDecls {
            mod_id: scope.mod_id,
            generics: generics.clone(),
            where_clause: WhereClause::default(),
        };
        let scope = self.extend_scope(&scope, decls, true)?;
        let mut notes = self.trait_notes(&decl);
        notes.declare(&generics.lifetimes, &mut self.tys);
        let mut lower = Lower::new(self, &scope);
        lower.notes = Some(notes);
        lower.with_lifetimes(default).map(Some)
    }

    /// The lifetimes that every type with an impl of the trait outlives, in the parameters of
    /// the trait. The headers of the trait and of its supertraits tell them without their types.
    pub(super) fn trait_outlives(&mut self, tid: TraitId) -> Res<Rc<[Lt]>> {
        let info = &self.traits[tid.0 as usize];
        let (decl, mod_id) = (Rc::clone(&info.decl), info.mod_id);
        let cycle = |s: &Self| s.super_cycle(tid);
        let make = |s: &mut Self| {
            let own = &decl.generics.lifetimes;
            let declared = |l: &Lifetime| match &l.name {
                LifetimeName::Static => Some(Lt::Static),
                LifetimeName::Anonymous => None,
                LifetimeName::Named(_) => {
                    let i = own.iter().position(|p| p.lifetime.name == l.name)?;
                    Some(Lt::Param(i as u32))
                }
            };
            let scope = Rc::new(Scope {
                mod_id,
                ..Scope::default()
            });
            let mut out = Vec::new();
            for (_, bound) in decl.self_bounds() {
                match bound {
                    Bound::Outlives(l) => out.extend(declared(l)),
                    Bound::Trait(b) => {
                        let id = Lower::new(s, &scope).trait_id(&b.path, b.span)?;
                        let given = b.args.lifetimes();
                        let inherited = s.trait_outlives(id)?;
                        out.extend(inherited.iter().filter_map(|l| match l {
                            Lt::Param(i) => declared(given.get(*i as usize)?),
                            other => Some(*other),
                        }));
                    }
                    Bound::Fn(_) | Bound::Relaxed(_) | Bound::Captures(..) => {}
                }
            }
            Ok(out.into())
        };
        self.query(|s| &mut s.defs.lifetimes.outlived, tid, cycle, make)
    }
}

/// The errors in the lifetimes that declarations write.
impl Sema {
    pub(super) fn lifetime_errors(&mut self, of: fn(&Self, usize) -> bool) -> Vec<RustError> {
        let mut errors = Vec::new();
        // One that is not about a lifetime is an error of the declaration as well.
        let mut add = |found: Res<&[RustError]>| match found {
            Ok(list) => errors.extend_from_slice(list),
            Err(e) => errors.push(e),
        };
        let plain = self.plain_types.keys().map(|&id| AdtId::Plain(id));
        let generic = (0..self.generic_types.len() as u32).map(GenericTypeId);
        let types: Vec<AdtId> = plain.chain(generic.map(AdtId::Generic)).collect();
        for id in types {
            let Ok(decl) = self.adt_decl(id) else {
                continue;
            };
            if !of(self, decl.mod_id) {
                continue;
            }
            match (&decl.kind, id) {
                (GenericTypeKind::Alias { .. }, AdtId::Generic(gid)) => {
                    let id = self.def_id(Def::Alias(gid));
                    add(self
                        .def_lifetimes(id)
                        .as_deref()
                        .map(|l| &l.errors[..])
                        .map_err(Clone::clone));
                }
                _ => add(self
                    .adt_lifetimes(id)
                    .as_deref()
                    .map(|l| &l.errors[..])
                    .map_err(Clone::clone)),
            }
        }
        let mut impls = Vec::new();
        for (i, t) in self.trait_impls.iter().enumerate() {
            impls.push((ImplId::Trait(i), t.mod_id));
        }
        for (i, t) in self.generic_impls.iter().enumerate() {
            impls.push((ImplId::Inherent(i), t.mod_id));
        }
        for (id, mod_id) in impls {
            if !of(self, mod_id) {
                continue;
            }
            add(self
                .impl_lifetimes(id)
                .as_deref()
                .map(|l| &l.errors[..])
                .map_err(Clone::clone));
            let ImplId::Trait(i) = id else {
                continue;
            };
            let block = Rc::clone(&self.trait_impls[i].block);
            for (k, item) in block.items.iter().enumerate() {
                if let ItemKind::TypeAlias(_) = item.kind {
                    let id = self.def_id(Def::ImplItem(i, k as u32));
                    add(self
                        .def_lifetimes(id)
                        .as_deref()
                        .map(|l| &l.errors[..])
                        .map_err(Clone::clone));
                }
            }
        }
        for i in 0..self.traits.len() {
            if of(self, self.traits[i].mod_id) {
                let found = self.trait_lifetime_errors(TraitId(i as u32));
                add(found.as_deref().map_err(Clone::clone));
            }
        }
        for (def, mod_id) in self.all_items() {
            let id = self.def_id(def);
            if of(self, mod_id) && self.def_info(id).is_ok() {
                add(self
                    .def_lifetimes(id)
                    .as_deref()
                    .map(|l| &l.errors[..])
                    .map_err(Clone::clone));
            }
        }
        errors
    }

    /// Whether a lifetime in the declaration of `def`, or of the impl or trait that it is in, is
    /// an error.
    pub(super) fn has_lifetime_errors(&mut self, def: DefId) -> Res<bool> {
        let is_clear = match self.def(def) {
            Def::Inherent(i, _) => self.impl_lifetimes(ImplId::Inherent(i))?.errors.is_empty(),
            Def::ImplItem(i, _) => self.impl_lifetimes(ImplId::Trait(i))?.errors.is_empty(),
            Def::Trait(tid, _) => self.trait_lifetimes(tid)?.errors.is_empty(),
            _ => true,
        };
        Ok(!is_clear || !self.def_lifetimes(def)?.errors.is_empty())
    }

    fn trait_lifetime_errors(&mut self, tid: TraitId) -> Res<Vec<RustError>> {
        let mut errors = self.trait_lifetimes(tid)?.errors.clone();
        let decl = Rc::clone(&self.traits[tid.0 as usize].decl);
        let scope = Rc::clone(&self.trait_info(tid)?.scope);
        let mut notes = Some(self.trait_notes(&decl));
        self.declared_preds(&scope, &mut notes, 0)?;
        errors.append(&mut notes.ok_or_else(no_item)?.errors);
        for item in &decl.items {
            if let TraitItem::Type { name, .. } = item {
                let name = self.tys.symbol(name);
                errors.extend_from_slice(&self.assoc_lifetimes(tid, name)?.errors);
            }
        }
        Ok(errors)
    }
}

/// Whether the parser has made the declaration from one of an async function.
fn is_async(decl: &FnDecl) -> bool {
    let Some(TypeExprKind::Impl(bounds)) = decl.ret.as_ref().map(|te| &te.kind) else {
        return false;
    };
    let future = names::library(&["future", "Future"]);
    matches!(&bounds[..], [Bound::Trait(b)] if b.path == future)
}
