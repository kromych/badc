//! Fortran formatted, list-directed, internal-file, and unformatted `WRITE`/`PRINT` lowering.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, BlockId, FpMask, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::target::CallConv;

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::super::expr::RVal;
use super::super::runtime::{ensure_io_direct_flush, ensure_io_rec_write, ensure_io_write_bytes};
use super::super::stmt::FuncIrGen;
use super::{FMT_STATE_LEN, FMT_STATE_SIZE, FormatText, fmt_state_msg};

/// What an engine transfer writes: items under a format, or list-directed without
/// one, or a namelist group.
enum EngineBody<'h> {
    Items(Option<FormatText>, &'h [HirIoItem]),
    Namelist(&'h str, &'h [HirNamelistEntry]),
}

/// A part of the name of a namelist object: text, or an element's subscripts.
enum NamePart {
    Text(String),
    Subs(Vec<ValueId>),
}

/// Output sink target for `WRITE` / `PRINT`.
enum WriteSink {
    Unit(ValueId),
    /// A record built in memory: a direct-access one, filled to its length with byte `fill`
    /// (F2018 12.3.3.3), or a sequential unformatted one.
    Direct {
        unit: ValueId,
        rec_ptr: ValueId,
        fill: i64,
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

/// The status of a WRITE to a unit (`emit_io_status`), and the block where its transfer
/// and the refusal of an unconnected unit meet.
type UnitJoin = Option<(ValueId, BlockId)>;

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
            WriteSink::Direct { rec_ptr, .. } => {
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
                WriteSink::Direct {
                    unit,
                    rec_ptr,
                    fill,
                } => {
                    self.emit_direct_flush(*unit, *rec_ptr, *fill, 0);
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
                // The format engine refuses a second record of the file.
                WriteSink::Internal { .. } => return,
                WriteSink::Unit(_) => {}
            }
        }
        let off = self.m.intern_bytes(s.as_bytes(), false);
        let p = self.b.imm_data(off);
        let l = self.b.imm(s.len() as i64);
        self.emit_sink_bytes(sink, p, l);
    }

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
        WriteSink::Direct {
            unit,
            rec_ptr,
            fill: i64::from(fill),
        }
    }

    /// End a direct-access transfer: write the record, with `pending` only one that holds
    /// data, and free the buffer. Returns the status, nonzero for a failed record.
    fn finish_direct_write(&mut self, sink: &WriteSink, pending: i64) -> Option<ValueId> {
        let WriteSink::Direct {
            unit,
            rec_ptr,
            fill,
        } = *sink
        else {
            return None;
        };
        self.emit_direct_flush(unit, rec_ptr, fill, pending);
        let buf = self.b.load(rec_ptr, LoadKind::I64);
        self.emit_free(buf);
        let status_p = self.b.binop_imm(BinOp::Add, rec_ptr, 40);
        Some(self.b.load(status_p, LoadKind::I64))
    }

    /// End a sequential unformatted transfer: put the record `sink` holds and free it.
    /// Returns the status and the message of an error.
    fn finish_record_write(&mut self, sink: &WriteSink) -> (ValueId, ValueId) {
        let WriteSink::Direct { unit, rec_ptr, .. } = *sink else {
            unreachable!("a record sink")
        };
        let (slot_idx, _, fp) = self.load_unit_slot_and_fp(unit);
        let row = self.emit_unit_conn_row(slot_idx);
        let msg_slot = self.b.alloc_synthetic_struct(8, 8);
        let msg_p = self.b.local_addr(msg_slot);
        let z = self.b.imm(0);
        self.b.store(msg_p, z, StoreKind::I64);
        let buf = self.b.load(rec_ptr, LoadKind::I64);
        let len_p = self.b.binop_imm(BinOp::Add, rec_ptr, 24);
        let len = self.b.load(len_p, LoadKind::I64);
        let args = alloc::vec![fp, row, buf, len, msg_p];
        let status = self.fmt_call("__badc_f90_rec_put", args, FpMask::EMPTY);
        self.emit_free(buf);
        (status, self.b.load(msg_p, self.m.ptr_load_kind()))
    }

    /// Lower a `WRITE` / `PRINT` statement.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lower_write_stmt(
        &mut self,
        unit: &HirIoUnit,
        fmt: &HirIoFmt,
        cond: &HirIoCond,
        advance_no: bool,
        rec: Option<&HirExpr>,
        modes: &HirIoModes,
        items: &[HirIoItem],
    ) {
        let sp = self.save_alloca_stack();
        let z = self.b.imm(0);
        // A unit takes the status of the transfer and of its stream, or of the unit not
        // being connected, and both meet at a block. PRINT and the unit `*` take the state
        // of the stream only when they handle an error: one they do not handle ends the
        // program, which termination does with the stream's error (F2018 12.11.1 p1).
        let checked = match unit {
            HirIoUnit::UnitNum(_) => true,
            HirIoUnit::Stdout | HirIoUnit::Stdin => cond.iostat.is_some() || cond.err.is_some(),
            HirIoUnit::InternalString(_) => false,
        };
        let join = checked.then(|| (self.emit_io_status(z, z), self.b.new_block()));
        // The status and message of the transfer, and whether the engine reported it.
        let (status, msg, ended) =
            self.emit_write(unit, fmt, (cond, join), advance_no, rec, modes, items);
        let Some((st, join_bb)) = join else {
            self.restore_alloca_stack(sp);
            self.complete_io(status.unwrap_or(z), msg.unwrap_or(z), cond, ended);
            return;
        };
        self.emit_io_check(st, status.unwrap_or(z), msg.unwrap_or(z), z);
        self.b.jmp(join_bb);
        self.b.switch_to(join_bb);
        self.restore_alloca_stack(sp);
        self.complete_io_status(st, cond);
    }

    /// The stream of unit `u` of a WRITE and its connection go to the status of `join`, or
    /// with no file whether `u` is unit 0, standard error. When `u` is not connected, the
    /// status is an error and the statement goes on at the block of `join`.
    fn emit_write_unit_check(&mut self, u: ValueId, join: UnitJoin) {
        let Some((st, join_bb)) = join else {
            return;
        };
        let (slot_idx, _, fp) = self.load_unit_slot_and_fp(u);
        let file_bb = self.b.new_block();
        let none_bb = self.b.new_block();
        let fail_bb = self.b.new_block();
        let go_bb = self.b.new_block();
        self.b.branch_nonzero(fp, file_bb, none_bb);
        self.b.switch_to(file_bb);
        let row = self.emit_unit_conn_row(slot_idx);
        self.store_io_stream(st, fp, row);
        self.b.jmp(go_bb);
        self.b.switch_to(none_bb);
        let unit0 = self.b.binop_imm(BinOp::Eq, u, 0);
        self.store_io_stream(st, fp, unit0);
        let unconnected = self.emit_unit_unconnected(u);
        self.b.branch_nonzero(unconnected, fail_bb, go_bb);
        self.b.switch_to(fail_bb);
        let msg = self.cstr("unit not connected");
        self.store_io_status(st, unconnected, msg);
        self.b.jmp(join_bb);
        self.b.switch_to(go_bb);
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_write(
        &mut self,
        unit: &HirIoUnit,
        fmt: &HirIoFmt,
        (cond, join): (&HirIoCond, UnitJoin),
        advance_no: bool,
        rec: Option<&HirExpr>,
        modes: &HirIoModes,
        items: &[HirIoItem],
    ) -> (Option<ValueId>, Option<ValueId>, bool) {
        // Unformatted binary write to unit.
        if matches!(fmt, HirIoFmt::Unformatted) {
            if let HirIoUnit::UnitNum(ue) = unit {
                let u = self.eval_scalar_i64(ue);
                self.emit_write_unit_check(u, join);
                if let Some(re) = rec {
                    let r = self.eval_scalar_i64(re);
                    let sink = self.direct_sink(u, r, 0);
                    for it in items {
                        self.emit_unformatted_write_item(&sink, it);
                    }
                    return (self.finish_direct_write(&sink, 0), None, false);
                }
                self.emit_sync_unit_mode(u, 2, join.map(|(st, _)| st));
                let z = self.b.imm(0);
                let sink = self.direct_sink(u, z, 0);
                for it in items {
                    self.emit_unformatted_write_item(&sink, it);
                }
                let (status, msg) = self.finish_record_write(&sink);
                return (Some(status), Some(msg), false);
            }
            return (None, None, true);
        }

        let modes = self.io_mode_word(modes, false);
        let direct_rec = rec.map(|re| self.eval_scalar_i64(re));
        let make_unit_sink = |this: &mut Self, u: ValueId| -> WriteSink {
            if let Some(r) = direct_rec {
                return this.direct_sink(u, r, b' ');
            }
            this.emit_sync_unit_mode(u, 2, join.map(|(st, _)| st));
            WriteSink::Unit(u)
        };
        let sink = match unit {
            HirIoUnit::Stdout | HirIoUnit::Stdin => {
                let u = self.b.imm(if matches!(unit, HirIoUnit::Stdout) {
                    6
                } else {
                    5
                });
                self.emit_write_unit_check(u, join);
                make_unit_sink(self, u)
            }
            HirIoUnit::UnitNum(ue) => {
                let u = self.eval_scalar_i64(ue);
                self.emit_write_unit_check(u, join);
                make_unit_sink(self, u)
            }
            HirIoUnit::InternalString(se) => {
                if se.ty.is_array() {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(se)
                    else {
                        return (None, None, true);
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
                        return (None, None, true);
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
        let newline = !advance_no && !is_internal_sink;
        let body = match fmt {
            HirIoFmt::Namelist { group, entries } => EngineBody::Namelist(group, entries),
            _ => EngineBody::Items(self.format_spec(fmt), items),
        };
        let handled = Self::engine_handled(cond);
        let (status, st) = self.emit_formatted_write(&sink, body, (newline, modes), handled);
        let msg = cond.iomsg.as_ref().map(|_| {
            let p = (self.b).binop_imm(BinOp::Add, st, fmt_state_msg(self.m.ptr_size()));
            self.b.load(p, self.m.ptr_load_kind())
        });
        match sink {
            WriteSink::Direct { .. } => {
                // A record the engine completed that the file did not take.
                let failed = self.finish_direct_write(&sink, 1).unwrap_or(status);
                let failed = self.b.binop_imm(BinOp::Ne, failed, 0);
                let clean = self.b.binop_imm(BinOp::Eq, status, 0);
                let failed = self.b.binop(BinOp::And, clean, failed);
                let status = self.b.binop(BinOp::Add, status, failed);
                return (Some(status), msg, false);
            }
            WriteSink::InternalArray {
                owned_buf: Some(ob),
                ..
            } => {
                self.emit_free(ob);
            }
            _ => {}
        }
        (Some(status), msg, true)
    }

    /// A formatted, list-directed, or namelist transfer (F2018 13): the format engine
    /// edits each value and hands back each record it completes for `sink`; the last one
    /// ends with a newline when `newline` is set and the format does not suppress it.
    fn emit_formatted_write(
        &mut self,
        sink: &WriteSink,
        body: EngineBody<'_>,
        (newline, modes): (bool, ValueId),
        handled: i64,
    ) -> (ValueId, ValueId) {
        let slot = self.b.alloc_synthetic_struct(FMT_STATE_SIZE, 8);
        let st = self.b.local_addr(slot);
        let (reclen, nrecs) = match *sink {
            WriteSink::Internal { len, .. } => (len, self.b.imm(1)),
            WriteSink::InternalArray {
                rec_len,
                total_elems,
                ..
            } => (rec_len, total_elems),
            WriteSink::Unit(_) | WriteSink::Direct { .. } => (self.b.imm(-1), self.b.imm(-1)),
        };
        let internal = !matches!(sink, WriteSink::Unit(_) | WriteSink::Direct { .. });
        let (fmt, items, nml) = match body {
            EngineBody::Items(fmt, items) => (fmt, items, None),
            EngineBody::Namelist(group, entries) => (None, &[][..], Some((group, entries))),
        };
        let list = fmt.is_none();
        let rc = if let Some(fmt) = fmt {
            let begin = alloc::vec![st, fmt.ptr, fmt.len, reclen, nrecs];
            let rc = self.fmt_call("__badc_f90_fmt_begin", begin, FpMask::EMPTY);
            for (desc, buf, rank, base) in fmt.temps {
                self.emit_free_array_temp_raw(desc, buf, rank, base);
            }
            rc
        } else {
            let mode = match nml {
                None => 1,
                Some(_) if internal => 3,
                Some(_) => 2,
            };
            let begin = alloc::vec![st, reclen, nrecs, self.b.imm(mode)];
            self.fmt_call("__badc_f90_fmt_begin_list", begin, FpMask::EMPTY)
        };
        let unit = match *sink {
            WriteSink::Unit(u) | WriteSink::Direct { unit: u, .. } => Some(u),
            _ => None,
        };
        self.emit_fmt_modes(st, unit, modes);
        let items_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_zero(rc, items_bb, done_bb);
        self.b.switch_to(items_bb);
        for it in items {
            self.emit_formatted_item(sink, st, it, list);
        }
        if let Some((group, entries)) = nml {
            self.emit_nml_group(sink, st, group, entries);
        }
        let r = self.emit_fmt_put(
            sink,
            st,
            "__badc_f90_fmt_end",
            alloc::vec![st],
            FpMask::EMPTY,
        );
        let last = self.b.binop_imm(BinOp::Ge, r, 2);
        let last_bb = self.b.new_block();
        self.b.branch_nonzero(last, last_bb, done_bb);
        self.b.switch_to(last_bb);
        self.emit_fmt_record(sink, st);
        if newline {
            let ends = self.b.binop_imm(BinOp::Eq, r, 2);
            let nl_bb = self.b.new_block();
            self.b.branch_nonzero(ends, nl_bb, done_bb);
            self.b.switch_to(nl_bb);
            self.emit_sink_lit(sink, "\n");
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        let handled = self.b.imm(handled);
        let finish = alloc::vec![st, handled];
        let status = self.fmt_call("__badc_f90_fmt_finish", finish, FpMask::EMPTY);
        (status, st)
    }

    /// Write the record the engine state `st` holds to `sink`.
    fn emit_fmt_record(&mut self, sink: &WriteSink, st: ValueId) {
        let rec = self.b.load(st, self.m.ptr_load_kind());
        let len_p = self.b.binop_imm(BinOp::Add, st, FMT_STATE_LEN);
        let len = self.b.load(len_p, LoadKind::I64);
        self.emit_sink_bytes(sink, rec, len);
    }

    /// Call engine entry `name` until it returns other than 1, which hands back a
    /// complete record for `sink`; return that result.
    fn emit_fmt_put(
        &mut self,
        sink: &WriteSink,
        st: ValueId,
        name: &'static str,
        args: Vec<ValueId>,
        fp: FpMask,
    ) -> ValueId {
        let call_bb = self.b.new_block();
        self.b.jmp(call_bb);
        self.b.switch_to(call_bb);
        let r = self.fmt_call(name, args, fp);
        let ready = self.b.binop_imm(BinOp::Eq, r, 1);
        let rec_bb = self.b.new_block();
        let next_bb = self.b.new_block();
        self.b.branch_nonzero(ready, rec_bb, next_bb);
        self.b.switch_to(rec_bb);
        self.emit_fmt_record(sink, st);
        self.emit_sink_lit(sink, "\n");
        self.b.jmp(call_bb);
        self.b.switch_to(next_bb);
        r
    }

    fn emit_formatted_item(&mut self, sink: &WriteSink, st: ValueId, item: &HirIoItem, list: bool) {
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
                        this.emit_formatted_item(sink, st, sub, list);
                    }
                });
            }
            HirIoItem::Expr(e) if e.ty.is_array() => {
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
                    this.emit_formatted_rval(sink, st, &rv, bt, (list, 0));
                });
                if let Some(ob) = owned_buf {
                    self.emit_free_array_temp(desc_ptr, ob, &e.ty);
                }
            }
            HirIoItem::Expr(e) => {
                let rv = self.eval_expr(e);
                self.emit_formatted_rval(sink, st, &rv, e.ty.base, (list, 0));
                self.emit_cleanup_scalar_rval(&rv);
            }
        }
    }

    /// Pass `rv` to the engine: a derived-type value as its components (F2018 12.6.3),
    /// and a complex value as its two parts but to list-directed output.
    fn emit_formatted_rval(
        &mut self,
        sink: &WriteSink,
        st: ValueId,
        rv: &RVal,
        base: BaseType,
        (list, depth): (bool, usize),
    ) {
        let mut fp = FpMask::EMPTY;
        let (name, args) = match (rv, base) {
            (RVal::Aggregate { ptr, .. }, BaseType::Derived(did)) => {
                self.emit_derived_leaf_foreach(did, *ptr, depth, &mut |this, ep, bt, cl| {
                    let frv = this.load_rval_from_ptr(ep, bt, cl);
                    this.emit_formatted_rval(sink, st, &frv, bt, (list, depth + 1));
                });
                return;
            }
            (RVal::Complex { re, im, kind }, _) if list => {
                let bt = BaseType::Real(*kind);
                fp.set(1);
                fp.set(2);
                let (re, im) = (self.to_f64(*re, bt), self.to_f64(*im, bt));
                let kind = self.b.imm(if *kind == 4 { 4 } else { 8 });
                ("__badc_f90_fmt_put_complex", alloc::vec![re, im, kind])
            }
            (RVal::Complex { re, im, kind }, _) => {
                let bt = BaseType::Real(*kind);
                self.emit_formatted_rval(sink, st, &RVal::Scalar(*re), bt, (list, depth));
                self.emit_formatted_rval(sink, st, &RVal::Scalar(*im), bt, (list, depth));
                return;
            }
            (RVal::Char { ptr, len }, _) => ("__badc_f90_fmt_put_char", alloc::vec![*ptr, *len]),
            (RVal::Scalar(v), BaseType::Real(k)) => {
                fp.set(1);
                let v = self.to_f64(*v, base);
                let kind = self.b.imm(if k == 4 { 4 } else { 8 });
                ("__badc_f90_fmt_put_real", alloc::vec![v, kind])
            }
            (RVal::Scalar(v), BaseType::Logical(_)) => {
                let v = self.to_i64(*v, base);
                ("__badc_f90_fmt_put_logical", alloc::vec![v])
            }
            (RVal::Scalar(v), BaseType::Integer(k)) => {
                let v = self.to_i64(*v, base);
                let kind = self.b.imm(i64::from(k));
                ("__badc_f90_fmt_put_int", alloc::vec![v, kind])
            }
            _ => return,
        };
        let mut call_args = alloc::vec![st];
        call_args.extend(args);
        self.emit_fmt_put(sink, st, name, call_args, fp);
    }

    /// Namelist group `group` (F2018 13.11.4): each object as its name and values, a
    /// derived-type object as its components named `NAME%COMP`, and an element of a
    /// derived-type array named with its subscripts.
    fn emit_nml_group(
        &mut self,
        sink: &WriteSink,
        st: ValueId,
        group: &str,
        entries: &[HirNamelistEntry],
    ) {
        self.emit_nml_text(sink, st, &format!("&{}", group.to_ascii_uppercase()), 2);
        for ent in entries {
            let ty = &ent.target.ty;
            let mut path = alloc::vec![NamePart::Text(ent.name.to_ascii_uppercase())];
            if ty.is_array() {
                let RVal::Array {
                    desc_ptr,
                    owned_buf,
                } = self.eval_expr(&ent.target)
                else {
                    continue;
                };
                self.emit_nml_array(sink, st, &mut path, desc_ptr, (ty.rank(), ty.base));
                if let Some(ob) = owned_buf {
                    self.emit_free_array_temp(desc_ptr, ob, ty);
                }
                continue;
            }
            match (ty.base, self.eval_expr(&ent.target)) {
                (BaseType::Derived(did), RVal::Aggregate { ptr, .. }) => {
                    self.emit_nml_derived(sink, st, &mut path, ptr, did);
                }
                (_, RVal::Char { ptr, len }) => {
                    self.emit_nml_name(sink, st, &path);
                    self.emit_nml_value(sink, st, ptr, ty.base, Some(len));
                }
                _ => {
                    let ptr = self.eval_lvalue_ptr(&ent.target);
                    self.emit_nml_name(sink, st, &path);
                    self.emit_nml_value(sink, st, ptr, ty.base, None);
                }
            }
        }
        self.emit_nml_text(sink, st, "/", 1);
    }

    /// Text of a namelist record; `start` as `__badc_f90_nml_name` takes it.
    fn emit_nml_text(&mut self, sink: &WriteSink, st: ValueId, text: &str, start: i64) {
        let off = self.m.intern_bytes(text.as_bytes(), false);
        let args = alloc::vec![
            st,
            self.b.imm_data(off),
            self.b.imm(text.len() as i64),
            self.b.imm(start)
        ];
        self.emit_fmt_put(sink, st, "__badc_f90_nml_name", args, FpMask::EMPTY);
    }

    fn emit_nml_name(&mut self, sink: &WriteSink, st: ValueId, path: &[NamePart]) {
        for (i, part) in path.iter().enumerate() {
            match part {
                NamePart::Text(t) => self.emit_nml_text(sink, st, t, i64::from(i == 0)),
                NamePart::Subs(subs) => {
                    for (k, &v) in subs.iter().enumerate() {
                        let first = self.b.imm(i64::from(k == 0));
                        let last = self.b.imm(i64::from(k + 1 == subs.len()));
                        let args = alloc::vec![st, v, first, last];
                        self.fmt_call("__badc_f90_nml_subscript", args, FpMask::EMPTY);
                    }
                }
            }
        }
        self.emit_nml_text(sink, st, "=", 0);
    }

    /// The value at `ptr` of type `base`, `char_len` characters long for a character one.
    fn emit_nml_value(
        &mut self,
        sink: &WriteSink,
        st: ValueId,
        ptr: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
    ) {
        let (ty, size) = match base {
            BaseType::Integer(k) => (0, self.b.imm(i64::from(k))),
            BaseType::Real(k) => (1, self.b.imm(if k <= 4 { 4 } else { 8 })),
            BaseType::Logical(k) => (2, self.b.imm(i64::from(k))),
            BaseType::Character(_) => {
                let n = self.m.hir.types.base_size_of(base) as i64;
                (3, char_len.unwrap_or_else(|| self.b.imm(n)))
            }
            BaseType::Complex(k) => (4, self.b.imm(if k <= 4 { 4 } else { 8 })),
            _ => return,
        };
        let args = alloc::vec![st, ptr, self.b.imm(ty), size];
        self.emit_fmt_put(sink, st, "__badc_f90_nml_put", args, FpMask::EMPTY);
    }

    /// The elements of the array `desc` of `rank` and type `base`: their values, or for
    /// a derived type each element's components under its subscripts.
    fn emit_nml_array(
        &mut self,
        sink: &WriteSink,
        st: ValueId,
        path: &mut Vec<NamePart>,
        desc: ValueId,
        (rank, base): (usize, BaseType),
    ) {
        let BaseType::Derived(did) = base else {
            self.emit_nml_name(sink, st, path);
            let esz = self.load_desc_elem_size(desc);
            self.emit_array_foreach(desc, rank, |this, elem| {
                this.emit_nml_value(sink, st, elem, base, Some(esz));
            });
            return;
        };
        let dims: Vec<(ValueId, ValueId)> = (0..rank)
            .map(|d| {
                let lo = self.desc_load_i64(desc, desc_dim_lower_off(d));
                (lo, self.desc_load_i64(desc, desc_dim_extent_off(d)))
            })
            .collect();
        let n_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(n_s, z, StoreKind::I64);
        self.emit_array_foreach(desc, rank, |this, elem| {
            let n = this.b.load_local(n_s, LoadKind::I64);
            let mut rem = n;
            let mut subs = Vec::with_capacity(rank);
            for (d, &(lo, ext)) in dims.iter().enumerate() {
                let i = if d + 1 < rank {
                    this.b.binop(BinOp::Mod, rem, ext)
                } else {
                    rem
                };
                if d + 1 < rank {
                    rem = this.b.binop(BinOp::Div, rem, ext);
                }
                subs.push(this.b.binop(BinOp::Add, lo, i));
            }
            path.push(NamePart::Subs(subs));
            this.emit_nml_derived(sink, st, path, elem, did);
            path.pop();
            let n1 = this.b.binop_imm(BinOp::Add, n, 1);
            this.b.store_local(n_s, n1, StoreKind::I64);
        });
    }

    /// The components of the derived-type value at `ptr`, each named `%COMP` after `path`.
    fn emit_nml_derived(
        &mut self,
        sink: &WriteSink,
        st: ValueId,
        path: &mut Vec<NamePart>,
        ptr: ValueId,
        did: DerivedId,
    ) {
        if path.len() > 32 {
            return;
        }
        let fields = self.m.hir.types.get_derived(did).fields.clone();
        for f in fields {
            let fptr = self.b.binop_imm(BinOp::Add, ptr, f.offset as i64);
            path.push(NamePart::Text(format!("%{}", f.name.to_ascii_uppercase())));
            if f.ty.is_array() {
                let (desc, _) = self.field_array_desc(&f, fptr);
                self.emit_nml_array(sink, st, path, desc, (f.ty.rank(), f.ty.base));
            } else {
                let (p, cl) = self.derived_scalar_field_ptr_and_len(&f, fptr);
                let run_bb = self.b.new_block();
                let skip_bb = self.b.new_block();
                self.b.branch_nonzero(p, run_bb, skip_bb);
                self.b.switch_to(run_bb);
                if let BaseType::Derived(sub) = f.ty.base {
                    self.emit_nml_derived(sink, st, path, p, sub);
                } else {
                    self.emit_nml_name(sink, st, path);
                    self.emit_nml_value(sink, st, p, f.ty.base, cl);
                }
                self.b.jmp(skip_bb);
                self.b.switch_to(skip_bb);
            }
            path.pop();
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
