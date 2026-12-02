use alloc::boxed::Box;
use alloc::format;
use alloc::vec::Vec;

use super::super::ast::{BinOp, CastKind, Ident, UnOp};
use super::super::error::HareResult;
use super::super::hir::{ConstVal, HirExpr, HirExprKind, SliceBase, SymId, SymKind, Symbol};
use super::super::types::{ArrayKind, TyKind, TypeId};
use super::Checker;

impl Checker {
    pub(crate) fn eval_const(&mut self, expr: &HirExpr) -> HareResult<ConstVal> {
        match &expr.kind {
            HirExprKind::Const(v) => Ok(v.clone()),
            HirExprKind::GlobalRef(sym) => match &self.symbols[sym.0 as usize].kind {
                SymKind::Const { val, .. } => Ok(val.clone()),
                _ => self.err(expr.loc, "global variable is not a compile-time constant"),
            },
            HirExprKind::FuncRef(sym) => Ok(ConstVal::Addr {
                sym: *sym,
                offset: 0,
            }),
            HirExprKind::Unary { op, operand } => self.eval_unary(expr, *op, operand),
            HirExprKind::Binary { op, lhs, rhs } => self.eval_binary(expr, *op, lhs, rhs),
            HirExprKind::Cast {
                kind: CastKind::Cast,
                value,
                target,
            } => self.eval_cast(expr, value, *target),
            HirExprKind::Cast {
                kind: CastKind::Test,
                value,
                target,
            } => self.eval_type_test(expr, value, *target),
            HirExprKind::Cast {
                kind: CastKind::Assert,
                value,
                target,
            } => self.eval_type_assert(expr, value, *target),
            HirExprKind::ArrayLit { elems, expand } => {
                let mut vals = Vec::with_capacity(elems.len());
                for e in elems {
                    vals.push(self.eval_const(e)?);
                }
                if *expand
                    && let TyKind::Array {
                        kind: ArrayKind::Bounded(n),
                        ..
                    } = self.types.get(self.types.dealias(expr.ty)).kind
                    && let Some(last) = vals.last().cloned()
                {
                    while (vals.len() as u64) < n {
                        vals.push(last.clone());
                    }
                }
                Ok(ConstVal::Array(vals))
            }
            HirExprKind::TupleLit(items) => {
                let mut out = Vec::with_capacity(items.len());
                for (off, e) in items {
                    out.push((*off, e.ty, self.eval_const(e)?));
                }
                Ok(ConstVal::Tuple(out))
            }
            HirExprKind::StructLit {
                fields,
                autofill_zero,
            } => self.eval_struct_lit(expr.ty, fields, *autofill_zero),
            HirExprKind::Field {
                obj,
                offset,
                auto_deref: false,
            } => {
                let v = self.eval_const(obj)?;
                self.extract_const_field(&v, *offset, expr.loc)
            }
            HirExprKind::TupleIndex {
                obj,
                offset,
                auto_deref: false,
            } => {
                let v = self.eval_const(obj)?;
                self.extract_const_field(&v, *offset, expr.loc)
            }
            HirExprKind::Index { obj, index, .. } => {
                let arr = self.eval_const(obj)?;
                let idx = self.eval_const(index)?;
                let i = super::const_to_i128(&idx).ok_or_else(|| {
                    super::super::error::HareError::new(
                        super::super::error::ErrorKind::Check,
                        index.loc,
                        "constant index must be an integer",
                    )
                })?;
                match arr {
                    ConstVal::Array(elems) => {
                        if i < 0 || (i as usize) >= elems.len() {
                            return self.err(expr.loc, "constant array index out of bounds");
                        }
                        Ok(elems[i as usize].clone())
                    }
                    _ => self.err(expr.loc, "cannot index non-array constant"),
                }
            }
            HirExprKind::Slice {
                obj, start, end, ..
            } => self.eval_const_slice(expr, obj, start.as_deref(), end.as_deref()),
            HirExprKind::Len(inner) => self.eval_const_len(expr, inner),
            _ => self.err(expr.loc, "expression cannot be evaluated at compile time"),
        }
    }

    fn eval_unary(&mut self, expr: &HirExpr, op: UnOp, operand: &HirExpr) -> HareResult<ConstVal> {
        if op == UnOp::Addr {
            return self.eval_addr_of(operand);
        }
        let v = self.eval_const(operand)?;
        match op {
            UnOp::Lnot => match v {
                ConstVal::Bool(b) => Ok(ConstVal::Bool(!b)),
                _ => self.err(expr.loc, "invalid operand for '!'"),
            },
            UnOp::Neg => match v {
                ConstVal::Float(f) => Ok(ConstVal::Float(-f)),
                ConstVal::Int(n) => Ok(self.wrap_int(-n, expr.ty)),
                ConstVal::Uint(n) => Ok(self.wrap_int(-(n as i128), expr.ty)),
                _ => self.err(expr.loc, "invalid operand for unary '-'"),
            },
            UnOp::Bnot => match v {
                ConstVal::Int(n) => Ok(self.wrap_int(!n, expr.ty)),
                ConstVal::Uint(n) => Ok(self.wrap_int(!(n as i128), expr.ty)),
                _ => self.err(expr.loc, "invalid operand for '~'"),
            },
            _ => self.err(expr.loc, "cannot evaluate unary operator at compile time"),
        }
    }

    fn eval_addr_of(&mut self, operand: &HirExpr) -> HareResult<ConstVal> {
        match &operand.kind {
            HirExprKind::GlobalRef(sym) | HirExprKind::FuncRef(sym) => Ok(ConstVal::Addr {
                sym: *sym,
                offset: 0,
            }),
            HirExprKind::Field {
                obj,
                offset,
                auto_deref: false,
            }
            | HirExprKind::TupleIndex {
                obj,
                offset,
                auto_deref: false,
            } => match self.eval_addr_of(obj)? {
                ConstVal::Addr { sym, offset: base } => Ok(ConstVal::Addr {
                    sym,
                    offset: base + (*offset as i64),
                }),
                _ => self.err(operand.loc, "not a constant address"),
            },
            HirExprKind::Index { obj, index, .. } => {
                let base = self.eval_addr_of(obj)?;
                let idx = super::const_to_i128(&self.eval_const(index)?).unwrap_or(0);
                let esz = self.types.size_of(operand.ty) as i64;
                match base {
                    ConstVal::Addr { sym, offset } => Ok(ConstVal::Addr {
                        sym,
                        offset: offset + (idx as i64) * esz,
                    }),
                    _ => self.err(operand.loc, "not a constant address"),
                }
            }
            _ => {
                let cv = self.eval_const(operand)?;
                self.anon_counter += 1;
                let link_name = format!(".const_obj.{}", self.anon_counter);
                let sym = self.alloc_sym(Symbol {
                    id: SymId(0),
                    ident: Ident::single(link_name.clone()),
                    link_name,
                    exported: false,
                    imported: false,
                    kind: SymKind::Global {
                        ty: operand.ty,
                        is_const: true,
                        threadlocal: false,
                        defined_here: true,
                        init: Some(cv),
                    },
                });
                Ok(ConstVal::Addr { sym, offset: 0 })
            }
        }
    }

    fn eval_binary(
        &mut self,
        expr: &HirExpr,
        op: BinOp,
        lhs: &HirExpr,
        rhs: &HirExpr,
    ) -> HareResult<ConstVal> {
        let lv = self.eval_const(lhs)?;
        // Short-circuit logical ops in constant evaluation.
        match op {
            BinOp::Land => {
                let ConstVal::Bool(lb) = lv else {
                    return self.err(expr.loc, "expected bool in '&&'");
                };
                if !lb {
                    return Ok(ConstVal::Bool(false));
                }
                let ConstVal::Bool(rb) = self.eval_const(rhs)? else {
                    return self.err(expr.loc, "expected bool in '&&'");
                };
                return Ok(ConstVal::Bool(rb));
            }
            BinOp::Lor => {
                let ConstVal::Bool(lb) = lv else {
                    return self.err(expr.loc, "expected bool in '||'");
                };
                if lb {
                    return Ok(ConstVal::Bool(true));
                }
                let ConstVal::Bool(rb) = self.eval_const(rhs)? else {
                    return self.err(expr.loc, "expected bool in '||'");
                };
                return Ok(ConstVal::Bool(rb));
            }
            BinOp::Lxor => {
                let (ConstVal::Bool(a), ConstVal::Bool(b)) = (lv, self.eval_const(rhs)?) else {
                    return self.err(expr.loc, "expected bool in '^^'");
                };
                return Ok(ConstVal::Bool(a ^ b));
            }
            _ => {}
        }

        let rv = self.eval_const(rhs)?;
        // String equality
        if let (ConstVal::Str(a), ConstVal::Str(b)) = (&lv, &rv) {
            return match op {
                BinOp::Eq => Ok(ConstVal::Bool(a == b)),
                BinOp::Ne => Ok(ConstVal::Bool(a != b)),
                _ => self.err(expr.loc, "invalid operator on strings"),
            };
        }
        // Bool equality
        if let (ConstVal::Bool(a), ConstVal::Bool(b)) = (&lv, &rv) {
            return match op {
                BinOp::Eq => Ok(ConstVal::Bool(a == b)),
                BinOp::Ne => Ok(ConstVal::Bool(a != b)),
                _ => self.err(expr.loc, "invalid operator on bool"),
            };
        }
        // Float ops
        if let (ConstVal::Float(a), ConstVal::Float(b)) = (&lv, &rv) {
            let is_f32 = self.types.dealias(lhs.ty) == TypeId::F32;
            let (a, b) = if is_f32 {
                ((*a as f32) as f64, (*b as f32) as f64)
            } else {
                (*a, *b)
            };
            let res_f = |x: f64| {
                if is_f32 {
                    ConstVal::Float((x as f32) as f64)
                } else {
                    ConstVal::Float(x)
                }
            };
            return Ok(match op {
                BinOp::Add => res_f(a + b),
                BinOp::Sub => res_f(a - b),
                BinOp::Mul => res_f(a * b),
                BinOp::Div => res_f(a / b),
                BinOp::Eq => ConstVal::Bool(a == b),
                BinOp::Ne => ConstVal::Bool(a != b),
                BinOp::Lt => ConstVal::Bool(a < b),
                BinOp::Le => ConstVal::Bool(a <= b),
                BinOp::Gt => ConstVal::Bool(a > b),
                BinOp::Ge => ConstVal::Bool(a >= b),
                _ => return self.err(expr.loc, "invalid operator on float"),
            });
        }
        // Pointer/null equality
        if matches!(&lv, ConstVal::Null | ConstVal::Addr { .. })
            && matches!(&rv, ConstVal::Null | ConstVal::Addr { .. })
        {
            let eq = match (&lv, &rv) {
                (ConstVal::Null, ConstVal::Null) => true,
                (
                    ConstVal::Addr {
                        sym: s1,
                        offset: o1,
                    },
                    ConstVal::Addr {
                        sym: s2,
                        offset: o2,
                    },
                ) => s1 == s2 && o1 == o2,
                _ => false,
            };
            return match op {
                BinOp::Eq => Ok(ConstVal::Bool(eq)),
                BinOp::Ne => Ok(ConstVal::Bool(!eq)),
                _ => self.err(expr.loc, "invalid operator on pointers"),
            };
        }
        // Integer / rune / enum ops
        let (Some(a), Some(b)) = (super::const_to_i128(&lv), super::const_to_i128(&rv)) else {
            return self.err(
                expr.loc,
                "cannot evaluate binary expression at compile time",
            );
        };
        let signed = self.types.is_signed(lhs.ty);
        match op {
            BinOp::Eq => Ok(ConstVal::Bool(a == b)),
            BinOp::Ne => Ok(ConstVal::Bool(a != b)),
            BinOp::Lt => Ok(ConstVal::Bool(a < b)),
            BinOp::Le => Ok(ConstVal::Bool(a <= b)),
            BinOp::Gt => Ok(ConstVal::Bool(a > b)),
            BinOp::Ge => Ok(ConstVal::Bool(a >= b)),
            BinOp::Add => Ok(self.wrap_int(a.wrapping_add(b), expr.ty)),
            BinOp::Sub => Ok(self.wrap_int(a.wrapping_sub(b), expr.ty)),
            BinOp::Mul => Ok(self.wrap_int(a.wrapping_mul(b), expr.ty)),
            BinOp::Div => {
                if b == 0 {
                    return self.err(expr.loc, "division by zero in constant expression");
                }
                let q = if signed {
                    a.wrapping_div(b)
                } else {
                    ((a as u64) / (b as u64)) as i128
                };
                Ok(self.wrap_int(q, expr.ty))
            }
            BinOp::Mod => {
                if b == 0 {
                    return self.err(expr.loc, "modulo by zero in constant expression");
                }
                let r = if signed {
                    a.wrapping_rem(b)
                } else {
                    ((a as u64) % (b as u64)) as i128
                };
                Ok(self.wrap_int(r, expr.ty))
            }
            BinOp::Band => Ok(self.wrap_int(a & b, expr.ty)),
            BinOp::Bor => Ok(self.wrap_int(a | b, expr.ty)),
            BinOp::Bxor => Ok(self.wrap_int(a ^ b, expr.ty)),
            BinOp::Shl => {
                let sh = (b as u32) & 63;
                Ok(self.wrap_int(a.wrapping_shl(sh), expr.ty))
            }
            BinOp::Shr => {
                let sh = (b as u32) & 63;
                let res = if signed {
                    (a as i64).wrapping_shr(sh) as i128
                } else {
                    ((a as u64).wrapping_shr(sh)) as i128
                };
                Ok(self.wrap_int(res, expr.ty))
            }
            BinOp::Land | BinOp::Lor | BinOp::Lxor => unreachable!(),
        }
    }

    fn eval_cast(
        &mut self,
        expr: &HirExpr,
        value: &HirExpr,
        target: TypeId,
    ) -> HareResult<ConstVal> {
        let v = self.eval_const(value)?;
        let td = self.types.dealias(target);
        if matches!(self.types.get(td).kind, TyKind::Tagged(_)) {
            if let ConstVal::Tagged { .. } = &v {
                return Ok(v);
            }
            let tag = self
                .types
                .tagged_select_subtype(target, value.ty, true)
                .unwrap_or(value.ty);
            let inner = if tag != value.ty {
                self.cast_const_val(v, value.ty, tag, expr.loc)?
            } else {
                v
            };
            return Ok(ConstVal::Tagged {
                tag,
                val: Box::new(inner),
            });
        }
        if let ConstVal::Tagged { val, .. } = v {
            return Ok(*val);
        }
        self.cast_const_val(v, value.ty, target, expr.loc)
    }

    pub(crate) fn cast_const_val(
        &self,
        v: ConstVal,
        from_ty: TypeId,
        to_ty: TypeId,
        loc: super::super::error::Loc,
    ) -> HareResult<ConstVal> {
        let td = self.types.enum_storage(to_ty);
        if matches!(v, ConstVal::Undefined) {
            return Ok(ConstVal::Undefined);
        }
        if matches!(self.types.get(td).kind, TyKind::Slice(_)) {
            match v {
                ConstVal::Array(elems) => {
                    let len = elems.len() as u64;
                    return Ok(ConstVal::Slice {
                        base: SliceBase::Inline(elems),
                        start: 0,
                        len,
                        cap: len,
                    });
                }
                ConstVal::Slice { .. } => return Ok(v),
                ConstVal::Addr { sym, offset } => {
                    let from_d = self.types.dealias(from_ty);
                    let arr_ty = match self.types.get(from_d).kind {
                        TyKind::Pointer { referent, .. } => self.types.dealias(referent),
                        _ => from_d,
                    };
                    if let TyKind::Array {
                        kind: ArrayKind::Bounded(len),
                        ..
                    } = self.types.get(arr_ty).kind
                    {
                        return Ok(ConstVal::Slice {
                            base: SliceBase::Global {
                                sym,
                                offset: offset as u64,
                            },
                            start: 0,
                            len,
                            cap: len,
                        });
                    }
                }
                _ => {}
            }
        }
        if matches!(self.types.get(td).kind, TyKind::Pointer { .. }) {
            return match v {
                ConstVal::Null | ConstVal::Addr { .. } => Ok(v),
                ConstVal::Int(n) => Ok(ConstVal::Uint(n as u64)),
                ConstVal::Uint(n) => Ok(ConstVal::Uint(n)),
                _ => self.err(loc, "cannot cast constant to pointer"),
            };
        }
        if td == TypeId::NULL {
            return Ok(ConstVal::Null);
        }
        if td == TypeId::F32 {
            let f = match v {
                ConstVal::Float(x) => x as f32 as f64,
                ConstVal::Int(n) => (n as f32) as f64,
                ConstVal::Uint(n) => (n as f32) as f64,
                _ => return self.err(loc, "cannot cast constant to f32"),
            };
            return Ok(ConstVal::Float(f));
        }
        if td == TypeId::F64 {
            let f = match v {
                ConstVal::Float(x) => x,
                ConstVal::Int(n) => n as f64,
                ConstVal::Uint(n) => n as f64,
                _ => return self.err(loc, "cannot cast constant to f64"),
            };
            return Ok(ConstVal::Float(f));
        }
        if td == TypeId::RUNE {
            let n = super::const_to_i128(&v).ok_or_else(|| {
                super::super::error::HareError::new(
                    super::super::error::ErrorKind::Check,
                    loc,
                    "cannot cast constant to rune",
                )
            })?;
            return Ok(ConstVal::Rune(n as u32));
        }
        if self.types.is_integer(td) {
            let n = match v {
                ConstVal::Float(f) => {
                    if self.types.is_signed(td) {
                        (f as i64) as i128
                    } else {
                        (f as u64) as i128
                    }
                }
                ConstVal::Null => 0,
                _ => super::const_to_i128(&v).ok_or_else(|| {
                    super::super::error::HareError::new(
                        super::super::error::ErrorKind::Check,
                        loc,
                        "cannot cast constant to integer",
                    )
                })?,
            };
            return Ok(self.wrap_int(n, to_ty));
        }
        Ok(v)
    }

    fn eval_type_test(
        &mut self,
        expr: &HirExpr,
        value: &HirExpr,
        target: TypeId,
    ) -> HareResult<ConstVal> {
        let v = self.eval_const(value)?;
        match v {
            ConstVal::Tagged { tag, .. } => {
                let matched = tag == target
                    || self.types.dealias_keep_error(tag) == self.types.dealias_keep_error(target);
                Ok(ConstVal::Bool(matched))
            }
            ConstVal::Null => Ok(ConstVal::Bool(self.types.dealias(target) == TypeId::NULL)),
            ConstVal::Addr { .. } => Ok(ConstVal::Bool(self.types.dealias(target) != TypeId::NULL)),
            _ => self.err(expr.loc, "cannot evaluate 'is' at compile time"),
        }
    }

    fn eval_type_assert(
        &mut self,
        expr: &HirExpr,
        value: &HirExpr,
        target: TypeId,
    ) -> HareResult<ConstVal> {
        let v = self.eval_const(value)?;
        match v {
            ConstVal::Tagged { tag, val } => {
                if tag == target
                    || self.types.dealias_keep_error(tag) == self.types.dealias_keep_error(target)
                {
                    Ok(*val)
                } else {
                    self.err(expr.loc, "constant type assertion failed")
                }
            }
            _ => self.err(expr.loc, "cannot evaluate 'as' at compile time"),
        }
    }

    fn eval_struct_lit(
        &mut self,
        ty: TypeId,
        fields: &[(u64, HirExpr)],
        autofill_zero: bool,
    ) -> HareResult<ConstVal> {
        let mut out = Vec::with_capacity(fields.len());
        for (off, e) in fields {
            out.push((*off, e.ty, self.eval_const(e)?));
        }
        let _ = (ty, autofill_zero);
        out.sort_by_key(|(off, _, _)| *off);
        Ok(ConstVal::Struct(out))
    }

    fn extract_const_field(
        &self,
        val: &ConstVal,
        offset: u64,
        loc: super::super::error::Loc,
    ) -> HareResult<ConstVal> {
        let fields = match val {
            ConstVal::Struct(f) | ConstVal::Tuple(f) => f,
            _ => return self.err(loc, "cannot read field of non-aggregate constant"),
        };
        for (off, _, fv) in fields {
            if *off == offset {
                return Ok(fv.clone());
            }
            if *off < offset
                && let Ok(inner) = self.extract_const_field(fv, offset - *off, loc)
            {
                return Ok(inner);
            }
        }
        Ok(ConstVal::Int(0))
    }

    fn eval_const_slice(
        &mut self,
        expr: &HirExpr,
        obj: &HirExpr,
        start: Option<&HirExpr>,
        end: Option<&HirExpr>,
    ) -> HareResult<ConstVal> {
        let s = match start {
            Some(e) => super::const_to_i128(&self.eval_const(e)?).unwrap_or(0) as u64,
            None => 0,
        };
        let obj_ty = self.types.dealias(obj.ty);
        if let TyKind::Array {
            kind: ArrayKind::Bounded(alen),
            ..
        } = self.types.get(obj_ty).kind
            && let Some(base_addr) = self.try_eval_static_lvalue_addr(obj)
        {
            let e = match end {
                Some(ee) => {
                    super::const_to_i128(&self.eval_const(ee)?).unwrap_or(alen as i128) as u64
                }
                None => alen,
            };
            if s > e || e > alen {
                return self.err(expr.loc, "constant slice out of bounds");
            }
            return Ok(ConstVal::Slice {
                base: SliceBase::Global {
                    sym: base_addr.0,
                    offset: base_addr.1,
                },
                start: s,
                len: e - s,
                cap: alen - s,
            });
        }
        let v = self.eval_const(obj)?;
        match v {
            ConstVal::Array(elems) => {
                let alen = elems.len() as u64;
                let e = match end {
                    Some(ee) => {
                        super::const_to_i128(&self.eval_const(ee)?).unwrap_or(alen as i128) as u64
                    }
                    None => alen,
                };
                if s > e || e > alen {
                    return self.err(expr.loc, "constant slice out of bounds");
                }
                Ok(ConstVal::Slice {
                    base: SliceBase::Inline(elems),
                    start: s,
                    len: e - s,
                    cap: alen - s,
                })
            }
            ConstVal::Slice {
                base,
                start: prev_start,
                len: prev_len,
                cap: prev_cap,
            } => {
                let e = match end {
                    Some(ee) => super::const_to_i128(&self.eval_const(ee)?)
                        .unwrap_or(prev_len as i128) as u64,
                    None => prev_len,
                };
                if s > e || e > prev_len {
                    return self.err(expr.loc, "constant slice out of bounds");
                }
                Ok(ConstVal::Slice {
                    base,
                    start: prev_start + s,
                    len: e - s,
                    cap: prev_cap - s,
                })
            }
            _ => self.err(expr.loc, "cannot slice non-constant value at compile time"),
        }
    }

    fn try_eval_static_lvalue_addr(&mut self, operand: &HirExpr) -> Option<(SymId, u64)> {
        match &operand.kind {
            HirExprKind::GlobalRef(sym) => Some((*sym, 0)),
            HirExprKind::Field {
                obj,
                offset,
                auto_deref: false,
            }
            | HirExprKind::TupleIndex {
                obj,
                offset,
                auto_deref: false,
            } => {
                let (sym, base) = self.try_eval_static_lvalue_addr(obj)?;
                Some((sym, base + *offset))
            }
            HirExprKind::Index { obj, index, .. } => {
                let (sym, base) = self.try_eval_static_lvalue_addr(obj)?;
                let idx = super::const_to_i128(&self.eval_const(index).ok()?)?;
                let esz = self.types.size_of(operand.ty);
                Some((sym, base + (idx as u64) * esz))
            }
            _ => None,
        }
    }

    fn eval_const_len(&mut self, expr: &HirExpr, inner: &HirExpr) -> HareResult<ConstVal> {
        let d = self.types.dealias(inner.ty);
        if let TyKind::Array {
            kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
            ..
        } = self.types.get(d).kind
        {
            return Ok(ConstVal::Uint(n));
        }
        if let Ok(v) = self.eval_const(inner) {
            match v {
                ConstVal::Str(b) => return Ok(ConstVal::Uint(b.len() as u64)),
                ConstVal::Slice { len, .. } => return Ok(ConstVal::Uint(len)),
                ConstVal::Array(elems) => return Ok(ConstVal::Uint(elems.len() as u64)),
                _ => {}
            }
        }
        self.err(expr.loc, "len() cannot be evaluated at compile time")
    }

    pub(crate) fn wrap_int(&self, v: i128, ty: TypeId) -> ConstVal {
        let d = self.types.enum_storage(ty);
        if matches!(self.types.get(d).kind, TyKind::IconConst { .. }) {
            return ConstVal::Int(v);
        }
        let sz = self.types.size_of(d);
        if self.types.is_signed(d) {
            let masked = match sz {
                1 => (v as i8) as i128,
                2 => (v as i16) as i128,
                4 => (v as i32) as i128,
                _ => (v as i64) as i128,
            };
            ConstVal::Int(masked)
        } else {
            let masked = match sz {
                1 => (v as u8) as u64,
                2 => (v as u16) as u64,
                4 => (v as u32) as u64,
                _ => v as u64,
            };
            ConstVal::Uint(masked)
        }
    }
}
