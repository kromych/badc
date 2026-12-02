//! Statement lowering, defer unwinding, and control-flow graphs for C3 SSA IRgen.

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::ir::{
    AsmBlock, AsmConstraint, AsmOperand, AsmSeg, BinOp, BlockId, FpMask, InstSrc, LoadKind,
    StoreKind, ValueId,
};
use crate::c5::op::Intrinsic;

use super::abi::C3ReturnAbi;
use super::{ModuleIrGen, store_kind_for};
use crate::c3c::ast::DeferKind;
use crate::c3c::hir::{
    TypedCasePattern, TypedExpr, TypedFn, TypedStmt, TypedStmtKind, TypedSwitchCase,
};
use crate::c3c::types::TypeId;

#[derive(Debug, Clone)]
pub(crate) struct DeferItem {
    pub kind: DeferKind,
    pub body: TypedStmt,
}

#[derive(Debug, Clone)]
pub(crate) struct LoopBlockTarget {
    pub label_id: u32,
    pub break_bb: BlockId,
    pub continue_bb: Option<BlockId>,
    pub case_bbs: Vec<BlockId>,
    pub default_bb: Option<BlockId>,
    pub cur_case_idx: usize,
    pub defer_depth: usize,
}

pub(crate) struct FuncIrGen<'a, 'b> {
    pub(crate) m: &'a mut ModuleIrGen<'b>,
    pub(crate) f: &'a TypedFn,
    pub(crate) b: SsaBuilder,
    pub(crate) local_slots: Vec<i64>,
    pub(crate) ret_out_slot: Option<i64>,
    pub(crate) ret_abi: C3ReturnAbi,
    pub(crate) ret_ty: TypeId,
    pub(crate) defer_scopes: Vec<Vec<DeferItem>>,
    pub(crate) loop_targets: Vec<LoopBlockTarget>,
    pub(crate) terminated: bool,
}

impl<'a, 'b> FuncIrGen<'a, 'b> {
    pub(crate) fn emit_stmt_list(&mut self, stmts: &[TypedStmt]) {
        for s in stmts {
            if self.terminated {
                break;
            }
            self.emit_stmt(s);
        }
    }

    pub(crate) fn set_src_from_span(&mut self, span: crate::c3c::span::Span) {
        if span.start == 0 && span.end == 0 {
            return;
        }
        let file = self.f.source_file;
        if let Some((_, map)) = self.m.debug_sources.get(file as usize) {
            let lc = map.line_col(span.start);
            if lc.line > 0 {
                self.b.set_src(InstSrc {
                    line: lc.line,
                    file,
                    offset: span.start,
                });
            }
        }
    }

    pub(crate) fn emit_stmt(&mut self, stmt: &TypedStmt) {
        if self.terminated {
            return;
        }
        self.set_src_from_span(stmt.span);
        match &stmt.kind {
            TypedStmtKind::Nop => {}
            TypedStmtKind::Block(stmts) => {
                self.defer_scopes.push(Vec::new());
                self.emit_stmt_list(stmts);
                let defers = self.defer_scopes.pop().unwrap_or_default();
                if !self.terminated {
                    self.run_defer_list(&defers, DeferMode::Normal);
                }
            }
            TypedStmtKind::VarInit {
                local,
                init,
                zero_init,
            } => {
                let ty = self.f.locals[local.0 as usize].ty;
                let slot = self.local_slots[local.0 as usize];
                if let Some(expr) = init {
                    if self.m.typed.types.is_aggregate(ty) {
                        let dst = self.b.local_addr(slot);
                        if *zero_init {
                            let sz = self.m.typed.types.size_of(ty) as i64;
                            let al = self.m.typed.types.align_of(ty).max(1) as u32;
                            self.b.mzero(dst, sz, al);
                        }
                        self.emit_store_expr_to_addr(expr, dst, ty);
                    } else {
                        let v = self.emit_scalar_expr(expr);
                        let sk = store_kind_for(&self.m.typed.types, ty);
                        self.b.store_local(slot, v, sk);
                    }
                } else if *zero_init {
                    if self.m.typed.types.is_aggregate(ty) {
                        let dst = self.b.local_addr(slot);
                        let sz = self.m.typed.types.size_of(ty) as i64;
                        let al = self.m.typed.types.align_of(ty).max(1) as u32;
                        self.b.mzero(dst, sz, al);
                    } else {
                        let sk = store_kind_for(&self.m.typed.types, ty);
                        let zero = self.emit_zero_scalar(ty);
                        self.b.store_local(slot, zero, sk);
                    }
                }
            }
            TypedStmtKind::Expr(e) => {
                if self.m.typed.types.is_aggregate(e.ty) {
                    let _ = self.emit_aggregate_to_temp(e);
                } else {
                    let _ = self.emit_scalar_expr(e);
                }
            }
            TypedStmtKind::Return(opt_e) => self.emit_return(opt_e.as_ref()),
            TypedStmtKind::If {
                cond,
                then_br,
                else_br,
            } => self.emit_if(cond, then_br, else_br.as_deref()),
            TypedStmtKind::Loop {
                label_id,
                cond,
                step,
                body,
            } => self.emit_loop(*label_id, cond.as_ref(), step.as_ref(), body),
            TypedStmtKind::DoWhile {
                label_id,
                body,
                cond,
            } => self.emit_do_while(*label_id, body, cond.as_ref()),
            TypedStmtKind::Switch {
                label_id,
                expr,
                cases,
                default_idx,
            } => self.emit_switch(*label_id, expr.as_ref(), cases, *default_idx),
            TypedStmtKind::Break(lid) => {
                if let Some(t) = self.find_loop(*lid).cloned() {
                    self.run_defers_down_to(t.defer_depth, DeferMode::Normal);
                    if !self.terminated {
                        self.b.jmp(t.break_bb);
                        self.terminated = true;
                    }
                }
            }
            TypedStmtKind::Continue(lid) => {
                if let Some(t) = self.find_loop(*lid).cloned()
                    && let Some(cont_bb) = t.continue_bb
                {
                    self.run_defers_down_to(t.defer_depth, DeferMode::Normal);
                    if !self.terminated {
                        self.b.jmp(cont_bb);
                        self.terminated = true;
                    }
                }
            }
            TypedStmtKind::Nextcase {
                label_id,
                target_case,
            } => {
                if let Some(t) = self.find_loop(*label_id).cloned() {
                    let dst = match target_case {
                        Some(usize::MAX) => t.default_bb,
                        Some(idx) => t.case_bbs.get(*idx).copied(),
                        None => t.case_bbs.get(t.cur_case_idx + 1).copied(),
                    };
                    if let Some(bb) = dst {
                        self.run_defers_down_to(t.defer_depth, DeferMode::Normal);
                        if !self.terminated {
                            self.b.jmp(bb);
                            self.terminated = true;
                        }
                    }
                }
            }
            TypedStmtKind::Defer { kind, body } => {
                if let Some(top) = self.defer_scopes.last_mut() {
                    top.push(DeferItem {
                        kind: *kind,
                        body: (**body).clone(),
                    });
                }
            }
            TypedStmtKind::Assert { cond, msg } => {
                if self.m.runtime_checks {
                    let c = self.emit_scalar_expr(cond);
                    let ok_bb = self.b.new_block();
                    let fail_bb = self.b.new_block();
                    self.b.branch_nonzero(c, ok_bb, fail_bb);
                    self.b.switch_to(fail_bb);
                    let msg_off = self.m.intern_bytes(msg.as_bytes(), true);
                    let puts_bind = self.m.ensure_named_libc_binding(
                        "puts",
                        &[TypeId::CHAR_PTR],
                        TypeId::INT,
                        false,
                    );
                    let ptr = self.b.imm_data(msg_off);
                    self.b
                        .call_ext(puts_bind, alloc::vec![ptr], FpMask::EMPTY, false);
                    self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                    self.b.unreachable();
                    self.b.switch_to(ok_bb);
                }
            }
            TypedStmtKind::InlineAsm {
                template,
                outputs,
                inputs,
                clobber_memory,
            } => {
                let mut operands = Vec::with_capacity(outputs.len() + inputs.len());
                let mut args = Vec::with_capacity(outputs.len() + inputs.len());
                for (c, e) in outputs {
                    let is_rw = c.starts_with('+');
                    let early_clobber = c.contains('&');
                    let clean = c.trim_start_matches(['=', '+', '&']);
                    let constraint = parse_c3_asm_constraint(clean);
                    let addr = self.emit_lvalue_addr(e);
                    let width = self.m.typed.types.size_of(e.ty).clamp(1, 8) as u8;
                    operands.push(AsmOperand {
                        constraint,
                        is_output: true,
                        is_rw,
                        width,
                        seg: AsmSeg::None,
                        static_arg: false,
                        value: false,
                        volatile_object: false,
                        early_clobber,
                        fp_limit: 0,
                    });
                    args.push(addr);
                }
                for (c, e) in inputs {
                    let constraint = parse_c3_asm_constraint(c);
                    let val = if matches!(constraint, AsmConstraint::Mem | AsmConstraint::MemBase) {
                        self.emit_lvalue_addr(e)
                    } else {
                        self.emit_scalar_expr(e)
                    };
                    let width = self.m.typed.types.size_of(e.ty).clamp(1, 8) as u8;
                    operands.push(AsmOperand {
                        constraint,
                        is_output: false,
                        is_rw: false,
                        width,
                        seg: AsmSeg::None,
                        static_arg: false,
                        value: false,
                        volatile_object: false,
                        early_clobber: false,
                        fp_limit: 0,
                    });
                    args.push(val);
                }
                let block = AsmBlock {
                    template: template.clone(),
                    operands,
                    clobber_regs: 0,
                    clobber_fp_regs: 0,
                    clobber_memory: *clobber_memory,
                };
                self.b.inline_asm(Box::new(block), args);
            }
            TypedStmtKind::Trap => {
                self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                self.b.unreachable();
                self.terminated = true;
            }
        }
    }

    pub(crate) fn emit_return(&mut self, opt_e: Option<&TypedExpr>) {
        if self.ret_ty == TypeId::VOID {
            self.run_defers_down_to(0, DeferMode::ReturnOk);
            if !self.terminated {
                self.b.return_none();
                self.terminated = true;
            }
            return;
        }
        if !matches!(self.ret_abi, C3ReturnAbi::Scalar) {
            let sz = self.m.typed.types.size_of(self.ret_ty) as i64;
            let al = self.m.typed.types.align_of(self.ret_ty).max(1) as i64;
            let tmp_slot = self.b.alloc_synthetic_struct(sz.max(1), al);
            let tmp_addr = self.b.local_addr(tmp_slot);
            if let Some(e) = opt_e {
                self.emit_store_expr_to_addr(e, tmp_addr, self.ret_ty);
                if self.terminated {
                    return;
                }
                if self.m.typed.types.is_optional(self.ret_ty) {
                    let foff = self.m.typed.types.optional_fault_offset(self.ret_ty) as i64;
                    let faddr = self.b.binop_imm(BinOp::Add, tmp_addr, foff);
                    let fault = self.b.load(faddr, LoadKind::I64);
                    self.run_defers_for_fault_val(fault);
                } else {
                    self.run_defers_down_to(0, DeferMode::ReturnOk);
                }
            } else {
                if sz > 0 {
                    self.b.mzero(tmp_addr, sz, al as u32);
                }
                self.run_defers_down_to(0, DeferMode::ReturnOk);
            }
            if let Some(ro_slot) = self.ret_out_slot {
                let out_ptr = self.b.load_local(ro_slot, LoadKind::I64);
                if sz > 0 {
                    self.b.mcpy(out_ptr, tmp_addr, sz, al as u32);
                }
                self.b.return_(out_ptr);
            } else {
                self.b.return_(tmp_addr);
            }
            self.terminated = true;
            return;
        }
        let val = if let Some(e) = opt_e {
            self.emit_scalar_expr(e)
        } else {
            self.emit_zero_scalar(self.ret_ty)
        };
        if self.terminated {
            return;
        }
        // Save return value in a temp local across defers.
        let rslot = self.b.alloc_synthetic_local();
        let sk = store_kind_for(&self.m.typed.types, self.ret_ty);
        self.b.store_local(rslot, val, sk);
        if self.m.typed.types.is_optional(self.ret_ty) {
            self.run_defers_for_fault_val(val);
        } else {
            self.run_defers_down_to(0, DeferMode::ReturnOk);
        }
        let lk = super::load_kind_for(&self.m.typed.types, self.ret_ty);
        let rv = self.b.load_local(rslot, lk);
        let rv = if self.m.typed.types.float_bits(self.ret_ty) == Some(32) {
            self.b.mark_f32(rv)
        } else {
            rv
        };
        self.b.return_(rv);
        self.terminated = true;
    }

    pub(crate) fn emit_fault_return(&mut self, fault_val: ValueId) {
        let fslot = self.b.alloc_synthetic_local();
        self.b.store_local(fslot, fault_val, StoreKind::I64);
        self.run_defers_down_to(0, DeferMode::ReturnErr);
        let fv = self.b.load_local(fslot, LoadKind::I64);
        if !matches!(self.ret_abi, C3ReturnAbi::Scalar) {
            let sz = self.m.typed.types.size_of(self.ret_ty) as i64;
            let al = self.m.typed.types.align_of(self.ret_ty).max(1) as i64;
            let foff = self.m.typed.types.optional_fault_offset(self.ret_ty) as i64;
            if let Some(ro_slot) = self.ret_out_slot {
                let out_ptr = self.b.load_local(ro_slot, LoadKind::I64);
                let faddr = self.b.binop_imm(BinOp::Add, out_ptr, foff);
                self.b.store(faddr, fv, StoreKind::I64);
                self.b.return_(out_ptr);
            } else {
                let tmp_slot = self.b.alloc_synthetic_struct(sz.max(1), al);
                let tmp_addr = self.b.local_addr(tmp_slot);
                if sz > 0 {
                    self.b.mzero(tmp_addr, sz, al as u32);
                }
                let faddr = self.b.binop_imm(BinOp::Add, tmp_addr, foff);
                self.b.store(faddr, fv, StoreKind::I64);
                self.b.return_(tmp_addr);
            }
        } else {
            self.b.return_(fv);
        }
        self.terminated = true;
    }

    pub(crate) fn emit_default_return(&mut self) {
        self.run_defers_down_to(0, DeferMode::ReturnOk);
        if self.terminated {
            return;
        }
        if self.ret_ty == TypeId::VOID {
            self.b.return_none();
        } else if !matches!(self.ret_abi, C3ReturnAbi::Scalar) {
            let sz = self.m.typed.types.size_of(self.ret_ty) as i64;
            let al = self.m.typed.types.align_of(self.ret_ty).max(1) as i64;
            if let Some(ro_slot) = self.ret_out_slot {
                let out_ptr = self.b.load_local(ro_slot, LoadKind::I64);
                if sz > 0 {
                    self.b.mzero(out_ptr, sz, al as u32);
                }
                self.b.return_(out_ptr);
            } else {
                let tmp_slot = self.b.alloc_synthetic_struct(sz.max(1), al);
                let tmp_addr = self.b.local_addr(tmp_slot);
                if sz > 0 {
                    self.b.mzero(tmp_addr, sz, al as u32);
                }
                self.b.return_(tmp_addr);
            }
        } else {
            let z = self.emit_zero_scalar(self.ret_ty);
            self.b.return_(z);
        }
        self.terminated = true;
    }

    fn emit_if(&mut self, cond: &TypedExpr, then_br: &TypedStmt, else_br: Option<&TypedStmt>) {
        let c = self.emit_scalar_expr(cond);
        if self.terminated {
            return;
        }
        let then_bb = self.b.new_block();
        let else_bb = self.b.new_block();
        let merge_bb = self.b.new_block();
        self.b.branch_nonzero(c, then_bb, else_bb);

        self.b.switch_to(then_bb);
        self.terminated = false;
        self.emit_stmt(then_br);
        let then_term = self.terminated;
        if !then_term {
            self.b.jmp(merge_bb);
        }

        self.b.switch_to(else_bb);
        self.terminated = false;
        if let Some(eb) = else_br {
            self.emit_stmt(eb);
        }
        let else_term = self.terminated;
        if !else_term {
            self.b.jmp(merge_bb);
        }

        if then_term && else_term {
            self.b.switch_to(merge_bb);
            self.b.unreachable();
            self.terminated = true;
        } else {
            self.b.switch_to(merge_bb);
            self.terminated = false;
        }
    }

    fn emit_loop(
        &mut self,
        label_id: u32,
        cond: Option<&TypedExpr>,
        step: Option<&TypedExpr>,
        body: &TypedStmt,
    ) {
        let cond_bb = self.b.new_block();
        let body_bb = self.b.new_block();
        let step_bb = self.b.new_block();
        let exit_bb = self.b.new_block();

        self.b.jmp(cond_bb);
        self.b.switch_to(cond_bb);
        self.terminated = false;
        if let Some(c) = cond {
            let cv = self.emit_scalar_expr(c);
            if !self.terminated {
                self.b.branch_nonzero(cv, body_bb, exit_bb);
            }
        } else {
            self.b.jmp(body_bb);
        }

        self.loop_targets.push(LoopBlockTarget {
            label_id,
            break_bb: exit_bb,
            continue_bb: Some(step_bb),
            case_bbs: Vec::new(),
            default_bb: None,
            cur_case_idx: 0,
            defer_depth: self.defer_scopes.len(),
        });
        self.b.switch_to(body_bb);
        self.terminated = false;
        self.emit_stmt(body);
        if !self.terminated {
            self.b.jmp(step_bb);
        }
        self.loop_targets.pop();

        self.b.switch_to(step_bb);
        self.terminated = false;
        if let Some(s) = step {
            let _ = self.emit_scalar_expr(s);
        }
        if !self.terminated {
            self.b.jmp(cond_bb);
        }

        self.b.switch_to(exit_bb);
        self.terminated = false;
    }

    fn emit_do_while(&mut self, label_id: u32, body: &TypedStmt, cond: Option<&TypedExpr>) {
        let body_bb = self.b.new_block();
        let cond_bb = self.b.new_block();
        let exit_bb = self.b.new_block();

        self.b.jmp(body_bb);
        self.loop_targets.push(LoopBlockTarget {
            label_id,
            break_bb: exit_bb,
            continue_bb: Some(cond_bb),
            case_bbs: Vec::new(),
            default_bb: None,
            cur_case_idx: 0,
            defer_depth: self.defer_scopes.len(),
        });
        self.b.switch_to(body_bb);
        self.terminated = false;
        self.emit_stmt(body);
        if !self.terminated {
            self.b.jmp(cond_bb);
        }
        self.loop_targets.pop();

        self.b.switch_to(cond_bb);
        self.terminated = false;
        if let Some(c) = cond {
            let cv = self.emit_scalar_expr(c);
            if !self.terminated {
                self.b.branch_nonzero(cv, body_bb, exit_bb);
            }
        } else {
            self.b.jmp(exit_bb);
        }

        self.b.switch_to(exit_bb);
        self.terminated = false;
    }

    fn emit_switch(
        &mut self,
        label_id: u32,
        expr: Option<&TypedExpr>,
        cases: &[TypedSwitchCase],
        default_idx: Option<usize>,
    ) {
        let scrut = expr.map(|e| (self.emit_scalar_expr(e), e.ty));
        if self.terminated {
            return;
        }
        let exit_bb = self.b.new_block();
        let case_bbs: Vec<BlockId> = (0..cases.len()).map(|_| self.b.new_block()).collect();
        let default_bb = default_idx.map(|i| case_bbs[i]);

        // Emit dispatch chain.
        for (ci, c) in cases.iter().enumerate() {
            if c.patterns.is_empty() {
                continue;
            }
            for p in &c.patterns {
                let matched = match (scrut, p) {
                    (Some((sv, sty)), TypedCasePattern::Value(pe)) => {
                        let pv = self.emit_scalar_expr(pe);
                        if self.m.typed.types.is_float(sty) {
                            self.b.binop(BinOp::Feq, sv, pv)
                        } else {
                            self.b.binop(BinOp::Eq, sv, pv)
                        }
                    }
                    (Some((sv, sty)), TypedCasePattern::Range(lo, hi)) => {
                        let lv = self.emit_scalar_expr(lo);
                        let hv = self.emit_scalar_expr(hi);
                        let (ge_op, le_op) =
                            if self.m.typed.types.int_info(sty).is_some_and(|(_, s)| !s) {
                                (BinOp::Uge, BinOp::Ule)
                            } else {
                                (BinOp::Ge, BinOp::Le)
                            };
                        let g = self.b.binop(ge_op, sv, lv);
                        let l = self.b.binop(le_op, sv, hv);
                        self.b.binop(BinOp::And, g, l)
                    }
                    (None, TypedCasePattern::Value(pe)) => self.emit_scalar_expr(pe),
                    (None, TypedCasePattern::Range(lo, _)) => self.emit_scalar_expr(lo),
                };
                let next_check = self.b.new_block();
                self.b.branch_nonzero(matched, case_bbs[ci], next_check);
                self.b.switch_to(next_check);
            }
        }
        self.b.jmp(default_bb.unwrap_or(exit_bb));

        // Emit case bodies (C3 switches do NOT implicitly fall through unless empty or `nextcase`).
        for (ci, c) in cases.iter().enumerate() {
            self.b.switch_to(case_bbs[ci]);
            self.terminated = false;
            self.loop_targets.push(LoopBlockTarget {
                label_id,
                break_bb: exit_bb,
                continue_bb: None,
                case_bbs: case_bbs.clone(),
                default_bb,
                cur_case_idx: ci,
                defer_depth: self.defer_scopes.len(),
            });
            if c.stmts.is_empty() && ci + 1 < case_bbs.len() {
                // Empty case label falls through to the next case (e.g., `case 1: case 2: ...`).
                self.b.jmp(case_bbs[ci + 1]);
            } else {
                self.emit_stmt_list(&c.stmts);
                if !self.terminated {
                    self.b.jmp(exit_bb);
                }
            }
            self.loop_targets.pop();
        }

        self.b.switch_to(exit_bb);
        self.terminated = false;
    }

    fn find_loop(&self, label_id: u32) -> Option<&LoopBlockTarget> {
        self.loop_targets
            .iter()
            .rev()
            .find(|l| l.label_id == label_id)
    }

    fn run_defer_list(&mut self, list: &[DeferItem], mode: DeferMode) {
        for item in list.iter().rev() {
            let run = matches!(
                (item.kind, mode),
                (DeferKind::Always, _)
                    | (DeferKind::Try, DeferMode::ReturnOk)
                    | (DeferKind::Catch, DeferMode::ReturnErr)
            );
            if run && !self.terminated {
                self.emit_stmt(&item.body);
            }
        }
    }

    fn run_defers_down_to(&mut self, target_depth: usize, mode: DeferMode) {
        let scopes: Vec<Vec<DeferItem>> = self
            .defer_scopes
            .iter()
            .skip(target_depth)
            .cloned()
            .collect();
        for scope in scopes.into_iter().rev() {
            self.run_defer_list(&scope, mode);
        }
    }

    fn run_defers_for_fault_val(&mut self, fault: ValueId) {
        let has_cond_defer = self
            .defer_scopes
            .iter()
            .flatten()
            .any(|d| d.kind != DeferKind::Always);
        if !has_cond_defer {
            self.run_defers_down_to(0, DeferMode::Normal);
            return;
        }
        let err_bb = self.b.new_block();
        let ok_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(fault, err_bb, ok_bb);

        self.b.switch_to(err_bb);
        self.terminated = false;
        self.run_defers_down_to(0, DeferMode::ReturnErr);
        if !self.terminated {
            self.b.jmp(done_bb);
        }

        self.b.switch_to(ok_bb);
        self.terminated = false;
        self.run_defers_down_to(0, DeferMode::ReturnOk);
        if !self.terminated {
            self.b.jmp(done_bb);
        }

        self.b.switch_to(done_bb);
        self.terminated = false;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeferMode {
    Normal,
    ReturnOk,
    ReturnErr,
}

fn parse_c3_asm_constraint(s: &str) -> AsmConstraint {
    match s.trim() {
        "m" => AsmConstraint::Mem,
        "Q" => AsmConstraint::MemBase,
        "i" | "n" => AsmConstraint::Imm,
        "w" | "x" | "v" => AsmConstraint::Fp,
        d if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() => {
            AsmConstraint::Match(d.as_bytes()[0] - b'0')
        }
        _ => AsmConstraint::Reg,
    }
}
