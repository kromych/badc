//! Diagnostic helpers (warnings, errors, type-mismatch checks).
//!
//! Centralizes the `<file>:<line>: <kind>: <msg>` formatting plus the
//! lax type-compatibility predicate that
//! [`Compiler::type_warning`] uses to decide whether a mixed
//! pointer / integer / struct assignment is worth surfacing.
//!
//! Warnings go through `Compiler::sink` and never fail the compile
//! at their site.

mod uninitialized;

use super::super::ast::expr_ty;
use super::super::ast::{Expr, ExprId, ShortCircuitOp, Stmt, StmtId, UnOp};
use super::super::irgen::fold_const_int_binop;
use super::Compiler;
use crate::badc_codegen::diag::Site;
use crate::badc_codegen::diag::{Code, Loc};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::BinOp;
use crate::badc_codegen::ir::imm_safe_binop;
use crate::badc_codegen::symbol::Disuse;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{
    bool_ptr_depth, is_bool_ty, is_floating_scalar, is_pointer_ty, is_struct_ty,
    is_struct_value_ty, is_unsigned_ty, is_void_ty, narrow_const_int, remove_ptr_level, sign_blind,
    signed_ty, strip_unsigned, struct_ptr_depth, void_ptr_ty,
};

/// A target-vs-source type mismatch reported by
/// [`Compiler::type_warning_with_flags`]. `no_conversion` marks the
/// mismatches C99 defines no conversion for: those are constraint
/// violations the call site rejects, the rest stay warnings.
/// A use of a `deprecated` type in declaration specifiers, diagnosed once
/// the declarator's own attributes are known.
#[derive(Clone, Debug)]
pub(crate) struct DeprecatedUse {
    code: Code,
    text: alloc::string::String,
    file: alloc::string::String,
    at: Site,
}

/// The diagnostic of a use of `name`, so marked.
fn deprecated_text(name: &str, why: &Disuse) -> (Code, alloc::string::String) {
    let (code, what) = match why.unavailable {
        true => (Code::UNAVAILABLE_DECLARATIONS, "unavailable"),
        false => (Code::DEPRECATED_DECLARATIONS, "deprecated"),
    };
    match why.message.is_empty() {
        true => (code, alloc::format!("`{name}` is {what}")),
        false => (code, alloc::format!("`{name}` is {what}: {}", why.message)),
    }
}

#[derive(Clone, Copy)]
pub(super) struct TypeMismatch {
    pub code: Code,
    pub reason: &'static str,
    pub no_conversion: bool,
}

impl TypeMismatch {
    fn warn(code: Code, reason: &'static str) -> Option<Self> {
        Some(Self {
            code,
            reason,
            no_conversion: false,
        })
    }
}

/// The C99 6.2.5 category of an operand.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Operand {
    Integer,
    Floating,
    Pointer,
    /// `void`, a structure or union, or a GNU vector.
    Other,
}

impl Operand {
    fn arithmetic(self) -> bool {
        matches!(self, Operand::Integer | Operand::Floating)
    }
}

/// An operand category a C99 constraint requires.
#[derive(Clone, Copy)]
pub(super) enum Category {
    Scalar,
    Arithmetic,
    Integer,
}

impl Category {
    fn admits(self, operand: Operand) -> bool {
        match self {
            Category::Scalar => operand != Operand::Other,
            Category::Arithmetic => operand.arithmetic(),
            Category::Integer => operand == Operand::Integer,
        }
    }
}

/// C99 6.5.5-6.5.14 and 6.5.16.2p1-2: whether binary `op`, or `op=` when
/// `compound`, takes these operands. A pointer compared with an integer is
/// accepted, as existing practice has it.
fn binary_operands_fit(op: &str, compound: bool, l: Operand, r: Operand) -> bool {
    use Operand::{Integer, Pointer};
    let arithmetic = l.arithmetic() && r.arithmetic();
    match op {
        "*" | "/" => arithmetic,
        "%" | "<<" | ">>" | "&" | "^" | "|" => l == Integer && r == Integer,
        "+" | "-" if compound => arithmetic || (l == Pointer && r == Integer),
        "+" => arithmetic || matches!((l, r), (Pointer, Integer) | (Integer, Pointer)),
        "-" => arithmetic || (l == Pointer && matches!(r, Integer | Pointer)),
        "&&" | "||" => Category::Scalar.admits(l) && Category::Scalar.admits(r),
        _ => arithmetic || matches!((l, r), (Pointer, Integer | Pointer) | (Integer, Pointer)),
    }
}

impl Compiler {
    /// Whether the pointer keys `a` and `b` (`QualifierTable::pointer_conversion_key`)
    /// point to compatible types (C99 6.2.7): equal ones, an enumerated type
    /// and its integer type (6.7.2.2p4), or arrays of compatible elements whose
    /// bounds agree where both are known (6.7.5.2p6). An array's qualifiers are
    /// its elements' (6.7.3p8), so one directly pointed to compares without them.
    fn pointees_compatible(&self, a: i64, b: i64) -> bool {
        let structs = &self.structs;
        use crate::badc_codegen::types::{
            array_shape, enum_compatible, markers_of, struct_id_of, without_volatile_bit,
        };
        if enum_compatible(without_volatile_bit(a), without_volatile_bit(b)) {
            return true;
        }
        let array = |t: i64| {
            (is_struct_ty(t) && struct_ptr_depth(t) > 0)
                .then(|| struct_id_of(t))
                .filter(|&id| structs.get(id).is_some_and(|s| s.is_array))
        };
        let (Some(x), Some(y)) = (array(a), array(b)) else {
            return false;
        };
        let depth = struct_ptr_depth(a);
        if depth != struct_ptr_depth(b) || markers_of(a) != markers_of(b) {
            return false;
        }
        let ((ex, dx), (ey, dy)) = (array_shape(structs, x), array_shape(structs, y));
        let elem = |t: i64| {
            let t = if depth == 1 {
                self.quals.unqualified_version_ty(t)
            } else {
                self.quals.without_aligns(t)
            };
            without_volatile_bit(t)
        };
        enum_compatible(elem(ex), elem(ey))
            && dx.len() == dy.len()
            && dx.iter().zip(&dy).all(|(m, n)| *m < 0 || *n < 0 || m == n)
    }
}
/// Whether the pointer keys `a` and `b` point directly to integer types,
/// neither enumerated nor `_Bool`, that differ only in signedness, plain
/// `char` being a type of its own (C99 6.2.5p15).
fn sign_only_difference(structs: &[crate::badc_codegen::types::StructDef], a: i64, b: i64) -> bool {
    use crate::badc_codegen::types::{ptr_depth_of, struct_id_of};
    if sign_blind(a) != sign_blind(b)
        || crate::badc_codegen::types::enum_id_of(a).is_some()
        || ptr_depth_of(a) != 1
    {
        return false;
    }
    let pointee = remove_ptr_level(strip_unsigned(a));
    let int128 = is_struct_ty(pointee)
        && structs
            .get(struct_id_of(pointee))
            .is_some_and(|s| s.is_int128());
    int128
        || [Ty::Char, Ty::Short, Ty::Int, Ty::Long, Ty::LongLong]
            .iter()
            .any(|&t| pointee == t as i64)
}

/// A file's lines as a diagnostic quotes them: its text, `None` for the
/// unit's own, which the compiler keeps, and where each line starts.
pub(super) struct Written {
    text: Option<alloc::string::String>,
    starts: alloc::vec::Vec<usize>,
}

#[cfg(feature = "std")]
fn read_written(path: &str) -> Option<alloc::string::String> {
    let bytes = std::fs::read(path).ok()?;
    Some(alloc::string::String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(not(feature = "std"))]
fn read_written(_: &str) -> Option<alloc::string::String> {
    None
}

/// What the AST integer folder admits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fold {
    /// An integer constant expression (C99 6.6p6): a cast converts an
    /// integer or the floating constant it is applied to, and no pointer.
    Ice,
    /// Any integer value the constant operands fix.
    Value,
    /// [`Fold::Value`] plus the operands that decide an operation alone:
    /// `x && 0`, `x || 1`, `x & 0`, `x * 0`, `x | ~0`, `x - x`, `x ^ x`
    /// and a comma expression's right operand (C99 6.5.17). The value
    /// does not make an operand constant; it answers which way control
    /// goes.
    Flow,
}

impl Compiler {
    /// C99 6.9.1p12: reaching the closing brace of a value-returning
    /// function without executing a `return value;` leaves the value
    /// indeterminate -- undefined behavior if the caller uses it, but
    /// not a constraint violation, and the codegen synthesizes a
    /// `return 0` for the fall-through, so this is a warning, not an
    /// error. `main` is exempt (5.1.2.2.3 supplies a default 0).
    ///
    /// The analysis reports a fall-through only when control certainly
    /// reaches the end, and only with the noreturn information available
    /// to it: a function whose last statement is a call into a
    /// `_Noreturn` callee does not fall through, but one ending in a
    /// callee whose noreturn attribute is hidden behind a macro that
    /// expands to nothing (no `__GNUC__` / `__clang__`) cannot be seen
    /// as noreturn, so a hard error would reject valid code. Constructs
    /// it does not model precisely -- `switch`, `goto`, labels -- are
    /// treated as not falling through, so the diagnostic never fires on
    /// a function that uses them.
    pub(super) fn check_non_void_fall_off(&mut self) {
        // A naked function's asm returns its value itself.
        if self.current_func_returns_void
            || self.current_function_name == "main"
            || self.current_func_attrs.is_naked
        {
            return;
        }
        let Some(body) = self.ast.body else {
            return;
        };
        if self.stmt_may_fall_through(body) {
            let name = self.current_function_name.clone();
            self.warn_at(
                Code::RETURN_TYPE,
                self.site(),
                alloc::format!(
                    "control reaches end of non-void function `{name}` \
                     without returning a value"
                ),
            );
        }
    }

    /// True when control may reach the statement immediately after
    /// `id`. Returns `false` for any construct whose exit the analysis
    /// does not model precisely, so the caller's diagnostic stays
    /// conservative (no false positives).
    fn stmt_may_fall_through(&self, id: StmtId) -> bool {
        match self.ast.stmt(id) {
            Stmt::Return(_)
            | Stmt::Goto(_)
            | Stmt::CleanupJump { .. }
            | Stmt::Break
            | Stmt::Continue => false,
            // A call to a `_Noreturn` function does not reach its
            // continuation; any other expression statement does.
            Stmt::Expr(e) => !self.expr_is_noreturn_call(*e),
            Stmt::Decl(_) => true,
            Stmt::Compound(items) => {
                // Control reaches the block's end iff it flows through
                // every item. The first item that cannot fall through
                // makes the rest unreachable.
                let mut reachable = true;
                for item in items {
                    if !reachable {
                        break;
                    }
                    reachable = self.stmt_may_fall_through(*item);
                }
                reachable
            }
            Stmt::If {
                cond,
                then_s,
                else_s,
            } => {
                let then_ft = || self.stmt_may_fall_through(*then_s);
                // No else: the false branch reaches the continuation.
                let else_ft = || else_s.is_none_or(|e| self.stmt_may_fall_through(e));
                // A constant condition leaves the other branch dead.
                match self.expr_truth(*cond) {
                    Some(false) => else_ft(),
                    Some(true) => then_ft(),
                    None => then_ft() || else_ft(),
                }
            }
            // A `while` checks its condition first, so it falls through
            // whenever the condition is not a non-zero constant, or a
            // `break` targets it.
            Stmt::While { cond, body } => {
                self.expr_truth(*cond) != Some(true) || self.stmt_has_loop_break(*body)
            }
            // A `do`/`while` runs its body before the condition, so it
            // reaches the exit test only if the body falls through to it.
            // A body that always returns never reaches `while (cond)`, so
            // the loop falls through only via a targeting `break`. This is
            // the `do { ...; return; } while (0)` macro idiom.
            Stmt::DoWhile { body, cond } => {
                (self.stmt_may_fall_through(*body) && self.expr_truth(*cond) != Some(true))
                    || self.stmt_has_loop_break(*body)
            }
            Stmt::For { cond, body, .. } => {
                let infinite = cond.is_none_or(|c| self.expr_truth(c) == Some(true));
                !infinite || self.stmt_has_loop_break(*body)
            }
            // Switch / Labeled / Case / Default: control flow not
            // modeled precisely. Treat as not falling through so the
            // diagnostic never fires on a function that uses them.
            _ => false,
        }
    }

    /// True when `e` does not return to its continuation: a direct call
    /// to a `_Noreturn` function, or `__builtin_trap()`.
    fn expr_is_noreturn_call(&self, e: ExprId) -> bool {
        match self.ast.expr(e) {
            Expr::Call { callee, .. } => {
                let Expr::Ident { sym, .. } = self.ast.expr(*callee) else {
                    return false;
                };
                self.symbols
                    .get(*sym as usize)
                    .is_some_and(|s| s.is_noreturn)
            }
            Expr::Intrinsic { kind, .. } => crate::badc_codegen::op::Intrinsic::is_noreturn(*kind),
            Expr::MsIntrinsic { op, .. } => op.is_noreturn(),
            _ => false,
        }
    }

    /// The truth value of the controlling expression `e` when its known
    /// operands decide it, as the -Wreturn-type flow analysis folds it
    /// ([`Fold::Flow`]).
    fn expr_truth(&self, e: ExprId) -> Option<bool> {
        if let Some(v) = self.const_int(e, Fold::Flow) {
            return Some(v != 0);
        }
        match self.ast.expr(e) {
            // A set bit survives `|` whatever the other operand holds.
            Expr::Binary {
                op: BinOp::Or,
                lhs,
                rhs,
                ty,
            } => [*lhs, *rhs]
                .into_iter()
                .any(|x| {
                    (self.const_int(x, Fold::Flow))
                        .and_then(|v| self.narrow_to(*ty, v))
                        .is_some_and(|v| v != 0)
                })
                .then_some(true),
            _ => self.expr_is_nonzero_const(e).then_some(true),
        }
    }

    /// True when `e` is a non-zero integer constant -- an always-taken
    /// loop condition. Looks through a cast (`while ((Bool)1)`, the
    /// common boolean-macro spelling): a cast of a constant is still a
    /// constant. Treating a cast that happens to truncate to zero as
    /// non-zero would only miss a fall-through, never invent one.
    fn expr_is_nonzero_const(&self, e: ExprId) -> bool {
        match self.ast.expr(e) {
            Expr::IntLit { val, .. } => *val != 0,
            Expr::Cast { child, .. } => self.expr_is_nonzero_const(*child),
            _ => false,
        }
    }

    /// C99 6.3.2.3p3: an integer constant expression with the value 0,
    /// or such an expression cast to `void *`, is a null pointer
    /// constant. Only literal-rooted operands fold, so an operand
    /// naming an object -- `(void *)((long)x * 0l)` -- is correctly not
    /// a null pointer constant even though it evaluates to zero.
    pub(super) fn expr_is_null_pointer_constant(&self, e: ExprId) -> bool {
        let e = match self.ast.expr(e) {
            Expr::Cast { child, to_ty } if *to_ty == void_ptr_ty() => *child,
            _ => e,
        };
        expr_ty(self.ast.expr(e)).is_some_and(|t| !is_pointer_ty(t) && !is_floating_scalar(t))
            && self.const_int(e, Fold::Ice) == Some(0)
    }

    /// [`Self::expr_is_null_pointer_constant`] for the value in hand, which
    /// every conversion to a pointer type asks.
    pub(super) fn value_is_null_pointer_constant(&self) -> bool {
        self.ast_acc.map_or(self.last_emit_is_zero(), |e| {
            self.expr_is_null_pointer_constant(e)
        })
    }

    /// GCC warns on different widths in either direction, except for
    /// truth tests (C17 6.3.1.2) and integer constant addresses.
    pub(super) fn check_pointer_cast_size(&mut self, to: i64, from: i64, at: Site) {
        let (code, text) = match (self.operand(to), self.operand(from)) {
            (Operand::Integer, Operand::Pointer) if !is_bool_ty(to) => (
                Code::POINTER_TO_INT_CAST,
                "cast from pointer to integer of different size",
            ),
            (Operand::Pointer, Operand::Integer) => (
                Code::INT_TO_POINTER_CAST,
                "cast to pointer from integer of different size",
            ),
            _ => return,
        };
        if self.size_of_type(to) == self.size_of_type(from)
            || (code == Code::INT_TO_POINTER_CAST
                && self
                    .ast_acc
                    .is_some_and(|id| self.const_int(id, Fold::Ice).is_some()))
        {
            return;
        }
        self.warn_at(code, at, text.into());
    }

    /// Fold a literal-rooted integer constant expression, each value in its
    /// own type: a cast to an integer type converts (C99 6.3.1.3).
    pub(super) fn expr_const_int(&self, e: ExprId) -> Option<i64> {
        self.const_int(e, Fold::Value)
    }

    /// [`Self::expr_const_int`] under `mode`.
    fn const_int(&self, e: ExprId, mode: Fold) -> Option<i64> {
        if let Expr::IntLit { val, .. } = self.ast.expr(e) {
            return Some(*val);
        }
        let key = (e, mode as u8);
        if let Some(&held) = self.ast.folds.borrow().get(&key) {
            return held;
        }
        let v = self.fold_int(e, mode);
        self.ast.folds.borrow_mut().insert(key, v);
        v
    }

    /// The fold of `e` from its operands' folds.
    fn fold_int(&self, e: ExprId, mode: Fold) -> Option<i64> {
        let ice = mode == Fold::Ice;
        match self.ast.expr(e) {
            Expr::IntLit { val, .. } => Some(*val),
            Expr::Cast { child, to_ty }
                if !is_pointer_ty(*to_ty) && !is_floating_scalar(*to_ty) =>
            {
                let v = match self.ast.expr(*child) {
                    Expr::FloatLit { bits, .. } if ice => f64::from_bits(*bits) as i64,
                    c if ice && expr_ty(c).is_none_or(is_pointer_ty) => return None,
                    _ => self.const_int(*child, mode)?,
                };
                let (bytes, is_bool) = (self.size_of_type(*to_ty), is_bool_ty(*to_ty));
                Some(narrow_const_int(bytes, is_unsigned_ty(*to_ty), is_bool, v as i128) as i64)
            }
            Expr::Cast { .. } if ice => None,
            Expr::Cast { child, .. } => self.const_int(*child, mode),
            Expr::Unary { op, child, ty } => {
                let v = self.const_int(*child, mode)?;
                match op {
                    UnOp::Neg => Some(v.wrapping_neg()),
                    UnOp::BitNot => Some(!v),
                    UnOp::Renormalize { .. } => {
                        let bytes = self.size_of_type(*ty);
                        Some(crate::badc_codegen::types::narrow_const_int(
                            bytes, false, false, v as i128,
                        ) as i64)
                    }
                    UnOp::AddrOf | UnOp::Deref => None,
                }
            }
            Expr::Binary { op, lhs, rhs, ty } => {
                // `/` and `%` are integer constant expressions (C99 6.6)
                // but are not immediate-foldable, so they are admitted
                // alongside the imm-safe set. A zero divisor is undefined
                // and thus not a constant.
                let divmod = matches!(*op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu);
                if !imm_safe_binop(*op) && !divmod {
                    return None;
                }
                let (l, r) = (self.const_int(*lhs, mode), self.const_int(*rhs, mode));
                if let (Some(l), Some(r)) = (l, r) {
                    return fold_const_int_binop(
                        &self.ast,
                        self.target,
                        *op,
                        *ty,
                        (*lhs, l),
                        (*rhs, r),
                    );
                }
                if mode != Fold::Flow {
                    return None;
                }
                match op {
                    // Constant whatever the other operand iff its two
                    // extremes agree: `x & 0`, `x * 0`, `x | ~0`.
                    BinOp::And | BinOp::Or | BinOp::Mul => {
                        let k = l.or(r)?;
                        let at = |x| {
                            let v = fold_const_int_binop(
                                &self.ast,
                                self.target,
                                *op,
                                *ty,
                                (*lhs, x),
                                (*rhs, k),
                            );
                            v.and_then(|v| self.narrow_to(*ty, v))
                        };
                        let v = at(0)?;
                        (at(-1)? == v).then_some(v)
                    }
                    BinOp::Sub | BinOp::Xor if self.same_object(*lhs, *rhs) => Some(0),
                    _ => None,
                }
            }
            Expr::ShortCircuit { op, lhs, rhs, .. } => {
                let decides = *op == ShortCircuitOp::Lor;
                let truth = |x| self.const_int(x, mode).map(|v| v != 0);
                let (l, r) = (truth(*lhs), truth(*rhs));
                let decided = l == Some(decides) || mode == Fold::Flow && r == Some(decides);
                if decided {
                    Some(decides as i64)
                } else {
                    l.and(r).map(|_| (!decides) as i64)
                }
            }
            Expr::Comma { rhs, .. } if mode == Fold::Flow => self.const_int(*rhs, mode),
            // A conditional with a constant condition folds to its selected
            // arm (C99 6.6p3 exempts the unevaluated arm), so the
            // `__builtin_choose_expr`-style constant max/min idioms remain
            // null-pointer-constant material.
            Expr::Ternary {
                cond,
                then_e,
                else_e,
                ..
            } => {
                let c = self.const_int(*cond, mode)?;
                self.const_int(if c != 0 { *then_e } else { *else_e }, mode)
            }
            _ => None,
        }
    }

    /// Whether `a` and `b` read one non-volatile object, so `a - b` and
    /// `a ^ b` are 0.
    fn same_object(&self, a: ExprId, b: ExprId) -> bool {
        match (self.ast.expr(a), self.ast.expr(b)) {
            (Expr::Ident { sym: x, ty, .. }, Expr::Ident { sym: y, .. }) => {
                x == y && !self.quals.is_volatile_object_ty(*ty)
            }
            _ => false,
        }
    }

    /// True when the loop body contains a `break` that targets this
    /// loop. Descent stops at a nested loop or switch, which captures
    /// its own `break`.
    fn stmt_has_loop_break(&self, id: StmtId) -> bool {
        match self.ast.stmt(id) {
            Stmt::Break => true,
            Stmt::While { .. } | Stmt::DoWhile { .. } | Stmt::For { .. } | Stmt::Switch { .. } => {
                false
            }
            Stmt::Compound(items) => items.iter().any(|s| self.stmt_has_loop_break(*s)),
            // A constant condition's dead branch is entered only by a `goto`,
            // which this walk does not follow, so its `break` does not count:
            // `for (;; ({ goto l; })) if (0) { l: break; } else return v;`
            // never reaches the jump, since the body returns.
            Stmt::If {
                cond,
                then_s,
                else_s,
            } => {
                let then_b = || self.stmt_has_loop_break(*then_s);
                let else_b = || else_s.is_some_and(|e| self.stmt_has_loop_break(e));
                match self.expr_const_int(*cond) {
                    Some(0) => else_b(),
                    Some(_) => then_b(),
                    None => then_b() || else_b(),
                }
            }
            Stmt::Labeled { body, .. } | Stmt::Case { body, .. } | Stmt::Default { body, .. } => {
                self.stmt_has_loop_break(*body)
            }
            _ => false,
        }
    }

    /// Report `code` at `at`. The sink resolves the level from the
    /// command line and the pragmas in effect at that position and
    /// drops the diagnostic when it is ignored; what survives lands on
    /// `Program.warnings`. Raising one to an error does not unwind --
    /// the driver fails the unit at the phase boundary. A row nothing
    /// raises above `Ignore` returns without locating its site.
    pub(super) fn warn_at(&mut self, code: Code, at: Site, message: alloc::string::String) {
        if !self.sink.may_emit(code) || self.suppressed_in(code, &self.lex.file) {
            return;
        }
        let (loc, source) = self.locate(&self.lex.file, at);
        self.sink.emit_with_source(code, Some(loc), message, source);
    }

    /// Diagnose a use of `idx` here if it is `deprecated` or unavailable.
    pub(super) fn warn_deprecated_use(&mut self, idx: usize) {
        let s = &self.symbols[idx];
        if let Some(why) = &s.binding.deprecated {
            let (code, text) = deprecated_text(&s.name, why);
            self.warn_at(code, self.site(), text);
        }
    }

    /// Mark the declaration being read with `why`; an unavailable mark stays.
    pub(super) fn note_disuse(&mut self, why: Disuse) {
        let held = &mut self.pending.attrs.deprecated;
        if !held.as_ref().is_some_and(|h| h.unavailable) {
            *held = Some(why);
        }
    }

    /// Note a use at `at` of the type `name`, marked `why`.
    pub(super) fn note_deprecated_type(&mut self, name: &str, why: &Disuse, at: Site) {
        let (code, text) = deprecated_text(name, why);
        self.pending.attrs.deprecated_type = Some(alloc::boxed::Box::new(DeprecatedUse {
            code,
            text,
            file: self.lex.file.clone(),
            at,
        }));
    }

    /// Run `read`, which reads attribute specifiers, and return the
    /// `deprecated` among them apart from the declaration's own.
    pub(super) fn own_deprecated<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, C5Error>,
    ) -> Result<(T, Option<Disuse>), C5Error> {
        let outer = self.pending.attrs.deprecated.take();
        let r = read(self);
        let own = core::mem::replace(&mut self.pending.attrs.deprecated, outer);
        Ok((r?, own))
    }

    /// Record `message`, if any, as the `deprecated` of the tag entry `id`
    /// or, when `member` is not empty, of its member so named.
    pub(super) fn deprecate_tag(&mut self, id: usize, member: &str, message: Option<Disuse>) {
        if let Some(m) = message
            && self.tag_deprecation(id, member).is_none()
        {
            self.deprecated_tags.push((id as u32, member.into(), m));
        }
    }

    fn tag_deprecation(&self, id: usize, member: &str) -> Option<&Disuse> {
        let mut found = self.deprecated_tags.iter();
        found
            .find(|t| t.0 == id as u32 && *t.1 == *member)
            .map(|t| &t.2)
    }

    /// Note a use at `at` of the tag entry `id` if it is deprecated.
    pub(super) fn note_tag_use(&mut self, id: usize, at: Site) {
        if let Some(m) = self.tag_deprecation(id, "") {
            let (name, m) = (self.structs[id].name.clone(), m.clone());
            self.note_deprecated_type(&name, &m, at);
        }
    }

    /// Diagnose a use at `at` of the member `name` of entry `id` if deprecated.
    pub(super) fn warn_deprecated_member(&mut self, id: usize, name: &str, at: Site) {
        if let Some(m) = self.tag_deprecation(id, name) {
            let (code, text) = deprecated_text(name, m);
            self.warn_at(code, at, text);
        }
    }

    /// The declarator's attributes are complete: mark `idx`, if any, with
    /// its `deprecated`, and diagnose the deprecated type its specifiers
    /// named unless it is itself deprecated, as gcc does.
    pub(super) fn settle_deprecated(&mut self, idx: Option<usize>) {
        let attrs = &mut self.pending.attrs;
        let Some(message) = attrs.deprecated.clone() else {
            if let Some(u) = attrs.deprecated_type.take() {
                self.warn_at_file(u.code, &u.file, u.at, u.text);
            }
            return;
        };
        attrs.deprecated_type = None;
        if let Some(idx) = idx {
            self.symbols[idx].binding.deprecated = Some(message);
        }
    }

    /// [`Self::warn_at`] in `file`, a declaration the lexer has since left.
    pub(super) fn warn_at_file(
        &mut self,
        code: Code,
        file: &str,
        at: Site,
        message: alloc::string::String,
    ) {
        if !self.sink.may_emit(code) || self.suppressed_in(code, file) {
            return;
        }
        let (loc, source) = self.locate(file, at);
        self.sink.emit_with_source(code, Some(loc), message, source);
    }

    /// The current token's site.
    pub(super) fn site(&self) -> Site {
        Site {
            line: self.lex.line,
            offset: Some(self.lex.tok_start() as u32),
        }
    }

    /// The site of `line`: the current token's on the lexer's line.
    pub(super) fn line_site(&self, line: usize) -> Site {
        match line == self.lex.line {
            true => self.site(),
            false => Site::line(line),
        }
    }

    /// A warning at a system header's line, which is suppressed.
    fn suppressed_in(&self, code: Code, file: &str) -> bool {
        code.default_level() == crate::badc_codegen::diag::Level::Warning
            && self.system_headers.contains(file)
    }

    /// Report a constraint violation the parser recovers from: an
    /// error by default, lowered by `-Wno-error=<name>` or `-Wno-<name>`
    /// and the diagnostic pragmas. `Err` only at the error level, so
    /// the site continues when the user lowered it.
    pub(super) fn report_at(
        &mut self,
        code: Code,
        at: Site,
        message: alloc::string::String,
    ) -> Result<(), C5Error> {
        let (loc, source) = self.locate(&self.lex.file, at);
        self.sink
            .report_with_source(code, Some(loc), message, source)
    }

    /// The position `at` in `file` reports at -- with the unit offset the
    /// diagnostic pragmas resolve on -- and the source text it echoes.
    fn locate(&self, file: &str, at: Site) -> (Loc, Option<alloc::string::String>) {
        let mut loc = self.loc_of(file, at);
        let source = self.echo_at(&mut loc);
        (loc, source)
    }

    pub(super) fn loc_of(&self, file: &str, at: Site) -> Loc {
        if let Some(offset) = at.offset {
            let (line, column) = self.lex.diagnostic_position(at.line as u32, offset);
            return Loc::in_unit(file, line, offset).with_columns(column, 1);
        }
        // A line-only site has a position for pragma lookup but no token
        // to underline. Do not point at the start of the line.
        match self.lex.line_offset(file, at.line) {
            Some(offset) => Loc::in_unit(file, at.line as u32, offset),
            None => Loc::new(file, at.line as u32),
        }
    }

    /// A macro may change the length of a token. Underline the name
    /// the reader sees in the quoted source, not its replacement list.
    fn echo_at(&self, loc: &mut Loc) -> Option<alloc::string::String> {
        let text = self.echo_of(&loc.file, loc.line as usize)?;
        if let Some(columns) = &mut loc.columns
            && let Some(rest) = text.get((columns.start.saturating_sub(1)) as usize..)
        {
            let word = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '$'));
            columns.width = word.map(char::len_utf8).sum::<usize>().max(1) as u32;
        }
        Some(text)
    }

    /// The line a diagnostic quotes: as written, where the file can be
    /// read, else as the unit holds it after preprocessing.
    fn echo_of(&self, file: &str, line: usize) -> Option<alloc::string::String> {
        let preprocessed = self.lex.line_text_by_number(file, line)?;
        let text = (self.written_line(file, line)).unwrap_or_else(|| preprocessed.into());
        (!text.is_empty()).then_some(text)
    }

    /// Line `line` of `file` before preprocessing: the unit's own text, or
    /// the file's, read when a diagnostic first quotes it.
    fn written_line(&self, file: &str, line: usize) -> Option<alloc::string::String> {
        let unit = (self.unit_text.as_deref())
            .map(alloc::string::String::as_str)
            .filter(|_| file == self.unit_file());
        let mut files = self.written.borrow_mut();
        let written = files.entry(file.into()).or_insert_with(|| {
            let text = match unit {
                Some(_) => None,
                None => Some(read_written(file)?),
            };
            let body = text.as_deref().or(unit)?;
            let starts = core::iter::once(0)
                .chain(body.match_indices('\n').map(|(i, _)| i + 1))
                .collect();
            Some(Written { text, starts })
        });
        let written = written.as_ref()?;
        let body = written.text.as_deref().or(unit)?;
        let start = *written.starts.get(line.checked_sub(1)?)?;
        let end = written.starts.get(line).copied().unwrap_or(body.len());
        let text = body.get(start..end)?.trim_end();
        Some(text.strip_prefix('\u{feff}').unwrap_or(text).into())
    }

    /// The name the unit's own lines carry: its label, or the
    /// preprocessor's placeholder without one.
    fn unit_file(&self) -> &str {
        match self.source_label.is_empty() {
            true => "<source>",
            false => &self.source_label,
        }
    }

    /// Read the source line of each of `e`'s diagnostics that left it to
    /// be read ([`Diagnostic::with_pending_echo`](crate::badc_codegen::diag::Diagnostic::with_pending_echo)).
    pub(super) fn with_echoes(&self, e: C5Error) -> C5Error {
        e.map_diagnostics(|d| {
            if core::mem::take(&mut d.echo_pending) {
                d.source_line = d.loc.as_mut().and_then(|l| self.echo_at(l));
            }
        })
    }

    /// Whether the lexer's current file is the unit's own: the primary
    /// source or a header its directory, `-iquote` or `-I` supplied. Sets
    /// `Binding::decl_in_user_source`, so the unused-binding diagnostics
    /// report declarations there and skip the bundled and system headers.
    pub(super) fn in_user_source(&self) -> bool {
        !self.system_headers.contains(&self.lex.file)
    }

    /// Record that the parser just emitted a store to local
    /// symbol `idx`. The push appends `at` to the symbol's
    /// `pending_stores` list and registers the symbol index in
    /// the function-level `pending_store_symbols` set when it
    /// wasn't already present. If the symbol already had pending
    /// stores, the prior values were overwritten without an
    /// intervening read and each line is emitted as a dead-store
    /// diagnostic before the new entry is pushed.
    /// The value of `e` is discarded -- an expression statement, a `for`
    /// clause, a comma's operand: the assignment it ends in reads no left
    /// operand after all.
    pub(super) fn discard_value(&mut self, e: Option<ExprId>) {
        let mut e = e;
        while let Some(id) = e {
            if let Some((assign, idx, prior)) = self.pending.value_assignment
                && assign == id
            {
                self.symbols[idx].binding.was_read = prior;
                self.pending.value_assignment = None;
                return;
            }
            e = match self.ast.expr(id) {
                Expr::Comma { rhs, .. } => Some(*rhs),
                _ => None,
            };
        }
    }

    pub(super) fn record_local_store(&mut self, idx: usize, at: Site) {
        if !self.warn_dead_store
            || !self.symbols[idx].binding.decl_in_user_source
            || self.symbols[idx].binding.address_escaped
            || self.symbols[idx].name.is_empty()
        {
            return;
        }
        let was_empty = self.symbols[idx].binding.pending_stores.is_empty();
        let prior = core::mem::take(&mut self.symbols[idx].binding.pending_stores);
        let name = self.symbols[idx].name.clone();
        for prior_line in prior {
            self.warn_at(
                Code::DEAD_STORE,
                prior_line,
                alloc::format!("dead store: value assigned to `{name}` is never read"),
            );
        }
        self.symbols[idx].binding.pending_stores.push(at);
        if was_empty && !self.pending_store_symbols.contains(&idx) {
            self.pending_store_symbols.push(idx);
        }
    }

    /// Record that a load of local symbol `idx` tagged the
    /// trailing scalar load. Drops the symbol's pending-store
    /// list -- the value the most recent store wrote was just
    /// consumed.
    pub(super) fn record_local_read(&mut self, idx: usize) {
        if !self.warn_dead_store {
            return;
        }
        if !self.symbols[idx].binding.pending_stores.is_empty() {
            self.symbols[idx].binding.pending_stores.clear();
        }
    }

    /// Conservatively drop every symbol's pending-store list at
    /// a non-terminal control-flow boundary (branch, call).
    /// Without flow analysis, a store followed by a branch may
    /// be live or dead depending on which successor runs;
    /// dropping the entries silently avoids false positives.
    pub(super) fn flush_pending_stores(&mut self) {
        if !self.warn_dead_store {
            return;
        }
        for idx in core::mem::take(&mut self.pending_store_symbols) {
            self.symbols[idx].binding.pending_stores.clear();
        }
    }

    /// Emit one dead-store diagnostic per pending entry, then
    /// clear. Called at function-terminating points (return,
    /// tail-call) where no successor exists -- every
    /// pending store is unambiguously dead because nothing
    /// further runs to read the value.
    pub(super) fn emit_dead_stores_and_flush(&mut self) {
        if !self.warn_dead_store {
            return;
        }
        for idx in core::mem::take(&mut self.pending_store_symbols) {
            self.report_dead_stores(idx);
        }
    }

    /// Report the pending stores of the bindings a closing scope ends, whose objects die.
    pub(super) fn emit_scope_dead_stores(&mut self, scope: &[super::stmt::BlockShadow]) {
        if !self.warn_dead_store {
            return;
        }
        for b in scope {
            self.report_dead_stores(b.idx);
        }
    }

    fn report_dead_stores(&mut self, idx: usize) {
        let sym = &self.symbols[idx];
        if sym.binding.address_escaped || sym.name.is_empty() {
            self.symbols[idx].binding.pending_stores.clear();
            return;
        }
        let name = sym.name.clone();
        for at in core::mem::take(&mut self.symbols[idx].binding.pending_stores) {
            self.warn_at(
                Code::DEAD_STORE,
                at,
                alloc::format!("dead store: value assigned to `{name}` is never read"),
            );
        }
    }

    /// `count` elements of `each` elements or bytes apiece, at most
    /// [`MAX_OBJECT_BYTES`](crate::badc_codegen::types::MAX_OBJECT_BYTES): a larger
    /// product names no object the target can hold.
    pub(super) fn element_count(&self, count: i64, each: i64) -> Result<i64, C5Error> {
        (count.checked_mul(each))
            .filter(|&n| n <= crate::badc_codegen::types::MAX_OBJECT_BYTES)
            .ok_or_else(|| self.compile_err(Code::LIMIT, "size of the array is too large"))
    }

    /// [`Self::element_count`] where a type is built with no error to
    /// return: past the bound the product is 0 and the next token reports it.
    pub(super) fn bounded_size(&self, count: i64, each: i64) -> i64 {
        (count.checked_mul(each))
            .filter(|&n| n <= crate::badc_codegen::types::MAX_OBJECT_BYTES)
            .unwrap_or_else(|| {
                self.size_past.set(true);
                0
            })
    }

    /// `ty` with one more pointer level. A type past [`MAX_PTR_LEVELS`](crate::badc_codegen::types::MAX_PTR_LEVELS)
    /// is refused at the next token.
    pub(super) fn ptr_level(&self, ty: i64) -> i64 {
        if crate::badc_codegen::types::ptr_depth_of(ty)
            >= crate::badc_codegen::types::MAX_PTR_LEVELS
        {
            self.ptr_levels_past.set(true);
        }
        crate::badc_codegen::types::add_ptr_level(ty)
    }

    /// `ty` with `n` more pointer levels.
    pub(super) fn ptr_levels(&self, ty: i64, n: i64) -> i64 {
        (0..n).fold(ty, |ty, _| self.ptr_level(ty))
    }

    /// Bound one level of parser recursion. Every recursive cycle in
    /// the grammar (expressions, constant expressions, declarators,
    /// initializer lists, statements) passes through an entry wrapped
    /// in this helper, so one counter bounds them all and
    /// pathological nesting gets a diagnostic instead of exhausting
    /// the native stack. C99 5.2.4.1 requires 63 nesting levels for
    /// expressions / declarators and 127 for blocks; 512 stays well
    /// above any real source while
    /// capping the worst-case native stack the driver must reserve.
    pub(super) fn with_nesting<T>(
        &mut self,
        construct: &'static str,
        f: impl FnOnce(&mut Self) -> Result<T, C5Error>,
    ) -> Result<T, C5Error> {
        const MAX_NEST_DEPTH: usize = 512;
        if self.nest_depth >= MAX_NEST_DEPTH {
            return Err(
                self.compile_err(Code::LIMIT, alloc::format!("{construct} nesting too deep"))
            );
        }
        self.nest_depth += 1;
        self.ast.nest_marks.push(self.ast.exprs.len() as u32);
        let r = f(self);
        self.ast.nest_marks.pop();
        self.nest_depth -= 1;
        r
    }

    /// A hard error at the lexer's current line, rendered as
    /// `<file>:<line>: error: <message> [B<code>]` with the source line
    /// echoed beneath it. `code` names the row the failure falls in.
    pub(super) fn compile_err(&self, code: Code, message: impl AsRef<str>) -> C5Error {
        self.compile_err_line(code, self.lex.line, message.as_ref())
    }

    /// The `-- try #include` suffix for a name a bundled header served on
    /// the target declares; empty for any other name.
    pub(super) fn include_hint(&self, name: &str) -> alloc::string::String {
        match super::super::headers::header_declaring(name, self.target) {
            Some(h) => alloc::format!(" -- try `#include <{h}>`"),
            None => alloc::string::String::new(),
        }
    }

    fn compile_err_line(&self, code: Code, line: usize, message: &str) -> C5Error {
        Self::error_at_loc(
            code,
            self.loc_of(&self.lex.file, self.line_site(line)),
            message,
        )
    }

    pub(super) fn error_at_loc(code: Code, loc: Loc, message: &str) -> C5Error {
        let diagnostic = crate::badc_codegen::diag::Diagnostic::new(
            code,
            crate::badc_codegen::diag::Level::Error,
            Some(loc),
            message,
        )
        .with_pending_echo();
        C5Error::of(diagnostic)
    }

    /// [`Self::compile_err`] pinned to `line` rather than the lexer's
    /// current one: where the diagnostic refers back to where a
    /// structure, function or argument started.
    pub(super) fn compile_err_at(
        &self,
        code: Code,
        line: usize,
        message: impl AsRef<str>,
    ) -> C5Error {
        self.compile_err_line(code, line, message.as_ref())
    }

    /// C99 6.3.2.2p1: a `void` expression has no value to read.
    pub(super) fn reject_void_value(&self, ty: i64) -> Result<(), C5Error> {
        if is_void_ty(ty) {
            return Err(self.compile_err(Code::VOID_VALUE, "`void` expression used as a value"));
        }
        Ok(())
    }

    /// C99 6.3.2.1p2: an lvalue of incomplete type has no value to read.
    pub(super) fn reject_incomplete_value(&self, ty: i64) -> Result<(), C5Error> {
        // An SVE assignment, call or intrinsic is evaluated for its effect.
        let assignment = self.ast_acc.is_some_and(|id| {
            matches!(
                self.ast.exprs[id as usize],
                super::super::ast::Expr::Assign { .. }
                    | super::super::ast::Expr::Call { .. }
                    | super::super::ast::Expr::Simd { .. }
            )
        });
        if self.sve_type_of(ty).is_some() && assignment {
            return Ok(());
        }
        if self.sve_type_of(ty).is_some() {
            // TODO: SVE values of the other operators.
            let t = self.quals.format_type(ty, &self.structs);
            return Err(self.compile_err(
                Code::INVALID_OPERANDS,
                alloc::format!("a value of SVE type `{t}`, which badc does not compile yet"),
            ));
        }
        self.require_complete_value(ty, Code::INVALID_OPERANDS, |t| {
            alloc::format!("incomplete type `{t}` where a complete type is required")
        })
    }

    /// The category of an operand of type `ty`: a multi-dimensional array
    /// decays to a pointer and `__int128` is an integer type.
    pub(super) fn operand(&self, ty: i64) -> Operand {
        if is_struct_value_ty(ty) {
            if self.is_int128_ty(ty) {
                return Operand::Integer;
            }
            let def = self
                .structs
                .get(crate::badc_codegen::types::struct_id_of(ty));
            return if def.is_some_and(|s| s.is_array) {
                Operand::Pointer
            } else {
                Operand::Other
            };
        }
        if is_void_ty(ty) {
            Operand::Other
        } else if is_pointer_ty(ty) {
            Operand::Pointer
        } else if is_floating_scalar(ty) {
            Operand::Floating
        } else {
            Operand::Integer
        }
    }

    /// Reject `what`, of type `ty`, outside `category`.
    pub(super) fn require_category(
        &self,
        ty: i64,
        category: Category,
        code: Code,
        what: &str,
    ) -> Result<(), C5Error> {
        if category.admits(self.operand(ty)) {
            return Ok(());
        }
        let got = self.quals.format_type(ty, &self.structs);
        let want = match category {
            Category::Scalar => "a scalar",
            Category::Arithmetic => "an arithmetic",
            Category::Integer => "an integer",
        };
        Err(self.compile_err(
            code,
            alloc::format!("{what} has type `{got}`, not {want} type"),
        ))
    }

    /// C99 6.5.16p2, 6.5.2.4p1, 6.5.3.1p1: the left operand of an
    /// assignment operator, and the operand of `++` or `--`, is a
    /// modifiable lvalue, which an object of const-qualified type is not,
    /// nor a structure or union with a const member at any depth
    /// (6.3.2.1p1). `what` names the operation.
    pub(super) fn require_modifiable(&self, ty: i64, what: &str) -> Result<(), C5Error> {
        let t = self.quals.format_type(ty, &self.structs);
        let text = if self.quals.is_const_object_ty(ty) {
            alloc::format!("{what} of a read-only object of type `{t}`")
        } else if let Some(member) = self.const_member_of(ty) {
            alloc::format!("{what} of a `{t}` object, whose member `{member}` is read-only")
        } else {
            return Ok(());
        };
        Err(self.compile_err(Code::MODIFIABLE_LVALUE, text))
    }

    /// The name of a const-qualified member of the structure or union `ty`,
    /// at any depth of its members' aggregates.
    fn const_member_of(&self, ty: i64) -> Option<alloc::string::String> {
        if !is_struct_value_ty(ty) {
            return None;
        }
        let def = self
            .structs
            .get(crate::badc_codegen::types::struct_id_of(ty))?;
        if def.is_array || def.is_vector || def.is_int128() {
            return None;
        }
        def.fields.iter().find_map(|f| {
            if self.quals.is_const_object_ty(f.ty) {
                Some(f.name.clone())
            } else {
                let inner = self.const_member_of(f.ty)?;
                Some(if f.name.is_empty() {
                    inner
                } else {
                    alloc::format!("{}.{inner}", f.name)
                })
            }
        })
    }

    /// Reject binary `op`, or `op=` when `compound`, on these operand types.
    pub(super) fn require_operands(
        &self,
        op: &str,
        compound: bool,
        lhs_ty: i64,
        rhs_ty: i64,
    ) -> Result<(), C5Error> {
        if binary_operands_fit(op, compound, self.operand(lhs_ty), self.operand(rhs_ty)) {
            return Ok(());
        }
        let l = self.quals.format_type(lhs_ty, &self.structs);
        let r = self.quals.format_type(rhs_ty, &self.structs);
        let name = if compound {
            alloc::format!("`{op}=`")
        } else {
            alloc::format!("binary `{op}`")
        };
        Err(self.compile_err(
            Code::INVALID_OPERANDS,
            alloc::format!("invalid operands to {name} (`{l}` and `{r}`)"),
        ))
    }

    pub(super) fn type_warning(
        &self,
        declared: i64,
        actual: i64,
        actual_is_zero_literal: bool,
        lax: super::LaxVectors,
    ) -> Option<TypeMismatch> {
        self.type_warning_with_flags(declared, actual, actual_is_zero_literal, false, lax)
    }

    /// Like [`Self::type_warning`] but with an extra `actual_is_untyped_call`
    /// flag. When set, the actual rvalue came from an indirect
    /// call whose return type the dialect can't track -- silence
    /// pointer-vs-int mismatches in either direction since the
    /// register value is preserved bit-for-bit at the assignment
    /// store regardless of the tag.
    pub(super) fn type_warning_with_flags(
        &self,
        declared: i64,
        actual: i64,
        actual_is_zero_literal: bool,
        actual_is_untyped_call: bool,
        lax: super::LaxVectors,
    ) -> Option<TypeMismatch> {
        let zero = actual_is_zero_literal;
        self.type_mismatch(declared, actual, zero, actual_is_untyped_call, lax)
            .or_else(|| self.discarded_qualifiers(declared, actual))
    }

    /// C99 6.5.16.1p1: the type a converted pointer points to keeps the
    /// qualifiers of the type the original points to.
    pub(super) fn discarded_qualifiers(&self, declared: i64, actual: i64) -> Option<TypeMismatch> {
        let structs = &self.structs;
        let reason = match self
            .quals
            .discarded_pointee_quals(declared, actual, structs)
        {
            (true, true, true) => {
                "discards `const volatile restrict` qualifiers from pointer target type"
            }
            (true, true, false) => "discards `const volatile` qualifiers from pointer target type",
            (true, false, true) => "discards `const restrict` qualifiers from pointer target type",
            (false, true, true) => {
                "discards `volatile restrict` qualifiers from pointer target type"
            }
            (true, false, false) => "discards `const` qualifier from pointer target type",
            (false, true, false) => "discards `volatile` qualifier from pointer target type",
            (false, false, true) => "discards `restrict` qualifier from pointer target type",
            (false, false, false) => return None,
        };
        TypeMismatch::warn(Code::DISCARDED_QUALIFIERS, reason)
    }

    /// The mismatch [`Self::type_warning_with_flags`] reports other than a
    /// discarded qualifier of the pointed-to type.
    fn type_mismatch(
        &self,
        declared: i64,
        actual: i64,
        actual_is_zero_literal: bool,
        actual_is_untyped_call: bool,
        lax: super::LaxVectors,
    ) -> Option<TypeMismatch> {
        let structs = &self.structs;
        if is_pointer_ty(declared) && is_pointer_ty(actual) {
            return self.pointer_mismatch(declared, actual);
        }
        // C99 6.5.16.1p1: the target may add qualifiers, and a
        // qualifier on either object is not part of the comparison.
        let declared = self.quals.unqualified_object_ty(declared);
        let actual = self.quals.unqualified_object_ty(actual);
        if declared == actual {
            return None;
        }
        let decl_is_struct = is_struct_ty(declared);
        let act_is_struct = is_struct_ty(actual);
        let decl_is_ptr = is_pointer_ty(declared);
        let act_is_ptr = is_pointer_ty(actual);
        // An indirect call's defaulted return type leaves the full
        // register value intact, so pointer-vs-integer is quiet in
        // either direction.
        if actual_is_untyped_call && decl_is_ptr != act_is_ptr {
            return None;
        }

        // C99 6.5.16.1p1 admits a pointer as the right operand when the
        // left has type `_Bool`; 6.3.1.2 converts it to 0 or 1.
        if is_bool_ty(declared) && bool_ptr_depth(declared) == 0 && act_is_ptr {
            return None;
        }

        // The 128-bit integer against an integer or pointer is a
        // value conversion (C99 6.3.1.3), not a struct mismatch.
        let is_int128 = |ty: i64| {
            is_struct_value_ty(ty)
                && structs
                    .get(crate::badc_codegen::types::struct_id_of(ty))
                    .is_some_and(|s| s.is_int128())
        };
        // Both sides 128-bit: the tags differ only in signedness, which is
        // an integer conversion, so this is not a mismatch at all.
        if is_int128(declared) && is_int128(actual) {
            return None;
        }
        let decl_is_object = is_struct_value_ty(declared);
        let act_is_object = is_struct_value_ty(actual);
        if is_int128(declared) != is_int128(actual) && !(decl_is_object && act_is_object) {
            return None;
        }

        // A pointer against a scalar is the same defect whatever the
        // pointee, so it is decided ahead of the aggregate rules; an
        // aggregate object on the non-pointer side still reaches them.
        if decl_is_ptr != act_is_ptr && !decl_is_object && !act_is_object {
            // C99 6.5.4p4: no conversion relates a pointer and a floating type.
            let floating = crate::badc_codegen::types::is_floating_scalar;
            if floating(declared) || floating(actual) {
                return Some(TypeMismatch {
                    code: Code::INCOMPATIBLE_TYPES,
                    reason: "incompatible types",
                    no_conversion: true,
                });
            }
            return match (decl_is_ptr, actual_is_zero_literal) {
                // A null pointer constant (C99 6.3.2.3p3).
                (true, true) => None,
                (true, false) => {
                    TypeMismatch::warn(Code::INT_CONVERSION, "integer assigned to pointer")
                }
                (false, _) => {
                    TypeMismatch::warn(Code::INT_CONVERSION, "pointer assigned to integer")
                }
            };
        }

        // Struct types must match exactly (when one side is a struct).
        if decl_is_struct || act_is_struct {
            // The signedness marker is not part of an aggregate's identity:
            // two tags naming the same aggregate at the same pointer depth
            // differ only by the C99 6.3.1.3 integer conversion, which the
            // scalar path does not report for a pointee either. Only that
            // marker is dropped -- a named address space on the pointee is
            // a real difference. The 128-bit integer is the aggregate this
            // reaches.
            if signed_ty(declared) == signed_ty(actual) {
                return None;
            }
            // C99 6.5.16.1p1 offers no conversion involving a structure or
            // union *object*: that is a constraint violation. Two
            // aggregate spellings are excluded because the mismatch would
            // not be the source's fault: a value-form array reflects a
            // missed 6.3.2.1p3 decay, and a union target keeps warning
            // severity (the call-argument path resolves `transparent_union`
            // acceptance before this reason is reported).
            let def_of = |ty: i64| structs.get(crate::badc_codegen::types::struct_id_of(ty));
            let is_array_agg = |ty: i64| def_of(ty).is_some_and(|s| s.is_array);
            let object_mismatch = (decl_is_object || act_is_object)
                && !is_array_agg(declared)
                && !is_array_agg(actual)
                && !def_of(declared).is_some_and(|s| s.is_union);
            let is_vector = |ty: i64| def_of(ty).is_some_and(|s| s.is_vector);
            if Self::lax_vector_pair(structs, declared, actual, lax) {
                return None;
            }
            let reason = if is_vector(declared) || is_vector(actual) {
                "incompatible types"
            } else {
                "incompatible struct types"
            };
            return Some(TypeMismatch {
                code: Code::INCOMPATIBLE_STRUCT_TYPES,
                reason,
                no_conversion: object_mismatch,
            });
        }

        // Two arithmetic scalars: the conversion is silent.
        None
    }

    /// Two vector types of one size that `lax` lets convert implicitly.
    pub(super) fn lax_vector_pair(
        structs: &[crate::badc_codegen::types::StructDef],
        declared: i64,
        actual: i64,
        lax: super::LaxVectors,
    ) -> bool {
        let vector = |ty: i64| {
            let def = structs
                .get(crate::badc_codegen::types::struct_id_of(ty))
                .filter(|s| s.is_vector)?;
            let integer = !crate::badc_codegen::types::is_floating_scalar(def.fields.first()?.ty);
            Some((def.size, integer))
        };
        match (vector(declared), vector(actual), lax) {
            (_, _, super::LaxVectors::None) => false,
            (Some((a, x)), Some((b, y)), super::LaxVectors::Integer) => a == b && x && y,
            (Some((a, _)), Some((b, _)), super::LaxVectors::All) => a == b,
            _ => false,
        }
    }

    /// C99 6.5.16.1p1 between two pointers: the types they point to are
    /// compatible, or one side points to `void`. Pointers to integer types
    /// that differ only in signedness convert with a `pointer-sign`
    /// warning; any other pair is an incompatible conversion, an error by
    /// default. The pointed-to types' own qualifiers are
    /// [`Self::discarded_qualifiers`]' to check.
    fn pointer_mismatch(&self, declared: i64, actual: i64) -> Option<TypeMismatch> {
        let structs = &self.structs;
        use crate::badc_codegen::types::is_void_ptr_ty;
        if is_void_ptr_ty(declared) || is_void_ptr_ty(actual) {
            return None;
        }
        let (d, a) = (
            self.quals.pointer_conversion_key(declared),
            self.quals.pointer_conversion_key(actual),
        );
        if self.pointees_compatible(d, a) {
            return None;
        }
        // The key drops the qualifiers of the pointer and of what it points
        // to; ones further down are part of the pointed-to type's identity
        // (C99 6.7.3p9), and a difference there alone warns.
        let nested = |t| self.quals.without_level_qual_bits(t);
        if self.pointees_compatible(nested(d), nested(a)) {
            return TypeMismatch::warn(
                Code::NESTED_QUALIFIERS,
                "pointer targets differ in nested qualifiers",
            );
        }
        if sign_only_difference(structs, d, a) {
            return TypeMismatch::warn(Code::POINTER_SIGN, "pointer targets differ in signedness");
        }
        TypeMismatch::warn(
            Code::INCOMPATIBLE_POINTER_TYPES,
            "incompatible pointer types",
        )
    }

    /// Report the conversion mismatch `m` of the value just parsed: a row
    /// whose default is `Error` through [`Self::report_at`], stopping here
    /// unless the user lowered it, any other as a warning.
    pub(super) fn report_mismatch(
        &mut self,
        m: &TypeMismatch,
        at: Site,
        text: alloc::string::String,
    ) -> Result<(), C5Error> {
        let at = self.value_site(at);
        if m.code.default_level() == crate::badc_codegen::diag::Level::Error {
            return self.report_at(m.code, at, text);
        }
        self.warn_at(m.code, at, text);
        Ok(())
    }

    /// Where the conversion of the value just parsed reports when its
    /// target is at `at`: the value's own position when it begins on that
    /// line, so a `_Pragma` around it in a macro argument governs the report.
    pub(super) fn value_site(&self, at: Site) -> Site {
        match self.value_start.line == at.line {
            true => self.value_start,
            false => at,
        }
    }

    /// C99 6.7.8p11: an initializer converts to its object's type as if by
    /// simple assignment, so it reports what the assignment reports: an
    /// error where no conversion exists, a warning where the assignment
    /// warns. `zero` marks a null pointer constant, `untyped` a value an
    /// indirect call returned (see [`Self::type_warning_with_flags`]).
    pub(super) fn check_initializer_conversion(
        &mut self,
        declared: (i64, &Option<(crate::badc_codegen::symbol::FnType, i64)>),
        actual: (i64, &Option<(crate::badc_codegen::symbol::FnType, i64)>),
        (zero, untyped): (bool, bool),
        at: Site,
    ) -> Result<(), C5Error> {
        let lax = self.lax_vectors;
        let Some(m) = self.type_warning_with_flags(declared.0, actual.0, zero, untyped, lax) else {
            return Ok(());
        };
        let want = self.typed_text(declared.0, declared.1);
        let got = self.typed_text(actual.0, actual.1);
        let text = alloc::format!("{} in initializer (declared={want}, init={got})", m.reason);
        if m.no_conversion {
            return Err(self.compile_err_at(Code::INVALID_INITIALIZER, at.line, text));
        }
        self.report_mismatch(&m, at, text)
    }

    /// [`Self::check_initializer_conversion`] for the expression just parsed,
    /// into an object of type `declared`, or a bit-field of `bits` bits.
    pub(super) fn check_initializer_expr(
        &mut self,
        declared: i64,
        bits: u32,
        at: Site,
    ) -> Result<(), C5Error> {
        let flags = (
            self.value_is_null_pointer_constant(),
            self.last_emit_was_indirect_call(),
        );
        let actual_fn = self.value_fn_type(self.ast_acc);
        self.check_initializer_conversion((declared, &None), (self.ty, &actual_fn), flags, at)?;
        self.check_init_conversion_of(self.ast_acc, declared, bits, at);
        Ok(())
    }

    /// [`Self::check_initializer_expr`] into an object whose declaration
    /// records the function type it leads to, `declared.1`, which the
    /// value's is compared with first.
    pub(super) fn check_initializer_expr_to(
        &mut self,
        declared: (i64, &Option<(crate::badc_codegen::symbol::FnType, i64)>),
        bits: u32,
        at: Site,
    ) -> Result<(), C5Error> {
        let actual_fn = self.value_fn_type(self.ast_acc);
        let actual = (self.ty, &actual_fn);
        let what = ("initializer", "declared", "init");
        if self.check_function_conversion(declared, actual, true, at, what)? {
            return Ok(());
        }
        let flags = (
            self.value_is_null_pointer_constant(),
            self.last_emit_was_indirect_call(),
        );
        self.check_initializer_conversion(declared, actual, flags, at)?;
        self.check_init_conversion_of(self.ast_acc, declared.0, bits, at);
        Ok(())
    }

    /// The value and type of `e` when the AST spells an integer constant
    /// expression: literals, `sizeof`, casts, and the arithmetic, bitwise
    /// and shift operators over them, each computed in the type its node
    /// carries (C99 6.6, 6.3.1.3). `None` for anything else, a division by
    /// zero and a shift by more than the width.
    pub(super) fn ast_const_value(&self, e: ExprId) -> Option<(i128, i64)> {
        // TODO: constants of the 128-bit integer types, whose arithmetic the
        // AST carries as aggregate operations.
        let norm = |v: i128, ty: i64| {
            let integer = crate::badc_codegen::types::is_integer_scalar_ty(ty) && !is_void_ty(ty);
            let bytes = self.size_of_type(ty);
            integer.then(|| {
                crate::badc_codegen::types::narrow_const_int(
                    bytes,
                    crate::badc_codegen::types::is_unsigned_ty(ty),
                    is_bool_ty(ty),
                    v,
                )
            })
        };
        match self.ast.expr(e) {
            Expr::IntLit { .. } if self.folded_builtin_lits.contains(&e) => None,
            Expr::IntLit { val, ty } => Some((norm(*val as i128, *ty)?, *ty)),
            Expr::Cast { child, to_ty } => {
                let (v, _) = self.ast_const_value(*child)?;
                Some((norm(v, *to_ty)?, *to_ty))
            }
            Expr::Unary { op, child, ty } => {
                let v = norm(self.ast_const_value(*child)?.0, *ty)?;
                let r = match op {
                    UnOp::Neg => v.checked_neg()?,
                    UnOp::BitNot => !v,
                    UnOp::Renormalize { .. } => v,
                    _ => return None,
                };
                Some((norm(r, *ty)?, *ty))
            }
            Expr::Binary { op, lhs, rhs, ty } => {
                let l = norm(self.ast_const_value(*lhs)?.0, *ty)?;
                let (r, _) = self.ast_const_value(*rhs)?;
                let width = (self.size_of_type(*ty) * 8) as i128;
                let shift_ok = (0..width).contains(&r);
                let v = match op {
                    BinOp::Shl if shift_ok => l << r,
                    BinOp::Shr | BinOp::Shru if shift_ok => l >> r,
                    _ => {
                        let r = norm(r, *ty)?;
                        match op {
                            BinOp::Add => l + r,
                            BinOp::Sub => l - r,
                            BinOp::Mul => l.checked_mul(r)?,
                            BinOp::Div | BinOp::Divu if r != 0 => l / r,
                            BinOp::Mod | BinOp::Modu if r != 0 => l % r,
                            BinOp::And => l & r,
                            BinOp::Or => l | r,
                            BinOp::Xor => l ^ r,
                            _ => return None,
                        }
                    }
                };
                Some((norm(v, *ty)?, *ty))
            }
            _ => None,
        }
    }

    /// Run `f` over an operand that is not evaluated and whose code the
    /// caller drops (C99 6.5.3.4p2): the frame slots it reserved go with
    /// it, unless it has variable-length array type and is evaluated.
    pub(super) fn unevaluated<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, C5Error>,
    ) -> Result<T, C5Error> {
        let frame = self.frame_mark();
        let r = self.unevaluated_in_tree(f);
        if self.pending.last_array_decay_vla.is_none() {
            self.frame_rewind(frame);
        }
        r
    }

    /// Parse an operand no code evaluates with `parse`, and drop the code
    /// it emitted and the nodes it left on the value stack. `read` sees its
    /// node and type first; then the accumulator and the type are as before.
    pub(super) fn discard_operand<T>(
        &mut self,
        parse: impl FnOnce(&mut Self) -> Result<(), C5Error>,
        read: impl FnOnce(&mut Self) -> T,
    ) -> Result<T, C5Error> {
        let (pc, acc, depth, ty) = (
            self.next_ent_pc,
            self.ast_acc,
            self.ast_vstack.len(),
            self.ty,
        );
        let parsed = self.unevaluated(parse);
        let out = parsed.map(|()| read(self));
        self.next_ent_pc = pc;
        self.clear_recent_emits();
        self.ast_acc = acc;
        self.ast_vstack.truncate(depth);
        self.ty = ty;
        out
    }

    /// Run `f` over an arm a constant does not select (C99 6.5.13p4,
    /// 6.5.14p4, 6.5.15p4). Its node stays in the tree and the lowering
    /// decides whether to emit it, so its frame slots stay.
    fn unevaluated_in_tree<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, C5Error>,
    ) -> Result<T, C5Error> {
        self.unevaluated += 1;
        let r = f(self);
        self.unevaluated -= 1;
        r
    }

    /// A reference to `idx` that no evaluation follows (C99 6.5.3.4p2, 6.6p3):
    /// used and read.
    pub(super) fn mark_unevaluated_use(&mut self, idx: usize) {
        let binding = &mut self.symbols[idx].binding;
        binding.was_referenced = true;
        binding.was_read = true;
    }

    /// Run `f` over an operand that is evaluated only when `taken`.
    pub(super) fn evaluated_if<T>(
        &mut self,
        taken: bool,
        f: impl FnOnce(&mut Self) -> Result<T, C5Error>,
    ) -> Result<T, C5Error> {
        if taken {
            f(self)
        } else {
            self.unevaluated_in_tree(f)
        }
    }

    /// The constant- and enum-conversion checks of `e` converted to `to`, a
    /// `bits`-bit bit-field when not 0. An explicit cast is part of the
    /// value: one to the target type leaves a value that fits it.
    pub(super) fn check_value_conversion_of(
        &mut self,
        e: Option<ExprId>,
        to: i64,
        bits: u32,
        at: Site,
    ) {
        self.check_conversion_of(e, to, bits, at, false);
    }

    /// [`Self::check_value_conversion_of`] for an initializer.
    fn check_init_conversion_of(&mut self, e: Option<ExprId>, to: i64, bits: u32, at: Site) {
        self.check_conversion_of(e, to, bits, at, true);
    }

    fn check_conversion_of(&mut self, e: Option<ExprId>, to: i64, bits: u32, at: Site, init: bool) {
        let Some(e) = e else {
            return;
        };
        if let Some((value, from)) = self.ast_const_value(e) {
            self.check_constant_conversion(value, from, to, bits, at);
        }
        let as_is = init
            && self
                .init_value_ty(e)
                .is_some_and(|t| self.initializes_as_is(t, to));
        if !as_is {
            self.check_enum_conversion(self.expr_enum(e), to, bits, at);
        }
        if let Some(from) = crate::c5::ast::expr_ty(self.ast.expr(e))
            && self.unevaluated == 0
        {
            let at = match at.offset {
                Some(offset) => self.lex.position_at(offset as usize),
                None => (at.line as u32, 0),
            };
            self.sanitize_conversion(e, from, to, at);
        }
    }

    /// Warns when the integer constant `value` of type `from` changes value
    /// in its implicit conversion to the integer type `to`, a bit-field of
    /// `bits` bits when that is not zero. A value that fits the width at
    /// the other signedness keeps its bits and is no change
    /// (`unsigned u = -1;`, `char c = 255;`); `_Bool` takes any value.
    pub(super) fn check_constant_conversion(
        &mut self,
        value: i128,
        from: i64,
        to: i64,
        bits: u32,
        at: Site,
    ) {
        if self.unevaluated > 0
            || !crate::badc_codegen::types::is_integer_scalar_ty(to)
            || is_void_ty(to)
            || is_bool_ty(to)
        {
            return;
        }
        let width = if bits > 0 {
            bits
        } else {
            (self.size_of_type(to) * 8) as u32
        };
        if width >= 128 || (-(1i128 << (width - 1))..1i128 << width).contains(&value) {
            return;
        }
        let low = value & ((1i128 << width) - 1);
        let now = if !crate::badc_codegen::types::is_unsigned_ty(to) && low >> (width - 1) != 0 {
            low - (1i128 << width)
        } else {
            low
        };
        let from_s = self.quals.format_type(from, &self.structs);
        let to_s = self
            .quals
            .format_type(self.quals.unqualified_object_ty(to), &self.structs);
        let target = if bits > 0 {
            alloc::format!("a {bits}-bit `{to_s}` bit-field")
        } else {
            alloc::format!("`{to_s}`")
        };
        self.warn_at(
            Code::CONSTANT_CONVERSION,
            self.value_site(at),
            alloc::format!(
                "implicit conversion from `{from_s}` to {target} changes value from {value} to {now}"
            ),
        );
    }

    /// GNU `transparent_union`: a parameter whose type is a union
    /// honoring the attribute accepts an argument compatible with any
    /// member (a null pointer constant included, for pointer members).
    /// Returns the first matching member's type -- the argument converts
    /// to it, and the honor rule makes its storage the union's -- or
    /// `None` when the parameter is no transparent union, the argument
    /// is the union itself, or nothing matches.
    pub(super) fn transparent_union_member(
        &self,
        declared: i64,
        actual: i64,
        actual_is_zero_literal: bool,
    ) -> Option<i64> {
        let structs = &self.structs;
        let declared = self.quals.unqualified_object_ty(declared);
        if !is_struct_value_ty(declared) || declared == self.quals.unqualified_object_ty(actual) {
            return None;
        }
        let def = structs.get(crate::badc_codegen::types::struct_id_of(declared))?;
        if !def.is_union || !def.is_transparent_union {
            return None;
        }
        def.fields
            .iter()
            .find(|f| {
                f.array_size == 0
                    && f.bit_width == 0
                    && self
                        .type_mismatch(
                            f.ty,
                            actual,
                            actual_is_zero_literal,
                            false,
                            super::LaxVectors::None,
                        )
                        .is_none()
            })
            .map(|f| f.ty)
    }

    /// Reconcile mixed int/float operands for an arithmetic /
    /// comparison op so the matching FP op can run. Two shapes
    /// need a lift:
    ///   * LHS float, RHS int: RHS is in `a`; apply the int-to-
    ///     float cast in place to lift it to f64.
    ///   * LHS int, RHS float: LHS is on the c5 stack and `a`
    ///     holds the float RHS. Spill RHS to a temp through the
    ///     store-local emit, recover LHS into `a` via `Imm 0;
    ///     Or` (Or pops the stack into `a`), lift LHS through
    ///     int-to-float, push, then reload RHS into `a`. Net
    ///     effect mirrors the float-float pattern.
    ///
    /// Returns `Ok(())` for both-float and both-int cases (no
    /// emit). The caller's `is_floating_scalar(t) ||
    /// is_floating_scalar(self.ty)` gate decides whether to use
    /// the FP op afterwards; on return `self.ty` is the lifted
    /// RHS's type when a lift happened.
    pub(super) fn require_both_float(&mut self, lhs: i64, _op: &str) -> Result<(), C5Error> {
        let lhs_is_fp = is_floating_scalar(lhs);
        let rhs_is_fp = is_floating_scalar(self.ty);
        if lhs_is_fp == rhs_is_fp {
            return Ok(());
        }
        if lhs_is_fp && !rhs_is_fp {
            self.ast_fpcast();
            self.ty = lhs;
            // Dual-emit: wrap `ast_acc` in an `Expr::Cast { to_ty
            // = lhs }` so the walker sees the implicit lift and
            // emits the matching `Inst::FpCast(IntToFp)` before
            // the wrapping FP binop runs.
            self.ast_apply_assign_conv(lhs);
            return Ok(());
        }
        // !lhs_is_fp && rhs_is_fp -- spill float RHS, lift int LHS.
        // Snapshot the AST operands first: lhs is the int sitting
        // on the parser-side vstack, rhs is the float currently
        // in `ast_acc`. The intermediate store-local / immediate /
        // Or / int-to-float / push / address-of-local / load
        // emits route through the AST tracker and pop / push the
        // AST vstack the outer call must preserve. Drain the outer
        // vstack into a side buffer, push a single `None` sentinel
        // for the inner ops to consume, run the sequence, then
        // restore.
        // Finally rebuild the AST so the walker sees
        // `Expr::Cast { lhs_int_ast, to_ty = rhs_fp }` on the
        // vstack and the rhs float ast back on `ast_acc`.
        let lhs_ast = self.ast_vstack.pop().flatten();
        let rhs_ast = self.ast_acc.take();
        let saved_vstack = core::mem::take(&mut self.ast_vstack);
        self.ast_vstack.push(None);
        let rhs_temp = self.reserve_slots(1);
        let rhs_ty = self.ty;
        self.mark_emit_other();
        // Pop LHS off the c5 stack into `a` via Imm 0; Or.
        self.emit_imm(0);
        self.ast_binop(crate::badc_codegen::ir::BinOp::Or);
        self.ast_fpcast();
        self.ast_psh();
        // Reload RHS into `a`.
        self.emit_lea(rhs_temp);
        self.mark_emit_other();
        self.ty = rhs_ty;
        self.ast_vstack.clear();
        self.ast_vstack.extend(saved_vstack);
        if let Some(lhs_int) = lhs_ast {
            let pos = self.ast_src_pos();
            let casted = self.ast.push_expr(
                Expr::Cast {
                    child: lhs_int,
                    to_ty: rhs_ty,
                },
                pos,
            );
            self.ast_vstack.push(Some(casted));
        } else {
            self.ast_vstack.push(None);
        }
        self.ast_acc = rhs_ast;
        Ok(())
    }
}
