//! Compile-time constant evaluation for the C3 frontend.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Analyzer;
use crate::c3c::ast::{BinaryOp, Expr, ExprKind, UnaryOp};
use crate::c3c::types::{ConstVal, TypeId, TypeKind};

impl Analyzer {
    pub(crate) fn resolve_type_or_expr_type(&mut self, expr: &Expr) -> TypeId {
        match &expr.kind {
            ExprKind::TypeProp { ty, prop } if prop == "typeid" => self.resolve_type(ty),
            _ => self.check_expr(expr, None).ty,
        }
    }

    pub(crate) fn eval_const_int(&mut self, expr: &Expr) -> Option<i128> {
        match self.eval_const_expr(expr)? {
            ConstVal::Int(n) => Some(n),
            ConstVal::Uint(n) => Some(n as i128),
            ConstVal::Bool(b) => Some(i128::from(b)),
            _ => None,
        }
    }

    pub(crate) fn eval_const_expr(&mut self, expr: &Expr) -> Option<ConstVal> {
        match &expr.kind {
            ExprKind::IntLit(v, suf) => {
                if matches!(
                    suf,
                    crate::c3c::token::IntSuffix::U8
                        | crate::c3c::token::IntSuffix::U16
                        | crate::c3c::token::IntSuffix::U32
                        | crate::c3c::token::IntSuffix::U64
                        | crate::c3c::token::IntSuffix::U128
                        | crate::c3c::token::IntSuffix::Unsigned
                        | crate::c3c::token::IntSuffix::UnsignedLong
                ) {
                    Some(ConstVal::Uint(*v))
                } else {
                    Some(ConstVal::Int(*v as i128))
                }
            }
            ExprKind::FloatLit(v, _) => Some(ConstVal::Float(*v)),
            ExprKind::BoolLit(b) => Some(ConstVal::Bool(*b)),
            ExprKind::CharLit(v, _) => Some(ConstVal::Int(i128::from(*v))),
            ExprKind::StringLit(b) | ExprKind::BytesLit(b) => Some(ConstVal::String(b.clone())),
            ExprKind::Null => Some(ConstVal::Null),
            ExprKind::Ident(name) => {
                if let Some(cv) = self.generic_const_env.get(name) {
                    return Some(cv.clone());
                }
                if let Some((_, cv)) = self.lookup_const_in_scope(name) {
                    return Some(cv);
                }
                if let Some(fid) = self.lookup_fault_in_scope(name) {
                    return Some(ConstVal::Fault(fid.0));
                }
                None
            }
            ExprKind::Path { segments, .. } => {
                if segments.len() >= 2 {
                    let prefix = segments[..segments.len() - 1].join("::");
                    let leaf = segments.last().unwrap();
                    if let Some((_, cv)) = self.lookup_const_qualified(&prefix, leaf) {
                        return Some(cv);
                    }
                    if let Some(fid) = self.lookup_fault_qualified(&prefix, leaf) {
                        return Some(ConstVal::Fault(fid.0));
                    }
                }
                None
            }
            ExprKind::TypeProp { ty, prop } => {
                let tid = self.resolve_type(ty);
                self.eval_type_prop_const(tid, prop)
            }
            ExprKind::CtSizeof(inner) => {
                let tid = self.resolve_type_or_expr_type(inner);
                Some(ConstVal::Uint(u128::from(self.types.size_of(tid))))
            }
            ExprKind::CtAlignof(inner) => {
                let tid = self.resolve_type_or_expr_type(inner);
                Some(ConstVal::Uint(u128::from(self.types.align_of(tid))))
            }
            ExprKind::CtDefined(inner) => Some(ConstVal::Bool(self.eval_is_defined(inner))),
            ExprKind::CtStringify(inner) => {
                let text = format!("{:?}", inner.kind);
                Some(ConstVal::String(text.into_bytes()))
            }
            ExprKind::CtNameof(inner) => {
                let text = match &inner.kind {
                    ExprKind::Ident(s) => s.clone(),
                    ExprKind::Path { segments, .. } => segments.join("::"),
                    _ => String::from("<expr>"),
                };
                Some(ConstVal::String(text.into_bytes()))
            }
            ExprKind::Unary { op, expr: sub } => {
                let v = self.eval_const_expr(sub)?;
                match (op, v) {
                    (UnaryOp::Neg, ConstVal::Int(n)) => Some(ConstVal::Int(n.wrapping_neg())),
                    (UnaryOp::Neg, ConstVal::Uint(n)) => {
                        Some(ConstVal::Int((n as i128).wrapping_neg()))
                    }
                    (UnaryOp::Neg, ConstVal::Float(f)) => Some(ConstVal::Float(-f)),
                    (UnaryOp::Pos, v) => Some(v),
                    (UnaryOp::BitNot, ConstVal::Int(n)) => Some(ConstVal::Int(!n)),
                    (UnaryOp::BitNot, ConstVal::Uint(n)) => Some(ConstVal::Uint(!n)),
                    (UnaryOp::LogNot, v) => Some(ConstVal::Bool(!super::const_is_truthy(&v))),
                    _ => None,
                }
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let lv = self.eval_const_expr(lhs)?;
                let rv = self.eval_const_expr(rhs)?;
                eval_const_binop(*op, lv, rv)
            }
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let cv = self.eval_const_expr(cond)?;
                if super::const_is_truthy(&cv) {
                    self.eval_const_expr(then_expr)
                } else {
                    self.eval_const_expr(else_expr)
                }
            }
            ExprKind::Cast { ty, expr: sub } => {
                let target = self.resolve_type(ty);
                let v = self.eval_const_expr(sub)?;
                self.cast_const_val(v, target)
            }
            _ => None,
        }
    }

    pub(crate) fn eval_type_prop_const(&self, tid: TypeId, prop: &str) -> Option<ConstVal> {
        match prop {
            "sizeof" => Some(ConstVal::Uint(u128::from(self.types.size_of(tid)))),
            "alignof" => Some(ConstVal::Uint(u128::from(self.types.align_of(tid)))),
            "typeid" => Some(ConstVal::Typeid(u64::from(tid.0) + 1)),
            "elements" => match &self.types.get(tid).kind {
                TypeKind::Enum(e) => Some(ConstVal::Uint(e.variants.len() as u128)),
                TypeKind::Array { len, .. } | TypeKind::Vector { len, .. } => {
                    Some(ConstVal::Uint(u128::from(*len)))
                }
                _ => None,
            },
            "min" => self.type_min_val(tid),
            "max" => self.type_max_val(tid),
            _ => {
                if let TypeKind::Enum(e) = &self.types.get(tid).kind {
                    for v in &e.variants {
                        if v.name == prop {
                            return Some(ConstVal::Int(v.value));
                        }
                    }
                }
                None
            }
        }
    }

    fn type_min_val(&self, tid: TypeId) -> Option<ConstVal> {
        match self.types.get(self.types.underlying_repr(tid)).kind {
            TypeKind::Int {
                bits,
                signed: false,
            } => {
                let _ = bits;
                Some(ConstVal::Uint(0))
            }
            TypeKind::Int { bits, signed: true } => {
                let min = if bits == 128 {
                    i128::MIN
                } else {
                    -(1i128 << (bits - 1))
                };
                Some(ConstVal::Int(min))
            }
            TypeKind::Float { bits: 32 } => Some(ConstVal::Float(f64::from(f32::MIN))),
            TypeKind::Float { bits: 64 } => Some(ConstVal::Float(f64::MIN)),
            _ => None,
        }
    }

    fn type_max_val(&self, tid: TypeId) -> Option<ConstVal> {
        match self.types.get(self.types.underlying_repr(tid)).kind {
            TypeKind::Int {
                bits,
                signed: false,
            } => {
                let max = if bits == 128 {
                    u128::MAX
                } else {
                    (1u128 << bits) - 1
                };
                Some(ConstVal::Uint(max))
            }
            TypeKind::Int { bits, signed: true } => {
                let max = if bits == 128 {
                    i128::MAX
                } else {
                    (1i128 << (bits - 1)) - 1
                };
                Some(ConstVal::Int(max))
            }
            TypeKind::Float { bits: 32 } => Some(ConstVal::Float(f64::from(f32::MAX))),
            TypeKind::Float { bits: 64 } => Some(ConstVal::Float(f64::MAX)),
            _ => None,
        }
    }

    fn eval_is_defined(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Ident(n) => {
                self.lookup_const_in_scope(n).is_some()
                    || self.lookup_type_in_scope(n).is_some()
                    || self.lookup_fn_in_scope(n).is_some()
                    || self.lookup_global_in_scope(n).is_some()
                    || self.lookup_fault_in_scope(n).is_some()
            }
            _ => false,
        }
    }

    fn cast_const_val(&self, v: ConstVal, target: TypeId) -> Option<ConstVal> {
        let ut = self.types.underlying_repr(target);
        match self.types.get(ut).kind {
            TypeKind::Bool => Some(ConstVal::Bool(super::const_is_truthy(&v))),
            TypeKind::Int { bits, signed } => {
                let raw: u128 = match v {
                    ConstVal::Int(n) => n as u128,
                    ConstVal::Uint(n) => n,
                    ConstVal::Float(f) => f as i128 as u128,
                    ConstVal::Bool(b) => u128::from(b),
                    _ => return None,
                };
                let masked = if bits == 128 {
                    raw
                } else {
                    raw & ((1u128 << bits) - 1)
                };
                if signed {
                    let sign_bit = 1u128 << (bits - 1);
                    let signed_val = if (masked & sign_bit) != 0 && bits < 128 {
                        (masked | !((1u128 << bits) - 1)) as i128
                    } else {
                        masked as i128
                    };
                    Some(ConstVal::Int(signed_val))
                } else {
                    Some(ConstVal::Uint(masked))
                }
            }
            TypeKind::Float { .. } => {
                let f = match v {
                    ConstVal::Int(n) => n as f64,
                    ConstVal::Uint(n) => n as f64,
                    ConstVal::Float(f) => f,
                    ConstVal::Bool(b) => {
                        if b {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    _ => return None,
                };
                Some(ConstVal::Float(f))
            }
            _ => Some(v),
        }
    }

    pub(crate) fn const_default_type(&self, v: &ConstVal) -> TypeId {
        match v {
            ConstVal::Int(n) => {
                if *n >= i128::from(i32::MIN) && *n <= i128::from(i32::MAX) {
                    TypeId::INT
                } else if *n >= i128::from(i64::MIN) && *n <= i128::from(i64::MAX) {
                    TypeId::LONG
                } else {
                    TypeId::INT128
                }
            }
            ConstVal::Uint(n) => {
                if *n <= u128::from(u32::MAX) {
                    TypeId::UINT
                } else if *n <= u128::from(u64::MAX) {
                    TypeId::ULONG
                } else {
                    TypeId::UINT128
                }
            }
            ConstVal::Float(_) => TypeId::DOUBLE,
            ConstVal::Bool(_) => TypeId::BOOL,
            ConstVal::String(_) => TypeId::STRING,
            ConstVal::Null => TypeId::VOID_PTR,
            ConstVal::Fault(_) => TypeId::FAULT,
            ConstVal::Typeid(_) => TypeId::TYPEID,
        }
    }

    pub(crate) fn serialize_const_bytes(&self, v: &ConstVal, ty: TypeId) -> Option<Vec<u8>> {
        let ut = self.types.underlying_repr(ty);
        let sz = self.types.size_of(ut) as usize;
        match (self.types.get(ut).kind.clone(), v) {
            (TypeKind::Bool, ConstVal::Bool(b)) => Some(alloc::vec![u8::from(*b)]),
            (TypeKind::Int { .. }, ConstVal::Int(n)) => {
                let le = n.to_le_bytes();
                Some(le[..sz.min(16)].to_vec())
            }
            (TypeKind::Int { .. }, ConstVal::Uint(n)) => {
                let le = n.to_le_bytes();
                Some(le[..sz.min(16)].to_vec())
            }
            (TypeKind::Float { bits: 32 }, ConstVal::Float(f)) => {
                Some((*f as f32).to_le_bytes().to_vec())
            }
            (TypeKind::Float { bits: 64 }, ConstVal::Float(f)) => Some(f.to_le_bytes().to_vec()),
            (TypeKind::Ptr(_), ConstVal::Null) => Some(alloc::vec![0u8; 8]),
            _ => None,
        }
    }

    pub(crate) fn lookup_const_in_scope(&self, name: &str) -> Option<(TypeId, ConstVal)> {
        if let Some(m) = self.modules.get(&self.cur_mod) {
            if let Some(v) = m.consts.get(name) {
                return Some(v.clone());
            }
            for imp in &m.imports {
                if let Some(v) = self.modules.get(imp).and_then(|im| im.consts.get(name)) {
                    return Some(v.clone());
                }
            }
        }
        None
    }

    pub(crate) fn lookup_const_qualified(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<(TypeId, ConstVal)> {
        if let Some(v) = self.modules.get(prefix).and_then(|m| m.consts.get(name)) {
            return Some(v.clone());
        }
        let suffix = format!("::{prefix}");
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(v) = m.consts.get(name)
            {
                return Some(v.clone());
            }
        }
        None
    }

    pub(crate) fn lookup_fault_in_scope(&self, name: &str) -> Option<crate::c3c::hir::FaultId> {
        if let Some(m) = self.modules.get(&self.cur_mod) {
            if let Some(&f) = m.faults.get(name) {
                return Some(f);
            }
            for imp in &m.imports {
                if let Some(&f) = self.modules.get(imp).and_then(|im| im.faults.get(name)) {
                    return Some(f);
                }
            }
        }
        None
    }

    pub(crate) fn lookup_fault_qualified(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<crate::c3c::hir::FaultId> {
        if let Some(&f) = self.modules.get(prefix).and_then(|m| m.faults.get(name)) {
            return Some(f);
        }
        let suffix = format!("::{prefix}");
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(&f) = m.faults.get(name)
            {
                return Some(f);
            }
        }
        None
    }
}

fn eval_const_binop(op: BinaryOp, lv: ConstVal, rv: ConstVal) -> Option<ConstVal> {
    if matches!(op, BinaryOp::LogAnd | BinaryOp::LogOr) {
        let a = super::const_is_truthy(&lv);
        let b = super::const_is_truthy(&rv);
        return Some(ConstVal::Bool(if op == BinaryOp::LogAnd {
            a && b
        } else {
            a || b
        }));
    }
    if let (ConstVal::Float(a), ConstVal::Float(b)) = (&lv, &rv) {
        return Some(match op {
            BinaryOp::Add => ConstVal::Float(a + b),
            BinaryOp::Sub => ConstVal::Float(a - b),
            BinaryOp::Mul => ConstVal::Float(a * b),
            BinaryOp::Div => ConstVal::Float(a / b),
            BinaryOp::Eq => ConstVal::Bool(a == b),
            BinaryOp::Ne => ConstVal::Bool(a != b),
            BinaryOp::Lt => ConstVal::Bool(a < b),
            BinaryOp::Le => ConstVal::Bool(a <= b),
            BinaryOp::Gt => ConstVal::Bool(a > b),
            BinaryOp::Ge => ConstVal::Bool(a >= b),
            _ => return None,
        });
    }
    let a = match lv {
        ConstVal::Int(n) => n,
        ConstVal::Uint(n) => n as i128,
        ConstVal::Bool(b) => i128::from(b),
        _ => return None,
    };
    let b = match rv {
        ConstVal::Int(n) => n,
        ConstVal::Uint(n) => n as i128,
        ConstVal::Bool(b) => i128::from(b),
        _ => return None,
    };
    Some(match op {
        BinaryOp::Add => ConstVal::Int(a.wrapping_add(b)),
        BinaryOp::Sub => ConstVal::Int(a.wrapping_sub(b)),
        BinaryOp::Mul => ConstVal::Int(a.wrapping_mul(b)),
        BinaryOp::Div => {
            if b == 0 {
                return None;
            }
            ConstVal::Int(a.wrapping_div(b))
        }
        BinaryOp::Mod => {
            if b == 0 {
                return None;
            }
            ConstVal::Int(a.wrapping_rem(b))
        }
        BinaryOp::Shl => ConstVal::Int(a.wrapping_shl(b as u32)),
        BinaryOp::Shr => ConstVal::Int(a.wrapping_shr(b as u32)),
        BinaryOp::BitAnd => ConstVal::Int(a & b),
        BinaryOp::BitOr => ConstVal::Int(a | b),
        BinaryOp::BitXor => ConstVal::Int(a ^ b),
        BinaryOp::Eq => ConstVal::Bool(a == b),
        BinaryOp::Ne => ConstVal::Bool(a != b),
        BinaryOp::Lt => ConstVal::Bool(a < b),
        BinaryOp::Le => ConstVal::Bool(a <= b),
        BinaryOp::Gt => ConstVal::Bool(a > b),
        BinaryOp::Ge => ConstVal::Bool(a >= b),
        BinaryOp::LogAnd | BinaryOp::LogOr => unreachable!(),
    })
}
