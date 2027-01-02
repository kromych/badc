//! Whether the patterns of a `match` cover every value, and those of bindings without an
//! alternative as well. The algorithm is that of Maranget, "Warnings for pattern matching"
//! (2007): the values of the first column of a matrix of patterns are split by constructor.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use super::body::*;
use super::defs::*;
use super::expr::{is_rest, takes_apart};
use super::select::{Cx, Holds};
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::{HirPat, HirPatKind, HirRest};
use crate::rust::sema::constant::Constant;
use crate::rust::sema::value::ConstVal;
use crate::rust::span::Span;
use crate::rust::types::{FloatKind, IntKind, Word};

/// The number of rows that a `match` may visit.
const MAX_STEPS: usize = 1 << 24;

/// The constructor of the values that a pattern matches.
enum Ctor {
    Wild,
    /// The fields are the alternatives.
    Or,
    /// `&p`. A pattern without it matches what a reference refers to.
    Deref,
    /// The only constructor of a struct, a union, or a tuple.
    Single,
    Variant(u32),
    /// Integers, characters, and `bool`.
    Range {
        lo: Option<i128>,
        hi: Option<i128>,
        inclusive: bool,
    },
    /// At least, or exactly, as many elements as there are fields.
    Slice {
        is_open: bool,
    },
    /// A value of a type whose values are not listed.
    Value,
}

/// The position of a field, or its distance from the end.
#[derive(Clone, Copy)]
enum At {
    Start(usize),
    End(usize),
}

/// A pattern by its constructor and the fields that have patterns.
struct Decon {
    ctor: Ctor,
    fields: Vec<(At, Decon)>,
}

static WILD: Decon = Decon {
    ctor: Ctor::Wild,
    fields: Vec::new(),
};

impl Decon {
    fn new(ctor: Ctor, fields: Vec<(At, Decon)>) -> Self {
        Self { ctor, fields }
    }

    fn value(v: i128) -> Self {
        let (lo, hi, inclusive) = (Some(v), Some(v), true);
        Self::new(Ctor::Range { lo, hi, inclusive }, Vec::new())
    }

    fn matches_all(&self) -> bool {
        match self.ctor {
            Ctor::Wild => true,
            Ctor::Or => self.fields.iter().any(|(_, p)| p.matches_all()),
            Ctor::Deref | Ctor::Single => self.fields.iter().all(|(_, p)| p.matches_all()),
            _ => false,
        }
    }

    /// The patterns for `n` fields.
    fn spread(&self, n: usize) -> Vec<&Decon> {
        let mut out = vec![&WILD; n];
        for (at, p) in &self.fields {
            let i = match at {
                At::Start(i) => Some(*i),
                At::End(i) => n.checked_sub(*i),
            };
            if let Some(slot) = i.and_then(|i| out.get_mut(i)) {
                *slot = p;
            }
        }
        out
    }
}

/// `pats` as fields, with the omitted ones at `rest`.
fn positions(pats: Vec<Decon>, rest: Option<usize>) -> Vec<(At, Decon)> {
    let n = pats.len();
    let fields = pats.into_iter().enumerate().map(|(i, p)| match rest {
        Some(r) if i >= r => (At::End(n - i), p),
        _ => (At::Start(i), p),
    });
    fields.collect()
}

/// The values of a column that a pattern matches all of or none of.
#[derive(Clone)]
enum Split {
    Single,
    Deref,
    Variant(u32),
    /// Integers by [`order`].
    Range(u128, u128),
    /// Exactly `len` elements, or at least `len` with that many of them from the end.
    Slice {
        len: usize,
        open: Option<usize>,
    },
    /// The variants that the crate of the type may add.
    Added,
    Never,
}

#[derive(Clone, Copy)]
struct Column {
    ty: Ty,
    /// Whether the memory holds a value of the type. An empty type can only be left out then.
    is_valid: bool,
    is_root: bool,
}

/// The number of patterns that a message lists.
const SHOWN: usize = 3;

/// Combinations of patterns that are not covered: the first ones, and how many there are.
#[derive(Default)]
struct Missing {
    first: Vec<Vec<String>>,
    count: usize,
}

impl Missing {
    fn push(&mut self, patterns: Vec<String>, count: usize) {
        if self.first.len() < SHOWN {
            self.first.push(patterns);
        }
        self.count = self.count.saturating_add(count);
    }
}

/// The values of an integer type in the order of `u128`.
fn order(kind: IntKind, v: i128) -> u128 {
    match kind.signed() {
        true => (v as u128) ^ (1 << 127),
        false => v as u128,
    }
}

/// The values of a type that ranges can cover, and those outside of a range without ends. The
/// width of `isize` and `usize` is not known to `match`.
fn domain(kind: IntKind) -> (u128, u128) {
    match kind.portable() {
        None => (0, u128::MAX),
        Some(fixed) => {
            let (min, max) = fixed.limits();
            (order(kind, min), order(kind, max))
        }
    }
}

/// Checks that the type of a constant that is a pattern has `==`.
fn has_equality(cx: &mut Cx<'_>, v: &Value, span: Span) -> Res<()> {
    let (Value::Const(def, args), Some(trait_id)) = (v, cx.sema.core_trait_id("cmp", "PartialEq"))
    else {
        return Ok(());
    };
    let ty = cx.sema.def_info(*def)?.sig.ret;
    let ty = cx.sema.tys.subst(ty, args);
    let ty = cx.normalize(ty);
    let args = Rc::new([Arg::Ty(ty), Arg::Ty(ty)]);
    if cx.holds(&Pred::Trait(TraitRef { trait_id, args }), 0) == Holds::Yes {
        return Ok(());
    }
    let ty = cx.show(ty);
    let message = format!("constant of non-structural type `{ty}` in a pattern");
    Err(RustError::new(Phase::Sema, span, message))
}

/// The value of a constant that is a pattern. It has to be known before the values of the
/// parameters in scope are (Reference, `patterns.const.generic`).
fn constant(cx: &mut Cx<'_>, v: &Value, span: Span) -> Res<Constant> {
    let open = HAS_VAR | HAS_PARAM | HAS_PROJ | HAS_LOCAL;
    let known = match v {
        Value::Const(def, args) if !cx.sema.tys.args_have(args, open) => {
            Some((*def, Rc::clone(args)))
        }
        Value::Const(def, args) => cx.known_constant(*def, args)?,
        _ => None,
    };
    let Some((def, args)) = known else {
        let msg = match v {
            Value::Local(_) => "runtime values cannot be referenced in patterns",
            Value::ConstParam(_) => "constant parameters cannot be referenced in patterns",
            _ => "constant pattern cannot depend on generic parameters",
        };
        return Err(RustError::new(Phase::Sema, span, msg));
    };
    cx.sema.const_value(def, &args)
}

/// Reports the first constant in a pattern that cannot be one (Reference, `patterns.const`).
pub(super) fn check_constants(
    cx: &mut Cx<'_>,
    out: &BodyTypes,
    constants: &[ConstantPat],
) -> Res<()> {
    for c in constants {
        if let Some(v) = out.values.get(&c.key) {
            has_equality(cx, v, c.span)?;
            let (value, ty) = constant(cx, v, c.span)?;
            cx.sema.const_pat(&value, ty, c.span)?;
        }
    }
    Ok(())
}

/// The errors for each `match` and each binding of `decl` that leaves out a value.
pub(super) fn check(cx: &mut Cx<'_>, out: &BodyTypes, decl: &BodyDecl<'_>) -> Vec<RustError> {
    let features = cx.krate.as_ref().map(|k| &k.features);
    let mut c = Check {
        omits_empty: features.is_some_and(|f| f.contains("exhaustive_patterns")),
        cx,
        out,
        mod_id: decl.scope.mod_id,
        steps: 0,
        found: Vec::new(),
    };
    for p in decl.params {
        if let FnParam::Typed { pat, .. } | FnParam::Variadic { pat, .. } = p {
            c.binding(pat, None, "function argument");
        }
    }
    match decl.body {
        Body::Block(b) => c.block(b),
        Body::Value(e) => c.expr(e),
        Body::Asm(asm) => asm
            .operands
            .iter()
            .for_each(|o| o.parts(&mut |p| c.part(p))),
    }
    c.found
}

impl Cx<'_> {
    fn field_types(&mut self, id: AdtId, variant: u32, args: &Args) -> Res<Vec<Ty>> {
        let info = self.sema.adt_info(id)?;
        let fields = info
            .variants
            .get(variant as usize)
            .map_or(&[][..], |v| &v.fields);
        let types = fields.iter().map(|f| {
            let t = self.sema.tys.subst(f.ty, args);
            self.normalize(t)
        });
        Ok(types.collect())
    }

    /// Whether the variant has a field without values that is visible in the module `from`.
    fn is_empty_variant(&mut self, id: AdtId, variant: u32, args: &Args, from: usize) -> Res<bool> {
        let info = self.sema.adt_info(id)?;
        for (f, ty) in info.variants[variant as usize]
            .fields
            .iter()
            .zip(self.field_types(id, variant, args)?)
        {
            let is_visible = self.sema.is_vis_accessible(f.vis, info.mod_id, from);
            if is_visible && self.is_empty(ty, from)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether the type has no values, as far as the module `from` can tell. A reference can
    /// refer to memory without a value.
    pub(super) fn is_empty(&mut self, ty: Ty, from: usize) -> Res<bool> {
        let key = (from, ty);
        if let Some(&known) = self.sema.defs.empty.get(&key) {
            return Ok(known);
        }
        // The answer while a type that contains itself is looked at.
        self.sema.defs.empty.insert(key, false);
        let is_empty = match self.kind(ty) {
            TyKind::Never => true,
            TyKind::Tuple(ts) => {
                let mut any = false;
                for &t in ts.iter() {
                    any = any || self.is_empty(t, from)?;
                }
                any
            }
            TyKind::Array(t, Const::Value(n)) => n > 0 && self.is_empty(t, from)?,
            TyKind::Adt(id, args) => {
                let info = self.sema.adt_info(id)?;
                let mut all = !matches!(info.kind, AdtKind::Union);
                for v in 0..info.variants.len() as u32 {
                    all = all && self.is_empty_variant(id, v, &args, from)?;
                }
                all
            }
            _ => false,
        };
        self.sema.defs.empty.insert(key, is_empty);
        Ok(is_empty)
    }
}

struct Check<'a, 's> {
    cx: &'a mut Cx<'s>,
    out: &'a BodyTypes,
    mod_id: usize,
    /// `#![feature(exhaustive_patterns)]`: patterns for empty types can always be left out.
    omits_empty: bool,
    steps: usize,
    found: Vec<RustError>,
}

impl Check<'_, '_> {
    /// Whether the check has taken as many steps as it can.
    fn is_over(&self) -> bool {
        self.steps > MAX_STEPS
    }

    fn part(&mut self, part: ExprPart<'_>) {
        match part {
            ExprPart::Expr(e) => self.expr(e),
            ExprPart::Block(b) => self.block(b),
        }
    }

    fn block(&mut self, b: &Block) {
        for s in &b.stmts {
            if let StmtKind::Let(l) = &s.kind {
                match l.else_blk {
                    Some(_) => self.condition(&l.pat),
                    None => self.binding(&l.pat, l.init.as_ref(), "local binding"),
                }
            }
        }
        b.parts(&mut |p| self.part(p));
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Match {
                scrutinee, arms, ..
            } => self.arms(scrutinee, arms),
            ExprKind::IfLet(i) => self.condition(&i.pat),
            ExprKind::WhileLet(w) => self.condition(&w.pat),
            ExprKind::Let { pat, .. } => self.condition(pat),
            ExprKind::Assign { lhs, .. } => {
                let is_unit = matches!(self.out.values.get(&expr_key(lhs)), Some(Value::Unit(..)));
                let is_pattern = is_unit || takes_apart(lhs);
                if let (Some(&ty), true) = (self.out.exprs.get(&expr_key(lhs)), is_pattern) {
                    let to = self.target(lhs);
                    let missing = to.and_then(|d| self.missing(vec![&d], ty, true));
                    self.report(
                        missing,
                        lhs.span,
                        |names| refutable("assignment", names),
                        "",
                    );
                }
            }
            ExprKind::For(f) => self.binding(&f.pat, None, "`for` loop binding"),
            ExprKind::Closure(c) => {
                for p in &c.params {
                    self.binding(&p.pat, None, "closure argument");
                }
            }
            _ => {}
        }
        e.parts(&mut |p| self.part(p));
    }

    /// A pattern that can leave out values.
    fn condition(&mut self, p: &Pat) {
        if self.is_over() {
            return;
        }
        let read = self.decon(p).map(|_| Missing::default());
        self.report(read, p.span, |_| String::new(), "");
    }

    fn binding(&mut self, p: &Pat, from: Option<&Expr>, what: &str) {
        if self.is_over() || matches!(p.kind, PatKind::Wildcard) {
            return;
        }
        let missing = self.decon(p).and_then(|d| {
            if d.matches_all() {
                return Ok(Missing::default());
            }
            let Some(&ty) = self.out.pats.get(&pat_key(p)) else {
                return Ok(Missing::default());
            };
            let is_valid = from.is_none_or(|e| self.is_valid(e));
            self.missing(vec![&d], ty, is_valid)
        });
        let help = match what {
            "local binding" => "`let ... else` says what happens with the other values",
            _ => "",
        };
        self.report(missing, p.span, |names| refutable(what, names), help);
    }

    /// The left side of an assignment that takes a value apart.
    fn target(&mut self, e: &Expr) -> Res<Decon> {
        let list = |s: &mut Self, es: &[Expr]| -> Res<Vec<(At, Decon)>> {
            let rest = es.iter().position(is_rest);
            let own = es.iter().filter(|e| !is_rest(e));
            let own: Res<Vec<Decon>> = own.map(|e| s.target(e)).collect();
            Ok(positions(own?, rest))
        };
        let (ctor, fields) = match &e.kind {
            ExprKind::Tuple(es) => (Ctor::Single, list(self, es)?),
            ExprKind::Array(es) => {
                let is_open = es.iter().any(is_rest);
                (Ctor::Slice { is_open }, list(self, es)?)
            }
            _ => match self.out.variants.get(&expr_key(e)) {
                Some(v) => {
                    let (adt, index) = (v.adt, v.index);
                    let ctor = self.ctor(adt, index)?;
                    let fields = match &e.kind {
                        ExprKind::Call { args, .. } => list(self, args)?,
                        ExprKind::StructLit(s) => {
                            let mut fields = Vec::with_capacity(s.fields.len());
                            for (name, x) in &s.fields {
                                let at = self.field_at(adt, index, name)?;
                                fields.push((At::Start(at), self.target(x)?));
                            }
                            fields
                        }
                        _ => Vec::new(),
                    };
                    (ctor, fields)
                }
                None => match self.out.values.get(&expr_key(e)) {
                    Some(&Value::Unit(adt, index)) => (self.ctor(adt, index)?, Vec::new()),
                    _ => (Ctor::Wild, Vec::new()),
                },
            },
        };
        Ok(Decon::new(ctor, fields))
    }

    fn field_at(&mut self, adt: AdtId, variant: u32, name: &str) -> Res<usize> {
        let name = self.cx.sema.tys.symbol(name);
        let info = self.cx.sema.adt_info(adt)?;
        let fields = &info.variants[variant as usize].fields;
        // The checker has reported a name that no field has.
        Ok(fields
            .iter()
            .position(|f| f.name == name)
            .unwrap_or(fields.len()))
    }

    fn ctor(&mut self, adt: AdtId, index: u32) -> Res<Ctor> {
        Ok(match self.cx.sema.adt_info(adt)?.kind {
            AdtKind::Enum => Ctor::Variant(index),
            _ => Ctor::Single,
        })
    }

    fn arms(&mut self, scrutinee: &Expr, arms: &[MatchArm]) {
        if self.is_over() {
            return;
        }
        let is_empty = arms.is_empty();
        // The ranges of an arm with a guard are checked, too, though it covers no value for sure.
        let pats: Res<Vec<Decon>> = arms.iter().map(|a| self.decon(&a.pat)).collect();
        let missing = pats.and_then(|pats| {
            let all = pats.into_iter().zip(arms);
            let pats: Vec<Decon> = all
                .filter(|(_, a)| a.guard.is_none())
                .map(|(p, _)| p)
                .collect();
            if pats.iter().any(Decon::matches_all) {
                return Ok(Missing::default());
            }
            let Some(&ty) = self.out.exprs.get(&expr_key(scrutinee)) else {
                return Ok(Missing::default());
            };
            let is_valid = self.is_valid(scrutinee);
            let missing = self.missing(pats.iter().collect(), ty, is_valid)?;
            let is_enum = matches!(self.cx.kind(ty), TyKind::Adt(id, _)
                if matches!(self.cx.sema.adt_info(id)?.kind, AdtKind::Enum));
            if is_empty && missing.count > 0 && !is_enum {
                let ty = self.cx.sema.show_ty(ty);
                let msg = format!("non-exhaustive patterns: type `{ty}` is non-empty");
                return Err(RustError::new(Phase::Sema, scrutinee.span, msg));
            }
            Ok(missing)
        });
        let message = |names: &str| format!("non-exhaustive patterns: {names} not covered");
        let help = "an arm with the pattern `_` takes what the others leave";
        self.report(missing, scrutinee.span, message, help);
    }

    /// Reports what is `missing` with the message `msg`, and `help` if there is any.
    fn report(
        &mut self,
        missing: Res<Missing>,
        at: Span,
        msg: impl Fn(&str) -> String,
        help: &str,
    ) {
        let found = missing.map_err(|e| e.or_at(at)).and_then(|missing| {
            let shown = missing.first.iter().map(|p| format!("`{}`", p.join("")));
            let shown: Vec<String> = shown.collect();
            let list = match shown.split_last() {
                None => return Ok(()),
                Some(_) if missing.count > shown.len() => {
                    let more = missing.count - shown.len();
                    format!("{} and {more} more", shown.join(", "))
                }
                Some((one, [])) => one.clone(),
                Some((last, others)) => format!("{} and {last}", others.join(", ")),
            };
            let error = RustError::new(Phase::Sema, at, msg(&list));
            Err(match help {
                "" => error,
                help => error.with_note(Span::DUMMY, help),
            })
        });
        self.found.extend(found.err());
    }

    /// Whether reading `e` needs a value of its type to be there: not behind a pointer or in a
    /// union.
    fn is_valid(&mut self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Unary {
                op: UnaryOp::Deref, ..
            } => false,
            ExprKind::Path { .. } => {
                !matches!(self.out.values.get(&expr_key(e)), Some(Value::Static(_)))
            }
            ExprKind::Field { base, .. } | ExprKind::Index { base, .. } if self.out.is_place(e) => {
                let is_index = matches!(e.kind, ExprKind::Index { .. });
                let (field, derefs) = self.out.fields.get(&expr_key(e)).copied().unwrap_or((0, 0));
                let is_overloaded = is_index && field != 0;
                let ty = self.out.exprs.get(&expr_key(base)).copied();
                derefs == 0
                    && !is_overloaded
                    && !ty.is_some_and(|t| self.is_union(t))
                    && self.is_valid(base)
            }
            _ => true,
        }
    }

    fn all(&mut self, pats: &[Pat]) -> Res<Vec<Decon>> {
        pats.iter().map(|p| self.decon(p)).collect()
    }

    fn decon(&mut self, p: &Pat) -> Res<Decon> {
        let pointers = self.out.pointers.get(&pat_key(p)).map_or(0, |ps| ps.len());
        let mut decon = self.target_decon(p)?;
        for _ in 0..pointers {
            decon = Decon::new(Ctor::Deref, vec![(At::Start(0), decon)]);
        }
        Ok(decon)
    }

    /// The pattern `p` without the pointers that it looks through.
    fn target_decon(&mut self, p: &Pat) -> Res<Decon> {
        let key = pat_key(p);
        Ok(match &p.kind {
            PatKind::Wildcard | PatKind::Rest => Decon::new(Ctor::Wild, Vec::new()),
            PatKind::Ident { subpat, .. } => match subpat {
                Some(p) => self.decon(p)?,
                None if self.out.bindings.contains_key(&key) => Decon::new(Ctor::Wild, Vec::new()),
                None => self.named(p, Vec::new())?,
            },
            PatKind::Path(..) | PatKind::QualifiedPath(_) => self.named(p, Vec::new())?,
            PatKind::TupleStruct(t) => {
                let fields = self.all(&t.elems)?;
                self.named(p, positions(fields, t.rest_pos))?
            }
            PatKind::Struct(s) => {
                let Some((adt, index)) = self.out.variants.get(&key).map(|v| (v.adt, v.index))
                else {
                    return Ok(Decon::new(Ctor::Value, Vec::new()));
                };
                let mut fields = Vec::with_capacity(s.fields.len());
                for f in &s.fields {
                    let at = self.field_at(adt, index, &f.name)?;
                    fields.push((At::Start(at), self.decon(&f.pat)?));
                }
                Decon::new(self.ctor(adt, index)?, fields)
            }
            PatKind::Tuple { elems, rest_pos } => {
                let fields = positions(self.all(elems)?, rest_pos.map(|r| r as usize));
                Decon::new(Ctor::Single, fields)
            }
            PatKind::Slice(s) => {
                let mut fields = self.all(&s.prefix)?;
                fields.extend(self.all(&s.suffix)?);
                let is_open = s.rest.is_some();
                let fields = positions(fields, is_open.then_some(s.prefix.len()));
                Decon::new(Ctor::Slice { is_open }, fields)
            }
            PatKind::Ref { inner, .. } => {
                Decon::new(Ctor::Deref, vec![(At::Start(0), self.decon(inner)?)])
            }
            PatKind::Or(alts) => Decon::new(Ctor::Or, positions(self.all(alts)?, None)),
            PatKind::Lit(l) => match &**l {
                LitPat::Int { neg, value, .. } => {
                    let v = *value as i128;
                    let v = if *neg { v.wrapping_neg() } else { v };
                    let ty = self.out.pats.get(&pat_key(p)).copied();
                    Decon::value(match ty.map(|ty| self.cx.kind(ty)) {
                        Some(TyKind::Int(kind)) => kind.fixed(self.cx.sema.types.word()).wrap(v),
                        _ => v,
                    })
                }
                LitPat::Bool(b) => Decon::value(i128::from(*b)),
                LitPat::Char(c) => Decon::value(i128::from(u32::from(*c))),
                LitPat::Byte(b) => Decon::value(i128::from(*b)),
                LitPat::ByteStr(b) => byte_string(b),
                LitPat::Float { .. } | LitPat::Str(_) | LitPat::Invalid(_) => {
                    Decon::new(Ctor::Value, Vec::new())
                }
            },
            PatKind::Range { lo, hi, inclusive } => {
                let mut ends = [None, None];
                for (end, e) in ends.iter_mut().zip([lo, hi]) {
                    if let Some(e) = e {
                        *end = self.end(e)?;
                        if end.is_none() {
                            if let (Some(lo), Some(hi)) = (lo, hi) {
                                self.check_float_range([lo, hi], *inclusive, p.span)?;
                            }
                            return Ok(Decon::new(Ctor::Value, Vec::new()));
                        }
                    }
                }
                if let ([Some(first), Some(last)], Some(e)) = (ends, lo) {
                    self.check_range((e, first), last, *inclusive, p.span)?;
                }
                let [lo, hi] = ends;
                let inclusive = *inclusive || hi.is_none();
                Decon::new(Ctor::Range { lo, hi, inclusive }, Vec::new())
            }
        })
    }

    /// A range pattern matches at least one value (Reference, `patterns.range.constraint-nonempty`).
    fn check_range(
        &self,
        (e, first): (&Expr, i128),
        last: i128,
        inclusive: bool,
        span: Span,
    ) -> Res<()> {
        let ty = self.out.exprs.get(&expr_key(e));
        let kind = match ty.map(|&t| self.cx.sema.tys.kind(t)) {
            Some(TyKind::Int(kind)) => *kind,
            _ => IntKind::U32,
        };
        let (first, last) = (order(kind, first), order(kind, last));
        let is_empty = first > last || !inclusive && first == last;
        self.not_empty(is_empty, inclusive, span)
    }

    fn check_float_range(&mut self, ends: [&Expr; 2], inclusive: bool, span: Span) -> Res<()> {
        let [Some(first), Some(last)] = [self.float_end(ends[0])?, self.float_end(ends[1])?] else {
            return Ok(());
        };
        let is_empty = first > last || !inclusive && first == last;
        self.not_empty(is_empty, inclusive, span)
    }

    fn not_empty(&self, is_empty: bool, inclusive: bool, span: Span) -> Res<()> {
        let than = match inclusive {
            _ if !is_empty => return Ok(()),
            true => "less than or equal to",
            false => "less than",
        };
        let message = format!("lower bound for range pattern must be {than} upper bound");
        Err(RustError::new(Phase::Sema, span, message))
    }

    /// The end `e` of a range of floating-point numbers.
    fn float_end(&mut self, e: &Expr) -> Res<Option<f64>> {
        let ty = self.out.exprs.get(&expr_key(e)).map(|&t| self.cx.kind(t));
        Ok(match &e.kind {
            ExprKind::FloatLit(f) => {
                Some(f.rounded(matches!(ty, Some(TyKind::Float(FloatKind::F32)))))
            }
            ExprKind::Unary {
                op: UnaryOp::Neg,
                expr,
            } => self.float_end(expr)?.map(|f| -f),
            _ => match self.out.values.get(&expr_key(e)).cloned() {
                Some(v) => match constant(self.cx, &v, e.span)?.0 {
                    ConstVal::Float(f) => Some(f),
                    _ => None,
                },
                None => None,
            },
        })
    }

    /// The struct, variant, or constant that the path of `p` names.
    fn named(&mut self, p: &Pat, fields: Vec<(At, Decon)>) -> Res<Decon> {
        let key = pat_key(p);
        if let Some(v) = self.out.variants.get(&key) {
            let (adt, index) = (v.adt, v.index);
            return Ok(Decon::new(self.ctor(adt, index)?, fields));
        }
        match self.out.values.get(&key).cloned() {
            Some(v) => {
                let (cv, ty) = constant(self.cx, &v, p.span)?;
                let p = self.cx.sema.const_pat(&cv, ty, p.span)?;
                Ok(hir_decon(&p))
            }
            None => Ok(Decon::new(Ctor::Value, Vec::new())),
        }
    }

    /// The end of a range of integers or characters.
    fn end(&mut self, e: &Expr) -> Res<Option<i128>> {
        Ok(match &e.kind {
            ExprKind::IntLit { value, .. } => Some(value.get() as i128),
            ExprKind::CharLit(c) => Some(i128::from(u32::from(*c))),
            ExprKind::ByteLit(b) => Some(i128::from(*b)),
            ExprKind::Unary {
                op: UnaryOp::Neg,
                expr,
            } => self.end(expr)?.map(i128::wrapping_neg),
            _ => match self.out.values.get(&expr_key(e)).cloned() {
                Some(v) => constant(self.cx, &v, e.span)?.0.as_i128(),
                None => None,
            },
        })
    }

    /// The patterns that `rows` do not cover.
    fn missing(&mut self, rows: Vec<&Decon>, ty: Ty, is_valid: bool) -> Res<Missing> {
        let rows = rows.into_iter().map(|p| vec![p]).collect();
        let is_root = true;
        let root = Column {
            ty,
            is_valid,
            is_root,
        };
        self.uncovered(rows, &[root])
    }

    /// The combinations of patterns, one for each column, that no row covers.
    fn uncovered(&mut self, rows: Vec<Vec<&Decon>>, cols: &[Column]) -> Res<Missing> {
        self.steps += 1 + rows.len();
        if self.steps > MAX_STEPS {
            let msg = "reached pattern complexity limit";
            return Err(RustError::new(Phase::Sema, Span::DUMMY, msg));
        }
        let Some((col, rest)) = cols.split_first() else {
            let mut out = Missing::default();
            if rows.is_empty() {
                out.push(Vec::new(), 1);
            }
            return Ok(out);
        };
        let rows = with_alternatives(rows);
        let ty = self.cx.normalize(col.ty);
        let is_wild = |r: &Vec<&Decon>| matches!(r[0].ctor, Ctor::Wild);
        let tested: Vec<&Decon> = rows.iter().filter(|r| !is_wild(r)).map(|r| r[0]).collect();
        let int = self.int_kind(ty);
        let Some(splits) = self.splits(ty, &tested)? else {
            return self.without(rows, rest, vec![String::from("_")]);
        };
        let (present, others): (Vec<Split>, Vec<Split>) = splits
            .into_iter()
            .partition(|s| tested.iter().any(|p| covers(s, p, int)));
        let mut missing = Vec::with_capacity(others.len());
        for s in others {
            let may_omit =
                self.omits_empty || col.is_valid || col.is_root && matches!(s, Split::Never);
            if !may_omit || !self.is_empty_split(ty, &s)? {
                missing.push(s);
            }
        }
        if !missing.is_empty() {
            let is_number = matches!(self.cx.kind(ty), TyKind::Int(_) | TyKind::Char);
            let is_listed = col.is_root && !is_number || !tested.is_empty();
            let names = match is_listed && !missing.iter().any(|s| matches!(s, Split::Added)) {
                true => {
                    let mut names = Vec::with_capacity(missing.len());
                    for s in &missing {
                        let wild = vec![String::from("_"); self.fields(ty, s)?.len()];
                        names.push(self.show(ty, s, wild)?);
                    }
                    names
                }
                false => vec![String::from("_")],
            };
            return self.without(rows, rest, names);
        }
        let mut out = Missing::default();
        for s in present {
            let is_valid = col.is_valid && !matches!(s, Split::Deref) && !self.is_union(ty);
            let own = self.fields(ty, &s)?.into_iter().map(|ty| Column {
                ty,
                is_valid,
                is_root: false,
            });
            let own: Vec<Column> = own.collect();
            let n = own.len();
            let cols: Vec<Column> = own.into_iter().chain(rest.iter().copied()).collect();
            let rows = rows.iter().filter(|r| covers(&s, r[0], int)).map(|r| {
                let mut row = r[0].spread(n);
                row.extend_from_slice(&r[1..]);
                row
            });
            let found = self.uncovered(rows.collect(), &cols)?;
            for mut w in found.first {
                let after = w.split_off(n);
                let mut one = vec![self.show(ty, &s, w)?];
                one.extend(after);
                out.push(one, 0);
            }
            out.count = out.count.saturating_add(found.count);
        }
        Ok(out)
    }

    /// What the rows leave out that match every value of the first column, for values of the
    /// patterns `names` there.
    fn without(
        &mut self,
        rows: Vec<Vec<&Decon>>,
        rest: &[Column],
        names: Vec<String>,
    ) -> Res<Missing> {
        let rows = rows.into_iter().filter(|r| matches!(r[0].ctor, Ctor::Wild));
        let found = self.uncovered(rows.map(|r| r[1..].to_vec()).collect(), rest)?;
        let mut out = Missing::default();
        for n in names {
            for f in &found.first {
                let mut one = vec![n.clone()];
                one.extend(f.iter().cloned());
                out.push(one, 0);
            }
            out.count = out.count.saturating_add(found.count);
        }
        Ok(out)
    }

    /// The integer kind of the values, with characters and `bool` as `u32` and `u8`.
    fn int_kind(&self, ty: Ty) -> IntKind {
        match self.cx.kind(ty) {
            TyKind::Int(k) => k,
            TyKind::Bool => IntKind::U8,
            _ => IntKind::U32,
        }
    }

    /// The values of the type by constructor, as finely as the patterns `tested` differ. `None`:
    /// only a pattern for every value covers them.
    fn splits(&mut self, ty: Ty, tested: &[&Decon]) -> Res<Option<Vec<Split>>> {
        Ok(Some(match self.cx.kind(ty) {
            TyKind::Ref(..) => vec![Split::Deref],
            TyKind::Tuple(_) => vec![Split::Single],
            TyKind::Never => vec![Split::Never],
            TyKind::Bool => vec![Split::Range(1, 1), Split::Range(0, 0)],
            TyKind::Char => {
                let parts = [(0, 0xd7ff), (0xe000, 0x10_ffff)];
                parts
                    .iter()
                    .flat_map(|&d| split_range(d, tested, IntKind::U32))
                    .collect()
            }
            TyKind::Int(k) => split_range(domain(k), tested, k),
            TyKind::Slice(_) => split_lengths(None, tested),
            TyKind::Array(_, Const::Value(n)) => split_lengths(Some(n as usize), tested),
            TyKind::Array(..) => split_lengths(None, tested),
            TyKind::Adt(..) if tested.iter().any(|p| matches!(p.ctor, Ctor::Deref)) => {
                vec![Split::Deref]
            }
            TyKind::Adt(id, _) => {
                let info = self.cx.sema.adt_info(id)?;
                if !matches!(info.kind, AdtKind::Enum) {
                    return Ok(Some(vec![Split::Single]));
                }
                let n = info.variants.len() as u32;
                let mut out: Vec<Split> = (0..n).map(Split::Variant).collect();
                let root = |m: usize| self.cx.sema.modules[m].crate_root;
                if info.is_open && root(info.mod_id) != root(self.mod_id) {
                    out.push(Split::Added);
                } else if n == 0 {
                    out.push(Split::Never);
                }
                out
            }
            _ => return Ok(None),
        }))
    }

    fn is_union(&mut self, ty: Ty) -> bool {
        match self.cx.kind(ty) {
            TyKind::Adt(id, _) => {
                let info = self.cx.sema.adt_info(id);
                info.is_ok_and(|i| matches!(i.kind, AdtKind::Union))
            }
            _ => false,
        }
    }

    /// The types of the fields that the values of `s` have.
    fn fields(&mut self, ty: Ty, s: &Split) -> Res<Vec<Ty>> {
        Ok(match (self.cx.kind(ty), s) {
            (_, Split::Deref) => self.cx.deref(ty).into_iter().collect(),
            (TyKind::Tuple(ts), Split::Single) => ts.to_vec(),
            (TyKind::Slice(t) | TyKind::Array(t, _), Split::Slice { len, .. }) => vec![t; *len],
            (TyKind::Adt(id, args), Split::Single) => self.cx.field_types(id, 0, &args)?,
            (TyKind::Adt(id, args), Split::Variant(v)) => self.cx.field_types(id, *v, &args)?,
            _ => Vec::new(),
        })
    }

    fn is_empty_split(&mut self, ty: Ty, s: &Split) -> Res<bool> {
        match (s, self.cx.kind(ty)) {
            (Split::Never, _) => Ok(true),
            (Split::Variant(v), TyKind::Adt(id, args)) => {
                self.cx.is_empty_variant(id, *v, &args, self.mod_id)
            }
            (Split::Slice { len: 1.., .. }, TyKind::Slice(t)) => self.cx.is_empty(t, self.mod_id),
            (Split::Slice { .. }, TyKind::Slice(_)) => Ok(false),
            (Split::Single | Split::Slice { .. }, _) => self.cx.is_empty(ty, self.mod_id),
            _ => Ok(false),
        }
    }

    /// The pattern of the values of `s` with the patterns `fields`.
    fn show(&mut self, ty: Ty, s: &Split, fields: Vec<String>) -> Res<String> {
        Ok(match (self.cx.kind(ty), s) {
            (TyKind::Ref(is_mut, _), _) => {
                let mutable = if is_mut { "mut " } else { "" };
                format!("&{mutable}{}", fields.join(""))
            }
            (TyKind::Tuple(_), _) if fields.len() == 1 => format!("({},)", fields[0]),
            (TyKind::Tuple(_), _) => format!("({})", fields.join(", ")),
            (kind, Split::Slice { open, len }) => {
                let mut parts = fields;
                if let Some(end) = open {
                    let (mut first, mut last) = (len - end, len - end);
                    if matches!(kind, TyKind::Array(..)) {
                        // `..` stands for the elements beside it that can have any value.
                        while first > 0 && parts[first - 1] == "_" {
                            first -= 1;
                        }
                        while last < parts.len() && parts[last] == "_" {
                            last += 1;
                        }
                    }
                    parts.splice(first..last, [String::from("..")]);
                }
                format!("[{}]", parts.join(", "))
            }
            (_, Split::Deref) => format!("deref!({})", fields.join("")),
            (kind, Split::Range(lo, hi)) => show_range(&kind, *lo, *hi, self.cx.sema.types.word()),
            (TyKind::Adt(id, _), Split::Single) => self.show_fields(id, 0, fields)?,
            (TyKind::Adt(id, _), Split::Variant(v)) => self.show_fields(id, *v, fields)?,
            _ => String::from("_"),
        })
    }

    fn show_fields(&mut self, id: AdtId, variant: u32, fields: Vec<String>) -> Res<String> {
        let info = self.cx.sema.adt_info(id)?;
        let v = &info.variants[variant as usize];
        let adt = self.cx.sema.name_of(Name::Adt(id));
        let own = match info.kind {
            AdtKind::Enum => String::from(self.cx.sema.tys.name(v.name)),
            _ => adt.clone(),
        };
        let is_core = |m: &str, n: &str| self.cx.sema.core_adt(m, n) == Some(id);
        let name = match info.kind {
            AdtKind::Enum if !is_core("option", "Option") && !is_core("result", "Result") => {
                format!("{adt}::{own}")
            }
            _ => own,
        };
        Ok(match v.ctor {
            CtorKind::Unit => name,
            CtorKind::Tuple => format!("{name}({})", fields.join(", ")),
            CtorKind::Named => {
                let named = v.fields.iter().zip(fields).filter(|(_, p)| p != "_");
                let mut parts: Vec<String> = named
                    .map(|(f, p)| format!("{}: {p}", self.cx.sema.tys.name(f.name)))
                    .collect();
                if parts.len() < v.fields.len() {
                    parts.push(String::from(".."));
                }
                format!("{name} {{ {} }}", parts.join(", "))
            }
        })
    }
}

fn refutable(what: &str, names: &str) -> String {
    format!("refutable pattern in {what}: {names} not covered")
}

/// The rows with one for each alternative of the first pattern.
fn with_alternatives(rows: Vec<Vec<&Decon>>) -> Vec<Vec<&Decon>> {
    fn add<'p>(row: Vec<&'p Decon>, out: &mut Vec<Vec<&'p Decon>>) {
        if !matches!(row[0].ctor, Ctor::Or) {
            return out.push(row);
        }
        for (_, p) in &row[0].fields {
            let mut one = row.clone();
            one[0] = p;
            add(one, out);
        }
    }
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        add(r, &mut out);
    }
    out
}

/// The first and the last value of a range, or `None` if it is empty.
fn ends(p: &Decon, kind: IntKind) -> Option<(u128, u128)> {
    let Ctor::Range { lo, hi, inclusive } = p.ctor else {
        return None;
    };
    let (first, last) = domain(kind);
    let lo = lo.map_or(first, |v| order(kind, v));
    let hi = match hi {
        None => last,
        Some(v) if inclusive => order(kind, v),
        Some(v) => order(kind, v).checked_sub(1)?,
    };
    (lo <= hi).then_some((lo, hi))
}

/// Whether `p` matches the values of `s`.
fn covers(s: &Split, p: &Decon, kind: IntKind) -> bool {
    match (s, &p.ctor) {
        (_, Ctor::Wild) => true,
        (Split::Single, Ctor::Single) => true,
        (Split::Deref, Ctor::Deref) => true,
        (Split::Variant(a), Ctor::Variant(b)) => a == b,
        (Split::Range(lo, hi), Ctor::Range { .. }) => {
            ends(p, kind).is_some_and(|(a, b)| a <= *lo && *hi <= b)
        }
        (Split::Slice { len, open }, Ctor::Slice { is_open }) => match is_open {
            true => p.fields.len() <= *len,
            false => p.fields.len() == *len && open.is_none(),
        },
        _ => false,
    }
}

/// `all` divided at the ends of the ranges `tested`.
fn split_range(all: (u128, u128), tested: &[&Decon], kind: IntKind) -> Vec<Split> {
    let mut starts = vec![all.0];
    for (lo, hi) in tested.iter().filter_map(|p| ends(p, kind)) {
        starts.push(lo);
        starts.extend(hi.checked_add(1));
    }
    starts.retain(|s| (all.0..=all.1).contains(s));
    starts.sort_unstable();
    starts.dedup();
    let next = starts.iter().skip(1).map(|s| s - 1).chain([all.1]);
    let parts = starts.iter().zip(next);
    parts.map(|(&lo, hi)| Split::Range(lo, hi)).collect()
}

/// The lengths that the patterns `tested` tell apart. All lengths from the last one on match
/// alike.
fn split_lengths(len: Option<usize>, tested: &[&Decon]) -> Vec<Split> {
    let (mut fixed, mut start, mut end) = (0, 0, 0);
    for p in tested {
        let Ctor::Slice { is_open } = p.ctor else {
            continue;
        };
        if !is_open {
            fixed = fixed.max(p.fields.len() + 1);
            continue;
        }
        for (at, _) in &p.fields {
            match at {
                At::Start(i) => start = start.max(i + 1),
                At::End(i) => end = end.max(*i),
            }
        }
    }
    let last = fixed.max(start + end);
    let open = Some(end);
    match len {
        Some(n) if n > last => vec![Split::Slice { len: last, open }],
        Some(len) => vec![Split::Slice { len, open: None }],
        None => {
            let fixed = (0..last).map(|len| Split::Slice { len, open: None });
            fixed.chain([Split::Slice { len: last, open }]).collect()
        }
    }
}

fn show_range(kind: &TyKind, lo: u128, hi: u128, word: Word) -> String {
    let int = match kind {
        TyKind::Int(k) => *k,
        TyKind::Bool => return (lo != 0).to_string(),
        _ => {
            let c = |v: u128| {
                u32::try_from(v)
                    .ok()
                    .and_then(char::from_u32)
                    .unwrap_or('_')
            };
            return match lo == hi {
                true => format!("{:?}", c(lo)),
                false => format!("{:?}..={:?}", c(lo), c(hi)),
            };
        }
    };
    let name = int.name();
    let (min, max) = int.fixed(word).limits();
    let (first, last) = (order(int, min), order(int, max));
    if (lo, hi) == domain(int) {
        return String::from("_");
    }
    if lo > last {
        return format!("{name}::MAX..");
    }
    if hi < first {
        return format!("..{name}::MIN");
    }
    let show = |v: u128| match v {
        _ if v == last => format!("{name}::MAX"),
        _ if v == first && int.signed() => format!("{name}::MIN"),
        _ if int.signed() => format!("{}_{name}", (v ^ (1 << 127)) as i128),
        _ => format!("{v}_{name}"),
    };
    match (lo == hi, hi > last) {
        (true, _) => show(lo),
        (_, true) => format!("{}..", show(lo)),
        _ if lo < first => format!("..={}", show(hi)),
        _ => format!("{}..={}", show(lo), show(hi)),
    }
}

/// The pattern of a constant.
fn hir_decon(p: &HirPat) -> Decon {
    let fields = |ps: &[(usize, HirPat)]| -> Vec<(At, Decon)> {
        let fields = ps.iter().map(|(i, p)| (At::Start(*i), hir_decon(p)));
        fields.collect()
    };
    let list = |ps: &[HirPat]| positions(ps.iter().map(hir_decon).collect(), None);
    match &p.kind {
        HirPatKind::Wildcard => Decon::new(Ctor::Wild, Vec::new()),
        HirPatKind::Binding { subpat, .. } => match subpat {
            Some(p) => hir_decon(p),
            None => Decon::new(Ctor::Wild, Vec::new()),
        },
        HirPatKind::IntLit(v) => Decon::value(*v),
        HirPatKind::BoolLit(b) => Decon::value(i128::from(*b)),
        HirPatKind::IntRange(r) => {
            let (lo, hi, inclusive) = (Some(r.lo), Some(r.hi), r.inclusive);
            Decon::new(Ctor::Range { lo, hi, inclusive }, Vec::new())
        }
        HirPatKind::EnumVariant(v) => {
            Decon::new(Ctor::Variant(v.variant_idx as u32), fields(&v.fields))
        }
        HirPatKind::Struct { fields: ps } | HirPatKind::Tuple { elems: ps } => {
            Decon::new(Ctor::Single, fields(ps))
        }
        HirPatKind::Array { elems } => Decon::new(Ctor::Slice { is_open: true }, fields(elems)),
        HirPatKind::Slice(s) => {
            let mut ps = list(&s.prefix);
            let n = s.suffix.len();
            let suffix = s.suffix.iter().enumerate();
            ps.extend(suffix.map(|(i, p)| (At::End(n - i), hir_decon(p))));
            Decon::new(
                Ctor::Slice {
                    is_open: s.rest != HirRest::Absent,
                },
                ps,
            )
        }
        HirPatKind::Deref(p) | HirPatKind::Overloaded { pat: p, .. } => {
            Decon::new(Ctor::Deref, vec![(At::Start(0), hir_decon(p))])
        }
        HirPatKind::Or(ps) => Decon::new(Ctor::Or, list(ps)),
        HirPatKind::FloatLit(_) | HirPatKind::FloatRange { .. } | HirPatKind::StrLit(_) => {
            Decon::new(Ctor::Value, Vec::new())
        }
        HirPatKind::ByteStrLit(bytes) => byte_string(bytes),
    }
}

/// A reference to exactly these bytes.
fn byte_string(bytes: &[u8]) -> Decon {
    let bytes = bytes.iter().map(|b| Decon::value(i128::from(*b))).collect();
    let bytes = Decon::new(Ctor::Slice { is_open: false }, positions(bytes, None));
    Decon::new(Ctor::Deref, vec![(At::Start(0), bytes)])
}
