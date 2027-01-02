//! Procedure resolution, generic overload selection, call marshaling, and intrinsic subroutines.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::hir::*;
use crate::fortran::span::Span;
use crate::fortran::types::*;

use super::super::builtins::unsupported_module_procedure;
use super::super::intrinsics::{SpecificType, lookup_intrinsic_fn, lookup_intrinsic_sub};
use super::super::{ModuleProcSig, const_base_assignable};
use super::expr::{
    combine_array_shapes, expr_has_paren_in_designator, hir_expr_has_vector_subscript,
    hir_expr_is_lvalue_designator, is_moldless_null_intrinsic, is_null_intrinsic,
};
use super::{ProcAnalyzer, ProcRefLookup};
use crate::fortran::kinds::Kinds;

impl<'a, 'h, 'hv> ProcAnalyzer<'a, 'h, 'hv> {
    pub(super) fn bind_raw_keyword_args<'e>(
        &mut self,
        raw_args: &'e [CallArg],
        keywords: &[&str],
        callee_label: &str,
        span: Span,
    ) -> Vec<Option<&'e Expr>> {
        let mut slots: Vec<Option<&'e Expr>> = alloc::vec![None; keywords.len()];
        let mut pos = 0usize;
        let mut seen_kw = false;
        for a in raw_args {
            let CallArg::Value { keyword, expr } = a else {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("invalid argument in `{callee_label}`"),
                ));
                continue;
            };
            if let Some(kw) = keyword {
                seen_kw = true;
                if let Some(idx) = keywords.iter().position(|&k| k == kw) {
                    if slots[idx].is_some() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!("duplicate keyword argument `{kw}` in `{callee_label}`"),
                        ));
                    } else {
                        slots[idx] = Some(expr);
                    }
                } else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        expr.span,
                        format!("unknown keyword argument `{kw}` in `{callee_label}`"),
                    ));
                }
            } else if seen_kw {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!("positional argument after keyword argument in `{callee_label}`"),
                ));
            } else if pos >= slots.len() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!("too many arguments in `{callee_label}`"),
                ));
            } else if slots[pos].is_some() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!("duplicate argument in `{callee_label}`"),
                ));
                pos += 1;
            } else {
                slots[pos] = Some(expr);
                pos += 1;
            }
        }
        slots
    }

    pub(super) fn lower_intrinsic_sub(
        &mut self,
        kind: IntrinsicSubKind,
        keywords: &[&str],
        raw_args: &[CallArg],
        span: Span,
    ) -> HirStmtKind {
        let label = match kind {
            IntrinsicSubKind::CpuTime => "CPU_TIME",
            IntrinsicSubKind::SystemClock => "SYSTEM_CLOCK",
            IntrinsicSubKind::DateAndTime => "DATE_AND_TIME",
            IntrinsicSubKind::RandomNumber => "RANDOM_NUMBER",
            IntrinsicSubKind::RandomSeed => "RANDOM_SEED",
            IntrinsicSubKind::GetCommandArgument => "GET_COMMAND_ARGUMENT",
            IntrinsicSubKind::GetEnvironmentVariable => "GET_ENVIRONMENT_VARIABLE",
            IntrinsicSubKind::MoveAlloc => "MOVE_ALLOC",
            IntrinsicSubKind::Mvbits => "MVBITS",
            IntrinsicSubKind::CFPointer => "C_F_POINTER",
            IntrinsicSubKind::Exit => "EXIT",
            IntrinsicSubKind::ExecuteCommandLine => "EXECUTE_COMMAND_LINE",
        };
        let raw_slots = self.bind_raw_keyword_args(raw_args, keywords, label, span);
        let is_slot_target = |idx: usize| -> bool {
            match kind {
                IntrinsicSubKind::MoveAlloc => idx <= 1,
                IntrinsicSubKind::CFPointer => idx == 1,
                _ => false,
            }
        };
        let is_out_slot = |idx: usize| -> bool {
            match kind {
                IntrinsicSubKind::CpuTime => idx == 0,
                IntrinsicSubKind::SystemClock => idx <= 2,
                IntrinsicSubKind::DateAndTime => idx <= 3,
                IntrinsicSubKind::RandomNumber => idx == 0,
                IntrinsicSubKind::RandomSeed => idx == 0 || idx == 2,
                IntrinsicSubKind::GetCommandArgument | IntrinsicSubKind::GetEnvironmentVariable => {
                    matches!(idx, 1..=3)
                }
                IntrinsicSubKind::ExecuteCommandLine => matches!(idx, 2..=4),
                IntrinsicSubKind::Mvbits => idx == 3,
                IntrinsicSubKind::MoveAlloc
                | IntrinsicSubKind::CFPointer
                | IntrinsicSubKind::Exit => false,
            }
        };
        let args: Vec<Option<HirExpr>> = raw_slots
            .iter()
            .enumerate()
            .map(|(i, opt)| {
                opt.map(|e| {
                    let he = if is_slot_target(i) {
                        self.lower_slot_designator(e)
                    } else if is_out_slot(i) {
                        self.lower_lvalue(e)
                    } else {
                        let he = self.lower_expr(e);
                        self.reject_null_expr(&he, label);
                        he
                    };
                    self.reject_assumed_size(&he, label);
                    he
                })
            })
            .collect();

        match kind {
            IntrinsicSubKind::CpuTime => match args.first().and_then(|o| o.as_ref()) {
                Some(t) if t.ty.is_scalar() && t.ty.base.is_real() => {}
                Some(t) => self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    t.span,
                    String::from("CPU_TIME TIME argument must be a scalar REAL variable"),
                )),
                None => self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("CPU_TIME requires a TIME argument"),
                )),
            },
            IntrinsicSubKind::SystemClock => {
                if let Some(Some(c)) = args.first()
                    && (!c.ty.is_scalar() || !c.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        c.span,
                        String::from("SYSTEM_CLOCK COUNT must be a scalar INTEGER variable"),
                    ));
                }
                if let Some(Some(r)) = args.get(1)
                    && (!r.ty.is_scalar() || !(r.ty.base.is_integer() || r.ty.base.is_real()))
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        r.span,
                        String::from(
                            "SYSTEM_CLOCK COUNT_RATE must be a scalar INTEGER or REAL variable",
                        ),
                    ));
                }
                if let Some(Some(m)) = args.get(2)
                    && (!m.ty.is_scalar() || !m.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        m.span,
                        String::from("SYSTEM_CLOCK COUNT_MAX must be a scalar INTEGER variable"),
                    ));
                }
            }
            IntrinsicSubKind::DateAndTime => {
                for (i, aname) in [(0, "DATE"), (1, "TIME"), (2, "ZONE")] {
                    if let Some(Some(c)) = args.get(i)
                        && (!c.ty.is_scalar() || !c.ty.base.is_character())
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            c.span,
                            format!("DATE_AND_TIME {aname} must be a scalar CHARACTER variable"),
                        ));
                    }
                }
                if let Some(Some(v)) = args.get(3)
                    && (v.ty.rank() != 1 || !v.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        v.span,
                        String::from("DATE_AND_TIME VALUES must be a rank-1 INTEGER array"),
                    ));
                }
            }
            IntrinsicSubKind::RandomNumber => match args.first().and_then(|o| o.as_ref()) {
                Some(h) if h.ty.base.is_real() => {}
                Some(h) => self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    h.span,
                    String::from("RANDOM_NUMBER HARVEST must be a REAL variable"),
                )),
                None => self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("RANDOM_NUMBER requires a HARVEST argument"),
                )),
            },
            IntrinsicSubKind::RandomSeed => {
                if let Some(Some(sz)) = args.first()
                    && (!sz.ty.is_scalar() || !sz.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sz.span,
                        String::from("RANDOM_SEED SIZE must be a scalar INTEGER variable"),
                    ));
                }
                if let Some(Some(put)) = args.get(1)
                    && (put.ty.rank() != 1 || !put.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        put.span,
                        String::from("RANDOM_SEED PUT must be a rank-1 INTEGER array"),
                    ));
                }
                if let Some(Some(get)) = args.get(2)
                    && (get.ty.rank() != 1 || !get.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        get.span,
                        String::from("RANDOM_SEED GET must be a rank-1 INTEGER array"),
                    ));
                }
            }
            IntrinsicSubKind::GetCommandArgument => {
                match args.first().and_then(|o| o.as_ref()) {
                    Some(n) if n.ty.is_scalar() && n.ty.base.is_integer() => {}
                    Some(n) => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        n.span,
                        String::from("GET_COMMAND_ARGUMENT NUMBER must be a scalar INTEGER"),
                    )),
                    None => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("GET_COMMAND_ARGUMENT requires a NUMBER argument"),
                    )),
                }
                if let Some(Some(v)) = args.get(1)
                    && (!v.ty.is_scalar() || !v.ty.base.is_character())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        v.span,
                        String::from(
                            "GET_COMMAND_ARGUMENT VALUE must be a scalar CHARACTER variable",
                        ),
                    ));
                }
                for (i, aname) in [(2, "LENGTH"), (3, "STATUS")] {
                    if let Some(Some(x)) = args.get(i)
                        && (!x.ty.is_scalar() || !x.ty.base.is_integer())
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            x.span,
                            format!(
                                "GET_COMMAND_ARGUMENT {aname} must be a scalar INTEGER variable"
                            ),
                        ));
                    }
                }
            }
            IntrinsicSubKind::GetEnvironmentVariable => {
                match args.first().and_then(|o| o.as_ref()) {
                    Some(n) if n.ty.is_scalar() && n.ty.base.is_character() => {}
                    Some(n) => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        n.span,
                        String::from("GET_ENVIRONMENT_VARIABLE NAME must be a scalar CHARACTER"),
                    )),
                    None => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("GET_ENVIRONMENT_VARIABLE requires a NAME argument"),
                    )),
                }
                if let Some(Some(v)) = args.get(1)
                    && (!v.ty.is_scalar() || !v.ty.base.is_character())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        v.span,
                        String::from(
                            "GET_ENVIRONMENT_VARIABLE VALUE must be a scalar CHARACTER variable",
                        ),
                    ));
                }
                for (i, aname) in [(2, "LENGTH"), (3, "STATUS")] {
                    if let Some(Some(x)) = args.get(i)
                        && (!x.ty.is_scalar() || !x.ty.base.is_integer())
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            x.span,
                            format!(
                                "GET_ENVIRONMENT_VARIABLE {aname} must be a scalar INTEGER variable"
                            ),
                        ));
                    }
                }
                if let Some(Some(t)) = args.get(4)
                    && (!t.ty.is_scalar() || !t.ty.base.is_logical())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        t.span,
                        String::from("GET_ENVIRONMENT_VARIABLE TRIM_NAME must be scalar LOGICAL"),
                    ));
                }
            }
            IntrinsicSubKind::MoveAlloc => {
                match (
                    args.first().and_then(|o| o.as_ref()),
                    args.get(1).and_then(|o| o.as_ref()),
                ) {
                    (Some(from_e), Some(to_e)) => {
                        let (from_alloc, _) = self.hir_expr_alloc_ptr(from_e);
                        let (to_alloc, _) = self.hir_expr_alloc_ptr(to_e);
                        if !from_alloc || !self.hir_expr_slot_is_modifiable(from_e) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                from_e.span,
                                String::from("MOVE_ALLOC FROM must be a modifiable ALLOCATABLE"),
                            ));
                        }
                        if !to_alloc || !self.hir_expr_slot_is_modifiable(to_e) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                to_e.span,
                                String::from("MOVE_ALLOC TO must be a modifiable ALLOCATABLE"),
                            ));
                        }
                        if from_e.ty.rank() != to_e.ty.rank() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                format!(
                                    "MOVE_ALLOC FROM rank ({}) does not match TO rank ({})",
                                    from_e.ty.rank(),
                                    to_e.ty.rank()
                                ),
                            ));
                        }
                        if !base_types_compatible(from_e.ty.base, to_e.ty.base, &self.ctx.types)
                            || !char_const_lens_match(from_e.ty.base, to_e.ty.base)
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("MOVE_ALLOC FROM and TO have incompatible types"),
                            ));
                        }
                    }
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("MOVE_ALLOC requires FROM and TO arguments"),
                    )),
                }
            }
            IntrinsicSubKind::Mvbits => {
                if args.iter().any(Option::is_none) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("MVBITS requires 5 arguments"),
                    ));
                } else {
                    let mut elem_rank: Option<usize> = None;
                    for a in args.iter().flatten() {
                        if !a.ty.base.is_integer() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                a.span,
                                String::from("MVBITS arguments must have INTEGER type"),
                            ));
                        }
                        if a.ty.is_array() {
                            if let Some(er) = elem_rank {
                                if er != a.ty.rank() {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        a.span,
                                        String::from("non-conformable array ranks in MVBITS"),
                                    ));
                                }
                            } else {
                                elem_rank = Some(a.ty.rank());
                            }
                        }
                    }
                    if let (Some(Some(from_e)), Some(Some(to_e))) = (args.first(), args.get(3))
                        && from_e.ty.base.is_integer()
                        && to_e.ty.base.is_integer()
                        && from_e.ty.base != to_e.ty.base
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            to_e.span,
                            String::from(
                                "MVBITS TO and FROM arguments must have the same INTEGER kind",
                            ),
                        ));
                    }
                    if let (Some(er), Some(Some(to_e))) = (elem_rank, args.get(3))
                        && to_e.ty.rank() != er
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            to_e.span,
                            format!("MVBITS TO argument must be an array of rank {er}"),
                        ));
                    }
                }
            }
            IntrinsicSubKind::CFPointer => {
                match (
                    args.first().and_then(|o| o.as_ref()),
                    args.get(1).and_then(|o| o.as_ref()),
                ) {
                    (Some(cp_e), Some(fp_e)) => {
                        if !cp_e.ty.is_scalar() || cp_e.ty.base != BaseType::CPtr {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                cp_e.span,
                                String::from("C_F_POINTER CPTR must be a scalar TYPE(C_PTR)"),
                            ));
                        }
                        let (_, fp_ptr) = self.hir_expr_alloc_ptr(fp_e);
                        if !fp_ptr || !self.hir_expr_slot_is_modifiable(fp_e) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                fp_e.span,
                                String::from("C_F_POINTER FPTR must be a modifiable POINTER"),
                            ));
                        } else if fp_e.ty.base == BaseType::Procedure {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                fp_e.span,
                                String::from("C_F_POINTER FPTR cannot be a procedure pointer"),
                            ));
                        }
                        match (fp_e.ty.is_array(), args.get(2).and_then(|o| o.as_ref())) {
                            (true, Some(sh_e)) => {
                                if sh_e.ty.rank() != 1 || !sh_e.ty.base.is_integer() {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        sh_e.span,
                                        String::from(
                                            "C_F_POINTER SHAPE must be a rank-1 INTEGER array",
                                        ),
                                    ));
                                } else if let Some(n) =
                                    sh_e.ty.array.as_ref().and_then(ArrayType::const_len)
                                    && n != fp_e.ty.rank()
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        sh_e.span,
                                        format!(
                                            "C_F_POINTER SHAPE size ({n}) does not match FPTR rank ({})",
                                            fp_e.ty.rank()
                                        ),
                                    ));
                                }
                            }
                            (true, None) => self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("C_F_POINTER requires SHAPE for array FPTR"),
                            )),
                            (false, Some(sh_e)) => self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                sh_e.span,
                                String::from("C_F_POINTER SHAPE is not allowed for scalar FPTR"),
                            )),
                            (false, None) => {}
                        }
                    }
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("C_F_POINTER requires CPTR and FPTR arguments"),
                    )),
                }
            }
            IntrinsicSubKind::Exit => {
                if let Some(Some(st)) = args.first()
                    && (!st.ty.is_scalar() || !st.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        st.span,
                        String::from("EXIT STATUS argument must be a scalar INTEGER"),
                    ));
                }
            }
            IntrinsicSubKind::ExecuteCommandLine => {
                match args.first().and_then(|o| o.as_ref()) {
                    Some(cmd) if cmd.ty.is_scalar() && cmd.ty.base.is_character() => {}
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("EXECUTE_COMMAND_LINE COMMAND must be a scalar CHARACTER"),
                    )),
                }
                if let Some(Some(w)) = args.get(1)
                    && (!w.ty.is_scalar() || !w.ty.base.is_logical())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        w.span,
                        String::from("EXECUTE_COMMAND_LINE WAIT must be a scalar LOGICAL"),
                    ));
                }
                for (idx, nm) in [(2, "EXITSTAT"), (3, "CMDSTAT")] {
                    if let Some(Some(v)) = args.get(idx)
                        && (!v.ty.is_scalar() || !v.ty.base.is_integer())
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            v.span,
                            format!("EXECUTE_COMMAND_LINE {nm} must be a scalar INTEGER"),
                        ));
                    }
                }
                if let Some(Some(m)) = args.get(4)
                    && (!m.ty.is_scalar() || !m.ty.base.is_character())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        m.span,
                        String::from("EXECUTE_COMMAND_LINE CMDMSG must be a scalar CHARACTER"),
                    ));
                }
            }
        }
        HirStmtKind::IntrinsicSub { kind, args }
    }

    pub(super) fn lower_call_stmt(
        &mut self,
        name: &str,
        raw_args: &[CallArg],
        span: Span,
    ) -> HirStmtKind {
        // Check intrinsic subroutines first (unless declared EXTERNAL or shadowed by a local/host/module entity).
        let is_proc_var = self
            .local_map
            .get(name)
            .is_some_and(|&lid| self.locals[lid.0 as usize].ty.base == BaseType::Procedure)
            || self
                .mod_vars
                .get(name)
                .is_some_and(|mv| mv.ty.base == BaseType::Procedure)
            || (!self.shadowed_host_names.contains(name)
                && self.host.as_deref().is_some_and(|h| {
                    h.host_local_map.get(name).is_some_and(|&hlid| {
                        h.host_locals[hlid.0 as usize].ty.base == BaseType::Procedure
                    })
                }));
        let is_non_proc_var = self
            .local_map
            .get(name)
            .is_some_and(|&lid| self.locals[lid.0 as usize].ty.base != BaseType::Procedure)
            || self
                .mod_vars
                .get(name)
                .is_some_and(|mv| mv.ty.base != BaseType::Procedure)
            || (!self.shadowed_host_names.contains(name)
                && self.host.as_deref().is_some_and(|h| {
                    h.host_local_map.get(name).is_some_and(|&hlid| {
                        h.host_locals[hlid.0 as usize].ty.base != BaseType::Procedure
                    })
                }));
        let is_main_prog = self.is_main_program_name(name);
        let intr_target = self
            .intrinsic_names
            .get(name)
            .cloned()
            .unwrap_or_else(|| String::from(name));
        if !self.external_names.contains_key(name)
            && !self.visible_procs.contains_key(name)
            && !self.generics.contains_key(name)
            && !is_proc_var
            && !is_non_proc_var
            && !is_main_prog
            && !self.constants.contains_key(name)
            && !self.derived_map.contains_key(name)
            && !self.is_visible_stmt_func(name)
            && let Some((kind, keywords)) = lookup_intrinsic_sub(&intr_target)
        {
            return self.lower_intrinsic_sub_checked(name, kind, keywords, raw_args, span);
        }

        // Separate alternate return labels `*100` from normal arguments.
        let mut alt_returns = Vec::new();
        let mut alt_idx = 0i32;
        let mut non_alt_args: Vec<&CallArg> = Vec::new();
        for a in raw_args {
            if let CallArg::AltReturn(lbl) = a {
                alt_idx += 1;
                alt_returns.push((alt_idx, *lbl));
            } else {
                non_alt_args.push(a);
            }
        }

        // Check generic interface overload.
        if let Some(cands) = self.generics.get(name).cloned() {
            let err_mark = self.ctx.errors.len();
            let lowered_vals: Vec<(Option<String>, HirExpr, bool)> = non_alt_args
                .iter()
                .map(|a| self.lower_call_arg_expr(a, false, span))
                .collect();
            if let Some(sig) = self.select_overload(
                &cands,
                &lowered_vals,
                SubprogramKind::Subroutine,
                Some(raw_args),
            ) {
                let callee = self.callee_from_sig(&sig);
                let bound = self.marshal_explicit_args(&sig, &lowered_vals, span);
                return HirStmtKind::Call {
                    callee,
                    args: bound,
                    alt_returns,
                    is_elemental: sig.is_elemental,
                };
            }
            if !self.external_names.contains_key(name)
                && !self.derived_map.contains_key(name)
                && !self.visible_procs.get(name).is_some_and(|s| !s.is_abstract)
                && let Some((kind, keywords)) = lookup_intrinsic_sub(&intr_target)
            {
                self.ctx.errors.truncate(err_mark);
                return self.lower_intrinsic_sub_checked(name, kind, keywords, raw_args, span);
            }
            if !self.visible_procs.get(name).is_some_and(|s| !s.is_abstract) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("no matching specific subroutine for generic `{name}`"),
                ));
                return HirStmtKind::Continue;
            }
            self.ctx.errors.truncate(err_mark);
        }

        // Check dummy procedure argument or procedure pointer (local, host, or module).
        if is_proc_var
            && let Some(hb) = self.try_lookup_existing_var(name, span)
            && hb.ty.base == BaseType::Procedure
        {
            let callee = match hb.kind {
                HirExprKind::Local(lid) if !self.locals[lid.0 as usize].is_pointer => {
                    HirCallee::DummyProc(lid)
                }
                _ => HirCallee::ProcPtr(Box::new(hb)),
            };
            let args = if let Some(sig) = self.visible_procs.get(name).cloned() {
                if sig.kind == SubprogramKind::Function {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("cannot CALL function `{name}` as a subroutine"),
                    ));
                    return HirStmtKind::Continue;
                }
                if sig.has_explicit_interface {
                    self.check_alt_returns(&sig, raw_args, span);
                    self.lower_and_marshal_call_args(&sig, &non_alt_args, span)
                } else {
                    self.marshal_implicit_args(&non_alt_args, span)
                }
            } else {
                self.marshal_implicit_args(&non_alt_args, span)
            };
            return HirStmtKind::Call {
                callee,
                args,
                alt_returns,
                is_elemental: false,
            };
        }

        // Check visible procedure (module / internal / explicit interface).
        if let Some(sig) = self.visible_procs.get(name).cloned() {
            if sig.is_abstract {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("cannot CALL abstract interface `{name}`"),
                ));
                return HirStmtKind::Continue;
            }
            if sig.kind == SubprogramKind::Function {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("cannot CALL function `{name}` as a subroutine"),
                ));
                return HirStmtKind::Continue;
            }
            if sig.has_explicit_interface {
                self.check_alt_returns(&sig, raw_args, span);
            }
            let callee = self.callee_from_sig(&sig);
            let bound = self.lower_and_marshal_call_args(&sig, &non_alt_args, span);
            return HirStmtKind::Call {
                callee,
                args: bound,
                alt_returns,
                is_elemental: sig.is_elemental,
            };
        }

        if let Some(target) = self.intrinsic_names.get(name) {
            let msg = unsupported_module_procedure(target)
                .unwrap_or_else(|| format!("intrinsic `{name}` is not a subroutine"));
            self.ctx
                .errors
                .push(FortranError::new(Phase::Sema, span, msg));
            return HirStmtKind::Continue;
        }
        if is_non_proc_var
            || is_main_prog
            || self.constants.contains_key(name)
            || self.derived_map.contains_key(name)
            || self.is_visible_stmt_func(name)
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("`{name}` is not a subroutine or procedure"),
            ));
            return HirStmtKind::Continue;
        }

        // Check top-level defined external procedure in same compilation.
        let ext_target = self
            .external_names
            .get(name)
            .map(|i| i.target.clone())
            .unwrap_or_else(|| String::from(name));
        if let Some(sig) = self.ctx.defined_ext_procs.get(&ext_target).cloned() {
            if sig.kind == SubprogramKind::Function {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("cannot CALL function `{name}` as a subroutine"),
                ));
                return HirStmtKind::Continue;
            }
            self.check_alt_returns(&sig, raw_args, span);
            let callee = self.callee_from_sig(&sig);
            let args = self.lower_and_marshal_call_args(&sig, &non_alt_args, span);
            return HirStmtKind::Call {
                callee,
                args,
                alt_returns,
                is_elemental: sig.is_elemental,
            };
        }

        // Implicit external F77 subroutine call.
        let link = format!("{ext_target}_");
        let eid = self.ctx.get_or_create_extern_proc(
            &link,
            FType::scalar(BaseType::Void),
            false,
            false,
            false,
        );
        let args = self.marshal_implicit_args(&non_alt_args, span);
        HirStmtKind::Call {
            callee: HirCallee::Extern(eid),
            args,
            alt_returns,
            is_elemental: false,
        }
    }

    pub(super) fn lower_intrinsic_sub_checked(
        &mut self,
        name: &str,
        kind: IntrinsicSubKind,
        keywords: &[&str],
        raw_args: &[CallArg],
        span: Span,
    ) -> HirStmtKind {
        if raw_args.iter().any(|a| matches!(a, CallArg::AltReturn(_))) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!(
                    "intrinsic subroutine `{name}` does not accept alternate-return specifiers"
                ),
            ));
            let filtered: Vec<CallArg> = raw_args
                .iter()
                .filter(|a| !matches!(a, CallArg::AltReturn(_)))
                .cloned()
                .collect();
            return self.lower_intrinsic_sub(kind, keywords, &filtered, span);
        }
        self.lower_intrinsic_sub(kind, keywords, raw_args, span)
    }

    pub(super) fn lower_call_arg_expr(
        &mut self,
        arg: &CallArg,
        expect_proc: bool,
        span: Span,
    ) -> (Option<String>, HirExpr, bool) {
        match arg {
            CallArg::Value { keyword, expr } => {
                let is_paren = expr_has_paren_in_designator(expr);
                if let ExprKind::Var(vname) = &expr.kind
                    && (expect_proc
                        || self.external_names.contains_key(vname)
                        || self.is_proc_arg_name(vname))
                {
                    match self.resolve_proc_ref(vname, expr.span) {
                        ProcRefLookup::Found(callee) => {
                            return (
                                keyword.clone(),
                                HirExpr::new(
                                    FType::scalar(BaseType::Procedure),
                                    HirExprKind::ProcRef(callee),
                                    expr.span,
                                ),
                                false,
                            );
                        }
                        ProcRefLookup::InvalidIntrinsic => {
                            return (
                                keyword.clone(),
                                HirExpr::new(
                                    FType::scalar(BaseType::Procedure),
                                    HirExprKind::Const(ConstVal::Null),
                                    expr.span,
                                ),
                                false,
                            );
                        }
                        ProcRefLookup::NotProc => {}
                    }
                }
                (keyword.clone(), self.lower_expr(expr), is_paren)
            }
            CallArg::Triplet { .. } => {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("subscript triplet is not a valid call argument"),
                ));
                (
                    None,
                    HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    ),
                    false,
                )
            }
            CallArg::AltReturn(_) => {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("alternate-return specifier is not valid in this call"),
                ));
                (
                    None,
                    HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    ),
                    false,
                )
            }
        }
    }

    pub(super) fn is_proc_arg_name(&self, name: &str) -> bool {
        if self.local_map.contains_key(name)
            || self.mod_vars.contains_key(name)
            || self.constants.contains_key(name)
        {
            return false;
        }
        if !self.shadowed_host_names.contains(name)
            && let Some(h) = self.host.as_deref()
            && let Some(&hlid) = h.host_local_map.get(name)
        {
            let hloc = &h.host_locals[hlid.0 as usize];
            return hloc.ty.base == BaseType::Procedure && !hloc.is_pointer;
        }
        self.visible_procs.contains_key(name) || self.intrinsic_names.contains_key(name)
    }

    pub(super) fn check_alt_returns(
        &mut self,
        sig: &ModuleProcSig,
        raw_args: &[CallArg],
        span: Span,
    ) {
        if let Err(msg) = alt_return_layout_valid(sig, raw_args) {
            self.ctx
                .errors
                .push(FortranError::new(Phase::Sema, span, msg));
        }
    }

    pub(super) fn proc_entity_is_pointer(&self, name: &str) -> Option<bool> {
        if let Some(&lid) = self.local_map.get(name) {
            let l = &self.locals[lid.0 as usize];
            return (l.ty.base == BaseType::Procedure).then_some(l.is_pointer);
        }
        if let Some(mv) = self.mod_vars.get(name) {
            return (mv.ty.base == BaseType::Procedure).then_some(mv.is_pointer);
        }
        if !self.shadowed_host_names.contains(name)
            && let Some(h) = self.host.as_deref()
            && let Some(&hlid) = h.host_local_map.get(name)
        {
            let hl = &h.host_locals[hlid.0 as usize];
            return (hl.ty.base == BaseType::Procedure).then_some(hl.is_pointer);
        }
        None
    }

    pub(super) fn is_proc_pointer_name(&self, name: &str) -> bool {
        self.proc_entity_is_pointer(name) == Some(true)
    }

    pub(super) fn is_dummy_proc_name(&self, name: &str) -> bool {
        self.proc_entity_is_pointer(name) == Some(false)
    }

    pub(super) fn resolve_proc_ref(&mut self, name: &str, span: Span) -> ProcRefLookup {
        if let Some(&lid) = self.local_map.get(name) {
            if self.locals[lid.0 as usize].ty.base != BaseType::Procedure {
                return ProcRefLookup::NotProc;
            }
            if self.locals[lid.0 as usize].is_pointer {
                return ProcRefLookup::Found(HirCallee::ProcPtr(Box::new(HirExpr::new(
                    FType::scalar(BaseType::Procedure),
                    HirExprKind::Local(lid),
                    Span::DUMMY,
                ))));
            }
            return ProcRefLookup::Found(HirCallee::DummyProc(lid));
        }
        if let Some(mv) = self.mod_vars.get(name) {
            if mv.ty.base == BaseType::Procedure
                && mv.is_pointer
                && let Some(gid) = mv.global_id
            {
                return ProcRefLookup::Found(HirCallee::ProcPtr(Box::new(HirExpr::new(
                    FType::scalar(BaseType::Procedure),
                    HirExprKind::Global(gid),
                    Span::DUMMY,
                ))));
            }
            return ProcRefLookup::NotProc;
        }
        if !self.shadowed_host_names.contains(name)
            && let Some(h) = self.host.as_deref()
            && let Some(&hlid) = h.host_local_map.get(name)
        {
            if h.host_locals[hlid.0 as usize].ty.base != BaseType::Procedure {
                return ProcRefLookup::NotProc;
            }
            let lid = self.resolve_or_implicit_var(name, Span::DUMMY);
            if self.locals[lid.0 as usize].is_pointer {
                return ProcRefLookup::Found(HirCallee::ProcPtr(Box::new(HirExpr::new(
                    FType::scalar(BaseType::Procedure),
                    HirExprKind::Local(lid),
                    Span::DUMMY,
                ))));
            }
            return ProcRefLookup::Found(HirCallee::DummyProc(lid));
        }
        if let Some(sig) = self.visible_procs.get(name).cloned() {
            if sig.is_abstract {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("abstract interface `{name}` cannot be used as a procedure"),
                ));
                return ProcRefLookup::InvalidIntrinsic;
            }
            if sig.is_elemental {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "ELEMENTAL procedure `{name}` cannot be passed as an actual argument or procedure pointer target"
                    ),
                ));
                return ProcRefLookup::InvalidIntrinsic;
            }
            return ProcRefLookup::Found(self.callee_from_sig(&sig));
        }
        if let Some(intr_target) = self.intrinsic_names.get(name).cloned() {
            if let Some(ispec) = lookup_intrinsic_fn(&intr_target, self.ctx.opts.kinds)
                && let Some((param_bases, ret_base)) = Self::passable_intrinsic_sig(
                    &intr_target,
                    ispec.specific_ret,
                    self.ctx.opts.kinds,
                )
            {
                let pid = self.synthesize_intrinsic_wrapper(
                    &intr_target,
                    ispec.kind,
                    param_bases,
                    ret_base,
                );
                return ProcRefLookup::Found(HirCallee::Proc(pid));
            }
            let msg = unsupported_module_procedure(&intr_target).unwrap_or_else(|| {
                format!(
                    "intrinsic `{name}` cannot be passed as an actual argument or procedure pointer target"
                )
            });
            self.ctx
                .errors
                .push(FortranError::new(Phase::Sema, span, msg));
            return ProcRefLookup::InvalidIntrinsic;
        }
        if let Some(ext_info) = self.external_names.get(name).cloned() {
            if let Some(sig) = self.ctx.defined_ext_procs.get(&ext_info.target).cloned() {
                if sig.is_elemental {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "ELEMENTAL procedure `{name}` cannot be passed as an actual argument or procedure pointer target"
                        ),
                    ));
                    return ProcRefLookup::InvalidIntrinsic;
                }
                return ProcRefLookup::Found(self.callee_from_sig(&sig));
            }
            let link = format!("{}_", ext_info.target);
            let ret = self
                .var_types
                .get(name)
                .filter(|t| t.base != BaseType::Procedure)
                .cloned()
                .or_else(|| ext_info.implicit_ret.map(FType::scalar))
                .unwrap_or_else(|| FType::scalar(BaseType::Void));
            let eid = self
                .ctx
                .get_or_create_extern_proc(&link, ret, false, false, false);
            return ProcRefLookup::Found(HirCallee::Extern(eid));
        }
        ProcRefLookup::NotProc
    }

    /// The dummy argument and result types of a specific intrinsic name passed as an actual
    /// argument (F2018 Table 16.2), or of a generic name gfortran also passes.
    pub(super) fn passable_intrinsic_sig(
        name: &str,
        specific_ret: Option<BaseType>,
        kinds: Kinds,
    ) -> Option<(Vec<BaseType>, BaseType)> {
        use SpecificType::*;
        let t = |s: SpecificType| s.resolve(kinds);
        let default_ret = specific_ret.unwrap_or(t(DefaultReal));
        let ch = BaseType::Character(CharLen::Assumed);
        let sig = match name {
            "cabs" | "aimag" => (alloc::vec![t(DefaultComplex)], t(DefaultReal)),
            "zabs" | "cdabs" | "dimag" | "dreal" => {
                (alloc::vec![t(DoubleComplex)], t(DoublePrecision))
            }
            "dprod" => (alloc::vec![t(DefaultReal); 2], t(DoublePrecision)),
            "conjg" => (alloc::vec![t(DefaultComplex)], t(DefaultComplex)),
            "dconjg" => (alloc::vec![t(DoubleComplex)], t(DoubleComplex)),
            "mod" => (alloc::vec![t(DefaultInteger); 2], t(DefaultInteger)),
            "amod" => (alloc::vec![t(DefaultReal); 2], t(DefaultReal)),
            "dmod" => (alloc::vec![t(DoublePrecision); 2], t(DoublePrecision)),
            "sign" | "isign" | "dsign" | "dim" | "idim" | "ddim" | "atan2" | "datan2" => {
                (alloc::vec![default_ret, default_ret], default_ret)
            }
            "len" => (alloc::vec![ch], t(DefaultInteger)),
            "index" => (alloc::vec![ch, ch], t(DefaultInteger)),
            "lge" | "lgt" | "lle" | "llt" => (alloc::vec![ch, ch], t(DefaultLogical)),
            "nint" | "ifix" => (alloc::vec![t(DefaultReal)], t(DefaultInteger)),
            "idnint" | "idint" => (alloc::vec![t(DoublePrecision)], t(DefaultInteger)),
            "float" => (alloc::vec![t(DefaultInteger)], t(DefaultReal)),
            "sngl" => (alloc::vec![t(DoublePrecision)], t(DefaultReal)),
            "dble" => (alloc::vec![t(DefaultReal)], t(DoublePrecision)),
            "dfloat" => (alloc::vec![t(DefaultInteger)], t(DoublePrecision)),
            "abs" | "iabs" | "dabs" | "aint" | "dint" | "anint" | "dnint" | "sqrt" | "dsqrt"
            | "csqrt" | "zsqrt" | "cdsqrt" | "exp" | "dexp" | "cexp" | "zexp" | "cdexp" | "log"
            | "alog" | "dlog" | "clog" | "zlog" | "cdlog" | "log10" | "alog10" | "dlog10"
            | "sin" | "dsin" | "csin" | "zsin" | "cdsin" | "cos" | "dcos" | "ccos" | "zcos"
            | "cdcos" | "tan" | "dtan" | "asin" | "dasin" | "acos" | "dacos" | "atan" | "datan"
            | "sinh" | "dsinh" | "cosh" | "dcosh" | "tanh" | "dtanh" => {
                (alloc::vec![default_ret], default_ret)
            }
            _ => return None,
        };
        Some(sig)
    }

    pub(super) fn synthesize_intrinsic_wrapper(
        &mut self,
        name: &str,
        kind: IntrinsicFnKind,
        param_bases: Vec<BaseType>,
        ret_base: BaseType,
    ) -> ProcId {
        let link = format!("__f90_intr_wrap_{name}_{}", self.ctx.next_anon_id);
        self.ctx.next_anon_id += 1;
        let ret_ty = FType::scalar(ret_base);
        let mut locals = Vec::with_capacity(param_bases.len() + 1);
        let mut params = Vec::with_capacity(param_bases.len());
        let mut call_args = Vec::with_capacity(param_bases.len());
        for (i, pb) in param_bases.into_iter().enumerate() {
            let pid = LocalId(i as u32);
            let pname = format!("a{i}");
            let pty = FType::scalar(pb);
            locals.push(HirLocal {
                id: pid,
                name: pname.clone(),
                ty: pty.clone(),
                storage: LocalStorage::Param { param_index: i },
                is_allocatable: false,
                is_pointer: false,
                is_shared: false,
                is_block_scoped: false,
                dim_exprs: Vec::new(),
                char_len_expr: None,
                init_expr: None,
            });
            params.push(HirParam {
                ty: pty.clone(),
                is_optional: false,
                is_value: false,
                is_allocatable: false,
                is_pointer: false,
                is_shared: false,
                is_intent_out: false,
                is_alt_return: false,
            });
            call_args.push(Some(HirExpr::new(
                pty,
                HirExprKind::Local(pid),
                Span::DUMMY,
            )));
        }
        let r_lid = LocalId(locals.len() as u32);
        locals.push(HirLocal {
            id: r_lid,
            name: String::from("res"),
            ty: ret_ty.clone(),
            storage: LocalStorage::Stack,
            is_allocatable: false,
            is_pointer: false,
            is_shared: false,
            is_block_scoped: false,
            dim_exprs: Vec::new(),
            char_len_expr: None,
            init_expr: None,
        });
        let call = HirExpr::new(
            ret_ty.clone(),
            HirExprKind::IntrinsicCall {
                kind,
                args: call_args,
            },
            Span::DUMMY,
        );
        let body = alloc::vec![HirStmt {
            label: None,
            kind: HirStmtKind::Assign {
                lhs: HirExpr::new(ret_ty.clone(), HirExprKind::Local(r_lid), Span::DUMMY),
                rhs: call,
            },
            span: Span::DUMMY,
        }];
        let mut stub = HirProc::new_stub(
            link.clone(),
            link,
            SubprogramKind::Function,
            ret_ty,
            false,
            false,
            Span::DUMMY,
        );
        stub.params = params;
        stub.locals = locals;
        stub.result_local = Some(r_lid);
        stub.body = body;
        self.ctx.alloc_proc_id(stub)
    }

    pub(super) fn callee_from_sig(&mut self, sig: &ModuleProcSig) -> HirCallee {
        if let Some(pid) = sig.proc_id
            && !self.ctx.procs[pid.0 as usize].is_external_only
        {
            return HirCallee::Proc(pid);
        }
        if let Some(local_p) = self
            .ctx
            .procs
            .iter()
            .find(|p| !p.is_external_only && p.link_name == sig.link_name)
        {
            return HirCallee::Proc(local_p.id);
        }
        let eid = self.ctx.get_or_create_extern_proc(
            &sig.link_name,
            sig.ret_type.clone(),
            sig.has_explicit_interface,
            sig.ret_is_pointer,
            sig.ret_is_allocatable,
        );
        HirCallee::Extern(eid)
    }

    pub(super) fn lower_and_marshal_call_args(
        &mut self,
        sig: &ModuleProcSig,
        raw_args: &[&CallArg],
        span: Span,
    ) -> Vec<HirCallArg> {
        if !sig.has_explicit_interface {
            return self.marshal_implicit_args(raw_args, span);
        }
        let non_alt_params: Vec<&ParamSig> =
            sig.params.iter().filter(|p| !p.is_alt_return).collect();
        let mut pos = 0usize;
        let lowered_vals: Vec<(Option<String>, HirExpr, bool)> = raw_args
            .iter()
            .map(|a| {
                let param = match a {
                    CallArg::Value {
                        keyword: Some(kw), ..
                    } => non_alt_params.iter().find(|p| &p.name == kw).copied(),
                    _ => {
                        let p = non_alt_params.get(pos).copied();
                        pos += 1;
                        p
                    }
                };
                let is_proc =
                    param.is_some_and(|p| p.ty.base == BaseType::Procedure && !p.is_pointer);
                self.lower_call_arg_expr(a, is_proc, span)
            })
            .collect();
        self.marshal_explicit_args(sig, &lowered_vals, span)
    }

    pub(super) fn marshal_explicit_args(
        &mut self,
        sig: &ModuleProcSig,
        actuals: &[(Option<String>, HirExpr, bool)],
        span: Span,
    ) -> Vec<HirCallArg> {
        let non_alt_params: Vec<&ParamSig> =
            sig.params.iter().filter(|p| !p.is_alt_return).collect();
        let mut slots: Vec<Option<(HirExpr, bool)>> = alloc::vec![None; non_alt_params.len()];
        let mut pos = 0usize;
        let mut seen_kw = false;
        for (kw, expr, is_paren) in actuals {
            if let Some(k) = kw {
                seen_kw = true;
                if let Some(idx) = non_alt_params.iter().position(|p| &p.name == k) {
                    if slots[idx].is_some() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!(
                                "duplicate argument for dummy `{k}` in call to `{}`",
                                sig.name
                            ),
                        ));
                    } else {
                        slots[idx] = Some((expr.clone(), *is_paren));
                    }
                } else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        expr.span,
                        format!("unknown keyword argument `{k}` in call to `{}`", sig.name),
                    ));
                }
            } else if seen_kw {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!(
                        "positional argument after keyword argument in call to `{}`",
                        sig.name
                    ),
                ));
            } else if pos >= slots.len() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!("too many arguments in call to `{}`", sig.name),
                ));
            } else if slots[pos].is_some() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!(
                        "duplicate argument for dummy `{}` in call to `{}`",
                        non_alt_params[pos].name, sig.name
                    ),
                ));
                pos += 1;
            } else {
                slots[pos] = Some((expr.clone(), *is_paren));
                pos += 1;
            }
        }
        if sig.is_elemental {
            let mut elem_rank: Option<usize> = None;
            let mut saw_non_null_array = false;
            for (expr, _) in slots.iter().flatten() {
                if !is_moldless_null_intrinsic(expr) && expr.ty.is_array() {
                    if !is_null_intrinsic(expr) {
                        saw_non_null_array = true;
                    }
                    if let Some(r) = elem_rank {
                        if r != expr.ty.rank() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("non-conformable array ranks in ELEMENTAL call"),
                            ));
                            break;
                        }
                    } else {
                        elem_rank = Some(expr.ty.rank());
                    }
                }
            }
            if elem_rank.is_some() && !saw_non_null_array {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from(
                        "ELEMENTAL array call requires at least one non-NULL array argument",
                    ),
                ));
            }
            if sig.kind == SubprogramKind::Subroutine
                && let Some(er) = elem_rank
            {
                for (opt, p) in slots.iter().zip(non_alt_params.iter()) {
                    if let Some((expr, _)) = opt
                        && !p.is_value
                        && !matches!(p.intent, Some(IntentKind::In))
                        && !is_null_intrinsic(expr)
                        && expr.ty.rank() != er
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!(
                                "ELEMENTAL subroutine non-INTENT(IN) argument `{}` must be an array of rank {er}",
                                p.name
                            ),
                        ));
                    }
                }
            }
        }
        slots
            .into_iter()
            .zip(non_alt_params.iter())
            .map(|(opt, p)| match opt {
                Some((expr, is_paren)) => {
                    let is_proc_arg = p.ty.base == BaseType::Procedure && !p.is_pointer;
                    let pass_as_descriptor =
                        p.ty.uses_descriptor() || p.is_allocatable || p.is_pointer;
                    let is_null = is_null_intrinsic(&expr);
                    let is_moldless_null = is_moldless_null_intrinsic(&expr);
                    if is_null {
                        let null_allowed = !is_paren
                            && ((p.is_optional && !p.is_pointer && !p.is_allocatable)
                                || (p.is_pointer && matches!(p.intent, Some(IntentKind::In))));
                        if !null_allowed {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                format!(
                                    "NULL() is only allowed (unparenthesized) for non-ALLOCATABLE/non-POINTER OPTIONAL or POINTER, INTENT(IN) dummy `{}`",
                                    p.name
                                ),
                            ));
                        } else if !is_moldless_null {
                            if !sig.is_elemental && expr.ty.rank() != p.ty.rank() {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "NULL(MOLD) rank ({}) does not match dummy `{}` rank ({})",
                                        expr.ty.rank(),
                                        p.name,
                                        p.ty.rank()
                                    ),
                                ));
                            }
                            if !base_types_compatible(p.ty.base, expr.ty.base, &self.ctx.types)
                                || ((p.is_pointer || p.is_allocatable)
                                    && !char_const_lens_match(p.ty.base, expr.ty.base))
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "NULL(MOLD) type does not match dummy `{}`",
                                        p.name
                                    ),
                                ));
                            }
                        }
                    } else {
                        if p.is_allocatable {
                            let (is_alloc, _) = self.hir_expr_alloc_ptr(&expr);
                            let mod_ok = matches!(p.intent, Some(IntentKind::In))
                                || self.hir_expr_slot_is_modifiable(&expr);
                            if is_paren || !is_alloc || !mod_ok {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "actual argument for ALLOCATABLE dummy `{}` must be an ALLOCATABLE variable",
                                        p.name
                                    ),
                                ));
                            }
                        }
                        if p.is_pointer {
                            let (_, is_slot_ptr) = self.hir_expr_alloc_ptr(&expr);
                            if !matches!(p.intent, Some(IntentKind::In)) {
                                if is_paren
                                    || !is_slot_ptr
                                    || !self.hir_expr_slot_is_modifiable(&expr)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        expr.span,
                                        format!(
                                            "actual argument for POINTER dummy `{}` must be a modifiable POINTER",
                                            p.name
                                        ),
                                    ));
                                }
                            } else if is_paren || !self.hir_expr_is_pointer(&expr) {
                                self.validate_pointer_target(
                                    p.ty.base,
                                    &expr,
                                    is_paren,
                                    expr.span,
                                    "POINTER, INTENT(IN) argument",
                                );
                            }
                        } else if !p.is_allocatable
                            && !p.is_value
                            && p.ty.base != BaseType::Procedure
                            && matches!(p.intent, Some(IntentKind::Out | IntentKind::InOut))
                        {
                            if is_paren || !self.hir_expr_value_is_modifiable(&expr) {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "actual argument for INTENT(OUT)/INTENT(INOUT) dummy `{}` must be a modifiable variable",
                                        p.name
                                    ),
                                ));
                            } else if !sig.is_elemental && hir_expr_has_vector_subscript(&expr) {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "array section with vector subscript cannot be passed to INTENT(OUT)/INTENT(INOUT) dummy `{}`",
                                        p.name
                                    ),
                                ));
                            }
                        }
                        if (pass_as_descriptor || sig.is_elemental || p.is_value)
                            && !p.ty.is_assumed_rank()
                            && expr.ty.is_assumed_size()
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                format!(
                                    "assumed-size array cannot be passed to assumed-shape, POINTER, ALLOCATABLE, VALUE, or ELEMENTAL dummy `{}`",
                                    p.name
                                ),
                            ));
                        }
                        if p.is_value {
                            if !sig.is_elemental && expr.ty.rank() != p.ty.rank() {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "argument rank ({}) does not match VALUE dummy `{}` rank ({})",
                                        expr.ty.rank(),
                                        p.name,
                                        p.ty.rank()
                                    ),
                                ));
                            }
                            if !const_base_assignable(expr.ty.base, p.ty.base, &self.ctx.types) {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!("incompatible type for VALUE dummy `{}`", p.name),
                                ));
                            }
                        } else if pass_as_descriptor {
                            if !sig.is_elemental
                                && !p.ty.is_assumed_rank()
                                && expr.ty.rank() != p.ty.rank()
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "argument rank ({}) does not match dummy `{}` rank ({})",
                                        expr.ty.rank(),
                                        p.name,
                                        p.ty.rank()
                                    ),
                                ));
                            }
                            let require_same_deferred = p.is_allocatable
                                || (p.is_pointer && !matches!(p.intent, Some(IntentKind::In)));
                            if !base_types_compatible(p.ty.base, expr.ty.base, &self.ctx.types)
                                || ((p.is_pointer || p.is_allocatable)
                                    && !char_const_lens_match(p.ty.base, expr.ty.base))
                                || (require_same_deferred
                                    && !char_deferred_match(p.ty.base, expr.ty.base))
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!("incompatible type for dummy `{}`", p.name),
                                ));
                            }
                        } else if p.ty.base == BaseType::Procedure {
                            if is_paren
                                || expr.ty.base != BaseType::Procedure
                                || !expr.ty.is_scalar()
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "actual argument for PROCEDURE dummy `{}` must be a procedure",
                                        p.name
                                    ),
                                ));
                            }
                        } else if !sig.is_same_file_implicit
                            || expr.ty.base == BaseType::Procedure
                        {
                            if expr.ty.base == BaseType::Procedure
                                || !base_types_compatible(p.ty.base, expr.ty.base, &self.ctx.types)
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!("incompatible type for dummy `{}`", p.name),
                                ));
                            }
                            if !sig.is_elemental && p.ty.is_scalar() && expr.ty.is_array() {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "array actual argument passed to scalar dummy `{}`",
                                        p.name
                                    ),
                                ));
                            }
                        }
                    }
                    let may_write = !p.is_value
                        && !matches!(p.intent, Some(IntentKind::In))
                        && !is_paren
                        && self.hir_expr_value_is_modifiable(&expr);
                    // For VALUE dummies, coerce numeric or logical actuals to the dummy kind.
                    let expr = if p.is_value
                        && ((p.ty.base.is_numeric() && expr.ty.base.is_numeric())
                            || (p.ty.base.is_logical() && expr.ty.base.is_logical()))
                    {
                        Self::coerce_expr_base(expr, p.ty.base)
                    } else {
                        expr
                    };
                    HirCallArg::Expr {
                        expr,
                        pass_by_value: param_passed_by_value(&p.ty, p.is_value, p.is_optional),
                        c_struct: param_passed_as_c_struct(
                            &p.ty,
                            p.is_value,
                            p.is_optional,
                            sig.bind_c,
                        ),
                        is_value: p.is_value,
                        may_write,
                        force_copy: is_paren,
                        pass_as_descriptor,
                        is_proc_arg,
                        pass_char_len: param_has_hidden_char_len(
                            &p.ty,
                            p.is_allocatable,
                            p.is_pointer,
                        ),
                        formal_is_opt_non_ap: p.is_optional && !p.is_allocatable && !p.is_pointer,
                        formal_is_pointer: p.is_pointer,
                        formal_is_assumed_rank: p.ty.is_assumed_rank(),
                        formal_rank: p.ty.rank(),
                    }
                }
                None => {
                    if !p.is_optional {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "missing required argument `{}` in call to `{}`",
                                p.name, sig.name
                            ),
                        ));
                    }
                    HirCallArg::Absent {
                        is_char: param_has_hidden_char_len(&p.ty, p.is_allocatable, p.is_pointer),
                        pass_by_value: param_passed_by_value(&p.ty, p.is_value, p.is_optional),
                        base: p.ty.base,
                    }
                }
            })
            .collect()
    }

    pub(super) fn marshal_implicit_args(
        &mut self,
        raw_args: &[&CallArg],
        span: Span,
    ) -> Vec<HirCallArg> {
        raw_args
            .iter()
            .map(|a| {
                let (kw, expr, is_paren) = self.lower_call_arg_expr(a, false, span);
                if let Some(kw) = kw {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        expr.span,
                        format!("keyword argument `{kw}` requires an explicit interface"),
                    ));
                }
                self.reject_null_expr(&expr, "implicit-interface procedure call");
                let is_proc_arg = matches!(expr.kind, HirExprKind::ProcRef(_))
                    || expr.ty.base == BaseType::Procedure;
                let pass_char_len = expr.ty.base.is_character();
                let may_write = !is_paren && self.hir_expr_value_is_modifiable(&expr);
                HirCallArg::Expr {
                    expr,
                    pass_by_value: false,
                    c_struct: false,
                    is_value: false,
                    may_write,
                    force_copy: is_paren,
                    pass_as_descriptor: false,
                    is_proc_arg,
                    pass_char_len,
                    formal_is_opt_non_ap: false,
                    formal_is_pointer: false,
                    formal_is_assumed_rank: false,
                    formal_rank: 0,
                }
            })
            .collect()
    }

    pub(super) fn select_overload(
        &self,
        cands: &[ModuleProcSig],
        actuals: &[(Option<String>, HirExpr, bool)],
        expected_kind: SubprogramKind,
        raw_args: Option<&[CallArg]>,
    ) -> Option<ModuleProcSig> {
        // Pass 1: exact type, kind, and rank (specific array overload beats elemental).
        for cand in cands {
            if self.matches_overload(cand, actuals, expected_kind, raw_args, true, false) {
                return Some(cand.clone());
            }
        }
        // Pass 2: exact type and kind via elemental scalarization.
        for cand in cands {
            if cand.is_elemental
                && self.matches_overload(cand, actuals, expected_kind, raw_args, false, false)
            {
                return Some(cand.clone());
            }
        }
        // Pass 3: exact type and kind via F77 sequence association.
        for cand in cands {
            if self.matches_overload(cand, actuals, expected_kind, raw_args, false, true) {
                return Some(cand.clone());
            }
        }
        None
    }

    pub(super) fn matches_overload(
        &self,
        cand: &ModuleProcSig,
        actuals: &[(Option<String>, HirExpr, bool)],
        expected_kind: SubprogramKind,
        raw_args: Option<&[CallArg]>,
        exact_rank: bool,
        allow_seq_assoc: bool,
    ) -> bool {
        if cand.kind != expected_kind {
            return false;
        }
        if let Some(ra) = raw_args {
            if alt_return_layout_valid(cand, ra).is_err() {
                return false;
            }
        } else if cand.params.iter().any(|p| p.is_alt_return) {
            return false;
        }
        let formals: Vec<&ParamSig> = cand.params.iter().filter(|p| !p.is_alt_return).collect();
        if actuals.len() > formals.len() {
            return false;
        }
        let mut bound: Vec<Option<(&HirExpr, bool)>> = alloc::vec![None; formals.len()];
        let mut pos = 0usize;
        let mut seen_kw = false;
        for (kw, expr, is_paren) in actuals {
            if let Some(k) = kw {
                seen_kw = true;
                let Some(idx) = formals.iter().position(|p| &p.name == k) else {
                    return false;
                };
                if bound[idx].is_some() {
                    return false;
                }
                bound[idx] = Some((expr, *is_paren));
            } else {
                if seen_kw || pos >= formals.len() || bound[pos].is_some() {
                    return false;
                }
                bound[pos] = Some((expr, *is_paren));
                pos += 1;
            }
        }
        let mut elem_rank: Option<usize> = None;
        let mut saw_non_null_array = false;
        for (opt, formal) in bound.iter().zip(formals.iter()) {
            let Some(&(actual, is_paren)) = opt.as_ref() else {
                if !formal.is_optional {
                    return false;
                }
                continue;
            };
            if is_null_intrinsic(actual) {
                let null_ok = !is_paren
                    && ((formal.is_optional && !formal.is_pointer && !formal.is_allocatable)
                        || (formal.is_pointer && matches!(formal.intent, Some(IntentKind::In))));
                if !null_ok {
                    return false;
                }
                if is_moldless_null_intrinsic(actual) {
                    continue;
                }
            } else {
                let (act_alloc, act_ptr) = self.hir_expr_alloc_ptr(actual);
                if formal.is_allocatable && (is_paren || !act_alloc) {
                    return false;
                }
                if formal.is_pointer
                    && (is_paren || (!matches!(formal.intent, Some(IntentKind::In)) && !act_ptr))
                {
                    return false;
                }
            }
            if !exact_rank
                && cand.is_elemental
                && !is_moldless_null_intrinsic(actual)
                && actual.ty.is_array()
            {
                if !is_null_intrinsic(actual) {
                    saw_non_null_array = true;
                }
                if let Some(r) = elem_rank {
                    if r != actual.ty.rank() {
                        return false;
                    }
                } else {
                    elem_rank = Some(actual.ty.rank());
                }
            }
            let rank_mismatch = formal.ty.rank() != actual.ty.rank();
            if rank_mismatch && (exact_rank || !cand.is_elemental) {
                let f77_seq_ok = allow_seq_assoc
                    && !exact_rank
                    && !formal.is_value
                    && formal.ty.rank() > 0
                    && !formal.ty.uses_descriptor()
                    && (actual.ty.rank() > 0
                        || matches!(actual.kind, HirExprKind::ArrayIndex { .. }));
                if !f77_seq_ok {
                    return false;
                }
            }
            let require_same_deferred = formal.is_allocatable
                || (formal.is_pointer && !matches!(formal.intent, Some(IntentKind::In)));
            if !base_types_compatible(formal.ty.base, actual.ty.base, &self.ctx.types)
                || ((formal.is_pointer || formal.is_allocatable)
                    && !char_const_lens_match(formal.ty.base, actual.ty.base))
                || (require_same_deferred && !char_deferred_match(formal.ty.base, actual.ty.base))
            {
                return false;
            }
        }
        if elem_rank.is_some() && !saw_non_null_array {
            return false;
        }
        if !exact_rank
            && cand.is_elemental
            && cand.kind == SubprogramKind::Subroutine
            && let Some(er) = elem_rank
        {
            for (opt, formal) in bound.iter().zip(formals.iter()) {
                if let Some(&(actual, _)) = opt.as_ref()
                    && !formal.is_value
                    && !matches!(formal.intent, Some(IntentKind::In))
                    && !is_null_intrinsic(actual)
                    && actual.ty.rank() != er
                {
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn lower_pointer_rhs(&mut self, lhs_base: BaseType, rhs: &Expr) -> HirExpr {
        if lhs_base == BaseType::Procedure
            && let ExprKind::Var(rname) = &rhs.kind
            && !self.is_proc_pointer_name(rname)
        {
            match self.resolve_proc_ref(rname, rhs.span) {
                ProcRefLookup::Found(callee) => {
                    return HirExpr::new(
                        FType::scalar(BaseType::Procedure),
                        HirExprKind::ProcRef(callee),
                        rhs.span,
                    );
                }
                ProcRefLookup::InvalidIntrinsic => {
                    return HirExpr::new(
                        FType::scalar(BaseType::Procedure),
                        HirExprKind::Const(ConstVal::Null),
                        rhs.span,
                    );
                }
                ProcRefLookup::NotProc => {}
            }
        }
        self.lower_expr(rhs)
    }

    pub(super) fn resolve_defined_assignment(
        &self,
        lhs: &FType,
        rhs: &FType,
    ) -> Option<ModuleProcSig> {
        for exact_rank in [true, false] {
            for cand in &self.assignments {
                if cand.params.len() != 2 {
                    continue;
                }
                let ranks_ok = (cand.params[0].ty.rank() == lhs.rank()
                    && cand.params[1].ty.rank() == rhs.rank())
                    || (!exact_rank
                        && cand.is_elemental
                        && (rhs.is_scalar() || lhs.rank() == rhs.rank()));
                if base_types_compatible(cand.params[0].ty.base, lhs.base, &self.ctx.types)
                    && base_types_compatible(cand.params[1].ty.base, rhs.base, &self.ctx.types)
                    && ranks_ok
                {
                    return Some(cand.clone());
                }
            }
        }
        None
    }

    pub(super) fn resolve_defined_operator(
        &self,
        op_name: &str,
        arg_tys: &[&FType],
    ) -> Option<ModuleProcSig> {
        let cands = self.operators.get(op_name)?;
        for exact_rank in [true, false] {
            for cand in cands {
                if cand.params.len() != arg_tys.len() {
                    continue;
                }
                let mut elem_rank: Option<usize> = None;
                let mut ranks_conform = true;
                if !exact_rank && cand.is_elemental {
                    for at in arg_tys {
                        if at.is_array() {
                            if let Some(r) = elem_rank {
                                if r != at.rank() {
                                    ranks_conform = false;
                                    break;
                                }
                            } else {
                                elem_rank = Some(at.rank());
                            }
                        }
                    }
                }
                let ok = ranks_conform
                    && cand.params.iter().zip(arg_tys.iter()).all(|(p, at)| {
                        base_types_compatible(p.ty.base, at.base, &self.ctx.types)
                            && (p.ty.rank() == at.rank() || (!exact_rank && cand.is_elemental))
                    });
                if ok {
                    return Some(cand.clone());
                }
            }
        }
        None
    }

    pub(super) fn validate_pointer_target(
        &mut self,
        lhs_base: BaseType,
        rhs: &HirExpr,
        rhs_is_paren: bool,
        span: Span,
        what: &str,
    ) {
        if rhs_is_paren {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("parenthesized expression is not a valid target in {what}"),
            ));
            return;
        }
        if self.reject_assumed_size(rhs, what) {
            return;
        }
        if lhs_base == BaseType::Procedure {
            let ok = matches!(rhs.kind, HirExprKind::ProcRef(_))
                || (rhs.ty.base == BaseType::Procedure
                    && (self.hir_expr_is_pointer(rhs)
                        || matches!(rhs.kind, HirExprKind::Local(_) | HirExprKind::Global(_))));
            if !ok {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("target in {what} must be a procedure or procedure pointer"),
                ));
            }
            return;
        }
        if hir_expr_has_vector_subscript(rhs) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("array section with vector subscript is not a valid target in {what}"),
            ));
            return;
        }
        if rhs.ty.base == BaseType::Procedure || !hir_expr_is_lvalue_designator(rhs) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("target in {what} must be a variable or pointer expression"),
            ));
        }
    }

    pub(super) fn check_pointer_assign_compat(
        &mut self,
        lhs: &HirExpr,
        rhs: &HirExpr,
        rhs_is_paren: bool,
        span: Span,
    ) {
        let (_, lhs_is_ptr) = self.hir_expr_alloc_ptr(lhs);
        if !lhs_is_ptr || !self.hir_expr_slot_is_modifiable(lhs) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from("left-hand side of pointer assignment must be a modifiable POINTER"),
            ));
            return;
        }
        if rhs_is_paren {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from(
                    "parenthesized expression is not a valid target in pointer assignment",
                ),
            ));
            return;
        }
        if is_moldless_null_intrinsic(rhs) {
            return;
        }
        if lhs.ty.rank() != rhs.ty.rank() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!(
                    "incompatible ranks in pointer assignment: pointer rank {} vs target rank {}",
                    lhs.ty.rank(),
                    rhs.ty.rank()
                ),
            ));
        }
        if !base_types_compatible(lhs.ty.base, rhs.ty.base, &self.ctx.types)
            || !char_const_lens_match(lhs.ty.base, rhs.ty.base)
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from("incompatible types in pointer assignment"),
            ));
        }
        if !is_null_intrinsic(rhs) {
            self.validate_pointer_target(
                lhs.ty.base,
                rhs,
                rhs_is_paren,
                span,
                "pointer assignment",
            );
        }
    }
}

pub(crate) fn base_types_compatible(formal: BaseType, actual: BaseType, types: &TypeTable) -> bool {
    match (formal, actual) {
        (BaseType::Integer(a), BaseType::Integer(b)) => a == b,
        (BaseType::Real(a), BaseType::Real(b)) => a == b,
        (BaseType::Complex(a), BaseType::Complex(b)) => a == b,
        (BaseType::Logical(a), BaseType::Logical(b)) => a == b,
        (BaseType::Character(_), BaseType::Character(_)) => true,
        (BaseType::Derived(a), BaseType::Derived(b)) => types.derived_types_compatible(a, b),
        (BaseType::CPtr, BaseType::CPtr) => true,
        (BaseType::Procedure, BaseType::Procedure) => true,
        _ => false,
    }
}

pub(crate) fn char_const_lens_match(a: BaseType, b: BaseType) -> bool {
    !matches!(
        (a, b),
        (BaseType::Character(CharLen::Const(x)), BaseType::Character(CharLen::Const(y))) if x != y
    )
}

pub(super) fn char_deferred_match(a: BaseType, b: BaseType) -> bool {
    matches!(a, BaseType::Character(CharLen::Deferred))
        == matches!(b, BaseType::Character(CharLen::Deferred))
}

pub(super) fn elemental_ret_type(sig: &ModuleProcSig, args: &[HirCallArg]) -> FType {
    if sig.is_elemental {
        let mut arr: Option<ArrayType> = None;
        for a in args {
            if let HirCallArg::Expr { expr, .. } = a
                && !is_null_intrinsic(expr)
                && let Some(ref ea) = expr.ty.array
            {
                arr = combine_array_shapes(arr.as_ref(), Some(ea));
            }
        }
        FType {
            base: sig.ret_type.base,
            array: arr,
        }
    } else {
        sig.ret_type.clone()
    }
}

pub(super) fn alt_return_layout_valid(
    sig: &ModuleProcSig,
    raw_args: &[CallArg],
) -> Result<(), String> {
    let mut pos = 0usize;
    let mut seen_kw = false;
    let mut actual_alts = 0usize;
    for a in raw_args {
        match a {
            CallArg::AltReturn(_) => {
                if seen_kw {
                    return Err(String::from(
                        "alternate-return specifier cannot follow a keyword argument",
                    ));
                }
                if !sig.params.get(pos).is_some_and(|p| p.is_alt_return) {
                    return Err(format!(
                        "unexpected alternate-return specifier at argument position {} in call to `{}`",
                        pos + 1,
                        sig.name
                    ));
                }
                actual_alts += 1;
                pos += 1;
            }
            CallArg::Value { keyword: None, .. } => {
                if !seen_kw {
                    if sig.params.get(pos).is_some_and(|p| p.is_alt_return) {
                        return Err(format!(
                            "expected alternate-return specifier at argument position {} in call to `{}`",
                            pos + 1,
                            sig.name
                        ));
                    }
                    pos += 1;
                }
            }
            CallArg::Value {
                keyword: Some(_), ..
            } => {
                seen_kw = true;
            }
            CallArg::Triplet { .. } => {
                if !seen_kw {
                    pos += 1;
                }
            }
        }
    }
    let expected_alts = sig.params.iter().filter(|p| p.is_alt_return).count();
    if actual_alts != expected_alts {
        return Err(format!(
            "subroutine `{}` expects {expected_alts} alternate-return specifier(s), got {actual_alts}",
            sig.name
        ));
    }
    Ok(())
}
