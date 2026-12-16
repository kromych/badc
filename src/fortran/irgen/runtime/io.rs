//! On-demand SSA runtime helpers for Fortran unit I/O, token parsing, and namelist scanning.

use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::ir::{BinOp, BlockId, FpMask, LoadKind, StoreKind, ValueId};
use crate::c5::token::Ty;

use super::super::ModuleIrGen;
use super::{begin_helper, emit_unit_to_slot_idx, finish_helper};

/// Write `len` bytes to unit `u` (`-1` or `6` with NULL slot => stdout via `putchar` loop).
/// Signature: `(unit: i64, ptr: ptr, len: i64)`.
pub(crate) fn ensure_io_write_bytes(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_write_bytes";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let units_g = m.ensure_units_table();
    let putchar_b = m.ensure_libc_fn("putchar", &[Ty::Int as i64], Ty::Int as i64, false);
    let fwrite_b = m.ensure_libc_fn(
        "fwrite",
        &[
            Ty::LongLong as i64,
            Ty::LongLong as i64,
            Ty::LongLong as i64,
            Ty::LongLong as i64,
        ],
        Ty::LongLong as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let (unit, ptr, len) = (args[0], args[1], args[2]);
    let pos_len = b.binop_imm(BinOp::Gt, len, 0);
    let dispatch_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(pos_len, dispatch_bb, done_bb);

    b.switch_to(dispatch_bb);
    let slot_idx = emit_unit_to_slot_idx(&mut b, unit);
    let in_range = b.binop_imm(BinOp::Ge, slot_idx, 0);
    let chk_slot = b.new_block();
    let file_bb = b.new_block();
    let stdout_bb = b.new_block();
    let fp_s = b.alloc_synthetic_local();

    b.branch_nonzero(in_range, chk_slot, stdout_bb);

    b.switch_to(chk_slot);
    let base = m.emit_runtime_global(&mut b, units_g);
    let off = b.binop_imm(BinOp::Shl, slot_idx, 3);
    let slot = b.binop(BinOp::Add, base, off);
    let fp = b.load(slot, LoadKind::I64);
    b.store_local(fp_s, fp, StoreKind::I64);
    b.branch_nonzero(fp, file_bb, stdout_bb);

    b.switch_to(file_bb);
    let fp2 = b.load_local(fp_s, LoadKind::I64);
    let one = b.imm(1);
    b.call_c(
        fwrite_b,
        alloc::vec![ptr, one, len, fp2],
        FpMask::EMPTY,
        false,
    );
    b.jmp(done_bb);

    // Unit 0, ERROR_UNIT, is standard error, as in gfortran (F2018 12.5.4 p5).
    b.switch_to(stdout_bb);
    let is_err = b.binop_imm(BinOp::Eq, unit, 0);
    let err_bb = b.new_block();
    let out_bb = b.new_block();
    b.branch_nonzero(is_err, err_bb, out_bb);
    b.switch_to(err_bb);
    let err = m.emit_std_stream(&mut b, 2);
    let one = b.imm(1);
    b.call_c(
        fwrite_b,
        alloc::vec![ptr, one, len, err],
        FpMask::EMPTY,
        false,
    );
    b.jmp(done_bb);
    b.switch_to(out_bb);
    let i_s = b.alloc_synthetic_local();
    let z = b.imm(0);
    b.store_local(i_s, z, StoreKind::I64);
    let out_head = b.new_block();
    let out_body = b.new_block();
    b.jmp(out_head);

    b.switch_to(out_head);
    let iv = b.load_local(i_s, LoadKind::I64);
    let lt = b.binop(BinOp::Lt, iv, len);
    b.branch_nonzero(lt, out_body, done_bb);

    b.switch_to(out_body);
    let bp = b.binop(BinOp::Add, ptr, iv);
    let ch = b.load(bp, LoadKind::U8);
    b.call_c(putchar_b, alloc::vec![ch], FpMask::EMPTY, false);
    let ni = b.binop_imm(BinOp::Add, iv, 1);
    b.store_local(i_s, ni, StoreKind::I64);
    b.jmp(out_head);

    b.switch_to(done_bb);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Append bytes into a 32-byte record buffer state `[buf@0, cap@8, pos@16, max_len@24]`,
/// space-filling gaps created by forward `Tn` tabs and overwriting on backward `Tn` tabs.
/// Signature: `(st: ptr, src: ptr, len: i64)`.
pub(crate) fn ensure_io_rec_write(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_rec_write";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let realloc_b = m.ensure_libc_fn(
        "realloc",
        &[Ty::LongLong as i64, Ty::LongLong as i64],
        Ty::LongLong as i64,
        false,
    );
    let memset_b = m.ensure_libc_fn(
        "memset",
        &[Ty::LongLong as i64, Ty::Int as i64, Ty::LongLong as i64],
        Ty::LongLong as i64,
        false,
    );
    let memcpy_b = m.ensure_libc_fn(
        "memcpy",
        &[
            Ty::LongLong as i64,
            Ty::LongLong as i64,
            Ty::LongLong as i64,
        ],
        Ty::LongLong as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let (st, src, len) = (args[0], args[1], args[2]);
    let pos_len = b.binop_imm(BinOp::Gt, len, 0);
    let work_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(pos_len, work_bb, done_bb);

    b.switch_to(work_bb);
    let cap_p = b.binop_imm(BinOp::Add, st, 8);
    let pos_p = b.binop_imm(BinOp::Add, st, 16);
    let max_p = b.binop_imm(BinOp::Add, st, 24);
    let pos = b.load(pos_p, LoadKind::I64);
    let need = b.binop(BinOp::Add, pos, len);
    let cap = b.load(cap_p, LoadKind::I64);
    let need_grow = b.binop(BinOp::Gt, need, cap);
    let grow_bb = b.new_block();
    let ready_bb = b.new_block();
    b.branch_nonzero(need_grow, grow_bb, ready_bb);

    b.switch_to(grow_bb);
    let nc_s = b.alloc_synthetic_local();
    let cap2 = b.binop_imm(BinOp::Shl, cap, 1);
    b.store_local(nc_s, cap2, StoreKind::I64);
    let lt256 = b.binop_imm(BinOp::Lt, cap2, 256);
    let set256_bb = b.new_block();
    let chk_need_bb = b.new_block();
    b.branch_nonzero(lt256, set256_bb, chk_need_bb);
    b.switch_to(set256_bb);
    let c256 = b.imm(256);
    b.store_local(nc_s, c256, StoreKind::I64);
    b.jmp(chk_need_bb);

    b.switch_to(chk_need_bb);
    let nc1 = b.load_local(nc_s, LoadKind::I64);
    let lt_need = b.binop(BinOp::Lt, nc1, need);
    let set_need_bb = b.new_block();
    let do_realloc_bb = b.new_block();
    b.branch_nonzero(lt_need, set_need_bb, do_realloc_bb);
    b.switch_to(set_need_bb);
    b.store_local(nc_s, need, StoreKind::I64);
    b.jmp(do_realloc_bb);

    b.switch_to(do_realloc_bb);
    let new_cap = b.load_local(nc_s, LoadKind::I64);
    let old_buf = b.load(st, LoadKind::I64);
    let new_buf = b.call_c(
        realloc_b,
        alloc::vec![old_buf, new_cap],
        FpMask::EMPTY,
        false,
    );
    let ok_bb = b.new_block();
    b.branch_nonzero(new_buf, ok_bb, done_bb);

    b.switch_to(ok_bb);
    b.store(st, new_buf, StoreKind::I64);
    b.store(cap_p, new_cap, StoreKind::I64);
    b.jmp(ready_bb);

    b.switch_to(ready_bb);
    let buf = b.load(st, LoadKind::I64);
    let max_len = b.load(max_p, LoadKind::I64);
    let has_gap = b.binop(BinOp::Gt, pos, max_len);
    let gap_bb = b.new_block();
    let copy_bb = b.new_block();
    b.branch_nonzero(has_gap, gap_bb, copy_bb);

    b.switch_to(gap_bb);
    let gap = b.binop(BinOp::Sub, pos, max_len);
    let gap_dst = b.binop(BinOp::Add, buf, max_len);
    let sp = b.imm(i64::from(b' '));
    b.call_c(
        memset_b,
        alloc::vec![gap_dst, sp, gap],
        FpMask::EMPTY,
        false,
    );
    b.jmp(copy_bb);

    b.switch_to(copy_bb);
    let dst = b.binop(BinOp::Add, buf, pos);
    b.call_c(memcpy_b, alloc::vec![dst, src, len], FpMask::EMPTY, false);
    b.store(pos_p, need, StoreKind::I64);
    let grow_max = b.binop(BinOp::Gt, need, max_len);
    let upd_max_bb = b.new_block();
    b.branch_nonzero(grow_max, upd_max_bb, done_bb);

    b.switch_to(upd_max_bb);
    b.store(max_p, need, StoreKind::I64);
    b.jmp(done_bb);

    b.switch_to(done_bb);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Read one character from unit `u` (`-1` or `5` with NULL slot => `getchar()`, else `fgetc(fp)`).
/// Returns `i64` (`0..=255`, or `-1` on EOF).
pub(crate) fn ensure_io_getc(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_getc";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let units_g = m.ensure_units_table();
    let getchar_b = m.ensure_libc_fn("getchar", &[], Ty::Int as i64, false);
    let fgetc_b = m.ensure_libc_fn("fgetc", &[Ty::LongLong as i64], Ty::Int as i64, false);
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[(LoadKind::I64, false)],
        false,
        Ty::LongLong as i64,
    );
    let unit = args[0];
    let fp_s = b.alloc_synthetic_local();
    let slot_idx = emit_unit_to_slot_idx(&mut b, unit);
    let in_range = b.binop_imm(BinOp::Ge, slot_idx, 0);
    let chk_slot = b.new_block();
    let file_bb = b.new_block();
    let stdin_bb = b.new_block();
    b.branch_nonzero(in_range, chk_slot, stdin_bb);

    b.switch_to(chk_slot);
    let base = m.emit_runtime_global(&mut b, units_g);
    let off = b.binop_imm(BinOp::Shl, slot_idx, 3);
    let slot = b.binop(BinOp::Add, base, off);
    let fp = b.load(slot, LoadKind::I64);
    b.store_local(fp_s, fp, StoreKind::I64);
    b.branch_nonzero(fp, file_bb, stdin_bb);

    b.switch_to(file_bb);
    let fp2 = b.load_local(fp_s, LoadKind::I64);
    let ch = b.call_c(fgetc_b, alloc::vec![fp2], FpMask::EMPTY, false);
    let ch64 = b.extend(ch, LoadKind::I32);
    b.return_(ch64);

    b.switch_to(stdin_bb);
    let ch2 = b.call_c(getchar_b, Vec::new(), FpMask::EMPTY, false);
    let ch2_64 = b.extend(ch2, LoadKind::I32);
    b.return_(ch2_64);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// Inline bytes of a `READ` statement's record buffer `[ptr@0, cap@8, inline@16]` in
/// the statement's frame; `ptr` addresses them until a record outgrows them. The
/// token buffer of list-directed and namelist input follows, with `TOK_INLINE` bytes.
pub(crate) const REC_INLINE: i64 = 4096;
pub(crate) const TOK_INLINE: i64 = 256;

/// Make the record buffer at `rb` hold `need` bytes, moving it to the heap; returns its
/// address. A failed allocation ends the program.
/// Signature: `(rb: ptr, need: i64) -> ptr`.
pub(crate) fn ensure_rec_reserve(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_rec_reserve";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let ll = Ty::LongLong as i64;
    let malloc_b = m.ensure_libc_fn("malloc", &[ll], ll, false);
    let realloc_b = m.ensure_libc_fn("realloc", &[ll, ll], ll, false);
    let memcpy_b = m.ensure_libc_fn("memcpy", &[ll, ll, ll], ll, false);
    let perror_b = m.ensure_libc_fn("perror", &[ll], 0, false);
    let exit_b = m.ensure_libc_fn("exit", &[Ty::Int as i64], 0, false);
    let msg = m.intern_bytes(b"Fortran runtime error: record buffer", true);
    let (ent_pc, mut b, args) = begin_helper(m, NAME, &[(LoadKind::I64, false); 2], false, ll);
    let (rb, need) = (args[0], args[1]);
    let cap_p = b.binop_imm(BinOp::Add, rb, 8);
    let cap = b.load(cap_p, LoadKind::I64);
    let old = b.load(rb, LoadKind::I64);
    let grow_bb = b.new_block();
    let fits_bb = b.new_block();
    let short = b.binop(BinOp::Gt, need, cap);
    b.branch_nonzero(short, grow_bb, fits_bb);
    b.switch_to(fits_bb);
    b.return_(old);

    b.switch_to(grow_bb);
    let new_cap_s = b.alloc_synthetic_local();
    let twice = b.binop_imm(BinOp::Shl, cap, 1);
    b.store_local(new_cap_s, twice, StoreKind::I64);
    let below = b.binop(BinOp::Lt, twice, need);
    let need_bb = b.new_block();
    let alloc_bb = b.new_block();
    b.branch_nonzero(below, need_bb, alloc_bb);
    b.switch_to(need_bb);
    b.store_local(new_cap_s, need, StoreKind::I64);
    b.jmp(alloc_bb);

    b.switch_to(alloc_bb);
    let new_cap = b.load_local(new_cap_s, LoadKind::I64);
    let p_s = b.alloc_synthetic_local();
    let inline = b.binop_imm(BinOp::Add, rb, 16);
    let in_frame = b.binop(BinOp::Eq, old, inline);
    let move_bb = b.new_block();
    let realloc_bb = b.new_block();
    let check_bb = b.new_block();
    b.branch_nonzero(in_frame, move_bb, realloc_bb);
    b.switch_to(move_bb);
    let p = b.call_c(malloc_b, alloc::vec![new_cap], FpMask::EMPTY, false);
    b.store_local(p_s, p, StoreKind::I64);
    let copy_bb = b.new_block();
    b.branch_nonzero(p, copy_bb, check_bb);
    b.switch_to(copy_bb);
    b.call_c(memcpy_b, alloc::vec![p, old, cap], FpMask::EMPTY, false);
    b.jmp(check_bb);
    b.switch_to(realloc_bb);
    let p = b.call_c(realloc_b, alloc::vec![old, new_cap], FpMask::EMPTY, false);
    b.store_local(p_s, p, StoreKind::I64);
    b.jmp(check_bb);

    b.switch_to(check_bb);
    let p = b.load_local(p_s, LoadKind::I64);
    let ok_bb = b.new_block();
    let fail_bb = b.new_block();
    b.branch_nonzero(p, ok_bb, fail_bb);
    b.switch_to(fail_bb);
    let msg_p = b.imm_data(msg);
    b.call_c(perror_b, alloc::vec![msg_p], FpMask::EMPTY, false);
    let one = b.imm(1);
    b.call_c(exit_b, alloc::vec![one], FpMask::EMPTY, false);
    b.jmp(ok_bb);
    b.switch_to(ok_bb);
    b.store(rb, p, StoreKind::I64);
    b.store(cap_p, new_cap, StoreKind::I64);
    b.return_(p);
    finish_helper(m, NAME, ent_pc, b, ll)
}

/// Free the heap storage of the record buffer at `rb` and of the token buffer after it.
/// Signature: `(rb: ptr)`.
pub(crate) fn ensure_rec_release(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_rec_release";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let free_b = m.ensure_libc_fn("free", &[Ty::LongLong as i64], 0, false);
    let (ent_pc, mut b, args) = begin_helper(m, NAME, &[(LoadKind::I64, false)], false, 0);
    for off in [0, 16 + REC_INLINE] {
        let buf = b.binop_imm(BinOp::Add, args[0], off);
        let p = b.load(buf, LoadKind::I64);
        let inline = b.binop_imm(BinOp::Add, buf, 16);
        let on_heap = b.binop(BinOp::Ne, p, inline);
        let free_bb = b.new_block();
        let done_bb = b.new_block();
        b.branch_nonzero(on_heap, free_bb, done_bb);
        b.switch_to(free_bb);
        b.call_c(free_b, alloc::vec![p], FpMask::EMPTY, false);
        b.jmp(done_bb);
        b.switch_to(done_bb);
    }
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Store byte `ch` at offset `n` of the buffer at `rb`, growing it first so that a NUL
/// fits after the byte.
fn emit_buf_push(b: &mut SsaBuilder, reserve_pc: usize, rb: ValueId, n: ValueId, ch: ValueId) {
    let cap_p = b.binop_imm(BinOp::Add, rb, 8);
    let cap = b.load(cap_p, LoadKind::I64);
    let need = b.binop_imm(BinOp::Add, n, 2);
    let full = b.binop(BinOp::Gt, need, cap);
    let grow_bb = b.new_block();
    let put_bb = b.new_block();
    b.branch_nonzero(full, grow_bb, put_bb);
    b.switch_to(grow_bb);
    let args = alloc::vec![rb, need];
    b.call(reserve_pc, args, 2, false, FpMask::EMPTY, CallConv::Target);
    b.jmp(put_bb);
    b.switch_to(put_bb);
    let buf = b.load(rb, LoadKind::I64);
    let p = b.binop(BinOp::Add, buf, n);
    b.store(p, ch, StoreKind::I8);
}

/// Read the next record of unit `u` into the record buffer at `rb`, NUL-terminated and
/// without its `\r` and `\n` bytes. Returns its length, or `-1` at the end of the file.
/// Signature: `(unit: i64, rb: ptr) -> i64`.
pub(crate) fn ensure_io_readline(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_readline";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let getc_pc = ensure_io_getc(m);
    let reserve_pc = ensure_rec_reserve(m);
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[(LoadKind::I64, false), (LoadKind::I64, false)],
        false,
        Ty::LongLong as i64,
    );
    let (unit, rb) = (args[0], args[1]);
    let n_s = b.alloc_synthetic_local();
    let eof_s = b.alloc_synthetic_local();
    let z = b.imm(0);
    b.store_local(n_s, z, StoreKind::I64);
    b.store_local(eof_s, z, StoreKind::I64);

    let loop_bb = b.new_block();
    let check_nl = b.new_block();
    let check_cr = b.new_block();
    let store_ch = b.new_block();
    let hit_eof = b.new_block();
    let done_bb = b.new_block();
    b.jmp(loop_bb);

    b.switch_to(loop_bb);
    let ch = b.call(
        getc_pc,
        alloc::vec![unit],
        1,
        false,
        FpMask::EMPTY,
        CallConv::Target,
    );
    let is_eof = b.binop_imm(BinOp::Lt, ch, 0);
    b.branch_nonzero(is_eof, hit_eof, check_nl);

    b.switch_to(hit_eof);
    let one = b.imm(1);
    b.store_local(eof_s, one, StoreKind::I64);
    b.jmp(done_bb);

    b.switch_to(check_nl);
    let is_nl = b.binop_imm(BinOp::Eq, ch, i64::from(b'\n'));
    b.branch_nonzero(is_nl, done_bb, check_cr);

    b.switch_to(check_cr);
    let is_cr = b.binop_imm(BinOp::Eq, ch, i64::from(b'\r'));
    b.branch_nonzero(is_cr, loop_bb, store_ch);

    b.switch_to(store_ch);
    let n = b.load_local(n_s, LoadKind::I64);
    emit_buf_push(&mut b, reserve_pc, rb, n, ch);
    let nn = b.binop_imm(BinOp::Add, n, 1);
    b.store_local(n_s, nn, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(done_bb);
    let fn_n = b.load_local(n_s, LoadKind::I64);
    let buf = b.load(rb, LoadKind::I64);
    let p_end = b.binop(BinOp::Add, buf, fn_n);
    let nul = b.imm(0);
    b.store(p_end, nul, StoreKind::I8);
    let eof = b.load_local(eof_s, LoadKind::I64);
    let zero_n = b.binop_imm(BinOp::Eq, fn_n, 0);
    let ret_eof = b.binop(BinOp::And, eof, zero_n);
    let eof_ret = b.new_block();
    let ok_ret = b.new_block();
    b.branch_nonzero(ret_eof, eof_ret, ok_ret);

    b.switch_to(eof_ret);
    let m1 = b.imm(-1);
    b.return_(m1);
    b.switch_to(ok_ret);
    b.return_(fn_n);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// The cursor of a list or namelist `READ` at `cur` is `[position, left, code]`: the
/// values a repeat `r*c` or `r*` (F2018 13.10.3.1) has left and the token length or null
/// code they repeat. While one is left, and `take` holds, return `code` again; else clear
/// what is left and go on at `go_bb`.
fn emit_repeat_pending(b: &mut SsaBuilder, cur: ValueId, take: ValueId, go_bb: BlockId) {
    let left_p = b.binop_imm(BinOp::Add, cur, 8);
    let left = b.load(left_p, LoadKind::I64);
    let more = b.binop_imm(BinOp::Gt, left, 0);
    let more = b.binop(BinOp::And, more, take);
    let again_bb = b.new_block();
    let clear_bb = b.new_block();
    b.branch_nonzero(more, again_bb, clear_bb);
    b.switch_to(again_bb);
    let left1 = b.binop_imm(BinOp::Sub, left, 1);
    b.store(left_p, left1, StoreKind::I64);
    let code_p = b.binop_imm(BinOp::Add, cur, 16);
    let code = b.load(code_p, LoadKind::I64);
    b.return_(code);
    b.switch_to(clear_bb);
    let z = b.imm(0);
    b.store(left_p, z, StoreKind::I64);
    b.jmp(go_bb);
}

/// At a value at `*pos_s` of `line`, a repeat `r*` with r positive moves `pos_s` past
/// the asterisk and keeps r in `rep_s`, then goes on at `null_bb` when a separator
/// follows, else at `value_bb`; anything else goes on at `not_bb` with nothing moved.
fn emit_repeat_prefix(
    b: &mut SsaBuilder,
    (line, cur): (ValueId, ValueId),
    (pos_s, rep_s): (i64, i64),
    [not_bb, value_bb, null_bb]: [BlockId; 3],
) {
    let d_s = b.alloc_synthetic_local();
    let r_s = b.alloc_synthetic_local();
    let p0 = b.load_local(pos_s, LoadKind::I64);
    b.store_local(d_s, p0, StoreKind::I64);
    let z = b.imm(0);
    b.store_local(r_s, z, StoreKind::I64);
    let loop_bb = b.new_block();
    let digit_bb = b.new_block();
    let end_bb = b.new_block();
    let star_bb = b.new_block();
    b.jmp(loop_bb);
    b.switch_to(loop_bb);
    let d = b.load_local(d_s, LoadKind::I64);
    let dp = b.binop(BinOp::Add, line, d);
    let c = b.load(dp, LoadKind::U8);
    let v = b.binop_imm(BinOp::Sub, c, i64::from(b'0'));
    let ge = b.binop_imm(BinOp::Ge, v, 0);
    let le = b.binop_imm(BinOp::Le, v, 9);
    let digit = b.binop(BinOp::And, ge, le);
    b.branch_nonzero(digit, digit_bb, end_bb);
    b.switch_to(digit_bb);
    let r = b.load_local(r_s, LoadKind::I64);
    let r10 = b.binop_imm(BinOp::Mul, r, 10);
    let r1 = b.binop(BinOp::Add, r10, v);
    b.store_local(r_s, r1, StoreKind::I64);
    let d1 = b.binop_imm(BinOp::Add, d, 1);
    b.store_local(d_s, d1, StoreKind::I64);
    b.jmp(loop_bb);
    b.switch_to(end_bb);
    let star = b.binop_imm(BinOp::Eq, c, i64::from(b'*'));
    let r = b.load_local(r_s, LoadKind::I64);
    let pos = b.binop_imm(BinOp::Gt, r, 0);
    let found = b.binop(BinOp::And, star, pos);
    b.branch_nonzero(found, star_bb, not_bb);
    b.switch_to(star_bb);
    b.store_local(rep_s, r, StoreKind::I64);
    let np = b.binop_imm(BinOp::Add, d, 1);
    b.store_local(pos_s, np, StoreKind::I64);
    let npp = b.binop(BinOp::Add, line, np);
    let nc = b.load(npp, LoadKind::U8);
    let sep = emit_separator(b, cur);
    let mut ends = b.binop(BinOp::Eq, nc, sep);
    for ch in *b"\0 \t/" {
        let is = b.binop_imm(BinOp::Eq, nc, i64::from(ch));
        ends = b.binop(BinOp::Or, ends, is);
    }
    b.branch_nonzero(ends, null_bb, value_bb);
}

/// The value separator of the list or namelist cursor `cur`, loaded where it is compared:
/// a comma, or a semicolon in the decimal mode COMMA.
fn emit_separator(b: &mut SsaBuilder, cur: ValueId) -> ValueId {
    let p = b.binop_imm(BinOp::Add, cur, 24);
    b.load(p, LoadKind::I64)
}

/// Return `code`, the token length or null code of a value with the repeat in `rep_s`,
/// after keeping it at the cursor `cur` for the values the repeat has left.
fn emit_repeat_return(b: &mut SsaBuilder, cur: ValueId, rep_s: i64, code: ValueId) {
    let r = b.load_local(rep_s, LoadKind::I64);
    let some = b.binop_imm(BinOp::Ne, r, 0);
    let left = b.binop(BinOp::Sub, r, some);
    let left_p = b.binop_imm(BinOp::Add, cur, 8);
    b.store(left_p, left, StoreKind::I64);
    let code_p = b.binop_imm(BinOp::Add, cur, 16);
    b.store(code_p, code, StoreKind::I64);
    b.return_(code);
}

/// Extract next list-directed token from NUL-terminated buffer starting at `*cursor_ptr`.
/// Skips spaces, tabs, and one optional value separator, the cursor's at offset 24; handles `'...'`/`"..."` quoted strings
/// and `(re, im)` complex pairs as a single token when `allow_complex != 0`, and repeats
/// (`emit_repeat_pending`). Copies the token NUL-terminated into the token buffer at
/// `tok_rb`, growing it. Returns the token length (>= 0), -1 if exhausted, -2 at a slash,
/// and -3 for a null value.
/// Signature: `(line_buf: ptr, cursor_ptr: ptr, tok_rb: ptr) -> i64`.
pub(crate) fn ensure_next_token(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_next_token";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let reserve_pc = ensure_rec_reserve(m);
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        Ty::LongLong as i64,
    );
    let (line, cur_ptr, tok_rb) = (args[0], args[1], args[2]);
    let scan_bb = b.new_block();
    let take = b.imm(1);
    emit_repeat_pending(&mut b, cur_ptr, take, scan_bb);
    b.switch_to(scan_bb);
    let pos_s = b.alloc_synthetic_local();
    let out_s = b.alloc_synthetic_local();
    let q_s = b.alloc_synthetic_local();
    let rep_s = b.alloc_synthetic_local();
    let null_s = b.alloc_synthetic_local();
    let init_pos = b.load(cur_ptr, LoadKind::I64);
    b.store_local(pos_s, init_pos, StoreKind::I64);
    let z = b.imm(0);
    b.store_local(out_s, z, StoreKind::I64);
    b.store_local(rep_s, z, StoreKind::I64);
    b.store_local(null_s, z, StoreKind::I64);

    // Skip leading spaces and tabs; a separator where a value starts is a null value.
    let skip_bb = b.new_block();
    let skip_inc = b.new_block();
    let start_bb = b.new_block();
    let eof_bb = b.new_block();
    let comma_chk = b.new_block();
    let comma_bb = b.new_block();
    let quote_bb = b.new_block();
    let quote_loop = b.new_block();
    let quote_store = b.new_block();
    let plain_loop = b.new_block();
    let plain_store = b.new_block();
    let done_bb = b.new_block();

    b.jmp(skip_bb);
    b.switch_to(skip_bb);
    let p = b.load_local(pos_s, LoadKind::I64);
    let ptr = b.binop(BinOp::Add, line, p);
    let ch = b.load(ptr, LoadKind::U8);
    let is_sp = b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
    let is_tb = b.binop_imm(BinOp::Eq, ch, i64::from(b'\t'));
    let is_ws = b.binop(BinOp::Or, is_sp, is_tb);
    b.branch_nonzero(is_ws, skip_inc, start_bb);

    b.switch_to(skip_inc);
    let np = b.binop_imm(BinOp::Add, p, 1);
    b.store_local(pos_s, np, StoreKind::I64);
    b.jmp(skip_bb);

    b.switch_to(start_bb);
    let is_nul = b.binop_imm(BinOp::Eq, ch, 0);
    let slash_chk = b.new_block();
    b.branch_nonzero(is_nul, eof_bb, slash_chk);

    b.switch_to(slash_chk);
    let is_slash = b.binop_imm(BinOp::Eq, ch, i64::from(b'/'));
    let slash_bb = b.new_block();
    b.branch_nonzero(is_slash, slash_bb, comma_chk);

    b.switch_to(slash_bb);
    let np_sl = b.binop_imm(BinOp::Add, p, 1);
    b.store(cur_ptr, np_sl, StoreKind::I64);
    let m2 = b.imm(-2);
    b.return_(m2);

    b.switch_to(comma_chk);
    let sep = emit_separator(&mut b, cur_ptr);
    let is_cm = b.binop(BinOp::Eq, ch, sep);
    let rep_chk = b.new_block();
    b.branch_nonzero(is_cm, comma_bb, rep_chk);

    // A repeat scans its constant from the top, or ends at a separator as r nulls.
    b.switch_to(rep_chk);
    let r_seen = b.load_local(rep_s, LoadKind::I64);
    let prefix_bb = b.new_block();
    let nulls_bb = b.new_block();
    b.branch_nonzero(r_seen, quote_bb, prefix_bb);
    b.switch_to(prefix_bb);
    emit_repeat_prefix(
        &mut b,
        (line, cur_ptr),
        (pos_s, rep_s),
        [quote_bb, skip_bb, nulls_bb],
    );
    b.switch_to(nulls_bb);
    let one = b.imm(1);
    b.store_local(null_s, one, StoreKind::I64);
    b.jmp(done_bb);

    b.switch_to(comma_bb);
    let np_cm = b.binop_imm(BinOp::Add, p, 1);
    b.store(cur_ptr, np_cm, StoreKind::I64);
    let m3 = b.imm(-3);
    b.return_(m3);

    b.switch_to(eof_bb);
    b.store(cur_ptr, p, StoreKind::I64);
    let m1 = b.imm(-1);
    b.return_(m1);

    b.switch_to(quote_bb);
    let is_sq = b.binop_imm(BinOp::Eq, ch, i64::from(b'\''));
    let is_dq = b.binop_imm(BinOp::Eq, ch, i64::from(b'"'));
    let is_q = b.binop(BinOp::Or, is_sq, is_dq);
    b.store_local(q_s, ch, StoreKind::I64);
    let enter_q = b.new_block();
    let paren_chk = b.new_block();
    b.branch_nonzero(is_q, enter_q, paren_chk);

    // Handle `(re, im)` complex literal as a single token up through `)`.
    b.switch_to(paren_chk);
    let is_lp = b.binop_imm(BinOp::Eq, ch, i64::from(b'('));
    let paren_loop = b.new_block();
    let paren_store = b.new_block();
    let paren_adv = b.new_block();
    b.branch_nonzero(is_lp, paren_loop, plain_loop);

    b.switch_to(paren_loop);
    let lp = b.load_local(pos_s, LoadKind::I64);
    let lptr = b.binop(BinOp::Add, line, lp);
    let lch = b.load(lptr, LoadKind::U8);
    let lnul = b.binop_imm(BinOp::Eq, lch, 0);
    b.branch_nonzero(lnul, done_bb, paren_store);

    b.switch_to(paren_store);
    let lon = b.load_local(out_s, LoadKind::I64);
    emit_buf_push(&mut b, reserve_pc, tok_rb, lon, lch);
    let nlon = b.binop_imm(BinOp::Add, lon, 1);
    b.store_local(out_s, nlon, StoreKind::I64);
    b.jmp(paren_adv);
    b.switch_to(paren_adv);
    let nlp = b.binop_imm(BinOp::Add, lp, 1);
    b.store_local(pos_s, nlp, StoreKind::I64);
    let is_rp = b.binop_imm(BinOp::Eq, lch, i64::from(b')'));
    b.branch_nonzero(is_rp, done_bb, paren_loop);

    b.switch_to(enter_q);
    let p_q = b.load_local(pos_s, LoadKind::I64);
    let np_q = b.binop_imm(BinOp::Add, p_q, 1);
    b.store_local(pos_s, np_q, StoreKind::I64);
    b.jmp(quote_loop);

    b.switch_to(quote_loop);
    let qp = b.load_local(pos_s, LoadKind::I64);
    let qptr = b.binop(BinOp::Add, line, qp);
    let qch = b.load(qptr, LoadKind::U8);
    let qnul = b.binop_imm(BinOp::Eq, qch, 0);
    let qchk = b.new_block();
    b.branch_nonzero(qnul, done_bb, qchk);

    b.switch_to(qchk);
    let qdel = b.load_local(q_s, LoadKind::I64);
    let is_end = b.binop(BinOp::Eq, qch, qdel);
    let q_end = b.new_block();
    b.branch_nonzero(is_end, q_end, quote_store);

    b.switch_to(q_end);
    let np_e = b.binop_imm(BinOp::Add, qp, 1);
    let qnext_ptr = b.binop(BinOp::Add, line, np_e);
    let qnext_ch = b.load(qnext_ptr, LoadKind::U8);
    let is_doubled = b.binop(BinOp::Eq, qnext_ch, qdel);
    let q_esc = b.new_block();
    let q_finish = b.new_block();
    b.branch_nonzero(is_doubled, q_esc, q_finish);
    b.switch_to(q_esc);
    b.store_local(pos_s, np_e, StoreKind::I64);
    b.jmp(quote_store);
    b.switch_to(q_finish);
    b.store_local(pos_s, np_e, StoreKind::I64);
    b.jmp(done_bb);

    b.switch_to(quote_store);
    let qp_s = b.load_local(pos_s, LoadKind::I64);
    let on = b.load_local(out_s, LoadKind::I64);
    emit_buf_push(&mut b, reserve_pc, tok_rb, on, qch);
    let non = b.binop_imm(BinOp::Add, on, 1);
    b.store_local(out_s, non, StoreKind::I64);
    let np2 = b.binop_imm(BinOp::Add, qp_s, 1);
    b.store_local(pos_s, np2, StoreKind::I64);
    b.jmp(quote_loop);

    b.switch_to(plain_loop);
    let pp = b.load_local(pos_s, LoadKind::I64);
    let pptr = b.binop(BinOp::Add, line, pp);
    let pch = b.load(pptr, LoadKind::U8);
    let pn = b.binop_imm(BinOp::Eq, pch, 0);
    let ps = b.binop_imm(BinOp::Eq, pch, i64::from(b' '));
    let pt = b.binop_imm(BinOp::Eq, pch, i64::from(b'\t'));
    let sep = emit_separator(&mut b, cur_ptr);
    let pc = b.binop(BinOp::Eq, pch, sep);
    let psl = b.binop_imm(BinOp::Eq, pch, i64::from(b'/'));
    let s1 = b.binop(BinOp::Or, pn, ps);
    let s2 = b.binop(BinOp::Or, pt, pc);
    let s3 = b.binop(BinOp::Or, s1, s2);
    let stop = b.binop(BinOp::Or, s3, psl);
    b.branch_nonzero(stop, done_bb, plain_store);

    b.switch_to(plain_store);
    let on2 = b.load_local(out_s, LoadKind::I64);
    emit_buf_push(&mut b, reserve_pc, tok_rb, on2, pch);
    let non2 = b.binop_imm(BinOp::Add, on2, 1);
    b.store_local(out_s, non2, StoreKind::I64);
    let npp = b.binop_imm(BinOp::Add, pp, 1);
    b.store_local(pos_s, npp, StoreKind::I64);
    b.jmp(plain_loop);

    b.switch_to(done_bb);
    // Consume trailing spaces/tabs and at most one value separator.
    let trail_ws = b.new_block();
    let trail_inc = b.new_block();
    let trail_cm = b.new_block();
    let trail_eat_cm = b.new_block();
    let ret_bb = b.new_block();
    b.jmp(trail_ws);

    b.switch_to(trail_ws);
    let tp = b.load_local(pos_s, LoadKind::I64);
    let tptr = b.binop(BinOp::Add, line, tp);
    let tch = b.load(tptr, LoadKind::U8);
    let tsp = b.binop_imm(BinOp::Eq, tch, i64::from(b' '));
    let ttb = b.binop_imm(BinOp::Eq, tch, i64::from(b'\t'));
    let tws = b.binop(BinOp::Or, tsp, ttb);
    b.branch_nonzero(tws, trail_inc, trail_cm);

    b.switch_to(trail_inc);
    let ntp = b.binop_imm(BinOp::Add, tp, 1);
    b.store_local(pos_s, ntp, StoreKind::I64);
    b.jmp(trail_ws);

    b.switch_to(trail_cm);
    let sep = emit_separator(&mut b, cur_ptr);
    let tcm = b.binop(BinOp::Eq, tch, sep);
    b.branch_nonzero(tcm, trail_eat_cm, ret_bb);

    b.switch_to(trail_eat_cm);
    let ntp2 = b.binop_imm(BinOp::Add, tp, 1);
    b.store_local(pos_s, ntp2, StoreKind::I64);
    b.jmp(ret_bb);

    b.switch_to(ret_bb);
    let fp = b.load_local(pos_s, LoadKind::I64);
    b.store(cur_ptr, fp, StoreKind::I64);
    let fon = b.load_local(out_s, LoadKind::I64);
    let tok = b.load(tok_rb, LoadKind::I64);
    let fend = b.binop(BinOp::Add, tok, fon);
    let nul = b.imm(0);
    b.store(fend, nul, StoreKind::I8);
    let null = b.load_local(null_s, LoadKind::I64);
    let null3 = b.binop_imm(BinOp::Mul, null, 3);
    let code = b.binop(BinOp::Sub, fon, null3);
    emit_repeat_return(&mut b, cur_ptr, rep_s, code);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// Close every connected unit, as termination of execution does: `fclose` delivers each
/// unit's pending output and a scratch file goes with its stream, and standard output
/// delivers its own, each through `__badc_f90_end_unit` (libc/lib/fortran_cond.c), which
/// takes `error` for an error termination under way. The C library's other streams are
/// left to `exit`. Signature: `(error: i64)`.
pub(crate) fn ensure_io_close_units(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_close_units";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let units_g = m.ensure_units_table();
    let names_g = m.ensure_unit_names_table();
    let modes_g = m.ensure_unit_modes_table();
    let end_pc = m.ensure_runtime_c_fn("__badc_f90_end_unit");
    let free_b = m.ensure_libc_fn("free", &[Ty::LongLong as i64], 0, false);
    let (ent_pc, mut b, args) = begin_helper(m, NAME, &[(LoadKind::I64, false)], false, 0);
    let error = args[0];
    let idx_s = b.alloc_synthetic_local();
    let z = b.imm(0);
    b.store_local(idx_s, z, StoreKind::I64);
    let end = |b: &mut SsaBuilder, fp: ValueId| {
        let args = alloc::vec![fp, error];
        b.call(end_pc, args, 2, false, FpMask::EMPTY, CallConv::Target);
    };
    let head_bb = b.new_block();
    let body_bb = b.new_block();
    let close_bb = b.new_block();
    let free_bb = b.new_block();
    let next_bb = b.new_block();
    let done_bb = b.new_block();
    b.jmp(head_bb);

    b.switch_to(head_bb);
    let idx = b.load_local(idx_s, LoadKind::I64);
    let more = b.binop_imm(BinOp::Lt, idx, super::super::TOTAL_UNIT_SLOTS);
    b.branch_nonzero(more, body_bb, done_bb);

    b.switch_to(body_bb);
    let idx = b.load_local(idx_s, LoadKind::I64);
    let off = b.binop_imm(BinOp::Shl, idx, 3);
    let ubase = m.emit_runtime_global(&mut b, units_g);
    let uslot = b.binop(BinOp::Add, ubase, off);
    let fp = b.load(uslot, LoadKind::I64);
    b.branch_nonzero(fp, close_bb, next_bb);

    b.switch_to(close_bb);
    end(&mut b, fp);
    let z = b.imm(0);
    b.store(uslot, z, StoreKind::I64);
    let mbase = m.emit_runtime_global(&mut b, modes_g);
    let mslot = b.binop(BinOp::Add, mbase, idx);
    b.store(mslot, z, StoreKind::I8);
    let nbase = m.emit_runtime_global(&mut b, names_g);
    let nslot = b.binop(BinOp::Add, nbase, off);
    let name = b.load(nslot, LoadKind::I64);
    b.branch_nonzero(name, free_bb, next_bb);

    b.switch_to(free_bb);
    b.call_c(free_b, alloc::vec![name], FpMask::EMPTY, false);
    let z = b.imm(0);
    b.store(nslot, z, StoreKind::I64);
    b.jmp(next_bb);

    b.switch_to(next_bb);
    let idx = b.load_local(idx_s, LoadKind::I64);
    let nidx = b.binop_imm(BinOp::Add, idx, 1);
    b.store_local(idx_s, nidx, StoreKind::I64);
    b.jmp(head_bb);

    b.switch_to(done_bb);
    let z = b.imm(0);
    end(&mut b, z);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Enforce C11 7.21.5.3p7 positioning between read/write transitions on a file unit.
/// `want_mode`: `0` = reset neutral, `1` = read, `2` = write, `3` = after the endfile record.
/// A WRITE gives its status `st` (libc/lib/fortran_ioerr.c) for the end of the file it
/// makes. Signature: `(unit: i64, want_mode: i64, st: ptr)`.
pub(crate) fn ensure_io_sync_mode(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_io_sync_mode";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let units_g = m.ensure_units_table();
    let modes_g = m.ensure_unit_modes_table();
    let conn_g = m.ensure_unit_conn_table();
    let trunc_g = m.ensure_unit_trunc();
    let fseek_b = m.ensure_libc_fn(
        "fseek",
        &[Ty::LongLong as i64, Ty::LongLong as i64, Ty::Int as i64],
        Ty::Int as i64,
        false,
    );
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let (unit, want_mode, st) = (args[0], args[1], args[2]);
    let fp_s = b.alloc_synthetic_local();
    let slot_idx = emit_unit_to_slot_idx(&mut b, unit);
    let in_range = b.binop_imm(BinOp::Ge, slot_idx, 0);
    let chk_fp = b.new_block();
    let chk_mode = b.new_block();
    let do_seek = b.new_block();
    let store_bb = b.new_block();
    let cut_bb = b.new_block();
    let mark_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(in_range, chk_fp, done_bb);

    b.switch_to(chk_fp);
    let ubase = m.emit_runtime_global(&mut b, units_g);
    let uoff = b.binop_imm(BinOp::Shl, slot_idx, 3);
    let uslot = b.binop(BinOp::Add, ubase, uoff);
    let fp = b.load(uslot, LoadKind::I64);
    b.store_local(fp_s, fp, StoreKind::I64);
    b.branch_nonzero(fp, chk_mode, done_bb);

    b.switch_to(chk_mode);
    let mbase = m.emit_runtime_global(&mut b, modes_g);
    let mslot = b.binop(BinOp::Add, mbase, slot_idx);
    let prev = b.load(mslot, LoadKind::U8);
    let want_nz = b.binop_imm(BinOp::Ne, want_mode, 0);
    let prev_nz = b.binop_imm(BinOp::Ne, prev, 0);
    let diff = b.binop(BinOp::Ne, prev, want_mode);
    let c1 = b.binop(BinOp::And, want_nz, prev_nz);
    let need_seek = b.binop(BinOp::And, c1, diff);
    b.branch_nonzero(need_seek, do_seek, store_bb);

    b.switch_to(do_seek);
    let fp2 = b.load_local(fp_s, LoadKind::I64);
    let z = b.imm(0);
    let seek_cur = b.imm(1);
    b.call_c(fseek_b, alloc::vec![fp2, z, seek_cur], FpMask::EMPTY, false);
    b.jmp(store_bb);

    // The first WRITE after an OPEN, a READ, or a positioning statement ends the file
    // where it writes, through the routine an OPEN sets.
    b.switch_to(store_bb);
    let tbase = m.emit_runtime_global(&mut b, trunc_g);
    let trunc = b.load(tbase, LoadKind::I64);
    let to_write = b.binop_imm(BinOp::Eq, want_mode, 2);
    let from_other = b.binop_imm(BinOp::Ne, prev, 2);
    let first = b.binop(BinOp::And, to_write, from_other);
    let set = b.binop_imm(BinOp::Ne, trunc, 0);
    let cut = b.binop(BinOp::And, first, set);
    b.branch_nonzero(cut, cut_bb, mark_bb);
    b.switch_to(cut_bb);
    let cbase = m.emit_runtime_global(&mut b, conn_g);
    let coff = b.binop_imm(BinOp::Shl, slot_idx, 4);
    let row = b.binop(BinOp::Add, cbase, coff);
    let codes = b.load(row, LoadKind::I64);
    let fp3 = b.load_local(fp_s, LoadKind::I64);
    let args = alloc::vec![fp3, codes, st];
    b.call_indirect(
        trunc,
        args,
        false,
        3,
        false,
        FpMask::EMPTY,
        CallConv::Target,
    );
    b.jmp(mark_bb);

    b.switch_to(mark_bb);
    let mbase2 = m.emit_runtime_global(&mut b, modes_g);
    let mslot2 = b.binop(BinOp::Add, mbase2, slot_idx);
    b.store(mslot2, want_mode, StoreKind::I8);
    b.jmp(done_bb);

    b.switch_to(done_bb);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Call `ftell(fp)` and return an `i64` offset (`msvcrt.dll` exports 32-bit `ftell` and lacks `_ftelli64`).
pub(crate) fn emit_ftell_i64(m: &mut ModuleIrGen<'_>, b: &mut SsaBuilder, fp: ValueId) -> ValueId {
    let ret_ty = if m.target.is_windows() {
        Ty::Int as i64
    } else {
        Ty::LongLong as i64
    };
    let ftell_b = m.ensure_libc_fn("ftell", &[Ty::LongLong as i64], ret_ty, false);
    let raw = b.call_c(ftell_b, alloc::vec![fp], FpMask::EMPTY, false);
    if m.target.is_windows() {
        b.extend(raw, LoadKind::I32)
    } else {
        raw
    }
}

/// Step a seekable stream back by one newline-terminated record (`BACKSPACE`).
/// `ftell` counts buffered input and output alike, and the `fseek` that follows is the
/// positioning C17 7.21.5.3p7 requires between output and input.
/// Signature: `(fp: ptr)`.
pub(crate) fn ensure_io_backspace(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_backspace";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let fseek_b = m.ensure_libc_fn(
        "fseek",
        &[Ty::LongLong as i64, Ty::LongLong as i64, Ty::Int as i64],
        Ty::Int as i64,
        false,
    );
    let fgetc_b = m.ensure_libc_fn("fgetc", &[Ty::LongLong as i64], Ty::Int as i64, false);
    let (ent_pc, mut b, args) = begin_helper(m, NAME, &[(LoadKind::I64, false)], false, 0);
    let fp = args[0];
    let pos = emit_ftell_i64(m, &mut b, fp);
    let has_pos = b.binop_imm(BinOp::Gt, pos, 0);
    let step_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(has_pos, step_bb, done_bb);

    b.switch_to(step_bb);
    let cur_s = b.alloc_synthetic_local();
    let target_s = b.alloc_synthetic_local();
    let z = b.imm(0);
    b.store_local(target_s, z, StoreKind::I64);
    let init_cur = b.binop_imm(BinOp::Sub, pos, 1);
    b.store_local(cur_s, init_cur, StoreKind::I64);
    // If the byte immediately before `pos` is '\n', step back one more byte before scanning.
    b.call_c(fseek_b, alloc::vec![fp, init_cur, z], FpMask::EMPTY, false);
    let last_ch_raw = b.call_c(fgetc_b, alloc::vec![fp], FpMask::EMPTY, false);
    let last_ch = b.extend(last_ch_raw, LoadKind::I32);
    let is_nl = b.binop_imm(BinOp::Eq, last_ch, i64::from(b'\n'));
    let dec_nl = b.new_block();
    let scan_head = b.new_block();
    b.branch_nonzero(is_nl, dec_nl, scan_head);

    b.switch_to(dec_nl);
    let c1 = b.binop_imm(BinOp::Sub, init_cur, 1);
    b.store_local(cur_s, c1, StoreKind::I64);
    b.jmp(scan_head);

    b.switch_to(scan_head);
    let cur = b.load_local(cur_s, LoadKind::I64);
    let ge0 = b.binop_imm(BinOp::Ge, cur, 0);
    let scan_body = b.new_block();
    let seek_bb = b.new_block();
    b.branch_nonzero(ge0, scan_body, seek_bb);

    b.switch_to(scan_body);
    b.call_c(fseek_b, alloc::vec![fp, cur, z], FpMask::EMPTY, false);
    let ch_raw = b.call_c(fgetc_b, alloc::vec![fp], FpMask::EMPTY, false);
    let ch = b.extend(ch_raw, LoadKind::I32);
    let hit_nl = b.binop_imm(BinOp::Eq, ch, i64::from(b'\n'));
    let found_bb = b.new_block();
    let next_bb = b.new_block();
    b.branch_nonzero(hit_nl, found_bb, next_bb);

    b.switch_to(found_bb);
    let tgt = b.binop_imm(BinOp::Add, cur, 1);
    b.store_local(target_s, tgt, StoreKind::I64);
    b.jmp(seek_bb);

    b.switch_to(next_bb);
    let prev = b.binop_imm(BinOp::Sub, cur, 1);
    b.store_local(cur_s, prev, StoreKind::I64);
    b.jmp(scan_head);

    b.switch_to(seek_bb);
    let final_tgt = b.load_local(target_s, LoadKind::I64);
    b.call_c(fseek_b, alloc::vec![fp, final_tgt, z], FpMask::EMPTY, false);
    b.jmp(done_bb);

    b.switch_to(done_bb);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Runtime helper: scan a NAMELIST token or peek ahead for an assignment LHS.
///
/// Signature: `(line_buf: ptr, cur_ptr: ptr, tok_rb: ptr, mode: i64) -> i64`; the token goes
/// NUL-terminated into the token buffer at `tok_rb`, which grows to hold it.
/// - `mode == 2`: peek without advancing `cur_ptr`; returns `1` if next non-space char is `=` or `(`, else `0`.
/// - `mode == 1`: LHS/name mode (lowercases ASCII letters; stops at ws, `,`, `=`, `/`, `!`, `(`, `)`).
/// - `mode == 0`: value mode (handles `'...'`, `"..."`, complex `(...)`, and repeats as
///   `ensure_next_token` does); a value takes the blanks and the one value separator after
///   it, the cursor's at offset 24, and a separator where a value starts is a null value
///   (F2018 13.11.3.4).
/// Returns: `>= 0` token length, `-1` EOL/comment, `-2` `/`, `-3` `=`, `-4` `(`, `-5` `)`,
/// `-6` a null value.
pub(crate) fn ensure_nml_scan(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_nml_scan";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let reserve_pc = ensure_rec_reserve(m);
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        Ty::LongLong as i64,
    );
    let (line, cur_ptr, tok_rb, mode) = (args[0], args[1], args[2], args[3]);
    let pos_s = b.alloc_synthetic_local();
    let out_s = b.alloc_synthetic_local();
    let q_s = b.alloc_synthetic_local();
    let rep_s = b.alloc_synthetic_local();
    let null_s = b.alloc_synthetic_local();
    let init_pos = b.load(cur_ptr, LoadKind::I64);
    b.store_local(pos_s, init_pos, StoreKind::I64);
    let z = b.imm(0);
    b.store_local(out_s, z, StoreKind::I64);
    b.store_local(rep_s, z, StoreKind::I64);
    b.store_local(null_s, z, StoreKind::I64);
    let m0 = b.binop_imm(BinOp::Eq, mode, 0);

    // A name ends what a repeat has left.
    let is_peek = b.binop_imm(BinOp::Eq, mode, 2);
    let peek_loop = b.new_block();
    let peek_inc = b.new_block();
    let peek_chk = b.new_block();
    let pend_bb = b.new_block();
    let skip_bb = b.new_block();
    b.branch_nonzero(is_peek, peek_loop, pend_bb);
    b.switch_to(pend_bb);
    emit_repeat_pending(&mut b, cur_ptr, m0, skip_bb);

    b.switch_to(peek_loop);
    let pp = b.load_local(pos_s, LoadKind::I64);
    let pptr = b.binop(BinOp::Add, line, pp);
    let pch = b.load(pptr, LoadKind::U8);
    let p_sp = b.binop_imm(BinOp::Eq, pch, i64::from(b' '));
    let p_tb = b.binop_imm(BinOp::Eq, pch, i64::from(b'\t'));
    let p_ws = b.binop(BinOp::Or, p_sp, p_tb);
    b.branch_nonzero(p_ws, peek_inc, peek_chk);
    b.switch_to(peek_inc);
    let npp = b.binop_imm(BinOp::Add, pp, 1);
    b.store_local(pos_s, npp, StoreKind::I64);
    b.jmp(peek_loop);
    b.switch_to(peek_chk);
    let p_eq = b.binop_imm(BinOp::Eq, pch, i64::from(b'='));
    let p_lp = b.binop_imm(BinOp::Eq, pch, i64::from(b'('));
    let p_res = b.binop(BinOp::Or, p_eq, p_lp);
    b.return_(p_res);

    // Skip whitespace, and separators before a name.
    let skip_inc = b.new_block();
    let start_bb = b.new_block();
    b.switch_to(skip_bb);
    let p = b.load_local(pos_s, LoadKind::I64);
    let ptr = b.binop(BinOp::Add, line, p);
    let ch = b.load(ptr, LoadKind::U8);
    let c_sp = b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
    let c_tb = b.binop_imm(BinOp::Eq, ch, i64::from(b'\t'));
    let c_cr = b.binop_imm(BinOp::Eq, ch, i64::from(b'\r'));
    let c_nl = b.binop_imm(BinOp::Eq, ch, i64::from(b'\n'));
    let sep = emit_separator(&mut b, cur_ptr);
    let c_cm = b.binop(BinOp::Eq, ch, sep);
    let w1 = b.binop(BinOp::Or, c_sp, c_tb);
    let w2 = b.binop(BinOp::Or, c_cr, c_nl);
    let w3 = b.binop(BinOp::Or, w1, w2);
    // A name and its subscripts are separated by commas in either decimal mode.
    let c_sub = b.binop_imm(BinOp::Eq, ch, i64::from(b','));
    let c_any = b.binop(BinOp::Or, c_cm, c_sub);
    let skip_cm = b.binop_imm(BinOp::Eq, m0, 0);
    let skip_cm = b.binop(BinOp::And, c_any, skip_cm);
    let is_skip = b.binop(BinOp::Or, w3, skip_cm);
    b.branch_nonzero(is_skip, skip_inc, start_bb);
    b.switch_to(skip_inc);
    let np = b.binop_imm(BinOp::Add, p, 1);
    b.store_local(pos_s, np, StoreKind::I64);
    b.jmp(skip_bb);

    // Check EOL / `!` comment / `/` / `=` / `(` / `)`.
    b.switch_to(start_bb);
    let is_nul = b.binop_imm(BinOp::Eq, ch, 0);
    let is_bang = b.binop_imm(BinOp::Eq, ch, i64::from(b'!'));
    let is_eol = b.binop(BinOp::Or, is_nul, is_bang);
    let eol_bb = b.new_block();
    let slash_chk = b.new_block();
    b.branch_nonzero(is_eol, eol_bb, slash_chk);

    b.switch_to(eol_bb);
    b.store(cur_ptr, p, StoreKind::I64);
    let m1 = b.imm(-1);
    b.return_(m1);

    b.switch_to(slash_chk);
    let is_sl = b.binop_imm(BinOp::Eq, ch, i64::from(b'/'));
    let sl_bb = b.new_block();
    let eq_chk = b.new_block();
    b.branch_nonzero(is_sl, sl_bb, eq_chk);

    b.switch_to(sl_bb);
    let p1 = b.binop_imm(BinOp::Add, p, 1);
    b.store(cur_ptr, p1, StoreKind::I64);
    let m2 = b.imm(-2);
    b.return_(m2);

    b.switch_to(eq_chk);
    let is_eq = b.binop_imm(BinOp::Eq, ch, i64::from(b'='));
    let eq_bb = b.new_block();
    let paren_chk = b.new_block();
    b.branch_nonzero(is_eq, eq_bb, paren_chk);

    b.switch_to(eq_bb);
    let p2 = b.binop_imm(BinOp::Add, p, 1);
    b.store(cur_ptr, p2, StoreKind::I64);
    let m3 = b.imm(-3);
    b.return_(m3);

    b.switch_to(paren_chk);
    let is_m1 = b.binop_imm(BinOp::Eq, mode, 1);
    let is_lp = b.binop_imm(BinOp::Eq, ch, i64::from(b'('));
    let is_m1_lp = b.binop(BinOp::And, is_m1, is_lp);
    let lp_bb = b.new_block();
    let rp_chk = b.new_block();
    b.branch_nonzero(is_m1_lp, lp_bb, rp_chk);

    b.switch_to(lp_bb);
    let p3 = b.binop_imm(BinOp::Add, p, 1);
    b.store(cur_ptr, p3, StoreKind::I64);
    let m4 = b.imm(-4);
    b.return_(m4);

    b.switch_to(rp_chk);
    let is_rp = b.binop_imm(BinOp::Eq, ch, i64::from(b')'));
    let is_m1_rp = b.binop(BinOp::And, is_m1, is_rp);
    let rp_bb = b.new_block();
    let value_chk = b.new_block();
    b.branch_nonzero(is_m1_rp, rp_bb, value_chk);

    b.switch_to(rp_bb);
    let p4 = b.binop_imm(BinOp::Add, p, 1);
    b.store(cur_ptr, p4, StoreKind::I64);
    let m5 = b.imm(-5);
    b.return_(m5);

    let done_bb = b.new_block();
    let null_cm_bb = b.new_block();
    let rep_gate = b.new_block();
    let prefix_bb = b.new_block();
    let nulls_bb = b.new_block();
    let quote_chk = b.new_block();
    b.switch_to(value_chk);
    let m0_cm = b.binop(BinOp::And, m0, c_cm);
    b.branch_nonzero(m0_cm, null_cm_bb, rep_gate);
    b.switch_to(null_cm_bb);
    let p5 = b.binop_imm(BinOp::Add, p, 1);
    b.store(cur_ptr, p5, StoreKind::I64);
    let m6 = b.imm(-6);
    b.return_(m6);
    b.switch_to(rep_gate);
    let r_seen = b.load_local(rep_s, LoadKind::I64);
    let no_rep = b.binop_imm(BinOp::Eq, r_seen, 0);
    let try_rep = b.binop(BinOp::And, m0, no_rep);
    b.branch_nonzero(try_rep, prefix_bb, quote_chk);
    b.switch_to(prefix_bb);
    emit_repeat_prefix(
        &mut b,
        (line, cur_ptr),
        (pos_s, rep_s),
        [quote_chk, skip_bb, nulls_bb],
    );
    b.switch_to(nulls_bb);
    let one = b.imm(1);
    b.store_local(null_s, one, StoreKind::I64);
    b.jmp(done_bb);

    // Quoted string in mode 0.
    b.switch_to(quote_chk);
    let is_sq = b.binop_imm(BinOp::Eq, ch, i64::from(b'\''));
    let is_dq = b.binop_imm(BinOp::Eq, ch, i64::from(b'"'));
    let is_q = b.binop(BinOp::Or, is_sq, is_dq);
    let is_m0_q = b.binop(BinOp::And, m0, is_q);
    let quote_start = b.new_block();
    let cmplx_chk = b.new_block();
    b.branch_nonzero(is_m0_q, quote_start, cmplx_chk);

    let q_loop = b.new_block();
    let q_chk_end = b.new_block();
    let q_hit = b.new_block();
    let q_store = b.new_block();

    b.switch_to(quote_start);
    b.store_local(q_s, ch, StoreKind::I64);
    let qp0 = b.binop_imm(BinOp::Add, p, 1);
    b.store_local(pos_s, qp0, StoreKind::I64);
    b.jmp(q_loop);

    b.switch_to(q_loop);
    let qp = b.load_local(pos_s, LoadKind::I64);
    let qptr = b.binop(BinOp::Add, line, qp);
    let qch = b.load(qptr, LoadKind::U8);
    let qnul = b.binop_imm(BinOp::Eq, qch, 0);
    b.branch_nonzero(qnul, done_bb, q_chk_end);

    b.switch_to(q_chk_end);
    let qv = b.load_local(q_s, LoadKind::I64);
    let qmatch = b.binop(BinOp::Eq, qch, qv);
    b.branch_nonzero(qmatch, q_hit, q_store);

    b.switch_to(q_hit);
    let qp1 = b.binop_imm(BinOp::Add, qp, 1);
    b.store_local(pos_s, qp1, StoreKind::I64);
    let qnext_ptr = b.binop(BinOp::Add, line, qp1);
    let qnext = b.load(qnext_ptr, LoadKind::U8);
    let is_dbl = b.binop(BinOp::Eq, qnext, qv);
    b.branch_nonzero(is_dbl, q_store, done_bb);

    b.switch_to(q_store);
    let qcur_p = b.load_local(pos_s, LoadKind::I64);
    let qcur_ptr = b.binop(BinOp::Add, line, qcur_p);
    let qbyte = b.load(qcur_ptr, LoadKind::U8);
    let qcur_p1 = b.binop_imm(BinOp::Add, qcur_p, 1);
    b.store_local(pos_s, qcur_p1, StoreKind::I64);
    let qo = b.load_local(out_s, LoadKind::I64);
    emit_buf_push(&mut b, reserve_pc, tok_rb, qo, qbyte);
    let qo1 = b.binop_imm(BinOp::Add, qo, 1);
    b.store_local(out_s, qo1, StoreKind::I64);
    b.jmp(q_loop);

    // Complex literal `(re, im)` in mode 0.
    b.switch_to(cmplx_chk);
    let is_m0_lp = b.binop(BinOp::And, m0, is_lp);
    let cmplx_loop = b.new_block();
    let plain_loop = b.new_block();
    b.branch_nonzero(is_m0_lp, cmplx_loop, plain_loop);

    b.switch_to(cmplx_loop);
    let cp = b.load_local(pos_s, LoadKind::I64);
    let cptr = b.binop(BinOp::Add, line, cp);
    let cch = b.load(cptr, LoadKind::U8);
    let cnul = b.binop_imm(BinOp::Eq, cch, 0);
    let cmplx_body = b.new_block();
    b.branch_nonzero(cnul, done_bb, cmplx_body);
    b.switch_to(cmplx_body);
    let cp1 = b.binop_imm(BinOp::Add, cp, 1);
    b.store_local(pos_s, cp1, StoreKind::I64);
    let co = b.load_local(out_s, LoadKind::I64);
    emit_buf_push(&mut b, reserve_pc, tok_rb, co, cch);
    let co1 = b.binop_imm(BinOp::Add, co, 1);
    b.store_local(out_s, co1, StoreKind::I64);
    let cis_rp = b.binop_imm(BinOp::Eq, cch, i64::from(b')'));
    b.branch_nonzero(cis_rp, done_bb, cmplx_loop);

    // Plain unquoted token.
    let plain_store = b.new_block();
    b.switch_to(plain_loop);
    let tp = b.load_local(pos_s, LoadKind::I64);
    let tptr = b.binop(BinOp::Add, line, tp);
    let tch = b.load(tptr, LoadKind::U8);
    let t_nul = b.binop_imm(BinOp::Eq, tch, 0);
    let t_sp = b.binop_imm(BinOp::Eq, tch, i64::from(b' '));
    let t_tb = b.binop_imm(BinOp::Eq, tch, i64::from(b'\t'));
    let t_cr = b.binop_imm(BinOp::Eq, tch, i64::from(b'\r'));
    let t_nl = b.binop_imm(BinOp::Eq, tch, i64::from(b'\n'));
    let sep = emit_separator(&mut b, cur_ptr);
    let t_sep = b.binop(BinOp::Eq, tch, sep);
    let t_sub = b.binop_imm(BinOp::Eq, tch, i64::from(b','));
    let t_sub = b.binop(BinOp::And, t_sub, is_m1);
    let t_cm = b.binop(BinOp::Or, t_sep, t_sub);
    let t_eq = b.binop_imm(BinOp::Eq, tch, i64::from(b'='));
    let t_sl = b.binop_imm(BinOp::Eq, tch, i64::from(b'/'));
    let t_bg = b.binop_imm(BinOp::Eq, tch, i64::from(b'!'));
    let t_lp = b.binop_imm(BinOp::Eq, tch, i64::from(b'('));
    let t_rp = b.binop_imm(BinOp::Eq, tch, i64::from(b')'));
    let t_pr = b.binop(BinOp::Or, t_lp, t_rp);
    let t_m1_pr = b.binop(BinOp::And, is_m1, t_pr);
    let s1 = b.binop(BinOp::Or, t_nul, t_sp);
    let s2 = b.binop(BinOp::Or, t_tb, t_cr);
    let s3 = b.binop(BinOp::Or, t_nl, t_cm);
    let s4 = b.binop(BinOp::Or, t_eq, t_sl);
    let s5 = b.binop(BinOp::Or, t_bg, t_m1_pr);
    let s12 = b.binop(BinOp::Or, s1, s2);
    let s34 = b.binop(BinOp::Or, s3, s4);
    let s1234 = b.binop(BinOp::Or, s12, s34);
    let stop = b.binop(BinOp::Or, s1234, s5);
    b.branch_nonzero(stop, done_bb, plain_store);

    b.switch_to(plain_store);
    let tp1 = b.binop_imm(BinOp::Add, tp, 1);
    b.store_local(pos_s, tp1, StoreKind::I64);
    let ge_a = b.binop_imm(BinOp::Ge, tch, i64::from(b'A'));
    let le_z = b.binop_imm(BinOp::Le, tch, i64::from(b'Z'));
    let is_up = b.binop(BinOp::And, ge_a, le_z);
    let do_lc = b.binop(BinOp::And, is_m1, is_up);
    let delta = b.binop_imm(BinOp::Mul, do_lc, 32);
    let wch = b.binop(BinOp::Add, tch, delta);
    let to = b.load_local(out_s, LoadKind::I64);
    emit_buf_push(&mut b, reserve_pc, tok_rb, to, wch);
    let to1 = b.binop_imm(BinOp::Add, to, 1);
    b.store_local(out_s, to1, StoreKind::I64);
    b.jmp(plain_loop);

    // A value takes the blanks and one value separator after it.
    b.switch_to(done_bb);
    let trail_ws = b.new_block();
    let trail_inc = b.new_block();
    let trail_cm = b.new_block();
    let trail_eat = b.new_block();
    let ret_bb = b.new_block();
    b.branch_nonzero(m0, trail_ws, ret_bb);
    b.switch_to(trail_ws);
    let tp = b.load_local(pos_s, LoadKind::I64);
    let tptr = b.binop(BinOp::Add, line, tp);
    let tch = b.load(tptr, LoadKind::U8);
    let tsp = b.binop_imm(BinOp::Eq, tch, i64::from(b' '));
    let ttb = b.binop_imm(BinOp::Eq, tch, i64::from(b'\t'));
    let tws = b.binop(BinOp::Or, tsp, ttb);
    b.branch_nonzero(tws, trail_inc, trail_cm);
    b.switch_to(trail_inc);
    let ntp = b.binop_imm(BinOp::Add, tp, 1);
    b.store_local(pos_s, ntp, StoreKind::I64);
    b.jmp(trail_ws);
    b.switch_to(trail_cm);
    let sep = emit_separator(&mut b, cur_ptr);
    let tcm = b.binop(BinOp::Eq, tch, sep);
    b.branch_nonzero(tcm, trail_eat, ret_bb);
    b.switch_to(trail_eat);
    let ntp2 = b.binop_imm(BinOp::Add, tp, 1);
    b.store_local(pos_s, ntp2, StoreKind::I64);
    b.jmp(ret_bb);

    b.switch_to(ret_bb);
    let final_p = b.load_local(pos_s, LoadKind::I64);
    b.store(cur_ptr, final_p, StoreKind::I64);
    let final_o = b.load_local(out_s, LoadKind::I64);
    let tok = b.load(tok_rb, LoadKind::I64);
    let nul_dst = b.binop(BinOp::Add, tok, final_o);
    b.store(nul_dst, z, StoreKind::I8);
    let null = b.load_local(null_s, LoadKind::I64);
    let null6 = b.binop_imm(BinOp::Mul, null, 6);
    let code = b.binop(BinOp::Sub, final_o, null6);
    emit_repeat_return(&mut b, cur_ptr, rep_s, code);
    finish_helper(m, NAME, ent_pc, b, 0)
}
