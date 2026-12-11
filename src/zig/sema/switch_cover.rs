//! The validation Zig applies to a `switch` before it analyzes a prong: each
//! value of the operand is handled by one item or range, or by `else`, and an
//! `else` handles some value.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::zig::ast::{ExprKind, StmtKind, SwitchCase, SwitchProng};
use crate::zig::span::Span;
use crate::zig::types::{TypeId, TypeKind};

use super::body::FnAnalyzer;
use super::eval::EvalEnv;

/// The values a `switch` operand type takes, as the validation sees them.
enum Domain {
    /// Named values, and whether others exist (a non-exhaustive enum).
    Named(Vec<(i128, String)>, bool, &'static str),
    /// The integers from the first to the second, or unbounded.
    Ints(Option<(i128, i128)>),
    ElseRequired,
    AnyError,
    Invalid,
    Unchecked,
}

impl FnAnalyzer<'_> {
    /// Reports a value two prongs name, a value no prong handles, and an
    /// `else` that handles no value.
    pub(super) fn validate_switch(
        &mut self,
        cond_ty: TypeId,
        prongs: &[SwitchProng],
        env: &EvalEnv,
        span: Span,
    ) {
        let else_prong = prongs.iter().find(|p| p.is_else);
        let has_under =
            (prongs.iter().flat_map(|p| &p.cases)).any(|c| matches!(c, SwitchCase::Unnamed));
        let Some(ty) = self.switch_tag_type(cond_ty, span) else {
            return;
        };
        let msg = match self.switch_domain(ty) {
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
                let covered = self.switch_items(prongs, ty, env);
                let missing: Vec<(Span, String)> = (names.iter())
                    .filter(|(v, _)| !covered.iter().any(|&(lo, hi)| lo <= *v && *v <= hi))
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
                let covered = self.switch_items(prongs, ty, env);
                let spans = bounds.is_some_and(|b| ranges_span(&covered, b));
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
            TypeKind::Union(u) if u.tag_ty.is_none() => {
                (self.sema).err(self.file, span, "switch on union with no attached enum");
                None
            }
            TypeKind::Union(u) => u.tag_ty,
            _ => Some(cond_ty),
        }
    }

    fn switch_domain(&mut self, ty: TypeId) -> Domain {
        match self.sema.types.get(ty).clone() {
            TypeKind::Enum(e) => {
                let names = (e.fields.iter())
                    .map(|f| (f.value, f.name.clone()))
                    .collect();
                Domain::Named(names, e.non_exhaustive, "enumeration value")
            }
            TypeKind::Bool => Domain::Ints(Some((0, 1))),
            TypeKind::Int { signed, bits } => Domain::Ints(int_bounds(signed, bits)),
            TypeKind::ComptimeInt => Domain::Ints(None),
            TypeKind::ErrorSet(_) | TypeKind::AnyError => match self.sema.error_set_members(ty) {
                Some(names) => {
                    let names = (names.into_iter())
                        .map(|n| (i128::from(self.sema.intern_error(&n)), format!("error.{n}")))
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

    /// The values the items and ranges of `prongs` name, reporting each
    /// value named twice; `_` takes the values the others leave.
    fn switch_items(
        &mut self,
        prongs: &[SwitchProng],
        ty: TypeId,
        env: &EvalEnv,
    ) -> Vec<(i128, i128)> {
        let mut seen: Vec<(i128, i128)> = Vec::new();
        for p in prongs.iter().filter(|p| !p.is_else) {
            for c in &p.cases {
                let (SwitchCase::Single(e) | SwitchCase::Range(e, _)) = c else {
                    continue;
                };
                let at = self.expr_span(*e);
                for (lo, hi) in self.switch_case_ranges(c, p.span, ty, env) {
                    if seen.iter().any(|&(a, b)| lo <= b && a <= hi) {
                        self.sema.err(self.file, at, "duplicate switch value");
                    }
                    seen.push((lo, hi));
                }
            }
        }
        seen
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

/// The bounds of an integer type that `i128` holds.
fn int_bounds(signed: bool, bits: u16) -> Option<(i128, i128)> {
    match (signed, u32::from(bits)) {
        (_, 0) => Some((0, 0)),
        (true, b @ 1..=128) => Some((i128::MIN >> (128 - b), i128::MAX >> (128 - b))),
        (false, b @ 1..=127) => Some((0, (1i128 << b) - 1)),
        _ => None,
    }
}

/// Whether `ranges` cover every integer from `lo` to `hi`.
fn ranges_span(ranges: &[(i128, i128)], (lo, hi): (i128, i128)) -> bool {
    let mut sorted = ranges.to_vec();
    sorted.sort_unstable();
    let mut next = lo;
    for (a, b) in sorted {
        if a > next {
            return false;
        }
        if b >= hi {
            return true;
        }
        next = next.max(b + 1);
    }
    false
}
