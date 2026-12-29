//! Patterns.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::scope::{TypeName, ValueName};
use super::body::*;
use super::defs::*;
use super::fields::FieldUse;
use super::infer::VarKind;
use super::select::Holds;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::names;
use crate::rust::span::Edition;
use crate::rust::span::Span;
use crate::rust::types::{FloatKind, IntKind};

/// A variable that a pattern declares.
pub(super) struct Binding {
    name: String,
    local: LocalId,
    /// The patterns that name the variable, one in each alternative.
    keys: Vec<Key>,
    /// Whether they say `ref` and `mut`.
    written: (bool, bool),
}

pub(super) type Bindings = Vec<Binding>;

/// What a path or an identifier in a pattern names.
enum PatPath {
    Const(Value, Ty),
    Variant(Variant, Vec<Arg>),
}

/// What a pattern is a part of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PatternOf {
    /// A `let` that all values match.
    Let,
    /// `if let`, `while let`, or `let` with `else`.
    Condition,
    Match,
    For,
    Parameter,
}

impl PatternOf {
    fn noun(self) -> &'static str {
        match self {
            PatternOf::Let | PatternOf::Condition => "let binding",
            PatternOf::Match => "match binding",
            PatternOf::For => "for binding",
            PatternOf::Parameter => "function parameter",
        }
    }
}

impl Checker<'_> {
    /// The variables of `pat` for a value of the type `ty`.
    pub(super) fn pattern(&mut self, pat: &Pat, ty: Ty, of: PatternOf) -> Res<Bindings> {
        let mut out = Vec::new();
        self.pattern_of = of;
        self.out.pats.insert(pat_key(pat), ty);
        self.pat(pat, ty, None, &mut out)?;
        Ok(out)
    }

    /// Brings the variables of a pattern into scope.
    pub(super) fn bind(&mut self, bindings: Bindings) {
        let names = bindings.into_iter();
        self.names
            .extend(names.map(|b| InScope::Local(b.name, b.local)));
    }

    /// The names of the parameters before it are those in scope from the number `first` on.
    pub(super) fn param(&mut self, pat: &Pat, ty: Ty, first: usize) -> Res<()> {
        let bindings = self.pattern(pat, ty, PatternOf::Parameter)?;
        let is_known = |b: &&Binding| {
            let mut known = self.names[first..].iter();
            known.any(|n| matches!(n, InScope::Local(name, _) if *name == b.name))
        };
        if let Some(b) = bindings.iter().find(is_known) {
            self.span = self.out.locals[b.local.0 as usize].span;
            let name = names::written(&b.name);
            return self.err(alloc::format!(
                "identifier `{name}` is bound more than once in this parameter list"
            ));
        }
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

    /// Declares the variable `name`, written with `ref` or `mut` or without, for a value of the
    /// type `ty`.
    fn binding(
        &mut self,
        (name, by_ref, is_mut): (&str, bool, bool),
        ty: Ty,
        mode: Option<bool>,
        key: Key,
        out: &mut Bindings,
    ) -> Res<()> {
        match (by_ref, is_mut) {
            (true, _) => self.no_default_mode(mode, "explicitly borrow")?,
            (_, true) => self.no_default_mode(mode, "mutably bind by value")?,
            _ => {}
        }
        let bound = match (by_ref, mode) {
            (true, _) => self.sema.tys.reference(is_mut, ty),
            (false, Some(m)) if !is_mut => self.sema.tys.reference(m, ty),
            _ => ty,
        };
        if out.iter().any(|b| b.name == name) {
            return self.bound_twice(name);
        }
        let id = self.bind_name(name, bound, key, out);
        if let Some(b) = out.last_mut() {
            b.written = (by_ref, is_mut);
        }
        self.out.locals[id.0 as usize].is_mut = is_mut && !by_ref;
        Ok(())
    }

    /// A name is unique within a pattern (Reference, `patterns.ident.unique`).
    fn bound_twice<T>(&self, name: &str) -> Res<T> {
        let name = names::written(name);
        self.err(alloc::format!(
            "identifier `{name}` is bound more than once in the same pattern"
        ))
    }

    /// Since the edition 2024, a part of a pattern states how it binds only where nothing
    /// around it has made it bind by reference.
    fn no_default_mode(&self, mode: Option<bool>, what: &str) -> Res<()> {
        if mode.is_none() || self.span.edition() < Edition::E2024 {
            return Ok(());
        }
        self.err(alloc::format!(
            "cannot {what} within an implicitly-borrowing pattern"
        ))
    }

    /// The target of a smart pointer that patterns look through, which is an unstable feature.
    fn pure_deref(&mut self, ty: Ty) -> Option<Ty> {
        let features = &self.cx.krate.as_ref()?.features;
        let trait_id = self.cx.lang.deref_pure?;
        if !features.contains("deref_patterns") {
            return None;
        }
        let args = Rc::new([Arg::Ty(ty)]);
        let goal = Pred::Trait(TraitRef { trait_id, args });
        match self.cx.holds(&goal, 0) {
            Holds::Yes => self.cx.deref(ty),
            _ => None,
        }
    }

    /// The type of the elements of an array or a slice, and that of its rest, for a pattern or an
    /// assignment that names `first` elements at the start and `last` ones at the end. If it has
    /// to match, and has no rest, an open type is the array with as many elements.
    pub(super) fn elements(
        &mut self,
        ty: Ty,
        (first, last): (usize, usize),
        has_rest: bool,
        has_to_match: bool,
    ) -> Res<(Ty, Ty)> {
        let count = (first + last) as i128;
        if self.is_var(ty) && !has_rest && has_to_match {
            let elem = self.fresh();
            let array = TyKind::Array(elem, Const::Value(count));
            let array = self.sema.tys.mk(array);
            self.equate(ty, array)?;
        }
        let ty = self.known(ty)?;
        let (elem, len) = match self.kind(ty) {
            TyKind::Slice(t) => return Ok((t, ty)),
            TyKind::Array(t, len) => (t, self.cx.infer.shallow_const(len)),
            _ => {
                let t = self.show(ty);
                return self.err(alloc::format!("expected an array or slice, found `{t}`"));
            }
        };
        let rest = match len {
            Const::Value(n) if n == count || has_rest && n > count => Const::Value(n - count),
            Const::Value(n) => {
                let least = if has_rest { "at least " } else { "" };
                let s = if count == 1 { "" } else { "s" };
                return self.err(alloc::format!(
                    "pattern requires {least}{count} element{s} but array has {n}"
                ));
            }
            _ if has_rest => {
                return self.err("cannot pattern-match on an array without a fixed length");
            }
            _ if self.cx.infer.unify_const(len, Const::Value(count)) => Const::Value(0),
            _ => {
                let len = self.show(ty);
                return self.err(alloc::format!(
                    "mismatched types: expected an array of {count} elements, found `{len}`"
                ));
            }
        };
        self.out.named_elements.add(first, last);
        Ok((elem, self.sema.tys.mk(TyKind::Array(elem, rest))))
    }

    /// The parts of a list of patterns do not contain a second `..`.
    fn one_rest(&mut self, parts: [&[Pat]; 2], list: &str) -> Res<()> {
        match parts.into_iter().flatten().find(|p| p.is_rest()) {
            Some(p) => self.second_rest(p.span, list),
            None => Ok(()),
        }
    }

    /// Whether the values of the type can be the ends of a range pattern (Reference,
    /// `patterns.range.type`).
    fn has_ranges(&mut self, ty: Ty) -> bool {
        use TyKind::{Char, Float, Int, Var};
        let ty = self.float_of_library(ty).unwrap_or(ty);
        matches!(self.kind(ty), Char | Int(_) | Float(_) | Var(_))
    }

    pub(super) fn second_rest<T>(&mut self, span: Span, list: &str) -> Res<T> {
        self.span = span;
        let message = alloc::format!("`..` can only be used once per {list} pattern");
        self.err(message)
    }

    /// Checks `pat` against `ty`. In a `mode`, an identifier binds by reference.
    /// Adds the variables of `pat` to `out`. They have erroneous types if it does not fit.
    fn pat(&mut self, pat: &Pat, ty: Ty, mode: Option<bool>, out: &mut Bindings) -> Res<()> {
        let known = out.len();
        if let Err(error) = self.pat_kind(pat, ty, mode, out) {
            self.note(error)?;
            out.truncate(known);
            let (mut names, error) = (Vec::new(), self.sema.tys.error);
            pat.names(&mut |name, span| names.push((String::from(name), span)));
            for (name, span) in names {
                let local = self.new_local(&name, error, span);
                out.push(Binding {
                    name,
                    local,
                    keys: Vec::new(),
                    written: (false, false),
                });
            }
        }
        Ok(())
    }

    fn pat_kind(&mut self, pat: &Pat, ty: Ty, mode: Option<bool>, out: &mut Bindings) -> Res<()> {
        self.span = pat.span;
        let key = pat_key(pat);
        match &pat.kind {
            PatKind::Wildcard => Ok(()),
            PatKind::Rest => self.err("`..` patterns are not allowed here"),
            PatKind::Ident {
                is_mut,
                by_ref,
                name,
                subpat,
            } => {
                if let Some((value, of_value)) = self.pat_name(name)? {
                    // A path takes precedence (Reference, `patterns.ident.precedent`).
                    let is_path = !is_mut && !by_ref && subpat.is_none();
                    if is_path && matches!(value, Value::Unit(..) | Value::Const(..)) {
                        let p = self.value_pat(value, of_value)?;
                        return self.path_pat(key, p, ty, mode);
                    }
                    let (of, found) = (self.pattern_of.noun(), self.kind_of_value(&value)?);
                    return self.err(alloc::format!("{of}s cannot shadow {found}s"));
                }
                self.binding((name, *by_ref, *is_mut), ty, mode, key, out)?;
                if let (false, false, None) = (is_mut, by_ref, subpat) {
                    let id = self.out.bindings[&key];
                    self.doubts.binding(id, ty, pat.span);
                }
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
                    self.doubts.end_of_range(e);
                    self.span = e.span;
                    if !self.has_ranges(t) {
                        let msg = "only `char` and numeric types are allowed in range patterns";
                        return self.err(msg);
                    }
                    self.equate(ty, t)?;
                }
                Ok(())
            }
            PatKind::Path(segs, args) => {
                let p = self.pat_path(segs, args)?;
                self.path_pat(key, p, ty, mode)
            }
            PatKind::QualifiedPath(q) => {
                let (value, t) = self.qualified_path(q, pat.span)?;
                let p = self.value_pat(value, t)?;
                self.path_pat(key, p, ty, mode)
            }
            PatKind::TupleStruct(p) => {
                self.one_rest([&p.elems, &[]], "tuple struct")?;
                let (variant, args) = self.tuple_path(&p.path, &p.args, pat.span)?;
                let (_, mode) = self.peel_to(key, ty, mode, &variant, &args)?;
                let fields = self.variant_fields(&variant, &args)?;
                self.out.variants.insert(key, variant);
                self.elems(&p.elems, p.rest_pos, &fields, mode, out)
            }
            PatKind::Struct(p) => {
                let (variant, args) = self.variant_path(&p.path, &p.args, pat.span)?;
                let (_, mode) = self.peel_to(key, ty, mode, &variant, &args)?;
                let fields = self.variant_fields(&variant, &args)?;
                self.out.variants.insert(key, variant);
                let names = p.fields.iter().map(|f| FieldUse::new(&f.name, f.pat.span));
                let names: Vec<FieldUse> = names.collect();
                let given = self.pattern_fields(&variant, &names, p.rest);
                let given = self.or_known_fields(given, &variant, &names)?;
                for (f, i) in p.fields.iter().zip(given) {
                    let ty = i.map_or(self.sema.tys.error, |i| fields[i].1);
                    self.pat(&f.pat, ty, mode, out)?;
                }
                Ok(())
            }
            PatKind::Tuple { elems, rest_pos } => {
                self.one_rest([elems, &[]], "tuple")?;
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
                self.one_rest([&p.prefix, &p.suffix], "slice")?;
                let (ty, mode) = self.peel(key, ty, mode, None)?;
                let named = (p.prefix.len(), p.suffix.len());
                let has_to_match = self.pattern_of == PatternOf::Let;
                let (elem, rest) = self.elements(ty, named, p.rest.is_some(), has_to_match)?;
                for q in &p.prefix {
                    self.pat(q, elem, mode, out)?;
                }
                if let Some(written) = &p.rest
                    && let Some(b) = &written.binding
                {
                    self.span = written.span;
                    let name = (&*b.name, b.by_ref, b.is_mut);
                    self.binding(name, rest, mode, key, out)?;
                }
                for q in &p.suffix {
                    self.pat(q, elem, mode, out)?;
                }
                Ok(())
            }
            PatKind::Ref { mutable, inner } => {
                self.no_default_mode(mode, "explicitly dereference")?;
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
                    let Some(first) = &mut first else {
                        first = Some(own);
                        continue;
                    };
                    let lacks =
                        |list: &Bindings, b: &Binding| list.iter().all(|x| x.name != b.name);
                    let missing = [
                        (own.iter().find(|b| lacks(first, b)), alts[0].span),
                        (first.iter().find(|b| lacks(&own, b)), p.span),
                    ];
                    if let Some((Some(b), span)) = missing.iter().find(|(b, _)| b.is_some()) {
                        self.span = *span;
                        let msg = "is not bound in all patterns";
                        return self.err(alloc::format!("variable `{}` {msg}", b.name));
                    }
                    for b in own {
                        let Some(same) = first.iter_mut().find(|x| x.name == b.name) else {
                            continue;
                        };
                        if same.written != b.written {
                            self.span = self.out.locals[b.local.0 as usize].span;
                            let name = names::written(&b.name);
                            return self.err(alloc::format!(
                                "variable `{name}` is bound inconsistently across alternatives \
                                 separated by `|`"
                            ));
                        }
                        let of = |s: &Self, id: LocalId| s.out.locals[id.0 as usize].ty;
                        let (known, new) = (of(self, same.local), of(self, b.local));
                        self.equate(known, new)?;
                        for &key in &b.keys {
                            self.out.bindings.insert(key, same.local);
                        }
                        same.keys.extend(b.keys);
                    }
                }
                for b in first.unwrap_or_default() {
                    if out.iter().any(|known| known.name == b.name) {
                        self.span = self.out.locals[b.local.0 as usize].span;
                        return self.bound_twice(&b.name);
                    }
                    out.push(b);
                }
                Ok(())
            }
        }
    }

    fn bind_name(&mut self, name: &str, ty: Ty, key: Key, out: &mut Bindings) -> LocalId {
        let span = self.span;
        let id = self.new_local(name, ty, span);
        self.out.bindings.insert(key, id);
        out.push(Binding {
            name: String::from(name),
            local: id,
            keys: alloc::vec![key],
            written: (false, false),
        });
        id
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

    /// The value that an identifier in a pattern names, unless a variable can hide it.
    fn pat_name(&mut self, name: &str) -> Res<Option<(Value, Ty)>> {
        let name = names::written(name);
        let symbol = self.sema.tys.find_symbol(name);
        let param = symbol.and_then(|s| self.scope.find_param(s));
        if param.is_some_and(|i| self.scope.generics.params[i].const_ty().is_some()) {
            return self.err("constant parameters cannot be referenced in patterns");
        }
        // Most identifiers name nothing; the lookup needs no result type then.
        let path = [String::from(name)];
        let value = self.sema.name_if_usable::<ValueName>(&path, self.mod_id());
        if value.is_none() {
            return Ok(None);
        }
        self.value_of_name(name)
    }

    fn pat_path(&mut self, segs: &[String], args: &[GenericArg]) -> Res<PatPath> {
        let args = PathArgs::new(Vec::new(), args.to_vec());
        let (value, ty) = self.value_path(segs, &args, self.cx.span)?;
        self.value_pat(value, ty)
    }

    fn value_pat(&mut self, value: Value, ty: Ty) -> Res<PatPath> {
        match (&value, self.kind(ty)) {
            (&Value::Unit(adt, index), TyKind::Adt(_, args)) => {
                Ok(PatPath::Variant(Variant { adt, index }, args.to_vec()))
            }
            (Value::Const(..), _) => Ok(PatPath::Const(value, ty)),
            _ => {
                let found = self.kind_of_value(&value)?;
                self.err(alloc::format!(
                    "expected unit struct, unit variant or constant, found {found}"
                ))
            }
        }
    }

    fn path_pat(&mut self, key: Key, p: PatPath, ty: Ty, mode: Option<bool>) -> Res<()> {
        match p {
            PatPath::Const(value, t) => {
                self.out.values.insert(key, value);
                let equal = self.core_trait("cmp", "PartialEq")?;
                self.constants.push(ConstantPat {
                    key,
                    span: self.span,
                });
                let is_equal = self.trait_goal(equal, alloc::vec![t, t]);
                if self.holds(&is_equal, 0) == Holds::No {
                    let ty = self.show(t);
                    return self.err(alloc::format!(
                        "constant of non-structural type `{ty}` in a pattern"
                    ));
                }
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
            LitPat::Invalid(reason) => return self.err(reason.clone()),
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
            LitPat::Float { lit, .. } => self.float_ty(lit.suffix.as_ref()),
            LitPat::Bool(_) => self.sema.tys.bool,
            LitPat::Char(_) => self.sema.tys.char,
            LitPat::Byte(_) => u8_ty,
        };
        let span = self.span;
        match lit {
            LitPat::Int { neg, value, .. } => self.doubts.int(*value, *neg, own, span),
            LitPat::Float { lit, .. } => self.doubts.float(lit, own, span),
            _ => {}
        }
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
        match self.library_name(module, name)? {
            TypeName::Adt(id) => Some(id),
            _ => None,
        }
    }

    /// The type `f16`, which the library declares.
    pub(crate) fn f16_type(&self) -> Option<AdtId> {
        self.core_adt("$f16", "f16")
    }
}
