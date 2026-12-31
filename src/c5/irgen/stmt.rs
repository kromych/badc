//! Statement lowering (C99 6.8): the control flow, the switch dispatch
//! and the label blocks.

use super::access::seg_copy_bytes;
use super::types::{is_floating_scalar, type_size_bytes};
use super::*;
use crate::c5::ast::expr_ty;

/// The label key of the exit returning `return` statements share; no label
/// of a function takes it.
const RETURN_EXIT: LabelId = LabelId::MAX;

impl<'a> Walker<'a> {
    /// Walk a statement. Returns `true` when the statement
    /// terminates the current block (an unconditional return /
    /// jmp), letting the caller stop iterating siblings that
    /// would otherwise emit dead code.
    pub(super) fn walk_stmt(&mut self, b: &mut SsaBuilder, id: StmtId) -> Result<bool, WalkError> {
        let src = self.ast.stmt_src[id as usize];
        b.set_src(src.inst_src());
        match self.ast.stmt(id) {
            Stmt::SehTry {
                body,
                handler,
                index,
            } => self.walk_seh_try(b, *body, *handler, *index),
            Stmt::SehLeave => self.walk_seh_leave(b),
            Stmt::SehFinallyCall(index) => {
                self.walk_seh_finally_call(b, *index);
                Ok(false)
            }
            Stmt::Return(Some(e)) => self.walk_return(b, *e),
            Stmt::Return(None) => {
                self.return_without_value(b);
                Ok(true)
            }
            Stmt::Expr(e) => {
                // C99 6.8.3: the value is discarded; DCE drops it when
                // nothing else uses it.
                let e = *e;
                // `__builtin_unreachable()` / `__builtin_trap()` as the
                // whole statement: the seal's own trap is the code the
                // intrinsic would emit, so the statement is the seal.
                if let Expr::Intrinsic { kind, .. } = self.ast.expr(e)
                    && *kind == crate::badc_codegen::op::Intrinsic::Trap as i64
                {
                    // Under `-fsanitize=unreachable`, its handler's call first.
                    let check = self.ast.checks.get(&e).copied();
                    if check.is_none_or(|c| self.fail_check(b, c, &[])) {
                        b.unreachable();
                    }
                    return Ok(true);
                }
                let temps = self.call_temps.len();
                let _ = self.walk_expr_rvalue(b, e)?;
                self.end_call_temps(b, temps);
                // A direct call to a `noreturn` function ends the block
                // (C11 6.7.4p8), as a non-returning intrinsic does. The seal
                // is `Unreachable`, not a return, so `if (x) noreturn_fn();
                // return v;` stays a single-return function.
                let noreturn_call = matches!(self.ast.expr(e), Expr::Call { callee, .. }
                    if matches!(self.ast.expr(*callee), Expr::Ident { sym, .. }
                        if self.symbols.get(*sym as usize).is_some_and(|s| s.is_noreturn)));
                let noreturn_intrinsic = match self.ast.expr(e) {
                    Expr::Intrinsic { kind, .. } => {
                        crate::badc_codegen::op::Intrinsic::is_noreturn(*kind)
                    }
                    Expr::MsIntrinsic { op, .. } => op.is_noreturn(),
                    _ => false,
                };
                if noreturn_call || noreturn_intrinsic {
                    b.unreachable();
                    return Ok(true);
                }
                Ok(false)
            }
            Stmt::Compound(items) => {
                let depth = self.scopes.len();
                if let Some(scope) = self.block_scope(id, items) {
                    self.scopes.push(scope);
                }
                let terminated = self.walk_compound(b, items);
                self.scopes.truncate(depth);
                terminated
            }
            Stmt::If {
                cond,
                then_s,
                else_s,
            } => self.walk_if(b, *cond, *then_s, *else_s),
            Stmt::While { cond, body } => self.walk_while(b, *cond, *body),
            Stmt::DoWhile { body, cond } => self.walk_do_while(b, *body, *cond),
            Stmt::For {
                init,
                cond,
                post,
                body,
            } => self.walk_for(b, *init, *cond, *post, *body),
            Stmt::Break => {
                let Some(&ctx) = self.loop_ctx.last() else {
                    return Err(WalkError::InvalidStmt { id, kind: "Break" });
                };
                self.leave_scopes(b, ctx.brk_depth, false);
                b.jmp(ctx.brk);
                Ok(true)
            }
            Stmt::Continue => {
                let Some(&ctx) = self.loop_ctx.last() else {
                    return Err(WalkError::InvalidStmt {
                        id,
                        kind: "Continue",
                    });
                };
                self.leave_scopes(b, ctx.cont_depth, false);
                b.jmp(ctx.cont);
                Ok(true)
            }
            Stmt::AsmGoto(idx) => {
                // GNU C `asm goto`. Target 0 is the fall-through
                // successor; the label blocks follow in label-list
                // order. An edge leaving a scope goes through the exit
                // block a `goto` to the label from here takes.
                let asm = self.ast.asm_blocks[*idx as usize].clone();
                let mut args: alloc::vec::Vec<ValueId> =
                    alloc::vec::Vec::with_capacity(asm.operand_exprs.len());
                for (&e, op) in asm.operand_exprs.iter().zip(&asm.block.operands) {
                    // TODO: a copy on each edge, as `walk_inline_asm` makes one.
                    if self.needs_aligned_copy(e, op) {
                        return Err(WalkError::UnsupportedExpr {
                            id: e,
                            kind: "an operand of `asm goto` that is less aligned than its type",
                        });
                    }
                    args.push(self.walk_expr_rvalue(b, e)?);
                }
                let fall = b.new_block();
                let mut targets = alloc::vec::Vec::with_capacity(1 + asm.labels.len());
                let mut exits = alloc::vec::Vec::new();
                targets.push(fall);
                for (i, &l) in asm.labels.iter().enumerate() {
                    let depth = self.label_depth(l);
                    if asm.cleanups[i].is_empty() && !self.leaves_anything(depth) {
                        targets.push(self.block_for_label(b, l));
                    } else {
                        let (exit, new) = self.cleanup_exit(b, l, depth, &asm.cleanups[i]);
                        targets.push(exit);
                        if new {
                            exits.push((exit, i, depth, l));
                        }
                    }
                }
                b.asm_goto(alloc::boxed::Box::new(asm.block), args, targets);
                for (exit, i, depth, l) in exits {
                    self.fill_cleanup_exit(b, exit, l, depth, &asm.cleanups[i])?;
                }
                b.switch_to(fall);
                Ok(false)
            }
            Stmt::Goto(label) => {
                let target = self.block_for_label(b, *label);
                let depth = self.label_depth(*label);
                self.leave_scopes(b, depth, false);
                b.jmp(target);
                Ok(true)
            }
            Stmt::GotoIndirect(target) => {
                let v = self.walk_expr_rvalue(b, *target)?;
                self.goto_indirect(b, v);
                Ok(true)
            }
            Stmt::CleanupJump { cleanups, jump } => match *self.ast.stmt(*jump) {
                Stmt::Goto(label) => {
                    let depth = self.label_depth(label);
                    let (exit, new) = self.cleanup_exit(b, label, depth, cleanups);
                    b.jmp(exit);
                    if new {
                        self.fill_cleanup_exit(b, exit, label, depth, cleanups)?;
                    }
                    Ok(true)
                }
                Stmt::GotoIndirect(t) => {
                    let v = self.walk_expr_rvalue(b, t)?;
                    for &c in cleanups {
                        self.walk_stmt(b, c)?;
                    }
                    self.goto_indirect(b, v);
                    Ok(true)
                }
                // The returns running one cleanup list from the same scopes
                // share one exit, which runs the calls and returns the
                // temporary each of them assigned.
                Stmt::Return(_) => {
                    let (exit, new) = self.cleanup_exit(b, RETURN_EXIT, 0, cleanups);
                    b.jmp(exit);
                    if new {
                        b.switch_to(exit);
                        for &c in cleanups {
                            self.walk_stmt(b, c)?;
                        }
                        self.walk_stmt(b, *jump)?;
                    }
                    Ok(true)
                }
                _ => Err(WalkError::InvalidStmt {
                    id,
                    kind: "CleanupJump",
                }),
            },
            Stmt::Labeled { label, body } => {
                let label_blk = self.block_for_label(b, *label);
                // A forward `goto` may have created the block in another region.
                b.place_in_current_seh_scope(label_blk);
                // C99 6.8.1: a labeled statement is reachable by
                // fall-through and by any matching goto. An open block
                // is spliced in; a closed one has already recorded its
                // predecessors through their jumps.
                if b.is_block_open() {
                    b.jmp(label_blk);
                }
                b.switch_to(label_blk);
                let body_id = *body;
                self.walk_stmt(b, body_id)
            }
            Stmt::Switch { disc, body } => self.walk_switch(b, *disc, *body),
            // A case or default marker jumps to the block the
            // case-collection pass reserved for it, so both the
            // dispatcher and a fall-through reach it. Outside any switch
            // it is a transparent wrapper around its body.
            Stmt::Case { val, body, .. } => {
                let val = *val;
                let body_id = *body;
                let blk = self.switch_dispatch.last().and_then(|d| {
                    d.block_of.get(&val).copied().or_else(|| {
                        d.ranges
                            .iter()
                            .find(|(lo, _, _)| *lo == val)
                            .map(|&(_, _, b)| b)
                    })
                });
                self.walk_case_marker(b, blk, body_id)
            }
            Stmt::Default { body } => {
                let body_id = *body;
                let blk = self.switch_dispatch.last().and_then(|d| d.default);
                self.walk_case_marker(b, blk, body_id)
            }
            Stmt::Decl(d) => {
                let decl_id = *d;
                self.walk_decl(b, decl_id)?;
                Ok(false)
            }
            // C99 6.2.4p2: the stack pointer is saved on entry to a
            // VLA-declaring block and restored on exit, once per
            // iteration for a loop body.
            Stmt::VlaScopeEnter { save_slot } => {
                let slot = *save_slot;
                let top = b.intrinsic(Intrinsic::AllocaSave as i64, alloc::vec::Vec::new());
                b.store_local(slot, top, StoreKind::I64);
                self.scopes.push(OpenScope {
                    id,
                    ends: &[],
                    vla_save: Some(slot),
                });
                Ok(false)
            }
            Stmt::VlaScopeExit { save_slot } => {
                let saved = b.load_local(*save_slot, LoadKind::I64);
                b.intrinsic(Intrinsic::AllocaRestore as i64, alloc::vec![saved]);
                Ok(false)
            }
            // C99 6.2.4p2: reaching the end of the block ends the
            // lifetime of every object it declared, whatever their
            // addresses reached.
            Stmt::ScopeEnd(slots) => {
                for &slot in slots.iter() {
                    b.lifetime_end(slot);
                }
                Ok(false)
            }
        }
    }

    /// Enter the block the case-collection pass reserved for a `case` or
    /// `default` marker, if the marker sits inside a switch, and walk the
    /// statement it labels.
    fn walk_case_marker(
        &mut self,
        b: &mut SsaBuilder,
        blk: Option<BlockId>,
        body: StmtId,
    ) -> Result<bool, WalkError> {
        if let Some(blk) = blk
            && b.current_block() != Some(blk)
        {
            if b.is_block_open() {
                b.jmp(blk);
            }
            b.switch_to(blk);
        }
        self.walk_stmt(b, body)
    }

    /// Allocate or reuse the SSA block reserved for the given AST
    /// label id. Goto's forward reference and the matching Labeled
    /// stmt both look up through this so they share the same block.
    pub(super) fn block_for_label(&mut self, b: &mut SsaBuilder, label: LabelId) -> BlockId {
        if let Some(blk) = self.label_blocks[label as usize] {
            return blk;
        }
        let blk = b.new_block();
        self.label_blocks[label as usize] = Some(blk);
        blk
    }

    /// Emit a jump-table dispatcher for a dense case list: a bias
    /// subtract, an unsigned bounds check branching to `deflt`, and a
    /// `Terminator::JumpTable` indexed by the biased discriminant.
    /// False, with the cursor untouched, when the case set is too small
    /// or too sparse for one. `cases` is sorted at the promoted
    /// controlling type, so consecutive entries differ by their true
    /// unsigned distance whatever the signedness.
    fn emit_switch_table(
        &mut self,
        b: &mut SsaBuilder,
        disc: ValueId,
        cases: &[(i64, BlockId)],
        deflt: BlockId,
    ) -> bool {
        const MIN_CASES: usize = 8;
        if cases.len() < MIN_CASES {
            return false;
        }
        let lo = cases[0].0;
        let hi = cases[cases.len() - 1].0;
        // Exact unsigned span; wrapping covers the full i64 label
        // domain (hi >= lo in the sort order, so the difference is
        // < 2^64 and the wrapped subtraction is exact).
        let span = (hi as u64).wrapping_sub(lo as u64);
        // Density gate: at least half the table slots hold a real
        // case. The bound also caps the table at 2 * cases entries.
        if span >= 2 * cases.len() as u64 {
            return false;
        }
        let mut targets = alloc::vec![deflt; span as usize + 1];
        for &(v, blk) in cases {
            targets[(v as u64).wrapping_sub(lo as u64) as usize] = blk;
        }
        // idx = disc - lo; the wrapped 64-bit subtraction with the
        // unsigned bound accepts exactly disc in [lo, hi] for every
        // promoted width (the discriminant is already sign- or
        // zero-extended to the same domain as the labels).
        let idx = if lo != 0 {
            b.binop_imm(BinOp::Sub, disc, lo)
        } else {
            disc
        };
        let inb = b.binop_imm(BinOp::Ult, idx, span as i64 + 1);
        let dispatch = b.new_block();
        b.branch_zero(inb, deflt, dispatch);
        b.switch_to(dispatch);
        b.jump_table(idx, targets);
        true
    }

    /// Compact bit-test dispatcher for switches with at most three distinct
    /// non-default targets spanning fewer than 64 values (`active >= distinct + 2`):
    /// one unsigned range check plus `(mask >> idx) & 1` per multi-case group.
    fn emit_switch_bit_test(
        &mut self,
        b: &mut SsaBuilder,
        disc: ValueId,
        cases: &[(i64, BlockId)],
        deflt: BlockId,
    ) -> bool {
        let active: alloc::vec::Vec<(i64, BlockId)> = cases
            .iter()
            .copied()
            .filter(|&(_, blk)| blk != deflt)
            .collect();
        if active.len() < 3 {
            return false;
        }
        let lo = active[0].0;
        let hi = active[active.len() - 1].0;
        let span = (hi as u64).wrapping_sub(lo as u64);
        if span >= 64 {
            return false;
        }
        let mut groups: alloc::vec::Vec<(BlockId, u64)> = alloc::vec::Vec::new();
        for &(val, blk) in &active {
            let bit = 1u64 << (val as u64).wrapping_sub(lo as u64);
            if let Some(entry) = groups.iter_mut().find(|(t, _)| *t == blk) {
                entry.1 |= bit;
            } else {
                if groups.len() >= 3 {
                    return false;
                }
                groups.push((blk, bit));
            }
        }
        if active.len() < groups.len() + 2 {
            return false;
        }
        groups.sort_by_key(|&(_, mask)| core::cmp::Reverse(mask.count_ones()));
        let idx = if lo != 0 {
            b.binop_imm(BinOp::Sub, disc, lo)
        } else {
            disc
        };
        let inb = b.binop_imm(BinOp::Ult, idx, span as i64 + 1);
        let check = b.new_block();
        b.branch_zero(inb, deflt, check);
        b.switch_to(check);
        for (i, &(tgt, mask)) in groups.iter().enumerate() {
            let miss = if i + 1 < groups.len() {
                b.new_block()
            } else {
                deflt
            };
            let hit = if mask.count_ones() == 1 {
                b.binop_imm(BinOp::Eq, idx, mask.trailing_zeros() as i64)
            } else {
                let m = b.imm(mask as i64);
                let shifted = b.binop(BinOp::Shru, m, idx);
                b.binop_imm(BinOp::And, shifted, 1)
            };
            b.branch_nonzero(hit, tgt, miss);
            if i + 1 < groups.len() {
                b.switch_to(miss);
            }
        }
        true
    }

    /// Emit a balanced binary search over a sorted, distinct case list
    /// as the switch dispatcher, closing the block it entered open.
    /// Internal nodes branch on `lt_op`; a leaf tests equality and falls
    /// to `deflt`.
    fn emit_switch_search(
        &mut self,
        b: &mut SsaBuilder,
        disc: ValueId,
        cases: &[(i64, BlockId)],
        lt_op: BinOp,
        deflt: BlockId,
    ) {
        if self.emit_switch_bit_test(b, disc, cases, deflt) {
            return;
        }
        match cases {
            [] => b.jmp(deflt),
            [(val, blk)] => {
                let eq = b.binop_imm(BinOp::Eq, disc, *val);
                b.branch_nonzero(eq, *blk, deflt);
            }
            _ => {
                let mid = cases.len() / 2;
                let pivot = cases[mid].0;
                let lt = b.binop_imm(lt_op, disc, pivot);
                let left = b.new_block();
                let ge = b.new_block();
                b.branch_nonzero(lt, left, ge);
                b.switch_to(left);
                self.emit_switch_search(b, disc, &cases[..mid], lt_op, deflt);
                b.switch_to(ge);
                self.emit_switch_search(b, disc, &cases[mid..], lt_op, deflt);
            }
        }
    }

    /// The dispatcher over a 128-bit controlling value `d`, whose labels
    /// compare with all 128 bits (C99 6.8.4.2p5). A range is two 128-bit
    /// comparisons; the single values sharing a high half are dispatched
    /// on the low half, unsigned, once the high half matched.
    fn emit_switch_dispatch_128(
        &mut self,
        b: &mut SsaBuilder,
        d: Halves,
        labels: &SwitchLabels,
        ge_op: BinOp,
        le_op: BinOp,
        deflt: BlockId,
    ) {
        let halves = |b: &mut SsaBuilder, v: i128| (b.imm(v as i64), b.imm((v >> 64) as i64));
        for &(lo, hi, blk) in &labels.ranges {
            let lo = halves(b, lo);
            let ge_lo = Self::int128_cmp(b, ge_op, d, lo);
            let hi_chk = b.new_block();
            let next = b.new_block();
            b.branch_nonzero(ge_lo, hi_chk, next);
            b.switch_to(hi_chk);
            let hi = halves(b, hi);
            let le_hi = Self::int128_cmp(b, le_op, d, hi);
            b.branch_nonzero(le_hi, blk, next);
            b.switch_to(next);
        }
        let mut sorted = labels.cases.clone();
        sorted.sort_by_key(|&(v, _)| ((v >> 64) as i64, v as u64));
        for group in sorted.chunk_by(|x, y| x.0 >> 64 == y.0 >> 64) {
            let low: alloc::vec::Vec<(i64, BlockId)> =
                group.iter().map(|&(v, blk)| (v as i64, blk)).collect();
            let high_eq = b.binop_imm(BinOp::Eq, d.1, (group[0].0 >> 64) as i64);
            let hit = b.new_block();
            let next = b.new_block();
            b.branch_nonzero(high_eq, hit, next);
            b.switch_to(hit);
            if !self.emit_switch_bit_test(b, d.0, &low, deflt)
                && (!self.jump_tables || !self.emit_switch_table(b, d.0, &low, deflt))
            {
                self.emit_switch_search(b, d.0, &low, BinOp::Ult, deflt);
            }
            b.switch_to(next);
        }
        b.jmp(deflt);
    }

    /// Reserve a block for every `case` value and for `default`,
    /// descending into nested statements but not into a nested switch,
    /// whose labels belong to it (C99 6.8.4.2).
    fn collect_switch_cases(
        &mut self,
        b: &mut SsaBuilder,
        stmt_id: StmtId,
        labels: &mut SwitchLabels,
    ) {
        self.collect_switch_cases_shared(b, stmt_id, labels, None);
    }

    fn collect_switch_cases_shared(
        &mut self,
        b: &mut SsaBuilder,
        stmt_id: StmtId,
        labels: &mut SwitchLabels,
        shared: Option<BlockId>,
    ) -> Option<BlockId> {
        match self.ast.stmt(stmt_id) {
            Stmt::Case { val, hi, body } => {
                let val = *val;
                let hi = *hi;
                let body = *body;
                // A range `case lo ... hi` reserves one block, looked up
                // by `lo`, and dispatches through an explicit `lo <=
                // disc <= hi` test, so a range spanning millions of
                // values needs no per-value expansion. Stacked labels
                // (nested or separated by an empty body) share one block.
                let blk = shared.unwrap_or_else(|| b.new_block());
                if val != hi {
                    labels.ranges.push((val, hi, blk));
                } else if let crate::hash::Entry::Vacant(e) = labels.block_of.entry(val) {
                    e.insert(blk);
                    labels.cases.push((val, blk));
                }
                if matches!(self.ast.stmt(body), Stmt::Compound(items) if items.is_empty()) {
                    return Some(blk);
                }
                self.collect_switch_cases_shared(b, body, labels, Some(blk))
            }
            Stmt::Default { body } => {
                let body = *body;
                let blk = match labels.default {
                    Some(existing) => existing,
                    None => {
                        let blk = shared.unwrap_or_else(|| b.new_block());
                        labels.default = Some(blk);
                        blk
                    }
                };
                if matches!(self.ast.stmt(body), Stmt::Compound(items) if items.is_empty()) {
                    return Some(blk);
                }
                self.collect_switch_cases_shared(b, body, labels, Some(blk))
            }
            Stmt::Compound(items) => {
                let items = items.clone();
                let mut carry = None;
                for s in items {
                    carry = self.collect_switch_cases_shared(b, s, labels, carry);
                }
                None
            }
            Stmt::If { then_s, else_s, .. } => {
                let then_s = *then_s;
                let else_s = *else_s;
                self.collect_switch_cases_shared(b, then_s, labels, None);
                if let Some(e) = else_s {
                    self.collect_switch_cases_shared(b, e, labels, None);
                }
                None
            }
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::For { body, .. }
            | Stmt::Labeled { body, .. } => {
                let body = *body;
                self.collect_switch_cases_shared(b, body, labels, None);
                None
            }
            // A nested switch owns its own case labels; every other
            // statement carries none.
            _ => None,
        }
    }

    /// Lower a GNU C statement expression `({ ... })`. The items walk as
    /// `Stmt::Compound` does, but the value of the final
    /// expression-statement is the construct's value; a non-expression
    /// tail makes it void, lowered as an immediate 0. A label wrapping
    /// the final statement is entered before the value is computed, so
    /// the value is defined on every path into the label. `block` is the
    /// enclosed compound, or the bare statement for a single item.
    pub(super) fn walk_stmt_expr(
        &mut self,
        b: &mut SsaBuilder,
        block: StmtId,
        value_item: u32,
    ) -> Result<ValueId, WalkError> {
        let depth = self.scopes.len();
        let items: alloc::vec::Vec<StmtId> = match self.ast.stmt(block) {
            Stmt::Compound(items) => {
                if let Some(scope) = self.block_scope(block, items) {
                    self.scopes.push(scope);
                }
                items.clone()
            }
            _ => alloc::vec![block],
        };
        let value = self.walk_stmt_expr_items(b, items, value_item);
        self.scopes.truncate(depth);
        value
    }

    fn walk_stmt_expr_items(
        &mut self,
        b: &mut SsaBuilder,
        items: alloc::vec::Vec<StmtId>,
        value_item: u32,
    ) -> Result<ValueId, WalkError> {
        let mut result: Option<ValueId> = None;
        for (i, item) in items.into_iter().enumerate() {
            if !b.is_block_open() {
                let dead = b.new_block();
                b.switch_to(dead);
            }
            let mut s = item;
            // The scope-exit statements after it are walked for
            // effect only, which is C's scope-exit order.
            let carries_value = i as u32 == value_item;
            if carries_value {
                while let Stmt::Labeled { label, body } = self.ast.stmt(s) {
                    let (label, body) = (*label, *body);
                    let label_blk = self.block_for_label(b, label);
                    if b.is_block_open() {
                        b.jmp(label_blk);
                    }
                    b.switch_to(label_blk);
                    s = body;
                }
            }
            if let Stmt::Expr(e) = self.ast.stmt(s) {
                let e = *e;
                let v = self.walk_expr_rvalue(b, e)?;
                if carries_value {
                    // A value the item left in a closed block
                    // (a noreturn call) is unreachable; the
                    // placeholder below stands for it.
                    result = b.is_block_open().then_some(v);
                }
            } else {
                let _ = self.walk_stmt(b, s)?;
            }
        }
        // A final statement that transfers control out of the
        // expression leaves its value unreachable. A caller assumes an
        // rvalue leaves an open block, so a fresh block and a
        // placeholder keep the SSA well formed for the unreachable
        // prune to drop.
        if !b.is_block_open() {
            let dead = b.new_block();
            b.switch_to(dead);
            return Ok(b.imm(0));
        }
        match result {
            Some(v) => Ok(v),
            None => Ok(b.imm(0)),
        }
    }

    /// Whether the subtree defines a label reachable from outside it:
    /// a `goto` target anywhere within, or a `case` / `default`
    /// belonging to an enclosing `switch`. A constant-condition `if`
    /// may drop its dead branch only when the branch defines none,
    /// since the jump would otherwise have no block to reach. A
    /// `switch` wholly inside the branch owns its own case labels.
    fn stmt_defines_label(&self, id: StmtId) -> bool {
        self.stmt_defines_external_label(id, false)
    }

    fn stmt_defines_external_label(&self, id: StmtId, cases_owned: bool) -> bool {
        match self.ast.stmt(id) {
            Stmt::Labeled { .. } => true,
            Stmt::Case { body, .. } | Stmt::Default { body } => {
                !cases_owned || self.stmt_defines_external_label(*body, cases_owned)
            }
            Stmt::Compound(items) => items
                .iter()
                .any(|s| self.stmt_defines_external_label(*s, cases_owned)),
            Stmt::If { then_s, else_s, .. } => {
                self.stmt_defines_external_label(*then_s, cases_owned)
                    || else_s.is_some_and(|e| self.stmt_defines_external_label(e, cases_owned))
            }
            Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::For { body, .. } => {
                self.stmt_defines_external_label(*body, cases_owned)
            }
            Stmt::Switch { body, .. } => self.stmt_defines_external_label(*body, true),
            _ => false,
        }
    }

    /// Close the block with a return that names no operand: no value in a
    /// `void` function (C99 6.8.6.4p1) and in one returning an aggregate,
    /// whose operand is the address of the returned object and there is
    /// none; 0 in `main` (C99 5.1.2.2.3) and in any other value-returning
    /// function, whose value C99 6.9.1p12 leaves undefined.
    pub(super) fn return_without_value(&self, b: &mut SsaBuilder) {
        if self.returns_no_value || self.ret_in_regs || self.ret_indirect {
            self.leave_scopes(b, 0, true);
            b.return_none();
        } else {
            let zero = b.imm(0);
            self.return_value(b, zero);
        }
    }

    /// A computed `goto` to `v`. Whichever label whose address is taken it
    /// names, the jump leaves the scopes none is in.
    fn goto_indirect(&self, b: &mut SsaBuilder, v: ValueId) {
        let depth = self
            .ast
            .label_addrs
            .iter()
            .map(|&l| self.label_depth(l))
            .max()
            .unwrap_or(self.scopes.len());
        self.leave_scopes(b, depth, false);
        b.goto_indirect(v);
    }

    /// Return `v`, ending every open scope; the frame's teardown frees VLAs.
    fn return_value(&self, b: &mut SsaBuilder, v: ValueId) {
        self.leave_scopes(b, 0, true);
        b.return_(v);
    }

    /// The exit block the jumps to `label` leaving the scopes above `depth`
    /// and running `cleanups` share; true when new and still to be filled.
    fn cleanup_exit(
        &mut self,
        b: &mut SsaBuilder,
        label: LabelId,
        depth: usize,
        cleanups: &[StmtId],
    ) -> (BlockId, bool) {
        let left = self.scopes[depth.min(self.scopes.len())..]
            .iter()
            .map(|s| s.id)
            .collect();
        let key = (label, left, cleanups.to_vec());
        if let Some(&exit) = self.cleanup_exits.get(&key) {
            return (exit, false);
        }
        let exit = b.new_block();
        self.cleanup_exits.insert(key, exit);
        (exit, true)
    }

    fn fill_cleanup_exit(
        &mut self,
        b: &mut SsaBuilder,
        exit: BlockId,
        label: LabelId,
        depth: usize,
        cleanups: &[StmtId],
    ) -> Result<(), WalkError> {
        b.switch_to(exit);
        for &c in cleanups {
            self.walk_stmt(b, c)?;
        }
        self.leave_scopes(b, depth, false);
        let target = self.block_for_label(b, label);
        b.jmp(target);
        Ok(())
    }

    /// Whether leaving the scopes above `depth` emits anything.
    fn leaves_anything(&self, depth: usize) -> bool {
        self.scopes[depth.min(self.scopes.len())..]
            .iter()
            .any(|s| !s.ends.is_empty() || s.vla_save.is_some())
    }

    /// End the result temporaries of the calls walked since `mark`, whose
    /// full expression the walk has just completed (C17 6.2.4p8).
    pub(super) fn end_call_temps(&mut self, b: &mut SsaBuilder, mark: usize) {
        for slot in self.call_temps.drain(mark..) {
            if b.is_block_open() {
                b.lifetime_end(slot);
            }
        }
    }

    /// Leave the scopes above `depth`: end their lifetimes and, unless
    /// `returning`, restore sp from the outermost VLA scope left.
    pub(super) fn leave_scopes(&self, b: &mut SsaBuilder, depth: usize, returning: bool) {
        let left = &self.scopes[depth.min(self.scopes.len())..];
        for scope in left.iter().rev() {
            for &slot in scope.ends {
                b.lifetime_end(slot);
            }
        }
        if !returning && let Some(save) = left.iter().find_map(|s| s.vla_save) {
            let saved = b.load_local(save, LoadKind::I64);
            b.intrinsic(Intrinsic::AllocaRestore as i64, alloc::vec![saved]);
        }
    }

    /// The scope block `id` opens, when its last item is a `Stmt::ScopeEnd`.
    fn block_scope(&self, id: StmtId, items: &'a [StmtId]) -> Option<OpenScope<'a>> {
        let last = items.last()?;
        match self.ast.stmt(*last) {
            Stmt::ScopeEnd(slots) => Some(OpenScope {
                id,
                ends: slots,
                vla_save: None,
            }),
            _ => None,
        }
    }

    /// The depth of `scopes` also enclosing `label`; all of it for a label
    /// with no chain.
    fn label_depth(&self, label: LabelId) -> usize {
        let Some(Some(chain)) = self.label_scopes.get(label as usize) else {
            return self.scopes.len();
        };
        self.scopes
            .iter()
            .zip(chain)
            .take_while(|(s, c)| s.id == **c)
            .count()
    }

    /// Per label, the ids `scopes` holds where the walk reaches it.
    pub(super) fn label_scope_chains(
        &self,
        root: StmtId,
    ) -> alloc::vec::Vec<Option<alloc::vec::Vec<StmtId>>> {
        let mut out = alloc::vec![None; self.label_blocks.len()];
        self.collect_label_scopes(root, &mut alloc::vec::Vec::new(), &mut out);
        out
    }

    fn collect_label_scopes(
        &self,
        id: StmtId,
        chain: &mut alloc::vec::Vec<StmtId>,
        out: &mut alloc::vec::Vec<Option<alloc::vec::Vec<StmtId>>>,
    ) {
        match self.ast.stmt(id) {
            Stmt::Compound(items) => {
                let depth = chain.len();
                if self.block_scope(id, items).is_some() {
                    chain.push(id);
                }
                for s in items {
                    if matches!(self.ast.stmt(*s), Stmt::VlaScopeEnter { .. }) {
                        chain.push(*s);
                    }
                    self.collect_label_scopes(*s, chain, out);
                }
                chain.truncate(depth);
            }
            Stmt::Labeled { label, body } => {
                if let Some(slot) = out.get_mut(*label as usize) {
                    *slot = Some(chain.clone());
                }
                self.collect_label_scopes(*body, chain, out);
            }
            Stmt::If { then_s, else_s, .. } => {
                self.collect_label_scopes(*then_s, chain, out);
                if let Some(e) = else_s {
                    self.collect_label_scopes(*e, chain, out);
                }
            }
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::For { body, .. }
            | Stmt::Switch { body, .. }
            | Stmt::Case { body, .. }
            | Stmt::Default { body } => self.collect_label_scopes(*body, chain, out),
            // A `__finally` block is a funclet of its own, with its labels.
            Stmt::SehTry { body, handler, .. } => {
                self.collect_label_scopes(*body, chain, out);
                if let crate::c5::ast::SehHandler::Except { body, .. } = handler {
                    self.collect_label_scopes(*body, chain, out);
                }
            }
            _ => {}
        }
    }

    /// C99 6.8.6.4: return the operand, converted as if by assignment to the
    /// function's return type.
    pub(super) fn walk_return(&mut self, b: &mut SsaBuilder, e: ExprId) -> Result<bool, WalkError> {
        // C99 6.8.6.4p1: a `void` function evaluates the operand for its
        // effects alone.
        if is_void_ty(self.scalar_return_ty) {
            let _ = self.walk_expr_rvalue(b, e)?;
            self.return_without_value(b);
            return Ok(true);
        }
        if self.sve_kind(self.scalar_return_ty).is_some() {
            let v = self.walk_sve_value(b, e)?;
            self.return_value(b, v);
            return Ok(true);
        }
        // C99 6.8.6.4p3: the operand converts as if by assignment. A
        // scalar returned through the 128-bit integer carrier is a
        // value, not an address, so widen it into a 16-byte object
        // first -- the aggregate paths below read an address.
        let widened =
            if self.is_int128_value_ty(self.scalar_return_ty) && !self.expr_is_int128_value(e) {
                let pair = self.int128_operand(b, e)?;
                Some(self.int128_materialize(b, pair))
            } else if self.ret_in_regs && is_long_double_scalar(self.scalar_return_ty) {
                // A `long double` returned as its image.
                Some(self.walk_copy_operand(b, e)?)
            } else {
                None
            };
        if self.ret_in_regs || self.ret_indirect {
            // C99 6.8.6.4 with a host-ABI struct return: the value is
            // the struct's address, which the codegen scatters into the
            // result registers or copies through the indirect-result
            // pointer.
            let v = match widened {
                Some(addr) => addr,
                None => self.walk_copy_operand(b, e)?,
            };
            self.return_value(b, v);
            return Ok(true);
        }
        if self.returns_struct {
            // Under the c5 out-pointer convention the callee holds the
            // caller's result-temp address in slot 2. `return s;` copies
            // the struct into it and returns it, so the call site has a
            // stable value to chain from.
            let ptr_load = if self.target.ptr_width_bytes() == 4 {
                LoadKind::U32
            } else {
                LoadKind::I64
            };
            let out_ptr = b.load_local(2, ptr_load);
            let src = match widened {
                Some(addr) => addr,
                None => self.walk_copy_operand(b, e)?,
            };
            if self.return_struct_size > 0 {
                // The out-pointer is the caller's result temp, so
                // only the returned type's own alignment holds.
                let align = if is_long_double_scalar(self.scalar_return_ty) {
                    self.target.long_double().align() as u32
                } else {
                    match widened {
                        Some(_) => self.struct_align(self.scalar_return_ty),
                        None => expr_ty(self.ast.expr(e))
                            .map(|t| self.struct_align(t))
                            .unwrap_or(1),
                    }
                };
                if self.expr_is_volatile(e) {
                    let size = self.return_struct_size;
                    seg_copy_bytes(
                        b,
                        out_ptr,
                        AsmSeg::None,
                        src,
                        AsmSeg::None,
                        size,
                        align,
                        true,
                        false,
                    );
                } else {
                    b.mcpy(out_ptr, src, self.return_struct_size, align);
                }
            }
            self.return_value(b, out_ptr);
            return Ok(true);
        }
        let mut v = self.walk_copy_operand(b, e)?;
        // C99 6.8.6.4 / 6.3.1.1: the value is converted to the declared
        // return type. A body evaluated in 64-bit registers can leave
        // bits set above the type width, so a narrow integer return is
        // extended to its declared width here; the bits above the width
        // are no part of the result, and
        // `drop_redundant_extend::compute_high_observed` drops the
        // extension when that is all it produces. `_Bool` is excluded,
        // 6.3.1.2 having normalized it to 0/1.
        let stripped = strip_unsigned(self.scalar_return_ty);
        let rs = type_size_bytes(self.scalar_return_ty, self.target);
        if !is_floating_scalar(self.scalar_return_ty)
            && !is_pointer_ty(self.scalar_return_ty)
            && stripped != Ty::Bool as i64
            && (rs == 1 || rs == 2 || rs == 4)
        {
            let unsigned = is_unsigned_ty(self.scalar_return_ty);
            let bits = 64i64 - (rs as i64) * 8;
            let mask: i64 = match rs {
                1 => 0xff,
                2 => 0xffff,
                _ => 0xffff_ffff,
            };
            if let Some(k) = b.peek_imm(v) {
                // A constant is its own narrowing: fold it, and leave
                // the value untouched when it already fits the type.
                let narrowed = if unsigned {
                    k & mask
                } else {
                    (k << bits) >> bits
                };
                if narrowed != k {
                    v = b.imm(narrowed);
                }
            } else if unsigned {
                v = b.binop_imm(BinOp::And, v, mask);
            } else {
                v = b.extend(v, super::types::sign_extend_kind(rs));
            }
        }
        self.return_value(b, v);
        Ok(true)
    }

    /// C99 6.8.2: a block's items in source order. A statement that closed the
    /// current block leaves the rest of the block unreachable.
    pub(super) fn walk_compound(
        &mut self,
        b: &mut SsaBuilder,
        items: &'a [StmtId],
    ) -> Result<bool, WalkError> {
        for s in items {
            // A previous item closed the block. A `Stmt::Labeled`
            // resumes at its own label block, so an earlier
            // `goto label`, `case` or `default` lands somewhere
            // walkable; other dead code walks into a fresh
            // synthetic block the prune removes later.
            if !b.is_block_open()
                && !matches!(
                    self.ast.stmt(*s),
                    Stmt::Labeled { .. } | Stmt::Case { .. } | Stmt::Default { .. },
                )
            {
                let dead = b.new_block();
                b.switch_to(dead);
            }
            if self.walk_stmt(b, *s)? {
                continue;
            }
        }
        Ok(!b.is_block_open())
    }

    /// C99 6.8.4.1 selection statement.
    pub(super) fn walk_if(
        &mut self,
        b: &mut SsaBuilder,
        cond: ExprId,
        then_s: StmtId,
        else_s: Option<StmtId>,
    ) -> Result<bool, WalkError> {
        // A constant controlling expression selects one branch at
        // translation time (C99 6.8.4.1), so the dead branch's side
        // effects and undefined-symbol references are never emitted --
        // unless it defines a label a goto or switch could target,
        // whose jump would then have no block to reach.
        if let Some(c) = self.const_fold_int(cond) {
            let dead = if c != 0 { else_s } else { Some(then_s) };
            if !dead.is_some_and(|s| self.stmt_defines_label(s)) {
                if c != 0 {
                    return self.walk_stmt(b, then_s);
                }
                return match else_s {
                    Some(else_id) => self.walk_stmt(b, else_id),
                    None => Ok(false),
                };
            }
        }
        let cond_v = self.walk_cond_value(b, cond)?;
        b.expect(self.expected_truth(cond));
        let then_blk = b.new_block();
        let after_blk = b.new_block();
        let else_blk = if else_s.is_some() {
            b.new_block()
        } else {
            after_blk
        };
        // C99 6.8.4.1: branch-when-zero to the else (or
        // after) block; fall through to then.
        b.branch_zero(cond_v, else_blk, then_blk);
        b.switch_to(then_blk);
        let then_id = then_s;
        let else_id = else_s;
        let then_terminated = self.walk_stmt(b, then_id)?;
        if !then_terminated {
            b.jmp(after_blk);
        }
        if let Some(else_id) = else_id {
            b.switch_to(else_blk);
            let else_terminated = self.walk_stmt(b, else_id)?;
            if !else_terminated {
                b.jmp(after_blk);
            }
        }
        b.switch_to(after_blk);
        Ok(false)
    }

    /// Walk a loop body in `body_blk`, with `break` leaving to `after`
    /// and `continue` entering `next` (C99 6.8.6.2 / 6.8.6.3). A body
    /// that does not terminate falls through to `next`. The caller
    /// switches to the block its own layout continues in.
    fn walk_loop_body(
        &mut self,
        b: &mut SsaBuilder,
        body_blk: BlockId,
        body: StmtId,
        next: BlockId,
        after: BlockId,
    ) -> Result<(), WalkError> {
        b.switch_to(body_blk);
        let depth = self.scopes.len();
        self.loop_ctx.push(LoopCtx {
            brk: after,
            cont: next,
            brk_depth: depth,
            cont_depth: depth,
        });
        let terminated = self.walk_stmt(b, body)?;
        self.loop_ctx.pop();
        if !terminated {
            b.jmp(next);
        }
        Ok(())
    }

    /// C99 6.8.5.1 `while` loop.
    pub(super) fn walk_while(
        &mut self,
        b: &mut SsaBuilder,
        cond: ExprId,
        body: StmtId,
    ) -> Result<bool, WalkError> {
        let header = b.new_block();
        let body_blk = b.new_block();
        let after = b.new_block();
        b.jmp(header);
        b.switch_to(header);
        self.stamp_expr(b, cond);
        let cond_v = self.walk_cond_value(b, cond)?;
        b.expect(self.expected_truth(cond));
        b.branch_zero(cond_v, after, body_blk);
        self.walk_loop_body(b, body_blk, body, header, after)?;
        b.switch_to(after);
        Ok(false)
    }

    /// Attribute what `e` emits to `e`'s own line: a loop's condition and
    /// step are walked apart from the statement that holds them.
    fn stamp_expr(&self, b: &mut SsaBuilder, e: ExprId) {
        if let Some(src) = self.ast.expr_src.get(e as usize) {
            b.set_src(src.inst_src());
        }
    }

    /// C99 6.8.5.2 `do` loop.
    pub(super) fn walk_do_while(
        &mut self,
        b: &mut SsaBuilder,
        body: StmtId,
        cond: ExprId,
    ) -> Result<bool, WalkError> {
        let body_blk = b.new_block();
        let cond_blk = b.new_block();
        let after = b.new_block();
        b.jmp(body_blk);
        self.walk_loop_body(b, body_blk, body, cond_blk, after)?;
        b.switch_to(cond_blk);
        self.stamp_expr(b, cond);
        let cond_v = self.walk_cond_value(b, cond)?;
        b.expect(self.expected_truth(cond));
        b.branch_nonzero(cond_v, body_blk, after);
        b.switch_to(after);
        Ok(false)
    }

    /// C99 6.8.5.3 `for` loop.
    pub(super) fn walk_for(
        &mut self,
        b: &mut SsaBuilder,
        init: Option<StmtId>,
        cond: Option<ExprId>,
        post: Option<ExprId>,
        body: StmtId,
    ) -> Result<bool, WalkError> {
        // C99 6.8.5.3: for-init is an expression or a declaration, and
        // runs once before the cond / body / post loop.
        if let Some(s) = init {
            let _ = self.walk_stmt(b, s)?;
        }
        let header = b.new_block();
        let post_blk = b.new_block();
        let body_blk = b.new_block();
        let after = b.new_block();
        b.jmp(header);
        b.switch_to(header);
        let cond_v = match cond {
            Some(c) => {
                self.stamp_expr(b, c);
                self.walk_cond_value(b, c)?
            }
            None => b.imm(1),
        };
        b.expect(cond.and_then(|c| self.expected_truth(c)));
        b.branch_zero(cond_v, after, body_blk);
        // C99 6.8.5.3 fixes the evaluation order (cond, body, post)
        // but leaves the layout open. Post is walked before the body so
        // the inst ordering matches what the call-fixup resolver
        // expects; each block's terminator routes execution in the C99
        // order either way.
        b.switch_to(post_blk);
        if let Some(p) = post {
            self.stamp_expr(b, p);
            let _ = self.walk_expr_rvalue(b, p)?;
        }
        b.jmp(header);
        self.walk_loop_body(b, body_blk, body, post_blk, after)?;
        b.switch_to(after);
        Ok(false)
    }

    /// C99 6.8.4.2 `switch`: the case dispatch and the body it jumps into.
    pub(super) fn walk_switch(
        &mut self,
        b: &mut SsaBuilder,
        disc: ExprId,
        body: StmtId,
    ) -> Result<bool, WalkError> {
        let disc_val = self.walk_expr_rvalue(b, disc)?;
        let body_id = body;
        let after_blk = b.new_block();

        // C99 6.8.4.2: a case label at any depth scopes to the nearest
        // switch, so a marker inside a nested loop is reachable from
        // this dispatcher.
        let mut labels = SwitchLabels::default();
        self.collect_switch_cases(b, body_id, &mut labels);
        let default_blk = labels.default;

        // The labels hold their values converted to the promoted type of
        // the controlling expression (C99 6.8.4.2p5), whose signedness
        // selects both the ordering and the comparison, so an unsigned
        // value with the high bit set still sorts correctly. A type
        // narrower than `int` promotes to `int`.
        let deflt = default_blk.unwrap_or(after_blk);
        let disc_ty = expr_ty(self.ast.expr(disc)).unwrap_or(Ty::Int as i64);
        let disc_unsigned = is_unsigned_ty(disc_ty) && type_size_bytes(disc_ty, self.target) >= 4;
        let (ge_op, le_op) = if disc_unsigned {
            (BinOp::Uge, BinOp::Ule)
        } else {
            (BinOp::Ge, BinOp::Le)
        };
        if self.expr_is_int128_value(disc) {
            let d = Self::int128_load_at(b, disc_val, false, self.int128_align(disc));
            self.emit_switch_dispatch_128(b, d, &labels, ge_op, le_op, deflt);
        } else {
            // A range case is dispatched by an explicit `lo <= disc <= hi`
            // test ahead of the single-value search.
            for &(lo, hi, blk) in &labels.ranges {
                let ge_lo = b.binop_imm(ge_op, disc_val, lo as i64);
                let hi_chk = b.new_block();
                let next = b.new_block();
                b.branch_nonzero(ge_lo, hi_chk, next);
                b.switch_to(hi_chk);
                let le_hi = b.binop_imm(le_op, disc_val, hi as i64);
                b.branch_nonzero(le_hi, blk, next);
                b.switch_to(next);
            }
            // A balanced binary search over the sorted, distinct values:
            // O(log n) branches against a compare chain's O(n).
            let mut sorted: alloc::vec::Vec<(i64, BlockId)> = labels
                .cases
                .iter()
                .map(|&(v, blk)| (v as i64, blk))
                .collect();
            if disc_unsigned {
                sorted.sort_by_key(|p| p.0 as u64);
            } else {
                sorted.sort_by_key(|p| p.0);
            }
            let lt_op = if disc_unsigned { BinOp::Ult } else { BinOp::Lt };
            if !self.emit_switch_bit_test(b, disc_val, &sorted, deflt)
                && (!self.jump_tables || !self.emit_switch_table(b, disc_val, &sorted, deflt))
            {
                self.emit_switch_search(b, disc_val, &sorted, lt_op, deflt);
            }
        }

        // Walk the body linearly. The opening block is reachable
        // only by a goto into the switch ahead of the first case
        // (C99 6.8.1); the dispatcher never targets it.
        let fallin = b.new_block();
        b.switch_to(fallin);

        // `break` leaves the switch; `continue` is invalid in a
        // bare switch, so propagate the enclosing loop's target.
        let depth = self.scopes.len();
        let (cont, cont_depth) = self
            .loop_ctx
            .last()
            .map_or((after_blk, depth), |c| (c.cont, c.cont_depth));
        self.loop_ctx.push(LoopCtx {
            brk: after_blk,
            cont,
            brk_depth: depth,
            cont_depth,
        });
        self.switch_dispatch.push(labels);
        let terminated = self.walk_stmt(b, body_id)?;
        self.switch_dispatch.pop();
        self.loop_ctx.pop();
        if !terminated {
            b.jmp(after_blk);
        }
        b.switch_to(after_blk);
        Ok(false)
    }
}
