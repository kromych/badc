//! Assignable designators, captured variables and selectors.

use super::{
    Box, CompilationUnit, Designator, ErrorKind, M2TypeKind, OpenDimLen, ProcId, Selector, Sema,
    Span, Sym, TypedExpr, TypedExprKind, TypedLValue, TypedLValueKind, UpvalueTarget, Vec,
    collect_direct_callees_stmts, format,
};

impl Sema {
    pub(super) fn check_lvalue(
        &mut self,
        unit: &CompilationUnit,
        d: &Designator,
    ) -> Option<TypedLValue> {
        let line = Self::line_of(&unit.line_map, d.span);
        let mut sel_start = 0usize;
        let base_lv: Option<TypedLValue>;
        {
            let mut sym = match self.lookup(&d.base.name) {
                Some(s) => s,
                None => {
                    self.error(
                        ErrorKind::Name,
                        d.base.span,
                        format!("undeclared identifier '{}'", d.base.name),
                    );
                    return None;
                }
            };
            while matches!(sym, Sym::Module(_) | Sym::SelfModule) {
                if let Some(Selector::Field(f)) = d.selectors.get(sel_start) {
                    sel_start += 1;
                    match sym {
                        Sym::Module(mid) => match self.modules[mid].items.get(&f.name) {
                            Some(next) => sym = next.clone(),
                            None => {
                                self.error(
                                    ErrorKind::Name,
                                    f.span,
                                    format!(
                                        "module '{}' does not export '{}'",
                                        self.modules[mid].name, f.name
                                    ),
                                );
                                return None;
                            }
                        },
                        Sym::SelfModule => match self.scopes.first().and_then(|s| s.get(&f.name)) {
                            Some(next) if !matches!(next, Sym::SelfModule) => sym = next.clone(),
                            _ => {
                                self.error(
                                    ErrorKind::Name,
                                    f.span,
                                    format!(
                                        "module '{}' does not declare '{}'",
                                        d.base.name, f.name
                                    ),
                                );
                                return None;
                            }
                        },
                        _ => unreachable!(),
                    }
                } else {
                    let mod_name = match sym {
                        Sym::Module(mid) => self.modules[mid].name.as_str(),
                        _ => d.base.name.as_str(),
                    };
                    self.error(
                        ErrorKind::Semantic,
                        d.span,
                        format!("module '{mod_name}' cannot be used as a variable"),
                    );
                    return None;
                }
            }
            if let Sym::Const { ref val, ty, .. } = sym
                && let Some(Selector::Deref { span: deref_span }) = d.selectors.get(sel_start)
                && self.types.is_pointer(ty)
            {
                let deref_span = *deref_span;
                sel_start += 1;
                let ptr_expr = self.const_to_expr(val.clone(), ty, d.base.span, line);
                let target_ty = match self.types.get(self.types.resolve_opaque(ty)).kind {
                    M2TypeKind::Pointer { target } => target,
                    M2TypeKind::Address => self.types.ty_byte,
                    _ => self.types.ty_error,
                };
                base_lv = Some(TypedLValue {
                    kind: TypedLValueKind::Deref(Box::new(ptr_expr)),
                    ty: target_ty,
                    line,
                    span: d.base.span.merge(deref_span),
                });
            } else {
                base_lv = Some(self.sym_to_lvalue(sym, d.base.span, line)?);
            }
        }

        let mut lv = base_lv?;
        for sel in &d.selectors[sel_start..] {
            lv = self.apply_selector(unit, lv, sel, line)?;
        }
        Some(lv)
    }

    fn sym_to_lvalue(&mut self, sym: Sym, span: Span, line: u32) -> Option<TypedLValue> {
        match sym {
            Sym::WithField {
                base_local,
                rec_ty,
                index,
            } => {
                let base = TypedLValue {
                    kind: TypedLValueKind::WithBase(base_local),
                    ty: rec_ty,
                    line,
                    span,
                };
                Some(self.select_field(base, index, span))
            }
            Sym::Global { id, ty } => Some(TypedLValue {
                kind: TypedLValueKind::Global(id),
                ty,
                line,
                span,
            }),
            Sym::Local { proc, id, ty } => {
                let cur = self.proc_stack.last().map(|c| (c.id, c.depth));
                if let Some((cur_id, cur_depth)) = cur
                    && cur_id != proc
                {
                    let owner_depth = self.procs[proc.index()].depth;
                    self.mark_captured(cur_id, proc, UpvalueTarget::Local(id));
                    Some(TypedLValue {
                        kind: TypedLValueKind::Upvalue {
                            hops: cur_depth.saturating_sub(owner_depth),
                            owner: proc,
                            target: UpvalueTarget::Local(id),
                        },
                        ty,
                        line,
                        span,
                    })
                } else {
                    Some(TypedLValue {
                        kind: TypedLValueKind::Local(id),
                        ty,
                        line,
                        span,
                    })
                }
            }
            Sym::Param {
                proc,
                id,
                is_var,
                ty,
            } => {
                let cur = self.proc_stack.last().map(|c| (c.id, c.depth));
                if let Some((cur_id, cur_depth)) = cur
                    && cur_id != proc
                {
                    let owner_depth = self.procs[proc.index()].depth;
                    self.mark_captured(cur_id, proc, UpvalueTarget::Param { id, is_var });
                    Some(TypedLValue {
                        kind: TypedLValueKind::Upvalue {
                            hops: cur_depth.saturating_sub(owner_depth),
                            owner: proc,
                            target: UpvalueTarget::Param { id, is_var },
                        },
                        ty,
                        line,
                        span,
                    })
                } else {
                    Some(TypedLValue {
                        kind: TypedLValueKind::Param { id, is_var },
                        ty,
                        line,
                        span,
                    })
                }
            }
            _ => {
                self.error(ErrorKind::Type, span, "identifier is not a variable");
                None
            }
        }
    }

    fn mark_captured(&mut self, from: ProcId, owner: ProcId, target: UpvalueTarget) {
        match target {
            UpvalueTarget::Local(lid) => {
                self.procs[owner.index()].locals[lid.index()].captured = true;
            }
            UpvalueTarget::Param { id, .. } => {
                self.procs[owner.index()].params[id.index()].captured = true;
            }
        }
        self.procs[owner.index()].has_capture_frame = true;
        let mut cur = Some(from);
        while let Some(pid) = cur {
            if pid == owner {
                break;
            }
            self.procs[pid.index()].needs_static_link = true;
            if let Some(parent) = self.procs[pid.index()].parent {
                self.procs[parent.index()].has_capture_frame = true;
                cur = Some(parent);
            } else {
                break;
            }
        }
    }

    pub(super) fn propagate_static_links(&mut self) {
        let mut changed = true;
        while changed {
            changed = false;
            let n = self.procs.len();
            for i in 0..n {
                let mut callees = Vec::new();
                collect_direct_callees_stmts(&self.procs[i].body, &mut callees);
                if let Some(ex) = &self.procs[i].except_body {
                    collect_direct_callees_stmts(ex, &mut callees);
                }
                let cur_depth = self.procs[i].depth;
                for target in callees {
                    if !self.procs[target.index()].needs_static_link {
                        continue;
                    }
                    let t_depth = self.procs[target.index()].depth;
                    if t_depth == cur_depth + 1 {
                        if !self.procs[i].has_capture_frame {
                            self.procs[i].has_capture_frame = true;
                            changed = true;
                        }
                    } else if t_depth > 0 && t_depth <= cur_depth {
                        let hops = cur_depth - t_depth + 1;
                        let mut cur_id = i;
                        for _ in 0..hops {
                            if !self.procs[cur_id].needs_static_link {
                                self.procs[cur_id].needs_static_link = true;
                                changed = true;
                            }
                            if let Some(parent) = self.procs[cur_id].parent {
                                if !self.procs[parent.index()].has_capture_frame {
                                    self.procs[parent.index()].has_capture_frame = true;
                                    changed = true;
                                }
                                cur_id = parent.index();
                            } else {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    /// A field reached through WITH has the same restrictions as r.f.
    fn select_field(&mut self, base: TypedLValue, index: usize, site: Span) -> TypedLValue {
        let rec = self.types.resolve_opaque(base.ty);
        let M2TypeKind::Record { fields, .. } = &self.types.get(rec).kind else {
            unreachable!("field of a non-record")
        };
        let field = &fields[index];
        let (offset, ty, packed) = (field.offset, field.ty, field.packed);
        if field.unused {
            self.error(
                ErrorKind::Semantic,
                site,
                format!(
                    "record field '{}' was declared as unused by a pragma",
                    field.name
                ),
            );
        }
        TypedLValue {
            span: base.span.merge(site),
            line: base.line,
            ty,
            kind: TypedLValueKind::Field {
                base: Box::new(base),
                offset,
                packed,
            },
        }
    }

    pub(super) fn apply_selector(
        &mut self,
        unit: &CompilationUnit,
        mut lv: TypedLValue,
        sel: &Selector,
        line: u32,
    ) -> Option<TypedLValue> {
        match sel {
            Selector::Field(f) => {
                let rec_ty = self.types.resolve_opaque(lv.ty);
                if let M2TypeKind::Record { fields, .. } = &self.types.get(rec_ty).kind
                    && let Some(index) = fields.iter().position(|rf| rf.name == f.name)
                {
                    return Some(self.select_field(lv, index, f.span));
                }
                self.error(
                    ErrorKind::Name,
                    f.span,
                    format!("record has no field '{}'", f.name),
                );
                None
            }
            Selector::Index { indices, span } => {
                for &idx_expr in indices {
                    let cur_ty = self.types.resolve_opaque(lv.ty);
                    match self.types.get(cur_ty).kind.clone() {
                        M2TypeKind::Array {
                            index,
                            low,
                            len,
                            elem,
                            elem_stride,
                        } => {
                            let idx = self.check_expr(unit, idx_expr, Some(index));
                            let idx = if self.types.base_type(index) == self.types.ty_char {
                                self.coerce(idx, self.types.ty_char)
                            } else {
                                if !self.types.is_assignable(index, idx.ty) {
                                    self.error(
                                        ErrorKind::Type,
                                        idx.span,
                                        "array index expression is not compatible with index type",
                                    );
                                }
                                idx
                            };
                            let idx = if idx.ty == self.types.ty_longint {
                                idx
                            } else {
                                TypedExpr {
                                    line: idx.line,
                                    span: idx.span,
                                    ty: self.types.ty_longint,
                                    kind: TypedExprKind::Convert {
                                        from: idx.ty,
                                        to: self.types.ty_longint,
                                        expr: Box::new(idx),
                                    },
                                }
                            };
                            let new_span = lv.span.merge(*span);
                            lv = TypedLValue {
                                kind: TypedLValueKind::Index {
                                    base: Box::new(lv),
                                    index: Box::new(idx),
                                    low,
                                    len,
                                    elem_stride,
                                },
                                ty: elem,
                                line,
                                span: new_span,
                            };
                        }
                        M2TypeKind::OpenArray { dims, elem } => {
                            let idx = self.check_expr(unit, idx_expr, None);
                            let idx = self.coerce(idx, self.types.ty_longint);
                            let all_dims = self.open_array_dims_of(&lv, dims);
                            let bound = all_dims.first().cloned().unwrap_or(OpenDimLen::Const(0));
                            let inner_dims = if all_dims.len() > 1 {
                                all_dims[1..].to_vec()
                            } else {
                                Vec::new()
                            };
                            let esz = self.types.get(elem).size;
                            let eal = self.types.get(elem).align.max(1);
                            let elem_stride = esz.next_multiple_of(eal);
                            let res_ty = if dims > 1 {
                                let pw = self.types.ptr_width;
                                self.types.add(
                                    M2TypeKind::OpenArray {
                                        dims: dims - 1,
                                        elem,
                                    },
                                    pw,
                                    pw,
                                )
                            } else {
                                elem
                            };
                            let new_span = lv.span.merge(*span);
                            lv = TypedLValue {
                                kind: TypedLValueKind::OpenIndex {
                                    base: Box::new(lv),
                                    index: Box::new(idx),
                                    elem_stride,
                                    bound,
                                    inner_dims,
                                },
                                ty: res_ty,
                                line,
                                span: new_span,
                            };
                        }
                        _ => {
                            self.error(ErrorKind::Type, *span, "cannot index non-array type");
                            return None;
                        }
                    }
                }
                Some(lv)
            }
            Selector::Deref { span } => {
                let ptr_ty = self.types.resolve_opaque(lv.ty);
                let target_opt = match self.types.get(ptr_ty).kind {
                    M2TypeKind::Pointer { target } => Some(target),
                    M2TypeKind::Address => Some(self.types.ty_byte),
                    _ => None,
                };
                if let Some(target) = target_opt {
                    let new_span = lv.span.merge(*span);
                    let ptr_expr = TypedExpr {
                        line: lv.line,
                        span: lv.span,
                        ty: lv.ty,
                        kind: TypedExprKind::Load(Box::new(lv)),
                    };
                    Some(TypedLValue {
                        kind: TypedLValueKind::Deref(Box::new(ptr_expr)),
                        ty: target,
                        line,
                        span: new_span,
                    })
                } else {
                    self.error(
                        ErrorKind::Type,
                        *span,
                        "cannot dereference non-pointer type",
                    );
                    None
                }
            }
        }
    }
}
