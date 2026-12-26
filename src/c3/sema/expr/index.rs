//! Index and slice operands, sequence lengths, and bounds.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    Analyzer, BinaryOp, ConstVal, Expr, ExprKind, OperatorKind, Span, TypeId, TypeKind, TypedExpr,
    TypedExprKind, TypedStmt, TypedStmtKind, make_opt_fault_branch, untyped_list_items,
};

impl Analyzer {
    pub(super) fn operator_index_param_ty(&self, ty: TypeId) -> Option<TypeId> {
        let base = self
            .types
            .unwrap_inline_distinct(self.types.unwrap_optional(ty));
        if matches!(self.types.get(base).kind, TypeKind::Ptr(_)) {
            return None;
        }
        let mut cands = alloc::vec![base];
        for (_, anc) in self.types.inline_ancestors(base) {
            cands.push(self.types.unwrap_inline_distinct(anc));
        }
        for cty in cands {
            for kind in [
                OperatorKind::Index,
                OperatorKind::IndexRef,
                OperatorKind::IndexAssign,
            ] {
                if let Some(fid) = self.find_operator(cty, kind) {
                    return self.fn_sigs[fid.0 as usize].params.get(1).map(|p| p.ty);
                }
            }
        }
        None
    }

    pub(super) fn check_index(
        &mut self,
        base: &Expr,
        index: &Expr,
        from_end: bool,
        span: Span,
    ) -> TypedExpr {
        let obj = self.check_lvalue_expr(base);
        self.check_out_param_index_read(&obj, span);
        self.check_index_with_obj(obj, index, from_end, span)
    }

    pub(super) fn check_index_with_obj(
        &mut self,
        obj: TypedExpr,
        index: &Expr,
        from_end: bool,
        span: Span,
    ) -> TypedExpr {
        if let Some(items) = untyped_list_items(&obj) {
            return self.index_untyped_list(items.to_vec(), index, from_end, span);
        }
        let idx_hint = self.operator_index_param_ty(obj.ty);
        let sw = core::mem::replace(&mut self.in_write_lhs, 0);
        let saved_ao = core::mem::replace(&mut self.in_addr_of_operand, 0);
        let idx = self.check_expr(index, idx_hint);
        self.in_addr_of_operand = saved_ao;
        self.in_write_lhs = sw;
        if self.types.is_optional(obj.ty) {
            return self.lift_one_opt(obj, span, |this, inner| {
                if this.types.is_optional(idx.ty) {
                    this.lift_one_opt(idx, span, |this2, inner_idx| {
                        this2.check_index_typed(inner, inner_idx, from_end, span)
                    })
                } else {
                    this.check_index_typed(inner, idx, from_end, span)
                }
            });
        }
        if self.types.is_optional(idx.ty) {
            let obj_lid = self.alloc_local(String::from("__opt_idx_base"), obj.ty, false);
            let obj_ref = TypedExpr {
                kind: TypedExprKind::Local(obj_lid),
                ty: obj.ty,
                span,
            };
            let lifted = self.lift_one_opt(idx, span, |this, inner_idx| {
                this.check_index_typed(obj_ref, inner_idx, from_end, span)
            });
            let res_ty = lifted.ty;
            return TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: obj_lid,
                            init: Some(obj),
                            zero_init: false,
                        },
                        span,
                    }],
                    value: Some(Box::new(lifted)),
                },
                ty: res_ty,
                span,
            };
        }
        self.check_index_typed(obj, idx, from_end, span)
    }

    pub(super) fn check_index_typed(
        &mut self,
        obj: TypedExpr,
        idx: TypedExpr,
        from_end: bool,
        span: Span,
    ) -> TypedExpr {
        self.check_index_typed_rec(obj, idx, from_end, span, 0)
    }

    /// Reading both the pointer and length must evaluate the slice once.
    /// A temporary still points to the original, possibly constant, data.
    fn slice_base_once(
        &mut self,
        name: &str,
        obj: TypedExpr,
        span: Span,
        setup: &mut Vec<TypedStmt>,
    ) -> TypedExpr {
        if matches!(obj.kind, TypedExprKind::Local(_) | TypedExprKind::Global(_)) {
            return obj;
        }
        let constant = self.is_const_slice_data(&obj);
        let (init, tmp) = self.alloc_temp_storage(name, obj.ty, obj, false, span);
        if constant && let TypedExprKind::Local(lid) = tmp.kind {
            self.const_locals.insert(lid);
        }
        setup.push(init);
        tmp
    }

    fn check_index_typed_rec(
        &mut self,
        obj: TypedExpr,
        idx: TypedExpr,
        from_end: bool,
        span: Span,
        depth: u32,
    ) -> TypedExpr {
        let oty = obj.ty;

        let coerce_seq_idx = |this: &mut Self, ix: TypedExpr| -> TypedExpr {
            this.coerce_index_expr(ix, TypeId::ISZ, false)
        };

        if let Some(elem) = self.types.slice_elem(oty) {
            let pty = self.types.make_ptr(elem);
            let mut setup = Vec::new();
            let safe_panics = self.safe_mode_panic_enabled();
            let slice_obj = if from_end || safe_panics {
                self.slice_base_once("__idx_sl", obj, span, &mut setup)
            } else {
                obj
            };
            let final_idx = if safe_panics {
                let len = TypedExpr {
                    kind: TypedExprKind::SliceLen(Box::new(slice_obj.clone())),
                    ty: TypeId::USZ,
                    span,
                };
                let (chk, checked_idx) = self.build_index_bounds_checks(len, idx, from_end, span);
                setup.extend(chk);
                checked_idx
            } else {
                let idx = coerce_seq_idx(self, idx);
                if from_end {
                    let len = TypedExpr {
                        kind: TypedExprKind::SliceLen(Box::new(slice_obj.clone())),
                        ty: TypeId::ISZ,
                        span,
                    };
                    TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(len),
                            rhs: Box::new(idx),
                        },
                        ty: TypeId::ISZ,
                        span,
                    }
                } else {
                    idx
                }
            };
            let ptr = TypedExpr {
                kind: TypedExprKind::SlicePtr(Box::new(slice_obj)),
                ty: pty,
                span,
            };
            let esz = self.types.size_of(elem);
            let indexed = TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(ptr),
                    index: Box::new(final_idx),
                    elem_size: esz,
                    bound: None,
                },
                ty: elem,
                span,
            };
            return if setup.is_empty() {
                indexed
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: setup,
                        value: Some(Box::new(indexed)),
                    },
                    ty: elem,
                    span,
                }
            };
        }
        if let Some((elem, len)) = self.types.array_info(oty) {
            if len > 0 {
                let const_idx = match idx.kind {
                    TypedExprKind::Const(ConstVal::Int(n)) => Some(n),
                    TypedExprKind::Const(ConstVal::Uint(u)) => i128::try_from(u).ok(),
                    _ => None,
                };
                if let Some(raw_i) = const_idx {
                    let eff = if from_end {
                        i128::from(len) - raw_i
                    } else {
                        raw_i
                    };
                    if eff < 0 || eff >= i128::from(len) {
                        self.err(span, "index out of bounds");
                    }
                }
            }
            let safe_panics = len > 0 && self.safe_mode_panic_enabled();
            let mut setup = Vec::new();
            let final_idx = if safe_panics {
                let len_e = TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(u128::from(len))),
                    ty: TypeId::USZ,
                    span,
                };
                let (chk, checked_idx) = self.build_index_bounds_checks(len_e, idx, from_end, span);
                setup.extend(chk);
                checked_idx
            } else {
                let idx = coerce_seq_idx(self, idx);
                if from_end {
                    TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Int(i128::from(len))),
                                ty: TypeId::ISZ,
                                span,
                            }),
                            rhs: Box::new(idx),
                        },
                        ty: TypeId::ISZ,
                        span,
                    }
                } else {
                    idx
                }
            };
            let pty = self.types.make_ptr(elem);
            let ptr = TypedExpr {
                kind: TypedExprKind::AddrOf(Box::new(obj)),
                ty: pty,
                span,
            };
            let esz = self.types.size_of(elem);
            let indexed = TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(ptr),
                    index: Box::new(final_idx),
                    elem_size: esz,
                    bound: if len == 0 || safe_panics {
                        None
                    } else {
                        Some(len)
                    },
                },
                ty: elem,
                span,
            };
            return if setup.is_empty() {
                indexed
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: setup,
                        value: Some(Box::new(indexed)),
                    },
                    ty: elem,
                    span,
                }
            };
        }
        // User `@operator([])` (preferred for rvalues, e.g. `HashMap.get` -> `Value?`)
        // with fallback to `@operator(&[])` when only ref indexing exists.
        // Checked before `ptr_elem` so distinct pointer typedefs (e.g. `DString`) use their overloaded
        // operators, while raw pointers (`T*`) always perform pointer indexing rather than dereferencing
        // into `T`'s subscript operator (e.g. `List{List{int}}.entries[i]`).
        if !matches!(self.types.get(oty).kind, TypeKind::Ptr(_)) {
            if let Some(fid) = self.find_operator(oty, OperatorKind::Index) {
                let (setup, obj_once, final_idx) =
                    self.prepare_operator_index(obj, idx, from_end, span);
                let call = self.build_operator_call(fid, obj_once, alloc::vec![final_idx], span);
                let rty = call.ty;
                return if setup.is_empty() {
                    call
                } else {
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: setup,
                            value: Some(Box::new(call)),
                        },
                        ty: rty,
                        span,
                    }
                };
            }
            if let Some(fid) = self.find_operator(oty, OperatorKind::IndexRef) {
                let (setup, obj_once, final_idx) =
                    self.prepare_operator_index(obj, idx, from_end, span);
                let ptr_call =
                    self.build_operator_call(fid, obj_once, alloc::vec![final_idx], span);
                let deref = if self.types.is_optional(ptr_call.ty) {
                    let inner_ptr_ty = self.types.unwrap_optional(ptr_call.ty);
                    let elem = self.types.ptr_elem(inner_ptr_ty).unwrap_or(TypeId::INT);
                    self.lift_one_opt(ptr_call, span, |_this, inner_p| TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(inner_p)),
                        ty: elem,
                        span,
                    })
                } else {
                    let elem = self.types.ptr_elem(ptr_call.ty).unwrap_or(TypeId::INT);
                    TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(ptr_call)),
                        ty: elem,
                        span,
                    }
                };
                let dty = deref.ty;
                return if setup.is_empty() {
                    deref
                } else {
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: setup,
                            value: Some(Box::new(deref)),
                        },
                        ty: dty,
                        span,
                    }
                };
            }
        }
        if let Some(elem) = self.types.ptr_elem(oty) {
            let idx = self.coerce_index_expr(idx, TypeId::ISZ, false);
            let esz = self.types.size_of(elem);
            return TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(obj),
                    index: Box::new(idx),
                    elem_size: esz,
                    bound: None,
                },
                ty: elem,
                span,
            };
        }
        // Follow `inline` struct member recursively (`struct Outer { inline Box b; }`).
        if depth < 32
            && let TypeKind::Struct(ref sl) =
                self.types.get(self.types.unwrap_inline_distinct(oty)).kind
            && let Some((f_off, f_ty)) = sl
                .fields
                .iter()
                .find(|f| f.is_inline)
                .map(|f| (f.offset, f.ty))
        {
            let inner_obj = TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(obj),
                    offset: f_off,
                    bitfield: None,
                    member: None,
                },
                ty: f_ty,
                span,
            };
            return self.check_index_typed_rec(inner_obj, idx, from_end, span, depth + 1);
        }
        // Struct with `.entries` (e.g. `List{T}[i]`)
        if let Some((e_off, e_ty, _)) = self.types.lookup_field(oty, "entries")
            && let Some(elem) = self.types.ptr_elem(e_ty)
        {
            let ptr = TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(obj),
                    offset: e_off,
                    bitfield: None,
                    member: None,
                },
                ty: e_ty,
                span,
            };
            let esz = self.types.size_of(elem);
            return TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(ptr),
                    index: Box::new(idx),
                    elem_size: esz,
                    bound: None,
                },
                ty: elem,
                span,
            };
        }
        self.err(
            span,
            format!("cannot index `{}`", self.types.type_name(oty)),
        );
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: TypeId::INT,
            span,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_slice(
        &mut self,
        base: &Expr,
        start: Option<&Expr>,
        start_from_end: bool,
        end: Option<&Expr>,
        end_from_end: bool,
        is_len: bool,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let mut init_setup: Vec<TypedStmt> = Vec::new();
        let obj = if let ExprKind::InitList(ref elems) = base.kind {
            let (arr_ty, arr_lit) =
                if let Some(elem_ty) = expected.and_then(|t| self.types.slice_elem(t)) {
                    let arr_ty = self.types.make_array(elem_ty, elems.len() as u64);
                    let arr_lit = self.check_init_list(elems, arr_ty, base.span);
                    (arr_ty, arr_lit)
                } else if elems.iter().all(|e| e.designator.is_none() && !e.is_splat)
                    && !elems.is_empty()
                {
                    // Check each element once so side effects in `elems[0]` are never duplicated.
                    let first = self.check_expr(&elems[0].value, None);
                    let elem_ty = first.ty;
                    let mut checked = Vec::with_capacity(elems.len());
                    checked.push(first);
                    for el in &elems[1..] {
                        let e = self.check_expr(&el.value, Some(elem_ty));
                        checked.push(self.coerce_expr(e, elem_ty));
                    }
                    let arr_ty = self.types.make_array(elem_ty, checked.len() as u64);
                    (
                        arr_ty,
                        TypedExpr {
                            kind: TypedExprKind::ArrayLit(checked),
                            ty: arr_ty,
                            span: base.span,
                        },
                    )
                } else {
                    let elem_ty = elems
                        .first()
                        .map(|e| self.check_expr(&e.value, None).ty)
                        .unwrap_or(TypeId::INT);
                    let arr_ty = self.types.make_array(elem_ty, elems.len() as u64);
                    let arr_lit = self.check_init_list(elems, arr_ty, base.span);
                    (arr_ty, arr_lit)
                };
            let (init_stmt, tmp_ref) =
                self.alloc_temp_storage("__slice_tmp_arr", arr_ty, arr_lit, true, base.span);
            init_setup.push(init_stmt);
            tmp_ref
        } else {
            self.check_lvalue_expr(base)
        };
        if let Some(items) = untyped_list_items(&obj) {
            let total = items.len();
            let items = items.to_vec();
            let bounds = (start, start_from_end, end, end_from_end, is_len);
            return self.slice_untyped_list(items, total, bounds, span);
        }
        if self.types.is_optional(obj.ty) {
            let bspan = base.span;
            let inner_exp = expected.map(|t| self.types.unwrap_optional(t));
            let lifted = self.lift_one_opt(obj, span, |this, inner_obj| {
                this.check_slice_on_obj(
                    inner_obj,
                    bspan,
                    Vec::new(),
                    start,
                    start_from_end,
                    end,
                    end_from_end,
                    is_len,
                    inner_exp,
                    span,
                )
            });
            return if init_setup.is_empty() {
                lifted
            } else {
                let ty = lifted.ty;
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: init_setup,
                        value: Some(Box::new(lifted)),
                    },
                    ty,
                    span,
                }
            };
        }
        self.check_slice_on_obj(
            obj,
            base.span,
            init_setup,
            start,
            start_from_end,
            end,
            end_from_end,
            is_len,
            expected,
            span,
        )
    }

    /// Reports a constant slice bound outside a `total`-element aggregate.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn check_const_slice_bounds(
        &mut self,
        total: i128,
        start: Option<&Expr>,
        start_from_end: bool,
        end: Option<&Expr>,
        end_from_end: bool,
        is_len: bool,
        span: Span,
    ) {
        if total <= 0 {
            return;
        }
        let s_opt: Option<i128> = match start {
            None => Some(0),
            Some(e) => self
                .eval_const_int(e)
                .map(|v| if start_from_end { total - v } else { v }),
        };
        if let Some(s_idx) = s_opt {
            if s_idx < 0 || s_idx > total {
                self.err(
                    span,
                    format!(
                        "Start index out of bounds, was {s_idx}, exceeding max index {}.",
                        total - 1
                    ),
                );
            } else if is_len {
                if let Some(len_v) = end.and_then(|e| self.eval_const_int(e)) {
                    if len_v < 0 {
                        self.err(span, "Negative length is not allowed.");
                    } else if len_v > 0 {
                        let end_idx = s_idx.saturating_add(len_v) - 1;
                        if end_idx >= total {
                            self.err(
                                span,
                                format!(
                                    "End index out of bounds, was {end_idx}, exceeding max index {}.",
                                    total - 1
                                ),
                            );
                        }
                    }
                }
            } else if let Some(ev) = end.and_then(|e| self.eval_const_int(e)) {
                let end_idx = if end_from_end { total - ev } else { ev };
                if end_idx + 1 < s_idx || end_idx < -1 {
                    self.err(span, "End index cannot be less than start index.");
                } else if end_idx >= total {
                    self.err(
                        span,
                        format!(
                            "End index out of bounds, was {end_idx}, exceeding max index {}.",
                            total - 1
                        ),
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn compute_slice_len(
        &mut self,
        lo: &TypedExpr,
        end: Option<&Expr>,
        is_len: bool,
        end_from_end: bool,
        total_len: TypedExpr,
        has_known_len: bool,
        opt_bounds: &mut Vec<(crate::c3::hir::LocalId, TypeId, TypedExpr)>,
        bound_setup: &mut Vec<TypedStmt>,
        span: Span,
    ) -> TypedExpr {
        if is_len {
            end.map(|ee| {
                let mut e = self.check_expr(ee, Some(TypeId::ISZ));
                if self.types.is_optional(e.ty) {
                    let oty = e.ty;
                    let ity = self.types.unwrap_optional(oty);
                    let olid = self.alloc_local(String::from("__sl_len_opt"), oty, false);
                    opt_bounds.push((olid, oty, e));
                    e = TypedExpr {
                        kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(olid),
                            ty: oty,
                            span: ee.span,
                        })),
                        ty: ity,
                        span: ee.span,
                    };
                }
                if self.safe_mode_panic_enabled() {
                    let (chk, len_usz) = self.build_slice_end_checks(
                        lo,
                        e,
                        end_from_end,
                        true,
                        &total_len,
                        has_known_len,
                        span,
                    );
                    bound_setup.extend(chk);
                    len_usz
                } else if end_from_end {
                    let e_usz = self.coerce_index_expr(e, TypeId::USZ, true);
                    TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(total_len.clone()),
                            rhs: Box::new(e_usz),
                        },
                        ty: TypeId::USZ,
                        span,
                    }
                } else {
                    self.coerce_index_expr(e, TypeId::USZ, true)
                }
            })
            .unwrap_or_else(|| TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Uint(0)),
                ty: TypeId::USZ,
                span,
            })
        } else {
            // C3 `arr[lo..hi]` is inclusive on `hi` (`arr[0..2]` => 3 elems; `arr[0..^1]` => `len`).
            match end {
                None => TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Sub,
                        lhs: Box::new(total_len),
                        rhs: Box::new(lo.clone()),
                    },
                    ty: TypeId::USZ,
                    span,
                },
                Some(ee) => {
                    let mut e = self.check_expr(ee, Some(TypeId::ISZ));
                    if self.types.is_optional(e.ty) {
                        let oty = e.ty;
                        let ity = self.types.unwrap_optional(oty);
                        let olid = self.alloc_local(String::from("__sl_hi_opt"), oty, false);
                        opt_bounds.push((olid, oty, e));
                        e = TypedExpr {
                            kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                                kind: TypedExprKind::Local(olid),
                                ty: oty,
                                span: ee.span,
                            })),
                            ty: ity,
                            span: ee.span,
                        };
                    }
                    if has_known_len && self.safe_mode_panic_enabled() {
                        let (chk, len_usz) = self.build_slice_end_checks(
                            lo,
                            e,
                            end_from_end,
                            false,
                            &total_len,
                            has_known_len,
                            span,
                        );
                        bound_setup.extend(chk);
                        len_usz
                    } else {
                        let e = self.coerce_index_expr(e, TypeId::USZ, false);
                        let hi_excl = if end_from_end {
                            TypedExpr {
                                kind: TypedExprKind::Binary {
                                    op: BinaryOp::Add,
                                    lhs: Box::new(TypedExpr {
                                        kind: TypedExprKind::Binary {
                                            op: BinaryOp::Sub,
                                            lhs: Box::new(total_len),
                                            rhs: Box::new(e),
                                        },
                                        ty: TypeId::USZ,
                                        span,
                                    }),
                                    rhs: Box::new(TypedExpr {
                                        kind: TypedExprKind::Const(ConstVal::Uint(1)),
                                        ty: TypeId::USZ,
                                        span,
                                    }),
                                },
                                ty: TypeId::USZ,
                                span,
                            }
                        } else {
                            TypedExpr {
                                kind: TypedExprKind::Binary {
                                    op: BinaryOp::Add,
                                    lhs: Box::new(e),
                                    rhs: Box::new(TypedExpr {
                                        kind: TypedExprKind::Const(ConstVal::Uint(1)),
                                        ty: TypeId::USZ,
                                        span,
                                    }),
                                },
                                ty: TypeId::USZ,
                                span,
                            }
                        };
                        TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Sub,
                                lhs: Box::new(hi_excl),
                                rhs: Box::new(lo.clone()),
                            },
                            ty: TypeId::USZ,
                            span,
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn check_slice_on_obj(
        &mut self,
        mut obj: TypedExpr,
        base_span: Span,
        mut init_setup: Vec<TypedStmt>,
        start: Option<&Expr>,
        start_from_end: bool,
        end: Option<&Expr>,
        end_from_end: bool,
        is_len: bool,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        if self.types.slice_elem(obj.ty).is_none()
            && self.types.array_info(obj.ty).is_none()
            && self.types.vector_info(obj.ty).is_none()
            && self.types.ptr_elem(obj.ty).is_none()
        {
            for (inline_off, anc_ty) in self.types.inline_ancestors(obj.ty) {
                if self.types.slice_elem(anc_ty).is_some()
                    || self.types.array_info(anc_ty).is_some()
                    || self.types.vector_info(anc_ty).is_some()
                    || self.types.ptr_elem(anc_ty).is_some()
                {
                    obj = TypedExpr {
                        kind: TypedExprKind::Field {
                            base: Box::new(obj),
                            offset: inline_off,
                            bitfield: None,
                            member: None,
                        },
                        ty: anc_ty,
                        span: base_span,
                    };
                    break;
                }
            }
        }
        let oty = obj.ty;
        let (elem, base_ptr, total_len) = if let Some(elem) = self.types.slice_elem(oty) {
            let slice_obj = self.slice_base_once("__sl_base", obj, base_span, &mut init_setup);
            let pty = self.types.make_ptr(elem);
            (
                elem,
                TypedExpr {
                    kind: TypedExprKind::SlicePtr(Box::new(slice_obj.clone())),
                    ty: pty,
                    span,
                },
                TypedExpr {
                    kind: TypedExprKind::SliceLen(Box::new(slice_obj)),
                    ty: TypeId::USZ,
                    span,
                },
            )
        } else if let Some((elem, n)) = self
            .types
            .array_info(oty)
            .or_else(|| self.types.vector_info(oty))
        {
            let arr_lval = match obj.kind {
                TypedExprKind::Local(_)
                | TypedExprKind::Global(_)
                | TypedExprKind::Field { .. }
                | TypedExprKind::Index { .. }
                | TypedExprKind::Deref(_) => obj,
                TypedExprKind::BlockExpr {
                    stmts,
                    value: Some(val),
                } if matches!(
                    val.kind,
                    TypedExprKind::Local(_)
                        | TypedExprKind::Global(_)
                        | TypedExprKind::Field { .. }
                        | TypedExprKind::Index { .. }
                        | TypedExprKind::Deref(_)
                ) =>
                {
                    init_setup.extend(stmts);
                    *val
                }
                _ => {
                    let (init_s, tmp_ref) =
                        self.alloc_temp_storage("__slice_arr_tmp", oty, obj, false, base_span);
                    init_setup.push(init_s);
                    tmp_ref
                }
            };
            let pty = self.types.make_ptr(elem);
            (
                elem,
                TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(arr_lval)),
                    ty: pty,
                    span,
                },
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                    ty: TypeId::USZ,
                    span,
                },
            )
        } else if let Some(elem) = self.types.ptr_elem(oty) {
            (
                elem,
                obj,
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(0)),
                    ty: TypeId::USZ,
                    span,
                },
            )
        } else {
            self.err(
                span,
                format!("cannot slice `{}`", self.types.type_name(oty)),
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::STRING,
                span,
            };
        };

        let has_known_len = self.types.slice_elem(oty).is_some()
            || self.types.array_info(oty).is_some_and(|(_, n)| n > 0)
            || self.types.vector_info(oty).is_some_and(|(_, n)| n > 0);
        let mut opt_bounds: Vec<(crate::c3::hir::LocalId, TypeId, TypedExpr)> = Vec::new();
        let mut bound_setup: Vec<TypedStmt> = Vec::new();
        let lo = match start {
            None => TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Uint(0)),
                ty: TypeId::USZ,
                span,
            },
            Some(se) => {
                let mut s = self.check_expr(se, Some(TypeId::ISZ));
                if self.types.is_optional(s.ty) {
                    let oty = s.ty;
                    let ity = self.types.unwrap_optional(oty);
                    let olid = self.alloc_local(String::from("__sl_lo_opt"), oty, false);
                    opt_bounds.push((olid, oty, s));
                    s = TypedExpr {
                        kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(olid),
                            ty: oty,
                            span: se.span,
                        })),
                        ty: ity,
                        span: se.span,
                    };
                }
                if has_known_len && self.safe_mode_panic_enabled() {
                    let (chk, lo_usz) = self.build_slice_start_checks(
                        s,
                        start_from_end,
                        total_len.clone(),
                        has_known_len,
                        span,
                    );
                    bound_setup.extend(chk);
                    lo_usz
                } else {
                    let s = self.coerce_index_expr(s, TypeId::USZ, false);
                    if start_from_end {
                        TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Sub,
                                lhs: Box::new(total_len.clone()),
                                rhs: Box::new(s),
                            },
                            ty: TypeId::USZ,
                            span,
                        }
                    } else {
                        s
                    }
                }
            }
        };
        // Evaluate non-constant `start` once and before `end` (C3 slice evaluation order).
        let lo = if matches!(lo.kind, TypedExprKind::Const(_) | TypedExprKind::Local(_)) {
            lo
        } else {
            let lo_lid = self.alloc_local(String::from("__sl_lo"), TypeId::USZ, false);
            bound_setup.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: lo_lid,
                    init: Some(lo),
                    zero_init: false,
                },
                span,
            });
            TypedExpr {
                kind: TypedExprKind::Local(lo_lid),
                ty: TypeId::USZ,
                span,
            }
        };
        let slice_len = self.compute_slice_len(
            &lo,
            end,
            is_len,
            end_from_end,
            total_len,
            has_known_len,
            &mut opt_bounds,
            &mut bound_setup,
            span,
        );

        let esz = self.types.size_of(elem).max(1) as u128;
        let byte_off = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Mul,
                lhs: Box::new(lo),
                rhs: Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(esz)),
                    ty: TypeId::USZ,
                    span,
                }),
            },
            ty: TypeId::USZ,
            span,
        };
        let pty = self.types.make_ptr(elem);
        let new_ptr = TypedExpr {
            kind: TypedExprKind::Binary {
                op: BinaryOp::Add,
                lhs: Box::new(base_ptr),
                rhs: Box::new(byte_off),
            },
            ty: pty,
            span,
        };
        let slice_ty = if self.types.is_slice(oty) {
            oty
        } else {
            self.types.make_slice(elem)
        };
        let slice_expr = TypedExpr {
            kind: TypedExprKind::SliceMake {
                ptr: Box::new(new_ptr.clone()),
                len: Box::new(slice_len),
            },
            ty: slice_ty,
            span,
        };
        let known_total: Option<i128> = self
            .types
            .array_info(oty)
            .or_else(|| self.types.vector_info(oty))
            .map(|(_, n)| i128::from(n));
        if let Some(total) = known_total {
            self.check_const_slice_bounds(
                total,
                start,
                start_from_end,
                end,
                end_from_end,
                is_len,
                span,
            );
        }
        let const_slice_len: Option<u64> = if is_len {
            end.and_then(|e| self.eval_const_int(e))
                .and_then(|n| u64::try_from(n).ok())
        } else {
            let s_val: Option<i128> = match start {
                None => Some(0),
                Some(e) => self.eval_const_int(e).and_then(|v| {
                    if start_from_end {
                        known_total.map(|n| n - v)
                    } else {
                        Some(v)
                    }
                }),
            };
            let e_val: Option<i128> = match end {
                None => known_total.map(|n| n - 1),
                Some(e) => self.eval_const_int(e).and_then(|v| {
                    if end_from_end {
                        known_total.map(|n| n - v)
                    } else {
                        Some(v)
                    }
                }),
            };
            match (s_val, e_val) {
                (Some(s), Some(e)) if s >= 0 && e >= s => Some((e - s + 1) as u64),
                (Some(s), Some(e)) if s >= 0 && e + 1 == s => Some(0),
                _ => None,
            }
        };
        let mut final_expr = slice_expr;
        if let (Some(clen), Some(exp_raw)) = (const_slice_len, expected) {
            let exp_ty = self.types.unwrap_optional(exp_raw);
            if let Some((ae, alen)) = self.types.array_info(exp_ty)
                && alen == clen
                && self.types.underlying_repr(ae) == self.types.underlying_repr(elem)
            {
                let arr_ptr_ty = self.types.make_ptr(exp_ty);
                let cast_ptr = TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(new_ptr),
                        from: pty,
                        to: arr_ptr_ty,
                    },
                    ty: arr_ptr_ty,
                    span,
                };
                final_expr = TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(cast_ptr)),
                    ty: exp_ty,
                    span,
                };
            } else if let Some((ve, vlen)) = self.types.vector_info(exp_ty)
                && vlen == clen
                && self.types.underlying_repr(ve) == self.types.underlying_repr(elem)
            {
                final_expr = TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(final_expr),
                        from: slice_ty,
                        to: exp_ty,
                    },
                    ty: exp_ty,
                    span,
                };
            }
        }
        let res_ty = final_expr.ty;
        if opt_bounds.is_empty() {
            init_setup.extend(bound_setup);
            if init_setup.is_empty() {
                final_expr
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: init_setup,
                        value: Some(Box::new(final_expr)),
                    },
                    ty: res_ty,
                    span,
                }
            }
        } else {
            let res_opt_ty = self.types.make_optional(res_ty);
            let out_lid = self.alloc_local(String::from("__sl_opt_res"), res_opt_ty, false);
            let out_ref = TypedExpr {
                kind: TypedExprKind::Local(out_lid),
                ty: res_opt_ty,
                span,
            };
            let ok_val = if bound_setup.is_empty() {
                final_expr
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: bound_setup,
                        value: Some(Box::new(final_expr)),
                    },
                    ty: res_ty,
                    span,
                }
            };
            let mut body_stmt = TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(out_ref.clone()),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::OptionalOk(Box::new(ok_val)),
                            ty: res_opt_ty,
                            span,
                        }),
                    },
                    ty: res_opt_ty,
                    span,
                }),
                span,
            };
            for (olid, oty, oexpr) in opt_bounds.into_iter().rev() {
                let br = make_opt_fault_branch(olid, oty, &out_ref, res_opt_ty, body_stmt, span);
                body_stmt = TypedStmt {
                    kind: TypedStmtKind::Block(alloc::vec![
                        TypedStmt {
                            kind: TypedStmtKind::VarInit {
                                local: olid,
                                init: Some(oexpr),
                                zero_init: false,
                            },
                            span,
                        },
                        br,
                    ]),
                    span,
                };
            }
            init_setup.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: out_lid,
                    init: None,
                    zero_init: true,
                },
                span,
            });
            init_setup.push(body_stmt);
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: init_setup,
                    value: Some(Box::new(out_ref)),
                },
                ty: res_opt_ty,
                span,
            }
        }
    }

    pub(super) fn try_inline_len(&mut self, obj: &TypedExpr, span: Span) -> Option<TypedExpr> {
        for (offset, anc_ty) in self.types.inline_ancestors(obj.ty) {
            if let Some((_, len)) = self
                .types
                .array_info(anc_ty)
                .or_else(|| self.types.vector_info(anc_ty))
            {
                return Some(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(i128::from(len))),
                    ty: TypeId::ISZ,
                    span,
                });
            }
            let field = TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(obj.clone()),
                    offset,
                    bitfield: None,
                    member: None,
                },
                ty: anc_ty,
                span,
            };
            if self.types.is_slice(anc_ty) {
                return Some(TypedExpr {
                    kind: TypedExprKind::SliceLen(Box::new(field)),
                    ty: TypeId::ISZ,
                    span,
                });
            }
            if let Some(fid) = self.find_operator(anc_ty, OperatorKind::Len) {
                return Some(self.build_operator_call(fid, field, Vec::new(), span));
            }
        }
        None
    }

    pub(super) fn check_lengthof(&mut self, sub: &Expr, span: Span) -> TypedExpr {
        if let ExprKind::InitList(elems) = &sub.kind
            && elems.iter().all(|e| e.designator.is_none() && !e.is_splat)
        {
            for el in elems {
                let _ = self.check_expr(&el.value, None);
            }
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(elems.len() as i128)),
                ty: TypeId::ISZ,
                span,
            };
        }
        let e = self.check_expr(sub, None);
        if let Some(fid) = self.find_operator(e.ty, OperatorKind::Len) {
            return self.build_operator_call(fid, e, Vec::new(), span);
        }
        if self.types.is_slice(e.ty) {
            return TypedExpr {
                kind: TypedExprKind::SliceLen(Box::new(e)),
                ty: TypeId::ISZ,
                span,
            };
        }
        if let Some((_, len)) = self
            .types
            .array_info(e.ty)
            .or_else(|| self.types.vector_info(e.ty))
        {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(i128::from(len))),
                ty: TypeId::ISZ,
                span,
            };
        }
        self.err(
            span,
            format!(
                "'{}' does not support lengthof()",
                self.types.type_name(e.ty)
            ),
        );
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Uint(0)),
            ty: TypeId::USZ,
            span,
        }
    }
}
