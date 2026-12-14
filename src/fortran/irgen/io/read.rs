//! Fortran formatted, list-directed, internal-file, unformatted, and `NAMELIST` `READ` lowering.

use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{BinOp, BlockId, FpMask, LoadKind, StoreKind, ValueId};
use crate::c5::token::Ty;

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::super::expr::RVal;
use super::super::load_store_for_scalar;
use super::super::runtime::{
    emit_ftell_i64, ensure_io_direct_read, ensure_io_direct_seek, ensure_io_readline,
    ensure_next_token, ensure_nml_scan, ensure_parse_real, ensure_str_copy,
};
use super::super::stmt::FuncIrGen;
use super::format::{
    FmtItem, FmtPlan, build_fmt_plan, fixed_read_width, flatten_format, parse_format_spec,
};

/// Record refill source for formatted and list-directed `READ`.
#[derive(Clone, Copy)]
enum ReadSource {
    Unit(ValueId),
    /// A direct-access connection read from record `*rec_slot` on; a record that does
    /// not exist sets `*err_slot`.
    Direct {
        unit: ValueId,
        rec_slot: i64,
        err_slot: i64,
    },
    InternalScalar,
    InternalArray {
        desc_ptr: ValueId,
        rank: usize,
        total_elems: ValueId,
        rec_len: ValueId,
        rec_idx_slot: i64,
    },
}

impl<'a, 'm> FuncIrGen<'a, 'm> {
    /// Lower a `READ` statement (list-directed, formatted, internal-file, or unformatted).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lower_read_stmt(
        &mut self,
        unit: &HirIoUnit,
        fmt: &HirIoFmt,
        iostat: Option<&HirExpr>,
        end_label: Option<u32>,
        err_label: Option<u32>,
        rec: Option<&HirExpr>,
        items: &[HirIoItem],
    ) {
        let read_sp = self.save_alloca_stack();
        if let Some(ios) = iostat {
            let z = self.b.imm(0);
            self.store_iostat(ios, z);
        }

        // Unformatted binary read.
        if matches!(fmt, HirIoFmt::Unformatted) {
            if let HirIoUnit::UnitNum(ue) = unit {
                let u = self.eval_scalar_i64(ue);
                let status_s = self.b.alloc_synthetic_local();
                // A direct-access READ positions at its record, which has to exist.
                let direct = rec.map(|re| {
                    let r = self.eval_scalar_i64(re);
                    let recl = self.emit_direct_seek(u, r, 1);
                    let missing = self.b.binop_imm(BinOp::Eq, recl, 0);
                    self.b.store_local(status_s, missing, StoreKind::I64);
                    (r, recl)
                });
                if direct.is_none() {
                    self.emit_sync_unit_mode(u, 1);
                    let z = self.b.imm(0);
                    self.b.store_local(status_s, z, StoreKind::I64);
                }
                let (_, _, fp) = self.load_unit_slot_and_fp(u);
                let ok_bb = self.b.new_block();
                let bad_bb = self.b.new_block();
                let after_bb = self.b.new_block();
                self.b.branch_nonzero(fp, ok_bb, bad_bb);
                self.b.switch_to(bad_bb);
                let one = self.b.imm(1);
                self.b.store_local(status_s, one, StoreKind::I64);
                self.b.jmp(after_bb);
                self.b.switch_to(ok_bb);
                for it in items {
                    self.emit_unformatted_read_item(fp, it, status_s);
                }
                // An input list longer than the record is an error (F2018 12.6.4.5.1).
                if let Some((r, recl)) = direct {
                    let pos = emit_ftell_i64(self.m, &mut self.b, fp);
                    let end = self.b.binop(BinOp::Mul, r, recl);
                    let over = self.b.binop(BinOp::Gt, pos, end);
                    let st = self.b.load_local(status_s, LoadKind::I64);
                    let failed = self.b.binop_imm(BinOp::Ne, st, 0);
                    let bad = self.b.binop(BinOp::Or, failed, over);
                    self.b.store_local(status_s, bad, StoreKind::I64);
                }
                self.b.jmp(after_bb);
                self.b.switch_to(after_bb);
                let st = self.b.load_local(status_s, LoadKind::I64);
                if let Some(ios) = iostat {
                    self.store_iostat(ios, st);
                } else if direct.is_some() && err_label.is_none() {
                    self.emit_exit_on_error(st);
                }
                self.restore_alloca_stack(read_sp);
                if let Some(elbl) = end_label {
                    let is_eof = self.b.binop_imm(BinOp::Lt, st, 0);
                    self.emit_branch_to_label(is_eof, elbl);
                }
                if let Some(errlbl) = err_label {
                    let is_err = self.b.binop_imm(BinOp::Gt, st, 0);
                    self.emit_branch_to_label(is_err, errlbl);
                }
                return;
            }
            self.restore_alloca_stack(read_sp);
            return;
        }

        // Prepare line buffer + cursor (4096-byte stack buffer).
        let line_slot = self.b.alloc_synthetic_struct(4096, 8);
        let line_buf = self.b.local_addr(line_slot);
        let cur_slot = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(cur_slot, z, StoreKind::I64);
        let cur_ptr = self.b.local_addr(cur_slot);
        let eof_hit_s = self.b.alloc_synthetic_local();
        self.b.store_local(eof_hit_s, z, StoreKind::I64);
        let slash_hit_s = self.b.alloc_synthetic_local();
        self.b.store_local(slash_hit_s, z, StoreKind::I64);
        let err_hit_s = self.b.alloc_synthetic_local();
        self.b.store_local(err_hit_s, z, StoreKind::I64);
        let after_read_bb = self.b.new_block();

        let mut owned_read_buf: Option<ValueId> = None;
        let read_src: ReadSource = match unit {
            HirIoUnit::InternalString(se) => {
                if se.ty.is_array() {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(se)
                    else {
                        self.restore_alloca_stack(read_sp);
                        return;
                    };
                    owned_read_buf = owned_buf;
                    let rank = se.ty.rank();
                    let rec_len = self.load_desc_elem_size(desc_ptr);
                    let total_elems = self.emit_desc_total_elems(desc_ptr, rank);
                    let rec_idx_slot = self.b.alloc_synthetic_local();
                    self.b.store_local(rec_idx_slot, z, StoreKind::I64);
                    let has_any = self.b.binop_imm(BinOp::Gt, total_elems, 0);
                    let ok_bb = self.b.new_block();
                    let eof_bb = self.b.new_block();
                    self.b.branch_nonzero(has_any, ok_bb, eof_bb);
                    self.b.switch_to(eof_bb);
                    let m1 = self.b.imm(-1);
                    if let Some(ios) = iostat {
                        self.store_iostat(ios, m1);
                    }
                    self.emit_read_jump_or_after(end_label, owned_read_buf, read_sp, after_read_bb);
                    self.b.switch_to(ok_bb);
                    let p0 = self.emit_desc_elem_at_linear(desc_ptr, rank, z);
                    let cl = self.clamp_max_i64(rec_len, 4095);
                    let n = self.clamp_min_i64(cl, 0);
                    self.emit_guarded_memcpy(line_buf, p0, n);
                    let end_p = self.b.binop(BinOp::Add, line_buf, n);
                    let nul = self.b.imm(0);
                    self.b.store(end_p, nul, StoreKind::I8);
                    let one = self.b.imm(1);
                    self.b.store_local(rec_idx_slot, one, StoreKind::I64);
                    ReadSource::InternalArray {
                        desc_ptr,
                        rank,
                        total_elems,
                        rec_len,
                        rec_idx_slot,
                    }
                } else {
                    let RVal::Char { ptr, len } = self.eval_expr(se) else {
                        self.restore_alloca_stack(read_sp);
                        return;
                    };
                    let cl = self.clamp_max_i64(len, 4095);
                    let n = self.clamp_min_i64(cl, 0);
                    self.emit_guarded_memcpy(line_buf, ptr, n);
                    let end_p = self.b.binop(BinOp::Add, line_buf, n);
                    let nul = self.b.imm(0);
                    self.b.store(end_p, nul, StoreKind::I8);
                    ReadSource::InternalScalar
                }
            }
            HirIoUnit::Stdin | HirIoUnit::Stdout | HirIoUnit::UnitNum(_) => {
                let u = match unit {
                    HirIoUnit::UnitNum(ue) => self.eval_scalar_i64(ue),
                    _ => self.b.imm(5),
                };
                if matches!(unit, HirIoUnit::UnitNum(_)) {
                    let is_stdin = self.b.binop_imm(BinOp::Eq, u, 5);
                    let chk_open_bb = self.b.new_block();
                    let bad_unit_bb = self.b.new_block();
                    let ready_bb = self.b.new_block();
                    self.b.branch_nonzero(is_stdin, ready_bb, chk_open_bb);
                    self.b.switch_to(chk_open_bb);
                    let (_, _, fp) = self.load_unit_slot_and_fp(u);
                    self.b.branch_nonzero(fp, ready_bb, bad_unit_bb);
                    self.b.switch_to(bad_unit_bb);
                    let one = self.b.imm(1);
                    if let Some(ios) = iostat {
                        self.store_iostat(ios, one);
                    }
                    self.emit_read_jump_or_after(err_label, None, read_sp, after_read_bb);
                    self.b.switch_to(ready_bb);
                }
                if let Some(re) = rec {
                    let r = self.eval_scalar_i64(re);
                    let rec_slot = self.b.alloc_synthetic_local();
                    self.b.store_local(rec_slot, r, StoreKind::I64);
                    let src = ReadSource::Direct {
                        unit: u,
                        rec_slot,
                        err_slot: err_hit_s,
                    };
                    let got = self.emit_refill_line_buf(line_buf, cur_ptr, src);
                    let ok_bb = self.b.new_block();
                    let missing_bb = self.b.new_block();
                    self.b.branch_nonzero(got, ok_bb, missing_bb);
                    self.b.switch_to(missing_bb);
                    let one = self.b.imm(1);
                    match iostat {
                        Some(ios) => self.store_iostat(ios, one),
                        None if err_label.is_none() => self.emit_exit_on_error(one),
                        None => {}
                    }
                    self.emit_read_jump_or_after(err_label, None, read_sp, after_read_bb);
                    self.b.switch_to(ok_bb);
                    src
                } else {
                    self.emit_sync_unit_mode(u, 1);
                    let rl_pc = ensure_io_readline(self.m);
                    let cap = self.b.imm(4096);
                    let got = self.b.call(
                        rl_pc,
                        alloc::vec![u, line_buf, cap],
                        3,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                    let is_eof = self.b.binop_imm(BinOp::Lt, got, 0);
                    let eof_bb = self.b.new_block();
                    let ok_bb = self.b.new_block();
                    self.b.branch_nonzero(is_eof, eof_bb, ok_bb);
                    self.b.switch_to(eof_bb);
                    let m1 = self.b.imm(-1);
                    if let Some(ios) = iostat {
                        self.store_iostat(ios, m1);
                    }
                    self.emit_read_jump_or_after(end_label, None, read_sp, after_read_bb);
                    self.b.switch_to(ok_bb);
                    ReadSource::Unit(u)
                }
            }
        };

        if let HirIoFmt::Namelist { group, entries } = fmt {
            self.emit_namelist_read(
                line_buf, cur_ptr, read_src, eof_hit_s, err_hit_s, group, entries,
            );
        } else if let Some(spec) = self.resolve_const_fmt_spec(fmt) {
            let parsed = parse_format_spec(&spec);
            let (flat, revert_idx) = flatten_format(&parsed);
            let plan = build_fmt_plan(&flat, revert_idx);
            let step_s = self.b.alloc_synthetic_local();
            let z0 = self.b.imm(0);
            self.b.store_local(step_s, z0, StoreKind::I64);
            for it in items {
                self.emit_read_item(
                    line_buf,
                    cur_ptr,
                    read_src,
                    eof_hit_s,
                    slash_hit_s,
                    err_hit_s,
                    it,
                    Some((&plan, step_s)),
                );
            }
            self.emit_formatted_read_trail(line_buf, cur_ptr, read_src, eof_hit_s, &plan, step_s);
        } else {
            for it in items {
                self.emit_read_item(
                    line_buf,
                    cur_ptr,
                    read_src,
                    eof_hit_s,
                    slash_hit_s,
                    err_hit_s,
                    it,
                    None,
                );
            }
        }
        let hit_err = self.b.load_local(err_hit_s, LoadKind::I64);
        let mid_err_bb = self.b.new_block();
        let chk_eof_bb = self.b.new_block();
        self.b.branch_nonzero(hit_err, mid_err_bb, chk_eof_bb);
        self.b.switch_to(mid_err_bb);
        if let Some(ios) = iostat {
            let one = self.b.imm(1);
            self.store_iostat(ios, one);
        } else if rec.is_some() && err_label.is_none() {
            let one = self.b.imm(1);
            self.emit_exit_on_error(one);
        }
        self.emit_read_jump_or_after(err_label, owned_read_buf, read_sp, after_read_bb);
        self.b.switch_to(chk_eof_bb);
        let hit_eof = self.b.load_local(eof_hit_s, LoadKind::I64);
        let mid_eof_bb = self.b.new_block();
        self.b.branch_nonzero(hit_eof, mid_eof_bb, after_read_bb);
        self.b.switch_to(mid_eof_bb);
        if let Some(ios) = iostat {
            let m1 = self.b.imm(-1);
            self.store_iostat(ios, m1);
        }
        self.emit_read_jump_or_after(end_label, owned_read_buf, read_sp, after_read_bb);
        self.b.switch_to(after_read_bb);
        if let Some(ob) = owned_read_buf {
            self.emit_free(ob);
        }
        self.restore_alloca_stack(read_sp);
    }

    /// Position `unit` at record `rec` of its direct-access connection for a transfer in
    /// direction `mode` (1 = read, 2 = write); a record read has to exist. Returns the
    /// record length, 0 when the record cannot be transferred.
    fn emit_direct_seek(&mut self, unit: ValueId, rec: ValueId, mode: i64) -> ValueId {
        let seek_pc = ensure_io_direct_seek(self.m);
        let mode_v = self.b.imm(mode);
        let need = self.b.imm(i64::from(mode == 1));
        self.b.call(
            seek_pc,
            alloc::vec![unit, rec, mode_v, need],
            4,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        )
    }

    fn emit_read_jump_or_after(
        &mut self,
        label: Option<u32>,
        owned_read_buf: Option<ValueId>,
        read_sp: i64,
        after_read_bb: BlockId,
    ) {
        if let Some(lbl) = label {
            if let Some(ob) = owned_read_buf {
                self.emit_free(ob);
            }
            self.restore_alloca_stack(read_sp);
            self.emit_unwind_blocks_for_label(lbl);
            let tb = self.get_or_create_label_block(lbl);
            self.b.jmp(tb);
        } else {
            self.b.jmp(after_read_bb);
        }
    }

    fn emit_formatted_read_trail(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        plan: &FmtPlan,
        step_s: i64,
    ) {
        let count_nl = |items: &[FmtItem]| {
            items
                .iter()
                .filter(|it| matches!(it, FmtItem::Newline))
                .count()
        };
        let tail_nls = count_nl(&plan.tail_trail);
        let active_runs: Vec<(usize, usize, usize)> = plan
            .runs
            .iter()
            .filter_map(|r| {
                let n = count_nl(&r.step.trail_items);
                (n > 0).then_some((r.start_idx, r.end_idx, n))
            })
            .collect();
        self.emit_fmt_trail_dispatch(
            plan,
            step_s,
            tail_nls > 0,
            &active_runs,
            |this| {
                for _ in 0..tail_nls {
                    this.emit_read_next_record(line_buf, cur_ptr, src, eof_hit_s);
                }
            },
            |this, &nls| {
                for _ in 0..nls {
                    this.emit_read_next_record(line_buf, cur_ptr, src, eof_hit_s);
                }
            },
        );
    }

    /// Refill `line_buf` from the next record of `src`, resetting `*cur_ptr = 0`.
    /// Returns `1` on success, `0` on EOF (with `line_buf[0] = 0`).
    fn emit_refill_line_buf(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
    ) -> ValueId {
        match src {
            ReadSource::Direct {
                unit,
                rec_slot,
                err_slot,
            } => {
                let rd_pc = ensure_io_direct_read(self.m);
                let rec = self.b.load_local(rec_slot, LoadKind::I64);
                let cap = self.b.imm(4096);
                let got = self.b.call(
                    rd_pc,
                    alloc::vec![unit, rec, line_buf, cap],
                    4,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                let next = self.b.binop_imm(BinOp::Add, rec, 1);
                self.b.store_local(rec_slot, next, StoreKind::I64);
                let z = self.b.imm(0);
                self.b.store(cur_ptr, z, StoreKind::I64);
                let ok = self.b.binop_imm(BinOp::Ge, got, 0);
                let missing_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(ok, done_bb, missing_bb);
                self.b.switch_to(missing_bb);
                self.b.store(line_buf, z, StoreKind::I8);
                let one = self.b.imm(1);
                self.b.store_local(err_slot, one, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                ok
            }
            ReadSource::Unit(u) => {
                let rl_pc = ensure_io_readline(self.m);
                let cap = self.b.imm(4096);
                let got = self.b.call(
                    rl_pc,
                    alloc::vec![u, line_buf, cap],
                    3,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                let z = self.b.imm(0);
                self.b.store(cur_ptr, z, StoreKind::I64);
                let ok = self.b.binop_imm(BinOp::Ge, got, 0);
                let clear_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(ok, done_bb, clear_bb);
                self.b.switch_to(clear_bb);
                self.b.store(line_buf, z, StoreKind::I8);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                ok
            }
            ReadSource::InternalScalar => self.b.imm(0),
            ReadSource::InternalArray {
                desc_ptr,
                rank,
                total_elems,
                rec_len,
                rec_idx_slot,
            } => {
                let idx = self.b.load_local(rec_idx_slot, LoadKind::I64);
                let has_more = self.b.binop(BinOp::Lt, idx, total_elems);
                let load_bb = self.b.new_block();
                let eof_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(has_more, load_bb, eof_bb);

                self.b.switch_to(load_bb);
                let p = self.emit_desc_elem_at_linear(desc_ptr, rank, idx);
                let cl = self.clamp_max_i64(rec_len, 4095);
                let n = self.clamp_min_i64(cl, 0);
                self.emit_guarded_memcpy(line_buf, p, n);
                let end_p = self.b.binop(BinOp::Add, line_buf, n);
                let z = self.b.imm(0);
                self.b.store(end_p, z, StoreKind::I8);
                self.b.store(cur_ptr, z, StoreKind::I64);
                let nidx = self.b.binop_imm(BinOp::Add, idx, 1);
                self.b.store_local(rec_idx_slot, nidx, StoreKind::I64);
                self.b.jmp(done_bb);

                self.b.switch_to(eof_bb);
                let z2 = self.b.imm(0);
                self.b.store(line_buf, z2, StoreKind::I8);
                self.b.jmp(done_bb);

                self.b.switch_to(done_bb);
                has_more
            }
        }
    }

    fn emit_read_next_record(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
    ) {
        let already_eof = self.b.load_local(eof_hit_s, LoadKind::I64);
        let run_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_zero(already_eof, run_bb, done_bb);
        self.b.switch_to(run_bb);
        let ok = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        let set_eof_bb = self.b.new_block();
        self.b.branch_nonzero(ok, done_bb, set_eof_bb);
        self.b.switch_to(set_eof_bb);
        let one = self.b.imm(1);
        self.b.store_local(eof_hit_s, one, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    fn emit_read_non_data_list(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        items: &[FmtItem],
    ) {
        for it in items {
            match it {
                FmtItem::Spaces(n) => {
                    let cur = self.b.load(cur_ptr, LoadKind::I64);
                    let p = self.b.binop(BinOp::Add, line_buf, cur);
                    let strlen_b = self.m.ensure_libc_fn(
                        "strlen",
                        &[Ty::LongLong as i64],
                        Ty::LongLong as i64,
                        false,
                    );
                    let avail = self
                        .b
                        .call_ext(strlen_b, alloc::vec![p], FpMask::EMPTY, false);
                    let step_v = self.b.imm(*n as i64);
                    let step = self.min_i64(avail, step_v);
                    let nc = self.b.binop(BinOp::Add, cur, step);
                    self.b.store(cur_ptr, nc, StoreKind::I64);
                }
                FmtItem::Tab { col } => {
                    let strlen_b = self.m.ensure_libc_fn(
                        "strlen",
                        &[Ty::LongLong as i64],
                        Ty::LongLong as i64,
                        false,
                    );
                    let total =
                        self.b
                            .call_ext(strlen_b, alloc::vec![line_buf], FpMask::EMPTY, false);
                    let target = self.b.imm(col.saturating_sub(1) as i64);
                    let nc = self.min_i64(total, target);
                    self.b.store(cur_ptr, nc, StoreKind::I64);
                }
                FmtItem::TabLeft(n) => {
                    let cur = self.b.load(cur_ptr, LoadKind::I64);
                    let raw = self.b.binop_imm(BinOp::Sub, cur, *n as i64);
                    let nc = self.clamp_min_i64(raw, 0);
                    self.b.store(cur_ptr, nc, StoreKind::I64);
                }
                FmtItem::Newline => {
                    self.emit_read_next_record(line_buf, cur_ptr, src, eof_hit_s);
                }
                _ => {}
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_fixed_width_read(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        eof_hit_s: i64,
        err_hit_s: i64,
        w: usize,
        dst: ValueId,
        base: BaseType,
    ) {
        let already_eof = self.b.load_local(eof_hit_s, LoadKind::I64);
        let run_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_zero(already_eof, run_bb, done_bb);
        self.b.switch_to(run_bb);

        let tok_slot = self.b.alloc_synthetic_struct(256, 8);
        let tok = self.b.local_addr(tok_slot);
        let wv = self.b.imm((w.min(255)) as i64);
        let cur = self.b.load(cur_ptr, LoadKind::I64);
        let src = self.b.binop(BinOp::Add, line_buf, cur);
        let strlen_b =
            self.m
                .ensure_libc_fn("strlen", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
        let avail = self
            .b
            .call_ext(strlen_b, alloc::vec![src], FpMask::EMPTY, false);
        let n = self.min_i64(avail, wv);
        self.emit_guarded_memcpy(tok, src, n);
        let end_p = self.b.binop(BinOp::Add, tok, n);
        let nul = self.b.imm(0);
        self.b.store(end_p, nul, StoreKind::I8);
        let nc = self.b.binop(BinOp::Add, cur, n);
        self.b.store(cur_ptr, nc, StoreKind::I64);
        self.parse_token_into_ptr(tok, n, dst, base, None, err_hit_s, true);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_formatted_read_with_desc(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        slash_hit_s: i64,
        err_hit_s: i64,
        dst: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
        desc: &FmtItem,
    ) {
        if base.is_character() && matches!(desc, FmtItem::Char { .. } | FmtItem::General { .. }) {
            let width = match desc {
                FmtItem::Char { width } => *width,
                FmtItem::General { width, .. } => (*width > 0).then_some(*width),
                _ => None,
            };
            let already_eof = self.b.load_local(eof_hit_s, LoadKind::I64);
            let run_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_zero(already_eof, run_bb, done_bb);
            self.b.switch_to(run_bb);
            let dlen = char_len.unwrap_or_else(|| match base {
                BaseType::Character(CharLen::Const(n)) => self.b.imm(n as i64),
                _ => self.b.imm(1),
            });
            let field_w = width.map_or(dlen, |w| self.b.imm(w as i64));
            let cur = self.b.load(cur_ptr, LoadKind::I64);
            let p_src = self.b.binop(BinOp::Add, line_buf, cur);
            let strlen_b =
                self.m
                    .ensure_libc_fn("strlen", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
            let avail = self
                .b
                .call_ext(strlen_b, alloc::vec![p_src], FpMask::EMPTY, false);
            let raw_slen = self.min_i64(avail, field_w);
            let slen = self.clamp_min_i64(raw_slen, 0);
            let raw_skip = self.b.binop(BinOp::Sub, field_w, dlen);
            let skip0 = self.clamp_min_i64(raw_skip, 0);
            let skip = self.min_i64(skip0, slen);
            let copy_src = self.b.binop(BinOp::Add, p_src, skip);
            let copy_len = self.b.binop(BinOp::Sub, slen, skip);
            let cp_pc = ensure_str_copy(self.m);
            self.b.call(
                cp_pc,
                alloc::vec![dst, dlen, copy_src, copy_len],
                4,
                false,
                FpMask::EMPTY,
                CallConv::Target,
            );
            let nc = self.b.binop(BinOp::Add, cur, slen);
            self.b.store(cur_ptr, nc, StoreKind::I64);
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
            return;
        }
        if let Some(w) = fixed_read_width(Some(desc)) {
            self.emit_fixed_width_read(line_buf, cur_ptr, eof_hit_s, err_hit_s, w, dst, base);
            return;
        }
        self.read_one_token_into(
            line_buf,
            cur_ptr,
            src,
            eof_hit_s,
            slash_hit_s,
            err_hit_s,
            dst,
            base,
            char_len,
        );
    }

    pub(super) fn derived_scalar_field_ptr_and_len(
        &mut self,
        f: &DerivedField,
        fptr: ValueId,
    ) -> (ValueId, Option<ValueId>) {
        if f.is_allocatable || f.is_pointer {
            let p = self.b.load(fptr, LoadKind::I64);
            let cl = if matches!(f.ty.base, BaseType::Character(CharLen::Deferred)) {
                let lp = self.b.binop_imm(BinOp::Add, fptr, 8);
                Some(self.b.load(lp, LoadKind::I64))
            } else {
                None
            };
            (p, cl)
        } else {
            (fptr, None)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_read_ptr(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        slash_hit_s: i64,
        err_hit_s: i64,
        dst: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
        fmt: Option<(&FmtPlan, i64)>,
        depth: usize,
    ) {
        if let BaseType::Derived(did) = base {
            self.emit_derived_leaf_foreach(did, dst, depth, &mut |this, ep, bt, cl| {
                this.emit_read_ptr(
                    line_buf,
                    cur_ptr,
                    src,
                    eof_hit_s,
                    slash_hit_s,
                    err_hit_s,
                    ep,
                    bt,
                    cl,
                    fmt,
                    depth + 1,
                );
            });
            return;
        }
        let Some((plan, step_s)) = fmt else {
            self.read_one_token_into(
                line_buf,
                cur_ptr,
                src,
                eof_hit_s,
                slash_hit_s,
                err_hit_s,
                dst,
                base,
                char_len,
            );
            return;
        };
        if let BaseType::Complex(k) = base {
            let rbt = BaseType::Real(k);
            self.emit_read_ptr(
                line_buf,
                cur_ptr,
                src,
                eof_hit_s,
                slash_hit_s,
                err_hit_s,
                dst,
                rbt,
                None,
                fmt,
                depth,
            );
            let im_ptr = self.b.binop_imm(BinOp::Add, dst, i64::from(k));
            self.emit_read_ptr(
                line_buf,
                cur_ptr,
                src,
                eof_hit_s,
                slash_hit_s,
                err_hit_s,
                im_ptr,
                rbt,
                None,
                fmt,
                depth,
            );
            return;
        }
        if plan.runs.is_empty() {
            self.read_one_token_into(
                line_buf,
                cur_ptr,
                src,
                eof_hit_s,
                slash_hit_s,
                err_hit_s,
                dst,
                base,
                char_len,
            );
            return;
        }

        let already_eof = self.b.load_local(eof_hit_s, LoadKind::I64);
        let run_bb = self.b.new_block();
        let exit_bb = self.b.new_block();
        self.b.branch_zero(already_eof, run_bb, exit_bb);
        self.b.switch_to(run_bb);

        self.emit_fmt_dyn_dispatch(
            plan,
            step_s,
            |this| {
                this.emit_read_non_data_list(line_buf, cur_ptr, src, eof_hit_s, &plan.tail_revert);
                this.emit_read_next_record(line_buf, cur_ptr, src, eof_hit_s);
            },
            |this, st| {
                this.emit_read_non_data_list(line_buf, cur_ptr, src, eof_hit_s, &st.data_prefix);
                this.emit_formatted_read_with_desc(
                    line_buf,
                    cur_ptr,
                    src,
                    eof_hit_s,
                    slash_hit_s,
                    err_hit_s,
                    dst,
                    base,
                    char_len,
                    &st.data,
                );
            },
        );
        self.b.jmp(exit_bb);
        self.b.switch_to(exit_bb);
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_read_item(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        slash_hit_s: i64,
        err_hit_s: i64,
        item: &HirIoItem,
        fmt: Option<(&FmtPlan, i64)>,
    ) {
        match item {
            HirIoItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                self.emit_implied_do_loop(*var, start, end, step.as_ref(), |this| {
                    for sub in items {
                        this.emit_read_item(
                            line_buf,
                            cur_ptr,
                            src,
                            eof_hit_s,
                            slash_hit_s,
                            err_hit_s,
                            sub,
                            fmt,
                        );
                    }
                });
            }
            HirIoItem::Expr(e) => {
                if let Some(vm) = self.find_vector_subscript(e) {
                    if let Some(sec) = self.prepare_vector_section(&vm, true) {
                        let bt = e.ty.base;
                        let cl = bt.is_character().then_some(sec.esz);
                        self.emit_vector_section_loop(&sec.dims, sec.base_ptr, |this, elem_ptr| {
                            this.emit_read_ptr(
                                line_buf,
                                cur_ptr,
                                src,
                                eof_hit_s,
                                slash_hit_s,
                                err_hit_s,
                                elem_ptr,
                                bt,
                                cl,
                                fmt,
                                0,
                            );
                        });
                        self.free_vector_section(sec);
                    }
                    return;
                }
                if e.ty.is_array() {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(e)
                    else {
                        return;
                    };
                    let bt = e.ty.base;
                    let esz = self.load_desc_elem_size(desc_ptr);
                    let cl = bt.is_character().then_some(esz);
                    self.emit_array_foreach(desc_ptr, e.ty.rank(), |this, elem_ptr| {
                        this.emit_read_ptr(
                            line_buf,
                            cur_ptr,
                            src,
                            eof_hit_s,
                            slash_hit_s,
                            err_hit_s,
                            elem_ptr,
                            bt,
                            cl,
                            fmt,
                            0,
                        );
                    });
                    if let Some(ob) = owned_buf {
                        self.emit_free(ob);
                    }
                    return;
                }
                if e.ty.base.is_character() {
                    let RVal::Char { ptr, len } = self.eval_expr(e) else {
                        return;
                    };
                    self.emit_read_ptr(
                        line_buf,
                        cur_ptr,
                        src,
                        eof_hit_s,
                        slash_hit_s,
                        err_hit_s,
                        ptr,
                        e.ty.base,
                        Some(len),
                        fmt,
                        0,
                    );
                    return;
                }
                let dst = self.eval_lvalue_ptr(e);
                self.emit_read_ptr(
                    line_buf,
                    cur_ptr,
                    src,
                    eof_hit_s,
                    slash_hit_s,
                    err_hit_s,
                    dst,
                    e.ty.base,
                    None,
                    fmt,
                    0,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn read_one_token_into(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        slash_hit_s: i64,
        err_hit_s: i64,
        dst: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
    ) {
        let already_eof = self.b.load_local(eof_hit_s, LoadKind::I64);
        let already_slash = self.b.load_local(slash_hit_s, LoadKind::I64);
        let skip_flag = self.b.binop(BinOp::Or, already_eof, already_slash);
        let run_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_zero(skip_flag, run_bb, done_bb);
        self.b.switch_to(run_bb);

        let tok_slot = self.b.alloc_synthetic_struct(256, 8);
        let tok = self.b.local_addr(tok_slot);
        let cap = self.b.imm(256);
        let nt_pc = ensure_next_token(self.m);

        let n_slot = self.b.alloc_synthetic_local();
        let try_bb = self.b.new_block();
        let neg_bb = self.b.new_block();
        let slash_bb = self.b.new_block();
        let non_slash_bb = self.b.new_block();
        let refill_bb = self.b.new_block();
        let got_bb = self.b.new_block();
        self.b.jmp(try_bb);

        self.b.switch_to(try_bb);
        let n0 = self.b.call(
            nt_pc,
            alloc::vec![line_buf, cur_ptr, tok, cap],
            4,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        self.b.store_local(n_slot, n0, StoreKind::I64);
        let is_neg = self.b.binop_imm(BinOp::Lt, n0, 0);
        self.b.branch_nonzero(is_neg, neg_bb, got_bb);

        self.b.switch_to(neg_bb);
        let is_slash = self.b.binop_imm(BinOp::Eq, n0, -2);
        self.b.branch_nonzero(is_slash, slash_bb, non_slash_bb);

        self.b.switch_to(slash_bb);
        let one_sl = self.b.imm(1);
        self.b.store_local(slash_hit_s, one_sl, StoreKind::I64);
        self.b.jmp(got_bb);

        self.b.switch_to(non_slash_bb);
        // `-3` denotes a Fortran null value (leading or consecutive comma): leave destination unchanged.
        let is_null_val = self.b.binop_imm(BinOp::Eq, n0, -3);
        self.b.branch_nonzero(is_null_val, got_bb, refill_bb);

        self.b.switch_to(refill_bb);
        let ok = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        let eof_bb = self.b.new_block();
        self.b.branch_nonzero(ok, try_bb, eof_bb);
        self.b.switch_to(eof_bb);
        let one = self.b.imm(1);
        self.b.store_local(eof_hit_s, one, StoreKind::I64);
        self.b.jmp(got_bb);
        self.b.switch_to(got_bb);

        let n = self.b.load_local(n_slot, LoadKind::I64);
        let valid = self.b.binop_imm(BinOp::Ge, n, 0);
        let parse_bb = self.b.new_block();
        self.b.branch_nonzero(valid, parse_bb, done_bb);
        self.b.switch_to(parse_bb);
        self.parse_token_into_ptr(tok, n, dst, base, char_len, err_hit_s, false);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    #[allow(clippy::too_many_arguments)]
    fn parse_token_into_ptr(
        &mut self,
        tok: ValueId,
        tok_len: ValueId,
        dst: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
        err_hit_s: i64,
        allow_blank: bool,
    ) {
        match base {
            BaseType::Integer(k) => {
                // `strtoll` is 64-bit on all targets (mapped to `_strtoi64` on Windows).
                let strtoll_b = self.m.ensure_libc_fn(
                    "strtoll",
                    &[Ty::LongLong as i64, Ty::LongLong as i64, Ty::Int as i64],
                    Ty::LongLong as i64,
                    false,
                );
                let ep_slot = self.b.alloc_synthetic_struct(8, 8);
                let ep_addr = self.b.local_addr(ep_slot);
                let ten = self.b.imm(10);
                let v = self.b.call_ext(
                    strtoll_b,
                    alloc::vec![tok, ep_addr, ten],
                    FpMask::EMPTY,
                    false,
                );
                let (_, sk, _, _, _) = load_store_for_scalar(BaseType::Integer(k));
                self.b.store(dst, v, sk);
                let ep = self.b.load(ep_addr, LoadKind::I64);
                let p_s = self.b.alloc_synthetic_local();
                self.b.store_local(p_s, ep, StoreKind::I64);
                let skip_bb = self.b.new_block();
                let adv_bb = self.b.new_block();
                let chk_bb = self.b.new_block();
                let bad_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.jmp(skip_bb);
                self.b.switch_to(skip_bb);
                let p = self.b.load_local(p_s, LoadKind::I64);
                let ch = self.b.load(p, LoadKind::U8);
                let is_sp = self.b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
                let is_tb = self.b.binop_imm(BinOp::Eq, ch, i64::from(b'\t'));
                let is_ws = self.b.binop(BinOp::Or, is_sp, is_tb);
                self.b.branch_nonzero(is_ws, adv_bb, chk_bb);
                self.b.switch_to(adv_bb);
                let np = self.b.binop_imm(BinOp::Add, p, 1);
                self.b.store_local(p_s, np, StoreKind::I64);
                self.b.jmp(skip_bb);
                self.b.switch_to(chk_bb);
                let is_nul = self.b.binop_imm(BinOp::Eq, ch, 0);
                let ok_int = if allow_blank {
                    is_nul
                } else {
                    let consumed = self.b.binop(BinOp::Ne, ep, tok);
                    self.b.binop(BinOp::And, is_nul, consumed)
                };
                self.b.branch_nonzero(ok_int, done_bb, bad_bb);
                self.b.switch_to(bad_bb);
                let one = self.b.imm(1);
                self.b.store_local(err_hit_s, one, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
            BaseType::Real(k) => {
                let pr_pc = ensure_parse_real(self.m);
                let ok_slot = self.b.alloc_synthetic_struct(8, 8);
                let ok_addr = self.b.local_addr(ok_slot);
                let ab = self.b.imm(i64::from(allow_blank));
                let v = self.b.call(
                    pr_pc,
                    alloc::vec![tok, ok_addr, ab],
                    3,
                    true,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                if k <= 4 {
                    let v32 = self.b.fp_narrow_to_f32(v);
                    self.b.store(dst, v32, StoreKind::F32);
                } else {
                    self.b.store(dst, v, StoreKind::F64);
                }
                let ok = self.b.load(ok_addr, LoadKind::I64);
                let bad_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(ok, done_bb, bad_bb);
                self.b.switch_to(bad_bb);
                let one = self.b.imm(1);
                self.b.store_local(err_hit_s, one, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
            BaseType::Logical(k) => {
                // Skip leading spaces/tabs and one optional `.`; `'T'/'t'` => 1, `'F'/'f'` => 0,
                // blank field => 0, anything else flags read error.
                let p_s = self.b.alloc_synthetic_local();
                self.b.store_local(p_s, tok, StoreKind::I64);
                let skip_bb = self.b.new_block();
                let adv_bb = self.b.new_block();
                let dot_bb = self.b.new_block();
                let dot_adv = self.b.new_block();
                let chk_bb = self.b.new_block();
                let bad_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.jmp(skip_bb);
                self.b.switch_to(skip_bb);
                let p = self.b.load_local(p_s, LoadKind::I64);
                let ch = self.b.load(p, LoadKind::U8);
                let is_sp = self.b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
                let is_tb = self.b.binop_imm(BinOp::Eq, ch, i64::from(b'\t'));
                let is_ws = self.b.binop(BinOp::Or, is_sp, is_tb);
                self.b.branch_nonzero(is_ws, adv_bb, dot_bb);
                self.b.switch_to(adv_bb);
                let np = self.b.binop_imm(BinOp::Add, p, 1);
                self.b.store_local(p_s, np, StoreKind::I64);
                self.b.jmp(skip_bb);
                self.b.switch_to(dot_bb);
                let (_, sk, _, _, _) = load_store_for_scalar(BaseType::Logical(k));
                let is_nul0 = self.b.binop_imm(BinOp::Eq, ch, 0);
                let blank_bb = self.b.new_block();
                let nonblank_bb = self.b.new_block();
                self.b.branch_nonzero(is_nul0, blank_bb, nonblank_bb);
                self.b.switch_to(blank_bb);
                let z0 = self.b.imm(0);
                self.b.store(dst, z0, sk);
                self.b.jmp(if allow_blank { done_bb } else { bad_bb });
                self.b.switch_to(nonblank_bb);
                let is_dot = self.b.binop_imm(BinOp::Eq, ch, i64::from(b'.'));
                self.b.branch_nonzero(is_dot, dot_adv, chk_bb);
                self.b.switch_to(dot_adv);
                let np2 = self.b.binop_imm(BinOp::Add, p, 1);
                self.b.store_local(p_s, np2, StoreKind::I64);
                self.b.jmp(chk_bb);
                self.b.switch_to(chk_bb);
                let p_fin = self.b.load_local(p_s, LoadKind::I64);
                let ch_fin = self.b.load(p_fin, LoadKind::U8);
                let is_t = self.b.binop_imm(BinOp::Eq, ch_fin, i64::from(b'T'));
                let is_lt = self.b.binop_imm(BinOp::Eq, ch_fin, i64::from(b't'));
                let is_f = self.b.binop_imm(BinOp::Eq, ch_fin, i64::from(b'F'));
                let is_lf = self.b.binop_imm(BinOp::Eq, ch_fin, i64::from(b'f'));
                let v = self.b.binop(BinOp::Or, is_t, is_lt);
                let is_f_any = self.b.binop(BinOp::Or, is_f, is_lf);
                let valid = self.b.binop(BinOp::Or, v, is_f_any);
                self.b.store(dst, v, sk);
                self.b.branch_nonzero(valid, done_bb, bad_bb);
                self.b.switch_to(bad_bb);
                let one = self.b.imm(1);
                self.b.store_local(err_hit_s, one, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
            BaseType::Character(cl) => {
                let dlen = char_len.unwrap_or_else(|| match cl {
                    CharLen::Const(n) => self.b.imm(n as i64),
                    _ => self.b.imm(1),
                });
                let cp_pc = ensure_str_copy(self.m);
                self.b.call(
                    cp_pc,
                    alloc::vec![dst, dlen, tok, tok_len],
                    4,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
            }
            BaseType::Complex(k) => {
                // Parse `(re, im)` with strict syntax and numeric validation.
                let pr_pc = ensure_parse_real(self.m);
                let strchr_b = self.m.ensure_libc_fn(
                    "strchr",
                    &[Ty::LongLong as i64, Ty::Int as i64],
                    Ty::LongLong as i64,
                    false,
                );
                let re_s = self.b.alloc_synthetic_local();
                let im_s = self.b.alloc_synthetic_local();
                let zero_f = self.f64_const(0.0);
                self.b.store_local(re_s, zero_f, StoreKind::F64);
                self.b.store_local(im_s, zero_f, StoreKind::F64);
                let p_s = self.b.alloc_synthetic_local();
                self.b.store_local(p_s, tok, StoreKind::I64);
                let skip_bb = self.b.new_block();
                let adv_bb = self.b.new_block();
                let lp_bb = self.b.new_block();
                let find_bb = self.b.new_block();
                let check_rp_bb = self.b.new_block();
                let trail_bb = self.b.new_block();
                let trail_adv = self.b.new_block();
                let trail_chk = self.b.new_block();
                let parse_bb = self.b.new_block();
                let bad_bb = self.b.new_block();
                let store_bb = self.b.new_block();
                self.b.jmp(skip_bb);
                self.b.switch_to(skip_bb);
                let p = self.b.load_local(p_s, LoadKind::I64);
                let ch = self.b.load(p, LoadKind::U8);
                let is_sp = self.b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
                let is_tb = self.b.binop_imm(BinOp::Eq, ch, i64::from(b'\t'));
                let is_ws = self.b.binop(BinOp::Or, is_sp, is_tb);
                self.b.branch_nonzero(is_ws, adv_bb, lp_bb);
                self.b.switch_to(adv_bb);
                let np = self.b.binop_imm(BinOp::Add, p, 1);
                self.b.store_local(p_s, np, StoreKind::I64);
                self.b.jmp(skip_bb);
                self.b.switch_to(lp_bb);
                let is_nul0 = self.b.binop_imm(BinOp::Eq, ch, 0);
                let chk_lp_bb = self.b.new_block();
                self.b.branch_nonzero(
                    is_nul0,
                    if allow_blank { store_bb } else { bad_bb },
                    chk_lp_bb,
                );
                self.b.switch_to(chk_lp_bb);
                let is_lp = self.b.binop_imm(BinOp::Eq, ch, i64::from(b'('));
                self.b.branch_nonzero(is_lp, find_bb, bad_bb);
                self.b.switch_to(find_bb);
                let start = self.b.binop_imm(BinOp::Add, p, 1);
                let comma_ch = self.b.imm(i64::from(b','));
                let comma_p =
                    self.b
                        .call_ext(strchr_b, alloc::vec![start, comma_ch], FpMask::EMPTY, false);
                self.b.branch_nonzero(comma_p, check_rp_bb, bad_bb);
                self.b.switch_to(check_rp_bb);
                let im_start = self.b.binop_imm(BinOp::Add, comma_p, 1);
                let rp_ch = self.b.imm(i64::from(b')'));
                let rp_p =
                    self.b
                        .call_ext(strchr_b, alloc::vec![im_start, rp_ch], FpMask::EMPTY, false);
                let t_s = self.b.alloc_synthetic_local();
                let after_rp = self.b.binop_imm(BinOp::Add, rp_p, 1);
                self.b.store_local(t_s, after_rp, StoreKind::I64);
                self.b.branch_nonzero(rp_p, trail_bb, bad_bb);
                self.b.switch_to(trail_bb);
                let tp = self.b.load_local(t_s, LoadKind::I64);
                let tch = self.b.load(tp, LoadKind::U8);
                let tsp = self.b.binop_imm(BinOp::Eq, tch, i64::from(b' '));
                let ttb = self.b.binop_imm(BinOp::Eq, tch, i64::from(b'\t'));
                let tws = self.b.binop(BinOp::Or, tsp, ttb);
                self.b.branch_nonzero(tws, trail_adv, trail_chk);
                self.b.switch_to(trail_adv);
                let ntp = self.b.binop_imm(BinOp::Add, tp, 1);
                self.b.store_local(t_s, ntp, StoreKind::I64);
                self.b.jmp(trail_bb);
                self.b.switch_to(trail_chk);
                let t_nul = self.b.binop_imm(BinOp::Eq, tch, 0);
                self.b.branch_nonzero(t_nul, parse_bb, bad_bb);
                self.b.switch_to(parse_bb);
                let z8 = self.b.imm(0);
                self.b.store(comma_p, z8, StoreKind::I8);
                self.b.store(rp_p, z8, StoreKind::I8);
                let ok1_slot = self.b.alloc_synthetic_struct(8, 8);
                let ok1_addr = self.b.local_addr(ok1_slot);
                let ok2_slot = self.b.alloc_synthetic_struct(8, 8);
                let ok2_addr = self.b.local_addr(ok2_slot);
                let no_blank = self.b.imm(0);
                let re_v = self.b.call(
                    pr_pc,
                    alloc::vec![start, ok1_addr, no_blank],
                    3,
                    true,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                let im_v = self.b.call(
                    pr_pc,
                    alloc::vec![im_start, ok2_addr, no_blank],
                    3,
                    true,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                self.b.store(comma_p, comma_ch, StoreKind::I8);
                self.b.store(rp_p, rp_ch, StoreKind::I8);
                self.b.store_local(re_s, re_v, StoreKind::F64);
                self.b.store_local(im_s, im_v, StoreKind::F64);
                let ok1 = self.b.load(ok1_addr, LoadKind::I64);
                let ok2 = self.b.load(ok2_addr, LoadKind::I64);
                let both_ok = self.b.binop(BinOp::And, ok1, ok2);
                self.b.branch_nonzero(both_ok, store_bb, bad_bb);
                self.b.switch_to(bad_bb);
                let one = self.b.imm(1);
                self.b.store_local(err_hit_s, one, StoreKind::I64);
                self.b.jmp(store_bb);
                self.b.switch_to(store_bb);
                let re = self.b.load_local(re_s, LoadKind::F64);
                let im = self.b.load_local(im_s, LoadKind::F64);
                if k <= 4 {
                    let r32 = self.b.fp_narrow_to_f32(re);
                    let i32v = self.b.fp_narrow_to_f32(im);
                    self.b.store(dst, r32, StoreKind::F32);
                    let p4 = self.b.binop_imm(BinOp::Add, dst, 4);
                    self.b.store(p4, i32v, StoreKind::F32);
                } else {
                    self.b.store(dst, re, StoreKind::F64);
                    let p8 = self.b.binop_imm(BinOp::Add, dst, 8);
                    self.b.store(p8, im, StoreKind::F64);
                }
            }
            _ => {}
        }
    }

    fn emit_unformatted_read_bytes(
        &mut self,
        fp: ValueId,
        ptr: ValueId,
        szv: ValueId,
        status_s: i64,
    ) {
        let cur_st = self.b.load_local(status_s, LoadKind::I64);
        let ok_st = self.b.binop_imm(BinOp::Eq, cur_st, 0);
        let pos_sz = self.b.binop_imm(BinOp::Gt, szv, 0);
        let should = self.b.binop(BinOp::And, ok_st, pos_sz);
        let do_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(should, do_bb, done_bb);
        self.b.switch_to(do_bb);
        let fread_b = self.m.ensure_libc_fn(
            "fread",
            &[
                Ty::LongLong as i64,
                Ty::LongLong as i64,
                Ty::LongLong as i64,
                Ty::LongLong as i64,
            ],
            Ty::LongLong as i64,
            false,
        );
        let one = self.b.imm(1);
        let got = self.b.call_ext(
            fread_b,
            alloc::vec![ptr, one, szv, fp],
            FpMask::EMPTY,
            false,
        );
        let eof = self.b.binop(BinOp::Lt, got, szv);
        let eof_bb = self.b.new_block();
        self.b.branch_nonzero(eof, eof_bb, done_bb);
        self.b.switch_to(eof_bb);
        let m1 = self.b.imm(-1);
        self.b.store_local(status_s, m1, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    fn emit_unformatted_read_item(&mut self, fp: ValueId, item: &HirIoItem, status_s: i64) {
        match item {
            HirIoItem::Expr(e) => {
                if let Some(vm) = self.find_vector_subscript(e) {
                    if let Some(sec) = self.prepare_vector_section(&vm, true) {
                        let esz = sec.esz;
                        self.emit_vector_section_loop(&sec.dims, sec.base_ptr, |this, elem_ptr| {
                            this.emit_unformatted_read_bytes(fp, elem_ptr, esz, status_s);
                        });
                        self.free_vector_section(sec);
                    }
                    return;
                }
                if e.ty.is_array() {
                    if let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(e)
                    {
                        let esz = self.load_desc_elem_size(desc_ptr);
                        self.emit_array_foreach(desc_ptr, e.ty.rank(), |this, elem_ptr| {
                            this.emit_unformatted_read_bytes(fp, elem_ptr, esz, status_s);
                        });
                        if let Some(ob) = owned_buf {
                            self.emit_free(ob);
                        }
                    }
                } else if e.ty.base.is_character() {
                    if let RVal::Char { ptr, len } = self.eval_expr(e) {
                        self.emit_unformatted_read_bytes(fp, ptr, len, status_s);
                    }
                } else {
                    let ptr = self.eval_lvalue_ptr(e);
                    let szv = self
                        .b
                        .imm(self.m.hir.types.base_size_of(e.ty.base).max(1) as i64);
                    self.emit_unformatted_read_bytes(fp, ptr, szv, status_s);
                }
            }
            HirIoItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                self.emit_implied_do_loop(*var, start, end, step.as_ref(), |this| {
                    for sub in items {
                        this.emit_unformatted_read_item(fp, sub, status_s);
                    }
                });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_namelist_read(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        err_hit_s: i64,
        group: &str,
        entries: &[HirNamelistEntry],
    ) {
        let tok_slot = self.b.alloc_synthetic_struct(256, 8);
        let tok = self.b.local_addr(tok_slot);
        let name_slot = self.b.alloc_synthetic_struct(256, 8);
        let name_buf = self.b.local_addr(name_slot);
        let cap = self.b.imm(256);
        let nml_pc = ensure_nml_scan(self.m);
        let strcmp_b = self.m.ensure_libc_fn(
            "strcmp",
            &[Ty::LongLong as i64, Ty::LongLong as i64],
            Ty::Int as i64,
            false,
        );
        let strtoll_b = self.m.ensure_libc_fn(
            "strtoll",
            &[Ty::LongLong as i64, Ty::LongLong as i64, Ty::Int as i64],
            Ty::LongLong as i64,
            false,
        );

        let nml_done_bb = self.b.new_block();
        let eof_exit_bb = self.b.new_block();
        let assign_loop_bb = self.b.new_block();

        let scan_next = |this: &mut Self, mode: i64| -> ValueId {
            let mv = this.b.imm(mode);
            this.b.call(
                nml_pc,
                alloc::vec![line_buf, cur_ptr, tok, cap, mv],
                5,
                false,
                FpMask::EMPTY,
                CallConv::Target,
            )
        };

        // Phase 1: locate `&<group>` or `$<group>` (case-insensitive via mode 1).
        let grp_str = self.m.intern_cstr(&group.to_ascii_lowercase());
        let find_bb = self.b.new_block();
        let find_refill_bb = self.b.new_block();
        let find_chk_bb = self.b.new_block();
        let find_cmp_bb = self.b.new_block();
        self.b.jmp(find_bb);

        self.b.switch_to(find_bb);
        let fn0 = scan_next(self, 1);
        let is_eol = self.b.binop_imm(BinOp::Eq, fn0, -1);
        self.b.branch_nonzero(is_eol, find_refill_bb, find_chk_bb);

        self.b.switch_to(find_refill_bb);
        let ok = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        self.b.branch_nonzero(ok, find_bb, eof_exit_bb);

        self.b.switch_to(find_chk_bb);
        let has2 = self.b.binop_imm(BinOp::Ge, fn0, 2);
        let c0 = self.b.load(tok, LoadKind::U8);
        let is_amp = self.b.binop_imm(BinOp::Eq, c0, i64::from(b'&'));
        let is_dol = self.b.binop_imm(BinOp::Eq, c0, i64::from(b'$'));
        let is_pfx = self.b.binop(BinOp::Or, is_amp, is_dol);
        let try_grp = self.b.binop(BinOp::And, has2, is_pfx);
        self.b.branch_nonzero(try_grp, find_cmp_bb, find_bb);

        self.b.switch_to(find_cmp_bb);
        let tok1 = self.b.binop_imm(BinOp::Add, tok, 1);
        let gptr = self.b.imm_data(grp_str);
        let cmp = self
            .b
            .call_ext(strcmp_b, alloc::vec![tok1, gptr], FpMask::EMPTY, false);
        self.b.branch_zero(cmp, assign_loop_bb, find_bb);

        // Phase 2: loop reading `name[(idx)] = val [, ...]` until `/` or `&end`/`$end`.
        let end1_cstr = self.m.intern_cstr("&end");
        let end2_cstr = self.m.intern_cstr("$end");
        let has_sub_s = self.b.alloc_synthetic_local();
        let sub_idx_s = self.b.alloc_synthetic_local();
        let assign_refill_bb = self.b.new_block();
        let assign_non_eol_bb = self.b.new_block();
        let assign_non_sl_bb = self.b.new_block();
        let assign_end2_bb = self.b.new_block();
        let assign_save_bb = self.b.new_block();
        let expect_eq_bb = self.b.new_block();
        let eq_refill_bb = self.b.new_block();
        let eq_chk_bb = self.b.new_block();
        let eq_chk_eq_bb = self.b.new_block();
        let eq_chk_lp_bb = self.b.new_block();
        let sub_read_bb = self.b.new_block();
        let sub_refill_bb = self.b.new_block();
        let sub_parse_bb = self.b.new_block();
        let dispatch_bb = self.b.new_block();

        self.b.switch_to(assign_loop_bb);
        let an = scan_next(self, 1);
        let a_eol = self.b.binop_imm(BinOp::Eq, an, -1);
        self.b
            .branch_nonzero(a_eol, assign_refill_bb, assign_non_eol_bb);

        self.b.switch_to(assign_refill_bb);
        let ok2 = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        self.b.branch_nonzero(ok2, assign_loop_bb, eof_exit_bb);

        self.b.switch_to(assign_non_eol_bb);
        let a_sl = self.b.binop_imm(BinOp::Eq, an, -2);
        self.b.branch_nonzero(a_sl, nml_done_bb, assign_non_sl_bb);

        self.b.switch_to(assign_non_sl_bb);
        let a_pos = self.b.binop_imm(BinOp::Gt, an, 0);
        let a_end_chk = self.b.new_block();
        self.b.branch_nonzero(a_pos, a_end_chk, assign_loop_bb);

        self.b.switch_to(a_end_chk);
        let e1p = self.b.imm_data(end1_cstr);
        let c1 = self
            .b
            .call_ext(strcmp_b, alloc::vec![tok, e1p], FpMask::EMPTY, false);
        self.b.branch_zero(c1, nml_done_bb, assign_end2_bb);

        self.b.switch_to(assign_end2_bb);
        let e2p = self.b.imm_data(end2_cstr);
        let c2 = self
            .b
            .call_ext(strcmp_b, alloc::vec![tok, e2p], FpMask::EMPTY, false);
        self.b.branch_zero(c2, nml_done_bb, assign_save_bb);

        self.b.switch_to(assign_save_bb);
        self.b.mcpy(name_buf, tok, 256, 8);
        let z0 = self.b.imm(0);
        self.b.store_local(has_sub_s, z0, StoreKind::I64);
        self.b.store_local(sub_idx_s, z0, StoreKind::I64);
        self.b.jmp(expect_eq_bb);

        self.b.switch_to(expect_eq_bb);
        let kn = scan_next(self, 1);
        let k_eol = self.b.binop_imm(BinOp::Eq, kn, -1);
        self.b.branch_nonzero(k_eol, eq_refill_bb, eq_chk_bb);

        self.b.switch_to(eq_refill_bb);
        let ok3 = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        self.b.branch_nonzero(ok3, expect_eq_bb, eof_exit_bb);

        self.b.switch_to(eq_chk_bb);
        let k_sl = self.b.binop_imm(BinOp::Eq, kn, -2);
        self.b.branch_nonzero(k_sl, nml_done_bb, eq_chk_eq_bb);

        self.b.switch_to(eq_chk_eq_bb);
        let k_eq = self.b.binop_imm(BinOp::Eq, kn, -3);
        self.b.branch_nonzero(k_eq, dispatch_bb, eq_chk_lp_bb);

        self.b.switch_to(eq_chk_lp_bb);
        let k_lp = self.b.binop_imm(BinOp::Eq, kn, -4);
        let k_rp_chk = self.b.new_block();
        self.b.branch_nonzero(k_lp, sub_read_bb, k_rp_chk);

        self.b.switch_to(k_rp_chk);
        let k_rp = self.b.binop_imm(BinOp::Eq, kn, -5);
        self.b.branch_nonzero(k_rp, expect_eq_bb, assign_loop_bb);

        self.b.switch_to(sub_read_bb);
        let sn = scan_next(self, 0);
        let s_eol = self.b.binop_imm(BinOp::Eq, sn, -1);
        self.b.branch_nonzero(s_eol, sub_refill_bb, sub_parse_bb);

        self.b.switch_to(sub_refill_bb);
        let ok4 = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        self.b.branch_nonzero(ok4, sub_read_bb, eof_exit_bb);

        self.b.switch_to(sub_parse_bb);
        let nul_p = self.b.imm(0);
        let ten = self.b.imm(10);
        let idx_v = self.b.call_ext(
            strtoll_b,
            alloc::vec![tok, nul_p, ten],
            FpMask::EMPTY,
            false,
        );
        let one_v = self.b.imm(1);
        self.b.store_local(has_sub_s, one_v, StoreKind::I64);
        self.b.store_local(sub_idx_s, idx_v, StoreKind::I64);
        self.b.jmp(expect_eq_bb);

        // Dispatch `name_buf` to matching namelist entry.
        self.b.switch_to(dispatch_bb);
        for ent in entries {
            let match_bb = self.b.new_block();
            let next_bb = self.b.new_block();
            let ename = self.m.intern_cstr(&ent.name);
            let eptr = self.b.imm_data(ename);
            let mc = self
                .b
                .call_ext(strcmp_b, alloc::vec![name_buf, eptr], FpMask::EMPTY, false);
            self.b.branch_zero(mc, match_bb, next_bb);

            self.b.switch_to(match_bb);
            if ent.target.ty.is_scalar() {
                let vread_bb = self.b.new_block();
                let vrefill_bb = self.b.new_block();
                let vchk_bb = self.b.new_block();
                let vparse_bb = self.b.new_block();
                self.b.jmp(vread_bb);

                self.b.switch_to(vread_bb);
                let vn = scan_next(self, 0);
                let veol = self.b.binop_imm(BinOp::Eq, vn, -1);
                self.b.branch_nonzero(veol, vrefill_bb, vchk_bb);

                self.b.switch_to(vrefill_bb);
                let vok = self.emit_refill_line_buf(line_buf, cur_ptr, src);
                self.b.branch_nonzero(vok, vread_bb, eof_exit_bb);

                self.b.switch_to(vchk_bb);
                let vsl = self.b.binop_imm(BinOp::Eq, vn, -2);
                self.b.branch_nonzero(vsl, nml_done_bb, vparse_bb);

                self.b.switch_to(vparse_bb);
                if ent.target.ty.base.is_character() {
                    if let RVal::Char { ptr, len } = self.eval_expr(&ent.target) {
                        self.parse_token_into_ptr(
                            tok,
                            vn,
                            ptr,
                            ent.target.ty.base,
                            Some(len),
                            err_hit_s,
                            false,
                        );
                    }
                } else {
                    let dst = self.eval_lvalue_ptr(&ent.target);
                    self.parse_token_into_ptr(
                        tok,
                        vn,
                        dst,
                        ent.target.ty.base,
                        None,
                        err_hit_s,
                        false,
                    );
                }
                self.b.jmp(assign_loop_bb);
            } else {
                let rank = ent.target.ty.rank();
                if let RVal::Array {
                    desc_ptr,
                    owned_buf,
                } = self.eval_expr(&ent.target)
                {
                    let total_elems = self.emit_desc_total_elems(desc_ptr, rank);
                    let elem_sz = self.load_desc_elem_size(desc_ptr);
                    let base_ptr = self.b.load(desc_ptr, LoadKind::I64);
                    let lo0 = self.desc_load_i64(desc_ptr, desc_dim_lower_off(0));
                    let elem_s = self.b.alloc_synthetic_local();
                    let saved_cur_s = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(elem_s, z, StoreKind::I64);
                    let has_s = self.b.load_local(has_sub_s, LoadKind::I64);
                    let sub_set_bb = self.b.new_block();
                    let arr_loop_bb = self.b.new_block();
                    let arr_done_bb = self.b.new_block();
                    let arr_sl_bb = self.b.new_block();
                    let arr_eof_bb = self.b.new_block();
                    self.b.branch_nonzero(has_s, sub_set_bb, arr_loop_bb);

                    self.b.switch_to(sub_set_bb);
                    let si = self.b.load_local(sub_idx_s, LoadKind::I64);
                    let diff = self.b.binop(BinOp::Sub, si, lo0);
                    let clamped = self.clamp_min_i64(diff, 0);
                    self.b.store_local(elem_s, clamped, StoreKind::I64);
                    self.b.jmp(arr_loop_bb);

                    let arr_scan_bb = self.b.new_block();
                    let arr_refill_bb = self.b.new_block();
                    let arr_chk_sl_bb = self.b.new_block();
                    let arr_chk_lhs_bb = self.b.new_block();
                    let arr_restore_bb = self.b.new_block();
                    let arr_store_bb = self.b.new_block();

                    self.b.switch_to(arr_loop_bb);
                    let cur_el = self.b.load_local(elem_s, LoadKind::I64);
                    let more = self.b.binop(BinOp::Lt, cur_el, total_elems);
                    self.b.branch_nonzero(more, arr_scan_bb, arr_done_bb);

                    self.b.switch_to(arr_scan_bb);
                    let sc = self.b.load(cur_ptr, LoadKind::I64);
                    self.b.store_local(saved_cur_s, sc, StoreKind::I64);
                    let avn = scan_next(self, 0);
                    let aeol = self.b.binop_imm(BinOp::Eq, avn, -1);
                    self.b.branch_nonzero(aeol, arr_refill_bb, arr_chk_sl_bb);

                    self.b.switch_to(arr_refill_bb);
                    let aok = self.emit_refill_line_buf(line_buf, cur_ptr, src);
                    self.b.branch_nonzero(aok, arr_scan_bb, arr_eof_bb);

                    self.b.switch_to(arr_chk_sl_bb);
                    let asl = self.b.binop_imm(BinOp::Eq, avn, -2);
                    self.b.branch_nonzero(asl, arr_sl_bb, arr_chk_lhs_bb);

                    self.b.switch_to(arr_chk_lhs_bb);
                    let pk = scan_next(self, 2);
                    let tc0 = self.b.load(tok, LoadKind::U8);
                    let t_amp = self.b.binop_imm(BinOp::Eq, tc0, i64::from(b'&'));
                    let t_dol = self.b.binop_imm(BinOp::Eq, tc0, i64::from(b'$'));
                    let t_end = self.b.binop(BinOp::Or, t_amp, t_dol);
                    let is_next_lhs = self.b.binop(BinOp::Or, pk, t_end);
                    self.b
                        .branch_nonzero(is_next_lhs, arr_restore_bb, arr_store_bb);

                    self.b.switch_to(arr_restore_bb);
                    let rc = self.b.load_local(saved_cur_s, LoadKind::I64);
                    self.b.store(cur_ptr, rc, StoreKind::I64);
                    self.b.jmp(arr_done_bb);

                    self.b.switch_to(arr_store_bb);
                    let mut rem = self.b.load_local(elem_s, LoadKind::I64);
                    let mut byte_off = self.b.imm(0);
                    for d in 0..rank {
                        let stride_d = self.desc_load_i64(desc_ptr, desc_dim_stride_off(d));
                        let idx_d = if d + 1 == rank {
                            rem
                        } else {
                            let ext_d = self.desc_load_i64(desc_ptr, desc_dim_extent_off(d));
                            let ext_nz = self.clamp_min_i64(ext_d, 1);
                            let q = self.b.binop(BinOp::Div, rem, ext_nz);
                            let prod = self.b.binop(BinOp::Mul, q, ext_nz);
                            let r = self.b.binop(BinOp::Sub, rem, prod);
                            rem = q;
                            r
                        };
                        let term = self.b.binop(BinOp::Mul, idx_d, stride_d);
                        byte_off = self.b.binop(BinOp::Add, byte_off, term);
                    }
                    let dst = self.b.binop(BinOp::Add, base_ptr, byte_off);
                    self.parse_token_into_ptr(
                        tok,
                        avn,
                        dst,
                        ent.target.ty.base,
                        ent.target.ty.base.is_character().then_some(elem_sz),
                        err_hit_s,
                        false,
                    );
                    let cur_el2 = self.b.load_local(elem_s, LoadKind::I64);
                    let next_el = self.b.binop_imm(BinOp::Add, cur_el2, 1);
                    self.b.store_local(elem_s, next_el, StoreKind::I64);
                    self.b.jmp(arr_loop_bb);

                    self.b.switch_to(arr_sl_bb);
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &ent.target.ty);
                    }
                    self.b.jmp(nml_done_bb);

                    self.b.switch_to(arr_eof_bb);
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &ent.target.ty);
                    }
                    self.b.jmp(eof_exit_bb);

                    self.b.switch_to(arr_done_bb);
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &ent.target.ty);
                    }
                    self.b.jmp(assign_loop_bb);
                } else {
                    self.b.jmp(assign_loop_bb);
                }
            }
            self.b.switch_to(next_bb);
        }

        // Unknown variable name: skip one value token and continue.
        let skip_v_bb = self.b.new_block();
        let skip_v_refill = self.b.new_block();
        let skip_v_chk = self.b.new_block();
        self.b.jmp(skip_v_bb);
        self.b.switch_to(skip_v_bb);
        let svn = scan_next(self, 0);
        let sveol = self.b.binop_imm(BinOp::Eq, svn, -1);
        self.b.branch_nonzero(sveol, skip_v_refill, skip_v_chk);
        self.b.switch_to(skip_v_refill);
        let svok = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        self.b.branch_nonzero(svok, skip_v_bb, eof_exit_bb);
        self.b.switch_to(skip_v_chk);
        let svsl = self.b.binop_imm(BinOp::Eq, svn, -2);
        self.b.branch_nonzero(svsl, nml_done_bb, assign_loop_bb);

        self.b.switch_to(eof_exit_bb);
        let one_eof = self.b.imm(1);
        self.b.store_local(eof_hit_s, one_eof, StoreKind::I64);
        self.b.jmp(nml_done_bb);

        self.b.switch_to(nml_done_bb);
    }
}
