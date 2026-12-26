//! Callees, foreign primitives and argument passing.

use super::{
    Box, ByteHighInfo, Callee, CompilationUnit, ConstVal, Designator, ErrorKind, ExprId, ExprKind,
    ExternPrim, M2TypeId, M2TypeKind, OpenArraySource, OpenDimLen, ParamSig, ProcSig, RealWidth,
    Relating, Sema, Span, StaticLinkSource, Sym, TypedArg, TypedExpr, TypedExprKind, TypedLValue,
    TypedLValueKind, UpvalueTarget, Vec, c_escaped, format,
};

impl Sema {
    fn extern_prim_sig(&self, prim: ExternPrim) -> ProcSig {
        let vp = |ty: M2TypeId| ParamSig {
            is_var: false,
            allow_nil: false,
            ty,
        };
        match prim {
            ExternPrim::Malloc => ProcSig {
                params: alloc::vec![vp(self.types.ty_longcard)],
                return_type: Some(self.types.ty_address),
                optional_result: false,
            },
            ExternPrim::Free => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::PutChar | ExternPrim::Exit => ProcSig {
                params: alloc::vec![vp(self.types.ty_integer)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::GetChar => ProcSig {
                params: Vec::new(),
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
            ExternPrim::Fflush => ProcSig {
                params: Vec::new(),
                return_type: None,
                optional_result: false,
            },
            ExternPrim::FOpen => ProcSig {
                params: alloc::vec![vp(self.types.ty_address), vp(self.types.ty_address)],
                return_type: Some(self.types.ty_address),
                optional_result: false,
            },
            ExternPrim::FClose => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
            ExternPrim::FGetC => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
            ExternPrim::FPutC => ProcSig {
                params: alloc::vec![vp(self.types.ty_integer), vp(self.types.ty_address)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::FRead | ExternPrim::FWrite => ProcSig {
                params: alloc::vec![
                    vp(self.types.ty_address),
                    vp(self.types.ty_longcard),
                    vp(self.types.ty_longcard),
                    vp(self.types.ty_address),
                ],
                return_type: Some(self.types.ty_longcard),
                optional_result: false,
            },
            ExternPrim::FSeek => ProcSig {
                params: alloc::vec![
                    vp(self.types.ty_address),
                    vp(self.types.ty_longint),
                    vp(self.types.ty_integer),
                ],
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
            ExternPrim::FTell => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: Some(self.types.ty_longint),
                optional_result: false,
            },
            ExternPrim::FflushStream => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::Sqrt => ProcSig {
                params: alloc::vec![vp(self.types.ty_longreal)],
                return_type: Some(self.types.ty_longreal),
                optional_result: false,
            },
            ExternPrim::ExcAllocSource
            | ExternPrim::ExcCurrentNumber
            | ExternPrim::ExcCurrentSource
            | ExternPrim::ArgCount => ProcSig {
                params: Vec::new(),
                return_type: Some(self.types.ty_cardinal),
                optional_result: false,
            },
            ExternPrim::ExcIsHandling => ProcSig {
                params: Vec::new(),
                return_type: Some(self.types.ty_boolean),
                optional_result: false,
            },
            ExternPrim::ExcThrow => ProcSig {
                params: alloc::vec![vp(self.types.ty_integer)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::ExcRaise => ProcSig {
                params: alloc::vec![
                    vp(self.types.ty_cardinal),
                    vp(self.types.ty_cardinal),
                    vp(self.types.ty_address),
                    vp(self.types.ty_cardinal),
                ],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::ExcGetMessage => ProcSig {
                params: alloc::vec![vp(self.types.ty_address), vp(self.types.ty_cardinal)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::ArgGet => ProcSig {
                params: alloc::vec![
                    vp(self.types.ty_cardinal),
                    vp(self.types.ty_address),
                    vp(self.types.ty_cardinal),
                ],
                return_type: Some(self.types.ty_cardinal),
                optional_result: false,
            },
            ExternPrim::CoroInit => ProcSig {
                params: alloc::vec![
                    vp(self.types.ty_address),
                    vp(self.types.ty_proc),
                    vp(self.types.ty_address),
                    vp(self.types.ty_longcard),
                ],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::CoroSwitch => ProcSig {
                params: alloc::vec![vp(self.types.ty_address), vp(self.types.ty_address)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::ProtGet => ProcSig {
                params: Vec::new(),
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
            ExternPrim::ProtSet => ProcSig {
                params: alloc::vec![vp(self.types.ty_integer)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::M2Trap => ProcSig {
                params: alloc::vec![vp(self.types.ty_cardinal)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::Time => ProcSig {
                params: Vec::new(),
                return_type: Some(self.types.ty_longint),
                optional_result: false,
            },
            ExternPrim::TermIsTerminating | ExternPrim::TermHasHalted => ProcSig {
                params: Vec::new(),
                return_type: Some(self.types.ty_boolean),
                optional_result: false,
            },
            ExternPrim::StrLen => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: Some(self.types.ty_cardinal),
                optional_result: false,
            },
            ExternPrim::WriteFd => ProcSig {
                params: alloc::vec![
                    vp(self.types.ty_integer),
                    vp(self.types.ty_address),
                    vp(self.types.ty_longcard)
                ],
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
            ExternPrim::FileNo => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
        }
    }

    /// The procedure type of a separately compiled procedure used as a value.
    /// A call through a procedure type passes each open array with its HIGH
    /// and no variadic tail, so a variadic procedure and a C-ABI procedure
    /// with an open-array parameter have no such type.
    pub(super) fn foreign_proc_value_type(
        &mut self,
        sig: ProcSig,
        is_variadic: bool,
        c_abi: bool,
        span: Span,
    ) -> M2TypeId {
        let open_array = |p: &ParamSig| {
            let ty = self.types.resolve_opaque(p.ty);
            matches!(self.types.get(ty).kind, M2TypeKind::OpenArray { .. })
        };
        if is_variadic || (c_abi && sig.params.iter().any(open_array)) {
            self.error(
                ErrorKind::Semantic,
                span,
                "a variadic procedure or a C procedure with an open-array parameter \
                 cannot be a procedure value",
            );
            return self.types.ty_error;
        }
        let pw = self.types.ptr_width;
        self.types.add(M2TypeKind::Procedure(sig), pw, pw)
    }

    /// The callee and signature of a procedure symbol: one declared in this
    /// compilation, called directly, or one a separately compiled module
    /// defines.
    /// The call target `sym` names, its signature, and its optional
    /// parameter's default.
    pub(super) fn callee_of_sym(&self, sym: Sym) -> Option<(Callee, ProcSig, Option<ConstVal>)> {
        match sym {
            Sym::Foreign {
                symbol,
                sig,
                is_variadic,
                c_abi,
                c_escapes,
                default_arg,
            } => Some((
                Callee::Foreign {
                    symbol,
                    sig: sig.clone(),
                    is_variadic,
                    c_abi,
                    c_escapes,
                },
                sig,
                default_arg,
            )),
            Sym::Proc(pid) => {
                let p = &self.procs[pid.index()];
                let sig = ProcSig {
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
                    optional_result: p.optional_result,
                };
                let target_depth = p.depth;
                let static_link = if target_depth == 0 {
                    StaticLinkSource::None
                } else {
                    let cur_depth = self.proc_stack.last().map_or(0, |c| c.depth);
                    if target_depth == cur_depth + 1 {
                        StaticLinkSource::CurrentFrame
                    } else if cur_depth >= target_depth {
                        StaticLinkSource::Walk(cur_depth - target_depth)
                    } else {
                        StaticLinkSource::None
                    }
                };
                Some((
                    Callee::Direct {
                        proc: pid,
                        static_link,
                    },
                    sig,
                    self.procs[pid.index()].default_arg.clone(),
                ))
            }
            _ => None,
        }
    }

    pub(super) fn resolve_callee(
        &mut self,
        unit: &CompilationUnit,
        callee: &Designator,
    ) -> Option<(Callee, ProcSig, Option<ConstVal>)> {
        if let Ok(q) = callee.clone().into_qual_ident() {
            match self.lookup_qual_silent(&q) {
                Some(Sym::Extern(prim)) => {
                    if matches!(
                        prim,
                        ExternPrim::ExcAllocSource
                            | ExternPrim::ExcRaise
                            | ExternPrim::ExcThrow
                            | ExternPrim::ExcCurrentNumber
                            | ExternPrim::ExcCurrentSource
                            | ExternPrim::ExcIsHandling
                            | ExternPrim::ExcGetMessage
                    ) {
                        self.uses_exceptions = true;
                    }
                    if matches!(prim, ExternPrim::ArgCount | ExternPrim::ArgGet) {
                        self.uses_args = true;
                    }
                    if matches!(prim, ExternPrim::ProtGet | ExternPrim::ProtSet) {
                        self.uses_protection = true;
                    }
                    if matches!(
                        prim,
                        ExternPrim::TermIsTerminating | ExternPrim::TermHasHalted
                    ) {
                        self.uses_termination = true;
                    }
                    return Some((Callee::Extern(prim), self.extern_prim_sig(prim), None));
                }
                Some(sym @ (Sym::Foreign { .. } | Sym::Proc(_))) => {
                    return self.callee_of_sym(sym);
                }
                Some(Sym::Const { ty, .. }) => {
                    if ty != self.types.ty_error {
                        self.error(
                            ErrorKind::Type,
                            callee.span,
                            "a constant is not a procedure",
                        );
                    }
                    return None;
                }
                _ => {}
            }
        }

        let lval = self.check_lvalue(unit, callee)?;
        let ty = self.types.resolve_opaque(lval.ty);
        if let M2TypeKind::Procedure(sig) = self.types.get(ty).kind.clone() {
            let expr = TypedExpr {
                line: lval.line,
                span: lval.span,
                ty: lval.ty,
                kind: TypedExprKind::Load(Box::new(lval)),
            };
            Some((Callee::Indirect(Box::new(expr)), sig, None))
        } else {
            self.error(ErrorKind::Type, callee.span, "callee is not a procedure");
            None
        }
    }

    pub(super) fn check_call_args(
        &mut self,
        unit: &CompilationUnit,
        params: &[ParamSig],
        default_arg: Option<ConstVal>,
        callee: &Callee,
        args: &[ExprId],
        span: Span,
    ) -> Vec<TypedArg> {
        let (is_variadic, is_c_foreign, c_escapes) = match *callee {
            Callee::Foreign {
                is_variadic,
                c_abi,
                c_escapes,
                ..
            } => (is_variadic, c_abi, c_escapes),
            _ => (false, false, false),
        };
        let has_default = default_arg.is_some();
        let omitted = default_arg.filter(|_| args.len() + 1 == params.len());
        let count_ok = if is_variadic {
            args.len() >= params.len()
        } else {
            args.len() == params.len() || omitted.is_some()
        };
        if !count_ok {
            let expected = if has_default {
                format!("{} or {}", params.len() - 1, params.len())
            } else {
                format!("{}", params.len())
            };
            self.error(
                ErrorKind::Semantic,
                span,
                format!("expected {expected} argument(s), found {}", args.len()),
            );
        }
        let mut out = Vec::with_capacity(args.len());
        for (ps, &arg_id) in params.iter().zip(args) {
            let pty = self.types.resolve_opaque(ps.ty);
            let is_nil_arg = ps.allow_nil
                && matches!(
                    &unit.expr(arg_id).kind,
                    ExprKind::Designator(d)
                        if d.selectors.is_empty()
                            && matches!(
                                self.lookup(&d.base.name),
                                Some(Sym::Const {
                                    val: ConstVal::Nil,
                                    ..
                                })
                            )
                );
            if is_nil_arg
                && (!matches!(self.types.get(pty).kind, M2TypeKind::OpenArray { .. })
                    || is_c_foreign)
            {
                let e = unit.expr(arg_id);
                out.push(TypedArg::Value(TypedExpr {
                    kind: TypedExprKind::Nil,
                    ty: self.types.ty_address,
                    line: Self::line_of(&unit.line_map, e.span),
                    span: e.span,
                }));
            } else if let M2TypeKind::OpenArray { dims, elem } = self.types.get(pty).kind {
                out.push(self.check_open_array_arg(
                    unit,
                    arg_id,
                    dims,
                    elem,
                    ps.is_var,
                    is_c_foreign,
                ));
            } else if ps.is_var {
                if let Some(lv) = self.check_arg_lvalue(unit, arg_id) {
                    // Direct calls can use the actual storage width after
                    // checking the bodies. Foreign and indirect calls must
                    // be safe with their declared ABI alone.
                    let specialize = matches!(callee, Callee::Direct { .. })
                        && self.types.narrow_address_var(ps.ty, lv.ty);
                    if lv.packed().is_some() {
                        self.error(
                            ErrorKind::Type,
                            lv.span,
                            "cannot pass a bit-packed field to a VAR parameter",
                        );
                    } else if !specialize && !self.types.var_parameter(ps.ty, lv.ty) {
                        let msg = if self.types.pim_address_cardinal(pty, lv.ty) {
                            "VAR ADDRESS would access more bytes than the CARDINAL argument holds"
                        } else {
                            "VAR argument type does not match parameter type"
                        };
                        self.error(ErrorKind::Type, lv.span, msg);
                    }
                    out.push(TypedArg::Var(lv));
                }
            } else {
                let mut expr = self.check_expr(unit, arg_id, Some(ps.ty));
                if is_c_foreign
                    && matches!(
                        self.types.get(pty).kind,
                        M2TypeKind::Pointer { target }
                            if self.types.base_type(target) == self.types.ty_char
                    )
                    && let TypedExprKind::Load(lv) = &expr.kind
                    && matches!(
                        self.types.get(self.types.resolve_opaque(lv.ty)).kind,
                        M2TypeKind::Array { elem, .. } | M2TypeKind::OpenArray { dims: 1, elem }
                            if self.types.base_type(elem) == self.types.ty_char
                    )
                {
                    let lv = match expr.kind {
                        TypedExprKind::Load(lv) => lv,
                        _ => unreachable!(),
                    };
                    expr = TypedExpr {
                        kind: TypedExprKind::AddrOf(lv),
                        ty: ps.ty,
                        line: expr.line,
                        span: expr.span,
                    };
                }
                let expr = self.coerce_as(expr, ps.ty, Relating::Parameter);
                out.push(TypedArg::Value(expr));
            }
        }
        if is_variadic && args.len() > params.len() {
            for &arg_id in &args[params.len()..] {
                let expr = self.check_expr(unit, arg_id, None);
                out.push(TypedArg::Value(self.c_variadic_arg(expr)));
            }
        }
        if let (Some(v), Some(ps)) = (omitted, params.last()) {
            let line = Self::line_of(&unit.line_map, span);
            out.push(TypedArg::Value(self.const_to_expr(v, ps.ty, span, line)));
        }
        if is_c_foreign {
            let fixed = params.len();
            out = (out.into_iter().enumerate())
                .map(|(i, a)| self.c_string_arg(a, is_variadic && i >= fixed, c_escapes))
                .collect();
        }
        out
    }

    /// An actual in the variadic part of a C call, converted as C converts
    /// an argument with no parameter type: an array designator, open or
    /// not, to the address of its first element (C17 6.3.2.1p3), and a
    /// float to a double (6.5.2.2p6).
    /// A whole-number constant goes as the first of INTEGER, LONGINT and LONGCARD holding it.
    fn c_variadic_arg(&self, expr: TypedExpr) -> TypedExpr {
        let (line, span) = (expr.line, expr.span);
        match expr.kind {
            TypedExprKind::Int(v) if matches!(self.types.get(expr.ty).kind, M2TypeKind::IntLit) => {
                let t = &self.types;
                let holds = |ty| {
                    t.ordinal_bounds(ty)
                        .is_some_and(|(lo, hi)| lo <= v && v <= hi)
                };
                let ty = [t.ty_integer, t.ty_longint]
                    .into_iter()
                    .find(|&ty| holds(ty))
                    .unwrap_or(t.ty_longcard);
                TypedExpr {
                    kind: TypedExprKind::Int(v),
                    ty,
                    line,
                    span,
                }
            }
            TypedExprKind::Load(lv)
                if matches!(
                    self.types.get(self.types.resolve_opaque(lv.ty)).kind,
                    M2TypeKind::Array { .. } | M2TypeKind::OpenArray { .. }
                ) =>
            {
                let ty = self.types.ty_address;
                TypedExpr {
                    kind: TypedExprKind::AddrOf(lv),
                    ty,
                    line,
                    span,
                }
            }
            TypedExprKind::Real(_) if expr.ty == self.types.ty_real_lit => TypedExpr {
                ty: self.types.ty_real,
                ..expr
            },
            _ if self.types.real_width(expr.ty) == Some(RealWidth::F32) => {
                let (from, to) = (expr.ty, self.types.ty_real);
                let kind = TypedExprKind::Convert {
                    from,
                    to,
                    expr: Box::new(expr),
                };
                TypedExpr {
                    kind,
                    ty: to,
                    line,
                    span,
                }
            }
            _ => expr,
        }
    }

    /// A string constant bound to a C procedure's open-array parameter or
    /// variadic slot: read with C's escape sequences for a GNU Modula-2
    /// `FOR "C"` procedure, and passed to a variadic slot as the address of
    /// its data. `ADR` of a string is already an address and stays as it is.
    fn c_string_arg(&self, arg: TypedArg, variadic: bool, escapes: bool) -> TypedArg {
        let read = |v: Vec<u8>| if escapes { c_escaped(&v) } else { v };
        match arg {
            TypedArg::OpenArray {
                source: OpenArraySource::StringLit(value),
                elem_ty,
                is_var,
                ..
            } if escapes && self.types.base_type(elem_ty) == self.types.ty_char => {
                self.string_open_arg(read(value), elem_ty, is_var)
            }
            TypedArg::Value(TypedExpr {
                kind: TypedExprKind::String(value),
                ty,
                line,
                span,
            }) if variadic && ty != self.types.ty_address => TypedArg::Value(TypedExpr {
                kind: TypedExprKind::String(read(value)),
                ty: self.types.ty_address,
                line,
                span,
            }),
            other => other,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_open_array_arg(
        &mut self,
        unit: &CompilationUnit,
        arg_id: ExprId,
        expected_dims: u32,
        expected_elem: M2TypeId,
        is_var: bool,
        is_c_foreign: bool,
    ) -> TypedArg {
        let ast_expr = unit.expr(arg_id);
        let exp_res = self.types.resolve_opaque(expected_elem);
        if !is_var
            && expected_dims == 1
            && (self.types.base_type(expected_elem) == self.types.ty_char
                || exp_res == self.types.ty_byte
                || exp_res == self.types.ty_word)
        {
            let const_str = match &ast_expr.kind {
                ExprKind::String { value, .. } => Some(value.clone()),
                ExprKind::Char(c) if self.types.base_type(expected_elem) == self.types.ty_char => {
                    Some(alloc::vec![*c as u8])
                }
                ExprKind::Designator(d) => d.clone().into_qual_ident().ok().and_then(|q| {
                    if let Some(sym) = self.lookup_qual_silent(&q) {
                        match sym {
                            Sym::Const {
                                val: ConstVal::String(s),
                                ..
                            } => Some(s),
                            Sym::Const {
                                val: ConstVal::Char(c),
                                ..
                            } if self.types.base_type(expected_elem) == self.types.ty_char => {
                                Some(alloc::vec![c as u8])
                            }
                            _ => None,
                        }
                    } else if let Some((ConstVal::String(s), _)) =
                        self.lookup_magic_const(unit, &q, d.span)
                    {
                        Some(s)
                    } else {
                        None
                    }
                }),
                _ => None,
            };
            if let Some(value) = const_str {
                return self.string_open_arg(value, expected_elem, is_var);
            }
        }
        let lval_opt = if is_var {
            self.check_arg_lvalue(unit, arg_id)
        } else if let ExprKind::Designator(d) = &ast_expr.kind {
            let is_scalar_const = d
                .clone()
                .into_qual_ident()
                .ok()
                .and_then(|q| self.lookup_qual_silent(&q))
                .is_some_and(|sym| {
                    matches!(
                        sym,
                        Sym::Const {
                            val: ConstVal::Int(_)
                                | ConstVal::Real(_)
                                | ConstVal::Char(_)
                                | ConstVal::Bool(_)
                                | ConstVal::Set(_)
                                | ConstVal::Nil,
                            ..
                        }
                    )
                });
            if is_scalar_const {
                None
            } else {
                // Pass a packed ordinal to a value ARRAY OF BYTE/CHAR
                // through a temporary containing its unpacked value.
                self.check_lvalue(unit, d)
                    .filter(|lv| lv.packed().is_none())
            }
        } else {
            None
        };
        if let Some(lv) = lval_opt {
            if lv.packed().is_some() {
                self.error(
                    ErrorKind::Type,
                    lv.span,
                    "cannot pass a bit-packed field to a VAR parameter",
                );
            }
            let lv_ty = self.types.resolve_opaque(lv.ty);
            match self.types.get(lv_ty).kind.clone() {
                M2TypeKind::OpenArray { dims, elem } => {
                    if !is_var && !is_c_foreign && matches!(lv.kind, TypedLValueKind::Deref(_)) {
                        self.error(
                            ErrorKind::Type,
                            lv.span,
                            "cannot pass dereferenced POINTER TO ARRAY OF T by value to a Modula-2 procedure",
                        );
                    }
                    let dim_lens = self.open_array_dims_of(&lv, dims);
                    if dims == expected_dims && self.types.same_type(elem, expected_elem) {
                        return TypedArg::OpenArray {
                            source: OpenArraySource::OpenParam(lv),
                            dims: dim_lens,
                            elem_ty: expected_elem,
                            is_var,
                        };
                    }
                    if expected_dims == 1
                        && (exp_res == self.types.ty_byte || exp_res == self.types.ty_word)
                    {
                        let et = self.types.get(self.types.resolve_opaque(elem));
                        let elem_stride = et.size.next_multiple_of(et.align.max(1)).max(1);
                        let unit_size = self.types.get(expected_elem).size.max(1);
                        return TypedArg::OpenArray {
                            source: OpenArraySource::OpenParam(lv),
                            dims: alloc::vec![OpenDimLen::ByteHigh(Box::new(ByteHighInfo {
                                dims: dim_lens,
                                elem_stride,
                                unit_size,
                            }))],
                            elem_ty: expected_elem,
                            is_var,
                        };
                    }
                    self.error(
                        ErrorKind::Type,
                        lv.span,
                        "open array argument type mismatch",
                    );
                    return TypedArg::OpenArray {
                        source: OpenArraySource::OpenParam(lv),
                        dims: dim_lens,
                        elem_ty: expected_elem,
                        is_var,
                    };
                }
                M2TypeKind::Array { .. } => {
                    let dims = self.fixed_array_dims(lv_ty, expected_dims, expected_elem, lv.span);
                    return TypedArg::OpenArray {
                        source: OpenArraySource::LValue(lv),
                        dims,
                        elem_ty: expected_elem,
                        is_var,
                    };
                }
                _ => {
                    if expected_dims == 1
                        && (exp_res == self.types.ty_byte || exp_res == self.types.ty_word)
                    {
                        let dims = self.storage_unit_dims(lv_ty, expected_elem, lv.span);
                        return TypedArg::OpenArray {
                            source: OpenArraySource::LValue(lv),
                            dims,
                            elem_ty: expected_elem,
                            is_var,
                        };
                    }
                    if expected_dims == 1
                        && self.types.base_type(expected_elem) == self.types.ty_char
                        && if is_var {
                            self.types.same_type(lv_ty, expected_elem)
                        } else {
                            self.types.base_type(lv_ty) == self.types.ty_char
                        }
                    {
                        return TypedArg::OpenArray {
                            source: OpenArraySource::LValue(lv),
                            dims: alloc::vec![OpenDimLen::Const(0)],
                            elem_ty: expected_elem,
                            is_var,
                        };
                    }
                }
            }
        } else if !is_var {
            let expr = self.check_expr(unit, arg_id, None);
            let expr = self.type_literal(expr, None);
            let ety = self.types.resolve_opaque(expr.ty);
            if expected_dims == 1
                && (self.types.base_type(expected_elem) == self.types.ty_char
                    || exp_res == self.types.ty_byte
                    || exp_res == self.types.ty_word)
                && let TypedExprKind::String(value) = expr.kind
            {
                return self.string_open_arg(value, expected_elem, is_var);
            }
            match self.types.get(ety).kind.clone() {
                M2TypeKind::Array { .. } => {
                    let dims = self.fixed_array_dims(ety, expected_dims, expected_elem, expr.span);
                    return TypedArg::OpenArray {
                        source: OpenArraySource::TempExpr(Box::new(expr)),
                        dims,
                        elem_ty: expected_elem,
                        is_var,
                    };
                }
                _ if expected_dims == 1
                    && (exp_res == self.types.ty_byte
                        || exp_res == self.types.ty_word
                        || (self.types.base_type(expected_elem) == self.types.ty_char
                            && self.types.base_type(ety) == self.types.ty_char)) =>
                {
                    let dims = self.storage_unit_dims(ety, expected_elem, expr.span);
                    return TypedArg::OpenArray {
                        source: OpenArraySource::TempExpr(Box::new(expr)),
                        dims,
                        elem_ty: expected_elem,
                        is_var,
                    };
                }
                _ => {}
            }
        }
        self.error(
            ErrorKind::Type,
            ast_expr.span,
            "argument is not compatible with ARRAY OF parameter",
        );
        TypedArg::OpenArray {
            source: OpenArraySource::StringLit(Vec::new()),
            dims: alloc::vec![OpenDimLen::Const(0); expected_dims as usize],
            elem_ty: expected_elem,
            is_var,
        }
    }

    /// The HIGH bounds a fixed array of type `ty` passes to an `expected_dims`-dimensional
    /// open array of `expected_elem`; an `ARRAY OF BYTE` or `WORD` formal sees its storage units.
    fn fixed_array_dims(
        &mut self,
        ty: M2TypeId,
        expected_dims: u32,
        expected_elem: M2TypeId,
        span: Span,
    ) -> Vec<OpenDimLen> {
        let mut cur = ty;
        let mut dim_lens = Vec::new();
        for _ in 0..expected_dims {
            if let M2TypeKind::Array { len, elem, .. } = self.types.get(cur).kind {
                dim_lens.push(OpenDimLen::Const(len.saturating_sub(1)));
                cur = self.types.resolve_opaque(elem);
            } else {
                self.error(
                    ErrorKind::Type,
                    span,
                    "array argument has fewer dimensions than open array parameter",
                );
                dim_lens.push(OpenDimLen::Const(0));
                break;
            }
        }
        if self.types.same_type(cur, expected_elem) {
            return dim_lens;
        }
        let exp_res = self.types.resolve_opaque(expected_elem);
        if expected_dims == 1 && (exp_res == self.types.ty_byte || exp_res == self.types.ty_word) {
            return self.storage_unit_dims(ty, expected_elem, span);
        }
        self.error(
            ErrorKind::Type,
            span,
            "array element type does not match open array parameter",
        );
        dim_lens
    }

    /// The HIGH bound of a one-dimensional open array of `unit` over an actual of type `ty`:
    /// the actual holds `SIZE(ty) DIV SIZE(unit)` whole elements, and an actual smaller than
    /// one element is refused, so no element extends past it.
    fn storage_unit_dims(&mut self, ty: M2TypeId, unit: M2TypeId, span: Span) -> Vec<OpenDimLen> {
        let size = self.types.get(self.types.resolve_opaque(ty)).size;
        let unit_size = self.types.get(unit).size.max(1);
        if size < unit_size {
            self.error(
                ErrorKind::Type,
                span,
                format!(
                    "an argument of {size} byte(s) is smaller than the open array's element of {unit_size} bytes"
                ),
            );
            return alloc::vec![OpenDimLen::Const(0)];
        }
        alloc::vec![OpenDimLen::Const(size / unit_size - 1)]
    }

    pub(super) fn open_array_dims_of(&self, lv: &TypedLValue, dims: u32) -> Vec<OpenDimLen> {
        match &lv.kind {
            TypedLValueKind::Param { id, .. } => (0..dims)
                .map(|d| OpenDimLen::ParamHigh { param: *id, dim: d })
                .collect(),
            TypedLValueKind::Upvalue {
                hops,
                owner,
                target: UpvalueTarget::Param { id, .. },
            } => (0..dims)
                .map(|d| OpenDimLen::UpvalueHigh {
                    hops: *hops,
                    owner: *owner,
                    param: *id,
                    dim: d,
                })
                .collect(),
            TypedLValueKind::OpenIndex { inner_dims, .. } => inner_dims.clone(),
            TypedLValueKind::Deref(_) => {
                alloc::vec![OpenDimLen::Const((i32::MAX - 1) as u64); dims as usize]
            }
            _ => alloc::vec![OpenDimLen::Const(0); dims as usize],
        }
    }

    pub(super) fn check_arg_lvalue(
        &mut self,
        unit: &CompilationUnit,
        id: ExprId,
    ) -> Option<TypedLValue> {
        let expr = unit.expr(id);
        match &expr.kind {
            ExprKind::Designator(d) => self.check_lvalue(unit, d),
            ExprKind::Paren(_) => {
                self.error(
                    ErrorKind::Type,
                    expr.span,
                    "parenthesized expression is not a modifiable variable designator",
                );
                None
            }
            _ => {
                self.error(
                    ErrorKind::Type,
                    expr.span,
                    "expected a variable designator for VAR parameter",
                );
                None
            }
        }
    }
}
