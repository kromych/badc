//! The parts of variables that a function moves values out of.

use alloc::vec::Vec;

use crate::hash::{HashMap, HashSet};

use crate::rust::ast::UnaryOp;
use crate::rust::hir::*;
use crate::rust::sema::Sema;
use crate::rust::types::*;

/// A step from a value to a part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    Field(usize),
    /// A field of a variant.
    Payload(usize, usize),
    /// The elements from `from` up to `to` of an array of `len` ones.
    Elements {
        from: u64,
        to: u64,
        len: u64,
    },
    /// The value that a box owns.
    Boxed,
}

impl Step {
    /// From a value of the type `of` to the field that `HirExprKind::Field` names.
    pub fn field(types: &TypeTable, of: TypeId, index: usize) -> Self {
        match types.get(of) {
            TypeKind::Enum(_) => Step::Payload(0, index),
            _ => Step::Field(index),
        }
    }

    /// Whether the part at `other` belongs to the one at this step.
    pub fn has(self, other: Step) -> bool {
        match (self, other) {
            (Step::Elements { from: a, to: b, .. }, Step::Elements { from, to, .. }) => {
                a <= from && to <= b
            }
            _ => self == other,
        }
    }
}

/// A variable or a part of it.
pub(super) type Path = (LocalId, Vec<Step>);

/// Which parts of a value are moved while the rest stays, as a tree.
#[derive(Debug, Clone, Default)]
pub(super) struct Moved {
    /// The value itself is moved, or it is first assigned after its declaration.
    pub whole: bool,
    /// Those of an array are all of its elements, in their order.
    pub parts: Vec<(Step, Moved)>,
}

impl Moved {
    pub fn whole() -> Self {
        Self {
            whole: true,
            parts: Vec::new(),
        }
    }

    /// Notes that the part at `path` is moved.
    pub fn note(&mut self, path: &[Step]) {
        let Some((first, rest)) = path.split_first() else {
            self.whole = true;
            return;
        };
        self.split(*first);
        for (step, part) in &mut self.parts {
            if first.has(*step) {
                part.note(rest);
            }
        }
    }

    /// Takes the parts apart so that the one at `step` consists of some of them.
    fn split(&mut self, step: Step) {
        let Step::Elements { from, to, len } = step else {
            if self.parts.iter().all(|(s, _)| *s != step) {
                self.parts.push((step, Moved::default()));
            }
            return;
        };
        if self.parts.is_empty() {
            let all = Step::Elements {
                from: 0,
                to: len,
                len,
            };
            self.parts.push((all, Moved::default()));
        }
        for at in [from, to] {
            for i in 0..self.parts.len() {
                if let Step::Elements { from, to, .. } = self.parts[i].0
                    && from < at
                    && at < to
                {
                    let last = Step::Elements { from: at, to, len };
                    self.parts[i].0 = Step::Elements { from, to: at, len };
                    let moved = self.parts[i].1.clone();
                    self.parts.insert(i + 1, (last, moved));
                    break;
                }
            }
        }
    }

    /// The moves out of the value whose part at `step` this is.
    pub fn within(self, step: Step) -> Moved {
        let parts = match self.whole || !self.parts.is_empty() {
            true => alloc::vec![(step, self)],
            false => Vec::new(),
        };
        let whole = false;
        Moved { whole, parts }
    }
}

/// The box whose value the place `e` is.
pub(super) fn boxed<'e>(sema: &Sema, e: &'e HirExpr) -> Option<&'e HirExpr> {
    match &e.kind {
        HirExprKind::Unary {
            op: UnaryOp::Deref,
            expr,
        } => match &expr.kind {
            HirExprKind::Field { base, field_idx: 0 }
                if sema.box_inner_ty(base.ty) == Some(e.ty) =>
            {
                Some(base)
            }
            _ => None,
        },
        _ => None,
    }
}

/// The variable of which the place `e` is a part that can be moved on its own.
pub(super) fn path(sema: &Sema, e: &HirExpr) -> Option<Path> {
    let (mut e, mut steps) = (e, Vec::new());
    loop {
        e = match &e.kind {
            HirExprKind::Local(id) => {
                steps.reverse();
                return Some((*id, steps));
            }
            HirExprKind::Field { base, field_idx } => {
                steps.push(Step::field(&sema.types, base.ty, *field_idx));
                base
            }
            _ => {
                steps.push(Step::Boxed);
                boxed(sema, e)?
            }
        };
    }
}

/// The steps to single elements of an array of the type `ty`.
fn elements<'p>(
    sema: &Sema,
    ty: TypeId,
    parts: impl Iterator<Item = (u64, &'p HirPat)>,
) -> impl Iterator<Item = (Step, &'p HirPat)> {
    let len = match sema.types.get(ty) {
        TypeKind::Array { len, .. } => *len,
        _ => 0,
    };
    parts
        .filter(move |(from, _)| *from < len)
        .map(move |(from, p)| {
            let to = from + 1;
            (Step::Elements { from, to, len }, p)
        })
}

/// Why a part of a value that a pattern took apart needs no drop.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Gone {
    Moved,
    /// It is an enum, and all that its variant had to drop is gone.
    Empty,
}

/// A value that a pattern takes apart.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Of {
    /// Something else can change it, unless it has moved.
    Shared,
    /// Only assignments change it.
    Own,
}

/// The types of the fields of a struct, of a tuple, or of a variant of an enum.
fn fields(types: &TypeTable, ty: TypeId, variant: usize) -> Vec<TypeId> {
    match types.get(ty) {
        TypeKind::Struct(s) => s.fields.iter().map(|f| f.ty).collect(),
        TypeKind::Tuple(t) => t.elems.clone(),
        TypeKind::Enum(e) => e.variants[variant].fields.iter().map(|f| f.ty).collect(),
        _ => Vec::new(),
    }
}

/// Whether a value that is no match for any of `others` has nothing to drop.
pub(super) fn is_empty_after(sema: &mut Sema, ty: TypeId, others: &[&HirPat]) -> bool {
    let TypeKind::Enum(e) = sema.types.get(ty) else {
        return false;
    };
    let mut is_left = alloc::vec![true; e.variants.len()];
    for p in others {
        if let HirPatKind::EnumVariant(v) = &p.kind
            && v.fields.iter().all(|(_, p)| p.always_matches())
        {
            is_left[v.variant_idx] = false;
        }
    }
    let mut left = Vec::new();
    for (i, _) in is_left.iter().enumerate().filter(|(_, is_left)| **is_left) {
        left.extend(fields(&sema.types, ty, i));
    }
    !sema.has_explicit_drop_impl(ty) && !left.into_iter().any(|ty| sema.type_needs_drop(ty))
}

/// Calls `f` with the steps to each part of a value that is gone when `p` has taken it apart.
/// Returns whether the value has nothing to drop from then on.
pub(super) fn gone_parts(
    sema: &mut Sema,
    p: &HirPat,
    of: Of,
    steps: &mut Vec<Step>,
    f: &mut dyn FnMut(&[Step], Gone),
) -> bool {
    // Nothing moves out from behind a reference either.
    if !sema.type_needs_drop(p.ty) {
        return true;
    }
    let (parts, variant): (Vec<(Step, &HirPat)>, _) = match &p.kind {
        HirPatKind::Binding {
            by: BindBy::Value | BindBy::Guarded(_),
            ..
        } => {
            f(steps, Gone::Moved);
            return true;
        }
        // A pattern for the value in a box is one for the target of its pointer.
        HirPatKind::Struct { fields } if sema.box_inner_ty(p.ty).is_some() => {
            let targets = fields.iter().filter_map(|(_, p)| match &p.kind {
                HirPatKind::Deref(target) => Some((Step::Boxed, &**target)),
                _ => None,
            });
            (targets.collect(), None)
        }
        HirPatKind::Struct { fields: ps } | HirPatKind::Tuple { elems: ps } => {
            let parts = ps.iter().map(|(i, p)| (Step::Field(*i), p));
            (parts.collect(), Some(0))
        }
        HirPatKind::EnumVariant(v) => {
            let parts = v.fields.iter();
            let parts = parts.map(|(i, p)| (Step::Payload(v.variant_idx, *i), p));
            (parts.collect(), Some(v.variant_idx))
        }
        HirPatKind::Array { elems } => {
            let parts = elems.iter().map(|(i, p)| (*i as u64, p));
            (elements(sema, p.ty, parts).collect(), None)
        }
        HirPatKind::Slice(s) => {
            let TypeKind::Array { len, .. } = *sema.types.get(p.ty) else {
                return false;
            };
            let (from, to) = (s.prefix.len() as u64, len - s.suffix.len() as u64);
            let is_moved = matches!(s.rest, HirRest::Named { by, .. } if by != BindBy::Ref);
            if is_moved && from < to {
                steps.push(Step::Elements { from, to, len });
                f(steps, Gone::Moved);
                steps.pop();
            }
            let suffix = (to..).zip(&s.suffix);
            let parts = elements(sema, p.ty, (0..).zip(&s.prefix).chain(suffix));
            (parts.collect(), None)
        }
        HirPatKind::Or(ps) => {
            let mut are_empty = true;
            for p in ps {
                are_empty &= gone_parts(sema, p, of, steps, f);
            }
            return are_empty;
        }
        _ => return false,
    };
    // Boxes own their memory, arrays can have more elements, and a type with a destructor of its
    // own stays whole.
    let is_open = variant.is_some() && !sema.has_explicit_drop_impl(p.ty);
    let mut left = variant.map_or(Vec::new(), |v| fields(&sema.types, p.ty, v));
    // One with nothing to drop can get another value.
    let is_kept = of == Of::Shared && !left.iter().any(|ty| sema.type_needs_drop(*ty));
    for (step, p) in parts {
        steps.push(step);
        let is_empty = gone_parts(sema, p, of, steps, f);
        steps.pop();
        if let (true, Step::Field(i) | Step::Payload(_, i)) = (is_empty, step) {
            left[i] = TY_UNIT;
        }
    }
    let is_left = left.into_iter().any(|ty| sema.type_needs_drop(ty));
    let is_empty = is_open && !is_kept && !is_left;
    if is_empty && matches!(p.kind, HirPatKind::EnumVariant(_)) {
        f(steps, Gone::Empty);
    }
    is_empty
}

/// What a function does with its variables.
#[derive(Default)]
pub(super) struct Uses {
    /// What it moves.
    pub moved: HashMap<LocalId, Moved>,
    /// Those that a pointer or a mutable reference can change.
    pub shared: HashSet<LocalId>,
}

pub(super) struct Moves<'a> {
    sema: &'a mut Sema,
    found: Uses,
}

impl<'a> Moves<'a> {
    pub fn of(sema: &'a mut Sema, body: &HirBlock) -> Uses {
        let found = Uses::default();
        let mut moves = Self { sema, found };
        moves.block(body);
        moves.found
    }

    /// Something else can change the place `e` from here on.
    fn share(&mut self, e: &HirExpr) {
        match &e.kind {
            HirExprKind::Local(id) => {
                self.found.shared.insert(*id);
            }
            HirExprKind::Field { base, .. }
            | HirExprKind::UnionField { base, .. }
            | HirExprKind::Index { base, .. }
            | HirExprKind::Extended(base)
            | HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: base,
            } => self.share(base),
            _ => {}
        }
    }

    fn note(&mut self, (id, steps): &Path) {
        self.found.moved.entry(*id).or_default().note(steps);
    }

    fn block(&mut self, b: &HirBlock) {
        for s in &b.stmts {
            match s {
                HirStmt::Let { pat, init, .. } => match init {
                    Some(e) => self.take_apart(e, &[pat]),
                    None => pat.walk(&mut |p| {
                        if let HirPatKind::Binding { local, .. } = p.kind {
                            self.note(&(local, Vec::new()));
                        }
                    }),
                },
                HirStmt::LetElse(l) => {
                    self.take_apart(&l.init, &[&l.pat]);
                    self.block(&l.otherwise);
                }
                HirStmt::Expr { expr, .. } => self.value(expr),
                HirStmt::Cleanup(_) => {}
            }
        }
        if let Some(e) = &b.tail {
            self.value(e);
        }
    }

    /// `e` is used by value.
    fn value(&mut self, e: &HirExpr) {
        if e.is_place() {
            if self.sema.type_needs_drop(e.ty)
                && let Some(path) = path(self.sema, e)
            {
                self.note(&path);
            }
            return self.place(e);
        }
        match &e.kind {
            HirExprKind::Unary { op, expr } if op.is_borrow() => {
                if *op != UnaryOp::AddrOf {
                    self.share(expr);
                }
                self.place(expr);
            }
            HirExprKind::Assign { lhs, rhs } | HirExprKind::CompoundAssign { lhs, rhs, .. } => {
                self.value(rhs);
                self.place(lhs);
            }
            HirExprKind::Match(m) => {
                let pats: Vec<&HirPat> = m.arms.iter().map(|a| &a.pat).collect();
                self.take_apart(&m.scrutinee, &pats);
                for a in &m.arms {
                    a.guard.iter().for_each(|g| self.value(g));
                    self.value(&a.body);
                }
            }
            HirExprKind::Let(l) => self.take_apart(&l.scrutinee, &[&l.pat]),
            HirExprKind::InlineAsm(a) => {
                for operand in &a.operands {
                    match operand {
                        HirAsmOperand::In { expr, .. } => self.value(expr),
                        HirAsmOperand::Out { place, .. } => {
                            place.iter().for_each(|p| self.place(p));
                        }
                        HirAsmOperand::InOut {
                            in_expr, out_place, ..
                        } => {
                            self.value(in_expr);
                            out_place.iter().for_each(|p| self.place(p));
                        }
                    }
                }
                a.labels.iter().for_each(|b| self.block(b));
            }
            _ => e.each_part(&mut |part| match part {
                HirPart::Expr(e) => self.value(e),
                HirPart::Block(b) => self.block(b),
                HirPart::Pat(_) | HirPart::Held(_) => {}
            }),
        }
    }

    /// `e` is used as a place.
    fn place(&mut self, e: &HirExpr) {
        if let Some(b) = boxed(self.sema, e) {
            return self.place(b);
        }
        match &e.kind {
            HirExprKind::Local(_) | HirExprKind::Global(_) => {}
            HirExprKind::Field { base, .. } | HirExprKind::UnionField { base, .. } => {
                self.place(base);
            }
            HirExprKind::Index { base, index } => {
                self.place(base);
                self.value(index);
            }
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } => self.value(expr),
            HirExprKind::Extended(e) => self.value(e),
            _ => self.value(e),
        }
    }

    /// The patterns `pats` take the place or the value `e` apart.
    fn take_apart(&mut self, e: &HirExpr, pats: &[&HirPat]) {
        if !e.is_place() {
            return self.place(e);
        }
        if pats.iter().any(|p| p.borrows()) {
            self.share(e);
        }
        if let Some((id, steps)) = path(self.sema, e) {
            let mut found = Vec::new();
            for p in pats {
                let mut steps = steps.clone();
                gone_parts(self.sema, p, Of::Shared, &mut steps, &mut |s, gone| {
                    if gone == Gone::Moved {
                        found.push(s.to_vec());
                    }
                });
            }
            found.into_iter().for_each(|s| self.note(&(id, s)));
        }
        self.place(e);
    }
}
