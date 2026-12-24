//! Structural equality (`==` / `!=`) and lexicographical ordering lowering.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::ir::{ArgWidths, BinOp, FpMask, FunctionSsa, LoadKind, StoreKind, ValueId};
use crate::rust::ast::BinOpKind;
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::abi::RustReturnAbi;
use super::expr::{FnIrGen, IrVal};
use super::int128::*;
use super::{ModuleIrGen, load_kind_for};

pub(crate) fn lower_eq_helper(m: &mut ModuleIrGen<'_>, ty: TypeId, ent_pc: usize) -> FunctionSsa {
    let mut b = SsaBuilder::new(ent_pc, 2, false);
    b.set_name(alloc::format!("__rust_eq_ty_{}", ty.0));
    let mut widths = ArgWidths::default();
    widths.set(0, 8);
    widths.set(1, 8);
    b.set_param_widths(widths);
    b.set_ret_type_tag(super::Ty::Int as i64, m.target);
    let _ = b.alloca_init(0);
    let la = b.param_ref(0, LoadKind::I64);
    let ra = b.param_ref(1, LoadKind::I64);
    let dummy_fn = HirFn {
        id: FnId(0),
        name: String::new(),
        link_name: String::new(),
        is_exported: false,
        is_c_abi: false,
        is_inline: false,
        is_always_inline: false,
        is_noinline: false,
        is_cold: false,
        params: Vec::new(),
        ret: TY_BOOL,
        locals: Vec::new(),
        body: HirBlock {
            stmts: Vec::new(),
            tail: None,
            ty: TY_UNIT,
            span: Span::DUMMY,
        },
        async_meta: None,
        file: FileId(0),
        span: Span::DUMMY,
    };
    let mut ir = FnIrGen {
        m,
        f: &dummy_fn,
        b,
        local_slots: Vec::new(),
        async_self_ptr: None,
        async_poll_bbs: Vec::new(),
        ret_out_slot: None,
        ret_abi: RustReturnAbi::Scalar,
        ret_ty: TY_BOOL,
        targets: BTreeMap::new(),
        terminated: false,
        overflow_checks: false,
        eq_stack: vec![ty],
        scopes: vec![Vec::new()],
        let_extend_scope: None,
        addr_slot_origin: hashbrown::HashMap::new(),
        span: Span::DUMMY,
    };
    let res = ir.emit_structural_eq_addrs(la, ra, ty);
    ir.b.return_(res);
    ir.b.close_dead_blocks();
    ir.b.place_region_members();
    ir.b.set_end_pc(ent_pc + 1);
    ir.b.finish()
}

impl<'a, 'b> FnIrGen<'a, 'b> {
    pub(super) fn emit_memcmp_call(&mut self, lhs: ValueId, rhs: ValueId, len: ValueId) -> ValueId {
        if !self.m.freestanding {
            let memcmp_b = self.m.ensure_c_binding("memcmp");
            let mut w = ArgWidths::default();
            w.set(0, 8);
            w.set(1, 8);
            w.set(2, 8);
            let c = self
                .b
                .call_ext(memcmp_b, vec![lhs, rhs, len], FpMask::EMPTY, false);
            self.b.set_call_arg_widths(c, w);
            return self.b.extend(c, LoadKind::I32);
        }
        let idx_slot = self.b.alloc_synthetic_local();
        let res_slot = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(idx_slot, z, StoreKind::I64);
        self.b.store_local(res_slot, z, StoreKind::I32);
        let bb_head = self.b.new_block();
        let bb_body = self.b.new_block();
        let bb_diff = self.b.new_block();
        let bb_step = self.b.new_block();
        let bb_done = self.b.new_block();
        self.b.jmp(bb_head);
        self.b.switch_to(bb_head);
        let i = self.b.load_local(idx_slot, LoadKind::I64);
        let more = self.b.binop(BinOp::Ult, i, len);
        self.b.branch_nonzero(more, bb_body, bb_done);
        self.b.switch_to(bb_body);
        let lp = self.b.binop(BinOp::Add, lhs, i);
        let rp = self.b.binop(BinOp::Add, rhs, i);
        let lb = self.b.load(lp, LoadKind::U8);
        let rb = self.b.load(rp, LoadKind::U8);
        let diff = self.b.binop(BinOp::Sub, lb, rb);
        let is_diff = self.b.binop_imm(BinOp::Ne, diff, 0);
        self.b.branch_nonzero(is_diff, bb_diff, bb_step);
        self.b.switch_to(bb_diff);
        self.b.store_local(res_slot, diff, StoreKind::I32);
        self.b.jmp(bb_done);
        self.b.switch_to(bb_step);
        let next_i = self.b.binop_imm(BinOp::Add, i, 1);
        self.b.store_local(idx_slot, next_i, StoreKind::I64);
        self.b.jmp(bb_head);
        self.b.switch_to(bb_done);
        self.b.load_local(res_slot, LoadKind::I32)
    }

    pub(super) fn emit_str_lit_eq(&mut self, val: IrVal, ty: TypeId, lit: &[u8]) -> ValueId {
        let (ptr, len) = match self.types().get(ty).clone() {
            TypeKind::Ref { inner, .. } => match self.types().get(inner).clone() {
                TypeKind::Array { len, .. } => (self.as_scalar(val, ty), self.b.imm(len as i64)),
                _ => {
                    let a = self.materialize_addr(val, ty);
                    let p = self.b.load(a, LoadKind::I64);
                    let len_addr = self.b.binop_imm(BinOp::Add, a, 8);
                    let l = self.b.load(len_addr, LoadKind::I64);
                    (p, l)
                }
            },
            TypeKind::Array { len, .. } => (self.materialize_addr(val, ty), self.b.imm(len as i64)),
            _ => {
                let a = self.materialize_addr(val, ty);
                let p = self.b.load(a, LoadKind::I64);
                let len_addr = self.b.binop_imm(BinOp::Add, a, 8);
                let l = self.b.load(len_addr, LoadKind::I64);
                (p, l)
            }
        };
        let lit_len = self.b.imm(lit.len() as i64);
        let len_eq = self.b.binop(BinOp::Eq, len, lit_len);
        if lit.is_empty() {
            return len_eq;
        }
        let res_slot = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(res_slot, z, StoreKind::I8);
        let bb_cmp = self.b.new_block();
        let bb_done = self.b.new_block();
        self.b.branch_nonzero(len_eq, bb_cmp, bb_done);
        self.b.switch_to(bb_cmp);
        let lit_off = self.m.intern_bytes(lit, true);
        let lit_ptr = self.b.imm_data(lit_off);
        let c32 = self.emit_memcmp_call(ptr, lit_ptr, lit_len);
        let eq = self.b.binop_imm(BinOp::Eq, c32, 0);
        self.b.store_local(res_slot, eq, StoreKind::I8);
        self.b.jmp(bb_done);
        self.b.switch_to(bb_done);
        self.b.load_local(res_slot, LoadKind::U8)
    }

    pub(super) fn emit_slice_eq_ptrs(
        &mut self,
        lp: ValueId,
        ll: ValueId,
        rp: ValueId,
        rl: ValueId,
        elem: TypeId,
    ) -> ValueId {
        let leq = self.b.binop(BinOp::Eq, ll, rl);
        let res_slot = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(res_slot, z, StoreKind::I8);
        let bb_loop_init = self.b.new_block();
        let bb_done = self.b.new_block();
        self.b.branch_nonzero(leq, bb_loop_init, bb_done);

        self.b.switch_to(bb_loop_init);
        let idx_slot = self.b.alloc_synthetic_local();
        let zero64 = self.b.imm(0);
        self.b.store_local(idx_slot, zero64, StoreKind::I64);
        let bb_head = self.b.new_block();
        let bb_body = self.b.new_block();
        let bb_ok = self.b.new_block();
        self.b.jmp(bb_head);

        self.b.switch_to(bb_head);
        let idx = self.b.load_local(idx_slot, LoadKind::I64);
        let more = self.b.binop(BinOp::Ult, idx, ll);
        self.b.branch_nonzero(more, bb_body, bb_ok);

        self.b.switch_to(bb_body);
        let esz = self.types().size_of(elem) as i64;
        let off = if esz == 1 {
            idx
        } else {
            self.b.binop_imm(BinOp::Mul, idx, esz)
        };
        let le_addr = self.b.binop(BinOp::Add, lp, off);
        let re_addr = self.b.binop(BinOp::Add, rp, off);
        let lv = self.load_irval_from_addr(le_addr, elem, false);
        let rv = self.load_irval_from_addr(re_addr, elem, false);
        let eeq = self.emit_structural_eq(lv, rv, elem);
        let bb_step = self.b.new_block();
        self.b.branch_nonzero(eeq, bb_step, bb_done);

        self.b.switch_to(bb_step);
        let next = self.b.binop_imm(BinOp::Add, idx, 1);
        self.b.store_local(idx_slot, next, StoreKind::I64);
        self.b.jmp(bb_head);

        self.b.switch_to(bb_ok);
        let one = self.b.imm(1);
        self.b.store_local(res_slot, one, StoreKind::I8);
        self.b.jmp(bb_done);

        self.b.switch_to(bb_done);
        self.b.load_local(res_slot, LoadKind::U8)
    }

    pub(super) fn emit_structural_eq(&mut self, lhs: IrVal, rhs: IrVal, ty: TypeId) -> ValueId {
        if self.types().is_zero_sized(ty) {
            return self.b.imm(1);
        }
        if self.types().is_str_ref(ty) {
            let la = self.materialize_addr(lhs, ty);
            let ra = self.materialize_addr(rhs, ty);
            let lp = self.b.load(la, LoadKind::I64);
            let lla = self.b.binop_imm(BinOp::Add, la, 8);
            let ll = self.b.load(lla, LoadKind::I64);
            let rp = self.b.load(ra, LoadKind::I64);
            let rla = self.b.binop_imm(BinOp::Add, ra, 8);
            let rl = self.b.load(rla, LoadKind::I64);
            let leq = self.b.binop(BinOp::Eq, ll, rl);
            let res_slot = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(res_slot, z, StoreKind::I8);
            let bb_cmp = self.b.new_block();
            let bb_done = self.b.new_block();
            self.b.branch_nonzero(leq, bb_cmp, bb_done);
            self.b.switch_to(bb_cmp);
            let c32 = self.emit_memcmp_call(lp, rp, ll);
            let eq = self.b.binop_imm(BinOp::Eq, c32, 0);
            self.b.store_local(res_slot, eq, StoreKind::I8);
            self.b.jmp(bb_done);
            self.b.switch_to(bb_done);
            return self.b.load_local(res_slot, LoadKind::U8);
        }

        // References compare pointees (`&T == &T` -> `*a == *b`, `&[T] == &[T]` -> elementwise).
        if let TypeKind::Ref { inner, .. } = self.types().get(ty).clone() {
            if let TypeKind::Slice(elem) = self.types().get(inner).clone() {
                let la = self.materialize_addr(lhs, ty);
                let ra = self.materialize_addr(rhs, ty);
                let lp = self.b.load(la, LoadKind::I64);
                let lla = self.b.binop_imm(BinOp::Add, la, 8);
                let ll = self.b.load(lla, LoadKind::I64);
                let rp = self.b.load(ra, LoadKind::I64);
                let rla = self.b.binop_imm(BinOp::Add, ra, 8);
                let rl = self.b.load(rla, LoadKind::I64);
                return self.emit_slice_eq_ptrs(lp, ll, rp, rl, elem);
            }
            if !self.types().is_unsized(inner) {
                let lp = self.as_scalar(lhs, ty);
                let rp = self.as_scalar(rhs, ty);
                let lv = self.load_irval_from_addr(lp, inner, false);
                let rv = self.load_irval_from_addr(rp, inner, false);
                return self.emit_structural_eq(lv, rv, inner);
            }
        }

        if !self.types().is_aggregate(ty) {
            let l = self.as_scalar(lhs, ty);
            let r = self.as_scalar(rhs, ty);
            if self.types().is_float(ty) {
                return self.b.binop(BinOp::Feq, l, r);
            }
            return self.b.binop(BinOp::Eq, l, r);
        }
        if matches!(
            self.types().int_kind(ty),
            Some(IntKind::I128 | IntKind::U128)
        ) {
            let la = self.materialize_addr(lhs, ty);
            let ra = self.materialize_addr(rhs, ty);
            let (llo, lhi) = load_i128(&mut self.b, la);
            let (rlo, rhi) = load_i128(&mut self.b, ra);
            return cmp128(&mut self.b, BinOpKind::Eq, llo, lhi, rlo, rhi, false);
        }

        let la = self.materialize_addr(lhs, ty);
        let ra = self.materialize_addr(rhs, ty);

        // Recursive aggregate types (`Box<Self>`, `Rc<Self>`, `Vec<Self>`, ...) break inline
        // cycles by calling a synthesized per-type helper function `__rust_eq_ty_<N>`.
        if matches!(
            self.types().get(ty),
            TypeKind::Struct(_) | TypeKind::Enum(_)
        ) {
            if self.eq_stack.contains(&ty) {
                let pc = self.m.get_or_declare_eq_helper(ty);
                let mut w = ArgWidths::default();
                w.set(0, 8);
                w.set(1, 8);
                let c = self
                    .b
                    .call(pc, vec![la, ra], 2, false, FpMask::EMPTY, CallConv::Target);
                self.b.set_call_arg_widths(c, w);
                return self.b.binop_imm(BinOp::Ne, c, 0);
            }
            self.eq_stack.push(ty);
            let res = self.emit_structural_eq_addrs(la, ra, ty);
            self.eq_stack.pop();
            return res;
        }
        self.emit_structural_eq_addrs(la, ra, ty)
    }

    pub(super) fn emit_structural_eq_addrs(
        &mut self,
        la: ValueId,
        ra: ValueId,
        ty: TypeId,
    ) -> ValueId {
        match self.types().get(ty).clone() {
            TypeKind::Struct(st) => {
                // Value equality for heap-backed standard library containers & smart pointers.
                if st.name.starts_with("Vec<")
                    && st.fields.len() == 3
                    && st.fields[0].name == "__ptr"
                    && st.fields[1].name == "__len"
                    && let Some(elem) = self.types().deref_inner(st.fields[0].ty)
                {
                    let lp = self.b.load(la, LoadKind::I64);
                    let lla = self.b.binop_imm(BinOp::Add, la, st.fields[1].offset as i64);
                    let ll = self.b.load(lla, LoadKind::I64);
                    let rp = self.b.load(ra, LoadKind::I64);
                    let rla = self.b.binop_imm(BinOp::Add, ra, st.fields[1].offset as i64);
                    let rl = self.b.load(rla, LoadKind::I64);
                    return self.emit_slice_eq_ptrs(lp, ll, rp, rl, elem);
                }
                if st.name.starts_with("Box<")
                    && st.fields.len() == 1
                    && st.fields[0].name == "__ptr"
                    && let Some(inner) = self.types().deref_inner(st.fields[0].ty)
                {
                    if !self.types().is_unsized(inner) {
                        let lp = self.b.load(la, LoadKind::I64);
                        let rp = self.b.load(ra, LoadKind::I64);
                        let lv = self.load_irval_from_addr(lp, inner, false);
                        let rv = self.load_irval_from_addr(rp, inner, false);
                        return self.emit_structural_eq(lv, rv, inner);
                    }
                    match self.types().get(inner).clone() {
                        TypeKind::Slice(elem) => {
                            let lp = self.b.load(la, LoadKind::I64);
                            let lla = self.b.binop_imm(BinOp::Add, la, 8);
                            let ll = self.b.load(lla, LoadKind::I64);
                            let rp = self.b.load(ra, LoadKind::I64);
                            let rla = self.b.binop_imm(BinOp::Add, ra, 8);
                            let rl = self.b.load(rla, LoadKind::I64);
                            return self.emit_slice_eq_ptrs(lp, ll, rp, rl, elem);
                        }
                        TypeKind::Str => {
                            let lp = self.b.load(la, LoadKind::I64);
                            let lla = self.b.binop_imm(BinOp::Add, la, 8);
                            let ll = self.b.load(lla, LoadKind::I64);
                            let rp = self.b.load(ra, LoadKind::I64);
                            let rla = self.b.binop_imm(BinOp::Add, ra, 8);
                            let rl = self.b.load(rla, LoadKind::I64);
                            return self.emit_slice_eq_ptrs(lp, ll, rp, rl, TY_U8);
                        }
                        _ => {}
                    }
                }
                if (st.name.starts_with("Rc<") || st.name.starts_with("Arc<"))
                    && st.fields.len() == 1
                    && (st.fields[0].name == "__rc_ptr" || st.fields[0].name == "__arc_ptr")
                    && let Some(ib_ty) = self.types().deref_inner(st.fields[0].ty)
                    && let TypeKind::Struct(ib) = self.types().get(ib_ty).clone()
                    && let Some(val_field) = ib.fields.iter().find(|f| f.name == "value")
                {
                    let lp = self.b.load(la, LoadKind::I64);
                    let rp = self.b.load(ra, LoadKind::I64);
                    let off = val_field.offset as i64;
                    let lva = if off == 0 {
                        lp
                    } else {
                        self.b.binop_imm(BinOp::Add, lp, off)
                    };
                    let rva = if off == 0 {
                        rp
                    } else {
                        self.b.binop_imm(BinOp::Add, rp, off)
                    };
                    let lv = self.load_irval_from_addr(lva, val_field.ty, false);
                    let rv = self.load_irval_from_addr(rva, val_field.ty, false);
                    return self.emit_structural_eq(lv, rv, val_field.ty);
                }
                let packed = st.repr.packed.is_some();
                let res_slot = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(res_slot, z, StoreKind::I8);
                let bb_done = self.b.new_block();
                for fi in &st.fields {
                    let lfa = if fi.offset == 0 {
                        la
                    } else {
                        self.b.binop_imm(BinOp::Add, la, fi.offset as i64)
                    };
                    let rfa = if fi.offset == 0 {
                        ra
                    } else {
                        self.b.binop_imm(BinOp::Add, ra, fi.offset as i64)
                    };
                    let lv = self.load_irval_from_addr(lfa, fi.ty, packed);
                    let rv = self.load_irval_from_addr(rfa, fi.ty, packed);
                    let feq = self.emit_structural_eq(lv, rv, fi.ty);
                    let bb_next = self.b.new_block();
                    self.b.branch_nonzero(feq, bb_next, bb_done);
                    self.b.switch_to(bb_next);
                }
                let one = self.b.imm(1);
                self.b.store_local(res_slot, one, StoreKind::I8);
                self.b.jmp(bb_done);
                self.b.switch_to(bb_done);
                self.b.load_local(res_slot, LoadKind::U8)
            }
            TypeKind::Tuple(tt) => {
                let res_slot = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(res_slot, z, StoreKind::I8);
                let bb_done = self.b.new_block();
                for (i, &ety) in tt.elems.iter().enumerate() {
                    let off = tt.offsets[i] as i64;
                    let lea = if off == 0 {
                        la
                    } else {
                        self.b.binop_imm(BinOp::Add, la, off)
                    };
                    let rea = if off == 0 {
                        ra
                    } else {
                        self.b.binop_imm(BinOp::Add, ra, off)
                    };
                    let lv = self.load_irval_from_addr(lea, ety, false);
                    let rv = self.load_irval_from_addr(rea, ety, false);
                    let eeq = self.emit_structural_eq(lv, rv, ety);
                    let bb_next = self.b.new_block();
                    self.b.branch_nonzero(eeq, bb_next, bb_done);
                    self.b.switch_to(bb_next);
                }
                let one = self.b.imm(1);
                self.b.store_local(res_slot, one, StoreKind::I8);
                self.b.jmp(bb_done);
                self.b.switch_to(bb_done);
                self.b.load_local(res_slot, LoadKind::U8)
            }
            TypeKind::Enum(et) => {
                if let Some(niche) = et.niche {
                    let l_none = self.emit_niche_is_none(IrVal::Addr(la), Some(la), ty, niche);
                    let r_none = self.emit_niche_is_none(IrVal::Addr(ra), Some(ra), ty, niche);
                    let tag_eq = self.b.binop(BinOp::Eq, l_none, r_none);
                    let res_slot = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(res_slot, z, StoreKind::I8);
                    let bb_same_tag = self.b.new_block();
                    let bb_both_some = self.b.new_block();
                    let bb_both_none = self.b.new_block();
                    let bb_done = self.b.new_block();
                    self.b.branch_nonzero(tag_eq, bb_same_tag, bb_done);
                    self.b.switch_to(bb_same_tag);
                    self.b.branch_nonzero(l_none, bb_both_none, bb_both_some);
                    self.b.switch_to(bb_both_none);
                    for fi in &et.variants[niche.none_idx].fields {
                        if self.types().is_zero_sized(fi.ty) {
                            continue;
                        }
                        let lfa = if fi.offset == 0 {
                            la
                        } else {
                            self.b.binop_imm(BinOp::Add, la, fi.offset as i64)
                        };
                        let rfa = if fi.offset == 0 {
                            ra
                        } else {
                            self.b.binop_imm(BinOp::Add, ra, fi.offset as i64)
                        };
                        let lv = self.load_irval_from_addr(lfa, fi.ty, false);
                        let rv = self.load_irval_from_addr(rfa, fi.ty, false);
                        let feq = self.emit_structural_eq(lv, rv, fi.ty);
                        let bb_next = self.b.new_block();
                        self.b.branch_nonzero(feq, bb_next, bb_done);
                        self.b.switch_to(bb_next);
                    }
                    let one = self.b.imm(1);
                    self.b.store_local(res_slot, one, StoreKind::I8);
                    self.b.jmp(bb_done);
                    self.b.switch_to(bb_both_some);
                    for fi in &et.variants[niche.some_idx].fields {
                        if self.types().is_zero_sized(fi.ty) {
                            continue;
                        }
                        let lfa = if fi.offset == 0 {
                            la
                        } else {
                            self.b.binop_imm(BinOp::Add, la, fi.offset as i64)
                        };
                        let rfa = if fi.offset == 0 {
                            ra
                        } else {
                            self.b.binop_imm(BinOp::Add, ra, fi.offset as i64)
                        };
                        let lv = self.load_irval_from_addr(lfa, fi.ty, false);
                        let rv = self.load_irval_from_addr(rfa, fi.ty, false);
                        let feq = self.emit_structural_eq(lv, rv, fi.ty);
                        let bb_next = self.b.new_block();
                        self.b.branch_nonzero(feq, bb_next, bb_done);
                        self.b.switch_to(bb_next);
                    }
                    let one2 = self.b.imm(1);
                    self.b.store_local(res_slot, one2, StoreKind::I8);
                    self.b.jmp(bb_done);
                    self.b.switch_to(bb_done);
                    return self.b.load_local(res_slot, LoadKind::U8);
                }
                let tag_is_128 = matches!(
                    self.types().int_kind(et.tag_ty),
                    Some(IntKind::I128 | IntKind::U128)
                );
                let (ltag_pair, tag_eq) = if et.tag_ty == TY_UNIT || et.tagless_zst {
                    ((self.b.imm(0), self.b.imm(0)), self.b.imm(1))
                } else if tag_is_128 {
                    let (llo, lhi) = load_i128(&mut self.b, la);
                    let (rlo, rhi) = load_i128(&mut self.b, ra);
                    let eq = cmp128(&mut self.b, BinOpKind::Eq, llo, lhi, rlo, rhi, false);
                    ((llo, lhi), eq)
                } else {
                    let tag_lk = load_kind_for(self.types(), et.tag_ty);
                    let ltag = self.b.load(la, tag_lk);
                    let rtag = self.b.load(ra, tag_lk);
                    let eq = self.b.binop(BinOp::Eq, ltag, rtag);
                    ((ltag, self.b.imm(0)), eq)
                };
                if !et.has_payload {
                    return tag_eq;
                }
                let res_slot = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(res_slot, z, StoreKind::I8);
                let bb_payload = self.b.new_block();
                let bb_done = self.b.new_block();
                self.b.branch_nonzero(tag_eq, bb_payload, bb_done);
                self.b.switch_to(bb_payload);

                for v in &et.variants {
                    if v.fields.is_empty() {
                        continue;
                    }
                    let is_v = if tag_is_128 {
                        let (dlo, dhi) = imm_i128(&mut self.b, v.discriminant);
                        cmp128(
                            &mut self.b,
                            BinOpKind::Eq,
                            ltag_pair.0,
                            ltag_pair.1,
                            dlo,
                            dhi,
                            false,
                        )
                    } else {
                        let raw_disc = self.b.imm(v.discriminant as i64);
                        let disc_v = self.normalize_int(raw_disc, et.tag_ty);
                        self.b.binop(BinOp::Eq, ltag_pair.0, disc_v)
                    };
                    let bb_this = self.b.new_block();
                    let bb_next_v = self.b.new_block();
                    self.b.branch_nonzero(is_v, bb_this, bb_next_v);
                    self.b.switch_to(bb_this);
                    for fi in &v.fields {
                        let off = (et.payload_offset + fi.offset) as i64;
                        let lfa = if off == 0 {
                            la
                        } else {
                            self.b.binop_imm(BinOp::Add, la, off)
                        };
                        let rfa = if off == 0 {
                            ra
                        } else {
                            self.b.binop_imm(BinOp::Add, ra, off)
                        };
                        let lv = self.load_irval_from_addr(lfa, fi.ty, false);
                        let rv = self.load_irval_from_addr(rfa, fi.ty, false);
                        let feq = self.emit_structural_eq(lv, rv, fi.ty);
                        let bb_nf = self.b.new_block();
                        self.b.branch_nonzero(feq, bb_nf, bb_done);
                        self.b.switch_to(bb_nf);
                    }
                    let one = self.b.imm(1);
                    self.b.store_local(res_slot, one, StoreKind::I8);
                    self.b.jmp(bb_done);
                    self.b.switch_to(bb_next_v);
                }
                // Unit variants (no fields): tags already matched -> equal!
                let one = self.b.imm(1);
                self.b.store_local(res_slot, one, StoreKind::I8);
                self.b.jmp(bb_done);
                self.b.switch_to(bb_done);
                self.b.load_local(res_slot, LoadKind::U8)
            }
            TypeKind::Array { elem, len } => {
                if len == 0 {
                    return self.b.imm(1);
                }
                let res_slot = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(res_slot, z, StoreKind::I8);
                let idx_slot = self.b.alloc_synthetic_local();
                let zero64 = self.b.imm(0);
                self.b.store_local(idx_slot, zero64, StoreKind::I64);
                let len_v = self.b.imm(len as i64);
                let bb_head = self.b.new_block();
                let bb_body = self.b.new_block();
                let bb_ok = self.b.new_block();
                let bb_done = self.b.new_block();
                self.b.jmp(bb_head);

                self.b.switch_to(bb_head);
                let idx = self.b.load_local(idx_slot, LoadKind::I64);
                let more = self.b.binop(BinOp::Ult, idx, len_v);
                self.b.branch_nonzero(more, bb_body, bb_ok);

                self.b.switch_to(bb_body);
                let esz = self.types().size_of(elem) as i64;
                let off = if esz == 1 {
                    idx
                } else {
                    self.b.binop_imm(BinOp::Mul, idx, esz)
                };
                let lea = self.b.binop(BinOp::Add, la, off);
                let rea = self.b.binop(BinOp::Add, ra, off);
                let lv = self.load_irval_from_addr(lea, elem, false);
                let rv = self.load_irval_from_addr(rea, elem, false);
                let eeq = self.emit_structural_eq(lv, rv, elem);
                let bb_step = self.b.new_block();
                self.b.branch_nonzero(eeq, bb_step, bb_done);

                self.b.switch_to(bb_step);
                let next = self.b.binop_imm(BinOp::Add, idx, 1);
                self.b.store_local(idx_slot, next, StoreKind::I64);
                self.b.jmp(bb_head);

                self.b.switch_to(bb_ok);
                let one = self.b.imm(1);
                self.b.store_local(res_slot, one, StoreKind::I8);
                self.b.jmp(bb_done);

                self.b.switch_to(bb_done);
                self.b.load_local(res_slot, LoadKind::U8)
            }
            _ => {
                let sz = self.b.imm(self.types().size_of(ty) as i64);
                let c32 = self.emit_memcmp_call(la, ra, sz);
                self.b.binop_imm(BinOp::Eq, c32, 0)
            }
        }
    }

    pub(super) fn emit_structural_ord(
        &mut self,
        op: BinOpKind,
        lhs: IrVal,
        rhs: IrVal,
        ty: TypeId,
    ) -> ValueId {
        let code = self.emit_partial_cmp_code(lhs, rhs, ty);
        match op {
            BinOpKind::Lt => self.b.binop_imm(BinOp::Eq, code, -1),
            BinOpKind::Gt => self.b.binop_imm(BinOp::Eq, code, 1),
            BinOpKind::Le => {
                let lt = self.b.binop_imm(BinOp::Eq, code, -1);
                let eq = self.b.binop_imm(BinOp::Eq, code, 0);
                self.b.binop(BinOp::Or, lt, eq)
            }
            BinOpKind::Ge => {
                let gt = self.b.binop_imm(BinOp::Eq, code, 1);
                let eq = self.b.binop_imm(BinOp::Eq, code, 0);
                self.b.binop(BinOp::Or, gt, eq)
            }
            _ => self.b.imm(0),
        }
    }

    /// Emit a 4-way partial-ordering comparison returning signed i8 in a register:
    /// `-1` = Less, `0` = Equal, `1` = Greater, `2` = Unordered (e.g. FP NaN).
    pub(super) fn emit_partial_cmp_code(&mut self, lhs: IrVal, rhs: IrVal, ty: TypeId) -> ValueId {
        if self.types().is_zero_sized(ty) {
            return self.b.imm(0);
        }
        if self.types().is_float(ty) {
            let l = self.as_scalar(lhs, ty);
            let r = self.as_scalar(rhs, ty);
            let is_lt = self.b.binop(BinOp::Flt, l, r);
            let is_gt = self.b.binop(BinOp::Fgt, l, r);
            let is_eq = self.b.binop(BinOp::Feq, l, r);
            let res_slot = self.b.alloc_synthetic_local();
            let unord = self.b.imm(2);
            self.b.store_local(res_slot, unord, StoreKind::I8);
            let bb_lt = self.b.new_block();
            let bb_chk_gt = self.b.new_block();
            let bb_gt = self.b.new_block();
            let bb_chk_eq = self.b.new_block();
            let bb_eq = self.b.new_block();
            let bb_done = self.b.new_block();
            self.b.branch_nonzero(is_lt, bb_lt, bb_chk_gt);
            self.b.switch_to(bb_lt);
            let neg1 = self.b.imm(-1);
            self.b.store_local(res_slot, neg1, StoreKind::I8);
            self.b.jmp(bb_done);
            self.b.switch_to(bb_chk_gt);
            self.b.branch_nonzero(is_gt, bb_gt, bb_chk_eq);
            self.b.switch_to(bb_gt);
            let pos1 = self.b.imm(1);
            self.b.store_local(res_slot, pos1, StoreKind::I8);
            self.b.jmp(bb_done);
            self.b.switch_to(bb_chk_eq);
            self.b.branch_nonzero(is_eq, bb_eq, bb_done);
            self.b.switch_to(bb_eq);
            let zero = self.b.imm(0);
            self.b.store_local(res_slot, zero, StoreKind::I8);
            self.b.jmp(bb_done);
            self.b.switch_to(bb_done);
            return self.b.load_local(res_slot, LoadKind::I8);
        }
        if matches!(
            self.types().int_kind(ty),
            Some(IntKind::I128 | IntKind::U128)
        ) {
            let signed = self.types().is_signed_int(ty);
            let la = self.materialize_addr(lhs, ty);
            let ra = self.materialize_addr(rhs, ty);
            let (alo, ahi) = load_i128(&mut self.b, la);
            let (blo, bhi) = load_i128(&mut self.b, ra);
            let lt = cmp128(&mut self.b, BinOpKind::Lt, alo, ahi, blo, bhi, signed);
            let gt = cmp128(&mut self.b, BinOpKind::Gt, alo, ahi, blo, bhi, signed);
            return self.b.binop(BinOp::Sub, gt, lt);
        }
        if self.types().is_str_ref(ty) {
            let la = self.materialize_addr(lhs, ty);
            let ra = self.materialize_addr(rhs, ty);
            let lp = self.b.load(la, LoadKind::I64);
            let lla = self.b.binop_imm(BinOp::Add, la, 8);
            let ll = self.b.load(lla, LoadKind::I64);
            let rp = self.b.load(ra, LoadKind::I64);
            let rla = self.b.binop_imm(BinOp::Add, ra, 8);
            let rl = self.b.load(rla, LoadKind::I64);
            let l_lt_r = self.b.binop(BinOp::Ult, ll, rl);
            let min_slot = self.b.alloc_synthetic_local();
            self.b.store_local(min_slot, rl, StoreKind::I64);
            let bb_lmin = self.b.new_block();
            let bb_mc = self.b.new_block();
            self.b.branch_nonzero(l_lt_r, bb_lmin, bb_mc);
            self.b.switch_to(bb_lmin);
            self.b.store_local(min_slot, ll, StoreKind::I64);
            self.b.jmp(bb_mc);
            self.b.switch_to(bb_mc);
            let min_len = self.b.load_local(min_slot, LoadKind::I64);
            let c32 = self.emit_memcmp_call(lp, rp, min_len);
            let c_lt = self.b.binop_imm(BinOp::Lt, c32, 0);
            let c_gt = self.b.binop_imm(BinOp::Gt, c32, 0);
            let c_code = self.b.binop(BinOp::Sub, c_gt, c_lt);
            let len_gt = self.b.binop(BinOp::Ugt, ll, rl);
            let len_code = self.b.binop(BinOp::Sub, len_gt, l_lt_r);
            let c_nz = self.b.binop_imm(BinOp::Ne, c32, 0);
            let res_slot = self.b.alloc_synthetic_local();
            self.b.store_local(res_slot, len_code, StoreKind::I8);
            let bb_use_c = self.b.new_block();
            let bb_done = self.b.new_block();
            self.b.branch_nonzero(c_nz, bb_use_c, bb_done);
            self.b.switch_to(bb_use_c);
            self.b.store_local(res_slot, c_code, StoreKind::I8);
            self.b.jmp(bb_done);
            self.b.switch_to(bb_done);
            return self.b.load_local(res_slot, LoadKind::I8);
        }
        match self.types().get(ty).clone() {
            TypeKind::Ref { inner, .. } => {
                if let TypeKind::Slice(elem) = self.types().get(inner).clone() {
                    let la = self.materialize_addr(lhs, ty);
                    let ra = self.materialize_addr(rhs, ty);
                    let lp = self.b.load(la, LoadKind::I64);
                    let lla = self.b.binop_imm(BinOp::Add, la, 8);
                    let ll = self.b.load(lla, LoadKind::I64);
                    let rp = self.b.load(ra, LoadKind::I64);
                    let rla = self.b.binop_imm(BinOp::Add, ra, 8);
                    let rl = self.b.load(rla, LoadKind::I64);
                    let esz = self.types().size_of(elem) as i64;
                    let idx_slot = self.b.alloc_synthetic_local();
                    let res_slot = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(idx_slot, z, StoreKind::I64);
                    let l_lt_r = self.b.binop(BinOp::Ult, ll, rl);
                    let l_gt_r = self.b.binop(BinOp::Ugt, ll, rl);
                    let len_code = self.b.binop(BinOp::Sub, l_gt_r, l_lt_r);
                    self.b.store_local(res_slot, len_code, StoreKind::I8);
                    let bb_hdr = self.b.new_block();
                    let bb_body = self.b.new_block();
                    let bb_set = self.b.new_block();
                    let bb_next = self.b.new_block();
                    let bb_done = self.b.new_block();
                    self.b.jmp(bb_hdr);
                    self.b.switch_to(bb_hdr);
                    let idx = self.b.load_local(idx_slot, LoadKind::I64);
                    let in_l = self.b.binop(BinOp::Ult, idx, ll);
                    let in_r = self.b.binop(BinOp::Ult, idx, rl);
                    let both = self.b.binop(BinOp::And, in_l, in_r);
                    self.b.branch_nonzero(both, bb_body, bb_done);
                    self.b.switch_to(bb_body);
                    let off = if esz == 1 {
                        idx
                    } else {
                        self.b.binop_imm(BinOp::Mul, idx, esz)
                    };
                    let ea_l = self.b.binop(BinOp::Add, lp, off);
                    let ea_r = self.b.binop(BinOp::Add, rp, off);
                    let lv = self.load_irval_from_addr(ea_l, elem, false);
                    let rv = self.load_irval_from_addr(ea_r, elem, false);
                    let ec = self.emit_partial_cmp_code(lv, rv, elem);
                    let c_slot = self.b.alloc_synthetic_local();
                    self.b.store_local(c_slot, ec, StoreKind::I8);
                    let nz = self.b.binop_imm(BinOp::Ne, ec, 0);
                    self.b.branch_nonzero(nz, bb_set, bb_next);
                    self.b.switch_to(bb_set);
                    let sc = self.b.load_local(c_slot, LoadKind::I8);
                    self.b.store_local(res_slot, sc, StoreKind::I8);
                    self.b.jmp(bb_done);
                    self.b.switch_to(bb_next);
                    let nxt = self.b.binop_imm(BinOp::Add, idx, 1);
                    self.b.store_local(idx_slot, nxt, StoreKind::I64);
                    self.b.jmp(bb_hdr);
                    self.b.switch_to(bb_done);
                    return self.b.load_local(res_slot, LoadKind::I8);
                }
                let lp = self.as_scalar(lhs, ty);
                let rp = self.as_scalar(rhs, ty);
                let lv = self.load_irval_from_addr(lp, inner, false);
                let rv = self.load_irval_from_addr(rp, inner, false);
                self.emit_partial_cmp_code(lv, rv, inner)
            }
            TypeKind::Struct(st) => {
                if st.fields.is_empty() {
                    return self.b.imm(0);
                }
                let packed = st.repr.packed.is_some();
                let la = self.materialize_addr(lhs, ty);
                let ra = self.materialize_addr(rhs, ty);
                let res_slot = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(res_slot, z, StoreKind::I8);
                let bb_done = self.b.new_block();
                for fi in &st.fields {
                    let lfa = if fi.offset == 0 {
                        la
                    } else {
                        self.b.binop_imm(BinOp::Add, la, fi.offset as i64)
                    };
                    let rfa = if fi.offset == 0 {
                        ra
                    } else {
                        self.b.binop_imm(BinOp::Add, ra, fi.offset as i64)
                    };
                    let lv = self.load_irval_from_addr(lfa, fi.ty, packed);
                    let rv = self.load_irval_from_addr(rfa, fi.ty, packed);
                    let fc = self.emit_partial_cmp_code(lv, rv, fi.ty);
                    self.b.store_local(res_slot, fc, StoreKind::I8);
                    let nz = self.b.binop_imm(BinOp::Ne, fc, 0);
                    let bb_next = self.b.new_block();
                    self.b.branch_nonzero(nz, bb_done, bb_next);
                    self.b.switch_to(bb_next);
                }
                self.b.jmp(bb_done);
                self.b.switch_to(bb_done);
                self.b.load_local(res_slot, LoadKind::I8)
            }
            TypeKind::Tuple(tt) => {
                if tt.elems.is_empty() {
                    return self.b.imm(0);
                }
                let la = self.materialize_addr(lhs, ty);
                let ra = self.materialize_addr(rhs, ty);
                let res_slot = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(res_slot, z, StoreKind::I8);
                let bb_done = self.b.new_block();
                for (&off, &ety) in tt.offsets.iter().zip(tt.elems.iter()) {
                    let lea = if off == 0 {
                        la
                    } else {
                        self.b.binop_imm(BinOp::Add, la, off as i64)
                    };
                    let rea = if off == 0 {
                        ra
                    } else {
                        self.b.binop_imm(BinOp::Add, ra, off as i64)
                    };
                    let lv = self.load_irval_from_addr(lea, ety, false);
                    let rv = self.load_irval_from_addr(rea, ety, false);
                    let ec = self.emit_partial_cmp_code(lv, rv, ety);
                    self.b.store_local(res_slot, ec, StoreKind::I8);
                    let nz = self.b.binop_imm(BinOp::Ne, ec, 0);
                    let bb_next = self.b.new_block();
                    self.b.branch_nonzero(nz, bb_done, bb_next);
                    self.b.switch_to(bb_next);
                }
                self.b.jmp(bb_done);
                self.b.switch_to(bb_done);
                self.b.load_local(res_slot, LoadKind::I8)
            }
            TypeKind::Array { elem, len } => {
                if len == 0 {
                    return self.b.imm(0);
                }
                let la = self.materialize_addr(lhs, ty);
                let ra = self.materialize_addr(rhs, ty);
                let esz = self.types().size_of(elem) as i64;
                let res_slot = self.b.alloc_synthetic_local();
                let idx_slot = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(res_slot, z, StoreKind::I8);
                self.b.store_local(idx_slot, z, StoreKind::I64);
                let bb_hdr = self.b.new_block();
                let bb_body = self.b.new_block();
                let bb_next = self.b.new_block();
                let bb_done = self.b.new_block();
                self.b.jmp(bb_hdr);
                self.b.switch_to(bb_hdr);
                let idx = self.b.load_local(idx_slot, LoadKind::I64);
                let in_b = self.b.binop_imm(BinOp::Ult, idx, len as i64);
                self.b.branch_nonzero(in_b, bb_body, bb_done);
                self.b.switch_to(bb_body);
                let off = if esz == 1 {
                    idx
                } else {
                    self.b.binop_imm(BinOp::Mul, idx, esz)
                };
                let lea = self.b.binop(BinOp::Add, la, off);
                let rea = self.b.binop(BinOp::Add, ra, off);
                let lv = self.load_irval_from_addr(lea, elem, false);
                let rv = self.load_irval_from_addr(rea, elem, false);
                let ec = self.emit_partial_cmp_code(lv, rv, elem);
                self.b.store_local(res_slot, ec, StoreKind::I8);
                let nz = self.b.binop_imm(BinOp::Ne, ec, 0);
                self.b.branch_nonzero(nz, bb_done, bb_next);
                self.b.switch_to(bb_next);
                let nxt = self.b.binop_imm(BinOp::Add, idx, 1);
                self.b.store_local(idx_slot, nxt, StoreKind::I64);
                self.b.jmp(bb_hdr);
                self.b.switch_to(bb_done);
                self.b.load_local(res_slot, LoadKind::I8)
            }
            TypeKind::Enum(et) => {
                if let Some(niche) = et.niche {
                    let l_none = self.emit_niche_is_none(lhs, None, ty, niche);
                    let r_none = self.emit_niche_is_none(rhs, None, ty, niche);
                    let l_some = self.b.binop_imm(BinOp::Eq, l_none, 0);
                    let r_some = self.b.binop_imm(BinOp::Eq, r_none, 0);
                    let some_gt_none = et.variants[niche.some_idx].discriminant
                        > et.variants[niche.none_idx].discriminant;
                    let t_lt = self.b.binop(BinOp::Ult, l_some, r_some);
                    let t_gt = self.b.binop(BinOp::Ugt, l_some, r_some);
                    let t_code = if some_gt_none {
                        self.b.binop(BinOp::Sub, t_gt, t_lt)
                    } else {
                        self.b.binop(BinOp::Sub, t_lt, t_gt)
                    };
                    let res_slot = self.b.alloc_synthetic_local();
                    self.b.store_local(res_slot, t_code, StoreKind::I8);
                    let t_eq = self.b.binop(BinOp::Eq, l_some, r_some);
                    let bb_same = self.b.new_block();
                    let bb_both_some = self.b.new_block();
                    let bb_both_none = self.b.new_block();
                    let bb_done = self.b.new_block();
                    self.b.branch_nonzero(t_eq, bb_same, bb_done);
                    self.b.switch_to(bb_same);
                    self.b.branch_nonzero(l_some, bb_both_some, bb_both_none);
                    let enum_is_agg = self.types().is_aggregate(ty);
                    for (bb_var, vidx) in [
                        (bb_both_some, niche.some_idx),
                        (bb_both_none, niche.none_idx),
                    ] {
                        self.b.switch_to(bb_var);
                        let has_non_zst = et.variants[vidx]
                            .fields
                            .iter()
                            .any(|f| !self.types().is_zero_sized(f.ty));
                        if has_non_zst {
                            let (la_opt, ra_opt) = if enum_is_agg {
                                (
                                    Some(self.materialize_addr(lhs, ty)),
                                    Some(self.materialize_addr(rhs, ty)),
                                )
                            } else {
                                (None, None)
                            };
                            for fi in &et.variants[vidx].fields {
                                if self.types().is_zero_sized(fi.ty) {
                                    continue;
                                }
                                let (lv, rv) = if let (Some(la), Some(ra)) = (la_opt, ra_opt) {
                                    let lfa = if fi.offset == 0 {
                                        la
                                    } else {
                                        self.b.binop_imm(BinOp::Add, la, fi.offset as i64)
                                    };
                                    let rfa = if fi.offset == 0 {
                                        ra
                                    } else {
                                        self.b.binop_imm(BinOp::Add, ra, fi.offset as i64)
                                    };
                                    (
                                        self.load_irval_from_addr(lfa, fi.ty, false),
                                        self.load_irval_from_addr(rfa, fi.ty, false),
                                    )
                                } else {
                                    (
                                        IrVal::Scalar(self.as_scalar(lhs, fi.ty)),
                                        IrVal::Scalar(self.as_scalar(rhs, fi.ty)),
                                    )
                                };
                                let fc = self.emit_partial_cmp_code(lv, rv, fi.ty);
                                self.b.store_local(res_slot, fc, StoreKind::I8);
                                let nz = self.b.binop_imm(BinOp::Ne, fc, 0);
                                let bb_next = self.b.new_block();
                                self.b.branch_nonzero(nz, bb_done, bb_next);
                                self.b.switch_to(bb_next);
                            }
                        }
                        self.b.jmp(bb_done);
                    }
                    self.b.switch_to(bb_done);
                    return self.b.load_local(res_slot, LoadKind::I8);
                }
                let tag_is_128 = matches!(
                    self.types().int_kind(et.tag_ty),
                    Some(IntKind::I128 | IntKind::U128)
                );
                let signed = self.types().is_signed_int(et.tag_ty);
                let lt_op = if signed { BinOp::Lt } else { BinOp::Ult };
                let gt_op = if signed { BinOp::Gt } else { BinOp::Ugt };
                if !et.has_payload {
                    if tag_is_128 {
                        let la = self.materialize_addr(lhs, ty);
                        let ra = self.materialize_addr(rhs, ty);
                        let (llo, lhi) = load_i128(&mut self.b, la);
                        let (rlo, rhi) = load_i128(&mut self.b, ra);
                        let is_lt = cmp128(&mut self.b, BinOpKind::Lt, llo, lhi, rlo, rhi, signed);
                        let is_gt = cmp128(&mut self.b, BinOpKind::Gt, llo, lhi, rlo, rhi, signed);
                        return self.b.binop(BinOp::Sub, is_gt, is_lt);
                    }
                    let lt = self.as_scalar(lhs, et.tag_ty);
                    let rt = self.as_scalar(rhs, et.tag_ty);
                    let is_lt = self.b.binop(lt_op, lt, rt);
                    let is_gt = self.b.binop(gt_op, lt, rt);
                    return self.b.binop(BinOp::Sub, is_gt, is_lt);
                }
                let la = self.materialize_addr(lhs, ty);
                let ra = self.materialize_addr(rhs, ty);
                let (ltag_pair, t_lt, t_gt, t_eq) = if et.tag_ty == TY_UNIT || et.tagless_zst {
                    let z = self.b.imm(0);
                    ((z, z), z, z, self.b.imm(1))
                } else if tag_is_128 {
                    let (llo, lhi) = load_i128(&mut self.b, la);
                    let (rlo, rhi) = load_i128(&mut self.b, ra);
                    let is_lt = cmp128(&mut self.b, BinOpKind::Lt, llo, lhi, rlo, rhi, signed);
                    let is_gt = cmp128(&mut self.b, BinOpKind::Gt, llo, lhi, rlo, rhi, signed);
                    let is_eq = cmp128(&mut self.b, BinOpKind::Eq, llo, lhi, rlo, rhi, false);
                    ((llo, lhi), is_lt, is_gt, is_eq)
                } else {
                    let lk = load_kind_for(self.types(), et.tag_ty);
                    let ltag = self.b.load(la, lk);
                    let rtag = self.b.load(ra, lk);
                    let is_lt = self.b.binop(lt_op, ltag, rtag);
                    let is_gt = self.b.binop(gt_op, ltag, rtag);
                    let is_eq = self.b.binop(BinOp::Eq, ltag, rtag);
                    ((ltag, self.b.imm(0)), is_lt, is_gt, is_eq)
                };
                let t_code = self.b.binop(BinOp::Sub, t_gt, t_lt);
                let res_slot = self.b.alloc_synthetic_local();
                self.b.store_local(res_slot, t_code, StoreKind::I8);
                let bb_payload = self.b.new_block();
                let bb_done = self.b.new_block();
                self.b.branch_nonzero(t_eq, bb_payload, bb_done);
                self.b.switch_to(bb_payload);
                for v in &et.variants {
                    if v.fields.is_empty() {
                        continue;
                    }
                    let is_v = if tag_is_128 {
                        let (dlo, dhi) = imm_i128(&mut self.b, v.discriminant);
                        cmp128(
                            &mut self.b,
                            BinOpKind::Eq,
                            ltag_pair.0,
                            ltag_pair.1,
                            dlo,
                            dhi,
                            false,
                        )
                    } else {
                        let raw_d = self.b.imm(v.discriminant as i64);
                        let dv = self.normalize_int(raw_d, et.tag_ty);
                        self.b.binop(BinOp::Eq, ltag_pair.0, dv)
                    };
                    let bb_v = self.b.new_block();
                    let bb_next_v = self.b.new_block();
                    self.b.branch_nonzero(is_v, bb_v, bb_next_v);
                    self.b.switch_to(bb_v);
                    for fi in &v.fields {
                        let off = (et.payload_offset + fi.offset) as i64;
                        let lfa = if off == 0 {
                            la
                        } else {
                            self.b.binop_imm(BinOp::Add, la, off)
                        };
                        let rfa = if off == 0 {
                            ra
                        } else {
                            self.b.binop_imm(BinOp::Add, ra, off)
                        };
                        let lv = self.load_irval_from_addr(lfa, fi.ty, false);
                        let rv = self.load_irval_from_addr(rfa, fi.ty, false);
                        let fc = self.emit_partial_cmp_code(lv, rv, fi.ty);
                        self.b.store_local(res_slot, fc, StoreKind::I8);
                        let nz = self.b.binop_imm(BinOp::Ne, fc, 0);
                        let bb_nf = self.b.new_block();
                        self.b.branch_nonzero(nz, bb_done, bb_nf);
                        self.b.switch_to(bb_nf);
                    }
                    self.b.jmp(bb_done);
                    self.b.switch_to(bb_next_v);
                }
                self.b.jmp(bb_done);
                self.b.switch_to(bb_done);
                self.b.load_local(res_slot, LoadKind::I8)
            }
            _ => {
                let signed = self.types().is_signed_int(ty);
                let l = self.as_scalar(lhs, ty);
                let r = self.as_scalar(rhs, ty);
                let is_lt = self
                    .b
                    .binop(if signed { BinOp::Lt } else { BinOp::Ult }, l, r);
                let is_gt = self
                    .b
                    .binop(if signed { BinOp::Gt } else { BinOp::Ugt }, l, r);
                self.b.binop(BinOp::Sub, is_gt, is_lt)
            }
        }
    }
}
