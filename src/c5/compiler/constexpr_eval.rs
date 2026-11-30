//! C23 `constexpr` object validation and deterministic CTFE evaluation.
//!
//! C23 6.7.1 defines `constexpr` as a storage-class specifier for objects
//! whose values are known at compile time and representable in the target
//! type (6.7.10). As a language extension, `constexpr` on a function
//! definition enables deterministic compile-time function execution (CTFE)
//! through the SSA interpreter (`crate::c5::vm::ssa`).

use alloc::format;
use alloc::vec::Vec;

use super::super::diag::Code;
use super::super::error::C5Error;
use super::super::token::{Token, Ty};
use super::Compiler;
use super::const_expr::{ConstAddr, ConstRoot, ConstVal};
use super::types::{
    is_atomic_object_ty, is_floating_scalar, is_pointer_ty, is_struct_value_ty, is_unsigned_ty,
    is_void_ty, is_volatile_ty, narrow_const_int, strip_unsigned, struct_id_of,
};

impl Compiler {
    /// C23 6.7.1p2: `constexpr` may combine only with `static`, `auto`, or
    /// `register` -- never with `extern`, `_Thread_local`, or `typedef`.
    pub(super) fn validate_constexpr_storage_classes(
        &self,
        is_extern: bool,
        is_thread_local: bool,
        is_typedef: bool,
    ) -> Result<(), C5Error> {
        if is_extern {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "`constexpr` cannot be combined with `extern`",
            ));
        }
        if is_thread_local {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "`constexpr` cannot be combined with `_Thread_local`",
            ));
        }
        if is_typedef {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "`constexpr` cannot be combined with `typedef`",
            ));
        }
        Ok(())
    }

    /// C23 6.7.1p5: a `constexpr` object shall not have an atomic type, a
    /// variably modified type, or a `volatile` / `restrict` qualified type
    /// (including any member of an aggregate type).
    pub(super) fn validate_constexpr_object_type(
        &self,
        ty: i64,
        array_size: i64,
        restrict_qual: bool,
    ) -> Result<(), C5Error> {
        if array_size == super::VLA_ARRAY_SIZE {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "`constexpr` object cannot have variably modified type",
            ));
        }
        if restrict_qual {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "`constexpr` object cannot be `restrict`-qualified",
            ));
        }
        self.check_constexpr_type_recursive(ty, 0)
    }

    fn check_constexpr_type_recursive(&self, ty: i64, depth: usize) -> Result<(), C5Error> {
        if is_volatile_ty(ty) {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "`constexpr` object cannot have `volatile`-qualified type",
            ));
        }
        if is_atomic_object_ty(ty) {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "`constexpr` object cannot have `_Atomic` type",
            ));
        }
        if depth < 32 && is_struct_value_ty(ty) {
            let sid = struct_id_of(ty);
            if let Some(sd) = self.structs.get(sid) {
                for f in &sd.fields {
                    self.check_constexpr_type_recursive(f.ty, depth + 1)?;
                }
            }
        }
        Ok(())
    }

    /// C23 6.7.10p4-p7: verify that `val` is representable in `target_ty`
    /// without loss of value or sign/range overflow.
    pub(super) fn check_constexpr_representable(
        &self,
        val: &ConstVal,
        target_ty: i64,
    ) -> Result<(), C5Error> {
        if is_pointer_ty(target_ty) {
            return match val {
                ConstVal::Int { val: 0, .. } => Ok(()),
                _ => Err(self.compile_err(
                    Code::CONSTANT_EXPRESSION,
                    "`constexpr` pointer initializer must be a null pointer constant",
                )),
            };
        }
        if is_floating_scalar(target_ty) {
            let f = match val {
                ConstVal::Float { val, .. } => *val,
                ConstVal::Int { val, .. } => *val as f64,
                ConstVal::Addr(_) => {
                    return Err(self.compile_err(
                        Code::CONSTANT_EXPRESSION,
                        "`constexpr` floating initializer must be an arithmetic constant",
                    ));
                }
            };
            if self.size_of_type(target_ty) == 4 && f.is_finite() && (f as f32).is_infinite() {
                return Err(self.compile_err(
                    Code::CONSTANT_EXPRESSION,
                    "`constexpr` initializer value is not representable in `float`",
                ));
            }
            return Ok(());
        }
        // Integer scalar (including `_Bool` and enums).
        if strip_unsigned(target_ty) == Ty::Bool as i64 {
            return match val {
                ConstVal::Int { .. } | ConstVal::Float { .. } => Ok(()),
                ConstVal::Addr(_) => Err(self.compile_err(
                    Code::CONSTANT_EXPRESSION,
                    "`constexpr` boolean initializer must be an arithmetic constant",
                )),
            };
        }
        let bytes = self.size_of_type(target_ty);
        if bytes == 0 || bytes > 8 {
            return Ok(());
        }
        let unsigned = is_unsigned_ty(target_ty);
        let (min, max): (i128, i128) = if unsigned {
            let bits = (bytes * 8) as u32;
            (0, (1u128 << bits) as i128 - 1)
        } else {
            let bits = (bytes * 8) as u32;
            let bound = 1i128 << (bits - 1);
            (-bound, bound - 1)
        };
        match val {
            ConstVal::Int { val: v, .. } => {
                if *v < min || *v > max {
                    return Err(self.compile_err(
                        Code::CONSTANT_EXPRESSION,
                        format!(
                            "`constexpr` initializer value {v} is not representable in target type"
                        ),
                    ));
                }
                Ok(())
            }
            ConstVal::Float { val: f, .. } => {
                if !f.is_finite() || f.trunc() != *f {
                    return Err(self.compile_err(
                        Code::CONSTANT_EXPRESSION,
                        "`constexpr` floating-point value is not representable in integer type",
                    ));
                }
                // `i64::MAX as f64` rounds up to 2^63 and `u64::MAX as f64`
                // rounds up to 2^64, so 64-bit targets must use strict `<`.
                let out_of_range = if bytes == 8 {
                    if unsigned {
                        *f < 0.0 || *f >= 18446744073709551616.0
                    } else {
                        *f < -9223372036854775808.0 || *f >= 9223372036854775808.0
                    }
                } else {
                    *f < min as f64 || *f > max as f64
                };
                if out_of_range {
                    return Err(self.compile_err(
                        Code::CONSTANT_EXPRESSION,
                        "`constexpr` floating-point value is out of range for target integer type",
                    ));
                }
                Ok(())
            }
            ConstVal::Addr(_) => Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                "`constexpr` integer initializer cannot be an address constant",
            )),
        }
    }

    /// Evaluate a call to a `constexpr` function at compile time using the
    /// SSA interpreter in deterministic, side-effect-free CTFE mode.
    pub(super) fn eval_ctfe_call(
        &mut self,
        fn_idx: usize,
        args: &[ConstVal],
    ) -> Result<ConstVal, C5Error> {
        const CTFE_STEP_LIMIT: u64 = 1_000_000;
        const CTFE_DEPTH_LIMIT: usize = 64;

        let sym = &self.symbols[fn_idx];
        let fn_name = sym.name.clone();
        let ret_ty = sym.type_;
        let entry_pc = sym.val as usize;
        let variadic = sym.is_variadic();
        let prototyped = sym.prototyped();
        let param_types: Vec<i64> = sym.params().to_vec();

        if variadic {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                format!("CTFE: variadic `constexpr` function `{fn_name}` is not supported"),
            ));
        }
        if is_void_ty(ret_ty) {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                format!("CTFE: `void` function `{fn_name}` produces no value"),
            ));
        }
        if prototyped && args.len() != param_types.len() {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                format!(
                    "CTFE: `{fn_name}` expects {} argument(s), got {}",
                    param_types.len(),
                    args.len()
                ),
            ));
        }
        if !self.finished_functions.iter().any(|f| f.ent_pc == entry_pc) {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                format!("CTFE: `constexpr` function `{fn_name}` is not defined yet"),
            ));
        }

        // Marshal constant arguments to the SSA VM's i64 argument convention.
        let mut raw_args = Vec::with_capacity(args.len());
        for (i, arg) in args.iter().enumerate() {
            let pty = param_types.get(i).copied().unwrap_or(Ty::Int as i64);
            if is_struct_value_ty(pty) {
                return Err(self.compile_err(
                    Code::CONSTANT_EXPRESSION,
                    format!("CTFE: aggregate parameter {i} of `{fn_name}` is not supported"),
                ));
            }
            let encoded: i64 = if is_floating_scalar(pty) {
                let f = arg.as_float();
                if self.size_of_type(pty) == 4 {
                    (f as f32).to_bits() as u64 as i64
                } else {
                    f.to_bits() as i64
                }
            } else if is_pointer_ty(pty) {
                match arg {
                    ConstVal::Int { val: 0, .. } => 0,
                    ConstVal::Addr(a) => match a.root {
                        ConstRoot::Data(sym_idx) => {
                            let target_sym = &self.symbols[sym_idx];
                            if !target_sym.storage_is_const
                                && !target_sym.is_constexpr
                                && !target_sym.is_compound_literal
                            {
                                return Err(self.compile_err(
                                    Code::CONSTANT_EXPRESSION,
                                    "CTFE: pointer argument must refer to constant data or null",
                                ));
                            }
                            a.value
                        }
                        ConstRoot::None => a.value,
                        _ => {
                            return Err(self.compile_err(
                                Code::CONSTANT_EXPRESSION,
                                "CTFE: unsupported pointer argument",
                            ));
                        }
                    },
                    _ => {
                        return Err(self.compile_err(
                            Code::CONSTANT_EXPRESSION,
                            "CTFE: pointer argument must be null or constant data",
                        ));
                    }
                }
            } else {
                let bytes = self.size_of_type(pty);
                let is_bool = strip_unsigned(pty) == Ty::Bool as i64;
                narrow_const_int(bytes, is_unsigned_ty(pty), is_bool, arg.as_i128()) as i64
            };
            raw_args.push(encoded);
        }

        // Collect byte ranges of mutable globals/statics so CTFE cannot read them.
        let mut mutable_ranges: Vec<(usize, usize)> = Vec::new();
        for s in &self.symbols {
            if s.class == Token::Glo as i64
                && s.defined_here
                && !s.storage_is_const
                && !s.is_constexpr
                && !s.is_compound_literal
                && !s.is_thread_local
                && !s.is_alias
            {
                let start = s.val.max(0) as usize;
                let size = if s.data_byte_size > 0 {
                    s.data_byte_size as usize
                } else {
                    self.object_storage_bytes(s.type_, s.array_size).max(0) as usize
                };
                if size > 0 && start + size <= self.data.len() {
                    mutable_ranges.push((start, start + size));
                }
            }
        }
        // Reject reads of unrelocated pointer slots in `self.data`.
        for r in &self.data_relocs {
            let off = r.data_offset as usize;
            mutable_ranges.push((off, off + 8));
        }
        for r in &self.extern_data_relocs {
            let off = r.data_offset as usize;
            mutable_ranges.push((off, off + 8));
        }
        for r in &self.code_relocs {
            let off = r.data_offset as usize;
            mutable_ranges.push((off, off + 8));
        }

        // Lower any newly finished functions into `ctfe_ssa_cache` so repeated
        // `constexpr` calls do not re-walk every function in the unit.
        let named = super::super::irgen::NamedRefs {
            weak: false,
            interposable: false,
            got_calls: false,
        };
        let mut callee_err: Option<C5Error> = None;
        for f in &self.finished_functions {
            if self.ctfe_ssa_cache.contains_key(&f.ent_pc) {
                continue;
            }
            match super::super::irgen::walk_function(
                f,
                &self.symbols,
                &self.structs,
                self.target,
                false,
                false,
                named,
                self.freestanding,
                (self.x86_features, self.no_fp_regs),
            ) {
                Ok((ssa, funclets)) => {
                    let mut group = Vec::with_capacity(1 + funclets.len());
                    group.push(ssa);
                    group.extend(funclets);
                    self.ctfe_ssa_cache.insert(f.ent_pc, group);
                }
                Err(e) if f.ent_pc == entry_pc => {
                    callee_err = Some(self.compile_err(
                        Code::CONSTANT_EXPRESSION,
                        format!("CTFE: cannot lower `{fn_name}`: {e}"),
                    ));
                }
                Err(_) => {}
            }
        }
        if let Some(e) = callee_err {
            return Err(e);
        }
        let ssa_funcs: Vec<super::super::ir::FunctionSsa> = self
            .ctfe_ssa_cache
            .values()
            .flat_map(|g| g.iter().cloned())
            .collect();

        let cfg = super::super::vm::CtfeConfig {
            step_limit: CTFE_STEP_LIMIT,
            call_depth_limit: CTFE_DEPTH_LIMIT,
            mutable_data_ranges: &mutable_ranges,
            arg_is_addr: &[],
        };
        if is_struct_value_ty(ret_ty) {
            let ret_size = self.size_of_type(ret_ty);
            let abi = super::struct_return_abi(&self.structs, self.target, ret_ty);
            let indirect = matches!(abi, super::StructReturnAbi::OutPtr);
            let bytes = super::super::vm::run_ctfe_agg_call(
                &ssa_funcs,
                &self.data,
                entry_pc,
                &raw_args,
                ret_size,
                indirect,
                self.target,
                &cfg,
            )
            .map_err(|e| self.compile_err(Code::CONSTANT_EXPRESSION, format!("{e}")))?;
            self.symbols[fn_idx].binding.was_referenced = true;
            let off = self.stage_template_bytes(ret_size);
            self.data[off..off + ret_size].copy_from_slice(&bytes);
            let sym = self.intern_compound_literal_symbol(off as i64, ret_ty, ret_size as i64);
            self.symbols[sym].storage_is_const = true;
            return Ok(ConstVal::Addr(ConstAddr {
                value: off as i64,
                root: ConstRoot::Data(sym),
                elem_size: (ret_size as i64).max(1),
                pointee: Some(ret_ty),
                ty: ret_ty,
                function: false,
            }));
        }
        let raw = super::super::vm::run_ctfe_call(
            &ssa_funcs,
            &self.data,
            entry_pc,
            &raw_args,
            self.target,
            &cfg,
        )
        .map_err(|e| self.compile_err(Code::CONSTANT_EXPRESSION, format!("{e}")))?;

        self.symbols[fn_idx].binding.was_referenced = true;
        if is_floating_scalar(ret_ty) {
            let f = f64::from_bits(raw as u64);
            let f = if self.size_of_type(ret_ty) == 4 {
                f as f32 as f64
            } else {
                f
            };
            Ok(ConstVal::float(f, ret_ty))
        } else if is_pointer_ty(ret_ty) {
            if raw == 0 {
                Ok(self.const_pointer_of(0, ret_ty, false))
            } else {
                Err(self.compile_err(
                    Code::CONSTANT_EXPRESSION,
                    "CTFE: non-null pointer cannot escape compile-time evaluation",
                ))
            }
        } else if is_unsigned_ty(ret_ty) && self.size_of_type(ret_ty) == 8 {
            Ok(self.const_int_of(raw as u64 as i128, ret_ty))
        } else {
            Ok(self.const_int_of(raw as i128, ret_ty))
        }
    }
}
