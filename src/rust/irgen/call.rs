//! Direct, extern, and indirect call lowering plus `printf`-style format printing.

use alloc::vec::Vec;

use crate::badc_codegen::ir::{ArgWidths, BinOp, FpMask, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::target::Target;
use crate::rust::call_kind::Abi;
use crate::rust::hir::*;
use crate::rust::types::*;

use super::expr::{AggDst, FnIrGen, IrVal};
use super::{AbiSig, compute_abi_sig, load_kind_for, store_kind_for};

pub(super) enum CallTarget {
    Direct(usize),
    ExtBinding(i64),
    Indirect(ValueId),
}

/// What a call needs to know of the function.
pub(super) struct Callee {
    target: CallTarget,
    abi: AbiSig,
    params: Vec<TypeId>,
    /// The value of the first parameter, if that is a pointer without an expression.
    pub first: Option<ValueId>,
    is_variadic: bool,
}

impl<'a, 'b> FnIrGen<'a, 'b> {
    /// Evaluates an argument that is passed by address, which gives its memory to the callee.
    /// A place that keeps its value, or that is written before the call, is copied. `given`
    /// gets the slot that the call is the last to use.
    fn eval_given(&mut self, e: &HirExpr, keep: bool, given: &mut Vec<i64>) -> IrVal {
        if e.source(self.types()) == Source::Moved && !keep {
            let value = self.eval_expr(e);
            given.extend(self.moved_slot(e));
            return value;
        }
        let slot = self.alloc_slot(e.ty);
        given.extend((slot < 0).then_some(slot));
        self.eval_expr_into(e, Some(AggDst::FreshSlot(slot)))
    }

    /// The value of `e` if that is a call. A result in memory goes to `slot`, if there is one.
    pub(super) fn eval_call(&mut self, e: &HirExpr, slot: Option<i64>) -> Option<IrVal> {
        let (callee, args) = match &e.kind {
            HirExprKind::CallDirect { callee, args } => (self.callee(*callee), args),
            HirExprKind::CallExtern { callee, args } => {
                if let Some(value) = self.eval_frame_jump(*callee, args) {
                    return Some(value);
                }
                (self.foreign_callee(*callee), args)
            }
            HirExprKind::CallIndirect(call) => {
                let TypeKind::FnPtr(f) = self.types().get(call.callee.ty).clone() else {
                    return Some(IrVal::Void);
                };
                let function = self.eval_expr(&call.callee);
                if self.terminated {
                    return Some(IrVal::Void);
                }
                let function = self.as_scalar(function, call.callee.ty);
                let conv = f.call.abi.conv();
                let callee = Callee {
                    target: CallTarget::Indirect(function),
                    abi: compute_abi_sig(self.types(), self.m.target, conv, &f.params, f.ret),
                    params: f.params.to_vec(),
                    first: None,
                    is_variadic: f.call.is_variadic,
                };
                (callee, &call.args)
            }
            HirExprKind::DynMethodCall(call) => {
                let object = self.eval_expr(&call.receiver);
                if self.terminated {
                    return Some(IrVal::Void);
                }
                let object = self.materialize_addr(object, call.receiver.ty);
                let mut params = alloc::vec![call.self_param_ty];
                params.extend_from_slice(&call.param_tys);
                let callee = self.slot_callee(object, call.slot, call.abi, params, call.ret_ty);
                (callee, &call.args)
            }
            _ => return None,
        };
        Some(self.emit_call(callee, args, e.ty, slot))
    }

    /// The two functions of the library that save and restore a frame of Windows on AArch64.
    fn eval_frame_jump(&mut self, f: ExternFnId, args: &[HirExpr]) -> Option<IrVal> {
        if self.m.target != Target::WindowsAarch64 {
            return None;
        }
        let intrinsic = match self.m.hir.extern_fns[f.0 as usize].link_name.as_str() {
            "__c5_aarch64_setjmp" => Intrinsic::SetjmpAArch64,
            "__c5_aarch64_longjmp" => Intrinsic::LongjmpAArch64,
            _ => return None,
        };
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            let value = self.eval_expr(arg);
            if self.terminated {
                return Some(IrVal::Void);
            }
            values.push(self.as_scalar(value, arg.ty));
        }
        let result = self.b.intrinsic(intrinsic as i64, values);
        if matches!(intrinsic, Intrinsic::LongjmpAArch64) {
            self.end_code();
            return Some(IrVal::Void);
        }
        Some(IrVal::Scalar(result))
    }

    /// The function `id` of the program.
    pub(super) fn callee(&mut self, id: FnId) -> Callee {
        let f = &self.m.hir.fns[id.0 as usize];
        let is_variadic = f.head.call.is_variadic;
        Callee {
            params: f.params.iter().map(|&(_, ty)| ty).collect(),
            target: CallTarget::Direct(self.m.entry_of(id)),
            abi: self.m.fn_abis[&id].clone(),
            first: None,
            is_variadic,
        }
    }

    fn foreign_callee(&mut self, id: ExternFnId) -> Callee {
        let f = &self.m.hir.extern_fns[id.0 as usize];
        if crate::badc_codegen::ir::returns_twice_fn_name(&f.link_name) {
            self.b.mark_returns_twice();
        }
        let target = match self.m.extern_fn_bindings.get(&id) {
            Some(&binding) => CallTarget::ExtBinding(binding),
            None => CallTarget::Direct(self.m.extern_fn_pcs[&id]),
        };
        Callee {
            target,
            abi: self.m.extern_fn_abis[&id].clone(),
            params: f.params.clone(),
            first: None,
            is_variadic: f.call.is_variadic,
        }
    }

    /// The function in a slot of the vtable of the object whose pointer is at `object`. It gets
    /// the pointer without the vtable.
    pub(super) fn slot_callee(
        &mut self,
        object: ValueId,
        slot: usize,
        abi: Abi,
        params: Vec<TypeId>,
        ret: TypeId,
    ) -> Callee {
        let data = self.b.load(object, LoadKind::I64);
        let vtable = self.b.binop_imm(BinOp::Add, object, 8);
        let vtable = self.b.load(vtable, LoadKind::I64);
        let at = self
            .b
            .binop_imm(BinOp::Add, vtable, ((3 + slot) * 8) as i64);
        let function = self.b.load(at, LoadKind::I64);
        Callee {
            target: CallTarget::Indirect(function),
            abi: compute_abi_sig(self.types(), self.m.target, abi.conv(), &params, ret),
            params,
            first: Some(data),
            is_variadic: false,
        }
    }

    pub(super) fn emit_call(
        &mut self,
        callee: Callee,
        args: &[HirExpr],
        ret_ty: TypeId,
        ret_dst_slot: Option<i64>,
    ) -> IrVal {
        let Callee {
            target,
            abi,
            params: param_tys,
            first: first_raw_ptr,
            is_variadic,
        } = callee;
        let conv = abi.conv;
        let mut call_args = Vec::new();
        let mut arg_aggs: Vec<Option<u32>> = Vec::new();
        let mut fp_mask = FpMask::EMPTY;
        let mut widths = ArgWidths::default();

        let mut ret_slot = None;
        if abi.ret_abi.is_out_ptr() {
            let slot = ret_dst_slot.unwrap_or_else(|| self.alloc_temp_slot(ret_ty));
            call_args.push(self.b.local_addr(slot));
            arg_aggs.push(None);
            widths.set(0, 8);
            ret_slot = Some(slot);
        }

        let mut abi_idx = usize::from(abi.ret_abi.is_out_ptr());
        let param_offset = usize::from(first_raw_ptr.is_some());
        if let Some(p0) = first_raw_ptr {
            let arg_pos = call_args.len();
            if let Some(desc) = abi.param_agg_descs.get(abi_idx).cloned().flatten() {
                let slot = self.alloc_temp_slot(TY_U64);
                let addr = self.b.local_addr(slot);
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
        let mut given = Vec::new();
        for (i, arg_expr) in args.iter().enumerate() {
            let aty = param_tys
                .get(i + param_offset)
                .copied()
                .unwrap_or(arg_expr.ty);
            let abi_aty = self.types().unwrap_transparent_abi(aty);
            let is_aggregate = self.types().is_aggregate(abi_aty);
            let desc = abi.param_agg_descs.get(abi_idx).and_then(Option::as_ref);
            let keep = i < last_write;
            let val = match is_aggregate && desc.is_none() {
                true => self.eval_given(arg_expr, keep, &mut given),
                false => self.eval_operand(arg_expr, keep),
            };
            if self.terminated {
                return IrVal::Void;
            }
            if self.types().is_zero_sized(aty) {
                continue;
            }
            let arg_pos = call_args.len();
            if is_aggregate {
                let addr = self.materialize_addr(val, aty);
                call_args.push(addr);
                arg_aggs.push(desc.map(|d| self.b.intern_agg_desc(d.clone())));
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
                let call = self.b.call_ext(bidx, call_args, fp_mask, abi.ret_is_fp);
                self.b.set_call_conv(call, conv);
                call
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

        given.into_iter().for_each(|slot| self.end_storage(slot));
        if ret_ty == TY_NEVER {
            self.end_code();
            IrVal::Void
        } else if self.types().is_zero_sized(ret_ty) {
            IrVal::Void
        } else if let Some(slot) = ret_slot {
            IrVal::Addr(self.b.local_addr(slot))
        } else {
            let abi_ret = self.types().unwrap_transparent_abi(ret_ty);
            let norm_ty = match self.types().get(abi_ret) {
                TypeKind::Enum(e) => e.scalar().map_or(abi_ret, int_type),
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
                let addr = self.b.local_addr(slot);
                self.b.store(addr, v, store_kind_for(self.types(), abi_ret));
                IrVal::Addr(addr)
            } else {
                IrVal::Scalar(v)
            }
        }
    }
}
