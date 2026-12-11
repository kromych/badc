//! On-demand SSA runtime helpers for Fortran character operations.

use crate::c5::codegen::CallConv;
use crate::c5::ir::{BinOp, FpMask, LoadKind, StoreKind};
use crate::c5::token::Ty;

use super::super::ModuleIrGen;
use super::{begin_helper, finish_helper};

/// Fortran character assignment: copy `min(dlen, slen)` bytes via `memmove` and space-pad remainder.
/// Signature: `(dst: ptr, dlen: i64, src: ptr, slen: i64)`.
pub(crate) fn ensure_str_copy(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_str_copy";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let memmove_b = m.ensure_libc_fn(
        "memmove",
        &[
            Ty::LongLong as i64,
            Ty::LongLong as i64,
            Ty::LongLong as i64,
        ],
        Ty::LongLong as i64,
        false,
    );
    let memset_b = m.ensure_libc_fn(
        "memset",
        &[Ty::LongLong as i64, Ty::Int as i64, Ty::LongLong as i64],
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
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let (dst, dlen, src, slen) = (args[0], args[1], args[2], args[3]);
    let copy_s = b.alloc_synthetic_local();
    let slen_s = b.alloc_synthetic_local();
    let z = b.imm(0);

    let dpos = b.binop_imm(BinOp::Gt, dlen, 0);
    let body_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(dpos, body_bb, done_bb);

    b.switch_to(body_bb);
    b.store_local(slen_s, slen, StoreKind::I64);
    let sneg = b.binop_imm(BinOp::Lt, slen, 0);
    let sclamp = b.new_block();
    let cmp_bb = b.new_block();
    b.branch_nonzero(sneg, sclamp, cmp_bb);
    b.switch_to(sclamp);
    b.store_local(slen_s, z, StoreKind::I64);
    b.jmp(cmp_bb);

    b.switch_to(cmp_bb);
    let slen_c = b.load_local(slen_s, LoadKind::I64);
    let le = b.binop(BinOp::Le, slen_c, dlen);
    let use_s = b.new_block();
    let use_d = b.new_block();
    let do_copy = b.new_block();
    b.branch_nonzero(le, use_s, use_d);
    b.switch_to(use_s);
    b.store_local(copy_s, slen_c, StoreKind::I64);
    b.jmp(do_copy);
    b.switch_to(use_d);
    b.store_local(copy_s, dlen, StoreKind::I64);
    b.jmp(do_copy);

    b.switch_to(do_copy);
    let clen = b.load_local(copy_s, LoadKind::I64);
    let gt0 = b.binop_imm(BinOp::Gt, clen, 0);
    let mm_bb = b.new_block();
    let pad_chk = b.new_block();
    b.branch_nonzero(gt0, mm_bb, pad_chk);
    b.switch_to(mm_bb);
    b.call_ext(memmove_b, alloc::vec![dst, src, clen], FpMask::EMPTY, false);
    b.jmp(pad_chk);

    b.switch_to(pad_chk);
    let clen2 = b.load_local(copy_s, LoadKind::I64);
    let rem = b.binop(BinOp::Sub, dlen, clen2);
    let need_pad = b.binop_imm(BinOp::Gt, rem, 0);
    let pad_bb = b.new_block();
    b.branch_nonzero(need_pad, pad_bb, done_bb);
    b.switch_to(pad_bb);
    let p_dst = b.binop(BinOp::Add, dst, clen2);
    let sp_ch = b.imm(i64::from(b' '));
    b.call_ext(
        memset_b,
        alloc::vec![p_dst, sp_ch, rem],
        FpMask::EMPTY,
        false,
    );
    b.jmp(done_bb);

    b.switch_to(done_bb);
    b.return_none();
    finish_helper(m, NAME, ent_pc, b, 0)
}

/// Fortran space-padded lexicographic string compare:
/// `(a: ptr, alen: i64, b: ptr, blen: i64) -> i32` (`<0`, `0`, `>0`).
pub(crate) fn ensure_str_cmp(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_str_cmp";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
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
    let (ap, alen, bp, blen) = (args[0], args[1], args[2], args[3]);
    let max_s = b.alloc_synthetic_local();
    let i_s = b.alloc_synthetic_local();
    let ca_s = b.alloc_synthetic_local();
    let cb_s = b.alloc_synthetic_local();
    let z = b.imm(0);
    b.store_local(i_s, z, StoreKind::I64);
    b.store_local(max_s, blen, StoreKind::I64);

    let set_a = b.new_block();
    let loop_bb = b.new_block();
    let body_bb = b.new_block();
    let load_a = b.new_block();
    let chk_b = b.new_block();
    let load_b = b.new_block();
    let cmp_bb = b.new_block();
    let diff_bb = b.new_block();
    let next_bb = b.new_block();
    let eq_bb = b.new_block();

    let ge = b.binop(BinOp::Gt, alen, blen);
    b.branch_nonzero(ge, set_a, loop_bb);

    b.switch_to(set_a);
    b.store_local(max_s, alen, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(loop_bb);
    let iv = b.load_local(i_s, LoadKind::I64);
    let mv = b.load_local(max_s, LoadKind::I64);
    let lt = b.binop(BinOp::Lt, iv, mv);
    b.branch_nonzero(lt, body_bb, eq_bb);

    b.switch_to(body_bb);
    let sp = b.imm(i64::from(b' '));
    b.store_local(ca_s, sp, StoreKind::I64);
    b.store_local(cb_s, sp, StoreKind::I64);
    let in_a = b.binop(BinOp::Lt, iv, alen);
    b.branch_nonzero(in_a, load_a, chk_b);

    b.switch_to(load_a);
    let pa = b.binop(BinOp::Add, ap, iv);
    let va = b.load(pa, LoadKind::U8);
    b.store_local(ca_s, va, StoreKind::I64);
    b.jmp(chk_b);

    b.switch_to(chk_b);
    let iv2 = b.load_local(i_s, LoadKind::I64);
    let in_b = b.binop(BinOp::Lt, iv2, blen);
    b.branch_nonzero(in_b, load_b, cmp_bb);

    b.switch_to(load_b);
    let pb = b.binop(BinOp::Add, bp, iv2);
    let vb = b.load(pb, LoadKind::U8);
    b.store_local(cb_s, vb, StoreKind::I64);
    b.jmp(cmp_bb);

    b.switch_to(cmp_bb);
    let ca = b.load_local(ca_s, LoadKind::I64);
    let cb = b.load_local(cb_s, LoadKind::I64);
    let ne = b.binop(BinOp::Ne, ca, cb);
    b.branch_nonzero(ne, diff_bb, next_bb);

    b.switch_to(diff_bb);
    let d = b.binop(BinOp::Sub, ca, cb);
    b.return_(d);

    b.switch_to(next_bb);
    let iv3 = b.load_local(i_s, LoadKind::I64);
    let ni = b.binop_imm(BinOp::Add, iv3, 1);
    b.store_local(i_s, ni, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(eq_bb);
    let rz = b.imm(0);
    b.return_(rz);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// `LEN_TRIM(s, len) -> i64`.
pub(crate) fn ensure_len_trim(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_len_trim";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[(LoadKind::I64, false), (LoadKind::I64, false)],
        false,
        Ty::LongLong as i64,
    );
    let (ptr, len) = (args[0], args[1]);
    let n_s = b.alloc_synthetic_local();
    let z = b.imm(0);
    b.store_local(n_s, z, StoreKind::I64);
    let pos0 = b.binop_imm(BinOp::Gt, len, 0);
    let set_bb = b.new_block();
    let loop_bb = b.new_block();
    let chk_bb = b.new_block();
    let dec_bb = b.new_block();
    let done_bb = b.new_block();
    b.branch_nonzero(pos0, set_bb, done_bb);

    b.switch_to(set_bb);
    b.store_local(n_s, len, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(loop_bb);
    let n = b.load_local(n_s, LoadKind::I64);
    let gt0 = b.binop_imm(BinOp::Gt, n, 0);
    b.branch_nonzero(gt0, chk_bb, done_bb);

    b.switch_to(chk_bb);
    let idx = b.binop_imm(BinOp::Sub, n, 1);
    let p = b.binop(BinOp::Add, ptr, idx);
    let ch = b.load(p, LoadKind::U8);
    let is_sp = b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
    b.branch_nonzero(is_sp, dec_bb, done_bb);

    b.switch_to(dec_bb);
    b.store_local(n_s, idx, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(done_bb);
    let res = b.load_local(n_s, LoadKind::I64);
    b.return_(res);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// `INDEX(s, slen, sub, sublen, back) -> i64` (1-based position, 0 if not found).
pub(crate) fn ensure_index(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_index";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let memcmp_b = m.ensure_libc_fn(
        "memcmp",
        &[
            Ty::LongLong as i64,
            Ty::LongLong as i64,
            Ty::LongLong as i64,
        ],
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
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        Ty::LongLong as i64,
    );
    let (sp, slen, subp, sublen, back) = (args[0], args[1], args[2], args[3], args[4]);
    let i_s = b.alloc_synthetic_local();
    let lim = b.binop(BinOp::Sub, slen, sublen);

    // If sublen == 0: return back ? slen + 1 : 1.
    let sub_empty = b.binop_imm(BinOp::Le, sublen, 0);
    let empty_bb = b.new_block();
    let non_empty = b.new_block();
    b.branch_nonzero(sub_empty, empty_bb, non_empty);

    b.switch_to(empty_bb);
    let eb_bb = b.new_block();
    let ef_bb = b.new_block();
    b.branch_nonzero(back, eb_bb, ef_bb);
    b.switch_to(eb_bb);
    let sp1 = b.binop_imm(BinOp::Add, slen, 1);
    b.return_(sp1);
    b.switch_to(ef_bb);
    let r1 = b.imm(1);
    b.return_(r1);

    b.switch_to(non_empty);
    let too_big = b.binop_imm(BinOp::Lt, lim, 0);
    let not_found = b.new_block();
    let dir_bb = b.new_block();
    b.branch_nonzero(too_big, not_found, dir_bb);

    b.switch_to(dir_bb);
    let fwd_init = b.new_block();
    let bwd_init = b.new_block();
    let fwd_loop = b.new_block();
    let bwd_loop = b.new_block();
    b.branch_nonzero(back, bwd_init, fwd_init);

    // Forward loop: i = 0 ..= lim
    b.switch_to(fwd_init);
    let z = b.imm(0);
    b.store_local(i_s, z, StoreKind::I64);
    b.jmp(fwd_loop);

    b.switch_to(fwd_loop);
    let iv = b.load_local(i_s, LoadKind::I64);
    let ok = b.binop(BinOp::Le, iv, lim);
    let f_body = b.new_block();
    b.branch_nonzero(ok, f_body, not_found);

    b.switch_to(f_body);
    let p = b.binop(BinOp::Add, sp, iv);
    let cmp_raw = b.call_ext(memcmp_b, alloc::vec![p, subp, sublen], FpMask::EMPTY, false);
    let cmp = b.extend(cmp_raw, LoadKind::I32);
    let eq = b.binop_imm(BinOp::Eq, cmp, 0);
    let f_hit = b.new_block();
    let f_next = b.new_block();
    b.branch_nonzero(eq, f_hit, f_next);
    b.switch_to(f_hit);
    let res_f = b.binop_imm(BinOp::Add, iv, 1);
    b.return_(res_f);
    b.switch_to(f_next);
    let ni = b.binop_imm(BinOp::Add, iv, 1);
    b.store_local(i_s, ni, StoreKind::I64);
    b.jmp(fwd_loop);

    // Backward loop: i = lim down to 0
    b.switch_to(bwd_init);
    b.store_local(i_s, lim, StoreKind::I64);
    b.jmp(bwd_loop);

    b.switch_to(bwd_loop);
    let bv = b.load_local(i_s, LoadKind::I64);
    let bok = b.binop_imm(BinOp::Ge, bv, 0);
    let b_body = b.new_block();
    b.branch_nonzero(bok, b_body, not_found);

    b.switch_to(b_body);
    let bp = b.binop(BinOp::Add, sp, bv);
    let bcmp_raw = b.call_ext(
        memcmp_b,
        alloc::vec![bp, subp, sublen],
        FpMask::EMPTY,
        false,
    );
    let bcmp = b.extend(bcmp_raw, LoadKind::I32);
    let beq = b.binop_imm(BinOp::Eq, bcmp, 0);
    let b_hit = b.new_block();
    let b_next = b.new_block();
    b.branch_nonzero(beq, b_hit, b_next);
    b.switch_to(b_hit);
    let res_b = b.binop_imm(BinOp::Add, bv, 1);
    b.return_(res_b);
    b.switch_to(b_next);
    let nbi = b.binop_imm(BinOp::Sub, bv, 1);
    b.store_local(i_s, nbi, StoreKind::I64);
    b.jmp(bwd_loop);

    b.switch_to(not_found);
    let rz = b.imm(0);
    b.return_(rz);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// `SCAN` / `VERIFY` helper: `(s, slen, set, setlen, back, is_verify) -> i64` (1-based index or 0).
pub(crate) fn ensure_scan_verify(m: &mut ModuleIrGen<'_>) -> usize {
    const NAME: &str = "__f90_scan_verify";
    if let Some(&pc) = m.runtime_pcs.get(NAME) {
        return pc;
    }
    let (ent_pc, mut b, args) = begin_helper(
        m,
        NAME,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        Ty::LongLong as i64,
    );
    let (sp, slen, setp, setlen, back, is_verify) =
        (args[0], args[1], args[2], args[3], args[4], args[5]);
    let i_s = b.alloc_synthetic_local();
    let j_s = b.alloc_synthetic_local();
    let found_s = b.alloc_synthetic_local();
    let step_s = b.alloc_synthetic_local();

    let z = b.imm(0);
    b.store_local(i_s, z, StoreKind::I64);
    let one = b.imm(1);
    b.store_local(step_s, one, StoreKind::I64);

    let set_bwd = b.new_block();
    let loop_bb = b.new_block();
    b.branch_nonzero(back, set_bwd, loop_bb);

    b.switch_to(set_bwd);
    let last = b.binop_imm(BinOp::Sub, slen, 1);
    b.store_local(i_s, last, StoreKind::I64);
    let m1 = b.imm(-1);
    b.store_local(step_s, m1, StoreKind::I64);
    b.jmp(loop_bb);

    let body_bb = b.new_block();
    let inner_bb = b.new_block();
    let inner_body = b.new_block();
    let inner_hit = b.new_block();
    let inner_next = b.new_block();
    let check_bb = b.new_block();
    let hit_bb = b.new_block();
    let next_bb = b.new_block();
    let not_found = b.new_block();

    b.switch_to(loop_bb);
    let iv = b.load_local(i_s, LoadKind::I64);
    let ge0 = b.binop_imm(BinOp::Ge, iv, 0);
    let lt_len = b.binop(BinOp::Lt, iv, slen);
    let in_bounds = b.binop(BinOp::And, ge0, lt_len);
    b.branch_nonzero(in_bounds, body_bb, not_found);

    b.switch_to(body_bb);
    let z2 = b.imm(0);
    b.store_local(j_s, z2, StoreKind::I64);
    b.store_local(found_s, z2, StoreKind::I64);
    b.jmp(inner_bb);

    b.switch_to(inner_bb);
    let jv = b.load_local(j_s, LoadKind::I64);
    let j_ok = b.binop(BinOp::Lt, jv, setlen);
    b.branch_nonzero(j_ok, inner_body, check_bb);

    b.switch_to(inner_body);
    let iv_b = b.load_local(i_s, LoadKind::I64);
    let cp = b.binop(BinOp::Add, sp, iv_b);
    let ch = b.load(cp, LoadKind::U8);
    let tp = b.binop(BinOp::Add, setp, jv);
    let tc = b.load(tp, LoadKind::U8);
    let eq = b.binop(BinOp::Eq, ch, tc);
    b.branch_nonzero(eq, inner_hit, inner_next);

    b.switch_to(inner_hit);
    let one2 = b.imm(1);
    b.store_local(found_s, one2, StoreKind::I64);
    b.jmp(check_bb);

    b.switch_to(inner_next);
    let nj = b.binop_imm(BinOp::Add, jv, 1);
    b.store_local(j_s, nj, StoreKind::I64);
    b.jmp(inner_bb);

    b.switch_to(check_bb);
    let f = b.load_local(found_s, LoadKind::I64);
    // SCAN succeeds when found != 0; VERIFY succeeds when found == 0 (i.e. f != is_verify).
    let matched = b.binop(BinOp::Ne, f, is_verify);
    b.branch_nonzero(matched, hit_bb, next_bb);

    b.switch_to(hit_bb);
    let iv_h = b.load_local(i_s, LoadKind::I64);
    let pos1 = b.binop_imm(BinOp::Add, iv_h, 1);
    b.return_(pos1);

    b.switch_to(next_bb);
    let iv_n = b.load_local(i_s, LoadKind::I64);
    let st = b.load_local(step_s, LoadKind::I64);
    let ni = b.binop(BinOp::Add, iv_n, st);
    b.store_local(i_s, ni, StoreKind::I64);
    b.jmp(loop_bb);

    b.switch_to(not_found);
    let rz = b.imm(0);
    b.return_(rz);

    finish_helper(m, NAME, ent_pc, b, Ty::LongLong as i64)
}

/// `ADJUSTL(dst, src, len)` / `ADJUSTR(dst, src, len)`.
pub(crate) fn ensure_adjust(m: &mut ModuleIrGen<'_>, right: bool) -> usize {
    let name = if right {
        "__f90_adjustr"
    } else {
        "__f90_adjustl"
    };
    if let Some(&pc) = m.runtime_pcs.get(name) {
        return pc;
    }
    let str_copy = ensure_str_copy(m);
    let memset_b = m.ensure_libc_fn(
        "memset",
        &[Ty::LongLong as i64, Ty::Int as i64, Ty::LongLong as i64],
        Ty::LongLong as i64,
        false,
    );
    let memmove_b = m.ensure_libc_fn(
        "memmove",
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
        name,
        &[
            (LoadKind::I64, false),
            (LoadKind::I64, false),
            (LoadKind::I64, false),
        ],
        false,
        0,
    );
    let (dst, src, len) = (args[0], args[1], args[2]);
    let idx_s = b.alloc_synthetic_local();

    if !right {
        // Skip leading spaces, then str_copy(dst, len, src + i, len - i).
        let z = b.imm(0);
        b.store_local(idx_s, z, StoreKind::I64);
        let loop_bb = b.new_block();
        let chk_bb = b.new_block();
        let inc_bb = b.new_block();
        let done_bb = b.new_block();
        b.jmp(loop_bb);
        b.switch_to(loop_bb);
        let iv = b.load_local(idx_s, LoadKind::I64);
        let lt = b.binop(BinOp::Lt, iv, len);
        b.branch_nonzero(lt, chk_bb, done_bb);
        b.switch_to(chk_bb);
        let p = b.binop(BinOp::Add, src, iv);
        let ch = b.load(p, LoadKind::U8);
        let sp = b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
        b.branch_nonzero(sp, inc_bb, done_bb);
        b.switch_to(inc_bb);
        let ni = b.binop_imm(BinOp::Add, iv, 1);
        b.store_local(idx_s, ni, StoreKind::I64);
        b.jmp(loop_bb);
        b.switch_to(done_bb);
        let iv2 = b.load_local(idx_s, LoadKind::I64);
        let sp_off = b.binop(BinOp::Add, src, iv2);
        let rem = b.binop(BinOp::Sub, len, iv2);
        b.call(
            str_copy,
            alloc::vec![dst, len, sp_off, rem],
            4,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        b.return_none();
    } else {
        // Guard against zero/negative lengths, empty trimmed prefix, or zero pad.
        let pos_len = b.binop_imm(BinOp::Gt, len, 0);
        let work_bb = b.new_block();
        let ret_bb = b.new_block();
        b.branch_nonzero(pos_len, work_bb, ret_bb);

        b.switch_to(work_bb);
        let lt_pc = ensure_len_trim(m);
        let trimmed = b.call(
            lt_pc,
            alloc::vec![src, len],
            2,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        let pad = b.binop(BinOp::Sub, len, trimmed);
        let has_tr = b.binop_imm(BinOp::Gt, trimmed, 0);
        let mv_bb = b.new_block();
        let chk_pad_bb = b.new_block();
        let pad_bb = b.new_block();
        b.branch_nonzero(has_tr, mv_bb, chk_pad_bb);

        b.switch_to(mv_bb);
        let dst_off = b.binop(BinOp::Add, dst, pad);
        b.call_ext(
            memmove_b,
            alloc::vec![dst_off, src, trimmed],
            FpMask::EMPTY,
            false,
        );
        b.jmp(chk_pad_bb);

        b.switch_to(chk_pad_bb);
        let has_pad = b.binop_imm(BinOp::Gt, pad, 0);
        b.branch_nonzero(has_pad, pad_bb, ret_bb);

        b.switch_to(pad_bb);
        let sp_ch = b.imm(i64::from(b' '));
        b.call_ext(memset_b, alloc::vec![dst, sp_ch, pad], FpMask::EMPTY, false);
        b.jmp(ret_bb);

        b.switch_to(ret_bb);
        b.return_none();
    }
    finish_helper(m, name, ent_pc, b, 0)
}
