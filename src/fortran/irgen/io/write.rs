//! Fortran formatted, list-directed, internal-file, and unformatted `WRITE`/`PRINT` lowering.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{BinOp, FpMask, LoadKind, StoreKind, ValueId};
use crate::c5::token::Ty;

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::super::expr::RVal;
use super::super::runtime::{
    ensure_io_direct_flush, ensure_io_rec_flush, ensure_io_rec_write, ensure_io_write_bytes,
};
use super::super::stmt::FuncIrGen;
use super::format::{
    FmtItem, FmtPlan, FmtStep, MAX_FMT_WIDTH, build_fmt_plan, flatten_format,
    io_items_have_dynamic_count, parse_format_spec,
};

/// Output sink target for `WRITE` / `PRINT`.
enum WriteSink {
    Unit(ValueId),
    /// Record-buffered unit sink used when the format contains `Tn` / `TLn` tab descriptors,
    /// and for a direct-access transfer, whose records are filled to their length with byte
    /// `direct` (F2018 12.3.3.3).
    BufferedUnit {
        unit: ValueId,
        rec_ptr: ValueId,
        direct: Option<i64>,
    },
    /// Internal character string: `(buf_ptr, total_len, cur_pos_slot)`.
    Internal {
        buf: ValueId,
        len: ValueId,
        pos_slot: i64,
    },
    /// Internal character array: each element in array-element order is one record.
    InternalArray {
        desc_ptr: ValueId,
        rank: usize,
        total_elems: ValueId,
        rec_len: ValueId,
        rec_idx_slot: i64,
        rec_ptr_slot: i64,
        pos_slot: i64,
        owned_buf: Option<ValueId>,
    },
}

impl<'a, 'm> FuncIrGen<'a, 'm> {
    fn emit_sink_bytes(&mut self, sink: &WriteSink, ptr: ValueId, len: ValueId) {
        match sink {
            WriteSink::Unit(unit) => {
                let wb_pc = ensure_io_write_bytes(self.m);
                self.b.call(
                    wb_pc,
                    alloc::vec![*unit, ptr, len],
                    3,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
            }
            WriteSink::BufferedUnit { rec_ptr, .. } => {
                let rw_pc = ensure_io_rec_write(self.m);
                self.b.call(
                    rw_pc,
                    alloc::vec![*rec_ptr, ptr, len],
                    3,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
            }
            WriteSink::Internal {
                buf,
                len: cap,
                pos_slot,
            } => {
                self.emit_internal_copy(*buf, *cap, *pos_slot, ptr, len);
            }
            WriteSink::InternalArray {
                rec_len,
                rec_ptr_slot,
                pos_slot,
                ..
            } => {
                let cur_buf = self.b.load_local(*rec_ptr_slot, LoadKind::I64);
                let wr_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(cur_buf, wr_bb, done_bb);
                self.b.switch_to(wr_bb);
                self.emit_internal_copy(cur_buf, *rec_len, *pos_slot, ptr, len);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
        }
    }

    fn emit_sink_lit(&mut self, sink: &WriteSink, s: &str) {
        if s.is_empty() {
            return;
        }
        if s == "\n" {
            match sink {
                WriteSink::BufferedUnit {
                    unit,
                    rec_ptr,
                    direct: Some(fill),
                } => {
                    self.emit_direct_flush(*unit, *rec_ptr, *fill, 0);
                    return;
                }
                WriteSink::BufferedUnit { unit, rec_ptr, .. } => {
                    let rf_pc = ensure_io_rec_flush(self.m);
                    let one = self.b.imm(1);
                    self.b.call(
                        rf_pc,
                        alloc::vec![*unit, *rec_ptr, one],
                        3,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                    return;
                }
                WriteSink::InternalArray {
                    desc_ptr,
                    rank,
                    total_elems,
                    rec_len,
                    rec_idx_slot,
                    rec_ptr_slot,
                    pos_slot,
                    ..
                } => {
                    let z = self.b.imm(0);
                    self.b.store_local(*pos_slot, z, StoreKind::I64);
                    let cur_idx = self.b.load_local(*rec_idx_slot, LoadKind::I64);
                    let next_idx = self.b.binop_imm(BinOp::Add, cur_idx, 1);
                    self.b.store_local(*rec_idx_slot, next_idx, StoreKind::I64);
                    let in_bounds = self.b.binop(BinOp::Lt, next_idx, *total_elems);
                    let next_bb = self.b.new_block();
                    let oob_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(in_bounds, next_bb, oob_bb);

                    self.b.switch_to(next_bb);
                    let next_ptr = self.emit_desc_elem_at_linear(*desc_ptr, *rank, next_idx);
                    self.b.store_local(*rec_ptr_slot, next_ptr, StoreKind::I64);
                    self.emit_guarded_memset(next_ptr, i64::from(b' '), *rec_len);
                    self.b.jmp(done_bb);

                    self.b.switch_to(oob_bb);
                    self.b.store_local(*rec_ptr_slot, z, StoreKind::I64);
                    self.b.jmp(done_bb);

                    self.b.switch_to(done_bb);
                    return;
                }
                _ => {}
            }
        }
        let off = self.m.intern_bytes(s.as_bytes(), false);
        let p = self.b.imm_data(off);
        let l = self.b.imm(s.len() as i64);
        self.emit_sink_bytes(sink, p, l);
    }

    fn emit_sink_c_formatted(
        &mut self,
        sink: &WriteSink,
        cfmt: &str,
        args: Vec<ValueId>,
        fp_mask: FpMask,
    ) {
        const FMT_BUF_CAP: i64 = 2048;
        const FMT_BUF_MAX: i64 = FMT_BUF_CAP - 1;
        let buf_slot = self.b.alloc_synthetic_struct(FMT_BUF_CAP, 8);
        let buf = self.b.local_addr(buf_slot);
        let nul = self.b.imm(0);
        self.b.store(buf, nul, StoreKind::I8);
        let cap = self.b.imm(FMT_BUF_CAP);
        let fmt_off = self.m.intern_cstr(cfmt);
        let fmt_p = self.b.imm_data(fmt_off);
        let snprintf_b = self.m.ensure_libc_fn(
            "snprintf",
            &[
                Ty::LongLong as i64,
                Ty::LongLong as i64,
                Ty::LongLong as i64,
            ],
            Ty::Int as i64,
            true,
        );
        let mut call_args = Vec::with_capacity(3 + args.len());
        call_args.push(buf);
        call_args.push(cap);
        call_args.push(fmt_p);
        let mut shifted_fp = FpMask::EMPTY;
        for (i, a) in args.into_iter().enumerate() {
            if fp_mask.has(i) {
                shifted_fp.set(3 + i);
            }
            call_args.push(a);
        }
        let n32 = self.b.call_ext(snprintf_b, call_args, shifted_fp, false);
        let n64 = self.b.extend(n32, LoadKind::I32);
        // Ensure NUL-termination (Windows `_snprintf` omits NUL and returns -1 on truncation).
        let end_p = self.b.binop_imm(BinOp::Add, buf, FMT_BUF_MAX);
        self.b.store(end_p, nul, StoreKind::I8);
        let n_slot = self.b.alloc_synthetic_local();
        self.b.store_local(n_slot, n64, StoreKind::I64);
        let lt0 = self.b.binop_imm(BinOp::Lt, n64, 0);
        let neg_bb = self.b.new_block();
        let hi_chk = self.b.new_block();
        let cl_bb = self.b.new_block();
        let ok = self.b.new_block();
        self.b.branch_nonzero(lt0, neg_bb, hi_chk);

        self.b.switch_to(neg_bb);
        let strlen_b =
            self.m
                .ensure_libc_fn("strlen", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
        let slen = self
            .b
            .call_ext(strlen_b, alloc::vec![buf], FpMask::EMPTY, false);
        self.b.store_local(n_slot, slen, StoreKind::I64);
        self.b.jmp(ok);

        self.b.switch_to(hi_chk);
        let gt = self.b.binop_imm(BinOp::Gt, n64, FMT_BUF_MAX);
        self.b.branch_nonzero(gt, cl_bb, ok);
        self.b.switch_to(cl_bb);
        let cmax = self.b.imm(FMT_BUF_MAX);
        self.b.store_local(n_slot, cmax, StoreKind::I64);
        self.b.jmp(ok);

        self.b.switch_to(ok);
        let final_n = self.b.load_local(n_slot, LoadKind::I64);
        self.emit_sink_bytes(sink, buf, final_n);
    }

    /// Write the record a direct-access sink holds to its record number; with `pending`
    /// only a record that holds data.
    fn emit_direct_flush(&mut self, unit: ValueId, rec_ptr: ValueId, fill: i64, pending: i64) {
        let df_pc = ensure_io_direct_flush(self.m);
        let fill = self.b.imm(fill);
        let pending = self.b.imm(pending);
        self.b.call(
            df_pc,
            alloc::vec![unit, rec_ptr, fill, pending],
            4,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
    }

    /// A direct-access sink at record `rec` of `unit`: the record buffer
    /// `[buf, cap, pos, max_len, rec, status]` of [`ensure_io_direct_flush`].
    fn direct_sink(&mut self, unit: ValueId, rec: ValueId, fill: u8) -> WriteSink {
        let rec_slot = self.b.alloc_synthetic_struct(48, 8);
        let rec_ptr = self.b.local_addr(rec_slot);
        let z = self.b.imm(0);
        for off in [0i64, 8, 16, 24, 40] {
            let p = self.b.binop_imm(BinOp::Add, rec_ptr, off);
            self.b.store(p, z, StoreKind::I64);
        }
        let p = self.b.binop_imm(BinOp::Add, rec_ptr, 32);
        self.b.store(p, rec, StoreKind::I64);
        WriteSink::BufferedUnit {
            unit,
            rec_ptr,
            direct: Some(i64::from(fill)),
        }
    }

    /// End a direct-access transfer: write the record, with `pending` only one that holds
    /// data, free the buffer, and report a failed record to IOSTAT=, else end the program.
    fn finish_direct_write(&mut self, sink: &WriteSink, iostat: Option<&HirExpr>, pending: i64) {
        let WriteSink::BufferedUnit {
            unit,
            rec_ptr,
            direct: Some(fill),
        } = *sink
        else {
            return;
        };
        self.emit_direct_flush(unit, rec_ptr, fill, pending);
        let buf = self.b.load(rec_ptr, LoadKind::I64);
        self.emit_free(buf);
        let status_p = self.b.binop_imm(BinOp::Add, rec_ptr, 40);
        let status = self.b.load(status_p, LoadKind::I64);
        match iostat {
            Some(ios) => self.store_iostat(ios, status),
            None => self.emit_exit_on_error(status),
        }
    }

    /// Lower a `WRITE` / `PRINT` statement.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lower_write_stmt(
        &mut self,
        unit: &HirIoUnit,
        fmt: &HirIoFmt,
        iostat: Option<&HirExpr>,
        advance_no: bool,
        rec: Option<&HirExpr>,
        items: &[HirIoItem],
    ) {
        if let Some(ios) = iostat {
            let z = self.b.imm(0);
            self.store_iostat(ios, z);
        }

        // Unformatted binary write to unit.
        if matches!(fmt, HirIoFmt::Unformatted) {
            if let HirIoUnit::UnitNum(ue) = unit {
                let u = self.eval_scalar_i64(ue);
                if let Some(re) = rec {
                    let r = self.eval_scalar_i64(re);
                    let sink = self.direct_sink(u, r, 0);
                    for it in items {
                        self.emit_unformatted_write_item(&sink, it);
                    }
                    self.finish_direct_write(&sink, iostat, 0);
                    return;
                }
                self.emit_sync_unit_mode(u, 2);
                let sink = WriteSink::Unit(u);
                for it in items {
                    self.emit_unformatted_write_item(&sink, it);
                }
            }
            return;
        }

        // Resolve compile-time FORMAT string if available (label or constant literal).
        let compiled_plan = self.resolve_const_fmt_spec(fmt).map(|spec| {
            let parsed = parse_format_spec(&spec);
            let (flat, revert_idx) = flatten_format(&parsed);
            let has_tab = flat
                .iter()
                .any(|x| matches!(x, FmtItem::Tab { .. } | FmtItem::TabLeft(_)));
            (build_fmt_plan(&flat, revert_idx), has_tab)
        });
        let need_rec_buf = compiled_plan.as_ref().is_some_and(|(_, has_tab)| *has_tab);

        let direct_rec = rec.map(|re| self.eval_scalar_i64(re));
        let make_unit_sink = |this: &mut Self, u: ValueId| -> WriteSink {
            if let Some(r) = direct_rec {
                return this.direct_sink(u, r, b' ');
            }
            this.emit_sync_unit_mode(u, 2);
            if need_rec_buf {
                let rec_slot = this.b.alloc_synthetic_struct(32, 8);
                let rec_ptr = this.b.local_addr(rec_slot);
                let z = this.b.imm(0);
                for off in [0i64, 8, 16, 24] {
                    let p = this.b.binop_imm(BinOp::Add, rec_ptr, off);
                    this.b.store(p, z, StoreKind::I64);
                }
                WriteSink::BufferedUnit {
                    unit: u,
                    rec_ptr,
                    direct: None,
                }
            } else {
                WriteSink::Unit(u)
            }
        };
        let sink = match unit {
            HirIoUnit::Stdout => {
                let u = self.b.imm(6);
                make_unit_sink(self, u)
            }
            HirIoUnit::Stdin => {
                let u = self.b.imm(5);
                make_unit_sink(self, u)
            }
            HirIoUnit::UnitNum(ue) => {
                let u = self.eval_scalar_i64(ue);
                make_unit_sink(self, u)
            }
            HirIoUnit::InternalString(se) => {
                if se.ty.is_array() {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(se)
                    else {
                        return;
                    };
                    let rank = se.ty.rank();
                    let rec_len = self.load_desc_elem_size(desc_ptr);
                    let total_elems = self.emit_desc_total_elems(desc_ptr, rank);
                    let rec_idx_slot = self.b.alloc_synthetic_local();
                    let rec_ptr_slot = self.b.alloc_synthetic_local();
                    let pos_slot = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(rec_idx_slot, z, StoreKind::I64);
                    self.b.store_local(rec_ptr_slot, z, StoreKind::I64);
                    self.b.store_local(pos_slot, z, StoreKind::I64);
                    let has_rec = self.b.binop_imm(BinOp::Gt, total_elems, 0);
                    let init_bb = self.b.new_block();
                    let ready_bb = self.b.new_block();
                    self.b.branch_nonzero(has_rec, init_bb, ready_bb);
                    self.b.switch_to(init_bb);
                    let p0 = self.emit_desc_elem_at_linear(desc_ptr, rank, z);
                    self.b.store_local(rec_ptr_slot, p0, StoreKind::I64);
                    self.emit_guarded_memset(p0, i64::from(b' '), rec_len);
                    self.b.jmp(ready_bb);
                    self.b.switch_to(ready_bb);
                    WriteSink::InternalArray {
                        desc_ptr,
                        rank,
                        total_elems,
                        rec_len,
                        rec_idx_slot,
                        rec_ptr_slot,
                        pos_slot,
                        owned_buf,
                    }
                } else {
                    let RVal::Char { ptr, len } = self.eval_expr(se) else {
                        return;
                    };
                    self.emit_guarded_memset(ptr, i64::from(b' '), len);
                    let pos_slot = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(pos_slot, z, StoreKind::I64);
                    WriteSink::Internal {
                        buf: ptr,
                        len,
                        pos_slot,
                    }
                }
            }
        };

        let is_internal_sink = matches!(
            sink,
            WriteSink::Internal { .. } | WriteSink::InternalArray { .. }
        );
        if let HirIoFmt::Namelist { group, entries } = fmt {
            self.emit_sink_lit(&sink, &format!("&{}\n", group.to_ascii_uppercase()));
            for ent in entries {
                self.emit_sink_lit(&sink, &format!(" {}=", ent.name.to_ascii_uppercase()));
                let mut first = true;
                self.emit_list_write_item(&sink, &HirIoItem::Expr(ent.target.clone()), &mut first);
                self.emit_sink_lit(&sink, ",\n");
            }
            self.emit_sink_lit(&sink, "/\n");
        } else if let Some((plan, _)) = compiled_plan {
            let base_suppress_nl = advance_no || is_internal_sink;

            if io_items_have_dynamic_count(&self.m.hir.types, items) {
                let step_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(step_s, z, StoreKind::I64);
                let suppress_nl_s = if plan.has_no_advance {
                    let s = self.b.alloc_synthetic_local();
                    let init = self.b.imm(i64::from(base_suppress_nl));
                    self.b.store_local(s, init, StoreKind::I64);
                    Some(s)
                } else {
                    None
                };
                for it in items {
                    self.emit_formatted_write_item_dyn(&sink, it, &plan, step_s, suppress_nl_s);
                }
                self.emit_formatted_trail_dyn(&sink, &plan, step_s, suppress_nl_s);
                if let Some(sn_s) = suppress_nl_s {
                    let sn = self.b.load_local(sn_s, LoadKind::I64);
                    let nl_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_zero(sn, nl_bb, done_bb);
                    self.b.switch_to(nl_bb);
                    self.emit_sink_lit(&sink, "\n");
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                } else if !base_suppress_nl {
                    self.emit_sink_lit(&sink, "\n");
                }
            } else {
                let mut step_idx = 0usize;
                let mut suppress_nl = base_suppress_nl;
                for it in items {
                    self.emit_formatted_write_item_static(
                        &sink,
                        it,
                        &plan,
                        &mut step_idx,
                        &mut suppress_nl,
                    );
                }
                if let Some(st) = plan.step_for_idx(step_idx) {
                    self.emit_non_data_list(&sink, &st.trail_items);
                    if st.trail_no_advance {
                        suppress_nl = true;
                    }
                } else {
                    self.emit_non_data_list(&sink, &plan.tail_trail);
                    if plan.tail_trail_no_advance {
                        suppress_nl = true;
                    }
                }
                if !suppress_nl {
                    self.emit_sink_lit(&sink, "\n");
                }
            }
        } else {
            // List-directed output (or runtime format fallback).
            let mut first = true;
            for it in items {
                self.emit_list_write_item(&sink, it, &mut first);
            }
            if !advance_no && !is_internal_sink {
                self.emit_sink_lit(&sink, "\n");
            }
        }
        match sink {
            WriteSink::BufferedUnit {
                direct: Some(_), ..
            } => self.finish_direct_write(&sink, iostat, 1),
            WriteSink::BufferedUnit { unit, rec_ptr, .. } => {
                let rf_pc = ensure_io_rec_flush(self.m);
                let two = self.b.imm(2);
                self.b.call(
                    rf_pc,
                    alloc::vec![unit, rec_ptr, two],
                    3,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
            }
            WriteSink::InternalArray {
                owned_buf: Some(ob),
                ..
            } => {
                self.emit_free(ob);
            }
            _ => {}
        }
    }

    fn emit_non_data_fmt(&mut self, sink: &WriteSink, item: &FmtItem) {
        match item {
            FmtItem::Literal(s) => self.emit_sink_lit(sink, s),
            FmtItem::Spaces(n) => {
                let delta = (*n).min(MAX_FMT_WIDTH);
                match sink {
                    WriteSink::Unit(_) => {
                        let s: String = core::iter::repeat_n(' ', delta).collect();
                        self.emit_sink_lit(sink, &s);
                    }
                    WriteSink::BufferedUnit { rec_ptr, .. } => {
                        let pos_p = self.b.binop_imm(BinOp::Add, *rec_ptr, 16);
                        let cur = self.b.load(pos_p, LoadKind::I64);
                        let np = self.b.binop_imm(BinOp::Add, cur, delta as i64);
                        self.b.store(pos_p, np, StoreKind::I64);
                    }
                    WriteSink::Internal { pos_slot, .. }
                    | WriteSink::InternalArray { pos_slot, .. } => {
                        let cur = self.b.load_local(*pos_slot, LoadKind::I64);
                        let np = self.b.binop_imm(BinOp::Add, cur, delta as i64);
                        self.b.store_local(*pos_slot, np, StoreKind::I64);
                    }
                }
            }
            FmtItem::Newline => self.emit_sink_lit(sink, "\n"),
            FmtItem::Tab { col } => {
                let target = (*col as i64).saturating_sub(1).max(0);
                let tv = self.b.imm(target);
                match sink {
                    WriteSink::Internal { pos_slot, .. }
                    | WriteSink::InternalArray { pos_slot, .. } => {
                        self.b.store_local(*pos_slot, tv, StoreKind::I64);
                    }
                    WriteSink::BufferedUnit { rec_ptr, .. } => {
                        let pos_p = self.b.binop_imm(BinOp::Add, *rec_ptr, 16);
                        self.b.store(pos_p, tv, StoreKind::I64);
                    }
                    WriteSink::Unit(_) => {}
                }
            }
            FmtItem::TabLeft(n) => {
                let delta = (*n).min(MAX_FMT_WIDTH) as i64;
                match sink {
                    WriteSink::Internal { pos_slot, .. }
                    | WriteSink::InternalArray { pos_slot, .. } => {
                        let cur = self.b.load_local(*pos_slot, LoadKind::I64);
                        let raw = self.b.binop_imm(BinOp::Sub, cur, delta);
                        let np = self.clamp_min_i64(raw, 0);
                        self.b.store_local(*pos_slot, np, StoreKind::I64);
                    }
                    WriteSink::BufferedUnit { rec_ptr, .. } => {
                        let pos_p = self.b.binop_imm(BinOp::Add, *rec_ptr, 16);
                        let cur = self.b.load(pos_p, LoadKind::I64);
                        let raw = self.b.binop_imm(BinOp::Sub, cur, delta);
                        let np = self.clamp_min_i64(raw, 0);
                        self.b.store(pos_p, np, StoreKind::I64);
                    }
                    WriteSink::Unit(_) => {}
                }
            }
            _ => {}
        }
    }

    fn emit_non_data_list(&mut self, sink: &WriteSink, items: &[FmtItem]) {
        for it in items {
            self.emit_non_data_fmt(sink, it);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_formatted_rval_static(
        &mut self,
        sink: &WriteSink,
        rv: &RVal,
        base: BaseType,
        plan: &FmtPlan,
        step_idx: &mut usize,
        suppress_nl: &mut bool,
        depth: usize,
    ) {
        if let BaseType::Derived(did) = base {
            if let RVal::Aggregate { ptr, .. } = rv {
                self.emit_derived_leaf_foreach(did, *ptr, depth, &mut |this, ep, bt, cl| {
                    let frv = this.load_rval_from_ptr(ep, bt, cl);
                    this.emit_formatted_rval_static(
                        sink,
                        &frv,
                        bt,
                        plan,
                        step_idx,
                        suppress_nl,
                        depth + 1,
                    );
                });
            }
            return;
        }
        if let RVal::Complex { re, im, kind } = rv {
            let rbt = BaseType::Real(*kind);
            self.emit_formatted_rval_static(
                sink,
                &RVal::Scalar(*re),
                rbt,
                plan,
                step_idx,
                suppress_nl,
                depth,
            );
            self.emit_formatted_rval_static(
                sink,
                &RVal::Scalar(*im),
                rbt,
                plan,
                step_idx,
                suppress_nl,
                depth,
            );
            return;
        }
        if plan.steps.is_empty() {
            self.emit_list_rval(sink, rv, base, true, depth);
            return;
        }
        if plan.needs_revert(*step_idx) {
            self.emit_non_data_list(sink, &plan.tail_revert);
            if plan.tail_revert_no_advance {
                *suppress_nl = true;
            }
            self.emit_sink_lit(sink, "\n");
            *step_idx = plan.revert_step;
        }
        let st = plan.step_for_idx(*step_idx).expect("fmt step");
        self.emit_non_data_list(sink, &st.data_prefix);
        if st.data_no_advance {
            *suppress_nl = true;
        }
        self.emit_write_rval_with_desc(sink, rv, base, &st.data);
        *step_idx += 1;
    }

    fn emit_formatted_write_item_static(
        &mut self,
        sink: &WriteSink,
        item: &HirIoItem,
        plan: &FmtPlan,
        step_idx: &mut usize,
        suppress_nl: &mut bool,
    ) {
        if let HirIoItem::Expr(e) = item {
            let rv = self.eval_expr(e);
            self.emit_formatted_rval_static(sink, &rv, e.ty.base, plan, step_idx, suppress_nl, 0);
            self.emit_cleanup_scalar_rval(&rv);
        }
    }

    fn emit_formatted_write_item_dyn(
        &mut self,
        sink: &WriteSink,
        item: &HirIoItem,
        plan: &FmtPlan,
        step_s: i64,
        suppress_nl_s: Option<i64>,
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
                        this.emit_formatted_write_item_dyn(sink, sub, plan, step_s, suppress_nl_s);
                    }
                });
            }
            HirIoItem::Expr(e) => {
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
                    self.emit_array_foreach(desc_ptr, e.ty.rank(), |this, elem_ptr| {
                        let rv = this.load_rval_from_ptr(elem_ptr, bt, Some(esz));
                        this.emit_formatted_rval_dyn(sink, &rv, bt, plan, step_s, suppress_nl_s, 0);
                    });
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &e.ty);
                    }
                    return;
                }
                let rv = self.eval_expr(e);
                self.emit_formatted_rval_dyn(sink, &rv, e.ty.base, plan, step_s, suppress_nl_s, 0);
                self.emit_cleanup_scalar_rval(&rv);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_formatted_rval_dyn(
        &mut self,
        sink: &WriteSink,
        rv: &RVal,
        base: BaseType,
        plan: &FmtPlan,
        step_s: i64,
        suppress_nl_s: Option<i64>,
        depth: usize,
    ) {
        if let BaseType::Derived(did) = base {
            if let RVal::Aggregate { ptr, .. } = rv {
                self.emit_derived_leaf_foreach(did, *ptr, depth, &mut |this, ep, bt, cl| {
                    let frv = this.load_rval_from_ptr(ep, bt, cl);
                    this.emit_formatted_rval_dyn(
                        sink,
                        &frv,
                        bt,
                        plan,
                        step_s,
                        suppress_nl_s,
                        depth + 1,
                    );
                });
            }
            return;
        }
        if let RVal::Complex { re, im, kind } = rv {
            let rbt = BaseType::Real(*kind);
            self.emit_formatted_rval_dyn(
                sink,
                &RVal::Scalar(*re),
                rbt,
                plan,
                step_s,
                suppress_nl_s,
                depth,
            );
            self.emit_formatted_rval_dyn(
                sink,
                &RVal::Scalar(*im),
                rbt,
                plan,
                step_s,
                suppress_nl_s,
                depth,
            );
            return;
        }
        if plan.runs.is_empty() {
            self.emit_list_rval(sink, rv, base, true, depth);
            return;
        }

        self.emit_fmt_dyn_dispatch(
            plan,
            step_s,
            |this| {
                this.emit_non_data_list(sink, &plan.tail_revert);
                if plan.tail_revert_no_advance
                    && let Some(sn_s) = suppress_nl_s
                {
                    let one = this.b.imm(1);
                    this.b.store_local(sn_s, one, StoreKind::I64);
                }
                this.emit_sink_lit(sink, "\n");
            },
            |this, st| {
                this.emit_non_data_list(sink, &st.data_prefix);
                if st.data_no_advance
                    && let Some(sn_s) = suppress_nl_s
                {
                    let one = this.b.imm(1);
                    this.b.store_local(sn_s, one, StoreKind::I64);
                }
                this.emit_write_rval_with_desc(sink, rv, base, &st.data);
            },
        );
    }

    fn emit_formatted_trail_dyn(
        &mut self,
        sink: &WriteSink,
        plan: &FmtPlan,
        step_s: i64,
        suppress_nl_s: Option<i64>,
    ) {
        let has_tail = !plan.tail_trail.is_empty() || plan.tail_trail_no_advance;
        let active_runs: Vec<(usize, usize, &FmtStep)> = plan
            .runs
            .iter()
            .filter(|r| !r.step.trail_items.is_empty() || r.step.trail_no_advance)
            .map(|r| (r.start_idx, r.end_idx, &r.step))
            .collect();
        self.emit_fmt_trail_dispatch(
            plan,
            step_s,
            has_tail,
            &active_runs,
            |this| {
                this.emit_non_data_list(sink, &plan.tail_trail);
                if plan.tail_trail_no_advance
                    && let Some(sn_s) = suppress_nl_s
                {
                    let one = this.b.imm(1);
                    this.b.store_local(sn_s, one, StoreKind::I64);
                }
            },
            |this, step| {
                this.emit_non_data_list(sink, &step.trail_items);
                if step.trail_no_advance
                    && let Some(sn_s) = suppress_nl_s
                {
                    let one = this.b.imm(1);
                    this.b.store_local(sn_s, one, StoreKind::I64);
                }
            },
        );
    }

    fn emit_write_rval_with_desc(
        &mut self,
        sink: &WriteSink,
        rv: &RVal,
        base: BaseType,
        desc: &FmtItem,
    ) {
        match (rv, desc) {
            (RVal::Scalar(v), FmtItem::Int { width, min_digits }) => {
                let iv = self.to_i64(*v, base);
                let cfmt = match (*width, *min_digits) {
                    (0, None) => String::from("%lld"),
                    (w, None) => format!("%{w}lld"),
                    (w, Some(m)) => format!("%{w}.{m}lld"),
                };
                self.emit_sink_c_formatted(sink, &cfmt, alloc::vec![iv], FpMask::EMPTY);
            }
            (RVal::Scalar(v), FmtItem::Fixed { width, prec }) => {
                let fv = self.to_f64(*v, base);
                let cfmt = if *width == 0 {
                    format!("%.{prec}f")
                } else {
                    format!("%{width}.{prec}f")
                };
                let mut fpm = FpMask::EMPTY;
                fpm.set(0);
                self.emit_sink_c_formatted(sink, &cfmt, alloc::vec![fv], fpm);
            }
            (RVal::Scalar(v), FmtItem::Exp { width, prec, .. }) => {
                let fv = self.to_f64(*v, base);
                let cfmt = if *width == 0 {
                    format!("%.{prec}E")
                } else {
                    format!("%{width}.{prec}E")
                };
                let mut fpm = FpMask::EMPTY;
                fpm.set(0);
                self.emit_sink_c_formatted(sink, &cfmt, alloc::vec![fv], fpm);
            }
            (RVal::Scalar(v), FmtItem::General { width, prec }) => {
                if base.is_integer() {
                    let iv = self.to_i64(*v, base);
                    let cfmt = if *width == 0 {
                        String::from("%lld")
                    } else {
                        format!("%{width}lld")
                    };
                    self.emit_sink_c_formatted(sink, &cfmt, alloc::vec![iv], FpMask::EMPTY);
                } else if base.is_logical() {
                    self.emit_write_logical(sink, *v, *width);
                } else {
                    let fv = self.to_f64(*v, base);
                    let cfmt = if *width == 0 {
                        format!("%.{prec}G")
                    } else {
                        format!("%{width}.{prec}G")
                    };
                    let mut fpm = FpMask::EMPTY;
                    fpm.set(0);
                    self.emit_sink_c_formatted(sink, &cfmt, alloc::vec![fv], fpm);
                }
            }
            (RVal::Scalar(v), FmtItem::Logical { width }) => {
                self.emit_write_logical(sink, *v, *width);
            }
            (RVal::Char { ptr, len }, FmtItem::Char { .. } | FmtItem::General { .. }) => {
                let width_opt = match desc {
                    FmtItem::Char { width } => *width,
                    FmtItem::General { width, .. } => (*width > 0).then_some(*width),
                    _ => None,
                };
                let len_cl = self.clamp_min_i64(*len, 0);
                if let Some(w) = width_opt {
                    let w_cap = w.min(MAX_FMT_WIDTH);
                    let wv = self.b.imm(w_cap as i64);
                    let raw_pad = self.b.binop(BinOp::Sub, wv, len_cl);
                    let pad = self.clamp_min_i64(raw_pad, 0);
                    let need_pad = self.b.binop_imm(BinOp::Gt, pad, 0);
                    let pad_bb = self.b.new_block();
                    let emit_bb = self.b.new_block();
                    self.b.branch_nonzero(need_pad, pad_bb, emit_bb);
                    self.b.switch_to(pad_bb);
                    let sp_bytes = alloc::vec![b' '; w_cap];
                    let sp_off = self.m.intern_bytes(&sp_bytes, false);
                    let sp_ptr = self.b.imm_data(sp_off);
                    self.emit_sink_bytes(sink, sp_ptr, pad);
                    self.b.jmp(emit_bb);

                    self.b.switch_to(emit_bb);
                    let olen = self.min_i64(len_cl, wv);
                    self.emit_sink_bytes(sink, *ptr, olen);
                } else {
                    self.emit_sink_bytes(sink, *ptr, len_cl);
                }
            }
            _ => self.emit_list_rval(sink, rv, base, false, 0),
        }
    }

    fn emit_write_logical(&mut self, sink: &WriteSink, val: ValueId, width: usize) {
        if width > 1 {
            let pad: String = core::iter::repeat_n(' ', (width - 1).min(MAX_FMT_WIDTH)).collect();
            self.emit_sink_lit(sink, &pad);
        }
        let t_bb = self.b.new_block();
        let f_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(val, t_bb, f_bb);
        self.b.switch_to(t_bb);
        self.emit_sink_lit(sink, "T");
        self.b.jmp(done_bb);
        self.b.switch_to(f_bb);
        self.emit_sink_lit(sink, "F");
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    fn emit_list_write_item(&mut self, sink: &WriteSink, item: &HirIoItem, first: &mut bool) {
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
                        let mut f = false;
                        this.emit_list_write_item(sink, sub, &mut f);
                    }
                });
                *first = false;
            }
            HirIoItem::Expr(e) => {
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
                    self.emit_array_foreach(desc_ptr, e.ty.rank(), |this, elem_ptr| {
                        let rv = this.load_rval_from_ptr(elem_ptr, bt, Some(esz));
                        this.emit_list_rval(sink, &rv, bt, true, 0);
                    });
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &e.ty);
                    }
                    *first = false;
                    return;
                }
                let rv = self.eval_expr(e);
                let sep = !*first;
                self.emit_list_rval(sink, &rv, e.ty.base, sep, 0);
                self.emit_cleanup_scalar_rval(&rv);
                *first = false;
            }
        }
    }

    fn emit_list_rval(
        &mut self,
        sink: &WriteSink,
        rv: &RVal,
        base: BaseType,
        leading_space: bool,
        depth: usize,
    ) {
        if leading_space {
            self.emit_sink_lit(sink, " ");
        }
        match rv {
            RVal::Scalar(v) => match base {
                BaseType::Integer(_) => {
                    let iv = self.to_i64(*v, base);
                    self.emit_sink_c_formatted(sink, "%lld", alloc::vec![iv], FpMask::EMPTY);
                }
                BaseType::Real(_) => {
                    let fv = self.to_f64(*v, base);
                    let mut fpm = FpMask::EMPTY;
                    fpm.set(0);
                    let fmt = if matches!(base, BaseType::Real(4)) {
                        "%.8g"
                    } else {
                        "%.17g"
                    };
                    self.emit_sink_c_formatted(sink, fmt, alloc::vec![fv], fpm);
                }
                BaseType::Logical(_) => {
                    self.emit_write_logical(sink, *v, 1);
                }
                _ => {
                    self.emit_sink_c_formatted(sink, "%lld", alloc::vec![*v], FpMask::EMPTY);
                }
            },
            RVal::Complex { re, im, kind } => {
                let r = self.to_f64(*re, BaseType::Real(*kind));
                let i = self.to_f64(*im, BaseType::Real(*kind));
                let mut fpm = FpMask::EMPTY;
                fpm.set(0);
                fpm.set(1);
                self.emit_sink_c_formatted(sink, "(%.17g,%.17g)", alloc::vec![r, i], fpm);
            }
            RVal::Char { ptr, len } => {
                self.emit_sink_bytes(sink, *ptr, *len);
            }
            RVal::Aggregate {
                ptr, derived_id, ..
            } => {
                let need_sp_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(need_sp_s, z, StoreKind::I64);
                self.emit_derived_leaf_foreach(
                    *derived_id,
                    *ptr,
                    depth,
                    &mut |this, ep, bt, cl| {
                        let need = this.b.load_local(need_sp_s, LoadKind::I64);
                        let sp_bb = this.b.new_block();
                        let go_bb = this.b.new_block();
                        this.b.branch_nonzero(need, sp_bb, go_bb);
                        this.b.switch_to(sp_bb);
                        this.emit_sink_lit(sink, " ");
                        this.b.jmp(go_bb);
                        this.b.switch_to(go_bb);
                        let one = this.b.imm(1);
                        this.b.store_local(need_sp_s, one, StoreKind::I64);
                        let rv = this.load_rval_from_ptr(ep, bt, cl);
                        this.emit_list_rval(sink, &rv, bt, false, depth + 1);
                    },
                );
            }
            _ => {}
        }
    }

    fn emit_unformatted_write_item(&mut self, sink: &WriteSink, item: &HirIoItem) {
        match item {
            HirIoItem::Expr(e) => {
                if e.ty.is_array() {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(e)
                    else {
                        return;
                    };
                    let esz = self.load_desc_elem_size(desc_ptr);
                    self.emit_array_foreach(desc_ptr, e.ty.rank(), |this, elem_ptr| {
                        this.emit_sink_bytes(sink, elem_ptr, esz);
                    });
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &e.ty);
                    }
                } else if e.ty.base.is_character() {
                    let RVal::Char { ptr, len } = self.eval_expr(e) else {
                        return;
                    };
                    self.emit_sink_bytes(sink, ptr, len);
                } else {
                    let (ptr, owned_agg) = self.eval_expr_addr_or_spill_owned(e);
                    let len = self.b.imm(self.m.hir.types.base_size_of(e.ty.base) as i64);
                    self.emit_sink_bytes(sink, ptr, len);
                    if let Some((ap, did)) = owned_agg
                        && self.m.hir.types.derived_has_allocatable(did)
                    {
                        self.emit_dealloc_derived_components(ap, did, 0);
                    }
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
                        this.emit_unformatted_write_item(sink, sub);
                    }
                });
            }
        }
    }
}
