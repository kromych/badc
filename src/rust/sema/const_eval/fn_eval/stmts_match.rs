//! Const statement expressions, generic const fn calls, int methods, and const matching.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::super::{
    ConstControl, ConstVal, MAX_CONST_STEPS, const_vals_equal, decode_const_val, eval_int_binop,
    mask_int, read_const_enum_disc,
};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::HirReloc;
use crate::rust::sema::Sema;
use crate::rust::span::Span;
use crate::rust::types::*;

impl Sema {
    pub(in super::super) fn eval_const_stmt_expr(
        &mut self,
        expr: &Expr,
        expected_ty: Option<TypeId>,
        mod_id: usize,
        self_ty: Option<TypeId>,
        steps: &mut usize,
    ) -> Result<ConstControl, RustError> {
        *steps += 1;
        if *steps > MAX_CONST_STEPS {
            return Err(RustError::new(
                Phase::Sema,
                expr.span,
                "constant evaluation step limit exceeded",
            ));
        }
        match &expr.kind {
            ExprKind::Return { value } => {
                let ret_exp = self.const_fn_ret_ty.last().copied().or(expected_ty);
                let (v, t) = match value {
                    Some(e) => self.eval_const_expr(e, ret_exp, mod_id, self_ty)?,
                    None => (ConstVal::Unit, TY_UNIT),
                };
                Ok(ConstControl::Return(v, t))
            }
            ExprKind::Break { label, value } => {
                let (v, t) = match value {
                    Some(e) => self.eval_const_expr(e, expected_ty, mod_id, self_ty)?,
                    None => (ConstVal::Unit, TY_UNIT),
                };
                Ok(ConstControl::Break(label.clone(), v, t))
            }
            ExprKind::Continue { label } => Ok(ConstControl::Continue(label.clone())),
            ExprKind::Assign { lhs, rhs } => {
                let place_ty = self.const_place_ty(lhs);
                let (rv, rt) =
                    match self.eval_const_stmt_expr(rhs, place_ty, mod_id, self_ty, steps)? {
                        ConstControl::Value(v, t) => (v, t),
                        ctrl => return Ok(ctrl),
                    };
                self.write_const_place(lhs, rv, rt, mod_id, self_ty)?;
                Ok(ConstControl::Value(ConstVal::Unit, TY_UNIT))
            }
            ExprKind::CompoundAssign { op, lhs, rhs } => {
                let (lv, lty) = self.eval_const_expr(lhs, None, mod_id, self_ty)?;
                let (rv, _) =
                    match self.eval_const_stmt_expr(rhs, Some(lty), mod_id, self_ty, steps)? {
                        ConstControl::Value(v, t) => (v, t),
                        ctrl => return Ok(ctrl),
                    };
                if let (ConstVal::Int(a), ConstVal::Int(b)) = (lv, rv) {
                    let signed = self.types.is_signed_int(lty);
                    let (nv, nty) = eval_int_binop(*op, a, b, signed, &self.types, lty, expr.span)?;
                    self.write_const_place(lhs, nv, nty, mod_id, self_ty)?;
                }
                Ok(ConstControl::Value(ConstVal::Unit, TY_UNIT))
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let (cv, _) = self.eval_const_expr(cond, Some(TY_BOOL), mod_id, self_ty)?;
                if matches!(cv, ConstVal::Bool(true)) {
                    self.eval_const_block(then_blk, expected_ty, mod_id, self_ty, steps)
                } else if let Some(ee) = else_expr {
                    self.eval_const_stmt_expr(ee, expected_ty, mod_id, self_ty, steps)
                } else {
                    Ok(ConstControl::Value(ConstVal::Unit, TY_UNIT))
                }
            }
            ExprKind::While(__wh) => {
                let WhileExpr { label, cond, body } = __wh.as_ref();
                loop {
                    let (cv, _) = self.eval_const_expr(cond, Some(TY_BOOL), mod_id, self_ty)?;
                    if !matches!(cv, ConstVal::Bool(true)) {
                        break;
                    }
                    match self.eval_const_block(body, None, mod_id, self_ty, steps)? {
                        ConstControl::Value(_, _) => {}
                        ConstControl::Continue(lbl) => {
                            if lbl.is_some() && lbl != *label {
                                return Ok(ConstControl::Continue(lbl));
                            }
                        }
                        ConstControl::Break(lbl, v, t) => {
                            if lbl.is_none() || lbl == *label {
                                break;
                            }
                            return Ok(ConstControl::Break(lbl, v, t));
                        }
                        ret @ ConstControl::Return(_, _) => return Ok(ret),
                    }
                }
                Ok(ConstControl::Value(ConstVal::Unit, TY_UNIT))
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr {
                    label,
                    pat,
                    scrutinee,
                    body,
                } = __wl.as_ref();
                loop {
                    *steps += 1;
                    if *steps > MAX_CONST_STEPS {
                        return Err(RustError::new(
                            Phase::Sema,
                            expr.span,
                            "constant evaluation step limit exceeded",
                        ));
                    }
                    let (sv, sty) = self.eval_const_expr(scrutinee, None, mod_id, self_ty)?;
                    let mut bindings: Vec<(String, ConstVal, TypeId)> = Vec::new();
                    if !self.match_const_pat(pat, &sv, sty, mod_id, self_ty, &mut bindings)? {
                        break;
                    }
                    let saved: Vec<(String, Option<(ConstVal, TypeId)>)> = bindings
                        .iter()
                        .map(|(n, v, t)| {
                            let prev = self
                                .const_env
                                .last_mut()
                                .and_then(|f| f.insert(n.clone(), (v.clone(), *t)));
                            (n.clone(), prev)
                        })
                        .collect();
                    let res = self.eval_const_block(body, None, mod_id, self_ty, steps);
                    if let Some(frame) = self.const_env.last_mut() {
                        for (n, prev) in saved {
                            match prev {
                                Some(v) => {
                                    frame.insert(n, v);
                                }
                                None => {
                                    frame.remove(&n);
                                }
                            }
                        }
                    }
                    match res? {
                        ConstControl::Value(_, _) => {}
                        ConstControl::Continue(lbl) => {
                            if lbl.is_some() && lbl != *label {
                                return Ok(ConstControl::Continue(lbl));
                            }
                        }
                        ConstControl::Break(lbl, v, t) => {
                            if lbl.is_none() || lbl == *label {
                                break;
                            }
                            return Ok(ConstControl::Break(lbl, v, t));
                        }
                        ret @ ConstControl::Return(_, _) => return Ok(ret),
                    }
                }
                Ok(ConstControl::Value(ConstVal::Unit, TY_UNIT))
            }
            ExprKind::Loop { label, body } => loop {
                *steps += 1;
                if *steps > MAX_CONST_STEPS {
                    return Err(RustError::new(
                        Phase::Sema,
                        expr.span,
                        "const evaluation exceeded step limit",
                    ));
                }
                match self.eval_const_block(body, expected_ty, mod_id, self_ty, steps)? {
                    ConstControl::Value(_, _) => {}
                    ConstControl::Continue(lbl) => {
                        if lbl.is_some() && lbl != *label {
                            return Ok(ConstControl::Continue(lbl));
                        }
                    }
                    ConstControl::Break(lbl, v, t) => {
                        if lbl.is_none() || lbl == *label {
                            return Ok(ConstControl::Value(v, t));
                        }
                        return Ok(ConstControl::Break(lbl, v, t));
                    }
                    ret @ ConstControl::Return(_, _) => return Ok(ret),
                }
            },
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                } = __il.as_ref();
                let (sv, sty) = self.eval_const_expr(scrutinee, None, mod_id, self_ty)?;
                let mut bindings: Vec<(String, ConstVal, TypeId)> = Vec::new();
                if self.match_const_pat(pat, &sv, sty, mod_id, self_ty, &mut bindings)? {
                    let saved: Vec<(String, Option<(ConstVal, TypeId)>)> = bindings
                        .iter()
                        .map(|(n, v, t)| {
                            let prev = self
                                .const_env
                                .last_mut()
                                .and_then(|f| f.insert(n.clone(), (v.clone(), *t)));
                            (n.clone(), prev)
                        })
                        .collect();
                    let res = self.eval_const_block(then_blk, expected_ty, mod_id, self_ty, steps);
                    if let Some(frame) = self.const_env.last_mut() {
                        for (n, prev) in saved {
                            match prev {
                                Some(v) => {
                                    frame.insert(n, v);
                                }
                                None => {
                                    frame.remove(&n);
                                }
                            }
                        }
                    }
                    res
                } else if let Some(ee) = else_expr {
                    self.eval_const_stmt_expr(ee, expected_ty, mod_id, self_ty, steps)
                } else {
                    Ok(ConstControl::Value(ConstVal::Unit, TY_UNIT))
                }
            }
            ExprKind::Block { label, block, .. } => {
                match self.eval_const_block(block, expected_ty, mod_id, self_ty, steps)? {
                    ConstControl::Break(lbl, v, t) if label.is_some() && lbl == *label => {
                        Ok(ConstControl::Value(v, t))
                    }
                    other => Ok(other),
                }
            }
            ExprKind::ConstBlock(block) => {
                self.eval_const_block(block, expected_ty, mod_id, self_ty, steps)
            }
            ExprKind::Match { scrutinee, arms } => self.eval_const_match(
                scrutinee,
                arms,
                expected_ty,
                mod_id,
                self_ty,
                expr.span,
                steps,
            ),
            _ => {
                let (v, t) = self.eval_const_expr(expr, expected_ty, mod_id, self_ty)?;
                Ok(ConstControl::Value(v, t))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn eval_generic_const_fn_call(
        &mut self,
        fn_mod: usize,
        decl: &FnDecl,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected_ty: Option<TypeId>,
        caller_mod: usize,
        caller_self: Option<TypeId>,
        span: Span,
    ) -> Result<(ConstVal, TypeId), RustError> {
        let exp_target = expected_ty
            .zip(decl.ret.as_ref())
            .map(|(exp, ret_te)| (ret_te, exp, false));
        let (subst, arg_vals) = self.bind_const_call_generics_and_args(
            &[],
            crate::rust::sema::generics::SubstEnv::default(),
            fn_mod,
            None,
            decl,
            ty_args,
            args,
            exp_target,
            caller_mod,
            caller_self,
            span,
        )?;
        self.eval_const_fn_decl_with_vals(fn_mod, None, decl, Some(subst), None, arg_vals, span)
    }

    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn eval_const_int_method(
        &mut self,
        iv: i128,
        rty: TypeId,
        method: &str,
        args: &[Expr],
        mod_id: usize,
        self_ty: Option<TypeId>,
        span: Span,
    ) -> Result<Option<(ConstVal, TypeId)>, RustError> {
        let Some(ik) = self.types.int_kind(rty) else {
            return Ok(None);
        };
        let signed = self.types.is_signed_int(rty);
        let bits = (self.types.size_of(rty) * 8) as u32;
        let bit_mask: u128 = if bits >= 128 {
            u128::MAX
        } else {
            (1u128 << bits) - 1
        };
        let uv = (iv as u128) & bit_mask;
        let eval_arg = |this: &mut Self, idx: usize, exp: TypeId| -> Result<i128, RustError> {
            let (av, _) = this.eval_const_expr(&args[idx], Some(exp), mod_id, self_ty)?;
            av.as_i128().ok_or_else(|| {
                RustError::new(
                    Phase::Sema,
                    span,
                    "expected integer argument in const method",
                )
            })
        };
        match (method, args.len()) {
            ("clamp", 2) => {
                let lo = eval_arg(self, 0, rty)?;
                let hi = eval_arg(self, 1, rty)?;
                let out = if !signed && bits == 128 {
                    uv.clamp(lo as u128, hi as u128) as i128
                } else {
                    iv.clamp(lo, hi)
                };
                Ok(Some((ConstVal::Int(mask_int(&self.types, rty, out)), rty)))
            }
            ("wrapping_add", 1) => {
                let b = eval_arg(self, 0, rty)?;
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, iv.wrapping_add(b))),
                    rty,
                )))
            }
            ("wrapping_sub", 1) => {
                let b = eval_arg(self, 0, rty)?;
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, iv.wrapping_sub(b))),
                    rty,
                )))
            }
            ("wrapping_mul", 1) => {
                let b = eval_arg(self, 0, rty)?;
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, iv.wrapping_mul(b))),
                    rty,
                )))
            }
            ("wrapping_neg", 0) => Ok(Some((
                ConstVal::Int(mask_int(&self.types, rty, iv.wrapping_neg())),
                rty,
            ))),
            ("wrapping_shl", 1) => {
                let s = (eval_arg(self, 0, TY_U32)? as u32) & (bits - 1);
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, iv.wrapping_shl(s))),
                    rty,
                )))
            }
            ("wrapping_shr", 1) => {
                let s = (eval_arg(self, 0, TY_U32)? as u32) & (bits - 1);
                let out = if signed {
                    iv.wrapping_shr(s)
                } else {
                    (uv >> s) as i128
                };
                Ok(Some((ConstVal::Int(mask_int(&self.types, rty, out)), rty)))
            }
            ("saturating_add", 1) | ("saturating_sub", 1) | ("saturating_mul", 1) => {
                let b = eval_arg(self, 0, rty)?;
                let (min_v, max_v) = if signed {
                    if bits == 128 {
                        (i128::MIN, i128::MAX)
                    } else {
                        (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
                    }
                } else {
                    (0i128, bit_mask as i128)
                };
                let res = if !signed && bits == 128 {
                    let bu = b as u128;
                    let r = match method {
                        "saturating_add" => uv.saturating_add(bu),
                        "saturating_sub" => uv.saturating_sub(bu),
                        _ => uv.saturating_mul(bu),
                    };
                    r as i128
                } else {
                    let r = match method {
                        "saturating_add" => iv.saturating_add(b),
                        "saturating_sub" => iv.saturating_sub(b),
                        _ => iv.saturating_mul(b),
                    };
                    r.clamp(min_v, max_v)
                };
                Ok(Some((ConstVal::Int(mask_int(&self.types, rty, res)), rty)))
            }
            ("saturating_add_unsigned", 1) | ("saturating_sub_unsigned", 1) if signed => {
                let uty = match ik {
                    IntKind::I8 => TY_U8,
                    IntKind::I16 => TY_U16,
                    IntKind::I32 => TY_U32,
                    IntKind::I64 => TY_U64,
                    IntKind::I128 => TY_U128,
                    IntKind::Isize => TY_USIZE,
                    _ => rty,
                };
                let b_raw = eval_arg(self, 0, uty)?;
                let ub = mask_int(&self.types, uty, b_raw) as u128;
                let (min_v, max_v) = if bits == 128 {
                    (i128::MIN, i128::MAX)
                } else {
                    (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
                };
                let res = if bits == 128 {
                    if method == "saturating_add_unsigned" {
                        iv.saturating_add_unsigned(ub)
                    } else {
                        iv.saturating_sub_unsigned(ub)
                    }
                } else if method == "saturating_add_unsigned" {
                    iv.saturating_add_unsigned(ub).clamp(min_v, max_v)
                } else {
                    iv.saturating_sub_unsigned(ub).clamp(min_v, max_v)
                };
                Ok(Some((ConstVal::Int(mask_int(&self.types, rty, res)), rty)))
            }
            ("saturating_add_signed", 1) if !signed => {
                let sty = match ik {
                    IntKind::U8 => TY_I8,
                    IntKind::U16 => TY_I16,
                    IntKind::U32 => TY_I32,
                    IntKind::U64 => TY_I64,
                    IntKind::U128 => TY_I128,
                    IntKind::Usize => TY_ISIZE,
                    _ => rty,
                };
                let sb = eval_arg(self, 0, sty)?;
                let res = uv.saturating_add_signed(sb).min(bit_mask);
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, res as i128)),
                    rty,
                )))
            }
            ("saturating_sub_signed" | "wrapping_sub_signed", 1) if !signed => {
                let sty = match ik {
                    IntKind::U8 => TY_I8,
                    IntKind::U16 => TY_I16,
                    IntKind::U32 => TY_I32,
                    IntKind::U64 => TY_I64,
                    IntKind::U128 => TY_I128,
                    IntKind::Usize => TY_ISIZE,
                    _ => rty,
                };
                let sb = eval_arg(self, 0, sty)?;
                let res = if method == "wrapping_sub_signed" {
                    uv.wrapping_sub(sb as u128) & bit_mask
                } else {
                    let smin = -(1i128 << (bits - 1));
                    let v = if sb == smin {
                        uv.saturating_add(1u128 << (bits - 1))
                    } else {
                        uv.saturating_add_signed(-sb)
                    };
                    v.min(bit_mask)
                };
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, res as i128)),
                    rty,
                )))
            }
            ("strict_add_signed" | "strict_sub_signed", 1) if !signed => {
                let sty = match ik {
                    IntKind::U8 => TY_I8,
                    IntKind::U16 => TY_I16,
                    IntKind::U32 => TY_I32,
                    IntKind::U64 => TY_I64,
                    IntKind::U128 => TY_I128,
                    IntKind::Usize => TY_ISIZE,
                    _ => rty,
                };
                let sb = eval_arg(self, 0, sty)?;
                let (res, ov) = if method == "strict_add_signed" {
                    let bu = (sb as u128) & bit_mask;
                    let sum = uv.wrapping_add(bu);
                    let carry = sum > bit_mask || sum < uv;
                    (sum & bit_mask, carry != (sb < 0))
                } else {
                    let bu = (sb as u128) & bit_mask;
                    let diff = uv.wrapping_sub(bu) & bit_mask;
                    let borrow = uv < bu;
                    (diff, borrow != (sb < 0))
                };
                if ov {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("overflow in constant `{method}`"),
                    ));
                }
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, res as i128)),
                    rty,
                )))
            }
            ("strict_add_unsigned" | "strict_sub_unsigned", 1) if signed => {
                let uty = match ik {
                    IntKind::I8 => TY_U8,
                    IntKind::I16 => TY_U16,
                    IntKind::I32 => TY_U32,
                    IntKind::I64 => TY_U64,
                    IntKind::I128 => TY_U128,
                    IntKind::Isize => TY_USIZE,
                    _ => rty,
                };
                let b_raw = eval_arg(self, 0, uty)?;
                let ub = mask_int(&self.types, uty, b_raw) as u128;
                let (min_v, max_v) = if bits == 128 {
                    (i128::MIN, i128::MAX)
                } else {
                    (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
                };
                let checked = if method == "strict_add_unsigned" {
                    iv.checked_add_unsigned(ub)
                        .filter(|&v| v >= min_v && v <= max_v)
                } else {
                    iv.checked_sub_unsigned(ub)
                        .filter(|&v| v >= min_v && v <= max_v)
                };
                let Some(v) = checked else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("overflow in constant `{method}`"),
                    ));
                };
                Ok(Some((ConstVal::Int(mask_int(&self.types, rty, v)), rty)))
            }
            (
                "strict_add" | "strict_sub" | "strict_mul" | "strict_div" | "strict_rem"
                | "strict_shl" | "strict_shr",
                1,
            ) => {
                let (min_v, max_v) = if signed {
                    if bits == 128 {
                        (i128::MIN, i128::MAX)
                    } else {
                        (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
                    }
                } else {
                    (0i128, bit_mask as i128)
                };
                let out_val: Option<i128> = match method {
                    "strict_shl" | "strict_shr" => {
                        let s = eval_arg(self, 0, TY_U32)? as u32;
                        if s >= bits {
                            None
                        } else if method == "strict_shl" {
                            Some(mask_int(&self.types, rty, iv.wrapping_shl(s)))
                        } else if signed {
                            Some(mask_int(&self.types, rty, iv.wrapping_shr(s)))
                        } else {
                            Some(mask_int(&self.types, rty, (uv >> s) as i128))
                        }
                    }
                    _ => {
                        let b = eval_arg(self, 0, rty)?;
                        if !signed {
                            let bu = mask_int(&self.types, rty, b) as u128;
                            let r = match method {
                                "strict_add" => uv.checked_add(bu).filter(|&v| v <= bit_mask),
                                "strict_sub" => uv.checked_sub(bu),
                                "strict_mul" => uv.checked_mul(bu).filter(|&v| v <= bit_mask),
                                "strict_div" => uv.checked_div(bu),
                                "strict_rem" => uv.checked_rem(bu),
                                _ => None,
                            };
                            r.map(|v| mask_int(&self.types, rty, v as i128))
                        } else {
                            let r = match method {
                                "strict_add" => {
                                    iv.checked_add(b).filter(|&v| v >= min_v && v <= max_v)
                                }
                                "strict_sub" => {
                                    iv.checked_sub(b).filter(|&v| v >= min_v && v <= max_v)
                                }
                                "strict_mul" => {
                                    iv.checked_mul(b).filter(|&v| v >= min_v && v <= max_v)
                                }
                                "strict_div" => {
                                    if b == 0 || (iv == min_v && b == -1) {
                                        None
                                    } else {
                                        iv.checked_div(b)
                                    }
                                }
                                "strict_rem" => {
                                    if b == 0 || (iv == min_v && b == -1) {
                                        None
                                    } else {
                                        iv.checked_rem(b)
                                    }
                                }
                                _ => None,
                            };
                            r.map(|v| mask_int(&self.types, rty, v))
                        }
                    }
                };
                let Some(v) = out_val else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("overflow in constant `{method}`"),
                    ));
                };
                Ok(Some((ConstVal::Int(v), rty)))
            }
            ("strict_neg" | "strict_abs", 0) => {
                let min_v = if bits == 128 {
                    i128::MIN
                } else {
                    -(1i128 << (bits - 1))
                };
                let out_val = if method == "strict_neg" {
                    if signed {
                        (iv != min_v).then(|| mask_int(&self.types, rty, iv.wrapping_neg()))
                    } else {
                        (uv == 0).then_some(0)
                    }
                } else if signed {
                    (iv != min_v).then(|| mask_int(&self.types, rty, iv.abs()))
                } else {
                    Some(mask_int(&self.types, rty, iv))
                };
                let Some(v) = out_val else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("overflow in constant `{method}`"),
                    ));
                };
                Ok(Some((ConstVal::Int(v), rty)))
            }
            (
                "checked_add" | "checked_sub" | "checked_mul" | "checked_div" | "checked_rem"
                | "checked_shl" | "checked_shr",
                1,
            ) => {
                let (min_v, max_v) = if signed {
                    if bits == 128 {
                        (i128::MIN, i128::MAX)
                    } else {
                        (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
                    }
                } else {
                    (0i128, bit_mask as i128)
                };
                let out_val: Option<i128> = match method {
                    "checked_shl" | "checked_shr" => {
                        let s = eval_arg(self, 0, TY_U32)? as u32;
                        if s >= bits {
                            None
                        } else if method == "checked_shl" {
                            Some(mask_int(&self.types, rty, iv.wrapping_shl(s)))
                        } else if signed {
                            Some(mask_int(&self.types, rty, iv.wrapping_shr(s)))
                        } else {
                            Some(mask_int(&self.types, rty, (uv >> s) as i128))
                        }
                    }
                    _ => {
                        let b = eval_arg(self, 0, rty)?;
                        if !signed {
                            let bu = mask_int(&self.types, rty, b) as u128;
                            let r = match method {
                                "checked_add" => uv.checked_add(bu).filter(|&v| v <= bit_mask),
                                "checked_sub" => uv.checked_sub(bu),
                                "checked_mul" => uv.checked_mul(bu).filter(|&v| v <= bit_mask),
                                "checked_div" => uv.checked_div(bu),
                                "checked_rem" => uv.checked_rem(bu),
                                _ => None,
                            };
                            r.map(|v| mask_int(&self.types, rty, v as i128))
                        } else {
                            let r = match method {
                                "checked_add" => {
                                    iv.checked_add(b).filter(|&v| v >= min_v && v <= max_v)
                                }
                                "checked_sub" => {
                                    iv.checked_sub(b).filter(|&v| v >= min_v && v <= max_v)
                                }
                                "checked_mul" => {
                                    iv.checked_mul(b).filter(|&v| v >= min_v && v <= max_v)
                                }
                                "checked_div" => {
                                    if b == 0 || (iv == min_v && b == -1) {
                                        None
                                    } else {
                                        iv.checked_div(b)
                                    }
                                }
                                "checked_rem" => {
                                    if b == 0 || (iv == min_v && b == -1) {
                                        None
                                    } else {
                                        iv.checked_rem(b)
                                    }
                                }
                                _ => None,
                            };
                            r.map(|v| mask_int(&self.types, rty, v))
                        }
                    }
                };
                if let Some(opt_gid) = self.core_option_gid()
                    && let Ok(opt_ty) = self.instantiate_generic_type_mono(
                        opt_gid,
                        vec![crate::rust::sema::generics::MonoArg::Type(rty)],
                        span,
                    )
                    && let TypeKind::Enum(e) = self.types.get(opt_ty).clone()
                {
                    let mut bytes = vec![0u8; e.size as usize];
                    let mut relocs = Vec::new();
                    let vname = if out_val.is_some() { "Some" } else { "None" };
                    if let Some(v) = e.variants.iter().find(|v| v.name == vname) {
                        ConstVal::Int(v.discriminant).encode(
                            &self.types,
                            e.tag_ty,
                            0,
                            &mut bytes,
                            &mut relocs,
                        );
                        if let (Some(rv), Some(fi)) = (out_val, v.fields.first()) {
                            let off = (e.payload_offset + fi.offset) as usize;
                            let fsz = self.types.size_of(fi.ty) as usize;
                            ConstVal::Int(rv).encode(
                                &self.types,
                                fi.ty,
                                off,
                                &mut bytes[off..off + fsz],
                                &mut relocs,
                            );
                        }
                        return Ok(Some((ConstVal::Aggregate { bytes, relocs }, opt_ty)));
                    }
                }
                Ok(None)
            }
            ("checked_neg", 0) => {
                let out_val = if !signed {
                    (uv == 0).then_some(0i128)
                } else {
                    let min_v = if bits == 128 {
                        i128::MIN
                    } else {
                        -(1i128 << (bits - 1))
                    };
                    (iv != min_v).then(|| mask_int(&self.types, rty, iv.wrapping_neg()))
                };
                if let Some(opt_gid) = self.core_option_gid()
                    && let Ok(opt_ty) = self.instantiate_generic_type_mono(
                        opt_gid,
                        vec![crate::rust::sema::generics::MonoArg::Type(rty)],
                        span,
                    )
                    && let TypeKind::Enum(e) = self.types.get(opt_ty).clone()
                {
                    let mut bytes = vec![0u8; e.size as usize];
                    let mut relocs = Vec::new();
                    let vname = if out_val.is_some() { "Some" } else { "None" };
                    if let Some(v) = e.variants.iter().find(|v| v.name == vname) {
                        ConstVal::Int(v.discriminant).encode(
                            &self.types,
                            e.tag_ty,
                            0,
                            &mut bytes,
                            &mut relocs,
                        );
                        if let (Some(rv), Some(fi)) = (out_val, v.fields.first()) {
                            let off = (e.payload_offset + fi.offset) as usize;
                            let fsz = self.types.size_of(fi.ty) as usize;
                            ConstVal::Int(rv).encode(
                                &self.types,
                                fi.ty,
                                off,
                                &mut bytes[off..off + fsz],
                                &mut relocs,
                            );
                        }
                        return Ok(Some((ConstVal::Aggregate { bytes, relocs }, opt_ty)));
                    }
                }
                Ok(None)
            }
            ("overflowing_shl" | "overflowing_shr", 1) => {
                let rhs = eval_arg(self, 0, TY_U32)? as u32;
                let s = rhs % bits;
                let ovf = rhs >= bits;
                let wrapped = if method == "overflowing_shl" {
                    mask_int(&self.types, rty, iv.wrapping_shl(s))
                } else if signed {
                    mask_int(&self.types, rty, iv >> s)
                } else {
                    mask_int(&self.types, rty, (uv >> s) as i128)
                };
                let tup_ty = self.types.intern_tuple(vec![rty, TY_BOOL]);
                if let TypeKind::Tuple(tt) = self.types.get(tup_ty).clone() {
                    let mut bytes = vec![0u8; tt.size as usize];
                    let mut relocs = Vec::new();
                    let s0 = self.types.size_of(rty) as usize;
                    let o0 = tt.offsets[0] as usize;
                    ConstVal::Int(wrapped).encode(
                        &self.types,
                        rty,
                        o0,
                        &mut bytes[o0..o0 + s0],
                        &mut relocs,
                    );
                    let o1 = tt.offsets[1] as usize;
                    ConstVal::Bool(ovf).encode(
                        &self.types,
                        TY_BOOL,
                        o1,
                        &mut bytes[o1..o1 + 1],
                        &mut relocs,
                    );
                    return Ok(Some((ConstVal::Aggregate { bytes, relocs }, tup_ty)));
                }
                Ok(None)
            }
            ("overflowing_add" | "overflowing_sub" | "overflowing_mul", 1) => {
                let b = eval_arg(self, 0, rty)?;
                let (wrapped, ovf) = if !signed {
                    let bu = mask_int(&self.types, rty, b) as u128;
                    let (w, o) = match method {
                        "overflowing_add" => {
                            let (s, c) = uv.overflowing_add(bu);
                            (s & bit_mask, c || s > bit_mask)
                        }
                        "overflowing_sub" => {
                            let (d, c) = uv.overflowing_sub(bu);
                            (d & bit_mask, c)
                        }
                        _ => {
                            let (p, c) = uv.overflowing_mul(bu);
                            (p & bit_mask, c || p > bit_mask)
                        }
                    };
                    (mask_int(&self.types, rty, w as i128), o)
                } else {
                    let (min_v, max_v) = if bits == 128 {
                        (i128::MIN, i128::MAX)
                    } else {
                        (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
                    };
                    let (w, o) = match method {
                        "overflowing_add" => {
                            let (s, c) = iv.overflowing_add(b);
                            (s, c || s < min_v || s > max_v)
                        }
                        "overflowing_sub" => {
                            let (d, c) = iv.overflowing_sub(b);
                            (d, c || d < min_v || d > max_v)
                        }
                        _ => {
                            let (p, c) = iv.overflowing_mul(b);
                            (p, c || p < min_v || p > max_v)
                        }
                    };
                    (mask_int(&self.types, rty, w), o)
                };
                let tup_ty = self.types.intern_tuple(vec![rty, TY_BOOL]);
                if let TypeKind::Tuple(tt) = self.types.get(tup_ty).clone() {
                    let mut bytes = vec![0u8; tt.size as usize];
                    let mut relocs = Vec::new();
                    let s0 = self.types.size_of(rty) as usize;
                    let o0 = tt.offsets[0] as usize;
                    ConstVal::Int(wrapped).encode(
                        &self.types,
                        rty,
                        o0,
                        &mut bytes[o0..o0 + s0],
                        &mut relocs,
                    );
                    let o1 = tt.offsets[1] as usize;
                    ConstVal::Bool(ovf).encode(
                        &self.types,
                        TY_BOOL,
                        o1,
                        &mut bytes[o1..o1 + 1],
                        &mut relocs,
                    );
                    return Ok(Some((ConstVal::Aggregate { bytes, relocs }, tup_ty)));
                }
                Ok(None)
            }
            ("rotate_left", 1) => {
                let s = (eval_arg(self, 0, TY_U32)? as u32) % bits;
                let r = if s == 0 {
                    uv
                } else {
                    ((uv << s) | (uv >> (bits - s))) & bit_mask
                };
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, r as i128)),
                    rty,
                )))
            }
            ("rotate_right", 1) => {
                let s = (eval_arg(self, 0, TY_U32)? as u32) % bits;
                let r = if s == 0 {
                    uv
                } else {
                    ((uv >> s) | (uv << (bits - s))) & bit_mask
                };
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, r as i128)),
                    rty,
                )))
            }
            ("count_ones", 0) => Ok(Some((ConstVal::Int(i128::from(uv.count_ones())), TY_U32))),
            ("count_zeros", 0) => Ok(Some((
                ConstVal::Int(i128::from(bits - uv.count_ones())),
                TY_U32,
            ))),
            ("leading_zeros", 0) => {
                let lz = if uv == 0 {
                    bits
                } else {
                    uv.leading_zeros() - (128 - bits)
                };
                Ok(Some((ConstVal::Int(i128::from(lz)), TY_U32)))
            }
            ("bit_width", 0) => {
                let lz = if uv == 0 {
                    bits
                } else {
                    uv.leading_zeros() - (128 - bits)
                };
                Ok(Some((ConstVal::Int(i128::from(bits - lz)), TY_U32)))
            }
            ("trailing_zeros", 0) => {
                let tz = if uv == 0 { bits } else { uv.trailing_zeros() };
                Ok(Some((ConstVal::Int(i128::from(tz)), TY_U32)))
            }
            ("swap_bytes", 0) => {
                let nb = (bits / 8) as usize;
                let mut b = uv.to_le_bytes();
                b[..nb].reverse();
                let r = u128::from_le_bytes(b) & bit_mask;
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, r as i128)),
                    rty,
                )))
            }
            ("reverse_bits", 0) => {
                let r = uv.reverse_bits() >> (128 - bits);
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, r as i128)),
                    rty,
                )))
            }
            ("to_le", 0) | ("from_le", 0) => Ok(Some((ConstVal::Int(iv), rty))),
            ("to_be", 0) | ("from_be", 0) => {
                let nb = (bits / 8) as usize;
                let mut b = uv.to_le_bytes();
                b[..nb].reverse();
                let r = u128::from_le_bytes(b) & bit_mask;
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, r as i128)),
                    rty,
                )))
            }
            ("abs", 0) if signed => Ok(Some((
                ConstVal::Int(mask_int(&self.types, rty, iv.wrapping_abs())),
                rty,
            ))),
            ("unsigned_abs", 0) if signed => {
                let uty = match ik {
                    IntKind::I8 => TY_U8,
                    IntKind::I16 => TY_U16,
                    IntKind::I32 => TY_U32,
                    IntKind::I64 => TY_U64,
                    IntKind::I128 => TY_U128,
                    IntKind::Isize => TY_USIZE,
                    _ => rty,
                };
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, uty, iv.unsigned_abs() as i128)),
                    uty,
                )))
            }
            ("ilog2", 0) => {
                if (signed && iv <= 0) || (!signed && uv == 0) {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "argument of integer logarithm must be positive",
                    ));
                }
                let val = if signed { iv as u128 } else { uv };
                Ok(Some((ConstVal::Int(i128::from(val.ilog2())), TY_U32)))
            }
            ("ilog10", 0) => {
                if (signed && iv <= 0) || (!signed && uv == 0) {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "argument of integer logarithm must be positive",
                    ));
                }
                let val = if signed { iv as u128 } else { uv };
                Ok(Some((ConstVal::Int(i128::from(val.ilog10())), TY_U32)))
            }
            ("ilog", 1) => {
                let base_i = eval_arg(self, 0, rty)?;
                let base = if signed {
                    base_i as u128
                } else {
                    mask_int(&self.types, rty, base_i) as u128
                };
                if (signed && (iv <= 0 || base_i < 2)) || (!signed && (uv == 0 || base < 2)) {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "invalid argument to integer logarithm",
                    ));
                }
                let val = if signed { iv as u128 } else { uv };
                Ok(Some((ConstVal::Int(i128::from(val.ilog(base))), TY_U32)))
            }
            ("pow", 1) => {
                let exp = eval_arg(self, 0, TY_U32)? as u32;
                let mut res = 1i128;
                let mut base = iv;
                let mut e = exp;
                while e > 0 {
                    if e & 1 != 0 {
                        res = mask_int(&self.types, rty, res.wrapping_mul(base));
                    }
                    base = mask_int(&self.types, rty, base.wrapping_mul(base));
                    e >>= 1;
                }
                Ok(Some((ConstVal::Int(res), rty)))
            }
            ("is_ascii", 0) if rty == TY_U8 => {
                Ok(Some((ConstVal::Bool((uv as u8).is_ascii()), TY_BOOL)))
            }
            ("is_ascii_digit", 0) if rty == TY_U8 => {
                Ok(Some((ConstVal::Bool((uv as u8).is_ascii_digit()), TY_BOOL)))
            }
            ("is_ascii_alphabetic", 0) if rty == TY_U8 => Ok(Some((
                ConstVal::Bool((uv as u8).is_ascii_alphabetic()),
                TY_BOOL,
            ))),
            ("is_ascii_alphanumeric", 0) if rty == TY_U8 => Ok(Some((
                ConstVal::Bool((uv as u8).is_ascii_alphanumeric()),
                TY_BOOL,
            ))),
            ("is_ascii_lowercase", 0) if rty == TY_U8 => Ok(Some((
                ConstVal::Bool((uv as u8).is_ascii_lowercase()),
                TY_BOOL,
            ))),
            ("is_ascii_uppercase", 0) if rty == TY_U8 => Ok(Some((
                ConstVal::Bool((uv as u8).is_ascii_uppercase()),
                TY_BOOL,
            ))),
            ("is_ascii_hexdigit", 0) if rty == TY_U8 => Ok(Some((
                ConstVal::Bool((uv as u8).is_ascii_hexdigit()),
                TY_BOOL,
            ))),
            ("is_ascii_whitespace", 0) if rty == TY_U8 => Ok(Some((
                ConstVal::Bool((uv as u8).is_ascii_whitespace()),
                TY_BOOL,
            ))),
            ("is_ascii_punctuation", 0) if rty == TY_U8 => Ok(Some((
                ConstVal::Bool((uv as u8).is_ascii_punctuation()),
                TY_BOOL,
            ))),
            ("is_ascii_control", 0) if rty == TY_U8 => Ok(Some((
                ConstVal::Bool((uv as u8).is_ascii_control()),
                TY_BOOL,
            ))),
            ("is_ascii_graphic", 0) if rty == TY_U8 => Ok(Some((
                ConstVal::Bool((uv as u8).is_ascii_graphic()),
                TY_BOOL,
            ))),
            ("to_ascii_lowercase", 0) if rty == TY_U8 => Ok(Some((
                ConstVal::Int(i128::from((uv as u8).to_ascii_lowercase())),
                TY_U8,
            ))),
            ("to_ascii_uppercase", 0) if rty == TY_U8 => Ok(Some((
                ConstVal::Int(i128::from((uv as u8).to_ascii_uppercase())),
                TY_U8,
            ))),
            ("eq_ignore_ascii_case", 1) if rty == TY_U8 => {
                let (av, aty) = self.eval_const_expr(&args[0], Some(TY_U8), mod_id, self_ty)?;
                let av = if matches!(self.types.get(aty), TypeKind::Ref { .. }) {
                    self.deref_const_val(&av, aty)
                } else {
                    av
                };
                let rhs = av.as_i128().unwrap_or(0) as u8;
                Ok(Some((
                    ConstVal::Bool((uv as u8).eq_ignore_ascii_case(&rhs)),
                    TY_BOOL,
                )))
            }
            ("to_le_bytes", 0) | ("to_be_bytes", 0) | ("to_ne_bytes", 0) => {
                let nb = (bits / 8) as usize;
                let mut bytes = uv.to_le_bytes()[..nb].to_vec();
                if method == "to_be_bytes" {
                    bytes.reverse();
                }
                let arr_ty = self.types.intern_array(TY_U8, nb as u64);
                Ok(Some((
                    ConstVal::Aggregate {
                        bytes,
                        relocs: Vec::new(),
                    },
                    arr_ty,
                )))
            }
            _ => Ok(None),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn eval_const_match(
        &mut self,
        scrutinee: &Expr,
        arms: &[MatchArm],
        expected_ty: Option<TypeId>,
        mod_id: usize,
        self_ty: Option<TypeId>,
        span: Span,
        steps: &mut usize,
    ) -> Result<ConstControl, RustError> {
        let (sv, sty) = match self.eval_const_expr(scrutinee, None, mod_id, self_ty) {
            Ok(pair) => pair,
            Err(orig_err) => {
                // Retry with inferred scrutinee type when a `match` wraps a generic `const fn`
                // like `match self::const_check::i16(n) { Ok(n) => Ok(n), Err(err) => Err(BoundsError { kind: BoundsErrorKind::Year(err) }) }`
                // or `match TinyAsciiStr::try_from_utf8(bytes) { Ok(s) => Ok(Self(s)), ... }`.
                let mut retry_exp: Option<TypeId> = None;
                // First try extracting `Err(err)` payload type from a concrete enum-variant call
                // nested in the `Err` arm body (and `Ok` type from `expected_ty`).
                if let Some(res_gid) = self.core_result_gid() {
                    fn find_var_enum_variant_arg_ty(
                        sema: &mut crate::rust::sema::Sema,
                        mod_id: usize,
                        self_ty: Option<TypeId>,
                        var: &str,
                        e: &Expr,
                    ) -> Option<TypeId> {
                        match &e.kind {
                            ExprKind::Call { callee, args } => {
                                if let ExprKind::Path { segs, .. } = &callee.kind
                                    && let Some((ety, vidx)) =
                                        sema.resolve_enum_variant_path(segs, mod_id, self_ty)
                                    && let TypeKind::Enum(et) = sema.types.get(ety).clone()
                                    && let Some(v) = et.variants.get(vidx)
                                {
                                    for (a, fi) in args.iter().zip(v.fields.iter()) {
                                        if matches!(&a.kind, ExprKind::Path { segs, args: __pa }
                                            if segs.len() == 1 && segs[0] == var && __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty())
                                        {
                                            return Some(fi.ty);
                                        }
                                    }
                                }
                                for a in args {
                                    if let Some(t) =
                                        find_var_enum_variant_arg_ty(sema, mod_id, self_ty, var, a)
                                    {
                                        return Some(t);
                                    }
                                }
                                None
                            }
                            ExprKind::StructLit(__sl) => {
                                let StructLitExpr { fields, .. } = __sl.as_ref();
                                fields.iter().find_map(|(_, fv)| {
                                    find_var_enum_variant_arg_ty(sema, mod_id, self_ty, var, fv)
                                })
                            }
                            ExprKind::Block { block, .. } => block.tail.as_deref().and_then(|t| {
                                find_var_enum_variant_arg_ty(sema, mod_id, self_ty, var, t)
                            }),
                            ExprKind::Return { value: Some(v) } => {
                                find_var_enum_variant_arg_ty(sema, mod_id, self_ty, var, v)
                            }
                            _ => None,
                        }
                    }
                    let inferred_err = arms.iter().find_map(|arm| {
                        if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                            && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                            && path.last().map(String::as_str) == Some("Err")
                            && elems.len() == 1
                            && let PatKind::Ident {
                                name, subpat: None, ..
                            } = &elems[0].kind
                        {
                            find_var_enum_variant_arg_ty(self, mod_id, self_ty, name, &arm.body)
                        } else {
                            None
                        }
                    });
                    if let Some(err_ty) = inferred_err {
                        let ok_ty = expected_ty
                            .and_then(|et| match self.types.get(et) {
                                TypeKind::Enum(e) => e
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty),
                                _ => None,
                            })
                            .unwrap_or(TY_UNIT);
                        retry_exp = self
                            .instantiate_generic_type_mono(
                                res_gid,
                                vec![
                                    crate::rust::sema::generics::MonoArg::Type(ok_ty),
                                    crate::rust::sema::generics::MonoArg::Type(err_ty),
                                ],
                                span,
                            )
                            .ok();
                    }
                }
                if retry_exp.is_none()
                    && let Some(exp_ty) = expected_ty
                {
                    fn arm_returns_ident(e: &Expr, ident: &str) -> bool {
                        match &e.kind {
                            ExprKind::Path { segs, args: __pa } => {
                                let parent_ty_args = __pa.parent_ty_args();
                                let ty_args = __pa.ty_args();
                                segs.len() == 1
                                    && segs[0] == ident
                                    && parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                            }
                            ExprKind::Block { block, .. } => block
                                .tail
                                .as_deref()
                                .is_some_and(|t| arm_returns_ident(t, ident)),
                            ExprKind::Return { value: Some(v) } => arm_returns_ident(v, ident),
                            _ => false,
                        }
                    }
                    for arm in arms {
                        if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                            && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                            && elems.len() == 1
                            && let PatKind::Ident {
                                name, subpat: None, ..
                            } = &elems[0].kind
                            && arm_returns_ident(&arm.body, name)
                        {
                            match path.last().map(String::as_str) {
                                Some("Some") => {
                                    if let Some(opt_gid) = self.core_option_gid() {
                                        retry_exp = self
                                            .instantiate_generic_type_mono(
                                                opt_gid,
                                                vec![crate::rust::sema::generics::MonoArg::Type(
                                                    exp_ty,
                                                )],
                                                span,
                                            )
                                            .ok();
                                        break;
                                    }
                                }
                                Some("Ok") => {
                                    if let Some(res_gid) = self.core_result_gid() {
                                        retry_exp = self
                                            .instantiate_generic_type_mono(
                                                res_gid,
                                                vec![
                                                    crate::rust::sema::generics::MonoArg::Type(
                                                        exp_ty,
                                                    ),
                                                    crate::rust::sema::generics::MonoArg::Type(
                                                        TY_UNIT,
                                                    ),
                                                ],
                                                span,
                                            )
                                            .ok();
                                        break;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                if retry_exp.is_none()
                    && let Some(st) = self_ty
                    && let TypeKind::Struct(st_info) = self.types.get(st).clone()
                    && st_info.is_tuple
                    && st_info.fields.len() == 1
                {
                    let f0_ty = st_info.fields[0].ty;
                    for arm in arms {
                        if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                            && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                            && elems.len() == 1
                        {
                            match path.last().map(String::as_str) {
                                Some("Ok") => {
                                    if let Some(res_gid) = self.core_result_gid() {
                                        let err_ty = expected_ty
                                            .and_then(|et| match self.types.get(et) {
                                                TypeKind::Enum(e) => e
                                                    .variants
                                                    .iter()
                                                    .find(|v| {
                                                        v.name == "Err" && v.fields.len() == 1
                                                    })
                                                    .map(|v| v.fields[0].ty),
                                                _ => None,
                                            })
                                            .unwrap_or(TY_UNIT);
                                        retry_exp = self
                                            .instantiate_generic_type_mono(
                                                res_gid,
                                                vec![
                                                    crate::rust::sema::generics::MonoArg::Type(
                                                        f0_ty,
                                                    ),
                                                    crate::rust::sema::generics::MonoArg::Type(
                                                        err_ty,
                                                    ),
                                                ],
                                                span,
                                            )
                                            .ok();
                                        break;
                                    }
                                }
                                Some("Some") => {
                                    if let Some(opt_gid) = self.core_option_gid() {
                                        retry_exp = self
                                            .instantiate_generic_type_mono(
                                                opt_gid,
                                                vec![crate::rust::sema::generics::MonoArg::Type(
                                                    f0_ty,
                                                )],
                                                span,
                                            )
                                            .ok();
                                        break;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                if let Some(rexp) = retry_exp {
                    self.eval_const_expr(scrutinee, Some(rexp), mod_id, self_ty)?
                } else {
                    return Err(orig_err);
                }
            }
        };
        for arm in arms {
            let mut bindings: Vec<(String, ConstVal, TypeId)> = Vec::new();
            if self.match_const_pat(&arm.pat, &sv, sty, mod_id, self_ty, &mut bindings)? {
                let saved: Vec<(String, Option<(ConstVal, TypeId)>)> = bindings
                    .iter()
                    .map(|(n, v, t)| {
                        let prev = self
                            .const_env
                            .last_mut()
                            .and_then(|f| f.insert(n.clone(), (v.clone(), *t)));
                        (n.clone(), prev)
                    })
                    .collect();
                let guard_ok = if let Some(g) = &arm.guard {
                    let (gv, _) = self.eval_const_expr(g, Some(TY_BOOL), mod_id, self_ty)?;
                    matches!(gv, ConstVal::Bool(true))
                } else {
                    true
                };
                if guard_ok {
                    let res =
                        self.eval_const_stmt_expr(&arm.body, expected_ty, mod_id, self_ty, steps);
                    if let Some(f) = self.const_env.last_mut() {
                        for (n, prev) in saved.into_iter().rev() {
                            match prev {
                                Some(p) => {
                                    f.insert(n, p);
                                }
                                None => {
                                    f.remove(&n);
                                }
                            }
                        }
                    }
                    return res;
                }
                if let Some(f) = self.const_env.last_mut() {
                    for (n, prev) in saved.into_iter().rev() {
                        match prev {
                            Some(p) => {
                                f.insert(n, p);
                            }
                            None => {
                                f.remove(&n);
                            }
                        }
                    }
                }
            }
        }
        Err(RustError::new(
            Phase::Sema,
            span,
            "non-exhaustive match in constant expression",
        ))
    }

    pub(in super::super) fn match_const_pat(
        &mut self,
        pat: &Pat,
        val: &ConstVal,
        ty: TypeId,
        mod_id: usize,
        self_ty: Option<TypeId>,
        bindings: &mut Vec<(String, ConstVal, TypeId)>,
    ) -> Result<bool, RustError> {
        // Auto-deref references for non-ref, non-wildcard, non-binding patterns.
        if let TypeKind::Ref { inner, .. } = self.types.get(ty).clone()
            && !self.types.is_unsized(inner)
            && !matches!(
                pat.kind,
                PatKind::Wildcard | PatKind::Ident { .. } | PatKind::Ref { .. } | PatKind::Or(_)
            )
        {
            let dv = self.deref_const_val(val, ty);
            return self.match_const_pat(pat, &dv, inner, mod_id, self_ty, bindings);
        }
        if matches!(val, ConstVal::UntypedNone) {
            return match &pat.kind {
                PatKind::Wildcard => Ok(true),
                PatKind::Ident {
                    name,
                    subpat: None,
                    is_mut: false,
                    by_ref: false,
                } if name == "None" => Ok(true),
                PatKind::Path(segs) if segs.last().map(String::as_str) == Some("None") => Ok(true),
                PatKind::Ident {
                    name, subpat: None, ..
                } => {
                    bindings.push((name.clone(), ConstVal::UntypedNone, TY_UNIT));
                    Ok(true)
                }
                _ => Ok(false),
            };
        }
        match &pat.kind {
            PatKind::Wildcard => Ok(true),
            PatKind::Ident {
                is_mut,
                by_ref,
                name,
                subpat,
            } => {
                if !is_mut && !by_ref && subpat.is_none() {
                    if let Some((cv, _)) =
                        self.resolve_const_path(core::slice::from_ref(name), mod_id, self_ty)
                    {
                        return Ok(const_vals_equal(&self.types, val, &cv, ty));
                    }
                    if let TypeKind::Enum(e) = self.types.get(ty).clone()
                        && let Some(v) = e.variants.iter().find(|v| v.name == *name)
                    {
                        let disc = read_const_enum_disc(&self.types, val, ty);
                        return Ok(disc == Some(v.discriminant));
                    }
                }
                if let Some(sp) = subpat
                    && !self.match_const_pat(sp, val, ty, mod_id, self_ty, bindings)?
                {
                    return Ok(false);
                }
                bindings.push((name.clone(), val.clone(), ty));
                Ok(true)
            }
            PatKind::Lit(lp) => match lp.as_ref() {
                LitPat::Int { neg, value, .. } => {
                    let lv = if *neg {
                        -(*value as i128)
                    } else {
                        *value as i128
                    };
                    Ok(val.as_i128() == Some(mask_int(&self.types, ty, lv)))
                }
                LitPat::Bool(b) => Ok(matches!(val, ConstVal::Bool(v) if v == b)),
                LitPat::Char(c) => Ok(val.as_i128() == Some(i128::from(*c as u32))),
                LitPat::Byte(b) => Ok(val.as_i128() == Some(i128::from(*b))),
                LitPat::Float { neg, value, .. } => {
                    let lf = if *neg { -*value } else { *value };
                    Ok(matches!(val, ConstVal::Float(f) if *f == lf))
                }
                LitPat::Str(s) => Ok(matches!(val, ConstVal::Str(v) if v == s)),
                LitPat::ByteStr(bs) => Ok(matches!(
                    val,
                    ConstVal::Bytes(v) if v == bs
                ) || matches!(
                    val,
                    ConstVal::Aggregate { bytes, relocs } if relocs.is_empty() && bytes == bs
                )),
            },
            PatKind::Range { lo, hi, inclusive } => {
                let Some(v) = val.as_i128() else {
                    return Ok(false);
                };
                let signed = self.types.is_signed_int(ty);
                let lo_ok = match lo {
                    Some(le) => {
                        let (lv, _) = self.eval_const_expr(le, Some(ty), mod_id, self_ty)?;
                        let Some(ln) = lv.as_i128() else {
                            return Ok(false);
                        };
                        if signed {
                            v >= ln
                        } else {
                            (v as u128) >= (ln as u128)
                        }
                    }
                    None => true,
                };
                let hi_ok = match hi {
                    Some(he) => {
                        let (hv, _) = self.eval_const_expr(he, Some(ty), mod_id, self_ty)?;
                        let Some(hn) = hv.as_i128() else {
                            return Ok(false);
                        };
                        if *inclusive {
                            if signed {
                                v <= hn
                            } else {
                                (v as u128) <= (hn as u128)
                            }
                        } else if signed {
                            v < hn
                        } else {
                            (v as u128) < (hn as u128)
                        }
                    }
                    None => true,
                };
                Ok(lo_ok && hi_ok)
            }
            PatKind::Path(segs) => {
                if let Some((cv, _)) = self.resolve_const_path(segs, mod_id, self_ty) {
                    return Ok(const_vals_equal(&self.types, val, &cv, ty));
                }
                if let TypeKind::Enum(e) = self.types.get(ty).clone()
                    && let Some(last) = segs.last()
                    && let Some(v) = e.variants.iter().find(|v| v.name == *last)
                {
                    return Ok(read_const_enum_disc(&self.types, val, ty) == Some(v.discriminant));
                }
                Ok(false)
            }
            PatKind::QualifiedPath(__qp) => {
                let QualifiedPathPat {
                    self_ty: qself,
                    trait_path,
                    trait_args,
                    item,
                } = __qp.as_ref();
                let qexpr = Expr {
                    kind: ExprKind::QualifiedPath(Box::new(QualifiedPathExpr {
                        self_ty: qself.clone(),
                        trait_path: trait_path.clone(),
                        trait_args: trait_args.clone(),
                        item: item.clone(),
                        ty_args: Vec::new(),
                    })),
                    span: pat.span,
                };
                if let Ok((cv, _)) = self.eval_const_expr(&qexpr, Some(ty), mod_id, self_ty) {
                    return Ok(const_vals_equal(&self.types, val, &cv, ty));
                }
                Ok(false)
            }
            PatKind::Or(alts) => {
                for a in alts {
                    let mark = bindings.len();
                    if self.match_const_pat(a, val, ty, mod_id, self_ty, bindings)? {
                        return Ok(true);
                    }
                    bindings.truncate(mark);
                }
                Ok(false)
            }
            PatKind::Ref { inner, .. } => {
                let pointee = self.types.deref_inner(ty).unwrap_or(ty);
                let dv = self.deref_const_val(val, ty);
                self.match_const_pat(inner, &dv, pointee, mod_id, self_ty, bindings)
            }
            PatKind::Tuple { elems, .. } => {
                if let TypeKind::Tuple(tt) = self.types.get(ty).clone()
                    && let ConstVal::Aggregate { bytes, relocs } = val
                {
                    for (i, ep) in elems.iter().enumerate() {
                        if let (Some(&et), Some(&off)) = (tt.elems.get(i), tt.offsets.get(i)) {
                            let ev = decode_const_val(&self.types, et, off as usize, bytes, relocs);
                            if !self.match_const_pat(ep, &ev, et, mod_id, self_ty, bindings)? {
                                return Ok(false);
                            }
                        }
                    }
                    return Ok(true);
                }
                Ok(elems.is_empty() && ty == TY_UNIT)
            }
            PatKind::TupleStruct(__ts) => {
                let TupleStructPat { path, elems, .. } = __ts.as_ref();
                match self.types.get(ty).clone() {
                    TypeKind::Enum(e) => {
                        let Some(last) = path.last() else {
                            return Ok(false);
                        };
                        let Some(v) = e.variants.iter().find(|v| v.name == *last) else {
                            return Ok(false);
                        };
                        if read_const_enum_disc(&self.types, val, ty) != Some(v.discriminant) {
                            return Ok(false);
                        }
                        if let ConstVal::Aggregate { bytes, relocs } = val {
                            for (ep, fi) in elems.iter().zip(v.fields.iter()) {
                                let ev = decode_const_val(
                                    &self.types,
                                    fi.ty,
                                    (e.payload_offset + fi.offset) as usize,
                                    bytes,
                                    relocs,
                                );
                                if !self
                                    .match_const_pat(ep, &ev, fi.ty, mod_id, self_ty, bindings)?
                                {
                                    return Ok(false);
                                }
                            }
                        }
                        Ok(true)
                    }
                    TypeKind::Struct(st) => {
                        if let ConstVal::Aggregate { bytes, relocs } = val {
                            for (ep, fi) in elems.iter().zip(st.fields.iter()) {
                                let ev = decode_const_val(
                                    &self.types,
                                    fi.ty,
                                    fi.offset as usize,
                                    bytes,
                                    relocs,
                                );
                                if !self
                                    .match_const_pat(ep, &ev, fi.ty, mod_id, self_ty, bindings)?
                                {
                                    return Ok(false);
                                }
                            }
                        }
                        Ok(true)
                    }
                    _ => Ok(false),
                }
            }
            PatKind::Struct(__sp) => {
                let StructPat { path, fields, .. } = __sp.as_ref();
                match self.types.get(ty).clone() {
                    TypeKind::Struct(st) => {
                        if let ConstVal::Aggregate { bytes, relocs } = val {
                            for fp in fields {
                                if let Some(fi) = st.fields.iter().find(|f| f.name == fp.name) {
                                    let ev = decode_const_val(
                                        &self.types,
                                        fi.ty,
                                        fi.offset as usize,
                                        bytes,
                                        relocs,
                                    );
                                    if !self.match_const_pat(
                                        &fp.pat, &ev, fi.ty, mod_id, self_ty, bindings,
                                    )? {
                                        return Ok(false);
                                    }
                                }
                            }
                            return Ok(true);
                        }
                        Ok(false)
                    }
                    TypeKind::Enum(e) => {
                        let Some(last) = path.last() else {
                            return Ok(false);
                        };
                        let Some(v) = e.variants.iter().find(|v| v.name == *last) else {
                            return Ok(false);
                        };
                        if read_const_enum_disc(&self.types, val, ty) != Some(v.discriminant) {
                            return Ok(false);
                        }
                        if let ConstVal::Aggregate { bytes, relocs } = val {
                            for fp in fields {
                                if let Some(fi) = v.fields.iter().find(|f| f.name == fp.name) {
                                    let ev = decode_const_val(
                                        &self.types,
                                        fi.ty,
                                        (e.payload_offset + fi.offset) as usize,
                                        bytes,
                                        relocs,
                                    );
                                    if !self.match_const_pat(
                                        &fp.pat, &ev, fi.ty, mod_id, self_ty, bindings,
                                    )? {
                                        return Ok(false);
                                    }
                                }
                            }
                        }
                        Ok(true)
                    }
                    _ => Ok(false),
                }
            }
            PatKind::Slice(__sl) => {
                let SlicePat {
                    prefix,
                    rest,
                    suffix,
                } = __sl.as_ref();
                if let TypeKind::Ref { inner, .. } = self.types.get(ty).clone() {
                    let dv = self.deref_const_val(val, ty);
                    return self.match_const_pat(pat, &dv, inner, mod_id, self_ty, bindings);
                }
                let (elem_ty, total_len) = match self.types.get(ty).clone() {
                    TypeKind::Array { elem, len } => (elem, len as usize),
                    TypeKind::Slice(elem) => {
                        let elem_sz = self.types.size_of(elem) as usize;
                        if let ConstVal::Aggregate { bytes, .. } = val
                            && elem_sz > 0
                        {
                            (elem, bytes.len() / elem_sz)
                        } else {
                            return Ok(false);
                        }
                    }
                    _ => return Ok(false),
                };
                if rest.is_some() {
                    if total_len < prefix.len() + suffix.len() {
                        return Ok(false);
                    }
                } else if total_len != prefix.len() + suffix.len() {
                    return Ok(false);
                }
                let ConstVal::Aggregate { bytes, relocs } = val else {
                    return Ok(false);
                };
                let elem_sz = self.types.size_of(elem_ty) as usize;
                for (i, ep) in prefix.iter().enumerate() {
                    let ev = decode_const_val(&self.types, elem_ty, i * elem_sz, bytes, relocs);
                    if !self.match_const_pat(ep, &ev, elem_ty, mod_id, self_ty, bindings)? {
                        return Ok(false);
                    }
                }
                let suf_start = total_len - suffix.len();
                for (j, ep) in suffix.iter().enumerate() {
                    let off = (suf_start + j) * elem_sz;
                    let ev = decode_const_val(&self.types, elem_ty, off, bytes, relocs);
                    if !self.match_const_pat(ep, &ev, elem_ty, mod_id, self_ty, bindings)? {
                        return Ok(false);
                    }
                }
                if let Some(Some(rest_name)) = rest {
                    let mid_count = total_len - prefix.len() - suffix.len();
                    let start_byte = prefix.len() * elem_sz;
                    let end_byte = (start_byte + mid_count * elem_sz).min(bytes.len());
                    if matches!(self.types.get(ty), TypeKind::Slice(_)) {
                        let al = self.types.align_of(elem_ty).max(1) as usize;
                        let mut fat_bytes = vec![0u8; 16];
                        fat_bytes[8..16].copy_from_slice(&(mid_count as u64).to_le_bytes());
                        let sub_bytes = if start_byte <= end_byte {
                            bytes[start_byte..end_byte].to_vec()
                        } else {
                            Vec::new()
                        };
                        let ref_ty = self.types.intern_ref(false, ty);
                        bindings.push((
                            rest_name.clone(),
                            ConstVal::Aggregate {
                                bytes: fat_bytes,
                                relocs: vec![HirReloc::Bytes {
                                    offset: 0,
                                    bytes: Rc::new(sub_bytes),
                                    align: al,
                                    addend: 0,
                                    mutable: false,
                                    sub_relocs: Rc::new(Vec::new()),
                                }],
                            },
                            ref_ty,
                        ));
                    } else {
                        let mid_ty = self.types.intern_array(elem_ty, mid_count as u64);
                        let mid_val =
                            decode_const_val(&self.types, mid_ty, start_byte, bytes, relocs);
                        bindings.push((rest_name.clone(), mid_val, mid_ty));
                    }
                }
                Ok(true)
            }
        }
    }
}
