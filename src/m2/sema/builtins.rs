//! Standard functions and SYSTEM operations.

use super::{
    Box, Builtin, BuiltinCall, CompilationUnit, ConstVal, ErrorKind, ExprId, ExprKind, M2TypeId,
    M2TypeKind, OpenDimLen, Selector, Sema, Span, Sym, TypedArg, TypedBinaryOp, TypedExpr,
    TypedExprKind, Vec, format,
};

impl Sema {
    pub(super) fn check_builtin_expr(
        &mut self,
        unit: &CompilationUnit,
        b: Builtin,
        args: &[ExprId],
        expected: Option<M2TypeId>,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        let err = |ty: M2TypeId| TypedExpr {
            kind: TypedExprKind::Int(0),
            ty,
            line,
            span,
        };
        let call = BuiltinCall {
            unit,
            b,
            args,
            expected,
            span,
            line,
        };
        match b {
            Builtin::Abs => self.check_builtin_abs(call),
            Builtin::Cmplx => self.check_builtin_cmplx(call),
            Builtin::Re | Builtin::Im => self.check_builtin_re_im(call),
            Builtin::Cap => self.check_builtin_cap(call),
            Builtin::Chr => self.check_builtin_chr(call),
            Builtin::Ord => self.check_builtin_ord(call),
            Builtin::Odd => self.check_builtin_odd(call),
            Builtin::Min | Builtin::Max => self.check_builtin_min_max(call),
            Builtin::Size | Builtin::SysTSize | Builtin::SysTBitSize => {
                self.check_builtin_size(call)
            }
            Builtin::High => self.check_builtin_high(call),
            Builtin::Trunc | Builtin::Int => self.check_builtin_trunc_int(call),
            Builtin::Float | Builtin::LFloat | Builtin::FloatS | Builtin::FloatL => {
                self.check_builtin_float(call)
            }
            Builtin::Val | Builtin::Convert => self.check_builtin_val(call),
            Builtin::Len => self.check_builtin_len(call),
            Builtin::Length => self.check_builtin_length(call),
            Builtin::SysAdr => self.check_builtin_adr(call),
            Builtin::SysCast => self.check_builtin_cast(call),
            Builtin::SysAddAdr | Builtin::SysSubAdr => self.check_builtin_add_sub_adr(call),
            Builtin::SysDifAdr => self.check_builtin_dif_adr(call),
            Builtin::SysMakeAdr => self.check_builtin_make_adr(call),
            Builtin::SysRotate | Builtin::SysShift => self.check_builtin_rotate_shift(call),
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "proper procedure builtin cannot be used in an expression",
                );
                err(self.types.ty_error)
            }
        }
    }

    fn check_builtin_abs(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "ABS expects 1 argument");
            return err(self.types.ty_error);
        }
        let e = self.check_operand(unit, b, 0, args[0], None);
        if let Some(rty) = self.types.complex_component(e.ty) {
            return TypedExpr {
                kind: TypedExprKind::Abs(Box::new(e)),
                ty: rty,
                line,
                span,
            };
        }
        let ty = e.ty;
        TypedExpr {
            kind: TypedExprKind::Abs(Box::new(e)),
            ty,
            line,
            span,
        }
    }

    fn check_builtin_cmplx(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            expected,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        let (cty, comp_ty, re_arg, im_arg) = if args.len() == 2 {
            let hint = expected
                .filter(|&t| {
                    let t = self.types.resolve_opaque(t);
                    matches!(self.types.get(t).kind, M2TypeKind::Complex(_))
                })
                .and_then(|t| self.types.complex_component(t));
            let re0 = self.check_expr(unit, args[0], hint);
            let im0 = self.check_expr(unit, args[1], hint);
            let r_lit = matches!(
                self.types.get(re0.ty).kind,
                M2TypeKind::IntLit | M2TypeKind::RealLit
            );
            let i_lit = matches!(
                self.types.get(im0.ty).kind,
                M2TypeKind::IntLit | M2TypeKind::RealLit
            );
            if hint.is_none() && r_lit && i_lit {
                return TypedExpr {
                    kind: TypedExprKind::ComplexCtor {
                        re: Box::new(re0),
                        im: Box::new(im0),
                    },
                    ty: self.types.ty_complex_lit,
                    line,
                    span,
                };
            }
            // Typed real operands share one type, which gives the components;
            // the expected type's components type only a pair of literals.
            let typed: Vec<M2TypeId> = [(re0.ty, r_lit), (im0.ty, i_lit)]
                .into_iter()
                .filter(|&(_, lit)| !lit)
                .map(|(t, _)| self.types.base_type(t))
                .filter(|&t| self.types.is_real(t))
                .collect();
            let comp_ty = match typed[..] {
                [a, b] if !self.types.same_type(a, b) => {
                    let name = |t| self.types.real_type_name(t).unwrap_or("real");
                    let msg = format!(
                        "CMPLX operands of types {} and {}; convert one with VAL or use CMPLX(T, re, im)",
                        name(a),
                        name(b)
                    );
                    self.error(ErrorKind::Type, span, msg);
                    return err(self.types.ty_error);
                }
                [a, ..] => a,
                [] => hint.unwrap_or(self.types.ty_longreal),
            };
            let cty = self
                .types
                .complex_of(comp_ty)
                .unwrap_or(self.types.ty_error);
            let re = self.coerce(re0, comp_ty);
            let im = self.coerce(im0, comp_ty);
            return TypedExpr {
                kind: TypedExprKind::ComplexCtor {
                    re: Box::new(re),
                    im: Box::new(im),
                },
                ty: cty,
                line,
                span,
            };
        } else if args.len() == 3 {
            let cty = self.resolve_type_arg(unit, args[0]);
            let comp_ty = match self.types.complex_component(cty) {
                Some(t) => t,
                None => {
                    self.error(
                        ErrorKind::Type,
                        unit.expr(args[0]).span,
                        "first argument of CMPLX must be COMPLEX or LONGCOMPLEX",
                    );
                    return err(self.types.ty_error);
                }
            };
            (cty, comp_ty, args[1], args[2])
        } else {
            self.error(ErrorKind::Semantic, span, "CMPLX expects 2 or 3 arguments");
            return err(self.types.ty_error);
        };
        let re = self.check_expr(unit, re_arg, Some(comp_ty));
        let re = self.coerce(re, comp_ty);
        let im = self.check_expr(unit, im_arg, Some(comp_ty));
        let im = self.coerce(im, comp_ty);
        TypedExpr {
            kind: TypedExprKind::ComplexCtor {
                re: Box::new(re),
                im: Box::new(im),
            },
            ty: cty,
            line,
            span,
        }
    }

    fn check_builtin_re_im(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "RE/IM expects 1 argument");
            return err(self.types.ty_error);
        }
        let e = self.check_expr(unit, args[0], None);
        let rty = match self.types.complex_component(e.ty) {
            Some(t) => t,
            None => {
                self.error(ErrorKind::Type, e.span, "RE/IM expects complex operand");
                return err(self.types.ty_error);
            }
        };
        let kind = if b == Builtin::Re {
            TypedExprKind::ComplexRe(Box::new(e))
        } else {
            TypedExprKind::ComplexIm(Box::new(e))
        };
        TypedExpr {
            kind,
            ty: rty,
            line,
            span,
        }
    }

    fn check_builtin_cap(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "CAP expects 1 argument");
            return err(self.types.ty_char);
        }
        let e = self.check_operand(unit, b, 0, args[0], Some(self.types.ty_char));
        let e = self.coerce(e, self.types.ty_char);
        TypedExpr {
            kind: TypedExprKind::Cap(Box::new(e)),
            ty: self.types.ty_char,
            line,
            span,
        }
    }

    fn check_builtin_chr(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "CHR expects 1 argument");
            return err(self.types.ty_char);
        }
        let e = self.check_operand(unit, b, 0, args[0], None);
        let from = e.ty;
        TypedExpr {
            kind: TypedExprKind::Convert {
                expr: Box::new(e),
                from,
                to: self.types.ty_char,
            },
            ty: self.types.ty_char,
            line,
            span,
        }
    }

    fn check_builtin_ord(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "ORD expects 1 argument");
            return err(self.types.ty_cardinal);
        }
        let e = self.check_operand(unit, b, 0, args[0], None);
        let from = e.ty;
        TypedExpr {
            kind: TypedExprKind::Convert {
                expr: Box::new(e),
                from,
                to: self.types.ty_cardinal,
            },
            ty: self.types.ty_cardinal,
            line,
            span,
        }
    }

    fn check_builtin_odd(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "ODD expects 1 argument");
            return err(self.types.ty_boolean);
        }
        let e = self.check_operand(unit, b, 0, args[0], None);
        TypedExpr {
            kind: TypedExprKind::Odd(Box::new(e)),
            ty: self.types.ty_boolean,
            line,
            span,
        }
    }

    fn check_builtin_min_max(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "MIN/MAX expects 1 argument");
            return err(self.types.ty_error);
        }
        let tid = self.resolve_type_or_var_type(unit, args[0]);
        let (v, ty) = self.eval_min_max(tid, b == Builtin::Max, span);
        self.const_to_expr(v, ty, span, line)
    }

    fn check_builtin_size(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(
                ErrorKind::Semantic,
                span,
                "SIZE/TSIZE/TBITSIZE expects 1 argument",
            );
            return err(self.types.ty_cardinal);
        }
        let tid = if b == Builtin::Size
            && let ExprKind::Designator(d) = &unit.expr(args[0]).kind
            && d.clone()
                .into_qual_ident()
                .ok()
                .and_then(|q| self.lookup_qual_silent(&q))
                .is_none_or(|sym| !matches!(sym, Sym::Type(_) | Sym::Const { .. }))
        {
            let Some(lv) = self.check_lvalue(unit, d) else {
                return err(self.types.ty_error);
            };
            let lv_ty = self.types.resolve_opaque(lv.ty);
            if let M2TypeKind::OpenArray { dims, elem } = self.types.get(lv_ty).kind {
                let dim_lens = self.open_array_dims_of(&lv, dims);
                let et = self.types.get(self.types.resolve_opaque(elem));
                let elem_stride = et.size.next_multiple_of(et.align.max(1)).max(1);
                let mut acc = TypedExpr {
                    kind: TypedExprKind::Int(elem_stride as i128),
                    ty: self.types.ty_cardinal,
                    line,
                    span,
                };
                for dim in dim_lens {
                    let hi = TypedExpr {
                        kind: TypedExprKind::OpenHigh(dim),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                    let one = TypedExpr {
                        kind: TypedExprKind::Int(1),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                    let len_e = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: TypedBinaryOp::IntAdd,
                            lhs: Box::new(hi),
                            rhs: Box::new(one),
                        },
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                    acc = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: TypedBinaryOp::IntMul,
                            lhs: Box::new(acc),
                            rhs: Box::new(len_e),
                        },
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                }
                return acc;
            }
            lv.ty
        } else {
            self.resolve_type_or_var_type(unit, args[0])
        };
        let sz = self.types.get(tid).size;
        let val = if b == Builtin::SysTBitSize {
            sz * 8
        } else {
            sz
        };
        TypedExpr {
            kind: TypedExprKind::Int(val as i128),
            ty: if self.dialect.gm2() && val > u64::from(u32::MAX) {
                self.types.ty_longcard
            } else {
                self.types.ty_cardinal
            },
            line,
            span,
        }
    }

    fn check_builtin_high(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "HIGH expects 1 array argument");
            return err(self.types.ty_cardinal);
        }
        let is_const_root = if let ExprKind::Designator(d) = &unit.expr(args[0]).kind {
            let mut sym = self.lookup(&d.base.name);
            let mut sel_idx = 0usize;
            while let Some(Sym::Module(mid)) = sym {
                if let Some(Selector::Field(f)) = d.selectors.get(sel_idx) {
                    sym = self.modules[mid].items.get(&f.name).cloned();
                    sel_idx += 1;
                } else {
                    break;
                }
            }
            matches!(sym, Some(Sym::Const { .. }))
        } else {
            true
        };
        if is_const_root {
            let e = self.check_expr(unit, args[0], None);
            let ety = self.types.resolve_opaque(e.ty);
            match self.types.get(ety).kind {
                M2TypeKind::Array { len, .. } => {
                    return TypedExpr {
                        kind: TypedExprKind::Int(len.saturating_sub(1) as i128),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                }
                // A string constant carries the nul GNU Modula-2 appends.
                M2TypeKind::StringLit { len } => {
                    return TypedExpr {
                        kind: TypedExprKind::Int(len as i128),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                }
                _ => {}
            }
        } else if let Some(lv) = self.check_arg_lvalue(unit, args[0]) {
            let lv_ty = self.types.resolve_opaque(lv.ty);
            match self.types.get(lv_ty).kind {
                M2TypeKind::Array { len, .. } => {
                    return TypedExpr {
                        kind: TypedExprKind::Int(len.saturating_sub(1) as i128),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                }
                M2TypeKind::OpenArray { dims, .. } => {
                    let dim_lens = self.open_array_dims_of(&lv, dims);
                    return TypedExpr {
                        kind: TypedExprKind::OpenHigh(dim_lens[0].clone()),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                }
                _ => {}
            }
        }
        self.error(ErrorKind::Type, span, "HIGH requires an array designator");
        err(self.types.ty_cardinal)
    }

    fn check_builtin_trunc_int(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "TRUNC/INT expects 1 argument");
            return err(self.types.ty_integer);
        }
        let e = self.check_operand(unit, b, 0, args[0], None);
        let from = e.ty;
        TypedExpr {
            kind: TypedExprKind::Convert {
                expr: Box::new(e),
                from,
                to: self.types.ty_integer,
            },
            ty: self.types.ty_integer,
            line,
            span,
        }
    }

    fn check_builtin_float(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(
                ErrorKind::Semantic,
                span,
                format!("{} expects 1 argument", b.name()),
            );
            return err(self.types.ty_real);
        }
        let to = match b {
            Builtin::Float => self.types.ty_real,
            Builtin::FloatS => self.types.ty_shortreal,
            Builtin::LFloat | Builtin::FloatL => self.types.ty_longreal,
            _ => unreachable!(),
        };
        let e = self.check_operand(unit, b, 0, args[0], None);
        let from = e.ty;
        TypedExpr {
            kind: TypedExprKind::Convert {
                expr: Box::new(e),
                from,
                to,
            },
            ty: to,
            line,
            span,
        }
    }

    fn check_builtin_val(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let name = call.b.name();
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 2 {
            self.error(
                ErrorKind::Semantic,
                span,
                format!("{name} expects 2 arguments"),
            );
            return err(self.types.ty_error);
        }
        let to = self.resolve_type_arg(unit, args[0]);
        let e = self.check_expr(unit, args[1], None);
        let e = self.scalar_operand(e);
        let from = e.ty;
        // VAL converts a value; an array, a record or a string is no value it converts.
        if self.types.is_structured(to)
            || self.types.is_structured(from)
            || self.types.is_string_lit(from)
        {
            self.error(
                ErrorKind::Type,
                span,
                format!("{name} takes no array, record or string"),
            );
            return err(to);
        }
        TypedExpr {
            kind: TypedExprKind::Convert {
                expr: Box::new(e),
                from,
                to,
            },
            ty: to,
            line,
            span,
        }
    }

    fn check_builtin_len(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.is_empty() || args.len() > 2 {
            self.error(ErrorKind::Semantic, span, "LEN expects 1 or 2 arguments");
            return err(self.types.ty_cardinal);
        }
        let dim = if let Some(&d_id) = args.get(1) {
            self.const_ordinal(unit, d_id).unwrap_or(0).max(0) as u32
        } else {
            0
        };
        let type_name = match &unit.expr(args[0]).kind {
            ExprKind::Designator(d) => d
                .clone()
                .into_qual_ident()
                .ok()
                .and_then(|q| self.lookup_qual_silent(&q)),
            _ => None,
        };
        let ty = if let Some(Sym::Type(ty)) = type_name {
            ty
        } else {
            let value = self.check_expr(unit, args[0], None);
            if value.ty == self.types.ty_error {
                return err(self.types.ty_cardinal);
            }
            if let TypedExprKind::String(s) = &value.kind {
                return TypedExpr {
                    kind: TypedExprKind::Int(s.len() as i128 + 1),
                    ty: self.types.ty_cardinal,
                    line,
                    span,
                };
            }
            if let M2TypeKind::OpenArray { dims, .. } =
                self.types.get(self.types.resolve_opaque(value.ty)).kind
                && dim < dims
                && let TypedExprKind::Load(lv) = value.kind
            {
                let all = self.open_array_dims_of(&lv, dims);
                let hi = all
                    .get(dim as usize)
                    .cloned()
                    .unwrap_or(OpenDimLen::Const(0));
                let hi_expr = TypedExpr {
                    kind: TypedExprKind::OpenHigh(hi),
                    ty: self.types.ty_cardinal,
                    line,
                    span,
                };
                let one = TypedExpr {
                    kind: TypedExprKind::Int(1),
                    ty: self.types.ty_cardinal,
                    line,
                    span,
                };
                return TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: TypedBinaryOp::IntAdd,
                        lhs: Box::new(hi_expr),
                        rhs: Box::new(one),
                    },
                    ty: self.types.ty_cardinal,
                    line,
                    span,
                };
            }
            value.ty
        };
        let mut cur = self.types.resolve_opaque(ty);
        for _ in 0..dim {
            let M2TypeKind::Array { elem, .. } = self.types.get(cur).kind else {
                break;
            };
            cur = self.types.resolve_opaque(elem);
        }
        if let M2TypeKind::Array { len, .. } = self.types.get(cur).kind {
            return TypedExpr {
                kind: TypedExprKind::Int(len as i128),
                ty: self.types.ty_cardinal,
                line,
                span,
            };
        }
        self.error(
            ErrorKind::Type,
            span,
            "LEN requires an array or string argument",
        );
        err(self.types.ty_cardinal)
    }

    fn check_builtin_length(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "LENGTH expects 1 argument");
            return err(self.types.ty_cardinal);
        }
        let ast_arg = unit.expr(args[0]);
        if let ExprKind::String { value, .. } = &ast_arg.kind {
            return TypedExpr {
                kind: TypedExprKind::Int(value.len() as i128),
                ty: self.types.ty_cardinal,
                line,
                span,
            };
        }
        let TypedArg::OpenArray { source, dims, .. } =
            self.check_open_array_arg(unit, args[0], 1, self.types.ty_char, false, true)
        else {
            return err(self.types.ty_cardinal);
        };
        TypedExpr {
            kind: TypedExprKind::Length {
                source,
                high: dims[0].clone(),
            },
            ty: self.types.ty_cardinal,
            line,
            span,
        }
    }

    fn check_builtin_adr(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "SYSTEM.ADR expects 1 argument");
            return err(self.types.ty_address);
        }
        if let ExprKind::String { value, .. } = &unit.expr(args[0]).kind {
            return TypedExpr {
                kind: TypedExprKind::String(value.clone()),
                ty: self.types.ty_address,
                line,
                span,
            };
        }
        if let ExprKind::Designator(d) = &unit.expr(args[0]).kind
            && let Ok(q) = d.clone().into_qual_ident()
        {
            if let Some(sym) = self.lookup_qual_silent(&q) {
                match sym {
                    Sym::Proc(pid) => {
                        return TypedExpr {
                            kind: TypedExprKind::ProcAddr(pid),
                            ty: self.types.ty_address,
                            line,
                            span,
                        };
                    }
                    Sym::Foreign { symbol, .. } => {
                        return TypedExpr {
                            kind: TypedExprKind::ForeignProcAddr(symbol),
                            ty: self.types.ty_address,
                            line,
                            span,
                        };
                    }
                    Sym::Const {
                        val: ConstVal::String(s),
                        ..
                    } => {
                        return TypedExpr {
                            kind: TypedExprKind::String(s),
                            ty: self.types.ty_address,
                            line,
                            span,
                        };
                    }
                    Sym::Const {
                        val: ConstVal::Aggregate(bytes),
                        ..
                    } => {
                        return TypedExpr {
                            kind: TypedExprKind::ConstAggregate(bytes),
                            ty: self.types.ty_address,
                            line,
                            span,
                        };
                    }
                    _ => {}
                }
            } else if let Some((ConstVal::String(s), _)) = self.lookup_magic_const(unit, &q, d.span)
            {
                return TypedExpr {
                    kind: TypedExprKind::String(s),
                    ty: self.types.ty_address,
                    line,
                    span,
                };
            }
        }
        match self.check_arg_lvalue(unit, args[0]) {
            Some(lv) if lv.packed().is_some() => {
                self.error(
                    ErrorKind::Type,
                    lv.span,
                    "cannot take the address of a bit-packed field",
                );
                err(self.types.ty_address)
            }
            Some(lv) => TypedExpr {
                kind: TypedExprKind::AddrOf(Box::new(lv)),
                ty: self.types.ty_address,
                line,
                span,
            },
            None => err(self.types.ty_address),
        }
    }

    /// GNU Modula-2's CAST compares the byte width of a set's elements,
    /// excluding padding. BITSET and sets fitting in CARDINAL are scalar
    /// operands for this check, even when our storage uses a larger word.
    fn gm2_cast_width(&self, ty: M2TypeId) -> (u64, bool) {
        let ty = self.types.resolve_opaque(ty);
        let scalar = self.types.get(self.types.ty_cardinal).size;
        if ty == self.types.ty_bitset {
            (scalar, false)
        } else if let Some((low, high, _)) = self.types.set_info(ty) {
            let bytes = (high.abs_diff(low) + 1).div_ceil(8) as u64;
            (bytes, bytes > scalar)
        } else {
            (self.types.get(ty).size, false)
        }
    }

    fn check_builtin_cast(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 2 {
            self.error(ErrorKind::Semantic, span, "SYSTEM.CAST expects 2 arguments");
            return err(self.types.ty_error);
        }
        let to = self.resolve_type_arg(unit, args[0]);
        let e = self.check_expr(unit, args[1], None);
        let e = self.scalar_operand(e);
        let e = self.transfer_operand(e, to);
        let from = e.ty;
        if self.dialect == super::Dialect::Gm2Iso
            && (self.types.is_set(from) || self.types.is_set(to))
            && from != self.types.ty_error
            && to != self.types.ty_error
            && !super::fold::is_constant_node(&e.kind)
        {
            let (src, src_set) = self.gm2_cast_width(from);
            let (dst, dst_set) = self.gm2_cast_width(to);
            if (src_set || dst_set) && src != dst {
                self.error(
                    ErrorKind::Type,
                    span,
                    format!("SYSTEM.CAST involving a non-scalar set requires equal widths, got {src} and {dst} bytes"),
                );
                return err(self.types.ty_error);
            }
        }
        TypedExpr {
            kind: TypedExprKind::BitCast {
                expr: Box::new(e),
                from,
                to,
            },
            ty: to,
            line,
            span,
        }
    }

    fn check_builtin_add_sub_adr(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 2 {
            self.error(
                ErrorKind::Semantic,
                span,
                "SYSTEM.ADDADR/SUBADR expects 2 arguments",
            );
            return err(self.types.ty_address);
        }
        let a = self.check_expr(unit, args[0], Some(self.types.ty_address));
        let a = self.coerce(a, self.types.ty_address);
        let n = self.check_expr(unit, args[1], Some(self.types.ty_longcard));
        let n = self.coerce(n, self.types.ty_longcard);
        let op = if b == Builtin::SysAddAdr {
            TypedBinaryOp::IntAdd
        } else {
            TypedBinaryOp::IntSub
        };
        TypedExpr {
            kind: TypedExprKind::Binary {
                op,
                lhs: Box::new(a),
                rhs: Box::new(n),
            },
            ty: self.types.ty_address,
            line,
            span,
        }
    }

    fn check_builtin_dif_adr(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 2 {
            self.error(
                ErrorKind::Semantic,
                span,
                "SYSTEM.DIFADR expects 2 arguments",
            );
            return err(self.types.ty_integer);
        }
        let a = self.check_expr(unit, args[0], Some(self.types.ty_address));
        let a = self.coerce(a, self.types.ty_address);
        let rhs = self.check_expr(unit, args[1], Some(self.types.ty_address));
        let rhs = self.coerce(rhs, self.types.ty_address);
        let difference = TypedExpr {
            kind: TypedExprKind::Binary {
                op: TypedBinaryOp::IntSub,
                lhs: Box::new(a),
                rhs: Box::new(rhs),
            },
            ty: self.types.ty_longint,
            line,
            span,
        };
        // ISO 10514-1 SYSTEM declares the result INTEGER; a difference
        // outside it fails the conversion's range check.
        TypedExpr {
            kind: TypedExprKind::Convert {
                expr: Box::new(difference),
                from: self.types.ty_longint,
                to: self.types.ty_integer,
            },
            ty: self.types.ty_integer,
            line,
            span,
        }
    }

    fn check_builtin_make_adr(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(
                ErrorKind::Semantic,
                span,
                "SYSTEM.MAKEADR expects 1 argument",
            );
            return err(self.types.ty_address);
        }
        let e = self.check_expr(unit, args[0], Some(self.types.ty_longcard));
        let e = self.type_literal(e, Some(self.types.ty_longcard));
        let from = e.ty;
        TypedExpr {
            kind: TypedExprKind::Convert {
                expr: Box::new(e),
                from,
                to: self.types.ty_address,
            },
            ty: self.types.ty_address,
            line,
            span,
        }
    }

    fn check_builtin_rotate_shift(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 2 {
            self.error(
                ErrorKind::Semantic,
                span,
                "SYSTEM.ROTATE/SHIFT expects 2 arguments",
            );
            return err(self.types.ty_bitset);
        }
        let s = self.check_expr(unit, args[0], None);
        let shift = self.check_expr(unit, args[1], Some(self.types.ty_integer));
        let shift = self.coerce(shift, self.types.ty_integer);
        let sty = s.ty;
        let bits = match self.types.set_info(sty) {
            Some((lo, hi, _)) => (hi - lo + 1).max(1) as u64,
            _ => {
                self.error(
                    ErrorKind::Type,
                    s.span,
                    "SYSTEM.ROTATE/SHIFT expects a SET operand",
                );
                return err(self.types.ty_bitset);
            }
        };
        // GNU Modula-2 accepts both boundary counts. The relevant width
        // counts set elements, excluding any padding in the storage.
        if self.dialect.gm2()
            && let TypedExprKind::Int(n) = shift.kind
            && shift.ty != self.types.ty_error
            && n.unsigned_abs() > u128::from(bits)
        {
            let name = if b == Builtin::SysRotate {
                "ROTATE"
            } else {
                "SHIFT"
            };
            self.warn(
                ErrorKind::RangeException,
                shift.span,
                format!("SYSTEM.{name} count {n} is outside the set's range -{bits}..{bits}"),
            );
        }
        TypedExpr {
            kind: TypedExprKind::SetShift {
                set: Box::new(s),
                shift: Box::new(shift),
                bits,
                rotate: b == Builtin::SysRotate,
            },
            ty: sty,
            line,
            span,
        }
    }
}
