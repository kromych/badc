//! The validation Zig applies to a `switch` before it analyzes a prong: each
//! value of the operand is handled by one item or range, or by `else`, and an
//! `else` handles some value.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::ops::Bound;

use crate::zig::ast::{ExprId, ExprKind, StmtKind, SwitchCase, SwitchProng};
use crate::zig::span::Span;
use crate::zig::types::{ContainerId, FileId, PlaceAttrs, TypeId, TypeKind, UnionFieldInfo};

use super::comptime_val::{
    ComptimeVal, TypedComptime, switch_comptime, switch_value, tag_value, unnamed_enum_ranges,
};
use super::eval::EvalEnv;
use super::{EvalSite, Peer, Sema};
use crate::badc_codegen::bigint::BigInt;

/// The values that the items of a `switch` name: ranges that do not overlap, by
/// their first value.
#[derive(Default)]
struct Covered(BTreeMap<BigInt, BigInt>);

impl Covered {
    /// A range that holds one of the values from `lo` to `hi`.
    fn overlap(&self, lo: &BigInt, hi: &BigInt) -> Option<(&BigInt, &BigInt)> {
        let below = (Bound::Unbounded, Bound::Included(hi));
        (self.0.range::<BigInt, _>(below).next_back()).filter(|(_, end)| lo <= *end)
    }

    /// Adds the values from `lo` to `hi`, and says whether none was there.
    fn add(&mut self, mut lo: BigInt, mut hi: BigInt) -> bool {
        let mut is_new = true;
        while let Some((a, b)) = self.overlap(&lo, &hi) {
            let (a, b) = (a.clone(), b.clone());
            self.0.remove(&a);
            (lo, hi, is_new) = (lo.min(a), hi.max(b), false);
        }
        self.0.insert(lo, hi);
        is_new
    }

    /// Whether they are all integers from `lo` to `hi`.
    fn span(&self, (lo, hi): &(BigInt, BigInt)) -> bool {
        let one = BigInt::from_i128(1);
        let mut next = lo.clone();
        for (a, b) in &self.0 {
            if *a > next {
                return false;
            }
            if b >= hi {
                return true;
            }
            next = next.max(b.add(&one));
        }
        false
    }
}

/// The values a `switch` operand type takes, as the validation sees them.
enum Domain {
    /// Named values, and whether others exist (a non-exhaustive enum).
    Named(Vec<(BigInt, String)>, bool, &'static str),
    /// The integers from the first to the second, or unbounded.
    Ints(Option<(BigInt, BigInt)>),
    ElseRequired,
    AnyError,
    Invalid,
    Unchecked,
}

/// The most values one `inline` prong is expanded to.
const MAX_INLINE_PRONG_VALUES: i128 = 1 << 16;

/// The checked items of one prong, shared by coverage checking,
/// comptime dispatch and the ranges emitted for runtime dispatch.
#[derive(Default)]
pub(super) struct CheckedProng {
    pub(super) values: Vec<(Span, TypedComptime)>,
    pub(super) ranges: Vec<(BigInt, BigInt)>,
    unnamed: bool,
    otherwise: bool,
}

/// A field of a union that an item of a prong selects.
#[derive(Clone, Copy)]
pub(super) struct SelectedField {
    pub(super) index: usize,
    pub(super) ty: TypeId,
    /// Where the item is.
    pub(super) at: Span,
}

impl Sema {
    pub(super) fn check_switch_items(
        &mut self,
        site: EvalSite,
        cond_ty: TypeId,
        prongs: &[SwitchProng],
        env: &EvalEnv,
    ) -> Vec<CheckedProng> {
        let EvalSite { file, cid, span } = site;
        let mut check = SwitchCheck {
            sema: self,
            file,
            cid,
        };
        let Some(ty) = check.switch_tag_type(cond_ty, span) else {
            return Vec::new();
        };
        let domain = check.switch_domain(ty);
        let mut covered = Covered::default();
        let checked = prongs
            .iter()
            .map(|p| {
                let mut arm = CheckedProng {
                    otherwise: p.is_else,
                    ..Default::default()
                };
                for item in &p.cases {
                    let (at, range) = match *item {
                        SwitchCase::Single(e) => {
                            let Some(v) = check.switch_item(e, p.span, ty, env) else {
                                continue;
                            };
                            let n = check.item_number(&v, ty);
                            arm.values.push((check.sema.expr_span(file, e), v));
                            (e, n.map(|v| (v.clone(), v)))
                        }
                        SwitchCase::Range(lo, hi) => {
                            let a = check
                                .switch_item(lo, p.span, ty, env)
                                .and_then(|v| check.item_number(&v, ty));
                            let b = check
                                .switch_item(hi, p.span, ty, env)
                                .and_then(|v| check.item_number(&v, ty));
                            (lo, a.zip(b))
                        }
                        SwitchCase::Unnamed => {
                            arm.unnamed = true;
                            if let Some(ranges) = unnamed_enum_ranges(&check.sema.types, ty) {
                                arm.ranges.extend(ranges);
                            } else {
                                let msg =
                                    "'_' prong only allowed when switching on non-exhaustive enums";
                                check.sema.err(file, p.span, msg);
                            }
                            continue;
                        }
                    };
                    if let Some((lo, hi)) = range {
                        if matches!(domain, Domain::Ints(_) | Domain::Named(..))
                            && !covered.add(lo.clone(), hi.clone())
                        {
                            let at = check.sema.expr_span(file, at);
                            check.sema.err(file, at, "duplicate switch value");
                        }
                        arm.ranges.push((lo, hi));
                    }
                }
                arm
            })
            .collect();
        check.validate_switch(cond_ty, ty, domain, prongs, &covered, span);
        checked
    }

    pub(super) fn chosen_prong(
        &mut self,
        arms: &[CheckedProng],
        cond: &TypedComptime,
    ) -> Option<usize> {
        let value = switch_value(&self.types, &cond.val, cond.ty);
        arms.iter()
            .position(|arm| {
                arm.unnamed && self.types.is_unnamed_enum_value(cond.ty, &cond.val)
                    || arm.values.iter().any(|(_, v)| self.comptime_eq(cond, v))
                    || value
                        .as_ref()
                        .is_some_and(|n| arm.ranges.iter().any(|(a, b)| a <= n && n <= b))
            })
            .or_else(|| arms.iter().position(|arm| arm.otherwise))
    }

    /// The field that the item with the value `tag` at `at` selects in the
    /// tagged union `cond_ty`.
    pub(super) fn selected_field(
        &self,
        cond_ty: TypeId,
        tag: &BigInt,
        at: Span,
    ) -> Option<SelectedField> {
        let TypeKind::Union(u) = self.types.get(cond_ty) else {
            return None;
        };
        let tag_ty = u.tag_ty?;
        let named = |f: &UnionFieldInfo| tag_value(&self.types, tag_ty, f.tag()) == *tag;
        // Tags count up from 0 unless the enum gives them values.
        let counted = (tag.to_i128())
            .and_then(|v| usize::try_from(v).ok())
            .filter(|&i| u.fields.get(i).is_some_and(named));
        let index = counted.or_else(|| u.fields.iter().position(named))?;
        let ty = u.fields[index].ty;
        Some(SelectedField { index, ty, at })
    }

    /// The fields that the items of a prong select in the union `cond_ty`.
    pub(super) fn selected_fields(
        &self,
        cond_ty: TypeId,
        prong: &CheckedProng,
    ) -> Vec<SelectedField> {
        let items = prong.values.iter().zip(&prong.ranges);
        items
            .filter_map(|((at, _), (tag, _))| self.selected_field(cond_ty, tag, *at))
            .collect()
    }

    /// The values an `inline else` prong is analyzed with, as Zig's
    /// `iterateUnhandledItems`: the named tags of an enum or a tagged union,
    /// and each `bool` or integer value that the prongs with the values
    /// `covered` leave.
    pub(super) fn inline_else_values(
        &mut self,
        (file, span): (FileId, Span),
        tag_ty: TypeId,
        covered: &[(BigInt, BigInt)],
    ) -> Option<Vec<BigInt>> {
        self.ensure_type_laid_out(tag_ty);
        let scalar = self.types.backing_int_of(tag_ty).unwrap_or(tag_ty);
        let types = &self.types;
        if let Some(values) = types.named_tag_values(tag_ty) {
            return Some(
                values
                    .into_iter()
                    .map(|v| tag_value(types, tag_ty, &v))
                    .collect(),
            );
        }
        let (min, max) = match (types.get(tag_ty), types.int_info(scalar)) {
            (TypeKind::Bool, _) => (BigInt::from_i128(0), BigInt::from_i128(1)),
            (_, Some((signed, bits))) => BigInt::int_range(signed, bits),
            (TypeKind::ErrorSet(names), _) => {
                let codes = names.iter().filter_map(|n| self.errors_map.get(n));
                return Some(codes.map(|&c| BigInt::from_i128(i128::from(c))).collect());
            }
            (TypeKind::AnyError, _) => {
                let msg = "cannot enumerate values of type `anyerror` for `inline else`";
                self.err(file, span, msg);
                return Some(Vec::new());
            }
            _ => return None,
        };
        let mut covered = covered.to_vec();
        covered.sort();
        let (one, mut next, mut free) = (BigInt::from_i128(1), min, Vec::new());
        for (lo, hi) in covered {
            if lo > next {
                free.push((next.clone(), lo.sub(&one)));
            }
            if hi >= next {
                next = hi.add(&one);
            }
        }
        if next <= max {
            free.push((next, max));
        }
        Some(self.inline_prong_values((file, span), &free))
    }

    /// Each value of an `inline` prong's ranges: the prong is analyzed once
    /// per value, as Zig instantiates it.
    pub(super) fn inline_prong_values(
        &mut self,
        (file, span): (FileId, Span),
        ranges: &[(BigInt, BigInt)],
    ) -> Vec<BigInt> {
        let one = BigInt::from_i128(1);
        let count = (ranges.iter()).fold(BigInt::from_i128(0), |n, (lo, hi)| {
            n.add(&hi.sub(lo)).add(&one)
        });
        if count > BigInt::from_i128(MAX_INLINE_PRONG_VALUES) {
            self.err(
                file,
                span,
                format!("an inline prong names {count} values; at most {MAX_INLINE_PRONG_VALUES} are expanded"),
            );
            return Vec::new();
        }
        let mut values = Vec::new();
        for (lo, hi) in ranges {
            let mut v = lo.clone();
            while v <= *hi {
                let next = v.add(&one);
                values.push(core::mem::replace(&mut v, next));
            }
        }
        values
    }

    /// The operand of type `ty` that an item with the value `v` selects.
    pub(super) fn item_value(&self, ty: TypeId, v: BigInt) -> ComptimeVal {
        match self.types.get(ty) {
            TypeKind::Bool => ComptimeVal::Bool(v != BigInt::from_i128(0)),
            TypeKind::ErrorSet(_) | TypeKind::AnyError => ComptimeVal::Error(v.low_u128() as u16),
            _ => switch_comptime(&self.types, ty, v),
        }
    }

    /// The operands of type `ty` that the prong at `index` is analyzed with
    /// when the operand is known only at run time: one for each value of an
    /// `inline` prong, else one.
    pub(super) fn prong_operands(
        &mut self,
        file: FileId,
        ty: TypeId,
        (prongs, checked): (&[SwitchProng], &[CheckedProng]),
        index: usize,
    ) -> Vec<ComptimeVal> {
        let (prong, arm) = (&prongs[index], &checked[index]);
        let holding = |f: &SelectedField| ComptimeVal::Union {
            field_idx: f.index,
            payload: Box::new(ComptimeVal::RuntimeValue),
        };
        if !prong.is_inline {
            let first = self.selected_fields(ty, arm).first().map(holding);
            return vec![first.unwrap_or(ComptimeVal::RuntimeValue)];
        }
        let site = (file, prong.span);
        let values = if prong.is_else {
            let tag_ty = match self.types.get(ty) {
                TypeKind::Union(u) => u.tag_ty.unwrap_or(ty),
                _ => ty,
            };
            let covered: Vec<_> = checked.iter().flat_map(|c| c.ranges.clone()).collect();
            let mut values = (self.inline_else_values(site, tag_ty, &covered)).unwrap_or_default();
            values.retain(|v| !covered.iter().any(|(lo, hi)| lo <= v && v <= hi));
            values
        } else {
            self.inline_prong_values(site, &arm.ranges)
        };
        (values.into_iter())
            .map(|v| match self.selected_field(ty, &v, prong.span) {
                Some(f) => holding(&f),
                None => self.item_value(ty, v),
            })
            .collect()
    }

    /// The type of a capture at `at` of the fields `fields` of the union
    /// `holder`, which any of them can fill: the peer type of the payloads.
    /// A capture by reference in a place with the attributes `place` has the
    /// peer type of the pointers.
    pub(super) fn capture_type(
        &mut self,
        (file, at): (FileId, Span),
        holder: TypeId,
        fields: &[SelectedField],
        place: Option<PlaceAttrs>,
    ) -> Option<TypeId> {
        let payloads = fields.iter().map(|f| Peer::typed(f.ty, Some(f.at)));
        let payloads: Vec<Peer> = payloads.collect();
        let ty = self.capture_peers((file, at), &payloads, false)?;
        let Some(attrs) = place else {
            return Some(ty);
        };
        let pointers = fields.iter().map(|f| {
            let place = self.types.field_place(attrs, holder, f.index);
            Peer::typed(self.types.place_ptr(f.ty, place), Some(f.at))
        });
        let pointers: Vec<Peer> = pointers.collect();
        self.capture_peers((file, at), &pointers, true)
    }

    pub(super) fn switch_tag(&self, cond: &TypedComptime) -> TypedComptime {
        match (&cond.val, self.types.get(cond.ty)) {
            (ComptimeVal::Union { field_idx, .. }, TypeKind::Union(u)) => {
                let tag = u.fields.get(*field_idx).map(|f| f.tag().clone());
                TypedComptime::new(
                    u.tag_ty.unwrap_or(TypeId::COMPTIME_INT),
                    tag.unwrap_or(ComptimeVal::Undef),
                )
            }
            _ => cond.clone(),
        }
    }
}

struct SwitchCheck<'a> {
    sema: &'a mut Sema,
    file: FileId,
    cid: ContainerId,
}

impl SwitchCheck<'_> {
    fn switch_item(
        &mut self,
        e: ExprId,
        span: Span,
        ty: TypeId,
        env: &EvalEnv,
    ) -> Option<TypedComptime> {
        let item_ty = match self.sema.types.get(ty) {
            TypeKind::ErrorSet(_) => TypeId::ANYERROR,
            _ => ty,
        };
        let cv = self
            .sema
            .eval_comptime_expr(self.file, self.cid, env, e, Some(item_ty))?;
        Some(self.sema.coerce_comptime(self.file, span, cv, item_ty))
    }

    fn item_number(&mut self, cv: &TypedComptime, ty: TypeId) -> Option<BigInt> {
        if self.sema.types.is_packed(ty) {
            let backing = self.sema.types.backing_int_of(ty)?;
            let bits = self.sema.comptime_bitcast(cv.clone(), backing);
            return switch_value(&self.sema.types, &bits.val, backing);
        }
        switch_value(&self.sema.types, &cv.val, ty)
    }

    /// Reports a value two prongs name, a value no prong handles, and an
    /// `else` that handles no value.
    fn validate_switch(
        &mut self,
        cond_ty: TypeId,
        ty: TypeId,
        domain: Domain,
        prongs: &[SwitchProng],
        covered: &Covered,
        span: Span,
    ) {
        let else_prong = prongs.iter().find(|p| p.is_else);
        let under_prong =
            (prongs.iter()).find(|p| p.cases.iter().any(|c| matches!(c, SwitchCase::Unnamed)));
        let has_under = under_prong.is_some();
        let msg = match domain {
            Domain::Unchecked => return,
            Domain::Invalid => format!("invalid switch operand type '{}'", self.type_name(cond_ty)),
            Domain::ElseRequired if else_prong.is_none() => {
                format!(
                    "else prong required when switching on type '{}'",
                    self.type_name(ty)
                )
            }
            Domain::ElseRequired => return,
            Domain::AnyError if else_prong.is_none() => {
                String::from("else prong required when switching on type 'anyerror'")
            }
            Domain::AnyError => return,
            Domain::Named(names, open, what) => {
                // A union holds only its fields' tags, whatever its tag
                // type's mode, so `_` names none of its values.
                let union = matches!(self.sema.types.get(cond_ty), TypeKind::Union(_));
                if let (true, true, Some(p)) = (union, open, under_prong) {
                    let msg = "'_' prong only allowed when switching on non-exhaustive enums";
                    let notes = vec![
                        (p.span, String::from("'_' prong here")),
                        (span, String::from("consider using 'else'")),
                    ];
                    return self.sema.err_with_notes(self.file, span, msg, notes);
                }
                let open = open && !union;
                let missing: Vec<(Span, String)> = (names.iter())
                    .filter(|(v, _)| covered.overlap(v, v).is_none())
                    .map(|(_, n)| (span, format!("unhandled {what}: '{n}'")))
                    .collect();
                match else_prong {
                    None if !missing.is_empty() => {
                        let msg = "switch must handle all possibilities";
                        return self.sema.err_with_notes(self.file, span, msg, missing);
                    }
                    None if open && !has_under => String::from(
                        "switch on non-exhaustive enum must include 'else' or '_' prong or both",
                    ),
                    Some(p) if missing.is_empty() && !(open && !has_under) => {
                        if what == "error value" && self.simple_else_body(p) {
                            return;
                        }
                        let all = if open {
                            "all explicit cases"
                        } else {
                            "all cases"
                        };
                        let msg = format!("unreachable else prong; {all} already handled");
                        return self.sema.err(self.file, p.span, msg);
                    }
                    _ => return,
                }
            }
            Domain::Ints(bounds) => {
                let spans = bounds.is_some_and(|b| covered.span(&b));
                match else_prong {
                    Some(p) if spans => {
                        let msg = "unreachable else prong; all cases already handled";
                        return self.sema.err(self.file, p.span, msg);
                    }
                    None if !spans => String::from("switch must handle all possibilities"),
                    _ => return,
                }
            }
        };
        self.sema.err(self.file, span, msg);
    }

    /// The type a `switch` dispatches on: a tagged union's tag type.
    fn switch_tag_type(&mut self, cond_ty: TypeId, span: Span) -> Option<TypeId> {
        match self.sema.types.get(cond_ty) {
            TypeKind::Union(_) if self.sema.types.is_packed(cond_ty) => Some(cond_ty),
            TypeKind::Union(u) if u.tag_ty.is_none() => {
                (self.sema).err(self.file, span, "switch on union with no attached enum");
                None
            }
            TypeKind::Union(u) => u.tag_ty,
            _ => Some(cond_ty),
        }
    }

    fn switch_domain(&mut self, ty: TypeId) -> Domain {
        let scalar = if self.sema.types.is_packed(ty) {
            self.sema.ensure_type_laid_out(ty);
            self.sema.types.backing_int_of(ty).unwrap_or(ty)
        } else {
            ty
        };
        match self.sema.types.get(scalar).clone() {
            TypeKind::Enum(e) => {
                let names = (e.fields.iter())
                    .map(|f| (tag_value(&self.sema.types, ty, f.value()), f.name.clone()))
                    .collect();
                Domain::Named(names, e.non_exhaustive, "enumeration value")
            }
            TypeKind::Bool => Domain::Ints(Some((BigInt::from_i128(0), BigInt::from_i128(1)))),
            TypeKind::Int { signed, bits } => Domain::Ints(Some(BigInt::int_range(signed, bits))),
            TypeKind::ComptimeInt => Domain::Ints(None),
            TypeKind::ErrorSet(_) | TypeKind::AnyError => match self.sema.error_set_members(ty) {
                Some(names) => {
                    let names = (names.into_iter())
                        .map(|n| {
                            let code = i128::from(self.sema.intern_error(&n));
                            (BigInt::from_i128(code), format!("error.{n}"))
                        })
                        .collect();
                    Domain::Named(names, false, "error value")
                }
                None => Domain::AnyError,
            },
            TypeKind::EnumLiteral
            | TypeKind::Void
            | TypeKind::Fn(_)
            | TypeKind::Pointer(_)
            | TypeKind::Type => Domain::ElseRequired,
            TypeKind::Float { .. } | TypeKind::ComptimeFloat => Domain::Invalid,
            _ => Domain::Unchecked,
        }
    }

    /// Whether an `else` body is one Zig allows after every error is
    /// handled: `unreachable`, `return`, or `return` of its capture.
    fn simple_else_body(&self, p: &SwitchProng) -> bool {
        let ast = &self.sema.files[self.file.0 as usize].ast;
        let capture = p.capture.as_ref().map(|c| c.name.as_str());
        let simple = |k: &ExprKind| match k {
            ExprKind::Unreachable | ExprKind::Return(None) => true,
            ExprKind::Return(Some(e)) => {
                matches!(&ast.expr(*e).kind, ExprKind::Ident(n) if Some(n.as_str()) == capture)
            }
            _ => false,
        };
        match &ast.expr(p.body).kind {
            ExprKind::Block { stmts, .. } => stmts.iter().all(|s| match &ast.stmt(*s).kind {
                StmtKind::Expr(e) => simple(&ast.expr(*e).kind),
                _ => false,
            }),
            k => simple(k),
        }
    }

    fn type_name(&self, ty: TypeId) -> String {
        self.sema.types.type_name(ty)
    }
}
