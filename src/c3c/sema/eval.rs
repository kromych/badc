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

    pub(crate) fn eval_feature_expr(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Ident(name) => self.features.contains(name),
            ExprKind::Unary {
                op: UnaryOp::LogNot,
                expr: sub,
            } => !self.eval_feature_expr(sub),
            ExprKind::Binary { op, lhs, rhs } => match op {
                BinaryOp::BitAnd | BinaryOp::LogAnd | BinaryOp::CtAnd => {
                    self.eval_feature_expr(lhs) && self.eval_feature_expr(rhs)
                }
                BinaryOp::BitOr | BinaryOp::LogOr | BinaryOp::CtOr => {
                    self.eval_feature_expr(lhs) || self.eval_feature_expr(rhs)
                }
                _ => false,
            },
            _ => false,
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
                if let Some(cv) = self.ct_var_env.get(name) {
                    return Some(cv.clone());
                }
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
            ExprKind::CtDefined(inner) => Some(ConstVal::Bool(
                inner.iter().all(|e| self.eval_is_defined(e)),
            )),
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
            ExprKind::CtFeature(feat_e) => Some(ConstVal::Bool(self.eval_feature_expr(feat_e))),
            ExprKind::CtEmbed(path_e) => {
                if let Some(ConstVal::String(bytes)) = self.eval_const_expr(path_e)
                    && let Ok(path) = core::str::from_utf8(&bytes)
                    && let Some(data) = self.embedded_files.get(path)
                {
                    return Some(ConstVal::Bytes(data.clone()));
                }
                None
            }
            ExprKind::CtVacount => {
                let n = self
                    .macro_va_frames
                    .last()
                    .map(|(v, _)| v.len() as i128)
                    .unwrap_or(0);
                Some(ConstVal::Int(n))
            }
            ExprKind::CtVaarg(idx_e) => {
                let idx = self.eval_const_int(idx_e)? as usize;
                let frame = self.macro_va_frames.pop()?;
                let res = frame
                    .0
                    .get(idx)
                    .cloned()
                    .and_then(|arg| self.eval_const_expr(&arg));
                self.macro_va_frames.push(frame);
                res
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
                // Short-circuit compile-time `&&&` and `|||` without evaluating `rhs`.
                if matches!(op, BinaryOp::CtAnd | BinaryOp::CtOr) {
                    let lv = self.eval_const_expr(lhs)?;
                    let lt = super::const_is_truthy(&lv);
                    if *op == BinaryOp::CtAnd && !lt {
                        return Some(ConstVal::Bool(false));
                    }
                    if *op == BinaryOp::CtOr && lt {
                        return Some(ConstVal::Bool(true));
                    }
                    let rv = self.eval_const_expr(rhs)?;
                    return Some(ConstVal::Bool(super::const_is_truthy(&rv)));
                }
                let lv = self.eval_const_expr(lhs)?;
                let rv = self.eval_const_expr(rhs)?;
                eval_const_binop(*op, lv, rv)
            }
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            }
            | ExprKind::CtTernary {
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
            "typeid" => Some(ConstVal::Typeid(self.types.stable_typeid(tid))),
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
                self.ct_var_env.contains_key(n)
                    || self.lookup_scope(n).is_some()
                    || self.lookup_const_in_scope(n).is_some()
                    || self.lookup_type_in_scope(n).is_some()
                    || self.lookup_fn_in_scope(n).is_some()
                    || self.lookup_global_in_scope(n).is_some()
                    || self.lookup_fault_in_scope(n).is_some()
            }
            _ => false,
        }
    }

    pub(crate) fn eval_ct_iterable(&mut self, expr: &Expr) -> Vec<ConstVal> {
        match &expr.kind {
            ExprKind::InitList(elems) => elems
                .iter()
                .filter_map(|e| self.eval_const_expr(&e.value))
                .collect(),
            ExprKind::VectorLit(elems) => elems
                .iter()
                .filter_map(|e| self.eval_const_expr(e))
                .collect(),
            ExprKind::StringLit(bytes) | ExprKind::BytesLit(bytes) => bytes
                .iter()
                .map(|&b| ConstVal::Int(i128::from(b)))
                .collect(),
            ExprKind::TypeProp { ty, prop } => {
                let tid = self.resolve_type(ty);
                if let TypeKind::Enum(el) = self.types.get(tid).kind.clone() {
                    if prop == "values" {
                        return el.variants.iter().map(|v| ConstVal::Int(v.value)).collect();
                    }
                    if prop == "names" {
                        return el
                            .variants
                            .iter()
                            .map(|v| ConstVal::String(v.name.as_bytes().to_vec()))
                            .collect();
                    }
                }
                Vec::new()
            }
            _ => match self.eval_const_expr(expr) {
                Some(ConstVal::String(bytes)) | Some(ConstVal::Bytes(bytes)) => bytes
                    .into_iter()
                    .map(|b| ConstVal::Int(i128::from(b)))
                    .collect(),
                _ => Vec::new(),
            },
        }
    }

    pub(crate) fn exec_ct_step(&mut self, expr: &Expr) {
        use crate::c3c::ast::AssignOp;
        match &expr.kind {
            ExprKind::Unary { op, expr: sub } => {
                if let ExprKind::Ident(name) = &sub.kind
                    && let Some(cur) = self.ct_var_env.get(name).cloned()
                {
                    let delta: i128 = match op {
                        UnaryOp::PreInc | UnaryOp::PostInc => 1,
                        UnaryOp::PreDec | UnaryOp::PostDec => -1,
                        _ => return,
                    };
                    let next = match cur {
                        ConstVal::Int(n) => ConstVal::Int(n.wrapping_add(delta)),
                        ConstVal::Uint(n) => {
                            ConstVal::Uint((n as i128).wrapping_add(delta) as u128)
                        }
                        _ => return,
                    };
                    self.ct_var_env.insert(name.clone(), next);
                }
            }
            ExprKind::Assign { op, lhs, rhs } => {
                if let ExprKind::Ident(name) = &lhs.kind
                    && let Some(rv) = self.eval_const_expr(rhs)
                {
                    if *op == AssignOp::Assign {
                        self.ct_var_env.insert(name.clone(), rv);
                    } else if let Some(lv) = self.ct_var_env.get(name).cloned() {
                        let bin = match op {
                            AssignOp::AddAssign => BinaryOp::Add,
                            AssignOp::SubAssign => BinaryOp::Sub,
                            AssignOp::MulAssign => BinaryOp::Mul,
                            AssignOp::DivAssign => BinaryOp::Div,
                            AssignOp::ModAssign => BinaryOp::Mod,
                            AssignOp::ShlAssign => BinaryOp::Shl,
                            AssignOp::ShrAssign => BinaryOp::Shr,
                            AssignOp::BitAndAssign => BinaryOp::BitAnd,
                            AssignOp::BitOrAssign => BinaryOp::BitOr,
                            AssignOp::BitXorAssign => BinaryOp::BitXor,
                            AssignOp::CtConcatEq => BinaryOp::CtConcat,
                            AssignOp::Assign => unreachable!(),
                        };
                        if let Some(nv) = eval_const_binop(bin, lv, rv) {
                            self.ct_var_env.insert(name.clone(), nv);
                        }
                    }
                }
            }
            _ => {}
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
            ConstVal::String(_) | ConstVal::Bytes(_) => TypeId::STRING,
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
            (_, ConstVal::Bytes(b)) => {
                let mut out = alloc::vec![0u8; sz];
                let n = b.len().min(sz);
                out[..n].copy_from_slice(&b[..n]);
                Some(out)
            }
            _ => None,
        }
    }

    /// Evaluate a constant expression into packed bytes for an aggregate type
    /// (struct, union, array, vector) or scalar `ConstVal` for enum associated
    /// values and static initializers.
    pub(crate) fn eval_const_for_type(&mut self, expr: &Expr, ty: TypeId) -> Option<ConstVal> {
        let ut = self.types.unwrap_distinct(ty);
        match &expr.kind {
            ExprKind::TypedInit { elems, .. } | ExprKind::InitList(elems) => {
                self.eval_const_init_bytes(elems, ut).map(ConstVal::Bytes)
            }
            ExprKind::VectorLit(elems) => {
                let init_elems: Vec<crate::c3c::ast::InitElem> = elems
                    .iter()
                    .map(|e| crate::c3c::ast::InitElem {
                        designator: None,
                        is_splat: false,
                        value: e.clone(),
                        span: e.span,
                    })
                    .collect();
                self.eval_const_init_bytes(&init_elems, ut)
                    .map(ConstVal::Bytes)
            }
            _ => self.eval_const_expr(expr),
        }
    }

    fn eval_const_init_bytes(
        &mut self,
        elems: &[crate::c3c::ast::InitElem],
        ty: TypeId,
    ) -> Option<Vec<u8>> {
        let sz = self.types.size_of(ty) as usize;
        let mut buf = alloc::vec![0u8; sz];
        match self.types.get(ty).kind.clone() {
            TypeKind::Struct(s) => {
                let mut pos = 0usize;
                for elem in elems {
                    if elem.is_splat {
                        let cv = self.eval_const_for_type(&elem.value, ty)?;
                        let bytes = self.serialize_const_bytes(&cv, ty)?;
                        let end = bytes.len().min(buf.len());
                        buf[..end].copy_from_slice(&bytes[..end]);
                        continue;
                    }
                    let (off, fty, bf_opt) = if let Some(ref des) = elem.designator {
                        let (o, ft, bf) = self.resolve_designator_path(ty, des)?;
                        (o as usize, ft, bf)
                    } else {
                        let f = s.fields.get(pos)?;
                        pos += 1;
                        (f.offset as usize, f.ty, f.bitfield)
                    };
                    let cv = self.eval_const_for_type(&elem.value, fty)?;
                    if let Some(bf) = bf_opt {
                        let raw = const_val_to_u64(&cv)?;
                        let bsz = self.types.size_of(bf.backing) as usize;
                        pack_const_bitfield(&mut buf, off, bf, bsz, raw);
                    } else {
                        let bytes = self.serialize_const_bytes(&cv, fty)?;
                        let end = (off + bytes.len()).min(buf.len());
                        buf[off..end].copy_from_slice(&bytes[..end - off]);
                    }
                }
                Some(buf)
            }
            TypeKind::Bitstruct(b) => {
                let bsz = self.types.size_of(b.backing) as usize;
                let mut pos = 0usize;
                for elem in elems {
                    if elem.is_splat {
                        let cv = self.eval_const_for_type(&elem.value, ty)?;
                        let bytes = self.serialize_const_bytes(&cv, ty)?;
                        let end = bytes.len().min(buf.len());
                        buf[..end].copy_from_slice(&bytes[..end]);
                        continue;
                    }
                    let (fty, lo, width) = match &elem.designator {
                        Some(crate::c3c::ast::Designator::Field(name)) => {
                            let (_, ft, lo, w) = b.fields.iter().find(|f| &f.0 == name)?;
                            (*ft, *lo, *w)
                        }
                        _ => {
                            let (_, ft, lo, w) = b.fields.get(pos)?;
                            pos += 1;
                            (*ft, *lo, *w)
                        }
                    };
                    let cv = self.eval_const_for_type(&elem.value, fty)?;
                    let raw = const_val_to_u64(&cv)?;
                    let bf = crate::c3c::types::BitFieldInfo {
                        backing: b.backing,
                        bit_lo: lo,
                        bit_width: width,
                        is_bigendian: b.is_bigendian,
                    };
                    pack_const_bitfield(&mut buf, 0, bf, bsz, raw);
                }
                Some(buf)
            }
            TypeKind::Array { elem: ety, len } | TypeKind::Vector { elem: ety, len } => {
                let esz = self.types.size_of(ety) as usize;
                let mut idx = 0usize;
                for item in elems {
                    if let Some(crate::c3c::ast::Designator::Index(ie)) = &item.designator {
                        idx = self.eval_const_int(ie)? as usize;
                    }
                    if idx >= len as usize {
                        break;
                    }
                    let cv = self.eval_const_for_type(&item.value, ety)?;
                    let bytes = self.serialize_const_bytes(&cv, ety)?;
                    let off = idx * esz;
                    let end = (off + bytes.len()).min(buf.len());
                    buf[off..end].copy_from_slice(&bytes[..end - off]);
                    idx += 1;
                }
                Some(buf)
            }
            _ => None,
        }
    }

    /// Resolve a simple or nested initializer designator (`.a.b`, `.data[0]`, bitstruct field)
    /// to `(byte_offset, field_type, optional_bitfield_info)`.
    pub(crate) fn resolve_designator_path(
        &mut self,
        root_ty: TypeId,
        des: &crate::c3c::ast::Designator,
    ) -> Option<(u64, TypeId, Option<crate::c3c::types::BitFieldInfo>)> {
        use crate::c3c::ast::Designator;
        let parts: &[Designator] = match des {
            Designator::Nested(ps) => ps.as_slice(),
            single => core::slice::from_ref(single),
        };
        let mut cur_ty = self.types.unwrap_distinct(root_ty);
        let mut cur_off: u64 = 0;
        let mut cur_bf: Option<crate::c3c::types::BitFieldInfo> = None;
        for part in parts {
            cur_ty = self.types.unwrap_distinct(cur_ty);
            match part {
                Designator::Field(name) => {
                    if let TypeKind::Bitstruct(ref b) = self.types.get(cur_ty).kind {
                        let (_, fty, lo, w) = b.fields.iter().find(|f| &f.0 == name)?;
                        cur_bf = Some(crate::c3c::types::BitFieldInfo {
                            backing: b.backing,
                            bit_lo: *lo,
                            bit_width: *w,
                            is_bigendian: b.is_bigendian,
                        });
                        cur_ty = *fty;
                    } else if let Some((off, fty, bf)) = self.types.lookup_field(cur_ty, name) {
                        cur_off += off;
                        cur_ty = fty;
                        cur_bf = bf;
                    } else {
                        return None;
                    }
                }
                Designator::Index(ie) => {
                    let idx = self.eval_const_int(ie)? as u64;
                    let elem = match self.types.get(cur_ty).kind {
                        TypeKind::Array { elem, .. } | TypeKind::Vector { elem, .. } => elem,
                        _ => return None,
                    };
                    let esz = self.types.size_of(elem);
                    cur_off += idx * esz;
                    cur_ty = elem;
                    cur_bf = None;
                }
                _ => return None,
            }
        }
        Some((cur_off, cur_ty, cur_bf))
    }

    pub(crate) fn lookup_const_in_scope(&self, name: &str) -> Option<(TypeId, ConstVal)> {
        self.lookup_const_in_scope_with_mod(name).map(|(_, v)| v)
    }

    pub(crate) fn lookup_const_in_scope_with_mod(
        &self,
        name: &str,
    ) -> Option<(String, (TypeId, ConstVal))> {
        if let Some(m) = self.modules.get(&self.cur_mod) {
            if let Some(v) = m.consts.get(name) {
                return Some((self.cur_mod.clone(), v.clone()));
            }
            for imp in &m.imports {
                if let Some(v) = self.modules.get(imp).and_then(|im| im.consts.get(name)) {
                    return Some((imp.clone(), v.clone()));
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
        self.lookup_const_qualified_with_mod(prefix, name)
            .map(|(_, v)| v)
    }

    pub(crate) fn lookup_const_qualified_with_mod(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<(String, (TypeId, ConstVal))> {
        if let Some(v) = self.modules.get(prefix).and_then(|m| m.consts.get(name)) {
            return Some((String::from(prefix), v.clone()));
        }
        let suffix = format!("::{prefix}");
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(v) = m.consts.get(name)
            {
                return Some((mname.clone(), v.clone()));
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
    if let (ConstVal::Typeid(a), ConstVal::Typeid(b)) = (&lv, &rv) {
        return match op {
            BinaryOp::Eq => Some(ConstVal::Bool(a == b)),
            BinaryOp::Ne => Some(ConstVal::Bool(a != b)),
            _ => None,
        };
    }
    if let (ConstVal::String(a), ConstVal::String(b)) = (&lv, &rv) {
        return match op {
            BinaryOp::CtConcat => {
                let mut out = a.clone();
                out.extend_from_slice(b);
                Some(ConstVal::String(out))
            }
            BinaryOp::Eq => Some(ConstVal::Bool(a == b)),
            BinaryOp::Ne => Some(ConstVal::Bool(a != b)),
            _ => None,
        };
    }
    if let (ConstVal::Bytes(a), ConstVal::Bytes(b)) = (&lv, &rv)
        && op == BinaryOp::CtConcat
    {
        let mut out = a.clone();
        out.extend_from_slice(b);
        return Some(ConstVal::Bytes(out));
    }
    if let (ConstVal::Fault(a), ConstVal::Fault(b)) = (&lv, &rv) {
        return match op {
            BinaryOp::Eq => Some(ConstVal::Bool(a == b)),
            BinaryOp::Ne => Some(ConstVal::Bool(a != b)),
            _ => None,
        };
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
        BinaryOp::CtConcat | BinaryOp::CtAnd | BinaryOp::CtOr => return None,
        BinaryOp::LogAnd | BinaryOp::LogOr => unreachable!(),
    })
}

fn const_val_to_u64(cv: &ConstVal) -> Option<u64> {
    match cv {
        ConstVal::Int(n) => Some(*n as u64),
        ConstVal::Uint(n) => Some(*n as u64),
        ConstVal::Bool(b) => Some(u64::from(*b)),
        _ => None,
    }
}

fn pack_const_bitfield(
    buf: &mut [u8],
    base_off: usize,
    bf: crate::c3c::types::BitFieldInfo,
    total_bytes: usize,
    val: u64,
) {
    if bf.bit_width == 0 || total_bytes == 0 {
        return;
    }
    let lo = bf.bit_lo;
    let width = bf.bit_width.min(64);
    let hi = lo + width;
    let start_byte = (lo / 8) as usize;
    let end_byte = ((hi - 1) / 8) as usize;
    for logical_byte in start_byte..=end_byte {
        if logical_byte >= total_bytes {
            break;
        }
        let mem_byte = if bf.is_bigendian {
            total_bytes - 1 - logical_byte
        } else {
            logical_byte
        };
        let dst = base_off + mem_byte;
        if dst >= buf.len() {
            continue;
        }
        let byte_lo = (logical_byte as u32) * 8;
        let seg_lo = lo.max(byte_lo);
        let seg_hi = hi.min(byte_lo + 8);
        let seg_w = seg_hi - seg_lo;
        let in_byte_sh = seg_lo - byte_lo;
        let in_val_sh = seg_lo - lo;
        let seg_mask = ((1u64 << seg_w) - 1) as u8;
        let part = ((val >> in_val_sh) as u8) & seg_mask;
        let clear = !(seg_mask << in_byte_sh);
        buf[dst] = (buf[dst] & clear) | (part << in_byte_sh);
    }
}
