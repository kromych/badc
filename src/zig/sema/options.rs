//! The option operands of builtins: each is coerced to its `std.builtin`
//! type and read by value, as Zig's Sema resolves them.

use alloc::format;
use alloc::string::String;
use alloc::vec;

use crate::zig::ast::ExprId;
use crate::zig::hir::HirAtomicRmwOp;
use crate::zig::span::Span;
use crate::zig::types::*;

use super::Sema;
use super::comptime_val::*;
use super::eval::{EvalFlow, EvalFrame, EvalMode};

/// An option operand of a builtin.
#[derive(Clone, Copy)]
pub(crate) struct BuiltinOption {
    /// The declaration of `std.builtin` that types it; `None` for `bool`.
    decl: Option<&'static str>,
    /// Zig's note when the operand is not comptime-known.
    note: &'static str,
    /// AstGen evaluates it as a comptime expression, not as run-time code.
    comptime: bool,
}

const fn option(decl: &'static str, note: &'static str, comptime: bool) -> BuiltinOption {
    BuiltinOption {
        decl: Some(decl),
        note,
        comptime,
    }
}

pub(crate) const ATOMIC_ORDER: BuiltinOption =
    option("AtomicOrder", "atomic order must be comptime-known", false);
pub(crate) const ATOMIC_RMW_OP: BuiltinOption = option(
    "AtomicRmwOp",
    "'@atomicRmw' operation must be comptime-known",
    false,
);
pub(crate) const REDUCE_OP: BuiltinOption = option(
    "ReduceOp",
    "'@reduce' operation must be comptime-known",
    false,
);
pub(crate) const FLOAT_MODE: BuiltinOption = option(
    "FloatMode",
    "operand to '@setFloatMode' must be comptime-known",
    false,
);
pub(crate) const RUNTIME_SAFETY: BuiltinOption = BuiltinOption {
    decl: None,
    note: "operand to '@setRuntimeSafety' must be comptime-known",
    comptime: false,
};
pub(crate) const BRANCH_HINT: BuiltinOption = option(
    "BranchHint",
    "operand to '@branchHint' must be comptime-known",
    true,
);
pub(crate) const CALL_MODIFIER: BuiltinOption =
    option("CallModifier", "call modifier must be comptime-known", true);
pub(crate) const PREFETCH_OPTIONS: BuiltinOption = option(
    "PrefetchOptions",
    "prefetch options must be comptime-known",
    true,
);
pub(crate) const EXPORT_OPTIONS: BuiltinOption = option(
    "ExportOptions",
    "export options must be comptime-known",
    true,
);
pub(crate) const EXTERN_OPTIONS: BuiltinOption = option(
    "ExternOptions",
    "extern options must be comptime-known",
    true,
);

/// The value of an option operand.
pub(crate) enum Operand {
    /// Comptime-known, of the option's type.
    Known(TypedComptime),
    /// Run-time while run-time code is folded; nothing is reported.
    Runtime,
    /// An error is reported.
    Failed,
}

impl Operand {
    pub(crate) fn known(self) -> Option<TypedComptime> {
        match self {
            Operand::Known(cv) => Some(cv),
            _ => None,
        }
    }
}

impl Sema {
    /// The option operand `e` of a builtin, evaluated as AstGen lowers it:
    /// in a comptime scope when the option says so, else as run-time code
    /// when `runtime` or while run-time code is folded. It is coerced to the
    /// option's type, and must be comptime-known.
    pub(crate) fn builtin_option(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        e: ExprId,
        opt: BuiltinOption,
        runtime: bool,
    ) -> Operand {
        let ty = match opt.decl {
            Some(decl) => self.std_builtin_type(decl),
            None => Some(TypeId::BOOL),
        };
        let span = self.files[file.0 as usize].ast.expr(e).span;
        let (report, diags) = (runtime || !frame.mode.folding_runtime, self.reports);
        let mode = if opt.comptime {
            EvalMode::COMPTIME
        } else {
            EvalMode {
                folding_runtime: runtime || frame.mode.folding_runtime,
                ..frame.mode
            }
        };
        let flow = frame.with_mode(mode, |f| self.eval_expr_flow(file, cid, f, e, ty));
        let cv = match flow {
            EvalFlow::Value(cv) if self.reports == diags => cv,
            _ if self.reports != diags => return Operand::Failed,
            _ => TypedComptime::new(TypeId::VOID, ComptimeVal::RuntimeValue),
        };
        if cv.val.holds_runtime() {
            if !report {
                return Operand::Runtime;
            }
            let note = vec![(span, String::from(opt.note))];
            self.err_with_notes(file, span, "unable to resolve comptime value", note);
            return Operand::Failed;
        }
        let Some(ty) = ty else {
            return Operand::Known(cv);
        };
        let cv = self.coerce_comptime(file, span, cv, ty);
        if self.reports != diags {
            return Operand::Failed;
        }
        Operand::Known(cv)
    }

    /// Field `name` of the struct value `cv`.
    pub(crate) fn option_field(&mut self, cv: &TypedComptime, name: &str) -> Option<TypedComptime> {
        self.ensure_fields(cv.ty);
        let TypeKind::Struct(st) = self.types.get(cv.ty) else {
            return None;
        };
        let i = st.fields.iter().position(|f| f.name == name)?;
        let ty = st.fields[i].ty;
        match &cv.val {
            ComptimeVal::Struct(v) => Some(TypedComptime::new(ty, v.get(i)?.clone())),
            _ => None,
        }
    }
}

/// `std.builtin.AtomicOrder`, weakest first.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub(crate) enum AtomicOrder {
    Unordered,
    Monotonic,
    Acquire,
    Release,
    AcqRel,
    SeqCst,
}

impl Sema {
    /// The value in `tags` of the tag that `cv`, a value of the enum
    /// `std.builtin.<name>`, names; `None` after an error.
    pub(crate) fn option_tag<T: Copy>(
        &mut self,
        file: FileId,
        span: Span,
        cv: &TypedComptime,
        (name, tags): (&str, &[(&str, T)]),
    ) -> Option<T> {
        let Some(tag) = self.enum_tag_name(cv) else {
            let found = self.types.type_name(cv.ty);
            let msg = format!("expected type `std.builtin.{name}`, found `{found}`");
            self.err(file, span, msg);
            return None;
        };
        let value = tags.iter().find(|(t, _)| *t == tag).map(|&(_, v)| v);
        if value.is_none() {
            let msg = format!("enum `std.builtin.{name}` has no member named `{tag}`");
            self.err(file, span, msg);
        }
        value
    }

    /// The atomic order `cv` names; `None` after an error.
    pub(crate) fn atomic_order(
        &mut self,
        file: FileId,
        span: Span,
        cv: &TypedComptime,
    ) -> Option<AtomicOrder> {
        use AtomicOrder::*;
        let tags = [
            ("unordered", Unordered),
            ("monotonic", Monotonic),
            ("acquire", Acquire),
            ("release", Release),
            ("acq_rel", AcqRel),
            ("seq_cst", SeqCst),
        ];
        self.option_tag(file, span, cv, ("AtomicOrder", &tags))
    }

    /// The operation of `@atomicRmw` that `cv` names; `None` after an error.
    pub(crate) fn atomic_rmw_op(
        &mut self,
        file: FileId,
        span: Span,
        cv: &TypedComptime,
    ) -> Option<HirAtomicRmwOp> {
        use HirAtomicRmwOp::*;
        let tags = [
            ("Xchg", Xchg),
            ("Add", Add),
            ("Sub", Sub),
            ("And", And),
            ("Nand", Nand),
            ("Or", Or),
            ("Xor", Xor),
            ("Max", Max),
            ("Min", Min),
        ];
        self.option_tag(file, span, cv, ("AtomicRmwOp", &tags))
    }
}
