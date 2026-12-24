//! Call argument placement and return values across the Zig and C ABIs.

use super::super::wide_int::*;
use super::super::{AbiSig, compute_abi_sig};
use super::{FnIrGen, IrVal};
use crate::badc_codegen::ir::{BinOp, ValueId};
use crate::badc_codegen::return_rides_low_word;
use crate::badc_codegen::target::CallConv;
use crate::zig::hir::*;
use crate::zig::types::*;
use alloc::vec::Vec;

impl<'a, 'b> FnIrGen<'a, 'b> {
    fn prepare_call_args(
        &mut self,
        abi: &AbiSig,
        args: &[HirExpr],
        ret_ty: TypeId,
        must_tail: bool,
    ) -> (Vec<ValueId>, Vec<Option<u32>>, Option<i64>) {
        let mut call_args = Vec::new();
        let mut arg_agg_indices = Vec::new();
        let mut out_slot = None;

        if abi.ret_abi.is_out_ptr() {
            if must_tail {
                call_args.push(self.incoming[0].expect("indirect result pointer"));
            } else {
                let slot = self.alloc_temp_slot(ret_ty);
                call_args.push(self.b.local_addr(slot));
                out_slot = Some(slot);
            }
            arg_agg_indices.push(None);
        }

        let shift = usize::from(abi.ret_abi.is_out_ptr());
        let mut aidx = shift;
        for arg in args {
            if self.types().is_zero_sized(arg.ty) {
                let _ = self.lower_expr(arg);
                continue;
            }
            let v = self.lower_expr(arg);
            self.push_call_arg(abi, aidx, v, arg.ty, &mut call_args, &mut arg_agg_indices);
            aidx += 1;
        }
        if must_tail {
            // A by-reference aggregate must survive the epilogue. Reuse the
            // private copy supplied by our caller, after every argument has
            // been evaluated and copied so even swaps read the old values.
            let mut i = shift;
            for arg in args {
                if self.types().is_zero_sized(arg.ty) {
                    continue;
                }
                if self.types().is_aggregate(arg.ty) && arg_agg_indices[i].is_none() {
                    let dst = self.incoming[i].expect("by-reference parameter");
                    let size = self.types().size_of(arg.ty) as i64;
                    let align = self.types().align_of(arg.ty).max(1) as u32;
                    self.b.mcpy(dst, call_args[i], size, align);
                    call_args[i] = dst;
                }
                i += 1;
            }
        }
        (call_args, arg_agg_indices, out_slot)
    }

    /// Appends `v` of type `ty`, the argument `aidx` of a call with `abi`, to
    /// `call_args`, and its aggregate descriptor to `aggs`.
    pub(super) fn push_call_arg(
        &mut self,
        abi: &AbiSig,
        aidx: usize,
        v: IrVal,
        ty: TypeId,
        call_args: &mut Vec<ValueId>,
        aggs: &mut Vec<Option<u32>>,
    ) {
        if self.types().is_aggregate(ty) {
            let addr = self.as_addr(v, ty);
            // Copy into fresh temporary so callee mutation or aliasing cannot corrupt caller's buffer.
            let tmp = self.alloc_temp_addr(ty);
            let sz = self.types().size_of(ty) as i64;
            let al = self.types().align_of(ty).max(1) as u32;
            if sz > 0 {
                self.b.mcpy(tmp, addr, sz, al);
            }
            call_args.push(tmp);
            let desc_idx = (abi.param_agg_descs.get(aidx))
                .and_then(|d| d.as_ref())
                .map(|d| self.b.intern_agg_desc(d.clone()));
            aggs.push(desc_idx);
        } else {
            let sv = self.as_scalar(v, ty);
            let half = self.types().float_bits(ty) == Some(16);
            call_args.push(if half {
                self.emit_u32_bits_to_f32(sv)
            } else {
                sv
            });
            aggs.push(None);
        }
    }

    pub(super) fn finish_call_result(
        &mut self,
        call_v: ValueId,
        abi: &AbiSig,
        arg_agg_indices: Vec<Option<u32>>,
        out_slot: Option<i64>,
        ret_ty: TypeId,
        must_tail: bool,
    ) -> IrVal {
        self.b.set_call_arg_widths(call_v, abi.widths);
        if !abi.extra_widths.is_empty() {
            self.b
                .set_call_extra_arg_widths(call_v, abi.extra_widths.clone());
        }
        if let Some(tag) = abi.ret_c5_tag {
            self.b.set_call_ret_type_tag(call_v, Some(tag));
        }
        if arg_agg_indices.iter().any(Option::is_some) {
            self.b.set_call_arg_aggs(call_v, arg_agg_indices);
        }
        // A required tail call returns the ABI value directly, before
        // conversions from the carrier register into Zig's value representation.
        if must_tail {
            self.b.set_must_tail(call_v);
            if self.types().is_zero_sized(ret_ty) {
                self.b.return_none();
            } else {
                self.b.return_(call_v);
            }
            self.terminated = true;
            return IrVal::Void;
        }
        if let Some(os) = out_slot {
            self.b.set_call_out_slot(call_v, os);
            return IrVal::Addr(self.b.local_addr(os));
        }
        if let Some(desc) = abi.ret_abi.agg_desc() {
            let rslot = self.alloc_temp_slot(ret_ty);
            let idx = self.b.intern_agg_desc(desc.clone());
            self.b.set_call_ret_agg(call_v, idx, rslot);
            return IrVal::Addr(self.b.local_addr(rslot));
        }
        if self.types().is_zero_sized(ret_ty) {
            IrVal::Void
        } else if self.types().float_bits(ret_ty) == Some(32) {
            IrVal::Scalar(self.b.mark_f32(call_v))
        } else if self.types().float_bits(ret_ty) == Some(16) {
            let carrier = self.b.mark_f32(call_v);
            let bits = self.emit_f32_to_u32_bits(carrier);
            IrVal::Scalar(self.b.binop_imm(BinOp::And, bits, 0xffff))
        } else if abi
            .ret_c5_tag
            .is_some_and(|t| return_rides_low_word(t, self.m.target))
        {
            // The register's bits above the value's bytes are unspecified.
            let bits = 8 * self.types().size_of(ret_ty) as u16;
            let signed = self.int_bits(ret_ty).is_some_and(|(s, _)| s);
            IrVal::Scalar(normalize_int(&mut self.b, call_v, signed, bits))
        } else {
            IrVal::Scalar(call_v)
        }
    }

    /// The end of a call of result `ty`: one of a `noreturn` function does
    /// not return, and one through a pointer panics in the safe modes when
    /// it does, as Zig's `noreturn_returned`.
    pub(super) fn end_noreturn_call(&mut self, v: IrVal, ty: TypeId, indirect: bool) -> IrVal {
        if ty != TypeId::NORETURN || self.terminated {
            return v;
        }
        match indirect && self.safety {
            true => self.raise(PanicFn::NoreturnReturned),
            false => self.b.unreachable(),
        }
        self.terminated = true;
        IrVal::Void
    }

    pub(super) fn lower_direct_call(
        &mut self,
        callee: FnId,
        args: &[HirExpr],
        ret_ty: TypeId,
        at: u32,
        must_tail: bool,
    ) -> IrVal {
        let target_pc = self.m.fn_ent_pcs[&callee];
        let f = &self.m.hir.fns[callee.0 as usize];
        let sig = &self.m.fn_abis[&callee];
        let (abi, fixed) = if f.is_varargs {
            let params: Vec<_> = f.params.iter().map(|&(_, ty)| ty).collect();
            let abi = self.variadic_call_abi(&params, args, ret_ty, sig.conv);
            let fixed = self.fixed_call_args(&params, &abi);
            (abi, Some(fixed))
        } else {
            (sig.clone(), None)
        };
        let (call_args, agg_indices, out_slot) =
            self.prepare_call_args(&abi, args, ret_ty, must_tail);
        self.set_src_at(at);
        let n = call_args.len();
        let call_v = self.b.call(
            target_pc,
            call_args,
            n,
            abi.ret_is_fp,
            abi.fp_mask.clone(),
            abi.conv,
        );
        if let Some(n) = fixed {
            self.b.set_call_variadic(call_v, n);
        }
        self.finish_call_result(call_v, &abi, agg_indices, out_slot, ret_ty, must_tail)
    }

    pub(super) fn lower_extern_call(
        &mut self,
        callee: ExternFnId,
        args: &[HirExpr],
        ret_ty: TypeId,
        at: u32,
        must_tail: bool,
    ) -> IrVal {
        let ef = &self.m.hir.extern_fns[callee.0 as usize];
        let conv = super::super::codegen_conv(ef.callconv);
        let abi = match ef.is_varargs {
            true => self.variadic_call_abi(&ef.params.clone(), args, ret_ty, conv),
            false => self.m.extern_fn_abis[&callee].clone(),
        };
        let (call_args, agg_indices, out_slot) =
            self.prepare_call_args(&abi, args, ret_ty, must_tail);
        self.set_src_at(at);
        let ef = &self.m.hir.extern_fns[callee.0 as usize];
        let variadic = ef.is_varargs;
        let fixed = self.fixed_call_args(&ef.params, &abi);
        let fp_mask = abi.fp_mask.clone();
        let call_v = match self.m.extern_fn_bindings.get(&callee) {
            Some(&bidx) => self.b.call_ext(bidx, call_args, fp_mask, abi.ret_is_fp),
            None => {
                let pc = self.m.extern_fn_pcs[&callee];
                (self.b).call(pc, call_args, fixed, abi.ret_is_fp, fp_mask, abi.conv)
            }
        };
        if variadic {
            self.b.set_call_variadic(call_v, fixed);
        }
        self.finish_call_result(call_v, &abi, agg_indices, out_slot, ret_ty, must_tail)
    }

    /// The count of a call's arguments that its parameters `params` name:
    /// those of a size, and the result's address when it returns through one.
    fn fixed_call_args(&self, params: &[TypeId], abi: &AbiSig) -> usize {
        let sized = params.iter().filter(|&&t| !self.types().is_zero_sized(t));
        sized.count() + usize::from(abi.ret_abi.is_out_ptr())
    }

    /// The ABI of a call to a variadic callee with parameters `params`: the
    /// arguments past them take the classes of their own (promoted) types.
    fn variadic_call_abi(
        &self,
        params: &[TypeId],
        args: &[HirExpr],
        ret_ty: TypeId,
        conv: CallConv,
    ) -> AbiSig {
        let extra = args.get(params.len()..).unwrap_or_default();
        let all: Vec<TypeId> = params
            .iter()
            .copied()
            .chain(extra.iter().map(|a| a.ty))
            .collect();
        let mut abi = compute_abi_sig(self.types(), self.m.target, conv, &all, ret_ty);
        abi.variadic(self.m.target);
        if self.m.target.is_wasm() {
            // Keep by-reference aggregates as pointers. Only narrow scalar
            // slots need widening in the variadic buffer.
            let mut pos = self.fixed_call_args(params, &abi);
            for arg in extra {
                let ty = arg.ty;
                if self.types().is_zero_sized(ty) {
                    continue;
                }
                if !self.types().is_aggregate(ty)
                    && self.types().float_bits(ty).is_none()
                    && self.types().size_of(ty) < 4
                {
                    if pos < 64 {
                        abi.widths.set(pos, 4);
                    } else if let Some(slot) = abi.extra_widths.get_mut(pos - 64) {
                        *slot = 4;
                    }
                }
                pos += 1;
            }
        }
        abi
    }

    pub(super) fn lower_indirect_call(
        &mut self,
        callee: &HirExpr,
        args: &[HirExpr],
        (fn_ty, ret_ty): (TypeId, TypeId),
        at: u32,
        must_tail: bool,
    ) -> IrVal {
        let cv = self.lower_expr(callee);
        let target = self.as_scalar(cv, callee.ty);
        let (param_tys, is_varargs, cc) = match self.types().get(fn_ty).clone() {
            TypeKind::Fn(fi) => (fi.params, fi.is_varargs, fi.callconv),
            _ => (Vec::new(), false, CallConvKind::Auto),
        };
        let conv = super::super::codegen_conv(cc);
        let abi = match is_varargs {
            true => self.variadic_call_abi(&param_tys, args, ret_ty, conv),
            false => compute_abi_sig(self.types(), self.m.target, conv, &param_tys, ret_ty),
        };
        let (call_args, agg_indices, out_slot) =
            self.prepare_call_args(&abi, args, ret_ty, must_tail);
        self.set_src_at(at);
        let fixed = self.fixed_call_args(&param_tys, &abi);
        let call_v = self.b.call_indirect(
            target,
            call_args,
            is_varargs,
            fixed,
            abi.ret_is_fp,
            abi.fp_mask.clone(),
            abi.conv,
        );
        if is_varargs {
            self.b.set_call_variadic(call_v, fixed);
        }
        self.finish_call_result(call_v, &abi, agg_indices, out_slot, ret_ty, must_tail)
    }
}
