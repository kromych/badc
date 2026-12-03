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
            ExprKind::CtVaarg(idx_e) => {
                if let Some(idx) = self.eval_const_int(idx_e)
                    && idx >= 0
                    && let Some(frame) = self.macro_va_frames.pop()
                {
                    let res = frame
                        .0
                        .get(idx as usize)
                        .cloned()
                        .map(|arg| self.resolve_type_or_expr_type(&arg))
                        .unwrap_or(TypeId::INT);
                    self.macro_va_frames.push(frame);
                    return res;
                }
                TypeId::INT
            }
            ExprKind::Ident(name) => {
                if let Some(&tid) = self
                    .ct_type_env
                    .get(name)
                    .or_else(|| self.generic_type_env.get(name))
                {
                    return tid;
                }
                if let Some(tid) = self.lookup_type_in_scope(name) {
                    return tid;
                }
                self.check_expr(expr, None).ty
            }
            ExprKind::Path {
                segments,
                generic_args,
            } => {
                if segments.len() == 1 && !generic_args.is_empty() {
                    if let Some((owner_mod, item_name)) =
                        self.find_generic_item_in_scope(&segments[0])
                        && let Some(inst) = self.instantiate_generic_item(
                            &owner_mod,
                            &item_name,
                            generic_args,
                            expr.span,
                        )
                        && let Some(tid) = self
                            .modules
                            .get(&inst)
                            .and_then(|m| m.types.get(&item_name))
                            .copied()
                    {
                        return tid;
                    }
                } else if segments.len() >= 2 {
                    let prefix = segments[..segments.len() - 1].join("::");
                    let leaf = segments.last().unwrap();
                    if !generic_args.is_empty() {
                        if let Some((owner_mod, item_name)) =
                            self.find_generic_item_qualified(&prefix, leaf)
                            && let Some(inst) = self.instantiate_generic_item(
                                &owner_mod,
                                &item_name,
                                generic_args,
                                expr.span,
                            )
                            && let Some(tid) = self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.types.get(&item_name))
                                .copied()
                        {
                            return tid;
                        }
                        if let Some(tmpl) = self.find_generic_template(&prefix)
                            && let Some(inst) =
                                self.instantiate_generic_module(&tmpl, generic_args, expr.span)
                            && let Some(tid) = self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.types.get(leaf))
                                .copied()
                        {
                            return tid;
                        }
                    }
                    if let Some((_, tid)) = self.lookup_type_qualified_with_mod(&prefix, leaf) {
                        return tid;
                    }
                }
                self.check_expr(expr, None).ty
            }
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
                if let Some((super::ScopeBinding::Local(lid), _)) = self.lookup_scope(name)
                    && let Some(cv) = self.local_const_vals.get(&lid)
                {
                    return Some(cv.clone());
                }
                if let Some((_, cv)) = self.lookup_const_in_scope(name) {
                    return Some(cv);
                }
                if let Some(fid) = self.lookup_fault_in_scope(name) {
                    return Some(ConstVal::Fault(fid.0));
                }
                if let Some(&tid) = self
                    .ct_type_env
                    .get(name)
                    .or_else(|| self.generic_type_env.get(name))
                {
                    return Some(ConstVal::Typeid(self.types.stable_typeid(tid)));
                }
                if let Some(tid) = self.lookup_type_in_scope(name) {
                    return Some(ConstVal::Typeid(self.types.stable_typeid(tid)));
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
            ExprKind::InitList(elems) => {
                if elems.iter().any(|el| el.designator.is_some()) {
                    return None;
                }
                let mut vals = Vec::with_capacity(elems.len());
                for el in elems {
                    vals.push(self.eval_const_expr(&el.value)?);
                }
                Some(ConstVal::List(vals))
            }
            ExprKind::Index {
                base,
                index,
                from_end,
            } => {
                let bv = self.eval_const_expr(base)?;
                let idx = self.eval_const_int(index)?;
                if idx < 0 {
                    return None;
                }
                let idx = idx as usize;
                match bv {
                    ConstVal::List(items) => {
                        let i = if *from_end {
                            items.len().checked_sub(idx)?
                        } else {
                            idx
                        };
                        items.get(i).cloned()
                    }
                    ConstVal::String(b) | ConstVal::Bytes(b) => {
                        let i = if *from_end {
                            b.len().checked_sub(idx)?
                        } else {
                            idx
                        };
                        b.get(i).map(|&c| ConstVal::Uint(u128::from(c)))
                    }
                    _ => None,
                }
            }
            ExprKind::Field { base, name } => {
                if matches!(base.kind, ExprKind::CtVasplat(None)) && name == "len" {
                    let n = self
                        .macro_va_frames
                        .last()
                        .map(|(v, _)| v.len() as u128)
                        .unwrap_or(0);
                    return Some(ConstVal::Uint(n));
                }
                if let ExprKind::Call { callee, args, .. } = &base.kind
                    && let ExprKind::Ident(ref cname) = callee.kind
                    && cname == "$reflect"
                    && args.len() == 1
                {
                    return self.eval_reflect_prop(&args[0].value, name);
                }
                if let Some(bv) = self.eval_const_expr(base) {
                    match bv {
                        ConstVal::Typeid(raw) => {
                            let tid = self.find_type_by_stable_id(raw)?;
                            return self.eval_type_prop_const(tid, name);
                        }
                        ConstVal::String(b) | ConstVal::Bytes(b) if name == "len" => {
                            return Some(ConstVal::Uint(b.len() as u128));
                        }
                        ConstVal::List(v) if name == "len" => {
                            return Some(ConstVal::Uint(v.len() as u128));
                        }
                        _ => {}
                    }
                }
                None
            }
            ExprKind::BuiltinCall { name, args } => self.eval_builtin_const(name, args, expr.span),
            ExprKind::Call { callee, args, .. } => {
                if let ExprKind::Ident(ref name) = callee.kind
                    && name == "$reflect"
                    && args.len() == 1
                {
                    let tid = self.resolve_type_or_expr_type(&args[0].value);
                    return Some(ConstVal::Typeid(self.types.stable_typeid(tid)));
                }
                if let ExprKind::Ident(ref name) = callee.kind
                    && name == "bitcast"
                    && args.len() == 2
                {
                    let val = self.eval_const_expr(&args[0].value)?;
                    let target = self.resolve_type_or_expr_type(&args[1].value);
                    return self.eval_const_bitcast(val, target);
                }
                if args.len() == 1
                    && let Some(enum_ty) = self.resolve_enum_from_ordinal_callee(callee)
                    && let Some(ord) = self.eval_const_int(&args[0].value)
                    && ord >= 0
                    && let TypeKind::Enum(ref el) = self.types.get(enum_ty).kind
                    && let Some(v) = el.variants.get(ord as usize)
                {
                    return Some(ConstVal::Int(v.value));
                }
                if self.macro_depth < 32
                    && let Some((mmod, mdecl)) = self.resolve_macro_callee(callee, expr.span)
                {
                    return self.eval_ct_macro_call(&mmod, &mdecl, args);
                }
                None
            }
            _ => None,
        }
    }

    fn eval_ct_macro_call(
        &mut self,
        mmod: &str,
        mdecl: &crate::c3c::ast::MacroDecl,
        args: &[crate::c3c::ast::CallArg],
    ) -> Option<ConstVal> {
        use crate::c3c::ast::{FnBody, MacroParamKind};
        let mut new_vars = Vec::new();
        let mut new_types = Vec::new();
        let mut arg_i = 0usize;
        for mp in &mdecl.params {
            match mp.kind {
                MacroParamKind::CtType => {
                    let a = args.get(arg_i)?;
                    arg_i += 1;
                    let tid = self.resolve_type_or_expr_type(&a.value);
                    new_types.push((mp.name.clone(), tid));
                }
                MacroParamKind::CtValue | MacroParamKind::Normal | MacroParamKind::Expr => {
                    let val = if let Some(a) = args.get(arg_i) {
                        arg_i += 1;
                        self.eval_const_expr(&a.value)?
                    } else {
                        let def = mp.default.as_ref()?;
                        self.eval_const_expr(def)?
                    };
                    new_vars.push((mp.name.clone(), val));
                }
                MacroParamKind::Ref => return None,
            }
        }
        let saved_mod = core::mem::replace(&mut self.cur_mod, String::from(mmod));
        let saved_vars = self.ct_var_env.clone();
        let saved_types = self.ct_type_env.clone();
        self.macro_depth += 1;
        for (k, v) in new_vars {
            self.ct_var_env.insert(k, v);
        }
        for (k, t) in new_types {
            self.ct_type_env.insert(k, t);
        }
        let pushed_va = if mdecl.is_variadic || arg_i < args.len() {
            let va_exprs: Vec<Expr> = args[arg_i..].iter().map(|a| a.value.clone()).collect();
            self.macro_va_frames.push((va_exprs, self.scopes.len()));
            true
        } else {
            false
        };
        let res = match &mdecl.body {
            FnBody::Expr(e) => self.eval_const_expr(e),
            FnBody::Block(stmts, _) => self.eval_ct_stmts(stmts),
        };
        if pushed_va {
            self.macro_va_frames.pop();
        }
        self.macro_depth -= 1;
        self.ct_var_env = saved_vars;
        self.ct_type_env = saved_types;
        self.cur_mod = saved_mod;
        res
    }

    fn eval_ct_stmts(&mut self, stmts: &[crate::c3c::ast::Stmt]) -> Option<ConstVal> {
        use crate::c3c::ast::StmtKind;
        for s in stmts {
            match &s.kind {
                StmtKind::Return(Some(e)) => return self.eval_const_expr(e),
                StmtKind::Block(inner) => {
                    if let Some(v) = self.eval_ct_stmts(inner) {
                        return Some(v);
                    }
                }
                StmtKind::VarDecl(vd) => {
                    if let Some(ref init) = vd.init
                        && let Some(cv) = self.eval_const_expr(init)
                    {
                        self.ct_var_env.insert(vd.name.clone(), cv);
                    }
                }
                StmtKind::CtIf {
                    cond,
                    then_stmts,
                    else_stmts,
                } => {
                    let take_then = self
                        .eval_const_expr(cond)
                        .is_some_and(|v| super::const_is_truthy(&v));
                    let branch = if take_then {
                        then_stmts.as_slice()
                    } else {
                        else_stmts.as_slice()
                    };
                    if let Some(v) = self.eval_ct_stmts(branch) {
                        return Some(v);
                    }
                }
                StmtKind::CtSwitch {
                    expr,
                    cases,
                    default,
                } => {
                    let mut chosen: Option<&[crate::c3c::ast::Stmt]> = None;
                    if let Some(scrut) = expr {
                        if let Some(sv) = self.eval_const_expr(scrut) {
                            for (pats, body) in cases {
                                if pats.iter().any(|p| {
                                    self.eval_const_expr(p)
                                        .is_some_and(|pv| super::const_val_eq(&pv, &sv))
                                }) {
                                    chosen = Some(body);
                                    break;
                                }
                            }
                        }
                    } else {
                        for (pats, body) in cases {
                            if pats.iter().any(|p| {
                                self.eval_const_expr(p)
                                    .is_some_and(|v| super::const_is_truthy(&v))
                            }) {
                                chosen = Some(body);
                                break;
                            }
                        }
                    }
                    if let Some(v) = self.eval_ct_stmts(chosen.unwrap_or(default.as_slice())) {
                        return Some(v);
                    }
                }
                StmtKind::CtFor {
                    init,
                    cond,
                    step,
                    body,
                } => {
                    if let Some(init_s) = init {
                        match &init_s.kind {
                            StmtKind::VarDecl(vd) => {
                                if let Some(ref ie) = vd.init
                                    && let Some(cv) = self.eval_const_expr(ie)
                                {
                                    self.ct_var_env.insert(vd.name.clone(), cv);
                                }
                            }
                            StmtKind::Expr(e) => self.exec_ct_step(e),
                            _ => {}
                        }
                    }
                    for _ in 0..1024 {
                        if let Some(c) = cond
                            && !self
                                .eval_const_expr(c)
                                .is_some_and(|v| super::const_is_truthy(&v))
                        {
                            break;
                        }
                        if let Some(v) = self.eval_ct_stmts(body) {
                            return Some(v);
                        }
                        if let Some(st) = step {
                            self.exec_ct_step(st);
                        }
                    }
                }
                StmtKind::CtForeach {
                    idx_var,
                    val_var,
                    iterable,
                    body,
                } => {
                    let items = self.eval_ct_iterable(iterable);
                    for (i, item) in items.into_iter().enumerate() {
                        if let Some(iv) = idx_var {
                            self.ct_var_env.insert(iv.clone(), ConstVal::Int(i as i128));
                        }
                        self.ct_var_env.insert(val_var.clone(), item);
                        if let Some(v) = self.eval_ct_stmts(body) {
                            return Some(v);
                        }
                    }
                }
                StmtKind::If {
                    cond,
                    then_br,
                    else_br,
                    ..
                } => {
                    if let crate::c3c::ast::IfCond::Expr(ce) = cond
                        && let Some(cv) = self.eval_const_expr(ce)
                    {
                        if super::const_is_truthy(&cv) {
                            if let Some(v) = self.eval_ct_stmts(core::slice::from_ref(then_br)) {
                                return Some(v);
                            }
                        } else if let Some(eb) = else_br
                            && let Some(v) = self.eval_ct_stmts(core::slice::from_ref(eb))
                        {
                            return Some(v);
                        }
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn eval_const_bitcast(&self, val: ConstVal, target: TypeId) -> Option<ConstVal> {
        let ut = self.types.underlying_repr(target);
        match self.types.get(ut).kind {
            TypeKind::Float { bits: 32 } => {
                let bits = match val {
                    ConstVal::Int(n) => n as u32,
                    ConstVal::Uint(n) => n as u32,
                    ConstVal::Float(f) => (f as f32).to_bits(),
                    ConstVal::Bytes(ref b) if b.len() >= 4 => {
                        u32::from_le_bytes([b[0], b[1], b[2], b[3]])
                    }
                    _ => return None,
                };
                Some(ConstVal::Float(f64::from(f32::from_bits(bits))))
            }
            TypeKind::Float { bits: 64 } => {
                let bits = match val {
                    ConstVal::Int(n) => n as u64,
                    ConstVal::Uint(n) => n as u64,
                    ConstVal::Float(f) => f.to_bits(),
                    ConstVal::Bytes(ref b) if b.len() >= 8 => {
                        u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
                    }
                    _ => return None,
                };
                Some(ConstVal::Float(f64::from_bits(bits)))
            }
            TypeKind::Int { bits, signed } => {
                let raw: u128 = match val {
                    ConstVal::Int(n) => n as u128,
                    ConstVal::Uint(n) => n,
                    ConstVal::Bool(b) => u128::from(b),
                    ConstVal::Float(f) => {
                        if bits <= 32 {
                            u128::from((f as f32).to_bits())
                        } else {
                            u128::from(f.to_bits())
                        }
                    }
                    ConstVal::Bytes(ref b) => {
                        let mut acc = 0u128;
                        for (i, &byte) in b.iter().take(16).enumerate() {
                            acc |= u128::from(byte) << (i * 8);
                        }
                        acc
                    }
                    _ => return None,
                };
                let masked = if bits == 128 {
                    raw
                } else {
                    raw & ((1u128 << bits) - 1)
                };
                if signed {
                    let sign_bit = 1u128 << (bits - 1);
                    let sv = if (masked & sign_bit) != 0 && bits < 128 {
                        (masked | !((1u128 << bits) - 1)) as i128
                    } else {
                        masked as i128
                    };
                    Some(ConstVal::Int(sv))
                } else {
                    Some(ConstVal::Uint(masked))
                }
            }
            TypeKind::Bool => Some(ConstVal::Bool(super::const_is_truthy(&val))),
            _ => Some(val),
        }
    }

    pub(crate) fn eval_type_prop_const(&self, tid: TypeId, prop: &str) -> Option<ConstVal> {
        let unw = self.types.unwrap_distinct(tid);
        match prop {
            "sizeof" | "size" => Some(ConstVal::Uint(u128::from(self.types.size_of(tid)))),
            "alignof" | "alignment" => Some(ConstVal::Uint(u128::from(self.types.align_of(tid)))),
            "typeid" => Some(ConstVal::Typeid(self.types.stable_typeid(tid))),
            "inner" => match &self.types.get(tid).kind {
                TypeKind::Distinct { inner, .. }
                | TypeKind::Ptr(inner)
                | TypeKind::Slice(inner)
                | TypeKind::Optional(inner)
                | TypeKind::Array { elem: inner, .. }
                | TypeKind::Vector { elem: inner, .. } => {
                    Some(ConstVal::Typeid(self.types.stable_typeid(*inner)))
                }
                TypeKind::Enum(e) => Some(ConstVal::Typeid(self.types.stable_typeid(e.backing))),
                TypeKind::Bitstruct(b) => {
                    Some(ConstVal::Typeid(self.types.stable_typeid(b.backing)))
                }
                _ => None,
            },
            "elements" | "len" => match &self.types.get(unw).kind {
                TypeKind::Enum(e) => Some(ConstVal::Uint(e.variants.len() as u128)),
                TypeKind::Array { len, .. } | TypeKind::Vector { len, .. } => {
                    Some(ConstVal::Uint(u128::from(*len)))
                }
                _ => None,
            },
            "values" => match &self.types.get(unw).kind {
                TypeKind::Enum(e) => Some(ConstVal::List(
                    e.variants.iter().map(|v| ConstVal::Int(v.value)).collect(),
                )),
                _ => None,
            },
            "names" => match &self.types.get(unw).kind {
                TypeKind::Enum(e) => Some(ConstVal::List(
                    e.variants
                        .iter()
                        .map(|v| ConstVal::String(v.name.as_bytes().to_vec()))
                        .collect(),
                )),
                _ => None,
            },
            "inf" => match self.types.get(self.types.underlying_repr(tid)).kind {
                TypeKind::Float { .. } => Some(ConstVal::Float(f64::INFINITY)),
                _ => None,
            },
            "nan" => match self.types.get(self.types.underlying_repr(tid)).kind {
                TypeKind::Float { .. } => Some(ConstVal::Float(f64::NAN)),
                _ => None,
            },
            "qname" => Some(ConstVal::String(self.types.type_name(tid).into_bytes())),
            "name" => {
                let full = self.types.type_name(tid);
                let short = full.rsplit("::").next().unwrap_or(&full);
                Some(ConstVal::String(short.as_bytes().to_vec()))
            }
            "kind" => Some(ConstVal::Int(self.canonical_type_kind(tid))),
            "is_generic" => Some(ConstVal::Bool(false)),
            "is_ordered" => {
                let ut = self.types.underlying_repr(tid);
                let ordered = matches!(
                    self.types.get(ut).kind,
                    TypeKind::Int { .. }
                        | TypeKind::Float { .. }
                        | TypeKind::Bool
                        | TypeKind::Ptr(_)
                ) || matches!(self.types.get(unw).kind, TypeKind::Enum(_));
                Some(ConstVal::Bool(ordered))
            }
            "has_equals" => {
                let eq = matches!(
                    self.types.get(unw).kind,
                    TypeKind::Int { .. }
                        | TypeKind::Float { .. }
                        | TypeKind::Bool
                        | TypeKind::Ptr(_)
                        | TypeKind::Enum(_)
                        | TypeKind::Slice(_)
                        | TypeKind::Array { .. }
                        | TypeKind::Vector { .. }
                        | TypeKind::Fault
                        | TypeKind::Typeid
                        | TypeKind::Any
                        | TypeKind::FnPtr { .. }
                );
                Some(ConstVal::Bool(eq))
            }
            "min" => self.type_min_val(unw),
            "max" => self.type_max_val(unw),
            _ => {
                if let TypeKind::Enum(e) = &self.types.get(unw).kind {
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

    pub(crate) fn canonical_type_kind(&self, tid: TypeId) -> i128 {
        match &self.types.get(tid).kind {
            TypeKind::Void => 0,
            TypeKind::Bool => 1,
            TypeKind::Int { signed: true, .. } => 2,
            TypeKind::Int { signed: false, .. } => 3,
            TypeKind::Float { .. } => 4,
            TypeKind::Typeid => 5,
            TypeKind::Fault => 6,
            TypeKind::Any => 7,
            TypeKind::Enum(e) => {
                if e.is_constset {
                    9
                } else {
                    8
                }
            }
            TypeKind::Struct(s) => {
                if s.is_union {
                    11
                } else {
                    10
                }
            }
            TypeKind::Bitstruct(_) => 12,
            TypeKind::FnPtr { .. } => 13,
            TypeKind::Optional(_) => 14,
            TypeKind::Array { .. } => 15,
            TypeKind::Slice(_) => 16,
            TypeKind::Vector { .. } => 17,
            TypeKind::Distinct { .. } => 18,
            TypeKind::Ptr(_) => 19,
            TypeKind::Interface(_) => 20,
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
                if *op == AssignOp::Assign
                    && let ExprKind::TypeProp { ty, prop } = &lhs.kind
                    && prop == "typeid"
                    && let crate::c3c::ast::TypeExprKind::Named { path, generic_args } = &ty.kind
                    && generic_args.is_empty()
                    && path.len() == 1
                {
                    let tid = self.resolve_type_or_expr_type(rhs);
                    self.ct_type_env.insert(path[0].clone(), tid);
                    return;
                }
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
            ConstVal::List(_) => TypeId::VOID_PTR,
        }
    }

    pub(crate) fn eval_reflect_prop(&mut self, arg: &Expr, prop: &str) -> Option<ConstVal> {
        match prop {
            "is_const" => {
                let err_mark = self.errors.len();
                let ok = self.eval_const_expr(arg).is_some() && self.errors.len() == err_mark;
                self.errors.truncate(err_mark);
                Some(ConstVal::Bool(ok))
            }
            "is_optional" => {
                let err_mark = self.errors.len();
                let tid = self.resolve_type_or_expr_type(arg);
                self.errors.truncate(err_mark);
                Some(ConstVal::Bool(self.types.is_optional(tid)))
            }
            "qname" | "name" => {
                let err_mark = self.errors.len();
                let tid = self.resolve_type_or_expr_type(arg);
                self.errors.truncate(err_mark);
                self.eval_type_prop_const(tid, prop)
            }
            _ => {
                let err_mark = self.errors.len();
                let tid = self.resolve_type_or_expr_type(arg);
                self.errors.truncate(err_mark);
                let tid = self.types.unwrap_optional(tid);
                self.eval_type_prop_const(tid, prop)
            }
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
                    if let Some(ref des) = elem.designator {
                        let targets = self.resolve_designator_paths(ty, des);
                        if targets.is_empty() {
                            return None;
                        }
                        for (o, fty, bf_opt) in targets {
                            let off = o as usize;
                            let cv = self.eval_const_for_type(&elem.value, fty)?;
                            if let Some(bf) = bf_opt {
                                let raw = const_val_to_u64(&cv)?;
                                let bsz = self.types.size_of(bf.backing) as usize;
                                pack_const_bitfield(&mut buf, off, bf, bsz, raw);
                            } else {
                                let bytes = self.serialize_const_bytes(&cv, fty)?;
                                if off < buf.len() {
                                    let end = (off + bytes.len()).min(buf.len());
                                    buf[off..end].copy_from_slice(&bytes[..end - off]);
                                }
                            }
                        }
                        continue;
                    }
                    let f = s.fields.get(pos)?;
                    pos += 1;
                    let (off, fty, bf_opt) = (f.offset as usize, f.ty, f.bitfield);
                    let cv = self.eval_const_for_type(&elem.value, fty)?;
                    if let Some(bf) = bf_opt {
                        let raw = const_val_to_u64(&cv)?;
                        let bsz = self.types.size_of(bf.backing) as usize;
                        pack_const_bitfield(&mut buf, off, bf, bsz, raw);
                    } else {
                        let bytes = self.serialize_const_bytes(&cv, fty)?;
                        if off < buf.len() {
                            let end = (off + bytes.len()).min(buf.len());
                            buf[off..end].copy_from_slice(&bytes[..end - off]);
                        }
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
                    if let Some(crate::c3c::ast::Designator::IndexRange(lo_e, hi_e)) =
                        &item.designator
                    {
                        let lo = self.eval_const_int(lo_e)? as usize;
                        let hi = self.eval_const_int(hi_e)? as usize;
                        let cv = self.eval_const_for_type(&item.value, ety)?;
                        let bytes = self.serialize_const_bytes(&cv, ety)?;
                        let last = hi.min((len as usize).saturating_sub(1));
                        for i in lo..=last {
                            let off = i * esz;
                            if off < buf.len() {
                                let end = (off + bytes.len()).min(buf.len());
                                buf[off..end].copy_from_slice(&bytes[..end - off]);
                            }
                        }
                        idx = last + 1;
                        continue;
                    }
                    if let Some(crate::c3c::ast::Designator::Index(ie)) = &item.designator {
                        idx = self.eval_const_int(ie)? as usize;
                    }
                    if idx >= len as usize {
                        break;
                    }
                    let cv = self.eval_const_for_type(&item.value, ety)?;
                    let bytes = self.serialize_const_bytes(&cv, ety)?;
                    let off = idx * esz;
                    if off < buf.len() {
                        let end = (off + bytes.len()).min(buf.len());
                        buf[off..end].copy_from_slice(&bytes[..end - off]);
                    }
                    idx += 1;
                }
                Some(buf)
            }
            _ => None,
        }
    }

    /// Resolve a simple, nested, or range initializer designator (`.a.b`, `.data[0]`,
    /// `.c[0..1]`, `[0..2]`, bitstruct field) to all target `(byte_offset, field_type, bitfield)` entries.
    pub(crate) fn resolve_designator_paths(
        &mut self,
        root_ty: TypeId,
        des: &crate::c3c::ast::Designator,
    ) -> Vec<(u64, TypeId, Option<crate::c3c::types::BitFieldInfo>)> {
        use crate::c3c::ast::Designator;
        let parts: &[Designator] = match des {
            Designator::Nested(ps) => ps.as_slice(),
            single => core::slice::from_ref(single),
        };
        let mut states: Vec<(u64, TypeId, Option<crate::c3c::types::BitFieldInfo>)> =
            alloc::vec![(0u64, self.types.unwrap_distinct(root_ty), None)];
        for part in parts {
            let mut next_states = Vec::new();
            for (cur_off, cur_ty, _) in states {
                let cur_ty = self.types.unwrap_distinct(cur_ty);
                match part {
                    Designator::Field(name) => {
                        if let TypeKind::Bitstruct(ref b) = self.types.get(cur_ty).kind {
                            if let Some((_, fty, lo, w)) = b.fields.iter().find(|f| &f.0 == name) {
                                let bf = crate::c3c::types::BitFieldInfo {
                                    backing: b.backing,
                                    bit_lo: *lo,
                                    bit_width: *w,
                                    is_bigendian: b.is_bigendian,
                                };
                                next_states.push((cur_off, *fty, Some(bf)));
                            }
                        } else if let Some((off, fty, bf)) = self.types.lookup_field(cur_ty, name) {
                            next_states.push((cur_off + off, fty, bf));
                        }
                    }
                    Designator::Index(ie) => {
                        if let Some(idx) = self.eval_const_int(ie)
                            && idx >= 0
                            && let TypeKind::Array { elem, .. } | TypeKind::Vector { elem, .. } =
                                self.types.get(cur_ty).kind
                        {
                            let esz = self.types.size_of(elem);
                            next_states.push((cur_off + (idx as u64) * esz, elem, None));
                        }
                    }
                    Designator::IndexRange(lo_e, hi_e) => {
                        if let (Some(lo), Some(hi)) =
                            (self.eval_const_int(lo_e), self.eval_const_int(hi_e))
                            && lo >= 0
                            && hi >= lo
                            && let TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } =
                                self.types.get(cur_ty).kind
                        {
                            let esz = self.types.size_of(elem);
                            let last = (hi as u64).min(len.saturating_sub(1));
                            for i in (lo as u64)..=last {
                                next_states.push((cur_off + i * esz, elem, None));
                                if next_states.len() >= 4096 {
                                    break;
                                }
                            }
                        }
                    }
                    Designator::Nested(_) => {}
                }
            }
            if next_states.is_empty() {
                return Vec::new();
            }
            states = next_states;
        }
        states
    }

    pub(crate) fn lookup_const_in_scope(&self, name: &str) -> Option<(TypeId, ConstVal)> {
        self.lookup_const_in_scope_with_mod(name).map(|(_, v)| v)
    }

    pub(crate) fn lookup_const_in_scope_with_mod(
        &self,
        name: &str,
    ) -> Option<(String, (TypeId, ConstVal))> {
        let mut fallback: Option<(String, (TypeId, ConstVal))> = None;
        let eff_unit = self.eff_unit_idx();
        if let Some(m) = self.modules.get(&self.cur_mod) {
            if let Some(v) = m.local_consts.get(&(eff_unit, String::from(name))) {
                return Some((self.cur_mod.clone(), v.clone()));
            }
            if let Some(v) = m.consts.get(name) {
                if self.is_item_accessible(&self.cur_mod, name) {
                    return Some((self.cur_mod.clone(), v.clone()));
                }
                fallback = Some((self.cur_mod.clone(), v.clone()));
            }
            if let Some((alias_path, alias_gargs)) = m.fn_aliases.get(name)
                && alias_gargs.is_empty()
            {
                if alias_path.len() == 1 {
                    if alias_path[0] != name
                        && let Some(res) = self.lookup_const_in_scope_with_mod(&alias_path[0])
                    {
                        return Some(res);
                    }
                } else {
                    let p = alias_path[..alias_path.len() - 1].join("::");
                    if let Some(res) =
                        self.lookup_const_qualified_with_mod(&p, alias_path.last().unwrap())
                    {
                        return Some(res);
                    }
                }
            }
            for imp in &m.imports {
                if let Some(im) = self.modules.get(imp) {
                    if let Some(v) = im.consts.get(name) {
                        if self.is_item_accessible(imp, name) {
                            return Some((imp.clone(), v.clone()));
                        }
                        if fallback.is_none() {
                            fallback = Some((imp.clone(), v.clone()));
                        }
                    } else if let Some((alias_path, alias_gargs)) = im.fn_aliases.get(name)
                        && alias_gargs.is_empty()
                        && self.is_item_accessible(imp, name)
                    {
                        if alias_path.len() == 1 {
                            if let Some(v) = im.consts.get(&alias_path[0]) {
                                return Some((imp.clone(), v.clone()));
                            }
                        } else {
                            let p = alias_path[..alias_path.len() - 1].join("::");
                            if let Some(res) =
                                self.lookup_const_qualified_with_mod(&p, alias_path.last().unwrap())
                            {
                                return Some(res);
                            }
                        }
                    }
                }
            }
        }
        fallback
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
        let mut fallback: Option<(String, (TypeId, ConstVal))> = None;
        if let Some(cur) = self.modules.get(&self.cur_mod) {
            for imp in &cur.imports {
                if imp.ends_with(&suffix)
                    && let Some(v) = self.modules.get(imp).and_then(|m| m.consts.get(name))
                {
                    if self.is_item_accessible(imp, name) {
                        return Some((imp.clone(), v.clone()));
                    }
                    if fallback.is_none() {
                        fallback = Some((imp.clone(), v.clone()));
                    }
                }
            }
        }
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(v) = m.consts.get(name)
            {
                if self.is_item_accessible(mname, name) {
                    return Some((mname.clone(), v.clone()));
                }
                if fallback.is_none() {
                    fallback = Some((mname.clone(), v.clone()));
                }
            }
        }
        fallback
    }

    pub(crate) fn lookup_fault_in_scope(&self, name: &str) -> Option<crate::c3c::hir::FaultId> {
        let mut fallback = None;
        if let Some(m) = self.modules.get(&self.cur_mod) {
            if let Some(&f) = m.faults.get(name) {
                if self.is_item_accessible(&self.cur_mod, name) {
                    return Some(f);
                }
                fallback = Some(f);
            }
            for imp in &m.imports {
                if let Some(&f) = self.modules.get(imp).and_then(|im| im.faults.get(name)) {
                    if self.is_item_accessible(imp, name) {
                        return Some(f);
                    }
                    if fallback.is_none() {
                        fallback = Some(f);
                    }
                }
            }
        }
        fallback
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
        let mut fallback = None;
        if let Some(cur) = self.modules.get(&self.cur_mod) {
            for imp in &cur.imports {
                if imp.ends_with(&suffix)
                    && let Some(&f) = self.modules.get(imp).and_then(|m| m.faults.get(name))
                {
                    if self.is_item_accessible(imp, name) {
                        return Some(f);
                    }
                    if fallback.is_none() {
                        fallback = Some(f);
                    }
                }
            }
        }
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(&f) = m.faults.get(name)
            {
                if self.is_item_accessible(mname, name) {
                    return Some(f);
                }
                if fallback.is_none() {
                    fallback = Some(f);
                }
            }
        }
        fallback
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
    if op == BinaryOp::CtConcat {
        match (lv, rv) {
            (ConstVal::List(mut a), ConstVal::List(b)) => {
                a.extend(b);
                return Some(ConstVal::List(a));
            }
            (ConstVal::List(mut a), other) => {
                a.push(other);
                return Some(ConstVal::List(a));
            }
            (other, ConstVal::List(mut b)) => {
                b.insert(0, other);
                return Some(ConstVal::List(b));
            }
            (ConstVal::String(mut a), ConstVal::String(b)) => {
                a.extend_from_slice(&b);
                return Some(ConstVal::String(a));
            }
            (ConstVal::Bytes(mut a), ConstVal::Bytes(b)) => {
                a.extend_from_slice(&b);
                return Some(ConstVal::Bytes(a));
            }
            _ => return None,
        }
    }
    if let (ConstVal::String(a), ConstVal::String(b)) = (&lv, &rv) {
        return match op {
            BinaryOp::Eq => Some(ConstVal::Bool(a == b)),
            BinaryOp::Ne => Some(ConstVal::Bool(a != b)),
            _ => None,
        };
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
