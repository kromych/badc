//! Fortran formatted, list-directed, internal-file, unformatted, and `NAMELIST` `READ` lowering.

use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{BinOp, BlockId, FpMask, LoadKind, StoreKind, ValueId};
use crate::c5::token::Ty;

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::super::expr::RVal;
use super::super::runtime::{
    REC_INLINE, TOK_INLINE, ensure_io_direct_read, ensure_io_direct_seek, ensure_io_readline,
    ensure_next_token, ensure_nml_scan, ensure_rec_release, ensure_rec_reserve, ensure_str_copy,
};
use super::super::stmt::FuncIrGen;
use super::{FMT_STATE_COMMA, FMT_STATE_MSG, FMT_STATE_SIZE, FormatText};

/// The record buffer of a `READ`, its cursor, and the source that refills it.
type Records = (ValueId, ValueId, ReadSource);

/// An unformatted READ: the stream, the status slot, and the record state `[length,
/// bytes read, message]` of `__badc_f90_rec_in` (libc/lib/fortran_rec.c).
#[derive(Clone, Copy)]
struct UnfIn {
    fp: ValueId,
    status_s: i64,
    rec: ValueId,
}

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
        cond: &HirIoCond,
        rec: Option<&HirExpr>,
        modes: &HirIoModes,
        items: &[HirIoItem],
    ) {
        let read_sp = self.save_alloca_stack();
        let z = self.b.imm(0);
        // The IOSTAT= value and the message of the statement.
        let status_s = self.b.alloc_synthetic_local();
        self.b.store_local(status_s, z, StoreKind::I64);
        let msg_s = self.b.alloc_synthetic_local();
        self.b.store_local(msg_s, z, StoreKind::I64);

        // The unit of a sequential READ from a file.
        let mut unit_v = None;
        // The stream and connection row of a READ from a unit, which the statement checks.
        let mut unit_io = None;
        // Unformatted binary read.
        if matches!(fmt, HirIoFmt::Unformatted) {
            if let HirIoUnit::UnitNum(ue) = unit {
                let u = self.eval_scalar_i64(ue);
                // A direct-access READ positions at its record, which has to exist.
                let direct = rec.map(|re| {
                    let r = self.eval_scalar_i64(re);
                    let recl = self.emit_direct_seek(u, r, 1);
                    let missing_bb = self.b.new_block();
                    let seek_bb = self.b.new_block();
                    self.b.branch_zero(recl, missing_bb, seek_bb);
                    self.b.switch_to(missing_bb);
                    let msg = Some("record does not exist");
                    self.emit_read_condition((status_s, msg_s), 1, msg);
                    self.b.jmp(seek_bb);
                    self.b.switch_to(seek_bb);
                    recl
                });
                if direct.is_none() {
                    unit_v = Some(u);
                    self.emit_sync_unit_mode(u, 1, None);
                }
                let (slot_idx, _, fp) = self.load_unit_slot_and_fp(u);
                let row = self.emit_unit_conn_row(slot_idx);
                unit_io = Some((fp, row, u));
                let ok_bb = self.b.new_block();
                let bad_bb = self.b.new_block();
                let after_bb = self.b.new_block();
                self.b.branch_nonzero(fp, ok_bb, bad_bb);
                self.b.switch_to(bad_bb);
                self.emit_read_condition((status_s, msg_s), 1, Some("unit not connected"));
                self.b.jmp(after_bb);
                self.b.switch_to(ok_bb);
                let rec_slot = self.b.alloc_synthetic_struct(24, 8);
                let rec_p = self.b.local_addr(rec_slot);
                if let Some(recl) = direct {
                    let z = self.b.imm(0);
                    self.b.store(rec_p, recl, StoreKind::I64);
                    for off in [8, 16] {
                        let p = self.b.binop_imm(BinOp::Add, rec_p, off);
                        self.b.store(p, z, StoreKind::I64);
                    }
                } else {
                    let args = alloc::vec![fp, row, rec_p];
                    let st = self.fmt_call("__badc_f90_rec_in", args, FpMask::EMPTY);
                    self.b.store_local(status_s, st, StoreKind::I64);
                }
                let src = UnfIn {
                    fp,
                    status_s,
                    rec: rec_p,
                };
                for it in items {
                    self.emit_unformatted_read_item(src, it);
                }
                if direct.is_none() {
                    let st = self.b.load_local(status_s, LoadKind::I64);
                    let args = alloc::vec![fp, row, rec_p, st];
                    let st = self.fmt_call("__badc_f90_rec_out", args, FpMask::EMPTY);
                    self.b.store_local(status_s, st, StoreKind::I64);
                }
                let msg_p = self.b.binop_imm(BinOp::Add, rec_p, 16);
                let msg = self.b.load(msg_p, LoadKind::I64);
                let set_bb = self.b.new_block();
                self.b.branch_nonzero(msg, set_bb, after_bb);
                self.b.switch_to(set_bb);
                self.b.store_local(msg_s, msg, StoreKind::I64);
                self.b.jmp(after_bb);
                self.b.switch_to(after_bb);
            }
            self.restore_alloca_stack(read_sp);
            self.complete_read((status_s, msg_s), unit_io, unit_v, cond);
            return;
        }

        // A formatted transfer hands an end of file to the engine, which reports it.
        let engine = matches!(fmt, HirIoFmt::Label(_) | HirIoFmt::Expr(_));
        let rec_slot = self
            .b
            .alloc_synthetic_struct(32 + REC_INLINE + TOK_INLINE, 8);
        let rec_buf = self.b.local_addr(rec_slot);
        let tok_buf = self.token_buffer(rec_buf);
        for (buf, size) in [(rec_buf, REC_INLINE), (tok_buf, TOK_INLINE)] {
            let inline = self.b.binop_imm(BinOp::Add, buf, 16);
            self.b.store(buf, inline, StoreKind::I64);
            let cap_p = self.b.binop_imm(BinOp::Add, buf, 8);
            let cap = self.b.imm(size);
            self.b.store(cap_p, cap, StoreKind::I64);
        }
        // The cursor `[position, left, code, separator, modes]` of the list and namelist
        // scanners (`emit_list_modes`).
        let cur_slot = self.b.alloc_synthetic_struct(40, 8);
        let cur_ptr = self.b.local_addr(cur_slot);
        let comma = self.b.imm(i64::from(b','));
        for (off, v) in [(0, z), (8, z), (24, comma), (32, z)] {
            let p = self.b.binop_imm(BinOp::Add, cur_ptr, off);
            self.b.store(p, v, StoreKind::I64);
        }
        let eof_hit_s = self.b.alloc_synthetic_local();
        self.b.store_local(eof_hit_s, z, StoreKind::I64);
        let slash_hit_s = self.b.alloc_synthetic_local();
        self.b.store_local(slash_hit_s, z, StoreKind::I64);
        let err_hit_s = self.b.alloc_synthetic_local();
        self.b.store_local(err_hit_s, z, StoreKind::I64);
        let after_read_bb = self.b.new_block();
        let cond_s = (status_s, msg_s);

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
                    self.emit_first_record_eof(engine, (eof_hit_s, cond_s), ok_bb, after_read_bb);
                    self.b.switch_to(ok_bb);
                    let p0 = self.emit_desc_elem_at_linear(desc_ptr, rank, z);
                    self.emit_fill_record(rec_buf, p0, rec_len);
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
                    self.emit_fill_record(rec_buf, ptr, len);
                    ReadSource::InternalScalar
                }
            }
            HirIoUnit::Stdin | HirIoUnit::Stdout | HirIoUnit::UnitNum(_) => {
                let u = match unit {
                    HirIoUnit::UnitNum(ue) => self.eval_scalar_i64(ue),
                    _ => self.b.imm(5),
                };
                // The unit `*` takes the state of its stream only when the READ handles an
                // error, as a WRITE does.
                let numbered = matches!(unit, HirIoUnit::UnitNum(_));
                if numbered || cond.iostat.is_some() || cond.err.is_some() {
                    let (slot_idx, _, fp) = self.load_unit_slot_and_fp(u);
                    let row = self.emit_unit_conn_row(slot_idx);
                    unit_io = Some((fp, row, u));
                }
                if let Some((fp, _, _)) = unit_io.filter(|_| numbered) {
                    let is_stdin = self.b.binop_imm(BinOp::Eq, u, 5);
                    let chk_open_bb = self.b.new_block();
                    let bad_unit_bb = self.b.new_block();
                    let ready_bb = self.b.new_block();
                    self.b.branch_nonzero(is_stdin, ready_bb, chk_open_bb);
                    self.b.switch_to(chk_open_bb);
                    self.b.branch_nonzero(fp, ready_bb, bad_unit_bb);
                    self.b.switch_to(bad_unit_bb);
                    self.emit_read_condition(cond_s, 1, Some("unit not connected"));
                    self.b.jmp(after_read_bb);
                    self.b.switch_to(ready_bb);
                }
                if !engine {
                    let word = self.io_mode_word(modes, false);
                    self.emit_list_modes(cur_ptr, Some(u), word, cond_s, after_read_bb);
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
                    let got = self.emit_refill_record(rec_buf, cur_ptr, src);
                    let ok_bb = self.b.new_block();
                    let missing_bb = self.b.new_block();
                    self.b.branch_nonzero(got, ok_bb, missing_bb);
                    self.b.switch_to(missing_bb);
                    self.emit_read_condition(cond_s, 1, Some("record does not exist"));
                    self.b.jmp(after_read_bb);
                    self.b.switch_to(ok_bb);
                    src
                } else {
                    unit_v = Some(u);
                    self.emit_sync_unit_mode(u, 1, None);
                    let rl_pc = ensure_io_readline(self.m);
                    let got = self.b.call(
                        rl_pc,
                        alloc::vec![u, rec_buf],
                        2,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                    let is_eof = self.b.binop_imm(BinOp::Lt, got, 0);
                    let eof_bb = self.b.new_block();
                    let ok_bb = self.b.new_block();
                    self.b.branch_nonzero(is_eof, eof_bb, ok_bb);
                    self.b.switch_to(eof_bb);
                    self.emit_first_record_eof(engine, (eof_hit_s, cond_s), ok_bb, after_read_bb);
                    self.b.switch_to(ok_bb);
                    ReadSource::Unit(u)
                }
            }
        };

        let internal = matches!(unit, HirIoUnit::InternalString(_));
        if !engine && internal {
            let word = self.io_mode_word(modes, true);
            self.emit_list_modes(cur_ptr, None, word, cond_s, after_read_bb);
        }
        let mut list = true;
        if let HirIoFmt::Namelist { group, entries } = fmt {
            self.emit_namelist_read(
                rec_buf, cur_ptr, read_src, eof_hit_s, err_hit_s, group, entries,
            );
        } else if let Some(ft) = engine.then(|| self.format_spec(fmt)).flatten() {
            list = false;
            let handled = Self::engine_handled(cond);
            let recs = (rec_buf, cur_ptr, read_src);
            let flags = (eof_hit_s, slash_hit_s, err_hit_s);
            let modes = self.io_mode_word(modes, internal);
            let (status, st) = self.emit_engine_read(ft, recs, flags, items, (handled, modes));
            // A direct-access record past the file is an error the engine does not see.
            let missing = self.b.load_local(err_hit_s, LoadKind::I64);
            let clean = self.b.binop_imm(BinOp::Eq, status, 0);
            let add = self.b.binop(BinOp::And, missing, clean);
            let status = self.b.binop(BinOp::Add, status, add);
            self.b.store_local(status_s, status, StoreKind::I64);
            let msg_p = self.b.binop_imm(BinOp::Add, st, FMT_STATE_MSG);
            let msg = self.b.load(msg_p, LoadKind::I64);
            self.b.store_local(msg_s, msg, StoreKind::I64);
            self.b.jmp(after_read_bb);
        } else {
            for it in items {
                self.emit_read_item(
                    rec_buf,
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
        if list {
            // A bad value takes precedence over the end of the file it ran into.
            let hit_err = self.b.load_local(err_hit_s, LoadKind::I64);
            let err_bb = self.b.new_block();
            let chk_eof_bb = self.b.new_block();
            self.b.branch_nonzero(hit_err, err_bb, chk_eof_bb);
            self.b.switch_to(err_bb);
            self.b.store_local(status_s, hit_err, StoreKind::I64);
            let msg = self.cstr("bad value in list input");
            self.b.store_local(msg_s, msg, StoreKind::I64);
            self.b.jmp(after_read_bb);
            self.b.switch_to(chk_eof_bb);
            let hit_eof = self.b.load_local(eof_hit_s, LoadKind::I64);
            let eof_bb = self.b.new_block();
            self.b.branch_nonzero(hit_eof, eof_bb, after_read_bb);
            self.b.switch_to(eof_bb);
            self.emit_read_condition(cond_s, -1, None);
            self.b.jmp(after_read_bb);
        }
        self.b.switch_to(after_read_bb);
        self.emit_read_release((owned_read_buf, rec_buf));
        self.restore_alloca_stack(read_sp);
        self.complete_read(cond_s, unit_io, unit_v, cond);
    }

    /// Complete a READ whose status and message are in `(status_s, msg_s)`: one from a
    /// unit with a file, or from standard input, takes the state of its stream and its
    /// connection (`__badc_f90_io_check`), with `unit_io` the stream, the connection row,
    /// and the unit. A sequential one of `unit_v` that ends the file leaves it after its
    /// endfile record.
    fn complete_read(
        &mut self,
        (status_s, msg_s): (i64, i64),
        unit_io: Option<(ValueId, ValueId, ValueId)>,
        unit_v: Option<ValueId>,
        cond: &HirIoCond,
    ) {
        let mut st = self.b.load_local(status_s, LoadKind::I64);
        let mut msg = self.b.load_local(msg_s, LoadKind::I64);
        if let Some((fp, row, u)) = unit_io {
            let block = self.emit_io_status(fp, row);
            self.store_io_status(block, st, msg);
            let has_file = self.b.binop_imm(BinOp::Ne, fp, 0);
            let stdin = self.b.binop_imm(BinOp::Eq, u, 5);
            let stream = self.b.binop(BinOp::Or, has_file, stdin);
            let check_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(stream, check_bb, done_bb);
            self.b.switch_to(check_bb);
            let (z, input) = (self.b.imm(0), self.b.imm(3));
            self.emit_io_check(block, z, z, input);
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
            st = self.b.load(block, LoadKind::I64);
            let p = self.b.binop_imm(BinOp::Add, block, 8);
            msg = self.b.load(p, LoadKind::I64);
        }
        if let Some(u) = unit_v {
            self.emit_mark_endfile(u, st);
        }
        self.complete_io(st, msg, cond, false);
    }

    /// A sequential READ of `unit` that ends with an end of file (status `st` = -1)
    /// leaves the file after its endfile record (F2018 12.3.4.4 p1).
    fn emit_mark_endfile(&mut self, unit: ValueId, st: ValueId) {
        let eof = self.b.binop_imm(BinOp::Eq, st, -1);
        let mark_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(eof, mark_bb, done_bb);
        self.b.switch_to(mark_bb);
        self.emit_sync_unit_mode(unit, 3, None);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    /// List-directed and namelist input in the DECIMAL= and ROUND= modes of the statement,
    /// `word`, over those of the connection of `unit` (F2018 12.5.2): the cursor at
    /// `cur_ptr` takes the value separator, a semicolon in the decimal mode COMMA
    /// (13.10.2), and the modes, which `parse_token_into_ptr` hands on. A bad mode value
    /// is an error condition, recorded in `cond_s`, and the transfer goes on at `fail_bb`.
    fn emit_list_modes(
        &mut self,
        cur_ptr: ValueId,
        unit: Option<ValueId>,
        word: ValueId,
        (status_s, msg_s): (i64, i64),
        fail_bb: BlockId,
    ) {
        if unit.is_none() && self.b.peek_imm(word) == Some(0) {
            return;
        }
        let slot = self.b.alloc_synthetic_struct(FMT_STATE_SIZE, 8);
        let st = self.b.local_addr(slot);
        let (none, z) = (self.b.imm(-1), self.b.imm(0));
        let args = alloc::vec![st, none, none, z];
        self.fmt_call("__badc_f90_fmt_begin_list", args, FpMask::EMPTY);
        let rc = self.fmt_modes_call(st, unit, word);
        let bad_bb = self.b.new_block();
        let ok_bb = self.b.new_block();
        self.b.branch_nonzero(rc, bad_bb, ok_bb);
        self.b.switch_to(bad_bb);
        self.b.store_local(status_s, rc, StoreKind::I64);
        let msg_p = self.b.binop_imm(BinOp::Add, st, FMT_STATE_MSG);
        let msg = self.b.load(msg_p, LoadKind::I64);
        self.b.store_local(msg_s, msg, StoreKind::I64);
        self.b.jmp(fail_bb);
        self.b.switch_to(ok_bb);
        let comma_p = self.b.binop_imm(BinOp::Add, st, FMT_STATE_COMMA);
        let comma = self.b.load(comma_p, LoadKind::U8);
        let step = self.b.binop_imm(BinOp::Mul, comma, i64::from(b';' - b','));
        let sep = self.b.binop_imm(BinOp::Add, step, i64::from(b','));
        let sep_p = self.b.binop_imm(BinOp::Add, cur_ptr, 24);
        self.b.store(sep_p, sep, StoreKind::I64);
        let modes_p = self.b.binop_imm(BinOp::Add, cur_ptr, 32);
        self.b.store(modes_p, st, StoreKind::I64);
    }

    /// Record condition `status` of a `READ` with the message `msg`, the default for
    /// `status` when `None`, in the statement's slots `(status_s, msg_s)`.
    fn emit_read_condition(
        &mut self,
        (status_s, msg_s): (i64, i64),
        status: i64,
        msg: Option<&str>,
    ) {
        let v = self.b.imm(status);
        self.b.store_local(status_s, v, StoreKind::I64);
        if let Some(m) = msg {
            let m = self.cstr(m);
            self.b.store_local(msg_s, m, StoreKind::I64);
        }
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

    /// Free the storage a `READ` owns: an array temporary for its internal file, and the
    /// heap storage of its record buffer.
    fn emit_read_release(&mut self, (owned_read_buf, rec_buf): (Option<ValueId>, ValueId)) {
        if let Some(ob) = owned_read_buf {
            self.emit_free(ob);
        }
        let pc = ensure_rec_release(self.m);
        self.b.call(
            pc,
            alloc::vec![rec_buf],
            1,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
    }

    /// Copy the `len` bytes at `src` into the record buffer `rec_buf` as its record.
    fn emit_fill_record(&mut self, rec_buf: ValueId, src: ValueId, len: ValueId) {
        let n = self.clamp_min_i64(len, 0);
        let need = self.b.binop_imm(BinOp::Add, n, 1);
        let pc = ensure_rec_reserve(self.m);
        let buf = self.b.call(
            pc,
            alloc::vec![rec_buf, need],
            2,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        self.emit_guarded_memcpy(buf, src, n);
        let end_p = self.b.binop(BinOp::Add, buf, n);
        let nul = self.b.imm(0);
        self.b.store(end_p, nul, StoreKind::I8);
    }

    /// The token buffer that follows the record buffer `rec_buf`.
    fn token_buffer(&mut self, rec_buf: ValueId) -> ValueId {
        self.b.binop_imm(BinOp::Add, rec_buf, 16 + REC_INLINE)
    }

    /// Make the record in `rec_buf` empty.
    fn emit_clear_record(&mut self, rec_buf: ValueId) {
        let buf = self.b.load(rec_buf, LoadKind::I64);
        let nul = self.b.imm(0);
        self.b.store(buf, nul, StoreKind::I8);
    }

    /// The first record of a `READ` lies past the end of the file: a formatted transfer
    /// goes on to `ok_bb` for the engine to report it; any other ends the statement at
    /// `done_bb` with the condition in `cond_s`.
    fn emit_first_record_eof(
        &mut self,
        engine: bool,
        (eof_hit_s, cond_s): (i64, (i64, i64)),
        ok_bb: BlockId,
        done_bb: BlockId,
    ) {
        if engine {
            let one = self.b.imm(1);
            self.b.store_local(eof_hit_s, one, StoreKind::I64);
            self.b.jmp(ok_bb);
        } else {
            self.emit_read_condition(cond_s, -1, None);
            self.b.jmp(done_bb);
        }
    }

    /// A formatted `READ` (F2018 13): the format engine reads each item from the records
    /// of `recs`, the first of them already in the buffer unless the end of the file came
    /// first; returns the IOSTAT= value and the engine state. `handled` holds the
    /// conditions the statement handles, as [`Self::engine_handled`] gives them.
    fn emit_engine_read(
        &mut self,
        fmt: FormatText,
        recs: Records,
        (eof_hit_s, slash_hit_s, err_hit_s): (i64, i64, i64),
        items: &[HirIoItem],
        (handled, modes): (i64, ValueId),
    ) -> (ValueId, ValueId) {
        let (rec_buf, cur_ptr, src) = recs;
        let slot = self.b.alloc_synthetic_struct(FMT_STATE_SIZE, 8);
        let st = self.b.local_addr(slot);
        let begin = alloc::vec![st, fmt.ptr, fmt.len];
        let rc = self.fmt_call("__badc_f90_fmt_begin_read", begin, FpMask::EMPTY);
        let unit = match src {
            ReadSource::Unit(u) | ReadSource::Direct { unit: u, .. } => Some(u),
            _ => None,
        };
        self.emit_fmt_modes(st, unit, modes);
        for (desc, buf, rank, base) in fmt.temps {
            self.emit_free_array_temp_raw(desc, buf, rank, base);
        }
        let items_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_zero(rc, items_bb, done_bb);
        self.b.switch_to(items_bb);
        let end = self.b.load_local(eof_hit_s, LoadKind::I64);
        let buf = self.b.load(rec_buf, LoadKind::I64);
        let first = alloc::vec![st, buf, end];
        self.fmt_call("__badc_f90_fmt_record", first, FpMask::EMPTY);
        for it in items {
            let (e, sl, er) = (eof_hit_s, slash_hit_s, err_hit_s);
            self.emit_read_item(rec_buf, cur_ptr, src, e, sl, er, it, Some(st));
        }
        self.emit_engine_call(st, recs, "__badc_f90_fmt_end", alloc::vec![st]);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        let handled = self.b.imm(handled);
        let finish = alloc::vec![st, handled];
        let status = self.fmt_call("__badc_f90_fmt_finish", finish, FpMask::EMPTY);
        (status, st)
    }

    /// Read one item of type `base` at `dst` through the engine state `st`: a complex
    /// value as its two parts.
    fn emit_engine_get(
        &mut self,
        st: ValueId,
        recs: Records,
        dst: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
    ) {
        let (size, ty) = match base {
            BaseType::Complex(k) => {
                let part = BaseType::Real(k);
                self.emit_engine_get(st, recs, dst, part, None);
                let im = self.b.binop_imm(BinOp::Add, dst, i64::from(k));
                self.emit_engine_get(st, recs, im, part, None);
                return;
            }
            BaseType::Character(cl) => {
                let len = char_len.unwrap_or_else(|| match cl {
                    CharLen::Const(n) => self.b.imm(n as i64),
                    _ => self.b.imm(1),
                });
                (len, 3)
            }
            BaseType::Real(k) => (self.b.imm(if k == 4 { 4 } else { 8 }), 1),
            BaseType::Logical(k) => (self.b.imm(i64::from(k)), 2),
            BaseType::Integer(k) => (self.b.imm(i64::from(k)), 0),
            _ => return,
        };
        let ty = self.b.imm(ty);
        let args = alloc::vec![st, dst, size, ty];
        self.emit_engine_call(st, recs, "__badc_f90_fmt_get", args);
    }

    /// Call engine entry `name` until it returns other than 1, which asks for the next
    /// record of `recs`.
    fn emit_engine_call(
        &mut self,
        st: ValueId,
        recs: Records,
        name: &'static str,
        args: Vec<ValueId>,
    ) {
        let (rec_buf, cur_ptr, src) = recs;
        let call_bb = self.b.new_block();
        self.b.jmp(call_bb);
        self.b.switch_to(call_bb);
        let r = self.fmt_call(name, args, FpMask::EMPTY);
        let more = self.b.binop_imm(BinOp::Eq, r, 1);
        let rec_bb = self.b.new_block();
        let next_bb = self.b.new_block();
        self.b.branch_nonzero(more, rec_bb, next_bb);
        self.b.switch_to(rec_bb);
        let ok = self.emit_refill_record(rec_buf, cur_ptr, src);
        // A direct-access record that does not exist reads as blanks and flags an error.
        let end = match src {
            ReadSource::Direct { .. } => self.b.imm(0),
            _ => self.b.binop_imm(BinOp::Eq, ok, 0),
        };
        let buf = self.b.load(rec_buf, LoadKind::I64);
        let rec = alloc::vec![st, buf, end];
        self.fmt_call("__badc_f90_fmt_record", rec, FpMask::EMPTY);
        self.b.jmp(call_bb);
        self.b.switch_to(next_bb);
    }

    /// Refill `rec_buf` from the next record of `src`, resetting `*cur_ptr = 0`.
    /// Returns `1` on success, `0` with an empty record at the end of the file.
    fn emit_refill_record(
        &mut self,
        rec_buf: ValueId,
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
                let got = self.b.call(
                    rd_pc,
                    alloc::vec![unit, rec, rec_buf],
                    3,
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
                self.emit_clear_record(rec_buf);
                let one = self.b.imm(1);
                self.b.store_local(err_slot, one, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                ok
            }
            ReadSource::Unit(u) => {
                let rl_pc = ensure_io_readline(self.m);
                let got = self.b.call(
                    rl_pc,
                    alloc::vec![u, rec_buf],
                    2,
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
                self.emit_clear_record(rec_buf);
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
                self.emit_fill_record(rec_buf, p, rec_len);
                let z = self.b.imm(0);
                self.b.store(cur_ptr, z, StoreKind::I64);
                let nidx = self.b.binop_imm(BinOp::Add, idx, 1);
                self.b.store_local(rec_idx_slot, nidx, StoreKind::I64);
                self.b.jmp(done_bb);

                self.b.switch_to(eof_bb);
                self.emit_clear_record(rec_buf);
                self.b.jmp(done_bb);

                self.b.switch_to(done_bb);
                has_more
            }
        }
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
        rec_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        slash_hit_s: i64,
        err_hit_s: i64,
        dst: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
        engine: Option<ValueId>,
        depth: usize,
    ) {
        if let BaseType::Derived(did) = base {
            self.emit_derived_leaf_foreach(did, dst, depth, &mut |this, ep, bt, cl| {
                this.emit_read_ptr(
                    rec_buf,
                    cur_ptr,
                    src,
                    eof_hit_s,
                    slash_hit_s,
                    err_hit_s,
                    ep,
                    bt,
                    cl,
                    engine,
                    depth + 1,
                );
            });
            return;
        }
        if let Some(st) = engine {
            self.emit_engine_get(st, (rec_buf, cur_ptr, src), dst, base, char_len);
            return;
        }
        self.read_one_token_into(
            rec_buf,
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

    #[allow(clippy::too_many_arguments)]
    fn emit_read_item(
        &mut self,
        rec_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        slash_hit_s: i64,
        err_hit_s: i64,
        item: &HirIoItem,
        engine: Option<ValueId>,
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
                            rec_buf,
                            cur_ptr,
                            src,
                            eof_hit_s,
                            slash_hit_s,
                            err_hit_s,
                            sub,
                            engine,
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
                                rec_buf,
                                cur_ptr,
                                src,
                                eof_hit_s,
                                slash_hit_s,
                                err_hit_s,
                                elem_ptr,
                                bt,
                                cl,
                                engine,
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
                            rec_buf,
                            cur_ptr,
                            src,
                            eof_hit_s,
                            slash_hit_s,
                            err_hit_s,
                            elem_ptr,
                            bt,
                            cl,
                            engine,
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
                        rec_buf,
                        cur_ptr,
                        src,
                        eof_hit_s,
                        slash_hit_s,
                        err_hit_s,
                        ptr,
                        e.ty.base,
                        Some(len),
                        engine,
                        0,
                    );
                    return;
                }
                let dst = self.eval_lvalue_ptr(e);
                self.emit_read_ptr(
                    rec_buf,
                    cur_ptr,
                    src,
                    eof_hit_s,
                    slash_hit_s,
                    err_hit_s,
                    dst,
                    e.ty.base,
                    None,
                    engine,
                    0,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn read_one_token_into(
        &mut self,
        rec_buf: ValueId,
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

        let tok_buf = self.token_buffer(rec_buf);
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
        let buf = self.b.load(rec_buf, LoadKind::I64);
        let n0 = self.b.call(
            nt_pc,
            alloc::vec![buf, cur_ptr, tok_buf],
            3,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        let tok = self.b.load(tok_buf, LoadKind::I64);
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
        let ok = self.emit_refill_record(rec_buf, cur_ptr, src);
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
        self.parse_token_into_ptr(cur_ptr, tok, n, dst, base, char_len, err_hit_s);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    /// Store at `dst` the list-directed or namelist value in the token `tok` of `tok_len`
    /// characters in the modes of the cursor at `cur_ptr`, recording the IOSTAT value of a
    /// bad value in `err_hit_s`.
    #[allow(clippy::too_many_arguments)]
    fn parse_token_into_ptr(
        &mut self,
        cur_ptr: ValueId,
        tok: ValueId,
        tok_len: ValueId,
        dst: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
        err_hit_s: i64,
    ) {
        let (size, ty) = match base {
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
                return;
            }
            BaseType::Integer(k) => (i64::from(k), 0),
            BaseType::Real(k) => (if k <= 4 { 4 } else { 8 }, 1),
            BaseType::Logical(k) => (i64::from(k), 2),
            BaseType::Complex(k) => (if k <= 4 { 4 } else { 8 }, 4),
            _ => return,
        };
        let (size, ty) = (self.b.imm(size), self.b.imm(ty));
        let modes_p = self.b.binop_imm(BinOp::Add, cur_ptr, 32);
        let modes = self.b.load(modes_p, LoadKind::I64);
        let args = alloc::vec![tok, dst, size, ty, modes];
        let st = self.fmt_call("__badc_f90_fmt_value", args, FpMask::EMPTY);
        let bad_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(st, bad_bb, done_bb);
        self.b.switch_to(bad_bb);
        self.b.store_local(err_hit_s, st, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    /// Read `szv` bytes of the record of `src` to `ptr`. An input list longer than the
    /// record is an error (F2018 12.6.4.5.2 p5), and nothing past the record is read.
    fn emit_unformatted_read_bytes(&mut self, src: UnfIn, ptr: ValueId, szv: ValueId) {
        let UnfIn { fp, status_s, rec } = src;
        let cur_st = self.b.load_local(status_s, LoadKind::I64);
        let ok_st = self.b.binop_imm(BinOp::Eq, cur_st, 0);
        let pos_sz = self.b.binop_imm(BinOp::Gt, szv, 0);
        let should = self.b.binop(BinOp::And, ok_st, pos_sz);
        let chk_bb = self.b.new_block();
        let over_bb = self.b.new_block();
        let do_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(should, chk_bb, done_bb);
        self.b.switch_to(chk_bb);
        let count_p = self.b.binop_imm(BinOp::Add, rec, 8);
        let count = self.b.load(count_p, LoadKind::I64);
        let end = self.b.binop(BinOp::Add, count, szv);
        let len = self.b.load(rec, LoadKind::I64);
        let over = self.b.binop(BinOp::Gt, end, len);
        self.b.branch_nonzero(over, over_bb, do_bb);
        self.b.switch_to(over_bb);
        let st = self.b.imm(5016);
        self.b.store_local(status_s, st, StoreKind::I64);
        let msg = self.cstr("input list longer than the record");
        let msg_p = self.b.binop_imm(BinOp::Add, rec, 16);
        self.b.store(msg_p, msg, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(do_bb);
        self.b.store(count_p, end, StoreKind::I64);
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
        let got = self.b.call_c(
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

    fn emit_unformatted_read_item(&mut self, src: UnfIn, item: &HirIoItem) {
        match item {
            HirIoItem::Expr(e) => {
                if let Some(vm) = self.find_vector_subscript(e) {
                    if let Some(sec) = self.prepare_vector_section(&vm, true) {
                        let esz = sec.esz;
                        self.emit_vector_section_loop(&sec.dims, sec.base_ptr, |this, elem_ptr| {
                            this.emit_unformatted_read_bytes(src, elem_ptr, esz);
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
                            this.emit_unformatted_read_bytes(src, elem_ptr, esz);
                        });
                        if let Some(ob) = owned_buf {
                            self.emit_free(ob);
                        }
                    }
                } else if e.ty.base.is_character() {
                    if let RVal::Char { ptr, len } = self.eval_expr(e) {
                        self.emit_unformatted_read_bytes(src, ptr, len);
                    }
                } else {
                    let ptr = self.eval_lvalue_ptr(e);
                    let szv = self
                        .b
                        .imm(self.m.hir.types.base_size_of(e.ty.base).max(1) as i64);
                    self.emit_unformatted_read_bytes(src, ptr, szv);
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
                        this.emit_unformatted_read_item(src, sub);
                    }
                });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_namelist_read(
        &mut self,
        rec_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        err_hit_s: i64,
        group: &str,
        entries: &[HirNamelistEntry],
    ) {
        let tok_buf = self.token_buffer(rec_buf);
        let name_slot = self.b.alloc_synthetic_struct(256, 8);
        let name_buf = self.b.local_addr(name_slot);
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
            let buf = this.b.load(rec_buf, LoadKind::I64);
            this.b.call(
                nml_pc,
                alloc::vec![buf, cur_ptr, tok_buf, mv],
                4,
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
        let ok = self.emit_refill_record(rec_buf, cur_ptr, src);
        self.b.branch_nonzero(ok, find_bb, eof_exit_bb);

        self.b.switch_to(find_chk_bb);
        let has2 = self.b.binop_imm(BinOp::Ge, fn0, 2);
        let tok = self.b.load(tok_buf, LoadKind::I64);
        let c0 = self.b.load(tok, LoadKind::U8);
        let is_amp = self.b.binop_imm(BinOp::Eq, c0, i64::from(b'&'));
        let is_dol = self.b.binop_imm(BinOp::Eq, c0, i64::from(b'$'));
        let is_pfx = self.b.binop(BinOp::Or, is_amp, is_dol);
        let try_grp = self.b.binop(BinOp::And, has2, is_pfx);
        self.b.branch_nonzero(try_grp, find_cmp_bb, find_bb);

        self.b.switch_to(find_cmp_bb);
        let tok = self.b.load(tok_buf, LoadKind::I64);
        let tok1 = self.b.binop_imm(BinOp::Add, tok, 1);
        let gptr = self.b.imm_data(grp_str);
        let cmp = self
            .b
            .call_c(strcmp_b, alloc::vec![tok1, gptr], FpMask::EMPTY, false);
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
        let ok2 = self.emit_refill_record(rec_buf, cur_ptr, src);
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
        let tok = self.b.load(tok_buf, LoadKind::I64);
        let c1 = self
            .b
            .call_c(strcmp_b, alloc::vec![tok, e1p], FpMask::EMPTY, false);
        self.b.branch_zero(c1, nml_done_bb, assign_end2_bb);

        self.b.switch_to(assign_end2_bb);
        let e2p = self.b.imm_data(end2_cstr);
        let tok = self.b.load(tok_buf, LoadKind::I64);
        let c2 = self
            .b
            .call_c(strcmp_b, alloc::vec![tok, e2p], FpMask::EMPTY, false);
        self.b.branch_zero(c2, nml_done_bb, assign_save_bb);

        self.b.switch_to(assign_save_bb);
        let tok = self.b.load(tok_buf, LoadKind::I64);
        self.b.mcpy(name_buf, tok, 256, 8);
        let name_end = self.b.binop_imm(BinOp::Add, name_buf, 255);
        let nul = self.b.imm(0);
        self.b.store(name_end, nul, StoreKind::I8);
        let z0 = self.b.imm(0);
        self.b.store_local(has_sub_s, z0, StoreKind::I64);
        self.b.store_local(sub_idx_s, z0, StoreKind::I64);
        self.b.jmp(expect_eq_bb);

        self.b.switch_to(expect_eq_bb);
        let kn = scan_next(self, 1);
        let k_eol = self.b.binop_imm(BinOp::Eq, kn, -1);
        self.b.branch_nonzero(k_eol, eq_refill_bb, eq_chk_bb);

        self.b.switch_to(eq_refill_bb);
        let ok3 = self.emit_refill_record(rec_buf, cur_ptr, src);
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
        let ok4 = self.emit_refill_record(rec_buf, cur_ptr, src);
        self.b.branch_nonzero(ok4, sub_read_bb, eof_exit_bb);

        self.b.switch_to(sub_parse_bb);
        let nul_p = self.b.imm(0);
        let ten = self.b.imm(10);
        let tok = self.b.load(tok_buf, LoadKind::I64);
        let idx_v = self.b.call_c(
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
                .call_c(strcmp_b, alloc::vec![name_buf, eptr], FpMask::EMPTY, false);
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
                let vok = self.emit_refill_record(rec_buf, cur_ptr, src);
                self.b.branch_nonzero(vok, vread_bb, eof_exit_bb);

                self.b.switch_to(vchk_bb);
                let vsl = self.b.binop_imm(BinOp::Eq, vn, -2);
                let vnull_bb = self.b.new_block();
                self.b.branch_nonzero(vsl, nml_done_bb, vnull_bb);
                self.b.switch_to(vnull_bb);
                let vnull = self.b.binop_imm(BinOp::Eq, vn, -6);
                self.b.branch_nonzero(vnull, assign_loop_bb, vparse_bb);

                self.b.switch_to(vparse_bb);
                if ent.target.ty.base.is_character() {
                    if let RVal::Char { ptr, len } = self.eval_expr(&ent.target) {
                        let tok = self.b.load(tok_buf, LoadKind::I64);
                        self.parse_token_into_ptr(
                            cur_ptr,
                            tok,
                            vn,
                            ptr,
                            ent.target.ty.base,
                            Some(len),
                            err_hit_s,
                        );
                    }
                } else {
                    let dst = self.eval_lvalue_ptr(&ent.target);
                    let tok = self.b.load(tok_buf, LoadKind::I64);
                    self.parse_token_into_ptr(
                        cur_ptr,
                        tok,
                        vn,
                        dst,
                        ent.target.ty.base,
                        None,
                        err_hit_s,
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
                    let aok = self.emit_refill_record(rec_buf, cur_ptr, src);
                    self.b.branch_nonzero(aok, arr_scan_bb, arr_eof_bb);

                    self.b.switch_to(arr_chk_sl_bb);
                    let asl = self.b.binop_imm(BinOp::Eq, avn, -2);
                    let arr_chk_null_bb = self.b.new_block();
                    let arr_next_bb = self.b.new_block();
                    self.b.branch_nonzero(asl, arr_sl_bb, arr_chk_null_bb);
                    self.b.switch_to(arr_chk_null_bb);
                    let anull = self.b.binop_imm(BinOp::Eq, avn, -6);
                    self.b.branch_nonzero(anull, arr_next_bb, arr_chk_lhs_bb);

                    self.b.switch_to(arr_chk_lhs_bb);
                    let pk = scan_next(self, 2);
                    let tok = self.b.load(tok_buf, LoadKind::I64);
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
                    let tok = self.b.load(tok_buf, LoadKind::I64);
                    self.parse_token_into_ptr(
                        cur_ptr,
                        tok,
                        avn,
                        dst,
                        ent.target.ty.base,
                        ent.target.ty.base.is_character().then_some(elem_sz),
                        err_hit_s,
                    );
                    self.b.jmp(arr_next_bb);
                    self.b.switch_to(arr_next_bb);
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
        let svok = self.emit_refill_record(rec_buf, cur_ptr, src);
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
