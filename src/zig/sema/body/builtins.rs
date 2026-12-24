//! Runtime builtins, operand checks, and lowering to HIR.

use super::super::atomic::Atomic;
use super::super::comptime_val::*;
use super::super::eval::EvalEnv;
use super::super::options;
use super::super::{EvalSite, Peer};
use super::{FnAnalyzer, literal_val};
use crate::badc_codegen::softfloat::F128;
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
    /// `@ptrCast`, `@alignCast`, `@constCast` and `@volatileCast`.
    fn check_ptr_cast(
        &mut self,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        // As AstGen's `ptrCast`, a chain of only `@constCast` and
        // `@volatileCast` takes no result type: its value has the
        // operand's type without those qualifiers.
        let no_dest = matches!(name, "constCast" | "volatileCast")
            && !self.sema.ptr_cast_chain_has_dest(self.file, args[0]);
        let dst_raw = match no_dest {
            true => None,
            false => self.sema.cast_dest(name, target_ty),
        };
        // As AstGen's `ptrCast`, the chain's innermost operand takes no
        // result type; a cast in the chain takes the chain's.
        let chained = match &self.sema.files[self.file.0 as usize].ast.expr(args[0]).kind {
            ExprKind::BuiltinCall { name, .. } => matches!(
                name.as_str(),
                "ptrCast"
                    | "alignCast"
                    | "constCast"
                    | "volatileCast"
                    | "addrSpaceCast"
                    | "fieldParentPtr"
            ),
            _ => false,
        };
        let inner_target = match matches!(name, "alignCast" | "constCast" | "volatileCast") {
            true => dst_raw.filter(|_| chained),
            false => None,
        };
        let v = self.check_expr(args[0], inner_target);
        // With no result type, `@constCast` and `@volatileCast` drop their qualifier.
        let own = match name {
            "constCast" => self.sema.types.without_qualifier(v.ty, true),
            "volatileCast" => self.sema.types.without_qualifier(v.ty, false),
            _ => v.ty,
        };
        let dst = if !matches!(self.sema.types.get(v.ty), TypeKind::Optional(_)) {
            self.unwrap_rls_target(dst_raw).unwrap_or(own)
        } else {
            dst_raw.unwrap_or(own)
        };
        if !no_dest {
            self.sema.ensure_pointee_layout(v.ty);
            self.sema.ensure_pointee_layout(dst);
        }
        let slice_len = (name == "ptrCast")
            .then(|| self.ptr_cast_slice_len(v.ty, dst, span))
            .flatten();
        let (ptr_ty, len) = match slice_len {
            Some((many, len)) => (many, Some(len)),
            None => (dst, None),
        };
        let ptr = HirExpr {
            kind: HirExprKind::Cast {
                kind: HirCastKind::PtrCast,
                operand: Box::new(v),
            },
            ty: ptr_ty,
            span,
        };
        let Some(len) = len else {
            return ptr;
        };
        let len = HirExpr {
            kind: HirExprKind::Int(i128::from(len)),
            ty: TypeId::USIZE,
            span,
        };
        HirExpr {
            kind: HirExprKind::SliceInit {
                ptr: Box::new(ptr),
                len: Box::new(len),
            },
            ty: dst,
            span,
        }
    }

    /// `@setRuntimeSafety`, `@setFloatMode`, `@branchHint`, and `@prefetch`,
    /// whose options are comptime-known.
    fn check_option_builtin(&mut self, name: &str, args: &[ExprId], span: Span) -> Option<HirExpr> {
        let opt = match name {
            "setRuntimeSafety" => options::RUNTIME_SAFETY,
            "setFloatMode" => options::FLOAT_MODE,
            "branchHint" => options::BRANCH_HINT,
            "prefetch" => options::PREFETCH_OPTIONS,
            _ => return None,
        };
        let ptr = (name == "prefetch").then(|| self.check_expr(args[0], None));
        if let Some(p) = &ptr
            && !matches!(self.sema.types.get(p.ty), TypeKind::Pointer(_))
        {
            let found = self.sema.types.type_name(p.ty);
            let msg = format!("expected pointer, found `{found}`");
            self.sema.err(self.file, self.expr_span(args[0]), msg);
        }
        let Some(cv) = self.option_operand(*args.last()?, opt) else {
            return Some(self.void_expr(span));
        };
        if let (ComptimeVal::Bool(on), "setRuntimeSafety") = (&cv.val, name) {
            if *on {
                self.sema.panic_namespace();
            }
            let on = HirExpr {
                kind: HirExprKind::Bool(*on),
                ty: TypeId::BOOL,
                span,
            };
            let op = HirBuiltinOp::SetRuntimeSafety;
            let kind = HirExprKind::Builtin { op, args: vec![on] };
            return Some(HirExpr {
                kind,
                ty: TypeId::VOID,
                span,
            });
        }
        let Some(ptr) = ptr else {
            return Some(self.void_expr(span));
        };
        let stmts = vec![HirStmt::Expr(ptr)];
        let (label, result, ty) = (None, None, TypeId::VOID);
        let block = HirBlock {
            label,
            stmts,
            result,
            ty,
            span,
        };
        Some(HirExpr {
            kind: HirExprKind::Block(block),
            ty,
            span,
        })
    }

    pub(super) fn check_builtin(
        &mut self,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        if let Some(h) = self.check_option_builtin(name, args, span) {
            return h;
        }
        let env = self.current_comptime_env();
        // Purely comptime builtins:
        match name {
            _ if super::super::reify::is_reflection_builtin(name)
                || (matches!(
                    name,
                    "atomicLoad" | "atomicStore" | "atomicRmw" | "cmpxchgStrong" | "cmpxchgWeak"
                ) && self.comptime_var_dest(args[1]).is_some())
                || matches!(
                    name,
                    "embedFile"
                        | "compileError"
                        | "compileLog"
                        | "export"
                        | "extern"
                        | "setEvalBranchQuota"
                        | "src"
                        | "disableInstrumentation"
                        | "disableIntrinsics"
                ) =>
            {
                let mut frame = super::super::eval::EvalFrame::new(&env);
                let diags = self.sema.reports;
                self.sema.comptime_stop = None;
                if let Some(cv) = self.sema.eval_comptime_builtin(
                    EvalSite {
                        file: self.file,
                        cid: self.cid,
                        span,
                    },
                    &mut frame,
                    name,
                    args,
                    target_ty,
                ) {
                    return self.comptime_to_hir(cv, target_ty, span);
                }
                if self.sema.reports == diags {
                    let msg = "unable to resolve comptime value";
                    self.sema.err_comptime_failed(self.file, span, msg);
                }
                self.void_expr(span)
            }
            "inComptime" => HirExpr {
                kind: HirExprKind::Bool(false),
                ty: TypeId::BOOL,
                span,
            },
            "call" => self.check_call_builtin(args, target_ty, span),
            "wasmMemorySize" | "wasmMemoryGrow" => {
                let site = EvalSite {
                    file: self.file,
                    cid: self.cid,
                    span,
                };
                let Some(index) = self.sema.wasm_memory_index(site, &env, name, args[0]) else {
                    return self.void_expr(span);
                };
                let index = HirExpr {
                    kind: HirExprKind::Int(index),
                    ty: TypeId::U32,
                    span: self.expr_span(args[0]),
                };
                let (op, ty, args) = if name == "wasmMemorySize" {
                    (HirBuiltinOp::WasmMemorySize, TypeId::USIZE, vec![index])
                } else {
                    let d = self.check_expr(args[1], Some(TypeId::USIZE));
                    let delta = self.coerce_value(args[1], d, TypeId::USIZE);
                    (
                        HirBuiltinOp::WasmMemoryGrow,
                        TypeId::ISIZE,
                        vec![index, delta],
                    )
                };
                HirExpr {
                    kind: HirExprKind::Builtin { op, args },
                    ty,
                    span,
                }
            }
            "as" => {
                let dst = args
                    .first()
                    .and_then(|&a| self.sema.eval_type_expr(self.file, self.cid, &env, a))
                    .unwrap_or(TypeId::VOID);
                match args.get(1) {
                    Some(&a) => {
                        let val = self.check_expr(a, Some(dst));
                        self.coerce_value(a, val, dst)
                    }
                    None => self.void_expr(span),
                }
            }
            "field" => {
                let fname = args
                    .get(1)
                    .and_then(|&a| {
                        self.sema
                            .eval_comptime_expr(self.file, self.cid, &env, a, None)
                    })
                    .and_then(|cv| cv.val.as_bytes(&self.sema.heap, &self.sema.types))
                    .and_then(|b| String::from_utf8(b).ok())
                    .unwrap_or_default();
                if let Some(&base_e) = args.first() {
                    let name_at = args.get(1).map_or(span, |&a| self.expr_span(a));
                    return self.check_field(base_e, (&fname, name_at), target_ty, span);
                }
                self.void_expr(span)
            }
            "unionInit" => self.check_union_init(args, span),
            "intCast" => {
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(TypeId::I64);
                let v = self.check_expr(args[0], None);
                if let HirExprKind::Int(iv) = v.kind {
                    self.sema.check_int_fits(self.file, span, iv, v.ty, dst);
                    let wrapped = if let Some((signed, bits)) = self.sema.types.int_info(dst) {
                        wrap_int(iv, signed, bits)
                    } else {
                        iv
                    };
                    return HirExpr {
                        kind: HirExprKind::Int(wrapped),
                        ty: dst,
                        span,
                    };
                }
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntCast,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            // Error return traces are off (`builtin.have_error_return_tracing`).
            "errorReturnTrace" => {
                let st = self.sema.std_builtin_type("StackTrace");
                let ty = st.map_or(TypeId::NULL, |st| {
                    let p = self.sema.types.intern_one_ptr(st, false);
                    self.sema.types.intern_optional(p)
                });
                let null = HirExpr {
                    kind: HirExprKind::Null,
                    ty: TypeId::NULL,
                    span,
                };
                self.coerce_hir(null, ty)
            }
            "truncate" => {
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(TypeId::U8);
                // A `comptime_int` operand, of any width, truncates at comptime.
                if let Some(cv) = self.try_eval_comptime(args[0], None)
                    && cv.ty == TypeId::COMPTIME_INT
                    && let Some(v) = int_value(&self.sema.types, &cv.val, cv.ty)
                    && let Some(t) = int_of_type(&self.sema.types, &v, dst, true)
                {
                    return self.comptime_to_hir(TypedComptime::new(dst, t), Some(dst), span);
                }
                let v = self.check_expr(args[0], None);
                if let HirExprKind::Int(iv) = v.kind {
                    let wrapped = if let Some((signed, bits)) = self.sema.types.int_info(dst) {
                        wrap_int(iv, signed, bits)
                    } else {
                        iv
                    };
                    return HirExpr {
                        kind: HirExprKind::Int(wrapped),
                        ty: dst,
                        span,
                    };
                }
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::Truncate,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "floatCast" => {
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(TypeId::F64);
                let v = self.check_expr(args[0], None);
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::FloatToFloat,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "floatFromInt" | "intToFloat" => {
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(TypeId::F64);
                let v = self.check_expr(args[0], None);
                // A comptime-known integer converts at compile time, as Zig's
                // `floatFromIntAdvanced`, to the nearest value.
                let known = match &v.kind {
                    HirExprKind::Int(i) => int_value(&self.sema.types, &ComptimeVal::Int(*i), v.ty),
                    HirExprKind::WideInt(b) => Some(b.clone()),
                    _ => None,
                };
                if let Some(b) = known.filter(|_| self.sema.types.is_float(dst)) {
                    let fmt = float_format(&self.sema.types, dst);
                    return self.float_lit(F128::from_big(&b, fmt), dst, span);
                }
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntToFloat,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "intFromFloat" => {
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(TypeId::I64);
                let v = self.check_expr(args[0], None);
                if !self.sema.check_float_operand(self.file, v.span, v.ty) {
                    return self.void_expr(span);
                }
                if v.ty == TypeId::COMPTIME_INT && self.sema.types.is_int(dst) {
                    return self.coerce_hir(v, dst);
                }
                if let HirExprKind::Float(fv) = v.kind
                    && self.sema.types.is_int(dst)
                {
                    return match self.sema.int_from_float(self.file, span, fv, dst, false) {
                        Some(val) => self.comptime_to_hir(TypedComptime::new(dst, val), None, span),
                        None => self.void_expr(span),
                    };
                }
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::FloatToInt,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "intFromBool" => {
                // A vector of `bool` converts lane by lane to a vector of `u1`.
                let v = self.check_expr(args[0], Some(TypeId::BOOL));
                let (v, ty) = match self.sema.types.get(v.ty).clone() {
                    TypeKind::Vector(vt) if vt.child == TypeId::BOOL => {
                        (v, self.sema.types.intern_vector(vt.len, TypeId::U1))
                    }
                    _ => (self.coerce_value(args[0], v, TypeId::BOOL), TypeId::U1),
                };
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::BoolToInt,
                        operand: Box::new(v),
                    },
                    ty,
                    span,
                }
            }
            "intFromEnum" | "backingInt" => {
                let mut v = self.check_expr(args[0], None);
                if let TypeKind::Union(u) = self.sema.types.get(v.ty).clone()
                    && let Some(tty) = u.tag_ty
                {
                    v = HirExpr {
                        kind: HirExprKind::UnionTag(Box::new(v)),
                        ty: tty,
                        span,
                    };
                }
                let dst = self
                    .sema
                    .types
                    .backing_int_of(v.ty)
                    .or(target_ty)
                    .unwrap_or(TypeId::I64);
                let kind = if matches!(
                    self.sema.types.get(v.ty),
                    TypeKind::Struct(_) | TypeKind::Union(_)
                ) {
                    HirCastKind::BitCast
                } else {
                    HirCastKind::IntToInt
                };
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "enumFromInt" | "fromBackingInt" => {
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(TypeId::I64);
                self.sema.ensure_type_laid_out(dst);
                // `@fromBackingInt` coerces its operand to the backing integer.
                let backing = (name == "fromBackingInt")
                    .then(|| self.sema.types.backing_int_of(dst))
                    .flatten();
                let v = self.check_expr(args[0], backing);
                let v = match backing {
                    Some(b) => self.coerce_value(args[0], v, b),
                    None => v,
                };
                let kind = match self.sema.types.get(dst) {
                    TypeKind::Struct(_) | TypeKind::Union(_) => HirCastKind::BitCast,
                    TypeKind::Enum(_) => HirCastKind::EnumFromInt,
                    _ => HirCastKind::IntToInt,
                };
                if name == "enumFromInt"
                    && let Some(val) = self
                        .const_value(&v)
                        .map(|n| TypedComptime::new(v.ty, n))
                        .or_else(|| self.try_eval_comptime(args[0], None))
                {
                    self.sema.enum_from_int(self.file, span, dst, val);
                }
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "intFromError" => {
                let v = self.check_expr(args[0], None);
                if let Some(code) = self.sema.sole_error_code(v.ty) {
                    return HirExpr {
                        kind: HirExprKind::Int(code),
                        ty: TypeId::U16,
                        span,
                    };
                }
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntToInt,
                        operand: Box::new(v),
                    },
                    ty: TypeId::U16,
                    span,
                }
            }
            "errorFromInt" => {
                let v = self.check_expr(args[0], Some(TypeId::U16));
                let v = self.coerce_value(args[0], v, TypeId::U16);
                let (code, local) = self.error_code_local(v, span);
                let cast = HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntToInt,
                        operand: Box::new(local),
                    },
                    ty: TypeId::ANYERROR,
                    span,
                };
                self.checked_error_code(code, false, None, cast)
            }
            "errorCast" => self.check_error_cast(args[0], target_ty, span),
            "ptrCast" | "alignCast" | "constCast" | "volatileCast" => {
                self.check_ptr_cast(name, args, target_ty, span)
            }
            "intFromPtr" => {
                let v = self.check_expr(args[0], None);
                let ty = self.sema.int_from_ptr_type(v.ty);
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::PtrToInt,
                        operand: Box::new(v),
                    },
                    ty,
                    span,
                }
            }
            "ptrFromInt" => {
                let dst = self
                    .sema
                    .cast_dest(name, target_ty)
                    .unwrap_or(self.sema.types.intern_one_ptr(TypeId::U8, false));
                self.sema.ensure_pointee_layout(dst);
                let v = self.check_expr(args[0], Some(TypeId::USIZE));
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::PtrFromInt,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "bitCast" => {
                let v = self.check_expr(args[0], None);
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(v.ty);
                let at = self.sema.files[self.file.0 as usize].ast.expr(args[0]).span;
                self.sema.check_bitcast(self.file, span, at, v.ty, dst);
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::BitCast,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "fieldParentPtr" => {
                // `@fieldParentPtr("field_name", field_ptr)`
                let fname = self
                    .sema
                    .eval_comptime_expr(self.file, self.cid, &env, args[0], None)
                    .and_then(|cv| cv.val.as_bytes(&self.sema.heap, &self.sema.types))
                    .and_then(|b| String::from_utf8(b).ok())
                    .unwrap_or_default();
                let ptr = self.check_expr(args[1], None);
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(ptr.ty);
                let parent_ty = match self.sema.types.get(dst) {
                    TypeKind::Pointer(p) => p.child,
                    _ => dst,
                };
                self.sema.ensure_fields(parent_ty);
                // A union's fields all start at its payload; a packed struct's
                // field pointer addresses the struct, its host integer.
                let offset = match self.sema.types.get(parent_ty) {
                    TypeKind::Struct(s) => {
                        (s.fields.iter().find(|f| f.name == fname)).map(|f| match s.layout {
                            ContainerLayout::Packed => 0,
                            _ => f.offset,
                        })
                    }
                    TypeKind::Union(u) => u
                        .fields
                        .iter()
                        .any(|f| f.name == fname)
                        .then_some(u.payload_offset),
                    _ => None,
                };
                let idx = match self.sema.types.get(parent_ty) {
                    TypeKind::Struct(s) => s.fields.iter().position(|f| f.name == fname),
                    TypeKind::Union(u) => u.fields.iter().position(|f| f.name == fname),
                    _ => None,
                };
                if let Some(idx) = idx
                    && !(self.sema).field_parent_ptr_aligned(self.file, span, args[1], dst, idx)
                {
                    return self.void_expr(span);
                }
                let Some(offset) = offset.map(|o| o as i64) else {
                    let at = self.expr_span(args[0]);
                    if !self
                        .sema
                        .report_missing_field(self.file, at, parent_ty, &fname)
                    {
                        let tname = self.sema.types.type_name(parent_ty);
                        let msg = format!("type `{tname}` does not support field access");
                        self.sema.err(self.file, at, msg);
                    }
                    return self.void_expr(span);
                };
                HirExpr {
                    kind: HirExprKind::PtrByteOffset {
                        base: Box::new(ptr),
                        byte_offset: -offset,
                    },
                    ty: dst,
                    span,
                }
            }
            _ => self.check_operation_builtin(name, args, target_ty, span, &env),
        }
    }

    /// `@name(arg)` of a float math builtin, or `@abs`, with result type
    /// `target_ty`.
    fn check_unary_math(
        &mut self,
        name: &str,
        arg: ExprId,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        // Rounding to an integer result type, or a vector of integers,
        // converts the rounded float, as Zig's `zirRoundCast`.
        let int_dst = self
            .sema
            .cast_dest(name, target_ty)
            .filter(|&t| self.sema.types.is_int(self.sema.types.scalar_type(t)))
            .filter(|_| matches!(name, "floor" | "ceil" | "trunc" | "round"));
        // Zig gives the operand of `@abs` no result type.
        let at = self.expr_span(arg);
        let operand_ty = match name {
            "abs" => None,
            _ => match (self.sema).float_operand_type(self.file, at, name, target_ty) {
                Ok(t) => t,
                Err(()) => return self.void_expr(span),
            },
        };
        // The operand of a rounding builtin takes the type as a hint only.
        let rounds = matches!(name, "floor" | "ceil" | "trunc" | "round");
        let a = self.check_expr(arg, operand_ty);
        let a = match operand_ty {
            Some(t) if !rounds => self.coerce_value(arg, a, t),
            _ => a,
        };
        let to_result = rounds && target_ty.is_some();
        if name != "abs" && !(self.sema).check_float_math_operand(self.file, at, a.ty, to_result) {
            return self.void_expr(span);
        }
        // A comptime-known operand gives a comptime-known result.
        if let Some(val) = literal_val(&a.kind) {
            let (v, reports) = (TypedComptime::new(a.ty, val), self.sema.reports);
            let folded = if name == "abs" {
                self.sema.comptime_abs(v)
            } else {
                self.sema
                    .unary_math_value(self.file, span, name, v, int_dst)
            };
            match folded {
                Some(cv) => return self.comptime_to_hir(cv, None, span),
                None if self.sema.reports != reports => return self.void_expr(span),
                None => {}
            }
        }
        let rty = a.ty;
        let out_ty = if name == "abs" {
            self.sema.abs_type(rty)
        } else {
            rty
        };
        let op = match name {
            "sqrt" => HirBuiltinOp::Sqrt,
            "sin" => HirBuiltinOp::Sin,
            "cos" => HirBuiltinOp::Cos,
            "tan" => HirBuiltinOp::Tan,
            "exp" => HirBuiltinOp::Exp,
            "exp2" => HirBuiltinOp::Exp2,
            "log" => HirBuiltinOp::Log,
            "log2" => HirBuiltinOp::Log2,
            "log10" => HirBuiltinOp::Log10,
            "floor" => HirBuiltinOp::Floor,
            "ceil" => HirBuiltinOp::Ceil,
            "trunc" => HirBuiltinOp::Trunc,
            "round" => HirBuiltinOp::Round,
            _ => HirBuiltinOp::Abs,
        };
        let res = HirExpr {
            kind: HirExprKind::Builtin { op, args: vec![a] },
            ty: out_ty,
            span,
        };
        match int_dst {
            Some(dst) => HirExpr {
                kind: HirExprKind::Cast {
                    kind: HirCastKind::FloatToInt,
                    operand: Box::new(res),
                },
                ty: dst,
                span,
            },
            None => res,
        }
    }

    fn va_list_type(&mut self) -> TypeId {
        if let Some(ty) = self.sema.std_builtin_type("VaList") {
            return ty;
        }
        // A freestanding compilation without std still needs the cursor
        // or the register-save-area structure in its target's layout.
        let target = self.sema.config.target;
        let types = &mut self.sema.types;
        match target {
            crate::Target::LinuxX64 => types.intern_array(3, TypeId::USIZE, None),
            crate::Target::LinuxAarch64 => types.intern_array(4, TypeId::USIZE, None),
            t if t.is_wasm() => types.intern_one_ptr(TypeId::ANYOPAQUE, false),
            _ => types.intern_one_ptr(TypeId::U8, false),
        }
    }

    fn check_va_builtin(
        &mut self,
        name: &str,
        args: &[ExprId],
        span: Span,
        env: &EvalEnv,
    ) -> HirExpr {
        let list = self.va_list_type();
        if name == "cVaStart" {
            if !self.sema.hir_fns[self.fn_id.0 as usize].is_varargs {
                self.sema
                    .err(self.file, span, "'@cVaStart' in a non-variadic function");
                return self.void_expr(span);
            }
            return HirExpr {
                kind: HirExprKind::VaStart,
                ty: list,
                span,
            };
        }
        let ptr = self.sema.types.intern_one_ptr(list, false);
        let ap = self.check_expr(args[0], Some(ptr));
        let ap = Box::new(self.coerce_value(args[0], ap, ptr));
        let (kind, ty) = match name {
            "cVaCopy" => (HirExprKind::VaCopy(ap), list),
            "cVaEnd" => (HirExprKind::VaEnd(ap), TypeId::VOID),
            "cVaArg" => {
                let Some(ty) = self.sema.eval_type_expr(self.file, self.cid, env, args[1]) else {
                    return self.void_expr(span);
                };
                let at = self.sema.files[self.file.0 as usize].ast.expr(args[1]).span;
                self.sema.check_va_arg_type(self.file, at, ty);
                (HirExprKind::VaArg(ap), ty)
            }
            _ => unreachable!(),
        };
        HirExpr { kind, ty, span }
    }

    fn check_atomic(&mut self, name: &str, args: &[ExprId], span: Span, env: &EvalEnv) -> HirExpr {
        let site = EvalSite {
            file: self.file,
            cid: self.cid,
            span,
        };
        let mut frame = super::super::eval::EvalFrame::new(env);
        let ty = self
            .sema
            .eval_type_expr(self.file, self.cid, env, args[0])
            .unwrap_or(TypeId::U64);
        let ptr = self.check_expr(args[1], None);
        let Some(dst) = self
            .sema
            .atomic_pointer(self.file, ptr.span, name, ty, ptr.ty)
        else {
            return self.void_expr(span);
        };
        // The 16-byte load is a compare-exchange. Even a failed exchange
        // may write, so a runtime pointer must permit writes.
        if name == "atomicLoad"
            && self.sema.size_of(ty) == 16
            && let TypeKind::Pointer(p) = self.sema.types.get(ptr.ty)
            && p.is_const
        {
            let volatile = p.is_volatile;
            self.sema
                .atomic_orders(site, &mut frame, Atomic::Load, args, true);
            if !volatile
                && !self.has_effects(args[1])
                && let Some(v) = self.try_eval_comptime(args[1], None)
                && self.sema.coercion_ok(v.ty, dst, true)
                && match &v.val {
                    ComptimeVal::Ptr(ComptimePtr::Slot { slot, .. }) => {
                        self.sema.heap.is_const(*slot)
                    }
                    ComptimeVal::Ptr(ComptimePtr::Const { .. }) => true,
                    _ => false,
                }
                && let Some(value) = self.sema.read_comptime_ptr(&v.val, ty)
                && !value.holds_runtime()
            {
                return self.comptime_to_hir(TypedComptime::new(ty, value), None, span);
            }
            self.sema.err(
                self.file,
                ptr.span,
                "a runtime 16-byte atomic load requires a writable pointer",
            );
            return self.void_expr(span);
        }
        let ptr = Box::new(self.coerce_hir(ptr, dst));
        let Some(op) = self.sema.atomic_op(site, &mut frame, name, args, ty, true) else {
            return self.void_expr(span);
        };
        let mut operand = |i: usize| {
            let v = self.check_expr(args[i], Some(ty));
            Box::new(self.coerce_value(args[i], v, ty))
        };
        let (kind, ty) = match op {
            Atomic::Load => (HirExprKind::AtomicLoad { ptr }, ty),
            Atomic::Store => (
                HirExprKind::AtomicStore {
                    ptr,
                    val: operand(2),
                },
                TypeId::VOID,
            ),
            Atomic::Rmw(op) => (
                HirExprKind::AtomicRmw {
                    op,
                    ptr,
                    val: operand(3),
                },
                ty,
            ),
            Atomic::Cmpxchg => (
                HirExprKind::Cmpxchg {
                    ptr,
                    expected: operand(2),
                    desired: operand(3),
                },
                self.sema.types.intern_optional(ty),
            ),
        };
        self.sema.atomic_orders(site, &mut frame, op, args, true);
        HirExpr { kind, ty, span }
    }

    /// The vector, overflow-arithmetic and atomic builtins, and those that map
    /// to a [`HirBuiltinOp`].
    fn check_operation_builtin(
        &mut self,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
        span: Span,
        env: &EvalEnv,
    ) -> HirExpr {
        match name {
            "splat" => {
                let Some(dst) = self.sema.cast_dest(name, target_ty) else {
                    self.sema
                        .err(self.file, span, "@splat must have a known result type");
                    return self.void_expr(span);
                };
                let elem_ty = match self.sema.types.get(dst).clone() {
                    TypeKind::Array(a) => a.child,
                    TypeKind::Vector(v) => v.child,
                    _ => {
                        let name = self.sema.types.type_name(dst);
                        let msg = format!("expected array or vector type, found `{name}`");
                        self.sema.err(self.file, span, msg);
                        return self.void_expr(span);
                    }
                };
                let val = self.check_expr(args[0], Some(elem_ty));
                let val = self.coerce_value(args[0], val, elem_ty);
                return HirExpr {
                    kind: HirExprKind::Splat {
                        elem: Box::new(val),
                        sentinel: self.array_sentinel(dst, span),
                    },
                    ty: dst,
                    span,
                };
            }
            "shuffle" => {
                let elem_ty = self
                    .sema
                    .eval_type_expr(self.file, self.cid, env, args[0])
                    .unwrap_or(TypeId::F32);
                let a = self.check_expr(args[1], None);
                let b = self.check_expr(args[2], Some(a.ty));
                let (a, b) = (
                    self.vector_operand(a, elem_ty),
                    self.vector_operand(b, elem_ty),
                );
                let mask_cv = self
                    .sema
                    .eval_comptime_expr(self.file, self.cid, env, args[3], None);
                let mask: Vec<i32> = mask_cv
                    .and_then(|c| self.sema.extract_val_list(&c.val))
                    .unwrap_or_default()
                    .into_iter()
                    .map(|v| v.as_int().unwrap_or(0) as i32)
                    .collect();
                let rty = self.sema.types.intern_vector(mask.len() as u32, elem_ty);
                return HirExpr {
                    kind: HirExprKind::Shuffle {
                        a: Box::new(a),
                        b: Box::new(b),
                        mask,
                    },
                    ty: rty,
                    span,
                };
            }
            "select" => {
                let elem_ty = self
                    .sema
                    .eval_type_expr(self.file, self.cid, env, args[0])
                    .unwrap_or(TypeId::F32);
                let pred = self.check_expr(args[1], None);
                let pred = if matches!(self.sema.types.get(pred.ty), TypeKind::Array(_)) {
                    self.vector_operand(pred, TypeId::BOOL)
                } else {
                    pred
                };
                let a = self.check_expr(args[2], None);
                let b = self.check_expr(args[3], Some(a.ty));
                let vlen = match self.sema.types.get(pred.ty) {
                    TypeKind::Vector(v) => v.len,
                    _ => 4,
                };
                let rty = self.sema.types.intern_vector(vlen, elem_ty);
                return HirExpr {
                    kind: HirExprKind::Select {
                        pred: Box::new(pred),
                        a: Box::new(self.coerce_value(args[2], a, rty)),
                        b: Box::new(self.coerce_value(args[3], b, rty)),
                    },
                    ty: rty,
                    span,
                };
            }
            "reduce" => {
                let op_cv = self.option_operand(args[0], options::REDUCE_OP);
                let op_span = self.expr_span(args[0]);
                let op = op_cv.and_then(|cv| self.sema.reduce_op(self.file, op_span, &cv));
                let Some(op) = op else {
                    return self.void_expr(span);
                };
                let v = self.check_expr(args[1], None);
                let elem_ty = match self.sema.types.get(v.ty) {
                    TypeKind::Vector(vi) => vi.child,
                    _ => v.ty,
                };
                return HirExpr {
                    kind: HirExprKind::Reduce {
                        op,
                        val: Box::new(v),
                    },
                    ty: elem_ty,
                    span,
                };
            }
            "addWithOverflow" | "subWithOverflow" | "mulWithOverflow" | "shlWithOverflow" => {
                // The operands resolve as peers, but the amount of
                // `@shlWithOverflow` is a `Log2Int` of the operand.
                let a = self.check_expr(args[0], None);
                let shl = name == "shlWithOverflow";
                let amount_ty = shl.then(|| self.sema.types.log2_int_type(a.ty)).flatten();
                let b = self.check_expr(args[1], amount_ty);
                let lty = match shl {
                    true => a.ty,
                    false => {
                        let (a_at, b_at) = (self.expr_span(args[0]), self.expr_span(args[1]));
                        self.peer(span, (a.ty, Some(a_at)), (b.ty, Some(b_at)))
                    }
                };
                if !self.sema.check_overflow_type(self.file, span, lty) {
                    return self.void_expr(span);
                }
                let b_ty = match shl {
                    true => self.sema.types.log2_int_type(lty).unwrap_or(lty),
                    false => lty,
                };
                let a = self.coerce_value(args[0], a, lty);
                let b = self.coerce_value(args[1], b, b_ty);
                let op = match name {
                    "addWithOverflow" => HirOverflowOp::Add,
                    "subWithOverflow" => HirOverflowOp::Sub,
                    "mulWithOverflow" => HirOverflowOp::Mul,
                    _ => HirOverflowOp::Shl,
                };
                // The overflow bits of vector operands are a vector of `u1`.
                let ov_ty = match self.sema.types.get(lty).clone() {
                    TypeKind::Vector(v) => self.sema.types.intern_vector(v.len, TypeId::U1),
                    _ => TypeId::U1,
                };
                let tuple_ty = self.sema.intern_tuple(vec![
                    StructFieldInfo {
                        name: String::from("0"),
                        ty: lty,
                        is_comptime: false,
                        offset: 0,
                        bit_offset: 0,
                        bit_width: 0,
                        align: 0,
                        default_expr: None,
                        comptime_val_idx: None,
                    },
                    StructFieldInfo {
                        name: String::from("1"),
                        ty: ov_ty,
                        is_comptime: false,
                        offset: 0,
                        bit_offset: 0,
                        bit_width: 0,
                        align: 0,
                        default_expr: None,
                        comptime_val_idx: None,
                    },
                ]);
                return HirExpr {
                    kind: HirExprKind::OverflowOp {
                        op,
                        lhs: Box::new(a),
                        rhs: Box::new(b),
                    },
                    ty: tuple_ty,
                    span,
                };
            }
            "cVaStart" | "cVaArg" | "cVaCopy" | "cVaEnd" => {
                return self.check_va_builtin(name, args, span, env);
            }
            "atomicLoad" | "atomicStore" | "atomicRmw" | "cmpxchgStrong" | "cmpxchgWeak" => {
                return self.check_atomic(name, args, span, env);
            }
            _ => {}
        }

        // Standard runtime builtins mapped to `HirBuiltinOp`:
        let (bop, ret_ty, hargs) = match name {
            "sqrt" | "sin" | "cos" | "tan" | "exp" | "exp2" | "log" | "log2" | "log10"
            | "floor" | "ceil" | "trunc" | "round" | "abs" => {
                return self.check_unary_math(name, args[0], target_ty, span);
            }
            "min" | "max" => {
                let hargs: Vec<HirExpr> =
                    args.iter().map(|&ae| self.check_expr(ae, None)).collect();
                // A comptime-known operand, scalar or vector, bounds the result.
                let mut ops: Vec<(TypeId, Option<ComptimeVal>)> = Vec::with_capacity(args.len());
                for (&ae, h) in args.iter().zip(&hargs) {
                    let known = match h.kind {
                        HirExprKind::Int(_) | HirExprKind::WideInt(_) => literal_val(&h.kind),
                        _ => self.try_eval_comptime(ae, None).map(|c| c.val),
                    };
                    ops.push((h.ty, known));
                }
                let known: Option<Vec<_>> = (ops.iter().zip(args))
                    .map(|((t, v), &a)| {
                        Some((TypedComptime::new(*t, v.clone()?), self.expr_span(a)))
                    })
                    .collect();
                if let Some(vals) = known {
                    let reports = self.sema.reports;
                    match self
                        .sema
                        .comptime_min_max(self.file, span, &vals, name == "max")
                    {
                        Some(cv) => return self.comptime_to_hir(cv, None, span),
                        None if self.sema.reports != reports => return self.void_expr(span),
                        None => {}
                    }
                }
                let refs: Vec<_> = ops.iter().map(|(t, v)| (*t, v.as_ref())).collect();
                let op = if name == "min" {
                    HirBuiltinOp::Min
                } else {
                    HirBuiltinOp::Max
                };
                if let Some((rty, oty)) = self.sema.min_max_types(&refs, name == "max")
                    && rty != TypeId::COMPTIME_INT
                {
                    let hargs = hargs
                        .into_iter()
                        .zip(args)
                        .map(|(h, &a)| self.coerce_value(a, h, oty))
                        .collect();
                    let res = HirExpr {
                        kind: HirExprKind::Builtin { op, args: hargs },
                        ty: oty,
                        span,
                    };
                    if rty == oty {
                        return res;
                    }
                    return HirExpr {
                        kind: HirExprKind::Cast {
                            kind: HirCastKind::IntToInt,
                            operand: Box::new(res),
                        },
                        ty: rty,
                        span,
                    };
                }
                let peers: Vec<Peer> = (hargs.iter().zip(args))
                    .map(|(h, &a)| (h.ty, Some(self.expr_span(a))))
                    .collect();
                let pty = self.sema.peer_types_at(self.file, span, &peers);
                let hargs: Vec<HirExpr> = hargs
                    .into_iter()
                    .zip(args)
                    .map(|(h, &a)| self.coerce_value(a, h, pty))
                    .collect();
                (op, pty, hargs)
            }
            "mulAdd" => {
                let ty = self
                    .sema
                    .eval_type_expr(self.file, self.cid, env, args[0])
                    .unwrap_or(TypeId::F32);
                let a0 = self.check_expr(args[1], Some(ty));
                let a = self.coerce_value(args[1], a0, ty);
                let b0 = self.check_expr(args[2], Some(ty));
                let b = self.coerce_value(args[2], b0, ty);
                let c0 = self.check_expr(args[3], Some(ty));
                let c = self.coerce_value(args[3], c0, ty);
                (HirBuiltinOp::MulAdd, ty, vec![a, b, c])
            }
            "clz" | "ctz" | "popCount" => {
                let a = self.check_expr(args[0], None);
                let aty = a.ty;
                if !(self.sema).check_int_or_vector(self.file, self.expr_span(args[0]), aty) {
                    return self.void_expr(span);
                }
                let (elem, len) = match self.sema.types.get(aty) {
                    TypeKind::Vector(v) => (v.child, Some(v.len)),
                    _ => (aty, None),
                };
                let bits = self.sema.bit_size_of(elem).clamp(1, 128) as u16;
                let log_bits = (16 - bits.leading_zeros()).max(1) as u16;
                let rty = self.sema.types.intern_int(false, log_bits);
                let rty = len.map_or(rty, |n| self.sema.types.intern_vector(n, rty));
                let op = match name {
                    "clz" => HirBuiltinOp::Clz,
                    "ctz" => HirBuiltinOp::Ctz,
                    _ => HirBuiltinOp::PopCount,
                };
                (op, rty, vec![a])
            }
            "bitReverse" | "byteSwap" => {
                let a = self.check_expr(args[0], None);
                let aty = a.ty;
                if !(self.sema).check_int_or_vector(self.file, self.expr_span(args[0]), aty) {
                    return self.void_expr(span);
                }
                let op = if name == "bitReverse" {
                    HirBuiltinOp::BitReverse
                } else {
                    HirBuiltinOp::ByteSwap
                };
                (op, aty, vec![a])
            }
            "divExact" | "divFloor" | "divCeil" | "divTrunc" | "mod" | "rem" => {
                // Zig gives the operands no result type: they resolve as peers.
                let a = self.check_expr(args[0], None);
                let b = self.check_expr(args[1], None);
                if let Some(h) = self.fold_binary_builtin(name, &a, &b, span) {
                    return h;
                }
                let a = self.known_int_operand(a, args[0], b.ty);
                let b = self.known_int_operand(b, args[1], a.ty);
                let (a_at, b_at) = (self.expr_span(args[0]), self.expr_span(args[1]));
                let pty = self.peer(span, (a.ty, Some(a_at)), (b.ty, Some(b_at)));
                let a = self.coerce_value(args[0], a, pty);
                let b = self.coerce_value(args[1], b, pty);
                let op = match name {
                    "divExact" => HirBuiltinOp::DivExact,
                    "divFloor" => HirBuiltinOp::DivFloor,
                    "divCeil" => HirBuiltinOp::DivCeil,
                    "divTrunc" => HirBuiltinOp::DivTrunc,
                    "mod" => HirBuiltinOp::Mod,
                    _ => HirBuiltinOp::Rem,
                };
                (op, pty, vec![a, b])
            }
            "shlExact" | "shrExact" => {
                // The operand has no result type, the amount its `Log2Int`.
                let a = self.check_expr(args[0], None);
                let amount_ty = self.sema.types.log2_int_type(a.ty);
                let b = self.check_expr(args[1], amount_ty);
                if let Some(h) = self.fold_binary_builtin(name, &a, &b, span) {
                    return h;
                }
                if a.ty == TypeId::COMPTIME_INT {
                    let msg = "LHS of shift must be a fixed-width integer type, or RHS must be comptime-known";
                    self.sema.err(self.file, span, msg);
                    return self.void_expr(span);
                }
                let aty = a.ty;
                let b = match amount_ty {
                    Some(t) => self.coerce_value(args[1], b, t),
                    None => b,
                };
                let op = if name == "shlExact" {
                    HirBuiltinOp::ShlExact
                } else {
                    HirBuiltinOp::ShrExact
                };
                (op, aty, vec![a, b])
            }
            "memcpy" | "memmove" | "memset" if self.comptime_var_dest(args[0]).is_some() => {
                // A store into a `comptime var` happens at comptime.
                let dst = self
                    .comptime_var_dest(args[0])
                    .unwrap_or_else(|| unreachable!());
                let elem_ty = self.sema.types.memory_elem(dst.ty);
                let src_target = if name == "memset" { elem_ty } else { None };
                if let Some(src) = self.eval_comptime_checked(args[1], src_target, span) {
                    if name == "memset" {
                        self.sema.exec_comptime_memset(&dst, &src);
                    } else {
                        self.sema.exec_comptime_memcpy(&dst, &src);
                    }
                }
                return self.void_expr(span);
            }
            "memcpy" | "memmove" => {
                let dst = self.check_expr(args[0], None);
                let src = self.check_expr(args[1], None);
                let op = if name == "memcpy" {
                    HirBuiltinOp::Memcpy
                } else {
                    HirBuiltinOp::Memmove
                };
                (op, TypeId::VOID, vec![dst, src])
            }
            "memset" => {
                let dst = self.check_expr(args[0], None);
                if matches!(self.sema.types.get(dst.ty), TypeKind::Pointer(p) if p.is_const) {
                    self.sema
                        .err(self.file, dst.span, "cannot memset constant pointer");
                    return self.void_expr(span);
                }
                let elem_ty = self.sema.types.memory_elem(dst.ty).unwrap_or(TypeId::U8);
                let v0 = self.check_expr(args[1], Some(elem_ty));
                let val = self.coerce_value(args[1], v0, elem_ty);
                (HirBuiltinOp::Memset, TypeId::VOID, vec![dst, val])
            }
            "panic" => {
                self.naked_runtime("@panic", span);
                let str_ty = self.sema.types.intern_slice(TypeId::U8, true, None);
                let m0 = self.check_expr(args[0], Some(str_ty));
                let msg = self.coerce_hir(m0, str_ty);
                self.sema.panic_namespace();
                if let Some(&callee) = self.sema.panic_handlers.fns.get(&PanicFn::Call) {
                    let ty = self.sema.types.intern_optional(TypeId::USIZE);
                    let null = HirExpr {
                        kind: HirExprKind::Null,
                        ty,
                        span,
                    };
                    let args = vec![msg, null];
                    return HirExpr {
                        kind: HirExprKind::Call {
                            must_tail: false,
                            callee,
                            args,
                            at: span.start,
                        },
                        ty: TypeId::NORETURN,
                        span,
                    };
                }
                (HirBuiltinOp::Panic, TypeId::NORETURN, vec![msg])
            }
            "trap" | "breakpoint" => (HirBuiltinOp::Trap, TypeId::NORETURN, Vec::new()),
            "returnAddress" => (HirBuiltinOp::ReturnAddress, TypeId::USIZE, Vec::new()),
            "frameAddress" => (HirBuiltinOp::FrameAddress, TypeId::USIZE, Vec::new()),
            // A name of a comptime-known operand is a string literal.
            "errorName" | "tagName"
                if let Some(cv) = self.fold_comptime_builtin(name, args, span) =>
            {
                return self.comptime_to_hir(cv, None, span);
            }
            "errorName" => {
                let err = self.check_expr(args[0], None);
                let str_ty = (self.sema.types).intern_slice(TypeId::U8, true, Some(Sentinel::ZERO));
                (HirBuiltinOp::ErrorName, str_ty, vec![err])
            }
            "tagName" => {
                let val = self.check_expr(args[0], None);
                let str_ty = (self.sema.types).intern_slice(TypeId::U8, true, Some(Sentinel::ZERO));
                (HirBuiltinOp::TagName, str_ty, vec![val])
            }
            "fence" => (HirBuiltinOp::Fence, TypeId::VOID, Vec::new()),
            _ => {
                self.sema
                    .err(self.file, span, format!("unsupported builtin `@{name}`"));
                return self.void_expr(span);
            }
        };

        HirExpr {
            kind: HirExprKind::Builtin {
                op: bop,
                args: hargs,
            },
            ty: ret_ty,
            span,
        }
    }
}
