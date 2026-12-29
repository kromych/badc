//! Error and optional payloads, captures, and propagation.

use super::super::comptime_val::*;
use super::super::{CallPos, Peer};
use super::{FnAnalyzer, LocalEntry, ResultLoc, Scope, UnwrapRef};
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

impl<'a> FnAnalyzer<'a> {
    /// `@errorCast`: error codes are global, so the operand keeps its bits
    /// under the result type, and an error becomes an error union's error.
    pub(super) fn check_error_cast(
        &mut self,
        arg: ExprId,
        dst: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        let v = self.check_expr(arg, None);
        let Some(dst) = dst else {
            self.sema
                .err(self.file, span, "@errorCast must have a known result type");
            return v;
        };
        let Some((src_set, dst_set)) = self.sema.error_cast_sets(self.file, span, v.ty, dst) else {
            return v;
        };
        // The safe modes check the error against the destination set, as
        // Zig's `zirErrorCast`; an operand whose set lies within it passes.
        let members = |s: &mut Self, t| match s.sema.types.get(t) {
            TypeKind::AnyError => None,
            _ if s.sema.collecting(t) => None,
            _ => s.sema.error_set_members(t),
        };
        let (dst_names, src_names) = (members(self, dst_set), members(self, src_set));
        let within =
            |names: &[String]| src_names.is_some_and(|s| s.iter().all(|n| names.contains(n)));
        let codes = dst_names.filter(|names| !within(names));
        let (code, v) = match codes {
            Some(_) => self.error_code_local(v, span),
            None => (None, v),
        };
        let kind = match self.sema.types.get(v.ty) {
            TypeKind::ErrorUnion { .. } => v.kind,
            _ if matches!(self.sema.types.get(dst), TypeKind::ErrorUnion { .. }) => {
                HirExprKind::ErrorUnionErr(Box::new(v))
            }
            _ => v.kind,
        };
        let result = HirExpr {
            kind,
            ty: dst,
            span,
        };
        let allow_none = matches!(self.sema.types.get(dst), TypeKind::ErrorUnion { .. });
        let codes = codes.map(|names| names.iter().map(|n| self.sema.intern_error(n)).collect());
        match code {
            Some(code) => self.checked_error_code(Some(code), allow_none, codes, result),
            None => result,
        }
    }

    /// `v`, an error set's or error union's value, held in a local: the
    /// local's initialization and error code, and the local.
    pub(super) fn error_code_local(
        &mut self,
        v: HirExpr,
        span: Span,
    ) -> (Option<(HirStmt, HirExpr)>, HirExpr) {
        let tmp = self.alloc_local(String::from("__ecode"), v.ty, false, None, span);
        let local = HirExpr {
            kind: HirExprKind::Local(tmp),
            ty: v.ty,
            span,
        };
        let code = match self.sema.types.get(v.ty) {
            TypeKind::ErrorUnion { err, .. } => HirExpr {
                kind: HirExprKind::ErrorUnionCode(Box::new(local.clone())),
                ty: *err,
                span,
            },
            _ => local.clone(),
        };
        let init = HirStmt::InitLocal {
            local: tmp,
            value: Some(v),
            span,
        };
        (Some((init, code)), local)
    }

    /// `result` after the safe modes' check of an error code: no error when
    /// `allow_none`, and `codes`, or else any error of the program.
    pub(super) fn checked_error_code(
        &mut self,
        code: Option<(HirStmt, HirExpr)>,
        allow_none: bool,
        codes: Option<Vec<u16>>,
        result: HirExpr,
    ) -> HirExpr {
        let Some((init, code)) = code else {
            return result;
        };
        let (span, ty) = (result.span, result.ty);
        let flag = |b: bool| HirExpr {
            kind: HirExprKind::Bool(b),
            ty: TypeId::BOOL,
            span,
        };
        let mut args = vec![code, flag(allow_none), flag(codes.is_none())];
        args.extend(codes.unwrap_or_default().into_iter().map(|c| HirExpr {
            kind: HirExprKind::Int(i128::from(c)),
            ty: TypeId::U16,
            span,
        }));
        let check = HirExpr {
            kind: HirExprKind::Builtin {
                op: HirBuiltinOp::CheckErrorCode,
                args,
            },
            ty: TypeId::VOID,
            span,
        };
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![init, HirStmt::Expr(check)],
                result: Some(Box::new(result)),
                ty,
                span,
            }),
            ty,
            span,
        }
    }

    /// Reports the operand `e` of `try` or `catch`, which is not an error
    /// union, unless its analysis reported an error since `diags`.
    fn expect_error_union(&mut self, e: &HirExpr, diags: usize) {
        if e.ty != TypeId::NORETURN && self.sema.reports == diags {
            let msg = format!(
                "expected error union type, found `{}`",
                self.sema.types.type_name(e.ty)
            );
            self.sema.err(self.file, e.span, msg);
        }
    }

    /// `try inner`. The operand has no result type, but in `try .f(...)` the
    /// decl literal `.f` is looked up in the result type, as in Zig.
    pub(super) fn check_try(
        &mut self,
        inner_expr: ExprId,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        let decl_call = match &self.sema.files[self.file.0 as usize]
            .ast
            .expr(inner_expr)
            .kind
        {
            &ExprKind::Call {
                callee,
                ref args,
                lparen,
            } => Some((callee, args.clone(), lparen)),
            _ => None,
        };
        let diags = self.sema.reports;
        let decl_call = decl_call.and_then(|(c, args, lparen)| {
            Some((self.decl_literal_fn(c, target_ty)?, args, lparen))
        });
        let inner = match decl_call {
            Some((key, args, lparen)) => {
                let pos = CallPos {
                    span,
                    lparen,
                    inline: None,
                    pointer_operand: false,
                };
                self.call_fn_template(&key, None, &args, None, pos)
            }
            None => self.check_expr(inner_expr, None),
        };
        // A comptime-known operand decides the branch by its value, which
        // leaves its inferred error set unresolved, as in Zig.
        let known = self.known_operand(&inner);
        let known_err = match known.map(|cv| (self.sema.types.get(cv.ty).clone(), cv.val)) {
            Some((TypeKind::ErrorUnion { payload, .. }, ComptimeVal::ErrorUnion(Ok(v)))) => {
                let h = self.comptime_to_hir(TypedComptime::new(payload, *v), None, span);
                return Self::after_operand(inner, h);
            }
            Some((TypeKind::ErrorUnion { .. }, _)) => true,
            _ => false,
        };
        if !matches!(self.sema.types.get(inner.ty), TypeKind::ErrorUnion { .. }) {
            self.expect_error_union(&inner, diags);
            return inner;
        }
        let (stmts, ok_val) = self.try_unwrap(inner, span, known_err);
        let ty = ok_val.ty;
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(ok_val)),
                ty,
                span,
            }),
            ty,
            span,
        }
    }

    /// The operand of an unwrap that Zig evaluates by reference under `&`:
    /// a place, or a `try`, `catch` or `orelse` of one, recursively.
    pub(super) fn unwrap_ref_operand(&self, e: ExprId) -> Option<UnwrapRef> {
        let ast = &self.sema.files[self.file.0 as usize].ast;
        let is_ref = |e: ExprId| {
            matches!(
                ast.expr(e).kind,
                ExprKind::Ident(_)
                    | ExprKind::Deref(_)
                    | ExprKind::Field { .. }
                    | ExprKind::Index { .. }
                    | ExprKind::UnwrapOptional(_)
            ) || self.unwrap_ref_operand(e).is_some()
        };
        match ast.expr(e).kind.clone() {
            ExprKind::Try(place) if is_ref(place) => Some((place, None)),
            ExprKind::Catch { lhs, capture, rhs } if is_ref(lhs) => {
                Some((lhs, Some((capture.map(|c| c.name), rhs))))
            }
            ExprKind::Binary {
                op: BinaryOp::Orelse,
                lhs,
                rhs,
                ..
            } if is_ref(lhs) => Some((lhs, Some((None, rhs)))),
            _ => None,
        }
    }

    /// `&(try place)`, `&(place catch rhs)` or `&(place orelse rhs)`, `place`
    /// a place or another of these, or `None` when `operand` is none of them.
    /// The address of the comptime-known `cv` in constant data, as the type
    /// `inner_target` when the result type gives the pointee one.
    pub(super) fn const_data_addr(
        &mut self,
        cv: TypedComptime,
        inner_target: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        let child_ty = inner_target.unwrap_or(cv.ty);
        let cv = self.sema.coerce_comptime(self.file, span, cv, child_ty);
        // A zero-sized comptime value cannot be recovered from its bytes.
        // Mixed aggregates still need storage for their runtime fields.
        if self.sema.comptime_only(child_ty) && self.sema.size_of(child_ty) == 0 {
            let ptr = ComptimePtr::Const {
                val: Box::new(cv.val),
                ty: child_ty,
            };
            return HirExpr {
                kind: HirExprKind::Comptime(ComptimeVal::Ptr(ptr)),
                ty: self.sema.types.intern_one_ptr(child_ty, true),
                span,
            };
        }
        // Keep the typed pointee as well as its runtime representation.
        // A pointer, or an array of strings, cannot be recovered from bytes.
        if let Some(slot) = self.sema.const_slot(&cv) {
            let global = self.decl_place_hir(slot, span);
            return HirExpr {
                kind: HirExprKind::AddrOf(Box::new(global)),
                ty: self.sema.types.intern_one_ptr(child_ty, true),
                span,
            };
        }
        let (bytes, relocs) = (self.sema).serialize_value(child_ty, &cv.val, self.file, span);
        let align = self.sema.align_of(child_ty).max(1) as usize;
        HirExpr {
            kind: HirExprKind::ConstData {
                bytes,
                align,
                relocs,
            },
            ty: self.sema.types.intern_one_ptr(child_ty, true),
            span,
        }
    }

    pub(super) fn check_addr_of_unwrap(&mut self, operand: ExprId, span: Span) -> Option<HirExpr> {
        match self.unwrap_ref_operand(operand)? {
            (place, None) => self.check_addr_of_try_place(place, span),
            (place, Some((cap, rhs))) => {
                self.check_addr_of_unwrap_place(place, cap.as_deref(), rhs, span)
            }
        }
    }

    /// The place an unwrap under `&` reads: `place_expr` itself, or what the
    /// pointer of a nested unwrap points to.
    fn check_unwrap_place(&mut self, place_expr: ExprId, span: Span) -> HirExpr {
        let Some(ptr) = self.check_addr_of_unwrap(place_expr, span) else {
            return self.check_expr(place_expr, None);
        };
        let ty = match self.sema.types.get(ptr.ty) {
            TypeKind::Pointer(p) => p.child,
            _ => return ptr,
        };
        HirExpr {
            kind: HirExprKind::Deref(Box::new(ptr)),
            ty,
            span,
        }
    }

    /// `&(place catch |capture| rhs)` or `&(place orelse rhs)`: a pointer into
    /// the payload at `place` while it holds one, else to the handler's value,
    /// as Zig takes the operand of `catch` and `orelse` by reference under `&`.
    fn check_addr_of_unwrap_place(
        &mut self,
        place_expr: ExprId,
        capture: Option<&str>,
        rhs_expr: ExprId,
        span: Span,
    ) -> Option<HirExpr> {
        let place = self.check_unwrap_place(place_expr, span);
        let (payload_ty, is_eu, err_ty) = match self.sema.types.get(place.ty) {
            TypeKind::ErrorUnion { err, payload } => (*payload, true, *err),
            TypeKind::Optional(c) => (*c, false, TypeId::ANYERROR),
            _ => return None,
        };
        // Select a known payload or handler before lowering a runtime
        // branch. A reference to the payload must outlive this expression.
        if let Some(taken) = self.unwrap_taken_branch(
            &place,
            capture,
            rhs_expr,
            &ResultLoc::Ref(None),
            span,
            !is_eu,
        ) {
            return Some(Self::after_operand(place, taken));
        }
        let holder_ty = place.ty;
        let ptr_ty = self.place_ptr_ty(&place, holder_ty, false);
        let tmp = self.alloc_local(String::from("__unwrap"), ptr_ty, false, None, span);
        let held = HirExpr {
            kind: HirExprKind::Deref(Box::new(HirExpr {
                kind: HirExprKind::Local(tmp),
                ty: ptr_ty,
                span,
            })),
            ty: holder_ty,
            span,
        };
        let mut stmts = vec![HirStmt::InitLocal {
            local: tmp,
            value: Some(HirExpr {
                kind: HirExprKind::AddrOf(Box::new(place)),
                ty: ptr_ty,
                span,
            }),
            span,
        }];
        let (cond, payload) = if is_eu {
            let err = self.alloc_local(
                capture.unwrap_or("__unwrap_err").into(),
                err_ty,
                false,
                None,
                span,
            );
            stmts.push(HirStmt::InitLocal {
                local: err,
                value: Some(HirExpr {
                    kind: HirExprKind::ErrorUnionCode(Box::new(held.clone())),
                    ty: err_ty,
                    span,
                }),
                span,
            });
            self.scopes.push(Scope::new());
            if let Some(name) = capture {
                let entry = LocalEntry::Runtime {
                    id: err,
                    ty: err_ty,
                    comptime_val: None,
                };
                self.bind_local(String::from(name), entry);
            }
            let code = HirExpr {
                kind: HirExprKind::Cast {
                    kind: HirCastKind::IntToInt,
                    operand: Box::new(HirExpr {
                        kind: HirExprKind::Local(err),
                        ty: err_ty,
                        span,
                    }),
                },
                ty: TypeId::U16,
                span,
            };
            let zero = HirExpr {
                kind: HirExprKind::Int(0),
                ty: TypeId::U16,
                span,
            };
            let cond = HirExpr {
                kind: HirExprKind::Binary {
                    op: HirBinOp::Eq,
                    lhs: Box::new(code),
                    rhs: Box::new(zero),
                },
                ty: TypeId::BOOL,
                span,
            };
            let payload = HirExpr {
                kind: HirExprKind::ErrorUnionPayload(Box::new(held)),
                ty: payload_ty,
                span,
            };
            (cond, payload)
        } else {
            self.scopes.push(Scope::new());
            let cond = self.non_null_hir(held.clone(), false, span);
            (cond, self.payload_hir(held, payload_ty, false, span))
        };
        let handler = self.check_expr_rl(rhs_expr, &ResultLoc::Ref(None));
        self.scopes.pop();
        let then_ptr = self.payload_addr(payload, holder_ty, span);
        let (else_ptr, res_ty) = if handler.ty == TypeId::NORETURN {
            (handler, then_ptr.ty)
        } else {
            let then_peer = Peer::typed(then_ptr.ty, Some(self.expr_span(place_expr)));
            let else_peer = Peer::typed(handler.ty, Some(self.expr_span(rhs_expr)));
            let res_ty = self.peer(span, then_peer, else_peer);
            (self.coerce_hir(handler, res_ty), res_ty)
        };
        let then_ptr = self.coerce_hir(then_ptr, res_ty);
        let result = HirExpr {
            kind: HirExprKind::If {
                cond: Box::new(cond),
                then_expr: Box::new(then_ptr),
                else_expr: Some(Box::new(else_ptr)),
            },
            ty: res_ty,
            span,
        };
        Some(HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(result)),
                ty: res_ty,
                span,
            }),
            ty: res_ty,
            span,
        })
    }

    /// `&(try place)`: the address of the payload of the error union at `place`,
    /// which the check reads through a pointer rather than a copy.
    fn check_addr_of_try_place(&mut self, place_expr: ExprId, span: Span) -> Option<HirExpr> {
        let place = self.check_unwrap_place(place_expr, span);
        if !matches!(self.sema.types.get(place.ty), TypeKind::ErrorUnion { .. }) {
            return None;
        }
        let ptr_ty = self.place_ptr_ty(&place, place.ty, false);
        let ptr = HirExpr {
            kind: HirExprKind::AddrOf(Box::new(place)),
            ty: ptr_ty,
            span,
        };
        let (stmts, ok_val) = self.try_unwrap(ptr, span, false);
        let addr_ty = self.place_ptr_ty(&ok_val, ok_val.ty, false);
        let addr = HirExpr {
            kind: HirExprKind::AddrOf(Box::new(ok_val)),
            ty: addr_ty,
            span,
        };
        Some(HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(addr)),
                ty: addr_ty,
                span,
            }),
            ty: addr_ty,
            span,
        })
    }

    /// The statements of `try` that return the error of the error union `held`
    /// holds, or of the one it points to, and the payload they leave;
    /// `known_err` when `held` is known to hold an error.
    fn try_unwrap(
        &mut self,
        held: HirExpr,
        span: Span,
        known_err: bool,
    ) -> (Vec<HirStmt>, HirExpr) {
        let by_ptr = match self.sema.types.get(held.ty) {
            TypeKind::Pointer(p) => Some(p.child),
            _ => None,
        };
        let eu_ty = by_ptr.unwrap_or(held.ty);
        self.sema.note_error_flow(eu_ty, self.ret_ty);
        let (payload_ty, err_ty) = match self.sema.types.get(eu_ty).clone() {
            TypeKind::ErrorUnion { payload, err } => (payload, err),
            _ => (TypeId::VOID, TypeId::ANYERROR),
        };
        let inner = held;
        let tmp = self.alloc_local(String::from("__try"), inner.ty, false, None, span);
        let holder = |s: &Self| {
            let local = HirExpr {
                kind: HirExprKind::Local(tmp),
                ty: s.locals[tmp.0 as usize].ty,
                span,
            };
            if by_ptr.is_some() {
                HirExpr {
                    kind: HirExprKind::Deref(Box::new(local)),
                    ty: eu_ty,
                    span,
                }
            } else {
                local
            }
        };
        let err_code = self.alloc_local(
            String::from("__try_err"),
            TypeId::ANYERROR,
            false,
            None,
            span,
        );

        let init = HirStmt::InitLocal {
            local: tmp,
            value: Some(inner),
            span,
        };
        // With no error possible the error path, and the errdefers it runs,
        // are not analyzed.
        if !known_err && self.sema.error_set_empty(err_ty) {
            let ok_val = HirExpr {
                kind: HirExprKind::ErrorUnionPayload(Box::new(holder(self))),
                ty: payload_ty,
                span,
            };
            return (vec![init], ok_val);
        }
        let mut stmts = vec![
            init,
            HirStmt::InitLocal {
                local: err_code,
                value: Some(HirExpr {
                    kind: HirExprKind::ErrorUnionCode(Box::new(holder(self))),
                    ty: TypeId::ANYERROR,
                    span,
                }),
                span,
            },
        ];

        // On error: run defers & errdefers in exact LIFO order, then return ErrorUnionErr(err_code)
        let mut err_stmts = Vec::new();
        self.emit_cleanups_lifo(0, Some(err_code), false, span, &mut err_stmts);
        let ret_err = HirExpr {
            kind: HirExprKind::ErrorUnionErr(Box::new(HirExpr {
                kind: HirExprKind::Local(err_code),
                ty: TypeId::ANYERROR,
                span,
            })),
            ty: self.ret_ty,
            span,
        };
        let leave = self.leave_fn(Some(Box::new(ret_err)), span);
        err_stmts.push(HirStmt::Expr(leave));

        let cond = HirExpr {
            kind: HirExprKind::Binary {
                op: HirBinOp::Ne,
                lhs: Box::new(HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntToInt,
                        operand: Box::new(HirExpr {
                            kind: HirExprKind::Local(err_code),
                            ty: TypeId::ANYERROR,
                            span,
                        }),
                    },
                    ty: TypeId::U16,
                    span,
                }),
                rhs: Box::new(HirExpr {
                    kind: HirExprKind::Int(0),
                    ty: TypeId::U16,
                    span,
                }),
            },
            ty: TypeId::BOOL,
            span,
        };

        stmts.push(HirStmt::Expr(HirExpr {
            kind: HirExprKind::If {
                cond: Box::new(cond),
                then_expr: Box::new(HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: err_stmts,
                        result: None,
                        ty: TypeId::VOID,
                        span,
                    }),
                    ty: TypeId::VOID,
                    span,
                }),
                else_expr: None,
            },
            ty: TypeId::VOID,
            span,
        }));

        let ok_val = HirExpr {
            kind: HirExprKind::ErrorUnionPayload(Box::new(holder(self))),
            ty: payload_ty,
            span,
        };
        (stmts, ok_val)
    }

    /// What `&place` takes from `e`: from the local or global it names, the
    /// pointer it is reached through, and the fields and elements on the way.
    pub(super) fn place_attrs(&self, e: &HirExpr) -> PlaceAttrs {
        let t = &self.sema.types;
        let through = |ty: TypeId| t.pointee_place(ty);
        match &e.kind {
            HirExprKind::Deref(p) => through(p.ty).unwrap_or_default(),
            HirExprKind::Local(lid) => {
                let l = &self.locals[lid.0 as usize];
                let (is_const, align) = (!l.is_var, l.align);
                PlaceAttrs {
                    is_const,
                    align,
                    ..Default::default()
                }
            }
            HirExprKind::Global(g) => {
                let g = &self.sema.hir_globals[g.0 as usize];
                let (is_const, align) = (g.is_const, g.align);
                PlaceAttrs {
                    is_const,
                    align,
                    ..Default::default()
                }
            }
            HirExprKind::Field { base, field_idx } => {
                let (holder, b) = match t.get(base.ty) {
                    TypeKind::Pointer(p) => (p.child, through(base.ty).unwrap_or_default()),
                    _ => (base.ty, self.place_attrs(base)),
                };
                t.field_place(b, holder, *field_idx)
            }
            HirExprKind::Index { base, index } => {
                let index = match index.kind {
                    HirExprKind::Int(i) => u64::try_from(i).ok(),
                    _ => None,
                };
                let b = through(base.ty).unwrap_or_else(|| self.place_attrs(base));
                // A lane of packed lanes lies in the bits of the vector.
                if let (Some(w), Some(k)) = (t.packed_lanes(base.ty), index) {
                    let host = b.packed.unwrap_or(PackedOffset {
                        host_size: t.size_of(base.ty) as u16,
                        bit_offset: 0,
                    });
                    let packed = Some(PackedOffset {
                        bit_offset: host.bit_offset + (k as u32 * w) as u16,
                        ..host
                    });
                    let align = Some(b.align.unwrap_or(t.align_of(base.ty)));
                    return PlaceAttrs { align, packed, ..b };
                }
                t.elem_place(b, e.ty, index)
            }
            HirExprKind::UnionPayload {
                base, field_idx, ..
            } => t.field_place(self.place_attrs(base), base.ty, *field_idx),
            HirExprKind::ErrorUnionPayload(base) | HirExprKind::OptionalUnwrap { base, .. } => {
                self.place_attrs(base)
            }
            HirExprKind::SlicePtr(base) | HirExprKind::SliceLen(base) => PlaceAttrs {
                align: None,
                ..self.place_attrs(base)
            },
            // Any other value is a temporary, whose address Zig's `analyzeRef`
            // gives a `*const` pointer.
            _ => PlaceAttrs {
                is_const: true,
                ..Default::default()
            },
        }
    }

    /// The type of `&place` for a place of type `child`, `const` also when
    /// `want_const`.
    pub(super) fn place_ptr_ty(
        &mut self,
        place: &HirExpr,
        child: TypeId,
        want_const: bool,
    ) -> TypeId {
        let mut attrs = self.place_attrs(place);
        attrs.is_const |= want_const;
        self.sema.types.place_ptr(child, attrs)
    }

    /// `&place`, of the type that the place gives it.
    pub(super) fn addr_of(&mut self, place: HirExpr, span: Span) -> HirExpr {
        HirExpr {
            ty: self.place_ptr_ty(&place, place.ty, false),
            kind: HirExprKind::AddrOf(Box::new(place)),
            span,
        }
    }

    /// The address of `payload`, which is read from an optional or an error
    /// union of type `holder`, as a `|*x|` capture, `catch`, or `orelse` gives it.
    pub(super) fn payload_addr(&mut self, payload: HirExpr, holder: TypeId, span: Span) -> HirExpr {
        let attrs = self.place_attrs(&payload);
        let attrs = self.sema.types.payload_place(attrs, holder);
        HirExpr {
            ty: self.sema.types.place_ptr(payload.ty, attrs),
            kind: HirExprKind::AddrOf(Box::new(payload)),
            span,
        }
    }

    /// `lhs catch |capture| rhs` or `lhs orelse rhs` when `lhs` is
    /// comptime-known: only the branch it takes is analyzed, as Zig's
    /// branch on the operand analyzes it, the payload or the handler with
    /// its own type, `capture` holding the comptime-known error.
    pub(super) fn unwrap_taken_branch(
        &mut self,
        lhs: &HirExpr,
        capture: Option<&str>,
        rhs_expr: ExprId,
        rl: &ResultLoc,
        span: Span,
        optional: bool,
    ) -> Option<HirExpr> {
        let target_ty = rl.ty();
        let cv = self
            .known_operand(lhs)
            .filter(|v| !self.sema.null_unknown(&v.val))?;
        let cv = if optional {
            self.sema.c_pointer_optional(cv)
        } else {
            cv
        };
        match (self.sema.types.get(cv.ty).clone(), cv.val) {
            (TypeKind::ErrorUnion { payload, .. }, ComptimeVal::ErrorUnion(Ok(v)))
            | (TypeKind::Optional(payload), ComptimeVal::Optional(Some(v))) => {
                let value = TypedComptime::new(payload, *v);
                Some(match rl {
                    ResultLoc::Ref(_) => self.const_data_addr(value, None, span),
                    _ => self.comptime_to_hir(value, target_ty, span),
                })
            }
            (TypeKind::ErrorUnion { err, .. }, ComptimeVal::ErrorUnion(Err(code))) => {
                self.scopes.push(Scope::new());
                if let Some(name) = capture {
                    let e = TypedComptime::new(err, ComptimeVal::Error(code));
                    self.bind_local(String::from(name), LocalEntry::Comptime(e));
                }
                let handler = self.check_expr_rl(rhs_expr, rl);
                self.scopes.pop();
                Some(handler)
            }
            (TypeKind::Optional(_), ComptimeVal::Optional(None)) => {
                Some(self.check_expr_rl(rhs_expr, rl))
            }
            _ => None,
        }
    }

    pub(super) fn check_catch(
        &mut self,
        lhs_expr: ExprId,
        capture: Option<&str>,
        rhs_expr: ExprId,
        rl: &ResultLoc,
        span: Span,
    ) -> HirExpr {
        let target_ty = rl.ty();
        let diags = self.sema.reports;
        let lhs = self.check_expr(lhs_expr, None);
        if let Some(taken) = self.unwrap_taken_branch(&lhs, capture, rhs_expr, rl, span, false) {
            return Self::after_operand(lhs, taken);
        }
        let (err_ty, payload_ty) = match self.sema.types.get(lhs.ty).clone() {
            TypeKind::ErrorUnion { err, payload } => (err, payload),
            // An error set is always an error: as Zig's `is_non_err` decides
            // at compile time, only the handler is analyzed, which no capture
            // takes the error code into.
            TypeKind::ErrorSet(_) | TypeKind::AnyError if capture.is_none() => {
                let rhs = self.check_expr_rl(rhs_expr, rl);
                return HirExpr {
                    ty: rhs.ty,
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: vec![HirStmt::Expr(lhs)],
                        ty: rhs.ty,
                        result: Some(Box::new(rhs)),
                        span,
                    }),
                    span,
                };
            }
            _ => {
                self.expect_error_union(&lhs, diags);
                return lhs;
            }
        };
        // With no error possible the handler is not analyzed.
        if self.sema.error_set_empty(err_ty) {
            return HirExpr {
                kind: HirExprKind::ErrorUnionPayload(Box::new(lhs)),
                ty: payload_ty,
                span,
            };
        }
        let tmp = self.alloc_local(String::from("__catch"), lhs.ty, false, None, span);
        let payload = HirExpr {
            kind: HirExprKind::ErrorUnionPayload(Box::new(HirExpr {
                kind: HirExprKind::Local(tmp),
                ty: lhs.ty,
                span,
            })),
            ty: payload_ty,
            span,
        };
        let payload = self.check_branch(payload, rl.ty());
        let payload_ty = payload.ty;
        let err_local = self.alloc_local(
            capture.unwrap_or("__catch_err").into(),
            err_ty,
            false,
            None,
            span,
        );

        self.scopes.push(Scope::new());
        if let Some(cname) = capture {
            self.bind_local(
                String::from(cname),
                LocalEntry::Runtime {
                    id: err_local,
                    ty: err_ty,
                    comptime_val: None,
                },
            );
        }
        // `catch unreachable` reports the error, as Zig's `maybeErrorUnwrap`.
        let rhs_ast = &self.sema.files[self.file.0 as usize]
            .ast
            .expr(rhs_expr)
            .kind;
        let rhs = match (capture, rhs_ast) {
            (None, ExprKind::Unreachable) => HirExpr {
                kind: HirExprKind::Builtin {
                    op: HirBuiltinOp::UnwrapErrorPanic,
                    args: vec![HirExpr {
                        kind: HirExprKind::Local(err_local),
                        ty: err_ty,
                        span,
                    }],
                },
                ty: TypeId::NORETURN,
                span,
            },
            _ => {
                let at = Some(self.expr_span(lhs_expr));
                let r = self.check_err_handler(rhs_expr, capture, Peer::typed(payload_ty, at), rl);
                self.check_branch(r, rl.ty())
            }
        };
        self.scopes.pop();

        let discard = *rl == ResultLoc::Discard;
        let res_ty = if discard {
            TypeId::VOID
        } else if rhs.ty == TypeId::NORETURN {
            payload_ty
        } else {
            let l_peer = self.peer_of(&payload, self.expr_span(lhs_expr));
            let r_peer = self.peer_of(&rhs, self.expr_span(rhs_expr));
            self.merge_type(target_ty, span, l_peer, r_peer)
        };
        let ok_val = match discard {
            true => self.discard_value(payload),
            false => self.coerce_hir(payload, res_ty),
        };
        let rhs_c = if rhs.ty == TypeId::NORETURN {
            rhs
        } else {
            self.coerce_hir(rhs, res_ty)
        };

        let cond = HirExpr {
            kind: HirExprKind::Binary {
                op: HirBinOp::Eq,
                lhs: Box::new(HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntToInt,
                        operand: Box::new(HirExpr {
                            kind: HirExprKind::Local(err_local),
                            ty: err_ty,
                            span,
                        }),
                    },
                    ty: TypeId::U16,
                    span,
                }),
                rhs: Box::new(HirExpr {
                    kind: HirExprKind::Int(0),
                    ty: TypeId::U16,
                    span,
                }),
            },
            ty: TypeId::BOOL,
            span,
        };

        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![
                    HirStmt::InitLocal {
                        local: tmp,
                        value: Some(lhs),
                        span,
                    },
                    HirStmt::InitLocal {
                        local: err_local,
                        value: Some(HirExpr {
                            kind: HirExprKind::ErrorUnionCode(Box::new(HirExpr {
                                kind: HirExprKind::Local(tmp),
                                ty: self.locals[tmp.0 as usize].ty,
                                span,
                            })),
                            ty: err_ty,
                            span,
                        }),
                        span,
                    },
                ],
                result: Some(Box::new(HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(cond),
                        then_expr: Box::new(ok_val),
                        else_expr: Some(Box::new(rhs_c)),
                    },
                    ty: res_ty,
                    span,
                })),
                ty: res_ty,
                span,
            }),
            ty: res_ty,
            span,
        }
    }
}
