//! The parts of variables that a function moves values out of.

use alloc::vec::Vec;

use crate::hash::HashMap;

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
    Element(usize),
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
}

/// A variable or a part of it.
pub(super) type Path = (LocalId, Vec<Step>);

/// Which parts of a value are moved while the rest stays, as a tree.
#[derive(Debug, Default)]
pub(super) struct Moved {
    /// The value itself is moved, or it is first assigned after its declaration.
    pub whole: bool,
    pub parts: Vec<(Step, Moved)>,
}

impl Moved {
    pub fn whole() -> Self {
        Self {
            whole: true,
            parts: Vec::new(),
        }
    }

    pub fn at(&mut self, path: &[Step]) -> &mut Moved {
        let Some((first, rest)) = path.split_first() else {
            return self;
        };
        let found = self.parts.iter().position(|(s, _)| s == first);
        let i = found.unwrap_or_else(|| {
            self.parts.push((*first, Moved::default()));
            self.parts.len() - 1
        });
        self.parts[i].1.at(rest)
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

/// Calls `f` with the steps to each part that `p` moves out of the value it takes apart.
pub(super) fn moved_parts(
    sema: &mut Sema,
    p: &HirPat,
    steps: &mut Vec<Step>,
    f: &mut dyn FnMut(&[Step]),
) {
    let parts: Vec<(Step, &HirPat)> = match &p.kind {
        HirPatKind::Binding { by_ref: false, .. } => {
            if sema.type_needs_drop(p.ty) {
                f(steps);
            }
            return;
        }
        // A pattern for the value in a box is one for the target of its pointer.
        HirPatKind::Struct { fields } if sema.box_inner_ty(p.ty).is_some() => {
            let targets = fields.iter().filter_map(|(_, p)| match &p.kind {
                HirPatKind::Deref(target) => Some((Step::Boxed, &**target)),
                _ => None,
            });
            targets.collect()
        }
        HirPatKind::Struct { fields: ps } | HirPatKind::Tuple { elems: ps } => {
            let parts = ps.iter().map(|(i, p)| (Step::Field(*i), p));
            parts.collect()
        }
        HirPatKind::EnumVariant(v) => {
            let parts = v.fields.iter();
            let parts = parts.map(|(i, p)| (Step::Payload(v.variant_idx, *i), p));
            parts.collect()
        }
        HirPatKind::Array { elems } => {
            let parts = elems.iter().map(|(i, p)| (Step::Element(*i), p));
            parts.collect()
        }
        HirPatKind::Slice(s) => {
            let TypeKind::Array { len, .. } = *sema.types.get(p.ty) else {
                return;
            };
            let last = len as usize - s.suffix.len();
            let rest = s.prefix.len()..last;
            let is_moved = matches!(s.rest, HirRest::Named { by_ref: false, .. });
            if is_moved && sema.type_needs_drop(p.ty) {
                for i in rest {
                    steps.push(Step::Element(i));
                    f(steps);
                    steps.pop();
                }
            }
            let suffix = s.suffix.iter().enumerate().map(|(i, p)| (last + i, p));
            let parts = s.prefix.iter().enumerate().chain(suffix);
            parts.map(|(i, p)| (Step::Element(i), p)).collect()
        }
        HirPatKind::Or(ps) => {
            ps.iter().for_each(|p| moved_parts(sema, p, steps, f));
            return;
        }
        // Nothing moves out from behind a reference.
        _ => Vec::new(),
    };
    for (step, p) in parts {
        steps.push(step);
        moved_parts(sema, p, steps, f);
        steps.pop();
    }
}

/// What a function moves, by variable.
pub(super) struct Moves<'a> {
    sema: &'a mut Sema,
    found: HashMap<LocalId, Moved>,
}

impl<'a> Moves<'a> {
    pub fn of(sema: &'a mut Sema, body: &HirBlock) -> HashMap<LocalId, Moved> {
        let found = HashMap::default();
        let mut moves = Self { sema, found };
        moves.block(body);
        moves.found
    }

    fn note(&mut self, (id, steps): &Path) {
        self.found.entry(*id).or_default().at(steps).whole = true;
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
            HirExprKind::Unary {
                op:
                    UnaryOp::AddrOf
                    | UnaryOp::AddrOfMut
                    | UnaryOp::RawAddrOfConst
                    | UnaryOp::RawAddrOfMut,
                expr,
            } => self.place(expr),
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
                HirPart::Pat(_) => {}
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
                match self.sema.types.get(base.ty) {
                    TypeKind::Ref { .. } | TypeKind::Ptr { .. } => self.value(base),
                    _ => self.place(base),
                }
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
        if let Some((id, steps)) = path(self.sema, e) {
            let mut found = Vec::new();
            for p in pats {
                let mut steps = steps.clone();
                moved_parts(self.sema, p, &mut steps, &mut |s| found.push(s.to_vec()));
            }
            found.into_iter().for_each(|s| self.note(&(id, s)));
        }
        self.place(e);
    }
}
