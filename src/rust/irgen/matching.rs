//! Which arm of a `match` a value takes, and the names that patterns give to its parts.
//!
//! The arms are rows: each has the tests that are left for it and the names that it gives. A step
//! looks at the part of the value that most of the first rows test, and tells the possible
//! values of that part from each other once. For each of them it goes on with the rows that are
//! left, without that test. If none of them matches, the rows after them are next.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, BlockId, ValueId};
use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::hir::*;
use crate::rust::types::*;

use super::expr::{AggDst, FnIrGen, IrVal, Test as Is, switch_key};
use super::int128::*;
use super::register_int;
use super::switch::{Case, Number};

/// The index of a [`Part`].
type PartId = usize;

/// The whole value.
const WHOLE: PartId = 0;

/// How a part is found in another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    /// The field of a struct, a union, or a tuple.
    Field(usize),
    /// The field of a variant, which the value has to be.
    FieldOf(usize, usize),
    /// An element of an array or a slice.
    Element(u64),
    /// The element of a slice at this distance from the end, which is 1 for the last one.
    FromEnd(u64),
    /// What a reference points to.
    Target,
    /// The pointer that `Deref::deref` or `DerefMut::deref_mut` returns.
    Returned(FnId),
}

/// What the code before has computed of a part.
#[derive(Clone, Copy, Default)]
struct Known {
    /// Where it is. For a part without a size, where the pointer to it is.
    at: Option<ValueId>,
    value: Option<IrVal>,
    /// The pointer to a part without a size, and its metadata.
    pointer: Option<(ValueId, ValueId)>,
}

struct Part {
    within: Option<(PartId, Step)>,
    ty: TypeId,
    /// Whether its address may be less aligned than the type asks for.
    is_packed: bool,
    known: Known,
}

/// A part has to match one of the patterns.
#[derive(Clone)]
struct Test<'p> {
    part: PartId,
    alts: Vec<&'p HirPat>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Named {
    Part(PartId),
    /// The elements of a slice after the first `before` ones, without `others`, which includes
    /// those.
    Rest {
        of: PartId,
        before: u64,
        others: u64,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Name {
    local: LocalId,
    by: BindBy,
    of: Named,
}

/// One way in which an arm matches.
#[derive(Clone)]
struct Row<'p> {
    arm: usize,
    tests: Vec<Test<'p>>,
    names: Vec<Name>,
}

impl<'p> Row<'p> {
    fn test_of(&self, part: PartId) -> Option<usize> {
        self.tests.iter().position(|t| t.part == part)
    }

    /// The row without the test of `part`, and the patterns of that.
    fn without(&self, part: PartId) -> (Row<'p>, Vec<&'p HirPat>) {
        let mut row = self.clone();
        let alts = match row.test_of(part) {
            Some(i) => row.tests.remove(i).alts,
            None => Vec::new(),
        };
        (row, alts)
    }

    fn is_same(&self, other: &Row<'p>) -> bool {
        let same_test = |(a, b): (&Test<'p>, &Test<'p>)| {
            let mut alts = a.alts.iter().zip(&b.alts);
            a.part == b.part
                && a.alts.len() == b.alts.len()
                && alts.all(|(a, b)| core::ptr::eq(*a, *b))
        };
        self.arm == other.arm
            && self.names == other.names
            && self.tests.len() == other.tests.len()
            && self.tests.iter().zip(&other.tests).all(same_test)
    }
}

/// An arm, or what follows a single pattern.
struct Arm<'p> {
    guard: Option<&'p HirExpr>,
    /// Its code, if something jumps there.
    to: Option<BlockId>,
}

/// Where the code goes on if no row matches.
enum Otherwise {
    /// One matches, as the type check knows.
    Never,
    At(BlockId),
    /// At a block that begins with the first jump to it.
    New(Option<BlockId>),
}

/// The parts and the arms of one match.
struct Matcher<'p> {
    parts: Vec<Part>,
    by_step: BTreeMap<(PartId, Step), PartId>,
    /// The parts of which something was computed, with what was known before.
    log: Vec<(PartId, Known)>,
    arms: Vec<Arm<'p>>,
}

impl<'p> Matcher<'p> {
    fn new(ty: TypeId, known: Known, is_packed: bool, arms: Vec<Arm<'p>>) -> Self {
        let whole = Part {
            within: None,
            ty,
            is_packed,
            known,
        };
        Self {
            parts: vec![whole],
            by_step: BTreeMap::new(),
            log: Vec::new(),
            arms,
        }
    }

    fn part(&mut self, within: PartId, step: Step, ty: TypeId, is_packed: bool) -> PartId {
        let is_packed = is_packed || self.parts[within].is_packed;
        // A pointer leads to an aligned address.
        let is_packed = is_packed && !matches!(step, Step::Target | Step::Returned(_));
        let parts = &mut self.parts;
        *self.by_step.entry((within, step)).or_insert_with(|| {
            parts.push(Part {
                within: Some((within, step)),
                ty,
                is_packed,
                known: Known::default(),
            });
            parts.len() - 1
        })
    }

    /// Whether the arm of `row` has a guard. That runs for each alternative that matches, in
    /// their order, so that none is left out.
    fn has_guard(&self, row: &Row<'p>) -> bool {
        self.arms[row.arm].guard.is_some()
    }

    fn learn(&mut self, part: PartId, known: Known) {
        self.log.push((part, self.parts[part].known));
        self.parts[part].known = known;
    }

    /// Forgets what was computed since `log` had the length `mark`: other blocks do not have it.
    fn forget(&mut self, mark: usize) {
        while self.log.len() > mark {
            if let Some((part, known)) = self.log.pop() {
                self.parts[part].known = known;
            }
        }
    }
}

/// What tells the possible values of a part from each other.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The variant of an enum.
    Variant,
    /// An integer in a register, a character, or a `bool`.
    Number,
    /// The number of elements of a slice.
    Length,
    /// The bytes of a string.
    Text,
    /// One comparison for each pattern.
    Other,
}

/// The patterns that `pat` has for one place, in their order.
fn flatten<'p>(pat: &'p HirPat, out: &mut Vec<&'p HirPat>) {
    match &pat.kind {
        HirPatKind::Or(pats) => pats.iter().for_each(|p| flatten(p, out)),
        _ => out.push(pat),
    }
}

/// The integers from the first to the second that the pattern stands for.
fn numbers_of(pat: &HirPat) -> Option<(i128, i128)> {
    match &pat.kind {
        HirPatKind::BoolLit(b) => Some((i128::from(*b), i128::from(*b))),
        HirPatKind::IntLit(v) => Some((*v, *v)),
        HirPatKind::IntRange(r) => Some((r.lo, if r.inclusive { r.hi } else { r.hi - 1 })),
        _ => None,
    }
}

/// The bytes of a string that the pattern stands for.
fn text_of(pat: &HirPat) -> Option<&[u8]> {
    match &pat.kind {
        HirPatKind::StrLit(s) => Some(s.as_bytes()),
        HirPatKind::ByteStrLit(bytes) => Some(bytes),
        _ => None,
    }
}

impl FnIrGen<'_, '_> {
    pub(super) fn eval_match_into(
        &mut self,
        scrutinee: &HirExpr,
        arms: &[HirMatchArm],
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        let bb_merge = self.b.new_block();
        let has_value = !self.types().is_zero_sized(ty);
        let slot = match (dst, has_value) {
            (None, true) => self.alloc_temp_slot(ty),
            _ => 0,
        };
        let is_aggregate = has_value && self.types().is_aggregate(ty);
        let own = (is_aggregate && dst.is_none()).then_some(AggDst::FreshSlot(slot));
        let result = (slot, dst.or(own));

        // The names of an arm can get values before its body, and also if its guard fails then.
        self.open_scope();
        arms.iter().for_each(|a| self.record_names(&a.pat));
        self.open_scope();
        let whole = self.whole_value(scrutinee, true);
        // The temporaries of the scrutinee live in the arms.
        let around = self.landings.live;
        let of_scrutinee = self.take_scope();
        let Some((known, is_packed)) = whole else {
            self.close_scope();
            return IrVal::Void;
        };
        let ends = arms.iter().map(|a| Arm {
            guard: a.guard.as_ref(),
            to: None,
        });
        let mut m = Matcher::new(scrutinee.ty, known, is_packed, ends.collect());
        let rows = arms.iter().enumerate();
        let rows = rows
            .map(|(i, a)| self.row(&mut m, i, WHOLE, &a.pat))
            .collect();
        self.decide(&mut m, rows, &mut Otherwise::Never);

        for (arm, end) in arms.iter().zip(&m.arms) {
            let Some(to) = end.to else {
                continue;
            };
            self.landings.live = around;
            self.enter(to);
            self.end_slots(&of_scrutinee);
            self.eval_arm(&arm.body, ty, result, bb_merge);
        }
        self.landings.live = around;
        self.enter(bb_merge);
        self.close_scope();
        match dst {
            _ if self.terminated => IrVal::Void,
            Some(dst) => IrVal::Addr(self.agg_dst_addr(dst)),
            None if has_value => self.load_irval_from_slot(slot, ty),
            None => IrVal::Void,
        }
    }

    /// Evaluates the body of an arm into the slot or the memory for the value of the match, and
    /// goes on at `bb_merge`.
    fn eval_arm(
        &mut self,
        body: &HirExpr,
        ty: TypeId,
        (slot, dst): (i64, Option<AggDst>),
        bb_merge: BlockId,
    ) {
        self.open_scope();
        let value = self.eval_expr_into(body, dst);
        if !self.terminated && dst.is_none() {
            self.store_irval_to_slot(slot, value, ty);
        }
        self.close_scope();
        if !self.terminated {
            self.b.jmp(bb_merge);
        }
    }

    /// Matches the value of `init` with `pat` and gives the names in it their values. If it does
    /// not match, the code goes on at `fail`. Without that, it does match.
    pub(super) fn match_pat(&mut self, init: &HirExpr, pat: &HirPat, fail: Option<BlockId>) {
        let Some((known, is_packed)) = self.whole_value(init, false) else {
            return;
        };
        let arm = Arm {
            guard: None,
            to: None,
        };
        let mut m = Matcher::new(init.ty, known, is_packed, vec![arm]);
        let row = self.row(&mut m, 0, WHOLE, pat);
        if row.tests.is_empty() {
            return row.names.iter().for_each(|n| self.give_name(&mut m, *n));
        }
        let around = self.landings.live;
        let mut otherwise = fail.map_or(Otherwise::Never, Otherwise::At);
        self.decide(&mut m, vec![row], &mut otherwise);
        self.landings.live = around;
        match m.arms[0].to {
            Some(to) => self.enter(to),
            None => self.terminated = true,
        }
    }

    /// Evaluates what a match takes apart, and whether its address may be less aligned than the
    /// type asks for. A value that is `kept` stays as it is while guards run. None if the
    /// evaluation does not end.
    fn whole_value(&mut self, e: &HirExpr, kept: bool) -> Option<(Known, bool)> {
        let mut known = Known::default();
        let of_unsized = match &e.kind {
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } if self.types().is_unsized(e.ty) && self.types().is_fat_ptr(expr.ty) => Some(expr),
            _ => None,
        };
        if let Some(pointer) = of_unsized {
            let value = self.eval_expr(pointer);
            if self.terminated {
                return None;
            }
            known.at = Some(match kept {
                true => self.materialize_fresh_temp_addr(value, pointer.ty),
                false => self.materialize_addr(value, pointer.ty),
            });
            return Some((known, false));
        }
        if e.is_place() && !self.types().is_zero_sized(e.ty) {
            known.at = Some(self.eval_lvalue_addr(e));
            return (!self.terminated).then_some((known, e.is_packed(self.types())));
        }
        let value = self.eval_expr(e);
        if self.terminated {
            return None;
        }
        match value {
            IrVal::Addr(_) | IrVal::Unaligned(_) if kept => {
                known.at = Some(self.materialize_fresh_temp_addr(value, e.ty));
            }
            IrVal::Addr(at) | IrVal::Unaligned(at) => known.at = Some(at),
            IrVal::Scalar(_) | IrVal::Void => known.value = Some(value),
        }
        let is_unaligned = !kept && matches!(value, IrVal::Unaligned(_));
        Some((known, is_unaligned))
    }

    // Rows

    fn row<'p>(&self, m: &mut Matcher<'p>, arm: usize, part: PartId, pat: &'p HirPat) -> Row<'p> {
        let mut row = Row {
            arm,
            tests: Vec::new(),
            names: Vec::new(),
        };
        self.add(m, &mut row, part, pat);
        row
    }

    /// Adds to `row` what it takes for `part` to match `pat`, and the names in that.
    fn add<'p>(&self, m: &mut Matcher<'p>, row: &mut Row<'p>, part: PartId, pat: &'p HirPat) {
        let ty = m.parts[part].ty;
        match &pat.kind {
            HirPatKind::Wildcard => {}
            HirPatKind::Binding { local, by, subpat } => {
                row.names.push(Name {
                    local: *local,
                    by: *by,
                    of: Named::Part(part),
                });
                if let Some(pat) = subpat {
                    self.add(m, row, part, pat);
                }
            }
            HirPatKind::Struct { fields } | HirPatKind::Tuple { elems: fields } => {
                for (i, pat) in fields {
                    let (step, pat_ty) = (Step::Field(*i), self.field_ty(ty, *i));
                    let is_packed = self.types().packed_align(ty).is_some();
                    let part = m.part(part, step, pat_ty, is_packed);
                    self.add(m, row, part, pat);
                }
            }
            HirPatKind::Array { elems } => {
                for (i, pat) in elems {
                    let part = m.part(part, Step::Element(*i as u64), pat.ty, false);
                    self.add(m, row, part, pat);
                }
            }
            HirPatKind::Deref(target) => {
                let of = self.types().deref_inner(ty).unwrap_or(target.ty);
                let part = m.part(part, Step::Target, of, false);
                self.add(m, row, part, target);
            }
            HirPatKind::Overloaded { deref, pat } => {
                let part = m.part(part, Step::Returned(*deref), pat.ty, false);
                self.add(m, row, part, pat);
            }
            HirPatKind::EnumVariant(v) if self.is_only_variant(ty, v.variant_idx) => {
                self.add_fields(m, row, part, v);
            }
            HirPatKind::Slice(s) if self.fits_every_length(ty, s) => {
                self.add_elements(m, row, part, s);
            }
            _ => {
                let mut alts = Vec::new();
                flatten(pat, &mut alts);
                self.add_test(m, row, part, alts);
            }
        }
    }

    /// Adds the test of `part` for one of `alts`. Where all of them take the same step to one
    /// part, that part is tested.
    fn add_test<'p>(
        &self,
        m: &mut Matcher<'p>,
        row: &mut Row<'p>,
        mut part: PartId,
        mut alts: Vec<&'p HirPat>,
    ) {
        loop {
            // All alternatives give the same names, so that this one gives none.
            let is_any = |p: &&HirPat| matches!(p.kind, HirPatKind::Wildcard);
            if alts.iter().any(is_any) && (alts.len() == 1 || !m.has_guard(row)) {
                return;
            }
            let ty = m.parts[part].ty;
            let next = |pat: &'p HirPat| match &pat.kind {
                HirPatKind::Deref(target) => {
                    let of = self.types().deref_inner(ty).unwrap_or(target.ty);
                    Some((Step::Target, of, &**target))
                }
                HirPatKind::Overloaded { deref, pat } => {
                    Some((Step::Returned(*deref), pat.ty, &**pat))
                }
                HirPatKind::Struct { fields } | HirPatKind::Tuple { elems: fields } => {
                    let [(i, pat)] = fields.as_slice() else {
                        return None;
                    };
                    Some((Step::Field(*i), self.field_ty(ty, *i), pat))
                }
                _ => None,
            };
            let steps: Option<Vec<_>> = alts.iter().map(|p| next(p)).collect();
            let Some(steps) = steps.filter(|s| s.iter().all(|(step, ..)| *step == s[0].0)) else {
                break;
            };
            let is_packed = self.types().packed_align(ty).is_some();
            part = m.part(part, steps[0].0, steps[0].1, is_packed);
            alts.clear();
            steps.iter().for_each(|(.., pat)| flatten(pat, &mut alts));
        }
        match alts.as_slice() {
            [pat] if self.kind_of(m.parts[part].ty, pat).is_none() => self.add(m, row, part, pat),
            _ => row.tests.push(Test { part, alts }),
        }
    }

    /// Adds the tests of the fields of a variant, which the value of `part` is.
    fn add_fields<'p>(
        &self,
        m: &mut Matcher<'p>,
        row: &mut Row<'p>,
        part: PartId,
        of: &'p HirEnumVariantPat,
    ) {
        let e = self.enum_type(m.parts[part].ty);
        for (field, pat) in &of.fields {
            let ty = e.variants[of.variant_idx].fields[*field].ty;
            let step = Step::FieldOf(of.variant_idx, *field);
            let part = m.part(part, step, ty, false);
            self.add(m, row, part, pat);
        }
    }

    /// Adds the tests and the name of the elements of a slice that is long enough.
    fn add_elements<'p>(
        &self,
        m: &mut Matcher<'p>,
        row: &mut Row<'p>,
        part: PartId,
        of: &'p HirSlicePat,
    ) {
        let (before, after) = (of.prefix.len() as u64, of.suffix.len() as u64);
        let elem = self.elem_ty(m.parts[part].ty);
        for (i, pat) in (0..).zip(&of.prefix) {
            let part = m.part(part, Step::Element(i), elem, false);
            self.add(m, row, part, pat);
        }
        if let HirRest::Named { local, by } = of.rest {
            let others = before + after;
            let of = Named::Rest {
                of: part,
                before,
                others,
            };
            row.names.push(Name { local, by, of });
        }
        for (i, pat) in (0..).zip(&of.suffix) {
            let step = match *self.types().get(m.parts[part].ty) {
                TypeKind::Array { len, .. } => Step::Element(len - after + i),
                _ => Step::FromEnd(after - i),
            };
            let part = m.part(part, step, elem, false);
            self.add(m, row, part, pat);
        }
    }

    fn field_ty(&self, ty: TypeId, index: usize) -> TypeId {
        match self.types().get(ty) {
            TypeKind::Struct(s) => s.fields[index].ty,
            TypeKind::Union(u) => u.fields[index].ty,
            TypeKind::Tuple(t) => t.elems[index],
            _ => self.no_such_parts(ty),
        }
    }

    fn elem_ty(&self, ty: TypeId) -> TypeId {
        match *self.types().get(ty) {
            TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => elem,
            _ => self.no_such_parts(ty),
        }
    }

    fn no_such_parts(&self, ty: TypeId) -> ! {
        panic!("a pattern takes `{}` apart", self.types().type_name(ty))
    }

    /// Whether every value of the enum `ty` is the variant `index`.
    fn is_only_variant(&self, ty: TypeId, index: usize) -> bool {
        *self.enum_type(ty).tag == Tag::Only(Some(index))
    }

    /// Whether a value of the type `ty` always has the elements that the pattern asks for.
    fn fits_every_length(&self, ty: TypeId, pat: &HirSlicePat) -> bool {
        let is_empty = pat.prefix.is_empty() && pat.suffix.is_empty();
        let is_array = matches!(self.types().get(ty), TypeKind::Array { .. });
        is_array || is_empty && pat.rest != HirRest::Absent
    }

    // Decisions

    /// How to look at a part of the type `ty` for a pattern that names one or several of its
    /// values. None if the pattern takes it apart or gives it a name.
    fn kind_of(&self, ty: TypeId, pat: &HirPat) -> Option<Kind> {
        Some(match &pat.kind {
            HirPatKind::EnumVariant(_) => Kind::Variant,
            HirPatKind::BoolLit(_) => Kind::Number,
            HirPatKind::IntLit(_) | HirPatKind::IntRange(_) => match self.types().is_int128(ty) {
                true => Kind::Other,
                false => Kind::Number,
            },
            HirPatKind::FloatLit(_) | HirPatKind::FloatRange { .. } => Kind::Other,
            HirPatKind::StrLit(_) | HirPatKind::ByteStrLit(_) => Kind::Text,
            HirPatKind::Slice(_) => Kind::Length,
            HirPatKind::Wildcard
            | HirPatKind::Binding { .. }
            | HirPatKind::Struct { .. }
            | HirPatKind::Tuple { .. }
            | HirPatKind::Array { .. }
            | HirPatKind::Deref(_)
            | HirPatKind::Overloaded { .. }
            | HirPatKind::Or(_) => return None,
        })
    }

    /// The same if it is one for all alternatives.
    fn kind_of_test(&self, m: &Matcher<'_>, test: &Test<'_>) -> Option<Kind> {
        let ty = m.parts[test.part].ty;
        let mut kinds = test.alts.iter().map(|p| self.kind_of(ty, p));
        let first = kinds.next()??;
        kinds.all(|k| k == Some(first)).then_some(first)
    }

    /// Jumps to the arm of the first of `rows` that matches, or on as `otherwise` says.
    fn decide<'p>(
        &mut self,
        m: &mut Matcher<'p>,
        mut rows: Vec<Row<'p>>,
        otherwise: &mut Otherwise,
    ) {
        let around = self.landings.live;
        loop {
            let Some(first) = rows.first() else {
                return match self.block_of(otherwise) {
                    Some(to) => self.b.jmp(to),
                    None => self.trap(),
                };
            };
            let mut next = Otherwise::New(None);
            let (count, step) = match self.part_to_test(m, &rows) {
                _ if first.tests.is_empty() => (1, None),
                Some((part, kind, count)) => (count, Some((part, kind))),
                // Each alternative gives other names, and the guard sees them.
                None if m.has_guard(first) => {
                    rows = self.split_first(m, rows);
                    continue;
                }
                None => (1, None),
            };
            let rest = rows.split_off(count);
            let to = match rest.is_empty() {
                true => &mut *otherwise,
                false => &mut next,
            };
            match step {
                Some((part, kind)) => self.tell_apart(m, part, kind, rows, to),
                None if rows[0].tests.is_empty() => self.take(m, &rows[0], to),
                None => self.try_alternatives(m, &rows[0], to),
            }
            let Otherwise::New(Some(bb)) = next else {
                return;
            };
            self.landings.live = around;
            self.enter(bb);
            if self.terminated {
                return;
            }
            rows = rest;
        }
    }

    /// The block for what no row matches. None if one does.
    fn block_of(&mut self, otherwise: &mut Otherwise) -> Option<BlockId> {
        match otherwise {
            Otherwise::Never => None,
            Otherwise::At(bb) => Some(*bb),
            Otherwise::New(bb) => Some(*bb.get_or_insert_with(|| self.b.new_block())),
        }
    }

    /// The code of an arm.
    fn block_of_arm(&mut self, m: &mut Matcher<'_>, arm: usize) -> BlockId {
        *m.arms[arm].to.get_or_insert_with(|| self.b.new_block())
    }

    /// The row matches unless its guard fails.
    fn take<'p>(&mut self, m: &mut Matcher<'p>, row: &Row<'p>, otherwise: &mut Otherwise) {
        row.names.iter().for_each(|n| self.give_name(m, *n));
        let to = self.block_of_arm(m, row.arm);
        let Some(guard) = m.arms[row.arm].guard else {
            return self.b.jmp(to);
        };
        // The last arm has no guard, unless that always holds.
        let next = self.block_of(otherwise);
        let or_new = next.unwrap_or_else(|| self.b.new_block());
        self.emit_branch_cond(guard, to, or_new);
        if next.is_none() {
            self.enter(or_new);
            if !self.terminated {
                self.trap();
            }
        }
    }

    /// The part that the first row tests and that the most rows after it test in the same way,
    /// and how many rows that are. None if the first row only has tests of alternatives that
    /// take a part apart or give names.
    fn part_to_test(&self, m: &Matcher<'_>, rows: &[Row<'_>]) -> Option<(PartId, Kind, usize)> {
        let mut best: Option<(PartId, Kind, usize)> = None;
        for test in &rows[0].tests {
            let Some(kind) = self.kind_of_test(m, test) else {
                continue;
            };
            if kind == Kind::Other && test.alts.len() > 1 && m.has_guard(&rows[0]) {
                continue;
            }
            let tests = |r: &Row<'_>| {
                let test = r.test_of(test.part).map(|i| &r.tests[i]);
                test.and_then(|t| self.kind_of_test(m, t)) == Some(kind)
            };
            let count = match kind {
                Kind::Other => 1,
                _ => rows.iter().take_while(|r| tests(r)).count(),
            };
            if best.is_none_or(|(.., most)| count > most) {
                best = Some((test.part, kind, count));
            }
        }
        best
    }

    /// The rows with one for each alternative of the first test of the first row.
    fn split_first<'p>(&self, m: &mut Matcher<'p>, mut rows: Vec<Row<'p>>) -> Vec<Row<'p>> {
        let first = rows.remove(0);
        let part = first.tests[0].part;
        let (row, alts) = first.without(part);
        let mut out = Vec::with_capacity(alts.len() + rows.len());
        for pat in alts {
            let mut row = row.clone();
            self.add(m, &mut row, part, pat);
            out.push(row);
        }
        out.append(&mut rows);
        out
    }

    /// Tries the alternatives of the first test of `row`, which has no guard, in their order.
    /// After the names of the first that matches, the code goes on at one place with the other
    /// tests.
    fn try_alternatives<'p>(
        &mut self,
        m: &mut Matcher<'p>,
        row: &Row<'p>,
        otherwise: &mut Otherwise,
    ) {
        let part = row.tests[0].part;
        let (row, alts) = row.without(part);
        let after = m.arms.len();
        m.arms.push(Arm {
            guard: None,
            to: None,
        });
        let alts = alts.into_iter().map(|p| self.row(m, after, part, p));
        let (rows, mark) = (alts.collect(), m.log.len());
        self.decide(m, rows, otherwise);
        m.forget(mark);
        if let Some(bb) = m.arms[after].to {
            self.go_on_at(m, bb, vec![row], otherwise);
        }
    }

    /// Goes on with those of `rows` that are possible for the value of `part`, which they all
    /// test.
    fn tell_apart<'p>(
        &mut self,
        m: &mut Matcher<'p>,
        part: PartId,
        kind: Kind,
        rows: Vec<Row<'p>>,
        otherwise: &mut Otherwise,
    ) {
        match kind {
            Kind::Variant => self.tell_variants(m, part, &rows, otherwise),
            Kind::Number => {
                let (mut ranges, mut left) = (Vec::new(), Vec::new());
                for (i, row) in rows.iter().enumerate() {
                    let (row, alts) = row.without(part);
                    ranges.extend(alts.iter().filter_map(|p| numbers_of(p)).map(|r| (r, i)));
                    left.push(row);
                }
                let number = self.number_at(m, part);
                self.tell_numbers(m, number, ranges, &left, otherwise);
            }
            Kind::Length => {
                let (mut ranges, mut left) = (Vec::new(), Vec::new());
                let most = i128::from(i64::MAX);
                for row in &rows {
                    let (row, alts) = row.without(part);
                    for pat in alts {
                        let HirPatKind::Slice(slice) = &pat.kind else {
                            continue;
                        };
                        let least = (slice.prefix.len() + slice.suffix.len()) as i128;
                        let is_exact = slice.rest == HirRest::Absent;
                        ranges.push(((least, if is_exact { least } else { most }), left.len()));
                        let mut row = row.clone();
                        self.add_elements(m, &mut row, part, slice);
                        left.push(row);
                    }
                }
                let number = Number {
                    value: self.pointer_to(m, part).1,
                    is_signed: false,
                    least: 0,
                    most,
                };
                self.tell_numbers(m, number, ranges, &left, otherwise);
            }
            Kind::Text => self.tell_texts(m, part, &rows, otherwise),
            Kind::Other => {
                let (row, alts) = rows[0].without(part);
                let bb = self.b.new_block();
                let next = self.block_of(otherwise);
                for (i, pat) in alts.iter().enumerate() {
                    let after = match i + 1 == alts.len() {
                        true => next,
                        false => Some(self.b.new_block()),
                    };
                    // The last alternative of a match that has no other values.
                    let Some(after) = after else {
                        self.b.jmp(bb);
                        break;
                    };
                    let is_it = self.compare(m, part, pat);
                    self.b.branch_nonzero(is_it, bb, after);
                    if i + 1 < alts.len() {
                        self.b.switch_to(after);
                    }
                }
                self.go_on_at(m, bb, vec![row], otherwise);
            }
        }
    }

    /// The integer, the character, or the `bool` in `part`.
    fn number_at(&mut self, m: &mut Matcher<'_>, part: PartId) -> Number {
        let ty = m.parts[part].ty;
        let (is_signed, (least, most)) = match ty {
            TY_BOOL => (false, (0, 1)),
            TY_CHAR => (false, (0, i128::from(u32::from(char::MAX)))),
            // It has at most 64 bits.
            _ => {
                let kind = register_int(self.types(), ty);
                (kind.signed(), kind.limits())
            }
        };
        let value = self.value_of(m, part);
        let value = self.as_scalar(value, ty);
        Number {
            value: self.normalize_int(value, ty),
            is_signed,
            least,
            most,
        }
    }

    /// Goes on with `rows` in the new block `bb`.
    fn go_on_at<'p>(
        &mut self,
        m: &mut Matcher<'p>,
        bb: BlockId,
        rows: Vec<Row<'p>>,
        otherwise: &mut Otherwise,
    ) {
        let (mark, around) = (m.log.len(), self.landings.live);
        self.enter(bb);
        if !self.terminated {
            self.decide(m, rows, otherwise);
        }
        self.landings.live = around;
        m.forget(mark);
    }

    /// The block that goes on with `rows`: that of an arm if nothing is left to do before, or a
    /// new one in `blocks`, where equal rows share one.
    fn block_for<'p>(
        &mut self,
        m: &mut Matcher<'p>,
        rows: Vec<Row<'p>>,
        blocks: &mut Vec<(BlockId, Vec<Row<'p>>)>,
    ) -> BlockId {
        if let [row, ..] = rows.as_slice()
            && row.tests.is_empty()
            && row.names.is_empty()
            && m.arms[row.arm].guard.is_none()
        {
            return self.block_of_arm(m, row.arm);
        }
        let is_same = |other: &[Row<'p>]| {
            other.len() == rows.len() && other.iter().zip(&rows).all(|(a, b)| a.is_same(b))
        };
        if let Some((bb, _)) = blocks.iter().find(|(_, other)| is_same(other)) {
            return *bb;
        }
        let bb = self.b.new_block();
        blocks.push((bb, rows));
        bb
    }

    fn tell_variants<'p>(
        &mut self,
        m: &mut Matcher<'p>,
        part: PartId,
        rows: &[Row<'p>],
        otherwise: &mut Otherwise,
    ) {
        let e = &*self.enum_type(m.parts[part].ty);
        // The rows for each variant that a pattern names.
        let mut found: Vec<(usize, Vec<Row<'p>>)> = Vec::new();
        for row in rows {
            let (left, alts) = row.without(part);
            for pat in alts {
                let HirPatKind::EnumVariant(v) = &pat.kind else {
                    continue;
                };
                let mut row = left.clone();
                self.add_fields(m, &mut row, part, v);
                match found.iter_mut().find(|(index, _)| *index == v.variant_idx) {
                    Some((_, rows)) => {
                        if m.has_guard(&row) || !rows.iter().any(|r| r.is_same(&row)) {
                            rows.push(row);
                        }
                    }
                    None => found.push((v.variant_idx, vec![row])),
                }
            }
        }
        let is_there = |i: usize| self.has_variant(e, i);
        let is_named = |i: usize| found.iter().any(|(index, _)| *index == i);
        let is_complete = (0..e.variants.len()).all(|i| is_named(i) || !is_there(i));
        let mut blocks = Vec::new();
        let mut cases: Vec<(usize, BlockId)> = Vec::with_capacity(found.len());
        for (index, rows) in found {
            cases.push((index, self.block_for(m, rows, &mut blocks)));
        }
        let other = match is_complete {
            true => None,
            false => self.block_of(otherwise),
        };
        self.jump_by_variant(m, part, e, &cases, other);
        for (bb, rows) in blocks {
            self.go_on_at(m, bb, rows, otherwise);
        }
    }

    /// Whether the enum has values of the variant `index`.
    fn has_variant(&self, e: &EnumType, index: usize) -> bool {
        match *e.tag {
            Tag::Only(only) => only == Some(index),
            Tag::Direct(_) => true,
            Tag::Niche(n) => n.main == index || n.bits(index).is_some(),
        }
    }

    /// Jumps to the block for the variant that the value of `part` is, or to `other`. Without
    /// `other` it is one of those in `cases`.
    fn jump_by_variant(
        &mut self,
        m: &mut Matcher<'_>,
        part: PartId,
        e: &EnumType,
        cases: &[(usize, BlockId)],
        other: Option<BlockId>,
    ) {
        const MOST_IN_A_ROW: usize = 2;
        let ty = m.parts[part].ty;
        let keys = cases.iter().map(|&(i, to)| Some((switch_key(e, i)?, to)));
        let keys: Option<Vec<(i64, BlockId)>> = keys.collect();
        let is_long = cases.len() > MOST_IN_A_ROW + usize::from(other.is_none());
        if let Some(keys) = keys.filter(|_| is_long) {
            let value = self.variant_source(m, part);
            let (value, niche) = self.switch_value(value, ty);
            let Some((n, is_one)) = niche else {
                let is_signed = matches!(*e.tag, Tag::Direct(kind) if kind.signed());
                let number = Number {
                    value,
                    is_signed,
                    least: if is_signed { i128::from(i64::MIN) } else { 0 },
                    most: i128::from(if is_signed { i64::MAX as u64 } else { u64::MAX }),
                };
                let number_of = |key: i64| match is_signed {
                    true => i128::from(key),
                    false => i128::from(key as u64),
                };
                let cases = keys.iter().map(|&(key, to)| (number_of(key), to));
                let cases = cases.map(|(n, to)| Case { lo: n, hi: n, to });
                return self.emit_switch(number, cases.collect(), other);
            };
            // A value of the niche tells one of the variants from `first` to `last`; the others
            // belong to `main`.
            let of_main = cases.iter().find(|(i, _)| *i == n.main).map(|(_, to)| *to);
            let of_main = of_main.or(other);
            // A variant without values can be outside of them.
            let of_niche = cases.iter().filter(|(i, _)| n.bits(*i).is_some());
            let of_niche = of_niche.map(|&(i, to)| {
                let distance = (i - n.first) as i128;
                Case {
                    lo: distance,
                    hi: distance,
                    to,
                }
            });
            let of_niche: Vec<Case> = of_niche.collect();
            if let Some(of_main) = of_main {
                let bb = self.b.new_block();
                self.b.branch_nonzero(is_one, bb, of_main);
                self.b.switch_to(bb);
            }
            let number = Number {
                value,
                is_signed: false,
                least: 0,
                most: n.count() as i128 - 1,
            };
            return self.emit_switch(number, of_niche, other);
        }
        for (i, &(index, to)) in cases.iter().enumerate() {
            let is_last = i + 1 == cases.len();
            let (true, None) = (is_last, other) else {
                let next = match (is_last, other) {
                    (true, Some(other)) => other,
                    _ => self.b.new_block(),
                };
                let value = self.variant_source(m, part);
                match self.test_variant(value, ty, index) {
                    Is::Always => return self.b.jmp(to),
                    Is::Never => self.b.jmp(next),
                    Is::If(is_it) => self.b.branch_nonzero(is_it, to, next),
                }
                if !is_last {
                    self.b.switch_to(next);
                }
                continue;
            };
            self.b.jmp(to);
        }
        if cases.is_empty() {
            match other {
                Some(other) => self.b.jmp(other),
                None => self.trap(),
            }
        }
    }

    /// What tells the variant of `part`: its value if that is an integer, or its address.
    fn variant_source(&mut self, m: &mut Matcher<'_>, part: PartId) -> IrVal {
        let is_scalar = self.enum_type(m.parts[part].ty).scalar().is_some();
        let known = m.parts[part].known;
        match is_scalar || known.at.is_none() && known.value.is_some() {
            true => self.value_of(m, part),
            false => self.in_memory(m, part),
        }
    }

    /// Goes on with the rows that are possible for a number. `ranges` tells the numbers for which
    /// the row with an index in `left` is.
    fn tell_numbers<'p>(
        &mut self,
        m: &mut Matcher<'p>,
        number: Number,
        ranges: Vec<((i128, i128), usize)>,
        left: &[Row<'p>],
        otherwise: &mut Otherwise,
    ) {
        // Where the rows that are possible change.
        let mut starts: Vec<i128> = Vec::with_capacity(2 * ranges.len());
        for &((lo, hi), _) in ranges.iter().filter(|((lo, hi), _)| lo <= hi) {
            starts.extend([lo, hi + 1]);
        }
        starts.sort_unstable();
        starts.dedup();
        let mut possible: Vec<Vec<usize>> = vec![Vec::new(); starts.len()];
        for ((lo, hi), row) in ranges {
            let from = starts.partition_point(|&s| s < lo);
            let to = starts.partition_point(|&s| s <= hi);
            for rows in possible.get_mut(from..to).unwrap_or_default() {
                if rows.last() != Some(&row) || m.has_guard(&left[row]) {
                    rows.push(row);
                }
            }
        }
        let mut blocks = Vec::new();
        let mut by_rows: BTreeMap<Vec<usize>, BlockId> = BTreeMap::new();
        let (mut cases, mut covered) = (Vec::new(), number.least);
        for (i, rows) in possible.into_iter().enumerate() {
            if rows.is_empty() {
                continue;
            }
            let (lo, hi) = (starts[i], starts[i + 1] - 1);
            let to = match by_rows.get(&rows) {
                Some(&to) => to,
                None => {
                    let of = rows.iter().map(|&r| left[r].clone()).collect();
                    let to = self.block_for(m, of, &mut blocks);
                    by_rows.insert(rows, to);
                    to
                }
            };
            covered = if lo <= covered { hi + 1 } else { covered };
            cases.push(Case { lo, hi, to });
        }
        let other = match covered > number.most {
            true => None,
            false => self.block_of(otherwise),
        };
        self.emit_switch(number, cases, other);
        for (bb, rows) in blocks {
            self.go_on_at(m, bb, rows, otherwise);
        }
    }

    /// Compares the bytes of `part` with the strings in the patterns. If there are many, the
    /// length tells first which of them are possible.
    fn tell_texts<'p>(
        &mut self,
        m: &mut Matcher<'p>,
        part: PartId,
        rows: &[Row<'p>],
        otherwise: &mut Otherwise,
    ) {
        const MOST_IN_A_ROW: usize = 3;
        let mut found: Vec<(&'p [u8], Vec<Row<'p>>)> = Vec::new();
        for row in rows {
            let (row, alts) = row.without(part);
            for text in alts.iter().filter_map(|p| text_of(p)) {
                match found.iter_mut().find(|(other, _)| *other == text) {
                    Some((_, rows)) => {
                        if m.has_guard(&row) || !rows.iter().any(|r| r.is_same(&row)) {
                            rows.push(row.clone());
                        }
                    }
                    None => found.push((text, vec![row.clone()])),
                }
            }
        }
        let mut blocks = Vec::new();
        let (at, len) = self.text_at(m, part);
        let mut cases: Vec<(&[u8], BlockId)> = Vec::with_capacity(found.len());
        for (text, rows) in found {
            cases.push((text, self.block_for(m, rows, &mut blocks)));
        }
        let Some(other) = self.block_of(otherwise).or(cases.last().map(|c| c.1)) else {
            return self.trap();
        };
        if cases.len() <= MOST_IN_A_ROW {
            for (i, &(text, to)) in cases.iter().enumerate() {
                let is_last = i + 1 == cases.len();
                let next = if is_last { other } else { self.b.new_block() };
                let is_it = self.is_text((at, len), text);
                self.b.branch_nonzero(is_it, to, next);
                if !is_last {
                    self.b.switch_to(next);
                }
            }
        } else {
            let mut by_len: BTreeMap<usize, Vec<(&[u8], BlockId)>> = BTreeMap::new();
            for (text, to) in cases {
                by_len.entry(text.len()).or_default().push((text, to));
            }
            let of_len: Vec<_> = by_len
                .into_iter()
                .map(|c| (self.b.new_block(), c))
                .collect();
            let number = Number {
                value: len,
                is_signed: false,
                least: 0,
                most: i128::from(i64::MAX),
            };
            let lens = of_len.iter().map(|(bb, (len, _))| Case {
                lo: *len as i128,
                hi: *len as i128,
                to: *bb,
            });
            self.emit_switch(number, lens.collect(), Some(other));
            for (bb, (_, texts)) in of_len {
                self.b.switch_to(bb);
                for (i, &(text, to)) in texts.iter().enumerate() {
                    let is_last = i + 1 == texts.len();
                    let next = if is_last { other } else { self.b.new_block() };
                    let is_it = self.has_bytes(at, text);
                    self.b.branch_nonzero(is_it, to, next);
                    if !is_last {
                        self.b.switch_to(next);
                    }
                }
            }
        }
        for (bb, rows) in blocks {
            self.go_on_at(m, bb, rows, otherwise);
        }
    }

    /// Whether the value of `part` is one of those that `pat` names.
    fn compare(&mut self, m: &mut Matcher<'_>, part: PartId, pat: &HirPat) -> ValueId {
        let ty = m.parts[part].ty;
        let value = self.value_of(m, part);
        let float = |ir: &mut Self, op: BinOp, v: f64| {
            let (value, v) = (ir.as_scalar(value, ty), ir.float_constant(v, ty));
            ir.b.binop(op, value, v)
        };
        match &pat.kind {
            HirPatKind::FloatLit(v) => float(self, BinOp::Feq, *v),
            HirPatKind::FloatRange { lo, hi, inclusive } => {
                let from = float(self, BinOp::Fge, *lo);
                let below = if *inclusive { BinOp::Fle } else { BinOp::Flt };
                let to = float(self, below, *hi);
                self.b.binop(BinOp::And, from, to)
            }
            HirPatKind::IntLit(v) => self.compare_wide(value, BinOpKind::Eq, *v, ty),
            HirPatKind::IntRange(r) => {
                let below = match r.inclusive {
                    true => BinOpKind::Le,
                    false => BinOpKind::Lt,
                };
                let from = self.compare_wide(value, BinOpKind::Ge, r.lo, ty);
                let to = self.compare_wide(value, below, r.hi, ty);
                self.b.binop(BinOp::And, from, to)
            }
            _ => self.no_such_parts(ty),
        }
    }

    /// Compares an integer of 128 bits with `v`.
    fn compare_wide(&mut self, value: IrVal, op: BinOpKind, v: i128, ty: TypeId) -> ValueId {
        let is_signed = self.types().is_signed_int(ty);
        let at = self.materialize_addr(value, ty);
        let (low, high) = load_pair(&mut self.b, at);
        let (v_low, v_high) = imm_i128(&mut self.b, v);
        cmp128(&mut self.b, op, low, high, v_low, v_high, is_signed)
    }

    // Parts

    /// Computes what leads to `part` from the part that it is in.
    fn find(&mut self, m: &mut Matcher<'_>, part: PartId) {
        let Some((whole, step)) = m.parts[part].within else {
            return;
        };
        let (ty, of) = (m.parts[part].ty, m.parts[whole].ty);
        let mut known = m.parts[part].known;
        match step {
            Step::Field(i) if self.types().is_unsized(of) => {
                known = self.find_in_unsized(m, whole, i, ty);
            }
            Step::Field(i) => {
                let offset = self.offset_of(of, i);
                let at = self.address_of(m, whole);
                known.at = Some(self.after(at, offset));
            }
            Step::FieldOf(variant, field) => {
                let e = self.enum_type(of);
                let has_size = !self.types().is_zero_sized(ty);
                if has_size && e.scalar().is_some() && !self.types().is_aggregate(ty) {
                    // The integer that tells the variant is the field.
                    known.value = Some(self.value_of(m, whole));
                    known.at = m.parts[whole].known.at;
                } else {
                    let at = self.address_of(m, whole);
                    let offset = e.variants[variant].fields[field].offset;
                    known.at = Some(self.after(at, offset));
                }
            }
            Step::Element(i) => {
                let size = self.types().size_of(ty);
                let first = self.first_element(m, whole);
                known.at = Some(self.after(first, i * size));
            }
            Step::FromEnd(i) => {
                let size = self.types().size_of(ty);
                let first = self.first_element(m, whole);
                let len = self.pointer_to(m, whole).1;
                let index = self.b.binop_imm(BinOp::Sub, len, i as i64);
                let offset = self.b.binop_imm(BinOp::Mul, index, size as i64);
                known.at = Some(self.b.binop(BinOp::Add, first, offset));
            }
            Step::Target if self.types().is_fat_ptr(of) => {
                let pointer = self.in_memory(m, whole);
                known.at = Some(self.materialize_addr(pointer, of));
            }
            Step::Target => {
                let pointer = self.value_of(m, whole);
                known.at = Some(self.as_scalar(pointer, of));
            }
            Step::Returned(deref) => {
                let place = self.address_of(m, whole);
                let mut callee = self.callee(deref);
                callee.first = Some(place);
                known.value = Some(self.emit_call(callee, &[], ty, None));
            }
        }
        m.learn(part, known);
    }

    /// The field `index` of the type `ty` of a struct without a size.
    fn find_in_unsized(
        &mut self,
        m: &mut Matcher<'_>,
        whole: PartId,
        index: usize,
        ty: TypeId,
    ) -> Known {
        let of = m.parts[whole].ty;
        let (data, metadata) = self.pointer_to(m, whole);
        let offset = self.offset_of(of, index);
        let mut known = Known::default();
        if !self.types().is_unsized(ty) {
            known.at = Some(self.after(data, offset));
            return known;
        }
        // The alignment of an object is known at run time only.
        let cap = self.types().packed_align(of);
        let is_moved = cap != Some(1) && self.types().unsized_tail_is_dyn(ty);
        let tail = if is_moved && offset != 0 {
            let offset = self.align_up_dyn_offset(offset, metadata, cap);
            self.b.binop(BinOp::Add, data, offset)
        } else {
            self.after(data, offset)
        };
        let pointer = self.alloc_temp_addr(TY_STR_REF);
        self.store_wide(pointer, tail, metadata);
        known.at = Some(pointer);
        known.pointer = Some((tail, metadata));
        known
    }

    fn offset_of(&self, ty: TypeId, index: usize) -> u64 {
        match self.types().get(ty) {
            TypeKind::Union(u) => u.fields[index].offset,
            _ => self.types().field_offset(ty, index),
        }
    }

    /// The address of the first element of an array or a slice.
    fn first_element(&mut self, m: &mut Matcher<'_>, part: PartId) -> ValueId {
        match self.types().get(m.parts[part].ty) {
            TypeKind::Array { .. } => self.address_of(m, part),
            _ => self.pointer_to(m, part).0,
        }
    }

    /// The pointer to a part without a size, and its metadata.
    fn pointer_to(&mut self, m: &mut Matcher<'_>, part: PartId) -> (ValueId, ValueId) {
        if let Some(pointer) = m.parts[part].known.pointer {
            return pointer;
        }
        let pointer = self.in_memory(m, part);
        let at = self.materialize_addr(pointer, m.parts[part].ty);
        let pointer = self.load_wide(at);
        let known = m.parts[part].known;
        m.learn(
            part,
            Known {
                pointer: Some(pointer),
                ..known
            },
        );
        pointer
    }

    /// Where the part is, or for one without a size, where the pointer to it is.
    fn address_of(&mut self, m: &mut Matcher<'_>, part: PartId) -> ValueId {
        if m.parts[part].known.at.is_none() && m.parts[part].known.value.is_none() {
            self.find(m, part);
        }
        let (known, ty) = (m.parts[part].known, m.parts[part].ty);
        if let Some(at) = known.at {
            return at;
        }
        let value = known.value.expect("a part has a place or a value");
        let at = self.materialize_addr(value, ty);
        m.learn(
            part,
            Known {
                at: Some(at),
                ..known
            },
        );
        at
    }

    /// The part, or for one without a size the pointer to it, where it is.
    fn in_memory(&mut self, m: &mut Matcher<'_>, part: PartId) -> IrVal {
        let is_packed = m.parts[part].is_packed && !self.types().is_unsized(m.parts[part].ty);
        IrVal::at(self.address_of(m, part), is_packed)
    }

    fn value_of(&mut self, m: &mut Matcher<'_>, part: PartId) -> IrVal {
        if m.parts[part].known.at.is_none() && m.parts[part].known.value.is_none() {
            self.find(m, part);
        }
        let Part {
            known,
            ty,
            is_packed,
            ..
        } = m.parts[part];
        if let Some(value) = known.value {
            return value;
        }
        let at = known.at.expect("a part has a place or a value");
        let value = self.load_irval_from_addr(at, ty, is_packed);
        m.learn(
            part,
            Known {
                value: Some(value),
                ..known
            },
        );
        value
    }

    /// The bytes that a string or a pointer to one has, and their number.
    fn text_at(&mut self, m: &mut Matcher<'_>, part: PartId) -> (ValueId, ValueId) {
        let ty = m.parts[part].ty;
        let of = self.types().deref_inner(ty);
        if let TypeKind::Array { len, .. } = *self.types().get(of.unwrap_or(ty)) {
            let at = match of {
                Some(_) => {
                    let pointer = self.value_of(m, part);
                    self.as_scalar(pointer, ty)
                }
                None => self.address_of(m, part),
            };
            return (at, self.b.imm(len as i64));
        }
        self.pointer_to(m, part)
    }

    /// Gives a variable its value, or a reference to that.
    fn give_name(&mut self, m: &mut Matcher<'_>, name: Name) {
        let (local, ty) = (name.local, self.f.locals[name.local.0 as usize].ty);
        let (part, before, others) = match name.of {
            Named::Part(part) if !name.by.is_ref() => {
                let value = self.value_of(m, part);
                return self.store_local_val(local, value, m.parts[part].ty);
            }
            Named::Part(part) => {
                if !self.local_has_storage(local) {
                    return;
                }
                let at = self.address_of(m, part);
                if self.types().is_fat_ptr(ty) {
                    let to = self.local_addr_of(local);
                    let word = self.word();
                    self.b.mcpy(to, at, 2 * word as i64, word as u32);
                } else {
                    self.store_local_val(local, IrVal::Scalar(at), ty);
                }
                return;
            }
            Named::Rest { of, before, others } => (of, before, others),
        };
        let size = self.types().size_of(self.elem_ty(m.parts[part].ty));
        let first = self.first_element(m, part);
        let first = self.after(first, before * size);
        if !name.by.is_ref() {
            let to = self.local_addr_of(local);
            let rest = IrVal::at(first, m.parts[part].is_packed);
            self.store_irval_to_addr(to, rest, ty, false);
        } else if self.types().is_fat_ptr(ty) {
            let len = match *self.types().get(m.parts[part].ty) {
                TypeKind::Array { len, .. } => self.b.imm((len - others) as i64),
                _ => {
                    let len = self.pointer_to(m, part).1;
                    self.b.binop_imm(BinOp::Sub, len, others as i64)
                }
            };
            let to = self.local_addr_of(local);
            self.store_wide(to, first, len);
        } else {
            self.store_local_val(local, IrVal::Scalar(first), ty);
        }
    }
}
