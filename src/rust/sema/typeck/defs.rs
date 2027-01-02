//! What the checker knows about items: generics, signatures, fields, and bounds. Each is
//! lowered once, with the parameters of the item abstract, and instantiated by substitution.

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::hash::{HashMap, HashSet};

use super::super::constant::{ConstId, Queries, Query};
use super::super::generics::{GenericFnId, GenericTypeId, GenericTypeKind, GenericTypeTemplate};
use super::super::{ExternFnId, GlobalId, Sema, TraitId};
use super::body::Nested;
use super::capture::Capture;
use super::declared::LifetimeTable;
use super::dropped::DropTable;
use super::dyn_traits::Dispatch;
use super::implied::{AdtRelations, Relations};
use super::instance::Instances;
use super::lifetimes::{Lt, LtTy, Notes};
use super::lower::{Defaulted, Given, Lower, NotAllowed};
use super::opaque::Definers;
use super::positions::Shapes;
use super::select::Lang;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::call_kind::CallKind;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::target_features::TargetFeatures;
use crate::rust::types::{DynPrincipal, MonoArg, TypeId, TypeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct DefId(pub u32);

/// A function, a constant, a static, or an alias.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Def {
    Const(ConstId),
    Static(GlobalId),
    /// A type alias, which has the `impl Trait` types in it.
    Alias(GenericTypeId),
    Extern(ExternFnId),
    Free(GenericFnId),
    /// A function or a constant of the inherent impl with this index.
    Inherent(usize, u32),
    /// One of the trait impl with this index, with the signature that the impl writes, or an
    /// associated type.
    ImplItem(usize, u32),
    /// One that a trait declares.
    Trait(TraitId, u32),
    /// The constructor of a struct or of the variant with this index.
    Ctor(AdtId, u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParamKind {
    Type,
    /// A constant of this type.
    Const(Ty),
    /// The allocator of a collection. The library has only the global one, and an impl for
    /// `Vec<T, A>` is one for `Vec<T, Global>`.
    Allocator,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Param {
    pub name: Symbol,
    pub kind: ParamKind,
    pub is_sized: bool,
    /// See [`TypeGenericParam::is_implicit`].
    pub is_implicit: bool,
}

impl Param {
    pub fn const_ty(&self) -> Option<Ty> {
        match self.kind {
            ParamKind::Const(ty) => Some(ty),
            ParamKind::Type | ParamKind::Allocator => None,
        }
    }

    /// The parameter as an argument where it is declared, as the one with the index `i`.
    pub fn as_arg(&self, i: u32, table: &mut TyTable) -> Arg {
        match self.kind {
            ParamKind::Const(_) => Arg::Const(Const::Param(i, self.name)),
            _ => Arg::Ty(table.mk(TyKind::Param(i, self.name))),
        }
    }
}

/// The parameters of an item, after those of the impl or trait that contains it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Generics {
    pub params: Vec<Param>,
    pub parent: usize,
}

impl Generics {
    pub fn identity(&self, table: &mut TyTable) -> Vec<Arg> {
        let params = self.params.iter().zip(0u32..);
        params.map(|(p, i)| p.as_arg(i, table)).collect()
    }
}

/// The parameters and the bounds that one declaration writes, and the module that they are in.
#[derive(Debug, Clone)]
pub(crate) struct BoundDecls {
    pub mod_id: usize,
    pub generics: GenericParams,
    pub where_clause: WhereClause,
}

impl BoundDecls {
    /// The bounds of the type that is only the name `name`, a parameter or `Self`, each with the
    /// binder around the type if it is in a where clause.
    pub fn bounds_of(&self, name: &str) -> impl Iterator<Item = (Option<&Binder>, &Bound)> {
        let params = self.generics.iter().filter_map(move |gp| match gp {
            GenericParam::Type(p) if p.name == name => Some((None, &p.bounds)),
            _ => None,
        });
        let clause = self.where_clause.iter();
        let clause = clause.filter(move |w| w.ty.as_ident() == Some(name));
        let all = params.chain(clause.map(|w| (Some(&w.binder), &w.bounds)));
        all.flat_map(|(binder, bounds)| bounds.iter().map(move |b| (binder, b)))
    }
}

/// What the names in a type refer to.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scope {
    pub mod_id: usize,
    pub generics: Rc<Generics>,
    /// The generic parameters whose names mean items of a block here.
    pub hidden: Vec<usize>,
    /// Why the generic parameters, which hide other names, cannot be used.
    pub barred: Option<&'static str>,
    /// The parameter whose default contains the place.
    pub default_of: Option<usize>,
    pub self_ty: Option<Ty>,
    /// The trait of a trait declaration or trait impl, whose associated types `Self::Name` means.
    pub self_trait: Option<TraitRef>,
    pub bounds: Vec<Rc<BoundDecls>>,
}

#[derive(Debug, Clone)]
pub(crate) struct Sig {
    pub params: Vec<Ty>,
    pub ret: Ty,
    /// Whether the first parameter is `self`.
    pub has_self: bool,
    pub call: CallKind,
    /// The features of the processor that the function enables.
    pub features: TargetFeatures,
}

impl Sig {
    /// That of a constant with the type `ty`.
    pub fn of_value(ty: Ty) -> Self {
        Self {
            params: Vec::new(),
            ret: ty,
            has_self: false,
            call: CallKind::default(),
            features: TargetFeatures::default(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct DefInfo {
    pub generics: Rc<Generics>,
    /// The signature of a function. The result is the type of a constant or a static.
    pub sig: Sig,
    pub preds: Rc<[Pred]>,
    /// The bounds of each `impl Trait` in the return type.
    pub opaques: Vec<Rc<[Pred]>>,
    pub scope: Rc<Scope>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CtorKind {
    Unit,
    Tuple,
    Named,
}

impl CtorKind {
    pub fn noun(self) -> &'static str {
        match self {
            CtorKind::Unit => "unit",
            CtorKind::Tuple => "tuple",
            CtorKind::Named => "struct",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct FieldInfo {
    pub name: Symbol,
    pub ty: Ty,
    pub vis: Vis,
    /// Declared with a default value.
    pub has_default: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct VariantInfo {
    pub name: Symbol,
    pub ctor: CtorKind,
    pub fields: Vec<FieldInfo>,
    /// `#[non_exhaustive]`, which a struct has itself: other crates cannot rely on the fields.
    pub is_open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AdtKind {
    Struct,
    Union,
    Enum,
    /// `type Name;` in an extern block. Its size is not known.
    Foreign,
}

impl AdtKind {
    pub fn noun(self) -> &'static str {
        match self {
            AdtKind::Struct => "struct",
            AdtKind::Union => "union",
            AdtKind::Enum => "enum",
            AdtKind::Foreign => "extern type",
        }
    }

    pub fn noun_of_variant(self) -> &'static str {
        match self {
            AdtKind::Enum => "variant",
            _ => self.noun(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct AdtInfo {
    pub kind: AdtKind,
    pub mod_id: usize,
    pub generics: Rc<Generics>,
    pub variants: Vec<VariantInfo>,
    /// `#[non_exhaustive]`: other crates cannot rely on the variants of an enum.
    pub is_open: bool,
}

#[derive(Debug)]
pub(crate) struct TraitInfo {
    pub generics: Rc<Generics>,
    /// The supertraits, of the parameter `Self`.
    pub supers: Rc<[Pred]>,
    pub scope: Rc<Scope>,
}

#[derive(Debug)]
pub(crate) struct ImplInfo {
    pub generics: Rc<Generics>,
    pub trait_ref: Option<TraitRef>,
    pub self_ty: Ty,
    pub preds: Rc<[Pred]>,
    pub scope: Rc<Scope>,
}

/// What a closure or a coroutine is in the source. Messages name its type by that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnnamedKind {
    Closure,
    AsyncClosure,
    AsyncBlock,
    GenBlock,
    /// The body of an async function.
    AsyncFn(Option<DefId>),
    /// The body of the async closure with this id.
    AsyncBody {
        of: u32,
        /// Whether it is that of a call that consumes the closure.
        is_owned: bool,
    },
}

/// A type without a name in the source, and where it is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Unnamed {
    pub kind: UnnamedKind,
    /// The function that has it.
    pub owner: Option<DefId>,
    /// The closure or coroutine in the function whose body has it.
    pub within: Option<u32>,
    pub span: Span,
}

/// The futures that calls of an async closure give, by their ids. Both own the arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Futures {
    /// That of a call of the closure itself, and of `AsyncFn` and `AsyncFnMut`. From a closure
    /// that stays, it borrows what the body uses.
    pub lent: u32,
    /// That of the other traits, which never borrows from the closure.
    pub owned: u32,
}

/// A closure or an `async` block of a checked body, in the parameters of its function.
#[derive(Debug, Clone)]
pub(crate) struct ClosureDef {
    pub params: Vec<Ty>,
    /// The result, or the output of the future that is one or that a call gives.
    pub ret: Ty,
    /// The most general trait that the use of the captures allows.
    pub kind: FnKind,
    pub captures: Rc<[Capture]>,
    /// Those of an async closure.
    pub futures: Option<Futures>,
    /// Whether an async closure is lending: a future can borrow from it. Then it implements
    /// neither `Fn` nor `FnMut`.
    pub is_lending: bool,
    /// The item whose body contains the closure.
    pub owner: Option<DefId>,
    /// The places where a coroutine waits.
    pub waits: u32,
    pub source: (usize, Nested),
    /// The types of the values that a coroutine can hold while it waits, once something has
    /// asked for them.
    pub held: Option<Rc<[Ty]>>,
}

/// The outermost constructor of a type, by which impls are found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Head {
    Scalar(Ty),
    Adt(AdtId),
    Slice,
    Array,
    Ptr(bool),
    Ref(bool),
    Tuple(usize),
    FnPtr,
    Dyn(Option<TraitId>),
}

/// The items of one name in inherent impls, as indices of the impl and the item.
#[derive(Debug, Default)]
pub struct NamedItems {
    /// Those whose types are not looked at yet.
    unread: Vec<(usize, u32)>,
    by_head: HashMap<Head, Vec<(usize, u32)>>,
}

/// The impls of one trait.
#[derive(Default)]
struct TraitImpls {
    /// Those for any type.
    blanket: Vec<usize>,
    /// The others, by the head of `Self`.
    heads: HashMap<Head, Vec<usize>>,
    /// The negative impls, apart from those of auto traits.
    negative: Vec<usize>,
}

/// Traits, each with its lifetimes.
pub(super) type LtTraits = Rc<[(TraitRef, Vec<Lt>)]>;

#[derive(Default)]
pub(crate) struct DefTable {
    defs: Vec<Def>,
    ids: HashMap<Def, DefId>,
    infos: Queries<DefId, Rc<DefInfo>>,
    adts: Queries<AdtId, Rc<AdtInfo>>,
    adt_preds: HashMap<AdtId, Rc<[Pred]>>,
    pub trait_preds: HashMap<TraitId, Rc<[Pred]>>,
    /// What objects can do with the functions of traits.
    pub(super) dispatch: HashMap<DefId, Dispatch>,
    pub(super) dyn_compatible: HashMap<TraitId, bool>,
    /// Whether items of impls of the crate are others than their traits declare, so that types can
    /// have other lifetimes than expected. Bodies are not checked for borrows then.
    pub(super) has_wrong_items: bool,
    /// The associated types that object types state.
    pub(super) open_types: HashMap<TraitId, Rc<[(TraitId, Symbol)]>>,
    traits: Queries<TraitId, Rc<TraitInfo>>,
    supers_with: Queries<(TraitId, Symbol, bool), LtTraits>,
    pub(super) lifetimes: LifetimeTable,
    pub(super) shapes: Shapes,
    pub(super) dropped: DropTable,
    pub(super) relations: AdtRelations,
    /// The same for the associated types of traits.
    pub(super) assoc_relations: HashMap<(TraitId, Symbol), Relations>,
    pub(super) opaque_relations: HashMap<(DefId, u32), Relations>,
    /// The same for whole types.
    pub(super) type_relations: HashMap<Ty, super::implied::Relations>,
    /// Whether these bounds, which have no parameters, hold for all lifetimes in their types.
    pub(super) free_bounds: HashMap<Pred, bool>,
    /// What items conclude from what their type parameters outlive.
    pub(super) relied: super::borrows::relied::ReliedTable,
    trait_impls: Queries<usize, Rc<ImplInfo>>,
    inherent_impls: Queries<usize, Rc<ImplInfo>>,
    impl_assocs: HashMap<(usize, Symbol), Option<Ty>>,
    /// The impls that an impl specializes, the nearest first.
    pub(super) specialized: HashMap<usize, Rc<[usize]>>,
    /// The bounds in where clauses that depend on no parameter of the item.
    // TODO: `&'a T` and `&'static T` are one type here, and only a bound of the second is global.
    pub global_bounds: HashSet<TraitRef>,
    assoc_bounds: HashMap<(TraitId, Symbol), Rc<[Pred]>>,
    by_trait: HashMap<TraitId, TraitImpls>,
    by_trait_len: usize,
    /// The inherent impls with a function or constant of this name.
    pub(super) by_item: HashMap<String, NamedItems>,
    by_item_len: usize,
    pub(crate) from_ids: HashMap<TypeId, Ty>,
    pub(crate) to_ids: HashMap<Exact<Ty>, TypeId>,
    pub(super) in_binders: HashMap<Exact<Ty>, super::forms::InBinders>,
    /// The closures and coroutines, by their ids.
    pub(crate) closures: HashMap<u32, Rc<ClosureDef>>,
    /// The bodies that are checked to find what their coroutines hold.
    pub(super) searched: Vec<DefId>,
    /// What the closures and coroutines are in the source, by their ids.
    pub(crate) unnamed: Vec<Unnamed>,
    /// The types that the `impl Trait` types of signatures stand for.
    pub(super) hidden: HashMap<DefId, Rc<[Ty]>>,
    /// The generic parameters whose types or defaults are being read.
    pub(super) open_params: Vec<Span>,
    pub(super) defaults: HashMap<(Defaulted, usize), LtTy>,
    pub(super) definers: Option<Rc<Definers>>,
    pub(super) lang: Option<Rc<Lang>>,
    /// Whether a type has no values, from a module.
    pub(super) empty: HashMap<(usize, Ty), bool>,
    pub(crate) instances: Instances,
}

impl DefTable {
    /// What is known of an item that something has asked for.
    pub fn known_info(&self, id: DefId) -> Option<&DefInfo> {
        match self.infos.get(&id)? {
            Query::Done(Ok(info)) => Some(info),
            _ => None,
        }
    }

    /// The trait impls whose headers something has asked for.
    pub fn known_trait_impls(&self) -> Vec<usize> {
        self.trait_impls.keys().copied().collect()
    }
}

pub(crate) type Res<T> = Result<T, RustError>;

/// The bounds in the scope of an impl. The items of a `default impl` are those of types that
/// another impl gives the trait.
pub(super) fn with_own_trait(preds: Rc<[Pred]>, of: &ImplBlock, scope: &Scope) -> Rc<[Pred]> {
    match &scope.self_trait {
        Some(tr) if of.is_default => {
            let own = Pred::Trait(tr.clone());
            preds.iter().cloned().chain([own]).collect()
        }
        _ => preds,
    }
}

/// The error of a definition whose kind has no signature or no fields.
pub(super) fn no_item() -> RustError {
    RustError::new(Phase::Sema, Span::DUMMY, "the item has no such declaration")
}

pub(super) fn impl_cycle(block: &ImplBlock) -> RustError {
    let message = "cycle detected when computing the header of the impl";
    RustError::new(Phase::Sema, block.span, message)
}

impl Sema {
    pub(crate) fn def_id(&mut self, def: Def) -> DefId {
        let t = &mut self.defs;
        *t.ids.entry(def).or_insert_with(|| {
            t.defs.push(def);
            DefId(t.defs.len() as u32 - 1)
        })
    }

    pub(crate) fn def(&self, id: DefId) -> Def {
        self.defs.defs[id.0 as usize]
    }

    /// The type of the checker for a type of the type table.
    pub(crate) fn ty_of(&mut self, id: TypeId) -> Ty {
        if let Some(&t) = self.defs.from_ids.get(&id) {
            return t;
        }
        let kind = match self.types.get(id).clone() {
            TypeKind::Unit => TyKind::Tuple(Rc::new([])),
            TypeKind::Never => TyKind::Never,
            TypeKind::Bool => TyKind::Bool,
            TypeKind::Char => TyKind::Char,
            TypeKind::Int(k) => TyKind::Int(k),
            TypeKind::Float(k) => TyKind::Float(k),
            TypeKind::Str => TyKind::Str,
            TypeKind::Slice(t) => TyKind::Slice(self.ty_of(t)),
            TypeKind::Ptr { mutable, inner } => TyKind::Ptr(mutable, self.ty_of(inner)),
            TypeKind::Ref { mutable, inner } => TyKind::Ref(mutable, self.ty_of(inner)),
            TypeKind::Array { elem, len } => {
                TyKind::Array(self.ty_of(elem), Const::Value(len.into()))
            }
            TypeKind::Tuple(t) => TyKind::Tuple(t.elems.iter().map(|&e| self.ty_of(e)).collect()),
            TypeKind::Struct(_) | TypeKind::Union(_) | TypeKind::Enum(_) => {
                match self.mono_type_origin.get(&id).cloned() {
                    Some((gid, args)) => {
                        TyKind::Adt(AdtId::Generic(gid), self.args_of(&args).into())
                    }
                    None => TyKind::Adt(AdtId::Plain(id), Rc::new([])),
                }
            }
            TypeKind::FnPtr(f) => TyKind::FnPtr(Rc::new(FnPtrTy {
                params: f.params.iter().map(|&p| self.ty_of(p)).collect(),
                ret: self.ty_of(f.ret),
                call: f.call,
                binds: OwnLifetimes(f.binds),
            })),
            TypeKind::DynTrait(d) => {
                let principal = match d.principal {
                    DynPrincipal::Fn { kind, params, ret } => {
                        let params = params.iter().map(|&p| self.ty_of(p)).collect();
                        Principal::Fn(kind, params, self.ty_of(ret))
                    }
                    DynPrincipal::Trait { id, args, .. } => {
                        Principal::Trait(TraitId(id as u32), self.args_of(&args))
                    }
                    DynPrincipal::None => Principal::None,
                };
                let assocs = d.assocs.iter();
                let assocs = assocs.map(|(n, t)| (self.tys.symbol(n), self.ty_of(*t)));
                TyKind::Dyn(Rc::new(DynTy {
                    assocs: assocs.collect(),
                    autos: d.autos.iter().map(|(t, _)| TraitId(*t as u32)).collect(),
                    principal,
                    binds: OwnLifetimes(d.binds),
                }))
            }
        };
        let ty = self.tys.mk(kind);
        self.defs.from_ids.insert(id, ty);
        ty
    }

    /// Whether a value of the type `a` can have the type `b`, as the checker has found. Then the
    /// two differ at most in what their function pointers and objects bind.
    pub(crate) fn is_subtype(&mut self, a: TypeId, b: TypeId) -> bool {
        a == b || self.ty_of(a) == self.ty_of(b)
    }

    pub(crate) fn args_of(&mut self, args: &[MonoArg]) -> Vec<Arg> {
        args.iter()
            .map(|a| match a {
                MonoArg::Type(t) => Arg::Ty(self.ty_of(*t)),
                MonoArg::Const(v) => Arg::Const(Const::Value(*v)),
            })
            .collect()
    }

    /// The type of the type table for one without parameters. Its layout is known.
    pub(crate) fn type_id_of(&mut self, ty: Ty) -> Res<TypeId> {
        let id = self.name_type(ty)?;
        self.demand_parts(id, Span::DUMMY)?;
        Ok(id)
    }

    /// As `type_id_of`, for the parts of a type and for what pointers point to: nothing is
    /// known of the type but its name.
    pub(crate) fn name_type(&mut self, ty: Ty) -> Res<TypeId> {
        use crate::rust::types::*;
        if let Some(&id) = self.defs.to_ids.get(&Exact(ty)) {
            return Ok(id);
        }
        let not_concrete = |s: &Self| Err(s.type_error("the type is not concrete", ty));
        let id = match self.tys.kind(ty).clone() {
            TyKind::Never => TY_NEVER,
            TyKind::Bool => TY_BOOL,
            TyKind::Char => TY_CHAR,
            TyKind::Int(k) => int_type(k),
            TyKind::Float(FloatKind::F32) => TY_F32,
            TyKind::Float(FloatKind::F64) => TY_F64,
            TyKind::Str => TY_STR,
            TyKind::Slice(t) => {
                let t = self.name_type(t)?;
                self.types.intern_slice(t)
            }
            TyKind::Array(t, Const::Value(n)) => {
                let t = self.name_type(t)?;
                self.types.intern_array(t, n as u64)
            }
            TyKind::Ptr(m, t) => {
                let t = self.name_type(t)?;
                self.types.intern_ptr(m, t)
            }
            TyKind::Ref(m, t) => {
                let t = self.name_type(t)?;
                self.types.intern_ref(m, t)
            }
            TyKind::Tuple(ts) if ts.is_empty() => TY_UNIT,
            TyKind::Tuple(ts) => {
                let ts = self.name_types(&ts)?;
                self.types.intern_tuple(ts)
            }
            TyKind::FnPtr(f) => {
                let f = FnPtrType {
                    params: self.name_types(&f.params)?,
                    ret: self.name_type(f.ret)?,
                    call: f.call,
                    binds: f.binds.0.clone(),
                };
                self.types.intern_fn_ptr(f)
            }
            TyKind::Adt(AdtId::Plain(id), _) => id,
            TyKind::Adt(AdtId::Generic(gid), args) => {
                let args = self.mono_args_of(&args)?;
                self.name_instance(gid, args)?
            }
            TyKind::FnDef(..) | TyKind::Closure(..) | TyKind::Coroutine(..)
                if !self
                    .tys
                    .has(ty, HAS_VAR | HAS_PARAM | HAS_PROJ | HAS_OPAQUE) =>
            {
                self.unnamed_type(ty)?
            }
            TyKind::Dyn(d) => {
                let principal = match &d.principal {
                    Principal::Trait(t, args) => DynPrincipal::Trait {
                        id: t.0 as usize,
                        name: self.traits[t.0 as usize].decl.name.clone(),
                        args: self.mono_args_of(args)?,
                    },
                    Principal::Fn(kind, params, ret) => DynPrincipal::Fn {
                        kind: *kind,
                        params: self.name_types(params)?,
                        ret: self.name_type(*ret)?,
                    },
                    Principal::None => DynPrincipal::None,
                };
                let name_of = |t: &TraitId| self.traits[t.0 as usize].decl.name.clone();
                let autos = d.autos.iter().map(|t| (t.0 as usize, name_of(t)));
                let autos = autos.collect();
                let mut assocs = Vec::with_capacity(d.assocs.len());
                for (n, t) in &d.assocs {
                    let t = self.name_type(*t)?;
                    assocs.push((String::from(self.tys.name(*n)), t));
                }
                self.types.intern_dyn_trait(DynTraitType {
                    principal,
                    assocs,
                    autos,
                    binds: d.binds.0.clone(),
                })
            }
            _ => return not_concrete(self),
        };
        self.defs.to_ids.insert(Exact(ty), id);
        Ok(id)
    }

    fn name_types(&mut self, ts: &[Ty]) -> Res<Vec<TypeId>> {
        ts.iter().map(|&t| self.name_type(t)).collect()
    }

    pub(crate) fn mono_args_of(&mut self, args: &[Arg]) -> Res<Vec<MonoArg>> {
        args.iter()
            .map(|a| match a {
                Arg::Ty(t) => Ok(MonoArg::Type(self.name_type(*t)?)),
                Arg::Const(Const::Value(v)) => Ok(MonoArg::Const(*v)),
                Arg::Const(_) => {
                    Err(self.type_error("the constant is not evaluated", self.tys.error))
                }
            })
            .collect()
    }

    /// Whether a type with these bounds in its declaration has the bound `Sized` as well. It
    /// has none if another trait says how much is known of the size.
    pub(super) fn is_sized_by_default<'b>(
        &mut self,
        bounds: impl IntoIterator<Item = &'b Bound>,
        mod_id: usize,
    ) -> bool {
        let lang = self.lang();
        !bounds.into_iter().any(|b| match b {
            Bound::Relaxed(_) => true,
            Bound::Trait(t) => {
                let id = self.resolve_trait_path(&t.path, mod_id);
                id.is_some_and(|id| lang.always.contains(&id))
            }
            Bound::Fn(_) | Bound::Outlives(_) | Bound::Captures(..) => false,
        })
    }

    /// `ty: Sized`
    pub(super) fn sized_bound(&mut self, ty: Ty) -> Option<Pred> {
        let trait_id = self.lang().sized?;
        let args = Rc::new([Arg::Ty(ty)]);
        Some(Pred::Trait(TraitRef { trait_id, args }))
    }

    /// The generics of `params` after `parent`, and a scope with their bounds.
    pub(super) fn extend_scope(
        &mut self,
        outer: &Scope,
        decls: BoundDecls,
        is_item: bool,
    ) -> Res<Rc<Scope>> {
        let mut scope = outer.clone();
        scope.mod_id = decls.mod_id;
        let mut params = outer.generics.params.clone();
        let parent = if is_item {
            params.len()
        } else {
            outer.generics.parent
        };
        for gp in decls.generics.iter() {
            let is_implicit = matches!(gp, GenericParam::Type(p) if p.is_implicit);
            let (name, konst, is_sized) = match gp {
                GenericParam::Type(p) => {
                    let bounds = decls.bounds_of(&p.name).map(|(_, bound)| bound);
                    let is_sized = self.is_sized_by_default(bounds, decls.mod_id);
                    (&p.name, None, is_sized)
                }
                GenericParam::Const(p) => (&p.name, Some(&p.ty), true),
            };
            let name = self.tys.symbol(name);
            let kind = match konst {
                Some(te) => ParamKind::Const(Lower::new(self, &Rc::new(scope.clone())).ty(te)?),
                None => ParamKind::Type,
            };
            params.push(Param {
                name,
                kind,
                is_sized,
                is_implicit,
            });
        }
        scope.generics = Rc::new(Generics { params, parent });
        scope.bounds.push(Rc::new(decls));
        Ok(Rc::new(scope))
    }

    pub(crate) fn def_info(&mut self, id: DefId) -> Res<Rc<DefInfo>> {
        let cycle = |s: &Self| s.cycle_of(id, "the signature of");
        let make = |s: &mut Self| s.make_def_info(id).map(Rc::new);
        self.query(|s| &mut s.defs.infos, id, cycle, make)
    }

    /// The error of the item `id`, of which `what` depends on itself.
    pub(crate) fn cycle_of(&self, id: DefId, what: &str) -> RustError {
        let (name, span) = self.item_name(self.def(id));
        let message = alloc::format!("cycle detected when computing {what} `{name}`");
        RustError::new(Phase::Sema, span, message)
    }

    /// The type, the parameters, and the bounds of a constant in `scope`.
    fn value_info(&mut self, scope: &Rc<Scope>, ty: &TypeExpr) -> Res<DefInfo> {
        // A constant or static has no parameters itself.
        let params = scope.generics.params.clone();
        let parent = params.len();
        Ok(DefInfo {
            generics: Rc::new(Generics { params, parent }),
            sig: Sig::of_value(Lower::new(self, scope).ty(ty)?),
            preds: self.preds_of(scope)?,
            opaques: Vec::new(),
            scope: Rc::clone(scope),
        })
    }

    /// The type of the alias `id` with this scope, whose `impl Trait` types belong to it.
    fn alias_info(&mut self, id: DefId, scope: &Rc<Scope>, ty: &TypeExpr) -> Res<DefInfo> {
        let mut lower = Lower::new(self, scope);
        lower.opaque_of = Ok(id);
        let ty = lower.ty(ty)?;
        let opaques = core::mem::take(&mut lower.opaques);
        Ok(DefInfo {
            generics: Rc::clone(&scope.generics),
            sig: Sig::of_value(ty),
            preds: Rc::default(),
            opaques,
            scope: Rc::clone(scope),
        })
    }

    fn make_def_info(&mut self, id: DefId) -> Res<DefInfo> {
        let module = |mod_id| {
            Rc::new(Scope {
                mod_id,
                ..Scope::default()
            })
        };
        match self.def(id) {
            Def::Const(item) => {
                let (mod_id, decl) = self.constants.item(item).clone();
                self.value_info(&module(mod_id), &decl.ty)
            }
            Def::Static(item) => {
                let (mod_id, decl) = self.constants.static_item(item).clone();
                self.value_info(&module(mod_id), &decl.ty)
            }
            Def::Alias(gid) => {
                let decl = Rc::clone(&self.generic_types[gid.0 as usize]);
                let GenericTypeKind::Alias { ty, .. } = &decl.kind else {
                    return Err(no_item());
                };
                let scope = self.type_scope(gid)?;
                self.alias_info(id, &scope, ty)
            }
            Def::Extern(eid) => {
                let (mod_id, decl) = self.extern_decls[eid.0 as usize].clone();
                self.decl_info(id, &decl, &Scope::default(), mod_id)
            }
            Def::Free(gfid) => {
                let tpl = self.generic_fns[gfid.0 as usize].clone();
                self.decl_info(id, &tpl.decl, &Scope::default(), tpl.mod_id)
            }
            Def::Inherent(idx, item) => {
                let imp = self.inherent_impl(idx)?;
                let tpl = &self.generic_impls[idx];
                let (mod_id, block) = (tpl.mod_id, Rc::clone(&tpl.block));
                self.impl_item_info(id, &block.items[item as usize], &imp.scope, mod_id)
            }
            Def::ImplItem(idx, item) => {
                let imp = self.trait_impl(idx)?;
                let tpl = &self.trait_impls[idx];
                let (mod_id, block) = (tpl.mod_id, Rc::clone(&tpl.block));
                let item = &block.items[item as usize];
                let mut info = self.impl_item_info(id, item, &imp.scope, mod_id)?;
                info.preds = with_own_trait(info.preds, &block, &imp.scope);
                Ok(info)
            }
            Def::Trait(tid, item) => {
                let tr = self.trait_info(tid)?;
                let tpl = &self.traits[tid.0 as usize];
                let (mod_id, decl) = (tpl.mod_id, Rc::clone(&tpl.decl));
                match &decl.items[item as usize] {
                    TraitItem::Fn(decl) => self.decl_info(id, decl, &tr.scope, mod_id),
                    TraitItem::Const { ty, .. } => self.value_info(&tr.scope, ty),
                    TraitItem::Type { .. } => Err(no_item()),
                }
            }
            Def::Ctor(adt, variant) => {
                let info = self.adt_info(adt)?;
                let v = &info.variants[variant as usize];
                let args = info.generics.identity(&mut self.tys);
                Ok(DefInfo {
                    generics: Rc::clone(&info.generics),
                    sig: Sig {
                        params: v.fields.iter().map(|f| f.ty).collect(),
                        ret: self.tys.adt(adt, args),
                        has_self: false,
                        call: CallKind::default(),
                        features: TargetFeatures::default(),
                    },
                    preds: self.adt_preds(adt)?,
                    opaques: Vec::new(),
                    scope: Rc::default(),
                })
            }
        }
    }

    fn impl_item_info(
        &mut self,
        id: DefId,
        item: &Item,
        scope: &Rc<Scope>,
        mod_id: usize,
    ) -> Res<DefInfo> {
        match &item.kind {
            ItemKind::Fn(decl) => self.decl_info(id, decl, scope, mod_id),
            ItemKind::Const(c) => self.value_info(scope, &c.ty),
            ItemKind::TypeAlias(a) => {
                let bounds = BoundDecls {
                    mod_id,
                    generics: a.generics.clone(),
                    where_clause: a.where_clause.clone(),
                };
                let scope = self.extend_scope(scope, bounds, true)?;
                self.alias_info(id, &scope, &a.ty)
            }
            _ => Err(no_item()),
        }
    }

    fn decl_info(
        &mut self,
        id: DefId,
        decl: &FnDecl,
        outer: &Scope,
        mod_id: usize,
    ) -> Res<DefInfo> {
        let scope = self.fn_scope(decl, outer, mod_id)?;
        let mut lower = Lower::new(self, &scope);
        let mut params = Vec::with_capacity(decl.params.len());
        let mut has_self = false;
        for p in decl.params.iter() {
            params.push(match p {
                FnParam::SelfParam { by, span } => {
                    has_self = true;
                    let self_ty = lower.self_ty(*span)?;
                    match by {
                        SelfBy::Value { .. } => self_ty,
                        SelfBy::Ref { mutable, .. } => lower.sema.tys.reference(*mutable, self_ty),
                    }
                }
                FnParam::Typed { pat, ty, .. } => {
                    let first = params.is_empty();
                    has_self |=
                        first && matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self");
                    lower.ty(ty)?
                }
                FnParam::Variadic { .. } => break,
            });
        }
        // The places of lifetimes in an object type depend on how many the function has.
        if decl.ret.as_ref().is_some_and(TypeExpr::has_impl_in_object) {
            lower.sema.count_lifetimes(id, decl, &scope, has_self)?;
        }
        lower.opaque_of = Ok(id);
        let ret = match &decl.ret {
            Some(te) => lower.ty(te)?,
            None => lower.sema.tys.unit,
        };
        let (opaques, allocators) = (lower.opaques, lower.allocators);
        let preds = self.preds_of(&scope)?;
        Ok(DefInfo {
            generics: self.with_allocators(&scope.generics, &allocators),
            sig: Sig {
                params,
                ret,
                has_self,
                call: decl.call,
                features: decl.features.clone(),
            },
            preds,
            opaques,
            scope,
        })
    }

    /// The scope of the signature and the body of `decl`, which `outer` contains.
    pub(crate) fn fn_scope(
        &mut self,
        decl: &FnDecl,
        outer: &Scope,
        mod_id: usize,
    ) -> Res<Rc<Scope>> {
        let bounds = BoundDecls {
            mod_id,
            generics: decl.generics.clone(),
            where_clause: decl.where_clause.clone(),
        };
        self.extend_scope(outer, bounds, true)
    }

    /// The bounds that the declarations of `scope` write.
    pub(crate) fn preds_of(&mut self, scope: &Rc<Scope>) -> Res<Rc<[Pred]>> {
        self.declared_preds(scope, &mut None, 0)
    }

    /// The same. `notes` gets their lifetimes, and the errors of the declarations after the
    /// first `parents`.
    pub(super) fn declared_preds(
        &mut self,
        scope: &Rc<Scope>,
        notes: &mut Option<Box<Notes>>,
        parents: usize,
    ) -> Res<Rc<[Pred]>> {
        let mut out = Vec::new();
        let is_trait = scope.self_is_param(&self.tys);
        if let Some(tr) = scope.self_trait.as_ref().filter(|_| is_trait) {
            let mut lower = Lower::new(self, scope);
            lower.notes = notes.take();
            lower.note_trait_of_self();
            let lts = lower.noted(0);
            lower.demand(Pred::Trait(tr.clone()), lts, Span::DUMMY, &mut out);
            *notes = lower.notes;
            notes.iter_mut().for_each(|n| n.demands.end_outer());
        }
        for (i, decls) in scope.bounds.clone().iter().enumerate() {
            let mut at = Scope::clone(scope);
            at.mod_id = decls.mod_id;
            let mut lower = Lower::new(self, &Rc::new(at));
            lower.notes = notes.take();
            lower.opaque_of = Err(NotAllowed::In("bounds"));
            let errors = lower.notes.as_ref().map_or(0, |n| n.errors.len());
            lower.outlives_of_lifetimes(decls);
            for gp in decls.generics.iter() {
                if let GenericParam::Type(p) = gp {
                    let ty = lower.param(&p.name, p.span)?;
                    let params = &scope.generics.params;
                    let is_sized = matches!(lower.sema.tys.kind(ty), TyKind::Param(i, _)
                        if params[*i as usize].is_sized);
                    if p.is_implicit {
                        lower.no_nested_impl(&p.bounds)?;
                        lower.no_captures(&p.bounds)?;
                    }
                    lower.begin_bounds(&Binder::new(), p.is_implicit);
                    if is_sized {
                        lower.sized((ty, &[]), p.span, &mut out);
                    }
                    lower.bounds((ty, &[]), &p.bounds, &mut out)?;
                    lower.leave_binder();
                } else if let (GenericParam::Const(p), true) = (gp, lower.notes.is_some()) {
                    // Its type has no lifetimes, but the source can write some.
                    lower.begin_bounds(&Binder::new(), false);
                    let mark = lower.mark();
                    lower.ty(&p.ty)?;
                    lower.noted(mark);
                    lower.leave_binder();
                }
            }
            for w in decls.where_clause.iter() {
                let first = out.len();
                lower.predicate(w, &mut out)?;
                if w.names_lifetime(lower.sema.has_lifetimes(scope.self_ty)?) {
                    continue;
                }
                for p in &out[first..] {
                    if let Pred::Trait(t) = p
                        && !p.has(&lower.sema.tys, HAS_PARAM)
                    {
                        lower.sema.defs.global_bounds.insert(t.clone());
                    }
                }
            }
            *notes = lower.notes;
            if let Some(n) = notes.as_mut().filter(|_| i < parents) {
                n.errors.truncate(errors);
                n.demands.end_outer();
            }
        }
        Ok(out.into())
    }

    /// Whether `Self` is a type with lifetimes.
    pub(super) fn has_lifetimes(&mut self, self_ty: Option<Ty>) -> Res<bool> {
        Ok(match self_ty {
            Some(ty) => !self.places(ty)?.positions.is_empty(),
            None => false,
        })
    }

    /// Whether the supertraits of `tid` say of an associated type that it has the trait as well,
    /// `trait A: B<Name: A>`, and so of that type's associated type, and so on.
    fn implies_itself(&self, tid: TraitId) -> bool {
        /// The traits of a bound: that of the bound, and those that its constraints name.
        fn traits(s: &Sema, bound: &Bound, mod_id: usize, is_own: bool, out: &mut Vec<TraitId>) {
            let Bound::Trait(b) = bound else {
                return;
            };
            if !is_own {
                out.extend(s.resolve_trait_path(&b.path, mod_id));
            }
            for constraint in &b.assocs {
                if let AssocConstraintKind::Bounds(list) = &constraint.kind {
                    list.iter().for_each(|b| traits(s, b, mod_id, false, out));
                }
            }
        }
        let mut found = Vec::new();
        let tpl = &self.traits[tid.0 as usize];
        for (_, bound) in tpl.decl.self_bounds() {
            traits(self, bound, tpl.mod_id, true, &mut found);
        }
        let mut next = 0;
        while let Some(&id) = found.get(next) {
            next += 1;
            let tpl = &self.traits[id.0 as usize];
            let mut inner = Vec::new();
            for (_, bound) in tpl.decl.self_bounds() {
                traits(self, bound, tpl.mod_id, false, &mut inner);
            }
            inner.retain(|t| !found.contains(t));
            found.append(&mut inner);
        }
        found.contains(&tid)
    }

    /// The bound of the trait that leads back to it, also for other arguments.
    fn bound_to_itself(&self, tid: TraitId) -> Option<Span> {
        let info = &self.traits[tid.0 as usize];
        info.decl.self_bounds().find_map(|(_, bound)| match bound {
            Bound::Trait(b) => {
                let id = self.resolve_trait_path(&b.path, info.mod_id)?;
                let supers = self.collect_supertraits(id);
                supers.contains(&tid).then_some(b.span)
            }
            _ => None,
        })
    }

    /// The error for a trait that needs itself.
    pub(super) fn super_cycle(&self, tid: TraitId) -> RustError {
        let decl = &self.traits[tid.0 as usize].decl;
        let name = &decl.name;
        let message = alloc::format!("cycle detected when computing the super clauses of `{name}`");
        let span = self.bound_to_itself(tid).unwrap_or(decl.span);
        RustError::new(Phase::Sema, span, message)
    }

    pub(crate) fn trait_info(&mut self, tid: TraitId) -> Res<Rc<TraitInfo>> {
        self.query(
            |s| &mut s.defs.traits,
            tid,
            |s| s.super_cycle(tid),
            |s| {
                let tpl = &s.traits[tid.0 as usize];
                let (mod_id, decl) = (tpl.mod_id, Rc::clone(&tpl.decl));
                if s.bound_to_itself(tid).is_some() {
                    return Err(s.super_cycle(tid));
                }
                if s.implies_itself(tid) {
                    let message = alloc::format!(
                        "cycle detected when computing the implied clauses of `{}`",
                        decl.name
                    );
                    return Err(RustError::new(Phase::Sema, decl.span, message));
                }
                let scope = s.trait_scope(&decl, mod_id, Some(tid))?;
                let mut supers = Vec::new();
                let mut lower = Lower::new(s, &scope);
                let self_ty = lower.self_ty(decl.span)?;
                lower.self_bounds(self_ty, &decl, &mut supers)?;
                Ok(Rc::new(TraitInfo {
                    generics: Rc::clone(&scope.generics),
                    supers: supers.into(),
                    scope,
                }))
            },
        )
    }

    /// The supertraits of `tid`, of any depth, that declare the associated type `name`, in the
    /// parameters of `tid`, with their lifetimes if `is_noted`. These are in a binder, which has
    /// those that the bounds bind. Only the bounds that lead to one
    /// are lowered, as the arguments of a supertrait can name the associated types of another.
    pub(super) fn supers_with(
        &mut self,
        tid: TraitId,
        name: Symbol,
        is_noted: bool,
    ) -> Res<LtTraits> {
        let cycle = |s: &Self| {
            let decl = &s.traits[tid.0 as usize].decl;
            let message = alloc::format!(
                "cycle detected when computing the super traits of `{}` with associated type name \
                 `{}`",
                decl.name,
                s.tys.name(name)
            );
            RustError::new(Phase::Sema, decl.span, message)
        };
        self.query(
            |s| &mut s.defs.supers_with,
            (tid, name, is_noted),
            cycle,
            |s| s.find_supers_with(tid, name, is_noted),
        )
    }

    fn find_supers_with(&mut self, tid: TraitId, name: Symbol, is_noted: bool) -> Res<LtTraits> {
        let tpl = &self.traits[tid.0 as usize];
        let (mod_id, decl) = (tpl.mod_id, Rc::clone(&tpl.decl));
        let name = String::from(self.tys.name(name));
        let mut found: Vec<(TraitRef, Vec<Lt>)> = Vec::new();
        for (binder, bound) in decl.self_bounds() {
            if !self.leads_to(bound, mod_id, &name) {
                continue;
            }
            let scope = self.trait_scope(&decl, mod_id, Some(tid))?;
            let notes = is_noted.then(|| self.trait_notes(&decl));
            let mut lower = Lower::new(self, &scope);
            lower.notes = notes;
            lower.enter_binder(binder);
            let self_ty = lower.self_ty(decl.span)?;
            let Some((tr, lts)) = lower.trait_of_bound((self_ty, &[]), bound)? else {
                continue;
            };
            for tr in lower.declaring((&tr, &lts), &name)? {
                if !found.iter().any(|f| f.0 == tr.0) {
                    found.push(tr);
                }
            }
        }
        Ok(found.into())
    }

    fn trait_scope(
        &mut self,
        decl: &TraitDecl,
        mod_id: usize,
        tid: Option<TraitId>,
    ) -> Res<Rc<Scope>> {
        let name = self.tys.symbol("Self");
        let self_ty = self.tys.mk(TyKind::Param(0, name));
        let outer = Scope {
            mod_id,
            generics: Rc::new(Generics {
                params: alloc::vec![Param {
                    name,
                    kind: ParamKind::Type,
                    is_sized: false,
                    is_implicit: false,
                }],
                parent: 0,
            }),
            self_ty: Some(self_ty),
            ..Scope::default()
        };
        let bounds = BoundDecls {
            mod_id,
            generics: decl.generics.clone(),
            where_clause: decl.where_clause.clone(),
        };
        let mut scope = Scope::clone(&*self.extend_scope(&outer, bounds, false)?);
        scope.self_trait = tid.map(|trait_id| TraitRef {
            trait_id,
            args: scope.generics.identity(&mut self.tys).into(),
        });
        Ok(Rc::new(scope))
    }

    /// The bounds that the declaration of an associated type puts on it, and its generics.
    pub(crate) fn assoc_bounds(&mut self, tid: TraitId, name: Symbol) -> Res<Rc<[Pred]>> {
        if let Some(b) = self.defs.assoc_bounds.get(&(tid, name)) {
            return Ok(Rc::clone(b));
        }
        let info = self.trait_info(tid)?;
        let decl = Rc::clone(&self.traits[tid.0 as usize].decl);
        let mut out = Vec::new();
        for item in &decl.items {
            let TraitItem::Type {
                name: n,
                generics,
                bounds,
                where_clause,
                ..
            } = item
            else {
                continue;
            };
            if n != self.tys.name(name) {
                continue;
            }
            let decls = BoundDecls {
                mod_id: info.scope.mod_id,
                generics: generics.clone(),
                where_clause: where_clause.clone(),
            };
            let scope = self.extend_scope(&info.scope, decls, true)?;
            let args = scope.generics.identity(&mut self.tys);
            let ty = self.tys.mk(TyKind::Proj(tid, name, args.into()));
            let is_sized = self.is_sized_by_default(bounds, scope.mod_id);
            out.extend(self.sized_bound(ty).filter(|_| is_sized));
            Lower::new(self, &scope).bounds((ty, &[]), bounds, &mut out)?;
        }
        let out: Rc<[Pred]> = out.into();
        self.defs.assoc_bounds.insert((tid, name), Rc::clone(&out));
        Ok(out)
    }

    fn impl_info(&mut self, mod_id: usize, block: &ImplBlock) -> Res<Rc<ImplInfo>> {
        let tid = match &block.trait_path {
            Some((path, _)) => {
                let scope = Scope {
                    mod_id,
                    ..Scope::default()
                };
                Some(Lower::new(self, &Rc::new(scope)).trait_id(path, block.trait_span)?)
            }
            None => None,
        };
        let bounds = BoundDecls {
            mod_id,
            generics: block.generics.clone(),
            where_clause: block.where_clause.clone(),
        };
        let scope = self.extend_scope(&Scope::default(), bounds, false)?;
        let mut lower = Lower::new(self, &scope);
        let self_ty = lower.ty(&block.target)?;
        let mut allocators = lower.allocators;
        let mut scope = Scope::clone(&*scope);
        scope.self_ty = Some(self_ty);
        if let (Some(trait_id), Some((_, args))) = (tid, &block.trait_path) {
            let mut lower = Lower::new(self, &Rc::new(scope.clone()));
            if lower.check_notation(trait_id, block.trait_span).is_err() {
                let name = &lower.sema.traits[trait_id.0 as usize].decl.name;
                let message = alloc::format!("manual implementations of `{name}` are experimental");
                return Err(RustError::new(Phase::Sema, block.trait_span, message));
            }
            let given = Given::new(args, block.trait_span);
            let args = lower.trait_args(trait_id, (self_ty, &[]), given);
            let args = args.map_err(|e| e.or_at(block.trait_span))?;
            allocators.append(&mut lower.allocators);
            scope.self_trait = Some(TraitRef { trait_id, args });
        }
        scope.generics = self.with_allocators(&scope.generics, &allocators);
        let scope = Rc::new(scope);
        let preds = with_own_trait(self.preds_of(&scope)?, block, &scope);
        Ok(Rc::new(ImplInfo {
            generics: Rc::clone(&scope.generics),
            trait_ref: scope.self_trait.clone(),
            self_ty,
            preds,
            scope,
        }))
    }

    /// The generics of an impl or a function whose header names `allocators`.
    fn with_allocators(&self, generics: &Rc<Generics>, allocators: &[Ty]) -> Rc<Generics> {
        let mut out = Rc::clone(generics);
        for &ty in allocators {
            if let TyKind::Param(i, _) = *self.tys.kind(ty) {
                Rc::make_mut(&mut out).params[i as usize].kind = ParamKind::Allocator;
            }
        }
        out
    }

    /// The header of the trait impl `idx`.
    pub(crate) fn trait_impl(&mut self, idx: usize) -> Res<Rc<ImplInfo>> {
        let tpl = &self.trait_impls[idx];
        let (mod_id, block) = (tpl.mod_id, Rc::clone(&tpl.block));
        self.query(
            |s| &mut s.defs.trait_impls,
            idx,
            |_| impl_cycle(&block),
            |s| s.impl_info(mod_id, &block),
        )
    }

    /// The header of the inherent impl `idx`.
    pub(crate) fn inherent_impl(&mut self, idx: usize) -> Res<Rc<ImplInfo>> {
        let tpl = &self.generic_impls[idx];
        let (mod_id, block) = (tpl.mod_id, Rc::clone(&tpl.block));
        self.query(
            |s| &mut s.defs.inherent_impls,
            idx,
            |_| impl_cycle(&block),
            |s| s.impl_info(mod_id, &block),
        )
    }

    /// The type that the trait impl `idx` gives `name`, in the parameters of the impl followed
    /// by those of the associated type; or the trait's default in those of the trait.
    pub(crate) fn impl_assoc(&mut self, idx: usize, name: Symbol) -> Option<Ty> {
        if let Some(t) = self.defs.impl_assocs.get(&(idx, name)) {
            return *t;
        }
        let ty = self.make_impl_assoc(idx, name);
        self.defs.impl_assocs.insert((idx, name), ty);
        ty
    }

    fn make_impl_assoc(&mut self, idx: usize, name: Symbol) -> Option<Ty> {
        let info = self.trait_impl(idx).ok()?;
        let block = Rc::clone(&self.trait_impls[idx].block);
        let is_it = |it: &Item| match &it.kind {
            ItemKind::TypeAlias(a) => a.name == self.tys.name(name),
            _ => false,
        };
        if let Some(k) = block.items.iter().position(is_it) {
            let def = self.def_id(Def::ImplItem(idx, k as u32));
            return Some(self.def_info(def).ok()?.sig.ret);
        }
        let trait_ref = info.trait_ref.clone()?;
        let decl = Rc::clone(&self.traits[trait_ref.trait_id.0 as usize].decl);
        let (generics, default) = decl.items.iter().find_map(|it| match it {
            TraitItem::Type {
                name: n,
                generics,
                default,
                ..
            } if n == self.tys.name(name) => Some((generics.clone(), default.as_ref()?)),
            _ => None,
        })?;
        let tr = self.trait_info(trait_ref.trait_id).ok()?;
        let bounds = BoundDecls {
            mod_id: tr.scope.mod_id,
            generics,
            where_clause: WhereClause::default(),
        };
        let scope = self.extend_scope(&tr.scope, bounds, true).ok()?;
        let ty = Lower::new(self, &scope).ty(default).ok()?;
        // The parameters of the type itself follow those of the impl.
        let own = scope.generics.params[scope.generics.parent..].to_vec();
        let mut args = trait_ref.args.to_vec();
        let first = info.generics.params.len() as u32;
        for (i, p) in (first..).zip(own) {
            args.push(p.as_arg(i, &mut self.tys));
        }
        Some(self.tys.subst(ty, &args))
    }

    pub(crate) fn head_of(&self, ty: Ty) -> Option<Head> {
        Some(match self.tys.kind(ty) {
            TyKind::Never
            | TyKind::Bool
            | TyKind::Char
            | TyKind::Int(_)
            | TyKind::Float(_)
            | TyKind::Str => Head::Scalar(ty),
            TyKind::Adt(id, _) => Head::Adt(*id),
            TyKind::Slice(_) => Head::Slice,
            TyKind::Array(..) => Head::Array,
            TyKind::Ptr(m, _) => Head::Ptr(*m),
            TyKind::Ref(m, _) => Head::Ref(*m),
            TyKind::Tuple(ts) => Head::Tuple(ts.len()),
            TyKind::FnPtr(_) => Head::FnPtr,
            TyKind::Dyn(d) => match &d.principal {
                Principal::Trait(t, _) => Head::Dyn(Some(*t)),
                _ => Head::Dyn(None),
            },
            _ => return None,
        })
    }

    /// The impls of `tid` for any type, and the others in groups by the head of `Self`.
    pub(super) fn impls_by_head(&mut self, tid: TraitId) -> (Vec<usize>, Vec<Vec<usize>>) {
        self.impls_for(tid, None, false);
        match self.defs.by_trait.get(&tid) {
            Some(impls) => (
                impls.blanket.clone(),
                impls.heads.values().cloned().collect(),
            ),
            None => Default::default(),
        }
    }

    /// The negative impls of `tid`, unless that is an auto trait.
    pub(super) fn negative_impls(&mut self, tid: TraitId) -> Vec<usize> {
        self.impls_for(tid, None, false);
        let impls = self.defs.by_trait.get(&tid);
        impls.map_or_else(Vec::new, |impls| impls.negative.clone())
    }

    /// The impls of `tid` whose `Self` can be a type with the head `head`, or a literal of open
    /// type.
    pub(crate) fn impls_for(
        &mut self,
        tid: TraitId,
        head: Option<Head>,
        is_literal: bool,
    ) -> Vec<usize> {
        while self.defs.by_trait_len < self.trait_impls.len() {
            let idx = self.defs.by_trait_len;
            self.defs.by_trait_len += 1;
            let tpl = &self.trait_impls[idx];
            // A negative impl counts for an auto trait, which holds without an impl.
            let is_left_out = |tid: TraitId| {
                let is_auto = self.traits[tid.0 as usize].decl.is_auto;
                tpl.block.is_negative && !is_auto
            };
            let Some(tid) = tpl.trait_id else {
                continue;
            };
            if is_left_out(tid) {
                let impls = self.defs.by_trait.entry(tid).or_default();
                impls.negative.push(idx);
                continue;
            }
            let Ok(info) = self.trait_impl(idx) else {
                continue;
            };
            // An impl for `F: FnPtr` is one for function pointers.
            let fn_ptr = self.lang().fn_ptr;
            let is_fn_ptr = |p: &Pred| match p {
                Pred::Trait(t) => Some(t.trait_id) == fn_ptr && t.self_ty() == info.self_ty,
                _ => false,
            };
            let head = match self.head_of(info.self_ty) {
                None if info.preds.iter().any(is_fn_ptr) => Some(Head::FnPtr),
                head => head,
            };
            let impls = self.defs.by_trait.entry(tid).or_default();
            match head {
                Some(h) => impls.heads.entry(h).or_default().push(idx),
                None => impls.blanket.push(idx),
            }
        }
        let Some(TraitImpls { blanket, heads, .. }) = self.defs.by_trait.get(&tid) else {
            return Vec::new();
        };
        let mut out = match head {
            Some(h) => heads.get(&h).cloned().unwrap_or_default(),
            None if is_literal => {
                let scalars = heads.iter().filter(|(h, _)| matches!(h, Head::Scalar(_)));
                scalars.flat_map(|(_, l)| l).copied().collect()
            }
            None => Vec::new(),
        };
        out.extend(blanket);
        out.sort_unstable();
        out
    }

    /// The inherent impls for types with the head `head` that declare `name`, with the index of
    /// the item.
    pub(crate) fn inherent_items(&mut self, head: Head, name: &str) -> Vec<(usize, u32)> {
        for idx in self.defs.by_item_len..self.generic_impls.len() {
            let block = Rc::clone(&self.generic_impls[idx].block);
            for (i, it) in block.items.iter().enumerate() {
                let name = match &it.kind {
                    ItemKind::Fn(f) => &f.name,
                    ItemKind::Const(c) => &c.name,
                    _ => continue,
                };
                let named = self.defs.by_item.entry(name.clone()).or_default();
                named.unread.push((idx, i as u32));
            }
        }
        self.defs.by_item_len = self.generic_impls.len();
        let Some(named) = self.defs.by_item.get(name) else {
            return Vec::new();
        };
        if !named.unread.is_empty() {
            // An impl whose header is being read now, or is wrong, stays among them.
            let (mut read, mut unread) = (Vec::new(), Vec::new());
            for item in named.unread.clone() {
                match self.inherent_impl(item.0) {
                    Ok(imp) => read.extend(self.head_of(imp.self_ty).map(|head| (head, item))),
                    Err(_) => unread.push(item),
                }
            }
            let named = self.defs.by_item.entry(name.into()).or_default();
            named.unread = unread;
            for (head, item) in read {
                let items = named.by_head.entry(head).or_default();
                if let Err(at) = items.binary_search(&item) {
                    items.insert(at, item);
                }
            }
        }
        let named = self.defs.by_item.get(name);
        let items = named.and_then(|named| named.by_head.get(&head));
        items.cloned().unwrap_or_default()
    }

    /// The type of the alias `gid` in its parameters.
    pub(crate) fn alias(&mut self, gid: GenericTypeId) -> Res<Ty> {
        let def = self.def_id(Def::Alias(gid));
        Ok(self.def_info(def)?.sig.ret)
    }

    /// Where the defaults of the parameters of the item mean something.
    pub(super) fn scope_of_defaults(&mut self, item: Defaulted) -> Res<Rc<Scope>> {
        match item {
            Defaulted::Type(gid) => self.type_scope(gid),
            Defaulted::Trait(tid) => Ok(Rc::clone(&self.trait_info(tid)?.scope)),
        }
    }

    pub(super) fn type_scope(&mut self, gid: GenericTypeId) -> Res<Rc<Scope>> {
        let decl = Rc::clone(&self.generic_types[gid.0 as usize]);
        self.decl_scope(AdtId::Generic(gid), &decl)
    }

    pub(crate) fn decl_scope(&mut self, id: AdtId, decl: &GenericTypeTemplate) -> Res<Rc<Scope>> {
        let bounds = BoundDecls {
            mod_id: decl.mod_id,
            generics: decl.generics.clone(),
            where_clause: match &decl.kind {
                GenericTypeKind::Adt { where_clause, .. }
                | GenericTypeKind::Alias { where_clause, .. } => where_clause.clone(),
                GenericTypeKind::Foreign => WhereClause::default(),
            },
        };
        let scope = self.extend_scope(&Scope::default(), bounds, false)?;
        if matches!(decl.kind, GenericTypeKind::Alias { .. }) {
            return Ok(scope);
        }
        let mut scope = Scope::clone(&*scope);
        let args = scope.generics.identity(&mut self.tys);
        scope.self_ty = Some(self.tys.adt(id, args));
        Ok(Rc::new(scope))
    }

    pub(crate) fn adt_info(&mut self, id: AdtId) -> Res<Rc<AdtInfo>> {
        let decl = self.adt_decl(id)?;
        let cycle = |_: &Self| {
            let message = alloc::format!(
                "cycle detected when computing the fields of `{}`",
                decl.name
            );
            RustError::new(Phase::Sema, decl.span, message)
        };
        let make = |s: &mut Self| s.declared_adt(id, &decl).map(Rc::new);
        self.query(|s| &mut s.defs.adts, id, cycle, make)
    }

    /// What the declaration of a type demands of its arguments.
    pub(crate) fn adt_preds(&mut self, id: AdtId) -> Res<Rc<[Pred]>> {
        if let Some(p) = self.defs.adt_preds.get(&id) {
            return Ok(Rc::clone(p));
        }
        let decl = self.adt_decl(id)?;
        let scope = self.decl_scope(id, &decl)?;
        let preds = self.preds_of(&scope)?;
        self.defs.adt_preds.insert(id, Rc::clone(&preds));
        Ok(preds)
    }

    pub(crate) fn adt_decl(&self, id: AdtId) -> Res<Rc<GenericTypeTemplate>> {
        let decl = match id {
            AdtId::Generic(gid) => Some(&self.generic_types[gid.0 as usize]),
            AdtId::Plain(tid) => self.plain_types.get(&tid),
        };
        decl.cloned().ok_or_else(no_item)
    }

    pub(crate) fn is_packed_adt(&self, id: AdtId) -> bool {
        self.adt_decl(id).is_ok_and(|d| d.repr.packed.is_some())
    }

    fn declared_adt(&mut self, id: AdtId, decl: &GenericTypeTemplate) -> Res<AdtInfo> {
        let scope = self.decl_scope(id, decl)?;
        let kind = match &decl.kind {
            GenericTypeKind::Adt {
                body: AdtBody::Struct(_),
                ..
            } => AdtKind::Struct,
            GenericTypeKind::Adt {
                body: AdtBody::Union(_),
                ..
            } => AdtKind::Union,
            GenericTypeKind::Adt {
                body: AdtBody::Enum(_),
                ..
            } => AdtKind::Enum,
            GenericTypeKind::Foreign => AdtKind::Foreign,
            GenericTypeKind::Alias { .. } => return Err(no_item()),
        };
        let is_open = self.non_exhaustive.contains(&id);
        let mut variants = Vec::new();
        for v in decl.variants() {
            let mut fields = Vec::with_capacity(v.fields.len());
            for f in v.fields {
                fields.push(FieldInfo {
                    ty: Lower::new(self, &scope).ty(f.ty)?,
                    name: self.tys.symbol(&f.name),
                    vis: match kind {
                        AdtKind::Enum => Vis::Pub,
                        _ => f.vis,
                    },
                    has_default: f.default.is_some(),
                });
            }
            variants.push(VariantInfo {
                name: self.tys.symbol(v.name),
                ctor: v.ctor,
                fields,
                is_open: match kind {
                    AdtKind::Enum => has_attr(v.attrs, "non_exhaustive"),
                    _ => is_open,
                },
            });
        }
        Ok(AdtInfo {
            kind,
            mod_id: decl.mod_id,
            generics: Rc::clone(&scope.generics),
            variants,
            is_open,
        })
    }
}

impl Scope {
    /// The number of the generic parameter that the name means.
    pub fn find_param(&self, name: Symbol) -> Option<usize> {
        let mut params = self.generics.params.iter();
        let i = params.rposition(|p| p.name == name)?;
        (!self.hidden.contains(&i)).then_some(i)
    }

    /// The scope of the default of the generic parameter with the number `i`.
    pub fn of_default(&self, i: usize) -> Self {
        let mut scope = self.clone();
        scope.default_of = Some(i);
        scope
    }

    /// Why the generic parameter with the number `i` cannot be used here.
    pub fn bar(&self, i: usize) -> Option<&'static str> {
        match self.default_of {
            Some(own) if i >= own => Some(
                "generic parameter defaults cannot reference parameters before they are declared",
            ),
            _ => self.barred,
        }
    }

    /// Whether `Self` is the parameter of a trait declaration.
    pub fn self_is_param(&self, table: &TyTable) -> bool {
        let is_self = |t| matches!(table.kind(t), TyKind::Param(0, n) if table.name(*n) == "Self");
        self.self_trait.is_some() && self.self_ty.is_some_and(is_self)
    }
}

impl FnPred {
    pub fn into_pred(self) -> Pred {
        Pred::Fn(Box::new(self))
    }
}
