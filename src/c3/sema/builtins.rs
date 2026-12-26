//! C3 `$$` compile-time constants and compiler builtin intrinsics.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::target::Target;

use super::Analyzer;
use super::eval::is_const_name;
use crate::c3::ast::{BinaryOp, Expr, ExprKind};
use crate::c3::hir::{C3Builtin, TypedExpr, TypedExprKind, TypedStmt, TypedStmtKind};
use crate::c3::span::Span;
use crate::c3::token::IntSuffix;
use crate::c3::types::{ConstVal, TypeId, fnv1a_64_nonzero};

/// Look up a builtin function without attempting an invocation. In particular,
/// `$defined($$sin)` asks whether the compiler recognizes the function name.
/// These lower bounds include shortened forms supported by badc. Builtins
/// with special operand rules also validate those in their own handlers.
pub(super) fn builtin_min_arity(name: &str) -> Option<usize> {
    match name {
        "trap" | "unreachable" | "breakpoint" | "get_rounding_mode" | "rnd" | "sysclock"
        | "sponentry" => Some(0),
        "abs" | "neg" | "sqrt" | "floor" | "ceil" | "trunc" | "round" | "roundeven" | "rint"
        | "nearbyint" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh"
        | "tanh" | "exp" | "exp2" | "exp10" | "log" | "log2" | "log10" | "clz" | "ctz"
        | "popcount" | "bswap" | "bitreverse" | "atomic_load" | "fence" | "frameaddress"
        | "mask_to_int" | "reduce_add" | "reduce_and" | "reduce_max" | "reduce_min"
        | "reduce_mul" | "reduce_or" | "reduce_xor" | "reverse" | "returnaddress"
        | "set_rounding_mode" | "str_hash" | "str_lower" | "str_pascalcase" | "str_upper"
        | "str_snakecase" | "volatile_load" | "wasm_memory_size" | "sprintf" | "syscall"
        | "wstr16" | "wstr32" | "unaligned_load" => Some(1),
        "add" | "sub" | "mul" | "div" | "min" | "max" | "sat_add" | "sat_sub" | "sat_mul"
        | "sat_shl" | "copysign" | "mod" | "pow" | "pow_int" => Some(2),
        "atomic_store"
        | "atomic_fetch_add"
        | "atomic_fetch_sub"
        | "atomic_fetch_and"
        | "atomic_fetch_or"
        | "atomic_fetch_xor"
        | "atomic_fetch_exchange"
        | "atomic_fetch_max"
        | "atomic_fetch_min"
        | "atomic_fetch_inc_wrap"
        | "atomic_fetch_dec_wrap" => Some(2),
        "any_make" | "expect" | "int_to_mask" | "reduce_fadd" | "reduce_fmul" | "str_find"
        | "veccomplt" | "veccomple" | "veccompgt" | "veccompge" | "veccompeq" | "veccompne"
        | "volatile_store" | "wasm_memory_grow" | "swizzle" | "unaligned_store" => Some(2),
        "memcpy" | "memcpy_inline" | "memset" | "memset_inline" | "memmove" | "fshl" | "fshr"
        | "overflow_add" | "overflow_sub" | "overflow_mul" | "fma" | "fmuladd"
        | "compare_exchange" => Some(3),
        "expect_with_probability"
        | "matrix_transpose"
        | "prefetch"
        | "select"
        | "swizzle2"
        | "gather"
        | "masked_load"
        | "masked_store"
        | "scatter"
        | "str_replace" => Some(3),
        "atomic_fetch_nand" | "matrix_mul" => Some(5),
        _ => None,
    }
}

impl Analyzer {
    /// Evaluate a `$$` constant or compile-time `$$` builtin to a `ConstVal`.
    pub(crate) fn eval_builtin_const(
        &mut self,
        name: &str,
        args: &[Expr],
        invoked: bool,
        span: Span,
    ) -> Option<ConstVal> {
        // Never fold an invalid invocation, even on the speculative
        // constant path. The expression checker owns its diagnostic.
        if invoked == is_const_name(name) {
            return None;
        }
        let expanded_buf: Vec<Expr>;
        let args: &[Expr] = if args
            .iter()
            .any(|a| matches!(a.kind, ExprKind::CtVasplat(_)))
        {
            let mut out = Vec::new();
            for a in args {
                if let ExprKind::CtVasplat(ref range) = a.kind {
                    for idx in self.vasplat_range_indices(range.as_ref(), a.span) {
                        out.push(Expr {
                            kind: ExprKind::CtVaarg(Box::new(Expr {
                                kind: ExprKind::IntLit(idx as u128, IntSuffix::None),
                                span: a.span,
                            })),
                            span: a.span,
                        });
                    }
                } else {
                    out.push(a.clone());
                }
            }
            expanded_buf = out;
            &expanded_buf
        } else {
            args
        };
        // 1. The `$$` compile-time constants of C3 0.8.7
        match name {
            "OS_TYPE" => {
                let ord = match self.target {
                    Target::MacOSAarch64 => 11,
                    Target::LinuxAarch64 | Target::LinuxX64 => 9,
                    Target::WindowsX64 | Target::WindowsAarch64 => 15,
                    Target::Wasm32 | Target::Wasm64 => 1,
                    Target::Wasm32Wasi | Target::Wasm64Wasi => 34,
                };
                return Some(ConstVal::Int(ord));
            }
            "ARCH_TYPE" => {
                let ord = match self.target {
                    Target::LinuxX64 | Target::WindowsX64 => 32,
                    Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64 => 3,
                    Target::Wasm32 | Target::Wasm32Wasi => 47,
                    Target::Wasm64 | Target::Wasm64Wasi => 48,
                };
                return Some(ConstVal::Int(ord));
            }
            "C_SHORT_SIZE" => return Some(ConstVal::Int(16)),
            "C_INT_SIZE" => return Some(ConstVal::Int(32)),
            "C_LONG_SIZE" => {
                return Some(ConstVal::Int((self.target.long_width_bytes() * 8) as i128));
            }
            "C_LONG_LONG_SIZE" => return Some(ConstVal::Int(64)),
            "C_CHAR_IS_SIGNED" => return Some(ConstVal::Bool(self.target.plain_char_signed())),
            "REGISTER_SIZE" => {
                return Some(ConstVal::Int((self.target.ptr_width_bytes() * 8) as i128));
            }
            "MAX_VECTOR_SIZE" => return Some(ConstVal::Int(512)),
            // C3's optimized presets all select OPTIMIZATION_MORE (2).
            "COMPILER_OPT_LEVEL" => return Some(ConstVal::Int(if self.optimize { 2 } else { 0 })),
            "MEMORY_ENVIRONMENT" => return Some(ConstVal::Int(0)),
            // Like c3c without LLVM, badc uses a different backend.
            "LLVM_VERSION" => return Some(ConstVal::Int(0)),
            "LANGUAGE_DEV_VERSION" => return Some(ConstVal::Int(8)),
            "JMP_BUF_SIZE" => return Some(ConstVal::Int(64)),
            "LINE" => {
                let (sp, uidx) = self
                    .macro_call_site
                    .as_ref()
                    .map(|(s, _, u)| (*s, *u))
                    .unwrap_or((span, self.cur_unit_idx));
                let line = self
                    .unit_line_maps
                    .get(uidx)
                    .map(|m| m.line_col(sp.start).line)
                    .unwrap_or_else(|| sp.start.max(1));
                return Some(ConstVal::Int(i128::from(line)));
            }
            "LINE_RAW" => {
                let line = self
                    .unit_line_maps
                    .get(self.diagnostic_unit())
                    .map(|m| m.line_col(span.start).line)
                    .unwrap_or_else(|| span.start.max(1));
                return Some(ConstVal::Int(i128::from(line)));
            }
            "FILE" | "FILEPATH" => {
                let uidx = self
                    .macro_call_site
                    .as_ref()
                    .map(|(_, _, u)| *u)
                    .unwrap_or(self.cur_unit_idx);
                let f = self
                    .unit_files
                    .get(uidx)
                    .cloned()
                    .unwrap_or_else(|| String::from("<input>"));
                return Some(ConstVal::String(f.into_bytes()));
            }
            "MODULE" => {
                let m = self
                    .macro_call_site
                    .as_ref()
                    .map(|(_, m, _)| m.as_str())
                    .unwrap_or(self.cur_mod.as_str());
                return Some(ConstVal::String(m.as_bytes().to_vec()));
            }
            "FUNC" => return Some(ConstVal::String(self.cur_fn_name.as_bytes().to_vec())),
            "TIME" => {
                return Some(ConstVal::String(
                    crate::translation_time::time_of_day(self.translation_time).into_bytes(),
                ));
            }
            "DATE" => {
                return Some(ConstVal::String(
                    crate::translation_time::iso_date(self.translation_time).into_bytes(),
                ));
            }
            "BUILD_DATE" => {
                let epoch = env!("BADC_BUILD_EPOCH").parse().unwrap_or(0);
                return Some(ConstVal::String(
                    crate::translation_time::iso_date(epoch).into_bytes(),
                ));
            }
            "BUILD_HASH" => {
                return Some(ConstVal::String(
                    env!("BADC_GIT_COMMIT").as_bytes().to_vec(),
                ));
            }
            "PROJECT_VERSION" => return Some(ConstVal::String(b"0.8.7".to_vec())),
            "PROJECT_PATH" => return Some(ConstVal::String(Vec::new())),
            "rnd" => {
                // Deterministic pseudo-random float in [0.0, 1.0) from span hash.
                let h = fnv1a_64_nonzero(&span.start.to_le_bytes());
                let frac = ((h & 0x001F_FFFF_FFFF_FFFF) as f64) / ((1u64 << 53) as f64);
                return Some(ConstVal::Float(frac));
            }
            _ => {}
        }

        // 2. Compile-time string utilities
        match name {
            "str_upper" | "str_lower" | "str_pascalcase" | "str_snakecase" => {
                let s = self.eval_const_string(args.first()?)?;
                let out = match name {
                    "str_upper" => s.to_ascii_uppercase(),
                    "str_lower" => s.to_ascii_lowercase(),
                    "str_pascalcase" => to_pascal_case(&s),
                    _ => to_snake_case(&s),
                };
                return Some(ConstVal::String(out.into_bytes()));
            }
            "str_hash" => {
                let s = self.eval_const_string(args.first()?)?;
                let h = a5hash(s.as_bytes(), 0) as u32;
                return Some(ConstVal::Uint(u128::from(h)));
            }
            "str_find" => {
                let hay = self.eval_const_string(args.first()?)?;
                let needle = self.eval_const_string(args.get(1)?)?;
                let pos = hay.find(&needle).map(|i| i as i128).unwrap_or(-1);
                return Some(ConstVal::Int(pos));
            }
            "str_replace" => {
                let hay = self.eval_const_string(args.first()?)?;
                let from = self.eval_const_string(args.get(1)?)?;
                let to = self.eval_const_string(args.get(2)?)?;
                let limit = match args.get(3) {
                    None => None,
                    Some(arg) => match self.eval_const_expr(arg) {
                        Some(ConstVal::Int(n)) => (n > 0).then_some(n as usize),
                        Some(ConstVal::Uint(n)) => (n > 0).then_some(n as usize),
                        _ => {
                            self.err(arg.span, "Expected a constant limit.");
                            return None;
                        }
                    },
                };
                let out = if let Some(n) = limit {
                    hay.replacen(&from, &to, n)
                } else {
                    hay.replace(&from, &to)
                };
                return Some(ConstVal::String(out.into_bytes()));
            }
            "wstr16" => {
                let s = self.eval_const_string(args.first()?)?;
                if s.chars().any(|ch| (ch as u32) > 0xFFFF) {
                    self.err(
                        span,
                        "Invalid codepoint in string: a 16-bit wide-string cannot accommodate codepoints over U+FFFF.",
                    );
                }
                let nul = self.wide_string_nul(args)?;
                let mut units: Vec<ConstVal> = s
                    .encode_utf16()
                    .map(|u| ConstVal::Uint(u128::from(u)))
                    .collect();
                if nul {
                    units.push(ConstVal::Uint(0));
                }
                return Some(ConstVal::List(units));
            }
            "wstr32" => {
                let s = self.eval_const_string(args.first()?)?;
                let nul = self.wide_string_nul(args)?;
                let mut units: Vec<ConstVal> = s
                    .chars()
                    .map(|c| ConstVal::Uint(u128::from(c as u32)))
                    .collect();
                if nul {
                    units.push(ConstVal::Uint(0));
                }
                return Some(ConstVal::List(units));
            }
            "sprintf" => {
                let fmt = self.eval_const_string(args.first()?)?;
                let mut vals = Vec::new();
                for a in args.iter().skip(1) {
                    let Some(cv) = self.eval_const_expr(a) else {
                        self.err(a.span, "Expected a constant expression.");
                        return None;
                    };
                    vals.push(cv);
                }
                let formatted = ct_sprintf(&fmt, &vals);
                return Some(ConstVal::String(formatted.into_bytes()));
            }
            "min" | "max" if args.len() == 2 => {
                let a = self.eval_const_expr(&args[0])?;
                let b = self.eval_const_expr(&args[1])?;
                return eval_const_minmax(name == "min", a, b);
            }
            "abs" if args.len() == 1 => match self.eval_const_expr(&args[0])? {
                ConstVal::Int(n) => return Some(ConstVal::Int(n.wrapping_abs())),
                ConstVal::Uint(n) => return Some(ConstVal::Uint(n)),
                ConstVal::Float(f) => {
                    return Some(ConstVal::Float(f64::from_bits(f.to_bits() & !(1u64 << 63))));
                }
                _ => return None,
            },
            "ceil" | "floor" | "trunc" | "round" if args.len() == 1 => {
                return match self.eval_const_expr(&args[0])? {
                    ConstVal::Float(f) => Some(ConstVal::Float(ct_f64_round_op(name, f))),
                    ConstVal::List(items) => {
                        let out: Option<Vec<ConstVal>> = items
                            .into_iter()
                            .map(|it| match it {
                                ConstVal::Float(f) => {
                                    Some(ConstVal::Float(ct_f64_round_op(name, f)))
                                }
                                _ => None,
                            })
                            .collect();
                        out.map(ConstVal::List)
                    }
                    _ => None,
                };
            }
            "copysign" if args.len() == 2 => {
                let ConstVal::Float(mag) = self.eval_const_expr(&args[0])? else {
                    return None;
                };
                let ConstVal::Float(sgn) = self.eval_const_expr(&args[1])? else {
                    return None;
                };
                let bits = (mag.to_bits() & !(1u64 << 63)) | (sgn.to_bits() & (1u64 << 63));
                return Some(ConstVal::Float(f64::from_bits(bits)));
            }
            "fma" if args.len() == 3 => {
                let ConstVal::Float(a) = self.eval_const_expr(&args[0])? else {
                    return None;
                };
                let ConstVal::Float(b) = self.eval_const_expr(&args[1])? else {
                    return None;
                };
                let ConstVal::Float(c) = self.eval_const_expr(&args[2])? else {
                    return None;
                };
                return Some(ConstVal::Float(a * b + c));
            }
            _ => {}
        }
        None
    }

    fn wide_string_nul(&mut self, args: &[Expr]) -> Option<bool> {
        let Some(arg) = args.get(1) else {
            return Some(true);
        };
        let mark = self.errors.len();
        match self.eval_const_expr(arg) {
            Some(ConstVal::Bool(b)) => Some(b),
            _ => {
                if self.errors.len() == mark {
                    self.err(arg.span, "Expected a boolean compile time constant.");
                }
                None
            }
        }
    }

    pub(crate) fn eval_const_string(&mut self, expr: &Expr) -> Option<String> {
        match self.eval_const_expr(expr)? {
            ConstVal::String(b) | ConstVal::Bytes(b) => String::from_utf8(b).ok(),
            _ => None,
        }
    }

    pub(crate) fn check_builtin(
        &mut self,
        name: &str,
        args: &[Expr],
        invoked: bool,
        span: Span,
    ) -> TypedExpr {
        if invoked == is_const_name(name) {
            if invoked {
                self.err(
                    span,
                    "This value cannot be invoked, did you accidentally add ()?",
                );
            } else if builtin_min_arity(name).is_some() {
                self.err(span, "A builtin must be followed by ().");
            } else {
                self.err(span, format!("Unsupported builtin '{name}'."));
            }
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span,
            };
        }
        // Expand variadic macro splats (`...$vaarg`) in builtin arguments.
        let expanded_buf: Vec<Expr>;
        let args: &[Expr] = if args
            .iter()
            .any(|a| matches!(a.kind, ExprKind::CtVasplat(_)))
        {
            let mut out = Vec::new();
            for a in args {
                if let ExprKind::CtVasplat(ref range) = a.kind {
                    for idx in self.vasplat_range_indices(range.as_ref(), a.span) {
                        out.push(Expr {
                            kind: ExprKind::CtVaarg(Box::new(Expr {
                                kind: ExprKind::IntLit(idx as u128, IntSuffix::None),
                                span: a.span,
                            })),
                            span: a.span,
                        });
                    }
                } else {
                    out.push(a.clone());
                }
            }
            expanded_buf = out;
            &expanded_buf
        } else {
            args
        };
        // 1. Slice constants (`$$AUTHORS`, `$$AUTHOR_EMAILS`, `$$TEST_*`, `$$BENCHMARK_*`)
        self.validate_builtin_call_rules(name, args, span);
        if matches!(
            name,
            "AUTHORS" | "AUTHOR_EMAILS" | "TEST_NAMES" | "BENCHMARK_NAMES"
        ) {
            let sty = self
                .lookup_type_qualified_with_mod("std::core::string", "String")
                .map(|(_, t)| t)
                .or_else(|| self.lookup_type_in_scope("String"))
                .unwrap_or(TypeId::STRING);
            let ty = self.types.make_slice(sty);
            return self.empty_slice_expr(sty, ty, span);
        }
        if matches!(name, "TEST_FNS" | "BENCHMARK_FNS") {
            let fn_ty = self
                .lookup_type_in_scope(if name == "TEST_FNS" {
                    "TestFn"
                } else {
                    "BenchmarkFn"
                })
                .unwrap_or_else(|| self.types.make_fn_ptr(TypeId::VOID, Vec::new(), false));
            let ty = self.types.make_slice(fn_ty);
            return self.empty_slice_expr(fn_ty, ty, span);
        }
        if name == "PANIC_FN" {
            let fn_ty = self
                .lookup_type_qualified_with_mod("std::core::builtin", "PanicFn")
                .map(|(_, t)| t)
                .or_else(|| self.lookup_type_in_scope("PanicFn"))
                .unwrap_or_else(|| {
                    let sty = self
                        .lookup_type_in_scope("String")
                        .unwrap_or(TypeId::STRING);
                    let any_sl = self.types.make_slice(TypeId::ANY);
                    self.types.make_fn_ptr(
                        TypeId::VOID,
                        alloc::vec![sty, sty, sty, TypeId::INT, sty, any_sl],
                        false,
                    )
                });
            if let Some((_, fid)) =
                self.lookup_fn_qualified_with_mod("std::core::builtin", "default_panic")
            {
                return TypedExpr {
                    kind: TypedExprKind::FnRef(fid),
                    ty: fn_ty,
                    span,
                };
            }
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Null),
                ty: fn_ty,
                span,
            };
        }
        if name == "FUNCTION" {
            if let Some(fid) = self.cur_fn_id {
                let sig = &self.fn_sigs[fid.0 as usize];
                let ptypes: Vec<TypeId> = sig.params.iter().map(|p| p.ty).collect();
                let fn_ty = self.types.make_fn_ptr(sig.ret, ptypes, sig.is_variadic);
                return TypedExpr {
                    kind: TypedExprKind::FnRef(fid),
                    ty: fn_ty,
                    span,
                };
            }
            self.err(span, "$$FUNCTION can only be used inside a function");
            let fn_ty = self.types.make_fn_ptr(TypeId::VOID, Vec::new(), false);
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Null),
                ty: fn_ty,
                span,
            };
        }

        // 2. Wide string literals (`$$wstr16`, `$$wstr32`)
        if matches!(name, "wstr16" | "wstr32") {
            let elem = if name == "wstr16" {
                TypeId::USHORT
            } else {
                TypeId::UINT
            };
            let before = self.errors.len();
            let units = match self.eval_builtin_const(name, args, invoked, span) {
                Some(ConstVal::List(units)) => units,
                _ => {
                    if self.errors.len() == before {
                        self.err(
                            args.first().map_or(span, |arg| arg.span),
                            "You need a compile time constant string to convert to a wide string.",
                        );
                    }
                    Vec::new()
                }
            };
            let ty = self.types.make_array(elem, units.len() as u64);
            let units = units
                .into_iter()
                .map(|unit| TypedExpr {
                    kind: TypedExprKind::Const(unit),
                    ty: elem,
                    span,
                })
                .collect();
            return TypedExpr {
                kind: TypedExprKind::ArrayLit(units),
                ty,
                span,
            };
        }

        // 3. Compile-time `$$` constants & string utilities
        let before_eval = self.errors.len();
        if let Some(cv) = self.eval_builtin_const(name, args, invoked, span) {
            if matches!(cv, ConstVal::String(_)) {
                return self.materialize_const_val(cv, None, None, span);
            }
            let ty = self.const_default_type(&cv);
            return TypedExpr {
                kind: TypedExprKind::Const(cv),
                ty,
                span,
            };
        }
        if matches!(name, "str_replace" | "sprintf") {
            if self.errors.len() == before_eval {
                self.err(span, "Expected a constant string.");
            }
            return TypedExpr {
                kind: TypedExprKind::StringLit(Vec::new()),
                ty: TypeId::STRING,
                span,
            };
        }
        if self.errors.len() > before_eval {
            // Constant evaluation already diagnosed an invalid operand.
            // Checking it again as a runtime argument repeats that error.
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span,
            };
        }

        // 4. Special-form builtins that do not want generic arg coercion first
        if let Some(res) = self.check_special_builtin(name, args, span) {
            return res;
        }

        // 5. Vector-specific builtins (`$$veccomp*`, `$$reduce_*`, `$$swizzle*`, `$$select`, etc.)
        if let Some(res) = self.check_vector_builtin(name, args, span) {
            return res;
        }

        // 6. Standard scalar (and vector elementwise-lifted!) builtins
        self.check_standard_builtin(name, args, span)
    }

    fn empty_slice_expr(&mut self, elem_ty: TypeId, slice_ty: TypeId, span: Span) -> TypedExpr {
        let pty = self.types.make_ptr(elem_ty);
        TypedExpr {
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
            ty: slice_ty,
            span,
        }
    }

    fn check_special_builtin(
        &mut self,
        name: &str,
        args: &[Expr],
        span: Span,
    ) -> Option<TypedExpr> {
        match name {
            "any_make" if args.len() >= 2 => {
                let ptr = self.check_expr(&args[0], Some(TypeId::VOID_PTR));
                let ptr = self.coerce_expr(ptr, TypeId::VOID_PTR);
                let tid = self.check_expr(&args[1], Some(TypeId::TYPEID));
                let tid = self.coerce_expr(tid, TypeId::TYPEID);
                Some(TypedExpr {
                    kind: TypedExprKind::AnyMake {
                        ptr: Box::new(ptr),
                        typeid: Box::new(tid),
                    },
                    ty: TypeId::ANY,
                    span,
                })
            }
            "expect" | "expect_with_probability" if !args.is_empty() => {
                Some(self.check_expr(&args[0], None))
            }
            "prefetch" => {
                for a in args {
                    let _ = self.check_expr(a, None);
                }
                Some(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: TypeId::VOID,
                    span,
                })
            }
            "volatile_load" | "unaligned_load" if !args.is_empty() => {
                if name == "volatile_load" {
                    self.keep_current_frame();
                }
                let p = self.check_expr(&args[0], None);
                let elem = self.types.ptr_elem(p.ty).unwrap_or(TypeId::INT);
                Some(TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(p)),
                    ty: elem,
                    span,
                })
            }
            "volatile_store" | "unaligned_store" if args.len() >= 2 => {
                if name == "volatile_store" {
                    self.keep_current_frame();
                }
                let p = self.check_expr(&args[0], None);
                let elem = self.types.ptr_elem(p.ty).unwrap_or(TypeId::INT);
                let v = self.check_expr(&args[1], Some(elem));
                let v = self.coerce_expr(v, elem);
                Some(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Deref(Box::new(p)),
                            ty: elem,
                            span,
                        }),
                        rhs: Box::new(v),
                    },
                    ty: elem,
                    span,
                })
            }
            "frameaddress" => {
                for a in args {
                    let _ = self.check_expr(a, None);
                }
                Some(TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: C3Builtin::FrameAddress,
                        args: Vec::new(),
                    },
                    ty: TypeId::VOID_PTR,
                    span,
                })
            }
            "returnaddress" | "sponentry" => {
                for a in args {
                    let _ = self.check_expr(a, None);
                }
                Some(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Null),
                    ty: TypeId::VOID_PTR,
                    span,
                })
            }
            "sysclock" => Some(TypedExpr {
                kind: TypedExprKind::Builtin {
                    kind: C3Builtin::Sysclock,
                    args: Vec::new(),
                },
                ty: TypeId::ULONG,
                span,
            }),
            // A system call: the number, then up to six arguments, each a
            // `uptr`, as c3c checks them; c3c's C backend makes it through the
            // C library's `syscall`, which Windows does not have.
            "syscall" => {
                if args.is_empty() || args.len() > 7 {
                    self.err(span, "$$syscall takes a number and up to 6 arguments");
                }
                if matches!(self.target, Target::WindowsX64 | Target::WindowsAarch64)
                    || self.target.is_wasm()
                {
                    self.err(
                        span,
                        "$$syscall is not supported on Windows or WebAssembly targets",
                    );
                }
                let args = (args.iter())
                    .map(|a| {
                        let e = self.check_expr(a, Some(TypeId::UPTR));
                        self.coerce_expr(e, TypeId::UPTR)
                    })
                    .collect();
                Some(TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: C3Builtin::Syscall,
                        args,
                    },
                    ty: TypeId::UPTR,
                    span,
                })
            }
            "wasm_memory_size" => {
                for a in args {
                    let _ = self.check_expr(a, None);
                }
                Some(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(0)),
                    ty: TypeId::USZ,
                    span,
                })
            }
            "wasm_memory_grow" => {
                for a in args {
                    let _ = self.check_expr(a, None);
                }
                Some(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(-1)),
                    ty: TypeId::ISZ,
                    span,
                })
            }
            "fence" => {
                for a in args {
                    let _ = self.check_expr(a, None);
                }
                Some(TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: C3Builtin::AtomicFence,
                        args: Vec::new(),
                    },
                    ty: TypeId::VOID,
                    span,
                })
            }
            "get_rounding_mode" => Some(TypedExpr {
                kind: TypedExprKind::Builtin {
                    kind: C3Builtin::GetRoundingMode,
                    args: Vec::new(),
                },
                ty: TypeId::INT,
                span,
            }),
            "set_rounding_mode" if !args.is_empty() => {
                let m = self.check_expr(&args[0], Some(TypeId::INT));
                let m = self.coerce_expr(m, TypeId::INT);
                Some(TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: C3Builtin::SetRoundingMode,
                        args: alloc::vec![m],
                    },
                    ty: TypeId::VOID,
                    span,
                })
            }
            "atomic_fetch_max"
            | "atomic_fetch_min"
            | "atomic_fetch_nand"
            | "atomic_fetch_inc_wrap"
            | "atomic_fetch_dec_wrap"
                if args.len() >= builtin_min_arity(name)? =>
            {
                Some(self.lower_atomic_cas_loop_builtin(name, args, span))
            }
            _ => None,
        }
    }

    fn lower_atomic_cas_loop_builtin(
        &mut self,
        name: &str,
        args: &[Expr],
        span: Span,
    ) -> TypedExpr {
        let ptr = self.check_expr(&args[0], None);
        let Some(elem) = self.types.ptr_elem(ptr.ty) else {
            self.err(args[0].span, "Expected a pointer.");
            return ptr;
        };
        let val = self.check_expr(&args[1], Some(elem));
        if name == "atomic_fetch_nand" {
            // AtomicLoad and AtomicCas support up to a machine word.
            // A wider value must never be silently narrowed to eight bytes.
            if self.types.size_of(elem) > 8 {
                self.err(args[0].span, "Atomic NAND supports at most 64 bits.");
                return val;
            }
            if !(self.types.is_int(elem) || self.types.is_bool(elem))
                || !(self.types.is_int(val.ty) || self.types.is_bool(val.ty))
            {
                self.err(args[1].span, "Expected a boolean or integer value.");
                return val;
            }
        }
        let val = self.coerce_expr(val, elem);
        let ptr_ty = ptr.ty;
        let ptr_lid = self.alloc_local(String::from("__at_p"), ptr_ty, false);
        let val_lid = self.alloc_local(String::from("__at_v"), elem, false);
        let old_lid = self.alloc_local(String::from("__at_old"), elem, false);
        let new_lid = self.alloc_local(String::from("__at_new"), elem, false);
        let ptr_ref = TypedExpr {
            kind: TypedExprKind::Local(ptr_lid),
            ty: ptr_ty,
            span,
        };
        let val_ref = TypedExpr {
            kind: TypedExprKind::Local(val_lid),
            ty: elem,
            span,
        };
        let old_ref = TypedExpr {
            kind: TypedExprKind::Local(old_lid),
            ty: elem,
            span,
        };
        let new_ref = TypedExpr {
            kind: TypedExprKind::Local(new_lid),
            ty: elem,
            span,
        };
        let next_expr = match name {
            "atomic_fetch_nand" => TypedExpr {
                kind: TypedExprKind::Unary {
                    op: if self.types.is_bool(elem) {
                        crate::c3::hir::TypedUnaryOp::LogNot
                    } else {
                        crate::c3::hir::TypedUnaryOp::BitNot
                    },
                    expr: Box::new(TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::BitAnd,
                            lhs: Box::new(old_ref.clone()),
                            rhs: Box::new(val_ref.clone()),
                        },
                        ty: elem,
                        span,
                    }),
                },
                ty: elem,
                span,
            },
            "atomic_fetch_max" => TypedExpr {
                kind: TypedExprKind::Builtin {
                    kind: C3Builtin::Max,
                    args: alloc::vec![old_ref.clone(), val_ref.clone()],
                },
                ty: elem,
                span,
            },
            "atomic_fetch_min" => TypedExpr {
                kind: TypedExprKind::Builtin {
                    kind: C3Builtin::Min,
                    args: alloc::vec![old_ref.clone(), val_ref.clone()],
                },
                ty: elem,
                span,
            },
            "atomic_fetch_inc_wrap" => {
                // `old >= val ? 0 : old + 1`
                TypedExpr {
                    kind: TypedExprKind::Ternary {
                        cond: Box::new(TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Ge,
                                lhs: Box::new(old_ref.clone()),
                                rhs: Box::new(val_ref.clone()),
                            },
                            ty: TypeId::BOOL,
                            span,
                        }),
                        then_expr: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                            ty: elem,
                            span,
                        }),
                        else_expr: Box::new(TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Add,
                                lhs: Box::new(old_ref.clone()),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Int(1)),
                                    ty: elem,
                                    span,
                                }),
                            },
                            ty: elem,
                            span,
                        }),
                    },
                    ty: elem,
                    span,
                }
            }
            _ => {
                // `atomic_fetch_dec_wrap`: `(old == 0 || old > val) ? val : old - 1`
                TypedExpr {
                    kind: TypedExprKind::Ternary {
                        cond: Box::new(TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::LogOr,
                                lhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Binary {
                                        op: BinaryOp::Eq,
                                        lhs: Box::new(old_ref.clone()),
                                        rhs: Box::new(TypedExpr {
                                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                                            ty: elem,
                                            span,
                                        }),
                                    },
                                    ty: TypeId::BOOL,
                                    span,
                                }),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Binary {
                                        op: BinaryOp::Gt,
                                        lhs: Box::new(old_ref.clone()),
                                        rhs: Box::new(val_ref.clone()),
                                    },
                                    ty: TypeId::BOOL,
                                    span,
                                }),
                            },
                            ty: TypeId::BOOL,
                            span,
                        }),
                        then_expr: Box::new(val_ref.clone()),
                        else_expr: Box::new(TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Sub,
                                lhs: Box::new(old_ref.clone()),
                                rhs: Box::new(TypedExpr {
                                    kind: TypedExprKind::Const(ConstVal::Int(1)),
                                    ty: elem,
                                    span,
                                }),
                            },
                            ty: elem,
                            span,
                        }),
                    },
                    ty: elem,
                    span,
                }
            }
        };
        let loop_lbl = self.alloc_label();
        let cas_lid = self.alloc_local(String::from("__at_wit"), elem, false);
        let cas_ref = TypedExpr {
            kind: TypedExprKind::Local(cas_lid),
            ty: elem,
            span,
        };
        let stmts = alloc::vec![
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: ptr_lid,
                    init: Some(ptr),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: val_lid,
                    init: Some(val),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: old_lid,
                    init: Some(TypedExpr {
                        kind: TypedExprKind::Builtin {
                            kind: C3Builtin::AtomicLoad,
                            args: alloc::vec![ptr_ref.clone()],
                        },
                        ty: elem,
                        span,
                    }),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::Loop {
                    label_id: loop_lbl,
                    cond: None,
                    step: None,
                    body: Box::new(TypedStmt {
                        kind: TypedStmtKind::Block(alloc::vec![
                            TypedStmt {
                                kind: TypedStmtKind::VarInit {
                                    local: new_lid,
                                    init: Some(next_expr),
                                    zero_init: false,
                                },
                                span,
                            },
                            TypedStmt {
                                kind: TypedStmtKind::VarInit {
                                    local: cas_lid,
                                    init: Some(TypedExpr {
                                        kind: TypedExprKind::Builtin {
                                            kind: C3Builtin::AtomicCas,
                                            args: alloc::vec![
                                                ptr_ref.clone(),
                                                old_ref.clone(),
                                                new_ref,
                                            ],
                                        },
                                        ty: elem,
                                        span,
                                    }),
                                    zero_init: false,
                                },
                                span,
                            },
                            TypedStmt {
                                kind: TypedStmtKind::If {
                                    label_id: None,
                                    cond: TypedExpr {
                                        kind: TypedExprKind::Binary {
                                            op: BinaryOp::Eq,
                                            lhs: Box::new(cas_ref.clone()),
                                            rhs: Box::new(old_ref.clone()),
                                        },
                                        ty: TypeId::BOOL,
                                        span,
                                    },
                                    then_br: Box::new(TypedStmt {
                                        kind: TypedStmtKind::Break(loop_lbl),
                                        span,
                                    }),
                                    else_br: None,
                                },
                                span,
                            },
                            TypedStmt {
                                kind: TypedStmtKind::Expr(TypedExpr {
                                    kind: TypedExprKind::Assign {
                                        lhs: Box::new(old_ref.clone()),
                                        rhs: Box::new(cas_ref),
                                    },
                                    ty: elem,
                                    span,
                                }),
                                span,
                            },
                        ]),
                        span,
                    }),
                },
                span,
            },
        ];
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(old_ref)),
            },
            ty: elem,
            span,
        }
    }

    fn swizzle_index(&mut self, e: &Expr, len: u64) -> Option<u64> {
        let idx = match self.eval_const_expr(e) {
            Some(ConstVal::Int(n)) => u64::try_from(n).ok(),
            Some(ConstVal::Uint(n)) => u64::try_from(n).ok(),
            _ => {
                self.err(
                    e.span,
                    "The swizzle positions must be compile time constants.",
                );
                return None;
            }
        };
        let idx = idx.filter(|&i| i < len);
        if idx.is_none() {
            self.err(
                e.span,
                format!(
                    "The swizzle position must be in the range 0-{}.",
                    len.saturating_sub(1)
                ),
            );
        }
        idx
    }

    fn check_vector_builtin(&mut self, name: &str, args: &[Expr], span: Span) -> Option<TypedExpr> {
        match name {
            "veccomplt" | "veccomple" | "veccompeq" | "veccompgt" | "veccompge" | "veccompne"
                if args.len() == 2 =>
            {
                let a = self.check_expr(&args[0], None);
                let b = self.check_expr(&args[1], Some(a.ty));
                let (elem, len) = self.types.vector_info(a.ty)?;
                let b = self.coerce_expr(b, a.ty);
                let bop = match name {
                    "veccomplt" => BinaryOp::Lt,
                    "veccomple" => BinaryOp::Le,
                    "veccompeq" => BinaryOp::Eq,
                    "veccompgt" => BinaryOp::Gt,
                    "veccompge" => BinaryOp::Ge,
                    _ => BinaryOp::Ne,
                };
                let (stmts, al, bl) = self.materialize_vec_pair(a, b, span);
                let mut lanes = Vec::with_capacity(len as usize);
                for i in 0..len {
                    let ai = self.vec_lane_expr(al, elem, len, i, span);
                    let bi = self.vec_lane_expr(bl, elem, len, i, span);
                    lanes.push(TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: bop,
                            lhs: Box::new(ai),
                            rhs: Box::new(bi),
                        },
                        ty: TypeId::BOOL,
                        span,
                    });
                }
                let out_ty = self.types.make_vector(TypeId::BOOL, len);
                Some(TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts,
                        value: Some(Box::new(TypedExpr {
                            kind: TypedExprKind::ArrayLit(lanes),
                            ty: out_ty,
                            span,
                        })),
                    },
                    ty: out_ty,
                    span,
                })
            }
            "select" if args.len() == 3 => {
                let a = self.check_expr(&args[1], None);
                let b = self.check_expr(&args[2], Some(a.ty));
                let (elem, len) = self.types.vector_info(a.ty)?;
                let b = self.coerce_expr(b, a.ty);
                let mask_ty = self.types.make_vector(TypeId::BOOL, len);
                let m = self.check_expr(&args[0], Some(mask_ty));
                let m = self.coerce_expr(m, mask_ty);
                let mty = m.ty;
                let mlid = self.alloc_local(String::from("__sel_m"), mty, false);
                let (mut stmts, al, bl) = self.materialize_vec_pair(a, b, span);
                stmts.insert(
                    0,
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: mlid,
                            init: Some(m),
                            zero_init: false,
                        },
                        span,
                    },
                );
                let mut lanes = Vec::with_capacity(len as usize);
                for i in 0..len {
                    let mi = self.vec_lane_expr((mlid, mty), TypeId::BOOL, len, i, span);
                    let ai = self.vec_lane_expr(al, elem, len, i, span);
                    let bi = self.vec_lane_expr(bl, elem, len, i, span);
                    lanes.push(TypedExpr {
                        kind: TypedExprKind::Ternary {
                            cond: Box::new(mi),
                            then_expr: Box::new(ai),
                            else_expr: Box::new(bi),
                        },
                        ty: elem,
                        span,
                    });
                }
                let out_ty = al.1;
                Some(TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts,
                        value: Some(Box::new(TypedExpr {
                            kind: TypedExprKind::ArrayLit(lanes),
                            ty: out_ty,
                            span,
                        })),
                    },
                    ty: out_ty,
                    span,
                })
            }
            "reverse" if args.len() == 1 => {
                let v = self.check_expr(&args[0], None);
                let (elem, len) = self.types.vector_info(v.ty)?;
                let vty = v.ty;
                let vlid = self.alloc_local(String::from("__rev_v"), vty, false);
                let mut lanes = Vec::with_capacity(len as usize);
                for i in 0..len {
                    lanes.push(self.vec_lane_expr((vlid, vty), elem, len, len - 1 - i, span));
                }
                Some(TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![TypedStmt {
                            kind: TypedStmtKind::VarInit {
                                local: vlid,
                                init: Some(v),
                                zero_init: false,
                            },
                            span,
                        }],
                        value: Some(Box::new(TypedExpr {
                            kind: TypedExprKind::ArrayLit(lanes),
                            ty: vty,
                            span,
                        })),
                    },
                    ty: vty,
                    span,
                })
            }
            "swizzle" if args.len() >= 2 => {
                let v = self.check_expr(&args[0], None);
                let (elem, len) = self.types.vector_info(v.ty)?;
                let vty = v.ty;
                let vlid = self.alloc_local(String::from("__swz_v"), vty, false);
                let mut lanes = Vec::new();
                for idx_e in args.iter().skip(1) {
                    if let Some(idx) = self.swizzle_index(idx_e, len) {
                        lanes.push(self.vec_lane_expr((vlid, vty), elem, len, idx, span));
                    }
                }
                let out_ty = self.types.make_vector(elem, lanes.len().max(1) as u64);
                Some(TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![TypedStmt {
                            kind: TypedStmtKind::VarInit {
                                local: vlid,
                                init: Some(v),
                                zero_init: false,
                            },
                            span,
                        }],
                        value: Some(Box::new(TypedExpr {
                            kind: TypedExprKind::ArrayLit(lanes),
                            ty: out_ty,
                            span,
                        })),
                    },
                    ty: out_ty,
                    span,
                })
            }
            "swizzle2" if args.len() >= 3 => {
                let v1 = self.check_expr(&args[0], None);
                let v2 = self.check_expr(&args[1], Some(v1.ty));
                let (elem, len) = self.types.vector_info(v1.ty)?;
                let v2 = self.coerce_expr(v2, v1.ty);
                let (stmts, l1, l2) = self.materialize_vec_pair(v1, v2, span);
                let mut lanes = Vec::new();
                for idx_e in args.iter().skip(2) {
                    if let Some(idx) = self.swizzle_index(idx_e, len * 2) {
                        let (v, lane) = if idx < len {
                            (l1, idx)
                        } else {
                            (l2, idx - len)
                        };
                        lanes.push(self.vec_lane_expr(v, elem, len, lane, span));
                    }
                }
                let out_ty = self.types.make_vector(elem, lanes.len().max(1) as u64);
                Some(TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts,
                        value: Some(Box::new(TypedExpr {
                            kind: TypedExprKind::ArrayLit(lanes),
                            ty: out_ty,
                            span,
                        })),
                    },
                    ty: out_ty,
                    span,
                })
            }
            "reduce_add" | "reduce_mul" | "reduce_and" | "reduce_or" | "reduce_xor"
            | "reduce_min" | "reduce_max" | "reduce_fadd" | "reduce_fmul"
                if !args.is_empty() =>
            {
                self.lower_vec_reduce(name, args, span)
            }
            "mask_to_int" | "int_to_mask" => self.lower_vec_mask_conv(name, args, span),
            "masked_load" | "gather" | "masked_store" | "scatter" if args.len() >= 3 => {
                self.lower_vec_masked_mem(name, args, span)
            }
            "matrix_mul" if args.len() >= 5 => self.lower_vec_matrix_mul(args, span),
            "matrix_transpose" if args.len() >= 3 => self.lower_vec_matrix_transpose(args, span),
            _ => None,
        }
    }

    fn lower_vec_reduce(&mut self, name: &str, args: &[Expr], span: Span) -> Option<TypedExpr> {
        let v = self.check_expr(&args[0], None);
        let (elem, len) = self.types.vector_info(v.ty)?;
        let vty = v.ty;
        let vlid = self.alloc_local(String::from("__red_v"), vty, false);
        let mut stmts = alloc::vec![TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: vlid,
                init: Some(v),
                zero_init: false,
            },
            span,
        }];
        let mut acc = if matches!(name, "reduce_fadd" | "reduce_fmul") && args.len() >= 2 {
            let s = self.check_expr(&args[1], Some(elem));
            self.coerce_expr(s, elem)
        } else {
            self.vec_lane_expr((vlid, vty), elem, len, 0, span)
        };
        let start_i = if matches!(name, "reduce_fadd" | "reduce_fmul") && args.len() >= 2 {
            0
        } else {
            1
        };
        let acc_lid = self.alloc_local(String::from("__red_acc"), elem, false);
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: acc_lid,
                init: Some(acc),
                zero_init: false,
            },
            span,
        });
        acc = TypedExpr {
            kind: TypedExprKind::Local(acc_lid),
            ty: elem,
            span,
        };
        for i in start_i..len {
            let lane = self.vec_lane_expr((vlid, vty), elem, len, i, span);
            let combined = match name {
                "reduce_add" | "reduce_fadd" => TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Add,
                        lhs: Box::new(acc.clone()),
                        rhs: Box::new(lane),
                    },
                    ty: elem,
                    span,
                },
                "reduce_mul" | "reduce_fmul" => TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Mul,
                        lhs: Box::new(acc.clone()),
                        rhs: Box::new(lane),
                    },
                    ty: elem,
                    span,
                },
                "reduce_and" => TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::BitAnd,
                        lhs: Box::new(acc.clone()),
                        rhs: Box::new(lane),
                    },
                    ty: elem,
                    span,
                },
                "reduce_or" => TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::BitOr,
                        lhs: Box::new(acc.clone()),
                        rhs: Box::new(lane),
                    },
                    ty: elem,
                    span,
                },
                "reduce_xor" => TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::BitXor,
                        lhs: Box::new(acc.clone()),
                        rhs: Box::new(lane),
                    },
                    ty: elem,
                    span,
                },
                "reduce_min" => TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: C3Builtin::Min,
                        args: alloc::vec![acc.clone(), lane],
                    },
                    ty: elem,
                    span,
                },
                _ => TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: C3Builtin::Max,
                        args: alloc::vec![acc.clone(), lane],
                    },
                    ty: elem,
                    span,
                },
            };
            stmts.push(TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(acc.clone()),
                        rhs: Box::new(combined),
                    },
                    ty: elem,
                    span,
                }),
                span,
            });
        }
        Some(TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(acc)),
            },
            ty: elem,
            span,
        })
    }

    fn lower_vec_mask_conv(&mut self, name: &str, args: &[Expr], span: Span) -> Option<TypedExpr> {
        if name == "mask_to_int" && args.len() == 1 {
            let m = self.check_expr(&args[0], None);
            let (_, len) = self.types.vector_info(m.ty)?;
            if len > 128 {
                self.err(
                    span,
                    "Masks must be 128 or fewer bits to convert them to an integer.",
                );
            }
            let mty = m.ty;
            let mlid = self.alloc_local(String::from("__m2i"), mty, false);
            let out_ty = if len <= 8 {
                TypeId::CHAR
            } else if len <= 16 {
                TypeId::USHORT
            } else if len <= 32 {
                TypeId::UINT
            } else {
                TypeId::ULONG
            };
            let mut acc = TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Uint(0)),
                ty: out_ty,
                span,
            };
            for i in 0..len.min(64) {
                let bit = self.vec_lane_expr((mlid, mty), TypeId::BOOL, len, i, span);
                let bit_u = self.cast_internal(bit, out_ty);
                let shifted = TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Shl,
                        lhs: Box::new(bit_u),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Uint(u128::from(i))),
                            ty: out_ty,
                            span,
                        }),
                    },
                    ty: out_ty,
                    span,
                };
                acc = TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::BitOr,
                        lhs: Box::new(acc),
                        rhs: Box::new(shifted),
                    },
                    ty: out_ty,
                    span,
                };
            }
            let out_lid = self.alloc_local(String::from("__m2i_out"), out_ty, false);
            let out_ref = TypedExpr {
                kind: TypedExprKind::Local(out_lid),
                ty: out_ty,
                span,
            };
            return Some(TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![
                        TypedStmt {
                            kind: TypedStmtKind::VarInit {
                                local: mlid,
                                init: Some(m),
                                zero_init: false,
                            },
                            span,
                        },
                        TypedStmt {
                            kind: TypedStmtKind::VarInit {
                                local: out_lid,
                                init: None,
                                zero_init: true,
                            },
                            span,
                        },
                        TypedStmt {
                            kind: TypedStmtKind::Expr(TypedExpr {
                                kind: TypedExprKind::Assign {
                                    lhs: Box::new(out_ref.clone()),
                                    rhs: Box::new(acc),
                                },
                                ty: out_ty,
                                span,
                            }),
                            span,
                        },
                    ],
                    value: Some(Box::new(out_ref)),
                },
                ty: out_ty,
                span,
            });
        }
        if name == "int_to_mask" && args.len() == 2 {
            let val = self.check_expr(&args[0], None);
            let rlen = match self.eval_const_int(&args[1]) {
                Some(n) if n > 0 => n,
                Some(_) => {
                    self.err(args[1].span, "The vector length must be positive.");
                    1
                }
                None => {
                    self.err(
                        args[1].span,
                        "Expected constant integer for the vector length.",
                    );
                    1
                }
            };
            let unw = self.types.unwrap_distinct(val.ty);
            if let Some((bits, _)) = self.types.int_info(unw)
                && rlen > i128::from(bits)
            {
                self.err(
                    span,
                    format!(
                        "The vector length ({rlen}) cannot be greater than the bit width of the integer ({bits})."
                    ),
                );
            }
            let len = rlen.min(128) as u64;
            let vty = val.ty;
            let vlid = self.alloc_local(String::from("__i2m"), vty, false);
            let vref = TypedExpr {
                kind: TypedExprKind::Local(vlid),
                ty: vty,
                span,
            };
            let mut lanes = Vec::with_capacity(len as usize);
            for i in 0..len {
                let shifted = TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::Shr,
                        lhs: Box::new(vref.clone()),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Uint(u128::from(i))),
                            ty: vty,
                            span,
                        }),
                    },
                    ty: vty,
                    span,
                };
                let bit = TypedExpr {
                    kind: TypedExprKind::Binary {
                        op: BinaryOp::BitAnd,
                        lhs: Box::new(shifted),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Uint(1)),
                            ty: vty,
                            span,
                        }),
                    },
                    ty: vty,
                    span,
                };
                lanes.push(self.coerce_to_bool(bit));
            }
            let out_ty = self.types.make_vector(TypeId::BOOL, len);
            return Some(TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: vlid,
                            init: Some(val),
                            zero_init: false,
                        },
                        span,
                    }],
                    value: Some(Box::new(TypedExpr {
                        kind: TypedExprKind::ArrayLit(lanes),
                        ty: out_ty,
                        span,
                    })),
                },
                ty: out_ty,
                span,
            });
        }
        None
    }

    fn lower_vec_masked_mem(&mut self, name: &str, args: &[Expr], span: Span) -> Option<TypedExpr> {
        let is_load = matches!(name, "masked_load" | "gather");
        let is_indexed = matches!(name, "gather" | "scatter");
        let ptrs = self.check_expr(&args[0], None);
        let (vec_arg, mask) = if is_load {
            let v = self.check_expr(&args[2], None);
            let mask_exp = self
                .types
                .vector_info(v.ty)
                .map(|(_, l)| self.types.make_vector(TypeId::BOOL, l));
            let m = self.check_expr(&args[1], mask_exp);
            let m = if let Some(me) = mask_exp {
                self.coerce_expr(m, me)
            } else {
                m
            };
            (v, m)
        } else {
            let v = self.check_expr(&args[1], None);
            let mask_exp = self
                .types
                .vector_info(v.ty)
                .map(|(_, l)| self.types.make_vector(TypeId::BOOL, l));
            let m = self.check_expr(&args[2], mask_exp);
            let m = if let Some(me) = mask_exp {
                self.coerce_expr(m, me)
            } else {
                m
            };
            (v, m)
        };
        let (elem, len) = self.types.vector_info(vec_arg.ty)?;
        let pty = ptrs.ty;
        let mty = mask.ty;
        let vty = vec_arg.ty;
        let plid = self.alloc_local(String::from("__mm_p"), pty, false);
        let mlid = self.alloc_local(String::from("__mm_m"), mty, false);
        let vlid = self.alloc_local(String::from("__mm_v"), vty, false);
        let mut stmts = alloc::vec![
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: plid,
                    init: Some(ptrs),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: mlid,
                    init: Some(mask),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: vlid,
                    init: Some(vec_arg),
                    zero_init: false,
                },
                span,
            },
        ];
        let elem_ptr_ty = self.types.make_ptr(elem);
        let esz = self.types.size_of(elem);
        let mut lanes = Vec::with_capacity(len as usize);
        for i in 0..len {
            let mi = self.vec_lane_expr((mlid, mty), TypeId::BOOL, len, i, span);
            let vi = self.vec_lane_expr((vlid, vty), elem, len, i, span);
            let mem_i = if is_indexed {
                let ptr_lane = self.vec_lane_expr((plid, pty), elem_ptr_ty, len, i, span);
                TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(ptr_lane)),
                    ty: elem,
                    span,
                }
            } else {
                let base_p = TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(TypedExpr {
                            kind: TypedExprKind::Local(plid),
                            ty: pty,
                            span,
                        }),
                        from: pty,
                        to: elem_ptr_ty,
                    },
                    ty: elem_ptr_ty,
                    span,
                };
                TypedExpr {
                    kind: TypedExprKind::Index {
                        base: Box::new(base_p),
                        index: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(i128::from(i))),
                            ty: TypeId::ISZ,
                            span,
                        }),
                        elem_size: esz,
                        bound: None,
                    },
                    ty: elem,
                    span,
                }
            };
            if is_load {
                lanes.push(TypedExpr {
                    kind: TypedExprKind::Ternary {
                        cond: Box::new(mi),
                        then_expr: Box::new(mem_i),
                        else_expr: Box::new(vi),
                    },
                    ty: elem,
                    span,
                });
            } else {
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::If {
                        label_id: None,
                        cond: mi,
                        then_br: Box::new(TypedStmt {
                            kind: TypedStmtKind::Expr(TypedExpr {
                                kind: TypedExprKind::Assign {
                                    lhs: Box::new(mem_i),
                                    rhs: Box::new(vi),
                                },
                                ty: elem,
                                span,
                            }),
                            span,
                        }),
                        else_br: None,
                    },
                    span,
                });
            }
        }
        if is_load {
            Some(TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts,
                    value: Some(Box::new(TypedExpr {
                        kind: TypedExprKind::ArrayLit(lanes),
                        ty: vty,
                        span,
                    })),
                },
                ty: vty,
                span,
            })
        } else {
            Some(TypedExpr {
                kind: TypedExprKind::BlockExpr { stmts, value: None },
                ty: TypeId::VOID,
                span,
            })
        }
    }

    fn lower_vec_matrix_mul(&mut self, args: &[Expr], span: Span) -> Option<TypedExpr> {
        let a = self.check_expr(&args[0], None);
        let b = self.check_expr(&args[1], None);
        let (elem, alen) = self.types.vector_info(a.ty)?;
        let (_, blen) = self.types.vector_info(b.ty)?;
        if alen == 0 || blen == 0 {
            return None;
        }
        let m_raw = self.eval_const_int(&args[2]).unwrap_or(0);
        let k_raw = self.eval_const_int(&args[3]).unwrap_or(0);
        let n_raw = self.eval_const_int(&args[4]).unwrap_or(0);
        if m_raw <= 0
            || k_raw <= 0
            || n_raw <= 0
            || (m_raw as u128).saturating_mul(k_raw as u128) != u128::from(alen)
            || (k_raw as u128).saturating_mul(n_raw as u128) != u128::from(blen)
        {
            self.err(span, "Invalid matrix_mul dimensions for input vectors");
            return Some(a);
        }
        let m = (m_raw as u64).clamp(1, 1024);
        let k = (k_raw as u64).clamp(1, 1024);
        let n = (n_raw as u64).clamp(1, 1024);
        if m.saturating_mul(n) > 4096 {
            self.err(span, "matrix_mul output exceeds maximum vector size");
            return None;
        }
        let aty = a.ty;
        let bty = b.ty;
        let alid = self.alloc_local(String::from("__mm_a"), aty, false);
        let blid = self.alloc_local(String::from("__mm_b"), bty, false);
        let mut lanes = Vec::with_capacity((m * n) as usize);
        for col in 0..n {
            for row in 0..m {
                let mut sum: Option<TypedExpr> = None;
                for t in 0..k {
                    let ai = self.vec_lane_expr(
                        (alid, aty),
                        elem,
                        alen,
                        (t * m + row).min(alen - 1),
                        span,
                    );
                    let bi = self.vec_lane_expr(
                        (blid, bty),
                        elem,
                        blen,
                        (col * k + t).min(blen - 1),
                        span,
                    );
                    let prod = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Mul,
                            lhs: Box::new(ai),
                            rhs: Box::new(bi),
                        },
                        ty: elem,
                        span,
                    };
                    sum = Some(match sum {
                        None => prod,
                        Some(prev) => TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: BinaryOp::Add,
                                lhs: Box::new(prev),
                                rhs: Box::new(prod),
                            },
                            ty: elem,
                            span,
                        },
                    });
                }
                lanes.push(sum.unwrap_or(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: elem,
                    span,
                }));
            }
        }
        let out_ty = self.types.make_vector(elem, m * n);
        Some(TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: alid,
                            init: Some(a),
                            zero_init: false,
                        },
                        span,
                    },
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: blid,
                            init: Some(b),
                            zero_init: false,
                        },
                        span,
                    },
                ],
                value: Some(Box::new(TypedExpr {
                    kind: TypedExprKind::ArrayLit(lanes),
                    ty: out_ty,
                    span,
                })),
            },
            ty: out_ty,
            span,
        })
    }

    fn lower_vec_matrix_transpose(&mut self, args: &[Expr], span: Span) -> Option<TypedExpr> {
        let v = self.check_expr(&args[0], None);
        let (elem, len) = self.types.vector_info(v.ty)?;
        let r_raw = self.eval_const_int(&args[1]).unwrap_or(0);
        let c_raw = self.eval_const_int(&args[2]).unwrap_or(0);
        if r_raw <= 0
            || c_raw <= 0
            || (r_raw as u128).saturating_mul(c_raw as u128) != u128::from(len)
        {
            self.err(span, format!("Expected row * col to equal {len}"));
            return Some(v);
        }
        let r = r_raw as u64;
        let c = c_raw as u64;
        let vty = v.ty;
        let vlid = self.alloc_local(String::from("__mt_v"), vty, false);
        let mut lanes = Vec::with_capacity(len as usize);
        for out_col in 0..r {
            for out_row in 0..c {
                lanes.push(self.vec_lane_expr((vlid, vty), elem, len, out_row * r + out_col, span));
            }
        }
        Some(TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: vlid,
                        init: Some(v),
                        zero_init: false,
                    },
                    span,
                }],
                value: Some(Box::new(TypedExpr {
                    kind: TypedExprKind::ArrayLit(lanes),
                    ty: vty,
                    span,
                })),
            },
            ty: vty,
            span,
        })
    }

    pub(crate) fn materialize_vec_pair(
        &mut self,
        a: TypedExpr,
        b: TypedExpr,
        span: Span,
    ) -> (
        Vec<TypedStmt>,
        (crate::c3::hir::LocalId, TypeId),
        (crate::c3::hir::LocalId, TypeId),
    ) {
        let aty = a.ty;
        let bty = b.ty;
        let alid = self.alloc_local(String::from("__va"), aty, false);
        let blid = self.alloc_local(String::from("__vb"), bty, false);
        let stmts = alloc::vec![
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: alid,
                    init: Some(a),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: blid,
                    init: Some(b),
                    zero_init: false,
                },
                span,
            },
        ];
        (stmts, (alid, aty), (blid, bty))
    }

    pub(crate) fn vec_lane_expr(
        &mut self,
        (lid, vty): (crate::c3::hir::LocalId, TypeId),
        elem: TypeId,
        len: u64,
        idx: u64,
        span: Span,
    ) -> TypedExpr {
        let pty = self.types.make_ptr(elem);
        let esz = self.types.size_of(elem);
        TypedExpr {
            kind: TypedExprKind::Index {
                base: Box::new(TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                        kind: TypedExprKind::Local(lid),
                        ty: vty,
                        span,
                    })),
                    ty: pty,
                    span,
                }),
                index: Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(i128::from(idx))),
                    ty: TypeId::ISZ,
                    span,
                }),
                elem_size: esz,
                bound: Some(len),
            },
            ty: elem,
            span,
        }
    }

    fn check_standard_builtin(&mut self, name: &str, args: &[Expr], span: Span) -> TypedExpr {
        let mut targs: Vec<TypedExpr> = args.iter().map(|a| self.check_expr(a, None)).collect();

        // Enforce required minimum arity before lowering so IRgen never indexes OOB.
        if let Some(need) = builtin_min_arity(name)
            && targs.len() < need
        {
            self.err(
                span,
                format!(
                    "builtin `$${name}` requires at least {need} argument(s), got {}",
                    targs.len()
                ),
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::INT,
                span,
            };
        }

        if name == "neg" {
            let a0 = targs.remove(0);
            let ty = a0.ty;
            let raw = TypedExpr {
                kind: TypedExprKind::Unary {
                    op: crate::c3::hir::TypedUnaryOp::Neg,
                    expr: Box::new(a0),
                },
                ty,
                span,
            };
            return if !self.types.is_aggregate(ty) {
                TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(raw),
                        from: ty,
                        to: ty,
                    },
                    ty,
                    span,
                }
            } else {
                raw
            };
        }
        if matches!(name, "add" | "sub" | "mul" | "div")
            || (name == "mod"
                && !self.types.is_float(targs[0].ty)
                && !self
                    .types
                    .vector_info(targs[0].ty)
                    .is_some_and(|(e, _)| self.types.is_float(e)))
        {
            let a0 = targs.remove(0);
            let ty = a0.ty;
            let a1 = self.coerce_expr(targs.remove(0), ty);
            let op = match name {
                "add" => BinaryOp::Add,
                "sub" => BinaryOp::Sub,
                "mul" => BinaryOp::Mul,
                "div" => BinaryOp::Div,
                _ => BinaryOp::Mod,
            };
            let raw = TypedExpr {
                kind: TypedExprKind::Binary {
                    op,
                    lhs: Box::new(a0),
                    rhs: Box::new(a1),
                },
                ty,
                span,
            };
            return if !self.types.is_aggregate(ty) {
                TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(raw),
                        from: ty,
                        to: ty,
                    },
                    ty,
                    span,
                }
            } else {
                raw
            };
        }

        // Lift scalar math / bitwise / saturating / funnel-shift builtins across SIMD vectors
        // whenever ANY argument is a vector (e.g. `$$copysign(1.0, vec_f64)`).
        if let Some((vty, elem, len)) = targs
            .iter()
            .find_map(|a| self.types.vector_info(a.ty).map(|(e, l)| (a.ty, e, l)))
            && let Some(kind) = elementwise_builtin_kind(name)
        {
            let mut stmts = Vec::with_capacity(targs.len());
            let mut arg_locals = Vec::with_capacity(targs.len());
            for (ai, ta) in targs.into_iter().enumerate() {
                let ta = if self.types.is_vector(ta.ty) {
                    self.coerce_expr(ta, vty)
                } else {
                    self.coerce_expr(ta, elem)
                };
                let aty = ta.ty;
                let lid = self.alloc_local(format!("__vb_{ai}"), aty, false);
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: lid,
                        init: Some(ta),
                        zero_init: false,
                    },
                    span,
                });
                arg_locals.push((lid, aty));
            }
            let mut lanes = Vec::with_capacity(len as usize);
            for lane in 0..len {
                let mut lane_args = Vec::with_capacity(arg_locals.len());
                for &(lid, aty) in &arg_locals {
                    if self.types.is_vector(aty) {
                        lane_args.push(self.vec_lane_expr((lid, aty), elem, len, lane, span));
                    } else {
                        lane_args.push(TypedExpr {
                            kind: TypedExprKind::Local(lid),
                            ty: aty,
                            span,
                        });
                    }
                }
                lanes.push(TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind,
                        args: lane_args,
                    },
                    ty: elem,
                    span,
                });
            }
            return TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts,
                    value: Some(Box::new(TypedExpr {
                        kind: TypedExprKind::ArrayLit(lanes),
                        ty: vty,
                        span,
                    })),
                },
                ty: vty,
                span,
            };
        }

        let (kind, ret_ty) = match name {
            "trap" | "unreachable" | "breakpoint" => (C3Builtin::Trap, TypeId::VOID),
            "memcpy" | "memcpy_inline" => (C3Builtin::Memcpy, TypeId::VOID),
            "memset" | "memset_inline" => (C3Builtin::Memset, TypeId::VOID),
            "memmove" => (C3Builtin::Memmove, TypeId::VOID),
            "abs" => (
                C3Builtin::Abs,
                targs.first().map(|a| a.ty).unwrap_or(TypeId::INT),
            ),
            "min" | "max" => {
                let ty = if targs.len() >= 2 {
                    self.common_arith_type(targs[0].ty, targs[1].ty)
                } else {
                    TypeId::INT
                };
                for a in &mut targs {
                    *a = self.coerce_expr(a.clone(), ty);
                }
                (
                    if name == "min" {
                        C3Builtin::Min
                    } else {
                        C3Builtin::Max
                    },
                    ty,
                )
            }
            "fshl" | "fshr" | "sat_add" | "sat_sub" | "sat_mul" | "sat_shl" => {
                let ty = targs.first().map(|a| a.ty).unwrap_or(TypeId::UINT);
                for a in &mut targs {
                    *a = self.coerce_expr(a.clone(), ty);
                }
                let k = match name {
                    "fshl" => C3Builtin::Fshl,
                    "fshr" => C3Builtin::Fshr,
                    "sat_add" => C3Builtin::SatAdd,
                    "sat_sub" => C3Builtin::SatSub,
                    "sat_mul" => C3Builtin::SatMul,
                    _ => C3Builtin::SatShl,
                };
                (k, ty)
            }
            "overflow_add" | "overflow_sub" | "overflow_mul" => {
                let elem_ty = targs
                    .get(2)
                    .and_then(|p| self.types.ptr_elem(p.ty))
                    .or_else(|| targs.first().map(|a| a.ty))
                    .unwrap_or(TypeId::INT);
                if let Some(a0) = targs.get_mut(0) {
                    *a0 = self.coerce_expr(a0.clone(), elem_ty);
                }
                if let Some(a1) = targs.get_mut(1) {
                    *a1 = self.coerce_expr(a1.clone(), elem_ty);
                }
                let k = match name {
                    "overflow_add" => C3Builtin::OverflowAdd,
                    "overflow_sub" => C3Builtin::OverflowSub,
                    _ => C3Builtin::OverflowMul,
                };
                if let Some((lane_ty, vlen)) = self.types.vector_info(elem_ty)
                    && targs.len() >= 3
                {
                    return self.lower_vector_overflow_builtin(
                        k,
                        targs.remove(0),
                        targs.remove(0),
                        targs.remove(0),
                        elem_ty,
                        lane_ty,
                        vlen,
                        span,
                    );
                }
                (k, TypeId::BOOL)
            }
            "copysign" => {
                let t0 = targs.first().map(|a| a.ty).unwrap_or(TypeId::DOUBLE);
                let t1 = targs.get(1).map(|a| a.ty).unwrap_or(t0);
                let ty = if self.types.is_vector(t0) {
                    t0
                } else if self.types.is_vector(t1) {
                    t1
                } else if self.types.is_float(t0) || self.types.is_float(t1) {
                    self.common_arith_type(t0, t1)
                } else {
                    TypeId::DOUBLE
                };
                for a in &mut targs {
                    *a = self.coerce_expr(a.clone(), ty);
                }
                (C3Builtin::Copysign, ty)
            }
            "sqrt" | "floor" | "ceil" | "trunc" | "round" | "roundeven" | "rint" | "nearbyint"
            | "fma" | "fmuladd" | "mod" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan"
            | "sinh" | "cosh" | "tanh" | "exp" | "exp2" | "exp10" | "log" | "log2" | "log10"
            | "pow" | "pow_int" => {
                let ty = targs.first().map(|a| a.ty).unwrap_or(TypeId::DOUBLE);
                for a in &mut targs {
                    *a = self.coerce_expr(a.clone(), ty);
                }
                (elementwise_builtin_kind(name).unwrap(), ty)
            }
            "clz" | "ctz" | "popcount" | "bswap" | "bitreverse" => {
                let ty = targs.first().map(|a| a.ty).unwrap_or(TypeId::UINT);
                (elementwise_builtin_kind(name).unwrap(), ty)
            }
            "atomic_load" => {
                let elem = targs
                    .first()
                    .and_then(|a| self.types.ptr_elem(a.ty))
                    .unwrap_or(TypeId::INT);
                (C3Builtin::AtomicLoad, elem)
            }
            "atomic_store" => {
                let elem = targs
                    .first()
                    .and_then(|a| self.types.ptr_elem(a.ty))
                    .unwrap_or(TypeId::INT);
                if let Some(a1) = targs.get_mut(1) {
                    *a1 = self.coerce_expr(a1.clone(), elem);
                }
                (C3Builtin::AtomicStore, TypeId::VOID)
            }
            "atomic_fetch_add"
            | "atomic_fetch_sub"
            | "atomic_fetch_and"
            | "atomic_fetch_or"
            | "atomic_fetch_xor"
            | "atomic_fetch_exchange" => {
                let elem = targs
                    .first()
                    .and_then(|a| self.types.ptr_elem(a.ty))
                    .unwrap_or(TypeId::INT);
                if let Some(a1) = targs.get_mut(1) {
                    *a1 = self.coerce_expr(a1.clone(), elem);
                }
                let k = match name {
                    "atomic_fetch_add" => C3Builtin::AtomicFetchAdd,
                    "atomic_fetch_sub" => C3Builtin::AtomicFetchSub,
                    "atomic_fetch_and" => C3Builtin::AtomicFetchAnd,
                    "atomic_fetch_or" => C3Builtin::AtomicFetchOr,
                    "atomic_fetch_xor" => C3Builtin::AtomicFetchXor,
                    _ => C3Builtin::AtomicFetchXchg,
                };
                (k, elem)
            }
            "compare_exchange" => {
                let elem = targs
                    .first()
                    .and_then(|a| self.types.ptr_elem(a.ty))
                    .unwrap_or(TypeId::INT);
                if let Some(a1) = targs.get_mut(1) {
                    *a1 = self.coerce_expr(a1.clone(), elem);
                }
                if let Some(a2) = targs.get_mut(2) {
                    *a2 = self.coerce_expr(a2.clone(), elem);
                }
                (C3Builtin::AtomicCas, elem)
            }
            _ => {
                self.err(span, format!("unsupported builtin `$${name}`"));
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: TypeId::INT,
                    span,
                };
            }
        };
        TypedExpr {
            kind: TypedExprKind::Builtin { kind, args: targs },
            ty: ret_ty,
            span,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_vector_overflow_builtin(
        &mut self,
        kind: C3Builtin,
        a: TypedExpr,
        b: TypedExpr,
        out_ptr: TypedExpr,
        vec_ty: TypeId,
        lane_ty: TypeId,
        vlen: u64,
        span: Span,
    ) -> TypedExpr {
        let a_lid = self.alloc_local(String::from("__vov_a"), vec_ty, false);
        let b_lid = self.alloc_local(String::from("__vov_b"), vec_ty, false);
        let out_ptr_ty = out_ptr.ty;
        let out_lid = self.alloc_local(String::from("__vov_out"), out_ptr_ty, false);
        let lane_ptr_ty = self.types.make_ptr(lane_ty);
        let lane_sz = self.types.size_of(lane_ty);
        let stmts = alloc::vec![
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: a_lid,
                    init: Some(a),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: b_lid,
                    init: Some(b),
                    zero_init: false,
                },
                span,
            },
            TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: out_lid,
                    init: Some(out_ptr),
                    zero_init: false,
                },
                span,
            },
        ];
        let a_base = TypedExpr {
            kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                kind: TypedExprKind::Local(a_lid),
                ty: vec_ty,
                span,
            })),
            ty: lane_ptr_ty,
            span,
        };
        let b_base = TypedExpr {
            kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                kind: TypedExprKind::Local(b_lid),
                ty: vec_ty,
                span,
            })),
            ty: lane_ptr_ty,
            span,
        };
        let out_base = TypedExpr {
            kind: TypedExprKind::Cast {
                expr: Box::new(TypedExpr {
                    kind: TypedExprKind::Local(out_lid),
                    ty: out_ptr_ty,
                    span,
                }),
                from: out_ptr_ty,
                to: lane_ptr_ty,
            },
            ty: lane_ptr_ty,
            span,
        };
        let mut flags = Vec::with_capacity(vlen as usize);
        for i in 0..vlen {
            let idx = TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(i as i128)),
                ty: TypeId::ISZ,
                span,
            };
            let ai = TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(a_base.clone()),
                    index: Box::new(idx.clone()),
                    elem_size: lane_sz,
                    bound: Some(vlen),
                },
                ty: lane_ty,
                span,
            };
            let bi = TypedExpr {
                kind: TypedExprKind::Index {
                    base: Box::new(b_base.clone()),
                    index: Box::new(idx.clone()),
                    elem_size: lane_sz,
                    bound: Some(vlen),
                },
                ty: lane_ty,
                span,
            };
            let oi_ptr = TypedExpr {
                kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                    kind: TypedExprKind::Index {
                        base: Box::new(out_base.clone()),
                        index: Box::new(idx),
                        elem_size: lane_sz,
                        bound: None,
                    },
                    ty: lane_ty,
                    span,
                })),
                ty: lane_ptr_ty,
                span,
            };
            flags.push(TypedExpr {
                kind: TypedExprKind::Builtin {
                    kind,
                    args: alloc::vec![ai, bi, oi_ptr],
                },
                ty: TypeId::BOOL,
                span,
            });
        }
        let ret_ty = self.types.make_vector(TypeId::BOOL, vlen);
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(TypedExpr {
                    kind: TypedExprKind::ArrayLit(flags),
                    ty: ret_ty,
                    span,
                })),
            },
            ty: ret_ty,
            span,
        }
    }
}

fn a5mul(u: u64, v: u64) -> (u64, u64) {
    let imd = u128::from(u) * u128::from(v);
    (imd as u64, (imd >> 64) as u64)
}

fn read_le_u32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn read_le_u64(b: &[u8]) -> u64 {
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

/// C3 `a5hash` (matches `std::hash::a5hash::hash` and `c3c` `$$str_hash`).
fn a5hash(data: &[u8], seed: u64) -> u64 {
    let len = data.len();
    let mut seed1 = 0x243F_6A88_85A3_08D3u64 ^ (len as u64);
    let mut seed2 = 0x4528_21E6_38D0_1377u64 ^ (len as u64);
    let mut val10 = 0xAAAA_AAAA_AAAA_AAAAu64;
    let mut val01 = 0x5555_5555_5555_5555u64;

    (seed1, seed2) = a5mul(seed2 ^ (seed & val10), seed1 ^ (seed & val01));
    val10 ^= seed2;

    let (a, b) = if len > 3 {
        if len > 16 {
            val01 ^= seed1;
            let mut rem = data;
            while rem.len() > 16 {
                (seed1, seed2) = a5mul(
                    read_le_u64(&rem[0..8]) ^ seed1,
                    read_le_u64(&rem[8..16]) ^ seed2,
                );
                seed1 = seed1.wrapping_add(val01);
                seed2 = seed2.wrapping_add(val10);
                rem = &rem[16..];
            }
            (
                read_le_u64(&data[len - 16..len - 8]),
                read_le_u64(&data[len - 8..len]),
            )
        } else {
            let off = (len >> 3) * 4;
            let a = (u64::from(read_le_u32(&data[0..4])) << 32)
                | u64::from(read_le_u32(&data[len - 4..len]));
            let b = (u64::from(read_le_u32(&data[off..off + 4])) << 32)
                | u64::from(read_le_u32(&data[len - 4 - off..len - off]));
            (a, b)
        }
    } else {
        let a = if len > 0 {
            u64::from(data[0])
                | if len > 1 { u64::from(data[1]) << 8 } else { 0 }
                | if len > 2 { u64::from(data[2]) << 16 } else { 0 }
        } else {
            0
        };
        (a, 0)
    };

    (seed1, seed2) = a5mul(a ^ seed1, b ^ seed2);
    let (r1, r2) = a5mul(val01 ^ seed1, seed2);
    r1 ^ r2
}

fn elementwise_builtin_kind(name: &str) -> Option<C3Builtin> {
    Some(match name {
        "abs" => C3Builtin::Abs,
        "min" => C3Builtin::Min,
        "max" => C3Builtin::Max,
        "sqrt" => C3Builtin::Sqrt,
        "floor" => C3Builtin::Floor,
        "ceil" => C3Builtin::Ceil,
        "trunc" => C3Builtin::Trunc,
        "round" => C3Builtin::Round,
        "roundeven" => C3Builtin::Roundeven,
        "rint" | "nearbyint" => C3Builtin::Rint,
        "fma" | "fmuladd" => C3Builtin::Fma,
        "copysign" => C3Builtin::Copysign,
        "mod" => C3Builtin::Mod,
        "sin" => C3Builtin::Sin,
        "cos" => C3Builtin::Cos,
        "tan" => C3Builtin::Tan,
        "asin" => C3Builtin::Asin,
        "acos" => C3Builtin::Acos,
        "atan" => C3Builtin::Atan,
        "sinh" => C3Builtin::Sinh,
        "cosh" => C3Builtin::Cosh,
        "tanh" => C3Builtin::Tanh,
        "exp" => C3Builtin::Exp,
        "exp2" => C3Builtin::Exp2,
        "exp10" => C3Builtin::Exp10,
        "log" => C3Builtin::Log,
        "log2" => C3Builtin::Log2,
        "log10" => C3Builtin::Log10,
        "pow" | "pow_int" => C3Builtin::Pow,
        "clz" => C3Builtin::Clz,
        "ctz" => C3Builtin::Ctz,
        "popcount" => C3Builtin::Popcount,
        "bswap" => C3Builtin::Bswap,
        "bitreverse" => C3Builtin::Bitreverse,
        "fshl" => C3Builtin::Fshl,
        "fshr" => C3Builtin::Fshr,
        "sat_add" => C3Builtin::SatAdd,
        "sat_sub" => C3Builtin::SatSub,
        "sat_mul" => C3Builtin::SatMul,
        "sat_shl" => C3Builtin::SatShl,
        _ => return None,
    })
}

fn eval_const_minmax(is_min: bool, a: ConstVal, b: ConstVal) -> Option<ConstVal> {
    match (a, b) {
        (ConstVal::Int(x), ConstVal::Int(y)) => {
            Some(ConstVal::Int(if is_min { x.min(y) } else { x.max(y) }))
        }
        (ConstVal::Uint(x), ConstVal::Uint(y)) => {
            Some(ConstVal::Uint(if is_min { x.min(y) } else { x.max(y) }))
        }
        (ConstVal::Float(x), ConstVal::Float(y)) => {
            Some(ConstVal::Float(if is_min { x.min(y) } else { x.max(y) }))
        }
        _ => None,
    }
}

fn to_pascal_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut cap = true;
    for ch in s.chars() {
        if ch == '_' || ch == '-' || ch == ' ' {
            cap = true;
        } else if cap {
            out.push(ch.to_ascii_uppercase());
            cap = false;
        } else {
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

fn to_snake_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for (i, ch) in s.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if i > 0 && !out.ends_with('_') {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else if ch == '-' || ch == ' ' {
            if !out.ends_with('_') {
                out.push('_');
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn ct_sprintf(fmt: &str, vals: &[ConstVal]) -> String {
    let mut out = String::new();
    let bytes = fmt.as_bytes();
    let mut i = 0usize;
    let mut ai = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 1 < bytes.len() {
            i += 1;
            if bytes[i] == b'%' {
                out.push('%');
                i += 1;
                continue;
            }
            while i < bytes.len()
                && matches!(bytes[i], b'-' | b'+' | b' ' | b'#' | b'0'..=b'9' | b'.')
            {
                i += 1;
            }
            let spec = if i < bytes.len() {
                let c = bytes[i];
                i += 1;
                c
            } else {
                b's'
            };
            if let Some(v) = vals.get(ai) {
                ai += 1;
                match (spec, v) {
                    (b'x', ConstVal::Int(n)) => out.push_str(&format!("{n:x}")),
                    (b'X', ConstVal::Int(n)) => out.push_str(&format!("{n:X}")),
                    (b'x', ConstVal::Uint(n)) => out.push_str(&format!("{n:x}")),
                    (b'X', ConstVal::Uint(n)) => out.push_str(&format!("{n:X}")),
                    (_, ConstVal::Int(n)) => out.push_str(&format!("{n}")),
                    (_, ConstVal::Uint(n)) => out.push_str(&format!("{n}")),
                    (_, ConstVal::Float(f)) => out.push_str(&format!("{f}")),
                    (_, ConstVal::Bool(b)) => out.push_str(if *b { "true" } else { "false" }),
                    (_, ConstVal::String(b)) | (_, ConstVal::Bytes(b)) => {
                        out.push_str(&String::from_utf8_lossy(b));
                    }
                    (_, ConstVal::Null) => out.push_str("null"),
                    (_, ConstVal::Fault(f)) => out.push_str(&format!("fault({f})")),
                    (_, ConstVal::Typeid(t)) => out.push_str(&format!("typeid({t:#x})")),
                    (_, ConstVal::List(items)) => out.push_str(&format!("[{} items]", items.len())),
                    (_, ConstVal::GlobalAddr { gid, offset }) => {
                        out.push_str(&format!("&g{gid}+{offset}"));
                    }
                    (_, ConstVal::GlobalSlice { len, .. }) => {
                        out.push_str(&format!("[{len} items]"));
                    }
                    (_, ConstVal::GlobalValue { gid, offset, .. }) => {
                        out.push_str(&format!("g{gid}+{offset}"));
                    }
                    (_, ConstVal::Fn(fid)) => out.push_str(&format!("fn#{fid}")),
                    (_, ConstVal::Member { field_idx, .. }) => {
                        out.push_str(&format!("member#{field_idx}"))
                    }
                }
            }
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

fn ct_f64_trunc(f: f64) -> f64 {
    let bits = f.to_bits();
    let sign = (bits >> 63) != 0;
    let exp = ((bits >> 52) & 0x7FF) as i32 - 1023;
    if exp >= 52 {
        f
    } else if exp < 0 {
        if sign { -0.0 } else { 0.0 }
    } else {
        let mask = (1u64 << (52 - exp)) - 1;
        f64::from_bits(bits & !mask)
    }
}

fn ct_f64_round_op(op: &str, f: f64) -> f64 {
    if f.is_nan() || !f.is_finite() {
        return f;
    }
    let t = ct_f64_trunc(f);
    match op {
        "trunc" => t,
        "ceil" => {
            if f == t {
                f
            } else if f > 0.0 {
                t + 1.0
            } else if t == 0.0 {
                -0.0
            } else {
                t
            }
        }
        "floor" => {
            if f == t {
                f
            } else if f < 0.0 {
                t - 1.0
            } else {
                t
            }
        }
        "round" => {
            let sign = (f.to_bits() >> 63) != 0;
            let a = f64::from_bits(f.to_bits() & !(1u64 << 63));
            let ta = ct_f64_trunc(a);
            let r = if a - ta >= 0.5 { ta + 1.0 } else { ta };
            if sign { -r } else { r }
        }
        _ => f,
    }
}
