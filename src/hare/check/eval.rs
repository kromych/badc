use alloc::boxed::Box;
use alloc::format;
use alloc::vec::Vec;

use super::super::ast::{BinOp, CastKind, Ident, PrimType, UnOp};
use super::super::error::{HareResult, Loc};
use super::super::hir::{
    ConstArray, ConstVal, HirExpr, HirExprKind, SliceBase, SymId, SymKind, Symbol,
};
use super::super::types::{ArrayKind, TagSelect, TyKind, TypeId};
use super::Checker;

const MAX_CONST_ARRAY_ELEMS: u64 = 1_048_576;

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
                {
                    if n > MAX_CONST_ARRAY_ELEMS {
                        return self.err(expr.loc, "constant array exceeds maximum size");
                    }
                    return Ok(ConstVal::Array(ConstArray::filled(vals, n)));
                }
                Ok(ConstVal::Array(ConstArray::new(vals)))
            }
            HirExprKind::TupleLit(items) => {
                let mut out = Vec::with_capacity(items.len());
                for (off, e) in items {
                    out.push((*off, e.ty, self.eval_const(e)?));
                }
                Ok(ConstVal::Tuple(out))
            }
            HirExprKind::StructLit { fields, .. } => self.eval_struct_lit(expr.ty, fields),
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
                let v = self.eval_const(obj)?;
                self.extract_const_field(&v, obj.ty, *offset, expr.ty, expr.loc)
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
                    ConstVal::Array(arr) => {
                        let Some(el) = u64::try_from(i).ok().and_then(|u| arr.get(u)) else {
                            return self.err(expr.loc, "constant array index out of bounds");
                        };
                        Ok(el.clone())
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
                ConstVal::Int(n) => {
                    let Some(neg) = n.checked_neg() else {
                        return self.err(expr.loc, "integer negation overflow in constant");
                    };
                    Ok(self.wrap_int(neg, expr.ty))
                }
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
            HirExprKind::GlobalRef(sym) => {
                if matches!(
                    self.symbols[sym.0 as usize].kind,
                    SymKind::Global {
                        threadlocal: true,
                        ..
                    }
                ) {
                    return self.err(
                        operand.loc,
                        "cannot take compile-time address of @threadlocal variable",
                    );
                }
                Ok(ConstVal::Addr {
                    sym: *sym,
                    offset: 0,
                })
            }
            HirExprKind::FuncRef(sym) => Ok(ConstVal::Addr {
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
                ConstVal::Addr { sym, offset: base } => {
                    let Some(delta) = i64::try_from(*offset).ok() else {
                        return self.err(operand.loc, "constant address offset overflow");
                    };
                    let Some(total) = base.checked_add(delta) else {
                        return self.err(operand.loc, "constant address offset overflow");
                    };
                    Ok(ConstVal::Addr { sym, offset: total })
                }
                _ => self.err(operand.loc, "not a constant address"),
            },
            HirExprKind::Index { obj, index, .. } => {
                let base = self.eval_addr_of(obj)?;
                let idx_val = self.eval_const(index)?;
                let Some(idx) = super::const_to_i128(&idx_val) else {
                    return self.err(index.loc, "constant index must be an integer");
                };
                let Some(idx64) = i64::try_from(idx).ok() else {
                    return self.err(operand.loc, "constant address offset overflow");
                };
                let Some(esz) = i64::try_from(self.types.size_of(operand.ty)).ok() else {
                    return self.err(operand.loc, "constant address offset overflow");
                };
                let Some(delta) = idx64.checked_mul(esz) else {
                    return self.err(operand.loc, "constant address offset overflow");
                };
                match base {
                    ConstVal::Addr { sym, offset } => {
                        let Some(total) = offset.checked_add(delta) else {
                            return self.err(operand.loc, "constant address offset overflow");
                        };
                        Ok(ConstVal::Addr { sym, offset: total })
                    }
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
                        owner_fn: None,
                        scope: None,
                        artificial: true,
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
        // Pointer equality is not a constant expression in Hare.
        if matches!(&lv, ConstVal::Null | ConstVal::Addr { .. })
            || matches!(&rv, ConstVal::Null | ConstVal::Addr { .. })
        {
            return self.err(expr.loc, "cannot compare pointers at compile time");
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
            BinOp::Div | BinOp::Mod => {
                let is_div = op == BinOp::Div;
                if b == 0 {
                    return self.err(
                        expr.loc,
                        if is_div {
                            "division by zero in constant expression"
                        } else {
                            "modulo by zero in constant expression"
                        },
                    );
                }
                if signed && b == -1 && self.types.int_bounds(lhs.ty).is_some_and(|(lo, _)| a == lo)
                {
                    return self.err(
                        expr.loc,
                        if is_div {
                            "signed division overflow in constant expression"
                        } else {
                            "signed modulo overflow in constant expression"
                        },
                    );
                }
                let is_iconst = matches!(
                    self.types.get(self.types.dealias(lhs.ty)).kind,
                    TyKind::IconConst { .. }
                );
                let res = if signed || is_iconst {
                    let opt = if is_div {
                        a.checked_div(b)
                    } else {
                        a.checked_rem(b)
                    };
                    let Some(v) = opt else {
                        return self.err(expr.loc, "integer division overflow in constant");
                    };
                    v
                } else {
                    let bu = b as u64;
                    if bu == 0 {
                        return self.err(expr.loc, "division by zero in constant expression");
                    }
                    let au = a as u64;
                    (if is_div { au / bu } else { au % bu }) as i128
                };
                Ok(self.wrap_int(res, expr.ty))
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
        if matches!(v, ConstVal::Undefined) {
            return Ok(v);
        }
        if let TyKind::Tagged(members) = &self.types.get(self.types.dealias(target)).kind {
            // The checker converts a value stored in a tagged union to its member.
            if members.contains(&value.ty) {
                return Ok(ConstVal::Tagged {
                    tag: value.ty,
                    val: Box::new(v),
                });
            }
            if !matches!(v, ConstVal::Tagged { .. }) {
                return self.internal_err(expr.loc, "tagged union constant without its member");
            }
            if self.types.tagged_subset_compat(target, value.ty) {
                return Ok(v);
            }
            return self.err(
                expr.loc,
                "cannot narrow tagged union with ':' at compile time",
            );
        }
        if let ConstVal::Tagged { .. } = v {
            return self.err(
                expr.loc,
                "cannot cast from tagged union at compile time; use 'as'",
            );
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
        if let TyKind::Array {
            elem: to_elem,
            kind: ArrayKind::Bounded(tn),
        } = self.types.get(td).kind
            && let ConstVal::Array(arr) = v
        {
            let len = arr.len;
            let mut elems = arr.elems;
            let from_elem = match self.types.get(self.types.dealias(from_ty)).kind {
                TyKind::Array { elem, .. } => elem,
                _ => to_elem,
            };
            if from_elem != to_elem {
                let mut casted = Vec::with_capacity(elems.len());
                for el in elems {
                    casted.push(self.cast_const_val(el, from_elem, to_elem, loc)?);
                }
                elems = casted;
            }
            if tn > MAX_CONST_ARRAY_ELEMS && len < tn {
                return self.err(loc, "constant array exceeds maximum size");
            }
            return Ok(ConstVal::Array(ConstArray::filled(elems, tn.max(len))));
        }
        if matches!(self.types.get(td).kind, TyKind::Slice(_)) {
            match v {
                ConstVal::Array(arr) => {
                    let len = arr.len;
                    return Ok(ConstVal::Slice {
                        base: SliceBase::Inline(arr.into_vec()),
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
            let mask = if self.types.ptr_size() == 4 {
                u64::from(u32::MAX)
            } else {
                u64::MAX
            };
            return match v {
                ConstVal::Null | ConstVal::Addr { .. } => Ok(v),
                ConstVal::Int(n) => Ok(ConstVal::Uint((n as u64) & mask)),
                ConstVal::Uint(n) => Ok(ConstVal::Uint(n & mask)),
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
        // A flexible type's constant converts again when the type settles.
        if self.types.is_flexible(td) || self.types.dealias(from_ty) == td {
            return Ok(v);
        }
        let (f, t) = (
            self.types.format_type(from_ty),
            self.types.format_type(to_ty),
        );
        self.internal_err(loc, format!("constant cast from '{f}' to '{t}'"))
    }

    /// The value of type `target` that the constant `v` of tagged type
    /// `tagged` holds, by the selection the run-time test and assertion take
    /// (`emit_tag_matches`, `extract_tagged_value`); `None` when `v` holds
    /// another member.
    fn const_tag_select(
        &self,
        tagged: TypeId,
        v: &ConstVal,
        target: TypeId,
        loc: super::super::error::Loc,
    ) -> HareResult<Option<ConstVal>> {
        let ConstVal::Tagged { tag, val } = v else {
            return self.internal_err(loc, "tagged constant without a tag");
        };
        if let Some(wanted) = self.types.union_case_members(tagged, target) {
            return Ok(const_holding(v, &wanted).cloned());
        }
        let Some(sel) = self.types.tagged_case_select(tagged, target) else {
            return self.internal_err(loc, "type test selects no member");
        };
        match sel {
            // A selected member is the target up to aliases and the error flag.
            TagSelect::Member(m) if *tag == m => Ok(Some((**val).clone())),
            TagSelect::Subset(ms) if ms.contains(tag) => Ok(Some(v.clone())),
            TagSelect::Within(m) if *tag == m => self.const_tag_select(m, val, target, loc),
            _ => Ok(None),
        }
    }

    fn eval_type_test(
        &mut self,
        expr: &HirExpr,
        value: &HirExpr,
        target: TypeId,
    ) -> HareResult<ConstVal> {
        let v = self.eval_const(value)?;
        if !matches!(v, ConstVal::Tagged { .. }) {
            return self.err(expr.loc, "cannot evaluate 'is' at compile time");
        }
        let held = self.const_tag_select(value.ty, &v, target, expr.loc)?;
        Ok(ConstVal::Bool(held.is_some()))
    }

    fn eval_type_assert(
        &mut self,
        expr: &HirExpr,
        value: &HirExpr,
        target: TypeId,
    ) -> HareResult<ConstVal> {
        let v = self.eval_const(value)?;
        if !matches!(v, ConstVal::Tagged { .. }) {
            return self.err(expr.loc, "cannot evaluate 'as' at compile time");
        }
        match self.const_tag_select(value.ty, &v, target, expr.loc)? {
            Some(held) => Ok(held),
            None => self.err(expr.loc, "constant type assertion failed"),
        }
    }

    fn eval_struct_lit(&mut self, ty: TypeId, fields: &[(u64, HirExpr)]) -> HareResult<ConstVal> {
        let is_union = matches!(
            self.types.get(self.types.dealias(ty)).kind,
            TyKind::Union { .. }
        );
        let mut ranges: Vec<(u64, u64)> = Vec::new();
        let mut out = Vec::with_capacity(fields.len());
        for (off, e) in fields {
            if is_union {
                let end = off.saturating_add(self.types.size_of(e.ty).max(1));
                if ranges.iter().any(|&(s, t)| *off < t && s < end) {
                    return self.err(e.loc, "overlapping fields in union initializer");
                }
                ranges.push((*off, end));
            }
            out.push((*off, e.ty, self.eval_const(e)?));
        }
        out.sort_by_key(|(off, _, _)| *off);
        Ok(ConstVal::Struct(out))
    }

    fn extract_const_field(
        &self,
        val: &ConstVal,
        obj_ty: TypeId,
        offset: u64,
        field_ty: TypeId,
        loc: super::super::error::Loc,
    ) -> HareResult<ConstVal> {
        if !matches!(val, ConstVal::Struct(_) | ConstVal::Tuple(_)) {
            return self.err(loc, "cannot read field of non-aggregate constant");
        }
        if let Some(found) = self.find_const_field(val, offset, field_ty) {
            return Ok(found);
        }
        // A field the constant does not hold, a union member other than the
        // one initialized or one `...` left zero, reads the stored bytes.
        let size = self.types.size_of(field_ty);
        if size <= MAX_CONST_ARRAY_ELEMS {
            let mut img = alloc::vec![0u8; size as usize];
            if self.const_image(obj_ty, val, 0, offset, &mut img)
                && let Some(v) = self.const_from_image(field_ty, &img)
            {
                return Ok(v);
            }
        }
        let t = self.types.format_type(field_ty);
        self.err(loc, format!("cannot reinterpret constant bytes as '{t}'"))
    }

    /// Writes the bytes of `cv`, a constant of type `ty` at `off`, that fall
    /// in `img`, the window at `lo`. False when such a byte belongs to an
    /// address, which is known only once linked.
    fn const_image(&self, ty: TypeId, cv: &ConstVal, off: u64, lo: u64, img: &mut [u8]) -> bool {
        let size = self.types.size_of(ty);
        let hi = lo + img.len() as u64;
        if size == super::super::types::SIZE_UNDEFINED || off >= hi || off + size <= lo {
            return true;
        }
        let mut put = |at: u64, bytes: &[u8]| {
            for (i, b) in bytes.iter().enumerate() {
                if let Some(slot) = (at + i as u64)
                    .checked_sub(lo)
                    .and_then(|k| img.get_mut(k as usize))
                {
                    *slot = *b;
                }
            }
        };
        if let Some((bytes, n)) = cv.scalar_bytes(&self.types, ty) {
            put(off, &bytes[..n]);
            return true;
        }
        match (&self.types.get(self.types.dealias(ty)).kind, cv) {
            (_, ConstVal::Struct(fields) | ConstVal::Tuple(fields)) => fields
                .iter()
                .all(|(foff, fty, fv)| self.const_image(*fty, fv, off + foff, lo, img)),
            (TyKind::Array { elem, .. }, ConstVal::Array(arr)) => {
                let esz = self.types.size_of(*elem).max(1);
                let first = lo.saturating_sub(off) / esz;
                let end = (hi - off).div_ceil(esz).min(arr.len);
                (first..end).all(|i| {
                    arr.get(i)
                        .is_none_or(|el| self.const_image(*elem, el, off + i * esz, lo, img))
                })
            }
            (_, ConstVal::Tagged { tag, val }) => {
                put(off, &self.types.hash_of(*tag).to_le_bytes());
                let poff = self.types.tagged_payload_offset(*tag);
                self.const_image(*tag, val, off + poff, lo, img)
            }
            (_, ConstVal::Str(b)) => b.is_empty(),
            (_, ConstVal::Void | ConstVal::Done | ConstVal::Nomem | ConstVal::Undefined) => true,
            _ => false,
        }
    }

    /// The constant of type `ty` whose representation is `img`.
    fn const_from_image(&self, ty: TypeId, img: &[u8]) -> Option<ConstVal> {
        if let Some(v) = ConstVal::from_scalar_bytes(&self.types, ty, img) {
            return Some(v);
        }
        let part = |off: u64, fty: TypeId| {
            let end = off.checked_add(self.types.size_of(fty))?;
            self.const_from_image(fty, img.get(off as usize..end as usize)?)
        };
        match &self.types.get(self.types.dealias(ty)).kind {
            TyKind::Array {
                elem,
                kind: ArrayKind::Bounded(n),
            } => {
                let esz = self.types.size_of(*elem);
                let elems = (0..*n)
                    .map(|i| part(i * esz, *elem))
                    .collect::<Option<Vec<_>>>()?;
                Some(ConstVal::Array(ConstArray::new(elems)))
            }
            TyKind::Struct { fields, .. } => Some(ConstVal::Struct(
                fields
                    .iter()
                    .map(|f| Some((f.offset, f.ty, part(f.offset, f.ty)?)))
                    .collect::<Option<Vec<_>>>()?,
            )),
            TyKind::Tuple(elems) => Some(ConstVal::Tuple(
                elems
                    .iter()
                    .map(|e| Some((e.offset, e.ty, part(e.offset, e.ty)?)))
                    .collect::<Option<Vec<_>>>()?,
            )),
            TyKind::Prim(PrimType::Str) | TyKind::Slice(_) | TyKind::Union { .. }
                if img.iter().all(|b| *b == 0) =>
            {
                self.default_const_val(ty, Loc::default()).ok()
            }
            _ => None,
        }
    }

    fn find_const_field(&self, val: &ConstVal, offset: u64, field_ty: TypeId) -> Option<ConstVal> {
        let fields = match val {
            ConstVal::Struct(f) | ConstVal::Tuple(f) => f,
            _ => return None,
        };
        let want_d = self.types.dealias(field_ty);
        for (off, fty, fv) in fields {
            if *off == offset && self.types.dealias(*fty) == want_d {
                return Some(fv.clone());
            }
            let fsz = self.types.size_of(*fty);
            if *off <= offset
                && fsz != super::super::types::SIZE_UNDEFINED
                && offset < off.saturating_add(fsz)
                && let Some(inner) = self.find_const_field(fv, offset - *off, field_ty)
            {
                return Some(inner);
            }
        }
        None
    }

    fn default_const_val(&self, ty: TypeId, loc: super::super::error::Loc) -> HareResult<ConstVal> {
        let d = self.types.dealias(ty);
        match &self.types.get(d).kind {
            TyKind::Prim(p) => Ok(match p {
                super::super::ast::PrimType::Bool => ConstVal::Bool(false),
                super::super::ast::PrimType::F32 | super::super::ast::PrimType::F64 => {
                    ConstVal::Float(0.0)
                }
                super::super::ast::PrimType::Rune => ConstVal::Rune(0),
                super::super::ast::PrimType::Str => ConstVal::Str(Vec::new()),
                super::super::ast::PrimType::Void => ConstVal::Void,
                super::super::ast::PrimType::Done => ConstVal::Done,
                super::super::ast::PrimType::Nomem => ConstVal::Nomem,
                super::super::ast::PrimType::Null => ConstVal::Null,
                _ if self.types.is_signed(d) => ConstVal::Int(0),
                _ => ConstVal::Uint(0),
            }),
            TyKind::Enum { storage, .. } => self.default_const_val(*storage, loc),
            TyKind::Pointer { .. } => Ok(ConstVal::Null),
            TyKind::Slice(_) => Ok(ConstVal::Slice {
                base: SliceBase::Inline(Vec::new()),
                start: 0,
                len: 0,
                cap: 0,
            }),
            TyKind::Array {
                elem,
                kind: ArrayKind::Bounded(n),
            } => {
                if *n > MAX_CONST_ARRAY_ELEMS {
                    return self.err(loc, "constant array exceeds maximum size");
                }
                let def_el = self.default_const_val(*elem, loc)?;
                Ok(ConstVal::Array(ConstArray::filled(alloc::vec![def_el], *n)))
            }
            TyKind::Tuple(elems) => {
                let mut out = Vec::with_capacity(elems.len());
                for e in elems {
                    out.push((e.offset, e.ty, self.default_const_val(e.ty, loc)?));
                }
                Ok(ConstVal::Tuple(out))
            }
            TyKind::Struct { .. } | TyKind::Union { .. } => Ok(ConstVal::Struct(Vec::new())),
            _ => Ok(ConstVal::Int(0)),
        }
    }

    fn eval_const_slice_end(
        &mut self,
        s: u64,
        end: Option<&HirExpr>,
        limit: u64,
        loc: super::super::error::Loc,
    ) -> HareResult<u64> {
        let e = match end {
            Some(ee) => {
                let cv = self.eval_const(ee)?;
                let Some(n) = super::const_to_i128(&cv).and_then(|v| u64::try_from(v).ok()) else {
                    return self.err(loc, "constant slice out of bounds");
                };
                n
            }
            None => limit,
        };
        if s > e || e > limit {
            return self.err(loc, "constant slice out of bounds");
        }
        Ok(e)
    }

    fn eval_const_slice(
        &mut self,
        expr: &HirExpr,
        obj: &HirExpr,
        start: Option<&HirExpr>,
        end: Option<&HirExpr>,
    ) -> HareResult<ConstVal> {
        let s = match start {
            Some(e) => {
                let cv = self.eval_const(e)?;
                let Some(n) = super::const_to_i128(&cv).and_then(|v| u64::try_from(v).ok()) else {
                    return self.err(expr.loc, "constant slice out of bounds");
                };
                n
            }
            None => 0,
        };
        let obj_ty = self.types.dealias(obj.ty);
        if let TyKind::Array {
            kind: ArrayKind::Bounded(alen),
            ..
        } = self.types.get(obj_ty).kind
            && let Some(base_addr) = self.try_eval_static_lvalue_addr(obj)
        {
            let e = self.eval_const_slice_end(s, end, alen, expr.loc)?;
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
            ConstVal::Array(arr) => {
                let alen = arr.len;
                let e = self.eval_const_slice_end(s, end, alen, expr.loc)?;
                Ok(ConstVal::Slice {
                    base: SliceBase::Inline(arr.into_vec()),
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
                let e = self.eval_const_slice_end(s, end, prev_len, expr.loc)?;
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
            HirExprKind::GlobalRef(sym) => {
                if matches!(
                    self.symbols[sym.0 as usize].kind,
                    SymKind::Global {
                        threadlocal: true,
                        ..
                    }
                ) {
                    return None;
                }
                Some((*sym, 0))
            }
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
                Some((sym, base.checked_add(*offset)?))
            }
            HirExprKind::Index { obj, index, .. } => {
                let (sym, base) = self.try_eval_static_lvalue_addr(obj)?;
                let idx =
                    u64::try_from(super::const_to_i128(&self.eval_const(index).ok()?)?).ok()?;
                let esz = self.types.size_of(operand.ty);
                if esz == super::super::types::SIZE_UNDEFINED {
                    return None;
                }
                let delta = idx.checked_mul(esz)?;
                Some((sym, base.checked_add(delta)?))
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
                ConstVal::Array(arr) => return Ok(ConstVal::Uint(arr.len)),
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

/// The level of the tagged constant `v` whose tag is one of `wanted`, at any
/// depth, as `for_each_case_member` finds it at run time.
fn const_holding<'v>(v: &'v ConstVal, wanted: &[TypeId]) -> Option<&'v ConstVal> {
    match v {
        ConstVal::Tagged { tag, .. } if wanted.contains(tag) => Some(v),
        ConstVal::Tagged { val, .. } => const_holding(val, wanted),
        _ => None,
    }
}
