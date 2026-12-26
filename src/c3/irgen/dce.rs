//! Reachability-based dead-code elimination for C3 HIR before SSA lowering.
//!
//! When the complete C3 standard library (`lib/std`) is loaded, hundreds of unused
//! platform-specific functions (`AppKit`, `ObjC`, `machoruntime`, unused math
//! and networking wrappers) and their `extern` symbols would otherwise be
//! emitted into the object file and fail to link. This pass walks from true
//! program roots (entry point, tests, exports, constructors/finalizers, and
//! all non-stdlib user code) to retain only reachable functions, externs,
//! globals, and interface implementations.

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};

use super::super::hir::{
    Callee, FnId, GlobalId, GlobalInit, TypedCasePattern, TypedExpr, TypedExprKind, TypedFn,
    TypedProgram, TypedStmt, TypedStmtKind,
};
use super::super::types::{ConstVal, TypeId, TypeKind};

pub(crate) struct ReachableSet {
    pub fns: BTreeSet<FnId>,
    pub extern_fns: BTreeSet<FnId>,
    pub globals: BTreeSet<GlobalId>,
    /// Definitions provided by another object in this invocation.
    pub external_globals: BTreeSet<GlobalId>,
}

struct DceCtx<'a> {
    typed: &'a TypedProgram,
    extern_fn_ids: BTreeSet<FnId>,
    reachable: ReachableSet,
    fn_queue: VecDeque<FnId>,
    glob_queue: VecDeque<GlobalId>,
    live_iface_hashes: BTreeSet<u64>,
}

impl ReachableSet {
    pub(crate) fn compute(
        typed: &TypedProgram,
        test_mode: bool,
        primary: usize,
        object_units: core::ops::Range<usize>,
    ) -> Self {
        let sibling =
            |file: u32| file as usize != primary && object_units.contains(&(file as usize));
        let fn_by_id: BTreeMap<FnId, &TypedFn> = typed.fns.iter().map(|f| (f.id, f)).collect();
        let mut ctx = DceCtx {
            typed,
            extern_fn_ids: typed.extern_fns.iter().map(|e| e.id).collect(),
            reachable: Self {
                fns: BTreeSet::new(),
                extern_fns: BTreeSet::new(),
                globals: BTreeSet::new(),
                external_globals: BTreeSet::new(),
            },
            fn_queue: VecDeque::new(),
            glob_queue: VecDeque::new(),
            live_iface_hashes: BTreeSet::new(),
        };

        // 1. A sibling's public definitions can be referenced but belong to
        // its object. Local helpers used by an imported macro remain available.
        for f in &typed.fns {
            if sibling(f.source_file) {
                if f.is_external_linkage || f.is_exported {
                    ctx.extern_fn_ids.insert(f.id);
                }
                continue;
            }
            let is_root = Some(f.id) == typed.entry_fn
                || !f.is_stdlib
                || f.is_exported
                || f.is_nostrip
                || f.init_priority.is_some()
                || f.finalizer_priority.is_some()
                || (test_mode && f.is_test);
            if is_root {
                ctx.enqueue_fn(f.id);
            }
        }
        // 2. Seed root globals: the named non-stdlib globals and the exported
        // ones. A compiler-made global is live only through a reference.
        for g in &typed.globals {
            if sibling(g.source_file) {
                if g.is_external_linkage || g.is_exported {
                    ctx.reachable.external_globals.insert(g.id);
                }
                continue;
            }
            if (!g.is_stdlib && !g.artificial) || g.is_exported || g.is_nostrip {
                ctx.enqueue_glob(g.id);
            }
        }

        // 3. Transitive closure over functions, globals, and dynamic interface targets.
        loop {
            let mut progressed = false;
            while let Some(fid) = ctx.fn_queue.pop_front() {
                progressed = true;
                if let Some(tf) = fn_by_id.get(&fid) {
                    for s in &tf.body {
                        ctx.walk_stmt(s);
                    }
                }
            }
            while let Some(gid) = ctx.glob_queue.pop_front() {
                progressed = true;
                if let Some(g) = typed.globals.get(gid.0 as usize) {
                    match &g.init {
                        Some(GlobalInit::RuntimeExpr { expr, .. }) => ctx.walk_expr(expr),
                        Some(GlobalInit::GlobalAddr { target, .. })
                        | Some(GlobalInit::AnyGlobal { target, .. }) => ctx.enqueue_glob(*target),
                        _ => {}
                    }
                }
            }
            if !ctx.live_iface_hashes.is_empty() {
                for entry in &typed.iface_impls {
                    if ctx.live_iface_hashes.contains(&entry.method_hash)
                        && !ctx.reachable.fns.contains(&entry.fn_id)
                        && !ctx.reachable.extern_fns.contains(&entry.fn_id)
                    {
                        ctx.enqueue_fn(entry.fn_id);
                        progressed = true;
                    }
                }
            }
            if !progressed {
                break;
            }
        }

        ctx.reachable
    }
}

/// The globals `expr` names, by value or by address.
pub(crate) fn globals_named_by(typed: &TypedProgram, expr: &TypedExpr) -> BTreeSet<GlobalId> {
    let mut ctx = DceCtx {
        typed,
        extern_fn_ids: BTreeSet::new(),
        reachable: ReachableSet {
            fns: BTreeSet::new(),
            extern_fns: BTreeSet::new(),
            globals: BTreeSet::new(),
            external_globals: BTreeSet::new(),
        },
        fn_queue: VecDeque::new(),
        glob_queue: VecDeque::new(),
        live_iface_hashes: BTreeSet::new(),
    };
    ctx.walk_expr(expr);
    ctx.reachable.globals
}

impl DceCtx<'_> {
    fn enqueue_fn(&mut self, fid: FnId) {
        if self.extern_fn_ids.contains(&fid) {
            self.reachable.extern_fns.insert(fid);
        } else if self.reachable.fns.insert(fid) {
            self.fn_queue.push_back(fid);
        }
    }

    fn enqueue_glob(&mut self, gid: GlobalId) {
        if self.reachable.globals.insert(gid) && !self.reachable.external_globals.contains(&gid) {
            self.glob_queue.push_back(gid);
        }
    }

    fn walk_const_val(&mut self, cv: &ConstVal) {
        match cv {
            ConstVal::GlobalAddr { gid, .. }
            | ConstVal::GlobalSlice { gid, .. }
            | ConstVal::GlobalValue { gid, .. } => {
                if *gid != u32::MAX {
                    self.enqueue_glob(GlobalId(*gid));
                }
            }
            ConstVal::Fn(fid) => self.enqueue_fn(FnId(*fid)),
            ConstVal::ListItem { value, .. } => self.walk_const_val(value),
            ConstVal::List(items) => {
                for it in items {
                    self.walk_const_val(it);
                }
            }
            ConstVal::Int(_)
            | ConstVal::Uint(_)
            | ConstVal::Float(_)
            | ConstVal::Bool(_)
            | ConstVal::String(_)
            | ConstVal::Bytes(_)
            | ConstVal::Null
            | ConstVal::Fault(_)
            | ConstVal::Typeid(_)
            | ConstVal::Member { .. } => {}
        }
    }

    fn mark_eq_overload(&mut self, ty: TypeId, visited: &mut BTreeSet<TypeId>) {
        if !visited.insert(ty) {
            return;
        }
        if let Some(&fid) = self.typed.eq_overloads.get(&ty) {
            self.enqueue_fn(fid);
        }
        let unw = self.typed.types.unwrap_distinct(ty);
        if let Some(&fid) = self.typed.eq_overloads.get(&unw) {
            self.enqueue_fn(fid);
        }
        match &self.typed.types.get(unw).kind {
            TypeKind::Slice(elem)
            | TypeKind::Optional(elem)
            | TypeKind::Array { elem, .. }
            | TypeKind::Vector { elem, .. } => {
                self.mark_eq_overload(*elem, visited);
            }
            TypeKind::Enum(el) => {
                self.mark_eq_overload(el.backing, visited);
            }
            TypeKind::Bitstruct(bl) => {
                self.mark_eq_overload(bl.backing, visited);
            }
            TypeKind::Struct(s) => {
                for f in &s.fields {
                    self.mark_eq_overload(f.ty, visited);
                }
            }
            _ => {}
        }
    }

    fn walk_stmt(&mut self, stmt: &TypedStmt) {
        match &stmt.kind {
            TypedStmtKind::Nop
            | TypedStmtKind::Break(_)
            | TypedStmtKind::BreakCatch(_)
            | TypedStmtKind::Continue(_)
            | TypedStmtKind::Trap => {}
            TypedStmtKind::Block(stmts) | TypedStmtKind::FlatBlock(stmts) => {
                for s in stmts {
                    self.walk_stmt(s);
                }
            }
            TypedStmtKind::VarInit { init: Some(e), .. }
            | TypedStmtKind::Expr(e)
            | TypedStmtKind::Assert { cond: e, .. }
            | TypedStmtKind::Return(Some(e))
            | TypedStmtKind::Nextcase {
                target_expr: Some(e),
                ..
            } => self.walk_expr(e),
            TypedStmtKind::VarInit { init: None, .. }
            | TypedStmtKind::Return(None)
            | TypedStmtKind::Nextcase {
                target_expr: None, ..
            } => {}
            TypedStmtKind::If {
                cond,
                then_br,
                else_br,
                ..
            } => {
                self.walk_expr(cond);
                self.walk_stmt(then_br);
                if let Some(eb) = else_br {
                    self.walk_stmt(eb);
                }
            }
            TypedStmtKind::Loop {
                cond, step, body, ..
            } => {
                if let Some(c) = cond {
                    self.walk_expr(c);
                }
                if let Some(st) = step {
                    self.walk_expr(st);
                }
                self.walk_stmt(body);
            }
            TypedStmtKind::DoWhile { body, cond, .. } => {
                self.walk_stmt(body);
                if let Some(c) = cond {
                    self.walk_expr(c);
                }
            }
            TypedStmtKind::Switch { expr, cases, .. } => {
                if let Some(e) = expr {
                    let mut seen_eq = BTreeSet::new();
                    self.mark_eq_overload(e.ty, &mut seen_eq);
                    self.walk_expr(e);
                }
                for c in cases {
                    for p in &c.patterns {
                        match p {
                            TypedCasePattern::Value(e) => self.walk_expr(e),
                            TypedCasePattern::Range(lo, hi) => {
                                self.walk_expr(lo);
                                self.walk_expr(hi);
                            }
                        }
                    }
                    for s in &c.stmts {
                        self.walk_stmt(s);
                    }
                }
            }
            TypedStmtKind::Defer { body, .. } => self.walk_stmt(body),
            TypedStmtKind::InlineAsm {
                outputs, inputs, ..
            } => {
                for (_, e) in outputs {
                    self.walk_expr(e);
                }
                for (_, e) in inputs {
                    self.walk_expr(e);
                }
            }
        }
    }

    fn walk_expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Const(cv) => self.walk_const_val(cv),
            TypedExprKind::StringLit(_)
            | TypedExprKind::CStringLit(_)
            | TypedExprKind::BytesLit(_)
            | TypedExprKind::Local(_) => {}
            TypedExprKind::Global(gid) => self.enqueue_glob(*gid),
            TypedExprKind::FnRef(fid) => self.enqueue_fn(*fid),
            TypedExprKind::ExternFnRef(fid) => {
                self.reachable.extern_fns.insert(*fid);
            }
            TypedExprKind::Deref(sub)
            | TypedExprKind::AddrOf(sub)
            | TypedExprKind::Field { base: sub, .. }
            | TypedExprKind::SlicePtr(sub)
            | TypedExprKind::SliceLen(sub)
            | TypedExprKind::AnyPtr(sub)
            | TypedExprKind::AnyTypeid(sub)
            | TypedExprKind::Unary { expr: sub, .. }
            | TypedExprKind::Cast { expr: sub, .. }
            | TypedExprKind::Bitcast(sub)
            | TypedExprKind::IncDec { target: sub, .. }
            | TypedExprKind::VectorSplat(sub)
            | TypedExprKind::VectorSwizzle { base: sub, .. }
            | TypedExprKind::OptionalOk(sub)
            | TypedExprKind::OptionalErr(sub)
            | TypedExprKind::OptionalVal(sub)
            | TypedExprKind::OptionalFault(sub)
            | TypedExprKind::Rethrow(sub)
            | TypedExprKind::ForceUnwrap(sub)
            | TypedExprKind::TryBind { expr: sub, .. }
            | TypedExprKind::CatchBind { expr: sub, .. } => self.walk_expr(sub),
            TypedExprKind::Index {
                base: a, index: b, ..
            }
            | TypedExprKind::SliceMake { ptr: a, len: b }
            | TypedExprKind::AnyMake { ptr: a, typeid: b }
            | TypedExprKind::Assign { lhs: a, rhs: b }
            | TypedExprKind::OptionalOr { lhs: a, rhs: b }
            | TypedExprKind::VectorSwizzleAssign {
                base: a, rhs: b, ..
            } => {
                self.walk_expr(a);
                self.walk_expr(b);
            }
            TypedExprKind::Binary { op, lhs, rhs } => {
                if matches!(
                    op,
                    super::super::ast::BinaryOp::Eq | super::super::ast::BinaryOp::Ne
                ) {
                    let mut seen_eq = BTreeSet::new();
                    self.mark_eq_overload(lhs.ty, &mut seen_eq);
                    self.mark_eq_overload(rhs.ty, &mut seen_eq);
                }
                self.walk_expr(lhs);
                self.walk_expr(rhs);
            }
            TypedExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.walk_expr(cond);
                self.walk_expr(then_expr);
                self.walk_expr(else_expr);
            }
            TypedExprKind::Call { callee, args } => {
                match callee {
                    Callee::Direct(fid) => self.enqueue_fn(*fid),
                    Callee::Extern(fid) => {
                        self.reachable.extern_fns.insert(*fid);
                    }
                    Callee::Indirect(e) => self.walk_expr(e),
                }
                for a in args {
                    self.walk_expr(a);
                }
            }
            TypedExprKind::InterfaceCall {
                receiver,
                args,
                method_hash,
                targets,
                on_miss,
                ..
            } => {
                self.live_iface_hashes.insert(*method_hash);
                for &(_, fid, _) in targets {
                    self.enqueue_fn(fid);
                }
                if let Some(miss_stmt) = on_miss {
                    self.walk_stmt(miss_stmt);
                }
                self.walk_expr(receiver);
                for a in args {
                    self.walk_expr(a);
                }
            }
            TypedExprKind::StructLit { fields } => {
                for fi in fields {
                    self.walk_expr(&fi.value);
                }
            }
            TypedExprKind::ArrayLit(elems) | TypedExprKind::Builtin { args: elems, .. } => {
                for e in elems {
                    self.walk_expr(e);
                }
            }
            TypedExprKind::EnumAssoc {
                enum_ty, expr: sub, ..
            } => {
                if let TypeKind::Enum(ref el) = self
                    .typed
                    .types
                    .get(self.typed.types.unwrap_distinct(*enum_ty))
                    .kind
                {
                    for v in &el.variants {
                        for av in &v.assoc_values {
                            self.walk_const_val(av);
                        }
                    }
                }
                self.walk_expr(sub);
            }
            TypedExprKind::BlockExpr { stmts, value } => {
                for s in stmts {
                    self.walk_stmt(s);
                }
                if let Some(v) = value {
                    self.walk_expr(v);
                }
            }
        }
    }
}
