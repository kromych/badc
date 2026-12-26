//! Statement checks, case labels and standard procedure calls.

use super::{
    BTreeMap, Box, Builtin, BuiltinCall, Callee, CaseLabel, CompilationUnit, ConstVal, Designator,
    ErrorKind, ExprId, LocalId, LocalVar, M2TypeId, M2TypeKind, Operand, Sema, Span,
    StaticLinkSource, StmtId, StmtKind, String, Sym, TypedArg, TypedBinaryOp, TypedCaseBranch,
    TypedExpr, TypedExprKind, TypedLValueKind, TypedStmt, TypedStmtKind, Vec, format,
};

impl Sema {
    pub(super) fn check_stmts(
        &mut self,
        unit: &CompilationUnit,
        stmts: &[StmtId],
    ) -> Vec<TypedStmt> {
        let mut out = Vec::with_capacity(stmts.len());
        for &sid in stmts {
            if let Some(ts) = self.check_stmt(unit, sid) {
                out.push(ts);
            }
        }
        out
    }

    fn check_stmt(&mut self, unit: &CompilationUnit, id: StmtId) -> Option<TypedStmt> {
        let stmt = unit.stmt(id);
        let line = Self::line_of(&unit.line_map, stmt.span);
        let kind = match &stmt.kind {
            StmtKind::Assign { target, value } => {
                let lval = self.check_lvalue(unit, target)?;
                let val = self.check_expr(unit, *value, Some(lval.ty));
                let val = self.coerce_stored(val, lval.ty);
                TypedStmtKind::Assign {
                    target: lval,
                    value: val,
                }
            }
            StmtKind::Call {
                callee,
                args,
                discard_result,
                ..
            } => {
                return self.check_call_stmt(unit, callee, args, *discard_result, stmt.span, line);
            }
            StmtKind::If {
                cond,
                then_body,
                elsifs,
                else_body,
            } => {
                let c = self.check_bool_expr(unit, *cond);
                let tb = self.check_stmts(unit, then_body);
                let mut efs = Vec::new();
                for ef in elsifs {
                    let ec = self.check_bool_expr(unit, ef.cond);
                    let eb = self.check_stmts(unit, &ef.body);
                    efs.push((ec, eb));
                }
                let eb = else_body.as_ref().map(|b| self.check_stmts(unit, b));
                TypedStmtKind::If {
                    cond: c,
                    then_body: tb,
                    elsifs: efs,
                    else_body: eb,
                }
            }
            StmtKind::Case {
                expr,
                branches,
                else_body,
            } => {
                let sel = self.check_expr(unit, *expr, None);
                let is_scalar_set = matches!(
                    self.types.get(self.types.resolve_opaque(sel.ty)).kind,
                    M2TypeKind::Set { words: 1, .. }
                );
                if !self.types.is_ordinal(sel.ty) && !is_scalar_set && sel.ty != self.types.ty_error
                {
                    self.error(
                        ErrorKind::Type,
                        sel.span,
                        "CASE selector expression must have ordinal type",
                    );
                }
                let mut tbranches = Vec::new();
                let mut seen = BTreeMap::new();
                for br in branches {
                    let labels =
                        self.check_case_labels(unit, &br.labels, sel.ty, is_scalar_set, &mut seen);
                    let body = self.check_stmts(unit, &br.body);
                    tbranches.push(TypedCaseBranch { labels, body });
                }
                let eb = else_body.as_ref().map(|b| self.check_stmts(unit, b));
                TypedStmtKind::Case {
                    expr: sel,
                    branches: tbranches,
                    else_body: eb,
                }
            }
            StmtKind::While { cond, body } => {
                let c = self.check_bool_expr(unit, *cond);
                let b = self.check_stmts(unit, body);
                TypedStmtKind::While { cond: c, body: b }
            }
            StmtKind::Repeat { body, until } => {
                let b = self.check_stmts(unit, body);
                let u = self.check_bool_expr(unit, *until);
                TypedStmtKind::Repeat { body: b, until: u }
            }
            StmtKind::Loop { body } => {
                if let Some(ctx) = self.proc_stack.last_mut() {
                    ctx.loop_depth += 1;
                }
                let b = self.check_stmts(unit, body);
                if let Some(ctx) = self.proc_stack.last_mut() {
                    ctx.loop_depth -= 1;
                }
                TypedStmtKind::Loop { body: b }
            }
            StmtKind::For {
                var,
                start,
                end,
                step,
                body,
            } => {
                let desig = Designator {
                    base: var.clone(),
                    selectors: Vec::new(),
                    span: var.span,
                };
                let lval = self.check_lvalue(unit, &desig)?;
                // A module body runs as a synthetic procedure. Its own
                // variables are globals. GNU Modula-2 also accepts global
                // counters in a declared procedure.
                let local = match lval.kind {
                    TypedLValueKind::Local(_) | TypedLValueKind::Param { is_var: false, .. } => {
                        true
                    }
                    TypedLValueKind::Global(id) => {
                        self.dialect.gm2()
                            || self.globals[id.index()].qualified_name == self.qualify(&var.name)
                    }
                    _ => false,
                };
                if !local {
                    self.error(
                        ErrorKind::Semantic,
                        var.span,
                        "FOR control variable must be local and cannot be a VAR parameter",
                    );
                }
                if !self.types.is_ordinal(lval.ty) && lval.ty != self.types.ty_error {
                    self.error(
                        ErrorKind::Type,
                        var.span,
                        "FOR control variable must have ordinal type",
                    );
                }
                let st = self.check_expr(unit, *start, Some(lval.ty));
                let st = self.coerce(st, lval.ty);
                let en = self.check_expr(unit, *end, Some(lval.ty));
                self.check_for_operand(lval.ty, en.ty, en.span, "TO bound");
                let en = self.coerce(en, lval.ty);
                let step_val = if let Some(sp) = step {
                    let n = self.for_step(unit, *sp, lval.ty).unwrap_or(1);
                    if n == 0 {
                        self.error(
                            ErrorKind::Semantic,
                            unit.expr(*sp).span,
                            "FOR loop BY step cannot be zero",
                        );
                        1
                    } else {
                        n
                    }
                } else {
                    1
                };
                let b = self.check_stmts(unit, body);
                TypedStmtKind::For {
                    var_ty: lval.ty,
                    var: lval,
                    start: st,
                    end: en,
                    step: step_val,
                    body: b,
                }
            }
            StmtKind::With { target, body } => {
                let lval = self.check_lvalue(unit, target)?;
                let rec_ty = self.types.resolve_opaque(lval.ty);
                if !matches!(self.types.get(rec_ty).kind, M2TypeKind::Record { .. }) {
                    self.error(
                        ErrorKind::Type,
                        target.span,
                        "WITH designator must have RECORD type",
                    );
                    return None;
                }
                let cur_pid = self.proc_stack.last().expect("active proc").id;
                let base_local = LocalId(self.procs[cur_pid.index()].locals.len() as u32);
                self.procs[cur_pid.index()].locals.push(LocalVar {
                    name: String::from("__with"),
                    ty: self.types.ty_address,
                    captured: false,
                    span: target.span,
                    decl_line: line,
                });
                self.push_scope();
                if let M2TypeKind::Record { fields, .. } = &self.types.get(rec_ty).kind {
                    let scope = self.scopes.last_mut().expect("WITH scope");
                    for (index, f) in fields.iter().enumerate() {
                        let sym = Sym::WithField {
                            base_local,
                            rec_ty,
                            index,
                        };
                        scope.insert(f.name.clone(), sym);
                    }
                }
                let b = self.check_stmts(unit, body);
                self.pop_scope();
                TypedStmtKind::With {
                    target: lval,
                    base_local,
                    body: b,
                }
            }
            StmtKind::Exit => {
                let in_loop = self.proc_stack.last().is_some_and(|c| c.loop_depth > 0);
                if !in_loop {
                    self.error(
                        ErrorKind::Semantic,
                        stmt.span,
                        "EXIT statement outside LOOP",
                    );
                }
                TypedStmtKind::Exit
            }
            StmtKind::Return(opt) => {
                let (ret_ty, is_main) = self
                    .proc_stack
                    .last()
                    .map(|c| (c.return_type, c.is_main))
                    .unwrap_or((None, false));
                match (ret_ty, is_main, opt) {
                    (_, true, None) => TypedStmtKind::Return(None),
                    (_, true, Some(e)) => {
                        self.error(
                            ErrorKind::Semantic,
                            unit.expr(*e).span,
                            "module body RETURN does not take a value (use HALT(code) for exit status)",
                        );
                        TypedStmtKind::Return(None)
                    }
                    (Some(rt), false, Some(e)) => {
                        let v = self.check_expr(unit, *e, Some(rt));
                        let v = self.coerce_stored(v, rt);
                        TypedStmtKind::Return(Some(v))
                    }
                    (Some(_), false, None) => {
                        self.error(
                            ErrorKind::Semantic,
                            stmt.span,
                            "function procedure RETURN requires a value",
                        );
                        TypedStmtKind::Return(None)
                    }
                    (None, false, None) => TypedStmtKind::Return(None),
                    (None, false, Some(e)) => {
                        self.error(
                            ErrorKind::Semantic,
                            unit.expr(*e).span,
                            "proper procedure RETURN cannot take a value",
                        );
                        TypedStmtKind::Return(None)
                    }
                }
            }
            StmtKind::Asm(asm) => self.check_asm_stmt(unit, asm, stmt.span)?,
            StmtKind::Retry => {
                let in_except = self.proc_stack.last().is_some_and(|c| c.in_except);
                if !in_except {
                    self.error(
                        ErrorKind::Semantic,
                        stmt.span,
                        "RETRY is only valid inside an EXCEPT handler",
                    );
                    return None;
                }
                TypedStmtKind::Retry
            }
        };
        Some(TypedStmt {
            kind,
            line,
            span: stmt.span,
        })
    }

    fn check_call_stmt(
        &mut self,
        unit: &CompilationUnit,
        callee: &Designator,
        args: &[ExprId],
        discard_result: bool,
        span: Span,
        line: u32,
    ) -> Option<TypedStmt> {
        if let Ok(q) = callee.clone().into_qual_ident()
            && let Some(Sym::Builtin(b)) = self.lookup_qual_silent(&q)
        {
            return self.check_builtin_stmt(unit, b, args, span, line);
        }
        let (call_target, sig, default_arg) = self.resolve_callee(unit, callee)?;
        let is_c_foreign = matches!(call_target, Callee::Foreign { c_abi: true, .. });
        if sig.return_type.is_some() && !discard_result && !is_c_foreign && !sig.optional_result {
            self.error(
                ErrorKind::Type,
                span,
                "function procedure result cannot be discarded in a statement",
            );
        }
        let targs = self.check_call_args(unit, &sig.params, default_arg, &call_target, args, span);
        Some(TypedStmt {
            kind: TypedStmtKind::Call {
                callee: call_target,
                args: targs,
                return_ty: sig.return_type.unwrap_or(self.types.ty_void),
            },
            line,
            span,
        })
    }

    /// Whether a value of type `ty` belongs to `class`. An operand that
    /// already failed (`ty_error`) does, so it is reported once.
    fn operand_fits(&self, class: Operand, ty: M2TypeId) -> bool {
        let t = &self.types;
        ty == t.ty_error
            || match class {
                Operand::Ordinal => t.is_ordinal(ty),
                Operand::OrdinalOrSet => {
                    t.is_ordinal(ty) || t.set_info(ty).is_some_and(|(_, _, w)| w == 1)
                }
                Operand::Whole => t.is_integer(ty),
                Operand::Real => t.is_real(ty),
                Operand::Scalar => t.is_ordinal(ty) || t.is_real(ty),
                Operand::Number => t.is_integer(ty) || t.is_real(ty),
                Operand::Numeric => t.is_integer(ty) || t.is_real(ty) || t.is_complex(ty),
                Operand::Char => t.base_type(ty) == t.ty_char,
                Operand::Complex => t.is_complex(ty),
            }
    }

    /// Operand `idx` of `b`, checked against the procedure's table entry.
    pub(super) fn check_operand(
        &mut self,
        unit: &CompilationUnit,
        b: Builtin,
        idx: usize,
        arg: ExprId,
        expected: Option<M2TypeId>,
    ) -> TypedExpr {
        let e = self.check_expr(unit, arg, expected);
        let e = self.scalar_operand(e);
        match b.operand(idx, self.dialect.gm2()) {
            Some(class) if e.ty != self.types.ty_error && !self.operand_fits(class, e.ty) => {
                self.error(
                    ErrorKind::Type,
                    e.span,
                    format!("{} takes {}", b.name(), class.describe()),
                );
                TypedExpr {
                    kind: TypedExprKind::Int(0),
                    ty: self.types.ty_error,
                    line: e.line,
                    span: e.span,
                }
            }
            _ => e,
        }
    }

    /// A set constructor's element or bound: a value of the set's base type
    /// (ISO 10514-1, set constructors), a one-character string being a CHAR.
    pub(super) fn check_set_element(
        &mut self,
        unit: &CompilationUnit,
        e: ExprId,
        base: M2TypeId,
    ) -> TypedExpr {
        let te = self.check_expr(unit, e, Some(base));
        let te = self.scalar_operand(te);
        if te.ty != self.types.ty_error
            && (!self.types.is_ordinal(te.ty) || !self.types.is_assignable(base, te.ty))
        {
            self.error(
                ErrorKind::Type,
                te.span,
                "a set element is not of the set's base type",
            );
        }
        te
    }

    /// The ranges of a case label list over `selector`: each label a constant
    /// of the selector's type and each range nonempty. `seen` holds the
    /// earlier labels of the same statement or variant part as disjoint
    /// ranges by their low bound, so a value labels at most one branch or
    /// variant (ISO 10514-1, case statements).
    pub(super) fn check_case_labels(
        &mut self,
        unit: &CompilationUnit,
        case_labels: &[CaseLabel],
        selector: M2TypeId,
        scalar_set: bool,
        seen: &mut BTreeMap<i128, i128>,
    ) -> Vec<(i128, i128)> {
        let mut labels = Vec::new();
        for lbl in case_labels {
            let (lo, hi, span) = match lbl {
                CaseLabel::Single(e) => {
                    let span = unit.expr(*e).span;
                    let n = self.case_label_value(unit, *e, selector, scalar_set, span);
                    let Some(n) = n else { continue };
                    (n, n, span)
                }
                CaseLabel::Range { low, high, span } => {
                    let lo = self.case_label_value(unit, *low, selector, scalar_set, *span);
                    let hi = self.case_label_value(unit, *high, selector, scalar_set, *span);
                    let (Some(lo), Some(hi)) = (lo, hi) else {
                        continue;
                    };
                    if lo > hi {
                        self.error(
                            ErrorKind::Semantic,
                            *span,
                            "CASE label range lower bound exceeds upper bound",
                        );
                    }
                    (lo, hi, *span)
                }
            };
            if seen
                .range(..=hi)
                .next_back()
                .is_some_and(|(_, &end)| end >= lo)
            {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "a CASE label repeats a value of an earlier label",
                );
            } else if lo <= hi {
                seen.insert(lo, hi);
            }
            labels.push((lo, hi));
        }
        labels
    }

    /// A CASE label's value, checked against the selector's type; `None`
    /// for a label already diagnosed.
    fn case_label_value(
        &mut self,
        unit: &CompilationUnit,
        e: ExprId,
        selector: M2TypeId,
        scalar_set: bool,
        span: Span,
    ) -> Option<i128> {
        let (v, ty) = self.const_value(unit, e);
        if let ConstVal::Set(bits) = v
            && scalar_set
        {
            return Some(bits as i128);
        }
        if !scalar_set
            && selector != self.types.ty_error
            && ty != self.types.ty_error
            && !self.types.is_assignable(selector, ty)
        {
            self.error(
                ErrorKind::Type,
                unit.expr(e).span,
                "a CASE label is not of the selector's type",
            );
            return None;
        }
        let n = self.ordinal_of(&v, ty, span)?;
        if !scalar_set
            && let Some((lo, hi)) = self
                .types
                .ordinal_bounds(self.types.resolve_opaque(selector))
            && !(lo..=hi).contains(&n)
        {
            self.error(
                ErrorKind::Semantic,
                unit.expr(e).span,
                format!("the constant {n} is outside the type's range {lo}..{hi}"),
            );
            return None;
        }
        Some(n)
    }

    fn check_builtin_stmt(
        &mut self,
        unit: &CompilationUnit,
        b: Builtin,
        args: &[ExprId],
        span: Span,
        line: u32,
    ) -> Option<TypedStmt> {
        let call = BuiltinCall {
            unit,
            b,
            args,
            expected: None,
            span,
            line,
        };
        let kind = match b {
            Builtin::Inc | Builtin::Dec => self.check_stmt_inc_dec(call)?,
            Builtin::Incl | Builtin::Excl => self.check_stmt_incl_excl(call)?,
            Builtin::Halt => self.check_stmt_halt(call)?,
            Builtin::New | Builtin::Dispose => self.check_stmt_new_dispose(call)?,
            Builtin::SysNewProcess => self.check_stmt_newprocess(call)?,
            Builtin::SysTransfer => self.check_stmt_transfer(call)?,
            Builtin::SysIOTransfer => self.check_stmt_iotransfer(call)?,
            Builtin::SysListen => self.check_stmt_listen(call)?,
            Builtin::SysFill => self.check_stmt_fill(call)?,
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "function builtin cannot be called as a statement",
                );
                return None;
            }
        };
        Some(TypedStmt { kind, line, span })
    }

    fn check_stmt_inc_dec(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            ..
        } = call;
        Some({
            if args.is_empty() || args.len() > 2 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "INC/DEC expects 1 or 2 arguments",
                );
                return None;
            }
            let target = self.check_arg_lvalue(unit, args[0])?;
            if !(self.operand_fits(Operand::Ordinal, target.ty) || self.types.is_pointer(target.ty))
            {
                self.error(
                    ErrorKind::Type,
                    target.span,
                    format!("{} takes an ordinal or address variable", b.name()),
                );
                return None;
            }
            // An address takes an address or a whole number of bytes.
            let pointer_target = self.types.is_pointer(target.ty);
            let amount = args.get(1).map(|&a| {
                let e = match pointer_target {
                    true => self.check_expr(unit, a, Some(self.types.ty_longint)),
                    false => {
                        let e = self.check_operand(unit, b, 1, a, Some(self.types.ty_longint));
                        self.ordinal_number(e, self.types.ty_longint)
                    }
                };
                if self.types.is_pointer(target.ty) && self.types.is_pointer(e.ty) {
                    let from = e.ty;
                    let line = e.line;
                    let span = e.span;
                    TypedExpr {
                        kind: TypedExprKind::Convert {
                            expr: Box::new(e),
                            from,
                            to: self.types.ty_longint,
                        },
                        ty: self.types.ty_longint,
                        line,
                        span,
                    }
                } else {
                    self.coerce(e, self.types.ty_longint)
                }
            });
            if b == Builtin::Inc {
                TypedStmtKind::Inc { target, amount }
            } else {
                TypedStmtKind::Dec { target, amount }
            }
        })
    }

    fn check_stmt_incl_excl(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            ..
        } = call;
        Some({
            if args.len() != 2 {
                self.error(ErrorKind::Semantic, span, "INCL/EXCL expects 2 arguments");
                return None;
            }
            let target = self.check_arg_lvalue(unit, args[0])?;
            let (base, low) = match self.types.get(self.types.resolve_opaque(target.ty)).kind {
                M2TypeKind::Set { base, low, .. } => (base, low),
                _ => {
                    self.error(
                        ErrorKind::Type,
                        target.span,
                        "first argument of INCL/EXCL must be a SET variable",
                    );
                    return None;
                }
            };
            let elem = self.check_expr(unit, args[1], Some(base));
            let elem = self.scalar_operand(elem);
            if elem.ty != self.types.ty_error
                && (!self.types.is_ordinal(elem.ty) || !self.types.is_assignable(base, elem.ty))
            {
                self.error(
                    ErrorKind::Type,
                    elem.span,
                    "INCL/EXCL element type is incompatible with SET base type",
                );
            }
            if b == Builtin::Incl {
                TypedStmtKind::Incl { target, elem, low }
            } else {
                TypedStmtKind::Excl { target, elem, low }
            }
        })
    }

    fn check_stmt_halt(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit, args, span, ..
        } = call;
        Some({
            if args.len() > 1 {
                self.error(ErrorKind::Semantic, span, "HALT expects 0 or 1 argument");
                return None;
            }
            let code = args.first().map(|&a| {
                let e = self.check_expr(unit, a, Some(self.types.ty_integer));
                self.coerce(e, self.types.ty_integer)
            });
            TypedStmtKind::Halt(code)
        })
    }

    fn check_stmt_new_dispose(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        Some({
            let is_new = b == Builtin::New;
            let op_name = if is_new { "NEW" } else { "DISPOSE" };
            let helper_name = if is_new { "ALLOCATE" } else { "DEALLOCATE" };
            if args.is_empty() {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    format!("{op_name} expects a pointer variable argument"),
                );
                return None;
            }
            let ptr_lval = self.check_arg_lvalue(unit, args[0])?;
            let resolved_ptr = self.types.resolve_opaque(ptr_lval.ty);
            let target_ty = match self.types.get(resolved_ptr).kind {
                M2TypeKind::Pointer { target } => self.types.resolve_opaque(target),
                M2TypeKind::Error => return None,
                _ => {
                    self.error(
                        ErrorKind::Type,
                        ptr_lval.span,
                        format!("{op_name} argument must have pointer type"),
                    );
                    return None;
                }
            };
            if matches!(self.types.get(target_ty).kind, M2TypeKind::Opaque { .. }) {
                self.error(
                    ErrorKind::Type,
                    ptr_lval.span,
                    format!("{op_name} cannot determine size of opaque target type"),
                );
                return None;
            }
            let open_elem = match self.types.get(target_ty).kind {
                M2TypeKind::OpenArray { dims: 1, elem } => Some(elem),
                M2TypeKind::OpenArray { .. } => {
                    self.error(
                        ErrorKind::Type,
                        ptr_lval.span,
                        format!("{op_name} only supports 1-dimensional POINTER TO ARRAY OF T"),
                    );
                    return None;
                }
                _ => None,
            };
            if open_elem.is_some() && is_new && args.len() != 2 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "NEW on POINTER TO ARRAY OF T expects 2 arguments (ptr, count)",
                );
                return None;
            }
            let target_size = self.types.get(target_ty).size;
            let Some((helper, sig, _)) = self
                .lookup(helper_name)
                .and_then(|sym| self.callee_of_sym(sym))
            else {
                self.error(
                    ErrorKind::Name,
                    span,
                    format!(
                        "{op_name} requires {helper_name} to be in scope \
                             (e.g. FROM Storage IMPORT {helper_name})"
                    ),
                );
                return None;
            };
            let p = &sig.params;
            let ok_sig = sig.return_type.is_none()
                && p.len() == 2
                && p[0].is_var
                && !p[1].is_var
                && self.types.is_assignable(p[0].ty, ptr_lval.ty)
                && self.types.is_integer(p[1].ty);
            let size_ty = if ok_sig {
                p[1].ty
            } else {
                self.types.ty_cardinal
            };
            if !ok_sig {
                self.error(
                    ErrorKind::Type,
                    span,
                    format!(
                        "{helper_name} in scope does not match \
                             PROCEDURE(VAR ADDRESS; CARDINAL)"
                    ),
                );
                return None;
            }
            let size_expr = if let Some(elem_ty) = open_elem {
                let et = self.types.get(self.types.resolve_opaque(elem_ty));
                let elem_stride = et.size.next_multiple_of(et.align.max(1)).max(1);
                if let Some(&cnt_id) = args.get(1) {
                    let cnt = self.check_expr(unit, cnt_id, Some(size_ty));
                    let cnt = self.coerce(cnt, size_ty);
                    if elem_stride == 1 {
                        cnt
                    } else {
                        let stride_expr = TypedExpr {
                            kind: TypedExprKind::Int(elem_stride as i128),
                            ty: size_ty,
                            line,
                            span,
                        };
                        TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: TypedBinaryOp::IntMul,
                                lhs: Box::new(cnt),
                                rhs: Box::new(stride_expr),
                            },
                            ty: size_ty,
                            line,
                            span,
                        }
                    }
                } else {
                    TypedExpr {
                        kind: TypedExprKind::Int(0),
                        ty: size_ty,
                        line,
                        span,
                    }
                }
            } else {
                TypedExpr {
                    kind: TypedExprKind::Int(target_size as i128),
                    ty: size_ty,
                    line,
                    span,
                }
            };
            TypedStmtKind::Call {
                callee: helper,
                args: alloc::vec![TypedArg::Var(ptr_lval), TypedArg::Value(size_expr)],
                return_ty: self.types.ty_void,
            }
        })
    }

    fn check_stmt_newprocess(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        Some({
            if args.len() != 4 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.NEWPROCESS expects 4 arguments",
                );
                return None;
            }
            let Some(coro_mid) = self.module_by_name.get("COROUTINES").copied() else {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.NEWPROCESS requires COROUTINES runtime support",
                );
                return None;
            };
            let Some(Sym::Proc(pid)) = self.modules[coro_mid].items.get("NEWCOROUTINE").cloned()
            else {
                return None;
            };
            let p_expr = self.check_expr(unit, args[0], Some(self.types.ty_proc));
            let p_expr = self.coerce(p_expr, self.types.ty_proc);
            let a_expr = self.check_expr(unit, args[1], Some(self.types.ty_address));
            let a_expr = self.coerce(a_expr, self.types.ty_address);
            let n_expr = self.check_expr(unit, args[2], Some(self.types.ty_cardinal));
            let n_expr = self.coerce(n_expr, self.types.ty_cardinal);
            let cr_lval = self.check_arg_lvalue(unit, args[3])?;
            let proc = &self.procs[pid.index()];
            let (Some(prot), Some(prot_param)) = (proc.default_arg.clone(), proc.params.get(4))
            else {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.NEWPROCESS requires COROUTINES.NEWCOROUTINE's optional protection",
                );
                return None;
            };
            let prot = self.const_to_expr(prot, prot_param.ty, span, line);
            TypedStmtKind::Call {
                callee: Callee::Direct {
                    proc: pid,
                    static_link: StaticLinkSource::None,
                },
                args: alloc::vec![
                    TypedArg::Value(p_expr),
                    TypedArg::Value(a_expr),
                    TypedArg::Value(n_expr),
                    TypedArg::Var(cr_lval),
                    TypedArg::Value(prot),
                ],
                return_ty: self.types.ty_void,
            }
        })
    }

    fn check_stmt_transfer(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit, args, span, ..
        } = call;
        Some({
            if args.len() != 2 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.TRANSFER expects 2 arguments",
                );
                return None;
            }
            let Some(coro_mid) = self.module_by_name.get("COROUTINES").copied() else {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.TRANSFER requires COROUTINES runtime support",
                );
                return None;
            };
            let Some(Sym::Proc(pid)) = self.modules[coro_mid].items.get("TRANSFER").cloned() else {
                return None;
            };
            let from_lv = self.check_arg_lvalue(unit, args[0])?;
            let to_expr = self.check_expr(unit, args[1], Some(self.types.ty_address));
            let to_expr = self.coerce(to_expr, self.types.ty_address);
            TypedStmtKind::Call {
                callee: Callee::Direct {
                    proc: pid,
                    static_link: StaticLinkSource::None,
                },
                args: alloc::vec![TypedArg::Var(from_lv), TypedArg::Value(to_expr)],
                return_ty: self.types.ty_void,
            }
        })
    }

    fn check_stmt_iotransfer(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        Some({
            if args.len() != 3 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.IOTRANSFER expects 3 arguments",
                );
                return None;
            }
            let Some(coro_mid) = self.module_by_name.get("COROUTINES").copied() else {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.IOTRANSFER requires COROUTINES runtime support",
                );
                return None;
            };
            let Some(Sym::Proc(attach_pid)) = self.modules[coro_mid].items.get("ATTACH").cloned()
            else {
                return None;
            };
            let Some(Sym::Proc(iot_pid)) = self.modules[coro_mid].items.get("IOTRANSFER").cloned()
            else {
                return None;
            };
            let from_lv = self.check_arg_lvalue(unit, args[0])?;
            let to_expr = self.check_expr(unit, args[1], Some(self.types.ty_address));
            let to_expr = self.coerce(to_expr, self.types.ty_address);
            let vec_expr = self.check_expr(unit, args[2], Some(self.types.ty_cardinal));
            let vec_expr = self.coerce(vec_expr, self.types.ty_cardinal);
            let attach_stmt = TypedStmt {
                kind: TypedStmtKind::Call {
                    callee: Callee::Direct {
                        proc: attach_pid,
                        static_link: StaticLinkSource::None,
                    },
                    args: alloc::vec![TypedArg::Value(vec_expr)],
                    return_ty: self.types.ty_void,
                },
                line,
                span,
            };
            let transfer_stmt = TypedStmt {
                kind: TypedStmtKind::Call {
                    callee: Callee::Direct {
                        proc: iot_pid,
                        static_link: StaticLinkSource::None,
                    },
                    args: alloc::vec![TypedArg::Var(from_lv), TypedArg::Value(to_expr)],
                    return_ty: self.types.ty_void,
                },
                line,
                span,
            };
            TypedStmtKind::Seq(alloc::vec![attach_stmt, transfer_stmt])
        })
    }

    fn check_stmt_listen(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        Some({
            if args.len() > 1 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.LISTEN expects 0 or 1 arguments",
                );
                return None;
            }
            let Some(coro_mid) = self.module_by_name.get("COROUTINES").copied() else {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.LISTEN requires COROUTINES runtime support",
                );
                return None;
            };
            let Some(Sym::Proc(listen_pid)) = self.modules[coro_mid].items.get("LISTEN").cloned()
            else {
                return None;
            };
            let Some(prot_ty) = self.procs[listen_pid.index()].params.first().map(|p| p.ty) else {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "COROUTINES.LISTEN has invalid signature",
                );
                return None;
            };
            let prot_arg = if let Some(&arg_id) = args.first() {
                let e = self.check_expr(unit, arg_id, Some(prot_ty));
                self.coerce(e, prot_ty)
            } else {
                TypedExpr {
                    kind: TypedExprKind::Int(0),
                    ty: prot_ty,
                    line,
                    span,
                }
            };
            TypedStmtKind::Call {
                callee: Callee::Direct {
                    proc: listen_pid,
                    static_link: StaticLinkSource::None,
                },
                args: alloc::vec![TypedArg::Value(prot_arg)],
                return_ty: self.types.ty_void,
            }
        })
    }

    fn check_stmt_fill(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit, args, span, ..
        } = call;
        Some({
            if args.len() != 3 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.FILL expects 3 arguments (adr, val, len)",
                );
                return None;
            }
            let addr = self.check_expr(unit, args[0], Some(self.types.ty_address));
            let addr = self.coerce(addr, self.types.ty_address);
            let val_raw = self.check_expr(unit, args[1], Some(self.types.ty_byte));
            let val_ty = self.types.resolve_opaque(val_raw.ty);
            let val = if val_ty == self.types.ty_byte
                || self.types.base_type(val_ty) == self.types.ty_char
                || self.types.is_integer(val_ty)
            {
                if val_ty == self.types.ty_byte {
                    val_raw
                } else {
                    TypedExpr {
                        line: val_raw.line,
                        span: val_raw.span,
                        ty: self.types.ty_byte,
                        kind: TypedExprKind::Convert {
                            from: val_raw.ty,
                            to: self.types.ty_byte,
                            expr: Box::new(val_raw),
                        },
                    }
                }
            } else {
                self.coerce(val_raw, self.types.ty_byte)
            };
            let len = self.check_expr(unit, args[2], Some(self.types.ty_longcard));
            let len = self.coerce(len, self.types.ty_longcard);
            TypedStmtKind::MemFill { addr, val, len }
        })
    }
}
