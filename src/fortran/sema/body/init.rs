//! Procedure-level `EQUIVALENCE` layout and `DATA` / static local initialization.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::hir::*;
use crate::fortran::span::Span;
use crate::fortran::types::*;

use super::super::const_eval::{eval_const_expr, write_const_to_bytes};
use super::super::{
    ExpandedDataVal, MAX_STATIC_OBJECT_BYTES, StaticWriteMode, apply_data_target_with,
    coerce_compact_entity_init, coerce_data_vals_init, const_base_assignable, eval_equiv_offset,
    expand_data_vals, is_null_ast_expr, merge_common_init_bytes, solve_equiv_components,
    validate_data_scalar_val, validate_storage_assoc_var, write_const_to_common_in,
    write_const_to_global_in,
};
use super::ProcAnalyzer;
use super::expr::{expr_has_paren_in_designator, is_moldless_null_intrinsic, is_null_intrinsic};
use super::stmt::walk_stmts;

impl<'a, 'h, 'hv> ProcAnalyzer<'a, 'h, 'hv> {
    pub(super) fn process_equivalences(
        &mut self,
        decls: &[DeclStmt],
        declared_types: &BTreeMap<String, FType>,
        attr_alloc: &BTreeSet<String>,
        attr_ptr: &BTreeSet<String>,
        local_type_names: &BTreeSet<String>,
    ) {
        // Pre-materialize all referenced locals once so offset evaluation borrows maps immutably.
        let mut invalid_equiv: BTreeSet<String> = BTreeSet::new();
        for d in decls {
            if let DeclStmt::Equivalence {
                groups: eq_grps, ..
            } = d
            {
                for grp in eq_grps {
                    for item in grp {
                        if let Some(name) = root_var_name(item) {
                            let is_param_const = !self.local_map.contains_key(&name)
                                && self.constants.contains_key(&name);
                            let is_dummy = self.local_map.get(&name).is_some_and(|&lid| {
                                matches!(
                                    self.locals[lid.0 as usize].storage,
                                    LocalStorage::Param { .. }
                                )
                            });
                            let is_func_res = self.is_func_result_name(&name);
                            let is_proc_or_type = local_type_names.contains(&name)
                                || self.external_names.contains_key(&name)
                                || self.intrinsic_names.contains_key(&name)
                                || self.is_non_result_proc_name(&name);
                            if is_param_const || is_dummy || is_func_res || is_proc_or_type {
                                if !local_type_names.contains(&name)
                                    && !self.is_non_result_proc_name(&name)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        item.span,
                                        format!(
                                            "PARAMETER, dummy argument, function result, or procedure `{name}` cannot appear in EQUIVALENCE"
                                        ),
                                    ));
                                }
                                invalid_equiv.insert(name);
                                continue;
                            }
                            let lid = self.ensure_local_for_decl(
                                &name,
                                declared_types,
                                attr_alloc,
                                attr_ptr,
                                item.span,
                            );
                            let loc_ty = self.locals[lid.0 as usize].ty.clone();
                            let loc_alloc = self.locals[lid.0 as usize].is_allocatable;
                            let loc_ptr = self.locals[lid.0 as usize].is_pointer;
                            if !validate_storage_assoc_var(
                                "EQUIVALENCE",
                                &name,
                                &loc_ty,
                                loc_alloc,
                                loc_ptr,
                                false,
                                item.span,
                                &mut self.ctx.errors,
                            ) {
                                invalid_equiv.insert(name);
                            }
                        }
                    }
                }
            }
        }
        // Collect all EQUIVALENCE pairs `(var_a, byte_off_a) <-> (var_b, byte_off_b)`.
        let mut groups: Vec<Vec<(LocalId, i64)>> = Vec::new();
        let mut eq_bad_spans: Vec<Span> = Vec::new();
        {
            let env = self.const_env();
            for d in decls {
                if let DeclStmt::Equivalence {
                    groups: eq_grps, ..
                } = d
                {
                    for grp in eq_grps {
                        let mut parsed = Vec::new();
                        for item in grp {
                            let mut var_rejected = false;
                            if let Some((lid, _, boff)) =
                                eval_equiv_offset(item, &env, &mut |name, _sp| {
                                    if invalid_equiv.contains(name) {
                                        var_rejected = true;
                                        return None;
                                    }
                                    let Some(&lid) = self.local_map.get(name) else {
                                        var_rejected = true;
                                        return None;
                                    };
                                    Some((lid, self.locals[lid.0 as usize].ty.clone()))
                                })
                            {
                                parsed.push((lid, boff));
                            } else if !var_rejected {
                                eq_bad_spans.push(item.span);
                            }
                        }
                        if parsed.len() >= 2 {
                            groups.push(parsed);
                        }
                    }
                }
            }
        }
        for sp in eq_bad_spans {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                sp,
                String::from("invalid EQUIVALENCE object or subscript"),
            ));
        }
        if groups.is_empty() {
            return;
        }

        // Merge overlapping groups using relative offset propagation.
        let proc_span = self.ctx.procs[self.proc_id.0 as usize].span;
        let (comps, has_conflict) = solve_equiv_components(&groups);
        if has_conflict {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                proc_span,
                String::from("conflicting offsets in EQUIVALENCE"),
            ));
        }
        for comp in comps {
            // Check if any member already lives in a COMMON block.
            let mut common_anchor: Option<(CommonId, i64)> = None;
            let mut equiv_bad = false;
            for &(lid, rel) in &comp {
                if let LocalStorage::Common { block, offset } = self.locals[lid.0 as usize].storage
                {
                    let cand_base = (offset as i64).saturating_sub(rel);
                    if let Some((prev_blk, prev_base)) = common_anchor {
                        if prev_blk != block || prev_base != cand_base {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                proc_span,
                                String::from("conflicting or cross-COMMON EQUIVALENCE"),
                            ));
                            equiv_bad = true;
                            break;
                        }
                    } else {
                        common_anchor = Some((block, cand_base));
                    }
                }
            }
            if equiv_bad {
                continue;
            }

            if let Some((cid, base_off)) = common_anchor {
                if comp
                    .iter()
                    .any(|&(_, rel)| base_off.saturating_add(rel) < 0)
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        proc_span,
                        String::from("EQUIVALENCE cannot extend COMMON block below its start"),
                    ));
                    continue;
                }
                for &(lid, rel) in &comp {
                    let off = base_off.saturating_add(rel).max(0) as u64;
                    let loc_ty = self.locals[lid.0 as usize].ty.clone();
                    let sz = self.ctx.types.storage_size_of(&loc_ty, false).max(1);
                    let prev_storage = self.locals[lid.0 as usize].storage.clone();
                    let prev_init = self.locals[lid.0 as usize].init_expr.take();
                    self.locals[lid.0 as usize].storage = LocalStorage::Common {
                        block: cid,
                        offset: off,
                    };
                    let mut init_slice: Option<Vec<u8>> = None;
                    if let LocalStorage::Global(gid) = prev_storage {
                        let g = &mut self.ctx.globals[gid.0 as usize];
                        init_slice = g.init_bytes.take();
                        g.is_external_only = true;
                    } else if let Some(HirExpr {
                        kind: HirExprKind::Const(cv),
                        ..
                    }) = prev_init
                        && sz <= MAX_STATIC_OBJECT_BYTES
                    {
                        let mut buf = alloc::vec![0u8; sz as usize];
                        write_const_to_bytes(&cv, &loc_ty, &self.ctx.types, &mut buf);
                        init_slice = Some(buf);
                    }
                    let cb = &mut self.ctx.commons[cid.0 as usize];
                    merge_common_init_bytes(cb, off, sz, init_slice, true);
                }
            } else {
                let min_rel = comp.iter().map(|&(_, r)| r).min().unwrap_or(0);
                let mut max_end = 0u64;
                let mut max_align = 1u64;
                let mut members = Vec::with_capacity(comp.len());
                let mut any_static = false;
                for &(lid, rel) in &comp {
                    let off = rel.saturating_sub(min_rel).max(0) as u64;
                    let loc = &self.locals[lid.0 as usize];
                    if matches!(loc.storage, LocalStorage::Global(_))
                        || self.save_all
                        || self.saved_vars.contains(&loc.name)
                    {
                        any_static = true;
                    }
                    let sz = self.ctx.types.storage_size_of(&loc.ty, false).max(1);
                    let al = self.ctx.types.storage_align_of(&loc.ty, false).max(1);
                    let end = off.saturating_add(sz);
                    if end > max_end {
                        max_end = end;
                    }
                    if al > max_align {
                        max_align = al;
                    }
                    members.push((lid, off));
                }
                if any_static {
                    self.promote_equiv_members_to_common(&members, max_end, max_align);
                } else {
                    self.equiv_groups.push(HirEquivGroup {
                        size: max_end.max(1),
                        align: max_align,
                        members,
                    });
                }
            }
        }
    }

    pub(super) fn promote_equiv_members_to_common(
        &mut self,
        members: &[(LocalId, u64)],
        size: u64,
        align: u64,
    ) -> CommonId {
        let mut w = LocalInitWriter {
            proc_link_name: &self.proc_link_name,
            local_map: &self.local_map,
            locals: &mut self.locals,
            equiv_groups: &mut self.equiv_groups,
            globals: &mut self.ctx.globals,
            commons: &mut self.ctx.commons,
            next_anon_id: &mut self.ctx.next_anon_id,
            types: &self.ctx.types,
        };
        w.promote_equiv_members_to_common(members, size, align)
    }

    pub(super) fn ensure_local_for_decl(
        &mut self,
        name: &str,
        declared_types: &BTreeMap<String, FType>,
        attr_alloc: &BTreeSet<String>,
        attr_ptr: &BTreeSet<String>,
        span: Span,
    ) -> LocalId {
        if let Some(&lid) = self.local_map.get(name) {
            return lid;
        }
        let ty = self.resolve_local_type(name, declared_types, attr_alloc, attr_ptr, span);
        let is_alloc = attr_alloc.contains(name);
        let is_ptr = attr_ptr.contains(name);
        let lid = self.alloc_local(
            String::from(name),
            ty.clone(),
            LocalStorage::Stack,
            is_alloc,
            is_ptr,
        );
        self.var_types.insert(String::from(name), ty);
        lid
    }

    /// Wrap a static `SAVE` variable's runtime initializer in a one-time static guard.
    pub(super) fn emit_once_guarded_init(
        &mut self,
        tag: &str,
        init_stmt: HirStmt,
        span: Span,
    ) -> HirStmt {
        let flag_ty = FType::scalar(BaseType::Integer(1));
        let fg_name = format!("{tag}_done");
        let fgid = self.create_static_local_global(&fg_name, &flag_ty, false, false);
        let flid = self.alloc_local(
            fg_name,
            flag_ty.clone(),
            LocalStorage::Global(fgid),
            false,
            false,
        );
        let flag_e = HirExpr::new(flag_ty.clone(), HirExprKind::Local(flid), span);
        let cond = HirExpr::new(
            FType::scalar(BaseType::LOGICAL4),
            HirExprKind::Binary {
                op: BinaryOp::Eq,
                lhs: Box::new(flag_e.clone()),
                rhs: Box::new(HirExpr::new(
                    flag_ty.clone(),
                    HirExprKind::Const(ConstVal::Int(0, 1)),
                    span,
                )),
            },
            span,
        );
        let set_done = HirStmt {
            label: None,
            kind: HirStmtKind::Assign {
                lhs: flag_e,
                rhs: HirExpr::new(flag_ty, HirExprKind::Const(ConstVal::Int(1, 1)), span),
            },
            span,
        };
        HirStmt {
            label: None,
            kind: HirStmtKind::If {
                cond,
                then_body: alloc::vec![set_done, init_stmt],
                else_ifs: Vec::new(),
                else_body: Vec::new(),
                end_label: None,
            },
            span,
        }
    }

    pub(super) fn process_initializations(
        &mut self,
        decls: &[DeclStmt],
        raw_body: &[Stmt],
        declared_types: &BTreeMap<String, FType>,
        attr_alloc: &BTreeSet<String>,
        attr_ptr: &BTreeSet<String>,
        local_type_names: &BTreeSet<String>,
    ) -> (Vec<HirStmt>, BTreeSet<String>) {
        let mut once_inits = Vec::new();
        // Inline `= expr` and `/ data /` initializers on TypeDecls.
        let inits: Vec<(String, EntityInit)> = self
            .init_exprs_map
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for (name, init) in inits {
            let Some(&lid) = self.local_map.get(&name) else {
                continue;
            };
            let ty = self.locals[lid.0 as usize].ty.clone();
            let loc_alloc = self.locals[lid.0 as usize].is_allocatable;
            let loc_ptr = self.locals[lid.0 as usize].is_pointer;
            if !loc_alloc
                && !loc_ptr
                && (matches!(ty.base, BaseType::Character(CharLen::Dynamic))
                    || ty.array.as_ref().is_some_and(|a| a.const_len().is_none()))
            {
                let ispan = match &init {
                    EntityInit::Value(e) | EntityInit::Pointer(e) => e.span,
                    EntityInit::DataVals(dv) => dv.first().map_or(Span::DUMMY, |d| d.value.span),
                };
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    ispan,
                    format!("automatic object `{name}` cannot have an explicit initializer"),
                ));
                continue;
            }
            let is_static = matches!(self.locals[lid.0 as usize].storage, LocalStorage::Global(_));
            let cv = {
                let env = self.const_env();
                match &init {
                    EntityInit::Value(e) => eval_const_expr(e, &env),
                    EntityInit::Pointer(e) => is_null_ast_expr(e, &env).then_some(ConstVal::Null),
                    EntityInit::DataVals(dv) => coerce_data_vals_init(dv, &ty, &env),
                }
            };
            if let Some(val) = cv {
                let valid_val = if let EntityInit::Value(e) = &init {
                    let c = coerce_compact_entity_init(val, &ty, &self.ctx.types);
                    if c.is_none() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            format!("incompatible initializer for `{name}`"),
                        ));
                    }
                    c
                } else {
                    Some(val)
                };
                if let Some(v) = valid_val {
                    self.write_init_to_local(lid, 0, None, None, &v, true);
                }
            } else if let EntityInit::DataVals(_) = &init {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    self.ctx.procs[self.proc_id.0 as usize].span,
                    format!("invalid or non-constant DATA initializer for `{name}`"),
                ));
            } else if let EntityInit::Value(e) = &init {
                // Non-constant local initialization expression.
                let he = self.lower_expr(e);
                self.reject_assumed_size(&he, "variable initializer");
                if is_null_intrinsic(&he)
                    || !const_base_assignable(he.ty.base, ty.base, &self.ctx.types)
                    || (he.ty.is_array() && he.ty.rank() != ty.rank())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        e.span,
                        format!("incompatible initializer for `{name}`"),
                    ));
                }
                let coerced = if (ty.base.is_numeric() && he.ty.base.is_numeric())
                    || (ty.base.is_logical() && he.ty.base.is_logical())
                {
                    Self::coerce_expr_base(he, ty.base)
                } else {
                    he
                };
                if is_static {
                    let stmt = HirStmt {
                        label: None,
                        kind: HirStmtKind::Assign {
                            lhs: HirExpr::new(ty, HirExprKind::Local(lid), e.span),
                            rhs: coerced,
                        },
                        span: e.span,
                    };
                    let tag = format!("__init_{name}");
                    once_inits.push(self.emit_once_guarded_init(&tag, stmt, e.span));
                } else {
                    self.locals[lid.0 as usize].init_expr = Some(coerced);
                }
            } else if let EntityInit::Pointer(e) = &init {
                let he = self.lower_pointer_rhs(ty.base, e);
                if is_null_intrinsic(&he) && !is_moldless_null_intrinsic(&he) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        e.span,
                        String::from("NULL() in pointer initializer cannot have MOLD argument"),
                    ));
                }
                let lhs_e = HirExpr::new(ty, HirExprKind::Local(lid), e.span);
                self.check_pointer_assign_compat(
                    &lhs_e,
                    &he,
                    expr_has_paren_in_designator(e),
                    e.span,
                );
                if is_static {
                    let stmt = HirStmt {
                        label: None,
                        kind: HirStmtKind::PointerAssign {
                            lhs: lhs_e,
                            rhs: he,
                        },
                        span: e.span,
                    };
                    let tag = format!("__init_{name}");
                    once_inits.push(self.emit_once_guarded_init(&tag, stmt, e.span));
                } else {
                    self.locals[lid.0 as usize].init_expr = Some(he);
                }
            }
        }

        // `DATA` statements in both specification part and executable body.
        let mut all_groups: Vec<(&DataGroup, bool)> = Vec::new();
        for d in decls {
            if let DeclStmt::Data { groups, .. } = d {
                for g in groups {
                    all_groups.push((g, false));
                }
            }
        }
        let mut body_groups: Vec<&DataGroup> = Vec::new();
        collect_body_data(raw_body, &mut body_groups);
        for g in body_groups {
            all_groups.push((g, true));
        }

        let mut data_init_names: BTreeSet<String> = BTreeSet::new();
        for (grp, from_body) in all_groups {
            collect_data_target_names(&grp.targets, &mut data_init_names);
            let mut dv_errs = Vec::new();
            let vals = {
                let env = self.const_env();
                expand_data_vals(&grp.values, &env, &mut dv_errs)
            };
            self.ctx.errors.extend(dv_errs);
            let mut val_idx = 0usize;
            for tgt in &grp.targets {
                self.apply_data_target(
                    tgt,
                    &vals,
                    &mut val_idx,
                    declared_types,
                    attr_alloc,
                    attr_ptr,
                    local_type_names,
                    from_body,
                    false,
                );
            }
        }
        (once_inits, data_init_names)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_data_target(
        &mut self,
        target: &DataTarget,
        vals: &[ExpandedDataVal],
        val_idx: &mut usize,
        declared_types: &BTreeMap<String, FType>,
        attr_alloc: &BTreeSet<String>,
        attr_ptr: &BTreeSet<String>,
        local_type_names: &BTreeSet<String>,
        from_body: bool,
        in_block: bool,
    ) {
        let mut target_names = Vec::new();
        collect_data_target_name_spans(target, &mut target_names);
        let mut invalid_data: BTreeSet<String> = BTreeSet::new();
        let data_span = target_names.first().map_or(Span::DUMMY, |&(_, sp)| sp);
        for (name, sp) in target_names {
            let is_param_const =
                !self.local_map.contains_key(&name) && self.constants.contains_key(&name);
            let is_dummy = self.local_map.get(&name).is_some_and(|&lid| {
                matches!(
                    self.locals[lid.0 as usize].storage,
                    LocalStorage::Param { .. }
                )
            });
            let is_func_res = self
                .local_map
                .get(&name)
                .is_some_and(|&lid| self.result_local == Some(lid));
            let is_non_res_proc = !in_block
                && !self.local_map.contains_key(&name)
                && self.is_non_result_proc_name(&name);
            let is_proc_or_type = local_type_names.contains(&name)
                || is_non_res_proc
                || self.external_names.contains_key(&name)
                || self.intrinsic_names.contains_key(&name)
                || (!self.local_map.contains_key(&name)
                    && (self.visible_procs.contains_key(&name)
                        || self.generics.contains_key(&name)
                        || self.is_visible_stmt_func(&name)));
            if is_param_const || is_dummy || is_func_res || is_proc_or_type {
                if from_body || (!local_type_names.contains(&name) && !is_non_res_proc) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sp,
                        format!(
                            "PARAMETER, dummy argument, function result, derived type, or procedure `{name}` cannot be initialized by DATA"
                        ),
                    ));
                }
                invalid_data.insert(name);
                continue;
            }
            let had_local = self.local_map.contains_key(&name);
            let lid = self.ensure_local_for_decl(&name, declared_types, attr_alloc, attr_ptr, sp);
            if in_block && !had_local {
                self.locals[lid.0 as usize].is_block_scoped = true;
            }
            let loc_ty = self.locals[lid.0 as usize].ty.clone();
            let loc_alloc = self.locals[lid.0 as usize].is_allocatable;
            let loc_ptr = self.locals[lid.0 as usize].is_pointer;
            if !validate_storage_assoc_var(
                "DATA",
                &name,
                &loc_ty,
                loc_alloc,
                loc_ptr,
                true,
                sp,
                &mut self.ctx.errors,
            ) {
                invalid_data.insert(name);
            }
        }
        let def_i = self.ctx.opts.default_int_kind;
        let def_r = self.ctx.opts.default_real_kind;
        let mut data_errs: Vec<FortranError> = Vec::new();
        let mut reported_val_err = false;
        let mut writer = LocalInitWriter {
            proc_link_name: &self.proc_link_name,
            local_map: &self.local_map,
            locals: &mut self.locals,
            equiv_groups: &mut self.equiv_groups,
            globals: &mut self.ctx.globals,
            commons: &mut self.ctx.commons,
            next_anon_id: &mut self.ctx.next_anon_id,
            types: &self.ctx.types,
        };
        let bad_spans = apply_data_target_with(
            &mut writer,
            target,
            vals,
            val_idx,
            &self.constants,
            &self.var_types,
            &self.derived_map,
            Some(&self.implicit),
            proc_scope!(self),
            &self.ctx.types,
            def_i,
            def_r,
            |w, name, _span| {
                if invalid_data.contains(name) {
                    return None;
                }
                let &lid = w.local_map.get(name)?;
                let loc = &w.locals[lid.0 as usize];
                Some((lid, loc.ty.clone(), loc.is_pointer))
            },
            |w, lid, byte_off, elem_base, width_override, edv| {
                if w.locals[lid.0 as usize].is_pointer {
                    if edv.is_null_call && byte_off == 0 && width_override.is_none() {
                        w.write_init_to_local(lid, 0, None, None, &edv.val, true);
                    } else {
                        data_errs.push(FortranError::new(
                            Phase::Sema,
                            data_span,
                            format!(
                                "DATA initializer for POINTER `{}` must be NULL()",
                                w.locals[lid.0 as usize].name
                            ),
                        ));
                    }
                    return;
                }
                if !validate_data_scalar_val(
                    edv,
                    elem_base,
                    w.types,
                    &w.locals[lid.0 as usize].name,
                    data_span,
                    &mut data_errs,
                    &mut reported_val_err,
                ) {
                    return;
                }
                w.write_init_to_local(
                    lid,
                    byte_off,
                    Some(elem_base),
                    width_override,
                    &edv.val,
                    false,
                );
            },
        );
        for bsp in bad_spans {
            data_errs.push(FortranError::new(
                Phase::Sema,
                bsp,
                String::from("invalid DATA target designator or subscript"),
            ));
        }
        self.ctx.errors.extend(data_errs);
    }

    pub(super) fn write_init_to_local(
        &mut self,
        lid: LocalId,
        byte_off: usize,
        elem_base_override: Option<BaseType>,
        width_override: Option<usize>,
        val: &ConstVal,
        whole: bool,
    ) {
        let mut writer = LocalInitWriter {
            proc_link_name: &self.proc_link_name,
            local_map: &self.local_map,
            locals: &mut self.locals,
            equiv_groups: &mut self.equiv_groups,
            globals: &mut self.ctx.globals,
            commons: &mut self.ctx.commons,
            next_anon_id: &mut self.ctx.next_anon_id,
            types: &self.ctx.types,
        };
        writer.write_init_to_local(
            lid,
            byte_off,
            elem_base_override,
            width_override,
            val,
            whole,
        );
    }
}

pub(super) fn alloc_static_local_global(
    globals: &mut Vec<HirGlobal>,
    next_anon_id: &mut u32,
    proc_link_name: &str,
    name: &str,
    ty: &FType,
    is_allocatable: bool,
    is_pointer: bool,
) -> GlobalId {
    let idx = *next_anon_id;
    *next_anon_id += 1;
    let link_name = format!("__{proc_link_name}_save_{name}_{idx}");
    let gid = GlobalId(globals.len() as u32);
    globals.push(HirGlobal {
        id: gid,
        name: String::from(name),
        link_name,
        is_exported: false,
        is_external_only: false,
        ty: ty.clone(),
        is_allocatable,
        is_pointer,
        init_bytes: None,
        common_alias: None,
    });
    gid
}

pub(super) struct LocalInitWriter<'a> {
    proc_link_name: &'a str,
    local_map: &'a BTreeMap<String, LocalId>,
    locals: &'a mut [HirLocal],
    equiv_groups: &'a mut Vec<HirEquivGroup>,
    globals: &'a mut Vec<HirGlobal>,
    commons: &'a mut Vec<HirCommonBlock>,
    next_anon_id: &'a mut u32,
    types: &'a TypeTable,
}

impl LocalInitWriter<'_> {
    fn create_static_local_global(
        &mut self,
        name: &str,
        ty: &FType,
        is_allocatable: bool,
        is_pointer: bool,
    ) -> GlobalId {
        alloc_static_local_global(
            self.globals,
            self.next_anon_id,
            self.proc_link_name,
            name,
            ty,
            is_allocatable,
            is_pointer,
        )
    }

    fn promote_equiv_members_to_common(
        &mut self,
        members: &[(LocalId, u64)],
        size: u64,
        align: u64,
    ) -> CommonId {
        let anon = *self.next_anon_id;
        *self.next_anon_id += 1;
        let link_name = format!("__eqv_{}_{anon}", self.proc_link_name);
        let cid = CommonId(self.commons.len() as u32);
        let alloc_init = size <= MAX_STATIC_OBJECT_BYTES;
        let mut init_buf = if alloc_init {
            alloc::vec![0u8; size.max(1) as usize]
        } else {
            Vec::new()
        };
        let mut any_init = false;
        for &(m_lid, m_off) in members {
            let prev_init = self.locals[m_lid.0 as usize].init_expr.take();
            if let LocalStorage::Global(gid) = self.locals[m_lid.0 as usize].storage {
                let g = &mut self.globals[gid.0 as usize];
                if alloc_init && let Some(ref gb) = g.init_bytes {
                    let start = m_off as usize;
                    let copy = gb.len().min(init_buf.len().saturating_sub(start));
                    init_buf[start..start + copy].copy_from_slice(&gb[..copy]);
                    any_init = true;
                }
                g.is_external_only = true;
            } else if alloc_init
                && let Some(HirExpr {
                    kind: HirExprKind::Const(cv),
                    ..
                }) = prev_init
            {
                let loc_ty = self.locals[m_lid.0 as usize].ty.clone();
                let sz = self.types.storage_size_of(&loc_ty, false).max(1) as usize;
                let start = m_off as usize;
                let end = start.saturating_add(sz).min(init_buf.len());
                if start < end {
                    write_const_to_bytes(&cv, &loc_ty, self.types, &mut init_buf[start..end]);
                    any_init = true;
                }
            }
            self.locals[m_lid.0 as usize].storage = LocalStorage::Common {
                block: cid,
                offset: m_off,
            };
        }
        self.commons.push(HirCommonBlock {
            id: cid,
            name: Some(link_name.clone()),
            link_name,
            size: size.max(1),
            align: align.max(1),
            init_bytes: (alloc_init && any_init).then_some(init_buf),
        });
        cid
    }

    fn write_init_to_local(
        &mut self,
        lid: LocalId,
        byte_off: usize,
        elem_base_override: Option<BaseType>,
        width_override: Option<usize>,
        val: &ConstVal,
        whole: bool,
    ) {
        let storage = self.locals[lid.0 as usize].storage.clone();
        let ty = self.locals[lid.0 as usize].ty.clone();
        let is_alloc = self.locals[lid.0 as usize].is_allocatable;
        let is_ptr = self.locals[lid.0 as usize].is_pointer;
        let name = self.locals[lid.0 as usize].name.clone();

        let mode = if whole {
            StaticWriteMode::Whole(&ty)
        } else {
            StaticWriteMode::Scalar {
                base: elem_base_override.unwrap_or(ty.base),
                width: width_override,
            }
        };

        match storage {
            LocalStorage::Common { block, offset } => {
                write_const_to_common_in(
                    self.commons,
                    self.types,
                    block,
                    (offset as usize).saturating_add(byte_off),
                    val,
                    mode,
                );
            }
            LocalStorage::Global(gid) => {
                write_const_to_global_in(
                    self.globals,
                    self.commons,
                    self.types,
                    gid,
                    byte_off,
                    val,
                    mode,
                );
            }
            LocalStorage::Stack => {
                if let Some(grp_idx) = self
                    .equiv_groups
                    .iter()
                    .position(|g| g.members.iter().any(|&(m, _)| m == lid))
                {
                    let grp = self.equiv_groups.remove(grp_idx);
                    self.promote_equiv_members_to_common(&grp.members, grp.size, grp.align);
                    self.write_init_to_local(
                        lid,
                        byte_off,
                        elem_base_override,
                        width_override,
                        val,
                        whole,
                    );
                } else if ty
                    .array
                    .as_ref()
                    .is_none_or(|a| a.const_len().is_some() || a.uses_descriptor())
                    && !matches!(
                        ty.base,
                        BaseType::Character(CharLen::Dynamic | CharLen::Assumed)
                    )
                {
                    let gid = self.create_static_local_global(&name, &ty, is_alloc, is_ptr);
                    self.locals[lid.0 as usize].storage = LocalStorage::Global(gid);
                    self.locals[lid.0 as usize].init_expr = None;
                    self.write_init_to_local(
                        lid,
                        byte_off,
                        elem_base_override,
                        width_override,
                        val,
                        whole,
                    );
                }
            }
            _ => {}
        }
    }
}

pub(super) fn root_var_name(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Var(n) => Some(n.clone()),
        ExprKind::CallOrIndex { base, .. }
        | ExprKind::Member { base, .. }
        | ExprKind::Substring { base, .. } => root_var_name(base),
        _ => None,
    }
}

pub(crate) fn root_var_name_pub(e: &Expr) -> Option<String> {
    root_var_name(e)
}

pub(crate) fn collect_data_target_names_pub(targets: &[DataTarget], out: &mut BTreeSet<String>) {
    collect_data_target_names(targets, out);
}

pub(super) fn collect_data_target_names(targets: &[DataTarget], out: &mut BTreeSet<String>) {
    for t in targets {
        match t {
            DataTarget::Expr(e) => {
                if let Some(n) = root_var_name(e) {
                    out.insert(n);
                }
            }
            DataTarget::ImpliedDo { items, .. } => collect_data_target_names(items, out),
        }
    }
}

pub(super) fn collect_data_target_name_spans(target: &DataTarget, out: &mut Vec<(String, Span)>) {
    match target {
        DataTarget::Expr(e) => {
            if let Some(n) = root_var_name(e) {
                out.push((n, e.span));
            }
        }
        DataTarget::ImpliedDo { items, .. } => {
            for it in items {
                collect_data_target_name_spans(it, out);
            }
        }
    }
}

pub(super) fn collect_body_data<'a>(stmts: &'a [Stmt], out: &mut Vec<&'a DataGroup>) {
    walk_stmts(stmts, false, &mut |s| {
        if let StmtKind::Data(grps) = &s.kind {
            out.extend(grps.iter());
        }
    });
}
