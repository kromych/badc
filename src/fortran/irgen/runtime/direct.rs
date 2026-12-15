//! On-demand SSA runtime helpers for direct-access records (Fortran 2018 12.3.3.3):
//! record `n` of a unit connected with `RECL=r` occupies bytes `(n-1)*r .. n*r` of the file.

use crate::c5::codegen::CallConv;
use crate::c5::codegen::ssa::build::CCallee;
use crate::c5::ir::{BinOp, FpMask, LoadKind, StoreKind};
use crate::c5::token::Ty;

use super::super::ModuleIrGen;
use super::io::{emit_ftell_i64, ensure_io_write_bytes, ensure_rec_reserve};
use super::{begin_helper, emit_unit_to_slot_idx, finish_helper};

const I64: (LoadKind, bool) = (LoadKind::I64, false);
/// Bytes of fill written per call when a record is padded to its length.
const FILL_CHUNK: i64 = 64;

fn ensure_fseek(m: &mut ModuleIrGen<'_>) -> CCallee {
    m.ensure_libc_fn(
        "fseek",
        &[Ty::LongLong as i64, Ty::LongLong as i64, Ty::Int as i64],
        Ty::Int as i64,
        false,
    )
}

/// Position unit `u` at record `rec` of its direct-access connection and record the
/// transfer direction `mode` (1 = read, 2 = write). With `need != 0` the record must lie
/// within the file. Returns the record length, or 0 when the unit is not connected for
/// direct access, `rec < 1`, or a required record does not exist.
/// Signature: `(unit: i64, rec: i64, mode: i64, need: i64) -> i64`.
pub(crate) fn ensure_io_direct_seek(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_direct_seek";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let units_g = m.ensure_units_table();
    let modes_g = m.ensure_unit_modes_table();
    let recl_g = m.ensure_unit_recl_table();
    let fseek_b = ensure_fseek(m);
    let (ent_pc, mut b, args) = begin_helper(m, NAME, &[I64; 4], false, Ty::LongLong as i64);
    let (unit, rec, mode, need) = (args[0], args[1], args[2], args[3]);
    let fail_bb = b.new_block();
    let chk_bb = b.new_block();
    let seek_bb = b.new_block();
    let size_bb = b.new_block();
    let pos_bb = b.new_block();
    let slot_idx = emit_unit_to_slot_idx(&mut b, unit);
    let in_range = b.binop_imm(BinOp::Ge, slot_idx, 0);
    b.branch_nonzero(in_range, chk_bb, fail_bb);

    b.switch_to(chk_bb);
    let off8 = b.binop_imm(BinOp::Shl, slot_idx, 3);
    let ubase = m.emit_runtime_global(&mut b, units_g);
    let uslot = b.binop(BinOp::Add, ubase, off8);
    let fp = b.load(uslot, LoadKind::I64);
    let rbase = m.emit_runtime_global(&mut b, recl_g);
    let rslot = b.binop(BinOp::Add, rbase, off8);
    let recl = b.load(rslot, LoadKind::I64);
    let has_fp = b.binop_imm(BinOp::Ne, fp, 0);
    let has_recl = b.binop_imm(BinOp::Gt, recl, 0);
    let rec_ok = b.binop_imm(BinOp::Gt, rec, 0);
    let ok = b.binop(BinOp::And, has_fp, has_recl);
    let ok = b.binop(BinOp::And, ok, rec_ok);
    b.branch_nonzero(ok, seek_bb, fail_bb);

    b.switch_to(seek_bb);
    let rec0 = b.binop_imm(BinOp::Sub, rec, 1);
    let off = b.binop(BinOp::Mul, rec0, recl);
    b.branch_nonzero(need, size_bb, pos_bb);

    b.switch_to(size_bb);
    let z = b.imm(0);
    let seek_end = b.imm(2);
    b.call_c(fseek_b, alloc::vec![fp, z, seek_end], FpMask::EMPTY, false);
    let size = emit_ftell_i64(m, &mut b, fp);
    let end = b.binop(BinOp::Add, off, recl);
    let exists = b.binop(BinOp::Le, end, size);
    b.branch_nonzero(exists, pos_bb, fail_bb);

    b.switch_to(pos_bb);
    let seek_set = b.imm(0);
    b.call_c(
        fseek_b,
        alloc::vec![fp, off, seek_set],
        FpMask::EMPTY,
        false,
    );
    let mbase = m.emit_runtime_global(&mut b, modes_g);
    let mslot = b.binop(BinOp::Add, mbase, slot_idx);
    b.store(mslot, mode, StoreKind::I8);
    b.return_(recl);

    b.switch_to(fail_bb);
    let z = b.imm(0);
    b.return_(z);
    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// Write the record a direct-access `WRITE` built in the record buffer
/// `[buf@0, cap@8, pos@16, max_len@24, rec@32, status@40]` to record `rec`, filled to the
/// record length with byte `fill`, and advance `rec`. With `pending != 0` it writes only
/// a record that holds data. Sets `status` to 1 when the unit is not connected for direct
/// access or the data exceed the record; the bytes that fit are written.
/// Signature: `(unit: i64, st: ptr, fill: i64, pending: i64)`.
pub(crate) fn ensure_io_direct_flush(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_direct_flush";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let seek_pc = ensure_io_direct_seek(m);
    let wb_pc = ensure_io_write_bytes(m);
    let memset_b = m.ensure_libc_fn(
        "memset",
        &[Ty::LongLong as i64, Ty::Int as i64, Ty::LongLong as i64],
        Ty::LongLong as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(m, NAME, &[I64; 4], false, 0);
    let (unit, st, fill, pending) = (args[0], args[1], args[2], args[3]);
    let pos_p = b.binop_imm(BinOp::Add, st, 16);
    let max_p = b.binop_imm(BinOp::Add, st, 24);
    let rec_p = b.binop_imm(BinOp::Add, st, 32);
    let status_p = b.binop_imm(BinOp::Add, st, 40);
    let n_s = b.alloc_synthetic_local();
    let chunk = b.alloc_synthetic_struct(FILL_CHUNK, 8);
    let write_bb = b.new_block();
    let data_bb = b.new_block();
    let pad_head = b.new_block();
    let pad_body = b.new_block();
    let fail_bb = b.new_block();
    let reset_bb = b.new_block();
    let done_bb = b.new_block();
    let max_len = b.load(max_p, LoadKind::I64);
    let has_data = b.binop_imm(BinOp::Gt, max_len, 0);
    let no_pending = b.binop_imm(BinOp::Eq, pending, 0);
    let go = b.binop(BinOp::Or, has_data, no_pending);
    b.branch_nonzero(go, write_bb, done_bb);

    b.switch_to(write_bb);
    let rec = b.load(rec_p, LoadKind::I64);
    let mode = b.imm(2);
    let z = b.imm(0);
    let recl = b.call(
        seek_pc,
        alloc::vec![unit, rec, mode, z],
        4,
        false,
        FpMask::EMPTY,
        CallConv::Target,
    );
    b.branch_nonzero(recl, data_bb, fail_bb);

    // The bytes that fit are written; an overlong record also sets `status`.
    b.switch_to(data_bb);
    let fits = b.binop(BinOp::Le, max_len, recl);
    b.store_local(n_s, recl, StoreKind::I64);
    let short_bb = b.new_block();
    let wr_bb = b.new_block();
    b.branch_nonzero(fits, short_bb, wr_bb);
    b.switch_to(short_bb);
    b.store_local(n_s, max_len, StoreKind::I64);
    b.jmp(wr_bb);
    b.switch_to(wr_bb);
    let n = b.load_local(n_s, LoadKind::I64);
    let buf = b.load(st, LoadKind::I64);
    b.call(
        wb_pc,
        alloc::vec![unit, buf, n],
        3,
        false,
        FpMask::EMPTY,
        CallConv::Target,
    );
    let chunk_p = b.local_addr(chunk);
    let chunk_n = b.imm(FILL_CHUNK);
    b.call_c(
        memset_b,
        alloc::vec![chunk_p, fill, chunk_n],
        FpMask::EMPTY,
        false,
    );
    b.jmp(pad_head);

    b.switch_to(pad_head);
    let cur = b.load_local(n_s, LoadKind::I64);
    let left = b.binop(BinOp::Sub, recl, cur);
    let more = b.binop_imm(BinOp::Gt, left, 0);
    let after_pad = b.new_block();
    b.branch_nonzero(more, pad_body, after_pad);
    b.switch_to(pad_body);
    let k_s = b.alloc_synthetic_local();
    b.store_local(k_s, left, StoreKind::I64);
    let big = b.binop_imm(BinOp::Gt, left, FILL_CHUNK);
    let cap_bb = b.new_block();
    let put_bb = b.new_block();
    b.branch_nonzero(big, cap_bb, put_bb);
    b.switch_to(cap_bb);
    b.store_local(k_s, chunk_n, StoreKind::I64);
    b.jmp(put_bb);
    b.switch_to(put_bb);
    let k = b.load_local(k_s, LoadKind::I64);
    let chunk_p = b.local_addr(chunk);
    b.call(
        wb_pc,
        alloc::vec![unit, chunk_p, k],
        3,
        false,
        FpMask::EMPTY,
        CallConv::Target,
    );
    let next = b.binop(BinOp::Add, cur, k);
    b.store_local(n_s, next, StoreKind::I64);
    b.jmp(pad_head);

    b.switch_to(after_pad);
    b.branch_nonzero(fits, reset_bb, fail_bb);

    b.switch_to(fail_bb);
    let one = b.imm(1);
    b.store(status_p, one, StoreKind::I64);
    b.jmp(reset_bb);

    b.switch_to(reset_bb);
    let z = b.imm(0);
    b.store(pos_p, z, StoreKind::I64);
    b.store(max_p, z, StoreKind::I64);
    let rec = b.load(rec_p, LoadKind::I64);
    let next_rec = b.binop_imm(BinOp::Add, rec, 1);
    b.store(rec_p, next_rec, StoreKind::I64);
    b.jmp(done_bb);

    b.switch_to(done_bb);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Read record `rec` of unit `u`'s direct-access connection into the record buffer at
/// `rb`, NUL-terminated. Returns the record length, or -1 when the unit is not connected
/// for direct access or the record does not exist.
/// Signature: `(unit: i64, rec: i64, rb: ptr) -> i64`.
pub(crate) fn ensure_io_direct_read(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_direct_read";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let seek_pc = ensure_io_direct_seek(m);
    let reserve_pc = ensure_rec_reserve(m);
    let units_g = m.ensure_units_table();
    let fread_b = m.ensure_libc_fn(
        "fread",
        &[Ty::LongLong as i64; 4],
        Ty::LongLong as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(m, NAME, &[I64; 3], false, Ty::LongLong as i64);
    let (unit, rec, rb) = (args[0], args[1], args[2]);
    let read_bb = b.new_block();
    let ok_bb = b.new_block();
    let fail_bb = b.new_block();
    let mode = b.imm(1);
    let need = b.imm(1);
    let recl = b.call(
        seek_pc,
        alloc::vec![unit, rec, mode, need],
        4,
        false,
        FpMask::EMPTY,
        CallConv::Target,
    );
    let has = b.binop_imm(BinOp::Gt, recl, 0);
    b.branch_nonzero(has, read_bb, fail_bb);

    b.switch_to(read_bb);
    let need = b.binop_imm(BinOp::Add, recl, 1);
    let buf = b.call(
        reserve_pc,
        alloc::vec![rb, need],
        2,
        false,
        FpMask::EMPTY,
        CallConv::Target,
    );
    let slot_idx = emit_unit_to_slot_idx(&mut b, unit);
    let off8 = b.binop_imm(BinOp::Shl, slot_idx, 3);
    let ubase = m.emit_runtime_global(&mut b, units_g);
    let uslot = b.binop(BinOp::Add, ubase, off8);
    let fp = b.load(uslot, LoadKind::I64);
    let one = b.imm(1);
    let got = b.call_c(
        fread_b,
        alloc::vec![buf, one, recl, fp],
        FpMask::EMPTY,
        false,
    );
    let whole = b.binop(BinOp::Eq, got, recl);
    b.branch_nonzero(whole, ok_bb, fail_bb);

    b.switch_to(ok_bb);
    let end = b.binop(BinOp::Add, buf, recl);
    let nul = b.imm(0);
    b.store(end, nul, StoreKind::I8);
    b.return_(recl);

    b.switch_to(fail_bb);
    let m1 = b.imm(-1);
    b.return_(m1);
    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}
