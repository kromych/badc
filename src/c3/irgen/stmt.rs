//! Statement lowering, defer unwinding, and control-flow graphs for C3 SSA IRgen.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{
    AsmBlock, AsmConstraint, AsmOperand, AsmSeg, BinOp, BlockId, FpMask, InstSrc, ValueId,
};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::ssa::build::SsaBuilder;

use super::abi::C3ReturnAbi;
use super::{ModuleIrGen, store_kind_for};
use crate::c3::ast::DeferKind;
use crate::c3::hir::{
    TypedCasePattern, TypedExpr, TypedFn, TypedStmt, TypedStmtKind, TypedSwitchCase,
};
use crate::c3::types::TypeId;

#[derive(Debug, Clone)]
pub(crate) struct DeferItem {
    pub kind: DeferKind,
    pub catch_local: Option<crate::c3::hir::LocalId>,
    pub body: TypedStmt,
}

#[derive(Debug, Clone)]
pub(crate) struct LoopBlockTarget {
    pub label_id: u32,
    pub break_bb: BlockId,
    pub continue_bb: Option<BlockId>,
    pub case_bbs: Vec<BlockId>,
    pub default_bb: Option<BlockId>,
    pub dispatch_bb: Option<BlockId>,
    pub scrut_slot: Option<i64>,
    pub scrut_ty: Option<TypeId>,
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

    pub(crate) fn set_src_from_span(&mut self, span: crate::c3::span::Span) {
        if span.start == 0 && span.end == 0 {
            return;
        }
        let file = self.f.source_file;
        if let Some((_, map)) = self.m.debug_sources.get(file as usize) {
            let lc = map.line_col(span.start);
            if lc.line > 0 {
                self.b.set_src(InstSrc {
                    line: lc.line,
                    col: 0,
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
            TypedStmtKind::FlatBlock(stmts) => {
                self.emit_stmt_list(stmts);
            }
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
                        if !self.terminated {
                            let sk = store_kind_for(&self.m.typed.types, ty);
                            self.b.store_local(slot, v, sk);
                        }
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
                label_id,
                cond,
                then_br,
                else_br,
            } => self.emit_if(*label_id, cond, then_br, else_br.as_deref()),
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
            TypedStmtKind::BreakCatch(lid) => {
                if let Some(t) = self.find_loop(*lid).cloned() {
                    self.run_defers_down_to(t.defer_depth, DeferMode::ReturnErr(None));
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
                target_expr,
            } => {
                if let Some(t) = self.find_loop(*label_id).cloned() {
                    if let Some(te) = target_expr {
                        if let (Some(disp), Some(slot), Some(sty)) =
                            (t.dispatch_bb, t.scrut_slot, t.scrut_ty)
                        {
                            if self.m.typed.types.is_aggregate(sty) {
                                let dst = self.b.local_addr(slot);
                                self.emit_store_expr_to_addr(te, dst, sty);
                                if self.terminated {
                                    return;
                                }
                            } else {
                                let v = self.emit_scalar_expr(te);
                                if self.terminated {
                                    return;
                                }
                                let sk = store_kind_for(&self.m.typed.types, sty);
                                self.b.store_local(slot, v, sk);
                            }
                            self.run_defers_down_to(t.defer_depth, DeferMode::Normal);
                            if !self.terminated {
                                self.b.jmp(disp);
                                self.terminated = true;
                            }
                        }
                    } else {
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
            }
            TypedStmtKind::Defer {
                kind,
                catch_local,
                body,
            } => {
                if let Some(top) = self.defer_scopes.last_mut() {
                    top.push(DeferItem {
                        kind: *kind,
                        catch_local: *catch_local,
                        body: (**body).clone(),
                    });
                }
            }
            TypedStmtKind::Assert { cond, msg } => {
                if self.m.runtime_checks {
                    let c = self.emit_scalar_expr(cond);
                    if self.terminated {
                        return;
                    }
                    let ok_bb = self.b.new_block();
                    let fail_bb = self.b.new_block();
                    self.b.branch_nonzero(c, ok_bb, fail_bb);
                    self.b.switch_to(fail_bb);
                    if !matches!(self.m.target, crate::Target::Wasm32 | crate::Target::Wasm64) {
                        let msg_off = self.m.intern_bytes(msg, true);
                        let ptr = self.b.imm_data(msg_off);
                        let _ = self.m.emit_named_c_call(
                            &mut self.b,
                            "puts",
                            &[TypeId::CHAR_PTR],
                            TypeId::INT,
                            false,
                            alloc::vec![ptr],
                            FpMask::EMPTY,
                            None,
                        );
                    }
                    self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                    self.b.unreachable();
                    self.b.switch_to(ok_bb);
                }
            }
            TypedStmtKind::InlineAsm {
                template,
                outputs,
                inputs,
                clobbers,
                block,
            } => {
                let is_aarch64 = self.m.target.is_aarch64();
                let mut operands = Vec::with_capacity(outputs.len() + inputs.len());
                let mut args = Vec::with_capacity(outputs.len() + inputs.len());
                for (c, e) in outputs {
                    let is_rw = c.starts_with('+');
                    let early_clobber = c.contains('&');
                    let clean = c.trim_start_matches(['=', '+', '&']);
                    let constraint = parse_c3_asm_constraint(clean, is_aarch64);
                    let addr = self.emit_lvalue_addr(e);
                    if self.terminated {
                        return;
                    }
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
                        fp_regs: 0,
                    });
                    args.push(addr);
                }
                for (c, e) in inputs {
                    let constraint = parse_c3_asm_constraint(c, is_aarch64);
                    let val = if matches!(constraint, AsmConstraint::Mem | AsmConstraint::MemBase) {
                        self.emit_lvalue_addr(e)
                    } else {
                        self.emit_scalar_expr(e)
                    };
                    if self.terminated {
                        return;
                    }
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
                        fp_regs: 0,
                    });
                    args.push(val);
                }
                let (mut clobber_regs, mut clobber_fp_regs, clobber_memory) =
                    parse_c3_asm_clobbers(self.m.target, clobbers);
                if *block {
                    let (gpr, fpr) =
                        crate::badc_codegen::asm_template_writes(self.m.target, template);
                    clobber_regs |= gpr;
                    clobber_fp_regs |= fpr;
                }
                for op in &operands {
                    if let AsmConstraint::Fixed(r) | AsmConstraint::RegOrImm { reg: Some(r), .. } =
                        op.constraint
                    {
                        clobber_regs |= 1 << r;
                    }
                }
                let block = AsmBlock {
                    template: template.clone(),
                    operands,
                    clobber_regs,
                    clobber_fp_regs,
                    late_clobbers: (0, 0),
                    clobber_memory,
                    basic: false,
                    volatile: true,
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
            if let Some(e) = opt_e {
                if self.m.typed.types.is_aggregate(e.ty) {
                    let _ = self.emit_aggregate_to_temp(e);
                } else {
                    let _ = self.emit_scalar_expr(e);
                }
                if self.terminated {
                    return;
                }
            }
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
                    let fault = self.b.load(faddr, self.m.ptr_load_kind());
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
            if self.terminated {
                return;
            }
            if let Some(ro_slot) = self.ret_out_slot {
                let out_ptr = self.b.load_local(ro_slot, self.m.ptr_load_kind());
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
        if self.terminated {
            return;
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
        let ptr_lk = self.m.ptr_load_kind();
        let ptr_sk = self.m.ptr_store_kind();
        let fslot = self.b.alloc_synthetic_local();
        self.b.store_local(fslot, fault_val, ptr_sk);
        self.run_defers_down_to(0, DeferMode::ReturnErr(Some(fault_val)));
        if self.terminated {
            return;
        }
        let fv = self.b.load_local(fslot, ptr_lk);
        if !matches!(self.ret_abi, C3ReturnAbi::Scalar) {
            let sz = self.m.typed.types.size_of(self.ret_ty) as i64;
            let al = self.m.typed.types.align_of(self.ret_ty).max(1) as i64;
            let foff = self.m.typed.types.optional_fault_offset(self.ret_ty) as i64;
            if let Some(ro_slot) = self.ret_out_slot {
                let out_ptr = self.b.load_local(ro_slot, ptr_lk);
                let faddr = self.b.binop_imm(BinOp::Add, out_ptr, foff);
                self.b.store(faddr, fv, ptr_sk);
                self.b.return_(out_ptr);
            } else {
                let tmp_slot = self.b.alloc_synthetic_struct(sz.max(1), al);
                let tmp_addr = self.b.local_addr(tmp_slot);
                if sz > 0 {
                    self.b.mzero(tmp_addr, sz, al as u32);
                }
                let faddr = self.b.binop_imm(BinOp::Add, tmp_addr, foff);
                self.b.store(faddr, fv, ptr_sk);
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
                let out_ptr = self.b.load_local(ro_slot, self.m.ptr_load_kind());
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

    fn emit_if(
        &mut self,
        label_id: Option<u32>,
        cond: &TypedExpr,
        then_br: &TypedStmt,
        else_br: Option<&TypedStmt>,
    ) {
        let c = self.emit_scalar_expr(cond);
        if self.terminated {
            return;
        }
        let then_bb = self.b.new_block();
        let else_bb = self.b.new_block();
        let merge_bb = self.b.new_block();
        self.b.branch_nonzero(c, then_bb, else_bb);

        if let Some(lid) = label_id {
            self.loop_targets.push(LoopBlockTarget {
                label_id: lid,
                break_bb: merge_bb,
                continue_bb: None,
                case_bbs: Vec::new(),
                default_bb: None,
                dispatch_bb: None,
                scrut_slot: None,
                scrut_ty: None,
                cur_case_idx: 0,
                defer_depth: self.defer_scopes.len(),
            });
        }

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

        if label_id.is_some() {
            self.loop_targets.pop();
        }

        // If `break LABEL;` targeted `merge_bb`, `merge_bb` is reachable even if both
        // branches ended with `break LABEL;`.
        if then_term && else_term && label_id.is_none() {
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
            dispatch_bb: None,
            scrut_slot: None,
            scrut_ty: None,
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
            if self.m.typed.types.is_aggregate(s.ty) {
                let _ = self.emit_aggregate_to_temp(s);
            } else {
                let _ = self.emit_scalar_expr(s);
            }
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
            dispatch_bb: None,
            scrut_slot: None,
            scrut_ty: None,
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
        let (scrut_slot, scrut_ty, is_agg_scrut) = if let Some(e) = expr {
            if self.m.typed.types.is_aggregate(e.ty) {
                let sz = self.m.typed.types.size_of(e.ty).max(1) as i64;
                let al = self.m.typed.types.align_of(e.ty).max(1) as i64;
                let slot = self.b.alloc_synthetic_struct(sz, al);
                let dst = self.b.local_addr(slot);
                self.emit_store_expr_to_addr(e, dst, e.ty);
                (Some(slot), Some(e.ty), true)
            } else {
                let sv = self.emit_scalar_expr(e);
                if self.terminated {
                    return;
                }
                let slot = self.b.alloc_synthetic_local();
                let sk = store_kind_for(&self.m.typed.types, e.ty);
                self.b.store_local(slot, sv, sk);
                (Some(slot), Some(e.ty), false)
            }
        } else {
            (None, None, false)
        };
        if self.terminated {
            return;
        }
        let dispatch_bb = self.b.new_block();
        self.b.jmp(dispatch_bb);
        self.b.switch_to(dispatch_bb);
        self.terminated = false;

        let scrut_val = match (scrut_slot, scrut_ty, is_agg_scrut) {
            (Some(slot), Some(sty), true) => Some((self.b.local_addr(slot), sty, true)),
            (Some(slot), Some(sty), false) => {
                let lk = super::load_kind_for(&self.m.typed.types, sty);
                let v = self.b.load_local(slot, lk);
                let v = if self.m.typed.types.float_bits(sty) == Some(32) {
                    self.b.mark_f32(v)
                } else {
                    v
                };
                Some((v, sty, false))
            }
            _ => None,
        };

        let exit_bb = self.b.new_block();
        let case_bbs: Vec<BlockId> = (0..cases.len()).map(|_| self.b.new_block()).collect();
        let default_bb = default_idx.map(|i| case_bbs[i]);

        // Emit dispatch chain.
        for (ci, c) in cases.iter().enumerate() {
            if c.patterns.is_empty() {
                continue;
            }
            for p in &c.patterns {
                if self.terminated {
                    break;
                }
                let matched = match (scrut_val, p) {
                    (Some((saddr, sty, true)), TypedCasePattern::Value(pe)) => {
                        let paddr = self.emit_aggregate_addr(pe);
                        if self.terminated {
                            break;
                        }
                        self.emit_eq_addrs(saddr, paddr, sty, false)
                    }
                    (Some((saddr, sty, true)), TypedCasePattern::Range(lo, hi))
                        if self.m.typed.types.is_int128(sty) =>
                    {
                        let lo_addr = self.emit_aggregate_addr(lo);
                        let hi_addr = self.emit_aggregate_addr(hi);
                        if self.terminated {
                            break;
                        }
                        let ge = self.emit_i128_cmp_addrs(
                            crate::c3::ast::BinaryOp::Ge,
                            saddr,
                            lo_addr,
                            sty,
                        );
                        let le = self.emit_i128_cmp_addrs(
                            crate::c3::ast::BinaryOp::Le,
                            saddr,
                            hi_addr,
                            sty,
                        );
                        self.b.binop(BinOp::And, ge, le)
                    }
                    (Some((sv, sty, false)), TypedCasePattern::Value(pe)) => {
                        let pv = self.emit_scalar_expr(pe);
                        if self.terminated {
                            break;
                        }
                        if let Some(&fid) = self.m.typed.eq_overloads.get(&sty) {
                            let sslot = self.b.alloc_synthetic_local();
                            let pslot = self.b.alloc_synthetic_local();
                            let sk = store_kind_for(&self.m.typed.types, sty);
                            self.b.store_local(sslot, sv, sk);
                            self.b.store_local(pslot, pv, sk);
                            let sa = self.b.local_addr(sslot);
                            let pa = self.b.local_addr(pslot);
                            self.emit_eq_overload_call(fid, sa, pa, sty)
                        } else if self.m.typed.types.type_name(sty) == "ZString" {
                            let cmp = self.m.emit_named_c_call(
                                &mut self.b,
                                "strcmp",
                                &[TypeId::CHAR_PTR, TypeId::CHAR_PTR],
                                TypeId::INT,
                                false,
                                alloc::vec![sv, pv],
                                FpMask::EMPTY,
                                None,
                            );
                            self.b.binop_imm(BinOp::Eq, cmp, 0)
                        } else if self.m.typed.types.unwrap_distinct(sty) == TypeId::TYPEID {
                            self.emit_typeid_is_subtype_of(sv, pv)
                        } else if self.m.typed.types.is_float(sty) {
                            self.emit_scalar_binop_vals(
                                crate::c3::ast::BinaryOp::Eq,
                                sv,
                                pv,
                                sty,
                                TypeId::BOOL,
                            )
                        } else {
                            self.b.binop(BinOp::Eq, sv, pv)
                        }
                    }
                    (Some((sv, sty, false)), TypedCasePattern::Range(lo, hi)) => {
                        let lv = self.emit_scalar_expr(lo);
                        let hv = self.emit_scalar_expr(hi);
                        if self.terminated {
                            break;
                        }
                        if self.m.typed.types.is_half_float(sty) {
                            let g = self.emit_scalar_binop_vals(
                                crate::c3::ast::BinaryOp::Ge,
                                sv,
                                lv,
                                sty,
                                TypeId::BOOL,
                            );
                            let l = self.emit_scalar_binop_vals(
                                crate::c3::ast::BinaryOp::Le,
                                sv,
                                hv,
                                sty,
                                TypeId::BOOL,
                            );
                            self.b.binop(BinOp::And, g, l)
                        } else {
                            let (ge_op, le_op) = if self.m.typed.types.is_float(sty) {
                                (BinOp::Fge, BinOp::Fle)
                            } else if self.m.typed.types.int_info(sty).is_some_and(|(_, s)| !s) {
                                (BinOp::Uge, BinOp::Ule)
                            } else {
                                (BinOp::Ge, BinOp::Le)
                            };
                            let g = self.b.binop(ge_op, sv, lv);
                            let l = self.b.binop(le_op, sv, hv);
                            self.b.binop(BinOp::And, g, l)
                        }
                    }
                    (None, TypedCasePattern::Value(pe)) => self.emit_scalar_expr(pe),
                    (None, TypedCasePattern::Range(lo, _)) => self.emit_scalar_expr(lo),
                    _ => self.b.imm(0),
                };
                if self.terminated {
                    break;
                }
                let next_check = self.b.new_block();
                self.b.branch_nonzero(matched, case_bbs[ci], next_check);
                self.b.switch_to(next_check);
            }
        }
        if !self.terminated {
            self.b.jmp(default_bb.unwrap_or(exit_bb));
        }

        // Emit case bodies (C3 switches do not implicitly fall through unless empty or `nextcase`).
        for (ci, c) in cases.iter().enumerate() {
            self.b.switch_to(case_bbs[ci]);
            self.terminated = false;
            self.loop_targets.push(LoopBlockTarget {
                label_id,
                break_bb: exit_bb,
                continue_bb: None,
                case_bbs: case_bbs.clone(),
                default_bb,
                dispatch_bb: Some(dispatch_bb),
                scrut_slot,
                scrut_ty,
                cur_case_idx: ci,
                defer_depth: self.defer_scopes.len(),
            });
            if c.stmts.is_empty() && ci + 1 < case_bbs.len() {
                // Empty case label falls through to the next case (e.g., `case 1: case 2: ...`).
                self.b.jmp(case_bbs[ci + 1]);
            } else {
                self.defer_scopes.push(Vec::new());
                self.emit_stmt_list(&c.stmts);
                let case_defers = self.defer_scopes.pop().unwrap_or_default();
                if !self.terminated {
                    self.run_defer_list(&case_defers, DeferMode::Normal);
                    if !self.terminated {
                        self.b.jmp(exit_bb);
                    }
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

    pub(crate) fn run_defer_list(&mut self, list: &[DeferItem], mode: DeferMode) {
        for item in list.iter().rev() {
            let run = matches!(
                (item.kind, mode),
                (DeferKind::Always, _)
                    | (DeferKind::Try, DeferMode::ReturnOk)
                    | (DeferKind::Catch, DeferMode::ReturnErr(_))
            );
            if run && !self.terminated {
                if let (Some(clid), DeferMode::ReturnErr(Some(fv))) = (item.catch_local, mode) {
                    let slot = self.local_slots[clid.0 as usize];
                    self.b.store_local(slot, fv, self.m.ptr_store_kind());
                }
                self.emit_stmt(&item.body);
            }
        }
    }

    fn run_defers_down_to(&mut self, target_depth: usize, mode: DeferMode) {
        let saved = self.defer_scopes.split_off(target_depth);
        let mut remaining = saved.clone();
        while let Some(mut scope) = remaining.pop() {
            while let Some(item) = scope.pop() {
                let run = matches!(
                    (item.kind, mode),
                    (DeferKind::Always, _)
                        | (DeferKind::Try, DeferMode::ReturnOk)
                        | (DeferKind::Catch, DeferMode::ReturnErr(_))
                );
                if run && !self.terminated {
                    if let (Some(clid), DeferMode::ReturnErr(Some(fv))) = (item.catch_local, mode) {
                        let slot = self.local_slots[clid.0 as usize];
                        self.b.store_local(slot, fv, self.m.ptr_store_kind());
                    }
                    let snap = self.defer_scopes.len();
                    self.defer_scopes.extend(remaining.iter().cloned());
                    if !scope.is_empty() {
                        self.defer_scopes.push(scope.clone());
                    }
                    self.emit_stmt(&item.body);
                    self.defer_scopes.truncate(snap);
                }
            }
        }
        self.defer_scopes.extend(saved);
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
        self.run_defers_down_to(0, DeferMode::ReturnErr(Some(fault)));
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
pub(crate) enum DeferMode {
    Normal,
    ReturnOk,
    ReturnErr(Option<ValueId>),
}

fn parse_c3_asm_constraint(s: &str, is_aarch64: bool) -> AsmConstraint {
    match s.trim() {
        "m" => AsmConstraint::Mem,
        "Q" => AsmConstraint::MemBase,
        "i" | "n" => AsmConstraint::Imm,
        "w" | "x" | "v" => AsmConstraint::Fp,
        "a" if !is_aarch64 => AsmConstraint::Fixed(0),
        "b" if !is_aarch64 => AsmConstraint::Fixed(3),
        "c" if !is_aarch64 => AsmConstraint::Fixed(1),
        "d" if !is_aarch64 => AsmConstraint::Fixed(2),
        "S" if !is_aarch64 => AsmConstraint::Fixed(6),
        "D" if !is_aarch64 => AsmConstraint::Fixed(7),
        d if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() => {
            AsmConstraint::Match(d.as_bytes()[0] - b'0')
        }
        _ => AsmConstraint::Reg,
    }
}

fn parse_c3_asm_clobbers(
    target: crate::badc_codegen::Target,
    clobbers: &[String],
) -> (u32, u32, bool) {
    let mut clobber_regs = 0u32;
    let mut clobber_fp_regs = 0u32;
    let mut clobber_memory = false;
    for raw in clobbers {
        let name = raw
            .strip_prefix('%')
            .or_else(|| raw.strip_prefix('#'))
            .unwrap_or(raw.as_str());
        if name == "memory" {
            clobber_memory = true;
        } else if name != "cc"
            && let Some((gpr, fpr)) = crate::badc_codegen::clobber_registers(target, name)
        {
            clobber_regs |= gpr;
            clobber_fp_regs |= fpr;
        }
    }
    (clobber_regs, clobber_fp_regs, clobber_memory)
}
