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

use super::super::format::{format_diagnostic, format_error, input_format_diagnostic};
use super::ProcAnalyzer;
use super::expr::{
    expr_has_paren_in_designator, hir_expr_has_vector_subscript, hir_expr_is_lvalue_designator,
    is_null_intrinsic,
};
use super::stmt::LabelUse;

/// The type a variable an I/O specifier defines has to have.
#[derive(Clone, Copy)]
pub(super) enum IoVar {
    Int,
    Logical,
    Char,
}

/// An I/O statement, for the specifiers it takes.
#[derive(Clone, Copy)]
enum IoStmt {
    Open,
    Close,
    Read,
    Write,
    FilePos(FilePosOp),
    Inquire,
}

impl IoStmt {
    fn name(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Close => "CLOSE",
            Self::Read => "READ",
            Self::Write => "WRITE",
            Self::FilePos(FilePosOp::Rewind) => "REWIND",
            Self::FilePos(FilePosOp::Backspace) => "BACKSPACE",
            Self::FilePos(FilePosOp::Endfile) => "ENDFILE",
            Self::FilePos(FilePosOp::Flush) => "FLUSH",
            Self::Inquire => "INQUIRE",
        }
    }

    /// The specifiers that can appear without a keyword, in their places.
    fn positional(self) -> &'static [&'static str] {
        match self {
            Self::Read | Self::Write => &["unit", "fmt"],
            _ => &["unit"],
        }
    }

    /// The specifiers of the statement's syntax rule: R1205, R1209, R1213, R1227, R1229,
    /// and R1231 with the IOLENGTH= form of R1230.
    fn specifiers(self) -> &'static [&'static str] {
        match self {
            Self::Open => &[
                "unit",
                "access",
                "action",
                "asynchronous",
                "blank",
                "decimal",
                "delim",
                "encoding",
                "err",
                "file",
                "form",
                "iomsg",
                "iostat",
                "newunit",
                "pad",
                "position",
                "recl",
                "round",
                "sign",
                "status",
            ],
            Self::Close => &["unit", "iostat", "iomsg", "err", "status"],
            Self::Read | Self::Write => &[
                "unit",
                "fmt",
                "nml",
                "advance",
                "asynchronous",
                "blank",
                "decimal",
                "delim",
                "end",
                "eor",
                "err",
                "id",
                "iomsg",
                "iostat",
                "pad",
                "pos",
                "rec",
                "round",
                "sign",
                "size",
            ],
            Self::FilePos(_) => &["unit", "iomsg", "iostat", "err"],
            Self::Inquire => &[
                "unit",
                "file",
                "access",
                "action",
                "asynchronous",
                "blank",
                "decimal",
                "delim",
                "direct",
                "encoding",
                "err",
                "exist",
                "form",
                "formatted",
                "id",
                "iomsg",
                "iostat",
                "name",
                "named",
                "nextrec",
                "number",
                "opened",
                "pad",
                "pending",
                "pos",
                "position",
                "read",
                "readwrite",
                "recl",
                "round",
                "sequential",
                "sign",
                "size",
                "stream",
                "unformatted",
                "write",
                "iolength",
            ],
        }
    }
}

impl<'a, 'h, 'hv> ProcAnalyzer<'a, 'h, 'hv> {
    pub(super) fn lower_io_out_var(&mut self, e: &Expr, want: IoVar, label: &str) -> HirExpr {
        let he = self.lower_lvalue(e);
        let ty_ok = he.ty.is_scalar()
            && match want {
                IoVar::Int => he.ty.base.is_integer(),
                IoVar::Logical => he.ty.base.is_logical(),
                IoVar::Char => he.ty.base.is_character(),
            };
        if !ty_ok {
            let expected = match want {
                IoVar::Int => "INTEGER",
                IoVar::Logical => "LOGICAL",
                IoVar::Char => "CHARACTER",
            };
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
            self.label_refs
                .push((*value as u32, expr.span, LabelUse::Format));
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
        let stmt = if is_read { IoStmt::Read } else { IoStmt::Write };
        let mut unit = None;
        let mut fmt = None;
        let mut nml = false;
        let mut cond = HirIoCond::default();
        let mut advance = None;
        let mut rec = None;
        let mut modes = HirIoModes::default();
        let mut seen = Vec::new();
        for (i, ctrl) in controls.iter().enumerate() {
            let Some(key) = self.io_spec_key(stmt, controls, i, &mut seen, span) else {
                continue;
            };
            if self.lower_io_cond(key, &ctrl.value, &mut cond)
                || self.lower_io_mode(key, &ctrl.value, &mut modes)
            {
                continue;
            }
            match (key, &ctrl.value) {
                ("unit", IoControlVal::Star) => {
                    unit = Some(if is_read {
                        HirIoUnit::Stdin
                    } else {
                        HirIoUnit::Stdout
                    });
                }
                ("unit", IoControlVal::Expr(e)) => {
                    unit = Some(self.lower_transfer_unit(e, is_read))
                }
                ("fmt", IoControlVal::Star) => fmt = Some(HirIoFmt::ListDirected),
                (
                    "fmt",
                    IoControlVal::Expr(
                        e @ Expr {
                            kind: ExprKind::Var(gname),
                            ..
                        },
                    ),
                ) if ctrl.keyword.is_none() && self.namelists.contains_key(gname) => {
                    nml = true;
                    fmt = Some(self.lower_namelist_fmt(gname, is_read, e.span));
                }
                ("fmt", IoControlVal::Expr(e)) => fmt = Some(self.lower_io_fmt(e)),
                (
                    "nml",
                    IoControlVal::Expr(
                        e @ Expr {
                            kind: ExprKind::Var(gname),
                            ..
                        },
                    ),
                ) => {
                    nml = true;
                    fmt = Some(self.lower_namelist_fmt(gname, is_read, e.span));
                }
                ("nml", _) => self.io_error(span, "NML specifier must be a NAMELIST group name"),
                ("advance", IoControlVal::Expr(e)) => {
                    advance = Some(self.lower_io_char_ctrl(e, "ADVANCE="));
                }
                ("rec", IoControlVal::Expr(e)) => {
                    rec = Some(self.lower_io_int_ctrl(e, BaseType::INT8, "REC"));
                }
                ("end" | "eor" | "size", _) if !is_read => {
                    let name = key.to_ascii_uppercase();
                    self.io_error(span, &format!("{name}= cannot appear in a WRITE statement"));
                }
                _ => self.unsupported_io_spec(key, span),
            }
        }
        let fmt_given = fmt.is_some();
        let fmt = fmt.unwrap_or(HirIoFmt::Unformatted);
        let unit = unit.unwrap_or_else(|| {
            let what = if is_read { "READ" } else { "WRITE" };
            self.io_error(span, &format!("a {what} statement requires a unit"));
            HirIoUnit::Stdout
        });
        if !is_read && cond.end.is_some() {
            self.io_error(span, "END= cannot appear in a WRITE statement");
        }
        let internal = matches!(unit, HirIoUnit::InternalString(_));
        let list = matches!(fmt, HirIoFmt::ListDirected | HirIoFmt::Namelist { .. });
        if is_read {
            self.check_input_format(&fmt, span);
        }
        let unformatted = matches!(fmt, HirIoFmt::Unformatted);
        // F2018 12.6.2.1: C1216 for NML=, C1221 for ADVANCE=.
        if nml && (fmt_given && !matches!(fmt, HirIoFmt::Namelist { .. }) || !items.is_empty()) {
            self.io_error(
                span,
                "a namelist transfer takes neither a format nor an item list",
            );
        }
        const INPUT_YES: &str = "ADVANCE= on input is supported only as the constant 'YES'";
        let advance_no = match advance.as_ref().map(const_char_value) {
            None => false,
            Some(_) if internal || list || unformatted => {
                self.io_error(
                    span,
                    "ADVANCE= requires an explicit format and an external unit",
                );
                false
            }
            Some(Some(v)) => {
                let v = v.trim_end();
                if v.eq_ignore_ascii_case("yes") {
                    false
                } else if !v.eq_ignore_ascii_case("no") {
                    self.io_error(span, &format!("'{v}' is not a value of ADVANCE="));
                    false
                } else if is_read {
                    self.io_error(span, INPUT_YES);
                    false
                } else {
                    true
                }
            }
            Some(None) if is_read => {
                self.io_error(span, INPUT_YES);
                false
            }
            Some(None) => {
                let msg = "ADVANCE= with a value known only at run time is not supported";
                self.io_error(span, msg);
                false
            }
        };

        // F2018 12.6.2.1: REC= selects a record of an external unit, transferred under an
        // explicit format or unformatted, without END= or ADVANCE=.
        let rec_conflict = if rec.is_none() {
            None
        } else if !matches!(unit, HirIoUnit::UnitNum(_)) {
            Some("REC= requires an external unit number")
        } else if list {
            Some("REC= cannot appear in a list-directed or namelist data transfer")
        } else if cond.end.is_some() {
            Some("REC= and END= cannot both appear")
        } else if advance.is_some() {
            Some("REC= and ADVANCE= cannot both appear")
        } else {
            None
        };
        if let Some(msg) = rec_conflict {
            self.io_error(span, msg);
        }
        self.check_io_modes(&modes, span, |k| match k {
            _ if unformatted => Some("a formatted data transfer"),
            "blank" | "pad" if !is_read => Some("input"),
            "sign" | "delim" if is_read => Some("output"),
            "delim" if !list => Some("list-directed or namelist output"),
            _ => None,
        });
        if is_read && list {
            self.check_list_input_modes(&modes, span);
        }
        let hitems = items
            .iter()
            .map(|it| self.lower_io_item(it, is_read))
            .collect();
        if is_read {
            HirStmtKind::Read {
                unit,
                fmt,
                cond,
                rec,
                modes,
                items: hitems,
            }
        } else {
            HirStmtKind::Write {
                unit,
                fmt,
                cond,
                advance_no,
                rec,
                modes,
                items: hitems,
            }
        }
    }

    /// The io-unit `e` of a data transfer statement: an internal file or a unit number.
    fn lower_transfer_unit(&mut self, e: &Expr, is_read: bool) -> HirIoUnit {
        let he = self.lower_expr(e);
        self.reject_null_expr(&he, "I/O UNIT");
        if he.ty.base.is_character() {
            if hir_expr_has_vector_subscript(&he) {
                self.io_error(
                    e.span,
                    "internal file cannot be an array section with a vector subscript",
                );
            }
            self.reject_assumed_size(&he, "internal file");
            // An internal file is a character variable (F2018 R1203), not a constant or an
            // expression, and output defines it.
            if expr_has_paren_in_designator(e) || !hir_expr_is_lvalue_designator(&he) {
                self.io_error(e.span, "internal file must be a CHARACTER variable");
            } else if !is_read && !self.hir_expr_value_is_modifiable(&he) {
                self.io_error(
                    e.span,
                    "internal file in WRITE must be a modifiable CHARACTER variable",
                );
            }
            HirIoUnit::InternalString(he)
        } else if he.ty.is_scalar() && he.ty.base.is_integer() {
            HirIoUnit::UnitNum(Self::coerce_expr_base(he, BaseType::INT4))
        } else {
            if !is_null_intrinsic(&he) {
                self.io_error(
                    e.span,
                    "I/O UNIT must be '*', a scalar INTEGER, or a CHARACTER internal file",
                );
            }
            HirIoUnit::UnitNum(HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(6, 4)),
                e.span,
            ))
        }
    }

    /// The keyword of control `i` of statement `stmt`, `UNIT=` or `FMT=` for one written
    /// without, after checking that the statement takes it once (F2018 12.5.6, 12.5.7,
    /// 12.6.2, 12.8, 12.9, 12.10); `None`, reported, when it does not.
    fn io_spec_key<'c>(
        &mut self,
        stmt: IoStmt,
        controls: &'c [IoControl],
        i: usize,
        seen: &mut Vec<&'c str>,
        span: Span,
    ) -> Option<&'c str> {
        let positional = stmt.positional();
        let key = match controls[i].keyword.as_deref() {
            Some(k) => k,
            None if i < positional.len() && controls[..i].iter().all(|c| c.keyword.is_none()) => {
                positional[i]
            }
            None => {
                let msg = if positional.len() > 1 {
                    "only the unit and then the format can appear without a keyword"
                } else {
                    "only the unit, first in the list, can appear without a keyword"
                };
                self.io_error(span, msg);
                return None;
            }
        };
        let name = key.to_ascii_uppercase();
        let what = stmt.name();
        if !stmt.specifiers().contains(&key) {
            self.io_error(
                span,
                &format!("{name}= is not a specifier of the {what} statement"),
            );
            return None;
        }
        if seen.contains(&key) {
            self.io_error(span, &format!("{name}= appears more than once"));
            return None;
        }
        seen.push(key);
        if matches!(controls[i].value, IoControlVal::Star) && !positional.contains(&key) {
            self.io_error(span, &format!("{name}= cannot be '*'"));
            return None;
        }
        Some(key)
    }

    /// Lower the condition specifier `key` (F2018 12.11), IOSTAT=, IOMSG=, ERR=, or END=,
    /// into `cond`; false when `key` is not one.
    fn lower_io_cond(&mut self, key: &str, value: &IoControlVal, cond: &mut HirIoCond) -> bool {
        let IoControlVal::Expr(e) = value else {
            return false;
        };
        match key {
            "iostat" => cond.iostat = Some(self.lower_io_out_var(e, IoVar::Int, "IOSTAT")),
            "iomsg" => cond.iomsg = Some(self.lower_io_out_var(e, IoVar::Char, "IOMSG")),
            "err" | "end" => {
                let name = key.to_ascii_uppercase();
                let label = match e.kind {
                    ExprKind::IntLit { value, .. } => u32::try_from(value).ok(),
                    _ => None,
                };
                match label {
                    Some(l) => self.label_refs.push((l, e.span, LabelUse::Branch)),
                    None => self.io_error(e.span, &format!("{name}= must be a statement label")),
                }
                *if key == "err" {
                    &mut cond.err
                } else {
                    &mut cond.end
                } = label;
            }
            _ => return false,
        }
        true
    }

    /// Report the specifier `key`, one the statement takes, as not implemented.
    fn unsupported_io_spec(&mut self, key: &str, span: Span) {
        let name = key.to_ascii_uppercase();
        self.io_error(span, &format!("{name}= is not supported"));
    }

    fn io_error(&mut self, span: Span, msg: &str) {
        (self.ctx.errors).push(FortranError::new(Phase::Sema, span, String::from(msg)));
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
        let mut unit = None;
        let mut file = None;
        let mut status = None;
        let mut form = None;
        let mut access = None;
        let mut action = None;
        let mut position = None;
        let mut recl = None;
        let mut cond = HirIoCond::default();
        let mut newunit = None;
        let mut modes = HirIoModes::default();
        let mut seen = Vec::new();
        for (i, c) in controls.iter().enumerate() {
            let Some(key) = self.io_spec_key(IoStmt::Open, controls, i, &mut seen, span) else {
                continue;
            };
            if self.lower_io_cond(key, &c.value, &mut cond)
                || self.lower_io_mode(key, &c.value, &mut modes)
            {
                continue;
            }
            let IoControlVal::Expr(e) = &c.value else {
                continue;
            };
            match key {
                "unit" => unit = Some(self.lower_io_int_ctrl(e, BaseType::INT4, "OPEN UNIT")),
                "file" => file = Some(self.lower_io_char_ctrl(e, "OPEN FILE")),
                "status" => status = Some(self.lower_io_char_ctrl(e, "OPEN STATUS")),
                "form" => form = Some(self.lower_io_char_ctrl(e, "OPEN FORM")),
                "access" => access = Some(self.lower_io_char_ctrl(e, "OPEN ACCESS")),
                "action" => action = Some(self.lower_io_char_ctrl(e, "OPEN ACTION")),
                "position" => position = Some(self.lower_io_char_ctrl(e, "OPEN POSITION")),
                "recl" => recl = Some(self.lower_io_int_ctrl(e, BaseType::INT8, "OPEN RECL")),
                "newunit" => {
                    newunit = Some(self.lower_io_out_var(e, IoVar::Int, "OPEN NEWUNIT"));
                }
                _ => self.unsupported_io_spec(key, span),
            }
        }
        // F2018 12.5.6.2: C1204 and C1205.
        if unit.is_some() == newunit.is_some() {
            self.io_error(span, "an OPEN statement takes either a unit or NEWUNIT=");
        }
        // 12.5.6.10 p2 and 12.5.6.12 p1.
        let st = (status.as_ref())
            .and_then(const_char_value)
            .map(|s| s.trim_end().to_ascii_uppercase());
        let scratch = st.as_deref() == Some("SCRATCH");
        let file_rule = if file.is_some() {
            scratch.then(|| String::from("FILE= cannot appear with STATUS='SCRATCH'"))
        } else if let Some(s @ ("NEW" | "REPLACE")) = st.as_deref() {
            Some(format!("STATUS='{s}' requires FILE="))
        } else if newunit.is_some() && !scratch && (status.is_none() || st.is_some()) {
            Some(String::from("NEWUNIT= requires FILE= or STATUS='SCRATCH'"))
        } else {
            None
        };
        if let Some(msg) = file_rule {
            self.io_error(span, &msg);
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
            unit: unit.unwrap_or_else(|| Self::unit_zero(span)),
            file,
            status,
            form,
            access,
            action,
            position,
            recl,
            cond,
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

    /// List-directed and namelist input read a value with a decimal point and round it to
    /// nearest; DECIMAL= and ROUND= naming another mode, or a mode known only at run time,
    /// are not supported there.
    fn check_list_input_modes(&mut self, modes: &HirIoModes, span: Span) {
        const TAKEN: [(usize, &[&str]); 2] =
            [(1, &["point"]), (4, &["nearest", "processor_defined"])];
        for (k, taken) in TAKEN {
            let Some(v) = &modes[k] else { continue };
            let name = IO_MODES[k].0.to_ascii_uppercase();
            let msg = match const_char_value(v) {
                None => format!(
                    "{name}= on list-directed or namelist input is supported only as a constant"
                ),
                Some(t) => {
                    let t = t.trim_end().to_ascii_lowercase();
                    if taken.contains(&t.as_str()) || !IO_MODES[k].1.contains(&t.as_str()) {
                        continue;
                    }
                    format!(
                        "{name}='{}' on list-directed or namelist input is not supported",
                        t.to_ascii_uppercase()
                    )
                }
            };
            self.io_error(span, &msg);
        }
    }

    /// Report a constant format of an input statement, or the FORMAT statement it names,
    /// that is valid only for output.
    fn check_input_format(&mut self, fmt: &HirIoFmt, span: Span) {
        let spec = match fmt {
            HirIoFmt::Label(l) => self.formats.get(l).map(|s| format!("({s})")),
            HirIoFmt::Expr(HirExpr {
                kind: HirExprKind::Const(ConstVal::Char(t)),
                ..
            }) => Some(String::from_utf8_lossy(t).into_owned()),
            _ => None,
        };
        if let Some(spec) = spec.filter(|s| format_error(s).is_none()) {
            self.ctx.errors.extend(input_format_diagnostic(&spec, span));
        }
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
        let mut status = None;
        let (unit, cond) = self.lower_unit_spec(IoStmt::Close, controls, span, |this, key, e| {
            (key == "status").then(|| status = Some(this.lower_io_char_ctrl(e, "CLOSE STATUS")))
        });
        HirStmtKind::Close { unit, status, cond }
    }

    pub(super) fn lower_file_pos(
        &mut self,
        op: FilePosOp,
        controls: &[IoControl],
        span: Span,
    ) -> HirStmtKind {
        let (unit, cond) =
            self.lower_unit_spec(IoStmt::FilePos(op), controls, span, |_, _, _| None);
        HirStmtKind::FilePos { op, unit, cond }
    }

    /// The unit and the condition specifiers of a CLOSE, file positioning, or FLUSH
    /// statement `stmt`, each other specifier through `other`, which yields `None` for one
    /// it does not implement.
    fn lower_unit_spec(
        &mut self,
        stmt: IoStmt,
        controls: &[IoControl],
        span: Span,
        mut other: impl FnMut(&mut Self, &str, &Expr) -> Option<()>,
    ) -> (HirExpr, HirIoCond) {
        let mut unit = None;
        let mut cond = HirIoCond::default();
        let mut seen = Vec::new();
        for (i, c) in controls.iter().enumerate() {
            let Some(key) = self.io_spec_key(stmt, controls, i, &mut seen, span) else {
                continue;
            };
            if self.lower_io_cond(key, &c.value, &mut cond) {
                continue;
            }
            let IoControlVal::Expr(e) = &c.value else {
                continue;
            };
            if key == "unit" {
                let what = format!("{} UNIT", stmt.name());
                unit = Some(self.lower_io_int_ctrl(e, BaseType::INT4, &what));
            } else if other(self, key, e).is_none() {
                self.unsupported_io_spec(key, span);
            }
        }
        let unit = unit.unwrap_or_else(|| {
            self.io_error(
                span,
                &format!("a {} statement requires a unit", stmt.name()),
            );
            Self::unit_zero(span)
        });
        (unit, cond)
    }

    fn unit_zero(span: Span) -> HirExpr {
        HirExpr::new(
            FType::scalar(BaseType::INT4),
            HirExprKind::Const(ConstVal::Int(0, 4)),
            span,
        )
    }

    pub(super) fn lower_inquire(&mut self, controls: &[IoControl], span: Span) -> HirStmtKind {
        let mut unit = None;
        let mut file = None;
        let mut exist = None;
        let mut opened = None;
        let mut cond = HirIoCond::default();
        let mut size = None;
        let mut seen = Vec::new();
        for (i, c) in controls.iter().enumerate() {
            let Some(key) = self.io_spec_key(IoStmt::Inquire, controls, i, &mut seen, span) else {
                continue;
            };
            if self.lower_io_cond(key, &c.value, &mut cond) {
                continue;
            }
            let IoControlVal::Expr(e) = &c.value else {
                continue;
            };
            match key {
                "unit" => unit = Some(self.lower_io_int_ctrl(e, BaseType::INT4, "INQUIRE UNIT")),
                "file" => file = Some(self.lower_io_char_ctrl(e, "INQUIRE FILE")),
                "exist" => exist = Some(self.lower_io_out_var(e, IoVar::Logical, "INQUIRE EXIST")),
                "opened" => {
                    opened = Some(self.lower_io_out_var(e, IoVar::Logical, "INQUIRE OPENED"));
                }
                "size" => size = Some(self.lower_io_out_var(e, IoVar::Int, "INQUIRE SIZE")),
                _ => self.unsupported_io_spec(key, span),
            }
        }
        // F2018 12.10.2.1: C1246.
        if unit.is_some() == file.is_some() {
            self.io_error(span, "an INQUIRE statement takes either a unit or FILE=");
        }
        HirStmtKind::Inquire {
            unit,
            file,
            exist,
            opened,
            cond,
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
