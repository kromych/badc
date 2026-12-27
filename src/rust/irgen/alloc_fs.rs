//! Freestanding `malloc`/`calloc`/`realloc`/`free`/`posix_memalign` synthesis.
//!
//! When lowering with `-ffreestanding`, C-library allocator imports are routed
//! to internal SSA routines backed either by a `#[global_allocator]` static's
//! `core::alloc::GlobalAlloc::{alloc, dealloc}` impl or by a static scratch
//! bump buffer when no `#[global_allocator]` is declared.

use alloc::string::String;
use alloc::vec;

use crate::badc_codegen::ir::{ArgWidths, BinOp, FpMask, LoadKind, StoreKind};
use crate::badc_codegen::ssa::build::SsaBuilder;
use crate::badc_codegen::symbol::SymbolClass;
use crate::badc_codegen::symbol::{Linkage, Symbol};
use crate::badc_codegen::target::CallConv;
use crate::badc_codegen::types::Ty;

use super::ModuleIrGen;

const SCRATCH_HEAP_SIZE: usize = 65536;
const ENOMEM: i64 = 12;

#[derive(Debug, Clone, Copy)]
pub(crate) struct FreestandingAllocPcs {
    pub alloc_aligned: usize,
    pub malloc: usize,
    pub calloc: usize,
    pub realloc: usize,
    pub free: usize,
    pub posix_memalign: usize,
}

impl<'a> ModuleIrGen<'a> {
    pub(crate) fn predeclare_freestanding_alloc(&mut self) {
        if !self.freestanding {
            return;
        }
        let needs_alloc = self.hir.global_allocator.is_some()
            || self.hir.extern_fns.iter().any(|ef| {
                self.reachable_externs[ef.id.0 as usize]
                    && matches!(
                        ef.import.symbol.as_str(),
                        "malloc" | "calloc" | "realloc" | "free" | "posix_memalign"
                    )
            });
        if !needs_alloc {
            return;
        }
        let mut reg = |name: &str| -> usize {
            let pc = self.alloc_ent_pc();
            let mut sym = Symbol::named(String::from(name));
            sym.class = SymbolClass::Fun as i64;
            sym.val = pc as i64;
            sym.defined_here = true;
            sym.linkage = Linkage::Internal;
            self.symbols.push(sym);
            pc
        };
        self.freestanding_alloc_pcs = Some(FreestandingAllocPcs {
            alloc_aligned: reg("freestanding.alloc_aligned"),
            malloc: reg("freestanding.malloc"),
            calloc: reg("freestanding.calloc"),
            realloc: reg("freestanding.realloc"),
            free: reg("freestanding.free"),
            posix_memalign: reg("freestanding.posix_memalign"),
        });
    }

    pub(crate) fn freestanding_alloc_pc_for(&self, link_name: &str) -> Option<usize> {
        let pcs = self.freestanding_alloc_pcs?;
        match link_name {
            "malloc" => Some(pcs.malloc),
            "calloc" => Some(pcs.calloc),
            "realloc" => Some(pcs.realloc),
            "free" => Some(pcs.free),
            "posix_memalign" => Some(pcs.posix_memalign),
            _ => None,
        }
    }

    pub(crate) fn emit_freestanding_alloc_fns(&mut self) {
        let Some(pcs) = self.freestanding_alloc_pcs else {
            return;
        };
        self.emit_fs_alloc_aligned(pcs);
        self.emit_fs_free(pcs);
        self.emit_fs_malloc(pcs);
        self.emit_fs_calloc(pcs);
        self.emit_fs_realloc(pcs);
        self.emit_fs_posix_memalign(pcs);
    }

    fn emit_fs_alloc_aligned(&mut self, pcs: FreestandingAllocPcs) {
        let ga_info = self.hir.global_allocator.and_then(|ga| {
            let goff = self.global_offsets[ga.global.0 as usize]?;
            let alloc_pc = *self.fn_ent_pcs.get(&ga.alloc_fn)?;
            let abi = self.fn_abis.get(&ga.alloc_fn)?.clone();
            Some((goff, alloc_pc, abi))
        });
        let scratch_offs = if ga_info.is_none() {
            let buf_off = self.alloc_data(&vec![0u8; SCRATCH_HEAP_SIZE], 16, false);
            let pos_off = self.alloc_data(&[0u8; 8], 8, false);
            Some((buf_off, pos_off))
        } else {
            None
        };

        let pc = pcs.alloc_aligned;
        let mut b = SsaBuilder::with_movable_slots(pc, 2, false, 0);
        b.set_name(String::from("freestanding.alloc_aligned"));
        let mut pw = ArgWidths::default();
        pw.set(0, 8);
        pw.set(1, 8);
        b.set_param_widths(pw);
        b.set_ret_type_tag(Ty::LongLong as i64, self.target);

        let size_slot = b.alloc_synthetic_local();
        let align_slot = b.alloc_synthetic_local();
        let hdr_slot = b.alloc_synthetic_local();
        let total_slot = b.alloc_synthetic_local();

        let p_size = b.param_ref(0, LoadKind::I64);
        let p_align = b.param_ref(1, LoadKind::I64);
        b.store_local(size_slot, p_size, StoreKind::I64);
        b.store_local(align_slot, p_align, StoreKind::I64);

        // Clamp alignment to at least 16, header to max(align, 32).
        let bb_clamp_a = b.new_block();
        let bb_after_a = b.new_block();
        let a0 = b.load_local(align_slot, LoadKind::I64);
        let c16 = b.imm(16);
        let lt16 = b.binop(BinOp::Ult, a0, c16);
        b.branch_nonzero(lt16, bb_clamp_a, bb_after_a);

        b.switch_to(bb_clamp_a);
        let v16 = b.imm(16);
        b.store_local(align_slot, v16, StoreKind::I64);
        b.jmp(bb_after_a);

        b.switch_to(bb_after_a);
        let a1 = b.load_local(align_slot, LoadKind::I64);
        b.store_local(hdr_slot, a1, StoreKind::I64);
        let bb_clamp_h = b.new_block();
        let bb_after_h = b.new_block();
        let c32 = b.imm(32);
        let lt32 = b.binop(BinOp::Ult, a1, c32);
        b.branch_nonzero(lt32, bb_clamp_h, bb_after_h);

        b.switch_to(bb_clamp_h);
        let v32 = b.imm(32);
        b.store_local(hdr_slot, v32, StoreKind::I64);
        b.jmp(bb_after_h);

        b.switch_to(bb_after_h);
        let sz_v = b.load_local(size_slot, LoadKind::I64);
        let hdr_v = b.load_local(hdr_slot, LoadKind::I64);
        let total_v = b.binop(BinOp::Add, sz_v, hdr_v);
        b.store_local(total_slot, total_v, StoreKind::I64);

        let raw_slot = b.alloc_synthetic_local();
        if let Some((goff, alloc_pc, abi)) = ga_info {
            let layout_slot = b.alloc_synthetic_struct(16, 8);
            let lp = b.local_addr(layout_slot);
            let t_v = b.load_local(total_slot, LoadKind::I64);
            let a_v = b.load_local(align_slot, LoadKind::I64);
            b.store(lp, t_v, StoreKind::I64);
            let lp8 = b.binop_imm(BinOp::Add, lp, 8);
            b.store(lp8, a_v, StoreKind::I64);

            let ga_addr = b.imm_data(goff);
            let mut cw = ArgWidths::default();
            cw.set(0, 8);
            cw.set(1, 8);
            let layout_agg = abi
                .param_agg_descs
                .get(1)
                .cloned()
                .flatten()
                .map(|d| b.intern_agg_desc(d));
            let call_v = b.call(
                alloc_pc,
                vec![ga_addr, lp],
                2,
                false,
                FpMask::EMPTY,
                CallConv::Target,
            );
            b.set_call_arg_widths(call_v, cw);
            if let Some(idx) = layout_agg {
                b.set_call_arg_aggs(call_v, vec![None, Some(idx)]);
            }
            b.store_local(raw_slot, call_v, StoreKind::I64);
        } else if let Some((buf_off, pos_off)) = scratch_offs {
            let bb_too_big = b.new_block();
            let bb_fit = b.new_block();
            let t_v = b.load_local(total_slot, LoadKind::I64);
            let cap_v = b.imm(SCRATCH_HEAP_SIZE as i64);
            let gt_cap = b.binop(BinOp::Ugt, t_v, cap_v);
            b.branch_nonzero(gt_cap, bb_too_big, bb_fit);

            b.switch_to(bb_too_big);
            let z = b.imm(0);
            b.return_(z);

            b.switch_to(bb_fit);
            let pos_ptr = b.imm_data(pos_off);
            let pos = b.load(pos_ptr, LoadKind::I64);
            let a_v = b.load_local(align_slot, LoadKind::I64);
            let mask = b.binop_imm(BinOp::Sub, a_v, 1);
            let sum = b.binop(BinOp::Add, pos, mask);
            let inv = b.binop_imm(BinOp::Xor, mask, -1);
            let start0 = b.binop(BinOp::And, sum, inv);
            let t_v2 = b.load_local(total_slot, LoadKind::I64);
            let end0 = b.binop(BinOp::Add, start0, t_v2);

            let start_slot = b.alloc_synthetic_local();
            let end_slot = b.alloc_synthetic_local();
            b.store_local(start_slot, start0, StoreKind::I64);
            b.store_local(end_slot, end0, StoreKind::I64);

            let bb_wrap = b.new_block();
            let bb_commit = b.new_block();
            let cap_v2 = b.imm(SCRATCH_HEAP_SIZE as i64);
            let ovf = b.binop(BinOp::Ugt, end0, cap_v2);
            b.branch_nonzero(ovf, bb_wrap, bb_commit);

            b.switch_to(bb_wrap);
            let z2 = b.imm(0);
            let t_v3 = b.load_local(total_slot, LoadKind::I64);
            b.store_local(start_slot, z2, StoreKind::I64);
            b.store_local(end_slot, t_v3, StoreKind::I64);
            b.jmp(bb_commit);

            b.switch_to(bb_commit);
            let pos_ptr2 = b.imm_data(pos_off);
            let end_f = b.load_local(end_slot, LoadKind::I64);
            b.store(pos_ptr2, end_f, StoreKind::I64);
            let buf_base = b.imm_data(buf_off);
            let start_f = b.load_local(start_slot, LoadKind::I64);
            let raw_ptr = b.binop(BinOp::Add, buf_base, start_f);
            b.store_local(raw_slot, raw_ptr, StoreKind::I64);
        }

        let bb_null = b.new_block();
        let bb_ok = b.new_block();
        let raw_chk = b.load_local(raw_slot, LoadKind::I64);
        b.branch_nonzero(raw_chk, bb_ok, bb_null);

        b.switch_to(bb_null);
        let null_v = b.imm(0);
        b.return_(null_v);

        b.switch_to(bb_ok);
        let raw_v = b.load_local(raw_slot, LoadKind::I64);
        let hdr_v2 = b.load_local(hdr_slot, LoadKind::I64);
        let total_v2 = b.load_local(total_slot, LoadKind::I64);
        let align_v2 = b.load_local(align_slot, LoadKind::I64);
        let user_v = b.binop(BinOp::Add, raw_v, hdr_v2);
        let m24 = b.binop_imm(BinOp::Sub, user_v, 24);
        let m16 = b.binop_imm(BinOp::Sub, user_v, 16);
        let m8 = b.binop_imm(BinOp::Sub, user_v, 8);
        b.store(m24, raw_v, StoreKind::I64);
        b.store(m16, total_v2, StoreKind::I64);
        b.store(m8, align_v2, StoreKind::I64);
        b.return_(user_v);

        b.place_region_members();
        b.set_end_pc(pc + 1);
        let mut ssa = b.finish();
        ssa.is_internal = true;
        self.ssa_funcs.push(ssa);
    }

    fn emit_fs_free(&mut self, pcs: FreestandingAllocPcs) {
        let ga_info = self.hir.global_allocator.and_then(|ga| {
            let goff = self.global_offsets[ga.global.0 as usize]?;
            let dealloc_pc = *self.fn_ent_pcs.get(&ga.dealloc_fn)?;
            let abi = self.fn_abis.get(&ga.dealloc_fn)?.clone();
            Some((goff, dealloc_pc, abi))
        });

        let pc = pcs.free;
        let mut b = SsaBuilder::with_movable_slots(pc, 1, false, 0);
        b.set_name(String::from("freestanding.free"));
        let mut pw = ArgWidths::default();
        pw.set(0, 8);
        b.set_param_widths(pw);
        b.set_ret_type_tag(Ty::Int as i64, self.target);

        let user_slot = b.alloc_synthetic_local();
        let p_user = b.param_ref(0, LoadKind::I64);
        b.store_local(user_slot, p_user, StoreKind::I64);

        if let Some((goff, dealloc_pc, abi)) = ga_info {
            let bb_nonnull = b.new_block();
            let bb_done = b.new_block();
            let u0 = b.load_local(user_slot, LoadKind::I64);
            b.branch_nonzero(u0, bb_nonnull, bb_done);

            b.switch_to(bb_nonnull);
            let u = b.load_local(user_slot, LoadKind::I64);
            let m24 = b.binop_imm(BinOp::Sub, u, 24);
            let m16 = b.binop_imm(BinOp::Sub, u, 16);
            let m8 = b.binop_imm(BinOp::Sub, u, 8);
            let raw_v = b.load(m24, LoadKind::I64);
            let total_v = b.load(m16, LoadKind::I64);
            let align_v = b.load(m8, LoadKind::I64);

            let layout_slot = b.alloc_synthetic_struct(16, 8);
            let lp = b.local_addr(layout_slot);
            b.store(lp, total_v, StoreKind::I64);
            let lp8 = b.binop_imm(BinOp::Add, lp, 8);
            b.store(lp8, align_v, StoreKind::I64);

            let ga_addr = b.imm_data(goff);
            let mut cw = ArgWidths::default();
            cw.set(0, 8);
            cw.set(1, 8);
            cw.set(2, 8);
            let layout_agg = abi
                .param_agg_descs
                .get(2)
                .cloned()
                .flatten()
                .map(|d| b.intern_agg_desc(d));
            let call_v = b.call(
                dealloc_pc,
                vec![ga_addr, raw_v, lp],
                3,
                false,
                FpMask::EMPTY,
                CallConv::Target,
            );
            b.set_call_arg_widths(call_v, cw);
            if let Some(idx) = layout_agg {
                b.set_call_arg_aggs(call_v, vec![None, None, Some(idx)]);
            }
            b.jmp(bb_done);

            b.switch_to(bb_done);
        }

        let z = b.imm(0);
        b.return_(z);
        b.place_region_members();
        b.set_end_pc(pc + 1);
        let mut ssa = b.finish();
        ssa.is_internal = true;
        self.ssa_funcs.push(ssa);
    }

    fn emit_fs_malloc(&mut self, pcs: FreestandingAllocPcs) {
        let pc = pcs.malloc;
        let mut b = SsaBuilder::with_movable_slots(pc, 1, false, 0);
        b.set_name(String::from("freestanding.malloc"));
        let mut pw = ArgWidths::default();
        pw.set(0, 8);
        b.set_param_widths(pw);
        b.set_ret_type_tag(Ty::LongLong as i64, self.target);

        let p_size = b.param_ref(0, LoadKind::I64);
        let a16 = b.imm(16);
        let mut cw = ArgWidths::default();
        cw.set(0, 8);
        cw.set(1, 8);
        let res = b.call(
            pcs.alloc_aligned,
            vec![p_size, a16],
            2,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        b.set_call_arg_widths(res, cw);
        b.return_(res);

        b.place_region_members();
        b.set_end_pc(pc + 1);
        let mut ssa = b.finish();
        ssa.is_internal = true;
        self.ssa_funcs.push(ssa);
    }

    fn emit_fs_calloc(&mut self, pcs: FreestandingAllocPcs) {
        let pc = pcs.calloc;
        let mut b = SsaBuilder::with_movable_slots(pc, 2, false, 0);
        b.set_name(String::from("freestanding.calloc"));
        let mut pw = ArgWidths::default();
        pw.set(0, 8);
        pw.set(1, 8);
        b.set_param_widths(pw);
        b.set_ret_type_tag(Ty::LongLong as i64, self.target);

        let n_slot = b.alloc_synthetic_local();
        let p_slot = b.alloc_synthetic_local();
        let i_slot = b.alloc_synthetic_local();

        let c_v = b.param_ref(0, LoadKind::I64);
        let s_v = b.param_ref(1, LoadKind::I64);
        let n_v = b.binop(BinOp::Mul, c_v, s_v);
        b.store_local(n_slot, n_v, StoreKind::I64);

        let mut cw = ArgWidths::default();
        cw.set(0, 8);
        let p_v = b.call(
            pcs.malloc,
            vec![n_v],
            1,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        b.set_call_arg_widths(p_v, cw);
        b.store_local(p_slot, p_v, StoreKind::I64);

        let bb_hdr = b.new_block();
        let bb_body = b.new_block();
        let bb_done = b.new_block();
        let z0 = b.imm(0);
        b.store_local(i_slot, z0, StoreKind::I64);
        b.branch_nonzero(p_v, bb_hdr, bb_done);

        b.switch_to(bb_hdr);
        let i_v = b.load_local(i_slot, LoadKind::I64);
        let n_cur = b.load_local(n_slot, LoadKind::I64);
        let cond = b.binop(BinOp::Ult, i_v, n_cur);
        b.branch_nonzero(cond, bb_body, bb_done);

        b.switch_to(bb_body);
        let base = b.load_local(p_slot, LoadKind::I64);
        let idx = b.load_local(i_slot, LoadKind::I64);
        let dst = b.binop(BinOp::Add, base, idx);
        let zb = b.imm(0);
        b.store(dst, zb, StoreKind::I8);
        let next = b.binop_imm(BinOp::Add, idx, 1);
        b.store_local(i_slot, next, StoreKind::I64);
        b.jmp(bb_hdr);

        b.switch_to(bb_done);
        let ret = b.load_local(p_slot, LoadKind::I64);
        b.return_(ret);

        b.place_region_members();
        b.set_end_pc(pc + 1);
        let mut ssa = b.finish();
        ssa.is_internal = true;
        self.ssa_funcs.push(ssa);
    }

    fn emit_fs_realloc(&mut self, pcs: FreestandingAllocPcs) {
        let pc = pcs.realloc;
        let mut b = SsaBuilder::with_movable_slots(pc, 2, false, 0);
        b.set_name(String::from("freestanding.realloc"));
        let mut pw = ArgWidths::default();
        pw.set(0, 8);
        pw.set(1, 8);
        b.set_param_widths(pw);
        b.set_ret_type_tag(Ty::LongLong as i64, self.target);

        let ptr_slot = b.alloc_synthetic_local();
        let new_sz_slot = b.alloc_synthetic_local();
        let new_p_slot = b.alloc_synthetic_local();
        let copy_n_slot = b.alloc_synthetic_local();
        let i_slot = b.alloc_synthetic_local();

        let p_ptr = b.param_ref(0, LoadKind::I64);
        let p_nsz = b.param_ref(1, LoadKind::I64);
        b.store_local(ptr_slot, p_ptr, StoreKind::I64);
        b.store_local(new_sz_slot, p_nsz, StoreKind::I64);

        let bb_null_ptr = b.new_block();
        let bb_check_zero = b.new_block();
        let bb_zero_sz = b.new_block();
        let bb_alloc = b.new_block();
        let bb_oom = b.new_block();
        let bb_copy_setup = b.new_block();
        let bb_copy_clamp = b.new_block();
        let bb_copy_hdr = b.new_block();
        let bb_copy_body = b.new_block();
        let bb_copy_done = b.new_block();

        b.branch_nonzero(p_ptr, bb_check_zero, bb_null_ptr);

        b.switch_to(bb_null_ptr);
        let ns0 = b.load_local(new_sz_slot, LoadKind::I64);
        let mut mw0 = ArgWidths::default();
        mw0.set(0, 8);
        let r0 = b.call(
            pcs.malloc,
            vec![ns0],
            1,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        b.set_call_arg_widths(r0, mw0);
        b.return_(r0);

        b.switch_to(bb_check_zero);
        let ns1 = b.load_local(new_sz_slot, LoadKind::I64);
        b.branch_nonzero(ns1, bb_alloc, bb_zero_sz);

        b.switch_to(bb_zero_sz);
        let old0 = b.load_local(ptr_slot, LoadKind::I64);
        let mut fw0 = ArgWidths::default();
        fw0.set(0, 8);
        let fc0 = b.call(
            pcs.free,
            vec![old0],
            1,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        b.set_call_arg_widths(fc0, fw0);
        let z0 = b.imm(0);
        b.return_(z0);

        b.switch_to(bb_alloc);
        let ns2 = b.load_local(new_sz_slot, LoadKind::I64);
        let mut mw1 = ArgWidths::default();
        mw1.set(0, 8);
        let np = b.call(
            pcs.malloc,
            vec![ns2],
            1,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        b.set_call_arg_widths(np, mw1);
        b.store_local(new_p_slot, np, StoreKind::I64);
        b.branch_nonzero(np, bb_copy_setup, bb_oom);

        b.switch_to(bb_oom);
        let z1 = b.imm(0);
        b.return_(z1);

        b.switch_to(bb_copy_setup);
        let old_p = b.load_local(ptr_slot, LoadKind::I64);
        let m24 = b.binop_imm(BinOp::Sub, old_p, 24);
        let m16 = b.binop_imm(BinOp::Sub, old_p, 16);
        let raw_v = b.load(m24, LoadKind::I64);
        let total_v = b.load(m16, LoadKind::I64);
        let old_hdr = b.binop(BinOp::Sub, old_p, raw_v);
        let old_sz = b.binop(BinOp::Sub, total_v, old_hdr);
        let ns3 = b.load_local(new_sz_slot, LoadKind::I64);
        b.store_local(copy_n_slot, old_sz, StoreKind::I64);
        let z2 = b.imm(0);
        b.store_local(i_slot, z2, StoreKind::I64);
        let ns_smaller = b.binop(BinOp::Ult, ns3, old_sz);
        b.branch_nonzero(ns_smaller, bb_copy_clamp, bb_copy_hdr);

        b.switch_to(bb_copy_clamp);
        let ns4 = b.load_local(new_sz_slot, LoadKind::I64);
        b.store_local(copy_n_slot, ns4, StoreKind::I64);
        b.jmp(bb_copy_hdr);

        b.switch_to(bb_copy_hdr);
        let idx = b.load_local(i_slot, LoadKind::I64);
        let lim = b.load_local(copy_n_slot, LoadKind::I64);
        let more = b.binop(BinOp::Ult, idx, lim);
        b.branch_nonzero(more, bb_copy_body, bb_copy_done);

        b.switch_to(bb_copy_body);
        let src_base = b.load_local(ptr_slot, LoadKind::I64);
        let dst_base = b.load_local(new_p_slot, LoadKind::I64);
        let idx_b = b.load_local(i_slot, LoadKind::I64);
        let src_p = b.binop(BinOp::Add, src_base, idx_b);
        let dst_p = b.binop(BinOp::Add, dst_base, idx_b);
        let byte_v = b.load(src_p, LoadKind::U8);
        b.store(dst_p, byte_v, StoreKind::I8);
        let next_i = b.binop_imm(BinOp::Add, idx_b, 1);
        b.store_local(i_slot, next_i, StoreKind::I64);
        b.jmp(bb_copy_hdr);

        b.switch_to(bb_copy_done);
        let old_done = b.load_local(ptr_slot, LoadKind::I64);
        let mut fw1 = ArgWidths::default();
        fw1.set(0, 8);
        let fc1 = b.call(
            pcs.free,
            vec![old_done],
            1,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        b.set_call_arg_widths(fc1, fw1);
        let ret_p = b.load_local(new_p_slot, LoadKind::I64);
        b.return_(ret_p);

        b.place_region_members();
        b.set_end_pc(pc + 1);
        let mut ssa = b.finish();
        ssa.is_internal = true;
        self.ssa_funcs.push(ssa);
    }

    fn emit_fs_posix_memalign(&mut self, pcs: FreestandingAllocPcs) {
        let pc = pcs.posix_memalign;
        let mut b = SsaBuilder::with_movable_slots(pc, 3, false, 0);
        b.set_name(String::from("freestanding.posix_memalign"));
        let mut pw = ArgWidths::default();
        pw.set(0, 8);
        pw.set(1, 8);
        pw.set(2, 8);
        b.set_param_widths(pw);
        b.set_ret_type_tag(Ty::Int as i64, self.target);

        let out_slot = b.alloc_synthetic_local();
        let p_slot = b.alloc_synthetic_local();
        let p_out = b.param_ref(0, LoadKind::I64);
        let p_align = b.param_ref(1, LoadKind::I64);
        let p_size = b.param_ref(2, LoadKind::I64);
        b.store_local(out_slot, p_out, StoreKind::I64);

        let mut cw = ArgWidths::default();
        cw.set(0, 8);
        cw.set(1, 8);
        let ptr_v = b.call(
            pcs.alloc_aligned,
            vec![p_size, p_align],
            2,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        b.set_call_arg_widths(ptr_v, cw);
        b.store_local(p_slot, ptr_v, StoreKind::I64);

        let bb_ok = b.new_block();
        let bb_oom = b.new_block();
        b.branch_nonzero(ptr_v, bb_ok, bb_oom);

        b.switch_to(bb_ok);
        let out_p = b.load_local(out_slot, LoadKind::I64);
        let p_ok = b.load_local(p_slot, LoadKind::I64);
        b.store(out_p, p_ok, StoreKind::I64);
        let z = b.imm(0);
        b.return_(z);

        b.switch_to(bb_oom);
        let err = b.imm(ENOMEM);
        b.return_(err);

        b.place_region_members();
        b.set_end_pc(pc + 1);
        let mut ssa = b.finish();
        ssa.is_internal = true;
        self.ssa_funcs.push(ssa);
    }
}
