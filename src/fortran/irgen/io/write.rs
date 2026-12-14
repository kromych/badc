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
use super::super::runtime::{ensure_io_direct_flush, ensure_io_rec_write, ensure_io_write_bytes};
use super::super::stmt::FuncIrGen;

/// Bytes a statement reserves for the state of the format engine
/// (`libc/lib/fortran_fmt.c`), which reads its record from offsets 0 and 8.
const FMT_STATE_SIZE: i64 = 128;

/// The text of a format; the engine copies what it keeps, so `temps`, the array
/// temporaries (descriptor, buffer, rank, base) holding it, are freed once it is parsed.
struct FormatText {
    ptr: ValueId,
    len: ValueId,
    temps: Vec<(ValueId, ValueId, usize, BaseType)>,
}

/// Output sink target for `WRITE` / `PRINT`.
enum WriteSink {
    Unit(ValueId),
    /// A direct-access transfer, whose records are filled to their length with byte `fill`
    /// (F2018 12.3.3.3).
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
        WriteSink::Direct {
            unit,
            rec_ptr,
            fill: i64::from(fill),
        }
    }

    /// End a direct-access transfer: write the record, with `pending` only one that holds
    /// data, free the buffer, and report a failed record to IOSTAT=, else end the program.
    fn finish_direct_write(&mut self, sink: &WriteSink, iostat: Option<&HirExpr>, pending: i64) {
        let WriteSink::Direct {
            unit,
            rec_ptr,
            fill,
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
            Some(ios) => self.store_iostat_on_error(ios, status),
            None => self.emit_exit_on_error(status),
        }
    }

    /// Store a nonzero `status` to IOSTAT=, which the statement set to zero.
    fn store_iostat_on_error(&mut self, ios: &HirExpr, status: ValueId) {
        let fail_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(status, fail_bb, done_bb);
        self.b.switch_to(fail_bb);
        self.store_iostat(ios, status);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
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

        let direct_rec = rec.map(|re| self.eval_scalar_i64(re));
        let make_unit_sink = |this: &mut Self, u: ValueId| -> WriteSink {
            if let Some(r) = direct_rec {
                return this.direct_sink(u, r, b' ');
            }
            this.emit_sync_unit_mode(u, 2);
            WriteSink::Unit(u)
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
        } else if let Some(spec) = self.format_spec(fmt) {
            let newline = !advance_no && !is_internal_sink;
            self.emit_formatted_write(&sink, spec, items, newline, iostat);
        } else {
            let mut first = true;
            for it in items {
                self.emit_list_write_item(&sink, it, &mut first);
            }
            if !advance_no && !is_internal_sink {
                self.emit_sink_lit(&sink, "\n");
            }
        }
        match sink {
            WriteSink::Direct { .. } => self.finish_direct_write(&sink, iostat, 1),
            WriteSink::InternalArray {
                owned_buf: Some(ob),
                ..
            } => {
                self.emit_free(ob);
            }
            _ => {}
        }
    }

    /// The address and length of the format `fmt` names: a FORMAT statement's or a
    /// character constant's text, or a character variable's value.
    fn format_spec(&mut self, fmt: &HirIoFmt) -> Option<FormatText> {
        let text = match fmt {
            HirIoFmt::Label(lbl) => format!("({})", self.proc.formats.get(lbl)?),
            HirIoFmt::Expr(e) => match &e.kind {
                HirExprKind::Const(ConstVal::Char(bytes)) => {
                    String::from_utf8_lossy(bytes).into_owned()
                }
                // F2018 13.2.1: the elements of a character array, concatenated in
                // array element order.
                _ if e.ty.is_array() => {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(e)
                    else {
                        return None;
                    };
                    let (rank, base) = (e.ty.rank(), e.ty.base);
                    let (tdesc, tbuf) = self.clone_array_to_temp(desc_ptr, rank, base);
                    let esz = self.load_desc_elem_size(desc_ptr);
                    let n = self.emit_desc_total_elems(desc_ptr, rank);
                    let len = self.b.binop(BinOp::Mul, esz, n);
                    let mut temps = alloc::vec![(tdesc, tbuf, rank, base)];
                    temps.extend(owned_buf.map(|ob| (desc_ptr, ob, rank, base)));
                    return Some(FormatText {
                        ptr: tbuf,
                        len,
                        temps,
                    });
                }
                _ => match self.eval_expr(e) {
                    RVal::Char { ptr, len } => {
                        let temps = Vec::new();
                        return Some(FormatText { ptr, len, temps });
                    }
                    _ => return None,
                },
            },
            _ => return None,
        };
        let off = self.m.intern_bytes(text.as_bytes(), false);
        let (ptr, len) = (self.b.imm_data(off), self.b.imm(text.len() as i64));
        let temps = Vec::new();
        Some(FormatText { ptr, len, temps })
    }

    /// Call engine entry `name` with `args`, `double` where `fp` has the bit.
    fn fmt_call(&mut self, name: &'static str, args: Vec<ValueId>, fp: FpMask) -> ValueId {
        let pc = self.m.ensure_runtime_c_fn(name);
        let n = args.len();
        self.b.call(pc, args, n, false, fp, CallConv::Target)
    }

    /// A formatted transfer (F2018 13): the format engine edits each value and hands
    /// back each record it completes for `sink`; the last one ends with a newline when
    /// `newline` is set and the format does not suppress it.
    fn emit_formatted_write(
        &mut self,
        sink: &WriteSink,
        fmt: FormatText,
        items: &[HirIoItem],
        newline: bool,
        iostat: Option<&HirExpr>,
    ) {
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
        let begin = alloc::vec![st, fmt.ptr, fmt.len, reclen, nrecs];
        let rc = self.fmt_call("__badc_f90_fmt_begin", begin, FpMask::EMPTY);
        for (desc, buf, rank, base) in fmt.temps {
            self.emit_free_array_temp_raw(desc, buf, rank, base);
        }
        let items_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_zero(rc, items_bb, done_bb);
        self.b.switch_to(items_bb);
        for it in items {
            self.emit_formatted_item(sink, st, it);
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
        let handled = self.b.imm(i64::from(iostat.is_some()));
        let finish = alloc::vec![st, handled];
        let status = self.fmt_call("__badc_f90_fmt_finish", finish, FpMask::EMPTY);
        if let Some(ios) = iostat {
            self.store_iostat_on_error(ios, status);
        }
    }

    /// Write the record the engine state `st` holds to `sink`.
    fn emit_fmt_record(&mut self, sink: &WriteSink, st: ValueId) {
        let rec = self.b.load(st, LoadKind::I64);
        let len_p = self.b.binop_imm(BinOp::Add, st, 8);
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

    fn emit_formatted_item(&mut self, sink: &WriteSink, st: ValueId, item: &HirIoItem) {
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
                        this.emit_formatted_item(sink, st, sub);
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
                    this.emit_formatted_rval(sink, st, &rv, bt, 0);
                });
                if let Some(ob) = owned_buf {
                    self.emit_free_array_temp(desc_ptr, ob, &e.ty);
                }
            }
            HirIoItem::Expr(e) => {
                let rv = self.eval_expr(e);
                self.emit_formatted_rval(sink, st, &rv, e.ty.base, 0);
                self.emit_cleanup_scalar_rval(&rv);
            }
        }
    }

    /// Pass `rv` to the engine: a complex value as its two parts and a derived-type
    /// value as its components (F2018 9.6.3).
    fn emit_formatted_rval(
        &mut self,
        sink: &WriteSink,
        st: ValueId,
        rv: &RVal,
        base: BaseType,
        depth: usize,
    ) {
        let mut fp = FpMask::EMPTY;
        let (name, args) = match (rv, base) {
            (RVal::Aggregate { ptr, .. }, BaseType::Derived(did)) => {
                self.emit_derived_leaf_foreach(did, *ptr, depth, &mut |this, ep, bt, cl| {
                    let frv = this.load_rval_from_ptr(ep, bt, cl);
                    this.emit_formatted_rval(sink, st, &frv, bt, depth + 1);
                });
                return;
            }
            (RVal::Complex { re, im, kind }, _) => {
                let bt = BaseType::Real(*kind);
                self.emit_formatted_rval(sink, st, &RVal::Scalar(*re), bt, depth);
                self.emit_formatted_rval(sink, st, &RVal::Scalar(*im), bt, depth);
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

    fn emit_write_logical(&mut self, sink: &WriteSink, val: ValueId) {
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
                    self.emit_write_logical(sink, *v);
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
