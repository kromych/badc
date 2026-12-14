//! Fortran formatted, list-directed, internal-file, and unformatted I/O lowering,
//! including compile-time Fortran `FORMAT` specification parsing.

mod format;
mod open;
mod read;
mod write;

use alloc::string::{String, ToString};

use crate::c5::codegen::CallConv;
use crate::c5::ir::{BinOp, FpMask, LoadKind, StoreKind, ValueId};
use crate::c5::token::Ty;

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::expr::RVal;
use super::runtime::{
    emit_ftell_i64, emit_unit_to_slot_idx, ensure_io_backspace, ensure_io_sync_mode,
};
use super::stmt::FuncIrGen;
use super::{NEWUNIT_BASE, TOTAL_UNIT_SLOTS, USER_UNIT_SLOTS, load_store_for_scalar};

use self::format::{FmtPlan, FmtStep, const_char_upper};
use self::open::UnitAccess;

impl<'a, 'm> FuncIrGen<'a, 'm> {
    pub(super) fn emit_desc_total_elems(&mut self, desc_ptr: ValueId, rank: usize) -> ValueId {
        let mut total = self.b.imm(1);
        for d in 0..rank {
            let ext = self.desc_load_i64(desc_ptr, desc_dim_extent_off(d));
            let ext_nn = self.clamp_min_i64(ext, 0);
            total = self.b.binop(BinOp::Mul, total, ext_nn);
        }
        total
    }

    pub(super) fn emit_desc_elem_at_linear(
        &mut self,
        desc_ptr: ValueId,
        rank: usize,
        lin_idx: ValueId,
    ) -> ValueId {
        let mut ptr = self.b.load(desc_ptr, LoadKind::I64);
        let mut rem = lin_idx;
        for d in 0..rank {
            let stride = self.desc_load_i64(desc_ptr, desc_dim_stride_off(d));
            let idx_d = if d + 1 < rank {
                let ext = self.desc_load_i64(desc_ptr, desc_dim_extent_off(d));
                let cur = self.b.binop(BinOp::Mod, rem, ext);
                rem = self.b.binop(BinOp::Div, rem, ext);
                cur
            } else {
                rem
            };
            let byte_off = self.b.binop(BinOp::Mul, idx_d, stride);
            ptr = self.b.binop(BinOp::Add, ptr, byte_off);
        }
        ptr
    }

    pub(super) fn emit_internal_copy(
        &mut self,
        buf: ValueId,
        cap: ValueId,
        pos_slot: i64,
        ptr: ValueId,
        len: ValueId,
    ) {
        let pos = self.b.load_local(pos_slot, LoadKind::I64);
        let rem = self.b.binop(BinOp::Sub, cap, pos);
        let has_rem = self.b.binop_imm(BinOp::Gt, rem, 0);
        let copy_bb = self.b.new_block();
        let skip_bb = self.b.new_block();
        self.b.branch_nonzero(has_rem, copy_bb, skip_bb);

        self.b.switch_to(copy_bb);
        let len_cl = self.clamp_min_i64(len, 0);
        let n = self.min_i64(len_cl, rem);
        let dst = self.b.binop(BinOp::Add, buf, pos);
        self.emit_guarded_memcpy(dst, ptr, n);
        let new_pos = self.b.binop(BinOp::Add, pos, n);
        self.b.store_local(pos_slot, new_pos, StoreKind::I64);
        self.b.jmp(skip_bb);

        self.b.switch_to(skip_bb);
    }

    pub(super) fn emit_sync_unit_mode(&mut self, unit: ValueId, mode: i64) {
        let sync_pc = ensure_io_sync_mode(self.m);
        let mv = self.b.imm(mode);
        self.b.call(
            sync_pc,
            alloc::vec![unit, mv],
            2,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
    }

    pub(super) fn emit_reset_slot_mode(&mut self, slot_idx: ValueId) {
        let modes_g = self.m.ensure_unit_modes_table();
        let modes_base = self.m.emit_runtime_global(&mut self.b, modes_g);
        let mode_slot = self.b.binop(BinOp::Add, modes_base, slot_idx);
        let z = self.b.imm(0);
        self.b.store(mode_slot, z, StoreKind::I8);
    }

    pub(super) fn field_array_desc(
        &mut self,
        f: &DerivedField,
        fptr: ValueId,
    ) -> (ValueId, ValueId) {
        if f.is_allocatable || f.is_pointer || f.ty.uses_descriptor() {
            (fptr, self.load_desc_elem_size(fptr))
        } else {
            let esz = self.elem_size_bytes(f.ty.base);
            let sdims =
                f.ty.array
                    .as_ref()
                    .map(|a| a.dims.as_slice())
                    .unwrap_or(&[]);
            let dp = self.alloc_static_contiguous_desc(fptr, esz, sdims);
            (dp, self.b.imm(esz))
        }
    }

    pub(super) fn emit_derived_leaf_foreach(
        &mut self,
        did: DerivedId,
        agg_ptr: ValueId,
        depth: usize,
        on_leaf: &mut impl FnMut(&mut Self, ValueId, BaseType, Option<ValueId>),
    ) {
        if depth >= 16 {
            return;
        }
        let fields = self.m.hir.types.get_derived(did).fields.clone();
        for f in fields {
            let fptr = self.b.binop_imm(BinOp::Add, agg_ptr, f.offset as i64);
            if f.ty.is_array() {
                let (desc_ptr, esz) = self.field_array_desc(&f, fptr);
                let bt = f.ty.base;
                let cl = bt.is_character().then_some(esz);
                self.emit_array_foreach(desc_ptr, f.ty.rank(), |this, elem_ptr| {
                    if let BaseType::Derived(sub_did) = bt {
                        this.emit_derived_leaf_foreach(sub_did, elem_ptr, depth + 1, on_leaf);
                    } else {
                        on_leaf(this, elem_ptr, bt, cl);
                    }
                });
            } else {
                let (p, cl) = self.derived_scalar_field_ptr_and_len(&f, fptr);
                let guard_bb = if f.is_pointer || f.is_allocatable {
                    let run_bb = self.b.new_block();
                    let skip_bb = self.b.new_block();
                    self.b.branch_nonzero(p, run_bb, skip_bb);
                    self.b.switch_to(run_bb);
                    Some(skip_bb)
                } else {
                    None
                };
                if let BaseType::Derived(sub_did) = f.ty.base {
                    self.emit_derived_leaf_foreach(sub_did, p, depth + 1, on_leaf);
                } else {
                    on_leaf(self, p, f.ty.base, cl);
                }
                if let Some(skip_bb) = guard_bb {
                    self.b.jmp(skip_bb);
                    self.b.switch_to(skip_bb);
                }
            }
        }
    }

    pub(super) fn resolve_const_fmt_spec(&self, fmt: &HirIoFmt) -> Option<String> {
        match fmt {
            HirIoFmt::Label(lbl) => self.proc.formats.get(lbl).cloned(),
            HirIoFmt::Expr(e) => match &e.kind {
                HirExprKind::Const(ConstVal::Char(bytes)) => {
                    core::str::from_utf8(bytes).ok().map(|s| {
                        let trimmed = s.trim();
                        trimmed
                            .strip_prefix('(')
                            .and_then(|x| x.strip_suffix(')'))
                            .unwrap_or(trimmed)
                            .to_string()
                    })
                }
                _ => None,
            },
            HirIoFmt::ListDirected | HirIoFmt::Unformatted | HirIoFmt::Namelist { .. } => None,
        }
    }

    fn emit_fmt_dyn_dispatch(
        &mut self,
        plan: &FmtPlan,
        step_s: i64,
        mut on_revert: impl FnMut(&mut Self),
        mut on_step: impl FnMut(&mut Self, &FmtStep),
    ) {
        let cur0 = self.b.load_local(step_s, LoadKind::I64);
        let need_rev = if plan.is_split() {
            let at_p1 = self.b.binop_imm(BinOp::Eq, cur0, plan.pass1_end as i64);
            let at_end = self.b.binop_imm(BinOp::Ge, cur0, plan.rev_end() as i64);
            self.b.binop(BinOp::Or, at_p1, at_end)
        } else {
            self.b.binop_imm(BinOp::Ge, cur0, plan.pass1_end as i64)
        };
        let rev_bb = self.b.new_block();
        let disp_bb = self.b.new_block();
        self.b.branch_nonzero(need_rev, rev_bb, disp_bb);
        self.b.switch_to(rev_bb);
        on_revert(self);
        let rstep = self.b.imm(plan.revert_step as i64);
        self.b.store_local(step_s, rstep, StoreKind::I64);
        self.b.jmp(disp_bb);

        self.b.switch_to(disp_bb);
        let cur = self.b.load_local(step_s, LoadKind::I64);
        if plan.runs.len() == 1 {
            on_step(self, &plan.runs[0].step);
        } else {
            let done_bb = self.b.new_block();
            for (ridx, run) in plan.runs.iter().enumerate() {
                let arm_bb = self.b.new_block();
                let next_bb = (ridx + 1 < plan.runs.len()).then(|| self.b.new_block());
                if let Some(nb) = next_bb {
                    let in_run = self.b.binop_imm(BinOp::Lt, cur, run.end_idx as i64);
                    self.b.branch_nonzero(in_run, arm_bb, nb);
                } else {
                    self.b.jmp(arm_bb);
                }
                self.b.switch_to(arm_bb);
                on_step(self, &run.step);
                self.b.jmp(done_bb);
                if let Some(nb) = next_bb {
                    self.b.switch_to(nb);
                }
            }
            self.b.switch_to(done_bb);
        }
        let next_step = self.b.binop_imm(BinOp::Add, cur, 1);
        self.b.store_local(step_s, next_step, StoreKind::I64);
    }

    fn emit_fmt_trail_dispatch<T>(
        &mut self,
        plan: &FmtPlan,
        step_s: i64,
        has_tail: bool,
        active_runs: &[(usize, usize, T)],
        mut emit_tail: impl FnMut(&mut Self),
        mut emit_run: impl FnMut(&mut Self, &T),
    ) {
        if !has_tail && active_runs.is_empty() {
            return;
        }
        if plan.runs.is_empty() {
            if has_tail {
                emit_tail(self);
            }
            return;
        }
        let cur = self.b.load_local(step_s, LoadKind::I64);
        let done_bb = self.b.new_block();
        if has_tail {
            let is_tail = if plan.is_split() {
                let at_p1 = self.b.binop_imm(BinOp::Eq, cur, plan.pass1_end as i64);
                let at_end = self.b.binop_imm(BinOp::Ge, cur, plan.rev_end() as i64);
                self.b.binop(BinOp::Or, at_p1, at_end)
            } else {
                self.b.binop_imm(BinOp::Ge, cur, plan.pass1_end as i64)
            };
            let t_bb = self.b.new_block();
            let next_bb = self.b.new_block();
            self.b.branch_nonzero(is_tail, t_bb, next_bb);
            self.b.switch_to(t_bb);
            emit_tail(self);
            self.b.jmp(done_bb);
            self.b.switch_to(next_bb);
        }
        for (start_idx, end_idx, payload) in active_runs {
            let ge_lo = self.b.binop_imm(BinOp::Ge, cur, *start_idx as i64);
            let lt_hi = self.b.binop_imm(BinOp::Lt, cur, *end_idx as i64);
            let in_run = self.b.binop(BinOp::And, ge_lo, lt_hi);
            let arm_bb = self.b.new_block();
            let next_bb = self.b.new_block();
            self.b.branch_nonzero(in_run, arm_bb, next_bb);
            self.b.switch_to(arm_bb);
            emit_run(self, payload);
            self.b.jmp(done_bb);
            self.b.switch_to(next_bb);
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    /// Bounds-checked lookup in `units_table`; returns `(slot_idx, slot_ptr, fp)`
    /// with `slot_idx = -1`, `slot_ptr = 0`, and `fp = 0` when out of range.
    pub(super) fn load_unit_slot_and_fp(&mut self, unit: ValueId) -> (ValueId, ValueId, ValueId) {
        let units_g = self.m.ensure_units_table();
        let slot_idx = emit_unit_to_slot_idx(&mut self.b, unit);
        let slot_s = self.b.alloc_synthetic_local();
        let fp_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(slot_s, z, StoreKind::I64);
        self.b.store_local(fp_s, z, StoreKind::I64);
        let in_range = self.b.binop_imm(BinOp::Ge, slot_idx, 0);
        let load_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(in_range, load_bb, done_bb);
        self.b.switch_to(load_bb);
        let base = self.m.emit_runtime_global(&mut self.b, units_g);
        let off = self.b.binop_imm(BinOp::Shl, slot_idx, 3);
        let slot = self.b.binop(BinOp::Add, base, off);
        let fp = self.b.load(slot, LoadKind::I64);
        self.b.store_local(slot_s, slot, StoreKind::I64);
        self.b.store_local(fp_s, fp, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        (
            slot_idx,
            self.b.load_local(slot_s, LoadKind::I64),
            self.b.load_local(fp_s, LoadKind::I64),
        )
    }

    pub(super) fn store_iostat(&mut self, ios: &HirExpr, val: ValueId) {
        let ptr = self.eval_lvalue_ptr(ios);
        let (_, sk, _, _, _) = load_store_for_scalar(ios.ty.base);
        self.b.store(ptr, val, sk);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lower_open_stmt(
        &mut self,
        unit: &HirExpr,
        file: Option<&HirExpr>,
        status: Option<&HirExpr>,
        _form: Option<&HirExpr>,
        (access, recl): (Option<&HirExpr>, Option<&HirExpr>),
        action: Option<&HirExpr>,
        position: Option<&HirExpr>,
        iostat: Option<&HirExpr>,
        newunit: Option<&HirExpr>,
    ) {
        let units_g = self.m.ensure_units_table();
        let (slot_idx, in_range, assigned_unit) = if newunit.is_some() {
            // Scan `units_table[256..512]` for a free NULL slot; assign negative NEWUNIT (-10..-265).
            let cand_s = self.b.alloc_synthetic_local();
            let c_start = self.b.imm(USER_UNIT_SLOTS);
            self.b.store_local(cand_s, c_start, StoreKind::I64);
            let scan_head = self.b.new_block();
            let scan_body = self.b.new_block();
            let scan_next = self.b.new_block();
            let scan_done = self.b.new_block();
            self.b.jmp(scan_head);
            self.b.switch_to(scan_head);
            let cand = self.b.load_local(cand_s, LoadKind::I64);
            let lt_end = self.b.binop_imm(BinOp::Lt, cand, TOTAL_UNIT_SLOTS);
            self.b.branch_nonzero(lt_end, scan_body, scan_done);
            self.b.switch_to(scan_body);
            let base = self.m.emit_runtime_global(&mut self.b, units_g);
            let off = self.b.binop_imm(BinOp::Shl, cand, 3);
            let slot = self.b.binop(BinOp::Add, base, off);
            let fp_cur = self.b.load(slot, LoadKind::I64);
            self.b.branch_nonzero(fp_cur, scan_next, scan_done);
            self.b.switch_to(scan_next);
            let ncand = self.b.binop_imm(BinOp::Add, cand, 1);
            self.b.store_local(cand_s, ncand, StoreKind::I64);
            self.b.jmp(scan_head);
            self.b.switch_to(scan_done);
            let chosen = self.b.load_local(cand_s, LoadKind::I64);
            let ok = self.b.binop_imm(BinOp::Ult, chosen, TOTAL_UNIT_SLOTS);
            let nu_origin = self.b.imm(NEWUNIT_BASE + USER_UNIT_SLOTS);
            let u_val = self.b.binop(BinOp::Sub, nu_origin, chosen);
            (chosen, ok, u_val)
        } else {
            let u = self.eval_scalar_i64(unit);
            let ok = self.b.binop_imm(BinOp::Ult, u, USER_UNIT_SLOTS);
            (u, ok, u)
        };

        let err_s = self.b.alloc_synthetic_local();
        let one = self.b.imm(1);
        self.b.store_local(err_s, one, StoreKind::I64);

        let open_bb = self.b.new_block();
        let after_bb = self.b.new_block();
        self.b.branch_nonzero(in_range, open_bb, after_bb);

        self.b.switch_to(open_bb);
        let base = self.m.emit_runtime_global(&mut self.b, units_g);
        let off = self.b.binop_imm(BinOp::Shl, slot_idx, 3);
        let slot = self.b.binop(BinOp::Add, base, off);
        let names_g = self.m.ensure_unit_names_table();
        let names_base = self.m.emit_runtime_global(&mut self.b, names_g);
        let name_slot = self.b.binop(BinOp::Add, names_base, off);
        let old_name = self.b.load(name_slot, LoadKind::I64);
        let free_name_bb = self.b.new_block();
        let chk_old_fp_bb = self.b.new_block();
        self.b.branch_nonzero(old_name, free_name_bb, chk_old_fp_bb);
        self.b.switch_to(free_name_bb);
        self.emit_free(old_name);
        let z_nm = self.b.imm(0);
        self.b.store(name_slot, z_nm, StoreKind::I64);
        self.b.jmp(chk_old_fp_bb);

        self.b.switch_to(chk_old_fp_bb);
        let old_fp = self.b.load(slot, LoadKind::I64);
        let close_old_bb = self.b.new_block();
        let do_open_bb = self.b.new_block();
        self.b.branch_nonzero(old_fp, close_old_bb, do_open_bb);
        self.b.switch_to(close_old_bb);
        let fclose_b =
            self.m
                .ensure_libc_fn("fclose", &[Ty::LongLong as i64], Ty::Int as i64, false);
        self.b
            .call_ext(fclose_b, alloc::vec![old_fp], FpMask::EMPTY, false);
        let z = self.b.imm(0);
        self.b.store(slot, z, StoreKind::I64);
        self.b.jmp(do_open_bb);

        self.b.switch_to(do_open_bb);
        // Open all unit files in C binary mode so Windows avoids CRLF translation that breaks
        // BACKSPACE byte scanning and INQUIRE(SIZE=); readline strips '\r' explicitly.
        // Status codes: 0=UNKNOWN, 1=NEW, 2=OLD, 3=REPLACE, 4=SCRATCH, -1=INVALID.
        let status_code = self.eval_open_spec_code(
            status,
            0,
            &[
                (b"unknown", 0),
                (b"new", 1),
                (b"old", 2),
                (b"replace", 3),
                (b"scratch", 4),
            ],
        );
        // Action codes: 0=READWRITE, 1=READ, 2=WRITE, -1=INVALID.
        let action_code =
            self.eval_open_spec_code(action, 0, &[(b"readwrite", 0), (b"read", 1), (b"write", 2)]);
        // Position codes: 0=ASIS/REWIND, 1=APPEND, -1=INVALID.
        let pos_code =
            self.eval_open_spec_code(position, 0, &[(b"asis", 0), (b"rewind", 0), (b"append", 1)]);
        // Access codes: 0=SEQUENTIAL, 1=DIRECT, 2=STREAM, -1=INVALID. A direct-access
        // connection takes a positive record length (F2018 12.5.6.15).
        let access_code = self.eval_open_spec_code(
            access,
            0,
            &[(b"sequential", 0), (b"direct", 1), (b"stream", 2)],
        );
        let recl_v = match recl {
            Some(e) => self.eval_scalar_i64(e),
            None => self.b.imm(0),
        };
        let is_direct = self.b.binop_imm(BinOp::Eq, access_code, 1);
        let direct_recl = self.b.binop(BinOp::Mul, is_direct, recl_v);
        let no_recl = self.b.binop_imm(BinOp::Le, direct_recl, 0);
        let recl_bad = self.b.binop(BinOp::And, is_direct, no_recl);

        let fp_s = self.b.alloc_synthetic_local();
        let fname_s = self.b.alloc_synthetic_local();
        let z0 = self.b.imm(0);
        self.b.store_local(fp_s, z0, StoreKind::I64);
        self.b.store_local(fname_s, z0, StoreKind::I64);

        let s_ok = self.b.binop_imm(BinOp::Ge, status_code, 0);
        let a_ok = self.b.binop_imm(BinOp::Ge, action_code, 0);
        let p_ok = self.b.binop_imm(BinOp::Ge, pos_code, 0);
        let sa_ok = self.b.binop(BinOp::And, s_ok, a_ok);
        let specs_ok = self.b.binop(BinOp::And, sa_ok, p_ok);
        let ac_ok = self.b.binop_imm(BinOp::Ge, access_code, 0);
        let specs_ok = self.b.binop(BinOp::And, specs_ok, ac_ok);
        let recl_ok = self.b.binop_imm(BinOp::Eq, recl_bad, 0);
        let specs_ok = self.b.binop(BinOp::And, specs_ok, recl_ok);
        let valid_specs_bb = self.b.new_block();
        let open_done_bb = self.b.new_block();
        self.b
            .branch_nonzero(specs_ok, valid_specs_bb, open_done_bb);

        self.b.switch_to(valid_specs_bb);
        let is_scratch = self.b.binop_imm(BinOp::Eq, status_code, 4);
        let scratch_bb = self.b.new_block();
        let file_bb = self.b.new_block();
        if file.is_some() {
            self.b.branch_nonzero(is_scratch, scratch_bb, file_bb);
        } else {
            self.b.jmp(scratch_bb);
        }

        self.b.switch_to(scratch_bb);
        let tfp = self.emit_unit_open(None, UnitAccess::Replace);
        self.b.store_local(fp_s, tfp, StoreKind::I64);
        self.b.jmp(open_done_bb);

        self.b.switch_to(file_bb);
        if let Some(fe) = file {
            let fname_cstr = self.eval_trimmed_cstr(fe);
            self.b.store_local(fname_s, fname_cstr, StoreKind::I64);
            let open_mode = |this: &mut Self, access: UnitAccess| -> ValueId {
                this.emit_unit_open(Some(fname_cstr), access)
            };
            let is_read = self.b.binop_imm(BinOp::Eq, action_code, 1);
            let is_write = self.b.binop_imm(BinOp::Eq, action_code, 2);
            let not_append = self.b.binop_imm(BinOp::Eq, pos_code, 0);
            let write_trunc = self.b.binop(BinOp::And, is_write, not_append);

            let is_new = self.b.binop_imm(BinOp::Eq, status_code, 1);
            let is_old = self.b.binop_imm(BinOp::Eq, status_code, 2);
            let is_rep = self.b.binop_imm(BinOp::Eq, status_code, 3);
            let new_bb = self.b.new_block();
            let chk_old_bb = self.b.new_block();
            let old_bb = self.b.new_block();
            let chk_rep_bb = self.b.new_block();
            let rep_bb = self.b.new_block();
            let unk_bb = self.b.new_block();

            self.b.branch_nonzero(is_new, new_bb, chk_old_bb);

            // STATUS='NEW': fail if file exists, otherwise create with "w+b".
            self.b.switch_to(new_bb);
            let probe_new = open_mode(self, UnitAccess::Read);
            let exists_bb = self.b.new_block();
            let create_bb = self.b.new_block();
            self.b.branch_nonzero(probe_new, exists_bb, create_bb);
            self.b.switch_to(exists_bb);
            self.b
                .call_ext(fclose_b, alloc::vec![probe_new], FpMask::EMPTY, false);
            self.b.jmp(open_done_bb);
            self.b.switch_to(create_bb);
            let nf_new = open_mode(self, UnitAccess::Replace);
            self.b.store_local(fp_s, nf_new, StoreKind::I64);
            self.b.jmp(open_done_bb);

            // STATUS='OLD': file must exist.
            self.b.switch_to(chk_old_bb);
            self.b.branch_nonzero(is_old, old_bb, chk_rep_bb);
            self.b.switch_to(old_bb);
            let old_r_bb = self.b.new_block();
            let old_chk_w = self.b.new_block();
            let old_w_bb = self.b.new_block();
            let old_rw_bb = self.b.new_block();
            self.b.branch_nonzero(is_read, old_r_bb, old_chk_w);
            self.b.switch_to(old_r_bb);
            let f_or = open_mode(self, UnitAccess::Read);
            self.b.store_local(fp_s, f_or, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(old_chk_w);
            self.b.branch_nonzero(write_trunc, old_w_bb, old_rw_bb);
            self.b.switch_to(old_w_bb);
            let probe_old = open_mode(self, UnitAccess::Read);
            let old_ok_bb = self.b.new_block();
            self.b.branch_nonzero(probe_old, old_ok_bb, open_done_bb);
            self.b.switch_to(old_ok_bb);
            self.b
                .call_ext(fclose_b, alloc::vec![probe_old], FpMask::EMPTY, false);
            let f_ow = open_mode(self, UnitAccess::Replace);
            self.b.store_local(fp_s, f_ow, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(old_rw_bb);
            let f_orw = open_mode(self, UnitAccess::Update);
            self.b.store_local(fp_s, f_orw, StoreKind::I64);
            self.b.jmp(open_done_bb);

            // STATUS='REPLACE': truncate/create unless READ-only.
            self.b.switch_to(chk_rep_bb);
            self.b.branch_nonzero(is_rep, rep_bb, unk_bb);
            self.b.switch_to(rep_bb);
            let rep_r_bb = self.b.new_block();
            let rep_w_bb = self.b.new_block();
            self.b.branch_nonzero(is_read, rep_r_bb, rep_w_bb);
            self.b.switch_to(rep_r_bb);
            let f_rr = open_mode(self, UnitAccess::Read);
            self.b.store_local(fp_s, f_rr, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(rep_w_bb);
            let f_rw = open_mode(self, UnitAccess::Replace);
            self.b.store_local(fp_s, f_rw, StoreKind::I64);
            self.b.jmp(open_done_bb);

            // STATUS='UNKNOWN': open existing without truncating, creating only if missing.
            self.b.switch_to(unk_bb);
            let unk_r_bb = self.b.new_block();
            let unk_chk_w = self.b.new_block();
            let unk_w_bb = self.b.new_block();
            let unk_rw_bb = self.b.new_block();
            self.b.branch_nonzero(is_read, unk_r_bb, unk_chk_w);
            self.b.switch_to(unk_r_bb);
            let f_ur = open_mode(self, UnitAccess::Read);
            self.b.store_local(fp_s, f_ur, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(unk_chk_w);
            self.b.branch_nonzero(write_trunc, unk_w_bb, unk_rw_bb);
            self.b.switch_to(unk_w_bb);
            let f_uw = open_mode(self, UnitAccess::Replace);
            self.b.store_local(fp_s, f_uw, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(unk_rw_bb);
            let ex = open_mode(self, UnitAccess::Update);
            self.b.store_local(fp_s, ex, StoreKind::I64);
            let mk_bb = self.b.new_block();
            self.b.branch_zero(ex, mk_bb, open_done_bb);
            self.b.switch_to(mk_bb);
            let nf_u = open_mode(self, UnitAccess::Replace);
            self.b.store_local(fp_s, nf_u, StoreKind::I64);
            self.b.jmp(open_done_bb);
        } else {
            self.b.jmp(open_done_bb);
        }

        self.b.switch_to(open_done_bb);
        let fp = self.b.load_local(fp_s, LoadKind::I64);
        let is_append_v = self.b.binop_imm(BinOp::Eq, pos_code, 1);
        let fp_ok = self.b.binop_imm(BinOp::Ne, fp, 0);
        let do_seek = self.b.binop(BinOp::And, is_append_v, fp_ok);
        let seek_bb = self.b.new_block();
        let after_seek_bb = self.b.new_block();
        self.b.branch_nonzero(do_seek, seek_bb, after_seek_bb);
        self.b.switch_to(seek_bb);
        let fseek_b = self.m.ensure_libc_fn(
            "fseek",
            &[Ty::LongLong as i64, Ty::LongLong as i64, Ty::Int as i64],
            Ty::Int as i64,
            false,
        );
        let z_off = self.b.imm(0);
        let seek_end = self.b.imm(2);
        self.b.call_ext(
            fseek_b,
            alloc::vec![fp, z_off, seek_end],
            FpMask::EMPTY,
            false,
        );
        self.b.jmp(after_seek_bb);
        self.b.switch_to(after_seek_bb);

        self.b.store(slot, fp, StoreKind::I64);
        self.emit_reset_slot_mode(slot_idx);
        let recl_g = self.m.ensure_unit_recl_table();
        let recl_base = self.m.emit_runtime_global(&mut self.b, recl_g);
        let recl_slot = self.b.binop(BinOp::Add, recl_base, off);
        self.b.store(recl_slot, direct_recl, StoreKind::I64);
        let fname_cstr = self.b.load_local(fname_s, LoadKind::I64);
        let has_fname = self.b.binop_imm(BinOp::Ne, fname_cstr, 0);
        let save_nm_cond = self.b.binop(BinOp::And, fp_ok, has_fname);
        let save_nm_bb = self.b.new_block();
        let after_nm_bb = self.b.new_block();
        self.b.branch_nonzero(save_nm_cond, save_nm_bb, after_nm_bb);
        self.b.switch_to(save_nm_bb);
        let strlen_b =
            self.m
                .ensure_libc_fn("strlen", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
        let slen = self
            .b
            .call_ext(strlen_b, alloc::vec![fname_cstr], FpMask::EMPTY, false);
        let alloc_n = self.b.binop_imm(BinOp::Add, slen, 1);
        let heap_p = self.emit_malloc(alloc_n);
        let copy_nm_bb = self.b.new_block();
        self.b.branch_nonzero(heap_p, copy_nm_bb, after_nm_bb);
        self.b.switch_to(copy_nm_bb);
        self.emit_guarded_memcpy(heap_p, fname_cstr, alloc_n);
        self.b.store(name_slot, heap_p, StoreKind::I64);
        self.b.jmp(after_nm_bb);
        self.b.switch_to(after_nm_bb);
        let failed = self.b.binop_imm(BinOp::Eq, fp, 0);
        self.b.store_local(err_s, failed, StoreKind::I64);
        if let Some(nu) = newunit {
            let set_nu = self.b.new_block();
            self.b.branch_nonzero(fp, set_nu, after_bb);
            self.b.switch_to(set_nu);
            self.store_iostat(nu, assigned_unit);
            self.b.jmp(after_bb);
        } else {
            self.b.jmp(after_bb);
        }

        self.b.switch_to(after_bb);
        let err = self.b.load_local(err_s, LoadKind::I64);
        if let Some(ios) = iostat {
            self.store_iostat(ios, err);
        } else {
            self.emit_exit_on_error(err);
        }
    }

    /// End the program when `failed` is nonzero: an error condition that no IOSTAT= or
    /// ERR= specifier handles terminates execution (F2018 12.11.2).
    pub(super) fn emit_exit_on_error(&mut self, failed: ValueId) {
        let abort_bb = self.b.new_block();
        let cont_bb = self.b.new_block();
        self.b.branch_nonzero(failed, abort_bb, cont_bb);
        self.b.switch_to(abort_bb);
        let exit_b = self.m.ensure_libc_fn("exit", &[Ty::Int as i64], 0, false);
        let one = self.b.imm(1);
        self.b
            .call_ext(exit_b, alloc::vec![one], FpMask::EMPTY, false);
        self.b.jmp(cont_bb);
        self.b.switch_to(cont_bb);
    }

    /// Runtime case-insensitive equality check against a lowercase ASCII literal.
    pub(super) fn emit_cstr_eq_ascii_ci(&mut self, cstr: ValueId, target_lower: &[u8]) -> ValueId {
        let res_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(res_s, z, StoreKind::I64);
        let strlen_b =
            self.m
                .ensure_libc_fn("strlen", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
        let slen = self
            .b
            .call_ext(strlen_b, alloc::vec![cstr], FpMask::EMPTY, false);
        let len_ok = self.b.binop_imm(BinOp::Eq, slen, target_lower.len() as i64);
        let chk_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(len_ok, chk_bb, done_bb);
        self.b.switch_to(chk_bb);
        let mut cond = self.b.imm(1);
        for (i, &want) in target_lower.iter().enumerate() {
            let p = self.b.binop_imm(BinOp::Add, cstr, i as i64);
            let ch = self.b.load(p, LoadKind::U8);
            let eq_lo = self.b.binop_imm(BinOp::Eq, ch, i64::from(want));
            let eq_hi = if want.is_ascii_lowercase() {
                self.b.binop_imm(BinOp::Eq, ch, i64::from(want - 32))
            } else {
                eq_lo
            };
            let eq = self.b.binop(BinOp::Or, eq_lo, eq_hi);
            cond = self.b.binop(BinOp::And, cond, eq);
        }
        self.b.store_local(res_s, cond, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(res_s, LoadKind::I64)
    }

    pub(super) fn eval_open_spec_code(
        &mut self,
        expr: Option<&HirExpr>,
        default_code: i64,
        cases: &[(&[u8], i64)],
    ) -> ValueId {
        let Some(e) = expr else {
            return self.b.imm(default_code);
        };
        if let Some(s) = const_char_upper(e) {
            let low = s.to_ascii_lowercase();
            for &(pat, code) in cases {
                if low.as_bytes() == pat {
                    return self.b.imm(code);
                }
            }
            return self.b.imm(-1);
        }
        let cstr = self.eval_trimmed_cstr(e);
        let code_s = self.b.alloc_synthetic_local();
        let m1 = self.b.imm(-1);
        self.b.store_local(code_s, m1, StoreKind::I64);
        let done_bb = self.b.new_block();
        for &(pat, code) in cases {
            let eq = self.emit_cstr_eq_ascii_ci(cstr, pat);
            let hit_bb = self.b.new_block();
            let next_bb = self.b.new_block();
            self.b.branch_nonzero(eq, hit_bb, next_bb);
            self.b.switch_to(hit_bb);
            let cv = self.b.imm(code);
            self.b.store_local(code_s, cv, StoreKind::I64);
            self.b.jmp(done_bb);
            self.b.switch_to(next_bb);
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(code_s, LoadKind::I64)
    }

    pub(crate) fn lower_close_stmt(
        &mut self,
        unit: &HirExpr,
        status: Option<&HirExpr>,
        iostat: Option<&HirExpr>,
    ) {
        let u = self.eval_scalar_i64(unit);
        let delete_flag = match status {
            None => None,
            Some(se) => match const_char_upper(se) {
                Some(ref s) if s == "DELETE" => Some(self.b.imm(1)),
                Some(_) => None,
                None => {
                    let cstr = self.eval_trimmed_cstr(se);
                    Some(self.emit_cstr_eq_ascii_ci(cstr, b"delete"))
                }
            },
        };
        let fclose_b =
            self.m
                .ensure_libc_fn("fclose", &[Ty::LongLong as i64], Ty::Int as i64, false);
        let (slot_idx, slot, fp) = self.load_unit_slot_and_fp(u);
        let do_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(fp, do_bb, done_bb);

        self.b.switch_to(do_bb);
        self.b
            .call_ext(fclose_b, alloc::vec![fp], FpMask::EMPTY, false);
        let z = self.b.imm(0);
        self.b.store(slot, z, StoreKind::I64);
        self.emit_reset_slot_mode(slot_idx);
        let names_g = self.m.ensure_unit_names_table();
        let names_base = self.m.emit_runtime_global(&mut self.b, names_g);
        let off = self.b.binop_imm(BinOp::Shl, slot_idx, 3);
        let name_slot = self.b.binop(BinOp::Add, names_base, off);
        let np = self.b.load(name_slot, LoadKind::I64);
        let has_name_bb = self.b.new_block();
        self.b.branch_nonzero(np, has_name_bb, done_bb);

        self.b.switch_to(has_name_bb);
        self.b.store(name_slot, z, StoreKind::I64);
        if let Some(df) = delete_flag {
            let del_bb = self.b.new_block();
            let free_bb = self.b.new_block();
            self.b.branch_nonzero(df, del_bb, free_bb);
            self.b.switch_to(del_bb);
            let remove_b =
                self.m
                    .ensure_libc_fn("remove", &[Ty::LongLong as i64], Ty::Int as i64, false);
            self.b
                .call_ext(remove_b, alloc::vec![np], FpMask::EMPTY, false);
            self.b.jmp(free_bb);
            self.b.switch_to(free_bb);
        }
        self.emit_free(np);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        if let Some(ios) = iostat {
            let z2 = self.b.imm(0);
            self.store_iostat(ios, z2);
        }
    }

    /// `fflush` the stream `fp` of the unit in `slot_idx` unless its last transfer was
    /// input: C17 7.21.5.2 leaves that undefined, and msvcrt then drops the buffered
    /// input without moving the file position back.
    fn emit_flush_unit(&mut self, slot_idx: ValueId, fp: ValueId) {
        let fflush_b =
            self.m
                .ensure_libc_fn("fflush", &[Ty::LongLong as i64], Ty::Int as i64, false);
        let modes_g = self.m.ensure_unit_modes_table();
        let modes_base = self.m.emit_runtime_global(&mut self.b, modes_g);
        let mode_slot = self.b.binop(BinOp::Add, modes_base, slot_idx);
        let mode = self.b.load(mode_slot, LoadKind::U8);
        let after_input = self.b.binop_imm(BinOp::Eq, mode, 1);
        let flush_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(after_input, done_bb, flush_bb);
        self.b.switch_to(flush_bb);
        self.b
            .call_ext(fflush_b, alloc::vec![fp], FpMask::EMPTY, false);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    pub(crate) fn lower_file_pos_stmt(
        &mut self,
        op: FilePosOp,
        unit: &HirExpr,
        iostat: Option<&HirExpr>,
    ) {
        let u = self.eval_scalar_i64(unit);
        let (slot_idx, _, fp) = self.load_unit_slot_and_fp(u);
        if op == FilePosOp::Flush {
            let fflush_b =
                self.m
                    .ensure_libc_fn("fflush", &[Ty::LongLong as i64], Ty::Int as i64, false);
            let file_bb = self.b.new_block();
            let std_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(fp, file_bb, std_bb);
            self.b.switch_to(file_bb);
            self.emit_flush_unit(slot_idx, fp);
            self.b.jmp(done_bb);
            self.b.switch_to(std_bb);
            let out = self.m.emit_stdout_stream(&mut self.b);
            self.b
                .call_ext(fflush_b, alloc::vec![out], FpMask::EMPTY, false);
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
            if let Some(ios) = iostat {
                let z = self.b.imm(0);
                self.store_iostat(ios, z);
            }
            return;
        }
        let do_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(fp, do_bb, done_bb);

        self.b.switch_to(do_bb);
        match op {
            FilePosOp::Rewind => {
                let rewind_b = self
                    .m
                    .ensure_libc_fn("rewind", &[Ty::LongLong as i64], 0, false);
                self.b
                    .call_ext(rewind_b, alloc::vec![fp], FpMask::EMPTY, false);
                self.emit_reset_slot_mode(slot_idx);
            }
            FilePosOp::Endfile | FilePosOp::Flush => self.emit_flush_unit(slot_idx, fp),
            FilePosOp::Backspace => {
                let bs_pc = ensure_io_backspace(self.m);
                self.b.call(
                    bs_pc,
                    alloc::vec![fp],
                    1,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
            }
        }
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        if let Some(ios) = iostat {
            let z = self.b.imm(0);
            self.store_iostat(ios, z);
        }
    }

    pub(crate) fn lower_inquire_stmt(
        &mut self,
        unit: Option<&HirExpr>,
        file: Option<&HirExpr>,
        exist: Option<&HirExpr>,
        opened: Option<&HirExpr>,
        size: Option<&HirExpr>,
        iostat: Option<&HirExpr>,
    ) {
        if let Some(ios) = iostat {
            let z = self.b.imm(0);
            self.store_iostat(ios, z);
        }
        let file_cstr = file
            .filter(|_| exist.is_some() || opened.is_some() || size.is_some())
            .map(|fe| self.eval_trimmed_cstr(fe));
        let unit_fp = unit
            .filter(|_| opened.is_some() || (file.is_none() && size.is_some()))
            .map(|ue| {
                let u = self.eval_scalar_i64(ue);
                self.load_unit_slot_and_fp(u).2
            });

        if let Some(ex) = exist {
            if let Some(cstr) = file_cstr {
                let fclose_b =
                    self.m
                        .ensure_libc_fn("fclose", &[Ty::LongLong as i64], Ty::Int as i64, false);
                let fp = self.emit_unit_open(Some(cstr), UnitAccess::Read);
                let has = self.b.binop_imm(BinOp::Ne, fp, 0);
                let cl_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(has, cl_bb, done_bb);
                self.b.switch_to(cl_bb);
                self.b
                    .call_ext(fclose_b, alloc::vec![fp], FpMask::EMPTY, false);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                self.store_iostat(ex, has);
            } else {
                let one = self.b.imm(1);
                self.store_iostat(ex, one);
            }
        }
        if let Some(op) = opened {
            if let Some(fp) = unit_fp {
                let is_open = self.b.binop_imm(BinOp::Ne, fp, 0);
                self.store_iostat(op, is_open);
            } else if let Some(cstr) = file_cstr {
                let names_g = self.m.ensure_unit_names_table();
                let strcmp_b = self.m.ensure_libc_fn(
                    "strcmp",
                    &[Ty::LongLong as i64, Ty::LongLong as i64],
                    Ty::Int as i64,
                    false,
                );
                let found_s = self.b.alloc_synthetic_local();
                let idx_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(found_s, z, StoreKind::I64);
                self.b.store_local(idx_s, z, StoreKind::I64);
                let head_bb = self.b.new_block();
                let body_bb = self.b.new_block();
                let cmp_bb = self.b.new_block();
                let hit_bb = self.b.new_block();
                let next_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.jmp(head_bb);

                self.b.switch_to(head_bb);
                let iv = self.b.load_local(idx_s, LoadKind::I64);
                let lt = self.b.binop_imm(BinOp::Lt, iv, TOTAL_UNIT_SLOTS);
                self.b.branch_nonzero(lt, body_bb, done_bb);

                self.b.switch_to(body_bb);
                let names_base = self.m.emit_runtime_global(&mut self.b, names_g);
                let off = self.b.binop_imm(BinOp::Shl, iv, 3);
                let nslot = self.b.binop(BinOp::Add, names_base, off);
                let np = self.b.load(nslot, LoadKind::I64);
                self.b.branch_nonzero(np, cmp_bb, next_bb);

                self.b.switch_to(cmp_bb);
                let cmp = self
                    .b
                    .call_ext(strcmp_b, alloc::vec![np, cstr], FpMask::EMPTY, false);
                let cmp64 = self.b.extend(cmp, LoadKind::I32);
                let eq = self.b.binop_imm(BinOp::Eq, cmp64, 0);
                self.b.branch_nonzero(eq, hit_bb, next_bb);

                self.b.switch_to(hit_bb);
                let one = self.b.imm(1);
                self.b.store_local(found_s, one, StoreKind::I64);
                self.b.jmp(done_bb);

                self.b.switch_to(next_bb);
                let ni = self.b.binop_imm(BinOp::Add, iv, 1);
                self.b.store_local(idx_s, ni, StoreKind::I64);
                self.b.jmp(head_bb);

                self.b.switch_to(done_bb);
                let found = self.b.load_local(found_s, LoadKind::I64);
                self.store_iostat(op, found);
            } else {
                let z = self.b.imm(0);
                self.store_iostat(op, z);
            }
        }
        if let Some(sz_expr) = size {
            let sz_s = self.b.alloc_synthetic_local();
            let m1 = self.b.imm(-1);
            self.b.store_local(sz_s, m1, StoreKind::I64);
            let fseek_b = self.m.ensure_libc_fn(
                "fseek",
                &[Ty::LongLong as i64, Ty::LongLong as i64, Ty::Int as i64],
                Ty::Int as i64,
                false,
            );
            let z = self.b.imm(0);
            let seek_end = self.b.imm(2);
            if let Some(cstr) = file_cstr {
                let fclose_b =
                    self.m
                        .ensure_libc_fn("fclose", &[Ty::LongLong as i64], Ty::Int as i64, false);
                let fp = self.emit_unit_open(Some(cstr), UnitAccess::Read);
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(fp, ok_bb, done_bb);
                self.b.switch_to(ok_bb);
                self.b
                    .call_ext(fseek_b, alloc::vec![fp, z, seek_end], FpMask::EMPTY, false);
                let sz = emit_ftell_i64(self.m, &mut self.b, fp);
                self.b.store_local(sz_s, sz, StoreKind::I64);
                self.b
                    .call_ext(fclose_b, alloc::vec![fp], FpMask::EMPTY, false);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            } else if let Some(fp) = unit_fp {
                // The seek to the end delivers pending output before the size is read.
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(fp, ok_bb, done_bb);
                self.b.switch_to(ok_bb);
                let cur = emit_ftell_i64(self.m, &mut self.b, fp);
                self.b
                    .call_ext(fseek_b, alloc::vec![fp, z, seek_end], FpMask::EMPTY, false);
                let sz = emit_ftell_i64(self.m, &mut self.b, fp);
                self.b
                    .call_ext(fseek_b, alloc::vec![fp, cur, z], FpMask::EMPTY, false);
                self.b.store_local(sz_s, sz, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
            let final_sz = self.b.load_local(sz_s, LoadKind::I64);
            self.store_iostat(sz_expr, final_sz);
        }
    }

    /// Convert a Fortran CHARACTER expression into a trimmed NUL-terminated stack C string.
    pub(crate) fn eval_trimmed_cstr(&mut self, expr: &HirExpr) -> ValueId {
        let RVal::Char { ptr, len } = self.eval_expr(expr) else {
            let empty = self.m.intern_cstr("");
            return self.b.imm_data(empty);
        };
        let lt_pc = super::runtime::ensure_len_trim(self.m);
        let tlen = self.b.call(
            lt_pc,
            alloc::vec![ptr, len],
            2,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        let buf_slot = self.b.alloc_synthetic_struct(512, 8);
        let buf = self.b.local_addr(buf_slot);
        let cl = self.clamp_max_i64(tlen, 511);
        let n = self.clamp_min_i64(cl, 0);
        self.emit_guarded_memcpy(buf, ptr, n);
        let end_p = self.b.binop(BinOp::Add, buf, n);
        let nul = self.b.imm(0);
        self.b.store(end_p, nul, StoreKind::I8);
        buf
    }
}
