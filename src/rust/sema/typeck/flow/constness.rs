//! What a body may not do that is evaluated at compile time (Reference,
//! `const-eval.const-expr.list`). The functions of the library are taken as declared.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use super::super::body::{Body, BodyDecl, Value, expr_key};
use super::super::defs::{Def, DefId};
use super::super::promote::Promoter;
use super::super::select::Cx;
use super::super::ty::{Arg, Args, Ty, TyKind};
use super::build::Builder;
use super::{Access, Event, Operand, Point, Root};
use crate::rust::ast::{Expr, ExprKind};
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;

/// The kinds of such bodies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Evaluated {
    Function,
    Constant,
    Static,
}

impl fmt::Display for Evaluated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Function => "constant functions",
            Self::Constant => "constants",
            Self::Static => "statics",
        })
    }
}

impl Evaluated {
    /// What the body of `decl` is, if it is one of them and not of the library.
    pub fn of(cx: &Cx<'_>, decl: &BodyDecl<'_>) -> Option<Self> {
        if cx.krate.as_ref().is_some_and(|k| cx.sema.is_library(k)) {
            return None;
        }
        let def = decl.def.map(|id| cx.sema.def(id));
        match (decl.body, def) {
            (Body::Value(_), Some(Def::Static(_))) => Some(Self::Static),
            (Body::Value(_), _) => Some(Self::Constant),
            (Body::Asm(_), _) => None,
            (Body::Block(_), def) => {
                let decl = def.and_then(|def| cx.sema.fn_decl(def));
                decl.filter(|f| f.is_const).map(|_| Self::Function)
            }
        }
    }
}

impl Builder<'_, '_> {
    /// Notes that the body does `what`, which is not allowed if it is evaluated at compile time.
    pub(super) fn not_constant(&mut self, span: Span, what: impl FnOnce(&mut Self) -> String) {
        if let Some(evaluated) = self.evaluated {
            self.not_evaluated(span, |s| format!("{} in {evaluated}", what(s)));
        }
    }

    /// The same with the whole message.
    pub(super) fn not_evaluated(&mut self, span: Span, message: impl FnOnce(&mut Self) -> String) {
        // The first pass has the same places, and code that nothing leads to is not evaluated.
        if self.evaluated.is_some() && self.is_on() && self.is_reached() {
            let error = RustError::new(Phase::Sema, span, message(self));
            self.borrows.errors.push(error);
        }
    }

    /// Whether the crate has the unstable feature.
    fn has_feature(&self, feature: &str) -> bool {
        let krate = self.cx.krate.as_ref();
        krate.is_some_and(|k| k.features.contains(feature))
    }

    /// A value of the type `called` is called.
    pub(super) fn calls_value(&mut self, called: Ty, span: Span) {
        if self.evaluated.is_none() {
            return;
        }
        match self.cx.kind(called) {
            TyKind::FnDef(def, args) => self.calls_function(def, &args, span),
            TyKind::Error => {}
            TyKind::FnPtr(_) => {
                self.not_constant(span, |_| "function pointer calls are not allowed".into());
            }
            _ => self.not_constant(span, |_| "cannot call non-const closure".into()),
        }
    }

    /// The function `def` is called with the arguments `args`.
    pub(super) fn calls_function(&mut self, def: DefId, args: &Args, span: Span) {
        if self.evaluated.is_none() {
            return;
        }
        let is_const = match self.cx.sema.def(def) {
            // The library declares its functions for the arguments of formatting macros as `const`.
            _ if self.cx.sema.is_formatting(def) => false,
            Def::Ctor(..) => true,
            Def::Trait(..) | Def::ImplItem(..) => self.has_feature("const_trait_impl"),
            of => self.cx.sema.fn_decl(of).is_some_and(|f| f.is_const),
        };
        let decl = self.cx.sema.fn_decl(self.cx.sema.def(def));
        let feature = decl.and_then(|f| f.unstable_in_constants.clone());
        let feature = feature.filter(|f| !span.allows_unstable() && !self.has_feature(f));
        if let Some(feature) = feature {
            let cx = &mut *self.cx;
            let args = cx.infer.resolve_args(&mut cx.sema.tys, args);
            self.not_evaluated(span, |s| {
                let what = s.cx.sema.describe_fn(def, &args);
                format!("{what} is not yet stable as a const fn (feature `{feature}`)")
            });
            return;
        }
        if is_const {
            if self
                .cx
                .sema
                .is_library_item(def, "panicking", "panic_display")
            {
                self.displays(args, span);
            }
            return;
        }
        let cx = &mut *self.cx;
        let args = cx.infer.resolve_args(&mut cx.sema.tys, args);
        self.not_constant(span, |s| {
            let sema = &mut *s.cx.sema;
            let what = match sema.is_formatting(def) {
                true => "formatting macro".into(),
                false => sema.describe_fn(def, &args),
            };
            format!("cannot call non-const {what}")
        });
    }

    /// `panic!("{}", value)` with these arguments can only show a string at compile time.
    fn displays(&mut self, args: &Args, span: Span) {
        let shown = args.first().and_then(Arg::ty).map(|ty| self.cx.kind(ty));
        let is_text = |s: &Self, ty: Ty| matches!(s.cx.kind(ty), TyKind::Str);
        if !matches!(shown, Some(TyKind::Ref(_, ty)) if is_text(self, ty)) {
            let message = "argument to `panic!()` in a const context must have type `&str`";
            self.not_evaluated(span, |_| message.into());
        }
    }

    /// Whether the operator `e` calls a method of a trait. Those between numbers do not.
    pub(super) fn is_overloaded_op(&mut self, e: &Expr) -> bool {
        let is_builtin = match &e.kind {
            ExprKind::Binary { lhs, rhs, .. } | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                self.is_builtin_op(lhs, rhs) || self.is_address(self.ty(lhs))
            }
            ExprKind::Unary { expr, .. } => self.is_builtin_op(expr, expr),
            _ => true,
        };
        !is_builtin
    }

    /// A method of a trait is called for an operator or a statement, which `what` describes.
    pub(super) fn calls_trait(&mut self, span: Span, what: impl FnOnce(&mut Self) -> String) {
        if self.evaluated.is_some() && !self.has_feature("const_trait_impl") {
            self.not_constant(span, what);
        }
    }

    /// What ends or is dropped at the point `at` may need a destructor.
    pub(super) fn drops_at(&mut self, at: Point) {
        if self.evaluated.is_some() && self.is_on() {
            self.flow.evaluated.push(at);
        }
    }

    /// The last event gave a place the value of `e`.
    pub(super) fn has_value_of(&mut self, e: &Expr) {
        let event = &self.flow.nodes[self.at.0 as usize].event;
        let gives = matches!(event, Event::Use(_, Access::Init | Access::Assign));
        let Event::Use(place, _) = event else {
            return;
        };
        let place = place.clone();
        if !gives || self.evaluated.is_none() {
            return;
        }
        let is_empty = !self.has_destructor(e);
        if is_empty {
            self.flow.empty.push(self.at);
        }
        if let (Root::Local(id), true) = (place.root, place.steps.is_empty()) {
            self.plain.retain(|other| *other != id);
            self.plain.extend(is_empty.then_some(id));
        }
    }

    /// A statement drops `value`, which is that of `e`.
    pub(super) fn drops_value(&mut self, value: Operand, e: &Expr) {
        let is_dropped = self.evaluated.is_some()
            && self.is_on()
            && self.borrows.can_drop(value.of.ty)
            && self.has_destructor(e);
        if is_dropped {
            let message = self.borrows.runs_destructor(value.of.ty);
            self.not_evaluated(e.span, |_| message);
        }
    }

    /// Whether dropping the value of `e` does something.
    fn has_destructor(&mut self, e: &Expr) -> bool {
        let of_variable = self.out.values.get(&expr_key(e));
        if matches!(of_variable, Some(Value::Local(id)) if self.plain.contains(id)) {
            return false;
        }
        let mut promoter = Promoter {
            in_constant: true,
            through: Vec::new(),
            out: self.out,
            borrows: &mut self.borrows,
        };
        promoter.drops(e)
    }

    pub(super) fn is_address(&self, ty: Ty) -> bool {
        matches!(
            self.cx.kind(ty),
            TyKind::Ptr(..) | TyKind::FnPtr(_) | TyKind::FnDef(..)
        )
    }
}
