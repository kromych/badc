//! Patterns.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::body::*;
use super::defs::*;
use super::infer::VarKind;
use super::path::Item;
use super::select::Holds;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::types::{FloatKind, IntKind, TypeId};

/// The variables that a pattern binds, with the nodes that bind them.
pub(super) type Bindings = Vec<(String, LocalId, Key)>;

/// What a path or an identifier in a pattern names.
enum PatPath {
    Const(Value, Ty),
    Variant(Variant, Vec<Arg>),
}

impl Checker<'_> {
    pub(super) fn pattern(&mut self, pat: &Pat, ty: Ty) -> Res<Bindings> {
        let mut out = Vec::new();
        self.out.pats.insert(pat_key(pat), ty);
        self.pat(pat, ty, None, &mut out)?;
        Ok(out)
    }

    /// Brings the variables of a pattern into scope.
    pub(super) fn bind(&mut self, bindings: Bindings) {
        let names = bindings.into_iter();
        self.names
            .extend(names.map(|(n, id, _)| InScope::Local(n, id)));
    }

    pub(super) fn param(&mut self, pat: &Pat, ty: Ty) -> Res<()> {
        let bindings = self.pattern(pat, ty)?;
        self.bind(bindings);
        Ok(())
    }

    /// The type under the references and smart pointers of `ty` that the pattern `key` looks
    /// through, and how its variables bind then. The pattern is for values of `own`, or for a type
    /// that is not a struct, union, or enum.
    fn peel(
        &mut self,
        key: Key,
        ty: Ty,
        mode: Option<bool>,
        own: Option<AdtId>,
    ) -> Res<(Ty, Option<bool>)> {
        let (mut ty, mut mode) = (self.structural(ty)?, mode);
        let mut pointers = Vec::new();
        loop {
            let target = match self.kind(ty) {
                TyKind::Ref(mutable, inner) => {
                    mode = Some(mutable && mode.unwrap_or(true));
                    Some(inner)
                }
                TyKind::Adt(id, _) if Some(id) != own => self.pure_deref(ty),
                _ => None,
            };
            let Some(target) = target else { break };
            pointers.push(ty);
            ty = self.structural(target)?;
        }
        if !pointers.is_empty() {
            self.out.pointers.insert(key, pointers);
        }
        Ok((ty, mode))
    }

    /// The target of a smart pointer that patterns look through.
    fn pure_deref(&mut self, ty: Ty) -> Option<Ty> {
        let trait_id = self.cx.lang.deref_pure?;
        let args = Rc::new([Arg::Ty(ty)]);
        let goal = Pred::Trait(TraitRef { trait_id, args });
        match self.cx.holds(&goal, 0) {
            Holds::Yes => self.cx.deref(ty),
            _ => None,
        }
    }

    /// Checks `pat` against `ty`. In a `mode`, an identifier binds by reference.
    fn pat(&mut self, pat: &Pat, ty: Ty, mode: Option<bool>, out: &mut Bindings) -> Res<()> {
        self.span = pat.span;
        let key = pat_key(pat);
        match &pat.kind {
            PatKind::Wildcard => Ok(()),
            PatKind::Ident {
                is_mut,
                by_ref,
                name,
                subpat,
            } => {
                if !is_mut
                    && !by_ref
                    && subpat.is_none()
                    && let Some(p) = self.pat_name(name)?
                {
                    return self.path_pat(key, p, ty, mode);
                }
                let bound = match (by_ref, mode) {
                    (true, _) => self.sema.tys.reference(*is_mut, ty),
                    (false, Some(m)) if !is_mut => self.sema.tys.reference(m, ty),
                    _ => ty,
                };
                self.bind_name(name, bound, key, out);
                match subpat {
                    Some(p) => self.pat(p, ty, mode, out),
                    None => Ok(()),
                }
            }
            PatKind::Lit(lit) => self.lit_pat(key, lit, ty, mode),
            PatKind::Range { lo, hi, .. } => {
                let (ty, _) = self.peel(key, ty, mode, None)?;
                for e in [lo, hi].into_iter().flatten() {
                    let t = self.expr(e, Expect::Has(ty))?;
                    self.equate(ty, t)?;
                }
                Ok(())
            }
            PatKind::Path(segs) => {
                let p = self.pat_path(segs)?;
                self.path_pat(key, p, ty, mode)
            }
            PatKind::QualifiedPath(q) => {
                let q = QualifiedPathExpr {
                    self_ty: q.self_ty.clone(),
                    trait_path: q.trait_path.clone(),
                    trait_args: q.trait_args.clone(),
                    item: q.item.clone(),
                    ty_args: Vec::new(),
                };
                let (value, t) = self.qualified_path(&q, pat.span)?;
                let p = self.value_pat(value, t);
                self.path_pat(key, p, ty, mode)
            }
            PatKind::TupleStruct(p) => {
                let (variant, args) = self.variant_path(&p.path, &[], pat.span)?;
                let (_, mode) = self.peel_to(key, ty, mode, &variant, &args)?;
                let fields = self.variant_fields(&variant, &args)?;
                self.out.variants.insert(key, variant);
                self.elems(&p.elems, p.rest_pos, &fields, mode, out)
            }
            PatKind::Struct(p) => {
                let (variant, args) = self.variant_path(&p.path, &p.ty_args, pat.span)?;
                let (_, mode) = self.peel_to(key, ty, mode, &variant, &args)?;
                let fields = self.variant_fields(&variant, &args)?;
                self.out.variants.insert(key, variant);
                let names: Vec<&str> = p.fields.iter().map(|f| f.name.as_str()).collect();
                let given = self.pattern_fields(&variant, &names, p.rest)?;
                for (f, i) in p.fields.iter().zip(given) {
                    self.pat(&f.pat, fields[i].1, mode, out)?;
                }
                Ok(())
            }
            PatKind::Tuple { elems, rest_pos } => {
                let (ty, mode) = self.peel(key, ty, mode, None)?;
                let len = match self.kind(ty) {
                    TyKind::Tuple(ts) if rest_pos.is_some() => ts.len().max(elems.len()),
                    _ if rest_pos.is_some() => {
                        self.known(ty)?;
                        return self.err("mismatched types: expected a tuple");
                    }
                    _ => elems.len(),
                };
                let types: Vec<Ty> = (0..len).map(|_| self.fresh()).collect();
                let tuple = self.sema.tys.tuple(types.clone());
                self.equate(ty, tuple)?;
                let name = self.sema.tys.symbol("");
                let fields: Vec<(Symbol, Ty)> = types.into_iter().map(|t| (name, t)).collect();
                self.elems(elems, rest_pos.map(|p| p as usize), &fields, mode, out)
            }
            PatKind::Slice(p) => {
                let (ty, mode) = self.peel(key, ty, mode, None)?;
                let count = p.prefix.len() + p.suffix.len();
                if self.is_var(ty) && p.rest.is_none() {
                    let elem = self.fresh();
                    let len = Const::Value(count as i128);
                    let array = self.sema.tys.mk(TyKind::Array(elem, len));
                    self.equate(ty, array)?;
                }
                let ty = self.known(ty)?;
                let (elem, rest) = match self.kind(ty) {
                    TyKind::Slice(t) => (t, ty),
                    TyKind::Array(t, len) => {
                        let len = self.cx.infer.shallow_const(len);
                        let rest = match len {
                            Const::Value(n) if n >= count as i128 => {
                                Const::Value(n - count as i128)
                            }
                            Const::Value(_) => {
                                return self.err("the pattern has more elements than the array");
                            }
                            _ if p.rest.is_none() => {
                                let n = Const::Value(count as i128);
                                self.cx.infer.unify_const(len, n);
                                n
                            }
                            _ => {
                                let msg = "cannot pattern-match on an array without a fixed length";
                                return self.err(msg);
                            }
                        };
                        (t, self.sema.tys.mk(TyKind::Array(t, rest)))
                    }
                    _ => {
                        let t = self.show(ty);
                        return self.err(alloc::format!("expected an array or slice, found `{t}`"));
                    }
                };
                for q in &p.prefix {
                    self.pat(q, elem, mode, out)?;
                }
                if let Some(Some(name)) = &p.rest {
                    let bound = match p.rest_ref.or(mode) {
                        Some(m) => self.sema.tys.reference(m, rest),
                        None => rest,
                    };
                    self.bind_name(name, bound, key, out);
                }
                for q in &p.suffix {
                    self.pat(q, elem, mode, out)?;
                }
                Ok(())
            }
            PatKind::Ref { mutable, inner } => {
                let ty = self.structural(ty)?;
                let target = match self.kind(ty) {
                    TyKind::Ref(m, t) if m == *mutable => t,
                    _ => {
                        let t = self.fresh();
                        let reference = self.sema.tys.reference(*mutable, t);
                        self.equate(ty, reference)?;
                        t
                    }
                };
                self.pat(inner, target, None, out)
            }
            PatKind::Or(alts) => {
                let mut first: Option<Bindings> = None;
                for p in alts {
                    let mut own = Vec::new();
                    self.pat(p, ty, mode, &mut own)?;
                    let Some(first) = &first else {
                        first = Some(own);
                        continue;
                    };
                    for (name, id, key) in own {
                        let Some((_, same, _)) = first.iter().find(|(n, ..)| *n == name) else {
                            let msg = "is not bound in all patterns";
                            return self.err(alloc::format!("variable `{name}` {msg}"));
                        };
                        let of = |s: &Self, id: LocalId| s.out.locals[id.0 as usize].ty;
                        let (a, b) = (of(self, *same), of(self, id));
                        self.equate(a, b)?;
                        self.out.bindings.insert(key, *same);
                    }
                }
                out.extend(first.unwrap_or_default());
                Ok(())
            }
        }
    }

    fn bind_name(&mut self, name: &str, ty: Ty, key: Key, out: &mut Bindings) {
        let span = self.span;
        let id = self.new_local(name, ty, span);
        self.out.bindings.insert(key, id);
        out.push((String::from(name), id, key));
    }

    /// The type and the mode under the references, with the type made that of the variant.
    fn peel_to(
        &mut self,
        key: Key,
        ty: Ty,
        mode: Option<bool>,
        variant: &Variant,
        args: &[Arg],
    ) -> Res<(Ty, Option<bool>)> {
        let (ty, mode) = self.peel(key, ty, mode, Some(variant.adt))?;
        let own = self.sema.tys.adt(variant.adt, args.to_vec());
        self.equate(ty, own)?;
        Ok((ty, mode))
    }

    /// The names and the types of the fields of a variant.
    pub(super) fn variant_fields(
        &mut self,
        variant: &Variant,
        args: &[Arg],
    ) -> Res<Vec<(Symbol, Ty)>> {
        let info = self.sema.adt_info(variant.adt)?;
        let Some(v) = info.variants.get(variant.index as usize) else {
            return self.err("the type has no fields");
        };
        let mut out = Vec::with_capacity(v.fields.len());
        for f in &v.fields {
            let t = self.sema.tys.subst(f.ty, args);
            out.push((f.name, self.normalize(t)));
        }
        Ok(out)
    }

    /// Checks patterns for the fields in order; those at `rest` have no pattern.
    fn elems(
        &mut self,
        pats: &[Pat],
        rest: Option<usize>,
        fields: &[(Symbol, Ty)],
        mode: Option<bool>,
        out: &mut Bindings,
    ) -> Res<()> {
        let fits = match rest {
            Some(_) => pats.len() <= fields.len(),
            None => pats.len() == fields.len(),
        };
        if !fits {
            let (n, m) = (pats.len(), fields.len());
            return self.err(alloc::format!(
                "the pattern has {n} fields, the value has {m}"
            ));
        }
        let skipped = fields.len() - pats.len();
        for (i, p) in pats.iter().enumerate() {
            let at = match rest {
                Some(r) if i >= r => i + skipped,
                _ => i,
            };
            self.pat(p, fields[at].1, mode, out)?;
        }
        Ok(())
    }

    /// The constant, unit struct, or unit variant that an identifier pattern names.
    fn pat_name(&mut self, name: &str) -> Res<Option<PatPath>> {
        let mod_id = self.mod_id();
        let segs = [String::from(name)];
        // Most identifiers name nothing; the lookup needs no result type then.
        if !self.cx.sema.names_value(mod_id, name) {
            return Ok(None);
        }
        Ok(match self.item_path(&segs)? {
            Some(Item::Value(v @ Value::Const(..), ty)) => Some(PatPath::Const(v, ty)),
            Some(Item::Ctor(adt, index)) => {
                let info = self.sema.adt_info(adt)?;
                match info.variants.get(index as usize) {
                    Some(v) if v.ctor == CtorKind::Unit => {
                        let args = self.fresh_args(&info.generics);
                        Some(PatPath::Variant(Variant { adt, index }, args))
                    }
                    _ => None,
                }
            }
            _ => None,
        })
    }

    fn pat_path(&mut self, segs: &[String]) -> Res<PatPath> {
        if let Some(Item::Ctor(adt, index)) = self.item_path(segs)? {
            let args = self.adt_args(adt, &[])?;
            return Ok(PatPath::Variant(Variant { adt, index }, args));
        }
        let span = self.span;
        let (value, ty) = self.value_path(segs, &PathArgs::EMPTY, span)?;
        Ok(self.value_pat(value, ty))
    }

    fn value_pat(&mut self, value: Value, ty: Ty) -> PatPath {
        match (&value, self.kind(ty)) {
            (Value::Unit(adt, index), TyKind::Adt(_, args)) => {
                let variant = Variant {
                    adt: *adt,
                    index: *index,
                };
                PatPath::Variant(variant, args.to_vec())
            }
            _ => PatPath::Const(value, ty),
        }
    }

    fn path_pat(&mut self, key: Key, p: PatPath, ty: Ty, mode: Option<bool>) -> Res<()> {
        match p {
            PatPath::Const(value, t) => {
                self.out.values.insert(key, value);
                let ty = self.structural(ty)?;
                if self.unify(ty, t) {
                    return Ok(());
                }
                // A constant that is not a reference matches what references point to.
                let own = match self.kind(t) {
                    TyKind::Adt(id, _) => Some(id),
                    _ => None,
                };
                let (ty, _) = self.peel(key, ty, mode, own)?;
                self.equate(ty, t)
            }
            PatPath::Variant(v, args) => {
                self.peel_to(key, ty, mode, &v, &args)?;
                self.out.variants.insert(key, v);
                Ok(())
            }
        }
    }

    fn lit_pat(&mut self, key: Key, lit: &LitPat, ty: Ty, mode: Option<bool>) -> Res<()> {
        let u8_ty = self.sema.tys.int(IntKind::U8);
        let own = match lit {
            LitPat::Str(_) => {
                let str_ty = self.sema.tys.str;
                // The literal is a reference, but it matches the string of a smart pointer.
                if let Some(pointers) = self.pointers_to(ty, str_ty)? {
                    self.out.pointers.insert(key, pointers);
                    return Ok(());
                }
                let own = self.sema.tys.reference(false, str_ty);
                return self.equate(ty, own);
            }
            LitPat::ByteStr(bytes) => {
                let ty = self.structural(ty)?;
                let is_slice = match self.kind(ty) {
                    TyKind::Ref(_, t) => matches!(self.kind(t), TyKind::Slice(_)),
                    _ => false,
                };
                let len = Const::Value(bytes.len() as i128);
                let bytes = match is_slice {
                    true => TyKind::Slice(u8_ty),
                    false => TyKind::Array(u8_ty, len),
                };
                let bytes = self.sema.tys.mk(bytes);
                let own = self.sema.tys.reference(false, bytes);
                return self.equate(ty, own);
            }
            LitPat::Int { suffix, .. } => match suffix {
                Some(s) => {
                    let t = self.sema.int_suffix_to_type(*s);
                    self.sema.ty_of(t)
                }
                None => self.var(VarKind::Int),
            },
            LitPat::Float { suffix, .. } => self.float_ty(suffix.as_ref()),
            LitPat::Bool(_) => self.sema.tys.bool,
            LitPat::Char(_) => self.sema.tys.char,
            LitPat::Byte(_) => u8_ty,
        };
        let (ty, _) = self.peel(key, ty, mode, None)?;
        self.equate(ty, own)
    }

    /// The pointers from `ty` to a place of type `target`, one of which is a smart pointer.
    fn pointers_to(&mut self, ty: Ty, target: Ty) -> Res<Option<Vec<Ty>>> {
        let (mut ty, mut pointers, mut is_smart) = (self.structural(ty)?, Vec::new(), false);
        while ty != target {
            let next = match self.kind(ty) {
                TyKind::Ref(_, inner) => Some(inner),
                TyKind::Adt(..) => {
                    is_smart = true;
                    self.pure_deref(ty)
                }
                _ => None,
            };
            let Some(next) = next else { return Ok(None) };
            pointers.push(ty);
            ty = self.structural(next)?;
        }
        Ok(is_smart.then_some(pointers))
    }

    pub(super) fn float_ty(&mut self, suffix: Option<&crate::rust::token::FloatSuffix>) -> Ty {
        use crate::rust::token::FloatSuffix;
        let kind = match suffix {
            Some(FloatSuffix::F32) => FloatKind::F32,
            Some(FloatSuffix::F64) => FloatKind::F64,
            None => return self.var(VarKind::Float),
        };
        self.sema.tys.mk(TyKind::Float(kind))
    }

    /// The type `core::<module>::<name>`.
    pub(super) fn core_adt(&mut self, module: &str, name: &str) -> Res<AdtId> {
        match self.sema.core_adt(module, name) {
            Some(id) => Ok(id),
            None => self.err(alloc::format!("cannot find `core::{module}::{name}`")),
        }
    }
}

impl super::super::Sema {
    /// The type `core::<module>::<name>`.
    pub(crate) fn core_adt(&self, module: &str, name: &str) -> Option<AdtId> {
        let m = &self.modules[self.core_module(module)?];
        let plain: Option<TypeId> = m.types.get(name).copied();
        let generic = m.generic_types.get(name).copied();
        generic.map(AdtId::Generic).or(plain.map(AdtId::Plain))
    }

    /// Whether `name` is a value in the module `m`, one that encloses it, or the prelude.
    fn names_value(&self, m: usize, name: &str) -> bool {
        let mut cur = Some(m);
        while let Some(m) = cur {
            if self.declares_value(m, name) {
                return true;
            }
            cur = self.modules[m].parent;
        }
        self.prelude_mod_id
            .is_some_and(|p| self.declares_value(p, name))
    }
}
