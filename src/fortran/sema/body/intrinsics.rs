//! Intrinsic function argument binding, inquiry folding, and HIR lowering.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::hir::*;
use crate::fortran::span::Span;
use crate::fortran::types::*;

use super::super::const_eval::{
    boz_arg, boz_to_const, eval_const_expr, eval_const_intrinsic, eval_type_inquiry,
    parse_max_min_kw,
};
use super::super::intrinsics::{IntrinsicFnSpec, boz_arg_slots, kind_arg_category};
use super::ProcAnalyzer;
use super::call::{base_types_compatible, char_const_lens_match};
use super::expr::{
    combine_array_shapes, expr_has_paren_in_designator, hir_expr_has_vector_subscript,
    hir_expr_is_lvalue_designator, is_moldless_null_intrinsic,
};
use crate::fortran::kinds::Kinds;

/// An intrinsic function reference with its arguments bound and lowered, and the facts its
/// result type is derived from.
struct IntrinsicCall<'r> {
    name: &'r str,
    ispec: IntrinsicFnSpec,
    raw_args: &'r [CallArg],
    span: Span,
    hargs: Vec<Option<HirExpr>>,
    arg0_ty: Option<FType>,
    arg1_ty: Option<FType>,
    arg2_ty: Option<FType>,
    /// The kind the KIND argument selects.
    result_kind: Option<u8>,
    /// Conformable shape of the array arguments of an elemental reference.
    elem_array: Option<ArrayType>,
}

impl<'a, 'h, 'hv> ProcAnalyzer<'a, 'h, 'hv> {
    /// The arguments bound to `keywords` and lowered; a BOZ literal constant where `name`
    /// takes one is left INTEGER(8) and listed in `boz` for `convert_boz_args`.
    pub(super) fn bind_intrinsic_args(
        &mut self,
        raw_args: &[CallArg],
        keywords: &[&str],
        kind: IntrinsicFnKind,
        name: &str,
        span: Span,
        boz: &mut Vec<(usize, u64)>,
    ) -> Vec<Option<HirExpr>> {
        if matches!(kind, IntrinsicFnKind::Max | IntrinsicFnKind::Min) {
            let mut out = Vec::with_capacity(raw_args.len());
            let mut seen_kw = false;
            let mut pos = 1usize;
            let mut seen_indices: BTreeSet<usize> = BTreeSet::new();
            let mut had_arg_err = false;
            for a in raw_args {
                let CallArg::Value { keyword, expr } = a else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("invalid argument in `{name}`"),
                    ));
                    had_arg_err = true;
                    continue;
                };
                if let Some(kw) = keyword {
                    seen_kw = true;
                    match parse_max_min_kw(kw) {
                        Some(idx) => {
                            if !seen_indices.insert(idx) {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!("duplicate keyword argument `{kw}` in `{name}`"),
                                ));
                                had_arg_err = true;
                            }
                        }
                        None => {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                format!("unknown keyword argument `{kw}` in `{name}`"),
                            ));
                            had_arg_err = true;
                        }
                    }
                } else if seen_kw {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        expr.span,
                        format!("positional argument after keyword argument in `{name}`"),
                    ));
                    had_arg_err = true;
                } else {
                    if !seen_indices.insert(pos) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!("duplicate argument in `{name}`"),
                        ));
                        had_arg_err = true;
                    }
                    pos += 1;
                }
                out.push(Some(self.lower_expr(expr)));
            }
            if raw_args.len() < 2 {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("`{name}` requires at least 2 arguments"),
                ));
            } else if !had_arg_err && (!seen_indices.contains(&1) || !seen_indices.contains(&2)) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("`{name}` requires both A1 and A2 arguments"),
                ));
            }
            return out;
        }
        let rewritten: Vec<CallArg>;
        let eff_args = if kind == IntrinsicFnKind::Allocated
            && raw_args
                .iter()
                .any(|a| matches!(a, CallArg::Value { keyword: Some(kw), .. } if kw == "scalar"))
        {
            rewritten = raw_args
                .iter()
                .map(|a| match a {
                    CallArg::Value {
                        keyword: Some(kw),
                        expr,
                    } if kw == "scalar" => CallArg::Value {
                        keyword: Some(String::from("array")),
                        expr: expr.clone(),
                    },
                    other => other.clone(),
                })
                .collect();
            &rewritten
        } else {
            raw_args
        };
        let raw_slots = self.bind_raw_keyword_args(eff_args, keywords, name, span);
        let boz_slots = boz_arg_slots(name);
        let mut out = Vec::with_capacity(raw_slots.len());
        for (slot, opt) in raw_slots.into_iter().enumerate() {
            out.push(opt.map(|e| match boz_arg(e) {
                Some(bits) if slot < boz_slots => {
                    boz.push((slot, bits));
                    HirExpr::new(
                        FType::scalar(BaseType::INT8),
                        HirExprKind::Const(ConstVal::Int(bits as i64, 8)),
                        e.span,
                    )
                }
                _ => self.lower_expr(e),
            }));
        }
        out
    }

    /// Replaces each BOZ argument in `hargs` by its value converted to the type its context
    /// gives (F2018 16.3.3; 16.9, CMPLX, DBLE, IAND, INT, and REAL).
    fn convert_boz_args(
        &mut self,
        name: &str,
        ispec: IntrinsicFnSpec,
        result_kind: Option<u8>,
        span: Span,
        hargs: &mut [Option<HirExpr>],
        boz: &[(usize, u64)],
    ) {
        use IntrinsicFnKind::*;
        let kinds = self.ctx.opts.kinds;
        let target = match ispec.kind {
            Int => BaseType::Integer(result_kind.unwrap_or(kinds.int)),
            Real => BaseType::Real(result_kind.unwrap_or(kinds.real)),
            Dble => BaseType::Real(Kinds::DOUBLE),
            Cmplx => match (result_kind, ispec.specific_ret) {
                (Some(k), _) | (None, Some(BaseType::Complex(k))) => BaseType::Real(k),
                _ => BaseType::Real(kinds.real),
            },
            _ if boz.len() > 1 => {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("the arguments of `{name}` cannot both be BOZ literal constants"),
                ));
                return;
            }
            _ => match hargs.get(1 - boz[0].0).and_then(|o| o.as_ref()) {
                Some(other) if other.ty.base.is_integer() => other.ty.base,
                _ => BaseType::Integer(kinds.int),
            },
        };
        for &(slot, bits) in boz {
            if let Some(Some(e)) = hargs.get_mut(slot)
                && let Some(cv) = boz_to_const(bits, target)
            {
                *e = HirExpr::new(FType::scalar(target), HirExprKind::Const(cv), e.span);
            }
        }
    }

    pub(super) fn eval_inquiry_intrinsic(
        &mut self,
        name: &str,
        args: &[CallArg],
        span: Span,
    ) -> ConstVal {
        if matches!(name, "selected_int_kind" | "selected_real_kind") {
            let env = self.const_env();
            if let Some(cv) = eval_const_intrinsic(name, args, &env) {
                return cv;
            }
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("invalid arguments for inquiry intrinsic `{name}`"),
            ));
            return ConstVal::Int(4, self.ctx.opts.kinds.int);
        }
        if name.starts_with("ieee_support_") {
            if args.is_empty() {
                return ConstVal::Logical(true, self.ctx.opts.kinds.logical());
            }
            let arg_expr = if args.len() == 1 {
                match &args[0] {
                    CallArg::Value {
                        keyword: None,
                        expr,
                    } => Some(expr),
                    CallArg::Value {
                        keyword: Some(kw),
                        expr,
                    } if kw == "x" => Some(expr),
                    _ => None,
                }
            } else {
                None
            };
            let Some(expr) = arg_expr else {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("invalid arguments for inquiry intrinsic `{name}`"),
                ));
                return ConstVal::Logical(false, self.ctx.opts.kinds.logical());
            };
            let he = self.lower_expr(expr);
            if is_moldless_null_intrinsic(&he) || !he.ty.base.is_real() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!("invalid argument type for inquiry intrinsic `{name}`"),
                ));
                return ConstVal::Logical(false, self.ctx.opts.kinds.logical());
            }
            return ConstVal::Logical(true, self.ctx.opts.kinds.logical());
        }
        if name == "new_line" {
            let Some(expr) = (if args.len() == 1 {
                match &args[0] {
                    CallArg::Value {
                        keyword: None,
                        expr,
                    } => Some(expr),
                    CallArg::Value {
                        keyword: Some(kw),
                        expr,
                    } if kw == "a" => Some(expr),
                    _ => None,
                }
            } else {
                None
            }) else {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("inquiry intrinsic `new_line` requires 1 argument (`a`)"),
                ));
                return ConstVal::Char(alloc::vec![b'\n']);
            };
            let he = self.lower_expr(expr);
            if is_moldless_null_intrinsic(&he) || !he.ty.base.is_character() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    String::from("NEW_LINE argument `a` must be of type CHARACTER"),
                ));
            }
            return ConstVal::Char(alloc::vec![b'\n']);
        }
        if name == "compiler_version" || name == "compiler_options" {
            if !args.is_empty() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("intrinsic `{name}` takes no arguments"),
                ));
            }
            return if name == "compiler_version" {
                ConstVal::Char(b"badc Fortran 90".to_vec())
            } else {
                ConstVal::Char(Vec::new())
            };
        }
        let expected_kw = if name == "bit_size" { "i" } else { "x" };
        let Some(expr) = (if args.len() == 1 {
            match &args[0] {
                CallArg::Value {
                    keyword: None,
                    expr,
                } => Some(expr),
                CallArg::Value {
                    keyword: Some(kw),
                    expr,
                } if kw == expected_kw => Some(expr),
                _ => None,
            }
        } else {
            None
        }) else {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("inquiry intrinsic `{name}` requires 1 argument (`{expected_kw}`)"),
            ));
            return ConstVal::Int(4, self.ctx.opts.kinds.int);
        };
        let he = self.lower_expr(expr);
        if is_moldless_null_intrinsic(&he) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                expr.span,
                format!("NULL() without MOLD is not valid in inquiry intrinsic `{name}`"),
            ));
            return ConstVal::Int(4, self.ctx.opts.kinds.int);
        }
        if let Some(cv) = eval_type_inquiry(name, he.ty.base, self.ctx.opts.kinds.int) {
            return cv;
        }
        self.ctx.errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("invalid argument type for inquiry intrinsic `{name}`"),
        ));
        ConstVal::Int(4, self.ctx.opts.kinds.int)
    }

    pub(super) fn lower_intrinsic_fn(
        &mut self,
        name: &str,
        ispec: IntrinsicFnSpec,
        raw_args: &[CallArg],
        span: Span,
    ) -> HirExpr {
        use IntrinsicFnKind::*;
        if ispec.kind == Associated {
            return self.lower_associated_intrinsic(ispec, raw_args, span);
        }
        let mut boz = Vec::new();
        let mut hargs =
            self.bind_intrinsic_args(raw_args, ispec.keywords, ispec.kind, name, span, &mut boz);
        for e in hargs.iter().flatten() {
            self.reject_null_expr(e, &format!("intrinsic `{name}`"));
            if e.ty.base == BaseType::Procedure
                && !matches!(ispec.kind, Associated | Present | Null)
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    e.span,
                    format!("procedure entity is not a valid argument to intrinsic `{name}`"),
                ));
            }
        }
        if !matches!(
            ispec.kind,
            Size | Lbound
                | Ubound
                | Rank
                | StorageSize
                | Len
                | Allocated
                | Associated
                | Present
                | CLoc
                | Null
        ) {
            for e in hargs.iter().flatten() {
                self.reject_assumed_size(e, &format!("intrinsic `{name}`"));
            }
        }

        // Extract optional KIND argument if present (supporting compound constant expressions).
        let kind_idx = ispec.keywords.iter().position(|&k| k == "kind");
        let mut result_kind = None;
        if let Some(ki) = kind_idx
            && let Some(Some(ke)) = hargs.get(ki)
        {
            let value = self.intrinsic_kind_value(ki, &hargs, raw_args);
            let msg = match value {
                Some(v) if ke.ty.is_scalar() && ke.ty.base.is_integer() => {
                    match Kinds::resolve(kind_arg_category(ispec.kind), v) {
                        Ok(k) => {
                            result_kind = Some(k);
                            None
                        }
                        Err(e) => Some(e.to_string()),
                    }
                }
                _ => Some(format!(
                    "`{name}` KIND argument must be a scalar constant INTEGER"
                )),
            };
            if let Some(msg) = msg {
                self.ctx
                    .errors
                    .push(FortranError::new(Phase::Sema, ke.span, msg));
            }
        }

        if !boz.is_empty() {
            self.convert_boz_args(name, ispec, result_kind, span, &mut hargs, &boz);
        }
        let arg0_ty = hargs.first().and_then(|o| o.as_ref()).map(|e| e.ty.clone());
        let arg1_ty = hargs.get(1).and_then(|o| o.as_ref()).map(|e| e.ty.clone());

        let elem_array = if ispec.elemental {
            self.elemental_result_shape(&hargs, kind_idx, span)
        } else {
            None
        };

        let arg2_ty = hargs.get(2).and_then(|o| o.as_ref()).map(|e| e.ty.clone());

        let mut call = IntrinsicCall {
            name,
            ispec,
            raw_args,
            span,
            hargs,
            arg0_ty,
            arg1_ty,
            arg2_ty,
            result_kind,
            elem_array,
        };
        let ret_ty = match ispec.kind {
            Int | Nint | Floor | Ceiling | Real | Dble | Dprod | Cmplx | Aimag | Conjg
            | Logical => self.conversion_intrinsic_ty(&mut call),
            Abs | Max | Min | Mod | Modulo | Sign | Dim | Atan2 | Hypot => {
                self.arithmetic_intrinsic_ty(&mut call)
            }
            Sqrt | Exp | Log | Sin | Cos | Log10 | Tan | Asin | Acos | Atan | Sinh | Cosh
            | Tanh | Aint | Anint | Erf | Erfc | Gamma | LogGamma | Fraction | Rrspacing
            | Spacing | Nearest | Scale | SetExponent | Exponent | IeeeIsNan | IeeeIsFinite
            | IeeeValue => self.real_intrinsic_ty(&mut call),
            Iand | Ior | Ieor | Not | Ishft | Shiftl | Shiftr | Shifta | Ibset | Ibclr | Ishftc
            | Ibits | Btest | Leadz | Trailz | Popcnt => self.bit_intrinsic_ty(&mut call),
            Char | Ichar | Trim | Repeat | Adjustl | Adjustr | Len | LenTrim | Index | Scan
            | Verify | Lge | Lgt | Lle | Llt => self.character_intrinsic_ty(&mut call),
            Shape | Rank | StorageSize | Size | Lbound | Ubound => {
                self.inquiry_intrinsic_ty(&mut call)
            }
            Sum | Product | Maxval | Minval | Maxloc | Minloc | All | Any | Count | DotProduct
            | Matmul | Transpose => self.reduction_intrinsic_ty(&mut call),
            Merge | Pack | Unpack | Spread => self.construction_intrinsic_ty(&mut call),
            Transfer | Reshape | Cshift | Eoshift => self.reshape_intrinsic_ty(&mut call),
            Allocated | Present | CLoc | CAssociated | Null => {
                self.association_intrinsic_ty(&mut call)
            }
            IsIostatEnd | IsIostatEor | CommandArgumentCount | Etime => {
                self.system_intrinsic_ty(&mut call)
            }
            Associated => unreachable!(),
        };

        HirExpr::new(
            ret_ty,
            HirExprKind::IntrinsicCall {
                kind: ispec.kind,
                args: call.hargs,
            },
            span,
        )
    }

    /// ASSOCIATED(POINTER [, TARGET]) with the POINTER and TARGET compatibility checks.
    fn lower_associated_intrinsic(
        &mut self,
        ispec: IntrinsicFnSpec,
        raw_args: &[CallArg],
        span: Span,
    ) -> HirExpr {
        use IntrinsicFnKind::Associated;
        let raw_slots = self.bind_raw_keyword_args(raw_args, ispec.keywords, "ASSOCIATED", span);
        let ptr_raw = raw_slots.first().and_then(|o| *o);
        let ptr_is_paren = ptr_raw.is_some_and(expr_has_paren_in_designator);
        let ptr_h = ptr_raw.map(|e| self.lower_expr(e));
        let tgt_raw = raw_slots.get(1).and_then(|o| *o);
        let tgt_is_paren = tgt_raw.is_some_and(expr_has_paren_in_designator);
        let tgt_h = tgt_raw.map(|e| {
            if ptr_h
                .as_ref()
                .is_some_and(|p| p.ty.base == BaseType::Procedure)
            {
                self.lower_pointer_rhs(BaseType::Procedure, e)
            } else {
                self.lower_expr(e)
            }
        });
        match ptr_h.as_ref() {
            Some(p) if !ptr_is_paren && self.hir_expr_is_pointer(p) => {
                if let Some(t) = tgt_h.as_ref() {
                    if t.ty.rank() != p.ty.rank() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            t.span,
                            format!(
                                "ASSOCIATED TARGET rank ({}) does not match POINTER rank ({})",
                                t.ty.rank(),
                                p.ty.rank()
                            ),
                        ));
                    }
                    if !base_types_compatible(p.ty.base, t.ty.base, &self.ctx.types)
                        || !char_const_lens_match(p.ty.base, t.ty.base)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            t.span,
                            String::from("incompatible types in ASSOCIATED"),
                        ));
                    }
                    if tgt_is_paren || !self.hir_expr_is_pointer(t) {
                        self.validate_pointer_target(
                            p.ty.base,
                            t,
                            tgt_is_paren,
                            t.span,
                            "ASSOCIATED TARGET",
                        );
                    }
                }
            }
            Some(p) => self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                p.span,
                String::from("ASSOCIATED POINTER argument must have POINTER attribute"),
            )),
            None => self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from("ASSOCIATED requires a POINTER argument"),
            )),
        }
        HirExpr::new(
            FType::scalar(self.default_logical()),
            HirExprKind::IntrinsicCall {
                kind: Associated,
                args: alloc::vec![ptr_h, tgt_h],
            },
            span,
        )
    }

    /// Value of the KIND argument in slot `ki`: its folded constant, else the keyword or
    /// positional argument evaluated as a constant expression.
    fn intrinsic_kind_value(
        &self,
        ki: usize,
        hargs: &[Option<HirExpr>],
        raw_args: &[CallArg],
    ) -> Option<i64> {
        if let Some(Some(HirExpr {
            kind: HirExprKind::Const(ConstVal::Int(k, _)),
            ..
        })) = hargs.get(ki)
        {
            return Some(*k);
        }
        let raw_e = raw_args
            .iter()
            .find_map(|a| match a {
                CallArg::Value {
                    keyword: Some(kw),
                    expr,
                } if kw == "kind" => Some(expr),
                _ => None,
            })
            .or_else(|| {
                let mut pos = 0usize;
                for a in raw_args {
                    if let CallArg::Value {
                        keyword: None,
                        expr,
                    } = a
                    {
                        if pos == ki {
                            return Some(expr);
                        }
                        pos += 1;
                    }
                }
                None
            })?;
        let env = self.const_env();
        eval_const_expr(raw_e, &env)?.as_i64()
    }

    /// Conformable shape of the array arguments of an elemental intrinsic, skipping KIND.
    fn elemental_result_shape(
        &mut self,
        hargs: &[Option<HirExpr>],
        kind_idx: Option<usize>,
        span: Span,
    ) -> Option<ArrayType> {
        let mut acc: Option<ArrayType> = None;
        for (idx, opt) in hargs.iter().enumerate() {
            if kind_idx == Some(idx) {
                continue;
            }
            let Some(e) = opt else {
                continue;
            };
            if let (Some(a), Some(b)) = (acc.as_ref(), e.ty.array.as_ref())
                && a.rank() != b.rank()
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("incompatible array ranks in elemental intrinsic"),
                ));
            }
            acc = combine_array_shapes(acc.as_ref(), e.ty.array.as_ref());
        }
        acc
    }

    /// Result type of the numeric type conversions.
    fn conversion_intrinsic_ty(&mut self, c: &mut IntrinsicCall<'_>) -> FType {
        use IntrinsicFnKind::*;
        let (name, ispec, raw_args, span, result_kind) =
            (c.name, c.ispec, c.raw_args, c.span, c.result_kind);
        match ispec.kind {
            Int | Nint | Floor | Ceiling => {
                let ok = c.arg0_ty.as_ref().is_some_and(|t| {
                    if ispec.kind == Int && !matches!(name, "ifix" | "idint") {
                        t.base.is_numeric()
                    } else {
                        t.base.is_real()
                    }
                });
                if !ok {
                    let expected = if ispec.kind == Int && !matches!(name, "ifix" | "idint") {
                        "numeric"
                    } else {
                        "REAL"
                    };
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a {expected} argument"),
                    ));
                }
                let k = result_kind
                    .or_else(|| {
                        ispec.specific_ret.and_then(|b| match b {
                            BaseType::Integer(k) => Some(k),
                            _ => None,
                        })
                    })
                    .unwrap_or(self.ctx.opts.kinds.int);
                FType {
                    base: BaseType::Integer(k),
                    array: c.elem_array.take(),
                }
            }
            Real => {
                let ok = c.arg0_ty.as_ref().is_some_and(|t| match name {
                    "float" => t.base.is_integer(),
                    "sngl" => t.base.is_real(),
                    _ => t.base.is_numeric(),
                });
                if !ok {
                    let expected = match name {
                        "float" => "an INTEGER",
                        "sngl" => "a REAL",
                        _ => "a numeric",
                    };
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires {expected} argument"),
                    ));
                }
                let k = result_kind
                    .or_else(|| {
                        ispec.specific_ret.and_then(|b| match b {
                            BaseType::Real(k) => Some(k),
                            _ => None,
                        })
                    })
                    .unwrap_or_else(|| match c.arg0_ty.as_ref().map(|t| t.base) {
                        Some(BaseType::Complex(ck)) if raw_args.len() == 1 => ck,
                        _ => self.ctx.opts.kinds.real,
                    });
                FType {
                    base: BaseType::Real(k),
                    array: c.elem_array.take(),
                }
            }
            Dble => {
                let ok = c.arg0_ty.as_ref().is_some_and(|t| {
                    if name == "dfloat" {
                        t.base.is_integer()
                    } else {
                        t.base.is_numeric()
                    }
                });
                if !ok {
                    let expected = if name == "dfloat" {
                        "an INTEGER"
                    } else {
                        "a numeric"
                    };
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires {expected} argument"),
                    ));
                }
                FType {
                    base: BaseType::REAL8,
                    array: c.elem_array.take(),
                }
            }
            Dprod => {
                if !c.arg0_ty.as_ref().is_some_and(|t| t.base.is_real())
                    || !c.arg1_ty.as_ref().is_some_and(|t| t.base.is_real())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("DPROD requires two REAL arguments"),
                    ));
                }
                FType {
                    base: BaseType::REAL8,
                    array: c.elem_array.take(),
                }
            }
            Cmplx => {
                if !c.arg0_ty.as_ref().is_some_and(|t| t.base.is_numeric()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` X argument must be numeric"),
                    ));
                }
                if let Some(y_ty) = c.arg1_ty.as_ref() {
                    if c.arg0_ty.as_ref().is_some_and(|t| t.base.is_complex()) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("`{name}` Y argument is not allowed when X is COMPLEX"),
                        ));
                    } else if !(y_ty.base.is_integer() || y_ty.base.is_real()) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("`{name}` Y argument must be INTEGER or REAL"),
                        ));
                    }
                }
                let k = result_kind
                    .or_else(|| {
                        ispec.specific_ret.and_then(|b| match b {
                            BaseType::Complex(k) => Some(k),
                            _ => None,
                        })
                    })
                    .unwrap_or(self.ctx.opts.kinds.real);
                FType {
                    base: BaseType::Complex(k),
                    array: c.elem_array.take(),
                }
            }
            Aimag => {
                if !c.arg0_ty.as_ref().is_some_and(|t| t.base.is_complex()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a COMPLEX argument"),
                    ));
                }
                let k = match ispec.specific_ret {
                    Some(BaseType::Real(k)) => k,
                    _ => match c.arg0_ty.as_ref().map(|t| t.base) {
                        Some(BaseType::Complex(k)) => k,
                        _ => self.ctx.opts.kinds.real,
                    },
                };
                FType {
                    base: BaseType::Real(k),
                    array: c.elem_array.take(),
                }
            }
            Conjg => {
                let ok = c.arg0_ty.as_ref().is_some_and(|t| t.base.is_complex());
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a COMPLEX argument"),
                    ));
                }
                let base = ispec
                    .specific_ret
                    .or_else(|| ok.then(|| c.arg0_ty.as_ref().unwrap().base))
                    .unwrap_or(BaseType::CMPLX4);
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            Logical => {
                if !c.arg0_ty.as_ref().is_some_and(|t| t.base.is_logical()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("LOGICAL requires a LOGICAL argument"),
                    ));
                }
                let k = result_kind.unwrap_or(self.ctx.opts.kinds.logical());
                FType {
                    base: BaseType::Logical(k),
                    array: c.elem_array.take(),
                }
            }
            _ => unreachable!(),
        }
    }

    /// Result type of ABS, MAX, MIN, and the two-argument numeric functions.
    fn arithmetic_intrinsic_ty(&mut self, c: &mut IntrinsicCall<'_>) -> FType {
        use IntrinsicFnKind::*;
        let (name, ispec, span) = (c.name, c.ispec, c.span);
        match ispec.kind {
            Abs => {
                let ok = c.arg0_ty.as_ref().is_some_and(|t| match name {
                    "iabs" => t.base.is_integer(),
                    "dabs" => t.base.is_real(),
                    "cabs" | "zabs" | "cdabs" => t.base.is_complex(),
                    _ => t.base.is_numeric(),
                });
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` argument has invalid type"),
                    ));
                }
                let base = if let Some(sr) = ispec.specific_ret {
                    sr
                } else {
                    match c.arg0_ty.as_ref().map(|t| t.base) {
                        Some(BaseType::Complex(k)) => BaseType::Real(k),
                        Some(b) if b.is_numeric() => b,
                        _ => BaseType::REAL4,
                    }
                };
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            Max | Min => {
                let mut has_int = false;
                let mut has_real = false;
                let mut has_char = false;
                let mut has_bad = false;
                for e in c.hargs.iter().flatten() {
                    if e.ty.base.is_character() {
                        has_char = true;
                    } else if e.ty.base.is_integer() {
                        has_int = true;
                    } else if e.ty.base.is_real() {
                        has_real = true;
                    } else {
                        has_bad = true;
                    }
                }
                let cat_count = u8::from(has_int) + u8::from(has_real) + u8::from(has_char);
                let specific_ok = match name {
                    "max0" | "min0" | "amax0" | "amin0" => has_int && !has_real && !has_char,
                    "max1" | "min1" | "amax1" | "amin1" | "dmax1" | "dmin1" => {
                        has_real && !has_int && !has_char
                    }
                    _ => true,
                };
                if has_bad || cat_count > 1 || !specific_ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` arguments have invalid or mixed types"),
                    ));
                }
                let args_valid_num = !has_bad && cat_count == 1 && !has_char && specific_ok;
                let arg_base = if args_valid_num {
                    c.hargs
                        .iter()
                        .flatten()
                        .map(|e| e.ty.base)
                        .reduce(BaseType::promote_numeric)
                        .unwrap_or(BaseType::INT4)
                } else {
                    BaseType::INT4
                };
                let base = ispec.specific_ret.unwrap_or_else(|| {
                    if has_char && cat_count == 1 && !has_bad {
                        let mut max_const: Option<usize> = Some(0);
                        for e in c.hargs.iter().flatten() {
                            match e.ty.base {
                                BaseType::Character(CharLen::Const(n)) => {
                                    if let Some(m) = max_const.as_mut() {
                                        *m = (*m).max(n);
                                    }
                                }
                                _ => max_const = None,
                            }
                        }
                        BaseType::Character(max_const.map_or(CharLen::Dynamic, CharLen::Const))
                    } else {
                        arg_base
                    }
                });
                if !base.is_character() && args_valid_num {
                    let cmp_base = if base.is_real() && arg_base.is_real() {
                        BaseType::promote_numeric(arg_base, base)
                    } else {
                        arg_base
                    };
                    for e in c.hargs.iter_mut().flatten() {
                        *e = Self::coerce_expr_base(e.clone(), cmp_base);
                    }
                }
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            Mod | Modulo | Sign | Dim | Atan2 | Hypot => {
                let args_ok = match (c.arg0_ty.as_ref(), c.arg1_ty.as_ref()) {
                    (Some(a), Some(b)) => match name {
                        "atan2" | "datan2" | "hypot" | "ieee_copy_sign" | "amod" | "dmod"
                        | "dsign" | "ddim" => a.base.is_real() && b.base.is_real(),
                        "isign" | "idim" => a.base.is_integer() && b.base.is_integer(),
                        _ => {
                            (a.base.is_integer() && b.base.is_integer())
                                || (a.base.is_real() && b.base.is_real())
                        }
                    },
                    _ => false,
                };
                if !args_ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires two compatible INTEGER or REAL arguments"),
                    ));
                }
                let base = if name == "ieee_copy_sign" {
                    if args_ok {
                        c.arg0_ty.as_ref().map_or(BaseType::REAL4, |a| a.base)
                    } else {
                        BaseType::REAL4
                    }
                } else {
                    ispec.specific_ret.unwrap_or_else(|| {
                        if args_ok {
                            match (c.arg0_ty.as_ref(), c.arg1_ty.as_ref()) {
                                (Some(a), Some(b)) => BaseType::promote_numeric(a.base, b.base),
                                _ => BaseType::REAL4,
                            }
                        } else {
                            BaseType::REAL4
                        }
                    })
                };
                if args_ok {
                    if let Some(Some(e0)) = c.hargs.get_mut(0) {
                        *e0 = Self::coerce_expr_base(e0.clone(), base);
                    }
                    if let Some(Some(e1)) = c.hargs.get_mut(1) {
                        *e1 = Self::coerce_expr_base(e1.clone(), base);
                    }
                }
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            _ => unreachable!(),
        }
    }

    /// Result type of the elemental REAL and COMPLEX functions and the IEEE inquiries.
    fn real_intrinsic_ty(&mut self, c: &mut IntrinsicCall<'_>) -> FType {
        use IntrinsicFnKind::*;
        let (name, ispec, span, result_kind, def_ik) = (
            c.name,
            c.ispec,
            c.span,
            c.result_kind,
            self.ctx.opts.kinds.int,
        );
        match ispec.kind {
            Sqrt | Exp | Log | Sin | Cos => {
                let ok = c
                    .arg0_ty
                    .as_ref()
                    .is_some_and(|t| match ispec.specific_ret {
                        Some(BaseType::Complex(_)) => t.base.is_complex(),
                        Some(BaseType::Real(_)) => t.base.is_real(),
                        _ => t.base.is_real() || t.base.is_complex(),
                    });
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a REAL or COMPLEX argument"),
                    ));
                }
                let base = ispec
                    .specific_ret
                    .or_else(|| ok.then(|| c.arg0_ty.as_ref().unwrap().base))
                    .unwrap_or(BaseType::REAL4);
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            Log10 | Tan | Asin | Acos | Atan | Sinh | Cosh | Tanh | Aint | Anint | Erf | Erfc
            | Gamma | LogGamma | Fraction | Rrspacing | Spacing => {
                let ok = c.arg0_ty.as_ref().is_some_and(|t| t.base.is_real());
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a REAL argument"),
                    ));
                }
                let base = if let Some(rk) = result_kind {
                    BaseType::Real(rk)
                } else {
                    ispec
                        .specific_ret
                        .or_else(|| ok.then(|| c.arg0_ty.as_ref().unwrap().base))
                        .unwrap_or(BaseType::REAL4)
                };
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            Nearest => {
                let ok = c.arg0_ty.as_ref().is_some_and(|t| t.base.is_real())
                    && c.arg1_ty.as_ref().is_some_and(|t| t.base.is_real());
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("NEAREST requires two REAL arguments"),
                    ));
                }
                let base = if ok {
                    c.arg0_ty.as_ref().unwrap().base
                } else {
                    BaseType::REAL4
                };
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            Scale | SetExponent => {
                let ok = c.arg0_ty.as_ref().is_some_and(|t| t.base.is_real())
                    && c.arg1_ty.as_ref().is_some_and(|t| t.base.is_integer());
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires REAL X and INTEGER I arguments"),
                    ));
                }
                let base = if ok {
                    c.arg0_ty.as_ref().unwrap().base
                } else {
                    BaseType::REAL4
                };
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            Exponent => {
                if !c.arg0_ty.as_ref().is_some_and(|t| t.base.is_real()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("EXPONENT requires a REAL argument"),
                    ));
                }
                FType {
                    base: BaseType::Integer(def_ik),
                    array: c.elem_array.take(),
                }
            }
            IeeeIsNan | IeeeIsFinite => {
                if !c.arg0_ty.as_ref().is_some_and(|t| t.base.is_real()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a REAL argument"),
                    ));
                }
                FType {
                    base: self.default_logical(),
                    array: c.elem_array.take(),
                }
            }
            IeeeValue => {
                let base = match c.arg0_ty.as_ref().map(|t| t.base) {
                    Some(BaseType::Real(k)) => BaseType::Real(k),
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("IEEE_VALUE requires a REAL first argument"),
                        ));
                        BaseType::Real(self.ctx.opts.kinds.real)
                    }
                };
                if !c.arg1_ty.as_ref().is_some_and(|t| t.base.is_integer()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("IEEE_VALUE requires an IEEE_CLASS_TYPE second argument"),
                    ));
                }
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            _ => unreachable!(),
        }
    }

    /// Result type of the bit-manipulation functions.
    fn bit_intrinsic_ty(&mut self, c: &mut IntrinsicCall<'_>) -> FType {
        use IntrinsicFnKind::*;
        let (name, ispec, span, def_ik) = (c.name, c.ispec, c.span, self.ctx.opts.kinds.int);
        match ispec.kind {
            Iand | Ior | Ieor => {
                let base = match (
                    c.arg0_ty.as_ref().map(|t| t.base),
                    c.arg1_ty.as_ref().map(|t| t.base),
                ) {
                    (Some(BaseType::Integer(k0)), Some(BaseType::Integer(k1))) => {
                        BaseType::Integer(k0.max(k1))
                    }
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("`{name}` requires two INTEGER arguments"),
                        ));
                        BaseType::INT4
                    }
                };
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            Not => {
                let base = match c.arg0_ty.as_ref().map(|t| t.base) {
                    Some(BaseType::Integer(k)) => BaseType::Integer(k),
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("NOT requires an INTEGER argument"),
                        ));
                        BaseType::INT4
                    }
                };
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            Ishft | Shiftl | Shiftr | Shifta | Ibset | Ibclr => {
                let base = match (
                    c.arg0_ty.as_ref().map(|t| t.base),
                    c.arg1_ty.as_ref().map(|t| t.base),
                ) {
                    (Some(BaseType::Integer(k)), Some(BaseType::Integer(_))) => {
                        BaseType::Integer(k)
                    }
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("`{name}` requires two INTEGER arguments"),
                        ));
                        BaseType::INT4
                    }
                };
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            Ishftc => {
                let ok2 = c.arg2_ty.as_ref().is_none_or(|t| t.base.is_integer());
                let base = match (
                    c.arg0_ty.as_ref().map(|t| t.base),
                    c.arg1_ty.as_ref().map(|t| t.base),
                ) {
                    (Some(BaseType::Integer(k)), Some(BaseType::Integer(_))) if ok2 => {
                        BaseType::Integer(k)
                    }
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("ISHFTC requires INTEGER arguments"),
                        ));
                        BaseType::INT4
                    }
                };
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            Ibits => {
                let base = match (
                    c.arg0_ty.as_ref().map(|t| t.base),
                    c.arg1_ty.as_ref().map(|t| t.base),
                    c.arg2_ty.as_ref().map(|t| t.base),
                ) {
                    (
                        Some(BaseType::Integer(k)),
                        Some(BaseType::Integer(_)),
                        Some(BaseType::Integer(_)),
                    ) => BaseType::Integer(k),
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("IBITS requires three INTEGER arguments"),
                        ));
                        BaseType::INT4
                    }
                };
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            Btest => {
                if !c.arg0_ty.as_ref().is_some_and(|t| t.base.is_integer())
                    || !c.arg1_ty.as_ref().is_some_and(|t| t.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("BTEST requires two INTEGER arguments"),
                    ));
                }
                FType {
                    base: self.default_logical(),
                    array: c.elem_array.take(),
                }
            }
            Leadz | Trailz | Popcnt => {
                if !c.arg0_ty.as_ref().is_some_and(|t| t.base.is_integer()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires an INTEGER argument"),
                    ));
                }
                FType {
                    base: BaseType::Integer(def_ik),
                    array: c.elem_array.take(),
                }
            }
            _ => unreachable!(),
        }
    }

    /// Result type of the character functions.
    fn character_intrinsic_ty(&mut self, c: &mut IntrinsicCall<'_>) -> FType {
        use IntrinsicFnKind::*;
        let (name, ispec, span, result_kind, def_ik) = (
            c.name,
            c.ispec,
            c.span,
            c.result_kind,
            self.ctx.opts.kinds.int,
        );
        match ispec.kind {
            Char => {
                if !c.arg0_ty.as_ref().is_some_and(|t| t.base.is_integer()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires an INTEGER argument"),
                    ));
                }
                FType {
                    base: BaseType::Character(CharLen::Const(1)),
                    array: c.elem_array.take(),
                }
            }
            Ichar => {
                if !c.arg0_ty.as_ref().is_some_and(|t| {
                    t.base.is_character()
                        && !matches!(t.base, BaseType::Character(CharLen::Const(n)) if n != 1)
                }) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a length-1 CHARACTER argument"),
                    ));
                }
                let k = result_kind.unwrap_or(def_ik);
                FType {
                    base: BaseType::Integer(k),
                    array: c.elem_array.take(),
                }
            }
            Trim => {
                match c.hargs.first().and_then(|o| o.as_ref()) {
                    Some(s) if s.ty.is_scalar() && s.ty.base.is_character() => {}
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("TRIM argument must be a scalar CHARACTER"),
                    )),
                }
                FType::scalar(BaseType::Character(CharLen::Dynamic))
            }
            Repeat => {
                match c.hargs.first().and_then(|o| o.as_ref()) {
                    Some(s) if s.ty.is_scalar() && s.ty.base.is_character() => {}
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("REPEAT STRING argument must be a scalar CHARACTER"),
                    )),
                }
                match c.hargs.get(1).and_then(|o| o.as_ref()) {
                    Some(n) if n.ty.is_scalar() && n.ty.base.is_integer() => {}
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("REPEAT NCOPIES argument must be a scalar INTEGER"),
                    )),
                }
                FType::scalar(BaseType::Character(CharLen::Dynamic))
            }
            Adjustl | Adjustr => {
                let ok = c.arg0_ty.as_ref().is_some_and(|t| t.base.is_character());
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a CHARACTER argument"),
                    ));
                }
                FType {
                    base: if ok {
                        c.arg0_ty
                            .as_ref()
                            .map_or(BaseType::Character(CharLen::Dynamic), |t| t.base)
                    } else {
                        BaseType::Character(CharLen::Dynamic)
                    },
                    array: c.elem_array.take(),
                }
            }
            Len | LenTrim => {
                if !c.arg0_ty.as_ref().is_some_and(|t| t.base.is_character()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a CHARACTER argument"),
                    ));
                }
                let k = result_kind.unwrap_or(def_ik);
                FType {
                    base: BaseType::Integer(k),
                    array: if ispec.kind == Len {
                        None
                    } else {
                        c.elem_array.take()
                    },
                }
            }
            Index | Scan | Verify => {
                if !c.arg0_ty.as_ref().is_some_and(|t| t.base.is_character())
                    || !c.arg1_ty.as_ref().is_some_and(|t| t.base.is_character())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires two CHARACTER arguments"),
                    ));
                }
                if let Some(bt) = c.arg2_ty.as_ref()
                    && !bt.base.is_logical()
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` BACK argument must be LOGICAL"),
                    ));
                }
                let k = result_kind.unwrap_or(def_ik);
                FType {
                    base: BaseType::Integer(k),
                    array: c.elem_array.take(),
                }
            }
            Lge | Lgt | Lle | Llt => {
                if !c.arg0_ty.as_ref().is_some_and(|t| t.base.is_character())
                    || !c.arg1_ty.as_ref().is_some_and(|t| t.base.is_character())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires two CHARACTER arguments"),
                    ));
                }
                FType {
                    base: self.default_logical(),
                    array: c.elem_array.take(),
                }
            }
            _ => unreachable!(),
        }
    }

    /// Result type of the shape, bound, and size inquiries.
    fn inquiry_intrinsic_ty(&mut self, c: &mut IntrinsicCall<'_>) -> FType {
        use IntrinsicFnKind::*;
        let (ispec, raw_args, span, result_kind, def_ik) = (
            c.ispec,
            c.raw_args,
            c.span,
            c.result_kind,
            self.ctx.opts.kinds.int,
        );
        match ispec.kind {
            Shape => {
                if c.arg0_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("SHAPE requires a SOURCE argument"),
                    ));
                }
                let k = result_kind.unwrap_or(def_ik);
                let dim0 = if c.arg0_ty.as_ref().is_some_and(FType::is_assumed_rank) {
                    StaticDim::Dynamic {
                        lower_const: Some(1),
                    }
                } else {
                    let r = c.arg0_ty.as_ref().map_or(1, FType::rank) as i64;
                    StaticDim::Const { lower: 1, upper: r }
                };
                FType {
                    base: BaseType::Integer(k),
                    array: Some(ArrayType {
                        kind: ArrayKind::Explicit,
                        dims: alloc::vec![dim0],
                    }),
                }
            }
            Rank => {
                if c.arg0_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("RANK requires an argument"),
                    ));
                }
                FType::scalar(BaseType::Integer(def_ik))
            }
            StorageSize => {
                if c.arg0_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("STORAGE_SIZE requires an A argument"),
                    ));
                }
                let k = result_kind.unwrap_or(def_ik);
                FType::scalar(BaseType::Integer(k))
            }
            Size => {
                let k = result_kind.unwrap_or(def_ik);
                let is_ar = c.arg0_ty.as_ref().is_some_and(FType::is_assumed_rank);
                let rank = match c.arg0_ty.as_ref() {
                    Some(a) if a.is_array() => a.rank(),
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("SIZE ARRAY argument must be an array"),
                        ));
                        0
                    }
                };
                let is_as = c
                    .hargs
                    .first()
                    .and_then(|o| o.as_ref())
                    .is_some_and(|e| e.ty.is_assumed_size());
                if let Some(Some(d)) = c.hargs.get(1) {
                    if is_ar {
                        if !d.ty.is_scalar() || !d.ty.base.is_integer() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                d.span,
                                String::from("SIZE DIM argument must be a scalar INTEGER"),
                            ));
                        }
                    } else {
                        self.validate_dim_arg(d, rank, "SIZE");
                    }
                    if is_as
                        && matches!(d.kind, HirExprKind::Const(ConstVal::Int(dv, _)) if dv == rank as i64)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            d.span,
                            String::from(
                                "SIZE DIM cannot be the last dimension of an assumed-size array",
                            ),
                        ));
                    }
                } else if is_as {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("SIZE without DIM cannot be applied to an assumed-size array"),
                    ));
                }
                FType::scalar(BaseType::Integer(k))
            }
            Lbound | Ubound => {
                let k = result_kind.unwrap_or(def_ik);
                let is_ar = c.arg0_ty.as_ref().is_some_and(FType::is_assumed_rank);
                let raw_arr_is_paren = !is_ar
                    && raw_args.iter().enumerate().any(|(i, a)| match a {
                        CallArg::Value {
                            keyword: Some(kw),
                            expr,
                        } if kw == "array" => matches!(expr.kind, ExprKind::Paren(_)),
                        CallArg::Value {
                            keyword: None,
                            expr,
                        } if i == 0 => matches!(expr.kind, ExprKind::Paren(_)),
                        _ => false,
                    });
                if raw_arr_is_paren
                    && let Some(Some(a_expr)) = c.hargs.first_mut()
                    && let Some(arr) = &a_expr.ty.array
                {
                    let sec_dims: Vec<StaticDim> = arr
                        .dims
                        .iter()
                        .map(|d| match d.const_extent() {
                            Some(ext) => StaticDim::Const {
                                lower: 1,
                                upper: ext,
                            },
                            None => StaticDim::Dynamic {
                                lower_const: Some(1),
                            },
                        })
                        .collect();
                    let sec_ty = FType {
                        base: a_expr.ty.base,
                        array: Some(ArrayType {
                            kind: ArrayKind::AssumedShape,
                            dims: sec_dims,
                        }),
                    };
                    let subs = alloc::vec![
                        HirSubscript::Triplet {
                            start: None,
                            end: None,
                            stride: None,
                        };
                        arr.dims.len()
                    ];
                    let sp = a_expr.span;
                    *a_expr = HirExpr::new(
                        sec_ty,
                        HirExprKind::ArraySection {
                            base: Box::new(a_expr.clone()),
                            subscripts: subs,
                        },
                        sp,
                    );
                }
                let rank = match c.arg0_ty.as_ref() {
                    Some(a) if a.is_array() => a.rank(),
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("LBOUND/UBOUND ARRAY argument must be an array"),
                        ));
                        0
                    }
                };
                let is_as = ispec.kind == Ubound
                    && c.hargs
                        .first()
                        .and_then(|o| o.as_ref())
                        .is_some_and(|e| e.ty.is_assumed_size());
                if let Some(Some(d)) = c.hargs.get(1) {
                    if is_ar {
                        if !d.ty.is_scalar() || !d.ty.base.is_integer() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                d.span,
                                String::from("LBOUND/UBOUND DIM argument must be a scalar INTEGER"),
                            ));
                        }
                    } else {
                        self.validate_dim_arg(d, rank, "LBOUND/UBOUND");
                    }
                    if is_as
                        && matches!(d.kind, HirExprKind::Const(ConstVal::Int(dv, _)) if dv == rank as i64)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            d.span,
                            String::from(
                                "UBOUND DIM cannot be the last dimension of an assumed-size array",
                            ),
                        ));
                    }
                } else if is_as {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from(
                            "UBOUND without DIM cannot be applied to an assumed-size array",
                        ),
                    ));
                }
                let has_dim = c.hargs.get(1).and_then(|o| o.as_ref()).is_some();
                if has_dim {
                    FType::scalar(BaseType::Integer(k))
                } else {
                    let dim0 = if is_ar {
                        StaticDim::Dynamic {
                            lower_const: Some(1),
                        }
                    } else {
                        let r = c.arg0_ty.as_ref().map_or(1, FType::rank) as i64;
                        StaticDim::Const { lower: 1, upper: r }
                    };
                    FType {
                        base: BaseType::Integer(k),
                        array: Some(ArrayType {
                            kind: ArrayKind::Explicit,
                            dims: alloc::vec![dim0],
                        }),
                    }
                }
            }
            _ => unreachable!(),
        }
    }

    /// Result type of the array reductions and matrix products.
    fn reduction_intrinsic_ty(&mut self, c: &mut IntrinsicCall<'_>) -> FType {
        use IntrinsicFnKind::*;
        let (ispec, raw_args, span, result_kind, def_ik) = (
            c.ispec,
            c.raw_args,
            c.span,
            c.result_kind,
            self.ctx.opts.kinds.int,
        );
        match ispec.kind {
            Sum | Product | Maxval | Minval => {
                let base = c.arg0_ty.as_ref().map_or(BaseType::REAL4, |t| t.base);
                self.validate_reduction_args(raw_args, &mut c.hargs, ispec.kind, span);
                let has_dim = c.hargs.get(1).and_then(|o| o.as_ref()).is_some();
                let rank = c.arg0_ty.as_ref().map_or(1, FType::rank);
                if has_dim && rank > 1 {
                    FType {
                        base,
                        array: Some(ArrayType {
                            kind: ArrayKind::AssumedShape,
                            dims: alloc::vec![
                                StaticDim::Dynamic { lower_const: Some(1) };
                                rank - 1
                            ],
                        }),
                    }
                } else {
                    FType::scalar(base)
                }
            }
            Maxloc | Minloc => {
                let k = result_kind.unwrap_or(def_ik);
                self.validate_reduction_args(raw_args, &mut c.hargs, ispec.kind, span);
                let has_dim = c.hargs.get(1).and_then(|o| o.as_ref()).is_some();
                let rank = c.arg0_ty.as_ref().map_or(1, FType::rank).max(1);
                if has_dim {
                    if rank <= 1 {
                        FType::scalar(BaseType::Integer(k))
                    } else {
                        FType {
                            base: BaseType::Integer(k),
                            array: Some(ArrayType {
                                kind: ArrayKind::AssumedShape,
                                dims: alloc::vec![
                                    StaticDim::Dynamic { lower_const: Some(1) };
                                    rank - 1
                                ],
                            }),
                        }
                    }
                } else {
                    FType {
                        base: BaseType::Integer(k),
                        array: Some(ArrayType {
                            kind: ArrayKind::Explicit,
                            dims: alloc::vec![StaticDim::Const {
                                lower: 1,
                                upper: rank as i64
                            }],
                        }),
                    }
                }
            }
            All | Any | Count => {
                let base = if ispec.kind == Count {
                    BaseType::Integer(result_kind.unwrap_or(def_ik))
                } else {
                    match c.arg0_ty.as_ref().map(|t| t.base) {
                        Some(BaseType::Logical(k)) => BaseType::Logical(k),
                        _ => self.default_logical(),
                    }
                };
                self.validate_reduction_args(raw_args, &mut c.hargs, ispec.kind, span);
                let has_dim = c.hargs.get(1).and_then(|o| o.as_ref()).is_some();
                let rank = c.arg0_ty.as_ref().map_or(1, FType::rank);
                if has_dim && rank > 1 {
                    FType {
                        base,
                        array: Some(ArrayType {
                            kind: ArrayKind::AssumedShape,
                            dims: alloc::vec![
                                StaticDim::Dynamic { lower_const: Some(1) };
                                rank - 1
                            ],
                        }),
                    }
                } else {
                    FType::scalar(base)
                }
            }
            DotProduct => {
                let (Some(a), Some(b)) = (c.arg0_ty.as_ref(), c.arg1_ty.as_ref()) else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("DOT_PRODUCT requires two rank-1 array arguments"),
                    ));
                    return FType::scalar(BaseType::REAL8);
                };
                if a.rank() != 1 || b.rank() != 1 {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "DOT_PRODUCT arguments must have rank 1, got ({}, {})",
                            a.rank(),
                            b.rank()
                        ),
                    ));
                }
                let base = if let (BaseType::Logical(ka), BaseType::Logical(kb)) = (a.base, b.base)
                {
                    BaseType::Logical(ka.max(kb))
                } else if a.base.is_numeric() && b.base.is_numeric() {
                    BaseType::promote_numeric(a.base, b.base)
                } else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("DOT_PRODUCT arguments must both be numeric or both LOGICAL"),
                    ));
                    BaseType::REAL8
                };
                FType::scalar(base)
            }
            Matmul => {
                let base = match (c.arg0_ty.as_ref(), c.arg1_ty.as_ref()) {
                    (Some(a), Some(b))
                        if let (BaseType::Logical(ka), BaseType::Logical(kb)) =
                            (a.base, b.base) =>
                    {
                        BaseType::Logical(ka.max(kb))
                    }
                    (Some(a), Some(b)) if a.base.is_numeric() && b.base.is_numeric() => {
                        BaseType::promote_numeric(a.base, b.base)
                    }
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("MATMUL arguments must both be numeric or both LOGICAL"),
                        ));
                        BaseType::REAL8
                    }
                };
                let ra = c.arg0_ty.as_ref().map_or(2, FType::rank);
                let rb = c.arg1_ty.as_ref().map_or(2, FType::rank);
                if c.arg0_ty.is_some()
                    && c.arg1_ty.is_some()
                    && !matches!((ra, rb), (2, 2) | (2, 1) | (1, 2))
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("MATMUL arguments have invalid ranks ({ra}, {rb})"),
                    ));
                }
                let out_rank = if ra == 2 && rb == 2 { 2 } else { 1 };
                FType {
                    base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![
                            StaticDim::Dynamic { lower_const: Some(1) };
                            out_rank
                        ],
                    }),
                }
            }
            Transpose => {
                let base = c.arg0_ty.as_ref().map_or(BaseType::REAL8, |t| t.base);
                match c.arg0_ty.as_ref() {
                    Some(a) if a.rank() == 2 => {}
                    Some(a) => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("TRANSPOSE argument must have rank 2, got rank {}", a.rank()),
                    )),
                    None => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("TRANSPOSE requires a rank-2 MATRIX argument"),
                    )),
                }
                FType {
                    base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![
                            StaticDim::Dynamic {
                                lower_const: Some(1)
                            },
                            StaticDim::Dynamic {
                                lower_const: Some(1)
                            },
                        ],
                    }),
                }
            }
            _ => unreachable!(),
        }
    }

    /// Result type of MERGE, PACK, UNPACK, and SPREAD.
    fn construction_intrinsic_ty(&mut self, c: &mut IntrinsicCall<'_>) -> FType {
        use IntrinsicFnKind::*;
        let (ispec, span) = (c.ispec, c.span);
        match ispec.kind {
            Merge => {
                match (
                    c.hargs.first().and_then(|o| o.as_ref()),
                    c.hargs.get(1).and_then(|o| o.as_ref()),
                    c.hargs.get(2).and_then(|o| o.as_ref()),
                ) {
                    (Some(ts), Some(fs), Some(ms)) => {
                        if !base_types_compatible(ts.ty.base, fs.ty.base, &self.ctx.types)
                            || !char_const_lens_match(ts.ty.base, fs.ty.base)
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("MERGE TSOURCE and FSOURCE must have matching types"),
                            ));
                        }
                        if !ms.ty.base.is_logical() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ms.span,
                                String::from("MERGE MASK argument must be LOGICAL"),
                            ));
                        }
                    }
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("MERGE requires TSOURCE, FSOURCE, and MASK arguments"),
                    )),
                }
                let base = c.arg0_ty.as_ref().map_or(BaseType::REAL4, |t| t.base);
                FType {
                    base,
                    array: c.elem_array.take(),
                }
            }
            Pack => {
                let base = c.arg0_ty.as_ref().map_or(BaseType::REAL8, |t| t.base);
                let arg2_ty = c.hargs.get(2).and_then(|o| o.as_ref()).map(|e| &e.ty);
                if c.arg0_ty.is_none() || c.arg1_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("PACK requires ARRAY and MASK arguments"),
                    ));
                }
                if let Some(a) = c.arg0_ty.as_ref() {
                    if !a.is_array() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("PACK ARRAY argument must be an array"),
                        ));
                    }
                    if let Some(m) = c.arg1_ty.as_ref() {
                        if !m.base.is_logical() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("PACK MASK argument must be LOGICAL"),
                            ));
                        } else if m.is_array() && a.is_array() && m.rank() != a.rank() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                format!(
                                    "PACK MASK rank ({}) does not match ARRAY rank ({})",
                                    m.rank(),
                                    a.rank()
                                ),
                            ));
                        }
                    }
                    if let Some(v) = arg2_ty
                        && !base_types_compatible(a.base, v.base, &self.ctx.types)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("PACK VECTOR type does not match ARRAY type"),
                        ));
                    }
                }
                if let Some(v) = arg2_ty
                    && v.rank() != 1
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "PACK VECTOR argument must have rank 1, got rank {}",
                            v.rank()
                        ),
                    ));
                }
                FType {
                    base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![StaticDim::Dynamic {
                            lower_const: Some(1)
                        }],
                    }),
                }
            }
            Unpack => {
                let base = c.arg0_ty.as_ref().map_or(BaseType::REAL8, |t| t.base);
                let arg2_ty = c.hargs.get(2).and_then(|o| o.as_ref()).map(|e| &e.ty);
                if c.arg0_ty.is_none() || c.arg1_ty.is_none() || arg2_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("UNPACK requires VECTOR, MASK, and FIELD arguments"),
                    ));
                }
                if let Some(v) = c.arg0_ty.as_ref() {
                    if v.rank() != 1 {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "UNPACK VECTOR argument must have rank 1, got rank {}",
                                v.rank()
                            ),
                        ));
                    }
                    if let Some(f) = arg2_ty
                        && !base_types_compatible(v.base, f.base, &self.ctx.types)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("UNPACK FIELD type does not match VECTOR type"),
                        ));
                    }
                }
                if let Some(m) = c.arg1_ty.as_ref() {
                    if !m.is_array() || !m.base.is_logical() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("UNPACK MASK argument must be a LOGICAL array"),
                        ));
                    } else if let Some(f) = arg2_ty
                        && f.is_array()
                        && f.rank() != m.rank()
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "UNPACK FIELD rank ({}) does not match MASK rank ({})",
                                f.rank(),
                                m.rank()
                            ),
                        ));
                    }
                }
                let rank = c.arg1_ty.as_ref().map_or(1, FType::rank).max(1);
                FType {
                    base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![StaticDim::Dynamic { lower_const: Some(1) }; rank],
                    }),
                }
            }
            Spread => {
                if c.arg0_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("SPREAD requires SOURCE, DIM, and NCOPIES arguments"),
                    ));
                }
                let base = c.arg0_ty.as_ref().map_or(BaseType::REAL8, |t| t.base);
                let src_rank = c.arg0_ty.as_ref().map_or(0, FType::rank);
                if src_rank >= 15 {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("SPREAD result rank exceeds maximum rank 15"),
                    ));
                }
                match c.hargs.get(1).and_then(|o| o.as_ref()) {
                    Some(d) => self.validate_dim_arg(d, src_rank + 1, "SPREAD"),
                    None => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("SPREAD DIM argument must be a scalar INTEGER"),
                    )),
                }
                match c.hargs.get(2).and_then(|o| o.as_ref()) {
                    Some(x) if x.ty.is_scalar() && x.ty.base.is_integer() => {}
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("SPREAD NCOPIES argument must be a scalar INTEGER"),
                    )),
                }
                let rank = (src_rank + 1).min(15);
                FType {
                    base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![StaticDim::Dynamic { lower_const: Some(1) }; rank],
                    }),
                }
            }
            _ => unreachable!(),
        }
    }

    /// Result type of TRANSFER, RESHAPE, CSHIFT, and EOSHIFT.
    fn reshape_intrinsic_ty(&mut self, c: &mut IntrinsicCall<'_>) -> FType {
        use IntrinsicFnKind::*;
        let (ispec, span) = (c.ispec, c.span);
        match ispec.kind {
            Transfer => {
                if c.arg0_ty.is_none() || c.arg1_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("TRANSFER requires SOURCE and MOLD arguments"),
                    ));
                }
                let size_opt = c.hargs.get(2).and_then(|o| o.as_ref());
                if let Some(sz) = size_opt
                    && (!sz.ty.is_scalar() || !sz.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sz.span,
                        String::from("TRANSFER SIZE argument must be a scalar INTEGER"),
                    ));
                }
                let mold_base = c.arg1_ty.as_ref().map_or(BaseType::INT4, |t| t.base);
                let arr = if size_opt.is_some() || c.arg1_ty.as_ref().is_some_and(FType::is_array) {
                    Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![StaticDim::Dynamic {
                            lower_const: Some(1)
                        }],
                    })
                } else {
                    None
                };
                FType {
                    base: mold_base,
                    array: arr,
                }
            }
            Reshape => {
                let base = c.arg0_ty.as_ref().map_or(BaseType::REAL8, |t| t.base);
                if c.arg0_ty.as_ref().is_none_or(|a| !a.is_array()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("RESHAPE SOURCE argument must be an array"),
                    ));
                }
                let raw_rank = match c.arg1_ty.as_ref() {
                    Some(sh) if sh.rank() == 1 && sh.base.is_integer() => {
                        let cl = sh.array.as_ref().and_then(ArrayType::const_len);
                        match cl {
                            None => {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    span,
                                    String::from("RESHAPE SHAPE argument must have constant size"),
                                ));
                                None
                            }
                            Some(n) if n == 0 || n > 15 => {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    span,
                                    format!("RESHAPE SHAPE rank {n} outside valid range 1..=15"),
                                ));
                                Some(n)
                            }
                            Some(n) => Some(n),
                        }
                    }
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("RESHAPE SHAPE argument must be a rank-1 INTEGER array"),
                        ));
                        None
                    }
                };
                if let Some(Some(pad)) = c.hargs.get(2)
                    && (!pad.ty.is_array()
                        || !base_types_compatible(base, pad.ty.base, &self.ctx.types))
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        pad.span,
                        String::from("RESHAPE PAD must be an array matching SOURCE type"),
                    ));
                }
                if let Some(Some(ord)) = c.hargs.get(3) {
                    if ord.ty.rank() != 1 || !ord.ty.base.is_integer() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ord.span,
                            String::from("RESHAPE ORDER must be a rank-1 INTEGER array"),
                        ));
                    } else if let (Some(sn), Some(on)) = (
                        raw_rank,
                        ord.ty.array.as_ref().and_then(ArrayType::const_len),
                    ) && on != sn
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ord.span,
                            format!("RESHAPE ORDER size ({on}) does not match SHAPE size ({sn})"),
                        ));
                    }
                }
                let out_rank = raw_rank.unwrap_or(1).clamp(1, 15);
                FType {
                    base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![
                            StaticDim::Dynamic { lower_const: Some(1) };
                            out_rank
                        ],
                    }),
                }
            }
            Cshift | Eoshift => {
                let arr_rank = c.arg0_ty.as_ref().map_or(0, FType::rank);
                if arr_rank == 0 {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("CSHIFT/EOSHIFT ARRAY argument must be an array"),
                    ));
                }
                match c.hargs.get(1).and_then(|o| o.as_ref()) {
                    Some(sh) if sh.ty.base.is_integer() => {
                        if sh.ty.is_array() && (arr_rank < 2 || sh.ty.rank() != arr_rank - 1) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                sh.span,
                                format!(
                                    "CSHIFT/EOSHIFT SHIFT rank ({}) must be scalar or rank {}",
                                    sh.ty.rank(),
                                    arr_rank.saturating_sub(1)
                                ),
                            ));
                        }
                    }
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("CSHIFT/EOSHIFT SHIFT argument must have INTEGER type"),
                    )),
                }
                if ispec.kind == Eoshift {
                    if let Some(Some(bnd)) = c.hargs.get(2) {
                        if let Some(a) = c.arg0_ty.as_ref()
                            && (!base_types_compatible(a.base, bnd.ty.base, &self.ctx.types)
                                || !char_const_lens_match(a.base, bnd.ty.base))
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                bnd.span,
                                String::from("EOSHIFT BOUNDARY type does not match ARRAY type"),
                            ));
                        }
                        if bnd.ty.is_array() && (arr_rank < 2 || bnd.ty.rank() != arr_rank - 1) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                bnd.span,
                                format!(
                                    "EOSHIFT BOUNDARY rank ({}) must be scalar or rank {}",
                                    bnd.ty.rank(),
                                    arr_rank.saturating_sub(1)
                                ),
                            ));
                        }
                    } else if c
                        .arg0_ty
                        .as_ref()
                        .is_some_and(|a| matches!(a.base, BaseType::Derived(_) | BaseType::CPtr))
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from(
                                "EOSHIFT requires BOUNDARY argument for derived-type or C_PTR arrays",
                            ),
                        ));
                    }
                    if let Some(Some(d)) = c.hargs.get(3) {
                        self.validate_dim_arg(d, arr_rank, "EOSHIFT");
                    }
                } else if let Some(Some(d)) = c.hargs.get(2) {
                    self.validate_dim_arg(d, arr_rank, "CSHIFT");
                }
                c.arg0_ty
                    .take()
                    .unwrap_or_else(|| FType::scalar(BaseType::INT4))
            }
            _ => unreachable!(),
        }
    }

    /// Result type of the allocation, association, and C interoperability functions.
    fn association_intrinsic_ty(&mut self, c: &mut IntrinsicCall<'_>) -> FType {
        use IntrinsicFnKind::*;
        let (ispec, raw_args, span) = (c.ispec, c.raw_args, c.span);
        match ispec.kind {
            Allocated => {
                let (is_paren, kw) = match raw_args.first() {
                    Some(CallArg::Value { keyword, expr }) => {
                        (expr_has_paren_in_designator(expr), keyword.as_deref())
                    }
                    _ => (false, None),
                };
                let arg0 = c.hargs.first().and_then(|o| o.as_ref());
                let ok = !is_paren && arg0.is_some_and(|e| self.hir_expr_alloc_ptr(e).0);
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from(
                            "ALLOCATED argument must be a non-parenthesized ALLOCATABLE variable",
                        ),
                    ));
                } else if let Some(e) = arg0 {
                    if kw == Some("scalar") && !e.ty.is_scalar() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            String::from("ALLOCATED(SCALAR=...) argument must be a scalar"),
                        ));
                    } else if kw == Some("array") && !e.ty.is_array() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            String::from("ALLOCATED(ARRAY=...) argument must be an array"),
                        ));
                    }
                }
                FType::scalar(self.default_logical())
            }
            Present => {
                let is_paren = raw_args.first().is_some_and(|a| {
                    matches!(
                        a,
                        CallArg::Value { expr, .. } if expr_has_paren_in_designator(expr)
                    )
                });
                let ok = !is_paren
                    && c.hargs.first().and_then(|o| o.as_ref()).is_some_and(|e| {
                        matches!(e.kind, HirExprKind::Local(lid) if self.optional_param_lids.contains(&lid))
                    });
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from(
                            "PRESENT argument must be a non-parenthesized OPTIONAL dummy argument",
                        ),
                    ));
                }
                FType::scalar(self.default_logical())
            }
            CLoc => {
                let is_paren = raw_args.first().is_some_and(|a| {
                    matches!(
                        a,
                        CallArg::Value { expr, .. } if expr_has_paren_in_designator(expr)
                    )
                });
                match c.hargs.first().and_then(|o| o.as_ref()) {
                    Some(x)
                        if !is_paren
                            && x.ty.base != BaseType::Procedure
                            && hir_expr_is_lvalue_designator(x)
                            && !hir_expr_has_vector_subscript(x) => {}
                    Some(x) => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        x.span,
                        String::from(
                            "C_LOC argument must be a non-parenthesized variable without vector subscripts",
                        ),
                    )),
                    None => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("C_LOC requires an X argument"),
                    )),
                }
                FType::scalar(BaseType::CPtr)
            }
            CAssociated => {
                match c.hargs.first().and_then(|o| o.as_ref()) {
                    Some(p) if p.ty.is_scalar() && p.ty.base == BaseType::CPtr => {}
                    Some(p) => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        p.span,
                        String::from("C_ASSOCIATED C_PTR_1 must be a scalar TYPE(C_PTR)"),
                    )),
                    None => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("C_ASSOCIATED requires a C_PTR_1 argument"),
                    )),
                }
                if let Some(Some(q)) = c.hargs.get(1)
                    && (!q.ty.is_scalar() || q.ty.base != BaseType::CPtr)
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        q.span,
                        String::from("C_ASSOCIATED C_PTR_2 must be a scalar TYPE(C_PTR)"),
                    ));
                }
                FType::scalar(self.default_logical())
            }
            Null => {
                let is_paren = raw_args.first().is_some_and(|a| {
                    matches!(
                        a,
                        CallArg::Value { expr, .. } if expr_has_paren_in_designator(expr)
                    )
                });
                if let Some(Some(m)) = c.hargs.first()
                    && (is_paren || !(self.hir_expr_alloc_ptr(m).0 || self.hir_expr_is_pointer(m)))
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        m.span,
                        String::from(
                            "NULL MOLD argument must be a non-parenthesized POINTER or ALLOCATABLE",
                        ),
                    ));
                }
                c.arg0_ty
                    .take()
                    .unwrap_or_else(|| FType::scalar(BaseType::CPtr))
            }
            _ => unreachable!(),
        }
    }

    /// Result type of the I/O status, command-line, and timing functions.
    fn system_intrinsic_ty(&mut self, c: &mut IntrinsicCall<'_>) -> FType {
        use IntrinsicFnKind::*;
        let (name, ispec, span, def_ik) = (c.name, c.ispec, c.span, self.ctx.opts.kinds.int);
        match ispec.kind {
            IsIostatEnd | IsIostatEor => {
                if !c.arg0_ty.as_ref().is_some_and(|t| t.base.is_integer()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires an INTEGER argument"),
                    ));
                }
                FType {
                    base: self.default_logical(),
                    array: c.elem_array.take(),
                }
            }
            CommandArgumentCount => FType::scalar(BaseType::Integer(def_ik)),
            Etime => {
                match c.arg0_ty.as_ref() {
                    Some(t) if t.rank() == 1 && t.base == BaseType::REAL4 => {}
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("ETIME requires a rank-1 REAL(4) array argument"),
                    )),
                }
                FType::scalar(BaseType::REAL4)
            }
            _ => unreachable!(),
        }
    }

    pub(super) fn validate_dim_arg(&mut self, dim: &HirExpr, arr_rank: usize, label: &str) {
        if !dim.ty.is_scalar() || !dim.ty.base.is_integer() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                dim.span,
                format!("{label} DIM must be a scalar INTEGER"),
            ));
        } else if arr_rank > 0
            && let HirExprKind::Const(ConstVal::Int(d, _)) = dim.kind
            && (d < 1 || d > arr_rank as i64)
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                dim.span,
                format!("{label} DIM ({d}) out of range 1..={arr_rank}"),
            ));
        }
    }

    pub(super) fn validate_reduction_args(
        &mut self,
        raw_args: &[CallArg],
        hargs: &mut [Option<HirExpr>],
        kind: IntrinsicFnKind,
        span: Span,
    ) {
        use IntrinsicFnKind::*;
        let is_logical_only = matches!(kind, All | Any | Count);
        if !is_logical_only
            && raw_args
                .get(1)
                .is_some_and(|a| matches!(a, CallArg::Value { keyword: None, .. }))
            && hargs.get(2).is_none_or(Option::is_none)
            && hargs
                .get(1)
                .and_then(|o| o.as_ref())
                .is_some_and(|e| e.ty.base.is_logical())
        {
            let m = hargs[1].take();
            hargs[2] = m;
        }
        let label = match kind {
            Maxloc | Minloc => "MAXLOC/MINLOC",
            All | Any | Count => "ALL/ANY/COUNT",
            _ => "reduction intrinsic",
        };
        let arr_ty = hargs.first().and_then(|o| o.as_ref()).map(|e| e.ty.clone());
        let arr_rank = match arr_ty.as_ref() {
            Some(a) if a.is_array() => {
                let base_ok = match kind {
                    Sum | Product => a.base.is_numeric(),
                    Maxval | Minval | Maxloc | Minloc => {
                        (a.base.is_numeric() && !a.base.is_complex()) || a.base.is_character()
                    }
                    All | Any | Count => a.base.is_logical(),
                    _ => true,
                };
                if !base_ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("invalid ARRAY/MASK element type for {label}"),
                    ));
                }
                a.rank()
            }
            _ => {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("{label} ARRAY/MASK argument must be an array"),
                ));
                0
            }
        };
        if let Some(Some(d)) = hargs.get(1) {
            self.validate_dim_arg(d, arr_rank, label);
        }
        if !is_logical_only && let Some(Some(m)) = hargs.get(2) {
            if !m.ty.base.is_logical() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    m.span,
                    format!("{label} MASK must be LOGICAL"),
                ));
            } else if arr_rank > 0 && m.ty.is_array() && m.ty.rank() != arr_rank {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    m.span,
                    format!(
                        "{label} MASK rank ({}) does not match ARRAY rank ({arr_rank})",
                        m.ty.rank()
                    ),
                ));
            }
        }
        if matches!(kind, Maxloc | Minloc)
            && let Some(Some(bk)) = hargs.get(4)
            && (!bk.ty.is_scalar() || !bk.ty.base.is_logical())
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                bk.span,
                String::from("MAXLOC/MINLOC BACK must be a scalar LOGICAL"),
            ));
        }
    }
}
