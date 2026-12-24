//! What the checker knows about items: generics, signatures, fields, and bounds. Each is
//! lowered once, with the parameters of the item abstract, and instantiated by substitution.

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use hashbrown::HashMap;

use super::super::builtin_methods::BuiltinClass;
use super::super::generics::{GenericFnId, GenericTypeId, GenericTypeKind, MonoArg};
use super::super::{ExternFnId, FnId, Sema, TraitId};
use super::capture::Capture;
use super::instance::Instances;
use super::lower::Lower;
use super::select::Lang;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::RustError;
use crate::rust::span::Span;
use crate::rust::types::{TypeId, TypeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct DefId(pub u32);

/// Something that a path or a method call can name as a function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Def {
    /// A function without type parameters.
    Fn(FnId),
    Extern(ExternFnId),
    Free(GenericFnId),
    /// An item of the generic inherent impl with this index.
    Inherent(usize, u32),
    /// An item of the trait impl with this index, with the signature that the impl writes.
    ImplMethod(usize, u32),
    Trait(TraitId, u32),
    /// A method of a primitive type that the compiler implements.
    Builtin(BuiltinClass, u32),
    /// The constructor of a struct or of the variant with this index.
    Ctor(AdtId, u32),
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Param {
    pub name: Symbol,
    /// The type of a constant parameter.
    pub konst: Option<Ty>,
    pub is_sized: bool,
}

/// The parameters of an item, after those of the impl or trait that contains it.
#[derive(Debug, Default)]
pub(crate) struct Generics {
    pub params: Vec<Param>,
    pub parent: usize,
}

impl Generics {
    pub fn identity(&self, table: &mut TyTable) -> Vec<Arg> {
        let arg = |(i, p): (usize, &Param)| match p.konst {
            Some(_) => Arg::Const(Const::Param(i as u32, p.name)),
            None => Arg::Ty(table.mk(TyKind::Param(i as u32, p.name))),
        };
        self.params.iter().enumerate().map(arg).collect()
    }
}

/// The bounds that one declaration writes, and the module that they are in.
#[derive(Debug, Clone)]
pub(crate) struct BoundDecls {
    pub mod_id: usize,
    pub generics: Vec<GenericParam>,
    pub where_bounds: WhereBounds,
}

/// What the names in a type refer to.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scope {
    pub mod_id: usize,
    pub generics: Rc<Generics>,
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
    pub is_c_abi: bool,
    pub is_variadic: bool,
}

#[derive(Debug)]
pub(crate) struct DefInfo {
    pub name: String,
    pub generics: Rc<Generics>,
    pub sig: Sig,
    pub preds: Rc<[Pred]>,
    /// The bounds of each `impl Trait` in the return type.
    pub opaques: Vec<Rc<[Pred]>>,
    pub scope: Rc<Scope>,
    pub vis: (Vis, usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CtorKind {
    Unit,
    Tuple,
    Named,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct FieldInfo {
    pub name: Symbol,
    pub ty: Ty,
    pub vis: Vis,
}

#[derive(Debug, Clone)]
pub(crate) struct VariantInfo {
    pub name: Symbol,
    pub ctor: CtorKind,
    pub fields: Vec<FieldInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AdtKind {
    Struct,
    Union,
    Enum,
}

#[derive(Debug)]
pub(crate) struct AdtInfo {
    pub kind: AdtKind,
    pub mod_id: usize,
    pub generics: Rc<Generics>,
    pub variants: Vec<VariantInfo>,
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

/// A closure or an `async` block of a checked body, in the parameters of its function.
#[derive(Debug, Clone)]
pub(crate) struct ClosureDef {
    pub params: Vec<Ty>,
    /// The result, or the output of an `async` block.
    pub ret: Ty,
    pub kind: FnKind,
    pub captures: Rc<[Capture]>,
    /// The function whose body contains the closure.
    pub owner: Option<DefId>,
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
    FnPtr(usize),
    Dyn(Option<TraitId>),
}

#[derive(Default)]
pub(crate) struct DefTable {
    defs: Vec<Def>,
    ids: HashMap<Def, DefId>,
    infos: HashMap<DefId, Rc<DefInfo>>,
    adts: HashMap<AdtId, Rc<AdtInfo>>,
    traits: HashMap<TraitId, Rc<TraitInfo>>,
    trait_impls: HashMap<usize, Option<Rc<ImplInfo>>>,
    inherent_impls: HashMap<usize, Option<Rc<ImplInfo>>>,
    aliases: HashMap<GenericTypeId, (Rc<Generics>, Ty)>,
    impl_assocs: HashMap<(usize, Symbol), Option<Ty>>,
    assoc_bounds: HashMap<(TraitId, Symbol), Rc<[Pred]>>,
    /// The impls of a trait. The impls of other types, by the head of `Self`.
    by_trait: HashMap<TraitId, (Vec<usize>, HashMap<Head, Vec<usize>>)>,
    by_trait_len: usize,
    /// The inherent impls with a function or constant of this name.
    by_item: HashMap<String, Vec<(usize, u32)>>,
    by_item_len: usize,
    pub(crate) from_ids: HashMap<TypeId, Ty>,
    pub(crate) to_ids: HashMap<Ty, TypeId>,
    /// The closures and coroutines, by their ids.
    pub(crate) closures: HashMap<u32, Rc<ClosureDef>>,
    /// The next id of a closure or a coroutine.
    pub(super) next_local: u32,
    /// The types that the `impl Trait` types of signatures stand for.
    pub(super) hidden: HashMap<DefId, Rc<[Ty]>>,
    pub(super) lang: Option<Rc<Lang>>,
    pub(crate) instances: Instances,
}

pub(crate) type Res<T> = Result<T, RustError>;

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
                is_c_abi: f.is_c_abi,
                is_variadic: f.is_variadic,
            })),
            TypeKind::DynTrait(d) => {
                let principal = match d.fn_sig {
                    Some((params, ret)) => {
                        let kind = match d.name.rsplit("::").next() {
                            Some("Fn") => FnKind::Fn,
                            Some("FnOnce") => FnKind::FnOnce,
                            _ => FnKind::FnMut,
                        };
                        let params = params.iter().map(|&p| self.ty_of(p)).collect();
                        Principal::Fn(kind, params, self.ty_of(ret))
                    }
                    None if d.trait_id < self.traits.len() => {
                        let args = d.type_args.iter().map(|&t| Arg::Ty(self.ty_of(t)));
                        Principal::Trait(TraitId(d.trait_id as u32), args.collect())
                    }
                    None => Principal::None,
                };
                let assocs = d.assoc_bindings.iter();
                let assocs = assocs.map(|(n, t)| (self.tys.symbol(n), self.ty_of(*t)));
                TyKind::Dyn(Rc::new(DynTy {
                    assocs: assocs.collect(),
                    principal,
                }))
            }
        };
        let ty = self.tys.mk(kind);
        self.defs.from_ids.insert(id, ty);
        ty
    }

    pub(crate) fn args_of(&mut self, args: &[MonoArg]) -> Vec<Arg> {
        args.iter()
            .map(|a| match a {
                MonoArg::Type(t) => Arg::Ty(self.ty_of(*t)),
                MonoArg::Const(v) => Arg::Const(Const::Value(*v)),
            })
            .collect()
    }

    /// The type of the type table for one without parameters and without unnamed types.
    pub(crate) fn type_id_of(&mut self, ty: Ty) -> Res<TypeId> {
        use crate::rust::types::*;
        if let Some(&id) = self.defs.to_ids.get(&ty) {
            return Ok(id);
        }
        let not_concrete = |s: &Self| Err(s.type_error("the type is not concrete", ty));
        let id = match self.tys.kind(ty).clone() {
            TyKind::Never => TY_NEVER,
            TyKind::Bool => TY_BOOL,
            TyKind::Char => TY_CHAR,
            TyKind::Int(k) => self.types.int_type(k),
            TyKind::Float(FloatKind::F32) => TY_F32,
            TyKind::Float(FloatKind::F64) => TY_F64,
            TyKind::Str => TY_STR,
            TyKind::Slice(t) => {
                let t = self.type_id_of(t)?;
                self.types.intern_slice(t)
            }
            TyKind::Array(t, Const::Value(n)) => {
                let t = self.type_id_of(t)?;
                self.types.intern_array(t, n as u64)
            }
            TyKind::Ptr(m, t) => {
                let t = self.type_id_of(t)?;
                self.types.intern_ptr(m, t)
            }
            TyKind::Ref(m, t) => {
                let t = self.type_id_of(t)?;
                self.types.intern_ref(m, t)
            }
            TyKind::Tuple(ts) if ts.is_empty() => TY_UNIT,
            TyKind::Tuple(ts) => {
                let ts = self.type_ids_of(&ts)?;
                self.types.intern_tuple(ts)
            }
            TyKind::FnPtr(f) => {
                let f = FnPtrType {
                    params: self.type_ids_of(&f.params)?,
                    ret: self.type_id_of(f.ret)?,
                    is_c_abi: f.is_c_abi,
                    is_variadic: f.is_variadic,
                };
                self.types.intern_fn_ptr(f)
            }
            TyKind::Adt(AdtId::Plain(id), _) => id,
            TyKind::Adt(AdtId::Generic(gid), args) => {
                let args = self.mono_args_of(&args)?;
                match crate::rust::next() {
                    true => self.adt_instance(gid, args)?,
                    false => self.instantiate_generic_type_mono(gid, args, Span::DUMMY)?,
                }
            }
            TyKind::FnDef(..) | TyKind::Closure(..) | TyKind::Coroutine(..)
                if !self
                    .tys
                    .has(ty, HAS_VAR | HAS_PARAM | HAS_PROJ | HAS_OPAQUE) =>
            {
                self.unnamed_type(ty)?
            }
            TyKind::Dyn(d) => {
                let (trait_id, name, type_args, fn_sig) = match &d.principal {
                    Principal::Trait(t, args) => {
                        let types: Vec<Ty> = args.iter().filter_map(Arg::ty).collect();
                        let name = self.traits[t.0 as usize].decl.name.clone();
                        (t.0 as usize, name, self.type_ids_of(&types)?, None)
                    }
                    Principal::Fn(k, params, ret) => {
                        let sig = (self.type_ids_of(params)?, self.type_id_of(*ret)?);
                        (
                            usize::MAX,
                            String::from(k.trait_name()),
                            Vec::new(),
                            Some(sig),
                        )
                    }
                    Principal::None => return not_concrete(self),
                };
                let mut assoc_bindings = Vec::with_capacity(d.assocs.len());
                for (n, t) in &d.assocs {
                    let t = self.type_id_of(*t)?;
                    assoc_bindings.push((String::from(self.tys.name(*n)), t));
                }
                self.types.intern_dyn_trait(DynTraitType {
                    trait_id,
                    name,
                    type_args,
                    assoc_bindings,
                    fn_sig,
                })
            }
            _ => return not_concrete(self),
        };
        self.defs.to_ids.insert(ty, id);
        Ok(id)
    }

    fn type_ids_of(&mut self, ts: &[Ty]) -> Res<Vec<TypeId>> {
        ts.iter().map(|&t| self.type_id_of(t)).collect()
    }

    pub(crate) fn mono_args_of(&mut self, args: &[Arg]) -> Res<Vec<MonoArg>> {
        args.iter()
            .map(|a| match a {
                Arg::Ty(t) => Ok(MonoArg::Type(self.type_id_of(*t)?)),
                Arg::Const(Const::Value(v)) => Ok(MonoArg::Const(*v)),
                Arg::Const(_) => {
                    Err(self.type_error("the constant is not evaluated", self.tys.error))
                }
            })
            .collect()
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
        for gp in &decls.generics {
            let (name, konst, is_sized) = match gp {
                GenericParam::Type(p) => {
                    let may_be_unsized = p.may_be_unsized(&decls.where_bounds.traits);
                    (&p.name, None, !may_be_unsized)
                }
                GenericParam::Const(p) => (&p.name, Some(&p.ty), true),
            };
            let name = self.tys.symbol(name);
            let konst = match konst {
                Some(te) => Some(Lower::new(self, &Rc::new(scope.clone())).ty(te)?),
                None => None,
            };
            params.push(Param {
                name,
                konst,
                is_sized,
            });
        }
        scope.generics = Rc::new(Generics { params, parent });
        scope.bounds.push(Rc::new(decls));
        Ok(Rc::new(scope))
    }

    pub(crate) fn def_info(&mut self, id: DefId) -> Res<Rc<DefInfo>> {
        if let Some(d) = self.defs.infos.get(&id) {
            return Ok(Rc::clone(d));
        }
        let info = Rc::new(self.make_def_info(id)?);
        self.defs.infos.insert(id, Rc::clone(&info));
        Ok(info)
    }

    fn make_def_info(&mut self, id: DefId) -> Res<DefInfo> {
        match self.def(id) {
            Def::Fn(fid) => {
                let sig = self.fn_sigs[fid.0 as usize].clone();
                let vis = self.inherent_method_vis.get(&fid).copied();
                if let Some((mod_id, _, self_ty, decl)) = self.rpit_decls.get(&fid).cloned() {
                    let scope = Scope {
                        mod_id,
                        self_ty: self_ty.map(|t| self.ty_of(t)),
                        ..Scope::default()
                    };
                    return self.decl_info(id, &decl, &scope, mod_id, vis);
                }
                Ok(DefInfo {
                    name: sig.name,
                    generics: Rc::default(),
                    sig: Sig {
                        params: sig.params.iter().map(|&p| self.ty_of(p)).collect(),
                        ret: self.ty_of(sig.ret),
                        has_self: sig.self_param.is_some(),
                        is_c_abi: sig.is_c_abi,
                        is_variadic: false,
                    },
                    preds: Rc::new([]),
                    opaques: Vec::new(),
                    scope: Rc::default(),
                    vis: vis.unwrap_or((Vis::Pub, 0)),
                })
            }
            Def::Extern(eid) => {
                let sig = self.extern_fns[eid.0 as usize].clone();
                Ok(DefInfo {
                    name: sig.name,
                    generics: Rc::default(),
                    sig: Sig {
                        params: sig.params.iter().map(|&p| self.ty_of(p)).collect(),
                        ret: self.ty_of(sig.ret),
                        has_self: false,
                        is_c_abi: true,
                        is_variadic: sig.is_variadic,
                    },
                    preds: Rc::new([]),
                    opaques: Vec::new(),
                    scope: Rc::default(),
                    vis: (Vis::Pub, 0),
                })
            }
            Def::Free(gfid) => {
                let tpl = self.generic_fns[gfid.0 as usize].clone();
                self.decl_info(id, &tpl.decl, &Scope::default(), tpl.mod_id, None)
            }
            Def::Inherent(idx, item) => {
                let imp = self.inherent_impl(idx).ok_or_else(|| self.bad_impl())?;
                let tpl = &self.generic_impls[idx];
                let (mod_id, block) = (tpl.mod_id, Rc::clone(&tpl.block));
                let it = &block.items[item as usize];
                let ItemKind::Fn(decl) = &it.kind else {
                    return Err(self.bad_impl());
                };
                let vis = Some((it.vis, mod_id));
                self.decl_info(id, decl, &imp.scope, mod_id, vis)
            }
            Def::ImplMethod(idx, item) => {
                let imp = self.trait_impl(idx).ok_or_else(|| self.bad_impl())?;
                let tpl = &self.trait_impls[idx];
                let (mod_id, block) = (tpl.mod_id, Rc::clone(&tpl.block));
                let ItemKind::Fn(decl) = &block.items[item as usize].kind else {
                    return Err(self.bad_impl());
                };
                self.decl_info(id, decl, &imp.scope, mod_id, None)
            }
            Def::Trait(tid, item) => {
                let tr = self.trait_info(tid)?;
                let tpl = &self.traits[tid.0 as usize];
                let (mod_id, decl) = (tpl.mod_id, Rc::clone(&tpl.decl));
                let TraitItem::Fn(decl) = &decl.items[item as usize] else {
                    return Err(self.bad_impl());
                };
                self.decl_info(id, decl, &tr.scope, mod_id, None)
            }
            Def::Builtin(class, item) => {
                let (decl, mod_id) = (self.builtin_decl(class), self.core_mod_id.unwrap_or(0));
                let scope = self.trait_scope(&decl, mod_id, None)?;
                let TraitItem::Fn(f) = &decl.items[item as usize] else {
                    return Err(self.bad_impl());
                };
                self.decl_info(id, f, &scope, mod_id, None)
            }
            Def::Ctor(adt, variant) => {
                let info = self.adt_info(adt)?;
                let v = &info.variants[variant as usize];
                let args = info.generics.identity(&mut self.tys);
                Ok(DefInfo {
                    name: String::from(self.tys.name(v.name)),
                    generics: Rc::clone(&info.generics),
                    sig: Sig {
                        params: v.fields.iter().map(|f| f.ty).collect(),
                        ret: self.tys.adt(adt, args),
                        has_self: false,
                        is_c_abi: false,
                        is_variadic: false,
                    },
                    preds: Rc::new([]),
                    opaques: Vec::new(),
                    scope: Rc::default(),
                    vis: (Vis::Pub, 0),
                })
            }
        }
    }

    fn bad_impl(&self) -> RustError {
        self.type_error("the item cannot be resolved", self.tys.error)
    }

    fn decl_info(
        &mut self,
        id: DefId,
        decl: &FnDecl,
        outer: &Scope,
        mod_id: usize,
        vis: Option<(Vis, usize)>,
    ) -> Res<DefInfo> {
        let scope = self.fn_scope(decl, outer, mod_id)?;
        let mut lower = Lower::new(self, &scope);
        let mut params = Vec::with_capacity(decl.params.len());
        let mut has_self = false;
        for p in &decl.params {
            params.push(match p {
                FnParam::SelfParam {
                    is_ref,
                    is_mut,
                    span,
                } => {
                    has_self = true;
                    let self_ty = lower.self_ty(*span)?;
                    if *is_ref {
                        lower.sema.tys.reference(*is_mut, self_ty)
                    } else {
                        self_ty
                    }
                }
                FnParam::Typed { pat, ty, .. } => {
                    let first = params.is_empty();
                    has_self |=
                        first && matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self");
                    lower.ty(ty)?
                }
            });
        }
        lower.opaque_of = Some(id);
        let ret = match &decl.ret {
            Some(te) => lower.ty(te)?,
            None => lower.sema.tys.unit,
        };
        let opaques = core::mem::take(&mut lower.opaques);
        let preds = self.preds_of(&scope)?;
        Ok(DefInfo {
            name: decl.name.clone(),
            generics: Rc::clone(&scope.generics),
            sig: Sig {
                params,
                ret,
                has_self,
                is_c_abi: is_c_abi(decl.abi.as_deref()),
                is_variadic: decl.is_variadic,
            },
            preds,
            opaques,
            scope,
            vis: vis.unwrap_or((Vis::Pub, 0)),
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
            where_bounds: WhereBounds {
                assocs: decl.where_assoc_bounds.clone(),
                traits: decl.where_trait_bounds.clone(),
            },
        };
        self.extend_scope(outer, bounds, true)
    }

    /// The bounds that the declarations of `scope` write.
    pub(crate) fn preds_of(&mut self, scope: &Rc<Scope>) -> Res<Rc<[Pred]>> {
        let mut out = Vec::new();
        if let (Some(tr), true) = (&scope.self_trait, scope.self_is_param(&self.tys)) {
            out.push(Pred::Trait(tr.clone()));
        }
        for decls in scope.bounds.clone() {
            let mut at = Scope::clone(scope);
            at.mod_id = decls.mod_id;
            let mut lower = Lower::new(self, &Rc::new(at));
            for gp in &decls.generics {
                if let GenericParam::Type(p) = gp {
                    let ty = lower.param(&p.name, p.span)?;
                    lower.param_bounds(ty, p, &mut out)?;
                }
            }
            lower.where_bounds(&decls.where_bounds, &mut out)?;
        }
        Ok(out.into())
    }

    pub(crate) fn trait_info(&mut self, tid: TraitId) -> Res<Rc<TraitInfo>> {
        if let Some(t) = self.defs.traits.get(&tid) {
            return Ok(Rc::clone(t));
        }
        let tpl = &self.traits[tid.0 as usize];
        let (mod_id, decl) = (tpl.mod_id, Rc::clone(&tpl.decl));
        let scope = self.trait_scope(&decl, mod_id, Some(tid))?;
        let mut supers = Vec::new();
        let mut lower = Lower::new(self, &scope);
        let self_ty = lower.self_ty(decl.span)?;
        lower.bounds(
            self_ty,
            decl.supertrait_fn_bound.as_ref(),
            &decl.supertraits,
            &decl.supertrait_bound_args,
            &decl.supertrait_assocs,
            &mut supers,
        )?;
        let info = Rc::new(TraitInfo {
            generics: Rc::clone(&scope.generics),
            supers: supers.into(),
            scope,
        });
        self.defs.traits.insert(tid, Rc::clone(&info));
        Ok(info)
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
                    konst: None,
                    is_sized: false,
                }],
                parent: 0,
            }),
            self_ty: Some(self_ty),
            ..Scope::default()
        };
        let bounds = BoundDecls {
            mod_id,
            generics: decl.generics.clone(),
            where_bounds: decl.where_bounds.clone(),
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
                fn_bound,
                trait_bound_args,
                assoc_bounds,
                ..
            } = item
            else {
                continue;
            };
            if n != self.tys.name(name) {
                continue;
            }
            let bounds = BoundDecls {
                mod_id: info.scope.mod_id,
                generics: generics.clone(),
                where_bounds: WhereBounds::default(),
            };
            let scope = self.extend_scope(&info.scope, bounds, true)?;
            let args = scope.generics.identity(&mut self.tys);
            let ty = self.tys.mk(TyKind::Proj(tid, name, args.into()));
            let mut lower = Lower::new(self, &scope);
            lower.bounds(
                ty,
                fn_bound.as_deref(),
                &[],
                trait_bound_args,
                assoc_bounds,
                &mut out,
            )?;
        }
        let out: Rc<[Pred]> = out.into();
        self.defs.assoc_bounds.insert((tid, name), Rc::clone(&out));
        Ok(out)
    }

    fn impl_info(
        &mut self,
        mod_id: usize,
        block: &ImplBlock,
        tid: Option<TraitId>,
    ) -> Res<ImplInfo> {
        let bounds = BoundDecls {
            mod_id,
            generics: block.generics.clone(),
            where_bounds: WhereBounds {
                assocs: block.where_assoc_bounds.clone(),
                traits: block.where_trait_bounds.clone(),
            },
        };
        let scope = self.extend_scope(&Scope::default(), bounds, false)?;
        let self_ty = Lower::new(self, &scope).ty(&block.target)?;
        let mut scope = Scope::clone(&*scope);
        scope.self_ty = Some(self_ty);
        if let (Some(trait_id), Some((_, args))) = (tid, &block.trait_path) {
            let args =
                Lower::new(self, &Rc::new(scope.clone())).trait_args(trait_id, self_ty, args)?;
            scope.self_trait = Some(TraitRef { trait_id, args });
        }
        let scope = Rc::new(scope);
        let preds = self.preds_of(&scope)?;
        Ok(ImplInfo {
            generics: Rc::clone(&scope.generics),
            trait_ref: scope.self_trait.clone(),
            self_ty,
            preds,
            scope,
        })
    }

    /// The header of the trait impl `idx`, unless it is invalid.
    pub(crate) fn trait_impl(&mut self, idx: usize) -> Option<Rc<ImplInfo>> {
        if let Some(i) = self.defs.trait_impls.get(&idx) {
            return i.clone();
        }
        let tpl = &self.trait_impls[idx];
        let (mod_id, tid, block) = (tpl.mod_id, tpl.trait_id, Rc::clone(&tpl.block));
        // An impl can need itself only through a cycle that no type satisfies.
        self.defs.trait_impls.insert(idx, None);
        let info = tid.and_then(|t| self.impl_info(mod_id, &block, Some(t)).ok());
        let info = info.map(Rc::new);
        self.defs.trait_impls.insert(idx, info.clone());
        info
    }

    pub(crate) fn inherent_impl(&mut self, idx: usize) -> Option<Rc<ImplInfo>> {
        if let Some(i) = self.defs.inherent_impls.get(&idx) {
            return i.clone();
        }
        let tpl = &self.generic_impls[idx];
        let (mod_id, block) = (tpl.mod_id, Rc::clone(&tpl.block));
        let info = self.impl_info(mod_id, &block, None).ok().map(Rc::new);
        self.defs.inherent_impls.insert(idx, info.clone());
        info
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
        let info = self.trait_impl(idx)?;
        let tpl = &self.trait_impls[idx];
        let (mod_id, block) = (tpl.mod_id, Rc::clone(&tpl.block));
        let alias = block.items.iter().find_map(|it| match &it.kind {
            ItemKind::TypeAlias(a) if a.name == self.tys.name(name) => Some(a),
            _ => None,
        });
        if let Some(a) = alias {
            let bounds = BoundDecls {
                mod_id,
                generics: a.generics.clone(),
                where_bounds: WhereBounds::default(),
            };
            let scope = self.extend_scope(&info.scope, bounds, true).ok()?;
            return Lower::new(self, &scope).ty(&a.ty).ok();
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
            where_bounds: WhereBounds::default(),
        };
        let scope = self.extend_scope(&tr.scope, bounds, true).ok()?;
        let ty = Lower::new(self, &scope).ty(default).ok()?;
        // The parameters of the type itself follow those of the impl.
        let own = scope.generics.params[scope.generics.parent..].to_vec();
        let mut args = trait_ref.args.to_vec();
        let first = info.generics.params.len() as u32;
        for (i, p) in (first..).zip(own) {
            args.push(match p.konst {
                Some(_) => Arg::Const(Const::Param(i, p.name)),
                None => Arg::Ty(self.tys.mk(TyKind::Param(i, p.name))),
            });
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
            TyKind::FnPtr(f) => Head::FnPtr(f.params.len()),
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
            Some((blanket, heads)) => (blanket.clone(), heads.values().cloned().collect()),
            None => Default::default(),
        }
    }

    /// The impls of `tid` whose `Self` can be a type with the head `head`, or a literal of open
    /// type.
    pub(crate) fn impls_for(
        &mut self,
        tid: TraitId,
        head: Option<Head>,
        is_literal: bool,
    ) -> Vec<usize> {
        for idx in self.defs.by_trait_len..self.trait_impls.len() {
            let is_closure = |t: &TypeId| self.closures.contains_key(t);
            let tpl = &self.trait_impls[idx];
            let (Some(tid), false) = (
                tpl.trait_id,
                tpl.block.is_negative || tpl.resolved_target.as_ref().is_some_and(is_closure),
            ) else {
                continue;
            };
            let Some(info) = self.trait_impl(idx) else {
                continue;
            };
            let head = self.head_of(info.self_ty);
            let entry = self.defs.by_trait.entry(tid).or_default();
            match head {
                Some(h) => entry.1.entry(h).or_default().push(idx),
                None => entry.0.push(idx),
            }
        }
        self.defs.by_trait_len = self.trait_impls.len();
        let Some((blanket, heads)) = self.defs.by_trait.get(&tid) else {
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

    /// The generic inherent impls that declare `name`, with the index of the item.
    pub(crate) fn inherent_items(&mut self, name: &str) -> Vec<(usize, u32)> {
        for idx in self.defs.by_item_len..self.generic_impls.len() {
            let block = Rc::clone(&self.generic_impls[idx].block);
            for (i, it) in block.items.iter().enumerate() {
                let name = match &it.kind {
                    ItemKind::Fn(f) => &f.name,
                    ItemKind::Const(c) => &c.name,
                    _ => continue,
                };
                let list = self.defs.by_item.entry(name.clone()).or_default();
                list.push((idx, i as u32));
            }
        }
        self.defs.by_item_len = self.generic_impls.len();
        self.defs.by_item.get(name).cloned().unwrap_or_default()
    }

    /// The generics and the type of a generic alias.
    pub(crate) fn alias(&mut self, gid: GenericTypeId, te: &TypeExpr) -> Res<(Rc<Generics>, Ty)> {
        if let Some(a) = self.defs.aliases.get(&gid) {
            return Ok(a.clone());
        }
        let scope = self.type_scope(gid)?;
        let ty = Lower::new(self, &scope).ty(te)?;
        let alias = (Rc::clone(&scope.generics), ty);
        self.defs.aliases.insert(gid, alias.clone());
        Ok(alias)
    }

    pub(super) fn type_scope(&mut self, gid: GenericTypeId) -> Res<Rc<Scope>> {
        let tpl = Rc::clone(&self.generic_types[gid.0 as usize]);
        let bounds = BoundDecls {
            mod_id: tpl.mod_id,
            generics: tpl.generics.clone(),
            where_bounds: match &tpl.kind {
                GenericTypeKind::Struct(d) => d.where_bounds.clone(),
                GenericTypeKind::Enum(d) => d.where_bounds.clone(),
                GenericTypeKind::Union(d) => d.where_bounds.clone(),
                _ => WhereBounds::default(),
            },
        };
        let scope = self.extend_scope(&Scope::default(), bounds, false)?;
        if matches!(
            tpl.kind,
            GenericTypeKind::Alias(_) | GenericTypeKind::OpaqueAlias(_)
        ) {
            return Ok(scope);
        }
        let mut scope = Scope::clone(&*scope);
        let args = scope.generics.identity(&mut self.tys);
        scope.self_ty = Some(self.tys.adt(AdtId::Generic(gid), args));
        Ok(Rc::new(scope))
    }

    pub(crate) fn adt_info(&mut self, id: AdtId) -> Res<Rc<AdtInfo>> {
        if let Some(a) = self.defs.adts.get(&id) {
            return Ok(Rc::clone(a));
        }
        let info = Rc::new(match id {
            AdtId::Plain(tid) => self.plain_adt(tid),
            AdtId::Generic(gid) => self.generic_adt(gid)?,
        });
        self.defs.adts.insert(id, Rc::clone(&info));
        Ok(info)
    }

    pub(crate) fn is_packed_adt(&self, id: AdtId) -> bool {
        let repr = match id {
            AdtId::Generic(gid) => &self.generic_types[gid.0 as usize].repr,
            AdtId::Plain(tid) => match self.types.get(tid) {
                TypeKind::Struct(s) => &s.repr,
                TypeKind::Union(u) => &u.repr,
                _ => return false,
            },
        };
        repr.packed.is_some()
    }

    fn plain_adt(&mut self, tid: TypeId) -> AdtInfo {
        let (kind, variants) = match self.types.get(tid).clone() {
            TypeKind::Struct(s) => {
                let ctor = match (s.is_tuple, self.unit_struct_tys.contains(&tid)) {
                    (_, true) => CtorKind::Unit,
                    (true, _) => CtorKind::Tuple,
                    _ => CtorKind::Named,
                };
                let name = s.name.rsplit("::").next().unwrap_or("").into();
                (AdtKind::Struct, alloc::vec![(name, ctor, s.fields.clone())])
            }
            TypeKind::Union(u) => {
                let v = (String::new(), CtorKind::Named, u.fields.clone());
                (AdtKind::Union, alloc::vec![v])
            }
            TypeKind::Enum(e) => {
                let ctor = |v: &crate::rust::types::EnumVariantInfo| match v.is_tuple {
                    true => CtorKind::Tuple,
                    false if v.fields.is_empty() => CtorKind::Unit,
                    false => CtorKind::Named,
                };
                let vs = e.variants.iter();
                let vs = vs.map(|v| (v.name.clone(), ctor(v), v.fields.clone()));
                (AdtKind::Enum, vs.collect())
            }
            _ => (AdtKind::Struct, Vec::new()),
        };
        let (mod_id, vis) = self.field_vis.get(&tid).cloned().unwrap_or_default();
        let variants = variants.into_iter().map(|(name, ctor, fields)| {
            let fields = fields.iter().enumerate().map(|(i, f)| FieldInfo {
                name: self.tys.symbol(&f.name),
                ty: self.ty_of(f.ty),
                vis: vis.get(i).copied().unwrap_or(Vis::Pub),
            });
            let fields = fields.collect();
            VariantInfo {
                name: self.tys.symbol(&name),
                ctor,
                fields,
            }
        });
        AdtInfo {
            kind,
            variants: variants.collect(),
            mod_id,
            generics: Rc::default(),
        }
    }

    fn generic_adt(&mut self, gid: GenericTypeId) -> Res<AdtInfo> {
        let tpl = Rc::clone(&self.generic_types[gid.0 as usize]);
        let scope = self.type_scope(gid)?;
        let variant = |s: &mut Self, name: &str, kind: &StructKind, is_enum: bool| {
            let (ctor, fields) = match kind {
                StructKind::Unit => (CtorKind::Unit, Vec::new()),
                StructKind::Tuple(fs) => {
                    let fs = fs.iter().enumerate();
                    let fs = fs.map(|(i, f)| (alloc::format!("{i}"), &f.ty, f.vis));
                    (CtorKind::Tuple, fs.collect::<Vec<_>>())
                }
                StructKind::Named(fs) => {
                    let fs = fs.iter().map(|f| (f.name.clone(), &f.ty, f.vis));
                    (CtorKind::Named, fs.collect())
                }
            };
            let mut infos = Vec::with_capacity(fields.len());
            for (name, te, vis) in fields {
                infos.push(FieldInfo {
                    ty: Lower::new(s, &scope).ty(te)?,
                    name: s.tys.symbol(&name),
                    vis: if is_enum { Vis::Pub } else { vis },
                });
            }
            Ok(VariantInfo {
                name: s.tys.symbol(name),
                ctor,
                fields: infos,
            })
        };
        let (kind, variants) = match &tpl.kind {
            GenericTypeKind::Struct(d) => {
                let v = variant(self, &d.name, &d.kind, false)?;
                (AdtKind::Struct, alloc::vec![v])
            }
            GenericTypeKind::Union(d) => {
                let fields = StructKind::Named(d.fields.clone());
                (
                    AdtKind::Union,
                    alloc::vec![variant(self, &d.name, &fields, false)?],
                )
            }
            GenericTypeKind::Enum(d) => {
                let mut vs = Vec::with_capacity(d.variants.len());
                for v in &d.variants {
                    vs.push(variant(self, &v.name, &v.kind, true)?);
                }
                (AdtKind::Enum, vs)
            }
            _ => return Err(self.bad_impl()),
        };
        Ok(AdtInfo {
            kind,
            mod_id: tpl.mod_id,
            generics: Rc::clone(&scope.generics),
            variants,
        })
    }
}

impl Scope {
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
