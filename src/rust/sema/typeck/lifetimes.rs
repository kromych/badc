//! The lifetimes that declarations write or leave out (Reference, `lifetime-elision`).
//!
//! [`Lower`] makes the types of the checker, which have no lifetimes. With [`Notes`] it also
//! notes a lifetime for each position of the types that it makes.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::TraitId;
use super::super::generics::GenericTypeId;
use super::defs::{BoundDecls, Def, DefId, Res, Scope};
use super::lower::{Declared, Defaulted, Generic, Given, Lower};
use super::positions::nested;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::{Edition, Span};

/// A lifetime in the declaration of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Lt {
    Static,
    /// The parameter with this index among those of the item and of what encloses it.
    Param(u32),
    /// The lifetime `index` of a binder. `depth` other binders are between it and the place.
    Bound {
        depth: u32,
        index: u32,
    },
    /// One that a body leaves to the check of its borrows.
    Open,
    /// One that does not exist, which is reported.
    Error,
}

impl Lt {
    /// The same lifetime inside of `binders` more binders.
    pub fn under(self, binders: u32) -> Self {
        match self {
            Lt::Bound { depth, index } => Lt::Bound {
                depth: depth + binders,
                index,
            },
            other => other,
        }
    }
}

/// A type with its lifetimes, one for each position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LtTy {
    pub ty: Ty,
    pub lts: Rc<[Lt]>,
}

/// A bound with the lifetimes of its types. They are in a binder that all bounds have.
#[derive(Debug, Clone)]
pub(crate) struct LtPred {
    pub pred: Pred,
    pub lts: Rc<[Lt]>,
    /// The place of the bound in the source.
    pub span: Span,
}

#[derive(Debug, Clone)]
pub(crate) enum Longer {
    Lifetime(Lt),
    /// All lifetimes in the type.
    Type(LtTy),
}

/// `T: 'a` or `'b: 'a`
#[derive(Debug, Clone)]
pub(crate) struct Outlives {
    pub longer: Longer,
    pub shorter: Lt,
    /// The place of the bound in the source.
    pub span: Span,
}

/// What a declaration demands of its parameters.
#[derive(Debug, Clone, Default)]
pub(crate) struct Demands {
    pub preds: Vec<LtPred>,
    pub outlives: Vec<Outlives>,
    /// How many of `preds` and of `outlives` are of what is around the declaration.
    outer: (usize, usize),
}

impl Demands {
    /// Adds a bound, unless it has a lifetime that is an error: that says nothing.
    fn add(&mut self, bound: Outlives) {
        let longer = match &bound.longer {
            Longer::Lifetime(l) => core::slice::from_ref(l),
            Longer::Type(t) => &t.lts[..],
        };
        if bound.shorter != Lt::Error && !longer.contains(&Lt::Error) {
            self.outlives.push(bound);
        }
    }

    /// All until now are of what is around the declaration.
    pub fn end_outer(&mut self) {
        self.outer = (self.preds.len(), self.outlives.len());
    }

    /// Leaves out what the declaration itself states of the type `ty`.
    pub fn without(mut self, ty: Ty, tys: &TyTable) -> Self {
        let (preds, outlives) = self.outer;
        let mut i = 0;
        self.preds.retain(|p| {
            i += 1;
            i <= preds || p.pred.self_ty(tys) != ty
        });
        i = 0;
        self.outlives.retain(|o| {
            i += 1;
            i <= outlives || !matches!(&o.longer, Longer::Type(t) if t.ty == ty)
        });
        self
    }

    /// Those of what is around the declaration.
    pub fn around(&self) -> Self {
        let (preds, outlives) = self.outer;
        Self {
            preds: self.preds[..preds].to_vec(),
            outlives: self.outlives[..outlives].to_vec(),
            outer: self.outer,
        }
    }

    /// Those that the declaration itself states.
    pub fn own(&self) -> (&[LtPred], &[Outlives]) {
        (&self.preds[self.outer.0..], &self.outlives[self.outer.1..])
    }

    pub fn is_empty(&self) -> bool {
        self.preds.is_empty() && self.outlives.is_empty()
    }

    /// Whether one of the bounds names the lifetime.
    pub fn names(&self, lt: Lt) -> bool {
        let is_in = |o: &Outlives| {
            o.shorter == lt
                || match &o.longer {
                    Longer::Lifetime(l) => *l == lt,
                    Longer::Type(t) => t.lts.contains(&lt),
                }
        };
        self.preds.iter().any(|p| p.lts.contains(&lt)) || self.outlives.iter().any(is_in)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct LtParam {
    /// None for a lifetime that the source leaves out.
    pub name: Option<Symbol>,
    pub may_dangle: bool,
}

/// What an `impl Trait` type in the result of a function says of itself.
#[derive(Debug, Clone, Default)]
pub(crate) struct OpaqueLifetimes {
    pub demands: Demands,
    /// The lifetimes that the type can depend on, unless these are all.
    pub captures: Option<Rc<[Lt]>>,
}

/// A lifetime while types are lowered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Found {
    Static,
    Param(u32),
    /// Of the binder with this number, counted from the outermost one.
    Bound {
        binder: u32,
        index: u32,
    },
    Open,
    Error,
}

/// How the source leaves out a lifetime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Omitted {
    /// `&T`
    Reference,
    /// `'_`
    Placeholder,
    /// `Name` for a type with lifetime parameters
    Hidden,
}

/// What stands for lifetimes that the source leaves out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Elided {
    /// Each is another parameter, of the binder with this number or of the item.
    Fresh(Option<u32>),
    Static,
    Open,
    /// The only lifetime of the parameters of a function, or that of its receiver.
    OfInput(Input),
    /// There is none.
    Never(Never),
}

impl Elided {
    /// Whether the place is in a body, where the check of borrows finds the lifetimes.
    fn is_open(self) -> bool {
        self == Elided::Open
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Input(Found);

/// Where nothing can stand for a lifetime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Never {
    Item,
    /// The result of a function whose parameters have no lifetime or several. All that are
    /// missing are one error.
    Output,
    Bound,
    /// The associated type of an impl.
    AssocType,
    /// A bound of the type of a parameter that is `impl Trait`.
    ImplTrait,
}

/// The bound of an object type that does not write one (`lifetime-elision.trait-object`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ObjectBound {
    /// The type around it has this one.
    Is(Found),
    /// The type around it has several.
    Unclear,
    /// The trait tells it.
    OfTrait,
}

/// The bound of an object type that is an argument for a parameter with these `bounds`. `given`
/// has the argument for a lifetime that they name.
fn object_bound<'b>(
    bounds: impl Iterator<Item = &'b Bound>,
    given: impl Fn(&LifetimeName) -> Option<Found>,
) -> ObjectBound {
    let mut found: Vec<Found> = Vec::new();
    for b in bounds {
        let Bound::Outlives(l) = b else {
            continue;
        };
        let bound = match &l.name {
            LifetimeName::Static => Some(Found::Static),
            name => given(name),
        };
        found.extend(bound.filter(|b| !found.contains(b)));
    }
    match found[..] {
        [] => ObjectBound::OfTrait,
        [one] => ObjectBound::Is(one),
        _ => ObjectBound::Unclear,
    }
}

/// The rules that hold in a part of a declaration.
#[derive(Debug, Clone, Copy)]
struct Rules {
    elided: Elided,
    /// Whether a path can leave out all of its lifetimes.
    can_hide: bool,
    object: ObjectBound,
}

/// What a lowering notes of lifetimes.
pub(crate) struct Notes {
    /// The lifetimes of the types that have been lowered, and not used by a type around them.
    list: Vec<Lt>,
    pub params: Vec<LtParam>,
    /// The number of the parameters of what encloses the item.
    pub parent: usize,
    /// For the signature of a function, which of the declared parameters belong to the function
    /// itself, and not to each call of it.
    pub early: Option<Vec<bool>>,
    is_async: bool,
    /// The names of the lifetimes of the binders around the place, the outermost first.
    binders: Vec<Vec<Option<Symbol>>>,
    /// Whether a body writes the types, for which the check of borrows finds lifetimes.
    is_body: bool,
    rules: Rules,
    /// The lifetimes in the types of the parameters of the innermost function signature.
    used: Vec<Found>,
    /// Those in the type of `self` if it is not a reference to `Self`.
    of_receiver: Vec<Found>,
    /// Whether the parameters of the signature have a lifetime.
    has_input: bool,
    /// The lifetimes that the source has in the bounds of the `impl Trait` types around the place.
    in_bounds: Vec<Found>,
    /// In the result of a function signature, the first missing lifetime and their number.
    missing: Option<(Span, u32)>,
    pub demands: Demands,
    pub opaques: Vec<OpaqueLifetimes>,
    /// The number of the binders around the innermost `impl Trait` type that is being lowered.
    opaque_from: Option<u32>,
    pub errors: Vec<RustError>,
    /// Those of `Self`, and of the trait that an impl is for.
    pub self_lts: Rc<[Lt]>,
    pub trait_lts: Rc<[Lt]>,
}

/// The lifetime that the type of `self` gives to the result of a method.
#[derive(Debug, Clone, Copy)]
pub(super) enum Receiver {
    /// No reference leads to `Self`.
    None,
    Of(Found),
    /// Several references with different lifetimes do.
    Unclear,
}

impl Receiver {
    /// That for the lifetimes of the references that lead to `Self`.
    pub fn of(lts: &[Lt]) -> Self {
        match lts {
            [] => Receiver::None,
            [first, rest @ ..] if rest.iter().all(|l| l == first) => Receiver::Of(match first {
                Lt::Static => Found::Static,
                Lt::Param(i) => Found::Param(*i),
                _ => Found::Error,
            }),
            _ => Receiver::Unclear,
        }
    }
}

/// The lifetimes in the types of the parameters of a function.
pub(super) struct Used(Vec<Found>);

/// What an inner function signature hides of the one around it.
pub(super) struct Outer {
    rules: Rules,
    used: Vec<Found>,
    missing: Option<(Span, u32)>,
}

impl Notes {
    pub(super) fn new(elided: Elided) -> Self {
        let rules = Rules {
            elided,
            can_hide: true,
            object: ObjectBound::OfTrait,
        };
        Self {
            list: Vec::new(),
            params: Vec::new(),
            parent: 0,
            early: None,
            is_async: false,
            binders: Vec::new(),
            is_body: elided.is_open(),
            rules,
            used: Vec::new(),
            of_receiver: Vec::new(),
            has_input: false,
            in_bounds: Vec::new(),
            missing: None,
            demands: Demands::default(),
            opaques: Vec::new(),
            opaque_from: None,
            errors: Vec::new(),
            self_lts: Rc::new([]),
            trait_lts: Rc::new([]),
        }
    }

    /// Those of code in `scope` that belongs to no item, so that nothing tells the lifetimes of
    /// `Self` and of the trait.
    pub(super) fn without_declaration(sema: &mut super::super::Sema, scope: &Scope) -> Res<Self> {
        let mut notes = Self::new(Elided::Open);
        let open = |count| core::iter::repeat_n(Lt::Open, count).collect();
        if let Some(ty) = scope.self_ty {
            notes.self_lts = open(sema.places(ty)?.positions.len());
        }
        if let Some(of) = &scope.self_trait {
            notes.trait_lts = open(sema.places_of(of)?.positions.len());
        }
        Ok(notes)
    }

    fn error(&mut self, span: Span, message: String) -> Found {
        self.errors.push(RustError::new(Phase::Sema, span, message));
        Found::Error
    }

    /// `found` at the current place.
    fn here(&self, found: Found) -> Lt {
        match found {
            Found::Static => Lt::Static,
            Found::Param(i) => Lt::Param(i),
            Found::Bound { binder, index } => Lt::Bound {
                depth: self.binders.len() as u32 - 1 - binder,
                index,
            },
            Found::Open => Lt::Open,
            Found::Error => Lt::Error,
        }
    }

    /// What `lt` is at the current place, the reverse of [`Self::here`].
    fn found(&self, lt: Lt) -> Found {
        match lt {
            Lt::Static => Found::Static,
            Lt::Param(i) => Found::Param(i),
            Lt::Bound { depth, index } => Found::Bound {
                binder: self.binders.len() as u32 - 1 - depth,
                index,
            },
            Lt::Open => Found::Open,
            Lt::Error => Found::Error,
        }
    }

    /// Notes `found` for the next position, which the source has at this place.
    fn note(&mut self, found: Found) {
        self.used.push(found);
        self.list.push(self.here(found));
    }

    /// `count` lifetimes that the source leaves out at `span`.
    fn omitted(&mut self, how: Omitted, count: usize, span: Span) -> Vec<Found> {
        let found = self.left_out(how, count, span);
        self.in_bounds.extend_from_slice(&found);
        found
    }

    fn left_out(&mut self, how: Omitted, count: usize, span: Span) -> Vec<Found> {
        let all = |found| alloc::vec![found; count];
        if how == Omitted::Hidden && !self.rules.can_hide {
            return all(self.error(span, "implicit elided lifetime not allowed here".into()));
        }
        let never = match self.rules.elided {
            Elided::Never(why) => why,
            Elided::Static => return all(Found::Static),
            Elided::Open => return all(Found::Open),
            Elided::OfInput(input) => return all(input.0),
            Elided::Fresh(binder) => {
                return (0..count).map(|_| self.fresh(binder)).collect();
            }
        };
        // The place where the name of the lifetime has to be.
        let span = match (never, how) {
            (Never::ImplTrait, Omitted::Reference) => span.with(span.start() + 1, span.start() + 1),
            _ => span,
        };
        let message = match (never, how) {
            (Never::Output, _) => {
                let (_, missing) = self.missing.get_or_insert((span, 0));
                *missing += count as u32;
                return all(Found::Error);
            }
            (Never::ImplTrait, _) => "anonymous lifetimes in `impl Trait` are unstable",
            (Never::Bound, Omitted::Reference) => {
                "`&` without an explicit lifetime name cannot be used here"
            }
            (Never::Bound | Never::AssocType, Omitted::Placeholder) => "`'_` cannot be used here",
            (Never::AssocType, Omitted::Reference) => "missing lifetime in associated type",
            (Never::Item, _) | (_, Omitted::Hidden) => missing_specifiers(count),
        };
        all(self.error(span, message.into()))
    }

    /// Another parameter of the binder with this number or of the item.
    fn fresh(&mut self, binder: Option<u32>) -> Found {
        match binder {
            Some(binder) => {
                let names = &mut self.binders[binder as usize];
                names.push(None);
                let index = names.len() as u32 - 1;
                Found::Bound { binder, index }
            }
            None => {
                self.params.push(LtParam {
                    name: None,
                    may_dangle: false,
                });
                Found::Param(self.params.len() as u32 - 1)
            }
        }
    }

    /// Another parameter of the item that nothing can name.
    pub(super) fn unnamed(&mut self) -> u32 {
        self.fresh(None);
        self.params.len() as u32 - 1
    }

    /// The lifetime that the source writes outside of a type.
    pub(super) fn read(&mut self, l: &Lifetime, tys: &mut TyTable) -> Lt {
        let found = self.written(l, tys);
        self.here(found)
    }

    /// The lifetime that the source writes.
    fn written(&mut self, l: &Lifetime, tys: &mut TyTable) -> Found {
        let name = match &l.name {
            LifetimeName::Static => return Found::Static,
            LifetimeName::Anonymous => return self.omitted(Omitted::Placeholder, 1, l.span)[0],
            LifetimeName::Named(name) => tys.symbol(name),
        };
        let found = self.find(name).unwrap_or_else(|| {
            let name = tys.name(name);
            self.error(l.span, format!("use of undeclared lifetime name `'{name}`"))
        });
        if let Found::Bound { binder, .. } = found
            && self.opaque_from.is_some_and(|first| binder < first)
        {
            let message = "`impl Trait` cannot capture higher-ranked lifetime from outer \
                           `impl Trait`";
            return self.error(l.span, message.into());
        }
        self.in_bounds.push(found);
        found
    }

    fn find(&self, name: Symbol) -> Option<Found> {
        for (binder, names) in self.binders.iter().enumerate().rev() {
            if let Some(index) = names.iter().position(|n| *n == Some(name)) {
                let (binder, index) = (binder as u32, index as u32);
                return Some(Found::Bound { binder, index });
            }
        }
        let i = self.params.iter().rposition(|p| p.name == Some(name))?;
        Some(Found::Param(i as u32))
    }

    /// The name that `l` declares after those from `first` on, which `known` has. An invalid
    /// one is reported and gets no name.
    fn declared(
        &mut self,
        l: &Lifetime,
        siblings: &[Option<Symbol>],
        tys: &mut TyTable,
    ) -> Option<Symbol> {
        let (name, message) = match &l.name {
            LifetimeName::Static => (None, "invalid lifetime parameter name: `'static`".into()),
            LifetimeName::Anonymous => (None, "`'_` cannot be used here".into()),
            LifetimeName::Named(name) => {
                let symbol = tys.symbol(name);
                let message = if siblings.contains(&Some(symbol)) {
                    format!(
                        "the name `'{name}` is already used for a generic parameter in this \
                         item's generic parameters"
                    )
                } else if self.find(symbol).is_some() {
                    format!(
                        "lifetime name `'{name}` shadows a lifetime name that is already in scope"
                    )
                } else {
                    return Some(symbol);
                };
                (Some(symbol), message)
            }
        };
        self.error(l.span, message);
        name
    }

    /// Adds the lifetime parameters of an item.
    pub fn declare(&mut self, params: &[LifetimeParam], tys: &mut TyTable) {
        let mut names = Vec::with_capacity(params.len());
        for p in params {
            names.push(self.declared(&p.lifetime, &names, tys));
        }
        let params = params.iter().zip(names);
        self.params.extend(params.map(|(p, name)| LtParam {
            name,
            may_dangle: p.may_dangle,
        }));
    }

    /// Adds the lifetimes of `binder` to the innermost one.
    fn bind(&mut self, binder: &Binder, tys: &mut TyTable) {
        let mut names = Vec::with_capacity(binder.len());
        for l in binder.iter() {
            names.push(self.declared(l, &names, tys));
        }
        self.binders
            .last_mut()
            .expect("is in a binder")
            .extend(names);
    }

    /// Begins the parameters of a function signature, which has the innermost binder.
    pub(super) fn begin_params(&mut self) -> Outer {
        let rules = Rules {
            elided: Elided::Fresh((self.binders.len() as u32).checked_sub(1)),
            can_hide: true,
            ..self.rules
        };
        Outer {
            rules: core::mem::replace(&mut self.rules, rules),
            used: core::mem::take(&mut self.used),
            missing: self.missing.take(),
        }
    }

    /// The result is what has applied until now.
    pub(super) fn set_elided(&mut self, elided: Elided) -> Elided {
        core::mem::replace(&mut self.rules.elided, elided)
    }

    /// From now on, paths have to show that they have lifetimes.
    pub fn show_hidden(&mut self) {
        self.rules.can_hide = false;
    }

    /// The parameters are those of an async function. Its lifetimes have to be visible, and it
    /// can leave them out in the bounds of `impl Trait` parameters.
    pub fn is_async(&mut self) {
        self.is_async = true;
        self.show_hidden();
    }

    /// Ends the parameters of a function signature. The result is for its result.
    pub(super) fn end_params(&mut self) -> Used {
        Used(core::mem::take(&mut self.used))
    }

    /// Begins the result of a function signature. Elided lifetimes in it are that of the
    /// receiver, or else the only one in the parameters.
    pub(super) fn begin_output(&mut self, Used(mut used): Used, receiver: Receiver) {
        let binders = self.binders.len() as u32;
        self.used.clear();
        self.has_input = !used.is_empty();
        used.retain(|f| match f {
            Found::Bound { binder, .. } => *binder < binders,
            Found::Error => false,
            _ => true,
        });
        if used.is_empty() {
            used = core::mem::take(&mut self.of_receiver);
        }
        let only = match used[..] {
            [first, ref rest @ ..] => Some(first).filter(|f| rest.iter().all(|r| r == f)),
            [] => None,
        };
        let only = match receiver {
            Receiver::None => only,
            Receiver::Of(found) => Some(found),
            Receiver::Unclear => None,
        };
        self.rules.elided = match only {
            Some(found) => Elided::OfInput(Input(found)),
            None => Elided::Never(Never::Output),
        };
        self.rules.can_hide = true;
    }

    /// Ends the type of `self`. If it does not lead to `Self` through a reference, its lifetimes
    /// count only if the other parameters have none.
    // The Reference has no such exception, which follows rustc.
    pub(super) fn end_receiver(&mut self, receiver: Receiver) {
        if let Receiver::None = receiver {
            self.of_receiver = core::mem::take(&mut self.used);
        }
    }

    /// Ends a function signature.
    pub(super) fn end(&mut self, outer: Outer) {
        if let Some((span, count)) = self.missing.take() {
            let error = RustError::new(Phase::Sema, span, missing_specifiers(count as usize));
            let help = match self.has_input {
                false => {
                    "there is no parameter that the result could borrow from; a function can \
                     return a value of its own, such as a `String`"
                }
                true => {
                    "the signature does not say which of the parameters the result borrows from; \
                     a lifetime parameter `'a` at both, as in `&'a str`, does"
                }
            };
            self.errors.push(error.with_note(Span::DUMMY, help));
        }
        (self.rules, self.used, self.missing) = (outer.rules, outer.used, outer.missing);
    }
}

fn missing_specifiers(count: usize) -> &'static str {
    match count {
        1 => "missing lifetime specifier",
        _ => "missing lifetime specifiers",
    }
}

/// What belongs to the bounds of an `impl Trait` type.
#[derive(Default)]
pub(super) struct InOpaque {
    /// The lifetimes of the type.
    pub own: Vec<Lt>,
    /// The number of the type in the notes, which can begin inside of a signature.
    at: usize,
    /// The demands of the declaration around it.
    outer: Option<Demands>,
    /// What [`Notes::opaque_from`] was before.
    opaque_from: Option<u32>,
    /// The number of the lifetimes in bounds before it.
    mark: usize,
}

/// The bound that object types had outside of a type.
type Outside = Option<ObjectBound>;

/// `Lower` with and without notes. Without them, these functions do nothing.
impl Lower<'_> {
    /// The number of lifetimes that are noted.
    pub(super) fn mark(&self) -> usize {
        self.notes.as_ref().map_or(0, |n| n.list.len())
    }

    /// Calls `f` with the current mark. If nothing asks for notes, they are only taken for that:
    /// the lifetimes that a type binds are a part of it.
    pub(super) fn with_notes<T>(&mut self, f: impl FnOnce(&mut Self, usize) -> Res<T>) -> Res<T> {
        let is_noted = self.notes.is_some();
        if !is_noted {
            let mut notes = Notes::without_declaration(self.sema, &self.scope)?;
            // A bound with a function trait has a binder around it.
            notes.binders.push(Vec::new());
            self.notes = Some(Box::new(notes));
        }
        let result = f(self, self.mark());
        if !is_noted {
            self.notes = None;
        }
        result
    }

    /// Takes the lifetimes that were noted since `mark`.
    pub(super) fn noted(&mut self, mark: usize) -> Vec<Lt> {
        let notes = self.notes.as_mut();
        notes.map_or_else(Vec::new, |n| n.list.split_off(mark))
    }

    /// Those noted since `mark`, which stay.
    pub(super) fn noted_copy(&self, mark: usize) -> Vec<Lt> {
        let notes = self.notes.as_ref();
        notes.map_or_else(Vec::new, |n| n.list[mark..].to_vec())
    }

    pub(super) fn note(&mut self, lts: &[Lt]) {
        if let Some(n) = &mut self.notes {
            n.list.extend_from_slice(lts);
        }
    }

    /// Notes those of `Self`.
    pub(super) fn note_self(&mut self) {
        let self_ty = self.scope.self_ty.map(Arg::Ty);
        if let Some(n) = &mut self.notes {
            let binders = n.binders.len() as u32;
            let depths = match self_ty {
                Some(ty) if binders > 0 => self.sema.depths_of(ty),
                _ => alloc::vec![0; n.self_lts.len()],
            };
            n.list.extend(nested(&n.self_lts, &depths, binders));
            let of_self = n.self_lts.iter().filter_map(|l| match l {
                Lt::Param(i) => Some(Found::Param(*i)),
                _ => None,
            });
            n.in_bounds.extend(of_self);
        }
    }

    /// Notes those of the trait that is declared or that the impl is for.
    pub(super) fn note_trait_of_self(&mut self) {
        let own = self.scope.self_trait.as_ref().map(|t| Rc::clone(&t.args));
        if let Some(n) = &mut self.notes {
            let binders = n.binders.len() as u32;
            // First the lifetimes of the trait itself, then those in its arguments.
            let args = own.iter().flat_map(|args| args.iter().skip(1));
            let mut depths: Vec<u32> = match binders {
                0 => Vec::new(),
                _ => args.flat_map(|a| self.sema.depths_of(*a)).collect(),
            };
            let first = n.trait_lts.len().saturating_sub(depths.len());
            depths.splice(0..0, core::iter::repeat_n(0, first));
            n.list.extend(nested(&n.trait_lts, &depths, binders));
        }
    }

    /// Notes the lifetime of a reference and makes it the bound of an object type behind it.
    /// The result is for [`Self::restore`].
    pub(super) fn enter_reference(&mut self, l: Option<&Lifetime>, span: Span) -> Outside {
        let tys = &mut self.sema.tys;
        self.notes.as_mut().map(|n| {
            let found = match l {
                Some(l) => n.written(l, tys),
                None => n.omitted(Omitted::Reference, 1, span)[0],
            };
            n.note(found);
            core::mem::replace(&mut n.rules.object, ObjectBound::Is(found))
        })
    }

    /// Enters the argument for the parameter `p`, whose bounds tell that of an object type.
    pub(super) fn enter_argument(
        &mut self,
        p: &TypeGenericParam,
        declared: Declared<'_>,
        lifetimes: &[Found],
    ) -> Outside {
        let n = self.notes.as_mut()?;
        let clause = declared.clause.iter();
        let clause = clause.filter(|w| w.ty.as_ident() == Some(&p.name));
        let bounds = p.bounds.iter().chain(clause.flat_map(|w| &w.bounds));
        let own = declared.generics.lifetimes.iter().map(|p| &p.lifetime.name);
        let own = own.zip(lifetimes.iter().copied());
        let known: Vec<_> = own.chain(declared.outer.iter().copied()).collect();
        let given = |name: &LifetimeName| known.iter().find(|k| k.0 == name).map(|k| k.1);
        let object = object_bound(bounds, given);
        Some(core::mem::replace(&mut n.rules.object, object))
    }

    /// The lifetimes of the trait in `tr`, whose positions are the last ones that are noted.
    pub(super) fn lifetimes_of_trait(&mut self, tr: &TraitRef) -> Vec<Found> {
        let own = &self.sema.traits[tr.trait_id.0 as usize].decl.generics;
        let count = own.lifetimes.len();
        if count == 0 || self.notes.is_none() {
            return Vec::new();
        }
        // They come after those of `Self`.
        let rest = tr.args.iter().skip(1);
        let rest: usize = rest.map(|a| self.sema.depths_of(*a).len()).sum();
        let Some(n) = &self.notes else {
            return Vec::new();
        };
        let end = n.list.len() - rest;
        n.list[end - count..end]
            .iter()
            .map(|l| n.found(*l))
            .collect()
    }

    /// Enters the type before the trait `id` in a path, which has the arguments `given`. The
    /// bounds of `Self` are those of a parameter.
    pub(super) fn enter_self(&mut self, id: TraitId, given: &GenericArgs) -> Outside {
        let decl = Rc::clone(&self.sema.traits[id.0 as usize].decl);
        let n = self.notes.as_mut()?;
        let lifetime = |i: usize| match &given.lifetimes().get(i)?.name {
            LifetimeName::Static => Some(Found::Static),
            LifetimeName::Named(name) => n.find(self.sema.tys.find_symbol(name)?),
            LifetimeName::Anonymous => None,
        };
        let bounds = decl.self_bounds().map(|(_, bound)| bound);
        let params = &decl.generics.lifetimes;
        let object = object_bound(bounds, |name| {
            let i = params.iter().position(|p| p.lifetime.name == *name)?;
            lifetime(i)
        });
        Some(core::mem::replace(&mut n.rules.object, object))
    }

    /// Enters the bounds of an `impl Trait` type, in which no type is around that of an object.
    pub(super) fn enter_bounds(&mut self) -> Outside {
        let rules = &mut self.notes.as_mut()?.rules;
        Some(core::mem::replace(&mut rules.object, ObjectBound::OfTrait))
    }

    pub(super) fn restore(&mut self, outside: Outside) {
        if let (Some(n), Some(object)) = (&mut self.notes, outside) {
            n.rules.object = object;
        }
    }

    pub(super) fn enter_binder(&mut self, binder: &Binder) {
        if let Some(n) = &mut self.notes {
            n.binders.push(Vec::new());
            n.bind(binder, &mut self.sema.tys);
        }
    }

    pub(super) fn leave_binder(&mut self) {
        if let Some(n) = &mut self.notes {
            n.binders.pop();
        }
    }

    pub(super) fn has_notes(&self) -> bool {
        self.notes.is_some()
    }

    /// Whether the innermost binder has lifetimes.
    pub(super) fn names_bound(&self) -> bool {
        self.bound_count() > 0
    }

    /// The number of the lifetimes of the innermost binder.
    pub(super) fn bound_count(&self) -> usize {
        let innermost = self.notes.as_ref().and_then(|n| n.binders.last());
        innermost.map_or(0, Vec::len)
    }

    /// Reports the lifetimes of the innermost binder that are in `named` and not in `fixed`: the
    /// associated type `name` or the result of a function pointer has them, and nothing in front
    /// of it tells them.
    pub(super) fn not_determined(
        &mut self,
        (named, fixed): (&[u32], &[u32]),
        name: Option<&str>,
        span: Span,
    ) {
        for i in named.iter().filter(|i| !fixed.contains(i)) {
            let Some(n) = &mut self.notes else {
                return;
            };
            let lifetime = n.binders.last().and_then(|names| *names.get(*i as usize)?);
            let lifetime = match lifetime {
                Some(l) => alloc::format!("lifetime `'{}`", self.sema.tys.name(l)),
                None => "an anonymous lifetime".into(),
            };
            let message = match name {
                None => alloc::format!(
                    "return type references {lifetime}, which is not constrained by the fn input \
                     types"
                ),
                Some(name) => alloc::format!(
                    "binding for associated type `{name}` references {lifetime}, which does not \
                     appear in the trait input types"
                ),
            };
            n.error(span, message);
        }
    }

    /// Adds lifetimes to the innermost binder. The result is for [`Self::unbind`].
    pub(super) fn bind(&mut self, binder: &Binder) -> usize {
        let Some(n) = &mut self.notes else {
            return 0;
        };
        let known = n.binders.last().map_or(0, Vec::len);
        n.bind(binder, &mut self.sema.tys);
        known
    }

    pub(super) fn unbind(&mut self, known: usize) {
        let innermost = self.notes.as_mut().and_then(|n| n.binders.last_mut());
        innermost
            .into_iter()
            .for_each(|names| names.truncate(known));
    }

    /// The names in the innermost binder mean nothing from here on.
    pub(super) fn end_names(&mut self) {
        let innermost = self.notes.as_mut().and_then(|n| n.binders.last_mut());
        innermost.into_iter().for_each(|names| names.fill(None));
    }

    /// Moves the lifetimes of the binder of the bound `of` to the innermost one. The result are
    /// those of `of`, `lts` until now.
    pub(super) fn bind_those_of(&mut self, of: &TraitRef, lts: &[Lt]) -> Res<Vec<Lt>> {
        let shape = self.sema.places_of(of)?;
        let innermost = self.notes.as_mut().and_then(|n| n.binders.last_mut());
        let mut none = Vec::new();
        let names = innermost.unwrap_or(&mut none);
        let known = names.len();
        let own = shape.positions.iter().map(|p| p.depth);
        let bound = own.zip(lts).map(|(own, lt)| match *lt {
            Lt::Bound { depth, index } if depth == own => {
                let index = known as u32 + index;
                names.resize(names.len().max(index as usize + 1), None);
                Lt::Bound { depth, index }
            }
            lt => lt,
        });
        Ok(bound.collect())
    }

    /// The lifetimes `lts` of `of` outside of the binder of its bound. In a body, each use of the
    /// bound chooses those that it binds. In a declaration, nothing does.
    pub(super) fn outside_of_bound(
        &mut self,
        of: &TraitRef,
        lts: &[Lt],
        span: Span,
    ) -> Res<Vec<Lt>> {
        let Some(is_body) = self.notes.as_ref().map(|n| n.is_body) else {
            return Ok(Vec::new());
        };
        let shape = self.sema.places_of(of)?;
        let mut is_unknown = false;
        let own = shape.positions.iter().map(|p| p.depth);
        let outside = own.zip(lts).map(|(own, lt)| match *lt {
            Lt::Bound { depth, .. } if depth == own => {
                is_unknown = true;
                if is_body { Lt::Open } else { Lt::Error }
            }
            Lt::Bound { depth, index } if depth > own => Lt::Bound {
                depth: depth - 1,
                index,
            },
            lt => lt,
        });
        let outside = outside.collect();
        if let (Some(n), true, false) = (&mut self.notes, is_unknown, is_body) {
            let message = "cannot use the associated type of a trait with uninferred generic \
                           parameters";
            n.error(span, String::from(message));
        }
        Ok(outside)
    }

    /// Begins the parameters of a function signature.
    pub(super) fn begin_params(&mut self) -> Option<Outer> {
        self.notes.as_mut().map(|n| n.begin_params())
    }

    /// Begins the result of a function signature after its parameters.
    pub(super) fn begin_output(&mut self) {
        if let Some(n) = &mut self.notes {
            let used = n.end_params();
            n.begin_output(used, Receiver::None);
        }
    }

    pub(super) fn end_signature(&mut self, outer: Option<Outer>) {
        if let (Some(n), Some(outer)) = (&mut self.notes, outer) {
            n.end(outer);
        }
    }

    /// Notes the lifetime arguments of a type or a trait with the lifetime parameters `params`.
    pub(super) fn lifetime_args(
        &mut self,
        of: Generic<'_>,
        params: &[LifetimeParam],
        given: Given<'_>,
    ) -> Vec<Found> {
        let Some(n) = &mut self.notes else {
            return Vec::new();
        };
        let count = params.len();
        let found = match given.lifetimes {
            [] if count == 0 => return Vec::new(),
            [] if of.kind == "associated type" && !self.in_expr => {
                let message = format!("missing generics for {} `{}`", of.kind, of.name);
                alloc::vec![n.error(given.at, message); count]
            }
            [] => {
                let first = given.args.first();
                let at = first.map(|a| self.sema.sources.angle_before(a.span()));
                n.omitted(Omitted::Hidden, count, at.unwrap_or(given.at))
            }
            list => {
                let tys = &mut self.sema.tys;
                let mut found: Vec<Found> = list.iter().map(|l| n.written(l, tys)).collect();
                if list.len() != count {
                    let message = of.wrong_number("lifetime", "", count, list.len());
                    n.error(given.at, message);
                    found.clear();
                    found.resize(count, Found::Error);
                }
                found
            }
        };
        found.iter().for_each(|f| n.note(*f));
        found
    }

    /// The default `te` of the type parameter `p`, which has the index `i` in `declared`.
    pub(super) fn default(
        &mut self,
        (i, p, te): (usize, &TypeGenericParam, &TypeExpr),
        declared: Declared<'_>,
    ) -> Res<LtTy> {
        let key = (declared.item, i);
        if let Some(known) = self.sema.defs.defaults.get(&key) {
            return Ok(known.clone());
        }
        let default = self.of_param((&p.name, p.span), |s| {
            let scope = s.sema.scope_of_defaults(declared.item)?;
            let mut lower = Lower::new(s.sema, &scope);
            let mut notes = Notes::new(Elided::Never(Never::Bound));
            notes.declare(&declared.generics.lifetimes, &mut lower.sema.tys);
            lower.notes = Some(Box::new(notes));
            let ty = lower.ty(te)?;
            let lts = lower.notes.map_or_else(Vec::new, |n| n.list).into();
            Ok(LtTy { ty, lts })
        })?;
        if let Defaulted::Type(gid) = declared.item {
            let id = AdtId::Generic(gid);
            self.sema.tys.defaults.insert((id, i), Arg::Ty(default.ty));
        }
        self.sema.defs.defaults.insert(key, default.clone());
        Ok(default)
    }

    /// Notes the lifetimes of a default: `lifetimes`, and in the `types` those in `args`.
    pub(super) fn note_default(
        &mut self,
        default: &LtTy,
        (types, lifetimes, args): (&[Arg], &[Found], &[Vec<Lt>]),
    ) -> Res<()> {
        let Some(n) = &mut self.notes else {
            return Ok(());
        };
        let lifetimes: Vec<Lt> = lifetimes.iter().map(|f| n.here(*f)).collect();
        let shape = self.sema.places(default.ty)?;
        let depths = |i: u32| self.sema.depths_of(types[i as usize]);
        let filled = shape.fill(&default.lts, &lifetimes, args, depths, |lt| lt);
        n.list.extend(filled);
        Ok(())
    }

    /// Replaces the noted lifetimes of the arguments of an alias, which begin at `mark`, by those
    /// of the type that it stands for.
    pub(super) fn expand_alias(
        &mut self,
        gid: GenericTypeId,
        args: &[Arg],
        mark: usize,
    ) -> Res<()> {
        if self.notes.is_none() {
            return Ok(());
        }
        let list = self.noted(mark);
        let def = self.sema.def_id(Def::Alias(gid));
        let declared = self.sema.def_lifetimes(def)?;
        let (lifetimes, rest) = list.split_at(declared.params.len());
        let types = args;
        let args = self.sema.split_lifetimes(args, rest)?;
        let shape = self.sema.places(declared.output.ty)?;
        let depths = |i: u32| self.sema.depths_of(types[i as usize]);
        let filled = shape.fill(&declared.output.lts, lifetimes, &args, depths, |lt| lt);
        self.note(&filled);
        Ok(())
    }

    /// Enters an object type, whose lifetimes begin at the current mark.
    pub(super) fn enter_object(&mut self) -> (usize, Outside) {
        let mark = self.mark();
        self.enter_binder(&Binder::new());
        let object = ObjectBound::OfTrait;
        let outside = self.notes.as_mut();
        let outside = outside.map(|n| core::mem::replace(&mut n.rules.object, object));
        (mark, outside)
    }

    /// Notes the bound of the object type itself, for which its other lifetimes are noted.
    pub(super) fn leave_object(
        &mut self,
        (mark, outside): (usize, Outside),
        bounds: &[Bound],
        principal: &Principal,
        span: Span,
    ) -> Res<()> {
        self.leave_binder();
        self.restore(outside);
        let of_trait = match (principal, outside) {
            (Principal::Trait(tid, _), Some(_)) => self.sema.trait_outlives(*tid)?,
            _ => Rc::new([]),
        };
        let Some(n) = &mut self.notes else {
            return Ok(());
        };
        let mut written = bounds.iter().filter_map(|b| match b {
            Bound::Outlives(l) => Some(l),
            _ => None,
        });
        if let Some(l) = written.next() {
            let mut found = n.written(l, &mut self.sema.tys);
            if let Some(l) = written.next() {
                let message = "only a single explicit lifetime bound is permitted";
                found = n.error(l.span, message.into());
            }
            n.note(found);
            return Ok(());
        }
        let unclear = "cannot deduce the lifetime bound for this trait object type from context";
        let mut by_trait: Vec<Found> = Vec::new();
        for lt in of_trait.iter() {
            let lt = match lt {
                Lt::Param(i) => n.list[mark + *i as usize],
                other => *other,
            };
            let lt = match lt {
                // One of the object type itself names nothing outside of it.
                Lt::Bound { depth: 0, .. } => continue,
                Lt::Bound { depth, index } => n.found(Lt::Bound {
                    depth: depth - 1,
                    index,
                }),
                lt => n.found(lt),
            };
            if !by_trait.contains(&lt) {
                by_trait.push(lt);
            }
        }
        let is_fixed = |found| match (found, &n.early) {
            (Found::Bound { .. }, _) => false,
            (Found::Param(i), Some(early)) => early.get(i as usize) == Some(&true),
            _ => true,
        };
        let found = match (n.rules.object, &by_trait[..]) {
            // The Reference looks at the type around the object first. Programs rely on the other
            // order: what implements `Any` is `'static`, also behind a reference. It is that for
            // all lifetimes but those that each use of the type chooses.
            _ if by_trait.contains(&Found::Static) => Found::Static,
            (_, &[one]) if is_fixed(one) => one,
            (ObjectBound::Is(found), _) => found,
            (_, &[one]) => one,
            (ObjectBound::OfTrait, []) if n.rules.elided.is_open() => Found::Open,
            (ObjectBound::OfTrait, []) => Found::Static,
            _ => n.error(span, unclear.into()),
        };
        n.list.push(n.here(found));
        Ok(())
    }

    /// Begins the bounds of an `impl Trait` type in the result of a function. The result has the
    /// lifetimes of the type: it can depend on all parameters of the function.
    pub(super) fn begin_opaque(&mut self, def: DefId, bounds: &[Bound]) -> Res<InOpaque> {
        if self.notes.is_none() {
            return Ok(InOpaque::default());
        }
        let count = self.sema.count_of_lifetimes(def)?;
        let Some(n) = &mut self.notes else {
            return Ok(InOpaque::default());
        };
        let captures = bounds.iter().find_map(|b| match b {
            Bound::Captures(args, _) => Some(args.lifetimes()),
            _ => None,
        });
        let captures = captures.map(|list| {
            let tys = &mut self.sema.tys;
            let found = list.iter().map(|l| n.written(l, tys));
            let found: Vec<Found> = found.collect();
            found.into_iter().map(|f| n.here(f)).collect()
        });
        let at = n.opaques.len();
        n.opaques.push(OpaqueLifetimes {
            captures,
            ..OpaqueLifetimes::default()
        });
        let first = n.binders.len() as u32;
        let opaque_from = n.opaque_from.replace(first);
        n.binders.push(Vec::new());
        Ok(InOpaque {
            opaque_from,
            at,
            own: (0..count as u32).map(Lt::Param).collect(),
            outer: Some(core::mem::take(&mut n.demands)),
            mark: n.in_bounds.len(),
        })
    }

    /// Checks that `use<..>` in the bounds of an `impl Trait` type at `span` names parameters, each
    /// once, and all that are no lifetimes (Reference, `bound.use`).
    pub(super) fn captures(&mut self, bounds: &[Bound], span: Span) -> Res<()> {
        let lists = bounds.iter().filter_map(|b| match b {
            Bound::Captures(args, span) => Some((args, *span)),
            _ => None,
        });
        let lists: Vec<(&GenericArgs, Span)> = lists.collect();
        let (Some(&(args, _)), true) = (lists.first(), self.notes.is_some()) else {
            return Ok(());
        };
        if let Some(&(_, again)) = lists.get(1) {
            let message = "duplicate `use<...>` precise capturing syntax";
            return Err(RustError::new(Phase::Sema, again, message));
        }
        let twice = |what: &str, span| {
            let message = format!("cannot capture parameter `{what}` twice");
            Err(RustError::new(Phase::Sema, span, message))
        };
        let lifetimes = args.lifetimes();
        for (i, l) in lifetimes.iter().enumerate() {
            match &l.name {
                LifetimeName::Static => {
                    let message = "expected lifetime parameter in `use<...>` precise captures \
                                   list, found `'static`";
                    return Err(RustError::new(Phase::Sema, l.span, message));
                }
                LifetimeName::Named(name) if lifetimes[..i].iter().any(|o| o.name == l.name) => {
                    return twice(&format!("'{name}"), l.span);
                }
                _ => {}
            }
        }
        let mut named: Vec<Symbol> = Vec::new();
        for arg in args.iter() {
            let written = match arg {
                GenericArg::Type(t) => t.as_ident(),
                GenericArg::Const(e) => match &e.kind {
                    ExprKind::Path { segs, .. } if segs.len() == 1 => Some(segs[0].as_str()),
                    _ => None,
                },
            };
            let name = self.sema.tys.symbol(written.unwrap_or_default());
            if self.scope.generics.params.iter().all(|p| p.name != name) {
                return self.no_parameter(written, arg.span());
            }
            if named.contains(&name) {
                return twice(self.sema.tys.name(name), arg.span());
            }
            named.push(name);
        }
        let mut params = self.scope.generics.params.iter();
        if let Some(p) = params.find(|p| !named.contains(&p.name)) {
            let kind = match p.const_ty() {
                _ if self.sema.tys.name(p.name) == "Self" => "the `Self` type of the trait",
                Some(_) => "all const parameters in scope",
                None => "all type parameters in scope",
            };
            let message = format!("`impl Trait` must mention {kind} in `use<...>`");
            return Err(RustError::new(Phase::Sema, span, message));
        }
        self.captures_all_of_trait(lifetimes, span)
    }

    /// Checks that `use<..>` in a method of a trait names the lifetimes of the trait (Reference,
    /// `type.impl-trait.generic-capture.precise.constraint-in-trait`).
    fn captures_all_of_trait(&mut self, named: &[Lifetime], span: Span) -> Res<()> {
        let def = self.opaque_of.ok().map(|d| self.sema.def(d));
        let Some(Def::Trait(tid, _)) = def else {
            return Ok(());
        };
        let decl = Rc::clone(&self.sema.traits[tid.0 as usize].decl);
        let mut of_trait = decl.generics.lifetimes.iter();
        let is_named = |name: &LifetimeName| named.iter().any(|l| l.name == *name);
        if of_trait.all(|p| is_named(&p.lifetime.name)) {
            return Ok(());
        }
        let message = "`impl Trait` captures lifetime parameter, but it is not mentioned in \
                       `use<...>` precise captures list";
        Err(RustError::new(Phase::Sema, span, message))
    }

    /// The error for something in `use<..>` that is no parameter.
    fn no_parameter(&mut self, written: Option<&str>, span: Span) -> Res<()> {
        let message = match written {
            Some("Self") if self.scope.self_ty.is_some() => {
                "`Self` can't be captured in `use<...>` precise captures list, since it is an alias"
                    .into()
            }
            Some(name) => {
                format!("cannot find type or const parameter `{name}` in this scope")
            }
            None => "expected type or const parameter".into(),
        };
        Err(RustError::new(Phase::Sema, span, message))
    }

    /// Ends the bounds of the `impl Trait` type `index` at `span`. Before the edition of 2024, a
    /// free function or one of an inherent impl captures only the lifetimes in the bounds
    /// (Reference, `type.impl-trait.generic-capture.edition2024`).
    pub(super) fn end_opaque(&mut self, index: usize, inside: InOpaque, span: Span) {
        let InOpaque {
            own,
            at,
            outer,
            opaque_from,
            mark,
        } = inside;
        let def = self.opaque_of.ok().map(|d| self.sema.def(d));
        let (Some(n), Some(outer)) = (&mut self.notes, outer) else {
            return;
        };
        n.binders.pop();
        n.opaque_from = opaque_from;
        // The first one of an async function is its future, which captures everything.
        let is_future = n.is_async && index == 0;
        let is_plain = matches!(def, Some(Def::Free(_) | Def::Inherent(..))) && !is_future;
        let opaque = &mut n.opaques[at];
        if is_plain && span.edition() < Edition::E2024 && opaque.captures.is_none() {
            let named = own.iter().filter(|lt| match lt {
                Lt::Param(i) => n.in_bounds[mark..].contains(&Found::Param(*i)),
                _ => false,
            });
            opaque.captures = Some(named.copied().collect());
        }
        opaque.demands = core::mem::replace(&mut n.demands, outer);
        n.list.extend_from_slice(&own);
    }

    /// Adds the bound at `span`.
    pub(super) fn demand(&mut self, pred: Pred, lts: Vec<Lt>, span: Span, out: &mut Vec<Pred>) {
        if let Some(n) = &mut self.notes {
            n.demands.preds.push(LtPred {
                pred: pred.clone(),
                lts: lts.into(),
                span,
            });
        }
        out.push(pred);
    }

    /// Adds `ty: 'l`.
    pub(super) fn outlives(&mut self, (ty, lts): (Ty, &[Lt]), l: &Lifetime) {
        if let Some(n) = &mut self.notes {
            let shorter = n.written(l, &mut self.sema.tys);
            let shorter = n.here(shorter);
            let lts = lts.into();
            let longer = Longer::Type(LtTy { ty, lts });
            n.demands.add(Outlives {
                longer,
                shorter,
                span: l.span,
            });
        }
    }

    /// Enters the binder of a bound in a declaration, which can be of an `impl Trait` parameter.
    pub(super) fn begin_bounds(&mut self, binder: &Binder, is_implicit: bool) {
        if let Some(n) = &mut self.notes {
            n.rules = Rules {
                elided: match is_implicit {
                    true if n.is_async => Elided::Fresh(None),
                    true => Elided::Never(Never::ImplTrait),
                    false => Elided::Never(Never::Bound),
                },
                can_hide: !(is_implicit && n.is_async),
                object: ObjectBound::OfTrait,
            };
        }
        self.enter_binder(binder);
    }

    /// Adds what the declaration of lifetimes demands of them.
    pub(super) fn outlives_of_lifetimes(&mut self, decls: &BoundDecls) {
        let Some(n) = &mut self.notes else {
            return;
        };
        let outside = n.set_elided(Elided::Never(Never::Bound));
        let params = decls.generics.lifetimes.iter();
        let params = params.map(|p| (&p.lifetime, &p.bounds));
        let clause = decls.where_clause.lifetimes.iter();
        let clause = clause.map(|p| (&p.lifetime, &p.bounds));
        for (l, bounds) in params.chain(clause) {
            if bounds.is_empty() {
                continue;
            }
            let longer = n.written(l, &mut self.sema.tys);
            for l in bounds {
                let shorter = n.written(l, &mut self.sema.tys);
                let (longer, shorter) = (n.here(longer), n.here(shorter));
                n.demands.add(Outlives {
                    longer: Longer::Lifetime(longer),
                    shorter,
                    span: l.span,
                });
            }
        }
        n.set_elided(outside);
    }
}
