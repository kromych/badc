//! Direct, indirect (`call_indirect`), external, and variadic call emission.

use super::FuncEmitter;
use crate::c5::codegen::wasm::abi::{
    ParamLowering, ReturnLowering, WasmFuncType, call_abi, caller_va_slot_layout,
};
use crate::c5::codegen::wasm::encode::{MemArg, ValType, op};
use crate::c5::diag::Code;
use crate::c5::error::C5Error;
use crate::c5::ir::{CallOperands, ValueId};

impl<'p, 'a, 'm> FuncEmitter<'p, 'a, 'm> {
    pub(crate) fn emit_direct_call(
        &mut self,
        v: ValueId,
        target_pc: usize,
        call: &CallOperands,
    ) -> Result<(), C5Error> {
        let (wasm_idx, target_sig, callee_variadic, callee_ret, sym_ov) =
            self.resolve_direct_callee(v, target_pc, call)?;
        let site = call_abi(call, &self.func.agg_descs, self.ctx.target, callee_variadic);
        self.push_call_args_matching(call, &site.fixed_params, &target_sig, callee_variadic);
        self.emit_call_idx_sym(wasm_idx, sym_ov);
        self.finish_call_result(v, call, callee_ret, &target_sig.results);
        Ok(())
    }

    pub(crate) fn emit_indirect_call(
        &mut self,
        v: ValueId,
        target: ValueId,
        callee_variadic: bool,
        call: &CallOperands,
    ) -> Result<(), C5Error> {
        let variadic = callee_variadic || call.callee_variadic;
        let site = call_abi(call, &self.func.agg_descs, self.ctx.target, variadic);
        let type_idx = self.ctx.intern_type(site.sig.clone());
        self.push_call_args_matching(call, &site.fixed_params, &site.sig, variadic);
        self.emit_i32(target);
        self.emit_call_indirect_idx(type_idx);
        self.finish_call_result(v, call, site.ret, &site.sig.results);
        Ok(())
    }

    pub(crate) fn resolve_binding_callee(&self, binding_idx: i64) -> Option<(u32, WasmFuncType)> {
        if let Some(entry) = self
            .ctx
            .import_by_binding
            .get(&(self.ctx.unit_idx, binding_idx))
        {
            return Some(entry.clone());
        }
        let sym = self
            .ctx
            .program
            .symbols
            .iter()
            .find(|s| s.class == crate::c5::token::Token::Sys as i64 && s.val == binding_idx)?;
        let name = sym.link_name();
        if let Some((idx, abi)) = self.ctx.func_by_name.get(name) {
            return Some((*idx, abi.sig.clone()));
        }
        self.ctx.import_by_name.get(name).cloned()
    }

    pub(crate) fn emit_ext_call(
        &mut self,
        v: ValueId,
        binding_idx: i64,
        call: &CallOperands,
    ) -> Result<(), C5Error> {
        let (wasm_idx, target_sig) = self.resolve_binding_callee(binding_idx).ok_or_else(|| {
            C5Error::hard(
                Code::UNDEFINED_SYMBOL,
                alloc::format!("undefined external call binding {binding_idx}"),
            )
        })?;
        let variadic = call.callee_variadic || call.fixed_args < call.args.len();
        let site = call_abi(call, &self.func.agg_descs, self.ctx.target, variadic);
        self.push_call_args_matching(call, &site.fixed_params, &target_sig, variadic);
        self.emit_call_idx(wasm_idx);
        self.finish_call_result(v, call, site.ret, &target_sig.results);
        Ok(())
    }

    pub(crate) fn emit_tail_ext(&mut self, binding_idx: i64) -> Result<(), C5Error> {
        let (wasm_idx, target_sig) = self.resolve_binding_callee(binding_idx).ok_or_else(|| {
            C5Error::hard(
                Code::UNDEFINED_SYMBOL,
                alloc::format!("undefined tail-call binding {binding_idx}"),
            )
        })?;
        for (i, &ty) in target_sig.params.iter().enumerate() {
            if let Some(&src_ty) = self.abi.sig.params.get(i) {
                self.enc.local_get(i as u32);
                self.emit_convert(src_ty, ty);
            } else {
                self.emit_zero(ty);
            }
        }
        self.emit_call_idx(wasm_idx);
        match (target_sig.results.first(), self.abi.sig.results.first()) {
            (Some(&got), Some(&want)) => self.emit_convert(got, want),
            (Some(_), None) => self.enc.drop_(),
            (None, Some(&want)) => self.emit_zero(want),
            (None, None) => {}
        }
        self.emit_epilogue();
        self.enc.return_();
        Ok(())
    }

    fn resolve_direct_callee(
        &self,
        v: ValueId,
        target_pc: usize,
        call: &CallOperands,
    ) -> Result<(u32, WasmFuncType, bool, ReturnLowering, Option<u32>), C5Error> {
        if let Some(&sym_idx) = self.extern_call_map.get(&v) {
            let sym = &self.ctx.program.symbols[sym_idx as usize];
            let name = sym.link_name();
            let sym_ov = self.ctx.reloc.fn_sym_by_name.get(name).copied();
            if let Some((wasm_idx, abi)) = self.ctx.func_by_name.get(name) {
                return Ok((
                    *wasm_idx,
                    abi.sig.clone(),
                    abi.varargs_wasm_param.is_some(),
                    abi.ret,
                    sym_ov,
                ));
            }
            if let Some((wasm_idx, sig)) = self.ctx.import_by_name.get(name) {
                let variadic = sym.is_variadic() || call.callee_variadic;
                let site = call_abi(call, &self.func.agg_descs, self.ctx.target, variadic);
                return Ok((*wasm_idx, sig.clone(), variadic, site.ret, sym_ov));
            }
            return Err(C5Error::hard(
                Code::UNDEFINED_SYMBOL,
                alloc::format!("undefined reference to `{name}`"),
            ));
        }
        let key = (self.ctx.unit_idx, target_pc);
        if let Some(&wasm_idx) = self.ctx.func_by_ent_pc.get(&key) {
            let abi = &self.ctx.func_abis[&key];
            return Ok((
                wasm_idx,
                abi.sig.clone(),
                abi.varargs_wasm_param.is_some(),
                abi.ret,
                None,
            ));
        }
        if let Some((wasm_idx, sig)) = self.ctx.import_by_ent_pc.get(&key) {
            let variadic = call.callee_variadic || call.fixed_args < call.args.len();
            let site = call_abi(call, &self.func.agg_descs, self.ctx.target, variadic);
            return Ok((*wasm_idx, sig.clone(), variadic, site.ret, None));
        }
        if let Some((_, name)) = self
            .ctx
            .program
            .extern_function_imports
            .iter()
            .find(|(pc, _)| *pc == target_pc)
        {
            let sym_ov = self.ctx.reloc.fn_sym_by_name.get(name).copied();
            if let Some((wasm_idx, abi)) = self.ctx.func_by_name.get(name) {
                return Ok((
                    *wasm_idx,
                    abi.sig.clone(),
                    abi.varargs_wasm_param.is_some(),
                    abi.ret,
                    sym_ov,
                ));
            }
            if let Some((wasm_idx, sig)) = self.ctx.import_by_name.get(name) {
                let variadic = call.callee_variadic || call.fixed_args < call.args.len();
                let site = call_abi(call, &self.func.agg_descs, self.ctx.target, variadic);
                return Ok((*wasm_idx, sig.clone(), variadic, site.ret, sym_ov));
            }
            return Err(C5Error::hard(
                Code::UNDEFINED_SYMBOL,
                alloc::format!("undefined reference to `{name}`"),
            ));
        }
        Err(C5Error::hard(
            Code::UNDEFINED_SYMBOL,
            alloc::format!("undefined call target pc {target_pc}"),
        ))
    }

    /// Push call arguments conforming strictly to `target_sig.params`, including
    /// unboxed aggregates, `(i64, i64)` pairs, K&R arity/type adaptation, and
    /// Clang-compatible `wasm32` shadow-stack varargs marshaling.
    fn push_call_args_matching(
        &mut self,
        call: &CallOperands,
        fixed_params: &[ParamLowering],
        target_sig: &WasmFuncType,
        callee_variadic: bool,
    ) {
        let fixed_wasm_target = if callee_variadic && !target_sig.params.is_empty() {
            target_sig.params.len() - 1
        } else {
            target_sig.params.len()
        };

        let mut pushed = 0usize;
        for (pos, &pl) in fixed_params.iter().enumerate() {
            let arg_v = call.args[pos];
            match pl {
                ParamLowering::Empty => {}
                ParamLowering::Scalar { ty, .. } => {
                    if pushed >= fixed_wasm_target {
                        break;
                    }
                    let want = target_sig.params[pushed];
                    self.emit_val_as(arg_v, ty);
                    self.emit_convert(ty, want);
                    pushed += 1;
                }
                ParamLowering::UnboxedAgg { ty, size, .. } => {
                    if pushed >= fixed_wasm_target {
                        break;
                    }
                    let want = target_sig.params[pushed];
                    self.emit_addr(arg_v);
                    match ty {
                        ValType::I32 => match size {
                            1 => self.enc.i32_load8_u(MemArg::new(0, 0)),
                            2 => self.enc.i32_load16_u(MemArg::new(1, 0)),
                            _ => self.enc.i32_load(MemArg::new(2, 0)),
                        },
                        ValType::I64 => self.enc.i64_load(MemArg::new(3, 0)),
                        ValType::F32 => self.enc.f32_load(MemArg::new(2, 0)),
                        ValType::F64 => self.enc.f64_load(MemArg::new(3, 0)),
                        ValType::V128 => self.enc.v128_load(MemArg::new(4, 0)),
                        _ => self.enc.i64_load(MemArg::new(3, 0)),
                    }
                    self.emit_convert(ty, want);
                    pushed += 1;
                }
                ParamLowering::PairI64 { .. } => {
                    if pushed + 1 >= fixed_wasm_target {
                        break;
                    }
                    let ptr = self.scratch_i32(0);
                    self.emit_addr(arg_v);
                    self.enc.local_tee(ptr);
                    self.enc.i64_load(MemArg::new(3, 0));
                    self.emit_convert(ValType::I64, target_sig.params[pushed]);
                    self.enc.local_get(ptr);
                    self.enc.i64_load(MemArg::new(3, 8));
                    self.emit_convert(ValType::I64, target_sig.params[pushed + 1]);
                    pushed += 2;
                }
            }
        }
        // Pad any missing K&R parameters with zero of the callee's expected type.
        while pushed < fixed_wasm_target {
            self.emit_zero(target_sig.params[pushed]);
            pushed += 1;
        }

        if callee_variadic && pushed < target_sig.params.len() {
            let fixed = call.fixed_args.min(call.args.len());
            if fixed >= call.args.len() {
                self.enc.i32_const(0);
            } else {
                let fp = self
                    .layout
                    .fp_local
                    .expect("varargs call requires fp local");
                let base = self.layout.va_buf_base;
                let mut cur = 0u32;
                for pos in fixed..call.args.len() {
                    let arg_v = call.args[pos];
                    let (align, size) = caller_va_slot_layout(call, pos, &self.func.agg_descs);
                    if size == 0 {
                        continue;
                    }
                    cur = cur.next_multiple_of(align);
                    let off = base + cur;
                    if let Some(ai) = call.arg_aggs.get(pos).copied().flatten() {
                        let desc = &self.func.agg_descs[ai as usize];
                        // Copy the by-value aggregate (`desc.size` bytes) into `fp + off`.
                        self.enc.local_get(fp);
                        if off != 0 {
                            self.enc.i32_const(off as i32);
                            self.enc.op(op::I32_ADD);
                        }
                        self.emit_addr(arg_v);
                        self.enc.i32_const(desc.size as i32);
                        self.enc.memory_copy();
                    } else if call.fp_arg_mask.has(pos) {
                        self.enc.local_get(fp);
                        self.emit_val_as(arg_v, ValType::F64);
                        self.enc.f64_store(MemArg::new(3, off));
                    } else if size >= 8 {
                        self.enc.local_get(fp);
                        self.emit_i64(arg_v);
                        self.enc.i64_store(MemArg::new(3, off));
                    } else {
                        self.enc.local_get(fp);
                        self.emit_i32(arg_v);
                        self.enc.i32_store(MemArg::new(2, off));
                    }
                    cur += size;
                }
                self.enc.local_get(fp);
                if base != 0 {
                    self.enc.i32_const(base as i32);
                    self.enc.op(op::I32_ADD);
                }
            }
        }
    }

    fn finish_call_result(
        &mut self,
        v: ValueId,
        call: &CallOperands,
        ret: ReturnLowering,
        got_results: &[ValType],
    ) {
        match ret {
            ReturnLowering::Void => {
                for _ in got_results {
                    self.enc.drop_();
                }
                if self.layout.val_locals[v as usize] != u32::MAX {
                    let dst_ty = self.val_type(v);
                    self.emit_zero(dst_ty);
                    self.store_dst(v);
                }
            }
            ReturnLowering::UnboxedAgg { ty, size } => {
                let Some(&got) = got_results.first() else {
                    if self.layout.val_locals[v as usize] != u32::MAX
                        || self.stack_target == Some(v)
                    {
                        self.emit_zero(self.val_type(v));
                        self.store_dst(v);
                    }
                    return;
                };
                self.emit_convert(got, ty);
                if call.ret_slot_local != 0 {
                    let fp = self.layout.fp_local.expect("ret_slot_local requires fp");
                    let off = self
                        .layout
                        .slot_fp_offset(self.func, call.ret_slot_local)
                        .expect("ret_slot_local offset");
                    // Stash returned value into scratch, store to `fp + off`, yield address.
                    match ty {
                        ValType::I32 => {
                            let s = self.scratch_i32(0);
                            self.enc.local_set(s);
                            self.enc.local_get(fp);
                            self.enc.local_get(s);
                            match size {
                                1 => self.enc.i32_store8(MemArg::new(0, off)),
                                2 => self.enc.i32_store16(MemArg::new(1, off)),
                                _ => self.enc.i32_store(MemArg::new(2, off)),
                            }
                        }
                        ValType::I64 => {
                            let s = self.scratch_i64(0);
                            self.enc.local_set(s);
                            self.enc.local_get(fp);
                            self.enc.local_get(s);
                            self.enc.i64_store(MemArg::new(3, off));
                        }
                        ValType::F32 => {
                            let s = self.scratch_f32();
                            self.enc.local_set(s);
                            self.enc.local_get(fp);
                            self.enc.local_get(s);
                            self.enc.f32_store(MemArg::new(2, off));
                        }
                        ValType::F64 => {
                            let s = self.scratch_f64();
                            self.enc.local_set(s);
                            self.enc.local_get(fp);
                            self.enc.local_get(s);
                            self.enc.f64_store(MemArg::new(3, off));
                        }
                        ValType::V128 => {
                            let s = self.scratch_v128(0);
                            self.enc.local_set(s);
                            self.enc.local_get(fp);
                            self.enc.local_get(s);
                            self.enc.v128_store(MemArg::new(4, off));
                        }
                        _ => {
                            self.enc.drop_();
                        }
                    }
                    self.enc.local_get(fp);
                    if off != 0 {
                        self.enc.i32_const(off as i32);
                        self.enc.op(op::I32_ADD);
                    }
                    if self.val_type(v) == ValType::I64 {
                        self.enc.op(op::I64_EXTEND_I32_U);
                    }
                    self.store_dst(v);
                } else {
                    self.enc.drop_();
                    if self.layout.val_locals[v as usize] != u32::MAX
                        || self.stack_target == Some(v)
                    {
                        self.emit_zero(self.val_type(v));
                        self.store_dst(v);
                    }
                }
            }
            ReturnLowering::Scalar(want) => {
                if let Some(&got) = got_results.first() {
                    let dst_ty = self.val_type(v);
                    self.emit_convert(got, want);
                    self.emit_convert(want, dst_ty);
                    self.store_dst(v);
                } else if self.layout.val_locals[v as usize] != u32::MAX
                    || self.stack_target == Some(v)
                {
                    let dst_ty = self.val_type(v);
                    self.emit_zero(dst_ty);
                    self.store_dst(v);
                }
            }
        }
    }
}
