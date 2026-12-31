//! Assignment lowering, auto-reallocation, pointer assignment, and `ALLOCATE`/`DEALLOCATE`.

use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, FpMask, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::target::CallConv;

use crate::fortran::hir::*;
use crate::fortran::sema::default_const_for_type;
use crate::fortran::types::*;

use super::super::expr::{RVal, VecSubMatch};
use super::super::runtime::ensure_str_copy;
use super::super::{load_store_for_scalar, load_store_for_scalar_on};
use super::{FuncIrGen, LocalRep};

/// The largest object, in bytes, that `ALLOCATE` fills with zeros itself.
const SMALL_OBJECT: i64 = 64;

impl<'a, 'm> FuncIrGen<'a, 'm> {
    pub(crate) fn is_expr_allocatable(&self, expr: &HirExpr) -> bool {
        match &expr.kind {
            HirExprKind::Local(lid) => self.proc.locals[lid.0 as usize].is_allocatable,
            HirExprKind::Global(gid) => self.m.hir.globals[gid.0 as usize].is_allocatable,
            HirExprKind::Field {
                derived_id,
                field_idx,
                ..
            } => self.m.hir.types.get_derived(*derived_id).fields[*field_idx].is_allocatable,
            _ => false,
        }
    }

    /// Reallocate an allocated `CHARACTER(LEN=:), ALLOCATABLE` array descriptor slot (`lhs_desc`)
    /// to `new_len` bytes per element (preserving existing lower bounds and extents) when its
    /// element size differs, then broadcast `(src_ptr, new_len)` to all elements.
    pub(super) fn emit_realloc_deferred_char_array_broadcast(
        &mut self,
        lhs_desc: ValueId,
        rank: usize,
        lbase: BaseType,
        src_ptr: ValueId,
        new_len: ValueId,
    ) {
        let old_base = self.b.load(lhs_desc, LoadKind::I64);
        let allocated_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(old_base, allocated_bb, done_bb);

        self.b.switch_to(allocated_bb);
        let old_esz = self.load_desc_elem_size(lhs_desc);
        let diff = self.b.binop(BinOp::Ne, old_esz, new_len);
        let realloc_bb = self.b.new_block();
        let fill_bb = self.b.new_block();
        self.b.branch_nonzero(diff, realloc_bb, fill_bb);

        self.b.switch_to(realloc_bb);
        let mut bounds = Vec::with_capacity(rank);
        let mut total = self.b.imm(1);
        for d in 0..rank {
            let lo = self.desc_load_i64(lhs_desc, desc_dim_lower_off(d));
            let ex = self.desc_load_i64(lhs_desc, desc_dim_extent_off(d));
            total = self.b.binop(BinOp::Mul, total, ex);
            bounds.push((lo, ex));
        }
        let nbytes = self.b.binop(BinOp::Mul, total, new_len);
        let alloc_bytes = self.clamp_min_i64(nbytes, 1);
        let new_buf = self.emit_malloc(alloc_bytes);
        let new_desc = self.alloc_contiguous_desc(new_buf, new_len, &bounds);
        self.emit_free(old_base);
        let dsz = desc_size_bytes(rank) as i64;
        self.b.mcpy(lhs_desc, new_desc, dsz, 8);
        self.b.jmp(fill_bb);

        self.b.switch_to(fill_bb);
        let rv = RVal::Char {
            ptr: src_ptr,
            len: new_len,
        };
        self.emit_array_foreach(lhs_desc, rank, |this, lptr| {
            this.store_rval_to_ptr(lptr, &rv, lbase, Some(new_len));
        });
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
    }

    pub(super) fn lower_assign(&mut self, lhs: &HirExpr, rhs: &HirExpr) {
        // Whole-array or array-section assignment (including scalar broadcast `A = 0.0`!).
        if lhs.ty.is_array() {
            // Check F2003 auto-reallocation when LHS is an ALLOCATABLE array (local, global, or field).
            if self.is_expr_allocatable(lhs) && rhs.ty.is_array() {
                self.maybe_auto_alloc_lhs(lhs, rhs);
                return;
            }
            if self.is_expr_allocatable(lhs)
                && rhs.ty.is_scalar()
                && matches!(lhs.ty.base, BaseType::Character(CharLen::Deferred))
            {
                let rval_raw = self.eval_expr(rhs);
                let (rval, rval_clean) = self.snapshot_scalar_rval(rval_raw);
                if let RVal::Char { ptr, len } = rval {
                    let new_len = self.clamp_min_i64(len, 0);
                    let lhs_desc = self.eval_slot_addr(lhs);
                    self.emit_realloc_deferred_char_array_broadcast(
                        lhs_desc,
                        lhs.ty.rank(),
                        lhs.ty.base,
                        ptr,
                        new_len,
                    );
                }
                self.cleanup_scalar_snap(rval_clean);
                return;
            }
            // Vector-subscripted LHS (`A(idx) = rhs`): scatter directly into `base` storage.
            if let Some(vm) = self.find_vector_subscript(lhs) {
                self.lower_vector_lhs_assign(&vm, lhs.ty.base, rhs);
                return;
            }
            let RVal::Array {
                desc_ptr: lhs_desc,
                owned_buf: lhs_own,
            } = self.eval_expr(lhs)
            else {
                return;
            };
            let rank = lhs.ty.rank();
            let lbase = lhs.ty.base;
            if rhs.ty.is_scalar() {
                let rval_raw = self.eval_expr(rhs);
                let rval_raw = self.coerce_rval_base(rval_raw, rhs.ty.base, lbase);
                let (rval, rval_clean) = self.snapshot_scalar_rval(rval_raw);
                let l_esz = self.load_desc_elem_size(lhs_desc);
                self.emit_array_foreach(lhs_desc, rank, |this, lptr| {
                    this.store_rval_to_ptr(lptr, &rval, lbase, Some(l_esz));
                });
                self.cleanup_scalar_snap(rval_clean);
            } else {
                // Evaluate RHS into a descriptor (temporaries are already in fresh buffers;
                // if RHS might alias LHS, copy through a temporary buffer first!).
                let RVal::Array {
                    desc_ptr: rhs_desc,
                    owned_buf: rhs_own,
                } = self.eval_expr(rhs)
                else {
                    if let Some(ob) = lhs_own {
                        self.emit_free_array_temp(lhs_desc, ob, &lhs.ty);
                    }
                    return;
                };
                let rbase = rhs.ty.base;
                let l_esz = self.load_desc_elem_size(lhs_desc);
                let r_esz = self.load_desc_elem_size(rhs_desc);
                // A right side that is not a fresh temporary is copied first: the right side is
                // evaluated before the assignment, so `A(2:N) = A(1:N-1)` may overlap.
                let (src_desc, temp_buf) = if rhs_own.is_none() {
                    let (td, tb) = self.clone_array_to_temp(rhs_desc, rank, rbase);
                    (td, Some(tb))
                } else {
                    (rhs_desc, None)
                };
                self.emit_array_zip2(lhs_desc, src_desc, rank, |this, lptr, rptr| {
                    let rv = this.load_rval_from_ptr(rptr, rbase, Some(r_esz));
                    let rv = this.coerce_rval_base(rv, rbase, lbase);
                    this.store_rval_to_ptr(lptr, &rv, lbase, Some(l_esz));
                });
                if let Some(tb) = temp_buf {
                    self.emit_free_array_temp(src_desc, tb, &rhs.ty);
                }
                if let Some(ob) = rhs_own {
                    self.emit_free_array_temp(rhs_desc, ob, &rhs.ty);
                }
            }
            if let Some(ob) = lhs_own {
                self.emit_free_array_temp(lhs_desc, ob, &lhs.ty);
            }
            return;
        }

        // Scalar assignment.
        let rval = self.eval_expr(rhs);
        let rval = self.coerce_rval_base(rval, rhs.ty.base, lhs.ty.base);

        // Fast path for direct stack scalar locals.
        if let HirExprKind::Local(lid) = &lhs.kind
            && let LocalRep::DirectScalar { slot, base } | LocalRep::ByValParam { slot, base, .. } =
                self.local_reps[lid.0 as usize]
            && let RVal::Scalar(v) = rval
        {
            let (_, sk, _, _, _) = load_store_for_scalar_on(base, self.m.target);
            self.b.store_local(slot, v, sk);
            return;
        }

        if lhs.ty.base.is_character() {
            // Handle deferred-length `CHARACTER(LEN=:), ALLOCATABLE` assignment safely
            // (allocate and copy before freeing old buffer so `s = trim(s)` / `s = s(2:4)` never UAFs).
            if matches!(lhs.ty.base, BaseType::Character(CharLen::Deferred))
                && self.is_expr_allocatable(lhs)
                && let RVal::Char { ptr: sp, len: sl } = rval
            {
                let dslot_ptr = self.eval_slot_addr(lhs);
                let old_p = self.b.load(dslot_ptr, LoadKind::I64);
                let len_p = self.b.binop_imm(BinOp::Add, dslot_ptr, 8);
                let old_len = self.b.load(len_p, LoadKind::I64);
                let sl_c = self.clamp_min_i64(sl, 0);
                let has_old = self.b.binop_imm(BinOp::Ne, old_p, 0);
                let eq_len = self.b.binop(BinOp::Eq, old_len, sl_c);
                let reuse = self.b.binop(BinOp::And, has_old, eq_len);
                let reuse_bb = self.b.new_block();
                let realloc_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                let cp_pc = ensure_str_copy(self.m);
                self.b.branch_nonzero(reuse, reuse_bb, realloc_bb);
                self.b.switch_to(reuse_bb);
                self.b.call(
                    cp_pc,
                    alloc::vec![old_p, sl_c, sp, sl_c],
                    4,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                self.b.jmp(done_bb);
                self.b.switch_to(realloc_bb);
                let sz = self.b.binop_imm(BinOp::Add, sl_c, 1);
                let new_p = self.emit_malloc(sz);
                self.b.call(
                    cp_pc,
                    alloc::vec![new_p, sl_c, sp, sl_c],
                    4,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                self.emit_free(old_p);
                self.b.store(dslot_ptr, new_p, StoreKind::I64);
                self.b.store(len_p, sl_c, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                return;
            }
            if self.is_expr_allocatable(lhs) {
                let dl = match lhs.ty.base {
                    BaseType::Character(CharLen::Const(n)) => self.b.imm(n as i64),
                    _ => match &lhs.kind {
                        HirExprKind::Local(lid) => self.eval_local_char_len(*lid),
                        _ => self.b.imm(1),
                    },
                };
                let alloc_sz = self.clamp_min_i64(dl, 1);
                let dp = self.ensure_scalar_alloc_ptr(lhs, alloc_sz);
                self.store_rval_to_ptr(dp, &rval, lhs.ty.base, Some(dl));
                return;
            }
            let RVal::Char { ptr: dp, len: dl } = self.eval_expr(lhs) else {
                return;
            };
            self.store_rval_to_ptr(dp, &rval, lhs.ty.base, Some(dl));
            return;
        }

        // F2003 auto-allocation on assignment to an unallocated scalar ALLOCATABLE.
        if self.is_expr_allocatable(lhs) && lhs.ty.base != BaseType::Procedure {
            let sz = self
                .b
                .imm(self.m.hir.types.base_size_of(lhs.ty.base).max(8) as i64);
            let dst = self.ensure_scalar_alloc_ptr(lhs, sz);
            self.store_rval_to_ptr(dst, &rval, lhs.ty.base, None);
            self.emit_cleanup_scalar_rval(&rval);
            return;
        }

        let dst = self.eval_lvalue_ptr(lhs);
        self.store_rval_to_ptr(dst, &rval, lhs.ty.base, None);
        self.emit_cleanup_scalar_rval(&rval);
    }

    pub(super) fn ensure_alloc_ptr_at_slot(&mut self, slot_ptr: ValueId, sz: ValueId) -> ValueId {
        let cur_p = self.b.load(slot_ptr, LoadKind::I64);
        let p_slot = self.b.alloc_synthetic_local();
        self.b.store_local(p_slot, cur_p, StoreKind::I64);
        let need_alloc = self.b.binop_imm(BinOp::Eq, cur_p, 0);
        let alloc_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(need_alloc, alloc_bb, done_bb);
        self.b.switch_to(alloc_bb);
        let mem = self.emit_calloc(sz);
        self.b.store(slot_ptr, mem, StoreKind::I64);
        self.b.store_local(p_slot, mem, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(p_slot, LoadKind::I64)
    }

    pub(super) fn ensure_scalar_alloc_ptr(&mut self, lhs: &HirExpr, sz: ValueId) -> ValueId {
        let slot_ptr = self.eval_slot_addr(lhs);
        self.ensure_alloc_ptr_at_slot(slot_ptr, sz)
    }

    pub(super) fn snapshot_scalar_rval(&mut self, rv: RVal) -> (RVal, ScalarSnapClean) {
        match rv {
            RVal::Char { ptr, len } => {
                let out_p_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(out_p_s, z, StoreKind::I64);
                let cp_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(ptr, cp_bb, done_bb);
                self.b.switch_to(cp_bb);
                let cl = self.clamp_min_i64(len, 0);
                let alloc_sz = self.clamp_min_i64(cl, 1);
                let tmp = self.emit_malloc(alloc_sz);
                self.emit_guarded_memcpy(tmp, ptr, cl);
                self.b.store_local(out_p_s, tmp, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                let snapped = self.b.load_local(out_p_s, LoadKind::I64);
                (
                    RVal::Char { ptr: snapped, len },
                    ScalarSnapClean::HeapBuf(snapped),
                )
            }
            RVal::Aggregate {
                ptr,
                derived_id,
                owned,
            } => {
                if owned {
                    let clean = if self.m.hir.types.derived_has_allocatable(derived_id) {
                        ScalarSnapClean::DerivedAlloc(ptr, derived_id)
                    } else {
                        ScalarSnapClean::None
                    };
                    (
                        RVal::Aggregate {
                            ptr,
                            derived_id,
                            owned: false,
                        },
                        clean,
                    )
                } else {
                    let dt = &self.m.hir.types.derived[derived_id.0 as usize];
                    let sz = dt.size.max(1) as i64;
                    let al = dt.align.max(1) as i64;
                    let slot = self.b.alloc_synthetic_struct(sz, al);
                    let tmp = self.b.local_addr(slot);
                    self.b.mcpy(tmp, ptr, sz, al as u32);
                    let clean = if self.m.hir.types.derived_has_allocatable(derived_id) {
                        self.emit_clone_derived_allocatables(tmp, ptr, derived_id, 0);
                        ScalarSnapClean::DerivedAlloc(tmp, derived_id)
                    } else {
                        ScalarSnapClean::None
                    };
                    (
                        RVal::Aggregate {
                            ptr: tmp,
                            derived_id,
                            owned: false,
                        },
                        clean,
                    )
                }
            }
            other => (other, ScalarSnapClean::None),
        }
    }

    pub(super) fn cleanup_scalar_snap(&mut self, clean: ScalarSnapClean) {
        match clean {
            ScalarSnapClean::None => {}
            ScalarSnapClean::HeapBuf(ob) => self.emit_free(ob),
            ScalarSnapClean::DerivedAlloc(ptr, did) => {
                self.emit_dealloc_derived_components(ptr, did, 0);
            }
        }
    }

    pub(super) fn lower_vector_lhs_assign(
        &mut self,
        vm: &VecSubMatch<'_>,
        lbase: BaseType,
        rhs: &HirExpr,
    ) {
        if rhs.ty.is_scalar() {
            let rval = self.eval_expr(rhs);
            let rval = self.coerce_rval_base(rval, rhs.ty.base, lbase);
            let (rval, rval_clean) = self.snapshot_scalar_rval(rval);
            let Some(sec) = self.prepare_vector_section(vm, true) else {
                self.cleanup_scalar_snap(rval_clean);
                return;
            };
            let l_esz = sec.esz;
            self.emit_vector_section_loop(&sec.dims, sec.base_ptr, |this, elem_ptr| {
                this.store_rval_to_ptr(elem_ptr, &rval, lbase, Some(l_esz));
            });
            self.free_vector_section(sec);
            self.cleanup_scalar_snap(rval_clean);
            return;
        }
        let RVal::Array {
            desc_ptr: rdesc,
            owned_buf: rown,
        } = self.eval_expr(rhs)
        else {
            return;
        };
        let rbase = rhs.ty.base;
        let (src_desc, tmp_buf) = if let Some(ob) = rown {
            (rdesc, ob)
        } else {
            self.clone_array_to_temp(rdesc, rhs.ty.rank(), rbase)
        };
        if let Some(sec) = self.prepare_vector_section(vm, true) {
            self.emit_scatter_desc_to_vector_section(sec, src_desc, rbase, lbase, None);
        }
        self.emit_free_array_temp(src_desc, tmp_buf, &rhs.ty);
    }

    pub(super) fn build_reallocated_desc(
        &mut self,
        lhs: &HirExpr,
        lhs_desc: ValueId,
        rdesc: ValueId,
        rbase: BaseType,
        rhs_is_call: bool,
    ) -> ValueId {
        let rank = lhs.ty.rank();
        let lbase = lhs.ty.base;
        let r_esz = self.load_desc_elem_size(rdesc);
        let esz_v = if matches!(lbase, BaseType::Character(CharLen::Deferred)) {
            r_esz
        } else if matches!(
            lbase,
            BaseType::Character(CharLen::Dynamic | CharLen::Assumed)
        ) {
            match &lhs.kind {
                HirExprKind::Local(lid) => self.eval_local_char_len(*lid),
                _ => self.load_desc_elem_size(lhs_desc),
            }
        } else if let BaseType::Character(CharLen::Const(n)) = lbase {
            self.b.imm(n as i64)
        } else {
            self.b.imm(self.elem_size_bytes(lbase))
        };

        // ISO F2003 7.2.1.3: preserve lower bounds only when allocated with matching shape
        // and (for deferred-length character) matching character length.
        let old_base = self.b.load(lhs_desc, LoadKind::I64);
        let mut same_shape = self.b.binop_imm(BinOp::Ne, old_base, 0);
        if matches!(lbase, BaseType::Character(CharLen::Deferred)) {
            let old_esz = self.load_desc_elem_size(lhs_desc);
            let eq_len = self.b.binop(BinOp::Eq, old_esz, esz_v);
            same_shape = self.b.binop(BinOp::And, same_shape, eq_len);
        }
        let mut rhs_los = Vec::with_capacity(rank);
        let mut rhs_exs = Vec::with_capacity(rank);
        let mut old_los = Vec::with_capacity(rank);
        for d in 0..rank {
            let rlo = if rhs_is_call {
                self.b.imm(1)
            } else {
                self.desc_load_i64(rdesc, desc_dim_lower_off(d))
            };
            let rex = self.desc_load_i64(rdesc, desc_dim_extent_off(d));
            let olo = self.desc_load_i64(lhs_desc, desc_dim_lower_off(d));
            let oex = self.desc_load_i64(lhs_desc, desc_dim_extent_off(d));
            let eq = self.b.binop(BinOp::Eq, oex, rex);
            same_shape = self.b.binop(BinOp::And, same_shape, eq);
            rhs_los.push(rlo);
            rhs_exs.push(rex);
            old_los.push(olo);
        }
        let lo_slots: Vec<i64> = (0..rank).map(|_| self.b.alloc_synthetic_local()).collect();
        let keep_bb = self.b.new_block();
        let take_bb = self.b.new_block();
        let build_bb = self.b.new_block();
        self.b.branch_nonzero(same_shape, keep_bb, take_bb);
        self.b.switch_to(keep_bb);
        for d in 0..rank {
            self.b.store_local(lo_slots[d], old_los[d], StoreKind::I64);
        }
        self.b.jmp(build_bb);
        self.b.switch_to(take_bb);
        for d in 0..rank {
            self.b.store_local(lo_slots[d], rhs_los[d], StoreKind::I64);
        }
        self.b.jmp(build_bb);
        self.b.switch_to(build_bb);

        // The new descriptor and the copy of the right side precede freeing the
        // old buffer, so `a = a(2:4)` and `a = a + 1` read it before it is freed.
        let dsz = desc_size_bytes(rank) as i64;
        let new_slot = self.b.alloc_synthetic_struct(dsz, 8);
        let new_desc = self.b.local_addr(new_slot);
        let dims: Vec<(ValueId, ValueId)> = (0..rank)
            .map(|d| (self.b.load_local(lo_slots[d], LoadKind::I64), rhs_exs[d]))
            .collect();
        let total_elems = self.init_contiguous_desc(new_desc, None, esz_v, &dims);
        let nbytes = self.b.binop(BinOp::Mul, total_elems, esz_v);
        let new_buf = if self.m.hir.types.type_has_allocatable(&lhs.ty) {
            self.emit_calloc(nbytes)
        } else {
            self.emit_malloc(nbytes)
        };
        self.b.store(new_desc, new_buf, StoreKind::I64);

        self.emit_array_zip2(new_desc, rdesc, rank, |this, lptr, rptr| {
            let rv = this.load_rval_from_ptr(rptr, rbase, Some(r_esz));
            let rv = this.coerce_rval_base(rv, rbase, lbase);
            this.store_rval_to_ptr(lptr, &rv, lbase, Some(esz_v));
        });
        new_desc
    }

    pub(super) fn commit_reallocated_desc(
        &mut self,
        lhs_desc: ValueId,
        new_desc: ValueId,
        lhs_ty: &FType,
    ) {
        let rank = lhs_ty.rank();
        let dsz = desc_size_bytes(rank) as i64;
        let old_base = self.b.load(lhs_desc, LoadKind::I64);
        let old_esz = self.load_desc_elem_size(lhs_desc);
        let new_esz = self.load_desc_elem_size(new_desc);
        let mut same_shape = self.b.binop_imm(BinOp::Ne, old_base, 0);
        let eq_esz = self.b.binop(BinOp::Eq, old_esz, new_esz);
        same_shape = self.b.binop(BinOp::And, same_shape, eq_esz);
        let mut total_elems = self.b.imm(1);
        for d in 0..rank {
            let oex = self.desc_load_i64(lhs_desc, desc_dim_extent_off(d));
            let nex = self.desc_load_i64(new_desc, desc_dim_extent_off(d));
            let eq = self.b.binop(BinOp::Eq, oex, nex);
            same_shape = self.b.binop(BinOp::And, same_shape, eq);
            total_elems = self.b.binop(BinOp::Mul, total_elems, nex);
        }
        let reuse_bb = self.b.new_block();
        let replace_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(same_shape, reuse_bb, replace_bb);

        self.b.switch_to(reuse_bb);
        if let BaseType::Derived(did) = lhs_ty.base
            && self.m.hir.types.derived_has_allocatable(did)
        {
            self.emit_array_foreach(lhs_desc, rank, |this, elem_p| {
                this.emit_dealloc_derived_components(elem_p, did, 0);
            });
        }
        let new_buf = self.b.load(new_desc, LoadKind::I64);
        let total_bytes = self.b.binop(BinOp::Mul, total_elems, new_esz);
        self.emit_guarded_memcpy(old_base, new_buf, total_bytes);
        self.emit_free(new_buf);
        self.b.jmp(done_bb);

        self.b.switch_to(replace_bb);
        self.emit_dealloc_slot_and_free(lhs_desc, lhs_ty, false);
        self.b.mcpy(lhs_desc, new_desc, dsz, 8);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
    }

    pub(super) fn unwrap_outer_assign_cast(rhs: &HirExpr, lhs_base: BaseType) -> &HirExpr {
        match &rhs.kind {
            HirExprKind::Cast {
                expr: inner,
                target_base,
            } if *target_base == lhs_base => inner.as_ref(),
            _ => rhs,
        }
    }

    pub(super) fn maybe_auto_alloc_lhs(&mut self, lhs: &HirExpr, rhs: &HirExpr) {
        let eff_rhs = Self::unwrap_outer_assign_cast(rhs, lhs.ty.base);
        let RVal::Array {
            desc_ptr: rdesc,
            owned_buf: rown,
        } = self.eval_expr(eff_rhs)
        else {
            return;
        };
        let lhs_desc = self.eval_slot_addr(lhs);
        let new_desc = self.build_reallocated_desc(
            lhs,
            lhs_desc,
            rdesc,
            eff_rhs.ty.base,
            matches!(eff_rhs.kind, HirExprKind::Call { .. }),
        );
        self.commit_reallocated_desc(lhs_desc, new_desc, &lhs.ty);
        if let Some(ob) = rown {
            self.emit_free_array_temp(rdesc, ob, &eff_rhs.ty);
        }
    }

    pub(crate) fn store_pointer_target(
        &mut self,
        dst: ValueId,
        ty: &FType,
        rhs: &HirExpr,
        zero_on_null: bool,
    ) {
        let is_null = matches!(rhs.kind, HirExprKind::Const(ConstVal::Null))
            || matches!(
                rhs.kind,
                HirExprKind::IntrinsicCall {
                    kind: IntrinsicFnKind::Null,
                    ..
                }
            );
        if is_null && !zero_on_null {
            return;
        }
        if ty.is_array() {
            let dsz = desc_size_bytes(ty.rank()) as i64;
            if is_null {
                self.b.mzero(dst, dsz, 8);
            } else if let RVal::Array { desc_ptr, .. } = self.eval_expr(rhs) {
                self.b.mcpy(dst, desc_ptr, dsz, 8);
            } else if zero_on_null {
                self.b.mzero(dst, dsz, 8);
            }
        } else if matches!(ty.base, BaseType::Character(CharLen::Deferred)) {
            if is_null {
                self.b.mzero(dst, 16, 8);
            } else if let RVal::Char { ptr, len } = self.eval_expr(rhs) {
                self.b.store(dst, ptr, StoreKind::I64);
                let lp = self.b.binop_imm(BinOp::Add, dst, 8);
                self.b.store(lp, len, StoreKind::I64);
            } else if zero_on_null {
                self.b.mzero(dst, 16, 8);
            }
        } else if ty.base == BaseType::Procedure {
            let target_addr = if is_null {
                self.b.imm(0)
            } else {
                match self.eval_expr(rhs) {
                    RVal::ProcPtr(v) | RVal::Scalar(v) => v,
                    _ => self.b.imm(0),
                }
            };
            self.b.store(dst, target_addr, StoreKind::I64);
        } else {
            let target_addr = if is_null {
                self.b.imm(0)
            } else {
                self.eval_lvalue_ptr(rhs)
            };
            self.b.store(dst, target_addr, StoreKind::I64);
        }
    }

    pub(super) fn lower_pointer_assign(&mut self, lhs: &HirExpr, rhs: &HirExpr) {
        let lhs_ptr = self.eval_slot_addr(lhs);
        self.store_pointer_target(lhs_ptr, &lhs.ty, rhs, true);
    }

    pub(super) fn lower_allocate(
        &mut self,
        char_len: Option<&HirExpr>,
        objects: &[HirAllocObj],
        stat: Option<&HirExpr>,
        source: Option<&HirExpr>,
        mold: Option<&HirExpr>,
    ) {
        let alloc_char_len = char_len.map(|e| {
            let raw = self.eval_scalar_i64(e);
            self.clamp_min_i64(raw, 0)
        });
        let tmpl_expr = source.or(mold);
        let tmpl_is_call = tmpl_expr.is_some_and(|te| matches!(te.kind, HirExprKind::Call { .. }));
        let copy_from_source = source.is_some();
        let mut tmpl_eval = tmpl_expr.and_then(|te| {
            if copy_from_source
                || te.ty.is_array()
                || matches!(
                    te.ty.base,
                    BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
                )
            {
                Some((self.eval_expr(te), te.ty.clone()))
            } else if let BaseType::Character(CharLen::Const(n)) = te.ty.base {
                Some((
                    RVal::Char {
                        ptr: self.b.imm(0),
                        len: self.b.imm(n as i64),
                    },
                    te.ty.clone(),
                ))
            } else {
                None
            }
        });
        if let Some((
            RVal::Array {
                desc_ptr,
                owned_buf: None,
            },
            tty,
        )) = &mut tmpl_eval
        {
            let dsz = desc_size_bytes(tty.rank()) as i64;
            let snap_s = self.b.alloc_synthetic_struct(dsz, 8);
            let snap_d = self.b.local_addr(snap_s);
            self.b.mcpy(snap_d, *desc_ptr, dsz, 8);
            *desc_ptr = snap_d;
        }
        let mut tmpl_own_to_free = None;
        if let Some((
            RVal::Array {
                desc_ptr,
                owned_buf: Some(ob),
            },
            tty,
        )) = &tmpl_eval
        {
            tmpl_own_to_free = Some((*desc_ptr, *ob, tty.clone()));
        }

        let stat_s = stat.map(|_| {
            let s = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(s, z, StoreKind::I64);
            s
        });

        for obj in objects {
            let lhs_ptr = self.eval_slot_addr(&obj.target);
            let skip_alloc_bb = if let Some(ss) = stat_s
                && self.is_expr_allocatable(&obj.target)
            {
                let cur_p = self.b.load(lhs_ptr, LoadKind::I64);
                let already_bb = self.b.new_block();
                let do_bb = self.b.new_block();
                let next_bb = self.b.new_block();
                self.b.branch_nonzero(cur_p, already_bb, do_bb);
                self.b.switch_to(already_bb);
                let one = self.b.imm(1);
                self.b.store_local(ss, one, StoreKind::I64);
                self.b.jmp(next_bb);
                self.b.switch_to(do_bb);
                Some(next_bb)
            } else {
                None
            };
            if obj.target.ty.is_array() {
                let rank = obj.target.ty.rank();
                let lbase = obj.target.ty.base;
                let esz_v = if matches!(lbase, BaseType::Character(CharLen::Deferred)) {
                    if let Some(cl) = alloc_char_len {
                        cl
                    } else {
                        match &tmpl_eval {
                            Some((RVal::Array { desc_ptr, .. }, _)) => {
                                if let Some(te) = tmpl_expr {
                                    self.eval_descriptor_actual_char_len(te, Some(*desc_ptr), None)
                                } else {
                                    self.load_desc_elem_size(*desc_ptr)
                                }
                            }
                            Some((RVal::Char { len, .. }, _)) => *len,
                            _ => match &obj.target.kind {
                                HirExprKind::Local(lid) => self.eval_local_char_len(*lid),
                                _ => self.b.imm(1),
                            },
                        }
                    }
                } else if matches!(
                    lbase,
                    BaseType::Character(CharLen::Dynamic | CharLen::Assumed)
                ) {
                    if let Some(cl) = alloc_char_len {
                        cl
                    } else {
                        match &obj.target.kind {
                            HirExprKind::Local(lid) => self.eval_local_char_len(*lid),
                            _ => self.b.imm(1),
                        }
                    }
                } else {
                    self.b.imm(self.elem_size_bytes(lbase))
                };

                let mut dims = Vec::with_capacity(rank);
                if obj.bounds.is_empty()
                    && let Some((
                        RVal::Array {
                            desc_ptr: tdesc, ..
                        },
                        _,
                    )) = &tmpl_eval
                {
                    let one = self.b.imm(1);
                    for d in 0..rank {
                        let lo = if tmpl_is_call {
                            one
                        } else {
                            self.desc_load_i64(*tdesc, desc_dim_lower_off(d))
                        };
                        dims.push((lo, self.desc_load_i64(*tdesc, desc_dim_extent_off(d))));
                    }
                } else {
                    for d in 0..rank {
                        let (lo, ex) = if let Some(b_spec) = obj.bounds.get(d) {
                            let lo_v = self.eval_scalar_i64(&b_spec.lower);
                            let hi_v = b_spec
                                .upper
                                .as_ref()
                                .map(|u| self.eval_scalar_i64(u))
                                .unwrap_or(lo_v);
                            let diff = self.b.binop(BinOp::Sub, hi_v, lo_v);
                            let raw_ex = self.b.binop_imm(BinOp::Add, diff, 1);
                            (lo_v, self.clamp_min_i64(raw_ex, 0))
                        } else {
                            (self.b.imm(1), self.b.imm(0))
                        };
                        dims.push((lo, ex));
                    }
                }

                let total = self.init_contiguous_desc(lhs_ptr, None, esz_v, &dims);
                let nbytes = self.b.binop(BinOp::Mul, total, esz_v);
                let mem = self.emit_calloc(nbytes);
                let fail_bb = self.b.new_block();
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(mem, ok_bb, fail_bb);
                self.b.switch_to(fail_bb);
                let dsz = desc_size_bytes(rank) as i64;
                self.b.mzero(lhs_ptr, dsz, 8);
                if let Some(ss) = stat_s {
                    let one = self.b.imm(1);
                    self.b.store_local(ss, one, StoreKind::I64);
                }
                self.b.jmp(done_bb);
                self.b.switch_to(ok_bb);
                self.b.store(lhs_ptr, mem, StoreKind::I64);

                if copy_from_source && let Some((ref trv, ref tty)) = tmpl_eval {
                    match trv {
                        RVal::Array {
                            desc_ptr: tdesc, ..
                        } => {
                            let tbase = tty.base;
                            let t_esz = self.load_desc_elem_size(*tdesc);
                            self.emit_array_zip2(lhs_ptr, *tdesc, rank, |this, lptr, rptr| {
                                let rv = this.load_rval_from_ptr(rptr, tbase, Some(t_esz));
                                let rv = this.coerce_rval_base(rv, tbase, lbase);
                                this.store_rval_to_ptr(lptr, &rv, lbase, Some(esz_v));
                            });
                        }
                        scalar_rv => {
                            let coerced = self.coerce_rval_base(scalar_rv.clone(), tty.base, lbase);
                            self.emit_array_foreach(lhs_ptr, rank, |this, lptr| {
                                this.store_rval_to_ptr(lptr, &coerced, lbase, Some(esz_v));
                            });
                        }
                    }
                } else if let BaseType::Derived(did) = lbase
                    && let Some(def_cv) = default_const_for_type(
                        &FType::scalar(BaseType::Derived(did)),
                        &self.m.hir.types,
                    )
                {
                    let def_ty = FType::scalar(BaseType::Derived(did));
                    let def_rv = self.eval_const_rval(&def_cv, &def_ty);
                    self.emit_array_foreach(lhs_ptr, rank, |this, lptr| {
                        this.store_rval_to_ptr(lptr, &def_rv, lbase, None);
                    });
                }
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            } else if matches!(obj.target.ty.base, BaseType::Character(CharLen::Deferred)) {
                let (src_ptr, src_len, len) = match (&alloc_char_len, &tmpl_eval) {
                    (Some(cl), Some((RVal::Char { ptr, len: sl }, _))) => (Some(*ptr), *sl, *cl),
                    (Some(cl), _) => (None, self.b.imm(0), *cl),
                    (None, Some((RVal::Char { ptr, len: sl }, _))) => (Some(*ptr), *sl, *sl),
                    (None, _) => (None, self.b.imm(0), self.b.imm(0)),
                };
                let sz = self.b.binop_imm(BinOp::Add, len, 1);
                let mem = self.emit_calloc(sz);
                let fail_bb = self.b.new_block();
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(mem, ok_bb, fail_bb);
                self.b.switch_to(fail_bb);
                if let Some(ss) = stat_s {
                    let one = self.b.imm(1);
                    self.b.store_local(ss, one, StoreKind::I64);
                }
                self.b.jmp(done_bb);
                self.b.switch_to(ok_bb);
                if copy_from_source && let Some(sp) = src_ptr {
                    let cp_pc = ensure_str_copy(self.m);
                    self.b.call(
                        cp_pc,
                        alloc::vec![mem, len, sp, src_len],
                        4,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                }
                self.b.store(lhs_ptr, mem, StoreKind::I64);
                let len_p = self.b.binop_imm(BinOp::Add, lhs_ptr, 8);
                self.b.store(len_p, len, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            } else if obj.target.ty.base.is_character() {
                let dl = match obj.target.ty.base {
                    BaseType::Character(CharLen::Const(n)) => self.b.imm(n as i64),
                    _ => {
                        if let Some(cl) = alloc_char_len {
                            cl
                        } else if let HirExprKind::Local(lid) = &obj.target.kind {
                            self.eval_local_char_len(*lid)
                        } else {
                            self.b.imm(1)
                        }
                    }
                };
                let alloc_sz = self.clamp_min_i64(dl, 1);
                let mem = self.emit_calloc(alloc_sz);
                let fail_bb = self.b.new_block();
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(mem, ok_bb, fail_bb);
                self.b.switch_to(fail_bb);
                if let Some(ss) = stat_s {
                    let one = self.b.imm(1);
                    self.b.store_local(ss, one, StoreKind::I64);
                }
                self.b.jmp(done_bb);
                self.b.switch_to(ok_bb);
                self.b.store(lhs_ptr, mem, StoreKind::I64);
                if copy_from_source && let Some((ref trv, ref tty)) = tmpl_eval {
                    let coerced = self.coerce_rval_base(trv.clone(), tty.base, obj.target.ty.base);
                    self.store_rval_to_ptr(mem, &coerced, obj.target.ty.base, Some(dl));
                }
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            } else {
                let sz = self.m.hir.types.base_size_of(obj.target.ty.base).max(8) as i64;
                let sz_v = self.b.imm(sz);
                // The stores to a small object take the place of most of the
                // zeros, which `calloc` would write.
                let is_small = sz <= SMALL_OBJECT;
                let mem = if is_small {
                    self.emit_malloc(sz_v)
                } else {
                    self.emit_calloc(sz_v)
                };
                let fail_bb = self.b.new_block();
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(mem, ok_bb, fail_bb);
                self.b.switch_to(fail_bb);
                if let Some(ss) = stat_s {
                    let one = self.b.imm(1);
                    self.b.store_local(ss, one, StoreKind::I64);
                }
                self.b.jmp(done_bb);
                self.b.switch_to(ok_bb);
                if is_small {
                    self.b.mzero(mem, sz, 8);
                }
                self.b.store(lhs_ptr, mem, StoreKind::I64);
                if copy_from_source && let Some((ref trv, ref tty)) = tmpl_eval {
                    let coerced = self.coerce_rval_base(trv.clone(), tty.base, obj.target.ty.base);
                    self.store_rval_to_ptr(mem, &coerced, obj.target.ty.base, None);
                } else if let BaseType::Derived(did) = obj.target.ty.base
                    && let Some(def_cv) = default_const_for_type(
                        &FType::scalar(BaseType::Derived(did)),
                        &self.m.hir.types,
                    )
                {
                    let def_ty = FType::scalar(BaseType::Derived(did));
                    let def_rv = self.eval_const_rval(&def_cv, &def_ty);
                    self.store_rval_to_ptr(mem, &def_rv, obj.target.ty.base, None);
                }
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
            if let Some(next_bb) = skip_alloc_bb {
                self.b.jmp(next_bb);
                self.b.switch_to(next_bb);
            }
        }
        if let Some((desc, ob, tty)) = tmpl_own_to_free {
            self.emit_free_array_temp(desc, ob, &tty);
        }
        if let Some((ref trv, _)) = tmpl_eval {
            self.emit_cleanup_scalar_rval(trv);
        }
        if let Some(st) = stat {
            let sp = self.eval_lvalue_ptr(st);
            let sv = self.b.load_local(stat_s.expect("stat_s"), LoadKind::I64);
            let (_, sk, _, _, _) = load_store_for_scalar(st.ty.base);
            self.b.store(sp, sv, sk);
        }
    }

    pub(super) fn emit_dealloc_slot_and_free(
        &mut self,
        slot_p: ValueId,
        ty: &FType,
        zero_slot: bool,
    ) {
        let base = self.b.load(slot_p, LoadKind::I64);
        if let BaseType::Derived(did) = ty.base
            && self.m.hir.types.derived_has_allocatable(did)
        {
            let nonnull = self.b.binop_imm(BinOp::Ne, base, 0);
            let cl_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(nonnull, cl_bb, done_bb);
            self.b.switch_to(cl_bb);
            if ty.is_array() {
                self.emit_array_foreach(slot_p, ty.rank(), |this, elem_p| {
                    this.emit_dealloc_derived_components(elem_p, did, 0);
                });
            } else {
                self.emit_dealloc_derived_components(base, did, 0);
            }
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
        }
        self.emit_free(base);
        if zero_slot {
            if ty.is_array() {
                let dsz = desc_size_bytes(ty.rank()) as i64;
                self.b.mzero(slot_p, dsz, 8);
            } else if matches!(ty.base, BaseType::Character(CharLen::Deferred)) {
                self.b.mzero(slot_p, 16, 8);
            } else {
                let z = self.b.imm(0);
                self.b.store(slot_p, z, StoreKind::I64);
            }
        }
    }

    pub(super) fn lower_deallocate(&mut self, objects: &[HirExpr], stat: Option<&HirExpr>) {
        let stat_s = stat.map(|_| {
            let s = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(s, z, StoreKind::I64);
            s
        });
        for obj in objects {
            let ptr_loc = self.eval_slot_addr(obj);
            if let Some(ss) = stat_s {
                let cur_p = self.b.load(ptr_loc, LoadKind::I64);
                let free_bb = self.b.new_block();
                let err_bb = self.b.new_block();
                let next_bb = self.b.new_block();
                self.b.branch_nonzero(cur_p, free_bb, err_bb);
                self.b.switch_to(err_bb);
                let one = self.b.imm(1);
                self.b.store_local(ss, one, StoreKind::I64);
                self.b.jmp(next_bb);
                self.b.switch_to(free_bb);
                self.emit_dealloc_slot_and_free(ptr_loc, &obj.ty, true);
                self.b.jmp(next_bb);
                self.b.switch_to(next_bb);
            } else {
                self.emit_dealloc_slot_and_free(ptr_loc, &obj.ty, true);
            }
        }
        if let Some(st) = stat {
            let sp = self.eval_lvalue_ptr(st);
            let sv = self.b.load_local(stat_s.expect("stat_s"), LoadKind::I64);
            let (_, sk, _, _, _) = load_store_for_scalar(st.ty.base);
            self.b.store(sp, sv, sk);
        }
    }
}

pub(super) enum ScalarSnapClean {
    None,
    HeapBuf(ValueId),
    DerivedAlloc(ValueId, DerivedId),
}
