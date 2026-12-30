//! The types that the checker works with. A generic body is checked once, so they include type
//! parameters, projections of them, and the unnamed types of functions, closures, and opaque
//! types. Types are interned: equal types have equal ids.
//!
//! Lifetimes are no part of these types: inference and the choice of impls do not depend on
//! them. But `for<'a> fn(&'a u8)` and `fn(&'static u8)` are two types, and an instance of an item
//! for one is not that for the other. So a type has a form: which lifetimes the function
//! pointers and objects in it bind. Equality leaves that out, and [`Exact`] does not.

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::hash::{Hash, Hasher};

use crate::hash::{HashMap, HashSet};

use super::super::TraitId;
use super::super::constant::ExprId;
use super::super::generics::GenericTypeId;
use super::defs::DefId;
use crate::rust::ast::{Family, FnKind};
use crate::rust::call_kind::CallKind;
use crate::rust::types::{BoundAt, BoundLifetimes, FloatKind, IntKind, TypeId};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Ty {
    id: u32,
    /// 0 if nothing in the type binds a lifetime.
    form: u32,
}

impl Ty {
    /// One for each type and form.
    fn number(self) -> u64 {
        u64::from(self.id) << 32 | u64::from(self.form)
    }

    /// Whether the two types are equal and have the same form.
    pub fn is(self, other: Self) -> bool {
        (self.id, self.form) == (other.id, other.form)
    }
}

impl PartialEq for Ty {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Ty {}

impl Hash for Ty {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

impl PartialOrd for Ty {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Ty {
    fn cmp(&self, other: &Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}

/// Something with types that is equal to another one only if the types have the same forms.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Exact<T>(pub T);

pub(crate) trait Forms {
    /// Whether the types in both, which are equal, have the same forms.
    fn has_forms_of(&self, other: &Self) -> bool;
}

impl Forms for Ty {
    fn has_forms_of(&self, other: &Self) -> bool {
        self.form == other.form
    }
}

impl Forms for Args {
    fn has_forms_of(&self, other: &Self) -> bool {
        let is_same = |pair: (&Arg, &Arg)| match pair {
            (Arg::Ty(a), Arg::Ty(b)) => a.form == b.form,
            _ => true,
        };
        Rc::ptr_eq(self, other) || self.iter().zip(other.iter()).all(is_same)
    }
}

impl Forms for TraitRef {
    fn has_forms_of(&self, other: &Self) -> bool {
        self.args.has_forms_of(&other.args)
    }
}

impl Forms for Pred {
    fn has_forms_of(&self, other: &Self) -> bool {
        match (self, other) {
            (Pred::Trait(a), Pred::Trait(b)) => a.has_forms_of(b),
            (Pred::Proj(a, x), Pred::Proj(b, y)) => a.has_forms_of(b) && x.has_forms_of(y),
            (Pred::Fn(a), Pred::Fn(b)) => {
                let params = a.params.iter().zip(&*b.params);
                a.callee.has_forms_of(&b.callee)
                    && a.ret.has_forms_of(&b.ret)
                    && params.into_iter().all(|(x, y)| x.has_forms_of(y))
            }
            _ => true,
        }
    }
}

/// With something that has no types.
impl<T: Forms, U> Forms for (T, U) {
    fn has_forms_of(&self, other: &Self) -> bool {
        self.0.has_forms_of(&other.0)
    }
}

impl<T: Forms + PartialEq> PartialEq for Exact<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0 && self.0.has_forms_of(&other.0)
    }
}

impl<T: Forms + Eq> Eq for Exact<T> {}

impl<T: Forms + Hash> Hash for Exact<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
        // Few types have a form, and equality tells them apart.
    }
}

/// The lifetimes that the binder of a type binds. Equality of types leaves them out.
#[derive(Debug, Clone, Default)]
pub(crate) struct OwnLifetimes(pub BoundLifetimes);

impl PartialEq for OwnLifetimes {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for OwnLifetimes {}

impl Hash for OwnLifetimes {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

/// An interned name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Symbol(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum AdtId {
    /// A type without generic parameters.
    Plain(TypeId),
    Generic(GenericTypeId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Const {
    Value(i128),
    Param(u32, Symbol),
    Var(u32),
    /// An expression in a declaration, until something normalizes the type. The declaration can
    /// be needed to evaluate it.
    Expr(ExprId),
    /// An expression without a value.
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Arg {
    Ty(Ty),
    Const(Const),
}

pub(crate) type Args = Rc<[Arg]>;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct FnPtrTy {
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub call: CallKind,
    pub binds: OwnLifetimes,
}

/// The principal trait of a trait object.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Principal {
    /// With the arguments after `Self`.
    Trait(TraitId, Vec<Arg>),
    Fn(FnKind, Vec<Ty>, Ty),
    /// Only auto traits.
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct DynTy {
    pub principal: Principal,
    pub assocs: Vec<(Symbol, Ty)>,
    /// The auto traits, in the order of their ids.
    pub autos: Vec<TraitId>,
    pub binds: OwnLifetimes,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum TyKind {
    Never,
    Bool,
    Char,
    Int(IntKind),
    Float(FloatKind),
    Str,
    Slice(Ty),
    Array(Ty, Const),
    Ptr(bool, Ty),
    Ref(bool, Ty),
    Tuple(Rc<[Ty]>),
    FnPtr(Rc<FnPtrTy>),
    Adt(AdtId, Args),
    /// The parameter with this index among those of the item and what encloses it.
    Param(u32, Symbol),
    /// `<Args[0] as Trait<Args[1..]>>::Name`.
    Proj(TraitId, Symbol, Args),
    FnDef(DefId, Args),
    /// The closure or coroutine with this id, and the arguments of the function that contains it.
    Closure(u32, Args),
    Coroutine(u32, Args),
    /// The `impl Trait` type with this index in the signature of a function.
    Opaque(DefId, u32, Args),
    Dyn(Rc<DynTy>),
    Var(u32),
    Error,
}

impl TyKind {
    /// Whether the type binds lifetimes itself or has a part that does.
    fn has_form(&self) -> bool {
        let of_types = |ts: &[Ty]| ts.iter().any(|t| t.form != 0);
        let of_args = |list: &[Arg]| {
            let mut args = list.iter();
            args.any(|a| matches!(a, Arg::Ty(t) if t.form != 0))
        };
        match self {
            TyKind::Slice(t) | TyKind::Array(t, _) | TyKind::Ptr(_, t) | TyKind::Ref(_, t) => {
                t.form != 0
            }
            TyKind::Tuple(ts) => of_types(ts),
            TyKind::Adt(_, a)
            | TyKind::Proj(_, _, a)
            | TyKind::FnDef(_, a)
            | TyKind::Closure(_, a)
            | TyKind::Coroutine(_, a)
            | TyKind::Opaque(_, _, a) => of_args(a),
            TyKind::FnPtr(f) => {
                f.binds.0 != BoundLifetimes::None || of_types(&f.params) || f.ret.form != 0
            }
            TyKind::Dyn(d) => {
                d.binds.0 != BoundLifetimes::None
                    || d.assocs.iter().any(|(_, t)| t.form != 0)
                    || match &d.principal {
                        Principal::Trait(_, a) => of_args(a),
                        Principal::Fn(_, params, ret) => of_types(params) || ret.form != 0,
                        Principal::None => false,
                    }
            }
            TyKind::Never
            | TyKind::Bool
            | TyKind::Char
            | TyKind::Int(_)
            | TyKind::Float(_)
            | TyKind::Str
            | TyKind::Param(..)
            | TyKind::Var(_)
            | TyKind::Error => false,
        }
    }

    /// What the type itself binds.
    pub fn binds(&self) -> &BoundLifetimes {
        match self {
            TyKind::FnPtr(f) => &f.binds.0,
            TyKind::Dyn(d) => &d.binds.0,
            _ => &BoundLifetimes::None,
        }
    }
}

pub(crate) const HAS_VAR: u8 = 1;
pub(crate) const HAS_PARAM: u8 = 2;
/// Projections, and constants that are not evaluated yet.
pub(crate) const HAS_PROJ: u8 = 4;
/// Closures and coroutines, which only an instance makes concrete.
pub(crate) const HAS_LOCAL: u8 = 8;
pub(crate) const HAS_ERROR: u8 = 16;
pub(crate) const HAS_OPAQUE: u8 = 32;
/// Function pointers and objects, which can bind lifetimes.
pub(crate) const HAS_BINDER: u8 = 64;
/// Structs, enums, unions, and traits that are not public.
pub(crate) const HAS_HIDDEN: u8 = 128;

/// What a program declares without `pub`.
#[derive(Default)]
pub(crate) struct Hidden {
    pub adts: HashSet<AdtId>,
    pub traits: HashSet<TraitId>,
}

struct Entry {
    kind: TyKind,
    flags: u8,
    nesting: u32,
    /// The number of types that a name of it contains.
    size: u32,
}

/// The form of a type: those of its parts, and what it binds itself.
#[derive(PartialEq, Eq, Hash)]
struct Form {
    parts: Vec<u32>,
    own: BoundLifetimes,
}

pub(crate) struct TyTable {
    /// The types without forms.
    entries: Vec<Entry>,
    ids: HashMap<TyKind, u32>,
    /// The types with the forms 1, 2, and so on.
    formed: Vec<TyKind>,
    forms: HashMap<(u32, Form), u32>,
    names: Vec<Rc<str>>,
    name_ids: HashMap<Rc<str>, Symbol>,
    /// It is complete before the first type with something of it is made.
    pub hidden: Hidden,
    /// The defaults of the parameters of types, by their indices.
    pub defaults: HashMap<(AdtId, usize), Arg>,
    pub unit: Ty,
    pub never: Ty,
    pub bool: Ty,
    pub char: Ty,
    pub str: Ty,
    pub error: Ty,
}

/// Replaces parts of a type. `ty` sees every type before its parts.
/// The types that a fold has replaced so far. A type can have the same part many times.
pub(crate) struct Memo {
    /// The first ones, which most types do not go beyond.
    few: [(Ty, Ty); Memo::FEW],
    len: usize,
    rest: HashMap<Exact<Ty>, Ty>,
}

impl Default for Memo {
    fn default() -> Self {
        Self {
            few: [(Ty { id: 0, form: 0 }, Ty { id: 0, form: 0 }); Memo::FEW],
            len: 0,
            rest: HashMap::default(),
        }
    }
}

impl Memo {
    const FEW: usize = 12;

    fn get(&self, ty: Ty) -> Option<Ty> {
        let few = self.few[..self.len].iter().find(|(from, _)| from.is(ty));
        match few {
            Some((_, to)) => Some(*to),
            None if self.rest.is_empty() => None,
            None => self.rest.get(&Exact(ty)).copied(),
        }
    }

    pub fn insert(&mut self, from: Ty, to: Ty) {
        match self.few.get_mut(self.len) {
            Some(slot) => {
                *slot = (from, to);
                self.len += 1;
            }
            None => {
                self.rest.insert(Exact(from), to);
            }
        }
    }
}

pub(crate) trait Folder {
    fn ty(&mut self, table: &mut TyTable, ty: Ty) -> Option<Ty>;
    fn konst(&mut self, c: Const) -> Const {
        c
    }
    /// The flags of the types that the folder can change.
    fn flags(&self) -> u8;
    fn memo(&mut self) -> &mut Memo;
}

/// Replaces parameters by arguments.
pub(crate) struct Subst<'a> {
    pub args: &'a [Arg],
    pub memo: Memo,
}

impl Folder for Subst<'_> {
    fn ty(&mut self, table: &mut TyTable, ty: Ty) -> Option<Ty> {
        match *table.kind(ty) {
            TyKind::Param(i, _) => match self.args.get(i as usize) {
                Some(Arg::Ty(t)) => Some(*t),
                _ => Some(table.error),
            },
            _ => None,
        }
    }

    fn konst(&mut self, c: Const) -> Const {
        match c {
            Const::Param(i, _) => match self.args.get(i as usize) {
                Some(Arg::Const(c)) => *c,
                _ => c,
            },
            _ => c,
        }
    }

    fn flags(&self) -> u8 {
        HAS_PARAM
    }

    fn memo(&mut self) -> &mut Memo {
        &mut self.memo
    }
}

/// Replaces types by those without forms.
struct WithoutForms(Memo);

impl Folder for WithoutForms {
    fn ty(&mut self, _: &mut TyTable, ty: Ty) -> Option<Ty> {
        Some(Ty { form: 0, ..ty })
    }

    fn flags(&self) -> u8 {
        HAS_BINDER
    }

    fn memo(&mut self) -> &mut Memo {
        &mut self.0
    }
}

/// The part of the type `kind` with this number.
fn part(kind: &TyKind, number: u16) -> Option<Ty> {
    let (mut found, mut left) = (None, number);
    super::infer::parts(kind, &mut |t| {
        if left == 0 && found.is_none() {
            found = Some(t);
        }
        left = left.saturating_sub(1);
    });
    found
}

impl TyKind {
    fn without_binds(self) -> Self {
        match self {
            TyKind::FnPtr(f) => TyKind::FnPtr(Rc::new(FnPtrTy {
                binds: OwnLifetimes::default(),
                ..(*f).clone()
            })),
            TyKind::Dyn(d) => TyKind::Dyn(Rc::new(DynTy {
                binds: OwnLifetimes::default(),
                ..(*d).clone()
            })),
            other => other,
        }
    }
}

impl DynTy {
    /// The types in the type, in the order of its positions.
    pub fn parts(&self) -> Vec<Ty> {
        let mut parts = Vec::new();
        match &self.principal {
            Principal::Trait(_, args) => parts.extend(args.iter().filter_map(Arg::ty)),
            Principal::Fn(_, params, ret) => {
                parts.extend_from_slice(params);
                parts.push(*ret);
            }
            Principal::None => {}
        }
        parts.extend(self.assocs.iter().map(|(_, t)| *t));
        parts
    }
}

impl TyTable {
    /// Whether `ty` is `owner` or an associated type of it, or one of that, and so on.
    pub fn is_type_of(&self, mut ty: Ty, owner: Ty) -> bool {
        while ty != owner {
            match self.kind(ty) {
                TyKind::Proj(_, _, args) => match args[0].ty() {
                    Some(of) => ty = of,
                    None => return false,
                },
                _ => return false,
            }
        }
        true
    }

    pub fn new() -> Self {
        let none = Ty { id: 0, form: 0 };
        let mut t = Self {
            entries: Vec::new(),
            ids: HashMap::default(),
            formed: Vec::new(),
            forms: HashMap::default(),
            names: Vec::new(),
            name_ids: HashMap::default(),
            hidden: Hidden::default(),
            defaults: HashMap::default(),
            unit: none,
            never: none,
            bool: none,
            char: none,
            str: none,
            error: none,
        };
        t.unit = t.mk(TyKind::Tuple(Rc::new([])));
        t.never = t.mk(TyKind::Never);
        t.bool = t.mk(TyKind::Bool);
        t.char = t.mk(TyKind::Char);
        t.str = t.mk(TyKind::Str);
        t.error = t.mk(TyKind::Error);
        t
    }

    pub fn symbol(&mut self, name: &str) -> Symbol {
        if let Some(&s) = self.name_ids.get(name) {
            return s;
        }
        let s = Symbol(self.names.len() as u32);
        let name: Rc<str> = Rc::from(name);
        self.names.push(Rc::clone(&name));
        self.name_ids.insert(name, s);
        s
    }

    /// The symbol of a name that something has used.
    pub fn find_symbol(&self, name: &str) -> Option<Symbol> {
        self.name_ids.get(name).copied()
    }

    pub fn name(&self, s: Symbol) -> &str {
        &self.names[s.0 as usize]
    }

    pub fn kind(&self, ty: Ty) -> &TyKind {
        match ty.form {
            0 => &self.entries[ty.id as usize].kind,
            form => &self.formed[form as usize - 1],
        }
    }

    pub fn has(&self, ty: Ty, flags: u8) -> bool {
        self.entries[ty.id as usize].flags & flags != 0
    }

    pub fn arg_has(&self, arg: &Arg, flags: u8) -> bool {
        match arg {
            Arg::Ty(t) => self.has(*t, flags),
            Arg::Const(c) => const_flags(*c) & flags != 0,
        }
    }

    pub fn args_have(&self, args: &[Arg], flags: u8) -> bool {
        args.iter().any(|a| self.arg_has(a, flags))
    }

    pub fn mk(&mut self, kind: TyKind) -> Ty {
        let form = Self::form_of(&kind);
        let known = self.ids.get(&kind).copied();
        let Some(form) = form else {
            let id = known.unwrap_or_else(|| self.add(kind));
            return Ty { id, form: 0 };
        };
        let id = known.unwrap_or_else(|| {
            let plain = self.replaced(
                &kind,
                OwnLifetimes::default(),
                &mut WithoutForms(Memo::default()),
            );
            self.add(plain.unwrap_or_else(|| kind.clone()).without_binds())
        });
        let next = self.formed.len() as u32 + 1;
        let form = *self.forms.entry((id, form)).or_insert(next);
        if form == next {
            self.formed.push(kind);
        }
        Ty { id, form }
    }

    /// That of the type `kind`, if it has one.
    fn form_of(kind: &TyKind) -> Option<Form> {
        kind.has_form().then(|| {
            let mut parts = Vec::new();
            super::infer::parts(kind, &mut |t| parts.push(t.form));
            let own = kind.binds().clone();
            Form { parts, own }
        })
    }

    /// The number of the new type `kind`, which has no form.
    fn add(&mut self, kind: TyKind) -> u32 {
        let flags = self.flags_of(&kind);
        let (mut nesting, mut size) = (0, 1u32);
        super::infer::parts(&kind, &mut |t| {
            nesting = nesting.max(self.nesting(t) + 1);
            size = size.saturating_add(self.entries[t.id as usize].size);
        });
        let id = self.entries.len() as u32;
        self.entries.push(Entry {
            kind: kind.clone(),
            flags,
            nesting,
            size,
        });
        self.ids.insert(kind, id);
        id
    }

    fn flags_of(&self, kind: &TyKind) -> u8 {
        let of = |t: &Ty| self.entries[t.id as usize].flags;
        let all = |ts: &[Ty]| ts.iter().fold(0, |f, t| f | of(t));
        let args = |args: &[Arg]| {
            args.iter().fold(0, |f, a| {
                f | match a {
                    Arg::Ty(t) => of(t),
                    Arg::Const(c) => const_flags(*c),
                }
            })
        };
        let hidden = |is_hidden: bool| if is_hidden { HAS_HIDDEN } else { 0 };
        match kind {
            TyKind::Never
            | TyKind::Bool
            | TyKind::Char
            | TyKind::Int(_)
            | TyKind::Float(_)
            | TyKind::Str => 0,
            TyKind::Slice(t) | TyKind::Ptr(_, t) | TyKind::Ref(_, t) => of(t),
            TyKind::Array(t, c) => of(t) | const_flags(*c),
            TyKind::Tuple(ts) => all(ts),
            TyKind::FnPtr(f) => all(&f.params) | of(&f.ret) | HAS_BINDER,
            TyKind::Adt(id, a) => args(a) | hidden(self.hidden.adts.contains(id)),
            TyKind::FnDef(_, a) => args(a),
            TyKind::Param(..) => HAS_PARAM,
            TyKind::Proj(id, _, a) => args(a) | HAS_PROJ | hidden(self.hidden.traits.contains(id)),
            TyKind::Closure(_, a) | TyKind::Coroutine(_, a) => args(a) | HAS_LOCAL,
            TyKind::Opaque(_, _, a) => args(a) | HAS_OPAQUE,
            TyKind::Dyn(d) => {
                let principal = match &d.principal {
                    Principal::Trait(id, a) => args(a) | hidden(self.hidden.traits.contains(id)),
                    Principal::Fn(_, params, ret) => all(params) | of(ret),
                    Principal::None => 0,
                };
                let own = principal | HAS_BINDER;
                d.assocs.iter().fold(own, |f, (_, t)| f | of(t))
            }
            TyKind::Var(_) => HAS_VAR,
            TyKind::Error => HAS_ERROR,
        }
    }

    /// How deep types are nested in `ty`.
    pub fn nesting(&self, ty: Ty) -> u32 {
        self.entries[ty.id as usize].nesting
    }

    pub fn int(&mut self, k: IntKind) -> Ty {
        self.mk(TyKind::Int(k))
    }

    pub fn usize(&mut self) -> Ty {
        self.int(IntKind::Usize)
    }

    pub fn reference(&mut self, mutable: bool, t: Ty) -> Ty {
        self.mk(TyKind::Ref(mutable, t))
    }

    pub fn tuple(&mut self, ts: Vec<Ty>) -> Ty {
        self.mk(TyKind::Tuple(ts.into()))
    }

    pub fn adt(&mut self, id: AdtId, args: Vec<Arg>) -> Ty {
        self.mk(TyKind::Adt(id, args.into()))
    }

    /// `ty` with the parts that `f` replaces.
    pub fn fold(&mut self, ty: Ty, f: &mut dyn Folder) -> Ty {
        if !self.has(ty, f.flags()) {
            return ty;
        }
        if let Some(t) = f.memo().get(ty) {
            return t;
        }
        let out = match f.ty(self, ty) {
            Some(t) => t,
            None => self.fold_parts(ty, f),
        };
        f.memo().insert(ty, out);
        out
    }

    fn fold_list<L: FromIterator<Ty>>(&mut self, ts: &[Ty], f: &mut dyn Folder) -> L {
        ts.iter().map(|t| self.fold(*t, f)).collect()
    }

    pub fn fold_args<L: FromIterator<Arg>>(&mut self, args: &[Arg], f: &mut dyn Folder) -> L {
        args.iter()
            .map(|a| match a {
                Arg::Ty(t) => Arg::Ty(self.fold(*t, f)),
                Arg::Const(c) => Arg::Const(f.konst(*c)),
            })
            .collect()
    }

    /// `ty` with `f` applied to its parts.
    pub fn fold_parts(&mut self, ty: Ty, f: &mut dyn Folder) -> Ty {
        let kind = self.kind(ty).clone();
        let lost = OwnLifetimes(BoundLifetimes::Lost(ty.number()));
        match self.replaced(&kind, lost, f) {
            Some(kind) => self.mk(kind),
            None => ty,
        }
    }

    /// `kind` with `f` applied to its parts, if it can have any. It binds `lost` if nothing tells
    /// where the lifetimes are that it has bound.
    fn replaced(
        &mut self,
        kind: &TyKind,
        lost: OwnLifetimes,
        f: &mut dyn Folder,
    ) -> Option<TyKind> {
        Some(match kind.clone() {
            TyKind::Slice(t) => TyKind::Slice(self.fold(t, f)),
            TyKind::Array(t, c) => TyKind::Array(self.fold(t, f), f.konst(c)),
            TyKind::Ptr(m, t) => TyKind::Ptr(m, self.fold(t, f)),
            TyKind::Ref(m, t) => TyKind::Ref(m, self.fold(t, f)),
            TyKind::Tuple(ts) => TyKind::Tuple(self.fold_list(&ts, f)),
            TyKind::FnPtr(p) => {
                let mut new = FnPtrTy {
                    params: self.fold_list(&p.params, f),
                    ret: self.fold(p.ret, f),
                    call: p.call,
                    binds: OwnLifetimes::default(),
                };
                let (old, parts) = (p.params.iter().chain([&p.ret]), new.params.iter());
                let binds = self.kept(&p.binds, old, parts.chain([&new.ret]));
                new.binds = binds.unwrap_or(lost);
                TyKind::FnPtr(Rc::new(new))
            }
            TyKind::Adt(id, a) => TyKind::Adt(id, self.fold_args(&a, f)),
            TyKind::Proj(t, n, a) => TyKind::Proj(t, n, self.fold_args(&a, f)),
            TyKind::FnDef(d, a) => TyKind::FnDef(d, self.fold_args(&a, f)),
            TyKind::Opaque(d, i, a) => TyKind::Opaque(d, i, self.fold_args(&a, f)),
            TyKind::Closure(i, a) => TyKind::Closure(i, self.fold_args(&a, f)),
            TyKind::Coroutine(i, a) => TyKind::Coroutine(i, self.fold_args(&a, f)),
            TyKind::Dyn(d) => {
                let principal = match &d.principal {
                    Principal::Trait(t, a) => Principal::Trait(*t, self.fold_args(a, f)),
                    Principal::Fn(k, params, ret) => {
                        Principal::Fn(*k, self.fold_list(params, f), self.fold(*ret, f))
                    }
                    Principal::None => Principal::None,
                };
                let assocs = d.assocs.iter();
                let assocs = assocs.map(|(n, t)| (*n, self.fold(*t, f))).collect();
                let mut new = DynTy {
                    principal,
                    assocs,
                    autos: d.autos.clone(),
                    binds: OwnLifetimes::default(),
                };
                if d.binds.0 != BoundLifetimes::None {
                    let (old, parts) = (d.parts(), new.parts());
                    let binds = self.kept(&d.binds, old.iter(), parts.iter());
                    new.binds = binds.unwrap_or(lost);
                }
                TyKind::Dyn(Rc::new(new))
            }
            _ => return None,
        })
    }

    /// The lifetimes `binds` of a type whose parts were `old` and are `new` now, unless one of
    /// them was in a projection that has been replaced.
    pub fn kept<'t>(
        &self,
        binds: &OwnLifetimes,
        old: impl Iterator<Item = &'t Ty> + Clone,
        new: impl Iterator<Item = &'t Ty> + Clone,
    ) -> Option<OwnLifetimes> {
        let BoundLifetimes::At(list) = &binds.0 else {
            return Some(binds.clone());
        };
        let is_kept = |at: &BoundAt| {
            let mut parts = at.way.split_last().map_or(&[][..], |(_, parts)| parts);
            let Some((&first, rest)) = parts.split_first() else {
                return true;
            };
            parts = rest;
            let mut here = old
                .clone()
                .nth(first as usize)
                .zip(new.clone().nth(first as usize));
            let mut here = here.take().map(|(a, b)| (*a, *b));
            loop {
                let Some((a, b)) = here else {
                    return false;
                };
                let (a, b) = (self.kind(a), self.kind(b));
                if core::mem::discriminant(a) != core::mem::discriminant(b) {
                    return false;
                }
                let Some((&next, rest)) = parts.split_first() else {
                    return true;
                };
                parts = rest;
                here = part(a, next).zip(part(b, next));
            }
        };
        list.iter().all(is_kept).then(|| binds.clone())
    }

    pub fn subst(&mut self, ty: Ty, args: &[Arg]) -> Ty {
        let memo = Memo::default();
        self.fold(ty, &mut Subst { args, memo })
    }

    pub fn subst_args<L: FromIterator<Arg>>(&mut self, list: &[Arg], args: &[Arg]) -> L {
        let memo = Memo::default();
        self.fold_args(list, &mut Subst { args, memo })
    }
}

fn const_flags(c: Const) -> u8 {
    match c {
        Const::Value(_) => 0,
        Const::Param(..) => HAS_PARAM,
        Const::Var(_) => HAS_VAR,
        Const::Expr(_) => HAS_PROJ,
        Const::Error => HAS_ERROR,
    }
}

impl Arg {
    pub fn ty(&self) -> Option<Ty> {
        match self {
            Arg::Ty(t) => Some(*t),
            Arg::Const(_) => None,
        }
    }
}

/// A trait with its arguments, `Self` first.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct TraitRef {
    pub trait_id: TraitId,
    pub args: Args,
}

impl TraitRef {
    pub fn self_ty(&self) -> Ty {
        self.args[0].ty().expect("`Self` is a type")
    }
}

/// What a bound demands.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Pred {
    Trait(TraitRef),
    /// The projection, a [`TyKind::Proj`], is the type.
    Proj(Ty, Ty),
    Fn(Box<FnPred>),
}

/// `callee: Fn(params) -> ret`, or one of the other traits of the two families. Of an async one,
/// `ret` is the output of the futures. The bound is for all of the lifetimes `binds` in both.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct FnPred {
    pub family: Family,
    pub kind: FnKind,
    pub callee: Ty,
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub binds: OwnLifetimes,
}

impl FnPred {
    /// The bound with other types: `callee`, the parameters, and the result. What nothing tells
    /// the places of is not bound then.
    pub fn with(&self, table: &TyTable, callee: Ty, params: Vec<Ty>, ret: Ty) -> Pred {
        let (old, new) = (self.params.iter(), params.iter());
        let binds = table.kept(&self.binds, old.chain([&self.ret]), new.chain([&ret]));
        Pred::Fn(Box::new(Self {
            family: self.family,
            kind: self.kind,
            binds: binds.unwrap_or_default(),
            callee,
            params,
            ret,
        }))
    }
}

impl Pred {
    /// The type that the bound states for what something gives: an associated type, or the result
    /// of a call.
    pub fn stated(&self) -> Option<Ty> {
        match self {
            Pred::Trait(_) => None,
            Pred::Proj(_, ty) => Some(*ty),
            Pred::Fn(f) => Some(f.ret),
        }
    }

    pub fn self_ty(&self, table: &TyTable) -> Ty {
        match self {
            Pred::Trait(t) => t.self_ty(),
            Pred::Fn(f) => f.callee,
            Pred::Proj(p, _) => match table.kind(*p) {
                TyKind::Proj(_, _, args) => args[0].ty().unwrap_or(*p),
                _ => *p,
            },
        }
    }

    pub fn fold(&self, table: &mut TyTable, f: &mut dyn Folder) -> Pred {
        match self {
            Pred::Trait(t) => Pred::Trait(TraitRef {
                trait_id: t.trait_id,
                args: table.fold_args(&t.args, f),
            }),
            Pred::Proj(p, t) => Pred::Proj(table.fold(*p, f), table.fold(*t, f)),
            Pred::Fn(p) => {
                let callee = table.fold(p.callee, f);
                let params = table.fold_list(&p.params, f);
                let ret = table.fold(p.ret, f);
                p.with(table, callee, params, ret)
            }
        }
    }

    pub fn has(&self, table: &TyTable, flag: u8) -> bool {
        match self {
            Pred::Trait(t) => table.args_have(&t.args, flag),
            Pred::Proj(p, t) => table.has(*p, flag) || table.has(*t, flag),
            Pred::Fn(f) => {
                let mut types = f.params.iter().chain([&f.callee, &f.ret]);
                types.any(|t| table.has(*t, flag))
            }
        }
    }

    pub fn subst(&self, table: &mut TyTable, args: &[Arg]) -> Pred {
        let memo = Memo::default();
        self.fold(table, &mut Subst { args, memo })
    }
}

/// The types by which error messages and traces name `Ty`.
impl TyTable {
    pub fn show(&self, ty: Ty, names: &dyn Fn(Name) -> String) -> String {
        // Nobody reads the whole text of a type that is as large as that.
        let levels = match self.entries[ty.id as usize].size > 500 {
            true => 8,
            false => u32::MAX,
        };
        self.show_to(ty, names, levels)
    }

    /// `ty` with `_` for what is inside of more than `levels` other types.
    fn show_to(&self, ty: Ty, names: &dyn Fn(Name) -> String, levels: u32) -> String {
        let Some(levels) = levels.checked_sub(1) else {
            return String::from("_");
        };
        let list = |ts: &[Ty]| {
            let ts: Vec<String> = ts.iter().map(|t| self.show_to(*t, names, levels)).collect();
            ts.join(", ")
        };
        let mutable = |m: bool, other: &'static str| if m { "mut " } else { other };
        match self.kind(ty) {
            TyKind::Never => String::from("!"),
            TyKind::Bool => String::from("bool"),
            TyKind::Char => String::from("char"),
            TyKind::Int(k) => names(Name::Int(*k)),
            TyKind::Float(FloatKind::F32) => String::from("f32"),
            TyKind::Float(FloatKind::F64) => String::from("f64"),
            TyKind::Str => String::from("str"),
            TyKind::Slice(t) => alloc::format!("[{}]", self.show_to(*t, names, levels)),
            TyKind::Array(t, c) => {
                alloc::format!(
                    "[{}; {}]",
                    self.show_to(*t, names, levels),
                    self.show_const(*c)
                )
            }
            TyKind::Ptr(m, t) => {
                alloc::format!(
                    "*{}{}",
                    mutable(*m, "const "),
                    self.show_to(*t, names, levels)
                )
            }
            TyKind::Ref(m, t) => {
                alloc::format!("&{}{}", mutable(*m, ""), self.show_to(*t, names, levels))
            }
            TyKind::Tuple(ts) if ts.len() == 1 => {
                alloc::format!("({},)", self.show_to(ts[0], names, levels))
            }
            TyKind::Tuple(ts) => alloc::format!("({})", list(ts)),
            TyKind::FnPtr(f) => {
                let ret = (f.ret != self.unit).then(|| self.show_to(f.ret, names, levels));
                f.call.show(list(&f.params), ret)
            }
            TyKind::Adt(id, a) => {
                let shown = self.shown_args(*id, a);
                names(Name::Adt(*id)) + &self.show_args(&a[..shown], names, levels)
            }
            TyKind::Param(_, n) => String::from(self.name(*n)),
            TyKind::Proj(t, n, a) => {
                let of = a[0]
                    .ty()
                    .map_or(String::new(), |t| self.show_to(t, names, levels));
                let tr = names(Name::Trait(*t)) + &self.show_args(&a[1..], names, levels);
                alloc::format!("<{of} as {tr}>::{}", self.name(*n))
            }
            TyKind::FnDef(d, a) => {
                alloc::format!(
                    "{}{}}}",
                    names(Name::Fn(*d)),
                    self.show_args(a, names, levels)
                )
            }
            TyKind::Closure(i, _) | TyKind::Coroutine(i, _) => names(Name::Unnamed(*i)),
            TyKind::Opaque(d, i, _) => names(Name::Opaque(*d, *i)),
            TyKind::Dyn(d) => {
                let principal = match &d.principal {
                    Principal::Trait(t, a) => {
                        Some(names(Name::Trait(*t)) + &self.show_args(a, names, levels))
                    }
                    Principal::Fn(k, params, ret) => {
                        let ret = self.show_to(*ret, names, levels);
                        Some(alloc::format!(
                            "{}({}) -> {ret}",
                            k.trait_name(),
                            list(params)
                        ))
                    }
                    Principal::None => None,
                };
                let autos = d.autos.iter().map(|t| names(Name::Trait(*t)));
                let all: Vec<String> = principal.into_iter().chain(autos).collect();
                alloc::format!("dyn {}", all.join(" + "))
            }
            TyKind::Var(i) => names(Name::Var(*i)),
            TyKind::Error => String::from("{error}"),
        }
    }

    fn show_const(&self, c: Const) -> String {
        match c {
            Const::Value(v) => alloc::format!("{v}"),
            Const::Param(_, n) => String::from(self.name(n)),
            Const::Var(_) | Const::Expr(_) => String::from("_"),
            Const::Error => String::from("{error}"),
        }
    }

    /// How many of `args` a text shows for the type `id`: not the last ones that are defaults.
    pub fn shown_args(&self, id: AdtId, args: &[Arg]) -> usize {
        let is_shown = |&i: &usize| match self.defaults.get(&(id, i)) {
            Some(&default) => !self.is_default(default, args, args[i]),
            None => true,
        };
        (0..args.len()).rfind(is_shown).map_or(0, |i| i + 1)
    }

    /// Whether `arg` is what `default` is for the arguments `args`. That is not found for all types.
    fn is_default(&self, default: Arg, args: &[Arg], arg: Arg) -> bool {
        let is_same = |a: Ty, b: Ty| self.is_default(Arg::Ty(a), args, Arg::Ty(b));
        let (default, ty) = match (default, arg) {
            (Arg::Const(Const::Param(i, _)), _) => return args.get(i as usize) == Some(&arg),
            (Arg::Ty(default), Arg::Ty(ty)) if self.has(default, HAS_PARAM) => (default, ty),
            _ => return default == arg,
        };
        match (self.kind(default), self.kind(ty)) {
            (TyKind::Param(i, _), _) => args.get(*i as usize) == Some(&arg),
            (TyKind::Adt(a, x), TyKind::Adt(b, y)) => {
                a == b
                    && x.iter()
                        .zip(&y[..])
                        .all(|(&x, &y)| self.is_default(x, args, y))
            }
            (TyKind::Ref(a, x), TyKind::Ref(b, y)) | (TyKind::Ptr(a, x), TyKind::Ptr(b, y)) => {
                a == b && is_same(*x, *y)
            }
            (TyKind::Slice(x), TyKind::Slice(y)) => is_same(*x, *y),
            (TyKind::Array(x, n), TyKind::Array(y, m)) => {
                is_same(*x, *y) && self.is_default(Arg::Const(*n), args, Arg::Const(*m))
            }
            (TyKind::Tuple(x), TyKind::Tuple(y)) => {
                x.len() == y.len() && x.iter().zip(&y[..]).all(|(&x, &y)| is_same(x, y))
            }
            _ => false,
        }
    }

    fn show_args(&self, args: &[Arg], names: &dyn Fn(Name) -> String, levels: u32) -> String {
        if args.is_empty() {
            return String::new();
        }
        let args: Vec<String> = args
            .iter()
            .map(|a| match a {
                Arg::Ty(t) => self.show_to(*t, names, levels),
                Arg::Const(c) => self.show_const(*c),
            })
            .collect();
        alloc::format!("<{}>", args.join(", "))
    }
}

/// What only the item tables can name.
pub(crate) enum Name {
    Int(IntKind),
    Adt(AdtId),
    Trait(TraitId),
    /// The signature of a function, and its name after an open brace.
    Fn(DefId),
    /// The `impl Trait` type of this number in the declaration of the function.
    Opaque(DefId, u32),
    /// The type of a closure or a coroutine.
    Unnamed(u32),
    Var(u32),
}
