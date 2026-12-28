//! Private types where something else than their path leads to them: an alias, the result of a
//! function, or an associated type. A path is checked when it is resolved.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::Sema;
use super::super::scope::Reach;
use super::body::{Body, BodyDecl, BodyTypes, Key, Value, expr_key, pat_key};
use super::infer::parts;
use super::ty::*;
use crate::hash::HashMap;
use crate::rust::ast::{Block, Expr, ExprKind, ExprPart, FnParam, Pat, StmtKind};
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;

impl Sema {
    /// Calls `f` for the structs, enums, unions, and traits in `ty` that are not public.
    fn hidden_names(&self, ty: Ty, f: &mut dyn FnMut(Name)) {
        if !self.tys.has(ty, HAS_HIDDEN) {
            return;
        }
        let (kind, hidden) = (self.tys.kind(ty), &self.tys.hidden);
        let principal = match kind {
            TyKind::Dyn(d) => match d.principal {
                Principal::Trait(id, _) => Some(id),
                _ => None,
            },
            TyKind::Proj(id, ..) => Some(*id),
            _ => None,
        };
        if let Some(id) = principal.filter(|id| hidden.traits.contains(id)) {
            f(Name::Trait(id));
        }
        if let TyKind::Adt(id, _) = kind
            && hidden.adts.contains(id)
        {
            f(Name::Adt(*id));
        }
        parts(kind, &mut |part| self.hidden_names(part, f));
    }

    fn reach_of_name(&self, name: &Name) -> Reach {
        match name {
            Name::Adt(id) => self.reach_of_adt(*id),
            Name::Trait(id) if self.tys.hidden.traits.contains(id) => self.reach_of_trait(*id),
            _ => Reach::Everywhere,
        }
    }

    /// The first name in `ty` that can be used from places for which `is_wrong` holds, as
    /// messages have it.
    fn wrong_name(&self, ty: Ty, is_wrong: impl Fn(Reach) -> bool) -> Option<String> {
        let mut found = None;
        self.hidden_names(ty, &mut |name| {
            if found.is_none() && is_wrong(self.reach_of_name(&name)) {
                found = Some(name);
            }
        });
        let name = found?;
        let noun = match name {
            Name::Trait(_) => "trait",
            _ => "type",
        };
        Some(format!("{noun} `{}`", self.name_of(name)))
    }

    /// What is wrong if a use of `ty` in the module `from` needs something that is private there.
    pub(super) fn private_part(&self, ty: Ty, from: usize) -> Option<String> {
        let name = self.wrong_name(ty, |reach| !self.reaches(reach, from))?;
        Some(format!("{name} is private"))
    }

    /// What is wrong if the value `ty` of an associated type is less visible than the trait and
    /// the types of the impl, by which all code finds it (E0446).
    pub(super) fn exposed_part(&self, ty: Ty, of: &TraitRef) -> Option<String> {
        let mut reach = self.reach_of_name(&Name::Trait(of.trait_id));
        for arg in of.args.iter().filter_map(Arg::ty) {
            self.hidden_names(arg, &mut |name| {
                reach = self.narrower(reach, self.reach_of_name(&name));
            });
        }
        let name = self.wrong_name(ty, |of_name| !self.is_within(reach, of_name))?;
        Some(format!("private {name} in public interface"))
    }
}

/// Looks for the expressions and patterns whose types have something private.
struct Search<'a> {
    out: &'a BodyTypes,
    /// The types with something private, and what is wrong with them.
    private: HashMap<Ty, String>,
    errors: Vec<RustError>,
}

/// The errors for the types in the body `decl` that have something private.
pub(super) fn check(sema: &Sema, out: &BodyTypes, decl: &BodyDecl<'_>) -> Vec<RustError> {
    let from = decl.scope.mod_id;
    let mut known: HashMap<Ty, Option<String>> = HashMap::default();
    let named = out.values.values().filter_map(|v| match v {
        Value::Const(_, args) => Some(args.iter().filter_map(Arg::ty)),
        _ => None,
    });
    let types = out.exprs.values().chain(out.pats.values()).copied();
    for ty in types.chain(named.flatten()) {
        if sema.tys.has(ty, HAS_HIDDEN) {
            known
                .entry(ty)
                .or_insert_with(|| sema.private_part(ty, from));
        }
    }
    let private = known.into_iter().filter_map(|(ty, why)| Some((ty, why?)));
    let private: HashMap<Ty, String> = private.collect();
    if private.is_empty() {
        return Vec::new();
    }
    let errors = Vec::new();
    let mut search = Search {
        out,
        private,
        errors,
    };
    for p in decl.params {
        if let FnParam::Typed { pat, .. } | FnParam::Variadic { pat, .. } = p {
            search.pat(pat);
        }
    }
    match decl.body {
        Body::Block(b) => search.block(b),
        Body::Value(e) => search.expr(e),
        Body::Asm(asm) => (asm.operands.iter()).for_each(|o| o.parts(&mut |p| search.part(p))),
    }
    search.errors
}

impl Search<'_> {
    /// Notes the error if `ty` has something private.
    fn is_private(&mut self, ty: Option<&Ty>, span: Span) -> bool {
        let why = ty.and_then(|ty| self.private.get(ty));
        let error = why.map(|why| RustError::new(Phase::Sema, span, why.clone()));
        let is_private = error.is_some();
        self.errors.extend(error);
        is_private
    }

    fn has_private_value(&mut self, e: &Expr) -> bool {
        let key: Key = expr_key(e);
        let out = self.out;
        match out.values.get(&key) {
            Some(Value::Const(_, args)) => {
                let mut types = args.iter().filter_map(Arg::ty);
                types.any(|ty| self.is_private(Some(&ty), e.span))
            }
            _ => false,
        }
    }

    fn part(&mut self, part: ExprPart<'_>) {
        match part {
            ExprPart::Expr(e) => self.expr(e),
            ExprPart::Block(b) => self.block(b),
        }
    }

    fn block(&mut self, b: &Block) {
        for s in &b.stmts {
            match &s.kind {
                StmtKind::Expr { expr, .. } => self.expr(expr),
                StmtKind::Let(l) => {
                    let out = self.out;
                    // What the variables get says it already.
                    if let Some(init) = &l.init {
                        let ty = out.exprs.get(&expr_key(init));
                        if self.is_private(ty, init.span) {
                            continue;
                        }
                        self.expr(init);
                    }
                    self.pat(&l.pat);
                    l.else_blk.iter().for_each(|b| self.block(b));
                }
            }
        }
        b.tail.iter().for_each(|e| self.expr(e));
    }

    fn expr(&mut self, e: &Expr) {
        let out = self.out;
        // The value of an assignment and of a `match` says it already.
        let first = match &e.kind {
            ExprKind::Assign { rhs, .. } => Some(&**rhs),
            ExprKind::Match { scrutinee, .. } => Some(&**scrutinee),
            _ => None,
        };
        if first.is_some_and(|x| self.is_private(out.exprs.get(&expr_key(x)), x.span))
            || self.is_private(out.exprs.get(&expr_key(e)), e.span)
            || self.has_private_value(e)
        {
            return;
        }
        match &e.kind {
            ExprKind::Match { arms, .. } => arms.iter().for_each(|a| self.pat(&a.pat)),
            ExprKind::IfLet(i) => self.pat(&i.pat),
            ExprKind::WhileLet(w) => self.pat(&w.pat),
            ExprKind::Let { pat, .. } => self.pat(pat),
            ExprKind::For(f) => self.pat(&f.pat),
            ExprKind::Closure(c) => c.params.iter().for_each(|p| self.pat(&p.pat)),
            _ => {}
        }
        e.parts(&mut |part| self.part(part));
    }

    /// The first pattern in `pat` whose type has something private.
    fn pat(&mut self, pat: &Pat) {
        let out = self.out;
        pat.any(&mut |p| self.is_private(out.pats.get(&pat_key(p)), p.span));
    }
}
