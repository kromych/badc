//! Runtime builtins, operand checks, and lowering to HIR.

use super::super::atomic::Atomic;
use super::super::comptime_val::*;
use super::super::eval::EvalEnv;
use super::super::options;
use super::super::{EvalSite, Peer};
use super::{FnAnalyzer, PointerOperand, ResultLoc};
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
        // An operand such as `p orelse return null` can leave its inline
        // function. There is then no result to cast.
        if v.ty == TypeId::NORETURN {
            return v;
        }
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
        let cast_target = |s: &mut Self| {
            let ty = s.sema.cast_dest(name, target_ty);
            s.sema.require_result_type(s.file, span, name, ty)
        };
        let env = self.current_comptime_env();
        // Purely comptime builtins:
        match name {
            _ if super::super::reify::is_reflection_builtin(name)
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
                    self.sema
                        .err_comptime_failed(self.file, span, msg, frame.stop);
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
                    let delta = self.coerce_hir(d, TypeId::USIZE);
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
                        self.coerce_hir(val, dst)
                    }
                    None => self.void_expr(span),
                }
            }
            "field" => self
                .check_builtin_field(args, target_ty, span, false)
                .read(self, target_ty, span),
            "unionInit" => self.check_union_init(args, span),
            "intCast" | "truncate" | "floatCast" | "floatFromInt" | "intToFloat"
            | "intFromFloat" => match cast_target(self) {
                Some(dst) => self.check_numeric_cast(name, args[0], dst, span),
                None => self.void_expr(span),
            },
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
            "intFromBool" => {
                // A vector of `bool` converts lane by lane to a vector of `u1`.
                let v = self.check_expr(args[0], Some(TypeId::BOOL));
                let operand = self.typed_operand(&v);
                let Some(result) = self.sema.int_from_bool(self.file, span, operand) else {
                    return self.void_expr(span);
                };
                if !matches!(result.val, ComptimeVal::RuntimeValue) {
                    return Self::after_operand(v, self.folded_operand(result, span));
                }
                let ty = result.ty;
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
                let dst = self
                    .sema
                    .backing_int_result(v.ty)
                    .or(target_ty)
                    .unwrap_or(TypeId::I64);
                if let Some(value) = self.known_operand(&v)
                    && let Some(value) = self.sema.fold_backing_int(value, dst)
                {
                    return Self::after_operand(v, self.folded_operand(value, span));
                }
                if let TypeKind::Union(u) = self.sema.types.get(v.ty).clone()
                    && let Some(tty) = u.tag_ty
                {
                    v = HirExpr {
                        kind: HirExprKind::UnionTag(Box::new(v)),
                        ty: tty,
                        span,
                    };
                }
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
                let Some(dst) = cast_target(self) else {
                    return self.void_expr(span);
                };
                self.sema.ensure_type_laid_out(dst);
                // `@fromBackingInt` coerces its operand to the backing integer.
                let backing = (name == "fromBackingInt")
                    .then(|| self.sema.types.backing_int_of(dst))
                    .flatten();
                let v = self.check_expr(args[0], backing);
                if name == "enumFromInt"
                    && !self
                        .sema
                        .check_cast_types(self.file, span, name, dst, v.span, v.ty)
                {
                    return self.void_expr(span);
                }
                let v = match backing {
                    Some(b) => self.coerce_hir(v, b),
                    None => v,
                };
                let kind = match self.sema.types.get(dst) {
                    TypeKind::Struct(_) | TypeKind::Union(_) => HirCastKind::BitCast,
                    TypeKind::Enum(_) => HirCastKind::EnumFromInt,
                    _ => HirCastKind::IntToInt,
                };
                if let Some(val) = self.known_operand(&v) {
                    let tag = if name == "enumFromInt" {
                        let Some(tag) = self.sema.enum_from_int(self.file, span, dst, val) else {
                            return self.void_expr(span);
                        };
                        tag
                    } else {
                        self.sema.backing_value_as(val, dst)
                    };
                    return Self::after_operand(v, self.comptime_to_hir(tag, None, span));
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
                let operand = self.typed_operand(&v);
                let runtime = matches!(operand.val, ComptimeVal::RuntimeValue);
                let at = self.expr_span(args[0]);
                let Some(result) = self.sema.int_from_error(self.file, at, operand) else {
                    return self.void_expr(span);
                };
                if !matches!(result.val, ComptimeVal::RuntimeValue) {
                    let code = self.folded_operand(result, span);
                    // A call returning a singleton set still has to run.
                    return if runtime {
                        super::after_effects(v, code)
                    } else {
                        Self::after_operand(v, code)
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
                let v = self.coerce_hir(v, TypeId::U16);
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
                if let Some(ptr) = self.initializer_value(&v)
                    && let Some(addr) = self.sema.int_from_ptr(ptr)
                    && !addr.val.holds_runtime()
                {
                    // Retain the cast's null and alignment checks and the
                    // effects of computing the pointer.
                    return super::after_effects(v, self.folded_operand(addr, span));
                }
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
                let Some(dst) = cast_target(self) else {
                    return self.void_expr(span);
                };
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
                let Some(dst) = cast_target(self) else {
                    return self.void_expr(span);
                };
                let v = self.check_expr(args[0], None);
                let at = self.sema.files[self.file.0 as usize].ast.expr(args[0]).span;
                let cp = self.sema.checkpoint();
                self.sema.check_bitcast(self.file, span, at, v.ty, dst);
                if self.sema.reported_since(cp) {
                    return self.void_expr(span);
                }
                // A later integer coercion depends on the value *after*
                // the sign bit has been reinterpreted at the given width.
                if matches!(
                    self.sema.types.get(v.ty),
                    TypeKind::Int { .. } | TypeKind::Float { .. }
                ) && matches!(
                    self.sema.types.get(dst),
                    TypeKind::Int { .. } | TypeKind::Float { .. }
                ) && let Some(value) = self.known_operand(&v)
                    && !matches!(value.val, ComptimeVal::Undef)
                {
                    let result = self.sema.comptime_bitcast(value, dst);
                    return Self::after_operand(v, self.folded_operand(result, span));
                }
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
                let Some(dst) = cast_target(self) else {
                    return self.void_expr(span);
                };
                // `@fieldParentPtr("field_name", field_ptr)`
                let fname = self
                    .sema
                    .eval_comptime_expr(self.file, self.cid, &env, args[0], None)
                    .and_then(|cv| cv.val.as_bytes(&self.sema.heap, &self.sema.types))
                    .and_then(|b| String::from_utf8(b).ok())
                    .unwrap_or_default();
                let ptr = self.check_expr(args[1], None);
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

    fn check_numeric_cast(&mut self, name: &str, arg: ExprId, dst: TypeId, span: Span) -> HirExpr {
        let kind = match name {
            "intCast" => HirCastKind::IntCast,
            "truncate" => HirCastKind::Truncate,
            "floatCast" => HirCastKind::FloatToFloat,
            "floatFromInt" | "intToFloat" => HirCastKind::IntToFloat,
            _ => HirCastKind::FloatToInt,
        };
        let v = self.check_expr(arg, None);
        if !self
            .sema
            .check_cast_types(self.file, span, name, dst, v.span, v.ty)
        {
            return self.void_expr(span);
        }
        if let Some(val) = self.known_operand(&v) {
            let reports = self.sema.reports;
            match self.sema.numeric_cast(name, self.file, span, val, dst) {
                Some(folded) => return Self::after_operand(v, self.folded_operand(folded, span)),
                None if reports != self.sema.reports => return self.void_expr(span),
                None => {}
            }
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
        let operand = match name {
            "abs" => ResultLoc::None,
            _ => match (self.sema).float_operand_loc(self.file, at, name, target_ty) {
                Ok(t) => t,
                Err(()) => return self.void_expr(span),
            },
        };
        // The operand of a rounding builtin takes the type as a hint only.
        let rounds = matches!(name, "floor" | "ceil" | "trunc" | "round");
        let a = self.check_expr_rl(arg, &operand);
        let a = match operand {
            ResultLoc::Ty(t) => self.coerce_hir(a, t),
            _ => a,
        };
        let to_result = rounds && target_ty.is_some();
        let valid = match name {
            "abs" => self.sema.check_numeric_operand(self.file, at, name, a.ty),
            _ => self
                .sema
                .check_float_math_operand(self.file, at, a.ty, to_result),
        };
        if !valid {
            return self.void_expr(span);
        }
        // A comptime-known operand gives a comptime-known result.
        if let Some(v) = self.known_operand(&a) {
            let reports = self.sema.reports;
            let folded = if name == "abs" {
                self.sema.comptime_abs(v)
            } else {
                self.sema
                    .unary_math_value(self.file, span, name, v, int_dst)
            };
            match folded {
                Some(cv) => return Self::after_operand(a, self.folded_operand(cv, span)),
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
            crate::Target::ElfX64(_) => types.intern_array(3, TypeId::USIZE, None),
            crate::Target::ElfAarch64(_) => types.intern_array(4, TypeId::USIZE, None),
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
        let ap = Box::new(self.coerce_hir(ap, ptr));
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
        let ptr = match self.check_pointer_operand(args[1]) {
            Some(PointerOperand::Runtime(h)) => h,
            Some(PointerOperand::Comptime(cv, checked)) => {
                self.sema.ensure_type_laid_out(ty);
                let result = self
                    .sema
                    .eval_atomic_pointer(site, &mut frame, name, args, ty, cv);
                let h = match result {
                    Some(v) => self.comptime_to_hir(v, None, span),
                    None => self.void_expr(span),
                };
                return match checked {
                    Some(call) => Self::after_operand(*call, h),
                    None => h,
                };
            }
            None => return self.void_expr(span),
        };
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
            self.sema
                .atomic_orders(site, &mut frame, Atomic::Load, args, true);
            if self.sema.coercion_ok(ptr.ty, dst, true)
                && let Some(value) = self.constant_pointee(&ptr, ty)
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
            Box::new(self.coerce_hir(v, ty))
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

    /// Give the amount its operand's `Log2Int` type before folding.
    fn check_shift_builtin_operands(
        &mut self,
        name: &str,
        args: &[ExprId],
        span: Span,
    ) -> Option<(HirExpr, HirExpr)> {
        let a = self.check_expr(args[0], None);
        let count = self
            .sema
            .shift_builtin_count_type(self.file, span, name, args[0], a.ty)?;
        let cp = self.sema.checkpoint();
        let b = self.check_expr(args[1], Some(count));
        if count == TypeId::COMPTIME_INT && self.known_operand(&b).is_none() {
            let msg =
                "LHS of shift must be a fixed-width integer type, or RHS must be comptime-known";
            self.sema.err(self.file, span, msg);
            return None;
        }
        let b = self.coerce_hir(b, count);
        if self.sema.reported_since(cp) {
            return None;
        }
        if let Some(value) = self.known_operand(&b)
            && !self
                .sema
                .check_builtin_shift(self.file, self.expr_span(args[1]), a.ty, &value.val)
        {
            return None;
        }
        Some((a, b))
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
                let val = self.coerce_hir(val, elem_ty);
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
                let Some(elem) = self.sema.eval_type_expr(self.file, self.cid, env, args[0]) else {
                    return self.void_expr(span);
                };
                let a = self.check_expr(args[1], None);
                let b = self.check_expr(args[2], None);
                let cp = self.sema.checkpoint();
                let mask = self
                    .sema
                    .eval_comptime_expr(self.file, self.cid, env, args[3], None);
                if self.sema.reported_since(cp) {
                    return self.void_expr(span);
                }
                let Some(plan) = self
                    .sema
                    .shuffle_plan(self.file, args, elem, [a.ty, b.ty], mask)
                else {
                    return self.void_expr(span);
                };
                let a = self.coerce_hir(a, plan.a);
                let b = self.coerce_hir(b, plan.b);
                if let Some(av) = self.known_operand(&a)
                    && let Some(bv) = self.known_operand(&b)
                    && let Some(value) = self.sema.fold_shuffle(&plan, &av, &bv)
                {
                    let h = self.folded_operand(value, span);
                    return Self::after_operand(a, Self::after_operand(b, h));
                }
                // Undefined mask lanes can use any value. The lowerer skips
                // a lane of the first input when that input is empty.
                let mask = plan.mask.into_iter().map(|m| m.unwrap_or(0)).collect();
                return HirExpr {
                    kind: HirExprKind::Shuffle {
                        a: Box::new(a),
                        b: Box::new(b),
                        mask,
                    },
                    ty: plan.result,
                    span,
                };
            }
            "select" => {
                let Some(elem) = self.sema.eval_type_expr(self.file, self.cid, env, args[0]) else {
                    return self.void_expr(span);
                };
                let pred = self.check_expr(args[1], None);
                let Some((mask, result)) = self.sema.select_types(self.file, args, elem, pred.ty)
                else {
                    return self.void_expr(span);
                };
                let pred = self.coerce_hir(pred, mask);
                let a = self.check_expr(args[2], None);
                let b = self.check_expr(args[3], None);
                let a = self.coerce_hir(a, result);
                let b = self.coerce_hir(b, result);
                if let Some(pv) = self.known_operand(&pred)
                    && let Some(av) = self.known_operand(&a)
                    && let Some(bv) = self.known_operand(&b)
                    && let Some(value) = self.sema.fold_select(result, &pv, &av, &bv)
                {
                    let h = self.folded_operand(value, span);
                    return Self::after_operand(
                        pred,
                        Self::after_operand(a, Self::after_operand(b, h)),
                    );
                }
                return HirExpr {
                    kind: HirExprKind::Select {
                        pred: Box::new(pred),
                        a: Box::new(a),
                        b: Box::new(b),
                    },
                    ty: result,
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
                let operand = self.typed_operand(&v);
                let at = self.expr_span(args[1]);
                let Some(result) = self.sema.reduce_value(self.file, at, Some(op), operand) else {
                    return self.void_expr(span);
                };
                if !matches!(result.val, ComptimeVal::RuntimeValue) {
                    return Self::after_operand(v, self.folded_operand(result, span));
                }
                return HirExpr {
                    kind: HirExprKind::Reduce {
                        op,
                        val: Box::new(v),
                    },
                    ty: result.ty,
                    span,
                };
            }
            "addWithOverflow" | "subWithOverflow" | "mulWithOverflow" | "shlWithOverflow" => {
                let (a, b) = if name == "shlWithOverflow" {
                    let Some(operands) = self.check_shift_builtin_operands(name, args, span) else {
                        return self.void_expr(span);
                    };
                    operands
                } else {
                    let a = self.check_expr(args[0], None);
                    let b = self.check_expr(args[1], None);
                    let (a_at, b_at) = (self.expr_span(args[0]), self.expr_span(args[1]));
                    let ty = self.peer(span, (a.ty, Some(a_at)), (b.ty, Some(b_at)));
                    if !self.sema.check_overflow_type(self.file, span, ty) {
                        return self.void_expr(span);
                    }
                    (self.coerce_hir(a, ty), self.coerce_hir(b, ty))
                };
                let lty = a.ty;
                if let Some(av) = self.known_operand(&a)
                    && let Some(bv) = self.known_operand(&b)
                    && let Some(cv) = self.sema.comptime_overflow_op(name, lty, &av.val, &bv)
                    && !cv.val.holds_runtime()
                {
                    let result = self.folded_operand(cv, span);
                    return Self::after_operand(a, Self::after_operand(b, result));
                }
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
                    if !self
                        .sema
                        .check_numeric_operand(self.file, self.expr_span(ae), name, h.ty)
                    {
                        return self.void_expr(span);
                    }
                    let known = self.known_operand(h).map(|v| v.val);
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
                        Some(cv) => {
                            let value = self.folded_operand(cv, span);
                            return hargs
                                .into_iter()
                                .rev()
                                .fold(value, |v, h| Self::after_operand(h, v));
                        }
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
                    let hargs = hargs.into_iter().map(|h| self.coerce_hir(h, oty)).collect();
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
                let hargs: Vec<HirExpr> =
                    hargs.into_iter().map(|h| self.coerce_hir(h, pty)).collect();
                (op, pty, hargs)
            }
            "mulAdd" => {
                let Some(ty) = self.sema.eval_type_expr(self.file, self.cid, env, args[0]) else {
                    return self.void_expr(span);
                };
                let operands = [args[1], args[2], args[3]].map(|arg| {
                    let h = self.check_expr(arg, Some(ty));
                    self.coerce_hir(h, ty)
                });
                let values = operands.each_ref().map(|h| self.typed_operand(h).val);
                let Some(result) = self.sema.mul_add_value(self.file, span, ty, values) else {
                    return self.void_expr(span);
                };
                if !matches!(result.val, ComptimeVal::RuntimeValue) {
                    let value = self.folded_operand(result, span);
                    return operands
                        .into_iter()
                        .rev()
                        .fold(value, |v, h| Self::after_operand(h, v));
                }
                (HirBuiltinOp::MulAdd, ty, Vec::from(operands))
            }
            "clz" | "ctz" | "popCount" | "bitReverse" | "byteSwap" => {
                let a = self.check_expr(args[0], None);
                let at = self.expr_span(args[0]);
                let operand = self.typed_operand(&a);
                let Some(result) = self.sema.bit_builtin_value(self.file, at, name, operand) else {
                    return self.void_expr(span);
                };
                if !matches!(result.val, ComptimeVal::RuntimeValue) {
                    return Self::after_operand(a, self.folded_operand(result, span));
                }
                let op = match name {
                    "clz" => HirBuiltinOp::Clz,
                    "ctz" => HirBuiltinOp::Ctz,
                    "popCount" => HirBuiltinOp::PopCount,
                    "bitReverse" => HirBuiltinOp::BitReverse,
                    _ => HirBuiltinOp::ByteSwap,
                };
                (op, result.ty, vec![a])
            }
            "divExact" | "divFloor" | "divCeil" | "divTrunc" | "mod" | "rem" => {
                // Zig gives the operands no result type: they resolve as peers.
                let a = self.check_expr(args[0], None);
                let b = self.check_expr(args[1], None);
                if let Some(h) = self.fold_binary_builtin(name, &a, &b, span) {
                    return Self::after_operand(a, Self::after_operand(b, h));
                }
                let a = self.known_int_operand(a, b.ty);
                let b = self.known_int_operand(b, a.ty);
                let (a_at, b_at) = (self.expr_span(args[0]), self.expr_span(args[1]));
                let Some(pty) = self.sema.division_builtin_type(
                    self.file,
                    span,
                    (a.ty, Some(a_at)),
                    (b.ty, Some(b_at)),
                ) else {
                    return self.void_expr(span);
                };
                let a = self.coerce_hir(a, pty);
                let b = self.coerce_hir(b, pty);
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
                let Some((a, b)) = self.check_shift_builtin_operands(name, args, span) else {
                    return self.void_expr(span);
                };
                if let Some(h) = self.fold_binary_builtin(name, &a, &b, span) {
                    return Self::after_operand(a, Self::after_operand(b, h));
                }
                let aty = a.ty;
                let op = if name == "shlExact" {
                    HirBuiltinOp::ShlExact
                } else {
                    HirBuiltinOp::ShrExact
                };
                (op, aty, vec![a, b])
            }
            "memcpy" | "memmove" | "memset" => {
                let Some(dst) = self.check_pointer_operand(args[0]) else {
                    return self.void_expr(span);
                };
                let src_target = if name == "memset" {
                    let ty = match &dst {
                        PointerOperand::Runtime(h) => h.ty,
                        PointerOperand::Comptime(v, _) => v.ty,
                    };
                    let Some(elem) =
                        self.sema
                            .memset_element(self.file, self.expr_span(args[0]), ty)
                    else {
                        return self.void_expr(span);
                    };
                    Some(elem)
                } else {
                    None
                };
                let dst = match dst {
                    PointerOperand::Comptime(v, checked) => {
                        if let Some(src) = self.eval_comptime_checked(args[1], src_target, span) {
                            if name == "memset" {
                                self.sema.exec_comptime_memset(&v, &src);
                            } else {
                                self.sema.exec_comptime_memcpy(&v, &src);
                            }
                        }
                        let h = self.void_expr(span);
                        return match checked {
                            Some(call) => Self::after_operand(*call, h),
                            None => h,
                        };
                    }
                    PointerOperand::Runtime(h) => h,
                };
                let src = self.check_expr(args[1], src_target);
                let (op, src) = match src_target {
                    Some(ty) => (HirBuiltinOp::Memset, self.coerce_hir(src, ty)),
                    None if name == "memcpy" => (HirBuiltinOp::Memcpy, src),
                    None => (HirBuiltinOp::Memmove, src),
                };
                (op, TypeId::VOID, vec![dst, src])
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
            "errorName" | "tagName" => {
                let arg = self.check_expr(args[0], None);
                if let Some(value) = self.known_operand(&arg)
                    && let Some(text) = self.sema.builtin_name_value(name, value)
                {
                    return Self::after_operand(arg, self.comptime_to_hir(text, None, span));
                }
                let op = if name == "tagName" {
                    HirBuiltinOp::TagName
                } else {
                    HirBuiltinOp::ErrorName
                };
                let str_ty = self
                    .sema
                    .types
                    .intern_slice(TypeId::U8, true, Some(Sentinel::ZERO));
                (op, str_ty, vec![arg])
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
