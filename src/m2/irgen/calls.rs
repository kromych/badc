//! Procedure calls, foreign calls and open-array argument passing.

use super::{
    AbiParam, AggArg, ArgWidths, BinOp, CallConv, Callee, ExternPrim, FpMask, FuncIrGen, IntWidth,
    Intrinsic, LoadKind, M2TypeId, M2TypeKind, ModuleIrGen, ProcSig, StaticLinkSource, StoreKind,
    THROW_EXC_SOURCE, Target, TypedArg, TypedExpr, TypedExprKind, ValueId, Vec, build_proc_abi,
    build_sig_abi, build_sig_abi_ex,
};

/// Only a fresh result temporary can be treated as a whole-object write
/// bounded by the call. An assignment may target a field or a VAR parameter.
pub(super) enum ResultPlace {
    Scalar,
    Temporary { addr: ValueId, slot: i64 },
    Destination(ValueId),
}

impl<'m, 'a, 'b> FuncIrGen<'m, 'a, 'b> {
    pub(super) fn emit_call(
        &mut self,
        callee: &Callee,
        args: &[TypedArg],
        ret_ty: M2TypeId,
    ) -> ValueId {
        if self.types().is_aggregate(ret_ty) {
            let resolved = self.types().resolve_opaque(ret_ty);
            let t = self.types().get(resolved);
            let slot = self.b.alloc_synthetic_struct(t.size as i64, t.align as i64);
            let addr = self.b.local_addr(slot);
            self.emit_call_raw(callee, args, ret_ty, ResultPlace::Temporary { addr, slot });
            addr
        } else {
            self.emit_call_raw(callee, args, ret_ty, ResultPlace::Scalar)
        }
    }

    fn emit_extern_call(&mut self, prim: ExternPrim, args: &[TypedArg]) -> ValueId {
        let mut arg_vals = Vec::with_capacity(args.len() + 1);
        for arg in args {
            match arg {
                TypedArg::Value(expr) => arg_vals.push(self.emit_expr(expr)),
                TypedArg::Var(lv) => arg_vals.push(self.emit_lvalue_addr(lv)),
                TypedArg::OpenArray { source, .. } => {
                    arg_vals.push(self.emit_open_source_ptr(source));
                }
            }
        }

        match prim {
            ExternPrim::Sqrt => {
                return self
                    .b
                    .intrinsic(Intrinsic::Sqrt as i64, alloc::vec![arg_vals[0]]);
            }
            ExternPrim::ExcAllocSource => {
                let es = self.module.exc_state.expect("exc state");
                let addr = self.b.imm_data(es.next_src);
                let cur = self.b.load(addr, LoadKind::U32);
                let next = self.b.binop_imm(BinOp::Add, cur, 1);
                self.b.store(addr, next, StoreKind::I32);
                return cur;
            }
            ExternPrim::ExcCurrentNumber => {
                let es = self.module.exc_state.expect("exc state");
                let addr = self.b.imm_data(es.number);
                return self.b.load(addr, LoadKind::U32);
            }
            ExternPrim::ExcCurrentSource => {
                let es = self.module.exc_state.expect("exc state");
                let addr = self.b.imm_data(es.source);
                return self.b.load(addr, LoadKind::U32);
            }
            ExternPrim::ExcIsHandling => {
                let es = self.module.exc_state.expect("exc state");
                let addr = self.b.imm_data(es.handling);
                return self.b.load(addr, LoadKind::U8);
            }
            ExternPrim::ExcThrow => {
                let src = self.b.imm(THROW_EXC_SOURCE as i64);
                let text = "SYSTEM.THROW";
                let msg_ptr = self.module.intern_string(text);
                let msg_ptr = self.b.imm_data(msg_ptr);
                let msg_len = self.b.imm(text.len() as i64 + 1);
                return self.emit_exc_raise(src, arg_vals[0], msg_ptr, msg_len);
            }
            ExternPrim::ExcRaise => {
                return self.emit_exc_raise(arg_vals[0], arg_vals[1], arg_vals[2], arg_vals[3]);
            }
            ExternPrim::ExcGetMessage => {
                let es = self.module.exc_state.expect("exc state");
                let dst = arg_vals[0];
                let cap = arg_vals[1];
                let src_msg = self.b.imm_data(es.msg);
                let max256 = self.b.imm(256);
                let _ = self.emit_copy_cstr_cap(dst, src_msg, max256, cap);
                return self.b.imm(0);
            }
            ExternPrim::ArgCount => {
                let args_off = self.module.args_state.expect("args state");
                let addr = self.b.imm_data(args_off.argc);
                let c = self.b.load(addr, LoadKind::I32);
                let ok = self.b.binop_imm(BinOp::Gt, c, 0);
                let slot = self.b.alloc_synthetic_local();
                let zero = self.b.imm(0);
                self.b.store_local(slot, zero, StoreKind::I32);
                let pos_blk = self.b.new_block();
                let merge = self.b.new_block();
                self.b.branch_zero(ok, merge, pos_blk);
                self.b.switch_to(pos_blk);
                self.b.store_local(slot, c, StoreKind::I32);
                self.b.jmp(merge);
                self.b.switch_to(merge);
                return self.b.load_local(slot, LoadKind::U32);
            }
            ExternPrim::ArgGet => {
                let args_off = self.module.args_state.expect("args state");
                let idx = arg_vals[0];
                let dst = arg_vals[1];
                let cap = arg_vals[2];
                let res_slot = self.b.alloc_synthetic_local();
                let zero = self.b.imm(0);
                self.b.store_local(res_slot, zero, StoreKind::I32);
                let ptr_w = self.module.target.ptr_width_bytes();
                let ptr_lk = if ptr_w == 4 {
                    LoadKind::U32
                } else {
                    LoadKind::I64
                };
                let argc_addr = self.b.imm_data(args_off.argc);
                let argc = self.b.load(argc_addr, LoadKind::I32);
                let argv_addr = self.b.imm_data(args_off.argv);
                let argv = self.b.load(argv_addr, ptr_lk);
                let argc_pos = self.b.binop_imm(BinOp::Gt, argc, 0);
                let in_b = self.b.binop(BinOp::Ult, idx, argc);
                let in_b = self.b.binop(BinOp::And, argc_pos, in_b);
                let nz_argv = self.b.binop_imm(BinOp::Ne, argv, 0);
                let ok = self.b.binop(BinOp::And, in_b, nz_argv);
                let do_blk = self.b.new_block();
                let merge = self.b.new_block();
                self.b.branch_zero(ok, merge, do_blk);
                self.b.switch_to(do_blk);
                let off = self
                    .b
                    .binop_imm(BinOp::Shl, idx, ptr_w.trailing_zeros() as i64);
                let elem_ptr = self.b.binop(BinOp::Add, argv, off);
                let str_ptr = self.b.load(elem_ptr, ptr_lk);
                let nz_str = self.b.binop_imm(BinOp::Ne, str_ptr, 0);
                let copy_blk = self.b.new_block();
                self.b.branch_zero(nz_str, merge, copy_blk);
                self.b.switch_to(copy_blk);
                let big = self.b.imm(0x7FFF_FFFF);
                let copied = self.emit_copy_cstr_cap(dst, str_ptr, big, cap);
                self.b.store_local(res_slot, copied, StoreKind::I32);
                self.b.jmp(merge);
                self.b.switch_to(merge);
                return self.b.load_local(res_slot, LoadKind::U32);
            }
            ExternPrim::CoroInit => {
                let _ = self.b.intrinsic(Intrinsic::CoroInit as i64, arg_vals);
                return self.b.imm(0);
            }
            ExternPrim::CoroSwitch => {
                let _ = self.b.intrinsic(Intrinsic::CoroSwitch as i64, arg_vals);
                return self.b.imm(0);
            }
            ExternPrim::ProtGet => {
                let off = self.module.prot_level.expect("prot level");
                let addr = self.b.imm_data(off);
                return self.b.load(addr, LoadKind::I32);
            }
            ExternPrim::ProtSet => {
                let off = self.module.prot_level.expect("prot level");
                let addr = self.b.imm_data(off);
                self.b.store(addr, arg_vals[0], StoreKind::I32);
                return self.b.imm(0);
            }
            ExternPrim::M2Trap => {
                let num = arg_vals[0];
                if let (Some(es), Some(target)) = (self.module.exc_state, self.unwind_target()) {
                    let one = self.b.imm(1);
                    let zero = self.b.imm(0);
                    let act_addr = self.b.imm_data(es.active);
                    self.b.store(act_addr, one, StoreKind::I8);
                    let h_addr = self.b.imm_data(es.handling);
                    self.b.store(h_addr, zero, StoreKind::I8);
                    let src_addr = self.b.imm_data(es.source);
                    self.b.store(src_addr, one, StoreKind::I32);
                    let num_addr = self.b.imm_data(es.number);
                    self.b.store(num_addr, num, StoreKind::I32);
                    let msg_src_off = self.module.intern_string("coroutine runtime exception");
                    let msg_src = self.b.imm_data(msg_src_off);
                    let msg_dst = self.b.imm_data(es.msg);
                    self.b.mcpy(msg_dst, msg_src, 28, 1);
                    self.b.jmp(target);
                    let dead = self.b.new_block();
                    self.b.switch_to(dead);
                } else {
                    self.emit_runtime_trap(13, "coroutine runtime exception");
                    let dead = self.b.new_block();
                    self.b.switch_to(dead);
                }
                return self.b.imm(0);
            }
            ExternPrim::TermIsTerminating => {
                let ts = self.module.term_state.expect("term state");
                let addr = self.b.imm_data(ts.terminating);
                return self.b.load(addr, LoadKind::U8);
            }
            ExternPrim::TermHasHalted => {
                let ts = self.module.term_state.expect("term state");
                let addr = self.b.imm_data(ts.halted);
                return self.b.load(addr, LoadKind::U8);
            }
            _ => {}
        }

        let idx = self.module.ensure_extern_binding(prim);
        // `Flush` flushes the console's stream: a walk of every stream would
        // contend with the other programs a JIT process runs.
        if prim == ExternPrim::Fflush && arg_vals.is_empty() {
            let out = self.module.emit_c_stdout(self.b);
            arg_vals.push(out);
        }
        if prim == ExternPrim::Time && arg_vals.is_empty() {
            arg_vals.push(self.b.imm(0));
        }
        let c = self.b.c_call(idx, arg_vals, FpMask::EMPTY, false);
        let ptr_w = self.module.target.ptr_width_bytes() as u32;
        let long_w = self.module.target.long_width_bytes() as u32;
        let mut widths = ArgWidths::default();
        let mut low_mask = 0u64;
        let mut set_arg = |i: usize, w: u32| {
            widths.set(i, w);
            if w <= 4 {
                low_mask |= 1u64 << i;
            }
        };
        match prim {
            ExternPrim::Malloc
            | ExternPrim::Free
            | ExternPrim::Fflush
            | ExternPrim::FflushStream
            | ExternPrim::FClose
            | ExternPrim::FGetC
            | ExternPrim::FTell
            | ExternPrim::FileNo
            | ExternPrim::Time => {
                set_arg(0, ptr_w);
            }
            ExternPrim::WriteFd => {
                set_arg(0, 4);
                set_arg(1, ptr_w);
                set_arg(2, ptr_w);
            }
            ExternPrim::PutChar | ExternPrim::Exit => {
                set_arg(0, 4);
            }
            ExternPrim::FOpen => {
                set_arg(0, ptr_w);
                set_arg(1, ptr_w);
            }
            ExternPrim::FPutC => {
                set_arg(0, 4);
                set_arg(1, ptr_w);
            }
            ExternPrim::FRead | ExternPrim::FWrite => {
                set_arg(0, ptr_w);
                set_arg(1, ptr_w);
                set_arg(2, ptr_w);
                set_arg(3, ptr_w);
            }
            ExternPrim::FSeek => {
                set_arg(0, ptr_w);
                set_arg(1, long_w);
                set_arg(2, 4);
            }
            ExternPrim::GetChar => {}
            _ => unreachable!(),
        }
        self.b.set_call_arg_widths(c.call, widths);
        self.b.set_call_low_word_args(c.call, low_mask);
        c.value
    }

    pub(super) fn emit_copy_cstr_bounded(
        &mut self,
        dst: ValueId,
        src: ValueId,
        src_len: ValueId,
        dst_cap: i64,
    ) {
        let cap_v = self.b.imm(dst_cap);
        let _ = self.emit_copy_cstr_cap(dst, src, src_len, cap_v);
        let last = self.b.binop_imm(BinOp::Add, dst, dst_cap - 1);
        let zero = self.b.imm(0);
        self.b.store(last, zero, StoreKind::I8);
    }

    fn emit_copy_cstr_cap(
        &mut self,
        dst: ValueId,
        src: ValueId,
        src_max: ValueId,
        dst_cap: ValueId,
    ) -> ValueId {
        let idx_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(idx_slot, zero, StoreKind::I64);
        let head = self.b.new_block();
        let check_src = self.b.new_block();
        let check_ch = self.b.new_block();
        let copy_blk = self.b.new_block();
        let done = self.b.new_block();
        let nul_blk = self.b.new_block();
        let exit = self.b.new_block();
        self.b.jmp(head);
        self.b.switch_to(head);
        let i = self.b.load_local(idx_slot, LoadKind::I64);
        let lt_cap = self.b.binop(BinOp::Ult, i, dst_cap);
        self.b.branch_zero(lt_cap, done, check_src);
        self.b.switch_to(check_src);
        let lt_src = self.b.binop(BinOp::Ult, i, src_max);
        self.b.branch_zero(lt_src, done, check_ch);
        self.b.switch_to(check_ch);
        let sp = self.b.binop(BinOp::Add, src, i);
        let ch = self.b.load(sp, LoadKind::U8);
        self.b.branch_zero(ch, done, copy_blk);
        self.b.switch_to(copy_blk);
        let dp = self.b.binop(BinOp::Add, dst, i);
        self.b.store(dp, ch, StoreKind::I8);
        let next = self.b.binop_imm(BinOp::Add, i, 1);
        self.b.store_local(idx_slot, next, StoreKind::I64);
        self.b.jmp(head);
        self.b.switch_to(done);
        let fin_i = self.b.load_local(idx_slot, LoadKind::I64);
        let has_room = self.b.binop(BinOp::Ult, fin_i, dst_cap);
        self.b.branch_zero(has_room, exit, nul_blk);
        self.b.switch_to(nul_blk);
        let np = self.b.binop(BinOp::Add, dst, fin_i);
        let z = self.b.imm(0);
        self.b.store(np, z, StoreKind::I8);
        self.b.jmp(exit);
        self.b.switch_to(exit);
        self.b.load_local(idx_slot, LoadKind::U32)
    }

    pub(super) fn emit_call_raw(
        &mut self,
        callee: &Callee,
        args: &[TypedArg],
        ret_ty: M2TypeId,
        result: ResultPlace,
    ) -> ValueId {
        let (out_addr, mut result_slot) = match result {
            ResultPlace::Scalar => (None, None),
            ResultPlace::Temporary { addr, slot } => (Some(addr), Some(slot)),
            ResultPlace::Destination(addr) => (Some(addr), None),
        };
        if let Callee::Extern(prim) = callee {
            if matches!(prim, ExternPrim::Sqrt) && self.types().wide_real(ret_ty) {
                let TypedArg::Value(expr) = &args[0] else {
                    unreachable!()
                };
                let x = self.emit_expr(expr);
                let root = self.real_call("sqrtl", &[(x, ret_ty)], ret_ty);
                if let Some(addr) = out_addr {
                    self.b.mcpy(addr, root, 16, 16);
                }
                return root;
            }
            return self.emit_extern_call(*prim, args);
        }
        enum CallKind {
            Direct(usize, Option<ValueId>),
            Indirect(ValueId),
            Foreign(usize, bool, usize, bool),
        }
        let (abi, kind) = match callee {
            Callee::Extern(_) => unreachable!(),
            Callee::Direct { proc, static_link } => {
                let p = &self.module.typed.procs[proc.index()];
                let abi = build_proc_abi(&self.module.typed.types, &self.module.abi, p);
                let sl_val = if p.needs_static_link {
                    Some(match static_link {
                        StaticLinkSource::CurrentFrame => self
                            .b
                            .local_addr(self.capture_frame_slot.expect("capture frame")),
                        StaticLinkSource::Walk(0) => self
                            .b
                            .load_local(self.static_link_slot.expect("static link"), LoadKind::I64),
                        StaticLinkSource::Walk(hops) => self.walk_static_link(*hops + 1),
                        StaticLinkSource::None => self.b.imm(0),
                    })
                } else {
                    None
                };
                (abi, CallKind::Direct(ModuleIrGen::ent_pc_of(*proc), sl_val))
            }
            Callee::Indirect(fn_expr) => {
                let fn_val = self.emit_expr(fn_expr);
                let ty = self.types().resolve_opaque(fn_expr.ty);
                let mut sig = match &self.types().get(ty).kind {
                    M2TypeKind::Procedure(sig) => sig.clone(),
                    _ => ProcSig {
                        params: Vec::new(),
                        return_type: None,
                        optional_result: false,
                    },
                };
                for param in &mut sig.params {
                    if !param.is_var && self.types().widen_indirect_cardinal(param.ty) {
                        param.ty = self.types().ty_address;
                    }
                }
                let abi = build_sig_abi(&self.module.typed.types, &self.module.abi, &sig, false);
                (abi, CallKind::Indirect(fn_val))
            }
            Callee::Foreign {
                symbol,
                sig,
                is_variadic,
                c_abi,
                ..
            } => {
                let mut abi = build_sig_abi_ex(
                    &self.module.typed.types,
                    &self.module.abi,
                    sig,
                    false,
                    *c_abi,
                );
                let fixed_len = abi.params.len();
                if *is_variadic && args.len() > sig.params.len() {
                    let ptr_w = self.module.target.ptr_width_bytes() as u32;
                    for arg in &args[sig.params.len()..] {
                        let idx = abi.params.len();
                        let mut agg = None;
                        let (is_fp, width) = match arg {
                            TypedArg::Value(e)
                                if self
                                    .module
                                    .typed
                                    .types
                                    .real_width(e.ty)
                                    .is_some_and(|w| !w.wide()) =>
                            {
                                (true, 8)
                            }
                            TypedArg::Value(e) => {
                                let resolved = self.module.typed.types.resolve_opaque(e.ty);
                                if self.module.typed.types.is_aggregate(resolved) {
                                    let types = &self.module.typed.types;
                                    let form = self.module.abi.arg(types, resolved, true);
                                    let w = if matches!(form, AggArg::Bits) {
                                        8
                                    } else {
                                        ptr_w
                                    };
                                    agg = Some(form);
                                    (false, w)
                                } else if let Some((iw, _)) =
                                    self.module.typed.types.load_width(resolved)
                                {
                                    let b = match iw {
                                        IntWidth::I64 => 8,
                                        _ => 4,
                                    };
                                    (false, b)
                                } else {
                                    (false, ptr_w)
                                }
                            }
                            TypedArg::Var(_) | TypedArg::OpenArray { .. } => (false, ptr_w),
                        };
                        if idx < 64 {
                            abi.widths.set(idx, width);
                        } else {
                            let pos = idx - 64;
                            if abi.extra_widths.len() <= pos {
                                abi.extra_widths.resize(pos + 1, 8);
                            }
                            abi.extra_widths[pos] = width as u8;
                        }
                        let sign_extended = matches!(
                            arg,
                            TypedArg::Value(TypedExpr {
                                kind: TypedExprKind::Int(_),
                                ..
                            })
                        );
                        if is_fp {
                            abi.fp_mask.set(idx);
                        } else if width <= 4 && idx < 64 && !sign_extended {
                            abi.low_word_mask |= 1u64 << idx;
                        }
                        abi.params.push(AbiParam {
                            is_fp,
                            is_f32: false,
                            load: if is_fp {
                                LoadKind::F64
                            } else if width <= 4 {
                                LoadKind::U32
                            } else {
                                LoadKind::I64
                            },
                            store: if is_fp {
                                StoreKind::F64
                            } else if width <= 4 {
                                StoreKind::I32
                            } else {
                                StoreKind::I64
                            },
                            agg,
                        });
                    }
                }
                let sym_idx = self.module.ensure_foreign_symbol(symbol, *is_variadic);
                (
                    abi,
                    CallKind::Foreign(sym_idx, *is_variadic, fixed_len, *c_abi),
                )
            }
        };

        let is_c_foreign = matches!(kind, CallKind::Foreign(_, _, _, true));
        let ret_t = self.types().get(self.types().resolve_opaque(ret_ty));
        let ret_temp = abi.ret_agg().map(|d| {
            let ridx = self.b.intern_agg_desc(d.clone());
            let size = ret_t.size.max(u64::from(d.size));
            (
                ridx,
                self.b
                    .alloc_synthetic_struct(size as i64, ret_t.align as i64),
            )
        });
        let mut arg_vals = Vec::with_capacity(abi.params.len());
        let ret_out_ptr = abi.ret_out_ptr();
        if ret_out_ptr {
            let out = out_addr.unwrap_or_else(|| {
                let slot = self
                    .b
                    .alloc_synthetic_struct(ret_t.size as i64, ret_t.align as i64);
                result_slot = Some(slot);
                self.b.local_addr(slot)
            });
            arg_vals.push(out);
        }
        if let CallKind::Direct(_, Some(sl)) = kind {
            arg_vals.push(sl);
        }

        let mut arg_aggs: Vec<Option<u32>> = Vec::new();
        for arg in args {
            match arg {
                TypedArg::Value(expr) => {
                    let resolved = self.types().resolve_opaque(expr.ty);
                    if self.types().is_aggregate(resolved) {
                        let form = abi.params.get(arg_vals.len()).and_then(|p| p.agg.clone());
                        let t = self.types().get(resolved);
                        // Microsoft x64 aligns the copy passed by reference to 16.
                        let win64_copy = matches!(form, Some(AggArg::Copy))
                            && matches!(self.module.target, Target::PeX64(_));
                        let align = if win64_copy { t.align.max(16) } else { t.align };
                        let slot = self.b.alloc_synthetic_struct(t.size as i64, align as i64);
                        let addr = self.b.local_addr(slot);
                        self.emit_store_aggregate(addr, expr);
                        match form {
                            Some(AggArg::Bytes(desc)) => {
                                arg_aggs.resize(abi.params.len(), None);
                                arg_aggs[arg_vals.len()] = Some(self.b.intern_agg_desc(desc));
                                arg_vals.push(addr);
                            }
                            Some(AggArg::Bits) => {
                                let (size, align) = (t.size as u32, t.align as u32);
                                arg_vals.push(self.b.aggregate_bits(addr, size, align, false));
                            }
                            _ => arg_vals.push(addr),
                        }
                    } else {
                        let mut v = self.emit_expr(expr);
                        if matches!(kind, CallKind::Indirect(_))
                            && self.types().widen_indirect_cardinal(resolved)
                        {
                            v = self.renormalize(v, resolved);
                        }
                        if self.module.runtime_checks
                            && !matches!(expr.kind, TypedExprKind::Convert { .. })
                        {
                            self.emit_subrange_check(v, expr.ty);
                        }
                        arg_vals.push(v);
                    }
                }
                TypedArg::Var(lv) => {
                    let addr = self.emit_lvalue_addr(lv);
                    arg_vals.push(addr);
                }
                TypedArg::OpenArray { source, dims, .. } => {
                    let ptr = self.emit_open_source_ptr(source);
                    arg_vals.push(ptr);
                    if !is_c_foreign {
                        for dim in dims {
                            let h = self.emit_open_dim(dim);
                            arg_vals.push(h);
                        }
                    }
                }
            }
        }

        let n_args = arg_vals.len();
        let is_user_call = !matches!(kind, CallKind::Foreign(..));
        let call = match kind {
            CallKind::Direct(pc, _) => self.b.call(
                pc,
                arg_vals,
                n_args,
                abi.ret_is_fp,
                abi.fp_mask,
                CallConv::Target,
            ),
            CallKind::Indirect(fn_val) => self.b.call_indirect(
                fn_val,
                arg_vals,
                false,
                n_args,
                abi.ret_is_fp,
                abi.fp_mask,
                CallConv::Target,
            ),
            CallKind::Foreign(pc, is_variadic, fixed_len, _) => {
                let c = self.b.call(
                    pc,
                    arg_vals,
                    if is_variadic { fixed_len } else { n_args },
                    abi.ret_is_fp,
                    abi.fp_mask,
                    CallConv::Target,
                );
                if is_variadic {
                    self.b.set_call_variadic(c, fixed_len);
                }
                c
            }
        };
        self.b.set_call_arg_widths(call, abi.widths);
        if !abi.extra_widths.is_empty() {
            self.b.set_call_extra_arg_widths(call, abi.extra_widths);
        }
        if !arg_aggs.is_empty() {
            self.b.set_call_arg_aggs(call, arg_aggs);
        }
        if let Some((ridx, slot)) = ret_temp {
            self.b.set_call_ret_agg(call, ridx, slot);
        } else if ret_out_ptr && let Some(slot) = result_slot {
            self.b.set_call_out_slot(call, slot);
        }
        self.b.set_call_low_word_args(call, abi.low_word_mask);
        if let Some(tag) = abi.ret_c5_tag {
            self.b.set_call_ret_type_tag(call, Some(tag));
        }
        let res = if abi.ret_is_f32 {
            self.b.mark_f32(call)
        } else if out_addr.is_none() && !abi.ret_is_fp {
            self.renormalize(call, ret_ty)
        } else {
            call
        };
        if is_user_call {
            self.emit_exc_check();
        }
        if let (Some((_, slot)), Some(out)) = (ret_temp, out_addr) {
            let src = self.b.local_addr(slot);
            let t = self.types().get(self.types().resolve_opaque(ret_ty));
            self.b.mcpy(out, src, t.size as i64, t.align.max(1) as u32);
        }
        res
    }
}
