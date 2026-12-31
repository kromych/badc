//! WebAssembly Tool Conventions Basic C ABI signature lowering.
//!
//! Maps `FunctionSsa` and `CallOperands` onto concrete Wasm function types
//! (`WasmFuncType`), per-parameter passing recipes, return lowering recipes,
//! and Clang-compatible `wasm32` variadic argument buffer layouts.

use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use super::encode::ValType;
use crate::badc_codegen::abi_classify::ScalarKind;
use crate::badc_codegen::ir::{AggDesc, CallOperands, FunctionSsa};
use crate::badc_codegen::op::VaArgDesc;
use crate::badc_codegen::target::Target;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{
    is_long_double_scalar, is_pointer_ty, is_struct_value_ty, is_void_ty, strip_unsigned,
};

/// A concrete WebAssembly function signature (`params -> results`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WasmFuncType {
    pub params: Vec<ValType>,
    pub results: Vec<ValType>,
}

impl WasmFuncType {
    /// No parameters and no results.
    pub const VOID: Self = Self {
        params: Vec::new(),
        results: Vec::new(),
    };
}

impl fmt::Display for WasmFuncType {
    /// As lld writes one: `(i32, f64) -> v128`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let list = |f: &mut fmt::Formatter<'_>, types: &[ValType]| {
            (types.iter().enumerate()).try_for_each(|(i, ty)| {
                write!(f, "{}{}", if i == 0 { "" } else { ", " }, ty.wat_name())
            })
        };
        f.write_str("(")?;
        list(f, &self.params)?;
        f.write_str(") -> ")?;
        match self.results.as_slice() {
            [] => f.write_str("void"),
            results => list(f, results),
        }
    }
}

/// How one SSA parameter index (`0..n_params`) maps to Wasm parameter index(es).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParamLowering {
    /// Empty aggregate: 0 Wasm parameters.
    Empty,
    /// Single scalar, pointer, hidden `sret` pointer, or `ByRef` struct pointer.
    Scalar { wasm_idx: u32, ty: ValType },
    /// Recursively single-leaf scalar aggregate unboxed to one Wasm parameter.
    UnboxedAgg {
        wasm_idx: u32,
        ty: ValType,
        size: u8,
    },
    /// 16-byte `__int128` or `long double` passed as `(i64, i64)`.
    PairI64 { wasm_lo: u32, wasm_hi: u32 },
}

/// How a function's return value maps to Wasm result type(s).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReturnLowering {
    /// `void`, `OutPtr` (`sret`), or empty aggregate: 0 Wasm results.
    Void,
    /// Ordinary scalar or pointer: 1 Wasm result.
    Scalar(ValType),
    /// Single-leaf scalar aggregate returned unboxed in 1 Wasm result.
    UnboxedAgg { ty: ValType, size: u8 },
}

/// Complete WebAssembly ABI description for one defined function.
#[derive(Debug, Clone)]
pub(crate) struct FuncAbi {
    pub sig: WasmFuncType,
    pub params: Vec<ParamLowering>,
    pub varargs_wasm_param: Option<u32>,
    pub ret: ReturnLowering,
}

/// Complete WebAssembly ABI description for one call site.
#[derive(Debug, Clone)]
pub(crate) struct CallAbi {
    pub sig: WasmFuncType,
    pub fixed_params: Vec<ParamLowering>,
    pub ret: ReturnLowering,
}

/// Clang-compatible `wasm32` variadic argument slot layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct VaArgLayout {
    pub align: u32,
    pub stride: u32,
    pub by_ref: bool,
    pub is_empty: bool,
}

/// Map a C scalar `type_tag` to its Wasm ABI value type (`None` for `void`,
/// `OutPtr` structs, or `OutPtr` binary128 `long double`).
pub(crate) fn scalar_tag_valtype(tag: i64, target: Target) -> Option<ValType> {
    if is_void_ty(tag) || is_struct_value_ty(tag) || is_long_double_scalar(tag) {
        return None;
    }
    if is_pointer_ty(tag) {
        return Some(if target.ptr_width_bytes() == 4 {
            ValType::I32
        } else {
            ValType::I64
        });
    }
    match strip_unsigned(tag) {
        t if t == Ty::Float as i64 => Some(ValType::F32),
        t if t == Ty::Double as i64 => Some(ValType::F64),
        t if t == Ty::LongLong as i64 => Some(ValType::I64),
        t if t == Ty::Long as i64 => Some(if target.long_width_bytes() == 4 {
            ValType::I32
        } else {
            ValType::I64
        }),
        _ => Some(ValType::I32),
    }
}

/// Classify a host-ABI `AggDesc` (from `param_aggs` / `arg_aggs` / `ret_agg`)
/// under the WebAssembly Basic C ABI.
fn agg_val_lowering(desc: &AggDesc, is_param: bool) -> (Option<ValType>, Option<u8>, bool) {
    if desc.size == 0 {
        return (None, None, false);
    }
    if desc.is_vector() && desc.size == 16 {
        return (Some(ValType::V128), Some(16), false);
    }
    if desc.size == 16
        && is_param
        && ((desc.fields.len() == 1
            && matches!(desc.fields[0].kind, ScalarKind::F128 | ScalarKind::Int))
            || (desc.fields.len() == 2 && desc.fields.iter().all(|f| f.kind == ScalarKind::Int)))
    {
        return (None, None, true);
    }
    if desc.fields.len() == 1 {
        let f = &desc.fields[0];
        let ty = match f.kind {
            ScalarKind::F32 => ValType::F32,
            ScalarKind::F64 => ValType::F64,
            ScalarKind::Vector if f.size == 16 => ValType::V128,
            _ if f.size <= 4 => ValType::I32,
            _ => ValType::I64,
        };
        return (Some(ty), Some(f.size as u8), false);
    }
    let ty = if desc.size <= 4 {
        ValType::I32
    } else {
        ValType::I64
    };
    (Some(ty), Some(desc.size as u8), false)
}

/// Scalar Wasm value type for one parameter/argument given its `fp` flag and
/// byte width (from `param_width_bytes` / `arg_width_bytes`).
fn scalar_arg_valtype(is_fp: bool, width_bytes: u32) -> ValType {
    if is_fp {
        if width_bytes <= 4 {
            ValType::F32
        } else {
            ValType::F64
        }
    } else if width_bytes <= 4 {
        ValType::I32
    } else {
        ValType::I64
    }
}

/// Compute the Wasm ABI lowering of a defined `FunctionSsa`.
pub(crate) fn func_abi(func: &FunctionSsa, target: Target) -> FuncAbi {
    let mut wasm_params = Vec::new();
    let mut params = Vec::with_capacity(func.n_params);

    for pos in 0..func.n_params {
        if let Some(ai) = func.param_aggs.get(pos).copied().flatten() {
            let desc = &func.agg_descs[ai as usize];
            let (single_ty, size, is_pair) = agg_val_lowering(desc, true);
            if is_pair {
                let lo = wasm_params.len() as u32;
                wasm_params.push(ValType::I64);
                let hi = wasm_params.len() as u32;
                wasm_params.push(ValType::I64);
                params.push(ParamLowering::PairI64 {
                    wasm_lo: lo,
                    wasm_hi: hi,
                });
            } else if let (Some(ty), Some(sz)) = (single_ty, size) {
                let idx = wasm_params.len() as u32;
                wasm_params.push(ty);
                params.push(ParamLowering::UnboxedAgg {
                    wasm_idx: idx,
                    ty,
                    size: sz,
                });
            } else {
                params.push(ParamLowering::Empty);
            }
            continue;
        }
        let is_fp = func.param_fp_mask.has(pos);
        let width = func.param_width_bytes(pos);
        let ty = scalar_arg_valtype(is_fp, width);
        let idx = wasm_params.len() as u32;
        wasm_params.push(ty);
        params.push(ParamLowering::Scalar { wasm_idx: idx, ty });
    }

    let varargs_wasm_param = if func.is_variadic {
        let idx = wasm_params.len() as u32;
        wasm_params.push(if target.ptr_width_bytes() == 4 {
            ValType::I32
        } else {
            ValType::I64
        });
        Some(idx)
    } else {
        None
    };

    let ret = classify_return(
        func.ret_agg,
        &func.agg_descs,
        func.ret_type_tag,
        func.ret_is_fp,
        target,
    );
    let results = return_results(ret);

    FuncAbi {
        sig: WasmFuncType {
            params: wasm_params,
            results,
        },
        params,
        varargs_wasm_param,
        ret,
    }
}

/// Compute the Wasm ABI lowering of a call site (`Call` / `CallIndirect` / `CallExt`).
pub(crate) fn call_abi(call: &CallOperands, agg_descs: &[AggDesc], target: Target) -> CallAbi {
    let fixed_count = if call.callee_variadic {
        call.fixed_args.min(call.args.len())
    } else {
        call.args.len()
    };

    let mut wasm_params = Vec::new();
    let mut fixed_params = Vec::with_capacity(fixed_count);

    for pos in 0..fixed_count {
        if let Some(ai) = call.arg_aggs.get(pos).copied().flatten() {
            let desc = &agg_descs[ai as usize];
            let (single_ty, size, is_pair) = agg_val_lowering(desc, true);
            if is_pair {
                let lo = wasm_params.len() as u32;
                wasm_params.push(ValType::I64);
                let hi = wasm_params.len() as u32;
                wasm_params.push(ValType::I64);
                fixed_params.push(ParamLowering::PairI64 {
                    wasm_lo: lo,
                    wasm_hi: hi,
                });
            } else if let (Some(ty), Some(sz)) = (single_ty, size) {
                let idx = wasm_params.len() as u32;
                wasm_params.push(ty);
                fixed_params.push(ParamLowering::UnboxedAgg {
                    wasm_idx: idx,
                    ty,
                    size: sz,
                });
            } else {
                fixed_params.push(ParamLowering::Empty);
            }
            continue;
        }
        let is_fp = call.fp_arg_mask.has(pos);
        let width = call.arg_width_bytes(pos);
        let ty = scalar_arg_valtype(is_fp, width);
        let idx = wasm_params.len() as u32;
        wasm_params.push(ty);
        fixed_params.push(ParamLowering::Scalar { wasm_idx: idx, ty });
    }

    if call.callee_variadic {
        wasm_params.push(if target.ptr_width_bytes() == 4 {
            ValType::I32
        } else {
            ValType::I64
        });
    }

    let ret = classify_return(
        call.ret_agg,
        agg_descs,
        call.ret_type_tag,
        call.fp_return,
        target,
    );
    let results = return_results(ret);

    CallAbi {
        sig: WasmFuncType {
            params: wasm_params,
            results,
        },
        fixed_params,
        ret,
    }
}

fn classify_return(
    ret_agg: Option<u32>,
    agg_descs: &[AggDesc],
    ret_type_tag: Option<i64>,
    ret_is_fp: bool,
    target: Target,
) -> ReturnLowering {
    if let Some(ai) = ret_agg {
        let desc = &agg_descs[ai as usize];
        let (single_ty, size, _) = agg_val_lowering(desc, false);
        return match (single_ty, size) {
            (Some(ty), Some(sz)) => ReturnLowering::UnboxedAgg { ty, size: sz },
            _ => ReturnLowering::Void,
        };
    }
    if let Some(tag) = ret_type_tag {
        return match scalar_tag_valtype(tag, target) {
            Some(ty) => ReturnLowering::Scalar(ty),
            None => ReturnLowering::Void,
        };
    }
    if ret_is_fp {
        ReturnLowering::Scalar(ValType::F64)
    } else {
        ReturnLowering::Scalar(if target.ptr_width_bytes() == 4 {
            ValType::I32
        } else {
            ValType::I64
        })
    }
}

fn return_results(ret: ReturnLowering) -> Vec<ValType> {
    match ret {
        ReturnLowering::Void => Vec::new(),
        ReturnLowering::Scalar(ty) | ReturnLowering::UnboxedAgg { ty, .. } => vec![ty],
    }
}

/// Variadic argument buffer alignment and stride matching `clang --target=wasm32`/`wasm64`.
pub(crate) fn va_arg_wasm_layout(desc: VaArgDesc, target: Target) -> VaArgLayout {
    if desc.kind == VaArgDesc::NONE {
        return VaArgLayout {
            align: 1,
            stride: 0,
            by_ref: false,
            is_empty: true,
        };
    }
    if desc.by_ref {
        let ptr = target.ptr_width_bytes() as u32;
        return VaArgLayout {
            align: ptr,
            stride: ptr,
            by_ref: true,
            is_empty: false,
        };
    }
    if desc.align >= 16 {
        return VaArgLayout {
            align: 16,
            stride: desc.size.next_multiple_of(4),
            by_ref: false,
            is_empty: false,
        };
    }
    if desc.size >= 8 {
        return VaArgLayout {
            align: 8,
            stride: desc.size.next_multiple_of(8),
            by_ref: false,
            is_empty: false,
        };
    }
    VaArgLayout {
        align: 4,
        stride: 4,
        by_ref: false,
        is_empty: false,
    }
}

/// Layout of a single variadic argument when marshaled by the caller into the
/// shadow-stack varargs buffer (matches [`va_arg_wasm_layout`]).
pub(crate) fn caller_va_slot_layout(
    call: &CallOperands,
    pos: usize,
    agg_descs: &[AggDesc],
) -> (u32, u32) {
    if let Some(ai) = call.arg_aggs.get(pos).copied().flatten() {
        let desc = &agg_descs[ai as usize];
        if desc.size == 0 {
            return (1, 0);
        }
        let align = desc.align.clamp(4, 16);
        let size = desc.size.next_multiple_of(4);
        return (align, size);
    }
    let is_fp = call.fp_arg_mask.has(pos);
    let width = call.arg_width_bytes(pos);
    if is_fp || width >= 8 { (8, 8) } else { (4, 4) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn va_arg_layout_matches_clang_wasm32() {
        let int_d = VaArgDesc::new(4, VaArgDesc::INT, 8);
        assert_eq!(
            va_arg_wasm_layout(int_d, Target::Wasm32),
            VaArgLayout {
                align: 4,
                stride: 4,
                by_ref: false,
                is_empty: false,
            }
        );

        let ll_d = VaArgDesc { size: 8, ..int_d };
        assert_eq!(
            va_arg_wasm_layout(ll_d, Target::Wasm32),
            VaArgLayout {
                align: 8,
                stride: 8,
                by_ref: false,
                is_empty: false,
            }
        );

        let byref_d = VaArgDesc {
            size: 12,
            by_ref: true,
            ..int_d
        };
        assert_eq!(
            va_arg_wasm_layout(byref_d, Target::Wasm32),
            VaArgLayout {
                align: 4,
                stride: 4,
                by_ref: true,
                is_empty: false,
            }
        );
        assert_eq!(
            va_arg_wasm_layout(byref_d, Target::Wasm64),
            VaArgLayout {
                align: 8,
                stride: 8,
                by_ref: true,
                is_empty: false,
            }
        );

        let ld_d = VaArgDesc {
            size: 16,
            align: 16,
            ..int_d
        };
        assert_eq!(
            va_arg_wasm_layout(ld_d, Target::Wasm32),
            VaArgLayout {
                align: 16,
                stride: 16,
                by_ref: false,
                is_empty: false,
            }
        );
    }
}
