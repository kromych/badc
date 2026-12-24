//! Variadic argument ranges and splat expansion.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    Analyzer, CallArg, ConstVal, Expr, ExprKind, InitElem, IntSuffix, Span, TypeId, TypeKind,
    TypedExpr, TypedExprKind, TypedStmt, TypedStmtKind,
};

impl Analyzer {
    /// The indices of the variadic macro arguments `range` selects, all of
    /// them for no range; an invalid range is reported and selects none.
    pub(crate) fn vasplat_range_indices(
        &mut self,
        range: Option<&crate::c3::ast::VasplatRange>,
        span: Span,
    ) -> core::ops::Range<usize> {
        self.vaarg_range(range).unwrap_or_else(|msg| {
            self.err(span, msg);
            0..0
        })
    }

    /// The indices `range` selects, checked as c3c checks them.
    pub(crate) fn vaarg_range(
        &mut self,
        range: Option<&crate::c3::ast::VasplatRange>,
    ) -> Result<core::ops::Range<usize>, String> {
        let Some(count) = self.macro_va_frames.last().map(|f| f.args.len()) else {
            return Err(String::from(
                "'$vaarg' can only be used inside of a macro with untyped vaargs.",
            ));
        };
        let Some(r) = range else {
            return Ok(0..count);
        };
        let start = match r.start.as_deref() {
            None => 0,
            Some(e) => match self.vaarg_bound(e)? {
                v if v > count => {
                    return Err(format!(
                        "Start index exceeds the number of parameters ({count})."
                    ));
                }
                v if r.start_from_end => count - v,
                v => v,
            },
        };
        let Some(e) = r.end.as_deref() else {
            return Ok(start..count);
        };
        let mut end = self.vaarg_bound(e)?;
        if r.end_from_end {
            if end > count {
                return Err(format!(
                    "End index exceeds the number of parameters ({count})."
                ));
            }
            end = count - end;
        }
        let end = if r.is_len {
            start.saturating_add(end)
        } else {
            end.saturating_add(1)
        };
        if end > count {
            return Err(String::from(
                "End index would exceed the number of parameters.",
            ));
        }
        if end < start {
            return Err(String::from("The end index is before the start index."));
        }
        Ok(start..end)
    }

    /// A bound of a `$vaarg` range: a constant integer, not negative.
    fn vaarg_bound(&mut self, e: &Expr) -> Result<usize, String> {
        match self.eval_const_int(e) {
            None => Err(String::from("Expected a constant integer.")),
            Some(v) if v < 0 => Err(String::from("Expected a positive integer.")),
            Some(v) => Ok(usize::try_from(v).unwrap_or(usize::MAX)),
        }
    }

    pub(super) fn expand_vasplat_args(&mut self, args: &[CallArg]) -> Vec<CallArg> {
        let needs_work = args.iter().any(|a| {
            a.name_expr.is_some()
                || matches!(a.value.kind, ExprKind::CtVasplat(_))
                || (a.is_splat
                    && a.name.is_none()
                    && (matches!(a.value.kind, ExprKind::InitList(_))
                        || matches!(&a.value.kind, ExprKind::Ident(n) if n.starts_with('$'))))
        });
        if !needs_work {
            return args.to_vec();
        }
        let mut out = Vec::with_capacity(args.len());
        for a in args {
            let mut resolved_name = a.name.clone();
            if resolved_name.is_none()
                && let Some(ref ne) = a.name_expr
            {
                if let Some(s) = self.eval_const_str_name(ne) {
                    resolved_name = Some(s);
                } else {
                    self.err(
                        ne.span,
                        "`$eval` argument name must be a compile-time string",
                    );
                }
            }
            if let ExprKind::CtVasplat(ref range) = a.value.kind {
                for idx in self.vasplat_range_indices(range.as_ref(), a.span) {
                    out.push(CallArg {
                        name: None,
                        name_expr: None,
                        value: Expr {
                            kind: ExprKind::CtVaarg(Box::new(Expr {
                                kind: ExprKind::IntLit(idx as u128, IntSuffix::None),
                                span: a.span,
                            })),
                            span: a.span,
                        },
                        is_splat: false,
                        span: a.span,
                        text: String::new(),
                    });
                }
            } else if a.is_splat && resolved_name.is_none() {
                if let ExprKind::InitList(ref elems) = a.value.kind {
                    for el in elems {
                        out.push(CallArg {
                            name: None,
                            name_expr: None,
                            value: el.value.clone(),
                            is_splat: false,
                            span: el.span,
                            text: String::new(),
                        });
                    }
                    continue;
                }
                if let ExprKind::Ident(ref n) = a.value.kind
                    && n.starts_with('$')
                    && let Some(ConstVal::List(ref items)) = self.ct_var_env.get(n).cloned()
                {
                    let len = items.len();
                    for i in 0..len {
                        out.push(CallArg {
                            name: None,
                            name_expr: None,
                            value: Expr {
                                kind: ExprKind::Index {
                                    base: Box::new(a.value.clone()),
                                    index: Box::new(Expr {
                                        kind: ExprKind::IntLit(i as u128, IntSuffix::None),
                                        span: a.span,
                                    }),
                                    from_end: false,
                                },
                                span: a.span,
                            },
                            is_splat: false,
                            span: a.span,
                            text: String::new(),
                        });
                    }
                    continue;
                }
                let mut copy = a.clone();
                copy.name = resolved_name;
                copy.name_expr = None;
                out.push(copy);
            } else {
                let mut copy = a.clone();
                copy.name = resolved_name;
                copy.name_expr = None;
                out.push(copy);
            }
        }
        out
    }

    pub(super) fn try_expand_runtime_splat(
        &mut self,
        a: &CallArg,
        setup: &mut Vec<TypedStmt>,
    ) -> Option<Vec<TypedExpr>> {
        let sv = self.check_expr(&a.value, None);
        let sv_ty = sv.ty;
        let ut = self.types.unwrap_distinct(sv_ty);
        if let Some((elem_ty, n)) = self
            .types
            .array_info(ut)
            .or_else(|| self.types.vector_info(ut))
        {
            let tmp_lid = self.alloc_local(String::from("__c3_splat_arg"), sv_ty, false);
            setup.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: tmp_lid,
                    init: Some(sv),
                    zero_init: false,
                },
                span: a.span,
            });
            let base_ptr = TypedExpr {
                kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                    kind: TypedExprKind::Local(tmp_lid),
                    ty: sv_ty,
                    span: a.span,
                })),
                ty: self.types.make_ptr(elem_ty),
                span: a.span,
            };
            let esz = self.types.size_of(elem_ty);
            let mut out = Vec::with_capacity(n as usize);
            for lane in 0..n {
                out.push(TypedExpr {
                    kind: TypedExprKind::Index {
                        base: Box::new(base_ptr.clone()),
                        index: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(i128::from(lane))),
                            ty: TypeId::ISZ,
                            span: a.span,
                        }),
                        elem_size: esz,
                        bound: Some(n),
                    },
                    ty: elem_ty,
                    span: a.span,
                });
            }
            return Some(out);
        }
        if let TypeKind::Struct(sl) = self.types.get(ut).kind.clone()
            && !sl.is_union
        {
            let tmp_lid = self.alloc_local(String::from("__c3_splat_st"), sv_ty, false);
            setup.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: tmp_lid,
                    init: Some(sv),
                    zero_init: false,
                },
                span: a.span,
            });
            let mut out = Vec::with_capacity(sl.fields.len());
            for f in &sl.fields {
                out.push(TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(TypedExpr {
                            kind: TypedExprKind::Local(tmp_lid),
                            ty: sv_ty,
                            span: a.span,
                        }),
                        offset: f.offset,
                        bitfield: f.bitfield,
                        member: None,
                    },
                    ty: f.ty,
                    span: a.span,
                });
            }
            return Some(out);
        }
        if let Some(elem_ty) = self.types.slice_elem(ut) {
            let const_len = match &sv.kind {
                TypedExprKind::SliceMake { len, .. } => match len.kind {
                    TypedExprKind::Const(ConstVal::Uint(n)) => Some(n as u64),
                    TypedExprKind::Const(ConstVal::Int(n)) if n >= 0 => Some(n as u64),
                    _ => None,
                },
                TypedExprKind::BlockExpr {
                    value: Some(val), ..
                } => match &val.kind {
                    TypedExprKind::SliceMake { len, .. } => match len.kind {
                        TypedExprKind::Const(ConstVal::Uint(n)) => Some(n as u64),
                        TypedExprKind::Const(ConstVal::Int(n)) if n >= 0 => Some(n as u64),
                        _ => None,
                    },
                    _ => None,
                },
                TypedExprKind::Const(ConstVal::GlobalSlice { len, .. }) => Some(*len),
                _ => None,
            };
            if let Some(n) = const_len {
                let tmp_lid = self.alloc_local(String::from("__c3_splat_sl"), sv_ty, false);
                setup.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: tmp_lid,
                        init: Some(sv),
                        zero_init: false,
                    },
                    span: a.span,
                });
                let base_ptr = TypedExpr {
                    kind: TypedExprKind::SlicePtr(Box::new(TypedExpr {
                        kind: TypedExprKind::Local(tmp_lid),
                        ty: sv_ty,
                        span: a.span,
                    })),
                    ty: self.types.make_ptr(elem_ty),
                    span: a.span,
                };
                if n > 65_536 {
                    self.err(
                        a.span,
                        "Compile-time splat exceeds maximum compile-time element limit.",
                    );
                    return Some(Vec::new());
                }
                let esz = self.types.size_of(elem_ty);
                let mut out = Vec::with_capacity(n as usize);
                for lane in 0..n {
                    out.push(TypedExpr {
                        kind: TypedExprKind::Index {
                            base: Box::new(base_ptr.clone()),
                            index: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Int(i128::from(lane))),
                                ty: TypeId::ISZ,
                                span: a.span,
                            }),
                            elem_size: esz,
                            bound: Some(n),
                        },
                        ty: elem_ty,
                        span: a.span,
                    });
                }
                return Some(out);
            }
        }
        None
    }

    pub(super) fn expand_vasplat_init_elems(&mut self, elems: &[InitElem]) -> Vec<InitElem> {
        if !elems
            .iter()
            .any(|e| matches!(e.value.kind, ExprKind::CtVasplat(_)))
        {
            return elems.to_vec();
        }
        let mut out = Vec::with_capacity(elems.len());
        for el in elems {
            if let ExprKind::CtVasplat(ref range) = el.value.kind {
                for idx in self.vasplat_range_indices(range.as_ref(), el.span) {
                    out.push(InitElem {
                        designator: None,
                        is_splat: false,
                        value: Expr {
                            kind: ExprKind::CtVaarg(Box::new(Expr {
                                kind: ExprKind::IntLit(idx as u128, IntSuffix::None),
                                span: el.span,
                            })),
                            span: el.span,
                        },
                        span: el.span,
                    });
                }
            } else {
                out.push(el.clone());
            }
        }
        out
    }
}
