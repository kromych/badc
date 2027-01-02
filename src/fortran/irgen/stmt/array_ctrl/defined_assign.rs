//! Gathering and scattering FORALL values for defined assignment.

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::{
    BinOp, ForallSpace, FuncIrGen, LoadKind, RVal, StoreKind, ValueId, VecSubMatch,
    emit_forall_space_action, emit_scatter_loop,
};
use crate::fortran::irgen::expr::is_null_intrinsic_expr;

/// A two-argument defined assignment inside FORALL: the procedure, its operands, and how
/// their dummies are passed.
struct ForallDefAssign<'e> {
    callee: &'e HirCallee,
    lhs: &'e HirExpr,
    rhs: &'e HirExpr,
    l_pad: bool,
    l_pcl: bool,
    r_pbv: bool,
    r_cs: bool,
    r_iv: bool,
    r_pad: bool,
    r_pcl: bool,
    r_opt_non_ap: bool,
    r_fptr: bool,
    rbase: BaseType,
    z: ValueId,
    rhs_is_null: bool,
    rhs_is_ap: bool,
    rhs_opt_pres: Option<ValueId>,
}

/// Per-iteration records of an elemental FORALL defined assignment. A record holds the left
/// side (a descriptor, or the element pointers of a vector-subscripted section) followed by
/// the right side.
struct ElemDefAssignRecs<'e> {
    rank: usize,
    dsz: i64,
    lhs_vec: Option<VecSubMatch<'e>>,
    lhs_rec_sz: i64,
    rec_sz: i64,
    recs: ValueId,
    val_esz: i64,
    vals_buf: Option<ValueId>,
    cnt_s: i64,
    mask_descs: Option<(ValueId, usize)>,
}

/// One record of an elemental FORALL defined assignment as read back for its calls.
struct ElemDefAssignRec {
    slot0: ValueId,
    slot1: ValueId,
    mdesc: Option<ValueId>,
    s_rp: ValueId,
    s_rcl: Option<ValueId>,
}

/// Per-iteration records of a general FORALL defined assignment.
struct GenDefAssignRecs {
    ldsz: i64,
    rdsz: i64,
    lhs_is_slot: bool,
    lhs_rec_sz: i64,
    rec_sz: i64,
    recs: ValueId,
    val_esz: i64,
    vals_buf: Option<ValueId>,
    cnt_s: i64,
}

impl<'a, 'm> FuncIrGen<'a, 'm> {
    pub(super) fn lower_forall_defined_assign(
        &mut self,
        space: &ForallSpace<'_>,
        total_iters: ValueId,
        callee: &HirCallee,
        args: &[HirCallArg],
        is_elemental: bool,
        mask_descs: Option<(ValueId, usize)>,
    ) {
        let [
            HirCallArg::Expr {
                expr: lhs,
                pass_as_descriptor: l_pad,
                pass_char_len: l_pcl,
                ..
            },
            HirCallArg::Expr {
                expr: rhs,
                pass_by_value: r_pbv,
                c_struct: r_cs,
                is_value: r_iv,
                pass_as_descriptor: r_pad,
                pass_char_len: r_pcl,
                force_copy: r_fc,
                formal_is_opt_non_ap: r_opt_non_ap,
                formal_is_pointer: r_fptr,
                ..
            },
        ] = args
        else {
            return;
        };
        let rbase = rhs.ty.base;
        let z = self.b.imm(0);
        let rhs_is_null = is_null_intrinsic_expr(rhs);
        let rhs_is_ap = self.is_allocatable_or_pointer_expr(rhs);
        let rhs_opt_pres = if !*r_fc
            && let HirExprKind::Local(lid) = &rhs.kind
            && self.is_optional_param_local(*lid)
        {
            Some(self.opt_local_present_val(*lid))
        } else {
            None
        };
        let da = ForallDefAssign {
            callee,
            lhs,
            rhs,
            l_pad: *l_pad,
            l_pcl: *l_pcl,
            r_pbv: *r_pbv,
            r_cs: *r_cs,
            r_iv: *r_iv,
            r_pad: *r_pad,
            r_pcl: *r_pcl,
            r_opt_non_ap: *r_opt_non_ap,
            r_fptr: *r_fptr,
            rbase,
            z,
            rhs_is_null,
            rhs_is_ap,
            rhs_opt_pres,
        };

        if lhs.ty.is_array() && (is_elemental || mask_descs.is_some()) {
            self.lower_forall_elemental_defined_assign(space, total_iters, &da, mask_descs);
        } else {
            self.lower_forall_general_defined_assign(space, total_iters, &da);
        }
    }

    /// Elemental array defined assignment in FORALL (with optional WHERE mask): gather the
    /// operands of every iteration into records, then call the procedure element by element.
    fn lower_forall_elemental_defined_assign(
        &mut self,
        space: &ForallSpace<'_>,
        total_iters: ValueId,
        da: &ForallDefAssign<'_>,
        mask_descs: Option<(ValueId, usize)>,
    ) {
        let (lhs, rhs, rbase) = (da.lhs, da.rhs, da.rbase);
        let rank = lhs.ty.rank();
        let dsz = desc_size_bytes(rank) as i64;
        let lhs_vec = self.find_vector_subscript(lhs);
        let lhs_rec_sz: i64 = if lhs_vec.is_some() { 24 } else { dsz };
        let rhs_rec_sz: i64 = if rhs.ty.is_array() {
            dsz + 8
        } else if rbase.is_character() {
            16
        } else {
            8
        };
        let rec_sz = lhs_rec_sz + rhs_rec_sz;
        let recs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, rec_sz);
        let recs = self.emit_malloc(recs_bytes);
        let val_esz = self.m.hir.types.base_size_of(rbase).max(1) as i64;
        let vals_buf = (rhs.ty.is_scalar() && !rbase.is_character()).then(|| {
            let vb = self.b.binop_imm(BinOp::Mul, total_iters, val_esz);
            self.emit_alloc_buf(vb, rbase)
        });
        let cnt_s = self.b.alloc_synthetic_local();
        self.b.store_local(cnt_s, da.z, StoreKind::I64);
        let lay = ElemDefAssignRecs {
            rank,
            dsz,
            lhs_vec,
            lhs_rec_sz,
            rec_sz,
            recs,
            val_esz,
            vals_buf,
            cnt_s,
            mask_descs,
        };

        emit_forall_space_action(self, space, &mut |this| {
            this.gather_elemental_defined_assign(da, &lay);
        });

        let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
        emit_scatter_loop(self, total_cnt, |this, kv| {
            this.scatter_elemental_defined_assign(da, &lay, kv);
        });
        self.emit_free(recs);
        if let Some(vbuf) = vals_buf {
            self.emit_free(vbuf);
        }
    }

    /// Record the operands of one FORALL iteration of an elemental defined assignment.
    fn gather_elemental_defined_assign(
        &mut self,
        da: &ForallDefAssign<'_>,
        lay: &ElemDefAssignRecs<'_>,
    ) {
        let (rhs, rbase, z, dsz) = (da.rhs, da.rbase, da.z, lay.dsz);
        let sp = self.save_alloca_stack();
        let k = self.b.load_local(lay.cnt_s, LoadKind::I64);
        let roff = self.b.binop_imm(BinOp::Mul, k, lay.rec_sz);
        let slot0 = self.b.binop(BinOp::Add, lay.recs, roff);
        let slot1 = self.b.binop_imm(BinOp::Add, slot0, lay.lhs_rec_sz);

        let vec_ptrs_to_abort = if let Some(ref vm) = lay.lhs_vec {
            let Some((ptrs_k, n_k, l_esz)) = self.materialize_vector_section_ptrs(vm) else {
                self.restore_alloca_stack(sp);
                return;
            };
            let p1 = self.b.binop_imm(BinOp::Add, slot0, 8);
            let p2 = self.b.binop_imm(BinOp::Add, slot0, 16);
            self.b.store(slot0, ptrs_k, StoreKind::I64);
            self.b.store(p1, n_k, StoreKind::I64);
            self.b.store(p2, l_esz, StoreKind::I64);
            Some(ptrs_k)
        } else {
            let RVal::Array {
                desc_ptr: ldesc,
                owned_buf: lown,
            } = self.eval_expr(da.lhs)
            else {
                self.restore_alloca_stack(sp);
                return;
            };
            self.b.mcpy(slot0, ldesc, dsz, 8);
            if let Some(ob) = lown {
                self.emit_free_array_temp(ldesc, ob, &da.lhs.ty);
            }
            None
        };

        if rhs.ty.is_array() {
            let rbuf_p = self.b.binop_imm(BinOp::Add, slot1, dsz);
            self.b.mzero(slot1, dsz, 8);
            self.b.store(rbuf_p, z, StoreKind::I64);
            if !da.rhs_is_null {
                let opt_done_bb = da.rhs_opt_pres.map(|pv| {
                    let pres_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(pv, pres_bb, done_bb);
                    self.b.switch_to(pres_bb);
                    done_bb
                });
                let eval_r = if let Some((cd, _)) = lay.mask_descs {
                    let moff = self.b.binop_imm(BinOp::Mul, k, dsz);
                    let mdesc = self.b.binop(BinOp::Add, cd, moff);
                    self.eval_where_expr(rhs, Some((mdesc, LoadKind::I32)))
                } else {
                    self.eval_expr(rhs)
                };
                let RVal::Array {
                    desc_ptr: rdesc,
                    owned_buf: rown,
                } = eval_r
                else {
                    if let Some(vp) = vec_ptrs_to_abort {
                        self.emit_free(vp);
                    }
                    self.restore_alloca_stack(sp);
                    return;
                };
                let ap_done_bb = da.rhs_is_ap.then(|| {
                    let bp = self.b.load(rdesc, LoadKind::I64);
                    let alloc_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(bp, alloc_bb, done_bb);
                    self.b.switch_to(alloc_bb);
                    done_bb
                });
                let (tdesc, tbuf) = if let Some(ob) = rown {
                    (rdesc, ob)
                } else {
                    self.clone_array_to_temp(rdesc, lay.rank, rbase)
                };
                self.b.mcpy(slot1, tdesc, dsz, 8);
                self.b.store(rbuf_p, tbuf, StoreKind::I64);
                if let Some(done_bb) = ap_done_bb {
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                }
                if let Some(done_bb) = opt_done_bb {
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                }
            }
        } else if rbase.is_character() {
            let r1 = self.b.binop_imm(BinOp::Add, slot1, 8);
            self.b.store(slot1, z, StoreKind::I64);
            self.b.store(r1, z, StoreKind::I64);
            if !da.rhs_is_null {
                let opt_done_bb = da.rhs_opt_pres.map(|pv| {
                    let pres_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(pv, pres_bb, done_bb);
                    self.b.switch_to(pres_bb);
                    done_bb
                });
                let Some((tbuf, sl_c)) = self.eval_char_rhs_to_heap(rhs) else {
                    if let Some(vp) = vec_ptrs_to_abort {
                        self.emit_free(vp);
                    }
                    self.restore_alloca_stack(sp);
                    return;
                };
                self.b.store(slot1, tbuf, StoreKind::I64);
                self.b.store(r1, sl_c, StoreKind::I64);
                if let Some(done_bb) = opt_done_bb {
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                }
            }
        } else if let Some(vbuf) = lay.vals_buf {
            self.b.store(slot1, z, StoreKind::I64);
            let voff = self.b.binop_imm(BinOp::Mul, k, lay.val_esz);
            let vptr = self.b.binop(BinOp::Add, vbuf, voff);
            self.gather_defined_assign_scalar_value(da, slot1, vptr);
        }

        let nk = self.b.binop_imm(BinOp::Add, k, 1);
        self.b.store_local(lay.cnt_s, nk, StoreKind::I64);
        self.restore_alloca_stack(sp);
    }

    /// Store the scalar right side of a defined-assignment record at `vptr` and mark the record
    /// present at `slot1`; a `NULL()` or absent right side leaves the record unmarked.
    fn gather_defined_assign_scalar_value(
        &mut self,
        da: &ForallDefAssign<'_>,
        slot1: ValueId,
        vptr: ValueId,
    ) {
        if da.rhs_is_null {
            return;
        }
        let (rhs, rbase) = (da.rhs, da.rbase);
        self.emit_if_present(da.rhs_opt_pres, |this| {
            if da.rhs_is_ap {
                let (p, own_b) = this.eval_expr_addr_or_spill_owned(rhs);
                let copy_bb = this.b.new_block();
                let done_bb = this.b.new_block();
                this.b.branch_nonzero(p, copy_bb, done_bb);
                this.b.switch_to(copy_bb);
                let rv = this.load_rval_from_ptr(p, rbase, None);
                this.store_rval_to_ptr(vptr, &rv, rbase, None);
                let one = this.b.imm(1);
                this.b.store(slot1, one, StoreKind::I64);
                this.b.jmp(done_bb);
                this.b.switch_to(done_bb);
                if let Some((op, odid)) = own_b {
                    this.emit_dealloc_derived_if_nonnull(op, odid);
                }
            } else {
                let rv = this.eval_expr(rhs);
                this.store_rval_to_ptr(vptr, &rv, rbase, None);
                this.emit_cleanup_scalar_rval(&rv);
                let one = this.b.imm(1);
                this.b.store(slot1, one, StoreKind::I64);
            }
        });
    }

    /// Call the procedure on every element of one gathered record of an elemental FORALL
    /// defined assignment, then release the record's right-side temporary.
    fn scatter_elemental_defined_assign(
        &mut self,
        da: &ForallDefAssign<'_>,
        lay: &ElemDefAssignRecs<'_>,
        kv: ValueId,
    ) {
        let (rhs, rbase, z) = (da.rhs, da.rbase, da.z);
        let roff = self.b.binop_imm(BinOp::Mul, kv, lay.rec_sz);
        let slot0 = self.b.binop(BinOp::Add, lay.recs, roff);
        let slot1 = self.b.binop_imm(BinOp::Add, slot0, lay.lhs_rec_sz);
        let mdesc = lay.mask_descs.map(|(cd, _)| {
            let moff = self.b.binop_imm(BinOp::Mul, kv, lay.dsz);
            self.b.binop(BinOp::Add, cd, moff)
        });
        let (s_rp, s_rcl) = if rhs.ty.is_scalar() {
            if rbase.is_character() {
                let p = self.b.load(slot1, LoadKind::I64);
                let lp = self.b.binop_imm(BinOp::Add, slot1, 8);
                let l = self.b.load(lp, LoadKind::I64);
                (p, da.r_pcl.then_some(l))
            } else {
                let pres = self.b.load(slot1, LoadKind::I64);
                let voff = self.b.binop_imm(BinOp::Mul, kv, lay.val_esz);
                let p = self.b.binop(BinOp::Add, lay.vals_buf.unwrap(), voff);
                let eff_p = self.b.binop(BinOp::Mul, p, pres);
                (eff_p, None)
            }
        } else {
            (z, None)
        };
        let rec = ElemDefAssignRec {
            slot0,
            slot1,
            mdesc,
            s_rp,
            s_rcl,
        };

        if lay.lhs_vec.is_some() {
            self.scatter_elemental_defined_assign_vec(da, lay.rank, &rec);
        } else {
            self.scatter_elemental_defined_assign_desc(da, lay.rank, &rec);
        }

        if rhs.ty.is_array() {
            self.free_defined_assign_rhs_array(slot1, lay.dsz, &rhs.ty);
        } else if rbase.is_character() {
            let tb = self.b.load(slot1, LoadKind::I64);
            self.emit_free(tb);
        } else if let BaseType::Derived(did) = rbase
            && self.m.hir.types.derived_has_allocatable(did)
        {
            self.emit_dealloc_derived_if_nonnull(s_rp, did);
        }
    }

    /// Elemental defined assignment to a vector-subscripted left side, whose record holds the
    /// element pointers, their count, and the element size.
    fn scatter_elemental_defined_assign_vec(
        &mut self,
        da: &ForallDefAssign<'_>,
        rank: usize,
        rec: &ElemDefAssignRec,
    ) {
        let (z, slot0, slot1) = (da.z, rec.slot0, rec.slot1);
        let ptrs_k = self.b.load(slot0, LoadKind::I64);
        let p1 = self.b.binop_imm(BinOp::Add, slot0, 8);
        let p2 = self.b.binop_imm(BinOp::Add, slot0, 16);
        let n_k = self.b.load(p1, LoadKind::I64);
        let l_esz = self.b.load(p2, LoadKind::I64);
        let lcl = da.l_pcl.then_some(l_esz);
        let j_s = self.b.alloc_synthetic_local();
        self.b.store_local(j_s, z, StoreKind::I64);
        if da.rhs.ty.is_array() {
            let r_esz = self.load_desc_elem_size(slot1);
            let rcl = da.r_pcl.then_some(r_esz);
            let r_bp = self.b.load(slot1, LoadKind::I64);
            let pres_bb = self.b.new_block();
            let abs_bb = self.b.new_block();
            let done_vec_bb = self.b.new_block();
            self.b.branch_nonzero(r_bp, pres_bb, abs_bb);
            self.b.switch_to(pres_bb);
            if let Some(mdesc) = rec.mdesc {
                self.emit_array_zip2(slot1, mdesc, rank, |t2, rp, mp| {
                    let j = t2.b.load_local(j_s, LoadKind::I64);
                    let nj = t2.b.binop_imm(BinOp::Add, j, 1);
                    t2.b.store_local(j_s, nj, StoreKind::I64);
                    t2.if_mask_elem(mp, |t3| {
                        let sp = t3.save_alloca_stack();
                        t3.defined_assign_at_vec_index(da, ptrs_k, j, lcl, rp, rcl);
                        t3.restore_alloca_stack(sp);
                    });
                });
            } else {
                self.emit_array_foreach(slot1, rank, |t2, rp| {
                    let sp = t2.save_alloca_stack();
                    let j = t2.b.load_local(j_s, LoadKind::I64);
                    let nj = t2.b.binop_imm(BinOp::Add, j, 1);
                    t2.b.store_local(j_s, nj, StoreKind::I64);
                    t2.defined_assign_at_vec_index(da, ptrs_k, j, lcl, rp, rcl);
                    t2.restore_alloca_stack(sp);
                });
            }
            self.b.jmp(done_vec_bb);
            self.b.switch_to(abs_bb);
            let abs_rcl = da.r_pcl.then_some(z);
            if let Some(mdesc) = rec.mdesc {
                self.emit_array_foreach(mdesc, rank, |t2, mp| {
                    let j = t2.b.load_local(j_s, LoadKind::I64);
                    let nj = t2.b.binop_imm(BinOp::Add, j, 1);
                    t2.b.store_local(j_s, nj, StoreKind::I64);
                    t2.if_mask_elem(mp, |t3| {
                        let sp = t3.save_alloca_stack();
                        t3.defined_assign_at_vec_index(da, ptrs_k, j, lcl, z, abs_rcl);
                        t3.restore_alloca_stack(sp);
                    });
                });
            } else {
                emit_scatter_loop(self, n_k, |t2, jv| {
                    let sp = t2.save_alloca_stack();
                    t2.defined_assign_at_vec_index(da, ptrs_k, jv, lcl, z, abs_rcl);
                    t2.restore_alloca_stack(sp);
                });
            }
            self.b.jmp(done_vec_bb);
            self.b.switch_to(done_vec_bb);
        } else if let Some(mdesc) = rec.mdesc {
            let (s_rp, s_rcl) = (rec.s_rp, rec.s_rcl);
            self.emit_array_foreach(mdesc, rank, |t2, mp| {
                let j = t2.b.load_local(j_s, LoadKind::I64);
                let nj = t2.b.binop_imm(BinOp::Add, j, 1);
                t2.b.store_local(j_s, nj, StoreKind::I64);
                t2.if_mask_elem(mp, |t3| {
                    let sp = t3.save_alloca_stack();
                    t3.defined_assign_at_vec_index(da, ptrs_k, j, lcl, s_rp, s_rcl);
                    t3.restore_alloca_stack(sp);
                });
            });
        } else {
            let (s_rp, s_rcl) = (rec.s_rp, rec.s_rcl);
            emit_scatter_loop(self, n_k, |t2, jv| {
                let sp = t2.save_alloca_stack();
                t2.defined_assign_at_vec_index(da, ptrs_k, jv, lcl, s_rp, s_rcl);
                t2.restore_alloca_stack(sp);
            });
        }
        self.emit_free(ptrs_k);
    }

    /// Elemental defined assignment to a left side whose record holds its descriptor.
    fn scatter_elemental_defined_assign_desc(
        &mut self,
        da: &ForallDefAssign<'_>,
        rank: usize,
        rec: &ElemDefAssignRec,
    ) {
        let (slot0, slot1, s_rp, s_rcl) = (rec.slot0, rec.slot1, rec.s_rp, rec.s_rcl);
        let l_esz = self.load_desc_elem_size(slot0);
        let lcl = da.l_pcl.then_some(l_esz);
        if da.rhs.ty.is_array() {
            let r_esz = self.load_desc_elem_size(slot1);
            let rcl = da.r_pcl.then_some(r_esz);
            if let Some(mdesc) = rec.mdesc {
                self.emit_array_zip3(slot0, slot1, mdesc, rank, |t2, lp, rp, mp| {
                    t2.if_mask_elem(mp, |t3| {
                        let sp = t3.save_alloca_stack();
                        t3.defined_assign_elem_call(da, lp, lcl, rp, rcl);
                        t3.restore_alloca_stack(sp);
                    });
                });
            } else {
                self.emit_array_zip2(slot0, slot1, rank, |t2, lp, rp| {
                    let sp = t2.save_alloca_stack();
                    t2.defined_assign_elem_call(da, lp, lcl, rp, rcl);
                    t2.restore_alloca_stack(sp);
                });
            }
        } else if let Some(mdesc) = rec.mdesc {
            self.emit_array_zip2(slot0, mdesc, rank, |t2, lp, mp| {
                t2.if_mask_elem(mp, |t3| {
                    let sp = t3.save_alloca_stack();
                    t3.defined_assign_elem_call(da, lp, lcl, s_rp, s_rcl);
                    t3.restore_alloca_stack(sp);
                });
            });
        } else {
            self.emit_array_foreach(slot0, rank, |t2, lp| {
                let sp = t2.save_alloca_stack();
                t2.defined_assign_elem_call(da, lp, lcl, s_rp, s_rcl);
                t2.restore_alloca_stack(sp);
            });
        }
    }

    /// Run `body` when the `LOGICAL(4)` mask element at `mp` is true.
    fn if_mask_elem(&mut self, mp: ValueId, body: impl FnOnce(&mut Self)) {
        let mv = self.b.load(mp, LoadKind::I32);
        let d_bb = self.b.new_block();
        let s_bb = self.b.new_block();
        self.b.branch_nonzero(mv, d_bb, s_bb);
        self.b.switch_to(d_bb);
        body(self);
        self.b.jmp(s_bb);
        self.b.switch_to(s_bb);
    }

    /// Elemental defined-assignment call on one element pair.
    fn defined_assign_elem_call(
        &mut self,
        da: &ForallDefAssign<'_>,
        lp: ValueId,
        lcl: Option<ValueId>,
        rp: ValueId,
        rcl: Option<ValueId>,
    ) {
        self.emit_defined_assign_call_raw(
            da.callee, lp, lcl, rp, da.rbase, da.r_pbv, da.r_cs, da.r_iv, true, rcl,
        );
    }

    /// Elemental defined-assignment call on element `j` of a vector-subscripted left side.
    fn defined_assign_at_vec_index(
        &mut self,
        da: &ForallDefAssign<'_>,
        ptrs_k: ValueId,
        j: ValueId,
        lcl: Option<ValueId>,
        rp: ValueId,
        rcl: Option<ValueId>,
    ) {
        let joff = self.b.binop_imm(BinOp::Shl, j, 3);
        let lpp = self.b.binop(BinOp::Add, ptrs_k, joff);
        let lp = self.b.load(lpp, LoadKind::I64);
        self.defined_assign_elem_call(da, lp, lcl, rp, rcl);
    }

    /// Free the right-side array temporary of a defined-assignment record when one was made.
    fn free_defined_assign_rhs_array(&mut self, slot1: ValueId, desc_bytes: i64, ty: &FType) {
        let rbuf_p = self.b.binop_imm(BinOp::Add, slot1, desc_bytes);
        let tb = self.b.load(rbuf_p, LoadKind::I64);
        let free_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(tb, free_bb, done_bb);
        self.b.switch_to(free_bb);
        self.emit_free_array_temp(slot1, tb, ty);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    /// General (non-elemental or scalar elemental) defined assignment in FORALL: gather the
    /// operands of every iteration into records, then call the procedure once per record.
    fn lower_forall_general_defined_assign(
        &mut self,
        space: &ForallSpace<'_>,
        total_iters: ValueId,
        da: &ForallDefAssign<'_>,
    ) {
        let (lhs, rhs, rbase) = (da.lhs, da.rhs, da.rbase);
        let lhs_is_arr = lhs.ty.is_array();
        let rhs_is_arr = rhs.ty.is_array();
        let lrank = lhs.ty.rank();
        let rrank = rhs.ty.rank();
        let ldsz = if lhs_is_arr {
            desc_size_bytes(lrank) as i64
        } else {
            0
        };
        let rdsz = if rhs_is_arr {
            desc_size_bytes(rrank) as i64
        } else {
            0
        };
        let lhs_is_slot = da.l_pad && self.has_allocatable_or_pointer_slot(lhs);
        let lhs_rec_sz: i64 = if !lhs_is_arr {
            16
        } else if lhs_is_slot {
            8
        } else {
            ldsz
        };
        let rhs_rec_sz: i64 = if rhs_is_arr { rdsz + 8 } else { 16 };
        let rec_sz = lhs_rec_sz + rhs_rec_sz;
        let recs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, rec_sz);
        let recs = self.emit_malloc(recs_bytes);
        let val_esz = self.m.hir.types.base_size_of(rbase).max(1) as i64;
        let vals_buf = (!rhs_is_arr && !rbase.is_character()).then(|| {
            let vb = self.b.binop_imm(BinOp::Mul, total_iters, val_esz);
            self.emit_alloc_buf(vb, rbase)
        });
        let cnt_s = self.b.alloc_synthetic_local();
        self.b.store_local(cnt_s, da.z, StoreKind::I64);
        let lay = GenDefAssignRecs {
            ldsz,
            rdsz,
            lhs_is_slot,
            lhs_rec_sz,
            rec_sz,
            recs,
            val_esz,
            vals_buf,
            cnt_s,
        };

        emit_forall_space_action(self, space, &mut |this| {
            this.gather_general_defined_assign(da, &lay);
        });

        let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
        emit_scatter_loop(self, total_cnt, |this, kv| {
            this.scatter_general_defined_assign(da, &lay, kv);
        });
        self.emit_free(recs);
        if let Some(vbuf) = vals_buf {
            self.emit_free(vbuf);
        }
    }

    /// Record the operands of one FORALL iteration of a general defined assignment.
    fn gather_general_defined_assign(&mut self, da: &ForallDefAssign<'_>, lay: &GenDefAssignRecs) {
        let (lhs, rhs, rbase, z) = (da.lhs, da.rhs, da.rbase, da.z);
        let rdsz = lay.rdsz;
        let sp = self.save_alloca_stack();
        let k = self.b.load_local(lay.cnt_s, LoadKind::I64);
        let roff = self.b.binop_imm(BinOp::Mul, k, lay.rec_sz);
        let slot0 = self.b.binop(BinOp::Add, lay.recs, roff);
        let slot1 = self.b.binop_imm(BinOp::Add, slot0, lay.lhs_rec_sz);

        if !lhs.ty.is_array() {
            let (lp, lcl) = if lay.lhs_is_slot {
                let p = self.eval_slot_addr(lhs);
                let cl = if da.l_pcl {
                    self.eval_descriptor_actual_char_len(lhs, None, Some(p))
                } else {
                    z
                };
                (p, cl)
            } else if lhs.ty.base.is_character() {
                let RVal::Char { ptr, len } = self.eval_expr(lhs) else {
                    self.restore_alloca_stack(sp);
                    return;
                };
                (ptr, len)
            } else {
                (self.eval_lvalue_ptr(lhs), z)
            };
            self.b.store(slot0, lp, StoreKind::I64);
            let l1 = self.b.binop_imm(BinOp::Add, slot0, 8);
            self.b.store(l1, lcl, StoreKind::I64);
        } else if lay.lhs_is_slot {
            let p = self.eval_slot_addr(lhs);
            self.b.store(slot0, p, StoreKind::I64);
        } else {
            let RVal::Array {
                desc_ptr: ldesc, ..
            } = self.eval_expr(lhs)
            else {
                self.restore_alloca_stack(sp);
                return;
            };
            self.b.mcpy(slot0, ldesc, lay.ldsz, 8);
        }

        if rhs.ty.is_array() {
            let rbuf_p = self.b.binop_imm(BinOp::Add, slot1, rdsz);
            self.b.mzero(slot1, rdsz, 8);
            self.b.store(rbuf_p, z, StoreKind::I64);
            if da.rhs_is_null {
                if da.r_pad {
                    let cl = if let HirExprKind::IntrinsicCall { args: na, .. } = &rhs.kind
                        && let Some(Some(mold)) = na.first()
                        && mold.ty.base.is_character()
                    {
                        self.eval_descriptor_actual_char_len(mold, None, None)
                    } else {
                        self.b.imm(self.elem_size_bytes(rbase))
                    };
                    self.desc_store_i64(slot1, DESC_OFF_ELEM_SIZE, cl);
                }
            } else {
                let opt_done_bb = da.rhs_opt_pres.map(|pv| {
                    let pres_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(pv, pres_bb, done_bb);
                    self.b.switch_to(pres_bb);
                    done_bb
                });
                let RVal::Array {
                    desc_ptr: rdesc,
                    owned_buf: rown,
                } = self.eval_expr(rhs)
                else {
                    self.restore_alloca_stack(sp);
                    return;
                };
                let ap_done_bb = if da.rhs_is_ap {
                    if da.r_pad {
                        let esz_v = self.eval_descriptor_actual_char_len(rhs, Some(rdesc), None);
                        self.desc_store_i64(slot1, DESC_OFF_ELEM_SIZE, esz_v);
                    }
                    let bp = self.b.load(rdesc, LoadKind::I64);
                    let alloc_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(bp, alloc_bb, done_bb);
                    self.b.switch_to(alloc_bb);
                    Some(done_bb)
                } else {
                    None
                };
                let rrank = rhs.ty.rank();
                let (tdesc, tbuf) = if !da.r_pad {
                    let cloned = self.clone_array_to_temp(rdesc, rrank, rbase);
                    if let Some(ob) = rown {
                        self.emit_free_array_temp(rdesc, ob, &rhs.ty);
                    }
                    cloned
                } else if let Some(ob) = rown {
                    (rdesc, ob)
                } else {
                    self.clone_array_to_temp_preserve_lbounds(rdesc, rrank, rbase)
                };
                self.b.mcpy(slot1, tdesc, rdsz, 8);
                self.b.store(rbuf_p, tbuf, StoreKind::I64);
                if let Some(done_bb) = ap_done_bb {
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                }
                if let Some(done_bb) = opt_done_bb {
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                }
            }
        } else if rbase.is_character() {
            let r1 = self.b.binop_imm(BinOp::Add, slot1, 8);
            self.b.store(slot1, z, StoreKind::I64);
            self.b.store(r1, z, StoreKind::I64);
            if da.rhs_is_null {
                let cl = if let HirExprKind::IntrinsicCall { args: na, .. } = &rhs.kind
                    && let Some(Some(mold)) = na.first()
                    && mold.ty.base.is_character()
                {
                    self.eval_descriptor_actual_char_len(mold, None, None)
                } else {
                    z
                };
                self.b.store(r1, cl, StoreKind::I64);
            } else {
                let opt_done_bb = da.rhs_opt_pres.map(|pv| {
                    let pres_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(pv, pres_bb, done_bb);
                    self.b.switch_to(pres_bb);
                    done_bb
                });
                let Some((tb, sl)) = self.eval_char_rhs_to_heap(rhs) else {
                    self.restore_alloca_stack(sp);
                    return;
                };
                self.b.store(slot1, tb, StoreKind::I64);
                self.b.store(r1, sl, StoreKind::I64);
                if let Some(done_bb) = opt_done_bb {
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                }
            }
        } else if let Some(vbuf) = lay.vals_buf {
            let r1 = self.b.binop_imm(BinOp::Add, slot1, 8);
            self.b.store(slot1, z, StoreKind::I64);
            self.b.store(r1, z, StoreKind::I64);
            let voff = self.b.binop_imm(BinOp::Mul, k, lay.val_esz);
            let vptr = self.b.binop(BinOp::Add, vbuf, voff);
            self.gather_defined_assign_scalar_value(da, slot1, vptr);
        }

        let nk = self.b.binop_imm(BinOp::Add, k, 1);
        self.b.store_local(lay.cnt_s, nk, StoreKind::I64);
        self.restore_alloca_stack(sp);
    }

    /// Call the procedure on one gathered record of a general FORALL defined assignment,
    /// copy a non-descriptor array left side back, and release the record's temporaries.
    fn scatter_general_defined_assign(
        &mut self,
        da: &ForallDefAssign<'_>,
        lay: &GenDefAssignRecs,
        kv: ValueId,
    ) {
        let (lhs, rhs, rbase, z) = (da.lhs, da.rhs, da.rbase, da.z);
        let (lhs_is_arr, rhs_is_arr) = (lhs.ty.is_array(), rhs.ty.is_array());
        let (lrank, lbase) = (lhs.ty.rank(), lhs.ty.base);
        let rhs_is_null = da.rhs_is_null;
        let sp = self.save_alloca_stack();
        let roff = self.b.binop_imm(BinOp::Mul, kv, lay.rec_sz);
        let slot0 = self.b.binop(BinOp::Add, lay.recs, roff);
        let slot1 = self.b.binop_imm(BinOp::Add, slot0, lay.lhs_rec_sz);

        let mut lhs_copyback: Option<(ValueId, ValueId, ValueId)> = None;
        let (lp, lcl) = if !lhs_is_arr {
            let p = self.b.load(slot0, LoadKind::I64);
            let l1 = self.b.binop_imm(BinOp::Add, slot0, 8);
            let cl = self.b.load(l1, LoadKind::I64);
            (p, da.l_pcl.then_some(cl))
        } else if lay.lhs_is_slot {
            let dp = self.b.load(slot0, LoadKind::I64);
            (
                dp,
                da.l_pcl
                    .then(|| self.eval_descriptor_actual_char_len(lhs, Some(dp), None)),
            )
        } else if da.l_pad {
            (slot0, da.l_pcl.then(|| self.load_desc_elem_size(slot0)))
        } else {
            let (cdesc, cbuf) = self.clone_array_to_temp(slot0, lrank, lbase);
            lhs_copyback = Some((slot0, cdesc, cbuf));
            (cbuf, da.l_pcl.then(|| self.load_desc_elem_size(slot0)))
        };

        let (rp, rcl, scalar_vptr, scalar_present) = if rhs_is_arr {
            let p = if da.r_pad {
                if rhs_is_null && !da.r_fptr {
                    z
                } else if da.r_opt_non_ap && (da.rhs_is_ap || rhs_is_null) {
                    let bp = self.b.load(slot1, LoadKind::I64);
                    let nz = self.b.binop_imm(BinOp::Ne, bp, 0);
                    self.b.binop(BinOp::Mul, slot1, nz)
                } else {
                    slot1
                }
            } else {
                self.b.load(slot1, LoadKind::I64)
            };
            (p, da.r_pcl.then(|| self.load_desc_elem_size(slot1)), z, z)
        } else if rbase.is_character() {
            let p = self.b.load(slot1, LoadKind::I64);
            let r1 = self.b.binop_imm(BinOp::Add, slot1, 8);
            let l = self.b.load(r1, LoadKind::I64);
            let rp_arg = if da.r_pad {
                if rhs_is_null && !da.r_fptr {
                    z
                } else {
                    let s = self.b.alloc_synthetic_struct(16, 8);
                    let a = self.b.local_addr(s);
                    self.b.store(a, p, StoreKind::I64);
                    let lp2 = self.b.binop_imm(BinOp::Add, a, 8);
                    self.b.store(lp2, l, StoreKind::I64);
                    a
                }
            } else {
                p
            };
            (rp_arg, da.r_pcl.then_some(l), p, p)
        } else {
            let pres = self.b.load(slot1, LoadKind::I64);
            let voff = self.b.binop_imm(BinOp::Mul, kv, lay.val_esz);
            let vptr = self.b.binop(BinOp::Add, lay.vals_buf.unwrap(), voff);
            let eff_p = self.b.binop(BinOp::Mul, vptr, pres);
            let rp_arg = if da.r_pad {
                if rhs_is_null && !da.r_fptr {
                    z
                } else {
                    let s = self.b.alloc_synthetic_struct(16, 8);
                    let a = self.b.local_addr(s);
                    self.b.store(a, eff_p, StoreKind::I64);
                    let lp2 = self.b.binop_imm(BinOp::Add, a, 8);
                    self.b.store(lp2, z, StoreKind::I64);
                    a
                }
            } else {
                eff_p
            };
            (rp_arg, None, vptr, pres)
        };

        let rp = if let Some(pv) = da.rhs_opt_pres {
            let opt_nz = self.b.binop_imm(BinOp::Ne, pv, 0);
            self.b.binop(BinOp::Mul, rp, opt_nz)
        } else {
            rp
        };

        self.emit_defined_assign_call_raw(
            da.callee,
            lp,
            lcl,
            rp,
            rbase,
            da.r_pbv,
            da.r_cs,
            da.r_iv,
            !rhs_is_arr,
            rcl,
        );

        if let Some((dst_desc, cdesc, cbuf)) = lhs_copyback {
            let l_esz = lbase
                .is_character()
                .then(|| self.load_desc_elem_size(dst_desc));
            self.emit_array_zip2(dst_desc, cdesc, lrank, |t2, dp, cp| {
                let rv = t2.load_rval_from_ptr(cp, lbase, l_esz);
                t2.store_rval_to_ptr(dp, &rv, lbase, l_esz);
            });
            self.emit_free_array_temp(cdesc, cbuf, &lhs.ty);
        }

        if rhs_is_arr {
            self.free_defined_assign_rhs_array(slot1, lay.rdsz, &rhs.ty);
        } else if rbase.is_character() {
            let free_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(scalar_vptr, free_bb, done_bb);
            self.b.switch_to(free_bb);
            self.emit_free(scalar_vptr);
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
        } else if let BaseType::Derived(did) = rbase
            && self.m.hir.types.derived_has_allocatable(did)
        {
            let free_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(scalar_present, free_bb, done_bb);
            self.b.switch_to(free_bb);
            self.emit_dealloc_derived_components(scalar_vptr, did, 0);
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
        }
        self.restore_alloca_stack(sp);
    }
}
