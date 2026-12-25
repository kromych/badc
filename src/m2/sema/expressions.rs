//! Expression trees, designators and constructors.

use super::{
    Box, CompilationUnit, ConstVal, ConstructorElement, Designator, ErrorKind, ExprId, ExprKind,
    M2TypeId, M2TypeKind, ParamSig, ProcSig, QualIdent, Selector, Sema, Span, Sym, TypedExpr,
    TypedExprKind, TypedLValue, TypedLValueKind, TypedSetElem, TypedUnaryOp, UnaryOp, UnitKind,
    Vec, format,
};

impl Sema {
    /// The typed form of an expression, its constant parts folded.
    pub(super) fn check_expr(
        &mut self,
        unit: &CompilationUnit,
        id: ExprId,
        expected: Option<M2TypeId>,
    ) -> TypedExpr {
        let e = self.check_expr_node(unit, id, expected);
        self.fold_expr(e)
    }

    fn check_expr_node(
        &mut self,
        unit: &CompilationUnit,
        id: ExprId,
        expected: Option<M2TypeId>,
    ) -> TypedExpr {
        let expr = unit.expr(id);
        let line = Self::line_of(&unit.line_map, expr.span);
        let err_expr = |ty: M2TypeId| TypedExpr {
            kind: TypedExprKind::Int(0),
            ty,
            line,
            span: expr.span,
        };
        match &expr.kind {
            ExprKind::Int { value, .. } => match i128::try_from(*value) {
                Ok(v) => TypedExpr {
                    kind: TypedExprKind::Int(v),
                    ty: self.types.ty_int_lit,
                    line,
                    span: expr.span,
                },
                Err(_) => {
                    self.error(
                        ErrorKind::Semantic,
                        expr.span,
                        "integer literal out of range",
                    );
                    err_expr(self.types.ty_error)
                }
            },
            ExprKind::Real(text) => {
                let width = expected
                    .and_then(|ty| self.types.real_width(ty))
                    .or_else(|| self.types.real_width(self.types.ty_longreal))
                    .unwrap();
                let Some(v) =
                    crate::badc_codegen::softfloat::F128::from_decimal(text, width.format())
                        .filter(|v| v.is_finite())
                else {
                    self.error(ErrorKind::Semantic, expr.span, "real literal out of range");
                    return err_expr(self.types.ty_error);
                };
                TypedExpr {
                    kind: TypedExprKind::Real(v),
                    ty: self.types.ty_real_lit,
                    line,
                    span: expr.span,
                }
            }
            ExprKind::RealProperty { ty, property } => {
                let (value, ty) = self.real_property(ty, property);
                self.const_to_expr(value, ty, expr.span, line)
            }
            ExprKind::Char(c) => TypedExpr {
                kind: TypedExprKind::Char(*c),
                ty: self.types.ty_char,
                line,
                span: expr.span,
            },
            ExprKind::String { value, .. } => {
                let ty = self.types.add(
                    M2TypeKind::StringLit {
                        len: value.len() as u64,
                    },
                    value.len() as u64 + 1,
                    1,
                );
                TypedExpr {
                    kind: TypedExprKind::String(value.clone()),
                    ty,
                    line,
                    span: expr.span,
                }
            }
            ExprKind::Paren(inner) => self.check_expr(unit, *inner, expected),
            ExprKind::Designator(d) => self.check_designator_expr(unit, d, line),
            ExprKind::Call { callee, args } => {
                self.check_call_expr(unit, callee, args, expected, expr.span, line)
            }
            ExprKind::Constructor { ty, elements } => {
                self.check_constructor_expr(unit, ty.as_ref(), elements, expected, expr.span, line)
            }
            ExprKind::OpenArrayCtor { elem_ty, elements } => {
                let arr_ty =
                    self.synthesize_open_array_ctor_type(unit, elem_ty, elements, expr.span);
                self.check_constructor_expr(unit, None, elements, Some(arr_ty), expr.span, line)
            }
            ExprKind::Unary { op, operand } => {
                let inner = self.check_expr(unit, *operand, expected);
                if inner.ty == self.types.ty_error {
                    return inner;
                }
                match op {
                    UnaryOp::Plus => {
                        if !self.types.is_integer(inner.ty)
                            && !self.types.is_real(inner.ty)
                            && !self.types.is_complex(inner.ty)
                        {
                            self.error(
                                ErrorKind::Type,
                                expr.span,
                                "unary '+' requires numeric operand",
                            );
                        }
                        inner
                    }
                    UnaryOp::Minus => {
                        if self.types.is_integer(inner.ty) {
                            let ty = inner.ty;
                            TypedExpr {
                                kind: TypedExprKind::Unary {
                                    op: TypedUnaryOp::IntNeg,
                                    operand: Box::new(inner),
                                },
                                ty,
                                line,
                                span: expr.span,
                            }
                        } else if self.types.is_real(inner.ty) {
                            let ty = inner.ty;
                            TypedExpr {
                                kind: TypedExprKind::Unary {
                                    op: TypedUnaryOp::RealNeg,
                                    operand: Box::new(inner),
                                },
                                ty,
                                line,
                                span: expr.span,
                            }
                        } else if self.types.is_complex(inner.ty) {
                            let ty = inner.ty;
                            TypedExpr {
                                kind: TypedExprKind::Unary {
                                    op: TypedUnaryOp::ComplexNeg,
                                    operand: Box::new(inner),
                                },
                                ty,
                                line,
                                span: expr.span,
                            }
                        } else if self.types.is_set(inner.ty) {
                            let ty = inner.ty;
                            TypedExpr {
                                kind: TypedExprKind::Unary {
                                    op: TypedUnaryOp::SetComplement,
                                    operand: Box::new(inner),
                                },
                                ty,
                                line,
                                span: expr.span,
                            }
                        } else {
                            self.error(
                                ErrorKind::Type,
                                expr.span,
                                "unary '-' requires numeric operand",
                            );
                            err_expr(self.types.ty_error)
                        }
                    }
                    UnaryOp::Not => {
                        if !self.types.is_boolean(inner.ty) && inner.ty != self.types.ty_error {
                            self.error(ErrorKind::Type, expr.span, "NOT requires BOOLEAN operand");
                        }
                        TypedExpr {
                            kind: TypedExprKind::Unary {
                                op: TypedUnaryOp::BoolNot,
                                operand: Box::new(inner),
                            },
                            ty: self.types.ty_boolean,
                            line,
                            span: expr.span,
                        }
                    }
                    UnaryOp::BitNot => {
                        if self.types.is_integer(inner.ty) {
                            let inner = self.type_literal(inner, expected);
                            let ty = inner.ty;
                            TypedExpr {
                                kind: TypedExprKind::Unary {
                                    op: TypedUnaryOp::BitNot,
                                    operand: Box::new(inner),
                                },
                                ty,
                                line,
                                span: expr.span,
                            }
                        } else if self.types.is_set(inner.ty) {
                            let ty = inner.ty;
                            TypedExpr {
                                kind: TypedExprKind::Unary {
                                    op: TypedUnaryOp::SetComplement,
                                    operand: Box::new(inner),
                                },
                                ty,
                                line,
                                span: expr.span,
                            }
                        } else {
                            self.error(
                                ErrorKind::Type,
                                expr.span,
                                "BNOT requires integer or SET operand",
                            );
                            err_expr(self.types.ty_error)
                        }
                    }
                }
            }
            ExprKind::Binary { op, lhs, rhs } => {
                self.check_binary_expr(unit, *op, *lhs, *rhs, expected, expr.span, line)
            }
        }
    }

    fn check_designator_expr(
        &mut self,
        unit: &CompilationUnit,
        d: &Designator,
        line: u32,
    ) -> TypedExpr {
        {
            if let Ok(q) = d.clone().into_qual_ident() {
                if let Some(sym) = self.lookup_qual_silent(&q) {
                    match sym {
                        Sym::Const { val, ty, .. } => {
                            return self.const_to_expr(val, ty, d.span, line);
                        }
                        Sym::Proc(pid) => {
                            let (is_local, sig) = {
                                let p = &self.procs[pid.index()];
                                (
                                    p.depth > 0,
                                    ProcSig {
                                        params: p
                                            .params
                                            .iter()
                                            .map(|pv| ParamSig {
                                                is_var: pv.is_var,
                                                allow_nil: pv.allow_nil,
                                                ty: pv.ty,
                                            })
                                            .collect(),
                                        return_type: p.return_type,
                                        optional_result: false,
                                    },
                                )
                            };
                            if is_local {
                                self.error(
                                    ErrorKind::Semantic,
                                    d.span,
                                    "local procedure cannot be used as a procedure value",
                                );
                            }
                            let pw = self.types.ptr_width;
                            let pty = self.types.add(M2TypeKind::Procedure(sig), pw, pw);
                            return TypedExpr {
                                kind: TypedExprKind::ProcAddr(pid),
                                ty: pty,
                                line,
                                span: d.span,
                            };
                        }
                        Sym::Builtin(_) => {
                            self.error(
                                ErrorKind::Semantic,
                                d.span,
                                "a standard procedure cannot be a procedure value",
                            );
                            return self.error_expr(d.span, line);
                        }
                        Sym::Foreign {
                            symbol,
                            sig,
                            is_variadic,
                            c_abi,
                            ..
                        } => {
                            let ty = self.foreign_proc_value_type(sig, is_variadic, c_abi, d.span);
                            return TypedExpr {
                                kind: TypedExprKind::ForeignProcAddr(symbol),
                                ty,
                                line,
                                span: d.span,
                            };
                        }
                        _ => {}
                    }
                } else if let Some((val, ty)) = self.lookup_magic_const(unit, &q, d.span) {
                    return self.const_to_expr(val, ty, d.span, line);
                }
            }
            // Check for selectors applied to a CONST aggregate or CONST string
            // (e.g. `arrConst[i]`, `recConst.field`, `Mod.arrConst[i]`).
            if !d.selectors.is_empty()
                && let Some(mut sym) = self.lookup(&d.base.name)
            {
                let mut sel_start = 0usize;
                while matches!(sym, Sym::Module(_) | Sym::SelfModule) {
                    if let Some(Selector::Field(f)) = d.selectors.get(sel_start) {
                        let next_opt = match sym {
                            Sym::Module(mid) => self.modules[mid].items.get(&f.name).cloned(),
                            Sym::SelfModule => self
                                .scopes
                                .first()
                                .and_then(|s| s.get(&f.name))
                                .filter(|s| !matches!(s, Sym::SelfModule))
                                .cloned(),
                            _ => None,
                        };
                        if let Some(next) = next_opt {
                            sel_start += 1;
                            sym = next;
                        } else {
                            break;
                        }
                    } else {
                        break;
                    }
                }
                if let Sym::Const { val, ty, .. } = sym
                    && sel_start < d.selectors.len()
                {
                    let base_lv = match val {
                        ConstVal::Aggregate(bytes) => Some(TypedLValue {
                            kind: TypedLValueKind::ConstData(bytes),
                            ty,
                            line,
                            span: d.base.span,
                        }),
                        ConstVal::String(s) => {
                            let mut bytes = s;
                            let len = bytes.len().max(1) as u64;
                            if bytes.is_empty() {
                                bytes.push(0);
                            }
                            let arr_ty = self.types.add(
                                M2TypeKind::Array {
                                    index: self.types.ty_cardinal,
                                    low: 0,
                                    len,
                                    elem: self.types.ty_char,
                                    elem_stride: 1,
                                },
                                len,
                                1,
                            );
                            Some(TypedLValue {
                                kind: TypedLValueKind::ConstData(bytes),
                                ty: arr_ty,
                                line,
                                span: d.base.span,
                            })
                        }
                        _ => None,
                    };
                    if let Some(mut lv) = base_lv {
                        for sel in &d.selectors[sel_start..] {
                            match self.apply_selector(unit, lv, sel, line) {
                                Some(next) => lv = next,
                                None => {
                                    return TypedExpr {
                                        kind: TypedExprKind::Int(0),
                                        ty: self.types.ty_error,
                                        line,
                                        span: d.span,
                                    };
                                }
                            }
                        }
                        return TypedExpr {
                            ty: lv.ty,
                            line: lv.line,
                            span: lv.span,
                            kind: TypedExprKind::Load(Box::new(lv)),
                        };
                    }
                }
            }
        }
        match self.check_lvalue(unit, d) {
            Some(lv) => TypedExpr {
                ty: lv.ty,
                line: lv.line,
                span: lv.span,
                kind: TypedExprKind::Load(Box::new(lv)),
            },
            None => TypedExpr {
                kind: TypedExprKind::Int(0),
                ty: self.types.ty_error,
                line,
                span: d.span,
            },
        }
    }

    pub(super) fn lookup_qual_silent(&self, q: &QualIdent) -> Option<Sym> {
        let mut cur = self.lookup(&q.parts[0].name)?;
        for part in &q.parts[1..] {
            match cur {
                Sym::Module(mid) => cur = self.modules[mid].items.get(&part.name)?.clone(),
                Sym::SelfModule => {
                    let next = self.scopes.first()?.get(&part.name)?;
                    if matches!(next, Sym::SelfModule) {
                        return None;
                    }
                    cur = next.clone();
                }
                _ => return None,
            }
        }
        Some(cur)
    }

    pub(super) fn lookup_magic_const(
        &mut self,
        unit: &CompilationUnit,
        q: &QualIdent,
        span: Span,
    ) -> Option<(ConstVal, M2TypeId)> {
        if q.parts.len() != 1 {
            return None;
        }
        match q.parts[0].name.as_str() {
            "__LINE__" => {
                let lc = unit.line_map.line_col_bytes(span.start);
                Some((ConstVal::Int(lc.line as i128), self.types.ty_cardinal))
            }
            "__COLUMN__" => {
                let lc = unit.line_map.line_col_bytes(span.start);
                Some((ConstVal::Int(lc.col as i128), self.types.ty_cardinal))
            }
            "__FILE__" => {
                let name = match &unit.kind {
                    UnitKind::Program(m) | UnitKind::Implementation(m) => m.name.name.clone(),
                    UnitKind::Definition(d) => d.name.name.clone(),
                };
                let ty = self.types.add(
                    M2TypeKind::StringLit {
                        len: name.len() as u64,
                    },
                    name.len() as u64 + 1,
                    1,
                );
                Some((ConstVal::String(name.into_bytes()), ty))
            }
            "__FUNCTION__" => {
                let name = self
                    .proc_stack
                    .last()
                    .map(|p| self.procs[p.id.index()].name.clone())
                    .or_else(|| self.prefix_stack.last().cloned())
                    .unwrap_or_default();
                let ty = self.types.add(
                    M2TypeKind::StringLit {
                        len: name.len() as u64,
                    },
                    name.len() as u64 + 1,
                    1,
                );
                Some((ConstVal::String(name.into_bytes()), ty))
            }
            _ => None,
        }
    }

    /// The constants of GNU Modula-2's Low* modules. As in GCC's
    /// m2builtins.cc, places counts decimal digits, and the exponents
    /// describe a significand in [1/2, 1). Use the target's real format.
    fn real_property(
        &mut self,
        ty: &QualIdent,
        property: &crate::m2::Ident,
    ) -> (ConstVal, M2TypeId) {
        use crate::badc_codegen::softfloat::F128;
        use crate::m2::types::RealWidth;

        let id = self.resolve_named_type(ty);
        let Some(width) = self.types.real_width(id) else {
            if id != self.types.ty_error {
                self.error(
                    ErrorKind::Type,
                    ty.span,
                    "floating-point property requires a real type",
                );
            }
            return (ConstVal::Int(0), self.types.ty_error);
        };
        let fmt = width.format();
        let max_exp = fmt.max_exponent();
        let integer = |v| (ConstVal::Int(v), self.types.ty_int_lit);
        let boolean = |v| (ConstVal::Bool(v), self.types.ty_boolean);
        match property.name.as_str() {
            "radix" => integer(2),
            "places" => integer(match width {
                RealWidth::F32 => 6,
                RealWidth::F64 => 15,
                RealWidth::F80 => 18,
                RealWidth::F128 => 33,
            }),
            "expoMin" => integer(i128::from(2 - max_exp)),
            "expoMax" => integer(i128::from(max_exp + 1)),
            "large" => (ConstVal::Real(width.max()), id),
            "small" => (
                ConstVal::Real(F128::from_hex(b"1", b"", i64::from(1 - max_exp), fmt)),
                id,
            ),
            "IEC559" => boolean(!width.wide()),
            "LIA1" | "ISO" | "IEEE" | "rounds" | "gUnderflow" | "exception" | "extend" => {
                boolean(true)
            }
            "nModes" => integer(1),
            name => {
                self.error(
                    ErrorKind::Semantic,
                    property.span,
                    format!("unknown floating-point property '{name}'"),
                );
                (ConstVal::Int(0), self.types.ty_error)
            }
        }
    }

    pub(super) fn const_to_expr(
        &self,
        val: ConstVal,
        ty: M2TypeId,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        let kind = match val {
            ConstVal::Int(n) => TypedExprKind::Int(n),
            ConstVal::Real(r) => TypedExprKind::Real(r),
            ConstVal::Complex(re, im) => {
                if ty == self.types.ty_complex_lit {
                    return TypedExpr {
                        kind: TypedExprKind::ComplexCtor {
                            re: Box::new(TypedExpr {
                                kind: TypedExprKind::Real(re),
                                ty: self.types.ty_real_lit,
                                line,
                                span,
                            }),
                            im: Box::new(TypedExpr {
                                kind: TypedExprKind::Real(im),
                                ty: self.types.ty_real_lit,
                                line,
                                span,
                            }),
                        },
                        ty,
                        line,
                        span,
                    };
                }
                let w = self.types.complex_width(ty).expect("a complex constant");
                let bytes = w.complex_bytes(re, im);
                TypedExprKind::ConstAggregate(bytes)
            }
            ConstVal::Char(c) => TypedExprKind::Char(c),
            ConstVal::Bool(b) => TypedExprKind::Bool(b),
            ConstVal::Set(bits) => TypedExprKind::Int(bits as i128),
            ConstVal::WideSet(words) => {
                let mut bytes = Vec::with_capacity(words.len() * 8);
                for w in words {
                    bytes.extend_from_slice(&w.to_le_bytes());
                }
                TypedExprKind::ConstAggregate(bytes)
            }
            ConstVal::String(s) => TypedExprKind::String(s),
            ConstVal::Nil => TypedExprKind::Nil,
            ConstVal::Aggregate(bytes) => TypedExprKind::ConstAggregate(bytes),
        };
        TypedExpr {
            kind,
            ty,
            line,
            span,
        }
    }

    fn check_call_expr(
        &mut self,
        unit: &CompilationUnit,
        callee: &Designator,
        args: &[ExprId],
        expected: Option<M2TypeId>,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        if let Ok(q) = callee.clone().into_qual_ident() {
            match self.lookup_qual_silent(&q) {
                Some(Sym::Builtin(b)) => {
                    return self.check_builtin_expr(unit, b, args, expected, span, line);
                }
                Some(Sym::Type(to)) if args.len() == 1 => {
                    // PIM type-transfer function `T(x)`.
                    let e = self.check_expr(unit, args[0], None);
                    let e = self.transfer_operand(e, to);
                    let from = e.ty;
                    let to_res = self.types.resolve_opaque(to);
                    let from_res = self.types.resolve_opaque(from);
                    let same_size = self.types.get(to_res).size == self.types.get(from_res).size;
                    let structured = self.types.is_structured(to_res)
                        || self.types.is_structured(from_res)
                        || self.types.is_string_lit(from_res);
                    let chars = self.types.base_type(from) == self.types.ty_char;
                    if structured && !same_size && !chars {
                        self.error(
                            ErrorKind::Type,
                            span,
                            "a type transfer to or from an array, record or string needs equal sizes",
                        );
                        return TypedExpr {
                            kind: TypedExprKind::Int(0),
                            ty: to,
                            line,
                            span,
                        };
                    }
                    let kind = if same_size
                        && (self.types.is_set(to_res)
                            || self.types.is_set(from_res)
                            || self.types.is_pointer(to_res)
                            || self.types.is_pointer(from_res)
                            || (structured && !chars))
                    {
                        TypedExprKind::BitCast {
                            expr: Box::new(e),
                            from,
                            to,
                        }
                    } else {
                        TypedExprKind::Convert {
                            expr: Box::new(e),
                            from,
                            to,
                        }
                    };
                    return TypedExpr {
                        kind,
                        ty: to,
                        line,
                        span,
                    };
                }
                _ => {}
            }
        }
        let Some((call_target, sig, default_arg)) = self.resolve_callee(unit, callee) else {
            return TypedExpr {
                kind: TypedExprKind::Int(0),
                ty: self.types.ty_error,
                line,
                span,
            };
        };
        let ret = match sig.return_type {
            Some(rt) => rt,
            None => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "proper procedure does not return a value",
                );
                self.types.ty_error
            }
        };
        let targs = self.check_call_args(unit, &sig.params, default_arg, &call_target, args, span);
        TypedExpr {
            kind: TypedExprKind::Call {
                callee: call_target,
                args: targs,
            },
            ty: ret,
            line,
            span,
        }
    }

    fn check_constructor_expr(
        &mut self,
        unit: &CompilationUnit,
        ty: Option<&QualIdent>,
        elements: &[ConstructorElement],
        expected: Option<M2TypeId>,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        // A set constructor without a type identifier is a BITSET (PIM4)
        // whatever set its context expects.
        let target_ty = match ty {
            Some(q) => self.resolve_named_type(q),
            None => expected
                .filter(|&e| {
                    let r = self.types.resolve_opaque(e);
                    matches!(
                        self.types.get(r).kind,
                        M2TypeKind::Array { .. } | M2TypeKind::Record { .. }
                    )
                })
                .unwrap_or(self.types.ty_bitset),
        };
        self.check_constructor_of(unit, target_ty, elements, span, line)
    }

    /// A component of a structured constructor; a constructor without a type
    /// identifier there is a value of the component's type.
    fn check_component(&mut self, unit: &CompilationUnit, id: ExprId, ty: M2TypeId) -> TypedExpr {
        let expr = unit.expr(id);
        if let ExprKind::Constructor { ty: None, elements } = &expr.kind {
            let line = Self::line_of(&unit.line_map, expr.span);
            let e = self.check_constructor_of(unit, ty, elements, expr.span, line);
            return self.fold_expr(e);
        }
        self.check_expr(unit, id, Some(ty))
    }

    fn check_constructor_of(
        &mut self,
        unit: &CompilationUnit,
        target_ty: M2TypeId,
        elements: &[ConstructorElement],
        span: Span,
        line: u32,
    ) -> TypedExpr {
        let resolved = self.types.resolve_opaque(target_ty);
        match self.types.get(resolved).kind.clone() {
            M2TypeKind::Set { base, low, .. } => {
                let mut tels = Vec::new();
                for el in elements {
                    match el {
                        ConstructorElement::Single(e) => {
                            let te = self.check_set_element(unit, *e, base);
                            tels.push(TypedSetElem::Single(te));
                        }
                        ConstructorElement::Range {
                            low: lo_e,
                            high: hi_e,
                            ..
                        } => {
                            let lo = self.check_set_element(unit, *lo_e, base);
                            let hi = self.check_set_element(unit, *hi_e, base);
                            tels.push(TypedSetElem::Range(lo, hi));
                        }
                        ConstructorElement::Repeated { span: rspan, .. } => {
                            self.error(
                                ErrorKind::Type,
                                *rspan,
                                "'BY' repetition is not allowed in set constructors",
                            );
                        }
                    }
                }
                TypedExpr {
                    kind: TypedExprKind::SetCtor {
                        low,
                        elements: tels,
                    },
                    ty: target_ty,
                    line,
                    span,
                }
            }
            M2TypeKind::Record { fields, .. } => {
                if elements.len() != fields.len() {
                    self.error(
                        ErrorKind::Semantic,
                        span,
                        format!(
                            "record constructor expects {} field(s), got {}",
                            fields.len(),
                            elements.len()
                        ),
                    );
                }
                let mut tfields = Vec::new();
                for (el, f) in elements.iter().zip(&fields) {
                    let ConstructorElement::Single(e) = el else {
                        self.error(ErrorKind::Type, span, "invalid record constructor element");
                        continue;
                    };
                    let val = self.check_component(unit, *e, f.ty);
                    let val = self.coerce_stored(val, f.ty);
                    tfields.push((f.offset, f.ty, f.packed, val));
                }
                TypedExpr {
                    kind: TypedExprKind::RecordCtor { fields: tfields },
                    ty: target_ty,
                    line,
                    span,
                }
            }
            M2TypeKind::Array {
                len,
                elem,
                elem_stride,
                ..
            } => {
                let is_char_arr = self.types.base_type(elem) == self.types.ty_char;
                if is_char_arr
                    && elements.len() == 1
                    && let ConstructorElement::Single(e_id) = elements[0]
                {
                    let val = self.check_expr(unit, e_id, None);
                    if matches!(self.types.get(val.ty).kind, M2TypeKind::StringLit { .. }) {
                        return self.coerce(val, target_ty);
                    }
                }
                let mut tels = Vec::new();
                let mut total = 0u64;
                for el in elements {
                    let (e_id, count) = match el {
                        ConstructorElement::Single(e) => (*e, 1u64),
                        ConstructorElement::Repeated { value, count, .. } => {
                            let c = self.const_ordinal(unit, *count).unwrap_or(0);
                            if c < 0 {
                                self.error(
                                    ErrorKind::Semantic,
                                    unit.expr(*count).span,
                                    "repetition count cannot be negative",
                                );
                                (*value, 0)
                            } else if let Ok(cu) = u64::try_from(c) {
                                (*value, cu)
                            } else {
                                self.error(
                                    ErrorKind::Semantic,
                                    unit.expr(*count).span,
                                    "repetition count exceeds array length",
                                );
                                (*value, 0)
                            }
                        }
                        ConstructorElement::Range { span: rspan, .. } => {
                            self.error(
                                ErrorKind::Type,
                                *rspan,
                                "range '..' is not allowed in array constructors",
                            );
                            continue;
                        }
                    };
                    let val = self.check_component(unit, e_id, elem);
                    if is_char_arr
                        && let TypedExprKind::String(ref s) = val.kind
                        && !s.is_empty()
                    {
                        let slen = s.len() as u64;
                        let added = count.checked_mul(slen);
                        if added.is_none_or(|a| a > len.saturating_sub(total)) {
                            self.error(
                                ErrorKind::Semantic,
                                span,
                                format!("array constructor exceeds expected length {len}"),
                            );
                            total = len.saturating_add(1);
                            break;
                        }
                        for _ in 0..count {
                            for &b in s.iter() {
                                tels.push((
                                    TypedExpr {
                                        kind: TypedExprKind::Char(u32::from(b)),
                                        ty: elem,
                                        line: val.line,
                                        span: val.span,
                                    },
                                    1,
                                ));
                            }
                        }
                        total += added.unwrap();
                        continue;
                    }
                    let val = self.coerce_stored(val, elem);
                    if count > len.saturating_sub(total) {
                        self.error(
                            ErrorKind::Semantic,
                            span,
                            format!("array constructor exceeds expected length {len}"),
                        );
                        total = len.saturating_add(1);
                        break;
                    }
                    tels.push((val, count));
                    total += count;
                }
                if is_char_arr && total < len {
                    tels.push((
                        TypedExpr {
                            kind: TypedExprKind::Char(0),
                            ty: elem,
                            line,
                            span,
                        },
                        len - total,
                    ));
                    total = len;
                }
                if total != len {
                    self.error(
                        ErrorKind::Semantic,
                        span,
                        format!("array constructor has {total} element(s), expected {len}"),
                    );
                }
                TypedExpr {
                    kind: TypedExprKind::ArrayCtor {
                        elem_ty: elem,
                        elem_stride,
                        elements: tels,
                    },
                    ty: target_ty,
                    line,
                    span,
                }
            }
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "type does not support value constructors",
                );
                TypedExpr {
                    kind: TypedExprKind::Int(0),
                    ty: self.types.ty_error,
                    line,
                    span,
                }
            }
        }
    }
}
