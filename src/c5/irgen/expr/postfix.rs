//! Postfix expressions: calls, member access, subscripting,
//! postfix increment and compound literals (C99 6.5.2).

use super::super::access::{load_kind_for, load_place, seg_copy_bytes};
use super::super::atomic::{RmwOpen, RmwPlace};
use super::super::types::{
    arg_value_ty, arg_width, extend_scalar_call_result, is_float_ty, is_floating_scalar,
    low_word_param,
};
use super::super::*;
use crate::c5::codegen::abi_classify::RegClass;
/// A struct or union member access (C99 6.5.2.3), shared by the read and
/// the bitfield write.
pub(super) struct MemberRef {
    /// Address producer for the containing object.
    pub obj: ExprId,
    /// Byte offset of the member. For a bitfield the parser has already
    /// pointed it at the storage unit.
    pub field_off: i64,
    /// The member's type.
    pub ty: i64,
}

/// `aggs` one position up, past the hidden out-pointer argument.
fn after_out_ptr(aggs: &[Option<u32>]) -> alloc::vec::Vec<Option<u32>> {
    let mut shifted = alloc::vec![None; aggs.len() + 1];
    shifted[1..].clone_from_slice(aggs);
    shifted
}

/// The FP mask of a call through `abi`: empty for a variadic callee under
/// the Microsoft ARM64 convention, which takes every argument in the
/// integer bank, a named `float` as its 32 bits; else `fp_mask`.
fn call_fp_mask(
    abi: crate::c5::codegen::Abi,
    callee_variadic: bool,
    fp_mask: crate::c5::ir::FpMask,
) -> crate::c5::ir::FpMask {
    if callee_variadic && abi.win_arm64_variadic() {
        crate::c5::ir::FpMask::EMPTY
    } else {
        fp_mask
    }
}

/// One call site's arguments and the ABI facts that place them.
struct CallArgs<'e> {
    /// Argument expressions in source order.
    exprs: &'e [ExprId],
    /// The value each argument lowered to.
    vals: alloc::vec::Vec<ValueId>,
    /// Bit per argument, set when the argument is a floating-point scalar,
    /// so `plan_call_args` places it in the right register bank.
    fp_mask: crate::c5::ir::FpMask,
    /// The convention the callee declares.
    conv: crate::c5::codegen::CallConv,
    /// The call expression's type.
    ty: i64,
}

impl<'a> Walker<'a> {
    /// C99 6.5.2.2 function call.
    pub(super) fn walk_call(
        &mut self,
        b: &mut SsaBuilder,
        callee: ExprId,
        args: &'a [ExprId],
        ty: i64,
    ) -> Result<ValueId, WalkError> {
        // `__builtin_va_arg_pack()` is no value; the inliner supplies it.
        let pack = args.last().is_some_and(|&a| {
            matches!(self.ast.expr(a), Expr::Intrinsic { kind, .. }
                if *kind == crate::c5::op::Intrinsic::VaArgPack as i64)
        });
        let args = if pack { &args[..args.len() - 1] } else { args };
        let result = self.walk_call_args(b, callee, args, ty, pack);
        debug_assert!(!b.pack_pending(), "a packed call built no call");
        result
    }

    /// [`Self::walk_call`] less the argument pack, when `pack`.
    fn walk_call_args(
        &mut self,
        b: &mut SsaBuilder,
        callee: ExprId,
        args: &'a [ExprId],
        ty: i64,
        pack: bool,
    ) -> Result<ValueId, WalkError> {
        let callee_conv = self.callee_conv(callee);
        // A dllimport function is called through the address its import
        // slot holds, and under `-fno-plt` one the link resolves through
        // the address its GOT entry holds.
        let through_slot = matches!(self.ast.expr(callee), Expr::Ident { sym, .. }
            if self.symbols.get(*sym as usize).is_some_and(|s| s.dllimport || self.named_refs.calls_through_got(s)));
        // A host-ABI aggregate return carries no hidden argument and
        // takes the normal path below, which tags the call's `ret_agg` /
        // `ret_slot` instead.
        if self.returns_through_out_ptr(callee_conv, ty)
            && !through_slot
            && let Expr::Ident {
                sym, class, val, ..
            } = self.ast.expr(callee)
            && (*class == Token::Fun as i64 || binding_defined_here(self.symbols, *sym, *class))
            && bound_later(self.symbols, *sym, *class).is_none()
        {
            // TODO: a packed call to a function returning through the out-pointer.
            if pack {
                return Err(WalkError::Unsupported(
                    "`__builtin_va_arg_pack` passed to a function returning a structure in memory",
                ));
            }
            return self.call_direct_out_ptr(b, *sym, *val, args, callee_conv, ty);
        }
        // The callee's evaluation order relative to the arguments
        // follows the parser: a non-Ident callee (`*fp(...)`, a struct
        // field) is evaluated before them, and an Ident holding a
        // function pointer after them, by the branch below.
        let indirect_target: Option<ValueId> = if let Expr::Ident { .. } = self.ast.expr(callee) {
            None
        } else {
            Some(self.walk_expr_rvalue(b, callee)?)
        };
        let mut arg_vals: alloc::vec::Vec<ValueId> = alloc::vec::Vec::with_capacity(args.len());
        // C99 6.5.2.2p7 + ABI: a bit per FP-typed argument, so
        // `plan_call_args` places each argument in the right register
        // class. The argument's snapshotted type already carries the
        // implicit int-to-double lift the parser emitted here.
        let mut fp_arg_mask = crate::c5::ir::FpMask::EMPTY;
        for (i, a) in args.iter().enumerate() {
            let sve = crate::c5::ast::expr_ty(self.ast.expr(*a)).and_then(|t| self.sve_kind(t));
            arg_vals.push(match sve {
                Some(_) => self.walk_sve_value(b, *a)?,
                None => self.walk_copy_operand(b, *a)?,
            });
            if arg_value_ty(self.ast.expr(*a))
                .is_some_and(|t| self.crosses_in_fp_reg(callee_conv, t))
            {
                fp_arg_mask.set(i);
            }
        }
        let call_args = CallArgs {
            exprs: args,
            vals: arg_vals,
            fp_mask: fp_arg_mask,
            conv: callee_conv,
            ty,
        };
        if pack {
            b.pack_next_call();
        }
        if let Expr::Ident {
            sym, class, val, ..
        } = self.ast.expr(callee)
            && !through_slot
        {
            if let Some(index) = bound_later(self.symbols, *sym, *class) {
                return self.call_binding(b, *sym, index, call_args);
            }
            if *class == Token::Fun as i64 || binding_defined_here(self.symbols, *sym, *class) {
                return self.call_direct(b, *sym, *val, call_args);
            }
            if *class == Token::Sys as i64 {
                return self.call_binding(b, *sym, *val, call_args);
            }
        }
        if through_slot
            && let Expr::Ident { sym, .. } = self.ast.expr(callee)
            && self.symbols[*sym as usize].is_returns_twice_callee()
        {
            b.mark_returns_twice();
        }
        self.call_through_pointer(b, callee, indirect_target, call_args)
    }

    /// True when the call returns its aggregate through the c5
    /// out-pointer convention: the caller allocates the result object
    /// and passes its address as the hidden first argument.
    pub(super) fn returns_through_out_ptr(
        &self,
        conv: crate::c5::codegen::CallConv,
        ty: i64,
    ) -> bool {
        matches!(
            crate::c5::compiler::struct_return_abi_conv(self.structs, self.target, conv, ty),
            crate::c5::compiler::StructReturnAbi::OutPtr
        )
    }

    fn hidden_result_ptr_is_host(&self, conv: crate::c5::codegen::CallConv) -> bool {
        matches!(
            self.target.abi_row(conv),
            crate::Target::LinuxX64
                | crate::Target::WindowsX64
                | crate::Target::Wasm32
                | crate::Target::Wasm32Wasi
                | crate::Target::Wasm64
                | crate::Target::Wasm64Wasi
        )
    }

    /// A direct call whose c5 out-pointer return prepends the result
    /// address as argument 0. The expression yields that address.
    fn call_direct_out_ptr(
        &mut self,
        b: &mut SsaBuilder,
        sym: u32,
        val: i64,
        exprs: &'a [ExprId],
        conv: crate::c5::codegen::CallConv,
        ty: i64,
    ) -> Result<ValueId, WalkError> {
        if self.symbols[sym as usize].is_returns_twice_callee() {
            b.mark_returns_twice();
        }
        let (result_slot, out_arg) = self.out_ptr_arg(b, ty);
        let variadic = self.fun_is_variadic(sym);
        let hidden = self.hidden_result_ptr_is_host(conv);
        let mut vals: alloc::vec::Vec<ValueId> = alloc::vec::Vec::with_capacity(exprs.len());
        let mut fp_mask = crate::c5::ir::FpMask::EMPTY;
        for (i, a) in exprs.iter().enumerate() {
            let arg_ty = arg_value_ty(self.ast.expr(*a));
            if hidden {
                vals.push(self.walk_copy_operand(b, *a)?);
                if arg_ty.is_some_and(|t| self.crosses_in_fp_reg(conv, t)) {
                    fp_mask.set(i);
                }
                continue;
            }
            let mut v = self.walk_expr_rvalue(b, *a)?;
            // The all-integer cdecl carries each argument in an 8-byte
            // cell the callee reads a floating-point parameter from as a
            // double, so a `float` widens and round-trips through an
            // integer slot rather than reaching it in its 4-byte form.
            if arg_ty.map(is_float_ty).unwrap_or(false) {
                let widened = b.fp_widen_to_f64(v);
                let slot = b.alloc_synthetic_local();
                b.store_local(slot, widened, StoreKind::I64);
                v = b.load_local(slot, LoadKind::I64);
            }
            vals.push(v);
        }
        let target_pc = live_fun_val(self.symbols, sym, val);
        let named = if variadic {
            self.fun_fixed_args(sym).min(exprs.len())
        } else if self.win64_unprototyped(sym, conv) {
            0
        } else {
            exprs.len()
        };
        let mut args = CallArgs {
            exprs,
            vals,
            fp_mask,
            conv,
            ty,
        };
        let arg_aggs = self.call_arg_aggs(b, &mut args, named, Some(sym), hidden);
        let call_fp_mask = if hidden {
            self.hidden_ptr_fp_mask(b, &mut args, variadic, named)
        } else {
            crate::c5::ir::FpMask::EMPTY
        };
        let mut all_args: alloc::vec::Vec<ValueId> =
            alloc::vec::Vec::with_capacity(exprs.len() + 1);
        all_args.push(out_arg);
        all_args.extend_from_slice(&args.vals);
        // Not FP-valued: the result is an address; the out-pointer is fixed argument 0.
        let call = emit_direct_call(
            b,
            target_pc,
            sym,
            all_args,
            1 + named,
            false,
            call_fp_mask,
            conv,
        );
        if hidden && variadic {
            b.set_call_variadic(call, 1 + named);
        }
        let params = Some(self.symbols[sym as usize].params());
        self.set_arg_widths(b, call, params, named, exprs, 1);
        b.set_call_out_slot(call, result_slot);
        if !arg_aggs.is_empty() {
            b.set_call_arg_aggs(call, after_out_ptr(&arg_aggs));
        }
        Ok(b.local_addr(result_slot))
    }

    /// A direct call to a function this unit declares (`Token::Fun`).
    fn call_direct(
        &mut self,
        b: &mut SsaBuilder,
        sym: u32,
        val: i64,
        mut args: CallArgs<'a>,
    ) -> Result<ValueId, WalkError> {
        let (conv, ty, fp_mask) = (args.conv, args.ty, args.fp_mask.clone());
        // A returns-twice callee reached through a declaration of its own
        // rather than through the header binding (`call_binding`) marks
        // the caller just the same: the frame is re-entered either way.
        if self.symbols[sym as usize].is_returns_twice_callee() {
            b.mark_returns_twice();
        }
        let callee_variadic = self.fun_is_variadic(sym);
        let abi = self.target.abi_for(conv);
        // The symbol's parameter list holds the pre-ellipsis parameters, so the
        // arguments past them are the variadic ones.
        let fixed_args = if callee_variadic {
            self.fun_fixed_args(sym).min(args.exprs.len())
        } else if self.win64_unprototyped(sym, conv) {
            0
        } else {
            args.exprs.len()
        };
        let named = self.symbols[sym as usize].params().len();
        let arg_aggs = self.call_arg_aggs(b, &mut args, named, Some(sym), true);

        // C99 6.5.2.2p6: a variadic floating-point argument widens to
        // `double` under a host variadic ABI but stays FP-classed --
        // riding an FP argument register on the register-save hosts, and
        // read back as a double from the 8-byte stack stride on macOS
        // arm64. The named arguments keep their FP-bank placement either
        // way, so the call passes the real `fp_mask`.
        if callee_variadic
            && (abi.variadic_on_stack || abi.sysv_host_variadic() || abi.aarch64_host_variadic())
        {
            self.widen_variadic_fp(b, &mut args, fixed_args);
            let fp_return = self.crosses_in_fp_reg(conv, ty);
            let target_pc = live_fun_val(self.symbols, sym, val);
            let call = emit_direct_call(
                b, target_pc, sym, args.vals, fixed_args, fp_return, fp_mask, conv,
            );
            b.set_call_variadic(call, fixed_args);
            let params = Some(self.symbols[sym as usize].params());
            self.set_arg_widths(b, call, params, fixed_args, args.exprs, 0);
            if !arg_aggs.is_empty() {
                b.set_call_arg_aggs(call, arg_aggs);
            }
            let ret_temp = self.call_ret_temp(b, conv, ty);
            return Ok(self.call_result(b, call, ret_temp, ty, true));
        }
        // A variadic callee reaching here is on a `variadic_int_only` host
        // (the Microsoft conventions): Microsoft x64 keeps a floating-point
        // argument in its FP register and copies it into the integer one at
        // the call, Windows arm64 passes every argument in the integer bank.
        if callee_variadic {
            self.widen_variadic_fp(b, &mut args, fixed_args);
        }
        let call_fp_mask = call_fp_mask(abi, callee_variadic, fp_mask);
        // C99 6.2.5p10: a floating-point return rides the FP return
        // register; tag the call so the codegen reads it there.
        let fp_return = self.crosses_in_fp_reg(conv, ty);
        let target_pc = live_fun_val(self.symbols, sym, val);
        // The aggregate return temp is reserved before the call: its
        // frame slot rides on the call instruction rather than as an SSA
        // operand, so it survives value renumbering.
        let ret_temp = self.call_ret_temp(b, conv, ty);
        let call = emit_direct_call(
            b,
            target_pc,
            sym,
            args.vals,
            fixed_args,
            fp_return,
            call_fp_mask,
            conv,
        );
        if callee_variadic {
            b.set_call_variadic(call, fixed_args);
        }
        let params = Some(self.symbols[sym as usize].params());
        self.set_arg_widths(b, call, params, fixed_args, args.exprs, 0);
        if !arg_aggs.is_empty() {
            b.set_call_arg_aggs(call, arg_aggs);
        }
        Ok(self.call_result(b, call, ret_temp, ty, true))
    }

    /// Tag each by-value aggregate argument with its host-ABI layout, so the
    /// call site marshals it where the callee reads it (AAPCS64 6.8.2 /
    /// System V 3.2.3). The first `named` arguments classify by `proto`'s
    /// parameters, or by their own types, which the parser narrowed to them;
    /// an all-integer out-pointer callee takes those by address (`named_by_value` false).
    /// A later argument classifies by its own type, and an aggregate of at most
    /// one eightbyte the general-purpose bank carries rides as a loaded integer.
    fn call_arg_aggs(
        &mut self,
        b: &mut SsaBuilder,
        args: &mut CallArgs<'_>,
        named: usize,
        proto: Option<u32>,
        named_by_value: bool,
    ) -> alloc::vec::Vec<Option<u32>> {
        let mut arg_aggs: alloc::vec::Vec<Option<u32>> = alloc::vec::Vec::new();
        for i in 0..args.vals.len() {
            let variadic = i >= named;
            let agg_ty = if !variadic {
                if !named_by_value {
                    continue;
                }
                match proto {
                    Some(sym) => Some(self.symbols[sym as usize].params()[i]),
                    None => arg_value_ty(self.ast.expr(args.exprs[i])),
                }
            } else {
                arg_value_ty(self.ast.expr(args.exprs[i]))
            };
            let Some(ty_tag) = agg_ty else {
                continue;
            };
            if self.pass_by_reference(b, args, i, ty_tag, variadic) {
                continue;
            }
            if variadic
                && is_struct_value_ty(ty_tag)
                && self.struct_size(ty_tag) <= 8
                && self.agg_arg_rides_as_integer(args.conv, ty_tag)
            {
                let vol = is_volatile_ty(ty_tag) || self.expr_is_volatile(args.exprs[i]);
                args.vals[i] = self.small_aggregate_bits(b, args.vals[i], ty_tag, vol);
                continue;
            }
            self.record_arg_agg(b, &mut arg_aggs, args, i, ty_tag);
        }
        arg_aggs
    }

    /// The bytes of the aggregate of `ty`, at most eight, at `addr` as an
    /// integer, the first byte least significant: accesses that stay inside
    /// the object, each carrying the alignment its offset has.
    fn small_aggregate_bits(
        &self,
        b: &mut SsaBuilder,
        addr: ValueId,
        ty: i64,
        volatile: bool,
    ) -> ValueId {
        let size = self.struct_size(ty) as u32;
        let align = self.struct_align(ty);
        let mut bits: Option<ValueId> = None;
        for (off, width) in crate::c5::codegen::access_pieces(0, size, align, false) {
            let kind = match width {
                8 => LoadKind::I64,
                4 => LoadKind::U32,
                2 => LoadKind::U16,
                _ => LoadKind::U8,
            };
            let at = if off == 0 {
                addr
            } else {
                b.binop_imm(BinOp::Add, addr, i64::from(off))
            };
            let bound = offset_align(align, i64::from(off));
            let proven = if bound < width { bound as u8 } else { 0 };
            let piece = b.load_at(at, kind, volatile, proven);
            let piece = if off == 0 {
                piece
            } else {
                b.binop_imm(BinOp::Shl, piece, i64::from(off * 8))
            };
            bits = Some(bits.map_or(piece, |acc| b.binop(BinOp::Or, acc, piece)));
        }
        bits.unwrap_or_else(|| b.imm(0))
    }

    /// Pass argument `i`, an aggregate of `ty` the call's convention passes
    /// by reference, as the address of a copy the callee owns (AAPCS64 B.4;
    /// the Microsoft x64 convention, which aligns the copy to 16). False,
    /// leaving the argument alone, for any other argument.
    fn pass_by_reference(
        &self,
        b: &mut SsaBuilder,
        args: &mut CallArgs<'_>,
        i: usize,
        ty: i64,
        variadic: bool,
    ) -> bool {
        if !crate::c5::compiler::passes_by_reference(
            self.structs,
            self.target,
            args.conv,
            ty,
            variadic,
        ) {
            return false;
        }
        let size = self.struct_size(ty);
        let align = self.struct_align(ty);
        let win64 = matches!(self.target.abi_row(args.conv), crate::Target::WindowsX64);
        let copy_align = if win64 { align.max(16) } else { align };
        let slot = b.alloc_synthetic_struct(size, i64::from(copy_align));
        let dst = b.local_addr(slot);
        if is_volatile_ty(ty) || self.expr_is_volatile(args.exprs[i]) {
            let none = AsmSeg::None;
            seg_copy_bytes(b, dst, none, args.vals[i], none, size, align, true, false);
        } else {
            b.mcpy(dst, args.vals[i], size, align);
        }
        args.vals[i] = dst;
        true
    }

    /// Whether a by-value aggregate argument of `ty`, at most an eightbyte,
    /// is passed on `conv`'s ABI as its bytes in one general-purpose
    /// register. Not one the ABI gives no register (an empty aggregate), the
    /// SIMD bank, or memory: System V 3.2.3 sends an aggregate with an
    /// unaligned field there whatever its size.
    fn agg_arg_rides_as_integer(&self, conv: crate::c5::codegen::CallConv, ty: i64) -> bool {
        use crate::c5::codegen::abi_classify::{AggClass, classify_aggregate};
        let Some(desc) =
            crate::c5::compiler::host_abi_agg_desc_conv(self.structs, self.target, conv, ty)
        else {
            return true;
        };
        match classify_aggregate(&desc, self.target.abi_for(conv), false) {
            AggClass::Regs(c) => {
                !c.is_empty() && !(c.iter()).any(|r| matches!(r, RegClass::Sse | RegClass::Vector))
            }
            _ => false,
        }
    }

    /// Record argument `i`'s host-ABI aggregate layout in `aggs`, which
    /// stays empty until some argument needs one, and pass a `long double`
    /// as its image. Inert on the ABIs and sizes the classifier declines.
    fn record_arg_agg(
        &self,
        b: &mut SsaBuilder,
        aggs: &mut alloc::vec::Vec<Option<u32>>,
        args: &mut CallArgs<'_>,
        i: usize,
        ty_tag: i64,
    ) {
        let Some(desc) = crate::c5::compiler::host_abi_agg_desc_conv(
            self.structs,
            self.target,
            args.conv,
            ty_tag,
        ) else {
            return;
        };
        if aggs.is_empty() {
            *aggs = alloc::vec![None; args.vals.len()];
        }
        aggs[i] = Some(b.intern_agg_desc(desc));
    }

    /// Reserve the frame temp an aggregate return lands in, with its
    /// interned descriptor. `None` unless the host ABI hands the return
    /// back in the result registers or through the indirect-result
    /// register.
    pub(super) fn call_ret_temp(
        &self,
        b: &mut SsaBuilder,
        conv: crate::c5::codegen::CallConv,
        ty: i64,
    ) -> Option<(u32, i64)> {
        if let crate::c5::compiler::StructReturnAbi::Regs(desc)
        | crate::c5::compiler::StructReturnAbi::Indirect(desc) =
            crate::c5::compiler::struct_return_abi_conv(self.structs, self.target, conv, ty)
        {
            let ridx = b.intern_agg_desc(desc.clone());
            let slot = b.alloc_synthetic_struct(desc.size as i64, i64::from(desc.align));
            return Some((ridx, slot));
        }
        None
    }

    /// The value a call expression yields. An aggregate return is the
    /// temp's address, filled from the result registers or written
    /// through the indirect-result pointer; a `float` result is tagged
    /// single-precision (C99 6.2.5p10). `extend` widens a narrow scalar
    /// return whose high bits the callee may leave undefined.
    pub(super) fn call_result(
        &mut self,
        b: &mut SsaBuilder,
        call: ValueId,
        ret_temp: Option<(u32, i64)>,
        ty: i64,
        extend: bool,
    ) -> ValueId {
        b.set_call_ret_type_tag(call, Some(ty));
        // An SVE result arrives in z0 or p0 (AAPCS64 6.9).
        if let Some(kind) = self.sve_kind(ty) {
            return b.sve_result(kind);
        }
        if let Some((ridx, slot)) = ret_temp {
            b.set_call_ret_agg(call, ridx, slot);
            self.call_temps.push(slot);
            let addr = b.local_addr(slot);
            // A binary64-held `long double` loads its image.
            if is_long_double_scalar(ty) && !self.wide_ld(ty) {
                return b.load(addr, load_kind_for(ty, self.target));
            }
            return addr;
        }
        if is_float_ty(ty) {
            return b.mark_f32(call);
        }
        if extend {
            return extend_scalar_call_result(b, call, ty, self.target);
        }
        call
    }

    /// The FP mask of a call passing the hidden result pointer as argument
    /// 0, once a variadic callee's protocol has widened a floating-point
    /// argument from `named` on to `double` (C99 6.5.2.2p6), in the FP bank
    /// on System V and in both banks on Microsoft x64.
    fn hidden_ptr_fp_mask(
        &self,
        b: &mut SsaBuilder,
        args: &mut CallArgs<'_>,
        variadic: bool,
        named: usize,
    ) -> crate::c5::ir::FpMask {
        if variadic {
            self.widen_variadic_fp(b, args, named);
        }
        args.fp_mask.shifted(1)
    }

    /// Whether a direct call on `conv` reaches `sym` without a prototype on
    /// the Microsoft x64 convention, which places such a call's arguments as
    /// a variadic call's.
    fn win64_unprototyped(&self, sym: u32, conv: crate::c5::codegen::CallConv) -> bool {
        self.target.abi_for(conv).position_indexed_args
            && live_fun_sym(self.symbols, sym).is_some_and(|s| !s.prototyped())
    }

    /// C99 6.5.2.2p6: widen each variadic floating-point argument to
    /// `double`, kept FP-classed.
    fn widen_variadic_fp(&self, b: &mut SsaBuilder, args: &mut CallArgs<'_>, fixed: usize) {
        for (i, a) in args.exprs.iter().enumerate() {
            if i < fixed {
                continue;
            }
            if arg_value_ty(self.ast.expr(*a))
                .map(is_floating_scalar)
                .unwrap_or(false)
            {
                args.vals[i] = b.fp_widen_to_f64(args.vals[i]);
            }
        }
    }

    /// Route each `float` argument through an integer slot as a widened
    /// `double`, the 8-byte pattern the all-integer cdecl reads a
    /// floating-point parameter from.
    fn widen_fp_through_int(&self, b: &mut SsaBuilder, args: &mut CallArgs<'_>) {
        for (i, a) in args.exprs.iter().enumerate() {
            if arg_value_ty(self.ast.expr(*a)).is_some_and(is_float_ty) {
                let widened = b.fp_widen_to_f64(args.vals[i]);
                let slot = b.alloc_synthetic_local();
                b.store_local(slot, widened, StoreKind::I64);
                args.vals[i] = b.load_local(slot, LoadKind::I64);
            }
        }
    }

    /// A call to a libc binding (`Token::Sys`), which follows the host
    /// ABI rather than the c5 cdecl shape. `val` is the binding index
    /// `Inst::CallExt` takes.
    fn call_binding(
        &mut self,
        b: &mut SsaBuilder,
        sym: u32,
        val: i64,
        mut args: CallArgs<'a>,
    ) -> Result<ValueId, WalkError> {
        // A returns-twice callee (the setjmp family, vfork) disables
        // spill-slot sharing in this function.
        if self.symbols[sym as usize].is_returns_twice_callee() {
            b.mark_returns_twice();
        }
        // A by-value struct argument to a libc binding is packed into
        // the platform-ABI argument registers (at most 16 bytes on
        // System V and AAPCS64), not passed by the c5 address
        // convention.
        let mut arg_aggs: alloc::vec::Vec<Option<u32>> = alloc::vec::Vec::new();
        let nparams = self.symbols[sym as usize].params().len();
        for i in 0..args.vals.len() {
            let arg_ty = if i < nparams {
                self.symbols[sym as usize].params()[i]
            } else {
                match arg_value_ty(self.ast.expr(args.exprs[i])) {
                    Some(t) => t,
                    None => continue,
                }
            };
            if self.pass_by_reference(b, &mut args, i, arg_ty, i >= nparams) {
                continue;
            }
            if (is_struct_value_ty(arg_ty) || is_long_double_scalar(arg_ty))
                && let Some(desc) =
                    crate::c5::compiler::host_abi_agg_desc(self.structs, self.target, arg_ty)
            {
                if arg_aggs.is_empty() {
                    arg_aggs = alloc::vec![None; args.vals.len()];
                }
                arg_aggs[i] = Some(b.intern_agg_desc(desc));
            }
        }
        let ty = args.ty;
        let callee = &self.symbols[sym as usize];
        let abi = self.target.abi_for(args.conv);
        let callee_variadic = callee.is_variadic();
        let fp_mask = call_fp_mask(abi, callee_variadic, args.fp_mask.clone());
        let params = callee.params();
        // System V AMD64 MEMORY class / Win64 oversize: the caller
        // allocates the result buffer and passes its address as the
        // hidden first integer argument, which shifts the FP-argument
        // mask and the aggregate descriptors by one slot. AArch64
        // returns this size through the indirect-result register, which
        // the `ret_agg` path below covers.
        if matches!(
            crate::c5::compiler::struct_return_abi(self.structs, self.target, ty),
            crate::c5::compiler::StructReturnAbi::OutPtr
        ) {
            let (result_slot, out_arg) = self.out_ptr_arg(b, ty);
            let mut shifted: alloc::vec::Vec<ValueId> =
                alloc::vec::Vec::with_capacity(args.vals.len() + 1);
            shifted.push(out_arg);
            shifted.extend_from_slice(&args.vals);
            let call = b.call_ext(val, shifted, fp_mask.shifted(1), false);
            if callee_variadic {
                b.set_call_variadic(call, nparams.min(args.exprs.len()) + 1);
            }
            self.set_arg_widths(b, call, Some(params), nparams, args.exprs, 1);
            b.set_call_out_slot(call, result_slot);
            if !arg_aggs.is_empty() {
                b.set_call_arg_aggs(call, after_out_ptr(&arg_aggs));
            }
            return Ok(b.local_addr(result_slot));
        }
        // A floating-point return is FP-classed (C99 6.2.5p10) so the
        // result rides d0 / xmm0 without a GPR bridge.
        let ret_temp = self.call_ret_temp(b, args.conv, ty);
        let fp_return = self.crosses_in_fp_reg(args.conv, ty);
        let call = b.call_ext(val, args.vals, fp_mask, fp_return);
        if callee_variadic {
            b.set_call_variadic(call, nparams.min(args.exprs.len()));
        }
        self.set_arg_widths(b, call, Some(params), nparams, args.exprs, 0);
        if !arg_aggs.is_empty() {
            b.set_call_arg_aggs(call, arg_aggs);
        }
        // The CallExt lowering extends a narrow return from the
        // binding's declared return type, leaving an unprototyped
        // binding unextended rather than truncating what may be a
        // pointer.
        Ok(self.call_result(b, call, ret_temp, ty, false))
    }

    /// A call through a function pointer: the pointed-to prototype
    /// drives the argument placement and the variadic dialect.
    fn call_through_pointer(
        &mut self,
        b: &mut SsaBuilder,
        callee: ExprId,
        indirect_target: Option<ValueId>,
        mut args: CallArgs<'a>,
    ) -> Result<ValueId, WalkError> {
        let (conv, ty, fp_mask) = (args.conv, args.ty, args.fp_mask.clone());
        // The pointed-to function's variadic-ness and named-parameter
        // count come from the callee's static type; any other callee
        // defaults to non-variadic and all-fixed.
        //
        // TODO: a variadic call whose prototype is not statically
        // recoverable takes that default and, under
        // `variadic_on_stack`, places the variadic tail in registers
        // rather than on the stack the callee's va_arg walks. Carrying
        // the prototype on the pointer's type would close this.
        let (callee_variadic, callee_fixed) = self.indirect_callee_proto(callee, args.exprs.len());
        let params = self.indirect_callee_params(callee);
        // Every ABI question below is asked of the pointed-to function's
        // own convention, not the target's default.
        let abi = self.target.abi_for(conv);
        // Microsoft x64 places a call without a prototype as a variadic one.
        let (callee_variadic, callee_fixed) = if abi.position_indexed_args
            && self
                .ast
                .callee_types
                .get(&callee)
                .is_some_and(|f| !f.params.prototyped)
        {
            (true, 0)
        } else {
            (callee_variadic, callee_fixed)
        };
        let target = match indirect_target {
            Some(t) => t,
            None => self.walk_expr_rvalue(b, callee)?,
        };
        let fp_return = self.crosses_in_fp_reg(conv, ty);
        let out_ptr = self.returns_through_out_ptr(conv, ty);
        let hidden = out_ptr && self.hidden_result_ptr_is_host(conv);
        let arg_aggs = self.call_arg_aggs(b, &mut args, callee_fixed, None, !out_ptr || hidden);
        // The FP mask moves past a hidden pointer; the all-integer cdecl
        // passes every argument as fixed with an empty one.
        if out_ptr {
            let (result_slot, out_arg) = self.out_ptr_arg(b, ty);
            let variadic = hidden && callee_variadic;
            let call_fp_mask = if hidden {
                self.hidden_ptr_fp_mask(b, &mut args, variadic, callee_fixed)
            } else {
                self.widen_fp_through_int(b, &mut args);
                crate::c5::ir::FpMask::EMPTY
            };
            let mut all_args: alloc::vec::Vec<ValueId> =
                alloc::vec::Vec::with_capacity(args.vals.len() + 1);
            all_args.push(out_arg);
            all_args.extend_from_slice(&args.vals);
            let fixed = if variadic {
                1 + callee_fixed
            } else {
                all_args.len()
            };
            let call =
                b.call_indirect(target, all_args, variadic, fixed, false, call_fp_mask, conv);
            self.set_arg_widths(b, call, params, callee_fixed, args.exprs, 1);
            b.set_call_out_slot(call, result_slot);
            if !arg_aggs.is_empty() {
                b.set_call_arg_aggs(call, after_out_ptr(&arg_aggs));
            }
            return Ok(b.local_addr(result_slot));
        }
        let ret_temp = self.call_ret_temp(b, conv, ty);
        // C99 6.5.2.2p6, as on the direct path: a variadic
        // floating-point argument widens to `double` and stays
        // FP-classed. On x86_64 the emit sets `al` to the XMM-argument
        // count at the call site.
        if callee_variadic
            && (abi.variadic_on_stack || abi.sysv_host_variadic() || abi.aarch64_host_variadic())
        {
            self.widen_variadic_fp(b, &mut args, callee_fixed);
            let call = b.call_indirect(
                target,
                args.vals,
                true,
                callee_fixed,
                fp_return,
                fp_mask,
                conv,
            );
            self.set_arg_widths(b, call, params, callee_fixed, args.exprs, 0);
            if !arg_aggs.is_empty() {
                b.set_call_arg_aggs(call, arg_aggs);
            }
            return Ok(self.call_result(b, call, ret_temp, ty, true));
        }
        // A variadic callee on a `variadic_int_only` host: Microsoft x64
        // keeps a floating-point argument in its FP register and copies it
        // into the integer one at the call, Windows arm64 passes every
        // argument in the integer bank.
        if callee_variadic {
            self.widen_variadic_fp(b, &mut args, callee_fixed);
        }
        let call_fp_mask = call_fp_mask(abi, callee_variadic, fp_mask);
        // Non-macOS targets keep the c5 cdecl stack-push shape for the
        // indirect call regardless of `callee_variadic` (`fixed_args` is
        // unused there); the prototype is passed through so only the macOS
        // path consults it.
        let call = b.call_indirect(
            target,
            args.vals,
            callee_variadic,
            callee_fixed,
            fp_return,
            call_fp_mask,
            conv,
        );
        self.set_arg_widths(b, call, params, callee_fixed, args.exprs, 0);
        if !arg_aggs.is_empty() {
            b.set_call_arg_aggs(call, arg_aggs);
        }
        Ok(self.call_result(b, call, ret_temp, ty, true))
    }

    /// The parameter types of a pointer callee's function type, empty
    /// for one without a prototype, `None` where the callee's type
    /// carried no function type.
    fn indirect_callee_params(&self, callee: ExprId) -> Option<&'a [i64]> {
        self.ast
            .callee_types
            .get(&callee)
            .map(|f| f.params.types.as_slice())
    }

    /// Record `call`'s `low_word_args` and
    /// `arg_widths` ([`Inst::Call`](crate::c5::ir::Inst::Call)): `exprs` pass `named` of the parameters
    /// `params`, the rest promoted, `shift` positions up past a hidden
    /// leading argument. With the prototype unknown the parse converted
    /// no argument, so each keeps its own type and its whole register.
    fn set_arg_widths(
        &self,
        b: &mut SsaBuilder,
        call: ValueId,
        params: Option<&[i64]>,
        named: usize,
        exprs: &[ExprId],
        shift: usize,
    ) {
        let known = params.unwrap_or_default();
        let (mut low, mut widths) = (0u64, crate::c5::ir::ArgWidths::default());
        let mut extra_widths = alloc::vec::Vec::new();
        if shift == 1 {
            let pw = self.target.ptr_width_bytes() as u32;
            widths.set(0, pw);
            if pw == 4 {
                low |= 1;
            }
        }
        for (i, &e) in exprs.iter().enumerate() {
            let param = known.get(i).filter(|_| i < named).copied();
            let promoted = param.is_none() && params.is_some();
            let Some(ty) = param.or_else(|| arg_value_ty(self.ast.expr(e))) else {
                if i + shift >= 64 {
                    extra_widths.push(8);
                }
                continue;
            };
            let w = if is_struct_value_ty(ty) {
                if crate::c5::compiler::passes_by_reference(
                    self.structs,
                    self.target,
                    crate::c5::codegen::CallConv::Target,
                    ty,
                    i >= named,
                ) {
                    self.target.ptr_width_bytes() as u32
                } else if self.target.is_wasm() && self.struct_size(ty) <= 4 {
                    4
                } else {
                    arg_width(ty, self.target, promoted)
                }
            } else {
                arg_width(ty, self.target, promoted)
            };
            let pos = i + shift;
            if pos < 64 {
                widths.set(pos, w);
            } else {
                extra_widths.push(w as u8);
            }
            // `va_arg` of an `int` reads four bytes on every target, so a
            // promoted argument is read in the low word as a parameter is.
            if (param.is_some() || promoted) && pos < 64 && low_word_param(ty, self.target) {
                low |= 1 << pos;
            }
        }
        b.set_call_low_word_args(call, low);
        b.set_call_arg_widths(call, widths);
        b.set_call_extra_arg_widths(call, extra_widths);
    }

    /// Allocate the result object a c5 out-pointer return writes through,
    /// and route its address via an integer slot so the codegen passes it in
    /// a host integer argument register the way every other pointer argument
    /// goes. Returns the object's frame slot and the argument value.
    pub(super) fn out_ptr_arg(&mut self, b: &mut SsaBuilder, ty: i64) -> (i64, ValueId) {
        // The callee writes the whole aggregate (or wide `long double`) through
        // the pointer, so the object holds its full size and alignment.
        let (result_size, result_align) = self.value_size_align(ty);
        let result_slot = b.alloc_synthetic_struct(result_size as i64, result_align as i64);
        self.call_temps.push(result_slot);
        let addr = b.local_addr(result_slot);
        let temp = b.alloc_synthetic_local();
        let (store_kind, load_kind) = if self.target.ptr_width_bytes() == 4 {
            (StoreKind::I32, LoadKind::U32)
        } else {
            (StoreKind::I64, LoadKind::I64)
        };
        b.store_local(temp, addr, store_kind);
        (result_slot, b.load_local(temp, load_kind))
    }

    /// C99 6.5.2.3 member access.
    pub(super) fn walk_member(
        &mut self,
        b: &mut SsaBuilder,
        id: ExprId,
        m: MemberRef,
        bitfield: Option<BitfieldDesc>,
        array_size: i64,
    ) -> Result<ValueId, WalkError> {
        let MemberRef { obj, field_off, ty } = m;
        if let Some(bf) = bitfield {
            // C99 6.7.2.1: bitfield read. Address points at
            // the field's storage unit (parser already
            // included `field_off`).
            let vol = self.expr_is_volatile(id);
            let seg = self.bitfield_access_seg(id, ty, bf)?;
            let base = self.walk_expr_rvalue(b, obj)?;
            let addr = if field_off != 0 {
                b.binop_imm(BinOp::Add, base, field_off)
            } else {
                base
            };
            let align = self.member_align(obj, field_off, bf.unit_size as u32);
            return Ok(self.load_from_bitfield(b, addr, bf, seg, vol, align));
        }
        let base = self.walk_expr_rvalue(b, obj)?;
        let addr = if field_off != 0 {
            b.binop_imm(BinOp::Add, base, field_off)
        } else {
            base
        };
        self.check_access(b, id, addr);
        // C99 6.3.2.1p3: an array-typed field decays to a pointer to
        // its first element, so the field's address is the rvalue, as
        // it is for a struct-value field.
        if array_size != 0 || (is_struct_ty(ty) && struct_ptr_depth(ty) == 0) || self.wide_ld(ty) {
            return Ok(addr);
        }
        let kind = load_kind_for(ty, self.target);
        let vol = self.expr_is_volatile(id);
        let seg = self.access_seg(id, ty)?;
        let align = self.member_align(obj, field_off, u32::from(kind.bytes()));
        Ok(load_place(b, addr, kind, seg, vol, align))
    }

    /// C99 6.5.2.1 array subscript.
    pub(super) fn walk_index(
        &mut self,
        b: &mut SsaBuilder,
        id: ExprId,
        array: ExprId,
        idx: ExprId,
        ty: i64,
    ) -> Result<ValueId, WalkError> {
        let addr = self.index_address(b, id, array, idx)?;
        self.check_access(b, id, addr);
        // C99 6.5.2.1p2 with the address-as-value rule: for a
        // struct-value element `arr[i]` yields the element's address
        // and the enclosing site handles the bytes.
        if (is_struct_ty(ty) && struct_ptr_depth(ty) == 0) || self.wide_ld(ty) {
            return Ok(addr);
        }
        let kind = load_kind_for(ty, self.target);
        let seg = self.access_seg(id, ty)?;
        Ok(load_place(b, addr, kind, seg, self.expr_is_volatile(id), 0))
    }

    /// The address the subscript node `id` designates, `array` stepped by
    /// the scaled index `idx`, checked where `-fsanitize=pointer-overflow`
    /// checks the step.
    pub(super) fn index_address(
        &mut self,
        b: &mut SsaBuilder,
        id: ExprId,
        array: ExprId,
        idx: ExprId,
    ) -> Result<ValueId, WalkError> {
        let arr = self.walk_expr_rvalue(b, array)?;
        if let Some(&check) = self.ast.checks.get(&id) {
            let offset = self.pointer_offset(b, idx)?;
            return Ok(self.checked_pointer_step(b, check, arr, offset, false));
        }
        // The parser already scaled `idx` by the element size, and for a
        // literal index that walk folds to a single `Imm`, so the address
        // is `arr + Imm` and takes the immediate form.
        let i = self.walk_expr_rvalue(b, idx)?;
        Ok(match b.peek_imm(i) {
            Some(k) => b.binop_imm(BinOp::Add, arr, k),
            None => b.binop(BinOp::Add, arr, i),
        })
    }

    /// C99 6.5.2.4 / 6.5.3.1: step an lvalue by `by`. The expression's
    /// value is the pre-update value for the postfix form and the
    /// post-update value, in the lvalue's own type, for the prefix form.
    /// `nsw`: the step's overflow is undefined (C99 6.5p5).
    pub(super) fn walk_inc(
        &mut self,
        b: &mut SsaBuilder,
        lvalue: ExprId,
        by: i64,
        ty: i64,
        (yields, nsw): (crate::c5::irgen::Yields, bool),
        (check, stored): (
            Option<crate::c5::ast::SanitizeCheck>,
            Option<crate::c5::ast::ValueCheck>,
        ),
    ) -> Result<ValueId, WalkError> {
        let lvalue_ty = crate::c5::ast::expr_ty(self.ast.expr(lvalue)).unwrap_or(ty);
        if is_atomic_object_ty(lvalue_ty) {
            return self.walk_atomic_inc(b, lvalue, by, lvalue_ty, yields);
        }
        if self.is_int128_value_ty(ty) {
            return self.walk_int128_inc(b, lvalue, by, yields);
        }
        if self.wide_ld(ty) {
            let dst = self.walk_expr_lvalue(b, lvalue)?;
            let old = self.ld_snapshot(b, dst);
            let new = self.ld_step(b, old, by);
            self.ld_copy(b, dst, new);
            return Ok(match yields {
                crate::c5::irgen::Yields::Old => old,
                crate::c5::irgen::Yields::New => dst,
            });
        }
        let RmwOpen {
            place,
            load_kind: kind,
            store_kind,
            vol,
            old,
        } = self.rmw_open(b, lvalue, ty)?;
        // A pointer's step is checked as `p + by`.
        if let Some(check) = check.filter(|&c| Self::is_pointer_step(c)) {
            let offset = crate::c5::irgen::builtin::PointerOffset {
                value: b.imm(by),
                signed: true,
                overflow: None,
            };
            let stepped = self.checked_pointer_step(b, check, old, offset, false);
            place.store_marked(b, stepped, store_kind, vol, nsw);
            return Ok(match yields {
                crate::c5::irgen::Yields::Old => old,
                crate::c5::irgen::Yields::New => stepped,
            });
        }
        // A decrement reports `x - 1`, which its handler words.
        if let Some(check) = check {
            let step = b.imm(by);
            let raw = b.binop(BinOp::Add, old, step);
            let flag = self.overflow_flag(b, BinOp::Add, (old, step), raw, ty);
            let shown = b.imm(by.abs());
            self.report_failed_check(b, check, flag, &[old, shown]);
        }
        let stepped = self.increment_value(b, old, by, ty);
        // The step taken in the promoted type, before the store narrows it.
        if let Some(stored) = stored {
            self.check_value(b, stored, stepped);
        }
        // C99 6.5.3.1p2: a bit-field's new value is the one it now holds.
        if let RmwPlace::Bitfield {
            addr,
            bf,
            seg,
            align,
        } = place
        {
            let stored = self.store_into_bitfield(b, addr, bf, stepped, seg, vol, align);
            return Ok(match yields {
                crate::c5::irgen::Yields::Old => old,
                crate::c5::irgen::Yields::New => stored,
            });
        }
        place.store_marked(b, stepped, store_kind, vol, nsw);
        if yields == crate::c5::irgen::Yields::Old {
            return Ok(old);
        }
        // A sub-64-bit lvalue reloads through `kind`, so a surrounding
        // `(++p) == 0` sees the wrapped value and not the wider Add
        // result. A volatile lvalue is not re-read (C99 6.7.3p6) and
        // narrows in a register instead.
        Ok(if matches!(kind, LoadKind::I64) || is_floating_scalar(ty) {
            stepped
        } else if vol {
            self.narrow_int_to_ty(b, stepped, Ty::LongLong as i64, ty)
        } else {
            place.load(b, kind, false)
        })
    }

    /// C99 6.5.2.5 compound literal.
    pub(super) fn walk_compound_literal(
        &mut self,
        b: &mut SsaBuilder,
        slot_off: i64,
        ty: i64,
        array_size: i64,
        init: &'a LocalInit,
    ) -> Result<ValueId, WalkError> {
        self.emit_local_init(b, slot_off, ty, init)?;
        // C99 6.5.2.5p4: a compound literal is an lvalue, so an array
        // decays to (and a struct is passed by) the object's address; a
        // scalar literal yields the loaded value.
        if array_size != 0 || is_struct_value_ty(ty) || self.wide_ld(ty) {
            Ok(b.local_addr(slot_off))
        } else {
            let kind = load_kind_for(ty, self.target);
            Ok(b.load_local_vol(slot_off, kind, is_volatile_object_ty(ty)))
        }
    }
}

/// Emit a direct call: an entry point in this unit goes through `b.call`
/// on its `ent_pc`; one the linker resolves goes through `b.call_extern`
/// on its symbol.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_direct_call(
    b: &mut SsaBuilder,
    target_pc: i64,
    sym: u32,
    vals: alloc::vec::Vec<ValueId>,
    fixed_args: usize,
    fp_return: bool,
    fp_mask: crate::c5::ir::FpMask,
    conv: crate::c5::codegen::CallConv,
) -> ValueId {
    if target_pc == 0 {
        b.call_extern(sym, vals, fixed_args, fp_return, fp_mask, conv)
    } else {
        b.call(
            target_pc as usize,
            vals,
            fixed_args,
            fp_return,
            fp_mask,
            conv,
        )
    }
}
