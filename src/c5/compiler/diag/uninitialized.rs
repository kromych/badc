//! Definite assignment of automatic scalars in a completed C function.
//! The bound AST distinguishes an lvalue from a read of its address
//! operands, and is available for syntax-only and unoptimized builds.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use super::{BinOp, Code, Compiler, Expr, ExprId, Fold, ShortCircuitOp, Site, Stmt, StmtId, UnOp};
use crate::badc_codegen::types::{is_struct_value_ty, is_void_ty};
use crate::c5::ast::{Decl, LocalInit, RuntimeInitValue};
use crate::c5::token::Token;

// Names are interned. Two shadowing declarations can have the same symbol
// index but have different storage while their lifetimes overlap.
type Local = (u32, i64);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Init {
    Unwritten,
    Written,
    Maybe,
    /// The outer scalar has no stores. Reads inside this split may
    /// be unreachable, so only track whether an arm could write it.
    Guarded(usize),
}

#[derive(Clone, Default)]
struct Path {
    locals: BTreeMap<Local, Init>,
    truths: BTreeMap<Local, bool>,
    stopped: bool,
}

impl Path {
    fn forget(&mut self) {
        self.locals.clear();
        self.truths.clear();
    }

    fn join(&mut self, other: Self) {
        if other.stopped {
            return;
        }
        if self.stopped {
            *self = other;
            return;
        }
        self.truths
            .retain(|slot, value| other.truths.get(slot) == Some(value));
        // A local escapes tracking if either arm took its address.
        self.locals.retain(|slot, state| {
            let Some(&other) = other.locals.get(slot) else {
                return false;
            };
            // A nested test can cover the complement of its enclosing
            // condition. Only report a partial write from a single split.
            if *state == Init::Maybe || other == Init::Maybe {
                return false;
            }
            if *state != other {
                if matches!(state, Init::Guarded(_)) || matches!(other, Init::Guarded(_)) {
                    return false;
                }
                *state = Init::Maybe;
            }
            *state != Init::Written
        });
    }

    fn write(&mut self, local: Option<Local>) {
        if let Some(slot) = local {
            self.truths.remove(&slot);
            if let Some(state) = self.locals.get_mut(&slot) {
                *state = Init::Written;
            }
        }
    }

    fn fork(&mut self) -> Self {
        // The next condition can test the same predicate that guarded
        // the write. Do not assume those two branches are independent.
        self.locals.retain(|_, state| *state != Init::Maybe);
        self.clone()
    }
}

struct Analysis<'a> {
    compiler: &'a Compiler,
    warnings: Vec<(Code, ExprId, u32)>,
}

impl Compiler {
    pub(in crate::c5::compiler) fn uninitialized_enabled(&self) -> bool {
        self.sink.may_emit(Code::UNINITIALIZED) || self.sink.may_emit(Code::MAYBE_UNINITIALIZED)
    }

    pub(in crate::c5::compiler) fn check_uninitialized(&mut self) {
        let read_sites = core::mem::take(&mut self.pending.local_read_sites);
        if !self.uninitialized_enabled() || self.current_func_attrs.is_naked {
            return;
        }
        let Some(body) = self.ast.body else {
            return;
        };
        let mut analysis = Analysis {
            compiler: self,
            warnings: Vec::new(),
        };
        analysis.statement(&mut Path::default(), body, 0);
        for (code, id, sym) in analysis.warnings {
            let pos = self.ast.expr_src[id as usize];
            let (file, at) = read_sites.get(&id).cloned().unwrap_or_else(|| {
                let file = self.source_files[pos.file as usize].clone();
                let at = Site {
                    line: pos.line as usize,
                    offset: Some(pos.offset),
                };
                (file, at)
            });
            if self.system_headers.contains(&file) {
                continue;
            }
            let name = &self.symbols[sym as usize].name;
            let verb = if code == Code::UNINITIALIZED {
                "is"
            } else {
                "may be"
            };
            let message = alloc::format!("`{name}` {verb} used uninitialized");
            self.warn_at_file(code, &file, at, message);
        }
    }
}

impl Analysis<'_> {
    fn local(&self, id: ExprId) -> Option<Local> {
        match self.compiler.ast.expr(id) {
            Expr::Ident {
                sym,
                class,
                val,
                array_size: 0,
                ..
            } if *class == Token::Loc as i64 => Some((*sym, *val)),
            _ => None,
        }
    }

    /// A direct scalar test or its negation (`!` lowers to equality
    /// with zero). Repeated tests of one guard are not independent.
    fn guard(&self, id: ExprId) -> Option<(Local, bool)> {
        let c = self.compiler;
        if let Expr::Binary { lhs, rhs, op, .. } = c.ast.expr(id)
            && matches!(op, BinOp::Eq | BinOp::Ne)
            && matches!(c.ast.expr(*rhs), Expr::IntLit { val: 0, .. })
        {
            return Some((self.local(*lhs)?, *op == BinOp::Eq));
        }
        Some((self.local(id)?, false))
    }

    fn truth(&self, path: &Path, id: ExprId) -> Option<bool> {
        let c = self.compiler;
        match c.ast.expr(id) {
            Expr::FloatLit { bits, .. } => Some(f64::from_bits(*bits) != 0.0),
            Expr::StrLit { .. } => Some(true),
            Expr::Ident { array_size, .. } if *array_size != 0 => Some(true),
            _ => c.expr_truth(id).or_else(|| {
                let (slot, negated) = self.guard(id)?;
                Some(*path.truths.get(&slot)? != negated)
            }),
        }
    }

    /// Evaluate the guard once, visiting only the reachable arms.
    fn branch(
        &mut self,
        path: &mut Path,
        cond: ExprId,
        depth: usize,
        mut visit: impl FnMut(&mut Self, &mut Path, bool),
    ) {
        self.value(path, cond, depth);
        if let Some(taken) = self.truth(path, cond) {
            visit(self, path, taken);
        } else {
            // A parameter still in its original slot has an unknown
            // incoming value. A local's initializer or earlier stores
            // may have fixed the result even if folding failed.
            let guard = self.guard(cond).filter(|&((sym, off), _)| {
                let binding = &self.compiler.symbols[sym as usize].binding;
                off >= 2 && !binding.was_written && !binding.address_escaped
            });
            if guard.is_none() {
                // A compound predicate can be tautological, contradictory
                // or implied by a previous test. Restrict reports in its
                // arms to declarations reached within those arms.
                for state in path.locals.values_mut() {
                    if *state == Init::Unwritten {
                        *state = Init::Guarded(depth);
                    }
                }
            }
            let mut other = path.fork();
            if let Some((slot, negated)) = guard {
                path.truths.insert(slot, !negated);
                other.truths.insert(slot, negated);
            }
            visit(self, path, true);
            visit(self, &mut other, false);
            path.join(other);
            if guard.is_none() {
                for state in path.locals.values_mut() {
                    if *state == Init::Guarded(depth) {
                        *state = Init::Unwritten;
                    }
                }
            }
        }
    }

    fn statement(&mut self, path: &mut Path, id: StmtId, depth: usize) {
        if path.stopped {
            return;
        }
        if depth > 128 {
            path.forget();
            return;
        }
        let next = depth + 1;
        let c = self.compiler;
        match c.ast.stmt(id) {
            Stmt::Compound(stmts) => {
                for &s in stmts {
                    self.statement(path, s, next);
                }
                // ScopeEnd markers cover addressable storage only. Omit
                // the block's own scalars when cloning later branches.
                for &s in stmts {
                    if let Stmt::Decl(d) = c.ast.stmt(s)
                        && let Decl::Local { sym, slot_off, .. } = c.ast.decl(*d)
                    {
                        let slot = (*sym, *slot_off);
                        path.locals.remove(&slot);
                        path.truths.remove(&slot);
                    }
                }
            }
            Stmt::Decl(d) => match c.ast.decl(*d) {
                Decl::Local {
                    sym,
                    ty,
                    slot_off,
                    init,
                } => {
                    let slot = (*sym, *slot_off);
                    path.truths.remove(&slot);
                    if !is_struct_value_ty(*ty) && *slot_off < 0 {
                        path.locals.insert(slot, Init::Unwritten);
                    }
                    if !matches!(init, LocalInit::None) {
                        // The exact `int x = x;` idiom is controlled by
                        // gcc's separate -Winit-self. Still check x + 1.
                        if !matches!(init, LocalInit::Scalar(e) if self.local(*e) == Some(slot)) {
                            self.initializer(path, init, next);
                        }
                        path.locals.remove(&slot);
                        if let LocalInit::Scalar(e) = init
                            && let Some(v) = c.const_int(*e, Fold::Flow)
                            && let Some(v) = c.narrow_to(*ty, v)
                        {
                            path.truths.insert(slot, v != 0);
                        }
                    }
                }
                Decl::Vla { dim, .. } => self.value(path, *dim, next),
                Decl::Tag { .. } | Decl::StaticLocal { .. } => {}
            },
            Stmt::Expr(e) => self.value(path, *e, next),
            Stmt::Return(e) => {
                if let Some(e) = e {
                    self.value(path, *e, next);
                }
                path.stopped = true;
            }
            Stmt::If {
                cond,
                then_s,
                else_s,
            } => self.branch(path, *cond, next, |analysis, arm, taken| {
                if taken {
                    analysis.statement(arm, *then_s, next);
                } else if let Some(f) = else_s {
                    analysis.statement(arm, *f, next);
                }
            }),
            Stmt::While { cond, body } => self.loop_body(path, Some(*cond), *body, next),
            Stmt::For {
                init, cond, body, ..
            } => {
                if let Some(init) = init {
                    self.statement(path, *init, next);
                }
                self.loop_body(path, *cond, *body, next);
            }
            Stmt::DoWhile { body, .. } => self.loop_body(path, None, *body, next),
            Stmt::Switch { disc, .. } => {
                self.value(path, *disc, next);
                path.forget();
            }
            Stmt::ScopeEnd(_) | Stmt::VlaScopeEnter { .. } | Stmt::VlaScopeExit { .. } => {}
            Stmt::Break | Stmt::Continue | Stmt::Goto(_) | Stmt::GotoIndirect(_) => {
                path.stopped = true
            }
            // Labels, cleanups, asm and exception handlers have edges or
            // stores outside the structured control flow being tracked.
            _ => path.forget(),
        }
    }

    fn loop_body(&mut self, path: &mut Path, cond: Option<ExprId>, body: StmtId, depth: usize) {
        if let Some(e) = cond {
            self.value(path, e, depth);
            if self.truth(path, e) == Some(false) || path.stopped {
                return;
            }
        }
        // The first test precedes any loop-carried writes. Inside a loop
        // only track declarations that each iteration executes afresh.
        self.statement(&mut Path::default(), body, depth);
        path.forget();
    }

    fn initializer(&mut self, path: &mut Path, init: &LocalInit, depth: usize) {
        match init {
            LocalInit::Scalar(e) => self.value(path, *e, depth),
            LocalInit::Runtime { elements, .. } => {
                for element in elements {
                    if let RuntimeInitValue::Expr(e) = element.value {
                        self.value(path, e, depth);
                    }
                }
            }
            LocalInit::None | LocalInit::Aggregate { .. } | LocalInit::Fill { .. } => {}
        }
    }

    fn value(&mut self, path: &mut Path, id: ExprId, depth: usize) {
        if path.stopped {
            return;
        }
        if depth > 128 {
            path.forget();
            return;
        }
        let next = depth + 1;
        let c = self.compiler;
        match c.ast.expr(id) {
            Expr::Ident { .. } => {
                if let Some(slot) = self.local(id) {
                    let code = match path.locals.get(&slot) {
                        Some(Init::Unwritten) => Code::UNINITIALIZED,
                        Some(Init::Maybe) => Code::MAYBE_UNINITIALIZED,
                        _ => return,
                    };
                    self.warnings.push((code, id, slot.0));
                }
            }
            Expr::Unary {
                op: UnOp::AddrOf,
                child,
                ..
            } => {
                if let Some(local) = self.local(*child) {
                    path.locals.remove(&local);
                    path.truths.remove(&local);
                } else {
                    self.value(path, *child, next);
                }
            }
            // An explicit (void)x discards a variable without using its value.
            Expr::Cast { child, to_ty } if is_void_ty(*to_ty) && self.local(*child).is_some() => {}
            Expr::Unary { child, .. }
            | Expr::Cast { child, .. }
            | Expr::Member { obj: child, .. } => self.value(path, *child, next),
            Expr::Assign { lhs, rhs, .. } | Expr::CompoundAssign { lhs, rhs, .. } => {
                let local = self.local(*lhs);
                // `*p = v` reads p. Only a plain assignment directly to
                // the variable skips the lvalue-to-rvalue conversion.
                if local.is_none() || matches!(c.ast.expr(id), Expr::CompoundAssign { .. }) {
                    self.value(path, *lhs, next);
                }
                self.value(path, *rhs, next);
                path.write(local);
            }
            Expr::PostInc { lvalue, .. } | Expr::PreInc { lvalue, .. } => {
                self.value(path, *lvalue, next);
                path.write(self.local(*lvalue));
            }
            // For sizeof *p on a pointer to a VLA the parser keeps the
            // operand for side effects. A bare p contributes none, and
            // the size comes from the bound saved at its declaration.
            Expr::Comma { lhs, rhs, .. }
                if let Expr::VlaSizeof { size_slot } = c.ast.expr(*rhs)
                    && let Expr::Ident { ty, .. } = c.ast.expr(*lhs)
                    && c.vla_pointee_slot(*ty) == Some(*size_slot) => {}
            Expr::Binary { lhs, rhs, .. }
            | Expr::Comma { lhs, rhs, .. }
            | Expr::Index {
                array: lhs,
                idx: rhs,
                ..
            }
            | Expr::BitfieldAssign { obj: lhs, rhs, .. } => {
                self.value(path, *lhs, next);
                self.value(path, *rhs, next);
            }
            Expr::Ternary {
                cond,
                then_e,
                else_e,
                elvis,
                ..
            } => self.branch(path, *cond, next, |analysis, arm, taken| {
                if !taken {
                    analysis.value(arm, *else_e, next);
                } else if !elvis {
                    analysis.value(arm, *then_e, next);
                }
            }),
            Expr::ShortCircuit { op, lhs, rhs, .. } => {
                self.branch(path, *lhs, next, |analysis, arm, taken| {
                    if taken == (*op == ShortCircuitOp::Lan) {
                        analysis.value(arm, *rhs, next);
                    }
                });
            }
            Expr::Call { callee, args, .. } => {
                self.value(path, *callee, next);
                for &e in args {
                    self.value(path, e, next);
                }
            }
            Expr::StmtExpr { block, .. } => self.statement(path, *block, next),
            Expr::CompoundLiteral { init, .. } => self.initializer(path, init, next),
            Expr::IntLit { .. }
            | Expr::FloatLit { .. }
            | Expr::StrLit { .. }
            | Expr::LabelAddr(_)
            | Expr::VlaBase { .. }
            | Expr::VlaSizeof { .. } => {}
            _ => path.forget(),
        }
        if c.expr_is_noreturn_call(id) {
            path.stopped = true;
        }
    }
}
