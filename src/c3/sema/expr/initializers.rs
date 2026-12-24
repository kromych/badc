//! Array, vector, and aggregate initializers and their constant values.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    Analyzer, BinaryOp, ConstVal, Designator, Expr, FieldInit, FnId, GlobalId, InitElem, Span,
    TypeId, TypeKind, TypedExpr, TypedExprKind, TypedStmt, TypedStmtKind,
};

/// A member initializer before coercion: its offset, bit-field, member
/// type, value, and the unions its designator passes through.
type MemberInit = (
    u64,
    Option<crate::c3::types::BitFieldInfo>,
    TypeId,
    TypedExpr,
    Vec<crate::c3::hir::UnionPick>,
);

impl Analyzer {
    fn check_seq_splat_init(
        &mut self,
        elems: &[InitElem],
        base: TypeId,
        target_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        let (elem_ty, expected_len, is_slice) = if let Some((e, l)) = self.types.vector_info(base) {
            (e, Some(l), false)
        } else if let Some((e, l)) = self.types.array_info(base) {
            (e, Some(l), false)
        } else if let Some(e) = self.types.slice_elem(base) {
            (e, None, true)
        } else {
            (TypeId::INT, None, false)
        };
        let mut stmts = Vec::new();
        let mut out_vals: Vec<TypedExpr> = Vec::new();
        for el in elems {
            if el.is_splat {
                if let Some((se_opt, items)) = self.const_splat(&el.value) {
                    for item in items {
                        let ch = self.materialize_const_val(item, se_opt, Some(elem_ty), el.span);
                        out_vals.push(self.coerce_expr(ch, elem_ty));
                    }
                    continue;
                }
                let sv = self.check_expr(&el.value, None);
                if let Some((se, slen)) = self
                    .types
                    .vector_info(sv.ty)
                    .or_else(|| self.types.array_info(sv.ty))
                {
                    let sv_ty = sv.ty;
                    let (init_s, tmp_ref) =
                        self.alloc_temp_storage("__splat_seq", sv_ty, sv, false, el.span);
                    stmts.push(init_s);
                    let esz = self.types.size_of(se);
                    let pty = self.types.make_ptr(se);
                    for i in 0..slen {
                        let lane = TypedExpr {
                            kind: TypedExprKind::Index {
                                base: Box::new(TypedExpr {
                                    kind: TypedExprKind::Cast {
                                        expr: Box::new(TypedExpr {
                                            kind: TypedExprKind::AddrOf(Box::new(tmp_ref.clone())),
                                            ty: self.types.make_ptr(sv_ty),
                                            span: el.span,
                                        }),
                                        from: self.types.make_ptr(sv_ty),
                                        to: pty,
                                    },
                                    ty: pty,
                                    span: el.span,
                                }),
                                index: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Int(i128::from(i))),
                                    ty: TypeId::ISZ,
                                    span: el.span,
                                }),
                                elem_size: esz,
                                bound: Some(slen),
                            },
                            ty: se,
                            span: el.span,
                        };
                        out_vals.push(self.coerce_expr(lane, elem_ty));
                    }
                } else if let Some(se) = self.types.slice_elem(sv.ty)
                    && let Some(slen) = Self::const_slice_expr_len(&sv)
                {
                    let sv_ty = sv.ty;
                    let (init_s, tmp_ref) =
                        self.alloc_temp_storage("__splat_sl", sv_ty, sv, false, el.span);
                    stmts.push(init_s);
                    let esz = self.types.size_of(se);
                    let pty = self.types.make_ptr(se);
                    for i in 0..slen {
                        let lane = TypedExpr {
                            kind: TypedExprKind::Index {
                                base: Box::new(TypedExpr {
                                    kind: TypedExprKind::SlicePtr(Box::new(tmp_ref.clone())),
                                    ty: pty,
                                    span: el.span,
                                }),
                                index: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Int(i128::from(i))),
                                    ty: TypeId::ISZ,
                                    span: el.span,
                                }),
                                elem_size: esz,
                                bound: Some(slen),
                            },
                            ty: se,
                            span: el.span,
                        };
                        out_vals.push(self.coerce_expr(lane, elem_ty));
                    }
                } else if let TypeKind::Struct(sl) = self
                    .types
                    .get(self.types.unwrap_distinct(sv.ty))
                    .kind
                    .clone()
                {
                    let sv_ty = sv.ty;
                    let (init_s, tmp_ref) =
                        self.alloc_temp_storage("__splat_struct", sv_ty, sv, false, el.span);
                    stmts.push(init_s);
                    for f in &sl.fields {
                        let fe = TypedExpr {
                            kind: TypedExprKind::Field {
                                base: Box::new(tmp_ref.clone()),
                                offset: f.offset,
                                bitfield: f.bitfield,
                                member: None,
                            },
                            ty: f.ty,
                            span: el.span,
                        };
                        out_vals.push(self.coerce_expr(fe, elem_ty));
                    }
                } else {
                    if self.types.is_slice(sv.ty) {
                        self.err(
                            el.span,
                            "Only a value with a length known at compile time can be splatted.",
                        );
                    } else {
                        self.err(
                            el.span,
                            format!(
                                "An argument of type '{}' cannot be splatted.",
                                self.types.type_name(sv.ty)
                            ),
                        );
                    }
                }
            } else {
                let ce = self.check_expr(&el.value, Some(elem_ty));
                out_vals.push(self.coerce_expr(ce, elem_ty));
            }
        }
        let target_ty = if expected_len == Some(0) {
            let is_vec = self.types.is_vector(base);
            let n = self.check_inferred_seq_len(out_vals.len() as u64, is_vec, span);
            if is_vec {
                self.types.make_vector(elem_ty, n)
            } else {
                self.types.make_array(elem_ty, n)
            }
        } else {
            target_ty
        };
        if let Some(len) = expected_len.filter(|&len| len > 0) {
            if !elems.is_empty() && (out_vals.len() as u64) != len {
                self.err(
                    span,
                    format!(
                        "Too {} ({}) elements in initializer, expected {len}.",
                        if (out_vals.len() as u64) > len {
                            "many"
                        } else {
                            "few"
                        },
                        out_vals.len()
                    ),
                );
            }
            let zero = self.check_init_list(&[], elem_ty, span);
            while (out_vals.len() as u64) < len {
                out_vals.push(zero.clone());
            }
            out_vals.truncate(len as usize);
        }
        let out_len = out_vals.len() as u64;
        let lit_ty = if is_slice {
            self.types.make_array(elem_ty, out_len)
        } else {
            target_ty
        };
        let arr_lit = TypedExpr {
            kind: TypedExprKind::ArrayLit(out_vals),
            ty: lit_ty,
            span,
        };
        let final_val = if is_slice {
            self.coerce_seq_to_slice(arr_lit, elem_ty, out_len, target_ty, span)
        } else {
            arr_lit
        };
        if stmts.is_empty() {
            final_val
        } else {
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts,
                    value: Some(Box::new(final_val)),
                },
                ty: target_ty,
                span,
            }
        }
    }

    fn try_check_struct_pos_splat_init(
        &mut self,
        elems: &[InitElem],
        struct_fields: &[crate::c3::types::FieldLayout],
        base: TypeId,
        target_ty: TypeId,
        span: Span,
    ) -> Option<TypedExpr> {
        let mut stmts = Vec::new();
        let mut out_fields = Vec::new();
        let mut field_idx = 0usize;
        for (ei, el) in elems.iter().enumerate() {
            if el.is_splat {
                let sv = self.check_expr(&el.value, None);
                if ei == 0 && (sv.ty == target_ty || self.types.unwrap_distinct(sv.ty) == base) {
                    return None;
                }
                if let Some((se, slen)) = self
                    .types
                    .vector_info(sv.ty)
                    .or_else(|| self.types.array_info(sv.ty))
                {
                    let sv_ty = sv.ty;
                    let (init_s, tmp_ref) =
                        self.alloc_temp_storage("__splat_seq", sv_ty, sv, false, el.span);
                    stmts.push(init_s);
                    let esz = self.types.size_of(se);
                    let pty = self.types.make_ptr(se);
                    for i in 0..slen {
                        if let Some(f) = struct_fields.get(field_idx) {
                            let lane = TypedExpr {
                                kind: TypedExprKind::Index {
                                    base: Box::new(TypedExpr {
                                        kind: TypedExprKind::Cast {
                                            expr: Box::new(TypedExpr {
                                                kind: TypedExprKind::AddrOf(Box::new(
                                                    tmp_ref.clone(),
                                                )),
                                                ty: self.types.make_ptr(sv_ty),
                                                span: el.span,
                                            }),
                                            from: self.types.make_ptr(sv_ty),
                                            to: pty,
                                        },
                                        ty: pty,
                                        span: el.span,
                                    }),
                                    index: Box::new(TypedExpr {
                                        kind: TypedExprKind::Const(ConstVal::Int(i128::from(i))),
                                        ty: TypeId::ISZ,
                                        span: el.span,
                                    }),
                                    elem_size: esz,
                                    bound: Some(slen),
                                },
                                ty: se,
                                span: el.span,
                            };
                            let coerced = self.coerce_expr(lane, f.ty);
                            out_fields.push(FieldInit::new(f.offset, f.bitfield, coerced));
                            field_idx += 1;
                        }
                    }
                } else if let Some(f) = struct_fields.get(field_idx) {
                    let coerced = self.coerce_expr(sv, f.ty);
                    out_fields.push(FieldInit::new(f.offset, f.bitfield, coerced));
                    field_idx += 1;
                }
            } else if let Some(f) = struct_fields.get(field_idx) {
                let ce = self.check_expr(&el.value, Some(f.ty));
                let coerced = self.coerce_expr(ce, f.ty);
                out_fields.push(FieldInit::new(f.offset, f.bitfield, coerced));
                field_idx += 1;
            }
        }
        let slit = TypedExpr {
            kind: TypedExprKind::StructLit { fields: out_fields },
            ty: target_ty,
            span,
        };
        Some(if stmts.is_empty() {
            slit
        } else {
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts,
                    value: Some(Box::new(slit)),
                },
                ty: target_ty,
                span,
            }
        })
    }

    fn const_slice_expr_len(expr: &TypedExpr) -> Option<u64> {
        match &expr.kind {
            TypedExprKind::Const(ConstVal::GlobalSlice { len, .. }) => Some(*len),
            TypedExprKind::SliceMake { len, .. } => match len.kind {
                TypedExprKind::Const(ConstVal::Uint(n)) => u64::try_from(n).ok(),
                TypedExprKind::Const(ConstVal::Int(n)) if n >= 0 => u64::try_from(n).ok(),
                _ => None,
            },
            TypedExprKind::BlockExpr {
                value: Some(inner), ..
            } => Self::const_slice_expr_len(inner),
            TypedExprKind::Cast { expr: inner, .. } => Self::const_slice_expr_len(inner),
            _ => None,
        }
    }

    fn check_bitfield_const_overflow(
        &mut self,
        expr: &TypedExpr,
        fty: TypeId,
        width: u32,
        span: Span,
    ) {
        if width == 0 || width >= 128 {
            return;
        }
        let raw_opt = match expr.kind {
            TypedExprKind::Const(ConstVal::Int(n)) => Some(n),
            TypedExprKind::Const(ConstVal::Uint(u)) => i128::try_from(u).ok(),
            _ => None,
        };
        let Some(val) = raw_opt else {
            return;
        };
        let u = self.types.underlying_repr(fty);
        let in_range = if self.types.is_bool(u) {
            val == 0 || val == 1
        } else if let Some((_, signed)) = self.types.int_info(u) {
            if signed {
                let min = -(1i128 << (width - 1));
                let max = (1i128 << (width - 1)) - 1;
                val >= min && val <= max
            } else {
                let max = (1i128 << width) - 1;
                val >= 0 && val <= max
            }
        } else {
            true
        };
        if !in_range {
            self.err(
                span,
                format!("constant `{val}` overflows {width}-bit field"),
            );
        }
    }

    fn lift_opt_struct_init(
        &mut self,
        fields: Vec<MemberInit>,
        target_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        let out_ty = self.types.make_optional(target_ty);
        let res_lid = self.alloc_local(String::from("__opt_init_res"), out_ty, false);
        let val_lid = self.alloc_local(String::from("__opt_init_val"), target_ty, false);
        let exit_lbl = self.alloc_label();
        let val_ref = TypedExpr {
            kind: TypedExprKind::Local(val_lid),
            ty: target_ty,
            span,
        };
        let res_ref = TypedExpr {
            kind: TypedExprKind::Local(res_lid),
            ty: out_ty,
            span,
        };
        let mut inner = Vec::new();
        for (off, bf, fty, ce, _) in fields {
            let fspan = ce.span;
            let rhs = if self.types.is_optional(ce.ty) && !self.types.is_optional(fty) {
                let ce_ty = ce.ty;
                let inner_ce_ty = self.types.unwrap_optional(ce_ty);
                let tmp_lid = self.alloc_local(String::from("__opt_fld"), ce_ty, false);
                let tmp_ref = TypedExpr {
                    kind: TypedExprKind::Local(tmp_lid),
                    ty: ce_ty,
                    span: fspan,
                };
                let fault_lid = self.alloc_local(String::from("__opt_fld_f"), TypeId::FAULT, false);
                let fault_ref = TypedExpr {
                    kind: TypedExprKind::Local(fault_lid),
                    ty: TypeId::FAULT,
                    span: fspan,
                };
                inner.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: tmp_lid,
                        init: Some(ce),
                        zero_init: false,
                    },
                    span: fspan,
                });
                inner.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: fault_lid,
                        init: Some(TypedExpr {
                            kind: TypedExprKind::OptionalFault(Box::new(tmp_ref.clone())),
                            ty: TypeId::FAULT,
                            span: fspan,
                        }),
                        zero_init: false,
                    },
                    span: fspan,
                });
                inner.push(TypedStmt {
                    kind: TypedStmtKind::If {
                        label_id: None,
                        cond: TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Ne,
                                lhs: Box::new(fault_ref.clone()),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Uint(0)),
                                    ty: TypeId::FAULT,
                                    span: fspan,
                                }),
                            },
                            ty: TypeId::BOOL,
                            span: fspan,
                        },
                        then_br: Box::new(TypedStmt {
                            kind: TypedStmtKind::Block(alloc::vec![
                                TypedStmt {
                                    kind: TypedStmtKind::Expr(TypedExpr {
                                        kind: TypedExprKind::Assign {
                                            lhs: Box::new(res_ref.clone()),
                                            rhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::OptionalErr(Box::new(
                                                    fault_ref
                                                )),
                                                ty: out_ty,
                                                span: fspan,
                                            }),
                                        },
                                        ty: out_ty,
                                        span: fspan,
                                    }),
                                    span: fspan,
                                },
                                TypedStmt {
                                    kind: TypedStmtKind::BreakCatch(exit_lbl),
                                    span: fspan,
                                },
                            ]),
                            span: fspan,
                        }),
                        else_br: None,
                    },
                    span: fspan,
                });
                let unwrapped = TypedExpr {
                    kind: TypedExprKind::OptionalVal(Box::new(tmp_ref)),
                    ty: inner_ce_ty,
                    span: fspan,
                };
                self.coerce_expr(unwrapped, fty)
            } else {
                self.coerce_expr(ce, fty)
            };
            let lhs = TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(val_ref.clone()),
                    offset: off,
                    bitfield: bf,
                    member: None,
                },
                ty: fty,
                span: fspan,
            };
            inner.push(TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                    ty: fty,
                    span: fspan,
                }),
                span: fspan,
            });
        }
        inner.push(TypedStmt {
            kind: TypedStmtKind::Expr(TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(res_ref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::OptionalOk(Box::new(val_ref)),
                        ty: out_ty,
                        span,
                    }),
                },
                ty: out_ty,
                span,
            }),
            span,
        });
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: res_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: val_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    TypedStmt {
                        kind: TypedStmtKind::If {
                            label_id: Some(exit_lbl),
                            cond: TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Bool(true)),
                                ty: TypeId::BOOL,
                                span,
                            },
                            then_br: Box::new(TypedStmt {
                                kind: TypedStmtKind::Block(inner),
                                span,
                            }),
                            else_br: None,
                        },
                        span,
                    },
                ],
                value: Some(Box::new(res_ref)),
            },
            ty: out_ty,
            span,
        }
    }

    fn lift_opt_seq_init(
        &mut self,
        elems: Vec<TypedExpr>,
        elem: TypeId,
        len: u64,
        target_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        let out_ty = self.types.make_optional(target_ty);
        let res_lid = self.alloc_local(String::from("__opt_seq_res"), out_ty, false);
        let val_lid = self.alloc_local(String::from("__opt_seq_val"), target_ty, false);
        let exit_lbl = self.alloc_label();
        let val_ref = TypedExpr {
            kind: TypedExprKind::Local(val_lid),
            ty: target_ty,
            span,
        };
        let res_ref = TypedExpr {
            kind: TypedExprKind::Local(res_lid),
            ty: out_ty,
            span,
        };
        let esz = self.types.size_of(elem);
        let pty = self.types.make_ptr(elem);
        let val_ptr_ty = self.types.make_ptr(target_ty);
        let mut inner = Vec::new();
        for (idx, ce) in elems.into_iter().enumerate() {
            let espan = ce.span;
            let rhs = if self.types.is_optional(ce.ty) && !self.types.is_optional(elem) {
                let ce_ty = ce.ty;
                let inner_ce_ty = self.types.unwrap_optional(ce_ty);
                let tmp_lid = self.alloc_local(String::from("__opt_el"), ce_ty, false);
                let tmp_ref = TypedExpr {
                    kind: TypedExprKind::Local(tmp_lid),
                    ty: ce_ty,
                    span: espan,
                };
                let fault_lid = self.alloc_local(String::from("__opt_el_f"), TypeId::FAULT, false);
                let fault_ref = TypedExpr {
                    kind: TypedExprKind::Local(fault_lid),
                    ty: TypeId::FAULT,
                    span: espan,
                };
                inner.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: tmp_lid,
                        init: Some(ce),
                        zero_init: false,
                    },
                    span: espan,
                });
                inner.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: fault_lid,
                        init: Some(TypedExpr {
                            kind: TypedExprKind::OptionalFault(Box::new(tmp_ref.clone())),
                            ty: TypeId::FAULT,
                            span: espan,
                        }),
                        zero_init: false,
                    },
                    span: espan,
                });
                inner.push(TypedStmt {
                    kind: TypedStmtKind::If {
                        label_id: None,
                        cond: TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Ne,
                                lhs: Box::new(fault_ref.clone()),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Uint(0)),
                                    ty: TypeId::FAULT,
                                    span: espan,
                                }),
                            },
                            ty: TypeId::BOOL,
                            span: espan,
                        },
                        then_br: Box::new(TypedStmt {
                            kind: TypedStmtKind::Block(alloc::vec![
                                TypedStmt {
                                    kind: TypedStmtKind::Expr(TypedExpr {
                                        kind: TypedExprKind::Assign {
                                            lhs: Box::new(res_ref.clone()),
                                            rhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::OptionalErr(Box::new(
                                                    fault_ref
                                                )),
                                                ty: out_ty,
                                                span: espan,
                                            }),
                                        },
                                        ty: out_ty,
                                        span: espan,
                                    }),
                                    span: espan,
                                },
                                TypedStmt {
                                    kind: TypedStmtKind::BreakCatch(exit_lbl),
                                    span: espan,
                                },
                            ]),
                            span: espan,
                        }),
                        else_br: None,
                    },
                    span: espan,
                });
                let unwrapped = TypedExpr {
                    kind: TypedExprKind::OptionalVal(Box::new(tmp_ref)),
                    ty: inner_ce_ty,
                    span: espan,
                };
                self.coerce_expr(unwrapped, elem)
            } else {
                self.coerce_expr(ce, elem)
            };
            let lhs = TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(TypedExpr {
                        kind: TypedExprKind::Cast {
                            expr: Box::new(TypedExpr {
                                kind: TypedExprKind::AddrOf(Box::new(val_ref.clone())),
                                ty: val_ptr_ty,
                                span: espan,
                            }),
                            from: val_ptr_ty,
                            to: pty,
                        },
                        ty: pty,
                        span: espan,
                    }),
                    index: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(idx as i128)),
                        ty: TypeId::ISZ,
                        span: espan,
                    }),
                    elem_size: esz,
                    bound: if len > 0 { Some(len) } else { None },
                },
                ty: elem,
                span: espan,
            };
            inner.push(TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                    ty: elem,
                    span: espan,
                }),
                span: espan,
            });
        }
        inner.push(TypedStmt {
            kind: TypedStmtKind::Expr(TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(res_ref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::OptionalOk(Box::new(val_ref)),
                        ty: out_ty,
                        span,
                    }),
                },
                ty: out_ty,
                span,
            }),
            span,
        });
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: res_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: val_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    TypedStmt {
                        kind: TypedStmtKind::If {
                            label_id: Some(exit_lbl),
                            cond: TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Bool(true)),
                                ty: TypeId::BOOL,
                                span,
                            },
                            then_br: Box::new(TypedStmt {
                                kind: TypedStmtKind::Block(inner),
                                span,
                            }),
                            else_br: None,
                        },
                        span,
                    },
                ],
                value: Some(Box::new(res_ref)),
            },
            ty: out_ty,
            span,
        }
    }

    /// The inferred-length `ty` with the length of the list `elems`: one
    /// past its largest index after designators and splats.
    pub(in crate::c3::sema) fn init_list_len_type(
        &mut self,
        ty: TypeId,
        elems: &[InitElem],
        span: Span,
    ) -> Option<TypeId> {
        if elems.iter().any(|e| e.is_splat) {
            return Some(ty);
        }
        let (elem, is_vec) = match self.types.get(ty).kind {
            TypeKind::Array { elem, len: 0 } => (elem, false),
            TypeKind::Vector { elem, len: 0 } => (elem, true),
            _ => return Some(ty),
        };
        let n = self.infer_init_elems_len(elems)?;
        let n = self.check_inferred_seq_len(n, is_vec, span);
        Some(if is_vec {
            self.types.make_vector(elem, n)
        } else {
            self.types.make_array(elem, n)
        })
    }

    pub(crate) fn check_init_list(
        &mut self,
        elems: &[InitElem],
        target_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        if self.types.is_optional(target_ty) {
            let inner_ty = self.types.unwrap_optional(target_ty);
            let inner_val = self.check_init_list(elems, inner_ty, span);
            let target_ty = self.inferred_len_type(target_ty, &inner_val, span);
            if self.types.is_optional(inner_val.ty) {
                return self.coerce_expr(inner_val, target_ty);
            }
            return TypedExpr {
                kind: TypedExprKind::OptionalOk(Box::new(inner_val)),
                ty: target_ty,
                span,
            };
        }
        let expanded = self.expand_vasplat_init_elems(elems);
        let elems = expanded.as_slice();
        let Some(target_ty) = self.init_list_len_type(target_ty, elems, span) else {
            return TypedExpr {
                kind: TypedExprKind::ArrayLit(Vec::new()),
                ty: target_ty,
                span,
            };
        };
        self.validate_init_list_designators(elems, target_ty);
        let base = self.types.unwrap_distinct(target_ty);
        if elems.iter().any(|e| e.is_splat) {
            // Positional sequence splat `{ ...vec3, scalar }` for vectors, arrays, slices,
            // or structs whose sole/inline field is a vector/array (e.g. `QuaternionNumber`).
            let is_seq_target = self.types.vector_info(base).is_some()
                || self.types.array_info(base).is_some()
                || self.types.slice_elem(base).is_some();
            if is_seq_target {
                return self.check_seq_splat_init(elems, base, target_ty, span);
            }
            if let TypeKind::Struct(ref s) = self.types.get(base).kind.clone()
                && elems.iter().all(|e| e.designator.is_none())
            {
                if let Some(first_f) = s.fields.first()
                    && (self.types.vector_info(first_f.ty).is_some()
                        || self.types.array_info(first_f.ty).is_some())
                    && (s.fields.len() == 1 || first_f.is_inline)
                {
                    let inner_init = self.check_seq_splat_init(elems, first_f.ty, first_f.ty, span);
                    return TypedExpr {
                        kind: TypedExprKind::StructLit {
                            fields: alloc::vec![FieldInit::new(
                                first_f.offset,
                                first_f.bitfield,
                                inner_init
                            )],
                        },
                        ty: target_ty,
                        span,
                    };
                }
                if let Some(res) =
                    self.try_check_struct_pos_splat_init(elems, &s.fields, base, target_ty, span)
                {
                    return res;
                }
            }
            let lid = self.alloc_local(String::from("__c3_splat_init"), target_ty, false);
            let mut stmts = alloc::vec![TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: lid,
                    init: None,
                    zero_init: true,
                },
                span,
            }];
            let base_lval = TypedExpr {
                kind: TypedExprKind::Local(lid),
                ty: target_ty,
                span,
            };
            for el in elems {
                if el.is_splat {
                    let sv = self.check_expr(&el.value, Some(target_ty));
                    if sv.ty != target_ty
                        && self.types.unwrap_distinct(sv.ty) != base
                        && let Some(off) = self.types.inline_substruct_offset(base, sv.ty)
                    {
                        let sv_ty = sv.ty;
                        let lhs = TypedExpr {
                            kind: TypedExprKind::Field {
                                base: Box::new(base_lval.clone()),
                                offset: off,
                                bitfield: None,
                                member: None,
                            },
                            ty: sv_ty,
                            span: el.span,
                        };
                        stmts.push(TypedStmt {
                            kind: TypedStmtKind::Expr(TypedExpr {
                                kind: TypedExprKind::Assign {
                                    lhs: Box::new(lhs),
                                    rhs: Box::new(sv),
                                },
                                ty: sv_ty,
                                span: el.span,
                            }),
                            span: el.span,
                        });
                    } else {
                        let sv = self.coerce_expr(sv, target_ty);
                        stmts.push(TypedStmt {
                            kind: TypedStmtKind::Expr(TypedExpr {
                                kind: TypedExprKind::Assign {
                                    lhs: Box::new(base_lval.clone()),
                                    rhs: Box::new(sv),
                                },
                                ty: target_ty,
                                span: el.span,
                            }),
                            span: el.span,
                        });
                    }
                } else if let Some(ref des) = el.designator {
                    for (off, fty, bf, _) in self.resolve_designator_paths(base, des) {
                        let ce = self.check_expr(&el.value, Some(fty));
                        let coerced = self.coerce_expr(ce, fty);
                        let lhs = TypedExpr {
                            kind: TypedExprKind::Field {
                                base: Box::new(base_lval.clone()),
                                offset: off,
                                bitfield: bf,
                                member: None,
                            },
                            ty: fty,
                            span: el.span,
                        };
                        stmts.push(TypedStmt {
                            kind: TypedStmtKind::Expr(TypedExpr {
                                kind: TypedExprKind::Assign {
                                    lhs: Box::new(lhs),
                                    rhs: Box::new(coerced),
                                },
                                ty: fty,
                                span: el.span,
                            }),
                            span: el.span,
                        });
                    }
                }
            }
            return TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts,
                    value: Some(Box::new(base_lval)),
                },
                ty: target_ty,
                span,
            };
        }
        match self.types.get(base).kind.clone() {
            TypeKind::Struct(s) => {
                if !s.is_union
                    && !elems.is_empty()
                    && elems.iter().all(|e| e.designator.is_none() && !e.is_splat)
                {
                    let needed = self
                        .struct_direct_members
                        .get(&base)
                        .map_or(s.fields.len(), Vec::len);
                    if elems.len() < needed {
                        self.err(
                            elems.last().map_or(span, |e| e.span),
                            "Too few elements in initializer, there should be elements after this one.",
                        );
                    }
                }
                let mut raw_fields = Vec::new();
                let mut has_opt = false;
                let mut next_idx = 0usize;
                for el in elems {
                    if let Some(ref des) = el.designator {
                        let targets = self.resolve_designator_paths(base, des);
                        if targets.is_empty() {
                            self.err(el.span, "invalid field designator");
                        } else {
                            for (off, fty, bf, picks) in targets {
                                let ce = self.check_expr(&el.value, Some(fty));
                                if let Some(binfo) = bf {
                                    self.check_bitfield_const_overflow(
                                        &ce,
                                        fty,
                                        binfo.bit_width,
                                        el.span,
                                    );
                                }
                                if self.types.is_optional(ce.ty) && !self.types.is_optional(fty) {
                                    has_opt = true;
                                }
                                raw_fields.push((off, bf, fty, ce, picks));
                            }
                        }
                    } else {
                        let f = s.fields.get(next_idx);
                        next_idx += 1;
                        if let Some(f) = f {
                            let ce = self.check_expr(&el.value, Some(f.ty));
                            if let Some(binfo) = f.bitfield {
                                self.check_bitfield_const_overflow(
                                    &ce,
                                    f.ty,
                                    binfo.bit_width,
                                    el.span,
                                );
                            }
                            if self.types.is_optional(ce.ty) && !self.types.is_optional(f.ty) {
                                has_opt = true;
                            }
                            let mut picks = Vec::new();
                            self.union_picks(base, &f.name, 0, true, &mut picks);
                            raw_fields.push((f.offset, f.bitfield, f.ty, ce, picks));
                        }
                    }
                }
                if has_opt {
                    return self.lift_opt_struct_init(raw_fields, target_ty, span);
                }
                let fields = raw_fields
                    .into_iter()
                    .map(|(off, bf, fty, ce, picks)| FieldInit {
                        unions: picks.into(),
                        ..FieldInit::new(off, bf, self.coerce_expr(ce, fty))
                    })
                    .collect();
                TypedExpr {
                    kind: TypedExprKind::StructLit { fields },
                    ty: target_ty,
                    span,
                }
            }
            TypeKind::Bitstruct(b) => {
                if !elems.is_empty()
                    && elems.iter().all(|e| e.designator.is_none() && !e.is_splat)
                    && elems.len() < b.fields.len()
                {
                    self.err(
                        elems.last().map_or(span, |e| e.span),
                        "Too few elements in initializer, there should be elements after this one.",
                    );
                }
                let mut fields = Vec::new();
                let mut next_idx = 0usize;
                for el in elems {
                    let fl = match &el.designator {
                        Some(Designator::Field(fname)) => {
                            if let Some((_, fty, lo, w)) = b.fields.iter().find(|f| &f.0 == fname) {
                                Some((*fty, *lo, *w))
                            } else {
                                self.err(el.span, format!("unknown bitstruct field `{fname}`"));
                                None
                            }
                        }
                        Some(Designator::FieldEval(fe)) => {
                            if let Some(fname) = self.eval_const_str_name(fe) {
                                if let Some((_, fty, lo, w)) =
                                    b.fields.iter().find(|f| f.0 == fname)
                                {
                                    Some((*fty, *lo, *w))
                                } else {
                                    self.err(el.span, format!("unknown bitstruct field `{fname}`"));
                                    None
                                }
                            } else {
                                self.err(
                                    fe.span,
                                    "`$eval` designator must be a compile-time string",
                                );
                                None
                            }
                        }
                        None => {
                            let f = b.fields.get(next_idx);
                            next_idx += 1;
                            f.map(|(_, fty, lo, w)| (*fty, *lo, *w))
                        }
                        _ => None,
                    };
                    if let Some((fty, lo, w)) = fl {
                        let ce = self.check_expr(&el.value, Some(fty));
                        self.check_bitfield_const_overflow(&ce, fty, w, el.span);
                        let coerced = self.coerce_expr(ce, fty);
                        let bf = crate::c3::types::BitFieldInfo {
                            backing: b.backing,
                            bit_lo: lo,
                            bit_width: w,
                            is_bigendian: b.is_bigendian,
                        };
                        fields.push(FieldInit::new(0, Some(bf), coerced));
                    }
                }
                TypedExpr {
                    kind: TypedExprKind::StructLit { fields },
                    ty: target_ty,
                    span,
                }
            }
            TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } => {
                if elems.iter().any(|e| e.designator.is_some()) {
                    self.check_designated_seq_init(elems, base, elem, len, target_ty, span)
                } else {
                    if !elems.is_empty() && len > 0 && (elems.len() as u64) != len {
                        self.err(
                            elems[0].span,
                            format!(
                                "Too {} ({}) elements in initializer, expected {len}.",
                                if (elems.len() as u64) > len {
                                    "many"
                                } else {
                                    "few"
                                },
                                elems.len()
                            ),
                        );
                    }
                    let mut raw_vals = Vec::with_capacity(elems.len());
                    let mut has_opt = false;
                    for el in elems {
                        let ce = self.check_expr(&el.value, Some(elem));
                        if self.types.is_optional(ce.ty) && !self.types.is_optional(elem) {
                            has_opt = true;
                        }
                        raw_vals.push(ce);
                    }
                    if has_opt {
                        return self.lift_opt_seq_init(raw_vals, elem, len, target_ty, span);
                    }
                    let vals = raw_vals
                        .into_iter()
                        .map(|ce| self.coerce_expr(ce, elem))
                        .collect();
                    TypedExpr {
                        kind: TypedExprKind::ArrayLit(vals),
                        ty: target_ty,
                        span,
                    }
                }
            }
            TypeKind::Slice(elem) => {
                if elems.is_empty() {
                    let pty = self.types.make_ptr(elem);
                    return TypedExpr {
                        kind: TypedExprKind::SliceMake {
                            ptr: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Null),
                                ty: pty,
                                span,
                            }),
                            len: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Uint(0)),
                                ty: TypeId::USZ,
                                span,
                            }),
                        },
                        ty: target_ty,
                        span,
                    };
                }
                let Some(len) = self.infer_init_elems_len(elems) else {
                    return self.check_init_list(&[], target_ty, span);
                };
                let arr_ty = self.types.make_array(elem, len);
                let arr_lit = self.check_init_list(elems, arr_ty, span);
                if self.types.is_optional(arr_lit.ty) {
                    return self.lift_one_opt(arr_lit, span, |this, inner_arr| {
                        let (init, arr_ref) =
                            this.alloc_temp_storage("__slice_lit", arr_ty, inner_arr, true, span);
                        let pty = this.types.make_ptr(elem);
                        let slice_expr = TypedExpr {
                            kind: TypedExprKind::SliceMake {
                                ptr: Box::new(TypedExpr {
                                    kind: TypedExprKind::AddrOf(Box::new(arr_ref)),
                                    ty: pty,
                                    span,
                                }),
                                len: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Uint(u128::from(len))),
                                    ty: TypeId::USZ,
                                    span,
                                }),
                            },
                            ty: target_ty,
                            span,
                        };
                        TypedExpr {
                            kind: TypedExprKind::BlockExpr {
                                stmts: alloc::vec![init],
                                value: Some(Box::new(slice_expr)),
                            },
                            ty: target_ty,
                            span,
                        }
                    });
                }
                if let Some(slice) = self.const_slice_literal(&arr_lit, len, target_ty) {
                    return slice;
                }
                let (init, arr_ref) =
                    self.alloc_temp_storage("__slice_lit", arr_ty, arr_lit, true, span);
                let pty = self.types.make_ptr(elem);
                let slice_expr = TypedExpr {
                    kind: TypedExprKind::SliceMake {
                        ptr: Box::new(TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(arr_ref)),
                            ty: pty,
                            span,
                        }),
                        len: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Uint(u128::from(len))),
                            ty: TypeId::USZ,
                            span,
                        }),
                    },
                    ty: target_ty,
                    span,
                };
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![init],
                        value: Some(Box::new(slice_expr)),
                    },
                    ty: target_ty,
                    span,
                }
            }
            _ => {
                if let Some(first) = elems.first() {
                    let ce = self.check_expr(&first.value, Some(target_ty));
                    self.coerce_expr(ce, target_ty)
                } else {
                    TypedExpr {
                        kind: TypedExprKind::Const(self.zero_const(target_ty)),
                        ty: target_ty,
                        span,
                    }
                }
            }
        }
    }

    pub(super) fn check_vector_lit(
        &mut self,
        elems: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let expected_elem = expected.and_then(|t| self.types.array_info(t).map(|(e, _)| e));
        let mut vals = Vec::new();
        let mut elem_ty = expected_elem.unwrap_or(TypeId::INT);
        for (i, e) in elems.iter().enumerate() {
            let ce = self.check_expr(e, if i == 0 { expected_elem } else { Some(elem_ty) });
            if i == 0 && expected_elem.is_none() {
                elem_ty = ce.ty;
            }
            vals.push(self.coerce_expr(ce, elem_ty));
        }
        let vty = self.types.make_vector(elem_ty, vals.len().max(1) as u64);
        TypedExpr {
            kind: TypedExprKind::ArrayLit(vals),
            ty: vty,
            span,
        }
    }

    pub(crate) fn materialize_const_val(
        &mut self,
        cv: ConstVal,
        explicit_ty: Option<TypeId>,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        if let Some(t) = explicit_ty.filter(|&t| self.types.is_optional(t))
            && !matches!(cv, ConstVal::Fault(_))
        {
            let inner = self.types.unwrap_optional(t);
            let value = self.materialize_const_val(cv, Some(inner), Some(inner), span);
            return TypedExpr {
                kind: TypedExprKind::OptionalOk(Box::new(value)),
                ty: t,
                span,
            };
        }
        match cv {
            ConstVal::String(bytes) => {
                if let Some(pt) = explicit_ty.or(expected).filter(|&t| {
                    matches!(
                        self.types.get(self.types.unwrap_distinct(t)).kind,
                        TypeKind::Ptr(e) if e == TypeId::CHAR
                    )
                }) {
                    return TypedExpr {
                        kind: TypedExprKind::CStringLit(bytes),
                        ty: pt,
                        span,
                    };
                }
                let sty = explicit_ty
                    .filter(|&t| {
                        t != TypeId::STRING && self.types.unwrap_distinct(t) == TypeId::STRING
                    })
                    .or_else(|| {
                        expected.filter(|&t| {
                            t != TypeId::STRING && self.types.unwrap_distinct(t) == TypeId::STRING
                        })
                    })
                    .or_else(|| self.lookup_type_in_scope("String"))
                    .unwrap_or(TypeId::STRING);
                TypedExpr {
                    kind: TypedExprKind::StringLit(bytes),
                    ty: sty,
                    span,
                }
            }
            ConstVal::Bytes(bytes) => {
                let arr_ty = explicit_ty
                    .or_else(|| {
                        expected.filter(|&t| {
                            !self.types.is_slice(t)
                                && !self.types.is_ptr(t)
                                && t != TypeId::ANY
                                && !self.types.is_interface(t)
                        })
                    })
                    .filter(|&t| self.types.size_of(t) as usize == bytes.len())
                    .unwrap_or_else(|| self.types.make_array(TypeId::CHAR, bytes.len() as u64));
                if let v @ ConstVal::Int(_) | v @ ConstVal::Uint(_) =
                    self.bytes_as_backing(ConstVal::Bytes(bytes.clone()), arr_ty)
                {
                    let kind = TypedExprKind::Const(v);
                    return TypedExpr {
                        kind,
                        ty: arr_ty,
                        span,
                    };
                }
                if self.types.is_aggregate(arr_ty)
                    && !self.types.is_slice(arr_ty)
                    && !self.types.is_int128(arr_ty)
                {
                    let gid = self.alloc_static_const_global(
                        arr_ty,
                        crate::c3::hir::GlobalInit::Bytes(bytes),
                    );
                    return TypedExpr {
                        kind: TypedExprKind::Global(gid),
                        ty: arr_ty,
                        span,
                    };
                }
                TypedExpr {
                    kind: TypedExprKind::BytesLit(bytes),
                    ty: arr_ty,
                    span,
                }
            }
            ConstVal::Fn(fid_raw) => {
                let mut e = self.fn_ref_expr(FnId(fid_raw), span);
                if let Some(et) = explicit_ty
                    && matches!(self.types.get(et).kind, TypeKind::Distinct { .. })
                {
                    e.ty = et;
                }
                e
            }
            ConstVal::GlobalAddr { gid, offset: 0 } => {
                let pty = explicit_ty
                    .unwrap_or_else(|| self.types.make_ptr(self.globals[gid as usize].ty));
                TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::GlobalAddr { gid, offset: 0 }),
                    ty: pty,
                    span,
                }
            }
            ConstVal::GlobalValue { gid, offset: 0, ty } => TypedExpr {
                kind: TypedExprKind::Global(GlobalId(gid)),
                ty: explicit_ty.unwrap_or(ty),
                span,
            },
            v @ ConstVal::GlobalValue { ty, .. } => TypedExpr {
                kind: TypedExprKind::Const(v),
                ty: explicit_ty.unwrap_or(ty),
                span,
            },
            ConstVal::List(items) => {
                self.materialize_const_list(items, explicit_ty, expected, span)
            }
            other => {
                let ty = explicit_ty.unwrap_or_else(|| self.const_default_type(&other));
                TypedExpr {
                    kind: TypedExprKind::Const(other),
                    ty,
                    span,
                }
            }
        }
    }

    pub(crate) fn materialize_const_list(
        &mut self,
        items: Vec<ConstVal>,
        explicit_ty: Option<TypeId>,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let target_opt = explicit_ty.or(expected);
        if items
            .iter()
            .any(|item| matches!(item, ConstVal::Member { .. }))
        {
            self.err(
                span,
                "Reflection references cannot initialize a run-time list.",
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Null),
                ty: target_opt.unwrap_or(TypeId::CT_UNTYPED_LIST),
                span,
            };
        }
        if let Some(exp) = target_opt {
            let exp_inner = self.types.unwrap_optional(exp);
            let ut = self.types.unwrap_distinct(exp_inner);
            let item_explicit_from_parent = explicit_ty.is_some();
            let built: Option<TypedExpr> = if let TypeKind::Bitstruct(b) =
                self.types.get(ut).kind.clone()
            {
                let mut fields = Vec::new();
                for (idx, item) in items.iter().cloned().enumerate() {
                    if let Some((_, fty, lo, w)) = b.fields.get(idx) {
                        let ce = self.materialize_const_val(item, None, Some(*fty), span);
                        let coerced = self.coerce_expr(ce, *fty);
                        let bf = crate::c3::types::BitFieldInfo {
                            backing: b.backing,
                            bit_lo: *lo,
                            bit_width: *w,
                            is_bigendian: b.is_bigendian,
                        };
                        fields.push(FieldInit::new(0, Some(bf), coerced));
                    }
                }
                Some(TypedExpr {
                    kind: TypedExprKind::StructLit { fields },
                    ty: ut,
                    span,
                })
            } else if let Some((elem_ty, arr_len)) = self
                .types
                .array_info(ut)
                .or_else(|| self.types.vector_info(ut))
            {
                if !items.is_empty() && arr_len > 0 && (items.len() as u64) != arr_len {
                    self.err(
                        span,
                        format!(
                            "Too {} ({}) elements in initializer, expected {arr_len}.",
                            if (items.len() as u64) > arr_len {
                                "many"
                            } else {
                                "few"
                            },
                            items.len()
                        ),
                    );
                }
                let item_exp = item_explicit_from_parent.then_some(elem_ty);
                let mut elems = Vec::with_capacity(items.len().max(arr_len as usize));
                for item in &items {
                    let e = self.materialize_const_val(item.clone(), item_exp, Some(elem_ty), span);
                    elems.push(self.coerce_expr(e, elem_ty));
                }
                if arr_len > 0 && (elems.len() as u64) < arr_len {
                    let zero_cv = self.ct_zero_elem(elem_ty);
                    while (elems.len() as u64) < arr_len {
                        let e = self.materialize_const_val(
                            zero_cv.clone(),
                            item_exp,
                            Some(elem_ty),
                            span,
                        );
                        elems.push(self.coerce_expr(e, elem_ty));
                    }
                }
                let actual_ty = if self.types.is_vector(ut) {
                    self.types.make_vector(elem_ty, elems.len() as u64)
                } else {
                    self.types.make_array(elem_ty, elems.len() as u64)
                };
                Some(TypedExpr {
                    kind: TypedExprKind::ArrayLit(elems),
                    ty: actual_ty,
                    span,
                })
            } else if let Some(elem_ty) = self.types.slice_elem(ut) {
                let gid = self.alloc_const_slice_backing(&items, elem_ty, span);
                Some(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::GlobalSlice {
                        gid: gid.0,
                        len: items.len() as u64,
                    }),
                    ty: ut,
                    span,
                })
            } else if let TypeKind::Struct(s) = self.types.get(ut).kind.clone() {
                let mut flat_items = Vec::with_capacity(s.fields.len());
                if let Some(dm) = self.struct_direct_members.get(&ut).cloned()
                    && items.len() == dm.len()
                {
                    for (item, m) in items.iter().cloned().zip(dm.iter()) {
                        if m.is_anonymous
                            && let ConstVal::List(sub) = item
                        {
                            flat_items.extend(sub);
                        } else {
                            flat_items.push(item);
                        }
                    }
                } else {
                    flat_items = items.clone();
                }
                let mut fields = Vec::new();
                for (idx, item) in flat_items.into_iter().enumerate() {
                    if let Some(f) = s.fields.get(idx) {
                        let ce = self.materialize_const_val(item, None, Some(f.ty), span);
                        let coerced = self.coerce_expr(ce, f.ty);
                        fields.push(FieldInit::new(f.offset, f.bitfield, coerced));
                    }
                }
                Some(TypedExpr {
                    kind: TypedExprKind::StructLit { fields },
                    ty: ut,
                    span,
                })
            } else if let Some(elem_ty) = self.types.ptr_elem(ut)
                && elem_ty != TypeId::VOID
            {
                let mut elems = Vec::with_capacity(items.len());
                for item in &items {
                    let e = self.materialize_const_val(item.clone(), None, Some(elem_ty), span);
                    elems.push(self.coerce_expr(e, elem_ty));
                }
                let arr_ty = self.types.make_array(elem_ty, elems.len() as u64);
                let arr = TypedExpr {
                    kind: TypedExprKind::ArrayLit(elems),
                    ty: arr_ty,
                    span,
                };
                let (init_stmt, storage_ref) =
                    self.alloc_temp_storage("__c3_ct_ptr", arr_ty, arr, false, span);
                let pty = self.types.make_ptr(elem_ty);
                Some(TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![init_stmt],
                        value: Some(Box::new(TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(storage_ref)),
                            ty: pty,
                            span,
                        })),
                    },
                    ty: pty,
                    span,
                })
            } else {
                None
            };
            if let Some(mut res) = built {
                if exp_inner != res.ty && !self.is_inferred_len(exp_inner) {
                    let from = res.ty;
                    res = TypedExpr {
                        kind: TypedExprKind::Cast {
                            expr: Box::new(res),
                            from,
                            to: exp_inner,
                        },
                        ty: exp_inner,
                        span,
                    };
                }
                if let Some(expected_final) = expected.filter(|&t| !self.is_inferred_len(t)) {
                    return self.coerce_expr(res, expected_final);
                }
                return res;
            }
        }
        if let Some(first) = items.first() {
            let mut elem_ty = self.const_default_type(first);
            for item in &items[1..] {
                let it_ty = self.const_default_type(item);
                if it_ty != elem_ty
                    && (self.types.is_int(elem_ty) || self.types.is_float(elem_ty))
                    && (self.types.is_int(it_ty) || self.types.is_float(it_ty))
                {
                    elem_ty = self.common_arith_type(elem_ty, it_ty);
                }
            }
            let mut elems = Vec::with_capacity(items.len());
            for item in items {
                let e = self.materialize_const_val(item, None, Some(elem_ty), span);
                elems.push(self.coerce_expr(e, elem_ty));
            }
            let arr_ty = self.types.make_array(elem_ty, elems.len() as u64);
            TypedExpr {
                kind: TypedExprKind::ArrayLit(elems),
                ty: arr_ty,
                span,
            }
        } else {
            let empty_ty = self.types.make_slice(TypeId::VOID);
            TypedExpr {
                kind: TypedExprKind::SliceMake {
                    ptr: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Null),
                        ty: TypeId::VOID_PTR,
                        span,
                    }),
                    len: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(0)),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: empty_ty,
                span,
            }
        }
    }

    fn check_designated_seq_init(
        &mut self,
        elems: &[InitElem],
        base: TypeId,
        elem: TypeId,
        len: u64,
        target_ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        let esz = self.types.size_of(elem);
        let mut raw_fields = Vec::new();
        let mut has_opt = false;
        let mut idx = 0u64;
        for el in elems {
            match &el.designator {
                Some(Designator::IndexRange(first, _)) | Some(Designator::Index(first)) => {
                    let Some(lo) = self.designator_index(first) else {
                        continue;
                    };
                    let hi = if let Some(Designator::IndexRange(_, last)) = &el.designator {
                        let Some(hi) = self.designator_index(last) else {
                            continue;
                        };
                        hi
                    } else {
                        lo
                    };
                    if hi < lo || hi >= len {
                        self.err(
                            el.span,
                            format!(
                                "array designator range `{lo}..{hi}` out of bounds for length {len}"
                            ),
                        );
                        continue;
                    }
                    for i in lo..=hi {
                        let ce = self.check_expr(&el.value, Some(elem));
                        if self.types.is_optional(ce.ty) && !self.types.is_optional(elem) {
                            has_opt = true;
                        }
                        if let Some(off) = i.checked_mul(esz) {
                            raw_fields.push((off, None, elem, ce, Vec::new()));
                        }
                    }
                    idx = hi + 1;
                }
                Some(des) => {
                    for (off, fty, bf, picks) in self.resolve_designator_paths(base, des) {
                        let ce = self.check_expr(&el.value, Some(fty));
                        if self.types.is_optional(ce.ty) && !self.types.is_optional(fty) {
                            has_opt = true;
                        }
                        raw_fields.push((off, bf, fty, ce, picks));
                    }
                }
                None => {
                    if idx < len {
                        let ce = self.check_expr(&el.value, Some(elem));
                        if self.types.is_optional(ce.ty) && !self.types.is_optional(elem) {
                            has_opt = true;
                        }
                        raw_fields.push((idx * esz, None, elem, ce, Vec::new()));
                        idx += 1;
                    } else {
                        self.err(
                            el.span,
                            format!("Too many elements in initializer, expected {len}."),
                        );
                    }
                }
            }
        }
        if has_opt {
            return self.lift_opt_struct_init(raw_fields, target_ty, span);
        }
        let fields = raw_fields
            .into_iter()
            .map(|(off, bf, fty, ce, picks)| FieldInit {
                unions: picks.into(),
                ..FieldInit::new(off, bf, self.coerce_expr(ce, fty))
            })
            .collect();
        TypedExpr {
            kind: TypedExprKind::StructLit { fields },
            ty: target_ty,
            span,
        }
    }
}
