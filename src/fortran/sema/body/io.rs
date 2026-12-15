//! Fortran I/O statement lowering (`READ`, `WRITE`, `OPEN`, `CLOSE`, `INQUIRE`, namelist).

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::hir::*;
use crate::fortran::span::Span;
use crate::fortran::types::*;

use super::super::format::format_diagnostic;
use super::ProcAnalyzer;
use super::expr::{expr_has_paren_in_designator, hir_expr_has_vector_subscript, is_null_intrinsic};

impl<'a, 'h, 'hv> ProcAnalyzer<'a, 'h, 'hv> {
    pub(super) fn lower_io_out_var(
        &mut self,
        e: &Expr,
        want_logical: bool,
        label: &str,
    ) -> HirExpr {
        let he = self.lower_lvalue(e);
        let ty_ok = he.ty.is_scalar()
            && if want_logical {
                he.ty.base.is_logical()
            } else {
                he.ty.base.is_integer()
            };
        if !ty_ok {
            let expected = if want_logical { "LOGICAL" } else { "INTEGER" };
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                e.span,
                format!("{label} must be a scalar {expected} variable"),
            ));
        }
        he
    }

    pub(super) fn reject_assumed_size(&mut self, e: &HirExpr, ctx: &str) -> bool {
        if e.ty.is_assumed_size() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                e.span,
                format!("assumed-size array cannot be used in {ctx}"),
            ));
            true
        } else {
            false
        }
    }

    pub(super) fn lower_io_fmt(&mut self, expr: &Expr) -> HirIoFmt {
        if let ExprKind::IntLit { value, kind: None } = &expr.kind
            && *value >= 0
            && *value <= u32::MAX as i128
        {
            return HirIoFmt::Label(*value as u32);
        }
        let he = self.lower_expr(expr);
        self.reject_null_expr(&he, "I/O format");
        if !is_null_intrinsic(&he) && !he.ty.base.is_character() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                expr.span,
                String::from(
                    "I/O format specifier must be a statement label, '*', or CHARACTER expression",
                ),
            ));
        }
        self.reject_assumed_size(&he, "I/O format");
        if let HirExprKind::Const(ConstVal::Char(text)) = &he.kind {
            let err = format_diagnostic(&String::from_utf8_lossy(text), expr.span);
            self.ctx.errors.extend(err);
        }
        HirIoFmt::Expr(he)
    }

    pub(super) fn lower_io_item(&mut self, item: &IoItem, is_read: bool) -> HirIoItem {
        match item {
            IoItem::Expr(e) => {
                let he = if is_read {
                    self.lower_lvalue(e)
                } else {
                    let he = self.lower_expr(e);
                    self.reject_null_expr(&he, "I/O output list");
                    he
                };
                self.reject_assumed_size(&he, "I/O list");
                if type_contains_non_io_base(he.ty.base, &self.ctx.types) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        e.span,
                        String::from(
                            "procedure or TYPE(C_PTR) entity cannot appear in an I/O list",
                        ),
                    ));
                }
                HirIoItem::Expr(he)
            }
            IoItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                let lid = self.resolve_or_implicit_var(var, start.span);
                if self.active_do_lids.contains(&lid) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        start.span,
                        format!(
                            "active DO control variable `{var}` cannot be an implied-DO control variable"
                        ),
                    ));
                } else if self.intent_in_lids.contains(&lid)
                    && !self.locals[lid.0 as usize].is_pointer
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        start.span,
                        format!(
                            "INTENT(IN) dummy `{var}` cannot be an implied-DO control variable"
                        ),
                    ));
                }
                let v_ty = self.locals[lid.0 as usize].ty.clone();
                let vb = if v_ty.is_scalar() && (v_ty.base.is_integer() || v_ty.base.is_real()) {
                    v_ty.base
                } else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        start.span,
                        format!(
                            "implied-DO control variable `{var}` must be a scalar INTEGER or REAL"
                        ),
                    ));
                    BaseType::Integer(self.ctx.opts.default_int_kind)
                };
                let hs = self.lower_do_bound(start, vb);
                let he = self.lower_do_bound(end, vb);
                let hst = step
                    .as_ref()
                    .map(|e| self.lower_step_expr(e, vb, true, "implied-DO step"));
                let locked = self.active_do_lids.insert(lid);
                let sub = items
                    .iter()
                    .map(|it| self.lower_io_item(it, is_read))
                    .collect();
                if locked {
                    self.active_do_lids.remove(&lid);
                }
                HirIoItem::ImpliedDo {
                    items: sub,
                    var: lid,
                    start: hs,
                    end: he,
                    step: hst,
                }
            }
        }
    }

    pub(super) fn lower_write_or_read(
        &mut self,
        controls: &[IoControl],
        items: &[IoItem],
        is_read: bool,
        span: Span,
    ) -> HirStmtKind {
        let mut unit = if is_read {
            HirIoUnit::Stdin
        } else {
            HirIoUnit::Stdout
        };
        let mut fmt = HirIoFmt::Unformatted;
        let mut iostat = None;
        let mut end_label = None;
        let mut err_label = None;
        let mut advance_no = false;
        let mut advance = false;
        let mut rec = None;
        let mut modes = HirIoModes::default();

        let mut pos = 0usize;
        for ctrl in controls {
            let key = ctrl.keyword.as_deref();
            match key {
                Some("unit") | None if key == Some("unit") || pos == 0 => {
                    match &ctrl.value {
                        IoControlVal::Star => {
                            unit = if is_read {
                                HirIoUnit::Stdin
                            } else {
                                HirIoUnit::Stdout
                            };
                        }
                        IoControlVal::Expr(e) => {
                            let he = self.lower_expr(e);
                            self.reject_null_expr(&he, "I/O UNIT");
                            if he.ty.base.is_character() {
                                if hir_expr_has_vector_subscript(&he) {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        e.span,
                                        String::from(
                                            "internal file cannot be an array section with a vector subscript",
                                        ),
                                    ));
                                }
                                self.reject_assumed_size(&he, "internal file");
                                if !is_read
                                    && (expr_has_paren_in_designator(e)
                                        || !self.hir_expr_value_is_modifiable(&he))
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        e.span,
                                        String::from(
                                            "internal file in WRITE must be a modifiable CHARACTER variable",
                                        ),
                                    ));
                                }
                                unit = HirIoUnit::InternalString(he);
                            } else if he.ty.is_scalar() && he.ty.base.is_integer() {
                                unit =
                                    HirIoUnit::UnitNum(Self::coerce_expr_base(he, BaseType::INT4));
                            } else {
                                if !is_null_intrinsic(&he) {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        e.span,
                                        String::from(
                                            "I/O UNIT must be '*', a scalar INTEGER, or a CHARACTER internal file",
                                        ),
                                    ));
                                }
                                unit = HirIoUnit::UnitNum(HirExpr::new(
                                    FType::scalar(BaseType::INT4),
                                    HirExprKind::Const(ConstVal::Int(6, 4)),
                                    e.span,
                                ));
                            }
                        }
                    }
                    if key.is_none() {
                        pos += 1;
                    }
                }
                Some("nml") => {
                    if let IoControlVal::Expr(Expr {
                        kind: ExprKind::Var(gname),
                        span: gspan,
                    }) = &ctrl.value
                    {
                        fmt = self.lower_namelist_fmt(gname, is_read, *gspan);
                    } else {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("NML specifier must be a NAMELIST group name"),
                        ));
                    }
                }
                Some("fmt") | None if key == Some("fmt") || pos == 1 => {
                    fmt = match &ctrl.value {
                        IoControlVal::Star => HirIoFmt::ListDirected,
                        IoControlVal::Expr(Expr {
                            kind: ExprKind::Var(gname),
                            span: gspan,
                        }) if key.is_none() && self.namelists.contains_key(gname) => {
                            self.lower_namelist_fmt(gname, is_read, *gspan)
                        }
                        IoControlVal::Expr(e) => self.lower_io_fmt(e),
                    };
                    if key.is_none() {
                        pos += 1;
                    }
                }
                Some("iostat") => {
                    if let IoControlVal::Expr(e) = &ctrl.value {
                        iostat = Some(self.lower_io_out_var(e, false, "IOSTAT"));
                    }
                }
                Some("end") => {
                    if let IoControlVal::Expr(Expr {
                        kind: ExprKind::IntLit { value, .. },
                        ..
                    }) = &ctrl.value
                    {
                        end_label = Some(*value as u32);
                    }
                }
                Some("err") => {
                    if let IoControlVal::Expr(Expr {
                        kind: ExprKind::IntLit { value, .. },
                        ..
                    }) = &ctrl.value
                    {
                        err_label = Some(*value as u32);
                    }
                }
                Some("advance") => {
                    advance = true;
                    if let IoControlVal::Expr(Expr {
                        kind: ExprKind::StringLit { value, .. },
                        ..
                    }) = &ctrl.value
                        && value.trim().eq_ignore_ascii_case("no")
                    {
                        advance_no = true;
                    }
                }
                Some("rec") => {
                    if let IoControlVal::Expr(e) = &ctrl.value {
                        rec = Some(self.lower_io_int_ctrl(e, BaseType::INT8, "REC"));
                    }
                }
                Some(k) if self.lower_io_mode(k, &ctrl.value, &mut modes) => {}
                _ => {
                    if key.is_none() {
                        pos += 1;
                    }
                }
            }
        }

        // F2018 12.6.2.1: REC= selects a record of an external unit, transferred under an
        // explicit format or unformatted, without END= or ADVANCE=.
        let rec_conflict = if rec.is_none() {
            None
        } else if !matches!(unit, HirIoUnit::UnitNum(_)) {
            Some("REC= requires an external unit number")
        } else if matches!(fmt, HirIoFmt::ListDirected | HirIoFmt::Namelist { .. }) {
            Some("REC= cannot appear in a list-directed or namelist data transfer")
        } else if end_label.is_some() {
            Some("REC= and END= cannot both appear")
        } else if advance {
            Some("REC= and ADVANCE= cannot both appear")
        } else {
            None
        };
        if let Some(msg) = rec_conflict {
            (self.ctx.errors).push(FortranError::new(Phase::Sema, span, String::from(msg)));
        }
        let list = matches!(fmt, HirIoFmt::ListDirected | HirIoFmt::Namelist { .. });
        let unformatted = matches!(fmt, HirIoFmt::Unformatted);
        self.check_io_modes(&modes, span, |k| match k {
            _ if unformatted => Some("a formatted data transfer"),
            "blank" | "pad" if !is_read => Some("input"),
            "sign" | "delim" if is_read => Some("output"),
            "delim" if !list => Some("list-directed or namelist output"),
            _ => None,
        });
        let hitems = items
            .iter()
            .map(|it| self.lower_io_item(it, is_read))
            .collect();
        if is_read {
            HirStmtKind::Read {
                unit,
                fmt,
                iostat,
                end_label,
                err_label,
                rec,
                modes,
                items: hitems,
            }
        } else {
            HirStmtKind::Write {
                unit,
                fmt,
                iostat,
                advance_no,
                rec,
                modes,
                items: hitems,
            }
        }
    }

    pub(super) fn lower_namelist_fmt(
        &mut self,
        gname: &str,
        is_read: bool,
        span: Span,
    ) -> HirIoFmt {
        let Some(vars) = self.namelists.get(gname).cloned() else {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("undeclared NAMELIST group `{gname}`"),
            ));
            return HirIoFmt::ListDirected;
        };
        let mut entries = Vec::with_capacity(vars.len());
        for vname in vars {
            let ve = Expr::new(ExprKind::Var(vname.clone()), span);
            let target = self.lower_expr(&ve);
            if is_read && !self.hir_expr_value_is_modifiable(&target) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("NAMELIST READ target `{vname}` must be a modifiable variable"),
                ));
            }
            entries.push(HirNamelistEntry {
                name: vname,
                target,
            });
        }
        HirIoFmt::Namelist {
            group: String::from(gname),
            entries,
        }
    }

    pub(super) fn lower_io_int_ctrl(&mut self, e: &Expr, target: BaseType, label: &str) -> HirExpr {
        let he = self.lower_expr(e);
        if is_null_intrinsic(&he) || !he.ty.is_scalar() || !he.ty.base.is_integer() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                e.span,
                format!("{label} must be a scalar INTEGER expression"),
            ));
            return HirExpr::new(
                FType::scalar(target),
                HirExprKind::Const(ConstVal::Int(
                    0,
                    if target == BaseType::INT8 { 8 } else { 4 },
                )),
                e.span,
            );
        }
        Self::coerce_expr_base(he, target)
    }

    pub(super) fn lower_io_char_ctrl(&mut self, e: &Expr, label: &str) -> HirExpr {
        let he = self.lower_expr(e);
        if is_null_intrinsic(&he) || !he.ty.is_scalar() || !he.ty.base.is_character() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                e.span,
                format!("{label} must be a scalar CHARACTER expression"),
            ));
        }
        he
    }

    pub(super) fn lower_open(&mut self, controls: &[IoControl], span: Span) -> HirStmtKind {
        let mut unit = HirExpr::new(
            FType::scalar(BaseType::INT4),
            HirExprKind::Const(ConstVal::Int(10, 4)),
            span,
        );
        let mut file = None;
        let mut status = None;
        let mut form = None;
        let mut access = None;
        let mut action = None;
        let mut position = None;
        let mut recl = None;
        let mut iostat = None;
        let mut newunit = None;
        let mut modes = HirIoModes::default();

        for (i, c) in controls.iter().enumerate() {
            if let Some(k) = c.keyword.as_deref()
                && self.lower_io_mode(k, &c.value, &mut modes)
            {
                continue;
            }
            let IoControlVal::Expr(e) = &c.value else {
                continue;
            };
            match c.keyword.as_deref() {
                Some("unit") => unit = self.lower_io_int_ctrl(e, BaseType::INT4, "OPEN UNIT"),
                None if i == 0 => unit = self.lower_io_int_ctrl(e, BaseType::INT4, "OPEN UNIT"),
                Some("file") => file = Some(self.lower_io_char_ctrl(e, "OPEN FILE")),
                Some("status") => status = Some(self.lower_io_char_ctrl(e, "OPEN STATUS")),
                Some("form") => form = Some(self.lower_io_char_ctrl(e, "OPEN FORM")),
                Some("access") => access = Some(self.lower_io_char_ctrl(e, "OPEN ACCESS")),
                Some("action") => action = Some(self.lower_io_char_ctrl(e, "OPEN ACTION")),
                Some("position") => position = Some(self.lower_io_char_ctrl(e, "OPEN POSITION")),
                Some("recl") => recl = Some(self.lower_io_int_ctrl(e, BaseType::INT8, "OPEN RECL")),
                Some("iostat") => iostat = Some(self.lower_io_out_var(e, false, "OPEN IOSTAT")),
                Some("newunit") => newunit = Some(self.lower_io_out_var(e, false, "OPEN NEWUNIT")),
                _ => {}
            }
        }
        let unformatted = (form.as_ref())
            .and_then(const_char_value)
            .map(|f| f.trim_end().eq_ignore_ascii_case("unformatted"));
        self.check_io_modes(&modes, span, |_| {
            unformatted
                .unwrap_or(false)
                .then_some("a formatted connection")
        });
        HirStmtKind::Open {
            unit,
            file,
            status,
            form,
            access,
            action,
            position,
            recl,
            iostat,
            newunit,
            modes,
        }
    }

    /// Lower the mode specifier `key` of an OPEN or a data transfer statement into its
    /// place in `modes` (F2018 12.5.2); false when `key` is not one. A constant value is one
    /// the specifier takes, without leading blanks.
    fn lower_io_mode(&mut self, key: &str, value: &IoControlVal, modes: &mut HirIoModes) -> bool {
        let Some(k) = IO_MODES.iter().position(|m| m.0 == key) else {
            return false;
        };
        let IoControlVal::Expr(e) = value else {
            return false;
        };
        let name = key.to_ascii_uppercase();
        let v = self.lower_io_char_ctrl(e, &format!("{name}="));
        if let Some(text) = const_char_value(&v)
            && !IO_MODES[k]
                .1
                .iter()
                .any(|a| text.trim_end().eq_ignore_ascii_case(a))
        {
            let msg = format!("'{text}' is not a value of {name}=");
            self.ctx
                .errors
                .push(FortranError::new(Phase::Sema, e.span, msg));
        }
        modes[k] = Some(v);
        true
    }

    /// Report each mode specifier in `modes` that `needs` names a requirement for.
    fn check_io_modes(
        &mut self,
        modes: &HirIoModes,
        span: Span,
        needs: impl Fn(&str) -> Option<&'static str>,
    ) {
        for (m, (key, _)) in modes.iter().zip(IO_MODES) {
            if let (Some(_), Some(need)) = (m, needs(key)) {
                let msg = format!("{}= requires {need}", key.to_ascii_uppercase());
                self.ctx
                    .errors
                    .push(FortranError::new(Phase::Sema, span, msg));
            }
        }
    }

    pub(super) fn lower_close(&mut self, controls: &[IoControl], span: Span) -> HirStmtKind {
        let mut unit = HirExpr::new(
            FType::scalar(BaseType::INT4),
            HirExprKind::Const(ConstVal::Int(10, 4)),
            span,
        );
        let mut status = None;
        let mut iostat = None;
        for (i, c) in controls.iter().enumerate() {
            let IoControlVal::Expr(e) = &c.value else {
                continue;
            };
            match c.keyword.as_deref() {
                Some("unit") => unit = self.lower_io_int_ctrl(e, BaseType::INT4, "CLOSE UNIT"),
                None if i == 0 => unit = self.lower_io_int_ctrl(e, BaseType::INT4, "CLOSE UNIT"),
                Some("status") => status = Some(self.lower_io_char_ctrl(e, "CLOSE STATUS")),
                Some("iostat") => iostat = Some(self.lower_io_out_var(e, false, "CLOSE IOSTAT")),
                _ => {}
            }
        }
        HirStmtKind::Close {
            unit,
            status,
            iostat,
        }
    }

    pub(super) fn lower_file_pos(
        &mut self,
        op: FilePosOp,
        controls: &[IoControl],
        span: Span,
    ) -> HirStmtKind {
        let mut unit = HirExpr::new(
            FType::scalar(BaseType::INT4),
            HirExprKind::Const(ConstVal::Int(10, 4)),
            span,
        );
        let mut iostat = None;
        for (i, c) in controls.iter().enumerate() {
            let IoControlVal::Expr(e) = &c.value else {
                continue;
            };
            match c.keyword.as_deref() {
                Some("unit") => unit = self.lower_io_int_ctrl(e, BaseType::INT4, "file UNIT"),
                None if i == 0 => unit = self.lower_io_int_ctrl(e, BaseType::INT4, "file UNIT"),
                Some("iostat") => iostat = Some(self.lower_io_out_var(e, false, "IOSTAT")),
                _ => {}
            }
        }
        HirStmtKind::FilePos { op, unit, iostat }
    }

    pub(super) fn lower_inquire(&mut self, controls: &[IoControl], _span: Span) -> HirStmtKind {
        let mut unit = None;
        let mut file = None;
        let mut exist = None;
        let mut opened = None;
        let mut iostat = None;
        let mut size = None;
        for (i, c) in controls.iter().enumerate() {
            let IoControlVal::Expr(e) = &c.value else {
                continue;
            };
            match c.keyword.as_deref() {
                Some("unit") => {
                    unit = Some(self.lower_io_int_ctrl(e, BaseType::INT4, "INQUIRE UNIT"))
                }
                None if i == 0 => {
                    unit = Some(self.lower_io_int_ctrl(e, BaseType::INT4, "INQUIRE UNIT"))
                }
                Some("file") => file = Some(self.lower_io_char_ctrl(e, "INQUIRE FILE")),
                Some("exist") => exist = Some(self.lower_io_out_var(e, true, "INQUIRE EXIST")),
                Some("opened") => opened = Some(self.lower_io_out_var(e, true, "INQUIRE OPENED")),
                Some("iostat") => iostat = Some(self.lower_io_out_var(e, false, "INQUIRE IOSTAT")),
                Some("size") => size = Some(self.lower_io_out_var(e, false, "INQUIRE SIZE")),
                _ => {}
            }
        }
        HirStmtKind::Inquire {
            unit,
            file,
            exist,
            opened,
            iostat,
            size,
        }
    }
}

pub(super) fn type_contains_non_io_base(base: BaseType, types: &TypeTable) -> bool {
    match base {
        BaseType::Procedure | BaseType::CPtr => return true,
        BaseType::Derived(start) => {
            let mut seen = BTreeSet::new();
            let mut stack = alloc::vec![start];
            while let Some(did) = stack.pop() {
                if !seen.insert(did) {
                    continue;
                }
                if let Some(dt) = types.try_get_derived(did) {
                    for f in &dt.fields {
                        match f.ty.base {
                            BaseType::Procedure | BaseType::CPtr => return true,
                            BaseType::Derived(sub) => stack.push(sub),
                            _ => {}
                        }
                    }
                }
            }
        }
        _ => {}
    }
    false
}

/// The text of a constant character expression.
fn const_char_value(e: &HirExpr) -> Option<String> {
    match &e.kind {
        HirExprKind::Const(ConstVal::Char(bytes)) => {
            Some(String::from_utf8_lossy(bytes).into_owned())
        }
        _ => None,
    }
}
