use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::super::ast::{self, AllocKind, BinOp, CastKind, ExprKind, UnOp, Variadism};
use super::super::error::{ErrorKind, HareError, HareResult, Loc};
use super::super::hir::{
    ConstVal, FixedAbort, HirExpr, HirExprKind, HirMatchCase, ScopeId, SymKind,
};
use super::super::token::NumSuffix;
use super::super::types::{ArrayKind, SIZE_UNDEFINED, TagConv, TyKind, TypeId};
use super::{Checker, ScopeItem};

impl Checker {
    pub(crate) fn check_expr(
        &mut self,
        expr: &ast::Expr,
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        let loc = expr.loc;
        match &expr.kind {
            ExprKind::Bool(b) => Ok(HirExpr {
                loc,
                ty: TypeId::BOOL,
                kind: HirExprKind::Const(ConstVal::Bool(*b)),
            }),
            ExprKind::Null => Ok(HirExpr {
                loc,
                ty: TypeId::NULL,
                kind: HirExprKind::Const(ConstVal::Null),
            }),
            ExprKind::Void => Ok(HirExpr {
                loc,
                ty: TypeId::VOID,
                kind: HirExprKind::Const(ConstVal::Void),
            }),
            ExprKind::Done => Ok(HirExpr {
                loc,
                ty: TypeId::DONE,
                kind: HirExprKind::Const(ConstVal::Done),
            }),
            ExprKind::Nomem => Ok(HirExpr {
                loc,
                ty: TypeId::NOMEM,
                kind: HirExprKind::Const(ConstVal::Nomem),
            }),
            ExprKind::Undefined => Ok(HirExpr {
                loc,
                ty: hint.unwrap_or(TypeId::UNDEFINED),
                kind: HirExprKind::Const(ConstVal::Undefined),
            }),
            ExprKind::Int { val, suffix } => self.check_int_lit(loc, *val, *suffix),
            ExprKind::Float { val, suffix } => self.check_float_lit(loc, *val, *suffix),
            ExprKind::Rune(ch) => {
                let ty = match hint {
                    Some(h) if self.types.dealias(h) == TypeId::RUNE => h,
                    _ => self.types.mk_rconst(*ch as u32),
                };
                Ok(HirExpr {
                    loc,
                    ty,
                    kind: HirExprKind::Const(ConstVal::Rune(*ch as u32)),
                })
            }
            ExprKind::Str(bytes) => Ok(HirExpr {
                loc,
                ty: TypeId::STR,
                kind: HirExprKind::Const(ConstVal::Str(bytes.clone())),
            }),
            ExprKind::Ident(ident) => self.check_ident(loc, ident),
            ExprKind::Array { elems, expand } => self.check_array_lit(loc, elems, *expand, hint),
            ExprKind::Tuple(elems) => self.check_tuple_lit(loc, elems, hint),
            ExprKind::Struct {
                ty,
                fields,
                autofill,
                undefined,
            } => self.check_struct_lit(loc, ty.as_ref(), fields, *autofill, *undefined),
            ExprKind::Field { obj, name } => self.check_field_access(loc, obj, name),
            ExprKind::TupleIndex { obj, index } => self.check_tuple_index(loc, obj, *index),
            ExprKind::Index { obj, index } => self.check_index(loc, obj, index),
            ExprKind::Slice { obj, start, end } => {
                self.check_slice(loc, obj, start.as_deref(), end.as_deref())
            }
            ExprKind::Unary { op, operand } => self.check_unary(loc, *op, operand, hint),
            ExprKind::Binary { op, lhs, rhs } => self.check_binary(loc, *op, lhs, rhs),
            ExprKind::Cast { kind, value, ty } => self.check_cast(loc, *kind, value, ty),
            ExprKind::Propagate { value, abort } => self.check_propagate(loc, value, *abort, hint),
            ExprKind::Assign { op, target, value } => {
                self.check_assign(loc, *op, target.as_deref(), value)
            }
            ExprKind::Call {
                callee,
                args,
                variadic_spread,
            } => self.check_call(loc, callee, args, *variadic_spread),
            ExprKind::Compound { label, stmts, end } => {
                self.scope_ends.push(end.line);
                let res = self.check_compound(loc, label.as_deref(), stmts, hint);
                self.scope_ends.pop();
                res
            }
            ExprKind::Binding {
                kind,
                is_static,
                items,
            } => self.check_binding(loc, *kind, *is_static, items),
            ExprKind::If {
                cond,
                then_br,
                else_br,
            } => self.check_if(loc, cond, then_br, else_br.as_deref(), hint),
            ExprKind::IfLet {
                binding,
                then_br,
                else_br,
            } => self.check_if_let(loc, binding, then_br, else_br.as_deref(), hint),
            ExprKind::For { .. } => self.check_for(expr, hint),
            ExprKind::Switch {
                label,
                value,
                cases,
            } => self.check_switch(loc, label.as_deref(), value, cases, hint),
            ExprKind::Match {
                label,
                value,
                cases,
            } => self.check_match(loc, label.as_deref(), value, cases, hint),
            ExprKind::Break { label, value } => {
                self.check_break_or_yield(loc, label.as_deref(), value.as_deref(), true)
            }
            ExprKind::Continue { label } => self.check_continue(loc, label.as_deref()),
            ExprKind::Yield { label, value } => {
                self.check_break_or_yield(loc, label.as_deref(), value.as_deref(), false)
            }
            ExprKind::Return { value } => self.check_return(loc, value.as_deref()),
            ExprKind::Defer(inner) => self.check_defer(loc, inner),
            ExprKind::Assert {
                cond,
                message,
                is_static,
            } => self.check_assert_expr(loc, cond.as_deref(), message.as_deref(), *is_static),
            ExprKind::Alloc { kind, init, cap } => {
                self.check_alloc(loc, *kind, init, cap.as_deref(), hint)
            }
            ExprKind::Free(inner) => self.check_free(loc, inner),
            ExprKind::Append { .. } | ExprKind::Insert { .. } => self.check_append_insert(expr),
            ExprKind::Delete { expr, is_static } => self.check_delete(loc, expr, *is_static),
            ExprKind::SizeOf(ty) => {
                let tid = self.resolve_type(ty)?;
                let sz = self.types.size_of(tid);
                // No value has type `never`, so it has no size or alignment.
                if sz == SIZE_UNDEFINED || self.types.dealias(tid) == TypeId::NEVER {
                    return self.err(loc, "cannot take size of type with undefined size");
                }
                Ok(HirExpr {
                    loc,
                    ty: TypeId::SIZE,
                    kind: HirExprKind::Const(ConstVal::Uint(sz)),
                })
            }
            ExprKind::AlignOf(ty) => {
                let tid = self.resolve_type(ty)?;
                let al = self.types.align_of(tid);
                let sz = self.types.size_of(tid);
                if (al == 0 && sz == SIZE_UNDEFINED) || self.types.dealias(tid) == TypeId::NEVER {
                    return self.err(loc, "cannot take align of type with undefined alignment");
                }
                Ok(HirExpr {
                    loc,
                    ty: TypeId::SIZE,
                    kind: HirExprKind::Const(ConstVal::Uint(al)),
                })
            }
            ExprKind::LenOf(inner) => self.check_len(loc, inner),
            ExprKind::OffsetOf(inner) => self.check_offset(loc, inner),
            ExprKind::Defined(ident) => {
                let ok = self.is_ident_defined(ident);
                Ok(HirExpr {
                    loc,
                    ty: TypeId::BOOL,
                    kind: HirExprKind::Const(ConstVal::Bool(ok)),
                })
            }
            // The arguments `vastart` reads are those of a C-style variadic
            // function's `...` (the Hare specification, "Variadic functions").
            ExprKind::VaStart if self.cur_variadism != ast::Variadism::C => {
                self.err(loc, "vastart is only valid in a C-style variadic function")
            }
            ExprKind::VaStart => Ok(HirExpr {
                loc,
                ty: TypeId::VALIST,
                kind: HirExprKind::VaStart,
            }),
            ExprKind::VaArg { ap, ty } => {
                let hap = self.check_expr(ap, None)?;
                if self.types.dealias(hap.ty) != TypeId::VALIST {
                    return self.err(ap.loc, "vaarg first argument must be valist");
                }
                let tid = self.resolve_type(ty)?;
                if self.types.size_of(tid) == SIZE_UNDEFINED
                    || self.types.dealias(tid) == TypeId::NEVER
                {
                    return self.err(ty.loc, "vaarg type must have defined size");
                }
                Ok(HirExpr {
                    loc,
                    ty: tid,
                    kind: HirExprKind::VaArg { ap: Box::new(hap) },
                })
            }
            ExprKind::VaEnd(ap) => {
                let hap = self.check_expr(ap, None)?;
                if self.types.dealias(hap.ty) != TypeId::VALIST {
                    return self.err(ap.loc, "vaend argument must be valist");
                }
                Ok(HirExpr {
                    loc,
                    ty: TypeId::VOID,
                    kind: HirExprKind::VaEnd(Box::new(hap)),
                })
            }
        }
    }

    fn check_int_lit(&mut self, loc: Loc, val: u64, suffix: NumSuffix) -> HareResult<HirExpr> {
        let ty = match suffix {
            // A flexible integer of the literal's value, up to u64::MAX (6.6.10.3).
            NumSuffix::None => {
                return Ok(HirExpr {
                    loc,
                    ty: self.types.mk_iconst(val.into(), val.into()),
                    kind: HirExprKind::Const(ConstVal::Int(val.into())),
                });
            }
            NumSuffix::I => TypeId::INT,
            NumSuffix::U => TypeId::UINT,
            NumSuffix::Z => TypeId::SIZE,
            NumSuffix::I8 => TypeId::I8,
            NumSuffix::I16 => TypeId::I16,
            NumSuffix::I32 => TypeId::I32,
            NumSuffix::I64 => TypeId::I64,
            NumSuffix::U8 => TypeId::U8,
            NumSuffix::U16 => TypeId::U16,
            NumSuffix::U32 => TypeId::U32,
            NumSuffix::U64 => TypeId::U64,
            NumSuffix::F32 | NumSuffix::F64 => unreachable!(),
        };
        let cv = if self.types.is_signed(ty) {
            let sz = self.types.size_of(ty);
            let sv = match sz {
                1 => (val as i8) as i128,
                2 => (val as i16) as i128,
                4 => (val as i32) as i128,
                _ => (val as i64) as i128,
            };
            ConstVal::Int(sv)
        } else {
            let sz = self.types.size_of(ty);
            let uv = match sz {
                1 => (val as u8) as u64,
                2 => (val as u16) as u64,
                4 => (val as u32) as u64,
                _ => val,
            };
            ConstVal::Uint(uv)
        };
        Ok(HirExpr {
            loc,
            ty,
            kind: HirExprKind::Const(cv),
        })
    }

    fn check_float_lit(&mut self, loc: Loc, val: f64, suffix: NumSuffix) -> HareResult<HirExpr> {
        // Without a suffix the literal is a flexible float whatever the hint (6.7.6).
        let ty = match suffix {
            NumSuffix::F32 => TypeId::F32,
            NumSuffix::F64 => TypeId::F64,
            NumSuffix::None => self.types.mk_fconst(),
            _ => unreachable!(),
        };
        let v = if self.types.dealias(ty) == TypeId::F32 {
            (val as f32) as f64
        } else {
            val
        };
        Ok(HirExpr {
            loc,
            ty,
            kind: HirExprKind::Const(ConstVal::Float(v)),
        })
    }

    fn check_ident(&mut self, loc: Loc, ident: &ast::Ident) -> HareResult<HirExpr> {
        match self.lookup_ident(ident, loc)? {
            ScopeItem::Local(lid) => {
                let ty = self.cur_locals[lid.0 as usize].ty;
                Ok(HirExpr {
                    loc,
                    ty,
                    kind: HirExprKind::LocalRef(lid),
                })
            }
            ScopeItem::Const { ty, val } => Ok(HirExpr {
                loc,
                ty,
                kind: HirExprKind::Const(val),
            }),
            ScopeItem::Sym(sym_id) => match &self.symbols[sym_id.0 as usize].kind {
                SymKind::Global { ty, .. } => Ok(HirExpr {
                    loc,
                    ty: *ty,
                    kind: HirExprKind::GlobalRef(sym_id),
                }),
                SymKind::Const { ty, val } => Ok(HirExpr {
                    loc,
                    ty: *ty,
                    kind: HirExprKind::Const(val.clone()),
                }),
                SymKind::Func { ty, .. } => Ok(HirExpr {
                    loc,
                    ty: *ty,
                    kind: HirExprKind::FuncRef(sym_id),
                }),
                SymKind::Type(tid) => {
                    let tid = *tid;
                    let base = self.types.dealias(tid);
                    let cv = match base {
                        TypeId::VOID => ConstVal::Void,
                        TypeId::DONE => ConstVal::Done,
                        TypeId::NOMEM => ConstVal::Nomem,
                        _ => {
                            return self
                                .err(loc, format!("'{}' is a type, not a value", ident.unparse()));
                        }
                    };
                    Ok(HirExpr {
                        loc,
                        ty: tid,
                        kind: HirExprKind::Const(cv),
                    })
                }
            },
            ScopeItem::Module(_) => self.err(
                loc,
                format!("'{}' is a module, not a value", ident.unparse()),
            ),
        }
    }

    fn check_array_lit(
        &mut self,
        loc: Loc,
        elems: &[ast::Expr],
        expand: bool,
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        let elem_hint = hint.and_then(|h| match &self.types.get(self.types.dealias(h)).kind {
            TyKind::Array { elem, .. } | TyKind::Slice(elem) => Some(*elem),
            TyKind::Tagged(ms) => {
                let mut found: Option<TypeId> = None;
                for &m in ms {
                    if let TyKind::Array { elem, .. } | TyKind::Slice(elem) =
                        self.types.get(self.types.dealias(m)).kind
                    {
                        if found.is_some() {
                            return None;
                        }
                        found = Some(elem);
                    }
                }
                found
            }
            _ => None,
        });
        if elems.is_empty() {
            let elem_ty = elem_hint.unwrap_or(TypeId::VOID);
            let arr_ty = self.types.mk_array(elem_ty, ArrayKind::Bounded(0));
            return Ok(HirExpr {
                loc,
                ty: arr_ty,
                kind: HirExprKind::ArrayLit {
                    elems: Vec::new(),
                    expand: false,
                },
            });
        }
        let mut checked = Vec::with_capacity(elems.len());
        let mut common_ty = elem_hint;
        for e in elems {
            let he = self.check_expr(e, common_ty)?;
            if common_ty.is_none() && !self.types.is_flexible(he.ty) && he.ty != TypeId::UNDEFINED {
                common_ty = Some(he.ty);
            }
            checked.push(he);
        }
        let elem_ty = match common_ty {
            Some(t) => t,
            None => {
                // All elements flexible; promote pairwise then default.
                let mut acc = checked[0].ty;
                for item in &checked[1..] {
                    if let Some(p) = self.types.promote_numeric(acc, item.ty) {
                        acc = p;
                    }
                }
                self.types.default_concrete(acc)
            }
        };
        if elem_ty == TypeId::NULL
            || self.types.dealias(elem_ty) == TypeId::NEVER
            || self.types.size_of(elem_ty) == 0
            || self.types.size_of(elem_ty) == SIZE_UNDEFINED
        {
            return self.err(loc, "invalid array element type");
        }
        for item in &mut checked {
            self.coerce_in_place(item, elem_ty)?;
        }
        let n = checked.len() as u64;
        let arr_kind = if expand {
            ArrayKind::Expandable(n)
        } else {
            ArrayKind::Bounded(n)
        };
        let arr_ty = self.types.mk_array(elem_ty, arr_kind);
        if self.types.layout_overflows(arr_ty) {
            return self.err(loc, "type is too big");
        }
        Ok(HirExpr {
            loc,
            ty: arr_ty,
            kind: HirExprKind::ArrayLit {
                elems: checked,
                expand,
            },
        })
    }

    fn check_tuple_lit(
        &mut self,
        loc: Loc,
        elems: &[ast::Expr],
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        let hint_elems: Option<Vec<TypeId>> = hint.and_then(|h| {
            let hd = self.types.dealias(h);
            match &self.types.get(hd).kind {
                TyKind::Tuple(ts) if ts.len() == elems.len() => {
                    Some(ts.iter().map(|t| t.ty).collect())
                }
                TyKind::Tagged(ms) => {
                    let mut found: Option<Vec<TypeId>> = None;
                    for &m in ms {
                        if let TyKind::Tuple(ts) = &self.types.get(self.types.dealias(m)).kind
                            && ts.len() == elems.len()
                        {
                            if found.is_some() {
                                return None;
                            }
                            found = Some(ts.iter().map(|t| t.ty).collect());
                        }
                    }
                    found
                }
                _ => None,
            }
        });
        let mut checked = Vec::with_capacity(elems.len());
        let mut elem_tys = Vec::with_capacity(elems.len());
        let mut diverges = false;
        for (i, e) in elems.iter().enumerate() {
            let eh = hint_elems.as_ref().and_then(|v| v.get(i).copied());
            let mut he = self.check_expr(e, eh)?;
            if he.ty == TypeId::NEVER {
                diverges = true;
            }
            if let Some(target) = eh {
                self.coerce_in_place(&mut he, target)?;
            } else {
                self.lower_flexible_expr(&mut he);
                if he.ty == TypeId::NULL {
                    return self.err(e.loc, "cannot infer tuple element type from null");
                }
            }
            if he.ty != TypeId::NEVER && self.types.size_of(he.ty) == SIZE_UNDEFINED {
                return self.err(e.loc, "tuple element type has undefined size");
            }
            elem_tys.push(he.ty);
            checked.push(he);
        }
        let tup_ty = self.types.mk_tuple(elem_tys);
        if !diverges && self.types.layout_overflows(tup_ty) {
            return self.err(loc, "type is too big");
        }
        let offsets: Vec<u64> = match &self.types.get(tup_ty).kind {
            TyKind::Tuple(ts) => ts.iter().map(|t| t.offset).collect(),
            _ => unreachable!(),
        };
        let pairs = offsets.into_iter().zip(checked).collect();
        Ok(HirExpr {
            loc,
            ty: if diverges { TypeId::NEVER } else { tup_ty },
            kind: HirExprKind::TupleLit(pairs),
        })
    }

    fn check_struct_lit(
        &mut self,
        loc: Loc,
        ty_ident: Option<&ast::Ident>,
        fields: &[ast::StructFieldInit],
        autofill: bool,
        undefined: bool,
    ) -> HareResult<HirExpr> {
        if let Some(ident) = ty_ident {
            let struct_ty = match self.lookup_ident(ident, loc)? {
                ScopeItem::Sym(sym_id) => match self.symbols[sym_id.0 as usize].kind {
                    SymKind::Type(tid) => tid,
                    _ => return self.err(loc, format!("'{}' is not a type", ident.unparse())),
                },
                _ => return self.err(loc, format!("'{}' is not a type", ident.unparse())),
            };
            let deal = self.types.dealias(struct_ty);
            let is_struct = matches!(self.types.get(deal).kind, TyKind::Struct { .. });
            if !is_struct && !matches!(self.types.get(deal).kind, TyKind::Union { .. }) {
                return self.err(
                    loc,
                    format!("'{}' is not a struct or union", ident.unparse()),
                );
            }
            if !is_struct && !undefined && fields.is_empty() {
                if !autofill {
                    return self.err(loc, "union initializer must specify a field or '...'");
                }
                if !self.type_has_default(struct_ty) {
                    return self.err(loc, "union type has no default value");
                }
            }
            let mut out = Vec::with_capacity(fields.len());
            let mut seen_names = alloc::collections::BTreeSet::new();
            let mut covered_embed_offsets = alloc::collections::BTreeSet::new();
            for f in fields {
                if let Some(fname) = &f.name {
                    if !seen_names.insert(fname.clone()) {
                        return self.err(f.loc, format!("duplicate struct field '{fname}'"));
                    }
                    let Some((off, fty)) = self.types.find_field(struct_ty, fname) else {
                        return self.err(
                            f.loc,
                            format!("no field '{fname}' in '{}'", ident.unparse()),
                        );
                    };
                    let mut val = self.check_expr(&f.init, Some(fty))?;
                    self.coerce_in_place(&mut val, fty)?;
                    out.push((off, val));
                } else {
                    // Embedded anonymous struct initializer: find matching embedded field offset.
                    let val = self.check_expr(&f.init, None)?;
                    let off = self
                        .find_embedded_offset(struct_ty, val.ty)
                        .ok_or_else(|| {
                            HareError::new(
                                ErrorKind::Check,
                                f.loc,
                                "cannot match embedded field initializer",
                            )
                        })?;
                    let mut emb_names = Vec::new();
                    super::ty::collect_struct_field_names(&self.types, val.ty, &mut emb_names);
                    for en in emb_names {
                        if !seen_names.insert(en.clone()) {
                            return self.err(f.loc, format!("duplicate struct field '{en}'"));
                        }
                    }
                    covered_embed_offsets.insert(off);
                    out.push((off, val));
                }
            }
            if is_struct && !undefined {
                self.check_struct_init_completeness(
                    loc,
                    struct_ty,
                    0,
                    autofill,
                    &seen_names,
                    &covered_embed_offsets,
                )?;
            }
            return Ok(HirExpr {
                loc,
                ty: struct_ty,
                kind: HirExprKind::StructLit {
                    fields: out,
                    autofill_zero: autofill && !undefined,
                },
            });
        }

        // Anonymous struct literal: `struct { a: int = 1, b: str = "x" }`
        let mut raw_fields = Vec::with_capacity(fields.len());
        let mut checked = Vec::with_capacity(fields.len());
        let mut seen_names = alloc::collections::BTreeSet::new();
        for f in fields {
            if let Some(ref name) = f.name {
                if f.ty.is_none() {
                    return self.err(
                        f.loc,
                        format!("anonymous struct field '{name}' requires an explicit type"),
                    );
                }
                if name != "_" && !seen_names.insert(name.clone()) {
                    return self.err(f.loc, format!("duplicate struct member '{name}'"));
                }
            }
            let fhint = match &f.ty {
                Some(t) => Some(self.resolve_type(t)?),
                None => None,
            };
            let mut val = self.check_expr(&f.init, fhint)?;
            let fty = match fhint {
                Some(t) => {
                    self.coerce_in_place(&mut val, t)?;
                    t
                }
                None => self.lower_flexible_expr(&mut val),
            };
            if f.name.is_none() {
                if !matches!(
                    self.types.get(self.types.dealias(fty)).kind,
                    TyKind::Struct { .. } | TyKind::Union { .. }
                ) {
                    return self.err(f.loc, "embedded field must be a struct or union");
                }
                let mut emb_names = Vec::new();
                super::ty::collect_struct_field_names(&self.types, fty, &mut emb_names);
                for en in emb_names {
                    if !seen_names.insert(en.clone()) {
                        return self.err(f.loc, format!("duplicate struct member '{en}'"));
                    }
                }
            }
            if self.types.has_undefined_align(fty) {
                return self.err(f.loc, "struct field has undefined alignment");
            }
            raw_fields.push((f.name.clone(), fty));
            checked.push(val);
        }
        let sty = self.types.mk_struct(false, raw_fields);
        if self.types.layout_overflows(sty) {
            return self.err(loc, "type is too big");
        }
        let offsets: Vec<u64> = match &self.types.get(sty).kind {
            TyKind::Struct { fields: fls, .. } => fls.iter().map(|f| f.offset).collect(),
            _ => unreachable!(),
        };
        let out = offsets.into_iter().zip(checked).collect();
        Ok(HirExpr {
            loc,
            ty: sty,
            kind: HirExprKind::StructLit {
                fields: out,
                autofill_zero: false,
            },
        })
    }

    fn check_struct_init_completeness(
        &self,
        loc: Loc,
        struct_ty: TypeId,
        base_off: u64,
        autofill: bool,
        seen_names: &alloc::collections::BTreeSet<String>,
        covered_embed_offsets: &alloc::collections::BTreeSet<u64>,
    ) -> HareResult<()> {
        let TyKind::Struct { fields, .. } = &self.types.get(self.types.dealias(struct_ty)).kind
        else {
            return Ok(());
        };
        for f in fields {
            let abs_off = base_off + f.offset;
            if let Some(ref name) = f.name {
                if name == "_" {
                    if autofill && !self.type_has_default(f.ty) {
                        return self.err(loc, "struct field '_' has no default value");
                    }
                    continue;
                }
                if seen_names.contains(name) {
                    continue;
                }
                if !autofill {
                    return self.err(loc, format!("missing initializer for field '{name}'"));
                }
                if !self.type_has_default(f.ty) {
                    return self.err(
                        loc,
                        format!("field '{name}' has no default value for autofill"),
                    );
                }
            } else {
                if covered_embed_offsets.contains(&abs_off) {
                    continue;
                }
                match self.types.get(self.types.dealias(f.ty)).kind {
                    TyKind::Struct { .. } => {
                        self.check_struct_init_completeness(
                            loc,
                            f.ty,
                            abs_off,
                            autofill,
                            seen_names,
                            covered_embed_offsets,
                        )?;
                    }
                    TyKind::Union { .. } => {
                        // Embedded union members are optional in struct literals in Hare.
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn find_embedded_offset(&self, struct_ty: TypeId, target_ty: TypeId) -> Option<u64> {
        let fields = match &self.types.get(self.types.dealias(struct_ty)).kind {
            TyKind::Struct { fields, .. } | TyKind::Union { fields } => fields,
            _ => return None,
        };
        for f in fields {
            if f.name.is_none() {
                if f.ty == target_ty || self.types.dealias(f.ty) == self.types.dealias(target_ty) {
                    return Some(f.offset);
                }
                if let Some(sub) = self.find_embedded_offset(f.ty, target_ty) {
                    return Some(f.offset + sub);
                }
            }
        }
        None
    }

    pub(crate) fn auto_deref(
        &mut self,
        mut expr: HirExpr,
        loc: Loc,
    ) -> HareResult<(HirExpr, bool)> {
        let mut did_deref = false;
        let mut seen = alloc::collections::BTreeSet::new();
        loop {
            let d = self.types.dealias(expr.ty);
            if let TyKind::Pointer { nullable, referent } = self.types.get(d).kind {
                if nullable {
                    return self.err(loc, "cannot automatically dereference nullable pointer");
                }
                if !seen.insert(d) {
                    return self.err(loc, "cyclic pointer type in auto-dereference");
                }
                // Check if referent is another pointer; wrap in explicit Deref step
                let next_d = self.types.dealias(referent);
                if matches!(self.types.get(next_d).kind, TyKind::Pointer { .. }) {
                    expr = HirExpr {
                        loc,
                        ty: referent,
                        kind: HirExprKind::Unary {
                            op: UnOp::Deref,
                            operand: Box::new(expr),
                        },
                    };
                } else {
                    did_deref = true;
                    break;
                }
            } else {
                break;
            }
        }
        Ok((expr, did_deref))
    }

    pub(crate) fn auto_deref_value(&mut self, expr: HirExpr, loc: Loc) -> HareResult<HirExpr> {
        let (hobj, did_deref) = self.auto_deref(expr, loc)?;
        if !did_deref {
            return Ok(hobj);
        }
        let referent = match self.types.get(self.types.dealias(hobj.ty)).kind {
            TyKind::Pointer { referent, .. } => referent,
            _ => unreachable!(),
        };
        Ok(HirExpr {
            loc,
            ty: referent,
            kind: HirExprKind::Unary {
                op: UnOp::Deref,
                operand: Box::new(hobj),
            },
        })
    }

    fn check_field_access(&mut self, loc: Loc, obj: &ast::Expr, name: &str) -> HareResult<HirExpr> {
        let hobj = self.check_expr(obj, None)?;
        let (hobj, auto_deref) = self.auto_deref(hobj, loc)?;
        let container_ty = if auto_deref {
            match self.types.get(self.types.dealias(hobj.ty)).kind {
                TyKind::Pointer { referent, .. } => referent,
                _ => unreachable!(),
            }
        } else {
            hobj.ty
        };
        let Some((offset, fty)) = self.types.find_field(container_ty, name) else {
            return self.err(
                loc,
                format!(
                    "type '{}' has no field '{name}'",
                    self.types.format_type(container_ty)
                ),
            );
        };
        let packed = self.member_packed(&hobj, auto_deref, container_ty, offset, fty);
        Ok(HirExpr {
            loc,
            ty: fty,
            kind: HirExprKind::Field {
                obj: Box::new(hobj),
                offset,
                auto_deref,
                packed,
            },
        })
    }

    /// Whether a member of type `ty` at `offset` in `container` may be misaligned: the
    /// container is packed or less aligned than `ty`, the offset is not a multiple of
    /// its alignment, or the container is such a member itself.
    fn member_packed(
        &self,
        obj: &HirExpr,
        auto_deref: bool,
        container: TypeId,
        offset: u64,
        ty: TypeId,
    ) -> bool {
        let c = self.types.dealias(container);
        let al = self.types.align_of(ty).max(1);
        matches!(self.types.get(c).kind, TyKind::Struct { packed: true, .. })
            || !offset.is_multiple_of(al)
            || self.types.align_of(c).max(1) < al
            || (!auto_deref && obj.is_packed())
    }

    fn check_tuple_index(&mut self, loc: Loc, obj: &ast::Expr, index: u64) -> HareResult<HirExpr> {
        let hobj = self.check_expr(obj, None)?;
        let (hobj, auto_deref) = self.auto_deref(hobj, loc)?;
        let container_ty = if auto_deref {
            match self.types.get(self.types.dealias(hobj.ty)).kind {
                TyKind::Pointer { referent, .. } => referent,
                _ => unreachable!(),
            }
        } else {
            hobj.ty
        };
        let TyKind::Tuple(elems) = &self.types.get(self.types.dealias(container_ty)).kind else {
            return self.err(loc, "cannot tuple-index non-tuple value");
        };
        let Some(elem) = elems.get(index as usize) else {
            return self.err(loc, format!("tuple index {index} out of bounds"));
        };
        let packed = self.member_packed(&hobj, auto_deref, container_ty, elem.offset, elem.ty);
        Ok(HirExpr {
            loc,
            ty: elem.ty,
            kind: HirExprKind::TupleIndex {
                obj: Box::new(hobj),
                offset: elem.offset,
                auto_deref,
                packed,
            },
        })
    }

    fn check_index(&mut self, loc: Loc, obj: &ast::Expr, index: &ast::Expr) -> HareResult<HirExpr> {
        let hobj = self.check_expr(obj, None)?;
        let hobj = self.auto_deref_value(hobj, loc)?;
        let mut hidx = self.check_expr(index, Some(TypeId::SIZE))?;
        if !self.types.is_integer(hidx.ty) {
            return self.err(index.loc, "array/slice index must be an integer");
        }
        self.promote_operand_in_place(&mut hidx, TypeId::SIZE)?;
        let (elem_ty, bounds_checked, arr_len) =
            match self.types.get(self.types.dealias(hobj.ty)).kind {
                TyKind::Slice(e) => (e, true, None),
                TyKind::Array { elem, kind } => match kind {
                    ArrayKind::Bounded(n) | ArrayKind::Expandable(n) => (elem, true, Some(n)),
                    ArrayKind::Unbounded => (elem, false, None),
                },
                _ => return self.err(loc, "cannot index non-array/slice value"),
            };
        if self.types.size_of(elem_ty) == SIZE_UNDEFINED {
            return self.err(
                loc,
                "cannot index array or slice of undefined-size elements",
            );
        }
        if let Some(n) = arr_len
            && let Ok(cv) = self.eval_const(&hidx)
            && let Some(iv) = super::const_to_i128(&cv)
            && (iv < 0 || (iv as u64) >= n)
        {
            return self.err(index.loc, "array index out of bounds");
        }
        let in_array = matches!(
            self.types.get(self.types.dealias(hobj.ty)).kind,
            TyKind::Array { .. }
        );
        let packed = in_array && hobj.is_packed();
        Ok(HirExpr {
            loc,
            ty: elem_ty,
            kind: HirExprKind::Index {
                obj: Box::new(hobj),
                index: Box::new(hidx),
                bounds_checked,
                packed,
            },
        })
    }

    fn check_slice(
        &mut self,
        loc: Loc,
        obj: &ast::Expr,
        start: Option<&ast::Expr>,
        end: Option<&ast::Expr>,
    ) -> HareResult<HirExpr> {
        let hobj = self.check_expr(obj, None)?;
        let hobj = self.auto_deref_value(hobj, loc)?;
        let (elem_ty, unbounded, arr_len) = match self.types.get(self.types.dealias(hobj.ty)).kind {
            TyKind::Slice(e) => (e, false, None),
            TyKind::Array { elem, kind } => match kind {
                ArrayKind::Unbounded => (elem, true, None),
                ArrayKind::Bounded(n) | ArrayKind::Expandable(n) => (elem, false, Some(n)),
            },
            _ => return self.err(loc, "cannot slice non-array/slice value"),
        };
        if start.is_some() && self.types.size_of(elem_ty) == SIZE_UNDEFINED {
            return self.err(
                loc,
                "cannot use start index on slice of undefined-size elements",
            );
        }
        if unbounded && end.is_none() {
            return self.err(loc, "slicing an unbounded array requires an end index");
        }
        let hstart = match start {
            Some(s) => {
                let mut hs = self.check_expr(s, Some(TypeId::SIZE))?;
                if !self.types.is_integer(hs.ty) {
                    return self.err(s.loc, "slice index must be an integer");
                }
                self.promote_operand_in_place(&mut hs, TypeId::SIZE)?;
                Some(Box::new(hs))
            }
            None => None,
        };
        let hend = match end {
            Some(e) => {
                let mut he = self.check_expr(e, Some(TypeId::SIZE))?;
                if !self.types.is_integer(he.ty) {
                    return self.err(e.loc, "slice index must be an integer");
                }
                self.promote_operand_in_place(&mut he, TypeId::SIZE)?;
                Some(Box::new(he))
            }
            None => None,
        };
        let s_const = hstart
            .as_deref()
            .and_then(|e| self.eval_const(e).ok())
            .and_then(|v| super::const_to_i128(&v));
        let e_const = hend
            .as_deref()
            .and_then(|e| self.eval_const(e).ok())
            .and_then(|v| super::const_to_i128(&v));
        if let (Some(sv), Some(ev)) = (s_const, e_const)
            && sv > ev
        {
            return self.err(loc, "slice start index exceeds end index");
        }
        if let Some(n) = arr_len {
            if let Some(sv) = s_const
                && (sv < 0 || (sv as u64) > n)
            {
                return self.err(loc, "slice start index out of bounds");
            }
            if let Some(ev) = e_const
                && (ev < 0 || (ev as u64) > n)
            {
                return self.err(loc, "slice end index out of bounds");
            }
        }
        let slice_ty = self.types.mk_slice(elem_ty);
        Ok(HirExpr {
            loc,
            ty: slice_ty,
            kind: HirExprKind::Slice {
                obj: Box::new(hobj),
                start: hstart,
                end: hend,
                bounds_checked: !unbounded,
            },
        })
    }

    fn check_unary(
        &mut self,
        loc: Loc,
        op: UnOp,
        operand: &ast::Expr,
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        match op {
            UnOp::Addr => {
                let ptr_hint =
                    hint.and_then(|h| match self.types.get(self.types.dealias(h)).kind {
                        TyKind::Pointer { referent, .. }
                            if self.types.dealias(referent) != TypeId::OPAQUE =>
                        {
                            Some(referent)
                        }
                        _ => None,
                    });
                let op_hint = ptr_hint.or_else(|| {
                    hint.and_then(|h| match self.types.get(self.types.dealias(h)).kind {
                        TyKind::Slice(_) => Some(h),
                        _ => None,
                    })
                });
                let mut hop = self.check_expr(operand, op_hint)?;
                if let Some(ph) = ptr_hint {
                    if self.types.is_flexible(hop.ty) {
                        if let Some(promoted) = self.types.promote_flexible(hop.ty, ph) {
                            self.retype_flexible(&mut hop, promoted)?;
                        } else {
                            self.lower_flexible_expr(&mut hop);
                        }
                    } else if self.types.dealias(hop.ty) == self.types.dealias(ph) {
                        hop.ty = ph;
                    }
                } else {
                    self.lower_flexible_expr(&mut hop);
                }
                if hop.ty == TypeId::NULL
                    || self.types.dealias(hop.ty) == TypeId::NEVER
                    || self.types.size_of(hop.ty) == 0
                {
                    return self.err(
                        loc,
                        "cannot take address of zero-sized, null, or never value",
                    );
                }
                let pty = self.types.mk_pointer(hop.ty, false);
                Ok(HirExpr {
                    loc,
                    ty: pty,
                    kind: HirExprKind::Unary {
                        op: UnOp::Addr,
                        operand: Box::new(hop),
                    },
                })
            }
            UnOp::Deref => {
                let ptr_hint = hint.map(|h| self.types.mk_pointer(h, false));
                let hop = self.check_expr(operand, ptr_hint)?;
                let TyKind::Pointer { nullable, referent } =
                    self.types.get(self.types.dealias(hop.ty)).kind
                else {
                    return self.err(loc, "cannot dereference non-pointer type");
                };
                if nullable {
                    return self.err(loc, "cannot dereference nullable pointer");
                }
                if self.types.size_of(referent) == SIZE_UNDEFINED {
                    return self.err(loc, "cannot dereference pointer to undefined-size type");
                }
                Ok(HirExpr {
                    loc,
                    ty: referent,
                    kind: HirExprKind::Unary {
                        op: UnOp::Deref,
                        operand: Box::new(hop),
                    },
                })
            }
            UnOp::Lnot => {
                let hop = self.check_expr(operand, Some(TypeId::BOOL))?;
                if self.types.dealias(hop.ty) != TypeId::BOOL {
                    return self.err(loc, "logical '!' requires bool operand");
                }
                Ok(HirExpr {
                    loc,
                    ty: TypeId::BOOL,
                    kind: HirExprKind::Unary {
                        op: UnOp::Lnot,
                        operand: Box::new(hop),
                    },
                })
            }
            UnOp::Neg => {
                let hop = self.check_expr(operand, hint)?;
                let d = self.types.dealias(hop.ty);
                if !self.types.is_numeric(d) {
                    return self.err(loc, "unary '-' requires numeric operand");
                }
                // A flexible integer negates its range (6.7.35.3); a constant folds.
                if let TyKind::IconConst { min, max } = self.types.get(d).kind {
                    if -max < i128::from(i64::MIN) {
                        return self.err(loc, "integer negation overflow");
                    }
                    let ty = self.types.mk_iconst(-max, -min);
                    if let HirExprKind::Const(ConstVal::Int(v)) = hop.kind {
                        return Ok(HirExpr {
                            loc,
                            ty,
                            kind: HirExprKind::Const(ConstVal::Int(-v)),
                        });
                    }
                    return Ok(HirExpr {
                        loc,
                        ty,
                        kind: HirExprKind::Unary {
                            op: UnOp::Neg,
                            operand: Box::new(hop),
                        },
                    });
                }
                let res_ty = hop.ty;
                Ok(HirExpr {
                    loc,
                    ty: res_ty,
                    kind: HirExprKind::Unary {
                        op: UnOp::Neg,
                        operand: Box::new(hop),
                    },
                })
            }
            UnOp::Bnot => {
                let hop = self.check_expr(operand, hint)?;
                let d = self.types.dealias(hop.ty);
                if !self.types.is_integer(d) {
                    return self.err(loc, "bitwise '~' requires integer operand");
                }
                Ok(HirExpr {
                    loc,
                    ty: hop.ty,
                    kind: HirExprKind::Unary {
                        op: UnOp::Bnot,
                        operand: Box::new(hop),
                    },
                })
            }
        }
    }

    fn check_binary(
        &mut self,
        loc: Loc,
        op: BinOp,
        lhs: &ast::Expr,
        rhs: &ast::Expr,
    ) -> HareResult<HirExpr> {
        if matches!(op, BinOp::Land | BinOp::Lor | BinOp::Lxor) {
            let hl = self.check_expr(lhs, Some(TypeId::BOOL))?;
            let hr = self.check_expr(rhs, Some(TypeId::BOOL))?;
            if self.types.dealias(hl.ty) != TypeId::BOOL
                || self.types.dealias(hr.ty) != TypeId::BOOL
            {
                return self.err(loc, "logical operator requires bool operands");
            }
            return Ok(HirExpr {
                loc,
                ty: TypeId::BOOL,
                kind: HirExprKind::Binary {
                    op,
                    lhs: Box::new(hl),
                    rhs: Box::new(hr),
                },
            });
        }

        let is_cmp = matches!(
            op,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
        );
        let mut hl = self.check_expr(lhs, None)?;
        let mut hr = self.check_expr(rhs, None)?;

        // Pointer / null equality
        let ld = self.types.dealias(hl.ty);
        let rd = self.types.dealias(hr.ty);
        if matches!(op, BinOp::Eq | BinOp::Ne) {
            let lptr = matches!(
                self.types.get(ld).kind,
                TyKind::Pointer { .. } | TyKind::Prim(ast::PrimType::Null)
            );
            let rptr = matches!(
                self.types.get(rd).kind,
                TyKind::Pointer { .. } | TyKind::Prim(ast::PrimType::Null)
            );
            if lptr && rptr {
                let alias_ref_compat = match (&self.types.get(ld).kind, &self.types.get(rd).kind) {
                    (
                        TyKind::Pointer { referent: lr, .. },
                        TyKind::Pointer { referent: rr, .. },
                    ) => {
                        let lr_alias = matches!(self.types.get(*lr).kind, TyKind::Alias { .. });
                        let rr_alias = matches!(self.types.get(*rr).kind, TyKind::Alias { .. });
                        !(lr_alias && rr_alias)
                            && self.types.dealias(*lr) == self.types.dealias(*rr)
                    }
                    _ => false,
                };
                if !alias_ref_compat
                    && !self.types.is_assignable(hl.ty, hr.ty)
                    && !self.types.is_assignable(hr.ty, hl.ty)
                {
                    return self.err(
                        loc,
                        format!(
                            "incompatible pointer comparison '{}' and '{}'",
                            self.types.format_type(hl.ty),
                            self.types.format_type(hr.ty)
                        ),
                    );
                }
                return Ok(HirExpr {
                    loc,
                    ty: TypeId::BOOL,
                    kind: HirExprKind::Binary {
                        op,
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                });
            }
            if ld == TypeId::STR && rd == TypeId::STR {
                return Ok(HirExpr {
                    loc,
                    ty: TypeId::BOOL,
                    kind: HirExprKind::Binary {
                        op,
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                });
            }
            if ld == TypeId::BOOL && rd == TypeId::BOOL {
                return Ok(HirExpr {
                    loc,
                    ty: TypeId::BOOL,
                    kind: HirExprKind::Binary {
                        op,
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                });
            }
        }

        // Rune / same-Enum comparisons (mixed enum+integer falls through to numeric promotion)
        let same_enum = self.types.is_enum(ld) && ld == rd;
        let is_rune_pair = ld == TypeId::RUNE
            || rd == TypeId::RUNE
            || self.types.enum_storage(ld) == TypeId::RUNE
            || self.types.enum_storage(rd) == TypeId::RUNE;
        if same_enum || is_rune_pair {
            if is_rune_pair && !matches!(op, BinOp::Eq | BinOp::Ne) {
                return self.err(loc, "invalid operator on rune");
            }
            let common = if ld == rd {
                hl.ty
            } else if self.types.is_flexible(hl.ty) {
                hr.ty
            } else if self.types.is_flexible(hr.ty) {
                hl.ty
            } else if (ld == TypeId::RUNE && self.types.enum_storage(rd) == TypeId::RUNE)
                || (rd == TypeId::RUNE && self.types.enum_storage(ld) == TypeId::RUNE)
            {
                TypeId::RUNE
            } else {
                return self.err(
                    loc,
                    format!(
                        "incompatible operand types '{}' and '{}'",
                        self.types.format_type(hl.ty),
                        self.types.format_type(hr.ty)
                    ),
                );
            };
            self.coerce_in_place(&mut hl, common)?;
            self.coerce_in_place(&mut hr, common)?;
            let res_ty = if is_cmp { TypeId::BOOL } else { common };
            return Ok(HirExpr {
                loc,
                ty: res_ty,
                kind: HirExprKind::Binary {
                    op,
                    lhs: Box::new(hl),
                    rhs: Box::new(hr),
                },
            });
        }

        // Shift operands promote as well, rather than the result taking the first
        // operand's type (6.7.39.1): the reference compiler's typing, which code relies on.
        let Some(mut common) = self.types.promote_numeric(hl.ty, hr.ty) else {
            return self.err(
                loc,
                format!(
                    "incompatible operand types '{}' and '{}'",
                    self.types.format_type(hl.ty),
                    self.types.format_type(hr.ty)
                ),
            );
        };
        let cd = self.types.dealias(common);
        let c_ok = if is_cmp {
            self.types.is_numeric(cd)
                || (matches!(op, BinOp::Eq | BinOp::Ne)
                    && matches!(
                        self.types.get(cd).kind,
                        TyKind::Prim(ast::PrimType::Rune) | TyKind::Rconst(_)
                    ))
        } else {
            self.types.arith_applies(op, cd)
        };
        if !c_ok {
            return self.err(
                loc,
                format!(
                    "invalid operand type '{}' for binary operator",
                    self.types.format_type(common)
                ),
            );
        }
        if is_cmp && self.types.is_flexible(common) {
            common = self.types.default_concrete(common);
        }
        self.promote_operand_in_place(&mut hl, common)?;
        self.promote_operand_in_place(&mut hr, common)?;
        let res_ty = if is_cmp { TypeId::BOOL } else { common };
        Ok(HirExpr {
            loc,
            ty: res_ty,
            kind: HirExprKind::Binary {
                op,
                lhs: Box::new(hl),
                rhs: Box::new(hr),
            },
        })
    }

    pub(crate) fn promote_operand_in_place(
        &mut self,
        expr: &mut HirExpr,
        target: TypeId,
    ) -> HareResult<()> {
        if expr.ty == target {
            return Ok(());
        }
        if self.types.is_flexible(expr.ty) || self.types.is_assignable(target, expr.ty) {
            return self.coerce_in_place(expr, target);
        }
        self.wrap_cast_in_place(expr, target)
    }

    fn check_cast(
        &mut self,
        loc: Loc,
        kind: CastKind,
        value: &ast::Expr,
        ty_ast: &ast::TypeExpr,
    ) -> HareResult<HirExpr> {
        let target = self.resolve_type(ty_ast)?;
        // Each form gives its type as the hint (6.7.36.2).
        let mut hval = self.check_expr(value, Some(target))?;
        if self.types.is_flexible(hval.ty) {
            if kind == CastKind::Cast && self.types.flexible_fits(target, hval.ty) {
                self.coerce_in_place(&mut hval, target)?;
                return Ok(hval);
            }
            // A flexible value casts as its promotion (6.7.36.7); to a float, rune,
            // or tagged union, and a flexible float to an integer, by its default type.
            let td = self.types.dealias(target);
            let via_default = match self.types.get(hval.ty).kind {
                TyKind::IconConst { .. } => self.types.is_float(td) || td == TypeId::RUNE,
                TyKind::Fconst => self.types.is_integer(td),
                _ => false,
            } || matches!(self.types.get(td).kind, TyKind::Tagged(_));
            if kind == CastKind::Cast && !via_default {
                return self.err(
                    loc,
                    format!(
                        "cannot cast '{}' to '{}'",
                        self.types.format_type(hval.ty),
                        self.types.format_type(target)
                    ),
                );
            }
            self.lower_flexible_expr(&mut hval);
        }
        match kind {
            CastKind::Cast => {
                if self.types.is_castable(target, hval.ty).is_none() {
                    return self.err(
                        loc,
                        format!(
                            "cannot cast '{}' to '{}'",
                            self.types.format_type(hval.ty),
                            self.types.format_type(target)
                        ),
                    );
                }
                if let Some(TagConv::OutOf(m)) = self.types.tagged_cast(target, hval.ty)
                    && m != target
                {
                    self.wrap_cast_in_place(&mut hval, m)?;
                }
                if matches!(
                    self.types.get(self.types.dealias(target)).kind,
                    TyKind::Tagged(_)
                ) {
                    self.store_as_member(&mut hval, target)?;
                    hval.loc = loc;
                    return Ok(hval);
                }
                let conv = self.cast_conv(loc, hval.ty, target)?;
                Ok(HirExpr {
                    loc,
                    ty: target,
                    kind: HirExprKind::Cast {
                        kind: CastKind::Cast,
                        value: Box::new(hval),
                        target,
                        tag: None,
                        conv,
                    },
                })
            }
            CastKind::Assert | CastKind::Test => {
                // A nullable pointer may also name its own type, which selects a
                // value that is not null (6.7.36.14).
                let nullable_ref = |t: TypeId| match &self.types.get(self.types.dealias(t)).kind {
                    TyKind::Pointer {
                        nullable: true,
                        referent,
                    } => Some(self.types.dealias(*referent)),
                    _ => None,
                };
                let own_type =
                    nullable_ref(hval.ty).is_some_and(|r| nullable_ref(target) == Some(r));
                if !own_type && !self.is_valid_type_test(hval.ty, target) {
                    return self.err(
                        loc,
                        format!(
                            "invalid type {} from '{}' to '{}'",
                            if kind == CastKind::Assert {
                                "assertion"
                            } else {
                                "test"
                            },
                            self.types.format_type(hval.ty),
                            self.types.format_type(target)
                        ),
                    );
                }
                let res_ty = if kind == CastKind::Test {
                    TypeId::BOOL
                } else {
                    target
                };
                let tag = self.types.test_path(hval.ty, target);
                Ok(HirExpr {
                    loc,
                    ty: res_ty,
                    kind: HirExprKind::Cast {
                        kind,
                        value: Box::new(hval),
                        target,
                        tag,
                        conv: None,
                    },
                })
            }
        }
    }

    fn check_propagate(
        &mut self,
        loc: Loc,
        value: &ast::Expr,
        abort: bool,
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        let hval = self.check_expr(value, hint)?;
        let vd = self.types.dealias(hval.ty);
        let members: Vec<TypeId> = match &self.types.get(vd).kind {
            TyKind::Tagged(ms) => ms.clone(),
            _ if self.types.is_error(hval.ty) => vec![hval.ty],
            _ => {
                return self.err(
                    loc,
                    "error propagation operator requires a tagged union or error type",
                );
            }
        };
        let mut errs = Vec::new();
        let mut oks = Vec::new();
        for m in members {
            if self.types.is_error(m) {
                errs.push(m);
            } else {
                oks.push(m);
            }
        }
        if errs.is_empty() {
            return self.err(
                loc,
                "cannot use error propagation on type with no error members",
            );
        }
        if oks.is_empty() {
            return self.err(
                loc,
                "cannot use error propagation/assertion on type with no non-error members",
            );
        }
        if !abort {
            if self
                .scopes
                .iter()
                .any(|s| s.kind == super::ControlScopeKind::Defer)
            {
                return self.err(loc, "cannot use error propagation in defer expression");
            }
            for &e in &errs {
                if !self.types.is_assignable(self.cur_ret_ty, e) {
                    return self.err(
                        loc,
                        format!(
                            "cannot propagate error '{}' into return type '{}'",
                            self.types.format_type(e),
                            self.types.format_type(self.cur_ret_ty)
                        ),
                    );
                }
            }
        }
        let ok_ty = match oks.len() {
            0 => TypeId::NEVER,
            1 => oks[0],
            _ => self.types.mk_tagged(oks.clone()),
        };

        // Desugar into a HirExprKind::Match over `hval`:
        // - each error member returns `err` (for `?`) or aborts (for `!`)
        // - each non-error member yields its value (wrapped into `ok_ty` if needed)
        let scope = self.alloc_scope_id();
        let mut cases = Vec::new();
        for e in errs {
            let body = if abort {
                HirExpr {
                    loc,
                    ty: TypeId::NEVER,
                    kind: HirExprKind::Assert {
                        cond: None,
                        message: None,
                        fixed: FixedAbort::PropagateError,
                    },
                }
            } else {
                let lid = self.alloc_local(String::from("_err"), e, true, None);
                let mut ret_val = HirExpr {
                    loc,
                    ty: e,
                    kind: HirExprKind::LocalRef(lid),
                };
                self.coerce_in_place(&mut ret_val, self.cur_ret_ty)?;
                cases.push(HirMatchCase {
                    local: Some(lid),
                    ty: Some(e),
                    tag: self.types.tag_path(hval.ty, e),
                    body: HirExpr {
                        loc,
                        ty: TypeId::NEVER,
                        kind: HirExprKind::Return {
                            value: Some(Box::new(ret_val)),
                        },
                    },
                });
                continue;
            };
            cases.push(HirMatchCase {
                local: None,
                ty: Some(e),
                tag: self.types.tag_path(hval.ty, e),
                body,
            });
        }
        for ok in oks {
            let lid = self.alloc_local(String::from("_ok"), ok, true, None);
            let mut val = HirExpr {
                loc,
                ty: ok,
                kind: HirExprKind::LocalRef(lid),
            };
            self.coerce_in_place(&mut val, ok_ty)?;
            cases.push(HirMatchCase {
                local: Some(lid),
                ty: Some(ok),
                tag: self.types.tag_path(hval.ty, ok),
                body: val,
            });
        }
        Ok(HirExpr {
            loc,
            ty: ok_ty,
            kind: HirExprKind::Match {
                scope,
                value: Box::new(hval),
                cases,
            },
        })
    }

    fn check_call(
        &mut self,
        loc: Loc,
        callee: &ast::Expr,
        args: &[ast::Expr],
        variadic_spread: bool,
    ) -> HareResult<HirExpr> {
        let mut hcallee = self.check_expr(callee, None)?;
        // Auto-deref arbitrary pointer chains to a function type (e.g. `**fn(...)`).
        let mut fn_ty = self.types.dealias(hcallee.ty);
        let mut seen = alloc::collections::BTreeSet::new();
        while let TyKind::Pointer {
            nullable: false,
            referent,
        } = self.types.get(fn_ty).kind
        {
            if !seen.insert(fn_ty) {
                return self.err(loc, "cyclic pointer type in function call");
            }
            let next_d = self.types.dealias(referent);
            if matches!(self.types.get(next_d).kind, TyKind::Func(_)) {
                fn_ty = next_d;
                break;
            }
            if matches!(
                self.types.get(next_d).kind,
                TyKind::Pointer {
                    nullable: false,
                    ..
                }
            ) {
                hcallee = HirExpr {
                    loc,
                    ty: referent,
                    kind: HirExprKind::Unary {
                        op: UnOp::Deref,
                        operand: Box::new(hcallee),
                    },
                };
                fn_ty = next_d;
            } else {
                break;
            }
        }
        let TyKind::Func(sig) = self.types.get(fn_ty).kind.clone() else {
            return self.err(
                loc,
                format!(
                    "cannot call non-function type '{}'",
                    self.types.format_type(hcallee.ty)
                ),
            );
        };
        let mut hargs = Vec::new();
        match sig.variadism {
            Variadism::None => {
                if variadic_spread {
                    return self.err(loc, "cannot spread arguments into non-variadic function");
                }
                if args.len() > sig.params.len() {
                    return self.err(loc, "too many arguments to function call");
                }
                for (i, a) in args.iter().enumerate() {
                    let pty = sig.params[i].ty;
                    let mut ha = self.check_expr(a, Some(pty))?;
                    self.coerce_in_place(&mut ha, pty)?;
                    hargs.push(ha);
                }
                for param in sig.params.iter().skip(args.len()) {
                    let pty = param.ty;
                    if let Some(cv) = param.default_val.clone() {
                        hargs.push(HirExpr {
                            loc,
                            ty: pty,
                            kind: HirExprKind::Const(cv),
                        });
                    } else {
                        return self.err(loc, "too few arguments to function call");
                    }
                }
            }
            Variadism::C => {
                if variadic_spread {
                    return self.err(loc, "cannot spread into C-variadic function");
                }
                for (i, a) in args.iter().enumerate() {
                    if i < sig.params.len() {
                        let pty = sig.params[i].ty;
                        let mut ha = self.check_expr(a, Some(pty))?;
                        self.coerce_in_place(&mut ha, pty)?;
                        hargs.push(ha);
                    } else {
                        let mut ha = self.check_expr(a, None)?;
                        self.lower_flexible_expr(&mut ha);
                        hargs.push(ha);
                    }
                }
                for param in sig.params.iter().skip(args.len()) {
                    let pty = param.ty;
                    if let Some(cv) = param.default_val.clone() {
                        hargs.push(HirExpr {
                            loc,
                            ty: pty,
                            kind: HirExprKind::Const(cv),
                        });
                    } else {
                        return self.err(loc, "too few arguments to variadic function");
                    }
                }
            }
            Variadism::Hare => {
                let n_fixed = sig.params.len() - 1;
                let var_slice_ty = sig.params[n_fixed].ty;
                let var_elem_ty = match self.types.get(self.types.dealias(var_slice_ty)).kind {
                    TyKind::Slice(e) => e,
                    _ => unreachable!(),
                };
                let provided_fixed = args.len().min(n_fixed);
                for i in 0..provided_fixed {
                    let pty = sig.params[i].ty;
                    let mut ha = self.check_expr(&args[i], Some(pty))?;
                    self.coerce_in_place(&mut ha, pty)?;
                    hargs.push(ha);
                }
                for param in &sig.params[provided_fixed..n_fixed] {
                    let pty = param.ty;
                    if let Some(cv) = param.default_val.clone() {
                        hargs.push(HirExpr {
                            loc,
                            ty: pty,
                            kind: HirExprKind::Const(cv),
                        });
                    } else {
                        return self.err(loc, "too few arguments to variadic function");
                    }
                }
                if variadic_spread {
                    if args.len() != n_fixed + 1 {
                        return self.err(loc, "expected single slice argument before '...'");
                    }
                    let mut slice_arg = self.check_expr(&args[n_fixed], Some(var_slice_ty))?;
                    self.coerce_in_place(&mut slice_arg, var_slice_ty)?;
                    hargs.push(slice_arg);
                } else {
                    let var_slice = if args.len() > n_fixed {
                        &args[n_fixed..]
                    } else {
                        &[]
                    };
                    let mut var_elems = Vec::new();
                    for a in var_slice {
                        let mut ha = self.check_expr(a, Some(var_elem_ty))?;
                        self.coerce_in_place(&mut ha, var_elem_ty)?;
                        var_elems.push(ha);
                    }
                    let arr_ty = self
                        .types
                        .mk_array(var_elem_ty, ArrayKind::Bounded(var_elems.len() as u64));
                    let mut arr_expr = HirExpr {
                        loc,
                        ty: arr_ty,
                        kind: HirExprKind::ArrayLit {
                            elems: var_elems,
                            expand: false,
                        },
                    };
                    self.coerce_in_place(&mut arr_expr, var_slice_ty)?;
                    hargs.push(arr_expr);
                }
            }
        }
        Ok(HirExpr {
            loc,
            ty: sig.result,
            kind: HirExprKind::Call {
                callee: Box::new(hcallee),
                args: hargs,
            },
        })
    }

    fn check_alloc(
        &mut self,
        loc: Loc,
        kind: AllocKind,
        init: &ast::Expr,
        cap: Option<&ast::Expr>,
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        let unwrapped_hint = hint.and_then(|h| match self.types.get(self.types.dealias(h)).kind {
            TyKind::Tagged(ref ms) => {
                let mut found = None;
                for &m in ms {
                    if m != TypeId::NOMEM {
                        if found.is_some() {
                            return None;
                        }
                        found = Some(m);
                    }
                }
                found
            }
            _ => Some(h),
        });
        let nomem_err = TypeId::NOMEM;
        match kind {
            AllocKind::Object => {
                let (obj_hint, exact_target) = match unwrapped_hint {
                    Some(h) => match self.types.get(self.types.dealias(h)).kind {
                        TyKind::Pointer { referent, .. } => (Some(referent), Some(referent)),
                        TyKind::Slice(_) => (Some(h), None),
                        _ => (None, None),
                    },
                    None => (None, None),
                };
                let mut hinit = self.check_expr(init, obj_hint)?;
                let elem_ty = if hinit.ty == TypeId::UNDEFINED {
                    let Some(t) = exact_target else {
                        return self.err(loc, "cannot infer @undefined type without type hint");
                    };
                    hinit.ty = t;
                    t
                } else if matches!(
                    self.types.get(self.types.dealias(hinit.ty)).kind,
                    TyKind::Array {
                        kind: ArrayKind::Expandable(_),
                        ..
                    }
                ) {
                    let Some(t) = exact_target else {
                        return self.err(
                            loc,
                            "cannot infer expandable array length without type hint",
                        );
                    };
                    self.coerce_in_place(&mut hinit, t)?;
                    t
                } else if self.types.is_flexible(hinit.ty) {
                    if let Some(t) = exact_target
                        && self.types.flexible_fits(t, hinit.ty)
                    {
                        self.coerce_in_place(&mut hinit, t)?;
                        t
                    } else {
                        self.lower_flexible_expr(&mut hinit)
                    }
                } else if let Some(t) = exact_target
                    && (self.types.dealias(hinit.ty) == self.types.dealias(t)
                        || (hinit.ty == TypeId::NULL && self.types.is_assignable(t, TypeId::NULL)))
                {
                    self.coerce_in_place(&mut hinit, t)?;
                    t
                } else {
                    hinit.ty
                };
                let elem_d = self.types.dealias(elem_ty);
                if elem_d == TypeId::NULL
                    || elem_d == TypeId::NEVER
                    || self.types.size_of(elem_ty) == 0
                    || self.types.size_of(elem_ty) == SIZE_UNDEFINED
                {
                    return self.err(loc, "cannot allocate value of invalid or zero-sized type");
                }
                let ptr_ty = self.types.mk_pointer(elem_ty, false);
                let res_ty = self.types.mk_tagged(vec![ptr_ty, nomem_err]);
                Ok(HirExpr {
                    loc,
                    ty: res_ty,
                    kind: HirExprKind::Alloc {
                        kind: AllocKind::Object,
                        init: Box::new(hinit),
                        cap: None,
                        expand_len: false,
                    },
                })
            }
            AllocKind::Copy => {
                let mut hinit = self.check_expr(init, unwrapped_hint)?;
                let elem_ty = match self.types.get(self.types.dealias(hinit.ty)).kind {
                    TyKind::Slice(e) => e,
                    TyKind::Array {
                        elem,
                        kind: ArrayKind::Bounded(_),
                    } => elem,
                    TyKind::Array {
                        kind: ArrayKind::Expandable(_),
                        ..
                    } => {
                        return self.err(
                            loc,
                            "cannot use expandable array with alloc(x...) copy syntax",
                        );
                    }
                    _ => return self.err(loc, "alloc(x...) requires bounded array or slice"),
                };
                if self.types.size_of(elem_ty) == 0 || self.types.size_of(elem_ty) == SIZE_UNDEFINED
                {
                    return self.err(
                        loc,
                        "cannot allocate slice of zero-sized or undefined-size elements",
                    );
                }
                let slice_ty = self.types.mk_slice(elem_ty);
                if matches!(
                    self.types.get(self.types.dealias(hinit.ty)).kind,
                    TyKind::Array { .. }
                ) {
                    self.coerce_in_place(&mut hinit, slice_ty)?;
                }
                let res_ty = self.types.mk_tagged(vec![slice_ty, nomem_err]);
                Ok(HirExpr {
                    loc,
                    ty: res_ty,
                    kind: HirExprKind::Alloc {
                        kind: AllocKind::Copy,
                        init: Box::new(hinit),
                        cap: None,
                        expand_len: false,
                    },
                })
            }
            AllocKind::Cap => {
                let hinit = self.check_expr(init, unwrapped_hint)?;
                let mut hcap = self.check_expr(cap.unwrap(), Some(TypeId::SIZE))?;
                self.coerce_in_place(&mut hcap, TypeId::SIZE)?;
                let (elem_ty, expand_len) = match self.types.get(self.types.dealias(hinit.ty)).kind
                {
                    TyKind::Array { elem, kind } => {
                        (elem, matches!(kind, ArrayKind::Expandable(_)))
                    }
                    TyKind::Slice(elem) => (elem, false),
                    _ => return self.err(loc, "alloc(init, cap) requires array literal"),
                };
                if self.types.size_of(elem_ty) == 0 || self.types.size_of(elem_ty) == SIZE_UNDEFINED
                {
                    return self.err(
                        loc,
                        "cannot allocate slice of zero-sized or undefined-size elements",
                    );
                }
                let slice_ty = self.types.mk_slice(elem_ty);
                let res_ty = self.types.mk_tagged(vec![slice_ty, nomem_err]);
                Ok(HirExpr {
                    loc,
                    ty: res_ty,
                    kind: HirExprKind::Alloc {
                        kind: AllocKind::Cap,
                        init: Box::new(hinit),
                        cap: Some(Box::new(hcap)),
                        expand_len,
                    },
                })
            }
        }
    }

    fn check_free(&mut self, loc: Loc, inner: &ast::Expr) -> HareResult<HirExpr> {
        let h = self.check_expr(inner, None)?;
        let d = self.types.dealias(h.ty);
        if !matches!(
            self.types.get(d).kind,
            TyKind::Pointer { .. }
                | TyKind::Slice(_)
                | TyKind::Prim(ast::PrimType::Str | ast::PrimType::Null)
        ) {
            return self.err(loc, "free() requires a pointer, slice, or string");
        }
        if let Some(sref) = Self::iter_subject_of(&h)
            && self.active_iter_slices.contains(&sref)
        {
            return self.err(loc, "cannot free slice while iterating over it");
        }
        Ok(HirExpr {
            loc,
            ty: TypeId::VOID,
            kind: HirExprKind::Free(Box::new(h)),
        })
    }

    fn is_header_lvalue(expr: &HirExpr) -> bool {
        matches!(
            expr.kind,
            HirExprKind::LocalRef(_)
                | HirExprKind::GlobalRef(_)
                | HirExprKind::Field { .. }
                | HirExprKind::TupleIndex { .. }
                | HirExprKind::Index { .. }
                | HirExprKind::Unary {
                    op: UnOp::Deref,
                    ..
                }
        )
    }

    fn check_append_insert(&mut self, expr: &ast::Expr) -> HareResult<HirExpr> {
        let loc = expr.loc;
        let (is_insert, object, value, length, is_static, is_multi) = match &expr.kind {
            ExprKind::Append {
                object,
                value,
                length,
                is_static,
                is_multi,
            } => (
                false,
                object.as_ref(),
                value.as_ref(),
                length.as_deref(),
                *is_static,
                *is_multi,
            ),
            ExprKind::Insert {
                object,
                value,
                length,
                is_static,
                is_multi,
            } => (
                true,
                object.as_ref(),
                value.as_ref(),
                length.as_deref(),
                *is_static,
                *is_multi,
            ),
            _ => unreachable!(),
        };
        let (hobj, hidx) = if is_insert {
            let ExprKind::Index { obj, index } = &object.kind else {
                return self.err(object.loc, "insert requires an indexing expression");
            };
            let ho = self.check_expr(obj, None)?;
            let mut hi = self.check_expr(index, Some(TypeId::SIZE))?;
            self.coerce_in_place(&mut hi, TypeId::SIZE)?;
            (ho, Some(hi))
        } else {
            (self.check_expr(object, None)?, None)
        };
        let hobj = self.auto_deref_value(hobj, loc)?;
        if !Self::is_header_lvalue(&hobj) {
            return self.err(loc, "append/insert target must be an addressable slice");
        }
        let TyKind::Slice(elem_ty) = self.types.get(self.types.dealias(hobj.ty)).kind else {
            return self.err(loc, "append/insert target must be a slice");
        };
        if self.types.size_of(elem_ty) == SIZE_UNDEFINED {
            return self.err(
                loc,
                "cannot append/insert into slice of undefined-size elements",
            );
        }
        if self.opts.strict_const && self.is_const_lvalue(&hobj) {
            return self.err(loc, "cannot modify const slice with append/insert");
        }
        if let Some(sref) = Self::iter_subject_of(&hobj)
            && self.active_iter_slices.contains(&sref)
        {
            return self.err(loc, "cannot modify slice while iterating over it");
        }
        let val_hint = if is_multi || length.is_some() {
            Some(self.types.mk_slice(elem_ty))
        } else {
            Some(elem_ty)
        };
        let mut hval = self.check_expr(value, val_hint)?;
        if is_multi {
            let slice_ty = self.types.mk_slice(elem_ty);
            if !matches!(
                self.types.get(self.types.dealias(hval.ty)).kind,
                TyKind::Slice(_)
                    | TyKind::Array {
                        kind: ArrayKind::Bounded(_),
                        ..
                    }
            ) {
                return self.err(
                    value.loc,
                    "append/insert with '...' requires a bounded array or slice",
                );
            }
            self.coerce_in_place(&mut hval, slice_ty)?;
        } else if length.is_some() {
            let TyKind::Array {
                elem: ve,
                kind: ArrayKind::Expandable(_),
            } = self.types.get(self.types.dealias(hval.ty)).kind
            else {
                return self.err(
                    value.loc,
                    "append/insert with length requires an expandable array literal",
                );
            };
            if self.types.strip_error(ve) != self.types.strip_error(elem_ty)
                && !self.types.is_assignable(elem_ty, ve)
            {
                return self.err(value.loc, "incompatible element type in append/insert");
            }
        } else {
            self.coerce_in_place(&mut hval, elem_ty)?;
        }
        let hlen = match length {
            Some(l) => {
                let mut hl = self.check_expr(l, Some(TypeId::SIZE))?;
                self.coerce_in_place(&mut hl, TypeId::SIZE)?;
                Some(Box::new(hl))
            }
            None => None,
        };
        let res_ty = self.types.mk_tagged(vec![TypeId::VOID, TypeId::NOMEM]);
        let kind = if is_insert {
            HirExprKind::Insert {
                object: Box::new(hobj),
                index: Box::new(hidx.unwrap()),
                value: Box::new(hval),
                length: hlen,
                is_static,
                is_multi,
            }
        } else {
            HirExprKind::Append {
                object: Box::new(hobj),
                value: Box::new(hval),
                length: hlen,
                is_static,
                is_multi,
            }
        };
        Ok(HirExpr {
            loc,
            ty: res_ty,
            kind,
        })
    }

    fn check_delete(&mut self, loc: Loc, expr: &ast::Expr, is_static: bool) -> HareResult<HirExpr> {
        let hexpr = self.check_expr(expr, None)?;
        let slice_obj = match &hexpr.kind {
            HirExprKind::Index { obj, .. } | HirExprKind::Slice { obj, .. } => obj,
            _ => {
                return self.err(
                    loc,
                    "delete() requires a slice indexing or slicing expression",
                );
            }
        };
        if !Self::is_header_lvalue(slice_obj) {
            return self.err(loc, "delete() target must be an addressable slice");
        }
        let TyKind::Slice(elem_ty) = self.types.get(self.types.dealias(slice_obj.ty)).kind else {
            return self.err(loc, "delete() target must be a slice");
        };
        if self.types.size_of(elem_ty) == SIZE_UNDEFINED {
            return self.err(loc, "cannot delete from slice of undefined-size elements");
        }
        if self.opts.strict_const && self.is_const_lvalue(slice_obj) {
            return self.err(loc, "cannot delete from const slice");
        }
        if let Some(sref) = Self::iter_subject_of(slice_obj)
            && self.active_iter_slices.contains(&sref)
        {
            return self.err(loc, "cannot delete from slice while iterating over it");
        }
        Ok(HirExpr {
            loc,
            ty: TypeId::VOID,
            kind: HirExprKind::Delete {
                expr: Box::new(hexpr),
                is_static,
            },
        })
    }

    fn check_len(&mut self, loc: Loc, inner: &ast::Expr) -> HareResult<HirExpr> {
        let h = self.check_expr(inner, None)?;
        let (h, auto_deref) = self.auto_deref(h, loc)?;
        let container_ty = if auto_deref {
            match self.types.get(self.types.dealias(h.ty)).kind {
                TyKind::Pointer { referent, .. } => referent,
                _ => unreachable!(),
            }
        } else {
            h.ty
        };
        match self.types.get(self.types.dealias(container_ty)).kind {
            TyKind::Array {
                kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
                ..
            } => Ok(HirExpr {
                loc,
                ty: TypeId::SIZE,
                kind: HirExprKind::Const(ConstVal::Uint(n)),
            }),
            TyKind::Slice(_) | TyKind::Prim(ast::PrimType::Str) => {
                let target = if auto_deref {
                    HirExpr {
                        loc,
                        ty: container_ty,
                        kind: HirExprKind::Unary {
                            op: UnOp::Deref,
                            operand: Box::new(h),
                        },
                    }
                } else {
                    h
                };
                Ok(HirExpr {
                    loc,
                    ty: TypeId::SIZE,
                    kind: HirExprKind::Len(Box::new(target)),
                })
            }
            _ => self.err(loc, "len() requires a bounded array, slice, or string"),
        }
    }

    fn check_offset(&mut self, loc: Loc, inner: &ast::Expr) -> HareResult<HirExpr> {
        let h = self.check_expr(inner, None)?;
        let off = match h.kind {
            HirExprKind::Field { offset, .. } | HirExprKind::TupleIndex { offset, .. } => offset,
            _ => return self.err(loc, "offset() requires a field or tuple access expression"),
        };
        Ok(HirExpr {
            loc,
            ty: TypeId::SIZE,
            kind: HirExprKind::Const(ConstVal::Uint(off)),
        })
    }

    pub(crate) fn lower_flexible_expr(&mut self, expr: &mut HirExpr) -> TypeId {
        if self.types.is_flexible(expr.ty) {
            let concrete = self.types.default_concrete(expr.ty);
            let _ = self.retype_flexible(expr, concrete);
        }
        expr.ty
    }

    /// Lowers each expression of `e` still of a flexible type to its default
    /// type (6.6.10.5).
    pub(crate) fn default_flexible(&mut self, e: &mut HirExpr) {
        self.lower_flexible_expr(e);
        e.for_each_child_mut(&mut |c| self.default_flexible(c));
    }

    /// Converts the values yielded to or breaking `scope` to `target`, each
    /// first promoted to `hint`; a bare one gives void.
    pub(crate) fn coerce_yields(
        &mut self,
        e: &mut HirExpr,
        scope: ScopeId,
        target: TypeId,
        hint: Option<TypeId>,
    ) -> HareResult<()> {
        if let HirExprKind::Yield { target: t, value } | HirExprKind::Break { target: t, value } =
            &mut e.kind
            && *t == scope
        {
            match value {
                Some(v) => self.coerce_branch(v, target, hint)?,
                None if self.types.dealias(target) != TypeId::VOID => {
                    *value = Some(Box::new(self.void_as(e.loc, target)?));
                }
                None => {}
            }
        }
        let mut res = Ok(());
        e.for_each_child_mut(&mut |c| {
            if res.is_ok() {
                res = self.coerce_yields(c, scope, target, hint);
            }
        });
        res
    }

    /// The type of a branch of type `t` tested for assignability to `hint`:
    /// the test promotes a flexible branch (6.7.47.10, 6.11).
    pub(crate) fn hinted_type(&mut self, t: TypeId, hint: Option<TypeId>) -> TypeId {
        match hint {
            Some(h) if self.types.is_flexible(t) => self.types.promote_flexible(h, t).unwrap_or(t),
            _ => t,
        }
    }

    /// Converts a branch to its construct's result type `target`, the type
    /// the branch took from `hint` first.
    pub(crate) fn coerce_branch(
        &mut self,
        v: &mut HirExpr,
        target: TypeId,
        hint: Option<TypeId>,
    ) -> HareResult<()> {
        let t = self.hinted_type(v.ty, hint);
        if t != v.ty {
            self.coerce_in_place(v, t)?;
        }
        self.coerce_result(v, target)
    }

    /// Converts a value a construct produces to its result type `target`. A tagged
    /// value whose members the result type reduction (6.10) took into `target`
    /// converts member by member.
    pub(crate) fn coerce_result(&mut self, v: &mut HirExpr, target: TypeId) -> HareResult<()> {
        if self.types.is_tagged(v.ty) && !self.types.is_assignable(target, v.ty) {
            let td = self.types.dealias(target);
            let reduced = self.types.reduce_result(&[v.ty, td]);
            if reduced.is_some_and(|r| self.types.dealias(r) == td) {
                return self.remap_in_place(v, target);
            }
        }
        self.coerce_in_place(v, target)
    }

    /// Wraps the tagged value `v` in its conversion to `target` member by member.
    fn remap_in_place(&mut self, v: &mut HirExpr, target: TypeId) -> HareResult<()> {
        let mut pairs = Vec::new();
        for (m, t) in self.types.reduced_members(v.ty, target) {
            let Some(t) = t else {
                let (m, t) = (self.types.format_type(m), self.types.format_type(target));
                return self.internal_err(v.loc, format!("member '{m}' has no image in '{t}'"));
            };
            pairs.push((m, t));
        }
        Self::wrap_cast(v, target, Some(TagConv::Remap(pairs)));
        Ok(())
    }

    /// The value void, converted to `ty`.
    pub(crate) fn void_as(&mut self, loc: Loc, ty: TypeId) -> HareResult<HirExpr> {
        let mut v = HirExpr {
            loc,
            ty: TypeId::VOID,
            kind: HirExprKind::Const(ConstVal::Void),
        };
        self.coerce_in_place(&mut v, ty)?;
        Ok(v)
    }

    fn retype_flexible(&mut self, expr: &mut HirExpr, target: TypeId) -> HareResult<()> {
        if !self.types.is_flexible(expr.ty) {
            return Ok(());
        }
        // An integer constant's operands keep their own constant types under
        // a wider constant type: the type that settles the expression
        // retypes them in one walk, not one walk per operator of a chain.
        let iconst = |ty| matches!(self.types.get(ty).kind, TyKind::IconConst { .. });
        let only_widens = iconst(expr.ty) && iconst(target);
        let from = expr.ty;
        expr.ty = target;
        if only_widens {
            return Ok(());
        }
        match &mut expr.kind {
            HirExprKind::Const(cv) => {
                *cv = self.cast_const_val(cv.clone(), from, target, expr.loc)?;
            }
            HirExprKind::Unary { operand, .. } => {
                self.retype_flexible(operand, target)?;
            }
            HirExprKind::Binary { lhs, rhs, op }
                if !matches!(
                    op,
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
                ) =>
            {
                self.retype_flexible(lhs, target)?;
                self.retype_flexible(rhs, target)?;
            }
            // A scope of a flexible type yields it; an if branch, a switch or
            // match case, and a for loop's else branch have it.
            HirExprKind::Compound { scope, .. } => {
                let scope = *scope;
                self.coerce_yields(expr, scope, target, None)?;
            }
            HirExprKind::For { scope, else_br, .. } => {
                let scope = *scope;
                if let Some(e) = else_br {
                    self.retype_flexible(e, target)?;
                }
                self.coerce_yields(expr, scope, target, None)?;
            }
            HirExprKind::Switch { scope, cases, .. } => {
                let scope = *scope;
                for c in cases {
                    self.retype_flexible(&mut c.body, target)?;
                }
                self.coerce_yields(expr, scope, target, None)?;
            }
            HirExprKind::Match { scope, cases, .. } => {
                let scope = *scope;
                for c in cases {
                    self.retype_flexible(&mut c.body, target)?;
                }
                self.coerce_yields(expr, scope, target, None)?;
            }
            HirExprKind::If {
                then_br, else_br, ..
            }
            | HirExprKind::IfLet {
                then_br, else_br, ..
            } => {
                self.retype_flexible(then_br, target)?;
                if let Some(e) = else_br {
                    self.retype_flexible(e, target)?;
                }
            }
            _ => {
                let t = self.types.format_type(from);
                return self.internal_err(expr.loc, format!("'{t}' retyped through no operand"));
            }
        }
        Ok(())
    }

    /// The conversion a validated cast takes into, out of, or between tagged unions.
    fn cast_conv(&self, loc: Loc, from: TypeId, to: TypeId) -> HareResult<Option<TagConv>> {
        let conv = self.types.tagged_cast(to, from);
        let tagged = self.types.is_tagged(from) || self.types.is_tagged(to);
        if conv.is_none() && tagged && self.types.dealias(from) != self.types.dealias(to) {
            let (f, t) = (self.types.format_type(from), self.types.format_type(to));
            return self.internal_err(loc, format!("cast from '{f}' to '{t}' selects no member"));
        }
        Ok(conv)
    }

    fn wrap_cast_in_place(&self, expr: &mut HirExpr, target: TypeId) -> HareResult<()> {
        let conv = self.cast_conv(expr.loc, expr.ty, target)?;
        Self::wrap_cast(expr, target, conv);
        Ok(())
    }

    fn wrap_cast(expr: &mut HirExpr, target: TypeId, conv: Option<TagConv>) {
        let loc = expr.loc;
        let inner = core::mem::replace(
            expr,
            HirExpr {
                loc,
                ty: target,
                kind: HirExprKind::Const(ConstVal::Void),
            },
        );
        *expr = HirExpr {
            loc,
            ty: target,
            kind: HirExprKind::Cast {
                kind: CastKind::Cast,
                value: Box::new(inner),
                target,
                tag: None,
                conv,
            },
        };
    }

    pub(crate) fn coerce_in_place(&mut self, expr: &mut HirExpr, target: TypeId) -> HareResult<()> {
        if expr.ty == target || target == TypeId::INVALID || expr.ty == TypeId::INVALID {
            return Ok(());
        }
        if expr.ty == TypeId::NEVER || expr.ty == TypeId::UNDEFINED {
            if expr.ty == TypeId::UNDEFINED {
                expr.ty = target;
            }
            return Ok(());
        }
        if self.types.is_flexible(target) && !self.types.is_flexible(expr.ty) {
            let from = self.types.format_type(expr.ty);
            return self.internal_err(expr.loc, format!("'{from}' converted to a flexible type"));
        }
        let to_tagged = matches!(
            self.types.get(self.types.dealias(target)).kind,
            TyKind::Tagged(_)
        );
        if self.types.is_flexible(expr.ty) {
            if to_tagged && self.types.tagged_select_subtype(target, expr.ty).is_some() {
                return self.store_as_member(expr, target);
            }
            if self.types.flexible_fits(target, expr.ty) {
                self.retype_flexible(expr, target)?;
                return Ok(());
            }
        }
        if !self.types.is_assignable(target, expr.ty) {
            return self.err(
                expr.loc,
                format!(
                    "type '{}' is not assignable to '{}'",
                    self.types.format_type(expr.ty),
                    self.types.format_type(target)
                ),
            );
        }
        // Expandable array literal `[0...]` adopting bounded target `[N]T`
        if let HirExprKind::ArrayLit { expand: true, .. } = &expr.kind
            && matches!(
                self.types.get(self.types.dealias(target)).kind,
                TyKind::Array {
                    kind: ArrayKind::Bounded(_),
                    ..
                }
            )
        {
            expr.ty = target;
            return Ok(());
        }
        if to_tagged {
            return self.store_as_member(expr, target);
        }
        if self.types.dealias(expr.ty) != self.types.dealias(target) {
            self.wrap_cast_in_place(expr, target)?;
        } else {
            expr.ty = target;
        }
        Ok(())
    }

    /// Converts `expr` into the tagged union `tagged` through the member it
    /// selects (specification 6.7.47.9), so that a cast into a tagged union
    /// holds a value of exactly one of its members, or of a tagged union of
    /// its members, and constant evaluation and lowering select nothing.
    fn store_as_member(&mut self, expr: &mut HirExpr, tagged: TypeId) -> HareResult<()> {
        if let Some(m) = self.types.tagged_select_subtype(tagged, expr.ty)
            && m != expr.ty
        {
            let m_tagged = matches!(
                self.types.get(self.types.dealias(m)).kind,
                TyKind::Tagged(_)
            );
            if self.types.is_flexible(expr.ty) && !m_tagged {
                self.retype_flexible(expr, m)?;
            } else if self.types.is_assignable(m, expr.ty) {
                self.coerce_in_place(expr, m)?;
            } else {
                self.wrap_cast_in_place(expr, m)?;
            }
        }
        self.wrap_cast_in_place(expr, tagged)
    }
}
