//! Reachability-based dead-code elimination for C3 HIR before SSA lowering.
//!
//! When the full upstream C3 standard library is loaded, hundreds of unused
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
}

impl ReachableSet {
    pub(crate) fn compute(typed: &TypedProgram, test_mode: bool) -> Self {
        let fn_by_id: BTreeMap<FnId, &TypedFn> = typed.fns.iter().map(|f| (f.id, f)).collect();
        let mut reachable = Self {
            fns: BTreeSet::new(),
            extern_fns: BTreeSet::new(),
            globals: BTreeSet::new(),
        };
        let mut fn_queue: VecDeque<FnId> = VecDeque::new();
        let mut glob_queue: VecDeque<GlobalId> = VecDeque::new();
        let mut live_iface_hashes: BTreeSet<u64> = BTreeSet::new();

        let enqueue_fn = |fid: FnId, fns: &mut BTreeSet<FnId>, q: &mut VecDeque<FnId>| {
            if fns.insert(fid) {
                q.push_back(fid);
            }
        };
        let enqueue_glob =
            |gid: GlobalId, globs: &mut BTreeSet<GlobalId>, q: &mut VecDeque<GlobalId>| {
                if globs.insert(gid) {
                    q.push_back(gid);
                }
            };

        // 1. Seed root functions.
        if let Some(entry) = typed.entry_fn {
            enqueue_fn(entry, &mut reachable.fns, &mut fn_queue);
        }
        for f in &typed.fns {
            let is_root = !f.is_stdlib
                || f.is_exported
                || f.init_priority.is_some()
                || f.is_finalizer
                || (test_mode && f.is_test);
            if is_root {
                enqueue_fn(f.id, &mut reachable.fns, &mut fn_queue);
            }
        }
        // 2. Seed root globals (all non-stdlib globals and exported globals).
        for g in &typed.globals {
            if !g.is_stdlib || g.is_exported {
                enqueue_glob(g.id, &mut reachable.globals, &mut glob_queue);
            }
        }

        // 3. Transitive closure over functions, globals, and dynamic interface targets.
        loop {
            let mut progressed = false;
            while let Some(fid) = fn_queue.pop_front() {
                progressed = true;
                if let Some(tf) = fn_by_id.get(&fid) {
                    for s in &tf.body {
                        walk_stmt(
                            typed,
                            s,
                            &mut reachable,
                            &mut fn_queue,
                            &mut glob_queue,
                            &mut live_iface_hashes,
                        );
                    }
                }
            }
            while let Some(gid) = glob_queue.pop_front() {
                progressed = true;
                if let Some(g) = typed.globals.get(gid.0 as usize) {
                    match &g.init {
                        Some(GlobalInit::RuntimeExpr { expr, .. }) => {
                            walk_expr(
                                typed,
                                expr,
                                &mut reachable,
                                &mut fn_queue,
                                &mut glob_queue,
                                &mut live_iface_hashes,
                            );
                        }
                        Some(GlobalInit::GlobalAddr { target, .. })
                        | Some(GlobalInit::AnyGlobal { target, .. }) => {
                            enqueue_glob(*target, &mut reachable.globals, &mut glob_queue);
                        }
                        _ => {}
                    }
                }
            }
            // Pull in interface implementations for any reachable dynamic interface call.
            if !live_iface_hashes.is_empty() {
                for entry in &typed.iface_impls {
                    if live_iface_hashes.contains(&entry.method_hash)
                        && reachable.fns.insert(entry.fn_id)
                    {
                        fn_queue.push_back(entry.fn_id);
                        progressed = true;
                    }
                }
            }
            if !progressed {
                break;
            }
        }

        reachable
    }
}

fn walk_const_val(
    cv: &ConstVal,
    reachable: &mut ReachableSet,
    fn_queue: &mut VecDeque<FnId>,
    glob_queue: &mut VecDeque<GlobalId>,
) {
    match cv {
        ConstVal::GlobalAddr { gid, .. }
        | ConstVal::GlobalSlice { gid, .. }
        | ConstVal::GlobalValue(gid) => {
            if *gid != u32::MAX {
                let id = GlobalId(*gid);
                if reachable.globals.insert(id) {
                    glob_queue.push_back(id);
                }
            }
        }
        ConstVal::Fn(fid) => {
            let id = FnId(*fid);
            if reachable.fns.insert(id) {
                fn_queue.push_back(id);
            }
        }
        ConstVal::List(items) => {
            for it in items {
                walk_const_val(it, reachable, fn_queue, glob_queue);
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

fn walk_stmt(
    typed: &TypedProgram,
    stmt: &TypedStmt,
    reachable: &mut ReachableSet,
    fn_queue: &mut VecDeque<FnId>,
    glob_queue: &mut VecDeque<GlobalId>,
    live_iface_hashes: &mut BTreeSet<u64>,
) {
    match &stmt.kind {
        TypedStmtKind::Nop
        | TypedStmtKind::Break(_)
        | TypedStmtKind::BreakCatch(_)
        | TypedStmtKind::Continue(_)
        | TypedStmtKind::Trap => {}
        TypedStmtKind::Block(stmts) | TypedStmtKind::FlatBlock(stmts) => {
            for s in stmts {
                walk_stmt(typed, s, reachable, fn_queue, glob_queue, live_iface_hashes);
            }
        }
        TypedStmtKind::VarInit { init, .. } => {
            if let Some(e) = init {
                walk_expr(typed, e, reachable, fn_queue, glob_queue, live_iface_hashes);
            }
        }
        TypedStmtKind::Expr(e) | TypedStmtKind::Assert { cond: e, .. } => {
            walk_expr(typed, e, reachable, fn_queue, glob_queue, live_iface_hashes);
        }
        TypedStmtKind::Return(opt_e) => {
            if let Some(e) = opt_e {
                walk_expr(typed, e, reachable, fn_queue, glob_queue, live_iface_hashes);
            }
        }
        TypedStmtKind::If {
            cond,
            then_br,
            else_br,
            ..
        } => {
            walk_expr(
                typed,
                cond,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
            walk_stmt(
                typed,
                then_br,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
            if let Some(eb) = else_br {
                walk_stmt(
                    typed,
                    eb,
                    reachable,
                    fn_queue,
                    glob_queue,
                    live_iface_hashes,
                );
            }
        }
        TypedStmtKind::Loop {
            cond, step, body, ..
        } => {
            if let Some(c) = cond {
                walk_expr(typed, c, reachable, fn_queue, glob_queue, live_iface_hashes);
            }
            if let Some(st) = step {
                walk_expr(
                    typed,
                    st,
                    reachable,
                    fn_queue,
                    glob_queue,
                    live_iface_hashes,
                );
            }
            walk_stmt(
                typed,
                body,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
        }
        TypedStmtKind::DoWhile { body, cond, .. } => {
            walk_stmt(
                typed,
                body,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
            if let Some(c) = cond {
                walk_expr(typed, c, reachable, fn_queue, glob_queue, live_iface_hashes);
            }
        }
        TypedStmtKind::Switch { expr, cases, .. } => {
            if let Some(e) = expr {
                let mut seen_eq = BTreeSet::new();
                mark_eq_overload(typed, e.ty, reachable, fn_queue, &mut seen_eq);
                walk_expr(typed, e, reachable, fn_queue, glob_queue, live_iface_hashes);
            }
            for c in cases {
                for p in &c.patterns {
                    match p {
                        TypedCasePattern::Value(e) => {
                            walk_expr(typed, e, reachable, fn_queue, glob_queue, live_iface_hashes);
                        }
                        TypedCasePattern::Range(lo, hi) => {
                            walk_expr(
                                typed,
                                lo,
                                reachable,
                                fn_queue,
                                glob_queue,
                                live_iface_hashes,
                            );
                            walk_expr(
                                typed,
                                hi,
                                reachable,
                                fn_queue,
                                glob_queue,
                                live_iface_hashes,
                            );
                        }
                    }
                }
                for s in &c.stmts {
                    walk_stmt(typed, s, reachable, fn_queue, glob_queue, live_iface_hashes);
                }
            }
        }
        TypedStmtKind::Nextcase { target_expr, .. } => {
            if let Some(e) = target_expr {
                walk_expr(typed, e, reachable, fn_queue, glob_queue, live_iface_hashes);
            }
        }
        TypedStmtKind::Defer { body, .. } => {
            walk_stmt(
                typed,
                body,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
        }
        TypedStmtKind::InlineAsm {
            outputs, inputs, ..
        } => {
            for (_, e) in outputs {
                walk_expr(typed, e, reachable, fn_queue, glob_queue, live_iface_hashes);
            }
            for (_, e) in inputs {
                walk_expr(typed, e, reachable, fn_queue, glob_queue, live_iface_hashes);
            }
        }
    }
}

fn mark_eq_overload(
    typed: &TypedProgram,
    ty: TypeId,
    reachable: &mut ReachableSet,
    fn_queue: &mut VecDeque<FnId>,
    visited: &mut BTreeSet<TypeId>,
) {
    if !visited.insert(ty) {
        return;
    }
    if let Some(&fid) = typed.eq_overloads.get(&ty)
        && reachable.fns.insert(fid)
    {
        fn_queue.push_back(fid);
    }
    let unw = typed.types.unwrap_distinct(ty);
    if let Some(&fid) = typed.eq_overloads.get(&unw)
        && reachable.fns.insert(fid)
    {
        fn_queue.push_back(fid);
    }
    match &typed.types.get(unw).kind {
        TypeKind::Slice(elem) | TypeKind::Optional(elem) => {
            mark_eq_overload(typed, *elem, reachable, fn_queue, visited);
        }
        TypeKind::Array { elem, .. } | TypeKind::Vector { elem, .. } => {
            mark_eq_overload(typed, *elem, reachable, fn_queue, visited);
        }
        TypeKind::Struct(s) => {
            for f in &s.fields {
                mark_eq_overload(typed, f.ty, reachable, fn_queue, visited);
            }
        }
        _ => {}
    }
}

fn walk_expr(
    typed: &TypedProgram,
    expr: &TypedExpr,
    reachable: &mut ReachableSet,
    fn_queue: &mut VecDeque<FnId>,
    glob_queue: &mut VecDeque<GlobalId>,
    live_iface_hashes: &mut BTreeSet<u64>,
) {
    match &expr.kind {
        TypedExprKind::Const(cv) => walk_const_val(cv, reachable, fn_queue, glob_queue),
        TypedExprKind::StringLit(_)
        | TypedExprKind::CStringLit(_)
        | TypedExprKind::BytesLit(_)
        | TypedExprKind::Local(_) => {}
        TypedExprKind::Global(gid) => {
            if reachable.globals.insert(*gid) {
                glob_queue.push_back(*gid);
            }
        }
        TypedExprKind::FnRef(fid) => {
            if reachable.fns.insert(*fid) {
                fn_queue.push_back(*fid);
            }
        }
        TypedExprKind::ExternFnRef(fid) => {
            reachable.extern_fns.insert(*fid);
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
        | TypedExprKind::CatchBind { expr: sub, .. } => {
            walk_expr(
                typed,
                sub,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
        }
        TypedExprKind::Index { base, index, .. } => {
            walk_expr(
                typed,
                base,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
            walk_expr(
                typed,
                index,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
        }
        TypedExprKind::SliceMake { ptr, len } => {
            walk_expr(
                typed,
                ptr,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
            walk_expr(
                typed,
                len,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
        }
        TypedExprKind::AnyMake { ptr, typeid } => {
            walk_expr(
                typed,
                ptr,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
            walk_expr(
                typed,
                typeid,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
        }
        TypedExprKind::Binary { op, lhs, rhs } => {
            if matches!(
                op,
                super::super::ast::BinaryOp::Eq | super::super::ast::BinaryOp::Ne
            ) {
                let mut seen_eq = BTreeSet::new();
                mark_eq_overload(typed, lhs.ty, reachable, fn_queue, &mut seen_eq);
                mark_eq_overload(typed, rhs.ty, reachable, fn_queue, &mut seen_eq);
            }
            walk_expr(
                typed,
                lhs,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
            walk_expr(
                typed,
                rhs,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
        }
        TypedExprKind::Assign { lhs, rhs } | TypedExprKind::OptionalOr { lhs, rhs } => {
            walk_expr(
                typed,
                lhs,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
            walk_expr(
                typed,
                rhs,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
        }
        TypedExprKind::VectorSwizzleAssign { base, rhs, .. } => {
            walk_expr(
                typed,
                base,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
            walk_expr(
                typed,
                rhs,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
        }
        TypedExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            walk_expr(
                typed,
                cond,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
            walk_expr(
                typed,
                then_expr,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
            walk_expr(
                typed,
                else_expr,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
        }
        TypedExprKind::Call { callee, args } => {
            match callee {
                Callee::Direct(fid) => {
                    if reachable.fns.insert(*fid) {
                        fn_queue.push_back(*fid);
                    }
                }
                Callee::Extern(fid) => {
                    reachable.extern_fns.insert(*fid);
                }
                Callee::Indirect(e) => {
                    walk_expr(typed, e, reachable, fn_queue, glob_queue, live_iface_hashes);
                }
            }
            for a in args {
                walk_expr(typed, a, reachable, fn_queue, glob_queue, live_iface_hashes);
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
            live_iface_hashes.insert(*method_hash);
            for &(_, fid, _) in targets {
                if reachable.fns.insert(fid) {
                    fn_queue.push_back(fid);
                }
            }
            if let Some(miss_stmt) = on_miss {
                walk_stmt(
                    typed,
                    miss_stmt,
                    reachable,
                    fn_queue,
                    glob_queue,
                    live_iface_hashes,
                );
            }
            walk_expr(
                typed,
                receiver,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
            for a in args {
                walk_expr(typed, a, reachable, fn_queue, glob_queue, live_iface_hashes);
            }
        }
        TypedExprKind::StructLit { fields } => {
            for (_, _, fe) in fields {
                walk_expr(
                    typed,
                    fe,
                    reachable,
                    fn_queue,
                    glob_queue,
                    live_iface_hashes,
                );
            }
        }
        TypedExprKind::ArrayLit(elems) | TypedExprKind::Builtin { args: elems, .. } => {
            for e in elems {
                walk_expr(typed, e, reachable, fn_queue, glob_queue, live_iface_hashes);
            }
        }
        TypedExprKind::EnumAssoc {
            enum_ty, expr: sub, ..
        } => {
            if let TypeKind::Enum(ref el) =
                typed.types.get(typed.types.unwrap_distinct(*enum_ty)).kind
            {
                for v in &el.variants {
                    for av in &v.assoc_values {
                        walk_const_val(av, reachable, fn_queue, glob_queue);
                    }
                }
            }
            walk_expr(
                typed,
                sub,
                reachable,
                fn_queue,
                glob_queue,
                live_iface_hashes,
            );
        }
        TypedExprKind::BlockExpr { stmts, value } => {
            for s in stmts {
                walk_stmt(typed, s, reachable, fn_queue, glob_queue, live_iface_hashes);
            }
            if let Some(v) = value {
                walk_expr(typed, v, reachable, fn_queue, glob_queue, live_iface_hashes);
            }
        }
    }
}
