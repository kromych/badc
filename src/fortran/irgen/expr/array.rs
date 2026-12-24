//! Fortran array descriptor construction, N-D strided loops, deep copy/cloning,
//! array sections, vector subscripts, and array constructors.

use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, LoadKind, StoreKind, ValueId};

use crate::fortran::ast::{BinaryOp, UnaryOp};
use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::super::load_store_for_scalar;
use super::super::stmt::{FuncIrGen, LocalRep};
use super::RVal;

impl<'a, 'm> FuncIrGen<'a, 'm> {
    /// Populate an already-allocated contiguous column-major descriptor at `dptr`.
    /// Returns the total element count.
    pub(crate) fn init_contiguous_desc(
        &mut self,
        dptr: ValueId,
        base_ptr: Option<ValueId>,
        esz: ValueId,
        dims: &[(ValueId, ValueId)],
    ) -> ValueId {
        if let Some(bp) = base_ptr {
            self.b.store(dptr, bp, StoreKind::I64);
        }
        let rank_v = self.b.imm(dims.len() as i64);
        self.desc_store_i64(dptr, DESC_OFF_ELEM_SIZE, esz);
        self.desc_store_i64(dptr, DESC_OFF_RANK, rank_v);
        let mut total = self.b.imm(1);
        let mut stride = esz;
        for (d, &(lo, ext)) in dims.iter().enumerate() {
            self.desc_store_i64(dptr, desc_dim_lower_off(d), lo);
            self.desc_store_i64(dptr, desc_dim_extent_off(d), ext);
            self.desc_store_i64(dptr, desc_dim_stride_off(d), stride);
            total = self.b.binop(BinOp::Mul, total, ext);
            stride = self.b.binop(BinOp::Mul, stride, ext);
        }
        total
    }

    pub(crate) fn alloc_contiguous_desc(
        &mut self,
        base_ptr: ValueId,
        esz: ValueId,
        dims: &[(ValueId, ValueId)],
    ) -> ValueId {
        let dslot = self
            .b
            .alloc_synthetic_struct(desc_size_bytes(dims.len().max(1)) as i64, 8);
        let dptr = self.b.local_addr(dslot);
        self.init_contiguous_desc(dptr, Some(base_ptr), esz, dims);
        dptr
    }

    pub(crate) fn alloc_static_contiguous_desc(
        &mut self,
        base_ptr: ValueId,
        esz: i64,
        dims: &[StaticDim],
    ) -> ValueId {
        let esz_v = self.b.imm(esz);
        let dim_vals: Vec<(ValueId, ValueId)> = dims
            .iter()
            .map(|sd| match sd {
                StaticDim::Const { lower, .. } => (
                    self.b.imm(*lower),
                    self.b.imm(sd.const_extent().unwrap_or(0)),
                ),
                _ => (self.b.imm(1), self.b.imm(0)),
            })
            .collect();
        self.alloc_contiguous_desc(base_ptr, esz_v, &dim_vals)
    }

    /// Element byte size: preserves `0` for `CHARACTER(LEN=0)`, clamps non-character types to `>= 1`.
    pub(crate) fn elem_size_bytes(&self, base: BaseType) -> i64 {
        let raw = self.m.hir.types.base_size_of(base);
        if base.is_character() {
            raw as i64
        } else {
            raw.max(1) as i64
        }
    }

    /// Build a stack Fortran array descriptor describing any local variable array.
    pub(crate) fn build_local_array_desc(&mut self, lid: LocalId) -> ValueId {
        let loc = &self.proc.locals[lid.0 as usize];
        if loc.ty.uses_descriptor() || loc.is_allocatable || loc.is_pointer {
            return self.eval_local_addr(lid);
        }
        if let LocalRep::HostCaptured { capture_idx } = self.local_reps[lid.0 as usize]
            && self.local_has_captured_desc(lid)
        {
            return self.load_host_captured_second_word(capture_idx);
        }
        let rank = loc.ty.rank();
        let base_ptr = self.eval_local_addr(lid);
        let esz = if loc.ty.base.is_character() {
            self.eval_local_char_len(lid)
        } else {
            self.b
                .imm(self.m.hir.types.base_size_of(loc.ty.base).max(1) as i64)
        };
        let dim_exprs = loc.dim_exprs.clone();
        let sdims = loc
            .ty
            .array
            .as_ref()
            .map(|a| a.dims.clone())
            .unwrap_or_default();
        let mut dims = Vec::with_capacity(rank);
        for d in 0..rank {
            let latched = self.local_dim_slots[lid.0 as usize].get(d).copied();
            let (lo, ext) = if let Some(sd @ StaticDim::Const { lower, .. }) = sdims.get(d) {
                (
                    self.b.imm(*lower),
                    self.b.imm(sd.const_extent().unwrap_or(0)),
                )
            } else if let Some((lo_s, ext_s)) = latched {
                let lv = self.b.load_local(lo_s, LoadKind::I64);
                let ex = ext_s
                    .map(|es| self.b.load_local(es, LoadKind::I64))
                    .unwrap_or_else(|| self.b.imm(0));
                (lv, ex)
            } else if let Some(de) = dim_exprs.get(d) {
                let lv = self.eval_scalar_i64(&de.lower);
                let ex = if let Some(up) = &de.upper {
                    let uv = self.eval_scalar_i64(up);
                    let df = self.b.binop(BinOp::Sub, uv, lv);
                    let raw_ex = self.b.binop_imm(BinOp::Add, df, 1);
                    self.clamp_min_i64(raw_ex, 0)
                } else {
                    self.b.imm(0)
                };
                (lv, ex)
            } else {
                (self.b.imm(1), self.b.imm(0))
            };
            dims.push((lo, ext));
        }
        self.alloc_contiguous_desc(base_ptr, esz, &dims)
    }

    pub(super) fn build_global_array_desc(&mut self, gid: GlobalId) -> ValueId {
        let g = &self.m.hir.globals[gid.0 as usize];
        let base_ptr = self.eval_global_addr(gid);
        if g.ty.uses_descriptor() || g.is_allocatable || g.is_pointer {
            return base_ptr;
        }
        let esz = self.elem_size_bytes(g.ty.base);
        let sdims =
            g.ty.array
                .as_ref()
                .map(|a| a.dims.clone())
                .unwrap_or_default();
        self.alloc_static_contiguous_desc(base_ptr, esz, &sdims)
    }

    /// Allocate a contiguous temporary array matching the shape of `like_desc` with explicit runtime
    /// element byte size `esz_v`. Returns `(new_desc_ptr, heap_buf_ptr)`.
    pub(crate) fn alloc_temp_array_like_esz(
        &mut self,
        like_desc: ValueId,
        rank: usize,
        esz_v: ValueId,
        zero: bool,
    ) -> (ValueId, ValueId) {
        let dslot = self
            .b
            .alloc_synthetic_struct(desc_size_bytes(rank) as i64, 8);
        let dptr = self.b.local_addr(dslot);
        let one = self.b.imm(1);
        let dims: Vec<(ValueId, ValueId)> = (0..rank)
            .map(|d| (one, self.desc_load_i64(like_desc, desc_dim_extent_off(d))))
            .collect();
        let total = self.init_contiguous_desc(dptr, None, esz_v, &dims);
        let nbytes = self.b.binop(BinOp::Mul, total, esz_v);
        let buf = if zero {
            self.emit_calloc(nbytes)
        } else {
            self.emit_malloc(nbytes)
        };
        self.b.store(dptr, buf, StoreKind::I64);
        (dptr, buf)
    }

    /// Allocate a contiguous temporary array matching the shape of `like_desc` with element type `base`.
    /// Returns `(new_desc_ptr, heap_buf_ptr)`.
    pub(crate) fn alloc_temp_array_like(
        &mut self,
        like_desc: ValueId,
        rank: usize,
        base: BaseType,
        zero: bool,
    ) -> (ValueId, ValueId) {
        let esz_v = if matches!(
            base,
            BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
        ) {
            self.load_desc_elem_size(like_desc)
        } else if let BaseType::Character(CharLen::Const(n)) = base {
            self.b.imm(n as i64)
        } else {
            self.b
                .imm(self.m.hir.types.base_size_of(base).max(1) as i64)
        };
        let need_zero = zero
            || matches!(
                base,
                BaseType::Derived(did) if self.m.hir.types.derived_has_allocatable(did)
            );
        self.alloc_temp_array_like_esz(like_desc, rank, esz_v, need_zero)
    }

    pub(crate) fn emit_dealloc_derived_components(
        &mut self,
        ptr: ValueId,
        did: DerivedId,
        depth: usize,
    ) {
        if depth >= 16 || !self.m.hir.types.derived_has_allocatable(did) {
            return;
        }
        let dt = self.m.hir.types.get_derived(did).clone();
        for f in &dt.fields {
            if f.is_pointer {
                continue;
            }
            let fptr = if f.offset == 0 {
                ptr
            } else {
                self.b.binop_imm(BinOp::Add, ptr, f.offset as i64)
            };
            if f.is_allocatable {
                let base = self.b.load(fptr, LoadKind::I64);
                let nonnull = self.b.binop_imm(BinOp::Ne, base, 0);
                let free_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(nonnull, free_bb, done_bb);
                self.b.switch_to(free_bb);
                if let BaseType::Derived(sub_did) = f.ty.base
                    && self.m.hir.types.derived_has_allocatable(sub_did)
                {
                    if f.ty.is_array() {
                        let rank = f.ty.rank();
                        self.emit_array_foreach(fptr, rank, |this, elem_p| {
                            this.emit_dealloc_derived_components(elem_p, sub_did, depth + 1);
                        });
                    } else {
                        self.emit_dealloc_derived_components(base, sub_did, depth + 1);
                    }
                }
                self.emit_free(base);
                if f.ty.is_array() {
                    let dsz = desc_size_bytes(f.ty.rank()) as i64;
                    self.b.mzero(fptr, dsz, 8);
                } else if matches!(f.ty.base, BaseType::Character(CharLen::Deferred)) {
                    self.b.mzero(fptr, 16, 8);
                } else {
                    let z = self.b.imm(0);
                    self.b.store(fptr, z, StoreKind::I64);
                }
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            } else if let BaseType::Derived(sub_did) = f.ty.base
                && self.m.hir.types.derived_has_allocatable(sub_did)
            {
                if let Some(arr) = &f.ty.array
                    && let Some(cnt) = arr.const_len()
                    && cnt > 0
                {
                    let esz = self.m.hir.types.base_size_of(f.ty.base).max(1) as i64;
                    self.emit_counted_stride_loop(cnt, esz, |this, off| {
                        let ep = this.b.binop(BinOp::Add, fptr, off);
                        this.emit_dealloc_derived_components(ep, sub_did, depth + 1);
                    });
                } else if f.ty.is_scalar() {
                    self.emit_dealloc_derived_components(fptr, sub_did, depth + 1);
                }
            }
        }
    }

    /// Allocate `nbytes` on the heap, zero-initializing when `base` contains `ALLOCATABLE` components.
    pub(crate) fn emit_alloc_buf(&mut self, nbytes: ValueId, base: BaseType) -> ValueId {
        if matches!(
            base,
            BaseType::Derived(did) if self.m.hir.types.derived_has_allocatable(did)
        ) {
            self.emit_calloc(nbytes)
        } else {
            self.emit_malloc(nbytes)
        }
    }

    /// Free a temporary array buffer, first deallocating any `ALLOCATABLE` derived components.
    pub(crate) fn emit_free_array_temp(
        &mut self,
        desc_ptr: ValueId,
        owned_buf: ValueId,
        ty: &FType,
    ) {
        self.emit_free_array_temp_raw(desc_ptr, owned_buf, ty.rank(), ty.base);
    }

    pub(crate) fn emit_free_array_temp_raw(
        &mut self,
        desc_ptr: ValueId,
        owned_buf: ValueId,
        rank: usize,
        base: BaseType,
    ) {
        if let BaseType::Derived(did) = base
            && self.m.hir.types.derived_has_allocatable(did)
        {
            let nz = self.b.binop_imm(BinOp::Ne, owned_buf, 0);
            let cl_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(nz, cl_bb, done_bb);
            self.b.switch_to(cl_bb);
            self.emit_array_foreach(desc_ptr, rank, |this, ep| {
                this.emit_dealloc_derived_components(ep, did, 0);
            });
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
        }
        self.emit_free(owned_buf);
    }

    /// Free a flat heap buffer holding `count` contiguous elements of `base`, deallocating any
    /// derived `ALLOCATABLE` components first.
    pub(crate) fn emit_free_flat_derived_buf(
        &mut self,
        buf: ValueId,
        count: ValueId,
        base: BaseType,
    ) {
        if let BaseType::Derived(did) = base
            && self.m.hir.types.derived_has_allocatable(did)
        {
            let esz = self.m.hir.types.base_size_of(base).max(1) as i64;
            let nz = self.b.binop_imm(BinOp::Ne, buf, 0);
            let cl_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(nz, cl_bb, done_bb);
            self.b.switch_to(cl_bb);
            let i_s = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(i_s, z, StoreKind::I64);
            let head = self.b.new_block();
            let body = self.b.new_block();
            self.b.jmp(head);
            self.b.switch_to(head);
            let iv = self.b.load_local(i_s, LoadKind::I64);
            let lt = self.b.binop(BinOp::Lt, iv, count);
            self.b.branch_nonzero(lt, body, done_bb);
            self.b.switch_to(body);
            let off = self.b.binop_imm(BinOp::Mul, iv, esz);
            let ep = self.b.binop(BinOp::Add, buf, off);
            self.emit_dealloc_derived_components(ep, did, 0);
            let ni = self.b.binop_imm(BinOp::Add, iv, 1);
            self.b.store_local(i_s, ni, StoreKind::I64);
            self.b.jmp(head);
            self.b.switch_to(done_bb);
        }
        self.emit_free(buf);
    }

    pub(super) fn emit_counted_stride_loop(
        &mut self,
        count: usize,
        stride: i64,
        mut body: impl FnMut(&mut Self, ValueId),
    ) {
        let i_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(i_s, z, StoreKind::I64);
        let head = self.b.new_block();
        let bbb = self.b.new_block();
        let exit = self.b.new_block();
        self.b.jmp(head);
        self.b.switch_to(head);
        let iv = self.b.load_local(i_s, LoadKind::I64);
        let lt = self.b.binop_imm(BinOp::Lt, iv, count as i64);
        self.b.branch_nonzero(lt, bbb, exit);
        self.b.switch_to(bbb);
        let off = self.b.binop_imm(BinOp::Mul, iv, stride);
        body(self, off);
        let ni = self.b.binop_imm(BinOp::Add, iv, 1);
        self.b.store_local(i_s, ni, StoreKind::I64);
        self.b.jmp(head);
        self.b.switch_to(exit);
    }

    /// Deep-copy derived value with `ALLOCATABLE` components: clone `src` into a temporary
    /// first so sub-component aliasing (`a = a%next`) never reads freed memory, then free
    /// `dst`'s prior allocatables and move the cloned value into `dst`.
    pub(crate) fn emit_deep_copy_derived(&mut self, dst: ValueId, src: ValueId, did: DerivedId) {
        let ne = self.b.binop(BinOp::Ne, dst, src);
        let work_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(ne, work_bb, done_bb);
        self.b.switch_to(work_bb);
        let dt = self.m.hir.types.get_derived(did);
        let sz = dt.size.max(1) as i64;
        let al = dt.align.max(1) as i64;
        let tmp_slot = self.b.alloc_synthetic_struct(sz, al);
        let tmp = self.b.local_addr(tmp_slot);
        self.b.mcpy(tmp, src, sz, al as u32);
        self.emit_clone_derived_allocatables(tmp, src, did, 0);
        self.emit_dealloc_derived_components(dst, did, 0);
        self.b.mcpy(dst, tmp, sz, al as u32);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    pub(crate) fn emit_clone_derived_allocatables(
        &mut self,
        dst: ValueId,
        src: ValueId,
        did: DerivedId,
        depth: usize,
    ) {
        if depth >= 16 || !self.m.hir.types.derived_has_allocatable(did) {
            return;
        }
        let dt = self.m.hir.types.get_derived(did).clone();
        for f in &dt.fields {
            if f.is_pointer {
                continue;
            }
            let f_dst = if f.offset == 0 {
                dst
            } else {
                self.b.binop_imm(BinOp::Add, dst, f.offset as i64)
            };
            let f_src = if f.offset == 0 {
                src
            } else {
                self.b.binop_imm(BinOp::Add, src, f.offset as i64)
            };
            if f.is_allocatable {
                let sptr = self.b.load(f_src, LoadKind::I64);
                let nonnull = self.b.binop_imm(BinOp::Ne, sptr, 0);
                let clone_bb = self.b.new_block();
                let next_bb = self.b.new_block();
                self.b.branch_nonzero(nonnull, clone_bb, next_bb);
                self.b.switch_to(clone_bb);
                if f.ty.is_array() {
                    let rank = f.ty.rank();
                    let esz = self.load_desc_elem_size(f_src);
                    let dims: Vec<(ValueId, ValueId)> = (0..rank)
                        .map(|d| {
                            (
                                self.desc_load_i64(f_src, desc_dim_lower_off(d)),
                                self.desc_load_i64(f_src, desc_dim_extent_off(d)),
                            )
                        })
                        .collect();
                    let total = self.init_contiguous_desc(f_dst, None, esz, &dims);
                    let nbytes = self.b.binop(BinOp::Mul, total, esz);
                    let nbuf = self.emit_calloc(nbytes);
                    self.b.store(f_dst, nbuf, StoreKind::I64);
                    if let BaseType::Derived(sub_did) = f.ty.base
                        && self.m.hir.types.derived_has_allocatable(sub_did)
                    {
                        self.emit_array_zip2(f_dst, f_src, rank, |this, lp, rp| {
                            let s = this.m.hir.types.get_derived(sub_did);
                            let ssz = s.size.max(1) as i64;
                            let sal = s.align.max(1) as u32;
                            this.b.mcpy(lp, rp, ssz, sal);
                            this.emit_clone_derived_allocatables(lp, rp, sub_did, depth + 1);
                        });
                    } else {
                        self.emit_array_zip2(f_dst, f_src, rank, |this, lp, rp| {
                            this.emit_guarded_memcpy(lp, rp, esz);
                        });
                    }
                } else if matches!(f.ty.base, BaseType::Character(CharLen::Deferred)) {
                    let slen_p = self.b.binop_imm(BinOp::Add, f_src, 8);
                    let slen = self.b.load(slen_p, LoadKind::I64);
                    let sz = self.b.binop_imm(BinOp::Add, slen, 1);
                    let nbuf = self.emit_calloc(sz);
                    self.emit_guarded_memcpy(nbuf, sptr, slen);
                    self.b.store(f_dst, nbuf, StoreKind::I64);
                    let dlen_p = self.b.binop_imm(BinOp::Add, f_dst, 8);
                    self.b.store(dlen_p, slen, StoreKind::I64);
                } else {
                    let sz = self.m.hir.types.base_size_of(f.ty.base).max(1) as i64;
                    let sz_v = self.b.imm(sz);
                    let nbuf = self.emit_calloc(sz_v);
                    self.emit_guarded_memcpy(nbuf, sptr, sz_v);
                    if let BaseType::Derived(sub_did) = f.ty.base
                        && self.m.hir.types.derived_has_allocatable(sub_did)
                    {
                        self.emit_clone_derived_allocatables(nbuf, sptr, sub_did, depth + 1);
                    }
                    self.b.store(f_dst, nbuf, StoreKind::I64);
                }
                self.b.jmp(next_bb);
                self.b.switch_to(next_bb);
            } else if let BaseType::Derived(sub_did) = f.ty.base
                && self.m.hir.types.derived_has_allocatable(sub_did)
            {
                if let Some(arr) = &f.ty.array
                    && let Some(cnt) = arr.const_len()
                    && cnt > 0
                {
                    let esz = self.m.hir.types.base_size_of(f.ty.base).max(1) as i64;
                    self.emit_counted_stride_loop(cnt, esz, |this, off| {
                        let dp = this.b.binop(BinOp::Add, f_dst, off);
                        let sp = this.b.binop(BinOp::Add, f_src, off);
                        this.emit_clone_derived_allocatables(dp, sp, sub_did, depth + 1);
                    });
                } else if f.ty.is_scalar() {
                    self.emit_clone_derived_allocatables(f_dst, f_src, sub_did, depth + 1);
                }
            }
        }
    }

    pub(crate) fn alloc_zero_temp_array(
        &mut self,
        like_desc: ValueId,
        rank: usize,
        base: BaseType,
    ) -> (ValueId, ValueId) {
        self.alloc_temp_array_like(like_desc, rank, base, true)
    }

    pub(crate) fn clone_array_to_temp(
        &mut self,
        src_desc: ValueId,
        rank: usize,
        base: BaseType,
    ) -> (ValueId, ValueId) {
        let esz = self.load_desc_elem_size(src_desc);
        let (dst_desc, buf) = if base.is_character() {
            self.alloc_temp_array_like_esz(src_desc, rank, esz, false)
        } else {
            self.alloc_temp_array_like(src_desc, rank, base, false)
        };
        self.emit_array_zip2(dst_desc, src_desc, rank, |this, dptr, sptr| {
            let rv = this.load_rval_from_ptr(sptr, base, Some(esz));
            this.store_rval_to_ptr(dptr, &rv, base, Some(esz));
        });
        (dst_desc, buf)
    }

    /// Recursively iterate over `exts` (outermost `exts.len()-1` down to `0`),
    /// advancing each pointer stream in `bases` by its corresponding per-dim `strides`.
    pub(crate) fn emit_nd_strided_loop(
        &mut self,
        exts: &[ValueId],
        bases: &[ValueId],
        strides: &[&[ValueId]],
        mut body: impl FnMut(&mut Self, &[ValueId]),
    ) {
        fn rec<'a, 'm>(
            this: &mut FuncIrGen<'a, 'm>,
            d: usize,
            cur_ptrs: &[ValueId],
            exts: &[ValueId],
            strides: &[&[ValueId]],
            body: &mut impl FnMut(&mut FuncIrGen<'a, 'm>, &[ValueId]),
        ) {
            let i_s = this.b.alloc_synthetic_local();
            let z = this.b.imm(0);
            this.b.store_local(i_s, z, StoreKind::I64);
            let p_slots: Vec<i64> = cur_ptrs
                .iter()
                .map(|&p| {
                    let s = this.b.alloc_synthetic_local();
                    this.b.store_local(s, p, StoreKind::I64);
                    s
                })
                .collect();
            let head = this.b.new_block();
            let body_bb = this.b.new_block();
            let exit = this.b.new_block();
            this.b.jmp(head);

            this.b.switch_to(head);
            let iv = this.b.load_local(i_s, LoadKind::I64);
            let lt = this.b.binop(BinOp::Lt, iv, exts[d]);
            this.b.branch_nonzero(lt, body_bb, exit);

            this.b.switch_to(body_bb);
            let loaded: Vec<ValueId> = p_slots
                .iter()
                .map(|&s| this.b.load_local(s, LoadKind::I64))
                .collect();
            if d == 0 {
                body(this, &loaded);
            } else {
                rec(this, d - 1, &loaded, exts, strides, body);
            }
            for (k, &s) in p_slots.iter().enumerate() {
                let p2 = this.b.load_local(s, LoadKind::I64);
                let np = this.b.binop(BinOp::Add, p2, strides[k][d]);
                this.b.store_local(s, np, StoreKind::I64);
            }
            let cur_i = this.b.load_local(i_s, LoadKind::I64);
            let ni = this.b.binop_imm(BinOp::Add, cur_i, 1);
            this.b.store_local(i_s, ni, StoreKind::I64);
            this.b.jmp(head);

            this.b.switch_to(exit);
        }
        if exts.is_empty() {
            body(self, bases);
        } else {
            rec(self, exts.len() - 1, bases, exts, strides, &mut body);
        }
    }

    /// Column-major N-dimensional lockstep loop over `N` conforming array descriptors
    /// (`d = rank-1` outermost, `d = 0` innermost).
    pub(crate) fn emit_array_zip_n<const N: usize>(
        &mut self,
        descs: [ValueId; N],
        rank: usize,
        mut body: impl FnMut(&mut Self, [ValueId; N]),
    ) {
        if rank == 0 {
            return;
        }
        let bases: Vec<ValueId> = descs
            .iter()
            .map(|&dp| self.b.load(dp, LoadKind::I64))
            .collect();
        let extents: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(descs[0], desc_dim_extent_off(d)))
            .collect();
        let per_desc_strides: Vec<Vec<ValueId>> = descs
            .iter()
            .map(|&dp| {
                (0..rank)
                    .map(|d| self.desc_load_i64(dp, desc_dim_stride_off(d)))
                    .collect()
            })
            .collect();
        let stride_refs: Vec<&[ValueId]> = per_desc_strides.iter().map(Vec::as_slice).collect();
        self.emit_nd_strided_loop(&extents, &bases, &stride_refs, |this, ptrs| {
            let sp = this.save_alloca_stack();
            let arr: [ValueId; N] = core::array::from_fn(|k| ptrs[k]);
            body(this, arr);
            this.restore_alloca_stack(sp);
        });
    }

    pub(crate) fn emit_array_foreach(
        &mut self,
        desc: ValueId,
        rank: usize,
        mut body: impl FnMut(&mut Self, ValueId),
    ) {
        self.emit_array_zip_n([desc], rank, |this, [p]| body(this, p));
    }

    /// Load an i64 field at byte offset `off` from an array descriptor pointer.
    pub(crate) fn desc_load_i64(&mut self, desc: ValueId, off: i64) -> ValueId {
        let p = self.b.binop_imm(BinOp::Add, desc, off);
        self.b.load(p, LoadKind::I64)
    }

    /// Store an i64 field at byte offset `off` into an array descriptor pointer.
    pub(crate) fn desc_store_i64(&mut self, desc: ValueId, off: i64, val: ValueId) {
        let p = self.b.binop_imm(BinOp::Add, desc, off);
        self.b.store(p, val, StoreKind::I64);
    }

    pub(crate) fn emit_array_zip2(
        &mut self,
        desc_a: ValueId,
        desc_b: ValueId,
        rank: usize,
        mut body: impl FnMut(&mut Self, ValueId, ValueId),
    ) {
        self.emit_array_zip_n([desc_a, desc_b], rank, |this, [pa, pb]| body(this, pa, pb));
    }

    pub(crate) fn emit_array_zip3(
        &mut self,
        desc_a: ValueId,
        desc_b: ValueId,
        desc_c: ValueId,
        rank: usize,
        mut body: impl FnMut(&mut Self, ValueId, ValueId, ValueId),
    ) {
        self.emit_array_zip_n([desc_a, desc_b, desc_c], rank, |this, [pa, pb, pc]| {
            body(this, pa, pb, pc)
        });
    }

    pub(super) fn eval_array_unary(
        &mut self,
        op: &UnaryOp,
        inner: &HirExpr,
        res_ty: &FType,
    ) -> RVal {
        let RVal::Array {
            desc_ptr: sdesc,
            owned_buf: sown,
        } = self.eval_expr(inner)
        else {
            return RVal::Scalar(self.b.imm(0));
        };
        let rank = res_ty.rank();
        let (ddesc, dbuf) = self.alloc_temp_array_like(sdesc, rank, res_ty.base, false);
        let ibase = inner.ty.base;
        let rbase = res_ty.base;
        self.emit_array_zip2(ddesc, sdesc, rank, |this, dp, sp| {
            let rv = this.load_rval_from_ptr(sp, ibase, None);
            let out = this.eval_scalar_unary(op, rv, ibase);
            this.store_rval_to_ptr(dp, &out, rbase, None);
        });
        if let Some(ob) = sown {
            self.emit_free(ob);
        }
        RVal::Array {
            desc_ptr: ddesc,
            owned_buf: Some(dbuf),
        }
    }

    pub(crate) fn eval_array_binary(
        &mut self,
        op: &BinaryOp,
        lhs: &HirExpr,
        rhs: &HirExpr,
        res_ty: &FType,
        mask: Option<(ValueId, LoadKind)>,
    ) -> RVal {
        let rank = res_ty.rank();
        let lbase = lhs.ty.base;
        let rbase = rhs.ty.base;
        let res_base = res_ty.base;
        let need_zero = mask.is_some();

        match (lhs.ty.is_array(), rhs.ty.is_array()) {
            (true, true) => {
                let RVal::Array {
                    desc_ptr: ldesc,
                    owned_buf: lown,
                } = self.eval_where_expr(lhs, mask)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let RVal::Array {
                    desc_ptr: rdesc,
                    owned_buf: rown,
                } = self.eval_where_expr(rhs, mask)
                else {
                    if let Some(ob) = lown {
                        self.emit_free(ob);
                    }
                    return RVal::Scalar(self.b.imm(0));
                };
                let lesz = self.load_desc_elem_size(ldesc);
                let resz = self.load_desc_elem_size(rdesc);
                let (ddesc, dbuf) = if matches!(op, BinaryOp::Concat) {
                    let out_esz = self.b.binop(BinOp::Add, lesz, resz);
                    self.alloc_temp_array_like_esz(ldesc, rank, out_esz, need_zero)
                } else {
                    self.alloc_temp_array_like(ldesc, rank, res_base, need_zero)
                };
                let out_esz = self.load_desc_elem_size(ddesc);
                if let Some((mdesc, mlk)) = mask {
                    self.emit_array_zip_n(
                        [ddesc, mdesc, ldesc, rdesc],
                        rank,
                        |this, [dp, mp, lp, rp]| {
                            let mv = this.b.load(mp, mlk);
                            this.emit_if_present(Some(mv), |t2| {
                                let lv = t2.load_rval_from_ptr(lp, lbase, Some(lesz));
                                let rv = t2.load_rval_from_ptr(rp, rbase, Some(resz));
                                let out =
                                    t2.apply_scalar_binary(op, lv, lbase, rv, rbase, res_base);
                                t2.store_rval_to_ptr(dp, &out, res_base, Some(out_esz));
                            });
                        },
                    );
                } else {
                    self.emit_array_zip3(ddesc, ldesc, rdesc, rank, |this, dp, lp, rp| {
                        let lv = this.load_rval_from_ptr(lp, lbase, Some(lesz));
                        let rv = this.load_rval_from_ptr(rp, rbase, Some(resz));
                        let out = this.apply_scalar_binary(op, lv, lbase, rv, rbase, res_base);
                        this.store_rval_to_ptr(dp, &out, res_base, Some(out_esz));
                    });
                }
                if let Some(ob) = lown {
                    self.emit_free(ob);
                }
                if let Some(ob) = rown {
                    self.emit_free(ob);
                }
                RVal::Array {
                    desc_ptr: ddesc,
                    owned_buf: Some(dbuf),
                }
            }
            (true, false) => {
                let RVal::Array {
                    desc_ptr: ldesc,
                    owned_buf: lown,
                } = self.eval_where_expr(lhs, mask)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let rv_scalar = self.eval_expr(rhs);
                let lesz = self.load_desc_elem_size(ldesc);
                let (ddesc, dbuf) = if matches!(op, BinaryOp::Concat)
                    && let RVal::Char { len: rlen, .. } = rv_scalar
                {
                    let out_esz = self.b.binop(BinOp::Add, lesz, rlen);
                    self.alloc_temp_array_like_esz(ldesc, rank, out_esz, need_zero)
                } else {
                    self.alloc_temp_array_like(ldesc, rank, res_base, need_zero)
                };
                let out_esz = self.load_desc_elem_size(ddesc);
                if let Some((mdesc, mlk)) = mask {
                    self.emit_array_zip_n([ddesc, mdesc, ldesc], rank, |this, [dp, mp, lp]| {
                        let mv = this.b.load(mp, mlk);
                        this.emit_if_present(Some(mv), |t2| {
                            let lv = t2.load_rval_from_ptr(lp, lbase, Some(lesz));
                            let out = t2.apply_scalar_binary(
                                op,
                                lv,
                                lbase,
                                rv_scalar.clone(),
                                rbase,
                                res_base,
                            );
                            t2.store_rval_to_ptr(dp, &out, res_base, Some(out_esz));
                        });
                    });
                } else {
                    self.emit_array_zip2(ddesc, ldesc, rank, |this, dp, lp| {
                        let lv = this.load_rval_from_ptr(lp, lbase, Some(lesz));
                        let out = this.apply_scalar_binary(
                            op,
                            lv,
                            lbase,
                            rv_scalar.clone(),
                            rbase,
                            res_base,
                        );
                        this.store_rval_to_ptr(dp, &out, res_base, Some(out_esz));
                    });
                }
                if let Some(ob) = lown {
                    self.emit_free(ob);
                }
                RVal::Array {
                    desc_ptr: ddesc,
                    owned_buf: Some(dbuf),
                }
            }
            (false, true) => {
                let lv_scalar = self.eval_expr(lhs);
                let RVal::Array {
                    desc_ptr: rdesc,
                    owned_buf: rown,
                } = self.eval_where_expr(rhs, mask)
                else {
                    return RVal::Scalar(self.b.imm(0));
                };
                let resz = self.load_desc_elem_size(rdesc);
                let (ddesc, dbuf) = if matches!(op, BinaryOp::Concat)
                    && let RVal::Char { len: llen, .. } = lv_scalar
                {
                    let out_esz = self.b.binop(BinOp::Add, llen, resz);
                    self.alloc_temp_array_like_esz(rdesc, rank, out_esz, need_zero)
                } else {
                    self.alloc_temp_array_like(rdesc, rank, res_base, need_zero)
                };
                let out_esz = self.load_desc_elem_size(ddesc);
                if let Some((mdesc, mlk)) = mask {
                    self.emit_array_zip_n([ddesc, mdesc, rdesc], rank, |this, [dp, mp, rp]| {
                        let mv = this.b.load(mp, mlk);
                        this.emit_if_present(Some(mv), |t2| {
                            let rv = t2.load_rval_from_ptr(rp, rbase, Some(resz));
                            let out = t2.apply_scalar_binary(
                                op,
                                lv_scalar.clone(),
                                lbase,
                                rv,
                                rbase,
                                res_base,
                            );
                            t2.store_rval_to_ptr(dp, &out, res_base, Some(out_esz));
                        });
                    });
                } else {
                    self.emit_array_zip2(ddesc, rdesc, rank, |this, dp, rp| {
                        let rv = this.load_rval_from_ptr(rp, rbase, Some(resz));
                        let out = this.apply_scalar_binary(
                            op,
                            lv_scalar.clone(),
                            lbase,
                            rv,
                            rbase,
                            res_base,
                        );
                        this.store_rval_to_ptr(dp, &out, res_base, Some(out_esz));
                    });
                }
                if let Some(ob) = rown {
                    self.emit_free(ob);
                }
                RVal::Array {
                    desc_ptr: ddesc,
                    owned_buf: Some(dbuf),
                }
            }
            (false, false) => self.eval_scalar_binary(op, lhs, rhs, res_base),
        }
    }

    pub(super) fn eval_triplet_section(
        &mut self,
        start: Option<&HirExpr>,
        end: Option<&HirExpr>,
        stride: Option<&HirExpr>,
        s_lo: ValueId,
        s_ex: ValueId,
        is_assumed_size_last: bool,
    ) -> (ValueId, ValueId, ValueId) {
        let s_sum = self.b.binop(BinOp::Add, s_lo, s_ex);
        let s_hi = self.b.binop_imm(BinOp::Sub, s_sum, 1);
        let step = stride
            .map(|e| self.eval_scalar_i64(e))
            .unwrap_or_else(|| self.b.imm(1));
        let lo = start.map(|e| self.eval_scalar_i64(e)).unwrap_or(s_lo);
        let hi = end.map(|e| self.eval_scalar_i64(e)).unwrap_or(s_hi);
        let raw_ext = self.emit_trip_count_i64(lo, hi, step);
        let ext = if is_assumed_size_last {
            raw_ext
        } else {
            let non_empty = self.b.binop_imm(BinOp::Gt, s_ex, 0);
            self.b.binop(BinOp::Mul, raw_ext, non_empty)
        };
        (lo, step, ext)
    }

    pub(super) fn emit_array_substring_shift(
        &mut self,
        base_ptr: ValueId,
        old_len: ValueId,
        start: Option<&HirExpr>,
        end: Option<&HirExpr>,
    ) -> (ValueId, ValueId) {
        let lo = start
            .map(|e| self.eval_scalar_i64(e))
            .unwrap_or_else(|| self.b.imm(1));
        let hi = end.map(|e| self.eval_scalar_i64(e)).unwrap_or(old_len);
        let diff = self.b.binop(BinOp::Sub, hi, lo);
        let raw_len = self.b.binop_imm(BinOp::Add, diff, 1);
        let final_len = self.clamp_min_i64(raw_len, 0);
        let nb_s = self.b.alloc_synthetic_local();
        self.b.store_local(nb_s, base_ptr, StoreKind::I64);
        let nz = self.b.binop_imm(BinOp::Gt, final_len, 0);
        let sh_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(nz, sh_bb, done_bb);
        self.b.switch_to(sh_bb);
        let off = self.b.binop_imm(BinOp::Sub, lo, 1);
        let shifted = self.b.binop(BinOp::Add, base_ptr, off);
        self.b.store_local(nb_s, shifted, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        (self.b.load_local(nb_s, LoadKind::I64), final_len)
    }

    pub(crate) fn find_vector_subscript<'e>(&self, expr: &'e HirExpr) -> Option<VecSubMatch<'e>> {
        match &expr.kind {
            HirExprKind::ArraySection { base, subscripts }
                if subscripts
                    .iter()
                    .any(|s| matches!(s, HirSubscript::Vector(_))) =>
            {
                Some(VecSubMatch {
                    base,
                    subscripts,
                    projs: Vec::new(),
                })
            }
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } if base.ty.is_array() => {
                let mut m = self.find_vector_subscript(base)?;
                let f = &self.m.hir.types.get_derived(*derived_id).fields[*field_idx];
                m.projs.push(VecSubProj::Field {
                    offset: f.offset as i64,
                    elem_base: f.ty.base,
                });
                Some(m)
            }
            HirExprKind::Substring { base, start, end } if base.ty.is_array() => {
                let mut m = self.find_vector_subscript(base)?;
                m.projs.push(VecSubProj::Substring {
                    start: start.as_deref(),
                    end: end.as_deref(),
                });
                Some(m)
            }
            _ => None,
        }
    }

    pub(crate) fn prepare_vector_section(
        &mut self,
        vm: &VecSubMatch<'_>,
        snapshot_indices: bool,
    ) -> Option<VecSubSection> {
        let RVal::Array {
            desc_ptr: sdesc,
            owned_buf: sown,
        } = self.eval_expr(vm.base)
        else {
            return None;
        };
        let mut esz = self.load_desc_elem_size(sdesc);
        let mut src_base = self.b.load(sdesc, LoadKind::I64);
        let mut out_dims: Vec<VecSubDim> = Vec::new();
        let mut owns: Vec<ValueId> = Vec::new();
        let mut array_owns: Vec<(ValueId, ValueId, FType)> = Vec::new();
        if let Some(ob) = sown {
            array_owns.push((sdesc, ob, vm.base.ty.clone()));
        }

        let is_assumed_size = vm
            .base
            .ty
            .array
            .as_ref()
            .is_some_and(|a| a.kind == ArrayKind::AssumedSize);
        for (d, sub) in vm.subscripts.iter().enumerate() {
            let s_lo = self.desc_load_i64(sdesc, desc_dim_lower_off(d));
            let s_ex = self.desc_load_i64(sdesc, desc_dim_extent_off(d));
            let s_st = self.desc_load_i64(sdesc, desc_dim_stride_off(d));
            let is_assumed_size_last = is_assumed_size && d + 1 == vm.subscripts.len();

            match sub {
                HirSubscript::Scalar(se) => {
                    let iv = self.eval_scalar_i64(se);
                    let delta = self.b.binop(BinOp::Sub, iv, s_lo);
                    let boff = self.b.binop(BinOp::Mul, delta, s_st);
                    src_base = self.b.binop(BinOp::Add, src_base, boff);
                }
                HirSubscript::Triplet { start, end, stride } => {
                    let (lo, step, ext) = self.eval_triplet_section(
                        start.as_deref(),
                        end.as_deref(),
                        stride.as_deref(),
                        s_lo,
                        s_ex,
                        is_assumed_size_last,
                    );
                    out_dims.push(VecSubDim::Triplet {
                        s_lo,
                        s_st,
                        lo,
                        step,
                        ext,
                    });
                }
                HirSubscript::Vector(idx_e) => {
                    let RVal::Array {
                        desc_ptr: idesc,
                        owned_buf: iown,
                    } = self.eval_expr(idx_e)
                    else {
                        continue;
                    };
                    let (idesc, iown) = if snapshot_indices && iown.is_none() {
                        let (sd, sb) = self.clone_array_to_temp(idesc, 1, idx_e.ty.base);
                        (sd, Some(sb))
                    } else {
                        (idesc, iown)
                    };
                    if let Some(ob) = iown {
                        owns.push(ob);
                    }
                    let ibase = self.b.load(idesc, LoadKind::I64);
                    let raw_ext = self.desc_load_i64(idesc, desc_dim_extent_off(0));
                    let ext = if is_assumed_size_last {
                        raw_ext
                    } else {
                        let non_empty = self.b.binop_imm(BinOp::Gt, s_ex, 0);
                        self.b.binop(BinOp::Mul, raw_ext, non_empty)
                    };
                    let istride = self.desc_load_i64(idesc, desc_dim_stride_off(0));
                    out_dims.push(VecSubDim::Vector {
                        s_lo,
                        s_st,
                        ibase,
                        istride,
                        idx_base: idx_e.ty.base,
                        ext,
                    });
                }
            }
        }
        for proj in &vm.projs {
            match proj {
                VecSubProj::Field { offset, elem_base } => {
                    if *offset != 0 {
                        src_base = self.b.binop_imm(BinOp::Add, src_base, *offset);
                    }
                    esz = self.b.imm(self.elem_size_bytes(*elem_base));
                }
                VecSubProj::Substring { start, end } => {
                    let (nb, nl) = self.emit_array_substring_shift(src_base, esz, *start, *end);
                    src_base = nb;
                    esz = nl;
                }
            }
        }
        Some(VecSubSection {
            base_ptr: src_base,
            esz,
            dims: out_dims,
            owns,
            array_owns,
        })
    }

    pub(super) fn emit_vector_dim_step(
        &mut self,
        dim: &VecSubDim,
        cur_ptr: ValueId,
        iv: ValueId,
    ) -> ValueId {
        match *dim {
            VecSubDim::Triplet {
                s_lo,
                s_st,
                lo,
                step,
                ..
            } => {
                let off_i = self.b.binop(BinOp::Mul, iv, step);
                let idx = self.b.binop(BinOp::Add, lo, off_i);
                let delta = self.b.binop(BinOp::Sub, idx, s_lo);
                let boff = self.b.binop(BinOp::Mul, delta, s_st);
                self.b.binop(BinOp::Add, cur_ptr, boff)
            }
            VecSubDim::Vector {
                s_lo,
                s_st,
                ibase,
                istride,
                idx_base,
                ..
            } => {
                let ioff = self.b.binop(BinOp::Mul, iv, istride);
                let ip = self.b.binop(BinOp::Add, ibase, ioff);
                let (ilk, _, _, _, _) = load_store_for_scalar(idx_base);
                let raw_i = self.b.load(ip, ilk);
                let idx64 = self.to_i64(raw_i, idx_base);
                let delta = self.b.binop(BinOp::Sub, idx64, s_lo);
                let boff = self.b.binop(BinOp::Mul, delta, s_st);
                self.b.binop(BinOp::Add, cur_ptr, boff)
            }
        }
    }

    pub(crate) fn emit_vector_section_loop(
        &mut self,
        dims: &[VecSubDim],
        cur_src: ValueId,
        mut on_elem: impl FnMut(&mut Self, ValueId),
    ) {
        fn rec<'a, 'm>(
            this: &mut FuncIrGen<'a, 'm>,
            d: usize,
            dims: &[VecSubDim],
            cur_src: ValueId,
            on_elem: &mut impl FnMut(&mut FuncIrGen<'a, 'm>, ValueId),
        ) {
            let i_s = this.b.alloc_synthetic_local();
            let z = this.b.imm(0);
            this.b.store_local(i_s, z, StoreKind::I64);
            let head = this.b.new_block();
            let body = this.b.new_block();
            let exit = this.b.new_block();
            this.b.jmp(head);

            this.b.switch_to(head);
            let iv = this.b.load_local(i_s, LoadKind::I64);
            let lt = this.b.binop(BinOp::Lt, iv, dims[d].ext());
            this.b.branch_nonzero(lt, body, exit);

            this.b.switch_to(body);
            let elem_ptr = this.emit_vector_dim_step(&dims[d], cur_src, iv);
            if d == 0 {
                let sp = this.save_alloca_stack();
                on_elem(this, elem_ptr);
                this.restore_alloca_stack(sp);
            } else {
                rec(this, d - 1, dims, elem_ptr, on_elem);
            }
            let ni = this.b.binop_imm(BinOp::Add, iv, 1);
            this.b.store_local(i_s, ni, StoreKind::I64);
            this.b.jmp(head);

            this.b.switch_to(exit);
        }
        if !dims.is_empty() {
            rec(self, dims.len() - 1, dims, cur_src, &mut on_elem);
        }
    }

    /// Gather elements of a prepared vector-subscript section into a freshly allocated contiguous temp.
    pub(crate) fn gather_vector_section_to_temp(
        &mut self,
        sec: &VecSubSection,
        elem_base: BaseType,
    ) -> (ValueId, ValueId) {
        let out_rank = sec.dims.len().max(1);
        let dslot = self
            .b
            .alloc_synthetic_struct(desc_size_bytes(out_rank) as i64, 8);
        let ddesc = self.b.local_addr(dslot);
        let one = self.b.imm(1);
        let dim_pairs: Vec<(ValueId, ValueId)> =
            sec.dims.iter().map(|od| (one, od.ext())).collect();
        let esz = sec.esz;
        let total = self.init_contiguous_desc(ddesc, None, esz, &dim_pairs);
        let nbytes = self.b.binop(BinOp::Mul, total, esz);
        let dbuf = self.emit_alloc_buf(nbytes, elem_base);
        self.b.store(ddesc, dbuf, StoreKind::I64);

        let dst_s = self.b.alloc_synthetic_local();
        self.b.store_local(dst_s, dbuf, StoreKind::I64);
        self.emit_vector_section_loop(&sec.dims, sec.base_ptr, |this, elem_src| {
            let dp = this.b.load_local(dst_s, LoadKind::I64);
            let rv = this.load_rval_from_ptr(elem_src, elem_base, Some(esz));
            this.store_rval_to_ptr(dp, &rv, elem_base, Some(esz));
            let ndp = this.b.binop(BinOp::Add, dp, esz);
            this.b.store_local(dst_s, ndp, StoreKind::I64);
        });
        (ddesc, dbuf)
    }

    /// Scatter elements from a (possibly strided) descriptor `src_desc` into a prepared
    /// vector-subscripted destination `sec`, honoring strides on `src_desc` and optional `mask`.
    pub(crate) fn emit_scatter_desc_to_vector_section(
        &mut self,
        sec: VecSubSection,
        src_desc: ValueId,
        src_base_ty: BaseType,
        dst_base_ty: BaseType,
        mask: Option<(ValueId, LoadKind)>,
    ) {
        let rank = sec.dims.len();
        if rank == 0 {
            self.free_vector_section(sec);
            return;
        }
        let src_base = self.b.load(src_desc, LoadKind::I64);
        let src_esz = self.load_desc_elem_size(src_desc);
        let src_strides: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(src_desc, desc_dim_stride_off(d)))
            .collect();
        let mask_info = mask.map(|(mdesc, mlk)| {
            let m_base = self.b.load(mdesc, LoadKind::I64);
            let m_strides: Vec<ValueId> = (0..rank)
                .map(|d| self.desc_load_i64(mdesc, desc_dim_stride_off(d)))
                .collect();
            (m_base, m_strides, mlk)
        });
        #[allow(clippy::too_many_arguments)]
        fn rec<'a, 'm>(
            this: &mut FuncIrGen<'a, 'm>,
            d: usize,
            dims: &[VecSubDim],
            cur_dst: ValueId,
            cur_src: ValueId,
            src_strides: &[ValueId],
            src_esz: ValueId,
            dst_esz: ValueId,
            src_base_ty: BaseType,
            dst_base_ty: BaseType,
            cur_m: Option<(ValueId, &[ValueId], LoadKind)>,
        ) {
            let i_s = this.b.alloc_synthetic_local();
            let z = this.b.imm(0);
            this.b.store_local(i_s, z, StoreKind::I64);
            let head = this.b.new_block();
            let body = this.b.new_block();
            let exit = this.b.new_block();
            this.b.jmp(head);

            this.b.switch_to(head);
            let iv = this.b.load_local(i_s, LoadKind::I64);
            let lt = this.b.binop(BinOp::Lt, iv, dims[d].ext());
            this.b.branch_nonzero(lt, body, exit);

            this.b.switch_to(body);
            let dst_ptr = this.emit_vector_dim_step(&dims[d], cur_dst, iv);
            let s_off = this.b.binop(BinOp::Mul, iv, src_strides[d]);
            let src_ptr = this.b.binop(BinOp::Add, cur_src, s_off);
            let next_m = cur_m.map(|(mp, msts, mlk)| {
                let m_off = this.b.binop(BinOp::Mul, iv, msts[d]);
                (this.b.binop(BinOp::Add, mp, m_off), msts, mlk)
            });

            if d == 0 {
                let sp = this.save_alloca_stack();
                let skip_bb = next_m.map(|(mp, _, mlk)| {
                    let mv = this.b.load(mp, mlk);
                    let do_bb = this.b.new_block();
                    let sk_bb = this.b.new_block();
                    this.b.branch_nonzero(mv, do_bb, sk_bb);
                    this.b.switch_to(do_bb);
                    sk_bb
                });
                let rv = this.load_rval_from_ptr(src_ptr, src_base_ty, Some(src_esz));
                let rv = this.coerce_rval_base(rv, src_base_ty, dst_base_ty);
                this.store_rval_to_ptr(dst_ptr, &rv, dst_base_ty, Some(dst_esz));
                if let Some(sk) = skip_bb {
                    this.b.jmp(sk);
                    this.b.switch_to(sk);
                }
                this.restore_alloca_stack(sp);
            } else {
                rec(
                    this,
                    d - 1,
                    dims,
                    dst_ptr,
                    src_ptr,
                    src_strides,
                    src_esz,
                    dst_esz,
                    src_base_ty,
                    dst_base_ty,
                    next_m,
                );
            }
            let ni = this.b.binop_imm(BinOp::Add, iv, 1);
            this.b.store_local(i_s, ni, StoreKind::I64);
            this.b.jmp(head);

            this.b.switch_to(exit);
        }
        let m_arg = mask_info
            .as_ref()
            .map(|(mb, msts, mlk)| (*mb, msts.as_slice(), *mlk));
        rec(
            self,
            rank - 1,
            &sec.dims,
            sec.base_ptr,
            src_base,
            &src_strides,
            src_esz,
            sec.esz,
            src_base_ty,
            dst_base_ty,
            m_arg,
        );
        self.free_vector_section(sec);
    }

    pub(crate) fn free_vector_section(&mut self, sec: VecSubSection) {
        for (d, ob, ty) in sec.array_owns {
            self.emit_free_array_temp(d, ob, &ty);
        }
        for ob in sec.owns {
            self.emit_free(ob);
        }
    }

    pub(super) fn eval_array_section(
        &mut self,
        base: &HirExpr,
        subscripts: &[HirSubscript],
        res_ty: &FType,
    ) -> RVal {
        // Any vector subscript requires materialization into a contiguous temporary array
        // (supports arbitrary rank and mixed scalar, triplet, and vector subscripts).
        let has_vector = subscripts
            .iter()
            .any(|s| matches!(s, HirSubscript::Vector(_)));
        if has_vector {
            let vm = VecSubMatch {
                base,
                subscripts,
                projs: Vec::new(),
            };
            let Some(sec) = self.prepare_vector_section(&vm, false) else {
                return RVal::Scalar(self.b.imm(0));
            };
            let (ddesc, dbuf) = self.gather_vector_section_to_temp(&sec, res_ty.base);
            self.free_vector_section(sec);
            return RVal::Array {
                desc_ptr: ddesc,
                owned_buf: Some(dbuf),
            };
        }

        let RVal::Array {
            desc_ptr: sdesc,
            owned_buf: sown,
        } = self.eval_expr(base)
        else {
            return RVal::Scalar(self.b.imm(0));
        };

        // Pure triplet/scalar section -> build a zero-copy strided view descriptor.
        let out_rank = res_ty.rank();
        let dslot = self
            .b
            .alloc_synthetic_struct(desc_size_bytes(out_rank) as i64, 8);
        let ndesc = self.b.local_addr(dslot);
        let esz = self.load_desc_elem_size(sdesc);
        let mut ptr = self.b.load(sdesc, LoadKind::I64);
        let mut out_d = 0usize;

        let is_assumed_size = base
            .ty
            .array
            .as_ref()
            .is_some_and(|a| a.kind == ArrayKind::AssumedSize);
        for (d, sub) in subscripts.iter().enumerate() {
            let s_lo = self.desc_load_i64(sdesc, desc_dim_lower_off(d));
            let s_ex = self.desc_load_i64(sdesc, desc_dim_extent_off(d));
            let s_st = self.desc_load_i64(sdesc, desc_dim_stride_off(d));
            let is_assumed_size_last = is_assumed_size && d + 1 == subscripts.len();

            match sub {
                HirSubscript::Scalar(se) => {
                    let iv = self.eval_scalar_i64(se);
                    let delta = self.b.binop(BinOp::Sub, iv, s_lo);
                    let boff = self.b.binop(BinOp::Mul, delta, s_st);
                    ptr = self.b.binop(BinOp::Add, ptr, boff);
                }
                HirSubscript::Triplet { start, end, stride } => {
                    let (lo, step, new_ext) = self.eval_triplet_section(
                        start.as_deref(),
                        end.as_deref(),
                        stride.as_deref(),
                        s_lo,
                        s_ex,
                        is_assumed_size_last,
                    );
                    let has_elems = self.b.binop_imm(BinOp::Gt, new_ext, 0);
                    let delta = self.b.binop(BinOp::Sub, lo, s_lo);
                    let boff = self.b.binop(BinOp::Mul, delta, s_st);
                    let masked_off = self.b.binop(BinOp::Mul, boff, has_elems);
                    ptr = self.b.binop(BinOp::Add, ptr, masked_off);

                    let new_stride = self.b.binop(BinOp::Mul, s_st, step);
                    let one = self.b.imm(1);
                    self.desc_store_i64(ndesc, desc_dim_lower_off(out_d), one);
                    self.desc_store_i64(ndesc, desc_dim_extent_off(out_d), new_ext);
                    self.desc_store_i64(ndesc, desc_dim_stride_off(out_d), new_stride);
                    out_d += 1;
                }
                HirSubscript::Vector(_) => {}
            }
        }
        self.b.store(ndesc, ptr, StoreKind::I64);
        self.desc_store_i64(ndesc, DESC_OFF_ELEM_SIZE, esz);
        let rv = self.b.imm(out_rank as i64);
        self.desc_store_i64(ndesc, DESC_OFF_RANK, rv);

        if let Some(ob) = sown
            && self.m.hir.types.type_has_allocatable(&base.ty)
        {
            let (cdesc, cbuf) = self.clone_array_to_temp(ndesc, out_rank, res_ty.base);
            self.emit_free_array_temp(sdesc, ob, &base.ty);
            return RVal::Array {
                desc_ptr: cdesc,
                owned_buf: Some(cbuf),
            };
        }
        RVal::Array {
            desc_ptr: ndesc,
            owned_buf: sown,
        }
    }

    pub(super) fn eval_array_ctor(
        &mut self,
        items: &[HirArrayCtorItem],
        char_len: Option<&HirExpr>,
        res_ty: &FType,
    ) -> RVal {
        // Single-pass left-to-right array constructor with a dynamically grown buffer.
        // Avoids double evaluation of implied-DO bounds/items and buffer overflows when
        // element counts or dynamic CHARACTER lengths vary at runtime.
        let is_dyn_char = matches!(
            res_ty.base,
            BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
        );
        let buf_s = self.b.alloc_synthetic_local();
        let cap_s = self.b.alloc_synthetic_local();
        let pos_s = self.b.alloc_synthetic_local();
        let esz_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(buf_s, z, StoreKind::I64);
        self.b.store_local(cap_s, z, StoreKind::I64);
        self.b.store_local(pos_s, z, StoreKind::I64);
        let init_esz = if let Some(cl_e) = char_len {
            let v = self.eval_scalar_i64(cl_e);
            self.clamp_min_i64(v, 0)
        } else if is_dyn_char {
            self.b.imm(-1)
        } else if matches!(res_ty.base, BaseType::Character(CharLen::Const(0))) {
            z
        } else {
            self.b
                .imm(self.m.hir.types.base_size_of(res_ty.base).max(1) as i64)
        };
        self.b.store_local(esz_s, init_esz, StoreKind::I64);

        for it in items {
            self.append_ac_item(it, buf_s, cap_s, pos_s, esz_s, is_dyn_char, res_ty.base);
        }

        let cur_buf = self.b.load_local(buf_s, LoadKind::I64);
        let is_null = self.b.binop_imm(BinOp::Eq, cur_buf, 0);
        let alloc_empty_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(is_null, alloc_empty_bb, done_bb);
        self.b.switch_to(alloc_empty_bb);
        let one_b = self.b.imm(1);
        let ebuf = self.emit_malloc(one_b);
        self.b.store_local(buf_s, ebuf, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);

        let buf = self.b.load_local(buf_s, LoadKind::I64);
        let total = self.b.load_local(pos_s, LoadKind::I64);
        let raw_esz = self.b.load_local(esz_s, LoadKind::I64);
        let esz = self.clamp_min_i64(raw_esz, 0);
        let one = self.b.imm(1);
        let dptr = self.alloc_contiguous_desc(buf, esz, &[(one, total)]);

        RVal::Array {
            desc_ptr: dptr,
            owned_buf: Some(buf),
        }
    }

    pub(super) fn latch_ac_esz(&mut self, esz_s: i64, cand: ValueId) {
        let cur_e = self.b.load_local(esz_s, LoadKind::I64);
        let unset = self.b.binop_imm(BinOp::Lt, cur_e, 0);
        let set_bb = self.b.new_block();
        let cont_bb = self.b.new_block();
        self.b.branch_nonzero(unset, set_bb, cont_bb);
        self.b.switch_to(set_bb);
        let clamped = self.clamp_min_i64(cand, 0);
        self.b.store_local(esz_s, clamped, StoreKind::I64);
        self.b.jmp(cont_bb);
        self.b.switch_to(cont_bb);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn ensure_ac_cap(
        &mut self,
        buf_s: i64,
        cap_s: i64,
        pos_s: i64,
        esz: ValueId,
        add_cnt: ValueId,
        elem_base: BaseType,
    ) {
        let pos = self.b.load_local(pos_s, LoadKind::I64);
        let need = self.b.binop(BinOp::Add, pos, add_cnt);
        let cap = self.b.load_local(cap_s, LoadKind::I64);
        let need_grow = self.b.binop(BinOp::Gt, need, cap);
        let grow_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(need_grow, grow_bb, done_bb);

        self.b.switch_to(grow_bb);
        let nc_s = self.b.alloc_synthetic_local();
        let cap2 = self.b.binop_imm(BinOp::Shl, cap, 1);
        let cap_min = self.clamp_min_i64(cap2, 8);
        self.b.store_local(nc_s, cap_min, StoreKind::I64);
        let lt_need = self.b.binop(BinOp::Lt, cap_min, need);
        let use_need_bb = self.b.new_block();
        let alloc_bb = self.b.new_block();
        self.b.branch_nonzero(lt_need, use_need_bb, alloc_bb);
        self.b.switch_to(use_need_bb);
        self.b.store_local(nc_s, need, StoreKind::I64);
        self.b.jmp(alloc_bb);

        self.b.switch_to(alloc_bb);
        let new_cap = self.b.load_local(nc_s, LoadKind::I64);
        let new_bytes = self.b.binop(BinOp::Mul, new_cap, esz);
        let alloc_bytes = self.clamp_min_i64(new_bytes, 1);
        let new_buf = self.emit_alloc_buf(alloc_bytes, elem_base);
        let old_buf = self.b.load_local(buf_s, LoadKind::I64);
        let old_bytes = self.b.binop(BinOp::Mul, pos, esz);
        self.emit_guarded_memcpy(new_buf, old_buf, old_bytes);
        let has_old = self.b.binop_imm(BinOp::Ne, old_buf, 0);
        let free_old_bb = self.b.new_block();
        let store_new_bb = self.b.new_block();
        self.b.branch_nonzero(has_old, free_old_bb, store_new_bb);
        self.b.switch_to(free_old_bb);
        self.emit_free(old_buf);
        self.b.jmp(store_new_bb);

        self.b.switch_to(store_new_bb);
        self.b.store_local(buf_s, new_buf, StoreKind::I64);
        self.b.store_local(cap_s, new_cap, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn append_ac_rval(
        &mut self,
        rv: RVal,
        src_base: BaseType,
        elem_base: BaseType,
        buf_s: i64,
        esz: ValueId,
        pos_s: i64,
    ) {
        let cv = self.coerce_rval_base(rv, src_base, elem_base);
        let buf = self.b.load_local(buf_s, LoadKind::I64);
        let idx = self.b.load_local(pos_s, LoadKind::I64);
        let off = self.b.binop(BinOp::Mul, idx, esz);
        let dp = self.b.binop(BinOp::Add, buf, off);
        self.store_rval_to_ptr(dp, &cv, elem_base, Some(esz));
        self.emit_cleanup_scalar_rval(&cv);
        let ni = self.b.binop_imm(BinOp::Add, idx, 1);
        self.b.store_local(pos_s, ni, StoreKind::I64);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn append_ac_item(
        &mut self,
        item: &HirArrayCtorItem,
        buf_s: i64,
        cap_s: i64,
        pos_s: i64,
        esz_s: i64,
        is_dyn_char: bool,
        elem_base: BaseType,
    ) {
        match item {
            HirArrayCtorItem::Expr(e) => {
                if e.ty.is_array() {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(e)
                    else {
                        return;
                    };
                    let eb = e.ty.base;
                    let src_esz = self.load_desc_elem_size(desc_ptr);
                    if is_dyn_char {
                        self.latch_ac_esz(esz_s, src_esz);
                    }
                    let mut n = self.b.imm(1);
                    for d in 0..e.ty.rank() {
                        let ex = self.desc_load_i64(desc_ptr, desc_dim_extent_off(d));
                        n = self.b.binop(BinOp::Mul, n, ex);
                    }
                    let raw_esz = self.b.load_local(esz_s, LoadKind::I64);
                    let esz = self.clamp_min_i64(raw_esz, 0);
                    self.ensure_ac_cap(buf_s, cap_s, pos_s, esz, n, elem_base);
                    self.emit_array_foreach(desc_ptr, e.ty.rank(), |this, sp| {
                        let rv = this.load_rval_from_ptr(sp, eb, Some(src_esz));
                        this.append_ac_rval(rv, eb, elem_base, buf_s, esz, pos_s);
                    });
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &e.ty);
                    }
                } else {
                    let rv = self.eval_expr(e);
                    if is_dyn_char && let RVal::Char { len, .. } = rv {
                        self.latch_ac_esz(esz_s, len);
                    }
                    let raw_esz = self.b.load_local(esz_s, LoadKind::I64);
                    let esz = self.clamp_min_i64(raw_esz, 0);
                    let one = self.b.imm(1);
                    self.ensure_ac_cap(buf_s, cap_s, pos_s, esz, one, elem_base);
                    self.append_ac_rval(rv, e.ty.base, elem_base, buf_s, esz, pos_s);
                }
            }
            HirArrayCtorItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                self.emit_implied_do_loop(*var, start, end, step.as_ref(), |this| {
                    for sub in items {
                        this.append_ac_item(
                            sub,
                            buf_s,
                            cap_s,
                            pos_s,
                            esz_s,
                            is_dyn_char,
                            elem_base,
                        );
                    }
                });
            }
        }
    }
}

pub(crate) enum VecSubDim {
    Triplet {
        s_lo: ValueId,
        s_st: ValueId,
        lo: ValueId,
        step: ValueId,
        ext: ValueId,
    },
    Vector {
        s_lo: ValueId,
        s_st: ValueId,
        ibase: ValueId,
        istride: ValueId,
        idx_base: BaseType,
        ext: ValueId,
    },
}

impl VecSubDim {
    pub(crate) fn ext(&self) -> ValueId {
        match *self {
            Self::Triplet { ext, .. } | Self::Vector { ext, .. } => ext,
        }
    }
}

pub(crate) enum VecSubProj<'a> {
    Field {
        offset: i64,
        elem_base: BaseType,
    },
    Substring {
        start: Option<&'a HirExpr>,
        end: Option<&'a HirExpr>,
    },
}

pub(crate) struct VecSubMatch<'a> {
    pub base: &'a HirExpr,
    pub subscripts: &'a [HirSubscript],
    pub projs: Vec<VecSubProj<'a>>,
}

pub(crate) struct VecSubSection {
    pub base_ptr: ValueId,
    pub esz: ValueId,
    pub dims: Vec<VecSubDim>,
    pub owns: Vec<ValueId>,
    pub array_owns: Vec<(ValueId, ValueId, FType)>,
}
