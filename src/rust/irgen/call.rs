//! Direct, extern, and indirect call lowering plus `printf`-style format printing.

use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{ArgWidths, BinOp, FpMask, LoadKind, StoreKind, ValueId};
use crate::rust::hir::*;
use crate::rust::types::*;

use super::expr::{FnIrGen, IrVal};
use super::int128::load_i128;
use super::{AbiSig, load_kind_for, store_kind_for};

pub(super) enum CallTarget {
    Direct(usize),
    ExtBinding(i64),
    Indirect(ValueId),
}

impl<'a, 'b> FnIrGen<'a, 'b> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_call_common(
        &mut self,
        target: CallTarget,
        abi: &AbiSig,
        param_tys: &[TypeId],
        args: &[HirExpr],
        ret_ty: TypeId,
        is_variadic: bool,
        conv: CallConv,
        ret_dst_slot: Option<i64>,
    ) -> IrVal {
        self.emit_call_with_first_ptr(
            target,
            abi,
            param_tys,
            None,
            args,
            ret_ty,
            is_variadic,
            conv,
            ret_dst_slot,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_call_with_first_ptr(
        &mut self,
        target: CallTarget,
        abi: &AbiSig,
        param_tys: &[TypeId],
        first_raw_ptr: Option<ValueId>,
        args: &[HirExpr],
        ret_ty: TypeId,
        is_variadic: bool,
        conv: CallConv,
        ret_dst_slot: Option<i64>,
    ) -> IrVal {
        let mut call_args = Vec::new();
        let mut arg_aggs: Vec<Option<u32>> = Vec::new();
        let mut fp_mask = FpMask::EMPTY;
        let mut widths = ArgWidths::default();

        let mut ret_slot = None;
        if abi.ret_abi.is_out_ptr() {
            let slot = ret_dst_slot.unwrap_or_else(|| self.alloc_temp_slot(ret_ty));
            call_args.push(self.local_addr_tracked(slot));
            arg_aggs.push(None);
            widths.set(0, 8);
            ret_slot = Some(slot);
        }

        let prev_ext = self.let_extend_scope.take();
        let mut abi_idx = usize::from(abi.ret_abi.is_out_ptr());
        let param_offset = usize::from(first_raw_ptr.is_some());
        if let Some(p0) = first_raw_ptr {
            let arg_pos = call_args.len();
            if let Some(desc) = abi.param_agg_descs.get(abi_idx).cloned().flatten() {
                let slot = self.alloc_temp_slot(TY_U64);
                let addr = self.local_addr_tracked(slot);
                self.b.store(addr, p0, StoreKind::I64);
                call_args.push(addr);
                arg_aggs.push(Some(self.b.intern_agg_desc(desc)));
            } else {
                call_args.push(p0);
                arg_aggs.push(None);
            }
            widths.set(arg_pos, 8);
            abi_idx += 1;
        }
        let last_write = args.iter().rposition(HirExpr::may_write).unwrap_or(0);
        for (i, arg_expr) in args.iter().enumerate() {
            let val = self.eval_operand(arg_expr, i < last_write);
            if self.terminated {
                self.let_extend_scope = prev_ext;
                return IrVal::Void;
            }
            let aty = param_tys
                .get(i + param_offset)
                .copied()
                .unwrap_or(arg_expr.ty);
            if self.types().is_zero_sized(aty) {
                continue;
            }
            let arg_pos = call_args.len();
            let abi_aty = self.types().unwrap_transparent_abi(aty);
            if self.types().is_aggregate(abi_aty) {
                let addr = self.materialize_addr(val, aty);
                let desc_opt = abi
                    .param_agg_descs
                    .get(abi_idx)
                    .cloned()
                    .flatten()
                    .map(|d| self.b.intern_agg_desc(d));
                call_args.push(addr);
                arg_aggs.push(desc_opt);
                widths.set(arg_pos, 8);
            } else if let Some(fk) = self.types().float_kind(abi_aty) {
                let mut fv = self.as_scalar(val, abi_aty);
                // C variadic default argument promotion promotes `f32` -> `f64`.
                let promote_f64 = is_variadic && i >= param_tys.len() && fk == FloatKind::F32;
                let wbytes = if promote_f64 {
                    fv = self.b.fp_widen_to_f64(fv);
                    8
                } else {
                    fk.bytes() as u32
                };
                fp_mask.set(arg_pos);
                call_args.push(fv);
                arg_aggs.push(None);
                widths.set(arg_pos, wbytes);
            } else {
                let sv = self.as_scalar(val, abi_aty);
                let lk = load_kind_for(self.types(), abi_aty);
                call_args.push(sv);
                arg_aggs.push(None);
                widths.set(arg_pos, lk.bytes() as u32);
            }
            abi_idx += 1;
        }
        self.let_extend_scope = prev_ext;

        let fixed_count = if is_variadic {
            param_tys
                .iter()
                .filter(|&&t| !self.types().is_zero_sized(t))
                .count()
                + usize::from(abi.ret_abi.is_out_ptr())
        } else {
            call_args.len()
        };

        let call_v = match target {
            CallTarget::Direct(pc) => {
                self.b
                    .call(pc, call_args, fixed_count, abi.ret_is_fp, fp_mask, conv)
            }
            CallTarget::ExtBinding(bidx) => {
                self.b.call_ext(bidx, call_args, fp_mask, abi.ret_is_fp)
            }
            CallTarget::Indirect(fptr) => self.b.call_indirect(
                fptr,
                call_args,
                is_variadic,
                fixed_count,
                abi.ret_is_fp,
                fp_mask,
                conv,
            ),
        };

        self.b.set_call_arg_widths(call_v, widths);
        if is_variadic {
            self.b.set_call_variadic(call_v, fixed_count);
        }
        if arg_aggs.iter().any(Option::is_some) {
            self.b.set_call_arg_aggs(call_v, arg_aggs);
        }
        if let Some(desc) = abi.ret_abi.agg_desc() {
            let slot = ret_dst_slot.unwrap_or_else(|| self.alloc_temp_slot(ret_ty));
            let idx = self.b.intern_agg_desc(desc.clone());
            self.b.set_call_ret_agg(call_v, idx, slot);
            ret_slot = Some(slot);
        }

        if self.types().is_zero_sized(ret_ty) {
            IrVal::Void
        } else if let Some(slot) = ret_slot {
            IrVal::Addr(self.local_addr_tracked(slot))
        } else {
            let abi_ret = self.types().unwrap_transparent_abi(ret_ty);
            let norm_ty = match self.types().get(abi_ret) {
                TypeKind::Enum(e) if !e.has_payload => e.tag_ty,
                TypeKind::Enum(e) if e.niche.is_some_and(|n| n.is_scalar(self.types(), e.size)) => {
                    e.niche.unwrap().niche_ty
                }
                _ => abi_ret,
            };
            let v = if abi_ret == TY_F32 {
                self.b.mark_f32(call_v)
            } else if self.types().is_int(norm_ty) || norm_ty == TY_BOOL {
                self.normalize_int(call_v, norm_ty)
            } else {
                call_v
            };
            if self.types().is_aggregate(ret_ty) {
                let slot = ret_dst_slot.unwrap_or_else(|| self.alloc_temp_slot(ret_ty));
                let addr = self.local_addr_tracked(slot);
                self.b.store(addr, v, store_kind_for(self.types(), abi_ret));
                IrVal::Addr(addr)
            } else {
                IrVal::Scalar(v)
            }
        }
    }

    pub(super) fn emit_format_print(
        &mut self,
        stderr: bool,
        newline: bool,
        fmt: &str,
        args: &[HirExpr],
    ) {
        let mut eval_args: Vec<(IrVal, TypeId)> = Vec::with_capacity(args.len());
        for a in args {
            let v = self.eval_expr(a);
            if self.terminated {
                return;
            }
            eval_args.push((v, a.ty));
        }

        // Parse Rust format string into literal chunks and `{...}` placeholders.
        let bytes = fmt.as_bytes();
        let mut i = 0;
        let mut arg_idx = 0usize;
        let mut c_fmt = String::new();
        let mut c_args: Vec<(ValueId, bool /*is_fp*/, u32 /*width*/)> = Vec::new();

        while i < bytes.len() {
            if bytes[i] == b'{' {
                if i + 1 < bytes.len() && bytes[i + 1] == b'{' {
                    c_fmt.push('{');
                    i += 2;
                    continue;
                }
                let start = i + 1;
                while i < bytes.len() && bytes[i] != b'}' {
                    i += 1;
                }
                let spec = &fmt[start..i.min(bytes.len())];
                if i < bytes.len() {
                    i += 1;
                }
                if let Some(&(val, aty)) = eval_args.get(arg_idx) {
                    arg_idx += 1;
                    self.push_printf_arg(spec, val, aty, &mut c_fmt, &mut c_args);
                }
            } else if bytes[i] == b'}' && i + 1 < bytes.len() && bytes[i + 1] == b'}' {
                c_fmt.push('}');
                i += 2;
            } else if bytes[i] == b'%' {
                c_fmt.push_str("%%");
                i += 1;
            } else {
                let ch = fmt[i..].chars().next().unwrap();
                c_fmt.push(ch);
                i += ch.len_utf8();
            }
        }
        if newline {
            c_fmt.push('\n');
        }

        if stderr {
            if c_args.is_empty() {
                self.emit_write_stderr_bytes(c_fmt.as_bytes());
                return;
            }
            // Write single `&str` / `String` / `&String` directly to fd 2 without a stack buffer cap.
            if eval_args.len() == 1 && fmt == "{}" {
                let (val, aty) = eval_args[0];
                let direct_str_addr = match self.types().get(aty) {
                    TypeKind::Ref { inner: TY_STR, .. } => Some(self.materialize_addr(val, aty)),
                    TypeKind::Struct(st) if st.name == "String" && st.size == 24 => {
                        Some(self.materialize_addr(val, aty))
                    }
                    TypeKind::Ref { inner, .. }
                        if matches!(
                            self.types().get(*inner),
                            TypeKind::Struct(st) if st.name == "String" && st.size == 24
                        ) =>
                    {
                        Some(self.as_scalar(val, aty))
                    }
                    _ => None,
                };
                if let Some(a) = direct_str_addr {
                    let ptr = self.b.load(a, LoadKind::I64);
                    let la = self.b.binop_imm(BinOp::Add, a, 8);
                    let len = self.b.load(la, LoadKind::I64);
                    let write_name = if self.m.target.is_windows() {
                        "_write"
                    } else {
                        "write"
                    };
                    let wb = self.m.ensure_c_binding(write_name);
                    let fd = self.b.imm(2);
                    let mut ww = ArgWidths::default();
                    ww.set(0, 4);
                    ww.set(1, 8);
                    ww.set(2, if self.m.target.is_windows() { 4 } else { 8 });
                    let wc = self
                        .b
                        .call_ext(wb, vec![fd, ptr, len], FpMask::EMPTY, false);
                    self.b.set_call_arg_widths(wc, ww);
                    if newline {
                        self.emit_write_stderr_bytes(b"\n");
                    }
                    return;
                }
            }
            // Format via `snprintf` into a 512-byte stack buffer, spilling to heap when needed.
            let buf_slot = self.b.alloc_synthetic_struct(512, 8);
            let buf_ptr = self.b.local_addr(buf_slot);
            let cap = self.b.imm(512);
            let fmt_off = self.m.intern_bytes(c_fmt.as_bytes(), true);
            let fmt_ptr = self.b.imm_data(fmt_off);

            let mut all_args = vec![buf_ptr, cap, fmt_ptr];
            let mut fp_mask = FpMask::EMPTY;
            let mut w = ArgWidths::default();
            w.set(0, 8);
            w.set(1, 8);
            w.set(2, 8);
            for (v, is_fp, wb) in c_args {
                let pos = all_args.len();
                if is_fp {
                    fp_mask.set(pos);
                }
                w.set(pos, wb);
                all_args.push(v);
            }
            let n = if self.m.target.is_windows() {
                let pc = self
                    .m
                    .ensure_extern_c_fn_pc("snprintf", super::Ty::Int as i64, true);
                self.b.call(
                    pc,
                    all_args.clone(),
                    3,
                    false,
                    fp_mask.clone(),
                    CallConv::Target,
                )
            } else {
                let snp = self.m.ensure_c_binding("snprintf");
                self.b
                    .call_ext(snp, all_args.clone(), fp_mask.clone(), false)
            };
            self.b.set_call_arg_widths(n, w);
            self.b.set_call_variadic(n, 3);
            let n32 = self.b.extend(n, LoadKind::I32);
            let write_name = if self.m.target.is_windows() {
                "_write"
            } else {
                "write"
            };
            let wb = self.m.ensure_c_binding(write_name);
            let mut ww = ArgWidths::default();
            ww.set(0, 4);
            ww.set(1, 8);
            ww.set(2, if self.m.target.is_windows() { 4 } else { 8 });
            let zero = self.b.imm(0);
            let is_pos = self.b.binop(BinOp::Gt, n32, zero);
            let bb_pos = self.b.new_block();
            let bb_done = self.b.new_block();
            self.b.branch_nonzero(is_pos, bb_pos, bb_done);
            self.b.switch_to(bb_pos);
            let max_len = self.b.imm(511);
            let too_big = self.b.binop(BinOp::Gt, n32, max_len);
            let bb_heap = self.b.new_block();
            let bb_small = self.b.new_block();
            self.b.branch_nonzero(too_big, bb_heap, bb_small);
            self.b.switch_to(bb_small);
            let fd_s = self.b.imm(2);
            let wc_s = self
                .b
                .call_ext(wb, vec![fd_s, buf_ptr, n32], FpMask::EMPTY, false);
            self.b.set_call_arg_widths(wc_s, ww);
            self.b.jmp(bb_done);
            self.b.switch_to(bb_heap);
            let need = self.b.binop_imm(BinOp::Add, n32, 1);
            let mb = self.m.ensure_c_binding("malloc");
            let mut mw = ArgWidths::default();
            mw.set(0, 8);
            let heap_ptr = self.b.call_ext(mb, vec![need], FpMask::EMPTY, false);
            self.b.set_call_arg_widths(heap_ptr, mw);
            let bb_heap_ok = self.b.new_block();
            let bb_heap_oom = self.b.new_block();
            self.b.branch_nonzero(heap_ptr, bb_heap_ok, bb_heap_oom);
            self.b.switch_to(bb_heap_ok);
            all_args[0] = heap_ptr;
            all_args[1] = need;
            let n2 = if self.m.target.is_windows() {
                let pc = self
                    .m
                    .ensure_extern_c_fn_pc("snprintf", super::Ty::Int as i64, true);
                self.b
                    .call(pc, all_args, 3, false, fp_mask, CallConv::Target)
            } else {
                let snp = self.m.ensure_c_binding("snprintf");
                self.b.call_ext(snp, all_args, fp_mask, false)
            };
            self.b.set_call_arg_widths(n2, w);
            self.b.set_call_variadic(n2, 3);
            let fd_h = self.b.imm(2);
            let wc_h = self
                .b
                .call_ext(wb, vec![fd_h, heap_ptr, n32], FpMask::EMPTY, false);
            self.b.set_call_arg_widths(wc_h, ww);
            let fb = self.m.ensure_c_binding("free");
            let mut fw = ArgWidths::default();
            fw.set(0, 8);
            let fc = self.b.call_ext(fb, vec![heap_ptr], FpMask::EMPTY, false);
            self.b.set_call_arg_widths(fc, fw);
            self.b.jmp(bb_done);
            self.b.switch_to(bb_heap_oom);
            let fd_o = self.b.imm(2);
            let wc_o = self
                .b
                .call_ext(wb, vec![fd_o, buf_ptr, max_len], FpMask::EMPTY, false);
            self.b.set_call_arg_widths(wc_o, ww);
            self.b.jmp(bb_done);
            self.b.switch_to(bb_done);
        } else {
            let fmt_off = self.m.intern_bytes(c_fmt.as_bytes(), true);
            let fmt_ptr = self.b.imm_data(fmt_off);
            let mut all_args = vec![fmt_ptr];
            let mut fp_mask = FpMask::EMPTY;
            let mut w = ArgWidths::default();
            w.set(0, 8);
            for (v, is_fp, wb) in c_args {
                let pos = all_args.len();
                if is_fp {
                    fp_mask.set(pos);
                }
                w.set(pos, wb);
                all_args.push(v);
            }
            let c = if self.m.target.is_windows() {
                let pc = self
                    .m
                    .ensure_extern_c_fn_pc("printf", super::Ty::Int as i64, true);
                self.b
                    .call(pc, all_args, 1, false, fp_mask, CallConv::Target)
            } else {
                let pf = self.m.ensure_c_binding("printf");
                self.b.call_ext(pf, all_args, fp_mask, false)
            };
            self.b.set_call_arg_widths(c, w);
            self.b.set_call_variadic(c, 1);
            let ff = self.m.ensure_c_binding("fflush");
            let zero = self.b.imm(0);
            let mut fw = ArgWidths::default();
            fw.set(0, 8);
            let cf = self.b.call_ext(ff, vec![zero], FpMask::EMPTY, false);
            self.b.set_call_arg_widths(cf, fw);
        }
    }

    fn push_printf_arg(
        &mut self,
        spec: &str,
        val: IrVal,
        ty: TypeId,
        c_fmt: &mut String,
        c_args: &mut Vec<(ValueId, bool, u32)>,
    ) {
        let hex_lo = spec.contains('x');
        let hex_hi = spec.contains('X');
        match self.types().get(ty).clone() {
            TypeKind::Bool => {
                let s = self.as_scalar(val, TY_BOOL);
                let t_off = self.m.intern_bytes(b"true", true);
                let f_off = self.m.intern_bytes(b"false", true);
                let slot = self.b.alloc_synthetic_local();
                let t_ptr = self.b.imm_data(t_off);
                let f_ptr = self.b.imm_data(f_off);
                let bb_t = self.b.new_block();
                let bb_f = self.b.new_block();
                let bb_d = self.b.new_block();
                self.b.branch_nonzero(s, bb_t, bb_f);
                self.b.switch_to(bb_t);
                self.b.store_local(slot, t_ptr, StoreKind::I64);
                self.b.jmp(bb_d);
                self.b.switch_to(bb_f);
                self.b.store_local(slot, f_ptr, StoreKind::I64);
                self.b.jmp(bb_d);
                self.b.switch_to(bb_d);
                let p = self.b.load_local(slot, LoadKind::I64);
                c_fmt.push_str("%s");
                c_args.push((p, false, 8));
            }
            TypeKind::Char => {
                let s = self.as_scalar(val, TY_CHAR);
                c_fmt.push_str("%c");
                c_args.push((s, false, 4));
            }
            TypeKind::Int(k) => {
                let s = if matches!(k, IntKind::I128 | IntKind::U128) {
                    let a = self.materialize_addr(val, ty);
                    let (lo, _) = load_i128(&mut self.b, a);
                    lo
                } else {
                    self.as_scalar(val, ty)
                };
                if hex_lo {
                    c_fmt.push_str("%llx");
                } else if hex_hi {
                    c_fmt.push_str("%llX");
                } else if k.signed() {
                    c_fmt.push_str("%lld");
                } else {
                    c_fmt.push_str("%llu");
                }
                c_args.push((s, false, 8));
            }
            TypeKind::Float(fk) => {
                let mut f = self.as_scalar(val, ty);
                if fk == FloatKind::F32 {
                    f = self.b.fp_widen_to_f64(f);
                }
                c_fmt.push_str("%g");
                c_args.push((f, true, 8));
            }
            TypeKind::Ref { inner: TY_STR, .. } => {
                let a = self.materialize_addr(val, ty);
                let ptr = self.b.load(a, LoadKind::I64);
                let la = self.b.binop_imm(BinOp::Add, a, 8);
                let len = self.b.load(la, LoadKind::I64);
                if spec.contains('?') {
                    c_fmt.push_str("\"%.*s\"");
                } else {
                    c_fmt.push_str("%.*s");
                }
                c_args.push((len, false, 4));
                c_args.push((ptr, false, 8));
            }
            TypeKind::Ref { inner, .. } if !self.types().is_fat_ptr(ty) && !spec.contains('p') => {
                let p = self.as_scalar(val, ty);
                let iv = self.load_irval_from_addr(p, inner, false);
                self.push_printf_arg(spec, iv, inner, c_fmt, c_args);
            }
            TypeKind::Struct(st) if st.name == "String" && st.size == 24 => {
                let a = self.materialize_addr(val, ty);
                let ptr = self.b.load(a, LoadKind::I64);
                let la = self.b.binop_imm(BinOp::Add, a, 8);
                let len = self.b.load(la, LoadKind::I64);
                if spec.contains('?') {
                    c_fmt.push_str("\"%.*s\"");
                } else {
                    c_fmt.push_str("%.*s");
                }
                c_args.push((len, false, 4));
                c_args.push((ptr, false, 8));
            }
            TypeKind::Struct(st)
                if st.name.starts_with("Box<")
                    && st.fields.len() == 1
                    && st.fields[0].name == "__ptr"
                    && !self.types().is_fat_ptr(st.fields[0].ty)
                    && !spec.contains('p') =>
            {
                let a = self.materialize_addr(val, ty);
                let p = self.b.load(a, LoadKind::I64);
                if let Some(inner) = self.types().deref_inner(st.fields[0].ty) {
                    let iv = self.load_irval_from_addr(p, inner, false);
                    self.push_printf_arg(spec, iv, inner, c_fmt, c_args);
                } else {
                    c_fmt.push_str("%p");
                    c_args.push((p, false, 8));
                }
            }
            TypeKind::Struct(st)
                if (st.name.starts_with("Rc<") || st.name.starts_with("Arc<"))
                    && st.fields.len() == 1
                    && (st.fields[0].name == "__rc_ptr" || st.fields[0].name == "__arc_ptr")
                    && !spec.contains('p') =>
            {
                let a = self.materialize_addr(val, ty);
                let p = self.b.load(a, LoadKind::I64);
                if let Some(ib_ty) = self.types().deref_inner(st.fields[0].ty)
                    && let TypeKind::Struct(ib) = self.types().get(ib_ty).clone()
                    && let Some(val_field) = ib.fields.iter().find(|f| f.name == "value")
                {
                    let off = val_field.offset as i64;
                    let va = if off == 0 {
                        p
                    } else {
                        self.b.binop_imm(BinOp::Add, p, off)
                    };
                    let iv = self.load_irval_from_addr(va, val_field.ty, false);
                    self.push_printf_arg(spec, iv, val_field.ty, c_fmt, c_args);
                } else {
                    c_fmt.push_str("%p");
                    c_args.push((p, false, 8));
                }
            }
            TypeKind::Ptr { .. } | TypeKind::Ref { .. } if !self.types().is_fat_ptr(ty) => {
                let p = self.as_scalar(val, ty);
                c_fmt.push_str("%p");
                c_args.push((p, false, 8));
            }
            TypeKind::Enum(e) if !e.has_payload => {
                let s = self.as_scalar(val, ty);
                c_fmt.push_str("%lld");
                c_args.push((s, false, 8));
            }
            _ => {
                let _ = spec;
                c_fmt.push_str("<value>");
            }
        }
    }
}
